//! A sequence's transition conditions as formulas (z3), for the Check of its net: an expression as
//! it is written; a signal traced back through the logic before it (comparisons, And, Or, Not, the
//! library's delays, voter and limit switch) to what it cannot see into (a connector of the diagram,
//! a block of the plant), which is free: any value. A step's `Active` is a variable of its own, set
//! by a marking.

use super::*;
use std::collections::{BTreeSet, HashMap};
use z3::ast::{Bool, Real};

/// A term: Boolean, Real, or a name whose sort the operator around it decides.
enum T {
    B(Bool),
    R(Real),
    N(String),
}

pub(super) struct Guards {
    /// each component: its class (resolved) and modifiers
    comps: HashMap<String, (String, String)>,
    /// a connector end (`t1.Condition`): the end connected to it
    peer: HashMap<String, String>,
    /// the steps: their index (the variable `step{k}`)
    steps: HashMap<String, usize>,
    /// the steps the formulas made since `read` was last taken read
    read: BTreeSet<usize>,
    depth: usize,
}

/// A number as z3 has it: `v` exactly, by its decimal digits.
fn num(v: f64) -> Real {
    // (f64's Display: no exponent; a NaN or infinity: no number, free)
    let s = format!("{}", v.abs());
    let (i, f) = s.split_once('.').unwrap_or((&s, ""));
    let digits = format!("{i}{f}").trim_start_matches('0').to_string();
    let n = if digits.is_empty() { "0".into() } else if v < 0.0 { format!("-{digits}") } else { digits };
    Real::from_rational_str(&n, &format!("1{}", "0".repeat(f.len()))).unwrap_or_else(|| Real::fresh_const("number"))
}

impl Guards {
    pub(super) fn new(items: &[Item], lib: &MoLib, scope: &str, steps: HashMap<String, usize>) -> Guards {
        let (mut comps, mut peer) = (HashMap::new(), HashMap::new());
        for it in items {
            match it {
                Item::Sym { sym, attrs, .. } => {
                    let cls = lib.resolve(scope, sym).unwrap_or_else(|| sym.clone());
                    comps.insert(attrs.get("InstName").cloned().unwrap_or_default(), (cls, attrs.get("Modifiers").cloned().unwrap_or_default()));
                }
                Item::Conn { a, b, .. } => {
                    peer.entry(a.clone()).or_insert_with(|| b.clone());
                    peer.entry(b.clone()).or_insert_with(|| a.clone());
                }
                _ => {}
            }
        }
        Guards { comps, peer, steps, read: BTreeSet::new(), depth: 0 }
    }

    /// The steps read since the last call.
    pub(super) fn read(&mut self) -> BTreeSet<usize> {
        std::mem::take(&mut self.read)
    }

    /// Step `k` active (at the cycle's start).
    pub(super) fn step(k: usize) -> Bool {
        Bool::new_const(format!("step{k}"))
    }

    /// What drives the Boolean input `end` (`t1.Condition`, `and1.u1`); none: free.
    pub(super) fn input(&mut self, end: &str) -> Bool {
        match self.peer.get(end).cloned() {
            Some(src) => self.signal(&src),
            None => Bool::new_const(end),
        }
    }

    /// The condition written as `text`; what it cannot read (a function's call, an array), free.
    pub(super) fn expr(&mut self, text: &str) -> Bool {
        let t = lex(text);
        let mut k = 0;
        match self.e_or(text, &t, &mut k) {
            Some(v) if k == t.len() => self.b(v),
            _ => Bool::fresh_const("condition"),
        }
    }

    fn b(&mut self, t: T) -> Bool {
        match t {
            T::B(b) => b,
            T::R(_) => Bool::fresh_const("free"),
            T::N(n) => self.signal(&n),
        }
    }

    fn r(&mut self, t: T) -> Real {
        match t {
            T::R(r) => r,
            T::B(_) => Real::fresh_const("free"),
            T::N(n) => self.real(&n),
        }
    }

    /// A modifier's value in `mods`, a number: else `default`, an expression free.
    fn par(&self, inst: &str, mods: &str, name: &str, default: f64) -> Real {
        match linearize::modifier_values(mods).into_iter().find(|(k, _)| k == name) {
            Some((_, v)) => v.trim().parse::<f64>().map(num).unwrap_or_else(|_| Real::new_const(format!("{inst}.{name}"))),
            None => num(default),
        }
    }

    fn flag(&self, mods: &str, name: &str) -> Option<bool> {
        linearize::modifier_values(mods).into_iter().find(|(k, _)| k == name).and_then(|(_, v)| v.trim().parse().ok())
    }

    fn real_in(&mut self, inst: &str, port: &str) -> Real {
        let end = format!("{inst}.{port}");
        match self.peer.get(&end).cloned() {
            Some(src) => self.real(&src),
            None => Real::new_const(end),
        }
    }

    /// The Real signal at `end`: a constant's or an expression's; else free.
    fn real(&mut self, end: &str) -> Real {
        let free = || Real::new_const(end);
        let Some((inst, _)) = end.split_once('.') else { return free() };
        let Some((cls, mods)) = self.comps.get(inst).cloned() else { return free() };
        match cls.as_str() {
            "Modelica.Blocks.Sources.Constant" => self.par(inst, &mods, "k", 1.0),
            "Modelica.Blocks.Sources.RealExpression" if self.depth < 32 => {
                let Some((_, y)) = linearize::modifier_values(&mods).into_iter().find(|(k, _)| k == "y") else { return num(0.0) };
                let t = lex(&y);
                let mut k = 0;
                self.depth += 1;
                let v = self.e_sum(&y, &t, &mut k);
                self.depth -= 1;
                match v {
                    Some(v) if k == t.len() => self.r(v),
                    _ => free(),
                }
            }
            _ => free(),
        }
    }

    /// The Boolean signal at the output `end` (`and1.y`, `lsh730.Above`, the diagram's `start`).
    fn signal(&mut self, end: &str) -> Bool {
        let free = || Bool::new_const(end);
        let Some((inst, port)) = end.split_once('.') else { return free() };
        if let Some(&k) = self.steps.get(inst) {
            if port != "Active" {
                return free();
            }
            self.read.insert(k);
            return Guards::step(k);
        }
        let Some((cls, mods)) = self.comps.get(inst).cloned().filter(|_| self.depth < 32) else { return free() };
        let (pkg, name) = cls.rsplit_once('.').unwrap_or(("", &cls));
        self.depth += 1;
        let u = |s: &mut Guards, p: &str| s.input(&format!("{inst}.{p}"));
        let f = match (pkg, name, port) {
            ("Modelica.Blocks.Logical", "And", "y") => Bool::and(&[u(self, "u1"), u(self, "u2")]),
            ("Modelica.Blocks.Logical", "Or", "y") => Bool::or(&[u(self, "u1"), u(self, "u2")]),
            ("Modelica.Blocks.Logical", "Xor", "y") => u(self, "u1").xor(u(self, "u2")),
            ("Modelica.Blocks.Logical", "Nand", "y") => Bool::and(&[u(self, "u1"), u(self, "u2")]).not(),
            ("Modelica.Blocks.Logical", "Nor", "y") => Bool::or(&[u(self, "u1"), u(self, "u2")]).not(),
            ("Modelica.Blocks.Logical", "Not", "y") => u(self, "u").not(),
            ("Modelica.Blocks.Logical", "GreaterThreshold" | "LessThreshold" | "GreaterEqualThreshold" | "LessEqualThreshold", "y") => {
                let (x, c) = (self.real_in(inst, "u"), self.par(inst, &mods, "threshold", 0.0));
                match name {
                    "GreaterThreshold" => x.gt(&c),
                    "LessThreshold" => x.lt(&c),
                    "GreaterEqualThreshold" => x.ge(&c),
                    _ => x.le(&c),
                }
            }
            ("Modelica.Blocks.Logical", "Greater" | "Less" | "GreaterEqual" | "LessEqual", "y") => {
                let (x, y) = (self.real_in(inst, "u1"), self.real_in(inst, "u2"));
                match name {
                    "Greater" => x.gt(&y),
                    "Less" => x.lt(&y),
                    "GreaterEqual" => x.ge(&y),
                    _ => x.le(&y),
                }
            }
            ("Modelica.Blocks.Sources", "BooleanConstant", "y") => Bool::from_bool(self.flag(&mods, "k").unwrap_or(true)),
            ("Modelica.Blocks.Sources", "BooleanExpression", "y") => match linearize::modifier_values(&mods).into_iter().find(|(k, _)| k == "y") {
                Some((_, y)) => self.expr(&y),
                None => Bool::from_bool(false),
            },
            ("Fabelica.Automation.Logic" | "Fabelica.Automation.Sampled", "Voter2oo3", "Y") => {
                let (a, b, c) = (u(self, "U1"), u(self, "U2"), u(self, "U3"));
                Bool::or(&[Bool::and(&[a.clone(), b.clone()]), Bool::and(&[a.clone(), c.clone()]), Bool::and(&[b.clone(), c.clone()])])
            }
            ("Fabelica.Automation.Logic" | "Fabelica.Automation.Sampled", "Voter2oo3", "Discrepancy") => {
                let (a, b, c) = (u(self, "U1"), u(self, "U2"), u(self, "U3"));
                Bool::and(&[Bool::or(&[a.clone(), b.clone(), c.clone()]), Bool::and(&[a, b, c]).not()])
            }
            // (a delay: Y only while U, its time free; off: Y while U and after it)
            ("Fabelica.Automation.Logic" | "Fabelica.Automation.Sampled", "OnDelay", "Y") => Bool::and(&[u(self, "U"), free()]),
            ("Fabelica.Automation.Logic" | "Fabelica.Automation.Sampled", "OffDelay", "Y") => Bool::or(&[u(self, "U"), free()]),
            // (a limit switch: on beyond its limit, off inside it by more than its hysteresis, between as it was)
            ("Fabelica.Automation.Logic" | "Fabelica.Automation.Sampled", "LimitSwitch", "Above" | "Below") => {
                let upper = port == "Above";
                if self.flag(&mods, if upper { "UseUpperLimit" } else { "UseLowerLimit" }) == Some(false) {
                    Bool::from_bool(false)
                } else {
                    let x = self.real_in(inst, "U");
                    let l = self.par(inst, &mods, if upper { "UpperLimit" } else { "LowerLimit" }, if upper { 90.0 } else { 10.0 });
                    let h = self.par(inst, &mods, "Hysteresis", 1.0);
                    if upper {
                        Bool::or(&[x.gt(&l), Bool::and(&[x.ge(&Real::sub(&[l.clone(), h.clone()])), free()])])
                    } else {
                        Bool::or(&[x.lt(&l), Bool::and(&[x.le(&Real::add(&[l.clone(), h.clone()])), free()])])
                    }
                }
            }
            _ => free(),
        };
        self.depth -= 1;
        f
    }

    // (an expression by Modelica's precedence: or, and, not, relations, sums, products, unary minus)

    fn is(src: &str, t: &[Tok], k: usize, w: &str) -> bool {
        t.get(k).is_some_and(|t| &src[t.s..t.e] == w)
    }

    fn e_or(&mut self, src: &str, t: &[Tok], k: &mut usize) -> Option<T> {
        let mut a = self.e_and(src, t, k)?;
        while Guards::is(src, t, *k, "or") {
            *k += 1;
            let b = self.e_and(src, t, k)?;
            a = T::B(Bool::or(&[self.b(a), self.b(b)]));
        }
        Some(a)
    }

    fn e_and(&mut self, src: &str, t: &[Tok], k: &mut usize) -> Option<T> {
        let mut a = self.e_not(src, t, k)?;
        while Guards::is(src, t, *k, "and") {
            *k += 1;
            let b = self.e_not(src, t, k)?;
            a = T::B(Bool::and(&[self.b(a), self.b(b)]));
        }
        Some(a)
    }

    fn e_not(&mut self, src: &str, t: &[Tok], k: &mut usize) -> Option<T> {
        if Guards::is(src, t, *k, "not") {
            *k += 1;
            let a = self.e_not(src, t, k)?;
            return Some(T::B(self.b(a).not()));
        }
        self.e_rel(src, t, k)
    }

    fn e_rel(&mut self, src: &str, t: &[Tok], k: &mut usize) -> Option<T> {
        let a = self.e_sum(src, t, k)?;
        // (the relation: one or two characters, the second right after the first)
        let two = |k: usize| t.get(k + 1).filter(|n| n.s == t[k].e).map(|n| &src[n.s..n.e]);
        let Some(first) = t.get(*k).filter(|x| x.k == Kind::Punct).map(|x| &src[x.s..x.e]) else { return Some(a) };
        let op = match (first, two(*k)) {
            ("<", Some("=")) | (">", Some("=")) | ("=", Some("=")) | ("<", Some(">")) => format!("{first}{}", two(*k).unwrap()),
            ("<" | ">", _) => first.to_string(),
            _ => return Some(a),
        };
        *k += op.len();
        let b = self.e_sum(src, t, k)?;
        if matches!(op.as_str(), "==" | "<>") && (matches!(a, T::B(_)) || matches!(b, T::B(_))) {
            let same = self.b(a).iff(self.b(b));
            return Some(T::B(if op == "==" { same } else { same.not() }));
        }
        let (x, y) = (self.r(a), self.r(b));
        Some(T::B(match op.as_str() {
            "<" => x.lt(&y),
            "<=" => x.le(&y),
            ">" => x.gt(&y),
            ">=" => x.ge(&y),
            "==" => x.eq(&y),
            _ => x.eq(&y).not(),
        }))
    }

    fn e_sum(&mut self, src: &str, t: &[Tok], k: &mut usize) -> Option<T> {
        let mut a = self.e_prod(src, t, k)?;
        while Guards::is(src, t, *k, "+") || Guards::is(src, t, *k, "-") {
            let minus = Guards::is(src, t, *k, "-");
            *k += 1;
            let b = self.e_prod(src, t, k)?;
            let (x, y) = (self.r(a), self.r(b));
            a = T::R(if minus { Real::sub(&[x, y]) } else { Real::add(&[x, y]) });
        }
        Some(a)
    }

    fn e_prod(&mut self, src: &str, t: &[Tok], k: &mut usize) -> Option<T> {
        let mut a = self.e_unary(src, t, k)?;
        while Guards::is(src, t, *k, "*") || Guards::is(src, t, *k, "/") {
            let div = Guards::is(src, t, *k, "/");
            *k += 1;
            let b = self.e_unary(src, t, k)?;
            let (x, y) = (self.r(a), self.r(b));
            a = T::R(if div { x.div(&y) } else { Real::mul(&[x, y]) });
        }
        Some(a)
    }

    fn e_unary(&mut self, src: &str, t: &[Tok], k: &mut usize) -> Option<T> {
        if Guards::is(src, t, *k, "-") {
            *k += 1;
            let a = self.e_unary(src, t, k)?;
            return Some(T::R(self.r(a).unary_minus()));
        }
        if Guards::is(src, t, *k, "+") {
            *k += 1;
        }
        self.e_prim(src, t, k)
    }

    fn e_prim(&mut self, src: &str, t: &[Tok], k: &mut usize) -> Option<T> {
        let x = *t.get(*k)?;
        let w = &src[x.s..x.e];
        *k += 1;
        match (x.k, w) {
            (Kind::Num, _) => w.parse::<f64>().ok().map(|v| T::R(num(v))),
            (Kind::Ident, "true" | "false") => Some(T::B(Bool::from_bool(w == "true"))),
            // (an elseif: an if of its own in the else branch; two names: Boolean, a condition's)
            (Kind::Ident, "if" | "elseif") => {
                let c = self.e_or(src, t, k)?;
                let c = self.b(c);
                Guards::is(src, t, *k, "then").then_some(())?;
                *k += 1;
                let a = self.e_or(src, t, k)?;
                let b = if Guards::is(src, t, *k, "elseif") {
                    self.e_prim(src, t, k)?
                } else {
                    Guards::is(src, t, *k, "else").then_some(())?;
                    *k += 1;
                    self.e_or(src, t, k)?
                };
                Some(match (a, b) {
                    (T::R(a), b) => T::R(c.ite(&a, &self.r(b))),
                    (a, T::R(b)) => T::R(c.ite(&self.r(a), &b)),
                    (a, b) => T::B(c.ite(&self.b(a), &self.b(b))),
                })
            }
            (Kind::Ident, _) => {
                // (a name: dotted, perhaps indexed; a call: free, of the sort around it)
                let mut name = w.to_string();
                while Guards::is(src, t, *k, ".") && t.get(*k + 1).is_some_and(|n| n.k == Kind::Ident) {
                    name += &format!(".{}", &src[t[*k + 1].s..t[*k + 1].e]);
                    *k += 2;
                }
                if Guards::is(src, t, *k, "[") || Guards::is(src, t, *k, "(") {
                    let (open, close) = if Guards::is(src, t, *k, "[") { ("[", "]") } else { ("(", ")") };
                    let mut depth = 0;
                    let s = *k;
                    loop {
                        let w = &src[t.get(*k)?.s..t[*k].e];
                        depth += (w == open) as i32 - (w == close) as i32;
                        *k += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    if open == "(" {
                        return Some(T::N(format!("{name}{}", &src[t[s].s..t[*k - 1].e])));
                    }
                    name += &src[t[s].s..t[*k - 1].e];
                }
                Some(T::N(name))
            }
            (Kind::Punct, "(") => {
                let a = self.e_or(src, t, k)?;
                Guards::is(src, t, *k, ")").then_some(())?;
                *k += 1;
                Some(a)
            }
            _ => None,
        }
    }
}
