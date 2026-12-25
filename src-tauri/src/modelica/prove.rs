//! Proofs of a diagram's requirements over its run (`--mo-prove`): its DAE as rumoca translates it,
//! the run sampled at its Interval as one step after another (explicit Euler stopped at a switch of
//! the derivatives, loops solved as the simulator solves them), every state the run can reach with its inputs free in the ranges asked
//! enclosed step by step, its requirements checked at every step against the enclosure (a Within's
//! and a Settles' monitor carried along with each piece of it; fabelica-prove). Proven: no state of the sampled run leaves them; not proven: the
//! enclosure reaches outside (a violation, or an enclosure too wide), where and how far said.

use super::requirements::ReqKind;
use super::*;
use fabelica_prove::model::Kind;
use fabelica_prove::reach;

/// What a proof is asked for beyond the run as given.
#[derive(Default, Clone, Debug)]
pub struct ProveAsk {
    /// real inputs free at every step between lo and hi
    pub ranges: Vec<(String, f64, f64)>,
    /// real inputs constant through the run, anywhere between lo and hi
    pub constant: Vec<(String, f64, f64)>,
    /// Boolean inputs free at every step
    pub free: Vec<String>,
    /// parameters given other values (a fault: a switch's limit out of reach)
    pub params: Vec<(String, f64)>,
    /// the end of the time proven (the experiment's StopTime by default)
    pub until: Option<f64>,
    /// by induction: for all time, from the start and one step (super::induct)
    pub induct: bool,
}

/// `NAME=LO..HI`
pub fn parse_range(s: &str) -> Result<(String, f64, f64), String> {
    let (n, r) = s.split_once('=').ok_or_else(|| format!("{s}: NAME=LO..HI"))?;
    let (lo, hi) = r.split_once("..").ok_or_else(|| format!("{s}: NAME=LO..HI"))?;
    let (lo, hi): (f64, f64) = (lo.trim().parse().map_err(|_| format!("{s}: LO not a number"))?, hi.trim().parse().map_err(|_| format!("{s}: HI not a number"))?);
    if !(lo <= hi) {
        return Err(format!("{s}: LO above HI"));
    }
    Ok((n.trim().to_string(), lo, hi))
}

pub fn prove_json(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], ask: &ProveAsk) -> Result<(serde_json::Value, bool), String> {
    let clock = std::time::Instant::now();
    let text = write(items)?;
    let (t0, stop, h) = experiment3(&text);
    let t1 = ask.until.unwrap_or(stop);
    if !(t1 > t0) {
        return Err(format!("--until {t1}: not after the run's start ({t0} s)"));
    }
    // the DAE as a run compiles it (its switches that force signals by hand inputs kept off: the
    // run its start comes from has the same names; its requirement blocks found as a run's)
    let p = prepare(items, dir, libs, true)?;
    let (src, model, roots) = p.compiled_with(&p.prefix, libs);
    let dae = rumoca::Compiler::new()
        .model(&model)
        .source_roots(&roots)
        .compile_str(&src, &p.source())
        .map(|c| c.dae)
        .map_err(|e| [format!("{e:#}")].into_iter().chain(p.broken.clone()).collect::<Vec<_>>().join("\n"))?;
    let ctx = rumoca_phase_codegen::dae_template_json(&dae).map_err(|e| e.to_string())?;
    let overrides: std::collections::HashMap<String, f64> = ask.params.iter().cloned().collect();
    let mut m = fabelica_prove::model::build_with(&ctx, &overrides)?;
    let prog = fabelica_prove::causal::program(&mut m)?;
    let tape = fabelica_prove::tape::tape(&m, &prog);
    // where it starts: the run's values at its start, with the same parameters
    let given = Given { params: ask.params.clone(), times: vec![t0], ..Given::default() };
    let (id, _, _, stopped) = run_to_end_given(items, dir, libs, &given)?;
    if let Some(e) = stopped {
        return Err(format!("its run, for where the proof starts, stopped: {e}"));
    }
    let at_start = |name: &str| -> Option<f64> {
        match trace(name, id, None) {
            Some(Ok((_, v))) => v.first().copied(),
            _ => None,
        }
    };
    let mut start = vec![0.0; m.vars.len()];
    for (i, v) in m.vars.iter().enumerate() {
        let base = v.name.strip_prefix("pre(").and_then(|s| s.strip_suffix(')')).unwrap_or(&v.name);
        start[i] = match v.kind {
            Kind::Time => t0,
            _ if base.starts_with("$cond") => 0.0,
            _ => at_start(base).unwrap_or(0.0),
        };
    }
    // a condition's pre value: the condition at the start's values
    let full = start.clone();
    for e in &m.eqs {
        if let fabelica_prove::model::Eqn::Def { var, value } = e {
            let name = &m.vars[*var as usize].name;
            if name.starts_with("$cond") {
                if let Some(pre) = m.find(&format!("pre({name})"), Kind::Pre) {
                    start[pre as usize] = fabelica_prove::point::eval_node(&m, *value, &full);
                }
            }
        }
    }
    let input = |name: &str| m.find(name, Kind::Input).ok_or_else(|| format!("{name}: no input of the diagram's (an open input, a connector at its boundary)"));
    let ranges = ask.ranges.iter().map(|(n, lo, hi)| Ok((input(n)?, *lo, *hi))).collect::<Result<Vec<_>, String>>()?;
    let constant = ask.constant.iter().map(|(n, lo, hi)| Ok((input(n)?, *lo, *hi))).collect::<Result<Vec<_>, String>>()?;
    let free = ask.free.iter().map(|n| input(n)).collect::<Result<Vec<_>, String>>()?;
    for &f in &free {
        if !m.vars[f as usize].boolean {
            return Err(format!("--free {}: a Real input (--range NAME=LO..HI)", m.vars[f as usize].name));
        }
    }
    // its requirements, each by the variables it reads
    let mut reqs = vec![];
    let mut out_reqs = vec![];
    for r in &p.reqs {
        let param = |n: &str, d: f64| m.params.get(&format!("{}.{n}", r.inst)).copied().unwrap_or(d);
        let var = |n: &str| m.find(&format!("{}.{n}", r.inst), Kind::Unknown).or_else(|| m.find(&format!("{}.{n}", r.inst), Kind::Input));
        let name = r.inst.clone();
        let req = match r.kind {
            ReqKind::InRange => var("U").map(|u| reach::Req::InRange { name, u, active: var("Active"), min: param("Min", f64::NEG_INFINITY), max: param("Max", f64::INFINITY), from: param("From", t0) }),
            ReqKind::Always => var("Condition").map(|cond| reach::Req::Always { name, cond, active: var("Active"), from: param("From", t0) }),
            ReqKind::Within => var("Trigger").zip(var("Response")).map(|(trigger, response)| reach::Req::Within { name, trigger, response, time: param("Time", 1.0) }),
            ReqKind::Settles => match (var("Trigger"), var("U"), var("Reference")) {
                (Some(trigger), Some(u), Some(reference)) => Some(reach::Req::Settles { name, trigger, u, reference, tol: param("Tolerance", 0.01), time: param("Time", 10.0) }),
                _ => None,
            },
        };
        match req {
            Some(q) => reqs.push(q),
            None => out_reqs.push(serde_json::json!({ "inst": r.inst, "text": r.text, "verdict": "not supported", "detail": "a value it reads not a variable of the translated model's (a constant: given in its parameters' place)" })),
        }
    }
    if reqs.is_empty() && out_reqs.is_empty() {
        return Err("the diagram has no requirement blocks (Fabelica.Automation.Requirements) to prove".into());
    }
    if ask.induct {
        let inputs = super::induct::Inputs { free: free.clone(), ranges: ranges.clone(), constant: constant.clone() };
        let steps = (((stop - t0) / h).round() as usize).max(100) * 4;
        let r = super::induct::prove(&m, &tape, &start, &inputs, &reqs, t0, h, steps)?;
        let mut all = !r.verdicts.is_empty();
        let mut listed = vec![];
        for v in &r.verdicts {
            let text = p.reqs.iter().find(|q| q.inst == v.name).map(|q| q.text.clone()).unwrap_or_default();
            all &= v.proven;
            listed.push(if v.proven { serde_json::json!({ "inst": v.name, "text": text, "verdict": "proven" }) } else { serde_json::json!({ "inst": v.name, "text": text, "verdict": "not proven", "detail": v.detail }) });
        }
        listed.extend(out_reqs);
        return Ok((
            serde_json::json!({
                "requirements": listed,
                "by": "induction",
                "from": t0,
                "step": h,
                "invariants": r.invariants,
                "candidates": r.candidates,
                "samples": r.samples,
                "rounds": r.rounds,
                "seconds": clock.elapsed().as_secs_f64(),
            }),
            all,
        ));
    }
    let opt = reach::Options { t0, t1, h, max_split: 6, symbols: 24, max_pieces: 256, trace: false };
    let r = reach::prove(&reach::Problem { m: &m, tape: &tape, start, ranges, constant, free, reqs }, &opt);
    // (one it cannot read listed, not counted; none to prove at all fails it)
    let mut all = !r.verdicts.is_empty();
    let mut listed = vec![];
    for v in &r.verdicts {
        let text = p.reqs.iter().find(|q| q.inst == v.name).map(|q| q.text.clone()).unwrap_or_default();
        all &= v.proven;
        listed.push(if v.proven {
            serde_json::json!({ "inst": v.name, "text": text, "verdict": "proven" })
        } else {
            serde_json::json!({ "inst": v.name, "text": text, "verdict": if v.violated { "violated" } else { "not proven" }, "at": v.at, "detail": v.detail })
        });
    }
    listed.extend(out_reqs);
    let states: Vec<serde_json::Value> = r.states.iter().map(|(n, lo, hi)| serde_json::json!({ "name": n, "min": lo, "max": hi })).collect();
    Ok((
        serde_json::json!({
            "requirements": listed,
            "from": t0,
            "until": t1,
            "step": h,
            "steps": r.steps,
            "pieces": r.most_pieces,
            "stopped": r.stopped.as_ref().map(|(t, why)| serde_json::json!({ "at": t, "why": why })),
            "states": states,
            "seconds": clock.elapsed().as_secs_f64(),
        }),
        all,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proved(name: &str, ask: &ProveAsk) -> Vec<(String, String, Option<f64>)> {
        proved_text(EXAMPLES.iter().find(|e| e.0 == name).unwrap().1, ask)
    }

    fn proved_text(text: &str, ask: &ProveAsk) -> Vec<(String, String, Option<f64>)> {
        let (v, _) = prove_json(&load(text), None, &[], ask).unwrap_or_else(|e| panic!("{e}"));
        assert!(v["stopped"].is_null(), "{}", v["stopped"]);
        v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap().to_string(), r["verdict"].as_str().unwrap().to_string(), r["at"].as_f64())).collect()
    }

    /// The examples' requirements proven over their runs as given (the violations the runs find,
    /// at their steps), and the heater's with its operator's switches free for two minutes.
    #[test]
    fn the_examples_requirements_are_proven() {
        let s = |x: &str| x.to_string();
        let lc = proved("LevelControlRequirements", &ProveAsk::default());
        assert_eq!(lc, [(s("noOverflow"), s("proven"), None), (s("settled"), s("violated"), Some(900.0)), (s("reserve"), s("violated"), Some(600.0))]);
        let pump = proved("PumpDryRunProtection", &ProveAsk::default());
        assert_eq!(pump, [(s("tripsInTime"), s("proven"), None), (s("neverDry"), s("proven"), None)]);
        let all = |names: &[&str]| names.iter().map(|n| (s(n), s("proven"), None)).collect::<Vec<_>>();
        assert_eq!(proved("BinLoading", &ProveAsk::default()), all(&["feederAtSpeed", "emergencyStop", "fullStopsFeeder", "noJam", "noSpill", "emptyAfterStop"]));
        let free = ProveAsk { free: vec![s("H715_ON"), s("H715_ACK")], until: Some(120.0), ..ProveAsk::default() };
        assert_eq!(proved("HeaterTrip2oo3", &free), all(&["notScalding", "heatsUp", "tripsInTime", "noSingleTrip"]));
        // (two switches failed high: the trip never comes; the water too hot, proven at its step)
        let failed = ProveAsk { params: vec![(s("tsh715b.UpperLimit"), 200.0), (s("tsh715c.UpperLimit"), 200.0)], until: Some(300.0), ..ProveAsk::default() };
        let ht = proved("HeaterTrip2oo3", &failed);
        assert_eq!(ht[0].1, "violated");
        assert!((ht[0].2.unwrap() - 282.5).abs() <= 0.5, "{:?}", ht[0]);
        assert_eq!(ht[1..], all(&["heatsUp", "tripsInTime", "noSingleTrip"])[..]);
    }

    /// BinLoading by induction, all five buttons free at every step: its requirements on the control and
    /// on the plant proven for all time (the invariants: the feeder at most 1.014 times the belt's
    /// speed, the chute 2.1 kg, a stretch 10.5 kg, the material on its way and in the bin conserved);
    /// its Within left to the forward proof.
    #[test]
    fn the_bin_loading_is_proven_by_induction() {
        let text = EXAMPLES.iter().find(|e| e.0 == "BinLoading").unwrap().1;
        let ask = ProveAsk { free: ["ES300", "SF301_START", "SF301_STOP", "BC302_START", "BC302_STOP"].map(String::from).to_vec(), induct: true, ..ProveAsk::default() };
        let (v, all) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let verdicts: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert_eq!(verdicts, [("feederAtSpeed", "proven"), ("emergencyStop", "proven"), ("fullStopsFeeder", "proven"), ("noJam", "proven"), ("noSpill", "proven"), ("emptyAfterStop", "not proven")]);
        assert!(!all);
        assert!(v["invariants"].as_array().unwrap().iter().any(|i| i.as_str() == Some("bc302.Chute <= 2.1")), "{}", v["invariants"]);
    }

    /// A drive's ramp, its command free at every step: stopped at its end within the step, it stays
    /// between standstill and full speed (one explicit Euler step of 0.5 s at 100 %/s overshoots
    /// either end by up to 50 %).
    #[test]
    fn a_ramp_stops_at_its_end_within_a_step() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model RampProof\n  Fabelica.Automation.Drives.PumpDrive drive{PL};\n  Fabelica.Interfaces.BooleanInput RUN(start = true){PL};\n  Fabelica.Automation.Requirements.InRange speed(Min = 0, Max = 100){PL};\nequation\n  connect(RUN, drive.Run);\n  connect(drive.Y, speed.U);\n  annotation(experiment(StopTime = 20, Interval = 0.5));\nend RampProof;\n");
        let free = ProveAsk { free: vec!["RUN".into()], ..ProveAsk::default() };
        assert_eq!(proved_text(&text, &free), [("speed".to_string(), "proven".to_string(), None)]);
    }
}
