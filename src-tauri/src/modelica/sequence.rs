//! A diagram's sequences (Fabelica.Automation.Sequence) checked as the nets of steps and transitions
//! they are, their conditions read as formulas (guard.rs, z3): what the Check says of them beside the
//! compiler. A port left open; a cycle time other than its sequence's; a sequence without an initial
//! step; a transition whose condition never holds, or holds only where one before it at its step
//! does; and from the markings the initial steps reach (a transition firing where its condition may
//! hold): a step never active, a join that never fires, a step entered while still active (two
//! branches become one, or a parallel branch runs on unjoined), a sequence that can come to a stop
//! outside its end steps, or that never gets back to its start nor to an end.
use super::*;
use std::collections::{BTreeSet, HashMap};
use z3::ast::Bool;
use z3::{Params, SatResult, Solver};

const SEQ: &str = "Fabelica.Automation.Sequence.";
/// A superstate's class extends it: outside, a step whose abortPort's transition goes first
pub(super) const SUPER: &str = "Fabelica.Automation.Sequence.SuperStep";
/// More markings than these: the reachability checks left out (a net of many parallel branches)
const MARKINGS: usize = 20000;

struct Block {
    inst: String,
    step: bool,
    initial: bool,
    n_in: usize,
    n_out: usize,
    ts: String,
    /// a transition's: its condition written as an expression; its signal (TransitionWithSignal)
    cond: Option<String>,
    signal: bool,
    /// its wait in s (none: an expression)
    wait: Option<f64>,
    /// a superstate (a class that extends SuperStep): a step of its sequence with its abortPort
    superstep: bool,
    /// a superstate's abortPort[1..n_abort], 1 or 0
    n_abort: usize,
    /// a step's Reset bound to a signal (an InitialStep's: the sequence's reset to its initial position)
    reset: Option<String>,
}

/// Whether `fs` may hold together (z3; undecided in 0.5 s: as if they may).
fn may(fs: &[Bool]) -> bool {
    let s = Solver::new();
    let mut p = Params::new();
    p.set_u32("timeout", 500);
    s.set_params(&p);
    fs.iter().for_each(|f| s.assert(f));
    s.check() != SatResult::Unsat
}

/// `inst.port[k]` as (inst, port, k); `inst.port` as port 1 (a vector of one).
fn end_of(c: &str) -> Option<(&str, &str, usize)> {
    let (inst, rest) = c.split_once('.')?;
    match rest.split_once('[') {
        Some((port, k)) => Some((inst, port, k.strip_suffix(']')?.trim().parse().ok()?)),
        None => Some((inst, rest, 1)),
    }
}

/// Where `inst` is declared in `text` (its name after its type), else its first mention; by tokens,
/// not a word of a description ("the emergency stop at 400 s").
pub(super) fn decl_of(text: &str, inst: &str) -> (usize, usize) {
    let t = lex(text);
    let tx = |k: usize| &text[t[k].s..t[k].e];
    let typed = |k: usize| tx(k - 1) == "]" || (t[k - 1].k == Kind::Ident && (!KEYWORDS.contains(&tx(k - 1)) || matches!(tx(k - 1), "Real" | "Integer" | "Boolean" | "String")));
    let k = (1..t.len()).find(|&k| tx(k) == inst && typed(k)).or_else(|| (0..t.len()).find(|&k| t[k].k == Kind::Ident && tx(k) == inst));
    k.map_or((0, 0), |k| (t[k].s, t[k].e))
}

/// Whether the diagram `text`'s own class is a superstate's inside (extends SuperStep, through its
/// bases), whether that has nOut = 0, and the bytes of the extends clause that makes it one; none
/// where it extends another superstate class, whose enter and leave that one connects.
fn superstate_class(text: &str, lib: &MoLib) -> (bool, bool, Option<(usize, usize)>) {
    let scope = scope_of(text);
    let own = MoLib::new(&[("(the diagram)".to_string(), text.to_string())]);
    let inside = own.find(&scope).is_some_and(|c| c.extends.iter().any(|e| lib.resolve(&scope, &e.base_name.to_string()).is_some_and(|b| lib.extends_class(&b, SUPER, 0))));
    // (its own extends' value, else a base's: one of the folder's or a library's superstate classes)
    let n_out = own.param_value(&scope, "nOut", 0).or_else(|| own.find(&scope)?.extends.iter().find_map(|e| lib.resolve(&scope, &e.base_name.to_string()).and_then(|b| lib.param_value(&b, "nOut", 0))));
    let t = lex(text);
    let name_at = |k: usize| {
        let mut e = k;
        while t.get(e + 1).is_some_and(|n| &text[n.s..n.e] == ".") && t.get(e + 2).is_some_and(|n| n.k == Kind::Ident) {
            e += 2;
        }
        text[t[k].s..t[e].e].to_string()
    };
    let clause = (0..t.len().saturating_sub(1)).find(|&k| &text[t[k].s..t[k].e] == "extends" && lib.resolve(&scope, &name_at(k + 1)).as_deref() == Some(SUPER)).map(|k| (t[k].s, t[k].e));
    (inside, inside && n_out.is_some_and(|v| v.trim() == "0"), clause)
}

/// Whether the diagram `text`'s own class extends SuperStep (through its bases): a superstate's inside.
pub(super) fn superstate_inside(text: &str, lib: &MoLib) -> bool {
    superstate_class(text, lib).0
}

pub(super) fn problems(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Vec<Problem> {
    analyze(text, dir, libs, None)
}

/// The reachability graph of each of the diagram's sequences the Check builds (fabelica#29, MuS V7: a
/// Petri net explained by it): its steps; its markings, the first its initial one, each the steps active
/// in it; its edges, each a transition firing from one marking to another; the markings it comes to a
/// stop in (deadlocks: a step active that is no end step, no transition able to fire); whether it is
/// whole (not cut off at its most markings).
pub(super) fn graphs(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Vec<serde_json::Value> {
    let mut g = vec![];
    analyze(text, dir, libs, Some(&mut g));
    g
}

fn analyze(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], mut graphs: Option<&mut Vec<serde_json::Value>>) -> Vec<Problem> {
    let items = load(text);
    let lib = MoLib::for_dir(dir, libs);
    let scope = scope_of(text);
    // (this diagram a superstate's inside: each of its steps to be reset by its abort)
    let (inside_super, closed, clause) = if lex(text).iter().any(|t| t.k == Kind::Ident && &text[t.s..t.e] == "extends") { superstate_class(text, &lib) } else { (false, false, None) };
    let (mut unreset, mut initial_inside, mut closed_here, mut opened_here, mut own_cycle) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut blocks, mut by_expr) = (vec![], false);
    for it in &items {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        // (its steps and transitions, a superstate a step; its connectors, a subsystem's ports, not)
        let q = lib.resolve(&scope, sym);
        let superstep = q.as_deref().is_some_and(|q| lib.extends_class(q, SUPER, 0));
        let class_q = q.clone();
        let Some(cls) = q.and_then(|q| q.strip_prefix(SEQ).map(String::from)).filter(|c| ["InitialStep", "Step", "ServiceStep", "Transition", "TransitionWithSignal"].contains(&c.as_str())).or(superstep.then(|| "SuperStep".to_string())) else { continue };
        let mods = linearize::modifier_values(attrs.get("Modifiers").map_or("", |m| m.as_str()));
        let get = |n: &str| mods.iter().find(|(k, _)| k == n).map(|(_, v)| v.trim().to_string());
        // (a superstate's sizes: its instance's, else as its class sets them, `extends SuperStep(nOut = 0)`)
        let of_class = |n: &str| class_q.as_deref().filter(|_| superstep).and_then(|q| lib.param_value(q, n, 0));
        let count = |n: &str| get(n).or_else(|| of_class(n)).map_or(Some(1), |v| v.trim().parse::<usize>().ok());
        // (a size by an expression: not worked out here, its sequence's ports and markings not checked;
        // what needs no size, a superstate's resets and cycles, said all the same)
        let (n_in, n_out, n_abort) = match (count("nIn"), count("nOut"), if superstep { count("nAbort") } else { Some(0) }) {
            (Some(a), Some(b), Some(c)) => (a, b, c),
            _ => {
                by_expr = true;
                (1, 1, 0)
            }
        };
        let inst = attrs.get("InstName").cloned().unwrap_or_default();
        let wait = get("WaitTime").map_or(Some(0.0), |v| v.parse().ok());
        // (a superstate's nOut = 0 belongs to its class, whose end step then leads to no leave)
        if superstep && get("nOut").is_some_and(|v| v.trim() == "0") && of_class("nOut").is_none_or(|v| v.trim() != "0") {
            closed_here.push(inst.clone());
        }
        if superstep && get("nOut").is_some_and(|v| v.trim() != "0") && of_class("nOut").is_some_and(|v| v.trim() == "0") {
            opened_here.push(inst.clone());
        }
        // (inside a superstate, a step its abort does not reset would stay active)
        // (an InitialStep there said as such: no Reset makes it right)
        if inside_super && cls.ends_with("Step") && cls != "InitialStep" && get("Reset").as_deref() != Some("Abort") {
            unreset.push(inst.clone());
        }
        if inside_super && cls == "InitialStep" {
            initial_inside.push(inst.clone());
        }
        if inside_super && get("Ts").as_deref() != Some("Ts") {
            own_cycle.push(inst.clone());
        }
        blocks.push(Block { inst, step: cls.ends_with("Step"), initial: cls == "InitialStep", n_in, n_out, ts: get("Ts").or_else(|| of_class("Ts")).unwrap_or_else(|| "0.1".into()), cond: get("Condition"), signal: cls == "TransitionWithSignal", wait, superstep: cls == "SuperStep", n_abort, reset: get("Reset").filter(|r| r != "false") });
    }
    if blocks.is_empty() {
        return vec![];
    }
    let at = |inst: &str, message: String| {
        let (a, b) = decl_of(text, inst);
        Problem { severity: "warning", ..Problem::at(text, a, b, message) }
    };
    let idx = |inst: &str| blocks.iter().position(|b| b.inst == inst);
    // (each transition's steps in and out, by their ports; which port of which block is taken)
    let mut ins: Vec<Vec<usize>> = vec![vec![]; blocks.len()];
    let mut outs: Vec<Vec<usize>> = vec![vec![]; blocks.len()];
    let mut taken = std::collections::BTreeSet::new();
    let mut linked: Vec<Vec<usize>> = vec![vec![]; blocks.len()];
    // (a step's transitions after it, by its port: the first goes first)
    let mut after: Vec<Vec<(usize, usize)>> = vec![vec![]; blocks.len()];
    let mut beyond = vec![false; blocks.len()];
    let mut aborts = BTreeSet::new();
    // (inside a superstate: the step its enter leads to, the one that leads to its leave)
    let (mut entry, mut exit) = (vec![], vec![]);
    for it in &items {
        let Item::Conn { a, b, .. } = it else { continue };
        let (ea, eb) = (end_of(a), end_of(b));
        // (a step's or a transition's port to what is not one, a subsystem's or the diagram's
        // connector: its sequence goes on in another diagram, here only a part of it)
        let (ia, ib) = (ea.and_then(|e| idx(e.0)), eb.and_then(|e| idx(e.0)));
        if let (Some(i), None, Some(e)) | (None, Some(i), Some(e)) = (ia, ib, if ia.is_some() { ea } else { eb }) {
            if matches!(e.1, "inPort" | "outPort" | "abortPort") {
                taken.insert((i, e.1.to_string(), e.2));
                beyond[i] = true;
                let other = if ia.is_some() { b } else { a };
                if inside_super && other == "enter" && e.1 == "inPort" {
                    entry.push(i);
                } else if inside_super && other == "leave" && e.1 == "outPort" {
                    exit.push(i);
                }
            }
        }
        let (Some(ea), Some(eb), Some(ia), Some(ib)) = (ea, eb, ia, ib) else { continue };
        taken.insert((ia, ea.1.to_string(), ea.2));
        taken.insert((ib, eb.1.to_string(), eb.2));
        linked[ia].push(ib);
        linked[ib].push(ia);
        // (a step's out port to a transition's in port, a transition's out port to a step's in port)
        for ((i, (_, p, k)), j) in [((ia, ea), ib), ((ib, eb), ia)] {
            match (blocks[i].step, blocks[j].step, p) {
                (true, false, "outPort") => {
                    ins[j].push(i);
                    after[i].push((k + blocks[i].n_abort, j));
                }
                // (a superstate's aborts: in their order, before its transitions out)
                (true, false, "abortPort") => {
                    ins[j].push(i);
                    after[i].push((k, j));
                    aborts.insert(j);
                }
                (false, true, "outPort") => outs[i].push(j),
                _ => {}
            }
        }
    }
    after.iter_mut().for_each(|a| a.sort());
    // (each transition's condition as a formula, and the steps it reads; its wait up whenever that
    // of a transition before it at one of its steps is, the other's condition false: else that one fires)
    let mut g = guard::Guards::new(&items, &lib, &scope, blocks.iter().enumerate().filter(|(_, b)| b.step).map(|(i, b)| (b.inst.clone(), i)).collect());
    let mut cond: Vec<(Bool, BTreeSet<usize>)> = vec![];
    for b in &blocks {
        let c = match (b.step, b.signal, &b.cond) {
            (true, ..) => Bool::from_bool(true),
            (false, true, _) => g.input(&format!("{}.Condition", b.inst)),
            (false, false, Some(c)) => g.expr(c),
            (false, false, None) => Bool::from_bool(true),
        };
        cond.push((c, g.read()));
    }
    let first: Vec<Vec<usize>> = (0..blocks.len()).map(|t| {
        let mut us = BTreeSet::new();
        for &s in &ins[t] {
            let at = after[s].iter().find(|(_, u)| *u == t).map_or(0, |(k, _)| *k);
            for &(_, u) in after[s].iter().filter(|(k, u)| *k < at && *u != t) {
                let sooner = matches!((blocks[u].wait, blocks[t].wait), (Some(a), Some(b)) if a <= b);
                if sooner && ins[u].iter().all(|s| ins[t].contains(s)) {
                    us.insert(u);
                }
            }
        }
        us.into_iter().collect()
    }).collect();
    // (what a transition fires on: its condition, those before it not holding, its steps active)
    let fires = |t: usize| -> (Vec<Bool>, BTreeSet<usize>) {
        let mut fs = vec![cond[t].0.clone()];
        let mut read = cond[t].1.clone();
        for &u in &first[t] {
            fs.push(cond[u].0.not());
            read.extend(cond[u].1.iter().copied());
        }
        fs.extend(ins[t].iter().map(|&s| guard::Guards::step(s)));
        (fs, read)
    };
    let mut never = BTreeSet::new();
    let mut out: Vec<Problem> = unreset.iter().map(|s| at(s, format!("{s} is not left when the superstate is aborted: set its Reset = Abort"))).collect();
    out.extend(initial_inside.iter().map(|s| at(s, format!("{s} is an InitialStep inside a superstate: active from the start, before the superstate is entered (make it a Step; enter leads to the first)"))));
    out.extend(closed_here.iter().map(|s| at(s, format!("{s} has nOut = 0, but its class leaves it by leave: nOut = 0 belongs to its class (extends SuperStep(nOut = 0)), whose end step then leads to no leave: set it there, or connect its outPort[1] here"))));
    out.extend(opened_here.iter().map(|s| at(s, format!("{s} sets nOut, but its class has nOut = 0: none of its steps leads to its leave (leave its nOut as its class has it)"))));
    out.extend(own_cycle.iter().map(|s| at(s, format!("{s} runs at a cycle of its own: inside a superstate its blocks run at the superstate's (Ts = Ts)"))));
    // (the class's own, at its extends SuperStep clause; a class extending another superstate class
    // has its enter and leave connected there: not said)
    if let Some((a, b)) = clause {
        let at_clause = |message: &str| Problem { severity: "warning", ..Problem::at(text, a, b, message.to_string()) };
        if closed && !exit.is_empty() {
            out.push(at_clause("its class has nOut = 0, yet a step leads to leave: take that connection off, or the nOut = 0"));
        }
        // (one end step to leave: two would both give its Active)
        if exit.len() > 1 {
            out.push(at(&blocks[exit[1]].inst, format!("{} leads to leave too, after {}: one end step leads to leave (join the branches before it)", blocks[exit[1]].inst, blocks[exit[0]].inst)));
        }
        // (a superstate's inside whose class leaves by leave: its end step to lead there)
        if inside_super && !closed && exit.is_empty() {
            out.push(at_clause("leave is not connected: none of its steps leads out of the superstate (connect its end step's outPort to leave, or make its class extends SuperStep(nOut = 0))"));
        }
    }
    if by_expr {
        return out;
    }
    for (i, b) in blocks.iter().enumerate() {
        for (port, n, what) in [("inPort", b.n_in, if b.step { "transition enters it" } else { "step leads to it" }), ("outPort", b.n_out, if b.step { "transition leaves it" } else { "step follows it" })] {
            let open: Vec<usize> = (1..=n).filter(|k| !taken.contains(&(i, port.to_string(), *k))).collect();
            if let Some(k) = open.first() {
                let size = if port == "inPort" { "nIn" } else { "nOut" };
                // (fewer ports: only where the open ones are the last; else the later ones' connections moved down first)
                let fewer = if open.iter().copied().eq(n - open.len() + 1..=n) { "" } else { "move the later connections down and " };
                let fix = if b.superstep && port == "outPort" && open.len() == n { "connect one, or give its class extends SuperStep(nOut = 0)".to_string() } else if b.superstep && port == "inPort" && open.len() == n { "connect one: a superstate none enters never runs".to_string() } else if b.step { format!("connect one, or {fewer}set {size} = {}", n - open.len()) } else { format!("connect one, or {fewer}set {size} = {}", (n - open.len()).max(1)) };
                out.push(at(&b.inst, format!("{}.{port}[{k}] is open: no {what} there ({fix})", b.inst)));
            }
        }
        let open: Vec<usize> = (1..=b.n_abort).filter(|k| !taken.contains(&(i, "abortPort".to_string(), *k))).collect();
        if let Some(k) = open.first() {
            let fewer = if open.iter().copied().eq(b.n_abort - open.len() + 1..=b.n_abort) { "" } else { "move the later connections down and " };
            out.push(at(&b.inst, format!("{}.abortPort[{k}] is open: no transition aborts it there (connect one, or {fewer}set nAbort = {}{})", b.inst, b.n_abort - open.len(), if b.n_abort == open.len() { ": aborted only with a superstate it is in; a part of a sequence that none aborts is a subsystem" } else { "" })));
        }
    }
    // (a transition whose condition never holds; one whose condition holds only where that of one
    // before it does, which goes first)
    for (t, b) in blocks.iter().enumerate().filter(|(t, b)| !b.step && !ins[*t].is_empty()) {
        let what = if b.signal { "the signal at its Condition can never be 1".to_string() } else { format!("its condition ({}) can never hold", b.cond.as_deref().unwrap_or("true")) };
        let steps = ins[t].iter().map(|&s| guard::Guards::step(s));
        if !may(&std::iter::once(cond[t].0.clone()).chain(steps).collect::<Vec<_>>()) {
            out.push(at(&b.inst, format!("{} never fires: {what}", b.inst)));
            never.insert(t);
        } else if !may(&fires(t).0) {
            let us: Vec<&str> = first[t].iter().map(|&u| blocks[u].inst.as_str()).collect();
            // (the aborts' words where they alone hold it back, not an earlier port's transition)
            let by_aborts = || {
                let mut fs = vec![cond[t].0.clone()];
                fs.extend(first[t].iter().filter(|u| aborts.contains(*u)).map(|&u| cond[u].0.not()));
                fs.extend(ins[t].iter().map(|&s| guard::Guards::step(s)));
                !may(&fs)
            };
            if !aborts.contains(&t) && first[t].iter().any(|u| aborts.contains(u)) && by_aborts() {
                let us: Vec<&str> = first[t].iter().filter(|u| aborts.contains(*u)).map(|&u| blocks[u].inst.as_str()).collect();
                out.push(at(&b.inst, format!("{} never fires: whenever its condition holds, that of {} does too, the superstate's abort, which goes first; narrow the abort's condition", b.inst, us.join(", "))));
            } else {
                out.push(at(&b.inst, format!("{} never fires: whenever its condition holds, that of {} does too, which goes first (an earlier port of its step); give it the earlier port, or narrow the other condition", b.inst, us.join(", "))));
            }
            never.insert(t);
        }
    }
    // (each sequence: the blocks its connections hold together)
    let mut chart = vec![usize::MAX; blocks.len()];
    let mut charts = vec![];
    for s in 0..blocks.len() {
        if chart[s] != usize::MAX {
            continue;
        }
        let (mut todo, mut members) = (vec![s], vec![]);
        chart[s] = charts.len();
        while let Some(i) = todo.pop() {
            members.push(i);
            for &j in &linked[i] {
                if chart[j] == usize::MAX {
                    chart[j] = charts.len();
                    todo.push(j);
                }
            }
        }
        members.sort();
        charts.push(members);
    }
    for members in &charts {
        let steps: Vec<usize> = members.iter().copied().filter(|&i| blocks[i].step).collect();
        let Some(&first) = steps.first() else { continue };
        let ts = &blocks[members.iter().copied().find(|&i| blocks[i].initial).unwrap_or(first)].ts;
        let same = |a: &str, b: &str| match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
            (Ok(x), Ok(y)) => (x - y).abs() <= 1e-12 * x.abs().max(y.abs()),
            _ => a.trim() == b.trim(),
        };
        // (inside a superstate: each at the superstate's, Ts = Ts, which own_cycle says)
        for &i in members.iter().filter(|&&i| !inside_super && !same(&blocks[i].ts, ts)) {
            out.push(at(&blocks[i].inst, format!("{} runs every {} s, its sequence every {ts} s: a step and its transitions run in the same cycle (set the same Ts)", blocks[i].inst, blocks[i].ts)));
        }
        // ponytail: a sequence that goes on in a subsystem or the diagram around it is checked here in
        // its parts alone (ports, conditions); its markings would need its other parts, read from there
        // (a superstate's inside: its chain from the step its enter leads to, to the one that leads to
        // its leave, where it is left)
        let sub = members.iter().any(|i| entry.contains(i));
        if members.iter().any(|&i| beyond[i] && !entry.contains(&i) && !exit.contains(&i)) || (sub && exit.is_empty() && !closed) {
            continue;
        }
        let end = |s: usize| blocks[s].n_out == 0 || exit.contains(&s);
        // (inside a superstate, a chain that its enter does not lead to: never active)
        if inside_super && !sub && !steps.iter().any(|&i| blocks[i].initial) {
            let names: Vec<&str> = steps.iter().map(|&i| blocks[i].inst.as_str()).collect();
            let (is, it) = if names.len() > 1 { ("are", "them") } else { ("is", "it") };
            out.push(at(&blocks[first].inst, format!("{} {is} never active: the superstate's enter does not lead to {it}", names.join(", "))));
            continue;
        }
        if !sub && !steps.iter().any(|&i| blocks[i].initial) {
            out.push(at(&blocks[first].inst, format!("the sequence of {} has no InitialStep: none of its steps is ever active", blocks[first].inst)));
            continue;
        }
        // (the sequence reset from outside: its InitialStep's Reset, each of its steps' the same signal, or
        // that one stays active beside the initial step after it)
        let chain_reset = if sub { None } else { steps.iter().find_map(|&i| if blocks[i].initial { blocks[i].reset.clone() } else { None }) };
        if let Some(r) = &chain_reset {
            for &i in steps.iter().filter(|&&i| blocks[i].reset.as_ref() != Some(r)) {
                out.push(at(&blocks[i].inst, format!("{} is not left when the sequence is reset to its initial position (its InitialStep's Reset = {r}): set its Reset = {r} too", blocks[i].inst)));
            }
        }
        // (the markings from the initial steps', each step a bit; a transition whose steps are all
        // active may fire where its condition may hold, the steps it reads as the marking has them)
        let bit: HashMap<usize, usize> = steps.iter().enumerate().map(|(k, &i)| (i, k)).collect();
        let trans: Vec<usize> = members.iter().copied().filter(|&i| !blocks[i].step && !ins[i].is_empty()).collect();
        let mut known: HashMap<(usize, Vec<bool>), bool> = HashMap::new();
        let mut can = |t: usize, m: &[bool]| -> bool {
            if never.contains(&t) {
                return false;
            }
            let (fs, read) = fires(t);
            let read: Vec<usize> = read.into_iter().filter(|s| bit.contains_key(s)).collect();
            let key = (t, read.iter().map(|s| m[bit[s]]).collect::<Vec<_>>());
            *known.entry(key).or_insert_with(|| may(&fs.into_iter().chain(read.iter().map(|&s| { let v = guard::Guards::step(s); if m[bit[&s]] { v } else { v.not() } })).collect::<Vec<_>>()))
        };
        let start: Vec<bool> = steps.iter().map(|&i| blocks[i].initial || entry.contains(&i)).collect();
        let (mut index, mut marks, mut todo, mut edges) = (HashMap::from([(start.clone(), 0)]), vec![start], vec![0], vec![]);
        let (mut active, mut fired, mut together) = (vec![false; steps.len()], BTreeSet::new(), BTreeSet::new());
        let (mut twice, mut stuck, mut dead) = (std::collections::BTreeMap::new(), None, vec![]);
        while let Some(mi) = todo.pop() {
            let m = marks[mi].clone();
            m.iter().enumerate().filter(|(_, on)| **on).for_each(|(k, _)| active[k] = true);
            let mut any = false;
            for &t in &trans {
                if !ins[t].iter().all(|s| m[bit[s]]) {
                    continue;
                }
                together.insert(t);
                if !can(t, &m) {
                    continue;
                }
                any = true;
                fired.insert(t);
                let mut next = m.clone();
                ins[t].iter().for_each(|s| next[bit[s]] = false);
                for s in &outs[t] {
                    if next[bit[s]] {
                        twice.entry(*s).or_insert(t);
                    }
                    next[bit[s]] = true;
                }
                let ni = match index.get(&next) {
                    Some(&ni) => ni,
                    None if marks.len() < MARKINGS => {
                        index.insert(next.clone(), marks.len());
                        marks.push(next);
                        todo.push(marks.len() - 1);
                        marks.len() - 1
                    }
                    None => continue,
                };
                edges.push((mi, ni, t));
            }
            if !any && m.iter().enumerate().any(|(k, on)| *on && !end(steps[k])) {
                dead.push(mi);
                stuck.get_or_insert(m);
            }
        }
        if let Some(g) = graphs.as_deref_mut() {
            let names = |m: &[bool]| m.iter().enumerate().filter(|(_, on)| **on).map(|(k, _)| blocks[steps[k]].inst.clone()).collect::<Vec<_>>();
            g.push(serde_json::json!({
                "steps": steps.iter().map(|&s| blocks[s].inst.clone()).collect::<Vec<_>>(),
                "markings": marks.iter().map(|m| names(m)).collect::<Vec<_>>(),
                "edges": edges.iter().map(|&(a, b, t)| serde_json::json!({ "from": a, "to": b, "transition": blocks[t].inst })).collect::<Vec<_>>(),
                "deadlocks": dead.clone(),
                "complete": marks.len() < MARKINGS,
            }));
        }
        if marks.len() >= MARKINGS {
            continue;
        }
        for (_, &s) in steps.iter().enumerate().filter(|(k, _)| !active[*k]) {
            out.push(at(&blocks[s].inst, format!("{} is never active: no transitions from {} lead to it", blocks[s].inst, if sub { "the step enter leads to" } else { "the initial step" })));
        }
        for &t in trans.iter().filter(|t| !fired.contains(t) && !never.contains(t) && ins[**t].iter().all(|s| active[bit[s]])) {
            let from: Vec<&str> = ins[t].iter().map(|&s| blocks[s].inst.as_str()).collect();
            if !together.contains(&t) {
                out.push(at(&blocks[t].inst, format!("{} never fires: its steps {} are never active together (a join's steps are the ends of parallel branches, not of alternatives)", blocks[t].inst, from.join(", "))));
            } else {
                out.push(at(&blocks[t].inst, format!("{} never fires: where {} {} active, its condition cannot hold (it reads which steps are active)", blocks[t].inst, from.join(" and "), if from.len() > 1 { "are" } else { "is" })));
            }
        }
        for (s, t) in twice {
            out.push(at(&blocks[s].inst, format!("{} can be entered by {} while it is still active: it then stays active once, and a branch is lost (end parallel branches in a join, a transition out of all of them)", blocks[s].inst, blocks[t].inst)));
        }
        let named = |m: &[bool]| m.iter().enumerate().filter(|(_, on)| **on).map(|(k, _)| blocks[steps[k]].inst.as_str()).collect::<Vec<_>>().join(", ");
        // (a superstate left from its end step while another of its steps is active: that one would
        // stay active after it, beyond its abort)
        if let Some(m) = marks.iter().find(|m| m.iter().enumerate().any(|(k, on)| *on && exit.contains(&steps[k])) && m.iter().enumerate().any(|(k, on)| *on && !exit.contains(&steps[k]))) {
            let x = steps[m.iter().enumerate().position(|(k, on)| *on && exit.contains(&steps[k])).unwrap_or(0)];
            let rest: Vec<&str> = m.iter().enumerate().filter(|(k, on)| **on && !exit.contains(&steps[*k])).map(|(k, _)| blocks[steps[k]].inst.as_str()).collect();
            out.push(at(&blocks[x].inst, format!("the superstate can be left from {} while {} {} still active: that would stay active after it, beyond its abort (join the parallel branches before {})", blocks[x].inst, rest.join(", "), if rest.len() > 1 { "are" } else { "is" }, blocks[x].inst)));
        }
        if let Some(m) = stuck {
            let s = steps[m.iter().position(|on| *on).unwrap_or(0)];
            out.push(at(&blocks[s].inst, format!("the sequence can come to a stop with {} active: none of their transitions can fire (a join waits for a step that is not active, or no condition can hold); only an end step (nOut = 0){} may end it", named(&m), if sub { " or the step that leads to leave" } else { "" })));
            continue;
        }
        // (back to its start: from each marking, the initial one or an end step's reached)
        // (or, its steps all reset with the sequence, by its reset)
        let reset = |m: &[bool]| chain_reset.is_some() && m.iter().enumerate().all(|(k, on)| !*on || blocks[steps[k]].reset == chain_reset);
        let mut back: Vec<bool> = marks.iter().enumerate().map(|(i, m)| i == 0 || m.iter().enumerate().any(|(k, on)| *on && end(steps[k])) || reset(m)).collect();
        let mut before: Vec<Vec<usize>> = vec![vec![]; marks.len()];
        edges.iter().for_each(|&(a, b, _)| before[b].push(a));
        let mut todo: Vec<usize> = (0..marks.len()).filter(|&i| back[i]).collect();
        while let Some(i) = todo.pop() {
            for &a in &before[i] {
                if !back[a] {
                    back[a] = true;
                    todo.push(a);
                }
            }
        }
        if let Some(i) = back.iter().position(|b| !b) {
            let s = steps[marks[i].iter().position(|on| *on).unwrap_or(0)];
            let home: Vec<&str> = steps.iter().filter(|&&s| blocks[s].initial).map(|&s| blocks[s].inst.as_str()).collect();
            let is = if marks[i].iter().filter(|on| **on).count() > 1 { "are" } else { "is" };
            // (inside a superstate: its end step, which leads to its leave)
            if sub {
                let ends: Vec<&str> = exit.iter().map(|&s| blocks[s].inst.as_str()).collect();
                let to = if ends.is_empty() { "an end step (nOut = 0)".to_string() } else { format!("its end step {} nor to an end step (nOut = 0)", ends.join(", ")) };
                out.push(at(&blocks[s].inst, format!("once {} {is} active, the superstate never gets to {to}: it runs on in a part of itself", named(&marks[i]))));
            } else {
                out.push(at(&blocks[s].inst, format!("once {} {is} active, the sequence never gets back to {} nor to an end step (nOut = 0): it runs on in a part of itself", named(&marks[i]), home.join(", "))));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(decls: &[&str], conns: &[&str]) -> String {
        let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let d: String = decls.iter().map(|d| format!("  Fabelica.Automation.Sequence.{d} {pl};\n")).collect();
        let c: String = conns.iter().map(|c| format!("  connect({c});\n")).collect();
        format!("model Net\n{d}equation\n{c}end Net;\n")
    }

    /// The reachability graph the Check builds, for `--mo-check` (fabelica#29, V7): a loop of two steps,
    /// two markings and back; two chains taking two resources (steps they share, as places of a Petri
    /// net) in opposite order, the classic deadlock: A holding R1 and B holding R2, each waiting for
    /// the other's.
    #[test]
    fn a_sequence_s_reachability_graph() {
        let lp = net(&["InitialStep a1", "Transition ta", "Step a2", "Transition tb"], &["a1.outPort[1], ta.inPort[1]", "ta.outPort[1], a2.inPort[1]", "a2.outPort[1], tb.inPort[1]", "tb.outPort[1], a1.inPort[1]"]);
        let g = graphs(&lp, None, &[]);
        assert_eq!(g.len(), 1, "{g:?}");
        assert_eq!(g[0]["markings"], serde_json::json!([["a1"], ["a2"]]), "{g:?}");
        assert_eq!(g[0]["edges"], serde_json::json!([{ "from": 0, "to": 1, "transition": "ta" }, { "from": 1, "to": 0, "transition": "tb" }]), "{g:?}");
        assert_eq!((g[0]["deadlocks"].clone(), g[0]["complete"].clone()), (serde_json::json!([]), serde_json::json!(true)), "{g:?}");
        let two = net(
            &["InitialStep A0", "InitialStep B0", "InitialStep R1(nIn = 2, nOut = 2)", "InitialStep R2(nIn = 2, nOut = 2)", "Transition tA1(nIn = 2)", "Step A1", "Transition tA2(nIn = 2)", "Step A2", "Transition tA3(nOut = 3)", "Transition tB1(nIn = 2)", "Step B1", "Transition tB2(nIn = 2)", "Step B2", "Transition tB3(nOut = 3)"],
            &[
                "A0.outPort[1], tA1.inPort[1]", "R1.outPort[1], tA1.inPort[2]", "tA1.outPort[1], A1.inPort[1]", "A1.outPort[1], tA2.inPort[1]", "R2.outPort[1], tA2.inPort[2]", "tA2.outPort[1], A2.inPort[1]", "A2.outPort[1], tA3.inPort[1]", "tA3.outPort[1], A0.inPort[1]", "tA3.outPort[2], R1.inPort[1]", "tA3.outPort[3], R2.inPort[1]",
                "B0.outPort[1], tB1.inPort[1]", "R2.outPort[2], tB1.inPort[2]", "tB1.outPort[1], B1.inPort[1]", "B1.outPort[1], tB2.inPort[1]", "R1.outPort[2], tB2.inPort[2]", "tB2.outPort[1], B2.inPort[1]", "B2.outPort[1], tB3.inPort[1]", "tB3.outPort[1], B0.inPort[1]", "tB3.outPort[2], R2.inPort[2]", "tB3.outPort[3], R1.inPort[2]",
            ],
        );
        let g = graphs(&two, None, &[]);
        assert_eq!(g.len(), 1, "one net: the chains share their resources {g:?}");
        let markings = g[0]["markings"].as_array().unwrap();
        let stuck: Vec<&serde_json::Value> = g[0]["deadlocks"].as_array().unwrap().iter().map(|i| &markings[i.as_u64().unwrap() as usize]).collect();
        assert_eq!(stuck, [&serde_json::json!(["A1", "B1"])], "{g:?}");
        // (A2 and B2, each needing both resources, never active together: mutual exclusion)
        assert!(!markings.iter().any(|m| m.as_array().unwrap().contains(&"A2".into()) && m.as_array().unwrap().contains(&"B2".into())), "{g:?}");
        assert!(problems(&two, None, &[]).iter().any(|p| p.message.contains("can come to a stop with A1, B1 active")), "{:?}", problems(&two, None, &[]).iter().map(|p| &p.message).collect::<Vec<_>>());
    }
    /// A sequence reset from outside (fabelica#44): its InitialStep's Reset, each step's the same signal; a
    /// loop that never gets back to the initial step by its transitions gets back by the reset, and a
    /// step whose Reset is another signal would stay active beside the initial step after it.
    #[test]
    fn a_sequence_reset_to_its_initial_position() {
        let msgs = |resets: [&str; 3]| {
            let n = net(
                &[&format!("InitialStep a1(nIn = 0, Reset = {})", resets[0]), "Transition t1", &format!("Step a2(nIn = 2, Reset = {})", resets[1]), "Transition t2", &format!("Step a3(Reset = {})", resets[2]), "Transition t3"],
                &["a1.outPort[1], t1.inPort[1]", "t1.outPort[1], a2.inPort[1]", "a2.outPort[1], t2.inPort[1]", "t2.outPort[1], a3.inPort[1]", "a3.outPort[1], t3.inPort[1]", "t3.outPort[1], a2.inPort[2]"],
            );
            problems(&n, None, &[]).into_iter().map(|p| p.message).collect::<Vec<_>>()
        };
        let none = msgs(["false", "false", "false"]);
        assert!(none.iter().any(|m| m.contains("never gets back to a1")), "{none:?}");
        let all = msgs(["stop", "stop", "stop"]);
        assert!(all.is_empty(), "{all:?}");
        let one = msgs(["stop", "stop", "false"]);
        assert!(one.iter().any(|m| m.contains("a3 is not left when the sequence is reset") && m.contains("Reset = stop too")), "{one:?}");
        assert_eq!(one.len(), 1, "a3 gets back through a2, which is reset: {one:?}");
    }
}
