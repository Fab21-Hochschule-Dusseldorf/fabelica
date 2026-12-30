//! Commands: a Modelica run and its couplings (OPC UA, PROFINET, MQTT): start, values, pace, stop.

use crate::{coupling, modelica, ngspice, opcua, profinet};
use crate::schematic::{Item, Netlist};
use std::sync::Mutex;
use crate::cmd::{blocking, lib_dirs};
use crate::cmd::project::library_own;
use crate::cmd::spice::Sim;

/// Run a Modelica diagram with rumoca: a time plot of its variables, as a transient's, which
/// grows while the run goes (`mo:tick` events to its window; `pace`, `endless`: modelica::start).
///
/// `opcua`: the port of the OPC UA server that serves the run's coupling signals (None: not served);
/// `host`: the address its endpoints name (None: the default route's interface).
/// `client`: a PLC's OPC UA server to couple the run to, and the node id of a signal there with
/// `{name}` for its name (None: not coupled); `nodes`: a signal's own node id there.
/// `profinet`: a pn-device-sim's address, its stations coupled instead (crate::profinet), `nodes`
/// the signals' channels there (`station/channel id`). What a coupling says later: `mo:log` events.
#[tauri::command]
pub(crate) async fn simulate_mo(window: tauri::Window, items: Vec<Item>, dir: Option<String>, pace: f64, endless: bool, opcua: Option<u16>, client: Option<(String, String)>, nodes: Option<std::collections::HashMap<String, String>>, login: Option<(String, String)>, secure: Option<bool>, from: Option<modelica::Snapshot>, libraries: Option<Vec<String>>, host: Option<String>, profinet: Option<String>, channels: Option<std::collections::HashMap<String, String>>, server_login: Option<(String, String)>, server_secure: Option<bool>, mqtt: Option<modelica::Broker>, given: Option<GivenIn>) -> Result<Sim, String> {
    use tauri::Emitter;
    // (the server's login, its clients': its own; the OPC UA client's, the PLC's: `login`)
    let login_given = server_login.as_ref().is_some_and(|l| !l.0.is_empty());
    // (a login without its password, after a restart say: refused, not served with an empty one)
    let no_password = |l: &Option<(String, String)>| l.as_ref().is_some_and(|l| !l.0.is_empty() && l.1.is_empty());
    if opcua.is_some() && no_password(&server_login) || client.is_some() && no_password(&login) || mqtt.as_ref().is_some_and(|b| !b.user.trim().is_empty() && b.password.is_empty()) {
        return Err("the coupling's login has no password: type it in the coupling dialog (it is kept until fabelica quits, in no file)".into());
    }
    let st = blocking(move || {
        let (coupled, w) = (opcua.is_some() || client.is_some() || profinet.is_some(), window.clone());
        let libs = lib_dirs(libraries);
        // (served, a diagram of MTP blocks is a virtual PEA: their attributes the server's nodes, what the
        // POL writes the run's inputs in place of what the diagram gives them)
        // (a recipe in it left out there, the POL calling: said as the run starts)
        let notice = if opcua.is_some() { modelica::recipe_served_note(&items, dir.as_deref().map(std::path::Path::new), &libs) } else { None };
        let pea = if opcua.is_some() { modelica::mtp::lift_for_run(&items, dir.as_deref().map(std::path::Path::new), &libs)? } else { None };
        // (its texts, nodes of their own on the server: no signals of the run)
        let texts = pea.as_ref().map_or_else(Vec::new, |p| modelica::mtp::texts(&p.1));
        let items = pea.as_ref().map_or(items, |p| p.0.clone());
        // (a counterexample's run: its inputs and parameters, to its end where that is past the StopTime)
        let given = given.unwrap_or_default();
        let items = match given.stop {
            Some(t) => modelica::load(&modelica::run_to(&modelica::write(&items)?, t)?),
            None => items,
        };
        let given = modelica::Given { inputs: given.inputs, params: given.params, mqtt, ..Default::default() };
        // (to the window that runs it: another window's run is not this one's)
        let to = tauri::EventTarget::webview_window(window.label());
        let to2 = to.clone();
        // (this window's from now: closed while the model compiles, the run stops once it is there)
        let label = window.label().to_string();
        let before = {
            let mut o = MO_OWNER.lock().unwrap_or_else(|e| e.into_inner());
            let prev = o.iter().position(|(l, ..)| *l == label).map(|k| o.remove(k).1);
            o.push((label.clone(), 0, prev.unwrap_or(0))); // (its run before kept: closed meanwhile, that one stops too)
            prev
        };
        // (what the start is doing, while the page waits for it: its status line)
        let (w3, to3) = (w.clone(), to.clone());
        let phase: modelica::Phase = std::sync::Arc::new(move |p| _ = w3.emit_to(to3.clone(), "mo:phase", p));
        let told = phase.clone();
        // (its MQTT blocks over `mqtt`, the Coupling's broker, fabelica#40; none, MQTT off)
        let st = modelica::start_coupled(&items, dir.as_deref().map(std::path::Path::new), &libs, pace, endless, from, move |t| {
            // (while its coupling is being made: not yet)
            let c = match COUPLED.try_lock() {
                Ok(c) => Some(c.0),
                Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner().0),
                Err(std::sync::TryLockError::WouldBlock) => None,
            };
            if coupled && c == Some(t.id) {
                crate::coupling::publish(t.id, &t.values);
                crate::opcua::publish(&t.values);
                crate::opcua::acknowledge(t.t, &t.values);
            }
            // (the run's end ends its coupling: its server stops, a client's writes stop, the PLC's
            // side holding the last values as a device's would; one being made is waited for)
            if t.done {
                let mut c = COUPLED.lock().unwrap_or_else(|e| e.into_inner());
                c.1 = t.id;
                if c.0 == t.id {
                    crate::opcua::stop();
                    crate::coupling::end();
                    c.0 = 0;
                }
            }
            // (its plot in a window of its own, if one is open: there too)
            if let tauri::EventTarget::WebviewWindow { label } = &to {
                _ = w.emit_to(format!("plot-{label}").as_str(), "mo:tick", &t);
            }
            _ = w.emit_to(to.clone(), "mo:tick", t);
        }, phase, &given);
        let mut st = match st {
            Ok(st) => st,
            Err(e) => {
                // (not started: a run before it may still go, its window's as before)
                let mut o = MO_OWNER.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(k) = o.iter().position(|(l, r, _)| *l == label && *r == 0) {
                    match before {
                        Some(r) => o[k] = (label.clone(), r, 0),
                        None => _ = o.remove(k),
                    }
                }
                return Err(e);
            }
        };
        if let Some(p) = &pea {
            modelica::mtp::mark(&mut st.signals, &p.1, &p.2);
        }
        let mut coupling = COUPLED.lock().unwrap_or_else(|e| e.into_inner());
        // (stopped already, by another window's start: the coupling is that run's now, left alone)
        let coupled = coupled && modelica::is_live(st.id);
        // (the start's last phase: a client's connecting takes as long as its server lets it wait)
        if coupled {
            told("couple");
        }
        let (client, opcua, profinet) = if coupled { (client, opcua, profinet) } else { (None, None, None) };
        if coupled || coupling.0 == 0 {
            coupling.0 = if coupled { st.id } else { 0 };
            crate::coupling::end();
        }
        let w2 = window.clone();
        let run = st.id; // (its inputs: this run's only)
        let (set, say) = (move |n: &str, v| modelica::set_input(run, n, v), move |text| _ = w2.emit_to(to2.clone(), "mo:log", text));
        // (its couplings side by side, fabelica#39: each input one source, the PROFINET stations' by their
        // channels, the OPC UA client's the rest; two on one input: neither client coupling, said)
        let (nodes, channels) = (nodes.unwrap_or_default(), channels.unwrap_or_default());
        let (by_client, fed, clash) = match crate::coupling::feeds(&st.signals, &channels, &nodes, profinet.is_some(), client.is_some()) {
            Ok((c, f)) => (c, f, None),
            Err(e) => (vec![], vec![false; st.signals.len()], Some(e)),
        };
        let mut client_said: Vec<Result<String, String>> = vec![];
        let (mut pn_ok, mut client_ok, clashed) = (false, false, clash.is_some());
        match clash {
            Some(e) => client_said.push(Err(format!("coupling: {e}"))),
            None => {
                if let Some(url) = &profinet {
                    client_said.push(crate::profinet::connect(url, &channels, &st.signals, run, 50, set, say.clone()).map(|()| format!("PROFINET: coupled to the stations at {url} every 50 ms")));
                    pn_ok = client_said.last().is_some_and(|r| r.is_ok());
                }
                // (every signal on a PROFINET channel: nothing for the client, said, no error)
                if client.is_some() && profinet.is_some() && !st.signals.is_empty() && !by_client.contains(&true) {
                    client_said.push(Ok("OPC UA client: not coupled, every signal on a PROFINET channel".into()));
                } else if let Some((url, template)) = &client {
                    client_said.push(crate::opcua::connect(url, template, &nodes, &by_client, login.clone().filter(|l| !l.0.is_empty()), secure.unwrap_or(false), &st.signals, run, 100, set, say).map(|()| format!("OPC UA client: coupled to {url} every 100 ms")));
                    client_ok = client_said.last().is_some_and(|r| r.is_ok());
                }
            }
        }
        // (a client coupling that did not connect feeds nothing: the server's own clients write those inputs;
        // the client's signals as it was connected with, not worked out anew without PROFINET)
        let channel = |n: &str| channels.get(n).is_some_and(|v| !v.trim().is_empty());
        let fed: Vec<bool> = if clashed { fed } else { st.signals.iter().enumerate().map(|(k, s)| s.input && (client_ok && by_client.get(k).copied().unwrap_or(false) || pn_ok && channel(&s.name))).collect() };
        let client = client_said;
        // (served once the model runs: a client's write finds it)
        let served = match opcua {
            _ if !coupled && coupling.0 != 0 => None, // (another run's: not stopped)
            Some(port) => {
                Some(crate::opcua::serve(port, host.as_deref(), server_login.clone().filter(|l| !l.0.is_empty()), server_secure.unwrap_or(false), &st.signals, &fed, &texts, set))
            }
            None => {
                crate::opcua::stop();
                None
            }
        };
        // (a run over already: its coupling ends now; one ending meanwhile ends it in its last report)
        if coupling.1 == st.id && coupling.0 == st.id {
            crate::opcua::stop();
            crate::coupling::end();
            coupling.0 = 0;
        }
        drop(coupling);
        let mut owners = MO_OWNER.lock().unwrap_or_else(|e| e.into_inner());
        match owners.iter_mut().find(|(l, r, _)| *l == label && *r == 0) {
            Some(o) => *o = (label.clone(), st.id, 0),
            None => {
                drop(owners);
                modelica::stop_run(st.id);
                return Err("the run stopped: its window was closed".into());
            }
        }
        Ok::<_, String>((st, served, client, notice))
    }).await??;
    let (st, served, client, notice) = st;
    let login_set = login_given;
    let mut log = st.log;
    for c in client {
        match c {
            Ok(text) => log.push(text),
            Err(e) => log.push(format!("error: {e}")),
        }
    }
    let server_secure = server_secure.unwrap_or(false);
    match served {
        Some(Ok(url)) => log.push(format!("OPC UA server: {url} ({}, {}); signals at ns=2;s=<name>", if login_set && !server_secure { "with a login, unencrypted: its password readable on the network" } else if login_set { "with a login" } else { "anonymous" }, if server_secure { "signed and encrypted only" } else { "no security" })),
        Some(Err(e)) => log.push(format!("error: {e}")),
        None => {}
    }
    let run = ngspice::Run { id: st.id, plot: "tran1".into(), scale: "time".into(), vectors: st.names, ..Default::default() };
    if let Some(n) = &notice {
        log.push(format!("note: {n}"));
    }
    Ok(Sim { netlist: Netlist::default(), simulated: String::new(), run: Some(run), log, sweepable: vec![], symbols: false, signals: st.signals, units: st.units, forces: st.forces, shapes: st.shapes, msl: st.msl, notice, up: st.up })
}

/// The run under way, if it is `run` (a window steers its own): an input's value, its pace,
/// paused or not, stopped.
#[tauri::command]
pub(crate) fn mo_set(name: String, value: f64, run: u64) {
    modelica::set_input(run, &name, value);
}
/// Signals of the run under way, if it is `run`, forced by hand (manual mode) or released:
/// each where it goes to (a connector, the diagram's output), its value; none: released.
#[tauri::command]
pub(crate) fn mo_force(to: Vec<String>, value: Option<f64>, run: u64) {
    let set: Vec<(String, f64)> = to.iter().flat_map(|t| {
        let (f, v) = modelica::force_inputs(t);
        // (the value first: no step with the switch on and the value before)
        [(v, value.unwrap_or(0.0)), (f, if value.is_some() { 1.0 } else { 0.0 })]
    }).filter(|(n, _)| value.is_some() || n.starts_with("force__")).collect();
    modelica::set_inputs(run, &set);
}
/// Each window's run (closed: its run stops; a run id of 0: being started, beside the run before it).
pub(crate) static MO_OWNER: Mutex<Vec<(String, u64, u64)>> = Mutex::new(Vec::new());
/// The run whose OPC UA coupling is up (0: none), and the run that ended last; held while a
/// coupling is made.
pub(crate) static COUPLED: Mutex<(u64, u64)> = Mutex::new((0, 0));
/// A server's address space below `node` (None: Objects), `depth` levels: to couple signals with
/// its variables. The browsing's session stays until `opcua_browse_end`.
#[tauri::command]
pub(crate) async fn opcua_browse(url: String, login: Option<(String, String)>, secure: bool, node: Option<String>, depth: u32) -> Result<Vec<coupling::Node>, String> {
    blocking(move || opcua::browse(&url, login.filter(|l| !l.0.is_empty()), secure, node.as_deref(), depth)).await?
}
/// A pn-device-sim's stations, or the channels of one (`node`): to couple signals with them.
#[tauri::command]
pub(crate) async fn profinet_browse(url: String, node: Option<String>) -> Result<Vec<coupling::Node>, String> {
    profinet::browse(&url, node.as_deref()).await
}
#[tauri::command]
pub(crate) async fn opcua_browse_end() {
    _ = blocking(opcua::browse_end).await;
}

/// Run `run`'s values of component `inst`'s variables at time `at` (none: its latest; a faceplate's,
/// the inspector's).
#[tauri::command]
pub(crate) async fn mo_values(run: u64, inst: String, at: Option<f64>) -> Vec<(String, f64)> {
    blocking(move || modelica::values(run, &inst, at)).await.unwrap_or_default()
}
/// A run's values of `names` at time `at` (none: its last; a running diagram's dynamic graphics, the
/// 3D view's poses once a frame): off the main thread, which would wait for the run's records while
/// it samples.
#[tauri::command]
pub(crate) async fn mo_pick(run: u64, names: Vec<String>, at: Option<f64>) -> Vec<Option<f64>> {
    blocking(move || modelica::pick(run, &names, at)).await.unwrap_or_default()
}
/// What the MCU blocks' displays `insts` showed in run `run` at time `at` (none: last): their pictures'
/// bytes (fabelica#16), as the diagram's icons draw them.
#[tauri::command]
pub(crate) async fn mo_displays(run: u64, names: Vec<String>, at: Option<f64>) -> Vec<Option<Vec<u8>>> {
    blocking(move || modelica::shown(run, &names, at)).await.unwrap_or_default()
}
/// The least and greatest values of `names` over run `run`'s samples after time `after`, and its last
/// time now (a heat line's color scale, gathered as the run goes).
#[tauri::command]
pub(crate) async fn mo_range(run: u64, names: Vec<String>, after: Option<f64>) -> (Vec<Option<(f64, f64)>>, Option<f64>) {
    blocking(move || modelica::range(run, &names, after)).await.unwrap_or_default()
}
/// A playback's single step from run `run`'s time `at` (none: its end), after it (`dir` 1) or before
/// (-1), and the run's first and last time.
#[tauri::command]
pub(crate) async fn mo_step(run: u64, at: Option<f64>, dir: i32) -> Option<(f64, f64, f64)> {
    blocking(move || modelica::step_time(run, at, dir)).await.ok().flatten()
}
/// Run `run`'s state now (if it is the latest): what a later run can start from. `chips`: its MCU
/// blocks' chips too (fabelica#18), kept in `dir`'s `.fabelica/chips` (the diagram's folder; none:
/// fabelica's data folder); not for a linearization's operating point.
#[tauri::command]
pub(crate) async fn mo_snapshot(run: u64, dir: Option<String>, chips: Option<bool>) -> Option<modelica::Snapshot> {
    // (not on the main thread: a trace may hold the run's record, a run under way is waited for)
    // (its chips' states in the diagram's folder, not in a library's kept as it came: there the app's own)
    let dir = dir.filter(|d| !library_own(std::path::Path::new(d)));
    blocking(move || if chips.unwrap_or(true) { modelica::snapshot_with_chips(run, dir.as_deref().map(std::path::Path::new)) } else { modelica::snapshot(run) }).await.ok().flatten()
}
#[tauri::command]
pub(crate) fn mo_pace(pace: f64, run: u64) {
    modelica::set_pace(run, pace);
}
#[tauri::command]
pub(crate) fn mo_pause(paused: bool, run: u64) {
    modelica::set_paused(run, paused);
}
#[tauri::command]
pub(crate) async fn mo_stop(run: u64) {
    _ = blocking(move || modelica::stop_run(run)).await;
}

/// Run `run`'s material flow's workpieces at time `at` (none: its latest), for the 3D view: each
/// one's id, middle (m), rotation (w, x, y, z), edge (m), kind, class and how full (fabelica#29).
/// (async, as mo_pick: asked with each pose, not on the main thread while a run holds the record)
#[tauri::command]
pub(crate) async fn mo_workpieces(run: u64, at: Option<f64>) -> Vec<modelica::Workpiece> {
    modelica::workpieces(run, at)
}

/// Run `run`'s classes of workpieces, their looks for the 3D view (a workpiece's class n the n-th).
#[tauri::command]
pub(crate) async fn mo_workpiece_looks(run: u64) -> Vec<modelica::WorkpieceClass> {
    modelica::workpiece_looks(run)
}

/// A run's inputs and parameters given beside the diagram's (a counterexample's run, the Requirements
/// tab), and the end it runs to in its StopTime's place.
#[derive(serde::Deserialize, Default)]
pub(crate) struct GivenIn {
    inputs: Vec<(String, String)>,
    params: Vec<(String, f64)>,
    stop: Option<f64>,
}
