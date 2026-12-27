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

/// The certificate, or why there is none: a value the loop reads that is not linear in the region, a
/// discrete value its dynamics read that changes, a switch at its branch's edge at the start, a loop not
/// stable, a switch that changes its branch within the bounds (a controller's output at its limit).
pub fn certify(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64], t0: f64, h: f64, outs: &[u32]) -> Result<Cert, String> {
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
    let varied_input = |v: u32| inp.free.contains(&v) || varied.iter().any(|w| w.0 == v);
    // (a discrete value the dynamics read stays as it starts: its update reads no state, no input that
    // changes, no time, through the branches decided at the start, only values that stay too; a latch a
    // level sets is a mode, not this region's)
    fn stays(m: &Model, src: &std::collections::HashMap<u32, N>, v: u32, varied_input: &dyn Fn(u32) -> bool, decided: &dyn Fn(N) -> Option<bool>, memo: &mut std::collections::HashMap<u32, bool>) -> bool {
        if let Some(&b) = memo.get(&v) {
            return b;
        }
        memo.insert(v, true);
        let var = &m.vars[v as usize];
        let b = match var.kind {
            Kind::State | Kind::Time => false,
            Kind::Input => !varied_input(v),
            Kind::Pre => m.pre.iter().find(|p| p.0 == v).is_some_and(|p| stays(m, src, p.1, varied_input, decided, memo)),
            _ => match src.get(&v) {
                None => false,
                Some(&n) => {
                    let (mut stack, mut seen, mut ok) = (vec![n], std::collections::HashSet::new(), true);
                    while let Some(x) = stack.pop() {
                        if !ok || !seen.insert(x) {
                            continue;
                        }
                        match m.node(x) {
                            Node::Var(w) => ok = stays(m, src, w, varied_input, decided, memo),
                            Node::Ite(c, a, b) => match decided(c) {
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
    let mut memo: std::collections::HashMap<u32, bool> = Default::default();
    // (a value of the loop: one that varies with a state or an input that varies; a product of two, a
    // quotient by one, a function of one is not linear, however smooth: a tank's outflow √h)
    let varies = |x: N| nv_[x.0 as usize].grad(nv).iter().any(|g| g.0 != 0.0 || g.1 != 0.0);
    // (the derivatives' cone: the switches they pass, each with the unknown it is in)
    let mut switches: Vec<(String, N, N)> = vec![];
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<(N, u32)> = m.states.iter().map(|(_, d)| src.get(d).map(|n| (*n, *d)).ok_or_else(|| format!("{}'s derivative solved in a loop", m.vars[*d as usize].name))).collect::<Result<_, _>>()?;
    while let Some((x, at)) = stack.pop() {
        if !seen.insert(x) {
            continue;
        }
        let name = || m.vars[at as usize].name.clone();
        match m.node(x) {
            Node::Var(v) => {
                let var = &m.vars[v as usize];
                if var.kind == Kind::Time {
                    return Err("the derivatives read the time".into());
                }
                if var.boolean && var.kind == Kind::Input && inp.free.contains(&v) {
                    return Err(format!("{} changes the dynamics (a mode)", var.name));
                }
                if var.kind == Kind::Pre || held.contains(&v) {
                    let now = if var.kind == Kind::Pre { m.pre.iter().find(|p| p.0 == v).map_or(v, |p| p.1) } else { v };
                    if !stays(m, &src, now, &varied_input, &decided, &mut memo) {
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
            Node::Bin(Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge, a, b) => {
                switches.push((name(), a, b));
                stack.extend([(a, at), (b, at)]);
            }
            Node::Un(Un::Abs | Un::Sign | Un::Floor | Un::Ceil, a) => {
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
        let (Some(fp), Some(fq)) = (form(dp), form(dq)) else { continue };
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
    // (stable: Φᴷ contracts; K at most a million steps)
    let (mut pk, mut k, q_goal) = ((0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect::<Vec<f64>>()).collect::<Vec<_>>(), 0usize, 1e-3);
    let mut powers: Vec<Vec<Vec<f64>>> = vec![];
    while inf_norm(&pk) > q_goal {
        if k >= 1_000_000 || !pk.iter().flatten().all(|x| x.is_finite()) {
            return Err(format!("the loop is not stable: its step's powers do not contract within {} s", (k as f64 * h).round()));
        }
        powers.push(pk.clone());
        pk = mul(&phi, &pk);
        k += 1;
    }
    let q = inf_norm(&pk);
    // (the rest the inputs set: ξ* = -A⁻¹(f₀ + Bω); the start's transient z = -ξ*; Γ B for the inputs
    // new at each step)
    let rest = |om: &[f64]| -> Option<Vec<f64>> { solve(&a, &(0..n).map(|i| -(f0[i] + bm[i].iter().zip(om).map(|(x, y)| x * y).sum::<f64>())).collect::<Vec<_>>()) };
    let cidx: Vec<usize> = (0..varied.len()).filter(|l| varied[*l].3).collect();
    let ridx: Vec<usize> = (0..varied.len()).filter(|l| !varied[*l].3).collect();
    let mid = |l: usize| 0.5 * (varied[l].1 + varied[l].2) - start[varied[l].0 as usize];
    let half = |l: usize| 0.5 * (varied[l].2 - varied[l].1);
    let gb: Vec<Vec<f64>> = (0..n).map(|i| ridx.iter().map(|&l| (0..n).map(|j| gam[i][j] * bm[j][l]).sum()).collect()).collect();
    // (each corner of the constant inputs' box, the step's inputs at their middle: the rest and its powers)
    let corners: Vec<Vec<f64>> = (0..1usize << cidx.len())
        .map(|c| {
            let mut om = vec![0.0; varied.len()];
            for (b, &l) in cidx.iter().enumerate() {
                om[l] = if c >> b & 1 == 1 { varied[l].2 } else { varied[l].1 } - start[varied[l].0 as usize];
            }
            for &l in &ridx {
                om[l] = mid(l);
            }
            om
        })
        .collect();
    let mut trans: Vec<(Vec<f64>, Vec<Vec<f64>>, f64)> = vec![];
    for om in &corners {
        let xs = rest(om).ok_or("the loop has no rest (its matrix singular)")?;
        let z: Vec<f64> = xs.iter().map(|x| -x).collect();
        let path: Vec<Vec<f64>> = powers.iter().map(|p| mv(p, &z)).collect();
        let mx = path.iter().map(|v| v.iter().map(|x| x.abs()).fold(0.0, f64::max)).fold(0.0, f64::max);
        trans.push((xs, path, mx));
    }
    // (the step response of the inputs new at each step: |Φʲ Γ B| per input, summed; the tail by q)
    let resp: Vec<Vec<Vec<f64>>> = powers.iter().map(|p| mul(p, &gb)).collect();
    let resp_inf: f64 = resp.iter().map(|r| r.iter().map(|row| row.iter().enumerate().map(|(c, x)| x.abs() * half(ridx[c])).sum::<f64>()).fold(0.0, f64::max)).sum();
    let bound = |f: &Form| -> (f64, f64) {
        let gx = &f.g[..n];
        let g1: f64 = gx.iter().map(|x| x.abs()).sum();
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for (om, (xs, path, mx)) in corners.iter().zip(&trans) {
            let at_rest = f.y0 + gx.iter().zip(xs).map(|(g, x)| g * x).sum::<f64>() + f.g[n..].iter().zip(om).map(|(g, w)| g * w).sum::<f64>();
            let tr: Vec<f64> = path.iter().map(|v| gx.iter().zip(v).map(|(g, x)| g * x).sum()).collect();
            let tail = g1 * q / (1.0 - q) * mx;
            hi = hi.max(at_rest + tr.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + tail);
            lo = lo.min(at_rest + tr.iter().cloned().fold(f64::INFINITY, f64::min) - tail);
        }
        let sum: f64 = resp.iter().map(|r| (0..ridx.len()).map(|c| gx.iter().zip(r).map(|(g, row)| g * row[c]).sum::<f64>().abs() * half(ridx[c])).sum::<f64>()).sum();
        let feed: f64 = ridx.iter().map(|&l| f.g[n + l].abs() * half(l)).sum();
        let spread = sum + g1 * q / (1.0 - q) * resp_inf + feed;
        // (rounding: a millionth of the values' size)
        let r = 1e-6 * (lo.abs().max(hi.abs()) + spread).max(1e-9);
        (lo - spread - r, hi + spread + r)
    };
    let unit = |j: usize| Form { y0: start[m.states[j].0 as usize], g: (0..nv).map(|i| if i == j { 1.0 } else { 0.0 }).collect() };
    let mut bounds: Vec<(u32, f64, f64)> = (0..n).map(|j| (m.states[j].0, bound(&unit(j)))).map(|(v, (lo, hi))| (v, lo, hi)).collect();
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
    for (label, f, sign) in &forms {
        let (lo, hi) = bound(f);
        let margin: f64 = f.g[..n].iter().zip(&between).map(|(g, b)| g.abs() * b).sum();
        if (*sign > 0.0 && lo - margin <= 0.0) || (*sign < 0.0 && hi + margin >= 0.0) {
            return Err(format!("{label}: a switch it passes changes its branch within the loop's bounds (between {} and {} where it starts at {}): a limit reached", super::induct::show(lo - margin), super::induct::show(hi + margin), super::induct::show(f.y0)));
        }
        region.push((label.clone(), lo - margin, hi + margin));
    }
    for &u in outs {
        if bounds.iter().any(|b| b.0 == u) {
            continue;
        }
        if let Some(f) = form(&vals[u as usize]) {
            let (lo, hi) = bound(&f);
            bounds.push((u, lo, hi));
        }
    }
    Ok(Cert { horizon: k, q, bounds, region, flow: Flow { modes: vec![], gamma: vec![(vec![], gam)], stray: vec![stray] } })
}
