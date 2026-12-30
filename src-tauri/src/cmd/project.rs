//! Commands: a project's settings (fabelica.json) and its chips' states.

use crate::modelica;
use std::sync::Mutex;
use crate::cmd::blocking;
use crate::files::write_atomic;

/// A project's settings: `fabelica.json` in its folder (None: none there, or unreadable).
#[tauri::command]
pub(crate) async fn project_read(dir: String) -> Option<String> {
    blocking(move || std::fs::read_to_string(modelica::project_file(std::path::Path::new(&dir))).ok()).await.ok().flatten()
}
/// A project's settings with one part changed (see `project_update`).
pub(crate) fn project_merge(mut p: serde_json::Map<String, serde_json::Value>, key: String, value: serde_json::Value, file: Option<String>) -> serde_json::Map<String, serde_json::Value> {
    match file {
        Some(f) => {
            let mut all = p.get(&key).and_then(|v| v.as_object().cloned()).unwrap_or_default();
            if value.as_array().is_some_and(|a| a.is_empty()) || value.is_null() {
                all.remove(&f);
            } else {
                all.insert(f, value);
            }
            p.insert(key, serde_json::Value::Object(all));
        }
        None => _ = p.insert(key, value),
    }
    if let Some(c) = p.get_mut("coupling").and_then(|c| c.as_object_mut()) {
        // (one from before goes too; the server's and the MQTT broker's as the client's)
        for k in ["password", "serverPassword", "mqttPassword"] {
            c.remove(k);
        }
    }
    p
}

/// One part of a project's settings written: `key` set to `value` (`file`: a diagram's own entry
/// under `key`, its snapshots; an empty one goes). Read, changed and written under one lock: two
/// windows of a folder saving at once lose neither's change. A coupling's password never goes in.
#[tauri::command]
pub(crate) async fn project_update(app: tauri::AppHandle, dir: String, key: String, value: serde_json::Value, file: Option<String>) -> Result<(), String> {
    use tauri::Emitter;
    // (a window on an installed library's or the MSL's own file, a class of it opened: that folder
    // is no project to write settings into; the library stays as it came)
    if library_own(std::path::Path::new(&dir)) {
        return Ok(());
    }
    let (libraries, snapshots) = (key == "libraries", key == "snapshots");
    let folder = dir.clone();
    blocking(move || project_change(std::path::Path::new(&dir), |p| project_merge(p, key, value, file))).await??;
    // (the chips' states no snapshot of the folder's diagrams names any more: gone, fabelica#18)
    if snapshots {
        blocking(move || prune_chips(std::path::Path::new(&folder))).await?;
    }
    // (the project's libraries: another window of the folder reads them anew, once they are written)
    if libraries {
        let _ = app.emit("libraries-changed", ());
    }
    Ok(())
}

/// A diagram saved into another folder (`to`) for the first time or anew: its snapshots' chips' states
/// (fabelica#18) copied into its `.fabelica/chips`, those `from` has there (`.fabelica/chips/<name>`) and
/// those kept in the app's folder (an unsaved diagram's, by their full paths); one there already kept.
/// Each copied chip's name in the snapshots now, (as it was, as it is), its place in `to`.
#[tauri::command]
pub(crate) fn mo_adopt_chips(from: String, to: String, chips: Vec<String>) -> Vec<(String, String)> {
    let (from, to, own) = (std::path::Path::new(&from), std::path::Path::new(&to), modelica::app_data().join("chip-snapshots"));
    chips.iter().filter_map(|c| {
        let p = std::path::Path::new(c);
        let (src, rel) = if c.starts_with(".fabelica/chips/") && !c.contains("..") {
            (from.join(c), c.clone())
        } else if p.parent() == Some(own.as_path()) {
            (p.to_path_buf(), format!(".fabelica/chips/{}", p.file_name()?.to_string_lossy()))
        } else {
            return None;
        };
        let dst = to.join(&rel);
        if !dst.exists() {
            std::fs::create_dir_all(dst.parent()?).ok()?;
            modelica::copy_fresh(&src, &dst).ok()?;
        }
        Some((c.clone(), rel))
    }).collect()
}

/// The MCU blocks' chips' states in `dir`'s `.fabelica/chips` that none of the folder's diagrams'
/// snapshots in its fabelica.json names (one deleted, fabelica#18), an hour old: removed. None read:
/// none removed.
pub(crate) fn prune_chips(dir: &std::path::Path) {
    let chips = dir.join(".fabelica").join("chips");
    let Ok(listed) = std::fs::read_dir(&chips) else { return };
    let Some(p) = std::fs::read(modelica::project_file(dir)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return };
    let named: std::collections::HashSet<String> = p["snapshots"].as_object().into_iter().flat_map(|o| o.values()).filter_map(|v| v.as_array()).flatten()
        .filter_map(|s| s["snap"]["chips"].as_array()).flatten().filter_map(|c| c.get(1)?.as_str().map(str::to_string)).collect();
    // (an hour old at least: one just kept, its snapshot not written yet (another window's of the folder
    // writing its own meanwhile), stays; so does an unsaved diagram's a while)
    let old = |f: &std::path::Path| std::fs::metadata(f).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() > 3600));
    for f in listed.flatten().map(|e| e.path()) {
        let name = f.file_name().map(|n| format!(".fabelica/chips/{}", n.to_string_lossy())).unwrap_or_default();
        if name.ends_with(".chip") && !named.contains(&name) && old(&f) {
            _ = std::fs::remove_file(&f);
        }
    }
}

/// A folder of a library that is kept as it came (the MSL, a library installed from GitHub): no
/// project's, nothing of fabelica's is written there.
pub(crate) fn library_own(dir: &std::path::Path) -> bool {
    modelica::installed_file(dir) || modelica::within(dir, modelica::msl_dir())
}

/// A project's settings changed by `f`, read and written under one lock.
pub(crate) fn project_change(dir: &std::path::Path, f: impl FnOnce(serde_json::Map<String, serde_json::Value>) -> serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    project_change_if(dir, |p| Ok(f(p)))
}

/// [project_change] by a change that may be refused: then nothing is written, the file stays as
/// it is, and why is said.
pub(crate) fn project_change_if(dir: &std::path::Path, f: impl FnOnce(serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Map<String, serde_json::Value>, String>) -> Result<(), String> {
    static PROJECT: Mutex<()> = Mutex::new(());
    let _one = PROJECT.lock().unwrap_or_else(|e| e.into_inner());
    let path = dir.join("fabelica.json");
    // (none, damaged or not ours: written anew; a nomosim.json of before read, fabelica.json written)
    let p = std::fs::read(modelica::project_file(dir)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(f(p)?)).map_err(|e| e.to_string())? + "\n";
    write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    /// A project's settings changed under their lock; a change that is refused writes nothing.
    #[cfg(unix)]
    #[test]
    fn a_refused_project_change_leaves_the_file_as_it_is() {
        let dir = std::env::temp_dir().join(format!("fabelica-project-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("fabelica.json");
        super::project_change(&dir, |mut p| { p.insert("libraries".into(), serde_json::json!(["/a"])); p }).unwrap();
        let was = std::fs::read_to_string(&file).unwrap();
        assert!(was.contains("/a"));
        // (as written by hand, not as fabelica would write it: a refusal does not rewrite it)
        std::fs::write(&file, "{ \"libraries\": [\"/a\"],   \"mine\": 1 }").unwrap();
        let refused = super::project_change_if(&dir, |_| Err("no".into()));
        assert_eq!(refused, Err("no".to_string()));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ \"libraries\": [\"/a\"],   \"mine\": 1 }");
        // (a change that goes through keeps what it does not know)
        super::project_change_if(&dir, |mut p| { p.insert("libraries".into(), serde_json::json!(["/b"])); Ok(p) }).unwrap();
        let now = std::fs::read_to_string(&file).unwrap();
        assert!(now.contains("/b") && now.contains("\"mine\": 1") && !now.contains("/a"));
        std::fs::remove_dir_all(dir).ok();
    }

    /// One part of a project's settings changed: the other diagrams' snapshots and the other parts
    /// stay, an emptied entry goes, a password never stays.
    #[test]
    fn project_parts_merge() {
        use serde_json::json;
        let p = json!({"coupling": {"mode": "client", "password": "x"}, "snapshots": {"A.mo": [1]}, "other": 1}).as_object().cloned().unwrap();
        let p = super::project_merge(p, "snapshots".into(), json!([2]), Some("B.mo".into()));
        assert_eq!(serde_json::Value::Object(p.clone()), json!({"coupling": {"mode": "client"}, "snapshots": {"A.mo": [1], "B.mo": [2]}, "other": 1}));
        let p = super::project_merge(p, "snapshots".into(), json!([]), Some("A.mo".into()));
        assert_eq!(p["snapshots"], json!({"B.mo": [2]}));
        assert_eq!(super::project_merge(p, "libraries".into(), json!(["/l"]), None)["libraries"], json!(["/l"]));
    }
}
