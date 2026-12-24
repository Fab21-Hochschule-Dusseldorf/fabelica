//! Intervals with their derivatives (forward mode, over a loop's torn unknowns): the Jacobian a loop's
//! residuals can have anywhere in a box. Where a branch is undecided, both branches' slopes (the hull):
//! for equations continuous across their branches, Clarke's generalized Jacobian lies inside.

use crate::affine::{dn, iadd, imul, ipad, irecip, iscale, up, Tri, ALL, I};
use crate::model::{Bin, Un};
use crate::tape::Arith;

#[derive(Clone, Debug)]
pub enum Dv {
    B(Tri),
    D(I, Vec<I>),
}

fn hull(a: I, b: I) -> I {
    (a.0.min(b.0), a.1.max(b.1))
}

fn zero_g(g: &[I], n: usize) -> Vec<I> {
    if g.is_empty() {
        vec![(0.0, 0.0); n]
    } else {
        g.to_vec()
    }
}

fn gmap(g: &[I], f: impl Fn(I) -> I) -> Vec<I> {
    g.iter().map(|x| f(*x)).collect()
}

fn gzip(a: &[I], b: &[I], f: impl Fn(I, I) -> I) -> Vec<I> {
    let n = a.len().max(b.len());
    let (a, b) = (zero_g(a, n), zero_g(b, n));
    a.iter().zip(&b).map(|(x, y)| f(*x, *y)).collect()
}

fn isub(a: I, b: I) -> I {
    iadd(a, (-b.1, -b.0))
}

fn isqr(a: I) -> I {
    if a.0 >= 0.0 {
        (dn(a.0 * a.0), up(a.1 * a.1))
    } else if a.1 <= 0.0 {
        (dn(a.1 * a.1), up(a.0 * a.0))
    } else {
        (0.0, up(a.0.abs().max(a.1.abs()).powi(2)))
    }
}

impl Dv {
    pub fn konst_i(v: I) -> Dv {
        Dv::D(v, vec![])
    }
    pub fn var(v: I, k: usize, n: usize) -> Dv {
        let mut g = vec![(0.0, 0.0); n];
        g[k] = (1.0, 1.0);
        Dv::D(v, g)
    }
    fn d(&self) -> (I, &[I]) {
        match self {
            Dv::D(v, g) => (*v, g),
            Dv::B(Tri::T) => ((1.0, 1.0), &[]),
            Dv::B(Tri::F) => ((0.0, 0.0), &[]),
            Dv::B(Tri::U) => ((0.0, 1.0), &[]),
        }
    }
    pub fn tri(&self) -> Tri {
        match self {
            Dv::B(b) => *b,
            Dv::D(v, _) => {
                if v.0 > 0.0 || v.1 < 0.0 {
                    Tri::T
                } else if v.0 == 0.0 && v.1 == 0.0 {
                    Tri::F
                } else {
                    Tri::U
                }
            }
        }
    }
    pub fn value(&self) -> I {
        self.d().0
    }
    pub fn grad(&self, n: usize) -> Vec<I> {
        zero_g(self.d().1, n)
    }
}

fn not(t: Tri) -> Tri {
    match t {
        Tri::T => Tri::F,
        Tri::F => Tri::T,
        Tri::U => Tri::U,
    }
}

impl Arith for Dv {
    fn konst(x: f64) -> Self {
        Dv::D((x, x), vec![])
    }
    fn boolean(b: bool) -> Self {
        Dv::B(if b { Tri::T } else { Tri::F })
    }
    fn un(o: Un, a: &Dv) -> Dv {
        if o == Un::Not {
            return Dv::B(not(a.tri()));
        }
        let (x, g) = a.d();
        // value, derivative's factor
        let (v, f): (I, I) = match o {
            Un::Neg => ((-x.1, -x.0), (-1.0, -1.0)),
            Un::Abs => {
                if x.0 >= 0.0 {
                    (x, (1.0, 1.0))
                } else if x.1 <= 0.0 {
                    ((-x.1, -x.0), (-1.0, -1.0))
                } else {
                    ((0.0, x.0.abs().max(x.1)), (-1.0, 1.0))
                }
            }
            Un::Sqrt => {
                if x.0 <= 0.0 {
                    return Dv::D(ALL, vec![ALL; g.len()]);
                }
                let v = ipad(x.0.sqrt(), x.1.sqrt());
                (v, irecip(iscale(v, 2.0)))
            }
            Un::Exp => {
                let v = ipad(x.0.exp(), x.1.exp());
                (v, v)
            }
            Un::Log => {
                if x.0 <= 0.0 {
                    return Dv::D(ALL, vec![ALL; g.len()]);
                }
                (ipad(x.0.ln(), x.1.ln()), irecip(x))
            }
            Un::Sign | Un::Floor | Un::Ceil => {
                let fl = |y: f64| match o {
                    Un::Sign => y.signum() * (y != 0.0) as u8 as f64,
                    Un::Floor => y.floor(),
                    _ => y.ceil(),
                };
                let (p, q) = (fl(x.0), fl(x.1));
                // piecewise constant: no slope where it does not jump inside the box
                return Dv::D((p, q), if p == q { vec![] } else { vec![ALL; g.len()] });
            }
            Un::Atan => (ipad(x.0.atan(), x.1.atan()), {
                let m = x.0.abs().min(x.1.abs()) * (x.0 * x.1 > 0.0) as u8 as f64;
                let big = x.0.abs().max(x.1.abs());
                (dn(1.0 / (1.0 + big * big)), up(1.0 / (1.0 + m * m)))
            }),
            Un::Tanh => (ipad(x.0.tanh(), x.1.tanh()), (0.0, 1.0)),
            _ => return Dv::D(ALL, vec![ALL; g.len()]),
        };
        Dv::D(v, gmap(g, |d| imul(d, f)))
    }
    fn bin(o: Bin, a: &Dv, b: &Dv) -> Dv {
        match o {
            Bin::And | Bin::Or => {
                let (x, y) = (a.tri(), b.tri());
                let and = o == Bin::And;
                return Dv::B(match (x, y) {
                    (Tri::F, _) | (_, Tri::F) if and => Tri::F,
                    (Tri::T, _) | (_, Tri::T) if !and => Tri::T,
                    (Tri::T, Tri::T) => Tri::T,
                    (Tri::F, Tri::F) => Tri::F,
                    _ => Tri::U,
                });
            }
            _ => {}
        }
        let ((x, gx), (y, gy)) = (a.d(), b.d());
        let cmp = |d: I, strict: bool| -> Dv {
            Dv::B(if strict {
                if d.1 < 0.0 {
                    Tri::T
                } else if d.0 >= 0.0 {
                    Tri::F
                } else {
                    Tri::U
                }
            } else if d.1 <= 0.0 {
                Tri::T
            } else if d.0 > 0.0 {
                Tri::F
            } else {
                Tri::U
            })
        };
        match o {
            Bin::Add => Dv::D(iadd(x, y), gzip(gx, gy, iadd)),
            Bin::Sub => Dv::D(isub(x, y), gzip(gx, gy, isub)),
            Bin::Mul => Dv::D(imul(x, y), gzip(gx, gy, |p, q| iadd(imul(p, y), imul(q, x)))),
            Bin::Div => {
                let r = irecip(y);
                let v = imul(x, r);
                let r2 = imul(r, r);
                Dv::D(v, gzip(gx, gy, |p, q| imul(isub(imul(p, y), imul(q, x)), r2)))
            }
            Bin::Pow => {
                if y.0 == y.1 && gy.iter().all(|q| *q == (0.0, 0.0)) {
                    let p = y.0;
                    if p == 2.0 {
                        return Dv::D(isqr(x), gmap(gx, |d| imul(d, iscale(x, 2.0))));
                    }
                    if x.0 <= 0.0 && p.fract() != 0.0 {
                        return Dv::D(ALL, vec![ALL; gx.len()]);
                    }
                    if p.fract() == 0.0 && p > 0.0 {
                        // an integer power by its monotone pieces
                        let n = p as i32;
                        let v = if n % 2 == 0 { (isqr(x).0.powi(n / 2), isqr(x).1.powi(n / 2)) } else { (x.0.powi(n), x.1.powi(n)) };
                        let dv = if (n - 1) % 2 == 0 { (isqr(x).0.powi((n - 1) / 2), isqr(x).1.powi((n - 1) / 2)) } else { (x.0.powi(n - 1).min(x.1.powi(n - 1)), x.0.powi(n - 1).max(x.1.powi(n - 1))) };
                        return Dv::D(ipad(v.0, v.1), gmap(gx, |d| imul(d, iscale(ipad(dv.0, dv.1), p))));
                    }
                    let (a0, a1) = (x.0.powf(p), x.1.powf(p));
                    let (d0, d1) = (x.0.powf(p - 1.0), x.1.powf(p - 1.0));
                    return Dv::D(ipad(a0.min(a1), a0.max(a1)), gmap(gx, |d| imul(d, iscale(ipad(d0.min(d1), d0.max(d1)), p))));
                }
                Dv::D(ALL, vec![ALL; gx.len().max(gy.len())])
            }
            Bin::Min | Bin::Max => {
                let min = o == Bin::Min;
                if (min && x.1 <= y.0) || (!min && x.0 >= y.1) {
                    return a.clone();
                }
                if (min && y.1 <= x.0) || (!min && y.0 >= x.1) {
                    return b.clone();
                }
                let v = if min { (x.0.min(y.0), x.1.min(y.1)) } else { (x.0.max(y.0), x.1.max(y.1)) };
                Dv::D(v, gzip(gx, gy, hull))
            }
            Bin::Lt => cmp(isub(x, y), true),
            Bin::Le => cmp(isub(x, y), false),
            Bin::Gt => cmp(isub(y, x), true),
            Bin::Ge => cmp(isub(y, x), false),
            Bin::Eq | Bin::Ne => {
                let d = isub(x, y);
                let eq = if d.0 == 0.0 && d.1 == 0.0 {
                    Tri::T
                } else if d.0 > 0.0 || d.1 < 0.0 {
                    Tri::F
                } else {
                    Tri::U
                };
                Dv::B(if o == Bin::Eq { eq } else { not(eq) })
            }
            _ => Dv::D(ALL, vec![ALL; gx.len().max(gy.len())]),
        }
    }
    fn ite(c: &Dv, a: &Dv, b: &Dv) -> Dv {
        match c.tri() {
            Tri::T => a.clone(),
            Tri::F => b.clone(),
            Tri::U => match (a, b) {
                (Dv::B(x), Dv::B(y)) => Dv::B(if x == y { *x } else { Tri::U }),
                _ => {
                    let ((x, gx), (y, gy)) = (a.d(), b.d());
                    Dv::D(hull(x, y), gzip(gx, gy, hull))
                }
            },
        }
    }
}
