//! The app's windows: opening them (documents, plots, linear analyses, 3D views), which document is
//! in which, the quit protocol that asks each about unsaved work, and the native menu bar.

use crate::{learn, modelica, ngspice};
use std::sync::Mutex;
use crate::cmd::docs::same_file;
use crate::cmd::looks::preview_slot;
use crate::cmd::mo_run::MO_OWNER;
use crate::cmd::spice::{Lib, sweep_gen};
use crate::cmd::verify::prove_turn;
use crate::recovery::{OWN, recovery_release};

pub(crate) static ARGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

// ---------------------------------------------------------------- windows: one document each

/// What a new window starts with (its `cli_args`): a file to open, `--restore`, `--new-symbol`.
pub(crate) static PENDING: Mutex<std::collections::BTreeMap<String, Vec<String>>> = Mutex::new(std::collections::BTreeMap::new());
/// The file each window has open (none: untitled), so a file is opened in one window only.
pub(crate) static DOCS: Mutex<std::collections::BTreeMap<String, String>> = Mutex::new(std::collections::BTreeMap::new());
pub(crate) static NEXT_WINDOW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
/// The window focused last (while a sheet or the About panel has the focus, it is still the one).
pub(crate) static LAST_FOCUSED: Mutex<String> = Mutex::new(String::new());

/// The first window: `nomospice file.asc [--run]` (paths made absolute at startup); another: what
/// it was opened for (asked once).
#[tauri::command]
pub(crate) fn cli_args(window: tauri::Window) -> Vec<String> {
    if window.label() == "main" {
        return ARGS.get().cloned().unwrap_or_default();
    }
    PENDING.lock().ok().and_then(|mut p| p.remove(window.label())).unwrap_or_default()
}

/// A new window (cascaded from the focused one), starting with `args`.
pub(crate) fn open_window(app: &tauri::AppHandle, args: Vec<String>) -> Result<(), String> {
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
pub(crate) async fn plot_window(app: tauri::AppHandle, window: tauri::WebviewWindow, title: String) -> Result<(), String> {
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
pub(crate) fn own_menu(app: &tauri::AppHandle, label: &str) {
    if cfg!(not(target_os = "macos")) {
        show_menu(app, label);
    }
}

/// The linear analysis of window `window` in a window of its own (room for its charts beside the
/// diagram); open already: brought forward. The document sends it its diagram and run.
#[tauri::command]
pub(crate) async fn linear_window(app: tauri::AppHandle, window: tauri::WebviewWindow, title: String) -> Result<(), String> {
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
pub(crate) async fn view3d_window(app: tauri::AppHandle, window: tauri::WebviewWindow, title: String) -> Result<(), String> {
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
pub(crate) async fn new_window(app: tauri::AppHandle, args: Vec<String>) -> Result<(), String> {
    open_window(&app, args)
}

#[tauri::command]
pub(crate) fn window_count(app: tauri::AppHandle) -> usize {
    use tauri::Manager;
    app.webview_windows().keys().filter(|l| child_of(l).is_none()).count() // (documents' windows, not their plots', linear analyses' or 3D views')
}

/// The window's document is now `path` (None: untitled, or not written yet).
#[tauri::command]
pub(crate) fn doc_path(window: tauri::Window, path: Option<String>) {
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
pub(crate) async fn doc_window(app: tauri::AppHandle, window: tauri::Window, path: String, focus: bool, claim: bool) -> Option<String> {
    // (comparing files may touch the disk, a slow share: off the main thread and the async workers)
    tauri::async_runtime::spawn_blocking(move || doc_window_now(&app, window.label(), path, focus, claim)).await.ok()?
}
pub(crate) fn doc_window_now(app: &tauri::AppHandle, own: &str, path: String, focus: bool, claim: bool) -> Option<String> {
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
pub(crate) static QUIT: Mutex<Option<(String, std::sync::mpsc::Sender<Option<(bool, bool)>>)>> = Mutex::new(None);
pub(crate) static QUITTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Quit cleared the recovery copies and ends the app: a mirror write still on its way is dropped.
pub(crate) static EXITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Which Quit it is (a window's "Don't Save" holds for its own Quit only).
pub(crate) static QUIT_NO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn quit_all(app: &tauri::AppHandle) {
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
pub(crate) async fn unsaved_windows() -> usize {
    tauri::async_runtime::spawn_blocking(|| OWN.lock().map_or(0, |held| held.values().filter(|(_, json)| json.exists()).count())).await.unwrap_or(0)
}

/// A window's answer to Quit: `ok`, go on (saved, or not to be kept), else stay; `asked`: the
/// user was asked (something changed since the last round).
#[tauri::command]
pub(crate) fn quit_answer(window: tauri::Window, ok: bool, asked: bool) {
    let Ok(mut q) = QUIT.lock() else { return };
    if q.as_ref().is_some_and(|(l, _)| l == window.label()) {
        let _ = q.take().unwrap().1.send(Some((ok, asked)));
    }
}

/// A window asked by Quit again while its question is still open: it is there, deciding.
#[tauri::command]
pub(crate) fn quit_waiting(window: tauri::Window) {
    if let Some((_, tx)) = QUIT.lock().ok().as_ref().and_then(|q| q.as_ref()).filter(|(l, _)| l == window.label()) {
        let _ = tx.send(None);
    }
}

/// The document in front: the focused window's (a plot's or a 3D view's window of its own: its
/// document's), else the one focused last's, else any; where a new window goes, whom Quit asks first,
/// the menu's state. The menu's commands go by `focused_window` (`on_menu`).
pub(crate) fn focused(app: &tauri::AppHandle) -> Option<String> {
    // (a document's plot or 3D view in a window of its own: the document's; its linear analysis's not,
    // which has fields of its own to undo, select all, paste in)
    focused_window(app).map(|l| ["plot-", "view3d-"].iter().find_map(|k| l.strip_prefix(k)).map(str::to_string).unwrap_or(l))
}

/// The window in front, as it is (its label); none open: the last one, else a document's.
pub(crate) fn focused_window(app: &tauri::AppHandle) -> Option<String> {
    use tauri::Manager;
    let ws = app.webview_windows();
    let last = LAST_FOCUSED.lock().map(|l| l.clone()).unwrap_or_default();
    ws.iter().find(|(_, w)| w.is_focused().unwrap_or(false)).map(|(l, _)| l.clone()).or_else(|| ws.contains_key(&last).then_some(last)).or_else(|| ws.keys().find(|l| child_of(l).is_none()).cloned())
}

/// A document's windows of its own (its plot, its linear analysis, its 3D view), by their labels' beginning.
pub(crate) const CHILDREN: [&str; 3] = ["plot-", "linear-", "view3d-"];

/// The document's window a window is a child of (`plot-main`: `main`); none for a document's own.
pub(crate) fn child_of(label: &str) -> Option<&str> {
    CHILDREN.iter().find_map(|k| label.strip_prefix(k))
}

/// A window closed: what it held goes.
pub(crate) fn forget_window(app: &tauri::AppHandle, label: &str) {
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
pub(crate) fn build_menu(app: &tauri::AppHandle, kind: &str) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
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
    // (⌘, : Settings, every setting in one window; the libraries of what the window holds its page)
    let settings = || it("libraries", "Settings…", Some("CmdOrCtrl+,"));
    let libraries = || if diagram { it("mo-libraries", "Modelica Libraries…", None) } else { it("spice-libraries", "Model Libraries…", None) };

    #[cfg(target_os = "macos")]
    let app_menu = sub("fabelica", vec![
        it("about", "About fabelica", None)?,
        it("check-updates", "Check for Updates…", None)?,
        sep()?,
        settings()?,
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

    let mut f: Items = vec![it("new", "New Window", Some("CmdOrCtrl+N"))?, it("new-schematic", "New SPICE Schematic", None)?];
    if !diagram {
        f.push(it("new-symbol", "New Symbol", None)?);
    }
    f.extend([it("open", "Open…", Some("CmdOrCtrl+O"))?, sep()?, it("close", "Close", Some("CmdOrCtrl+W"))?, it("save", "Save", Some("CmdOrCtrl+S"))?, it("save-as", "Save As…", Some("CmdOrCtrl+Shift+S"))?, sep()?]);
    if schematic {
        f.extend([it("block-symbol", "Create Block Symbol…", None)?, sep()?]);
    }
    f.extend([it("export", "Export…", None)?, it("export-svg", &format!("Export {doc} as SVG…"), None)?]);
    if !symbol {
        f.push(it("export-plot", "Export Plot as SVG…", None)?);
    }
    if schematic {
        f.push(it("export-raw", "Export Results as .raw…", None)?);
    }
    if diagram {
        f.extend([sep()?, it("export-c", "Export Code as C…", None)?, it("export-st", "Export Code as Structured Text…", None)?, it("export-plcopen", "Export Code as PLCopen XML…", None)?, it("export-mpy", "Export Code as MicroPython Module…", None)?, it("export-mtp", "Export MTP…", None)?, it("export-batchml", "Export BatchML…", None)?, it("export-fmu2", "Export FMU (FMI 2.0)…", None)?, it("export-fmu3", "Export FMU (FMI 3.0)…", None)?]);
    }
    if !cfg!(target_os = "macos") {
        f.extend([sep()?, settings()?, libraries()?, it("c-compiler", "C Compiler…", None)?, it("language-model", "Language Model…", None)?, sep()?, it("quit", "Exit", None)?]);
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
        r.extend([it("coupling", "Coupling (OPC UA, PROFINET, MQTT)…", None)?, it("snapshot", "Take a Snapshot", None)?, sep()?]);
    } else {
        r.extend([it("sim-command", "Edit Simulation Command…", None)?, it("live", "Live Mode: Re-run on Every Edit", None)?, sep()?]);
    }
    r.push(it("add-trace", "Add Trace…", None)?);
    let simulate = sub("Simulate", r)?;

    let mut v: Items = vec![it("palette", "Search Commands…", Some("CmdOrCtrl+Shift+P"))?, sep()?, it("fit", "Fit to Window", None)?, it("zoom-in", "Zoom In", Some("CmdOrCtrl+="))?, it("zoom-out", "Zoom Out", Some("CmdOrCtrl+-"))?, sep()?];
    v.push(it("view-diagram", doc, None)?);
    if !symbol {
        v.push(it("view-icon", if diagram { "Icon" } else { "Symbol" }, None)?);
    }
    v.extend([it("view-text", text, None)?, sep()?]);
    v.push(it("panel", "Bottom Panel", Some("CmdOrCtrl+L"))?);
    if diagram {
        v.extend([it("panel-problems", "Problems", None)?, it("panel-requirements", "Requirements", None)?, it("panel-tests", "Tests", None)?, it("panel-linear", "Linear Analysis", None)?, it("panel-ident", "Identification", None)?, it("panel-learn", "Learn", None)?, it("panel-apc", "APC", None)?]);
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
pub(crate) static MENU_KINDS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
#[cfg(target_os = "macos")]
pub(crate) static MENU_SHOWN: Mutex<String> = Mutex::new(String::new());

/// The menu bar for the window `label` (macOS: the one bar, of the focused window; elsewhere each
/// window's own): the items of what it holds.
pub(crate) fn show_menu(app: &tauri::AppHandle, label: &str) {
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
pub(crate) fn menu_kind(app: tauri::AppHandle, window: tauri::Window, kind: String) {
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

/// A menu item chosen: New and Quit here, the rest for the focused window.
pub(crate) fn on_menu(app: &tauri::AppHandle, id: &str) {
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
