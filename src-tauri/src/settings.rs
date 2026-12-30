//! The app's own settings, the user's for every project (a project's own: project.rs), each in the
//! file it has always been kept in: what a setting is, where it is kept, how it is read and written.

use crate::{library, modelica};
use std::path::{Path, PathBuf};

/// Tauri's app_config_dir without a running app (the command line's, the panic log's, the class
/// previews' cache).
pub(crate) fn config_dir() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?);
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(Into::into).unwrap_or(home.join("AppData/Roaming"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(Into::into).unwrap_or(home.join(".config"))
    };
    Some(base.join("de.fabelica.app"))
}

/// A one-line setting's file written (none: removed, the setting off), its folder made; an error
/// names the file.
fn set_line(f: &Path, line: Option<&str>) -> Result<(), String> {
    match line {
        Some(s) => f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(f, s)),
        None => std::fs::remove_file(f).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
    .map_err(|e| format!("{}: {e}", f.display()))
}

// ---------------------------------------------------------------- the C compiler (C Compiler dialog)

/// Where the C compiler set is kept (modelica/cc.rs finds one where none is).
pub(crate) fn c_compiler_file() -> PathBuf {
    modelica::app_data().join("c-compiler.txt")
}

/// The compiler set in the dialog; none: the first one found.
pub(crate) fn c_compiler() -> Option<PathBuf> {
    let s = std::fs::read_to_string(c_compiler_file()).ok()?;
    Some(s.trim()).filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// The compiler set (none: the first one found).
pub(crate) fn set_c_compiler(path: Option<&str>) -> Result<(), String> {
    set_line(&c_compiler_file(), path.map(str::trim).filter(|p| !p.is_empty()))
}

// ---------------------------------------------------------------- the Modelica libraries of every project

/// Where the list of the Modelica libraries for every project is kept: beside the libraries installed,
/// in the library store `store` (modelica::library_store; the list itself: modelica/libs.rs).
pub(crate) fn user_libraries_file(store: &Path) -> PathBuf {
    store.join("libraries.json")
}

// ---------------------------------------------------------------- the language model (Language Model dialog)

/// Where the language model a proof may ask for invariants is kept: its spec as `--llm` takes it. Its
/// API key is never kept (typed in the dialog, this session's alone; else the environment's).
pub(crate) fn llm_file() -> PathBuf {
    modelica::app_data().join("language-model.txt")
}

/// The spec set, as the dialog sets one only (`spec_ok`): a file written past it not taken.
pub(crate) fn llm_spec() -> Option<String> {
    std::fs::read_to_string(llm_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && spec_ok(s))
}

/// A spec of printable ASCII, one line, not long: a line below the first, a right-to-left mark, a
/// character of no width could hide what the question shows.
pub(crate) fn spec_ok(s: &str) -> bool {
    s.len() <= 400 && s.chars().all(|c| (' '..='~').contains(&c))
}

/// The spec set (none: off).
pub(crate) fn set_llm_spec(spec: Option<&str>) -> Result<(), String> {
    set_line(&llm_file(), spec)
}

// ---------------------------------------------------------------- the SPICE model library's sources

/// Where the SPICE model library's sources are kept: Tauri's app config folder.
pub(crate) fn spice_sources_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("libraries.json"))
}

/// [spice_sources_path], its folder made if need be.
fn spice_sources_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let f = spice_sources_path(app)?;
    std::fs::create_dir_all(f.parent().unwrap_or(&f)).map_err(|e| e.to_string())?;
    Ok(f)
}

/// The sources saved (None: none saved, those detected are used); `app` none: that folder as the
/// command line finds it.
pub(crate) fn spice_sources(app: Option<&tauri::AppHandle>) -> Option<Vec<library::Source>> {
    let f = match app {
        Some(app) => spice_sources_file(app).ok()?,
        None => config_dir()?.join("libraries.json"),
    };
    std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

pub(crate) fn set_spice_sources(app: &tauri::AppHandle, sources: &[library::Source]) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(sources).map_err(|e| e.to_string())?;
    crate::files::write_atomic(&spice_sources_file(app)?, &json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    /// A one-line setting written into a folder not there yet, read back, taken away (twice: gone is gone).
    #[test]
    fn a_line_setting_is_written_and_removed() {
        let dir = std::env::temp_dir().join(format!("fabelica-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let f = dir.join("deeper").join("setting.txt");
        super::set_line(&f, Some("openrouter:model")).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "openrouter:model");
        super::set_line(&f, None).unwrap();
        assert!(!f.exists() && super::set_line(&f, None).is_ok());
        std::fs::remove_dir_all(dir).ok();
    }
}
