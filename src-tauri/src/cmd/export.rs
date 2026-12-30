//! Commands: code, FMU, BatchML and MTP export; the C compiler they build with.

use crate::modelica;
use crate::cmd::{blocking, lib_dirs};

/// A diagram's controllers and logic exported as code into the folder `out` (see
/// modelica::export_code): C ("c"), Structured Text ("st"), PLCopen XML ("plcopen") or a native MicroPython module ("mpy"), a cycle of `cycle` seconds; the files.
/// A MicroPython module is built too where there is an Arm compiler (`compiler`, else one found:
/// modelica::build_mpy); else the note says why not.
#[tauri::command]
pub(crate) async fn mo_export_code(text: String, dir: Option<String>, libraries: Option<Vec<String>>, target: modelica::CodeTarget, cycle: f64, out: String, compiler: Option<String>) -> Result<(Vec<String>, Option<String>), String> {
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
pub(crate) fn export_and_build(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], target: modelica::CodeTarget, cycle: f64, out: &std::path::Path, compiler: Option<&std::path::Path>) -> Result<(Vec<std::path::PathBuf>, Option<String>), String> {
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
pub(crate) async fn mo_export_fmu(text: String, dir: Option<String>, libraries: Option<Vec<String>>, fmi: String, out: String) -> Result<(Vec<String>, Option<String>), String> {
    blocking(move || {
        let (file, note) = modelica::export_fmu(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), fmi.parse()?, std::path::Path::new(&out), None)?;
        Ok((vec![file.to_string_lossy().into_owned()], note))
    }).await?
}
/// A diagram's recipe (its sequence of ServiceSteps) as BatchML into the folder `out` (see
/// modelica::export_batchml); the files.
#[tauri::command]
pub(crate) async fn mo_export_batchml(text: String, dir: Option<String>, libraries: Option<Vec<String>>, out: String) -> Result<Vec<String>, String> {
    blocking(move || {
        let files = modelica::export_batchml(&text, dir.as_deref().map(std::path::Path::new), &lib_dirs(libraries), std::path::Path::new(&out))?;
        Ok(files.into_iter().map(|f| f.to_string_lossy().into_owned()).collect())
    }).await?
}
/// A diagram's MTP (VDI/VDE/NAMUR 2658, see modelica::mtp) written into `out`: `<Model>.mtp` and `<Model>.aml`,
/// the type plate's NodeSets beside them (modelica::nodeset),
/// the POL pointed at `endpoint`'s server, `namespace`, each attribute's node by `ids`; the files.
#[tauri::command]
pub(crate) async fn mo_export_mtp(text: String, dir: Option<String>, libraries: Option<Vec<String>>, endpoint: String, namespace: String, ids: String, out: String) -> Result<(Vec<String>, Option<String>), String> {
    blocking(move || {
        let to = modelica::mtp::MtpTarget { endpoint, namespace, ids };
        let (d, libs) = (dir.as_deref().map(std::path::Path::new), lib_dirs(libraries));
        let files = modelica::mtp::export_mtp(&text, d, &libs, &to, &modelica::mtp::utc(std::time::SystemTime::now()), std::path::Path::new(&out))?;
        Ok((files.into_iter().map(|f| f.to_string_lossy().into_owned()).collect(), modelica::recipe_note(&text, d, &libs)))
    }).await?
}
/// The C Compiler dialog's state: the compiler set (none: the first found), the one a build takes
/// now (or why there is none), the compilers found, the Zig its download offers this computer.
#[tauri::command]
pub(crate) async fn cc_state() -> Result<serde_json::Value, String> {
    blocking(|| {
        let using = match modelica::compiler_in_use() {
            Ok(c) => serde_json::json!({ "ok": c }),
            Err(e) => serde_json::json!({ "error": e }),
        };
        let offer = modelica::zig_offer().map(|(file, mb)| serde_json::json!({ "file": file, "mb": mb, "version": modelica::ZIG_VERSION }));
        serde_json::json!({ "setting": crate::settings::c_compiler(), "using": using, "found": modelica::compilers_found(), "offer": offer })
    })
    .await
}

/// The compiler builds take from now on: a program's path, none: the first found.
#[tauri::command]
pub(crate) async fn cc_set(path: Option<String>) -> Result<(), String> {
    blocking(move || crate::settings::set_c_compiler(path.as_deref())).await?
}

/// Whether the compiler builds take builds an FMU's library: what it built, or why not.
#[tauri::command]
pub(crate) async fn cc_check() -> Result<String, String> {
    blocking(|| modelica::compiler_check(None)).await?
}

/// Zig downloaded into fabelica's data folder: its path.
#[tauri::command]
pub(crate) async fn cc_download() -> Result<String, String> {
    blocking(|| modelica::download_zig().map(|p| p.to_string_lossy().into_owned())).await?
}
