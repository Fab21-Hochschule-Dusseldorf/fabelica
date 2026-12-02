//! A diagram's sequences (Fabelica.Automation.Sequence) checked as the nets of steps and transitions
//! they are, their conditions left aside (any may hold, as the plant decides): what the Check says of
//! them beside the compiler. A port left open; a cycle time other than its sequence's; a sequence
//! without an initial step; and from the markings the initial steps reach: a step never active, a
//! join that never fires, a step entered while still active (two branches become one, or a
//! parallel branch runs on unjoined), a sequence that can come to a stop outside its end steps.

use super::*;

const SEQ: &str = "Fabelica.Automation.Sequence.";
/// More markings than these: the reachability checks left out (a net of many parallel branches)
const MARKINGS: usize = 20000;

struct Block {
    inst: String,
    step: bool,
    initial: bool,
    n_in: usize,
    n_out: usize,
    ts: String,
}

/// `inst.port[k]` as (inst, port, k); `inst.port` as port 1 (a vector of one).
fn end_of(c: &str) -> Option<(&str, &str, usize)> {
    let (inst, rest) = c.split_once('.')?;
    match rest.split_once('[') {
        Some((port, k)) => Some((inst, port, k.strip_suffix(']')?.trim().parse().ok()?)),
        None => Some((inst, rest, 1)),
    }
}

/// Where `inst` is declared in `text` (its name after its type), else its first mention.
fn decl_of(text: &str, inst: &str) -> (usize, usize) {
    let found = [" (", " ", ";", "("].iter().filter_map(|t| text.find(&format!(" {inst}{t}")).map(|k| k + 1)).min();
    let k = found.or_else(|| text.find(inst)).unwrap_or(0);
    (k, k + inst.len())
}

pub(super) fn problems(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Vec<Problem> {
    let items = load(text);
    let lib = MoLib::for_dir(dir, libs);
    let scope = scope_of(text);
    let mut blocks = vec![];
    for it in &items {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        let Some(cls) = lib.resolve(&scope, sym).and_then(|q| q.strip_prefix(SEQ).map(String::from)) else { continue };
        let mods = linearize::modifier_values(attrs.get("Modifiers").map_or("", |m| m.as_str()));
        let get = |n: &str| mods.iter().find(|(k, _)| k == n).map(|(_, v)| v.trim().to_string());
        let count = |n: &str| get(n).map_or(Some(1), |v| v.parse::<usize>().ok());
        // (a size by an expression: not worked out here, its sequence not checked)
        let (Some(n_in), Some(n_out)) = (count("nIn"), count("nOut")) else { return vec![] };
        let inst = attrs.get("InstName").cloned().unwrap_or_default();
        blocks.push(Block { inst, step: cls.ends_with("Step"), initial: cls == "InitialStep", n_in, n_out, ts: get("Ts").unwrap_or_else(|| "0.1".into()) });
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
    for it in &items {
        let Item::Conn { a, b, .. } = it else { continue };
        let (Some(ea), Some(eb)) = (end_of(a), end_of(b)) else { continue };
        let (Some(ia), Some(ib)) = (idx(ea.0), idx(eb.0)) else { continue };
        taken.insert((ia, ea.1.to_string(), ea.2));
        taken.insert((ib, eb.1.to_string(), eb.2));
        linked[ia].push(ib);
        linked[ib].push(ia);
        // (a step's out port to a transition's in port, a transition's out port to a step's in port)
        for ((i, p), (j, _)) in [((ia, ea.1), (ib, eb.1)), ((ib, eb.1), (ia, ea.1))] {
            match (blocks[i].step, blocks[j].step, p) {
                (true, false, "outPort") => ins[j].push(i),
                (false, true, "outPort") => outs[i].push(j),
                _ => {}
            }
        }
    }
    let mut out = vec![];
    for (i, b) in blocks.iter().enumerate() {
        for (port, n, what) in [("inPort", b.n_in, if b.step { "transition enters it" } else { "step leads to it" }), ("outPort", b.n_out, if b.step { "transition leaves it" } else { "step follows it" })] {
            let open: Vec<usize> = (1..=n).filter(|k| !taken.contains(&(i, port.to_string(), *k))).collect();
            if let Some(k) = open.first() {
                let size = if port == "inPort" { "nIn" } else { "nOut" };
                let fix = if b.step { format!("connect one, or set {size} = {}", n - open.len()) } else { format!("connect one, or set {size} = {}", (n - open.len()).max(1)) };
                out.push(at(&b.inst, format!("{}.{port}[{k}] is open: no {what} there ({fix})", b.inst)));
            }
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
        for &i in members.iter().filter(|&&i| blocks[i].ts != *ts) {
            out.push(at(&blocks[i].inst, format!("{} runs every {} s, its sequence every {ts} s: a step and its transitions run in the same cycle (set the same Ts)", blocks[i].inst, blocks[i].ts)));
        }
        if !steps.iter().any(|&i| blocks[i].initial) {
            out.push(at(&blocks[first].inst, format!("the sequence of {} has no InitialStep: none of its steps is ever active", blocks[first].inst)));
            continue;
        }
        // (the markings from the initial steps', each step a bit; any transition whose steps are all
        // active may fire, as any condition may hold)
        let bit: std::collections::HashMap<usize, usize> = steps.iter().enumerate().map(|(k, &i)| (i, k)).collect();
        let trans: Vec<usize> = members.iter().copied().filter(|&i| !blocks[i].step && !ins[i].is_empty()).collect();
        let start: Vec<bool> = steps.iter().map(|&i| blocks[i].initial).collect();
        let (mut seen, mut todo) = (std::collections::HashSet::from([start.clone()]), vec![start]);
        let (mut active, mut fired) = (vec![false; steps.len()], std::collections::BTreeSet::new());
        let (mut twice, mut stuck) = (std::collections::BTreeMap::new(), None);
        while let Some(m) = todo.pop() {
            m.iter().enumerate().filter(|(_, on)| **on).for_each(|(k, _)| active[k] = true);
            let mut any = false;
            for &t in &trans {
                if !ins[t].iter().all(|s| m[bit[s]]) {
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
                if seen.len() < MARKINGS && seen.insert(next.clone()) {
                    todo.push(next);
                }
            }
            if !any && stuck.is_none() && m.iter().enumerate().any(|(k, on)| *on && blocks[steps[k]].n_out > 0) {
                stuck = Some(m);
            }
        }
        if seen.len() >= MARKINGS {
            continue;
        }
        for (_, &s) in steps.iter().enumerate().filter(|(k, _)| !active[*k]) {
            out.push(at(&blocks[s].inst, format!("{} is never active: no transitions from the initial step lead to it", blocks[s].inst)));
        }
        for &t in trans.iter().filter(|t| !fired.contains(t) && ins[**t].len() > 1 && ins[**t].iter().all(|s| active[bit[s]])) {
            let from: Vec<&str> = ins[t].iter().map(|&s| blocks[s].inst.as_str()).collect();
            out.push(at(&blocks[t].inst, format!("{} never fires: its steps {} are never active together (a join's steps are the ends of parallel branches, not of alternatives)", blocks[t].inst, from.join(", "))));
        }
        for (s, t) in twice {
            out.push(at(&blocks[s].inst, format!("{} can be entered by {} while it is still active: it then stays active once, and a branch is lost (end parallel branches in a join, a transition out of all of them)", blocks[s].inst, blocks[t].inst)));
        }
        if let Some(m) = stuck {
            let on: Vec<&str> = m.iter().enumerate().filter(|(_, on)| **on).map(|(k, _)| blocks[steps[k]].inst.as_str()).collect();
            let s = steps[m.iter().position(|on| *on).unwrap_or(0)];
            out.push(at(&blocks[s].inst, format!("the sequence can come to a stop with {} active: none of their transitions can fire (a join waits for a step that is not active); only an end step (nOut = 0) may end it", on.join(", "))));
        }
    }
    out
}
