//! Commands: a document's folder under git.

use crate::{git, schematic};
use crate::schematic::Item;

// ---------------------------------------------------------------- git

#[tauri::command]
pub(crate) async fn git_status(path: String) -> git::Status {
    tauri::async_runtime::spawn_blocking(move || git::status(std::path::Path::new(&path))).await.unwrap_or_default()
}

#[tauri::command]
pub(crate) async fn git_log(path: String) -> Result<Vec<git::Commit>, String> {
    tauri::async_runtime::spawn_blocking(move || git::log(std::path::Path::new(&path), 200)).await.map_err(|e| e.to_string())?
}

/// The schematic as it was in a commit.
#[tauri::command]
pub(crate) async fn git_show(path: String, hash: String) -> Result<Vec<Item>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        git::show(std::path::Path::new(&path), &hash).map(|b| schematic::load(&path, &b).0) // (a symbol's as one)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn git_commit(path: String, message: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git::commit(std::path::Path::new(&path), &message)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn git_init(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git::init(std::path::Path::new(&path))).await.map_err(|e| e.to_string())?
}
