//! Commands: design levels (fabelica#43): a diagram's loop plan, after its folder's standard.

use crate::cmd::{blocking, lib_dirs};
use crate::schematic::Item;
use crate::{modelica, project};

/// The loop plan of the window's diagram `items` (its folder `dir`: the `standard` of its fabelica.json,
/// and the hand values kept for its `file`; none: the default standard), each loop with its rules, hand
/// values, findings and what is not checked.
#[tauri::command]
pub(crate) async fn loop_plan(items: Vec<Item>, dir: Option<String>, file: Option<String>, libraries: Option<Vec<String>>) -> Result<serde_json::Value, String> {
    blocking(move || {
        let dir = dir.map(std::path::PathBuf::from);
        modelica::loop_plan(&items, dir.as_deref(), &lib_dirs(libraries), &project::plan_inputs(dir.as_deref(), file.as_deref()))
    })
    .await
}
