//! Commands: MCU blocks (their .mcu.json, their programs, VS Code).

use crate::{git, modelica};
use crate::cmd::docs::symbols_changed;

/// An MCU block's `.mcu.json` in the diagram's folder `dir`, its class `class`: for the Properties
/// panel, every key written out, and what is wrong with it (`error`).
#[tauri::command]
pub(crate) fn mcu_config(dir: String, class: String) -> Result<serde_json::Value, String> {
    modelica::mcu_config(&mcu_file(&dir, &class)?)
}

/// An MCU block's `.mcu.json` written from the Properties panel; what is wrong with it then.
#[tauri::command]
pub(crate) fn mcu_set_config(dir: String, class: String, config: serde_json::Value) -> Result<Option<String>, String> {
    modelica::set_mcu_config(&mcu_file(&dir, &class)?, &config)
}

/// VS Code made ready to debug the block's program (its firmware the MicroPython debugger): the
/// debugger's extension and MicroPico installed, the ports in the folder's settings; what was done.
#[tauri::command]
pub(crate) async fn mcu_setup_vscode(dir: String, class: String) -> Result<String, String> {
    let path = mcu_file(&dir, &class)?;
    tauri::async_runtime::spawn_blocking(move || modelica::setup_vscode(&path)).await.map_err(|e| e.to_string())?
}

/// A new MCU block in `dir`, the library's "Pico 2 (new MCU block)": `<class>.mcu.json`, a Pico 2
/// with MicroPython and no pins yet, its program `<class in lower case>/main.py` a template (in a
/// folder of its own: the `.py` files beside a program go onto its chip). A name the folder has
/// (a block, a model, a SPICE block, that program) is refused: nothing there is overwritten.
#[tauri::command]
pub(crate) fn mcu_new(app: tauri::AppHandle, dir: String, class: String) -> Result<(), String> {
    let path = mcu_make(&dir, &class)?;
    symbols_changed(&app, &path.to_string_lossy());
    Ok(())
}

/// [`mcu_new`]'s files written: the block's `.mcu.json`, its path.
pub(crate) fn mcu_make(dir: &str, class: &str) -> Result<std::path::PathBuf, String> {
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
pub(crate) const MCU_PROGRAM: &str = "# The program of the MCU block {class} ({class}.mcu.json), run on its emulated Pico 2.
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
pub(crate) fn mcu_file(dir: &str, class: &str) -> Result<std::path::PathBuf, String> {
    if !class.chars().next().is_some_and(|c| c.is_alphabetic()) || !class.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(format!("{class}: no MCU block's name"));
    }
    Ok(std::path::Path::new(dir).join(format!("{class}.mcu.json")))
}

/// The `vscode://file` link to a file's line: the path as the URL's, `/` for `\`, percent-encoded
/// but for `/:-._~`, letters and digits. A Windows path as `canonicalize` gives it: `\\?\C:\x` is
/// `/C:/x`; a share's `\\?\UNC\server\share\x` is `//server/share/x`, its server kept.
pub(crate) fn vscode_url(path: &str, line: u32) -> String {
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
pub(crate) fn open_source(path: String, line: u32) -> Result<(), String> {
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

#[cfg(test)]
mod tests {
    /// A traceback's link to VS Code for a Mac's path, a Windows drive's and a Windows share's
    /// (its server kept), as `canonicalize` gives them; spaces and umlauts percent-encoded.
    #[cfg(unix)]
    #[test]
    fn a_source_link_names_the_file_vs_code_opens() {
        assert_eq!(super::vscode_url("/Users/me/Kurs A/regler.py", 12), "vscode://file/Users/me/Kurs%20A/regler.py:12");
        assert_eq!(super::vscode_url(r"\\?\C:\Kurs\Übung\pid.py", 5), "vscode://file/C:/Kurs/%C3%9Cbung/pid.py:5");
        assert_eq!(super::vscode_url(r"\\?\UNC\server\share\kurs\regler.py", 3), "vscode://file//server/share/kurs/regler.py:3");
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
}
