//! A project's settings: `fabelica.json` in its folder (`nomosim.json` in one of the days fabelica was
//! named nomosim). Read by [read]; changed only by [change] and [change_if], read, changed and written
//! under one lock (two windows of a folder saving at once lose neither's change), written beside it
//! and moved there (a write that breaks off leaves the file as it was). What it holds and this
//! version does not know is kept as it is; a file that is damaged is never written over.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
pub(crate) struct Project {
    /// The Coupling dialog's settings (src/store.ts `Coupling`), never a password; one written before
    /// the couplings went side by side has a single `mode` ([Project::profinet] reads both).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coupling: Option<Value>,
    /// Its library folders and `github:` entries, in lookup order (an entry not a string: left out).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "strings")]
    pub libraries: Option<Vec<String>>,
    /// By a diagram's file name: its snapshots, the run states it can start from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshots: Option<Value>,
    /// By a diagram's file name: its learned controller's training task (learn::Task).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learn: Option<Value>,
    /// By a diagram's file name: its Requirements tab's proof setup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prove: Option<Value>,
    /// The rest (another version's keys), kept as it is.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// A list's strings (another entry, or a list that is none: left out).
fn strings<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<String>>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?.map(|v| v.as_array().into_iter().flatten().filter_map(|l| l.as_str().map(str::to_string)).collect()))
}

/// The settings file of the project in `dir`: `fabelica.json`, else one of the days fabelica was
/// named nomosim, `nomosim.json`, where only that is there (read so; a change writes fabelica.json).
pub(crate) fn file(dir: &Path) -> PathBuf {
    let now = dir.join("fabelica.json");
    let before = dir.join("nomosim.json");
    if !now.is_file() && before.is_file() { before } else { now }
}

/// A project's `nomosim.json` of before renamed `fabelica.json`, where it has none of that name
/// (`keep`: the original kept first); the file renamed.
pub(crate) fn rename_nomosim(dir: &Path, keep: impl Fn(&Path)) -> Option<PathBuf> {
    let (before, now) = (dir.join("nomosim.json"), dir.join("fabelica.json"));
    if before.is_file() && !now.is_file() {
        keep(&before);
        if std::fs::rename(&before, &now).is_ok() {
            return Some(now);
        }
    }
    None
}

/// The file as it is written (None: none there, or unreadable).
pub(crate) fn text(dir: &Path) -> Option<String> {
    std::fs::read_to_string(file(dir)).ok()
}

/// The project's settings (None: no file there, or unreadable; not JSON: why; JSON but no object,
/// not ours: none set).
pub(crate) fn load(dir: &Path) -> Option<Result<Project, String>> {
    let bytes = std::fs::read(file(dir)).ok()?;
    Some(serde_json::from_slice::<Value>(&bytes).map_err(|e| e.to_string()).and_then(|v| Project::from_map(v.as_object().cloned().unwrap_or_default())))
}

/// The project's settings (none, damaged or not ours: none set).
pub(crate) fn read(dir: &Path) -> Project {
    load(dir).and_then(Result::ok).unwrap_or_default()
}

/// The project's settings changed by `f`, read and written under one lock.
pub(crate) fn change(dir: &Path, f: impl FnOnce(&mut Project)) -> Result<(), String> {
    change_if(dir, |p| {
        f(p);
        Ok(())
    })
}

/// [change] by a change that may be refused: then nothing is written, the file stays as it is, and
/// why is said. None there: written anew; a nomosim.json of before read, fabelica.json written. One
/// that does not read (damaged, not JSON, no object of settings): left as it is, nothing written, the
/// file and why said. Its keys stay in the order the file has them, a new one at its end.
pub(crate) fn change_if(dir: &Path, f: impl FnOnce(&mut Project) -> Result<(), String>) -> Result<(), String> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let at = file(dir);
    let damaged = |why: String| format!("{}: {why}; left as it is, nothing written (correct or remove it)", at.display());
    let before = match std::fs::read(&at) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(damaged(e.to_string())),
        Ok(b) => match serde_json::from_slice::<Value>(&b) {
            Ok(Value::Object(m)) => m,
            Ok(_) => return Err(damaged("not a project's settings (no JSON object)".into())),
            Err(e) => return Err(damaged(format!("damaged ({e})"))),
        },
    };
    let mut p = Project::from_map(before.clone()).map_err(damaged)?;
    f(&mut p)?;
    let now = p.into_map();
    let mut out = before;
    out.retain(|k, _| now.contains_key(k));
    out.extend(now);
    let text = serde_json::to_string_pretty(&Value::Object(out)).map_err(|e| e.to_string())? + "\n";
    crate::files::write_atomic(&dir.join("fabelica.json"), text.as_bytes()).map_err(|e| e.to_string())
}

/// What a diagram's loop plan takes from its folder (fabelica#43): the `standard`, and the hand values
/// kept for the diagram (`loop_plan` under its file name).
pub(crate) fn plan_inputs(dir: Option<&Path>, file: Option<&str>) -> Value {
    let rest = dir.map(|d| read(d).rest).unwrap_or_default();
    let hand = file.and_then(|f| rest.get("loop_plan")?.get(f).cloned()).unwrap_or_default();
    serde_json::json!({ "standard": rest.get("standard").cloned().unwrap_or_default(), "hand": hand })
}

impl Project {
    fn from_map(m: Map<String, Value>) -> Result<Project, String> {
        serde_json::from_value(Value::Object(m)).map_err(|e| e.to_string())
    }

    fn into_map(self) -> Map<String, Value> {
        match serde_json::to_value(self) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        }
    }

    /// One part changed (`project_update`): `key` set to `value` (`file`: a diagram's own entry under
    /// `key`, its snapshots; an empty one goes). A coupling's password never stays.
    pub(crate) fn merge(&mut self, key: String, value: Value, file: Option<String>) -> Result<(), String> {
        let mut p = std::mem::take(self).into_map();
        match file {
            Some(f) => {
                let mut all = p.get(&key).and_then(|v| v.as_object().cloned()).unwrap_or_default();
                if value.as_array().is_some_and(|a| a.is_empty()) || value.is_null() {
                    all.remove(&f);
                } else {
                    all.insert(f, value);
                }
                p.insert(key, Value::Object(all));
            }
            None => _ = p.insert(key, value),
        }
        if let Some(c) = p.get_mut("coupling").and_then(|c| c.as_object_mut()) {
            // (one from before goes too; the server's and the MQTT broker's as the client's)
            for k in ["password", "serverPassword", "mqttPassword"] {
                c.remove(k);
            }
        }
        *self = Project::from_map(p)?;
        Ok(())
    }

    /// The coupling's PROFINET side as Real time takes it, if it is on: the pn-device-sim's address and
    /// the signals' channels. (One written before the couplings went side by side: its one `mode`, as
    /// the app reads it, src/store.ts `migrated`.)
    pub(crate) fn profinet(&self) -> Option<(String, std::collections::HashMap<String, String>)> {
        let c = self.coupling.as_ref()?;
        let on = match c.get("profinet").and_then(|v| v.as_bool()) {
            Some(on) => on,
            None => c.get("server").is_none() && c.get("client").is_none() && c.get("mode").and_then(|m| m.as_str()) == Some("profinet"),
        };
        on.then(|| {
            let url = c.get("pn").and_then(|v| v.as_str()).unwrap_or("http://127.0.0.1:8099").trim().to_string();
            (url, serde_json::from_value(c.get("channels").cloned().unwrap_or_default()).unwrap_or_default())
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fabelica-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A project's settings changed under their lock; a change that is refused writes nothing.
    #[test]
    fn a_refused_project_change_leaves_the_file_as_it_is() {
        let dir = folder("refused");
        let file = dir.join("fabelica.json");
        super::change(&dir, |p| p.libraries = Some(vec!["/a".into()])).unwrap();
        let was = std::fs::read_to_string(&file).unwrap();
        assert!(was.contains("/a"));
        // (as written by hand, not as fabelica would write it: a refusal does not rewrite it)
        std::fs::write(&file, "{ \"libraries\": [\"/a\"],   \"mine\": 1 }").unwrap();
        let refused = super::change_if(&dir, |_| Err("no".into()));
        assert_eq!(refused, Err("no".to_string()));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ \"libraries\": [\"/a\"],   \"mine\": 1 }");
        // (a change that goes through keeps what it does not know)
        super::change_if(&dir, |p| Ok(p.libraries = Some(vec!["/b".into()]))).unwrap();
        let now = std::fs::read_to_string(&file).unwrap();
        assert!(now.contains("/b") && now.contains("\"mine\": 1") && !now.contains("/a"));
        std::fs::remove_dir_all(dir).ok();
    }

    /// One part of a project's settings changed: the other diagrams' snapshots and the other parts
    /// stay, an emptied entry goes, a password never stays.
    #[test]
    fn project_parts_merge() {
        let mut p: super::Project = serde_json::from_value(json!({"coupling": {"mode": "client", "password": "x"}, "snapshots": {"A.mo": [1]}, "other": 1})).unwrap();
        p.merge("snapshots".into(), json!([2]), Some("B.mo".into())).unwrap();
        assert_eq!(serde_json::to_value(&p).unwrap(), json!({"coupling": {"mode": "client"}, "snapshots": {"A.mo": [1], "B.mo": [2]}, "other": 1}));
        p.merge("snapshots".into(), json!([]), Some("A.mo".into())).unwrap();
        assert_eq!(p.snapshots, Some(json!({"B.mo": [2]})));
        p.merge("libraries".into(), json!(["/l"]), None).unwrap();
        assert_eq!(p.libraries, Some(vec!["/l".to_string()]));
    }

    /// Written back, what the file holds and fabelica does not know stays, as it was; its keys stay
    /// where they were, a key set anew comes at its end. A coupling of before, one `mode`, reads as
    /// its switch on.
    #[test]
    fn a_change_keeps_unknown_keys_and_the_files_order() {
        let dir = folder("order");
        let file = dir.join("fabelica.json");
        std::fs::write(&file, r#"{"mine": {"deep": [1, 2.5, null]}, "snapshots": {}, "coupling": {"mode": "profinet", "pn": " http://pn:1 ", "channels": {"a": "s/1"}}}"#).unwrap();
        let (url, channels) = super::read(&dir).profinet().unwrap();
        assert_eq!((url.as_str(), channels["a"].as_str()), ("http://pn:1", "s/1"));
        super::change(&dir, |p| p.learn = Some(json!({"A.mo": {}}))).unwrap();
        let now: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(now.keys().collect::<Vec<_>>(), ["mine", "snapshots", "coupling", "learn"]);
        assert_eq!(now["mine"], json!({"deep": [1, 2.5, null]}));
        // (switched by the flags of today: the old mode no longer counts)
        super::change(&dir, |p| p.coupling.as_mut().unwrap()["profinet"] = json!(false)).unwrap();
        assert!(super::read(&dir).profinet().is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    /// A file that does not read (damaged, or JSON but not an object) is not written over: the change
    /// fails, naming the file and why, and the file stays as it is.
    #[test]
    fn a_damaged_file_is_left_as_it_is() {
        let dir = folder("damaged");
        let file = dir.join("fabelica.json");
        for text in ["{ \"libraries\": [\"/a\", ", "[1, 2]"] {
            std::fs::write(&file, text).unwrap();
            let e = super::change(&dir, |p| p.libraries = Some(vec!["/b".into()])).unwrap_err();
            assert!(e.contains(&file.display().to_string()) && e.contains("nothing written"), "{e}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// Changes at the same time from several threads (windows): each one is in the file.
    #[test]
    fn changes_at_once_are_all_kept() {
        let dir = folder("together");
        std::thread::scope(|s| {
            for k in 0..8 {
                let dir = &dir;
                s.spawn(move || super::change_if(dir, |p| p.merge("snapshots".into(), json!([k]), Some(format!("D{k}.mo")))).unwrap());
            }
        });
        let snapshots = super::read(&dir).snapshots.unwrap();
        assert!((0..8).all(|k| snapshots[format!("D{k}.mo")] == json!([k])), "{snapshots}");
        std::fs::remove_dir_all(dir).ok();
    }
}
