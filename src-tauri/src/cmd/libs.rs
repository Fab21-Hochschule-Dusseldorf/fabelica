//! Commands: the Modelica libraries of a project and of every project (Modelica Libraries dialog).

use crate::modelica;
use crate::schematic::Item;
use crate::cmd::{blocking, lib_dirs};
use crate::cmd::project::{library_own, project_change_if};

/// The libraries of a project as the Modelica Libraries dialog lists them, in lookup order:
/// each with its packages and their versions; `text`: a diagram's, whose `uses` annotation is
/// held against them. `user`: the list for every project as it is kept (`libraries` shows an
/// entry the project lists too once, as the project's). `store`: where installed libraries are kept.
#[derive(serde::Serialize)]
pub(crate) struct MoLibraries {
    libraries: Vec<modelica::LibraryInfo>,
    uses: Vec<modelica::Use>,
    user: Vec<String>,
    store: std::path::PathBuf,
}
#[tauri::command]
pub(crate) async fn mo_libraries(libraries: Option<Vec<String>>, text: Option<String>, dir: Option<String>) -> Result<MoLibraries, String> {
    blocking(move || {
        let project = libraries.unwrap_or_default();
        let folders = modelica::library_folders(&project);
        let store = modelica::library_store();
        // (a package of the diagram's own folder is there, and none of these lists)
        let uses = text.map(|t| {
            let all = modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &folders);
            modelica::uses_against(&t, &folders, &|name| all.has(name))
        });
        MoLibraries { libraries: modelica::libraries(&project), uses: uses.unwrap_or_default(), user: modelica::user_entries_in(&store), store }
    })
    .await
}

/// What was typed for a library of GitHub's (owner/repo, its page's address, with a version or
/// not), understood: the repository and the versions it offers (tags, the latest release first,
/// its default branch last); the version typed, if one was. A version typed while GitHub answers
/// no question (its hourly limit, no network): no versions, and why, so that one installs as typed.
#[tauri::command]
pub(crate) async fn mo_library_versions(source: String) -> Result<(String, Option<String>, Vec<String>, String), String> {
    let (owner, repo, reference) = modelica::github_source(&source)?;
    let (versions, why) = match modelica::github_versions(&owner, &repo).await {
        Ok(v) => (v, String::new()),
        Err(e) if reference.is_some() && !e.contains("no such repository") => (vec![], e),
        Err(e) => return Err(e),
    };
    // (a folder's page, …/tree/main/src: the version is the one the repository offers, not the path after it)
    let offered = reference.as_deref().and_then(|r| modelica::offered(&source, r, &versions));
    Ok((format!("{owner}/{repo}"), offered.or(reference), versions, why))
}

/// A library of GitHub's (`github:owner/repo@ref`) downloaded and installed, for every project
/// that lists it; every window's libraries anew. What it gives back: what stands in the way of
/// using the library, if anything ([modelica::library_problems]): it is installed all the same.
#[tauri::command]
pub(crate) async fn mo_library_install(app: tauri::AppHandle, entry: String) -> Result<Vec<String>, String> {
    use tauri::Emitter;
    let g = modelica::github_entry(&entry).ok_or_else(|| format!("{entry}: not a library of GitHub's (github:owner/repository@version)"))?;
    // (one at a time: another window's install of the same library waits, and finds it there)
    // ponytail: every install waits for the one before; a lock per library if downloads should go side by side
    static ONE: tauri::async_runtime::Mutex<()> = tauri::async_runtime::Mutex::const_new(());
    let _one = ONE.lock().await;
    // (there already, installed for another project: that one copy, not downloaded again and
    // replaced under a compile that reads it; the dialog knows only what this window lists)
    if !modelica::github_folder(&entry).is_some_and(|f| f.is_dir()) {
        modelica::github_install(&modelica::library_store(), &g).await?;
    }
    let _ = app.emit("libraries-changed", ());
    // (read once as the compiler reads it: what stands in the way of using it is said at the
    // install, not by the first model that places a class of it)
    let folder = modelica::github_folder(&entry).unwrap_or_default();
    blocking(move || modelica::library_problems(&folder)).await
}

/// An installed library of GitHub's deleted from this computer (a project that lists it shows
/// it as not installed).
#[tauri::command]
pub(crate) async fn mo_library_uninstall(app: tauri::AppHandle, entry: String) -> Result<(), String> {
    use tauri::Emitter;
    let g = modelica::github_entry(&entry).ok_or_else(|| format!("{entry}: not a library of GitHub's"))?;
    blocking(move || modelica::uninstall(&modelica::library_store(), &g)).await??;
    let _ = app.emit("libraries-changed", ());
    Ok(())
}

/// The libraries listed for every project, changed (an entry added, taken out or put in
/// another's place, in the list as it is kept then); the list now. Every window's libraries anew.
#[tauri::command]
pub(crate) async fn mo_user_libraries(app: tauri::AppHandle, change: modelica::ListChange) -> Result<Vec<String>, String> {
    use tauri::Emitter;
    let list = blocking(move || modelica::change_user_entries_in(&modelica::library_store(), &change)).await??;
    let _ = app.emit("libraries-changed", ());
    Ok(list)
}

/// A project's libraries changed likewise, in its fabelica.json as it is then (read, changed and
/// written under the project's lock: another window's change of the list meanwhile stays); the
/// list now. Every window's libraries anew.
#[tauri::command]
pub(crate) async fn mo_project_libraries(app: tauri::AppHandle, dir: String, change: modelica::ListChange) -> Result<Vec<String>, String> {
    use tauri::Emitter;
    // (a library's own folder is no project: see project_update)
    if library_own(std::path::Path::new(&dir)) {
        return Err("this folder is a library's own, kept as it came: it has no libraries of its own".into());
    }
    let list = blocking(move || {
        let mut now = vec![];
        // (a change that is refused: nothing written, the file as it is)
        project_change_if(std::path::Path::new(&dir), |mut p| {
            let was = p.get("libraries").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|l| l.as_str().map(str::to_string)).collect()).unwrap_or_default();
            now = modelica::changed_list(was, &change)?;
            p.insert("libraries".into(), now.iter().cloned().map(serde_json::Value::String).collect());
            Ok(p)
        })?;
        Ok::<_, String>(now)
    })
    .await??;
    let _ = app.emit("libraries-changed", ());
    Ok(list)
}

/// A diagram with its `uses` annotation set to the versions of the libraries it names, as they
/// are loaded now (`record` false: the annotation taken out).
#[tauri::command]
pub(crate) async fn mo_set_uses(items: Vec<Item>, libraries: Option<Vec<String>>, record: bool) -> Result<Vec<Item>, String> {
    blocking(move || {
        let libs = lib_dirs(libraries);
        let text = modelica::write(&items)?;
        let uses = if record { modelica::uses_for(&text, &libs) } else { vec![] };
        Ok(modelica::load(&modelica::set_uses(&text, &uses)?))
    })
    .await?
}
