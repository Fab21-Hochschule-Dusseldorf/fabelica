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
use fabelica_prove::tape::{TStep, Tape};

pub struct NlCert {
    /// the level V stays at most
    pub level: f64,
    /// the boxes it took
    pub boxes: usize,
    /// each state's and each value's asked for least and greatest at any sample of any run
    pub bounds: Vec<(u32, f64, f64)>,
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

/// The certificate, or why there is none: a discrete value the dynamics read that changes, the time read,
/// a loop of equations, no rest, the step not stable there, no level its boxes show kept.
pub fn certify(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64], t0: f64, h: f64, outs: &[u32]) -> Result<NlCert, String> {
    let n = m.states.len();
    if n == 0 {
        return Err("no states".into());
    }
    // (boxes in more dimensions than some dozens do not cover a level set in any time)
    if n > 30 {
        return Err(format!("{n} states, more than 30: not by a Lyapunov function's boxes"));
    }
    let varied: Vec<(u32, f64, f64)> = inp.constant.iter().chain(&inp.ranges).copied().collect();
    let nl = varied.len();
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
                    if !stays(m, &src, now, &varied_input, &decided, &mut memo) {
                        return Err(format!("{}: a discrete value the dynamics read that changes (a mode)", m.vars[now as usize].name));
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
                vals[*var as usize] = d;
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
    let x0: Vec<f64> = m.states.iter().map(|(s, _)| start[*s as usize]).collect();
    let mut xs = x0.clone();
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
    let mut a = phi.clone();
    let norm = |x: &[Vec<f64>]| x.iter().map(|r| r.iter().map(|v| v.abs()).sum::<f64>()).fold(0.0, f64::max);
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
    // (V over a box in affine arithmetic: ‖Lᵀ(x − x*)‖², each square bounded)
    let v_aff = |x: &[Aff]| -> Aff {
        let mut v = Aff::konst(0.0);
        for c in 0..n {
            let mut z = Aff::konst(0.0);
            for i in c..n {
                z = Aff::lin(1.0, &z, lc[i][c], &x[i].shift(-xs[i]), 0.0);
            }
            v = v.add(&z.square());
        }
        v
    };
    // (the step over a box: the states and the varied inputs each a symbol of its own)
    let step = |lo: &[f64], hi: &[f64]| -> Option<(Aff, Option<Aff>)> {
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
        let next: Vec<Aff> = m
            .states
            .iter()
            .enumerate()
            .map(|(j, (_, d))| match &vals[*d as usize] {
                Val::A(f) => Some(Aff::lin(1.0, &xa[j], h, f, 0.0)),
                Val::B(_) => None,
            })
            .collect::<Option<_>>()?;
        // (V over the box, finite; after the step none where it is not finite there, a root of a negative
        // value at a corner outside the level set)
        let (v, v1) = (v_aff(&xa), v_aff(&next));
        v.finite().then_some((v, v1.finite().then_some(v1)))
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
            let (v, v1) = step(&lo, &hi).ok_or("V not finite over a box")?;
            if v.lo() > level || v1.as_ref().is_some_and(|v1| v1.hi() <= level || v1.sub(&v).hi() <= 0.0) {
                continue;
            }
            if depth >= 60 {
                let at: Vec<String> = (0..n).map(|i| format!("{} = {}", m.vars[m.states[i].0 as usize].name, super::induct::show(0.5 * (lo[i] + hi[i])))).collect();
                return Err(format!("a step from {} leaves it", at.join(", ")));
            }
            let k = (0..n + nl).max_by(|a, b| ((hi[*a] - lo[*a]) / width0[*a]).total_cmp(&((hi[*b] - lo[*b]) / width0[*b]))).unwrap_or(0);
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
    // (a value asked for reads only the loop's states, its varied inputs, constants and discrete values that
    // stay: no time, no free Boolean, no count; else none of the certificate's bounds for it)
    let mut reads_ok = |u: u32| -> bool {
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
                Kind::Pre => m.pre.iter().find(|p| p.0 == w).is_some_and(|p| stays(m, &src, p.1, &varied_input, &decided, &mut memo)),
                _ if held.contains(&w) => stays(m, &src, w, &varied_input, &decided, &mut memo),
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
    };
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
                if a.finite() && reads_ok(u) {
                    let (lo, hi) = pad(a.lo(), a.hi());
                    bounds.push((u, lo, hi));
                }
            }
        }
    }
    let _ = t0;
    Ok(NlCert { level, boxes: count, bounds })
}
