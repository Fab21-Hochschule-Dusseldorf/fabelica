//! Affine arithmetic: a value as c + Σ tᵢ εᵢ ± e with εᵢ in [-1, 1] shared between values (so a state's
//! dependence on the set it starts in survives the step), e an independent error. Every operation's
//! rounding and every nonlinear function's linearization error goes into e: an enclosure, not an estimate.
//! Booleans are three-valued: true, false, or either (undecided over the set).

use crate::model::{Bin, Un};
use crate::tape::Arith;

const EPS: f64 = f64::EPSILON;

#[derive(Clone, Debug, PartialEq)]
pub struct Aff {
    pub c: f64,
    pub t: Vec<(u32, f64)>,
    pub e: f64,
    /// an interval the value lies in besides (interval arithmetic's: it keeps bounds through wide
    /// nonlinear functions where the affine form keeps correlations); its range is the intersection
    pub b: (f64, f64),
}

pub(crate) const ALL: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);

pub(crate) fn dn(x: f64) -> f64 {
    if x.is_finite() {
        x.next_down()
    } else {
        x
    }
}

pub(crate) type I = (f64, f64);

pub(crate) fn ok(i: I) -> I {
    if i.0.is_nan() || i.1.is_nan() {
        ALL
    } else {
        i
    }
}

pub(crate) fn iadd(a: I, b: I) -> I {
    ok((dn(a.0 + b.0), up(a.1 + b.1)))
}

pub(crate) fn iscale(a: I, k: f64) -> I {
    if k == 0.0 {
        return (0.0, 0.0);
    }
    ok(if k > 0.0 { (dn(k * a.0), up(k * a.1)) } else { (dn(k * a.1), up(k * a.0)) })
}

pub(crate) fn imul(a: I, b: I) -> I {
    let p = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1];
    if p.iter().any(|x| x.is_nan()) {
        return ALL;
    }
    (dn(p.iter().copied().fold(f64::INFINITY, f64::min)), up(p.iter().copied().fold(f64::NEG_INFINITY, f64::max)))
}

pub(crate) fn irecip(a: I) -> I {
    if a.0 > 0.0 || a.1 < 0.0 {
        ok((dn(1.0 / a.1), up(1.0 / a.0)))
    } else {
        ALL
    }
}

/// a libm function's range, padded for its few ulps
pub(crate) fn ipad(lo: f64, hi: f64) -> I {
    ok((dn(lo - 8.0 * EPS * lo.abs()), up(hi + 8.0 * EPS * hi.abs())))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tri {
    F,
    T,
    U,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    B(Tri),
    A(Aff),
}

pub(crate) fn up(x: f64) -> f64 {
    if x.is_finite() {
        x.next_up()
    } else {
        x
    }
}

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let bb = s - a;
    (s, (a - (s - bb)) + (b - bb))
}

fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    (p, a.mul_add(b, -p))
}

/// A constant from exact parts: its rounding errors known exactly (0 where the result is exact).
fn exact(c: f64, errs: &[f64]) -> Aff {
    if !c.is_finite() || errs.iter().any(|e| !e.is_finite()) {
        return Aff::top();
    }
    let e: f64 = errs.iter().map(|x| x.abs()).sum();
    let e = if e == 0.0 { 0.0 } else { up(e * (1.0 + 4.0 * EPS)) };
    Aff { c, t: vec![], e, b: if e == 0.0 { (c, c) } else { (dn(c - e), up(c + e)) } }
}

/// a sum's rounding: n terms of at most `s` in magnitude
fn padded(s: f64, n: usize) -> f64 {
    up(s * (1.0 + 4.0 * EPS * (n as f64 + 2.0)))
}

impl Aff {
    pub fn konst(c: f64) -> Aff {
        Aff { c, t: vec![], e: 0.0, b: (c, c) }
    }
    pub fn top() -> Aff {
        Aff { c: 0.0, t: vec![], e: f64::INFINITY, b: ALL }
    }
    pub fn sym(c: f64, s: u32, r: f64) -> Aff {
        Aff { c, t: if r != 0.0 { vec![(s, r)] } else { vec![] }, e: 0.0, b: (dn(c - r.abs()), up(c + r.abs())) }
    }
    /// its interval narrowed to [lo, hi] (a bound the value is known to keep)
    pub fn bound(mut self, i: I) -> Aff {
        let i = ok(i);
        self.b = (self.b.0.max(i.0), self.b.1.min(i.1));
        self
    }
    fn range(&self) -> I {
        (self.lo(), self.hi())
    }
    /// The radius of its noise: Σ|tᵢ| + e
    pub fn rad(&self) -> f64 {
        let s: f64 = self.t.iter().map(|x| x.1.abs()).sum::<f64>() + self.e;
        padded(s, self.t.len())
    }
    pub fn lo(&self) -> f64 {
        let r = self.rad();
        let a = if !self.c.is_finite() || !r.is_finite() { f64::NEG_INFINITY } else { (self.c - r).next_down() };
        a.max(self.b.0)
    }
    pub fn hi(&self) -> f64 {
        let r = self.rad();
        let a = if !self.c.is_finite() || !r.is_finite() { f64::INFINITY } else { (self.c + r).next_up() };
        a.min(self.b.1)
    }
    pub fn is_const(&self) -> bool {
        self.t.is_empty() && self.e == 0.0
    }
    /// No value lies in both its form and its interval: a set no state is in.
    pub fn empty(&self) -> bool {
        self.lo() > self.hi()
    }
    pub fn finite(&self) -> bool {
        self.c.is_finite() && self.e.is_finite() && self.t.iter().all(|x| x.1.is_finite())
    }
    /// the rounding of computing c and the tᵢ, added to e
    fn rounded(mut self) -> Aff {
        let s: f64 = self.c.abs() + self.t.iter().map(|x| x.1.abs()).sum::<f64>();
        self.e = up(self.e * (1.0 + 4.0 * EPS) + s * 2.0 * EPS + f64::MIN_POSITIVE);
        if !self.c.is_finite() || self.t.iter().any(|x| !x.1.is_finite()) {
            return Aff::top();
        }
        self
    }
    /// a·x + b·y + k
    pub fn lin(a: f64, x: &Aff, b: f64, y: &Aff, k: f64) -> Aff {
        if x.is_const() && y.is_const() {
            let (p1, e1) = two_prod(a, x.c);
            let (p2, e2) = two_prod(b, y.c);
            let (s, e3) = two_sum(p1, p2);
            let (s2, e4) = two_sum(s, k);
            return exact(s2, &[e1, e2, e3, e4]);
        }
        let mut t = Vec::with_capacity(x.t.len() + y.t.len());
        let (mut i, mut j) = (0, 0);
        while i < x.t.len() || j < y.t.len() {
            let (si, sj) = (x.t.get(i).map(|p| p.0), y.t.get(j).map(|p| p.0));
            let (s, v) = match (si, sj) {
                (Some(p), Some(q)) if p == q => {
                    i += 1;
                    j += 1;
                    (p, a * x.t[i - 1].1 + b * y.t[j - 1].1)
                }
                (Some(p), Some(q)) if p < q => {
                    i += 1;
                    (p, a * x.t[i - 1].1)
                }
                (Some(p), None) => {
                    i += 1;
                    (p, a * x.t[i - 1].1)
                }
                (_, Some(q)) => {
                    j += 1;
                    (q, b * y.t[j - 1].1)
                }
                (None, None) => unreachable!(),
            };
            if v != 0.0 {
                t.push((s, v));
            }
        }
        // each coefficient two products and a sum: rounded relative to the products, not to their sum
        let s_in = a.abs() * (x.c.abs() + x.t.iter().map(|p| p.1.abs()).sum::<f64>()) + b.abs() * (y.c.abs() + y.t.iter().map(|p| p.1.abs()).sum::<f64>()) + k.abs();
        let c = a * x.c + b * y.c + k;
        if !c.is_finite() || !s_in.is_finite() {
            return Aff::top();
        }
        let ib = iadd(iadd(iscale(x.range(), a), iscale(y.range(), b)), (k, k));
        Aff { c, t, e: up(up(a.abs() * x.e + b.abs() * y.e) * (1.0 + 4.0 * EPS) + 4.0 * EPS * s_in + f64::MIN_POSITIVE), b: ALL }.bound(ib)
    }
    pub fn add(&self, y: &Aff) -> Aff {
        Aff::lin(1.0, self, 1.0, y, 0.0)
    }
    pub fn sub(&self, y: &Aff) -> Aff {
        Aff::lin(1.0, self, -1.0, y, 0.0)
    }
    pub fn scale(&self, k: f64) -> Aff {
        if self.is_const() {
            let (p, e) = two_prod(k, self.c);
            return exact(p, &[e]);
        }
        Aff { c: k * self.c, t: self.t.iter().map(|x| (x.0, k * x.1)).filter(|x| x.1 != 0.0).collect(), e: up(k.abs() * self.e), b: ALL }.rounded().bound(iscale(self.range(), k))
    }
    pub fn shift(&self, k: f64) -> Aff {
        if self.is_const() {
            let (c, e) = two_sum(self.c, k);
            return exact(c, &[e]);
        }
        Aff { c: self.c + k, t: self.t.clone(), e: self.e, b: ALL }.rounded().bound(iadd(self.range(), (k, k)))
    }
    pub fn mul(&self, y: &Aff) -> Aff {
        if self == y && !self.is_const() {
            return self.square();
        }
        if y.is_const() {
            return self.scale(y.c);
        }
        if self.is_const() {
            return y.scale(self.c);
        }
        let mut r = Aff::lin(y.c, self, self.c, y, 0.0);
        r.c = self.c * y.c;
        let nx: f64 = self.t.iter().map(|x| x.1.abs()).sum::<f64>() + self.e;
        let ny: f64 = y.t.iter().map(|x| x.1.abs()).sum::<f64>() + y.e;
        // the product of the two deviations, and the centers' share of the other's e (lin took them as e)
        r.e = up(r.e + padded(nx, self.t.len()) * padded(ny, y.t.len()));
        r.b = ALL;
        r.rounded().bound(imul(self.range(), y.range()))
    }
    /// The hull of two values over the same symbols.
    pub fn join(&self, y: &Aff) -> Aff {
        if self == y {
            return self.clone();
        }
        // v - (x+y)/2 = (x-y)/2 + x's own e: the half difference's center and terms, the larger e,
        // and the rounding of both combinations (each coefficient rounded relative to its operands)
        let mut r = Aff::lin(0.5, self, 0.5, y, 0.0);
        let d = Aff::lin(0.5, self, -0.5, y, 0.0);
        let size = self.c.abs() + y.c.abs() + self.t.iter().chain(&y.t).map(|p| p.1.abs()).sum::<f64>();
        let dt: f64 = d.t.iter().map(|p| p.1.abs()).sum();
        r.e = up(d.c.abs() + padded(dt, d.t.len()) + self.e.max(y.e) + 8.0 * EPS * size + f64::MIN_POSITIVE);
        r.b = (self.lo().min(y.lo()), self.hi().max(y.hi()));
        r
    }
    /// α·x + ζ ± δ
    fn approx(&self, alpha: f64, zeta: f64, delta: f64) -> Aff {
        if !delta.is_finite() || !alpha.is_finite() || !zeta.is_finite() {
            return Aff::top();
        }
        let r = self.scale(alpha).shift(zeta);
        r.with_e(delta).rounded()
    }
    fn interval(lo: f64, hi: f64) -> Aff {
        if !(lo.is_finite() && hi.is_finite()) {
            return Aff::top();
        }
        let c = 0.5 * lo + 0.5 * hi;
        Aff { c, t: vec![], e: up((hi - c).max(c - lo)), b: ALL }.rounded().bound((lo, hi))
    }

    /// f convex (or concave) on [lo, hi], f' its derivative, finv the inverse of f': the secant's slope
    /// and the tangent where f' equals it bound f - αx from both sides.
    fn curved(&self, f: &dyn Fn(f64) -> f64, finv: &dyn Fn(f64) -> f64, df: &dyn Fn(f64) -> f64, convex: bool, lo: f64, hi: f64) -> Aff {
        if lo > hi || lo.is_nan() || hi.is_nan() {
            return Aff::top();
        }
        if lo == hi {
            let v = f(lo);
            return Aff::konst(v).with_e(8.0 * EPS * v.abs() + f64::MIN_POSITIVE);
        }
        if !(hi - lo).is_finite() {
            return Aff::top();
        }
        let (fl, fh) = (f(lo), f(hi));
        let alpha = (fh - fl) / (hi - lo);
        let g_end = fl - alpha * lo;
        let g_end2 = fh - alpha * hi;
        let x0 = finv(alpha).clamp(lo, hi);
        let x0 = if x0.is_finite() { x0 } else { 0.5 * (lo + hi) };
        let (f0, d0) = (f(x0), df(x0));
        // tangent at x0: f(x) ≥ f0 + d0 (x - x0) (convex), ≤ (concave); f - αx against it, at the ends
        let k = f0 - d0 * x0;
        let tl = k + (d0 - alpha) * lo;
        let th = k + (d0 - alpha) * hi;
        let (glo, ghi) = if convex { (tl.min(th), g_end.max(g_end2)) } else { (g_end.min(g_end2), tl.max(th)) };
        let pad = 8.0 * EPS * (fl.abs() + fh.abs() + f0.abs() + (alpha.abs() + d0.abs()) * (lo.abs() + hi.abs())) + f64::MIN_POSITIVE;
        let (glo, ghi) = (glo - pad, ghi + pad);
        if !(glo.is_finite() && ghi.is_finite()) || glo > ghi {
            return Aff::interval(fl.min(fh), fl.max(fh)).with_e(f64::INFINITY);
        }
        self.approx(alpha, 0.5 * (glo + ghi), 0.5 * (ghi - glo))
    }
    fn with_e(mut self, e: f64) -> Aff {
        self.e = up(self.e + e);
        self.b = iadd(self.b, (-e, e));
        self
    }
    /// A monotone (or bounded) function by its range only.
    fn ranged(lo: f64, hi: f64, f: &dyn Fn(f64) -> f64) -> Aff {
        let (a, b) = (f(lo), f(hi));
        let pad = 8.0 * EPS * (a.abs() + b.abs()) + f64::MIN_POSITIVE;
        Aff::interval(a.min(b) - pad, a.max(b) + pad)
    }

    pub fn sqrt(&self) -> Aff {
        // a square root's argument below 0 is the model's error, not the set's: from 0 on
        let (lo, hi) = (self.lo().max(0.0), self.hi());
        if hi < 0.0 {
            return Aff::top();
        }
        self.curved(&|x| x.sqrt(), &|a| 1.0 / (4.0 * a * a), &|x| 0.5 / x.sqrt(), false, lo, hi).bound(ipad(lo.sqrt(), hi.sqrt())).bound((0.0, f64::INFINITY))
    }
    pub fn recip(&self) -> Aff {
        let (lo, hi) = (self.lo(), self.hi());
        if lo > 0.0 {
            self.curved(&|x| 1.0 / x, &|a| 1.0 / (-a).sqrt(), &|x| -1.0 / (x * x), true, lo, hi).bound(irecip((lo, hi)))
        } else if hi < 0.0 {
            self.scale(-1.0).recip().scale(-1.0)
        } else {
            Aff::top()
        }
    }
    pub fn div(&self, y: &Aff) -> Aff {
        if y.is_const() && self.is_const() && y.c != 0.0 {
            // the quotient and its exact remainder
            let q = self.c / y.c;
            let r = (-q).mul_add(y.c, self.c);
            return exact(q, &[r / y.c * (1.0 + 4.0 * EPS)]);
        }
        if y.is_const() && y.c != 0.0 {
            // x/k: the quotient rounded once per coefficient
            return self.scale(1.0 / y.c).with_e((self.c.abs() + self.rad()) * 4.0 * EPS / y.c.abs());
        }
        self.mul(&y.recip()).bound(imul(self.range(), irecip(y.range())))
    }
    pub fn square(&self) -> Aff {
        let (lo, hi) = (self.lo(), self.hi());
        let sq = if lo >= 0.0 {
            (dn(lo * lo), up(hi * hi))
        } else if hi <= 0.0 {
            (dn(hi * hi), up(lo * lo))
        } else {
            (0.0, up(lo.abs().max(hi.abs()).powi(2)))
        };
        self.curved(&|x| x * x, &|a| 0.5 * a, &|x| 2.0 * x, true, lo, hi).bound(sq)
    }
    pub fn abs(&self) -> Aff {
        let (lo, hi) = (self.lo(), self.hi());
        if lo >= 0.0 {
            return self.clone();
        }
        if hi <= 0.0 {
            return self.scale(-1.0);
        }
        // convex; its subgradient α at 0 gives f - αx ≥ 0
        let alpha = (hi.abs() - lo.abs()) / (hi - lo);
        let g_end = (lo.abs() - alpha * lo).max(hi.abs() - alpha * hi);
        self.approx(alpha, 0.5 * g_end, 0.5 * g_end + 8.0 * EPS * (lo.abs() + hi.abs())).bound((0.0, up(lo.abs().max(hi.abs()))))
    }
    pub fn powi(&self, n: i32) -> Aff {
        match n {
            0 => Aff::konst(1.0),
            1 => self.clone(),
            2 => self.square(),
            n if n < 0 => self.powi(-n).recip(),
            n if n % 2 == 0 => self.square().powi(n / 2),
            n => self.mul(&self.powi(n - 1)),
        }
    }
    pub fn powf(&self, p: f64) -> Aff {
        if p == p.trunc() && p.abs() < 64.0 {
            return self.powi(p as i32);
        }
        let (lo, hi) = (self.lo().max(0.0), self.hi());
        if hi < 0.0 {
            return Aff::top();
        }
        let convex = !(0.0..1.0).contains(&p);
        if p < 0.0 && lo == 0.0 {
            return Aff::top();
        }
        let (a, b) = (lo.powf(p), hi.powf(p));
        self.curved(&|x| x.powf(p), &|a| (a / p).powf(1.0 / (p - 1.0)), &|x| p * x.powf(p - 1.0), convex, lo, hi).bound(ipad(a.min(b), a.max(b))).bound((0.0, f64::INFINITY))
    }
    pub fn exp(&self) -> Aff {
        let (lo, hi) = (self.lo(), self.hi());
        if hi > 700.0 {
            return Aff::top();
        }
        self.curved(&|x| x.exp(), &|a| a.ln(), &|x| x.exp(), true, lo, hi).bound(ipad(lo.exp(), hi.exp())).bound((0.0, f64::INFINITY))
    }
    pub fn ln(&self) -> Aff {
        let (lo, hi) = (self.lo(), self.hi());
        if lo <= 0.0 {
            return Aff::top();
        }
        self.curved(&|x| x.ln(), &|a| 1.0 / a, &|x| 1.0 / x, false, lo, hi).bound(ipad(lo.ln(), hi.ln()))
    }
    pub fn min(&self, y: &Aff) -> Aff {
        if self.hi() <= y.lo() {
            return self.clone();
        }
        if y.hi() <= self.lo() {
            return y.clone();
        }
        Aff::lin(0.5, self, 0.5, y, 0.0).sub(&self.sub(y).abs().scale(0.5)).bound((self.lo().min(y.lo()), self.hi().min(y.hi())))
    }
    pub fn max(&self, y: &Aff) -> Aff {
        if self.lo() >= y.hi() {
            return self.clone();
        }
        if y.lo() >= self.hi() {
            return y.clone();
        }
        Aff::lin(0.5, self, 0.5, y, 0.0).add(&self.sub(y).abs().scale(0.5)).bound((self.lo().max(y.lo()), self.hi().max(y.hi())))
    }
    /// Replaces symbol s by k + r·s (a half of its range, when a set is split).
    pub fn substitute(&self, s: u32, k: f64, r: f64) -> Aff {
        let Some(i) = self.t.iter().position(|x| x.0 == s) else { return self.clone() };
        let mut a = self.clone();
        let coef = a.t[i].1;
        a.c += coef * k;
        a.t[i].1 = coef * r;
        a.rounded()
    }
}

impl Val {
    pub fn aff(&self) -> Aff {
        match self {
            Val::A(a) => a.clone(),
            Val::B(Tri::T) => Aff::konst(1.0),
            Val::B(Tri::F) => Aff::konst(0.0),
            Val::B(Tri::U) => Aff { c: 0.5, t: vec![], e: 0.5, b: (0.0, 1.0) },
        }
    }
    pub fn tri(&self) -> Tri {
        match self {
            Val::B(b) => *b,
            Val::A(a) => {
                if a.is_const() {
                    if a.c != 0.0 {
                        Tri::T
                    } else {
                        Tri::F
                    }
                } else if a.lo() > 0.0 || a.hi() < 0.0 {
                    Tri::T
                } else {
                    Tri::U
                }
            }
        }
    }
    /// a point inside: the center, an undecided Boolean false
    pub fn center(&self) -> f64 {
        match self {
            Val::A(a) => a.c,
            Val::B(Tri::T) => 1.0,
            _ => 0.0,
        }
    }
}

fn not(t: Tri) -> Tri {
    match t {
        Tri::T => Tri::F,
        Tri::F => Tri::T,
        Tri::U => Tri::U,
    }
}

fn sign_of(lo: f64, hi: f64, strict_lo: bool, strict_hi: bool) -> Tri {
    // whether d < 0 (strict) / d <= 0 holds over [lo, hi]
    let _ = strict_lo;
    if strict_hi {
        if hi < 0.0 {
            Tri::T
        } else if lo >= 0.0 {
            Tri::F
        } else {
            Tri::U
        }
    } else if hi <= 0.0 {
        Tri::T
    } else if lo > 0.0 {
        Tri::F
    } else {
        Tri::U
    }
}

// Symbols an error term becomes ([`Arith::named`]): above any a proof's own, each once; 2³¹ of them a proof, each
// proof's own (its thread's, from the start again at [`reset_names`]: a proof runs on one thread).
thread_local! {
    static NAMED: std::cell::Cell<u32> = const { std::cell::Cell::new(1 << 31) };
}

/// A proof's named symbols from their first again (the proof's start: no form of another proof's is held).
pub fn reset_names() {
    NAMED.with(|n| n.set(1 << 31));
}

impl Arith for Val {
    const NAMES: bool = true;
    fn named(self) -> Val {
        match self {
            Val::A(mut a) if a.e > 1e-12 * (a.c.abs() + a.t.iter().map(|p| p.1.abs()).sum::<f64>()) && a.e.is_finite() => {
                // (the symbols ascend in a form: a fresh one is above all it holds, unless another thread's)
                // (the upper half of the ids, each once: used up, none named any more, the error kept anonymous, wider
                // but sound; never one of a proof's own symbols, numbered from 0, nor a named one again)
                let Some(id) = NAMED.with(|n| n.get().checked_add(1).map(|next| n.replace(next))) else { return Val::A(a) };
                a.t.push((id, a.e));
                if a.t.len() > 1 && a.t[a.t.len() - 2].0 > a.t[a.t.len() - 1].0 {
                    a.t.sort_by_key(|p| p.0);
                }
                a.e = 0.0;
                Val::A(a)
            }
            v => v,
        }
    }
    fn konst(x: f64) -> Self {
        Val::A(Aff::konst(x))
    }
    fn boolean(b: bool) -> Self {
        Val::B(if b { Tri::T } else { Tri::F })
    }
    fn un(o: Un, a: &Val) -> Val {
        if o == Un::Not {
            return Val::B(not(a.tri()));
        }
        let x = a.aff();
        let (lo, hi) = (x.lo(), x.hi());
        Val::A(match o {
            Un::Neg => x.scale(-1.0),
            Un::Abs => x.abs(),
            Un::Sqrt => x.sqrt(),
            Un::Exp => x.exp(),
            Un::Log => x.ln(),
            Un::Log10 => x.ln().scale(std::f64::consts::LOG10_E).with_e(x.ln().rad() * 4.0 * EPS),
            Un::Sign => {
                if lo > 0.0 {
                    Aff::konst(1.0)
                } else if hi < 0.0 {
                    Aff::konst(-1.0)
                } else if lo == 0.0 && hi == 0.0 {
                    Aff::konst(0.0)
                } else {
                    Aff::interval(if lo < 0.0 { -1.0 } else { 0.0 }, if hi > 0.0 { 1.0 } else { 0.0 })
                }
            }
            Un::Floor | Un::Ceil => {
                let f = if o == Un::Floor { f64::floor } else { f64::ceil };
                let (a, b) = (f(lo), f(hi));
                if a == b && x.is_const() {
                    Aff::konst(a)
                } else {
                    Aff::interval(a, b)
                }
            }
            Un::Atan => Aff::ranged(lo, hi, &f64::atan),
            Un::Tanh => Aff::ranged(lo, hi, &f64::tanh),
            Un::Sinh => Aff::ranged(lo, hi, &f64::sinh),
            Un::Asin if lo >= -1.0 && hi <= 1.0 => Aff::ranged(lo, hi, &f64::asin),
            Un::Acos if lo >= -1.0 && hi <= 1.0 => Aff::ranged(lo, hi, &f64::acos),
            Un::Cosh => x.curved(&f64::cosh, &f64::asinh, &f64::sinh, true, lo, hi),
            Un::Sin | Un::Cos => {
                if !(hi - lo).is_finite() || hi - lo >= 2.0 * std::f64::consts::PI {
                    Aff::interval(-1.0, 1.0)
                } else {
                    let f = if o == Un::Sin { f64::sin } else { f64::cos };
                    let (mut a, mut b) = (f(lo).min(f(hi)), f(lo).max(f(hi)));
                    // the extremes inside: sin's at π/2 + kπ, cos's at kπ
                    let off = if o == Un::Sin { std::f64::consts::FRAC_PI_2 } else { 0.0 };
                    let mut k = ((lo - off) / std::f64::consts::PI).ceil();
                    while off + k * std::f64::consts::PI <= hi {
                        let v = f(off + k * std::f64::consts::PI);
                        a = a.min(v);
                        b = b.max(v);
                        k += 1.0;
                    }
                    Aff::interval((a - 4.0 * EPS).max(-1.0), (b + 4.0 * EPS).min(1.0))
                }
            }
            _ => Aff::top(),
        })
    }
    fn bin(o: Bin, a: &Val, b: &Val) -> Val {
        match o {
            Bin::And | Bin::Or => {
                let (x, y) = (a.tri(), b.tri());
                let and = o == Bin::And;
                return Val::B(match (x, y) {
                    (Tri::F, _) | (_, Tri::F) if and => Tri::F,
                    (Tri::T, _) | (_, Tri::T) if !and => Tri::T,
                    (Tri::T, Tri::T) => Tri::T,
                    (Tri::F, Tri::F) => Tri::F,
                    _ => Tri::U,
                });
            }
            Bin::Eq | Bin::Ne if matches!((a, b), (Val::B(_), Val::B(_))) => {
                let (x, y) = (a.tri(), b.tri());
                let eq = if x == Tri::U || y == Tri::U { Tri::U } else if x == y { Tri::T } else { Tri::F };
                return Val::B(if o == Bin::Eq { eq } else { not(eq) });
            }
            _ => {}
        }
        let (x, y) = (a.aff(), b.aff());
        let cmp = |d: Aff, strict: bool| -> Val {
            // whether d < 0 (or ≤ 0)
            if d.is_const() {
                return Val::B(if (strict && d.c < 0.0) || (!strict && d.c <= 0.0) { Tri::T } else { Tri::F });
            }
            Val::B(sign_of(d.lo(), d.hi(), strict, strict))
        };
        match o {
            Bin::Add => Val::A(x.add(&y)),
            Bin::Sub => Val::A(x.sub(&y)),
            Bin::Mul => Val::A(x.mul(&y)),
            Bin::Div => Val::A(x.div(&y)),
            Bin::Pow => Val::A(if y.is_const() {
                x.powf(y.c)
            } else {
                x.ln().mul(&y).exp()
            }),
            Bin::Min => Val::A(x.min(&y)),
            Bin::Max => Val::A(x.max(&y)),
            Bin::Atan2 => Val::A(Aff::interval(-std::f64::consts::PI, std::f64::consts::PI)),
            Bin::Lt => cmp(x.sub(&y), true),
            Bin::Le => cmp(x.sub(&y), false),
            Bin::Gt => cmp(y.sub(&x), true),
            Bin::Ge => cmp(y.sub(&x), false),
            Bin::Eq | Bin::Ne => {
                let d = x.sub(&y);
                let eq = if d.is_const() {
                    if d.c == 0.0 {
                        Tri::T
                    } else {
                        Tri::F
                    }
                } else if d.lo() > 0.0 || d.hi() < 0.0 {
                    Tri::F
                } else {
                    Tri::U
                };
                Val::B(if o == Bin::Eq { eq } else { not(eq) })
            }
            Bin::And | Bin::Or => unreachable!(),
        }
    }
    fn ite(c: &Val, a: &Val, b: &Val) -> Val {
        match c.tri() {
            Tri::T => a.clone(),
            Tri::F => b.clone(),
            Tri::U => match (a, b) {
                (Val::B(x), Val::B(y)) => Val::B(if x == y { *x } else { Tri::U }),
                _ => Val::A(a.aff().join(&b.aff())),
            },
        }
    }
}
