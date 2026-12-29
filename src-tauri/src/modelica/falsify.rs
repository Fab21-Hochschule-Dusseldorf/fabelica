//! Counterexamples by simulation (`--mo-prove`): point runs of the proof's step (explicit Euler at
//! the Interval, each instant solved as the proof solves it) with the inputs free, each requirement
//! watched at their steps as a run watches it; a run that violates one cut down to the fewest input
//! changes that still violate it, for a run of the simulator to confirm (super::prove).

use super::induct::{Flow, Inputs};
use super::num;
use fabelica_prove::model::Model;
use fabelica_prove::point;
use fabelica_prove::reach::Req;
use fabelica_prove::tape::Tape;

/// An input changed: at step `k`, input `u` to `v`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub k: usize,
    pub u: u32,
    pub v: f64,
}

/// A point run: its input changes (by step), every step's values.
pub struct Run {
    pub changes: Vec<Change>,
    pub vals: Vec<Vec<f64>>,
    /// the step an assumption first broke at (none: none broke): from it on no run the requirements are
    /// claimed for; a violation before it counts, one told at it or after it too where it came before
    pub cut: Option<usize>,
}

impl Run {
    /// Its values within the claim (up to where an assumption broke).
    pub fn claimed(&self) -> &[Vec<f64>] {
        &self.vals[..self.cut.unwrap_or(self.vals.len())]
    }
}

/// A requirement violated by a run with these input changes (the fewest found): at time `at`.
#[derive(Clone, Debug)]
pub struct Cex {
    pub changes: Vec<Change>,
    pub at: f64,
    pub why: String,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A requirement watched at a run's steps, as a run watches it (super::requirements): Always and
/// InRange at each, a Within's Trigger answered by its Response by its deadline (a rise while one
/// waits counts from the earlier), a Settles' U near its Reference from Time after its Trigger.
pub struct Watch<'a> {
    r: &'a Req,
    was: bool,
    since: Option<f64>,
}

impl<'a> Watch<'a> {
    pub fn new(r: &'a Req) -> Self {
        Watch { r, was: false, since: None }
    }
    /// One that starts after a run (`--induct --until`): its Trigger as it was at the instant before, high or not.
    pub fn after(r: &'a Req, was: bool) -> Self {
        Watch { r, was, since: None }
    }

    /// The values `x` at time `t`: where it is violated, when and why.
    pub fn see(&mut self, t: f64, x: &[f64]) -> Option<(f64, String)> {
        let on = |v: u32| x[v as usize] > 0.5;
        let eps = 1e-9 * t.abs().max(1.0);
        let active = |a: &Option<u32>, from: f64| a.map_or(true, on) && t >= from - eps;
        match self.r {
            Req::Always { cond, active: a, from, .. } => (active(a, *from) && !on(*cond)).then(|| (t, "its Condition false".to_string())),
            Req::InRange { u, active: a, min, max, from, .. } => {
                let v = x[*u as usize];
                (active(a, *from) && !(v >= *min && v <= *max)).then(|| (t, match () {
                    _ if v.is_nan() => "U not a number".to_string(),
                    _ if v < *min => format!("U = {} below Min = {}", num(v), num(*min)),
                    _ => format!("U = {} above Max = {}", num(v), num(*max)),
                }))
            }
            Req::Within { trigger, response, time, .. } => {
                let tr = on(*trigger);
                if tr && !self.was && self.since.is_none() {
                    self.since = Some(t);
                }
                self.was = tr;
                // (its deadline first: a Response first seen after it is late)
                match self.since {
                    Some(s) if t > s + time + eps => Some((s + time, format!("no Response within {} s of the Trigger at {} s", num(*time), num(s)))),
                    Some(_) if on(*response) => {
                        self.since = None;
                        None
                    }
                    _ => None,
                }
            }
            Req::Settles { trigger, u, reference, tol, time, .. } => {
                let tr = on(*trigger);
                if tr && !self.was {
                    self.since = Some(t);
                }
                self.was = tr;
                let (v, r) = (x[*u as usize], x[*reference as usize]);
                match self.since {
                    Some(s) if t >= s + time - eps && !((v - r).abs() <= *tol) => Some((t, format!("U = {}, Reference = {}: more than Tolerance = {} apart {} s after the Trigger at {} s", num(v), num(r), num(*tol), num(t - s), num(s)))),
                    _ => None,
                }
            }
        }
    }
}

/// A point run from `start` with `changes` (by step), `steps` steps: every step's values (fewer where
/// an instant cannot be solved); with `watch`, up to the step its requirement is violated at, and
/// that violation. `fine` Euler steps to a step (1: the proof's; more: closer to the simulator's run,
/// the instants between solved too, not watched).
/// `flow`: where the plant is linear in each mode, its exact step (x + Γ f(x)) in Euler's place.
#[allow(clippy::too_many_arguments)]
pub fn simulate(m: &Model, tape: &Tape, start: &[f64], changes: &[Change], t0: f64, h: f64, steps: usize, fine: usize, mut watch: Option<&mut Watch>, flow: Option<&Flow>) -> (Vec<Vec<f64>>, Option<(usize, f64, String)>) {
    let mut out = vec![];
    let mut vals = start.to_vec();
    let mut c = 0;
    // (a switch of the derivatives within a step: the step stopped at it, as the proof takes it)
    let sw = fabelica_prove::reach::switches_of(m, tape);
    for k in 0..steps {
        let t = t0 + k as f64 * h;
        vals[m.time as usize] = t;
        while c < changes.len() && changes[c].k <= k {
            vals[changes[c].u as usize] = changes[c].v;
            c += 1;
        }
        if point::solve(m, tape, &mut vals).is_err() {
            break;
        }
        if let Some((at, why)) = watch.as_deref_mut().and_then(|w| w.see(t, &vals)) {
            out.push(vals);
            return (out, Some((k, at, why)));
        }
        out.push(vals.clone());
        if let Some(fl) = flow {
            let g = fl.gamma_at(&vals);
            let d: Vec<f64> = m.states.iter().map(|(_, d)| vals[*d as usize]).collect();
            for (i, (x, _)) in m.states.iter().enumerate() {
                vals[*x as usize] += (0..d.len()).map(|j| g[i][j] * d[j]).sum::<f64>();
            }
            for (pv, src) in m.pre.iter().chain(&m.free_values) {
                vals[*pv as usize] = vals[*src as usize];
            }
            continue;
        }
        let dt = h / fine as f64;
        for j in 0..fine {
            // (a step that does not end in a point, a switch crossed back and forth: Euler's, the run going on)
            match (!sw.is_empty()).then(|| fabelica_prove::reach::step_point(m, tape, &sw, &vals, t + j as f64 * dt, dt)).flatten() {
                Some(nx) => {
                    for ((x, _), v) in m.states.iter().zip(nx) {
                        vals[*x as usize] = v;
                    }
                }
                None => {
                    for (x, d) in &m.states {
                        vals[*x as usize] += dt * vals[*d as usize];
                    }
                }
            }
            // (pre() of a continuous variable, any value to the proof: the run's at the sample before)
            for (pv, src) in m.pre.iter().chain(&m.free_values) {
                vals[*pv as usize] = vals[*src as usize];
            }
            if j + 1 < fine {
                vals[m.time as usize] = t + (j + 1) as f64 * dt;
                if point::solve(m, tape, &mut vals).is_err() {
                    return (out, None);
                }
            }
        }
    }
    (out, None)
}

/// Point runs from the start with the inputs free, each its own rate of change of them (a Boolean
/// toggled, a range's value drawn anew; a constant's drawn once).
pub fn runs(m: &Model, tape: &Tape, start: &[f64], inp: &Inputs, t0: f64, h: f64, steps: usize, flow: Option<&Flow>) -> Vec<Run> {
    // (one that breaks an assumption by a Boolean's toggle: that toggle left out and the run made anew, at
    // most 20 times; where it still breaks one, the step remembered: past it no run the requirements are
    // claimed for, a Within missed before it told only at a sample after it)
    let kept = |mut vals: Vec<Vec<f64>>, mut changes: Vec<Change>| {
        let mut cut = vals.iter().position(|x| broken(&inp.assume, x));
        for _ in 0..20 {
            let Some(k) = cut else { break };
            // (a free Boolean's toggle only: a Real input's draws stay within what was asked)
            let toggle = |c: &Change| inp.free.contains(&c.u);
            let Some(last) = changes.iter().filter(|c| toggle(c)).map(|c| c.k).filter(|&j| j <= k).max() else { break };
            let fewer: Vec<Change> = changes.iter().filter(|c| !(c.k == last && toggle(c))).copied().collect();
            let again = simulate(m, tape, start, &fewer, t0, h, steps, 1, None, flow).0;
            let later = again.iter().position(|x| broken(&inp.assume, x));
            // (kept only where it moves the break later: one time or the plant breaks keeps its toggles)
            if later.is_some_and(|l| l <= k) {
                break;
            }
            (changes, vals, cut) = (fewer, again, later);
        }
        Run { changes, vals, cut }
    };
    let mut out = vec![];
    for (r, rate) in [0.0005, 0.002, 0.005, 0.02, 0.05, 0.2].iter().enumerate().flat_map(|(k, p)| (0..4).map(move |s| (k * 4 + s, *p))) {
        let mut rng = Rng(0x9e3779b97f4a7c15 ^ (r as u64 + 1).wrapping_mul(0x2545f4914f6cdd1d));
        let mut changes = vec![];
        for &(u, lo, hi) in &inp.constant {
            changes.push(Change { k: 0, u, v: lo + (hi - lo) * rng.next() });
        }
        let mut now: Vec<f64> = inp.free.iter().map(|u| start[*u as usize]).collect();
        let mut walk: Vec<(f64, f64)> = vec![(0.0, 1.0); inp.ranges.len()];
        for k in 0..steps {
            for (j, &u) in inp.free.iter().enumerate() {
                if rng.next() < rate {
                    now[j] = if now[j] != 0.0 { 0.0 } else { 1.0 };
                    changes.push(Change { k, u, v: now[j] });
                }
            }
            for (j, &(u, lo, hi)) in inp.ranges.iter().enumerate() {
                match inp.rates.iter().find(|r| r.0 == u) {
                    // (one with a rate: drawn at the start, then walking at its rate, turning now and then
                    // and at its range's ends)
                    Some(&(_, r)) => {
                        if k == 0 {
                            walk[j] = (lo + (hi - lo) * rng.next(), if rng.next() < 0.5 { 1.0 } else { -1.0 });
                        } else {
                            if rng.next() < rate.max(0.01) {
                                walk[j].1 = -walk[j].1;
                            }
                            let next = walk[j].0 + walk[j].1 * r * h;
                            if next > hi || next < lo {
                                walk[j].1 = -walk[j].1;
                            }
                            walk[j].0 = (walk[j].0 + walk[j].1 * r * h).clamp(lo, hi);
                        }
                        changes.push(Change { k, u, v: walk[j].0 });
                    }
                    None => {
                        if k == 0 || rng.next() < rate.max(0.05) {
                            changes.push(Change { k, u, v: lo + (hi - lo) * rng.next() });
                        }
                    }
                }
            }
        }
        let (vals, _) = simulate(m, tape, start, &changes, t0, h, steps, 1, None, flow);
        out.push(kept(vals, changes));
    }
    // (as an operator presses: a burst of a few changes within some steps, then a long hold, as long as
    // the timers a two-hand control has; Booleans only)
    for r in 0..8u64 {
        if inp.free.is_empty() {
            break;
        }
        let mut rng = Rng(0x51afd7ed558ccd ^ (r + 1).wrapping_mul(0x9e3779b97f4a7c15));
        let mut changes: Vec<Change> = inp.constant.iter().map(|&(u, lo, hi)| Change { k: 0, u, v: lo + (hi - lo) * rng.next() }).collect();
        let mut now: Vec<f64> = inp.free.iter().map(|u| start[*u as usize]).collect();
        let mut k = 0;
        while k < steps {
            // (a burst: 1 to 4 changes, each 1 to 50 steps after the one before)
            for _ in 0..1 + (rng.next() * 4.0) as usize {
                let j = (rng.next() * inp.free.len() as f64) as usize % inp.free.len();
                now[j] = if now[j] != 0.0 { 0.0 } else { 1.0 };
                changes.push(Change { k, u: inp.free[j], v: now[j] });
                k += 1 + (rng.next() * 50.0) as usize;
            }
            // (a hold: 1/20 to 1/2 of the run)
            k += ((0.05 + 0.45 * rng.next()) * steps as f64) as usize;
        }
        changes.retain(|c| c.k < steps);
        let (vals, _) = simulate(m, tape, start, &changes, t0, h, steps, 1, None, flow);
        out.push(kept(vals, changes));
    }
    out
}

/// Each requirement's counterexamples among the runs, the best first: the five runs that violate it
/// after the fewest input changes, each cut down to the fewest that still do, those as early as they
/// still do first (the fewest, then the earliest), then as they were (a change moved early can violate
/// it in the step's Euler only, not in the simulator's run); none where no run violates it.
#[allow(clippy::too_many_arguments)]
/// `high`: by requirement, a Within's Trigger high at the instant before t0 (after a run: no rise at its start).
#[allow(clippy::too_many_arguments)]
pub fn falsify(m: &Model, tape: &Tape, start: &[f64], runs: &[Run], reqs: &[Req], t0: f64, h: f64, steps: usize, flow: Option<&Flow>, assume: &[u32], rated: &[u32], high: &[bool]) -> Vec<Vec<Cex>> {
    reqs.iter()
        .enumerate()
        .map(|(i, r)| {
            let was = high.get(i).copied().unwrap_or(false);
            let mut found: Vec<(usize, usize, &Run)> = runs
                .iter()
                .filter_map(|run| {
                    let mut w = Watch::after(r, was);
                    // (a violation within the claim: before the step an assumption broke at, however late told)
                    let before = |at: f64| run.cut.is_none_or(|c| at < t0 + c as f64 * h - 1e-9 * h);
                    let k = run.vals.iter().enumerate().position(|(k, x)| w.see(t0 + k as f64 * h, x).is_some_and(|(at, _)| before(at)))?;
                    Some((run.changes.iter().filter(|c| c.k <= k).count(), k, run))
                })
                .collect();
            found.sort_by_key(|f| (f.0, f.1));
            let mut pairs: Vec<(Cex, Cex)> = found.iter().take(5).map(|(_, k, run)| shrink(m, tape, start, r, run.changes.iter().filter(|c| c.k <= *k).copied().collect(), t0, h, steps, flow, assume, rated, was)).collect();
            pairs.sort_by(|a, b| (a.1.changes.len(), a.1.at).partial_cmp(&(b.1.changes.len(), b.1.at)).unwrap_or(std::cmp::Ordering::Equal));
            let mut out: Vec<Cex> = vec![];
            for (cut, early) in pairs {
                for c in [early, cut] {
                    if !out.iter().any(|o| o.changes == c.changes) {
                        out.push(c);
                    }
                }
            }
            out
        })
        .collect()
}

/// Whether an instant's values break one of the assumptions (their Conditions' variables).
fn broken(assume: &[u32], x: &[f64]) -> bool {
    assume.iter().any(|&c| x[c as usize] < 0.5)
}

/// The steps a point run may take (`steps` at most): its 32 runs' values at every step kept, about a
/// gigabyte at most (a long experiment at a short Interval: its runs shorter).
pub fn run_steps(m: &Model, steps: usize) -> usize {
    steps.min(((1usize << 30) / (8 * 32 * m.vars.len().max(1))).max(100))
}

/// The fewest of `changes` that still violate `r` (delta debugging: parts left out while it stays
/// violated, the parts halved where none can be); and those moved as early as they still violate it.
// ponytail: at most 400 runs; a counterexample of hundreds of changes stays longer than it must
#[allow(clippy::too_many_arguments)]
fn shrink(m: &Model, tape: &Tape, start: &[f64], r: &Req, all: Vec<Change>, t0: f64, h: f64, steps: usize, flow: Option<&Flow>, assume: &[u32], rated: &[u32], was: bool) -> (Cex, Cex) {
    // (a Real input's value at the start kept: without it the input keeps its value from before the run,
    // maybe outside the range or the constant asked)
    // (a rate's input walking: each of its steps kept, one left out would jump past its rate)
    let (kept, mut cur): (Vec<Change>, Vec<Change>) = all.into_iter().partition(|c| (c.k == 0 && !m.vars[c.u as usize].boolean) || rated.contains(&c.u));
    // (the kept and the cut ones in the order of their steps, as a run takes them: a rate's input keeps one
    // at every step, the others among them)
    let with = |c: &[Change]| {
        let mut v = kept.iter().chain(c).copied().collect::<Vec<Change>>();
        v.sort_by_key(|x| x.k);
        v
    };
    let tries = std::cell::Cell::new(0);
    let test_in = |c: &[Change], fine: usize| -> Option<(usize, f64, String)> {
        tries.set(tries.get() + 1);
        let mut w = Watch::after(r, was);
        // (a flow exact already: no finer steps; one that breaks an assumption first no violation)
        // (a clock at every step ticks at every instant its time has passed: no substeps where one is)
        let (vals, found) = simulate(m, tape, start, &with(c), t0, h, steps, if flow.is_some() || !m.clocks.is_empty() { 1 } else { fine }, Some(&mut w), flow);
        let cut = vals.iter().position(|x| broken(assume, x));
        found.filter(|f| cut.is_none_or(|c| f.1 < t0 + c as f64 * h - 1e-9 * h))
    };
    let test = |c: &[Change]| test_in(c, 1);
    let (_, mut at, mut why) = test(&cur).unwrap_or((0, t0, String::new()));
    let mut n = 2;
    while !cur.is_empty() {
        let size = cur.len().div_ceil(n);
        let mut cut = false;
        let mut i = 0;
        while i < cur.len() {
            let rest: Vec<Change> = cur[..i].iter().chain(&cur[(i + size).min(cur.len())..]).copied().collect();
            if let Some(found) = test(&rest) {
                (_, at, why) = found;
                cur = rest;
                cut = true;
                n = (n - 1).max(2);
                break;
            }
            i += size;
        }
        if tries.get() > 400 || (!cut && size == 1) {
            break;
        }
        if !cut {
            n = (n * 2).min(cur.len());
        }
    }
    let cut = Cex { changes: with(&cur), at: (at * 1e9).round() / 1e9, why: why.clone() };
    // (each change as early as it still violates it: the time before it, and all after it with it,
    // halved while it does; in four Euler steps to a step, a change not moved into where the step's
    // one Euler step is too coarse for the plant's fastest parts)
    let fine = 4;
    if test_in(&cur, fine).is_none() {
        return (cut.clone(), cut);
    }
    for i in 0..cur.len() {
        loop {
            let prev = if i == 0 { 0 } else { cur[i - 1].k };
            let d = (cur[i].k - prev) / 2;
            if d == 0 || tries.get() > 600 {
                break;
            }
            let moved: Vec<Change> = cur.iter().enumerate().map(|(j, c)| if j >= i { Change { k: c.k - d, ..*c } } else { *c }).collect();
            match test_in(&moved, fine) {
                Some(found) => {
                    (_, at, why) = found;
                    cur = moved;
                }
                None => break,
            }
        }
    }
    (cut, Cex { changes: with(&cur), at: (at * 1e9).round() / 1e9, why })
}
