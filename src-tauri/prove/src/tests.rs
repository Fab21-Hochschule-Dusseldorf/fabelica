use crate::model::{Eqn, Kind};
use crate::{causal, model, point, tape};
use serde_json::Value;
use std::collections::HashMap;

/// Fixtures of a model's DAE (`<name>.ctx.json`, rumoca's template form: `rumoca compile M.mo -m M
/// --source-root … --target dump.jinja --phase dae`, dump.jinja `{{ dae | tojson }}`, the model's
/// text from `fabelica --mo-text M.mo --unforced`) and a run's values at one time (`<name>.sim.json`:
/// `{"time": t, "values": {name: value}}`, from `fabelica --mo-run M.mo --at t NAME…`), in the
/// directory PROVE_FIXTURES names; skipped without it. fabelica's own tests prove the examples whole
/// (modelica::prove).
fn fixture(name: &str) -> Option<(Value, HashMap<String, f64>, f64)> {
    let dir = std::env::var("PROVE_FIXTURES").ok()?;
    let ctx: Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/{name}.ctx.json")).ok()?).ok()?;
    let sim: Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/{name}.sim.json")).ok()?).ok()?;
    let t = sim["time"].as_f64()?;
    let vals = sim["values"].as_object()?.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect();
    Some((ctx, vals, t))
}

/// The instant solved from a run's states, pre values and inputs gives the run's every other value.
fn instant_agrees_with_the_run(name: &str) {
    let Some((ctx, sim, t)) = fixture(name) else {
        eprintln!("PROVE_FIXTURES not set: {name} skipped");
        return;
    };
    let mut m = model::build(&ctx).unwrap();
    let p = causal::program(&mut m).unwrap();
    let tp = tape::tape(&m, &p);
    let loops: Vec<String> = p.steps.iter().filter_map(|s| match s {
        causal::Step::Loop(l) => Some(format!("{}+{}", l.tears.len(), l.modes.len())),
        _ => None,
    }).collect();
    eprintln!("{name}: {} variables, {} equations, {} steps, loops (torn+modes) {:?}", m.vars.len(), m.eqs.len(), p.steps.len(), loops);
    let mut full = vec![0.0; m.vars.len()];
    for (i, v) in m.vars.iter().enumerate() {
        let base = v.name.strip_prefix("pre(").and_then(|s| s.strip_suffix(')')).unwrap_or(&v.name);
        full[i] = match v.kind {
            Kind::Time => t,
            _ => sim.get(base).copied().unwrap_or(0.0),
        };
    }
    let mut vals = full.clone();
    // a condition's pre value: the condition at the run's values
    for e in &m.eqs {
        if let Eqn::Def { var, value } = e {
            if m.vars[*var as usize].name.starts_with("$cond") {
                let pre = m.find(&format!("pre({})", m.vars[*var as usize].name), Kind::Pre).unwrap();
                vals[pre as usize] = point::eval_node(&m, *value, &full);
            }
        }
    }
    point::solve(&m, &tp, &mut vals).unwrap();
    let mut worst = (0.0, String::new());
    for (i, v) in m.vars.iter().enumerate() {
        if v.kind != Kind::Unknown {
            continue;
        }
        let Some(&s) = sim.get(&v.name) else { continue };
        let err = (vals[i] - s).abs() / (1.0 + s.abs());
        if err > worst.0 {
            worst = (err, format!("{}: {} here, {} in the run", v.name, vals[i], s));
        }
    }
    eprintln!("{name}: worst {:e} {}", worst.0, worst.1);
    assert!(worst.0 < 1e-6, "{}", worst.1);
}

/// The run's values at its time (states, pre values, inputs, a guess of the rest) and the conditions' pre values.
fn start(m: &model::Model, sim: &HashMap<String, f64>, t: f64) -> Vec<f64> {
    let mut full = vec![0.0; m.vars.len()];
    for (i, v) in m.vars.iter().enumerate() {
        let base = v.name.strip_prefix("pre(").and_then(|s| s.strip_suffix(')')).unwrap_or(&v.name);
        full[i] = match v.kind {
            Kind::Time => t,
            _ => sim.get(base).copied().unwrap_or(0.0),
        };
    }
    let mut vals = full.clone();
    for e in &m.eqs {
        if let Eqn::Def { var, value } = e {
            if m.vars[*var as usize].name.starts_with("$cond") {
                let pre = m.find(&format!("pre({})", m.vars[*var as usize].name), Kind::Pre).unwrap();
                vals[pre as usize] = point::eval_node(m, *value, &full);
            }
        }
    }
    vals
}

/// The instant enclosed over a box of states holds the instant solved at points of the box.
fn enclosure_holds_points(name: &str, rel: f64) {
    use crate::affine::{Aff, Tri, Val};
    use crate::enclose;
    let Some((ctx, sim, t)) = fixture(name) else {
        eprintln!("PROVE_FIXTURES not set: {name} skipped");
        return;
    };
    let mut m = model::build(&ctx).unwrap();
    let p = causal::program(&mut m).unwrap();
    let tp = tape::tape(&m, &p);
    let base = start(&m, &sim, t);
    let mut syms = enclose::Syms::default();
    let mut vals: Vec<Val> = Vec::new();
    let mut radius = vec![0.0; m.vars.len()];
    for (i, v) in m.vars.iter().enumerate() {
        vals.push(match v.kind {
            Kind::State => {
                radius[i] = rel * base[i].abs().max(1e-3);
                Val::A(Aff::sym(base[i], syms.fresh(), radius[i]))
            }
            Kind::Pre if v.boolean => Val::B(if base[i] != 0.0 { Tri::T } else { Tri::F }),
            _ => Val::A(Aff::konst(base[i])),
        });
    }
    let mut guess = base.clone();
    let mut w = enclose::Work::new(&m);
    let issues = enclose::instant(&m, &tp, &mut vals, &mut guess, &mut syms, &mut w, &[]).unwrap();
    eprintln!("{name}: {} symbols, undecided {:?}", syms.next, issues.len());
    let mut seed: u64 = 12345;
    let mut rnd = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    };
    let mut widest = (0.0, String::new());
    for _ in 0..200 {
        let mut pv = base.clone();
        for (i, v) in m.vars.iter().enumerate() {
            if v.kind == Kind::State {
                pv[i] += radius[i] * rnd();
            }
        }
        point::solve(&m, &tp, &mut pv).unwrap();
        for (i, v) in m.vars.iter().enumerate() {
            if v.kind != Kind::Unknown || v.boolean {
                continue;
            }
            let a = vals[i].aff();
            assert!(a.lo() <= pv[i] && pv[i] <= a.hi(), "{}: {} outside [{}, {}]", v.name, pv[i], a.lo(), a.hi());
            let wdt = (a.hi() - a.lo()) / (1.0 + pv[i].abs());
            if wdt > widest.0 {
                widest = (wdt, v.name.clone());
            }
        }
    }
    eprintln!("{name}: widest relative enclosure {:e} ({})", widest.0, widest.1);
}

#[test]
fn level_control_enclosure() {
    enclosure_holds_points("lcr", 1e-3);
}

#[test]
fn level_control_enclosure_after_the_step() {
    enclosure_holds_points("lcr600", 1e-6);
}

#[test]
fn heater_enclosure() {
    enclosure_holds_points("ht", 1e-3);
}

#[test]
fn level_control_instant() {
    instant_agrees_with_the_run("lcr");
}

#[test]
fn heater_instant() {
    instant_agrees_with_the_run("ht");
}

fn in_range(m: &model::Model, inst: &str) -> crate::reach::Req {
    let p = |n: &str, d: f64| m.params.get(&format!("{inst}.{n}")).copied().unwrap_or(d);
    crate::reach::Req::InRange {
        name: inst.to_string(),
        u: m.find(&format!("{inst}.U"), Kind::Unknown).unwrap(),
        active: m.find(&format!("{inst}.Active"), Kind::Unknown),
        min: p("Min", f64::NEG_INFINITY),
        max: p("Max", f64::INFINITY),
        from: p("From", 0.0),
    }
}

/// LevelControlRequirements over its run: noOverflow (level ≤ 1.9 m), first as the run is given, then
/// with its outlet valve anywhere between 40 and 60 % at every instant.
#[test]
fn level_control_reach() {
    use crate::reach;
    let Some((ctx, sim, t)) = fixture("lcr0") else {
        eprintln!("PROVE_FIXTURES not set: lcr0 skipped");
        return;
    };
    let mut m = model::build(&ctx).unwrap();
    let p = causal::program(&mut m).unwrap();
    let tp = tape::tape(&m, &p);
    let start = start(&m, &sim, t);
    let req = in_range(&m, "noOverflow");
    eprintln!("{req:?}");
    let opt = reach::Options { t0: 0.0, t1: 1800.0, h: 0.5, max_split: 6, symbols: std::env::var("PROVE_SYMS").ok().and_then(|x| x.parse().ok()).unwrap_or(24), max_pieces: 64, trace: std::env::var("PROVE_TRACE").is_ok() };
    let v102 = m.find("V102_Y", Kind::Input).unwrap();
    let cases: Vec<(&str, Vec<(u32, f64, f64)>, Vec<(u32, f64, f64)>)> = vec![("as given", vec![], vec![]), ("outlet 40..60 % constant", vec![], vec![(v102, 40.0, 60.0)]), ("outlet 40..60 % varying", vec![(v102, 40.0, 60.0)], vec![])];
    let pick = std::env::var("PROVE_CASE").ok().and_then(|x| x.parse::<usize>().ok());
    for (ci, (label, ranges, constant)) in cases.into_iter().enumerate() {
        if pick.is_some_and(|p| p != ci) {
            continue;
        }
        let clock = std::time::Instant::now();
        let r = reach::prove(&reach::Problem { m: &m, tape: &tp, start: start.clone(), ranges, constant, free: vec![], reqs: vec![req.clone()], assume: vec![] }, &opt);
        eprintln!("{label}: {:.1} s, {} steps, at most {} pieces, stopped {:?}", clock.elapsed().as_secs_f64(), r.steps, r.most_pieces, r.stopped);
        for v in &r.verdicts {
            eprintln!("  {} proven {} {:?} {}", v.name, v.proven, v.at, v.detail);
        }
        for s in &r.states {
            eprintln!("  {} in [{}, {}]", s.0, s.1, s.2);
        }
    }
}



fn always(m: &model::Model, inst: &str) -> crate::reach::Req {
    crate::reach::Req::Always {
        name: inst.to_string(),
        cond: m.find(&format!("{inst}.Condition"), Kind::Unknown).unwrap(),
        active: m.find(&format!("{inst}.Active"), Kind::Unknown),
        from: m.params.get(&format!("{inst}.From")).copied().unwrap_or(0.0),
    }
}

/// HeaterTrip2oo3 over its run: notScalding and noSingleTrip as given, with the operator's switches
/// free at every instant, and so with one temperature switch failed high.
#[test]
fn heater_reach() {
    use crate::reach;
    let Some((ctx, sim, t)) = fixture("ht0") else {
        eprintln!("PROVE_FIXTURES not set: ht0 skipped");
        return;
    };
    let pick = std::env::var("PROVE_CASE").ok().and_then(|x| x.parse::<usize>().ok());
    let cases: Vec<(&str, Vec<(&str, f64)>, bool)> = vec![
        ("as given", vec![], false),
        ("switches free", vec![], true),
        ("switches free, tsh715b failed high", vec![("tsh715b.UpperLimit", 200.0)], true),
        ("switches free, tsh715b and c failed high", vec![("tsh715b.UpperLimit", 200.0), ("tsh715c.UpperLimit", 200.0)], true),
    ];
    for (ci, (label, faults, free)) in cases.into_iter().enumerate() {
        if pick.is_some_and(|p| p != ci) {
            continue;
        }
        let ov: HashMap<String, f64> = faults.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        let mut m = model::build_with(&ctx, &ov).unwrap();
        let p = causal::program(&mut m).unwrap();
        let tp = tape::tape(&m, &p);
        let start = start(&m, &sim, t);
        let reqs = vec![in_range(&m, "notScalding"), always(&m, "noSingleTrip")];
        let freev = if free { vec![m.find("H715_ON", Kind::Input).unwrap(), m.find("H715_ACK", Kind::Input).unwrap()] } else { vec![] };
        let opt = reach::Options { t0: 0.0, t1: std::env::var("PROVE_T1").ok().and_then(|x| x.parse().ok()).unwrap_or(600.0), h: 0.5, max_split: std::env::var("PROVE_SPLIT").ok().and_then(|x| x.parse().ok()).unwrap_or(6), symbols: 24, max_pieces: 256, trace: std::env::var("PROVE_TRACE").is_ok() };
        let clock = std::time::Instant::now();
        let r = reach::prove(&reach::Problem { m: &m, tape: &tp, start, ranges: vec![], constant: vec![], free: freev, reqs, assume: vec![] }, &opt);
        eprintln!("{label}: {:.1} s, {} steps, at most {} pieces, stopped {:?}", clock.elapsed().as_secs_f64(), r.steps, r.most_pieces, r.stopped);
        for v in &r.verdicts {
            eprintln!("  {} proven {} {:?} {}", v.name, v.proven, v.at, v.detail);
        }
        for s in &r.states {
            eprintln!("  {} in [{}, {}]", s.0, s.1, s.2);
        }
    }
}
