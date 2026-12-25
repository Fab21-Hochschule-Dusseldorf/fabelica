//! An instant enclosed over a set: its explicit blocks in affine arithmetic, a loop's solution as the
//! affine part of a Newton step from the solution at the set's center plus an error box shown to hold
//! a solution for every point of the set (e ∈ E ⇒ e - C·r(A + e) ∈ E: Brouwer's fixed point).

use crate::affine::{Aff, Tri, Val};
use crate::model::{Bin, Model, Node, N};
use crate::point;
use crate::tape::{run_forced, TLoop, TStep, Tape};

#[derive(Default)]
pub struct Syms {
    pub next: u32,
}

impl Syms {
    pub fn fresh(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }
}

pub struct Work {
    pub nv: Vec<Val>,
    pub nf: Vec<f64>,
    /// comparisons taken as given (a crossing's new side, within a step)
    pub force: Vec<(N, bool)>,
}

impl Work {
    pub fn new(m: &Model) -> Work {
        Work { nv: vec![Val::B(Tri::F); m.nodes.len()], nf: vec![0.0; m.nodes.len()], force: vec![] }
    }
}

/// Encloses the instant: `vals` holds the given values over the set, `guess` a point solution near its
/// center (the loops' Newton starts there; updated). Returns the discrete unknowns of loops it could
/// not decide over the set (their definitions' nodes).
pub fn instant(m: &Model, tape: &Tape, vals: &mut [Val], guess: &mut [f64], syms: &mut Syms, w: &mut Work, forced: &[(u32, Val)]) -> Result<Vec<N>, (String, Vec<N>)> {
    let mut issues = vec![];
    // the point solution at the set's center, beside the enclosure: the loops expand around it
    let mut cv: Vec<f64> = vals.iter().enumerate().map(|(i, v)| if m.vars[i].kind == crate::model::Kind::Unknown { guess[i] } else { v.center() }).collect();
    for s in &tape.steps {
        match s {
            TStep::Assign { seg, var, value } => {
                run_forced(m, seg, &mut w.nv, vals, &w.force);
                kinks(m, seg, &w.nv, &mut issues);
                vals[*var as usize] = w.nv[value.0 as usize].clone();
                run_forced(m, seg, &mut w.nf, &cv, &w.force);
                cv[*var as usize] = w.nf[value.0 as usize];
                // a Boolean taken as one of its values (the other is enclosed on its own), a discrete
                // value held through a step
                if let Some((_, v)) = forced.iter().find(|f| f.0 == *var) {
                    vals[*var as usize] = v.clone();
                    cv[*var as usize] = v.center();
                }
            }
            TStep::Loop(lp) => {
                run_forced(m, &lp.before, &mut w.nv, vals, &w.force);
                run_forced(m, &lp.before, &mut w.nf, &cv, &w.force);
                if let Err(e) = solve(m, lp, vals, &mut cv, syms, w, &mut issues) {
                    let names: Vec<&str> = lp.tears.iter().map(|t| m.vars[*t as usize].name.as_str()).collect();
                    return Err((format!("{e} (the loop of {})", names.join(", ")), issues));
                }
            }
        }
    }
    for (i, v) in m.vars.iter().enumerate() {
        if v.kind == crate::model::Kind::Unknown {
            guess[i] = cv[i];
        }
    }
    Ok(issues)
}

fn residuals(m: &Model, lp: &TLoop, vals: &mut [Val], w: &mut Work) -> Vec<Aff> {
    for (seg, v, x) in &lp.assigns {
        run_forced(m, seg, &mut w.nv, vals, &w.force);
        vals[*v as usize] = w.nv[x.0 as usize].clone();
    }
    run_forced(m, &lp.residuals.0, &mut w.nv, vals, &w.force);
    lp.residuals.1.iter().map(|r| w.nv[r.0 as usize].aff()).collect()
}

fn maxabs(a: &Aff) -> f64 {
    a.lo().abs().max(a.hi().abs())
}

fn solve(m: &Model, lp: &TLoop, vals: &mut [Val], cv: &mut Vec<f64>, syms: &mut Syms, w: &mut Work, issues: &mut Vec<N>) -> Result<(), String> {
    let n = lp.tears.len();
    // the point solution at the set's center (its unknowns start from the guess in cv)
    point::solve_loop(m, lp, &mut w.nf, cv, &w.force)?;
    let cv_after = cv.clone();
    for &md in &lp.modes {
        vals[md as usize] = Val::B(if cv[md as usize] != 0.0 { Tri::T } else { Tri::F });
    }
    if n > 0 {
        let zc: Vec<f64> = lp.tears.iter().map(|t| cv[*t as usize]).collect();
        // the Jacobian at the center, by differences, and its inverse C
        let r0f = point::residuals(m, lp, &mut w.nf, cv, &w.force);
        let mut jac = vec![vec![0.0; n]; n];
        for j in 0..n {
            let h = 1e-7 * zc[j].abs().max(1e-6);
            cv[lp.tears[j] as usize] = zc[j] + h;
            let rj = point::residuals(m, lp, &mut w.nf, cv, &w.force);
            cv[lp.tears[j] as usize] = zc[j];
            for i in 0..n {
                jac[i][j] = (rj[i] - r0f[i]) / h;
            }
        }
        let mut c = vec![vec![0.0; n]; n];
        for k in 0..n {
            let mut e = vec![0.0; n];
            e[k] = 1.0;
            let col = point::lu_solve(jac.clone(), e).ok_or("a singular Jacobian at the center")?;
            for i in 0..n {
                c[i][k] = col[i];
            }
        }
        let combine = |base: &[Aff], r: &[Aff], sign: f64| -> Vec<Aff> {
            (0..n)
                .map(|i| {
                    let mut acc = base[i].clone();
                    for k in 0..n {
                        acc = Aff::lin(1.0, &acc, sign * c[i][k], &r[k], 0.0);
                    }
                    acc
                })
                .collect()
        };
        // the affine part: one Newton step over the set from the center's solution
        for (i, &t) in lp.tears.iter().enumerate() {
            vals[t as usize] = Val::A(Aff::konst(zc[i]));
        }
        let r0 = residuals(m, lp, vals, w);
        let base: Vec<Aff> = zc.iter().map(|z| Aff::konst(*z)).collect();
        let a = combine(&base, &r0, -1.0);
        for (i, &t) in lp.tears.iter().enumerate() {
            vals[t as usize] = Val::A(a[i].clone());
        }
        let r1 = residuals(m, lp, vals, w);
        let zero: Vec<Aff> = vec![Aff::konst(0.0); n];
        let d1 = combine(&zero, &r1, 1.0);
        let mut wr: Vec<f64> = (0..n).map(|i| 1.5 * maxabs(&d1[i]) + 1e-12 * (1.0 + zc[i].abs())).collect();
        let mut ok = false;
        for _attempt in 0..6 {
            if wr.iter().any(|x| !x.is_finite()) {
                break;
            }
            let eta: Vec<u32> = (0..n).map(|_| syms.fresh()).collect();
            let e: Vec<Aff> = (0..n).map(|i| Aff::sym(0.0, eta[i], wr[i])).collect();
            for (i, &t) in lp.tears.iter().enumerate() {
                vals[t as usize] = Val::A(a[i].add(&e[i]));
            }
            let r = residuals(m, lp, vals, w);
            let k = combine(&e, &r, -1.0);
            if (0..n).all(|i| k[i].lo() > -wr[i] && k[i].hi() < wr[i]) {
                ok = true;
                break;
            }
            for i in 0..n {
                wr[i] = (2.0 * wr[i]).max(1.2 * maxabs(&k[i]));
            }
        }
        if !ok {
            // where the affine test cannot contract (a kink at the solution): the interval Krawczyk test
            if let Some(e) = krawczyk(m, lp, vals, &a, &c, &wr, w) {
                for (i, &t) in lp.tears.iter().enumerate() {
                    vals[t as usize] = Val::A(a[i].add(&Aff::sym(0.0, syms.fresh(), e[i])));
                }
                residuals(m, lp, vals, w);
                ok = true;
            }
        }
        if !ok {
            // the loop's kinks and modes over the set (the reach splits along the last one found)
            for (seg, _, _) in &lp.assigns {
                kinks(m, seg, &w.nv, issues);
            }
            kinks(m, &lp.residuals.0, &w.nv, issues);
            run_forced(m, &lp.checks.0, &mut w.nv, vals, &w.force);
            if let Some((_, d)) = lp.checks.1.iter().find(|(md, d)| w.nv[d.0 as usize].tri() != vals[*md as usize].tri()) {
                issues.push(*d);
            }
            return Err("its solution could not be enclosed over the set".into());
        }
        *cv = cv_after;
        point::residuals(m, lp, &mut w.nf, cv, &w.force);
    } else {
        residuals(m, lp, vals, w);
    }
    for (seg, _, _) in &lp.assigns {
        kinks(m, seg, &w.nv, issues);
    }
    kinks(m, &lp.residuals.0, &w.nv, issues);
    // the discrete unknowns, as their definitions give them over the set
    run_forced(m, &lp.checks.0, &mut w.nv, vals, &w.force);
    for (md, d) in &lp.checks.1 {
        let got = w.nv[d.0 as usize].tri();
        if got != vals[*md as usize].tri() {
            issues.push(*d);
        }
    }
    Ok(())
}

/// Krawczyk's test over intervals: the error e of the tears around their affine part a solves
/// e = e - C·r(a + e); with H ⊇ -C·r(a) (affine, over the set) and J ⊇ the residuals' Jacobian over
/// a + E, H + (I - C·J)·E inside E holds one solution for every point of the set. Returns E's radii.
fn krawczyk(m: &Model, lp: &TLoop, vals: &mut [Val], a: &[Aff], c: &[Vec<f64>], wr: &[f64], w: &mut Work) -> Option<Vec<f64>> {
    use crate::affine::{iadd, imul, I};
    use crate::slope::Dv;
    let n = lp.tears.len();
    for (i, &t) in lp.tears.iter().enumerate() {
        vals[t as usize] = Val::A(a[i].clone());
    }
    let ra = residuals(m, lp, vals, w);
    let h0: Vec<I> = (0..n)
        .map(|i| {
            let mut acc = Aff::konst(0.0);
            for k in 0..n {
                acc = Aff::lin(1.0, &acc, -c[i][k], &ra[k], 0.0);
            }
            (acc.lo(), acc.hi())
        })
        .collect();
    if h0.iter().any(|h| !(h.0.is_finite() && h.1.is_finite())) {
        return None;
    }
    let to_dv = |v: &Val| -> Dv {
        match v {
            Val::B(b) => Dv::B(*b),
            Val::A(x) => Dv::konst_i((x.lo(), x.hi())),
        }
    };
    let mut e: Vec<f64> = (0..n).map(|i| (2.0 * h0[i].0.abs().max(h0[i].1.abs())).max(wr[i].min(1e300) * 1e-3) + 1e-12 * (1.0 + a[i].c.abs())).collect();
    for _attempt in 0..10 {
        let mut nd: Vec<Dv> = w.nv.iter().map(to_dv).collect();
        let mut vd: Vec<Dv> = vals.iter().map(to_dv).collect();
        for (i, &t) in lp.tears.iter().enumerate() {
            vd[t as usize] = Dv::var(iadd((a[i].lo(), a[i].hi()), (-e[i], e[i])), i, n);
        }
        for (seg, v, x) in &lp.assigns {
            run_forced(m, seg, &mut nd, &vd, &w.force);
            vd[*v as usize] = nd[x.0 as usize].clone();
        }
        run_forced(m, &lp.residuals.0, &mut nd, &vd, &w.force);
        let jac: Vec<Vec<I>> = lp.residuals.1.iter().map(|r| nd[r.0 as usize].grad(n)).collect();
        let mut fits = true;
        let mut k_rad = vec![0.0; n];
        for i in 0..n {
            let mut ki = h0[i];
            for j in 0..n {
                // (I - C·J)_ij
                let mut mij: I = if i == j { (1.0, 1.0) } else { (0.0, 0.0) };
                for k in 0..n {
                    mij = iadd(mij, imul((-c[i][k], -c[i][k]), jac[k][j]));
                }
                ki = iadd(ki, imul(mij, (-e[j], e[j])));
            }
            k_rad[i] = ki.0.abs().max(ki.1.abs());
            if !(ki.0 > -e[i] && ki.1 < e[i]) {
                fits = false;
            }
        }
        if fits {
            return Some(e);
        }
        if k_rad.iter().any(|x| !x.is_finite()) {
            return None;
        }
        for i in 0..n {
            e[i] = (1.5 * k_rad[i]).max(1.2 * e[i]);
        }
    }
    None
}

/// Where a segment's enclosure joins two branches it could not choose between, or takes a minimum or
/// maximum of overlapping operands: a kink, better split than joined.
fn kinks(m: &Model, seg: &crate::tape::Seg, nv: &[Val], out: &mut Vec<N>) {
    for &n in &seg.nodes {
        match m.node(n) {
            Node::Ite(c, a, b) if nv[c.0 as usize].tri() == Tri::U => {
                if let (Val::A(x), Val::A(y)) = (&nv[a.0 as usize], &nv[b.0 as usize]) {
                    let d = x.sub(y);
                    if d.c.abs() + d.rad() > 1e-9 * (1.0 + x.c.abs().max(y.c.abs())) {
                        out.push(c);
                    }
                }
            }
            Node::Bin(Bin::Min | Bin::Max, a, b) => {
                let (x, y) = (nv[a.0 as usize].aff(), nv[b.0 as usize].aff());
                if x.lo() < y.hi() && y.lo() < x.hi() && !(x.is_const() && y.is_const()) {
                    out.push(n);
                }
            }
            _ => {}
        }
    }
}

/// The comparison an undecided Boolean comes from: its difference (lhs - rhs) over the set.
/// (with the comparison it is the difference of, where it is one: Lt, Le, Gt, Ge)
pub fn culprit(m: &Model, n: N, nv: &[Val], defs: &std::collections::HashMap<u32, N>) -> Option<(Aff, Option<N>)> {
    let mut stack = vec![n];
    let mut seen = std::collections::HashSet::new();
    while let Some(x) = stack.pop() {
        if !seen.insert(x) {
            continue;
        }
        let undecided = matches!(nv[x.0 as usize], Val::B(Tri::U)) || matches!(&nv[x.0 as usize], Val::A(a) if !a.is_const());
        match m.node(x) {
            Node::Bin(Bin::Min | Bin::Max, a, b) => {
                let d = nv[a.0 as usize].aff().sub(&nv[b.0 as usize].aff());
                if !d.t.is_empty() {
                    return Some((d, None));
                }
            }
            Node::Bin(o @ (Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge | Bin::Eq | Bin::Ne), a, b) if undecided => {
                let d = nv[a.0 as usize].aff().sub(&nv[b.0 as usize].aff());
                if !d.t.is_empty() {
                    return Some((d, (!matches!(o, Bin::Eq | Bin::Ne)).then_some(x)));
                }
            }
            // an undecided variable: where it is defined
            Node::Var(v) if undecided => stack.extend(defs.get(&v).copied()),
            Node::Un(_, a) if undecided => stack.push(a),
            Node::Bin(_, a, b) if undecided => stack.extend([a, b]),
            Node::Ite(c, a, b) if undecided => stack.extend([c, a, b]),
            _ => {}
        }
    }
    None
}
