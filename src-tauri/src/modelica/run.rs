//! A diagram's run: the one run under way (LIVE) and the latest run's record (RUN), its start on a thread
//! of its own with rumoca's session and ngspice's stepper, its watchdog, what steers it (stop, inputs,
//! pace, pause), and its results read by id: values, snapshots, and traces with their arithmetic.

use super::*;
use super::cosim::{McuSide, Side, SpiceSide};


/// A run's recorded results: its id (ngspice's counter), the time axis, each variable's values.
pub(super) struct Record {
    pub(super) id: u64,
    pub(super) time: Vec<f64>,
    pub(super) names: Vec<String>,
    pub(super) cols: Vec<Vec<f64>>,
    /// the inputs set during the run: a value set takes effect at the step's start, the sample
    /// before the one that first shows it
    pub(super) inputs: Vec<String>,
    /// what the MCU blocks' displays showed (fabelica#16): each part's pictures, each from its time on
    pub(super) shown: Vec<(String, Vec<(f64, Vec<u8>)>)>,
}
/// The runs' results (while one runs: so far), each with whose it is: the latest of each owner, read
/// by its id.
static RUN: Mutex<Vec<(u64, Record)>> = Mutex::new(Vec::new());

/// Whose a run is. The app's runs are all the app's (0): a start there ends the run before it, in
/// whatever window, and takes its results' place, as one run at a time is what its couplings and
/// ngspice allow. A run to its end (the command line's, a preview's, a test's) is its thread's:
/// it takes the place of that thread's run before, and goes when the thread does; other threads'
/// runs go on beside it.
const APP: u64 = 0;
struct Mine(u64);
impl Drop for Mine {
    fn drop(&mut self) {
        end_runs_of(self.0);
    }
}
thread_local! {
    static MINE: Mine = {
        static OWNERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Mine(OWNERS.fetch_add(1, Ordering::SeqCst))
    };
}
pub(super) fn this_thread() -> u64 {
    MINE.with(|m| m.0)
}

/// A run under way: what the app sets while its thread steps the model. (LIVE: the runs under way,
/// each with whose it is, one of each owner.)
pub struct Live {
    id: u64,
    stop: AtomicBool,
    paused: AtomicBool,
    done: AtomicBool,
    /// simulated seconds per second (0: as fast as it computes)
    pace: Mutex<f64>,
    /// inputs to set before the next step
    pending: Mutex<Vec<(String, f64)>>,
    /// while a step computes: when it began on the wall clock, the simulated time it began at, and
    /// the side stepped beside the model while its part of the step is under way (starts too)
    stepping: Mutex<Option<(std::time::Instant, f64, Option<Busy>)>>,
    /// given up: a step that did not come back (its thread is left to it, and says nothing more)
    abandoned: AtomicBool,
    /// its SPICE blocks are being loaded, before its first step: watched as a step is
    loading: AtomicBool,
    /// its MCU blocks' chips (fabelica#18): it has some; their states asked for, to be kept after
    /// the step under way (a snapshot's); the last ones kept, each block's file, and at what time,
    /// and how many times they were kept
    pub(super) mcu: AtomicBool,
    chips_asked: AtomicBool,
    chips: Mutex<Option<(f64, Vec<(String, std::path::PathBuf)>)>>,
    chips_kept: std::sync::atomic::AtomicU64,
}

/// What the watchdog is told of the side stepped beside the model while it starts or steps:
/// its messages and its remedies are each one's (ngspice's step given up, a chip's process ended).
#[derive(Clone, Debug)]
pub(super) enum Busy {
    /// the SPICE blocks' co-simulation, ngspice's run of that id
    Spice(u64),
    /// the MCU block whose chip starts or steps
    Chip(String),
    /// the FMU block whose FMU starts or steps
    Fmu(String),
    /// the FMU block whose sources compile: no time limit (a compiler ends), a stop given up at once
    Compile(String),
}
static LIVE: Mutex<Vec<(u64, Arc<Live>)>> = Mutex::new(Vec::new());

impl Live {
    /// A side's part of the step under way (none: over), on the step's own timer.
    pub(super) fn tag(&self, who: Option<Busy>) {
        if let Some(b) = self.stepping.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            b.2 = who;
        }
    }
    /// Watched from now, at model time `t`: a chip's start or step, the solver's part after them.
    pub(super) fn watch(&self, t: f64, who: Option<Busy>) {
        *self.stepping.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), t, who));
    }
    /// Not watched: nothing under way.
    pub(super) fn unwatch(&self) {
        *self.stepping.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    /// A side loads (before the first step), watched as a step is.
    pub(super) fn loading(&self, on: bool) {
        self.loading.store(on, Ordering::SeqCst);
    }
}

/// A run counts as over when this goes: at the end of its thread whatever ended it, a panic in its
/// last report too; a run the watchdog gave up, at the end of the watchdog's report. A stop waits for that (`stop_one`), and the next start for the stop.
struct Over {
    live: Arc<Live>,
    /// the watchdog's: it says the end of a run it gave up, and that run is over only then
    watchdog: bool,
}
impl Drop for Over {
    fn drop(&mut self) {
        // (a run the watchdog gave up is over when the watchdog has said so, not when its thread,
        // its step come back after all, ends meanwhile)
        if self.watchdog || !self.live.abandoned.load(Ordering::SeqCst) {
            self.live.done.store(true, Ordering::SeqCst);
        }
    }
}

/// A step that has not come back after this many seconds of the wall clock (its pacing's waits not
/// counted) ends the run, said in its log: rumoca's solver stuck at one simulated time (equations
/// it cannot solve there, steps without end) would otherwise hang it silently. A stop asked for
/// gives up on such a step after a second.
pub(super) const STALL: f64 = 30.0;
/// The run's first step has longer: the model's code is made ready in it and its first events are
/// settled, seconds for a large plant, and many times that on a machine that is busy or slow. Given
/// up after 30 s it was "stuck" where it was only waited for (a plant of 455 variables, beside
/// other work on all cores).
const STALL_FIRST: f64 = 300.0;
/// [STALL_FIRST] of a 3D preview's run, its only step: the previews after it wait for it (see
/// `preview_turn`); a large plant's first step on a busy machine, as above, has a minute.
const PREVIEW_STALL: f64 = 60.0;

/// A model whose compiling and first solve have not come back after this many seconds is given up,
/// said: a start waits for them, and a compiler that never returns (a model it cannot get through)
/// would hold the start, and the window's Run with it, for good. Generous: a large model's first
/// compile, its libraries not yet parsed, takes minutes on a slow machine.
const COMPILING: f64 = 900.0;
#[cfg(test)]
thread_local! {
    /// (a test's own limit, in seconds)
    pub(super) static COMPILING_HERE: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}
fn compiling_limit() -> f64 {
    #[cfg(test)]
    if let Some(s) = COMPILING_HERE.with(|c| c.get()) {
        return s;
    }
    COMPILING
}

/// A coupling signal: a top-level connector of the model; Boolean, Integer (a step's number) or
/// else Real.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Signal {
    pub name: String,
    pub input: bool,
    pub boolean: bool,
    pub integer: bool,
    /// an MTP block's attribute lifted for a virtual PEA: its node, type and kind (mtp::mark)
    #[serde(skip)]
    pub mtp: Option<super::mtp::MtpNode>,
    /// its node on fabelica's OPC UA server where that is not its name (an MTP attribute's)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

/// What a run reports while it goes: its time, the signals' values (in the order of `Started::signals`).
#[derive(Serialize, Clone, Debug)]
pub struct Tick {
    pub id: u64,
    pub t: f64,
    pub values: Vec<f64>,
    pub done: bool,
    /// why it ended, if not at its stop time or by a stop
    pub error: Option<String>,
    /// steps that took longer than their paced time
    pub overruns: u64,
    /// lines for the run's log since the last tick: what its MCU blocks' chips said
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<String>,
}

/// What a run's solver did (fabelica#29): the steps it took, the trials it threw away, the
/// Jacobians it formed (an implicit method's), its shortest step, the events it located. What a
/// stiff model costs an explicit method and an implicit one.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct RunStats {
    pub steps: u64,
    pub rejected: u64,
    pub jacobians: u64,
    pub min_step: Option<f64>,
    pub events: u64,
}

impl RunStats {
    /// This thread's counts since rumoca's reset.
    fn now() -> Self {
        let (c, x) = (rumoca_sim::step_counts(), rumoca_sim::solver_stats());
        RunStats { steps: c.solver_steps, rejected: x.rejected_steps, jacobians: x.jacobian_evaluations, min_step: x.min_step, events: c.root_hits }
    }

    fn said(&self) -> String {
        format!("solver: {} steps, {} rejected, {} Jacobians, the shortest {}, {} events", self.steps, self.rejected, self.jacobians, self.min_step.map_or("none".to_string(), |h| format!("{h:.3e} s")), self.events)
    }
}

/// The last runs' solver counts, by their ids.
static STATS: Mutex<Vec<(u64, RunStats)>> = Mutex::new(Vec::new());

fn keep_stats(id: u64, stats: RunStats) {
    let mut s = STATS.lock().unwrap_or_else(|e| e.into_inner());
    if s.len() >= 32 {
        s.remove(0);
    }
    s.push((id, stats));
}

/// What run `id`'s solver did, once it has ended.
pub fn run_stats(id: u64) -> Option<RunStats> {
    STATS.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|s| s.0 == id).map(|s| s.1.clone())
}

/// A model's state at a time: every variable's value (its inputs' too). A run starts from one.
#[derive(Serialize, serde::Deserialize, Clone, Debug)]
pub struct Snapshot {
    pub t: f64,
    pub values: Vec<(String, f64)>,
    /// its MCU blocks' chips as they were then (fabelica#18): each block's state, a file (relative to
    /// the diagram's folder where it is in it); one not there, its chip from power-on
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chips: Vec<(String, String)>,
}

/// Run `id`'s state as last recorded (while it runs: now), if it is the latest run.
pub fn snapshot(id: u64) -> Option<Snapshot> {
    snapshot_at(id, None)
}

/// Run `id`'s state as recorded at time `at` (none: its last), if it is the latest run and has it.
fn snapshot_at(id: u64, at: Option<f64>) -> Option<Snapshot> {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let rec = record(&run, id)?;
    let k = match at {
        None => rec.time.len().checked_sub(1)?,
        Some(t) => rec.time.iter().rposition(|x| (x - t).abs() <= near(t))?,
    };
    Some(Snapshot { t: rec.time[k], values: rec.names.iter().zip(&rec.cols).filter_map(|(n, c)| c.get(k).filter(|v| v.is_finite()).map(|v| (n.clone(), *v))).collect(), chips: vec![] })
}

/// Run `id`'s state with its MCU blocks' chips (fabelica#18): a run under way asked for its chips'
/// states after the step it is at (a paused one's at once; at most 5 s waited), one over takes those
/// kept at its end; the model's values at their time, the chips' files copied into `store` (a
/// diagram's folder's `.fabelica/chips`, else fabelica's data folder), named afresh. A run without
/// MCU blocks, or whose chips kept none: its state as [`snapshot`]'s.
pub fn snapshot_with_chips(id: u64, store: Option<&std::path::Path>) -> Option<Snapshot> {
    let live = lives().into_iter().map(|x| x.1).find(|l| l.id == id).filter(|l| l.mcu.load(Ordering::SeqCst));
    // (kept now, as asked: not a state kept before, at an earlier time, where the run did not answer
    // in 5 s (a chip stepping slowly, restarted); then its values now, its chips from power-on)
    let mut fresh = true;
    if let Some(l) = live.as_ref().filter(|l| !l.done.load(Ordering::SeqCst)) {
        let n = l.chips_kept.load(Ordering::SeqCst);
        l.chips_asked.store(true, Ordering::SeqCst);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while l.chips_kept.load(Ordering::SeqCst) == n && !l.done.load(Ordering::SeqCst) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        fresh = l.chips_kept.load(Ordering::SeqCst) != n || l.done.load(Ordering::SeqCst);
        // (not answered: asked no more, the run keeps no states nobody waits for)
        if !fresh {
            l.chips_asked.store(false, Ordering::SeqCst);
        }
    }
    // (copied under the lock the run keeps its next states by, which removes these: of one time all)
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    // (a run the watchdog gave up on: its chips stuck in a step, what it kept before not its end)
    fresh &= !live.as_ref().is_some_and(|l| l.abandoned.load(Ordering::SeqCst));
    let snap = {
        let Some(kept) = live.as_ref().filter(|_| fresh).map(|l| l.chips.lock().unwrap_or_else(|e| e.into_inner())) else { return snapshot(id) };
        let Some((t, files)) = kept.as_ref().filter(|(_, f)| !f.is_empty()) else { return snapshot(id) };
        // (kept at a time not recorded, a run ended by terminate() or its sample limit: its last values, no
        // chips, none copied)
        let Some(snap) = snapshot_at(id, Some(*t)) else { return snapshot(id) };
        // (where there are chips: the diagram's folder, else, one that cannot be written to (read-only), the
        // app's own)
        let store = store.filter(|d| std::fs::create_dir_all(d.join(".fabelica").join("chips")).is_ok());
        let dir = store.map(|d| d.join(".fabelica").join("chips")).unwrap_or_else(|| app_data().join("chip-snapshots"));
        if std::fs::create_dir_all(&dir).is_err() {
            return snapshot(id);
        }
        let chips: Vec<(String, String)> = files.iter().filter_map(|(inst, file)| {
            let name = format!("{stamp}-{}.chip", inst.replace(['[', ']', ',', '.'], "_"));
            // (in the diagram's folder: by its place there, the folder moved with it)
            copy_fresh(file, &dir.join(&name)).ok().map(|_| (inst.clone(), if store.is_some() { format!(".fabelica/chips/{name}") } else { dir.join(&name).to_string_lossy().into_owned() }))
        }).collect();
        Snapshot { chips, ..snap }
    };
    Some(snap)
}

/// A file copied, its copy's time now (macOS keeps the original's: a snapshot's chip copied from a state
/// kept hours ago would look as old to main.rs prune_chips, which spares only the young it finds unnamed).
pub fn copy_fresh(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    std::fs::File::options().write(true).open(to)?.set_modified(std::time::SystemTime::now())
}

/// The sides' chips' states kept at time `t` (a snapshot's, [`snapshot_with_chips`]), in `live`; what
/// they said of it.
fn keep_chips(sides: &mut [Box<dyn Side>], t: f64, live: &Live) -> Vec<String> {
    let (mut files, mut said) = (vec![], vec![]);
    for side in sides.iter_mut() {
        let (f, s) = side.keep(t, live.id);
        files.extend(f);
        said.extend(s);
    }
    // (each keep's files its own, the ones before removed under the lock a snapshot copies them by)
    {
        let mut kept = live.chips.lock().unwrap_or_else(|e| e.into_inner());
        for (_, f) in kept.replace((t, files)).map(|k| k.1).unwrap_or_default() {
            _ = std::fs::remove_file(f);
        }
    }
    live.chips_kept.fetch_add(1, Ordering::SeqCst);
    // (the kept states no run needs any more: this process's of runs no longer kept, another's (a
    // fabelica that quit) a day old)
    let ids: Vec<u64> = lives().iter().map(|x| x.1.id).collect();
    for f in std::fs::read_dir(app_data().join("chip-states")).into_iter().flatten().flatten().map(|e| e.path()) {
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut w = name.split('-');
        let (pid, run) = (w.next().and_then(|x| x.parse::<u32>().ok()), w.next().and_then(|x| x.parse::<u64>().ok()));
        let old = std::fs::metadata(&f).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() > 86400));
        let gone = match (pid, run) {
            (Some(p), Some(r)) if p == std::process::id() => !ids.contains(&r),
            // (another fabelica's: once it has quit, a day old; one still open keeps its run's states)
            (Some(p), Some(_)) => old && !super::fmu_block::alive(p),
            _ => false,
        };
        if gone && name.ends_with(".chip") {
            _ = std::fs::remove_file(&f);
        }
    }
    // (the snapshots' kept in the app's folder, an unsaved diagram's, which no file names: gone with their
    // windows, a week old)
    for f in std::fs::read_dir(app_data().join("chip-snapshots")).into_iter().flatten().flatten().map(|e| e.path()) {
        if f.extension().is_some_and(|x| x == "chip") && std::fs::metadata(&f).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() > 7 * 86400)) {
            _ = std::fs::remove_file(&f);
        }
    }
    said
}

pub struct Started {
    /// the units of the model's variables, where its classes declare them
    pub units: std::collections::HashMap<String, String>,
    pub id: u64,
    pub names: Vec<String>,
    pub signals: Vec<Signal>,
    pub log: Vec<String>,
    /// the signals that can be forced by hand: where each goes to (a connector), Boolean
    pub forces: Vec<(String, bool)>,
    /// its parts of a 3D look, their parameters as the compiled model has them ([Shaped])
    pub shapes: Vec<Shaped>,
    /// its World's gravity `n` (which way is up), where it has a World of its own (not the MSL's in a part)
    pub up: Option<[f64; 3]>,
    /// its MultiBody shapes inside its parts: path, class, the modifiers their looks go by ([`super::molib::MoLib::msl_shapes`])
    pub msl: Vec<(String, String, String)>,
}

pub fn start(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], pace: f64, endless: bool, from: Option<Snapshot>, tick: impl Fn(Tick) + Send + Sync + 'static) -> Result<Started, String> {
    start_telling(items, dir, libs, pace, endless, from, tick, Arc::new(|_| {}))
}

/// What a start does before its run steps, told as it begins each: "read" (the diagram, its
/// classes and units), "compile" (rumoca: the libraries read too, the first time), "build" (the
/// simulation from the compiled model, its start values), "spice" (ngspice loads the SPICE
/// blocks' deck). The page shows them while it waits.
pub type Phase = Arc<dyn Fn(&'static str) + Send + Sync>;

/// [`start`], telling its phases.
#[allow(clippy::too_many_arguments)]
pub fn start_telling(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], pace: f64, endless: bool, from: Option<Snapshot>, tick: impl Fn(Tick) + Send + Sync + 'static, phase: Phase) -> Result<Started, String> {
    start_coupled(items, dir, libs, pace, endless, from, tick, phase, &Given::default())
}

/// [`start_telling`] with what `given` gives: its MQTT blocks over its broker (the Coupling's; none,
/// MQTT off), inputs by expressions of time and parameters' values (a counterexample's run).
#[allow(clippy::too_many_arguments)]
pub fn start_coupled(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], pace: f64, endless: bool, from: Option<Snapshot>, tick: impl Fn(Tick) + Send + Sync + 'static, phase: Phase, given: &Given) -> Result<Started, String> {
    // (the app's run; in the tests each test's own, so that they run beside each other)
    let owner = if cfg!(test) { this_thread() } else { APP };
    start_as(owner, items, dir, libs, pace, endless, from, tick, phase, false, given)
}

/// A class's look at its start, alone: a run of no time (its MultiBody frames where its start puts
/// them) of a model of it alone, mounted on a World at its `frame_a` where it has one and no World of
/// its own, the World's up its look's (`shape3d(…, up = …)`); its parameters its defaults, or `mods`
/// (one naming the model's own, `L = 2*len`: its defaults then, said). `slot`: whose preview it is
/// (one run each, the document's run beside them). The run's id, variables, looks, up, a note.
pub fn look_preview(class: &str, scope: &str, mods: &str, slot: u64, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<(u64, Vec<String>, Vec<Shaped>, Option<[f64; 3]>, String), String> {
    let (_turn, me) = preview_turn(slot)?;
    let lib = MoLib::for_dir(dir, libs);
    // (as the diagram names it, inside its model's package: `Conveyor` of `Plant.Line`)
    let q = lib.resolve(scope, class).or_else(|| lib.resolve("", class)).ok_or_else(|| format!("{class}: no such class"))?;
    let d = lib.symbol_in("", &q).ok_or_else(|| format!("{class}: no such class"))?;
    // (its frame_a a component, drawn or not: one of no Placement is no pin)
    let (frame, world) = (lib.members("", &q).iter().any(|m| m.0 == "frame_a"), lib.has_world(&q));
    // (none of its own: its parts', a station of z-up belts standing as they do, not on its side)
    let up = d.shape3d.as_ref().and_then(|s| s.up).or_else(|| lib.parts_up(&q));
    let pl = |x: i32| format!(" annotation(Placement(transformation(origin = {{{x}, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})))");
    // (in the document's package: a class of a package of files, `within` it, found from its root)
    let within = scope.rsplit_once('.').map(|(p, _)| format!("within {p};\n")).unwrap_or_default();
    let text = |mods: &str| {
        let mut t = format!("{within}model FabelicaLookPreview\n");
        if !world {
            let n = up.map(|u| format!("(n = {{{}, {}, {}}})", -u[0], -u[1], -u[2])).unwrap_or_default();
            t += &format!("  inner Modelica.Mechanics.MultiBody.World world{n}{};\n", pl(-40));
        }
        t += &format!("  {q} it{}{};\nequation\n", if mods.trim().is_empty() { String::new() } else { format!("({mods})") }, pl(0));
        if frame && !world {
            t += "  connect(world.frame_b, it.frame_a);\n";
        }
        t + "  annotation(experiment(StopTime = 0.001, Interval = 0.001));\nend FabelicaLookPreview;\n"
    };
    let go = |text: String| -> Result<Started, String> {
        let (end, ended) = std::sync::mpsc::channel();
        let st = start_as(u64::MAX - slot, &load(&text), dir, libs, 0.0, false, None, move |t| if t.done { void(end.send(t.error)) }, Arc::new(|_| {}), true, &Given::default())?;
        match ended.recv().ok().flatten() {
            Some(e) => Err(e),
            None => Ok(st),
        }
    };
    let (st, mut note) = match go(text(mods)) {
        // (its own parameters naming the model's, `L = 2*len`, or any other they did not run with)
        Err(e) if !mods.trim().is_empty() => (go(text(""))?, format!("its class's defaults drawn: with its own parameters it did not run ({})", said(&e).lines().next().unwrap_or_default())),
        r => (r?, String::new()),
    };
    note = said_3d(&note, &st.log);
    // (its World's up, as the run read it; else its look's)
    still_asked(slot, me, (st.id, st.names, st.shapes, st.up.or(up), note))
}

/// Previews one at a time, each slot's latest asked: one asked again while it waited is not run (an
/// older one recorded after the newer would take its results' place, the run the view draws gone).
/// ponytail: one turn for all slots: a library class's preview waits for the document's; a turn a slot if that is slow
fn preview_turn(slot: u64) -> Result<(std::sync::MutexGuard<'static, ()>, u64), String> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let me = asked(slot, true);
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    match asked(slot, false) == me {
        true => Ok((turn, me)),
        false => Err(ASKED_AGAIN.into()),
    }
}
const ASKED_AGAIN: &str = "asked again since: this preview not drawn";

/// How often slot `slot`'s preview was asked (`again`: once more): a preview asked over, or its window
/// closed, while it ran: its run ended once it is there, not kept for none to draw.
fn asked(slot: u64, again: bool) -> u64 {
    static ASKED: std::sync::Mutex<Vec<(u64, u64)>> = std::sync::Mutex::new(Vec::new());
    let mut a = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    let k = a.iter().position(|x| x.0 == slot).unwrap_or_else(|| (a.push((slot, 0)), a.len() - 1).1);
    a[k].1 += again as u64;
    a[k].1
}

/// A preview's run done: kept where it is still the one asked, else ended (see [asked]).
fn still_asked<T>(slot: u64, me: u64, r: T) -> Result<T, String> {
    if asked(slot, false) != me {
        end_runs_of(u64::MAX - slot);
        return Err(ASKED_AGAIN.into());
    }
    Ok(r)
}

/// A document's own look at its start: itself run for no time (from its experiment's start, a step
/// of a millisecond), as `slot`'s preview (beside its run): its open inputs set as a run sets them,
/// what a model of it alone would leave open (a part's within it). See [`look_preview`].
pub fn doc_preview(items: &[Item], slot: u64, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<(u64, Vec<String>, Vec<Shaped>, Option<[f64; 3]>, String), String> {
    let (_turn, me) = preview_turn(slot)?;
    let (end, ended) = std::sync::mpsc::channel();
    let st = start_as(u64::MAX - slot, items, dir, libs, 0.0, false, None, move |t| if t.done { void(end.send(t.error)) }, Arc::new(|_| {}), true, &Given::default())?;
    if let Some(e) = ended.recv().ok().flatten() {
        return Err(e);
    }
    still_asked(slot, me, (st.id, st.names, st.shapes, st.up, said_3d("", &st.log)))
}

/// A preview's note with what its run said of the 3D view (`3D view: …`, its parts of their files'
/// own values): a run's log goes nowhere else.
fn said_3d(note: &str, log: &[String]) -> String {
    std::iter::once(note).chain(log.iter().filter(|l| l.starts_with("3D view")).map(|l| l.as_str())).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("; ")
}

/// [`start`], the run `owner`'s: it ends that owner's run before it and takes its results' place;
/// `preview`: a look's at its start, which takes no SPICE block (ngspice holds one
/// circuit: a preview would take it from a run's co-simulation, unasked).
#[allow(clippy::too_many_arguments)]
fn start_as(owner: u64, items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], pace: f64, endless: bool, from: Option<Snapshot>, tick: impl Fn(Tick) + Send + Sync + 'static, phase: Phase, preview: bool, given: &Given) -> Result<Started, String> {
    phase("read");
    let p = prepare(items, dir, libs, true)?;
    let ((all, model), source) = (p.compiled(), p.source());
    // (a command line's inputs as equations of the model's, where its text declares them, fabelica#31)
    let mut given = given.clone();
    let (all, written) = if given.inputs.is_empty() || p.library { (all, vec![]) } else { given_in_text(&all, &model, &given.inputs)? };
    given.written = written.clone();
    // (one the run sets, an inherited input: where it switches, `time > 2.05`, a step of its own)
    let switches: Vec<f64> = given.inputs.iter().filter(|(n, _)| !written.contains(n)).flat_map(|(_, e)| switch_times(e)).collect();
    given.times.extend(switches);
    // (the text without the variables for its parts of a 3D look, where it has them: made and compiled
    // instead when the compiler refuses those, the run without its parts' values, said)
    let plain = p.shaped.may_be_refused().then(|| (items.to_vec(), dir.map(|d| d.to_path_buf())));
    let Prepared { name, src, stubs, used, placed, root, broken, forces, shaped, msl, flows, mqtts, reqs, unwatched, library, .. } = p;
    // (a preview: from its start, a step of a millisecond; its text as the check's, its compile that one)
    let (t_start, stop, dt) = match experiment3(&src) {
        (t0, ..) if preview => (t0, t0 + 0.001, 0.001),
        e => e,
    };
    let (solver, solver_opts) = solver_options(&src);
    if !endless && from.is_none() && t_start >= stop {
        return Err(format!("experiment: StartTime {} is not before StopTime {}", num(t_start), num(stop)));
    }
    let mut units = {
        let mut lib = MoLib::for_dir(None, libs); // (the bundled library, the project's library folders)
        // (`stubs`: the SPICE blocks' classes, a forceable part's class extending its own)
        lib.defs.extend(MoLib::new(&[used.clone(), vec![("blocks".into(), stubs.clone()), ("diagram".into(), src.clone())]].concat()).defs);
        lib.units(&name)
    };
    // (a signal without a unit of its own has the one of what it is connected to: LT101_PV its transmitter's %)
    // (along a chain of them too: until a pass adds none)
    loop {
        let mut more = false;
        for it in items {
            if let Item::Conn { a, b, .. } = it {
                match (units.get(a).cloned(), units.get(b).cloned()) {
                    (Some(u), None) => more |= units.insert(b.clone(), u).is_none(),
                    (None, Some(u)) => more |= units.insert(a.clone(), u).is_none(),
                    _ => {}
                }
            }
        }
        if !more {
            break;
        }
    }
    // (the MCU blocks: their chips' emulators step them, not ngspice; their outputs 0 until then)
    let (mcus, placed): (Vec<_>, Vec<_>) = placed.into_iter().partition(|(_, b)| b.mcu.is_some());
    // (the FMU blocks: their FMUs' own code steps them; their outputs their start values until then)
    let (fmus, placed): (Vec<_>, Vec<_>) = placed.into_iter().partition(|(_, b)| b.fmu.is_some());
    // (their outputs until they step: a SPICE block's 0, an MCU block's pins' 0 and each pin's pad
    // the RP2350's after its reset, fabelica#28)
    let block_outs: Vec<(String, f64)> = placed.iter().flat_map(|(inst, b)| b.outs.iter().map(|p| (signal(inst, p), 0.0)).collect::<Vec<_>>())
        .chain(mcus.iter().flat_map(|(inst, b)| b.outs.iter().map(|p| (signal(inst, p), 0.0)).chain(mcu_block::pad_signals(inst, b)).collect::<Vec<_>>()))
        .chain(fmus.iter().flat_map(|(inst, b)| b.outs.iter().map(|p| (signal(inst, p), b.fmu.as_ref().and_then(|f| f.var(p)?.start).unwrap_or(0.0))).collect::<Vec<_>>()))
        // (and the material flow's counts and barriers: 0 until it has stepped)
        .chain(flows.iter().flat_map(|part| super::flow::flow_outputs(part).into_iter().map(|(_, input)| (input, 0.0))))
        // (and the MQTT blocks' values and counts: 0 until a message came, fabelica#40)
        .chain(mqtts.iter().flat_map(|part| super::mqtt::mqtt_outputs(part).into_iter().map(|(_, input)| (input, 0.0))))
        // (and the requirements' states: not tested until watched)
        .chain(reqs.iter().map(|part| (super::requirements::req_signal(&part.inst, "state"), 0.0))).collect();
    // (a preview, a millisecond for a look at the start: no side beside the model, neither
    // ngspice nor a chip, nothing fetched for one; their outputs at those values, as a run's
    // before its first step)
    let (mcus, placed, fmus) = if preview { (vec![], vec![], vec![]) } else { (mcus, placed, fmus) };
    // (an FMU that does not read as a block: said before a run before is stopped)
    fmus.iter().try_for_each(|(inst, b)| b.fmu.as_ref().and_then(|f| f.error.as_ref()).map_or(Ok(()), |e| Err(format!("FMU block {inst}: {e}"))))?;
    // (what their chips need checked, and fetched where the computer has it not, before a run
    // before is stopped: a slip in a .mcu.json does not end the run under way)
    // (what needs no download first: a slip is said before anything is fetched)
    mcus.iter().try_for_each(|(inst, b)| b.mcu.as_ref().map_or(Ok(()), |m| mcu_block::check(inst, m)))?;
    let downloading = || phase("download");
    let node = if mcus.is_empty() { None } else { Some(node(&downloading)?) };
    let mcus: Vec<(String, SpiceBlock, std::path::PathBuf)> = mcus.into_iter().map(|(inst, b)| {
        let fw = b.mcu.as_ref().map_or(Ok(Default::default()), |m| mcu_block::firmware(&inst, m, &downloading))?;
        Ok((inst, b, fw))
    }).collect::<Result<_, String>>()?;
    // (all blocks in one deck: ngspice holds one circuit)
    let cosim = if placed.is_empty() { None } else { Some((cosim_deck(&placed, dt, if endless { f64::MAX } else { stop + dt })?, placed)) };
    if let Some(f) = from.as_ref().filter(|f| !endless && f.t >= stop) {
        return Err(format!("the snapshot at {} s is at or past the StopTime ({} s): a later StopTime, or the run from the start", num(f.t), num(stop)));
    }
    // (from where it starts: StartTime, or the snapshot's time)
    let begin = from.as_ref().map_or(t_start, |f| f.t);
    // (its requirements' monitors: a Trigger on at the snapshot was on before it)
    let resumed = from.is_some();
    // (the snapshot's chips, each block's state's file: one by its place in the diagram's folder there)
    let states: Vec<(String, std::path::PathBuf)> = from.as_ref().map_or(vec![], |f| f.chips.iter().map(|(i, p)| {
        let p = std::path::PathBuf::from(p);
        (i.clone(), if p.is_relative() { dir.map_or(p.clone(), |d| d.join(&p)) } else { p })
    }).collect());
    if !endless && (stop - begin) / dt > MAX_SAMPLES as f64 {
        return Err(format!("experiment: {} steps (from {begin} s to StopTime {stop}, Interval {dt}) are too many", ((stop - begin) / dt) as u64));
    }
    let sigs = signals(items)?;
    // (a command line's inputs, `--set NAME=EXPR`: each an input of the diagram's, worked out from
    // its expression of time at the start and at each step's; a placed connector at its boundary, or
    // one its text declares without a placement, `Fabelica.Interfaces.RealInput W;`, fabelica#29)
    // (as the diagram is written: not the run's own inputs, a forced signal's; its bases' too, an
    // `extends` of a class with inputs, fabelica#31)
    let text = write(items).unwrap_or_default();
    let mut declared = text_inputs(&text);
    declared.extend(inherited_inputs(&text, dir, libs).into_iter().filter(|n| !declared.contains(n)).collect::<Vec<_>>());
    for (n, e) in &given.inputs {
        if !sigs.iter().any(|s| s.0.input && s.0.name == *n) && !declared.contains(n) {
            let mut names: Vec<&str> = sigs.iter().filter(|s| s.0.input).map(|s| s.0.name.as_str()).collect();
            names.extend(declared.iter().map(|d| d.as_str()).filter(|d| !names.contains(d)).collect::<Vec<_>>());
            return Err(format!("--set {n}: no input of the diagram's ({})", if names.is_empty() { "it has none".to_string() } else { format!("its inputs: {}", names.join(", ")) }));
        }
        at_time(e, t_start).map_err(|x| format!("--set {n}={e}: {x}"))?;
    }
    let given = given.clone();
    // (one start at a time: the run before is stopped and this one is the run under way at once;
    // two windows starting together leave no run that nothing reaches; done once this one's model
    // compiled: one that does not compile leaves the run before going)
    static STARTING: Mutex<()> = Mutex::new(());
    // (ids of their own, apart from ngspice's: a run here leaves ngspice's latest results valid)
    static IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 40);
    let id = IDS.fetch_add(1, Ordering::SeqCst);
    let live = Arc::new(Live { id, stop: AtomicBool::new(false), paused: AtomicBool::new(false), done: AtomicBool::new(false), pace: Mutex::new(pace.max(0.0)), pending: Mutex::new(vec![]), stepping: Mutex::new(None), abandoned: AtomicBool::new(false), loading: AtomicBool::new(false), mcu: AtomicBool::new(false), chips_asked: AtomicBool::new(false), chips: Mutex::new(None), chips_kept: std::sync::atomic::AtomicU64::new(0) });
    let (ready, started) = std::sync::mpsc::channel::<Result<(Vec<String>, Vec<String>, Vec<Shaped>, Option<[f64; 3]>), String>>();
    let signals: Vec<Signal> = sigs.iter().map(|s| s.0.clone()).collect();
    let me = live.clone();
    let tick = Arc::new(tick);
    let (fail, guard) = (tick.clone(), live.clone());
    // (the watchdog: a step that does not come back ends the run, said, and its thread is left to it;
    // rumoca's solver cannot be interrupted)
    {
        let (live, tick, ready) = (live.clone(), tick.clone(), ready.clone());
        std::thread::spawn(move || {
            while !live.done.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(100));
                // (when, where and who at once: a chip whose step ends now is not seen as the solver)
                let busy = live.stepping.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let Some((since, t, who)) = busy else { continue };
                let mcu = match &who { Some(Busy::Chip(inst)) => Some(inst.clone()), _ => None };
                let fmu = match &who { Some(Busy::Fmu(inst) | Busy::Compile(inst)) => Some(inst.clone()), _ => None };
                let compiling = matches!(who, Some(Busy::Compile(_)));
                let spice = match who { Some(Busy::Spice(id)) => Some(id), _ => None };
                let waited = since.elapsed().as_secs_f64();
                let stopped = live.stop.load(Ordering::SeqCst);
                let loading = live.loading.load(Ordering::SeqCst);
                // (a preview's, a millisecond of a run, waited for by all the previews after it: not long)
                // (a chip steps at a few times real time, a busy one at half: a step of a long
                // Interval takes it that long; each chip's step and the solver's are timed apart)
                // (an FMU's step too: its own solver over a long Interval)
                let chip = if (mcu.is_some() || fmu.is_some()) && !loading { 4.0 * dt } else { 0.0 };
                let stall = if compiling { f64::INFINITY } else if preview { PREVIEW_STALL } else if t <= begin { STALL_FIRST.max(chip) } else { STALL.max(chip) };
                if waited < stall && !(stopped && waited > 1.0) {
                    continue;
                }
                live.abandoned.store(true, Ordering::SeqCst);
                // (its chips ended: a run thread that waits for one's answer gets its end instead)
                mcu_block::kill_chips(Some(id));
                // (ngspice's step: halted if it lets itself be; else the engine is refused to
                // whoever wants it next, not waited for)
                let halted = spice.is_some_and(|id| crate::ngspice::give_up_step(id, std::time::Duration::from_secs(2)));
                // (an FMU's code runs in the run's thread: not interrupted, the run given up and its thread left to it)
                let error = if let Some(inst) = fmu {
                    let said = if stopped {
                        format!("FMU block {inst}: stopped while its FMU {}", if loading { "started" } else { "stepped" })
                    } else if loading {
                        format!("FMU block {inst}: its FMU's start has not come back after {} s and is given up", num(waited.round()))
                    } else {
                        format!("stopped at {} s: FMU block {inst}'s step from there has not come back after {} s (its FMU's own code, which cannot be interrupted): the run is given up", num(t), num(waited.round()))
                    };
                    if loading {
                        _ = ready.send(Err(said.clone()));
                    }
                    (!stopped || loading).then_some(said)
                } else if let Some(inst) = mcu {
                    let said = if stopped {
                        format!("MCU block {inst}: stopped while its emulator {}", if loading { "started" } else { "stepped" })
                    } else if loading {
                        format!("MCU block {inst}: its emulator has not started after {} s and is given up", num(waited.round()))
                    } else {
                        format!("stopped at {} s: MCU block {inst}'s step from there has not come back after {} s: its chip runs slower than the model's steps ask (a busy loop without a sleep runs at about half real time); a smaller Interval makes its steps shorter", num(t), num(waited.round()))
                    };
                    if loading {
                        _ = ready.send(Err(said.clone()));
                    }
                    (!stopped || loading).then_some(said)
                } else if loading {
                    // (ngspice's loading: asked to let go; while it does not, whoever wants the engine
                    // next is refused, not left waiting. Not yet a run for its start, which waits to
                    // hear of it: told)
                    crate::ngspice::give_up_holder(std::time::Duration::from_secs(2));
                    let said = format!("its SPICE blocks' loading has not come back after {} s and is given up: {}", num(stall), crate::ngspice::STUCK);
                    _ = ready.send(Err(said.clone()));
                    Some(said)
                } else if spice.is_some() && !halted {
                    Some(format!("stopped at {} s: its SPICE blocks' step from there has not come back after {} s: {}", num(t), num(stall), crate::ngspice::STUCK))
                } else if stopped {
                    None
                } else if spice.is_some() {
                    Some(format!("stopped at {} s: its SPICE blocks' step from there had not come back after {} s and was stopped", num(t), num(stall)))
                } else {
                    Some(format!("stopped at {} s: its step from there has not come back after {} s; the solver is stuck at that time (equations it cannot solve there, or steps without end), and the run is given up", num(t), num(stall)))
                };
                // (over once it is said, and also where saying it fails)
                let _over = Over { live: live.clone(), watchdog: true };
                tick(Tick { id, t, values: vec![], done: true, error, overruns: 0, log: vec![] });
            }
        });
    }
    let libs = libs.to_vec(); // (the thread's own)
    let forced = forces.clone(); // (the thread's own)
    // (the diagram's own file, as a check has it: its text is the editor's, saved or not)
    let own = dir.map(|d| d.join(format!("{}.mo", name.rsplit('.').next().unwrap_or(&name))));
    std::thread::spawn(move || {
      // (over when this thread ends, however: a panic while it says its end must not hang Stop or
      // the next run, which wait for it; one the watchdog gave up never comes here, and is over by it)
      let _over = Over { live: guard.clone(), watchdog: false };
      // (a panic in rumoca or ngspice: the run ends as one does, said, not hanging Stop or the next run)
      let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let live = me;
        let t0 = from.as_ref().map_or(t_start, |f| f.t);
        let was = |n: &str| from.as_ref().and_then(|f| f.values.iter().find(|v| v.0 == n)).map(|v| v.1);
        let mut inputs: Vec<(String, f64)> = sigs.iter().filter(|s| s.0.input && !given.written.contains(&s.0.name)).map(|s| (s.0.name.clone(), was(&s.0.name).unwrap_or(s.1))).collect();
        for (n, e) in given.inputs.iter().filter(|(n, _)| !given.written.contains(n)) {
            let v = at_time(e, t0).unwrap_or(0.0);
            match inputs.iter_mut().find(|i| i.0 == *n) {
                Some(i) => i.1 = v,
                // (one its text declares without a placement: an input of the run too)
                None => inputs.push((n.clone(), v)),
            }
        }
        // (the switches and values that force signals by hand: off, 0)
        inputs.extend(forced.iter().flat_map(|(to, _)| { let (f, v) = force_inputs(to); [(f, 0.0), (v, 0.0)] }));
        // (a block's outputs: 0 until ngspice has stepped)
        let ext = block_outs;
        // (the session is made here: it stays on this thread)
        let roots = roots_with_library(&root, &libs);
        // (what rumoca warned of, compiling and building the simulation: said in the run's log)
        let mut warned: Vec<String> = Vec::new();
        _ = rumoca_sim::take_warnings();
        // (as the check compiled it, or the run before: nothing to compile then; while the check
        // of this text still compiles, that is waited for)
        phase("compile");
        let mut compiled = compile_kept(&roots, libs.iter().chain(&root), own.as_deref(), &model, &all, &source, false);
        let mut shaped = shaped;
        // (refused, with what reads its parts' parameters, `shape3d__k = b[1].L` of an empty `b[n]`:
        // compiled without; an error of the model's own is said as that compile says it)
        // ponytail: any error tried again without them (rumoca's says nothing of `shape3d__` there):
        // a broken model of looks compiles twice; a refused text remembered if that is slow
        let plain = compiled.as_ref().err().and(plain).and_then(|(items, dir)| prepare_with(&items, dir.as_deref(), &libs, true, &LinPlan { plain: true, ..Default::default() }).ok()).map(|p| {
            let (all, model) = p.compiled();
            let all = if written.is_empty() { all } else { given_in_text(&all, &model, &given.inputs).map_or(all.clone(), |w| w.0) };
            ((all, model), p.source())
        });
        if let (Err(e), Some(((all, model), source))) = (&compiled, &plain) {
            let why = said(&format!("{e:#}")).lines().next().unwrap_or_default().to_string();
            compiled = compile_kept(&roots, libs.iter().chain(&root), own.as_deref(), model, all, source, false);
            // (its parts drawn all the same, each of its file's own values; its World's up, `shape3d__n`,
            // the plain text's too)
            if compiled.is_ok() {
                warned.push(match shaped.parts.is_empty() {
                    true => format!("3D view: its World's up not read: the compiled model refused the variable that reads it ({why})"),
                    false => format!("3D view: its parts drawn of their files' own values, not their parameters: the compiled model refused the variables that read them ({why})"),
                });
                shaped.parts.iter_mut().for_each(|p| p.2.clear());
                // (the material flow reads its parts' sizes and speeds there too: their defaults instead)
                if !flows.is_empty() {
                    warned.push(format!("material flow: its parts' parameters not read, their defaults taken: the compiled model refused the variables that read them ({why})"));
                }
            }
        }
        let session = compiled.map_err(|e| [said(&format!("{e:#}"))].into_iter().chain(broken).collect::<Vec<_>>().join("\n")).and_then(|c| {
            warned.extend(c.warnings.iter().map(|w| format!("warning[{}]: {}", w.code.as_deref().unwrap_or("rumoca"), said(&w.message))));
            phase("build");
            // (the explicit solver: rumoca 0.10.4's implicit ones stop on plants like TankWithPlc with a sampler error)
            // a snapshot's values of the model's states are its start values; the rest follows from them
            // ponytail: rumoca does not list a model's states: it names what is none, one refusal
            // at a time (a session each: milliseconds); a list of states, once rumoca gives one
            let states: Vec<(String, f64)> = from.iter().flat_map(|f| f.values.iter()).filter(|(n, _)| !inputs.iter().any(|i| i.0 == *n)).cloned().collect();
            let opts = rumoca_sim::SimOptions { t_start: t0, t_end: stop.max(t0 + dt), initial_inputs: inputs.iter().chain(&ext).cloned().collect(), solver_mode: solver, backend_options: solver_opts.clone(), param_overrides: given.params.clone(), ..Default::default() };
            session_from(&c, opts, states)
        });
        // (ngspice's side: loaded now; a schematic that does not netlist ends the run before it starts)
        // (only once the model is there: the run before stops and this one is under way; then its
        // ngspice side, the run before's no longer stepping; a model that does not compile leaves
        // that run, and ngspice's results, alone)
        let session = session.and_then(|s| {
            // (too many values to record: said before the run before is stopped)
            // (what it records, as below: not what reads its looks' parameters, read once; a look of many
            // fasteners or profiles asks thousands of them)
            let n = s.variable_names().iter().filter(|n| recorded(n)).count() + inputs.iter().filter(|i| !s.variable_names().contains(&i.0) && recorded(&i.0)).count();
            if !endless && ((stop - t0) / dt + 1.0) * n as f64 > MAX_VALUES as f64 {
                // (what would fit, said: the Interval is what records, not what the solver steps by)
                let fits = (stop - t0) * n as f64 / MAX_VALUES as f64;
                return Err(format!("experiment: {} steps of {n} variables are too many to record (StopTime {stop}, Interval {dt}): an Interval of {} s or more fits", ((stop - t0) / dt) as u64, num(fits * 1.01)));
            }
            {
                let _one = STARTING.lock().unwrap_or_else(|e| e.into_inner());
                // (its start gave up waiting meanwhile, and said so: this is no run any more)
                if live.abandoned.load(Ordering::SeqCst) {
                    return Err("given up".into());
                }
                stop_runs_of(owner);
                LIVE.lock().unwrap_or_else(|e| e.into_inner()).push((owner, live.clone()));
            }
            match &cosim {
                Some((deck, placed)) => {
                    // (under way, and ngspice loads its deck: watched as its first step is, so that
                    // a loading that does not come back ends the run, said, and holds no other
                    // start that waits for this one to stop)
                    phase("spice");
                    live.loading(true);
                    live.watch(t0, None);
                    let st = crate::ngspice::Stepper::start(deck);
                    live.unwatch();
                    live.loading(false);
                    st.map(|stepper| (s, Some(SpiceSide { stepper, placed: placed.clone(), t0 }))).map_err(|e| format!("SPICE block: {e}"))
                }
                None => Ok((s, None)),
            }
        });
        let (mut s, spice) = match session {
            Ok(s) => s,
            Err(e) => {
                live.done.store(true, Ordering::SeqCst);
                return void(ready.send(Err(e)));
            }
        };
        // (its start gave up waiting while its SPICE blocks loaded, and said so: nothing is
        // recorded or reported of it; its stepper goes, and ngspice with it is free again)
        if live.abandoned.load(Ordering::SeqCst) {
            live.done.store(true, Ordering::SeqCst);
            return;
        }
        // (the sides stepped beside the model: its SPICE blocks' co-simulation, its MCU blocks' chips)
        let mut sides: Vec<Box<dyn Side>> = vec![];
        if let Some(spice) = spice {
            sides.push(Box::new(spice));
        }
        // (the MCU blocks' chips, each in its emulator's process, from power-on: McuSide::start)
        if let Some(node) = &node {
            phase("mcu");
            let started = McuSide::start(&mcus, node, id, t0, preview, &live, &states);
            if live.abandoned.load(Ordering::SeqCst) {
                return; // (given up meanwhile: said already)
            }
            match started {
                Ok(side) => sides.push(Box::new(side)),
                // (its chips ended, their classes' ports and flashes free before it counts as over)
                Err(e) => {
                    live.done.store(true, Ordering::SeqCst);
                    return void(ready.send(Err(e)));
                }
            }
        }
        // (the FMU blocks' FMUs, each its own library and instance, from their start: their
        // parameters and inputs the model's, their outputs the model's inputs from there, FmuSide::start)
        if !fmus.is_empty() {
            phase("fmu");
            let started = super::fmu_block::FmuSide::start(&fmus, &mut s, t0, id, &live);
            if live.abandoned.load(Ordering::SeqCst) {
                return; // (given up meanwhile: said already)
            }
            match started {
                Ok(side) => sides.push(Box::new(side)),
                Err(e) => {
                    sides.iter_mut().for_each(|x| _ = x.finish());
                    live.done.store(true, Ordering::SeqCst);
                    return void(ready.send(Err(e)));
                }
            }
        }
        // (the inputs too, where the solver does not list them: a snapshot holds them)
        let mut names: Vec<String> = s.variable_names().to_vec();
        let extra: Vec<String> = inputs.iter().map(|i| i.0.clone()).filter(|n| !names.contains(n)).collect();
        names.extend(extra);
        // (the switches that force signals: not the model's variables to plot or keep)
        // (a forceable part's switches too, `tank.force__level`)
        // (nor a dead time's cut for a linearization, `dead.lin__w`)
        // (nor what reads the parameters of its parts of a 3D look, `shape3d__3`: read once, below)
        // (nor the material flow's inputs, `flow__bin__count`: the parts' own outputs say them; nor the MQTT blocks')
        names.retain(|n| recorded(n));
        // (its parts of a 3D look and their parameters' values, as the compiled model has them at the start)
        // (all at once, as `sample` reads them: rumoca's `get` works out every value for each name)
        let at_start = s.state().map(|st| st.values).unwrap_or_default();
        let get = |n: &str| at_start.get(n).copied().or_else(|| s.get(n).ok().flatten());
        let value = |v: &str, array: bool| match array {
            // (given in numbers in the model's text: those)
            _ if v.starts_with('=') => serde_json::from_str(&v[1..]).ok(),
            false => get(v).filter(|x| x.is_finite()).map(serde_json::Value::from),
            // (one not worked out, NaN, would be a null: none, the file's own)
            true => Some((1..).map_while(|i| get(&format!("{v}[{i}]"))).collect::<Vec<f64>>()).filter(|a| a.iter().all(|x| x.is_finite())).map(serde_json::Value::from),
        };
        // (an enumeration's: its literal, by its number)
        let literal = |x: serde_json::Value, l: &[String]| match x.as_f64() {
            Some(k) if !l.is_empty() => l.get((k as usize).wrapping_sub(1)).map(|t| serde_json::Value::from(t.as_str())),
            _ => Some(x),
        };
        let shapes: Vec<Shaped> = shaped.parts.iter().map(|(inst, shape, asks, skipped)| Shaped {
            inst: inst.clone(),
            shape: shape.clone(),
            values: asks.iter().filter_map(|(n, v, array, l)| Some((n.clone(), literal(value(v, *array)?, l)?))).collect(),
            skipped: skipped.clone(),
        }).collect();
        let up = shaped.world.as_ref().map(|w| [1, 2, 3].map(|i| get(&format!("{w}[{i}]")))).and_then(|n| Some([n[0]?, n[1]?, n[2]?]));
        // (its material flow, Rapier's world of its flow parts: their frames as the session has them
        // at the start, their sizes as their looks, fabelica#29; a preview's none, as its other sides)
        if !preview {
            // (a source, sink or barrier it does not take, in an array of a size the compile works out, a
            // conditional or an outer one: said, not left to read 0 without a word)
            // ponytail: a part without outputs left out (a Conveyor, RotaryTable, LinearAxis, Swivel,
            // StarWheel, Guide, LeadIn, Channel, GuideRing, Plate, Gripper, Fixture) is not said (no Flow… variable to find it by); its
            // class in ShapeAsks' parts would tell
            // ponytail: by the Flow… variables' names: a part of the user's own with a variable of that
            // name is taken for one left out; its class passed from prepare.rs would tell
            let left: Vec<&str> = names.iter().filter_map(|n| n.strip_suffix(".FlowCount").or_else(|| n.strip_suffix(".FlowBlocked")).or_else(|| n.strip_suffix(".FlowPresent"))).filter(|i| !flows.iter().any(|f| f.inst == *i)).collect();
            if !left.is_empty() {
                warned.push(match library {
                    // (a library class's copy runs as the library has it, without the run's inputs)
                    true => format!("material flow: none in a copy of a library's class, which runs as the library has it: {} read 0", left.join(", ")),
                    false => format!("material flow: {} left out, their outputs 0: it takes the parts at any depth of the model (inside its stations, in arrays, inherited), not one in an array whose size is an expression to work out, a conditional or an outer one, a protected one inside a part, one inside a component declared in a list (`Station a, b;`), and only where a WorkpieceSource is among them", left.join(", ")),
                });
            }
            match super::flow::FlowSide::start(&flows, &get, &shapes, up, t0, id, owner, given.seed, given.warmup) {
                Ok(Some(side)) => sides.push(Box::new(side)),
                // (none: the run before's workpieces let go, as RUN lets its values go; not kept for days)
                Ok(None) => super::flow::forget(owner),
                Err(e) => {
                    // (the sides started before ended: an MCU block's chips, their ports and flashes free)
                    sides.iter_mut().for_each(|x| _ = x.finish());
                    live.done.store(true, Ordering::SeqCst);
                    return void(ready.send(Err(format!("material flow: {e}"))));
                }
            }
            // (a Subscribe or Connection left out, by its variable: said, as the material flow's parts are)
            // ponytail: a Publish left out is not (no variable of its own to find it by)
            let mqtt_left: Vec<&str> = names.iter().filter_map(|n| n.strip_suffix(".MqttValue").or_else(|| n.strip_suffix(".MqttConnected"))).filter(|i| !mqtts.iter().any(|m| m.inst == *i)).collect();
            if !mqtt_left.is_empty() {
                warned.push(match library {
                    true => format!("MQTT: none in a copy of a library's class, which runs as the library has it: {} read 0", mqtt_left.join(", ")),
                    false => format!("MQTT: {} left out, their outputs 0: it takes the blocks at any depth of the model, not a conditional one, an outer one, a protected one inside a part, one in an array whose size is an expression to work out", mqtt_left.join(", ")),
                });
            }
            // (its MQTT blocks over the Coupling's broker, fabelica#40: connected in the background, the
            // run under way at once)
            if !mqtts.is_empty() {
                match &given.mqtt {
                    Some(b) => match mqtts.iter().find_map(|p| p.bad.clone()).map_or_else(|| super::mqtt::MqttSide::start(&mqtts, b), Err) {
                        Ok(side) => sides.push(Box::new(side)),
                        Err(e) => {
                            sides.iter_mut().for_each(|x| _ = x.finish());
                            live.done.store(true, Ordering::SeqCst);
                            return void(ready.send(Err(e)));
                        }
                    },
                    None => warned.push(format!("MQTT: {} MQTT block{} of the model's, MQTT is off (Coupling): nothing sent, a Subscribe's value 0", mqtts.len(), if mqtts.len() == 1 { "" } else { "s" })),
                }
            }
        }
        // (which of the recorded names is an input, and which: found once, not each name in the inputs
        // each step, 6057 names by some 60 inputs in B1's)
        let col_input: Vec<Option<usize>> = names.iter().map(|n| inputs.iter().position(|i| i.0 == *n)).collect();
        let sample = |s: &rumoca_sim::SimulationSession, rec: &mut Record, inputs: &[(String, f64)]| {
            rec.time.push(s.time());
            // (the recorded values at once, those alone (rumoca's selected_values; not each by `get`, which
            // works them all out for each name: TankWithPlc's 225 names a step made a run of it a hundred
            // times slower; nor all of them in a map by name, a quarter of B1's run))
            let all = s.selected_values(&rec.names).unwrap_or_default();
            for (k, (c, name)) in rec.cols.iter_mut().zip(&rec.names).enumerate() {
                c.push(col_input.get(k).copied().flatten().and_then(|i| inputs.get(i)).map(|i| i.1).or_else(|| all.get(k).copied().flatten()).or_else(|| s.get(name).ok().flatten()).unwrap_or(f64::NAN));
            }
        };
        let mut rec = Record { id, time: vec![], names: names.clone(), cols: names.iter().map(|_| vec![]).collect(), inputs: inputs.iter().map(|i| i.0.clone()).collect(), shown: vec![] };
        sample(&s, &mut rec, &inputs);
        {
            let mut run = RUN.lock().unwrap_or_else(|e| e.into_inner());
            // (given up just now: under the records' lock, as its start says so under it; the
            // run before keeps its results)
            if live.abandoned.load(Ordering::SeqCst) {
                drop(run);
                live.done.store(true, Ordering::SeqCst);
                return;
            }
            run.retain(|(o, _)| *o != owner);
            run.push((owner, rec));
        }
        let mut log = vec![format!("rumoca: {name}, {} variables, steps of {} s{}", names.len(), num(dt), if endless { " until stopped".into() } else { format!(" to {} s", num(stop)) })];
        for side in &sides {
            log.extend(side.started(t0 > t_start));
        }
        // (each once: a session made again after a refused start value warns again)
        for w in warned.drain(..).chain(rumoca_sim::take_warnings()) {
            if !log.contains(&w) {
                log.push(w);
            }
        }
        // (the inputs a part or signal is forced by by hand: fabelica's own, not said)
        log.extend(inputs.iter().filter(|(n, _)| !n.split('.').any(|s| s.starts_with("force__") || s.starts_with("forceval__"))).map(|(n, v)| format!("input {n} = {}", num(*v))));
        void(ready.send(Ok((names, log, shapes, up))));

        let report = |s: &rumoca_sim::SimulationSession, inputs: &[(String, f64)], done: bool, error: Option<String>, overruns: u64, log: &mut Vec<String>| {
            let values = sigs.iter().map(|(sig, _)| match inputs.iter().find(|i| i.0 == sig.name) {
                Some(i) => i.1,
                None => s.get(&sig.name).ok().flatten().unwrap_or(f64::NAN),
            }).collect();
            tick(Tick { id, t: s.time(), values, done, error, overruns, log: std::mem::take(log) });
        };
        let (mut k, mut overruns, mut error) = (0u64, 0u64, None);
        let (mut due, mut told) = (std::time::Instant::now(), std::time::Instant::now());
        let mut shown_paused: Vec<(String, f64)> = vec![];
        // (what the run says for its log between its reports: its sides', its own)
        let mut said: Vec<String> = vec![];
        // (its requirements watched from its start on: by the values it records; a preview's not)
        let mut watched = (!preview && !(reqs.is_empty() && unwatched.is_empty())).then(|| super::requirements::Watched::new(&reqs, resumed, &unwatched));
        if let Some(w) = watched.as_mut() {
            said.extend(w.sample(&mut s));
        }
        // (the last step ends at StopTime: shorter where Interval does not divide the run)
        let steps = ((stop - t0) / dt - 1e-9).ceil().max(0.0);
        // (the solver's counts, this thread's: from here, the run's own)
        rumoca_sim::reset_step_counts();
        // (a command line's own times, --at, --every: steps of their own between the Interval's,
        // so that its values there are the solver's, fabelica#31; not with SPICE, MCU or FMU blocks,
        // which step by the Interval)
        let mut extra: Vec<f64> = given.times.iter().copied().filter(|x| *x > t0 && *x < stop).collect();
        extra.sort_by(f64::total_cmp);
        extra.dedup();
        if !extra.is_empty() && !sides.is_empty() {
            // (said where one is between the Interval's steps: one on a step is that step's own)
            if extra.iter().any(|x| ((x - t0) / dt - ((x - t0) / dt).round()).abs() > 1e-6) {
                said.push(format!("the times asked between the steps: a diagram with SPICE, MCU or FMU blocks or a material flow steps by its Interval ({} s), its values there the next step's", num(dt)));
            }
            extra.clear();
        }
        let mut ei = 0usize;
        while !live.stop.load(Ordering::SeqCst) && !live.abandoned.load(Ordering::SeqCst) && (endless || (k as f64) < steps) {
            if live.paused.load(Ordering::SeqCst) {
                // (a snapshot's chips asked for while paused: kept at once)
                if live.chips_asked.swap(false, Ordering::SeqCst) {
                    said.extend(keep_chips(&mut sides, s.time(), &live));
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
                due = std::time::Instant::now();
                // (an input set while paused shows at once)
                let set: Vec<_> = live.pending.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect();
                if !set.is_empty() && set != shown_paused && told.elapsed().as_millis() >= 50 {
                    shown_paused = set.clone(); // (said once: not every 50 ms of a long pause)
                    let mut shown = inputs.clone();
                    set.iter().for_each(|(n, v)| shown.iter_mut().filter(|i| i.0 == *n).for_each(|i| i.1 = *v));
                    report(&s, &shown, false, None, overruns, &mut said);
                    told = std::time::Instant::now();
                }
                continue;
            }
            let mut set: Vec<(String, f64)> = std::mem::take(&mut *live.pending.lock().unwrap_or_else(|e| e.into_inner()));
            // (a command line's inputs at this step's start, where they changed)
            set.extend(given.inputs.iter().filter(|(n, _)| !given.written.contains(n)).filter_map(|(n, e)| at_time(e, s.time() + 1e-9 * s.time().abs().max(1.0)).ok().filter(|v| inputs.iter().any(|i| i.0 == *n && i.1 != *v)).map(|v| (n.clone(), v))));
            for (n, v) in set {
                if let Some(i) = inputs.iter_mut().find(|i| i.0 == n) {
                    i.1 = v;
                    if let Err(e) = s.set_input(&n, v) {
                        error = Some(format!("input {n}: {e}"));
                    }
                }
            }
            let grid = if endless { t0 + (k + 1) as f64 * dt } else { (t0 + (k + 1) as f64 * dt).min(stop) };
            let near = |x: f64| 1e-9 * x.abs().max(1.0);
            while extra.get(ei).is_some_and(|x| *x <= s.time() + near(s.time())) {
                ei += 1;
            }
            let to = match extra.get(ei) {
                Some(&x) if x < grid - near(grid) => x,
                _ => {
                    k += 1;
                    grid
                }
            };
            if endless {
                s.ensure_end_time(to + dt);
            }
            // (watched while it computes: a step that does not come back ends the run)
            *live.stepping.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), s.time(), None));
            // (the sides over this step, from the model's values at its start; their results the
            // model's inputs for it)
            for side in sides.iter_mut() {
                let stepped = side.step(&mut s, to, &live);
                said.extend(side.said());
                if let Err(e) = stepped {
                    error = Some(e);
                    break;
                }
            }
            if error.is_some() {
                break;
            }
            if let Err(e) = s.advance_to(to) {
                error = Some(format!("stopped at {} s: {e}", num(s.time())));
            }
            *live.stepping.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if live.abandoned.load(Ordering::SeqCst) {
                return; // (given up meanwhile: said already)
            }
            if error.is_some() {
                break;
            }
            // (the model's own end, a terminate(..): said with its message; nothing is sampled
            // after it, a session that ended stands where it ended and has no values there)
            if let Some(end) = s.termination() {
                error = Some(format!("ended by the model at {} s: {}", num(end.time), end.message));
                break;
            }
            {
                let mut run = RUN.lock().unwrap_or_else(|e| e.into_inner());
                match run.iter_mut().map(|(_, r)| r).find(|r| r.id == id) {
                    Some(rec) if rec.time.len() < MAX_SAMPLES && (rec.time.len() + 1) * rec.names.len() <= MAX_VALUES => sample(&s, rec, &inputs),
                    // (until stopped: its oldest tenth goes, a real-time run goes on for days)
                    Some(rec) if endless => {
                        let k = rec.time.len() / 10 + 1;
                        rec.time.drain(..k.min(rec.time.len()));
                        rec.cols.iter_mut().for_each(|c| _ = c.drain(..k.min(c.len())));
                        sample(&s, rec, &inputs);
                    }
                    Some(rec) => error = Some(format!("stopped at {} s: {} steps of {} variables recorded, the most a run holds", num(s.time()), rec.time.len(), rec.names.len())),
                    None => break, // (another run's results took its place)
                }
            }
            if let Some(w) = watched.as_mut() {
                said.extend(w.sample(&mut s));
            }
            // (what the sides do between steps: an MCU block's chip restarted from a program saved
            // meanwhile, McuSide::between)
            for side in sides.iter_mut() {
                let done = side.between(s.time(), &live);
                said.extend(side.said());
                if let Err(e) = done {
                    error = Some(e);
                    break;
                }
            }
            if error.is_some() {
                break;
            }
            // (a snapshot's chips asked for: kept now, at this step's end, the time recorded last)
            if live.chips_asked.swap(false, Ordering::SeqCst) {
                said.extend(keep_chips(&mut sides, s.time(), &live));
            }
            let pace = *live.pace.lock().unwrap_or_else(|e| e.into_inner());
            if pace <= 0.0 {
                due = std::time::Instant::now(); // (unpaced: paced later, from then on, no overrun counted for the time before)
            } else {
                due += std::time::Duration::from_secs_f64(dt / pace);
                let now = std::time::Instant::now();
                if due > now {
                    // (in short naps: a stop, a pause, another pace are taken at once, not after a long step)
                    while !live.stop.load(Ordering::SeqCst) && !live.paused.load(Ordering::SeqCst) && *live.pace.lock().unwrap_or_else(|e| e.into_inner()) == pace {
                        // (a snapshot's chips asked for while it waits for its next step: kept at once, nothing changed since)
                        if live.chips_asked.swap(false, Ordering::SeqCst) {
                            said.extend(keep_chips(&mut sides, s.time(), &live));
                        }
                        let left = due.saturating_duration_since(std::time::Instant::now());
                        if left.is_zero() {
                            break;
                        }
                        std::thread::sleep(left.min(std::time::Duration::from_millis(20)));
                    }
                } else if now - due > std::time::Duration::from_millis(200) {
                    overruns += 1; // (too slow for this pace: not caught up later in a burst)
                    due = now;
                }
            }
            if told.elapsed().as_millis() >= 50 {
                report(&s, &inputs, false, None, overruns, &mut said);
                told = std::time::Instant::now();
            }
        }
        if live.abandoned.load(Ordering::SeqCst) {
            return; // (given up by the watchdog: said already)
        }
        // (its chips' states at its end, kept for a snapshot taken after it: fabelica#18; some 0.1 s a chip.
        // What it says not said: a chip not kept now ended before, which the run said then. Not after an
        // error: its chips may have stepped past the model's last sample, a snapshot of them out of step)
        if live.mcu.load(Ordering::SeqCst) && error.is_none() {
            keep_chips(&mut sides, s.time(), &live);
        } else if let Some((_, files)) = live.chips.lock().unwrap_or_else(|e| e.into_inner()).take() {
            // (nor one kept before it, an earlier snapshot's: a snapshot after it is of its last values)
            files.iter().for_each(|(_, f)| _ = std::fs::remove_file(f));
        }
        // (the sides' last lines, all they said; what they hold let go before it counts as over: a
        // run started at once, waiting for that, takes them)
        for side in sides.iter_mut() {
            said.extend(side.finish());
        }
        sides.clear();
        // (its requirements' verdicts: in its log and kept by its id, --mo-run's `requirements`)
        if let Some(w) = watched.take() {
            let (verdicts, lines) = w.finish();
            said.extend(lines);
            super::requirements::keep_verdicts(id, verdicts);
        }
        // (what its solver did, fabelica#29: in its log and kept by its id, --mo-run's `stats`)
        let stats = RunStats::now();
        said.push(stats.said());
        keep_stats(id, stats);
        // (its last report before it counts as over: a stop waits for it, and for what it ends, its coupling)
        report(&s, &inputs, true, error, overruns, &mut said);
        live.done.store(true, Ordering::SeqCst);
      }));
      if let Err(p) = ran {
          let what = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
          fail(Tick { id, t: f64::NAN, values: vec![], done: true, error: Some(format!("the simulation stopped: {what}")), overruns: 0, log: vec![] });
          guard.done.store(true, Ordering::SeqCst);
      }
    });
    let limit = compiling_limit();
    let ended = || "the simulation thread ended".to_string();
    let (names, log, shapes, up) = match started.recv_timeout(std::time::Duration::from_secs_f64(limit)) {
        Ok(r) => r?,
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(ended()),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            // (under the start's lock: either it is under way by now, or it never will be)
            let one = STARTING.lock().unwrap_or_else(|e| e.into_inner());
            let under_way = lives().iter().any(|(_, l)| l.id == id);
            if !under_way {
                // (no run: over for its watchdog too, which else waits for an end that never comes)
                live.abandoned.store(true, Ordering::SeqCst);
                live.done.store(true, Ordering::SeqCst);
                return Err(format!("the model's compiling has not come back after {} s and is given up: the compiler does not get through this model. The run before, if one is under way, goes on", num(limit)));
            }
            drop(one);
            // (compiled and under way, its start not yet said: what is left, its SPICE blocks'
            // loading, has the same time again, no more)
            match started.recv_timeout(std::time::Duration::from_secs_f64(limit)) {
                Ok(r) => r?,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(ended()),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    live.stop.store(true, Ordering::SeqCst);
                    {
                        // (under the records' lock: its record is not there yet and will not be, or
                        // it is and goes)
                        let mut run = RUN.lock().unwrap_or_else(|e| e.into_inner());
                        live.abandoned.store(true, Ordering::SeqCst);
                        run.retain(|(_, r)| r.id != id);
                    }
                    live.done.store(true, Ordering::SeqCst);
                    LIVE.lock().unwrap_or_else(|e| e.into_inner()).retain(|(_, l)| l.id != id);
                    mcu_block::kill_chips(Some(id)); // (a chip's start that never answers: its thread gets its end)
                    return Err(format!("the run's start has not come back {} s after its model compiled and is given up (its SPICE blocks' loading: if ngspice does not come back at all, SPICE runs are refused until fabelica is restarted)", num(limit)));
                }
            }
        }
    };
    Ok(Started { units, id, names, signals, log, forces, shapes, up, msl })
}

/// A session of `dae` from `states` (a trim's, a snapshot's): those rumoca takes as the model's
/// states its start values, the rest left out: a run from a snapshot, the APC's and the
/// identification's sessions.
// ponytail: rumoca does not list a model's states: it names what is none, one refusal at a time
// (a session each: milliseconds); a list of states, once rumoca gives one
pub fn session_from(c: &rumoca::CompilationResult, opts: rumoca_sim::SimOptions, states: Vec<(String, f64)>) -> Result<rumoca_sim::SimulationSession, String> {
    let dae = &c.dae;
    let mut states = states;
    // (rumoca names the model's states in one probe; what it refuses after that, one by one)
    if !states.is_empty() {
        if let Ok(p) = rumoca_sim::eval_dae_at(dae, &opts, &[], opts.t_start) {
            states.retain(|(n, _)| p.state_names.contains(n));
        }
    }
    loop {
        match rumoca_sim::SimulationSession::new(dae, rumoca_sim::SimOptions { start_overrides: states.clone(), ..opts.clone() }) {
            Ok(s) => return Ok(s),
            Err(e) => {
                let text = e.to_string();
                let none = text.strip_suffix(" is not a state of this model").map(|n| n.trim_matches('`').to_string());
                match none.and_then(|n| states.iter().position(|s| s.0 == n)) {
                    Some(k) => _ = states.swap_remove(k),
                    None => return Err(text),
                }
            }
        }
    }
}

pub(super) fn void<T>(_: T) {}

/// Run `id`'s record among the runs', if it is still kept.
fn record(run: &[(u64, Record)], id: u64) -> Option<&Record> {
    run.iter().map(|(_, r)| r).find(|r| r.id == id)
}

/// The runs under way, or over and not yet replaced: whose each is.
pub(super) fn lives() -> Vec<(u64, Arc<Live>)> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Stop `owner`'s run under way, if any, and wait for its end (its results stay until its next run's).
fn stop_runs_of(owner: u64) {
    let mine: Vec<Arc<Live>> = lives().into_iter().filter(|(o, _)| *o == owner).map(|(_, l)| l).collect();
    mine.iter().for_each(|l| stop_one(l));
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).retain(|(_, l)| !mine.iter().any(|m| Arc::ptr_eq(m, l)));
}

/// A preview's run (`slot`, see [look_preview]) stopped, its results dropped: its window is gone.
pub fn end_preview(slot: u64) {
    asked(slot, true); // (one under way: ended once it is there)
    end_runs_of(u64::MAX - slot);
}

/// `owner` is gone (its thread ended): its run stopped, its results dropped.
fn end_runs_of(owner: u64) {
    stop_runs_of(owner);
    RUN.lock().unwrap_or_else(|e| e.into_inner()).retain(|(o, _)| *o != owner);
    super::flow::forget(owner);
}

/// How far a time may be off a recorded one and still be it: a rounding's, relative (a run of
/// nanosecond steps has its samples apart).
// ponytail: relative, so a run whose step is below 1e-12 of its time (StartTime 1e7 s, steps under
// 10 µs) has samples inside it and shows one ahead; bound it by the samples' spacing if such runs come.
fn near(t: f64) -> f64 {
    1e-12 * t.abs()
}

/// The sample of a run shown at time `at`: the last recorded at or before it (a rounding below one:
/// that one; before its start: its first); none, its last. A column a step short while it runs: its last.
fn sample(rec: &Record, at: Option<f64>, col: &[f64]) -> Option<f64> {
    let k = at.map_or(usize::MAX, |t| rec.time.partition_point(|x| *x <= t + near(t)).saturating_sub(1));
    col.get(k).or(col.last()).copied()
}

/// The values of run `id`'s variables of a component (`inst.`…; none: the model's own, top-level
/// ones) at time `at` (none: as last recorded): what a faceplate and the inspector show.
pub fn values(id: u64, inst: &str, at: Option<f64>) -> Vec<(String, f64)> {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(rec) = record(&run, id) else { return vec![] };
    let own = |n: &str| if inst.is_empty() { !n.contains('.') } else { n.strip_prefix(inst).is_some_and(|r| r.starts_with('.')) };
    // (not Modelica.Fluid's bookkeeping: a port's outflow enthalpy and composition, a two-port's
    // medium states; the Variables panel has them)
    let shown = |n: &str| !n.split('.').any(|s| s.split('[').next().is_some_and(|s| s.ends_with("_outflow") || s == "state_a" || s == "state_b"));
    rec.names.iter().zip(&rec.cols).filter(|(n, _)| own(n) && shown(n)).filter_map(|(n, c)| sample(rec, at, c).map(|v| (n.clone(), v))).collect()
}

/// A display's picture in run `id` from time `t` on (fabelica#16, [`super::cosim::McuSide`]): one before
/// the run's first sample now (an endless run drops its oldest) kept as what it showed then.
pub(super) fn show(id: u64, inst: &str, t: f64, bytes: Vec<u8>) {
    let mut run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(rec) = run.iter_mut().map(|r| &mut r.1).find(|r| r.id == id) else { return };
    let first = rec.time.first().copied().unwrap_or(f64::NEG_INFINITY);
    let k = match rec.shown.iter().position(|s| s.0 == inst) {
        Some(k) => k,
        None => (rec.shown.push((inst.to_string(), vec![])), rec.shown.len() - 1).1,
    };
    let frames = &mut rec.shown[k].1;
    let old = frames.iter().take_while(|f| f.0 <= first).count().saturating_sub(1);
    frames.drain(..old);
    // (at most 4096 a display, some 4 MB of an OLED's: the history so far thinned to every other picture
    // whenever it is full, a long run's whole in less detail)
    if frames.len() >= 4096 {
        let mut k = 0;
        frames.retain(|_| (k += 1, k % 2 == 1).1);
    }
    frames.push((t, bytes));
}

/// What the displays `insts` showed in run `id` at time `at` (none: last), their pictures' bytes.
pub fn shown(id: u64, insts: &[String], at: Option<f64>) -> Vec<Option<Vec<u8>>> {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(rec) = record(&run, id) else { return vec![None; insts.len()] };
    insts.iter().map(|i| {
        let frames = &rec.shown.iter().find(|s| &s.0 == i)?.1;
        let k = at.map_or(frames.len(), |t| frames.partition_point(|f| f.0 <= t + near(t)));
        frames.get(k.checked_sub(1)?).map(|f| f.1.clone())
    }).collect()
}

/// The run's values of `names` at time `at` (none: the last; a running diagram's dynamic graphics:
/// `tank.level`, `v101.y`); one not recorded (a parameter), none.
pub fn pick(id: u64, names: &[String], at: Option<f64>) -> Vec<Option<f64>> {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(rec) = record(&run, id) else { return vec![None; names.len()] };
    let ix: std::collections::HashMap<&str, usize> = rec.names.iter().enumerate().map(|(k, n)| (n.as_str(), k)).collect();
    names.iter().map(|n| ix.get(n.as_str()).and_then(|k| sample(rec, at, &rec.cols[*k]))).collect()
}

/// The least and the greatest value of `names` over run `id`'s samples after time `after` (none: all;
/// a heat line's color scale, gathered as the run goes: only what it recorded since, by time, as an
/// endless run drops its oldest), and its last time now; one not recorded, or of no finite value
/// there, none.
pub fn range(id: u64, names: &[String], after: Option<f64>) -> (Vec<Option<(f64, f64)>>, Option<f64>) {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(rec) = record(&run, id) else { return (vec![None; names.len()], after) };
    // (from the time asked last on, its own samples again: an event's second of one time, recorded since, is one)
    let from = after.map_or(0, |t| rec.time.partition_point(|x| *x < t));
    let ix: std::collections::HashMap<&str, usize> = rec.names.iter().enumerate().map(|(k, n)| (n.as_str(), k)).collect();
    let of = |c: &[f64]| c.iter().filter(|v| v.is_finite()).fold(None, |r: Option<(f64, f64)>, &v| Some(r.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v)))));
    (names.iter().map(|n| ix.get(n.as_str()).and_then(|k| of(rec.cols[*k].get(from..).unwrap_or(&[])))).collect(), rec.time.last().copied().or(after))
}

/// A playback's single step from run `id`'s time `at` (none: its end): the recorded time after it
/// (`dir` > 0) or before it, at either end that end; and the run's first and last time. None: no run.
pub fn step_time(id: u64, at: Option<f64>, dir: i32) -> Option<(f64, f64, f64)> {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let t = &record(&run, id)?.time;
    Some((step_in(t, at, dir)?, *t.first()?, *t.last()?))
}

/// The recorded time after `at` (`dir` > 0) or before the sample shown at `at` (the last at or before
/// it, as `sample` takes it) in `t` (ascending), from its end where there is no `at`; at either end,
/// that end. A time a rounding off its sample is that sample; an event's samples of one time are one.
fn step_in(t: &[f64], at: Option<f64>, dir: i32) -> Option<f64> {
    let (first, last) = (*t.first()?, *t.last()?);
    // (before the first kept, an endless run's oldest dropped: that one is shown, the steps go from it)
    let now = at.unwrap_or(last).max(first);
    if dir > 0 {
        return Some(t.get(t.partition_point(|x| *x <= now + near(now))).copied().unwrap_or(last));
    }
    let shown = t.partition_point(|x| *x <= now + near(now)).checked_sub(1).map_or(first, |k| t[k]);
    Some(t.partition_point(|x| *x < shown - near(shown)).checked_sub(1).map_or(first, |k| t[k]))
}

/// Whether run `id` is the one under way (another window's run is not this one's to steer).
pub fn is_live(id: u64) -> bool {
    live_run(id).is_some()
}

/// Run `id`, if it is the one under way: what is set in it is set in it, not in one started meanwhile
/// (looked up once, its own record kept).
fn live_run(id: u64) -> Option<Arc<Live>> {
    lives().into_iter().map(|(_, l)| l).find(|l| l.id == id && !l.done.load(Ordering::SeqCst))
}

/// Stop run `id`, if it is under way (not one started meanwhile), and wait for its end.
pub fn stop_run(id: u64) {
    if let Some(l) = lives().into_iter().map(|(_, l)| l).find(|l| l.id == id) {
        stop_one(&l);
    }
}

fn stop_one(l: &Live) {
    l.stop.store(true, Ordering::SeqCst);
    while !l.done.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// Set an input of run `run`, if it is the one under way (before its next step).
pub fn set_input(run: u64, name: &str, value: f64) {
    if let Some(l) = live_run(run) {
        let mut p = l.pending.lock().unwrap_or_else(|e| e.into_inner());
        // (the latest value of an input: a PLC writing every cycle into a paused run piles up nothing)
        match p.iter_mut().find(|(n, _)| n == name) {
            Some(e) => e.1 = value,
            None => p.push((name.to_string(), value)),
        }
    }
}

/// Inputs of run `run` set at once (a forced signal's switch and value: no step between them).
pub fn set_inputs(run: u64, values: &[(String, f64)]) {
    if let Some(l) = live_run(run) {
        let mut p = l.pending.lock().unwrap_or_else(|e| e.into_inner());
        for (name, value) in values {
            match p.iter_mut().find(|(n, _)| n == name) {
                Some(e) => e.1 = *value,
                None => p.push((name.clone(), *value)),
            }
        }
    }
}

pub fn set_pace(run: u64, pace: f64) {
    if let Some(l) = live_run(run) {
        *l.pace.lock().unwrap_or_else(|e| e.into_inner()) = pace.max(0.0);
    }
}

pub fn set_paused(run: u64, paused: bool) {
    if let Some(l) = live_run(run) {
        l.paused.store(paused, Ordering::SeqCst);
    }
}

/// Run the diagram's model over its experiment, unpaced, to its end: the run's id, its variables, its log.
#[cfg(test)]
pub fn simulate(items: &[Item]) -> Result<(u64, Vec<String>, Vec<String>), String> {
    simulate_in(items, None)
}

/// [`simulate`] of a diagram in folder `dir` (its SPICE blocks are there).
#[cfg(test)]
pub fn simulate_in(items: &[Item], dir: Option<&std::path::Path>) -> Result<(u64, Vec<String>, Vec<String>), String> {
    run_to_end(items, dir, &[])
}

/// A diagram's run over its experiment, unpaced, to its end (the tests, the command line's
/// --mo-run): the run's id, its variables, its log.
pub fn run_to_end(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<(u64, Vec<String>, Vec<String>), String> {
    let (id, names, mut log, error) = run_to_end_said(items, dir, libs)?;
    log.extend(error);
    Ok((id, names, log))
}

/// [`run_to_end`], what stopped the run before its end apart from its log (none: it ran to its end).
pub fn run_to_end_said(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<(u64, Vec<String>, Vec<String>, Option<String>), String> {
    run_to_end_given(items, dir, libs, &Given::default())
}

/// What a command line gives a run: inputs of the diagram's by expressions of time, (name,
/// expression) (`--set Button="time > 1 and time < 1.1"`, fabelica#25: a submission checked against
/// its plant as a whole); parameters' values (`--param t1.A=0.3`, fabelica#29: an optimizer's
/// candidate, a Monte Carlo draw), rumoca's overrides: a structural one (an array's size) refused.
#[derive(Default, Clone)]
pub struct Given {
    pub inputs: Vec<(String, String)>,
    pub params: Vec<(String, f64)>,
    /// the run stopped after this many seconds of its own (a test's case, `--mo-test`), with
    /// what it has so far; its compile not counted
    pub limit: Option<f64>,
    /// times the run stops at besides its steps (a command line's `--at`, `--every`, fabelica#31):
    /// its values there its solver's, not the step's before
    pub times: Vec<f64>,
    /// (the inputs written into the model as equations of time, [given_in_text]: not set by the run)
    pub written: Vec<String>,
    /// the material flow's random arrivals' seed (`--seed`, fabelica#29; none: 1)
    pub seed: Option<u64>,
    /// the time from the start its statistics leave out (`--warmup`)
    pub warmup: f64,
    /// the broker of its MQTT blocks (fabelica#40; none: MQTT off, said)
    pub mqtt: Option<super::mqtt::Broker>,
}

/// [`run_to_end_said`] with what a command line gives ([`Given`]).
pub fn run_to_end_given(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], given: &Given) -> Result<(u64, Vec<String>, Vec<String>, Option<String>), String> {
    let (end, ended) = std::sync::mpsc::channel();
    // (what its MCU blocks said, after the start's log)
    let said = Arc::new(Mutex::new(vec![]));
    let to = said.clone();
    // (this thread's run: another thread's, the app's among them, goes on beside it)
    let st = start_as(this_thread(), items, dir, libs, 0.0, false, None, move |t| {
        to.lock().unwrap_or_else(|e| e.into_inner()).extend(t.log);
        if t.done {
            void(end.send(t.error));
        }
    }, Arc::new(|_| {}), false, given)?;
    let error = match given.limit {
        Some(s) => match ended.recv_timeout(std::time::Duration::from_secs_f64(s.max(0.0))) {
            Ok(e) => e,
            Err(_) => {
                stop_run(st.id);
                _ = ended.recv();
                Some(format!("stopped after {} s: its time limit", num(s)))
            }
        },
        None => ended.recv().ok().flatten(),
    };
    let mut log = st.log;
    log.append(&mut said.lock().unwrap_or_else(|e| e.into_inner()));
    Ok((st.id, st.names, log, error))
}

/// A trace expression's value over a run: a number or a series.
pub(super) enum Val {
    Num(f64),
    Series(Vec<f64>),
}

/// Arithmetic over a run's variables: `tank.T - 273.15`, `(a.p - b.p) / 1e5`, `-x * 2`; a comparison,
/// 1 where it holds and 0 where not: `(L1 > 1) * 1`, `a.p <> b.p`.
pub(super) struct Calc<'a> {
    pub(super) src: &'a str,
    pub(super) t: Vec<Tok>,
    pub(super) i: usize,
    pub(super) rec: &'a Record,
    /// the first sample wanted (a run under way: what came since the last fetch)
    pub(super) from: usize,
}

impl Calc<'_> {
    fn tx(&self, k: usize) -> &str {
        self.t.get(k).map_or("", |t| &self.src[t.s..t.e])
    }
    fn both(a: Val, b: Val, f: impl Fn(f64, f64) -> f64) -> Val {
        match (a, b) {
            (Val::Num(x), Val::Num(y)) => Val::Num(f(x, y)),
            (Val::Series(x), Val::Num(y)) => Val::Series(x.into_iter().map(|x| f(x, y)).collect()),
            (Val::Num(x), Val::Series(y)) => Val::Series(y.into_iter().map(|y| f(x, y)).collect()),
            (Val::Series(x), Val::Series(y)) => Val::Series(x.into_iter().zip(y).map(|(x, y)| f(x, y)).collect()),
        }
    }
    /// Comparisons joined by `or`, `and` and `not`, as Modelica writes them: 1 where it holds, else 0
    /// (a command line's input, `--set Button=time > 1 and time < 1.1`; a plot's expression).
    pub(super) fn logic(&mut self) -> Result<Val, String> {
        let mut v = self.conj()?;
        while self.tx(self.i) == "or" {
            self.i += 1;
            let r = self.conj()?;
            v = Self::both(v, r, |a, b| if a != 0.0 || b != 0.0 { 1.0 } else { 0.0 });
        }
        Ok(v)
    }
    fn conj(&mut self) -> Result<Val, String> {
        let mut v = self.neg()?;
        while self.tx(self.i) == "and" {
            self.i += 1;
            let r = self.neg()?;
            v = Self::both(v, r, |a, b| if a != 0.0 && b != 0.0 { 1.0 } else { 0.0 });
        }
        Ok(v)
    }
    fn neg(&mut self) -> Result<Val, String> {
        if self.tx(self.i) != "not" {
            return self.compare();
        }
        self.i += 1;
        Ok(Self::both(self.neg()?, Val::Num(0.0), |a, _| if a == 0.0 { 1.0 } else { 0.0 }))
    }
    /// A sum, or two compared (fabelica#25): 1 where the comparison holds, else 0.
    pub(super) fn compare(&mut self) -> Result<Val, String> {
        let v = self.sum()?;
        // (the lexer's tokens are single characters: `<=`, `>=`, `==`, `<>` are two, side by side)
        let two = self.t.get(self.i + 1).is_some_and(|n| self.t.get(self.i).is_some_and(|t| t.e == n.s));
        let op = if two { format!("{}{}", self.tx(self.i), self.tx(self.i + 1)) } else { String::new() };
        let (holds, n): (fn(f64, f64) -> bool, usize) = match (op.as_str(), self.tx(self.i)) {
            ("<=", _) => (|a, b| a <= b, 2),
            (">=", _) => (|a, b| a >= b, 2),
            ("==", _) => (|a, b| a == b, 2),
            ("<>", _) => (|a, b| a != b, 2),
            (_, "<") => (|a, b| a < b, 1),
            (_, ">") => (|a, b| a > b, 1),
            _ => return Ok(v),
        };
        self.i += n;
        let r = self.sum()?;
        Ok(Self::both(v, r, |a, b| if holds(a, b) { 1.0 } else { 0.0 }))
    }
    pub(super) fn sum(&mut self) -> Result<Val, String> {
        let mut v = self.product()?;
        while matches!(self.tx(self.i), "+" | "-") {
            let minus = self.tx(self.i) == "-";
            self.i += 1;
            let r = self.product()?;
            v = Self::both(v, r, |a, b| if minus { a - b } else { a + b });
        }
        Ok(v)
    }
    fn product(&mut self) -> Result<Val, String> {
        let mut v = self.unary()?;
        while matches!(self.tx(self.i), "*" | "/") {
            let div = self.tx(self.i) == "/";
            self.i += 1;
            let r = self.unary()?;
            v = Self::both(v, r, |a, b| if div { a / b } else { a * b });
        }
        Ok(v)
    }
    fn unary(&mut self) -> Result<Val, String> {
        match self.tx(self.i) {
            "-" => {
                self.i += 1;
                Ok(Self::both(Val::Num(0.0), self.unary()?, |a, b| a - b))
            }
            "+" => {
                self.i += 1;
                self.unary()
            }
            "(" => {
                self.i += 1;
                let v = self.logic()?;
                if self.tx(self.i) != ")" {
                    return Err("a ) is missing".into());
                }
                self.i += 1;
                Ok(v)
            }
            _ => match self.t.get(self.i).map(|t| t.k) {
                Some(Kind::Num) => {
                    self.i += 1;
                    self.tx(self.i - 1).parse().map(Val::Num).map_err(|_| format!("{}: no number", self.tx(self.i - 1)))
                }
                Some(Kind::Ident) if matches!(self.tx(self.i), "true" | "false") => {
                    self.i += 1;
                    Ok(Val::Num(if self.tx(self.i - 1) == "true" { 1.0 } else { 0.0 }))
                }
                // (a function of Modelica's, fabelica#31: `0.001*sin(time)`)
                Some(Kind::Ident) if self.tx(self.i + 1) == "(" && FUNCTIONS.iter().any(|f| f.0 == self.tx(self.i)) => {
                    let (name, args) = (self.tx(self.i).to_string(), FUNCTIONS.iter().find(|f| f.0 == self.tx(self.i)).map_or(1, |f| f.1));
                    self.i += 2;
                    let mut vals = vec![self.logic()?];
                    while self.tx(self.i) == "," {
                        self.i += 1;
                        vals.push(self.logic()?);
                    }
                    if self.tx(self.i) != ")" {
                        return Err(format!("{name}: a ) is missing"));
                    }
                    self.i += 1;
                    if vals.len() != args {
                        return Err(format!("{name} takes {args} argument{}", if args == 1 { "" } else { "s" }));
                    }
                    let b = vals.pop().unwrap_or(Val::Num(0.0));
                    Ok(match vals.pop() {
                        Some(a) => Self::both(a, b, |x, y| function2(&name, x, y)),
                        None => Self::both(b, Val::Num(0.0), |x, _| function1(&name, x)),
                    })
                }
                Some(Kind::Ident) => {
                    let from = self.i;
                    self.i += 1;
                    // (`a.b`, and subscripts: `z[1]`, `pipe.T[2, 3]`)
                    loop {
                        if self.tx(self.i) == "." && self.t.get(self.i + 1).is_some_and(|t| t.k == Kind::Ident) {
                            self.i += 2;
                        } else if self.tx(self.i) == "[" {
                            match (self.i..self.t.len()).find(|&j| self.tx(j) == "]") {
                                Some(j) => self.i = j + 1,
                                None => return Err("a ] is missing".into()),
                            }
                        } else {
                            break;
                        }
                    }
                    // (as rumoca names it: no spaces in a subscript; a quoted name's kept)
                    let mut d = 0;
                    let name: String = self.src[self.t[from].s..self.t[self.i - 1].e].chars().filter(|&c| {
                        match c {
                            '[' => d += 1,
                            ']' => d -= 1,
                            _ => {}
                        }
                        !(d > 0 && c.is_whitespace())
                    }).collect();
                    let name = name.as_str();
                    let k = self.rec.names.iter().position(|n| n == name).or_else(|| self.rec.names.iter().position(|n| n.eq_ignore_ascii_case(name)));
                    k.map(|k| Val::Series(self.rec.cols[k][self.from..].to_vec())).ok_or_else(|| format!("{name}: no such variable"))
                }
                _ => Err(format!("{}: a variable, a number or ( expected", if self.tx(self.i).is_empty() { "the end" } else { self.tx(self.i) })),
            },
        }
    }
}

/// The functions an expression may call (a command line's, a plot's), with their arguments' count:
/// Modelica's names, so that a `--set` written into the model means the same (fabelica#31).
const FUNCTIONS: &[(&str, usize)] = &[
    ("sin", 1), ("cos", 1), ("tan", 1), ("asin", 1), ("acos", 1), ("atan", 1), ("sinh", 1), ("cosh", 1), ("tanh", 1),
    ("exp", 1), ("log", 1), ("log10", 1), ("sqrt", 1), ("abs", 1), ("sign", 1), ("floor", 1), ("ceil", 1),
    ("atan2", 2), ("min", 2), ("max", 2), ("mod", 2), ("rem", 2),
];

fn function1(name: &str, x: f64) -> f64 {
    match name {
        "sin" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "asin" => x.asin(),
        "acos" => x.acos(),
        "atan" => x.atan(),
        "sinh" => x.sinh(),
        "cosh" => x.cosh(),
        "tanh" => x.tanh(),
        "exp" => x.exp(),
        "log" => x.ln(),
        "log10" => x.log10(),
        "sqrt" => x.sqrt(),
        "abs" => x.abs(),
        "sign" => if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 },
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        _ => f64::NAN,
    }
}

fn function2(name: &str, x: f64, y: f64) -> f64 {
    match name {
        "atan2" => x.atan2(y),
        "min" => x.min(y),
        "max" => x.max(y),
        // (Modelica's: mod(x, y) = x - floor(x/y)*y, rem(x, y) = x - div(x, y)*y)
        "mod" => x - (x / y).floor() * y,
        "rem" => x - (x / y).trunc() * y,
        _ => f64::NAN,
    }
}

/// A command line's expression (`--set NAME=EXPR`, the grammar [Calc] reads) as Modelica text of
/// time, Real, or Boolean where `boolean` (fabelica#31: an input's equation in the model, its
/// switches rumoca's events). A comparison in arithmetic becomes `(if … then 1 else 0)`, a number
/// in a condition `x <> 0`, as Calc counts them.
pub(super) fn expr_to_modelica(e: &str, boolean: bool) -> Result<String, String> {
    struct Mo<'a> {
        src: &'a str,
        t: Vec<Tok>,
        i: usize,
    }
    // (text, whether it is a Boolean)
    type M = (String, bool);
    fn real(m: M) -> String {
        if m.1 { format!("(if {} then 1 else 0)", m.0) } else { m.0 }
    }
    fn cond(m: M) -> String {
        if m.1 { m.0 } else { format!("({} <> 0)", m.0) }
    }
    impl Mo<'_> {
        fn tx(&self, k: usize) -> &str {
            self.t.get(k).map_or("", |t| &self.src[t.s..t.e])
        }
        fn logic(&mut self) -> Result<M, String> {
            let mut v = self.conj()?;
            while self.tx(self.i) == "or" {
                self.i += 1;
                let r = self.conj()?;
                v = (format!("{} or {}", cond(v), cond(r)), true);
            }
            Ok(v)
        }
        fn conj(&mut self) -> Result<M, String> {
            let mut v = self.neg()?;
            while self.tx(self.i) == "and" {
                self.i += 1;
                let r = self.neg()?;
                v = (format!("{} and {}", cond(v), cond(r)), true);
            }
            Ok(v)
        }
        fn neg(&mut self) -> Result<M, String> {
            if self.tx(self.i) != "not" {
                return self.compare();
            }
            self.i += 1;
            let v = self.neg()?;
            Ok((format!("not {}", cond(v)), true))
        }
        fn compare(&mut self) -> Result<M, String> {
            let v = self.sum()?;
            let two = self.t.get(self.i + 1).is_some_and(|n| self.t.get(self.i).is_some_and(|t| t.e == n.s));
            let op = if two { format!("{}{}", self.tx(self.i), self.tx(self.i + 1)) } else { String::new() };
            let (op, n) = match (op.as_str(), self.tx(self.i)) {
                (o @ ("<=" | ">=" | "==" | "<>"), _) => (o.to_string(), 2),
                (_, o @ ("<" | ">")) => (o.to_string(), 1),
                _ => return Ok(v),
            };
            self.i += n;
            let r = self.sum()?;
            Ok((format!("{} {op} {}", real(v), real(r)), true))
        }
        fn sum(&mut self) -> Result<M, String> {
            let mut v = self.product()?;
            while matches!(self.tx(self.i), "+" | "-") {
                let op = self.tx(self.i).to_string();
                self.i += 1;
                let r = self.product()?;
                v = (format!("{} {op} {}", real(v), real(r)), false);
            }
            Ok(v)
        }
        fn product(&mut self) -> Result<M, String> {
            let mut v = self.unary()?;
            while matches!(self.tx(self.i), "*" | "/") {
                let op = self.tx(self.i).to_string();
                self.i += 1;
                let r = self.unary()?;
                v = (format!("{} {op} {}", real(v), real(r)), false);
            }
            Ok(v)
        }
        fn unary(&mut self) -> Result<M, String> {
            let w = self.tx(self.i).to_string();
            match w.as_str() {
                "-" => {
                    self.i += 1;
                    let v = self.unary()?;
                    Ok((format!("-{}", real(v)), false))
                }
                "+" => {
                    self.i += 1;
                    self.unary()
                }
                "(" => {
                    self.i += 1;
                    let v = self.logic()?;
                    if self.tx(self.i) != ")" {
                        return Err("a ) is missing".into());
                    }
                    self.i += 1;
                    Ok((format!("({})", v.0), v.1))
                }
                w => match self.t.get(self.i).map(|t| t.k) {
                    Some(Kind::Num) => {
                        self.i += 1;
                        Ok((w.to_string(), false))
                    }
                    Some(Kind::Ident) if matches!(w, "true" | "false") => {
                        self.i += 1;
                        Ok((w.to_string(), true))
                    }
                    Some(Kind::Ident) if w == "time" => {
                        self.i += 1;
                        Ok(("time".into(), false))
                    }
                    Some(Kind::Ident) if self.tx(self.i + 1) == "(" && FUNCTIONS.iter().any(|f| f.0 == w) => {
                        let name = w.to_string();
                        self.i += 2;
                        let mut args = vec![real(self.logic()?)];
                        while self.tx(self.i) == "," {
                            self.i += 1;
                            args.push(real(self.logic()?));
                        }
                        if self.tx(self.i) != ")" {
                            return Err(format!("{name}: a ) is missing"));
                        }
                        self.i += 1;
                        Ok((format!("{name}({})", args.join(", ")), false))
                    }
                    _ => Err(format!("{}: only time, numbers and functions of them", if w.is_empty() { "the end" } else { w })),
                },
            }
        }
    }
    let mut m = Mo { src: e, t: lex(e), i: 0 };
    let v = m.logic()?;
    if m.i < m.t.len() {
        return Err(format!("{}: not expected here", m.tx(m.i)));
    }
    Ok(if boolean { cond(v) } else { real(v) })
}

/// A command line's inputs (`--set NAME=EXPR`) as equations of the model's own (fabelica#31): in
/// the class `model` of the run's text `all`, each one's declaration `…RealInput NAME` (Boolean,
/// Integer) becomes the output connector of its kind, `input TYPE NAME` loses its `input`, and
/// `NAME = EXPR;` goes into an equation section before the class's annotation. So the expression
/// holds at every time, its switches rumoca's events, and a function of time is the model's own.
/// The names written so; one its text does not declare (an inherited input) stays an input the
/// run sets. Err: an expression that is no Modelica.
pub(super) fn given_in_text(all: &str, model: &str, given: &[(String, String)]) -> Result<(String, Vec<String>), String> {
    let short = model.rsplit('.').next().unwrap_or(model);
    let t = lex(all);
    let tx = |k: usize| t.get(k).map_or("", |x| &all[x.s..x.e]);
    let Some(start) = (0..t.len()).find(|&k| matches!(tx(k), "model" | "block" | "class") && tx(k + 1) == short && tx(k + 2) != "=") else { return Ok((all.to_string(), vec![])) };
    // (the class's own level: its declarations, its annotation, its end)
    let (mut depth, mut paren, mut k) = (1i32, 0i32, start + 2);
    let (mut decls, mut annotation, mut end) = (vec![], None, None);
    while k < t.len() {
        match tx(k) {
            "(" | "{" | "[" => paren += 1,
            ")" | "}" | "]" => paren -= 1,
            "model" | "block" | "class" | "package" | "function" | "record" | "connector" | "type" if paren == 0 && tx(k + 1) != "=" && tx(k - 1) != "end" => depth += 1,
            "end" if paren == 0 && tx(k + 2) == ";" && !matches!(tx(k + 1), "if" | "for" | "when" | "while") => {
                depth -= 1;
                if depth == 0 {
                    end = Some(k);
                    break;
                }
            }
            "annotation" if depth == 1 && paren == 0 => annotation = Some(k),
            _ => {}
        }
        if depth == 1 && paren == 0 && t[k].k == Kind::Ident {
            decls.push(k);
        }
        k += 1;
    }
    let Some(end) = end else { return Ok((all.to_string(), vec![])) };
    // (the class's annotation: the last one at its level, right before its end)
    // (an element of its own: after a `;` or a section's word, not a part's or a connect's)
    let annotation = annotation.filter(|&a| (tx(a - 1) == ";" || matches!(tx(a - 1), "equation" | "algorithm" | "public" | "protected")) && (a..end).rev().find(|&j| tx(j) == ";").is_some_and(|j| j + 1 == end));
    let mut edits: Vec<(usize, usize, String)> = vec![];
    let (mut written, mut equations) = (vec![], String::new());
    for (n, e) in given {
        // (`…Input NAME` or `input TYPE NAME`, at the class's level)
        let found = decls.iter().find_map(|&j| {
            let w = tx(j);
            let last = w.rsplit('.').next().unwrap_or(w);
            match last {
                "RealInput" | "BooleanInput" | "IntegerInput" if tx(j + 1) == n => Some((j, last.trim_end_matches("Input").to_string(), true)),
                "input" if tx(j + 2) == n => Some((j, tx(j + 1).to_string(), false)),
                _ => None,
            }
        });
        let Some((j, kind, connector)) = found else { continue };
        let expr = expr_to_modelica(e, kind == "Boolean").map_err(|x| format!("--set {n}={e}: {x}"))?;
        let expr = if kind == "Integer" { format!("integer(floor({expr} + 0.5))") } else { expr };
        if connector {
            // (the whole dotted name, `Fabelica.Interfaces.RealInput`: the lexer's tokens apart)
            let mut first = j;
            while first >= 2 && tx(first - 1) == "." && t[first - 2].k == Kind::Ident {
                first -= 2;
            }
            edits.push((t[first].s, t[j].e, format!("Modelica.Blocks.Interfaces.{kind}Output")));
        } else {
            edits.push((t[j].s, t[j + 1].s, String::new()));
        }
        equations.push_str(&format!("  {n} = {expr};\n"));
        written.push(n.clone());
    }
    if written.is_empty() {
        return Ok((all.to_string(), written));
    }
    let at = t[annotation.unwrap_or(end)].s;
    edits.push((at, at, format!("equation\n  // (a command line's inputs, --set)\n{equations}  ")));
    let mut out = all.to_string();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    for (a, b, text) in edits {
        out.replace_range(a..b, &text);
    }
    Ok((out, written))
}

/// Where an expression of time switches: the numbers it compares `time` with (`time > 2.05`,
/// `1 <= time`), for the steps of a run that sets an input by it.
pub(super) fn switch_times(e: &str) -> Vec<f64> {
    let t = lex(e);
    let tx = |k: usize| t.get(k).map_or("", |x| &e[x.s..x.e]);
    let cmp = |k: usize| matches!(tx(k), "<" | ">" | "=");
    let mut out = vec![];
    for k in 0..t.len() {
        if tx(k) != "time" {
            continue;
        }
        // (`time > c`, `time >= c`; `c < time`, `c <= time`)
        let after = (k + 1..k + 4).find(|&j| !cmp(j)).filter(|&j| j > k + 1);
        let before = (k.saturating_sub(3)..k).rev().find(|&j| !cmp(j)).filter(|&j| j + 1 < k);
        for j in after.into_iter().chain(before) {
            if let Some(v) = t.get(j).filter(|x| x.k == Kind::Num).and_then(|_| tx(j).parse::<f64>().ok()) {
                out.push(v);
            }
        }
    }
    out
}

/// The inputs a model's text has from the classes it extends (fabelica#31): a component of a base
/// class that is an input (`input Real u`, a `…Input` connector).
fn inherited_inputs(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Vec<String> {
    let Some(name) = model_name(text) else { return vec![] };
    let scope = scope_of(text);
    let mut lib = MoLib::for_dir(dir, libs);
    lib.defs.extend(MoLib::new(&[("(the diagram)".to_string(), text.to_string())]).defs);
    let within = scope.rsplit_once('.').map_or("", |w| w.0);
    lib.members(within, &name).into_iter().filter(|m| m.3 == "input" || m.1.rsplit('.').next().is_some_and(|t| t.ends_with("Input"))).map(|m| m.0).collect()
}

/// The inputs a model's text declares at its top level, placed or not (`Fabelica.Interfaces.RealInput
/// W;`, `input Real u;`): the names a command line's `--set` may give (fabelica#29).
// ponytail: the first class of the text, its declarations by their form, not resolved by the compiler
pub(super) fn text_inputs(src: &str) -> Vec<String> {
    let t = lex(src);
    let tx = |k: usize| t.get(k).map_or("", |x| &src[x.s..x.e]);
    let mut out = vec![];
    let (mut depth, mut k) = (0i32, 0usize);
    while k < t.len() {
        match tx(k) {
            "model" | "block" | "class" | "package" | "function" | "record" | "connector" if tx(k + 1) != "=" => depth += 1,
            // (`end Name;`, not `end if;`, `end for;`, `end when;`, `end while;`)
            "end" if tx(k + 2) == ";" && !matches!(tx(k + 1), "if" | "for" | "when" | "while") => depth -= 1,
            _ => {}
        }
        // (at the first class's level: `…Input NAME` or `input TYPE NAME`)
        if depth == 1 && t[k].k == Kind::Ident {
            let w = tx(k);
            let last = w.rsplit('.').next().unwrap_or(w);
            let name = if matches!(last, "RealInput" | "BooleanInput" | "IntegerInput") {
                Some(k + 1)
            } else if w == "input" {
                Some(k + 2)
            } else {
                None
            };
            if let Some(j) = name.filter(|j| t.get(*j).is_some_and(|x| x.k == Kind::Ident)) {
                out.push(tx(j).to_string());
            }
        }
        k += 1;
    }
    out
}

/// An expression of `time` at time `t` (a command line's input, `--set NAME=EXPR`): its value, 1 or
/// 0 where it is a comparison.
pub(super) fn at_time(e: &str, t: f64) -> Result<f64, String> {
    let rec = Record { id: 0, time: vec![t], names: vec!["time".into()], cols: vec![vec![t]], inputs: vec![], shown: vec![] };
    let mut c = Calc { src: e, t: lex(e), i: 0, rec: &rec, from: 0 };
    let v = c.logic()?;
    if c.i < c.t.len() {
        return Err(format!("{}: not expected here", c.tx(c.i)));
    }
    Ok(match v {
        Val::Num(x) => x,
        Val::Series(s) => s[0],
    })
}

/// A variable of run `id`, or arithmetic of variables, over time (so far; `after`: what came after
/// that time, by time, as an endless run drops its oldest samples), if that is the latest rumoca run.
/// Run `id`'s inputs set during it (none: not the latest run).
pub fn run_inputs(id: u64) -> Option<Vec<String>> {
    record(&RUN.lock().unwrap_or_else(|e| e.into_inner()), id).map(|r| r.inputs.clone())
}

pub fn trace(expr: &str, id: u64, after: Option<f64>) -> Option<Result<(Vec<f64>, Vec<f64>), String>> {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner());
    let rec = record(&run, id)?;
    let from = after.map_or(0, |a| rec.time.partition_point(|t| *t <= a));
    let mut c = Calc { src: expr, t: lex(expr), i: 0, rec, from };
    let v = c.logic().and_then(|v| if c.i < c.t.len() { Err(format!("{}: not expected here", c.tx(c.i))) } else { Ok(v) });
    Some(v.map(|v| (rec.time[from..].to_vec(), match v {
        Val::Series(s) => s,
        Val::Num(x) => vec![x; rec.time.len() - from],
    })))
}

#[cfg(test)]
mod at_time {
    /// What a playback shows at a time: the sample recorded last at or before it.
    #[test]
    fn a_sample_at_a_time_is_the_last_at_or_before_it() {
        let rec = super::Record { id: 0, time: vec![0.0, 0.5, 1.0], names: vec![], cols: vec![], inputs: vec![], shown: vec![] };
        let s = |t| super::sample(&rec, t, &[10.0, 20.0, 30.0]);
        assert_eq!([s(None), s(Some(-1.0)), s(Some(0.0)), s(Some(0.7)), s(Some(1.0)), s(Some(9.0))], [Some(30.0), Some(10.0), Some(10.0), Some(20.0), Some(30.0), Some(30.0)]);
        // (a column a step short while it runs: its last; a rounding below a sample: that sample)
        assert_eq!(super::sample(&rec, Some(0.7), &[10.0]), Some(10.0));
        assert_eq!(super::sample(&rec, Some(0.49999999999999994), &[10.0, 20.0, 30.0]), Some(20.0));
    }

    /// A playback's single steps: the recorded time after, or before the sample shown, from the end
    /// without a cursor, kept at the ends; a time a rounding off its sample steps past it; an event's
    /// two samples of one time one step.
    #[test]
    fn a_single_step_goes_to_the_recorded_time_after_or_before() {
        let t = [0.0, 0.02, 0.04, 0.06];
        let s = |at, dir| super::step_in(&t, at, dir);
        assert_eq!([s(None, -1), s(None, 1), s(Some(0.02), 1), s(Some(0.03), 1), s(Some(0.03), -1), s(Some(0.0), -1), s(Some(0.020000000000000004), 1)], [Some(0.04), Some(0.06), Some(0.04), Some(0.04), Some(0.0), Some(0.0), Some(0.04)]);
        let ns = [0.0, 1e-9, 2e-9, 3e-9];
        assert_eq!([super::step_in(&ns, Some(1e-9), 1), super::step_in(&ns, Some(2e-9), -1)], [Some(2e-9), Some(1e-9)], "nanosecond steps each one");
        assert_eq!([super::step_in(&[5.0, 6.0, 7.0], Some(1.0), 1), super::step_in(&[5.0, 6.0, 7.0], Some(1.0), -1)], [Some(6.0), Some(5.0)], "before the first kept: from it");
        let ev = [0.0, 0.5, 0.5, 1.0];
        assert_eq!([super::step_in(&ev, Some(1.0), -1), super::step_in(&ev, Some(0.5), -1), super::step_in(&ev, Some(0.5), 1)], [Some(0.5), Some(0.0), Some(1.0)]);
        assert_eq!(super::step_in(&[], Some(1.0), 1), None);
    }
}

/// Whether a run records the variable: not the switches that force signals (`force__`, `forceval__`),
/// a dead time's cut for a linearization (`lin__`), what reads its looks' parameters (`shape3d__`, read
/// once), the material flow's inputs (`flow__`, its parts' outputs say them), a requirement's (`req__`,
/// its block's say them).
fn recorded(n: &str) -> bool {
    !n.split('.').any(|s| s.starts_with("force__") || s.starts_with("forceval__") || s.starts_with("lin__") || s.starts_with("shape3d__")) && !n.starts_with("flow__") && !n.starts_with("mqtt__") && !n.starts_with("fmupar__") && !n.starts_with("req__")
}
