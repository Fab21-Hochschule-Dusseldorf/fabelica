//! Commands: documents and their files: examples, open, save, export, symbols, Save As's files.

use crate::{modelica, schematic};
use crate::schematic::Item;
use crate::cmd::{blocking, lib_dirs};
use crate::cmd::project::{project_change, project_merge};
use crate::files::write_atomic;

/// The examples to offer, (theme, name, title) each: the Modelica diagrams by theme as the manual
/// has them (`TankWithPlc.mo`: a name with its extension is a diagram's), then the circuits. Names only:
/// `example` reads one when it is opened.
#[tauri::command]
pub(crate) fn examples() -> Vec<(String, String, String)> {
    let mo = modelica::example_index().into_iter().map(|(theme, id, title)| (theme, format!("{id}.mo"), title));
    mo.chain(schematic::EXAMPLES.iter().map(|(n, _)| ("Circuits".to_string(), n.to_string(), String::new()))).collect()
}

/// Where example `name` (a model's name, `LevelLoopPEA`) is in the manual: its theme's page and its entry
/// on it (`examples/pea.html#levellooppea`); none: no example of that name.
#[tauri::command]
pub(crate) fn example_page(name: String) -> Option<String> {
    modelica::example_page(&name)
}

/// An example's items, by its name in `examples` (off the main thread: a diagram is parsed).
#[tauri::command]
pub(crate) async fn example(name: String) -> Result<Vec<Item>, String> {
    match name.strip_suffix(".mo") {
        Some(id) => modelica::EXAMPLES.iter().find(|(n, _)| *n == id).map(|(_, s)| modelica::load(s)),
        None => schematic::EXAMPLES.iter().find(|(n, _)| *n == name).map(|(_, s)| schematic::parse_asc(s)),
    }
    .ok_or_else(|| format!("no example {name}"))
}

/// The folder example `name` opens in: the files it needs written there (its SPICE blocks'
/// schematics, its project's settings), in `dir` (a scene's) or the app's data folder's `examples`
/// (overwritten: the app's copy). None: an example without them, which opens in no folder.
#[tauri::command]
pub(crate) fn example_dir(app: tauri::AppHandle, name: String, dir: Option<String>) -> Result<Option<String>, String> {
    use tauri::Manager;
    let id = name.strip_suffix(".mo").unwrap_or(&name);
    let files: Vec<_> = modelica::EXAMPLE_FILES.iter().filter(|(e, ..)| *e == id).collect();
    let blobs: Vec<_> = modelica::EXAMPLE_BLOBS.iter().filter(|(e, ..)| *e == id).collect();
    if files.is_empty() && blobs.is_empty() {
        return Ok(None);
    }
    let dir = match dir {
        Some(d) => std::path::PathBuf::from(d),
        None => app.path().app_data_dir().map_err(|e| e.to_string())?.join("examples"),
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (_, file, text) in files {
        if *file == "fabelica.json" {
            // (the folder's settings, the other diagrams' too: the example's task put in, the rest kept)
            let task = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| v.get("learn").and_then(|l| l.get(format!("{id}.mo"))).cloned());
            if let Some(task) = task {
                project_change(&dir, |p| project_merge(p, "learn".into(), task, Some(format!("{id}.mo"))))?;
            }
            continue;
        }
        // (an MCU block's program in a folder of its own, `dimmer/main.py`; it and its description
        // written once: the edits of one who works on them are kept, the example opened again; a
        // class of the example's, BatchAbort's superstate, the app's copy, as the example's diagram)
        let to = dir.join(file);
        if (file.ends_with(".py") || file.ends_with(".mcu.json")) && to.is_file() {
            continue;
        }
        std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(|e| e.to_string())?;
        std::fs::write(&to, text).map_err(|e| e.to_string())?;
    }
    // (an FMU block's FMU: the app's copy, as the example's diagram)
    for (_, file, bytes) in blobs {
        std::fs::write(dir.join(file), bytes).map_err(|e| e.to_string())?;
    }
    Ok(Some(dir.to_string_lossy().into_owned()))
}

/// A project of the days fabelica was named nomosim, by the names now on disk (its folder's
/// diagrams, packages and local library folders, its settings file), before a diagram of it opens:
/// the files changed, their originals in `.nomosim-backup` beside them.
#[tauri::command]
pub(crate) async fn mo_convert_nomosim(dir: String) -> Vec<String> {
    blocking(move || modelica::convert_nomosim_project(std::path::Path::new(&dir)).iter().map(|p| p.to_string_lossy().into_owned()).collect()).await.unwrap_or_default()
}

/// Off the main thread: reading an iCloud-evicted or network file can block for a while.
#[tauri::command]
/// The items, and whether the file was a netlist (a schematic of one directive holding it: the
/// app saves it elsewhere, never over it).
pub(crate) async fn open_asc(path: String) -> Result<(Vec<Item>, bool), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        Ok(schematic::load(&path, &bytes))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn path_exists(path: String) -> bool {
    std::path::Path::new(&path).exists()
}

#[tauri::command]
pub(crate) async fn save_asc(app: tauri::AppHandle, path: String, items: Vec<Item>) -> Result<(), String> {
    // (a symbol's name is how schematics place it: one word, not a built-in symbol's, which wins)
    // (a file there already, opened and edited: written as asked)
    let symbol = schematic::is_symbol(&path);
    if symbol && !std::path::Path::new(&path).exists() {
        let stem = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if stem.contains(char::is_whitespace) {
            return Err(format!("“{stem}”: a symbol's name has no spaces (a schematic places it by name)"));
        }
        if schematic::builtin_symbol(&stem.to_lowercase()) {
            return Err(format!("{stem} is a built-in symbol's name, which a placed {stem} would be: choose another"));
        }
    }
    // (a symbol as one; Latin-1 like LTspice, UTF-16 if needed; Modelica in UTF-8; all off the
    // async workers, as the reading of what it is)
    let at = path.clone();
    let told = blocking(move || {
        // (a library's own file, opened as a class of it: the MSL's and an installed library's stay as they came;
        // an installed library's circuit, opened from the start page, too)
        if (modelica::is_diagram(&at) && modelica::within(std::path::Path::new(&at), modelica::msl_dir())) || modelica::installed_file(std::path::Path::new(&at)) {
            return Err("this file is part of a library that is kept as it came (the Modelica Standard Library, a library installed from GitHub): Save As… for a copy of your own".into());
        }
        let data = if modelica::is_diagram(&at) {
            modelica::write(&items)?.into_bytes()
        } else {
            schematic::encode(&if symbol { schematic::write_asy(&items) } else { schematic::write_asc(&items) })
        };
        write_atomic(std::path::Path::new(&at), &data).map_err(|e| e.to_string())?;
        // (a class's copy, Open class: saved back into the file it came from, in place of the class)
        let back = match modelica::is_diagram(&at).then(|| modelica::origin_of(std::path::Path::new(&at))).flatten() {
            None => None,
            Some(mut o) => {
                // (the bundled Fabelica library: a library folder's, if one has it by now)
                if o.file.is_none() {
                    o.file = modelica::fabelica_lib_in(&lib_dirs(Some(o.libraries.iter().map(|l| l.to_string_lossy().into_owned()).collect())));
                    if o.file.is_some() {
                        modelica::set_origin(std::path::Path::new(&at), &o)?;
                    }
                }
                let file = o.file.clone().ok_or(modelica::BUNDLED)?;
                if modelica::within(&file, modelica::msl_dir()) {
                    return Err(format!("{} is a class of the Modelica Standard Library, which is read only: saved in this copy only", o.class));
                }
                if modelica::installed_file(&file) {
                    return Err(format!("{} is a class of a library installed from GitHub, which is kept as downloaded (a version listed is that version in every project): saved in this copy only", o.class));
                }
                let text = modelica::splice(&String::from_utf8_lossy(&data), &modelica::decode(&std::fs::read(&file).map_err(|e| e.to_string())?), &o.class)?;
                write_atomic(&file, text.as_bytes()).map_err(|e| format!("{}: {e}", file.display()))?;
                Some(file)
            }
        };
        // (a symbol; a diagram's folder model or SPICE block, which other diagrams place: their windows draw it anew)
        Ok::<_, String>((symbol || modelica::is_diagram(&at) || modelica::is_spice_block(std::path::Path::new(&at)), back))
    }).await??;
    if told.0 {
        symbols_changed(&app, &path);
    }
    // (a library's class changed: every window's parts of it anew)
    if let Some(file) = told.1 {
        symbols_changed(&app, &file.to_string_lossy());
        use tauri::Emitter;
        let _ = app.emit("libraries-changed", ());
    }
    Ok(())
}

/// A symbol was written (`path`): the windows of its folder draw and netlist it anew.
pub(crate) fn symbols_changed(app: &tauri::AppHandle, path: &str) {
    use tauri::Emitter;
    let _ = app.emit("symbols-changed", path);
}

/// A block symbol for the schematic at `path` (`<name>.asy` beside it), from its port labels:
/// placed in another schematic of that folder, it stands for this one. The folder's symbol of that
/// name (any case) is written over if `replace`; else its file name comes back (None: written).
#[tauri::command]
pub(crate) async fn block_symbol(app: tauri::AppHandle, path: String, items: Vec<Item>, replace: bool) -> Result<Option<String>, String> {
    let path = std::path::PathBuf::from(path);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if schematic::builtin_symbol(&schematic::sym_key(&stem)) {
        return Err(format!("{stem} is the name of a built-in symbol, which a placed {stem} would be: save the schematic under another name first"));
    }
    if stem.contains(char::is_whitespace) {
        return Err(format!("“{stem}”: a symbol's name has no spaces (a schematic places it by name): save the schematic as e.g. {}.asc first", stem.split_whitespace().collect::<Vec<_>>().join("_")));
    }
    let data = schematic::encode(&schematic::block_asy(&items)?);
    tauri::async_runtime::spawn_blocking(move || {
        let dir = path.parent().unwrap_or(std::path::Path::new("."));
        let there = schematic::folder_contents(dir).0.remove(&schematic::sym_key(&stem));
        match there {
            Some(p) if !replace => Ok(Some(p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())),
            // (the one there: on a case-sensitive disk another case of it would not be the one used)
            there => {
                let to = there.unwrap_or_else(|| path.with_extension("asy"));
                write_atomic(&to, &data).map_err(|e| e.to_string())?;
                symbols_changed(&app, &to.to_string_lossy());
                Ok(None)
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// An animation's export (the 3D view's video, its glTF): its bytes as they are (`Request`'s raw body, not
/// a JSON array of megabytes), the file chosen in a save dialog in the header `path`, URI-encoded (a name
/// with umlauts); only .mp4 and .glb files, written like a schematic save.
#[tauri::command]
pub(crate) async fn export_bytes(request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("no bytes".into()) };
    let path = request.headers().get("path").and_then(|v| v.to_str().ok()).map(uri_decoded).ok_or("no path")?;
    if !path.to_lowercase().ends_with(".mp4") && !path.to_lowercase().ends_with(".glb") {
        return Err(format!("{path}: not an .mp4 or .glb file"));
    }
    let bytes = bytes.clone();
    tauri::async_runtime::spawn_blocking(move || write_atomic(std::path::Path::new(&path), &bytes)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

/// A URI component decoded (`%C3%BC` …), as JavaScript's encodeURIComponent writes it.
pub(crate) fn uri_decoded(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => (out.push(v), i += 3),
            (c, _) => (out.push(c), i += 1),
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Live netlist for the UI; includes are resolved too, only to surface their warnings.
/// SVG export (schematic, plots): only .svg files, written like a schematic save.
#[tauri::command]
pub(crate) async fn export_svg(path: String, svg: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".svg") {
        return Err(format!("{path}: not an .svg file"));
    }
    tauri::async_runtime::spawn_blocking(move || write_atomic(std::path::Path::new(&path), svg.as_bytes()))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Save As into another folder: the schematic's own symbols (`<name>.asy` next to it) that `names`
/// use, as (file, clash): clash when the new folder has a different file of that name (it would be
/// used instead, and is not overwritten). `copy`: copy the others there (else only list them).
#[tauri::command]
pub(crate) async fn folder_symbols(app: tauri::AppHandle, from: String, to: String, names: Vec<String>, copy: bool, doc: Option<String>) -> Result<Vec<(String, bool)>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (out, copied, failed) = folder_files(&from, &to, names, copy, doc);
        if let Some(file) = copied {
            symbols_changed(&app, &file); // (that folder's windows)
        }
        if failed.is_empty() { Ok(out) } else { Err(failed.join("; ")) }
    }).await.map_err(|e| e.to_string())?
}

/// [`folder_symbols`]' work: its files, each by its path in the folder (`dimmer/main.py`, an MCU
/// block's program in a folder of its own); the last one copied into `to` itself, not into a
/// subfolder; the copies that failed.
pub(crate) fn folder_files(from: &str, to: &str, names: Vec<String>, copy: bool, doc: Option<String>) -> (Vec<(String, bool)>, Option<String>, Vec<String>) {
    // the library's own rule for which .asy files are a folder's symbols
    let (old, old_sheets) = schematic::folder_contents(std::path::Path::new(&from));
    let (new, new_sheets) = schematic::folder_contents(std::path::Path::new(&to));
    let (mut out, mut failed): (Vec<(String, bool)>, Vec<String>) = (vec![], vec![]);
    let mut seen = std::collections::HashSet::new(); // (many parts share a symbol)
    let mut copied = None;
    // (a block's schematic goes along with its symbol, and the symbols it uses with it)
    let mut files: Vec<(std::path::PathBuf, Option<std::path::PathBuf>)> = vec![];
    // (a diagram's classes of its folder: its models' .mo files and its SPICE blocks' .asc
    // schematics, and what those place: a model's classes (.mo only: a name it uses is no
    // block), a block's symbols (.asy, as a schematic's); each name with what it may be)
    #[derive(Clone, Copy, PartialEq)]
    enum Is { Class, ModelUse, Symbol }
    let diagram = doc.as_deref().is_some_and(modelica::is_diagram); // (a schematic's blocks go by their symbols, below)
    let mut queue: std::collections::VecDeque<(String, Is)> = names.into_iter().map(|n| (n, if diagram { Is::Class } else { Is::Symbol })).collect();
    let listing = |d: &str| std::fs::read_dir(d).map(|rd| rd.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    let (old_files, new_files) = (listing(&from), listing(&to));
    let class_file = |files: &[std::path::PathBuf], n: &str, asc: bool| files.iter().find(|p| p.file_stem().is_some_and(|s| s == n) && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mo") || (asc && x.eq_ignore_ascii_case("asc")))).cloned();
    let own = |p: &std::path::Path| doc.as_deref().is_some_and(|d| same_file(std::path::Path::new(d), p));
    while let Some((n, is)) = queue.pop_front() {
        if let Some(src) = class_file(&old_files, &n, is == Is::Class).filter(|p| is != Is::Symbol && !own(p) && seen.insert(p.to_string_lossy().into_owned())) {
            if src.extension().is_some_and(|x| x.eq_ignore_ascii_case("mo")) {
                queue.extend(std::fs::read(&src).map(|b| modelica::idents(&modelica::decode(&b))).unwrap_or_default().into_iter().map(|n| (n, Is::ModelUse)));
            } else {
                queue.extend(std::fs::read(&src).map(|b| schematic::parse_asc(&schematic::decode(&b))).unwrap_or_default().into_iter().filter_map(|it| match it { Item::Sym { sym, .. } => Some((sym, Is::Symbol)), _ => None }));
            }
            files.push((src, class_file(&new_files, &n, is == Is::Class)));
            continue;
        }
        if is == Is::Class {
            // (an FMU block: its .fmu, a class of no .mo beside it)
            if let Some(src) = old_files.iter().find(|p| p.file_stem().is_some_and(|s| s == n.as_str()) && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("fmu"))).filter(|p| seen.insert(p.to_string_lossy().into_owned())) {
                files.push((src.clone(), new_files.iter().find(|p| p.file_name() == src.file_name()).cloned()));
            }
            // (an MCU block: its .mcu.json, its program, the modules beside it, its firmware)
            for src in modelica::mcu_files(std::path::Path::new(&from), &n).into_iter().filter(|p| seen.insert(p.to_string_lossy().into_owned())) {
                let there = src.strip_prefix(from).ok().map(|r| std::path::Path::new(&to).join(r)).filter(|p| p.exists());
                files.push((src, there));
            }
        }
        if is != Is::Symbol {
            continue; // (a diagram's names are classes: an .asy of a name its models use is none of its)
        }
        let key = schematic::sym_key(&n);
        let Some(src) = old.get(&key).filter(|_| seen.insert(key.clone())) else { continue };
        files.push((src.clone(), new.get(&key).cloned()));
        // (not where the new folder has its own symbol of that name, which it would turn into a
        // block; not the document itself, a test bench of its own block, which is saved anyway)
        // (the new folder's own symbol of that name: its sheet goes along only if that is this same symbol)
        let bytes = std::fs::read(src).ok();
        let same = new.get(&key).is_none_or(|t| std::fs::read(t).ok() == bytes);
        let def = bytes.map(|b| schematic::parse_asy(&key, &schematic::decode(&b))).filter(|d| same && d.calls_sheet());
        if let (Some(def), Some(sheet)) = (def, old_sheets.get(&key).filter(|p| !own(p))) {
            // (only one the netlist would take as its block's: not a library part's test bench)
            let items = std::fs::read(sheet).map(|b| schematic::parse_asc(&schematic::decode(&b))).unwrap_or_default();
            if def.sheet_fits(&items).is_ok() {
                files.push((sheet.clone(), new_sheets.get(&key).cloned()));
                queue.extend(items.into_iter().filter_map(|it| match it { Item::Sym { sym, .. } => Some((sym, Is::Symbol)), _ => None }));
            }
        }
    }
    for (src, there) in files {
        let src = &src;
        // (as the old folder has it: a file in a subfolder of it to the same one in the new)
        let rel = src.strip_prefix(from).map(std::path::Path::to_path_buf).unwrap_or_else(|_| src.file_name().unwrap_or_default().into());
        let file = rel.to_string_lossy().replace('\\', "/");
        match there {
            Some(there) => {
                // a different file of that name there: it would be used instead (an identical
                // one is simply the same symbol: nothing to tell)
                if std::fs::read(src).ok() != std::fs::read(there).ok() {
                    out.push((file, true));
                }
            }
            None => {
                // every file tried: one that fails does not keep the others back
                if copy {
                    let dst = std::path::Path::new(&to).join(&rel);
                    match dst.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::copy(src, &dst)) {
                        Ok(_) if rel.parent().is_some_and(|p| p.as_os_str().is_empty()) => copied = Some(dst.to_string_lossy().into_owned()),
                        Ok(_) => {}
                        Err(e) => failed.push(format!("{file}: {e}")),
                    }
                }
                out.push((file, false));
            }
        }
    }
    (out, copied, failed)
}

/// Whether two paths name one file (another case on a case-insensitive disk, a link, `..`).
#[cfg(unix)]
pub(crate) fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    matches!((std::fs::metadata(a), std::fs::metadata(b)), (Ok(x), Ok(y)) if (x.dev(), x.ino()) == (y.dev(), y.ino()))
}
#[cfg(not(unix))]
pub(crate) fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).map(|c| c.to_string_lossy().to_lowercase());
    matches!((canon(a), canon(b)), (Ok(x), Ok(y)) if x == y)
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn a_uri_component_is_decoded() {
        assert_eq!(super::uri_decoded("/Users/m%C3%BCller/a%20b%25.mp4"), "/Users/müller/a b%.mp4");
        assert_eq!(super::uri_decoded("100%"), "100%");
    }

    /// Save As into another folder: an MCU block's .mcu.json goes along, with its program in a folder
    /// of its own and the module beside that; copied, they are the new folder's and not offered again.
    #[test]
    fn an_mcu_block_goes_along() {
        let base = std::env::temp_dir().join(format!("fabelica-carry-{}", std::process::id()));
        let (from, to) = (base.join("a"), base.join("b"));
        std::fs::create_dir_all(from.join("dimmer")).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(from.join("Pico.mcu.json"), r#"{"program": "dimmer/main.py", "in": ["GP26"]}"#).unwrap();
        std::fs::write(from.join("dimmer/main.py"), "import pid\n").unwrap();
        std::fs::write(from.join("dimmer/pid.py"), "k = 1\n").unwrap();
        let (f, t, doc) = (from.to_string_lossy(), to.to_string_lossy(), Some(from.join("Plant.mo").to_string_lossy().into_owned()));
        let (out, copied, failed) = super::folder_files(&f, &t, vec!["Pico".into()], true, doc.clone());
        let files: Vec<&str> = out.iter().map(|(f, clash)| (assert!(!clash), f.as_str()).1).collect();
        assert_eq!((files, failed.len()), (vec!["Pico.mcu.json", "dimmer/main.py", "dimmer/pid.py"], 0));
        assert_eq!(copied, Some(to.join("Pico.mcu.json").to_string_lossy().into_owned()));
        assert_eq!(std::fs::read_to_string(to.join("dimmer/pid.py")).unwrap(), "k = 1\n");
        assert!(super::folder_files(&f, &t, vec!["Pico".into()], false, doc).0.is_empty());
        let _ = std::fs::remove_dir_all(base);
    }
}
