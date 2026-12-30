//! Commands: 3D looks and shapes (OpenSCAD, STEP/STL, previews).

use crate::modelica;
use crate::schematic::Item;
use crate::cmd::{blocking, lib_dirs};

/// An external shape's file (`modelica://…`, `file:///…`), its bytes as they are (the 3D view's STL, OBJ, DXF).
#[tauri::command]
pub(crate) async fn mo_shape_file(uri: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<tauri::ipc::Response, String> {
    blocking(move || modelica::shape_file(&uri, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?.map(tauri::ipc::Response::new)
}
/// A look's OpenSCAD text made by fabelica itself (fabelica#35): its triangles, colours, mass
/// properties where asked (`modelica::scad_look`'s bytes); `path`, its file's, where what it
/// includes is.
#[tauri::command]
pub(crate) async fn mo_scad_look(scad: String, path: Option<String>, defines: Vec<String>, mass: Option<bool>) -> Result<tauri::ipc::Response, String> {
    blocking(move || modelica::scad_look(&scad, path.as_deref().filter(|p| !p.is_empty()).map(std::path::Path::new), &defines, mass.unwrap_or(false))).await?.map(tauri::ipc::Response::new)
}
/// An OpenSCAD file of a part in the 3D view (`file`: a look's path, or a Fixture's `modelica://…`)
/// written as STEP or STL into `out`, made with the values it is drawn with (fabelica#35); what its
/// evaluation said. `scad`, no `file`: a library part's look by its text (its file the app's copy,
/// named to none).
#[tauri::command]
pub(crate) async fn mo_shape_export(file: String, defines: Vec<String>, out: String, dir: Option<String>, libraries: Option<Vec<String>>, scad: Option<String>) -> Result<String, String> {
    blocking(move || {
        // (in a process of its own, this one's `--shape-export`: an exception OpenCascade throws where it
        // cannot make a shape ends that process, not the app and what is open in it)
        // (a folder of this export's own: two at once not on each other's files)
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        // (made new, never one that is there already: in a /tmp all users share, another's folder of
        // that name, its `said` a link to one of this user's files, would have it overwritten)
        let mut tries = 0;
        let tmp = loop {
            let t = std::env::temp_dir().join(format!("fabelica-export-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
            match std::fs::create_dir(&t) {
                Ok(()) => break t,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tries < 100 => tries += 1,
                Err(e) => return Err(format!("{}: {e}", t.display())),
            }
        };
        // (the folder let go however it ends)
        let done = (|| {
            let said = tmp.join("said");
            let path = match scad.filter(|_| file.is_empty()) {
                Some(text) => {
                    let p = tmp.join("look.scad");
                    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
                    p
                }
                None => modelica::shape_path(&file, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))?,
            };
            let mut c = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
            c.arg("--shape-export").arg(&path).arg("--to").arg(&out).env("FABELICA_SAID", &said).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            for d in &defines {
                c.arg("-D").arg(d);
            }
            let mut child = c.spawn().map_err(|e| e.to_string())?;
            // (one OpenCascade never finishes, its mesher spinning on a shape it cannot mesh: stopped)
            // ponytail: a fixed 10 minutes; a cancel in the view if exports of that size are wanted
            let start = std::time::Instant::now();
            let status = loop {
                if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
                    break s;
                }
                if start.elapsed() > std::time::Duration::from_secs(600) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{}: its export not done after 10 minutes, stopped: a shape OpenCascade could not make", path.display()));
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            };
            let said = std::fs::read_to_string(&said).unwrap_or_default().trim().to_string();
            match (status.success(), said.is_empty()) {
                (true, _) => Ok(said),
                (false, true) => Err(format!("{}: its export ended without a word ({status}): a shape OpenCascade could not make", path.display())),
                (false, false) => Err(said),
            }
        })();
        let _ = std::fs::remove_dir_all(&tmp);
        done
    }).await?
}
/// A class's look at its start, alone (see `modelica::look_preview`): the run's id, its variables,
/// its looks, which way is up, a note.
#[tauri::command]
pub(crate) async fn mo_look_preview(window: tauri::Window, class: String, scope: String, mods: String, slot: u64, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<(u64, Vec<String>, Vec<modelica::Shaped>, Option<[f64; 3]>, String), String> {
    let slot = preview_slot(window.label(), slot)?;
    // (the project's libraries as a run has them: an installed one's folder, those of every project)
    blocking(move || modelica::look_preview(&class, &scope, &mods, slot, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?
}

/// A preview's slot of its window's own (one run each: another window's preview does not take its place).
/// Eight a window (ended with it, `forget_window`): one more is none.
pub(crate) fn preview_slot(label: &str, slot: u64) -> Result<u64, String> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    label.hash(&mut h);
    (slot < 8).then(|| (h.finish() % (1 << 40)) * 8 + slot).ok_or_else(|| format!("no preview slot {slot}"))
}

/// A document's own look at its start (see `modelica::doc_preview`).
#[tauri::command]
pub(crate) async fn mo_doc_preview(window: tauri::Window, items: Vec<Item>, slot: u64, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<(u64, Vec<String>, Vec<modelica::Shaped>, Option<[f64; 3]>, String), String> {
    let slot = preview_slot(window.label(), slot)?;
    blocking(move || modelica::doc_preview(&items, slot, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?
}

/// A look of the model's own made: its OpenSCAD file `scad` written beside the model `path` (one
/// there already kept: said), its `shape3d` annotation naming `parts` (frames) set; the diagram's items.
#[tauri::command]
pub(crate) async fn mo_make_look(items: Vec<Item>, path: String, scad: String, parts: Vec<String>) -> Result<Vec<Item>, String> {
    blocking(move || {
        let model = std::path::Path::new(&path);
        // (a file of no folder, an example not saved yet: none beside it, not the app's working folder)
        let stem = model.file_stem().and_then(|s| s.to_str()).filter(|_| model.is_absolute()).ok_or("save the model first: its look is a file beside it")?;
        // (its name in the annotation's string as it is: none of a quote or a backslash)
        if stem.contains(['"', '\\']) {
            return Err(format!("{stem}: a name with a quote or a backslash, which the model's annotation cannot name: rename the model's file first"));
        }
        let file = model.with_extension("scad");
        if file.exists() {
            // (not overwritten: it may be one written by hand; one an earlier make left, its model not saved, too)
            return Err(format!("{} is there already: name it in the model's shape3d, or move it away to make one anew", file.display()));
        }
        let list = parts.iter().map(|f| format!("Part(name = \"{f}\", frame = \"{f}\")")).collect::<Vec<_>>().join(", ");
        let call = format!("shape3d(file = \"{stem}.scad\", parts = {{{list}}})");
        // (the model's text first: the file only once it names it, none left beside a model that does not)
        let items = modelica::load(&modelica::set_shape3d(&modelica::write(&items)?, &call)?);
        std::fs::write(&file, scad).map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(items)
    })
    .await?
}

/// The looks' files as they are now (the 3D view asks again and again while they are edited): each
/// one's text, none where it cannot be read (an OpenSCAD file only, at most 1 MB).
#[tauri::command]
pub(crate) async fn mo_read_looks(paths: Vec<String>) -> Result<Vec<Option<String>>, String> {
    blocking(move || {
        Ok(paths.iter().map(|p| {
            let p = std::path::Path::new(p);
            // (an STL or STEP file's look: no text of it, its size and time of change instead, as the run's
            // look has them: written again, drawn anew)
            if p.extension().is_some_and(|e| ["stl", "step", "stp"].iter().any(|x| e.eq_ignore_ascii_case(x))) {
                return modelica::stl_stamp(p);
            }
            // (as the run read it: any encoding, its BOM off)
            (p.extension().is_some_and(|e| e.eq_ignore_ascii_case("scad")) && std::fs::metadata(p).is_ok_and(|m| m.len() <= 1 << 20)).then(|| std::fs::read(p).ok().map(|b| modelica::decode(&b).trim_start_matches('\u{feff}').to_string())).flatten()
        }).collect())
    })
    .await?
}

/// A look's OpenSCAD file opened in the program the system opens such a file with.
#[tauri::command]
pub(crate) async fn open_look(path: String) -> Result<(), String> {
    // (`open` waited for: not on the main thread)
    blocking(move || open_look_now(&path)).await?
}

pub(crate) fn open_look_now(path: &str) -> Result<(), String> {
    // (its separators the system's: `C:\proj/Pendulum.scad` as the 3D view joins one, Explorer's own)
    let p: std::path::PathBuf = std::path::Path::new(path).components().collect();
    let p = p.as_path();
    // (an STL or STEP file's look too: in the system's viewer of such files, a CAD program)
    let stl = p.extension().is_some_and(|e| ["stl", "step", "stp"].iter().any(|x| e.eq_ignore_ascii_case(x)));
    if !(stl || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("scad"))) || !p.is_file() {
        return Err(format!("{path}: no OpenSCAD, STL or STEP file"));
    }
    // (macOS: in the program that opens OpenSCAD files; none there, OpenSCAD not installed: the text editor)
    if cfg!(target_os = "macos") {
        let opened = std::process::Command::new("open").arg(p).status().map_err(|e| e.to_string())?;
        // (an STL or STEP file of no program to open it: said, not the text editor's bytes)
        if !opened.success() && stl {
            return Err(format!("{path}: no program here opens such files"));
        }
        if !opened.success() {
            std::process::Command::new("open").arg("-t").arg(p).status().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let opener = if cfg!(windows) { "explorer" } else { "xdg-open" };
    std::process::Command::new(opener).arg(p).spawn().map(|_| ()).map_err(|e| e.to_string())
}
