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
    /// IEC 61131-3 Structured Text: a FUNCTION_BLOCK, its Reals LREALs (st.rs)
    St,
    /// The same Structured Text as a PLCopen XML project, with an example program that calls the
    /// block, and notes on what stays to do by hand (plcopen.rs)
    Plcopen,
}

impl std::str::FromStr for CodeTarget {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "c" => Ok(CodeTarget::C),
            "st" => Ok(CodeTarget::St),
            "plcopen" => Ok(CodeTarget::Plcopen),
            t => Err(format!("no code export as {t}: c, st or plcopen")),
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
        CodeTarget::C => render("embedded-c-galec")?.into_iter().map(|f| {
            // (the notice at the head of the code, not of the formatter's settings written with it)
            let code = f.path.ends_with(".c") || f.path.ends_with(".h");
            (f.path, if code { format!("/* {}\n\n   {} */\n\n{}", crate::st::NO_WARRANTY, crate::st::FREE_TO_USE, f.content) } else { f.content })
        }).collect(),
        CodeTarget::St | CodeTarget::Plcopen => {
            let about = format!("{name}: {}", if p.library { "a library class" } else { "a diagram's controllers and logic" });
            let mut st = crate::st::structured_text(&ac, &name, cycle, &about)?;
            // (a PEA's: its frame after the block, its structures and the program that holds them)
            // (the block by the name it has in the ST: a model's name ST takes otherwise, as Step, is numbered)
            if !mtp.is_empty() {
                let fb = st.lines().rev().find_map(|l| l.strip_prefix("FUNCTION_BLOCK ")).unwrap_or(&name).to_string();
                st = format!("{st}\n{}", super::mtp::frame_st(&st, &fb, &mtp));
            }
            if target == CodeTarget::St {
                vec![(format!("{name}.st"), st)]
            } else {
                let (xml, notes) = crate::plcopen::project(&st, &name, cycle, &about)?;
                vec![(format!("{name}.xml"), xml), (format!("{name}_notes.txt"), notes)]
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
