//! What a run's client couplings share, whichever their protocol (the OPC UA client of crate::opcua,
//! the PROFINET stations of crate::profinet): those under way (one run's, side by side, ended by
//! [`end`]), the model's values as last published (what they write), which of them feeds each input
//! ([`feeds`]), and the nodes a coupling dialog lists.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The client couplings under way, each by its run: ended when its flag goes false.
static CLIENTS: Mutex<Vec<(u64, Arc<AtomicBool>)>> = Mutex::new(Vec::new());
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

/// A client coupling of run `run` under way till `on` goes false, beside that run's others (its
/// PROFINET stations and its OPC UA client both): another run's ended, the values before this run's
/// with them.
pub fn hold(on: Arc<AtomicBool>, run: u64) {
    let (first, others): (bool, Vec<Arc<AtomicBool>>) = {
        let mut c = CLIENTS.lock().unwrap_or_else(|e| e.into_inner());
        let (mine, others): (Vec<_>, Vec<_>) = c.drain(..).partition(|(r, _)| *r == run);
        let first = mine.is_empty();
        *c = mine;
        (first, others.into_iter().map(|(_, o)| o).collect())
    };
    others.iter().for_each(|o| o.store(false, Ordering::SeqCst));
    // (those before write no more: their writes under way landed or given up, each within its own
    // timeout, 5 s for OPC UA's, 2 s for PROFINET's; 10 s waited at most. Waited for by the run's first
    // coupling, those before ended here or by [`end`] already; not by its second, whose writes under
    // way are its first's)
    let t = std::time::Instant::now();
    while first && WRITES.load(Ordering::SeqCst) > 0 && t.elapsed() < std::time::Duration::from_secs(10) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    {
        let mut l = LATEST.lock().unwrap_or_else(|e| e.into_inner());
        if l.0 != run || !others.is_empty() {
            *l = (run, Vec::new());
        }
    }
    CLIENTS.lock().unwrap_or_else(|e| e.into_inner()).push((run, on));
}

/// End the client couplings under way, if any are.
pub fn end() {
    for (_, on) in CLIENTS.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        on.store(false, Ordering::SeqCst);
    }
}

/// Which of a run's couplings feeds each input, its couplings side by side (fabelica#39): the PROFINET
/// stations the signals with a channel (`channels`), the OPC UA client those with a node of their own
/// (`nodes`) and, by its template, every other signal no channel takes; the server shows every
/// signal, and lets its own clients write an input none of these feeds. `pn`, `client`: whether
/// those couplings are on. (Signal k coupled by the OPC UA client, input k fed by a client coupling);
/// an input with a channel and a node of its own both: refused, naming it.
pub fn feeds(signals: &[crate::modelica::Signal], channels: &std::collections::HashMap<String, String>, nodes: &std::collections::HashMap<String, String>, pn: bool, client: bool) -> Result<(Vec<bool>, Vec<bool>), String> {
    let given = |m: &std::collections::HashMap<String, String>, n: &str| m.get(n).is_some_and(|v| !v.trim().is_empty());
    let both: Vec<&str> = signals.iter().filter(|s| s.input && pn && client && given(channels, &s.name) && given(nodes, &s.name)).map(|s| s.name.as_str()).collect();
    if !both.is_empty() {
        return Err(format!("{}: a PROFINET channel and an OPC UA client's node both feed {}; an input has one source: clear one of them in the coupling dialog", both.join(", "), if both.len() == 1 { "it" } else { "each" }));
    }
    let by_client: Vec<bool> = signals.iter().map(|s| client && (given(nodes, &s.name) || !(pn && given(channels, &s.name)))).collect();
    let fed: Vec<bool> = signals.iter().zip(&by_client).map(|(s, c)| s.input && (*c || pn && given(channels, &s.name))).collect();
    Ok((by_client, fed))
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
    /// Couplings side by side (fabelica#39): one run's PROFINET stations and OPC UA client both under
    /// way; the next run's ends both. Each input one source: a channel takes it from the client's
    /// template, a channel and a node of its own both refuse; the server's clients write only the rest.
    #[test]
    fn couplings_side_by_side() {
        let _one = crate::opcua::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let (a, b) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(true)));
        hold(a.clone(), 7);
        hold(b.clone(), 7);
        assert!(a.load(Ordering::SeqCst) && b.load(Ordering::SeqCst), "one run's two couplings both on");
        let c = Arc::new(AtomicBool::new(true));
        hold(c.clone(), 8);
        assert!(!a.load(Ordering::SeqCst) && !b.load(Ordering::SeqCst) && c.load(Ordering::SeqCst), "the next run's ends them");
        end();
        assert!(!c.load(Ordering::SeqCst));
        let sig = |name: &str, input| crate::modelica::Signal { name: name.into(), input, ..Default::default() };
        let signals = [sig("start", true), sig("level", true), sig("speed", true), sig("pump", false)];
        let map = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<std::collections::HashMap<_, _>>();
        let (channels, nodes) = (map(&[("level", "rio-1/1.in.0"), ("pump", "rio-1/1.out.0")]), map(&[("speed", "ns=3;s=SPD"), ("pump", "ns=3;s=PUMP")]));
        let (client, fed) = feeds(&signals, &channels, &nodes, true, true).unwrap();
        assert_eq!(client, [true, false, true, true], "the template covers what no channel takes; an output may go to both");
        assert_eq!(fed, [true, true, true, false]);
        assert_eq!(feeds(&signals, &channels, &nodes, false, true).unwrap(), (vec![true; 4], vec![true, true, true, false]), "the client alone: every signal");
        assert_eq!(feeds(&signals, &channels, &nodes, true, false).unwrap(), (vec![false; 4], vec![false, true, false, false]), "PROFINET alone: its channels");
        assert_eq!(feeds(&signals, &channels, &nodes, false, false).unwrap().1, vec![false; 4], "the server alone: its clients write every input");
        let err = feeds(&signals, &map(&[("speed", "rio-1/2.in.0")]), &nodes, true, true).unwrap_err();
        assert!(err.starts_with("speed: a PROFINET channel and an OPC UA client's node both"), "{err}");
    }

    use super::*;

    /// A coupling's start waits for the writes of the one before under way; one ended writes nothing.
    #[test]
    fn a_start_waits_for_the_writes_before_it() {
        let _one = crate::opcua::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let old = Arc::new(AtomicBool::new(true));
        hold(old.clone(), 1);
        let w = writing(&old).expect("one under way writes");
        // (ended first, as a run's start ends the couplings before it)
        end();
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
