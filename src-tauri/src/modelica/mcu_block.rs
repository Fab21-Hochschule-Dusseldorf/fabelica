//! MCU blocks: a microcontroller running its firmware as a block of a diagram, stepped with the
//! model as a SPICE block is (spice_block.rs: the same stub, signals and exchange).
//!
//! `<Class>.mcu.json` in the diagram's folder names the chip, the firmware and the pins:
//! `{"chip": "rp2350", "firmware": "ctrl.uf2", "in": ["GP26"], "out": ["GP4", "GP5"]}` (the
//! firmware beside it, `<Class>.uf2` if not named). With MicroPython as the firmware, `"main":
//! "regler.py"` is the program: run over the USB REPL once it boots, as `mpremote run` does,
//! what it prints to fabelica's stderr. An input is the voltage on its pin, held over
//! the model's step: an ADC pin's (GP26-GP29) converted, any other's a logic level (above VDD/2
//! high). An output is its pin's mean voltage over the step: a PWM's duty times VDD.
//!
//! The chip is rp2350js (an RP2350 emulator in JavaScript, with fabelica-uC's fixes) in a node
//! process of its own on a line protocol (mcu_bridge.js): `FABELICA_RP2350JS` is its checkout,
//! built; `FABELICA_NODE` node, if it is not on the PATH. UART0 goes to fabelica's stderr.
//! `"network": "nat"` puts a Pico 2 W's WiFi on a user-mode network (mcu_net.js, as QEMU's
//! slirp): DHCP gives it 10.0.2.15, 10.0.2.2 is this computer, TCP and UDP go out on its
//! sockets. Their answers come in real time: a run with a network is for the paced mode.
// ponytail: RP2350's Arm core only; outputs are means over the step (edge by edge, for a SPICE
// circuit's PWM, is the next step); a run from a snapshot starts the chip from power-on.

use super::*;
use std::io::{BufRead, Write};

const BRIDGE: &str = include_str!("mcu_bridge.js");
const NET: &str = include_str!("mcu_net.js");

/// An MCU block's chip, firmware and pins (GPIO numbers).
#[derive(Clone, Debug)]
pub struct McuSpec {
    pub chip: String,
    pub firmware: std::path::PathBuf,
    pub ins: Vec<u32>,
    pub outs: Vec<u32>,
    /// a MicroPython program, run over the REPL
    pub script: Option<std::path::PathBuf>,
    /// "nat": a Pico 2 W's WiFi on a user-mode network, this computer its gateway (10.0.2.2)
    pub network: Option<String>,
}

/// `<Class>.mcu.json` as a block, if it is one: its connectors the pins' names (`GP26`).
pub(super) fn read_mcu(path: &std::path::Path) -> Option<SpiceBlock> {
    let class = path.file_name()?.to_str()?.strip_suffix(".mcu.json")?.to_string();
    if !class.chars().next().is_some_and(|c| c.is_alphabetic()) || !class.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    // (a pin of the RP2350A's 30, by its board name: GP0-GP29)
    let pins = |k: &str| -> Option<Vec<u32>> {
        v.get(k).map_or(Some(vec![]), |a| a.as_array()?.iter().map(|p| p.as_str()?.strip_prefix("GP")?.parse::<u32>().ok().filter(|n| *n < 30)).collect())
    };
    let (ins, outs) = (pins("in")?, pins("out")?);
    let firmware = path.parent()?.join(v.get("firmware").and_then(|f| f.as_str()).map_or(format!("{class}.uf2"), String::from));
    let chip = v.get("chip").and_then(|c| c.as_str()).unwrap_or("rp2350").to_string();
    let script = v.get("main").and_then(|f| f.as_str()).and_then(|f| Some(path.parent()?.join(f)));
    let network = v.get("network").and_then(|n| n.as_str()).map(String::from);
    let name = |p: &u32| format!("GP{p}");
    (!ins.is_empty() || !outs.is_empty()).then(|| SpiceBlock {
        class,
        path: path.to_path_buf(),
        ins: ins.iter().map(name).collect(),
        outs: outs.iter().map(name).collect(),
        mcu: Some(McuSpec { chip, firmware, ins, outs, script, network }),
    })
}

/// A running MCU block: its emulator's process, killed with it.
pub(super) struct McuStepper {
    child: std::process::Child,
    input: std::process::ChildStdin,
    output: std::io::BufReader<std::process::ChildStdout>,
}

impl McuStepper {
    pub(super) fn start(inst: &str, m: &McuSpec) -> Result<McuStepper, String> {
        if m.chip != "rp2350" {
            return Err(format!("MCU block {inst}: chip {} is not one fabelica emulates (rp2350)", m.chip));
        }
        if !m.firmware.is_file() {
            return Err(format!("MCU block {inst}: no firmware {}", m.firmware.display()));
        }
        if let Some(s) = m.script.as_ref().filter(|s| !s.is_file()) {
            return Err(format!("MCU block {inst}: no program {}", s.display()));
        }
        let lib = std::env::var_os("FABELICA_RP2350JS").map(|d| std::path::PathBuf::from(d).join("dist/cjs/index.js")).filter(|p| p.is_file())
            .ok_or_else(|| format!("MCU block {inst}: no RP2350 emulator: FABELICA_RP2350JS is to name a built rp2350js checkout"))?;
        if m.network.as_deref().is_some_and(|n| n != "nat") {
            return Err(format!("MCU block {inst}: network {:?} is not one fabelica has (\"nat\")", m.network.as_deref().unwrap_or("")));
        }
        // (the bridge and its network module as files, so the one requires the other)
        let dir = std::env::temp_dir().join(format!("fabelica-mcu-{}", env!("CARGO_PKG_VERSION")));
        // (written aside and renamed: blocks starting at once never read a half-written file)
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let put = |name: &str, text: &str| {
            let tmp = dir.join(format!("{name}.{}.{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
            std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, dir.join(name)))
        };
        std::fs::create_dir_all(&dir).and_then(|_| put("mcu_bridge.js", BRIDGE)).and_then(|_| put("mcu_net.js", NET))
            .map_err(|e| format!("MCU block {inst}: {}: {e}", dir.display()))?;
        let pins = |v: &[u32]| if v.is_empty() { "-".to_string() } else { v.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",") };
        let script = m.script.as_ref().map_or("-".into(), |s| s.as_os_str().to_owned());
        let mut child = std::process::Command::new(std::env::var_os("FABELICA_NODE").unwrap_or_else(|| "node".into()))
            .arg(dir.join("mcu_bridge.js")).arg(&lib).arg(&m.firmware).arg(pins(&m.ins)).arg(pins(&m.outs)).arg(script).arg(m.network.as_deref().unwrap_or("-"))
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::inherit())
            .spawn().map_err(|e| format!("MCU block {inst}: node: {e}"))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return Err(format!("MCU block {inst}: no pipes to node")) };
        let mut me = McuStepper { child, input, output: std::io::BufReader::new(output) };
        match me.line()?.as_str() {
            "ready" => Ok(me),
            other => Err(format!("MCU block {inst}: the emulator did not start ({other})")),
        }
    }

    fn line(&mut self) -> Result<String, String> {
        let mut l = String::new();
        match self.output.read_line(&mut l) {
            Ok(0) => Err("its emulator ended (its message above, on stderr)".into()),
            Ok(_) => Ok(l.trim().to_string()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Runs the chip to `t_ns` after power-on with these inputs held; its outputs' mean voltages.
    pub(super) fn step(&mut self, t_ns: u64, ins: &[f64]) -> Result<Vec<f64>, String> {
        let vs: Vec<String> = ins.iter().map(|v| v.to_string()).collect();
        writeln!(self.input, "step {t_ns} {}", vs.join(" ")).map_err(|e| e.to_string())?;
        self.line()?.split_whitespace().map(|v| v.parse::<f64>().map_err(|e| e.to_string())).collect()
    }
}

impl Drop for McuStepper {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}
