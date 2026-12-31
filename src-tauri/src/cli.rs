//! The command line without a window: `--mo-run`, `--mo-prove`, `--mo-export` … (`mo_cli`), `--shape-export`,
//! the child processes' requests (`--curve`, `--mo-preview`, `--mo-prove-child`), `--mcp`; [dispatch] picks.

use crate::{apc, curves, learn, library, mcp, modelica};
use crate::schematic::Item;
use crate::cmd::export::export_and_build;
use crate::cmd::lib_dirs;
use crate::cmd::mo_edit::PreviewRequest;
use crate::cmd::verify::ProveRequest;

/// `--shape-export FILE.scad --to OUT.step|OUT.stl [-D NAME=VALUE]..` (fabelica#35): an OpenSCAD
/// file, its variables set as OpenSCAD's -D sets them, as an exact solid in STEP or meshed in STL,
/// mm; what it echoed on stderr. 1 and the error on stderr where it cannot.
pub(crate) fn shape_cli(started_in: &std::path::Path) -> i32 {
    let (mut file, mut to, mut defines) = (None, None, vec![]);
    let mut it = std::env::args().skip(1).filter(|a| a != "--shape-export");
    while let Some(a) = it.next() {
        match a.as_str() {
            "--to" => to = it.next().map(|t| started_in.join(t)),
            "-D" => defines.extend(it.next()),
            d if d.starts_with("-D") && d.len() > 2 => defines.push(d[2..].to_string()),
            f if file.is_none() && !f.starts_with('-') => file = Some(started_in.join(f)),
            other => {
                eprintln!("--shape-export: {other}: not known (FILE.scad --to OUT.step|OUT.stl [-D NAME=VALUE]..)");
                return 1;
            }
        }
    }
    let (Some(file), Some(to)) = (file, to) else {
        eprintln!("--shape-export FILE.scad --to OUT.step|OUT.stl [-D NAME=VALUE]..");
        return 1;
    };
    // (what it says also into FABELICA_SAID's file where the app runs it: OpenCascade writes its own on stderr)
    let say = |t: &str| {
        eprintln!("{t}");
        if let Some(f) = std::env::var_os("FABELICA_SAID") {
            let _ = std::fs::write(f, t);
        }
    };
    match modelica::shape_export(&file, &defines, &to) {
        Ok(notes) => {
            if !notes.is_empty() {
                say(&notes);
            }
            0
        }
        Err(e) => {
            say(&e);
            1
        }
    }
}

/// The command line's Modelica runs, headless (docs/reference/command-line.md): `--mo-run FILE
/// [--lib DIR].. [--set NAME=EXPR].. [--param NAME=VALUE].. [--seed N] [--warmup T] [--replications R] [--at T,T..|--every DT|--samples N] [EXPR..|--signals] [--digest] [--verify]` runs a diagram's experiment and prints its
/// expressions' values at those times (its end by default; --signals: its own variables; --set:
/// an input of the diagram's given by an expression of time, `Button=time > 1 and time < 1.1`; --param:
/// a parameter's value, also a part's, `t1.A=0.3`); `--mo-lin FILE [--lib DIR].. [--in
/// NAME].. [--out NAME].. [--trim] [--from-run] [--full]` linearizes it at its start (--from-run:
/// where its run ended; --trim: the steady state from there); `--mo-export FILE --to c|st|plcopen|mpy [--cycle S]
/// [--into DIR] [--lib DIR]..` writes its controllers and logic as C or Structured Text (a cycle of
/// 0.1 s, into the file's folder by default). JSON out; 1 and the error on stderr, also where a run
/// stopped before its end (its values so far in the JSON, with `error`). `--mo-text FILE [--lib DIR]..
/// [--unforced]`: the Modelica text a run compiles for it and the model's name in it, for another tool.
/// `--mo-check FILE [--lib DIR]..`: its check as JSON, as the window's (counts, problems with
/// their lines). `--mo-structure FILE [--lib DIR]..`: its structure as rumoca translates it, as JSON
/// (state candidates, the states integrated and those demoted, BLT blocks, algebraic loops; fabelica#29). `--mo-test TESTS.json [--lib DIR]..`: a test file's cases, each a model run with inputs and
/// parameters checked against the values it should have (fabelica#29), passed or not, with points.
/// `--mo-learn FILE [--lib DIR].. [--write]`: trains its learned controller by the task its project's
/// fabelica.json keeps for it (learn → its file name), each generation said on stderr; --write puts
/// the weights found into the file.
/// The MSL the app brings: a macOS bundle's Resources, else beside the program, else the source tree's.
pub(crate) fn use_bundled_msl() {
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())).unwrap_or_default();
    if let Some(msl) = [exe.join("../Resources/msl"), exe.join("msl")].into_iter().find(|d| d.join("Complex.mo").is_file()) {
        modelica::set_msl_dir(msl);
    }
}

/// A diagram run to its end, its values at the times asked (`samples` middles of as many parts of it,
/// `every` so many seconds, or `at`; its end where none): the expressions `exprs`, or with `signals` the
/// model's own variables; with `digest` every other's mean over those times; its log, its solver's
/// statistics, its material flow, its requirements' verdicts; `error`: what stopped it before its end.
/// The command line's `--mo-run`, the MCP's `modelica_simulate`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mo_run_values(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], given: &modelica::Given, samples: Option<usize>, every: Option<f64>, at: Vec<f64>, exprs: &[String], signals: bool, with_digest: bool) -> Result<serde_json::Value, String> {
    let (id, names, log, stopped) = modelica::run_to_end_given(&items, dir, &libs, &given)?;
    let (time, _) = modelica::trace("0", id, None).ok_or("no run")??; // (a constant: its times)
    let (begin, end) = (time.first().copied().unwrap_or(0.0), time.last().copied().unwrap_or(0.0));
    let times: Vec<f64> = match (samples, every) {
        // (the times the solver was given, where it was: those it reached, not others over a run cut short)
        (Some(_), _) if !given.times.is_empty() => given.times.iter().copied().filter(|t| *t <= end + 1e-9).collect(),
        // (the middles of N parts of the run: off the round instants its events fall on)
        (Some(n), _) => (0..n).map(|k| begin + (k as f64 + 0.5) * (end - begin) / n as f64).collect(),
        (_, Some(d)) => (0..).map(|k| k as f64 * d).take_while(|t| *t <= end + 1e-9).collect(),
        _ if at.is_empty() => vec![end],
        // (a time asked that a run stopped before never reached: not said with the last value's)
        _ => at.into_iter().filter(|t| *t <= end + 1e-9).collect(),
    };
    // (--signals: the model's own variables, what its diagram shows at its boundary; a model
    // without any, its first 30 by name)
    let listed = exprs.is_empty() && signals;
    let mut rest = exprs.to_vec();
    if listed {
        let mut all: Vec<&String> = names.iter().filter(|n| !n.starts_with('$') && n.as_str() != "time").collect();
        all.sort();
        // (those a plot's expression can name: a clocked model's own `firstTick` is none, and
        // a model whose only own variables are such has its first 30 by name as one without any)
        let named = |n: &&String| matches!(modelica::trace(n, id, None), Some(Ok(_)));
        let own: Vec<&String> = all.iter().copied().filter(|n| !n.contains('.')).filter(named).collect();
        rest = if own.is_empty() { all.into_iter().filter(named).take(30).cloned().collect() } else { own.into_iter().cloned().collect() };
    }
    let mut values = serde_json::Map::new();
    // (--signals: a variable whose name is not one a plot's expression can name, a clocked
    // model's `firstTick`, is left out, not the run's failure)
    for e in &rest {
        let traced = modelica::trace(e, id, None).ok_or("no run")?;
        let (x, y) = match traced {
            Err(_) if listed => continue,
            t => t?,
        };
        let v: Vec<f64> = times.iter().map(|t| y[x.partition_point(|s| *s < t - 1e-9).min(y.len().saturating_sub(1))]).collect();
        values.insert(e.clone(), v.into());
    }
    // (--digest: every other variable too, as its mean over those times: what a corpus compares,
    // where a controller holds a signal whatever changed behind it)
    let mut digest = serde_json::Map::new();
    if with_digest {
        for n in names.iter().filter(|n| !n.starts_with('$') && !values.contains_key(n.as_str())) {
            if let Some(Ok((x, y))) = modelica::trace(n, id, None) {
                let sum: f64 = times.iter().map(|t| y[x.partition_point(|s| *s < t - 1e-9).min(y.len().saturating_sub(1))]).sum();
                digest.insert(n.clone(), (sum / times.len().max(1) as f64).into());
            }
        }
    }
    let mut out = serde_json::json!({ "t": times, "values": values, "variables": names.len(), "log": log });
    // (a run that stopped before its end: what stopped it, and the exit code says so too)
    if let Some(e) = stopped {
        out["error"] = e.into();
    }
    if !digest.is_empty() {
        out["digest"] = digest.into();
    }
    // (its material flow's statistics, where it has one)
    if let Some(f) = modelica::flow_stats(id) {
        out["flow"] = f;
    }
    // (what its solver did: steps, rejected ones, Jacobians, the shortest step, events)
    if let Some(s) = modelica::run_stats(id) {
        out["stats"] = serde_json::to_value(s).unwrap_or_default();
    }
    // (its requirements' verdicts, where it has requirement blocks)
    if let Some(v) = modelica::requirement_verdicts(id) {
        out["requirements"] = serde_json::to_value(v).unwrap_or_default();
    }
    Ok(out)
}

pub(crate) fn mo_cli(mode: &str, started_in: &std::path::Path) -> i32 {
    let args: Vec<String> = std::env::args().skip(1).filter(|a| a != mode).collect();
    let (mut file, mut libs, mut rest, mut flags) = (None, vec![], vec![], vec![]);
    let (mut at, mut every, mut ins, mut outs) = (vec![], None, vec![], vec![]);
    let mut given = modelica::Given::default();
    let mut replications = 1usize;
    let (mut to, mut cycle, mut into, mut samples) = (String::new(), 0.1, None, None);
    let mut target = modelica::mtp::MtpTarget::default();
    let (mut port, mut pace) = (4840u16, 1.0f64);
    let mut cc: Option<std::path::PathBuf> = None;
    let mut fmi = "2".to_string();
    let mut embedded = false;
    let mut cycle_given = false;
    let mut single = false;
    let mut vectors: Option<std::path::PathBuf> = None;
    let mut ask = modelica::ProveAsk::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().unwrap_or_default();
        match a.as_str() {
            // (a folder, or a library of GitHub's as installed: github:owner/repo@version)
            "--lib" => match Some(val()).map(|v| modelica::github_installed(&v).map(|f| f.unwrap_or_else(|| started_in.join(v)))).unwrap() {
                Ok(f) => libs.push(f),
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            },
            "--at" => at = val().split(',').filter_map(|t| t.trim().parse::<f64>().ok()).collect(),
            "--every" => every = val().parse::<f64>().ok().filter(|d| *d > 0.0),
            "--samples" => samples = val().parse::<usize>().ok().filter(|n| *n > 0),
            "--in" => ins.push(val()),
            "--set" => match val().split_once('=') {
                Some((n, e)) if !n.trim().is_empty() && !e.trim().is_empty() => given.inputs.push((n.trim().to_string(), e.trim().to_string())),
                _ => {
                    eprintln!("--set: an input and its expression of time, NAME=EXPR (Button=\"time > 1 and time < 1.1\")");
                    return 2;
                }
            },
            // (the material flow's: its random arrivals' seed, the time its statistics leave out, runs
            // with seeds one after another summed up, fabelica#29)
            "--seed" => match val().trim().parse::<u64>() {
                Ok(n) => given.seed = Some(n),
                Err(_) => {
                    eprintln!("--seed: a whole number");
                    return 2;
                }
            },
            "--warmup" => match val().trim().parse::<f64>() {
                Ok(t) if t >= 0.0 && t.is_finite() => given.warmup = t,
                _ => {
                    eprintln!("--warmup: a time in seconds, 0 or more");
                    return 2;
                }
            },
            "--replications" => match val().trim().parse::<usize>() {
                Ok(r) if r >= 1 => replications = r,
                _ => {
                    eprintln!("--replications: a whole number, 1 or more");
                    return 2;
                }
            },
            "--param" => match val().split_once('=').map(|(n, v)| (n.trim().to_string(), v.trim().parse::<f64>())) {
                Some((n, Ok(v))) if !n.is_empty() && v.is_finite() => given.params.push((n, v)),
                _ => {
                    eprintln!("--param: a parameter and its value, a number, NAME=VALUE (t1.A=0.3)");
                    return 2;
                }
            },
            "--out" => outs.push(val()),
            // (--mo-prove: an input free at every step in a range, constant in one, a Boolean free)
            "--range" | "--const" => match modelica::parse_range(&val()) {
                Ok(r) if a == "--range" => ask.ranges.push(r),
                Ok(r) => ask.constant.push(r),
                Err(e) => {
                    eprintln!("{a}: {e}");
                    return 2;
                }
            },
            "--free" => ask.free.push(val()),
            // (--mo-prove: a range's input changing by at most RATE a second)
            "--rate" => match val().split_once('=').map(|(n, r)| (n.trim().to_string(), r.trim().parse::<f64>())) {
                Some((n, Ok(r))) => ask.rates.push((n, r)),
                _ => {
                    eprintln!("--rate: NAME=RATE, a number a second");
                    return 2;
                }
            },
            // (--mo-prove: by induction, for all time; a language model asked for invariants)
            "--induct" => ask.induct = true,
            "--llm" => ask.llm = Some(val()),
            "--until" => match val().parse::<f64>() {
                Ok(t) if t.is_finite() => ask.until = Some(t),
                _ => {
                    eprintln!("--until: the end of the time to prove, in s");
                    return 2;
                }
            },
            "--to" => to = val(),
            "--fmi" => fmi = val(),
            // (an FMU of FMI 3.0 for a target that links it statically: the exported C in a co-simulation shell)
            "--embedded" => embedded = true,
            // (an embedded FMU's Reals single precision, a microcontroller's: double by default)
            "--single" => single = true,
            // (an embedded FMU's reference vectors: a table of its inputs, a row a cycle)
            "--vectors" => vectors = Some(started_in.join(val())),
            "--cycle" => {
                cycle = val().parse::<f64>().unwrap_or(f64::NAN);
                cycle_given = true;
            }
            "--into" => into = Some(started_in.join(val())),
            // (a program's bare name looked for on the PATH: modelica::arm_compiler)
            "--cc" => {
                let v = val();
                if v.is_empty() {
                    eprintln!("--cc: name the C compiler (the Arm one for --to mpy), or its folder");
                    return 2;
                }
                // (a folder or program here, `.` or `bin` too; else a program's name for the PATH, `~/…` the home's)
                let here = started_in.join(&v);
                cc = Some(if !v.starts_with('~') && (here.exists() || v.contains(['/', '\\'])) { here } else { v.into() });
            }
            "--endpoint" => target.endpoint = val(),
            "--port" => port = val().parse().unwrap_or(4840),
            "--pace" => pace = val().parse::<f64>().ok().filter(|p| *p > 0.0).unwrap_or(1.0),
            "--namespace" => target.namespace = val(),
            "--ids" => target.ids = val(),
            f if ["--signals", "--digest", "--write", "--unforced", "--from-run", "--trim", "--full", "--verify"].contains(&f) => flags.push(f.to_string()),
            // (one it does not know, `--parm` or "--param g=3" as one word of a script: said, not
            // passed over, the run then the defaults')
            f if f.starts_with("--") => {
                eprintln!("{mode}: no option {f}{}", if f.contains(' ') { " (an option and its value are two words: --param g=3, not \"--param g=3\")" } else { "" });
                return 2;
            }
            _ if file.is_none() => file = Some(started_in.join(&a)),
            _ => rest.push(a),
        }
    }
    let Some(file) = file else {
        eprintln!("{mode}: no {} given", if mode == "--mo-test" { "test file" } else { ".mo file" });
        return 2;
    };
    // (replications print each run's material flow statistics and their summary: a run's values,
    // asked beside them, would be dropped without a word)
    if replications > 1 && (!rest.is_empty() || !at.is_empty() || every.is_some() || samples.is_some() || flags.iter().any(|f| f == "--signals" || f == "--digest")) {
        eprintln!("--replications: prints each run's material flow statistics and their summary, no values: not with expressions, --at, --every, --samples, --signals, --digest");
        return 2;
    }
    use_bundled_msl();
    // (a test file's cases, each a run: passed or not, with points; 1 where one failed, 2 where the
    // file is no test file)
    if mode == "--mo-test" {
        return match modelica::run_tests(&file, &libs, None, false) {
            Ok(v) => {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                i32::from(v["failed"] != 0)
            }
            Err(e) => {
                eprintln!("{e}");
                2
            }
        };
    }
    let text = match std::fs::read(&file) {
        Ok(bytes) => modelica::decode(&bytes), // (as the app reads it: an old library name too)
        Err(e) => {
            eprintln!("{}: {e}", file.display());
            return 1;
        }
    };
    let items = modelica::load(&text);
    let dir = file.parent();
    let got: Result<serde_json::Value, String> = (|| {
        // (its check, as the window's: counts and problems; errors make the exit code 1)
        if mode == "--mo-structure" {
            return modelica::structure_json(&text, dir, &libs);
        }
        if mode == "--mo-check" {
            let mut v = modelica::check_json(&text, dir, &libs);
            if let Some(n) = v["errors"].as_u64().filter(|n| *n > 0) {
                v["error"] = format!("{n} error{}", if n == 1 { "" } else { "s" }).into();
            }
            return Ok(v);
        }
        if mode == "--mo-export" && to == "mtp" {
            // (the diagram's MTP, the time it was saved its own: a second export the same bytes)
            let into = into.clone().or_else(|| dir.map(|d| d.to_path_buf())).unwrap_or_default();
            let saved = std::fs::metadata(&file).and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            let files = modelica::mtp::export_mtp(&text, dir, &libs, &target, &modelica::mtp::utc(saved), &into)?;
            return Ok(serde_json::json!({ "files": files, "note": modelica::recipe_note(&text, dir, &libs) }));
        }
        if mode == "--mo-export" && to == "fmu" {
            // (the diagram as it runs, an FMU of FMI 2.0 or 3.0; a binary for this computer where a C compiler is found)
            let into = into.clone().or_else(|| dir.map(|d| d.to_path_buf())).unwrap_or_default();
            if embedded {
                if fmi.trim() != "3" {
                    return Err("--embedded: an FMU of FMI 3.0 (--fmi 3)".into());
                }
                // (given, not the code export's default: one step of the FMU is one cycle, its own)
                if !cycle_given || !(cycle > 0.0 && cycle.is_finite()) {
                    return Err("--embedded: its cycle in s, --cycle S (one step of the FMU is one cycle)".into());
                }
                let (files, note) = modelica::export_embedded_fmu(&text, dir, &libs, cycle, single, &into, cc.as_deref(), vectors.as_deref())?;
                return Ok(serde_json::json!({ "files": files, "note": note }));
            }
            let (file, note) = modelica::export_fmu(&text, dir, &libs, fmi.parse().map_err(|e| format!("--fmi: {e}"))?, &into, cc.as_deref())?;
            // (a compiler named that builds no binary: an error, as asked, the FMU with its sources written)
            if let Some(n) = note.as_deref().filter(|n| cc.is_some() && n.contains("has its sources only")) {
                return Err(format!("{n} ({} is written)", file.display()));
            }
            return Ok(serde_json::json!({ "files": [file], "note": note }));
        }
        if mode == "--mo-export" && to == "batchml" {
            let into = into.clone().or_else(|| dir.map(|d| d.to_path_buf())).unwrap_or_default();
            return Ok(serde_json::json!({ "files": modelica::export_batchml(&text, dir, &libs, &into)? }));
        }
        if mode == "--mo-export" {
            let target: modelica::CodeTarget = to.parse().map_err(|e| format!("--to: {e}"))?;
            if cc.is_some() && target != modelica::CodeTarget::Mpy {
                return Err("--cc: the Arm compiler builds a MicroPython module only (--to mpy)".into());
            }
            let into = into.clone().or_else(|| dir.map(|d| d.to_path_buf())).unwrap_or_default();
            let (files, built) = export_and_build(&text, dir, &libs, target, cycle, &into, cc.as_deref())?;
            let note = [built, modelica::recipe_note(&text, dir, &libs)].into_iter().flatten().collect::<Vec<_>>().join("\n\n");
            return Ok(serde_json::json!({ "files": files, "note": Some(note).filter(|n| !n.is_empty()) }));
        }
        if mode == "--mo-learn" {
            // (its task: the project's fabelica.json, learn → the diagram's file name)
            let task = learn::task_of(&file)?;
            // (its project's library folders too, as the app takes them)
            let mut libs = libs.clone();
            for l in lib_dirs(Some(learn::project_libraries(&file))) {
                if !libs.contains(&l) {
                    libs.push(l);
                }
            }
            // (stderr closed, a pipe's reader gone: the training goes on, unsaid)
            let say = |p: &learn::Progress| _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("generation {}/{}: best {:.6} (this one's best {:.6}, median {:.6}), step {:.4}, {} episodes, {:.0} s\n", p.generation, p.generations, p.best, p.gen_best, p.gen_median, p.sigma, p.episodes, p.seconds));
            let r = learn::train(&items, dir, &libs, &task, 0, &say)?;
            if flags.iter().any(|f| f == "--write") {
                // (the file as it is now: edited during the training, its edits stay; its block of
                // other sizes now, or gone: the weights are not its)
                let was = learn::Block::of(&items, &task.block)?;
                let now = modelica::load(&modelica::decode(&std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?));
                let block = learn::Block::of(&now, &task.block).map_err(|e| format!("the weights are not written: {e}"))?;
                if (block.nin, block.h1, block.h2) != (was.nin, was.h1, was.h2) {
                    return Err(format!("the weights are not written: {} has other sizes now than it was trained with", task.block));
                }
                std::fs::write(&file, modelica::write(&block.written(&now, &r.theta))?).map_err(|e| format!("{}: {e}", file.display()))?;
            }
            return serde_json::to_value(&r).map_err(|e| e.to_string());
        }
        if mode == "--mo-serve" {
            // (a virtual PEA, or any diagram's signals: its run paced, endless, behind the OPC UA server)
            if let Some(n) = modelica::recipe_served_note(&items, dir, &libs) {
                eprintln!("note: {n}");
            }
            let pea = modelica::mtp::lift_for_run(&items, dir, &libs)?;
            let items = pea.as_ref().map_or_else(|| items.clone(), |p| p.0.clone());
            // (its PROFINET coupling as Real time takes it: the project's fabelica.json, its coupling with
            // PROFINET on, the pn-device-sim at `pn` and the signals' channels)
            let pn = dir.and_then(|d| crate::project::read(d).profinet());
            let mut st = modelica::start(&items, dir, &libs, pace, true, None, |t| {
                crate::opcua::publish(&t.values);
                crate::opcua::acknowledge(t.t, &t.values);
                crate::coupling::publish(t.id, &t.values);
                if t.done {
                    eprintln!("the run ended at {} s{}", t.t, t.error.as_deref().map_or(String::new(), |e| format!(": {e}")));
                    std::process::exit(1);
                }
            })?;
            if let Some(p) = &pea {
                modelica::mtp::mark(&mut st.signals, &p.1, &p.2);
            }
            let run = st.id;
            // (the inputs on a channel the stations' alone: the server's clients do not write them; a
            // coupling that fails said, the server serving on, as Real time does: the project's coupling
            // may be another diagram's of the folder)
            let fed: Vec<bool> = match &pn {
                Some((url, channels)) => match crate::profinet::connect(url, channels, &st.signals, run, 50, move |n, v| modelica::set_input(run, n, v), |text: String| eprintln!("{text}")) {
                    Ok(()) => {
                        eprintln!("PROFINET: coupled to the stations at {url} every 50 ms");
                        st.signals.iter().map(|s| s.input && channels.get(&s.name).is_some_and(|c| !c.trim().is_empty())).collect()
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        vec![]
                    }
                },
                None => vec![],
            };
            let texts = pea.as_ref().map_or_else(Vec::new, |p| modelica::mtp::texts(&p.1));
            let url = crate::opcua::serve(port, None, None, false, &st.signals, &fed, &texts, move |n, v| modelica::set_input(run, n, v))?;
            println!("{}", serde_json::json!({ "endpoint": url, "namespace": crate::opcua::NAMESPACE, "signals": st.signals.iter().map(|s| s.mtp.as_ref().map_or_else(|| s.name.clone(), |m| m.node.clone())).collect::<Vec<_>>() }));
            use std::io::Write;
            _ = std::io::stdout().flush();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        if mode == "--mo-prove" {
            // (its inputs as a proof frees them, not by expressions of time)
            if !given.inputs.is_empty() {
                return Err("--set: not with --mo-prove; an input free: --free NAME, --range NAME=LO..HI, --const NAME=LO..HI".into());
            }
            let mut ask = ask.clone();
            ask.params = given.params.clone();
            // (FABELICA_LLM: the language model --llm names where none is given)
            if ask.llm.is_none() {
                ask.llm = std::env::var("FABELICA_LLM").ok().filter(|s| !s.trim().is_empty());
            }
            let (mut v, all) = modelica::prove_json(&items, dir, &libs, &ask)?;
            v["proven"] = serde_json::json!(all);
            return Ok(v);
        }
        if mode == "--mo-text" {
            // (--unforced: without the switches that force signals by hand, as a quick check compiles it)
            let (text, model) = modelica::compiled_text(&items, dir, &libs, !flags.iter().any(|f| f == "--unforced"))?;
            return Ok(serde_json::json!({ "model": model, "text": text }));
        }
        if mode == "--mo-lin" {
            // (where its run ends: a run that stopped before its end is no point to linearize at)
            let op = if flags.iter().any(|f| f == "--from-run") {
                let (id, _, _, stopped) = modelica::run_to_end_said(&items, dir, &libs)?;
                if let Some(e) = stopped {
                    return Err(format!("the run did not reach its end: {e}"));
                }
                Some(modelica::snapshot(id).ok_or("the run left no state")?)
            } else {
                None
            };
            let ask = modelica::LinAsk { op, trim: flags.iter().any(|f| f == "--trim"), inputs: ins, outputs: outs };
            let mut out = serde_json::to_value(modelica::linearization(&items, dir, &libs, &ask)?).map_err(|e| e.to_string())?;
            if !flags.iter().any(|f| f == "--full") {
                // (the curves: hundreds of points each; --full keeps them)
                for c in out["analysis"]["channels"].as_array_mut().into_iter().flatten() {
                    for k in ["w", "mag_db", "phase_deg", "re", "im", "t", "step"] {
                        c.as_object_mut().map(|o| o.remove(k));
                    }
                }
            }
            return Ok(out);
        }
        // (the times asked, steps of the run's own, fabelica#31: a value there the solver's, not
        // the next step's; one outside the run said, not its end's value)
        let (start, stop, _) = modelica::experiment3(&text);
        if let Some(bad) = at.iter().find(|t| **t < start - 1e-9 || **t > stop + 1e-9) {
            return Err(format!("--at {bad}: outside the run, which goes from {start} to {stop} s (its experiment's StartTime and StopTime)"));
        }
        let mut given = given.clone();
        given.times = match (samples, every) {
            (Some(n), _) => (0..n).map(|k| start + (k as f64 + 0.5) * (stop - start) / n as f64).collect(),
            (_, Some(d)) => (0..).map(|k| k as f64 * d).take_while(|t| *t <= stop + 1e-9).collect(),
            _ => at.clone(),
        };
        // (replications: the run R times, its seed one more each time, their material flow's
        // statistics each and summed up: mean, sd, 95 % confidence interval)
        if replications > 1 {
            // (a warm-up as long as the run leaves each one nothing to count: refused, not R runs of
            // zeros summed up, their logs, which say so, not printed)
            if given.warmup >= stop - start {
                return Err(format!("--warmup {}: as long as the run ({} s) or longer: no statistics to sum up", given.warmup, stop - start));
            }
            let first = given.seed.unwrap_or(1);
            let mut runs = vec![];
            for k in 0..replications as u64 {
                let mut g = given.clone();
                let seed = first.wrapping_add(k);
                g.seed = Some(seed);
                let (id, _, _, stopped) = modelica::run_to_end_given(&items, dir, &libs, &g)?;
                // (a run without a material flow has nothing to sum up: refused, not R runs of nothing;
                // one that stopped before its side ended, none of its own: its error said, the others kept)
                let flow = match (modelica::flow_stats(id), &stopped) {
                    (Some(f), _) => f,
                    (None, Some(_)) => serde_json::Value::Null,
                    (None, None) => return Err("--replications: the diagram has no material flow (a WorkpieceSource at its top level): no statistics to sum up".into()),
                };
                let mut r = serde_json::json!({ "seed": seed, "flow": flow });
                if let Some(v) = modelica::requirement_verdicts(id) {
                    r["requirements"] = serde_json::to_value(v).unwrap_or_default();
                }
                if let Some(e) = stopped {
                    r["error"] = e.into();
                }
                runs.push(r);
            }
            // (summed up of the runs that got to their end; one that stopped before is said, and the
            // exit code says so, as a single run's)
            let flows: Vec<serde_json::Value> = runs.iter().filter(|r| r["error"].is_null()).filter_map(|r| r["flow"].as_object().map(|_| r["flow"].clone())).collect();
            let failed: Vec<String> = runs.iter().filter_map(|r| r["error"].as_str().map(|e| format!("seed {}: {e}", r["seed"]))).collect();
            let mut out = serde_json::json!({ "replications": replications, "runs": runs, "summary": modelica::replications_summary(&flows) });
            if !failed.is_empty() {
                out["error"] = failed.join("\n").into();
            }
            return Ok(out);
        }
        mo_run_values(&items, dir, &libs, &given, samples, every, at, &rest, flags.iter().any(|f| f == "--signals"), flags.iter().any(|f| f == "--digest"))
    })();
    match got {
        Ok(v) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            // (--mo-prove: those proven trivially, and the PLC that does nothing, said)
            if mode == "--mo-prove" {
                for r in v["requirements"].as_array().into_iter().flatten() {
                    if let Some(t) = r["trivially"].as_str() {
                        eprintln!("requirement {} proven, trivially: {t}", r["inst"].as_str().unwrap_or(""));
                    }
                    if let Some(t) = r["unexercised"].as_str() {
                        eprintln!("requirement {} proven, what it is about not reached: {t}", r["inst"].as_str().unwrap_or(""));
                    }
                }
                let d = &v["do_nothing"];
                if let Some(held) = d["held"].as_array().filter(|h| !h.is_empty()) {
                    let held: Vec<&str> = held.iter().filter_map(|h| h.as_str()).collect();
                    match d["rejected_by"].as_array().filter(|r| !r.is_empty()) {
                        Some(by) => eprintln!("a PLC that does nothing ({} held at 0): rejected by {}", held.join(", "), by.iter().map(|b| format!("{} at {} s", b["inst"].as_str().unwrap_or(""), b["at"])).collect::<Vec<_>>().join(", ")),
                        None => {
                            let unchecked: Vec<&str> = d["unchecked"].as_array().into_iter().flatten().filter_map(|u| u.as_str()).collect();
                            let runs = if d["runs"] == 1 { "in its run".to_string() } else { format!("in {} runs with the inputs free", d["runs"]) };
                            match unchecked.is_empty() {
                                true => eprintln!("a PLC that does nothing ({} held at 0): meets every requirement {runs}; none asks the plant to do anything", held.join(", ")),
                                false => eprintln!("a PLC that does nothing ({} held at 0): meets every requirement checked {runs}; not checked: {}", held.join(", "), unchecked.join(", ")),
                            }
                        }
                    }
                }
            }
            match v.get("error").and_then(|e| e.as_str()) {
                Some(e) => {
                    eprintln!("{e}");
                    1
                }
                // (--mo-prove: 1 where a requirement is not proven)
                None if mode == "--mo-prove" && v["proven"] == false => {
                    for r in v["requirements"].as_array().into_iter().flatten().filter(|r| r["verdict"] != "proven" && r["verdict"] != "assumed") {
                        eprintln!("requirement {} {}{}", r["inst"].as_str().unwrap_or(""), r["verdict"].as_str().unwrap_or(""), r["detail"].as_str().map(|d| format!(": {d}")).unwrap_or_default());
                        // (its counterexample: the input changes, and whether a run of the simulator confirms it)
                        if let Some(c) = r.get("counterexample") {
                            let n = |v: &serde_json::Value| v.as_f64().map(|x| (x * 1e6).round() / 1e6).map_or_else(|| v.to_string(), |x| if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") });
                            let changes: Vec<String> = c["changes"].as_array().into_iter().flatten().map(|ch| format!("{} s {} {}", n(&ch["at"]), ch["input"].as_str().unwrap_or(""), n(&ch["value"]))).collect();
                            let run = &c["run"];
                            let said = match (run["confirmed"].as_bool(), run["error"].as_str()) {
                                (_, Some(e)) => format!("not run: {e}"),
                                (Some(true), _) => format!("confirmed by a run, violated at {} s", n(&run["at"])),
                                _ => format!("a run of the simulator with them: {} {}", run["verdict"].as_str().unwrap_or(""), run["detail"].as_str().unwrap_or("")),
                            };
                            eprintln!("  counterexample, from the start{}: {} ({said})", if changes.is_empty() { "" } else { " with" }, if changes.is_empty() { "the inputs as they are".to_string() } else { changes.join(", ") });
                        }
                    }
                    1
                }
                // (--verify: 1 where a requirement is violated, or where there is none to verify)
                None if flags.iter().any(|f| f == "--verify") => {
                    let runs = v["runs"].as_array().map_or(vec![&v], |r| r.iter().collect());
                    let all: Vec<&serde_json::Value> = runs.iter().filter_map(|r| r["requirements"].as_array()).flatten().collect();
                    // (an assumption not met fails it too: the run outside the claim, no check of the requirements;
                    // one of assumptions alone has nothing to verify)
                    let violated: Vec<String> = all.iter().filter(|r| r["verdict"] == "violated" || r["verdict"] == "not met").map(|r| if r["verdict"] == "not met" {
                        format!("assumption {} not met at {} s: the run is outside what the requirements are claimed for", r["inst"].as_str().unwrap_or(""), r["at"].as_f64().unwrap_or(f64::NAN))
                    } else {
                        format!("requirement {} violated at {} s: {}", r["inst"].as_str().unwrap_or(""), r["at"].as_f64().unwrap_or(f64::NAN), r["detail"].as_str().unwrap_or(""))
                    }).collect();
                    match (all.iter().all(|r| r["kind"] == "Assumption"), violated.is_empty()) {
                        (true, _) => {
                            eprintln!("--verify: the model has no requirement blocks (Fabelica.Automation.Requirements)");
                            1
                        }
                        (_, false) => {
                            eprintln!("{}", violated.join("\n"));
                            1
                        }
                        _ => 0,
                    }
                }
                None => 0,
            }
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// What the command line asks for without a window (`--version`, `--mo-run`, `--mcp` …), done: true,
/// the program ends (an error's exit code set where one went wrong); false, the app starts.
pub(crate) fn dispatch(started_in: &std::path::Path) -> bool {
    // a terminal's question, not a file to open: answered without a window
    let ask = std::env::args().nth(1).filter(|a| ["--version", "-V", "--help", "-h"].contains(&a.as_str()));
    if let Some(a) = ask {
        // (a Windows release build has no console of its own: the one it was started from, unless
        // its output goes to a file or pipe)
        #[cfg(windows)]
        unsafe {
            extern "system" { fn AttachConsole(pid: u32) -> i32; fn GetStdHandle(n: u32) -> isize; }
            if matches!(GetStdHandle(-11i32 as u32), 0 | -1) { AttachConsole(u32::MAX); } // STD_OUTPUT_HANDLE, ATTACH_PARENT_PROCESS
        }
        use std::io::Write as _;
        const USAGE: &str = "\nusage: fabelica [file] [--run]  open a schematic or diagram (and run it)\n       fabelica --mcp           MCP server on standard input and output\n       fabelica --mo-run MODEL.mo [--lib DIR]... [--set NAME=EXPR]... [--param NAME=VALUE]... [--seed N] [--warmup T] [--replications R] [--at T,T...|--every DT|--samples N] [EXPR...|--signals] [--digest] [--verify]\n       fabelica --mo-prove MODEL.mo [--lib DIR]... [--range NAME=LO..HI]... [--const NAME=LO..HI]... [--free NAME]... [--param NAME=VALUE]... [--until T] [--induct [--llm CMD|openrouter:MODEL|kiconnect:MODEL]]   its requirements proven over its sampled run (--induct: for all time; --induct --until T: the run to T, then for all time from there; --llm: a language model proposes invariants)\n       fabelica --mo-test TESTS.json [--lib DIR]...   a test file's cases, each passed or not, with points\n       fabelica --mo-check MODEL.mo [--lib DIR]...    its check as the window's: counts and problems\n       fabelica --mo-structure MODEL.mo [--lib DIR]...   its structure as translated: states, BLT blocks, algebraic loops\n       fabelica --mo-lin MODEL.mo [--lib DIR]... [--in NAME]... [--out NAME]... [--trim] [--from-run] [--full]\n       fabelica --mo-export MODEL.mo --to c|c64|st|plcopen|mpy [--cycle S] [--into DIR] [--cc ARM-GCC] [--lib DIR]...\n       fabelica --mo-export MODEL.mo --to mtp [--endpoint URL] [--namespace URI] [--ids '{instance}.{attribute}'] [--into DIR]\n       fabelica --mo-export MODEL.mo --to batchml [--into DIR]   its recipe (ServiceSteps) as BatchML\n       fabelica --mo-export MODEL.mo --to fmu --fmi 2|3 [--cc CC] [--into DIR]   an FMU, its binary for this computer\n       fabelica --mo-export MODEL.mo --to fmu --fmi 3 --embedded --cycle S [--single] [--vectors IN.csv] [--cc CC] [--into DIR]   for a target that links it statically\n       fabelica --mo-serve MODEL.mo [--port 4840] [--pace 1] [--lib DIR]...\n       fabelica --mo-text MODEL.mo [--lib DIR]... [--unforced]\n       fabelica --mo-learn MODEL.mo [--lib DIR]... [--write]\n       fabelica --shape-export FILE.scad --to OUT.step|OUT.stl [-D NAME=VALUE]...\n       fabelica --lib-install OWNER/REPO[@VERSION]   a Modelica library of GitHub's, for --lib github:OWNER/REPO@VERSION\n       fabelica --loop-plan MODEL.mo [--aml]   its 4-20 mA loops planned after its folder's standard (fabelica.json's standard); --aml: as AutomationML\n       fabelica --apc PLANT.apc\n       fabelica -V | --version\n       fabelica -h | --help\n(the manual: Reference > Command line and MCP)";
        // (a reader gone already: nothing to say, no panic)
        let _ = writeln!(std::io::stdout(), "fabelica {}{}", env!("CARGO_PKG_VERSION"), if matches!(a.as_str(), "--help" | "-h") { USAGE } else { "" });
        return true;
    }
    // (a diagram's loop plan, fabelica#43: its 4-20 mA output links after its folder's standard, as JSON)
    if let Some(k) = std::env::args().position(|a| a == "--loop-plan") {
        let Some(file) = std::env::args().nth(k + 1).map(|f| started_in.join(f)) else {
            eprintln!("--loop-plan: no .mo file given");
            std::process::exit(2);
        };
        let plan = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display())).map(|text| {
            let dir = file.parent().map(std::path::Path::to_path_buf);
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned());
            modelica::loop_plan(&modelica::load(&text), dir.as_deref(), &[], &crate::project::plan_inputs(dir.as_deref(), name.as_deref()))
        });
        // (--aml: as AutomationML, CAEX 3.0)
        let aml = std::env::args().any(|a| a == "--aml");
        let model = file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match plan {
            Ok(v) if aml => print!("{}", modelica::plan_aml(&v, &model, &modelica::mtp::utc(std::time::SystemTime::now()))),
            Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return true;
    }
    if std::env::args().any(|a| a == "--curve") {
        // a model's curves for the component library (curves.rs): its request on stdin, JSON out,
        // in a process of its own so the app's ngspice and its results stay as they are
        use std::io::Read;
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        match serde_json::from_str::<curves::Request>(&input).map_err(|e| e.to_string()).and_then(|r| curves::run(&r)) {
            Ok(c) => println!("{}", serde_json::to_string(&c).unwrap_or_default()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return true;
    }
    if std::env::args().any(|a| a == "--mo-preview") {
        // a class's preview for the component library (modelica.rs): its request on stdin, its
        // curves (or why not) as JSON out, the run in a process of its own
        use std::io::Read;
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        let got = serde_json::from_str::<PreviewRequest>(&input).map_err(|e| e.to_string()).and_then(|r| {
            modelica::set_msl_dir(r.msl);
            modelica::run_preview(&r.spec, r.dir.as_deref().map(std::path::Path::new), &r.libs)
        });
        println!("{}", serde_json::to_string(&got).unwrap_or_default());
        return true;
    }
    if std::env::args().any(|a| a == "--mo-prove-child") {
        // the Requirements tab's proof (mo_prove): its request a line on stdin, its result as JSON out,
        // its steps on standard error, in a process of its own the window can kill; its stdin closed
        // (the app quit, or gone), it ends
        use std::io::{BufRead, Read};
        let mut input = String::new();
        let mut stdin = std::io::stdin().lock();
        let _ = stdin.read_line(&mut input);
        drop(stdin);
        std::thread::spawn(|| {
            let mut b = [0u8; 64];
            while std::io::stdin().read(&mut b).is_ok_and(|n| n > 0) {}
            // (with what it started, a language model's command: its group's, it the leader)
            // ponytail: on Windows such a command goes on to its end
            // (only as the leader mo_prove made it: started otherwise, its group is its caller's too)
            #[cfg(unix)]
            unsafe {
                if libc::getpgrp() == libc::getpid() {
                    libc::kill(0, libc::SIGKILL);
                }
            }
            std::process::exit(2);
        });
        modelica::PROVE_TELL.store(true, std::sync::atomic::Ordering::Relaxed);
        let got = serde_json::from_str::<ProveRequest>(&input).map_err(|e| e.to_string()).and_then(|r| {
            modelica::set_msl_dir(r.msl);
            modelica::prove_json(&r.items, r.dir.as_deref().map(std::path::Path::new), &r.libs, &r.ask).map(|(mut v, all)| {
                v["proven"] = all.into();
                v
            })
        });
        println!("{}", serde_json::to_string(&got).unwrap_or_default());
        return true;
    }
    // (the APC process: beside its PLC until stopped)
    if let Some(k) = std::env::args().position(|a| a == "--apc") {
        let Some(file) = std::env::args().nth(k + 1) else {
            eprintln!("usage: fabelica --apc FILE.apc");
            std::process::exit(2)
        };
        if let Err(e) = apc::run(&started_in.join(file)) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return true;
    }
    // VS Code made ready to debug an MCU block's program (`fabelica --mcu-vscode Block.mcu.json`)
    if let Some(k) = std::env::args().position(|a| a == "--mcu-vscode") {
        match std::env::args().nth(k + 1).ok_or("usage: fabelica --mcu-vscode <Class>.mcu.json".to_string()).and_then(|f| modelica::setup_vscode(std::path::Path::new(&f))) {
            Ok(done) => println!("{done}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return true;
    }
    if let Some(k) = std::env::args().position(|a| a == "--lib-install") {
        // a library of GitHub's installed for `--lib github:owner/repo@version` and the app's projects
        let got = tauri::async_runtime::block_on(async {
            let g = modelica::github_entry_for(&std::env::args().nth(k + 1).ok_or("usage: fabelica --lib-install OWNER/REPO[@VERSION]")?).await?;
            let dir = modelica::github_install(&modelica::library_store(), &g).await?;
            // (read once as the compiler reads it: a library that is installed and does not read is said now)
            Ok::<_, String>(serde_json::json!({ "entry": g.entry(), "folder": dir, "packages": modelica::packages_in(&dir), "problems": modelica::library_problems(&dir) }))
        });
        match got {
            Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return true;
    }
    if let Some(mode) = std::env::args().find(|a| a == "--mo-run" || a == "--mo-prove" || a == "--mo-lin" || a == "--mo-export" || a == "--mo-text" || a == "--mo-learn" || a == "--mo-serve" || a == "--mo-test" || a == "--mo-check" || a == "--mo-structure") {
        std::process::exit(mo_cli(&mode, &started_in));
    }
    if std::env::args().any(|a| a == "--shape-export") {
        std::process::exit(shape_cli(&started_in));
    }
    if std::env::args().any(|a| a == "--mcp") {
        // MCP server on stdio instead of the GUI (same libraries as the app, its MSL)
        use_bundled_msl();
        if let Some(list) = crate::settings::spice_sources(None) {
            library::set_sources(list);
        }
        mcp::serve(started_in.to_path_buf());
        return true;
    }
    false
}
