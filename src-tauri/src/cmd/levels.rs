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

/// The window's loop plan written to `path` (an `.aml`) as AutomationML, named after the diagram's `file`.
#[tauri::command]
pub(crate) async fn loop_plan_aml(path: String, items: Vec<Item>, dir: Option<String>, file: Option<String>, libraries: Option<Vec<String>>) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".aml") {
        return Err(format!("{path}: not an .aml file"));
    }
    blocking(move || {
        let dir = dir.map(std::path::PathBuf::from);
        let plan = modelica::loop_plan(&items, dir.as_deref(), &lib_dirs(libraries), &project::plan_inputs(dir.as_deref(), file.as_deref()));
        let model = file.as_deref().unwrap_or("untitled.mo").trim_end_matches(".mo").to_string();
        let aml = modelica::plan_aml(&plan, &model, &modelica::mtp::utc(std::time::SystemTime::now()));
        crate::files::write_atomic(std::path::Path::new(&path), aml.as_bytes()).map_err(|e| e.to_string())
    })
    .await?
}
