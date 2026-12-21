//! The code export: a diagram's controllers and logic as C, as Structured Text or as PLCopen XML,
//! by rumoca's GALEC algorithm code (st.rs and plcopen.rs print the latter two).

use super::*;

/// What a diagram's code is exported as (`export_code`): "c" or "st".
#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CodeTarget {
    /// C99 for a microcontroller (rumoca's embedded-c-galec: a state struct, startup and dostep,
    /// no malloc, MISRA-minded; its Reals floats)
    C,
    /// The same C in double precision, for a processor with a floating-point unit of 64 bits
    /// (rumoca's embedded-c-galec-binary64)
    C64,
    /// IEC 61131-3 Structured Text: a FUNCTION_BLOCK, its Reals LREALs (st.rs)
    St,
    /// The same Structured Text as a PLCopen XML project, with an example program that calls the
    /// block, and notes on what stays to do by hand (plcopen.rs)
    Plcopen,
    /// The C as a native MicroPython module for a Raspberry Pi Pico 2 (`natmod`): the C, a wrapper
    /// that makes its inputs, outputs and parameters Python's, and a Makefile that builds the .mpy
    Mpy,
}

impl std::str::FromStr for CodeTarget {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "c" => Ok(CodeTarget::C),
            "c64" => Ok(CodeTarget::C64),
            "st" => Ok(CodeTarget::St),
            "plcopen" => Ok(CodeTarget::Plcopen),
            "mpy" => Ok(CodeTarget::Mpy),
            t => Err(format!("no code export as {t}: c, c64, st, plcopen or mpy")),
        }
    }
}

/// A rumoca error in words: a list of diagnostics (a GALEC projection's refusal) each its message.
/// What rumoca said, each diagnostic with where it is (`place`: its source's name, text and the
/// byte it starts at); and its words alone, without the code quoted.
fn rumoca_said(e: &(dyn std::error::Error + Send + Sync + 'static), otherwise: String, place: &dyn Fn(&str, &str, usize) -> String) -> (String, String) {
    match e.downcast_ref::<rumoca::CompilerError>() {
        Some(rumoca::CompilerError::SourceDiagnosticsError { summary, diagnostics, source_map }) => {
            let at = |d: &rumoca_core::Diagnostic| d.labels.iter().find(|l| l.primary).or(d.labels.first()).and_then(|l| {
                let (name, text) = source_map.get_source(l.span.source)?;
                Some(place(name, text, l.span.start.0.min(text.len())))
            });
            let words = format!("{summary}: {}", diagnostics.iter().map(|d| d.message.trim()).collect::<Vec<_>>().join("; "));
            (format!("{summary}: {}", diagnostics.iter().map(|d| format!("{}{}", d.message.trim(), at(d).unwrap_or_default())).collect::<Vec<_>>().join("; ")), words)
        }
        _ => (otherwise.clone(), otherwise),
    }
}

/// `text` with Fabelica's control and logic blocks (by their full names) as their sampled twins,
/// where `twin` says there is one (an import of one by its full name too).
/// ponytail: a package's import (`import Fabelica.Automation.Control;`, `.*`) not followed: its
/// blocks discretized; resolve the folder's component types if users write those
fn twins_in(text: &str, twin: impl Fn(&str) -> bool) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((k, n)) = ["Fabelica.Automation.Control.", "Fabelica.Automation.Logic."].iter().filter_map(|p| rest.find(p).map(|k| (k, p.len()))).min() {
        let cls: String = rest[k + n..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        out += &rest[..k];
        out += if twin(&cls) { "Fabelica.Automation.Sampled." } else { &rest[k..k + n] };
        rest = &rest[k + n..];
    }
    out + rest
}

/// What GALEC refuses, with what to do about it (by its words, `words`; all it said after);
/// `timed`: the parts whose modifiers read the simulation's time.
fn export_hint(e: &str, words: &str, timed: &[String]) -> String {
    let at = if timed.is_empty() { String::new() } else { format!(" ({})", timed.join(", ")) };
    // (`time` in the code is the time since its first call, a cycle on at each: a relation of it in an
    // equation or a binding switches at the first cycle past its time; what is refused is one beyond)
    let timing = format!("a switch at a time of the simulation{at} that the code cannot take at its cycles (there `time` counts the cycles since its first call: 0, Ts, 2·Ts …). Write it as an equation or a part's modifier, leave its source outside the subsystem, so it becomes the code's input, or time it by the cycle (a transition's WaitTime, a timer block)");
    let hint = if words.contains("runtime event") {
        timing.as_str()
    } else if words.contains("residual") {
        "equations that must be solved together (an algebraic loop): the code computes each variable in turn. Break the loop, a signal through a sampled block (Automation.Sampled), or a part of the plant left out"
    } else if words.contains("external") {
        "an external C function: the code calls none"
    } else if words.contains("random") {
        "random numbers: the code draws none"
    } else if words.contains("incommensurate") || words.contains("multiple of base period") || words.contains("clock-lattice") {
        "a sampled block's Ts not a whole multiple of the cycle: set it to one"
    } else if words.contains("periodic clock") || words.contains("NoPeriodicClock") {
        "nothing that runs at a cycle: a diagram without state, an event or a sampled block"
    } else {
        return e.to_string();
    };
    format!("{hint}.\n({e})")
}

/// A target directory of rumoca's that renders the GALEC algorithm code as JSON, for st.rs.
const GALEC_JSON_TARGET: &str = r#"version = 1
ir = "algorithm-code"
reads = ["solve"]
name = "fabelica-galec-json"
description = "The GALEC algorithm code as JSON (fabelica's Structured Text)"
execution_mode = "compiled"
deployment_class = "cpu"
readiness_level = 0

[integer]
minimum = -2147483648
maximum = 2147483647

[capabilities]
continuous_states = false
residual_equations = false
external_functions = false
external_tables = false
random = false
initialization = false
events = true
runtime_events = false
clocks = true
dynamic_ranges = false
dynamic_derivative_subscripts = false
forward_ad = false
reverse_ad = false
dynamic_control_flow = false
host_callbacks = false

[[files]]
path = "{{ model_name }}.json"
template = "model.json.jinja"
"#;

/// A diagram as code that a PLC or a microcontroller runs every `cycle` seconds, written into the
/// folder `out` (the files written): its own connectors the code's inputs and outputs, its open
/// inputs as their properties give them; Fabelica's control and logic blocks as their sampled twins
/// (Fabelica.Automation.Sampled, Ts the cycle), whatever else continuous discretized by rumoca (its
/// states one explicit Euler step a cycle, its events and time seen at the cycles); through
/// rumoca's GALEC algorithm code (eFMI). Fabelica's fluid and heat parts are refused, said, and
/// what GALEC refuses is said with what to do.
// ponytail: the diagram's own Fabelica blocks swapped; in a model it places they are discretized
pub fn export_code(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], target: CodeTarget, cycle: f64, out: &std::path::Path) -> Result<Vec<std::path::PathBuf>, String> {
    if !(cycle > 0.0 && cycle.is_finite()) {
        return Err(format!("a cycle time of {cycle} s: it must be above 0"));
    }
    // (a recipe in the diagram, a sequence of ServiceSteps: left out, on the PLC the POL calls)
    let text = &write(&super::recipe::without_recipe(&load(text), &MoLib::for_dir(dir, libs), &scope_of(text)).0)?;
    // (a PEA's MTP blocks: what the POL writes and reads the block's inputs and outputs)
    let (text, mtp) = super::mtp::lifted(text, dir, libs)?;
    // (each MTP block that runs once a cycle run at the export's, as the PEA's frame acknowledges what the
    // POL wrote after each call: a slower block would miss a command; a view has no Ts)
    for it in load(&text) {
        let Item::Sym { attrs, .. } = &it else { continue };
        let Some(inst) = attrs.get("InstName").filter(|n| mtp.iter().any(|l| l.inst == **n && l.block.ts)) else { continue };
        let ts = super::mtp::block_ts(inst, attrs.get("Modifiers").map_or("", |m| m.as_str()))?;
        if (ts - cycle).abs() > 1e-9 * cycle.max(1.0) {
            return Err(format!("{inst}: its Ts is {} s, the export's cycle {} s: an MTP block runs at the PLC task's cycle (the PEA's frame acknowledges what the POL wrote after each call)", num(ts), num(cycle)));
        }
    }
    let text = text.as_str();
    let mut items = load(text);
    let lib = MoLib::for_dir(dir, libs);
    let scope = scope_of(&write(&items)?);
    for it in items.iter_mut() {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        let inst = attrs.get("InstName").cloned().unwrap_or_default();
        let Some(q) = lib.resolve(&scope, sym) else { continue };
        // (the MSL's StateGraph: its steps and transitions decide each other in one instant, an event
        // iteration a simulation does; a cycle's code has to order them, and cannot)
        if q.starts_with("Modelica.StateGraph.") {
            return Err(format!("{inst}: {q} is a part of Modelica's StateGraph: it is not exported as code (its steps and transitions decide each other in the same instant, which a PLC's cycle cannot order); for a sequence on a PLC draw it with the library's Fabelica.Automation.Sequence (steps, transitions, branches as the StateGraph's) or a StepChain, which are exported"));
        }
        // (a superstate, a class of the diagram's that extends SuperStep: at the export's cycle, as its
        // sequence's steps; the blocks inside it follow it, Ts = Ts)
        if lib.extends_class(&q, "Fabelica.Automation.Sequence.SuperStep", 0) {
            // (its blocks at its cycle, Ts = Ts, a superstate's inside it too: one at a cycle of its own
            // would miss its abort)
            if let Some((n, cls)) = own_cycle(&lib, &q, 0) {
                return Err(format!("{inst}: {n} in its class {cls} runs at a cycle of its own; inside a superstate its blocks run at the superstate's (Ts = Ts), which the Check says"));
            }
            let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
            attrs.insert("Modifiers".into(), super::linearize::with_modifiers(&mods, &[("Ts".into(), num(cycle))]));
            continue;
        }
        let Some(rest) = q.strip_prefix("Fabelica.") else { continue };
        let group: Vec<&str> = rest.split('.').collect();
        match group.as_slice() {
            ["Automation", "Control" | "Logic", cls] => {
                let twin = format!("Fabelica.Automation.Sampled.{cls}");
                if lib.find(&twin).is_none() {
                    return Err(format!("{inst}: {q} has no sampled twin to export"));
                }
                *sym = twin;
                let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
                let ts = format!("Ts = {}", num(cycle));
                attrs.insert("Modifiers".into(), if mods.trim().is_empty() { ts } else { format!("{mods}, {ts}") });
            }
            // (a sequence's steps and transitions: sampled already, run at the export's cycle)
            ["Automation", "Sequence", "InitialStep" | "Step" | "Transition" | "TransitionWithSignal"] => {
                let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
                attrs.insert("Modifiers".into(), super::linearize::with_modifiers(&mods, &[("Ts".into(), num(cycle))]));
            }
            // (a fluid's or heat's plant: Modelica.Fluid's and Media's equations solved together)
            ["Process" | "Thermal" | "Media", ..] => return Err(format!("{inst}: {q} is a part of the plant (fluids, heat): it is not exported as code; export the controller (Create subsystem)")),
            _ => {}
        }
    }
    let timed: Vec<String> = items.iter().filter_map(|it| match it {
        Item::Sym { attrs, .. } if attrs.get("Modifiers").is_some_and(|m| m.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w == "time")) => attrs.get("InstName").cloned(),
        _ => None,
    }).collect();
    let mut p = prepare(&items, dir, libs, false)?;
    if p.library {
        return Err(format!("{} is a class of the Fabelica library: place it in a diagram of your own and export that", p.name));
    }
    // (the folder's models the diagram places: their Fabelica control and logic blocks the twins
    // too, a twin's Ts the cycle by its default; a library folder's own Fabelica: its default)
    let twin_ts = "= 0.1 \"Cycle time: the period of the PLC task it runs in\"";
    let prefix = p.prefix.replace(twin_ts, &twin_ts.replace("0.1", &num(cycle)));
    p.stubs = twins_in(&p.stubs, |c| lib.find(&format!("Fabelica.Automation.Sampled.{c}")).is_some());
    let (src, model, roots) = p.compiled_with(&prefix, libs);
    let c = rumoca::Compiler::new().model(&model).source_roots(&roots).compile_str_discretized(&src, &p.source(), cycle).map_err(|e| [format!("{e:#}")].into_iter().chain(p.broken.clone()).collect::<Vec<_>>().join("\n"))?;
    // (a place in the diagram: its line there (a package's class's own file: first); in the library: its code)
    let base = if p.file.is_some() { 0 } else { prefix.len() + 1 + p.stubs.len() + 1 };
    let place = |name: &str, text: &str, start: usize| {
        let code = |t: &str, o: usize| t[o..].lines().next().unwrap_or("").trim().chars().take(80).collect::<String>();
        match name.ends_with("diagram.mo") || p.file.as_ref().is_some_and(|f| std::path::Path::new(name) == f) {
            true if (base..=base + p.src.len()).contains(&start) => format!(" (at line {} of the diagram: {})", p.src[..start - base].matches('\n').count() + 1, code(&p.src, start - base)),
            true if p.file.is_none() && start < prefix.len() => format!(" (in the Fabelica library: {})", code(text, start)),
            _ => format!(" (at {}:{}: {})", std::path::Path::new(name).file_name().map_or(name.into(), |f| f.to_string_lossy()), text[..start].matches('\n').count() + 1, code(text, start)),
        }
    };
    let render = |target: &str| rumoca::render_target_files(&c, &model, target, None).map_err(|e| {
        let r: &(dyn std::error::Error + Send + Sync + 'static) = e.as_ref();
        let (said, words) = rumoca_said(r, format!("{e:#}"), &place);
        export_hint(&said, &words, &timed)
    });
    let name = model.rsplit('.').next().unwrap_or(&model).to_string();
    // the algorithm code (a target folder of its own, as exports may run at once; removed after)
    static EXPORTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tdir = std::env::temp_dir().join(format!("fabelica-galec-json-{}-{}", std::process::id(), EXPORTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let json = (|| {
        std::fs::create_dir_all(&tdir).map_err(|e| format!("{}: {e}", tdir.display()))?;
        std::fs::write(tdir.join("target.toml"), GALEC_JSON_TARGET).map_err(|e| e.to_string())?;
        std::fs::write(tdir.join("model.json.jinja"), "{{ algorithm_code | tojson }}").map_err(|e| e.to_string())?;
        render(&tdir.to_string_lossy())
    })();
    _ = std::fs::remove_dir_all(&tdir);
    let ac: serde_json::Value = serde_json::from_str(&json?.first().ok_or("rumoca rendered no algorithm code")?.content).map_err(|e| e.to_string())?;
    // (its base period the cycle it is called at: else a sampled block of its own Ts runs slower
    // than the cycle, nothing at it, or faster)
    let base = crate::st::base_period(&ac).ok_or("the code's period is not in its algorithm code")?;
    if (base - cycle).abs() > 1e-9 * cycle.max(1.0) {
        let why = if base > cycle { "nothing in it runs at the cycle, its fastest sampled block (Ts) is slower" } else { "a sampled block in it (its Ts) runs faster than the cycle" };
        return Err(format!("the code runs every {} s, not every {} s: {why}. Export it with a cycle of {} s, or set that block's Ts", num(base), num(cycle), num(base)));
    }
    let files: Vec<(String, String)> = match target {
        CodeTarget::C | CodeTarget::C64 | CodeTarget::Mpy => {
            let mut files: Vec<(String, String)> = render(if target == CodeTarget::C64 { "embedded-c-galec-binary64" } else { "embedded-c-galec" })?.into_iter().map(|f| {
                // (the notice at the head of the code, not of the formatter's settings written with it)
                let code = f.path.ends_with(".c") || f.path.ends_with(".h");
                (f.path, if code { format!("/* {}\n\n   {} */\n\n{}", crate::st::NO_WARRANTY, crate::st::FREE_TO_USE, f.content) } else { f.content })
            }).collect();
            // (the C's names by the header's struct, rumoca's for the block: not always the model's)
            let tag = files.iter().find(|(p, _)| *p == format!("{name}.h")).and_then(|(_, h)| h.lines().find_map(|l| Some(l.trim().strip_prefix("typedef struct ")?.strip_suffix("StateTag {")?.to_string()))).unwrap_or_else(|| name.clone());
            files.push((format!("{name}.cmake"), cmake(&name, &tag, cycle)));
            if target == CodeTarget::Mpy {
                let header = files.iter().find(|(p, _)| *p == format!("{name}.h")).map(|(_, c)| c.clone()).ok_or("rumoca wrote no header")?;
                let (wrapper, make) = natmod(&header, &name, cycle)?;
                let test = harness(&c, &model, &header, &name);
                files.extend([(format!("{name}_mpy.c"), wrapper), (format!("{name}.mk"), make), (format!("{name}_test.py"), test)]);
            }
            files
        }
        CodeTarget::St | CodeTarget::Plcopen => {
            let about = format!("{name}: {}", if p.library { "a library class" } else { "a diagram's controllers and logic" });
            let mut st = crate::st::structured_text(&ac, &name, cycle, &about)?;
            let mut device = None;
            // (a PEA's: its frame after the block, its structures and the program that holds them)
            // (the block by the name it has in the ST: a model's name ST takes otherwise, as Step, is numbered)
            if !mtp.is_empty() {
                // (a block's instance is a variable of the frame and a node's name in the MTP: one ST reserves, as
                // S or R, the IDE refuses; renamed in the frame alone, the MTP's nodes would not be found)
                if let Some(l) = mtp.iter().find(|l| crate::st::reserved(&l.inst)) {
                    return Err(format!("{}: a name Structured Text reserves; rename the block (its name is its nodes' in the MTP too)", l.inst));
                }
                // (a text is a STRING of the PLC's default length, 80 characters (the frame's fields take no
                // length): a longer one would not compile or be cut on the PLC, said here)
                let mut texts = mtp.iter().flat_map(|l| l.starts.iter().filter(|(a, _)| l.block.attrs.iter().any(|x| x.name == *a && x.ty == "STRING")).map(move |(a, v)| (l, a, v)));
                if let Some((l, a, v)) = texts.find(|(.., v)| v.chars().count() > 80) {
                    return Err(format!("{}.{a}: its text has {} characters, a PLC's STRING 80: shorten it", l.inst, v.chars().count()));
                }
                let fb = st.lines().rev().find_map(|l| l.strip_prefix("FUNCTION_BLOCK ")).unwrap_or(&name).to_string();
                st = format!("{st}\n{}", super::mtp::frame_st(&st, &fb, &mtp));
                // (its type plate in the PLC's information model, VDI/VDE/NAMUR 2658-5.1: a program of its own,
                // in a file of its own, as it needs the types the PLC's environment makes of the MTP's NodeSets)
                if let Some(info) = mtp.iter().find(|l| l.block.class == "PeaInformationLabel") {
                    device = Some((super::nodeset::device_st(&name, &format!("{fb}_PEA"), &info.inst), super::nodeset::device_doc(&name, &format!("{fb}_PEA"))));
                }
            }
            let device_file = |ext: &str| format!("{name}_PeaDevice.{ext}");
            if target == CodeTarget::St {
                let mut files = vec![(format!("{name}.st"), st)];
                if let Some((dev, doc)) = device {
                    files.push((device_file("st"), format!("(* {doc} *)\n{dev}")));
                }
                files
            } else {
                let (xml, mut notes) = crate::plcopen::project(&st, &name, cycle, &about)?;
                let mut files = vec![(format!("{name}.xml"), xml)];
                if let Some((dev, doc)) = device {
                    files.push((device_file("xml"), crate::plcopen::program(&dev, &format!("{name}_PeaDevice"), &doc)?));
                    notes = notes.replacen("Not in the file\n", &format!("{}Not in the file\n", super::nodeset::notes(&name)), 1);
                }
                files.insert(1, (format!("{name}_notes.txt"), notes));
                files
            }
        }
    };
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut written = vec![];
    for (path, content) in files {
        let to = out.join(&path);
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(&to, content).map_err(|e| format!("{}: {e}", to.display()))?;
        written.push(to);
    }
    Ok(written)
}

/// A CMake file that makes the exported C (the model `name`'s, run every `cycle` seconds) a library
/// of a C application's, a pico-sdk project's: `include` and `target_link_libraries`. Named after
/// the model, not CMakeLists.txt: an export into a project's folder replaces none of its own.
fn cmake(name: &str, tag: &str, cycle: f64) -> String {
    format!(r#"# {name}'s C as a library of a C application, of a pico-sdk project's say. In its CMakeLists.txt:
#
#   include(<this folder>/{name}.cmake)
#   target_link_libraries(<the application> {name}_lib)
#
# and in its program, every {cyc} s:
#
#   #include "{name}.h"
#   static {tag}State s;
#   {tag}_startup(&s);                   /* once */
#   s.<input> = ...; {tag}_dostep(&s);   /* every cycle, then its outputs s.<output> */
# (the library {name}_lib: an application of the model's name, {name}, keeps its own)
add_library({name}_lib STATIC ${{CMAKE_CURRENT_LIST_DIR}}/{name}.c ${{CMAKE_CURRENT_LIST_DIR}}/rumoca_galec_kernels.c)
target_include_directories({name}_lib PUBLIC ${{CMAKE_CURRENT_LIST_DIR}})
if(NOT MSVC)
  target_link_libraries({name}_lib PUBLIC m)
endif()
"#, cyc = num(cycle))
}

/// MicroPython's source at the version of the firmware fabelica runs (MICROPYTHON): GitHub's archive
/// of its tag, and its SHA-256.
// ponytail: GitHub keeps a tag's archive byte for byte (said so since 2023); should it not, the build
// says the download is not the one published: micropython.org's tarball (160 MB) or the tag's files
// one by one then
const MPY_SOURCE: (&str, &str) = ("https://codeload.github.com/micropython/micropython/tar.gz/refs/tags/v1.29.0", "8072f6ad42c0e3bbfca88ed09bf8f1106ce207a39129af920f70081b8f2fe286");

/// MicroPython's py/ and tools/, which a native module's build needs (its headers, its linker
/// mpy_ld.py), in fabelica's data folder: downloaded once (`downloading` said first), 10 MB.
fn micropython_source(downloading: &dyn Fn()) -> Result<std::path::PathBuf, String> {
    // (one at a time: two exports at once, the second would find the archive the first unpacked gone)
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let base = app_data().join("micropython");
    let dir = base.join("source-1.29.0");
    // (what an export ended while it unpacked left, an hour old: not another's under way)
    for e in std::fs::read_dir(&base).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a.as_secs() > 3600));
        if old && e.file_name().to_string_lossy().starts_with(".source-1.29.0.part") {
            _ = std::fs::remove_dir_all(e.path());
        }
    }
    if dir.join("tools/mpy_ld.py").is_file() {
        return Ok(dir);
    }
    let tgz = base.join("micropython-1.29.0-source.tgz");
    super::mcu_block::fetched(MPY_SOURCE.0, MPY_SOURCE.1, &tgz, downloading).map_err(|e| format!("MicroPython's source, which the build needs, did not download: {e}"))?;
    let part = base.join(format!(".source-1.29.0.part{}", std::process::id()));
    _ = std::fs::remove_dir_all(&part);
    let unpacked = (|| -> Result<(), String> {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(&tgz).map_err(|e| e.to_string())?));
        for e in tar.entries().map_err(|e| e.to_string())? {
            let mut e = e.map_err(|e| e.to_string())?;
            let path = e.path().map_err(|e| e.to_string())?.into_owned();
            let rel: std::path::PathBuf = path.components().skip(1).collect();
            // (py/ and tools/ only, nothing outside the folder: no `..`)
            let plain = rel.components().all(|c| matches!(c, std::path::Component::Normal(_)));
            if plain && (rel.starts_with("py") || rel.starts_with("tools")) {
                let to = part.join(&rel);
                if let Some(d) = to.parent() {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                e.unpack(&to).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })();
    // (unpacked by another fabelica meanwhile, its archive gone before this one opened it: there)
    if unpacked.is_err() && dir.join("tools/mpy_ld.py").is_file() {
        _ = std::fs::remove_dir_all(&part);
        return Ok(dir);
    }
    let done = unpacked.and_then(|()| match std::fs::rename(&part, &dir) {
        Err(_) if dir.join("tools/mpy_ld.py").is_file() => Ok(()), // (another export's meanwhile)
        // (one there without its linker, cut short or cleaned up: replaced)
        Err(_) => std::fs::remove_dir_all(&dir).and_then(|()| std::fs::rename(&part, &dir)).map_err(|e| format!("{}: {e}", dir.display())),
        Ok(()) => Ok(()),
    });
    _ = std::fs::remove_dir_all(&part);
    _ = std::fs::remove_file(&tgz);
    _ = std::fs::remove_file(tgz.with_extension("sha256"));
    done.map(|()| dir)
}

/// The Arm compiler a native module is built with: `configured` (arm-none-eabi-gcc, or its
/// folder; a bare program's name looked for as below, `~` the home folder); else the first on the
/// PATH, in Homebrew's folders, or where the Raspberry Pi Pico extension of VS Code installs it
/// (~/.pico-sdk/toolchain/<version>/bin, the newest first).
pub fn arm_compiler(configured: Option<&std::path::Path>) -> Result<std::path::PathBuf, String> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(std::path::PathBuf::from);
    let mut dirs: Vec<std::path::PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(std::path::PathBuf::from));
    if let Some(home) = &home {
        // (the newest first, by its version's numbers: 14_2_Rel1 before 9_2_Rel1)
        let mut pico: Vec<_> = std::fs::read_dir(home.join(".pico-sdk/toolchain")).into_iter().flatten().flatten().map(|e| e.path()).collect();
        let version = |p: &std::path::PathBuf| p.file_name().map(|n| n.to_string_lossy().split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<u32>().ok()).collect::<Vec<_>>()).unwrap_or_default();
        pico.sort_by_key(version);
        dirs.extend(pico.into_iter().rev().map(|p| p.join("bin")));
    }
    let found = |name: &std::ffi::OsStr| {
        let mut exe = name.to_os_string();
        exe.push(".exe");
        let names = [name.to_os_string(), exe];
        dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
    };
    let exe = if cfg!(windows) { "arm-none-eabi-gcc.exe" } else { "arm-none-eabi-gcc" };
    let Some(c) = configured else {
        return found(std::ffi::OsStr::new("arm-none-eabi-gcc"))
            .ok_or_else(|| "no Arm compiler (arm-none-eabi-gcc) on this computer: install the Arm GNU Toolchain, or the Raspberry Pi Pico extension of VS Code, which brings one, or name its folder".to_string());
    };
    let c = match (c.strip_prefix("~"), &home) {
        (Ok(rest), Some(h)) => h.join(rest),
        _ => c.to_path_buf(),
    };
    if c.components().count() == 1 && !c.exists() {
        return found(c.as_os_str()).ok_or_else(|| format!("{}: no such compiler on the PATH or in ~/.pico-sdk (name the program, or its folder)", c.display()));
    }
    let c = if c.is_dir() { c.join(exe) } else { c };
    if c.is_file() { Ok(c) } else { Err(format!("{}: no such compiler (arm-none-eabi-gcc, or its folder)", c.display())) }
}

/// An export's native MicroPython module (`out`, of the model `name`, `--to mpy`) built into
/// `<name>.mpy` beside its source, as its Makefile would, without make: with the Arm compiler
/// [`arm_compiler`] finds (fabelica brings none) and MicroPython's linker mpy_ld.py, run by a
/// Python 3 that has pyelftools (and ar, to take what the code needs of libm and libgcc). Built
/// softfp, as the Pico 2's MicroPython is; why it was not built, the error.
pub fn build_mpy(out: &std::path::Path, name: &str, compiler: Option<&std::path::Path>, downloading: &dyn Fn()) -> Result<std::path::PathBuf, String> {
    // (an earlier export's module goes where this one is not built, older than the C beside it: none
    // rather than that one; built, it is replaced at once, an MCU block running it seeing none gone)
    let gone = |e: String| {
        _ = std::fs::remove_file(out.join(format!("{name}.mpy")));
        e
    };
    let gcc = arm_compiler(compiler).map_err(gone)?;
    let has = |py: &std::path::Path, m: &str| crate::git::command(&py.to_string_lossy()).args(["-c", &format!("import {m}")]).output().is_ok_and(|o| o.status.success());
    // (Homebrew's first, then the PATH's; on a Mac Apple's /usr/bin/python3 only with its developer
    // tools there: else running it pops up their installation, as git would)
    let apple = !cfg!(target_os = "macos") || crate::git::command("/usr/bin/xcode-select").arg("-p").output().is_ok_and(|o| o.status.success());
    let path: Vec<std::path::PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    // (FABELICA_PYTHON first, one named; Windows' launcher py.exe too, a Python not on the PATH)
    let named = std::env::var_os("FABELICA_PYTHON").map(std::path::PathBuf::from);
    let pythons = named.into_iter().chain(["/opt/homebrew/bin", "/usr/local/bin"].map(std::path::PathBuf::from).into_iter().chain(path).filter(|d| apple || d != std::path::Path::new("/usr/bin"))
        .flat_map(|d| ["python3", "python", "python3.exe", "python.exe", "py.exe"].map(|n| d.join(n)))).filter(|p| p.is_file());
    let py = pythons.into_iter().find(|p| has(p, "elftools")).ok_or_else(|| gone("no Python 3 with pyelftools, which MicroPython's linker needs: pip install pyelftools ar".into()))?;
    let py = py.as_path();
    let src = micropython_source(downloading).map_err(gone)?;
    let ld = src.join("tools/mpy_ld.py");
    let run = |what: &str, c: &mut std::process::Command| -> Result<(), String> {
        let o = (if c.get_current_dir().is_none() { c.current_dir(out) } else { c }).output().map_err(|e| format!("{what}: {e}"))?;
        if o.status.success() {
            return Ok(());
        }
        let said = format!("{}{}", String::from_utf8_lossy(&o.stderr), String::from_utf8_lossy(&o.stdout));
        Err(format!("{what} failed:\n{}", said.lines().filter(|l| !l.trim().is_empty()).rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")))
    };
    // (Cortex-M4 code with its single-precision FPU, which the M33 runs, mpy_ld's armv7emsp; its
    // floats passed in the integer registers, as pico-sdk builds MicroPython: softfp)
    let arch = ["-mthumb", "-mcpu=cortex-m4", "-mfpu=fpv4-sp-d16", "-mfloat-abi=softfp"];
    // (a folder of this build's own: two at once into one folder, of two models, keep theirs)
    static BUILDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let build = format!("build-mpy-{name}-{}-{}", std::process::id(), BUILDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let build = build.as_str();
    std::fs::create_dir_all(out.join(build)).map_err(|e| gone(e.to_string()))?;
    let config = format!("{build}/{name}.config.h");
    let sources = [format!("{name}_mpy.c"), format!("{name}.c"), "rumoca_galec_kernels.c".to_string()];
    // (mpy_ld run in this build's folder, its paths whole: its cache of the libraries' objects made
    // there and gone with it, another build's and a make's left alone)
    let at = |f: &str| out.join(f);
    let ld_in = out.join(build);
    let built = (|| {
        run("mpy_ld.py --preprocess", crate::git::command(&py.to_string_lossy()).current_dir(&ld_in).arg(&ld).args(["--arch", "armv7emsp", "--preprocess", "-o"]).arg(at(&config)).args(sources.iter().map(|c| at(c))))?;
        let mut objects = vec![];
        for c in &sources {
            let o = format!("{build}/{}.o", c.trim_end_matches(".c"));
            run(&format!("{} {c}", gcc.display()), crate::git::command(&gcc.to_string_lossy()).arg("-I.").arg(format!("-I{}", src.display()))
                .args(["-std=c99", "-Os", "-Wall", "-DNDEBUG", "-DNO_QSTR", "-DMICROPY_ENABLE_DYNRUNTIME", &format!("-DMP_CONFIGFILE=<{config}>"), "-fpic", "-fno-common", "-U_FORTIFY_SOURCE"])
                .args(arch).args(["-DMICROPY_FLOAT_IMPL=MICROPY_FLOAT_IMPL_FLOAT", "-o", &o, "-c", c]))?;
            objects.push(o);
        }
        // (libgcc and libm of that ABI, for what the code calls of them: through ar, if Python has it)
        let lib = |q: &str| crate::git::command(&gcc.to_string_lossy()).args(arch).arg(q).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|p| std::path::Path::new(p).is_file());
        let libs: Vec<String> = if has(py, "ar") { ["--print-libgcc-file-name", "--print-file-name=libm.a"].iter().filter_map(|q| lib(q)).map(|p| format!("-l{p}")).collect() } else { vec![] };
        let mpy = format!("{build}/{name}.mpy");
        run("mpy_ld.py", crate::git::command(&py.to_string_lossy()).current_dir(&ld_in).arg(&ld).args(["--arch", "armv7emsp", "--qstrs"]).arg(at(&config)).args(&libs).arg("-o").arg(at(&mpy)).args(objects.iter().map(|o| at(o))))
            .map_err(|e| if libs.is_empty() { format!("{e}\n(what libm or libgcc gives: pip install ar)") } else { e })?;
        std::fs::rename(out.join(&mpy), out.join(format!("{name}.mpy"))).map_err(|e| format!("{name}.mpy: {e}"))?;
        Ok(out.join(format!("{name}.mpy")))
    })();
    let built = built.map_err(gone);
    _ = std::fs::remove_dir_all(out.join(build));
    built
}

/// The state struct's members in the exported C's header: each its C type and name, its model's name
/// and kind (`float Kp; /* declaration 5: pid.Kp (tunable_parameter) */`).
pub(super) fn members(header: &str) -> Vec<(&str, &str, &str, &str)> {
    let mut vars = vec![];
    for l in header.lines().skip_while(|l| !l.contains("StateTag {")).skip(1).take_while(|l| !l.trim_start().starts_with('}')) {
        let Some((decl, note)) = l.split_once("/* declaration ") else { continue };
        let mut d = decl.split_whitespace();
        let (Some(ty), Some(c)) = (d.next(), d.next().map(|c| c.trim_end_matches(';'))) else { continue };
        let Some((m, kind)) = note.split_once(": ").and_then(|(_, r)| r.trim_end_matches("*/").trim().strip_suffix(')')?.rsplit_once(" (")) else { continue };
        vars.push((ty, c, m, kind));
    }
    vars
}

/// The cycles a MicroPython module's test harness runs.
const HARNESS_CYCLES: usize = 100;

/// A MicroPython module's test harness, `<name>_test.py`: test inputs for HARNESS_CYCLES cycles (a
/// Real input a sine and a step, a Boolean one toggled, an Integer one a staircase, each its own),
/// and the outputs rumoca's interpreter of the exported algorithm code (GALEC, the code the C is
/// made from) gives for them, from the start the module's import makes (its inputs 0). On the Pico
/// it runs the module on them and says what differs, and how long a step takes. What the
/// interpreter cannot compute: a harness that says so.
fn harness(c: &rumoca::CompilationResult, model: &str, header: &str, name: &str) -> String {
    use rumoca_eval_galec::Value;
    let vars = members(header);
    let ins: Vec<_> = vars.iter().filter(|v| v.3 == "input").collect();
    let outs: Vec<_> = vars.iter().filter(|v| v.3 == "output").collect();
    // (a Real's single-precision value, which the module takes: both compare the same inputs)
    let input = |ty: &str, i: usize, k: usize| match ty {
        "float" => Value::Real(f64::from(((2.0 * std::f64::consts::PI * (k + 3 * i) as f64 / (17 + 6 * i) as f64).sin() + if k >= 20 + 10 * i { 0.5 } else { 0.0 }) as f32)),
        "bool" => Value::Boolean((k / (5 + 3 * i)) % 2 == 1),
        _ => Value::Integer(((k / (7 + 2 * i)) % 4) as i64),
    };
    let py = |v: &Value| match v {
        Value::Real(x) if x.is_finite() => Ok(format!("{x:?}")),
        // (a NaN or an infinity, as a NaN signal's output gives it: compared as such)
        Value::Real(x) => Ok(if x.is_nan() { "float('nan')".to_string() } else { format!("float('{}inf')", if *x < 0.0 { "-" } else { "" }) }),
        Value::Boolean(b) => Ok(if *b { "True" } else { "False" }.to_string()),
        Value::Integer(n) => Ok(n.to_string()),
        v => Err(format!("a value {v:?}")),
    };
    let expected = (|| -> Result<(Vec<String>, Vec<String>), String> {
        let package = rumoca_phase_galec::lower_to_algorithm_code(&rumoca_phase_galec::GalecInput::new(&c.dae, model), &rumoca_phase_galec::GalecOptions::default())
            .map_err(|e| e.iter().map(|d| d.to_string()).collect::<Vec<_>>().join("; "))?;
        let block = package.checked_block();
        // (each of the header's by its name in the algorithm code: the same, maybe quoted)
        let galec: Vec<String> = block.block().interface.iter().map(|v| v.decl.name.lexeme().to_owned()).collect();
        let of = |m: &str| galec.iter().find(|g| g.trim_matches('\'') == m).cloned().ok_or(format!("{m} is not in the algorithm code"));
        let (gi, go) = (ins.iter().map(|v| of(v.2)).collect::<Result<Vec<_>, _>>()?, outs.iter().map(|v| of(v.2)).collect::<Result<Vec<_>, _>>()?);
        let mut ev = rumoca_eval_galec::Evaluator::new(block, rumoca_eval_galec::IntegerDomain::signed_32()).map_err(|e| e.to_string())?;
        let zero = |ty: &str| match ty { "float" => Value::Real(0.0), "bool" => Value::Boolean(false), _ => Value::Integer(0) };
        for (v, g) in ins.iter().zip(&gi) {
            ev.set_state(g, zero(v.0)).map_err(|e| e.to_string())?;
        }
        ev.startup().map_err(|e| e.to_string())?;
        let (mut rows_in, mut rows_out) = (vec![], vec![]);
        for k in 0..HARNESS_CYCLES {
            let mut row = vec![];
            for (i, (v, g)) in ins.iter().zip(&gi).enumerate() {
                let x = input(v.0, i, k);
                row.push(py(&x)?);
                ev.set_state(g, x).map_err(|e| e.to_string())?;
            }
            ev.do_step().map_err(|e| format!("cycle {k}: {e}"))?;
            let y = go.iter().map(|g| ev.state(g).map_err(|e| e.to_string()).and_then(py)).collect::<Result<Vec<_>, _>>()?;
            rows_in.push(format!("    ({}{}),", row.join(", "), if row.len() == 1 { "," } else { "" }));
            rows_out.push(format!("    ({}{}),", y.join(", "), if y.len() == 1 { "," } else { "" }));
        }
        Ok((rows_in, rows_out))
    })();
    let names = |vs: &[&(&str, &str, &str, &str)]| vs.iter().map(|v| format!("{:?}, ", v.2)).collect::<String>();
    let head = format!("# {name}_test.py: {name}.mpy computing as fabelica computes it. On the Pico 2 beside it\n#\n#   mpremote cp {name}.mpy : + run {name}_test.py\n#\n# or as the program of an MCU block in fabelica, {name}.mpy beside it.\n");
    match expected {
        Err(e) => format!("{head}# rumoca's interpreter could not compute its expected values: {e}\nraise SystemExit(\"{name}_test.py: no test, rumoca's interpreter could not compute the expected values\")\n"),
        Ok((rows_in, rows_out)) => format!(r#"{head}# Its {n} cycles of test inputs and the outputs that rumoca's interpreter of the exported algorithm
# code (GALEC, which the C is made from) gives for them: a Real within 1e-4 of its size (the module
# reckons in float, the interpreter in double), a NaN as a NaN, a Boolean and an Integer exactly.
import {name}, time

INPUTS = ({inames})
OUTPUTS = ({onames})
IN = (
{rin}
)
OUT = (
{rout}
)

{name}.startup()
bad, worst, took = 0, 0.0, 0
for k in range(len(IN)):
    t0 = time.ticks_us()
    y = {name}.step(*IN[k])
    took = max(took, time.ticks_diff(time.ticks_us(), t0))
    if not isinstance(y, tuple):
        y = (y,)
    for j in range(len(OUTPUTS)):
        a, b = y[j], OUT[k][j]
        if isinstance(b, float) and b != b:
            ok = a != a
        elif isinstance(b, float) and abs(b) == float('inf'):
            ok = a == b
        elif isinstance(b, float):
            d = abs(a - b) / (1 + abs(b))
            worst = max(worst, d)
            ok = d <= 1e-4
        else:
            ok = a == b
        if not ok:
            bad += 1
            if bad <= 5:
                print("cycle %d: %s %r, expected %r" % (k, OUTPUTS[j], a, b))
    if {name}.status() & 0x80000000:
        bad += 1
        print("cycle %d: the call failed" % k)
if bad:
    print("{name}: FAILED, %d of %d values differ" % (bad, len(IN) * len(OUTPUTS)))
else:
    print("{name}: passed, %d cycles as fabelica computes them (largest difference %.1e)" % (len(IN), worst))
print("{name}: a step takes at most %d us, of a cycle of %d us" % (took, round({name}.cycle * 1e6)))
"#, n = HARNESS_CYCLES, inames = names(&ins), onames = names(&outs), rin = rows_in.join("\n"), rout = rows_out.join("\n")),
    }
}

/// The exported C (its header `header`, of the model `name`) as a native MicroPython module: the
/// wrapper `<name>_mpy.c` and the Makefile that builds `<name>.mpy` for the Pico 2's MicroPython.
/// Its state is the header's struct, one instance the module's; a variable's name the model's.
/// ponytail: one instance a module, arrays not reachable; an object type of the module's if a
/// program needs two controllers of one class
fn natmod(header: &str, name: &str, cycle: f64) -> Result<(String, String), String> {
    // (`import <name>` finds the firmware's own module of that name first; the harness imports time)
    const BUILTIN: [&str; 24] = ["array", "binascii", "builtins", "cmath", "collections", "deflate", "errno", "framebuf", "gc", "hashlib", "heapq", "io", "json", "machine", "math", "micropython", "network", "os", "platform", "random", "re", "rp2", "sys", "time"];
    if BUILTIN.contains(&name) || name.starts_with('_') {
        return Err(format!("{name}: MicroPython has a module of that name, which `import {name}` would find first: give the model another name"));
    }
    let tag = header.lines().find_map(|l| l.trim().strip_prefix("typedef struct ")?.strip_suffix("StateTag {")).ok_or("no state struct in the header")?;
    let vars = members(header);
    let conv = |ty: &str| match ty {
        "float" => Some(("mp_obj_get_float_to_f", "mp_obj_new_float_from_f")),
        "bool" => Some(("mp_obj_is_true", "mp_obj_new_bool")),
        "int32_t" => Some(("(int32_t)mp_obj_get_int", "mp_obj_new_int")),
        _ => None,
    };
    let scalar = |v: &&(&str, &str, &str, &str)| !v.1.contains('[') && conv(v.0).is_some() && !v.2.starts_with("previous(");
    let ins: Vec<_> = vars.iter().filter(|v| v.3 == "input").collect();
    let outs: Vec<_> = vars.iter().filter(|v| v.3 == "output").collect();
    if let Some(v) = ins.iter().chain(&outs).find(|v| !scalar(v)) {
        return Err(format!("{}: an array or a {} as an input or output, which the MicroPython module does not take: export it as C", v.2, v.0));
    }
    let lit = |m: &str| format!("\"{}\"", m.replace('\\', "\\\\").replace('"', "\\\""));
    let list = |vs: &[&(&str, &str, &str, &str)]| vs.iter().map(|v| v.2).collect::<Vec<_>>().join(", ");
    let call = format!("{name}.step({})", list(&ins));
    let gives = match outs.len() { 0 => "None".to_string(), 1 => outs[0].2.to_string(), _ => format!("({})", list(&outs)) };
    // (its state by its own name, not a macro: a member named `s` would be taken for it)
    let st = format!("{tag}_mpy_state");
    let set_one = |v: &&(&str, &str, &str, &str)| format!("    if (eq(n, {})) {{ {st}.{} = {}(v); }}\n", lit(v.2), v.1, conv(v.0).unwrap().0);
    let sets: String = vars.iter().filter(|v| v.3 == "tunable_parameter" && scalar(v)).map(|v| set_one(&v).replacen("    if", "    else if", 1)).collect::<String>().replacen("    else if", "    if", 1);
    let gets: String = vars.iter().filter(scalar).map(|v| format!("    if (eq(n, {})) {{ return {}({st}.{}); }}\n", lit(v.2), conv(v.0).unwrap().1, v.1)).collect();
    let read: String = ins.iter().enumerate().map(|(k, v)| format!("    {st}.{} = {}(a[{k}]);\n", v.1, conv(v.0).unwrap().0)).collect();
    let made = |v: &(&str, &str, &str, &str)| format!("{}({st}.{})", conv(v.0).unwrap().1, v.1);
    let give = match outs.len() {
        0 => "    return mp_const_none;\n".to_string(),
        1 => format!("    return {};\n", made(outs[0])),
        n => format!("    mp_obj_t y[{n}] = {{{}}};\n    return mp_obj_new_tuple({n}, y);\n", outs.iter().map(|v| made(v)).collect::<Vec<_>>().join(", ")),
    };
    // (their names a tuple each, from an array of their own: a braced list's commas would split the macro's arguments)
    let names = |q: &str, vs: &[&(&str, &str, &str, &str)]| if vs.is_empty() { format!("    mp_store_global(MP_QSTR_{q}, mp_const_empty_tuple);\n") } else {
        format!("    mp_obj_t {q}[{n}] = {{{}}};\n    mp_store_global(MP_QSTR_{q}, mp_obj_new_tuple({n}, {q}));\n", vs.iter().map(|v| format!("mp_obj_new_str({}, {})", lit(v.2), v.2.len())).collect::<Vec<_>>().join(", "), n = vs.len())
    };
    let (n_in, cyc, cf) = (ins.len(), num(cycle), format!("{:?}f", cycle as f32));
    let wrapper = format!(r#"/* {nw}

   {ftu} */

/* {name} as a native MicroPython module for a Raspberry Pi Pico 2 (RP2350, MicroPython 1.29),
   built by fabelica into {name}.mpy (or by {name}.mk beside it); on the Pico, beside the program:

   import {name}
   {gives} = {call}    one cycle, every {cyc} s ({name}.cycle)
   {name}.set("name", value)   a parameter, by its name in the model; then recalibrated
   {name}.get("name")          an input, output, parameter or state
   {name}.startup()            from the start again (the import starts it)
   {name}.status()             the last call's error signals: 0x80000000 (RUMOCA_GALEC_FAULT) for a
                               call that failed, its outputs not to be trusted
   {name}.inputs, {name}.outputs   their names, in the order step takes and gives them

   One instance: the module holds the state. */

#include "py/dynruntime.h"
#include "{name}.h"

/* (not static: a native module's bss is reached through its GOT) */
{tag}State {st};

/* (the errno the toolchain's libm sets, as in expf: a native module has none of the firmware's) */
int {tag}_mpy_errno;
int *__errno(void) {{
    return &{tag}_mpy_errno;
}}

static bool eq(const char *a, const char *b) {{
    while (*a != '\0' && *a == *b) {{
        a++;
        b++;
    }}
    return *a == *b;
}}

static mp_obj_t startup(void) {{
    memset(&{st}, 0, sizeof {st});
    {tag}_startup(&{st});
    return mp_const_none;
}}
static MP_DEFINE_CONST_FUN_OBJ_0(startup_obj, startup);

static mp_obj_t step(size_t n_args, const mp_obj_t *a) {{
{read}    {tag}_dostep(&{st});
{give}}}
static MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(step_obj, {n_in}, {n_in}, step);

static mp_obj_t set(mp_obj_t name, mp_obj_t v) {{
    const char *n = mp_obj_str_get_str(name);
{sets}    {els}mp_raise_ValueError(MP_ERROR_TEXT("not a parameter of {name}"));{close}
    {tag}_recalibrate(&{st});
    return mp_const_none;
}}
static MP_DEFINE_CONST_FUN_OBJ_2(set_obj, set);

static mp_obj_t get(mp_obj_t name) {{
    const char *n = mp_obj_str_get_str(name);
{gets}    mp_raise_ValueError(MP_ERROR_TEXT("not a variable of {name}"));
}}
static MP_DEFINE_CONST_FUN_OBJ_1(get_obj, get);

static mp_obj_t status(void) {{
    return mp_obj_new_int_from_uint({st}.rumoca_galec_error_signal_status);
}}
static MP_DEFINE_CONST_FUN_OBJ_0(status_obj, status);

mp_obj_t mpy_init(mp_obj_fun_bc_t *self, size_t n_args, size_t n_kw, mp_obj_t *args) {{
    MP_DYNRUNTIME_INIT_ENTRY
    mp_store_global(MP_QSTR_startup, MP_OBJ_FROM_PTR(&startup_obj));
    mp_store_global(MP_QSTR_step, MP_OBJ_FROM_PTR(&step_obj));
    mp_store_global(MP_QSTR_set, MP_OBJ_FROM_PTR(&set_obj));
    mp_store_global(MP_QSTR_get, MP_OBJ_FROM_PTR(&get_obj));
    mp_store_global(MP_QSTR_status, MP_OBJ_FROM_PTR(&status_obj));
{ni}{no}    mp_store_global(MP_QSTR_cycle, mp_obj_new_float_from_f({cf}));
    startup();
    MP_DYNRUNTIME_INIT_EXIT
}}
"#, nw = crate::st::NO_WARRANTY, ftu = crate::st::FREE_TO_USE, els = if sets.is_empty() { "" } else { "else {\n        " }, close = if sets.is_empty() { "" } else { "\n    }" }, ni = names("inputs", &ins), no = names("outputs", &outs));
    let make = format!(r#"# {name} as a native MicroPython module for a Raspberry Pi Pico 2 (RP2350, MicroPython 1.29):
#
#   make -f {name}.mk MPY_DIR=<MicroPython's source at its tag v1.29.0>
#
# builds {name}.mpy. Needs the Arm GNU toolchain (arm-none-eabi-gcc) on the PATH, make, and Python 3
# with pyelftools and ar (pip install pyelftools ar). Put {name}.mpy on the Pico beside the program
# (mpremote cp {name}.mpy :), or beside an MCU block's program in fabelica, and `import {name}`.
MPY_DIR ?= micropython
MOD = {name}
SRC = {name}_mpy.c {name}.c rumoca_galec_kernels.c
ARCH = armv7emsp
# (the Pico 2's MicroPython takes floats in the integer registers, as pico-sdk builds it, softfp:
# armv7emsp alone would pass them in the FPU's; what rumoca's code warns of is not an error)
CFLAGS_EXTRA = -mfloat-abi=softfp -Wno-error
include $(MPY_DIR)/py/dynruntime.mk
# (dynruntime.mk's objects depend on a file named Makefile, which this is not: one there, or none;
# after its include, not the first target)
Makefile: ;
# (libgcc and libm of that ABI, as fabelica's own build takes them: LINK_RUNTIME would ask the
# compiler with both -mfloat-abi and get its default ones, of the Arm instruction set; none found, none)
RUNTIME = -mthumb -mcpu=cortex-m4 -mfpu=fpv4-sp-d16 -mfloat-abi=softfp
MPY_LD_FLAGS += $(addprefix -l,$(realpath $(shell $(CROSS)gcc $(RUNTIME) --print-libgcc-file-name)))
MPY_LD_FLAGS += $(addprefix -l,$(realpath $(shell $(CROSS)gcc $(RUNTIME) --print-file-name=libm.a)))
"#);
    Ok((wrapper, make))
}

/// A block of the superstate class `q`'s, or of a superstate's inside it, that runs at a cycle of its
/// own (not Ts = Ts): its name and its class's.
pub(super) fn own_cycle(lib: &MoLib, q: &str, depth: usize) -> Option<(String, String)> {
    const SUPER: &str = "Fabelica.Automation.Sequence.SuperStep";
    for (n, comp) in &lib.find(q).filter(|_| depth < 8)?.components {
        let Some(t) = lib.resolve(q, &comp.type_name.to_string()) else { continue };
        let nested = lib.extends_class(&t, SUPER, 0);
        let block = nested || t.strip_prefix("Fabelica.Automation.Sequence.").is_some_and(|k| matches!(k, "InitialStep" | "Step" | "ServiceStep" | "Transition" | "TransitionWithSignal"));
        if block && comp.modifications.get("Ts").is_none_or(|e| e.to_string().trim() != "Ts") {
            return Some((n.clone(), q.to_string()));
        }
        if let Some(found) = nested.then(|| own_cycle(lib, &t, depth + 1)).flatten() {
            return Some(found);
        }
    }
    // (a superstate class its own extends, its blocks inherited)
    lib.find(q)?.extends.iter().filter_map(|e| lib.resolve(q, &e.base_name.to_string())).filter(|b| b != SUPER && lib.extends_class(b, SUPER, 0)).find_map(|b| own_cycle(lib, &b, depth + 1))
}
