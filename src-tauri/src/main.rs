// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// (the compiler allocates much, on all cores: Windows' own heap makes it twice as slow)
#[cfg(windows)]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod curves;
mod linear;
mod git;
mod ident;
mod learn;
mod laplace;
mod layout;
mod library;
mod manual;
mod mcp;
mod modelica;
mod ngspice;
mod coupling;
mod opcua;
mod profinet;
mod schematic;
mod st;
mod plcopen;
mod apc;

use schematic::{Item, Library, Netlist, SymbolDef};
use serde::Serialize;
use std::sync::Mutex;

struct Lib(Mutex<Library>);

// Async commands run off the main thread (symbol lookup may hit the disk).
#[tauri::command]
///
/// `mo`: for a Modelica diagram, whose names are Modelica classes first (a class `Filter` beside a
/// Filter.asy is the class); `libraries`: its project's library folders; `text`: the diagram's own
/// text but its components and connections (the classes written inside it, which no file has yet).
async fn symbols(window: tauri::Window, names: Vec<String>, dir: Option<String>, mo: Option<bool>, libraries: Option<Vec<String>>, scope: Option<String>, text: Option<String>, lib: tauri::State<'_, Lib>) -> Result<Vec<SymbolDef>, String> {
    let at = dir.as_deref().map(std::path::Path::new);
    // ponytail: the folder's and the library folders' .mo files are parsed on every request (the MSL once)
    // (off the runtime's workers: the OPC UA coupling's tasks run there; the libraries' lists and
    // folders are looked for there too, [lib_dirs]: a listed folder on a drive that is away answers late)
    let found: Vec<SymbolDef> = if mo.unwrap_or(false) {
        let (dir, names) = (dir.clone(), names.clone());
        blocking(move || {
            let libs = lib_dirs(libraries);
            let m = modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &libs);
            let m = match text { Some(t) => m.with_text(&t), None => m };
            names.iter().filter_map(|n| m.symbol_in(scope.as_deref().unwrap_or(""), n)).collect()
        }).await?
    } else {
        vec![] // (a schematic's: its symbol files only)
    };
    let mut defs = {
        let mut lib = lib.0.lock().unwrap_or_else(|e| e.into_inner());
        lib.sync(); // library sources switched off: their symbols go
        lib.set_dir(at, true); // a symbol saved there meanwhile counts
        lib.news_for(window.label()); // (this window has them now)
        if mo.unwrap_or(false) {
            vec![] // (a diagram's names are Modelica classes only: one that does not resolve has no symbol, not an LTspice part's of its name)
        } else {
            // (from symbol files: loaded as asked for, the folder's, LTspice's, a library's)
            names.iter().for_each(|n| _ = lib.get(n));
            lib.defs.values().cloned().collect::<Vec<SymbolDef>>()
        }
    };
    defs.extend(found);
    Ok(defs)
}

/// The examples to offer, (theme, name, title) each: the Modelica diagrams by theme as the manual
/// has them (`TankWithPlc.mo`: a name with its extension is a diagram's), then the circuits. Names only:
/// `example` reads one when it is opened.
#[tauri::command]
fn examples() -> Vec<(String, String, String)> {
    let mo = modelica::example_index().into_iter().map(|(theme, id, title)| (theme, format!("{id}.mo"), title));
    mo.chain(schematic::EXAMPLES.iter().map(|(n, _)| ("Circuits".to_string(), n.to_string(), String::new()))).collect()
}

/// Where example `name` (a model's name, `LevelLoopPEA`) is in the manual: its theme's page and its entry
/// on it (`examples/pea.html#levellooppea`); none: no example of that name.
#[tauri::command]
fn example_page(name: String) -> Option<String> {
    modelica::example_page(&name)
}

/// An example's items, by its name in `examples` (off the main thread: a diagram is parsed).
#[tauri::command]
async fn example(name: String) -> Result<Vec<Item>, String> {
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
fn example_dir(app: tauri::AppHandle, name: String, dir: Option<String>) -> Result<Option<String>, String> {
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
        // (a C firmware's sources as a MicroPython program's: its main.c, its CMakeLists.txt)
        let to = dir.join(file);
        let own = [".py", ".mcu.json", ".c", ".h", "CMakeLists.txt"].iter().any(|x| file.ends_with(x));
        if own && to.is_file() {
            continue;
        }
        std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(|e| e.to_string())?;
        std::fs::write(&to, text).map_err(|e| e.to_string())?;
    }
    // (an FMU block's FMU: the app's copy, as the example's diagram; a C firmware as its sources, once:
    // one built anew from them is kept)
    for (_, file, bytes) in blobs {
        let to = dir.join(file);
        if file.ends_with(".uf2") && to.is_file() {
            continue;
        }
        std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(|e| e.to_string())?;
        std::fs::write(&to, bytes).map_err(|e| e.to_string())?;
    }
    Ok(Some(dir.to_string_lossy().into_owned()))
}

/// A project of the days fabelica was named nomosim, by the names now on disk (its folder's
/// diagrams, packages and local library folders, its settings file), before a diagram of it opens:
/// the files changed, their originals in `.nomosim-backup` beside them.
#[tauri::command]
async fn mo_convert_nomosim(dir: String) -> Vec<String> {
    blocking(move || modelica::convert_nomosim_project(std::path::Path::new(&dir)).iter().map(|p| p.to_string_lossy().into_owned()).collect()).await.unwrap_or_default()
}

/// Off the main thread: reading an iCloud-evicted or network file can block for a while.
#[tauri::command]
/// The items, and whether the file was a netlist (a schematic of one directive holding it: the
/// app saves it elsewhere, never over it).
async fn open_asc(path: String) -> Result<(Vec<Item>, bool), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        Ok(schematic::load(&path, &bytes))
    })
    .await
    .map_err(|e| e.to_string())?
}

static SAVES: Mutex<()> = Mutex::new(());

/// Write a uniquely named temp file next to the target, sync, rename: a full disk or crash never
/// truncates the user's file. Mode, and on macOS xattrs (Finder tags) and ACLs, carry over (the
/// temp file is private until then). Symlinks are written through; a file we may not write is
/// refused like a plain write. Where a rename cannot preserve the file (hard
/// links) or the folder is not writable, it falls back to an in-place write.
fn write_atomic(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let _serial = SAVES.lock().unwrap_or_else(|e| e.into_inner());
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let exists = path.exists();
    if exists {
        std::fs::OpenOptions::new().write(true).open(&path)?; // ownership, ACLs, read-only: as fs::write
    }
    #[cfg(unix)]
    if std::fs::metadata(&path).is_ok_and(|m| std::os::unix::fs::MetadataExt::nlink(&m) > 1) {
        return std::fs::write(&path, data); // a rename would split the hard link
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let prefix = format!("{name}.nomospice-");
    if let Some(dir) = path.parent().filter(|_| !name.is_empty()) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with(&prefix) && is_stale(&e.path()) {
                let _ = std::fs::remove_file(e.path()); // leftover of an interrupted save
            }
        }
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let mut tmp = path.clone().into_os_string();
    tmp.push(format!(".nomospice-{}-{nanos}", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if exists {
        // private until copy_metadata applies the original mode; a new file just follows the umask
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    }
    let mut f = match opts.open(&tmp) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return std::fs::write(&path, data), // folder not writable
        Err(e) => return Err(e),
    };
    let res = f.write_all(data).and_then(|_| f.sync_all()).and_then(|_| {
        if exists {
            copy_metadata(&path, &tmp)?;
        }
        std::fs::rename(&tmp, &path)
    });
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Mode (via chmod, so the umask cannot strip group/other bits) and, on macOS, ACLs and
/// xattrs such as Finder tags. The modification time stays the new one.
fn copy_metadata(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::set_permissions(to, std::fs::metadata(from)?.permissions())?;
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{c_char, c_int, c_void, CString};
        use std::os::unix::ffi::OsStrExt;
        extern "C" {
            fn copyfile(from: *const c_char, to: *const c_char, state: *mut c_void, flags: u32) -> c_int;
        }
        const COPYFILE_ACL: u32 = 1 << 0;
        const COPYFILE_XATTR: u32 = 1 << 2;
        let (a, b) = (CString::new(from.as_os_str().as_bytes())?, CString::new(to.as_os_str().as_bytes())?);
        if unsafe { copyfile(a.as_ptr(), b.as_ptr(), std::ptr::null_mut(), COPYFILE_ACL | COPYFILE_XATTR) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Older than [`STALE`]: safe to treat as left behind by a dead process.
fn is_stale(p: &std::path::Path) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() > STALE)
}

#[tauri::command]
async fn path_exists(path: String) -> bool {
    std::path::Path::new(&path).exists()
}

#[tauri::command]
async fn save_asc(app: tauri::AppHandle, path: String, items: Vec<Item>) -> Result<(), String> {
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
fn symbols_changed(app: &tauri::AppHandle, path: &str) {
    use tauri::Emitter;
    let _ = app.emit("symbols-changed", path);
}

/// A block symbol for the schematic at `path` (`<name>.asy` beside it), from its port labels:
/// placed in another schematic of that folder, it stands for this one. The folder's symbol of that
/// name (any case) is written over if `replace`; else its file name comes back (None: written).
#[tauri::command]
async fn block_symbol(app: tauri::AppHandle, path: String, items: Vec<Item>, replace: bool) -> Result<Option<String>, String> {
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
async fn export_bytes(request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("no bytes".into()) };
    let path = request.headers().get("path").and_then(|v| v.to_str().ok()).map(uri_decoded).ok_or("no path")?;
    if !path.to_lowercase().ends_with(".mp4") && !path.to_lowercase().ends_with(".glb") {
        return Err(format!("{path}: not an .mp4 or .glb file"));
    }
    let bytes = bytes.clone();
    tauri::async_runtime::spawn_blocking(move || write_atomic(std::path::Path::new(&path), &bytes)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

/// A URI component decoded (`%C3%BC` …), as JavaScript's encodeURIComponent writes it.
fn uri_decoded(s: &str) -> String {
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
async fn export_svg(path: String, svg: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".svg") {
        return Err(format!("{path}: not an .svg file"));
    }
    tauri::async_runtime::spawn_blocking(move || write_atomic(std::path::Path::new(&path), svg.as_bytes()))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn netlist(items: Vec<Item>, dir: Option<String>, lib: tauri::State<'_, Lib>) -> Result<Netlist, String> {
    let mut nl = schematic::netlist(&items, &mut lib_at(&lib, dir.as_deref()));
    schematic::prepare_warnings(&nl.text, dir.as_deref().map(std::path::Path::new), &mut nl.warnings);
    Ok(nl)
}

#[derive(Serialize)]
struct Sim {
    netlist: Netlist,
    /// What ngspice actually got (sensors, inlined includes): the log's line numbers refer to it.
    simulated: String,
    run: Option<ngspice::Run>,
    log: Vec<String>,
    /// What a root locus can vary: the schematic's .params and R/C/L parts (`schematic::sweepable`)
    sweepable: Vec<String>,
    /// The schematic folder's symbols changed since last asked (edited there): reload them
    symbols: bool,
    /// a Modelica diagram's coupling signals (a run's ticks hold their values in this order)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    signals: Vec<modelica::Signal>,
    /// a Modelica run's variables' units (each plots in the pane of its unit)
    #[serde(skip_serializing_if = "std::collections::HashMap::is_empty")]
    units: std::collections::HashMap<String, String>,
    /// a Modelica run's signals that can be forced by hand: where each goes to, Boolean
    #[serde(skip_serializing_if = "Vec::is_empty")]
    forces: Vec<(String, bool)>,
    /// a Modelica run's parts of a 3D look, their parameters as the compiled model has them
    #[serde(skip_serializing_if = "Vec::is_empty")]
    shapes: Vec<modelica::Shaped>,
    /// its MultiBody shapes inside its parts: path, class, what their looks go by
    #[serde(skip_serializing_if = "Vec::is_empty")]
    msl: Vec<(String, String, String)>,
    /// what a Modelica run's start tells explicitly (a recipe left out of a run served to a POL)
    #[serde(skip_serializing_if = "Option::is_none")]
    notice: Option<String>,
    /// a Modelica run's World's gravity, where it has such parts (which way is up)
    #[serde(skip_serializing_if = "Option::is_none")]
    up: Option<[f64; 3]>,
}

/// The symbol library, set to the schematic's folder (its own .asy symbols): every netlisting goes
/// through here, so none uses another document's folder.
fn lib_at<'a>(lib: &'a Lib, dir: Option<&str>) -> std::sync::MutexGuard<'a, Library> {
    let mut lib = lib.0.lock().unwrap_or_else(|e| e.into_inner());
    lib.set_dir(dir.map(std::path::Path::new), false);
    lib
}

/// A root locus loads one .pz deck after another. A sweep holds this lock for its whole run, so a
/// simulation waits for it (one of the same window stops it first, via SWEEP_GEN; another window's
/// waits for all of it); traces check the run id instead.
static SWEEP: Mutex<()> = Mutex::new(());

/// SWEEP, waited for while `stop` says go on (another window's run or sweep may hold it, for
/// long); None: stopped meanwhile. (Polled by every waiter alike: none waits behind the others.)
fn sweep_lock(stop: impl Fn() -> bool) -> Option<std::sync::MutexGuard<'static, ()>> {
    loop {
        match SWEEP.try_lock() {
            Ok(g) => return Some(g),
            Err(std::sync::TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) if stop() => return None,
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
}
/// Bumped to stop a running sweep at its next step (a new simulation, or the locus panel's Halt).
static SWEEP_GEN: Mutex<std::collections::BTreeMap<String, u64>> = Mutex::new(std::collections::BTreeMap::new());
/// Window `who`'s sweep generation; `bump`: moved on first (its running sweep stops).
fn sweep_gen(who: &str, bump: bool) -> u64 {
    let Ok(mut g) = SWEEP_GEN.lock() else { return 0 };
    if !bump {
        return g.get(who).copied().unwrap_or(0); // (polled during a sweep: no allocation)
    }
    let n = g.entry(who.to_string()).or_insert(0);
    *n += 1;
    *n
}

/// `dir`: folder of the .asc, for relative `.include`/`.lib` paths.
#[tauri::command]
async fn simulate(window: tauri::Window, items: Vec<Item>, dir: Option<String>, lib: tauri::State<'_, Lib>) -> Result<Sim, String> {
    let who = window.label().to_string();
    let op = ngspice::begin(&who); // a Halt pressed from here on (netlisting, include expansion) still counts
    // the UI gets the clean netlist (same nets/insts/probes); the one with current sensors runs
    // both netlists from one state of the library (the UI's nets, insts, probes match what runs)
    let (mut netlist, sim, symbols) = {
        let mut lib = lib.0.lock().unwrap_or_else(|e| e.into_inner());
        // a run looks again: a symbol edited next to the schematic counts (the UI reloads it)
        lib.set_dir(dir.as_deref().map(std::path::Path::new), true);
        let symbols = lib.news_for(&who); // (changed since this window last loaded them)
        lib.reread_sheets();
        (schematic::netlist(&items, &mut lib), schematic::netlist_for_sim(&items, &mut lib), symbols)
    };
    // the newer request wins: this window's running root locus stops at its next step, then this
    // runs (another window's: this one waits for it)
    sweep_gen(&who, true);
    tauri::async_runtime::spawn_blocking(move || {
        let prepared = sim.prepared(dir.as_deref().map(std::path::Path::new), &mut netlist.warnings);
        let simulated = prepared.text().to_string();
        netlist.own_models_in(&simulated); // (an included .subckt of a model's name: not nomospice's)
        // (waiting for another window's root locus: this window's Halt still ends the wait)
        let sweep = sweep_lock(|| ngspice::halted_since(&who, op));
        let res = match &sweep {
            Some(_) => ngspice::run_until(&prepared, &|| ngspice::halted_since(&who, op)),
            None => Err(vec!["Halted before it ran (ngspice was busy with another window's run).".into()]),
        };
        drop(sweep);
        // for the s-plane view's root locus; from the user's deck, not the libraries
        let pz = res.as_ref().is_ok_and(|r| r.plot.starts_with("pz"));
        // (with the parameters only a .step sets: the locus runs on the first step's deck, where they are)
        let stepped = res.as_ref().is_ok_and(|r| !r.steps.is_empty()); // (its .step ran: the locus runs its first step)
        let sweepable = if pz {
            let mut s = schematic::sweepable(&netlist.text, &netlist.insts);
            if stepped {
                s.extend(schematic::step_params(&netlist.steps).into_iter().filter(|p| !s.iter().any(|x| x.eq_ignore_ascii_case(p))).collect::<Vec<_>>());
            }
            s
        } else {
            vec![]
        };
        match res {
            Ok(mut run) => Sim { netlist, simulated, sweepable, symbols, log: std::mem::take(&mut run.log), run: Some(run), signals: vec![], units: Default::default(), forces: vec![], shapes: vec![], msl: vec![], notice: None, up: None },
            Err(log) => Sim { netlist, simulated, sweepable, symbols, run: None, log, signals: vec![], units: Default::default(), forces: vec![], shapes: vec![], msl: vec![], notice: None, up: None },
        }
    }).await.map_err(|e| e.to_string())
}

/// Run a Modelica diagram with rumoca: a time plot of its variables, as a transient's, which
/// grows while the run goes (`mo:tick` events to its window; `pace`, `endless`: modelica::start).
///
/// `opcua`: the port of the OPC UA server that serves the run's coupling signals (None: not served);
/// `host`: the address its endpoints name (None: the default route's interface).
/// `client`: a PLC's OPC UA server to couple the run to, and the node id of a signal there with
/// `{name}` for its name (None: not coupled); `nodes`: a signal's own node id there.
/// `profinet`: a pn-device-sim's address, its stations coupled instead (crate::profinet), `nodes`
/// the signals' channels there (`station/channel id`). What a coupling says later: `mo:log` events.
#[tauri::command]
async fn simulate_mo(window: tauri::Window, items: Vec<Item>, dir: Option<String>, pace: f64, endless: bool, opcua: Option<u16>, client: Option<(String, String)>, nodes: Option<std::collections::HashMap<String, String>>, login: Option<(String, String)>, secure: Option<bool>, from: Option<modelica::Snapshot>, libraries: Option<Vec<String>>, host: Option<String>, profinet: Option<String>, channels: Option<std::collections::HashMap<String, String>>, server_login: Option<(String, String)>, server_secure: Option<bool>, mqtt: Option<modelica::Broker>, given: Option<GivenIn>) -> Result<Sim, String> {
    use tauri::Emitter;
    // (the server's login, its clients': its own; the OPC UA client's, the PLC's: `login`)
    let login_given = server_login.as_ref().is_some_and(|l| !l.0.is_empty());
    // (a login without its password, after a restart say: refused, not served with an empty one)
    let no_password = |l: &Option<(String, String)>| l.as_ref().is_some_and(|l| !l.0.is_empty() && l.1.is_empty());
    if opcua.is_some() && no_password(&server_login) || client.is_some() && no_password(&login) || mqtt.as_ref().is_some_and(|b| !b.user.trim().is_empty() && b.password.is_empty()) {
        return Err("the coupling's login has no password: type it in the coupling dialog (it is kept until fabelica quits, in no file)".into());
    }
    let st = blocking(move || {
        let (coupled, w) = (opcua.is_some() || client.is_some() || profinet.is_some(), window.clone());
        let libs = lib_dirs(libraries);
        // (served, a diagram of MTP blocks is a virtual PEA: their attributes the server's nodes, what the
        // POL writes the run's inputs in place of what the diagram gives them)
        // (a recipe in it left out there, the POL calling: said as the run starts)
        let notice = if opcua.is_some() { modelica::recipe_served_note(&items, dir.as_deref().map(std::path::Path::new), &libs) } else { None };
        let pea = if opcua.is_some() { modelica::mtp::lift_for_run(&items, dir.as_deref().map(std::path::Path::new), &libs)? } else { None };
        // (its texts, nodes of their own on the server: no signals of the run)
        let texts = pea.as_ref().map_or_else(Vec::new, |p| modelica::mtp::texts(&p.1));
        let items = pea.as_ref().map_or(items, |p| p.0.clone());
        // (a counterexample's run: its inputs and parameters, to its end where that is past the StopTime)
        let given = given.unwrap_or_default();
        let items = match given.stop {
            Some(t) => modelica::load(&modelica::run_to(&modelica::write(&items)?, t)?),
            None => items,
        };
        let given = modelica::Given { inputs: given.inputs, params: given.params, mqtt, ..Default::default() };
        // (to the window that runs it: another window's run is not this one's)
        let to = tauri::EventTarget::webview_window(window.label());
        let to2 = to.clone();
        // (this window's from now: closed while the model compiles, the run stops once it is there)
        let label = window.label().to_string();
        let before = {
            let mut o = MO_OWNER.lock().unwrap_or_else(|e| e.into_inner());
            let prev = o.iter().position(|(l, ..)| *l == label).map(|k| o.remove(k).1);
            o.push((label.clone(), 0, prev.unwrap_or(0))); // (its run before kept: closed meanwhile, that one stops too)
            prev
        };
        // (what the start is doing, while the page waits for it: its status line)
        let (w3, to3) = (w.clone(), to.clone());
        let phase: modelica::Phase = std::sync::Arc::new(move |p| _ = w3.emit_to(to3.clone(), "mo:phase", p));
        let told = phase.clone();
        // (its MQTT blocks over `mqtt`, the Coupling's broker, fabelica#40; none, MQTT off)
        let st = modelica::start_coupled(&items, dir.as_deref().map(std::path::Path::new), &libs, pace, endless, from, move |t| {
            // (while its coupling is being made: not yet)
            let c = match COUPLED.try_lock() {
                Ok(c) => Some(c.0),
                Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner().0),
                Err(std::sync::TryLockError::WouldBlock) => None,
            };
            if coupled && c == Some(t.id) {
                crate::coupling::publish(t.id, &t.values);
                crate::opcua::publish(&t.values);
                crate::opcua::acknowledge(t.t, &t.values);
            }
            // (the run's end ends its coupling: its server stops, a client's writes stop, the PLC's
            // side holding the last values as a device's would; one being made is waited for)
            if t.done {
                let mut c = COUPLED.lock().unwrap_or_else(|e| e.into_inner());
                c.1 = t.id;
                if c.0 == t.id {
                    crate::opcua::stop();
                    crate::coupling::end();
                    c.0 = 0;
                }
            }
            // (its plot in a window of its own, if one is open: there too)
            if let tauri::EventTarget::WebviewWindow { label } = &to {
                _ = w.emit_to(format!("plot-{label}").as_str(), "mo:tick", &t);
            }
            _ = w.emit_to(to.clone(), "mo:tick", t);
        }, phase, &given);
        let mut st = match st {
            Ok(st) => st,
            Err(e) => {
                // (not started: a run before it may still go, its window's as before)
                let mut o = MO_OWNER.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(k) = o.iter().position(|(l, r, _)| *l == label && *r == 0) {
                    match before {
                        Some(r) => o[k] = (label.clone(), r, 0),
                        None => _ = o.remove(k),
                    }
                }
                return Err(e);
            }
        };
        if let Some(p) = &pea {
            modelica::mtp::mark(&mut st.signals, &p.1, &p.2);
        }
        let mut coupling = COUPLED.lock().unwrap_or_else(|e| e.into_inner());
        // (stopped already, by another window's start: the coupling is that run's now, left alone)
        let coupled = coupled && modelica::is_live(st.id);
        // (the start's last phase: a client's connecting takes as long as its server lets it wait)
        if coupled {
            told("couple");
        }
        let (client, opcua, profinet) = if coupled { (client, opcua, profinet) } else { (None, None, None) };
        if coupled || coupling.0 == 0 {
            coupling.0 = if coupled { st.id } else { 0 };
            crate::coupling::end();
        }
        let w2 = window.clone();
        let run = st.id; // (its inputs: this run's only)
        let (set, say) = (move |n: &str, v| modelica::set_input(run, n, v), move |text| _ = w2.emit_to(to2.clone(), "mo:log", text));
        // (its couplings side by side, fabelica#39: each input one source, the PROFINET stations' by their
        // channels, the OPC UA client's the rest; two on one input: neither client coupling, said)
        let (nodes, channels) = (nodes.unwrap_or_default(), channels.unwrap_or_default());
        let (by_client, fed, clash) = match crate::coupling::feeds(&st.signals, &channels, &nodes, profinet.is_some(), client.is_some()) {
            Ok((c, f)) => (c, f, None),
            Err(e) => (vec![], vec![false; st.signals.len()], Some(e)),
        };
        let mut client_said: Vec<Result<String, String>> = vec![];
        let (mut pn_ok, mut client_ok, clashed) = (false, false, clash.is_some());
        match clash {
            Some(e) => client_said.push(Err(format!("coupling: {e}"))),
            None => {
                if let Some(url) = &profinet {
                    client_said.push(crate::profinet::connect(url, &channels, &st.signals, run, 50, set, say.clone()).map(|()| format!("PROFINET: coupled to the stations at {url} every 50 ms")));
                    pn_ok = client_said.last().is_some_and(|r| r.is_ok());
                }
                // (every signal on a PROFINET channel: nothing for the client, said, no error)
                if client.is_some() && profinet.is_some() && !st.signals.is_empty() && !by_client.contains(&true) {
                    client_said.push(Ok("OPC UA client: not coupled, every signal on a PROFINET channel".into()));
                } else if let Some((url, template)) = &client {
                    client_said.push(crate::opcua::connect(url, template, &nodes, &by_client, login.clone().filter(|l| !l.0.is_empty()), secure.unwrap_or(false), &st.signals, run, 100, set, say).map(|()| format!("OPC UA client: coupled to {url} every 100 ms")));
                    client_ok = client_said.last().is_some_and(|r| r.is_ok());
                }
            }
        }
        // (a client coupling that did not connect feeds nothing: the server's own clients write those inputs;
        // the client's signals as it was connected with, not worked out anew without PROFINET)
        let channel = |n: &str| channels.get(n).is_some_and(|v| !v.trim().is_empty());
        let fed: Vec<bool> = if clashed { fed } else { st.signals.iter().enumerate().map(|(k, s)| s.input && (client_ok && by_client.get(k).copied().unwrap_or(false) || pn_ok && channel(&s.name))).collect() };
        let client = client_said;
        // (served once the model runs: a client's write finds it)
        let served = match opcua {
            _ if !coupled && coupling.0 != 0 => None, // (another run's: not stopped)
            Some(port) => {
                Some(crate::opcua::serve(port, host.as_deref(), server_login.clone().filter(|l| !l.0.is_empty()), server_secure.unwrap_or(false), &st.signals, &fed, &texts, set))
            }
            None => {
                crate::opcua::stop();
                None
            }
        };
        // (a run over already: its coupling ends now; one ending meanwhile ends it in its last report)
        if coupling.1 == st.id && coupling.0 == st.id {
            crate::opcua::stop();
            crate::coupling::end();
            coupling.0 = 0;
        }
        drop(coupling);
        let mut owners = MO_OWNER.lock().unwrap_or_else(|e| e.into_inner());
        match owners.iter_mut().find(|(l, r, _)| *l == label && *r == 0) {
            Some(o) => *o = (label.clone(), st.id, 0),
            None => {
                drop(owners);
                modelica::stop_run(st.id);
                return Err("the run stopped: its window was closed".into());
            }
        }
        Ok::<_, String>((st, served, client, notice))
    }).await??;
    let (st, served, client, notice) = st;
    let login_set = login_given;
    let mut log = st.log;
    for c in client {
        match c {
            Ok(text) => log.push(text),
            Err(e) => log.push(format!("error: {e}")),
        }
    }
    let server_secure = server_secure.unwrap_or(false);
    match served {
        Some(Ok(url)) => log.push(format!("OPC UA server: {url} ({}, {}); signals at ns=2;s=<name>", if login_set && !server_secure { "with a login, unencrypted: its password readable on the network" } else if login_set { "with a login" } else { "anonymous" }, if server_secure { "signed and encrypted only" } else { "no security" })),
        Some(Err(e)) => log.push(format!("error: {e}")),
        None => {}
    }
    let run = ngspice::Run { id: st.id, plot: "tran1".into(), scale: "time".into(), vectors: st.names, ..Default::default() };
    if let Some(n) = &notice {
        log.push(format!("note: {n}"));
    }
    Ok(Sim { netlist: Netlist::default(), simulated: String::new(), run: Some(run), log, sweepable: vec![], symbols: false, signals: st.signals, units: st.units, forces: st.forces, shapes: st.shapes, msl: st.msl, notice, up: st.up })
}

/// A Modelica diagram's source text as its items are now, and a text's items (the Text view).
#[tauri::command]
async fn mo_text(items: Vec<Item>) -> Result<String, String> {
    blocking(move || modelica::write(&items)).await?
}
/// A project's library folders as the frontend names them.
/// (Its entries: folders, libraries of GitHub's where they are installed; then the user's for
/// every project and the user's own library folder: see modelica/libs.rs.)
fn lib_dirs(libraries: Option<Vec<String>>) -> Vec<std::path::PathBuf> {
    modelica::library_folders(&libraries.unwrap_or_default())
}

/// The libraries of a project as the Modelica Libraries dialog lists them, in lookup order:
/// each with its packages and their versions; `text`: a diagram's, whose `uses` annotation is
/// held against them. `user`: the list for every project as it is kept (`libraries` shows an
/// entry the project lists too once, as the project's). `store`: where installed libraries are kept.
#[derive(serde::Serialize)]
struct MoLibraries {
    libraries: Vec<modelica::LibraryInfo>,
    uses: Vec<modelica::Use>,
    user: Vec<String>,
    store: std::path::PathBuf,
}
#[tauri::command]
async fn mo_libraries(libraries: Option<Vec<String>>, text: Option<String>, dir: Option<String>) -> Result<MoLibraries, String> {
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
async fn mo_library_versions(source: String) -> Result<(String, Option<String>, Vec<String>, String), String> {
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
async fn mo_library_install(app: tauri::AppHandle, entry: String) -> Result<Vec<String>, String> {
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
async fn mo_library_uninstall(app: tauri::AppHandle, entry: String) -> Result<(), String> {
    use tauri::Emitter;
    let g = modelica::github_entry(&entry).ok_or_else(|| format!("{entry}: not a library of GitHub's"))?;
    blocking(move || modelica::uninstall(&modelica::library_store(), &g)).await??;
    let _ = app.emit("libraries-changed", ());
    Ok(())
}

/// The libraries listed for every project, changed (an entry added, taken out or put in
/// another's place, in the list as it is kept then); the list now. Every window's libraries anew.
#[tauri::command]
async fn mo_user_libraries(app: tauri::AppHandle, change: modelica::ListChange) -> Result<Vec<String>, String> {
    use tauri::Emitter;
    let list = blocking(move || modelica::change_user_entries_in(&modelica::library_store(), &change)).await??;
    let _ = app.emit("libraries-changed", ());
    Ok(list)
}

/// A project's libraries changed likewise, in its fabelica.json as it is then (read, changed and
/// written under the project's lock: another window's change of the list meanwhile stays); the
/// list now. Every window's libraries anew.
#[tauri::command]
async fn mo_project_libraries(app: tauri::AppHandle, dir: String, change: modelica::ListChange) -> Result<Vec<String>, String> {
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
async fn mo_set_uses(items: Vec<Item>, libraries: Option<Vec<String>>, record: bool) -> Result<Vec<Item>, String> {
    blocking(move || {
        let libs = lib_dirs(libraries);
        let text = modelica::write(&items)?;
        let uses = if record { modelica::uses_for(&text, &libs) } else { vec![] };
        Ok(modelica::load(&modelica::set_uses(&text, &uses)?))
    })
    .await?
}
/// Work of rumoca's parser and the diagram writer off the async workers (the OPC UA coupling's
/// tasks run there).
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}
#[tauri::command]
async fn mo_parse(text: String) -> Result<Vec<Item>, String> {
    blocking(move || modelica::load(&text)).await
}
/// A Modelica model's icon to edit (the Icon view), and the text with an edited icon: the
/// graphics as written (kept ones) or as drawn (new and changed ones).
#[tauri::command]
async fn mo_icon(text: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<modelica::IconDoc, String> {
    blocking(move || modelica::icon(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?
}
#[tauri::command]
/// (each: as written, or as drawn and what it was written as before it moved)
/// `ports`: its connectors where the Icon view has them now (none: none moved)
async fn mo_set_icon(text: String, graphics: Vec<(Option<String>, Option<Item>, Option<String>)>, ports: Option<Vec<Item>>) -> Result<String, String> {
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
async fn mo_subsystem(text: String, insts: Vec<String>, name: String, dir: Option<String>, libraries: Option<Vec<String>>, superstate: Option<bool>) -> Result<(String, String), String> {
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
/// A diagram's controllers and logic exported as code into the folder `out` (see
/// modelica::export_code): C ("c"), Structured Text ("st"), PLCopen XML ("plcopen") or a native MicroPython module ("mpy"), a cycle of `cycle` seconds; the files.
/// A MicroPython module is built too where there is an Arm compiler (`compiler`, else one found:
/// modelica::build_mpy); else the note says why not.
#[tauri::command]
async fn mo_export_code(text: String, dir: Option<String>, libraries: Option<Vec<String>>, target: modelica::CodeTarget, cycle: f64, out: String, compiler: Option<String>) -> Result<(Vec<String>, Option<String>), String> {
    blocking(move || {
        let (d, libs) = (dir.as_deref().map(std::path::Path::new), lib_dirs(libraries));
        // (a compiler named relative to a folder: the diagram's, as the command line's to where it started)
        // (`bin` too, where the diagram's folder has one; else a bare name is a program's on the PATH)
        let compiler = compiler.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).map(|c| match d {
            Some(d) if !c.starts_with('~') && std::path::Path::new(&c).is_relative() && (c.contains(['/', '\\']) || d.join(&c).exists()) => Ok(d.join(&c)),
            // (a diagram not saved yet has no folder to be relative to)
            None if !c.starts_with('~') && c.contains(['/', '\\']) && std::path::Path::new(&c).is_relative() => Err(format!("{c}: relative to what? The diagram has no folder yet: name the compiler's whole path")),
            _ => Ok(std::path::PathBuf::from(c)),
        }).transpose()?;
        let (files, built) = export_and_build(&text, d, &libs, target, cycle, std::path::Path::new(&out), compiler.as_deref())?;
        let note = [built, modelica::recipe_note(&text, d, &libs)].into_iter().flatten().collect::<Vec<_>>().join("\n\n");
        Ok((files.into_iter().map(|f| f.to_string_lossy().into_owned()).collect(), Some(note).filter(|n| !n.is_empty())))
    }).await?
}
/// A diagram's code exported (modelica::export_code) and, as a MicroPython module, built where an Arm
/// compiler is (`compiler`, else one found): the files, and for a module not built why not.
fn export_and_build(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], target: modelica::CodeTarget, cycle: f64, out: &std::path::Path, compiler: Option<&std::path::Path>) -> Result<(Vec<std::path::PathBuf>, Option<String>), String> {
    let mut files = modelica::export_code(text, dir, libs, target, cycle, out)?;
    if target != modelica::CodeTarget::Mpy {
        return Ok((files, None));
    }
    // (its name: the one whose `<name>_mpy.c` has a `<name>.h` beside it, a model `X_mpy` too)
    let has = |n: &str| files.iter().any(|f| f.file_name().is_some_and(|f| f.to_string_lossy() == n));
    let name = files.iter().find_map(|f| f.file_name()?.to_str()?.strip_suffix("_mpy.c").filter(|n| has(&format!("{n}.h"))).map(str::to_string)).ok_or("no module written")?;
    match modelica::build_mpy(out, &name, compiler, &|| {}) {
        Ok(mpy) => {
            files.push(mpy);
            Ok((files, None))
        }
        // (a compiler named that is not there: an error, as asked; what else the build lacks, a note)
        Err(e) if compiler.is_some() && modelica::arm_compiler(compiler).is_err() => Err(format!("{name}.mpy is not built: {e} (its sources are written, an earlier {name}.mpy there removed)")),
        Err(e) => Ok((files, Some(format!("{name}.mpy is not built (an earlier one there removed): {e}. {name}.mk beside it builds it elsewhere (make -f {name}.mk MPY_DIR=<MicroPython's source at v1.29.0>).")))),
    }
}
/// A diagram as an FMU (FMI `fmi`, 2 or 3) into the folder `out` (see modelica::export_fmu): the
/// file and a note (the binary built for this computer, or why not).
#[tauri::command]
async fn mo_export_fmu(text: String, dir: Option<String>, libraries: Option<Vec<String>>, fmi: String, out: String) -> Result<(Vec<String>, Option<String>), String> {
    blocking(move || {
        let (file, note) = modelica::export_fmu(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), fmi.parse()?, std::path::Path::new(&out), None)?;
        Ok((vec![file.to_string_lossy().into_owned()], note))
    }).await?
}
/// A diagram's recipe (its sequence of ServiceSteps) as BatchML into the folder `out` (see
/// modelica::export_batchml); the files.
#[tauri::command]
async fn mo_export_batchml(text: String, dir: Option<String>, libraries: Option<Vec<String>>, out: String) -> Result<Vec<String>, String> {
    blocking(move || {
        let files = modelica::export_batchml(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), std::path::Path::new(&out))?;
        Ok(files.into_iter().map(|f| f.to_string_lossy().into_owned()).collect())
    }).await?
}
/// A diagram's MTP (VDI/VDE/NAMUR 2658, see modelica::mtp) written into `out`: `<Model>.mtp` and `<Model>.aml`,
/// the type plate's NodeSets beside them (modelica::nodeset),
/// the POL pointed at `endpoint`'s server, `namespace`, each attribute's node by `ids`; the files.
#[tauri::command]
async fn mo_export_mtp(text: String, dir: Option<String>, libraries: Option<Vec<String>>, endpoint: String, namespace: String, ids: String, out: String) -> Result<(Vec<String>, Option<String>), String> {
    blocking(move || {
        let to = modelica::mtp::MtpTarget { endpoint, namespace, ids };
        let (d, libs) = (dir.as_deref().map(std::path::Path::new), lib_dirs(libraries));
        let files = modelica::mtp::export_mtp(&text, d, &libs, &to, &modelica::mtp::utc(std::time::SystemTime::now()), std::path::Path::new(&out))?;
        Ok((files.into_iter().map(|f| f.to_string_lossy().into_owned()).collect(), modelica::recipe_note(&text, d, &libs)))
    }).await?
}
/// An icon graphic with an attribute set or removed (the icon editor's properties; no key: as it
/// is): its text and how it is drawn.
#[tauri::command]
async fn mo_graphic(src: String, key: Option<String>, value: Option<String>) -> Option<(String, modelica::MoShape)> {
    blocking(move || modelica::graphic_set(&src, key.as_deref(), value.as_deref())).await.ok().flatten()
}
/// A Modelica diagram's items with its model named `name` (saved as `name`.mo); None: so named.
#[tauri::command]
async fn mo_rename(items: Vec<Item>, name: String) -> Result<Option<Vec<Item>>, String> {
    blocking(move || {
        let src = modelica::write(&items)?;
        let out = modelica::rename_model(&src, &name);
        Ok((out != src).then(|| modelica::load(&out)))
    }).await?
}
/// A Modelica diagram's items as a copy in the folder `dir` (its blocks copied along): without a
/// `within` of a package `dir` is no folder of; None: as they are.
#[tauri::command]
async fn mo_unwithin(items: Vec<Item>, dir: String) -> Result<Option<Vec<Item>>, String> {
    blocking(move || {
        let src = modelica::write(&items)?;
        let out = modelica::without_foreign_within(&src, std::path::Path::new(&dir));
        Ok((out != src).then(|| modelica::load(&out)))
    }).await?
}
/// A Modelica diagram's experiment (StopTime, Interval), and its items with another one.
#[tauri::command]
async fn mo_experiment(items: Vec<Item>) -> Result<(f64, f64, String), String> {
    blocking(move || {
        let text = modelica::write(&items)?;
        let (stop, dt) = modelica::experiment(&text);
        Ok((stop, dt, modelica::solver_of(&text)))
    })
    .await?
}
/// The model's solver set ("rk", "bdf", "auto").
#[tauri::command]
async fn mo_set_solver(items: Vec<Item>, solver: String) -> Result<Vec<Item>, String> {
    blocking(move || Ok(modelica::load(&modelica::set_solver(&modelica::write(&items)?, &solver)?))).await?
}
#[tauri::command]
/// `interval`: None, the model's own stays (no Interval: 500 steps of the new StopTime).
async fn mo_set_experiment(items: Vec<Item>, stop: f64, interval: Option<f64>) -> Result<Vec<Item>, String> {
    if !(stop > 0.0 && interval.is_none_or(|i| i > 0.0 && i <= stop)) {
        return Err("a stop time and an interval above 0, the interval at most the stop time".into());
    }
    blocking(move || Ok(modelica::load(&modelica::set_experiment(&modelica::write(&items)?, stop, interval)?))).await?
}
/// A Modelica text's syntax errors, where they are (as it is typed).
#[tauri::command]
async fn mo_check(text: String) -> Vec<modelica::Problem> {
    blocking(move || modelica::syntax(&text)).await.unwrap_or_default()
}

/// A diagram's text checked as a run compiles it (the Text view's Check): Ok, what it is; Err,
/// what is wrong where.
#[tauri::command]
async fn mo_check_model(text: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<modelica::Checked, Vec<modelica::Problem>> {
    blocking(move || modelica::check_model(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await.map_err(|e| vec![modelica::Problem::of(e)])?
}

/// The quick check of a diagram's text (after each edit): rumoca's editor diagnostics at their
/// places, about half a second; mo_check_model follows with the full one.
#[tauri::command]
async fn mo_quick_check(text: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<modelica::Problem> {
    blocking(move || modelica::quick_check(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await.unwrap_or_default()
}

/// What fabelica finds wrong in a Modelica diagram before rumoca compiles it, by part (the parts it
/// marks: media of a net, a mixture needed, open fluid ports).
#[tauri::command]
async fn mo_lint(items: Vec<schematic::Item>, dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<modelica::Finding> {
    // (the lists read and their folders looked for off the async workers too: a listed folder on a
    // drive that is away answers late)
    blocking(move || {
        // (a listed library that is not installed is none of the folders: said, its classes are missing)
        let missing = modelica::not_installed(libraries.as_deref().unwrap_or_default());
        let libs = lib_dirs(libraries);
        let mut found = modelica::lint_items(&items, dir.as_deref().map(std::path::Path::new), &libs);
        found.extend(missing);
        found
    })
    .await
    .unwrap_or_default()
}

/// The diagram's operator picture (VDI/VDE/NAMUR 2658-2), what its MTP would carry: its objects and lines,
/// for the editor to show the diagram as it; none: no process part in it. Err: a part's data unclear.
#[tauri::command]
async fn mo_picture(items: Vec<schematic::Item>, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<Option<modelica::hmi::Picture>, String> {
    blocking(move || modelica::hmi::of_items(&items, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?
}

/// Every class a Modelica text of `dir` can name (for completing names as they are typed).
#[tauri::command]
async fn mo_names(dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<(String, String, String)> {
    blocking(move || modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries)).names()).await.unwrap_or_default()
}

/// A class's components, its bases' too (for completing `tank.` as it is typed).
#[tauri::command]
async fn mo_members(name: String, dir: Option<String>, libraries: Option<Vec<String>>, scope: Option<String>) -> Vec<(String, String, String, String)> {
    blocking(move || modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries)).members(scope.as_deref().unwrap_or(""), &name)).await.unwrap_or_default()
}

/// A Modelica text laid out by rumoca's formatter.
#[tauri::command]
async fn mo_format(text: String) -> Result<String, String> {
    blocking(move || modelica::format(&text)).await?
}

/// The examples of the libraries a diagram in `dir` loads (the MSL's, a library's), for the start
/// page: full name, description, and for a library's circuit its file (a model's: none, Open class finds it).
#[tauri::command]
async fn mo_examples(dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<(String, String, Option<String>)> {
    blocking(move || {
        let folders = lib_dirs(libraries);
        let models = modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &folders).examples().into_iter().map(|(n, d)| (n, d, None));
        let circuits = modelica::asc_examples(&folders).into_iter().map(|(n, f)| (n, String::new(), Some(f.to_string_lossy().into_owned())));
        models.chain(circuits).collect()
    })
    .await
    .unwrap_or_default()
}

/// The C Compiler dialog's state: the compiler set (none: the first found), the one a build takes
/// now (or why there is none), the compilers found, the Zig its download offers this computer.
#[tauri::command]
async fn cc_state() -> Result<serde_json::Value, String> {
    blocking(|| {
        let using = match modelica::compiler_in_use() {
            Ok(c) => serde_json::json!({ "ok": c }),
            Err(e) => serde_json::json!({ "error": e }),
        };
        let offer = modelica::zig_offer().map(|(file, mb)| serde_json::json!({ "file": file, "mb": mb, "version": modelica::ZIG_VERSION }));
        serde_json::json!({ "setting": modelica::compiler_setting(), "using": using, "found": modelica::compilers_found(), "offer": offer })
    })
    .await
}

/// The compiler builds take from now on: a program's path, none: the first found.
#[tauri::command]
async fn cc_set(path: Option<String>) -> Result<(), String> {
    blocking(move || modelica::set_compiler(path.as_deref())).await?
}

/// Whether the compiler builds take builds an FMU's library: what it built, or why not.
#[tauri::command]
async fn cc_check() -> Result<String, String> {
    blocking(|| modelica::compiler_check(None)).await?
}

/// Zig downloaded into fabelica's data folder: its path.
#[tauri::command]
async fn cc_download() -> Result<String, String> {
    blocking(|| modelica::download_zig().map(|p| p.to_string_lossy().into_owned())).await?
}

/// The Modelica classes a diagram in `dir` can place (the bundled library's, the folder's).
#[tauri::command]
async fn mo_classes(dir: Option<String>, libraries: Option<Vec<String>>) -> Vec<(String, String, &'static str)> {
    blocking(move || modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries)).classes()).await.unwrap_or_default()
}

/// The run under way, if it is `run` (a window steers its own): an input's value, its pace,
/// paused or not, stopped.
#[tauri::command]
fn mo_set(name: String, value: f64, run: u64) {
    modelica::set_input(run, &name, value);
}
/// Signals of the run under way, if it is `run`, forced by hand (manual mode) or released:
/// each where it goes to (a connector, the diagram's output), its value; none: released.
#[tauri::command]
fn mo_force(to: Vec<String>, value: Option<f64>, run: u64) {
    let set: Vec<(String, f64)> = to.iter().flat_map(|t| {
        let (f, v) = modelica::force_inputs(t);
        // (the value first: no step with the switch on and the value before)
        [(v, value.unwrap_or(0.0)), (f, if value.is_some() { 1.0 } else { 0.0 })]
    }).filter(|(n, _)| value.is_some() || n.starts_with("force__")).collect();
    modelica::set_inputs(run, &set);
}
/// Each window's run (closed: its run stops; a run id of 0: being started, beside the run before it).
static MO_OWNER: Mutex<Vec<(String, u64, u64)>> = Mutex::new(Vec::new());
/// The run whose OPC UA coupling is up (0: none), and the run that ended last; held while a
/// coupling is made.
static COUPLED: Mutex<(u64, u64)> = Mutex::new((0, 0));
/// A server's address space below `node` (None: Objects), `depth` levels: to couple signals with
/// its variables. The browsing's session stays until `opcua_browse_end`.
#[tauri::command]
async fn opcua_browse(url: String, login: Option<(String, String)>, secure: bool, node: Option<String>, depth: u32) -> Result<Vec<coupling::Node>, String> {
    blocking(move || opcua::browse(&url, login.filter(|l| !l.0.is_empty()), secure, node.as_deref(), depth)).await?
}
/// A pn-device-sim's stations, or the channels of one (`node`): to couple signals with them.
#[tauri::command]
async fn profinet_browse(url: String, node: Option<String>) -> Result<Vec<coupling::Node>, String> {
    profinet::browse(&url, node.as_deref()).await
}
#[tauri::command]
async fn opcua_browse_end() {
    _ = blocking(opcua::browse_end).await;
}

/// Overlap-free places for boxes over the diagram (faceplates), worked out by z3 (None: no room).
#[tauri::command]
async fn layout_boxes(layout: layout::Layout) -> Option<Vec<[i64; 2]>> {
    blocking(move || layout::place(&layout)).await.ok().flatten()
}

/// Run `run`'s values of component `inst`'s variables at time `at` (none: its latest; a faceplate's,
/// the inspector's).
#[tauri::command]
async fn mo_values(run: u64, inst: String, at: Option<f64>) -> Vec<(String, f64)> {
    blocking(move || modelica::values(run, &inst, at)).await.unwrap_or_default()
}
/// A run's values of `names` at time `at` (none: its last; a running diagram's dynamic graphics, the
/// 3D view's poses once a frame): off the main thread, which would wait for the run's records while
/// it samples.
#[tauri::command]
async fn mo_pick(run: u64, names: Vec<String>, at: Option<f64>) -> Vec<Option<f64>> {
    blocking(move || modelica::pick(run, &names, at)).await.unwrap_or_default()
}
/// What the MCU blocks' displays `insts` showed in run `run` at time `at` (none: last): their pictures'
/// bytes (fabelica#16), as the diagram's icons draw them.
#[tauri::command]
async fn mo_displays(run: u64, names: Vec<String>, at: Option<f64>) -> Vec<Option<Vec<u8>>> {
    blocking(move || modelica::shown(run, &names, at)).await.unwrap_or_default()
}
/// The least and greatest values of `names` over run `run`'s samples after time `after`, and its last
/// time now (a heat line's color scale, gathered as the run goes).
#[tauri::command]
async fn mo_range(run: u64, names: Vec<String>, after: Option<f64>) -> (Vec<Option<(f64, f64)>>, Option<f64>) {
    blocking(move || modelica::range(run, &names, after)).await.unwrap_or_default()
}
/// A playback's single step from run `run`'s time `at` (none: its end), after it (`dir` 1) or before
/// (-1), and the run's first and last time.
#[tauri::command]
async fn mo_step(run: u64, at: Option<f64>, dir: i32) -> Option<(f64, f64, f64)> {
    blocking(move || modelica::step_time(run, at, dir)).await.ok().flatten()
}
/// An external shape's file (`modelica://…`, `file:///…`), its bytes as they are (the 3D view's STL, OBJ, DXF).
#[tauri::command]
async fn mo_shape_file(uri: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<tauri::ipc::Response, String> {
    blocking(move || modelica::shape_file(&uri, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?.map(tauri::ipc::Response::new)
}
/// A look's OpenSCAD text made by fabelica itself (fabelica#35): its triangles, colours, mass
/// properties where asked (`modelica::scad_look`'s bytes); `path`, its file's, where what it
/// includes is.
#[tauri::command]
async fn mo_scad_look(scad: String, path: Option<String>, defines: Vec<String>, mass: Option<bool>) -> Result<tauri::ipc::Response, String> {
    blocking(move || modelica::scad_look(&scad, path.as_deref().filter(|p| !p.is_empty()).map(std::path::Path::new), &defines, mass.unwrap_or(false))).await?.map(tauri::ipc::Response::new)
}
/// An OpenSCAD file of a part in the 3D view (`file`: a look's path, or a Fixture's `modelica://…`)
/// written as STEP or STL into `out`, made with the values it is drawn with (fabelica#35); what its
/// evaluation said. `scad`, no `file`: a library part's look by its text (its file the app's copy,
/// named to none).
#[tauri::command]
async fn mo_shape_export(file: String, defines: Vec<String>, out: String, dir: Option<String>, libraries: Option<Vec<String>>, scad: Option<String>) -> Result<String, String> {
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
                (false, true) => Err(format!("{}: its export ended without an error message ({status}): a shape OpenCascade could not make", path.display())),
                (false, false) => Err(said),
            }
        })();
        let _ = std::fs::remove_dir_all(&tmp);
        done
    }).await?
}
/// What a diagram's model inherits to draw: its bases' parts and connections, each base by its full
/// name ([`modelica::MoLib::inherited_items`]); none for a model that extends nothing.
#[tauri::command]
async fn mo_inherited(items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<Vec<(String, Vec<Item>)>, String> {
    blocking(move || {
        let text = modelica::write(&items)?;
        let q = modelica::scope_of(&text);
        Ok(modelica::MoLib::for_dir(dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries)).with_text(&text).inherited_items(&q))
    }).await?
}

/// The file class `name` is written in (a diagram of the folder, a library's file), to open it.
#[tauri::command]
async fn mo_class_file(name: String, dir: Option<String>, libraries: Option<Vec<String>>, scope: Option<String>) -> Option<String> {
    blocking(move || modelica::class_file(&name, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), scope.as_deref().unwrap_or("")).map(|p| p.to_string_lossy().into_owned())).await.ok().flatten()
}

/// A project's settings: `fabelica.json` in its folder (None: none there, or unreadable).
#[tauri::command]
async fn project_read(dir: String) -> Option<String> {
    blocking(move || std::fs::read_to_string(modelica::project_file(std::path::Path::new(&dir))).ok()).await.ok().flatten()
}
/// A project's settings with one part changed (see `project_update`).
fn project_merge(mut p: serde_json::Map<String, serde_json::Value>, key: String, value: serde_json::Value, file: Option<String>) -> serde_json::Map<String, serde_json::Value> {
    match file {
        Some(f) => {
            let mut all = p.get(&key).and_then(|v| v.as_object().cloned()).unwrap_or_default();
            if value.as_array().is_some_and(|a| a.is_empty()) || value.is_null() {
                all.remove(&f);
            } else {
                all.insert(f, value);
            }
            p.insert(key, serde_json::Value::Object(all));
        }
        None => _ = p.insert(key, value),
    }
    if let Some(c) = p.get_mut("coupling").and_then(|c| c.as_object_mut()) {
        // (one from before goes too; the server's and the MQTT broker's as the client's)
        for k in ["password", "serverPassword", "mqttPassword"] {
            c.remove(k);
        }
    }
    p
}

/// One part of a project's settings written: `key` set to `value` (`file`: a diagram's own entry
/// under `key`, its snapshots; an empty one goes). Read, changed and written under one lock: two
/// windows of a folder saving at once lose neither's change. A coupling's password never goes in.
#[tauri::command]
async fn project_update(app: tauri::AppHandle, dir: String, key: String, value: serde_json::Value, file: Option<String>) -> Result<(), String> {
    use tauri::Emitter;
    // (a window on an installed library's or the MSL's own file, a class of it opened: that folder
    // is no project to write settings into; the library stays as it came)
    if library_own(std::path::Path::new(&dir)) {
        return Ok(());
    }
    let (libraries, snapshots) = (key == "libraries", key == "snapshots");
    let folder = dir.clone();
    blocking(move || project_change(std::path::Path::new(&dir), |p| project_merge(p, key, value, file))).await??;
    // (the chips' states no snapshot of the folder's diagrams names any more: gone, fabelica#18)
    if snapshots {
        blocking(move || prune_chips(std::path::Path::new(&folder))).await?;
    }
    // (the project's libraries: another window of the folder reads them anew, once they are written)
    if libraries {
        let _ = app.emit("libraries-changed", ());
    }
    Ok(())
}

/// A diagram saved into another folder (`to`) for the first time or anew: its snapshots' chips' states
/// (fabelica#18) copied into its `.fabelica/chips`, those `from` has there (`.fabelica/chips/<name>`) and
/// those kept in the app's folder (an unsaved diagram's, by their full paths); one there already kept.
/// Each copied chip's name in the snapshots now, (as it was, as it is), its place in `to`.
#[tauri::command]
fn mo_adopt_chips(from: String, to: String, chips: Vec<String>) -> Vec<(String, String)> {
    let (from, to, own) = (std::path::Path::new(&from), std::path::Path::new(&to), modelica::app_data().join("chip-snapshots"));
    chips.iter().filter_map(|c| {
        let p = std::path::Path::new(c);
        let (src, rel) = if c.starts_with(".fabelica/chips/") && !c.contains("..") {
            (from.join(c), c.clone())
        } else if p.parent() == Some(own.as_path()) {
            (p.to_path_buf(), format!(".fabelica/chips/{}", p.file_name()?.to_string_lossy()))
        } else {
            return None;
        };
        let dst = to.join(&rel);
        if !dst.exists() {
            std::fs::create_dir_all(dst.parent()?).ok()?;
            modelica::copy_fresh(&src, &dst).ok()?;
        }
        Some((c.clone(), rel))
    }).collect()
}

/// The MCU blocks' chips' states in `dir`'s `.fabelica/chips` that none of the folder's diagrams'
/// snapshots in its fabelica.json names (one deleted, fabelica#18), an hour old: removed. None read:
/// none removed.
fn prune_chips(dir: &std::path::Path) {
    let chips = dir.join(".fabelica").join("chips");
    let Ok(listed) = std::fs::read_dir(&chips) else { return };
    let Some(p) = std::fs::read(modelica::project_file(dir)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return };
    let named: std::collections::HashSet<String> = p["snapshots"].as_object().into_iter().flat_map(|o| o.values()).filter_map(|v| v.as_array()).flatten()
        .filter_map(|s| s["snap"]["chips"].as_array()).flatten().filter_map(|c| c.get(1)?.as_str().map(str::to_string)).collect();
    // (an hour old at least: one just kept, its snapshot not written yet (another window's of the folder
    // writing its own meanwhile), stays; so does an unsaved diagram's a while)
    let old = |f: &std::path::Path| std::fs::metadata(f).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() > 3600));
    for f in listed.flatten().map(|e| e.path()) {
        let name = f.file_name().map(|n| format!(".fabelica/chips/{}", n.to_string_lossy())).unwrap_or_default();
        if name.ends_with(".chip") && !named.contains(&name) && old(&f) {
            _ = std::fs::remove_file(&f);
        }
    }
}

/// A folder of a library that is kept as it came (the MSL, a library installed from GitHub): no
/// project's, nothing of fabelica's is written there.
fn library_own(dir: &std::path::Path) -> bool {
    modelica::installed_file(dir) || modelica::within(dir, modelica::msl_dir())
}

/// A project's settings changed by `f`, read and written under one lock.
fn project_change(dir: &std::path::Path, f: impl FnOnce(serde_json::Map<String, serde_json::Value>) -> serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    project_change_if(dir, |p| Ok(f(p)))
}

/// [project_change] by a change that may be refused: then nothing is written, the file stays as
/// it is, and why is said.
fn project_change_if(dir: &std::path::Path, f: impl FnOnce(serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Map<String, serde_json::Value>, String>) -> Result<(), String> {
    static PROJECT: Mutex<()> = Mutex::new(());
    let _one = PROJECT.lock().unwrap_or_else(|e| e.into_inner());
    let path = dir.join("fabelica.json");
    // (none, damaged or not ours: written anew; a nomosim.json of before read, fabelica.json written)
    let p = std::fs::read(modelica::project_file(dir)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(f(p)?)).map_err(|e| e.to_string())? + "\n";
    write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string())
}

/// Where the class a window has open comes from, if it is a class's copy (Open class).
#[tauri::command]
async fn mo_origin(path: String) -> Option<modelica::Origin> {
    // (`installed`: of a library installed from GitHub, read only, wherever its store is)
    blocking(move || modelica::origin_of(std::path::Path::new(&path)).map(|o| modelica::Origin { installed: o.file.as_deref().is_some_and(modelica::installed_file), ..o })).await.ok().flatten()
}

/// The bundled Fabelica library copied to be edited, for the class's copy at `path`: into its project's
/// Libraries folder (`to` "project", a library folder of that project from then on) or into the
/// user's own library folder; the copy is saved there from then on. Every window's library anew.
#[tauri::command]
async fn mo_copy_fabelica_lib(app: tauri::AppHandle, path: String, to: String) -> Result<(), String> {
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
            let lib = serde_json::Value::String(root.to_string_lossy().into_owned());
            project_change(o.project.as_deref().unwrap(), |mut p| {
                let mut all = p.get("libraries").and_then(|v| v.as_array().cloned()).unwrap_or_default();
                if !all.contains(&lib) {
                    all.insert(0, lib); // (first: before other library folders' copies of the Fabelica library)
                }
                p.insert("libraries".into(), serde_json::Value::Array(all));
                p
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

/// Run `run`'s state now (if it is the latest): what a later run can start from. `chips`: its MCU
/// blocks' chips too (fabelica#18), kept in `dir`'s `.fabelica/chips` (the diagram's folder; none:
/// fabelica's data folder); not for a linearization's operating point.
#[tauri::command]
async fn mo_snapshot(run: u64, dir: Option<String>, chips: Option<bool>) -> Option<modelica::Snapshot> {
    // (not on the main thread: a trace may hold the run's record, a run under way is waited for)
    // (its chips' states in the diagram's folder, not in a library's kept as it came: there the app's own)
    let dir = dir.filter(|d| !library_own(std::path::Path::new(d)));
    blocking(move || if chips.unwrap_or(true) { modelica::snapshot_with_chips(run, dir.as_deref().map(std::path::Path::new)) } else { modelica::snapshot(run) }).await.ok().flatten()
}
#[tauri::command]
fn mo_pace(pace: f64, run: u64) {
    modelica::set_pace(run, pace);
}
#[tauri::command]
fn mo_pause(paused: bool, run: u64) {
    modelica::set_paused(run, paused);
}
#[tauri::command]
async fn mo_stop(run: u64) {
    _ = blocking(move || modelica::stop_run(run)).await;
}

/// Root locus: the schematic's `.pz` analysis once per value of `target` (a `.param` name or an
/// R/C/L instance). Per step: the (re, im) of every pole, or None where `.pz` failed
/// (it often does near a pole crossing; the view leaves a gap). Halt stops after the current step.
#[tauri::command]
async fn root_locus(window: tauri::Window, items: Vec<Item>, dir: Option<String>, target: String, values: Vec<f64>, lib: tauri::State<'_, Lib>) -> Result<Vec<Option<Vec<(f64, f64)>>>, String> {
    let who = window.label().to_string();
    let op = ngspice::begin(&who);
    let gen = sweep_gen(&who, false); // at once: a cancel while netlisting counts
    let sim = {
        let mut lib = lib_at(&lib, dir.as_deref());
        lib.reread_sheets(); // (a run reads the blocks' schematics again)
        schematic::netlist_for_sim(&items, &mut lib)
    };
    // Halt, a new simulation or the panel's Halt: also mid-step (bg_halt)
    let stop = move || ngspice::halted_since(&who, op) || sweep_gen(&who, false) != gen;
    tauri::async_runtime::spawn_blocking(move || {
        let deck = sim.prepared(dir.as_deref().map(std::path::Path::new), &mut vec![]);
        // (a .step deck: its first step, so a parameter only .step defines is there; one .pz per locus step)
        // (a .step that cannot run: the deck as it is, as a simulation runs it once)
        let deck = match deck.steps().ok().flatten().and_then(|s| s.at(0).ok()) {
            Some((_, first)) => first,
            None => deck,
        };
        match schematic::pz_statement(deck.text()) {
            None => return Err("the schematic has no .pz analysis (Simulation command → Poles/zeros)".into()),
            // the type (pz, pol, zer) is the last token (pz_statement cut inline comments)
            Some(l) if l.split_whitespace().last() == Some("zer") => return Err("the .pz analysis computes zeros only: a root locus needs the poles (Poles/zeros → Compute)".into()),
            _ => {}
        }
        // where the value sits in the deck: found once, then spliced per step
        let deck = deck.only_pz();
        // the user's own .param of that name wins over a part of it; a library's does not
        let own = schematic::sweepable(&sim.text, &[]).iter().any(|n| n.eq_ignore_ascii_case(target.trim()));
        let spans = schematic::vary_spans(deck.text(), &target, own).ok_or_else(|| format!("`{target}` is neither a .param nor an R, C or L with a numeric value in the schematic"))?;
        let Some(_sweep) = sweep_lock(&stop) else { return Ok(vec![]) }; // (stopped while another window ran)
        let (mut steps, mut first_error, mut stopped) = (vec![], None, false);
        for &v in &values {
            if stop() {
                stopped = true;
                break;
            }
            let step = deck.at(&spans, v);
            match ngspice::run_until(&step, &stop) {
                // interrupted by Halt (bg_halt ends the run with partial data) or cancelled: not a step
                _ if stop() => {
                    stopped = true;
                    break;
                }
                // aborted by ngspice itself (no convergence near a crossing): a gap, the sweep goes on
                Ok(run) if run.aborted => steps.push(None),
                Ok(run) => steps.push(Some(run.op.into_iter().filter(|o| o.0.starts_with("pole")).map(|o| (o.1, o.2)).collect())),
                Err(log) => {
                    first_error.get_or_insert(log.join("\n"));
                    steps.push(None);
                }
            }
        }
        match first_error {
            // all failed (and not merely stopped early): the reason, not an empty locus
            Some(e) if !stopped && steps.iter().all(Option::is_none) => Err(e),
            _ => Ok(steps),
        }
    }).await.map_err(|e| e.to_string())?
}

/// Save As into another folder: the schematic's own symbols (`<name>.asy` next to it) that `names`
/// use, as (file, clash): clash when the new folder has a different file of that name (it would be
/// used instead, and is not overwritten). `copy`: copy the others there (else only list them).
#[tauri::command]
async fn folder_symbols(app: tauri::AppHandle, from: String, to: String, names: Vec<String>, copy: bool, doc: Option<String>) -> Result<Vec<(String, bool)>, String> {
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
fn folder_files(from: &str, to: &str, names: Vec<String>, copy: bool, doc: Option<String>) -> (Vec<(String, bool)>, Option<String>, Vec<String>) {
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
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    matches!((std::fs::metadata(a), std::fs::metadata(b)), (Ok(x), Ok(y)) if (x.dev(), x.ino()) == (y.dev(), y.ino()))
}
#[cfg(not(unix))]
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).map(|c| c.to_string_lossy().to_lowercase());
    matches!((canon(a), canon(b)), (Ok(x), Ok(y)) if x == y)
}

/// Stops this window's running root locus at its next step (its panel's Halt; the toolbar Halt
/// stops everything of the window).
#[tauri::command]
fn cancel_locus(window: tauri::Window) {
    sweep_gen(window.label(), true);
}

/// The results of run `run` as a .raw file.
#[tauri::command]
/// Returns the vectors left out (none readable, another length: see ngspice::export_raw).
async fn export_raw(path: String, run: u64) -> Result<Vec<String>, String> {
    if !path.to_lowercase().ends_with(".raw") {
        return Err(format!("{path}: not a .raw file"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (bytes, dropped) = ngspice::export_raw(run)?;
        write_atomic(std::path::Path::new(&path), &bytes).map_err(|e| format!("{path}: {e}"))?; // (a failed write leaves the file as it was)
        Ok(dropped)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `run`: the id of the Run the trace is for (ngspice keeps only the latest run's results).
#[tauri::command]
/// `after`: a Modelica run's samples after this time (a run under way: what is new).
async fn trace(expr: String, scale: String, run: u64, after: Option<f64>) -> Result<ngspice::Trace, String> {
    // (off the async workers: a long run's series are copied, the run's record held meanwhile)
    let e = expr.clone();
    if let Some(r) = blocking(move || modelica::trace(&e, run, after)).await? {
        return r.map(|(x, re)| ngspice::Trace { x, re, im: None, constant: false, typ: 0, steps: None });
    }
    tauri::async_runtime::spawn_blocking(move || ngspice::trace(&expr, &scale, run)).await.map_err(|e| e.to_string())?
}

static ARGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

// ---------------------------------------------------------------- windows: one document each

/// What a new window starts with (its `cli_args`): a file to open, `--restore`, `--new-symbol`.
static PENDING: Mutex<std::collections::BTreeMap<String, Vec<String>>> = Mutex::new(std::collections::BTreeMap::new());
/// The file each window has open (none: untitled), so a file is opened in one window only.
static DOCS: Mutex<std::collections::BTreeMap<String, String>> = Mutex::new(std::collections::BTreeMap::new());
static NEXT_WINDOW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
/// The window focused last (while a sheet or the About panel has the focus, it is still the one).
static LAST_FOCUSED: Mutex<String> = Mutex::new(String::new());

/// The first window: `nomospice file.asc [--run]` (paths made absolute at startup); another: what
/// it was opened for (asked once).
#[tauri::command]
fn cli_args(window: tauri::Window) -> Vec<String> {
    if window.label() == "main" {
        return ARGS.get().cloned().unwrap_or_default();
    }
    PENDING.lock().ok().and_then(|mut p| p.remove(window.label())).unwrap_or_default()
}

/// A new window (cascaded from the focused one), starting with `args`.
fn open_window(app: &tauri::AppHandle, args: Vec<String>) -> Result<(), String> {
    use tauri::Manager;
    let label = format!("doc-{}", NEXT_WINDOW.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
    // (as the first window is configured: size, tabs on macOS (Window → Merge All Windows) …)
    let mut config = app.config().app.windows.first().cloned().unwrap_or_default();
    config.label = label.clone();
    let mut b = tauri::WebviewWindowBuilder::from_config(app, &config).map_err(|e| e.to_string())?;
    PENDING.lock().map_err(|e| e.to_string())?.insert(label.clone(), args);
    // cascaded from the focused window, past the windows already there
    if let Some(w) = focused(app).and_then(|l| app.get_webview_window(&l)) {
        if let (Ok(p), Ok(k)) = (w.outer_position(), w.scale_factor()) {
            let at: Vec<_> = app.webview_windows().values().filter_map(|o| o.outer_position().ok().map(|q| q.to_logical::<f64>(k))).collect();
            let (mut x, mut y) = (p.to_logical::<f64>(k).x + 28.0, p.to_logical::<f64>(k).y + 28.0);
            while at.iter().any(|q| (q.x - x).abs() < 4.0 && (q.y - y).abs() < 4.0) {
                (x, y) = (x + 28.0, y + 28.0);
            }
            b = b.position(x, y);
        }
    }
    b.build().map(drop).map_err(|e| {
        PENDING.lock().map(|mut p| p.remove(&label)).ok();
        e.to_string()
    })
}

/// The plot of window `window` in a window of its own (Real time: the diagram gets the room); open
/// already: brought forward. It shows the document's traces, which the document sends it, and the
/// runs' ticks, which come to it too.
#[tauri::command]
async fn plot_window(app: tauri::AppHandle, window: tauri::WebviewWindow, title: String) -> Result<(), String> {
    use tauri::Manager;
    let label = format!("plot-{}", window.label());
    if let Some(w) = app.get_webview_window(&label) {
        return w.set_focus().map_err(|e| e.to_string());
    }
    let url = tauri::WebviewUrl::App(format!("index.html?plot={}", window.label()).into());
    tauri::WebviewWindowBuilder::new(&app, &label, url).title(title).inner_size(900.0, 480.0).build().map_err(|e| e.to_string())?;
    own_menu(&app, &label);
    Ok(())
}

/// A document's plot or linear analysis window, just built: its own menu bar is of what the
/// document holds (macOS: the one bar follows the focus, see [show_menu]).
fn own_menu(app: &tauri::AppHandle, label: &str) {
    if cfg!(not(target_os = "macos")) {
        show_menu(app, label);
    }
}

/// The linear analysis of window `window` in a window of its own (room for its charts beside the
/// diagram); open already: brought forward. The document sends it its diagram and run.
#[tauri::command]
async fn linear_window(app: tauri::AppHandle, window: tauri::WebviewWindow, title: String) -> Result<(), String> {
    use tauri::Manager;
    let label = format!("linear-{}", window.label());
    if let Some(w) = app.get_webview_window(&label) {
        return w.set_focus().map_err(|e| e.to_string());
    }
    let url = tauri::WebviewUrl::App(format!("index.html?linear={}", window.label()).into());
    tauri::WebviewWindowBuilder::new(&app, &label, url).title(title).inner_size(1180.0, 760.0).build().map_err(|e| e.to_string())?;
    own_menu(&app, &label);
    Ok(())
}

/// The document's 3D view in a window of its own (`?view3d=<its window>`), or that one forward.
#[tauri::command]
async fn view3d_window(app: tauri::AppHandle, window: tauri::WebviewWindow, title: String) -> Result<(), String> {
    use tauri::Manager;
    let label = format!("view3d-{}", window.label());
    if let Some(w) = app.get_webview_window(&label) {
        return w.set_focus().map_err(|e| e.to_string());
    }
    let url = tauri::WebviewUrl::App(format!("index.html?view3d={}", window.label()).into());
    tauri::WebviewWindowBuilder::new(&app, &label, url).title(title).inner_size(1000.0, 760.0).build().map_err(|e| e.to_string())?;
    own_menu(&app, &label);
    Ok(())
}

/// (async: building a window from a synchronous command deadlocks on Windows)
#[tauri::command]
async fn new_window(app: tauri::AppHandle, args: Vec<String>) -> Result<(), String> {
    open_window(&app, args)
}

#[tauri::command]
fn window_count(app: tauri::AppHandle) -> usize {
    use tauri::Manager;
    app.webview_windows().keys().filter(|l| child_of(l).is_none()).count() // (documents' windows, not their plots', linear analyses' or 3D views')
}

/// The window's document is now `path` (None: untitled, or not written yet).
#[tauri::command]
fn doc_path(window: tauri::Window, path: Option<String>) {
    if let Ok(mut d) = DOCS.lock() {
        match path {
            Some(p) => d.insert(window.label().to_string(), p),
            None => d.remove(window.label()),
        };
    }
}

/// The window that has `path` open (`focus`: it comes to the front). None has it: None, and with
/// `claim` it is this window's from now on (two windows opening it at once: one of them gets it).
#[tauri::command]
async fn doc_window(app: tauri::AppHandle, window: tauri::Window, path: String, focus: bool, claim: bool) -> Option<String> {
    // (comparing files may touch the disk, a slow share: off the main thread and the async workers)
    tauri::async_runtime::spawn_blocking(move || doc_window_now(&app, window.label(), path, focus, claim)).await.ok()?
}
fn doc_window_now(app: &tauri::AppHandle, own: &str, path: String, focus: bool, claim: bool) -> Option<String> {
    use tauri::Manager;
    // (its links resolved: a claim is written under this name, so two windows claiming it at once,
    // one through a link, meet in the check under the lock too)
    let real = std::fs::canonicalize(&path).map_or_else(|_| path.clone(), |p| p.to_string_lossy().into_owned());
    // (compared without holding DOCS: the main thread's doc_path waits for no disk)
    let docs = DOCS.lock().ok()?.clone();
    let found = docs.iter().find(|(_, p)| **p == path || **p == real || same_file(std::path::Path::new(p.as_str()), std::path::Path::new(&path))).map(|(l, _)| l.clone());
    let Some(label) = found.or_else(|| {
        // none: claimed, unless a window claimed the same file meanwhile
        let mut docs = DOCS.lock().ok()?;
        let other = docs.iter().find(|(_, p)| **p == path || **p == real).map(|(l, _)| l.clone());
        if other.is_none() && claim {
            docs.insert(own.to_string(), real);
        }
        other
    }) else {
        return None;
    };
    if let Some(w) = app.get_webview_window(&label).filter(|_| focus) {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    Some(label)
}

/// Quit: each window in turn (the focused one first) asks about its unsaved changes; one
/// cancelled, the app stays as it is. Rounds until no window had anything new to ask about (one
/// edited or opened while another asked is asked too); then it ends, their recovery copies with it.
/// The window asked and where its answer goes: (go on, asked the user), or None: still asking. A
/// window that closes meanwhile answers go on; one whose page answers nothing at all (it failed to
/// load) is passed over, its recovery copy kept for the next start.
static QUIT: Mutex<Option<(String, std::sync::mpsc::Sender<Option<(bool, bool)>>)>> = Mutex::new(None);
static QUITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Quit cleared the recovery copies and ends the app: a mirror write still on its way is dropped.
static EXITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Which Quit it is (a window's "Don't Save" holds for its own Quit only).
static QUIT_NO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn quit_all(app: &tauri::AppHandle) {
    use std::sync::atomic::Ordering::SeqCst;
    use tauri::{Emitter, Manager};
    let ask = |app: &tauri::AppHandle, label: &str| app.emit_to(tauri::EventTarget::webview_window(label), "quit-ask", QUIT_NO.load(SeqCst));
    if QUITTING.swap(true, SeqCst) {
        // asked again while a window has not answered (its page missed it, reloading): ask it again
        if let Some(label) = QUIT.lock().ok().and_then(|q| q.as_ref().map(|(l, _)| l.clone())) {
            let _ = ask(app, &label);
        }
        return;
    }
    QUIT_NO.fetch_add(1, SeqCst);
    let app = app.clone();
    std::thread::spawn(move || loop {
        let first = focused(&app);
        // (a document's plot window holds nothing to save: not asked)
        let mut labels: Vec<String> = app.webview_windows().into_keys().filter(|l| child_of(l).is_none()).collect();
        labels.sort_by_key(|l| Some(l) != first.as_ref());
        let (mut asked, mut mute) = (false, vec![]);
        for label in &labels {
            let label = label.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            if let Ok(mut q) = QUIT.lock() {
                *q = Some((label.clone(), tx));
            }
            if app.get_webview_window(&label).is_none() {
                continue;
            }
            if ask(&app, &label).is_err() {
                mute.push(label); // (not asked: its recovery copy kept)
                continue;
            }
            // (no answer: its page may have missed the question, loading still: asked again; a page
            // asking already says so)
            let mut silent = 0;
            let answer = loop {
                match rx.recv_timeout(std::time::Duration::from_secs(2)) {
                    Ok(Some(a)) => break Some(a),
                    Ok(None) => silent = 0,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) if silent < 5 && app.get_webview_window(&label).is_some() => {
                        silent += 1;
                        let _ = ask(&app, &label);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        mute.push(label.clone()); // (its page answers nothing: passed over)
                        break None;
                    }
                    Err(_) => break None, // (closed meanwhile)
                }
            };
            match answer {
                Some((false, _)) => {
                    QUIT.lock().map(|mut q| q.take()).ok();
                    QUITTING.store(false, SeqCst);
                    return;
                }
                Some((true, a)) => asked |= a,
                None => {} // (closed meanwhile)
            }
        }
        // (a document's window opened meanwhile, a restored one: one more round, so it is asked too;
        // a child's, never asked, not: else a round without end)
        if asked || app.webview_windows().keys().any(|l| child_of(l).is_none() && !labels.contains(l)) {
            continue;
        }
        if let Ok(held) = OWN.lock() {
            EXITING.store(true, SeqCst);
            for (label, (_, json)) in held.iter() {
                if labels.contains(label) && !mute.contains(label) {
                    let _ = std::fs::remove_file(json); // (each answered: saved, or not to be kept)
                }
            }
        }
        app.exit(0);
        return;
    });
}

/// Windows with unsaved changes (their recovery copies), for the update's warning.
#[tauri::command]
async fn unsaved_windows() -> usize {
    tauri::async_runtime::spawn_blocking(|| OWN.lock().map_or(0, |held| held.values().filter(|(_, json)| json.exists()).count())).await.unwrap_or(0)
}

/// A window's answer to Quit: `ok`, go on (saved, or not to be kept), else stay; `asked`: the
/// user was asked (something changed since the last round).
#[tauri::command]
fn quit_answer(window: tauri::Window, ok: bool, asked: bool) {
    let Ok(mut q) = QUIT.lock() else { return };
    if q.as_ref().is_some_and(|(l, _)| l == window.label()) {
        let _ = q.take().unwrap().1.send(Some((ok, asked)));
    }
}

/// A window asked by Quit again while its question is still open: it is there, deciding.
#[tauri::command]
fn quit_waiting(window: tauri::Window) {
    if let Some((_, tx)) = QUIT.lock().ok().as_ref().and_then(|q| q.as_ref()).filter(|(l, _)| l == window.label()) {
        let _ = tx.send(None);
    }
}

/// The document in front: the focused window's (a plot's or a 3D view's window of its own: its
/// document's), else the one focused last's, else any; where a new window goes, whom Quit asks first,
/// the menu's state. The menu's commands go by `focused_window` (`on_menu`).
fn focused(app: &tauri::AppHandle) -> Option<String> {
    // (a document's plot or 3D view in a window of its own: the document's; its linear analysis's not,
    // which has fields of its own to undo, select all, paste in)
    focused_window(app).map(|l| ["plot-", "view3d-"].iter().find_map(|k| l.strip_prefix(k)).map(str::to_string).unwrap_or(l))
}

/// The window in front, as it is (its label); none open: the last one, else a document's.
fn focused_window(app: &tauri::AppHandle) -> Option<String> {
    use tauri::Manager;
    let ws = app.webview_windows();
    let last = LAST_FOCUSED.lock().map(|l| l.clone()).unwrap_or_default();
    ws.iter().find(|(_, w)| w.is_focused().unwrap_or(false)).map(|(l, _)| l.clone()).or_else(|| ws.contains_key(&last).then_some(last)).or_else(|| ws.keys().find(|l| child_of(l).is_none()).cloned())
}

/// A document's windows of its own (its plot, its linear analysis, its 3D view), by their labels' beginning.
const CHILDREN: [&str; 3] = ["plot-", "linear-", "view3d-"];

/// The document's window a window is a child of (`plot-main`: `main`); none for a document's own.
fn child_of(label: &str) -> Option<&str> {
    CHILDREN.iter().find_map(|k| label.strip_prefix(k))
}

/// A window closed: what it held goes.
fn forget_window(app: &tauri::AppHandle, label: &str) {
    drop(MENU_KINDS.lock().map(|mut k| k.retain(|(l, _)| l != label)));
    // (its plot, its linear analysis and its 3D view in windows of their own go with it)
    for child in CHILDREN.map(|k| format!("{k}{label}")) {
        if let Some(w) = tauri::Manager::get_webview_window(app, &child) {
            _ = w.close();
        }
    }
    // its simulation or root locus stops (else another window waits for it, with no Halt for it).
    // ponytail: their counts stay, a few bytes per closed window (gone, a stopped run would go on)
    ngspice::halt(label);
    sweep_gen(label, true);
    learn::stop_window(label);
    prove_turn(label, u64::MAX); // (its proof's process killed; its label is never another window's)
    // (these wait for a recovery write, a symbol lookup on the disk: not on the main thread)
    let (app, l) = (app.clone(), label.to_string());
    let mine = { let mut o = MO_OWNER.lock().unwrap_or_else(|e| e.into_inner()); o.iter().position(|(l, ..)| l == label).map(|k| o.remove(k)) };
    std::thread::spawn(move || {
        use tauri::Manager;
        // its Modelica run stops, its OPC UA coupling with it (one being started: once it is there)
        if let Some((_, run, before)) = mine {
            [run, before].into_iter().filter(|r| *r != 0).for_each(modelica::stop_run);
        }
        // (its 3D previews' runs, their results with them)
        (0..8).filter_map(|k| preview_slot(&l, k).ok()).for_each(modelica::end_preview);
        recovery_release(&l);
        app.state::<Lib>().0.lock().unwrap_or_else(|e| e.into_inner()).forget(&l);
    });
    if let Ok(mut q) = QUIT.lock() {
        if q.as_ref().is_some_and(|(l, _)| l == label) {
            q.take(); // (closed while asked by Quit: its answer is yes)
        }
    }
    DOCS.lock().map(|mut d| d.remove(label)).ok();
    PENDING.lock().map(|mut p| p.remove(label)).ok();
}

/// The id of the run whose results ngspice holds (a result tab brought back may hold an older one).
#[tauri::command]
fn run_id() -> u64 {
    ngspice::current_run()
}

#[tauri::command]
fn halt(window: tauri::Window) {
    ngspice::halt(window.label());
}

// Crash/quit recovery: each window mirrors its unsaved work to recovery-<id>.json, because some
// exits (Dock > Quit, logout, crashes) cannot be intercepted to ask about unsaved changes.
// - Liveness: each window holds an exclusive lock on its recovery-<id>.lock while open, so a .lock
//   we *can* lock belongs to a closed window or a dead instance and its .json is an orphan.
// - Data is written to a temp file, synced and renamed: a crash mid-write keeps the last snapshot.
// - <id> = pid + the process's start time + window, so a reused pid never touches an older file.
// - An orphan offered for restore stays on disk (and locked by us) until the user decided.
type Held = std::collections::BTreeMap<String, (std::fs::File, std::path::PathBuf)>;
static OWN: Mutex<Held> = Mutex::new(Held::new());
static CLAIM: Mutex<Held> = Mutex::new(Held::new());
/// One scan for orphans at a time: a scan locks every candidate while it looks, and windows
/// restoring at the same time would otherwise find each other's held.
static SCAN: Mutex<()> = Mutex::new(());
const STALE: std::time::Duration = std::time::Duration::from_secs(60);

fn recovery_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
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
fn own_prefix() -> &'static str {
    static P: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
        format!("recovery-{}-{t}-", std::process::id())
    })
}

/// Window `label`'s recovery file (its lock file taken on first use), and the guard over them all
/// (held for a whole save or clear).
fn own(app: &tauri::AppHandle, label: &str) -> Result<(std::sync::MutexGuard<'static, Held>, std::path::PathBuf), String> {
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
async fn recovery_save(app: tauri::AppHandle, window: tauri::Window, doc: serde_json::Value) -> Result<(), String> {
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
async fn recovery_clear(window: tauri::Window) -> Result<(), String> {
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
fn recovery_release(label: &str) {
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
fn candidates(dir: &std::path::Path) -> Vec<(std::fs::File, std::path::PathBuf)> {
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
fn orphans(dir: &std::path::Path, limit: usize) -> Vec<(std::fs::File, std::path::PathBuf, serde_json::Value)> {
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
async fn recovery_take(app: tauri::AppHandle, window: tauri::Window) -> Option<serde_json::Value> {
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
async fn recovery_count(app: tauri::AppHandle) -> usize {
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
async fn recovery_resolve(app: tauri::AppHandle, window: tauri::Window, keep: bool) -> Result<(), String> {
    // (OWN may be held for another window's write: off the async workers)
    tauri::async_runtime::spawn_blocking(move || resolve_now(&app, window.label(), keep)).await.map_err(|e| e.to_string())?
}
fn resolve_now(app: &tauri::AppHandle, label: &str, keep: bool) -> Result<(), String> {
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

// ---------------------------------------------------------------- model libraries

fn library_config(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    use tauri::Manager;
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("libraries.json"))
}

#[tauri::command]
async fn library_sources() -> Vec<library::Source> {
    library::sources()
}

#[tauri::command]
async fn library_set_sources(app: tauri::AppHandle, sources: Vec<library::Source>) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(&sources).map_err(|e| e.to_string())?;
    write_atomic(&library_config(&app)?, &json).map_err(|e| e.to_string())?;
    library::set_sources(sources);
    use tauri::Emitter;
    let _ = app.emit("libraries-changed", ()); // (every window's parts from them)
    Ok(())
}

#[tauri::command]
async fn library_search(query: String, kind: Option<String>, limit: usize) -> Vec<library::Entry> {
    // the first call may build the index (~0.2 s): off the async workers
    tauri::async_runtime::spawn_blocking(move || {
        let ix = library::index();
        ix.as_ref().map(|ix| ix.search(&query, kind.as_deref(), limit).into_iter().cloned().collect()).unwrap_or_default()
    })
    .await
    .unwrap_or_default()
}

/// A process of this program's own (`fabelica --curve`, `--mo-preview`): `req` on its stdin, its
/// stdout back; killed after `limit` (said as `slow`).
fn child(arg: &str, req: &[u8], limit: std::time::Duration, slow: &str) -> Result<Vec<u8>, String> {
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

/// A library model's characteristic curves (curves.rs), run by a `fabelica --curve` process of its
/// own (at most 10 s): the app's ngspice and its results stay as they are.
#[tauri::command]
async fn model_curve(name: String) -> Result<curves::Curves, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let req = {
            let ix = library::index();
            let ix = ix.as_ref().ok_or("no model library")?;
            let e = ix.get(&name).ok_or_else(|| format!("{name}: not in the libraries"))?;
            if !curves::shown(&e.kind) {
                return Err(format!("no curves for a {} model", e.kind));
            }
            curves::Request { kind: e.kind.clone(), name: e.name.clone(), defs: ix.resolve(&e.name, &mut std::collections::HashSet::new()) }
        };
        let out = child("--curve", &serde_json::to_vec(&req).map_err(|e| e.to_string())?, std::time::Duration::from_secs(10), "the model's curves took too long")?;
        serde_json::from_slice(&out).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The diagram linearized at an operating point (modelica.rs `linearization`): between its
/// analysis points and the inputs and outputs asked for; at a run's state (`op`, its snapshot), or
/// its start; its steady state searched first (`trim`).
#[tauri::command]
async fn mo_linearize(items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>, op: Option<modelica::Snapshot>, trim: bool, inputs: Vec<String>, outputs: Vec<String>) -> Result<modelica::LinOut, String> {
    blocking(move || modelica::linearization(&items, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), &modelica::LinAsk { op, trim, inputs, outputs })).await?
}

/// Measured data for the Identification tab, from a CSV file.
#[tauri::command]
async fn ident_csv(path: String) -> Result<ident::Data, String> {
    blocking(move || ident::read_csv(std::path::Path::new(&path))).await?
}

/// The data of this app's run `id`: its variables `names` at its recorded times.
#[tauri::command]
async fn ident_run_data(id: u64, names: Vec<String>) -> Result<ident::Data, String> {
    blocking(move || ident::run_data(id, &names)).await?
}

/// Run `id`'s variables `names` as a CSV file (a twin's run: the data another diagram is fitted to).
#[tauri::command]
async fn ident_save_csv(id: u64, names: Vec<String>, path: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".csv") {
        return Err(format!("{path}: not a .csv file"));
    }
    blocking(move || ident::write_csv(&ident::run_data(id, &names)?, std::path::Path::new(&path))).await?
}

/// The diagram's own signals (its input and output connectors): name, whether an input.
#[tauri::command]
fn ident_signals(items: Vec<Item>) -> Result<Vec<(String, bool)>, String> {
    Ok(modelica::signals(&items)?.into_iter().filter(|s| !s.0.boolean).map(|s| (s.0.name, s.0.input)).collect())
}

/// The diagram's parameters marked to estimate, fitted to `data` (what it does: `ident:say` events
/// to the window).
#[tauri::command]
async fn ident_fit(window: tauri::Window, items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>, data: ident::Data, ask: ident::Ask, fit: u64) -> Result<ident::Fitted, String> {
    blocking(move || ident::fit(&items, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), &data, &ask, fit, &|m| _ = tauri::Emitter::emit_to(&window, window.label(), "ident:say", m))).await?
}

/// Run `run`'s material flow's workpieces at time `at` (none: its latest), for the 3D view: each
/// one's id, middle (m), rotation (w, x, y, z), edge (m), kind, class and how full (fabelica#29).
/// (async, as mo_pick: asked with each pose, not on the main thread while a run holds the record)
#[tauri::command]
async fn mo_workpieces(run: u64, at: Option<f64>) -> Vec<modelica::Workpiece> {
    modelica::workpieces(run, at)
}

/// Run `run`'s classes of workpieces, their looks for the 3D view (a workpiece's class n the n-th).
#[tauri::command]
async fn mo_workpiece_looks(run: u64) -> Vec<modelica::WorkpieceClass> {
    modelica::workpiece_looks(run)
}

/// The cases of test file `file` (the Tests tab, fabelica#29), the window's diagram `items` as it
/// is for the case whose model is its file `path`, each check's curve with it.
#[tauri::command]
async fn mo_test(file: String, items: Vec<Item>, path: Option<String>, libraries: Option<Vec<String>>) -> Result<serde_json::Value, String> {
    blocking(move || {
        let text = modelica::write(&items)?;
        let open = path.as_deref().map(|p| (std::path::Path::new(p), text.as_str()));
        modelica::run_tests(std::path::Path::new(&file), &lib_dirs(libraries), open, true)
    })
    .await?
}

/// Fit `fit` stopped, at its next run (also before it began).
#[tauri::command]
fn ident_stop(fit: u64) {
    ident::stop(fit);
}

/// The diagram's learned controller trained by `task` (each generation: a `learn:progress` event
/// to the window).
#[tauri::command]
async fn learn_train(window: tauri::Window, items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>, task: learn::Task, of: u64) -> Result<learn::Learned, String> {
    // (its window's: closed, the training stops)
    let _mine = learn::Owned::new(window.label(), of);
    blocking(move || learn::train(&items, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), &task, of, &|p| _ = tauri::Emitter::emit_to(&window, window.label(), "learn:progress", p))).await?
}

/// Training `of` stopped, at its next generation (also before it began); `abandon`: and not
/// checked either, its result is not wanted (its window opened another document).
#[tauri::command]
fn learn_stop(of: u64, abandon: Option<bool>) {
    if abandon.unwrap_or(false) {
        learn::abandon(of);
    } else {
        learn::stop(of);
    }
}

/// The operator station's session with an APC process's server: its url, the session, its
/// variables (name, node id).
static APC_SERVER: std::sync::Mutex<Option<(String, opcua::Client, Vec<(String, String)>)>> = std::sync::Mutex::new(None);

/// An APC process's server (`fabelica --apc`) as its operator station reads it: each variable's
/// name and value (browsed the first time, the session kept; a failed read drops it).
#[tauri::command]
async fn apc_read(url: String) -> Result<Vec<(String, f64)>, String> {
    blocking(move || {
        let mut g = APC_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref().is_none_or(|c| c.0 != url) {
            *g = None;
            // (its own variables: of string ids; not the server's standard ones, i=…)
            let names: Vec<(String, String)> = opcua::browse(&url, None, false, None, 3)?.into_iter().filter(|n| n.variable && n.id.contains(";s=")).map(|n| (n.name, n.id)).collect();
            opcua::browse_end();
            if names.is_empty() {
                return Err("its server has no APC variables (yet)".into());
            }
            *g = Some((url.clone(), opcua::Client::open(&url, None, false)?, names));
        }
        let (_, client, names) = g.as_mut().unwrap();
        let ids: Vec<String> = names.iter().map(|n| n.1.clone()).collect();
        match client.read(&ids) {
            Ok(v) => Ok(names.iter().map(|n| n.0.clone()).zip(v).collect()),
            Err(e) => {
                *g = None;
                Err(e)
            }
        }
    }).await?
}

/// An operator's setting written to an APC process's server (On, a set point, a limit).
#[tauri::command]
async fn apc_write(url: String, name: String, value: f64) -> Result<(), String> {
    blocking(move || {
        let mut g = APC_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        let (_, client, names) = g.as_mut().filter(|c| c.0 == url).ok_or("not connected to that APC")?;
        let id = names.iter().find(|n| n.0 == name).map(|n| n.1.clone()).ok_or_else(|| format!("{name}: not a variable of the APC's"))?;
        client.write(&[(id, value)])
    }).await?
}

/// An APC process started from this window (`fabelica --apc FILE`), and its last lines.
static APC_PROCESS: std::sync::Mutex<Option<(std::process::Child, std::sync::Arc<std::sync::Mutex<Vec<String>>>)>> = std::sync::Mutex::new(None);

/// Runs an APC file as a process of this PC's (the one started before stopped); what it says is
/// kept (`apc_log`).
#[tauri::command]
fn apc_start(path: String) -> Result<(), String> {
    use std::io::BufRead;
    apc_stop();
    let mut child = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("--apc")
        .arg(&path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let pipes: [Box<dyn std::io::Read + Send>; 2] = [Box::new(child.stdout.take().ok_or("no stdout")?), Box::new(child.stderr.take().ok_or("no stderr")?)];
    for pipe in pipes {
        let log = log.clone();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                let mut l = log.lock().unwrap_or_else(|e| e.into_inner());
                l.push(line);
                if l.len() > 200 {
                    l.remove(0);
                }
            }
        });
    }
    *APC_PROCESS.lock().unwrap_or_else(|e| e.into_inner()) = Some((child, log));
    Ok(())
}

/// Stops the APC process started here (also when fabelica quits); its lines stay.
#[tauri::command]
fn apc_stop() {
    if let Some((c, _)) = APC_PROCESS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// The APC process started here: its id, whether it runs, its last lines (none started: 0).
#[tauri::command]
fn apc_log() -> (u32, bool, Vec<String>) {
    let mut g = APC_PROCESS.lock().unwrap_or_else(|e| e.into_inner());
    g.as_mut().map_or((0, false, vec![]), |(c, log)| (c.id(), matches!(c.try_wait(), Ok(None)), log.lock().unwrap_or_else(|e| e.into_inner()).clone()))
}

/// A LinearMPC of a linearization's channel `input` → `output`, at the point where they are `u0`
/// and `y0`: its modifiers, the states it kept, what to look at.
#[tauri::command]
fn mo_linear_mpc(lin: linear::Lin, input: usize, output: usize, u0: f64, y0: f64) -> Result<(String, Vec<String>, Vec<String>), String> {
    linear::linear_mpc(&lin, input, output, u0, y0)
}

/// A class's look at its start, alone (see `modelica::look_preview`): the run's id, its variables,
/// its looks, which way is up, a note.
#[tauri::command]
async fn mo_look_preview(window: tauri::Window, class: String, scope: String, mods: String, slot: u64, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<(u64, Vec<String>, Vec<modelica::Shaped>, Option<[f64; 3]>, String), String> {
    let slot = preview_slot(window.label(), slot)?;
    // (the project's libraries as a run has them: an installed one's folder, those of every project)
    blocking(move || modelica::look_preview(&class, &scope, &mods, slot, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?
}

/// A preview's slot of its window's own (one run each: another window's preview does not take its place).
/// Eight a window (ended with it, `forget_window`): one more is none.
fn preview_slot(label: &str, slot: u64) -> Result<u64, String> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    label.hash(&mut h);
    (slot < 8).then(|| (h.finish() % (1 << 40)) * 8 + slot).ok_or_else(|| format!("no preview slot {slot}"))
}

/// A document's own look at its start (see `modelica::doc_preview`).
#[tauri::command]
async fn mo_doc_preview(window: tauri::Window, items: Vec<Item>, slot: u64, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<(u64, Vec<String>, Vec<modelica::Shaped>, Option<[f64; 3]>, String), String> {
    let slot = preview_slot(window.label(), slot)?;
    blocking(move || modelica::doc_preview(&items, slot, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries))).await?
}

/// A look of the model's own made: its OpenSCAD file `scad` written beside the model `path` (one
/// there already kept: said), its `shape3d` annotation naming `parts` (frames) set; the diagram's items.
#[tauri::command]
async fn mo_make_look(items: Vec<Item>, path: String, scad: String, parts: Vec<String>) -> Result<Vec<Item>, String> {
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
async fn mo_read_looks(paths: Vec<String>) -> Result<Vec<Option<String>>, String> {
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
async fn open_look(path: String) -> Result<(), String> {
    // (`open` waited for: not on the main thread)
    blocking(move || open_look_now(&path)).await?
}

fn open_look_now(path: &str) -> Result<(), String> {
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

/// A state feedback (LQR) of a linearization's input: a block's expression, what to know of it.
#[tauri::command]
async fn mo_state_feedback(lin: linear::Lin, input: usize, x0: Vec<(String, f64)>, u0: f64) -> Result<(String, Vec<String>), String> {
    // (its iteration, of a hundred states seconds: not on the main thread)
    blocking(move || linear::state_feedback(&lin, input, &x0, u0)).await?
}

/// A run's inputs and parameters given beside the diagram's (a counterexample's run, the Requirements
/// tab), and the end it runs to in its StopTime's place.
#[derive(serde::Deserialize, Default)]
struct GivenIn {
    inputs: Vec<(String, String)>,
    params: Vec<(String, f64)>,
    stop: Option<f64>,
}

/// What a `fabelica --mo-prove-child` process proves: the window's diagram as it is, where, as asked.
#[derive(serde::Serialize, serde::Deserialize)]
struct ProveRequest {
    items: Vec<Item>,
    dir: Option<String>,
    libs: Vec<std::path::PathBuf>,
    msl: std::path::PathBuf,
    ask: modelica::ProveAsk,
}

/// The language model a proof may ask for invariants (the Language Model dialog): its spec as `--llm` takes
/// it, kept in the app's data folder; its API key this session's alone (typed in the dialog, never in a
/// file), else the environment's.
/// (with the variable it was typed for: handed on only to that service, another window's spec file
/// notwithstanding; forgotten when the dialog sets another)
static LLM_KEY: Mutex<Option<(&'static str, String)>> = Mutex::new(None);

/// The command the user confirmed in the core's question this session: a command another way wrote
/// into the spec file is asked again before it runs.
static LLM_CONFIRMED: Mutex<Option<String>> = Mutex::new(None);

/// The core's question about running command `s` (true: confirmed).
fn confirm_command(app: &tauri::AppHandle, s: &str) -> bool {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
    let ok = app
        .dialog()
        .message(format!("Run this command for invariants, with the diagram's text on its standard input?\n\n{s}"))
        .title("Language model")
        .buttons(MessageDialogButtons::OkCancelCustom("Run it".into(), "Cancel".into()))
        .blocking_show();
    if ok {
        *LLM_CONFIRMED.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.to_string());
    }
    ok
}

fn llm_file() -> std::path::PathBuf {
    modelica::app_data().join("language-model.txt")
}

/// The spec set, as the dialog sets one only (`spec_ok`): a file written past it not taken.
fn llm_spec() -> Option<String> {
    std::fs::read_to_string(llm_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && spec_ok(s))
}

/// A spec of printable ASCII, one line, not long: a line below the first, a right-to-left mark, a
/// character of no width could hide what the question shows.
fn spec_ok(s: &str) -> bool {
    s.len() <= 400 && s.chars().all(|c| (' '..='~').contains(&c))
}

/// The key variable an API spec reads (none: a command's).
fn llm_key_var(spec: &str) -> Option<&'static str> {
    if spec.starts_with("openrouter:") {
        Some("OPENROUTER_API_KEY")
    } else if spec.starts_with("kiconnect:") {
        Some("KICONNECT_API_KEY")
    } else {
        None
    }
}

/// The language model set: its spec (none: off), whether a key is known for it (typed this session, or
/// the environment's).
#[tauri::command]
fn llm_state() -> serde_json::Value {
    let spec = llm_spec();
    let var = spec.as_deref().and_then(llm_key_var);
    let typed = LLM_KEY.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(v, _)| Some(*v) == var);
    serde_json::json!({ "spec": spec, "key": var.map(|v| if typed { "typed" } else if std::env::var(v).is_ok() { "environment" } else { "none" }) })
}

/// The language model set (none: off), with its API key for this session (none: the one typed for that
/// service before, if one). Another one, or a key, set only once the user confirms it in a dialog of the
/// core's own (a command runs in a shell, an API gets the diagram's text): a page's script could not set
/// one past it.
#[tauri::command]
async fn llm_set(app: tauri::AppHandle, spec: Option<String>, key: Option<String>) -> Result<(), String> {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
    let spec = spec.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if spec.as_deref().is_some_and(|s| !spec_ok(s)) {
        return Err("a command or model name of one line, at most 400 characters, printable ASCII only".into());
    }
    let was = llm_spec();
    let key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
    // (another one, or a key typed: asked, the core's question, what is run or where the diagram goes;
    // the one set already, without a key, not asked again)
    let confirmed = LLM_CONFIRMED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(s) = spec.as_deref().filter(|s| was.as_deref() != Some(*s) || key.is_some() || (llm_key_var(s).is_none() && confirmed.as_deref() != Some(*s))) {
        let ok = match s.split_once(':').filter(|_| llm_key_var(s).is_some()) {
            // (the address it goes to named: KI:connect's may be another server's, KICONNECT_BASE_URL)
            Some((_, model)) => {
                let ask = format!("Send the diagram's text, its requirements and the proof's states to {} (model {model}) when a proof asks it for invariants{}?", modelica::llm_api_base(s).unwrap_or_default(), if key.is_some() { ", with the key typed" } else { "" });
                app.dialog().message(ask).title("Language model").buttons(MessageDialogButtons::OkCancelCustom("Send".into(), "Cancel".into())).blocking_show()
            }
            None => confirm_command(&app, s),
        };
        if !ok {
            return Err("not set: not confirmed".into());
        }
    }
    let f = llm_file();
    match &spec {
        Some(s) => std::fs::create_dir_all(modelica::app_data()).and_then(|()| std::fs::write(&f, s)),
        None => std::fs::remove_file(&f).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
    .map_err(|e| format!("{}: {e}", f.display()))?;
    // (a key for the service set, kept with its variable; none given, the one typed before kept)
    let mut k = LLM_KEY.lock().unwrap_or_else(|e| e.into_inner());
    // (another service, a command, none: the one typed forgotten, not used again unseen on a return)
    match (key, spec.as_deref().and_then(llm_key_var)) {
        (Some(key), Some(var)) => *k = Some((var, key)),
        (_, var) => {
            if k.as_ref().is_some_and(|(v, _)| Some(*v) != var) {
                *k = None;
            }
        }
    }
    Ok(())
}

/// Each window's latest turn asked (its page's count: a proof's, a Cancel's): a proof goes on while no
/// later one is asked, whichever of the two calls comes first.
static PROVES: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

/// Window `label`'s turn `turn` asked: a proof of an earlier one ends.
fn prove_turn(label: &str, turn: u64) {
    let mut p = PROVES.lock().unwrap_or_else(|e| e.into_inner());
    let k = p.iter().position(|x| x.0 == label).unwrap_or_else(|| (p.push((label.to_string(), 0)), p.len() - 1).1);
    p[k].1 = p[k].1.max(turn);
}

fn prove_latest(label: &str) -> u64 {
    PROVES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == label).map_or(0, |x| x.1)
}

/// The window's diagram `items` as it is, its requirements proven (the Requirements tab) by a
/// `fabelica --mo-prove-child` process of its own: killed when the window asks another proof or
/// cancels it (`mo_prove_stop`); its steps told to the window as `prove:progress` as it takes them.
/// ponytail: a cvc5 it started goes on to its own time limit (at most 120 s) once it is killed
#[tauri::command]
async fn mo_prove(window: tauri::Window, items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>, mut ask: modelica::ProveAsk, turn: u64, llm: Option<String>) -> Result<serde_json::Value, String> {
    use std::io::{BufRead, Read, Write};
    // (no language model from the page: its command runs in a shell, its API gets the diagram; the one the
    // Language Model dialog set, where the page asks for it, by induction only)
    // (`llm`: the one the tab shows; another set since, by another window, not asked)
    ask.llm = match llm.filter(|_| ask.induct) {
        Some(shown) if llm_spec().as_deref() == Some(shown.as_str()) => {
            // (a command run only once confirmed in this session's question: whatever wrote the file)
            if llm_key_var(&shown).is_none() && LLM_CONFIRMED.lock().unwrap_or_else(|e| e.into_inner()).as_deref() != Some(shown.as_str()) {
                let app = tauri::Manager::app_handle(&window).clone();
                let s = shown.clone();
                if !blocking(move || confirm_command(&app, &s)).await? {
                    return Err("the language model's command was not confirmed: not run".into());
                }
            }
            Some(shown)
        }
        Some(_) => return Err("the language model was changed since, in another window: look at the tab's again".into()),
        None => None,
    };
    let key = ask.llm.as_deref().and_then(llm_key_var).and_then(|v| LLM_KEY.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|(kv, _)| *kv == v));
    let label = window.label().to_string();
    prove_turn(&label, turn);
    let me = turn;
    blocking(move || {
        let req = ProveRequest { items, dir, libs: lib_dirs(libraries), msl: modelica::msl_dir().to_path_buf(), ask };
        let mut command = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        // (the key typed this session, to this process alone)
        if let Some((var, k)) = &key {
            command.env(var, k);
        }
        // (a command's PATH from the login shell, asked once by the app: not by each proof's process,
        // whose Cancel would leave that shell running)
        // (none found, empty: the process asks no shell of its own)
        if req.ask.llm.as_deref().is_some_and(|s| llm_key_var(s).is_none()) {
            command.env("FABELICA_PROFILE_PATH", modelica::llm_profile_path().unwrap_or_default());
        }
        // (a process group of its own: a cancel kills a language model's command it started too)
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command
            .arg("--mo-prove-child")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut stdout = child.stdout.take().ok_or("no stdout")?;
        let out = std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = stdout.read_to_end(&mut b);
            b
        });
        // (its steps to the window; anything else it says kept, its last line the error of one that failed)
        let stderr = child.stderr.take().ok_or("no stderr")?;
        let w = window.clone();
        let said = std::thread::spawn(move || {
            let mut last = String::new();
            for l in std::io::BufReader::new(stderr).lines().map_while(Result::ok) {
                match l.strip_prefix("progress: ") {
                    Some(p) => _ = tauri::Emitter::emit_to(&w, w.label(), "prove:progress", p),
                    None if !l.trim().is_empty() => last = l,
                    None => {}
                }
            }
            last
        });
        // (its request one line; its standard input kept open while it runs: closed, the app gone, it ends)
        let mut stdin = child.stdin.take();
        let written = stdin.as_mut().ok_or("no stdin").and_then(|i| i.write_all(&[serde_json::to_vec(&req).unwrap_or_default(), b"\n".to_vec()].concat()).map_err(|_| "the proof's process took no request"));
        let status = loop {
            if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
                break s;
            }
            if prove_latest(&label) > me || written.is_err() {
                kill_tree(&mut child);
                let _ = child.wait();
                return Err(written.err().unwrap_or("cancelled").to_string());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        drop(stdin);
        let (out, last) = (out.join().unwrap_or_default(), said.join().unwrap_or_default());
        if prove_latest(&label) > me {
            return Err("cancelled".into());
        }
        if !status.success() {
            return Err(if last.is_empty() { "the proof's process ended without a result".into() } else { last });
        }
        serde_json::from_slice::<Result<serde_json::Value, String>>(&out).map_err(|e| format!("the proof's process: {e}"))?
    })
    .await?
}

/// A proof's process killed with what it started (a language model's command): its process group, on
/// Windows its tree.
fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    let _ = crate::git::command("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).output();
    let _ = child.kill();
}

/// The window's proofs before turn `turn` cancelled (their processes killed).
#[tauri::command]
fn mo_prove_stop(window: tauri::Window, turn: u64) {
    prove_turn(window.label(), turn);
}

/// Run `run`'s requirements' verdicts, once it has ended (the Requirements tab); none: a model
/// without requirement blocks, or a run not ended.
#[tauri::command]
fn mo_requirements(run: u64) -> Option<Vec<modelica::Verdict>> {
    modelica::requirement_verdicts(run)
}

/// `case` added to test file `file` (a counterexample, the Requirements tab): the file made where
/// there is none; its other cases and settings as they are.
#[tauri::command]
async fn tests_add(file: String, case: serde_json::Value) -> Result<(), String> {
    // (a test file: no other file the page could have this write, the language model's spec)
    if !file.to_lowercase().ends_with(".json") {
        return Err(format!("{file}: not a test file (.json)"));
    }
    blocking(move || {
        let p = std::path::Path::new(&file);
        let mut spec: serde_json::Value = match std::fs::read_to_string(p) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{file}: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({ "tests": [] }),
            Err(e) => return Err(format!("{file}: {e}")),
        };
        spec.get_mut("tests").and_then(|t| t.as_array_mut()).ok_or_else(|| format!("{file}: no \"tests\", the list of its cases"))?.push(case);
        write_atomic(p, &serde_json::to_vec_pretty(&spec).map_err(|e| e.to_string())?).map_err(|e| format!("{file}: {e}"))
    })
    .await?
}

/// What a `fabelica --mo-preview` process runs: a class's preview experiment, where.
#[derive(serde::Serialize, serde::Deserialize)]
struct PreviewRequest {
    spec: modelica::PreviewSpec,
    dir: Option<String>,
    libs: Vec<std::path::PathBuf>,
    msl: std::path::PathBuf,
}

/// A Modelica class's preview for the component library (modelica.rs `preview_spec`): its short
/// experiment run by a `fabelica --mo-preview` process of its own (the window's run stays), one at
/// a time, at most 2 min; kept on disk by what it runs (the experiment, the class's and its
/// preview's definitions, this version), a failure too: asked again, it is there at once.
#[tauri::command]
async fn mo_preview(class: String, dir: Option<String>, libraries: Option<Vec<String>>) -> Result<modelica::Preview, String> {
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
        let file = config_dir().map(|d| d.join("previews").join(format!("{:016x}.json", h.finish())));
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

/// The library's entries counted by kind and source (the component library's tree).
#[tauri::command]
async fn library_groups() -> Vec<(String, String, usize)> {
    tauri::async_runtime::spawn_blocking(|| library::index().as_ref().map(|ix| ix.groups()).unwrap_or_default()).await.unwrap_or_default()
}

/// The entries of one source and kind (`NPN|PNP`), by name, at most `limit`.
#[tauri::command]
async fn library_list(kind: String, source: String, limit: usize) -> Vec<library::Entry> {
    tauri::async_runtime::spawn_blocking(move || library::index().as_ref().map(|ix| ix.list(&kind, &source, limit).into_iter().cloned().collect()).unwrap_or_default())
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn library_text(name: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ix = library::index();
        let ix = ix.as_ref()?;
        ix.text(ix.get(&name)?)
    })
    .await
    .ok()?
}

/// Micro-Cap 12 (freeware since Spectrum Software closed in 2019): its LIBRARY folder unpacked from
/// the CD archive the user chose (mc12cd.zip) for local use. nomospice fetches nothing itself: where
/// the archive comes from is the user's choice. Uses the system's tar/unzip; nothing is executed.
#[tauri::command]
async fn library_unpack_microcap(app: tauri::AppHandle, zip: String) -> Result<Vec<library::Source>, String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("libraries").join("Micro-Cap 12");
    static UNPACKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if UNPACKING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Err("the Micro-Cap 12 library is already being unpacked".into());
    }
    let res = unpack_microcap(app, zip, dir).await;
    UNPACKING.store(false, std::sync::atomic::Ordering::SeqCst);
    res
}

/// `library_unpack_microcap` into `dir`, its one place: one there already is replaced only if no
/// source uses it (an earlier unpack whose source was removed); nothing else is touched.
async fn unpack_microcap(app: tauri::AppHandle, zip: String, dir: std::path::PathBuf) -> Result<Vec<library::Source>, String> {
    // (a source of it or of a folder in it; not one of a folder around it, the home folder say)
    let in_use = |dir: &std::path::Path| library::sources().iter().any(|s| s.path.starts_with(dir));
    const IN_USE: &str = "the Micro-Cap 12 library is unpacked already (listed under Model Libraries; to unpack it anew, remove it there first)";
    if in_use(&dir) {
        return Err(IN_USE.into());
    }
    let at = dir.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let zip = std::path::Path::new(&zip);
        // (unpacked beside its place, one file system: renamed into it once complete)
        let staging = at.with_file_name(".Micro-Cap 12.new");
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        let mut cmd = if cfg!(target_os = "linux") {
            let mut c = git::command("unzip");
            c.args(["-q", "-o"]).arg(zip).arg("LIBRARY/*").arg("-d").arg(&staging);
            c
        } else {
            let mut c = git::command("tar"); // (bsdtar reads zip)
            c.arg("-xf").arg(zip).arg("-C").arg(&staging).arg("LIBRARY");
            c
        };
        let out = cmd.output().map_err(|e| {
            let _ = std::fs::remove_dir_all(&staging);
            format!("{cmd:?}: {e}")
        })?;
        let lib = staging.join("LIBRARY");
        // (unzip's 1: warnings only)
        if !(out.status.success() || cfg!(target_os = "linux") && out.status.code() == Some(1)) || !lib.is_dir() {
            let _ = std::fs::remove_dir_all(&staging);
            // (the tool's reason: its first line that gives one; not unzip's `[archive]` heading, not
            // tar's closing summary)
            let said = [&out.stderr, &out.stdout].map(|b| String::from_utf8_lossy(b).into_owned());
            let why = said.iter().flat_map(|t| t.lines()).map(str::trim).find(|l| !l.is_empty() && !l.starts_with('[') && !l.contains("Error exit delayed"));
            let why = why.map_or_else(|| if out.status.success() { "the archive has no LIBRARY folder".into() } else { out.status.to_string() }, |l| l.chars().take(200).collect());
            return Err(format!("{}: no LIBRARY folder unpacked ({why}): choose Micro-Cap 12's CD archive, mc12cd.zip", zip.display()));
        }
        // (an earlier unpack no source uses, asked again: the list may have changed meanwhile)
        if in_use(&at) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(IN_USE.into());
        }
        if let Err(e) = std::fs::remove_dir_all(&at).or_else(|e| if at.exists() { Err(e) } else { Ok(()) }) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("the earlier unpacked library at {} could not be replaced: {e}", at.display()));
        }
        let moved = std::fs::rename(&lib, &at).map_err(|e| e.to_string());
        let _ = std::fs::remove_dir_all(&staging);
        moved
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut list = library::sources();
    list.push(library::Source { name: "Micro-Cap 12".into(), path: dir, enabled: true });
    library_set_sources(app, list.clone()).await?;
    Ok(list)
}

// ---------------------------------------------------------------- git

#[tauri::command]
async fn git_status(path: String) -> git::Status {
    tauri::async_runtime::spawn_blocking(move || git::status(std::path::Path::new(&path))).await.unwrap_or_default()
}

#[tauri::command]
async fn git_log(path: String) -> Result<Vec<git::Commit>, String> {
    tauri::async_runtime::spawn_blocking(move || git::log(std::path::Path::new(&path), 200)).await.map_err(|e| e.to_string())?
}

/// The schematic as it was in a commit.
#[tauri::command]
async fn git_show(path: String, hash: String) -> Result<Vec<Item>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        git::show(std::path::Path::new(&path), &hash).map(|b| schematic::load(&path, &b).0) // (a symbol's as one)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn git_commit(path: String, message: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git::commit(std::path::Path::new(&path), &message)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn git_init(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git::init(std::path::Path::new(&path))).await.map_err(|e| e.to_string())?
}

/// The menu bar: the commands of the toolbar, hotkeys and context menus, each sent to the focused
/// window as a "menu" event (its id; New and Quit are handled here). A key shown in a menu is the
/// page's first (its hotkeys); one the page leaves (a dialog open, typing) reaches the menu, which
/// then decides as the page would. Quit asks every window about unsaved changes first (macOS: the
/// system's Quit cannot be vetoed). Undo, Redo and Select All are the page's (the schematic's, or
/// a text field's), Cut, Copy and Paste the system's (a text field's; the schematic's by key or
/// by the page's copy events). Windows: the system's edit items press their keys (Ctrl+C …)
/// into the page. Their own keys (registered, unlike ours) never reach the menu while the page
/// has the focus: WebView2 takes keys in its own process (were it otherwise, muda's Ctrl+C would
/// press Ctrl+C again and again).
fn build_menu(app: &tauri::AppHandle, kind: &str) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem as P, Submenu, HELP_SUBMENU_ID};
    type Items = Vec<Box<dyn IsMenuItem<tauri::Wry>>>;
    // the key as the menu shows it; none on Linux, where GTK would take it before the page (typing,
    // a context menu open: the page's own rules), so the page's hotkeys do it as before
    // Windows: shown only (in the label's key column), the page's hotkeys do it; were it registered
    // too, a key reaching both would run twice
    let it = |id: &str, text: &str, key: Option<&str>| -> tauri::Result<Box<dyn IsMenuItem<tauri::Wry>>> {
        Ok(Box::new(match key {
            Some(k) if cfg!(windows) => MenuItem::with_id(app, id, format!("{text}\t{}", k.replace("CmdOrCtrl", "Ctrl")), true, None::<&str>),
            _ => MenuItem::with_id(app, id, text, true, if cfg!(target_os = "linux") { None } else { key }),
        }?))
    };
    let sep = || -> tauri::Result<Box<dyn IsMenuItem<tauri::Wry>>> { Ok(Box::new(P::separator(app)?)) };
    let sub = |title: &str, items: Items| Submenu::with_items(app, title, true, &items.iter().map(|i| &**i).collect::<Vec<_>>());
    // what the window holds: a schematic (SPICE), a Modelica diagram, a symbol; each its own items
    let (diagram, symbol) = (kind == "diagram", kind == "symbol");
    let schematic = !diagram && !symbol;
    let (doc, text) = if diagram { ("Diagram", "Text") } else if symbol { ("Symbol", "Netlist") } else { ("Schematic", "Netlist") };
    // (⌘, : the libraries of what the window holds)
    let libraries = || it("libraries", if diagram { "Modelica Libraries…" } else { "Model Libraries…" }, Some("CmdOrCtrl+,"));

    #[cfg(target_os = "macos")]
    let app_menu = sub("fabelica", vec![
        it("about", "About fabelica", None)?,
        it("check-updates", "Check for Updates…", None)?,
        sep()?,
        libraries()?,
        it("c-compiler", "C Compiler…", None)?,
        it("language-model", "Language Model…", None)?,
        sep()?,
        Box::new(P::services(app, None)?),
        sep()?,
        Box::new(P::hide(app, None)?),
        Box::new(P::hide_others(app, None)?),
        Box::new(P::show_all(app, None)?),
        sep()?,
        it("quit", "Quit fabelica", Some("CmdOrCtrl+Q"))?,
    ])?;

    let mut f: Items = vec![it("new", "New Window", Some("CmdOrCtrl+N"))?];
    if !diagram {
        f.push(it("new-symbol", "New Symbol", None)?);
    }
    f.extend([it("open", "Open…", Some("CmdOrCtrl+O"))?, sep()?, it("close", "Close", Some("CmdOrCtrl+W"))?, it("save", "Save", Some("CmdOrCtrl+S"))?, it("save-as", "Save As…", Some("CmdOrCtrl+Shift+S"))?, sep()?]);
    if schematic {
        f.extend([it("block-symbol", "Create Block Symbol…", None)?, sep()?]);
    }
    f.push(it("export-svg", &format!("Export {doc} as SVG…"), None)?);
    if !symbol {
        f.extend([it("export-plot", "Export Plot as SVG…", None)?, it("export-raw", "Export Results as .raw…", None)?]);
    }
    if diagram {
        f.extend([sep()?, it("export-c", "Export Code as C…", None)?, it("export-st", "Export Code as Structured Text…", None)?, it("export-plcopen", "Export Code as PLCopen XML…", None)?, it("export-mpy", "Export Code as MicroPython Module…", None)?, it("export-mtp", "Export MTP…", None)?, it("export-batchml", "Export BatchML…", None)?, it("export-fmu2", "Export FMU (FMI 2.0)…", None)?, it("export-fmu3", "Export FMU (FMI 3.0)…", None)?]);
    }
    if !cfg!(target_os = "macos") {
        f.extend([sep()?, libraries()?, it("c-compiler", "C Compiler…", None)?, it("language-model", "Language Model…", None)?, sep()?, it("quit", "Exit", None)?]);
    }
    let file = sub("File", f)?;

    let mut e: Items = vec![];
    #[cfg(not(windows))]
    e.extend([it("undo", "Undo", Some("CmdOrCtrl+Z"))?, it("redo", "Redo", Some("CmdOrCtrl+Shift+Z"))?]);
    #[cfg(windows)]
    e.extend([Box::new(P::undo(app, None)?) as Box<dyn IsMenuItem<tauri::Wry>>, Box::new(P::redo(app, None)?)]);
    e.push(sep()?);
    #[cfg(not(target_os = "linux"))]
    e.extend([Box::new(P::cut(app, None)?) as Box<dyn IsMenuItem<tauri::Wry>>, Box::new(P::copy(app, None)?), Box::new(P::paste(app, None)?)]);
    // (GTK's would press keys, which needs libxdo: the page's instead)
    #[cfg(target_os = "linux")]
    e.extend([it("cut", "Cut", None)?, it("copy", "Copy", None)?, it("paste", "Paste", None)?]);
    e.extend([it("duplicate", "Duplicate", Some("CmdOrCtrl+D"))?, it("delete", "Delete", None)?]); // (Delete's keys are the page's: the log's selected text has them too)
    #[cfg(not(windows))]
    e.push(it("select-all", "Select All", Some("CmdOrCtrl+A"))?);
    #[cfg(windows)]
    e.push(Box::new(P::select_all(app, None)?));
    if !symbol {
        // (⌘ on macOS: ⌃E is a text field's end of line; ⌃R, ⌃E still turn parts, by the page)
        e.extend([sep()?, it("rotate", "Rotate", Some("CmdOrCtrl+R"))?, it("mirror", "Mirror", Some("CmdOrCtrl+E"))?]);
    }
    e.extend([sep()?, it("find", "Find…", Some("CmdOrCtrl+F"))?]);
    let edit = sub("Edit", e)?;

    let mut p: Items = vec![it("wire", if diagram { "Connection" } else if symbol { "Line" } else { "Wire" }, Some("W"))?];
    if schematic {
        p.push(it("ground", "Ground", Some("G"))?);
    }
    if !diagram {
        p.push(it("label", "Net Label…", Some("N"))?);
    }
    if schematic {
        p.extend([sep()?, it("res", "Resistor", Some("R"))?, it("cap", "Capacitor", Some("C"))?, it("ind", "Inductor", Some("L"))?, it("diode", "Diode", Some("D"))?, it("voltage", "Voltage Source", Some("V"))?, it("current", "Current Source", Some("I"))?]);
    }
    if !symbol {
        p.push(it("component", "Component…", Some("CmdOrCtrl+K"))?);
    }
    if !diagram {
        p.extend([sep()?, it("comment", "Comment…", Some("T"))?]);
    }
    if schematic {
        p.push(it("directive", "SPICE Directive…", Some("S"))?);
    }
    p.extend([sep()?, it("select", "Select", None)?, it("move", "Move", Some("M"))?, it("delete-tool", "Delete Mode", None)?]);
    let place = sub("Place", p)?;

    let mut r: Items = vec![it("run", "Run", Some("CmdOrCtrl+Enter"))?, it("halt", "Halt", None)?, sep()?];
    if diagram {
        r.extend([it("check", "Check Model", None)?, sep()?, it("mode-design", "Design", None)?, it("mode-simulate", "Simulate", None)?, it("mode-realtime", "Real Time", None)?, sep()?]);
        r.extend([it("coupling", "Coupling (OPC UA, PROFINET)…", None)?, it("snapshot", "Take a Snapshot", None)?, sep()?]);
    } else {
        r.extend([it("sim-command", "Edit Simulation Command…", None)?, it("live", "Live Mode: Re-run on Every Edit", None)?, sep()?]);
    }
    r.push(it("add-trace", "Add Trace…", None)?);
    let simulate = sub("Simulate", r)?;

    let mut v: Items = vec![it("fit", "Fit to Window", None)?, it("zoom-in", "Zoom In", Some("CmdOrCtrl+="))?, it("zoom-out", "Zoom Out", Some("CmdOrCtrl+-"))?, sep()?];
    v.push(it("view-diagram", doc, None)?);
    if !symbol {
        v.push(it("view-icon", if diagram { "Icon" } else { "Symbol" }, None)?);
    }
    v.extend([it("view-text", text, None)?, sep()?]);
    v.push(it("panel", if diagram { "Log && Problems" } else { "Log && Netlist" }, Some("CmdOrCtrl+L"))?);
    if diagram {
        v.extend([it("panel-linear", "Linear Analysis", None)?, it("panel-ident", "Identification", None)?, it("panel-learn", "Learn", None)?, it("panel-apc", "APC", None)?, it("panel-tests", "Tests", None)?]);
    }
    v.extend([it("history", "Version History", None)?, sep()?, it("theme", "Light or Dark Theme", None)?]);
    if !symbol {
        v.push(it("up", &format!("Back to the {doc} Above"), None)?);
    }
    #[cfg(target_os = "macos")]
    v.extend([sep()?, Box::new(P::fullscreen(app, None)?) as Box<dyn IsMenuItem<tauri::Wry>>]);
    let view = sub("View", v)?;

    #[cfg(target_os = "macos")]
    let window = Submenu::with_id_and_items(app, tauri::menu::WINDOW_SUBMENU_ID, "Window", true, &[&P::minimize(app, None)?, &P::maximize(app, None)?])?;
    let mut h: Items = vec![it("manual", "fabelica Manual", None)?, it("help", "Quick Reference", None)?];
    if !cfg!(target_os = "macos") {
        h.extend([sep()?, it("check-updates", "Check for Updates…", None)?, it("about", "About fabelica", None)?]);
    }
    let help = Submenu::with_id_and_items(app, HELP_SUBMENU_ID, "Help", true, &h.iter().map(|i| &**i).collect::<Vec<_>>())?;
    let mut bar: Vec<&dyn IsMenuItem<tauri::Wry>> = vec![];
    #[cfg(target_os = "macos")]
    bar.push(&app_menu);
    bar.extend([&file as &dyn IsMenuItem<tauri::Wry>, &edit, &place]);
    if !symbol {
        bar.push(&simulate); // (a symbol runs nothing)
    }
    bar.push(&view);
    #[cfg(target_os = "macos")]
    bar.push(&window);
    bar.push(&help);
    let menu = Menu::with_items(app, &bar)?;
    #[cfg(target_os = "macos")]
    {
        window.set_as_windows_menu_for_nsapp()?; // (the open windows listed, Merge All Windows)
        help.set_as_help_menu_for_nsapp()?;
    }
    Ok(menu)
}

/// What each window holds, as its page says (`menu_kind`), and what the menu bar on show is of.
static MENU_KINDS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
#[cfg(target_os = "macos")]
static MENU_SHOWN: Mutex<String> = Mutex::new(String::new());

/// The menu bar for the window `label` (macOS: the one bar, of the focused window; elsewhere each
/// window's own): the items of what it holds.
fn show_menu(app: &tauri::AppHandle, label: &str) {
    use tauri::Manager;
    // (a document's plot or linear analysis window: the document's kind, as its commands go there)
    let doc = child_of(label).unwrap_or(label);
    let kind = MENU_KINDS.lock().ok().and_then(|k| k.iter().find(|(l, _)| l == doc).map(|(_, k)| k.clone())).unwrap_or_else(|| "schematic".into());
    #[cfg(target_os = "macos")]
    {
        let _ = app.get_webview_window(label); // (as elsewhere: the window is there)
        let Ok(mut shown) = MENU_SHOWN.lock() else { return };
        if *shown != kind {
            if let Ok(m) = build_menu(app, &kind) {
                *shown = kind;
                let _ = app.set_menu(m);
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    if let (Some(w), Ok(m)) = (app.get_webview_window(label), build_menu(app, &kind)) {
        let _ = w.set_menu(m);
    }
}

/// A window's page says what it holds ("schematic", "diagram", "symbol"): its menu bar follows.
#[tauri::command]
fn menu_kind(app: tauri::AppHandle, window: tauri::Window, kind: String) {
    let label = window.label().to_string();
    if let Ok(mut kinds) = MENU_KINDS.lock() {
        if kinds.iter().any(|(l, k)| *l == label && *k == kind) {
            return;
        }
        kinds.retain(|(l, _)| *l != label);
        kinds.push((label.clone(), kind));
    }
    // (macOS: the bar is the focused window's; another window's kind waits for its focus)
    if cfg!(not(target_os = "macos")) || focused(&app).is_none_or(|f| f == label) {
        show_menu(&app, &label);
    }
    // (its plot's and its linear analysis's own bars, where they are open)
    for own in ["plot", "linear"] {
        own_menu(&app, &format!("{own}-{label}"));
    }
}

/// An MCU block's `.mcu.json` in the diagram's folder `dir`, its class `class`: for the Properties
/// panel, every key written out, and what is wrong with it (`error`).
#[tauri::command]
fn mcu_config(dir: String, class: String) -> Result<serde_json::Value, String> {
    modelica::mcu_config(&mcu_file(&dir, &class)?)
}

/// An MCU block's `.mcu.json` written from the Properties panel; what is wrong with it then.
#[tauri::command]
fn mcu_set_config(dir: String, class: String, config: serde_json::Value) -> Result<Option<String>, String> {
    modelica::set_mcu_config(&mcu_file(&dir, &class)?, &config)
}

/// VS Code made ready to debug the block's program (its firmware the MicroPython debugger): the
/// debugger's extension and MicroPico installed, the ports in the folder's settings; what was done.
#[tauri::command]
async fn mcu_setup_vscode(dir: String, class: String) -> Result<String, String> {
    let path = mcu_file(&dir, &class)?;
    tauri::async_runtime::spawn_blocking(move || modelica::setup_vscode(&path)).await.map_err(|e| e.to_string())?
}

/// A new MCU block in `dir`, the library's "Pico 2 (new MCU block)": `<class>.mcu.json`, a Pico 2
/// with MicroPython and no pins yet, its program `<class in lower case>/main.py` a template (in a
/// folder of its own: the `.py` files beside a program go onto its chip). A name the folder has
/// (a block, a model, a SPICE block, that program) is refused: nothing there is overwritten.
#[tauri::command]
fn mcu_new(app: tauri::AppHandle, dir: String, class: String) -> Result<(), String> {
    let path = mcu_make(&dir, &class)?;
    symbols_changed(&app, &path.to_string_lossy());
    Ok(())
}

/// [`mcu_new`]'s files written: the block's `.mcu.json`, its path.
fn mcu_make(dir: &str, class: &str) -> Result<std::path::PathBuf, String> {
    let path = mcu_file(dir, class)?;
    let program = format!("{}/main.py", class.to_lowercase());
    let at = std::path::Path::new(dir);
    if let Some(f) = [format!("{class}.mcu.json"), format!("{class}.mo"), format!("{class}.asc"), format!("{class}.fmu"), program.clone()].into_iter().find(|f| at.join(f).exists()) {
        return Err(format!("{f} is in this folder already: another name"));
    }
    let main = at.join(&program);
    std::fs::create_dir_all(main.parent().unwrap_or(at)).and_then(|_| std::fs::write(&main, MCU_PROGRAM.replace("{class}", &class))).map_err(|e| format!("{program}: {e}"))?;
    let config = serde_json::json!({ "board": "Pico 2", "firmware": "MicroPython", "program": program, "in": [], "out": [] });
    std::fs::write(&path, serde_json::to_string_pretty(&config).unwrap_or_default() + "\n").map_err(|e| format!("{class}.mcu.json: {e}"))?;
    Ok(path)
}

/// A new MCU block's program, its class for `{class}`.
const MCU_PROGRAM: &str = "# The program of the MCU block {class} ({class}.mcu.json), run on its emulated Pico 2.
# Its pins are the block's connectors: add them in Properties > Microcontroller (in, out).
# An input pin's voltage is read with ADC (GP26-GP28) or Pin, an output pin set with Pin or PWM:
#   sensor = ADC(26)               # in: GP26, 0-3.3 V as 0-65535
#   heater = Pin(16, Pin.OUT)      # out: GP16, 0 or 3.3 V
#   pump = PWM(Pin(17), freq=1000) # out: GP17, its mean voltage
from machine import ADC, PWM, Pin
import time

while True:
    time.sleep_ms(10)
";

/// `<class>.mcu.json` in `dir`, the class a name Modelica takes (not a path elsewhere).
fn mcu_file(dir: &str, class: &str) -> Result<std::path::PathBuf, String> {
    if !class.chars().next().is_some_and(|c| c.is_alphabetic()) || !class.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(format!("{class}: no MCU block's name"));
    }
    Ok(std::path::Path::new(dir).join(format!("{class}.mcu.json")))
}

/// The `vscode://file` link to a file's line: the path as the URL's, `/` for `\`, percent-encoded
/// but for `/:-._~`, letters and digits. A Windows path as `canonicalize` gives it: `\\?\C:\x` is
/// `/C:/x`; a share's `\\?\UNC\server\share\x` is `//server/share/x`, its server kept.
fn vscode_url(path: &str, line: u32) -> String {
    let path = match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!("//{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_string(),
    }
    .replace('\\', "/");
    let path = if path.starts_with("//") { path } else { format!("/{}", path.trim_start_matches('/')) };
    let enc: String = path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("vscode://file{enc}:{line}")
}

/// A program's file at a line, from a traceback in the run's log (an MCU block's MicroPython):
/// in the editor that takes `vscode://` links, VS Code as the course has it; on a Mac without
/// one, the file as the system opens it.
#[tauri::command]
fn open_source(path: String, line: u32) -> Result<(), String> {
    let file = std::fs::canonicalize(&path).map_err(|e| format!("{path}: {e}"))?;
    if !file.is_file() {
        return Err(format!("{path}: no file"));
    }
    let url = vscode_url(&file.to_string_lossy(), line);
    let opened = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(&url).status().is_ok_and(|s| s.success()) || std::process::Command::new("open").arg(&file).status().is_ok_and(|s| s.success())
    } else if cfg!(windows) {
        git::command("cmd").args(["/c", "start", ""]).arg(&url).status().is_ok_and(|s| s.success())
    } else {
        std::process::Command::new("xdg-open").arg(&url).status().is_ok_and(|s| s.success())
    };
    if opened { Ok(()) } else { Err(format!("{}: no editor opened it", file.display())) }
}

/// The manual (docs/, built by MkDocs) in the browser, offline: a release brings it as
/// Resources/manual (scripts/macos-release.sh), a dev build reads the source tree's site/.
/// `page`: one of its pages (`how-to/learn-a-controller.html`), else its start.
#[tauri::command]
fn open_manual(app: tauri::AppHandle, page: Option<String>) -> Result<(), String> {
    use tauri::Manager;
    let dir = [app.path().resource_dir().ok().map(|d| d.join("manual")), Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../site"))]
        .into_iter()
        .flatten()
        .find(|d| d.join("index.html").is_file())
        .ok_or("This build has no manual. Build it with mkdocs build (docs/documentation.md), or read it at fab21-hochschule-dusseldorf.github.io/fabelica.")?;
    // (a page of the manual's, by a path inside it, and a place on it, `#fabelica-process-vessels-storagetank`)
    let (page, anchor) = page.as_deref().map_or(("", ""), |p| p.split_once('#').unwrap_or((p, "")));
    let inside = |p: &str| !p.is_empty() && p.ends_with(".html") && p.split('/').all(|s| !s.is_empty() && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)));
    let page = if inside(page) && dir.join(page).is_file() { page } else { "index.html" };
    let anchor = if !anchor.is_empty() && anchor.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) { format!("#{anchor}") } else { String::new() };
    // (served on this computer for the browser: from disk, Safari keeps a page from its styles in
    // ../assets and drops its `#…`; manual.rs)
    let url = format!("http://127.0.0.1:{}/{page}{anchor}", manual::port(&dir)?);
    let mut open = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        std::process::Command::new("xdg-open")
    };
    open.arg(&url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// `--shape-export FILE.scad --to OUT.step|OUT.stl [-D NAME=VALUE]..` (fabelica#35): an OpenSCAD
/// file, its variables set as OpenSCAD's -D sets them, as an exact solid in STEP or meshed in STL,
/// mm; what it echoed on stderr. 1 and the error on stderr where it cannot.
fn shape_cli(started_in: &std::path::Path) -> i32 {
    let (mut file, mut to, mut defines) = (None, None, vec![]);
    let mut it = std::env::args().skip(1).filter(|a| a != "--shape-export");
    while let Some(a) = it.next() {
        match a.as_str() {
            "--to" => to = it.next().map(|t| started_in.join(t)),
            "-D" => defines.extend(it.next()),
            d if d.starts_with("-D") && d.len() > 2 => defines.push(d[2..].to_string()),
            f if file.is_none() && !f.starts_with('-') => file = Some(started_in.join(f)),
            other => {
                eprintln!("--shape-export: {other}: not known (FILE.scad --to OUT.step|OUT.stl [-D NAME=VALUE]..)");
                return 1;
            }
        }
    }
    let (Some(file), Some(to)) = (file, to) else {
        eprintln!("--shape-export FILE.scad --to OUT.step|OUT.stl [-D NAME=VALUE]..");
        return 1;
    };
    // (what it says also into FABELICA_SAID's file where the app runs it: OpenCascade writes its own on stderr)
    let say = |t: &str| {
        eprintln!("{t}");
        if let Some(f) = std::env::var_os("FABELICA_SAID") {
            let _ = std::fs::write(f, t);
        }
    };
    match modelica::shape_export(&file, &defines, &to) {
        Ok(notes) => {
            if !notes.is_empty() {
                say(&notes);
            }
            0
        }
        Err(e) => {
            say(&e);
            1
        }
    }
}

/// The command line's Modelica runs, headless (docs/reference/command-line.md): `--mo-run FILE
/// [--lib DIR].. [--set NAME=EXPR].. [--param NAME=VALUE].. [--seed N] [--warmup T] [--replications R] [--at T,T..|--every DT|--samples N] [EXPR..|--signals] [--digest] [--verify]` runs a diagram's experiment and prints its
/// expressions' values at those times (its end by default; --signals: its own variables; --set:
/// an input of the diagram's given by an expression of time, `Button=time > 1 and time < 1.1`; --param:
/// a parameter's value, also a part's, `t1.A=0.3`); `--mo-lin FILE [--lib DIR].. [--in
/// NAME].. [--out NAME].. [--trim] [--from-run] [--full]` linearizes it at its start (--from-run:
/// where its run ended; --trim: the steady state from there); `--mo-export FILE --to c|st|plcopen|mpy [--cycle S]
/// [--into DIR] [--lib DIR]..` writes its controllers and logic as C or Structured Text (a cycle of
/// 0.1 s, into the file's folder by default). JSON out; 1 and the error on stderr, also where a run
/// stopped before its end (its values so far in the JSON, with `error`). `--mo-text FILE [--lib DIR]..
/// [--unforced]`: the Modelica text a run compiles for it and the model's name in it, for another tool.
/// `--mo-check FILE [--lib DIR]..`: its check as JSON, as the window's (counts, problems with
/// their lines). `--mo-structure FILE [--lib DIR]..`: its structure as rumoca translates it, as JSON
/// (state candidates, the states integrated and those demoted, BLT blocks, algebraic loops; fabelica#29). `--mo-test TESTS.json [--lib DIR]..`: a test file's cases, each a model run with inputs and
/// parameters checked against the values it should have (fabelica#29), passed or not, with points.
/// `--mo-learn FILE [--lib DIR].. [--write]`: trains its learned controller by the task its project's
/// fabelica.json keeps for it (learn → its file name), each generation said on stderr; --write puts
/// the weights found into the file.
/// The MSL the app brings: a macOS bundle's Resources, else beside the program, else the source tree's.
pub(crate) fn use_bundled_msl() {
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())).unwrap_or_default();
    if let Some(msl) = [exe.join("../Resources/msl"), exe.join("msl")].into_iter().find(|d| d.join("Complex.mo").is_file()) {
        modelica::set_msl_dir(msl);
    }
}

/// A diagram run to its end, its values at the times asked (`samples` middles of as many parts of it,
/// `every` so many seconds, or `at`; its end where none): the expressions `exprs`, or with `signals` the
/// model's own variables; with `digest` every other's mean over those times; its log, its solver's
/// statistics, its material flow, its requirements' verdicts; `error`: what stopped it before its end.
/// The command line's `--mo-run`, the MCP's `modelica_simulate`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mo_run_values(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], given: &modelica::Given, samples: Option<usize>, every: Option<f64>, at: Vec<f64>, exprs: &[String], signals: bool, with_digest: bool) -> Result<serde_json::Value, String> {
    let (id, names, log, stopped) = modelica::run_to_end_given(&items, dir, &libs, &given)?;
    let (time, _) = modelica::trace("0", id, None).ok_or("no run")??; // (a constant: its times)
    let (begin, end) = (time.first().copied().unwrap_or(0.0), time.last().copied().unwrap_or(0.0));
    let times: Vec<f64> = match (samples, every) {
        // (the times the solver was given, where it was: those it reached, not others over a run cut short)
        (Some(_), _) if !given.times.is_empty() => given.times.iter().copied().filter(|t| *t <= end + 1e-9).collect(),
        // (the middles of N parts of the run: off the round instants its events fall on)
        (Some(n), _) => (0..n).map(|k| begin + (k as f64 + 0.5) * (end - begin) / n as f64).collect(),
        (_, Some(d)) => (0..).map(|k| k as f64 * d).take_while(|t| *t <= end + 1e-9).collect(),
        _ if at.is_empty() => vec![end],
        // (a time asked that a run stopped before never reached: not said with the last value's)
        _ => at.into_iter().filter(|t| *t <= end + 1e-9).collect(),
    };
    // (--signals: the model's own variables, what its diagram shows at its boundary; a model
    // without any, its first 30 by name)
    let listed = exprs.is_empty() && signals;
    let mut rest = exprs.to_vec();
    if listed {
        let mut all: Vec<&String> = names.iter().filter(|n| !n.starts_with('$') && n.as_str() != "time").collect();
        all.sort();
        // (those a plot's expression can name: a clocked model's own `firstTick` is none, and
        // a model whose only own variables are such has its first 30 by name as one without any)
        let named = |n: &&String| matches!(modelica::trace(n, id, None), Some(Ok(_)));
        let own: Vec<&String> = all.iter().copied().filter(|n| !n.contains('.')).filter(named).collect();
        rest = if own.is_empty() { all.into_iter().filter(named).take(30).cloned().collect() } else { own.into_iter().cloned().collect() };
    }
    let mut values = serde_json::Map::new();
    // (--signals: a variable whose name is not one a plot's expression can name, a clocked
    // model's `firstTick`, is left out, not the run's failure)
    for e in &rest {
        let traced = modelica::trace(e, id, None).ok_or("no run")?;
        let (x, y) = match traced {
            Err(_) if listed => continue,
            t => t?,
        };
        let v: Vec<f64> = times.iter().map(|t| y[x.partition_point(|s| *s < t - 1e-9).min(y.len().saturating_sub(1))]).collect();
        values.insert(e.clone(), v.into());
    }
    // (--digest: every other variable too, as its mean over those times: what a corpus compares,
    // where a controller holds a signal whatever changed behind it)
    let mut digest = serde_json::Map::new();
    if with_digest {
        for n in names.iter().filter(|n| !n.starts_with('$') && !values.contains_key(n.as_str())) {
            if let Some(Ok((x, y))) = modelica::trace(n, id, None) {
                let sum: f64 = times.iter().map(|t| y[x.partition_point(|s| *s < t - 1e-9).min(y.len().saturating_sub(1))]).sum();
                digest.insert(n.clone(), (sum / times.len().max(1) as f64).into());
            }
        }
    }
    let mut out = serde_json::json!({ "t": times, "values": values, "variables": names.len(), "log": log });
    // (a run that stopped before its end: what stopped it, and the exit code says so too)
    if let Some(e) = stopped {
        out["error"] = e.into();
    }
    if !digest.is_empty() {
        out["digest"] = digest.into();
    }
    // (its material flow's statistics, where it has one)
    if let Some(f) = modelica::flow_stats(id) {
        out["flow"] = f;
    }
    // (what its solver did: steps, rejected ones, Jacobians, the shortest step, events)
    if let Some(s) = modelica::run_stats(id) {
        out["stats"] = serde_json::to_value(s).unwrap_or_default();
    }
    // (its requirements' verdicts, where it has requirement blocks)
    if let Some(v) = modelica::requirement_verdicts(id) {
        out["requirements"] = serde_json::to_value(v).unwrap_or_default();
    }
    Ok(out)
}

fn mo_cli(mode: &str, started_in: &std::path::Path) -> i32 {
    let args: Vec<String> = std::env::args().skip(1).filter(|a| a != mode).collect();
    let (mut file, mut libs, mut rest, mut flags) = (None, vec![], vec![], vec![]);
    let (mut at, mut every, mut ins, mut outs) = (vec![], None, vec![], vec![]);
    let mut given = modelica::Given::default();
    let mut replications = 1usize;
    let (mut to, mut cycle, mut into, mut samples) = (String::new(), 0.1, None, None);
    let mut target = modelica::mtp::MtpTarget::default();
    let (mut port, mut pace) = (4840u16, 1.0f64);
    let mut cc: Option<std::path::PathBuf> = None;
    let mut fmi = "2".to_string();
    let mut embedded = false;
    let mut cycle_given = false;
    let mut single = false;
    let mut vectors: Option<std::path::PathBuf> = None;
    let mut ask = modelica::ProveAsk::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().unwrap_or_default();
        match a.as_str() {
            // (a folder, or a library of GitHub's as installed: github:owner/repo@version)
            "--lib" => match Some(val()).map(|v| modelica::github_installed(&v).map(|f| f.unwrap_or_else(|| started_in.join(v)))).unwrap() {
                Ok(f) => libs.push(f),
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            },
            "--at" => at = val().split(',').filter_map(|t| t.trim().parse::<f64>().ok()).collect(),
            "--every" => every = val().parse::<f64>().ok().filter(|d| *d > 0.0),
            "--samples" => samples = val().parse::<usize>().ok().filter(|n| *n > 0),
            "--in" => ins.push(val()),
            "--set" => match val().split_once('=') {
                Some((n, e)) if !n.trim().is_empty() && !e.trim().is_empty() => given.inputs.push((n.trim().to_string(), e.trim().to_string())),
                _ => {
                    eprintln!("--set: an input and its expression of time, NAME=EXPR (Button=\"time > 1 and time < 1.1\")");
                    return 2;
                }
            },
            // (the material flow's: its random arrivals' seed, the time its statistics leave out, runs
            // with seeds one after another summed up, fabelica#29)
            "--seed" => match val().trim().parse::<u64>() {
                Ok(n) => given.seed = Some(n),
                Err(_) => {
                    eprintln!("--seed: a whole number");
                    return 2;
                }
            },
            "--warmup" => match val().trim().parse::<f64>() {
                Ok(t) if t >= 0.0 && t.is_finite() => given.warmup = t,
                _ => {
                    eprintln!("--warmup: a time in seconds, 0 or more");
                    return 2;
                }
            },
            "--replications" => match val().trim().parse::<usize>() {
                Ok(r) if r >= 1 => replications = r,
                _ => {
                    eprintln!("--replications: a whole number, 1 or more");
                    return 2;
                }
            },
            "--param" => match val().split_once('=').map(|(n, v)| (n.trim().to_string(), v.trim().parse::<f64>())) {
                Some((n, Ok(v))) if !n.is_empty() && v.is_finite() => given.params.push((n, v)),
                _ => {
                    eprintln!("--param: a parameter and its value, a number, NAME=VALUE (t1.A=0.3)");
                    return 2;
                }
            },
            "--out" => outs.push(val()),
            // (--mo-prove: an input free at every step in a range, constant in one, a Boolean free)
            "--range" | "--const" => match modelica::parse_range(&val()) {
                Ok(r) if a == "--range" => ask.ranges.push(r),
                Ok(r) => ask.constant.push(r),
                Err(e) => {
                    eprintln!("{a}: {e}");
                    return 2;
                }
            },
            "--free" => ask.free.push(val()),
            // (--mo-prove: a range's input changing by at most RATE a second)
            "--rate" => match val().split_once('=').map(|(n, r)| (n.trim().to_string(), r.trim().parse::<f64>())) {
                Some((n, Ok(r))) => ask.rates.push((n, r)),
                _ => {
                    eprintln!("--rate: NAME=RATE, a number a second");
                    return 2;
                }
            },
            // (--mo-prove: by induction, for all time; a language model asked for invariants)
            "--induct" => ask.induct = true,
            "--llm" => ask.llm = Some(val()),
            "--until" => match val().parse::<f64>() {
                Ok(t) if t.is_finite() => ask.until = Some(t),
                _ => {
                    eprintln!("--until: the end of the time to prove, in s");
                    return 2;
                }
            },
            "--to" => to = val(),
            "--fmi" => fmi = val(),
            // (an FMU of FMI 3.0 for a target that links it statically: the exported C in a co-simulation shell)
            "--embedded" => embedded = true,
            // (an embedded FMU's Reals single precision, a microcontroller's: double by default)
            "--single" => single = true,
            // (an embedded FMU's reference vectors: a table of its inputs, a row a cycle)
            "--vectors" => vectors = Some(started_in.join(val())),
            "--cycle" => {
                cycle = val().parse::<f64>().unwrap_or(f64::NAN);
                cycle_given = true;
            }
            "--into" => into = Some(started_in.join(val())),
            // (a program's bare name looked for on the PATH: modelica::arm_compiler)
            "--cc" => {
                let v = val();
                if v.is_empty() {
                    eprintln!("--cc: name the C compiler (the Arm one for --to mpy), or its folder");
                    return 2;
                }
                // (a folder or program here, `.` or `bin` too; else a program's name for the PATH, `~/…` the home's)
                let here = started_in.join(&v);
                cc = Some(if !v.starts_with('~') && (here.exists() || v.contains(['/', '\\'])) { here } else { v.into() });
            }
            "--endpoint" => target.endpoint = val(),
            "--port" => port = val().parse().unwrap_or(4840),
            "--pace" => pace = val().parse::<f64>().ok().filter(|p| *p > 0.0).unwrap_or(1.0),
            "--namespace" => target.namespace = val(),
            "--ids" => target.ids = val(),
            f if ["--signals", "--digest", "--write", "--unforced", "--from-run", "--trim", "--full", "--verify"].contains(&f) => flags.push(f.to_string()),
            // (one it does not know, `--parm` or "--param g=3" as one word of a script: said, not
            // passed over, the run then the defaults')
            f if f.starts_with("--") => {
                eprintln!("{mode}: no option {f}{}", if f.contains(' ') { " (an option and its value are two words: --param g=3, not \"--param g=3\")" } else { "" });
                return 2;
            }
            _ if file.is_none() => file = Some(started_in.join(&a)),
            _ => rest.push(a),
        }
    }
    let Some(file) = file else {
        eprintln!("{mode}: no {} given", if mode == "--mo-test" { "test file" } else { ".mo file" });
        return 2;
    };
    // (replications print each run's material flow statistics and their summary: a run's values,
    // asked beside them, would be dropped without a word)
    if replications > 1 && (!rest.is_empty() || !at.is_empty() || every.is_some() || samples.is_some() || flags.iter().any(|f| f == "--signals" || f == "--digest")) {
        eprintln!("--replications: prints each run's material flow statistics and their summary, no values: not with expressions, --at, --every, --samples, --signals, --digest");
        return 2;
    }
    use_bundled_msl();
    // (a test file's cases, each a run: passed or not, with points; 1 where one failed, 2 where the
    // file is no test file)
    if mode == "--mo-test" {
        return match modelica::run_tests(&file, &libs, None, false) {
            Ok(v) => {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                i32::from(v["failed"] != 0)
            }
            Err(e) => {
                eprintln!("{e}");
                2
            }
        };
    }
    let text = match std::fs::read(&file) {
        Ok(bytes) => modelica::decode(&bytes), // (as the app reads it: an old library name too)
        Err(e) => {
            eprintln!("{}: {e}", file.display());
            return 1;
        }
    };
    let items = modelica::load(&text);
    let dir = file.parent();
    let got: Result<serde_json::Value, String> = (|| {
        // (its check, as the window's: counts and problems; errors make the exit code 1)
        if mode == "--mo-structure" {
            return modelica::structure_json(&text, dir, &libs);
        }
        if mode == "--mo-check" {
            let mut v = modelica::check_json(&text, dir, &libs);
            if let Some(n) = v["errors"].as_u64().filter(|n| *n > 0) {
                v["error"] = format!("{n} error{}", if n == 1 { "" } else { "s" }).into();
            }
            return Ok(v);
        }
        if mode == "--mo-export" && to == "mtp" {
            // (the diagram's MTP, the time it was saved its own: a second export the same bytes)
            let into = into.clone().or_else(|| dir.map(|d| d.to_path_buf())).unwrap_or_default();
            let saved = std::fs::metadata(&file).and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            let files = modelica::mtp::export_mtp(&text, dir, &libs, &target, &modelica::mtp::utc(saved), &into)?;
            return Ok(serde_json::json!({ "files": files, "note": modelica::recipe_note(&text, dir, &libs) }));
        }
        if mode == "--mo-export" && to == "fmu" {
            // (the diagram as it runs, an FMU of FMI 2.0 or 3.0; a binary for this computer where a C compiler is found)
            let into = into.clone().or_else(|| dir.map(|d| d.to_path_buf())).unwrap_or_default();
            if embedded {
                if fmi.trim() != "3" {
                    return Err("--embedded: an FMU of FMI 3.0 (--fmi 3)".into());
                }
                // (given, not the code export's default: one step of the FMU is one cycle, its own)
                if !cycle_given || !(cycle > 0.0 && cycle.is_finite()) {
                    return Err("--embedded: its cycle in s, --cycle S (one step of the FMU is one cycle)".into());
                }
                let (files, note) = modelica::export_embedded_fmu(&text, dir, &libs, cycle, single, &into, cc.as_deref(), vectors.as_deref())?;
                return Ok(serde_json::json!({ "files": files, "note": note }));
            }
            let (file, note) = modelica::export_fmu(&text, dir, &libs, fmi.parse().map_err(|e| format!("--fmi: {e}"))?, &into, cc.as_deref())?;
            // (a compiler named that builds no binary: an error, as asked, the FMU with its sources written)
            if let Some(n) = note.as_deref().filter(|n| cc.is_some() && n.contains("has its sources only")) {
                return Err(format!("{n} ({} is written)", file.display()));
            }
            return Ok(serde_json::json!({ "files": [file], "note": note }));
        }
        if mode == "--mo-export" && to == "batchml" {
            let into = into.clone().or_else(|| dir.map(|d| d.to_path_buf())).unwrap_or_default();
            return Ok(serde_json::json!({ "files": modelica::export_batchml(&text, dir, &libs, &into)? }));
        }
        if mode == "--mo-export" {
            let target: modelica::CodeTarget = to.parse().map_err(|e| format!("--to: {e}"))?;
            if cc.is_some() && target != modelica::CodeTarget::Mpy {
                return Err("--cc: the Arm compiler builds a MicroPython module only (--to mpy)".into());
            }
            let into = into.clone().or_else(|| dir.map(|d| d.to_path_buf())).unwrap_or_default();
            let (files, built) = export_and_build(&text, dir, &libs, target, cycle, &into, cc.as_deref())?;
            let note = [built, modelica::recipe_note(&text, dir, &libs)].into_iter().flatten().collect::<Vec<_>>().join("\n\n");
            return Ok(serde_json::json!({ "files": files, "note": Some(note).filter(|n| !n.is_empty()) }));
        }
        if mode == "--mo-learn" {
            // (its task: the project's fabelica.json, learn → the diagram's file name)
            let task = learn::task_of(&file)?;
            // (its project's library folders too, as the app takes them)
            let mut libs = libs.clone();
            for l in lib_dirs(Some(learn::project_libraries(&file))) {
                if !libs.contains(&l) {
                    libs.push(l);
                }
            }
            // (stderr closed, a pipe's reader gone: the training goes on, unsaid)
            let say = |p: &learn::Progress| _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("generation {}/{}: best {:.6} (this one's best {:.6}, median {:.6}), step {:.4}, {} episodes, {:.0} s\n", p.generation, p.generations, p.best, p.gen_best, p.gen_median, p.sigma, p.episodes, p.seconds));
            let r = learn::train(&items, dir, &libs, &task, 0, &say)?;
            if flags.iter().any(|f| f == "--write") {
                // (the file as it is now: edited during the training, its edits stay; its block of
                // other sizes now, or gone: the weights are not its)
                let was = learn::Block::of(&items, &task.block)?;
                let now = modelica::load(&modelica::decode(&std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?));
                let block = learn::Block::of(&now, &task.block).map_err(|e| format!("the weights are not written: {e}"))?;
                if (block.nin, block.h1, block.h2) != (was.nin, was.h1, was.h2) {
                    return Err(format!("the weights are not written: {} has other sizes now than it was trained with", task.block));
                }
                std::fs::write(&file, modelica::write(&block.written(&now, &r.theta))?).map_err(|e| format!("{}: {e}", file.display()))?;
            }
            return serde_json::to_value(&r).map_err(|e| e.to_string());
        }
        if mode == "--mo-serve" {
            // (a virtual PEA, or any diagram's signals: its run paced, endless, behind the OPC UA server)
            if let Some(n) = modelica::recipe_served_note(&items, dir, &libs) {
                eprintln!("note: {n}");
            }
            let pea = modelica::mtp::lift_for_run(&items, dir, &libs)?;
            let items = pea.as_ref().map_or_else(|| items.clone(), |p| p.0.clone());
            // (its PROFINET coupling as Real time takes it: the project's fabelica.json, its coupling with
            // PROFINET on, the pn-device-sim at `pn` and the signals' channels)
            let pn = dir
                .and_then(|d| std::fs::read(modelica::project_file(d)).ok())
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .and_then(|p| p.get("coupling").cloned())
                // (one written before the couplings went side by side: its one `mode`, as the app reads it)
                .filter(|c| match c.get("profinet").and_then(|v| v.as_bool()) {
                    Some(on) => on,
                    None => c.get("server").is_none() && c.get("client").is_none() && c.get("mode").and_then(|m| m.as_str()) == Some("profinet"),
                })
                .map(|c| {
                    let url = c.get("pn").and_then(|v| v.as_str()).unwrap_or("http://127.0.0.1:8099").trim().to_string();
                    (url, serde_json::from_value::<std::collections::HashMap<String, String>>(c.get("channels").cloned().unwrap_or_default()).unwrap_or_default())
                });
            let mut st = modelica::start(&items, dir, &libs, pace, true, None, |t| {
                crate::opcua::publish(&t.values);
                crate::opcua::acknowledge(t.t, &t.values);
                crate::coupling::publish(t.id, &t.values);
                if t.done {
                    eprintln!("the run ended at {} s{}", t.t, t.error.as_deref().map_or(String::new(), |e| format!(": {e}")));
                    std::process::exit(1);
                }
            })?;
            if let Some(p) = &pea {
                modelica::mtp::mark(&mut st.signals, &p.1, &p.2);
            }
            let run = st.id;
            // (the inputs on a channel the stations' alone: the server's clients do not write them; a
            // coupling that fails said, the server serving on, as Real time does: the project's coupling
            // may be another diagram's of the folder)
            let fed: Vec<bool> = match &pn {
                Some((url, channels)) => match crate::profinet::connect(url, channels, &st.signals, run, 50, move |n, v| modelica::set_input(run, n, v), |text: String| eprintln!("{text}")) {
                    Ok(()) => {
                        eprintln!("PROFINET: coupled to the stations at {url} every 50 ms");
                        st.signals.iter().map(|s| s.input && channels.get(&s.name).is_some_and(|c| !c.trim().is_empty())).collect()
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        vec![]
                    }
                },
                None => vec![],
            };
            let texts = pea.as_ref().map_or_else(Vec::new, |p| modelica::mtp::texts(&p.1));
            let url = crate::opcua::serve(port, None, None, false, &st.signals, &fed, &texts, move |n, v| modelica::set_input(run, n, v))?;
            println!("{}", serde_json::json!({ "endpoint": url, "namespace": crate::opcua::NAMESPACE, "signals": st.signals.iter().map(|s| s.mtp.as_ref().map_or_else(|| s.name.clone(), |m| m.node.clone())).collect::<Vec<_>>() }));
            use std::io::Write;
            _ = std::io::stdout().flush();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        if mode == "--mo-prove" {
            // (its inputs as a proof frees them, not by expressions of time)
            if !given.inputs.is_empty() {
                return Err("--set: not with --mo-prove; an input free: --free NAME, --range NAME=LO..HI, --const NAME=LO..HI".into());
            }
            let mut ask = ask.clone();
            ask.params = given.params.clone();
            // (FABELICA_LLM: the language model --llm names where none is given)
            if ask.llm.is_none() {
                ask.llm = std::env::var("FABELICA_LLM").ok().filter(|s| !s.trim().is_empty());
            }
            let (mut v, all) = modelica::prove_json(&items, dir, &libs, &ask)?;
            v["proven"] = serde_json::json!(all);
            return Ok(v);
        }
        if mode == "--mo-text" {
            // (--unforced: without the switches that force signals by hand, as a quick check compiles it)
            let (text, model) = modelica::compiled_text(&items, dir, &libs, !flags.iter().any(|f| f == "--unforced"))?;
            return Ok(serde_json::json!({ "model": model, "text": text }));
        }
        if mode == "--mo-lin" {
            // (where its run ends: a run that stopped before its end is no point to linearize at)
            let op = if flags.iter().any(|f| f == "--from-run") {
                let (id, _, _, stopped) = modelica::run_to_end_said(&items, dir, &libs)?;
                if let Some(e) = stopped {
                    return Err(format!("the run did not reach its end: {e}"));
                }
                Some(modelica::snapshot(id).ok_or("the run left no state")?)
            } else {
                None
            };
            let ask = modelica::LinAsk { op, trim: flags.iter().any(|f| f == "--trim"), inputs: ins, outputs: outs };
            let mut out = serde_json::to_value(modelica::linearization(&items, dir, &libs, &ask)?).map_err(|e| e.to_string())?;
            if !flags.iter().any(|f| f == "--full") {
                // (the curves: hundreds of points each; --full keeps them)
                for c in out["analysis"]["channels"].as_array_mut().into_iter().flatten() {
                    for k in ["w", "mag_db", "phase_deg", "re", "im", "t", "step"] {
                        c.as_object_mut().map(|o| o.remove(k));
                    }
                }
            }
            return Ok(out);
        }
        // (the times asked, steps of the run's own, fabelica#31: a value there the solver's, not
        // the next step's; one outside the run said, not its end's value)
        let (start, stop, _) = modelica::experiment3(&text);
        if let Some(bad) = at.iter().find(|t| **t < start - 1e-9 || **t > stop + 1e-9) {
            return Err(format!("--at {bad}: outside the run, which goes from {start} to {stop} s (its experiment's StartTime and StopTime)"));
        }
        let mut given = given.clone();
        given.times = match (samples, every) {
            (Some(n), _) => (0..n).map(|k| start + (k as f64 + 0.5) * (stop - start) / n as f64).collect(),
            (_, Some(d)) => (0..).map(|k| k as f64 * d).take_while(|t| *t <= stop + 1e-9).collect(),
            _ => at.clone(),
        };
        // (replications: the run R times, its seed one more each time, their material flow's
        // statistics each and summed up: mean, sd, 95 % confidence interval)
        if replications > 1 {
            // (a warm-up as long as the run leaves each one nothing to count: refused, not R runs of
            // zeros summed up, their logs, which say so, not printed)
            if given.warmup >= stop - start {
                return Err(format!("--warmup {}: as long as the run ({} s) or longer: no statistics to sum up", given.warmup, stop - start));
            }
            let first = given.seed.unwrap_or(1);
            let mut runs = vec![];
            for k in 0..replications as u64 {
                let mut g = given.clone();
                let seed = first.wrapping_add(k);
                g.seed = Some(seed);
                let (id, _, _, stopped) = modelica::run_to_end_given(&items, dir, &libs, &g)?;
                // (a run without a material flow has nothing to sum up: refused, not R runs of nothing;
                // one that stopped before its side ended, none of its own: its error said, the others kept)
                let flow = match (modelica::flow_stats(id), &stopped) {
                    (Some(f), _) => f,
                    (None, Some(_)) => serde_json::Value::Null,
                    (None, None) => return Err("--replications: the diagram has no material flow (a WorkpieceSource at its top level): no statistics to sum up".into()),
                };
                let mut r = serde_json::json!({ "seed": seed, "flow": flow });
                if let Some(v) = modelica::requirement_verdicts(id) {
                    r["requirements"] = serde_json::to_value(v).unwrap_or_default();
                }
                if let Some(e) = stopped {
                    r["error"] = e.into();
                }
                runs.push(r);
            }
            // (summed up of the runs that got to their end; one that stopped before is said, and the
            // exit code says so, as a single run's)
            let flows: Vec<serde_json::Value> = runs.iter().filter(|r| r["error"].is_null()).filter_map(|r| r["flow"].as_object().map(|_| r["flow"].clone())).collect();
            let failed: Vec<String> = runs.iter().filter_map(|r| r["error"].as_str().map(|e| format!("seed {}: {e}", r["seed"]))).collect();
            let mut out = serde_json::json!({ "replications": replications, "runs": runs, "summary": modelica::replications_summary(&flows) });
            if !failed.is_empty() {
                out["error"] = failed.join("\n").into();
            }
            return Ok(out);
        }
        mo_run_values(&items, dir, &libs, &given, samples, every, at, &rest, flags.iter().any(|f| f == "--signals"), flags.iter().any(|f| f == "--digest"))
    })();
    match got {
        Ok(v) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            // (--mo-prove: those proven trivially, and the PLC that does nothing, said)
            if mode == "--mo-prove" {
                for r in v["requirements"].as_array().into_iter().flatten() {
                    if let Some(t) = r["trivially"].as_str() {
                        eprintln!("requirement {} proven, trivially: {t}", r["inst"].as_str().unwrap_or(""));
                    }
                    if let Some(t) = r["unexercised"].as_str() {
                        eprintln!("requirement {} proven, what it is about not reached: {t}", r["inst"].as_str().unwrap_or(""));
                    }
                }
                let d = &v["do_nothing"];
                if let Some(held) = d["held"].as_array().filter(|h| !h.is_empty()) {
                    let held: Vec<&str> = held.iter().filter_map(|h| h.as_str()).collect();
                    match d["rejected_by"].as_array().filter(|r| !r.is_empty()) {
                        Some(by) => eprintln!("a PLC that does nothing ({} held at 0): rejected by {}", held.join(", "), by.iter().map(|b| format!("{} at {} s", b["inst"].as_str().unwrap_or(""), b["at"])).collect::<Vec<_>>().join(", ")),
                        None => {
                            let unchecked: Vec<&str> = d["unchecked"].as_array().into_iter().flatten().filter_map(|u| u.as_str()).collect();
                            let runs = if d["runs"] == 1 { "in its run".to_string() } else { format!("in {} runs with the inputs free", d["runs"]) };
                            match unchecked.is_empty() {
                                true => eprintln!("a PLC that does nothing ({} held at 0): meets every requirement {runs}; none asks the plant to do anything", held.join(", ")),
                                false => eprintln!("a PLC that does nothing ({} held at 0): meets every requirement checked {runs}; not checked: {}", held.join(", "), unchecked.join(", ")),
                            }
                        }
                    }
                }
            }
            match v.get("error").and_then(|e| e.as_str()) {
                Some(e) => {
                    eprintln!("{e}");
                    1
                }
                // (--mo-prove: 1 where a requirement is not proven)
                None if mode == "--mo-prove" && v["proven"] == false => {
                    for r in v["requirements"].as_array().into_iter().flatten().filter(|r| r["verdict"] != "proven" && r["verdict"] != "assumed") {
                        eprintln!("requirement {} {}{}", r["inst"].as_str().unwrap_or(""), r["verdict"].as_str().unwrap_or(""), r["detail"].as_str().map(|d| format!(": {d}")).unwrap_or_default());
                        // (its counterexample: the input changes, and whether a run of the simulator confirms it)
                        if let Some(c) = r.get("counterexample") {
                            let n = |v: &serde_json::Value| v.as_f64().map(|x| (x * 1e6).round() / 1e6).map_or_else(|| v.to_string(), |x| if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") });
                            let changes: Vec<String> = c["changes"].as_array().into_iter().flatten().map(|ch| format!("{} s {} {}", n(&ch["at"]), ch["input"].as_str().unwrap_or(""), n(&ch["value"]))).collect();
                            let run = &c["run"];
                            let said = match (run["confirmed"].as_bool(), run["error"].as_str()) {
                                (_, Some(e)) => format!("not run: {e}"),
                                (Some(true), _) => format!("confirmed by a run, violated at {} s", n(&run["at"])),
                                _ => format!("a run of the simulator with them: {} {}", run["verdict"].as_str().unwrap_or(""), run["detail"].as_str().unwrap_or("")),
                            };
                            eprintln!("  counterexample, from the start{}: {} ({said})", if changes.is_empty() { "" } else { " with" }, if changes.is_empty() { "the inputs as they are".to_string() } else { changes.join(", ") });
                        }
                    }
                    1
                }
                // (--verify: 1 where a requirement is violated, or where there is none to verify)
                None if flags.iter().any(|f| f == "--verify") => {
                    let runs = v["runs"].as_array().map_or(vec![&v], |r| r.iter().collect());
                    let all: Vec<&serde_json::Value> = runs.iter().filter_map(|r| r["requirements"].as_array()).flatten().collect();
                    // (an assumption not met fails it too: the run outside the claim, no check of the requirements;
                    // one of assumptions alone has nothing to verify)
                    let violated: Vec<String> = all.iter().filter(|r| r["verdict"] == "violated" || r["verdict"] == "not met").map(|r| if r["verdict"] == "not met" {
                        format!("assumption {} not met at {} s: the run is outside what the requirements are claimed for", r["inst"].as_str().unwrap_or(""), r["at"].as_f64().unwrap_or(f64::NAN))
                    } else {
                        format!("requirement {} violated at {} s: {}", r["inst"].as_str().unwrap_or(""), r["at"].as_f64().unwrap_or(f64::NAN), r["detail"].as_str().unwrap_or(""))
                    }).collect();
                    match (all.iter().all(|r| r["kind"] == "Assumption"), violated.is_empty()) {
                        (true, _) => {
                            eprintln!("--verify: the model has no requirement blocks (Fabelica.Automation.Requirements)");
                            1
                        }
                        (_, false) => {
                            eprintln!("{}", violated.join("\n"));
                            1
                        }
                        _ => 0,
                    }
                }
                None => 0,
            }
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// A menu item chosen: New and Quit here, the rest for the focused window.
fn on_menu(app: &tauri::AppHandle, id: &str) {
    use tauri::Emitter;
    match id {
        "quit" => quit_all(app),
        "new" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { open_window(&app, vec![]) });
        }
        id => {
            // (Close in a document's window of its own, its 3D view, its plot, its linear analysis: that
            // window, not the document, which `focused` takes it for)
            if id == "close" {
                use tauri::Manager;
                if let Some(w) = app.webview_windows().into_values().find(|w| w.is_focused().unwrap_or(false) && child_of(w.label()).is_some()) {
                    let _ = w.close();
                    return;
                }
            }
            // (the menu's command to the window in front: a plot's to its document; the 3D view's window of its
            // own takes it, its properties' fields their keys, and passes the rest to its document)
            if let Some(label) = focused_window(app).map(|l| l.strip_prefix("plot-").map(str::to_string).unwrap_or(l)) {
                let _ = app.emit_to(tauri::EventTarget::webview_window(label), "menu", id);
            }
        }
    }
}

// ---------------------------------------------------------------- documentation screenshots

// Dev builds only (scripts/docs-shots.sh): NOMOSPICE_SCENES=<name> plays docs/scenes/<name>.js in the
// first window (see src/scenes.ts), or an absolute path without .js another site's scene; each shot a
// picture of the window in NOMOSPICE_SHOTS (that site's img folder).

/// The scene to play and its work folder (NOMOSPICE_SCENE_WORK: where it saves files); none outside
/// a dev build's first window.
#[tauri::command]
fn scene(window: tauri::Window) -> Option<(String, String)> {
    // (the main window's 3D view in a window of its own too: a scene's part for it, `<name>.3d.js`, plays there)
    let name = std::env::var("NOMOSPICE_SCENES").ok().filter(|_| cfg!(debug_assertions) && (window.label() == "main" || window.label() == "view3d-main"))?;
    let work = std::env::var("NOMOSPICE_SCENE_WORK").unwrap_or_else(|_| std::env::temp_dir().join("nomospice-scenes").to_string_lossy().into_owned());
    let _ = std::fs::create_dir_all(&work);
    Some((name, work))
}

/// The window as `<NOMOSPICE_SHOTS>/<name>.png`, 1600 px wide (`label`: another one, a window the
/// scene opened; `crop`: a part of its page alone). (Sync: on the main thread, where AppKit wants the
/// window asked.)
#[tauri::command]
fn scene_shot(app: tauri::AppHandle, window: tauri::WebviewWindow, name: String, label: Option<String>, crop: Option<[f64; 6]>) -> Result<(), String> {
    if !cfg!(debug_assertions) {
        return Err("dev builds only".into());
    }
    let window = match label {
        Some(l) => tauri::Manager::get_webview_window(&app, &l).ok_or(format!("no window {l}"))?,
        None => window,
    };
    #[cfg(target_os = "macos")]
    {
        let dir = std::env::var("NOMOSPICE_SHOTS").map_err(|_| "NOMOSPICE_SHOTS is not set".to_string())?;
        let file = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
        let ns = window.ns_window().map_err(|e| e.to_string())? as *mut objc2::runtime::AnyObject;
        let number: isize = unsafe { objc2::msg_send![ns, windowNumber] };
        // (-o: no shadow, -x: no sound; the window alone, whatever lies over it)
        let sips = |args: &[String]| std::process::Command::new("sips").args(args).arg(&file).stdout(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        let mut ok = std::process::Command::new("screencapture").arg("-o").arg("-x").arg(format!("-l{number}")).arg(&file).status().map_err(|e| e.to_string())?.success();
        // (`crop`: a part of the page, x y width height in its points, and the page's width and height;
        // at most 1600 pixels wide or high; the whole window 1600 wide)
        ok = ok && match crop {
            Some([x, y, w, h, pw, ph]) => {
                let s = window.scale_factor().map_err(|e| e.to_string())?;
                // (the page below the title bar, as the page says it is high: the picture's height less
                // the page's, its width alike; the window's own size counts the title bar in)
                let got = std::process::Command::new("sips").args(["-g", "pixelWidth", "-g", "pixelHeight"]).arg(&file).output().map_err(|e| e.to_string())?;
                let dim = |k: &str| String::from_utf8_lossy(&got.stdout).lines().find_map(|l| l.trim().strip_prefix(k).and_then(|v| v.trim().parse::<f64>().ok()));
                let (dx, dy) = ((dim("pixelWidth:").unwrap_or(0.0) - pw * s) / 2.0, dim("pixelHeight:").unwrap_or(0.0) - ph * s);
                let px = |v: f64| format!("{}", v.round().max(0.0) as i64);
                sips(&["-c".into(), px(h * s), px(w * s), "--cropOffset".into(), px(y * s + dy), px(x * s + dx)]) && sips(&["-Z".into(), "1600".into()])
            }
            None => sips(&["--resampleWidth".into(), "1600".into()]),
        };
        if !ok {
            let _ = std::fs::remove_file(&file); // (no half-made picture left for the docs)
            return Err(format!("{}: not captured", file.display()));
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, name);
        Err("screenshots are taken on macOS".into())
    }
}

/// A scene's failure, for scripts/docs-shots.sh to show (the app's stderr).
#[tauri::command]
fn scene_log(message: String) {
    eprintln!("scene: {message}");
}

/// The scene played: the app ends, with 1 if the scene failed (scripts/docs-shots.sh stops there).
#[tauri::command]
fn scene_done(app: tauri::AppHandle, failed: bool) {
    if cfg!(debug_assertions) {
        app.exit(i32::from(failed));
    }
}

/// Tauri's app_config_dir without a running app (for `--mcp`).
fn config_dir() -> Option<std::path::PathBuf> {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?);
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(Into::into).unwrap_or(home.join("AppData/Roaming"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(Into::into).unwrap_or(home.join(".config"))
    };
    Some(base.join("de.fabelica.app"))
}

/// The folders of fabelica's data as nomosim, `de.nomosim.app` (its settings, its libraries, the
/// webview's storage, its caches), moved to fabelica's, `de.fabelica.app`, where fabelica has none
/// yet: its first start after the update. One that cannot be moved is left, fabelica starts afresh.
fn migrate_nomosim_data() {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default());
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let bases: Vec<std::path::PathBuf> = if cfg!(target_os = "macos") {
        ["Application Support", "Caches", "WebKit"].iter().map(|d| home.join("Library").join(d)).collect()
    } else if cfg!(windows) {
        [env("APPDATA"), env("LOCALAPPDATA")].into_iter().flatten().collect()
    } else {
        [env("XDG_DATA_HOME").unwrap_or(home.join(".local/share")), env("XDG_CONFIG_HOME").unwrap_or(home.join(".config")), env("XDG_CACHE_HOME").unwrap_or(home.join(".cache"))].into()
    };
    for base in bases {
        let (old, new) = (base.join("de.nomosim.app"), base.join("de.fabelica.app"));
        if old.is_dir() && !new.exists() {
            _ = std::fs::rename(&old, &new);
        }
    }
}

/// fabelica updated from nomosim on macOS: the update replaced its bundle's contents in place, the
/// bundle still named nomosim.app. Renamed fabelica.app (where there is none beside it) and started
/// from there, this process gone; one that cannot be renamed runs as it is.
#[cfg(target_os = "macos")]
fn rename_nomosim_bundle() {
    // (…/nomosim.app/Contents/MacOS/fabelica)
    let Some(bundle) = std::env::current_exe().ok().and_then(|e| e.ancestors().nth(3).map(|p| p.to_path_buf())) else { return };
    if bundle.file_name().is_none_or(|n| n != "nomosim.app") {
        return;
    }
    let to = bundle.with_file_name("fabelica.app");
    if to.exists() || std::fs::rename(&bundle, &to).is_err() {
        return;
    }
    if std::process::Command::new("open").arg("-n").arg(&to).arg("--args").args(std::env::args().skip(1)).spawn().is_ok() {
        std::process::exit(0);
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    rename_nomosim_bundle();
    // a panic fails only its command; no console on Windows, so keep it for bug reports
    let log = config_dir().map(|d| d.join("panic.log"));
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(p) = &log {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                use std::io::Write;
                let _ = writeln!(f, "fabelica {}: {info}", env!("CARGO_PKG_VERSION"));
            }
        }
        default_hook(info);
    }));
    let started_in = std::env::current_dir().unwrap_or_default();
    let args = std::env::args().skip(1).map(|a| std::fs::canonicalize(&a).map_or(a, |p| p.display().to_string()));
    ARGS.set(args.collect()).ok();
    // (a library store named from where fabelica was started, `FABELICA_LIBRARIES=libs`: there, as
    // `--lib DIR` is, not in the home folder gone to below)
    if let Some(d) = std::env::var_os("FABELICA_LIBRARIES").or_else(|| std::env::var_os("NOMOSIM_LIBRARIES")).map(std::path::PathBuf::from).filter(|d| d.is_relative() && !d.as_os_str().is_empty()) {
        std::env::set_var("FABELICA_LIBRARIES", started_in.join(d));
    }
    // (the data of the days fabelica was named nomosim: moved to its folders now, before anything reads them)
    migrate_nomosim_data();
    // ngspice reads `.spiceinit` from the working directory on init; a folder you merely opened a
    // project from must not be able to inject commands. (ngSpice_nospiceinit() segfaults in ngspice-47.)
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let _ = std::env::set_current_dir(home);
    }
    // a terminal's question, not a file to open: answered without a window
    let ask = std::env::args().nth(1).filter(|a| ["--version", "-V", "--help", "-h"].contains(&a.as_str()));
    if let Some(a) = ask {
        // (a Windows release build has no console of its own: the one it was started from, unless
        // its output goes to a file or pipe)
        #[cfg(windows)]
        unsafe {
            extern "system" { fn AttachConsole(pid: u32) -> i32; fn GetStdHandle(n: u32) -> isize; }
            if matches!(GetStdHandle(-11i32 as u32), 0 | -1) { AttachConsole(u32::MAX); } // STD_OUTPUT_HANDLE, ATTACH_PARENT_PROCESS
        }
        use std::io::Write as _;
        const USAGE: &str = "\nusage: fabelica [file] [--run]  open a schematic or diagram (and run it)\n       fabelica --mcp           MCP server on standard input and output\n       fabelica --mo-run MODEL.mo [--lib DIR]... [--set NAME=EXPR]... [--param NAME=VALUE]... [--seed N] [--warmup T] [--replications R] [--at T,T...|--every DT|--samples N] [EXPR...|--signals] [--digest] [--verify]\n       fabelica --mo-prove MODEL.mo [--lib DIR]... [--range NAME=LO..HI]... [--const NAME=LO..HI]... [--free NAME]... [--param NAME=VALUE]... [--until T] [--induct [--llm CMD|openrouter:MODEL|kiconnect:MODEL]]   its requirements proven over its sampled run (--induct: for all time; --induct --until T: the run to T, then for all time from there; --llm: a language model proposes invariants)\n       fabelica --mo-test TESTS.json [--lib DIR]...   a test file's cases, each passed or not, with points\n       fabelica --mo-check MODEL.mo [--lib DIR]...    its check as the window's: counts and problems\n       fabelica --mo-structure MODEL.mo [--lib DIR]...   its structure as translated: states, BLT blocks, algebraic loops\n       fabelica --mo-lin MODEL.mo [--lib DIR]... [--in NAME]... [--out NAME]... [--trim] [--from-run] [--full]\n       fabelica --mo-export MODEL.mo --to c|c64|st|plcopen|mpy [--cycle S] [--into DIR] [--cc ARM-GCC] [--lib DIR]...\n       fabelica --mo-export MODEL.mo --to mtp [--endpoint URL] [--namespace URI] [--ids '{instance}.{attribute}'] [--into DIR]\n       fabelica --mo-export MODEL.mo --to batchml [--into DIR]   its recipe (ServiceSteps) as BatchML\n       fabelica --mo-export MODEL.mo --to fmu --fmi 2|3 [--cc CC] [--into DIR]   an FMU, its binary for this computer\n       fabelica --mo-export MODEL.mo --to fmu --fmi 3 --embedded --cycle S [--single] [--vectors IN.csv] [--cc CC] [--into DIR]   for a target that links it statically\n       fabelica --mo-serve MODEL.mo [--port 4840] [--pace 1] [--lib DIR]...\n       fabelica --mo-text MODEL.mo [--lib DIR]... [--unforced]\n       fabelica --mo-learn MODEL.mo [--lib DIR]... [--write]\n       fabelica --shape-export FILE.scad --to OUT.step|OUT.stl [-D NAME=VALUE]...\n       fabelica --lib-install OWNER/REPO[@VERSION]   a Modelica library of GitHub's, for --lib github:OWNER/REPO@VERSION\n       fabelica --apc PLANT.apc\n       fabelica -V | --version\n       fabelica -h | --help\n(the manual: Reference > Command line and MCP)";
        // (a reader gone already: nothing to say, no panic)
        let _ = writeln!(std::io::stdout(), "fabelica {}{}", env!("CARGO_PKG_VERSION"), if matches!(a.as_str(), "--help" | "-h") { USAGE } else { "" });
        return;
    }
    if std::env::args().any(|a| a == "--curve") {
        // a model's curves for the component library (curves.rs): its request on stdin, JSON out,
        // in a process of its own so the app's ngspice and its results stay as they are
        use std::io::Read;
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        match serde_json::from_str::<curves::Request>(&input).map_err(|e| e.to_string()).and_then(|r| curves::run(&r)) {
            Ok(c) => println!("{}", serde_json::to_string(&c).unwrap_or_default()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if std::env::args().any(|a| a == "--mo-preview") {
        // a class's preview for the component library (modelica.rs): its request on stdin, its
        // curves (or why not) as JSON out, the run in a process of its own
        use std::io::Read;
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        let got = serde_json::from_str::<PreviewRequest>(&input).map_err(|e| e.to_string()).and_then(|r| {
            modelica::set_msl_dir(r.msl);
            modelica::run_preview(&r.spec, r.dir.as_deref().map(std::path::Path::new), &r.libs)
        });
        println!("{}", serde_json::to_string(&got).unwrap_or_default());
        return;
    }
    if std::env::args().any(|a| a == "--mo-prove-child") {
        // the Requirements tab's proof (mo_prove): its request a line on stdin, its result as JSON out,
        // its steps on standard error, in a process of its own the window can kill; its stdin closed
        // (the app quit, or gone), it ends
        use std::io::{BufRead, Read};
        let mut input = String::new();
        let mut stdin = std::io::stdin().lock();
        let _ = stdin.read_line(&mut input);
        drop(stdin);
        std::thread::spawn(|| {
            let mut b = [0u8; 64];
            while std::io::stdin().read(&mut b).is_ok_and(|n| n > 0) {}
            // (with what it started, a language model's command: its group's, it the leader)
            // ponytail: on Windows such a command goes on to its end
            // (only as the leader mo_prove made it: started otherwise, its group is its caller's too)
            #[cfg(unix)]
            unsafe {
                if libc::getpgrp() == libc::getpid() {
                    libc::kill(0, libc::SIGKILL);
                }
            }
            std::process::exit(2);
        });
        modelica::PROVE_TELL.store(true, std::sync::atomic::Ordering::Relaxed);
        let got = serde_json::from_str::<ProveRequest>(&input).map_err(|e| e.to_string()).and_then(|r| {
            modelica::set_msl_dir(r.msl);
            modelica::prove_json(&r.items, r.dir.as_deref().map(std::path::Path::new), &r.libs, &r.ask).map(|(mut v, all)| {
                v["proven"] = all.into();
                v
            })
        });
        println!("{}", serde_json::to_string(&got).unwrap_or_default());
        return;
    }
    // (the APC process: beside its PLC until stopped)
    if let Some(k) = std::env::args().position(|a| a == "--apc") {
        let Some(file) = std::env::args().nth(k + 1) else {
            eprintln!("usage: fabelica --apc FILE.apc");
            std::process::exit(2)
        };
        if let Err(e) = apc::run(&started_in.join(file)) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    // VS Code made ready to debug an MCU block's program (`fabelica --mcu-vscode Block.mcu.json`)
    if let Some(k) = std::env::args().position(|a| a == "--mcu-vscode") {
        match std::env::args().nth(k + 1).ok_or("usage: fabelica --mcu-vscode <Class>.mcu.json".to_string()).and_then(|f| modelica::setup_vscode(std::path::Path::new(&f))) {
            Ok(done) => println!("{done}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(k) = std::env::args().position(|a| a == "--lib-install") {
        // a library of GitHub's installed for `--lib github:owner/repo@version` and the app's projects
        let got = tauri::async_runtime::block_on(async {
            let g = modelica::github_entry_for(&std::env::args().nth(k + 1).ok_or("usage: fabelica --lib-install OWNER/REPO[@VERSION]")?).await?;
            let dir = modelica::github_install(&modelica::library_store(), &g).await?;
            // (read once as the compiler reads it: a library that is installed and does not read is said now)
            Ok::<_, String>(serde_json::json!({ "entry": g.entry(), "folder": dir, "packages": modelica::packages_in(&dir), "problems": modelica::library_problems(&dir) }))
        });
        match got {
            Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(mode) = std::env::args().find(|a| a == "--mo-run" || a == "--mo-prove" || a == "--mo-lin" || a == "--mo-export" || a == "--mo-text" || a == "--mo-learn" || a == "--mo-serve" || a == "--mo-test" || a == "--mo-check" || a == "--mo-structure") {
        std::process::exit(mo_cli(&mode, &started_in));
    }
    if std::env::args().any(|a| a == "--shape-export") {
        std::process::exit(shape_cli(&started_in));
    }
    if std::env::args().any(|a| a == "--mcp") {
        // MCP server on stdio instead of the GUI (same libraries as the app, its MSL)
        use_bundled_msl();
        if let Some(list) = config_dir().and_then(|d| std::fs::read(d.join("libraries.json")).ok()).and_then(|b| serde_json::from_slice::<Vec<library::Source>>(&b).ok()) {
            library::set_sources(list);
        }
        return mcp::serve(started_in);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Lib(Mutex::new(Library::builtin())))
        // updates from the GitHub releases (latest.json, signed with the key in ~/.tauri; see scripts/publish-release.sh)
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![symbols, examples, example, example_dir, learn_train, learn_stop, path_exists, open_asc, save_asc, block_symbol, export_svg, export_bytes, export_raw, netlist, simulate, root_locus, cancel_locus, folder_symbols, trace, run_id, halt, cli_args, recovery_save, recovery_take, recovery_count, recovery_resolve, recovery_clear,
            new_window, plot_window, linear_window, window_count, doc_path, doc_window, quit_answer, quit_waiting, unsaved_windows, scene, scene_shot, scene_log, scene_done, opcua_browse, opcua_browse_end, profinet_browse, mo_experiment, mo_set_experiment, mo_set_solver, mo_rename,
            mo_unwithin, mo_text, mo_parse, mo_check, mo_check_model, mo_quick_check, mo_lint, mo_picture, mo_format, mo_names, mo_members, mo_origin, mo_copy_fabelica_lib, mo_force, mo_graphic, mo_icon, mo_set_icon, mo_subsystem, mo_export_code, mo_export_mtp, mo_export_batchml, mo_export_fmu, mo_classes, mo_examples, mo_snapshot, project_read, project_update, mo_values, mo_pick, mo_displays, mo_adopt_chips, mo_convert_nomosim, mo_step, mo_range, mo_shape_file, mo_scad_look, mo_shape_export, mo_class_file, mo_inherited, layout_boxes, simulate_mo, mo_set, mo_pace, mo_pause, mo_stop,
            library_sources, library_set_sources, library_search, library_groups, library_list, library_text, model_curve, mo_preview, mo_linearize, mo_linear_mpc, mo_state_feedback, mo_make_look, mo_read_looks, open_look, mo_look_preview, mo_doc_preview, view3d_window, ident_csv, ident_run_data, ident_save_csv, ident_signals, ident_fit, ident_stop, mo_test, mo_prove, mo_prove_stop, llm_state, llm_set, mo_requirements, tests_add, apc_read, apc_write, apc_start, apc_stop, apc_log, library_unpack_microcap, open_manual, example_page, open_source, mcu_config, mcu_set_config, mcu_new, mcu_setup_vscode, cc_state, cc_set, cc_check, cc_download, mo_workpieces, mo_workpiece_looks,
            git_status, git_log, git_show, git_commit, git_init, menu_kind, mo_libraries, mo_library_versions, mo_library_install, mo_library_uninstall, mo_user_libraries, mo_project_libraries, mo_set_uses])
        .setup(|app| {
            // the MSL the app brings (bundled beside it; a dev build's is the source tree's), parsed
            // when a diagram first needs it (a schematic's user never pays for it)
            if let Some(dir) = app.path().resource_dir().ok().map(|d| d.join("msl")).filter(|d| d.join("Complex.mo").is_file()) {
                modelica::set_msl_dir(dir);
            }
            use tauri::Manager;
            if let Ok(dir) = app.path().app_cache_dir() {
                ngspice::set_scratch_dir(dir.clone());
                modelica::set_library_dir(dir.clone());
                // (earlier versions downloaded the Micro-Cap CD archive and unpacked it here: not needed any more)
                std::thread::spawn(move || {
                    let _ = std::fs::remove_file(dir.join("mc12cd.zip"));
                    let _ = std::fs::remove_file(dir.join("mc12cd.zip.part"));
                    let _ = std::fs::remove_dir_all(dir.join("mc12-unpack"));
                });
            }
            // (the compiler's cache of one file per library file, thousands of them, 100 MB a
            // version: a library is one bundle file now, source-roots/bundles beside it)
            if let Ok(dir) = app.path().cache_dir() {
                std::thread::spawn(move || {
                    let _ = std::fs::remove_dir_all(dir.join(if cfg!(windows) { "Rumoca" } else { "rumoca" }).join("source-roots").join("parsed-files"));
                });
            }
            if let Ok(dir) = app.path().app_data_dir() {
                opcua::set_pki_dir(dir.join("pki"));
            }
            // saved library sources (else: detected ones); warm the index in the background
            if let Some(list) = library_config(app.handle()).ok().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<Vec<library::Source>>(&b).ok()) {
                library::set_sources(list);
            }
            std::thread::spawn(|| drop(library::index()));
            app.set_menu(build_menu(app.handle(), "schematic")?)?;
            #[cfg(target_os = "macos")]
            drop(MENU_SHOWN.lock().map(|mut m| *m = "schematic".into()));
            // (a scene: one window size for every screenshot)
            if cfg!(debug_assertions) && std::env::var_os("NOMOSPICE_SCENES").is_some() {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.set_size(tauri::LogicalSize::new(1280.0, 800.0));
                }
            }
            Ok(())
        })
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Focused(true) => {
                drop(LAST_FOCUSED.lock().map(|mut l| *l = window.label().to_string()));
                // (macOS: the one menu bar is of the window in front)
                #[cfg(target_os = "macos")]
                show_menu(tauri::Manager::app_handle(window), window.label());
            }
            tauri::WindowEvent::Destroyed => forget_window(tauri::Manager::app_handle(window), window.label()),
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while running fabelica")
        // (an APC process started from a window ends with fabelica)
        // (what runs beside the app ends with it: the APC process, the MCU blocks' emulators)
        .run(|_, e| if let tauri::RunEvent::Exit = e { apc_stop(); modelica::kill_chips(None) });
}

#[cfg(all(test, unix))]
mod tests {
    /// A traceback's link to VS Code for a Mac's path, a Windows drive's and a Windows share's
    /// (its server kept), as `canonicalize` gives them; spaces and umlauts percent-encoded.
    #[test]
    fn a_source_link_names_the_file_vs_code_opens() {
        assert_eq!(super::vscode_url("/Users/me/Kurs A/regler.py", 12), "vscode://file/Users/me/Kurs%20A/regler.py:12");
        assert_eq!(super::vscode_url(r"\\?\C:\Kurs\Übung\pid.py", 5), "vscode://file/C:/Kurs/%C3%9Cbung/pid.py:5");
        assert_eq!(super::vscode_url(r"\\?\UNC\server\share\kurs\regler.py", 3), "vscode://file//server/share/kurs/regler.py:3");
    }

    /// A project's settings changed under their lock; a change that is refused writes nothing.
    #[test]
    fn a_refused_project_change_leaves_the_file_as_it_is() {
        let dir = std::env::temp_dir().join(format!("fabelica-project-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("fabelica.json");
        super::project_change(&dir, |mut p| { p.insert("libraries".into(), serde_json::json!(["/a"])); p }).unwrap();
        let was = std::fs::read_to_string(&file).unwrap();
        assert!(was.contains("/a"));
        // (as written by hand, not as fabelica would write it: a refusal does not rewrite it)
        std::fs::write(&file, "{ \"libraries\": [\"/a\"],   \"mine\": 1 }").unwrap();
        let refused = super::project_change_if(&dir, |_| Err("no".into()));
        assert_eq!(refused, Err("no".to_string()));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ \"libraries\": [\"/a\"],   \"mine\": 1 }");
        // (a change that goes through keeps what it does not know)
        super::project_change_if(&dir, |mut p| { p.insert("libraries".into(), serde_json::json!(["/b"])); Ok(p) }).unwrap();
        let now = std::fs::read_to_string(&file).unwrap();
        assert!(now.contains("/b") && now.contains("\"mine\": 1") && !now.contains("/a"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_uri_component_is_decoded() {
        assert_eq!(super::uri_decoded("/Users/m%C3%BCller/a%20b%25.mp4"), "/Users/müller/a b%.mp4");
        assert_eq!(super::uri_decoded("100%"), "100%");
    }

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

    #[test]
    fn atomic_save_keeps_file_identity() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("nomospice-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.asc");
        std::fs::write(&f, "old").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o664)).unwrap();
        let link = dir.join("link.asc");
        let _ = std::os::unix::fs::symlink(&f, &link);
        #[cfg(target_os = "macos")]
        assert!(std::process::Command::new("/usr/bin/xattr").args(["-w", "user.nomospice", "tag"]).arg(&f).status().unwrap().success());
        super::write_atomic(&link, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new");
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "link replaced");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o664);
        #[cfg(target_os = "macos")]
        assert!(std::process::Command::new("/usr/bin/xattr").args(["-p", "user.nomospice"]).arg(&f).output().unwrap().status.success(), "xattr lost");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "temp file left behind");
        std::fs::remove_dir_all(dir).ok();
    }
}

#[cfg(test)]
mod project_tests {
    /// One part of a project's settings changed: the other diagrams' snapshots and the other parts
    /// stay, an emptied entry goes, a password never stays.
    #[test]
    fn project_parts_merge() {
        use serde_json::json;
        let p = json!({"coupling": {"mode": "client", "password": "x"}, "snapshots": {"A.mo": [1]}, "other": 1}).as_object().cloned().unwrap();
        let p = super::project_merge(p, "snapshots".into(), json!([2]), Some("B.mo".into()));
        assert_eq!(serde_json::Value::Object(p.clone()), json!({"coupling": {"mode": "client"}, "snapshots": {"A.mo": [1], "B.mo": [2]}, "other": 1}));
        let p = super::project_merge(p, "snapshots".into(), json!([]), Some("A.mo".into()));
        assert_eq!(p["snapshots"], json!({"B.mo": [2]}));
        assert_eq!(super::project_merge(p, "libraries".into(), json!(["/l"]), None)["libraries"], json!(["/l"]));
    }

    /// The library's new MCU block: its .mcu.json a block of a Pico 2 with MicroPython and no pins,
    /// its program in a folder of its own; a name the folder has, refused, nothing overwritten.
    #[test]
    fn a_new_mcu_block_is_made_beside_the_diagram() {
        let dir = std::env::temp_dir().join(format!("fabelica-mcu-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Plant.mo"), "model Plant\nend Plant;\n").unwrap();
        let d = dir.to_string_lossy().into_owned();
        let path = super::mcu_make(&d, "Pico").unwrap();
        let cfg = crate::modelica::mcu_config(&path).unwrap();
        assert!(cfg["program"] == "pico/main.py" && cfg["board"] == "Pico 2" && cfg["in"] == serde_json::json!([]), "{cfg}");
        assert!(std::fs::read_to_string(dir.join("pico/main.py")).unwrap().contains("MCU block Pico (Pico.mcu.json)"));
        std::fs::write(dir.join("pico/main.py"), "# mine").unwrap();
        for (name, why) in [("Pico", "Pico.mcu.json"), ("Plant", "Plant.mo"), ("2x", "no MCU block's name")] {
            let e = super::mcu_make(&d, name).unwrap_err();
            assert!(e.contains(why), "{name}: {e}");
        }
        assert_eq!(std::fs::read_to_string(dir.join("pico/main.py")).unwrap(), "# mine");
        assert!(super::mcu_make(&d, "Pico2").is_ok() && dir.join("pico2/main.py").is_file());
        let _ = std::fs::remove_dir_all(&dir);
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
