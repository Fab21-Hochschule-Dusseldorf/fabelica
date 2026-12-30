//! A diagram made ready to compile: its coupling signals, what is wrong with it before a run (lint),
//! its open inputs given values, the switches that force a signal by hand, and the text rumoca gets
//! (Prepared), with the source roots it compiles with.

use super::*;
use super::flow::{FlowKind, FlowPart, FLOW_CLASSES, flow_outputs};
use super::mqtt::{MqttKind, MqttPart, MQTT_CLASSES, mqtt_outputs};
use super::requirements::{req_decls, req_signal, ReqKind, ReqPart, REQ_CLASSES};

/// A signal connector's class by its name, as the MSL's and the library's are named: RealInput,
/// BooleanOutput, IntegerOutput, RealVectorInput … (a model named `GPIOInput` is none, fabelica#25).
// ponytail: by the name's prefix, as the MSL's, the library's and Buildings' CDL's are named; a typed
// connector of another name (`connector TemperatureInput = RealInput`) is no signal: by the class's
// kind (a connector of Real, Boolean, Integer), here and in geom.ts's signalOf, if a library needs it
pub(crate) fn signal_class(sym: &str) -> bool {
    let last = sym.rsplit('.').next().unwrap_or(sym);
    ["Real", "Boolean", "Integer"].iter().any(|k| last.starts_with(k)) && (last.ends_with("Input") || last.ends_with("Output"))
}

/// The diagram's coupling signals and the inputs' start values (0 without one).
// ponytail: a connector by its class's name (…Input, …Output), as the canvas has it
/// An input's start that is no plain number (`273.15 + 60`): worked out, numbers and arithmetic;
/// one naming a parameter is refused (as 0 it would start the plant elsewhere than the model says).
pub(crate) fn signals(items: &[Item]) -> Result<Vec<(Signal, f64)>, String> {
    let none = Record { id: 0, time: vec![0.0], names: vec![], cols: vec![], inputs: vec![], shown: vec![] };
    items.iter().filter_map(|it| match it {
        Item::Sym { sym, attrs, .. } if signal_class(sym) => {
            let name = attrs.get("InstName")?.clone();
            let mods = attrs.get("Modifiers").map_or("", |m| m.as_str());
            let start = top_level(mods).into_iter().map(|(a, b)| mods[a..b].trim()).find_map(|m| m.strip_prefix("start")?.trim_start().strip_prefix('=').map(str::trim));
            let value = match start.filter(|_| sym.ends_with("Input")) { // (an output's: not needed)
                None | Some("false") => Ok(0.0),
                Some("true") => Ok(1.0),
                Some(e) => {
                    let mut c = Calc { src: e, t: lex(e), i: 0, rec: &none, from: 0 };
                    match c.sum() {
                        Ok(Val::Num(x)) if c.i == c.t.len() => Ok(x),
                        _ => Err(format!("input {name}: its start `{e}` is no number fabelica can work out: write it as one")),
                    }
                }
            };
            let last = sym.rsplit('.').next().unwrap_or(sym);
            Some(value.map(|v| (Signal { name, input: sym.ends_with("Input"), boolean: last.starts_with("Boolean"), integer: last.starts_with("Integer"), mtp: None, node: None }, v)))
        }
        _ => None,
    }).collect()
}

/// The most steps a run records, and the most values (steps × variables: 800 MB).
// ponytail: every variable of every step in memory; a ring or a file when runs last days
pub(super) const MAX_SAMPLES: usize = 2_000_000;
pub(super) const MAX_VALUES: usize = 100_000_000;

/// Start a run of the diagram's model with rumoca on a thread of its own; returns once the model
/// is compiled and its first values are there. It steps by the experiment's Interval to its
/// StopTime (`endless`: until stopped), paced (`pace` simulated seconds per second; 0: unpaced),
/// and reports through `tick` (at most every 50 ms, and at its end). A run before it is stopped.
// ponytail: the bundled library and this file only (no other files of the folder, no MSL)
///
/// `from`: the state it starts from, at that state's time (None: the model's start values, at 0).
///
/// `dir`: the diagram's folder: a component whose class is a SPICE schematic there (`spice_blocks`)
/// is run by ngspice, step by step with the model (its inputs from the model at the step's start,
/// its outputs to the model for the step).
/// `libs`: the project's library folders (rumoca's source roots beside the MSL).
/// What a run of a diagram compiles: its source (the `within` clause blanked, its SPICE blocks'
/// signals added), the classes it needs before it (its SPICE blocks', the folder's models it
/// places), and what of the folder does not parse.
pub(super) struct Prepared {
    pub(super) name: String,
    pub(super) src: String,
    pub(super) stubs: String,
    pub(super) used: Vec<(String, String)>,
    pub(super) placed: Vec<(String, SpiceBlock)>,
    pub(super) root: Option<std::path::PathBuf>,
    pub(super) broken: Vec<String>,
    /// where text was added to the diagram's for its SPICE blocks, how much (the earlier first)
    added: Vec<(usize, usize)>,
    /// a copy of a library's class: `name` is the library's, compiled without the text
    pub(super) library: bool,
    /// a class of a package in its own file there (`within P.Q;`, a library's or the project's,
    /// Open class): compiled as that file, its text in the file's place, by its full name
    pub(super) file: Option<std::path::PathBuf>,
    /// the bundled Fabelica library, compiled before the rest (none: a library folder has its own)
    pub(super) prefix: &'static str,
    /// the signals that can be forced by hand while it runs: where each goes to, Boolean
    pub(super) forces: Vec<(String, bool)>,
    /// a run's parts of a 3D look: what their parameters are read as (none: no such part)
    pub(super) shaped: ShapeAsks,
    /// a run's MultiBody shapes inside its parts, what their looks go by ([`MoLib::msl_shapes`])
    pub(super) msl: Vec<(String, String, String)>,
    /// its material flow's parts (Rapier, beside the model: [`flow_parts`]); none without a source;
    /// bound to the run's inputs where `force` (a run's text) only
    pub(super) flows: Vec<FlowPart>,
    /// its MQTT blocks at any depth (fabelica#40), a run's only
    pub(super) mqtts: Vec<MqttPart>,
    /// its requirement blocks at any depth, a run's only
    pub(super) reqs: Vec<ReqPart>,
    /// those of a component the run cannot bind (`Always a, b;`): not watched, said so in their verdicts
    pub(super) unwatched: Vec<ReqPart>,
}

impl Prepared {
    /// What is compiled (the bundled library, the classes the diagram needs, the diagram), and
    /// the model in it that is run. A library class's copy: a model extending the library's class
    /// (rumoca builds a model of the text it compiles only), its variables named as the class's.
    /// What a check and a run compile, and the model's name in it: the stubs and the diagram; the
    /// Fabelica library comes as a source root ([roots_with_library]).
    pub(super) fn compiled(&self) -> (String, String) {
        match self.library {
            true => (format!("{}\nmodel FabelicaRun\n  extends {};\nend FabelicaRun;\n", self.stubs, self.name), "FabelicaRun".into()),
            // (a package's class in its own file: its `within` first, what it needs after it, in its package)
            false if self.file.is_some() => (format!("{}\n{}", self.src, self.stubs), self.name.clone()),
            false => (format!("{}\n{}", self.stubs, self.src), self.name.clone()),
        }
    }

    /// The name the compiler is given the text by: a package's class's own file's path (its text
    /// in that file's place, the package's other classes and imports found), else `diagram.mo`.
    pub(super) fn source(&self) -> String {
        self.file.as_ref().map_or("diagram.mo".into(), |f| f.to_string_lossy().into_owned())
    }

    /// The same with the bundled library's text as given (`lib`: [Self::prefix], changed for a
    /// linearization's cut dead times or an export's cycle), and the source roots: for a compile
    /// that changes the library's text. Its text before the diagram's; a package's class in its
    /// own file, whose `within` comes first, has it as a root of its own ([library_root]).
    pub(super) fn compiled_with(&self, lib: &str, libs: &[std::path::PathBuf]) -> (String, String, Vec<String>) {
        let (all, model) = self.compiled();
        match self.file.is_some() {
            // (no bundled library: a library folder's own copy of it, a root already)
            true if self.prefix.is_empty() => (all, model, roots_of(&self.root, libs)),
            true => {
                let roots = loaded_roots(libs).iter().chain(&self.root).chain(std::iter::once(&library_root(lib))).chain(std::iter::once(&msl_dir().to_path_buf())).map(|p| p.to_string_lossy().into_owned()).collect();
                (all, model, roots)
            }
            false => (format!("{lib}\n{all}"), model, roots_of(&self.root, libs)),
        }
    }
}

/// The diagram's signal connections that can be forced by hand while it runs (manual
/// mode): each with a Real or Boolean output (a component's, the diagram's input) at one end and
/// an input (a component's, the diagram's output) at the other: (its index, where the signal comes
/// from, where it goes, Boolean).
pub(super) fn forceable(items: &[Item], lib: &MoLib, scope: &str) -> Vec<(usize, String, String, bool)> {
    // (an end: where a signal comes from or goes to, Boolean or Real; a connector by its class's
    // name, …Input, …Output, as the canvas has it)
    let end = |end: &str| -> Option<(bool, bool)> {
        let (inst, port) = end.split_once('.').map_or((end, None), |(i, p)| (i, Some(p)));
        let sym = items.iter().find_map(|it| match it {
            Item::Sym { sym, attrs, .. } if attrs.get("InstName").map(String::as_str) == Some(inst) => Some(sym.as_str()),
            _ => None,
        })?;
        let ty = match port {
            None => lib.resolve(scope, sym)?,
            Some(p) => lib.members(scope, sym).into_iter().find(|m| m.0 == p)?.1,
        };
        let last = ty.rsplit('.').next()?;
        let boolean = last.starts_with("Boolean");
        if !(boolean || last.starts_with("Real")) || !(last.ends_with("Input") || last.ends_with("Output")) {
            return None;
        }
        Some((if port.is_some() { last.ends_with("Output") } else { last.ends_with("Input") }, boolean))
    };
    items.iter().enumerate().filter_map(|(k, it)| {
        let Item::Conn { a, b, .. } = it else { return None };
        match (end(a)?, end(b)?) {
            ((true, x), (false, y)) if x == y => Some((k, a.clone(), b.clone(), x)),
            ((false, x), (true, y)) if x == y => Some((k, b.clone(), a.clone(), x)),
            _ => None,
        }
    }).collect()
}

/// The connections' ends, without subscripts (`tank.ports` of `tank.ports[2]`).
fn wired(items: &[Item]) -> std::collections::HashSet<String> {
    items.iter().flat_map(|it| match it {
        Item::Conn { a, b, .. } => vec![a.split('[').next().unwrap_or(a).to_string(), b.split('[').next().unwrap_or(b).to_string()],
        _ => vec![],
    }).collect()
}

/// What fabelica finds wrong in a diagram before rumoca compiles it, in its own words and at the part
/// (`pin`: its connector, if one is meant): an error stops a run, a warning is shown.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub inst: String,
    pub pin: String,
    pub error: bool,
    pub message: String,
}

impl MoLib {
    /// Class `q`'s replaceable package `p`, its own or inherited: what it is (its default) and what
    /// constrains it (`replaceable package Medium = … constrainedby …`).
    fn package_of(&self, q: &str, p: &str, depth: usize) -> Option<(String, Option<String>)> {
        let c = self.find(q).filter(|_| depth < 12)?;
        if let Some(pc) = c.classes.get(p) {
            let default = pc.extends.first().and_then(|e| self.resolve(q, &e.base_name.to_string()))?;
            return Some((default, pc.constrainedby.as_ref().and_then(|n| self.resolve(q, &n.to_string()))));
        }
        c.extends.iter().find_map(|e| self.resolve(q, &e.base_name.to_string()).and_then(|b| self.package_of(&b, p, depth + 1)))
    }

    /// Whether medium package `q` is a mixture: it extends Modelica.Media's PartialMixtureMedium.
    fn is_mixture(&self, q: &str, depth: usize) -> bool {
        self.is_a(q, ".PartialMixtureMedium", depth)
    }

    /// Whether medium package `q` boils and condenses: it extends Modelica.Media's PartialTwoPhaseMedium.
    fn is_two_phase(&self, q: &str, depth: usize) -> bool {
        self.is_a(q, ".PartialTwoPhaseMedium", depth)
    }

    /// Whether class `q` is, or extends, the class whose name ends in `base`.
    fn is_a(&self, q: &str, base: &str, depth: usize) -> bool {
        q.ends_with(base) || self.find(q).filter(|_| depth < 16).is_some_and(|c| c.extends.iter().any(|e| self.resolve(q, &e.base_name.to_string()).is_some_and(|b| self.is_a(&b, base, depth + 1))))
    }
}

/// A diagram's problems rumoca would report in its own terms, or not at all, found before it runs:
/// a fluid net whose parts have different media (Modelica.Fluid connects one medium; a NetMedium in
/// the net gives it one), a part that needs a mixture (a reactor, a column) in a net of a pure
/// medium, one that needs a two-phase medium (an evaporator) in a net of water; and, as warnings, fluid ports connected to nothing (nothing flows there).
pub fn lint(items: &[Item], lib: &MoLib, scope: &str) -> Vec<Finding> {
    let wired = wired(items);
    // (each part's fluid ports: its connector, its medium package's name; its medium and what
    // constrains it, as its own modifiers or its class say)
    let mut ports: Vec<(String, String, String)> = vec![]; // (part, connector, its package's name)
    let mut media: std::collections::HashMap<(String, String), (String, Option<String>)> = Default::default();
    for it in items {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        let Some(inst) = attrs.get("InstName").filter(|n| !n.is_empty()) else { continue };
        let (Some(q), Some(def)) = (lib.resolve(scope, sym), lib.symbol_in(scope, sym)) else { continue };
        let given = attrs.get("Modifiers").cloned().unwrap_or_default();
        let mods: Vec<String> = top_level(&given).into_iter().map(|(a, b)| given[a..b].trim().to_string()).collect();
        for pin in def.pins.iter().filter(|p| p.domain == "fluid" && !p.medium.is_empty()) {
            ports.push((inst.clone(), pin.name.clone(), pin.medium.clone()));
            let key = (inst.clone(), pin.medium.clone());
            if media.contains_key(&key) {
                continue;
            }
            let Some((default, constraint)) = lib.package_of(&q, &pin.medium, 0) else { continue };
            let own = own_mod(&mods, &pin.medium).and_then(|k| mod_parts(&mods[k]).2).map(|v| v.trim_end_matches("()").to_string());
            let medium = own.and_then(|m| lib.resolve(scope, &m)).unwrap_or(default);
            media.insert(key, (medium, constraint));
        }
    }
    // (its nets: the ports' packages joined by connections)
    let key = |r: &str| -> Option<(String, String)> {
        let (inst, rest) = r.split_once('.')?;
        let name = rest.split('[').next().unwrap_or(rest);
        ports.iter().find(|(i, n, _)| i == inst && n == name).map(|(i, _, m)| (i.clone(), m.clone()))
    };
    let mut up: std::collections::HashMap<(String, String), (String, String)> = Default::default();
    fn root(up: &std::collections::HashMap<(String, String), (String, String)>, k: &(String, String)) -> (String, String) {
        let mut k = k.clone();
        while let Some(u) = up.get(&k).filter(|u| **u != k) {
            k = u.clone();
        }
        k
    }
    for it in items {
        if let Item::Conn { a, b, .. } = it {
            if let (Some(ka), Some(kb)) = (key(a), key(b)) {
                let (ra, rb) = (root(&up, &ka), root(&up, &kb));
                if ra != rb {
                    up.insert(ra, rb);
                }
            }
        }
    }
    let mut out = vec![];
    let mut nets: std::collections::BTreeMap<(String, String), Vec<(String, String)>> = Default::default();
    for (k, (medium, _)) in &media {
        nets.entry(root(&up, k)).or_default().push((k.0.clone(), medium.clone()));
    }
    let short = |m: &str| m.rsplit('.').next().unwrap_or(m).to_string();
    for parts in nets.values_mut() {
        parts.sort();
        // (the medium most of its parts have: the net's; the others differ)
        let mut count: std::collections::BTreeMap<&str, usize> = Default::default();
        for (_, m) in parts.iter() {
            *count.entry(m.as_str()).or_default() += 1;
        }
        let Some((net, _)) = count.iter().max_by_key(|(m, n)| (**n, std::cmp::Reverse(**m))).map(|(m, n)| (m.to_string(), *n)) else { continue };
        if count.len() > 1 {
            for (inst, m) in parts.iter().filter(|(_, m)| *m != net) {
                out.push(Finding { inst: inst.clone(), pin: String::new(), error: true, message: format!("{inst} has the medium {} but its fluid net has {}: one net, one medium (place a NetMedium in the net to set it)", short(m), short(&net)) });
            }
        }
    }
    for ((inst, _), (medium, constraint)) in &media {
        if constraint.as_deref().is_some_and(|c| lib.is_mixture(c, 0)) && !lib.is_mixture(medium, 0) {
            out.push(Finding { inst: inst.clone(), pin: String::new(), error: true, message: format!("{inst} needs a mixture (its components: Fabelica.Media.LiquidMixture), its net has the pure medium {}", short(medium)) });
        }
        if constraint.as_deref().is_some_and(|c| lib.is_two_phase(c, 0)) && !lib.is_two_phase(medium, 0) {
            out.push(Finding { inst: inst.clone(), pin: String::new(), error: true, message: format!("{inst} needs a medium that boils and condenses (water and steam: Modelica.Media.Water.StandardWater; a refrigerant: Fabelica.Media.R134a), its net has {}", short(medium)) });
        }
    }
    // (a connection from an Integer connector to a Real one: rumoca's type mismatch, said here in
    // the diagram's terms)
    let domain = |r: &str| -> Option<&'static str> {
        let (inst, pin) = r.split_once('.').map_or((r, None), |(i, p)| (i, Some(p.split('[').next().unwrap_or(p))));
        let Some(Item::Sym { sym, .. }) = items.iter().find(|i| matches!(i, Item::Sym { attrs, .. } if attrs.get("InstName").is_some_and(|n| n == inst))) else { return None };
        match pin {
            Some(pin) => {
                let d = lib.symbol_in(scope, sym)?;
                d.pins.iter().chain(&d.cond_pins).find(|p| p.name == pin).map(|p| match p.domain.as_str() { "int" => "int", "real" => "real", _ => "" })
            }
            None => lib.resolve(scope, sym).and_then(|q| lib.is_connector(&q).map(|c| lib.domain(&q, c))),
        }
    };
    for it in items {
        if let Item::Conn { a, b, .. } = it {
            for (i, r) in [(a, b), (b, a)] {
                if domain(i) == Some("int") && domain(r) == Some("real") {
                    let (inst, pin) = i.split_once('.').unwrap_or((i, ""));
                    out.push(Finding { inst: inst.to_string(), pin: pin.to_string(), error: true, message: format!("{i} is an Integer, {r} a Real: put a Modelica.Blocks.Math.IntegerToReal between them") });
                }
            }
        }
    }
    for (inst, name, _) in &ports {
        if !wired.contains(&format!("{inst}.{name}")) {
            out.push(Finding { inst: inst.clone(), pin: name.clone(), error: false, message: format!("{inst}.{name} is connected to nothing: nothing flows there") });
        }
    }
    out.sort_by(|a, b| (!a.error, &a.inst, &a.pin).cmp(&(!b.error, &b.inst, &b.pin)));
    out.dedup();
    out
}

/// A part's own modifier of `n` (`y = 0.5`, `final y = 0.5`): its index among `mods`.
pub(super) fn own_mod(mods: &[String], n: &str) -> Option<usize> {
    mods.iter().position(|m| matches!(mod_parts(m), (name, _, Some(_)) if name == n))
}

/// The start a part gives its member `p` itself (`Position(start = 20)`: 20).
pub(super) fn own_start(mods: &[String], p: &str) -> Option<String> {
    let (_, head, _) = mods.iter().map(|m| mod_parts(m)).find(|(n, ..)| *n == p)?;
    let inner = head.split_once('(').map_or("", |(_, r)| r.trim_end().strip_suffix(')').unwrap_or(r));
    top_level(inner).into_iter().find_map(|(a, b)| match mod_parts(&inner[a..b]) {
        ("start", _, v) => v.map(str::to_string),
        _ => None,
    })
}

/// A modifier's name, what comes before its value, and the value it binds, if one: `level = 0.5`,
/// `final level = 0.5` and `level(start = 0) = 0.5` bind level to 0.5, `level(start = 0)` binds it
/// to none.
pub(super) fn mod_parts(m: &str) -> (&str, &str, Option<&str>) {
    // (by its tokens: a bracket or `=` in a string, `unit = ")"`, is none)
    let mut depth = 0;
    let eq = lex(m).into_iter().find(|t| {
        match &m[t.s..t.e] {
            "(" | "{" | "[" => depth += 1,
            ")" | "}" | "]" => depth -= 1,
            "=" => return depth == 0,
            _ => {}
        }
        false
    });
    let head = &m[..eq.as_ref().map_or(m.len(), |t| t.s)];
    (head.split('(').next().and_then(|l| l.split_whitespace().last()).unwrap_or(""), head.trim(), eq.map(|t| m[t.e..].trim()))
}

/// The parts whose fluid ports are all at one height (a valve's, a pump's, an orifice's): a loop through
/// them rises and falls by its pipes and tanks alone.
const LEVEL: [&str; 8] = ["Fabelica.Process.Pumps.Pump", "Fabelica.Process.Pumps.DisplacementPump", "Fabelica.Process.Fittings.Orifice", "Fabelica.Process.Fittings.Nozzle", "Fabelica.Process.Fittings.Filter", "Fabelica.Process.Fittings.Joint", "Fabelica.Process.Fittings.LongPipe", "Fabelica.Process.Measurements.MeasuringPoint"];

/// Where a fluid net's heights do not close round a loop (fabelica#37): each pipe's `Rise` between its
/// ends, a StorageTank's ports at their `PortHeights` over its bottom, a valve's, a pump's, an orifice's
/// ports level; where these give a port two heights, a loop's rises do not add up to 0 (a pump that
/// lifts nothing, water that runs uphill by itself). Only in a net that gives heights, a pipe of a Rise
/// not 0: one that leaves them out altogether is not said to. A value it cannot work out (more than
/// numbers and the diagram's parameters) breaks the loop there: nothing said of it.
fn heights(items: &[Item], lib: &MoLib, scope: &str) -> Vec<Finding> {
    let num = |e: &str| numbers(e, &|n| param_number(lib, scope, n, 0));
    let mut edges: Vec<(String, String, f64)> = vec![];
    let mut rising: Vec<String> = vec![]; // (a pipe of a Rise not 0: its port A)
    for it in items {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        let Some(inst) = attrs.get("InstName").filter(|n| !n.is_empty()) else { continue };
        let (Some(q), Some(def)) = (lib.resolve(scope, sym), lib.symbol_in(scope, sym)) else { continue };
        let given = attrs.get("Modifiers").cloned().unwrap_or_default();
        let mods: Vec<String> = top_level(&given).into_iter().map(|(a, b)| given[a..b].trim().to_string()).collect();
        let value = |p: &str| own_mod(&mods, p).and_then(|k| mod_parts(&mods[k]).2.map(str::to_string));
        let port = |p: &str| format!("{inst}.{p}");
        if q == "Fabelica.Process.Fittings.Pipe" {
            let rise = match value("Rise") {
                Some(e) => match num(&e).filter(|v| v.len() == 1) {
                    Some(v) => v[0],
                    None => continue,
                },
                None => 0.0,
            };
            if rise.abs() > 1e-9 {
                rising.push(port("A"));
            }
            edges.push((port("A"), port("B"), rise));
        } else if q == "Fabelica.Process.Vessels.StorageTank" {
            // (its ports' heights as given; its class's default, spread over its height, not worked out)
            let Some(h) = value("PortHeights").and_then(|e| num(&e)) else { continue };
            for (i, hi) in h.iter().enumerate().skip(1) {
                edges.push((port("N[1]"), port(&format!("N[{}]", i + 1)), hi - h[0]));
            }
        } else if q.starts_with("Fabelica.Process.Valves.") || LEVEL.contains(&q.as_str()) {
            let fluid: Vec<&str> = def.pins.iter().filter(|p| p.domain == "fluid" && p.dim.is_empty()).map(|p| p.name.as_str()).collect();
            for p in fluid.iter().skip(1) {
                edges.push((port(fluid[0]), port(p), 0.0));
            }
        }
    }
    if rising.is_empty() {
        return vec![];
    }
    for it in items {
        if let Item::Conn { a, b, .. } = it {
            edges.push((a.clone(), b.clone(), 0.0));
        }
    }
    let mut next: std::collections::HashMap<&str, Vec<(&str, f64)>> = Default::default();
    for (a, b, d) in &edges {
        next.entry(a).or_default().push((b, *d));
        next.entry(b).or_default().push((a, -*d));
    }
    // (each net from a rising pipe's end, its ports' heights over that end; the largest miss said, at its port)
    let (mut height, mut out) = (std::collections::HashMap::<&str, f64>::new(), vec![]);
    for start in &rising {
        if height.contains_key(start.as_str()) {
            continue;
        }
        height.insert(start.as_str(), 0.0);
        let (mut todo, mut worst) = (std::collections::VecDeque::from([start.as_str()]), None::<(&str, f64)>);
        while let Some(n) = todo.pop_front() {
            let h = height[n];
            for &(m, d) in next.get(n).into_iter().flatten() {
                match height.get(m) {
                    None => {
                        height.insert(m, h + d);
                        todo.push_back(m);
                    }
                    Some(&was) if (h + d - was).abs() > 5e-4 && worst.is_none_or(|w| (h + d - was).abs() > w.1.abs()) => worst = Some((m, h + d - was)),
                    _ => {}
                }
            }
        }
        if let Some((at, miss)) = worst {
            out.push(Finding { inst: at.split('.').next().unwrap_or(at).to_string(), pin: String::new(), error: false, message: format!("{at}: the heights round a loop of its fluid net do not close, by {:.3} m: its pipes' Rise and its tanks' PortHeights add up to 0 round a loop (else a pump lifts nothing, or water runs uphill by itself)", miss.abs()) });
        }
    }
    out
}

/// A parameter's number as class `q` binds it, worked out ([`numbers`]); none for more than numbers and
/// its other parameters.
fn param_number(lib: &MoLib, q: &str, name: &str, depth: usize) -> Option<f64> {
    let v = lib.param_value(q, name, 0).filter(|_| depth < 8)?;
    numbers(&v, &|n| param_number(lib, q, n, depth + 1)).filter(|v| v.len() == 1).map(|v| v[0])
}

/// The number, or an array's numbers, an expression gives (`0.6`, `(Z402 + H402 - Z401)/1000`, `{0,
/// R/1000}`): numbers, names `name` looks up, + - * / ^ and brackets; none for anything else (a function,
/// a condition, a dotted name).
fn numbers(expr: &str, name: &dyn Fn(&str) -> Option<f64>) -> Option<Vec<f64>> {
    let src = expr.trim();
    let tx: Vec<&str> = lex(src).iter().map(|t| &src[t.s..t.e]).collect();
    let body = match (tx.first(), tx.last()) {
        (Some(&"{"), Some(&"}")) if tx.len() >= 2 => &tx[1..tx.len() - 1],
        _ => &tx[..],
    };
    // (its elements, at the commas outside brackets)
    let (mut parts, mut depth, mut from) = (vec![], 0, 0);
    for (k, t) in body.iter().enumerate() {
        match *t {
            "(" | "{" | "[" => depth += 1,
            ")" | "}" | "]" => depth -= 1,
            "," if depth == 0 => {
                parts.push(&body[from..k]);
                from = k + 1;
            }
            _ => {}
        }
    }
    parts.push(&body[from..]);
    fn sum(t: &[&str], at: &mut usize, name: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
        let mut v = product(t, at, name)?;
        while let Some(&op) = t.get(*at).filter(|o| matches!(**o, "+" | "-")) {
            *at += 1;
            let r = product(t, at, name)?;
            v = if op == "+" { v + r } else { v - r };
        }
        Some(v)
    }
    fn product(t: &[&str], at: &mut usize, name: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
        let mut v = unary(t, at, name)?;
        while let Some(&op) = t.get(*at).filter(|o| matches!(**o, "*" | "/")) {
            *at += 1;
            let r = unary(t, at, name)?;
            v = if op == "*" { v * r } else { v / r };
        }
        Some(v)
    }
    // (a sign outside the power, as Modelica binds them: -2^2 is -4)
    fn unary(t: &[&str], at: &mut usize, name: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
        match t.get(*at) {
            Some(&"-") => {
                *at += 1;
                Some(-unary(t, at, name)?)
            }
            Some(&"+") => {
                *at += 1;
                unary(t, at, name)
            }
            _ => power(t, at, name),
        }
    }
    fn power(t: &[&str], at: &mut usize, name: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
        let b = atom(t, at, name)?;
        if t.get(*at) == Some(&"^") {
            *at += 1;
            return Some(b.powf(unary(t, at, name)?));
        }
        Some(b)
    }
    fn atom(t: &[&str], at: &mut usize, name: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
        let x = *t.get(*at)?;
        *at += 1;
        if x == "(" {
            let v = sum(t, at, name)?;
            (t.get(*at) == Some(&")")).then(|| *at += 1)?;
            return Some(v);
        }
        if let Ok(v) = x.parse::<f64>() {
            return Some(v);
        }
        let named = x.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && !matches!(t.get(*at), Some(&".") | Some(&"(") | Some(&"["));
        named.then(|| name(x)).flatten()
    }
    parts
        .into_iter()
        .map(|p| {
            let mut at = 0;
            let v = sum(p, &mut at, name)?;
            (at == p.len()).then_some(v)
        })
        .collect()
}

/// A diagram's findings (see [`lint`]), for the parts it marks.
pub fn lint_items(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Vec<Finding> {
    let Ok(text) = write(items) else { return vec![] };
    let all = MoLib::for_dir(dir, libs);
    let mut found = lint(items, &all, &scope_of(&text));
    // (the heights round a fluid net's loops, its parameters as the diagram has them now: fabelica#37)
    found.extend(heights(items, &all.with_diagram(text.trim_start_matches('\u{feff}')).0, &scope_of(&text)));
    // (its `uses` against the libraries loaded: another version, a library not there; a package
    // of the diagram's own folder is there)
    found.extend(version_findings(&text, libs, &|name| all.find(name).is_some()));
    // (a loaded library made for another Standard Library: its classes will not compile)
    found.extend(library_misfits(libs).into_iter().map(|message| Finding { inst: String::new(), pin: String::new(), error: false, message }));
    // (the part an error names first, `V101: …`, where it is one of the diagram's)
    let inst = |e: &str| e.split_once(':').map(|(i, _)| i.split('.').next().unwrap_or(i).to_string()).filter(|i| items.iter().any(|it| matches!(it, Item::Sym { attrs, .. } if attrs.get("InstName") == Some(i)))).unwrap_or_default();
    // (a diagram of MTP blocks that is no PEA: said at its part, before its MTP is exported; it runs all the same)
    if items.iter().any(|it| matches!(it, Item::Sym { sym, .. } if all.resolve(&scope_of(&text), sym).is_some_and(|q| q.starts_with("Fabelica.Automation.MTP.")))) {
        if let Err(e) = super::mtp::pea_of(&text, dir, libs) {
            found.push(Finding { inst: inst(&e), pin: String::new(), error: false, message: format!("No MTP to export: {e}") });
        }
    }
    // (the operator picture's own, a part whose data assembly is unclear: said too where the PEA's check stops
    // before it, or there is no PEA; the editor's picture shows all meanwhile)
    if let Err(e) = super::hmi::of_lib(items, &all, &scope_of(&text)) {
        if !found.iter().any(|f| f.message.ends_with(&e)) {
            found.push(Finding { inst: inst(&e), pin: String::new(), error: false, message: format!("Operator picture: {e}") });
        }
    }
    found
}

/// The diagram's open inputs: a part's input its icon shows (not a vector's, not one
/// switched off), connected to nothing, given no value (`v101(y = 0.5)`), not set by the model's
/// equations (`f.in_ = …`): (part, input, its kind: Real, Boolean or Integer, its preset). A run and a
/// check take its preset for it: the start value the part gives it (`Position(start = 20)`), else its
/// class, else 0 or false.
pub(super) fn open_inputs(items: &[Item], lib: &MoLib, scope: &str) -> Vec<(String, String, &'static str, String)> {
    let wired = wired(items);
    // (its comments and strings not)
    let text = items.iter().filter_map(|it| match it { Item::Raw { line } => Some(line.as_str()), _ => None }).collect::<Vec<_>>().join("\n");
    let toks: Vec<&str> = lex(&text).iter().filter(|t| t.k != Kind::Str).map(|t| &text[t.s..t.e]).collect();
    // (set: the left side of an equation, `f.in_ = …`; read, `seen = pump.on`, it is still open)
    // (`:=` is two tokens)
    let named = |inst: &str, p: &str| (0..toks.len().saturating_sub(3)).any(|k| toks[k..k + 3] == [inst, ".", p] && (toks[k + 3] == "=" || (toks[k + 3] == ":" && toks.get(k + 4) == Some(&"="))) && (k == 0 || matches!(toks[k - 1], ";" | "equation" | "algorithm" | "then" | "else" | "loop")));
    let mut out = vec![];
    for it in items {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        let Some(inst) = attrs.get("InstName").filter(|n| !n.is_empty()) else { continue };
        let Some(q) = lib.resolve(scope, sym) else { continue };
        let given = attrs.get("Modifiers").cloned().unwrap_or_default();
        let mods: Vec<String> = top_level(&given).into_iter().map(|(a, b)| given[a..b].trim().to_string()).collect();
        let mut shown = None; // (its icon's connectors: worked out once one is needed)
        for (p, ty, ..) in lib.members(scope, sym) {
            let last = ty.rsplit('.').next().unwrap_or("");
            let Some(kind) = ["Real", "Boolean", "Integer"].into_iter().find(|k| last.starts_with(k)).filter(|_| last.ends_with("Input")) else { continue };
            if wired.contains(&format!("{inst}.{p}")) || own_mod(&mods, &p).is_some() || named(inst, &p) {
                continue;
            }
            // (a conditional one, `u if use_u`: there as the part's own `use_u = …` says, else as its
            // icon shows it, by the class's defaults; one they do not decide, `if a or b`: not taken
            // to be there, an equation for it may name none)
            let cond = lib.condition_of(&q, &p, 0);
            let set = cond.as_deref().and_then(|c| {
                let c = c.trim();
                let (not, flag) = c.strip_prefix("not ").map_or((false, c), |r| (true, r.trim()));
                own_mod(&mods, flag).and_then(|k| mod_parts(&mods[k]).2).and_then(|v| match v {
                    "true" => Some(!not),
                    "false" => Some(not),
                    _ => None,
                })
            });
            if set.is_none() && cond.as_deref().is_some_and(|c| lib.condition(&q, c).is_none()) {
                continue;
            }
            let there = set.unwrap_or_else(|| shown.get_or_insert_with(|| lib.symbol_in("", &q).map(|d| d.pins).unwrap_or_default()).iter().any(|x: &Pin| x.name == p && x.dir == "in" && x.dim.is_empty()));
            if there {
                let preset = own_start(&mods, &p).or_else(|| lib.start_of(&q, &p, 0)).unwrap_or_else(|| if kind == "Boolean" { "false" } else { "0" }.to_string());
                out.push((inst.clone(), p, kind, preset));
            }
        }
    }
    out
}

/// What a run forces by hand besides the signal connections (manual mode for a part's
/// values): the values a part's class binds (`tank.level`, `Real level = vessel.level`), through a
/// class extending the part's with each binding switched (`level = if force__level then
/// forceval__level else vessel.level`: the part's protected names are seen there, not from the
/// diagram), the part placed as one; and an input not connected, given a value (`v101(y =
/// 0.5)`) or not (the default, 0 or false: a run needs no source for it), switched where it
/// is given. `kept`: the diagram's items so; (the classes, the run's inputs, the forced values by
/// their full names).
fn forceable_values(kept: &mut [Item], items: &[Item], lib: &MoLib, scope: &str) -> (String, Vec<String>, Vec<(String, bool)>) {
    let wired = wired(items);
    let open = open_inputs(items, lib, scope);
    // (made: each forceable copy's name, the class it copies)
    let (mut classes, mut decls, mut forces, mut made) = (String::new(), vec![], vec![], std::collections::HashMap::<String, String>::new());
    // (a class's bound values, looked up once however many of it are placed)
    let mut bound: std::collections::HashMap<String, Vec<(String, String, bool)>> = Default::default();
    let mut switch = |name: &str, boolean: bool, decls: &mut Vec<String>| -> (String, String) {
        let (f, v) = force_inputs(name);
        decls.push(format!("input Boolean {f}(start = false);"));
        decls.push(format!("input Real {v}(start = 0);"));
        forces.push((name.to_string(), boolean));
        (f, if boolean { format!("{v} > 0.5") } else { v })
    };
    for it in kept.iter_mut() {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        let Some(inst) = attrs.get("InstName").cloned().filter(|n| !n.is_empty()) else { continue };
        let Some(q) = lib.resolve(scope, sym) else { continue };
        let given = attrs.get("Modifiers").cloned().unwrap_or_default();
        let mut mods: Vec<String> = top_level(&given).into_iter().map(|(a, b)| given[a..b].trim().to_string()).collect();
        // (an input not connected: its value switched, the one given, else the default)
        for (p, ty, ..) in lib.members(scope, sym) {
            // (an array input, `Ok[N]`, as it is: a scalar switch, `if force then v > 0.5 else {…}`,
            // has not its shape, which rumoca refuses; nor an open one's scalar preset)
            // ponytail: not forceable by hand; an element's switch each if that is wanted
            if lib.member_is_array(scope, sym, &p) {
                continue;
            }
            let last = ty.rsplit('.').next().unwrap_or("");
            // (an open Integer input: its preset, as a run takes it, not forceable by hand)
            // (its own modifiers kept, `Fbk(start = 3) = 3`, not given twice)
            if let Some(o) = open.iter().find(|o| o.0 == inst && o.1 == p && o.2 == "Integer") {
                match mods.iter().position(|m| mod_parts(m).0 == p) {
                    Some(k) => mods[k] = format!("{} = {}", mod_parts(&mods[k]).1, o.3),
                    None => mods.push(format!("{p} = {}", o.3)),
                }
                continue;
            }
            if !(last.starts_with("Real") || last.starts_with("Boolean")) || !last.ends_with("Input") || wired.contains(&format!("{inst}.{p}")) {
                continue;
            }
            let boolean = last.starts_with("Boolean");
            // (a value it gives itself switched with its own modifiers kept, `Position(start = 20) = 80`; an
            // open input with modifiers of its own, `Position(start = 20)`, switched in them, not given
            // twice, its own start the value while not forced)
            let k = mods.iter().position(|m| mod_parts(m).0 == p);
            let (head, value) = match k.map(|k| mod_parts(&mods[k])) {
                Some((_, head, Some(v))) => (head.to_string(), v.to_string()),
                own => match open.iter().find(|o| o.0 == inst && o.1 == p) {
                    Some(o) => (own.map_or(p.clone(), |(_, h, _)| h.to_string()), o.3.clone()),
                    None => continue,
                },
            };
            let (f, v) = switch(&format!("{inst}.{p}"), boolean, &mut decls);
            let m = format!("{head} = if {f} then {v} else ({value})");
            match k {
                Some(k) => mods[k] = m,
                None => mods.push(m),
            }
        }
        // (the values its class binds: its forceable copy switches them all, one copy for every part of
        // the class; a value a part sets itself is its own as given, the copy's switch off)
        let values = bound.entry(q.clone()).or_insert_with(|| lib.bound_values(&q)).clone();
        if !values.is_empty() {
            // (its name taken by another class's copy, A_B.C's beside A.B_C's: an underscore more)
            let mut class = format!("fabelica_forced_{}", q.replace('.', "_"));
            while made.get(&class).is_some_and(|o| *o != q) {
                class.push('_');
            }
            if made.insert(class.clone(), q.clone()).is_none() {
                let switched: Vec<String> = values.iter().map(|(n, b, boolean)| format!("{n} = if force__{n} then {} else {b}", if *boolean { format!("forceval__{n} > 0.5") } else { format!("forceval__{n}") })).collect();
                let inputs: String = values.iter().map(|(n, ..)| format!("  input Boolean force__{n};\n  input Real forceval__{n};\n")).collect();
                classes += &format!("model {class} \"{q}, its values forceable by hand\"\n  extends {q}({});\n{inputs}end {class};\n", switched.join(", "));
            }
            for (n, _, boolean) in &values {
                if own_mod(&mods, n).is_some() {
                    mods.push(format!("force__{n} = false"));
                    mods.push(format!("forceval__{n} = 0"));
                    continue;
                }
                let (f, v) = switch(&format!("{inst}.{n}"), *boolean, &mut decls);
                let v = v.trim_end_matches(" > 0.5").to_string();
                mods.push(format!("force__{n} = {f}"));
                mods.push(format!("forceval__{n} = {v}"));
            }
            *sym = class;
        }
        let joined = mods.join(", ");
        if joined != given.trim() {
            attrs.insert("Modifiers".into(), joined);
        }
    }
    (classes, decls, forces)
}

/// The inputs of a run that force signal `to` (a connector, `pump.on`; the diagram's output): its
/// switch, its value.
pub fn force_inputs(to: &str) -> (String, String) {
    let n = to.replace('.', "__");
    (format!("force__{n}"), format!("forceval__{n}"))
}

/// What a linearization changes in the model it runs (`linearization`): its analysis points'
/// connections as equations with an input of its own (`to = from + u`, a loop opened: `to = u`),
/// the open inputs it varies driven by an input of its own (`v1.Position = u`).
#[derive(Default)]
pub(super) struct LinPlan {
    /// (the connection's item, "in" or "loop", from, to, its input)
    pub(super) points: Vec<(usize, &'static str, String, String, String)>,
    /// (the open input, `v1.Position`, its input)
    pub(super) opens: Vec<(String, String)>,
    /// (a dead time cut open, wherever it stands, `pump.dead`: what leaves it, `pump.dead.lin__w`,
    /// given by an input of its own)
    pub(super) cuts: Vec<(String, String)>,
    /// declarations and equations of its own, as they are (a training's inputs that give its
    /// learned controller's weights: `input Real learn__W1[8, 7];`, `net.W1 = learn__W1;`)
    pub(super) extra: Vec<(String, String)>,
    /// without the variables for the parts of a 3D look ([MoLib::shape_asks]): a run's text when
    /// the compile refused them
    pub(super) plain: bool,
}

/// The parts at MCU blocks' input pins that take the pad the chip's program sets on the pin
/// (fabelica#28, [`mcu_block::PAD`]): a GPIOPin (a GPIOInput, or a class extending one) whose Pin is
/// connected to the pin, its `ChipPull`, `ChipHigh`, `ChipLow` and `ChipDrive` the run's inputs
/// `spice__<block>__<pin>__<pull|high|low|drive>`, which the chip's bridge gives each step; a
/// PushButton its `ChipPull`. A Servo whose Pin an output pin feeds takes the width of the pin's
/// last pulse, `ChipPulse`, a Stepper whose Step one feeds (an UltrasonicSensor whose Trig) its count of rises, `ChipRises`
/// ([`mcu_block::OUT_PAD`], fabelica#27). The pin's own pull and drive need
/// no wire, as on the board.
// ponytail: a part at two blocks' pins takes the first one's
fn chip_pulls(kept: &mut [Item], items: &[Item], dir: Option<&std::path::Path>, lib: &MoLib, scope: &str) {
    let blocks: Vec<SpiceBlock> = spice_blocks(dir).into_iter().filter(|b| b.mcu.is_some()).collect();
    if blocks.is_empty() {
        return;
    }
    let class_of = |inst: &str| items.iter().find_map(|it| match it {
        Item::Sym { sym, attrs, .. } if attrs.get("InstName").is_some_and(|n| n == inst) => Some(sym.as_str()),
        _ => None,
    });
    // (what of the pad a part takes: a GPIOPin all of it, a PushButton its pull)
    let takes = |part: &str| class_of(part).and_then(|c| lib.resolve(scope, c)).map_or(0, |q| if lib.is_a(&q, "Fabelica.Electronics.GPIOPin", 0) { mcu_block::PAD.len() } else if lib.is_a(&q, "Fabelica.Electronics.PushButton", 0) { 1 } else { 0 });
    let is = |part: &str, class: &str| class_of(part).and_then(|c| lib.resolve(scope, c)).is_some_and(|q| lib.is_a(&q, class, 0));
    let mut given: Vec<(String, Vec<(String, String)>)> = vec![];
    for it in items {
        let Item::Conn { a, b, .. } = it else { continue };
        for (pin, other) in [(a, b), (b, a)] {
            let (Some((blk, p)), Some((part, at))) = (pin.split_once('.'), other.split_once('.')) else { continue };
            if !matches!(at, "Pin" | "Step" | "Trig") || given.iter().any(|g| g.0 == part) {
                continue;
            }
            let block = class_of(blk).and_then(|c| blocks.iter().find(|x| x.class == c));
            let n = takes(part);
            let out = |k: usize| mcu_block::OUT_PAD[k..=k].iter().map(|(x, _, var)| (var.to_string(), format!("{}__{x}", signal(blk, p)))).collect();
            if block.is_some_and(|x| x.ins.iter().any(|i| i == p)) && n > 0 && at == "Pin" {
                given.push((part.to_string(), mcu_block::PAD[..n].iter().map(|(x, _, var)| (var.to_string(), format!("{}__{x}", signal(blk, p)))).collect()));
            } else if block.is_some_and(|x| x.outs.iter().any(|o| o == p)) {
                // (a Servo's Pin takes the last pulse's width, a Stepper's Step its count of rises)
                if at == "Pin" && is(part, "Fabelica.Electronics.Servo") {
                    given.push((part.to_string(), out(0)));
                } else if (at == "Step" && is(part, "Fabelica.Electronics.Stepper")) || (at == "Trig" && is(part, "Fabelica.Electronics.UltrasonicSensor")) {
                    given.push((part.to_string(), out(1)));
                }
            }
        }
    }
    for it in kept.iter_mut() {
        let Item::Sym { attrs, .. } = it else { continue };
        let Some(set) = attrs.get("InstName").and_then(|n| given.iter().find(|g| g.0 == *n)).map(|g| g.1.clone()) else { continue };
        let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
        attrs.insert("Modifiers".into(), linearize::with_modifiers(&mods, &set));
    }
}

/// The parts at MCU blocks' I2C and SPI pins and of a line of their own at a pin (fabelica#16,
/// [`mcu_block::BUS_DEVICES`]), on their block's instance: each one's bus by the GPIOs its pins are wired to, as the RP2350 has them (I2C0's
/// SDA at GP0, 4, 8, …, I2C1's at GP2, 6, 10, …, each one's SCL one above; SPI0 at GP0–7 and 16–23,
/// SPI1 at GP8–15 and 24–29, in fours: RX, CSn, SCK, TX); a pin at a GPIO of no such function, or
/// at another bus than its others, said.
fn bus_devices(placed: &mut [(String, SpiceBlock)], items: &[Item], lib: &MoLib, scope: &str) -> Result<(), String> {
    let class_of = |inst: &str| items.iter().find_map(|it| match it {
        Item::Sym { sym, attrs, .. } if attrs.get("InstName").is_some_and(|n| n == inst) => Some(sym.as_str()),
        _ => None,
    });
    // (the connection sets: a part at another's pin, a second DS18B20 at the first's DQ, an OLED's SDA
    // at a BMP280's, wired to the block's pin as well)
    let mut up: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    fn root<'a>(up: &std::collections::HashMap<&'a str, &'a str>, mut x: &'a str) -> &'a str {
        while let Some(&n) = up.get(x) {
            x = n;
        }
        x
    }
    for it in items {
        if let Item::Conn { a, b, .. } = it {
            let (ra, rb) = (root(&up, a), root(&up, b));
            if ra != rb {
                up.insert(ra, rb);
            }
        }
    }
    let ends: std::collections::BTreeSet<&str> = items.iter().flat_map(|it| match it { Item::Conn { a, b, .. } => vec![a.as_str(), b.as_str()], _ => vec![] }).collect();
    // (an MCU block's pin: the block, the GPIO)
    fn pin_of<'a>(e: &'a str, placed: &[(String, SpiceBlock)]) -> Option<(&'a str, u32)> {
        let (blk, p) = e.split_once('.')?;
        p.strip_prefix("GP").and_then(|n| n.parse::<u32>().ok()).filter(|_| placed.iter().any(|(i, b)| i == blk && b.mcu.is_some())).map(|n| (blk, n))
    }
    // (the part, its block, its pin there, the GPIO)
    let mut wired: Vec<(&str, &str, &str, u32)> = vec![];
    for (pin, (blk, n)) in ends.iter().filter_map(|&e| Some((e, pin_of(e, placed)?))) {
        for &other in ends.iter().filter(|e| pin_of(e, placed).is_none() && root(&up, e) == root(&up, pin)) {
            if let Some((part, at)) = other.split_once('.') {
                wired.push((part, blk, at, n));
            }
        }
    }
    let mut seen: Vec<(&str, &str)> = vec![];
    for &(part, blk, _, _) in &wired {
        if seen.contains(&(part, blk)) {
            continue;
        }
        seen.push((part, blk));
        let Some(&(_, kind, bus, pins, _)) = class_of(part).and_then(|c| lib.resolve(scope, c)).and_then(|q| mcu_block::BUS_DEVICES.iter().find(|d| lib.is_a(&q, d.0, 0))) else { continue };
        let gpio = |name: &str| wired.iter().find(|w| w.0 == part && w.1 == blk && w.2 == name).map(|w| w.3);
        // (its pins at the block's output pins: the bridge drives what the chip reads there; at an input pin
        // the model's voltage would, each step)
        let ins = placed.iter().find(|(i, _)| i == blk).map_or(vec![], |(_, b)| b.ins.clone());
        if let Some(&(_, _, at, n)) = wired.iter().find(|w| w.0 == part && w.1 == blk && ins.contains(&format!("GP{}", w.3))) {
            return Err(format!("{part}: its {at} at {blk}'s input pin GP{n}: a part of a bus or a line of its own is at output pins, `out` in its .mcu.json"));
        }
        let (bus, pins) = if bus == "pin" {
            // (a line of its own: at any pin)
            let Some(n) = gpio(pins[0]) else { return Err(format!("{part}: its {} is to be at {blk}'s pin", pins[0])) };
            (0, vec![n])
        } else if bus == "spi" {
            // (SCK and CS needed; SDI where wired: SCK and SDI at their functions of one SPI)
            let (Some(sck), Some(cs)) = (gpio("SCK"), gpio("CS")) else { return Err(format!("{part}: its SCK and CS are to be at {blk}'s pins")) };
            for (k, name) in pins[..2].iter().enumerate() {
                if let Some(n) = gpio(name).filter(|n| n % 4 != 2 + k as u32 || (n >> 3) & 1 != (sck >> 3) & 1) {
                    return Err(format!("{part}: its {name} at GP{n}: not the {} of SPI{} (SPI0 at GP0–7 and GP16–23, SPI1 at GP8–15 and GP24–29, each four RX, CSn, SCK, TX: SCK at GP2, 6, 10, …, SDI at the TX one above)", ["SCK", "TX"][k], (sck >> 3) & 1));
                }
            }
            ((sck >> 3) & 1, vec![cs])
        } else {
            let (Some(sda), Some(scl)) = (gpio("SDA"), gpio("SCL")) else { return Err(format!("{part}: its SDA and SCL are to be at {blk}'s pins")) };
            if sda % 2 != 0 || scl % 2 != 1 || (scl >> 1) & 1 != (sda >> 1) & 1 {
                return Err(format!("{part}: SDA at GP{sda}, SCL at GP{scl}: no I2C's pair (I2C0: SDA at GP0, 4, 8, …, SCL at GP1, 5, 9, …; I2C1: SDA at GP2, 6, 10, …, SCL at GP3, 7, 11, …)"));
            }
            ((sda >> 1) & 1, vec![sda, scl])
        };
        if let Some(m) = placed.iter_mut().find(|(i, _)| i == blk).and_then(|(_, b)| b.mcu.as_mut()) {
            m.devices.push(mcu_block::BusDevice { inst: part.to_string(), kind, bus, pins });
        }
    }
    Ok(())
}

/// The diagram's material flow parts (fabelica#29, [`super::flow`]) at any depth of its model (a
/// factory of stations, each a model of its parts): each component of a Handling class Rapier takes
/// ([`FLOW_CLASSES`]) by its path (`a5.filler`, `robot[2].gripper`), where the model has a source (else
/// none: a Conveyor alone is no material flow). `bind` (a run's text): each one's `Flow…` variable bound
/// to the run's input `flow__<path>__<x>` by a modifier of its top-level component, `a5(filler.FlowCount
/// = …)`, an array's elements' by an array, `robot(gripper.FlowCount = {…, …})`: on the diagram's part
/// where it is one; else returned, for the run's text (an array of stations, a part of no place). Not a
/// quick check's, whose places in the text stay as written.
#[allow(clippy::type_complexity)]
fn flow_parts(kept: &mut [Item], lib: &MoLib, text: &str, scope: &str, bind: bool, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> (Vec<FlowPart>, Vec<(String, Vec<(String, String)>)>) {
    let (doc, _) = lib.with_diagram(text);
    let kind_of = |ty: &str| FLOW_CLASSES.iter().find(|(c, _)| ty == *c || doc.is_a(ty, c, 0)).map(|x| x.1);
    let mut found = vec![];
    doc.flow_in(scope, "", 0, &[], &[], &|ty| kind_of(ty).is_some(), true, &mut found);
    let (mut parts, files): (Vec<FlowPart>, Vec<Option<(Result<String, String>, Option<String>)>>) = found.iter().filter_map(|f| {
        let kind = kind_of(&f.ty)?;
        // (a parameter as its declaration gives it, else its class's default: a String or a number,
        // which the run's values have not; a source's Workpiece, `"Fabelica.Handling.Bottle"`, a class
        // of the folder's that extends WorkpieceSource(Workpiece = "…") too)
        let given = |name: &str| f.mods.iter().position(|(k, _)| k == name).map(|i| element(f.mods[i].1.trim(), f.subs.get(i).map_or(&[][..], |s| s.as_slice())));
        let param = |name: &str| given(name).or_else(|| doc.symbol_in("", &f.ty).and_then(|d| d.params.iter().find(|p| p.0 == name).map(|p| p.1.trim().to_string()))).map(|v| v.trim_matches('"').to_string());
        let workpiece = param("Workpiece").filter(|w| kind == FlowKind::Source && !w.is_empty()).map(|w| workpiece_class(&doc, if doc.resolve(&f.owner, &w).is_some() { &f.owner } else { scope }, &w));
        // (a Fixture's File, `modelica://Package/…` or `file:///…`, as the 3D view reads it; read where
        // the parts' signals are bound, a run's and a check's, not a linearization's; a String in quotes:
        // a parameter's name, `File = wheelFile`, is not looked up, said)
        let quoted = given("File").is_none_or(|v| v.starts_with('"'));
        let file = (kind == FlowKind::Fixture && bind).then(|| param("File").filter(|f| !f.is_empty()).map(|f| if quoted { Ok(f) } else { Err(f) })).flatten();
        let friction = matches!(kind, FlowKind::Fixture | FlowKind::Plate).then(|| param("Friction").map(|v| v.parse::<f32>().map_err(|_| v))).flatten();
        let pieces = param("Collision").filter(|_| kind == FlowKind::Fixture).and_then(|v| [("Convex", true), ("Hulls", false)].into_iter().find(|(w, _)| v.ends_with(w)).map(|x| x.1));
        // (its Detail, m: the narrowest gap a workpiece goes into, those narrower closed for the physics)
        let detail = param("Detail").filter(|_| kind == FlowKind::Fixture);
        // (a barrier's Attribute: the name of a parameter of the workpieces' class it tells)
        let attribute = param("Attribute").filter(|a| kind == FlowKind::Barrier && !a.is_empty());
        let vars = doc.members("", &f.ty).into_iter().map(|m| m.0).collect();
        Some((FlowPart { inst: f.path.clone(), kind, workpiece, mesh: None, friction, pieces, attribute, vars }, file.map(|f| (f, detail))))
    }).unzip();
    if !parts.iter().any(|p| p.kind == FlowKind::Source) {
        return (vec![], vec![]);
    }
    // (its mesh read once there is a material flow: a CAD file of many MB not for a diagram without a source)
    // (a Fixture's Detail not given, or below 0: a third of the narrowest workpiece's width, a gap
    // none of them goes into; the same on any computer, not by how fast it runs)
    let narrowest = parts.iter().filter_map(|p| p.workpiece.as_ref()?.as_ref().ok()).map(|c| c.size[0].min(c.size[1]) as f64).filter(|w| *w > 0.0).fold(f64::INFINITY, f64::min);
    let auto = if narrowest.is_finite() { narrowest / 3.0 } else { 0.0 };
    for (p, f) in parts.iter_mut().zip(files) {
        p.mesh = f.map(|(f, detail)| {
            let detail = detail.map_or(Ok(auto), |d| d.parse::<f64>().ok().filter(|d| d.is_finite()).map(|d| if d < 0.0 { auto } else { d }).ok_or(format!("Detail: a length in m, not {d}")))?;
            f.map_err(|e| format!("a String in quotes, the file's own name, not {e}")).and_then(|f| super::flow::fixture_file(&f, detail, dir, libs))
        });
    }
    if !bind {
        return (parts, vec![]);
    }
    let outs = parts.iter().flat_map(|p| flow_outputs(p).into_iter().filter(|(v, _)| p.vars.is_empty() || p.vars.contains(*v)).map(|(v, i)| (p.inst.clone(), v, i))).collect();
    let raw = bind_parts(kept, outs);
    (parts, raw)
}

/// The variables of the parts the run sets (`filler.FlowCount`, `toRobot.MqttValue`), each part by its
/// path (`a5.filler`), bound to the run's inputs: by a modifier of the part's top-level component,
/// `a5(filler.FlowCount = …)`, an array's elements' by an array, `robot(gripper.FlowCount = {…, …})`:
/// on the diagram's part where it is one; else returned, for the run's text (an array of stations, a
/// part of no place).
fn bind_parts(kept: &mut [Item], outs: Vec<(String, &'static str, String)>) -> Vec<(String, Vec<(String, String)>)> {
    // (each output by its top-level component and its path from there, `filler.FlowCount`, with the
    // subscripts on the way, `robot[2]`'s 2: an array's elements' values one array, nested as they are)
    let mut binds: Vec<(String, Vec<(String, Vec<(Vec<usize>, String)>)>)> = vec![];
    for (inst, var, input) in outs {
        let segs: Vec<&str> = inst.split('.').collect();
        let name = |s: &str| s.split('[').next().unwrap_or(s).to_string();
        let subs: Vec<usize> = segs.iter().flat_map(|s| s.split_once('[').map_or(vec![], |(_, i)| i.trim_end_matches(']').split(',').filter_map(|k| k.trim().parse().ok()).collect())).collect();
        let key = segs[1..].iter().map(|s| name(s)).chain([var.to_string()]).collect::<Vec<_>>().join(".");
        let top = name(segs[0]);
        let at = match binds.iter().position(|b| b.0 == top) {
            Some(k) => k,
            None => {
                binds.push((top.clone(), vec![]));
                binds.len() - 1
            }
        };
        match binds[at].1.iter_mut().find(|k| k.0 == key) {
            Some(k) => k.1.push((subs, input)),
            None => binds[at].1.push((key, vec![(subs, input)])),
        }
    }
    fn nest(vals: &[(Vec<usize>, String)], level: usize) -> String {
        if vals.first().is_none_or(|v| v.0.len() <= level) {
            return vals.first().map_or(String::new(), |v| v.1.clone());
        }
        let mut idx: Vec<usize> = vals.iter().map(|v| v.0[level]).collect();
        idx.sort_unstable();
        idx.dedup();
        format!("{{{}}}", idx.iter().map(|i| nest(&vals.iter().filter(|v| v.0[level] == *i).cloned().collect::<Vec<_>>(), level + 1)).collect::<Vec<_>>().join(", "))
    }
    let mut raw = vec![];
    for (top, keys) in binds {
        let set: Vec<(String, String)> = keys.iter().map(|(k, vals)| (k.clone(), nest(vals, 0))).collect();
        match kept.iter_mut().find(|it| matches!(it, Item::Sym { attrs, .. } if attrs.get("InstName") == Some(&top))) {
            Some(Item::Sym { attrs, .. }) => {
                let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
                attrs.insert("Modifiers".into(), super::syntax::with_nested(&mods, &set));
            }
            _ => raw.push((top, set)),
        }
    }
    raw
}

/// The diagram's MQTT blocks (fabelica#40, [`super::mqtt`]) at any depth of its model, found as its
/// material flow's parts are: each by its path, its Topic, Field, QoS and Retain as its declaration or
/// its class gives them (a String in quotes: a parameter's name is not looked up, said). `bind` (a
/// run's text): the variables the run sets bound to its inputs.
#[allow(clippy::type_complexity)]
fn mqtt_parts(kept: &mut [Item], lib: &MoLib, text: &str, scope: &str, bind: bool) -> (Vec<MqttPart>, Vec<(String, Vec<(String, String)>)>) {
    let (doc, _) = lib.with_diagram(text);
    let kind_of = |ty: &str| MQTT_CLASSES.iter().find(|(c, _)| ty == *c || doc.is_a(ty, c, 0)).map(|x| x.1);
    let mut found = vec![];
    doc.flow_in(scope, "", 0, &[], &[], &|ty| kind_of(ty).is_some(), true, &mut found);
    let parts = found.iter().filter_map(|f| Some((f, kind_of(&f.ty)?))).map(|(f, kind)| {
        let given = |name: &str| f.mods.iter().position(|(k, _)| k == name).map(|i| element(f.mods[i].1.trim(), f.subs.get(i).map_or(&[][..], |s| s.as_slice())));
        let param = |name: &str| given(name).or_else(|| doc.symbol_in("", &f.ty).and_then(|d| d.params.iter().find(|p| p.0 == name).map(|p| p.1.trim().to_string())));
        let quoted = |name: &str| match param(name) {
            None => Ok(String::new()),
            // (one string, its escapes read: not `"plant/" + "t101"`, an expression)
            Some(v) if lex(&v).len() == 1 && lex(&v)[0].k == Kind::Str => Ok(v[1..v.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\")),
            Some(v) => Err(format!("MQTT: {}.{name} = {v}: a String in quotes (a parameter's name, an expression is not worked out)", f.path)),
        };
        // (a Topic or Field not read, `Prefix + "/cmd"`: kept with the block, a run at a broker refuses
        // it; a Check, a linearization, a run with MQTT off do not need it)
        let read = || -> Result<(String, String), String> {
            let topic = quoted("Topic")?;
            let publish = matches!(kind, MqttKind::Publish | MqttKind::PublishBoolean);
            if kind != MqttKind::Connection && topic.is_empty() {
                return Err(format!("MQTT: {}: its Topic is empty", f.path));
            }
            if publish && topic.contains(['+', '#']) {
                return Err(format!("MQTT: {}: Topic {topic}: a filter's + and # are for a Subscribe; a message goes to one topic", f.path));
            }
            // (+ a level of its own, # the last one: `a/+/c`, `a/#`; not `a+`, `a/#/c`)
            if matches!(kind, MqttKind::Subscribe | MqttKind::SubscribeBoolean) && !rumqttc::valid_filter(&topic) {
                return Err(format!("MQTT: {}: Topic {topic}: no filter: + stands for a whole level, # for the last ones (a/+/c, a/#)", f.path));
            }
            Ok((topic, quoted("Field")?))
        };
        let ((topic, field), bad) = read().map_or_else(|e| (Default::default(), Some(e)), |x| (x, None));
        MqttPart { inst: f.path.clone(), kind, topic, field, qos: param("QoS").and_then(|v| v.parse().ok()).unwrap_or(0), retain: param("Retain").is_some_and(|v| v == "true"), bad }
    }).collect::<Vec<_>>();
    if !bind || parts.is_empty() {
        return (parts, vec![]);
    }
    let outs = parts.iter().flat_map(|p| mqtt_outputs(p).into_iter().map(|(v, i)| (p.inst.clone(), v, i))).collect();
    let raw = bind_parts(kept, outs);
    (parts, raw)
}

/// The diagram's requirement blocks ([`super::requirements`]) at any depth of its model, found as its
/// MQTT blocks are, each with its declaration's description, their ReqState bound to the run's inputs.
#[allow(clippy::type_complexity)]
fn requirement_parts(kept: &mut [Item], lib: &MoLib, text: &str, scope: &str) -> (Vec<ReqPart>, Vec<(String, Vec<(String, String)>)>) {
    let (doc, _) = lib.with_diagram(text);
    let kind_of = |ty: &str| REQ_CLASSES.iter().find(|(c, _)| ty == *c || doc.is_a(ty, c, 0)).map(|x| x.1);
    let mut found = vec![];
    doc.flow_in(scope, "", 0, &[], &[], &|ty| kind_of(ty).is_some(), true, &mut found);
    // (an Always' Condition written in the diagram, at its top level: its alternatives, two or more)
    let alts = |inst: &str, kind: ReqKind| -> Vec<String> {
        let mods = kept.iter().find_map(|it| match it {
            Item::Sym { attrs, .. } if kind == ReqKind::Always && attrs.get("InstName").map(String::as_str) == Some(inst) => attrs.get("Modifiers"),
            _ => None,
        });
        let cond = mods.and_then(|m| super::linearize::modifier_values(m).into_iter().find(|(k, _)| k == "Condition").map(|(_, v)| v));
        cond.map(|c| super::requirements::alternatives(&c)).filter(|a| a.len() > 1).unwrap_or_default()
    };
    let parts: Vec<ReqPart> = found.iter().filter_map(|f| { let kind = kind_of(&f.ty)?; Some(ReqPart { inst: f.path.clone(), kind, text: f.desc.clone(), alts: alts(&f.path, kind) }) }).collect();
    if parts.is_empty() {
        return (parts, vec![]);
    }
    let raw = bind_parts(kept, parts.iter().map(|p| (p.inst.clone(), "ReqState", req_signal(&p.inst, "state"))).collect());
    (parts, raw)
}

/// The invariants the classes of the diagram's parts bring (`annotation(__fabelica(invariants = {"Angle >= 0"}))`),
/// at any depth: each instance's, its names prefixed with its path (`barrier.Angle >= 0`): (its path, the
/// invariant). A proof's only: no run reads them.
pub(super) fn library_invariants(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<Vec<(String, String)>, String> {
    let text = write(items)?.trim_start_matches('\u{feff}').to_string();
    let scope = scope_of(&text);
    let lib = MoLib::for_dir(dir, libs);
    let (doc, _) = lib.with_diagram(&text);
    // (its class's own and those of the classes it extends, a user's `MyBarrier extends Barrier` too, each
    // once; and the names of its components, its bases' too, the names an invariant's prefix goes on)
    fn of(doc: &MoLib, ty: &str, depth: usize, out: &mut Vec<String>, names: &mut Vec<String>) {
        let Some(c) = doc.find(ty).filter(|_| depth < 8) else { return };
        if let Some(V::Arr(xs)) = super::molib::annotation(&c.annotation).get("__fabelica").and_then(|f| f.get("invariants")) {
            for x in xs {
                if let V::Str(t) = x {
                    if !out.contains(t) {
                        out.push(t.clone());
                    }
                }
            }
        }
        names.extend(c.components.keys().cloned());
        let up = ty.rsplit_once('.').map_or("", |p| p.0);
        for e in &c.extends {
            if let Some(b) = doc.resolve(up, &e.base_name.to_string()) {
                of(doc, &b, depth + 1, out, names);
            }
        }
    }
    let of = |ty: &str| {
        let (mut out, mut names) = (vec![], vec![]);
        of(&doc, ty, 0, &mut out, &mut names);
        (out, names)
    };
    let mut found = vec![];
    let has = |ty: &str| !of(ty).0.is_empty();
    doc.flow_in(&scope, "", 0, &[], &[], &has, false, &mut found);
    // (inside a part found, the parts found there too: a user's Gate holding a Barrier, at any depth)
    let mut i = 0;
    while i < found.len() && found.len() < 10_000 {
        let (ty, at) = (found[i].ty.clone(), format!("{}.", found[i].path));
        let mut inner = vec![];
        doc.flow_in(&ty, &at, 1, &[], &[], &has, false, &mut inner);
        found.extend(inner);
        i += 1;
    }
    // (the diagram's own class's, its names as they are)
    let (own, own_names) = of(&scope);
    let mut out: Vec<(String, String)> = own.into_iter().map(|l| (String::new(), prefixed(&l, "", &own_names))).collect();
    out.extend(found.iter().flat_map(|f| {
        let (lines, names) = of(&f.ty);
        lines.into_iter().map(move |l| (f.path.clone(), prefixed(&l, &f.path, &names)))
    }));
    Ok(out)
}

/// The diagram's own Invariant blocks' Conditions as candidates of a proof by induction, where they read as
/// ones: `a and b` each on its own, `g or b` (`g`, a name or `not` and one; two at most) as `not g => b`, as
/// a proof's kept ones are written into a block; others left to the block alone. A candidate's bound then
/// tightens the step that proves the block.
pub(super) fn own_invariants(items: &[Item]) -> Vec<String> {
    let lit = |g: &str| {
        let g = g.trim();
        let (n, neg) = g.strip_prefix("not ").map_or((g, false), |r| (r.trim(), true));
        // (a name, `pre(x)` too: no spaces, no relation)
        (!n.is_empty() && !n.contains([' ', '<', '>', '='])).then(|| if neg { n.to_string() } else { format!("not {n}") })
    };
    // (split at a word outside brackets; a part in brackets of its own, `(x >= 0)`, without them)
    fn split<'a>(c: &'a str, word: &str) -> Vec<&'a str> {
        let (mut out, mut depth, mut from) = (vec![], 0i32, 0);
        for (i, ch) in c.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ if depth == 0 && c[i..].starts_with(word) => {
                    out.push(&c[from..i]);
                    from = i + word.len();
                }
                _ => {}
            }
        }
        out.push(&c[from..]);
        out.into_iter().map(|t| {
            let t = t.trim();
            // (its first bracket closed by its last character: `(x >= 0)`, not `(a + b) * (c)`)
            let mut d = 0;
            let closes = t.char_indices().find_map(|(i, ch)| {
                d += match ch { '(' => 1, ')' => -1, _ => 0 };
                (d == 0).then_some(i)
            });
            if t.starts_with('(') && closes == Some(t.len() - 1) { t[1..t.len() - 1].trim() } else { t }
        }).collect()
    }
    // (`implies(a, b)`, the library's function, as `not a or b`: its two arguments at the comma outside
    // brackets)
    let unfold = |c: &str| -> String {
        let c = c.trim();
        let Some(body) = ["Fabelica.Automation.Requirements.implies(", "implies("].iter().find_map(|p| c.strip_prefix(p)).and_then(|r| r.strip_suffix(')')) else { return c.to_string() };
        let (mut depth, mut comma, mut ok) = (0i32, None, true);
        for (i, ch) in body.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    ok &= depth >= 0;
                }
                ',' if depth == 0 => {
                    ok &= comma.is_none();
                    comma = Some(i);
                }
                _ => {}
            }
        }
        match comma {
            Some(i) if ok && depth == 0 => {
                let (a, b) = (body[..i].trim(), body[i + 1..].trim());
                // (a `not` off a name or one bracketed group only: `not a or b` is no single premise's)
                let single = |x: &str| {
                    let mut d = 0;
                    !x.contains(' ') || (x.starts_with('(') && x.char_indices().find_map(|(i, ch)| {
                        d += match ch { '(' => 1, ')' => -1, _ => 0 };
                        (d == 0).then_some(i)
                    }) == Some(x.len() - 1))
                };
                let na = match a.strip_prefix("not ").map(str::trim) {
                    Some(x) if single(x) => x.to_string(),
                    _ if !a.contains(' ') => format!("not {a}"),
                    _ => format!("not ({a})"),
                };
                format!("{na} or {b}")
            }
            _ => c.to_string(),
        }
    };
    let lines = |c: &str| -> Vec<String> {
        let c = &unfold(c);
        let ors: Vec<&str> = split(c, " or ");
        if ors.len() == 1 {
            return split(c, " and ").into_iter().map(str::to_string).collect();
        }
        let guards: Option<Vec<String>> = ors[..ors.len() - 1].iter().map(|g| lit(g)).collect();
        match guards {
            Some(g) if g.len() <= 2 && !ors[ors.len() - 1].contains(" and ") => vec![format!("{} => {}", g.join(" and "), ors[ors.len() - 1].trim())],
            _ => vec![],
        }
    };
    items
        .iter()
        .filter_map(|it| match it {
            Item::Sym { sym, attrs, .. } if sym.ends_with(".Requirements.Invariant") => attrs.get("Modifiers"),
            _ => None,
        })
        .flat_map(|m| top_level(m).into_iter().find_map(|(a, b)| match mod_parts(m[a..b].trim()) {
            ("Condition", _, Some(v)) => Some(lines(v.trim())),
            _ => None,
        }))
        .flatten()
        .collect()
}

/// An invariant's names prefixed with a part's path where they are its class's (`names`: its components'),
/// its words (`and`, `not`, `pre`, `time`), numbers, functions and other names (`Modelica.Constants.pi`) as
/// they are.
fn prefixed(line: &str, path: &str, names: &[String]) -> String {
    let mut out = String::new();
    let mut chars = line.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch.is_ascii_alphabetic() || ch == '_' {
            // (a name's dotted parts with it; its subscripts' names on their own, prefixed too)
            let after = out.ends_with('.');
            let mut end = i + ch.len_utf8();
            while let Some(&(j, c)) = chars.peek() {
                if c.is_ascii_alphanumeric() || matches!(c, '_' | '.') {
                    end = j + c.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            let word = &line[i..end];
            // (a function's name, `abs(`, and the expression's words as they are)
            let call = line[end..].trim_start().starts_with('(');
            let own = names.iter().any(|n| word.split(['.', '[']).next() == Some(n.as_str()));
            if path.is_empty() || after || call || !own || matches!(word, "and" | "or" | "not" | "pre" | "time" | "true" | "false" | "if" | "then" | "else" | "elseif" | "der") {
                out += word;
            } else {
                out += &format!("{path}.{word}");
            }
        } else if ch.is_ascii_digit() {
            // (a number, its exponent's letter with it: 1e-3)
            out.push(ch);
            while let Some(&(_, c)) = chars.peek() {
                if c.is_ascii_digit() || c == '.' || c == 'e' || c == 'E' || (matches!(c, '-' | '+') && out.ends_with(['e', 'E'])) {
                    out.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// A scalar parameter's modifier value (a Topic, a Workpiece; not a vector's): of an array's modifier
/// with one value for each element, `rx[2](Topic = {"t/1", "t/2"})`, its element's, by `subs`, the
/// subscripts from where it is written down to the part ([`super::molib::FlowFound::subs`]); any
/// other as it is.
fn element(value: &str, subs: &[usize]) -> String {
    let mut cur = value.trim().to_string();
    for &k in subs {
        let Some(inner) = cur.strip_prefix('{').and_then(|c| c.strip_suffix('}')) else { break };
        let parts = super::syntax::top_level(inner);
        let Some(&(a, b)) = parts.get(k.wrapping_sub(1)) else { break };
        cur = inner[a..b].trim().to_string();
    }
    cur
}

/// The class of workpieces `name` (Fabelica.Handling.Bottle, one of the folder's): its shape (a
/// cylinder where it says so or has a Diameter), its size and mass from its parameters' defaults
/// (numbers as written; mm, kg, ml), its look.
fn workpiece_class(lib: &MoLib, scope: &str, name: &str) -> Result<super::flow::WorkpieceClass, String> {
    let q = lib.resolve(scope, name).ok_or_else(|| format!("its Workpiece, {name}: no such class"))?;
    let d = lib.symbol_in("", &q).ok_or_else(|| format!("its Workpiece, {name}: no such class"))?;
    let num = |n: &str| d.params.iter().find(|p| p.0 == n).and_then(|p| p.1.trim().parse::<f64>().ok());
    let shape = match d.params.iter().find(|p| p.0 == "Shape").map(|p| p.1.trim().rsplit('.').next().unwrap_or("").to_string()).as_deref() {
        Some("Cylinder") => 1,
        Some("Box") => 0,
        _ => u8::from(num("Diameter").is_some()),
    };
    let mm = |n: &str, or: f64| (num(n).unwrap_or(or) / 1000.0) as f32;
    let size = match shape {
        1 => [mm("Diameter", 50.0), mm("Diameter", 50.0), mm("Height", 100.0)],
        _ => [mm("Length", 50.0), mm("Width", 50.0), mm("Height", 50.0)],
    };
    if size.iter().any(|x| !(*x > 0.0)) {
        return Err(format!("its Workpiece, {name}: its size is to be above 0 (Diameter or Length, Width, and Height, in mm)"));
    }
    let values = d.params.iter().filter_map(|p| Some((p.0.clone(), serde_json::json!(p.1.trim().parse::<f64>().ok()?)))).collect();
    Ok(super::flow::WorkpieceClass { name: q, shape, size, mass: num("Mass").unwrap_or(0.2) as f32, friction: num("Friction").unwrap_or(0.8).max(0.0) as f32, edge: mm("EdgeRadius", 1.0).max(0.0), material: match d.params.iter().find(|p| p.0 == "Material").map(|p| p.1.trim().rsplit('.').next().unwrap_or("").to_string()).as_deref() {
        Some("Glass") => 1,
        Some("Metal") => 2,
        _ => 0,
    }, volume: num("Volume").unwrap_or(0.0), look: d.shape3d.clone(), values })
}

pub(super) fn prepare(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], force: bool) -> Result<Prepared, String> {
    prepare_with(items, dir, libs, force, &LinPlan::default())
}

pub(super) fn prepare_with(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], force: bool, plan: &LinPlan) -> Result<Prepared, String> {
    // (its signal connections forceable by hand: an equation of their own, not a connect)
    let all = MoLib::for_dir(dir, libs);
    let lib = force.then_some(&all);
    // (a byte order mark of its file off: the diagram's text read as it is now, its parts found in it)
    let text0 = write(items)?.trim_start_matches('\u{feff}').to_string();
    let scope0 = scope_of(&text0);
    // (what fabelica can say in its own words before rumoca says it in its own: it stops here)
    let errors: Vec<String> = lint(items, &all, &scope0).into_iter().filter(|f| f.error).map(|f| f.message).collect();
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    // (a check: an open input 0 or false, as a run takes it, by an equation of its own)
    let open = if force { vec![] } else { open_inputs(items, &all, &scope0) };
    let forces = lib.map_or(vec![], |lib| forceable(items, lib, &scope0));
    let mut kept: Vec<Item> = items.iter().enumerate().filter(|(k, _)| !forces.iter().any(|f| f.0 == *k) && !plan.points.iter().any(|p| p.0 == *k)).map(|(_, it)| it.clone()).collect();
    // (a recipe's values given to its procedures' parameters, as the POL gives them)
    super::recipe::give_values(&mut kept, &all, &scope0)?;
    // (the pull resistor an MCU block's program sets on an input pin, to the part at that pin)
    chip_pulls(&mut kept, items, dir, &all, &scope0);
    let (mut flows, mut flow_binds) = flow_parts(&mut kept, &all, &text0, &scope0, force, dir, libs);
    let (mut mqtts, mqtt_binds) = mqtt_parts(&mut kept, &all, &text0, &scope0, force);
    flow_binds.extend(mqtt_binds);
    // (its requirements: a run's only)
    let (reqs, req_binds) = if force { requirement_parts(&mut kept, &all, &text0, &scope0) } else { (vec![], vec![]) };
    flow_binds.extend(req_binds);
    let (forced_classes, value_decls, value_forces) = match lib {
        Some(lib) => forceable_values(&mut kept, items, lib, &scope0),
        None => (String::new(), vec![], vec![]),
    };
    // (a byte order mark of its file: not in the middle of what is compiled)
    let mut src = write(&kept)?.trim_start_matches('\u{feff}').to_string();
    // (the material flow's parts whose top-level component is no part of the diagram, an array of stations
    // or one of no place: their outputs bound in the text, as the diagram's are by their modifiers)
    // (one the model inherits: in the extends clause of the base that declares it; one of its own not
    // there. Not bound, `Station a4, a5;` not read: its parts left out, said as the run starts)
    let doc = (!flow_binds.is_empty()).then(|| all.with_diagram(&text0).0);
    let mut unbound: Vec<String> = vec![];
    for (top, set) in &flow_binds {
        let own = doc.as_ref().and_then(|d| d.find(&scope0)).is_some_and(|c| c.components.contains_key(top));
        let declares = |base: &str| doc.as_ref().and_then(|d| Some((d, d.resolve(&scope0, base)?))).is_some_and(|(d, b)| d.members("", &b).iter().any(|m| m.0 == *top));
        let inherited = || (!own).then(|| super::syntax::with_extends_modifiers(&src, top, set, &declares)).flatten();
        match super::syntax::with_decl_modifiers(&src, top, set).or_else(inherited) {
            Some(bound) => src = bound,
            None => unbound.push(top.clone()),
        }
    }
    let top_of = |inst: &str| inst.split(['.', '[']).next().unwrap_or(inst).to_string();
    flows.retain(|f| !unbound.contains(&top_of(&f.inst)));
    // (a requirement of one not bound, `Always a, b;`: not watched, its state no input of the run's; its
    // verdict says so)
    let (unwatched, kept_reqs): (Vec<ReqPart>, Vec<ReqPart>) = reqs.into_iter().partition(|r| unbound.contains(&top_of(&r.inst)));
    let reqs = kept_reqs;
    for m in mqtts.iter_mut().filter(|m| unbound.contains(&top_of(&m.inst)) && !mqtt_outputs(m).is_empty()) {
        m.bad = Some(format!("MQTT: {}: not bound to the run: its component's declaration not read, one component a declaration (`Station {}[2];`, not a list `Station a, b;`)", m.inst, top_of(&m.inst)));
    }
    let mut name = model_name(&src).ok_or("no model in this file")?;
    // a diagram of a package (`within P.Q;`): its package's root folder a source root. In its own
    // file there (Open class of a library's class, the project's package's): compiled as that file,
    // P.Q.Name, its text in the file's place: its package's classes by their short names, its
    // imports found. Not saved there yet: run as a model of its own, its `within` blanked
    // ponytail: the latter finds no class of its package by a short name
    let mut root = None;
    let mut file = None;
    let scope = scope_of(&src);
    let t = lex(&src);
    if t.first().is_some_and(|t| &src[t.s..t.e] == "within") {
        if let Some(semi) = t.iter().position(|t| &src[t.s..t.e] == ";") {
            // (its package's folders up from the file's, each named as the `within` names it and a package:
            // else no package of files around it. Going up by the count alone took a folder far above for
            // the root, a file `within a.b.c.d.e;` in ~/x/y/z the whole /Users)
            let names: Vec<&str> = t[1..semi].iter().filter(|t| t.k == Kind::Ident).map(|t| &src[t.s..t.e]).collect();
            // (a library's top folder may carry its version after a space, "Modelica 4.1.0")
            let named = |f: &std::ffi::OsStr, n: &str| f.to_str().is_some_and(|f| f == n || f.strip_prefix(n).is_some_and(|v| v.starts_with(' ')));
            let packages = |d: &std::path::Path| d.ancestors().zip(names.iter().rev()).filter(|(a, n)| a.file_name().is_some_and(|f| named(f, n)) && a.join("package.mo").is_file()).count() == names.len();
            root = dir.filter(|d| !names.is_empty() && packages(d)).and_then(|d| d.ancestors().nth(names.len())).map(|d| d.to_path_buf());
            file = root.as_ref().and(dir).map(|d| d.join(format!("{name}.mo"))).filter(|f| f.is_file());
            match file {
                Some(_) => name = scope.clone(),
                None => src.replace_range(..t[semi].e, &" ".repeat(t[semi].e)),
            }
        }
    }
    // (a copy of a library's class, `within` its package in no folder of it, as Open class makes
    // one: the library's class runs, by its full name)
    let library = root.is_none() && file.is_none() && scope != name && MoLib::for_dir(None, libs).find(&scope).is_some();
    if library {
        name = scope;
    }
    // (its material flow neither: the class compiled has not the run's inputs `flow__…`, which a
    // session refuses; its counts and barriers stay 0)
    let (flows, mqtts, reqs) = if library { (vec![], vec![], vec![]) } else { (flows, mqtts, reqs) };
    // the diagram's SPICE blocks: for each, model variables of its own at the top level, which
    // the co-simulation reads (the block's inputs) and sets (its outputs)
    let known = spice_blocks(dir);
    let mut placed: Vec<(String, SpiceBlock)> = items.iter().filter_map(|it| match it {
        Item::Sym { sym, attrs, .. } => known.iter().find(|b| b.class == *sym).map(|b| (attrs.get("InstName").cloned().unwrap_or_default(), b.clone())),
        _ => None,
    }).collect();
    // (the parts at its chip's I2C and SPI pins, fabelica#16)
    bus_devices(&mut placed, items, &all, &scope0)?;
    // (each block's class once: two blocks of one schematic are two instances of it)
    let mut stubs = if library { String::new() } else { forced_classes };
    for (k, (_, b)) in placed.iter().enumerate() {
        if !placed[..k].iter().any(|(_, o)| o.class == b.class) {
            stubs += &b.stub();
        }
    }
    // the folder's other models a diagram places (a hierarchy of diagrams; and what they place):
    // each one whole, only those it uses, only those that parse (a broken file of the folder
    // stops no other diagram)
    // ponytail: files without a `within` clause; a package of the folder is a library folder
    let mut folder: Vec<(String, String, String)> = vec![]; // (file, model, text)
    // (a package's folder: its package.mo is the package, a source root already, not a model of the folder's)
    for path in dir.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mo")) && !(root.is_some() && p.file_name().is_some_and(|f| f == "package.mo"))) {
        if let Ok(text) = std::fs::read(&path).map(|b| decode(&b)) {
            let text = text.trim_start_matches('\u{feff}');
            let t = lex(text);
            let tx = |k: usize| t.get(k).map_or("", |t| &text[t.s..t.e]);
            // (`within;`, of no package, as some tools write it: taken without it; another package's
            // file is a library folder's)
            let body = if tx(0) != "within" { Some(text) } else if tx(1) == ";" { Some(&text[t[1].e..]) } else { None };
            if let Some((m, body)) = body.and_then(|b| model_name(b).filter(|m| *m != name).map(|m| (m, b))) {
                folder.push((path.to_string_lossy().into_owned(), m, body.to_string()));
            }
        }
    }
    // (by its own name: `Fabelica.Process.Pumps.Pump` is no use of the folder's Pump)
    let uses = |text: &str, m: &str| {
        let t = lex(text);
        (0..t.len()).any(|k| t[k].k == Kind::Ident && &text[t[k].s..t[k].e] == m && (k == 0 || &text[t[k - 1].s..t[k - 1].e] != "."))
    };
    // (one that does not parse is left out: a name that only looks like its use, `T` of
    // `feed(T = …)`, stops nothing; its error is said if the model then lacks the class)
    let (mut used, mut broken): (Vec<(String, String)>, Vec<String>) = (vec![], vec![]);
    loop {
        // (and what the forceable copies extend: a folder's class of bound values is placed as one)
        let found: Vec<usize> = (0..folder.len()).filter(|&k| uses(&src, &folder[k].1) || uses(&stubs, &folder[k].1) || used.iter().any(|u| uses(&u.1, &folder[k].1))).collect();
        if found.is_empty() {
            break;
        }
        for k in found.into_iter().rev() {
            let (file, m, text) = folder.remove(k);
            match check(&text) {
                Some(e) => broken.push(format!("{m} ({file}) does not parse: {e}")),
                None => used.push((file, text)),
            }
        }
    }
    // ponytail: SPICE, MCU and FMU blocks run at a diagram's top level only; in a model it places, said
    if let Some((b, u)) = known.iter().find_map(|b| used.iter().find(|u| uses(&u.1, &b.class)).map(|u| (b, u))) {
        let kind = b.kind().0;
        return Err(format!("{} places the {kind} {}: {kind}s run at the top level of the diagram that is run only", u.0, b.class));
    }
    used.iter().for_each(|u| stubs += &format!("{}\n", u.1));
    let (mut decls, mut eqs) = (vec![], vec![]);
    // (a forced signal: `to = if force__to then forceval__to else from`, both inputs of the run;
    // not for a library class's copy, which runs as the library has it)
    let forces: Vec<(String, String, bool)> = forces.into_iter().filter(|_| !library).map(|(_, from, to, b)| (from, to, b)).collect();
    if !library {
        decls.extend(value_decls);
        // (an open input a linearization varies: driven by an input of its own, at its preset)
        for (inst, p, _, preset) in &open {
            match plan.opens.iter().find(|o| o.0 == format!("{inst}.{p}")) {
                Some((_, u)) => {
                    decls.push(format!("input Real {u}(start = {preset});"));
                    eqs.push(format!("{inst}.{p} = {u};"));
                }
                None => eqs.push(format!("{inst}.{p} = {preset};")),
            }
        }
        for (dead, u) in &plan.cuts {
            decls.push(format!("input Real {u}(start = 0);"));
            eqs.push(format!("{dead}.lin__w = {u};"));
        }
        for (decl, eq) in &plan.extra {
            decls.push(decl.clone());
            eqs.push(eq.clone());
        }
    }
    for (from, to, boolean) in &forces {
        let (f, v) = force_inputs(to);
        decls.push(format!("input Boolean {f}(start = false);"));
        decls.push(format!("input Real {v}(start = 0);"));
        eqs.push(format!("{to} = if {f} then {} else {from};", if *boolean { format!("{v} > 0.5") } else { v.clone() }));
    }
    // (a linearization's analysis points: an input perturbation added, a loop opened)
    for (_, kind, from, to, u) in &plan.points {
        decls.push(format!("input Real {u}(start = 0);"));
        eqs.push(if *kind == "loop" { format!("{to} = {u};") } else { format!("{to} = {from} + {u};") });
    }
    // (the material flow's counts and barriers: the run's inputs, set each step by its FlowSide;
    // a run's text only, as their bindings)
    for part in flows.iter().filter(|_| force) {
        decls.extend(flow_outputs(part).into_iter().map(|(_, input)| format!("input Real {input}(start = 0);")));
    }
    // (the MQTT blocks' values and counts: the run's inputs, set each step by its MqttSide)
    for part in mqtts.iter().filter(|_| force) {
        decls.extend(mqtt_outputs(part).into_iter().map(|(_, input)| format!("input Real {input}(start = 0);")));
    }
    // (the requirements' states, the run sets them, and what they read: fabelica's to watch)
    for part in reqs.iter().filter(|_| force) {
        decls.extend(req_decls(part));
    }
    // (two parts' paths that give one input's name, `a__b.c` and `a.b__c`: refused, named)
    let mut ins: Vec<(String, &str)> = flows.iter().filter(|_| force).flat_map(|p| flow_outputs(p).into_iter().map(|(_, i)| (i, p.inst.as_str()))).chain(mqtts.iter().filter(|_| force).flat_map(|p| mqtt_outputs(p).into_iter().map(|(_, i)| (i, p.inst.as_str())))).chain(reqs.iter().filter(|_| force).map(|r| (req_signal(&r.inst, "state"), r.inst.as_str()))).collect();
    ins.sort();
    if let Some(w) = ins.windows(2).find(|w| w[0].0 == w[1].0 && w[0].1 != w[1].1) {
        return Err(format!("{} and {}: their run inputs have one name, {}: rename one (a name with __ in it)", w[0].1, w[1].1, w[0].0));
    }
    for (inst, b) in &placed {
        for p in &b.ins {
            decls.push(format!("output Real {};", signal(inst, p)));
            eqs.push(format!("{} = {};", signal(inst, p), b.read(inst, p)));
        }
        for p in &b.outs {
            decls.push(format!("input Real {};", signal(inst, p)));
            eqs.push(format!("{inst}.{p}_spice = {};", signal(inst, p)));
        }
        // (an FMU block's parameters: a variable each, bound to it, read at the run's start and given
        // its FMU; a session gives no parameter's value)
        for v in b.fmu.iter().flat_map(|f| &f.vars).filter(|v| v.causality == super::fmu_block::Causality::Parameter) {
            decls.push(format!("Real {} = {};", super::fmu_block::parameter(inst, &v.port), b.read(inst, &v.port)));
        }
        // (an MCU block's input pins: the pad its program sets on each, the chip's bridge's,
        // fabelica#28; at the start the RP2350's after its reset)
        if b.mcu.is_some() {
            decls.extend(mcu_block::pad_signals(inst, b).into_iter().map(|(n, v)| format!("input Real {n}(start = {v});")));
        }
        // (the values of the parts at its I2C and SPI pins its bridge reads, fabelica#16)
        for (n, var) in b.mcu.iter().flat_map(|m| &m.devices).flat_map(|d| d.values(inst)) {
            decls.push(format!("output Real {n};"));
            eqs.push(format!("{n} = {var};"));
        }
    }
    // (the parts whose class has a 3D look, anywhere in the model: their parameters as the compiled
    // model has them, a variable each, read at the run's start; a run's, not a library class's copy;
    // where there is no such part, nothing: what any other model compiles is as it was. Asked of the
    // diagram as written, `within` its package and its parts of their own classes, not the forceable
    // copies, which extend them: the same names)
    // (its own file, saved or not: `Name.mo` in its folder, as a run's compile takes it)
    let own = dir.map(|d| d.join(format!("{}.mo", scope0.rsplit('.').next().unwrap_or(&scope0))));
    let mut shaped = if force && !library { all.shape_asks(text0.trim_start_matches('\u{feff}'), &scope0, own.as_deref()) } else { ShapeAsks::default() };
    // (compiled without its parts' asks, `plain`: the World's up kept, `shape3d__n`, the view upright; where
    // that was all it asked, `st.arm.world.n` of an Arm redeclared one of no World: none)
    if plan.plain {
        let world_only = shaped.parts.is_empty();
        shaped.parts.clear();
        // (the model's own World only, `world.n`: a part's, `st.world.n`, may be what was refused)
        shaped.decls.retain(|d| !world_only && ShapeAsks::own_world(d));
        if shaped.decls.is_empty() {
            shaped.world = None;
        }
    }
    let msl = if force && !library { all.msl_shapes(text0.trim_start_matches('\u{feff}'), &scope0) } else { vec![] };
    decls.extend(shaped.decls.iter().cloned());
    let added = insert(&mut src, &decls, &eqs)?;
    let prefix = if fabelica_lib_in(libs).is_some() { "" } else { FABELICA_LIB };
    let forces = forces.into_iter().map(|(_, to, b)| (to, b)).chain(value_forces.into_iter().filter(|_| !library)).collect();
    // (said after a compile that fails: a loaded library made for another Standard Library is the
    // likely reason for a list of names not found)
    broken.extend(library_misfits(libs));
    Ok(Prepared { name, src, stubs, used, placed, root, broken, added, library, file, prefix, forces, shaped, msl, flows, mqtts, reqs, unwatched })
}

/// The Modelica text a run of the diagram compiles and the model's name in it (the command line's
/// --mo-text: what another tool is given to compile the same model): the classes it needs and the
/// diagram, its open inputs given their values; the Fabelica library and the MSL are not in it.
/// `force`: with the switches that force signals by hand, as a run has them (off, they change
/// nothing); without: as a quick check compiles it.
pub fn compiled_text(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], force: bool) -> Result<(String, String), String> {
    Ok(prepare(items, dir, libs, force)?.compiled())
}

/// A byte of a diagram's source as run back where it is in the diagram's text: past the text
/// added for its SPICE blocks (`added`), in that text: where it went in.
fn unshift(o: usize, added: &[(usize, usize)]) -> usize {
    let mut shift = 0;
    for &(at, n) in added {
        if o >= at + shift + n {
            shift += n;
        } else if o >= at + shift {
            return at;
        } else {
            break;
        }
    }
    o - shift
}

/// A place rumoca names, in a diagram's text: where it is in `text` (`lead`: its byte order mark);
/// in another class's text (a library's, the SPICE blocks' stubs): none.
pub(super) fn placer(p: &Prepared, lead: usize) -> impl Fn(&rumoca_core::Label) -> Option<(usize, usize)> + '_ {
    // (a package's class in its own file: its text first, by that file's name)
    let base = if p.file.is_some() { 0 } else { p.stubs.len() + 1 };
    let diagram = rumoca_core::SourceId::from_source_name(&p.source());
    move |l| (!p.library && l.span.source == diagram && (base..=base + p.src.len()).contains(&l.span.start.0)).then(|| (unshift(l.span.start.0 - base, &p.added) + lead, unshift(l.span.end.0.saturating_sub(base), &p.added) + lead))
}

/// The source roots a diagram's model compiles with: the library folders' packages ([loaded_roots]), its package's root
/// (`Prepared::root`), MSL. Every compile of a diagram asks here.
pub(super) fn roots_of(root: &Option<std::path::PathBuf>, libs: &[std::path::PathBuf]) -> Vec<String> {
    loaded_roots(libs).iter().chain(root).chain(std::iter::once(&msl_dir().to_path_buf())).map(|p| p.to_string_lossy().into_owned()).collect()
}

/// [roots_of] with the bundled Fabelica library as a root ([fabelica_root]; not where a library
/// folder has a copy of it, which is a root already): for [Prepared::compiled].
pub(super) fn roots_with_library(root: &Option<std::path::PathBuf>, libs: &[std::path::PathBuf]) -> Vec<String> {
    let bundled = fabelica_lib_in(libs).is_none().then(fabelica_root);
    loaded_roots(libs).iter().chain(root).chain(&bundled).chain(std::iter::once(&msl_dir().to_path_buf())).map(|p| p.to_string_lossy().into_owned()).collect()
}

/// What the compiler said, a place in the bundled library named by the library's file alone
/// (`Fabelica/package.mo:12:3`), not by the cache folder it is kept in.
pub(super) fn said(message: &str) -> String {
    match message.contains("package.mo") {
        true => message.replace(&format!("{}{}", fabelica_root().display(), std::path::MAIN_SEPARATOR), ""),
        false => message.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_bind_as_modelica_does() {
        let h = |n: &str| (n == "H").then_some(2.0);
        assert_eq!(super::numbers("-H^2", &h), Some(vec![-4.0]));
        assert_eq!(super::numbers("{0, (1 + H)*2/3, 2^-1}", &h), Some(vec![0.0, 2.0, 0.5]));
        assert_eq!(super::numbers("f(H)", &h), None);
        assert_eq!(super::element("{\"t/1\", \"t/2\"}", &[2]), "\"t/2\"");
        assert_eq!(super::element("{{1, 2}, {3, 4}}", &[2, 1]), "3");
        assert_eq!(super::element("\"t\"", &[2]), "\"t\"");
    }
}

#[cfg(test)]
mod invariant_tests {
    use super::{own_invariants, prefixed};
    use crate::schematic::Item;

    /// An Invariant block's Condition as candidates: a conjunction's terms each, a guarded bound or an
    /// implication as written back from a proof's kept ones; what reads as none, none.
    #[test]
    fn an_invariant_block_s_condition_is_a_candidate_too() {
        let inv = |c: &str| Item::Sym { sym: "Fabelica.Automation.Requirements.Invariant".into(), x: 0, y: 0, rot: "R0".into(), attrs: [("InstName".to_string(), "i".to_string()), ("Modifiers".to_string(), format!("Condition = {c}"))].into(), extra: vec![] };
        let of = |c: &str| own_invariants(&[inv(c)]);
        assert_eq!(of("barrier.Angle >= 0 and barrier.Angle <= 90"), ["barrier.Angle >= 0", "barrier.Angle <= 90"]);
        assert_eq!(of("pre(tunnel.Green) or tunnel.CO <= 100"), ["not pre(tunnel.Green) => tunnel.CO <= 100"]);
        assert_eq!(of("not a or not b or c"), ["a and b => c"]);
        assert_eq!(of("0.5*tunnel.CO - pre(count.Count) <= 50"), ["0.5*tunnel.CO - pre(count.Count) <= 50"]);
        assert!(of("x <= 1 or y <= 2").is_empty());
        assert_eq!(of("(barrier.Angle >= 0) and (barrier.Angle <= 90)"), ["barrier.Angle >= 0", "barrier.Angle <= 90"]);
        assert_eq!(of("not pre(a) or (x <= 1)"), ["pre(a) => x <= 1"]);
        assert_eq!(of("not (a and b) or c"), Vec::<String>::new());
        assert_eq!(of("(a + b) * (c) <= 1"), ["(a + b) * (c) <= 1"]);
        // (the library's implies(a, b), as not a or b)
        assert_eq!(of("Fabelica.Automation.Requirements.implies(pre(tunnel.Green), tunnel.CO <= 100)"), ["pre(tunnel.Green) => tunnel.CO <= 100"]);
        assert_eq!(of("implies(not a, x <= 1)"), ["not a => x <= 1"]);
        assert!(of("implies(x > 1, y <= 2)").is_empty());
        assert!(of("implies(not a or b, x <= 1)").is_empty() && of("implies(not a and b, x <= 1)").is_empty());
    }

    /// A library invariant's names prefixed with its part's path: its words, numbers and functions' names
    /// as they are.
    #[test]
    fn a_library_invariant_s_names_are_prefixed() {
        let names: Vec<String> = ["Angle", "Up", "Down", "Limit"].map(String::from).to_vec();
        assert_eq!(prefixed("Angle >= 0", "barrier", &names), "barrier.Angle >= 0");
        assert_eq!(prefixed("pre(Up) and not Down => 1e-3 Angle <= 90", "b[2]", &names), "pre(b[2].Up) and not b[2].Down => 1e-3 b[2].Angle <= 90");
        assert_eq!(prefixed("abs(Angle) <= max(Limit, 90)", "b", &names), "abs(b.Angle) <= max(b.Limit, 90)");
        assert_eq!(prefixed("Angle <= Modelica.Constants.pi", "b", &names), "b.Angle <= Modelica.Constants.pi");
        let names: Vec<String> = ["x", "n", "a"].map(String::from).to_vec();
        assert_eq!(prefixed("x[n] >= 0 and a[1].n <= 3", "b", &names), "b.x[b.n] >= 0 and b.a[1].n <= 3");
    }
}
