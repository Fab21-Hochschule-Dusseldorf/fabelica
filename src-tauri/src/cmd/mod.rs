//! The Tauri commands the frontend invokes by name, by concern; helpers they share.

pub(crate) mod analysis;
pub(crate) mod app;
pub(crate) mod docs;
pub(crate) mod export;
pub(crate) mod git;
pub(crate) mod library;
pub(crate) mod levels;
pub(crate) mod libs;
pub(crate) mod looks;
pub(crate) mod mcu;
pub(crate) mod mo_edit;
pub(crate) mod mo_run;
pub(crate) mod project;
pub(crate) mod spice;
pub(crate) mod verify;

use crate::modelica;

/// A project's library folders as the frontend names them.
/// (Its entries: folders, libraries of GitHub's where they are installed; then the user's for
/// every project and the user's own library folder: see modelica/libs.rs.)
pub(crate) fn lib_dirs(libraries: Option<Vec<String>>) -> Vec<std::path::PathBuf> {
    modelica::library_folders(&libraries.unwrap_or_default())
}

/// Work of rumoca's parser and the diagram writer off the async workers (the OPC UA coupling's
/// tasks run there).
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}
/// A process of this program's own (`fabelica --curve`, `--mo-preview`): `req` on its stdin, its
/// stdout back; killed after `limit` (said as `slow`).
pub(crate) fn child(arg: &str, req: &[u8], limit: std::time::Duration, slow: &str) -> Result<Vec<u8>, String> {
    use std::io::{Read, Write};
    let mut child = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg(arg)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    child.stdin.take().ok_or("no stdin")?.write_all(req).map_err(|e| e.to_string())?;
    // (its output read while it runs: a full pipe would stall it)
    let read = |mut r: Box<dyn Read + Send>| std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = r.read_to_end(&mut b);
        b
    });
    let (out, err) = (read(Box::new(child.stdout.take().ok_or("no stdout")?)), read(Box::new(child.stderr.take().ok_or("no stderr")?)));
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(slow.into());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if !status.success() {
        return Err(String::from_utf8_lossy(&err).lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it did not run").to_string());
    }
    Ok(out)
}
