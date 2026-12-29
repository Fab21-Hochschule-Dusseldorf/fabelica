//! An instant solved at a point, as the simulator would: explicit blocks evaluated, loops by Newton on
//! their torn unknowns, their discrete unknowns iterated until their definitions agree.

use crate::model::{Bin, Model, Un, N};
use crate::tape::{run, run_forced, Arith, TLoop, TStep, Tape};

impl Arith for f64 {
    fn konst(x: f64) -> Self {
        x
    }
    fn boolean(b: bool) -> Self {
        b as u8 as f64
    }
    fn un(o: Un, a: &f64) -> f64 {
        let x = *a;
        match o {
            Un::Neg => -x,
            Un::Not => (x == 0.0) as u8 as f64,
            Un::Abs => x.abs(),
            Un::Sign => {
                if x > 0.0 {
                    1.0
                } else if x < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }
            Un::Sqrt => x.sqrt(),
            Un::Exp => x.exp(),
            Un::Log => x.ln(),
            Un::Log10 => x.log10(),
            Un::Sin => x.sin(),
            Un::Cos => x.cos(),
            Un::Tan => x.tan(),
            Un::Asin => x.asin(),
            Un::Acos => x.acos(),
            Un::Atan => x.atan(),
            Un::Sinh => x.sinh(),
            Un::Cosh => x.cosh(),
            Un::Tanh => x.tanh(),
            Un::Floor => x.floor(),
            Un::Ceil => x.ceil(),
        }
    }
    fn bin(o: Bin, a: &f64, b: &f64) -> f64 {
        let (x, y) = (*a, *b);
        let t = |c: bool| c as u8 as f64;
        match o {
            Bin::Add => x + y,
            Bin::Sub => x - y,
            Bin::Mul => x * y,
            Bin::Div => x / y,
            Bin::Pow => x.powf(y),
            Bin::Min => x.min(y),
            Bin::Max => x.max(y),
            Bin::Atan2 => x.atan2(y),
            Bin::Lt => t(x < y),
            Bin::Le => t(x <= y),
            Bin::Gt => t(x > y),
            Bin::Ge => t(x >= y),
            Bin::Eq => t(x == y),
            Bin::Ne => t(x != y),
            Bin::And => t(x != 0.0 && y != 0.0),
            Bin::Or => t(x != 0.0 || y != 0.0),
        }
    }
    fn ite(c: &f64, a: &f64, b: &f64) -> f64 {
        if *c != 0.0 {
            *a
        } else {
            *b
        }
    }
}

/// Solves the instant: `vals` holds the given values (states, pre values, inputs, time) and a guess of
/// each unknown a loop tears or guesses; on return, every unknown.
pub fn solve(m: &Model, t: &Tape, vals: &mut [f64]) -> Result<(), String> {
    let mut nv = vec![0.0; m.nodes.len()];
    for s in &t.steps {
        match s {
            TStep::Assign { seg, var, value } => {
                run(m, seg, &mut nv, vals);
                vals[*var as usize] = nv[value.0 as usize];
            }
            TStep::Loop(lp) => {
                run(m, &lp.before, &mut nv, vals);
                solve_loop(m, lp, &mut nv, vals, &[])?;
            }
        }
    }
    Ok(())
}

/// An instant within a step: the values in `held` kept as they are (the step holds them), the
/// comparisons in `force` taken as given (a switch the step stopped at, on its new side), every other
/// unknown solved; each node's value.
pub fn solve_within(m: &Model, t: &Tape, vals: &mut [f64], held: &std::collections::HashSet<u32>, force: &[(N, bool)]) -> Result<Vec<f64>, String> {
    let keep: Vec<u32> = held.iter().copied().collect();
    let mut nv = vec![0.0; m.nodes.len()];
    for s in &t.steps {
        match s {
            TStep::Assign { seg, var, value } => {
                run_forced(m, seg, &mut nv, vals, force);
                if !held.contains(var) {
                    vals[*var as usize] = nv[value.0 as usize];
                }
            }
            TStep::Loop(lp) => {
                run_forced(m, &lp.before, &mut nv, vals, force);
                solve_loop_keeping(m, lp, &mut nv, vals, force, &keep)?;
            }
        }
    }
    run_forced(m, &crate::tape::Seg { nodes: (0..m.nodes.len() as u32).map(N).collect() }, &mut nv, vals, force);
    Ok(nv)
}

/// (the comparisons in `force` taken as given: a cut's or a crossing's side)
pub(crate) fn residuals(m: &Model, lp: &TLoop, nv: &mut [f64], vals: &mut [f64], force: &[(N, bool)]) -> Vec<f64> {
    residuals_keeping(m, lp, nv, vals, force, &[])
}

/// (`keep`: values held as they are, a step's discrete values)
fn residuals_keeping(m: &Model, lp: &TLoop, nv: &mut [f64], vals: &mut [f64], force: &[(N, bool)], keep: &[u32]) -> Vec<f64> {
    for (seg, v, x) in &lp.assigns {
        run_forced(m, seg, nv, vals, force);
        if !keep.contains(v) {
            vals[*v as usize] = nv[x.0 as usize];
        }
    }
    run_forced(m, &lp.residuals.0, nv, vals, force);
    lp.residuals.1.iter().map(|r| nv[r.0 as usize]).collect()
}

pub(crate) fn solve_loop(m: &Model, lp: &TLoop, nv: &mut [f64], vals: &mut [f64], force: &[(N, bool)]) -> Result<(), String> {
    solve_loop_keeping(m, lp, nv, vals, force, &[])
}

fn solve_loop_keeping(m: &Model, lp: &TLoop, nv: &mut [f64], vals: &mut [f64], force: &[(N, bool)], keep: &[u32]) -> Result<(), String> {
    let name = |v: &u32| m.vars[*v as usize].name.clone();
    for _round in 0..20 {
        let guess: Vec<f64> = lp.tears.iter().map(|t| vals[*t as usize]).collect();
        newton(m, lp, nv, vals, force, keep, None)
            .or_else(|e| homotopy(m, lp, nv, vals, force, keep, &guess).map_err(|_| e))
            .map_err(|e| format!("{e}: loop of {}", lp.tears.iter().map(name).collect::<Vec<_>>().join(", ")))?;
        // the discrete unknowns: as their definitions give them now
        run_forced(m, &lp.checks.0, nv, vals, force);
        let mut changed = false;
        for (v, d) in &lp.checks.1 {
            if keep.contains(v) {
                continue;
            }
            let x = nv[d.0 as usize];
            if vals[*v as usize] != x {
                vals[*v as usize] = x;
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
    }
    Err(format!("the discrete unknowns {} do not settle", lp.modes.iter().map(name).collect::<Vec<_>>().join(", ")))
}

/// Where Newton from the guess fails (its first step past a kink, a check valve's closing, onto the far side): the
/// residuals' share at the guess taken away in steps, F(x) = (1 - τ)·F(guess) for τ up to 1, each from the last
/// one's solution; in 8 steps, else 64.
#[allow(clippy::too_many_arguments)]
fn homotopy(m: &Model, lp: &TLoop, nv: &mut [f64], vals: &mut [f64], force: &[(N, bool)], keep: &[u32], guess: &[f64]) -> Result<(), String> {
    let mut last = Err(String::new());
    for k in [8, 64] {
        for (t, x) in lp.tears.iter().zip(guess) {
            vals[*t as usize] = *x;
        }
        let r0 = residuals_keeping(m, lp, nv, vals, force, keep);
        last = (1..=k).try_for_each(|j| {
            let off: Vec<f64> = r0.iter().map(|r| (1.0 - j as f64 / k as f64) * r).collect();
            newton(m, lp, nv, vals, force, keep, Some(&off))
        });
        if last.is_ok() {
            return last;
        }
    }
    last
}

/// `off`: the residuals' target, not zero (the homotopy's steps)
#[allow(clippy::too_many_arguments)]
fn newton(m: &Model, lp: &TLoop, nv: &mut [f64], vals: &mut [f64], force: &[(N, bool)], keep: &[u32], off: Option<&[f64]>) -> Result<(), String> {
    let n = lp.tears.len();
    let residuals_keeping = |m: &Model, lp: &TLoop, nv: &mut [f64], vals: &mut [f64], force: &[(N, bool)], keep: &[u32]| -> Vec<f64> {
        let r = residuals_keeping(m, lp, nv, vals, force, keep);
        match off {
            Some(o) => r.iter().zip(o).map(|(r, o)| r - o).collect(),
            None => r,
        }
    };
    let mut r = residuals_keeping(m, lp, nv, vals, force, keep);
    if n == 0 {
        return Ok(());
    }
    for _it in 0..60 {
        let norm: f64 = r.iter().map(|x| x.abs()).fold(0.0, f64::max);
        if !norm.is_finite() {
            return Err("a residual not finite".into());
        }
        // Jacobian by differences
        let x0: Vec<f64> = lp.tears.iter().map(|t| vals[*t as usize]).collect();
        let mut jac = vec![vec![0.0; n]; n];
        for j in 0..n {
            let h = 1e-7 * x0[j].abs().max(1e-6);
            vals[lp.tears[j] as usize] = x0[j] + h;
            let rj = residuals_keeping(m, lp, nv, vals, force, keep);
            vals[lp.tears[j] as usize] = x0[j];
            for i in 0..n {
                jac[i][j] = (rj[i] - r[i]) / h;
            }
        }
        let dx = lu_solve(jac, r.clone()).ok_or("a singular Jacobian")?;
        // damped: halve until the residual decreases
        let mut lambda = 1.0;
        let mut accepted = false;
        for _ in 0..30 {
            for j in 0..n {
                vals[lp.tears[j] as usize] = x0[j] - lambda * dx[j];
            }
            let rn = residuals_keeping(m, lp, nv, vals, force, keep);
            let nn: f64 = rn.iter().map(|x| x.abs()).fold(0.0, f64::max);
            if nn.is_finite() && (nn < norm || nn == 0.0) {
                r = rn;
                accepted = true;
                break;
            }
            lambda *= 0.5;
        }
        let step: f64 = dx.iter().zip(&x0).map(|(d, x)| (lambda * d).abs() / x.abs().max(1e-9)).fold(0.0, f64::max);
        if !accepted || step < 1e-14 {
            for j in 0..n {
                vals[lp.tears[j] as usize] = x0[j];
            }
            r = residuals_keeping(m, lp, nv, vals, force, keep);
            let norm: f64 = r.iter().map(|x| x.abs()).fold(0.0, f64::max);
            // a point near the solution is enough where it only centers an enclosure (verified after)
            let scale: f64 = x0.iter().map(|x| x.abs()).fold(1.0, f64::max);
            return if norm < 1e-6 * scale { Ok(()) } else { Err(format!("Newton stalls at a residual of {norm:e}")) };
        }
        if step < 1e-13 {
            return Ok(());
        }
    }
    Err("Newton does not converge".into())
}

pub fn lu_solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for k in 0..n {
        let p = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if a[p][k] == 0.0 || !a[p][k].is_finite() {
            return None;
        }
        a.swap(k, p);
        b.swap(k, p);
        for i in k + 1..n {
            let f = a[i][k] / a[k][k];
            for j in k..n {
                a[i][j] -= f * a[k][j];
            }
            b[i] -= f * b[k];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| a[i][j] * x[j]).sum();
        x[i] = (b[i] - s) / a[i][i];
    }
    Some(x)
}

/// One node's value with every variable given (for a pre value of a condition, from a run's values).
pub fn eval_node(m: &Model, n: crate::model::N, vals: &[f64]) -> f64 {
    let mut nodes = vec![];
    let mut seen = vec![false; m.nodes.len()];
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        if std::mem::replace(&mut seen[x.0 as usize], true) {
            continue;
        }
        nodes.push(x);
        match m.node(x) {
            crate::model::Node::Un(_, a) => stack.push(a),
            crate::model::Node::Bin(_, a, b) => stack.extend([a, b]),
            crate::model::Node::Ite(c, a, b) => stack.extend([c, a, b]),
            _ => {}
        }
    }
    nodes.sort();
    let mut nv = vec![0.0; m.nodes.len()];
    run(m, &crate::tape::Seg { nodes }, &mut nv, vals);
    nv[n.0 as usize]
}
