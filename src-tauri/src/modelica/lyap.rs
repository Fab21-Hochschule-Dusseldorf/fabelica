//! A nonlinear loop's Lyapunov certificate for all time (`--mo-prove --induct`): where the plant and its
//! controller are not linear (a tank's outflow √h, a controller's limits) the proof's step is Euler's,
//! x' = x + h f(x). A quadratic V(x) = (x − x*)ᵀP(x − x*) about the rest x* the inputs' middles set, P from
//! the discrete Lyapunov equation of that step linearized there, is shown to stay at most a level L at every
//! step: L at least V at the start, and for every box of the level set's bounding box and of the inputs'
//! ranges either V above L throughout, or V after the step at most L, the step in affine arithmetic over the
//! box (halved where neither, until one or the other or too many boxes). Then every state stays within the
//! level set's bounding box at every sample of every run.
use super::induct::Inputs;
use super::lti::stays;
use fabelica_prove::affine::{Aff, Tri, Val};
use fabelica_prove::model::{Kind, Model, Node, N};
use fabelica_prove::slope::Dv;
use fabelica_prove::model::{Bin, Un};
use fabelica_prove::tape::{Arith, TStep, Tape};

pub struct NlCert {
    /// the level V stays at most
    pub level: f64,
    /// the boxes it took
    pub boxes: usize,
    /// each state's and each value's asked for least and greatest at any sample of any run
    pub bounds: Vec<(u32, f64, f64)>,
    /// each Settles asked for: the steps V takes from the level down to one whose set holds U − Reference
    /// within its Tolerance, and that level; or why not
    pub settled: Vec<Result<(usize, f64), String>>,
    /// where a Settles is not shown by V's fall: a second function about the rest, of the step scaled by
    /// 1/r (r between its spectral radius and 1), that falls at least by r² a step there, and each Settles
    /// by its fall
    pub fall: Option<Box<NlCert>>,
    /// the discrete values the loop reads that change, each taken as any value within its own update's
    /// bound (a learned correction's tanh, a sampled output's limits): the value read, its bound
    pub moved: Vec<(u32, f64, f64)>,
}

impl NlCert {
    /// What it took the discrete values that change as, for a proof's needs: "" where none.
    pub fn taking(&self, m: &Model) -> String {
        self.moved.iter().map(|(v, lo, hi)| format!(", {} any value within {} … {} (its update's own bound)", m.vars[*v as usize].name, super::induct::show(*lo), super::induct::show(*hi))).collect()
    }
}

/// A Settles: its U, its Reference, its Time and its Tolerance.
pub type Settle = (u32, u32, f64, f64);

/// U − Reference among a box's values, where finite.
fn diff(vals: &[Val], u: u32, rf: u32) -> Option<Aff> {
    match (&vals[u as usize], &vals[rf as usize]) {
        (Val::A(a), Val::A(b)) => Some(a.sub(b)).filter(|e| e.finite()),
        _ => None,
    }
}

/// A Settles by V's fall, the step over a box giving V, V after it (none where not finite) and U −
/// Reference there: levels halved from the one kept down to the first whose set holds U − Reference within
/// ±tol and is kept; each band between two of them left within an equal share of the Settles' steps, V
/// falling over each of its boxes by the band's width over that share, or after the step below the band.
/// From any state within the level kept, any instant of any run, U − Reference is then within ±tol after
/// that many steps and on: the steps, and the level reached.
#[allow(clippy::type_complexity)]
fn settle(step: &dyn Fn(&[f64], &[f64]) -> Option<(Aff, Option<(Aff, Aff)>, Option<Aff>)>, lo0: &[f64], hi0: &[f64], level: f64, tol: f64, at: usize, budget: usize) -> Result<(usize, f64), String> {
    let width0: Vec<f64> = lo0.iter().zip(hi0).map(|(a, b)| (b - a).max(1e-300)).collect();
    let spent = std::cell::Cell::new(0usize);
    // (every box of the search box: skipped, passed, or halved, widest against the first box first)
    #[allow(clippy::type_complexity)]
    let search = |test: &dyn Fn(&Aff, Option<&(Aff, Aff)>, Option<&Aff>) -> Option<bool>| -> Result<(), String> {
        let mut boxes = vec![(lo0.to_vec(), hi0.to_vec(), 0usize)];
        while let Some((lo, hi, depth)) = boxes.pop() {
            spent.set(spent.get() + 1);
            if spent.get() > budget {
                return Err(format!("more than {budget} boxes"));
            }
            let mut k = None;
            if let Some((v0, v1, e)) = step(&lo, &hi) {
                match test(&v0, v1.as_ref(), e.as_ref()) {
                    Some(true) => continue,
                    Some(false) => return Err("no".into()),
                    None => {}
                }
                let read: Vec<&Aff> = std::iter::once(&v0).chain(v1.as_ref().map(|a| &a.1)).chain(e.as_ref()).collect();
                k = Some(widest(&lo, &hi, &width0, &read));
            }
            if depth >= 60 {
                return Err("no".into());
            }
            let k = k.unwrap_or_else(|| widest(&lo, &hi, &width0, &[]));
            let mid = 0.5 * (lo[k] + hi[k]);
            let (mut hi_a, mut lo_b) = (hi.clone(), lo.clone());
            hi_a[k] = mid;
            lo_b[k] = mid;
            boxes.push((lo, hi_a, depth + 1));
            boxes.push((lo_b, hi, depth + 1));
        }
        Ok(())
    };
    // (levels halved from the one kept down to the first whose set holds U − Reference within ±tol)
    let within = |l: f64| search(&|v0, _, e| (v0.lo() > l || e.is_some_and(|e| e.lo() >= -tol && e.hi() <= tol)).then_some(true));
    let mut levels = vec![level];
    loop {
        let l = *levels.last().unwrap_or(&level);
        match within(l) {
            Ok(()) => break,
            Err(e) if e != "no" => return Err(e),
            Err(_) if levels.len() > 30 => return Err(format!("no level of V down to {} whose set holds U − Reference within ±{}", super::induct::show(l), super::induct::show(tol))),
            Err(_) => levels.push(0.5 * l),
        }
    }
    let inner = *levels.last().unwrap_or(&level);
    let bands = levels.len() - 1;
    let share = if bands == 0 { at } else { at / bands };
    if share == 0 {
        return Err(format!("{bands} halvings of V to a level whose set holds U − Reference within ±{}, more than its Time's {at} steps", super::induct::show(tol)));
    }
    // (in one pass over the boxes: the inner level's set kept, a box in it within ±tol with V after the step
    // within it or falling; each band left within its share, V falling by its width over the share over each
    // box in it, or below it after the step; what a box no halving decides misses)
    let why = std::cell::RefCell::new(String::new());
    let ok = search(&|v0, v1, e| {
        if v0.lo() > level {
            return Some(true);
        }
        if v0.lo() <= inner && !(e.is_some_and(|e| e.lo() >= -tol && e.hi() <= tol) && v1.is_some_and(|(v1, dv)| v1.hi() <= inner || dv.hi() <= 0.0)) {
            *why.borrow_mut() = format!("V's set at {} holds U − Reference within ±{}, but a step leads out of it (the inputs push V up there)", super::induct::show(inner), super::induct::show(tol));
            return None;
        }
        for i in 0..bands {
            let (top, low) = (levels[i], levels[i + 1]);
            let fall = (top - low) / share as f64;
            if v0.lo() <= top && v0.hi() > low && !v1.is_some_and(|(v1, dv)| v1.hi() <= low || dv.hi() <= -fall) {
                *why.borrow_mut() = format!("V does not fall from {} to {} within {share} steps", super::induct::show(top), super::induct::show(low));
                return None;
            }
        }
        Some(true)
    });
    match ok {
        Ok(()) => Ok((if bands == 0 { 0 } else { share * bands }, inner)),
        Err(e) if e != "no" => Err(e),
        Err(_) => Err(why.into_inner()),
    }
}

/// A value before a step, after it, and its change, each in affine arithmetic: the change by an identity
/// where the operation has one (Δ(a ± b) = Δa ± Δb, Δ(ab) = a₀Δb + Δa·b₁, Δ(a/b) = (Δa − q₁Δb)/b₀,
/// Δa² = Δa(a₀ + a₁), Δ√a = Δa/(√a₀ + √a₁)) and narrowed by after − before, else after − before: V's
/// change over a box about as small as the step, not lost in the errors of V before and of V after.
#[derive(Clone)]
enum Dif {
    A(Aff, Aff, Aff),
    B(Tri, Tri),
}

impl Dif {
    fn vals(&self) -> (Val, Val) {
        match self {
            Dif::A(a0, a1, _) => (Val::A(a0.clone()), Val::A(a1.clone())),
            Dif::B(t0, t1) => (Val::B(*t0), Val::B(*t1)),
        }
    }
    /// from the values before and after, and the change by an identity if there is one
    fn of(v0: Val, v1: Val, d: Option<Aff>) -> Dif {
        match (v0, v1) {
            (Val::A(a0), Val::A(a1)) => {
                let whole = a1.sub(&a0);
                let d = match d.filter(|d| d.finite()) {
                    Some(d) => d.bound((whole.lo(), whole.hi())),
                    None => whole,
                };
                Dif::A(a0, a1, d)
            }
            (v0, v1) => Dif::B(v0.tri(), v1.tri()),
        }
    }
}

impl Arith for Dif {
    fn konst(x: f64) -> Self {
        Dif::A(Aff::konst(x), Aff::konst(x), Aff::konst(0.0))
    }
    fn boolean(b: bool) -> Self {
        let t = if b { Tri::T } else { Tri::F };
        Dif::B(t, t)
    }
    fn un(o: Un, a: &Self) -> Self {
        let (a0, a1) = a.vals();
        let (r0, r1) = (Val::un(o, &a0), Val::un(o, &a1));
        let d = match (o, a, &r0, &r1) {
            (Un::Neg, Dif::A(_, _, da), _, _) => Some(da.scale(-1.0)),
            // (a root's argument above 0 before and after: below it the root is taken from 0)
            (Un::Sqrt, Dif::A(x0, x1, da), Val::A(s0), Val::A(s1)) if x0.lo() > 0.0 && x1.lo() > 0.0 => Some(da.div(&s0.add(s1))),
            _ => None,
        };
        Dif::of(r0, r1, d)
    }
    fn bin(o: Bin, a: &Self, b: &Self) -> Self {
        let ((a0, a1), (b0, b1)) = (a.vals(), b.vals());
        let (r0, r1) = (Val::bin(o, &a0, &b0), Val::bin(o, &a1, &b1));
        let d = match (a, b, &r0, &r1) {
            (Dif::A(x0, x1, dx), Dif::A(y0, y1, dy), Val::A(q0), Val::A(q1)) => match o {
                Bin::Add => Some(dx.add(dy)),
                Bin::Sub => Some(dx.sub(dy)),
                Bin::Mul => Some(x0.mul(dy).add(&dx.mul(y1))),
                Bin::Div => Some(dx.sub(&q1.mul(dy)).div(y0)),
                Bin::Pow if y0.is_const() && y1 == y0 && y0.c == 2.0 => Some(dx.mul(&x0.add(x1))),
                Bin::Pow if y0.is_const() && y1 == y0 && y0.c == 0.5 && x0.lo() > 0.0 && x1.lo() > 0.0 => Some(dx.div(&q0.add(q1))),
                _ => None,
            },
            _ => None,
        };
        Dif::of(r0, r1, d)
    }
    fn ite(c: &Self, a: &Self, b: &Self) -> Self {
        match c {
            Dif::B(Tri::T, Tri::T) => a.clone(),
            Dif::B(Tri::F, Tri::F) => b.clone(),
            _ => {
                let ((c0, c1), (a0, a1), (b0, b1)) = (c.vals(), a.vals(), b.vals());
                Dif::of(Val::ite(&c0, &a0, &b0), Val::ite(&c1, &a1, &b1), None)
            }
        }
    }
}

/// The dimension of a box to halve: the widest against the first box among those the values a test reads
/// depend on (halving one they do not depend on narrows nothing), else among all.
fn widest(lo: &[f64], hi: &[f64], width0: &[f64], read: &[&Aff]) -> usize {
    let used = |k: usize| read.iter().any(|a| a.t.iter().any(|p| p.0 as usize == k));
    let rel = |k: &usize| (hi[*k] - lo[*k]) / width0[*k];
    let any = (0..lo.len()).any(used);
    (0..lo.len()).filter(|k| !any || used(*k)).max_by(|a, b| rel(a).total_cmp(&rel(b))).unwrap_or(0)
}

/// The tape over the variables' values `vals` starts with: every variable's value, those held through a
/// step kept.
fn run_tape<T: Arith>(m: &Model, tape: &Tape, held: &std::collections::HashSet<u32>, mut vals: Vec<T>) -> Vec<T> {
    let mut nv = vec![T::konst(0.0); m.nodes.len()];
    for st in &tape.steps {
        if let TStep::Assign { seg, var, value } = st {
            fabelica_prove::tape::run(m, seg, &mut nv, &vals);
            if !held.contains(var) {
                vals[*var as usize] = nv[value.0 as usize].clone();
            }
        }
    }
    vals
}

fn solve(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = a.len();
    let mut m: Vec<Vec<f64>> = a.iter().zip(b).map(|(r, x)| r.iter().copied().chain([*x]).collect()).collect();
    for c in 0..n {
        let p = (c..n).max_by(|i, j| m[*i][c].abs().total_cmp(&m[*j][c].abs()))?;
        if m[p][c].abs() < 1e-300 {
            return None;
        }
        m.swap(c, p);
        for r in 0..n {
            if r != c {
                let f = m[r][c] / m[c][c];
                for k in c..=n {
                    m[r][k] -= f * m[c][k];
                }
            }
        }
    }
    Some((0..n).map(|i| m[i][n] / m[i][i]).collect())
}

/// P = Lᵀ… lower L with P = L Lᵀ; none where P is not positive definite.
fn cholesky(p: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = p.len();
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let s: f64 = p[i][j] - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            if i == j {
                if !(s > 0.0) {
                    return None;
                }
                l[i][i] = s.sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    Some(l)
}

/// A value asked for reads only the loop's states, its varied inputs, constants and discrete values that
/// stay: no time, no free Boolean, no count; else none of the certificate's bounds for it.
fn reads_ok(m: &Model, inp: &Inputs, held: &std::collections::HashSet<u32>, src: &std::collections::HashMap<u32, N>, pn: &[f64], u: u32) -> bool {
    let varied_input = |v: u32| inp.free.contains(&v) || inp.constant.iter().chain(&inp.ranges).any(|w| w.0 == v) || m.free_values.iter().any(|f| f.0 == v);
    let decided = |c: N| -> Option<bool> { Some(pn[c.0 as usize] != 0.0) };
    let mut memo = Default::default();
    let (mut stack, mut seen) = (vec![u], std::collections::HashSet::new());
    while let Some(w) = stack.pop() {
        if !seen.insert(w) {
            continue;
        }
        let var = &m.vars[w as usize];
        let ok = match var.kind {
            Kind::State => true,
            Kind::Time => false,
            Kind::Input => !(var.boolean && inp.free.contains(&w)) && !m.free_values.iter().any(|f| f.0 == w),
            Kind::Pre => m.pre.iter().find(|p| p.0 == w).is_some_and(|p| stays(m, src, p.1, &varied_input, &decided, &mut memo)),
            _ if held.contains(&w) => stays(m, src, w, &varied_input, &decided, &mut memo),
            _ => match src.get(&w) {
                None => false,
                Some(&n0) => {
                    let mut ns = vec![n0];
                    let mut nseen = std::collections::HashSet::new();
                    while let Some(x) = ns.pop() {
                        if !nseen.insert(x) {
                            continue;
                        }
                        match m.node(x) {
                            Node::Var(v) => stack.push(v),
                            Node::Un(_, a) => ns.push(a),
                            Node::Bin(_, a, b) => ns.extend([a, b]),
                            Node::Ite(c, a, b) => ns.extend([c, a, b]),
                            Node::Num(_) | Node::Bool(_) => {}
                        }
                    }
                    true
                }
            },
        };
        if !ok {
            return false;
        }
    }
    true
}

/// What a Lyapunov certificate stands on: the derivatives' cone reads no time, no free Boolean, no pre() of a
/// continuous variable, no discrete value that changes; no loop of equations. The values held through a
/// step, each unknown's assignment, every node's value at the start and every variable's.
#[allow(clippy::type_complexity)]
fn steady(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64]) -> Result<(std::collections::HashSet<u32>, std::collections::HashMap<u32, N>, Vec<f64>, Vec<f64>, Vec<(u32, f64, f64)>), String> {
    let varied: Vec<(u32, f64, f64)> = inp.constant.iter().chain(&inp.ranges).copied().collect();
    let held: std::collections::HashSet<u32> = m.pre.iter().map(|p| p.1).collect();
    let mut src: std::collections::HashMap<u32, N> = Default::default();
    for st in &tape.steps {
        match st {
            TStep::Assign { var, value, .. } => {
                src.insert(*var, *value);
            }
            TStep::Loop(_) => return Err("a loop of equations: not by a Lyapunov function yet".into()),
        }
    }
    // (the values at the start, a point: a Boolean decided there; a discrete value the dynamics read must
    // stay, a free Boolean they read is a mode)
    let mut pt: Vec<f64> = start.to_vec();
    let mut pn = vec![0.0f64; m.nodes.len()];
    for st in &tape.steps {
        if let TStep::Assign { seg, var, value } = st {
            fabelica_prove::tape::run(m, seg, &mut pn, &pt);
            if !held.contains(var) {
                pt[*var as usize] = pn[value.0 as usize];
            }
        }
    }
    let decided = |c: N| -> Option<bool> { Some(pn[c.0 as usize] != 0.0) };
    let varied_input = |v: u32| inp.free.contains(&v) || varied.iter().any(|w| w.0 == v) || m.free_values.iter().any(|f| f.0 == v);
    let mut memo = Default::default();
    let mut seen = std::collections::HashSet::new();
    let mut moved: Vec<(u32, f64, f64)> = vec![];
    let mut stack: Vec<N> = m.states.iter().filter_map(|(_, d)| src.get(d).copied()).collect();
    while let Some(x) = stack.pop() {
        if !seen.insert(x) {
            continue;
        }
        match m.node(x) {
            Node::Var(v) => {
                let var = &m.vars[v as usize];
                if var.kind == Kind::Time {
                    return Err("the derivatives read the time".into());
                }
                if var.boolean && var.kind == Kind::Input && inp.free.contains(&v) {
                    return Err(format!("{} changes the dynamics (a mode)", var.name));
                }
                if m.free_values.iter().any(|f| f.0 == v) {
                    return Err(format!("{}: pre() of a continuous variable, any value, read by the loop", var.name));
                }
                if var.kind == Kind::Pre || held.contains(&v) {
                    let now = if var.kind == Kind::Pre { m.pre.iter().find(|p| p.0 == v).map_or(v, |p| p.1) } else { v };
                    if !stays(m, &src, now, &varied_input, &decided, &mut memo) && !moved.iter().any(|w| w.0 == v) {
                        // (a number its own update bounds whatever the loop's values: a disturbance within
                        // that bound, not a mode)
                        match (!var.boolean && src.contains_key(&now)).then(|| own_bound(m, tape, now, start)).flatten() {
                            Some((lo, hi)) => moved.push((v, lo, hi)),
                            None => return Err(format!("{}: a discrete value the dynamics read that changes (a mode)", m.vars[now as usize].name)),
                        }
                    }
                } else if var.kind == Kind::Unknown {
                    if let Some(&s) = src.get(&v) {
                        stack.push(s);
                    }
                }
            }
            Node::Un(_, a) => stack.push(a),
            Node::Bin(_, a, b) => stack.extend([a, b]),
            Node::Ite(c, a, b) => stack.extend([c, a, b]),
            Node::Num(_) | Node::Bool(_) => {}
        }
    }
    Ok((held, src, pn, pt, moved))
}

/// A discrete value's bound by its own update, whatever every other value (each "any" as the rest of
/// the proof takes it, ±1e12; a Boolean either): its own value from the start's on, widened until its
/// update stays within; none where not finite.
fn own_bound(m: &Model, tape: &Tape, now: u32, start: &[f64]) -> Option<(f64, f64)> {
    let big = 1e12;
    let pre: Vec<u32> = m.pre.iter().filter(|p| p.1 == now).map(|p| p.0).chain([now]).collect();
    let mut b = (start[now as usize], start[now as usize]);
    for _ in 0..8 {
        let mut k = 0u32;
        let mut sym = |lo: f64, hi: f64| {
            k += 1;
            Val::A(Aff::sym(0.5 * (lo + hi), k, 0.5 * (hi - lo)))
        };
        let mut vals: Vec<Val> = m.vars.iter().map(|v| if v.boolean { Val::B(Tri::U) } else { sym(-big, big) }).collect();
        // (the value held exactly in [b.0, b.1]: its form clipped there, its range those two numbers, not a rounding
        // wider, so that an update that keeps it is seen to)
        for &w in &pre {
            k += 1;
            vals[w as usize] = Val::A(Aff::sym(0.5 * (b.0 + b.1), k, (0.5 * (b.1 - b.0)).max(0.0) * (1.0 + 1e-12) + f64::MIN_POSITIVE).bound(b));
        }
        let mut nv = vec![Val::A(Aff::konst(0.0)); m.nodes.len()];
        let mut r = None;
        for st in &tape.steps {
            if let TStep::Assign { seg, var, value } = st {
                fabelica_prove::tape::run(m, seg, &mut nv, &vals);
                if *var == now {
                    r = Some(nv[value.0 as usize].clone());
                    break;
                }
                if !pre.contains(var) {
                    vals[*var as usize] = nv[value.0 as usize].clone();
                }
            }
        }
        let Some(Val::A(r)) = r else { return None };
        let (lo, hi) = (r.lo(), r.hi());
        if !(lo.is_finite() && hi.is_finite() && lo.abs() < 1e11 && hi.abs() < 1e11) {
            return None;
        }
        // (within it: kept; else the hull, a little wider, asked again: a drift found as such, not taken for the
        // engine's rounding)
        if lo >= b.0 && hi <= b.1 {
            return Some(b);
        }
        let w = 1e-9 * lo.abs().max(hi.abs()).max(1.0);
        b = (b.0.min(lo) - w, b.1.max(hi) + w);
    }
    None
}

/// Whether a Lyapunov function can stand for the loop at all (no time read, no mode, no loop of equations),
/// or why not.
pub fn stands(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64]) -> Result<(), String> {
    steady(m, tape, inp, start).map(|_| ())
}

/// A Lyapunov function given (a LyapunovFunction block): V, a variable of the model's, at most `level`
/// kept by every step. A search box the runs' states span, widened by half their span each side, and
/// the inputs' ranges, in boxes: each above the level throughout; or V after the step within it, or
/// falling over the box, and the step within the search box (a V with more than one hollow below the
/// level cannot be jumped across). The step Euler's, or the flow's `gamma` where it is exact in one
/// mode. Then every state stays in the boxes not above the level: their hull its bounds.
#[allow(clippy::too_many_arguments)]
pub fn given(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64], h: f64, v: u32, level: f64, gamma: Option<&Vec<Vec<f64>>>, samples: &[&Vec<f64>], settles: &[Settle]) -> Result<NlCert, String> {
    let n = m.states.len();
    if n == 0 {
        return Err("no states".into());
    }
    if n > 30 {
        return Err(format!("{n} states, more than 30: not by a Lyapunov function's boxes"));
    }
    let (held, src, pn, _, moved) = steady(m, tape, inp, start)?;
    let varied: Vec<(u32, f64, f64, bool)> = inp.constant.iter().map(|r| (r.0, r.1, r.2, true)).chain(inp.ranges.iter().chain(&moved).map(|r| (r.0, r.1, r.2, false))).collect();
    let nl = varied.len();
    // (V of the loop's values only: one that reads the time, a free Boolean or a value that changes beside
    // the loop would be judged by the boxes at its start value)
    if !reads_ok(m, inp, &held, &src, &pn, v) {
        return Err("its V reads a value that changes beside the loop (the time, a free Boolean, a count, pre() of a continuous variable)".into());
    }
    // (the states sheared along the rest the inputs constant through a run move, x = x* + S(w − w*) + δ with
    // S = −A⁻¹B there, the boxes over δ and the inputs: a level set about a rest that moves with a set point
    // is then a straight tube, not a slanted one that axis-parallel boxes cover only by the million; no shear
    // without such an input or without a rest)
    let wmid: Vec<f64> = varied.iter().map(|w| 0.5 * (w.1 + w.2)).collect();
    let consts: Vec<usize> = (0..nl).filter(|l| varied[*l].3).collect();
    #[allow(clippy::type_complexity)]
    let shear: Option<(Vec<f64>, Vec<Vec<f64>>)> = if consts.is_empty() {
        None
    } else {
        let v3: Vec<(u32, f64, f64)> = varied.iter().map(|w| (w.0, w.1, w.2)).collect();
        rest(m, tape, &held, start, &v3).ok().and_then(|(xr, ja)| {
            let a: Vec<Vec<f64>> = ja.iter().map(|r| r[..n].to_vec()).collect();
            let cols: Option<Vec<Vec<f64>>> = (0..nl).map(|l| if varied[l].3 { solve(&a, &ja.iter().map(|r| -r[n + l]).collect::<Vec<_>>()) } else { Some(vec![0.0; n]) }).collect();
            cols.filter(|c| c.iter().flatten().all(|x| x.is_finite())).map(|c| (xr, (0..n).map(|j| (0..nl).map(|l| c[l][j]).collect()).collect()))
        })
    };
    // (δ of a state at x, the inputs at w; how far δ of one x spreads over the constant inputs' ranges; x at
    // a box's middle)
    let off = |j: usize, x: f64, w: &dyn Fn(usize) -> f64| -> f64 {
        match &shear {
            None => x,
            Some((xr, s)) => x - xr[j] - consts.iter().map(|&l| s[j][l] * (w(l) - wmid[l])).sum::<f64>(),
        }
    };
    let spread = |j: usize| -> f64 {
        match &shear {
            None => 0.0,
            Some((_, s)) => consts.iter().map(|&l| s[j][l].abs() * 0.5 * (varied[l].2 - varied[l].1)).sum(),
        }
    };
    let xmid = |lo: &[f64], hi: &[f64], j: usize| -> f64 {
        let d = 0.5 * (lo[j] + hi[j]);
        match &shear {
            None => d,
            Some((xr, s)) => xr[j] + d + consts.iter().map(|&l| s[j][l] * (0.5 * (lo[n + l] + hi[n + l]) - wmid[l])).sum::<f64>(),
        }
    };
    let label = |j: usize| -> String {
        let name = &m.vars[m.states[j].0 as usize].name;
        if shear.is_some() {
            format!("{name} off its rest")
        } else {
            name.clone()
        }
    };
    // (the search box: the runs' states and the start, widened by their span each side: a level set reaches
    // beyond what the runs did)
    let x0: Vec<f64> = m.states.iter().map(|(x, _)| start[*x as usize]).collect();
    let mut lo0: Vec<f64> = (0..n).map(|j| off(j, x0[j], &|l| wmid[l]) - spread(j)).collect();
    let mut hi0: Vec<f64> = (0..n).map(|j| off(j, x0[j], &|l| wmid[l]) + spread(j)).collect();
    let (start_lo, start_hi) = (lo0.clone(), hi0.clone());
    let (mut xlo, mut xhi) = (x0.clone(), x0.clone());
    for smp in samples {
        for (j, (x, _)) in m.states.iter().enumerate() {
            let y = smp[*x as usize];
            if y.is_finite() {
                let d = off(j, y, &|l| Some(smp[varied[l].0 as usize]).filter(|w| w.is_finite()).unwrap_or(wmid[l]));
                lo0[j] = lo0[j].min(d);
                hi0[j] = hi0[j].max(d);
                xlo[j] = xlo[j].min(y);
                xhi[j] = xhi[j].max(y);
            }
        }
    }
    for j in 0..n {
        let pad = (hi0[j] - lo0[j]) + 1e-6 * lo0[j].abs().max(hi0[j].abs()).max(1.0);
        lo0[j] -= pad;
        hi0[j] += pad;
        // (not past 0 where the runs stay on one side of it: a level, a concentration, V's root of it; δ's
        // bound that keeps x on that side for every constant input, the start kept within)
        if xlo[j] >= 0.0 {
            lo0[j] = lo0[j].max(off(j, 0.0, &|l| wmid[l]) + spread(j)).min(start_lo[j]);
        }
        if xhi[j] <= 0.0 {
            hi0[j] = hi0[j].min(off(j, 0.0, &|l| wmid[l]) - spread(j)).max(start_hi[j]);
        }
    }
    // (the tape over states and inputs as affine forms: every variable's value)
    let run = |xs: &[Aff], ws: &[Aff]| -> Vec<Val> {
        let mut vals: Vec<Val> = (0..m.vars.len()).map(|i| if m.vars[i].boolean { Val::B(if start[i] != 0.0 { Tri::T } else { Tri::F }) } else { Val::A(Aff::konst(start[i])) }).collect();
        for (j, (x, _)) in m.states.iter().enumerate() {
            vals[*x as usize] = Val::A(xs[j].clone());
        }
        for (l, w) in varied.iter().enumerate() {
            vals[w.0 as usize] = Val::A(ws[l].clone());
        }
        run_tape(m, tape, &held, vals)
    };
    // (the same over a step: each value before, after and its change)
    let run_step = |xs: &[Aff], next: &[Aff], dx: &[Aff], ws: &[Aff], ws1: &[Aff]| -> Vec<Dif> {
        let mut vals: Vec<Dif> = (0..m.vars.len()).map(|i| if m.vars[i].boolean { Dif::boolean(start[i] != 0.0) } else { Dif::konst(start[i]) }).collect();
        for (j, (x, _)) in m.states.iter().enumerate() {
            vals[*x as usize] = Dif::A(xs[j].clone(), next[j].clone(), dx[j].clone());
        }
        for (l, w) in varied.iter().enumerate() {
            vals[w.0 as usize] = Dif::A(ws[l].clone(), ws1[l].clone(), ws1[l].sub(&ws[l]));
        }
        run_tape(m, tape, &held, vals)
    };
    let aff = |x: &Val| -> Option<Aff> { if let Val::A(a) = x { a.finite().then(|| a.clone()) } else { None } };
    // (V over a box; after the step, V and the next states: the inputs constant through a run the same,
    // those new at each step anew)
    #[allow(clippy::type_complexity)]
    let step = |lo: &[f64], hi: &[f64], sheared: bool| -> Option<(Aff, Option<(Aff, Aff, Vec<Aff>)>, Vec<Val>)> {
        let sym = |k: usize| Aff::sym(0.5 * (lo[k] + hi[k]), k as u32, 0.5 * (hi[k] - lo[k]));
        let ws: Vec<Aff> = (0..nl).map(|l| sym(n + l)).collect();
        // (x from δ, or δ from x with the sign −1: along the rest the constant inputs move)
        let along = |d: &[Aff], sign: f64| -> Vec<Aff> {
            match (&shear, sheared) {
                (Some((xr, s)), true) => (0..n).map(|j| consts.iter().fold(d[j].shift(sign * xr[j]), |acc, &l| Aff::lin(1.0, &acc, sign * s[j][l], &ws[l].shift(-wmid[l]), 0.0))).collect(),
                _ => d.to_vec(),
            }
        };
        let xs: Vec<Aff> = along(&(0..n).map(sym).collect::<Vec<_>>(), 1.0);
        let vals = run(&xs, &ws);
        let v0 = aff(&vals[v as usize])?;
        let f: Option<Vec<Aff>> = m.states.iter().map(|(_, d)| aff(&vals[*d as usize])).collect();
        // (the states' change over the step: Euler's, or the flow's)
        let dx: Option<Vec<Aff>> = f.map(|f| {
            (0..n)
                .map(|j| match gamma {
                    Some(g) => (0..n).fold(Aff::konst(0.0), |acc, k| Aff::lin(1.0, &acc, g[j][k], &f[k], 0.0)),
                    None => f[j].scale(h),
                })
                .collect()
        });
        // (V after the step and its change, finite; the states after it as δ)
        let after = dx.and_then(|dx| {
            let next: Vec<Aff> = (0..n).map(|j| xs[j].add(&dx[j])).collect();
            let ws1: Vec<Aff> = (0..nl).map(|l| if varied[l].3 { ws[l].clone() } else { Aff::sym(0.5 * (varied[l].1 + varied[l].2), (n + nl + l) as u32, 0.5 * (varied[l].2 - varied[l].1)) }).collect();
            let rs = run_step(&xs, &next, &dx, &ws, &ws1);
            match &rs[v as usize] {
                Dif::A(_, v1, dv) if v1.finite() && dv.finite() => Some((v1.clone(), dv.clone(), along(&next, -1.0))),
                _ => None,
            }
        });
        Some((v0, after, vals))
    };
    // (a function given, asked for: some 3·10⁸ node evaluations, five times the automatic one's, three
    // million boxes at most)
    let total = (300_000_000 / m.nodes.len().max(1)).clamp(10_000, 3_000_000);
    // (V at the start, for every value of the inputs, their boxes split: the start within the level)
    {
        let mut boxes = vec![(x0.iter().copied().chain(varied.iter().map(|w| w.1)).collect::<Vec<f64>>(), x0.iter().copied().chain(varied.iter().map(|w| w.2)).collect::<Vec<f64>>(), 0usize)];
        while let Some((lo, hi, depth)) = boxes.pop() {
            let v0 = step(&lo, &hi, false).ok_or("V not finite at the start")?.0;
            if v0.hi() <= level {
                continue;
            }
            if depth >= 20 || nl == 0 {
                let at: Vec<String> = varied.iter().enumerate().map(|(l, w)| format!("{} = {}", m.vars[w.0 as usize].name, super::induct::show(0.5 * (lo[n + l] + hi[n + l])))).collect();
                let at = if at.is_empty() { String::new() } else { format!(" with {}", at.join(", ")) };
                return Err(format!("V at the start up to {}{at}, above its Level {}", super::induct::show(v0.hi()), super::induct::show(level)));
            }
            let k = (n..n + nl).max_by(|a, b| (hi[*a] - lo[*a]).abs().total_cmp(&(hi[*b] - lo[*b]).abs())).unwrap_or(n);
            let mid = 0.5 * (lo[k] + hi[k]);
            let (mut hi_a, mut lo_b) = (hi.clone(), lo.clone());
            hi_a[k] = mid;
            lo_b[k] = mid;
            boxes.push((lo, hi_a, depth + 1));
            boxes.push((lo_b, hi, depth + 1));
        }
    }
    // (a step that leaves the search box grows it that side by its width, four times at most: a level set
    // reaches where the runs did not)
    let mut count = 0usize;
    let mut grown = 0;
    let (a, b, vlo) = loop {
        let blo: Vec<f64> = lo0.iter().copied().chain(varied.iter().map(|w| w.1)).collect();
        let bhi: Vec<f64> = hi0.iter().copied().chain(varied.iter().map(|w| w.2)).collect();
        let width0: Vec<f64> = blo.iter().zip(&bhi).map(|(a, b)| (b - a).max(1e-300)).collect();
        let mut boxes = vec![(blo.clone(), bhi.clone(), 0usize)];
        let mut hull = None::<(Vec<f64>, Vec<f64>)>;
        let mut vlo = f64::INFINITY;
        let mut failed = None;
        while let Some((lo, hi, depth)) = boxes.pop() {
            count += 1;
            if count > total {
                return Err(format!("more than {total} boxes"));
            }
            // (V not finite over the box, a root of a value below 0 at its edge: halved as where undecided)
            let st = step(&lo, &hi, true);
            if st.as_ref().is_some_and(|s| s.0.lo() > level) {
                continue;
            }
            let mut out = None::<(usize, bool, String)>;
            let mut read: Vec<&Aff> = vec![];
            if let Some((v0, Some((v1, dv, next)), vals)) = &st {
                // (what fails: the states that leave the search box, V's level)
                let vfail = !(v1.hi() <= level || dv.hi() <= 0.0);
                read = next.iter().enumerate().filter(|(j, x)| x.lo() < blo[*j] || x.hi() > bhi[*j]).map(|(_, x)| x).chain(if vfail { vec![v0, dv] } else { vec![] }).collect();
                let leaves = next.iter().enumerate().find(|(j, x)| x.lo() < blo[*j] || x.hi() > bhi[*j]);
                out = leaves.map(|(j, x)| (j, x.hi() > bhi[j], format!("{} to {} … {}, the search box {} … {}", label(j), super::induct::show(x.lo()), super::induct::show(x.hi()), super::induct::show(blo[j]), super::induct::show(bhi[j]))));
                if leaves.is_none() && (v1.hi() <= level || dv.hi() <= 0.0) {
                    vlo = vlo.min(v0.lo());
                    // (the states' values over the box: its corners, or x over δ and the inputs)
                    let (xl, xh): (Vec<f64>, Vec<f64>) = match &shear {
                        None => (lo[..n].to_vec(), hi[..n].to_vec()),
                        Some(_) => (0..n).map(|j| aff(&vals[m.states[j].0 as usize]).map_or((f64::NEG_INFINITY, f64::INFINITY), |a| (a.lo(), a.hi()))).unzip(),
                    };
                    hull = Some(match hull {
                        None => (xl, xh),
                        Some((a, b)) => ((0..n).map(|j| a[j].min(xl[j])).collect(), (0..n).map(|j| b[j].max(xh[j])).collect()),
                    });
                    continue;
                }
            }
            if depth >= 60 {
                let at = (0..n).map(|j| format!("{} = {}", m.vars[m.states[j].0 as usize].name, super::induct::show(xmid(&lo, &hi, j)))).collect::<Vec<_>>().join(", ");
                if st.is_none() {
                    return Err(format!("V not finite at {at}"));
                }
                failed = Some((at, out));
                break;
            }
            let k = widest(&lo, &hi, &width0, &read);
            let mid = 0.5 * (lo[k] + hi[k]);
            let (mut hi_a, mut lo_b) = (hi.clone(), lo.clone());
            hi_a[k] = mid;
            lo_b[k] = mid;
            boxes.push((lo, hi_a, depth + 1));
            boxes.push((lo_b, hi, depth + 1));
        }
        match failed {
            None => break hull.map(|(a, b)| (a, b, vlo)).ok_or("no box of the search box within the Level")?,
            Some((_, Some((j, up, _)))) if grown < 4 => {
                grown += 1;
                let w = hi0[j] - lo0[j];
                if up {
                    hi0[j] += w;
                } else {
                    lo0[j] -= w;
                }
            }
            Some((at, out)) => return Err(format!("a step from {at} {}", match out { Some((_, _, o)) => format!("leaves the search box the runs span, widened by their span each side and grown {grown} times: {o}"), None => "takes V above its Level".into() })),
        }
    };
    let pad = |lo: f64, hi: f64| {
        let r = 1e-6 * (lo.abs().max(hi.abs()) + (hi - lo)).max(1e-12);
        (lo - r, hi + r)
    };
    // (V itself at most its level: a fact beside its boxes' bounds)
    let bounds = (0..n).map(|j| (m.states[j].0, pad(a[j], b[j]))).chain(std::iter::once((v, (pad(vlo, level).0, level)))).map(|(x, (lo, hi))| (x, lo, hi)).collect();
    // (each Settles by V's fall over the search box the level was kept in)
    let blo: Vec<f64> = lo0.iter().copied().chain(varied.iter().map(|w| w.1)).collect();
    let bhi: Vec<f64> = hi0.iter().copied().chain(varied.iter().map(|w| w.2)).collect();
    let settled = settles
        .iter()
        .map(|&(u, rf, time, tol)| {
            if !(reads_ok(m, inp, &held, &src, &pn, u) && reads_ok(m, inp, &held, &src, &pn, rf)) {
                return Err("its U or its Reference reads a value that changes beside the loop (the time, a free Boolean, a count)".to_string());
            }
            let st = |lo: &[f64], hi: &[f64]| step(lo, hi, true).map(|(v0, after, vals)| (v0, after.map(|a| (a.0, a.1)), diff(&vals, u, rf)));
            settle(&st, &blo, &bhi, level, tol, (time / h - 1e-9).ceil().max(0.0) as usize, total)
        })
        .collect();
    Ok(NlCert { level, boxes: count, bounds, settled, fall: None, moved })
}

/// The rest the varied inputs' middles set, Newton's from the start, and the derivatives' slopes there
/// against the states and the varied inputs.
#[allow(clippy::type_complexity)]
fn rest(m: &Model, tape: &Tape, held: &std::collections::HashSet<u32>, start: &[f64], varied: &[(u32, f64, f64)]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String> {
    let (n, nl) = (m.states.len(), varied.len());
    // (the derivatives and their slopes at a point: states x, the varied inputs at w, the rest at the start)
    let nv_ = n + nl;
    let slope_at = |x: &[f64], w: &[f64]| -> Option<(Vec<f64>, Vec<Vec<f64>>)> {
        let mut vals: Vec<Dv> = (0..m.vars.len())
            .map(|i| {
                let var = &m.vars[i];
                if var.boolean {
                    Dv::B(if start[i] != 0.0 { Tri::T } else { Tri::F })
                } else {
                    Dv::konst_i((start[i], start[i]))
                }
            })
            .collect();
        for (j, (s, _)) in m.states.iter().enumerate() {
            vals[*s as usize] = Dv::var((x[j], x[j]), j, nv_);
        }
        for (l, w0) in varied.iter().enumerate() {
            vals[w0.0 as usize] = Dv::var((w[l], w[l]), n + l, nv_);
        }
        let mut nv = vec![Dv::konst_i((0.0, 0.0)); m.nodes.len()];
        for st in &tape.steps {
            if let TStep::Assign { seg, var, value } = st {
                fabelica_prove::tape::run(m, seg, &mut nv, &vals);
                let mut d = nv[value.0 as usize].clone();
                if held.contains(var) && !m.vars[*var as usize].boolean {
                    d = Dv::konst_i(d.value());
                }
                // (a discrete value taken as varied: as given)
                if !varied.iter().any(|w| w.0 == *var) {
                    vals[*var as usize] = d;
                }
            }
        }
        let mut f = vec![0.0; n];
        let mut j = vec![vec![0.0; nv_]; n];
        for (i, (_, d)) in m.states.iter().enumerate() {
            let v = vals[*d as usize].value();
            let g = vals[*d as usize].grad(nv_);
            if !(v.0.is_finite() && v.1.is_finite()) {
                return None;
            }
            f[i] = 0.5 * (v.0 + v.1);
            for c in 0..nv_ {
                j[i][c] = 0.5 * (g[c].0 + g[c].1);
            }
        }
        Some((f, j))
    };
    // (the rest the inputs' middles set: Newton from the start)
    let wmid: Vec<f64> = varied.iter().map(|w| 0.5 * (w.1 + w.2)).collect();
    let mut xs: Vec<f64> = m.states.iter().map(|(s, _)| start[*s as usize]).collect();
    let mut rested = false;
    for _ in 0..60 {
        let (f, j) = slope_at(&xs, &wmid).ok_or("the derivatives not finite on the way to the rest")?;
        let scale: f64 = f.iter().map(|x| x.abs()).fold(0.0, f64::max);
        if scale < 1e-12 {
            rested = true;
            break;
        }
        let js: Vec<Vec<f64>> = j.iter().map(|r| r[..n].to_vec()).collect();
        let dx = solve(&js, &f.iter().map(|x| -x).collect::<Vec<_>>()).ok_or("no rest: the dynamics' slopes singular")?;
        for (x, d) in xs.iter_mut().zip(&dx) {
            *x += d;
        }
        if dx.iter().map(|d| d.abs()).fold(0.0, f64::max) < 1e-13 * xs.iter().map(|x| x.abs()).fold(1.0, f64::max) {
            rested = true;
            break;
        }
    }
    if !rested {
        return Err("no rest found for the inputs' middles".into());
    }
    let (_, ja) = slope_at(&xs, &wmid).ok_or("the derivatives not finite at the rest")?;
    Ok((xs, ja))
}

/// The certificate, or why there is none: a discrete value the dynamics read that changes, the time read,
/// a loop of equations, no rest, the step not stable there, no level its boxes show kept. A Settles its
/// function's fall does not show: by a second's, fitted to falling fast.
#[allow(clippy::too_many_arguments)]
pub fn certify(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64], t0: f64, h: f64, outs: &[u32], settles: &[Settle]) -> Result<NlCert, String> {
    let mut c = certify_at(m, tape, inp, start, t0, h, outs, settles, false)?;
    if c.settled.iter().any(|s| s.is_err()) {
        c.fall = Some(Box::new(certify_at(m, tape, inp, start, t0, h, &[], settles, true).unwrap_or_else(|why| {
            let why = why.split(" (V at the start").next().unwrap_or(&why).to_string();
            NlCert { level: 0.0, boxes: 0, bounds: vec![], settled: settles.iter().map(|_| Err(why.clone())).collect(), fall: None, moved: vec![] }
        })));
    }
    Ok(c)
}

/// The certificate of V from the step at the rest (`fast`: the step scaled by 1/r, V falling at least by r²
/// a step there).
#[allow(clippy::too_many_arguments)]
fn certify_at(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64], t0: f64, h: f64, outs: &[u32], settles: &[Settle], fast: bool) -> Result<NlCert, String> {
    let n = m.states.len();
    if n == 0 {
        return Err("no states".into());
    }
    // (boxes in more dimensions than some dozens do not cover a level set in any time)
    if n > 30 {
        return Err(format!("{n} states, more than 30: not by a Lyapunov function's boxes"));
    }
    let (held, src, pn, _, moved) = steady(m, tape, inp, start)?;
    let varied: Vec<(u32, f64, f64)> = inp.constant.iter().chain(&inp.ranges).chain(&moved).copied().collect();
    let nl = varied.len();
    let (xs, ja) = rest(m, tape, &held, start, &varied)?;
    let x0: Vec<f64> = m.states.iter().map(|(s, _)| start[*s as usize]).collect();
    // (Euler's step linearized there: Φ = I + hA; P from ΦᵀPΦ − P = −Q, Q scaled by how far each state goes
    // from the rest in that linear step: the start's transient and the inputs' summed responses, so that
    // the level set is as wide as the runs go in each direction)
    let phi: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|c| (if i == c { 1.0 } else { 0.0 }) + h * ja[i][c]).collect()).collect();
    let mut sc: Vec<f64> = vec![0.0; n];
    {
        let mut z: Vec<f64> = (0..n).map(|i| x0[i] - xs[i]).collect();
        let mut resp: Vec<Vec<f64>> = (0..nl).map(|l| (0..n).map(|i| h * ja[i][n + l] * 0.5 * (varied[l].2 - varied[l].1)).collect()).collect();
        let mut acc = vec![0.0; n];
        for _ in 0..100_000 {
            for i in 0..n {
                sc[i] = sc[i].max(z[i].abs() + acc[i]);
                acc[i] += resp.iter().map(|r| r[i].abs()).sum::<f64>();
            }
            let size = z.iter().map(|x| x.abs()).sum::<f64>() + resp.iter().flatten().map(|x| x.abs()).sum::<f64>();
            if size < 1e-12 {
                break;
            }
            z = (0..n).map(|i| (0..n).map(|c| phi[i][c] * z[c]).sum()).collect();
            resp = resp.iter().map(|r| (0..n).map(|i| (0..n).map(|c| phi[i][c] * r[c]).sum()).collect()).collect();
        }
        for i in 0..n {
            sc[i] = sc[i].max(acc[i]).max(1e-6 * xs[i].abs().max(1.0));
        }
    }
    // (P = Σ Φᵀᵏ Q Φᵏ by doubling: P ← P + AᵀPA, A ← A², each a square of the last; Φ not stable: A grows)
    let mul = |x: &[Vec<f64>], y: &[Vec<f64>]| -> Vec<Vec<f64>> { (0..n).map(|i| (0..n).map(|j| (0..n).map(|l| x[i][l] * y[l][j]).sum()).collect()).collect() };
    let tr = |x: &[Vec<f64>]| -> Vec<Vec<f64>> { (0..n).map(|i| (0..n).map(|j| x[j][i]).collect()).collect() };
    let mut p: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 / (sc[i] * sc[i]) } else { 0.0 }).collect()).collect();
    let norm = |x: &[Vec<f64>]| x.iter().map(|r| r.iter().map(|v| v.abs()).sum::<f64>()).fold(0.0, f64::max);
    // (for V's fall: Φ/r, r halfway between Φ's spectral radius ρ and 1 in its square, ρ from ‖Φᵏ‖^(1/k) up
    // to k = 2048, an upper bound; then ΦᵀPΦ = r²(P − Q), V after a step at most r² V about the rest, not
    // falling by Q alone)
    let r = if fast {
        let (mut b, mut k, mut est) = (phi.clone(), 1.0, None);
        for _ in 0..12 {
            let nb = norm(&b);
            if !(nb.is_finite() && nb > 1e-250) {
                break;
            }
            est = Some(nb.ln() / k);
            b = mul(&b, &b);
            k *= 2.0;
        }
        let rho = est.map_or(1.0, f64::exp);
        if rho >= 1.0 {
            return Err("Euler's step at the rest is not stable (no Lyapunov function of it)".into());
        }
        (rho * rho + 0.5 * (1.0 - rho * rho)).sqrt()
    } else {
        1.0
    };
    let mut a: Vec<Vec<f64>> = phi.iter().map(|row| row.iter().map(|x| x / r).collect()).collect();
    let mut converged = false;
    for _ in 0..64 {
        let next = mul(&mul(&tr(&a), &p), &a);
        for i in 0..n {
            for j in 0..n {
                p[i][j] += next[i][j];
            }
        }
        a = mul(&a, &a);
        let na = norm(&a);
        if !na.is_finite() || !p.iter().flatten().all(|v| v.is_finite()) {
            break;
        }
        if na < 1e-15 {
            converged = true;
            break;
        }
    }
    if !converged {
        return Err("Euler's step at the rest is not stable (no Lyapunov function of it)".into());
    }
    let p: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| 0.5 * (p[i][j] + p[j][i])).collect()).collect();
    let lc = cholesky(&p).ok_or("Euler's step at the rest is not stable (its Lyapunov matrix not positive)")?;
    let pinv: Vec<Vec<f64>> = (0..n).map(|c| solve(&p, &(0..n).map(|i| if i == c { 1.0 } else { 0.0 }).collect::<Vec<_>>())).collect::<Option<Vec<_>>>().ok_or("its Lyapunov matrix singular")?;
    let v_at = |x: &[f64]| -> f64 { (0..n).map(|i| (0..n).map(|j| p[i][j] * (x[i] - xs[i]) * (x[j] - xs[j])).sum::<f64>()).sum() };
    let v0 = v_at(&x0);
    // (Lᵀ(x − x*) over a box in affine arithmetic, V its squares' sum; Lᵀ of the states' change by a step)
    let z_of = |x: &[Aff], at: &[f64]| -> Vec<Aff> {
        (0..n)
            .map(|c| {
                let mut z = Aff::konst(0.0);
                for i in c..n {
                    z = Aff::lin(1.0, &z, lc[i][c], &x[i].shift(-at[i]), 0.0);
                }
                z
            })
            .collect()
    };
    let sq = |z: &[Aff]| z.iter().fold(Aff::konst(0.0), |v, z| v.add(&z.square()));
    // (the step over a box: the states and the varied inputs each a symbol of its own; V, and after the
    // step V and its change)
    #[allow(clippy::type_complexity)]
    let step = |lo: &[f64], hi: &[f64]| -> Option<(Aff, Option<(Aff, Aff)>, Vec<Val>)> {
        let mut vals: Vec<Val> = (0..m.vars.len())
            .map(|i| {
                let var = &m.vars[i];
                if var.boolean {
                    Val::B(if start[i] != 0.0 { Tri::T } else { Tri::F })
                } else {
                    Val::A(Aff::konst(start[i]))
                }
            })
            .collect();
        let sym = |k: usize| Aff::sym(0.5 * (lo[k] + hi[k]), k as u32, 0.5 * (hi[k] - lo[k]));
        let xa: Vec<Aff> = (0..n).map(sym).collect();
        for (j, (s, _)) in m.states.iter().enumerate() {
            vals[*s as usize] = Val::A(xa[j].clone());
        }
        for (l, w0) in varied.iter().enumerate() {
            vals[w0.0 as usize] = Val::A(sym(n + l));
        }
        let mut nv = vec![Val::A(Aff::konst(0.0)); m.nodes.len()];
        for st in &tape.steps {
            if let TStep::Assign { seg, var, value } = st {
                fabelica_prove::tape::run(m, seg, &mut nv, &vals);
                if !held.contains(var) {
                    vals[*var as usize] = nv[value.0 as usize].clone();
                }
            }
        }
        let dx: Vec<Aff> = m
            .states
            .iter()
            .map(|(_, d)| match &vals[*d as usize] {
                Val::A(f) => Some(f.scale(h)),
                Val::B(_) => None,
            })
            .collect::<Option<_>>()?;
        // (V over the box, finite; after the step none where it is not finite there, a root of a negative
        // value at a corner outside the level set; V's change by ΔV = Σ Δz·(2z₀ + Δz), Δz = LᵀΔx, not V
        // after less V before, whose squares' errors swamp a change as small as the step)
        let z0 = z_of(&xa, &xs);
        let dz = z_of(&dx, &vec![0.0; n]);
        let z1: Vec<Aff> = z0.iter().zip(&dz).map(|(a, d)| a.add(d)).collect();
        let (v, v1) = (sq(&z0), sq(&z1));
        let dv = dz.iter().zip(&z0).fold(Aff::konst(0.0), |acc, (d, a)| acc.add(&d.mul(&Aff::lin(2.0, a, 1.0, d, 0.0))));
        let after = (v1.finite() && dv.finite()).then(|| {
            let whole = v1.sub(&v);
            let dv = dv.bound((whole.lo(), whole.hi()));
            (v1, dv)
        });
        v.finite().then_some((v, after, vals))
    };
    // (a level kept by every step: each box of its level set's bounding box and the inputs' ranges outside
    // it throughout, within it after the step, or V falling over it, the same symbols in both; halved where
    // none, widest first against the first box; the boxes it took, or why not)
    // (boxes by the model's size, each a pass over its nodes: some 6·10⁷ node evaluations for all levels, a
    // million and a half boxes at most, two thirds of them for one level; a loop no level fits holds the
    // proof up some seconds)
    let total = (60_000_000 / m.nodes.len().max(1)).clamp(10_000, 1_500_000);
    let budget = total * 2 / 3;
    let spent = std::cell::Cell::new(0usize);
    let check = |level: f64| -> Result<usize, String> {
        let half: Vec<f64> = (0..n).map(|i| (level * pinv[i][i]).max(0.0).sqrt()).collect();
        let lo0: Vec<f64> = (0..n).map(|i| xs[i] - half[i]).chain(varied.iter().map(|w| w.1)).collect();
        let hi0: Vec<f64> = (0..n).map(|i| xs[i] + half[i]).chain(varied.iter().map(|w| w.2)).collect();
        let width0: Vec<f64> = lo0.iter().zip(&hi0).map(|(a, b)| (b - a).max(1e-300)).collect();
        let mut boxes = vec![(lo0, hi0, 0usize)];
        let mut count = 0usize;
        while let Some((lo, hi, depth)) = boxes.pop() {
            count += 1;
            spent.set(spent.get() + 1);
            if count > budget || spent.get() > total {
                return Err(if spent.get() > total { format!("the {total} boxes for all levels spent") } else { format!("more than {budget} boxes") });
            }
            let (v, after, _) = step(&lo, &hi).ok_or("V not finite over a box")?;
            if v.lo() > level || after.as_ref().is_some_and(|(v1, dv)| v1.hi() <= level || dv.hi() <= 0.0) {
                continue;
            }
            if depth >= 60 {
                let at: Vec<String> = (0..n).map(|i| format!("{} = {}", m.vars[m.states[i].0 as usize].name, super::induct::show(0.5 * (lo[i] + hi[i])))).collect();
                return Err(format!("a step from {} leaves it", at.join(", ")));
            }
            let k = widest(&lo, &hi, &width0, &std::iter::once(&v).chain(after.as_ref().map(|a| &a.1)).collect::<Vec<_>>());
            let mid = 0.5 * (lo[k] + hi[k]);
            let (mut hi_a, mut lo_b) = (hi.clone(), lo.clone());
            hi_a[k] = mid;
            lo_b[k] = mid;
            boxes.push((lo, hi_a, depth + 1));
            boxes.push((lo_b, hi, depth + 1));
        }
        Ok(count)
    };
    // (levels from just above the start's V up; between the last refused and the first kept, halved six
    // times: the smallest level found kept, its level set the narrowest)
    let mut tried = vec![];
    // (multiples of V at the start and levels of their own, V scaled to about 1 where the loop goes: a start
    // at or next to its rest, V there about 0, gets levels too)
    let mut levels: Vec<f64> = [1.0001, 1.5, 2.0, 3.0, 5.0, 10.0, 30.0, 100.0].iter().map(|k| v0 * k).chain([0.01, 0.1, 1.0, 10.0, 100.0]).filter(|l| *l >= v0 * 1.0001 && *l > 0.0).collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup();
    let mut found: Option<(f64, usize)> = None;
    let mut refused: Option<f64> = None;
    for level in levels {
        match check(level) {
            Ok(count) => {
                found = Some((level, count));
                break;
            }
            Err(why) => {
                tried.push(format!("{}: {why}", super::induct::show(level)));
                refused = Some(level);
            }
        }
    }
    let Some((mut level, mut count)) = found else {
        return Err(format!("no level of the Lyapunov function about the rest kept by every step (V at the start {}; tried {})", super::induct::show(v0), tried.join("; ")));
    };
    if let Some(mut lo) = refused {
        for _ in 0..6 {
            let mid = 0.5 * (lo + level);
            match check(mid) {
                Ok(c) => (level, count) = (mid, c),
                Err(_) => lo = mid,
            }
        }
    }
    let half: Vec<f64> = (0..n).map(|i| (level * pinv[i][i]).max(0.0).sqrt()).collect();
    // (rounding: a millionth of the values' size outward, P⁻¹ a float's)
    let pad = |lo: f64, hi: f64| {
        let r = 1e-6 * (lo.abs().max(hi.abs()) + (hi - lo)).max(1e-12);
        (lo - r, hi + r)
    };
    let mut bounds: Vec<(u32, f64, f64)> = (0..n).map(|i| (m.states[i].0, pad(xs[i] - half[i], xs[i] + half[i]))).map(|(v, (lo, hi))| (v, lo, hi)).collect();
    // (a value asked for: over the level set's box and the inputs' ranges, in affine arithmetic)
    if !outs.is_empty() {
        let mut vals: Vec<Val> = (0..m.vars.len()).map(|i| if m.vars[i].boolean { Val::B(if start[i] != 0.0 { Tri::T } else { Tri::F }) } else { Val::A(Aff::konst(start[i])) }).collect();
        for (j, (s, _)) in m.states.iter().enumerate() {
            vals[*s as usize] = Val::A(Aff::sym(xs[j], j as u32, half[j]));
        }
        for (l, w0) in varied.iter().enumerate() {
            vals[w0.0 as usize] = Val::A(Aff::sym(0.5 * (w0.1 + w0.2), (n + l) as u32, 0.5 * (w0.2 - w0.1)));
        }
        let mut nv = vec![Val::A(Aff::konst(0.0)); m.nodes.len()];
        for st in &tape.steps {
            if let TStep::Assign { seg, var, value } = st {
                fabelica_prove::tape::run(m, seg, &mut nv, &vals);
                if !held.contains(var) {
                    vals[*var as usize] = nv[value.0 as usize].clone();
                }
            }
        }
        for &u in outs {
            if let (false, Val::A(a)) = (bounds.iter().any(|b| b.0 == u), &vals[u as usize]) {
                if a.finite() && reads_ok(m, inp, &held, &src, &pn, u) {
                    let (lo, hi) = pad(a.lo(), a.hi());
                    bounds.push((u, lo, hi));
                }
            }
        }
    }
    // (each Settles by V's fall over the level set's box)
    let lo_s: Vec<f64> = (0..n).map(|i| xs[i] - half[i]).chain(varied.iter().map(|w| w.1)).collect();
    let hi_s: Vec<f64> = (0..n).map(|i| xs[i] + half[i]).chain(varied.iter().map(|w| w.2)).collect();
    let settled = settles
        .iter()
        .map(|&(u, rf, time, tol)| {
            if !(reads_ok(m, inp, &held, &src, &pn, u) && reads_ok(m, inp, &held, &src, &pn, rf)) {
                return Err("its U or its Reference reads a value that changes beside the loop (the time, a free Boolean, a count)".to_string());
            }
            let st = |lo: &[f64], hi: &[f64]| step(lo, hi).map(|(v, after, vals)| (v, after, diff(&vals, u, rf)));
            settle(&st, &lo_s, &hi_s, level, tol, (time / h - 1e-9).ceil().max(0.0) as usize, total)
        })
        .collect();
    let _ = t0;
    Ok(NlCert { level, boxes: count, bounds, settled, fall: None, moved })
}
