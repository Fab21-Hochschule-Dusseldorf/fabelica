//! Commands: the SPICE model library (its sources, search, curves of a model).

use crate::{curves, git, library};
use crate::cmd::child;
use crate::files::write_atomic;

// ---------------------------------------------------------------- model libraries

pub(crate) fn library_config(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    use tauri::Manager;
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("libraries.json"))
}

#[tauri::command]
pub(crate) async fn library_sources() -> Vec<library::Source> {
    library::sources()
}

#[tauri::command]
pub(crate) async fn library_set_sources(app: tauri::AppHandle, sources: Vec<library::Source>) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(&sources).map_err(|e| e.to_string())?;
    write_atomic(&library_config(&app)?, &json).map_err(|e| e.to_string())?;
    library::set_sources(sources);
    use tauri::Emitter;
    let _ = app.emit("libraries-changed", ()); // (every window's parts from them)
    Ok(())
}

#[tauri::command]
pub(crate) async fn library_search(query: String, kind: Option<String>, limit: usize) -> Vec<library::Entry> {
    // the first call may build the index (~0.2 s): off the async workers
    tauri::async_runtime::spawn_blocking(move || {
        let ix = library::index();
        ix.as_ref().map(|ix| ix.search(&query, kind.as_deref(), limit).into_iter().cloned().collect()).unwrap_or_default()
    })
    .await
    .unwrap_or_default()
}

/// A library model's characteristic curves (curves.rs), run by a `fabelica --curve` process of its
/// own (at most 10 s): the app's ngspice and its results stay as they are.
#[tauri::command]
pub(crate) async fn model_curve(name: String) -> Result<curves::Curves, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let req = {
            let ix = library::index();
            let ix = ix.as_ref().ok_or("no model library")?;
            let e = ix.get(&name).ok_or_else(|| format!("{name}: not in the libraries"))?;
            if !curves::shown(&e.kind) {
                return Err(format!("no curves for a {} model", e.kind));
            }
            curves::Request { kind: e.kind.clone(), name: e.name.clone(), defs: ix.resolve(&e.name, &mut std::collections::HashSet::new()) }
        };
        let out = child("--curve", &serde_json::to_vec(&req).map_err(|e| e.to_string())?, std::time::Duration::from_secs(10), "the model's curves took too long")?;
        serde_json::from_slice(&out).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The library's entries counted by kind and source (the component library's tree).
#[tauri::command]
pub(crate) async fn library_groups() -> Vec<(String, String, usize)> {
    tauri::async_runtime::spawn_blocking(|| library::index().as_ref().map(|ix| ix.groups()).unwrap_or_default()).await.unwrap_or_default()
}

/// The entries of one source and kind (`NPN|PNP`), by name, at most `limit`.
#[tauri::command]
pub(crate) async fn library_list(kind: String, source: String, limit: usize) -> Vec<library::Entry> {
    tauri::async_runtime::spawn_blocking(move || library::index().as_ref().map(|ix| ix.list(&kind, &source, limit).into_iter().cloned().collect()).unwrap_or_default())
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub(crate) async fn library_text(name: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ix = library::index();
        let ix = ix.as_ref()?;
        ix.text(ix.get(&name)?)
    })
    .await
    .ok()?
}

/// Micro-Cap 12 (freeware since Spectrum Software closed in 2019): its LIBRARY folder unpacked from
/// the CD archive the user chose (mc12cd.zip) for local use. nomospice fetches nothing itself: where
/// the archive comes from is the user's choice. Uses the system's tar/unzip; nothing is executed.
#[tauri::command]
pub(crate) async fn library_unpack_microcap(app: tauri::AppHandle, zip: String) -> Result<Vec<library::Source>, String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("libraries").join("Micro-Cap 12");
    static UNPACKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if UNPACKING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Err("the Micro-Cap 12 library is already being unpacked".into());
    }
    let res = unpack_microcap(app, zip, dir).await;
    UNPACKING.store(false, std::sync::atomic::Ordering::SeqCst);
    res
}

/// `library_unpack_microcap` into `dir`, its one place: one there already is replaced only if no
/// source uses it (an earlier unpack whose source was removed); nothing else is touched.
pub(crate) async fn unpack_microcap(app: tauri::AppHandle, zip: String, dir: std::path::PathBuf) -> Result<Vec<library::Source>, String> {
    // (a source of it or of a folder in it; not one of a folder around it, the home folder say)
    let in_use = |dir: &std::path::Path| library::sources().iter().any(|s| s.path.starts_with(dir));
    const IN_USE: &str = "the Micro-Cap 12 library is unpacked already (listed under Model Libraries; to unpack it anew, remove it there first)";
    if in_use(&dir) {
        return Err(IN_USE.into());
    }
    let at = dir.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let zip = std::path::Path::new(&zip);
        // (unpacked beside its place, one file system: renamed into it once complete)
        let staging = at.with_file_name(".Micro-Cap 12.new");
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        let mut cmd = if cfg!(target_os = "linux") {
            let mut c = git::command("unzip");
            c.args(["-q", "-o"]).arg(zip).arg("LIBRARY/*").arg("-d").arg(&staging);
            c
        } else {
            let mut c = git::command("tar"); // (bsdtar reads zip)
            c.arg("-xf").arg(zip).arg("-C").arg(&staging).arg("LIBRARY");
            c
        };
        let out = cmd.output().map_err(|e| {
            let _ = std::fs::remove_dir_all(&staging);
            format!("{cmd:?}: {e}")
        })?;
        let lib = staging.join("LIBRARY");
        // (unzip's 1: warnings only)
        if !(out.status.success() || cfg!(target_os = "linux") && out.status.code() == Some(1)) || !lib.is_dir() {
            let _ = std::fs::remove_dir_all(&staging);
            // (the tool's reason: its first line that gives one; not unzip's `[archive]` heading, not
            // tar's closing summary)
            let said = [&out.stderr, &out.stdout].map(|b| String::from_utf8_lossy(b).into_owned());
            let why = said.iter().flat_map(|t| t.lines()).map(str::trim).find(|l| !l.is_empty() && !l.starts_with('[') && !l.contains("Error exit delayed"));
            let why = why.map_or_else(|| if out.status.success() { "the archive has no LIBRARY folder".into() } else { out.status.to_string() }, |l| l.chars().take(200).collect());
            return Err(format!("{}: no LIBRARY folder unpacked ({why}): choose Micro-Cap 12's CD archive, mc12cd.zip", zip.display()));
        }
        // (an earlier unpack no source uses, asked again: the list may have changed meanwhile)
        if in_use(&at) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(IN_USE.into());
        }
        if let Err(e) = std::fs::remove_dir_all(&at).or_else(|e| if at.exists() { Err(e) } else { Ok(()) }) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("the earlier unpacked library at {} could not be replaced: {e}", at.display()));
        }
        let moved = std::fs::rename(&lib, &at).map_err(|e| e.to_string());
        let _ = std::fs::remove_dir_all(&staging);
        moved
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut list = library::sources();
    list.push(library::Source { name: "Micro-Cap 12".into(), path: dir, enabled: true });
    library_set_sources(app, list.clone()).await?;
    Ok(list)
}
