//! MCU blocks: a microcontroller running its firmware as a block of a diagram, stepped with the
//! model as a SPICE block is (spice_block.rs: the same stub, signals and exchange).
//!
//! `<Class>.mcu.json` in the diagram's folder is the block, every key of it also in the Properties
//! panel: `{"board": "Pico 2", "firmware": "MicroPython", "program": "regler.py", "network":
//! "none", "in": ["GP26"], "out": ["GP4", "GP5"]}`. The board is a Pico 2, a Pico 2 W or a W5500-EVB-Pico2
//! ([`BOARDS`], each an RP2350), the firmware MicroPython's official build for it (downloaded; also where none
//! is named) or a file beside it, a C build's `.uf2` or `.hex`. The program, with MicroPython, runs
//! over the USB REPL once it boots, as `mpremote run` does, the other `.py` files of its folder
//! written to the chip's file system first ([`modules`]). A run restarts a chip
//! whose program, modules or firmware are saved meanwhile ([`watched`], run.rs), and its log
//! names a traceback's files as the folder has them.
//! An input is the voltage on its pin, held over the model's step: an ADC pin's (GP26-GP29)
//! converted, any other's a logic level (above VDD/2 high). An output is its pin's mean voltage
//! over the step: a PWM's duty times VDD. The pull resistor the program sets on an input pin
//! (`Pin.PULL_UP`) goes to the part at it, a GPIOInput's or a PushButton's `ChipPull` (prepare.rs,
//! fabelica#28); a pin nothing in the model is at reads its pull in the chip, as on the board.
//!
//! The chip is rp2350js (an RP2350 emulator in JavaScript, with fabelica's fixes, bundled by
//! scripts/rp2350js.sh into rp2350js.cjs) in a node process of its own on a line protocol
//! (mcu_bridge.js): the computer's Node.js 18 or later (`FABELICA_NODE` names one). What the
//! computer has not, Node.js, MicroPython, is downloaded on first use into fabelica's data folder,
//! each checked against its SHA-256 here ([`node`], [`micropython`]). `FABELICA_RP2350JS`, a built
//! rp2350js checkout, is taken instead of the bundled one (to try changes to it). What the chip
//! says, UART0 and a program's prints and errors, and what its emulator says, goes to the run's
//! log, line by line. `"network": "nat"` puts a Pico 2 W's WiFi (a W5500-EVB-Pico2's Ethernet) on a user-mode network
//! (mcu_net.js, as a virtual machine's NAT): DHCP gives it 10.0.2.15, 10.0.2.2 is this computer, TCP and
//! UDP go out on its sockets. Their answers come in real time: a run with a network is for the
//! paced mode.
// ponytail: RP2350's Arm core only; outputs are means over the step (edge by edge, for a SPICE
// circuit's PWM, is the next step). A run from a snapshot goes on with the chip where it was (its
// state and the bridge's, fabelica#18), but a chip on the network, whose connections are this
// computer's: from power-on.

use super::*;
use std::io::{BufRead, Write};

const BRIDGE: &str = include_str!("mcu_bridge.js");
const NET: &str = include_str!("mcu_net.js");
const RP2350JS: &str = include_str!("rp2350js.cjs");

/// The boards an MCU block can be, each an RP2350 (its Arm cores): the Pico 2 W has the WiFi, WIZnet's
/// W5500-EVB-Pico2 a W5500 for Ethernet (at GP16 to GP21, fabelica#26).
pub const BOARDS: [&str; 3] = ["Pico 2", "Pico 2 W", "W5500-EVB-Pico2"];

/// The W5500-EVB-Pico2's pins its W5500 is at: SPI0's MISO, CS, SCK and MOSI, its reset and interrupt
pub const W5500_PINS: std::ops::RangeInclusive<u32> = 16..=21;

/// An MCU block's board, firmware, program, network and pins (GPIO numbers).
#[derive(Clone, Debug)]
pub struct McuSpec {
    /// one of [`BOARDS`]
    pub board: String,
    /// None: MicroPython, the official build for the board, downloaded ([`MICROPYTHON`])
    pub firmware: Option<std::path::PathBuf>,
    pub ins: Vec<u32>,
    pub outs: Vec<u32>,
    /// a MicroPython program, run over the REPL (`program`); None with the debugger, whose chip is
    /// a board's: the debugger puts the program on it (F5)
    pub script: Option<std::path::PathBuf>,
    /// the program its `.mcu.json` names (`script`, or with the debugger the one F5 debugs)
    pub program: Option<std::path::PathBuf>,
    /// "nat": a Pico 2 W's WiFi on a user-mode network, this computer its gateway (10.0.2.2);
    /// None: no network
    pub network: Option<String>,
    /// what is wrong with its `.mcu.json`: said when a run starts (the block is listed all the
    /// same, so that it is not just missing)
    pub error: Option<String>,
    /// the folder of its `.mcu.json`, which its paths are relative to
    pub dir: std::path::PathBuf,
    /// the TCP port on this computer its USB serial is served at, RFC 2217 (`mpremote connect
    /// rfc2217://localhost:2217`, fabelica#14); None: a board's at 2217 or the next free one, said in
    /// the log, a program's not served
    pub port: Option<u16>,
    /// its flash as it left it, `<Class>.flash` beside its `.mcu.json`, for a block without a program
    /// (a board): what a run wrote there (the file system, a `main.py` copied onto it with mpremote)
    /// is there at the next. One with a program starts afresh, its program and modules copied on.
    pub flash: std::path::PathBuf,
    /// `"firmware": "MicroPython debugger"`: GHI Electronics' build of MicroPython with its
    /// source-level debugger ([`DEBUGGER`], downloaded), its debug channel the second USB serial
    pub debugger: bool,
    /// its RP2350's stepping, one of [`STEPPINGS`]: "A2", the first Pico 2s', has the erratum E9 (an
    /// input pin's leakage holds it at 2.2 V once it was high, against its pull-down: fabelica#28);
    /// "A4", made since 2025, has not
    pub stepping: String,
    /// `"vcd": true`: its pins recorded as a logic analyzer does, each level change to 10 ns,
    /// into `<instance>.vcd` beside it when a run ends (PulseView, GTKWave; fabelica#25)
    pub vcd: bool,
    /// the parts at its I2C and SPI pins in the diagram, this instance's (prepare.rs, fabelica#16)
    pub devices: Vec<BusDevice>,
    /// ports of this computer forwarded to the chip's (`"forward": ["8080:80"]`, fabelica#17): the
    /// address it listens on (127.0.0.1, or as given: 0.0.0.0 for the whole network), its port, the
    /// chip's port; a Pico 2 W's on the network "nat" only
    pub forward: Vec<(String, u16, u16)>,
}

/// A part at an MCU block's I2C or SPI pins (fabelica#16): a device model in its bridge answers the
/// chip's transfers, from the part's values the run gives each step after the in pins' voltages.
#[derive(Clone, Debug, PartialEq)]
pub struct BusDevice {
    /// the part, `baro`
    pub inst: String,
    /// one of [`BUS_DEVICES`]' kinds
    pub kind: &'static str,
    /// the chip's I2C or SPI block, 0 or 1
    pub bus: u32,
    /// its GPIOs the bridge watches: an I2C device's SDA and SCL, an SPI device's chip select
    pub pins: Vec<u32>,
}

/// The parts a bridge has a device model of (fabelica#16): their class, the bridge's kind, their bus
/// ("i2c", "spi", "pin": a line of their own at one pin), their pins (I2C: SDA, SCL; SPI: SCK, SDI the
/// chip's TX, CS; a line: its one), and the variables the run gives the bridge each step, in its order.
pub const BUS_DEVICES: [(&str, &str, &str, &[&str], &[&str]); 8] = [
    ("Fabelica.Electronics.BMP280", "bmp280", "i2c", &["SDA", "SCL"], &["Address", "T", "P"]),
    ("Fabelica.Electronics.MAX31865", "max31865", "spi", &["SCK", "SDI", "CS"], &["Ratio"]),
    ("Fabelica.Electronics.MPU6050", "mpu6050", "i2c", &["SDA", "SCL"], &["Address", "A[1]", "A[2]", "A[3]", "W[1]", "W[2]", "W[3]", "Temperature"]),
    ("Fabelica.Electronics.SSD1306", "ssd1306", "i2c", &["SDA", "SCL"], &["Address"]),
    ("Fabelica.Electronics.LCD1602", "lcd1602", "i2c", &["SDA", "SCL"], &["Address"]),
    ("Fabelica.Electronics.DS18B20", "ds18b20", "pin", &["DQ"], &["Serial", "T"]),
    ("Fabelica.Electronics.DHT22", "dht22", "pin", &["Data"], &["T", "RH"]),
    ("Fabelica.Electronics.WS2812", "ws2812", "pin", &["DIN"], &["Count"]),
];

impl BusDevice {
    /// The run's outputs the bridge reads it by, `spice__<block>__<part>__<var>` (an element `A[1]` as
    /// `A_1`), with its variables.
    pub(super) fn values(&self, block: &str) -> Vec<(String, String)> {
        let vars = BUS_DEVICES.iter().find(|d| d.1 == self.kind).map_or(&[][..], |d| d.4);
        vars.iter().map(|v| (signal(block, &format!("{}__{}", self.inst, v.replace('[', "_").replace(']', ""))), format!("{}.{v}", self.inst))).collect()
    }
}

/// What an MCU block's bridge says of each input pin's pad after a step (fabelica#28), in its order:
/// the run's input `spice__<block>__<pin>__<suffix>`, its value until the chip says, and the variable
/// of the part at the pin that takes it (a GPIOPin's, prepare.rs; a PushButton takes the pull only).
/// The pull: 0 none, 1 up, 2 down, 4 more where the A2's erratum E9 holds the pin (the RP2350's
/// after its reset: down); the shares of the step the chip drove the pin high and low; its drive
/// strength, 0 to 3 (2, 4, 8, 12 mA; after its reset: 4 mA).
pub const PAD: [(&str, f64, &str); 4] = [("pull", 2.0, "ChipPull"), ("high", 0.0, "ChipHigh"), ("low", 0.0, "ChipLow"), ("drive", 1.0, "ChipDrive")];

/// What an MCU block's bridge says of each output pin after a step, after [`PAD`] (fabelica#27): the
/// width of its last pulse in s, where it ended within the last 30 ms, else 0, to the nanosecond
/// whatever the model's step (a Servo's); how many times it rose since power-on (a Stepper's, its
/// pulses at STEP, none lost between the model's steps); the run's inputs
/// `spice__<block>__<pin>__<pulse|rises>`, and the variables of the parts at the pin that take them
/// (prepare.rs).
pub const OUT_PAD: [(&str, f64, &str); 2] = [("pulse", 0.0, "ChipPulse"), ("rises", 0.0, "ChipRises")];

/// An MCU block's pads and pulses as the run's inputs, with their values until the chip says: each
/// input pin's [`PAD`], then each output pin's [`OUT_PAD`], `spice__<inst>__<pin>__<suffix>`. The
/// order the bridge answers in after its out pins' voltages (see [`reply_signals`]).
pub(super) fn pad_signals(inst: &str, b: &SpiceBlock) -> Vec<(String, f64)> {
    let of = |pins: &[String], pad: &'static [(&'static str, f64, &'static str)]| -> Vec<(String, f64)> {
        pins.iter().flat_map(|p| pad.iter().map(move |(x, v, _)| (format!("{}__{x}", signal(inst, p)), *v))).collect()
    };
    [of(&b.ins, &PAD), of(&b.outs, &OUT_PAD)].concat()
}

/// The run's inputs a bridge's answer to a step sets, in its order: its out pins' voltages, then
/// [`pad_signals`].
pub(super) fn reply_signals(inst: &str, b: &SpiceBlock) -> Vec<String> {
    b.outs.iter().map(|p| signal(inst, p)).chain(pad_signals(inst, b).into_iter().map(|x| x.0)).collect()
}

/// How long the chip had run when its state in `file` was kept (fabelica#18), in ns of its own clock:
/// the state's first line's.
pub(super) fn state_nanos(file: &std::path::Path) -> Result<u64, String> {
    let f = std::fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut line = String::new();
    std::io::BufReader::new(std::io::Read::take(f, 1 << 20)).read_line(&mut line).map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&line).map_err(|_| format!("{} is no chip's state", file.display()))?;
    v.get("nanos").and_then(|n| n.as_f64()).filter(|n| *n >= 0.0).map(|n| n as u64).ok_or_else(|| format!("{} is no chip's state", file.display()))
}

/// The RP2350's steppings an MCU block can be: A4 (made since 2025, the default) and A2 (the first
/// Pico 2s, with the erratum E9).
pub const STEPPINGS: [&str; 2] = ["A4", "A2"];

impl McuSpec {
    /// Whether its chip serves its USB serial (where it may, [`McuStepper::start`]'s `keep`): a board's
    /// (no program), one that names its port, a debugger's (its debug channel is the point of it).
    pub fn serves(&self) -> bool {
        self.port.is_some() || self.script.is_none() || self.debugger
    }
}

/// The modules beside a MicroPython program, put on the chip's file system before it runs (as
/// `mpremote cp -r` would): the other `.py` files of its folder and its `.mpy` files (compiled ones,
/// native modules from C: fabelica#25), and those of its subfolders that are packages (an
/// `__init__.py` in them) or `lib`, all of it (fabelica#18), each at its path from the program's folder, so that
/// `import pid` finds `pid.py` and `from lib import pid` `lib/pid.py` as on the board. Not a hidden
/// folder nor `__pycache__`, at most 8 deep; at most 512 KB in all, the rest left off.
pub(super) fn modules(m: &McuSpec) -> Vec<std::path::PathBuf> {
    let Some(main) = &m.script else { return vec![] };
    // (each folder with its depth, and whether it is in `lib`: all of that goes, as `mpremote cp -r lib :`
    // copies it, a package mip installed there with no `__init__.py`, lib/umqtt/simple.py)
    let (mut found, mut dirs) = (vec![], main.parent().map(|d| vec![(d.to_path_buf(), 0, false)]).unwrap_or_default());
    while let Some((d, depth, in_lib)) = dirs.pop() {
        for p in std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()) {
            let hidden = p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "__pycache__");
            // (a folder below it a package, `__init__.py` in it, or `lib`, MicroPython's place of modules: not
            // a project's other programs and examples, a venv, its tests, where its program is at the top)
            let lib = in_lib || p.file_name().is_some_and(|n| n == "lib");
            if p.is_dir() && !hidden && (lib || p.join("__init__.py").is_file()) && depth < 8 {
                dirs.push((p, depth + 1, lib));
            } else if p != *main && p.is_file() && p.extension().is_some_and(|x| x == "py" || x == "mpy") {
                found.push(p);
            }
        }
    }
    found.sort();
    // (those kept counted only: a large one left off leaves room for the smaller after it)
    let mut total = 0;
    found.retain(|p| {
        let size = std::fs::metadata(p).map_or(0, |m| m.len());
        (total + size <= 512 * 1024).then(|| total += size).is_some()
    });
    found
}

/// What a running block's chip is restarted for when it changes (saved from an editor): its
/// program, the modules beside it, the firmware it names.
pub(super) fn watched(m: &McuSpec) -> Vec<std::path::PathBuf> {
    m.script.iter().cloned().chain(modules(m)).chain(m.firmware.iter().cloned()).collect()
}

/// What a Save As into another folder takes along of the block `<class>.mcu.json` in `dir`: that
/// file and what a run watches of it, those of them in `dir` or below it (`dimmer/main.py`).
pub fn mcu_files(dir: &std::path::Path, class: &str) -> Vec<std::path::PathBuf> {
    let path = dir.join(format!("{class}.mcu.json"));
    let Some(m) = read_mcu(&path).filter(|_| path.is_file()).and_then(|b| b.mcu) else { return vec![] };
    let inside = |p: &std::path::PathBuf| p.is_file() && p.strip_prefix(dir).is_ok_and(|r| r.components().all(|c| matches!(c, std::path::Component::Normal(_))));
    // (its flash too, the chip's file system, and the one kept aside for another firmware: fabelica#14)
    let flash_name = m.flash.file_name().map(|n| format!("{}.fw-", n.to_string_lossy())).unwrap_or_default();
    let aside = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&flash_name)));
    std::iter::once(path.clone()).chain(watched(&m)).chain(std::iter::once(m.flash.clone())).chain(aside).filter(inside).collect()
}

/// `path` as the run's log names it: relative to the block's folder where it is in it, with `/`.
fn shown(m: &McuSpec, path: &std::path::Path) -> String {
    path.strip_prefix(&m.dir).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// `<Class>.mcu.json` as a block: its connectors the pins' names (`GP26`). One that cannot be
/// read as one is a block too, without the pins it could not read, its error said at a run's start.
pub(super) fn read_mcu(path: &std::path::Path) -> Option<SpiceBlock> {
    let class = path.file_name()?.to_str()?.strip_suffix(".mcu.json")?.to_string();
    if !class.chars().next().is_some_and(|c| c.is_alphabetic()) || !class.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let file = format!("{class}.mcu.json");
    let mut errors = vec![];
    let v: serde_json::Value = match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) {
        Ok(v @ serde_json::Value::Object(_)) => v,
        Ok(_) => (errors.push(format!("{file} is to be a JSON object, {{\"in\": [...], ...}}")), serde_json::json!({})).1,
        Err(e) => (errors.push(format!("{file}: {e}")), serde_json::json!({})).1,
    };
    // (keys it does not know, values of the wrong kind: said, not taken as their defaults)
    for (k, val) in v.as_object().into_iter().flatten() {
        match k.as_str() {
            "in" | "out" => {}
            // (its name before the board said it, the one chip there is)
            "chip" if val.as_str().is_some_and(|c| c.eq_ignore_ascii_case("rp2350")) => {}
            "board" | "firmware" | "program" | "main" | "network" | "stepping" if val.is_string() => {}
            "board" | "firmware" | "program" | "main" | "network" | "stepping" => errors.push(format!("{file}: \"{k}\" is to be a text, not {val}")),
            "forward" if val.is_array() => {}
            "forward" => errors.push(format!("{file}: \"forward\" is to be a list of ports, [\"8080:80\"]")),
            "vcd" if val.is_boolean() => {}
            "vcd" => errors.push(format!("{file}: \"vcd\" is to be true or false, not {val}")),
            "port" if val.as_u64().is_some_and(|p| (1024..=65535).contains(&p)) => {}
            "port" => errors.push(format!("{file}: \"port\" is to be a TCP port, 1024 to 65535, not {val}")),
            _ => errors.push(format!("{file}: \"{k}\" is no key of it (board, stepping, firmware, program, network, forward, port, vcd, in, out)")),
        }
    }
    // (a pin of the RP2350A's 30, by its board name: GP0-GP29, in any case; each once, an input
    // or an output)
    let mut seen = std::collections::HashSet::new();
    let mut pins = |k: &str| -> Vec<u32> {
        let list = match v.get(k) {
            None => vec![],
            Some(serde_json::Value::Array(a)) => a.clone(),
            Some(_) => (errors.push(format!("{file}: \"{k}\" is to be a list of pins, [\"GP26\"]")), vec![]).1,
        };
        list.iter().filter_map(|p| {
            let n = p.as_str().and_then(|p| p.get(..2).filter(|g| g.eq_ignore_ascii_case("GP")).and(p.get(2..))).and_then(|n| n.parse::<u32>().ok()).filter(|n| *n < 30);
            if n.is_none() {
                errors.push(format!("{file}: {p} is no pin of the RP2350 (GP0 to GP29)"));
            }
            let n = n?;
            if !seen.insert(n) {
                errors.push(format!("{file}: GP{n} is listed twice"));
                return None;
            }
            Some(n)
        }).collect()
    };
    let (ins, outs) = (pins("in"), pins("out"));
    let text = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::trim).filter(|x| !x.is_empty());
    let board = match text("board") {
        // (none: the Pico 2, the Pico 2 W where a network is asked for, as a file before the board)
        None => BOARDS[usize::from(text("network").is_some_and(|n| n.eq_ignore_ascii_case("nat")))].to_string(),
        Some(b) => BOARDS.iter().find(|x| x.eq_ignore_ascii_case(b)).map(|x| x.to_string()).unwrap_or_else(|| {
            errors.push(format!("{file}: board \"{b}\" is none fabelica has ({})", BOARDS.join(", ")));
            BOARDS[0].to_string()
        }),
    };
    // ("main": its name before, in examples already copied out)
    let program = text("program").or_else(|| text("main")).and_then(|f| Some(path.parent()?.join(f)));
    // ("MicroPython" or none: MicroPython's own build for the board; else a file beside it, a C
    // build's. None and no program, as a C block's file before: `<Class>.uf2` where it is there)
    // ("MicroPython debugger": GHI's debugger build, downloaded, as MicroPython's own is)
    let debugger = text("firmware").is_some_and(|f| f.eq_ignore_ascii_case("micropython debugger"));
    // (the debugger's chip is a board: its flash kept, no program copied on and started at each
    // run with a Ctrl-C at its boot, which would end the debugger's restart into waiting for it)
    let script = program.clone().filter(|_| !debugger);
    let firmware = match text("firmware") {
        None => Some(path.parent()?.join(format!("{class}.uf2"))).filter(|f| script.is_none() && f.is_file()),
        Some(f) if f.eq_ignore_ascii_case("micropython") || debugger => None,
        Some(f) => Some(path.parent()?.join(f)),
    };
    let network = match text("network") {
        None => None,
        Some(n) if n.eq_ignore_ascii_case("none") => None,
        Some(n) if n.eq_ignore_ascii_case("nat") => Some("nat".to_string()),
        Some(n) => (errors.push(format!("{file}: network \"{n}\" is none fabelica has (none, nat)")), None).1,
    };
    if network.is_some() && board == BOARDS[0] {
        errors.push(format!("{file}: a network needs the board {} (its WiFi) or {} (its Ethernet)", BOARDS[1], BOARDS[2]));
    }
    if board == BOARDS[2] {
        for p in ins.iter().chain(&outs).filter(|p| W5500_PINS.contains(p)) {
            errors.push(format!("{file}: GP{p} is the W5500's on the {} (GP16 to GP21: its SPI, reset and interrupt)", BOARDS[2]));
        }
    }
    if network.is_some() && debugger {
        errors.push(format!("{file}: the MicroPython debugger has no WiFi: network none"));
    }
    // ("8080:80": this computer's port 8080, on 127.0.0.1, to the chip's 80; "0.0.0.0:5020:502" on every
    // address of this computer's, a PLC on the network reaching the chip's Modbus server)
    let forward: Vec<(String, u16, u16)> = v.get("forward").and_then(|f| f.as_array()).into_iter().flatten().filter_map(|f| {
        let text = f.as_str().unwrap_or_default();
        let parts: Vec<&str> = text.rsplitn(3, ':').collect();
        let port = |p: &str, low: u16| p.trim().parse::<u16>().ok().filter(|p| *p >= low);
        let got = match parts.as_slice() {
            [chip, host] => port(host, 1024).zip(port(chip, 1)).map(|(h, c)| ("127.0.0.1".to_string(), h, c)),
            [chip, host, addr] => addr.trim().parse::<std::net::Ipv4Addr>().ok().and_then(|a| port(host, 1024).zip(port(chip, 1)).map(|(h, c)| (a.to_string(), h, c))),
            _ => None,
        };
        if got.is_none() {
            errors.push(format!("{file}: \"{}\" is no forwarded port (this computer's port:the chip's, \"8080:80\"; this computer's from 1024 on, an address before it, \"0.0.0.0:5020:502\")", f.as_str().map_or(f.to_string(), str::to_string)));
        }
        got
    }).collect();
    if !forward.is_empty() && network.is_none() {
        errors.push(format!("{file}: a forwarded port needs the network nat (a Pico 2 W, a W5500-EVB-Pico2)"));
    }
    let stepping = match text("stepping") {
        None => STEPPINGS[0].to_string(),
        Some(st) => STEPPINGS.iter().find(|x| x.eq_ignore_ascii_case(st)).map(|x| x.to_string()).unwrap_or_else(|| {
            errors.push(format!("{file}: stepping \"{st}\" is none of the RP2350's ({})", STEPPINGS.join(", ")));
            STEPPINGS[0].to_string()
        }),
    };
    let name = |p: &u32| format!("GP{p}");
    let flash = path.parent()?.join(format!("{class}.flash"));
    Some(SpiceBlock {
        class,
        path: path.to_path_buf(),
        ins: ins.iter().map(name).collect(),
        outs: outs.iter().map(name).collect(),
        fmu: None,
        mcu: Some(McuSpec {
            board, firmware, ins, outs, script, program, network, error: (!errors.is_empty()).then(|| errors.join("; ")), dir: path.parent()?.to_path_buf(),
            port: v.get("port").and_then(|p| p.as_u64()).and_then(|p| u16::try_from(p).ok()).filter(|p| *p >= 1024),
            flash,
            debugger,
            stepping,
            vcd: v.get("vcd").and_then(|x| x.as_bool()).unwrap_or(false),
            devices: vec![],
            forward,
        }),
    })
}

/// A block's `.mcu.json` as the Properties panel shows it: every key, its defaults written out
/// (board, stepping "A4", firmware "MicroPython", program "", network "none", in, out), and what is
/// wrong with it.
pub fn mcu_config(path: &std::path::Path) -> Result<serde_json::Value, String> {
    // (a file that is no JSON object: said, not shown as defaults that a change would write over it;
    // its pins as written, those that are none too, kept by a change of another key)
    let raw = std::fs::read(path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&t).map_err(|e| e.to_string()))
        .map_err(|e| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy()))?;
    let b = read_mcu(path).ok_or_else(|| format!("{}: no MCU block", path.display()))?;
    let m = b.mcu.ok_or("no MCU block")?;
    let rel = |p: &std::path::Path| shown(&m, p);
    let pins = |k: &str| raw.get(k).and_then(|a| a.as_array()).map_or(vec![], |a| a.iter().map(|p| p.as_str().map_or(p.to_string(), str::to_string)).collect::<Vec<_>>());
    Ok(serde_json::json!({
        "board": m.board,
        "stepping": m.stepping,
        "firmware": if m.debugger { "MicroPython debugger".to_string() } else { m.firmware.as_deref().map_or("MicroPython".to_string(), rel) },
        "program": m.program.as_deref().map_or(String::new(), rel),
        "network": m.network.as_deref().unwrap_or("none"),
        // (as written, each as it is: one that is none kept by a change of another key, its error said)
        "forward": raw.get("forward").and_then(|a| a.as_array()).map_or(vec![], |a| a.iter().map(|p| p.as_str().map_or(p.to_string(), str::to_string)).collect::<Vec<_>>()),
        // (as written, one out of range too: kept by a change of another key, its error said)
        "port": raw.get("port").cloned().unwrap_or(serde_json::Value::Null),
        "vcd": m.vcd,
        "in": pins("in"),
        "out": pins("out"),
        "error": m.error,
    }))
}

/// A block's `.mcu.json` written from the Properties panel: its keys in their order, a key a line
/// (a list of pins on its one), the empty left out; what is wrong with it then (None: nothing).
pub fn set_mcu_config(path: &std::path::Path, config: &serde_json::Value) -> Result<Option<String>, String> {
    let show = |v: &serde_json::Value| match v {
        serde_json::Value::Array(a) => format!("[{}]", a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")),
        v => v.to_string(),
    };
    // (the stepping only where it is not the default: a block written before it stays as it was)
    // (and the record of its pins only where it is asked for)
    // (no forwarded ports: no key)
    let lines: Vec<String> = ["board", "stepping", "firmware", "program", "network", "forward", "port", "vcd", "in", "out"].iter()
        .filter_map(|k| config.get(k).filter(|v| !v.is_null() && *v != &serde_json::Value::Bool(false) && v.as_str().is_none_or(|s| !s.trim().is_empty() && !(*k == "stepping" && s.eq_ignore_ascii_case(STEPPINGS[0]))) && !(*k == "forward" && v.as_array().is_some_and(|a| a.is_empty()))).map(|v| format!("  \"{k}\": {}", show(v))))
        .collect();
    let text = format!("{{\n{}\n}}\n", lines.join(",\n"));
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(read_mcu(path).and_then(|b| b.mcu?.error))
}

/// What a block needs before its chip can start, all that needs no download: its `.mcu.json`
/// read as it should be, its program there, a firmware it names there and for the RP2350's Arm
/// cores. Checked before a run before it is stopped.
pub(super) fn check(inst: &str, m: &McuSpec) -> Result<(), String> {
    let fail = |e: String| Err(format!("MCU block {inst}: {e}"));
    if let Some(e) = &m.error {
        return fail(e.clone());
    }
    if let Some(s) = m.script.as_ref().filter(|s| !s.is_file()) {
        return fail(format!("no program {}", s.display()));
    }
    if let Some(f) = &m.firmware {
        if !f.is_file() {
            return fail(format!("no firmware {}", f.display()));
        }
        if let Some(e) = firmware_fault(f) {
            return fail(format!("{}: {e}", f.display()));
        }
    }
    Ok(())
}

/// The firmware a block runs ([`check`]ed): the one it names, else MicroPython's, downloaded if
/// it is not there yet (`downloading` said first).
pub(super) fn firmware(inst: &str, m: &McuSpec, downloading: &dyn Fn()) -> Result<std::path::PathBuf, String> {
    match &m.firmware {
        Some(f) => Ok(f.clone()),
        None if m.debugger => debugger_firmware(downloading).map_err(|e| format!("MCU block {inst}: {e}")),
        None if m.board == BOARDS[2] => Err(format!("MCU block {inst}: MicroPython has no build for the {} of its own: name a firmware file built for it (the manual's page on MCU blocks, section Ethernet)", BOARDS[2])),
        None => micropython(m.board == BOARDS[1], downloading).map_err(|e| format!("MCU block {inst}: {e}")),
    }
}

/// The chips' emulators under way, each by its run: a run given up, or fabelica's end, ends
/// them, also where their run's thread waits for one that does not answer.
static CHIPS: Mutex<Vec<(u64, Arc<Mutex<std::process::Child>>)>> = Mutex::new(Vec::new());

/// Ends the chips' emulators of run `run` (None: all of them).
pub fn kill_chips(run: Option<u64>) {
    // (ended and waited for, and forgotten: a run thread left stuck in its solver keeps no zombie)
    CHIPS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(r, c)| {
        if run.is_some_and(|run| *r != run) {
            return true;
        }
        let mut c = c.lock().unwrap_or_else(|e| e.into_inner());
        _ = c.kill();
        _ = c.wait();
        false
    });
    // (its classes' ports and flashes free: a run given up, its thread stuck in its solver, holds
    // them no longer)
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).retain(|_, r| run.is_some_and(|run| *r != run));
    // (its terminal devices' links gone, where they still name its devices: fabelica's end too)
    #[cfg(unix)]
    LINKS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(r, link, device)| {
        if run.is_some_and(|run| *r != run) {
            return true;
        }
        unlink(link, device);
        false
    });
}

/// The terminal devices' links of the runs under way ([`Tty`]): (run, link, device).
// ponytail: a process ended by a signal leaves its link; the class's next run replaces it
#[cfg(unix)]
static LINKS: Mutex<Vec<(u64, std::path::PathBuf, String)>> = Mutex::new(Vec::new());

/// `link` removed where it still names `device` (not a later run's).
#[cfg(unix)]
fn unlink(link: &std::path::Path, device: &str) {
    if std::fs::read_link(link).is_ok_and(|d| d.to_string_lossy() == device) {
        _ = std::fs::remove_file(link);
    }
}

/// The flash files of the classes whose port and flash a running chip holds ([`Kept`]), across this
/// process's runs, each with its run.
// ponytail: this process's runs only; another fabelica (an MCP server's run of the same board) keeps
// its flash too, the last to end writing it: a lock file beside the flash if that happens
static KEPT: Mutex<std::collections::BTreeMap<std::path::PathBuf, u64>> = Mutex::new(std::collections::BTreeMap::new());

/// A class's USB port and flash, held by one chip of a run till that run ends, or its chips are
/// killed ([`kill_chips`]): a second chip of the class, in the same run or another, runs without
/// them ([`McuStepper::start`]'s `keep`).
pub(super) struct Kept(std::path::PathBuf, u64);

impl Kept {
    /// Held for run `run`'s chip of the class whose flash is `flash`, if no chip holds it now.
    pub(super) fn take(flash: &std::path::Path, run: u64) -> Option<Kept> {
        // (by its folder's real path: one folder reached as two, its letters' case, a link, is one)
        let key = flash.parent().and_then(|d| d.canonicalize().ok()).zip(flash.file_name()).map_or_else(|| flash.to_path_buf(), |(d, n)| d.join(n));
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        (!kept.contains_key(&key)).then(|| (kept.insert(key.clone(), run), Kept(key, run)).1)
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        // (its own only: released by kill_chips meanwhile, it may be another run's by now)
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if kept.get(&self.0) == Some(&self.1) {
            kept.remove(&self.0);
        }
    }
}

/// A running MCU block: its emulator's process, killed with it.
pub(super) struct McuStepper {
    child: Arc<Mutex<std::process::Child>>,
    input: Option<std::process::ChildStdin>,
    output: std::io::BufReader<std::process::ChildStdout>,
    /// what it says on stderr, not yet taken (`said`)
    said: Arc<Mutex<Vec<String>>>,
    reader: Option<std::thread::JoinHandle<()>>,
    /// the firmware it runs (MicroPython's: the one downloaded)
    pub(super) firmware: std::path::PathBuf,
    /// the files a traceback names as the chip has them (the program as the raw REPL's `<stdin>`,
    /// a module by its name), and as the log is to name them (relative to the block's folder)
    files: Vec<(String, String)>,
    /// the model's time at its power-on: its steps' times are since then
    pub(super) born: f64,
    /// it serves its class's port and keeps its flash ([`start`](Self::start))
    pub(super) keep: bool,
    /// its USB serial as a terminal device of this computer too, while it serves it ([`Tty`])
    #[cfg(unix)]
    tty: Option<Tty>,
    /// what its displays show, each where it changed in the last step: the device's index in its
    /// [`McuSpec::devices`], its picture's bytes (fabelica#16)
    pub(super) shown: Vec<(usize, Vec<u8>)>,
}

/// The chip's USB serial as a terminal device of this computer too (macOS, Linux): a pseudo-terminal,
/// linked as `/tmp/fabelica-<Class>`, its other side the bridge's connection to a socket of this run's
/// (`FABELICA_MCU_TTY_SOCK`: the bytes as they are, apart from the log; no descriptor handed down, which
/// would need a fork of this process, refused on Linux once it is large). A program that opens a serial device has the REPL there: mpremote's repl
/// (which an RFC 2217 port does not give it on these systems), a terminal program, an editor's serial
/// port. It stays beside RFC 2217; what the chip sends while no program reads it is dropped once the
/// terminal's buffer is full, as a port with nothing on it does. Windows has no such device (a COM port
/// is a driver's): there RFC 2217 alone.
#[cfg(unix)]
pub(super) struct Tty {
    /// `/tmp/fabelica-<Class>`, and the device it names (`/dev/ttys012`)
    pub(super) link: std::path::PathBuf,
    pub(super) device: String,
    /// the socket the bridge connects to (removed once it has)
    pub(super) sock: std::path::PathBuf,
    stop: Arc<std::sync::atomic::AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
    /// the pseudo-terminal, its threads' (closed once they are done) and the device's own side, held
    /// open: without one its other side reads an error, not nothing
    _master: std::os::fd::OwnedFd,
    _slave: std::os::fd::OwnedFd,
}

#[cfg(unix)]
impl Tty {
    /// A pseudo-terminal for the class `class`'s chip, raw (no echo, no line editing of its own),
    /// linked as `/tmp/fabelica-<class>` (one there before replaced: the class's chip of an earlier run).
    pub(super) fn open(class: &str) -> std::io::Result<Tty> {
        use std::io::Read;
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        let (mut m, mut s) = (0, 0);
        // SAFETY: openpty writes two descriptors into m and s; no name, settings or size asked
        if unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: both just opened, owned here alone; not handed to the programs this one starts (a
        // bridge, git): one of theirs would keep the device open
        let (master, slave) = unsafe {
            libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC);
            (OwnedFd::from_raw_fd(m), OwnedFd::from_raw_fd(s))
        };
        let mut name = [0 as libc::c_char; 128];
        // SAFETY: a zeroed termios filled by tcgetattr; name a buffer of its length
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(s, &mut t) == 0 {
                libc::cfmakeraw(&mut t);
                libc::tcsetattr(s, libc::TCSANOW, &t);
            }
            if libc::ttyname_r(s, name.as_mut_ptr(), name.len()) != 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        // SAFETY: ttyname_r wrote a NUL-terminated name into the buffer
        let device = unsafe { std::ffi::CStr::from_ptr(name.as_ptr()) }.to_string_lossy().into_owned();
        let link = std::path::PathBuf::from(format!("/tmp/fabelica-{class}"));
        _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&device, &link)?;
        // (a path of this process's own: two runs of one class at once do not meet)
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let sock = std::env::temp_dir().join(format!("fabelica-tty-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        _ = std::fs::remove_file(&sock);
        let listener = std::os::unix::net::UnixListener::bind(&sock)?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let fd = master.as_raw_fd();
        let ready = move |events: libc::c_short, ms: libc::c_int| {
            let mut p = libc::pollfd { fd, events, revents: 0 };
            // SAFETY: one pollfd of a descriptor this Tty owns while its threads run
            unsafe { libc::poll(&mut p, 1, ms) == 1 && p.revents & events != 0 }
        };
        let (halt, path) = (stop.clone(), sock.clone());
        let pump = std::thread::spawn(move || {
            // (the bridge's connection, once it comes; looked for every 0.05 s until the end)
            let ours = loop {
                match listener.accept() {
                    Ok((c, _)) => break c,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && !halt.load(std::sync::atomic::Ordering::Relaxed) => {
                        std::thread::sleep(std::time::Duration::from_millis(50))
                    }
                    Err(_) => return,
                }
            };
            drop(listener);
            _ = std::fs::remove_file(&path);
            if ours.set_nonblocking(false).is_err() {
                return;
            }
            // (the chip's bytes to the device, as far as its buffer takes them: the rest dropped, no
            // reader holds the chip back)
            let (Ok(mut from), mut to) = (ours.try_clone(), ours) else { return };
            let out = std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = from.read(&mut buf).map(|n| n.min(buf.len())) {
                    if n == 0 {
                        break;
                    }
                    for piece in buf[..n].chunks(64) {
                        if !ready(libc::POLLOUT, 0) {
                            break;
                        }
                        // SAFETY: a piece of buf, written to the device's other side
                        unsafe { libc::write(fd, piece.as_ptr().cast(), piece.len()) };
                    }
                }
            });
            // (what a program writes to the device, to the chip; looked at every 0.2 s for the end)
            let mut buf = [0u8; 4096];
            while !halt.load(std::sync::atomic::Ordering::Relaxed) {
                if !ready(libc::POLLIN, 200) {
                    continue;
                }
                // SAFETY: into buf, at most its length
                let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
                if n > 0 && to.write_all(&buf[..n as usize]).is_err() {
                    break;
                }
            }
            _ = to.shutdown(std::net::Shutdown::Both);
            _ = out.join();
        });
        Ok(Tty { link, device, sock, stop, threads: vec![pump], _master: master, _slave: slave })
    }
}

#[cfg(unix)]
impl Drop for Tty {
    /// Its threads ended (the bridge gone, its end closed), its link removed where it still names this device.
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        _ = std::fs::remove_file(&self.sock);
        unlink(&self.link, &self.device);
        LINKS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(_, l, d)| !(l == &self.link && d == &self.device));
        for t in self.threads.drain(..) {
            _ = t.join();
        }
    }
}

/// What keeps a firmware file from running on the RP2350's Arm cores, if anything: the emulator
/// loads any file and the chip then does nothing, said nowhere. A UF2 file's blocks say the chip
/// they are for (a Pico's RP2040 firmware is the mistake to expect); Intel HEX starts with ':'.
pub(super) fn firmware_fault(fw: &std::path::Path) -> Option<String> {
    let data = match std::fs::read(fw) {
        Ok(d) => d,
        Err(e) => return Some(e.to_string()),
    };
    let word = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    match fw.extension().and_then(|e| e.to_str()) {
        Some("uf2") => {
            if data.is_empty() || data.len() % 512 != 0 || (0..data.len()).step_by(512).any(|b| word(b) != 0x0A32_4655 || word(b + 4) != 0x9E5D_5157) {
                return Some("not a UF2 file".into());
            }
            // (the family of each block that names one: RP2350 Arm 0xe48bff59, its RISC-V 0xe48bff5a,
            // 0xe48bff57 "absolute" and 0xe48bff58 data, which any RP2350 image may have; RP2040 0xe48bff56)
            let families: Vec<u32> = (0..data.len()).step_by(512).filter(|b| word(b + 8) & 0x2000 != 0).map(|b| word(b + 28)).collect();
            if families.contains(&0xe48b_ff56) {
                Some("a firmware for the RP2040 (Raspberry Pi Pico), not for the RP2350: take the one for the Pico 2 (MicroPython: RPI_PICO2 or RPI_PICO2_W)".into())
            } else if families.contains(&0xe48b_ff5a) && !families.contains(&0xe48b_ff59) {
                Some("a firmware for the RP2350's RISC-V cores: fabelica runs its Arm cores (pico-sdk: PICO_PLATFORM=rp2350-arm-s)".into())
            } else {
                None
            }
        }
        Some("hex") => (!String::from_utf8_lossy(&data).trim_start().starts_with(':')).then(|| "not an Intel HEX file".into()),
        Some(x) if x.eq_ignore_ascii_case("uf2") || x.eq_ignore_ascii_case("hex") => Some(format!("its name is to end in .{} (lower case)", x.to_ascii_lowercase())),
        _ => Some("a firmware is a .uf2 or a .hex file".into()),
    }
}

/// The Node.js fabelica downloads where the computer has none of 18 or later: the official build
/// of this version for the computer's system, from nodejs.org/dist/<version>/, checked against
/// its SHA-256 here (that version's SHASUMS256.txt). An LTS release.
pub(super) const NODE_VERSION: &str = "v26.13.1";
pub(super) const NODE_BUILDS: [(&str, &str, &str, &str); 6] = [
    ("macos", "aarch64", "node-v26.13.1-darwin-arm64.tar.gz", "aec2514ea1ceb2ba52455e9ec65986f6749a06dd759e5db2a72e6889668c9735"),
    ("macos", "x86_64", "node-v26.13.1-darwin-x64.tar.gz", "82bb96078a24ca50b9c9a38f2379e6be6d87171fcd400fc14c8934b3bce96e2f"),
    ("linux", "x86_64", "node-v26.13.1-linux-x64.tar.gz", "518674de2b621728a5e4486f5fb3b7d2900bb3cc4aa97969edaa463db99f9778"),
    ("linux", "aarch64", "node-v26.13.1-linux-arm64.tar.gz", "80a330b35415382878df18d41afbd106ea89bfb3be0087d6608e289a14c5cc7d"),
    ("windows", "x86_64", "win-x64/node.exe", "f5109dc868ec38703ad8f305e0aceece717cb60d4889873f434017af4e96cccb"),
    ("windows", "aarch64", "win-arm64/node.exe", "00edc356a01d7fe586beebe7519bb1acdff9dd62064ce4cf12ff1ed4a8d1810e"),
];
const NODE_EXE: &str = if cfg!(windows) { "node.exe" } else { "node" };

/// The MicroPython a block that names no firmware runs: the official build for the Pico 2 (with a
/// network, the Pico 2 W's), from micropython.org/resources/firmware/, checked against its SHA-256.
pub(super) const MICROPYTHON: [(&str, &str); 2] = [
    ("RPI_PICO2-20260824-v1.29.0.uf2", "6bfc5d110f293870f60150468dfeec8aec5323b57415a0b9a86e6c334e876e93"),
    ("RPI_PICO2_W-20260824-v1.29.0.uf2", "c49c7ed93eb7eeaaa78436b17bd4329e5d4ccbaebc1e79503ad75e0a29c4530e"),
];

/// Node.js for the emulator: `FABELICA_NODE`; else the computer's, 18 or later, the first on the
/// PATH or where its installers put it (an app started from the Finder has no shell's PATH:
/// Homebrew's folder is not on it); else the one fabelica downloaded into its data folder
/// (downloaded now if not yet, `downloading` said first: some 60 MB, once).
pub(super) fn node(downloading: &dyn Fn()) -> Result<std::path::PathBuf, String> {
    if let Some(n) = std::env::var_os("FABELICA_NODE") {
        return Ok(n.into());
    }
    let path: Vec<std::path::PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let usable = |p: &std::path::Path| {
        let v = crate::git::command(&p.to_string_lossy()).arg("--version").output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
        v.and_then(|v| v.trim().trim_start_matches('v').split('.').next()?.parse::<u32>().ok()).is_some_and(|major| major >= 18)
    };
    if let Some(n) = path.into_iter().chain(["/opt/homebrew/bin", "/usr/local/bin", r"C:\Program Files\nodejs"].map(std::path::PathBuf::from)).map(|d| d.join(NODE_EXE)).find(|p| p.is_file() && usable(p)) {
        return Ok(n);
    }
    let (_, _, file, sum) = NODE_BUILDS.iter().find(|b| b.0 == std::env::consts::OS && b.1 == std::env::consts::ARCH)
        .ok_or_else(|| format!("an MCU block's emulator needs Node.js 18 or later, and nodejs.org has no build for this computer ({} {}): name one in FABELICA_NODE", std::env::consts::OS, std::env::consts::ARCH))?;
    let ours = app_data().join(format!("node-{NODE_VERSION}")).join(NODE_EXE);
    // (one that does not run: damaged, cut short by a power cut or emptied by a virus scanner,
    // fetched again; whole, it is a build this computer's system does not run, said, not fetched
    // again each run)
    let foreign = || format!("the Node.js fabelica downloaded ({NODE_VERSION}) does not run on this computer's system: install a Node.js of 18 or later that does (nodejs.org), or name one in FABELICA_NODE");
    if ours.is_file() && !usable(&ours) {
        if intact(&ours) {
            return Err(foreign());
        }
        _ = std::fs::remove_file(&ours);
    }
    fetched(&format!("https://nodejs.org/dist/{NODE_VERSION}/{file}"), sum, &ours, downloading)
        .map_err(|e| format!("an MCU block's emulator needs Node.js 18 or later; this computer has none of those, and its download failed ({e}): install it from nodejs.org, or name one in FABELICA_NODE"))?;
    if !usable(&ours) {
        return Err(foreign());
    }
    Ok(ours)
}

/// MicroPython's official build for the Pico 2 (`w`: the Pico 2 W's), downloaded into fabelica's
/// data folder if it is not there yet.
pub(super) fn micropython(w: bool, downloading: &dyn Fn()) -> Result<std::path::PathBuf, String> {
    let (file, sum) = MICROPYTHON[w as usize];
    let ours = app_data().join("micropython").join(file);
    if ours.is_file() && firmware_fault(&ours).is_some() {
        _ = std::fs::remove_file(&ours);
    }
    fetched(&format!("https://micropython.org/resources/firmware/{file}"), sum, &ours, downloading)
        .map_err(|e| format!("MicroPython's download failed ({e}): name a firmware in the block's .mcu.json (\"firmware\": \"{file}\" from micropython.org, beside it)"))?;
    match firmware_fault(&ours) {
        Some(e) => Err(format!("{}: {e}", ours.display())),
        None => Ok(ours),
    }
}

/// The MicroPython debugger: GHI Electronics' RP2350 build of MicroPython 1.29 with its source-level
/// debugger (github.com/ghi-electronics/micropython-firmware-debugger, MIT), for the Pico 2 and the
/// Pico 2 W (without its WiFi); and the VS Code extension that debugs with it, Fab21's fork of GHI's
/// (rfc2217:// ports). Both from the fork's release, checked against their SHA-256.
pub(super) const DEBUGGER: (&str, &str) = ("micropython-rp2350-generic-v1.29.0-16-g201fc48cf9.uf2", "314ce1fee96eaba2b96416dadff781ee785240de7c157b8aa3db16a56f6a8cef");
pub(super) const DEBUGGER_VSIX: (&str, &str) = ("fab21.micropython-debugger-0.3.0.vsix", "56581f6fdb980ae082da99e326a0aca56255152663bc74031381f977ace1116b");
pub(super) const DEBUGGER_RELEASE: &str = "https://github.com/Fab21-Hochschule-Dusseldorf/micropython-vsc-extension/releases/download/v0.3.0";

/// The MicroPython debugger's firmware ([`DEBUGGER`]), downloaded into fabelica's data folder if it
/// is not there yet.
pub(super) fn debugger_firmware(downloading: &dyn Fn()) -> Result<std::path::PathBuf, String> {
    let (file, sum) = DEBUGGER;
    let ours = app_data().join("micropython").join(file);
    fetched(&format!("{DEBUGGER_RELEASE}/{file}"), sum, &ours, downloading)
        .map_err(|e| format!("the MicroPython debugger's download failed ({e}): put {file} (the fork's release, {DEBUGGER_RELEASE}) beside the .mcu.json and name it as its \"firmware\""))?;
    match firmware_fault(&ours) {
        Some(e) => Err(format!("{}: {e}", ours.display())),
        None => Ok(ours),
    }
}

/// VS Code's command line (`code`): on the PATH, else where its installers put it.
fn vscode_cli() -> Option<std::path::PathBuf> {
    let exe = if cfg!(windows) { "code.cmd" } else { "code" };
    let path: Vec<std::path::PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let home = std::env::var_os(if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" }).map(std::path::PathBuf::from).unwrap_or_default();
    let known: Vec<std::path::PathBuf> = if cfg!(target_os = "macos") {
        vec!["/Applications/Visual Studio Code.app/Contents/Resources/app/bin".into(), home.join("Applications/Visual Studio Code.app/Contents/Resources/app/bin")]
    } else if cfg!(windows) {
        vec![home.join(r"Programs\Microsoft VS Code\bin"), r"C:\Program Files\Microsoft VS Code\bin".into()]
    } else {
        vec!["/usr/bin".into(), "/usr/share/code/bin".into(), "/snap/bin".into()]
    };
    path.into_iter().chain(known).map(|d| d.join(exe)).find(|p| p.is_file())
}

/// A workspace's `.vscode/settings.json` (`text`, None: none yet) with the debugger's two ports, the
/// REPL at `port` and the debug channel at the next, its other settings kept; an error for one that
/// is no plain JSON object (VS Code takes comments in it, this does not: not written over).
pub(super) fn debugger_settings(text: Option<&str>, port: u16) -> Result<String, String> {
    let mut v: serde_json::Map<String, serde_json::Value> = match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => serde_json::from_str(t).map_err(|e| format!("its settings.json is no plain JSON ({e})"))?,
        None => serde_json::Map::new(),
    };
    v.insert("micropython-debugger.replPort".into(), format!("rfc2217://localhost:{port}").into());
    v.insert("micropython-debugger.debugPort".into(), format!("rfc2217://localhost:{}", port + 1).into());
    serde_json::to_string_pretty(&v).map(|t| t + "\n").map_err(|e| e.to_string())
}

/// A workspace's `.vscode/launch.json` (`text`, None: none yet) with a debug configuration of the
/// debugger's for `program` (the file the board runs as main.py; its folder is what goes onto the
/// board): its first one set to it, or one added. Lines that are a comment alone (the extension's own
/// launch.json has three) are dropped; an error for what is still no plain JSON.
pub(super) fn debugger_launch(text: Option<&str>, program: &str) -> Result<String, String> {
    let plain = text.map(|t| t.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n"));
    let mut v: serde_json::Value = match plain.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => serde_json::from_str(t).map_err(|e| format!("its launch.json is no plain JSON ({e})"))?,
        None => serde_json::json!({ "version": "0.2.0", "configurations": [] }),
    };
    let list = v.get_mut("configurations").and_then(|c| c.as_array_mut()).ok_or("its launch.json has no list of configurations")?;
    match list.iter_mut().find(|c| c["type"] == "micropython" && c["request"] == "launch") {
        Some(c) => c["program"] = program.into(),
        None => list.push(serde_json::json!({ "type": "micropython", "request": "launch", "name": "MicroPython: debug the block's program", "program": program })),
    }
    serde_json::to_string_pretty(&v).map(|t| t + "\n").map_err(|e| e.to_string())
}

/// A workspace's `.vscode/launch.json` (`text`, None: none yet) with VS Code's Cortex-Debug attached to
/// a C firmware's GDB server (fabelica#15: the chip's port + 1, `gdb_target`), the firmware's ELF
/// `executable` for its symbols and `gdb` for the debugger: its first such configuration set so, or
/// one added. Attach, not launch: the block has put the firmware on the chip, a launch would load it
/// again. Comment lines dropped as for [`debugger_launch`].
pub(super) fn gdb_launch(text: Option<&str>, executable: &str, gdb_target: &str, gdb: &str) -> Result<String, String> {
    let plain = text.map(|t| t.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n"));
    let mut v: serde_json::Value = match plain.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => serde_json::from_str(t).map_err(|e| format!("its launch.json is no plain JSON ({e})"))?,
        None => serde_json::json!({ "version": "0.2.0", "configurations": [] }),
    };
    let list = v.get_mut("configurations").and_then(|c| c.as_array_mut()).ok_or("its launch.json has no list of configurations")?;
    let ours = serde_json::json!({ "type": "cortex-debug", "request": "attach", "servertype": "external", "name": "fabelica: debug the block's C firmware", "gdbTarget": gdb_target, "executable": executable, "gdbPath": gdb, "cwd": "${workspaceFolder}" });
    match list.iter_mut().find(|c| c["type"] == "cortex-debug" && c["request"] == "attach" && c["servertype"] == "external") {
        Some(c) => ["gdbTarget", "executable", "gdbPath"].iter().for_each(|k| c[*k] = ours[*k].clone()),
        None => list.push(ours),
    }
    serde_json::to_string_pretty(&v).map(|t| t + "\n").map_err(|e| e.to_string())
}

/// VS Code made ready to debug the program of the block `.mcu.json` `path` names, its firmware the
/// MicroPython debugger: the debugger's extension ([`DEBUGGER_VSIX`], downloaded) and MicroPico (its
/// hints and completion) installed, the two ports in the folder's `.vscode/settings.json`. What was
/// done, to be said; what is left to do by hand in it too.
pub fn setup_vscode(path: &std::path::Path) -> Result<String, String> {
    let b = read_mcu(path).ok_or_else(|| format!("{}: no MCU block", path.display()))?;
    let m = b.mcu.ok_or("no MCU block")?;
    if !m.debugger && m.firmware.is_none() {
        return Err(format!("{}: its firmware is MicroPython without the debugger: choose \"MicroPython debugger\", or a C firmware of your own", b.class));
    }
    if m.firmware.as_deref().is_some_and(micropython_build) {
        return Err(format!("{}: its firmware is a MicroPython build: for VS Code choose \"MicroPython debugger\"", b.class));
    }
    if !m.debugger {
        return setup_vscode_c(&m);
    }
    let port = m.port.unwrap_or(2217);
    let mut done = vec![];
    let code = vscode_cli().ok_or("VS Code's command `code` was not found: install VS Code (on macOS in Applications), or put `code` on the PATH (its command Shell Command: Install 'code' command in PATH)")?;
    let run = |args: &[&std::ffi::OsStr]| -> Result<String, String> {
        let o = crate::git::command(&code.to_string_lossy()).args(args).output().map_err(|e| format!("{}: {e}", code.display()))?;
        let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        if o.status.success() { Ok(text) } else { Err(text.trim().to_string()) }
    };
    let (file, sum) = DEBUGGER_VSIX;
    let vsix = app_data().join("vscode").join(file);
    fetched(&format!("{DEBUGGER_RELEASE}/{file}"), sum, &vsix, &|| ()).map_err(|e| format!("the debugger's extension: its download failed ({e})"))?;
    let installed = run(&["--list-extensions".as_ref()]).unwrap_or_default().to_lowercase();
    run(&["--install-extension".as_ref(), vsix.as_os_str(), "--force".as_ref()]).map_err(|e| format!("the debugger's extension was not installed: {e}"))?;
    done.push(format!("the debugger installed in VS Code ({})", file.trim_end_matches(".vsix")));
    if installed.lines().any(|l| l.trim() == "paulober.pico-w-go") {
        done.push("MicroPico there already".into());
    } else {
        match run(&["--install-extension".as_ref(), "paulober.pico-w-go".as_ref()]) {
            Ok(_) => done.push("MicroPico installed".into()),
            Err(e) => done.push(format!("MicroPico not installed ({e}): install it in VS Code's Extensions")),
        }
    }
    if installed.lines().any(|l| l.trim() == "ghielectronics.micropython-debugger") {
        done.push("GHI's own debugger is installed too: uninstall it in VS Code's Extensions (both answer F5's MicroPython)".into());
    }
    let settings = m.dir.join(".vscode").join("settings.json");
    match debugger_settings(std::fs::read_to_string(&settings).ok().as_deref(), port) {
        Ok(text) => {
            std::fs::create_dir_all(m.dir.join(".vscode")).and_then(|_| std::fs::write(&settings, text)).map_err(|e| format!("{}: {e}", settings.display()))?;
            done.push(format!(".vscode/settings.json: the REPL at rfc2217://localhost:{port}, the debug channel at rfc2217://localhost:{}", port + 1));
        }
        Err(e) => done.push(format!(".vscode/settings.json not changed, {e}: add \"micropython-debugger.replPort\": \"rfc2217://localhost:{port}\" and \"micropython-debugger.debugPort\": \"rfc2217://localhost:{}\"", port + 1)),
    }
    // (the program F5 puts onto the board: the block's, else a main.py beside it)
    let program = match &m.program {
        Some(s) => s.strip_prefix(&m.dir).map_or_else(|_| s.to_string_lossy().into_owned(), |r| format!("${{workspaceFolder}}/{}", r.to_string_lossy().replace('\\', "/"))),
        None => "${workspaceFolder}/main.py".into(),
    };
    let launch = m.dir.join(".vscode").join("launch.json");
    match debugger_launch(std::fs::read_to_string(&launch).ok().as_deref(), &program) {
        Ok(text) => {
            std::fs::write(&launch, text).map_err(|e| format!("{}: {e}", launch.display()))?;
            done.push(format!(".vscode/launch.json: F5 debugs {program}"));
        }
        Err(e) => done.push(format!(".vscode/launch.json not changed, {e}: set its MicroPython configuration's \"program\" to \"{program}\"")),
    }
    done.push(format!("in VS Code, open this folder itself, {} (not one above it: the settings are its), run MicroPico: Initialize MicroPico project once (its hints); then run the diagram in Real time, set a breakpoint, F5", m.dir.display()));
    Ok(done.join("\n"))
}

/// [`setup_vscode`] for a C firmware (fabelica#15): VS Code's Cortex-Debug installed, and in the block's
/// folder a launch.json that attaches it to the block's GDB server, the ELF beside the `.uf2` (as the
/// pico-sdk builds them) for its symbols.
/// A firmware file of MicroPython (its name is in every build, in its banner), not a C firmware of one's own
fn micropython_build(firmware: &std::path::Path) -> bool {
    std::fs::read(firmware).is_ok_and(|b| b.windows(11).any(|w| w == b"MicroPython"))
}

fn setup_vscode_c(m: &McuSpec) -> Result<String, String> {
    let port = m.port.unwrap_or(2217) + 1;
    let code = vscode_cli().ok_or("VS Code's command `code` was not found: install VS Code (on macOS in Applications), or put `code` on the PATH (its command Shell Command: Install 'code' command in PATH)")?;
    let run = |args: &[&str]| -> Result<String, String> {
        let o = crate::git::command(&code.to_string_lossy()).args(args).output().map_err(|e| format!("{}: {e}", code.display()))?;
        let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        if o.status.success() { Ok(text) } else { Err(text.trim().to_string()) }
    };
    let installed = run(&["--list-extensions"]).unwrap_or_default().to_lowercase();
    let mut done = vec![];
    if installed.lines().any(|l| l.trim() == "marus25.cortex-debug") {
        done.push("Cortex-Debug there already".to_string());
    } else {
        run(&["--install-extension", "marus25.cortex-debug"]).map_err(|e| format!("Cortex-Debug was not installed: {e}"))?;
        done.push("Cortex-Debug installed in VS Code".into());
    }
    // (the Raspberry Pi Pico extension's own GDB, where it is there; else arm-none-eabi-gdb from the PATH)
    let pico = installed.lines().any(|l| l.trim() == "raspberry-pi.raspberry-pi-pico");
    let gdb = if pico { "${command:raspberry-pi-pico.getGDBPath}" } else { "arm-none-eabi-gdb" };
    let firmware = m.firmware.as_ref().ok_or("no firmware")?;
    let elf = firmware.with_extension("elf");
    let executable = elf.strip_prefix(&m.dir).map_or_else(|_| elf.to_string_lossy().into_owned(), |r| format!("${{workspaceFolder}}/{}", r.to_string_lossy().replace('\\', "/")));
    let launch = m.dir.join(".vscode").join("launch.json");
    match gdb_launch(std::fs::read_to_string(&launch).ok().as_deref(), &executable, &format!("localhost:{port}"), gdb) {
        Ok(text) => {
            std::fs::create_dir_all(m.dir.join(".vscode")).and_then(|_| std::fs::write(&launch, text)).map_err(|e| format!("{}: {e}", launch.display()))?;
            done.push(format!(".vscode/launch.json: F5 attaches to the chip's GDB server at localhost:{port}, the symbols from {executable}"));
        }
        Err(e) => done.push(format!(".vscode/launch.json not changed, {e}: add a cortex-debug configuration, request attach, servertype external, gdbTarget localhost:{port}")),
    }
    if !elf.exists() {
        done.push(format!("{} is not there yet: build the firmware (its ELF comes beside its .uf2)", elf.display()));
    }
    if !pico {
        done.push("the Raspberry Pi Pico extension is not installed: it builds the firmware and brings its GDB; without it arm-none-eabi-gdb has to be on the PATH".into());
    }
    done.push(format!("in VS Code, open this folder itself, {}; run the diagram in Real time, then F5: the chip stops, set breakpoints and continue", m.dir.display()));
    Ok(done.join("\n"))
}

/// `to`, downloaded from `url` if it is not there yet (`downloading` said first) and installed if
/// its SHA-256 is `sum` (an archive: its `bin/node`). One download at a time: blocks of two
/// windows' runs wait for the one.
pub(super) fn fetched(url: &str, sum: &str, to: &std::path::Path, downloading: &dyn Fn()) -> Result<(), String> {
    if to.is_file() {
        return Ok(());
    }
    downloading(); // (said before waiting for another window's download of it)
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if to.is_file() {
        return Ok(());
    }
    // (what a download that died left there, a day old: not another fabelica's under way)
    for e in to.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let stale = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a.as_secs() > 86_400));
        if stale && e.file_name().to_string_lossy().contains(".part") {
            _ = std::fs::remove_file(e.path());
        }
    }
    let bytes = download(url)?;
    install(&bytes, url.rsplit('/').next().unwrap_or(url), sum, to)
}

/// A file from the net, whole: at most 200 MB, given up after 15 minutes in all (a line that
/// trickles holds no start for good).
pub(super) fn download(url: &str) -> Result<Vec<u8>, String> {
    let host = url.split('/').nth(2).unwrap_or(url).to_string();
    tauri::async_runtime::block_on(async { tokio::time::timeout(std::time::Duration::from_secs(900), async {
        let mut r = http()?.get(url).send().await.map_err(|e| format!("{host} is not reached: {e}"))?;
        if !r.status().is_success() {
            return Err(format!("{host} answered {}", r.status().as_u16()));
        }
        let mut bytes = vec![];
        while let Some(c) = r.chunk().await.map_err(|e| format!("the download broke off: {e}"))? {
            if bytes.len() + c.len() > 200 << 20 {
                return Err("more than 200 MB".into());
            }
            bytes.extend_from_slice(&c);
        }
        Ok(bytes)
    }).await.unwrap_or_else(|_| Err("it took longer than 15 minutes".into())) })
}

/// Whether an installed download is as it was installed: its SHA-256 the one [`install`] noted.
fn intact(file: &std::path::Path) -> bool {
    use sha2::Digest;
    let noted = std::fs::read_to_string(file.with_extension("sha256")).unwrap_or_default();
    std::fs::read(file).is_ok_and(|b| sha2::Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect::<String>() == noted.trim())
}

/// A download (`file`: its name; a .tar.gz: Node.js's, of which its `bin/node` is taken) installed
/// as `to`, if its SHA-256 is `sum`: written aside and renamed, never half there; what it installed
/// noted beside it (`.sha256`, [`intact`]).
pub(super) fn install(bytes: &[u8], file: &str, sum: &str, to: &std::path::Path) -> Result<(), String> {
    use sha2::Digest;
    let got: String = sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    if got != sum {
        return Err(format!("{file} is not the one published (its SHA-256 is {got})"));
    }
    let dir = to.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let part = dir.join(format!(".{file}.part{}", std::process::id()));
    let written = if file.ends_with(".tar.gz") {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
        tar.set_preserve_mtime(false); // (written now: no stale part to another's cleanup)
        let mut found = false;
        for e in tar.entries().map_err(|e| e.to_string())? {
            let mut e = e.map_err(|e| e.to_string())?;
            if e.path().map_err(|e| e.to_string())?.ends_with("bin/node") {
                e.unpack(&part).map_err(|e| e.to_string())?; // (its mode too: executable)
                found = true;
                break;
            }
        }
        if found { Ok(()) } else { Err(format!("{file} holds no bin/node")) }
    } else {
        std::fs::write(&part, bytes).map_err(|e| e.to_string())
    };
    // (another fabelica's download there meanwhile, its node.exe running: that one stays; a
    // virus scanner holding the new file a moment: tried again)
    let rename = || {
        for tries in 0.. {
            match std::fs::rename(&part, to) {
                Ok(()) => return Ok(()),
                Err(_) if to.is_file() => return Ok(()),
                Err(_) if tries < 10 => std::thread::sleep(std::time::Duration::from_millis(200)),
                Err(e) => return Err(format!("{}: {e}", to.display())),
            }
        }
        unreachable!()
    };
    // (the file's own SHA-256 noted, for a check of it that needs no download)
    let noted = written.and_then(|()| {
        use sha2::Digest;
        let b = std::fs::read(&part).map_err(|e| e.to_string())?;
        std::fs::write(to.with_extension("sha256"), sha2::Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect::<String>()).map_err(|e| e.to_string())
    });
    let done = noted.and_then(|()| rename());
    _ = std::fs::remove_file(&part);
    done
}

impl McuStepper {
    /// The block `inst`'s chip of run `run`, from power-on, running `firmware` ([`check`]) in
    /// `node` ([`node`]).
    /// `keep`: it serves its USB serial (a board's, or at the port its `.mcu.json` names) and keeps a
    /// board's flash; only one chip of a class may at a time (a second would find the port taken, and
    /// the last to end would write its flash over the other's), not a preview's.
    /// `avoid`: the ports other blocks of the run name, which one that names none does not take.
    pub(super) fn start(inst: &str, m: &McuSpec, firmware: &std::path::Path, node: &std::path::Path, run: u64, born: f64, keep: bool, avoid: &[u16]) -> Result<McuStepper, String> {
        Self::start_from(inst, m, firmware, node, run, born, keep, avoid, None)
    }

    /// [`start`](Self::start) from a state the chip was in (a snapshot's, fabelica#18): its program
    /// going on where it was, its clock its own; `born` then that long before the snapshot's time.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn start_from(inst: &str, m: &McuSpec, firmware: &std::path::Path, node: &std::path::Path, run: u64, born: f64, keep: bool, avoid: &[u16], state: Option<&std::path::Path>) -> Result<McuStepper, String> {
        // (the bridge, its network module and the emulator as files, so the one requires the
        // others: in the user's own data folder, not a temporary one other users share; each
        // written where it is not as this build has it, aside and renamed: blocks starting at once
        // never read a half-written file)
        let dir = app_data().join(format!("mcu-{}", env!("CARGO_PKG_VERSION")));
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let put = |name: &str, text: &str| {
            if std::fs::read(dir.join(name)).is_ok_and(|b| b == text.as_bytes()) {
                return Ok(());
            }
            let tmp = dir.join(format!(".{name}.{}.{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
            std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, dir.join(name))).inspect_err(|_| _ = std::fs::remove_file(&tmp))
        };
        std::fs::create_dir_all(&dir).and_then(|_| put("mcu_bridge.js", BRIDGE)).and_then(|_| put("mcu_net.js", NET)).and_then(|_| put("rp2350js.cjs", RP2350JS))
            .map_err(|e| format!("MCU block {inst}: {}: {e}", dir.display()))?;
        let lib = std::env::var_os("FABELICA_RP2350JS").map(|d| std::path::PathBuf::from(d).join("dist/cjs/index.js")).unwrap_or_else(|| dir.join("rp2350js.cjs"));
        let pins = |v: &[u32]| if v.is_empty() { "-".to_string() } else { v.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",") };
        let script = m.script.as_ref().map_or("-".into(), |s| s.as_os_str().to_owned());
        // (no console window on Windows, as git's; no NODE_OPTIONS of the user's, a debugger's
        // --inspect-brk would hold it before it answers)
        // (its USB serial as a terminal device too, where it serves it: macOS and Linux)
        #[cfg(unix)]
        let (tty, tty_said) = match (keep && m.serves()).then(|| Tty::open(m.flash.file_stem().map_or("mcu".into(), |c| c.to_string_lossy().into_owned()).as_str())) {
            Some(Ok(t)) => (Some(t), None),
            Some(Err(e)) => (None, Some(format!("its USB serial as no terminal device: {e}"))),
            None => (None, None),
        };
        let mut command = crate::git::command(&node.to_string_lossy());
        #[cfg(unix)]
        if let Some(t) = &tty {
            command.env("FABELICA_MCU_TTY", &t.link).env("FABELICA_MCU_TTY_SOCK", &t.sock);
        }
        let mut child = command
            .arg(dir.join("mcu_bridge.js")).arg(&lib).arg(firmware).arg(pins(&m.ins)).arg(pins(&m.outs)).arg(script).arg(m.network.as_deref().unwrap_or("-")).args(modules(m))
            .env_remove("NODE_OPTIONS")
            // (its USB serial served on this port, RFC 2217; its flash kept in this file: fabelica#14)
            // (served where it is a board or names its port, its class's first chip only: a program's
            // chip no other program on this computer reaches unasked; `-` none, empty 2217 or the next free)
            .env("FABELICA_MCU_PORT", if !keep || !m.serves() { "-".to_string() } else { m.port.map_or(String::new(), |p| p.to_string()) })
            // (a firmware of one's own, a C build: a GDB server beside its USB serial, at the next port, fabelica#15;
            // not for a MicroPython build named by its file, the debugger's among them: its debug channel is there)
            .env("FABELICA_MCU_GDB", if m.firmware.is_some() && !m.debugger && !micropython_build(firmware) { "1" } else { "" })
            // (this computer's ports forwarded to the chip's, fabelica#17: its class's first chip only, as its USB serial)
            .env("FABELICA_MCU_FORWARD", if keep { m.forward.iter().map(|(a, h, c)| format!("{a}:{h}:{c}")).collect::<Vec<_>>().join(",") } else { String::new() })
            .env("FABELICA_MCU_STEPPING", &m.stepping)
            .env("FABELICA_MCU_BOARD", &m.board)
            .env("FABELICA_MCU_VCD", if m.vcd { m.dir.join(format!("{inst}.vcd")).into_os_string() } else { Default::default() })
            .env("FABELICA_MCU_AVOID", avoid.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(","))
            .env("FABELICA_MCU_FLASH", if m.script.is_none() && keep { m.flash.as_os_str() } else { std::ffi::OsStr::new("") })
            .env("FABELICA_MCU_STATE", state.map_or(std::ffi::OsStr::new(""), |s| s.as_os_str()))
            .env("FABELICA_MCU_DEVICES", serde_json::Value::from(m.devices.iter().map(|d| serde_json::json!({"kind": d.kind, "bus": d.bus, "pins": d.pins})).collect::<Vec<_>>()).to_string())
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
            .spawn().map_err(|e| format!("MCU block {inst}: {}: {e}", node.display()))?;
        let (Some(input), Some(output), Some(err)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else { return Err(format!("MCU block {inst}: no pipes to node")) };
        let child = Arc::new(Mutex::new(child));
        CHIPS.lock().unwrap_or_else(|e| e.into_inner()).push((run, child.clone()));
        let said = Arc::new(Mutex::new(vec![]));
        let reader = { let to = said.clone(); std::thread::spawn(move || read_lines(err, &to)) };
        let files = m.script.iter().map(|s| ("<stdin>".to_string(), shown(m, s)))
            // (a module as the chip names it in a traceback: its path from the program's folder, `lib/pid.py`)
            .chain(modules(m).iter().filter_map(|p| Some((p.strip_prefix(m.script.as_ref()?.parent()?).ok()?.to_string_lossy().replace('\\', "/"), shown(m, p)))))
            .collect();
        #[cfg(unix)]
        if let Some(t) = &tty {
            LINKS.lock().unwrap_or_else(|e| e.into_inner()).push((run, t.link.clone(), t.device.clone()));
        }
        let mut me = McuStepper { child, input: Some(input), output: std::io::BufReader::new(output), said, reader: Some(reader), firmware: firmware.to_path_buf(), files, born, keep, #[cfg(unix)] tty, shown: vec![] };
        #[cfg(unix)]
        if let Some(t) = &me.tty {
            me.tell(format!("USB serial on {} too ({}): mpremote connect {} repl", t.link.display(), t.device, t.link.display()));
        } else if let Some(e) = tty_said {
            me.tell(e);
        }
        match me.line().map_err(|e| format!("MCU block {inst}: {e}"))?.as_str() {
            "ready" => Ok(me),
            other => Err(format!("MCU block {inst}: the emulator did not start ({other})")),
        }
    }

    /// Its chip's state written to `file` between two steps (a snapshot's, fabelica#18): its own and
    /// its bridge's, as [`start_from`](Self::start_from) takes them.
    pub(super) fn save(&mut self, file: &std::path::Path) -> Result<(), String> {
        let input = self.input.as_mut().ok_or("its emulator was ended")?;
        writeln!(input, "save {}", file.display()).map_err(|e| e.to_string())?;
        match self.line()?.as_str() {
            "saved" => Ok(()),
            other => Err(other.strip_prefix("not saved: ").unwrap_or(other).to_string()),
        }
    }

    /// Its end, once its run is: its input closed, the emulator lets go of what it says and ends
    /// (ended after a second if it does not), all it said read. What it said since the last
    /// [`said`](Self::said), its last lines among it.
    pub(super) fn finish(&mut self) -> Vec<String> {
        drop(self.input.take());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while std::time::Instant::now() < until && self.child.lock().unwrap_or_else(|e| e.into_inner()).try_wait().ok().flatten().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        _ = self.child.lock().unwrap_or_else(|e| e.into_inner()).kill();
        if let Some(r) = self.reader.take() {
            _ = r.join();
        }
        #[cfg(unix)]
        drop(self.tty.take());
        self.said()
    }

    /// A line of the run's for its log, among what the chip says.
    pub(super) fn tell(&self, line: String) {
        self.said.lock().unwrap_or_else(|e| e.into_inner()).push(line);
    }

    /// What the chip and its emulator said since the last call, line by line.
    pub(super) fn said(&mut self) -> Vec<String> {
        let mut said = std::mem::take(&mut *self.said.lock().unwrap_or_else(|e| e.into_inner()));
        for l in said.iter_mut().filter(|l| l.contains("File \"")) {
            for (chip, host) in &self.files {
                for name in [format!("File \"{chip}\""), format!("File \"/{chip}\"")] {
                    if l.contains(&name) {
                        *l = l.replace(&name, &format!("File \"{host}\""));
                    }
                }
            }
        }
        said
    }

    fn line(&mut self) -> Result<String, String> {
        let mut l = String::new();
        match self.output.read_line(&mut l) {
            Ok(0) => {
                // (its last words: what it said before it ended, all of it read; a chip given up
                // by its run's watchdog ends so too)
                if let Some(r) = self.reader.take() {
                    _ = r.join();
                }
                // (its last lines in the error; those before them stay for the log)
                let mut said = self.said();
                let last = said.split_off(said.len().saturating_sub(12));
                *self.said.lock().unwrap_or_else(|e| e.into_inner()) = said;
                Err(match last.len() {
                    0 => "its emulator ended".into(),
                    _ => format!("its emulator ended: {}", last.join("\n")),
                })
            }
            Ok(_) => Ok(l.trim().to_string()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Runs the chip to `t_ns` after power-on with these inputs held; its outputs' mean voltages,
    /// then each input pin's pad, [`PAD`]'s four numbers, then each output pin's [`OUT_PAD`].
    pub(super) fn step(&mut self, t_ns: u64, ins: &[f64]) -> Result<Vec<f64>, String> {
        // (an infinite or NaN input as a voltage beyond the rails: the pin clamps it; within 1e15, a bus
        // part's whole numbers exact, a DS18B20's 32-bit Serial)
        let vs: Vec<String> = ins.iter().map(|v| v.clamp(-1e15, 1e15).to_string()).collect();
        let input = self.input.as_mut().ok_or("its emulator was ended")?;
        writeln!(input, "step {t_ns} {}", vs.join(" ")).map_err(|e| e.to_string())?;
        // (before its numbers, a line for each display whose picture changed: `display <k> <hex>`)
        loop {
            let line = self.line()?;
            let Some((k, hex)) = line.strip_prefix("display ").and_then(|r| r.split_once(' ')) else {
                return line.split_whitespace().map(|v| v.parse::<f64>().map_err(|e| e.to_string())).collect();
            };
            let bytes = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
            self.shown.push((k.parse().map_err(|_| format!("its bridge said {line:.40}"))?, bytes));
        }
    }
}

impl Drop for McuStepper {
    fn drop(&mut self) {
        {
            let mut c = self.child.lock().unwrap_or_else(|e| e.into_inner());
            _ = c.kill();
            _ = c.wait();
        }
        CHIPS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(_, c)| !Arc::ptr_eq(c, &self.child));
    }
}

/// What the emulator says on stderr, line by line as it comes, whatever its bytes (UTF-8, else
/// as near as it goes): a line ends at \n, \r\n or a lone \r (a program's `print(x, end="\r")`);
/// one that does not end is said at its end, or once it is 2000 bytes long.
pub(super) fn read_lines(from: impl std::io::Read, to: &Mutex<Vec<String>>) {
    let (mut line, mut cr) = (Vec::new(), false);
    let say = |line: &mut Vec<u8>| to.lock().unwrap_or_else(|e| e.into_inner()).push(String::from_utf8_lossy(&std::mem::take(line)).into_owned());
    let mut from = std::io::BufReader::new(from);
    loop {
        let buf = match from.fill_buf() {
            Ok([]) => break,
            Ok(b) => b.to_vec(),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        from.consume(buf.len());
        for b in buf {
            match b {
                b'\n' if cr => cr = false, // (\r\n: said at the \r)
                b'\n' | b'\r' => {
                    say(&mut line);
                    cr = b == b'\r';
                }
                _ => {
                    cr = false;
                    line.push(b);
                    if line.len() >= 2000 {
                        // (cut where a character ends: one cut in two would be two U+FFFD)
                        let cut = match std::str::from_utf8(&line) {
                            Err(e) if e.error_len().is_none() => e.valid_up_to(),
                            _ => line.len(),
                        };
                        let rest = line.split_off(cut);
                        say(&mut line);
                        line = rest;
                    }
                }
            }
        }
    }
    if !line.is_empty() {
        say(&mut line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// A packet of GDB's remote protocol sent, and the reply read (the acks before it passed over)
    fn ask(s: &mut std::net::TcpStream, cmd: &str) -> String {
        let sum = cmd.bytes().fold(0u8, |a, b| a.wrapping_add(b));
        s.write_all(format!("${cmd}#{sum:02x}").as_bytes()).unwrap();
        reply(s).unwrap()
    }

    /// The next packet GDB's server sends, acked; None if none came before the socket's read timeout
    fn reply(s: &mut std::net::TcpStream) -> Option<String> {
        let mut b = [0u8; 1];
        loop {
            s.read_exact(&mut b).ok()?;
            if b[0] == b'$' {
                break;
            }
        }
        let mut body = vec![];
        loop {
            s.read_exact(&mut b).unwrap();
            if b[0] == b'#' {
                break;
            }
            body.push(b[0]);
        }
        let mut sum = [0u8; 2];
        s.read_exact(&mut sum).unwrap();
        s.write_all(b"+").unwrap();
        Some(String::from_utf8(body).unwrap())
    }

    /// A 32-bit word of the chip's memory, read over GDB (little-endian hex)
    fn word(s: &mut std::net::TcpStream, at: u32) -> u32 {
        let hex = ask(s, &format!("m{at:x},4"));
        u32::from_le_bytes(std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()))
    }

    #[test]
    fn cortex_debug_is_attached_to_the_chip_s_gdb_server() {
        let l = |t: Option<&str>| serde_json::from_str::<serde_json::Value>(&gdb_launch(t, "${workspaceFolder}/dimmer_c/dimmer_c.elf", "localhost:2218", "arm-none-eabi-gdb").unwrap()).unwrap();
        let fresh = l(None);
        let c = &fresh["configurations"][0];
        assert_eq!((c["type"].as_str(), c["request"].as_str(), c["servertype"].as_str(), c["gdbTarget"].as_str()), (Some("cortex-debug"), Some("attach"), Some("external"), Some("localhost:2218")));
        // (one of the user's own kept beside it, ours set anew, comment lines dropped)
        let theirs = "{\n  // mine\n  \"version\": \"0.2.0\",\n  \"configurations\": [\n    {\"type\": \"python\", \"request\": \"launch\", \"name\": \"Py\"},\n    {\"type\": \"cortex-debug\", \"request\": \"attach\", \"servertype\": \"external\", \"name\": \"Mine\", \"gdbTarget\": \"localhost:9\", \"showDevDebugOutput\": \"raw\"}\n  ]\n}";
        let kept = l(Some(theirs));
        let c = &kept["configurations"][1];
        assert_eq!((kept["configurations"].as_array().unwrap().len(), c["name"].as_str(), c["gdbTarget"].as_str(), c["showDevDebugOutput"].as_str()), (2, Some("Mine"), Some("localhost:2218"), Some("raw")));
        assert!(gdb_launch(Some("{ /* mine */ }"), "x", "y", "z").unwrap_err().contains("no plain JSON"));
    }

    #[test]
    fn forwarded_ports_are_read() {
        let dir = std::env::temp_dir().join(format!("fabelica-forward-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let read = |v: serde_json::Value| {
            std::fs::write(dir.join("W.mcu.json"), v.to_string()).unwrap();
            read_mcu(&dir.join("W.mcu.json")).and_then(|b| b.mcu).unwrap()
        };
        let m = read(serde_json::json!({"board": "Pico 2 W", "network": "nat", "forward": ["8080:80", "0.0.0.0:5020:502"]}));
        assert_eq!((m.forward.clone(), m.error.clone()), (vec![("127.0.0.1".to_string(), 8080, 80), ("0.0.0.0".to_string(), 5020, 502)], None));
        // (a port below 1024 of this computer's, no number, a network to none, no list: each said)
        let bad = read(serde_json::json!({"board": "Pico 2 W", "network": "nat", "forward": ["80:80", "x:1", "8080"]}));
        assert!(bad.forward.is_empty() && bad.error.as_deref().is_some_and(|e| e.matches("is no forwarded port").count() == 3), "{:?}", bad.error);
        assert!(read(serde_json::json!({"board": "Pico 2 W", "forward": ["8080:80"]})).error.unwrap().contains("needs the network nat"));
        assert!(read(serde_json::json!({"board": "Pico 2 W", "network": "nat", "forward": "8080:80"})).error.unwrap().contains("a list of ports"));
        // (the Properties panel's round trip: the key kept as written, an empty list no key)
        let path = dir.join("W.mcu.json");
        std::fs::write(&path, r#"{"board": "Pico 2 W", "network": "nat", "forward": ["8080:80"]}"#).unwrap();
        let mut cfg = mcu_config(&path).unwrap();
        assert_eq!(cfg["forward"], serde_json::json!(["8080:80"]));
        cfg["forward"] = serde_json::json!([]);
        set_mcu_config(&path, &cfg).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("forward"));
        std::fs::remove_dir_all(dir).ok();
    }

    /// A Pico 2 W's web server reached from this computer by a forwarded port (fabelica#17): the
    /// example PicoWebServer's program, this computer's port to the chip's 80, a browser's GET and
    /// /off answered while the chip steps. Needs FABELICA_MPY_W_FIRMWARE (RPI_PICO2_W-*.uf2); without
    /// it it is skipped.
    #[test]
    fn a_pico_2_w_serves_a_page_through_a_forwarded_port() {
        let Some(fw) = std::env::var_os("FABELICA_MPY_W_FIRMWARE") else {
            eprintln!("a_pico_2_w_serves_a_page_through_a_forwarded_port: skipped (FABELICA_MPY_W_FIRMWARE)");
            return;
        };
        let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
        let mut m = read_mcu(&examples.join("WebPico.mcu.json")).and_then(|b| b.mcu).unwrap();
        assert_eq!(m.error, None);
        let port = 43000 + (std::process::id() % 2000) as u16;
        m.forward = vec![("127.0.0.1".into(), port, 80)];
        let node = node(&|| ()).unwrap();
        let mut chip = McuStepper::start("pico", &m, std::path::Path::new(&fw), &node, 1, 0.0, true, &[]).unwrap();
        let get = move |path: &'static str| std::thread::spawn(move || -> Option<String> {
            for _ in 0..600 {
                if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", port)) {
                    s.set_read_timeout(Some(std::time::Duration::from_secs(20))).ok()?;
                    s.write_all(format!("GET {path} HTTP/1.0\r\n\r\n").as_bytes()).ok()?;
                    let mut page = String::new();
                    if s.read_to_string(&mut page).is_ok() && !page.is_empty() {
                        return Some(page);
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            None
        });
        let ms = 1_000_000u64;
        let mut k = 0;
        let mut step_until = |chip: &mut McuStepper, done: &dyn Fn() -> bool| {
            while !done() && k < 60_000 {
                k += 10;
                chip.step(k * ms, &[1.65]).unwrap();
            }
        };
        let first = get("/");
        step_until(&mut chip, &|| first.is_finished());
        let page = first.join().unwrap().expect("no page");
        assert!(page.starts_with("HTTP/1.0 200 OK") && page.contains("Knob: 50 %") && page.contains("LED: on"), "{page}");
        let off = get("/off");
        step_until(&mut chip, &|| off.is_finished());
        assert!(off.join().unwrap().is_some_and(|p| p.contains("LED: off")));
        let said = chip.said();
        assert!(said.iter().any(|l| l.contains(&format!("port {port} on localhost forwarded to the chip's port 80"))), "{said:?}");
        assert!(said.iter().any(|l| l == "LED off from 10.0.2.2"), "{said:?}");
        chip.finish();
    }

    /// A W5500-EVB-Pico2 (fabelica#26): MicroPython's WIZNET5K driver on the emulated W5500 (socket 0 in
    /// MACRAW, lwIP on the chip) gets 10.0.2.15 by DHCP and serves a page through a forwarded port.
    /// Needs FABELICA_MPY_W5500_FIRMWARE (a MicroPython build for the board); without it it is skipped.
    #[test]
    fn a_w5500_board_serves_a_page_over_ethernet() {
        let Some(fw) = std::env::var_os("FABELICA_MPY_W5500_FIRMWARE") else {
            eprintln!("a_w5500_board_serves_a_page_over_ethernet: skipped (FABELICA_MPY_W5500_FIRMWARE)");
            return;
        };
        let dir = std::env::temp_dir().join(format!("fabelica-w5500-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.py"), "import network, socket, time\nnic = network.WIZNET5K()\nnic.active(True)\nwhile not nic.isconnected():\n    time.sleep_ms(50)\nprint('address', nic.ifconfig()[0])\ns = socket.socket()\ns.bind(('0.0.0.0', 80))\ns.listen(1)\nwhile True:\n    c, a = s.accept()\n    c.recv(512)\n    c.send(b'HTTP/1.0 200 OK\\r\\n\\r\\nW5500 from ' + a[0].encode())\n    c.close()\n").unwrap();
        let port = 45000 + (std::process::id() % 2000) as u16;
        std::fs::write(dir.join("Eth.mcu.json"), serde_json::json!({"board": "W5500-EVB-Pico2", "firmware": fw.to_string_lossy(), "program": "main.py", "network": "nat", "forward": [format!("{port}:80")]}).to_string()).unwrap();
        let m = read_mcu(&dir.join("Eth.mcu.json")).and_then(|b| b.mcu).unwrap();
        assert_eq!(m.error, None);
        let node = node(&|| ()).unwrap();
        let mut chip = McuStepper::start("eth", &m, std::path::Path::new(&fw), &node, 1, 0.0, true, &[]).unwrap();
        // (a deadline, not a number of tries: a connection the chip never answers waits out its timeout)
        let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let get = std::thread::spawn(move || -> Option<String> {
            while std::time::Instant::now() < end {
                if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", port)) {
                    s.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok()?;
                    s.write_all(b"GET / HTTP/1.0\r\n\r\n").ok()?;
                    let mut page = String::new();
                    if s.read_to_string(&mut page).is_ok() && !page.is_empty() {
                        return Some(page);
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            None
        });
        let mut k = 0u64;
        while !get.is_finished() && k < 60_000 {
            k += 10;
            chip.step(k * 1_000_000, &[]).unwrap();
        }
        let said = chip.said();
        let page = get.join().unwrap();
        assert!(page.as_deref().is_some_and(|p| p.starts_with("HTTP/1.0 200 OK") && p.ends_with("W5500 from 10.0.2.2")), "{page:?} {said:?}");
        assert!(said.iter().any(|l| l == "address 10.0.2.15"), "{said:?}");
        chip.finish();
        std::fs::remove_dir_all(dir).ok();
    }

    /// A W5500-EVB-Pico2's own TCP/IP (fabelica#26), as WIZnet's ioLibrary uses it (a MicroPython built
    /// without lwIP, its sockets the W5500's): a TCP connection to this computer (10.0.2.2), a UDP datagram
    /// there and its answer back, and a TCP server on the chip reached through a forwarded port. Needs
    /// FABELICA_MPY_W5500_SOCK_FIRMWARE (such a build); without it it is skipped.
    #[test]
    fn a_w5500_s_own_sockets_reach_this_computer() {
        let Some(fw) = std::env::var_os("FABELICA_MPY_W5500_SOCK_FIRMWARE") else {
            eprintln!("a_w5500_s_own_sockets_reach_this_computer: skipped (FABELICA_MPY_W5500_SOCK_FIRMWARE)");
            return;
        };
        let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let udp = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let (tp, up) = (tcp.local_addr().unwrap().port(), udp.local_addr().unwrap().port());
        std::thread::spawn(move || {
            let (mut c, _) = tcp.accept().unwrap();
            let mut b = [0u8; 64];
            let n = c.read(&mut b).unwrap();
            c.write_all(&[b"pong:", &b[..n]].concat()).unwrap();
        });
        std::thread::spawn(move || {
            let mut b = [0u8; 64];
            let (n, from) = udp.recv_from(&mut b).unwrap();
            udp.send_to(&[b"echo:", &b[..n]].concat(), from).unwrap();
        });
        let dir = std::env::temp_dir().join(format!("fabelica-w5500-sock-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.py"), format!("import network, socket\nnic = network.WIZNET5K()\nnic.active(True)\nnic.ifconfig(('10.0.2.15', '255.255.255.0', '10.0.2.2', '10.0.2.3'))\ns = socket.socket()\ns.connect(('10.0.2.2', {tp}))\ns.send(b'ping')\nprint('tcp', s.recv(64))\ns.close()\nu = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)\nu.sendto(b'udp', ('10.0.2.2', {up}))\nprint('udp', u.recvfrom(64))\nu.close()\nsrv = socket.socket()\nsrv.bind(('0.0.0.0', 80))\nsrv.listen(1)\nwhile True:\n    c, a = srv.accept()\n    c.recv(512)\n    c.send(b'HTTP/1.0 200 OK\\r\\n\\r\\nW5500 sockets')\n    c.close()\n")).unwrap();
        let port = 46000 + (std::process::id() % 2000) as u16;
        std::fs::write(dir.join("Eth.mcu.json"), serde_json::json!({"board": "W5500-EVB-Pico2", "firmware": fw.to_string_lossy(), "program": "main.py", "network": "nat", "forward": [format!("{port}:80")]}).to_string()).unwrap();
        let m = read_mcu(&dir.join("Eth.mcu.json")).and_then(|b| b.mcu).unwrap();
        assert_eq!(m.error, None);
        let node = node(&|| ()).unwrap();
        let mut chip = McuStepper::start("eth", &m, std::path::Path::new(&fw), &node, 1, 0.0, true, &[]).unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let get = std::thread::spawn(move || -> Option<String> {
            while std::time::Instant::now() < end {
                if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", port)) {
                    s.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok()?;
                    s.write_all(b"GET / HTTP/1.0\r\n\r\n").ok()?;
                    let mut page = String::new();
                    if s.read_to_string(&mut page).is_ok() && !page.is_empty() {
                        return Some(page);
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            None
        });
        let mut k = 0u64;
        while !get.is_finished() && k < 60_000 {
            k += 10;
            chip.step(k * 1_000_000, &[]).unwrap();
        }
        let said = chip.said();
        let page = get.join().unwrap();
        assert!(page.as_deref().is_some_and(|p| p.ends_with("W5500 sockets")), "{page:?} {said:?}");
        assert!(said.iter().any(|l| l == "tcp b'pong:ping'") && said.iter().any(|l| l == &format!("udp (b'echo:udp', ('10.0.2.2', {up}))")), "{said:?}");
        chip.finish();
        std::fs::remove_dir_all(dir).ok();
    }

    /// The example PicoLedDimmerC's C firmware debugged over GDB (fabelica#15): the chip stops when GDB
    /// connects, its clock stands while the model runs on, and a breakpoint at the timer's interrupt
    /// handler (the pico-sdk's RAM vector table at 0x20000000: its alarm 3, sleep_ms's) stops it there
    /// within a sleep. Needs node (downloaded once); without it it is skipped.
    #[test]
    fn a_c_firmware_is_debugged_over_gdb() {
        let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
        let mut m = read_mcu(&examples.join("DimmerCPico.mcu.json")).and_then(|b| b.mcu).unwrap();
        let Ok(node) = node(&|| ()) else {
            eprintln!("a_c_firmware_is_debugged_over_gdb: skipped (no node)");
            return;
        };
        let port = 41000 + (std::process::id() % 2000) as u16 * 2;
        m.port = Some(port);
        m.flash = std::env::temp_dir().join(format!("fabelica-gdb-{}.flash", std::process::id()));
        let fw = m.firmware.clone().unwrap();
        let mut chip = McuStepper::start("pico", &m, &fw, &node, 1, 0.0, true, &[]).unwrap();
        let ms = 1_000_000u64;
        let ins = [1.65, 3.3]; // (the knob at half, the button released)
        for k in 1..=100 {
            chip.step(k * ms, &ins).unwrap();
        }
        assert!(chip.said().iter().any(|l| l.contains(&format!("GDB server on localhost:{}", port + 1))));
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port + 1)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
        assert!(ask(&mut s, "?").starts_with("T05"));
        // (its timer, TIMER0's TIMERAWL: what the chip's time is)
        let t0 = word(&mut s, 0x400b_0028);
        for k in 101..=200 {
            chip.step(k * ms, &ins).unwrap();
        }
        assert_eq!(word(&mut s, 0x400b_0028), t0, "the chip's clock ran on while it stood");
        let handler = word(&mut s, 0x2000_004c) & !1;
        assert!((0x1000_0000..0x1040_0000).contains(&handler), "{handler:#x}");
        assert_eq!(ask(&mut s, &format!("Z0,{handler:x},2")), "OK");
        s.write_all(b"$c#63").unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_millis(20))).unwrap();
        let mut stopped = None;
        for k in 201..=300 {
            chip.step(k * ms, &ins).unwrap();
            if let Some(r) = reply(&mut s).filter(|r| r.starts_with("T05")) {
                stopped = Some(k);
                break;
            }
        }
        // (stopped within a sleep of 20 ms, at the handler; the chip's time run on by no more than the model's)
        let k = stopped.expect("the breakpoint was not hit");
        assert!(k <= 230, "{k}");
        s.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
        let pc = u32::from_str_radix(&ask(&mut s, "p0f"), 16).map(u32::swap_bytes).unwrap();
        assert_eq!(pc, handler);
        let t1 = word(&mut s, 0x400b_0028);
        assert!(t1 > t0 && t1 - t0 <= (k - 200) as u32 * 1000, "{t0} {t1}");
        assert_eq!(ask(&mut s, &format!("z0,{handler:x},2")), "OK");
        assert_eq!(ask(&mut s, "D"), "OK");
        drop(s);
        for k in 301..=320 {
            chip.step(k * ms, &ins).unwrap();
        }
        chip.finish();
        std::fs::remove_file(&m.flash).ok();
    }
}
