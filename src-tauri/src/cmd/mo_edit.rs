//! Commands: editing a Modelica diagram: its text, icon, experiment, checks, classes, previews.

use crate::{layout, modelica, project, schematic};
use crate::schematic::Item;
use std::sync::Mutex;
use crate::cmd::{blocking, child, lib_dirs};
use crate::cmd::project::library_own;

/// A Modelica diagram's source text as its items are now, and a text's items (the Text view).
#[tauri::command]
pub(crate) async fn mo_text(items: Vec<Item>) -> Result<String, String> {
    blocking(move || modelica::write(&items)).await?
}
#[tauri::command]
pub(crate) async fn mo_parse(text: String) -> Result<Vec<Item>, String> {
    blocking(move || modelica::load(&text)).await
}
/// A Modelica model's icon to edit (the Icon view), and the text with an edited icon: the
/// graphics as written (kept ones) or as drawn (new and changed ones).
#[tauri::command]
pub(crate) async fn mo_icon(text: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<modelica::IconDoc, String> {
    blocking(move || modelica::icon(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?
}
#[tauri::command]
/// (each: as written, or as drawn and what it was written as before it moved)
/// `ports`: its connectors where the Icon view has them now (none: none moved)
pub(crate) async fn mo_set_icon(text: String, graphics: Vec<(Option<String>, Option<Item>, Option<String>)>, ports: Option<Vec<Item>>) -> Result<String, String> {
    let list: Vec<String> = graphics.into_iter().filter_map(|(src, item, was)| src.or_else(|| item.as_ref().and_then(|it| modelica::icon_graphic(it, was.as_deref())))).collect();
    blocking(move || {
        let text = modelica::set_icon(&text, &list)?;
        match ports {
            Some(ports) => modelica::set_icon_ports(&text, &ports),
            None => Ok(text),
        }
    }).await?
}
/// A subsystem of the parts `insts` (see modelica::subsystem; a superstate, modelica::superstate): the
/// model with it in their place, and the new class `name`'s text, to be written beside the model
/// (refused where a file of that name is).
#[tauri::command]
pub(crate) async fn mo_subsystem(text: String, insts: Vec<String>, name: String, dir: Option<String>, libraries: Option<Vec<String>>, superstate: Option<bool>) -> Result<(String, String), String> {
    blocking(move || {
        let at = dir.as_deref().map(std::path::Path::new);
        if at.is_some_and(|d| d.join(format!("{name}.mo")).exists()) {
            return Err(format!("{name}.mo is there already: choose another name"));
        }
        let lib = modelica::MoLib::for_dir(at, &lib_dirs(libraries));
        // (a superstate: a sequence's part of its own that a transition may abort, #22)
        if superstate == Some(true) { modelica::superstate(&text, &insts, &name, &lib) } else { modelica::subsystem(&text, &insts, &name, &lib) }
    }).await?
}
/// An icon graphic with an attribute set or removed (the icon editor's properties; no key: as it
/// is): its text and how it is drawn.
#[tauri::command]
pub(crate) async fn mo_graphic(src: String, key: Option<String>, value: Option<String>) -> Option<(String, modelica::MoShape)> {
    blocking(move || modelica::graphic_set(&src, key.as_deref(), value.as_deref())).await.ok().flatten()
}
/// A Modelica diagram's items with its model named `name` (saved as `name`.mo); None: so named.
#[tauri::command]
pub(crate) async fn mo_rename(items: Vec<Item>, name: String) -> Result<Option<Vec<Item>>, String> {
    blocking(move || {
        let src = modelica::write(&items)?;
        let out = modelica::rename_model(&src, &name);
        Ok((out != src).then(|| modelica::load(&out)))
    }).await?
}
/// A Modelica diagram's experiment (StopTime, Interval), and its items with another one.
#[tauri::command]
pub(crate) async fn mo_experiment(items: Vec<Item>) -> Result<(f64, f64, String), String> {
    blocking(move || {
        let text = modelica::write(&items)?;
        let (stop, dt) = modelica::experiment(&text);
        Ok((stop, dt, modelica::solver_of(&text)))
    })
    .await?
}
/// The model's solver set ("rk", "bdf", "auto").
#[tauri::command]
pub(crate) async fn mo_set_solver(items: Vec<Item>, solver: String) -> Result<Vec<Item>, String> {
    blocking(move || Ok(modelica::load(&modelica::set_solver(&modelica::write(&items)?, &solver)?))).await?
}
#[tauri::command]
/// `interval`: None, the model's own stays (no Interval: 500 steps of the new StopTime).
pub(crate) async fn mo_set_experiment(items: Vec<Item>, stop: f64, interval: Option<f64>) -> Result<Vec<Item>, String> {
    if !(stop > 0.0 && interval.is_none_or(|i| i > 0.0 && i <= stop)) {
        return Err("a stop time and an interval above 0, the interval at most the stop time".into());
    }
    blocking(move || Ok(modelica::load(&modelica::set_experiment(&modelica::write(&items)?, stop, interval)?))).await?
}
/// A Modelica text's syntax errors, where they are (as it is typed).
#[tauri::command]
pub(crate) async fn mo_check(text: String) -> Vec<modelica::Problem> {
    blocking(move || modelica::syntax(&text)).await.unwrap_or_default()
}

/// A diagram's text checked as a run compiles it (the Text view's Check): Ok, what it is; Err,
/// what is wrong where.
#[tauri::command]
pub(crate) async fn mo_check_model(text: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<modelica::Checked, Vec<modelica::Problem>> {
    blocking(move || modelica::check_model(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await.map_err(|e| vec![modelica::Problem::of(e)])?
}

/// The quick check of a diagram's text (after each edit): rumoca's editor diagnostics at their
/// places, about half a second; mo_check_model follows with the full one.
#[tauri::command]
pub(crate) async fn mo_quick_check(text: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<modelica::Problem> {
    blocking(move || modelica::quick_check(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await.unwrap_or_default()
}

/// What fabelica finds wrong in a Modelica diagram before rumoca compiles it, by part (the parts it
/// marks: media of a net, a mixture needed, open fluid ports; its loop plan's conflicts and findings,
/// after the standard and hand values of `file` in its folder).
#[tauri::command]
pub(crate) async fn mo_lint(items: Vec<schematic::Item>, dir: Option<String>, file: Option<String>, libraries: Option<Vec<String>>) -> Vec<modelica::Finding> {
    // (the lists read and their folders looked for off the async workers too: a listed folder on a
    // drive that is away answers late)
    blocking(move || {
        // (a listed library that is not installed is none of the folders: said, its classes are missing)
        let missing = modelica::not_installed(libraries.as_deref().unwrap_or_default());
        let libs = lib_dirs(libraries);
        let folder = dir.as_deref().map(std::path::Path::new);
        let mut found = modelica::lint_items(&items, folder, &libs);
        // (an unsaved diagram, no `file`: the default standard, as its Loop plan tab plans it)
        let inputs = crate::project::plan_inputs(file.as_ref().and(folder), file.as_deref());
        found.extend(modelica::plan_findings(&items, folder, &libs, &inputs));
        found.extend(missing);
        found
    })
    .await
    .unwrap_or_default()
}

/// The diagram's operator picture (VDI/VDE/NAMUR 2658-2), what its MTP would carry: its objects and lines,
/// for the editor to show the diagram as it; none: no process part in it. Err: a part's data unclear.
#[tauri::command]
pub(crate) async fn mo_picture(items: Vec<schematic::Item>, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<Option<modelica::hmi::Picture>, String> {
    blocking(move || modelica::hmi::of_items(&items, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?
}

/// Every class a Modelica text of `dir` can name (for completing names as they are typed).
#[tauri::command]
pub(crate) async fn mo_names(dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<(String, String, String)> {
    blocking(move || modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries)).names()).await.unwrap_or_default()
}

/// A class's components, its bases' too (for completing `tank.` as it is typed).
#[tauri::command]
pub(crate) async fn mo_members(name: String, dir: Option<String>, libraries: Option<Vec<String>>, scope: Option<String>) -> Vec<(String, String, String, String)> {
    blocking(move || modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries)).members(scope.as_deref().unwrap_or(""), &name)).await.unwrap_or_default()
}

/// A Modelica text laid out by rumoca's formatter.
#[tauri::command]
pub(crate) async fn mo_format(text: String) -> Result<String, String> {
    blocking(move || modelica::format(&text)).await?
}

/// The examples of the libraries a diagram in `dir` loads (the MSL's, a library's), for the start
/// page: full name, description, and for a library's circuit its file (a model's: none, Open class finds it).
#[tauri::command]
pub(crate) async fn mo_examples(dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<(String, String, Option<String>)> {
    blocking(move || {
        let folders = lib_dirs(libraries);
        let models = modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &folders).examples().into_iter().map(|(n, d)| (n, d, None));
        let circuits = modelica::asc_examples(&folders).into_iter().map(|(n, f)| (n, String::new(), Some(f.to_string_lossy().into_owned())));
        models.chain(circuits).collect()
    })
    .await
    .unwrap_or_default()
}

/// The Modelica classes a diagram in `dir` can place (the bundled library's, the folder's).
#[tauri::command]
pub(crate) async fn mo_classes(dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<(String, String, &'static str)> {
    blocking(move || modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries)).classes()).await.unwrap_or_default()
}

/// Overlap-free places for boxes over the diagram (faceplates), worked out by z3 (None: no room).
#[tauri::command]
pub(crate) async fn layout_boxes(layout: layout::Layout) -> Option<Vec<[i64; 2]>> {
    blocking(move || layout::place(&layout)).await.ok().flatten()
}

/// What a diagram's model inherits to draw: its bases' parts and connections, each base by its full
/// name ([`modelica::MoLib::inherited_items`]); none for a model that extends nothing.
#[tauri::command]
pub(crate) async fn mo_inherited(items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<Vec<(String, Vec<Item>)>, String> {
    blocking(move || {
        let text = modelica::write(&items)?;
        let q = modelica::scope_of(&text);
        Ok(modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries)).with_text(&text).inherited_items(&q))
    }).await?
}

/// The file class `name` is written in (a diagram of the folder, a library's file), to open it.
#[tauri::command]
pub(crate) async fn mo_class_file(name: String, dir: Option<String>, libraries: Option<Vec<String>>, scope: Option<String>) -> Option<String> {
    blocking(move || modelica::class_file(&name, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), scope.as_deref().unwrap_or("")).map(|p| p.to_string_lossy().into_owned())).await.ok().flatten()
}

/// Where the class a window has open comes from, if it is a class's copy (Open class).
#[tauri::command]
pub(crate) async fn mo_origin(path: String) -> Option<modelica::Origin> {
    // (`installed`: of a library installed from GitHub, read only, wherever its store is)
    blocking(move || modelica::origin_of(std::path::Path::new(&path)).map(|o| modelica::Origin { installed: o.file.as_deref().is_some_and(modelica::installed_file), ..o })).await.ok().flatten()
}

/// The bundled Fabelica library copied to be edited, for the class's copy at `path`: into its project's
/// Libraries folder (`to` "project", a library folder of that project from then on) or into the
/// user's own library folder; the copy is saved there from then on. Every window's library anew.
#[tauri::command]
pub(crate) async fn mo_copy_fabelica_lib(app: tauri::AppHandle, path: String, to: String) -> Result<(), String> {
    blocking(move || {
        let path = std::path::Path::new(&path);
        let mut o = modelica::origin_of(path).ok_or("not a library class's copy")?;
        let root = match to.as_str() {
            // (opened from a window on a library's own file: that folder is no project)
            "project" => o.project.clone().filter(|p| !library_own(p)).ok_or("opened from no project: into your own libraries instead")?.join("Libraries"),
            _ => modelica::user_libraries().ok_or("no home folder for your own libraries")?,
        };
        o.file = Some(modelica::copy_fabelica_lib(&root)?);
        if to == "project" {
            let lib = root.to_string_lossy().into_owned();
            project::change(o.project.as_deref().unwrap(), |p| {
                let all = p.libraries.get_or_insert_with(Vec::new);
                if !all.contains(&lib) {
                    all.insert(0, lib); // (first: before other library folders' copies of the Fabelica library)
                }
            })?;
            if !o.libraries.contains(&root) {
                o.libraries.insert(0, root);
            }
        }
        modelica::set_origin(path, &o)
    }).await??;
    use tauri::Emitter;
    let _ = app.emit("libraries-changed", ());
    Ok(())
}

/// What a `fabelica --mo-preview` process runs: a class's preview experiment, where.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct PreviewRequest {
    pub(crate) spec: modelica::PreviewSpec,
    pub(crate) dir: Option<String>,
    pub(crate) libs: Vec<std::path::PathBuf>,
    pub(crate) msl: std::path::PathBuf,
}

/// A Modelica class's preview for the component library (modelica.rs `preview_spec`): its short
/// experiment run by a `fabelica --mo-preview` process of its own (the window's run stays), one at
/// a time, at most 2 min; kept on disk by what it runs (the experiment, the class's and its
/// preview's definitions, this version), a failure too: asked again, it is there at once.
#[tauri::command]
pub(crate) async fn mo_preview(class: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<modelica::Preview, String> {
    // (one at a time; one asked for while another waited: the waiting one is not run, its window
    // has moved on)
    static ONE: Mutex<()> = Mutex::new(());
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let me = ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    blocking(move || {
        use std::hash::{Hash, Hasher};
        let libs = lib_dirs(libraries);
        let lib = modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &libs);
        let spec = lib.preview_spec(&class).ok_or("no preview: its icon says what it is")?;
        // ponytail: what the class uses (its bases, its parts' classes) is not in the key; this
        // version is (the bundled library and the MSL), the class's own definition and its preview's
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (env!("CARGO_PKG_VERSION"), &spec, lib.definition(&class), lib.definition(&modelica::preview_of(&class))).hash(&mut h);
        let file = crate::settings::config_dir().map(|d| d.join("previews").join(format!("{:016x}.json", h.finish())));
        if let Some(Ok(kept)) = file.as_ref().and_then(|f| std::fs::read(f).ok()).map(|b| serde_json::from_slice::<Result<modelica::Preview, String>>(&b)) {
            return kept;
        }
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if ASKED.load(std::sync::atomic::Ordering::SeqCst) != me {
            return Err("asked for another".into());
        }
        let req = PreviewRequest { spec, dir, libs, msl: modelica::msl_dir().to_path_buf() };
        let got = child("--mo-preview", &serde_json::to_vec(&req).map_err(|e| e.to_string())?, std::time::Duration::from_secs(120), "its experiment took too long")
            .and_then(|out| serde_json::from_slice::<Result<modelica::Preview, String>>(&out).map_err(|e| e.to_string()))
            .and_then(|r| r.map_err(|e| format!("its experiment failed: {e}")));
        // (kept: what it gave, or how it failed; not a run cut short)
        if let Some(f) = file.filter(|_| !matches!(&got, Err(e) if e.ends_with("too long"))) {
            let _ = std::fs::create_dir_all(f.parent().unwrap_or(&f));
            let _ = std::fs::write(&f, serde_json::to_vec(&got).unwrap_or_default());
        }
        got
    })
    .await?
}
