// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// (the compiler allocates much, on all cores: Windows' own heap makes it twice as slow)
#[cfg(windows)]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod cli;
mod cmd;
mod files;
mod project;
mod recovery;
mod windows;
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

use cmd::spice::Lib;
use schematic::Library;
use std::sync::Mutex;
use windows::{build_menu, forget_window, on_menu, ARGS, LAST_FOCUSED};
#[cfg(target_os = "macos")]
use windows::{show_menu, MENU_SHOWN};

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
    if cli::dispatch(&started_in) {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Lib(Mutex::new(Library::builtin())))
        // updates from the GitHub releases (latest.json, signed with the key in ~/.tauri; see scripts/publish-release.sh)
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            cmd::docs::examples, cmd::docs::example, cmd::docs::example_dir, cmd::docs::path_exists, cmd::docs::open_asc, cmd::docs::save_asc, cmd::docs::block_symbol, cmd::docs::export_svg, cmd::docs::export_bytes, cmd::docs::folder_symbols, cmd::docs::mo_convert_nomosim, cmd::docs::example_page,
            cmd::spice::symbols, cmd::spice::export_raw, cmd::spice::netlist, cmd::spice::simulate, cmd::spice::root_locus, cmd::spice::cancel_locus, cmd::spice::trace, cmd::spice::run_id, cmd::spice::halt,
            cmd::library::library_sources, cmd::library::library_set_sources, cmd::library::library_search, cmd::library::library_groups, cmd::library::library_list, cmd::library::library_text, cmd::library::model_curve, cmd::library::library_unpack_microcap,
            cmd::mo_edit::mo_experiment, cmd::mo_edit::mo_set_experiment, cmd::mo_edit::mo_set_solver, cmd::mo_edit::mo_rename, cmd::mo_edit::mo_text, cmd::mo_edit::mo_parse, cmd::mo_edit::mo_check, cmd::mo_edit::mo_check_model, cmd::mo_edit::mo_quick_check, cmd::mo_edit::mo_lint, cmd::mo_edit::mo_picture, cmd::mo_edit::mo_format, cmd::mo_edit::mo_names, cmd::mo_edit::mo_members, cmd::mo_edit::mo_origin, cmd::mo_edit::mo_copy_fabelica_lib, cmd::mo_edit::mo_graphic, cmd::mo_edit::mo_icon, cmd::mo_edit::mo_set_icon, cmd::mo_edit::mo_subsystem, cmd::mo_edit::mo_classes, cmd::mo_edit::mo_examples, cmd::mo_edit::mo_class_file, cmd::mo_edit::mo_inherited, cmd::mo_edit::layout_boxes, cmd::mo_edit::mo_preview,
            cmd::mo_run::opcua_browse, cmd::mo_run::opcua_browse_end, cmd::mo_run::profinet_browse, cmd::mo_run::mo_force, cmd::mo_run::mo_snapshot, cmd::mo_run::mo_values, cmd::mo_run::mo_pick, cmd::mo_run::mo_displays, cmd::mo_run::mo_step, cmd::mo_run::mo_range, cmd::mo_run::simulate_mo, cmd::mo_run::mo_set, cmd::mo_run::mo_pace, cmd::mo_run::mo_pause, cmd::mo_run::mo_stop, cmd::mo_run::mo_workpieces, cmd::mo_run::mo_workpiece_looks,
            cmd::libs::mo_libraries, cmd::libs::mo_library_versions, cmd::libs::mo_library_install, cmd::libs::mo_library_uninstall, cmd::libs::mo_user_libraries, cmd::libs::mo_project_libraries, cmd::libs::mo_set_uses,
            cmd::project::project_read, cmd::project::project_update, cmd::project::mo_adopt_chips,
            cmd::export::mo_export_code, cmd::export::mo_export_mtp, cmd::export::mo_export_batchml, cmd::export::mo_export_fmu, cmd::export::cc_state, cmd::export::cc_set, cmd::export::cc_check, cmd::export::cc_download,
            cmd::looks::mo_shape_file, cmd::looks::mo_scad_look, cmd::looks::mo_shape_export, cmd::looks::mo_make_look, cmd::looks::mo_read_looks, cmd::looks::open_look, cmd::looks::mo_look_preview, cmd::looks::mo_doc_preview,
            cmd::analysis::learn_train, cmd::analysis::learn_stop, cmd::analysis::mo_linearize, cmd::analysis::mo_linear_mpc, cmd::analysis::mo_state_feedback, cmd::analysis::ident_csv, cmd::analysis::ident_run_data, cmd::analysis::ident_save_csv, cmd::analysis::ident_signals, cmd::analysis::ident_fit, cmd::analysis::ident_stop, cmd::analysis::apc_read, cmd::analysis::apc_write, cmd::analysis::apc_start, cmd::analysis::apc_stop, cmd::analysis::apc_log,
            cmd::verify::mo_test, cmd::verify::mo_prove, cmd::verify::mo_prove_stop, cmd::verify::llm_state, cmd::verify::llm_set, cmd::verify::mo_requirements, cmd::verify::tests_add,
            cmd::mcu::open_source, cmd::mcu::mcu_config, cmd::mcu::mcu_set_config, cmd::mcu::mcu_new, cmd::mcu::mcu_setup_vscode,
            cmd::git::git_status, cmd::git::git_log, cmd::git::git_show, cmd::git::git_commit, cmd::git::git_init,
            cmd::app::scene, cmd::app::scene_shot, cmd::app::scene_log, cmd::app::scene_done, cmd::app::open_manual,
            windows::cli_args, windows::new_window, windows::plot_window, windows::linear_window, windows::window_count, windows::doc_path, windows::doc_window, windows::quit_answer, windows::quit_waiting, windows::unsaved_windows, windows::view3d_window, windows::menu_kind,
            recovery::recovery_save, recovery::recovery_take, recovery::recovery_count, recovery::recovery_resolve, recovery::recovery_clear,
        ])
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
            if let Some(list) = cmd::library::library_config(app.handle()).ok().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<Vec<library::Source>>(&b).ok()) {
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
        .run(|_, e| if let tauri::RunEvent::Exit = e { cmd::analysis::apc_stop(); modelica::kill_chips(None) });
}
