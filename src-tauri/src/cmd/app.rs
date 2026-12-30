//! Commands of the app itself: the manual, the documentation scenes, where the settings are kept.

use crate::{library, manual, modelica, project, settings};
use crate::cmd::blocking;

/// The manual (docs/, built by MkDocs) in the browser, offline: a release brings it as
/// Resources/manual (scripts/macos-release.sh), a dev build reads the source tree's site/.
/// `page`: one of its pages (`how-to/learn-a-controller.html`), else its start.
#[tauri::command]
pub(crate) fn open_manual(app: tauri::AppHandle, page: Option<String>) -> Result<(), String> {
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

// ---------------------------------------------------------------- documentation screenshots

// Dev builds only (scripts/docs-shots.sh): NOMOSPICE_SCENES=<name> plays docs/scenes/<name>.js in the
// first window (see src/scenes.ts), or an absolute path without .js another site's scene; each shot a
// picture of the window in NOMOSPICE_SHOTS (that site's img folder).

/// The scene to play and its work folder (NOMOSPICE_SCENE_WORK: where it saves files); none outside
/// a dev build's first window.
#[tauri::command]
pub(crate) fn scene(window: tauri::Window) -> Option<(String, String)> {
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
pub(crate) fn scene_shot(app: tauri::AppHandle, window: tauri::WebviewWindow, name: String, label: Option<String>, crop: Option<[f64; 6]>) -> Result<(), String> {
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
pub(crate) fn scene_log(message: String) {
    eprintln!("scene: {message}");
}

/// The scene played: the app ends, with 1 if the scene failed (scripts/docs-shots.sh stops there).
#[tauri::command]
pub(crate) fn scene_done(app: tauri::AppHandle, failed: bool) {
    if cfg!(debug_assertions) {
        app.exit(i32::from(failed));
    }
}

/// Where the settings are kept and what they are now, for a Settings view: `{"settings": [...]}`, each
/// with its `key`, its `scope` ("app": the user's for every project, settings.rs; "project": the
/// project in `dir`'s, its fabelica.json, project.rs; none asked without `dir`), its `file` and its
/// `value`. The language model's API key is never in it (this session's only, in memory): its value
/// says where one comes from (llm_state).
#[tauri::command]
pub(crate) async fn settings_overview(app: tauri::AppHandle, dir: Option<String>) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let spice = settings::spice_sources_path(&app)?;
    blocking(move || {
        let store = modelica::library_store();
        let mut all = vec![
            json!({ "key": "cCompiler", "scope": "app", "file": settings::c_compiler_file(), "value": settings::c_compiler() }),
            json!({ "key": "modelicaLibraries", "scope": "app", "file": settings::user_libraries_file(&store), "value": modelica::user_entries_in(&store) }),
            json!({ "key": "languageModel", "scope": "app", "file": settings::llm_file(), "value": crate::cmd::verify::llm_state() }),
            json!({ "key": "spiceLibraries", "scope": "app", "file": spice, "value": library::sources() }),
        ];
        // (its parts that are settings; the snapshots, run states kept, are not)
        if let Some(dir) = dir.as_deref().map(std::path::Path::new) {
            let (file, p) = (project::file(dir), project::read(dir));
            for (key, value) in [("coupling", p.coupling), ("libraries", p.libraries.map(Into::into)), ("learn", p.learn), ("prove", p.prove)] {
                all.push(json!({ "key": key, "scope": "project", "file": file, "value": value }));
            }
        }
        json!({ "settings": all })
    })
    .await
}
