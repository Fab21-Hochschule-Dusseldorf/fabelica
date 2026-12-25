//! The run's reachable set, step by step: pieces of states (affine over their symbols) with the discrete
//! values the next instant reads as pre values. A piece an instant cannot decide (a mode, a requirement)
//! is split along the symbol that decides it; pieces with the same discrete values are joined; each
//! step's errors become symbols of their own, the least of them merged when there are too many.

use crate::affine::{Aff, Tri, Val};
use crate::enclose::{self, Syms, Work};
use crate::model::{Eqn, Kind, Model, N};
use crate::tape::Tape;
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
    /// every state the step can be in violates it (the run's own among them): a violation, not a
    /// wide enclosure
    pub violated: bool,
    pub at: Option<f64>,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub verdicts: Vec<Verdict>,
    pub steps: usize,
    pub most_pieces: usize,
    /// why the enclosure ended before the run's end
    pub stopped: Option<(f64, String)>,
    /// each state's range at the end (or where it stopped)
    pub states: Vec<(String, f64, f64)>,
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
            let o = match since {
                Some(k0) if !answered => {
                    let rose = t0 + k0 as f64 * h;
                    let due = rose + time;
                    if t > due + EPS * due.abs().max(1.0) { ((on, None), Some((rose, due))) } else { ((on, since), None) }
                }
                _ => ((on, None), None),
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
}

struct Status {
    first: Option<(f64, String)>,
    /// this step's pieces so far: each outside the requirement as a whole
    step: f64,
    all_out: bool,
    any: bool,
    out: (f64, String),
    violated: Option<(f64, String)>,
}

pub fn prove(p: &Problem, opt: &Options) -> Report {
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
    let mut status: Vec<Status> = p.reqs.iter().map(|_| Status { first: None, step: f64::NAN, all_out: true, any: false, out: (f64::NAN, String::new()), violated: None }).collect();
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
    let mut cx = Ctx { p, opt, defs: &defs, syms: &mut syms, w: &mut w, status: &mut status };
    'run: for k in 0..=steps {
        let t = opt.t0 + k as f64 * opt.h;
        // a varying input's value at this instant: one symbol for every piece
        let inputs: Vec<Aff> = p.ranges.iter().map(|(_, lo, hi)| Aff::sym(0.5 * (lo + hi), cx.syms.fresh(), 0.5 * (hi - lo))).collect();
        let mut next: Vec<Piece> = vec![];
        for pc in &pieces {
            for combo in 0..(1usize << p.free.len()) {
                match explore(&mut cx, pc.clone(), combo, t, k == steps, &inputs, 0, &[]) {
                    Ok(mut ps) => next.append(&mut ps),
                    Err(e) => {
                        stopped = Some((t, e));
                        break 'run;
                    }
                }
            }
        }
        // a requirement every piece of the step violated as a whole: violated
        for st in cx.status.iter_mut() {
            if st.step == t && st.any && st.all_out && st.violated.is_none() {
                st.violated = Some(st.out.clone());
            }
        }
        done_steps = k;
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
    let verdicts = p
        .reqs
        .iter()
        .zip(&status)
        .map(|(r, s)| match (&s.violated, &s.first, &stopped) {
            (Some((at, d)), ..) => Verdict { name: r.name().to_string(), proven: false, violated: true, at: Some(*at), detail: d.clone() },
            (None, Some((at, d)), _) => Verdict { name: r.name().to_string(), proven: false, violated: false, at: Some(*at), detail: d.clone() },
            (None, None, Some((at, why))) => Verdict { name: r.name().to_string(), proven: false, violated: false, at: Some(*at), detail: format!("the enclosure stopped: {why}") },
            (None, None, None) => Verdict { name: r.name().to_string(), proven: true, violated: false, at: None, detail: String::new() },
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
    Report { verdicts, steps: done_steps, most_pieces: most, stopped, states }
}

enum Outcome {
    Next(Vec<Piece>),
    /// where to split, and the undecided Booleans the instant read in a branch
    Split(Option<Aff>, Vec<u32>),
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
    p: &'a Problem<'b>,
    opt: &'a Options,
    defs: &'a HashMap<u32, N>,
    syms: &'a mut Syms,
    w: &'a mut Work,
    status: &'a mut [Status],
}

/// A piece's instant and its next pieces: split where the instant cannot decide, the halves' next
/// pieces put together again by undoing the split where their discrete values agree.
fn explore(cx: &mut Ctx, pc: Piece, combo: usize, t: f64, last: bool, inputs: &[Aff], depth: usize, forced: &[(u32, Tri)]) -> Result<Vec<Piece>, String> {
    if pc.empty() {
        return Ok(vec![]);
    }
    let first = instant(cx, &pc, combo, t, last, inputs, forced);
    let (culprit, booleans) = match first {
        Ok(Outcome::Next(ps)) => return Ok(ps),
        Ok(Outcome::Split(c, b)) => (Ok(c), b),
        Err((e, b)) => (Err(e), b),
    };
    if depth < cx.opt.max_split {
        let c = culprit.as_ref().ok().cloned().flatten();
        // a comparison that decides it: the piece cut where it changes, each side on its own
        if let Some(d) = c.as_ref() {
            if let Some((pos, neg)) = cut(&pc, d) {
                let mut out = vec![];
                for side in [pos, neg].into_iter().flatten() {
                    out.extend(explore(cx, side, combo, t, last, inputs, depth + 1, forced)?);
                }
                return Ok(out);
            }
        }
        if let Some(s) = split_symbol(&pc, c.as_ref()) {
            let a = explore(cx, pc.substitute(s, -0.5, 0.5), combo, t, last, inputs, depth + 1, forced)?;
            let b = explore(cx, pc.substitute(s, 0.5, 0.5), combo, t, last, inputs, depth + 1, forced)?;
            return Ok(rejoin(a, b, s));
        }
    }
    // a Boolean the set straddles (a port's liquid above or below it): each of its values on its own
    if let Some(&v) = booleans.iter().find(|v| !forced.iter().any(|f| f.0 == **v)) {
        if forced.len() < 4 {
            let mut out = vec![];
            for b in [Tri::T, Tri::F] {
                let mut f = forced.to_vec();
                f.push((v, b));
                out.extend(explore(cx, pc.clone(), combo, t, last, inputs, depth, &f)?);
            }
            return Ok(out);
        }
    }
    match culprit {
        Err(e) => Err(e),
        Ok(_) => match instant(cx, &pc, combo, t, true, inputs, forced).map_err(|e| e.0)? {
            Outcome::Next(ps) => Ok(ps),
            Outcome::Split(..) => unreachable!(),
        },
    }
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

fn instant(cx: &mut Ctx, pc: &Piece, combo: usize, t: f64, last_try: bool, inputs: &[Aff], forced: &[(u32, Tri)]) -> Result<Outcome, (String, Vec<u32>)> {
    let (p, opt, defs) = (cx.p, cx.opt, cx.defs);
    let (syms, w) = (&mut *cx.syms, &mut *cx.w);
    let status = &mut *cx.status;
    let m = p.m;
    let mut vals: Vec<Val> = Vec::with_capacity(m.vars.len());
    for (i, v) in m.vars.iter().enumerate() {
        vals.push(match v.kind {
            Kind::Time => Val::A(Aff::konst(t)),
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
    let res = enclose::instant(m, p.tape, &mut vals, &mut guess, syms, w, forced);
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
            let b = booleans(&issues, &vals);
            if !last_try {
                if let Some(c) = issues.iter().rev().find_map(|d| enclose::culprit(m, *d, &w.nv, defs)) {
                    return Ok(Outcome::Split(Some(c), b));
                }
            }
            return Err((e, b));
        }
    };
    let bools = booleans(&issues, &vals);
    // what this instant leaves undecided: a loop's mode, a discrete value the next instant reads
    if !last_try {
        let mut nodes: Vec<N> = issues.clone();
        for (_, src) in &m.pre {
            if vals[*src as usize] == Val::B(Tri::U) {
                nodes.extend(defs.get(src).copied());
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
                .filter_map(|d| enclose::culprit(m, *d, &w.nv, defs))
                .map(|a| {
                    let dom = a.t.iter().filter(|p| own.contains(&p.0)).map(|p| p.1.abs()).fold(0.0, f64::max);
                    (dom / (a.rad() + 1e-300), a)
                })
                .max_by(|x, y| x.0.total_cmp(&y.0))
                .map(|x| x.1);
            return Ok(Outcome::Split(best, bools));
        }
    }
    // the requirements at this instant
    let mut undecided = None;
    let mut verdicts: Vec<Option<(f64, String)>> = vec![None; p.reqs.len()];
    let mut definite = vec![false; p.reqs.len()];
    // each monitor's next states (one each where its Booleans are decided)
    let mut mons: Vec<Vec<Mon>> = pc.mon.iter().map(|m| vec![*m]).collect();
    let k = ((t - opt.t0) / opt.h).round() as u32;
    for (ri, r) in p.reqs.iter().enumerate() {
        let (from, active) = match r {
            Req::InRange { from, active, .. } | Req::Always { from, active, .. } => (*from, *active),
            Req::Within { trigger, response, time, .. } => {
                let next = within(pc.mon[ri], vals[*trigger as usize].tri(), vals[*response as usize].tri(), k, t, opt.t0, opt.h, *time);
                let missed: Vec<_> = next.iter().filter_map(|n| n.1).collect();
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
                            undecided = Some(if d.hi() > *tol { d.shift(-tol) } else { d.shift(*tol) });
                        }
                        verdicts[ri] = Some((t, format!("{} - {} in [{:.6}, {:.6}] at {} s, settled (Tolerance {})", m.vars[*u as usize].name, m.vars[*reference as usize].name, d.lo(), d.hi(), t, tol)));
                    }
                }
                mons[ri] = next.into_iter().map(|n| n.0).collect();
                continue;
            }
        };
        if t < from {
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
                        undecided = Some(if a.hi() > *max { a.shift(-max) } else { a.shift(-min) });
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
                        undecided = defs.get(cond).and_then(|d| enclose::culprit(m, *d, &w.nv, defs));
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
    for (ri, v) in verdicts.into_iter().enumerate() {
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
    // the next instant's pieces: states by an explicit Euler step, pre values (an undecided Boolean: both)
    let x: Vec<Aff> = m.states.iter().enumerate().map(|(j, (_, d))| Aff::lin(1.0, &pc.x[j], opt.h, &vals[*d as usize].aff(), 0.0)).collect();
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
    Ok(Outcome::Next(out))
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
}

/// The monitors judge as a run does: Within's deadline told by the sample after it, a rise while one
/// waits not counted anew, an undecided Response both ways; Settles from its Time on until a rise.
#[test]
fn monitors() {
    let w = |m, tr, rs, k| within(m, tr, rs, k, k as f64 * 0.5, 0.0, 0.5, 1.0);
    // (rises at step 2; waits at steps 3, 4 (t = 2 = due); missed at step 5, told at its due 2 s)
    assert_eq!(w((false, None), Tri::T, Tri::F, 2), vec![((true, Some(2)), None)]);
    assert_eq!(w((true, Some(2)), Tri::F, Tri::F, 4), vec![((false, Some(2)), None)]);
    assert_eq!(w((false, Some(2)), Tri::T, Tri::F, 5), vec![((true, None), Some((1.0, 2.0)))]);
    assert_eq!(w((true, Some(2)), Tri::T, Tri::U, 5), vec![((true, None), None), ((true, None), Some((1.0, 2.0)))]);
    // (answered at the rise's own instant)
    assert_eq!(w((false, None), Tri::T, Tri::T, 2), vec![((true, None), None)]);
    let s = |m, tr, k| settles(m, tr, k, k as f64 * 0.5, 0.0, 0.5, 1.0);
    assert_eq!(s((false, None), Tri::T, 2), vec![((true, Some(2)), false)]);
    assert_eq!(s((true, Some(2)), Tri::T, 4), vec![((true, Some(SETTLED)), true)]);
    assert_eq!(s((false, Some(SETTLED)), Tri::U, 9), vec![((true, Some(9)), false), ((false, Some(SETTLED)), true)]);
}
