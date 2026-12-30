//! `fabelica --mcp`: a Model Context Protocol server on stdio (newline-delimited JSON-RPC 2.0), so AI
//! clients work without the GUI: SPICE schematics (read, write, netlist, simulate with ngspice, the model
//! libraries) and Modelica diagrams (the examples, check, run with the requirements' verdicts, proof of
//! the requirements, linearization, test files, the Modelica libraries' classes).

use crate::{library, modelica, ngspice, schematic};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const PROTOCOL: &str = "2025-06-18";

fn tools() -> Value {
    let path = json!({ "type": "string", "description": "Path to an LTspice-compatible .asc schematic, or a SPICE netlist (.cir, .net, .sp, .spi, .ckt: read as a schematic of one directive holding it); absolute, or relative to the server's working directory" });
    let asc = json!({ "type": "string", "description": "Schematic as .asc text (alternative to path)" });
    let libraries = json!({ "type": "array", "items": { "type": "string" }, "description": "Modelica library folders (relative to the server's working directory) or github:owner/repo@ref entries as installed, besides the configured ones" });
    let mo = json!({
        "path": { "type": "string", "description": "A Modelica diagram (.mo); absolute, or relative to the server's working directory" },
        "text": { "type": "string", "description": "The diagram's Modelica text (instead of path)" },
        "example": { "type": "string", "description": "One of fabelica's examples by name (instead of path)" },
        "libraries": libraries,
    });
    json!([
        {
            "name": "simulate",
            "description": "Simulate a schematic with ngspice. Returns the analysis (plot, scale), all vector names, operating-point/result values, .meas results (LTspice syntax works), netlist warnings, the ngspice log tail on failure (when the circuit uses a model library's text or an included file, which stay on this computer: not the log, nor the warnings about the deck), and the requested traces downsampled to `points` samples. A .step run lists its steps; each trace then comes as {steps: [{step, x, re, im}]}, one curve per step, `points` shared by them. Trace expressions use ngspice syntax plus part currents by name: v(\"net\"), v(\"a\")-v(\"b\"), I(R1) for the current into R1's pin 1, Ic(Q1)/Ib(Q1)/Ie(Q1), Id(M1)/Ig(M1)/Is(M1), Ix(U1:OUT) for a subcircuit's pin (the netlist tool lists them per part as pin_currents), i(v1) for sources, db(v(\"out\")).",
            "inputSchema": { "type": "object", "properties": {
                "path": path, "asc": asc,
                "traces": { "type": "array", "items": { "type": "string" }, "description": "ngspice expressions to return as waveforms" },
                "points": { "type": "integer", "description": "samples per trace (default 200, max 5000)" }
            } }
        },
        {
            "name": "netlist",
            "description": "The SPICE netlist of a schematic (as shown to users; simulation adds current sensors), with warnings, per-item net names, the ngspice expression for each part's current and the names of its pin currents (pin_currents: I(R1), Ib(Q1), Ix(U1:OUT)).",
            "inputSchema": { "type": "object", "properties": { "path": path, "asc": asc } }
        },
        {
            "name": "read_schematic",
            "description": "Parts (instance, symbol, value, pin nets), net labels and SPICE directives of a schematic.",
            "inputSchema": { "type": "object", "properties": { "path": path, "asc": asc } }
        },
        {
            "name": "write_schematic",
            "description": "Write .asc text to a file (Latin-1 like LTspice), or a Modelica diagram's text to a .mo file (refused where it does not parse). Refuses to replace an existing file unless overwrite is true.",
            // (one of asc and text, said in their descriptions: a schema's anyOf at its top some clients refuse)
            "inputSchema": { "type": "object", "required": ["path"], "properties": {
                "path": path, "asc": asc, "text": { "type": "string", "description": "A Modelica diagram's text, for a .mo file, in asc's place (one of the two)" }, "overwrite": { "type": "boolean" }
            } }
        },
        {
            "name": "library_search",
            "description": "Search symbols' models and subcircuits in the configured libraries (LTspice, Micro-Cap 12, user folders). kind: a model type (D, NPN, PNP, NMOS, PMOS, VDMOS, NJF, PJF) or SUBCKT; several separated by |.",
            "inputSchema": { "type": "object", "required": ["query"], "properties": {
                "query": { "type": "string" }, "kind": { "type": "string" }, "limit": { "type": "integer" }
            } }
        },
        {
            "name": "library_get",
            "description": "A library part: its kind, pins and library. The .model/.subckt text only for nomospice's built-in models; a model library's text stays on this computer (vendor, LTspice and Micro-Cap libraries come with their own terms), and nomospice puts it into the netlist itself when the part is simulated.",
            "inputSchema": { "type": "object", "required": ["name"], "properties": { "name": { "type": "string" } } }
        },
        {
            "name": "examples",
            "description": "Example SPICE schematics (.asc text) shipped with fabelica, a good starting point for the .asc format: symbols res cap ind voltage current diode npn pnp nmos pmos opamp ..., grid of 16 units, pins listed by the netlist tool. The Modelica examples: modelica_examples.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "modelica_examples",
            "description": "fabelica's Modelica examples (process plants, control loops, PLC sequences, requirements and their proofs, MCU blocks, material flow): without `name` the list (name, theme, title); with `name` its text, the files it brings, and its page in the manual. The other modelica_* tools take an example by `example`.",
            "inputSchema": { "type": "object", "properties": { "name": { "type": "string", "description": "An example's name (TunnelTraffic)" } } }
        },
        {
            "name": "modelica_check",
            "description": "Check a Modelica diagram as the window's check does: errors and warnings with where they are, the counts of equations and variables. structure: true gives the structure instead (state candidates, the states integrated and those demoted, BLT blocks, algebraic loops).",
            "inputSchema": { "type": "object", "properties": with(&mo, &[("structure", json!({ "type": "boolean" }))]) }
        },
        {
            "name": "modelica_simulate",
            "description": "Run a Modelica diagram to its end (its experiment's StopTime) and return values: each expression of `signals` (a variable, `tank.level`, or an expression of them) at `points` instants evenly through the run, or at the times `at`; without signals the model's own variables. Also the run's log, its solver's statistics, its material flow, what stopped it before its end (`error`), and each requirement block's verdict (holds, violated at a time, not tested). A run stops after 300 s of computing.",
            "inputSchema": { "type": "object", "properties": with(&mo, &[
                ("signals", json!({ "type": "array", "items": { "type": "string" } })),
                ("points", json!({ "type": "integer", "description": "instants through the run (default 100, max 2000)" })),
                ("at", json!({ "type": "array", "items": { "type": "number" }, "description": "times to give the values at, instead of points" })),
                ("parameters", json!({ "type": "object", "additionalProperties": { "type": "number" }, "description": "parameter values, by name (`lic.k`)" })),
                ("inputs", json!({ "type": "object", "additionalProperties": { "type": "string" }, "description": "the diagram's inputs as expressions of time (`if time > 100 then 0.6 else 0.4`)" })),
            ]) }
        },
        {
            "name": "modelica_prove",
            "description": "Prove a diagram's requirement blocks (Always, InRange, Within, Settles; Invariant and Assumption as lemmas) for every run asked: inputs `free` (any Boolean or value at every step), in a `ranges` (any value in it at every step), `constants` (unknown but held), with `rates` (at most so much per second). Without induct over the experiment's time; with induct: true for all time (invariants guessed and proven by z3, a linear loop's certificate, a Lyapunov function's). Each requirement: proven, violated (with a counterexample a run confirms), or not proven (why, a step's counterexample, which values no run reached), with what its proof needs. May take minutes.",
            "inputSchema": { "type": "object", "properties": with(&mo, &[
                ("induct", json!({ "type": "boolean", "description": "for all time, not over the experiment's time" })),
                ("free", json!({ "type": "array", "items": { "type": "string" } })),
                ("ranges", json!({ "type": "object", "additionalProperties": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }, "description": "an input any value in [lo, hi] at every step" })),
                ("constants", json!({ "type": "object", "additionalProperties": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }, "description": "an input any value in [lo, hi], held through a run" })),
                ("rates", json!({ "type": "object", "additionalProperties": { "type": "number" }, "description": "a ranged input's largest change per second" })),
                ("until", json!({ "type": "number", "description": "the forward proof's end, in s (default: the experiment's StopTime); with induct, the run to it proven first, the time after it by induction from where the run is there" })),
                ("close", json!({ "type": "boolean", "description": "with induct: the run to until (default: the experiment's StopTime) proven first, the time after it by induction from where the run is there (a plant that comes to rest)" })),
                ("parameters", json!({ "type": "object", "additionalProperties": { "type": "number" } })),
            ]) }
        },
        {
            "name": "modelica_linearize",
            "description": "Linearize a diagram from its inputs to its outputs, at its start or, with from_run, where its run ends (trim: at its rest): state-space matrices, transfer functions, poles and zeros, gain and phase margins, step response figures.",
            "inputSchema": { "type": "object", "properties": with(&mo, &[
                ("inputs", json!({ "type": "array", "items": { "type": "string" } })),
                ("outputs", json!({ "type": "array", "items": { "type": "string" } })),
                ("from_run", json!({ "type": "boolean" })),
                ("trim", json!({ "type": "boolean" })),
            ]) }
        },
        {
            "name": "modelica_test",
            "description": "Run a test file (JSON: cases, each a model run with inputs and parameters, and the values or requirement verdicts it should give): each case passed or not, with its points.",
            "inputSchema": { "type": "object", "required": ["path"], "properties": { "path": { "type": "string" }, "libraries": libraries.clone() } }
        },
        {
            "name": "modelica_library",
            "description": "The Modelica classes a diagram can use (the Fabelica library, the Modelica Standard Library, the configured libraries): with `query` (words in a class's name or description) the models, blocks and signal connectors that match; with `name` (fully qualified) a class's description, its members (parameters, inputs, outputs, connectors and parts, with their types) and the file it is written in.",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string" }, "name": { "type": "string" },
                "limit": { "type": "integer", "description": "most classes listed (default 30)" },
                "path": { "type": "string", "description": "a diagram whose folder's classes count too" },
                "libraries": libraries,
            } }
        }
    ])
}

/// A tool's properties: those given and the extra ones.
fn with(base: &Value, extra: &[(&str, Value)]) -> Value {
    let mut o = base.clone();
    for (k, v) in extra {
        o[*k] = v.clone();
    }
    o
}

/// A folder of a request's own, made new (none there before it, only its user's on Unix) and removed with it.
struct Scratch(PathBuf);

impl Scratch {
    fn new(stem: &str) -> Result<Scratch, String> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        for _ in 0..100 {
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("{stem}-{}-{nanos:x}-{n}", std::process::id()));
            match b.create(&dir) {
                Ok(()) => return Ok(Scratch(dir)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("{}: {e}", dir.display())),
            }
        }
        Err("no folder of its own made in the temporary folder".into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A Modelica diagram of a request: its text and its folder; a file's `path`, the `text` given, or an
/// `example` by name (one that brings files, its resources: written with them into a folder of its own, made
/// new for the call and removed after it, the third).
fn diagram_of(base: &Path, args: &Value) -> Result<(String, Option<PathBuf>, Option<Scratch>), String> {
    if let Some(t) = args["text"].as_str() {
        return Ok((t.to_string(), None, None));
    }
    if let Some(p) = args["path"].as_str() {
        let path = resolve(base, p);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        return Ok((modelica::decode(&bytes), path.parent().map(Path::to_path_buf), None));
    }
    let name = args["example"].as_str().ok_or("give `path`, `text` or `example`")?.trim_end_matches(".mo");
    let text = modelica::EXAMPLES.iter().find(|e| e.0 == name).map(|e| e.1).ok_or(format!("no example {name}: modelica_examples lists them"))?;
    let files: Vec<(&str, &[u8])> = modelica::EXAMPLE_FILES.iter().filter(|f| f.0 == name).map(|f| (f.1, f.2.as_bytes())).chain(modelica::EXAMPLE_BLOBS.iter().filter(|f| f.0 == name).map(|f| (f.1, f.2))).collect();
    if files.is_empty() {
        return Ok((text.to_string(), None, None));
    }
    let scratch = Scratch::new(&format!("fabelica-mcp-{name}"))?;
    let dir = scratch.0.clone();
    for (rel, bytes) in files {
        let f = dir.join(rel);
        std::fs::create_dir_all(f.parent().unwrap_or(&dir)).map_err(|e| e.to_string())?;
        std::fs::write(&f, bytes).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    std::fs::write(dir.join(format!("{name}.mo")), text).map_err(|e| e.to_string())?;
    Ok((text.to_string(), Some(dir), Some(scratch)))
}

/// The library folders of a request: those it names (a folder, relative to the server's working
/// directory, or `github:owner/repo@ref` as installed) before the configured ones.
fn libs_of(base: &Path, args: &Value) -> Vec<PathBuf> {
    let named: Vec<String> = args["libraries"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|e| if e.starts_with("github:") { e.to_string() } else { resolve(base, e).to_string_lossy().into_owned() }).collect();
    modelica::library_folders(&named)
}

/// `{name: number}` as pairs.
fn numbers(v: &Value) -> Vec<(String, f64)> {
    v.as_object().into_iter().flatten().filter_map(|(k, x)| x.as_f64().map(|x| (k.clone(), x))).collect()
}

/// `{name: [lo, hi]}` as triples.
fn intervals(v: &Value) -> Result<Vec<(String, f64, f64)>, String> {
    v.as_object().into_iter().flatten().map(|(k, x)| match x.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<_>>()).as_deref() {
        Some([lo, hi]) if lo <= hi => Ok((k.clone(), *lo, *hi)),
        _ => Err(format!("{k}: give [lo, hi], lo not above hi")),
    }).collect()
}

/// Relative tool paths resolve against the directory the server was started in (the process
/// itself moves to $HOME so ngspice never reads a stray .spiceinit).
fn resolve(base: &Path, p: &str) -> PathBuf {
    let p = Path::new(p);
    if p.is_absolute() { p.to_path_buf() } else { base.join(p) }
}

/// The schematic of a request (inline `asc` or a file `path`); `lib` is set to its folder (its own
/// .asy symbols), as in the app.
fn schematic_of(base: &Path, args: &Value, lib: &mut schematic::Library) -> Result<(Vec<schematic::Item>, Option<PathBuf>), String> {
    let (items, path) = schematic_at(base, args)?;
    lib.set_dir(path.as_deref().and_then(Path::parent), false);
    Ok((items, path))
}

fn schematic_at(base: &Path, args: &Value) -> Result<(Vec<schematic::Item>, Option<PathBuf>), String> {
    match (args["asc"].as_str(), args["path"].as_str()) {
        (Some(text), _) => Ok((schematic::parse_asc(text), None)),
        (None, Some(p)) => {
            let path = resolve(base, p);
            if schematic::is_symbol(&path.to_string_lossy()) {
                return Err(format!("{}: a symbol, not a schematic", path.display()));
            }
            // (its runs are rumoca's, not ngspice's; its text is the model, as a file to read)
            if crate::modelica::is_diagram(&path.to_string_lossy()) {
                return Err(format!("{}: a Modelica diagram, not a SPICE schematic: the modelica_* tools take it", path.display()));
            }
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((schematic::load(&path.to_string_lossy(), &bytes).0, Some(path))) // (a netlist too)
        }
        _ => Err("give `path` or `asc`".into()),
    }
}

fn downsample(v: &[f64], n: usize) -> Vec<f64> {
    ngspice::even(v.len(), n).into_iter().map(|k| v[k]).collect()
}

fn call(base: &Path, name: &str, args: &Value) -> Result<Value, String> {
    let mut lib = schematic::Library::builtin();
    match name {
        "simulate" => {
            let (items, path) = schematic_of(base, args, &mut lib)?;
            let shown = schematic::netlist(&items, &mut lib);
            let sim = schematic::netlist_for_sim(&items, &mut lib);
            let mut warnings = shown.warnings.clone();
            let dir = path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
            // (the deck holds a model library's text: a library's definitions, a file it includes. Then
            // ngspice's log and the warnings about the deck are not passed on: ngspice echoes lines it
            // rejects, rewritten, and a warning may quote a statement: no line can be told free of it)
            let mut about_deck = vec![];
            let (prepared, read) = sim.prepared_reading(dir.as_deref(), &mut about_deck);
            let private = !sim.library.is_empty() || read;
            if private && !about_deck.is_empty() {
                warnings.push(format!("{} warnings about the deck are not passed on: it holds a model library's text (nomospice shows them)", about_deck.len()));
            } else {
                warnings.extend(about_deck);
            }
            // `nomospice --mcp` is a process of its own (stdio, one request at a time): no GUI, no Halt
            // and no root locus share this engine, so the run and its traces below cannot be interleaved
            let run = match ngspice::run(&prepared) {
                Ok(run) => run,
                Err(log) => {
                    if private {
                        warnings.push("ngspice's log is not passed on: the circuit uses a model library's text (nomospice shows the log)".into());
                    }
                    return Ok(json!({ "ok": false, "warnings": warnings, "log": (!private).then(|| &log[log.len().saturating_sub(40)..]) }));
                }
            };
            let points = args["points"].as_u64().unwrap_or(200).clamp(2, 5000) as usize;
            let mut traces = serde_json::Map::new();
            for expr in args["traces"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                traces.insert(expr.into(), match ngspice::trace(expr, &run.scale, run.id) {
                    // a .step run: one curve per step (end to end in the trace), each downsampled
                    Ok(t) if t.steps.as_ref().is_some_and(|ix| !ix.is_empty() && t.re.len() % ix.len() == 0) => {
                        let ix = t.steps.as_deref().unwrap_or_default();
                        let n = t.re.len() / ix.len(); // (a table, .op: one value per step, no x)
                        // (`points` for the whole answer: shared by the steps' curves, at least 2 each, so
                        // very many steps: the first points/2 of them)
                        let ix = &ix[..ix.len().min((points / 2).max(1))];
                        let each = (points / ix.len()).max(2);
                        let part = |v: &[f64], k: usize| if v.is_empty() { vec![] } else { downsample(&v[k * n..(k + 1) * n], each) };
                        json!({ "steps": ix.iter().enumerate().map(|(k, &s)| json!({
                            "step": run.steps.get(s), "x": part(&t.x, k), "re": part(&t.re, k), "im": t.im.as_ref().map(|im| part(im, k)),
                        })).collect::<Vec<_>>() })
                    }
                    Ok(t) => json!({
                        "x": downsample(&t.x, points),
                        "re": downsample(&t.re, points),
                        "im": t.im.as_ref().map(|im| downsample(im, points)),
                    }),
                    Err(e) => json!({ "error": e }),
                });
            }
            Ok(json!({
                "ok": true, "plot": run.plot, "scale": run.scale, "aborted": run.aborted,
                // .step: each step's label; values, measurements and traces are per step (`name [step]`)
                "steps": run.steps,
                "vectors": run.vectors,
                "values": run.op.iter().map(|(n, re, im, unit)| json!({ "name": n, "re": re, "im": im, "unit": unit })).collect::<Vec<_>>(),
                // .meas results (value null: ngspice could not evaluate it)
                "measurements": run.meas.iter().map(|(n, v, info, _)| json!({ "name": n, "value": v, "info": info })).collect::<Vec<_>>(),
                // (a note not already among the warnings: a bad .step is said once)
                "warnings": warnings.iter().chain(run.notes.iter().filter(|n| !warnings.iter().any(|w| n.contains(w.as_str())))).collect::<Vec<_>>(), "traces": traces,
            }))
        }
        "netlist" => {
            let (items, _) = schematic_of(base, args, &mut lib)?;
            let nl = schematic::netlist_shared(&items, &mut lib); // (a model library's text left out)
            Ok(json!({ "netlist": nl.text, "warnings": nl.warnings, "nets": nl.nets, "instances": nl.insts, "current_probes": nl.probes, "pin_currents": nl.pin_currents }))
        }
        "read_schematic" => {
            let (items, _) = schematic_of(base, args, &mut lib)?;
            let nl = schematic::netlist(&items, &mut lib);
            let mut parts = vec![];
            let mut labels = vec![];
            let mut directives = vec![];
            for (i, it) in items.iter().enumerate() {
                match it {
                    schematic::Item::Sym { sym, attrs, x, y, rot, .. } => parts.push(json!({
                        "instance": nl.insts[i], "symbol": sym, "value": attrs.get("Value"), "attributes": attrs,
                        "pins": lib.get(sym).map(|d| d.pins.iter().map(|p| p.name.clone()).collect::<Vec<_>>()).unwrap_or_default(),
                        "nets": nl.nets[i], "at": [x, y], "orientation": rot,
                    })),
                    schematic::Item::Flag { name, x, y, .. } => labels.push(json!({ "name": name, "net": nl.nets[i].first(), "at": [x, y] })),
                    schematic::Item::Text { text, directive: true, .. } => directives.push(text.clone()),
                    _ => {}
                }
            }
            Ok(json!({ "parts": parts, "labels": labels, "directives": directives, "warnings": nl.warnings }))
        }
        "write_schematic" => {
            let path = resolve(base, args["path"].as_str().ok_or("`path` missing")?);
            let asc = args["asc"].as_str().or(args["text"].as_str()).ok_or("`asc` missing")?;
            if schematic::is_symbol(&path.to_string_lossy()) {
                return Err(format!("{}: a symbol, not a schematic", path.display()));
            }
            if path.exists() && !args["overwrite"].as_bool().unwrap_or(false) {
                return Err(format!("{} exists; pass overwrite: true to replace it", path.display()));
            }
            // (a Modelica diagram: the text as given, if it parses; a schematic: as LTspice writes it)
            let (data, n) = if crate::modelica::is_diagram(&path.to_string_lossy()) {
                if let Some(e) = crate::modelica::check(asc) {
                    return Err(format!("not Modelica that parses: {e}"));
                }
                (asc.as_bytes().to_vec(), crate::modelica::load(asc).len())
            } else {
                let items = schematic::parse_asc(asc);
                (schematic::encode(&schematic::write_asc(&items)), items.len())
            };
            crate::files::write_atomic(&path, &data).map_err(|e| e.to_string())?;
            Ok(json!({ "written": path, "items": n }))
        }
        "library_search" => {
            let ix = library::index();
            let hits = ix.as_ref().map(|ix| ix.search(args["query"].as_str().unwrap_or(""), args["kind"].as_str(), args["limit"].as_u64().unwrap_or(30).min(500) as usize)
                .into_iter().map(|e| json!({ "name": e.name, "kind": e.kind, "pins": e.pins, "source": e.source, "symbol": e.symbol })).collect::<Vec<_>>()).unwrap_or_default();
            Ok(json!(hits))
        }
        "library_get" => {
            let name = args["name"].as_str().ok_or("`name` missing")?;
            let ix = library::index();
            let ix = ix.as_ref().ok_or(format!("`{name}` is not in the libraries"))?;
            let e = ix.get(name).ok_or(format!("`{name}` is not in the libraries"))?;
            // (resolved on the index held: another index() here could wait on itself)
            let text = e.builtin().then(|| ix.resolve(name, &mut Default::default()).join("\n")).filter(|t| !t.is_empty());
            Ok(json!({ "name": e.name, "kind": e.kind, "pins": e.pins, "source": e.source, "symbol": e.symbol, "text": text }))
        }
        "examples" => Ok(json!(schematic::EXAMPLES.iter().map(|(n, s)| json!({ "name": n, "asc": s })).collect::<Vec<_>>())),
        "modelica_examples" => match args["name"].as_str().map(|n| n.trim_end_matches(".mo")) {
            None => Ok(json!(modelica::example_index().into_iter().map(|(theme, name, title)| json!({ "name": name, "theme": theme, "title": title })).collect::<Vec<_>>())),
            Some(name) => {
                let text = modelica::EXAMPLES.iter().find(|e| e.0 == name).map(|e| e.1).ok_or(format!("no example {name}"))?;
                let files: Vec<&str> = modelica::EXAMPLE_FILES.iter().filter(|f| f.0 == name).map(|f| f.1).chain(modelica::EXAMPLE_BLOBS.iter().filter(|f| f.0 == name).map(|f| f.1)).collect();
                Ok(json!({ "name": name, "text": text, "files": files, "manual": modelica::example_page(name).map(|p| format!("https://fab21-hochschule-dusseldorf.github.io/fabelica/{p}")) }))
            }
        },
        "modelica_check" => {
            let (text, dir, _scratch) = diagram_of(base, args)?;
            let libs = libs_of(base, args);
            if args["structure"].as_bool().unwrap_or(false) {
                return modelica::structure_json(&text, dir.as_deref(), &libs);
            }
            Ok(modelica::check_json(&text, dir.as_deref(), &libs))
        }
        "modelica_simulate" => {
            let (text, dir, _scratch) = diagram_of(base, args)?;
            let libs = libs_of(base, args);
            let items = modelica::load(&text);
            let mut given = modelica::Given { params: numbers(&args["parameters"]), limit: Some(300.0), ..Default::default() };
            given.inputs = args["inputs"].as_object().into_iter().flatten().filter_map(|(k, e)| e.as_str().map(|e| (k.clone(), e.to_string()))).collect();
            let at: Vec<f64> = args["at"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            let (start, stop, _) = modelica::experiment3(&text);
            if let Some(bad) = at.iter().find(|t| **t < start - 1e-9 || **t > stop + 1e-9) {
                return Err(format!("at {bad}: outside the run, which goes from {start} to {stop} s"));
            }
            let points = (at.is_empty()).then(|| args["points"].as_u64().unwrap_or(100).clamp(1, 2000) as usize);
            // (the solver stops at the instants asked: their values its, not the step's before)
            given.times = match points {
                Some(n) => (0..n).map(|k| start + (k as f64 + 0.5) * (stop - start) / n as f64).collect(),
                None => at.clone(),
            };
            let signals: Vec<String> = args["signals"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
            crate::cli::mo_run_values(&items, dir.as_deref(), &libs, &given, points, None, at, &signals, signals.is_empty(), false)
        }
        "modelica_prove" => {
            let (text, dir, _scratch) = diagram_of(base, args)?;
            let libs = libs_of(base, args);
            let ask = modelica::ProveAsk {
                free: args["free"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect(),
                ranges: intervals(&args["ranges"])?,
                constant: intervals(&args["constants"])?,
                rates: numbers(&args["rates"]),
                params: numbers(&args["parameters"]),
                until: args["until"].as_f64(),
                induct: args["induct"].as_bool().unwrap_or(false),
                close: args["close"].as_bool().unwrap_or(false),
                ..Default::default()
            };
            let (mut v, all) = modelica::prove_json(&modelica::load(&text), dir.as_deref(), &libs, &ask)?;
            v["proven"] = json!(all);
            Ok(v)
        }
        "modelica_linearize" => {
            let (text, dir, _scratch) = diagram_of(base, args)?;
            let libs = libs_of(base, args);
            let items = modelica::load(&text);
            let names = |k: &str| args[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect::<Vec<_>>();
            let op = if args["from_run"].as_bool().unwrap_or(false) {
                let (id, _, _, stopped) = modelica::run_to_end_said(&items, dir.as_deref(), &libs)?;
                if let Some(e) = stopped {
                    return Err(format!("the run did not reach its end: {e}"));
                }
                Some(modelica::snapshot(id).ok_or("the run left no state")?)
            } else {
                None
            };
            let ask = modelica::LinAsk { op, trim: args["trim"].as_bool().unwrap_or(false), inputs: names("inputs"), outputs: names("outputs") };
            let mut out = serde_json::to_value(modelica::linearization(&items, dir.as_deref(), &libs, &ask)?).map_err(|e| e.to_string())?;
            // (the curves: hundreds of points each, left out)
            for c in out["analysis"]["channels"].as_array_mut().into_iter().flatten() {
                for k in ["w", "mag_db", "phase_deg", "re", "im", "t", "step"] {
                    c.as_object_mut().map(|o| o.remove(k));
                }
            }
            Ok(out)
        }
        "modelica_test" => {
            let path = resolve(base, args["path"].as_str().ok_or("`path` missing")?);
            modelica::run_tests(&path, &libs_of(base, args), None, false)
        }
        "modelica_library" => {
            let dir = args["path"].as_str().and_then(|p| resolve(base, p).parent().map(Path::to_path_buf));
            let libs = libs_of(base, args);
            let lib = modelica::MoLib::for_dir(dir.as_deref(), &libs);
            if let Some(name) = args["name"].as_str() {
                let (q, desc, kind) = lib.names().into_iter().find(|n| n.0 == name).ok_or(format!("no class {name}: query finds them"))?;
                let members: Vec<Value> = lib.members("", &q).into_iter().map(|(n, ty, d, prefix)| json!({ "name": n, "type": ty, "description": d, "prefix": prefix })).collect();
                let file = modelica::class_file(&q, dir.as_deref(), &libs, "").map(|f| f.to_string_lossy().into_owned());
                return Ok(json!({ "name": q, "kind": kind, "description": desc, "members": members, "file": file }));
            }
            let words: Vec<String> = args["query"].as_str().unwrap_or("").split_whitespace().map(str::to_lowercase).collect();
            let limit = args["limit"].as_u64().unwrap_or(30).clamp(1, 500) as usize;
            let hits: Vec<Value> = lib
                .classes()
                .into_iter()
                .filter(|(n, d, _)| {
                    let hay = format!("{} {}", n.to_lowercase(), d.to_lowercase());
                    words.iter().all(|w| hay.contains(w.as_str()))
                })
                .take(limit)
                .map(|(n, d, k)| json!({ "name": n, "description": d, "kind": k }))
                .collect();
            Ok(json!(hits))
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

fn handle(base: &Path, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg["method"].as_str().unwrap_or("");
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOL),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "fabelica", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "fabelica: Modelica diagrams of process plants and their automation, and SPICE circuits. Modelica: modelica_examples lists the examples (their text as a start for a diagram of your own), modelica_library finds the classes to use, write_schematic writes a .mo, modelica_check checks it, modelica_simulate runs it (values and the requirement blocks' verdicts), modelica_prove proves its requirements, modelica_linearize gives transfer functions. Circuits: `examples` shows the .asc format, `library_search` finds part models, `simulate` runs ngspice with traces."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or("");
            let args = msg["params"].get("arguments").cloned().unwrap_or(json!({}));
            Ok(match call(base, name, &args) {
                Ok(v) => json!({ "content": [{ "type": "text", "text": if v.is_string() { v.as_str().unwrap().to_string() } else { v.to_string() } }] }),
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            })
        }
        _ if id.is_none() => return None, // notifications (initialized, cancelled ...)
        _ => Err(json!({ "code": -32601, "message": format!("method not found: {method}") })),
    };
    let id = id?;
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

/// Serve until stdin closes. `base`: the working directory the client started us in.
pub fn serve(base: PathBuf) {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&base, &msg),
            Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
        };
        if let Some(r) = reply {
            let _ = writeln!(out, "{r}");
            let _ = out.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Modelica tools on an example: listed, its text and page, checked clean, run with its
    /// requirements' verdicts, proven for all time, its library's classes found and one described.
    #[test]
    fn modelica_tools_take_an_example() {
        let base = std::env::temp_dir();
        let list = call(&base, "modelica_examples", &json!({})).unwrap();
        assert!(list.as_array().unwrap().iter().any(|e| e["name"] == "DrainingTank" && e["theme"].is_string()), "{list}");
        let ex = call(&base, "modelica_examples", &json!({ "name": "DrainingTank" })).unwrap();
        assert!(ex["text"].as_str().unwrap().contains("model DrainingTank") && ex["manual"].as_str().unwrap().ends_with("#drainingtank"), "{ex}");
        let chk = call(&base, "modelica_check", &json!({ "example": "DrainingTank" })).unwrap();
        assert_eq!(chk["errors"], 0, "{chk}");
        // (an example that brings files: written into a folder of the call's own, gone after it)
        let mine = || std::fs::read_dir(std::env::temp_dir()).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().starts_with(&format!("fabelica-mcp-PipeTemperature-{}-", std::process::id()))).count();
        let chk = call(&base, "modelica_check", &json!({ "example": "PipeTemperature" })).unwrap();
        assert!(chk["errors"] == 0 && mine() == 0, "{chk}");
        let run = call(&base, "modelica_simulate", &json!({ "example": "DrainingTank", "signals": ["level.y"], "points": 5, "inputs": { "SP": "0.45" } })).unwrap();
        let level: Vec<f64> = run["values"]["level.y"].as_array().unwrap().iter().filter_map(Value::as_f64).collect();
        assert!(level.len() == 5 && (level[4] - 0.45).abs() < 0.01, "{run}");
        assert!(run["requirements"].as_array().is_some_and(|r| r.len() == 2 && r.iter().all(|r| r["verdict"] == "holds")), "{run}");
        let pr = call(&base, "modelica_prove", &json!({ "example": "DrainingTank", "induct": true, "ranges": { "QD": [-0.002, 0.002] } })).unwrap();
        assert_eq!(pr["proven"], true, "{pr}");
        assert!(call(&base, "modelica_prove", &json!({ "example": "DrainingTank", "ranges": { "QD": [1, 0] } })).unwrap_err().contains("lo not above hi"));
        let hits = call(&base, "modelica_library", &json!({ "query": "lyapunov" })).unwrap();
        assert!(hits.as_array().unwrap().iter().any(|h| h["name"] == "Fabelica.Automation.Requirements.LyapunovFunction"), "{hits}");
        let cls = call(&base, "modelica_library", &json!({ "name": "Fabelica.Automation.Requirements.LyapunovFunction" })).unwrap();
        assert!(cls["members"].as_array().unwrap().iter().any(|m| m["name"] == "Level" && m["prefix"] == "parameter"), "{cls}");
        // (a diagram given to the SPICE tools: pointed to these)
        let mo = base.join(format!("fabelica-mcp-{}.mo", std::process::id()));
        std::fs::write(&mo, ex["text"].as_str().unwrap()).unwrap();
        let e = call(&base, "netlist", &json!({ "path": mo })).unwrap_err();
        let _ = std::fs::remove_file(&mo);
        assert!(e.contains("modelica_* tools"), "{e}");
    }

    #[test]
    fn library_text_stays_local() {
        let _s = crate::ngspice::TEST_SIM.lock();
        // a library folder of the user's: its model in the netlist and library_get without its text;
        // nomospice's own 2N3904 with it
        let dir = std::env::temp_dir().join(format!("nomospice-mcp-lib-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("q.lib"), ".model QLOCAL NPN(BF=123\n+ VA=9)\n").unwrap();
        library::set_sources(vec![library::Source { name: "test".into(), path: dir.clone(), enabled: true }]);
        let asc = "SYMBOL npn 0 0 R0\nSYMATTR InstName Q1\nSYMATTR Value QLOCAL\nSYMBOL npn 100 0 R0\nSYMATTR InstName Q2\nSYMATTR Value 2N3904\n";
        let r = call(&dir, "netlist", &json!({ "asc": asc })).unwrap();
        let text = r["netlist"].as_str().unwrap();
        assert!(!text.contains("BF=123") && text.contains("QLOCAL: from a model library") && text.contains(".model 2N3904 NPN("), "{text}");
        let g = call(&dir, "library_get", &json!({ "name": "QLOCAL" })).unwrap();
        assert!(g["kind"] == "NPN" && g["text"].is_null(), "{g}");
        assert!(call(&dir, "library_get", &json!({ "name": "2N3904" })).unwrap()["text"].as_str().unwrap().contains("BF=180"));
        // a failed run: no log when the deck holds a library's text (a library's model, a file it
        // reads, written with an Ω the deck's reading drops too), the log without
        let own = asc.replace("QLOCAL", "2N3904");
        let fails = |asc: &str, more: &str| call(&dir, "simulate", &json!({ "asc": format!("{asc}TEXT 0 300 Left 2 !.tran 1m\nTEXT 0 340 Left 2 !XU1 a b nosuchsubckt\n{more}") })).unwrap();
        for r in [fails(asc, ""), fails(&own, &format!("TEXT 0 380 Left 2 !Ω.inc {}\n", dir.join("q.lib").display().to_string().replace('\\', "/")))] {
            assert!(r["ok"] == false && r["log"].is_null() && r["warnings"].to_string().contains("log is not passed on"), "{r}");
        }
        for r in [fails(&own, ""), fails(&own, "TEXT 0 380 Left 2 !.lib opamp.sub\n"), fails(&own, "TEXT 0 380 Left 2 !.inc nothere.lib\n")] {
            assert!(r["ok"] == false && r["log"].is_array(), "{r}");
        }
        // a library model used only inside a block: left out, and the deck known to hold it
        let sheet = "Version 4\nSHEET 1 880 680\nFLAG 16 16 in\nIOPIN 16 16 In\nFLAG 16 96 out\nIOPIN 16 96 Out\nSYMBOL res 0 0 R0\nSYMATTR InstName R1\nSYMATTR Value 1k\nSYMBOL npn 200 0 R0\nSYMATTR InstName Q1\nSYMATTR Value QLOCAL\n";
        std::fs::write(dir.join("blk.asc"), sheet).unwrap();
        std::fs::write(dir.join("blk.asy"), schematic::block_asy(&schematic::parse_asc(sheet)).unwrap()).unwrap();
        std::fs::write(dir.join("top.asc"), "Version 4\nSHEET 1 880 680\nSYMBOL blk 0 0 R0\nSYMATTR InstName X1\nTEXT 0 300 Left 2 !.tran 1m\nTEXT 0 340 Left 2 !XU1 a b nosuchsubckt\n").unwrap();
        let n = call(&dir, "netlist", &json!({ "path": "top.asc" })).unwrap();
        let text = n["netlist"].as_str().unwrap();
        assert!(text.contains("QLOCAL: from a model library") && !text.contains("BF=123"), "{n}");
        let r = call(&dir, "simulate", &json!({ "path": "top.asc" })).unwrap();
        assert!(r["ok"] == false && r["log"].is_null() && r["warnings"].to_string().contains("log is not passed on"), "{r}");
        // a definition written in a comment before the library's own: the library's left out all the same
        let r = call(&dir, "netlist", &json!({ "asc": format!("{asc}TEXT 0 300 Left 2 !* .model QLOCAL NPN(BF=123\n") })).unwrap();
        assert_eq!(r["netlist"].as_str().unwrap().matches("BF=123").count(), 1, "{r}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn protocol_and_tools() {
        let _s = crate::ngspice::TEST_SIM.lock();
        let base = std::env::temp_dir();
        let init = handle(&base, &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } })).unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "fabelica");
        assert!(handle(&base, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        let list = handle(&base, &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert!(list["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "simulate"));
        let asc = schematic::EXAMPLES[0].1;
        let r = call(&base, "simulate", &json!({ "asc": asc, "traces": ["v(\"out\")", "i(vsense_r1)"], "points": 50 })).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["traces"]["v(\"out\")"]["re"].as_array().unwrap().len(), 50);
        assert!(r["traces"]["i(vsense_r1)"]["re"].is_array(), "{r}");
        let parts = call(&base, "read_schematic", &json!({ "asc": asc })).unwrap();
        assert_eq!(parts["parts"].as_array().unwrap().len(), 3);
        let bad = handle(&base, &json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "write_schematic", "arguments": { "path": std::env::temp_dir(), "asc": "" } } })).unwrap();
        assert_eq!(bad["result"]["isError"], true);
    }
}
