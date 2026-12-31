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
#[derive(Default, Clone, Debug, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ProveAsk {
    /// real inputs free at every step between lo and hi
    pub ranges: Vec<(String, f64, f64)>,
    /// real inputs constant through the run, anywhere between lo and hi
    pub constant: Vec<(String, f64, f64)>,
    /// Boolean inputs free at every step
    pub free: Vec<String>,
    /// a range's input that changes by at most this a second (an outside temperature's few K an hour)
    pub rates: Vec<(String, f64)>,
    /// parameters given other values (a fault: a switch's limit out of reach)
    pub params: Vec<(String, f64)>,
    /// the end of the time proven (the experiment's StopTime by default)
    pub until: Option<f64>,
    /// by induction: for all time, from the start and one step (super::induct)
    pub induct: bool,
    /// by induction after the run: the run to `until` (its StopTime by default) enclosed first, the time after it by
    /// induction from where the run is there (`--induct --until T` on the command line; the Requirements tab's "the
    /// run, then for all time")
    pub close: bool,
    /// a language model asked for invariants where the induction leaves one not proven (super::llm)
    pub llm: Option<String>,
}

/// A proof's steps said as it takes them, on standard error (`--mo-prove-child`, the app's
/// Requirements tab shows them; the command line says nothing of them).
pub static TELL: AtomicBool = AtomicBool::new(false);

pub(super) fn progress(what: &str) {
    // (the window's child process, or a command line with FABELICA_PROGRESS set)
    if TELL.load(Ordering::Relaxed) || std::env::var_os("FABELICA_PROGRESS").is_some() {
        eprintln!("progress: {what}");
    }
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
    // (its named symbols its own, from the first: not used up by the proofs before it in a long session's process)
    fabelica_prove::affine::reset_names();
    let text = write(items)?;
    let (t0, stop, h) = experiment3(&text);
    let t1 = ask.until.unwrap_or(stop);
    if !(t1 > t0) {
        return Err(format!("--until {t1}: not after the run's start ({t0} s)"));
    }
    // (to the step at or after it: the time proven the steps', said as such)
    let t1 = t0 + ((t1 - t0) / h - 1e-9).ceil().max(1.0) * h;
    // the DAE as a run compiles it (its switches that force signals by hand inputs kept off: the
    // run its start comes from has the same names; its requirement blocks found as a run's)
    progress("translating the model");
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
    // (a function of Modelica.Fluid's or Modelica.Media's not taken: said to be the fluid net's)
    let mut m = fabelica_prove::model::build_with(&ctx, &overrides).map_err(|e| if e.contains("Modelica.Fluid") || e.contains("Modelica.Media") { format!("the proof does not take this part of a fluid net's yet: {e}") } else { e })?;
    // (a PLC's cycle shorter than the Interval, `when sample(0, 0.1)` in steps of 0.5 s: the proof steps
    // by the longest step that divides them, its requirements judged at each, stricter than the run;
    // none such: refused by clocks_at)
    let fits = |g: f64| m.clocks.iter().all(|&(_, pe, ph)| [pe, ph - t0].iter().all(|x| (x / g - (x / g).round()).abs() < 1e-6));
    // (rounded to the nanosecond: 0.3/3 as 0.1, the samples' times as a run of 0.1 s has them)
    let interval = h;
    let h = if fits(h) { h } else { (2..=1000).map(|k| (h / k as f64 * 1e9).round() / 1e9).find(|&g| g > 0.0 && fits(g)).unwrap_or(h) };
    // (a step a clock refines is faithful where the plant's flow is exact or enclosed at any length; Euler's
    // step of it is another system than a run's Euler step at its Interval: refused there, said what to do)
    let refined = |why: &str| -> String { format!("the PLC's cycle refines the proof's step to {h} s, and the plant's step is Euler's ({why}): Euler's step of {h} s is not the run's of {interval} s: set the Interval to {h} s, the cycle's, to prove it") };
    m.clocks_at(t0, h)?;
    let prog = fabelica_prove::causal::program(&mut m)?;
    let tape = fabelica_prove::tape::tape(&m, &prog);
    // where it starts: the run's values at its start, with the same parameters
    progress("its run, for where the proof starts");
    // (to its first step only: a model that ends itself later, or a long run, no matter)
    let given = Given { params: ask.params.clone(), times: vec![t0], ..Given::default() };
    let first = load(&run_to(&text, t0 + h)?);
    let (id, _, _, stopped) = run_to_end_given(&first, dir, libs, &given)?;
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
    // (a state or a discrete value the run did not record: no start to prove from, said; its own
    // variables, the hand forcing's and the like, none recorded, from 0)
    let mut missing = vec![];
    for (i, v) in m.vars.iter().enumerate() {
        let base = v.name.strip_prefix("pre(").and_then(|s| s.strip_suffix(')')).unwrap_or(&v.name);
        start[i] = match v.kind {
            Kind::Time => t0,
            _ if base.starts_with("$cond") => 0.0,
            _ => at_start(base).unwrap_or_else(|| {
                let own = ["force__", "req__", "flow__", "mqtt__"].iter().any(|p| base.starts_with(p)) || base.contains('$');
                if matches!(v.kind, Kind::State | Kind::Pre) && !own {
                    missing.push(base.to_string());
                }
                0.0
            }),
        };
    }
    if !missing.is_empty() {
        return Err(format!("its start: {} not in the run's values (a proof from 0 there would start where the plant never is)", missing.join(", ")));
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
    // (a rate: a range's input only, at least 0)
    let rates = ask
        .rates
        .iter()
        .map(|(n, r)| if !ask.ranges.iter().any(|x| x.0 == *n) { Err(format!("--rate {n}: a rate for an input free in a range (--range {n}=LO..HI) only")) } else if !(*r >= 0.0 && r.is_finite()) { Err(format!("--rate {n}: a number of at least 0")) } else { Ok((input(n)?, *r)) })
        .collect::<Result<Vec<_>, String>>()?;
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
    // (the assumptions: what the runs proven for keep to, listed as assumed; those the proof reads, by name)
    let (mut assume, mut assumed) = (vec![], vec![]);
    // (a counterexample's run held against the assumptions, each assumed and judged by the run)
    let assumptions: Vec<String> = p.reqs.iter().filter(|q| q.kind == ReqKind::Assumption).map(|q| q.inst.clone()).collect();
    for r in &p.reqs {
        // (an assumption its Condition, a variable of the model's: one a constant or folded away refused, the
        // proof neither over every run nor over none without saying)
        if r.kind == ReqKind::Assumption {
            let c = m.find(&format!("{}.Condition", r.inst), Kind::Unknown).or_else(|| m.find(&format!("{}.Condition", r.inst), Kind::Input)).ok_or_else(|| format!("assumption {}: its Condition not a variable of the translated model (a constant, or one folded away): let it read the model's variables", r.inst))?;
            assume.push(c);
            assumed.push(serde_json::json!({ "inst": r.inst, "text": r.text, "verdict": "assumed" }));
            continue;
        }
        // (a parameter as the translated model has it; none, the requirement not proven rather than proven
        // against a default)
        let param = |n: &str| m.params.get(&format!("{}.{n}", r.inst)).copied();
        let var = |n: &str| m.find(&format!("{}.{n}", r.inst), Kind::Unknown).or_else(|| m.find(&format!("{}.{n}", r.inst), Kind::Input));
        let name = r.inst.clone();
        let req = (|| match r.kind {
            ReqKind::InRange => Some(reach::Req::InRange { name, u: var("U")?, active: var("Active"), min: param("Min")?, max: param("Max")?, from: param("From")? }),
            ReqKind::Always => Some(reach::Req::Always { name, cond: var("Condition")?, active: var("Active"), from: param("From")? }),
            ReqKind::Within => Some(reach::Req::Within { name, trigger: var("Trigger")?, response: var("Response")?, time: param("Time")? }),
            ReqKind::Settles => Some(reach::Req::Settles { name, trigger: var("Trigger")?, u: var("U")?, reference: var("Reference")?, tol: param("Tolerance")?, time: param("Time")? }),
            // (a lemma: proven as an Always is, in every state from the start; the induction keeps it among its
            // invariants, a requirement's step may need it)
            ReqKind::Invariant => Some(reach::Req::Always { name, cond: var("Condition")?, active: None, from: t0 }),
            ReqKind::Assumption => None,
        })();
        match req {
            Some(q) => reqs.push(q),
            None => out_reqs.push(serde_json::json!({ "inst": r.inst, "text": r.text, "verdict": "not supported", "detail": "a value or a parameter it reads not found in the translated model (a constant given in a variable's place, a parameter folded away)" })),
        }
    }
    for r in &p.unwatched {
        // (an assumption the run cannot watch: the proof still reads its Condition)
        // (an assumption the run cannot watch, declared with others: refused, a run could not judge it)
        if r.kind == ReqKind::Assumption {
            return Err(format!("assumption {}: declared with others (`Assumption a, b;`), which a run cannot watch: one assumption a declaration", r.inst));
        }
        out_reqs.push(serde_json::json!({ "inst": r.inst, "text": r.text, "verdict": "not supported", "detail": super::requirements::UNWATCHED }));
    }
    if reqs.is_empty() && out_reqs.is_empty() {
        return Err("the diagram has no requirement blocks (Fabelica.Automation.Requirements) to prove".into());
    }
    // (each combination of the free Booleans at every step: a dozen at most; z3, by induction, takes any number)
    let too_many = || format!("{} Boolean inputs free: the proof over the run tries each of their combinations at every step, 12 inputs at most (by induction, --induct, \"for all time\", any number)", free.len());
    let opt = reach::Options { t0, t1, h, max_split: 6, symbols: 24, max_pieces: 256, trace: false };
    // (by induction after a run, `--induct --until T`: the run to T enclosed first, the induction from where it is
    // at T, a plant come to rest after its batch; one not proven over the run, or a Within's deadline after it,
    // the run's verdicts, said)
    let closing = if ask.induct && (ask.until.is_some() || ask.close) {
        if free.len() > 12 {
            return Err(too_many());
        }
        progress(&format!("enclosing every state the run can reach up to {} s, to close it there", num(t1)));
        let r = reach::prove(&reach::Problem { m: &m, tape: &tape, start: start.clone(), ranges: ranges.clone(), constant: constant.clone(), free: free.clone(), reqs: reqs.clone(), assume: assume.clone() }, &opt);
        // (Euler's step of a PLC's cycle shorter than the Interval: not the run's, refused as over the run)
        if let (true, Some((_, why))) = (h < interval && !m.states.is_empty(), &r.flow) {
            return Err(refined(why));
        }
        Some(r)
    } else {
        None
    };
    let not_closed = closing.as_ref().and_then(|r| match (r.verdicts.iter().find(|v| !v.proven), &r.end) {
        (Some(v), _) => Some(format!("{} not proven over the run", v.name)),
        (None, None) => Some("the enclosure stopped".to_string()),
        (None, Some(e)) if e.waits => Some(format!("a Within waits for its Response at {} s, or a Settles to settle, its deadline after it: close the run later", num(t1))),
        _ => None,
    });
    let closed = closing.as_ref().filter(|_| not_closed.is_none()).and_then(|r| r.end.as_ref());
    if ask.induct && not_closed.is_none() {
        // (from the run's end where it is closed: the induction's start there, its point the runs')
        // (its time the enclosure's own last instant, t0 + steps·h, as its states are that instant's)
        let (t_from, s_from) = closed.map_or((t0, start.clone()), |e| (e.point[m.time as usize], e.point.clone()));
        let from = closed.map(|e| &e.ranges[..]);
        let high = closed.map_or(&[][..], |e| &e.high[..]);
        let inputs = super::induct::Inputs { free: free.clone(), ranges: ranges.clone(), constant: constant.clone(), assume: assume.clone(), rates: rates.clone() };
        let steps = super::falsify::run_steps(&m, (((stop - t0) / h).round() as usize).max(100) * 4);
        // (the library's parts' own invariants, each instance's: candidates beside the guessed ones)
        let invariants = super::prepare::library_invariants(items, dir, libs)?;
        // (the diagram's own Invariant blocks' Conditions too, where they read as candidates: their bounds
        // then tighten the step that proves them, as one kept from a language model did)
        // (those that read as candidates: no others to leave out again)
        let own: Vec<String> = super::prepare::own_invariants(items).into_iter().filter(|l| super::induct::readable(&m, l)).collect();
        let library: Vec<String> = invariants.iter().map(|(_, l)| l.clone()).chain(own.iter().cloned()).collect();
        let mut extra: Vec<String> = library.clone();
        let mut left_out = None;
        // (the certificates once, for every round)
        // (a LyapunovFunction block, an Invariant with its V and its Level: checked by boxes besides)
        let given: Vec<(String, u32, f64)> = p
            .reqs
            .iter()
            .filter(|q| q.kind == ReqKind::Invariant)
            .filter_map(|q| Some((q.inst.clone(), m.find(&format!("{}.V", q.inst), Kind::Unknown).or_else(|| m.find(&format!("{}.V", q.inst), Kind::Input))?, *m.params.get(&format!("{}.Level", q.inst))?)))
            .collect();
        let mut certs = super::induct::certificates(&m, &tape, &inputs, &s_from, &reqs, t_from, h, &given, steps);
        // (from a set, no certificate: the plant's own flow only, not a linear loop's flow of the region its
        // certificate keeps, which no bound keeps there)
        if closed.is_some() && certs.flowed.is_ok() {
            certs.flowed = super::induct::flow(&m, &tape, &inputs, &s_from, t_from, h);
        }
        if h < interval && !m.states.is_empty() {
            if let Err(why) = &certs.flowed {
                return Err(refined(why));
            }
        }
        let mut r = match super::induct::prove(&m, &tape, &s_from, &inputs, &reqs, t_from, h, steps, &extra, &certs, from, high) {
            Ok(r) => r,
            // (z3 undecided with the blocks' own Conditions beside the guesses: proven without them, as
            // before they were candidates, the library's kept; said)
            Err(e) if !own.is_empty() && e.contains("z3") => {
                extra = invariants.iter().map(|(_, l)| l.clone()).collect();
                left_out = Some(format!("proven again without the Invariant blocks' Conditions among the guesses, after: {e}"));
                super::induct::prove(&m, &tape, &s_from, &inputs, &reqs, t_from, h, steps, &extra, &certs, from, high)?
            }
            Err(e) => return Err(e),
        };
        // (a language model asked for invariants that would rule out z3's states, up to three times,
        // the induction again with those it gave; z3 proves or drops them)
        let mut asked = serde_json::Value::Null;
        if let Some(spec) = &ask.llm {
            let mut rounds = 0;
            let mut error = None;
            // (asked for what an invariant may prove: not a Settles, which induction does not prove yet)
            let settles = |name: &str| p.reqs.iter().any(|q| q.inst == name && q.kind == ReqKind::Settles);
            while rounds < 3 && r.verdicts.iter().any(|v| !v.proven && v.cex.is_empty() && !settles(&v.name)) {
                rounds += 1;
                progress(&format!("asking the language model for invariants (round {rounds})"));
                let answer = match super::llm::ask(spec, &llm_prompt(&text, &r, &p.reqs, ask)) {
                    Ok(a) => a,
                    Err(e) => {
                        error = Some(e);
                        break;
                    }
                };
                // (not one a library part or an Invariant block brings: a candidate already, or left out;
                // each once)
                let mut new: Vec<String> = vec![];
                for l in answer.lines().map(|l| l.trim().to_string()) {
                    if (l.contains("<=") || l.contains(">=") || l.contains("=>")) && !extra.contains(&l) && !library.contains(&l) && !new.contains(&l) {
                        new.push(l);
                    }
                }
                if new.is_empty() {
                    break;
                }
                extra.extend(new);
                // (a round that fails, z3 undecided with the model's guesses: the round before kept, said)
                match super::induct::prove(&m, &tape, &s_from, &inputs, &reqs, t_from, h, steps, &extra, &certs, from, high) {
                    Ok(next) => r = next,
                    Err(e) => {
                        error = Some(format!("with its invariants: {e}"));
                        break;
                    }
                }
            }
            let fates: Vec<serde_json::Value> = r.extra_fate.iter().filter(|(l, _)| !library.contains(l)).map(|(l, f)| serde_json::json!({ "invariant": l, "fate": f })).collect();
            let kept: Vec<serde_json::Value> = r.extra_kept.iter().filter(|(l, _)| !library.contains(l)).map(|(l, mo)| serde_json::json!({ "invariant": l, "modelica": mo })).collect();
            asked = serde_json::json!({ "spec": spec, "rounds": rounds, "proposed": fates, "kept": kept, "error": error });
        }
        // (a language model asked for a Lyapunov function where the loop is not linear and fabelica's own is
        // not kept, a requirement still not proven: each one it gives tried as a LyapunovFunction block in the
        // diagram, the invariants it gave and kept as Invariant blocks beside, the proof again with them; the
        // first one kept, its proof the answer, the blocks added not among its requirements)
        if let (Some(spec), Some(Err(why))) = (&ask.llm, &r.lyapunov) {
            if r.verdicts.iter().any(|v| !v.proven && v.cex.is_empty()) && super::lyap::stands(&m, &tape, &inputs, &start).is_ok() {
                progress("asking the language model for a Lyapunov function");
                let mut tried: Vec<serde_json::Value> = vec![];
                let mut found = None;
                match super::llm::ask(spec, &lyap_prompt(&text, &r, &p.reqs, ask, why)) {
                    Err(e) => asked["lyapunov_error"] = e.into(),
                    Ok(answer) => {
                        let taken: Vec<&str> = items.iter().filter_map(|i| if let Item::Sym { attrs, .. } = i { attrs.get("InstName").map(|s| s.as_str()) } else { None }).collect();
                        let fresh = |stem: &str, k: usize| (k..).map(|j| format!("{stem}{j}")).find(|n| !taken.contains(&n.as_str())).unwrap_or_default();
                        let block = |sym: &str, inst: String, modifiers: String, x: i32| Item::Sym { sym: sym.into(), x, y: -2000, rot: "R0".into(), attrs: [("InstName".to_string(), inst), ("Modifiers".to_string(), modifiers), ("MoScale".to_string(), "2 2".to_string())].into_iter().collect(), extra: vec![] };
                        let invs: Vec<Item> = r.extra_kept.iter().filter(|(l, _)| !library.contains(l)).filter_map(|(_, mo)| mo.clone()).enumerate().map(|(k, mo)| block("Fabelica.Automation.Requirements.Invariant", fresh("lmInvariant", k + 1), format!("Condition = {mo}"), 400 * k as i32)).collect();
                        for (k, cand) in lyap_candidates(&answer).into_iter().enumerate() {
                            let Ok((v, level)) = cand else {
                                tried.push(serde_json::json!({ "V": cand.err(), "Level": null, "fate": "unreadable" }));
                                continue;
                            };
                            let inst = fresh("lmLyapunov", k + 1);
                            let mut with = items.to_vec();
                            with.extend(invs.iter().cloned());
                            with.push(block("Fabelica.Automation.Requirements.LyapunovFunction", inst.clone(), format!("V = {v}, Level = {}", num(level)), -400));
                            let added: Vec<String> = with[items.len()..].iter().filter_map(|i| if let Item::Sym { attrs, .. } = i { attrs.get("InstName").cloned() } else { None }).collect();
                            let fate = match prove_json(&with, dir, libs, &ProveAsk { llm: None, ..ask.clone() }) {
                                Err(e) => format!("not taken: {}", e.lines().next().unwrap_or_default()),
                                Ok((proof, _)) => {
                                    let row = proof["requirements"].as_array().and_then(|rows| rows.iter().find(|q| q["inst"] == inst.as_str())).cloned().unwrap_or_default();
                                    if row["verdict"] == "proven" {
                                        found = Some((proof, added, v.clone(), level));
                                        "kept".to_string()
                                    } else {
                                        row["detail"].as_str().unwrap_or("not proven").to_string()
                                    }
                                }
                            };
                            tried.push(serde_json::json!({ "V": v, "Level": level, "fate": fate }));
                            if found.is_some() {
                                break;
                            }
                        }
                    }
                }
                asked["lyapunov"] = tried.into();
                if let Some((mut proof, added, v, level)) = found {
                    let rows: Vec<serde_json::Value> = proof["requirements"].as_array().cloned().unwrap_or_default().into_iter().filter(|q| !added.iter().any(|a| q["inst"] == a.as_str())).collect();
                    let all = !rows.is_empty() && rows.iter().all(|q| q["verdict"] == "proven" || q["verdict"] == "assumed") && rows.iter().any(|q| q["verdict"] == "proven");
                    let said = format!("proven with the language model's Lyapunov function V = {v}, Level = {} as a block beside the diagram{}: copy it in to keep it", num(level), if added.len() > 1 { ", its invariants kept as Invariant blocks beside it" } else { "" });
                    proof["note"] = match proof["note"].as_str() {
                        Some(n) => format!("{n}; {said}"),
                        None => said,
                    }
                    .into();
                    proof["requirements"] = rows.into();
                    proof["llm"] = asked;
                    return Ok((proof, all));
                }
            }
        }
        let mut all = !r.verdicts.is_empty();
        let mut listed = vec![];
        for v in &r.verdicts {
            let text = p.reqs.iter().find(|q| q.inst == v.name).map(|q| q.text.clone()).unwrap_or_default();
            all &= v.proven;
            let mut o = serde_json::json!({ "inst": v.name, "text": text, "verdict": if v.proven { "proven" } else { "not proven" } });
            if !v.proven {
                // (after a run closed: proven over the run, the time after it not)
                o["detail"] = if closed.is_some() { format!("proven over the run to {} s; after it {}", num(t1), v.detail) } else { v.detail.clone() }.into();
            }
            if let Some(b) = v.between {
                o["between_samples"] = b.into();
            }
            if let Some(n) = &v.needs {
                o["needs"] = n.clone().into();
            }
            // (its input changes counted from where the induction starts: after the run where it is closed; there, with
            // inputs free over the run, not replayed: the simulator's run would hold them as given up to its end, another
            // state than the one the run from the end set started from)
            let replayable = closed.is_none() || (free.is_empty() && ranges.is_empty() && constant.is_empty());
            if !replayable && !v.cex.is_empty() {
                all = false;
                o["detail"] = format!("{}; a run from where the run is at {} s violates it, not replayed in the simulator (the inputs before then any)", o["detail"].as_str().unwrap_or(&v.detail), num(t1)).into();
            }
            if let Some((c, confirmed)) = confirm(items, dir, libs, ask, &m, &start, if replayable { &v.cex } else { &[] }, &v.name, &model, t_from, h, stop, &assumptions) {
                o["at"] = c["at"].clone();
                if confirmed {
                    o["verdict"] = "violated".into();
                    o["detail"] = c["why"].clone();
                } else {
                    all = false;
                    o["detail"] = format!("{}; a run of the proof's step violates it ({}), {}", v.detail, c["why"].as_str().unwrap_or(""), not_confirmed(&c)).into();
                }
                o["counterexample"] = c;
            }
            if let Some(c) = &v.cti {
                let vals = |xs: &mut dyn Iterator<Item = (String, serde_json::Value)>| serde_json::Value::Object(xs.collect());
                o["step_counterexample"] = serde_json::json!({
                    "from": vals(&mut c.from.iter().map(|(n, x, b)| (n.clone(), if *b { serde_json::json!(*x != 0.0) } else { serde_json::json!(x) }))),
                    "next": vals(&mut c.next.iter().map(|(n, x)| (n.clone(), serde_json::json!(x)))),
                    "exact_step": c.exact,
                    "unreached": c.unreached.iter().map(|(n, x, lo, hi)| serde_json::json!({ "name": n, "value": x, "runs_min": lo, "runs_max": hi })).collect::<Vec<_>>(),
                });
            }
            listed.push(o);
        }
        // (each proven requirement met trivially or not, and a PLC that does nothing: on a model of their own;
        // after a run closed, its premises proven never to come over the run only)
        let proven: Vec<bool> = r.verdicts.iter().map(|v| v.proven).collect();
        let commands = super::vacuity::commands(items, dir, libs);
        let mut pass = super::vacuity::check(&super::vacuity::Pass { ctx: &ctx, overrides: &overrides, m: &m, parts: &p.reqs, reqs: &reqs, proven: &proven, start: &start, inputs: &inputs, t0, t1, h, steps, induct: closed.is_none().then_some(&extra[..]), commands: &commands })
            .unwrap_or_else(|e| serde_json::json!({ "error": e }));
        super::vacuity::unchecked(&mut pass, &out_reqs);
        super::vacuity::mark(&mut listed, &pass, &if closed.is_some() { format!("proven never to come over the run to {} s", num(t1)) } else { "proven never to come".to_string() });
        all &= out_reqs.is_empty();
        listed.extend(out_reqs);
        listed.extend(assumed);
        kinds(&mut listed, &p.reqs);
        let note = [r.assume_broken.filter(|(k, _)| *k > 0 && *k == r.runs).map(|(k, at)| format!("every one of the {k} point runs broke an assumption, the latest at {} s: the runs this proof is about may end there (a claim about few runs, or none)", num(at))), left_out].into_iter().flatten().reduce(|a, b| format!("{a}; {b}"));
        let library_invariants: Vec<serde_json::Value> = invariants.iter().map(|(inst, l)| serde_json::json!({ "inst": inst, "invariant": l, "fate": r.extra_fate.iter().find(|f| f.0 == *l).map(|f| f.1) })).collect();
        return Ok((
            serde_json::json!({
                "requirements": listed,
                "by": "induction",
                "from": t_from,
                // (the run before it: proven by its enclosure, every requirement; the induction from its end)
                "closed": closing.as_ref().filter(|_| closed.is_some()).map(|c| serde_json::json!({ "from": t0, "until": t1, "steps": c.steps, "pieces": c.most_pieces, "states": c.states.iter().map(|(n, lo, hi)| serde_json::json!({ "name": n, "min": lo, "max": hi })).collect::<Vec<_>>() })),
                "step": h,
                "invariants": r.invariants,
                "candidates": r.candidates,
                "samples": r.samples,
                "rounds": r.rounds,
                "runs": r.runs,
                "run_time": r.run_time,
                "llm": asked,
                "library_invariants": library_invariants,
                "assumptions": r.assume_broken.map(|(k, at)| serde_json::json!({ "runs_breaking": k, "runs": r.runs, "latest": if k > 0 { serde_json::json!(at) } else { serde_json::Value::Null } })),
                "note": note,
                "flow": match &r.flow { Ok(n) => serde_json::json!({ "exact": true, "modes": n }), Err(why) => serde_json::json!({ "exact": false, "why": why }) },
                "linear": match &r.linear {
                    Ok((k, q, bounds, region)) => serde_json::json!({ "horizon": *k as f64 * h, "contraction": q, "bounds": bounds.iter().map(|(n, lo, hi)| (n.clone(), serde_json::json!([lo, hi]))).collect::<serde_json::Map<_, _>>(), "region": region.iter().map(|(n, lo, hi)| serde_json::json!({ "switch": n, "between": [lo, hi] })).collect::<Vec<_>>() }),
                    Err(why) => serde_json::json!({ "why": why }),
                },
                "lyapunov": match &r.lyapunov {
                    Some(Ok((level, boxes, bounds))) => serde_json::json!({ "level": level, "boxes": boxes, "bounds": bounds.iter().map(|(n, lo, hi)| (n.clone(), serde_json::json!([lo, hi]))).collect::<serde_json::Map<_, _>>() }),
                    Some(Err(why)) => serde_json::json!({ "why": why }),
                    None => serde_json::Value::Null,
                },
                "cvc5": r.cvc5.map(|(asked, decided)| serde_json::json!({ "asked": asked, "decided": decided })),
                "vacuity": pass["vacuity"],
                "do_nothing": pass["do_nothing"],
                "vacuity_error": pass["error"],
                "seconds": clock.elapsed().as_secs_f64(),
            }),
            all,
        ));
    }
    if free.len() > 12 {
        return Err(too_many());
    }
    let inputs = super::induct::Inputs { free: free.clone(), ranges: ranges.clone(), constant: constant.clone(), assume: assume.clone(), rates: rates.clone() };
    let reqs_kept = reqs.clone();
    let start_kept = start.clone();
    let r = match closing {
        Some(r) => r,
        None => {
            progress("enclosing every state the run can reach");
            reach::prove(&reach::Problem { m: &m, tape: &tape, start, ranges, constant, free, reqs, assume: assume.clone() }, &opt)
        }
    };
    if let (true, Some((_, why))) = (h < interval && !m.states.is_empty(), &r.flow) {
        return Err(refined(why));
    }
    // (one not proven, the inputs free: point runs over the time proven look for a run that violates it)
    let steps = ((t1 - t0) / h).round() as usize;
    let open = r.verdicts.iter().any(|v| !v.proven && !v.violated);
    let free_any = !inputs.free.is_empty() || !inputs.ranges.is_empty() || !inputs.constant.is_empty();
    let (cexs, nruns) = if open && free_any {
        progress("runs with the inputs free, looking for a violation");
        // (to the last instant the enclosure checks too: its steps' instants, the start's among them)
        let steps = super::falsify::run_steps(&m, steps + 1);
        let runs = super::falsify::runs(&m, &tape, &start_kept, &inputs, t0, h, steps, None);
        (super::falsify::falsify(&m, &tape, &start_kept, &runs, &reqs_kept, t0, h, steps, None, &assume, &rates.iter().map(|r| r.0).collect::<Vec<_>>(), &[]), runs.len())
    } else {
        (vec![vec![]; reqs_kept.len()], 0)
    };
    // (one it cannot read listed, not counted; none to prove at all fails it)
    let mut all = !r.verdicts.is_empty();
    let mut listed = vec![];
    for v in &r.verdicts {
        let text = p.reqs.iter().find(|q| q.inst == v.name).map(|q| q.text.clone()).unwrap_or_default();
        all &= v.proven;
        let cands = reqs_kept.iter().position(|q| q.name() == v.name).map_or(&[][..], |i| &cexs[i][..]);
        // (violated at the samples as the enclosure decided it, its assumptions judged at the samples too)
        let cex = if v.proven || v.violated { None } else { confirm(items, dir, libs, ask, &m, &start_kept, cands, &v.name, &model, t0, h, stop, &assumptions) };
        listed.push(match cex {
            _ if v.proven => {
                let mut o = serde_json::json!({ "inst": v.name, "text": text, "verdict": "proven" });
                if let Some(b) = v.between {
                    o["between_samples"] = b.into();
                }
                o
            }
            Some((c, confirmed)) => serde_json::json!({ "inst": v.name, "text": text, "verdict": if confirmed { "violated" } else { "not proven" }, "at": c["at"],
                "detail": if confirmed { c["why"].as_str().unwrap_or("").to_string() } else { format!("{}; a run of the proof's step violates it ({}), {}", v.detail, c["why"].as_str().unwrap_or(""), not_confirmed(&c)) },
                "counterexample": c }),
            // (none of the runs violated it: said beside the proof's reason)
            None if nruns > 0 && !v.violated => serde_json::json!({ "inst": v.name, "text": text, "verdict": "not proven", "at": v.at,
                "detail": format!("{}; no violation in {nruns} runs with the inputs free (the enclosure wider than the runs reach: a proof by induction, --induct, may do it)", v.detail) }),
            None => serde_json::json!({ "inst": v.name, "text": text, "verdict": if v.violated { "violated" } else { "not proven" }, "at": v.at, "detail": v.detail }),
        });
    }
    // (each proven requirement met trivially or not, and a PLC that does nothing: on a model of their own)
    let proven: Vec<bool> = r.verdicts.iter().map(|v| v.proven).collect();
    let commands = super::vacuity::commands(items, dir, libs);
    let mut pass = super::vacuity::check(&super::vacuity::Pass { ctx: &ctx, overrides: &overrides, m: &m, parts: &p.reqs, reqs: &reqs_kept, proven: &proven, start: &start_kept, inputs: &inputs, t0, t1, h, steps: super::falsify::run_steps(&m, steps + 1), induct: None, commands: &commands })
        .unwrap_or_else(|e| serde_json::json!({ "error": e }));
    super::vacuity::unchecked(&mut pass, &out_reqs);
    super::vacuity::mark(&mut listed, &pass, &format!("proven never to come over the run to {} s", num(t1)));
    all &= out_reqs.is_empty();
    // (for all time asked, after the run, and not closed: the run's verdicts said, nothing proven after it)
    all &= not_closed.is_none();
    listed.extend(out_reqs);
    listed.extend(assumed);
    kinds(&mut listed, &p.reqs);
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
            "flow": match &r.flow { None => serde_json::json!({ "enclosed": true }), Some((t, why)) => serde_json::json!({ "enclosed": false, "at": t, "why": why }) },
            "states": states,
            "note": not_closed.map(|w| format!("not closed at {} s for all time by induction: {w}", num(t1))),
            "vacuity": pass["vacuity"],
            "do_nothing": pass["do_nothing"],
            "vacuity_error": pass["error"],
            "seconds": clock.elapsed().as_secs_f64(),
        }),
        all,
    ))
}

/// Why a counterexample's run did not confirm it: an assumption its run broke first, else its run not
/// violating it.
fn not_confirmed(c: &serde_json::Value) -> String {
    match c["run"]["assumption"]["inst"].as_str() {
        Some(a) if c["run"]["assumption"]["unwatched"] == true => format!("the simulator's run cannot watch the assumption {a} (declared with others): not confirmed"),
        Some(a) => format!("the simulator's run with the same inputs breaks the assumption {a} first"),
        None => "the simulator's run with the same inputs not (an Interval too coarse for the plant's fastest parts?)".into(),
    }
}

/// Each requirement listed with its kind (`Always`, `InRange`, `Within`, `Settles`): what it reads.
fn kinds(listed: &mut [serde_json::Value], reqs: &[super::requirements::ReqPart]) {
    for o in listed {
        if let Some(q) = reqs.iter().find(|q| o["inst"] == q.inst.as_str()) {
            o["kind"] = format!("{:?}", q.kind).into();
        }
    }
}

/// What a language model is asked for: invariants of the diagram (its text) that would rule out the
/// states z3 found, in the words fabelica writes them in, of the names it may read.
/// The free inputs as a language model is told of them.
fn free_said(ask: &ProveAsk) -> String {
    let free: Vec<String> = ask.free.iter().map(|n| format!("{n} (true or false at every step)")).chain(ask.ranges.iter().map(|(n, lo, hi)| match ask.rates.iter().find(|r| r.0 == *n) { Some((_, r)) => format!("{n} (anywhere in [{lo}, {hi}], by at most {r} a second)"), None => format!("{n} (anywhere in [{lo}, {hi}] at every step)") })).chain(ask.constant.iter().map(|(n, lo, hi)| format!("{n} (constant, anywhere in [{lo}, {hi}])"))).collect();
    if free.is_empty() {
        "none".to_string()
    } else {
        free.join(", ")
    }
}

/// The question for a Lyapunov function: the model, its inputs, the names V may read, what is not proven
/// and why fabelica's own function is not kept.
fn lyap_prompt(text: &str, r: &super::induct::Report, reqs: &[super::requirements::ReqPart], ask: &ProveAsk, why: &str) -> String {
    let mut s = format!("You help prove the requirements of a Modelica model, a plant with its controller, by induction over its sampled run (one explicit Euler step per Interval). Its loop is not linear, and the quadratic Lyapunov function about the rest at the inputs' middles that the prover builds is not kept by every step: {why}\n\nThe model:\n\n{text}\n\nFree inputs: {}\n\nNames V may read, written exactly so:\n", free_said(ask));
    for (n, what) in &r.names {
        s += &format!("- {n}: {what}\n");
    }
    s += "\nRequirements not proven yet, and why:\n";
    for v in r.verdicts.iter().filter(|v| !v.proven && v.cex.is_empty()) {
        let text = reqs.iter().find(|q| q.inst == v.name).map(|q| q.text.as_str()).unwrap_or("");
        s += &format!("- {} \"{text}\": {}\n", v.name, v.detail);
    }
    s += "\nPropose up to 3 Lyapunov functions for the loop. Each is checked: V at most its Level at the start, for every value of the constant inputs, and from every state where V is at most its Level one Euler step of the Interval keeps it so, whatever the other inputs do; then every run stays where V is at most its Level, which bounds the states for the requirements. Take V about the rest the constant inputs set (a set point moves it: write each state's rest as the function of the inputs the model's equations give at rest), a quadratic form in the states' deviations from it, and the smallest Level that holds the start for every input. Answer with the functions only, one per line, nothing else, each exactly so:\n  V = EXPRESSION; Level = NUMBER\nEXPRESSION: the names above, numbers, + - * / ^, parentheses, sqrt, exp, log, abs.\n";
    s
}

/// A language model's Lyapunov functions, one a line `V = EXPRESSION; Level = NUMBER`, three at most: each
/// its V and its Level, or the line unreadable (a V only of names, numbers, operators and balanced
/// brackets: it goes into a modifier as it is).
fn lyap_candidates(answer: &str) -> Vec<Result<(String, f64), String>> {
    answer
        .lines()
        .map(|l| l.trim().trim_start_matches(['-', '*', '`', ' ']).trim_end_matches('`').trim())
        .filter(|l| l.starts_with("V ") || l.starts_with("V="))
        .take(3)
        .map(|l| {
            let bad = || Err(l.to_string());
            let Some((v, level)) = l[1..].trim_start().strip_prefix('=').and_then(|rest| rest.rsplit_once(';')) else { return bad() };
            let Some(level) = level.trim().strip_prefix("Level").and_then(|x| x.trim_start().strip_prefix('=')).and_then(|x| x.trim().parse::<f64>().ok()).filter(|x| x.is_finite() && *x > 0.0) else { return bad() };
            let v = v.trim();
            let mut depth = 0i32;
            let ok = !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || "_.+-*/^() ".contains(c)) && v.chars().all(|c| {
                depth += match c { '(' => 1, ')' => -1, _ => 0 };
                depth >= 0
            }) && depth == 0;
            if ok {
                Ok((v.to_string(), level))
            } else {
                bad()
            }
        })
        .collect()
}

fn llm_prompt(text: &str, r: &super::induct::Report, reqs: &[super::requirements::ReqPart], ask: &ProveAsk) -> String {
    let mut s = String::from("You help prove the requirements of a Modelica model, a plant with its PLC logic, by induction over its sampled run (one explicit Euler step per Interval, the discrete values as each instant gives them). An invariant is a linear inequality that holds at every step of every run, whatever the free inputs do.\n\nThe model:\n\n");
    s += text;
    s += &format!("\n\nFree inputs: {}\n\nNames an invariant may read, written exactly so:\n", free_said(ask));
    for (n, what) in &r.names {
        s += &format!("- {n}: {what}\n");
    }
    s += "\nInvariants already proven:\n";
    for i in &r.invariants {
        s += &format!("{i}\n");
    }
    s += "\nRequirements not proven yet, and why (z3's state: a step from it breaks the requirement; where no run comes to such a state, an invariant that rules it out is missing):\n";
    for v in r.verdicts.iter().filter(|v| !v.proven && v.cex.is_empty() && !reqs.iter().any(|q| q.inst == v.name && q.kind == ReqKind::Settles)) {
        let text = reqs.iter().find(|q| q.inst == v.name).map(|q| q.text.as_str()).unwrap_or("");
        s += &format!("- {} \"{text}\": {}\n", v.name, v.detail);
    }
    if r.verdicts.iter().any(|v| !v.proven && v.cex.is_empty() && v.detail.contains("window")) {
        s += "\nA Within (its Response within its Time of each rise of its Trigger) is proven by its window: z3 looks for steps from any state the invariants allow where its Trigger rises, as many as its Time takes, without its Response. Invariants that bound the states by the time since a Trigger rose (a timer's start, pre(...rose), against time), or that tie the states at a Trigger's rise to the discrete values, make those windows fewer; the invariants hold at every step of them.\n";
    }
    s += "\nPropose up to 20 new invariants that you believe hold in every state a run reaches and that rule out those states. Answer with the invariants only, one per line, nothing else, each in exactly one of these forms:\n  [GUARD =>] SUM <= NUMBER\n  GUARD [and GUARD] => GUARD\nSUM: terms as `2.5 name` joined by + or -; GUARD: a Boolean name, or `not` and one; NUMBER: a decimal number. As the proven ones above are written.\n";
    s
}

/// Each input's value over time as an expression of time, as a test file's `set` has it: from `v0`,
/// changed to each value at its time (a Boolean's: the times it is true; a value's: if-then-else).
fn timeline(v0: f64, changes: &[(f64, f64)], boolean: bool) -> String {
    if boolean {
        let mut parts = vec![];
        let (mut on, mut since) = (v0 != 0.0, None::<f64>);
        for &(t, v) in changes {
            match (on, v != 0.0) {
                (false, true) => since = Some(t),
                (true, false) => parts.push(match since {
                    None => format!("time < {}", num(t)),
                    Some(a) => format!("time >= {} and time < {}", num(a), num(t)),
                }),
                _ => {}
            }
            on = v != 0.0;
        }
        if on {
            parts.push(since.map_or("true".into(), |a| format!("time >= {}", num(a))));
        }
        return match parts.len() {
            0 => "false".into(),
            1 => parts.remove(0),
            _ => parts.iter().map(|p| format!("({p})")).collect::<Vec<_>>().join(" or "),
        };
    }
    // (a value as found, every digit: rounded, a small flow became 0; the segments as a balanced if, its
    // depth the log of their number: a rate's input walking for hours, thousands of changes, nests some 14
    // deep, not thousands)
    let segs: Vec<(f64, f64)> = std::iter::once((f64::NEG_INFINITY, v0)).chain(changes.iter().copied()).collect();
    fn tree(segs: &[(f64, f64)]) -> String {
        if segs.len() == 1 {
            return format!("{}", segs[0].1);
        }
        let mid = segs.len() / 2;
        format!("(if time < {} then {} else {})", num(segs[mid].0), tree(&segs[..mid]), tree(&segs[mid..]))
    }
    tree(&segs)
}

/// The first of a requirement's counterexamples (the best first) a run of the simulator confirms, at
/// most three tried; none confirmed, the first, said so; none, none.
#[allow(clippy::too_many_arguments)]
fn confirm(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], ask: &ProveAsk, m: &fabelica_prove::model::Model, start: &[f64], cands: &[super::falsify::Cex], inst: &str, model: &str, t0: f64, h: f64, stop: f64, assumptions: &[String]) -> Option<(serde_json::Value, bool)> {
    let mut first = None;
    for c in cands.iter().take(3) {
        progress(&format!("a run of the simulator with {inst}'s counterexample"));
        let v = counterexample(items, dir, libs, ask, m, start, c, inst, model, t0, h, stop, assumptions);
        if v["run"]["confirmed"] == true {
            return Some((v, true));
        }
        first.get_or_insert(v);
    }
    first.map(|v| (v, false))
}

/// A counterexample of a requirement's (`inst`): its input changes, a test file's case that makes them
/// (the model's file its class's name), and a run of the simulator with them (the experiment's
/// StopTime past it where it comes later): confirmed where that run violates the requirement too.
#[allow(clippy::too_many_arguments)]
fn counterexample(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], ask: &ProveAsk, m: &fabelica_prove::model::Model, start: &[f64], c: &super::falsify::Cex, inst: &str, model: &str, t0: f64, h: f64, stop: f64, assumptions: &[String]) -> serde_json::Value {
    let mut by: std::collections::BTreeMap<u32, Vec<(f64, f64)>> = Default::default();
    for ch in &c.changes {
        by.entry(ch.u).or_default().push((t0 + ch.k as f64 * h, ch.v));
    }
    let name = |u: u32| m.vars[u as usize].name.clone();
    let boolean = |u: u32| m.vars[u as usize].boolean;
    let sets: Vec<(String, String)> = by.iter().map(|(u, chs)| (name(*u), timeline(start[*u as usize], chs, boolean(*u)))).collect();
    let changes: Vec<serde_json::Value> = c
        .changes
        .iter()
        .map(|ch| serde_json::json!({ "at": t0 + ch.k as f64 * h, "input": name(ch.u), "value": if boolean(ch.u) { serde_json::json!(ch.v != 0.0) } else { serde_json::json!(ch.v) } }))
        .collect();
    let mut case = serde_json::json!({ "name": format!("counterexample: {inst}"), "model": format!("{}.mo", model.rsplit('.').next().unwrap_or(model)),
        "set": serde_json::Value::Object(sets.iter().map(|(n, e)| (n.clone(), serde_json::json!(e))).collect()), "requirements": { inst: "not violated" } });
    if !ask.params.is_empty() {
        case["param"] = serde_json::Value::Object(ask.params.iter().map(|(n, v)| (n.clone(), serde_json::json!(v))).collect());
    }
    // (the run: to a step past the violation; the case to the sample it is told at, always: past it its
    // inputs stay as last set, and an assumption they break later would fail the case once the model is fixed)
    let end = c.at + 2.0 * h;
    case["stop"] = (t0 + ((c.at - t0) / h - 1e-9).ceil().max(1.0) * h).into();
    let run = (|| -> Result<serde_json::Value, String> {
        let longer;
        let items = if end > stop {
            longer = load(&run_to(&write(items)?, (end / h).ceil() * h)?);
            &longer[..]
        } else {
            items
        };
        let given = Given { inputs: sets.clone(), params: ask.params.clone(), ..Given::default() };
        let (id, _, _, stopped) = run_to_end_given(items, dir, libs, &given)?;
        let all = requirement_verdicts(id).unwrap_or_default();
        let v = all.iter().find(|v| v.inst == inst).ok_or("its run judged no such requirement")?;
        // (a run that breaks an assumption first is none the requirement is claimed for: not confirmed)
        let at = v.at.unwrap_or(f64::INFINITY);
        let first = all.iter().find(|a| assumptions.contains(&a.inst) && a.verdict == "not met" && a.at.unwrap_or(f64::INFINITY) <= at);
        // (one the run cannot watch, declared with others: not judged, so not confirmed)
        let unwatched = all.iter().find(|a| assumptions.contains(&a.inst) && a.detail == super::requirements::UNWATCHED);
        let mut o = serde_json::json!({ "confirmed": v.verdict == "violated" && first.is_none() && unwatched.is_none(), "verdict": v.verdict, "at": v.at, "detail": v.detail, "stopped": stopped });
        if let Some(a) = first {
            o["assumption"] = serde_json::json!({ "inst": a.inst, "at": a.at });
        } else if let Some(a) = unwatched {
            o["assumption"] = serde_json::json!({ "inst": a.inst, "unwatched": true });
        }
        Ok(o)
    })()
    .unwrap_or_else(|e| serde_json::json!({ "confirmed": false, "error": e }));
    // (the case to the confirming run's violation itself: its run ends there and judges it at that last
    // instant, before any sample an assumption breaks at; the tab's replay to a step past it, the StopTime
    // at least)
    if let Some(at) = run["at"].as_f64().filter(|_| run["confirmed"] == true) {
        // (a hair past it, its event's rounding: an off-grid deadline at the run's very end judged; a run of
        // some length where it is at the start)
        case["stop"] = (at + 1e-9 * at.abs().max(1.0)).max(t0 + 1e-3 * h).into();
    }
    let replay = if end > stop { (end / h).ceil() * h } else { stop };
    serde_json::json!({ "changes": changes, "at": c.at, "why": c.why, "run": run, "case": case, "past_stop_time": end > stop, "replay_stop": replay })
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

    /// RoomTemperatureControl: its PI loop linear while the heater is between its limits, stable (a power of
    /// its step contracts); its three InRange and its Settles proven for all time for any set point and outside
    /// temperature in their ranges, the gains changing at every step, by the bounds the certificate gives
    /// (the Settles' from its Time on), the region's flow exact. With a heater of 6 kW the controller reaches
    /// its limit: no certificate, said why. An outside temperature with a rate; a rate on a constant refused.
    #[test]
    fn a_linear_loop_is_proven_for_all_time() {
        let s = |x: &str| x.to_string();
        const PL0: &str = " annotation(Placement(transformation(extent = {{-2, -2}, {2, 2}})))";
        let text = EXAMPLES.iter().find(|e| e.0 == "RoomTemperatureControl").unwrap().1;
        let ask = ProveAsk { constant: vec![(s("SP"), 20.0, 22.0), (s("TOUT"), -10.0, -3.0)], ranges: vec![(s("GAINS"), 0.0, 0.5)], induct: true, ..ProveAsk::default() };
        let (v, all) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert!(all && got == [("comfort", "proven"), ("heater", "proven"), ("radiatorSafe", "proven"), ("settled", "proven")], "{got:?} {}", v["linear"]);
        // (comfort by the certificate's bounds alone, its U within its Min and Max)
        assert!(v["requirements"][0]["needs"][0].as_str().unwrap_or_default().starts_with("the linear loop's bounds: comfort.U within 18.07"), "{}", v["requirements"][0]);
        let settled = v["requirements"][3]["needs"][0].as_str().unwrap_or_default();
        assert!(settled.starts_with("the linear loop's certificate: U − Reference within -0.8") && settled.ends_with("from 21600 s on"), "{settled}");
        assert_eq!(v["flow"]["exact"], true, "{}", v["flow"]);
        let room: Vec<f64> = v["linear"]["bounds"]["room.T"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        // (the morning's 19 °C within them, the overshoot of 22 °C's set point too)
        assert!(room[0] > 18.0 && room[0] < 19.0 && room[1] > 23.0 && room[1] < 25.0, "{room:?}");
        assert!(v["linear"]["contraction"].as_f64().unwrap() < 1e-2 && v["linear"]["region"].as_array().unwrap().len() == 2, "{}", v["linear"]);
        let small = text.replace("power(k = 10/100)", "power(k = 6/100)");
        let (v, all) = prove_json(&load(&small), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let why = v["linear"]["why"].as_str().unwrap_or_default();
        assert!(!all && why.starts_with("tic.limited: a switch it passes changes its branch") && why.ends_with("a limit reached"), "{why}");
        // (the outside temperature in −10…−5 °C: free at every step, the heater reaches its limit; by at most
        // 0.72 K an hour, the heater and the radiator proven, the room a little below comfort's 18 °C)
        let cold = |rate: Option<f64>| ProveAsk { constant: vec![(s("SP"), 20.0, 22.0)], ranges: vec![(s("GAINS"), 0.0, 0.5), (s("TOUT"), -10.0, -5.0)], rates: rate.map(|r| vec![(s("TOUT"), r)]).unwrap_or_default(), induct: true, ..ProveAsk::default() };
        let (v, _) = prove_json(&load(text), None, &[], &cold(None)).unwrap_or_else(|e| panic!("{e}"));
        assert!(v["linear"]["why"].as_str().unwrap_or_default().ends_with("a limit reached"), "{}", v["linear"]);
        let (v, _) = prove_json(&load(text), None, &[], &cold(Some(0.0002))).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert_eq!(got, [("comfort", "not proven"), ("heater", "proven"), ("radiatorSafe", "proven"), ("settled", "not proven")], "{}", v["linear"]);
        assert!(v["requirements"][3]["detail"].as_str().unwrap_or_default().starts_with("by the linear loop's certificate U − Reference lies between"), "{}", v["requirements"][3]);
        let room: Vec<f64> = v["linear"]["bounds"]["room.T"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert!(room[0] > 17.5 && room[0] < 18.0, "{room:?}");
        let off = prove_json(&load(text), None, &[], &ProveAsk { rates: vec![(s("SP"), 0.001)], ..cold(None) }).err().unwrap_or_default();
        assert!(off.starts_with("--rate SP: a rate for an input free in a range"), "{off}");
        // (a Settles after a Trigger at any instant, a button the loop does not read: from any state it reaches,
        // the gains constant, within 1 K from 6 h on)
        let stepped = text.replace("Tolerance = 1, Time = 21600)", "Tolerance = 1, Time = 21600, Trigger = STEP)").replace("  Fabelica.Interfaces.RealInput SP(", &format!("  Fabelica.Interfaces.BooleanInput STEP(start = false){PL0};\n  Fabelica.Interfaces.RealInput SP("));
        let ask = ProveAsk { constant: vec![(s("SP"), 20.0, 22.0), (s("TOUT"), -10.0, -3.0), (s("GAINS"), 0.0, 0.5)], free: vec![s("STEP")], induct: true, ..ProveAsk::default() };
        let (v, _) = prove_json(&load(&stepped), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((v["requirements"][3]["inst"].as_str(), v["requirements"][3]["verdict"].as_str()), (Some("settled"), Some("proven")), "{}", v["requirements"][3]);
        // (a tank's outflow √h: smooth, with a slope at the start, not linear: no certificate)
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let tank = format!("model Tank\n  Fabelica.Interfaces.RealInput Q(start = 1){PL};\n  Real h(start = 1, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = h, Min = 0, Max = 10){PL};\nequation\n  der(h) = Q - sqrt(h);\n  annotation(experiment(StopTime = 100, Interval = 1));\nend Tank;\n");
        let (v, _) = prove_json(&load(&tank), None, &[], &ProveAsk { constant: vec![(s("Q"), 0.5, 1.5)], induct: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        let why = v["linear"]["why"].as_str().unwrap_or_default();
        assert!(why.ends_with("a function of the loop's values, not linear"), "{why}");
    }

    /// A counterexample cut down beside a rate's input, one change at every step kept: the other inputs'
    /// changes among them in the order of their steps, the run confirming it.
    #[test]
    fn a_counterexample_beside_a_rate_keeps_its_order() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let s = |x: &str| x.to_string();
        let text = format!("model Rated\n  Fabelica.Interfaces.BooleanInput B(start = false){PL};\n  Fabelica.Interfaces.RealInput R(start = 0){PL};\n  Real x(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.Always never(Condition = not B){PL};\nequation\n  der(x) = R - x;\n  annotation(experiment(StopTime = 20, Interval = 0.5));\nend Rated;\n");
        let ask = ProveAsk { free: vec![s("B")], ranges: vec![(s("R"), -1.0, 1.0)], rates: vec![(s("R"), 0.1)], induct: true, ..ProveAsk::default() };
        let (v, _) = prove_json(&load(&text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][0];
        assert_eq!(r["verdict"], "violated", "{r}");
        let at: Vec<f64> = r["counterexample"]["changes"].as_array().unwrap().iter().map(|c| c["at"].as_f64().unwrap()).collect();
        assert!(at.windows(2).all(|w| w[0] <= w[1]), "{at:?}");
    }

    /// A counterexample's input as a balanced if: three changes as two levels, ten thousand (a rate's input
    /// walking for hours) nested some 14 deep, not ten thousand.
    #[test]
    fn a_counterexample_s_input_nests_by_its_log() {
        assert_eq!(timeline(1.0, &[(1.0, 2.0), (2.0, 3.0), (3.0, 4.0)], false), "(if time < 2 then (if time < 1 then 1 else 2) else (if time < 3 then 3 else 4))");
        let many: Vec<(f64, f64)> = (1..=10_000).map(|k| (k as f64, k as f64)).collect();
        let text = timeline(0.0, &many, false);
        let (mut depth, mut most) = (0i32, 0i32);
        for c in text.chars() {
            depth += match c { '(' => 1, ')' => -1, _ => 0 };
            most = most.max(depth);
        }
        assert!(depth == 0 && most <= 16, "{most}");
    }

    /// What the certificates refuse rather than bound wrongly: a set point an accumulator raises at every tick
    /// (a cycle through pre(): a mode), a measurement quantized by floor (not linear), a value asked for that
    /// is not linear (no bound of the certificate's: z3 alone decides it), a rate that is no number.
    #[test]
    fn the_certificates_refuse_what_they_cannot_bound() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let s = |x: &str| x.to_string();
        let loop_with = |decl: &str, eqs: &str, sp: &str, pv: &str| format!("model L\n  Fabelica.Interfaces.RealInput D(start = 0){PL};\n{decl}  Fabelica.Automation.Control.PIDController tic(Kp = 1, Tn = 20, YStart = 20, SP = {sp}, PV = {pv}){PL};\n  Modelica.Blocks.Continuous.FirstOrder plant(k = 1, T = 10, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 20, u = tic.Y + D){PL};\n  Fabelica.Automation.Requirements.InRange y(U = plant.y, Min = 0, Max = 100){PL};\n  Fabelica.Automation.Requirements.InRange sq(U = plant.y*plant.y, Min = 0, Max = 10000){PL};\nequation\n{eqs}  annotation(experiment(StopTime = 100, Interval = 1));\nend L;\n");
        let ask = ProveAsk { ranges: vec![(s("D"), -1.0, 1.0)], induct: true, ..ProveAsk::default() };
        let why = |text: &str| -> String {
            let (v, _) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
            v["linear"]["why"].as_str().unwrap_or_default().to_string()
        };
        let plain = loop_with("", "", "20", "plant.y");
        let (v, _) = prove_json(&load(&plain), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        assert!(v["linear"]["bounds"]["y.U"].is_array() && v["linear"]["bounds"].get("sq.U").is_none(), "{}", v["linear"]);
        let ramp = loop_with("  discrete Real sp(start = 20, fixed = true);\n", "  when sample(0, 1) then\n    sp = min(pre(sp) + 0.01, 22);\n  end when;\n", "sp", "plant.y");
        assert!(why(&ramp).contains("a discrete value the dynamics read that changes"), "{}", why(&ramp));
        let quantized = loop_with("", "", "20", "floor(plant.y*10)/10");
        assert!(why(&quantized).ends_with("not linear"), "{}", why(&quantized));
        let inf = prove_json(&load(&plain), None, &[], &ProveAsk { rates: vec![(s("D"), f64::INFINITY)], ..ask.clone() }).err().unwrap_or_default();
        assert!(inf.starts_with("--rate D: a number of at least 0"), "{inf}");
        // (a count beside the tank: no bound of the Lyapunov function's for it, and not proven for all time)
        let tank = EXAMPLES.iter().find(|e| e.0 == "DrainingTank").unwrap().1.replacen("equation\n", &format!("  discrete Integer n(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange cnt(U = n, Max = 5000){PL};\nequation\n  when sample(0, 1) then\n    n = pre(n) + 1;\n  end when;\n"), 1);
        let (v, _) = prove_json(&load(&tank), None, &[], &ProveAsk { ranges: vec![(s("QD"), -0.002, 0.002)], induct: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        let cnt = v["requirements"].as_array().unwrap().iter().find(|r| r["inst"] == "cnt").unwrap();
        assert!(v["lyapunov"]["bounds"].is_object() && v["lyapunov"]["bounds"].get("cnt.U").is_none() && cnt["verdict"] != "proven", "{} {cnt}", v["lyapunov"]);
        // (a mode an input constant in a range sets: two of them, the flow exact in each)
        let modes = format!("model Modes\n  Fabelica.Interfaces.RealInput SP(start = 20){PL};\n  Real x(start = 0, fixed = true);\n  Boolean hot = SP > 21;\n  Real k = if hot then 2 else 1;\n  Fabelica.Automation.Requirements.InRange r(U = x, Min = -1, Max = 2){PL};\nequation\n  der(x) = 1 - k*x;\n  annotation(experiment(StopTime = 20, Interval = 0.5));\nend Modes;\n");
        let (v, _) = prove_json(&load(&modes), None, &[], &ProveAsk { constant: vec![(s("SP"), 20.0, 22.0)], induct: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        assert!(v["flow"]["exact"] == true && v["flow"]["modes"] == 2, "{}", v["flow"]);
    }

    /// DrainingTank: its outlet's square root rules out a linear certificate; a Lyapunov function about its
    /// rest, kept by every Euler step over its boxes, bounds its states, and with those the induction proves
    /// both requirements for a second inflow free at every step. With the set point constant in a range too,
    /// no level is kept: said why. A function given (a LyapunovFunction block) about the rest the set point
    /// sets is kept where none of its own is; a Settles proven by V's fall.
    #[test]
    fn a_nonlinear_loop_is_proven_by_a_lyapunov_function() {
        let s = |x: &str| x.to_string();
        let text = EXAMPLES.iter().find(|e| e.0 == "DrainingTank").unwrap().1;
        let ask = ProveAsk { ranges: vec![(s("QD"), -0.002, 0.002)], induct: true, ..ProveAsk::default() };
        let (v, all) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert!(all && got == [("inBand", "proven"), ("pumpFree", "proven")], "{got:?} {}", v["lyapunov"]);
        // (the band stands on the function's bounds, its step names them)
        let needs = v["requirements"][0]["needs"].as_array().unwrap_or_else(|| panic!("{}", v["requirements"]));
        assert!(needs.iter().any(|n| n == "the Lyapunov function's bounds, facts of every step"), "{needs:?}");
        assert!(v["linear"]["why"].as_str().unwrap_or_default().ends_with("not linear"), "{}", v["linear"]);
        let level: Vec<f64> = v["lyapunov"]["bounds"]["level.y"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        // (its level set about 0.5 m, the start's 0.4 m inside)
        assert!(level[0] < 0.4 && level[0] > 0.0 && level[1] > 0.5 && level[1] < 1.0, "{level:?}");
        // (started at its rest, V there about 0: levels of their own, proven too)
        let rest = text.replace("y_start = 0.4", "y_start = 0.5");
        let (v, all) = prove_json(&load(&rest), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        assert!(all && v["lyapunov"]["level"].is_number(), "{}", v["lyapunov"]);
        let ask = ProveAsk { constant: vec![(s("SP"), 0.45, 0.55)], ..ask };
        let (v, all) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        // (the set point constant anywhere from 0.45 to 0.55 m too: a level kept about the middle's rest, V's
        // change over a box by its identity; its bounds, the level 0.06 … 0.94 m, too wide for z3's step to keep
        // the band)
        let level: Vec<f64> = v["lyapunov"]["bounds"]["level.y"].as_array().unwrap_or_else(|| panic!("{}", v["lyapunov"])).iter().map(|x| x.as_f64().unwrap()).collect();
        assert!(!all && level[0] < 0.1 && level[1] > 0.9 && v["requirements"][0]["verdict"] == "not proven", "{level:?} {}", v["requirements"]);
        // (a set point anywhere from 0.3 to 0.7 m, the start at 0.5 m: no level of the automatic function about
        // one rest kept; one given about the rest the set point sets, quadratic in level and integral, kept at
        // 30 by its boxes; V at most 30 a fact of every step, the level within 0.05 … 0.95 m proven by it)
        let lyap = |v: &str, level: &str| {
            rest.replace("  Fabelica.Automation.Requirements.InRange inBand", &format!("  Fabelica.Automation.Requirements.LyapunovFunction lyap(V = {v}, Level = {level}) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Fabelica.Automation.Requirements.InRange inBand"))
                .replace("Min = 0.3, Max = 0.7", "Min = 0.05, Max = 0.95")
        };
        // (DrainingTankAnySetPoint)
        let wide = ProveAsk { constant: vec![(s("SP"), 0.3, 0.7)], induct: true, ..ProveAsk::default() };
        let any = EXAMPLES.iter().find(|e| e.0 == "DrainingTankAnySetPoint").unwrap().1;
        let (v, all) = prove_json(&load(any), None, &[], &wide).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert!(v["lyapunov"]["why"].as_str().unwrap_or_default().starts_with("no level of the Lyapunov function about the rest kept by every step"), "{}", v["lyapunov"]);
        assert!(all && got == [("inBand", "proven"), ("lyap", "proven")], "{}", v["requirements"]);
        let needs = v["requirements"][0]["needs"].as_array().unwrap_or_else(|| panic!("{}", v["requirements"]));
        assert!(needs.iter().any(|n| n == "lyap's bounds, V at most 30, facts of every step"), "{needs:?}");
        assert!(v["requirements"][1]["needs"][0].as_str().unwrap_or_default().starts_with("its boxes: V at most 30 kept by every step"), "{}", v["requirements"][1]);
        // (the level's error alone: not kept where the integral drives the level away, said why)
        let (v, _) = prove_json(&load(&lyap("(level.y - SP)^2", "0.05")), None, &[], &wide).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][0];
        assert!(r["verdict"] == "not proven" && r["detail"].as_str().unwrap_or_default().contains("by its boxes not: a step from"), "{r}");
        // (a V that reads the time: refused, not judged at its start value)
        let (v, _) = prove_json(&load(&lyap("(level.y - SP)^2 + time", "100")), None, &[], &wide).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][0];
        assert!(r["detail"].as_str().unwrap_or_default().contains("by its boxes not: its V reads a value that changes beside the loop"), "{r}");
        // (a Settles by the given V's fall for every set point: out of boxes before V's change went by its
        // identities and the states along the rest the set point moves)
        let settled = any.replace("  Fabelica.Automation.Requirements.InRange inBand", "  Fabelica.Automation.Requirements.Settles settled(U = level.y, Reference = SP, Tolerance = 0.1, Time = 3600) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Automation.Requirements.InRange inBand");
        let (v, _) = prove_json(&load(&settled), None, &[], &wide).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][0];
        assert!(r["verdict"] == "proven" && r["needs"][0].as_str().unwrap_or_default().starts_with("lyap's V: V falls from 30 to 3.75 within 3600 steps"), "{r}");
        // (a Settles by V's fall: the level within 2 cm of its set point an hour after any instant, the
        // function's levels halved down to one whose set holds it, each band left within a share of the
        // hour; within 10 minutes not by it, V not falling that fast everywhere in its level set, but by a
        // second function of the step scaled by 1/r, falling at least by r² a step about the rest; within
        // 5 minutes by neither, each halving of that one some 45 steps)
        let settles = |time: &str| text.replace("  Fabelica.Automation.Requirements.InRange inBand", &format!("  Fabelica.Automation.Requirements.Settles settled(U = level.y, Reference = SP, Tolerance = 0.02, Time = {time}) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Fabelica.Automation.Requirements.InRange inBand"));
        let plain = ProveAsk { induct: true, ..ProveAsk::default() };
        let (v, _) = prove_json(&load(&settles("3600")), None, &[], &plain).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][0];
        assert!(r["verdict"] == "proven" && r["needs"][0].as_str().unwrap_or_default().starts_with("the Lyapunov function: V falls from"), "{r}");
        let (v, _) = prove_json(&load(&settles("600")), None, &[], &plain).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][0];
        assert!(r["verdict"] == "proven" && r["needs"][0].as_str().unwrap_or_default().starts_with("the Lyapunov function fitted to its fall: V falls from"), "{r}");
        let (v, _) = prove_json(&load(&settles("300")), None, &[], &plain).unwrap_or_else(|e| panic!("{e}"));
        let d = v["requirements"][0]["detail"].as_str().unwrap_or_default();
        assert!(d.contains("by the Lyapunov function: V does not fall from") && d.contains("by the Lyapunov function fitted to its fall: V does not fall from"), "{d}");
    }

    /// A learned correction in the loop (LearnedDrainingTank, an MLPController through its for loops): its
    /// network read, the bound its correction stays within whatever it sees found by its own update, and
    /// the correction taken as any value within it at every step, a disturbance: the band proven with the
    /// needs naming it, the block's own invariants kept (one bound by a negated parameter). A limit of 4 %:
    /// not proven.
    #[test]
    fn a_learned_correction_is_proven_within_its_bound() {
        let text = EXAMPLES.iter().find(|e| e.0 == "LearnedDrainingTank").unwrap().1;
        let ask = ProveAsk { ranges: vec![("QD".to_string(), -0.002, 0.002)], induct: true, ..ProveAsk::default() };
        let (v, all) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][0];
        assert!(all && r["verdict"] == "proven", "{r} {}", v["lyapunov"]);
        let needs: Vec<&str> = r["needs"].as_array().unwrap().iter().filter_map(|n| n.as_str()).collect();
        assert!(needs.iter().any(|n| n.starts_with("the Lyapunov function's bounds, learned.Residual any value within -3 … 3 (its update's own bound)")), "{needs:?}");
        let fates: Vec<(&str, &str)> = v["library_invariants"].as_array().unwrap().iter().map(|l| (l["invariant"].as_str().unwrap(), l["fate"].as_str().unwrap_or(""))).collect();
        assert_eq!(fates, [("learned.Residual <= learned.ResidualMax", "kept"), ("learned.Residual >= -learned.ResidualMax", "kept")]);
        let wide = text.replace("ResidualMax = 3,", "ResidualMax = 4,");
        let (v, all) = prove_json(&load(&wide), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        assert!(!all && v["requirements"][0]["verdict"] == "not proven", "{}", v["requirements"]);
    }

    /// A drive running to its end stop, by induction: the step stops at the switch as the forward proof's
    /// does (where a switch crosses between a step's ends, located linearly, the next leg from there on its
    /// new side; two of one surface together; one the leg does not move keeps its side); a door ramp, a
    /// cabin that waits for its door, a limited integrator. A switch crossed back and forth within a step,
    /// a sliding mode, not proven.
    #[test]
    fn a_step_stops_at_a_switch_by_induction() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let verdicts = |text: &str, free: &[&str]| -> Vec<(String, String, Option<f64>)> {
            let ask = ProveAsk { free: free.iter().map(|f| f.to_string()).collect(), induct: true, ..ProveAsk::default() };
            let (v, _) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
            v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap().to_string(), r["verdict"].as_str().unwrap().to_string(), r["at"].as_f64())).collect()
        };
        let s = |x: &str| x.to_string();
        let door = format!("model Door\n  Fabelica.Interfaces.BooleanInput OPEN(start = false){PL};\n  Real pos(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = pos, Min = -0.001, Max = 1.001){PL};\n  Fabelica.Automation.Requirements.InRange tight(U = pos, Min = 0, Max = 0.95){PL};\nequation\n  der(pos) = if OPEN and pos < 1 then 0.3 elseif not OPEN and pos > 0 then -0.3 else 0;\n  annotation(experiment(StopTime = 20, Interval = 1));\nend Door;\n");
        assert_eq!(verdicts(&door, &["OPEN"]), [(s("r"), s("proven"), None), (s("tight"), s("violated"), Some(4.0))]);
        // (beside a Within, whose bookkeeping the run keeps: values the step holds that no equation sets)
        let within = door.replace("model Door", "model DoorW").replace("end Door;", "end DoorW;").replace("equation\n", &format!("  Fabelica.Automation.Requirements.Within opened(Trigger = OPEN, Response = pos > -1, Time = 5){PL};\nequation\n"));
        assert_eq!(verdicts(&within, &["OPEN"]), [(s("r"), s("proven"), None), (s("tight"), s("violated"), Some(4.0)), (s("opened"), s("proven"), None)]);
        // (a window longer than the induction unrolls: not proven, the reason said, not hours of z3)
        let long = verdicts(&within.replace("Time = 5", "Time = 2000"), &["OPEN"]);
        assert_eq!(long[2], (s("opened"), s("not proven"), None));
        // (the cabin moves only with its door shut, stops at 3.15 m, the door opens: three switches in a step)
        let car = format!("model Car\n  Fabelica.Interfaces.BooleanInput UP(start = false){PL};\n  Real pos(start = 0, fixed = true);\n  Real door(start = 0, fixed = true);\n  Boolean moving = UP and pos < 3.15;\n  Fabelica.Automation.Requirements.InRange inShaft(U = pos, Min = 0, Max = 3.15){PL};\nequation\n  der(pos) = if moving and door <= 0 then 0.35 else 0;\n  der(door) = if not moving and door < 1 then 0.5 elseif moving and door > 0 then -0.5 else 0;\n  annotation(experiment(StopTime = 30, Interval = 1));\nend Car;\n");
        assert_eq!(verdicts(&car, &["UP"]), [(s("inShaft"), s("proven"), None)]);
        let lim = format!("model Lim\n  Fabelica.Interfaces.BooleanInput UP(start = false){PL};\n  Modelica.Blocks.Continuous.LimIntegrator car(k = 1, outMax = 6.05, outMin = 0, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0, u = if UP then 0.35 else -0.35){PL};\n  Fabelica.Automation.Requirements.InRange inShaft(U = car.y, Min = 0, Max = 6.05){PL};\n  annotation(experiment(StopTime = 60, Interval = 1));\nend Lim;\n");
        assert_eq!(verdicts(&lim, &["UP"]), [(s("inShaft"), s("proven"), None)]);
        let back = format!("model Back\n  Real pos(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = pos, Min = -0.001, Max = 1.001){PL};\nequation\n  der(pos) = if pos < 1 then 0.3 else -0.5;\n  annotation(experiment(StopTime = 20, Interval = 1));\nend Back;\n");
        let back = verdicts(&back, &[]);
        assert!(back.len() == 1 && back[0].1 == "not proven", "{back:?}");
    }

    /// A discrete value that rises a little each sample bounds nothing: its update's own bound found only where the
    /// update keeps the interval it is asked over, not a rounding wider (y rising 5e-10 a sample was taken for one
    /// within 1e-9 of 1, and x <= 1.1, which y's rise breaks after 1e8 s, proven).
    #[test]
    fn a_drifting_discrete_value_bounds_nothing() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model Drift\n  Real x(start = 1, fixed = true);\n  discrete Real y(start = 1, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = x, Min = 0, Max = 1.1){PL};\nequation\n  when sample(0, 0.5) then\n    y = pre(y) + 5e-10;\n  end when;\n  der(x) = -x^3 + y;\n  annotation(experiment(StopTime = 10, Interval = 0.5));\nend Drift;\n");
        let (v, _) = prove_json(&load(&text), None, &[], &ProveAsk { induct: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        assert!(v["requirements"][0]["verdict"] != "proven", "{v}");
    }

    /// A function's for loop counting down (`for i in 3:-1:1`) followed as it runs, not taken as no passes (its
    /// output then its start, 0, and the requirement on it violated for a value the plant never has).
    #[test]
    fn a_loop_counting_down_is_followed() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model Rev\n  function back\n    input Real x[3];\n    output Real y;\n  algorithm\n    y := 0;\n    for i in 3:-1:1 loop\n      y := 10*y + x[i];\n    end for;\n  end back;\n  Real z(start = 1, fixed = true);\n  Real v = back({{1, 2, 3}}*z);\n  Fabelica.Automation.Requirements.InRange r(U = v, Min = 320.5, Max = 321.5){PL};\nequation\n  der(z) = 0;\n  annotation(experiment(StopTime = 2, Interval = 0.5));\nend Rev;\n");
        let (v, _) = prove_json(&load(&text), None, &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v["requirements"][0]["verdict"], "proven", "{v}");
    }

    /// A plant at rest after its run (`--induct --until`): the run to its end proven by its enclosure, the time after it
    /// by induction from where the run is there; one that rises on after it, slowly, violated where it leaves its range,
    /// the runs from there finding it, the simulator's confirming it.
    #[test]
    fn a_run_closed_at_its_end_is_proven_for_all_time() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let fill = |after: &str| format!("model Fill\n  Real x(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = x, Min = 0, Max = 6){PL};\nequation\n  der(x) = if time < 5 then 1 else {after};\n  annotation(experiment(StopTime = 10, Interval = 0.5));\nend Fill;\n");
        // (closed at its StopTime, as the Requirements tab asks; at a time given, as the command line's --until)
        let (v, _) = prove_json(&load(&fill("0")), None, &[], &ProveAsk { induct: true, close: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v["requirements"][0]["verdict"], "proven", "{v}");
        assert!(v["from"] == 10.0 && v["closed"]["until"] == 10.0, "{v}");
        let (v, _) = prove_json(&load(&fill("0.01")), None, &[], &ProveAsk { induct: true, until: Some(10.0), ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        assert!(v["requirements"][0]["verdict"] == "violated" && v["requirements"][0]["at"] == 105.5, "{v}");
        // (a Within waiting at the run's end, its deadline after it: not closed, the run's verdicts said, not a success)
        let wait = format!("model Wait\n  Fabelica.Automation.Requirements.Within w(Trigger = time > 9.2, Response = time > 12, Time = 5){PL};\n  annotation(experiment(StopTime = 10, Interval = 0.5));\nend Wait;\n");
        let (v, all) = prove_json(&load(&wait), None, &[], &ProveAsk { induct: true, close: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        assert!(!all && v["note"].as_str().is_some_and(|n| n.contains("not closed")), "{v}");
        // (one answered in the run, its Trigger high still at its end: no rise there, proven for all time)
        let answered = wait.replace("Trigger = time > 9.2, Response = time > 12", "Trigger = time > 2, Response = time > 4 and time < 6");
        let (v, all) = prove_json(&load(&answered), None, &[], &ProveAsk { induct: true, close: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        assert!(all && v["requirements"][0]["verdict"] == "proven" && v["closed"]["until"] == 10.0, "{v}");
    }

    /// A PLC's code as a PLC programmer writes it: an algorithm in `when sample()`, a clock every second
    /// sample counted as the run counts it (its tick at the start in the start values, not again), a PLC
    /// cycle shorter than the Interval stepped by it, one off every sample refused; a step chain's t[k];
    /// pre() of a continuous variable and of a state (a PI controller's at its hold's release).
    #[test]
    fn a_plc_s_sampled_code_is_proven() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let s = |x: &str| x.to_string();
        let alg = format!("model Alg\n  Fabelica.Interfaces.BooleanInput B(start = false){PL};\n  discrete Integer n(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = n, Min = 0, Max = 3){PL};\nalgorithm\n  when sample(0, 0.5) then\n    n := if B then min(pre(n) + 1, 3) else 0;\n  end when;\n  annotation(experiment(StopTime = 5, Interval = 0.5));\nend Alg;\n");
        assert_eq!(proved_text(&alg, &ProveAsk { free: vec![s("B")], induct: true, ..ProveAsk::default() }), [(s("r"), s("proven"), None)]);
        // (the run: n 1 at 0 s, 6 at 5 s)
        let ticks = |iv: &str, start: &str| format!("model Ticks\n  discrete Integer n(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange six(U = n, Max = 6){PL};\n  Fabelica.Automation.Requirements.InRange five(U = n, Max = 5){PL};\nequation\n  when sample({start}, 1) then\n    n = pre(n) + 1;\n  end when;\n  annotation(experiment(StopTime = 5, Interval = {iv}));\nend Ticks;\n");
        // (a clock at every step: its when in an equation section rumoca writes `sample(…) or not always`, each
        // tick an event, not one rise)
        for iv in ["0.5", "0.3", "1"] {
            let (v, _) = prove_json(&load(&ticks(iv, "0")), None, &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
            let got: Vec<(&str, &str, Option<f64>)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap(), r["at"].as_f64())).collect();
            assert_eq!(got, [("six", "proven", None), ("five", "violated", Some(5.0))], "{iv}");
            assert_eq!(v["step"].as_f64(), Some(match iv { "0.5" => 0.5, "1" => 1.0, _ => 0.1 }));
        }
        // (no clock: the Interval as it is, a third of a second not rounded)
        let third = format!("model Third\n  Real x(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = x, Max = 10){PL};\nequation\n  der(x) = 1;\n  annotation(experiment(StopTime = 2, Interval = 0.3333333333333333));\nend Third;\n");
        let (v, _) = prove_json(&load(&third), None, &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v["step"].as_f64(), Some(0.3333333333333333));
        // (a when on a clock and a value, `sample(0, 0.5) and running`: at each tick it holds at, the clock at
        // every step; the run: n 8 at 5 s)
        let both = format!("model Both\n  discrete Integer n(start = 0, fixed = true);\n  Boolean running = time > 1.2;\n  Fabelica.Automation.Requirements.InRange eight(U = n, Max = 8){PL};\n  Fabelica.Automation.Requirements.InRange seven(U = n, Max = 7){PL};\nequation\n  when sample(0, 0.5) and running then\n    n = pre(n) + 1;\n  end when;\n  annotation(experiment(StopTime = 5, Interval = 0.5));\nend Both;\n");
        let (v, _) = prove_json(&load(&both), None, &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(&str, &str, Option<f64>)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap(), r["at"].as_f64())).collect();
        assert_eq!(got, [("eight", "proven", None), ("seven", "violated", Some(5.0))]);
        // (pre() of a continuous variable, its value just before an instant: any value, folded to no constant; a
        // claim on it alone not proven (y at most 2, its own claim on pre(y) + 1 under 2.5 not either), one
        // clamped as a transmitter's last good value proven within its clamp)
        let left = format!("model Left\n  Real x(start = 0, fixed = true);\n  Real y = 2*x;\n  discrete Real seen(start = 0, fixed = true);\n  discrete Real kept(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = seen, Max = 10){PL};\n  Fabelica.Automation.Requirements.InRange k(U = kept, Min = 0, Max = 2){PL};\n  Fabelica.Automation.Requirements.InRange p(U = seen + 1, Max = 100){PL};\nequation\n  der(x) = 1 - x;\n  when sample(0, 1) then\n    seen = pre(y) + 1;\n    kept = min(max(pre(y), 0), 2);\n  end when;\n  annotation(experiment(StopTime = 5, Interval = 0.5));\nend Left;\n");
        let (v, _) = prove_json(&load(&left), None, &[], &ProveAsk { induct: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert_eq!(got, [("r", "not proven"), ("k", "proven"), ("p", "not proven")]);
        // (a plant that is not linear beside a cycle that refines the step: the induction's Euler step of the
        // cycle is not the run's, refused, the Interval to set said; the forward proof encloses the flow itself,
        // at any step)
        let curved = format!("model Curved\n  Real x(start = 1, fixed = true);\n  discrete Integer n(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = x, Min = 0.1){PL};\nequation\n  der(x) = -x*x;\n  when sample(0, 0.1) then\n    n = pre(n) + 1;\n  end when;\n  annotation(experiment(StopTime = 5, Interval = 1));\nend Curved;\n");
        let refused = prove_json(&load(&curved), None, &[], &ProveAsk { induct: true, ..ProveAsk::default() }).err().unwrap_or_default();
        assert!(refused.contains("set the Interval to 0.1 s, the cycle's, to prove it"), "{refused}");
        let (v, _) = prove_json(&load(&curved), None, &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
        assert!(v["flow"]["enclosed"] == true && v["step"].as_f64() == Some(0.1), "{} {}", v["flow"], v["step"]);
        let off = prove_json(&load(&ticks("0.5", "0.123457")), None, &[], &ProveAsk::default()).err().unwrap_or_default();
        assert!(off.contains("its instants are not all at the run's samples"), "{off}");
        let chain = format!("model Chain\n  Fabelica.Interfaces.BooleanInput GO(start = false){PL};\n  Fabelica.Automation.Sampled.StepChain chain(N = 3, Start = GO, Reset = false, Transition = {{GO, not GO, GO}}){PL};\n  Fabelica.Automation.Requirements.Always steps(Condition = chain.Step >= 0 and chain.Step <= 3){PL};\n  annotation(experiment(StopTime = 5, Interval = 0.1));\nend Chain;\n");
        assert_eq!(proved_text(&chain, &ProveAsk { free: vec![s("GO")], induct: true, ..ProveAsk::default() }), [(s("steps"), s("proven"), None)]);
        let pi = format!("model Pi\n  Fabelica.Interfaces.RealInput SP(start = 50){PL};\n  Fabelica.Automation.Control.PIDController tic(Kp = 1, Tn = 20){PL};\n  Modelica.Blocks.Continuous.FirstOrder plant(k = 1, T = 10, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0){PL};\n  Fabelica.Automation.Requirements.InRange y(Min = 0, Max = 100){PL};\nequation\n  connect(SP, tic.SP);\n  connect(plant.y, tic.PV);\n  connect(tic.Y, plant.u);\n  connect(tic.Y, y.U);\n  annotation(experiment(StopTime = 100, Interval = 0.5));\nend Pi;\n");
        assert_eq!(proved_text(&pi, &ProveAsk { ranges: vec![(s("SP"), 0.0, 80.0)], induct: true, ..ProveAsk::default() }), [(s("y"), s("proven"), None)]);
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
        // (over the plant's flow between the samples: the heater's and the level control's at every step,
        // the water below 85 degC between the samples too; the pump's suction loop not enclosed over a
        // step's set, Euler's step there)
        let json = |name: &str, ask: &ProveAsk| prove_json(&load(EXAMPLES.iter().find(|e| e.0 == name).unwrap().1), None, &[], ask).unwrap().0;
        let (heater, level, pump) = (json("HeaterTrip2oo3", &free), json("LevelControlRequirements", &ProveAsk::default()), json("PumpDryRunProtection", &ProveAsk::default()));
        assert!(heater["flow"]["enclosed"] == true && heater["requirements"][0]["between_samples"] == true, "{} {}", heater["flow"], heater["requirements"][0]);
        assert!(level["flow"]["enclosed"] == true && pump["flow"]["enclosed"] == false && pump["requirements"][0].get("between_samples").is_none(), "{} {}", level["flow"], pump["flow"]);
        // (two switches failed high: the trip never comes; the water too hot, proven at its step)
        let failed = ProveAsk { params: vec![(s("tsh715b.UpperLimit"), 200.0), (s("tsh715c.UpperLimit"), 200.0)], until: Some(300.0), ..ProveAsk::default() };
        let ht = proved("HeaterTrip2oo3", &failed);
        assert_eq!(ht[0].1, "violated");
        assert!((ht[0].2.unwrap() - 282.5).abs() <= 0.5, "{:?}", ht[0]);
        assert_eq!(ht[1..], all(&["heatsUp", "tripsInTime", "noSingleTrip"])[..]);
    }

    /// Requirements of plants in a fluid net, proven over their runs: BatchAbort's interlocks and its
    /// emergency stop (its Interval the PLC's cycle), DosingPEA's levels and services, BatchSequence's
    /// heater and drain. DosingPEA asked to fill to 1.9 m: its parameter holds it at 1.8 m, the fill then
    /// too slow for its 3 minutes.
    #[test]
    fn requirements_in_a_fluid_net_are_proven_over_the_run() {
        let s = |x: &str| x.to_string();
        let all = |names: &[&str]| names.iter().map(|n| (s(n), s("proven"), None)).collect::<Vec<_>>();
        // (BatchAbort's superstate a class of its folder: both written there)
        let dir = std::env::temp_dir().join(format!("fabelica-batch-abort-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (_, file, body) in EXAMPLE_FILES.iter().filter(|(e, ..)| *e == "BatchAbort") {
            std::fs::write(dir.join(file), body).unwrap();
        }
        let (v, _) = prove_json(&load(EXAMPLES.iter().find(|e| e.0 == "BatchAbort").unwrap().1), Some(&dir), &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
        let _ = std::fs::remove_dir_all(&dir);
        let got: Vec<(String, String, Option<f64>)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap().to_string(), r["verdict"].as_str().unwrap().to_string(), r["at"].as_f64())).collect();
        assert_eq!(got, all(&["fillOrDrain", "heatOnlyFull", "stopSafe", "stopAnswered", "notTooHot"]));
        assert_eq!(proved("DosingPEA", &ProveAsk::default()), all(&["noOverfill", "notDry", "fillOrDrain", "pumpWithOutlet", "fillsInTime"]));
        assert_eq!(proved("BatchSequence", &ProveAsk::default()), all(&["fillOrDrain", "heatOnlyFull", "heatWithStirrer", "notTooHot", "drainedInTime", "batchThrough"]));
        let high = EXAMPLES.iter().find(|e| e.0 == "DosingPEA").unwrap().1.replace("VExt = 1.2, ApplyExt", "VExt = 1.9, ApplyExt");
        let (v, _) = prove_json(&load(&high), None, &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert_eq!(got, [("noOverfill", "proven"), ("notDry", "proven"), ("fillOrDrain", "proven"), ("pumpWithOutlet", "proven"), ("fillsInTime", "violated")]);
    }

    /// CarParkSequence, CarPark's PLC as a sequence of steps and transitions in a cycle of 0.5 s: its six
    /// requirements, exactly one step active among them, proven for all time with both car inputs free.
    #[test]
    fn the_car_park_as_a_sequence_is_proven_by_induction() {
        let s = |x: &str| x.to_string();
        let ask = ProveAsk { free: vec![s("CAR_IN"), s("CAR_OUT")], induct: true, ..ProveAsk::default() };
        let got = proved("CarParkSequence", &ask);
        let all = ["countRight", "notOverfull", "lampWhenFull", "noHit", "outInTime", "oneStep"].map(|n| (s(n), s("proven"), None)).to_vec();
        assert_eq!(got, all);
    }

    /// DrainingTankLinearMPC, forward: the LinearMPC's plan followed through its 20 sweeps of coordinate
    /// descent each cycle, the pump's command enclosed tightly (an error term doubled at each pass where it
    /// is a bound, not a symbol, took it to ±7700 % in the first cycle), both requirements proven for the
    /// first 10 s.
    #[test]
    fn a_linear_mpc_is_followed_through_its_plan() {
        let text = EXAMPLES.iter().find(|e| e.0 == "DrainingTankLinearMPC").unwrap().1;
        let ask = ProveAsk { until: Some(10.0), ..ProveAsk::default() };
        let got = proved_text(text, &ask);
        assert_eq!(got.iter().map(|g| g.1.as_str()).collect::<Vec<_>>(), ["proven", "proven"], "{got:?}");
    }

    /// A time table's interpolation, a function with a bounded while loop (its passes end at the first
    /// false continuation): its values as the run's, a bound passed where the run passes it.
    #[test]
    fn a_while_loop_in_a_function_is_followed() {
        let text = "model TT\n  Modelica.Blocks.Sources.TimeTable tt(table = [0, 0; 10, 1; 20, 1; 30, 0]);\n  Fabelica.Automation.Requirements.InRange upToOne(U = tt.y, Max = 1.001);\n  Fabelica.Automation.Requirements.InRange belowHalf(U = tt.y, Max = 0.5);\n  annotation(experiment(StopTime = 40, Interval = 1));\nend TT;\n";
        let got = proved_text(text, &ProveAsk::default());
        let s = |x: &str| x.to_string();
        assert_eq!(got, [(s("upToOne"), s("proven"), None), (s("belowHalf"), s("violated"), Some(6.0))]);
    }

    /// CarPark: as given proven over its run; both car inputs free, all six for all time (the arm
    /// linear in each of its drive's modes: the exact flow; a car before the arm and the arm going up
    /// imply the PLC's latch for it, an implication of two). Its PLC without the check for a place:
    /// the 21st car let in as its own traffic fills the car park, at 646 s.
    #[test]
    fn the_car_park_is_proven_by_induction() {
        let s = |x: &str| x.to_string();
        let all = ["countRight", "notOverfull", "lampWhenFull", "noHit", "notBoth", "outInTime"].map(|n| (s(n), s("proven"), None)).to_vec();
        assert_eq!(proved("CarPark", &ProveAsk::default()), all);
        let ask = ProveAsk { free: vec![s("CAR_IN"), s("CAR_OUT")], induct: true, ..ProveAsk::default() };
        let (v, _) = prove_json(&load(EXAMPLES.iter().find(|e| e.0 == "CarPark").unwrap().1), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(String, String, Option<f64>)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap().to_string(), r["verdict"].as_str().unwrap().to_string(), r["at"].as_f64())).collect();
        assert_eq!(got, all);
        // (what countRight's step needs: the count against the cars, none of the translation's own values)
        let needs: Vec<&str> = v["requirements"][0]["needs"].as_array().unwrap_or_else(|| panic!("{}", v["requirements"][0])).iter().filter_map(|n| n.as_str()).collect();
        assert!(needs.iter().any(|n| n.contains("count.Count")) && !needs.iter().any(|n| n.contains('$') || n.contains("countRight")), "{needs:?}");
        let text = EXAMPLES.iter().find(|e| e.0 == "CarPark").unwrap().1.replace("N = 4, NotU2 = true, NotU3 = true, U1 = lane.Outer, U2 = lane.Inner, U3 = pre(leaving.Q), U4 = count.Count < 20", "N = 3, NotU2 = true, NotU3 = true, U1 = lane.Outer, U2 = lane.Inner, U3 = pre(leaving.Q)");
        let broken = proved_text(&text, &ProveAsk::default());
        assert_eq!(broken[1], (s("notOverfull"), s("violated"), Some(646.0)), "{broken:?}");
    }

    /// BinLoading by induction, all five buttons free at every step: its requirements on the control and
    /// on the plant proven for all time (the invariants: the feeder at most 1.014 times the belt's
    /// speed, the chute 2.1 kg, a stretch 10.5 kg, the material on its way and in the bin conserved);
    /// its Within's window, 140 steps with five buttons free at each, more than z3 decides in its time.
    #[test]
    fn the_bin_loading_is_proven_by_induction() {
        let text = EXAMPLES.iter().find(|e| e.0 == "BinLoading").unwrap().1;
        let ask = ProveAsk { free: ["ES300", "SF301_START", "SF301_STOP", "BC302_START", "BC302_STOP"].map(String::from).to_vec(), induct: true, ..ProveAsk::default() };
        let (v, all) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let verdicts: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert_eq!(verdicts, [("feederAtSpeed", "proven"), ("emergencyStop", "proven"), ("fullStopsFeeder", "proven"), ("noJam", "proven"), ("noSpill", "proven"), ("emptyAfterStop", "not proven")]);
        assert!(!all);
        assert!(v["invariants"].as_array().unwrap().iter().any(|i| i.as_str() == Some("bc302.Chute <= 2.1")), "{}", v["invariants"]);
        assert!(v["requirements"][5]["detail"].as_str().unwrap().contains("no violation in 32 runs"), "{}", v["requirements"][5]);
        // (its belt's flow a product of its speed and what it carries: Euler's step, said)
        assert_eq!(v["flow"]["exact"], false, "{}", v["flow"]);
        // (its Within as first worded, a stop's Response the belt empty: a stop of a belt the emergency
        // stop left loaded, never emptied; a counterexample of four button changes a run confirms, as a
        // test file's case)
        let old = text.replace("Trigger = bcOn.Q and (not BC302_STOP or b303.Full), Response = bc302.Load < 0.5 or not stopping.Q or not ES300", "Trigger = not BC302_STOP or b303.Full, Response = bc302.Load < 0.5 or not ES300");
        assert_ne!(old, text);
        let (v, _) = prove_json(&load(&old), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][5];
        assert_eq!(r["verdict"], "violated", "{r}");
        let c = &r["counterexample"];
        assert_eq!(c["run"]["confirmed"], true, "{c}");
        assert!(c["changes"].as_array().unwrap().len() <= 4, "{c}");
        assert!(r["at"].as_f64().unwrap() < 300.0, "{r}");
        assert_eq!(c["case"]["requirements"]["emptyAfterStop"], "not violated");
        assert!(c["case"]["set"]["BC302_STOP"].is_string(), "{c}");
        // (its case, run to the violation itself, fails on the model as it is: the Within's deadline at its
        // run's very end judged)
        let dir = std::env::temp_dir().join(format!("fabelica-cex-case-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("BinLoading.mo"), &old).unwrap();
        let mut case = c["case"].clone();
        case["model"] = "BinLoading.mo".into();
        std::fs::write(dir.join("tests.json"), serde_json::json!({ "tests": [case] }).to_string()).unwrap();
        let r = super::super::cases::run_tests(&dir.join("tests.json"), &[], None, false).unwrap_or_else(|e| panic!("{e}"));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(r["tests"][0]["passed"], false, "{r:#}");
        assert_eq!(r["tests"][0]["checks"][0]["actual"], "violated", "{r:#}");
    }

    /// TunnelTraffic: as given proven over its run; its vehicles free at both loops, all six for all time
    /// (the count the vehicles in the bore, at most 91, red: 91; a requirement on the CO kept, its own
    /// bound for the products of the step); its reset T0 free too, the count off for good by one press,
    /// a counterexample a run confirms.
    #[test]
    fn the_tunnel_is_proven_by_induction() {
        let s = |x: &str| x.to_string();
        let names = ["countRight", "redWhenFull", "fansAtFull", "slowWhenBusy", "notOvercrowded", "airQuality", "countInRange"];
        let mut want: Vec<(String, String, Option<f64>)> = names.map(|n| (s(n), s("proven"), None)).to_vec();
        want.push((s("resetEmpty"), s("assumed"), None));
        assert_eq!(proved("TunnelTraffic", &ProveAsk::default()), want);
        let text = EXAMPLES.iter().find(|e| e.0 == "TunnelTraffic").unwrap().1;
        let ask = ProveAsk { free: vec![s("CAR_IN"), s("CAR_OUT")], induct: true, ..ProveAsk::default() };
        let (v, all) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        assert!(all, "{}", v["requirements"]);
        let inv: Vec<&str> = v["invariants"].as_array().unwrap().iter().filter_map(|i| i.as_str()).collect();
        for i in ["pre(tunnel.Vehicles) - pre(count.Count) <= 0", "pre(tunnel.Vehicles) <= 91", "-tunnel.CO <= 0"] {
            assert!(inv.contains(&i), "{i}: {inv:?}");
        }
        assert!(!inv.iter().any(|i| i.contains('$')), "{inv:?}");
        // (its flow exact, linear in the CO for each of the fans' modes: CO and vehicles between the samples too)
        assert_eq!(v["flow"]["exact"], true, "{}", v["flow"]);
        assert_eq!(v["requirements"][4]["between_samples"], true, "{}", v["requirements"][4]);
        assert_eq!(v["requirements"][5]["between_samples"], true, "{}", v["requirements"][5]);
        // (its reset T0 free too: its Assumption, the reset only with the bore empty, keeps all proven; without
        // it, one press while vehicles are in the bore breaks the count)
        let ask = ProveAsk { free: vec![s("CAR_IN"), s("CAR_OUT"), s("T0")], induct: true, ..ProveAsk::default() };
        let (v, all) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        assert!(all, "{}", v["requirements"]);
        let unassumed = text.lines().filter(|l| !l.contains("Assumption resetEmpty")).collect::<Vec<_>>().join("\n");
        let (v, _) = prove_json(&load(&unassumed), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let r = &v["requirements"][0];
        assert_eq!(r["verdict"], "violated", "{r}");
        assert_eq!(r["counterexample"]["run"]["confirmed"], true, "{r}");
        assert_eq!(r["counterexample"]["changes"].as_array().unwrap().len(), 1, "{r}");
        assert_eq!(r["counterexample"]["changes"][0]["input"], "T0", "{r}");
    }

    /// TwoHandPress: as given proven over its run (five trivially: the hands never leave, no new try);
    /// both hands and the foot free, all six for all time:
    /// its four Always (an observer's latch of hands too far apart: the PLC's window started 0.51 s
    /// before), its Within by its window (the ram's position and speed bounded along the eigenvectors
    /// of its lag); the hold limit as one timer on both hands, a counterexample of a hand 0.01 s after
    /// the other, confirmed by a run. The five that say what never to do met by a PLC that never drives the
    /// ram too; goesDown rejects it.
    #[test]
    fn the_two_hand_press_is_proven_by_induction() {
        let s = |x: &str| x.to_string();
        let names = ["bothHands", "footSwitch", "together", "notHeldTooLong", "stopsInTime", "goesDown"];
        assert_eq!(proved("TwoHandPress", &ProveAsk::default()), names.map(|n| (s(n), s("proven"), None)));
        let text = EXAMPLES.iter().find(|e| e.0 == "TwoHandPress").unwrap().1;
        let ask = ProveAsk { free: vec![s("HAND_L"), s("HAND_R"), s("FOOT")], induct: true, ..ProveAsk::default() };
        let verdicts = |text: &str| -> serde_json::Value {
            let (v, _) = prove_json(&load(text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
            v
        };
        let v = verdicts(text);
        assert_eq!(v["flow"]["exact"], true, "{}", v["flow"]);
        let got: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert_eq!(got, names.map(|n| (n, "proven")));
        // (none trivially with the buttons free; the PLC that does nothing rejected by goesDown alone)
        assert!(v["requirements"].as_array().unwrap().iter().all(|r| r["trivially"].is_null()), "{}", v["vacuity"]);
        let by: Vec<&str> = v["do_nothing"]["rejected_by"].as_array().unwrap().iter().map(|b| b["inst"].as_str().unwrap()).collect();
        assert_eq!((v["do_nothing"]["held"].clone(), by), (serde_json::json!(["press.Down"]), vec!["goesDown"]), "{}", v["do_nothing"]);
        let inv: Vec<&str> = v["invariants"].as_array().unwrap().iter().filter_map(|i| i.as_str()).collect();
        for i in ["pre(apart.Q) => pre(window.rose) - time <= -0.51", "-press.Position - 0.443649 press.Speed <= 0", "-press.Position - 0.056351 press.Speed <= 0"] {
            assert!(inv.contains(&i), "{i}: {inv:?}");
        }
        // (the Press's own invariants, its stroke a parameter's name: kept)
        let lib: Vec<(&str, &str)> = v["library_invariants"].as_array().unwrap().iter().map(|l| (l["invariant"].as_str().unwrap(), l["fate"].as_str().unwrap_or(""))).collect();
        assert_eq!(lib, [("press.Position >= 0", "kept"), ("press.Position <= press.Stroke", "kept")]);
        let one = text.replace("late(N = 3, U1 = window.Y, U2 = holdL.Y, U3 = holdR.Y)", "late(U1 = window.Y, U2 = holdL.Y)").replace("N = 4, NotU1 = true, NotU2 = true, U1 = HAND_L, U2 = HAND_R, U3 = holdL.Y, U4 = holdR.Y", "N = 3, NotU1 = true, NotU2 = true, U1 = HAND_L, U2 = HAND_R, U3 = holdL.Y").replace("holdL(T = 10, U = HAND_L)", "holdL(T = 10, U = HAND_L and HAND_R)");
        assert_ne!(one, text);
        let r = verdicts(&one)["requirements"][3].clone();
        assert_eq!((r["inst"].as_str(), r["verdict"].as_str()), (Some("notHeldTooLong"), Some("violated")), "{r}");
        assert_eq!(r["counterexample"]["run"]["confirmed"], true, "{r}");
    }

    /// An if within a when-equation (a PLC's step chain in an algorithm): each branch its own condition
    /// beside the clock, as a run has it (the Lift of the held-out set ran on in its proof, every branch of
    /// its mode taking the first one's value)
    #[test]
    fn an_if_within_a_when_keeps_each_branch_s_condition() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let cycle = format!("model Cycle\n  Integer n(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = n, Min = 0, Max = 3){PL};\nalgorithm\n  when sample(0, 1) then\n    if pre(n) < 3 then\n      n := pre(n) + 1;\n    else\n      n := 0;\n    end if;\n  end when;\n  annotation(experiment(StopTime = 10, Interval = 1));\nend Cycle;\n");
        for induct in [false, true] {
            let (v, all) = prove_json(&load(&cycle), None, &[], &ProveAsk { induct, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
            assert!(all, "induct {induct}: {}", v["requirements"]);
        }
    }

    /// A language model's Lyapunov function (--llm): asked where the loop is not linear, fabelica's own not
    /// kept and a requirement not proven; each one tried as a block, the first one kept proving the band
    #[test]
    fn a_language_model_s_lyapunov_function_is_tried_as_a_block() {
        let any = EXAMPLES.iter().find(|e| e.0 == "DrainingTankAnySetPoint").unwrap().1;
        let bare: String = any.lines().filter(|l| !l.contains("LyapunovFunction lyap")).map(|l| format!("{l}\n")).collect();
        let v = "641.76*(level.y - SP)^2 - 6.25*(level.y - SP)*(lic.integral - 50*sqrt(SP)) + 0.16527*(lic.integral - 50*sqrt(SP))^2";
        let llm = format!("printf '%s\\n' 'V = (level.y - SP)^2; Level = 0.05' 'V = 1), Level = (2; Level = 3' '- V = {v}; Level = 30'");
        let ask = ProveAsk { constant: vec![("SP".into(), 0.3, 0.7)], induct: true, llm: Some(llm), ..ProveAsk::default() };
        let (j, all) = prove_json(&load(&bare), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let fates: Vec<(&str, &str)> = j["llm"]["lyapunov"].as_array().unwrap().iter().map(|t| (t["V"].as_str().unwrap(), t["fate"].as_str().unwrap())).collect();
        assert!(fates.len() == 3 && fates[0].0 == "(level.y - SP)^2" && fates[0].1.contains("by its boxes not: a step from"), "{}", j["llm"]);
        assert_eq!(fates[1..], [("V = 1), Level = (2; Level = 3", "unreadable"), (v, "kept")], "{}", j["llm"]);
        let got: Vec<(&str, &str)> = j["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert!(all && got == [("inBand", "proven")], "{got:?}");
        assert!(j["note"].as_str().unwrap_or_default().contains("proven with the language model's Lyapunov function V = 641.76"), "{}", j["note"]);
        // (its own kept, a linear loop's certificate, or nothing not proven: not asked)
        let (j, _) = prove_json(&load(any), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        assert!(j["llm"]["lyapunov"].is_null(), "{}", j["llm"]);
    }

    /// A language model's invariants (--llm): a command's answer read line by line, each one's fate said
    /// (kept, a run breaks it, not kept by a step, unreadable), the induction run again with them; asked
    /// again while one is not proven, until it has nothing new. The tunnel's fan group 1 from 41
    /// vehicles: airQuality not proven (it can be reached), CO at most 100 ppm kept.
    #[test]
    fn a_language_model_s_invariants_are_proven_or_dropped() {
        let text = EXAMPLES.iter().find(|e| e.0 == "TunnelTraffic").unwrap().1.replace("U1 = count.Count > 30, U2 = count.Count <= 60", "U1 = count.Count > 40, U2 = count.Count <= 60");
        let llm = "printf '%s\\n' 'tunnel.CO <= 100' 'tunnel.CO <= 0.5' 'foo.bar <= 3' 'tunnel.CO <= 30' 'tunnel.CO + 5 <= 100' '5 + tunnel.CO <= 100' 'not pre(tunnel.Green) => tunnel.CO <= 100' '0.5 tunnel.CO - count.Count <= 50' 'tunnel.CO - 0.0000001 count.Count <= 100'";
        let ask = ProveAsk { free: vec!["CAR_IN".into(), "CAR_OUT".into()], induct: true, llm: Some(llm.into()), ..ProveAsk::default() };
        let (v, _) = prove_json(&load(&text), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v["requirements"][5]["verdict"], "not proven", "{}", v["requirements"][5]);
        let fates: Vec<(&str, &str)> = v["llm"]["proposed"].as_array().unwrap().iter().map(|p| (p["invariant"].as_str().unwrap(), p["fate"].as_str().unwrap())).collect();
        assert_eq!(fates, [("tunnel.CO <= 100", "kept"), ("tunnel.CO <= 0.5", "a run breaks it"), ("foo.bar <= 3", "unreadable"), ("tunnel.CO <= 30", "not kept by a step"), ("tunnel.CO + 5 <= 100", "unreadable"), ("5 + tunnel.CO <= 100", "unreadable"), ("not pre(tunnel.Green) => tunnel.CO <= 100", "kept"), ("0.5 tunnel.CO - count.Count <= 50", "kept"), ("tunnel.CO - 0.0000001 count.Count <= 100", "kept")], "{}", v["llm"]);
        assert_eq!(v["llm"]["rounds"], 2, "{}", v["llm"]);
        // (each kept one as an Invariant block's Condition)
        let mo: Vec<&str> = v["llm"]["kept"].as_array().unwrap().iter().map(|k| k["modelica"].as_str().unwrap()).collect();
        assert_eq!(mo, ["tunnel.CO <= 100", "pre(tunnel.Green) or tunnel.CO <= 100", "0.5*tunnel.CO - pre(count.Count) <= 50", "tunnel.CO - 0.0000001*pre(count.Count) <= 100"], "{}", v["llm"]);
        // (those kept as Invariant blocks of the diagram, as the tab copies them: proven with no model asked,
        // each block's Condition a candidate of its own)
        let blocks: String = mo.iter().enumerate().map(|(i, c)| format!("  Fabelica.Automation.Requirements.Invariant kept{i}(Condition = {c}) annotation(Placement(transformation(origin = {{{}, 0}}, extent = {{{{-20, -20}}, {{20, 20}}}})));\n", i * 50)).collect();
        let kept = text.replacen("equation\n", &format!("{blocks}equation\n"), 1);
        assert_eq!(super::super::prepare::own_invariants(&load(&kept)).len(), 6, "{kept}");
        let ask = ProveAsk { free: vec!["CAR_IN".into(), "CAR_OUT".into()], induct: true, ..ProveAsk::default() };
        let (v, _) = prove_json(&load(&kept), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        for i in 0..4 {
            let r = v["requirements"].as_array().unwrap().iter().find(|r| r["inst"] == format!("kept{i}")).unwrap_or_else(|| panic!("{v}"));
            assert_eq!(r["verdict"], "proven", "{r}");
        }
    }

    /// A counterexample's inputs as a test file's expressions of time.
    #[test]
    fn a_counterexample_s_inputs_are_expressions_of_time() {
        assert_eq!(timeline(1.0, &[(4.5, 0.0), (5.0, 1.0)], true), "(time < 4.5) or (time >= 5)");
        assert_eq!(timeline(1.0, &[(0.5, 0.0)], true), "time < 0.5");
        assert_eq!(timeline(0.0, &[(2.0, 1.0), (3.0, 0.0)], true), "time >= 2 and time < 3");
        assert_eq!(timeline(0.0, &[], true), "false");
        assert_eq!(timeline(2.0, &[(1.0, 5.0), (2.5, 3.0)], false), "(if time < 1 then 2 else (if time < 2.5 then 5 else 3))");
    }

    /// A parameter given another value: one derived from it follows, as in the run (b = a + 1, a = 2:
    /// x = b = 3 above its Max 2.5); the default, proven.
    #[test]
    fn a_derived_parameter_follows_the_one_given() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model Derived\n  parameter Real a = 1;\n  parameter Real b = a + 1;\n  Real x(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange low(U = x, Max = 2.5){PL};\nequation\n  der(x) = (b - x) * 10;\n  annotation(experiment(StopTime = 2, Interval = 0.05));\nend Derived;\n");
        assert_eq!(proved_text(&text, &ProveAsk::default())[0].1, "proven");
        let given = ProveAsk { params: vec![("a".into(), 2.0)], ..ProveAsk::default() };
        assert_eq!(proved_text(&text, &given)[0].1, "violated");
    }

    /// A requirement turned off, its Active a constant false or wired to one: never active, proven (as
    /// the run's "not tested"), not judged as if always active.
    #[test]
    fn a_requirement_turned_off_is_not_judged() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model Off\n  Real x(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.InRange r(U = x, Max = 1, Active = false){PL};\n  Modelica.Blocks.Sources.BooleanConstant off(k = false){PL};\n  Fabelica.Automation.Requirements.InRange wired(U = x, Max = 1){PL};\nequation\n  der(x) = 1;\n  connect(off.y, wired.Active);\n  annotation(experiment(StopTime = 2, Interval = 0.5));\nend Off;\n");
        let got: Vec<String> = proved_text(&text, &ProveAsk::default()).into_iter().map(|r| r.1).collect();
        assert_eq!(got, ["proven", "proven"]);
    }

    /// Requirement blocks declared together (`Always a, b;`), the later ones a run cannot bind: not
    /// watched in a run ("not tested", said why), not supported in a proof, the proof not proven.
    #[test]
    fn requirements_declared_together_are_said_unwatched() {
        let text = "model Two\n  Real x(start = 1, fixed = true);\n  Fabelica.Automation.Requirements.Always a(Condition = x > 0), b(Condition = x > 0) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  der(x) = 0;\n  annotation(experiment(StopTime = 1, Interval = 0.5));\nend Two;\n";
        let (id, _, _, _) = run_to_end_given(&load(text), None, &[], &Given::default()).unwrap_or_else(|e| panic!("{e}"));
        // (the first one of the declaration bound, the other not)
        let run: Vec<(String, &str, String)> = requirement_verdicts(id).unwrap().into_iter().map(|v| (v.inst, v.verdict, v.detail)).collect();
        assert_eq!(run, [("a".to_string(), "holds", String::new()), ("b".to_string(), "not tested", super::super::requirements::UNWATCHED.to_string())]);
        let (v, all) = prove_json(&load(text), None, &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(&str, &str)> = v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap(), r["verdict"].as_str().unwrap())).collect();
        assert!(!all && got == [("a", "proven"), ("b", "not supported")], "{got:?}");
    }

    /// What a proof may use: an Assumption (the tunnel's reset only with the bore empty: its count right for
    /// all time with T0 free too, the assumption listed as assumed), an Invariant (the barrier's arm between
    /// its ends: proven; one at most 45 degrees: violated by a run), the Barrier's and the lane's own invariants (kept). A
    /// run tells an assumption not met as such.
    #[test]
    fn invariants_and_assumptions_help_the_proof() {
        let s = |x: &str| x.to_string();
        let with = |name: &str, decls: &str| EXAMPLES.iter().find(|e| e.0 == name).unwrap().1.replacen("equation\n", &format!("{decls}equation\n"), 1);
        let pl = |x: i32| format!(" annotation(Placement(transformation(origin = {{{x}, -60}}, extent = {{{{-20, -20}}, {{20, 20}}}})))");
        let verdicts = |v: &serde_json::Value| -> Vec<(String, String)> { v["requirements"].as_array().unwrap().iter().map(|r| (r["inst"].as_str().unwrap().to_string(), r["verdict"].as_str().unwrap().to_string())).collect() };
        let tunnel = EXAMPLES.iter().find(|e| e.0 == "TunnelTraffic").unwrap().1.to_string();
        let ask = ProveAsk { free: vec![s("CAR_IN"), s("CAR_OUT"), s("T0")], induct: true, ..ProveAsk::default() };
        let (v, all) = prove_json(&load(&tunnel), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let got = verdicts(&v);
        assert!(all && got.last() == Some(&(s("resetEmpty"), s("assumed"))) && got[..7].iter().all(|r| r.1 == "proven"), "{got:?}");
        let car = with("CarPark", &format!("  Fabelica.Automation.Requirements.Invariant armRange(Condition = barrier.Angle >= 0 and barrier.Angle <= 90){};\n  Fabelica.Automation.Requirements.Invariant wrong(Condition = barrier.Angle <= 45){};\n", pl(240), pl(280)));
        let ask = ProveAsk { free: vec![s("CAR_IN"), s("CAR_OUT")], induct: true, ..ProveAsk::default() };
        let (v, _) = prove_json(&load(&car), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
        let got = verdicts(&v);
        assert_eq!(got[6..], [(s("armRange"), s("proven")), (s("wrong"), s("violated"))], "{got:?}");
        assert!(got[..6].iter().all(|r| r.1 == "proven"), "{got:?}");
        let fates: Vec<(&str, &str)> = v["library_invariants"].as_array().unwrap().iter().map(|l| (l["invariant"].as_str().unwrap(), l["fate"].as_str().unwrap_or(""))).collect();
        assert_eq!(fates, [("barrier.Angle >= 0", "kept"), ("barrier.Angle <= 90", "kept"), ("lane.Cars >= 0", "kept"), ("lane.outBefore => lane.Cars >= 1", "kept"), ("lane.outUnder => lane.Cars >= 1", "kept"), ("lane.outPast => lane.Cars >= 1", "kept")]);
        let early = format!("model Early\n  Fabelica.Automation.Requirements.Assumption soon(Condition = time < 1){};\n  Fabelica.Automation.Requirements.Always later(Condition = time < 1.5){};\n  annotation(experiment(StopTime = 2, Interval = 0.5));\nend Early;\n", pl(0), pl(40));
        let (id, _, log, _) = run_to_end_given(&load(&early), None, &[], &Given::default()).unwrap_or_else(|e| panic!("{e}"));
        assert!(log.iter().any(|l| l.starts_with("assumption not met: soon at 1 s")), "{log:?}");
        // (its verdict its own, not met; a requirement false only after it not judged: the run outside the
        // claim, its verdict not tested, said why)
        let got: Vec<(String, &str, String)> = requirement_verdicts(id).unwrap().into_iter().map(|v| (v.inst, v.verdict, v.detail)).collect();
        assert_eq!((got[0].1, got[1].1), ("not met", "not tested"), "{got:?}");
        assert!(got[1].2.starts_with("judged until 1 s only: the assumption soon not met then"), "{got:?}");
        // (a requirement violated before the assumption broke, both first seen at one sample: told)
        let same = format!("model Same\n  Fabelica.Automation.Requirements.Assumption soon(Condition = time < 0.9){};\n  Fabelica.Automation.Requirements.Always early(Condition = not (time > 0.6 and time < 0.7)){};\n  annotation(experiment(StopTime = 2, Interval = 1));\nend Same;\n", pl(0), pl(40));
        let (id, _, _, _) = run_to_end_given(&load(&same), None, &[], &Given::default()).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(String, &str, Option<f64>)> = requirement_verdicts(id).unwrap().into_iter().map(|v| (v.inst, v.verdict, v.at.map(|t| (t * 1e6).round() / 1e6))).collect();
        // (the assumption judged at the samples, not met at 1 s: the violation at 0.6 s before it told)
        assert_eq!(got, [(s("soon"), "not met", Some(1.0)), (s("early"), "violated", Some(0.6))]);
        // (an assumption false at the start: no run to prove for, said)
        let never = format!("model Never\n  Real x(start = 0, fixed = true);\n  Fabelica.Automation.Requirements.Assumption up(Condition = x > 1){};\n  Fabelica.Automation.Requirements.Always ok(Condition = x < 5){};\nequation\n  der(x) = 0;\n  annotation(experiment(StopTime = 2, Interval = 0.5));\nend Never;\n", pl(0), pl(40));
        let (v, all) = prove_json(&load(&never), None, &[], &ProveAsk::default()).unwrap_or_else(|e| panic!("{e}"));
        assert!(!all && v["requirements"][0]["detail"].as_str().unwrap_or("").contains("the assumptions hold in no state"), "{}", v["requirements"]);
        assert!(prove_json(&load(&never), None, &[], &ProveAsk { induct: true, ..ProveAsk::default() }).is_err_and(|e| e.contains("do not hold at the start")));
        // (an assumption every run breaks, time < 1: the induction's proof said to be about runs that end there)
        let (v, _) = prove_json(&load(&early), None, &[], &ProveAsk { induct: true, ..ProveAsk::default() }).unwrap_or_else(|e| panic!("{e}"));
        assert!(v["note"].as_str().is_some_and(|n| n.starts_with("every one of the")), "{}", v["note"]);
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
