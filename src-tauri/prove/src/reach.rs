//! The run's reachable set, step by step: pieces of states (affine over their symbols) with the discrete
//! values the next instant reads as pre values. A piece an instant cannot decide (a mode, a requirement)
//! is split along the symbol that decides it; pieces with the same discrete values are joined; each
//! step's errors become symbols of their own, the least of them merged when there are too many.

use crate::affine::{Aff, Tri, Val};
use crate::enclose::{self, Syms, Work};
use crate::model::{Bin, Eqn, Kind, Model, Node, N};
use crate::tape::{run_forced, Seg, TStep, Tape};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum Req {
    /// Min ≤ u ≤ Max while active, from `from` on
    InRange { name: String, u: u32, active: Option<u32>, min: f64, max: f64, from: f64 },
    /// cond while active, from `from` on
    Always { name: String, cond: u32, active: Option<u32>, from: f64 },
    /// after each rise of trigger, response within `time` (a rise while one waits: the earlier counts)
    Within { name: String, trigger: u32, response: u32, time: f64 },
    /// from `time` after each rise of trigger until the next, |u - reference| ≤ tol
    Settles { name: String, trigger: u32, u: u32, reference: u32, tol: f64, time: f64 },
}

impl Req {
    pub fn name(&self) -> &str {
        match self {
            Req::InRange { name, .. } | Req::Always { name, .. } | Req::Within { name, .. } | Req::Settles { name, .. } => name,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub t0: f64,
    pub t1: f64,
    pub h: f64,
    /// how often a piece is halved within an instant
    pub max_split: usize,
    /// symbols a piece keeps
    pub symbols: usize,
    pub max_pieces: usize,
    /// each step's pieces and state ranges on stderr
    pub trace: bool,
}

#[derive(Clone, Debug)]
pub struct Verdict {
    pub name: String,
    pub proven: bool,
    /// an InRange proven: inside its bounds between the samples too (its U over the flow's enclosure
    /// of each step)
    pub between: Option<bool>,
    /// every state the step can be in violates it (the run's own among them): a violation, not a
    /// wide enclosure
    pub violated: bool,
    pub at: Option<f64>,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub verdicts: Vec<Verdict>,
    /// none: every step the plant's flow between the samples; else Euler's step at each, and where and
    /// why not the flow (a step it could not enclose, a requirement it did not prove)
    pub flow: Option<(f64, String)>,
    pub steps: usize,
    pub most_pieces: usize,
    /// why the enclosure ended before the run's end
    pub stopped: Option<(f64, String)>,
    /// each state's range at the end (or where it stopped)
    pub states: Vec<(String, f64, f64)>,
    /// where the run is at its last instant, before it is judged (none where it stopped before)
    pub end: Option<End>,
}

/// The run's last instant: an induction from there takes the time after it (`--induct --until`).
#[derive(Clone, Debug)]
pub struct End {
    /// each state's and pre value's range over the pieces, by its variable (a Boolean 0..1 where undecided)
    pub ranges: Vec<(u32, f64, f64)>,
    /// every variable's value in one piece (the instant's guess, its states and pre values its own middles)
    pub point: Vec<f64>,
    /// a Within's Trigger risen and not answered yet there, or a Settles' not settled yet: its deadline after the run
    pub waits: bool,
    /// by requirement: a Within's Trigger high at the instant before, in every piece (it cannot rise at the end)
    pub high: Vec<bool>,
}

#[derive(Clone)]
struct Piece {
    x: Vec<Aff>,
    pre: Vec<Val>,
    /// the inputs constant over the run but unknown in their range
    fixed: Vec<Aff>,
    guess: Vec<f64>,
    /// each requirement's monitor (Within, Settles)
    mon: Vec<Mon>,
}

/// A Within's or Settles' monitor: its Trigger at the instant before; the step its Trigger rose at,
/// Within's not answered yet, Settles' [`SETTLED`] once its Time is up (until it rises again).
type Mon = (bool, Option<u32>);
const SETTLED: u32 = u32::MAX;
const EPS: f64 = 1e-9;

fn options(x: Tri) -> &'static [bool] {
    match x {
        Tri::T => &[true],
        Tri::F => &[false],
        Tri::U => &[true, false],
    }
}

/// A Within's monitor at step k (time t, the steps h apart from t0), its Trigger and Response as
/// they are: each next monitor it can have, with the deadline missed where it was (as a run judges
/// it: told by the first sample after the deadline; the monitor idle again after).
fn within(m: Mon, trigger: Tri, response: Tri, k: u32, t: f64, t0: f64, h: f64, time: f64) -> Vec<(Mon, Option<(f64, f64)>)> {
    let mut out = vec![];
    for &on in options(trigger) {
        let since = m.1.or((on && !m.0).then_some(k));
        for &answered in options(response) {
            // (its deadline first: a Response first seen after it is late)
            let o = match since {
                Some(k0) => {
                    let rose = t0 + k0 as f64 * h;
                    let due = rose + time;
                    if t > due + EPS * due.abs().max(1.0) {
                        ((on, None), Some((rose, due)))
                    } else if answered {
                        ((on, None), None)
                    } else {
                        ((on, since), None)
                    }
                }
                None => ((on, None), None),
            };
            if !out.contains(&o) {
                out.push(o);
            }
        }
    }
    out
}

/// A Settles' monitor at step k: each next monitor it can have, and whether it is settled now.
fn settles(m: Mon, trigger: Tri, k: u32, t: f64, t0: f64, h: f64, time: f64) -> Vec<(Mon, bool)> {
    let mut out = vec![];
    for &on in options(trigger) {
        let since = if on && !m.0 { Some(k) } else { m.1 };
        let settled = match since {
            Some(SETTLED) => true,
            Some(k0) => {
                let at = t0 + k0 as f64 * h + time;
                t >= at - EPS * at.abs().max(1.0)
            }
            None => false,
        };
        let o = ((on, if settled { Some(SETTLED) } else { since }), settled);
        if !out.contains(&o) {
            out.push(o);
        }
    }
    out
}

impl Piece {
    fn forms(&self) -> impl Iterator<Item = &Aff> {
        self.x.iter().chain(self.pre.iter().filter_map(|v| if let Val::A(a) = v { Some(a) } else { None })).chain(self.fixed.iter())
    }
    fn substitute(&self, s: u32, k: f64, r: f64) -> Piece {
        Piece {
            x: self.x.iter().map(|a| a.substitute(s, k, r)).collect(),
            pre: self.pre.iter().map(|v| if let Val::A(a) = v { Val::A(a.substitute(s, k, r)) } else { v.clone() }).collect(),
            fixed: self.fixed.iter().map(|a| a.substitute(s, k, r)).collect(),
            guess: self.guess.clone(),
            mon: self.mon.clone(),
        }
    }
    fn symbols(&self) -> std::collections::HashSet<u32> {
        self.forms().flat_map(|f| f.t.iter().map(|p| p.0)).collect()
    }
    /// a piece no state is in (a half of a split outside what the intervals allow)
    fn empty(&self) -> bool {
        self.forms().any(|a| a.empty())
    }
    fn key(&self) -> (Vec<Tri>, Vec<Mon>) {
        (self.pre.iter().filter_map(|v| if let Val::B(b) = v { Some(*b) } else { None }).collect(), self.mon.clone())
    }
}

pub struct Problem<'a> {
    pub m: &'a Model,
    pub tape: &'a Tape,
    /// every variable's value at the start (states, pre values, inputs; a guess of the unknowns)
    pub start: Vec<f64>,
    /// real inputs free in [lo, hi] at every instant
    pub ranges: Vec<(u32, f64, f64)>,
    /// real inputs constant over the run, anywhere in [lo, hi]
    pub constant: Vec<(u32, f64, f64)>,
    /// Boolean inputs free at every instant
    pub free: Vec<u32>,
    pub reqs: Vec<Req>,
    /// Boolean variables true at every instant of the runs proven for (Assumptions): a piece where one is
    /// false no state of those
    pub assume: Vec<u32>,
}

struct Status {
    /// an InRange: its U over every step's flow between the samples inside its bounds so far
    between: bool,
    first: Option<(f64, String)>,
    /// this step's pieces so far: each outside the requirement as a whole
    step: f64,
    all_out: bool,
    any: bool,
    out: (f64, String),
    violated: Option<(f64, String)>,
}

/// Proves over the plant's flow between the samples; where that does not carry the proof (a step whose flow
/// is not enclosed, a requirement it leaves open), over Euler's step at each Interval instead, and says why.
pub fn prove(p: &Problem, opt: &Options) -> Report {
    let r = prove_by(p, opt, true);
    let why = r.stopped.clone().or_else(|| r.verdicts.iter().find(|v| !v.proven && !v.violated).map(|v| (v.at.unwrap_or(opt.t1), format!("{} not proven over it", v.name))));
    match why {
        None => r,
        Some(why) => Report { flow: Some(why), ..prove_by(p, opt, false) },
    }
}

fn prove_by(p: &Problem, opt: &Options, by_flow: bool) -> Report {
    let m = p.m;
    let mut syms = Syms::default();
    let mut w = Work::new(m);
    // every unknown's defining node, as the instant solves it (for where an undecided value comes from)
    let mut defs: HashMap<u32, N> = m.eqs.iter().filter_map(|e| if let Eqn::Def { var, value } = e { Some((*var, *value)) } else { None }).collect();
    for st in &p.tape.steps {
        match st {
            crate::tape::TStep::Assign { var, value, .. } => {
                defs.insert(*var, *value);
            }
            crate::tape::TStep::Loop(lp) => {
                for (_, v, x) in &lp.assigns {
                    defs.insert(*v, *x);
                }
                for (v, d) in &lp.checks.1 {
                    defs.insert(*v, *d);
                }
            }
        }
    }
    let mut status: Vec<Status> = p.reqs.iter().map(|_| Status { between: true, first: None, step: f64::NAN, all_out: true, any: false, out: (f64::NAN, String::new()), violated: None }).collect();
    let start = Piece {
        x: m.states.iter().map(|(x, _)| Aff::konst(p.start[*x as usize])).collect(),
        pre: m
            .pre
            .iter()
            .map(|(pv, _)| {
                if m.vars[*pv as usize].boolean {
                    Val::B(if p.start[*pv as usize] != 0.0 { Tri::T } else { Tri::F })
                } else {
                    Val::A(Aff::konst(p.start[*pv as usize]))
                }
            })
            .collect(),
        fixed: p.constant.iter().map(|(_, lo, hi)| Aff::sym(0.5 * (lo + hi), syms.fresh(), 0.5 * (hi - lo))).collect(),
        guess: p.start.clone(),
        mon: vec![(false, None); p.reqs.len()],
    };
    let mut pieces = vec![start];
    let steps = ((opt.t1 - opt.t0) / opt.h).round().max(0.0) as usize;
    let mut most = 1;
    let mut stopped = None;
    let mut done_steps = 0;
    let sw = switching(m, p.tape);
    let mut fl = (None, 4);
    let mut cx = Ctx { by_flow, fl: &mut fl, p, opt, defs: &defs, sw: &sw, syms: &mut syms, w: &mut w, status: &mut status, doubt: false };
    let mut end = None;
    'run: for k in 0..=steps {
        let t = opt.t0 + k as f64 * opt.h;
        if k == steps && !pieces.is_empty() {
            end = Some(end_of(m, p, &pieces, t));
        }
        // a varying input's value at this instant: one symbol for every piece
        let inputs: Vec<Aff> = p.ranges.iter().map(|(_, lo, hi)| Aff::sym(0.5 * (lo + hi), cx.syms.fresh(), 0.5 * (hi - lo))).collect();
        let mut next: Vec<Piece> = vec![];
        for pc in &pieces {
            for combo in 0..(1usize << p.free.len()) {
                match explore(&mut cx, pc.clone(), combo, t, k == steps, &inputs, 0, &[], &[]) {
                    Ok(mut ps) => next.append(&mut ps),
                    Err(e) => {
                        stopped = Some((t, e));
                        break 'run;
                    }
                }
            }
        }
        if let Some(e) = cx.fl.0.take() {
            stopped = Some(e);
            break;
        }
        // a requirement every piece of the step violated as a whole: violated
        for st in cx.status.iter_mut() {
            if st.step == t && st.any && st.all_out && st.violated.is_none() {
                st.violated = Some(st.out.clone());
            }
        }
        done_steps = k;
        // (no state left that keeps the assumptions, the last step's too: nothing from here proven, said
        // rather than vacuously)
        if next.is_empty() && !p.assume.is_empty() && k < steps {
            stopped = Some((t, "the assumptions hold in no state the run reaches: nothing proven from here".into()));
            break;
        }
        if k == steps {
            pieces = next;
            break;
        }
        // the pieces with the same discrete values joined
        let mut groups: HashMap<(Vec<Tri>, Vec<Mon>), Piece> = HashMap::new();
        let mut order = vec![];
        for pc in next {
            let key = pc.key();
            match groups.get_mut(&key) {
                Some(g) => {
                    *g = join_pieces(g, &pc, cx.syms);
                }
                None => {
                    order.push(key.clone());
                    groups.insert(key, pc);
                }
            }
        }
        pieces = order.into_iter().map(|k| groups.remove(&k).unwrap()).collect();
        for pc in pieces.iter_mut() {
            condense(pc, opt.symbols, cx.syms);
        }
        most = most.max(pieces.len());
        if opt.trace {
            let r: Vec<String> = pieces.iter().map(|pc| pc.x.iter().map(|a| format!("[{:.6e}, {:.6e}]", a.lo(), a.hi())).collect::<Vec<_>>().join(" ")).collect();
            eprintln!("t={t} pieces={} syms={} {}", pieces.len(), cx.syms.next, r.join(" | "));
        }
        if pieces.len() > opt.max_pieces {
            stopped = Some((t, format!("{} combinations of discrete values", pieces.len())));
            break;
        }
        if pieces.iter().any(|pc| pc.x.iter().any(|a| !a.finite())) {
            stopped = Some((t, "the enclosure diverges".into()));
            break;
        }
    }
    let verdicts: Vec<Verdict> = p
        .reqs
        .iter()
        .zip(&status)
        .map(|(r, s)| match (&s.violated, &s.first, &stopped) {
            (Some((at, d)), ..) => Verdict { name: r.name().to_string(), proven: false, between: None, violated: true, at: Some(*at), detail: d.clone() },
            (None, Some((at, d)), _) => Verdict { name: r.name().to_string(), proven: false, between: None, violated: false, at: Some(*at), detail: d.clone() },
            (None, None, Some((at, why))) => Verdict { name: r.name().to_string(), proven: false, between: None, violated: false, at: Some(*at), detail: format!("the enclosure stopped: {why}") },
            (None, None, None) => Verdict { name: r.name().to_string(), proven: true, between: (by_flow && matches!(r, Req::InRange { .. })).then_some(s.between), violated: false, at: None, detail: String::new() },
        })
        .collect();
    let states = m
        .states
        .iter()
        .enumerate()
        .map(|(i, (x, _))| {
            let lo = pieces.iter().map(|pc| pc.x[i].lo()).fold(f64::INFINITY, f64::min);
            let hi = pieces.iter().map(|pc| pc.x[i].hi()).fold(f64::NEG_INFINITY, f64::max);
            (m.vars[*x as usize].name.clone(), lo, hi)
        })
        .collect();
    let end = end.filter(|_| stopped.is_none());
    Report { verdicts, flow: None, steps: done_steps, most_pieces: most, stopped, states, end }
}

fn end_of(m: &Model, p: &Problem, pieces: &[Piece], t: f64) -> End {
    let range = |f: &dyn Fn(&Piece) -> (f64, f64)| pieces.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |a, b| (a.0.min(b.0), a.1.max(b.1)));
    let mut ranges: Vec<(u32, f64, f64)> = m.states.iter().enumerate().map(|(j, (x, _))| (*x, range(&|pc| (pc.x[j].lo(), pc.x[j].hi())))).map(|(x, r)| (x, r.0, r.1)).collect();
    ranges.extend(m.pre.iter().enumerate().map(|(j, (pv, _))| {
        let r = range(&|pc| match &pc.pre[j] {
            Val::B(Tri::T) => (1.0, 1.0),
            Val::B(Tri::F) => (0.0, 0.0),
            Val::B(Tri::U) => (0.0, 1.0),
            Val::A(a) => (a.lo(), a.hi()),
        });
        (*pv, r.0, r.1)
    }));
    // (one piece's own state, its middle: a state of the run's set, not the middles of them all, which may be none)
    let mut point = pieces.first().map_or_else(|| p.start.clone(), |pc| pc.guess.clone());
    if let Some(pc) = pieces.first() {
        // (its middle within its bounds: a form's centre may lie outside what its bounds keep)
        let mid = |a: &Aff| a.c.clamp(a.lo(), a.hi());
        for (j, (x, _)) in m.states.iter().enumerate() {
            point[*x as usize] = mid(&pc.x[j]);
        }
        for (j, (pv, _)) in m.pre.iter().enumerate() {
            point[*pv as usize] = match &pc.pre[j] {
                Val::B(b) => (*b == Tri::T) as u8 as f64,
                Val::A(a) => mid(a),
            };
        }
    }
    point[m.time as usize] = t;
    // (a Settles risen and not settled yet too: its time to settle runs past the end)
    let waits = pieces.iter().any(|pc| p.reqs.iter().zip(&pc.mon).any(|(r, mo)| match r {
        Req::Within { .. } => mo.1.is_some(),
        Req::Settles { .. } => mo.1.is_some_and(|k| k != SETTLED),
        _ => false,
    }));
    let high = p.reqs.iter().enumerate().map(|(i, r)| matches!(r, Req::Within { .. }) && pieces.iter().all(|pc| pc.mon.get(i).is_some_and(|mo| mo.0))).collect();
    End { ranges, point, waits, high }
}

enum Outcome {
    Next(Vec<Piece>),
    /// where to split (the comparison it is the difference of, where it is one), and the undecided
    /// Booleans the instant read in a branch
    Split(Option<Cut>, Vec<u32>),
}

/// The piece where d > 0 and where d ≤ 0: the range of d's heaviest symbol (of the piece's) narrowed
/// to what each allows, the rest of d at its bounds (every state on a side stays in that side's piece).
/// None where the cut would not narrow either side.
fn cut(pc: &Piece, d: &Aff) -> Option<(Option<Piece>, Option<Piece>)> {
    let mut own = std::collections::HashSet::new();
    for f in pc.forms() {
        for (s, _) in &f.t {
            own.insert(*s);
        }
    }
    let &(j, dj) = d.t.iter().filter(|(s, _)| own.contains(s)).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    // d = dj·εj + rest, rest in [rl, rh]
    let rest = Aff { c: d.c, t: d.t.iter().filter(|p| p.0 != j).copied().collect(), e: d.e, b: (f64::NEG_INFINITY, f64::INFINITY) };
    let (rl, rh) = (rest.lo(), rest.hi());
    if !(rl.is_finite() && rh.is_finite()) || dj == 0.0 {
        return None;
    }
    // d > 0 ⇒ dj·εj > -rh; d ≤ 0 ⇒ dj·εj ≤ -rl (with outward slack)
    let slack = 1e-12;
    let (a, b) = (-rh / dj, -rl / dj);
    let (pos, neg) = if dj > 0.0 { ((a - slack, 1.0), (-1.0, b + slack)) } else { ((-1.0, a + slack), (b - slack, 1.0)) };
    let narrow = |r: (f64, f64)| -> Option<Option<Piece>> {
        let (lo, hi) = (r.0.max(-1.0), r.1.min(1.0));
        if lo > hi {
            return Some(None);
        }
        if lo <= -1.0 && hi >= 1.0 {
            return None;
        }
        Some(Some(pc.substitute(j, 0.5 * (lo + hi), 0.5 * (hi - lo))))
    };
    match (narrow(pos), narrow(neg)) {
        (Some(p), Some(n)) => Some((p, n)),
        (Some(p), None) => Some((p, Some(pc.clone()))),
        (None, Some(n)) => Some((Some(pc.clone()), n)),
        (None, None) => None,
    }
}

fn split_symbol(pc: &Piece, culprit: Option<&Aff>) -> Option<u32> {
    let mut weight: HashMap<u32, f64> = HashMap::new();
    for a in pc.forms() {
        for (s, c) in &a.t {
            *weight.entry(*s).or_default() += c.abs();
        }
    }
    match culprit {
        Some(d) => d.t.iter().filter(|(s, _)| weight.contains_key(s)).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).map(|x| x.0),
        None => weight.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0),
    }
}

struct Ctx<'a, 'b> {
    /// over the plant's flow between the samples, else Euler's step
    by_flow: bool,
    /// (the first step whose flow was not enclosed: the run given up; the substeps that last enclosed one)
    fl: &'a mut (Option<(f64, String)>, usize),
    p: &'a Problem<'b>,
    opt: &'a Options,
    defs: &'a HashMap<u32, N>,
    sw: &'a Switching,
    syms: &'a mut Syms,
    w: &'a mut Work,
    status: &'a mut [Status],
    /// an assumption left undecided on a piece kept whole: states outside the claim may go on in it, no
    /// later violation definite
    // ponytail: one flag for the whole run, every piece's later violations not definite; a flag per piece
    // carried to its successors if that costs a verdict
    doubt: bool,
}

/// A culprit at the instant: its comparison decided there by a cut.
fn at_instant(c: Option<(Aff, Option<N>)>) -> Option<Cut> {
    c.map(|(d, n)| (d, n.map(|n| (n, None))))
}

/// A piece's instant and its next pieces: split where the instant cannot decide, the halves' next
/// pieces put together again by undoing the split where their discrete values agree.
fn explore(cx: &mut Ctx, pc: Piece, combo: usize, t: f64, last: bool, inputs: &[Aff], depth: usize, forced: &[(u32, Tri)], rels: &[Decided]) -> Result<Vec<Piece>, String> {
    // (the run given up: its flow not enclosed at a step)
    if pc.empty() || cx.fl.0.is_some() {
        return Ok(vec![]);
    }
    let may = depth < cx.opt.max_split;
    let (culprit, booleans) = match instant(cx, &pc, combo, t, last, may, inputs, forced, rels) {
        Ok(Outcome::Next(ps)) => return Ok(ps),
        Ok(Outcome::Split(c, b)) => (Ok(c), b),
        Err((e, b)) => (Err(e), b),
    };
    if may {
        if let Some(ps) = divide(cx, &pc, culprit.as_ref().ok().cloned().flatten(), combo, t, last, inputs, depth, forced, rels)? {
            return Ok(ps);
        }
    }
    // a Boolean the set straddles (a port's liquid above or below it): each of its values on its own
    if let Some(&v) = booleans.iter().find(|v| !forced.iter().any(|f| f.0 == **v)) {
        if forced.len() < 4 {
            let mut out = vec![];
            for b in [Tri::T, Tri::F] {
                let mut f = forced.to_vec();
                f.push((v, b));
                out.extend(explore(cx, pc.clone(), combo, t, last, inputs, depth, &f, rels)?);
            }
            return Ok(out);
        }
    }
    if let Err(e) = culprit {
        return Err(e);
    }
    // the instant's undecided values taken as they are; a cut the step asks for still made where one
    // can be, else the step enclosed over all of it
    let tail = match instant(cx, &pc, combo, t, true, may, inputs, forced, rels) {
        Ok(o) => o,
        // (the step not enclosed over the piece: over its halves)
        Err((e, _)) => {
            if may {
                if let Some(ps) = divide(cx, &pc, None, combo, t, last, inputs, depth, forced, rels)? {
                    return Ok(ps);
                }
            }
            return Err(e);
        }
    };
    match tail {
        Outcome::Next(ps) => Ok(ps),
        Outcome::Split(c, _) => match divide(cx, &pc, c, combo, t, last, inputs, depth, forced, rels)? {
            Some(ps) => Ok(ps),
            None => match instant(cx, &pc, combo, t, true, false, inputs, forced, rels).map_err(|e| e.0)? {
                Outcome::Next(ps) => Ok(ps),
                Outcome::Split(..) => unreachable!(),
            },
        },
    }
}

/// The piece split where the culprit tells (cut where it changes, its comparison decided on each
/// side), else halved along its heaviest symbol; each part's next pieces. None where neither can be.
fn divide(cx: &mut Ctx, pc: &Piece, c: Option<Cut>, combo: usize, t: f64, last: bool, inputs: &[Aff], depth: usize, forced: &[(u32, Tri)], rels: &[Decided]) -> Result<Option<Vec<Piece>>, String> {
    if let Some((d, rel)) = c.as_ref() {
        if let Some((pos, neg)) = cut(pc, d) {
            let sides = match rel.as_ref().map(|r| cx.p.m.node(r.0)) {
                Some(Node::Bin(Bin::Gt | Bin::Ge, ..)) => Some((true, false)),
                Some(Node::Bin(Bin::Lt | Bin::Le, ..)) => Some((false, true)),
                _ => None,
            };
            // (a cut that decides its comparison: not counted, each one decided at most once, a few dozen
            // at most; a sliver a rounding leaves beside a switch costs one)
            let deeper = if sides.is_some() && rels.len() < 4 * cx.opt.max_split { depth } else { depth + 1 };
            let mut out = vec![];
            for (side, on) in [(pos, sides.map(|s| s.0)), (neg, sides.map(|s| s.1))] {
                if let Some(side) = side {
                    let mut r = rels.to_vec();
                    r.extend(rel.clone().zip(on).map(|((n, end), v)| (n, v, end)));
                    out.extend(explore(cx, side, combo, t, last, inputs, deeper, forced, &r)?);
                }
            }
            return Ok(Some(out));
        }
    }
    if let Some(s) = split_symbol(pc, c.as_ref().map(|c| &c.0)) {
        let a = explore(cx, pc.substitute(s, -0.5, 0.5), combo, t, last, inputs, depth + 1, forced, rels)?;
        let b = explore(cx, pc.substitute(s, 0.5, 0.5), combo, t, last, inputs, depth + 1, forced, rels)?;
        return Ok(Some(rejoin(a, b, s)));
    }
    Ok(None)
}

/// The two halves' next pieces: those with the same discrete values as one, the split undone.
fn rejoin(a: Vec<Piece>, mut b: Vec<Piece>, s: u32) -> Vec<Piece> {
    let mut out = vec![];
    for pa in a {
        match b.iter().position(|pb| pb.key() == pa.key()) {
            Some(j) => {
                let pb = b.remove(j);
                let un = |x: &Aff, y: &Aff| unsplit(x, y, s);
                out.push(Piece {
                    x: pa.x.iter().zip(&pb.x).map(|(x, y)| un(x, y)).collect(),
                    pre: pa.pre.iter().zip(&pb.pre).map(|(x, y)| match (x, y) {
                        (Val::A(x), Val::A(y)) => Val::A(un(x, y)),
                        _ => x.clone(),
                    }).collect(),
                    fixed: pa.fixed.iter().zip(&pb.fixed).map(|(x, y)| un(x, y)).collect(),
                    guess: pa.guess,
                    mon: pa.mon,
                });
            }
            None => out.push(pa),
        }
    }
    out.extend(b);
    out
}

/// x over s's lower half (s = -½ + ½s'), y over its upper half: one form over all of s. Each is linear
/// in s on its half; the line through both is off by the change of slope and the jump between them.
pub fn unsplit(x: &Aff, y: &Aff, s: u32) -> Aff {
    let coef = |a: &Aff| a.t.iter().find(|p| p.0 == s).map(|p| p.1).unwrap_or(0.0);
    let (a1, b1) = (coef(x), coef(y));
    let (l, r) = (x.c + a1, y.c - b1);
    let mut t: Vec<(u32, f64)> = vec![];
    let mut extra = 0.0;
    let (mut i, mut j) = (0, 0);
    while i < x.t.len() || j < y.t.len() {
        let (p, q) = (x.t.get(i).copied(), y.t.get(j).copied());
        let (id, u, v) = match (p, q) {
            (Some(p), Some(q)) if p.0 == q.0 => {
                i += 1;
                j += 1;
                (p.0, p.1, q.1)
            }
            (Some(p), Some(q)) if p.0 < q.0 => {
                i += 1;
                (p.0, p.1, 0.0)
            }
            (Some(p), None) => {
                i += 1;
                (p.0, p.1, 0.0)
            }
            (_, Some(q)) => {
                j += 1;
                (q.0, 0.0, q.1)
            }
            (None, None) => unreachable!(),
        };
        if id == s {
            t.push((s, a1 + b1));
        } else {
            t.push((id, 0.5 * (u + v)));
            extra += 0.5 * (u - v).abs();
        }
    }
    t.retain(|p| p.1 != 0.0);
    let e = x.e.max(y.e) + 0.5 * (l - r).abs() + (a1 - b1).abs() + extra;
    let mag = l.abs() + r.abs() + t.iter().map(|p| p.1.abs()).sum::<f64>() + e;
    Aff { c: 0.5 * (l + r), t, e: e * (1.0 + 1e-12) + 1e-15 * mag + f64::MIN_POSITIVE, b: (x.lo().min(y.lo()), x.hi().max(y.hi())) }
}

fn instant(cx: &mut Ctx, pc: &Piece, combo: usize, t: f64, last_try: bool, may_split: bool, inputs: &[Aff], forced: &[(u32, Tri)], rels: &[Decided]) -> Result<Outcome, (String, Vec<u32>)> {
    let (p, opt, defs, sw) = (cx.p, cx.opt, cx.defs, cx.sw);
    let (syms, w) = (&mut *cx.syms, &mut *cx.w);
    let status = &mut *cx.status;
    let doubt = &mut cx.doubt;
    let m = p.m;
    w.force = rels.iter().filter(|r| r.2.is_none()).map(|r| (r.0, r.1)).collect();
    let mut vals: Vec<Val> = Vec::with_capacity(m.vars.len());
    for (i, v) in m.vars.iter().enumerate() {
        vals.push(match v.kind {
            Kind::Time => Val::A(Aff::konst(t)),
            Kind::Input if m.free_values.iter().any(|f| f.0 as usize == i) => if v.boolean { Val::B(Tri::U) } else { Val::A(Aff::top()) },
            Kind::Input => {
                if let Some(b) = p.free.iter().position(|x| *x as usize == i) {
                    Val::B(if combo >> b & 1 == 1 { Tri::T } else { Tri::F })
                } else if let Some(j) = p.constant.iter().position(|r| r.0 as usize == i) {
                    Val::A(pc.fixed[j].clone())
                } else if let Some(j) = p.ranges.iter().position(|r| r.0 as usize == i) {
                    Val::A(inputs[j].clone())
                } else if v.boolean {
                    Val::B(if p.start[i] != 0.0 { Tri::T } else { Tri::F })
                } else {
                    Val::A(Aff::konst(p.start[i]))
                }
            }
            _ => Val::B(Tri::F),
        });
    }
    for (j, (x, _)) in m.states.iter().enumerate() {
        vals[*x as usize] = Val::A(pc.x[j].clone());
    }
    for (j, (pv, _)) in m.pre.iter().enumerate() {
        vals[*pv as usize] = pc.pre[j].clone();
    }
    let mut guess = pc.guess.clone();
    let forced: Vec<(u32, Val)> = forced.iter().map(|(v, b)| (*v, Val::B(*b))).collect();
    let res = enclose::instant(m, p.tape, &mut vals, &mut guess, syms, w, &forced);
    // the undecided Booleans branches read
    let booleans = |issues: &[N], vals: &[Val]| -> Vec<u32> {
        let mut out = vec![];
        for d in issues {
            if let crate::model::Node::Var(v) = m.node(*d) {
                if m.vars[v as usize].boolean && vals[v as usize] == Val::B(Tri::U) && !out.contains(&v) {
                    out.push(v);
                }
            }
        }
        out
    };
    let issues = match res {
        Ok(i) => i,
        Err((e, issues)) => {
            // a loop not enclosed: split along its undecided mode where it has one
            // (its values only partly found: an assumption read from them could drop states inside the claim,
            // so a piece outside one but not enclosed stops the proof, the sound way, rather than go)
            let b = booleans(&issues, &vals);
            if !last_try {
                if let Some(c) = issues.iter().rev().find_map(|d| at_instant(enclose::culprit(m, *d, &w.nv, defs))) {
                    return Ok(Outcome::Split(Some(c), b));
                }
            }
            return Err((e, b));
        }
    };
    let bools = booleans(&issues, &vals);
    // (outside an assumption at this instant: no run the requirements are claimed for from here, the piece
    // gone once a Within's deadline missed before it is told, its own requirements not judged, nothing of
    // it split nor stepped)
    let outside = p.assume.iter().any(|&c| vals[c as usize].tri() == Tri::F);
    // what this instant leaves undecided: a loop's mode, a discrete value the next instant reads
    if !last_try && !outside {
        let mut nodes: Vec<N> = issues.clone();
        for (_, src) in &m.pre {
            if vals[*src as usize] == Val::B(Tri::U) {
                nodes.extend(defs.get(src).copied());
            }
        }
        // (an assumption undecided: told apart, the piece where it fails dropped)
        for &c in &p.assume {
            if vals[c as usize].tri() == Tri::U {
                nodes.extend(defs.get(&c).copied());
            }
        }
        // a monitor's Trigger (its next rise reads it), a Within's Response while it waits or may
        for (ri, r) in p.reqs.iter().enumerate() {
            let (was, since) = pc.mon[ri];
            let (trigger, response) = match r {
                Req::Within { trigger, response, .. } => (*trigger, Some(*response)),
                Req::Settles { trigger, .. } => (*trigger, None),
                _ => continue,
            };
            let tr = vals[trigger as usize].tri();
            if tr == Tri::U {
                nodes.extend(defs.get(&trigger).copied());
            }
            if let Some(rs) = response {
                if vals[rs as usize].tri() == Tri::U && (since.is_some() || !was && tr != Tri::F) {
                    nodes.extend(defs.get(&rs).copied());
                }
            }
        }
        if !nodes.is_empty() {
            // of their comparisons, the one the piece's own symbols decide most
            let own = pc.symbols();
            let best = nodes
                .iter()
                .filter_map(|d| at_instant(enclose::culprit(m, *d, &w.nv, defs)))
                .map(|c| {
                    let a = &c.0;
                    let dom = a.t.iter().filter(|p| own.contains(&p.0)).map(|p| p.1.abs()).fold(0.0, f64::max);
                    (dom / (a.rad() + 1e-300), c)
                })
                .max_by(|x, y| x.0.total_cmp(&y.0))
                .map(|x| x.1);
            return Ok(Outcome::Split(best, bools));
        }
    }
    // (an assumption undecided on this piece, kept whole if the instant goes on to its successors)
    let unsure = p.assume.iter().any(|&c| vals[c as usize].tri() == Tri::U);
    // the requirements at this instant
    let mut undecided = None;
    let mut verdicts: Vec<Option<(f64, String)>> = vec![None; p.reqs.len()];
    let mut definite = vec![false; p.reqs.len()];
    // each monitor's next states (one each where its Booleans are decided)
    let mut mons: Vec<Vec<Mon>> = pc.mon.iter().map(|m| vec![*m]).collect();
    let k = ((t - opt.t0) / opt.h).round() as u32;
    for (ri, r) in p.reqs.iter().enumerate() {
        if outside && !matches!(r, Req::Within { .. }) {
            continue;
        }
        let (from, active) = match r {
            Req::InRange { from, active, .. } | Req::Always { from, active, .. } => (*from, *active),
            Req::Within { trigger, response, time, .. } => {
                let next = within(pc.mon[ri], vals[*trigger as usize].tri(), vals[*response as usize].tri(), k, t, opt.t0, opt.h, *time);
                // (outside an assumption: only a deadline missed before this instant, inside the claim)
                let missed: Vec<_> = next.iter().filter_map(|n| n.1).filter(|m| !outside || m.1 < t - 1e-9 * t.abs().max(1.0)).collect();
                definite[ri] = missed.len() == next.len();
                if let Some((rose, due)) = missed.first() {
                    let how = if definite[ri] { "no" } else { "not certain a" };
                    verdicts[ri] = Some((*due, format!("{how} {} within {} s of the {} at {} s", m.vars[*response as usize].name, time, m.vars[*trigger as usize].name, rose)));
                }
                mons[ri] = next.into_iter().map(|n| n.0).collect();
                continue;
            }
            Req::Settles { trigger, u, reference, tol, time, .. } => {
                let next = settles(pc.mon[ri], vals[*trigger as usize].tri(), k, t, opt.t0, opt.h, *time);
                if next.iter().any(|n| n.1) {
                    let d = Aff::lin(1.0, &vals[*u as usize].aff(), -1.0, &vals[*reference as usize].aff(), 0.0);
                    definite[ri] = next.iter().all(|n| n.1) && (d.hi() < -tol || d.lo() > *tol);
                    if d.lo() < -tol || d.hi() > *tol {
                        if undecided.is_none() && (d.hi() > *tol && d.lo() <= *tol || d.lo() < -tol && d.hi() >= -tol) {
                            undecided = Some((if d.hi() > *tol { d.shift(-tol) } else { d.shift(*tol) }, None));
                        }
                        verdicts[ri] = Some((t, format!("{} - {} in [{:.6}, {:.6}] at {} s, settled (Tolerance {})", m.vars[*u as usize].name, m.vars[*reference as usize].name, d.lo(), d.hi(), t, tol)));
                    }
                }
                mons[ri] = next.into_iter().map(|n| n.0).collect();
                continue;
            }
        };
        // (as a run judges it: From reached within rounding, 3 steps of 0.3 s at 0.9 s)
        if t < from - 1e-9 * from.abs().max(1.0) {
            continue;
        }
        let act = active.map(|a| vals[a as usize].tri()).unwrap_or(Tri::T);
        if act == Tri::F {
            continue;
        }
        match r {
            Req::InRange { u, min, max, .. } => {
                let a = vals[*u as usize].aff();
                definite[ri] = act == Tri::T && (a.hi() < *min || a.lo() > *max);
                if a.lo() < *min || a.hi() > *max {
                    if undecided.is_none() && (a.hi() > *max && a.lo() <= *max || a.lo() < *min && a.hi() >= *min) {
                        undecided = Some((if a.hi() > *max { a.shift(-max) } else { a.shift(-min) }, None));
                    }
                    // (a bound at Modelica's inf, ±1e60 or beyond: none)
                    let bounds = match (min.abs() < 1e60, max.abs() < 1e60) {
                        (true, true) => format!("from {min} to {max}"),
                        (false, true) => format!("at most {max}"),
                        _ => format!("at least {min}"),
                    };
                    verdicts[ri] = Some((t, format!("{} in [{:.6}, {:.6}] at {} s ({bounds})", m.vars[*u as usize].name, a.lo(), a.hi(), t)));
                }
            }
            Req::Always { cond, .. } => {
                let c = vals[*cond as usize].tri();
                definite[ri] = act == Tri::T && c == Tri::F;
                if c != Tri::T {
                    if c == Tri::U && undecided.is_none() {
                        undecided = defs.get(cond).and_then(|d| at_instant(enclose::culprit(m, *d, &w.nv, defs)));
                    }
                    verdicts[ri] = Some((t, format!("{} {} at {} s", m.vars[*cond as usize].name, if c == Tri::U { "undecided" } else { "false" }, t)));
                }
            }
            Req::Within { .. } | Req::Settles { .. } => unreachable!(),
        }
    }
    if !last_try && undecided.is_some() {
        return Ok(Outcome::Split(undecided, bools));
    }
    // (a violation definite only where every assumption surely holds: a piece undecided on one may hold
    // only states outside the claim)
    if *doubt || unsure {
        definite.iter_mut().for_each(|d| *d = false);
    }
    // (a piece outside the claim: not stepped, its verdicts recorded now, only a deadline missed before it;
    // one inside: recorded once its step is taken, a piece split there recording nothing)
    // the next states: explicit Euler, stopped where it crosses a switch of the derivatives (after
    // the last instant: none needed)
    let (fin, none) = (t >= opt.t1 - 0.5 * opt.h, Switching::NONE);
    let x = if outside {
        None
    } else {
        match located(m, p.tape, if fin { &none } else { sw }, syms, w, &vals, &pc.x, t, opt.h, &guess, may_split, rels) {
            Ok(x) => x,
            Err(Located::Split(c)) => return Ok(Outcome::Split(Some(c), bools)),
            Err(Located::Stop(e, issues, end)) => {
                // (cut along what it left undecided: at the step's end, decided there)
                if may_split {
                    if let Some(c) = issues.iter().rev().find_map(|d| enclose::culprit(m, *d, &w.nv, defs)) {
                        return Ok(Outcome::Split(Some((c.0, c.1.zip(end).map(|(n, p)| (n, Some(p))))), vec![]));
                    }
                }
                return Err((e, vec![]));
            }
        }
    };
    for (ri, v) in verdicts.into_iter().enumerate() {
        if outside && v.is_none() {
            continue;
        }
        let st = &mut status[ri];
        if st.step != t {
            (st.step, st.all_out, st.any) = (t, true, false);
        }
        st.any = true;
        st.all_out &= definite[ri];
        if let Some(d) = &v {
            if definite[ri] {
                st.out = d.clone();
            }
        }
        if let (Some(d), None) = (v, &st.first) {
            st.first = Some(d);
        }
    }
    // (gone before its step is taken: no stop nor split for states the assumptions rule out)
    if outside {
        return Ok(Outcome::Next(vec![]));
    }
    // the next instant's pieces: the states, pre values (an undecided Boolean: both)
    // (no state goes on from here: each is in another piece)
    let Some(x) = x else { return Ok(Outcome::Next(vec![])) };
    // (the plant's flow between the samples: the step's states and its error against the flow)
    let x = if fin || !cx.by_flow {
        x
    } else {
        match flow(m, p.tape, syms, w, &vals, &pc.x, &guess, opt.h, &p.reqs, t, status, &mut cx.fl.1) {
            Ok(x) => x,
            // (no enclosure of the flow: this run given up, Euler's step instead; no split)
            Err(e) => {
                cx.fl.0.get_or_insert((t, e));
                return Ok(Outcome::Next(vec![]));
            }
        }
    };
    let mut out = vec![Piece { x, pre: vec![], fixed: pc.fixed.clone(), guess, mon: vec![] }];
    // (a monitor its Booleans left open: each of its next states)
    for ms in mons {
        let mut more = vec![];
        for pc in out.iter_mut() {
            for m in &ms[1..] {
                let mut other = pc.clone();
                other.mon.push(*m);
                more.push(other);
            }
            pc.mon.push(ms[0]);
        }
        out.extend(more);
    }
    for (_, src) in &m.pre {
        let v = vals[*src as usize].clone();
        let mut more = vec![];
        for pc in out.iter_mut() {
            if v == Val::B(Tri::U) {
                let mut other = pc.clone();
                other.pre.push(Val::B(Tri::F));
                more.push(other);
                pc.pre.push(Val::B(Tri::T));
            } else {
                pc.pre.push(if let Val::A(a) = &v { Val::A(a.clone()) } else { v.clone() });
            }
        }
        out.extend(more);
    }
    *doubt |= unsure;
    Ok(Outcome::Next(out))
}

/// The plant's flow over a step from the piece's states `x0` (the instant's values `vals`), in substeps:
/// X̃ = x0 + D, the piece's own affine forms and a displacement D of hk times the derivatives' range over
/// X̃, new symbols (grown until X̃ holds the flow: the derivatives' range over it inside the one D was made
/// of), the discrete values held at the instant's. Along the flow the derivatives are values of f̃,
/// their enclosure over X̃, affine in x0's symbols and D's: x(hk) = x0 + hk times f̃ at the mean of
/// x(s) - x0 over the substep, which lies in hk/2 times their range (half of D). An InRange's U over X̃
/// outside its bounds: not inside between the samples (`status`). Err where no X̃ is found.
#[allow(clippy::too_many_arguments)]
fn flow(m: &Model, tape: &Tape, syms: &mut Syms, w: &mut Work, vals: &[Val], x0: &[Aff], guess: &[f64], h: f64, reqs: &[Req], t: f64, status: &mut [Status], last_k: &mut usize) -> Result<Vec<Aff>, String> {
    let held: std::collections::HashSet<u32> = m.pre.iter().map(|p| p.1).collect();
    let forced: Vec<(u32, Val)> = (0..m.vars.len())
        .filter(|&i| m.vars[i].kind == Kind::Unknown && (m.vars[i].boolean || m.vars[i].integer || held.contains(&(i as u32))))
        .map(|i| (i as u32, vals[i].clone()))
        .collect();
    let range = |v: &Val| match v {
        Val::A(a) => (a.lo(), a.hi()),
        Val::B(_) => (0.0, 0.0),
    };
    let saved = std::mem::take(&mut w.force);
    let mut why = String::from("its derivatives grow over the box they reach");
    // (one substep of `hk` from `x`: its end, the derivatives' range over its X̃, and X̃'s values; none
    // where no X̃ is found; `f` where to start the derivatives' range)
    let widen = |(lo, hi): (f64, f64)| (lo - 0.1 * (hi - lo).abs() - 0.01 * lo.abs() - 1e-12, hi + 0.1 * (hi - lo).abs() + 0.01 * hi.abs() + 1e-12);
    let sub = |x: &[Aff], hk: f64, f: Vec<(f64, f64)>, syms: &mut Syms, w: &mut Work, why: &mut String| -> Option<(Vec<Aff>, Vec<(f64, f64)>, Vec<Val>)> {
        let mut fw: Vec<(f64, f64)> = f.into_iter().map(widen).collect();
        // (a chain of states, each driven by the one before it: the range one link further each time)
        for _ in 0..m.states.len() + 4 {
            let mut v = vals.to_vec();
            // (each state's displacement D: its symbol, center and radius)
            let mut ds = vec![];
            for (j, (xs, _)) in m.states.iter().enumerate() {
                let (lo, hi) = (hk * fw[j].0.min(0.0), hk * fw[j].1.max(0.0));
                let d = (syms.fresh(), 0.5 * (lo + hi), 0.5 * (hi - lo));
                v[*xs as usize] = Val::A(Aff::lin(1.0, &x[j], 1.0, &Aff::sym(d.1, d.0, d.2), 0.0));
                ds.push(d);
            }
            let mut g = guess.to_vec();
            if let Err((e, _)) = enclose::instant(m, tape, &mut v, &mut g, syms, w, &forced) {
                *why = e;
                return None;
            }
            let f2: Vec<(f64, f64)> = m.states.iter().map(|(_, d)| range(&v[*d as usize])).collect();
            let inside = |j: usize| f2[j].0 >= fw[j].0 && f2[j].1 <= fw[j].1;
            if (0..fw.len()).all(inside) {
                // x(hk) - x0 is hk times f's mean along the flow, f̃ at the displacements' mean over the
                // substep (f̃ affine in them): x(s) - x0 in s f2, so the mean in hk/2 f2, half of D
                let mean: Vec<(u32, f64, f64)> = ds
                    .iter()
                    .zip(&f2)
                    .filter(|((_, _, r), _)| *r > 0.0)
                    .map(|((s, c, r), f)| {
                        // (rounding: the mean's range a little wider)
                        let (a, b) = ((0.5 * hk * f.0).next_down(), (0.5 * hk * f.1).next_up());
                        let al = (0.5 * (a + b) - c) / r;
                        (*s, al, 0.5 * (b - a) / r * (1.0 + 1e-12) + al.abs() * 1e-12)
                    })
                    .collect();
                let end = m
                    .states
                    .iter()
                    .zip(x)
                    .map(|((_, d), x)| {
                        let mut fd = v[*d as usize].aff();
                        for (s, k) in fd.t.iter_mut() {
                            if let Some((_, al, be)) = mean.iter().find(|q| q.0 == *s) {
                                fd.e += 4.0 * f64::EPSILON * ((*k * al).abs() + (*k * be).abs() + fd.c.abs());
                                fd.c += *k * al;
                                *k *= be;
                            }
                        }
                        if fd.is_const() && fd.c == 0.0 { x.clone() } else { Aff::lin(1.0, x, hk, &fd, 0.0) }
                    })
                    .collect();
                return Some((end, f2, v));
            }
            // (only those outside grown: one inside kept, so that what it drives can catch up with it)
            fw = (0..fw.len()).map(|j| if inside(j) { fw[j] } else { widen((f2[j].0.min(fw[j].0), f2[j].1.max(fw[j].1))) }).collect();
        }
        None
    };
    // (substeps where one step is too long for the flow's enclosure, its derivatives' change over it
    // as large as they are: a drive of time constant 0.5 s at an Interval of 0.5 s)
    let f0: Vec<(f64, f64)> = m.states.iter().map(|(_, d)| range(&vals[*d as usize])).collect();
    let mut out = None;
    // (four at least: the enclosure's own error over a step goes as h²/k, and a level near a port's
    // height or a monitor's threshold is decided sooner)
    'k: for k in [4usize, 8, 16].into_iter().filter(|k| *k >= *last_k) {
        let hk = h / k as f64;
        let (mut x, mut f) = (x0.to_vec(), f0.clone());
        let mut outside = vec![false; reqs.len()];
        for _ in 0..k {
            let Some((end, f2, v)) = sub(&x, hk, f.clone(), syms, w, &mut why) else { continue 'k };
            // (between the samples: an InRange's U over X̃)
            for (ri, r) in reqs.iter().enumerate() {
                if let Req::InRange { u, active, min, max, from, .. } = r {
                    let on = active.map_or(true, |a| vals[a as usize] != Val::B(Tri::F));
                    let (lo, hi) = range(&v[*u as usize]);
                    outside[ri] |= on && t >= *from && (lo < *min || hi > *max);
                }
            }
            (x, f) = (end, f2);
        }
        for (ri, o) in outside.into_iter().enumerate() {
            if o {
                status[ri].between = false;
            }
        }
        out = Some(x);
        *last_k = k;
        break;
    }
    // (none from the last one on: from four substeps again next time)
    if out.is_none() {
        *last_k = 4;
    }
    w.force = saved;
    out.ok_or_else(|| format!("the plant's flow over the step from {t} s not enclosed, in up to 16 substeps: {why}"))
}

/// The switches of the states' derivatives within a step: the comparisons that make events (not under
/// noEvent, not in a function) they read through continuous unknowns, not through a discrete value (one with a pre
/// value: held through the step); and the nodes their two sides need.
struct Switching {
    rels: Vec<N>,
    seg: Seg,
}

impl Switching {
    const NONE: Switching = Switching { rels: vec![], seg: Seg { nodes: vec![] } };
}

/// The comparisons that switch the states' derivatives within a step (a step stops at them).
pub fn switches(m: &Model, tape: &Tape) -> Vec<N> {
    switching(m, tape).rels
}

/// The switches of the derivatives within a step, for a point's steps.
pub struct Switches(Switching);

impl Switches {
    pub fn is_empty(&self) -> bool {
        self.0.rels.is_empty()
    }
}

pub fn switches_of(m: &Model, tape: &Tape) -> Switches {
    Switches(switching(m, tape))
}

/// A point's step as the induction takes it: explicit Euler, leg by leg; each switch of the derivatives
/// that crosses between a leg's ends at the share θ its two sides meet at, linear between them; at the
/// first θ those crossing there on their new sides, those crossed before on theirs, the next leg from
/// there (`vals` the instant's values, solved; the step's inputs and discrete values held), a state against a
/// number on the surface exactly. One whose sides a leg leaves as they were keeps its side (a drive resting
/// at its stop). Its states after the step;
/// none where an instant on the way is not solved or a dozen legs do not end it.
pub fn step_point(m: &Model, tape: &Tape, sw: &Switches, vals: &[f64], t: f64, h: f64) -> Option<Vec<f64>> {
    let rels = &sw.0.rels;
    let held: std::collections::HashSet<u32> = m.pre.iter().map(|p| p.1).collect();
    let diff = |nv: &[f64], r: N| match m.node(r) {
        Node::Bin(_, a, b) => nv[a.0 as usize] - nv[b.0 as usize],
        _ => 0.0,
    };
    let at = |x: &[f64], tm: f64, force: &[(N, bool)]| -> Option<(Vec<f64>, Vec<f64>)> {
        let mut v = vals.to_vec();
        for (j, (s, _)) in m.states.iter().enumerate() {
            v[*s as usize] = x[j];
        }
        v[m.time as usize] = tm;
        let nv = crate::point::solve_within(m, tape, &mut v, &held, force).ok()?;
        Some((v, nv))
    };
    let mut x: Vec<f64> = m.states.iter().map(|(s, _)| vals[*s as usize]).collect();
    let (mut tm, mut left) = (t, 1.0);
    let mut force: Vec<(N, bool)> = vec![];
    let (mut v, mut nv) = at(&x, t, &force)?;
    for _ in 0..12 {
        let f: Vec<f64> = m.states.iter().map(|(_, d)| v[*d as usize]).collect();
        let e: Vec<f64> = x.iter().zip(&f).map(|(x, f)| x + left * h * f).collect();
        let (_, ne) = at(&e, t + h, &[])?;
        // (each switch that crosses, its θ)
        let crossing: Vec<(usize, f64)> = rels
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                let (gk, ge) = (diff(&nv, *r), diff(&ne, *r));
                ((nv[r.0 as usize] != 0.0) != (ne[r.0 as usize] != 0.0) && gk != ge).then(|| (k, (gk / (gk - ge)).clamp(0.0, 1.0)))
            })
            .collect();
        let Some(theta) = crossing.iter().map(|c| c.1).min_by(f64::total_cmp) else {
            return Some(e);
        };
        let dt = theta * left * h;
        x = x.iter().zip(&f).map(|(x, f)| x + dt * f).collect();
        tm += dt;
        left *= 1.0 - theta;
        for (k, th) in &crossing {
            if *th <= theta {
                let r = rels[*k];
                force.retain(|c| c.0 != r);
                force.push((r, ne[r.0 as usize] != 0.0));
                snap(m, r, &mut x);
            }
        }
        (v, nv) = at(&x, tm, &force)?;
    }
    None
}

/// A state a leg stopped on a switch's surface at, the switch a state against a number (a drive at its end
/// stop, door <= 0): there exactly, θ chosen so, not a rounding off it that the next comparison takes for
/// the other side.
fn snap(m: &Model, r: N, x: &mut [f64]) {
    if let Node::Bin(_, a, b) = m.node(r) {
        for (s, c) in [(a, b), (b, a)] {
            if let (Node::Var(v), Node::Num(k)) = (m.node(s), m.node(c)) {
                if let Some(j) = m.states.iter().position(|st| st.0 == v) {
                    x[j] = k;
                }
            }
        }
    }
}

fn switching(m: &Model, tape: &Tape) -> Switching {
    let held: std::collections::HashSet<u32> = m.pre.iter().map(|p| p.1).collect();
    // each unknown's nodes: its assignment's value; a loop's unknowns, all of the loop's
    let mut src: HashMap<u32, Vec<N>> = HashMap::new();
    for st in &tape.steps {
        match st {
            TStep::Assign { var, value, .. } => {
                src.insert(*var, vec![*value]);
            }
            TStep::Loop(lp) => {
                let mut roots = lp.residuals.1.clone();
                roots.extend(lp.assigns.iter().map(|a| a.2));
                roots.extend(lp.checks.1.iter().map(|c| c.1));
                for v in lp.tears.iter().chain(&lp.modes).chain(lp.assigns.iter().map(|a| &a.1)) {
                    src.insert(*v, roots.clone());
                }
            }
        }
    }
    // (a comparison switches within a step only where a side of it changes in the step: a state, the
    // time, or an unknown not held that reads one; one of held discrete values, a count, inputs and
    // parameters only, keeps its side through the step)
    let mut memo: HashMap<N, bool> = HashMap::new();
    fn varies(n: N, m: &Model, held: &std::collections::HashSet<u32>, src: &HashMap<u32, Vec<N>>, memo: &mut HashMap<N, bool>) -> bool {
        if let Some(&v) = memo.get(&n) {
            return v;
        }
        memo.insert(n, false);
        let v = match m.node(n) {
            Node::Var(v) => match m.vars[v as usize].kind {
                Kind::State | Kind::Time => true,
                Kind::Unknown if !held.contains(&v) => src.get(&v).into_iter().flatten().any(|x| varies(*x, m, held, src, memo)),
                _ => false,
            },
            Node::Un(_, a) => varies(a, m, held, src, memo),
            Node::Bin(_, a, b) => varies(a, m, held, src, memo) || varies(b, m, held, src, memo),
            Node::Ite(c, a, b) => varies(c, m, held, src, memo) || varies(a, m, held, src, memo) || varies(b, m, held, src, memo),
            Node::Num(_) | Node::Bool(_) => false,
        };
        memo.insert(n, v);
        v
    }
    let mut seen = std::collections::HashSet::new();
    let mut vars = std::collections::HashSet::new();
    let mut stack: Vec<N> = m.states.iter().flat_map(|(_, d)| src.get(d).cloned().unwrap_or_default()).collect();
    let mut rels = vec![];
    while let Some(n) = stack.pop() {
        if !seen.insert(n) {
            continue;
        }
        match m.node(n) {
            Node::Var(v) => {
                if m.vars[v as usize].kind == Kind::Unknown && !held.contains(&v) && vars.insert(v) {
                    stack.extend(src.get(&v).into_iter().flatten().copied());
                }
            }
            Node::Un(_, a) => stack.push(a),
            Node::Bin(o, a, b) => {
                if matches!(o, Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge) && !m.smooth.contains(&n) && varies(n, m, &held, &src, &mut memo) {
                    rels.push(n);
                }
                stack.extend([a, b]);
            }
            Node::Ite(c, a, b) => stack.extend([c, a, b]),
            Node::Num(_) | Node::Bool(_) => {}
        }
    }
    rels.sort_by_key(|n| n.0);
    let mut need = std::collections::HashSet::new();
    let mut st = rels.clone();
    while let Some(n) = st.pop() {
        if need.insert(n) {
            match m.node(n) {
                Node::Un(_, a) => st.push(a),
                Node::Bin(_, a, b) => st.extend([a, b]),
                Node::Ite(c, a, b) => st.extend([c, a, b]),
                _ => {}
            }
        }
    }
    let mut nodes: Vec<N> = need.into_iter().collect();
    nodes.sort_by_key(|n| n.0);
    Switching { rels, seg: Seg { nodes } }
}

/// A difference to split a piece where it is 0, and the comparison it is of, at the instant (None) or
/// at the end of the way through the step that crossed these switches in this order (each side of the
/// cut takes it as decided there: a state on the cut itself, in both sides, enclosed in each)
type Cut = (Aff, Option<(N, Option<Vec<N>>)>);
/// A comparison a cut decided: its value, where (as a Cut's)
type Decided = (N, bool, Option<Vec<N>>);

enum Located {
    /// the set does not tell where (or whether) it crosses: split along this
    Split(Cut),
    /// an instant within the step not enclosed (its undecided values; the switches crossed before it,
    /// where it is a way's end)
    Stop(String, Vec<N>, Option<Vec<N>>),
}

/// The step from states x (the instant's values in vals): explicit Euler, stopped at the first switch
/// of the derivatives it crosses, where that relation's two sides, interpolated linearly between the
/// step's ends, meet; on from there with it on its new side, to the next switch it crosses within the
/// step, and so on (up to SWITCHES of them, the rest of the step after that enclosed over all of it).
/// The discrete values held through the step, its inputs too. Where the set does not tell and may not
/// be split: every such step's end, x + h·f with f over all of the step's states (θ·f₀ + (1-θ)·f₁,
/// both in it).
#[allow(clippy::too_many_arguments)]
fn located(m: &Model, tape: &Tape, sw: &Switching, syms: &mut Syms, w: &mut Work, vals: &[Val], x: &[Aff], t: f64, h: f64, guess: &[f64], may_split: bool, rels: &[Decided]) -> Result<Option<Vec<Aff>>, Located> {
    const SWITCHES: usize = 4;
    let f: Vec<Aff> = m.states.iter().map(|(_, d)| vals[*d as usize].aff()).collect();
    // (a state that does not move: as it was, exactly)
    let step = |x: &Aff, k: &Aff, f: &Aff| if f.is_const() && f.c == 0.0 { x.clone() } else { Aff::lin(1.0, x, 1.0, &k.mul(f), 0.0) };
    if sw.rels.is_empty() {
        return Ok(Some(x.iter().zip(&f).map(|(x, f)| step(x, &Aff::konst(h), f)).collect()));
    }
    let sides = |w: &Work| -> Vec<(Tri, Aff)> {
        sw.rels
            .iter()
            .map(|r| match m.node(*r) {
                Node::Bin(_, a, b) => (w.nv[r.0 as usize].tri(), w.nv[a.0 as usize].aff().sub(&w.nv[b.0 as usize].aff())),
                _ => unreachable!(),
            })
            .collect()
    };
    // (at its start, the comparisons a cut decided as it decided them)
    let now: Vec<(N, bool)> = rels.iter().filter(|r| r.2.is_none()).map(|r| (r.0, r.1)).collect();
    run_forced(m, &sw.seg, &mut w.nv, vals, &now);
    let at_k = sides(w);
    let held: Vec<(u32, Val)> = m.pre.iter().map(|(_, s)| (*s, vals[*s as usize].clone())).collect();
    // the instant at states xs, time tm, some relations on a given side
    let at = |w: &mut Work, syms: &mut Syms, xs: &[Aff], tm: Aff, force: Vec<(N, bool)>, end: Option<Vec<N>>| -> Result<Vec<Val>, Located> {
        let mut v = vals.to_vec();
        for (j, (xv, _)) in m.states.iter().enumerate() {
            v[*xv as usize] = Val::A(xs[j].clone());
        }
        v[m.time as usize] = Val::A(tm);
        w.force = force;
        let mut g = guess.to_vec();
        let r = enclose::instant(m, tape, &mut v, &mut g, syms, w, &held);
        r.map_err(|(e, issues)| Located::Stop(format!("{e}, within the step from {t} s"), issues, end))?;
        run_forced(m, &sw.seg, &mut w.nv, &v, &w.force);
        Ok(v)
    };
    // the ways the step goes (two switches it crosses in no order the set tells: each order a way of
    // its own, the step's end the join of theirs); each where it is (its states, their derivatives,
    // the time, the share of the step left, the switches crossed on their new sides, the switches'
    // values there, the switches located)
    struct Leg {
        x: Vec<Aff>,
        f: Vec<Aff>,
        tm: Aff,
        left: Aff,
        crossed: Vec<(N, bool)>,
        path: Vec<N>,
        at_k: Vec<(Tri, Aff)>,
    }
    let mut legs = vec![Leg { x: x.to_vec(), f, tm: Aff::konst(t), left: Aff::konst(1.0), crossed: vec![], path: vec![], at_k }];
    let mut out: Vec<Vec<Aff>> = vec![];
    let mut forks = 0;
    while let Some(leg) = legs.pop() {
        let kl = leg.left.scale(h);
        // (the rest of the step over all of its states: from x, f there and f over x + [0, 1]·(left·h)·f)
        let sweep = |w: &mut Work, syms: &mut Syms, leg: &Leg| -> Result<Vec<Aff>, Located> {
            let span = Aff::sym(0.5, syms.fresh(), 0.5).mul(&kl);
            let xs: Vec<Aff> = leg.x.iter().zip(&leg.f).map(|(x, f)| Aff::lin(1.0, x, 1.0, &span.mul(f), 0.0)).collect();
            let vs = at(w, syms, &xs, Aff::lin(1.0, &leg.tm, 1.0, &span, 0.0), vec![], None)?;
            Ok(leg.x.iter().zip(&leg.f).zip(&m.states).map(|((x, f), (_, d))| Aff::lin(1.0, x, 1.0, &kl.mul(&f.join(&vs[*d as usize].aff())), 0.0)).collect())
        };
        if leg.path.len() == SWITCHES {
            out.push(sweep(w, syms, &leg)?);
            continue;
        }
        let euler: Vec<Aff> = leg.x.iter().zip(&leg.f).map(|(x, f)| step(x, &kl, f)).collect();
        // (at its end, the comparisons a cut decided there as it decided them)
        let ends: Vec<(N, bool)> = rels.iter().filter(|r| r.2.as_ref() == Some(&leg.path)).map(|r| (r.0, r.1)).collect();
        at(w, syms, &euler, Aff::konst(t + h), ends.clone(), Some(leg.path.clone()))?;
        let at_e: Vec<(Tri, Aff)> = sides(w)
            .into_iter()
            .zip(&sw.rels)
            .map(|((te, ge), r)| (ends.iter().find(|d| d.0 == *r).map_or(te, |d| if d.1 { Tri::T } else { Tri::F }), ge))
            .collect();
        // the first relation it crosses: θ, the share of what is left at it; one undecided at the end
        // matters where it could cross before that (θ ≥ |g₀|/(|g₀| + |g₁|) where it does)
        let mut first: Option<(usize, Aff)> = None;
        let mut tie: Option<(usize, Aff)> = None;
        let mut maybe: Vec<(Cut, f64)> = vec![];
        let mut empty = false;
        for (i, ((tk, gk), (te, ge))) in leg.at_k.iter().zip(&at_e).enumerate() {
            // (its difference the same at both ends: on the side it was on, one a cut decided too;
            // cuts that decided the two ends apart there: no state goes this way, each of them is
            // where the cuts decided as it is)
            let te = if *te == Tri::U && ge == gk { tk } else { te };
            if *tk == Tri::U || te == tk {
                continue;
            }
            if *te != Tri::U && ge == gk {
                empty = true;
                break;
            }
            if *te == Tri::U {
                let (k, e) = if gk.lo() > 0.0 { (gk.lo(), -ge.lo()) } else if gk.hi() < 0.0 { (-gk.hi(), ge.hi()) } else { (0.0, 1.0) };
                let earliest = if e > 0.0 { k / (k + e) * (1.0 - 1e-12) } else { 1.0 };
                maybe.push(((ge.clone(), Some((sw.rels[i], Some(leg.path.clone())))), earliest));
                continue;
            }
            // (the two sides' change not signed, as where cuts decided both ends of a switch the step
            // rests on: anywhere in the step)
            let den = gk.sub(ge);
            let theta = if den.lo() > 0.0 || den.hi() < 0.0 { gk.div(&den).bound((0.0, 1.0)) } else { Aff::sym(0.5, syms.fresh(), 0.5) };
            // (which first: by their difference, its symbols shared)
            let d = first.as_ref().map(|(_, th)| theta.sub(th));
            match d {
                Some(d) if d.lo() > 0.0 => {}
                Some(d) if !(d.hi() < 0.0) => tie = Some((i, theta)),
                _ => {
                    first = Some((i, theta));
                    tie = None;
                }
            }
        }
        if empty {
            continue;
        }
        let before = first.as_ref().map_or(f64::INFINITY, |f| f.1.hi());
        if let Some(c) = maybe.into_iter().find(|m| m.1 <= before).map(|m| m.0) {
            if may_split {
                return Err(Located::Split(c));
            }
            out.push(sweep(w, syms, &leg)?);
            continue;
        }
        if tie.is_some() && forks >= 2 {
            out.push(sweep(w, syms, &leg)?);
            continue;
        }
        let Some(first) = first else {
            out.push(euler);
            continue;
        };
        forks += tie.is_some() as usize;
        for (i, theta) in std::iter::once(first).chain(tie) {
            let dt = theta.mul(&kl);
            let x: Vec<Aff> = leg.x.iter().zip(&leg.f).map(|(x, f)| step(x, &dt, f)).collect();
            let tm = Aff::lin(1.0, &leg.tm, 1.0, &dt, 0.0);
            let mut crossed = leg.crossed.clone();
            crossed.retain(|c| c.0 != sw.rels[i]);
            crossed.push((sw.rels[i], at_e[i].0 == Tri::T));
            // (there, those crossed on their new sides, those a cut decided at its start as it did)
            let force = now.iter().filter(|n| !crossed.iter().any(|c| c.0 == n.0)).chain(&crossed).copied().collect();
            let vc = at(w, syms, &x, tm.clone(), force, None)?;
            let f = m.states.iter().map(|(_, d)| vc[*d as usize].aff()).collect();
            let left = Aff::lin(1.0, &leg.left, -1.0, &leg.left.mul(&theta), 0.0);
            let path = leg.path.iter().copied().chain([sw.rels[i]]).collect();
            legs.push(Leg { x, f, tm, left, crossed, path, at_k: sides(w) });
        }
    }
    w.force.clear();
    // (no way: no state of the piece is where its cuts decided it at once)
    let Some(mut x) = out.pop() else { return Ok(None) };
    for o in out {
        x = x.iter().zip(&o).map(|(a, b)| a.join(b)).collect();
    }
    Ok(Some(x))
}

/// One piece holding two (their discrete values the same): their symbols the other does not have
/// paired by weight onto common ones (any pairing holds both: c₁ + G₁ε and c₂ + G₂ε lie in
/// (c₁+c₂)/2 + (G₁+G₂)/2·ε ± (|c₁-c₂| + |G₁-G₂|)/2, Girard's hull), then joined form by form.
fn join_pieces(a: &Piece, b: &Piece, syms: &mut Syms) -> Piece {
    let weights = |p: &Piece| {
        let mut w: HashMap<u32, f64> = HashMap::new();
        for f in p.forms() {
            for (s, c) in &f.t {
                *w.entry(*s).or_default() += c.abs();
            }
        }
        w
    };
    let (wa, wb) = (weights(a), weights(b));
    let rank = |w: &HashMap<u32, f64>, other: &HashMap<u32, f64>| {
        let mut v: Vec<(u32, f64)> = w.iter().filter(|(s, _)| !other.contains_key(s)).map(|(s, c)| (*s, *c)).collect();
        v.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
        v.into_iter().map(|x| x.0).collect::<Vec<u32>>()
    };
    let (ra, rb) = (rank(&wa, &wb), rank(&wb, &wa));
    let mut ma: HashMap<u32, u32> = HashMap::new();
    let mut mb: HashMap<u32, u32> = HashMap::new();
    for k in 0..ra.len().min(rb.len()) {
        let n = syms.fresh();
        ma.insert(ra[k], n);
        mb.insert(rb[k], n);
    }
    let rename = |f: &Aff, m: &HashMap<u32, u32>| -> Aff {
        if m.is_empty() {
            return f.clone();
        }
        let mut t: Vec<(u32, f64)> = f.t.iter().map(|(s, c)| (*m.get(s).unwrap_or(s), *c)).collect();
        t.sort_by_key(|p| p.0);
        Aff { t, ..f.clone() }
    };
    let j = |x: &Aff, y: &Aff| rename(x, &ma).join(&rename(y, &mb));
    Piece {
        x: a.x.iter().zip(&b.x).map(|(x, y)| j(x, y)).collect(),
        pre: a.pre.iter().zip(&b.pre).map(|(x, y)| match (x, y) {
            (Val::A(x), Val::A(y)) => Val::A(j(x, y)),
            _ => x.clone(),
        }).collect(),
        fixed: a.fixed.iter().zip(&b.fixed).map(|(x, y)| j(x, y)).collect(),
        guess: a.guess.clone(),
        mon: a.mon.clone(),
    }
}

/// Keeps a piece's `keep` heaviest symbols, the rest into each form's own error; each form's error a
/// symbol of its own (so the next steps carry it along with the state it belongs to).
/// A form's symbols in their order again after a fresh one was put at its end: a function's named ones (2³¹ and up,
/// [`crate::affine::Arith::named`]) stand above it, and the forms' merges take them as ordered.
fn sorted(a: &mut Aff) {
    if a.t.len() > 1 && a.t[a.t.len() - 2].0 > a.t[a.t.len() - 1].0 {
        a.t.sort_by_key(|p| p.0);
    }
}

fn condense(pc: &mut Piece, keep: usize, syms: &mut Syms) {
    let mut weight: HashMap<u32, f64> = HashMap::new();
    for a in pc.forms() {
        for (s, c) in &a.t {
            *weight.entry(*s).or_default() += c.abs();
        }
    }
    let nforms = pc.forms().count();
    let budget = keep.saturating_sub(nforms).max(1);
    if weight.len() > budget {
        let mut ws: Vec<(u32, f64)> = weight.into_iter().collect();
        ws.sort_by(|a, b| b.1.total_cmp(&a.1));
        let kept: std::collections::HashSet<u32> = ws.iter().take(budget).map(|x| x.0).collect();
        let squash = |a: &mut Aff| {
            let mut e = a.e;
            let n = a.t.len();
            a.t.retain(|(s, c)| {
                if kept.contains(s) {
                    true
                } else {
                    e += c.abs();
                    false
                }
            });
            // (a form that lost none: as it was, an exact constant still one)
            if a.t.len() < n {
                a.e = e * (1.0 + 1e-12) + f64::MIN_POSITIVE;
            }
        };
        pc.x.iter_mut().for_each(squash);
        pc.fixed.iter_mut().for_each(squash);
        for v in pc.pre.iter_mut() {
            if let Val::A(a) = v {
                squash(a);
            }
        }
    }
    let lift = |a: &mut Aff, syms: &mut Syms| {
        // an affine form far wider than its interval: the interval instead, a symbol of its own
        // (each form alone encloses its value, so the piece still encloses its states)
        let (lo, hi) = (a.lo(), a.hi());
        // (one value only: that value, exactly)
        if lo == hi && lo.is_finite() {
            *a = Aff::konst(lo);
            return;
        }
        if lo.is_finite() && hi.is_finite() && a.rad() > (hi - lo) {
            let c = 0.5 * lo + 0.5 * hi;
            let r = ((hi - c).max(c - lo)) * (1.0 + 1e-12) + f64::MIN_POSITIVE;
            *a = Aff { c, t: vec![(syms.fresh(), r)], e: 0.0, b: (lo, hi) };
            return;
        }
        if a.e > 0.0 {
            a.t.push((syms.fresh(), a.e));
            a.e = 0.0;
            sorted(a);
        }
    };
    for a in pc.x.iter_mut().chain(pc.fixed.iter_mut()) {
        lift(a, syms);
    }
    for v in pc.pre.iter_mut() {
        if let Val::A(a) = v {
            lift(a, syms);
        }
    }
    // a form's symbols no other form has: one of them (the same set of values, a cut along it exact)
    let mut uses: HashMap<u32, usize> = HashMap::new();
    for a in pc.forms() {
        for (s, _) in &a.t {
            *uses.entry(*s).or_default() += 1;
        }
    }
    let merge = |a: &mut Aff, syms: &mut Syms| {
        if a.t.iter().filter(|p| uses[&p.0] == 1).count() > 1 {
            let r: f64 = a.t.iter().filter(|p| uses[&p.0] == 1).map(|p| p.1.abs()).sum();
            a.t.retain(|p| uses[&p.0] != 1);
            a.t.push((syms.fresh(), r * (1.0 + 1e-12) + f64::MIN_POSITIVE));
            sorted(a);
        }
    };
    for a in pc.x.iter_mut().chain(pc.fixed.iter_mut()) {
        merge(a, syms);
    }
    for v in pc.pre.iter_mut() {
        if let Val::A(a) = v {
            merge(a, syms);
        }
    }
}

/// The monitors judge as a run does: Within's deadline told by the sample after it (a Response first
/// seen there late), a rise while one waits not counted anew, an undecided Response by the deadline
/// both ways; Settles from its Time on until a rise.
#[test]
fn monitors() {
    let w = |m, tr, rs, k| within(m, tr, rs, k, k as f64 * 0.5, 0.0, 0.5, 1.0);
    // (rises at step 2; waits at steps 3, 4 (t = 2 = due); missed at step 5, told at its due 2 s)
    assert_eq!(w((false, None), Tri::T, Tri::F, 2), vec![((true, Some(2)), None)]);
    assert_eq!(w((true, Some(2)), Tri::F, Tri::F, 4), vec![((false, Some(2)), None)]);
    assert_eq!(w((false, Some(2)), Tri::T, Tri::F, 5), vec![((true, None), Some((1.0, 2.0)))]);
    assert_eq!(w((true, Some(2)), Tri::T, Tri::U, 5), vec![((true, None), Some((1.0, 2.0)))]);
    assert_eq!(w((true, Some(2)), Tri::T, Tri::U, 4), vec![((true, None), None), ((true, Some(2)), None)]);
    // (answered at the rise's own instant)
    assert_eq!(w((false, None), Tri::T, Tri::T, 2), vec![((true, None), None)]);
    let s = |m, tr, k| settles(m, tr, k, k as f64 * 0.5, 0.0, 0.5, 1.0);
    assert_eq!(s((false, None), Tri::T, 2), vec![((true, Some(2)), false)]);
    assert_eq!(s((true, Some(2)), Tri::T, 4), vec![((true, Some(SETTLED)), true)]);
    assert_eq!(s((false, Some(SETTLED)), Tri::U, 9), vec![((true, Some(9)), false), ((false, Some(SETTLED)), true)]);
}
