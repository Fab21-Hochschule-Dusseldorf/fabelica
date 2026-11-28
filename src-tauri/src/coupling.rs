//! What a run's client coupling shares, whichever its protocol (the OPC UA client of crate::opcua,
//! the PROFINET stations of crate::profinet): the one under way (one at a time, ended by [`end`]),
//! the model's values as last published (what it writes), and the nodes a coupling dialog lists.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The client coupling under way: ended when its flag goes false.
static CLIENT: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
/// The client couplings' writes under way (to a PLC's server, a station): the next coupling's start
/// waits for them (a run's last value never lands after the next run's first, whatever address
/// either names the PLC by).
static WRITES: AtomicUsize = AtomicUsize::new(0);

/// A write under way for the coupling with flag `on`, while it is held; none: that coupling ended (its
/// flag looked at once the write is counted, so the next start waits for it or it writes nothing).
pub fn writing(on: &AtomicBool) -> Option<Writing> {
    WRITES.fetch_add(1, Ordering::SeqCst);
    let w = Writing;
    on.load(Ordering::SeqCst).then_some(w)
}

/// A write under way ([`writing`]): uncounted as it is dropped.
pub struct Writing;

impl Drop for Writing {
    fn drop(&mut self) {
        WRITES.fetch_sub(1, Ordering::SeqCst);
    }
}
/// The model's signal values as last published by the run coupled (what a client coupling writes),
/// and that run.
static LATEST: Mutex<(u64, Vec<f64>)> = Mutex::new((0, Vec::new()));

/// A client coupling of run `run` under way till `on` goes false: the one before it ended, the
/// values before it, and another run's, not its.
pub fn hold(on: Arc<AtomicBool>, run: u64) {
    end();
    // (the one before writes no more: its writes under way landed or given up, each within its own timeout,
    // 5 s for OPC UA's, 2 s for PROFINET's; 10 s waited at most)
    let t = std::time::Instant::now();
    while WRITES.load(Ordering::SeqCst) > 0 && t.elapsed() < std::time::Duration::from_secs(10) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    *LATEST.lock().unwrap_or_else(|e| e.into_inner()) = (run, Vec::new());
    *CLIENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(on);
}

/// End the client coupling under way, if one is.
pub fn end() {
    if let Some(on) = CLIENT.lock().unwrap_or_else(|e| e.into_inner()).take() {
        on.store(false, Ordering::SeqCst);
    }
}

/// Two of the model's outputs on one target (`targets[k]`: signal k's variable or channel): refused,
/// for the other side would read either, cycle by cycle. `what`: such a target, in words.
pub fn one_writer<T: PartialEq + std::fmt::Display>(signals: &[crate::modelica::Signal], targets: &[Option<T>], what: &str) -> Result<(), String> {
    for (j, (s, t)) in signals.iter().zip(targets).enumerate() {
        let Some(t) = t.as_ref().filter(|_| !s.input) else { continue };
        if let Some(o) = (0..j).find(|&k| !signals[k].input && targets[k].as_ref() == Some(t)) {
            return Err(format!("{} and {} both on {t}: {what} takes one of the model's outputs", signals[o].name, s.name));
        }
    }
    Ok(())
}

/// The model's signal values as run `run` reports them: what the client coupling writes next, if
/// it is that run's (a run ending as the next starts says nothing to the next one's coupling).
pub fn publish(run: u64, values: &[f64]) {
    let mut l = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    if l.0 == run {
        l.1 = values.to_vec();
    }
}

/// The model's signal values as last published by run `run` (empty: none yet, or another run's
/// coupling under way now: none of this one's to write).
pub fn latest(run: u64) -> Vec<f64> {
    let l = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    if l.0 == run { l.1.clone() } else { vec![] }
}

/// A client coupling's cycles: their timer (cycles missed while the other side did not answer
/// not made up in a burst), when to write every output and read every input anew (once a second,
/// and once it works again: one set by hand, or a restart, set right), and what goes wrong as it
/// changes (not every cycle; one fault lasting hides no other).
pub struct Cycles {
    tick: tokio::time::Interval,
    /// the last cycle that wrote and read every value (a second as time goes, cycles slowed by a
    /// timeout or not)
    full: std::time::Instant,
    /// when what goes wrong was said last
    said_at: std::time::Instant,
    /// what goes wrong as last said ("": nothing)
    said: String,
    /// works again since the last cycle: every value anew in the next
    again: bool,
    label: String,
}

impl Cycles {
    pub fn new(cycle_ms: u64, label: String) -> Self {
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(cycle_ms.max(10)));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let now = std::time::Instant::now();
        Cycles { tick, full: now, said_at: now, said: String::new(), again: false, label }
    }

    /// Wait for the next cycle: whether every value is to be written and read anew in it.
    pub async fn next(&mut self) -> bool {
        self.tick.tick().await;
        let full = std::mem::take(&mut self.again) || self.full.elapsed() >= std::time::Duration::from_secs(1);
        if full {
            self.full = std::time::Instant::now();
        }
        full
    }

    /// A cycle's end, what went wrong in it: said when that changes, the first fault at once, any
    /// other change a second after the last said at the earliest (a fault that comes and goes, a text
    /// that varies, not said every cycle); once all works again, the next cycle writes and reads
    /// every value anew.
    pub fn report(&mut self, mut errors: Vec<String>, say: &impl Fn(String)) {
        errors.sort();
        errors.dedup();
        let now = errors.join("; ");
        if now == self.said || (!self.said.is_empty() && self.said_at.elapsed() < std::time::Duration::from_secs(1)) {
            return;
        }
        self.again |= now.is_empty();
        say(if now.is_empty() { format!("{}: working again", self.label) } else { format!("error: {}: {now}", self.label) });
        self.said = now;
        self.said_at = std::time::Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A coupling's start waits for the writes of the one before under way; one ended writes nothing.
    #[test]
    fn a_start_waits_for_the_writes_before_it() {
        let _one = crate::opcua::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let old = Arc::new(AtomicBool::new(true));
        hold(old.clone(), 1);
        let w = writing(&old).expect("one under way writes");
        let next = std::thread::spawn(|| hold(Arc::new(AtomicBool::new(true)), 2));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!next.is_finished(), "the next start waits");
        drop(w);
        next.join().unwrap();
        assert!(writing(&old).is_none(), "one ended writes nothing");
        end();
    }

    /// What goes wrong is said as it changes: the first fault at once, another change a second after
    /// at the earliest, then every value anew once all works again.
    #[test]
    fn what_goes_wrong_is_said_as_it_changes() {
        tauri::async_runtime::block_on(async {
            let said = Mutex::new(vec![]);
            let say = |t: String| said.lock().unwrap().push(t);
            let mut c = Cycles::new(10, "X".into());
            assert!(!c.next().await);
            c.report(vec!["a".into()], &say);
            c.next().await;
            c.report(vec!["a".into()], &say);
            c.next().await;
            c.report(vec!["b".into(), "a".into(), "a".into()], &say);
            c.next().await;
            c.report(vec![], &say);
            assert_eq!(*said.lock().unwrap(), ["error: X: a"], "a change held back a second");
            c.said_at -= std::time::Duration::from_secs(2);
            c.next().await;
            c.report(vec![], &say);
            assert_eq!(said.lock().unwrap().last().map(String::as_str), Some("X: working again"));
            assert!(c.next().await, "every value anew once all works again");
        });
    }
}

/// A node as a coupling dialog lists it: a node of an OPC UA server's address space, or a
/// pn-device-sim's station (a folder) and its channels (variables).
#[derive(serde::Serialize, Clone, Debug, PartialEq, Default)]
pub struct Node {
    /// its id as a coupling takes it (`ns=3;s="DB_Sim"."Level"`, `rio-1/3.1.in.0`)
    pub id: String,
    pub name: String,
    /// the node it was found under
    pub parent: String,
    /// a variable or channel (to couple a signal with), not a folder, object or station (to open)
    pub variable: bool,
    /// an OPC UA variable's value type (Boolean, Float, Double, Int16, String …; "" where no value
    /// could be read); a channel's unit, or what it is coupled as (on, normalized, raw)
    pub kind: String,
    /// a channel's direction: "in" (the PLC reads it), "out" (the PLC writes it); "" for OPC UA
    pub dir: String,
    /// a digital channel (on or off)
    pub digital: bool,
}
