//! Linear analysis of a model linearized at an operating point (x' = A x + B u, y = C x + D u):
//! its poles as modes (natural frequency, damping, time constant, the states that carry each, by
//! their participation), and of each channel u_i → y_j its zeros, frequency response, step
//! response; of a loop opened at an analysis point its margins and the peak of its sensitivity
//! (Ms).

use faer::linalg::solvers::{DenseSolveCore, Solve};
use faer::{c64, Mat};
use serde::{Deserialize, Serialize};

/// A linearized model: its matrices (rows) and the names of its states, inputs, outputs.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Lin {
    pub a: Vec<Vec<f64>>,
    pub b: Vec<Vec<f64>>,
    pub c: Vec<Vec<f64>>,
    pub d: Vec<Vec<f64>>,
    pub states: Vec<String>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

/// A mode: a real pole, or a pair of complex ones (its upper half).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Mode {
    pub re: f64,
    pub im: f64,
    /// natural frequency |λ| in rad/s
    pub wn: f64,
    /// damping -Re λ / |λ| (1 for a real stable pole, negative: unstable)
    pub zeta: f64,
    /// time constant -1 / Re λ (none: not decaying)
    pub tau: Option<f64>,
    /// the states that carry it most, by their participation (0..1, largest 1)
    pub states: Vec<(String, f64)>,
}

/// A loop's margins (L = sign · H at the analysis point; negative feedback: sign -1).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Margins {
    /// gain margin in dB at the phase crossover (none: the phase never crosses -180°)
    pub gm_db: Option<f64>,
    pub w_gm: Option<f64>,
    /// phase margin in degrees at the gain crossover (none: |L| never crosses 1)
    pub pm_deg: Option<f64>,
    pub w_pm: Option<f64>,
    /// the sensitivity's peak max |1 / (1 + L)| (2 and below: robust)
    pub ms: f64,
}

/// A channel u_i → y_j: its zeros, frequency response (ω rad/s, magnitude dB, phase degrees,
/// real, imaginary part), step response, steady gain.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Channel {
    pub input: usize,
    pub output: usize,
    pub zeros: Vec<(f64, f64)>,
    pub w: Vec<f64>,
    pub mag_db: Vec<f64>,
    pub phase_deg: Vec<f64>,
    pub re: Vec<f64>,
    pub im: Vec<f64>,
    pub t: Vec<f64>,
    pub step: Vec<f64>,
    /// H(0) (none: an integrator or a pole at 0)
    pub dc_gain: Option<f64>,
    /// a loop's margins (its channel: the loop's own input to its own output)
    pub margins: Option<Margins>,
    /// no effect at this point: its response 0 at every frequency (a valve at its stop, a drive at
    /// its end position)
    pub none: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Analysis {
    pub modes: Vec<Mode>,
    pub channels: Vec<Channel>,
    /// why something could not be computed (the rest is)
    pub notes: Vec<String>,
}

fn mat(rows: &[Vec<f64>], n: usize, m: usize) -> Mat<f64> {
    Mat::from_fn(n, m, |i, j| rows.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.0))
}

/// The modes of A: its eigenvalues (conjugate pairs once), and for each the states that take
/// part in it: |v_ki · w_ik| (right and left eigenvectors), scaled to the largest.
pub fn modes(l: &Lin) -> Result<Vec<Mode>, String> {
    let n = l.states.len();
    if n == 0 {
        return Ok(vec![]);
    }
    let a = mat(&l.a, n, n);
    let e = a.eigen().map_err(|e| format!("its eigenvalues: {e:?}"))?;
    let (u, s) = (e.U(), e.S().column_vector());
    let w = u.partial_piv_lu().inverse(); // (left eigenvectors: the rows of U⁻¹)
    let mut out: Vec<Mode> = vec![];
    for k in 0..n {
        let lam = s[k];
        if lam.im < -1e-12 * lam.norm().max(1.0) {
            continue; // (its pair: the upper half shown)
        }
        let mut part: Vec<(String, f64)> = (0..n).map(|i| (l.states[i].clone(), (u[(i, k)] * w[(k, i)]).norm())).collect();
        let top = part.iter().map(|p| p.1).fold(0.0, f64::max).max(1e-300);
        part.iter_mut().for_each(|p| p.1 /= top);
        part.sort_by(|a, b| b.1.total_cmp(&a.1));
        part.retain(|p| p.1 >= 0.1);
        part.truncate(4);
        let wn = lam.norm();
        out.push(Mode {
            re: lam.re,
            im: lam.im.max(0.0),
            wn,
            zeta: if wn > 0.0 { -lam.re / wn } else { 0.0 },
            tau: (lam.re < -1e-14).then(|| -1.0 / lam.re),
            states: part,
        });
    }
    // (slowest first: what dominates the response)
    out.sort_by(|a, b| a.wn.total_cmp(&b.wn));
    Ok(out)
}

/// The zeros of channel u_i → y_j: the finite generalized eigenvalues of its Rosenbrock pencil
/// ([A b; c d], [I 0; 0 0]).
pub fn zeros(l: &Lin, i: usize, j: usize) -> Result<Vec<(f64, f64)>, String> {
    let n = l.states.len();
    if n == 0 {
        return Ok(vec![]);
    }
    let at = |r: &[Vec<f64>], p: usize, q: usize| r.get(p).and_then(|x| x.get(q)).copied().unwrap_or(0.0);
    let m = Mat::from_fn(n + 1, n + 1, |p, q| match (p < n, q < n) {
        (true, true) => at(&l.a, p, q),
        (true, false) => at(&l.b, p, i),
        (false, true) => at(&l.c, j, q),
        (false, false) => at(&l.d, j, i),
    });
    let e = Mat::from_fn(n + 1, n + 1, |p, q| if p == q && p < n { 1.0 } else { 0.0 });
    let g = m.generalized_eigen(&e).map_err(|e| format!("its zeros: {e:?}"))?;
    let (sa, sb) = (g.S_a().column_vector(), g.S_b().column_vector());
    let scale = (0..=n).map(|k| sa[k].norm().max(sb[k].norm())).fold(1e-300, f64::max);
    let mut out: Vec<(f64, f64)> = (0..=n)
        .filter(|&k| sb[k].norm() > 1e-10 * scale)
        .map(|k| sa[k] / sb[k])
        .filter(|z| z.norm() < 1e10 && z.re.is_finite() && z.im.is_finite())
        .map(|z| (z.re, if z.im.abs() < 1e-9 * z.norm().max(1.0) { 0.0 } else { z.im }))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    Ok(out)
}

/// The frequencies drawn: three decades below the slowest pole or zero, three above the fastest
/// (none: 0.001 … 1000 rad/s), 400 of them, logarithmic.
pub fn frequencies(modes: &[Mode], zeros: &[(f64, f64)]) -> Vec<f64> {
    let mags: Vec<f64> = modes.iter().map(|m| m.wn).chain(zeros.iter().map(|z| z.0.hypot(z.1))).filter(|w| *w > 1e-12 && w.is_finite()).collect();
    let (lo, hi) = if mags.is_empty() { (1e-3, 1e3) } else { (mags.iter().cloned().fold(f64::MAX, f64::min) / 1e3, mags.iter().cloned().fold(0.0, f64::max) * 1e3) };
    let (a, b) = (lo.log10().floor(), hi.log10().ceil());
    (0..400).map(|k| 10f64.powf(a + (b - a) * k as f64 / 399.0)).collect()
}

/// H(jω) = C (jωI − A)⁻¹ B + D at each ω: rows by frequency, then output, then input.
// ponytail: a dense complex LU per frequency (n³); a Hessenberg form first if models grow past ~300 states
fn response(l: &Lin, w: &[f64]) -> Vec<Vec<Vec<c64>>> {
    let (n, m, p) = (l.states.len(), l.inputs.len(), l.outputs.len());
    let at = |r: &[Vec<f64>], i: usize, j: usize| r.get(i).and_then(|x| x.get(j)).copied().unwrap_or(0.0);
    let b = Mat::from_fn(n, m, |i, j| c64::new(at(&l.b, i, j), 0.0));
    w.iter().map(|&om| {
        let x = if n == 0 {
            Mat::<c64>::zeros(0, m)
        } else {
            let sa = Mat::from_fn(n, n, |i, j| c64::new(-at(&l.a, i, j), if i == j { om } else { 0.0 }));
            sa.partial_piv_lu().solve(&b)
        };
        (0..p).map(|o| (0..m).map(|i| (0..n).fold(c64::new(at(&l.d, o, i), 0.0), |s, k| s + x[(k, i)] * at(&l.c, o, k))).collect()).collect()
    }).collect()
}

/// e^M by scaling and squaring with a Padé approximant of degree 6.
pub(crate) fn expm(a: &Mat<f64>) -> Mat<f64> {
    let n = a.nrows();
    let norm = (0..n).map(|i| (0..n).map(|j| a[(i, j)].abs()).sum::<f64>()).fold(0.0, f64::max);
    let s = if norm > 0.5 { (norm / 0.5).log2().ceil() as i32 } else { 0 };
    let x = a * faer::Scale(0.5f64.powi(s));
    let c = [1.0, 0.5, 5.0 / 44.0, 1.0 / 66.0, 1.0 / 792.0, 1.0 / 15840.0, 1.0 / 665280.0];
    let id = Mat::<f64>::identity(n, n);
    let (mut num, mut den, mut pow) = (id.clone(), id.clone(), id.clone());
    for (k, ck) in c.iter().enumerate().skip(1) {
        pow = &pow * &x;
        num = &num + &pow * faer::Scale(*ck);
        den = &den + &pow * faer::Scale(if k % 2 == 1 { -ck } else { *ck });
    }
    let mut e = den.partial_piv_lu().solve(&num);
    for _ in 0..s {
        e = &e * &e;
    }
    e
}

/// The step responses y(t) of every output to a unit step on input `i` (from the operating
/// point: deviations), over `t`, exactly for the linear model: x_{k+1} = Φ x_k + Γ.
fn steps(l: &Lin, i: usize, t: &[f64]) -> Vec<Vec<f64>> {
    let (n, p) = (l.states.len(), l.outputs.len());
    let at = |r: &[Vec<f64>], a: usize, b: usize| r.get(a).and_then(|x| x.get(b)).copied().unwrap_or(0.0);
    let dt = if t.len() > 1 { t[1] - t[0] } else { 1.0 };
    // ([A b; 0 0] dt)'s exponential: Φ above left, Γ beside it
    let aug = Mat::from_fn(n + 1, n + 1, |r, c| if r < n && c < n { at(&l.a, r, c) * dt } else if r < n && c == n { at(&l.b, r, i) * dt } else { 0.0 });
    let e = expm(&aug);
    let mut x = vec![0.0; n];
    t.iter().map(|_| {
        let y: Vec<f64> = (0..p).map(|o| at(&l.d, o, i) + (0..n).map(|k| at(&l.c, o, k) * x[k]).sum::<f64>()).collect();
        x = (0..n).map(|r| (0..n).map(|k| e[(r, k)] * x[k]).sum::<f64>() + e[(r, n)]).collect();
        y
    }).collect::<Vec<_>>().into_iter().fold(vec![vec![]; p], |mut acc, y| {
        y.into_iter().enumerate().for_each(|(o, v)| acc[o].push(v));
        acc
    })
}

/// A loop's margins from its frequency response L(jω) (already times its sign).
pub fn margins(w: &[f64], l: &[c64]) -> Margins {
    let mut m = Margins { ms: l.iter().map(|v| 1.0 / (c64::new(1.0, 0.0) + v).norm()).fold(0.0, f64::max), ..Default::default() };
    let ph = unwrap(&l.iter().map(|v| v.im.atan2(v.re).to_degrees()).collect::<Vec<_>>());
    let mag: Vec<f64> = l.iter().map(|v| v.norm()).collect();
    for k in 1..w.len() {
        // (between two samples, on log ω: linear)
        let f = |a: f64, b: f64, at: f64| ((at - a) / (b - a)).clamp(0.0, 1.0);
        let lw = |t: f64| 10f64.powf(w[k - 1].log10() + t * (w[k].log10() - w[k - 1].log10()));
        if m.pm_deg.is_none() && (mag[k - 1] - 1.0) * (mag[k] - 1.0) <= 0.0 && mag[k - 1] != mag[k] {
            let t = f(mag[k - 1].ln(), mag[k].ln(), 0.0);
            let p = ph[k - 1] + t * (ph[k] - ph[k - 1]);
            m.pm_deg = Some((p + 180.0).rem_euclid(360.0) - if (p + 180.0).rem_euclid(360.0) > 180.0 { 360.0 } else { 0.0 });
            m.w_pm = Some(lw(t));
        }
        // (the phase through -180° + k·360°)
        let (a, b) = (ph[k - 1] + 180.0, ph[k] + 180.0);
        let cross = (a / 360.0).floor() != (b / 360.0).floor() || a.rem_euclid(360.0) == 0.0;
        if m.gm_db.is_none() && cross && ph[k] != ph[k - 1] {
            let edge = 360.0 * (a.max(b) / 360.0).floor();
            let t = f(a, b, edge);
            let g = mag[k - 1].ln() + t * (mag[k].ln() - mag[k - 1].ln());
            m.gm_db = Some(-20.0 * g / std::f64::consts::LN_10);
            m.w_gm = Some(lw(t));
        }
    }
    m
}

/// A phase in degrees made continuous (no jumps of 360°).
fn unwrap(ph: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::with_capacity(ph.len());
    for &p in ph {
        let q = match out.last() {
            Some(&last) => p + 360.0 * ((last - p) / 360.0).round(),
            None => p,
        };
        out.push(q);
    }
    out
}

/// Everything shown of a linearized model: its modes; each channel's zeros, responses; the
/// margins of the loops (`loops`: an input and an output index of the same analysis point, and
/// its sign, -1 for negative feedback).
pub fn analyze(l: &Lin, loops: &[(usize, usize, f64)]) -> Analysis {
    let mut out = Analysis::default();
    out.modes = modes(l).unwrap_or_else(|e| {
        out.notes.push(e);
        vec![]
    });
    let (m, p) = (l.inputs.len(), l.outputs.len());
    let pairs: Vec<(usize, usize)> = (0..m).flat_map(|i| (0..p).map(move |o| (i, o))).take(64).collect();
    if m * p > 64 {
        out.notes.push(format!("{} of its {} channels shown", 64, m * p));
    }
    let all_zeros: Vec<Vec<(f64, f64)>> = pairs.iter().map(|&(i, o)| zeros(l, i, o).unwrap_or_else(|e| {
        out.notes.push(e);
        vec![]
    })).collect();
    let w = frequencies(&out.modes, &all_zeros.concat());
    let h = response(l, &w);
    // (the step's time: six of the slowest decaying mode's time constants, else 10 s. A mode ten
    // thousand times slower than the fastest is as good as an integrator over any time worth
    // showing, a tank's temperature beside a pump's lag: not what the step's time goes by)
    let quick = out.modes.iter().filter_map(|m| m.tau).fold(f64::MAX, f64::min);
    let slow = out.modes.iter().filter_map(|m| m.tau).filter(|t| *t <= 1e4 * quick).fold(0.0, f64::max);
    let fast = out.modes.iter().map(|m| m.wn).fold(0.0, f64::max);
    let span = if slow > 0.0 { 6.0 * slow } else if fast > 0.0 { 20.0 / fast } else { 10.0 };
    let t: Vec<f64> = (0..400).map(|k| span * k as f64 / 399.0).collect();
    let step_of: Vec<Vec<Vec<f64>>> = (0..m).map(|i| steps(l, i, &t)).collect();
    // (the steady gain: H(jω) as ω goes to 0, where it settles; an integrating channel has none.
    // Not D − C A⁻¹ B: A is singular where a part integrates that this channel does not reach, a
    // drive at rest beside it)
    let slow = out.modes.iter().map(|m| m.wn).filter(|w| *w > 1e-12).fold(f64::MAX, f64::min);
    let eps = if slow < f64::MAX { slow * 1e-7 } else { 1e-9 };
    let low = response(l, &[eps, eps * 10.0]);
    let dc = |i: usize, o: usize| -> Option<f64> {
        let (a, b) = (low[0][o][i], low[1][o][i]);
        (a.norm().is_finite() && (a.norm() - b.norm()).abs() <= 1e-4 * a.norm() + 1e-15).then_some(a.re)
    };
    for (k, &(i, o)) in pairs.iter().enumerate() {
        // (a loop's own channel: shown as its loop transfer L = sign · H, as its margins are read)
        let loop_sign = loops.iter().find(|l| l.0 == i && l.1 == o).map(|l| l.2);
        let s = loop_sign.unwrap_or(1.0);
        let hs: Vec<c64> = h.iter().map(|f| f[o][i] * s).collect();
        let none = hs.iter().all(|v| v.norm() < 1e-14);
        out.channels.push(Channel {
            input: i,
            output: o,
            zeros: all_zeros[k].clone(),
            w: w.clone(),
            mag_db: hs.iter().map(|v| 20.0 * v.norm().max(1e-20).log10()).collect(),
            phase_deg: unwrap(&hs.iter().map(|v| v.im.atan2(v.re).to_degrees()).collect::<Vec<_>>()),
            re: hs.iter().map(|v| v.re).collect(),
            im: hs.iter().map(|v| v.im).collect(),
            t: t.clone(),
            step: step_of[i][o].iter().map(|v| v * s).collect(),
            dc_gain: dc(i, o).map(|v| v * s),
            margins: loop_sign.filter(|_| !none).map(|_| margins(&w, &hs)),
            none,
        });
    }
    out
}

/// The order of the Padé approximant a dead time gets in the rational model (poles, zeros,
/// matrices, a LinearMPC's model): right in phase to some 3/T rad/s.
pub const PADE_ORDER: usize = 3;

/// e^(−sT) as a Padé approximant of order `n`, in controller form: (A, b, c, d).
fn pade(t: f64, n: usize) -> (Vec<Vec<f64>>, Vec<f64>, Vec<f64>, f64) {
    let fact = |k: usize| (1..=k).map(|v| v as f64).product::<f64>();
    let coef = |k: usize| fact(2 * n - k) * fact(n) / (fact(2 * n) * fact(k) * fact(n - k));
    let lead = coef(n) * t.powi(n as i32);
    let d = if n % 2 == 0 { 1.0 } else { -1.0 };
    let den: Vec<f64> = (0..n).map(|k| coef(k) * t.powi(k as i32) / lead).collect();
    let num: Vec<f64> = (0..n).map(|k| coef(k) * (-t).powi(k as i32) / lead).collect();
    let a = (0..n).map(|r| (0..n).map(|c| if r + 1 < n { if c == r + 1 { 1.0 } else { 0.0 } } else { -den[c] }).collect()).collect();
    (a, (0..n).map(|r| if r + 1 == n { 1.0 } else { 0.0 }).collect(), (0..n).map(|k| num[k] - d * den[k]).collect(), d)
}

/// A model linearized with its dead times cut open: after its own inputs and outputs, `plant`
/// has for each dead time an input (what leaves it) and an output (what enters it).
pub struct Cut<'a> {
    pub plant: &'a Lin,
    /// the dead times: their names and times in s
    pub delays: &'a [(String, f64)],
}

/// A cut model with its dead times of 0 closed as the wires they are (what enters one leaves it
/// at once): the plant without their inputs and outputs, and the dead times left.
pub fn wired(plant: &Lin, delays: &[(String, f64)]) -> (Lin, Vec<(String, f64)>) {
    let (mut l, mut left) = (plant.clone(), delays.to_vec());
    while let Some(k) = left.iter().position(|d| d.1 <= 1e-9) {
        let (n, m, p) = (l.states.len(), l.inputs.len() - left.len(), l.outputs.len() - left.len());
        let at = |r: &[Vec<f64>], i: usize, j: usize| r.get(i).and_then(|x| x.get(j)).copied().unwrap_or(0.0);
        let (col, row) = (m + k, p + k);
        // w = z = cz x + dz u + d w: w = (cz x + dz u)/(1 − d), u the inputs left
        let g = 1.0 - at(&l.d, row, col);
        let g = if g.abs() < 1e-12 { 1e-12 } else { g };
        let ins: Vec<usize> = (0..l.inputs.len()).filter(|i| *i != col).collect();
        let outs: Vec<usize> = (0..l.outputs.len()).filter(|o| *o != row).collect();
        let a = (0..n).map(|r| (0..n).map(|c| at(&l.a, r, c) + at(&l.b, r, col) * at(&l.c, row, c) / g).collect()).collect();
        let b = (0..n).map(|r| ins.iter().map(|&i| at(&l.b, r, i) + at(&l.b, r, col) * at(&l.d, row, i) / g).collect()).collect();
        let c = outs.iter().map(|&o| (0..n).map(|c| at(&l.c, o, c) + at(&l.d, o, col) * at(&l.c, row, c) / g).collect()).collect();
        let d = outs.iter().map(|&o| ins.iter().map(|&i| at(&l.d, o, i) + at(&l.d, o, col) * at(&l.d, row, i) / g).collect()).collect();
        l = Lin { a, b, c, d, states: l.states.clone(), inputs: ins.iter().map(|&i| l.inputs[i].clone()).collect(), outputs: outs.iter().map(|&o| l.outputs[o].clone()).collect() };
        left.remove(k);
    }
    (l, left)
}

impl Cut<'_> {
    fn sizes(&self) -> (usize, usize, usize, usize) {
        let nd = self.delays.len();
        (self.plant.states.len(), self.plant.inputs.len() - nd, self.plant.outputs.len() - nd, nd)
    }

    /// The model closed over its dead times' Padé approximants (a dead time of 0: a wire): the
    /// rational model of its own inputs and outputs.
    pub fn rational(&self) -> Lin {
        let (n, m, p, nd) = self.sizes();
        let l = self.plant;
        let at = |r: &[Vec<f64>], i: usize, j: usize| r.get(i).and_then(|x| x.get(j)).copied().unwrap_or(0.0);
        let pades: Vec<_> = self.delays.iter().map(|(_, t)| if *t > 1e-9 { pade(*t, PADE_ORDER) } else { (vec![], vec![], vec![], 1.0) }).collect();
        let offs: Vec<usize> = pades.iter().scan(0, |o, q| { let at = *o; *o += q.1.len(); Some(at) }).collect();
        let np: usize = pades.iter().map(|q| q.1.len()).sum();
        // w = Cp xp + Dp z, z = Cz x + Dzu u + Dzw w: (I − Dp Dzw) w = Cp xp + Dp Cz x + Dp Dzu u
        let mm = Mat::from_fn(nd, nd, |i, j| if i == j { 1.0 } else { 0.0 } - pades[i].3 * at(&l.d, p + i, m + j));
        let rhs = Mat::from_fn(nd, n + np + m, |k, c| {
            if c < n { pades[k].3 * at(&l.c, p + k, c) }
            else if c < n + np { let q = c - n; if q >= offs[k] && q < offs[k] + pades[k].1.len() { pades[k].2[q - offs[k]] } else { 0.0 } }
            else { pades[k].3 * at(&l.d, p + k, c - n - np) }
        });
        let w = if nd == 0 { rhs } else { mm.partial_piv_lu().solve(&rhs) }; // (nd × (n + np + m): w by x, xp, u)
        // z by x, xp, u
        let z = Mat::from_fn(nd, n + np + m, |k, c| (if c < n { at(&l.c, p + k, c) } else if c < n + np { 0.0 } else { at(&l.d, p + k, c - n - np) }) + (0..nd).map(|j| at(&l.d, p + k, m + j) * w[(j, c)]).sum::<f64>());
        let col = |c: usize| if c < n + np { c } else { c }; // (columns as they are: x, xp, then u)
        let row_x = |r: usize, c: usize| (if c < n { at(&l.a, r, c) } else if c < n + np { 0.0 } else { at(&l.b, r, c - n - np) }) + (0..nd).map(|j| at(&l.b, r, m + j) * w[(j, col(c))]).sum::<f64>();
        let row_p = |q: usize, c: usize| {
            let k = (0..nd).rfind(|&k| offs[k] <= q && !pades[k].1.is_empty()).unwrap_or(0);
            let r = q - offs[k];
            (if c >= n && c < n + np && c - n >= offs[k] && c - n < offs[k] + pades[k].1.len() { pades[k].0[r][c - n - offs[k]] } else { 0.0 }) + pades[k].1[r] * z[(k, c)]
        };
        let row_y = |o: usize, c: usize| (if c < n { at(&l.c, o, c) } else if c < n + np { 0.0 } else { at(&l.d, o, c - n - np) }) + (0..nd).map(|j| at(&l.d, o, m + j) * w[(j, c)]).sum::<f64>();
        let ns = n + np;
        Lin {
            a: (0..ns).map(|r| (0..ns).map(|c| if r < n { row_x(r, c) } else { row_p(r - n, c) }).collect()).collect(),
            b: (0..ns).map(|r| (0..m).map(|i| if r < n { row_x(r, ns + i) } else { row_p(r - n, ns + i) }).collect()).collect(),
            c: (0..p).map(|o| (0..ns).map(|c| row_y(o, c)).collect()).collect(),
            d: (0..p).map(|o| (0..m).map(|i| row_y(o, ns + i)).collect()).collect(),
            states: l.states.iter().cloned().chain(self.delays.iter().zip(&pades).flat_map(|((name, _), q)| (1..=q.1.len()).map(move |k| format!("{name} (Padé {k})")))).collect(),
            inputs: l.inputs[..m].to_vec(),
            outputs: l.outputs[..p].to_vec(),
        }
    }

    /// Its frequency response with the dead times as they are, e^(−jωT): rows by frequency,
    /// then output, then input. G = P11 + P12 Δ (I − P22 Δ)⁻¹ P21.
    fn response(&self, w: &[f64]) -> Vec<Vec<Vec<c64>>> {
        let (_, m, p, nd) = self.sizes();
        response(self.plant, w).into_iter().zip(w).map(|(h, &om)| {
            let delta: Vec<c64> = self.delays.iter().map(|(_, t)| c64::new((om * t).cos(), -(om * t).sin())).collect();
            let loopm = Mat::from_fn(nd, nd, |i, j| c64::new(if i == j { 1.0 } else { 0.0 }, 0.0) - h[p + i][m + j] * delta[j]);
            let p21 = Mat::from_fn(nd, m, |k, i| h[p + k][i]);
            let v = if nd == 0 { p21 } else { loopm.partial_piv_lu().solve(&p21) }; // ((I − P22 Δ)⁻¹ P21)
            (0..p).map(|o| (0..m).map(|i| (0..nd).fold(h[o][i], |s, k| s + h[o][m + k] * delta[k] * v[(k, i)])).collect()).collect()
        }).collect()
    }

    /// Every output's response to a unit step on input `i` over `t` (evenly spaced), the dead
    /// times as they are: the plant stepped exactly between samples fine enough for the
    /// shortest dead time, what left a dead time read from what entered it T before.
    fn steps(&self, i: usize, t: &[f64]) -> Vec<Vec<f64>> {
        let (n, m, p, nd) = self.sizes();
        let l = self.plant;
        let at = |r: &[Vec<f64>], a: usize, b: usize| r.get(a).and_then(|x| x.get(b)).copied().unwrap_or(0.0);
        let dt = if t.len() > 1 { t[1] - t[0] } else { 1.0 };
        let least = self.delays.iter().map(|d| d.1).filter(|t| *t > 1e-9).fold(f64::MAX, f64::min);
        // ponytail: at most 200 steps between two samples; a dead time shorter than a 1600th of the
        // step's span is then read a little late
        let sub = if least < f64::MAX { ((8.0 * dt / least).ceil() as usize).clamp(1, 200) } else { 1 };
        let h = dt / sub as f64;
        // ([A b_i Bw; 0] h)'s exponential: Φ, then Γ for the step and for each dead time's output
        let k = n + 1 + nd;
        let aug = Mat::from_fn(k, k, |r, c| if r >= n { 0.0 } else if c < n { at(&l.a, r, c) * h } else if c == n { at(&l.b, r, i) * h } else { at(&l.b, r, m + c - n - 1) * h });
        let e = expm(&aug);
        let mut x = vec![0.0; n];
        // (what entered each dead time, every h, and its integral up to each sample: 0 before the step)
        let (mut entered, mut whole): (Vec<Vec<f64>>, Vec<Vec<f64>>) = (vec![vec![]; nd], vec![vec![0.0]; nd]);
        let v = |e: &[f64], q: usize| e.get(q).copied().unwrap_or_else(|| e.last().copied().unwrap_or(0.0));
        // (what entered at `s` samples, between two linear; its integral from 0 to there)
        let at_time = |e: &[f64], s: f64| if s < 0.0 { 0.0 } else { v(e, s.floor() as usize) + s.fract() * (v(e, s.floor() as usize + 1) - v(e, s.floor() as usize)) };
        let upto = |e: &[f64], c: &[f64], s: f64| if s <= 0.0 { 0.0 } else {
            let (q, f) = (s.floor() as usize, s.fract());
            c.get(q).copied().unwrap_or_else(|| c.last().copied().unwrap_or(0.0)) + f * (v(e, q) + 0.5 * f * (v(e, q + 1) - v(e, q)))
        };
        let mut out = vec![Vec::with_capacity(t.len()); p];
        for step in 0..t.len() * sub {
            let wire = |d: usize| self.delays[d].1 <= 1e-9;
            let back = |d: usize| step as f64 - self.delays[d].1 / h;
            // (what leaves each dead time now: what entered it T ago)
            let mut w: Vec<f64> = (0..nd).map(|d| if wire(d) { 0.0 } else { at_time(&entered[d], back(d)) }).collect();
            // (a dead time of 0 is a wire: what enters it leaves it at once; such ones one after
            // another are settled in a few rounds)
            let z_of = |w: &[f64], x: &[f64]| (0..nd).map(|d| (0..n).map(|c| at(&l.c, p + d, c) * x[c]).sum::<f64>() + at(&l.d, p + d, i) + (0..nd).map(|j| at(&l.d, p + d, m + j) * w[j]).sum::<f64>()).collect::<Vec<f64>>();
            let mut z = z_of(&w, &x);
            for _ in 0..nd {
                (0..nd).filter(|d| wire(*d)).for_each(|d| w[d] = z[d]);
                z = z_of(&w, &x);
            }
            for d in 0..nd {
                if let Some(last) = entered[d].last().copied() {
                    let sum = whole[d].last().copied().unwrap_or(0.0) + 0.5 * (last + z[d]);
                    whole[d].push(sum);
                }
                entered[d].push(z[d]);
            }
            if step % sub == 0 {
                (0..p).for_each(|o| out[o].push((0..n).map(|c| at(&l.c, o, c) * x[c]).sum::<f64>() + at(&l.d, o, i) + (0..nd).map(|j| at(&l.d, o, m + j) * w[j]).sum::<f64>()));
            }
            // (over the step to the next sample: what leaves a dead time at its mean there, so a
            // step that arrives between two samples counts for its share of the time)
            let mean: Vec<f64> = (0..nd).map(|d| if wire(d) { w[d] } else { upto(&entered[d], &whole[d], back(d) + 1.0) - upto(&entered[d], &whole[d], back(d)) }).collect();
            x = (0..n).map(|r| (0..n).map(|c| e[(r, c)] * x[c]).sum::<f64>() + e[(r, n)] + (0..nd).map(|j| e[(r, n + 1 + j)] * mean[j]).sum::<f64>()).collect();
        }
        out
    }

    /// The rational model and what is shown of it: its modes, zeros and steady gains as the
    /// rational model's (a dead time's Padé poles and zeros among them); each channel's
    /// frequency response, margins and step response with the dead times as they are.
    pub fn analyze(&self, loops: &[(usize, usize, f64)]) -> (Lin, Analysis) {
        if self.delays.iter().any(|d| d.1 <= 1e-9) {
            let (plant, delays) = wired(self.plant, self.delays);
            return Cut { plant: &plant, delays: &delays }.analyze(loops);
        }
        let rational = self.rational();
        let mut out = analyze(&rational, loops);
        if self.delays.is_empty() {
            return (rational, out);
        }
        let w = out.channels.first().map(|c| c.w.clone()).unwrap_or_default();
        let h = self.response(&w);
        // (the step's time: the rational model's, and at least four times its dead times together)
        let mut t = out.channels.first().map(|c| c.t.clone()).unwrap_or_default();
        let dead: f64 = self.delays.iter().map(|d| d.1).sum();
        if t.last().is_some_and(|end| *end < 4.0 * dead) {
            t = (0..400).map(|k| 4.0 * dead * k as f64 / 399.0).collect();
            out.channels.iter_mut().for_each(|c| c.t = t.clone());
        }
        let step_of: Vec<Vec<Vec<f64>>> = (0..rational.inputs.len()).map(|i| self.steps(i, &t)).collect();
        for ch in &mut out.channels {
            let loop_sign = loops.iter().find(|l| l.0 == ch.input && l.1 == ch.output).map(|l| l.2);
            let s = loop_sign.unwrap_or(1.0);
            let hs: Vec<c64> = h.iter().map(|f| f[ch.output][ch.input] * s).collect();
            ch.none = hs.iter().all(|v| v.norm() < 1e-14);
            ch.mag_db = hs.iter().map(|v| 20.0 * v.norm().max(1e-20).log10()).collect();
            ch.phase_deg = unwrap(&hs.iter().map(|v| v.im.atan2(v.re).to_degrees()).collect::<Vec<_>>());
            ch.re = hs.iter().map(|v| v.re).collect();
            ch.im = hs.iter().map(|v| v.im).collect();
            ch.step = step_of[ch.input][ch.output].iter().map(|v| v * s).collect();
            ch.margins = loop_sign.filter(|_| !ch.none).map(|_| margins(&w, &hs));
        }
        let names = self.delays.iter().map(|(n, t)| format!("{n} ({} s)", mo_num(*t))).collect::<Vec<_>>().join(", ");
        out.notes.push(format!("Dead time {names}: the frequency response, the margins and the step response have it as it is; the poles and zeros, the matrices and a LinearMPC's model have a Padé approximant of order {PADE_ORDER} in its place (its states: Padé 1 to {PADE_ORDER})."));
        (rational, out)
    }
}

/// A number as Modelica takes it, to six significant digits.
fn mo_num(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let e = v.abs().log10().floor() as i32;
    let s = if (-3..6).contains(&e) { format!("{:.*}", (5 - e).max(0) as usize, v) } else { format!("{v:.5e}") };
    // (its trailing zeros off, in the mantissa)
    let (m, x) = s.split_once('e').map_or((s.as_str(), None), |(m, x)| (m, Some(x)));
    let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
    x.map_or(m.to_string(), |x| format!("{m}e{x}"))
}

/// 1, 2 or 5 times a power of ten, the first at least `v`.
fn nice(v: f64) -> f64 {
    let p = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 5.0, 10.0].iter().map(|k| k * p).find(|x| *x >= v * (1.0 - 1e-9)).unwrap_or(10.0 * p)
}

/// A LinearMPC (Fabelica.Automation.Predictive.LinearMPC) of the linearization's channel from input
/// `i` to output `j`, at the point where that input is `u0` and that output `y0`: its modifiers,
/// the states it kept, and what to look at. It keeps the states the input moves and the output
/// sees (through A's, B's and C's nonzeros: the others change nothing between them); its horizon
/// four times its slowest time constant, its cycle a thirtieth of that.
pub fn linear_mpc(l: &Lin, i: usize, j: usize, u0: f64, y0: f64) -> Result<(String, Vec<String>, Vec<String>), String> {
    let r = channel(l, i, j)?;
    // (its horizon: four times its slowest decaying mode; a mode that does not decay its observer holds)
    let ms = modes(&r)?;
    let mut notes = vec![];
    let slowest = ms.iter().filter_map(|m| m.tau).fold(0.0, f64::max);
    let horizon = nice(if slowest > 0.0 { 4.0 * slowest } else { 60.0 });
    let ts = nice(horizon / 30.0);
    let row = |v: &[f64]| v.iter().map(|x| mo_num(*x)).collect::<Vec<_>>().join(", ");
    let mods = format!(
        "States = {}, A = [{}], B = {{{}}}, C = {{{}}}, D = {}, U0 = {}, Y0 = {}, Ts = {}, Horizon = {}",
        r.states.len(),
        r.a.iter().map(|x| row(x)).collect::<Vec<_>>().join("; "),
        row(&r.b.iter().map(|x| x[0]).collect::<Vec<_>>()),
        row(&r.c[0]),
        mo_num(r.d[0][0]),
        mo_num(u0),
        mo_num(y0),
        mo_num(ts),
        mo_num(horizon)
    );
    if !(0.0..=100.0).contains(&u0) {
        notes.push(format!("U0 is {}: set UMin and UMax (0..100 by default) to the manipulated variable's range", mo_num(u0)));
    }
    Ok((mods, r.states, notes))
}

/// The model of a linearization's channel from input `i` to output `j`: the states the input
/// moves and the output sees (through A's, B's and C's nonzeros: the others change nothing between
/// them), in their order.
pub fn channel(l: &Lin, i: usize, j: usize) -> Result<Lin, String> {
    let n = l.states.len();
    if i >= l.inputs.len() || j >= l.outputs.len() {
        return Err("no such channel".into());
    }
    let at = |m: &[Vec<f64>], r: usize, c: usize| m.get(r).and_then(|row| row.get(c)).copied().unwrap_or(0.0);
    // (moved: by the input, or by a moved state through A; seen: by the output, or through A by a seen one)
    let spread = |mut on: Vec<bool>, edge: &dyn Fn(usize, usize) -> bool| {
        loop {
            let more: Vec<usize> = (0..n).filter(|&k| !on[k] && (0..n).any(|m| on[m] && edge(m, k))).collect();
            if more.is_empty() {
                return on;
            }
            more.into_iter().for_each(|k| on[k] = true);
        }
    };
    let moved = spread((0..n).map(|k| at(&l.b, k, i) != 0.0).collect(), &|from, to| at(&l.a, to, from) != 0.0);
    let seen = spread((0..n).map(|k| at(&l.c, j, k) != 0.0).collect(), &|from, to| at(&l.a, from, to) != 0.0);
    let keep: Vec<usize> = (0..n).filter(|&k| moved[k] && seen[k]).collect();
    if keep.is_empty() {
        return Err(format!("{} does not move {} through any state: no model to predict with", l.inputs[i], l.outputs[j]));
    }
    Ok(Lin {
        a: keep.iter().map(|&p| keep.iter().map(|&q| at(&l.a, p, q)).collect()).collect(),
        b: keep.iter().map(|&p| vec![at(&l.b, p, i)]).collect(),
        c: vec![keep.iter().map(|&q| at(&l.c, j, q)).collect()],
        d: vec![vec![at(&l.d, j, i)]],
        states: keep.iter().map(|&k| l.states[k].clone()).collect(),
        inputs: vec![l.inputs[i].clone()],
        outputs: vec![l.outputs[j].clone()],
    })
}


/// A state feedback's block: none over a dead time's Padé states (no variable of the model's); of an
/// input that moves nothing, 0 (not an empty expression).
#[test]
fn a_state_feedback_is_written_or_refused() {
    let lin = |states: Vec<&str>, b: Vec<Vec<f64>>| Lin { a: vec![vec![-1.0, 0.0], vec![0.0, -2.0]], b, c: vec![], d: vec![], states: states.into_iter().map(String::from).collect(), inputs: vec!["u".into()], outputs: vec![] };
    assert!(state_feedback(&lin(vec!["x", "dead (Padé 1)"], vec![vec![1.0], vec![1.0]]), 0, &[], 0.0).unwrap_err().contains("dead time"));
    assert_eq!(state_feedback(&lin(vec!["x", "y"], vec![vec![0.0], vec![0.0]]), 0, &[], 0.0).unwrap().0, "0");
    let (e, _) = state_feedback(&lin(vec!["x", "y"], vec![vec![1.0], vec![0.0]]), 0, &[("x".into(), -0.5)], 0.0).unwrap();
    assert!(e.starts_with("-") && e.contains("*(x + 0.5)") && !e.contains("+ -"), "{e}");
}

/// The LQR's gains: a double integrator's are 1 and √3; an unstable first order's 1 + √2.
#[test]
fn lqr_gains_are_riccati_s() {
    let k = lqr(&[vec![0.0, 1.0], vec![0.0, 0.0]], &[0.0, 1.0], &[1.0, 1.0], 1.0).unwrap();
    assert!((k[0] - 1.0).abs() < 1e-9 && (k[1] - 3f64.sqrt()).abs() < 1e-9, "{k:?}");
    let k = lqr(&[vec![1.0]], &[1.0], &[1.0], 1.0).unwrap();
    assert!((k[0] - (1.0 + 2f64.sqrt())).abs() < 1e-9, "{k:?}");
    // (a mode the input cannot move, unstable: none)
    assert!(lqr(&[vec![1.0, 0.0], vec![0.0, 1.0]], &[1.0, 0.0], &[1.0, 1.0], 1.0).is_err());
}
#[cfg(test)]
mod tests {
    use super::*;

    /// A LinearMPC of a channel: the states between its input and output kept (x2 the input does
    /// not move, x3 the output does not see), its matrices and point written as Modelica, its
    /// horizon four times its slowest time constant (20 s: 80, a nice 100), its cycle a thirtieth.
    #[test]
    fn a_linear_mpc_of_a_channel() {
        let l = lin(vec![vec![-0.05, 0.0, 0.0, 0.0], vec![0.0, -1.0, 0.0, 0.0], vec![1.0, 0.0, -2.0, 0.0], vec![0.2, 0.0, 0.0, -0.5]],
                    vec![vec![0.1], vec![0.0], vec![0.0], vec![0.0]], vec![vec![0.0, 1.0, 0.0, 1.0]], vec![vec![0.0]]);
        let (mods, kept, notes) = linear_mpc(&l, 0, 0, 30.0, 1.25).unwrap();
        assert_eq!(kept, ["x0", "x3"]);
        assert_eq!(mods, "States = 2, A = [-0.05, 0; 0.2, -0.5], B = {0.1, 0}, C = {0, 1}, D = 0, U0 = 30, Y0 = 1.25, Ts = 5, Horizon = 100");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(mo_num(7.794660685873463e-5), "7.79466e-5");
        assert_eq!(mo_num(-1234.5678), "-1234.57");
        assert!(linear_mpc(&l, 0, 0, 30.0, 1.0).is_ok() && linear_mpc(&lin(vec![vec![-1.0]], vec![vec![0.0]], vec![vec![1.0]], vec![vec![0.0]]), 0, 0, 0.0, 0.0).is_err());
    }

    fn lin(a: Vec<Vec<f64>>, b: Vec<Vec<f64>>, c: Vec<Vec<f64>>, d: Vec<Vec<f64>>) -> Lin {
        let (n, m, p) = (a.len(), b.first().map_or(d.first().map_or(0, |r| r.len()), |r| r.len()), c.len().max(d.len()));
        Lin { a, b, c, d, states: (0..n).map(|k| format!("x{k}")).collect(), inputs: (0..m).map(|k| format!("u{k}")).collect(), outputs: (0..p).map(|k| format!("y{k}")).collect() }
    }
    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * b.abs().max(1.0)
    }

    /// A first-order lag k/(T s + 1), T = 0.5, k = 1: its pole at -2, -3 dB and -45° at 2 rad/s,
    /// its step to 1 - 1/e after T, its steady gain 1.
    #[test]
    fn a_first_order_lag() {
        let l = lin(vec![vec![-2.0]], vec![vec![2.0]], vec![vec![1.0]], vec![vec![0.0]]);
        let an = analyze(&l, &[]);
        assert_eq!(an.modes.len(), 1);
        assert!(near(an.modes[0].re, -2.0, 1e-12) && near(an.modes[0].tau.unwrap(), 0.5, 1e-12) && near(an.modes[0].zeta, 1.0, 1e-12));
        let ch = &an.channels[0];
        let k = ch.w.iter().position(|w| *w >= 2.0).unwrap();
        let at2 = |v: &[f64]| v[k - 1] + (v[k] - v[k - 1]) * (2f64.log10() - ch.w[k - 1].log10()) / (ch.w[k].log10() - ch.w[k - 1].log10());
        assert!(near(at2(&ch.mag_db), -3.0103, 1e-3) && near(at2(&ch.phase_deg), -45.0, 1e-3), "{} {}", at2(&ch.mag_db), at2(&ch.phase_deg));
        let j = ch.t.iter().position(|t| *t >= 0.5).unwrap();
        let y = ch.step[j - 1] + (ch.step[j] - ch.step[j - 1]) * (0.5 - ch.t[j - 1]) / (ch.t[j] - ch.t[j - 1]);
        assert!(near(y, 1.0 - (-1f64).exp(), 1e-3), "{y}");
        assert!(near(ch.dc_gain.unwrap(), 1.0, 1e-12) && ch.zeros.is_empty());
    }

    /// (s + 3)/((s + 1)(s + 2)): its zero at -3; two real modes, the slower first, each carried by its own state.
    #[test]
    fn a_zero_and_two_modes() {
        let l = lin(vec![vec![-1.0, 0.0], vec![0.0, -2.0]], vec![vec![1.0], vec![1.0]], vec![vec![2.0, -1.0]], vec![vec![0.0]]);
        let an = analyze(&l, &[]);
        assert_eq!(an.channels[0].zeros.len(), 1);
        assert!(near(an.channels[0].zeros[0].0, -3.0, 1e-9), "{:?}", an.channels[0].zeros);
        assert!(near(an.modes[0].re, -1.0, 1e-12) && near(an.modes[1].re, -2.0, 1e-12));
        assert_eq!(an.modes[0].states, vec![("x0".to_string(), 1.0)]);
        assert!(near(an.channels[0].dc_gain.unwrap(), 1.5, 1e-12));
    }

    /// A lightly damped oscillator (ω0 = 2, ζ = 0.1): one mode of a pair, its ω0 and ζ.
    #[test]
    fn an_oscillators_mode() {
        let l = lin(vec![vec![0.0, 1.0], vec![-4.0, -0.4]], vec![vec![0.0], vec![4.0]], vec![vec![1.0, 0.0]], vec![vec![0.0]]);
        let an = analyze(&l, &[]);
        assert_eq!(an.modes.len(), 1);
        assert!(near(an.modes[0].wn, 2.0, 1e-9) && near(an.modes[0].zeta, 0.1, 1e-9) && an.modes[0].im > 0.0);
        // (its resonance: about 1/(2ζ) = 14 dB above its steady gain)
        assert!(an.channels[0].mag_db.iter().cloned().fold(f64::MIN, f64::max) > 13.5);
    }

    /// L = 4/(s + 1)³: its phase through -180° at √3 rad/s where |L| = 0.5 (6.02 dB of gain
    /// margin); |L| = 1 at 1.2328 rad/s, 27.1° of phase margin.
    #[test]
    fn a_loops_margins() {
        let l = lin(
            vec![vec![-1.0, 1.0, 0.0], vec![0.0, -1.0, 1.0], vec![0.0, 0.0, -1.0]],
            vec![vec![0.0], vec![0.0], vec![4.0]],
            vec![vec![1.0, 0.0, 0.0]],
            vec![vec![0.0]],
        );
        let an = analyze(&l, &[(0, 0, 1.0)]);
        let m = an.channels[0].margins.clone().unwrap();
        assert!(near(m.gm_db.unwrap(), 6.0206, 2e-3) && near(m.w_gm.unwrap(), 3f64.sqrt(), 2e-3), "{m:?}");
        assert!(near(m.pm_deg.unwrap(), 27.1, 5e-3) && near(m.w_pm.unwrap(), 1.2328, 2e-3), "{m:?}");
        assert!(m.ms > 2.0, "{m:?}");
    }

    /// A gain alone (no states): D, flat, its step at once.
    #[test]
    fn a_gain() {
        let l = Lin { d: vec![vec![3.0]], inputs: vec!["u".into()], outputs: vec!["y".into()], ..Default::default() };
        let an = analyze(&l, &[]);
        let ch = &an.channels[0];
        assert!(an.modes.is_empty() && near(ch.dc_gain.unwrap(), 3.0, 1e-12) && ch.mag_db.iter().all(|v| near(*v, 20.0 * 3f64.log10(), 1e-9)) && near(ch.step[0], 3.0, 1e-12));
    }
    /// A lag behind a dead time, e^(−sT)/(s + 1), cut open (inputs u and what leaves the dead
    /// time, outputs y and what enters it): its frequency response and its step response have the
    /// dead time as it is; the rational model has a Padé approximant, right at low frequencies.
    #[test]
    fn a_dead_time_in_series_is_kept_as_it_is() {
        let t_d = 0.5;
        let plant = Lin { a: vec![vec![-1.0]], b: vec![vec![0.0, 1.0]], c: vec![vec![1.0], vec![0.0]], d: vec![vec![0.0, 0.0], vec![1.0, 0.0]], states: vec!["x".into()], inputs: vec!["u".into(), "w".into()], outputs: vec!["y".into(), "z".into()] };
        let delays = [("dead".to_string(), t_d)];
        let cut = Cut { plant: &plant, delays: &delays };
        let w = [0.1, 1.0, 5.0, 20.0];
        for (h, om) in cut.response(&w).iter().zip(w) {
            let g = h[0][0];
            let want = c64::new((om * t_d).cos(), -(om * t_d).sin()) / c64::new(1.0, om);
            assert!((g - want).norm() < 1e-12, "at {om}: {g:?}, not {want:?}");
        }
        let t: Vec<f64> = (0..400).map(|k| 6.0 * k as f64 / 399.0).collect();
        let y = &cut.steps(0, &t)[0];
        for (tk, yk) in t.iter().zip(y) {
            let want = if *tk < t_d { 0.0 } else { 1.0 - (-(tk - t_d)).exp() };
            assert!((yk - want).abs() < 2e-3, "at {tk} s: {yk}, not {want}");
        }
        let (rational, a) = cut.analyze(&[]);
        assert_eq!((rational.states.len(), rational.inputs.len(), rational.outputs.len()), (1 + PADE_ORDER, 1, 1));
        assert!(rational.states[1] == "dead (Padé 1)" && a.notes.iter().any(|n| n.contains("Dead time dead (0.5 s)")), "{:?} {:?}", rational.states, a.notes);
        let low = response(&rational, &[0.5]);
        let want = c64::new((0.5 * t_d).cos(), -(0.5 * t_d).sin()) / c64::new(1.0, 0.5);
        assert!((low[0][0][0] - want).norm() < 1e-4, "{:?}", low[0][0][0]);
        let ch = &a.channels[0];
        assert!((ch.dc_gain.unwrap() - 1.0).abs() < 1e-6 && ch.step[10] == 0.0 && !ch.none);
        // (its phase goes on falling with the frequency, as a dead time's does: no Padé's −270°)
        assert!(ch.phase_deg.last().unwrap() < &-1000.0, "{:?}", ch.phase_deg.last());
    }

    /// A dead time in a feedback, x' = u − x(t − T): 1/(s + e^(−sT)); and a dead time of 0 is a
    /// wire (1/(s + 1)).
    #[test]
    fn a_dead_time_in_a_feedback_and_one_of_none() {
        let plant = Lin { a: vec![vec![0.0]], b: vec![vec![1.0, -1.0]], c: vec![vec![1.0], vec![1.0]], d: vec![vec![0.0, 0.0], vec![0.0, 0.0]], states: vec!["x".into()], inputs: vec!["u".into(), "w".into()], outputs: vec!["y".into(), "z".into()] };
        let t_d = 0.3;
        let delays = [("d".to_string(), t_d)];
        let cut = Cut { plant: &plant, delays: &delays };
        for (h, om) in cut.response(&[0.2, 2.0, 9.0]).iter().zip([0.2, 2.0, 9.0]) {
            let want = c64::new(1.0, 0.0) / (c64::new(0.0, om) + c64::new((om * t_d).cos(), -(om * t_d).sin()));
            assert!((h[0][0] - want).norm() < 1e-12, "at {om}");
        }
        // (its step settles at 1, as the rational model's does)
        let t: Vec<f64> = (0..400).map(|k| 20.0 * k as f64 / 399.0).collect();
        assert!((cut.steps(0, &t)[0][399] - 1.0).abs() < 1e-3);
        // (a dead time of 0: closed as a wire before anything else, 1/(s + 1))
        let (wire, left) = wired(&plant, &[("d".to_string(), 0.0)]);
        assert!(left.is_empty() && wire.inputs == ["u"] && wire.outputs == ["y"] && (wire.a[0][0] + 1.0).abs() < 1e-12 && wire.b[0][0] == 1.0, "{wire:?}");
        let none = [("d".to_string(), 0.0)];
        let (r, a) = Cut { plant: &plant, delays: &none }.analyze(&[]);
        assert!(r.states.len() == 1 && a.notes.is_empty() && (a.channels[0].dc_gain.unwrap() - 1.0).abs() < 1e-6, "{r:?} {:?}", a.notes);
    }
}

/// The gains K of the state feedback u = -K x that minimizes ∫ xᵀQx + r u² (LQR) for ẋ = Ax + bu,
/// Q diagonal: by the Riccati equation's stabilizing solution P (K = bᵀP/r), from the sign of the
/// Hamiltonian [A, -bbᵀ/r; -Q, -Aᵀ] (Newton's iteration, scaled), as Roberts and Byers solve it.
pub fn lqr(a: &[Vec<f64>], b: &[f64], q: &[f64], r: f64) -> Result<Vec<f64>, String> {
    let n = a.len();
    let mut z = Mat::<f64>::zeros(2 * n, 2 * n);
    for i in 0..n {
        for j in 0..n {
            z[(i, j)] = a[i][j];
            z[(i, n + j)] = -b[i] * b[j] / r;
            z[(n + i, j)] = if i == j { -q[i] } else { 0.0 };
            z[(n + i, n + j)] = -a[j][i];
        }
    }
    let id = Mat::<f64>::identity(2 * n, 2 * n);
    let (mut done, mut last) = (false, f64::INFINITY);
    for _ in 0..200 {
        let lu = z.partial_piv_lu();
        let inv = lu.solve(&id);
        // (scaled by |det|^(-1/2n): fewer rounds where the modes lie far apart)
        let det: f64 = (0..2 * n).map(|k| lu.U()[(k, k)].abs().ln()).sum::<f64>();
        let c = (-det / (2.0 * n as f64)).exp();
        let next = (&z * faer::Scale(c) + &inv * faer::Scale(1.0 / c)) * faer::Scale(0.5);
        let (step, size) = ((&next - &z).norm_l2(), next.norm_l2());
        z = next;
        if !step.is_finite() {
            break;
        }
        // (converged; or as near as rounding lets it, its steps no smaller any more: an ill-conditioned
        // Hamiltonian's stall about 1e-10, no reason to call it unstabilizable)
        if step <= 1e-12 * size || (step <= 1e-6 * size && step >= last) {
            done = true;
            break;
        }
        last = step;
    }
    if !done {
        return Err("no state feedback: the model is not stabilizable by this input (a mode it cannot move, or one on the imaginary axis)".into());
    }
    // ([Z12; Z22 + I] P = -[Z11 + I; Z21], in the least squares)
    let (mut m, mut rhs) = (Mat::<f64>::zeros(2 * n, n), Mat::<f64>::zeros(2 * n, n));
    for i in 0..2 * n {
        for j in 0..n {
            m[(i, j)] = z[(i, n + j)] + if i == n + j { 1.0 } else { 0.0 };
            rhs[(i, j)] = -(z[(i, j)] + if i == j { 1.0 } else { 0.0 });
        }
    }
    let p = (m.transpose() * &m).partial_piv_lu().solve(&(m.transpose() * &rhs));
    let k: Vec<f64> = (0..n).map(|j| (0..n).map(|i| b[i] * p[(i, j)]).sum::<f64>() / r).collect();
    if k.iter().any(|x| !x.is_finite()) {
        return Err("no state feedback: the Riccati equation has no solution here".into());
    }
    Ok(k)
}

/// A state feedback for input `i` of a linearization, as a block's expression to place: u = u0 -
/// K (x - x0), K the LQR's with each state weighed 1 (in its unit) and the input 1 (`lqr`), x0 the
/// states at the point (`x0`, by name; one not there: 0); the closed loop's slowest mode said.
pub fn state_feedback(l: &Lin, i: usize, x0: &[(String, f64)], u0: f64) -> Result<(String, Vec<String>), String> {
    let n = l.states.len();
    if n == 0 || i >= l.inputs.len() {
        return Err("no state feedback: the linearization has no states, or no such input".into());
    }
    // (a dead time's Padé states are none of the model's: no variable to measure, no name to write)
    if l.states.iter().any(|s| s.contains(" (Padé")) {
        return Err("no state feedback: the model has a dead time, whose delay is no state of its own to measure (its Padé approximation's)".into());
    }
    let b: Vec<f64> = (0..n).map(|k| l.b[k][i]).collect();
    let k = lqr(&l.a, &b, &vec![1.0; n], 1.0)?;
    // (u0 - Σ k (x - x0), each term with its own sign: Modelica has no `a + -b`)
    let mut expr = if u0.abs() > 1e-12 { mo_num(u0) } else { String::new() };
    for (s, g) in l.states.iter().zip(&k).filter(|(_, g)| g.abs() > 1e-12) {
        let at = x0.iter().find(|x| x.0 == *s).map_or(0.0, |x| x.1);
        let x = if at.abs() <= 1e-12 { s.clone() } else if at > 0.0 { format!("({s} - {})", mo_num(at)) } else { format!("({s} + {})", mo_num(-at)) };
        let c = -g;
        expr = match (expr.is_empty(), c < 0.0) {
            (true, true) => format!("-{}*{x}", mo_num(-c)),
            (true, false) => format!("{}*{x}", mo_num(c)),
            (false, true) => format!("{expr} - {}*{x}", mo_num(-c)),
            (false, false) => format!("{expr} + {}*{x}", mo_num(c)),
        };
    }
    // (no gain at all, an input that moves nothing: the feedback its value at the point, or 0)
    if expr.is_empty() {
        expr = "0".into();
    }
    // (the loop closed: its modes, all decaying, the slowest)
    let closed = Lin { a: (0..n).map(|r| (0..n).map(|c| l.a[r][c] - b[r] * k[c]).collect()).collect(), ..l.clone() };
    let slowest = modes(&closed)?.iter().map(|m| m.re).fold(f64::NEG_INFINITY, f64::max);
    // (one that does not decay, a mode the input barely reaches and gains of 1e14: none to place)
    if slowest >= 0.0 {
        return Err("no state feedback: the loop closed by it does not decay (a mode this input barely moves, or none it moves at all)".into());
    }
    Ok((expr, vec![format!("closed loop: its slowest mode decays at {} 1/s", mo_num(-slowest))]))
}
