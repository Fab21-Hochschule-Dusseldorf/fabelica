//! Linearization: a diagram's linear model between its analysis points, at its start, where a run is,
//! or at the steady state from there (linear.rs analyses it).

use super::*;

/// A diagram compiled with some of its inputs driven from outside (the APC's manipulated and
/// disturbance variables): each a part's open input (`v201.Position`, given an input of its own as
/// the linearization gives it) or the diagram's own input; the compiled model, each one's input
/// name in it, and the model's other inputs at their start values.
pub fn compile_driven(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], driven: &[String]) -> Result<(rumoca::CompilationResult, Vec<String>, Vec<(String, f64)>), String> {
    let all = MoLib::for_dir(dir, libs);
    let open = open_inputs(items, &all, &scope_of(&write(items)?));
    let own: Vec<(String, f64)> = signals(items)?.into_iter().filter(|s| s.0.input).map(|s| (s.0.name, s.1)).collect();
    let (mut opens, mut names) = (vec![], vec![]);
    for (k, n) in driven.iter().enumerate() {
        if open.iter().any(|(i, p, kind, _)| *kind == "Real" && format!("{i}.{p}") == *n) {
            let u = format!("apc__in{}", k + 1);
            opens.push((n.clone(), u.clone()));
            names.push(u);
        } else if own.iter().any(|o| o.0 == *n) {
            names.push(n.clone());
        } else {
            return Err(format!("{n}: neither a part's open Real input nor an input of the diagram's"));
        }
    }
    let p = prepare_with(items, dir, libs, false, &LinPlan { points: vec![], opens, cuts: vec![], extra: vec![], plain: false })?;
    let (src, model, roots) = p.compiled_with(p.prefix, libs);
    let c = rumoca::Compiler::new().model(&model).source_roots(&roots).compile_str(&src, &p.source()).map_err(|e| [format!("{e:#}")].into_iter().chain(p.broken).collect::<Vec<_>>().join("\n"))?;
    let others = own.into_iter().filter(|o| !names.contains(&o.0)).collect();
    Ok((c, names, others))
}

/// The weights of a learned controller, Fabelica.Automation.Learned.MLPController, in the order a
/// training's vector has them (each row-major), with their dimensions for NIn, H1 and H2.
pub fn weight_shapes(nin: usize, h1: usize, h2: usize) -> [(&'static str, Vec<usize>); 6] {
    [("W1", vec![h1, nin]), ("B1", vec![h1]), ("W2", vec![h2, h1]), ("B2", vec![h2]), ("W3", vec![h2]), ("B3", vec![])]
}

/// A component's modifiers, `k = 2, W1 = {{1, 2}}`, as (name, value) each; one that binds no
/// value (`level(start = 0)`) with its text as its name and no value.
pub fn modifier_values(mods: &str) -> Vec<(String, String)> {
    top_level(mods).into_iter().map(|(a, b)| mods[a..b].trim()).filter(|m| !m.is_empty()).map(|m| match mod_parts(m) {
        (n, _, Some(v)) => (n.to_string(), v.to_string()),
        _ => (m.to_string(), String::new()),
    }).collect()
}

/// `mods` with each of `set` binding its value: in its place where it is, else at the end.
pub fn with_modifiers(mods: &str, set: &[(String, String)]) -> String {
    let mut out: Vec<String> = top_level(mods).into_iter().map(|(a, b)| mods[a..b].trim().to_string()).filter(|m| !m.is_empty()).collect();
    for (k, v) in set {
        let m = format!("{k} = {v}");
        match out.iter().position(|o| mod_parts(o).0 == k) {
            Some(i) => out[i] = m,
            None => out.push(m),
        }
    }
    out.join(", ")
}

/// A diagram compiled for training its learned controller `block` (an MLPController at its top
/// level): the block as its twin Internal.MLPTraining, whose weights are inputs of the model,
/// `learn__W1` .. `learn__B3`, so that a session takes each candidate's weights without the model
/// being compiled again. The model, and its other inputs at their start values.
pub fn compile_learning(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], block: &str, sizes: (usize, usize, usize)) -> Result<(rumoca::CompilationResult, Vec<(String, f64)>), String> {
    let mut items = items.to_vec();
    let Some(Item::Sym { sym, attrs, .. }) = items.iter_mut().find(|it| matches!(it, Item::Sym { attrs, .. } if attrs.get("InstName").is_some_and(|n| n == block))) else {
        return Err(format!("{block}: no component of that name at the diagram's top level"));
    };
    *sym = "Fabelica.Automation.Learned.Internal.MLPTraining".into();
    let shapes = weight_shapes(sizes.0, sizes.1, sizes.2);
    let given = attrs.get("Modifiers").cloned().unwrap_or_default();
    let kept: Vec<String> = top_level(&given).into_iter().map(|(a, b)| given[a..b].trim().to_string()).filter(|m| !m.is_empty() && !shapes.iter().any(|(w, _)| mod_parts(m).0 == *w)).collect();
    attrs.insert("Modifiers".into(), kept.join(", "));
    let extra = shapes.iter().map(|(w, dims)| {
        let d = if dims.is_empty() { String::new() } else { format!("[{}]", dims.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")) };
        (format!("input Real learn__{w}{d};"), format!("{block}.{w} = learn__{w};"))
    }).collect();
    let p = prepare_with(&items, dir, libs, false, &LinPlan { extra, ..Default::default() })?;
    // (a library's class opened as a copy runs as the library has it, not as these items)
    if p.library {
        return Err("a library's class, opened from its library, cannot be trained: save it as a diagram of its own (Save As) and train that".into());
    }
    // ponytail: a training's sessions run the model alone; its SPICE blocks' circuits, run by
    // ngspice beside a run, would stand still in them: refused, until a training co-simulates them
    if let Some((inst, b)) = p.placed.first() {
        let kind = match b.kind().0 {
            "MCU block" => "an MCU block",
            "FMU block" => "an FMU block",
            _ => "a SPICE block",
        };
        return Err(format!("{inst} is {kind}: a diagram with SPICE, MCU or FMU blocks cannot be trained yet (their circuits, chips and FMUs run beside a run, not in a training's runs)"));
    }
    // (nor a material flow: its workpieces, Rapier's, run beside a run too; its counts and barriers would stay 0)
    if let Some(f) = p.flows.first() {
        return Err(format!("{} is a part of a material flow: a diagram with one cannot be trained yet (its workpieces run beside a run, not in a training's runs)", f.inst));
    }
    let (src, model, roots) = p.compiled_with(p.prefix, libs);
    let c = rumoca::Compiler::new().model(&model).source_roots(&roots).compile_str(&src, &p.source()).map_err(|e| [format!("{e:#}")].into_iter().chain(p.broken).collect::<Vec<_>>().join("\n"))?;
    let others = signals(&items)?.into_iter().filter(|s| s.0.input).map(|s| (s.0.name, s.1)).collect();
    Ok((c, others))
}

/// A linearization asked for: where (a run's state, a snapshot: its values; none: the model's
/// start), whether the steady state is searched from there first, the open inputs it varies and
/// the variables it measures besides the diagram's analysis points.
#[derive(serde::Deserialize, Debug, Default, Clone)]
pub struct LinAsk {
    pub op: Option<Snapshot>,
    pub trim: bool,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

/// A linearization done: where, the model linearized (its inputs and outputs by what they are),
/// its analysis, how steady the point is (the largest |dx/dt| and whose), the snapshot's states it
/// did not take (their start values instead).
#[derive(Serialize, Debug)]
pub struct LinOut {
    pub label: String,
    pub t: f64,
    pub lin: crate::linear::Lin,
    pub analysis: crate::linear::Analysis,
    pub dx: f64,
    pub dx_state: String,
    pub unset: Vec<String>,
    /// the inputs' values at the point (an analysis point's: its signal's, what it adds to)
    pub u0: Vec<f64>,
    /// the outputs' values at the point
    pub y0: Vec<f64>,
    /// the states' values at the point, by name
    pub x0: Vec<(String, f64)>,
}

/// The diagram linearized at an operating point between its analysis points (an input
/// perturbation added to a signal, `to = from + u`; an output measured, `from`; a loop opened,
/// `to = u` fed with the signal's value there, `from` measured: its loop transfer L = -∂from/∂u,
/// its margins) and the inputs and outputs asked for. First with every loop closed: the point
/// (searched for its steady state, if asked) and its signals' values; then, a loop asked for, with
/// the loops opened there, fed with those values.
pub fn linearization(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], ask: &LinAsk) -> Result<LinOut, String> {
    let dead_in = |k: usize| format!("lin__dead{}", k + 1);
    let all = MoLib::for_dir(dir, libs);
    let scope0 = scope_of(&write(items)?);
    let signals_of = forceable(items, &all, &scope0);
    let open = open_inputs(items, &all, &scope0);
    // (the analysis points: in and loop an input each; out and loop their signal measured)
    let (mut points, mut loops, mut outs): (Vec<(usize, &'static str, String, String)>, Vec<usize>, Vec<(String, String)>) = (vec![], vec![], vec![]);
    for (k, it) in items.iter().enumerate() {
        let Item::Conn { a, b, ap, .. } = it else { continue };
        if ap.is_empty() {
            continue;
        }
        let (_, from, to, boolean) = signals_of.iter().find(|s| s.0 == k).ok_or_else(|| format!("the analysis point on {a} – {b}: no Real signal from an output to an input there"))?;
        if *boolean {
            return Err(format!("the analysis point on {a} – {b}: a Boolean signal is not linearized"));
        }
        match ap.as_str() {
            "in" => points.push((k, "in", from.clone(), to.clone())),
            "loop" => {
                loops.push(points.len());
                points.push((k, "loop", from.clone(), to.clone()));
                outs.push((format!("{from} (L)"), from.clone()));
            }
            "out" => outs.push((from.clone(), from.clone())),
            _ => {} // (a kind it does not know: none)
        }
    }
    outs.extend(ask.outputs.iter().map(|o| (o.clone(), o.clone())));
    if points.is_empty() && ask.inputs.is_empty() {
        return Err("no input to linearize from: an analysis point on a signal (u or L), or an open input added".into());
    }
    if outs.is_empty() {
        return Err("no output to linearize to: an analysis point on a signal (y or L), or a variable added".into());
    }
    let u_of = |k: usize| format!("lin__u{}", k + 1);
    // (an input asked for: an open one of a part, `v101.Position`, driven by an input of its own;
    // else the diagram's own input, as it is)
    if let Some((i, p, kind, _)) = open.iter().find(|(i, p, kind, _)| *kind != "Real" && ask.inputs.contains(&format!("{i}.{p}"))) {
        return Err(format!("{i}.{p}: {} {kind} input is not linearized", if *kind == "Integer" { "an" } else { "a" }));
    }
    let opens: Vec<(String, String)> = ask.inputs.iter().enumerate().filter(|(_, n)| open.iter().any(|(i, p, ..)| format!("{i}.{p}") == **n)).map(|(k, n)| (n.clone(), format!("lin__open{}", k + 1))).collect();
    let at = |n: &str| ask.op.as_ref().and_then(|s| s.values.iter().find(|v| v.0 == n)).map(|v| v.1);
    let preset = |n: &str| open.iter().find(|(i, p, ..)| format!("{i}.{p}") == n).and_then(|o| o.3.parse::<f64>().ok());
    let t = ask.op.as_ref().map_or_else(|| experiment3(&write(items).unwrap_or_default()).0, |s| s.t);
    let states: Vec<(String, f64)> = ask.op.as_ref().map(|s| s.values.clone()).unwrap_or_default();
    // (the diagram's own inputs, its coupling signals: as they were, else their start)
    let sigs = signals(items)?;
    let own_inputs: Vec<(String, f64)> = sigs.iter().filter(|s| s.0.input).map(|s| (s.0.name.clone(), at(&s.0.name).unwrap_or(s.1))).collect();
    // (with dead times to cut: the library's switch for it set in this compile's text)
    let compile = |plan: &LinPlan| -> Result<_, String> {
        let p = prepare_with(items, dir, libs, false, plan)?;
        let lib = if plan.cuts.is_empty() { p.prefix.to_string() } else { p.prefix.replacen("constant Boolean CutDeadTimes = false", "constant Boolean CutDeadTimes = true", 1) };
        let (src, model, roots) = p.compiled_with(&lib, libs);
        rumoca::Compiler::new().model(&model).source_roots(&roots).compile_str(&src, &p.source()).map(|c| c.dae).map_err(|e| [format!("{e:#}")].into_iter().chain(p.broken).collect::<Vec<_>>().join("\n"))
    };
    let opts = |inputs: &[(String, f64)]| rumoca_sim::SimOptions { t_start: t, t_end: t + 1.0, initial_inputs: inputs.to_vec(), solver_mode: rumoca_sim::SimSolverMode::RkLike, ..Default::default() };
    // (rumoca lists every valid name after an unknown one: hundreds; the Variables tree has them)
    let err = |e: rumoca_sim::SimulationDiagnosticError| { let e = e.to_string(); e.split("; valid names").next().unwrap_or(&e).to_string() };
    // the loops closed: every point an input perturbation, 0
    let mut closed = LinPlan { points: points.iter().enumerate().map(|(k, (i, _, f, to))| (*i, "in", f.clone(), to.clone(), u_of(k))).collect(), opens: opens.clone(), cuts: vec![], extra: vec![], plain: false };
    let mut u0: Vec<(String, f64)> = own_inputs.clone();
    u0.extend(points.iter().enumerate().map(|(k, _)| (u_of(k), 0.0)));
    u0.extend(opens.iter().map(|(n, u)| (u.clone(), at(n).or_else(|| preset(n)).unwrap_or(0.0))));
    let mut dae = compile(&closed)?;
    // (its dead times, wherever they stand, in a part of a part too: each cut open. A dead time
    // passes no small change on at once, a model linearized through one has no way from its input
    // to its output. What leaves it is an input of the linearization, what enters it an output,
    // its T read beside them; the linear analysis closes it again, as it is and as a Padé
    // approximant: linear::Cut. Found by the name every DeadTime has for what enters it.)
    let dead: Vec<String> = rumoca_sim::SimulationSession::new(&dae, opts(&u0)).map(|s| s.variable_names().iter().filter_map(|n| n.strip_suffix(".lin__z").map(str::to_string)).collect()).unwrap_or_default();
    if !dead.is_empty() {
        closed.cuts = dead.iter().enumerate().map(|(k, d)| (d.clone(), dead_in(k))).collect();
        // (what leaves a dead time at the point: as the run had it there, its Y; else what enters
        // it, found below)
        u0.extend(dead.iter().enumerate().map(|(k, d)| (dead_in(k), at(&format!("{d}.Y")).unwrap_or(0.0))));
        dae = compile(&closed)?;
    }
    let mut states = states;
    let from = match &ask.op {
        Some(s) => format!("t = {} s", num((s.t * 1000.0).round() / 1000.0)),
        None => "its start".to_string(),
    };
    let mut label = from.clone();
    let input_names = |plan: &LinPlan| -> Vec<String> {
        plan.points.iter().map(|p| p.4.clone()).chain(ask.inputs.iter().map(|n| opens.iter().find(|o| o.0 == *n).map_or(n.clone(), |o| o.1.clone()))).chain((0..dead.len()).map(dead_in)).collect()
    };
    // (the outputs: the ones asked for, then what enters each dead time)
    let out_names: Vec<String> = outs.iter().map(|o| o.1.clone()).chain(dead.iter().map(|d| format!("{d}.lin__z"))).collect();
    let no = outs.len();
    let req = |states: &[(String, f64)], inputs: &[(String, f64)], names: Vec<String>, outputs: &[String]| rumoca_sim::LinearizationRequest { t, states: states.to_vec(), lenient_states: true, inputs: inputs.to_vec(), input_names: names, output_names: outputs.to_vec() };
    // (the point: its outputs' values, and each analysis point's signal's, what its input adds to,
    // and each dead time's T: measured too, then taken off)
    let with_signals: Vec<String> = out_names.iter().cloned().chain(points.iter().map(|p| p.2.clone())).chain(dead.iter().map(|d| format!("{d}.T"))).collect();
    // (at rest, a dead time passes on what enters it: the point is found again with that, until
    // it stays; from a run's state without a steady state searched, its own Y stays)
    let mut point;
    let mut rounds = 0;
    loop {
        if ask.trim {
            let tr = rumoca_sim::trim_dae(&dae, &opts(&u0), &rumoca_sim::TrimRequest { t, states: states.clone(), lenient_states: true, inputs: u0.clone(), fixed_states: vec![] }).map_err(err)?;
            label = format!("steady state from {from} (|dx/dt| ≤ {})", num(tr.residual));
            states = tr.states;
        }
        point = rumoca_sim::linearize_dae(&dae, &opts(&u0), &req(&states, &u0, input_names(&closed), &with_signals)).map_err(err)?;
        rounds += 1;
        let mut moved = false;
        for (k, d) in dead.iter().enumerate() {
            let enters = point.output_values.get(no + k).copied().unwrap_or(0.0);
            if ask.trim || at(&format!("{d}.Y")).is_none() {
                if let Some(w) = u0.iter_mut().find(|v| v.0 == dead_in(k)) {
                    moved |= (w.1 - enters).abs() > 1e-9 * (1.0 + enters.abs());
                    w.1 = enters;
                }
            }
        }
        if !moved || rounds >= 5 {
            break;
        }
    }
    let mut signal_values = point.output_values.split_off(out_names.len());
    // (each dead time's T, in s: none below 0)
    let delays: Vec<(String, f64)> = dead.iter().cloned().zip(signal_values.split_off(points.len()).into_iter().map(|t| if t.is_finite() { t.max(0.0) } else { 0.0 })).collect();
    point.c.truncate(out_names.len());
    point.d.truncate(out_names.len());
    point.outputs.truncate(out_names.len());
    let (y0, u0_at): (Vec<f64>, Vec<f64>) = (point.output_values[..no].to_vec(), signal_values.into_iter().chain(point.input_values.iter().skip(points.len()).take(ask.inputs.len()).copied()).collect());
    // (a loop asked for: opened there, fed with its signal's value at the point)
    let lin = if loops.is_empty() {
        point.clone()
    } else {
        let opened = LinPlan { points: points.iter().enumerate().map(|(k, (i, kind, f, to))| (*i, *kind, f.clone(), to.clone(), u_of(k))).collect(), opens: opens.clone(), cuts: closed.cuts.clone(), extra: vec![], plain: false };
        let mut u1 = u0.clone();
        for &k in &loops {
            let y = outs.iter().position(|o| o.1 == points[k].2).map(|j| point.output_values[j]).unwrap_or(0.0);
            if let Some(v) = u1.iter_mut().find(|v| v.0 == u_of(k)) {
                v.1 = y;
            }
        }
        let dae = compile(&opened)?;
        rumoca_sim::linearize_dae(&dae, &opts(&u1), &req(&states, &u1, input_names(&opened), &out_names)).map_err(err)?
    };
    // (what the inputs are: an analysis point's connection, an open input by its name)
    let in_labels: Vec<String> = points.iter().map(|(_, kind, f, to)| if *kind == "loop" { format!("{f} → {to} (L)") } else { format!("{f} → {to}") }).chain(ask.inputs.iter().cloned()).collect();
    // (as linearized, its dead times open: their inputs and outputs after its own)
    let plant = crate::linear::Lin { a: lin.a.clone(), b: lin.b.clone(), c: lin.c.clone(), d: lin.d.clone(), states: lin.states.clone(), inputs: in_labels.into_iter().chain(dead.iter().cloned()).collect(), outputs: outs.iter().map(|o| o.0.clone()).chain(dead.iter().cloned()).collect() };
    let loop_pairs: Vec<(usize, usize, f64)> = loops.iter().filter_map(|&k| outs.iter().position(|o| o.0 == format!("{} (L)", points[k].2)).map(|o| (k, o, -1.0))).collect();
    // (closed again over its dead times: the model shown, and its analysis with them as they are)
    let (l, analysis) = crate::linear::Cut { plant: &plant, delays: &delays }.analyze(&loop_pairs);
    let (dx, dx_state) = point.state_derivatives.iter().zip(&point.states).fold((0.0f64, String::new()), |b, (d, n)| if d.abs() > b.0 { (d.abs(), n.clone()) } else { b });
    let unset = if ask.op.is_some() && !ask.trim { point.states.iter().filter(|s| !point.states_set.contains(s)).cloned().collect() } else { vec![] };
    let x0 = lin.states.iter().cloned().zip(lin.state_values.iter().copied()).collect();
    Ok(LinOut { label, t, lin: l, analysis, dx, dx_state, unset, u0: u0_at, y0, x0 })
}
