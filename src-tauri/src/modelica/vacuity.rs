//! Requirements met trivially, and a PLC that does nothing (`--mo-prove`, after the proof). Each proven
//! requirement's premises, an Always' Active, a Within's or a Settles' Trigger, and each alternative of an
//! Always' Condition (`not press.Down or HAND_L and HAND_R`: HAND_L and HAND_R matters only where press.Down
//! is true), looked for in point runs with the inputs free; one no run reaches, proven never to come, as the
//! proof was (over the run, or for all time): the requirement holds, but it never asks anything there.
//! Then the requirements judged with every signal from the control's blocks into the plant held at 0, a PLC
//! that does nothing: one of them it violates rejects it; none, and the requirements do not ask the plant
//! to do anything. On a model of its own, the proof's with a variable for each probe after its own, the
//! proof's verdicts not touched by it.
// ponytail: the do-nothing PLC judged by point runs only (a proof of it on request, if ever needed); one
// mutant, more (a guard stuck, a timer at 0) when this one has shown its worth

use super::falsify::{self, Cex};
use super::induct::Inputs;
use super::requirements::{trivially, ReqPart};
use super::*;
use fabelica_prove::model::{Bin, Eqn, Kind, Model, Node, Un, N};
use fabelica_prove::reach::{self, Req};

/// What the pass reads of the proof.
pub(super) struct Pass<'a> {
    pub ctx: &'a serde_json::Value,
    pub overrides: &'a std::collections::HashMap<String, f64>,
    /// the proof's model (its variables those of the pass's, the probes' after them)
    pub m: &'a Model,
    pub parts: &'a [ReqPart],
    pub reqs: &'a [Req],
    /// by requirement: proven
    pub proven: &'a [bool],
    pub start: &'a [f64],
    pub inputs: &'a Inputs,
    pub t0: f64,
    pub t1: f64,
    pub h: f64,
    /// the point runs' steps
    pub steps: usize,
    /// a probe no run reaches proven by induction from the start, these among the guesses; none: over the run
    pub induct: Option<&'a [String]>,
    /// the control's signals into the plant (`press.Down`), held at 0 for a PLC that does nothing
    pub commands: &'a [String],
}

/// A premise of a requirement's: true never, the requirement trivially met.
struct Probe {
    inst: String,
    /// what it says where it never comes
    says: String,
    req: Req,
}

/// The signals from the control's blocks (Fabelica.Automation's, Modelica.Blocks' but its sources) into
/// the plant's parts (any other but the diagram's connectors), by their ends at the plant (`press.Down`).
pub(super) fn commands(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Vec<String> {
    let Ok(text) = write(items) else { return vec![] };
    let scope = scope_of(text.trim_start_matches('\u{feff}'));
    let lib = MoLib::for_dir(dir, libs);
    let class = |inst: &str| {
        items.iter().find_map(|it| match it {
            Item::Sym { sym, attrs, .. } if attrs.get("InstName").map(String::as_str) == Some(inst) => lib.resolve(&scope, sym),
            _ => None,
        })
    };
    let control = |c: &str| c.starts_with("Fabelica.Automation.") && !c.starts_with("Fabelica.Automation.Requirements.") || c.starts_with("Modelica.Blocks.") && !c.starts_with("Modelica.Blocks.Sources.");
    let plant = |c: &str| !c.starts_with("Fabelica.Automation.") && !c.starts_with("Fabelica.Interfaces.") && !c.starts_with("Modelica.Blocks.");
    let mut out: Vec<String> = super::prepare::forceable(items, &lib, &scope)
        .into_iter()
        .filter_map(|(_, from, to, _)| {
            let (f, t) = (from.split_once('.')?.0, to.split_once('.')?.0);
            (control(&class(f)?) && plant(&class(t)?)).then_some(to)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The run's input changes, as a counterexample's are said.
fn changes(m: &Model, c: &Cex, t0: f64, h: f64) -> serde_json::Value {
    c.changes
        .iter()
        .map(|ch| {
            let v = &m.vars[ch.u as usize];
            serde_json::json!({ "at": t0 + ch.k as f64 * h, "input": v.name, "value": if v.boolean { serde_json::json!(ch.v != 0.0) } else { serde_json::json!(ch.v) } })
        })
        .collect()
}

/// What a variable is defined as, by its equation (`x = e`, either side).
fn def_of(m: &Model, x: u32) -> Option<N> {
    m.eqs.iter().find_map(|e| match *e {
        Eqn::Def { var, value } if var == x => Some(value),
        Eqn::Res { lhs, rhs } => [(lhs, rhs), (rhs, lhs)].into_iter().find_map(|(a, b)| (m.node(a) == Node::Var(x)).then_some(b)),
        _ => None,
    })
}

/// A value without its switch for hand forcing (`if force__x then … else e`: e).
fn unforced(m: &Model, n: N) -> N {
    match m.node(n) {
        Node::Ite(c, _, e) if matches!(m.node(c), Node::Var(v) if m.vars[v as usize].kind == Kind::Input && m.vars[v as usize].name.starts_with("force__")) => unforced(m, e),
        _ => n,
    }
}

/// An expression's alternatives as the model has them: its `or`s, a `not (a and b)`'s `not a`, `not b`
/// (the text's [`alternatives`](super::requirements::alternatives), `implies` inlined); rumoca's `a or b` is
/// `if a then true else b`, its `a and b` `if a then b else false`; a value's switch for hand forcing
/// (`if force__x then … else e`) e's.
fn split(m: &mut Model, n: N) -> Vec<N> {
    let is = |m: &Model, n: N, b: bool| m.node(n) == Node::Bool(b);
    fn ands(m: &Model, n: N) -> Vec<N> {
        match m.node(n) {
            Node::Bin(Bin::And, a, b) => [ands(m, a), ands(m, b)].concat(),
            Node::Ite(a, b, f) if m.node(f) == Node::Bool(false) => [ands(m, a), ands(m, b)].concat(),
            _ => vec![n],
        }
    }
    match m.node(n) {
        Node::Ite(..) if unforced(m, n) != n => {
            let e = unforced(m, n);
            split(m, e)
        }
        Node::Bin(Bin::Or, a, b) => [split(m, a), split(m, b)].concat(),
        Node::Ite(a, t, b) if is(m, t, true) => [split(m, a), split(m, b)].concat(),
        Node::Un(Un::Not, x) if ands(m, x).len() > 1 => ands(m, x).into_iter().map(|c| m.un(Un::Not, c)).collect(),
        _ => vec![n],
    }
}

/// The point runs: with the inputs free, falsify's; none free, the one run there is (falsify makes its
/// two dozen all the same, a long fluid plant's run each).
fn point_runs(m: &Model, tape: &fabelica_prove::tape::Tape, start: &[f64], p: &Pass, free: bool) -> Vec<falsify::Run> {
    if free {
        return falsify::runs(m, tape, start, p.inputs, p.t0, p.h, p.steps, None);
    }
    let (vals, _) = falsify::simulate(m, tape, start, &[], p.t0, p.h, p.steps, 1, None, None);
    let cut = vals.iter().position(|x| p.inputs.assume.iter().any(|&c| x[c as usize] < 0.5));
    vec![falsify::Run { changes: vec![], vals, cut }]
}

/// The pass: each proven requirement's probes (`vacuity`, by requirement, those never reached first) and
/// the PLC that does nothing (`do_nothing`).
pub(super) fn check(p: &Pass) -> Result<serde_json::Value, String> {
    let mut m = fabelica_prove::model::build_with(p.ctx, p.overrides)?;
    m.clocks_at(p.t0, p.h)?;
    if m.vars.len() != p.m.vars.len() {
        return Err("its model is not the proof's".into());
    }
    let mut probes: Vec<Probe> = vec![];
    let mut probe = |m: &mut Model, inst: &str, says: String, cond: N, active: Option<u32>, from: f64, what: &str| {
        let var = m.var(&format!("vacuity__{}__{what}", inst.replace('.', "__")), Kind::Unknown, true);
        m.eqs.push(Eqn::Def { var, value: cond });
        probes.push(Probe { inst: inst.to_string(), says, req: Req::Always { name: format!("{inst} ({what})"), cond: var, active, from } });
    };
    for (_, r) in p.reqs.iter().enumerate().filter(|(i, _)| p.proven[*i]) {
        let inst = r.name().to_string();
        let never = |m: &mut Model, x: u32| {
            let v = m.v(x);
            m.un(Un::Not, v)
        };
        // (an Active as its block has it, true: nothing to look for)
        let given = |m: &Model, a: &Option<u32>| a.filter(|&a| def_of(m, a).is_none_or(|d| m.node(unforced(m, d)) != Node::Bool(true)));
        match r {
            Req::Always { cond, active, from, .. } => {
                // (each alternative: the others always true, it never needed; the model's as many as the
                // text's, else none tried)
                if let Some(part) = p.parts.iter().find(|q| q.inst == inst && q.alts.len() > 1) {
                    let alts = def_of(&m, *cond).map(|c| split(&mut m, c));
                    let alts = alts.filter(|a| a.len() == part.alts.len());
                    if let Some(alts) = alts {
                        for k in 0..alts.len() {
                            let others = alts.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, a)| *a).reduce(|a, b| m.bin(Bin::Or, a, b));
                            if let Some(o) = others {
                                probe(&mut m, &inst, trivially(&part.alts, k), o, *active, *from, &format!("alt{k}"));
                            }
                        }
                    }
                }
                if let Some(a) = given(&m, active) {
                    let c = never(&mut m, a);
                    probe(&mut m, &inst, "never Active".into(), c, None, *from, "active");
                }
            }
            Req::InRange { active, from, .. } if given(&m, active).is_some() => {
                let c = never(&mut m, active.unwrap_or_default());
                probe(&mut m, &inst, "never Active".into(), c, None, *from, "active");
            }
            Req::Within { trigger, .. } | Req::Settles { trigger, .. } => {
                let c = never(&mut m, *trigger);
                probe(&mut m, &inst, "its Trigger never true".into(), c, None, p.t0, "trigger");
            }
            _ => {}
        }
    }
    let prog = fabelica_prove::causal::program(&mut m)?;
    let tape = fabelica_prove::tape::tape(&m, &prog);
    let mut start = p.start.to_vec();
    start.resize(m.vars.len(), 0.0);
    let rated: Vec<u32> = p.inputs.rates.iter().map(|r| r.0).collect();
    // (the runs told: none free, one run, however many copies of it were made)
    let free = !p.inputs.free.is_empty() || !p.inputs.ranges.is_empty() || !p.inputs.constant.is_empty();
    let told = |n: usize| if free { n } else { 1 };
    // (each probe's witness: a run that reaches its premise, the fewest input changes)
    let preqs: Vec<Req> = probes.iter().map(|q| q.req.clone()).collect();
    let mut vacuity: Vec<serde_json::Value> = vec![];
    if !probes.is_empty() {
        super::prove::progress("runs looking for each requirement's premises");
        let runs = point_runs(&m, &tape, &start, p, free);
        let found = falsify::falsify(&m, &tape, &start, &runs, &preqs, p.t0, p.h, p.steps, None, &p.inputs.assume, &rated, &[]);
        let open: Vec<usize> = (0..probes.len()).filter(|&i| found[i].is_empty()).collect();
        // (one no run reaches: proven never to come, as the proof was)
        let rem: Vec<Req> = open.iter().map(|&i| preqs[i].clone()).collect();
        let never: Vec<bool> = if rem.is_empty() {
            vec![]
        } else if let Some(extra) = p.induct {
            super::prove::progress("proving the premises no run reached never come");
            let certs = super::induct::certificates(&m, &tape, p.inputs, &start, &rem, p.t0, p.h, &[], p.steps);
            match super::induct::prove(&m, &tape, &start, p.inputs, &rem, p.t0, p.h, p.steps, extra, &certs, None, &[]) {
                Ok(r) => r.verdicts.iter().map(|v| v.proven).collect(),
                Err(_) => vec![false; rem.len()],
            }
        } else {
            super::prove::progress("proving the premises no run reached never come");
            let opt = reach::Options { t0: p.t0, t1: p.t1, h: p.h, max_split: 6, symbols: 24, max_pieces: 256, trace: false };
            let r = reach::prove(&reach::Problem { m: &m, tape: &tape, start: start.clone(), ranges: p.inputs.ranges.clone(), constant: p.inputs.constant.clone(), free: p.inputs.free.clone(), reqs: rem, assume: p.inputs.assume.clone() }, &opt);
            r.verdicts.iter().map(|v| v.proven).collect()
        };
        for (i, q) in probes.iter().enumerate() {
            let o = match found[i].first() {
                Some(c) => serde_json::json!({ "inst": q.inst, "says": q.says, "verdict": "reached", "at": c.at, "changes": changes(&m, c, p.t0, p.h) }),
                None => {
                    let proven = open.iter().position(|&j| j == i).and_then(|k| never.get(k).copied()).unwrap_or(false);
                    serde_json::json!({ "inst": q.inst, "says": q.says, "verdict": if proven { "never" } else { "not reached" }, "runs": told(runs.len()) })
                }
            };
            vacuity.push(o);
        }
    }
    // (the PLC that does nothing: each signal into the plant held at 0, its requirements judged in runs)
    let mut held = vec![];
    let mut nothing = start.clone();
    for c in p.commands {
        let (f, v) = super::prepare::force_inputs(c);
        if let (Some(fi), Some(vi)) = (m.find(&f, Kind::Input), m.find(&v, Kind::Input)) {
            nothing[fi as usize] = 1.0;
            nothing[vi as usize] = 0.0;
            held.push(c.clone());
        }
    }
    let do_nothing = if held.is_empty() {
        serde_json::json!({ "held": [] })
    } else {
        super::prove::progress("runs with a PLC that does nothing");
        // (the requirements only: an Invariant block is a lemma of the design's, not what it is asked for)
        let asked: Vec<Req> = p.reqs.iter().filter(|r| !p.parts.iter().any(|q| q.inst == r.name() && q.kind == super::requirements::ReqKind::Invariant)).cloned().collect();
        let runs = point_runs(&m, &tape, &nothing, p, free);
        let found = falsify::falsify(&m, &tape, &nothing, &runs, &asked, p.t0, p.h, p.steps, None, &p.inputs.assume, &rated, &[]);
        let rejected: Vec<serde_json::Value> = asked
            .iter()
            .zip(&found)
            .filter_map(|(r, f)| f.first().map(|c| serde_json::json!({ "inst": r.name(), "at": c.at, "why": c.why, "changes": changes(&m, c, p.t0, p.h) })))
            .collect();
        serde_json::json!({ "held": held, "runs": told(runs.len()), "until": p.t0 + p.steps.saturating_sub(1) as f64 * p.h, "rejected_by": rejected })
    };
    Ok(serde_json::json!({ "vacuity": vacuity, "do_nothing": do_nothing }))
}

/// A requirement's rows of the proof with what the pass found of it: `trivially`, a premise proven never to
/// come (how sure: `how`); `unexercised`, one no run reached that the pass could not prove never comes, kept
/// apart, as it may come in a run not tried.
pub(super) fn mark(rows: &mut [serde_json::Value], pass: &serde_json::Value, how: &str) {
    for row in rows.iter_mut().filter(|r| r["verdict"] == "proven") {
        let of = |verdict: &str| -> Vec<serde_json::Value> { pass["vacuity"].as_array().into_iter().flatten().filter(|v| v["inst"] == row["inst"] && v["verdict"] == verdict).cloned().collect() };
        let said = |v: &serde_json::Value, sure: String| format!("{} ({sure})", v["says"].as_str().unwrap_or(""));
        let never: Vec<String> = of("never").iter().map(|v| said(v, how.to_string())).collect();
        let open: Vec<String> = of("not reached")
            .iter()
            .map(|v| said(v, match v["runs"].as_u64() {
                Some(1) => "not in its run; not proven never to come".to_string(),
                n => format!("in none of {} runs with the inputs free; not proven never to come", n.unwrap_or(0)),
            }))
            .collect();
        if !never.is_empty() {
            row["trivially"] = never.join("; ").into();
        }
        if !open.is_empty() {
            row["unexercised"] = open.join("; ").into();
        }
    }
}

/// The requirements a PLC that does nothing was not judged by (those the proof does not take): said with
/// its verdict, so that none of them passes for met.
pub(super) fn unchecked(pass: &mut serde_json::Value, rows: &[serde_json::Value]) {
    let names: Vec<serde_json::Value> = rows.iter().filter(|r| r["verdict"] == "not supported").map(|r| r["inst"].clone()).collect();
    if pass["do_nothing"]["held"].as_array().is_some_and(|h| !h.is_empty()) {
        pass["do_nothing"]["unchecked"] = names.into();
    }
}

#[cfg(test)]
mod tests {
    use super::super::requirements::alternatives;
    use super::super::*;

    /// A press driven by GO and FOOT: a requirement whose premise never comes (the ram past 1000) proven but
    /// trivially, in the run too; a Within whose Trigger never comes likewise; the do-nothing PLC (press.Down
    /// held off) rejected by the one that asks for the ram, and by none without it.
    #[test]
    fn requirements_met_trivially_and_a_plc_that_does_nothing() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let r = "Fabelica.Automation.Requirements";
        let model = |goes: bool| {
            let goes = if goes { format!("  {r}.Within goes(Trigger = GO and FOOT, Response = press.Down, Time = 0.05){PL};\n") } else { String::new() };
            format!("model Vacuous\n  Fabelica.Interfaces.BooleanInput GO(start = false){PL};\n  Fabelica.Interfaces.BooleanInput FOOT(start = false){PL};\n  Fabelica.Process.Machines.Press press(Stroke = 200, RamSpeed = 400, TimeConstant = 0.05){PL};\n  Fabelica.Automation.Logic.And drive(U1 = GO, U2 = FOOT){PL};\n  {r}.Always far(Condition = not (press.Position > 1000) or GO){PL};\n  {r}.Always safe(Condition = not press.Down or FOOT){PL};\n  {r}.Within past(Trigger = press.Position > 1000, Response = press.AtBottom, Time = 1){PL};\n{goes}equation\n  connect(drive.Y, press.Down);\n  annotation(experiment(StopTime = 1, Interval = 0.01));\nend Vacuous;\n")
        };
        let ask = ProveAsk { free: vec!["GO".into(), "FOOT".into()], ..Default::default() };
        let (v, _) = prove_json(&load(&model(false)), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let row = |inst: &str| v["requirements"].as_array().unwrap().iter().find(|q| q["inst"] == inst).cloned().unwrap();
        assert!(["far", "safe", "past"].iter().all(|i| row(i)["verdict"] == "proven"), "{v:#}");
        assert_eq!(row("far")["trivially"], "press.Position > 1000 never true, so GO never mattered (proven never to come over the run to 1 s)", "{v:#}");
        assert_eq!(row("past")["trivially"], "its Trigger never true (proven never to come over the run to 1 s)", "{v:#}");
        assert!(row("safe")["trivially"].is_null(), "{v:#}");
        // (the do-nothing PLC: no requirement asks for the ram)
        assert_eq!(v["do_nothing"]["held"], serde_json::json!(["press.Down"]), "{v:#}");
        assert_eq!(v["do_nothing"]["rejected_by"], serde_json::json!([]), "{v:#}");
        let (v, _) = prove_json(&load(&model(true)), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let by = v["do_nothing"]["rejected_by"].as_array().unwrap();
        assert_eq!(by.iter().map(|b| b["inst"].as_str().unwrap()).collect::<Vec<_>>(), ["goes"], "{v:#}");
        // (a run: far held trivially, the ram never past 1000; safe, GO and FOOT never on, too)
        let (id, _, log, stopped) = run_to_end_given(&load(&model(false)), None, &[], &Given::default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(stopped, None, "{log:?}");
        let got: Vec<(String, &str, String)> = requirement_verdicts(id).unwrap().into_iter().map(|v| (v.inst, v.verdict, v.trivially)).collect();
        assert_eq!(got, [("far".into(), "holds", "press.Position > 1000 never true, so GO never mattered".into()), ("safe".into(), "holds", "press.Down never true, so FOOT never mattered".into()), ("past".into(), "not tested", String::new())]);
    }

    /// A premise proven never to come marks a row trivially; one only not reached, apart (unexercised).
    #[test]
    fn a_premise_not_reached_is_not_trivial() {
        let pass = serde_json::json!({ "vacuity": [
            { "inst": "a", "says": "x never true, so y never mattered", "verdict": "never" },
            { "inst": "b", "says": "its Trigger never true", "verdict": "not reached", "runs": 32 },
            { "inst": "c", "says": "its Trigger never true", "verdict": "reached" } ] });
        let mut rows = vec![serde_json::json!({ "inst": "a", "verdict": "proven" }), serde_json::json!({ "inst": "b", "verdict": "proven" }), serde_json::json!({ "inst": "c", "verdict": "proven" })];
        super::mark(&mut rows, &pass, "proven never to come");
        assert_eq!(rows[0]["trivially"], "x never true, so y never mattered (proven never to come)");
        assert!(rows[0]["unexercised"].is_null() && rows[1]["trivially"].is_null() && rows[2]["trivially"].is_null() && rows[2]["unexercised"].is_null());
        assert_eq!(rows[1]["unexercised"], "its Trigger never true (in none of 32 runs with the inputs free; not proven never to come)");
        let mut pass = serde_json::json!({ "do_nothing": { "held": ["press.Down"], "rejected_by": [] } });
        super::unchecked(&mut pass, &[serde_json::json!({ "inst": "d", "verdict": "not supported" }), serde_json::json!({ "inst": "a", "verdict": "proven" })]);
        assert_eq!(pass["do_nothing"]["unchecked"], serde_json::json!(["d"]));
    }

    /// A Condition's alternatives as written, and why one never mattered.
    #[test]
    fn a_condition_s_alternatives() {
        assert_eq!(alternatives("not press.Down or HAND_L and HAND_R"), ["not press.Down", "HAND_L and HAND_R"]);
        assert_eq!(alternatives("not (press.Down and apart.Q)"), ["not press.Down", "not apart.Q"]);
        assert_eq!(alternatives("not press.Down or not (heldL.Y or heldR.Y)"), ["not press.Down", "not (heldL.Y or heldR.Y)"]);
        assert_eq!(alternatives("Fabelica.Automation.Requirements.implies(tunnel.Vehicles > 90, fans.Fan1 and fans.Fan2)"), ["not (tunnel.Vehicles > 90)", "fans.Fan1 and fans.Fan2"]);
        assert_eq!(alternatives("(a or b) or c"), ["a", "b", "c"]);
        assert_eq!(alternatives("(a or b) and c"), ["(a or b) and c"]);
        assert_eq!(alternatives("if a or b then c else d"), ["if a or b then c else d"]);
        assert_eq!(alternatives("count.Count == tunnel.Vehicles"), ["count.Count == tunnel.Vehicles"]);
        assert_eq!(alternatives("not (x[1] and f(a, b))"), ["not x[1]", "not (f(a, b))"]);
        let a = alternatives("not press.Down or HAND_L and HAND_R");
        assert_eq!(super::trivially(&a, 1), "press.Down never true, so HAND_L and HAND_R never mattered");
        assert_eq!(super::trivially(&a, 0), "HAND_L and HAND_R always true, so not press.Down never mattered");
        let b = alternatives("not press.Down or not (heldL.Y or heldR.Y)");
        assert_eq!(super::trivially(&b, 0), "heldL.Y or heldR.Y never true, so not press.Down never mattered");
    }
}
