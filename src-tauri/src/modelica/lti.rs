//! A linear loop's certificate for all time (`--mo-prove --induct`): where the plant and its controller are
//! linear in the region their switches keep from the start (a controller's output between its limits), the
//! exact step between two samples x' = Φx + Γ(f₀ + Bω) is stable when Φᴷ contracts, ‖Φᴷ‖∞ ≤ q < 1 (a
//! Lyapunov function: the largest of a state's first K steps), and that bounds every state and every value
//! linear in them for all time: the start's transient towards the rest the constant inputs set, over the
//! corners of their ranges, and the response to the inputs that change at every step, the sum of the step
//! response's magnitudes, its tail beyond K steps by q. Where every switch keeps its branch within those
//! bounds (between the samples too, by the flow's stray from the line between two), the loop never leaves
//! the region: the bounds hold at every sample of every run, the region's flow is the plant's.
use super::induct::{gamma_of, Flow, Inputs};
use fabelica_prove::affine::Tri;
use fabelica_prove::model::{Bin, Kind, Model, Node, Un, N};
use fabelica_prove::slope::Dv;
use fabelica_prove::tape::{TStep, Tape};

pub struct Cert {
    /// the steps K after which Φᴷ contracts by `q`
    pub horizon: usize,
    pub q: f64,
    /// each state's and each value's asked for: its least and greatest at any sample of any run
    pub bounds: Vec<(u32, f64, f64)>,
    /// each switch the loop keeps: what it compares, its least and greatest within the bounds
    pub region: Vec<(String, f64, f64)>,
    /// the region's flow, for the induction's step
    pub flow: Flow,
    /// each Settles asked for: U − Reference's least and greatest from its Time on, or why not
    pub settled: Vec<Result<(f64, f64), String>>,
}

/// An affine form over the states' and the varied inputs' deviations from the start: y₀ + g·(ξ, ω).
struct Form {
    y0: f64,
    g: Vec<f64>,
}

fn point(d: &Dv, nv: usize) -> Option<(f64, Vec<f64>)> {
    let (v, g) = (d.value(), d.grad(nv));
    // (a point within the interval arithmetic's outward rounding: a derivative at rest, 0 within ulps)
    let ok = |i: (f64, f64)| i.0.is_finite() && i.1.is_finite() && (i.1 - i.0).abs() <= 1e-9 * i.0.abs().max(i.1.abs()) + 1e-12;
    (ok(v) && g.iter().all(|x| ok(*x))).then(|| (0.5 * (v.0 + v.1), g.iter().map(|x| 0.5 * (x.0 + x.1)).collect()))
}

fn mul(x: &[Vec<f64>], y: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let (n, k, m) = (x.len(), y.len(), y.first().map_or(0, |r| r.len()));
    (0..n).map(|i| (0..m).map(|j| (0..k).map(|l| x[i][l] * y[l][j]).sum()).collect()).collect()
}

fn mv(x: &[Vec<f64>], v: &[f64]) -> Vec<f64> {
    x.iter().map(|r| r.iter().zip(v).map(|(a, b)| a * b).sum()).collect()
}

fn inf_norm(x: &[Vec<f64>]) -> f64 {
    x.iter().map(|r| r.iter().map(|a| a.abs()).sum::<f64>()).fold(0.0, f64::max)
}

/// x solving a·x = b (Gaussian elimination, partial pivoting); none where a is singular.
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

// (a discrete value the dynamics read stays as it starts: its update reads no state, no input that
// changes, no time, through the branches decided at the start, only values that stay too; a latch a
// level sets is a mode, not this region's)
pub(super) fn stays(m: &Model, src: &std::collections::HashMap<u32, N>, v: u32, varied_input: &dyn Fn(u32) -> bool, decided: &dyn Fn(N) -> Option<bool>, memo: &mut std::collections::HashMap<u32, bool>) -> bool {
    if let Some(&b) = memo.get(&v) {
        return b;
    }
    // (a cycle through pre() is a change, an accumulator's: false until shown; a hold, v = pre(v) along the
    // branches decided at the start, stays)
    memo.insert(v, false);
    let var = &m.vars[v as usize];
    // (an if's condition decided at the start that stays itself: only then is the other branch never read;
    // a clock's tick, false at the start, is not)
    fn cond_stays(m: &Model, src: &std::collections::HashMap<u32, N>, c: N, varied_input: &dyn Fn(u32) -> bool, decided: &dyn Fn(N) -> Option<bool>, memo: &mut std::collections::HashMap<u32, bool>) -> bool {
        let (mut stack, mut seen) = (vec![c], std::collections::HashSet::new());
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            match m.node(x) {
                Node::Var(w) => {
                    if !stays(m, src, w, varied_input, decided, memo) {
                        return false;
                    }
                }
                Node::Ite(c, a, b) => stack.extend([c, a, b]),
                Node::Un(_, a) => stack.push(a),
                Node::Bin(_, a, b) => stack.extend([a, b]),
                Node::Num(_) | Node::Bool(_) => {}
            }
        }
        true
    }
    let held_by_itself = |n: N, memo: &mut std::collections::HashMap<u32, bool>| {
        let mut x = n;
        while let Node::Ite(c, a, b) = m.node(x) {
            match decided(c).filter(|_| cond_stays(m, src, c, varied_input, decided, memo)) {
                Some(t) => x = if t { a } else { b },
                None => break,
            }
        }
        matches!(m.node(x), Node::Var(p) if m.pre.iter().any(|q| q.0 == p && q.1 == v))
    };
    let b = match var.kind {
        Kind::State | Kind::Time => false,
        Kind::Input => !varied_input(v),
        Kind::Pre => m.pre.iter().find(|p| p.0 == v).is_some_and(|p| stays(m, src, p.1, varied_input, decided, memo)),
        _ => match src.get(&v) {
            None => false,
            Some(&n) if held_by_itself(n, memo) => true,
            Some(&n) => {
                let (mut stack, mut seen, mut ok) = (vec![n], std::collections::HashSet::new(), true);
                while let Some(x) = stack.pop() {
                    if !ok || !seen.insert(x) {
                        continue;
                    }
                    match m.node(x) {
                        Node::Var(w) => ok = stays(m, src, w, varied_input, decided, memo),
                        Node::Ite(c, a, b) => match decided(c).filter(|_| cond_stays(m, src, c, varied_input, decided, memo)) {
                            Some(t) => stack.extend([c, if t { a } else { b }]),
                            None => stack.extend([c, a, b]),
                        },
                        Node::Un(_, a) => stack.push(a),
                        Node::Bin(_, a, b) => stack.extend([a, b]),
                        Node::Num(_) | Node::Bool(_) => {}
                    }
                }
                ok
            }
        },
    };
    memo.insert(v, b);
    b
}

/// The certificate, or why there is none: a value the loop reads that is not linear in the region, a
/// discrete value its dynamics read that changes, a switch at its branch's edge at the start, a loop not
/// stable, a switch that changes its branch within the bounds (a controller's output at its limit).
/// `settles`: each Settles' U, Reference, Trigger and Time.
pub fn certify(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64], t0: f64, h: f64, outs: &[u32], settles: &[(u32, u32, u32, f64)]) -> Result<Cert, String> {
    let n = m.states.len();
    if n == 0 {
        return Err("no states".into());
    }
    // (the inputs that vary, constant through a run or new at each step, after the states)
    let varied: Vec<(u32, f64, f64, bool)> = inp.constant.iter().map(|r| (r.0, r.1, r.2, true)).chain(inp.ranges.iter().map(|r| (r.0, r.1, r.2, false))).collect();
    let nv = n + varied.len();
    let held: std::collections::HashSet<u32> = m.pre.iter().map(|p| p.1).collect();
    let mut vals: Vec<Dv> = (0..m.vars.len())
        .map(|i| {
            let var = &m.vars[i];
            match var.kind {
                Kind::Time => Dv::konst_i((t0, t0)),
                _ if var.boolean => Dv::B(if start[i] != 0.0 { Tri::T } else { Tri::F }),
                _ => Dv::konst_i((start[i], start[i])),
            }
        })
        .collect();
    for (j, (x, _)) in m.states.iter().enumerate() {
        vals[*x as usize] = Dv::var((start[*x as usize], start[*x as usize]), j, nv);
    }
    for (l, (u, ..)) in varied.iter().enumerate() {
        vals[*u as usize] = Dv::var((start[*u as usize], start[*u as usize]), n + l, nv);
    }
    let mut nv_: Vec<Dv> = vec![Dv::konst_i((0.0, 0.0)); m.nodes.len()];
    let mut src: std::collections::HashMap<u32, N> = Default::default();
    for st in &tape.steps {
        match st {
            TStep::Assign { seg, var, value } => {
                fabelica_prove::tape::run(m, seg, &mut nv_, &vals);
                src.insert(*var, *value);
                let mut d = nv_[value.0 as usize].clone();
                if held.contains(var) && !m.vars[*var as usize].boolean {
                    d = Dv::konst_i(d.value());
                }
                vals[*var as usize] = d;
            }
            TStep::Loop(lp) => {
                for v in lp.tears.iter().chain(&lp.modes).chain(lp.assigns.iter().map(|a| &a.1)) {
                    vals[*v as usize] = if m.vars[*v as usize].boolean { Dv::B(Tri::U) } else { Dv::konst_i((f64::NEG_INFINITY, f64::INFINITY)) };
                }
            }
        }
    }
    // (an if's branch where its condition is decided at the start: the other one not read; its condition
    // checked as a switch where it compares values of the loop, as a discrete value where it is one)
    let decided = |c: N| match nv_[c.0 as usize].tri() {
        Tri::T => Some(true),
        Tri::F => Some(false),
        Tri::U => None,
    };
    let varied_input = |v: u32| inp.free.contains(&v) || varied.iter().any(|w| w.0 == v) || m.free_values.iter().any(|f| f.0 == v);
    let mut memo: std::collections::HashMap<u32, bool> = Default::default();
    // (a value of the loop: one that varies with a state or an input that varies; a product of two, a
    // quotient by one, a function of one is not linear, however smooth: a tank's outflow √h)
    let varies = |x: N| nv_[x.0 as usize].grad(nv).iter().any(|g| g.0 != 0.0 || g.1 != 0.0);
    // (a cone, the derivatives' or a value's: the switches it passes, each with the unknown it is in; the
    // time, a free Boolean, a discrete value that changes, a product or a function of the loop's values
    // refused)
    let walk = |roots: Vec<(N, u32)>, memo: &mut std::collections::HashMap<u32, bool>| -> Result<Vec<(String, N, N)>, String> {
    let mut switches: Vec<(String, N, N)> = vec![];
    let mut seen = std::collections::HashSet::new();
    let mut stack = roots;
    while let Some((x, at)) = stack.pop() {
        if !seen.insert(x) {
            continue;
        }
        let name = || m.vars[at as usize].name.clone();
        match m.node(x) {
            Node::Var(v) => {
                let var = &m.vars[v as usize];
                if var.kind == Kind::Time {
                    return Err("the loop reads the time".into());
                }
                if var.boolean && var.kind == Kind::Input && inp.free.contains(&v) {
                    return Err(format!("{} changes the dynamics (a mode)", var.name));
                }
                if m.free_values.iter().any(|f| f.0 == v) {
                    return Err(format!("{}: pre() of a continuous variable, any value, read by the loop", var.name));
                }
                if var.kind == Kind::Pre || held.contains(&v) {
                    let now = if var.kind == Kind::Pre { m.pre.iter().find(|p| p.0 == v).map_or(v, |p| p.1) } else { v };
                    if !stays(m, &src, now, &varied_input, &decided, memo) {
                        return Err(format!("{}: a discrete value the dynamics read that changes (a mode)", m.vars[now as usize].name));
                    }
                } else if var.kind == Kind::Unknown {
                    stack.push((*src.get(&v).ok_or_else(|| format!("{} solved in a loop", var.name))?, v));
                }
            }
            Node::Ite(c, a, b) => match decided(c) {
                Some(t) => stack.extend([(c, at), (if t { a } else { b }, at)]),
                None => stack.extend([(c, at), (a, at), (b, at)]),
            },
            Node::Bin(Bin::Min | Bin::Max, a, b) => {
                switches.push((name(), a, b));
                stack.extend([(a, at), (b, at)]);
            }
            // (a comparison, an equality too: the sign of its difference must stay)
            Node::Bin(Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge | Bin::Eq | Bin::Ne, a, b) => {
                switches.push((name(), a, b));
                stack.extend([(a, at), (b, at)]);
            }
            // (a sign or an absolute value switches at 0; floor and ceil at every whole number: not linear)
            Node::Un(Un::Abs | Un::Sign, a) => {
                let z = N(u32::MAX);
                switches.push((name(), a, z));
                stack.push((a, at));
            }
            Node::Bin(o @ (Bin::Mul | Bin::Div | Bin::Pow | Bin::Atan2), a, b) => {
                if (o == Bin::Mul && varies(a) && varies(b)) || (o == Bin::Div && varies(b)) || (matches!(o, Bin::Pow | Bin::Atan2) && (varies(a) || varies(b))) {
                    return Err(format!("{}: not linear in the loop's values (a product, a quotient, a power of them)", name()));
                }
                stack.extend([(a, at), (b, at)]);
            }
            Node::Un(Un::Neg | Un::Not, a) => stack.push((a, at)),
            Node::Un(_, a) => {
                if varies(a) {
                    return Err(format!("{}: a function of the loop's values, not linear", name()));
                }
                stack.push((a, at));
            }
            Node::Bin(_, a, b) => stack.extend([(a, at), (b, at)]),
            Node::Num(_) | Node::Bool(_) => {}
        }
    }
    Ok(switches)
    };
    let roots: Vec<(N, u32)> = m.states.iter().map(|(_, d)| src.get(d).map(|n| (*n, *d)).ok_or_else(|| format!("{}'s derivative solved in a loop", m.vars[*d as usize].name))).collect::<Result<_, _>>()?;
    let switches = walk(roots, &mut memo)?;
    // (a value asked for, an InRange's U, a Settles' U and Reference: linear where its cone is, and passes
    // no switch but the loop's own, those the region keeps; else no bound of the certificate's for it)
    let linear_value = |u: u32, memo: &mut std::collections::HashMap<u32, bool>| -> bool {
        let var = &m.vars[u as usize];
        match var.kind {
            Kind::State => true,
            Kind::Input => !var.boolean && !m.free_values.iter().any(|f| f.0 == u),
            Kind::Pre => m.pre.iter().find(|p| p.0 == u).is_some_and(|p| stays(m, &src, p.1, &varied_input, &decided, memo)),
            _ if held.contains(&u) => stays(m, &src, u, &varied_input, &decided, memo),
            _ => src.get(&u).is_some_and(|&n| walk(vec![(n, u)], memo).is_ok_and(|sw| sw.iter().all(|s| switches.iter().any(|t| t.1 == s.1 && t.2 == s.2)))),
        }
    };
    // (the region's affine dynamics at the start: f = f₀ + Aξ + Bω)
    let mut f0 = vec![0.0; n];
    let mut a = vec![vec![0.0; n]; n];
    let mut bm = vec![vec![0.0; varied.len()]; n];
    for (i, (x, d)) in m.states.iter().enumerate() {
        let (v, g) = point(&vals[*d as usize], nv).ok_or_else(|| format!("{}'s derivative not linear where the loop starts", m.vars[*x as usize].name))?;
        f0[i] = v;
        a[i] = g[..n].to_vec();
        bm[i] = g[n..].to_vec();
    }
    let form = |d: &Dv| point(d, nv).map(|(y0, g)| Form { y0, g });
    let mut forms: Vec<(String, Form, f64)> = vec![];
    let zero = Dv::konst_i((0.0, 0.0));
    for (label, p, q) in &switches {
        let dp = &nv_[p.0 as usize];
        let dq = if q.0 == u32::MAX { &zero } else { &nv_[q.0 as usize] };
        let (Some(fp), Some(fq)) = (form(dp), form(dq)) else {
            return Err(format!("{label}: a switch not linear in the loop's values where it starts"));
        };
        let g: Vec<f64> = fp.g.iter().zip(&fq.g).map(|(x, y)| x - y).collect();
        if g.iter().all(|x| *x == 0.0) {
            continue;
        }
        let d0 = fp.y0 - fq.y0;
        if d0 == 0.0 {
            return Err(format!("{}: a switch at its edge where the loop starts", label));
        }
        forms.push((label.clone(), Form { y0: d0, g }, d0.signum()));
    }
    // (the exact step: Φ = I + ΓA)
    let gam = gamma_of(&a, h);
    let mut phi = mul(&gam, &a);
    for (i, r) in phi.iter_mut().enumerate() {
        r[i] += 1.0;
    }
    // (the inputs by kind: constant through a run, over its range's corners; new at each step, its
    // response summed; at most a rate's change a second, anywhere in its range: the rest it sets moves
    // and the loop lags behind it, e' = Φe + M B Δ, |Δ| at most the rate times the step)
    let rate_of = |u: u32| inp.rates.iter().find(|r| r.0 == u).map(|r| r.1);
    let nl = varied.len();
    let konst: Vec<bool> = varied.iter().map(|w| w.3).collect();
    let slow: Vec<bool> = varied.iter().map(|w| !w.3 && rate_of(w.0).is_some()).collect();
    let mid: Vec<f64> = varied.iter().map(|w| 0.5 * (w.1 + w.2) - start[w.0 as usize]).collect();
    let half: Vec<f64> = varied.iter().map(|w| 0.5 * (w.2 - w.1)).collect();
    let dstep: Vec<f64> = varied.iter().map(|w| rate_of(w.0).unwrap_or(0.0).abs() * h).collect();
    // (the rest an input's value sets, ξ* = -M(f₀ + Bω) with M = A⁻¹; the start's gap to it e₀ = M(f₀ + Bω))
    let col = |l: usize| (0..n).map(|i| bm[i][l]).collect::<Vec<f64>>();
    let mf0 = solve(&a, &f0).ok_or("the loop has no rest (its matrix singular)")?;
    let mb: Vec<Vec<f64>> = (0..nl).map(|l| solve(&a, &col(l))).collect::<Option<_>>().ok_or("the loop has no rest (its matrix singular)")?;
    let gb: Vec<Vec<f64>> = (0..nl).map(|l| mv(&gam, &col(l))).collect();
    let cidx: Vec<usize> = (0..nl).filter(|l| konst[*l]).collect();
    if cidx.len() > 12 {
        return Err(format!("{} inputs constant in a range, more than 12: the certificate goes over their ranges' corners", cidx.len()));
    }
    let corners: Vec<Vec<f64>> = (0..1usize << cidx.len())
        .map(|c| cidx.iter().enumerate().map(|(b, &l)| if c >> b & 1 == 1 { varied[l].2 } else { varied[l].1 } - start[varied[l].0 as usize]).collect())
        .collect();
    // (every value bounded: the states, the switches' differences, the values asked for)
    let unit = |j: usize| Form { y0: start[m.states[j].0 as usize], g: (0..nv).map(|i| if i == j { 1.0 } else { 0.0 }).collect() };
    let asked: Vec<(u32, Form)> = outs.iter().filter(|u| !m.states.iter().any(|s| s.0 == **u)).filter(|u| linear_value(**u, &mut memo)).filter_map(|&u| form(&vals[u as usize]).map(|f| (u, f))).collect();
    let units: Vec<Form> = (0..n).map(unit).collect();
    // (a Settles whose Trigger stays true from the start, its window from the start on: U − Reference from
    // its Time on; one whose Trigger changes not yet)
    let mut settled: Vec<Result<(f64, f64), String>> = vec![];
    let mut sforms: Vec<(usize, Form, usize)> = vec![];
    // (one whose Trigger changes: after a Trigger at any instant, from any state the loop reaches)
    let mut aforms: Vec<(usize, Form, usize)> = vec![];
    for (j, &(u, rf, trig, time)) in settles.iter().enumerate() {
        let (Some(fu), Some(fr), true, true) = (form(&vals[u as usize]), form(&vals[rf as usize]), linear_value(u, &mut memo), linear_value(rf, &mut memo)) else {
            settled.push(Err("its U or its Reference not linear in the loop's values".to_string()));
            continue;
        };
        let f = Form { y0: fu.y0 - fr.y0, g: fu.g.iter().zip(&fr.g).map(|(a, b)| a - b).collect() };
        let at = (time / h - 1e-9).ceil().max(0.0) as usize;
        if matches!(vals[trig as usize].tri(), Tri::T) && stays(m, &src, trig, &varied_input, &decided, &mut memo) {
            sforms.push((j, f, at));
        } else {
            aforms.push((j, f, at));
        }
        settled.push(Ok((0.0, 0.0)));
    }
    let fs: Vec<&Form> = units.iter().chain(forms.iter().map(|f| &f.1)).chain(asked.iter().map(|a| &a.1)).chain(sforms.iter().map(|s| &s.1)).collect();
    // (each value's transient counted from step `from` on: a Settles' from its Time)
    let from: Vec<usize> = (0..fs.len()).map(|fi| fi.checked_sub(n + forms.len() + asked.len()).map_or(0, |si| sforms[si].2)).collect();
    // (per value: the rest's slope in each input, y₀ + gx ξ* + gw ω)
    let rhos: Vec<Vec<f64>> = fs.iter().map(|f| (0..nl).map(|l| f.g[n + l] - f.g[..n].iter().zip(&mb[l]).map(|(g, x)| g * x).sum::<f64>()).collect()).collect();
    // (the horizon at most, by squaring Φ: 2ʲ steps where its power contracts; not within 2²⁰, a million
    // steps: not stable; the work its pass takes, steps by values by corners by inputs, refused where too
    // much: a loop that settles over hours at an Interval of a second)
    {
        let (mut sq, mut j) = (phi.clone(), 0u32);
        while inf_norm(&sq) > 1e-3 {
            if j >= 20 || !sq.iter().flatten().all(|x| x.is_finite()) {
                return Err(format!("the loop is not stable: its step's powers do not contract within {} s", (f64::powi(2.0, j as i32) * h).round()));
            }
            sq = mul(&sq, &sq);
            j += 1;
        }
        let kmax = 1usize << j;
        // (each step: Φ's power by Φ, n³, its products with the inputs' columns, and every value over every
        // corner; a second pass where an input has a rate, a third for a Settles after a Trigger)
        let passes = 1.0 + slow.iter().any(|x| *x) as u8 as f64 + (!aforms.is_empty()) as u8 as f64;
        let work = passes * kmax as f64 * (fs.len() as f64 * (corners.len() + 1) as f64 * (nl + 1) as f64 + (n * n * (n + nl + 1)) as f64);
        if work > 4e9 {
            return Err(format!("the loop settles over some {kmax} steps of {h} s: too many for its {} values over {} corners (an Interval longer against how slowly it settles)", fs.len(), corners.len()));
        }
    }
    // (every value's bounds, the inputs with a rate taken so (`slow`) or as free at every step: a rate whose
    // input crosses its range faster than the loop settles is the looser of the two; both hold)
    let pass = |slow: &[bool]| -> Result<(Vec<(f64, f64)>, usize, f64), String> {
        let fast: Vec<bool> = (0..nl).map(|l| !konst[l] && !slow[l]).collect();
        // (per value: its transient's least and greatest per corner, the fast inputs' and the slow ones'
        // summed responses; the powers' largest norm and the tails' sums, for q)
        let nf = fs.len();
        let mut tr_hi = vec![vec![f64::NEG_INFINITY; corners.len()]; nf];
        let mut tr_lo = vec![vec![f64::INFINITY; corners.len()]; nf];
        let (mut sum_f, mut sum_s) = (vec![0.0; nf], vec![0.0; nf]);
        // (per corner the transient's largest state, for its tail beyond K steps)
        let (mut mx, mut tail_f, mut tail_s) = (vec![0.0f64; corners.len()], 0.0, 0.0);
        let mut pk: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
        let (mut k, q_goal) = (0usize, 1e-3);
        while inf_norm(&pk) > q_goal {
            // (stable: Φᴷ contracts; K at most a million steps)
            if k >= 1_000_000 || !pk.iter().flatten().all(|x| x.is_finite()) {
                return Err(format!("the loop is not stable: its step's powers do not contract within {} s", (k as f64 * h).round()));
            }
            let pgb: Vec<Vec<f64>> = gb.iter().map(|g| mv(&pk, g)).collect();
            let pmb: Vec<Vec<f64>> = mb.iter().map(|g| mv(&pk, g)).collect();
            tail_f += (0..n).map(|i| (0..nl).filter(|l| fast[*l]).map(|l| pgb[l][i].abs() * half[l]).sum::<f64>()).fold(0.0, f64::max);
            tail_s += (0..n).map(|i| (0..nl).filter(|l| slow[*l]).map(|l| pmb[l][i].abs() * dstep[l]).sum::<f64>()).fold(0.0, f64::max);
            let pf0 = mv(&pk, &mf0);
            for (ci, om) in corners.iter().enumerate() {
                let w = (0..n)
                    .map(|i| {
                        let x = pf0[i] + (0..nl).filter(|l| !konst[*l]).map(|l| pmb[l][i] * mid[l]).sum::<f64>() + cidx.iter().zip(om).map(|(&l, w)| pmb[l][i] * w).sum::<f64>();
                        x.abs() + (0..nl).filter(|l| slow[*l]).map(|l| pmb[l][i].abs() * half[l]).sum::<f64>()
                    })
                    .fold(0.0, f64::max);
                mx[ci] = mx[ci].max(w);
            }
            for (fi, f) in fs.iter().enumerate() {
                let gx = &f.g[..n];
                let dot = |v: &[f64]| gx.iter().zip(v).map(|(g, x)| g * x).sum::<f64>();
                // (the transient gx Φᵏ e₀: the fast inputs at their middle, the slow ones from anywhere)
                let mut base = dot(&pf0);
                let (mut up, mut down) = (0.0, 0.0);
                for l in 0..nl {
                    let c = dot(&pmb[l]);
                    if fast[l] {
                        base += c * mid[l];
                        sum_f[fi] += dot(&pgb[l]).abs() * half[l];
                    } else if slow[l] {
                        // (its rest now ρω_k and its start's transient cω₀ together: apart, each anywhere in the
                        // range; or ω_k within k steps' rate of ω₀; the closer of the two)
                        let (rho, w) = (rhos[fi][l], (k as f64 * dstep[l]).min(2.0 * half[l]));
                        let apart = (rho * mid[l] + c * mid[l], rho.abs() * half[l] + c.abs() * half[l]);
                        let near = ((rho + c) * mid[l], (rho + c).abs() * half[l] + rho.abs() * w);
                        up += (apart.0 + apart.1).min(near.0 + near.1);
                        down += (apart.0 - apart.1).max(near.0 - near.1);
                        sum_s[fi] += c.abs() * dstep[l];
                    }
                }
                if k < from[fi] {
                    continue;
                }
                for (ci, om) in corners.iter().enumerate() {
                    let t = base + cidx.iter().zip(om).map(|(&l, w)| dot(&pmb[l]) * w).sum::<f64>();
                    tr_hi[fi][ci] = tr_hi[fi][ci].max(t + up);
                    tr_lo[fi][ci] = tr_lo[fi][ci].min(t + down);
                }
            }
            pk = mul(&phi, &pk);
            k += 1;
        }
        let q = inf_norm(&pk);
        let bound = |fi: usize| -> (f64, f64) {
            let f = fs[fi];
            let gx = &f.g[..n];
            let g1: f64 = gx.iter().map(|x| x.abs()).sum();
            let dot = |v: &[f64]| gx.iter().zip(v).map(|(g, x)| g * x).sum::<f64>();
            // (the rest's value: y₀ + gx ξ* + gw ω, affine in the inputs)
            let rho: Vec<f64> = (0..nl).map(|l| f.g[n + l] - dot(&mb[l])).collect();
            let r0 = f.y0 - dot(&mf0);
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            // (beyond K steps the transient within its tail; a slow input's rest anywhere in its range)
            let late_hi: f64 = (0..nl).filter(|l| slow[*l]).map(|l| rho[l] * mid[l] + rho[l].abs() * half[l]).sum();
            let late_lo: f64 = (0..nl).filter(|l| slow[*l]).map(|l| rho[l] * mid[l] - rho[l].abs() * half[l]).sum();
            for (ci, om) in corners.iter().enumerate() {
                let at = r0 + cidx.iter().zip(om).map(|(&l, w)| rho[l] * w).sum::<f64>();
                let tail = g1 * q / (1.0 - q) * mx[ci];
                hi = hi.max(at + tr_hi[fi][ci].max(late_hi) + tail);
                lo = lo.min(at + tr_lo[fi][ci].min(late_lo) - tail);
            }
            let mut spread = sum_f[fi] + sum_s[fi] + g1 * q / (1.0 - q) * (tail_f + tail_s);
            for l in 0..nl {
                if fast[l] {
                    // (the rest at its middle; its value now through the value's own reading of it)
                    hi += rho[l] * mid[l];
                    lo += rho[l] * mid[l];
                    spread += f.g[n + l].abs() * half[l];
                }
            }
            // (rounding: a millionth of the values' size)
            let r = 1e-6 * (lo.abs().max(hi.abs()) + spread).max(1e-9);
            (lo - spread - r, hi + spread + r)
        };
        Ok(((0..nf).map(bound).collect(), k, q))
    };
    let (mut bb, k, q) = pass(&slow)?;
    if slow.iter().any(|x| *x) {
        let (b2, _, _) = pass(&vec![false; nl])?;
        bb = bb.iter().zip(&b2).map(|(x, y)| (x.0.max(y.0), x.1.min(y.1))).collect();
    }
    let bound = |fi: usize| bb[fi];
    let mut bounds: Vec<(u32, f64, f64)> = (0..n).map(|j| (m.states[j].0, bound(j))).map(|(v, (lo, hi))| (v, lo, hi)).collect();
    // (between two samples: each derivative's largest over the states' bounds, the flow's stray from the line)
    let fmax: Vec<f64> = (0..n)
        .map(|i| {
            let mut s = f0[i].abs();
            for j in 0..n {
                let (lo, hi) = (bounds[j].1 - start[m.states[j].0 as usize], bounds[j].2 - start[m.states[j].0 as usize]);
                s += a[i][j].abs() * lo.abs().max(hi.abs());
            }
            for (l, w) in varied.iter().enumerate() {
                let s0 = start[w.0 as usize];
                s += bm[i][l].abs() * (w.1 - s0).abs().max((w.2 - s0).abs());
            }
            s
        })
        .collect();
    let abs: Vec<Vec<f64>> = a.iter().map(|r| r.iter().map(|x| x.abs()).collect()).collect();
    let mut stray = gamma_of(&abs, h);
    for (i, row) in stray.iter_mut().enumerate() {
        row[i] -= h;
        for x in row.iter_mut() {
            *x = x.max(0.0) * (1.0 + 1e-9);
        }
    }
    let between: Vec<f64> = mv(&stray, &fmax);
    let mut region = vec![];
    for (si, (label, f, sign)) in forms.iter().enumerate() {
        let (lo, hi) = bound(n + si);
        // (between two samples the states stray from the line, and a rate's input is still the sample's
        // before, up to its change in a step from the one a bound at the next sample reads)
        let margin: f64 = f.g[..n].iter().zip(&between).map(|(g, b)| g.abs() * b).sum::<f64>() + (0..nl).filter(|l| slow[*l]).map(|l| f.g[n + l].abs() * dstep[l]).sum::<f64>();
        if (*sign > 0.0 && lo - margin <= 0.0) || (*sign < 0.0 && hi + margin >= 0.0) {
            return Err(format!("{label}: a switch it passes changes its branch within the loop's bounds (between {} and {} where it starts at {}): a limit reached", super::induct::show(lo - margin), super::induct::show(hi + margin), super::induct::show(f.y0)));
        }
        region.push((label.clone(), lo - margin, hi + margin));
    }
    for (ai, (u, _)) in asked.iter().enumerate() {
        let (lo, hi) = bound(n + forms.len() + ai);
        bounds.push((*u, lo, hi));
    }
    for (si, (j, _, _)) in sforms.iter().enumerate() {
        settled[*j] = Ok(bound(n + forms.len() + asked.len() + si));
    }
    // (after a Trigger at any instant: the state then anywhere within its bounds, its gap e to the rest the
    // inputs set then within those bounds less the rest's range; from the Time on, |gx Φʲ e| at most
    // Σ|gx Φʲ| times e's largest; the rest, the inputs' responses and the tails as above, the inputs as
    // declared after the Trigger too: the Trigger's own logic not read)
    if !aforms.is_empty() {
        let emax: Vec<f64> = (0..n)
            .map(|i| {
                let rc = -(mf0[i] + (0..nl).map(|l| mb[l][i] * mid[l]).sum::<f64>());
                let rh: f64 = (0..nl).filter(|l| varied[*l].3 || slow[*l]).map(|l| mb[l][i].abs() * half[l]).sum();
                let (lo, hi) = (bounds[i].1 - start[m.states[i].0 as usize] - rc - rh, bounds[i].2 - start[m.states[i].0 as usize] - rc + rh);
                lo.abs().max(hi.abs())
            })
            .collect();
        let e_inf = emax.iter().cloned().fold(0.0, f64::max);
        let fast: Vec<bool> = (0..nl).map(|l| !varied[l].3 && !slow[l]).collect();
        for (j, f, at) in &aforms {
            let gx = &f.g[..n];
            let g1: f64 = gx.iter().map(|x| x.abs()).sum();
            let (mut tr, mut sum, mut tail, mut pmax) = (0.0f64, 0.0, 0.0, 0.0f64);
            let mut pk: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|c| if i == c { 1.0 } else { 0.0 }).collect()).collect();
            for kk in 0..k {
                let v: Vec<f64> = (0..n).map(|c| (0..n).map(|i| gx[i] * pk[i][c]).sum()).collect();
                if kk >= *at {
                    tr = tr.max(v.iter().zip(&emax).map(|(a, e)| a.abs() * e).sum());
                }
                pmax = pmax.max(inf_norm(&pk));
                for l in 0..nl {
                    if fast[l] {
                        let pg = mv(&pk, &gb[l]);
                        sum += v.iter().zip(&gb[l]).map(|(a, b)| a * b).sum::<f64>().abs() * half[l];
                        tail += pg.iter().map(|x| x.abs()).fold(0.0, f64::max) * half[l];
                    } else if slow[l] {
                        let pm = mv(&pk, &mb[l]);
                        sum += v.iter().zip(&mb[l]).map(|(a, b)| a * b).sum::<f64>().abs() * dstep[l];
                        tail += pm.iter().map(|x| x.abs()).fold(0.0, f64::max) * dstep[l];
                    }
                }
                pk = mul(&phi, &pk);
            }
            let dot = |w: &[f64]| gx.iter().zip(w).map(|(g, x)| g * x).sum::<f64>();
            let rho: Vec<f64> = (0..nl).map(|l| f.g[n + l] - dot(&mb[l])).collect();
            let mut r_lo = f.y0 - dot(&mf0);
            let mut r_hi = r_lo;
            let mut spread = tr + sum + g1 * q / (1.0 - q) * (pmax * e_inf + tail);
            for l in 0..nl {
                if fast[l] {
                    r_lo += rho[l] * mid[l];
                    r_hi += rho[l] * mid[l];
                    spread += f.g[n + l].abs() * half[l];
                } else {
                    r_lo += rho[l] * mid[l] - rho[l].abs() * half[l];
                    r_hi += rho[l] * mid[l] + rho[l].abs() * half[l];
                }
            }
            let r = 1e-6 * (r_lo.abs().max(r_hi.abs()) + spread).max(1e-9);
            settled[*j] = Ok((r_lo - spread - r, r_hi + spread + r));
        }
    }
    Ok(Cert { horizon: k, q, bounds, region, flow: Flow { modes: vec![], gamma: vec![(vec![], gam)], stray: vec![stray] }, settled })
}
