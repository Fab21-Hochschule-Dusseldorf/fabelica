//! Commands: linearization, controller design (MPC, state feedback), grey-box identification,
//! learned controllers, the APC process.

use crate::{ident, learn, linear, modelica, opcua};
use crate::schematic::Item;
use crate::cmd::{blocking, lib_dirs};

/// The diagram linearized at an operating point (modelica.rs `linearization`): between its
/// analysis points and the inputs and outputs asked for; at a run's state (`op`, its snapshot), or
/// its start; its steady state searched first (`trim`).
#[tauri::command]
pub(crate) async fn mo_linearize(items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>, op: Option<modelica::Snapshot>, trim: bool, inputs: Vec<String>, outputs: Vec<String>) -> Result<modelica::LinOut, String> {
    blocking(move || modelica::linearization(&items, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), &modelica::LinAsk { op, trim, inputs, outputs })).await?
}

/// Measured data for the Identification tab, from a CSV file.
#[tauri::command]
pub(crate) async fn ident_csv(path: String) -> Result<ident::Data, String> {
    blocking(move || ident::read_csv(std::path::Path::new(&path))).await?
}

/// The data of this app's run `id`: its variables `names` at its recorded times.
#[tauri::command]
pub(crate) async fn ident_run_data(id: u64, names: Vec<String>) -> Result<ident::Data, String> {
    blocking(move || ident::run_data(id, &names)).await?
}

/// Run `id`'s variables `names` as a CSV file (a twin's run: the data another diagram is fitted to).
#[tauri::command]
pub(crate) async fn ident_save_csv(id: u64, names: Vec<String>, path: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".csv") {
        return Err(format!("{path}: not a .csv file"));
    }
    blocking(move || ident::write_csv(&ident::run_data(id, &names)?, std::path::Path::new(&path))).await?
}

/// The diagram's own signals (its input and output connectors): name, whether an input.
#[tauri::command]
pub(crate) fn ident_signals(items: Vec<Item>) -> Result<Vec<(String, bool)>, String> {
    Ok(modelica::signals(&items)?.into_iter().filter(|s| !s.0.boolean).map(|s| (s.0.name, s.0.input)).collect())
}

/// The diagram's parameters marked to estimate, fitted to `data` (what it does: `ident:say` events
/// to the window).
#[tauri::command]
pub(crate) async fn ident_fit(window: tauri::Window, items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>, data: ident::Data, ask: ident::Ask, fit: u64) -> Result<ident::Fitted, String> {
    blocking(move || ident::fit(&items, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), &data, &ask, fit, &|m| _ = tauri::Emitter::emit_to(&window, window.label(), "ident:say", m))).await?
}

/// Fit `fit` stopped, at its next run (also before it began).
#[tauri::command]
pub(crate) fn ident_stop(fit: u64) {
    ident::stop(fit);
}

/// The diagram's learned controller trained by `task` (each generation: a `learn:progress` event
/// to the window).
#[tauri::command]
pub(crate) async fn learn_train(window: tauri::Window, items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>, task: learn::Task, of: u64) -> Result<learn::Learned, String> {
    // (its window's: closed, the training stops)
    let _mine = learn::Owned::new(window.label(), of);
    blocking(move || learn::train(&items, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), &task, of, &|p| _ = tauri::Emitter::emit_to(&window, window.label(), "learn:progress", p))).await?
}

/// Training `of` stopped, at its next generation (also before it began); `abandon`: and not
/// checked either, its result is not wanted (its window opened another document).
#[tauri::command]
pub(crate) fn learn_stop(of: u64, abandon: Option<bool>) {
    if abandon.unwrap_or(false) {
        learn::abandon(of);
    } else {
        learn::stop(of);
    }
}

/// The operator station's session with an APC process's server: its url, the session, its
/// variables (name, node id).
pub(crate) static APC_SERVER: std::sync::Mutex<Option<(String, opcua::Client, Vec<(String, String)>)>> = std::sync::Mutex::new(None);

/// An APC process's server (`fabelica --apc`) as its operator station reads it: each variable's
/// name and value (browsed the first time, the session kept; a failed read drops it).
#[tauri::command]
pub(crate) async fn apc_read(url: String) -> Result<Vec<(String, f64)>, String> {
    blocking(move || {
        let mut g = APC_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref().is_none_or(|c| c.0 != url) {
            *g = None;
            // (its own variables: of string ids; not the server's standard ones, i=…)
            let names: Vec<(String, String)> = opcua::browse(&url, None, false, None, 3)?.into_iter().filter(|n| n.variable && n.id.contains(";s=")).map(|n| (n.name, n.id)).collect();
            opcua::browse_end();
            if names.is_empty() {
                return Err("its server has no APC variables (yet)".into());
            }
            *g = Some((url.clone(), opcua::Client::open(&url, None, false)?, names));
        }
        let (_, client, names) = g.as_mut().unwrap();
        let ids: Vec<String> = names.iter().map(|n| n.1.clone()).collect();
        match client.read(&ids) {
            Ok(v) => Ok(names.iter().map(|n| n.0.clone()).zip(v).collect()),
            Err(e) => {
                *g = None;
                Err(e)
            }
        }
    }).await?
}

/// An operator's setting written to an APC process's server (On, a set point, a limit).
#[tauri::command]
pub(crate) async fn apc_write(url: String, name: String, value: f64) -> Result<(), String> {
    blocking(move || {
        let mut g = APC_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        let (_, client, names) = g.as_mut().filter(|c| c.0 == url).ok_or("not connected to that APC")?;
        let id = names.iter().find(|n| n.0 == name).map(|n| n.1.clone()).ok_or_else(|| format!("{name}: not a variable of the APC's"))?;
        client.write(&[(id, value)])
    }).await?
}

/// An APC process started from this window (`fabelica --apc FILE`), and its last lines.
pub(crate) static APC_PROCESS: std::sync::Mutex<Option<(std::process::Child, std::sync::Arc<std::sync::Mutex<Vec<String>>>)>> = std::sync::Mutex::new(None);

/// Runs an APC file as a process of this PC's (the one started before stopped); what it says is
/// kept (`apc_log`).
#[tauri::command]
pub(crate) fn apc_start(path: String) -> Result<(), String> {
    use std::io::BufRead;
    apc_stop();
    let mut child = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("--apc")
        .arg(&path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let pipes: [Box<dyn std::io::Read + Send>; 2] = [Box::new(child.stdout.take().ok_or("no stdout")?), Box::new(child.stderr.take().ok_or("no stderr")?)];
    for pipe in pipes {
        let log = log.clone();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                let mut l = log.lock().unwrap_or_else(|e| e.into_inner());
                l.push(line);
                if l.len() > 200 {
                    l.remove(0);
                }
            }
        });
    }
    *APC_PROCESS.lock().unwrap_or_else(|e| e.into_inner()) = Some((child, log));
    Ok(())
}

/// Stops the APC process started here (also when fabelica quits); its lines stay.
#[tauri::command]
pub(crate) fn apc_stop() {
    if let Some((c, _)) = APC_PROCESS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// The APC process started here: its id, whether it runs, its last lines (none started: 0).
#[tauri::command]
pub(crate) fn apc_log() -> (u32, bool, Vec<String>) {
    let mut g = APC_PROCESS.lock().unwrap_or_else(|e| e.into_inner());
    g.as_mut().map_or((0, false, vec![]), |(c, log)| (c.id(), matches!(c.try_wait(), Ok(None)), log.lock().unwrap_or_else(|e| e.into_inner()).clone()))
}

/// A LinearMPC of a linearization's channel `input` → `output`, at the point where they are `u0`
/// and `y0`: its modifiers, the states it kept, what to look at.
#[tauri::command]
pub(crate) fn mo_linear_mpc(lin: linear::Lin, input: usize, output: usize, u0: f64, y0: f64) -> Result<(String, Vec<String>, Vec<String>), String> {
    linear::linear_mpc(&lin, input, output, u0, y0)
}

/// A state feedback (LQR) of a linearization's input: a block's expression, what to know of it.
#[tauri::command]
pub(crate) async fn mo_state_feedback(lin: linear::Lin, input: usize, x0: Vec<(String, f64)>, u0: f64) -> Result<(String, Vec<String>), String> {
    // (its iteration, of a hundred states seconds: not on the main thread)
    blocking(move || linear::state_feedback(&lin, input, &x0, u0)).await?
}
