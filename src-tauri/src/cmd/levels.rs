//! Commands: design levels (fabelica#43): a diagram's loop plan, after its folder's standard.

use crate::cmd::{blocking, lib_dirs};
use crate::schematic::Item;
use crate::{modelica, project};

/// The loop plan of the window's diagram `items` (its folder `dir`: the `standard` of its fabelica.json;
/// none: the default standard), each loop with its rules, findings and what is not checked.
#[tauri::command]
pub(crate) async fn loop_plan(items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<serde_json::Value, String> {
    blocking(move || {
        let dir = dir.map(std::path::PathBuf::from);
        let standard = dir.as_deref().and_then(|d| project::read(d).rest.get("standard").cloned()).unwrap_or_default();
        modelica::loop_plan(&items, dir.as_deref(), &lib_dirs(libraries), &serde_json::json!({ "standard": standard }))
    })
    .await
}
