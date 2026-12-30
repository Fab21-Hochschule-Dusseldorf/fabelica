//! Crash and quit recovery: each window's unsaved work mirrored to a file, offered again after a crash.

use std::sync::Mutex;
use crate::files::{is_stale, write_atomic};
use crate::windows::EXITING;

// Crash/quit recovery: each window mirrors its unsaved work to recovery-<id>.json, because some
// exits (Dock > Quit, logout, crashes) cannot be intercepted to ask about unsaved changes.
// - Liveness: each window holds an exclusive lock on its recovery-<id>.lock while open, so a .lock
//   we *can* lock belongs to a closed window or a dead instance and its .json is an orphan.
// - Data is written to a temp file, synced and renamed: a crash mid-write keeps the last snapshot.
// - <id> = pid + the process's start time + window, so a reused pid never touches an older file.
// - An orphan offered for restore stays on disk (and locked by us) until the user decided.
pub(crate) type Held = std::collections::BTreeMap<String, (std::fs::File, std::path::PathBuf)>;
pub(crate) static OWN: Mutex<Held> = Mutex::new(Held::new());
pub(crate) static CLAIM: Mutex<Held> = Mutex::new(Held::new());
/// One scan for orphans at a time: a scan locks every candidate while it looks, and windows
/// restoring at the same time would otherwise find each other's held.
pub(crate) static SCAN: Mutex<()> = Mutex::new(());
pub(crate) fn recovery_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // unsaved work lives here: private to the user, whatever the umask
    #[cfg(unix)]
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700)).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// This process's recovery files: `recovery-<pid>-<start>-` (a scan passes them over: an open
/// window's own; a dead instance of the same pid had another start).
pub(crate) fn own_prefix() -> &'static str {
    static P: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
        format!("recovery-{}-{t}-", std::process::id())
    })
}

/// Window `label`'s recovery file (its lock file taken on first use), and the guard over them all
/// (held for a whole save or clear).
pub(crate) fn own(app: &tauri::AppHandle, label: &str) -> Result<(std::sync::MutexGuard<'static, Held>, std::path::PathBuf), String> {
    let mut held = OWN.lock().map_err(|e| e.to_string())?;
    if !held.contains_key(label) {
        let base = recovery_dir(app)?.join(format!("{}{label}", own_prefix()));
        let lock = std::fs::File::create(base.with_extension("lock")).map_err(|e| e.to_string())?;
        if let Err(e) = lock.try_lock() {
            let _ = std::fs::remove_file(base.with_extension("lock")); // no lock: do not leak the file
            return Err(e.to_string());
        }
        held.insert(label.to_string(), (lock, base.with_extension("json")));
    }
    let json = held[label].1.clone();
    Ok((held, json))
}

#[tauri::command]
pub(crate) async fn recovery_save(app: tauri::AppHandle, window: tauri::Window, doc: serde_json::Value) -> Result<(), String> {
    // blocking file IO + fsync: keep it off the async workers other commands share
    // (under OWN: Quit's last clearing never comes between a write and its rename; writes wait
    // for each other on SAVES anyway)
    tauri::async_runtime::spawn_blocking(move || {
        let (_held, json) = own(&app, window.label())?;
        if EXITING.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(()); // (after Quit cleared them: not written again)
        }
        write_atomic(&json, doc.to_string().as_bytes()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn recovery_clear(window: tauri::Window) -> Result<(), String> {
    // (OWN may be held for another window's write: off the async workers)
    tauri::async_runtime::spawn_blocking(move || {
        let held = OWN.lock().map_err(|e| e.to_string())?;
        match held.get(window.label()) {
            Some((_, path)) if path.exists() => std::fs::remove_file(path).map_err(|e| e.to_string()),
            _ => Ok(()), // never saved anything: nothing to create or remove
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A closed window lets go of its recovery file: unlocked, so unsaved work it left (closed
/// without asking: never, but a crash of its page) is an orphan, offered at the next start (a
/// scan passes over this process's files); nothing left: gone.
pub(crate) fn recovery_release(label: &str) {
    if let Some((f, json)) = OWN.lock().ok().and_then(|mut h| h.remove(label)) {
        if !json.exists() {
            let _ = std::fs::remove_file(json.with_extension("lock"));
        }
        drop(f);
    }
    drop(CLAIM.lock().ok().and_then(|mut c| c.remove(label))); // (undecided: stays for the next launch)
}

/// Recovery files in `dir` of closed windows and dead instances (their lock files), newest first,
/// each locked by us while held (dropped: free again).
pub(crate) fn candidates(dir: &std::path::Path) -> Vec<(std::fs::File, std::path::PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut found = vec![];
    for p in entries.flatten().map(|e| e.path()) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = p.extension().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        // (this process's: its open windows' (a scan would hold a lock one is just taking))
        if !name.starts_with("recovery-") || name.starts_with(own_prefix()) {
            continue;
        }
        if name.contains(".nomospice-") && is_stale(&p) {
            let _ = std::fs::remove_file(&p); // interrupted write_atomic
        }
        if ext != "lock" {
            continue;
        }
        let Ok(f) = std::fs::File::open(&p) else { continue };
        if f.try_lock().is_err() {
            continue; // an open window owns it (ours too: a second handle cannot lock it either)
        }
        let json = p.with_extension("json");
        match std::fs::metadata(&json).and_then(|m| m.modified()) {
            Ok(t) => found.push((t, f, p)),
            // clean exit; "old" so a lock file another instance just created is never removed
            Err(_) if is_stale(&p) => drop((f, std::fs::remove_file(&p))),
            Err(_) => {}
        }
    }
    found.sort_by_key(|o| std::cmp::Reverse(o.0));
    found.into_iter().map(|(_, f, lock)| (f, lock)).collect()
}

/// Unsaved documents in `dir` of closed windows and dead instances, newest first, each locked by
/// us while held (dropped: free again). `limit`: at most this many.
pub(crate) fn orphans(dir: &std::path::Path, limit: usize) -> Vec<(std::fs::File, std::path::PathBuf, serde_json::Value)> {
    let mut out = vec![];
    for (f, lock) in candidates(dir) {
        if out.len() == limit {
            break;
        }
        let json = lock.with_extension("json");
        let Ok(bytes) = std::fs::read(&json) else { continue }; // transient read error: keep it
        match serde_json::from_slice(&bytes) {
            Ok(doc) => out.push((f, lock, doc)),
            Err(_) => {
                // corrupt: drop it (still locked by us) so older valid sessions get their turn
                let _ = std::fs::remove_file(json);
                let _ = std::fs::remove_file(&lock);
            }
        }
    }
    out
}

/// The newest unsaved document left by a closed window or a dead instance, for this window. It
/// stays on disk, locked by us, until `recovery_resolve`.
#[tauri::command]
pub(crate) async fn recovery_take(app: tauri::AppHandle, window: tauri::Window) -> Option<serde_json::Value> {
    // (file IO under a lock: off the async workers other commands share)
    tauri::async_runtime::spawn_blocking(move || {
        let _scan = SCAN.lock().ok()?;
        let (f, lock, doc) = orphans(&recovery_dir(&app).ok()?, 1).pop()?;
        CLAIM.lock().ok()?.insert(window.label().to_string(), (f, lock));
        Some(doc)
    })
    .await
    .ok()?
}

/// How many more unsaved documents wait to be restored (each in a window of its own).
#[tauri::command]
pub(crate) async fn recovery_count(app: tauri::AppHandle) -> usize {
    // (a corrupt one counted too: the window opened for it finds none and closes)
    tauri::async_runtime::spawn_blocking(move || {
        let _scan = SCAN.lock();
        recovery_dir(&app).map_or(0, |d| candidates(&d).len())
    })
    .await
    .unwrap_or(0)
}

/// The user answered the restore prompt. `keep`: the orphan becomes this window's recovery
/// file (atomic rename, no round trip through the UI); otherwise it is deleted. Both happen while
/// still holding the orphan's lock, so no other window or instance can claim it in between.
#[tauri::command]
pub(crate) async fn recovery_resolve(app: tauri::AppHandle, window: tauri::Window, keep: bool) -> Result<(), String> {
    // (OWN may be held for another window's write: off the async workers)
    tauri::async_runtime::spawn_blocking(move || resolve_now(&app, window.label(), keep)).await.map_err(|e| e.to_string())?
}
pub(crate) fn resolve_now(app: &tauri::AppHandle, label: &str, keep: bool) -> Result<(), String> {
    // (this window's file first: failing, the orphan stays claimed and locked, offered no second time)
    let own = if keep { Some(own(app, label)?) } else { None };
    let Some((f, lock)) = CLAIM.lock().map_err(|e| e.to_string())?.remove(label) else { return Ok(()) };
    let json = lock.with_extension("json");
    if let Some((_held, dest)) = own {
        std::fs::rename(&json, dest).map_err(|e| e.to_string())?;
    } else {
        let _ = std::fs::remove_file(&json);
    }
    let _ = std::fs::remove_file(&lock);
    drop(f);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn orphans_newest_first_skipping_open_windows() {
        let dir = std::env::temp_dir().join(format!("nomospice-orphans-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let t0 = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        let doc = |name: &str, json: &str, age: u64| {
            std::fs::File::create(dir.join(format!("{name}.lock"))).unwrap();
            let f = std::fs::File::create(dir.join(format!("{name}.json"))).unwrap();
            std::io::Write::write_all(&mut &f, json.as_bytes()).unwrap();
            f.set_modified(t0 + std::time::Duration::from_secs(age)).unwrap();
        };
        doc("recovery-1-1-main", r#"{"path":"old"}"#, 1);
        doc("recovery-1-2-doc-1", r#"{"path":"new"}"#, 2);
        doc("recovery-1-3-doc-2", r#"{"path":"open"}"#, 3); // a window still open: locked
        let open = std::fs::File::open(dir.join("recovery-1-3-doc-2.lock")).unwrap();
        open.try_lock().unwrap();
        doc("recovery-1-4-doc-3", "{", 4); // corrupt: removed
        let found = super::orphans(&dir, usize::MAX);
        let paths: Vec<_> = found.iter().map(|(_, _, d)| d["path"].as_str().unwrap()).collect();
        assert_eq!(paths, ["new", "old"]);
        assert!(!dir.join("recovery-1-4-doc-3.json").exists());
        // held while found: another look skips them; let go: there again (one at a time)
        assert!(super::orphans(&dir, usize::MAX).is_empty());
        drop(found);
        // (looked for again for up to 2 s: in a full parallel test run the lock was seen held a
        // moment after its file was closed, once in a few runs; never in this test alone)
        let again = (0..20).find_map(|_| Some(super::orphans(&dir, 1)).filter(|o| !o.is_empty()).or_else(|| (std::thread::sleep(std::time::Duration::from_millis(100)), None).1));
        assert_eq!(again.map_or(0, |o| o.len()), 1);
        drop(open);
        std::fs::remove_dir_all(dir).ok();
    }
}
