//! Commands: SPICE circuits: symbols, netlist, simulation, root locus, traces.

use crate::{modelica, ngspice, schematic};
use crate::schematic::{Item, Library, Netlist, SymbolDef};
use serde::Serialize;
use std::sync::Mutex;
use crate::cmd::{blocking, lib_dirs};
use crate::files::write_atomic;

pub(crate) struct Lib(pub(crate) Mutex<Library>);

// Async commands run off the main thread (symbol lookup may hit the disk).
#[tauri::command]
///
/// `mo`: for a Modelica diagram, whose names are Modelica classes first (a class `Filter` beside a
/// Filter.asy is the class); `libraries`: its project's library folders; `text`: the diagram's own
/// text but its components and connections (the classes written inside it, which no file has yet).
pub(crate) async fn symbols(window: tauri::Window, names: Vec<String>, dir: Option<String>, mo: Option<bool>, libraries: Option<Vec<String>>, scope: Option<String>, text: Option<String>, lib: tauri::State<'_, Lib>) -> Result<Vec<SymbolDef>, String> {
    let at = dir.as_deref().map(std::path::Path::new);
    // ponytail: the folder's and the library folders' .mo files are parsed on every request (the MSL once)
    // (off the runtime's workers: the OPC UA coupling's tasks run there; the libraries' lists and
    // folders are looked for there too, [lib_dirs]: a listed folder on a drive that is away answers late)
    let found: Vec<SymbolDef> = if mo.unwrap_or(false) {
        let (dir, names) = (dir.clone(), names.clone());
        blocking(move || {
            let libs = lib_dirs(libraries);
            let m = modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &libs);
            let m = match text { Some(t) => m.with_text(&t), None => m };
            names.iter().filter_map(|n| m.symbol_in(scope.as_deref().unwrap_or(""), n)).collect()
        }).await?
    } else {
        vec![] // (a schematic's: its symbol files only)
    };
    let mut defs = {
        let mut lib = lib.0.lock().unwrap_or_else(|e| e.into_inner());
        lib.sync(); // library sources switched off: their symbols go
        lib.set_dir(at, true); // a symbol saved there meanwhile counts
        lib.news_for(window.label()); // (this window has them now)
        if mo.unwrap_or(false) {
            vec![] // (a diagram's names are Modelica classes only: one that does not resolve has no symbol, not an LTspice part's of its name)
        } else {
            // (from symbol files: loaded as asked for, the folder's, LTspice's, a library's)
            names.iter().for_each(|n| _ = lib.get(n));
            lib.defs.values().cloned().collect::<Vec<SymbolDef>>()
        }
    };
    defs.extend(found);
    Ok(defs)
}

#[tauri::command]
pub(crate) async fn netlist(items: Vec<Item>, dir: Option<String>, lib: tauri::State<'_, Lib>) -> Result<Netlist, String> {
    let mut nl = schematic::netlist(&items, &mut lib_at(&lib, dir.as_deref()));
    schematic::prepare_warnings(&nl.text, dir.as_deref().map(std::path::Path::new), &mut nl.warnings);
    Ok(nl)
}

#[derive(Serialize)]
pub(crate) struct Sim {
    pub(crate) netlist: Netlist,
    /// What ngspice actually got (sensors, inlined includes): the log's line numbers refer to it.
    pub(crate) simulated: String,
    pub(crate) run: Option<ngspice::Run>,
    pub(crate) log: Vec<String>,
    /// What a root locus can vary: the schematic's .params and R/C/L parts (`schematic::sweepable`)
    pub(crate) sweepable: Vec<String>,
    /// The schematic folder's symbols changed since last asked (edited there): reload them
    pub(crate) symbols: bool,
    /// a Modelica diagram's coupling signals (a run's ticks hold their values in this order)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) signals: Vec<modelica::Signal>,
    /// a Modelica run's variables' units (each plots in the pane of its unit)
    #[serde(skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub(crate) units: std::collections::HashMap<String, String>,
    /// a Modelica run's signals that can be forced by hand: where each goes to, Boolean
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) forces: Vec<(String, bool)>,
    /// a Modelica run's parts of a 3D look, their parameters as the compiled model has them
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) shapes: Vec<modelica::Shaped>,
    /// its MultiBody shapes inside its parts: path, class, what their looks go by
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) msl: Vec<(String, String, String)>,
    /// what a Modelica run's start tells explicitly (a recipe left out of a run served to a POL)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) notice: Option<String>,
    /// a Modelica run's World's gravity, where it has such parts (which way is up)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) up: Option<[f64; 3]>,
}

/// The symbol library, set to the schematic's folder (its own .asy symbols): every netlisting goes
/// through here, so none uses another document's folder.
pub(crate) fn lib_at<'a>(lib: &'a Lib, dir: Option<&str>) -> std::sync::MutexGuard<'a, Library> {
    let mut lib = lib.0.lock().unwrap_or_else(|e| e.into_inner());
    lib.set_dir(dir.map(std::path::Path::new), false);
    lib
}

/// A root locus loads one .pz deck after another. A sweep holds this lock for its whole run, so a
/// simulation waits for it (one of the same window stops it first, via SWEEP_GEN; another window's
/// waits for all of it); traces check the run id instead.
pub(crate) static SWEEP: Mutex<()> = Mutex::new(());

/// SWEEP, waited for while `stop` says go on (another window's run or sweep may hold it, for
/// long); None: stopped meanwhile. (Polled by every waiter alike: none waits behind the others.)
pub(crate) fn sweep_lock(stop: impl Fn() -> bool) -> Option<std::sync::MutexGuard<'static, ()>> {
    loop {
        match SWEEP.try_lock() {
            Ok(g) => return Some(g),
            Err(std::sync::TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) if stop() => return None,
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
}
/// Bumped to stop a running sweep at its next step (a new simulation, or the locus panel's Halt).
pub(crate) static SWEEP_GEN: Mutex<std::collections::BTreeMap<String, u64>> = Mutex::new(std::collections::BTreeMap::new());
/// Window `who`'s sweep generation; `bump`: moved on first (its running sweep stops).
pub(crate) fn sweep_gen(who: &str, bump: bool) -> u64 {
    let Ok(mut g) = SWEEP_GEN.lock() else { return 0 };
    if !bump {
        return g.get(who).copied().unwrap_or(0); // (polled during a sweep: no allocation)
    }
    let n = g.entry(who.to_string()).or_insert(0);
    *n += 1;
    *n
}

/// `dir`: folder of the .asc, for relative `.include`/`.lib` paths.
#[tauri::command]
pub(crate) async fn simulate(window: tauri::Window, items: Vec<Item>, dir: Option<String>, lib: tauri::State<'_, Lib>) -> Result<Sim, String> {
    let who = window.label().to_string();
    let op = ngspice::begin(&who); // a Halt pressed from here on (netlisting, include expansion) still counts
    // the UI gets the clean netlist (same nets/insts/probes); the one with current sensors runs
    // both netlists from one state of the library (the UI's nets, insts, probes match what runs)
    let (mut netlist, sim, symbols) = {
        let mut lib = lib.0.lock().unwrap_or_else(|e| e.into_inner());
        // a run looks again: a symbol edited next to the schematic counts (the UI reloads it)
        lib.set_dir(dir.as_deref().map(std::path::Path::new), true);
        let symbols = lib.news_for(&who); // (changed since this window last loaded them)
        lib.reread_sheets();
        (schematic::netlist(&items, &mut lib), schematic::netlist_for_sim(&items, &mut lib), symbols)
    };
    // the newer request wins: this window's running root locus stops at its next step, then this
    // runs (another window's: this one waits for it)
    sweep_gen(&who, true);
    tauri::async_runtime::spawn_blocking(move || {
        let prepared = sim.prepared(dir.as_deref().map(std::path::Path::new), &mut netlist.warnings);
        let simulated = prepared.text().to_string();
        netlist.own_models_in(&simulated); // (an included .subckt of a model's name: not nomospice's)
        // (waiting for another window's root locus: this window's Halt still ends the wait)
        let sweep = sweep_lock(|| ngspice::halted_since(&who, op));
        let res = match &sweep {
            Some(_) => ngspice::run_until(&prepared, &|| ngspice::halted_since(&who, op)),
            None => Err(vec!["Halted before it ran (ngspice was busy with another window's run).".into()]),
        };
        drop(sweep);
        // for the s-plane view's root locus; from the user's deck, not the libraries
        let pz = res.as_ref().is_ok_and(|r| r.plot.starts_with("pz"));
        // (with the parameters only a .step sets: the locus runs on the first step's deck, where they are)
        let stepped = res.as_ref().is_ok_and(|r| !r.steps.is_empty()); // (its .step ran: the locus runs its first step)
        let sweepable = if pz {
            let mut s = schematic::sweepable(&netlist.text, &netlist.insts);
            if stepped {
                s.extend(schematic::step_params(&netlist.steps).into_iter().filter(|p| !s.iter().any(|x| x.eq_ignore_ascii_case(p))).collect::<Vec<_>>());
            }
            s
        } else {
            vec![]
        };
        match res {
            Ok(mut run) => Sim { netlist, simulated, sweepable, symbols, log: std::mem::take(&mut run.log), run: Some(run), signals: vec![], units: Default::default(), forces: vec![], shapes: vec![], msl: vec![], notice: None, up: None },
            Err(log) => Sim { netlist, simulated, sweepable, symbols, run: None, log, signals: vec![], units: Default::default(), forces: vec![], shapes: vec![], msl: vec![], notice: None, up: None },
        }
    }).await.map_err(|e| e.to_string())
}

/// Root locus: the schematic's `.pz` analysis once per value of `target` (a `.param` name or an
/// R/C/L instance). Per step: the (re, im) of every pole, or None where `.pz` failed
/// (it often does near a pole crossing; the view leaves a gap). Halt stops after the current step.
#[tauri::command]
pub(crate) async fn root_locus(window: tauri::Window, items: Vec<Item>, dir: Option<String>, target: String, values: Vec<f64>, lib: tauri::State<'_, Lib>) -> Result<Vec<Option<Vec<(f64, f64)>>>, String> {
    let who = window.label().to_string();
    let op = ngspice::begin(&who);
    let gen = sweep_gen(&who, false); // at once: a cancel while netlisting counts
    let sim = {
        let mut lib = lib_at(&lib, dir.as_deref());
        lib.reread_sheets(); // (a run reads the blocks' schematics again)
        schematic::netlist_for_sim(&items, &mut lib)
    };
    // Halt, a new simulation or the panel's Halt: also mid-step (bg_halt)
    let stop = move || ngspice::halted_since(&who, op) || sweep_gen(&who, false) != gen;
    tauri::async_runtime::spawn_blocking(move || {
        let deck = sim.prepared(dir.as_deref().map(std::path::Path::new), &mut vec![]);
        // (a .step deck: its first step, so a parameter only .step defines is there; one .pz per locus step)
        // (a .step that cannot run: the deck as it is, as a simulation runs it once)
        let deck = match deck.steps().ok().flatten().and_then(|s| s.at(0).ok()) {
            Some((_, first)) => first,
            None => deck,
        };
        match schematic::pz_statement(deck.text()) {
            None => return Err("the schematic has no .pz analysis (Simulation command → Poles/zeros)".into()),
            // the type (pz, pol, zer) is the last token (pz_statement cut inline comments)
            Some(l) if l.split_whitespace().last() == Some("zer") => return Err("the .pz analysis computes zeros only: a root locus needs the poles (Poles/zeros → Compute)".into()),
            _ => {}
        }
        // where the value sits in the deck: found once, then spliced per step
        let deck = deck.only_pz();
        // the user's own .param of that name wins over a part of it; a library's does not
        let own = schematic::sweepable(&sim.text, &[]).iter().any(|n| n.eq_ignore_ascii_case(target.trim()));
        let spans = schematic::vary_spans(deck.text(), &target, own).ok_or_else(|| format!("`{target}` is neither a .param nor an R, C or L with a numeric value in the schematic"))?;
        let Some(_sweep) = sweep_lock(&stop) else { return Ok(vec![]) }; // (stopped while another window ran)
        let (mut steps, mut first_error, mut stopped) = (vec![], None, false);
        for &v in &values {
            if stop() {
                stopped = true;
                break;
            }
            let step = deck.at(&spans, v);
            match ngspice::run_until(&step, &stop) {
                // interrupted by Halt (bg_halt ends the run with partial data) or cancelled: not a step
                _ if stop() => {
                    stopped = true;
                    break;
                }
                // aborted by ngspice itself (no convergence near a crossing): a gap, the sweep goes on
                Ok(run) if run.aborted => steps.push(None),
                Ok(run) => steps.push(Some(run.op.into_iter().filter(|o| o.0.starts_with("pole")).map(|o| (o.1, o.2)).collect())),
                Err(log) => {
                    first_error.get_or_insert(log.join("\n"));
                    steps.push(None);
                }
            }
        }
        match first_error {
            // all failed (and not merely stopped early): the reason, not an empty locus
            Some(e) if !stopped && steps.iter().all(Option::is_none) => Err(e),
            _ => Ok(steps),
        }
    }).await.map_err(|e| e.to_string())?
}

/// Stops this window's running root locus at its next step (its panel's Halt; the toolbar Halt
/// stops everything of the window).
#[tauri::command]
pub(crate) fn cancel_locus(window: tauri::Window) {
    sweep_gen(window.label(), true);
}

/// The results of run `run` as a .raw file.
#[tauri::command]
/// Returns the vectors left out (none readable, another length: see ngspice::export_raw).
pub(crate) async fn export_raw(path: String, run: u64) -> Result<Vec<String>, String> {
    if !path.to_lowercase().ends_with(".raw") {
        return Err(format!("{path}: not a .raw file"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (bytes, dropped) = ngspice::export_raw(run)?;
        write_atomic(std::path::Path::new(&path), &bytes).map_err(|e| format!("{path}: {e}"))?; // (a failed write leaves the file as it was)
        Ok(dropped)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `run`: the id of the Run the trace is for (ngspice keeps only the latest run's results).
#[tauri::command]
/// `after`: a Modelica run's samples after this time (a run under way: what is new).
pub(crate) async fn trace(expr: String, scale: String, run: u64, after: Option<f64>) -> Result<ngspice::Trace, String> {
    // (off the async workers: a long run's series are copied, the run's record held meanwhile)
    let e = expr.clone();
    if let Some(r) = blocking(move || modelica::trace(&e, run, after)).await? {
        return r.map(|(x, re)| ngspice::Trace { x, re, im: None, constant: false, typ: 0, steps: None });
    }
    tauri::async_runtime::spawn_blocking(move || ngspice::trace(&expr, &scale, run)).await.map_err(|e| e.to_string())?
}

/// The id of the run whose results ngspice holds (a result tab brought back may hold an older one).
#[tauri::command]
pub(crate) fn run_id() -> u64 {
    ngspice::current_run()
}

#[tauri::command]
pub(crate) fn halt(window: tauri::Window) {
    ngspice::halt(window.label());
}
