//! Proofs by induction over the sampled run's step (`--mo-prove --induct`): a requirement holds at
//! every instant of every run, for all time, where it holds at the start and one step keeps it, the
//! states it starts from any that satisfy it and the invariants beside it (Houdini). The step is the
//! one the forward proof takes (explicit Euler at the Interval, the discrete values from each
//! instant's), its equations z3's (real arithmetic: products and quotients exact; a function it does
//! not know, exp, sin, any value). The invariants are guessed from point runs with the inputs free
//! (bounds, differences, ratios, conserved sums of the states, each also under a discrete state) and
//! z3 drops each one step does not keep, until the rest keeps itself; the requirements among them that
//! are left are proven.

use fabelica_prove::model::{Bin, Eqn, Kind, Model, Node, Un, N};
use fabelica_prove::point;
use fabelica_prove::reach::Req;
use fabelica_prove::tape::{TStep, Tape};
use super::falsify::{self, Cex, Watch};
use z3::ast::{Bool, Real};
use z3::{Params, SatResult, Solver};

/// What the step's inputs are: free Booleans, ranges free at each step, constants unknown in a range.
pub struct Inputs {
    pub free: Vec<u32>,
    pub ranges: Vec<(u32, f64, f64)>,
    pub constant: Vec<(u32, f64, f64)>,
    /// the Assumption blocks' Conditions: true at every instant of the runs proven for
    pub assume: Vec<u32>,
    /// a range's input that changes by at most this a second (`--rate`): a step's change at most it times the step
    pub rates: Vec<(u32, f64)>,
}

/// A requirement's verdict: proven for all time, violated by a run, or why not proven.
pub struct Verdict {
    pub name: String,
    pub proven: bool,
    pub detail: String,
    /// runs of the step that violate it (their input changes the fewest found), the best first: for a
    /// run of the simulator to confirm
    pub cex: Vec<Cex>,
    /// z3's state the step breaks it from (where one stopped its proof)
    pub cti: Option<Cti>,
    /// an InRange proven where the flow is exact: whether it holds between the samples too
    pub between: Option<bool>,
    /// proven by a step: the invariants (other requirements among them) its step needs, z3's core
    pub needs: Option<Vec<String>>,
}

/// z3's counterexample to the step: a state all the invariants found allow (its states, discrete
/// values and inputs, `from`), the requirement's values at the next instant (`next`); whether the
/// plant's exact step from there breaks it too (`exact`: "violates", "keeps", "unsolved"); its values
/// no run reached (name, value, the runs' least and greatest).
pub struct Cti {
    /// (name, value, a Boolean's)
    pub from: Vec<(String, f64, bool)>,
    pub next: Vec<(String, f64)>,
    pub exact: &'static str,
    pub unreached: Vec<(String, f64, f64, f64)>,
}

pub struct Report {
    pub verdicts: Vec<Verdict>,
    /// the invariants kept, as text
    pub invariants: Vec<String>,
    pub candidates: usize,
    pub samples: usize,
    pub rounds: usize,
    /// the point runs and their length (s)
    pub runs: usize,
    pub run_time: f64,
    /// the invariants kept of those given beside the guesses (an LLM's): each as given, and as Modelica
    /// (none where the diagram has no name for what it reads)
    pub extra_kept: Vec<(String, Option<String>)>,
    /// each one given: what came of it ("unreadable", "a run breaks it", "not kept by a step", "kept")
    pub extra_fate: Vec<(String, &'static str)>,
    /// the names an invariant may read, each with what it is
    pub names: Vec<(String, &'static str)>,
    /// the step: the flow's, exact (its modes), or Euler's and why
    pub flow: Result<usize, String>,
    /// a linear loop's certificate ([`super::lti`]): its horizon (steps), its contraction, each value's
    /// bounds at every sample, each switch it keeps with its bounds; or why there is none
    pub linear: Result<(usize, f64, Vec<(String, f64, f64)>, Vec<(String, f64, f64)>), String>,
    /// where there is no linear one, a Lyapunov certificate ([`super::lyap`]): its level, the boxes it took,
    /// each value's bounds at every sample; or why there is none
    pub lyapunov: Option<Result<(f64, usize, Vec<(String, f64, f64)>), String>>,
    /// cvc5 beside z3 on its long questions: how many it was asked, how many it decided where z3 did
    /// not (none: no cvc5)
    pub cvc5: Option<(usize, usize)>,
    /// with assumptions: how many point runs broke one, and the latest time one did (all of them: the runs
    /// the proof is about may end there, a claim about few or none)
    pub assume_broken: Option<(usize, f64)>,
}

/// cvc5 beside z3 on a long question: z3's assertions as SMT-LIB 2 to a cvc5 started before z3's check
/// (`FABELICA_CVC5`, else cvc5 on the PATH; "off": none), with the same time.
fn cvc5_start(s: &Solver, ms: u32) -> Option<std::process::Child> {
    use std::io::Write;
    use std::process::Stdio;
    let bin = std::env::var("FABELICA_CVC5").unwrap_or_else(|_| "cvc5".into());
    if bin == "off" {
        return None;
    }
    // (no console window: a proof from the window, a GUI program on Windows, would flash one per question)
    let mut c = crate::git::command(&bin).args(["--lang", "smt2", &format!("--tlimit={ms}")]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let text = format!("(set-logic ALL)\n{}", s.to_smt2());
    // (cvc5 gone before it read all: no answer from it)
    if c.stdin.take()?.write_all(text.as_bytes()).is_err() {
        let _ = c.kill();
        let _ = c.wait();
        return None;
    }
    Some(c)
}

/// z3's answer, else cvc5's (sat or unsat; its model not read); `tally`: (asked, decided by cvc5).
fn cvc5_settle(z3: SatResult, c: Option<std::process::Child>, tally: &std::cell::Cell<Option<(usize, usize)>>) -> SatResult {
    let Some(mut c) = c else { return z3 };
    let (asked, decided) = tally.get().unwrap_or((0, 0));
    if z3 != SatResult::Unknown {
        let _ = c.kill();
        let _ = c.wait();
        tally.set(Some((asked + 1, decided)));
        return z3;
    }
    let out = c.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let res = match out.lines().map(str::trim).find(|l| !l.is_empty()) {
        Some("unsat") => SatResult::Unsat,
        Some("sat") => SatResult::Sat,
        _ => SatResult::Unknown,
    };
    tally.set(Some((asked + 1, decided + usize::from(res != SatResult::Unknown))));
    res
}

/// An invariant in the words [`Cand::text`] writes it in (`[GUARD =>] SUM <= NUMBER`, `>=` too, the number
/// a parameter's name too, or
/// `P => Q` of Boolean values), its names the model's states, pre values and time; none where it is not.
/// Whether `line` reads as a candidate of `m` (an invariant given beside the guesses).
pub fn readable(m: &Model, line: &str) -> bool {
    parse_cand(m, line).is_some()
}

fn parse_cand(m: &Model, line: &str) -> Option<Cand> {
    // (a discrete value also by its own name, `sfOn.Q` for `pre(sfOn.Q)`: an invariant reads it at the
    // step before)
    let names: std::collections::HashMap<&str, u32> = m
        .pre
        .iter()
        .map(|&(p, src)| (m.vars[src as usize].name.as_str(), p))
        .chain(boxed(m).into_iter().chain(m.pre.iter().map(|p| p.0)).chain([m.time]).map(|v| (m.vars[v as usize].name.as_str(), v)))
        .collect();
    let line = line.trim().trim_matches('`');
    let line = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).unwrap_or(line).trim().trim_end_matches([';', '.', ',']);
    let lit = |s: &str| -> Option<(u32, bool)> {
        let s = s.trim();
        let (v, n) = s.strip_prefix("not ").map_or((s, true), |r| (r.trim(), false));
        names.get(v).filter(|x| m.vars[**x as usize].boolean).map(|x| (*x, n))
    };
    let (guard, guard2, body) = match line.split_once("=>") {
        Some((g, b)) => match g.split_once(" and ") {
            Some((g1, g2)) => (Some(lit(g1)?), Some(lit(g2)?), b.trim()),
            None => (Some(lit(g)?), None, b.trim()),
        },
        None => (None, None, line),
    };
    let (lhs, rhs, flip) = match (body.split_once("<="), body.split_once(">=")) {
        (Some((l, r)), _) => (l, r, false),
        (None, Some((l, r))) => (l, r, true),
        _ => return guard.and_then(|p| lit(body).map(|q| Cand::Imp { p, p2: guard2, q })),
    };
    // (a bound under two: none)
    if guard2.is_some() {
        return None;
    }
    // (the bound a number, or a parameter's name, its value the model's: a Press's `Position <= Stroke`,
    // negated too, `Residual >= -ResidualMax`)
    let rhs = rhs.trim();
    let c: f64 = rhs.parse().ok().or_else(|| m.params.get(rhs).copied()).or_else(|| m.params.get(rhs.strip_prefix('-')?.trim()).map(|v| -v))?;
    // (terms: a sign, a number, `*`, a name; the names read as they are written, brackets and all)
    let spaced = lhs.replace('*', " ").replace('+', " + ");
    let mut terms: Vec<(u32, f64)> = vec![];
    // (dangling: a sign or a number waiting for its name; number: a number among them, which a `+` or a
    // `-` may not follow, `0.5 + x` a constant, not a coefficient)
    let (mut sign, mut coef, mut dangling, mut number) = (1.0, 1.0, false, false);
    for tok in spaced.split_whitespace() {
        let tok = if let Some(rest) = tok.strip_prefix('-').filter(|r| !r.is_empty()) {
            sign = -sign;
            rest
        } else {
            tok
        };
        match tok {
            "+" | "-" if number => return None,
            "+" => {}
            "-" => (sign, dangling) = (-sign, true),
            _ => match tok.parse::<f64>() {
                Ok(k) => (coef, dangling, number) = (coef * k, true, true),
                Err(_) => {
                    (dangling, number) = (false, false);
                    let v = *names.get(tok)?;
                    if m.vars[v as usize].boolean {
                        return None;
                    }
                    terms.push((v, sign * coef));
                    (sign, coef) = (1.0, 1.0);
                }
            },
        }
    }
    // (a number left with no name after it, `level + 0.5 <= 2`: not read, rather than read as `level <= 2`)
    if terms.is_empty() || !c.is_finite() || dangling {
        return None;
    }
    let k = if flip { -1.0 } else { 1.0 };
    Some(Cand::Le { guard, terms: terms.into_iter().map(|(v, a)| (v, k * a)).collect(), c: k * c })
}

/// A Within's window: proven (no steps from where its Trigger rises without its Response for its
/// Time); z3's state its Trigger rises at and the window's frames (their values) without it; z3 undecided.
/// the most steps a Within's window is unrolled for
const MAX_WINDOW: usize = 1000;

enum Win {
    Proven,
    Broken(Vec<f64>, Vec<Vec<f64>>),
    Undecided,
    /// broken by cvc5's answer, z3 undecided: no values
    NoValues,
    /// more steps than the window check unrolls (its Time over the step)
    TooLong(usize),
}

/// Why a requirement left the invariants: z3's values that break it at the start (the base frame's),
/// or after a step (the two frames'), or z3 undecided.
enum Drop {
    Base(Vec<f64>),
    Step(Vec<f64>, Vec<f64>),
    Undecided,
}

/// Each variable's value in z3's model (a Boolean 0 or 1; one it leaves open NaN).
fn values(model: &z3::Model, f: &Frame) -> Vec<f64> {
    f.vars
        .iter()
        .map(|z| match z {
            Z::B(b) => model.eval(b, true).and_then(|b| b.as_bool()).map_or(f64::NAN, |b| b as u8 as f64),
            Z::R(r) => model.eval(r, true).map_or(f64::NAN, |r| r.approx_f64()),
        })
        .collect()
}

#[derive(Clone)]
enum Z {
    B(Bool),
    R(Real),
}

impl Z {
    fn r(&self) -> Real {
        match self {
            Z::R(r) => r.clone(),
            Z::B(b) => b.ite(&Real::from_rational(1, 1), &Real::from_rational(0, 1)),
        }
    }
    fn b(&self) -> Bool {
        match self {
            Z::B(b) => b.clone(),
            Z::R(r) => r.eq(Real::from_rational(0, 1)).not(),
        }
    }
}

/// A number as z3 has it: by its decimal digits (f64's shortest), exactly.
/// A sum, a conjunction, a disjunction of any number (none, one: no n-ary term of one, which cvc5 does
/// not read in z3's SMT-LIB 2).
fn add_all(v: &[Real]) -> Real {
    match v {
        [] => num(0.0),
        [x] => x.clone(),
        _ => Real::add(v),
    }
}

fn all(v: &[Bool]) -> Bool {
    match v {
        [] => Bool::from_bool(true),
        [x] => x.clone(),
        _ => Bool::and(v),
    }
}

fn any(v: &[Bool]) -> Bool {
    match v {
        [] => Bool::from_bool(false),
        [x] => x.clone(),
        _ => Bool::or(v),
    }
}

fn num(v: f64) -> Real {
    if !v.is_finite() {
        return Real::fresh_const("nonfinite");
    }
    let s = format!("{}", v.abs());
    let (i, f) = s.split_once('.').unwrap_or((&s, ""));
    let digits = format!("{i}{f}").trim_start_matches('0').to_string();
    let n = if digits.is_empty() { "0".into() } else if v < 0.0 { format!("-{digits}") } else { digits };
    Real::from_rational_str(&n, &format!("1{}", "0".repeat(f.len()))).unwrap_or_else(|| Real::fresh_const("number"))
}

/// A product, a quotient or a function of the step's taken as a variable of its own (`w`, node `n`):
/// each round bounded by its ranges there (a product by its McCormick envelope, a quotient's w·y = x
/// so too), the step linear for z3.
struct Relax {
    n: N,
    w: Real,
    kind: RK,
}

enum RK {
    /// w = x·y (x, y: the nodes a, b)
    Mul(Real, Real, N, N),
    /// w = x/y
    Div(Real, Real, N),
    /// w in its range only
    Range,
    /// w = x·y, two terms of the located step (the share of a leg a switch is crossed at and a derivative,
    /// a switch's change, the share left), each in the range its source gives
    Prod(Real, Real, Src, Src),
    /// w within its source's range (a derivative's over the step)
    In(Src),
}

/// Where a factor of a located step's product finds its range each round.
#[derive(Clone, Copy)]
enum Src {
    Fix(f64, f64),
    /// a node's (a derivative's within the step)
    Node(N),
    /// a switch's difference a − b within the step
    Diff(N, N),
    /// the change of a switch's difference a − b between two instants within the step
    Change(N, N),
}

/// Each node as a sum of atoms and a constant: sums, differences, multiples and negations taken
/// apart, an unknown its definition's (an assignment's: a parameter-like product such as a belt's
/// pass rate down to the state it is of); what is left an atom (a state, an input, a product, a
/// function). A product of two of these multiplied out has products of atoms only.
type Lf = (Vec<(N, f64)>, f64);

/// (`fixed`: the value of a node that reads constant inputs only, a switch forcing a signal by hand
/// kept off: its branch taken)
fn linear_forms(m: &Model, fixed: &dyn Fn(N) -> Option<f64>) -> Vec<Lf> {
    linear_forms_of(m, fixed, &Default::default(), &[])
}

/// `linear_forms`, the unknowns in `atoms` atoms of their own, not their definitions (the values a step
/// holds, as a switch within it sees them)
/// (`solved`: definitions besides the equations', the tape's assignments of unknowns it isolates: a
/// vessel's level from its volume and its volume from its mass)
fn linear_forms_of(m: &Model, fixed: &dyn Fn(N) -> Option<f64>, atoms: &std::collections::HashSet<u32>, solved: &[(u32, N)]) -> Vec<Lf> {
    let mut def: std::collections::HashMap<u32, N> = solved.iter().copied().collect();
    for e in &m.eqs {
        match e {
            Eqn::Def { var, value } => {
                def.insert(*var, *value);
            }
            Eqn::Res { lhs, rhs } => {
                // (an unknown alone on either side: the other side's; an alias of a state, an
                // InRange's U bound to it, its state's)
                if let Node::Var(v) = m.node(*lhs) {
                    if m.vars[v as usize].kind == Kind::Unknown {
                        def.entry(v).or_insert(*rhs);
                        continue;
                    }
                }
                if let Node::Var(v) = m.node(*rhs) {
                    if m.vars[v as usize].kind == Kind::Unknown {
                        def.entry(v).or_insert(*lhs);
                    }
                }
            }
        }
    }
    // (a number, or a value of numbers and constant inputs only: a drive's max(T, 1e-3), folded)
    let konst = |n: N| match m.node(n) {
        Node::Num(k) => Some(k),
        _ if real_node(m, n) => fixed(n),
        _ => None,
    };
    let comb = |x: &Lf, y: &Lf, k: f64| -> Lf {
        let mut t = x.0.clone();
        for (a, c) in &y.0 {
            match t.iter_mut().find(|p| p.0 == *a) {
                Some(p) => p.1 += k * c,
                None => t.push((*a, k * c)),
            }
        }
        t.retain(|p| p.1 != 0.0);
        (t, x.1 + k * y.1)
    };
    let scale = |x: &Lf, k: f64| -> Lf { (x.0.iter().map(|(a, c)| (*a, c * k)).filter(|p| p.1 != 0.0).collect(), x.1 * k) };
    let mut memo: Vec<Option<Lf>> = vec![None; m.nodes.len()];
    #[allow(clippy::too_many_arguments)]
    fn go(n: N, m: &Model, def: &std::collections::HashMap<u32, N>, memo: &mut Vec<Option<Lf>>, depth: usize, konst: &dyn Fn(N) -> Option<f64>, comb: &dyn Fn(&Lf, &Lf, f64) -> Lf, scale: &dyn Fn(&Lf, f64) -> Lf, fixed: &dyn Fn(N) -> Option<f64>) -> Lf {
        if let Some(l) = &memo[n.0 as usize] {
            return l.clone();
        }
        let atom = (vec![(n, 1.0)], 0.0);
        if let Some(k) = konst(n) {
            memo[n.0 as usize] = Some((vec![], k));
            return (vec![], k);
        }
        let mut f = |x: N| if depth < 64 { go(x, m, def, memo, depth + 1, konst, comb, scale, fixed) } else { (vec![(x, 1.0)], 0.0) };
        let l = match m.node(n) {
            Node::Num(x) => (vec![], x),
            Node::Bool(b) => (vec![], if b { 1.0 } else { 0.0 }),
            Node::Ite(c, a, b) if fixed(c).is_some() => f(if fixed(c) != Some(0.0) { a } else { b }),
            Node::Var(v) if m.vars[v as usize].kind == Kind::Unknown => match def.get(&v) {
                Some(d) => {
                    let l = f(*d);
                    // (an unknown its definition makes linear in atoms: those; else itself)
                    if l.0.iter().all(|(a, _)| *a != n) { l } else { atom }
                }
                None => atom,
            },
            Node::Un(Un::Neg, a) => scale(&f(a), -1.0),
            Node::Bin(Bin::Add, a, b) => comb(&f(a), &f(b), 1.0),
            Node::Bin(Bin::Sub, a, b) => comb(&f(a), &f(b), -1.0),
            Node::Bin(Bin::Mul, a, b) if konst(a).is_some() => scale(&f(b), konst(a).unwrap()),
            Node::Bin(Bin::Mul, a, b) if konst(b).is_some() => scale(&f(a), konst(b).unwrap()),
            Node::Bin(Bin::Div, a, b) if konst(b).is_some_and(|k| k != 0.0) => scale(&f(a), 1.0 / konst(b).unwrap()),
            // (a factor whose form is a number, an unknown solved as one: a medium's constant density)
            Node::Bin(o @ (Bin::Mul | Bin::Div), a, b) => {
                let (la, lb) = (f(a), f(b));
                match (o, la.0.is_empty(), lb.0.is_empty()) {
                    (Bin::Mul, true, _) => scale(&lb, la.1),
                    (Bin::Mul, _, true) => scale(&la, lb.1),
                    (Bin::Div, _, true) if lb.1 != 0.0 => scale(&la, 1.0 / lb.1),
                    _ => atom,
                }
            }
            _ => atom,
        };
        memo[n.0 as usize] = Some(l.clone());
        l
    }
    def.retain(|v, _| !atoms.contains(v));
    (0..m.nodes.len()).map(|i| go(N(i as u32), m, &def, &mut memo, 0, &konst, &comb, &scale, fixed)).collect()
}

/// Whether node `n` is a number (a value), not a Boolean.
fn real_node(m: &Model, n: N) -> bool {
    match m.node(n) {
        Node::Num(_) => true,
        Node::Bool(_) => false,
        Node::Var(v) => !m.vars[v as usize].boolean,
        Node::Un(o, _) => o != Un::Not,
        Node::Bin(o, _, _) => matches!(o, Bin::Add | Bin::Sub | Bin::Mul | Bin::Div | Bin::Pow | Bin::Min | Bin::Max | Bin::Atan2),
        Node::Ite(_, a, _) => real_node(m, a),
    }
}

/// Every node of the model at an instant, its variables `vars`; what a node needs beyond its value
/// (a square root's sign) into `side`; with `relax`, its products, quotients and functions as
/// variables of their own, there.
fn nodes(m: &Model, vars: &[Z], side: &mut Vec<Bool>, mut relax: Option<&mut Vec<Relax>>, lf: &[Lf], force: &[(N, Bool)]) -> Vec<Z> {
    // (a value of numbers only, its linear form's constant: a number to z3 too)
    let folded = |n: N| real_node(m, n) && !matches!(m.node(n), Node::Var(_)) && lf[n.0 as usize].0.is_empty();
    let konst = |n: N| matches!(m.node(n), Node::Num(_)) || folded(n);
    // (a product of two multiplied out, each product of two atoms relaxed on its own: exact where one
    // of them is at its bound)
    let mut pairs: std::collections::HashMap<(N, N), Real> = Default::default();
    let zero = || Real::from_rational(0, 1);
    let mut nv: Vec<Z> = Vec::with_capacity(m.nodes.len());
    for i in 0..m.nodes.len() {
        if folded(N(i as u32)) {
            nv.push(Z::R(num(lf[i].1)));
            continue;
        }
        let z = match m.node(N(i as u32)) {
            Node::Num(x) => Z::R(num(x)),
            Node::Bool(b) => Z::B(Bool::from_bool(b)),
            Node::Var(v) => vars[v as usize].clone(),
            Node::Un(o, a) => {
                let a = &nv[a.0 as usize];
                match o {
                    Un::Neg => Z::R(a.r().unary_minus()),
                    Un::Not => Z::B(a.b().not()),
                    Un::Abs => {
                        let r = a.r();
                        Z::R(r.ge(zero()).ite(&r, &r.unary_minus()))
                    }
                    Un::Sign => {
                        let r = a.r();
                        Z::R(r.gt(zero()).ite(&Real::from_rational(1, 1), &r.lt(zero()).ite(&Real::from_rational(-1, 1), &zero())))
                    }
                    Un::Sqrt if relax.is_none() => {
                        // (y ≥ 0 with y² = a where a ≥ 0; else any value)
                        let (r, y) = (a.r(), Real::fresh_const("sqrt"));
                        side.push(r.ge(zero()).implies(Bool::and(&[y.ge(zero()), Real::mul(&[y.clone(), y.clone()]).eq(&r)])));
                        Z::R(y)
                    }
                    _ => {
                        let w = Real::fresh_const("function");
                        if let Some(rl) = relax.as_deref_mut() {
                            rl.push(Relax { n: N(i as u32), w: w.clone(), kind: RK::Range });
                        }
                        Z::R(w)
                    }
                }
            }
            Node::Bin(Bin::Mul, a, b) if relax.is_some() && !konst(a) && !konst(b) => {
                // (Σ xᵢ aᵢ + x₀)(Σ yⱼ bⱼ + y₀): each aᵢ·bⱼ a variable of its own, relaxed)
                // (atoms not encoded yet, a definition's nodes after this one: the two factors as they are)
                let ready = |l: &Lf| l.0.iter().all(|(x, _)| (x.0 as usize) < i);
                let (mut la, mut lb) = (lf[a.0 as usize].clone(), lf[b.0 as usize].clone());
                if !ready(&la) || !ready(&lb) {
                    la = (vec![(a, 1.0)], 0.0);
                    lb = (vec![(b, 1.0)], 0.0);
                }
                let mut sum = vec![Real::from_rational(0, 1)];
                for (p, cp) in &la.0 {
                    for (q, cq) in &lb.0 {
                        let key = if p <= q { (*p, *q) } else { (*q, *p) };
                        let w = match pairs.get(&key) {
                            Some(w) => w.clone(),
                            None => {
                                let w = Real::fresh_const("product");
                                relax.as_deref_mut().unwrap().push(Relax { n: N(u32::MAX), w: w.clone(), kind: RK::Mul(nv[key.0 .0 as usize].r(), nv[key.1 .0 as usize].r(), key.0, key.1) });
                                pairs.insert(key, w.clone());
                                w
                            }
                        };
                        sum.push(Real::mul(&[num(cp * cq), w]));
                    }
                    if lb.1 != 0.0 {
                        sum.push(Real::mul(&[num(cp * lb.1), nv[p.0 as usize].r()]));
                    }
                }
                if la.1 != 0.0 {
                    for (q, cq) in &lb.0 {
                        sum.push(Real::mul(&[num(la.1 * cq), nv[q.0 as usize].r()]));
                    }
                }
                sum.push(num(la.1 * lb.1));
                Z::R(add_all(&sum))
            }
            Node::Bin(o, a, b) => {
                let (x, y) = (&nv[a.0 as usize], &nv[b.0 as usize]);
                match o {
                    Bin::Add => Z::R(Real::add(&[x.r(), y.r()])),
                    Bin::Sub => Z::R(Real::sub(&[x.r(), y.r()])),
                    Bin::Mul if relax.is_some() && !konst(a) && !konst(b) => {
                        let w = Real::fresh_const("product");
                        relax.as_deref_mut().unwrap().push(Relax { n: N(i as u32), w: w.clone(), kind: RK::Mul(x.r(), y.r(), a, b) });
                        Z::R(w)
                    }
                    Bin::Div if relax.is_some() && !konst(b) => {
                        let w = Real::fresh_const("quotient");
                        relax.as_deref_mut().unwrap().push(Relax { n: N(i as u32), w: w.clone(), kind: RK::Div(x.r(), y.r(), b) });
                        Z::R(w)
                    }
                    Bin::Mul => Z::R(Real::mul(&[x.r(), y.r()])),
                    Bin::Div => Z::R(x.r().div(y.r())),
                    Bin::Pow => match m.node(b) {
                        Node::Num(k) if relax.is_none() && k == k.trunc() && (0.0..=8.0).contains(&k) => Z::R((0..k as usize).fold(Real::from_rational(1, 1), |p, _| Real::mul(&[p, x.r()]))),
                        _ => {
                            let w = Real::fresh_const("power");
                            if let Some(rl) = relax.as_deref_mut() {
                                rl.push(Relax { n: N(i as u32), w: w.clone(), kind: RK::Range });
                            }
                            Z::R(w)
                        }
                    },
                    Bin::Min => Z::R(x.r().le(y.r()).ite(&x.r(), &y.r())),
                    Bin::Max => Z::R(x.r().ge(y.r()).ite(&x.r(), &y.r())),
                    Bin::Atan2 => Z::R(Real::fresh_const("atan2")),
                    Bin::Lt => Z::B(x.r().lt(y.r())),
                    Bin::Le => Z::B(x.r().le(y.r())),
                    Bin::Gt => Z::B(x.r().gt(y.r())),
                    Bin::Ge => Z::B(x.r().ge(y.r())),
                    Bin::Eq | Bin::Ne => {
                        let e = match (x, y) {
                            (Z::B(p), Z::B(q)) => p.iff(q),
                            _ => x.r().eq(y.r()),
                        };
                        Z::B(if o == Bin::Eq { e } else { e.not() })
                    }
                    Bin::And => Z::B(Bool::and(&[x.b(), y.b()])),
                    Bin::Or => Z::B(Bool::or(&[x.b(), y.b()])),
                }
            }
            Node::Ite(c, a, b) => {
                let c = nv[c.0 as usize].b();
                match (&nv[a.0 as usize], &nv[b.0 as usize]) {
                    (Z::B(p), Z::B(q)) => Z::B(c.ite(p, q)),
                    (p, q) => Z::R(c.ite(&p.r(), &q.r())),
                }
            }
        };
        // (a comparison on the side a step stopped at it leaves it)
        nv.push(match force.iter().find(|f| f.0 .0 as usize == i) {
            Some((_, b)) => Z::B(b.clone()),
            None => z,
        });
    }
    nv
}

/// One instant's variables (`tag` in their names), its equations into `facts`.
struct Frame {
    vars: Vec<Z>,
    /// each node's value at it (a switch's term of values the step holds, read at the step's start)
    nv: Vec<Z>,
}

fn frame(m: &Model, tag: &str, fixed: &dyn Fn(usize) -> Option<Z>, facts: &mut Vec<Bool>, relax: Option<&mut Vec<Relax>>, lf: &[Lf]) -> Frame {
    frame_with(m, tag, fixed, facts, relax, lf, &[], None)
}

/// An instant within a step: comparisons forced (`force`: a switch the step stopped at, on its new side),
/// the values the step holds (`held`, fixed by the caller) not solved for: their equations left out.
#[allow(clippy::too_many_arguments)]
fn frame_with(m: &Model, tag: &str, fixed: &dyn Fn(usize) -> Option<Z>, facts: &mut Vec<Bool>, relax: Option<&mut Vec<Relax>>, lf: &[Lf], force: &[(N, Bool)], held: Option<&std::collections::HashSet<u32>>) -> Frame {
    let vars: Vec<Z> = m
        .vars
        .iter()
        .enumerate()
        .map(|(i, v)| {
            fixed(i).unwrap_or_else(|| match () {
                _ if v.boolean => Z::B(Bool::new_const(format!("v{i}@{tag}"))),
                // (an Integer's, a count: whole numbers, as z3's integers)
                _ if v.integer => Z::R(Real::from_int(&z3::ast::Int::new_const(format!("v{i}@{tag}")))),
                _ => Z::R(Real::new_const(format!("v{i}@{tag}"))),
            })
        })
        .collect();
    let nv = nodes(m, &vars, facts, relax, lf, force);
    for e in &m.eqs {
        if let (Eqn::Def { var, .. }, Some(held)) = (e, held) {
            if held.contains(var) {
                continue;
            }
        }
        facts.push(match e {
            Eqn::Res { lhs, rhs } => match (&nv[lhs.0 as usize], &nv[rhs.0 as usize]) {
                (Z::B(p), Z::B(q)) => p.iff(q),
                (p, q) => p.r().eq(q.r()),
            },
            Eqn::Def { var, value } => match (&vars[*var as usize], &nv[value.0 as usize]) {
                (Z::B(p), q) => p.iff(q.b()),
                (p, q) => p.r().eq(q.r()),
            },
        });
    }
    Frame { vars, nv }
}

/// An invariant guessed: Σ a·x ≤ c over states (and real pre values), under a discrete value where
/// given; or a discrete value's implication.
#[derive(Clone)]
enum Cand {
    Le { guard: Option<(u32, bool)>, terms: Vec<(u32, f64)>, c: f64 },
    /// p (and p2) => q, discrete values' literals
    Imp { p: (u32, bool), p2: Option<(u32, bool)>, q: (u32, bool) },
    /// a requirement (its index)
    Req(usize),
}

fn lin(terms: &[(u32, f64)], x: &[f64]) -> f64 {
    terms.iter().map(|(v, a)| a * x[*v as usize]).sum()
}

impl Cand {
    fn holds(&self, x: &[f64]) -> bool {
        match self {
            // (a bound rounded to six digits, -0.5, held by a run's -0.4999999999: its float's noise)
            // (its guard false: it holds; none: its sum decides)
            Cand::Le { guard, terms, c } => guard.map_or(false, |(p, v)| (x[p as usize] != 0.0) != v) || {
                let l = lin(terms, x);
                l <= *c + 1e-9 * c.abs().max(l.abs()).max(1.0)
            },
            Cand::Imp { p, p2, q } => (x[p.0 as usize] != 0.0) != p.1 || p2.is_some_and(|p2| (x[p2.0 as usize] != 0.0) != p2.1) || (x[q.0 as usize] != 0.0) == q.1,
            Cand::Req(_) => true,
        }
    }
    fn text(&self, m: &Model) -> String {
        let lit = |(p, v): (u32, bool)| if v { m.vars[p as usize].name.clone() } else { format!("not {}", m.vars[p as usize].name) };
        match self {
            Cand::Le { guard, terms, c } => {
                let body = format!("{} <= {}", sum(m, terms, short, " "), short(*c));
                guard.map_or(body.clone(), |g| format!("{} => {body}", lit(g)))
            }
            Cand::Imp { p, p2: None, q } => format!("{} => {}", lit(*p), lit(*q)),
            Cand::Imp { p, p2: Some(p2), q } => format!("{} and {} => {}", lit(*p), lit(*p2), lit(*q)),
            Cand::Req(i) => format!("requirement {i}"),
        }
    }
    /// As an Invariant block's Condition: `g => b` as `not g or b`, a coefficient's `*` written, its numbers
    /// as proven (not rounded as `text` shows them); none where it reads a value of the step's own
    /// (`pre($cond3)`), which the diagram has no name for.
    fn modelica(&self, m: &Model) -> Option<String> {
        let neg = |(p, v): (u32, bool)| if v { format!("not {}", m.vars[p as usize].name) } else { m.vars[p as usize].name.clone() };
        let s = match self {
            Cand::Le { guard, terms, c } => {
                let body = format!("{} <= {}", sum(m, terms, |a| a.to_string(), "*"), c);
                guard.map_or(body.clone(), |g| format!("{} or {body}", neg(g)))
            }
            Cand::Imp { p, p2, q } => [Some(*p), *p2].into_iter().flatten().map(neg).chain([neg((q.0, !q.1))]).collect::<Vec<_>>().join(" or "),
            Cand::Req(_) => return None,
        };
        (!s.contains('$')).then_some(s)
    }
}

/// A sum's terms as written, a coefficient (as `num` writes it) before its name with `by` between (`2.5 x`,
/// `2.5*x`).
fn sum(m: &Model, terms: &[(u32, f64)], num: fn(f64) -> String, by: &str) -> String {
    let mut s = String::new();
    for (k, (v, a)) in terms.iter().enumerate() {
        let (sign, a) = if *a < 0.0 { (if k == 0 { "-" } else { " - " }, -a) } else { (if k == 0 { "" } else { " + " }, *a) };
        s += &format!("{sign}{}{}", if (a - 1.0).abs() < 1e-12 { String::new() } else { format!("{}{by}", num(a)) }, m.vars[*v as usize].name);
    }
    s
}

/// To six significant digits.
fn nice(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let e = 10f64.powi(5 - v.abs().log10().floor() as i32);
    (v * e).round() / e
}

fn short(x: f64) -> String {
    let s = format!("{:.6}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    // (−0, or less than half a millionth below 0: 0)
    if s == "-0" { "0".to_string() } else { s.to_string() }
}

/// A requirement at an instant (its frame, its time).
/// A requirement's From as a run judges it: reached within rounding (3 steps of 0.3 s at 0.9 s).
fn from_eps(from: f64) -> f64 {
    from - 1e-9 * from.abs().max(1.0)
}

fn req_at(r: &Req, f: &Frame, time: &Real) -> Option<Bool> {
    let act = |a: &Option<u32>| a.map_or(Bool::from_bool(true), |a| f.vars[a as usize].b());
    match r {
        Req::InRange { u, active, min, max, from, .. } => {
            let u = f.vars[*u as usize].r();
            let mut inside = vec![];
            if min.abs() < 1e60 {
                inside.push(u.ge(num(*min)));
            }
            if max.abs() < 1e60 {
                inside.push(u.le(num(*max)));
            }
            Some(Bool::and(&[time.ge(num(from_eps(*from))), act(active)]).implies(all(&inside)))
        }
        Req::Always { cond, active, from, .. } => Some(Bool::and(&[time.ge(num(from_eps(*from))), act(active)]).implies(f.vars[*cond as usize].b())),
        _ => None,
    }
}

/// The flow between two samples where the plant is linear in its states, its matrix a function of
/// discrete values held through the step (a valve open, fans on): x(t + h) = x + Γ f(x), Γ the integral
/// of e^{As} over the step for A that mode's (Euler's h I its first term). Exact for the flow, the
/// control acting at the samples, up to its coefficients' rounding.
#[derive(Clone)]
pub struct Flow {
    /// the Boolean values A depends on
    pub modes: Vec<u32>,
    /// for each of their combinations met (bit k modes[k]): Γ
    pub gamma: Vec<(Vec<bool>, Vec<Vec<f64>>)>,
    /// each combination's bound of how far the flow strays from the line between two samples, per
    /// derivative: |Γ(τ) - τ/h Γ(h)| at most Γ(|A|, h) - h I, its series' terms all positive
    pub stray: Vec<Vec<Vec<f64>>>,
}

impl Flow {
    /// The combination of the mode values in `vals` (a point's): its Γ.
    pub fn gamma_at(&self, vals: &[f64]) -> &Vec<Vec<f64>> {
        let bits: Vec<bool> = self.modes.iter().map(|v| vals[*v as usize] != 0.0).collect();
        &self.gamma.iter().find(|(b, _)| *b == bits).unwrap_or(&self.gamma[0]).1
    }
}

/// e^M by scaling and squaring, a Taylor series of order 24 for the scaled matrix.
fn expm(a: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = a.len();
    let norm = a.iter().map(|r| r.iter().map(|x| x.abs()).sum::<f64>()).fold(0.0, f64::max);
    let s = if norm > 0.5 { (norm / 0.5).log2().ceil() as i32 } else { 0 };
    let k = 0.5f64.powi(s);
    let m: Vec<Vec<f64>> = a.iter().map(|r| r.iter().map(|x| x * k).collect()).collect();
    let mul = |x: &[Vec<f64>], y: &[Vec<f64>]| -> Vec<Vec<f64>> { (0..n).map(|i| (0..n).map(|j| (0..n).map(|l| x[i][l] * y[l][j]).sum()).collect()).collect() };
    let mut e: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
    let mut term = e.clone();
    for q in 1..=24 {
        term = mul(&term, &m).into_iter().map(|r| r.into_iter().map(|x| x / q as f64).collect()).collect();
        for i in 0..n {
            for j in 0..n {
                e[i][j] += term[i][j];
            }
        }
    }
    for _ in 0..s {
        e = mul(&e, &e);
    }
    e
}

/// ∫₀ᵗ e^{As} ds: the top right block of e^{[[A t, t I], [0, 0]]}.
pub(super) fn gamma_of(a: &[Vec<f64>], t: f64) -> Vec<Vec<f64>> {
    let n = a.len();
    let mut big = vec![vec![0.0; 2 * n]; 2 * n];
    for i in 0..n {
        for j in 0..n {
            big[i][j] = a[i][j] * t;
        }
        big[i][n + i] = t;
    }
    let e = expm(&big);
    (0..n).map(|i| e[i][n..].to_vec()).collect()
}

/// The model's flow where it is linear in its states in each mode ([`Flow`]): the Booleans its states'
/// derivatives read (through the values that follow the states within a step; discrete ones held),
/// each combination's Jacobian by intervals over a wide box, a point in each; else why not (a product
/// of states, the time read, a loop, too many modes).
pub fn flow(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64], t0: f64, h: f64) -> Result<Flow, String> {
    use fabelica_prove::affine::Tri;
    use fabelica_prove::slope::Dv;
    let n = m.states.len();
    if n == 0 {
        return Err("no states".into());
    }
    let held: std::collections::HashSet<u32> = m.pre.iter().map(|p| p.1).collect();
    let mut src: std::collections::HashMap<u32, N> = Default::default();
    for st in &tape.steps {
        if let TStep::Assign { var, value, .. } = st {
            src.insert(*var, *value);
        }
    }
    // (a Boolean no run of the proof changes: from inputs that are not free and parameters alone, a
    // part's open Manual, the run's hand forcing kept off; its start value, no mode)
    let mut memo: std::collections::HashMap<u32, bool> = Default::default();
    fn varies(m: &Model, src: &std::collections::HashMap<u32, N>, inp: &Inputs, v: u32, memo: &mut std::collections::HashMap<u32, bool>) -> bool {
        if let Some(&b) = memo.get(&v) {
            return b;
        }
        memo.insert(v, true);
        let var = &m.vars[v as usize];
        let b = match var.kind {
            Kind::Input => inp.free.contains(&v) || inp.ranges.iter().chain(&inp.constant).any(|r| r.0 == v) || m.free_values.iter().any(|f| f.0 == v),
            Kind::Unknown => src.get(&v).is_none_or(|&n| {
                let mut stack = vec![n];
                let mut seen = std::collections::HashSet::new();
                let mut any = false;
                while let Some(x) = stack.pop() {
                    if any || !seen.insert(x) {
                        continue;
                    }
                    match m.node(x) {
                        Node::Var(w) => any = varies(m, src, inp, w, memo),
                        Node::Un(_, a) => stack.push(a),
                        Node::Bin(_, a, b) => stack.extend([a, b]),
                        Node::Ite(c, a, b) => stack.extend([c, a, b]),
                        Node::Num(_) | Node::Bool(_) => {}
                    }
                }
                any
            }),
            _ => true,
        };
        memo.insert(v, b);
        b
    }
    // (the Booleans the derivatives read; the time, a loop's unknown: not a flow of this kind)
    let mut modes: Vec<u32> = vec![];
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<N> = vec![];
    for (_, d) in &m.states {
        stack.push(*src.get(d).ok_or("a state's derivative solved in a loop")?);
    }
    while let Some(x) = stack.pop() {
        if !seen.insert(x) {
            continue;
        }
        match m.node(x) {
            Node::Var(v) => {
                let var = &m.vars[v as usize];
                match var.kind {
                    Kind::State => {}
                    Kind::Time => return Err("the derivatives read the time".into()),
                    _ if var.boolean && !varies(m, &src, inp, v, &mut memo) => {}
                    _ if var.boolean => {
                        if !modes.contains(&v) {
                            modes.push(v);
                        }
                    }
                    Kind::Unknown if !held.contains(&v) => stack.push(*src.get(&v).ok_or_else(|| format!("{} solved in a loop", var.name))?),
                    _ => {}
                }
            }
            Node::Un(_, a) => stack.push(a),
            Node::Bin(_, a, b) => stack.extend([a, b]),
            Node::Ite(c, a, b) => stack.extend([c, a, b]),
            Node::Num(_) | Node::Bool(_) => {}
        }
    }
    if modes.len() > 6 {
        return Err(format!("{} discrete values its dynamics read, more than 6: {}", modes.len(), modes.iter().map(|v| m.vars[*v as usize].name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let wide = (-1e6, 1e6);
    let mut gamma: Vec<(Vec<bool>, Vec<Vec<f64>>)> = vec![];
    let mut stray: Vec<Vec<Vec<f64>>> = vec![];
    for c in 0..(1usize << modes.len()) {
        let bits: Vec<bool> = (0..modes.len()).map(|k| c >> k & 1 == 1).collect();
        let fixed = |v: u32| modes.iter().position(|x| *x == v).map(|k| Dv::B(if bits[k] { Tri::T } else { Tri::F }));
        let mut vals: Vec<Dv> = (0..m.vars.len())
            .map(|i| {
                let (var, u) = (&m.vars[i], i as u32);
                if let Some(d) = fixed(u) {
                    return d;
                }
                match var.kind {
                    Kind::Time => Dv::konst_i((t0, t0 + 1e9)),
                    Kind::Input if m.free_values.iter().any(|f| f.0 == u) => if var.boolean { Dv::B(Tri::U) } else { Dv::konst_i((f64::NEG_INFINITY, f64::INFINITY)) },
                    Kind::Input if var.boolean && !inp.free.contains(&u) => Dv::B(if start[i] != 0.0 { Tri::T } else { Tri::F }),
                    _ if var.boolean => Dv::B(Tri::U),
                    Kind::Input => match inp.ranges.iter().chain(&inp.constant).find(|r| r.0 == u) {
                        Some(&(_, lo, hi)) => Dv::konst_i((lo, hi)),
                        None => Dv::konst_i((start[i], start[i])),
                    },
                    _ => Dv::konst_i(wide),
                }
            })
            .collect();
        for (j, (x, _)) in m.states.iter().enumerate() {
            vals[*x as usize] = Dv::var(wide, j, n);
        }
        let mut nv: Vec<Dv> = vec![Dv::konst_i((0.0, 0.0)); m.nodes.len()];
        for st in &tape.steps {
            match st {
                TStep::Assign { seg, var, value } => {
                    fabelica_prove::tape::run(m, seg, &mut nv, &vals);
                    let mut d = nv[value.0 as usize].clone();
                    if let Some(f) = fixed(*var) {
                        d = f;
                    } else if held.contains(var) && !m.vars[*var as usize].boolean {
                        // (a discrete value: held through the step, no slope)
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
        let mut a = vec![vec![0.0; n]; n];
        for (i, (_, d)) in m.states.iter().enumerate() {
            let g = vals[*d as usize].grad(n);
            for j in 0..n {
                let (lo, hi) = g[j];
                if !(lo.is_finite() && hi.is_finite()) || (hi - lo).abs() > 1e-9 * lo.abs().max(hi.abs()).max(1e-12) {
                    return Err(format!("{}'s derivative not linear in {} (a product of states, a function of one)", m.vars[m.states[i].0 as usize].name, m.vars[m.states[j].0 as usize].name));
                }
                a[i][j] = 0.5 * (lo + hi);
            }
        }
        let abs: Vec<Vec<f64>> = a.iter().map(|r| r.iter().map(|x| x.abs()).collect()).collect();
        let mut s = gamma_of(&abs, h);
        for (i, row) in s.iter_mut().enumerate() {
            row[i] -= h;
            for x in row.iter_mut() {
                *x = x.max(0.0) * (1.0 + 1e-9);
            }
        }
        stray.push(s);
        gamma.push((bits, gamma_of(&a, h)));
    }
    Ok(Flow { modes, gamma, stray })
}

/// The values a step starts from that the invariants bound: the states, then the discrete values that
/// are not Boolean (a count, a time recorded), as their pre values.
fn boxed(m: &Model) -> Vec<u32> {
    m.states.iter().map(|(x, _)| *x).chain(m.pre.iter().map(|(pv, _)| *pv).filter(|pv| !m.vars[*pv as usize].boolean)).collect()
}

/// Each node's range over the states in a box (the step's start), and at the next instant: the
/// interval engine's enclosure of the two instants (inputs free, discrete values any).
#[allow(clippy::type_complexity)]
fn ranges(m: &Model, tape: &Tape, start: &[f64], inp: &Inputs, bx: &[(f64, f64)], t0: f64, h: f64) -> Option<(Vec<(f64, f64)>, Vec<(f64, f64)>, Option<Vec<(f64, f64)>>)> {
    use fabelica_prove::affine::{Aff, Tri, Val};
    use fabelica_prove::enclose::{self, Syms, Work};
    let mut syms = Syms::default();
    let mut w = Work::new(m);
    let big = 1e12;
    let iv = |syms: &mut Syms, lo: f64, hi: f64| {
        let (lo, hi) = (lo.max(-big), hi.min(big));
        Val::A(Aff::sym(0.5 * lo + 0.5 * hi, syms.fresh(), 0.5 * (hi - lo)))
    };
    let given = |syms: &mut Syms, i: usize, t: f64| -> Val {
        let v = &m.vars[i];
        let u = i as u32;
        match v.kind {
            Kind::Time => iv(syms, t, t + 1e9),
            Kind::Input if inp.free.contains(&u) => Val::B(Tri::U),
            Kind::Input if m.free_values.iter().any(|f| f.0 == u) => if v.boolean { Val::B(Tri::U) } else { iv(syms, -big, big) },
            Kind::Input => match inp.ranges.iter().chain(&inp.constant).find(|r| r.0 == u) {
                Some(&(_, lo, hi)) => iv(syms, lo, hi),
                None if v.boolean => Val::B(if start[i] != 0.0 { Tri::T } else { Tri::F }),
                None => Val::A(Aff::konst(start[i])),
            },
            Kind::Pre if v.boolean => Val::B(Tri::U),
            Kind::Pre => iv(syms, -big, big),
            _ => Val::B(Tri::F),
        }
    };
    let all = fabelica_prove::tape::Seg { nodes: (0..m.nodes.len() as u32).map(N).collect() };
    let range = |v: &Val| match v {
        Val::B(Tri::T) => (1.0, 1.0),
        Val::B(Tri::F) => (0.0, 0.0),
        Val::B(Tri::U) => (0.0, 1.0),
        Val::A(a) => (a.lo(), a.hi()),
    };
    let mut v0: Vec<Val> = (0..m.vars.len()).map(|i| given(&mut syms, i, t0)).collect();
    for (j, x) in boxed(m).iter().enumerate() {
        v0[*x as usize] = iv(&mut syms, bx[j].0, bx[j].1);
    }
    let mut guess = start.to_vec();
    enclose::instant(m, tape, &mut v0, &mut guess, &mut syms, &mut w, &[]).ok()?;
    fabelica_prove::tape::run(m, &all, &mut w.nv, &v0);
    let r0: Vec<(f64, f64)> = w.nv.iter().map(range).collect();
    let mut v1: Vec<Val> = (0..m.vars.len()).map(|i| given(&mut syms, i, t0 + h)).collect();
    for (x, d) in &m.states {
        v1[*x as usize] = Val::A(Aff::lin(1.0, &v0[*x as usize].aff(), h, &v0[*d as usize].aff(), 0.0));
    }
    // (a step that may stop at a switch: its states within a box B that x + [0, h]·f(B) does not leave,
    // every instant on the way in it; the step's end x + h·f(B); B's values those of the instant a step
    // stops at)
    let mut rb = None;
    if !live_switches(m, tape, inp).is_empty() {
        let xr: Vec<(f64, f64)> = m.states.iter().map(|(x, _)| range(&v0[*x as usize])).collect();
        let reach = |f: &[(f64, f64)]| -> Vec<(f64, f64)> { xr.iter().zip(f).map(|(x, f)| (x.0 + h * f.0.min(0.0), x.1 + h * f.1.max(0.0))).collect() };
        let widen = |b: Vec<(f64, f64)>| -> Vec<(f64, f64)> { b.into_iter().map(|(lo, hi)| (lo - 0.1 * (hi - lo) - 1e-9 * lo.abs().max(1.0), hi + 0.1 * (hi - lo) + 1e-9 * hi.abs().max(1.0))).collect() };
        let mut b = widen(reach(&m.states.iter().map(|(_, d)| range(&v0[*d as usize])).collect::<Vec<_>>()));
        let mut found = None;
        for _ in 0..10 {
            let mut vb = v0.clone();
            for (j, (x, _)) in m.states.iter().enumerate() {
                vb[*x as usize] = iv(&mut syms, b[j].0, b[j].1);
            }
            let mut g = start.to_vec();
            if enclose::instant(m, tape, &mut vb, &mut g, &mut syms, &mut w, &[]).is_err() {
                break;
            }
            let fb: Vec<(f64, f64)> = m.states.iter().map(|(_, d)| range(&vb[*d as usize])).collect();
            let nb = reach(&fb);
            if nb.iter().all(|r| r.0.is_finite() && r.1.is_finite()) && nb.iter().zip(&b).all(|(n, o)| n.0 >= o.0 && n.1 <= o.1) {
                fabelica_prove::tape::run(m, &all, &mut w.nv, &vb);
                found = Some((w.nv.iter().map(range).collect::<Vec<_>>(), fb));
                break;
            }
            b = widen(nb);
        }
        // (no such box: no ranges, the envelopes left out)
        let (r_b, fb) = found?;
        for (j, (x, _)) in m.states.iter().enumerate() {
            let f = iv(&mut syms, fb[j].0, fb[j].1);
            v1[*x as usize] = Val::A(Aff::lin(1.0, &v0[*x as usize].aff(), h, &f.aff(), 0.0));
        }
        rb = Some(r_b);
    }
    for (pv, src) in &m.pre {
        v1[*pv as usize] = v0[*src as usize].clone();
    }
    enclose::instant(m, tape, &mut v1, &mut guess, &mut syms, &mut w, &[]).ok()?;
    fabelica_prove::tape::run(m, &all, &mut w.nv, &v1);
    let r1: Vec<(f64, f64)> = w.nv.iter().map(range).collect();
    Some((r0, r1, rb))
}

/// The relaxed nodes' bounds for ranges `r` (the engine's: on a grid of 1e-9, outward, a value 0
/// it rounded to 5e-324 one of it); a state's of the step's start the box `bx` its invariants make,
/// exactly.
fn envelopes(m: &Model, relax: &[Relax], r: &[(f64, f64)], bx: Option<&[(f64, f64)]>) -> Vec<Bool> {
    let fin = |(lo, hi): (f64, f64)| lo.is_finite() && hi.is_finite() && lo.abs() < 1e11 && hi.abs() < 1e11 && lo <= hi;
    let grid = |(lo, hi): (f64, f64)| ((lo * 1e9).floor() / 1e9, (hi * 1e9).ceil() / 1e9);
    let xs = boxed(m);
    let state_box = |n: N| -> Option<(f64, f64)> {
        let b = bx?;
        match m.node(n) {
            Node::Var(v) => xs.iter().position(|x| *x == v).map(|j| b[j]).filter(|(lo, hi)| lo.is_finite() && hi.is_finite()),
            _ => None,
        }
    };
    let r: Vec<(f64, f64)> = (0..r.len()).map(|i| state_box(N(i as u32)).unwrap_or_else(|| grid(r[i]))).collect();
    let r = &r[..];
    let mut out = vec![];
    // w = x·y over x in [xl, xu], y in [yl, yu]: McCormick
    // (its corners' products exact, z3's rationals: rounded, a box all but a point leaves its sliver empty)
    let mc = |out: &mut Vec<Bool>, w: &Real, x: &Real, y: &Real, (xl, xu): (f64, f64), (yl, yu): (f64, f64)| {
        let t = |a: f64, b: f64| Real::add(&[Real::mul(&[num(a), y.clone()]), Real::mul(&[num(b), x.clone()]), Real::mul(&[num(-a), num(b)])]);
        out.push(w.ge(t(xl, yl)));
        out.push(w.ge(t(xu, yu)));
        out.push(w.le(t(xu, yl)));
        out.push(w.le(t(xl, yu)));
    };
    for rl in relax {
        let rw = if rl.n.0 == u32::MAX { (f64::NEG_INFINITY, f64::INFINITY) } else { r[rl.n.0 as usize] };
        if fin(rw) {
            out.push(Bool::and(&[rl.w.ge(num(rw.0)), rl.w.le(num(rw.1))]));
        }
        match &rl.kind {
            RK::Mul(x, y, a, b) if fin(r[a.0 as usize]) && fin(r[b.0 as usize]) => mc(&mut out, &rl.w, x, y, r[a.0 as usize], r[b.0 as usize]),
            RK::In(sx) => {
                let rx = match *sx {
                    Src::Fix(lo, hi) => (lo, hi),
                    Src::Node(n) => r[n.0 as usize],
                    Src::Diff(a, b) => (r[a.0 as usize].0 - r[b.0 as usize].1, r[a.0 as usize].1 - r[b.0 as usize].0),
                    Src::Change(..) => (f64::NEG_INFINITY, f64::INFINITY),
                };
                if fin(rx) {
                    out.push(Bool::and(&[rl.w.ge(num(rx.0)), rl.w.le(num(rx.1))]));
                }
            }
            RK::Prod(x, y, sx, sy) => {
                let src = |s: &Src| match *s {
                    Src::Fix(lo, hi) => (lo, hi),
                    Src::Node(n) => r[n.0 as usize],
                    Src::Diff(a, b) => (r[a.0 as usize].0 - r[b.0 as usize].1, r[a.0 as usize].1 - r[b.0 as usize].0),
                    Src::Change(a, b) => {
                        let ((al, ah), (bl, bh)) = (r[a.0 as usize], r[b.0 as usize]);
                        let w = (ah - bl) - (al - bh);
                        (-w, w)
                    }
                };
                let (rx, ry) = (src(sx), src(sy));
                // (no range for a factor, the step's box not found: the product exact, as z3 takes it)
                if !(fin(rx) && fin(ry)) {
                    out.push(rl.w.eq(Real::mul(&[x.clone(), y.clone()])));
                } else {
                    // (a factor whose range holds 0 inside it split there, each piece's envelope where its sign
                    // is: exact at 0 as at the ends, a drive at rest moving nothing)
                    let (x, y, rx, ry) = if rx.0 < 0.0 && rx.1 > 0.0 { (y, x, ry, rx) } else { (x, y, rx, ry) };
                    if ry.0 < 0.0 && ry.1 > 0.0 {
                        for (guard, piece) in [(y.le(num(0.0)), (ry.0, 0.0)), (y.ge(num(0.0)), (0.0, ry.1))] {
                            let mut part = vec![];
                            mc(&mut part, &rl.w, x, y, rx, piece);
                            out.extend(part.iter().map(|e| guard.implies(e)));
                        }
                    } else {
                        mc(&mut out, &rl.w, x, y, rx, ry);
                    }
                }
            }
            // (x = w·y, y away from 0)
            RK::Div(x, y, b) if fin(rw) && fin(r[b.0 as usize]) && (r[b.0 as usize].0 > 0.0 || r[b.0 as usize].1 < 0.0) => {
                let (yl, yu) = r[b.0 as usize];
                let (wl, wu) = rw;
                let t = |a: f64, c: f64| Real::add(&[Real::mul(&[num(a), y.clone()]), Real::mul(&[num(c), rl.w.clone()]), Real::mul(&[num(-a), num(c)])]);
                out.push(x.ge(t(wl, yl)));
                out.push(x.ge(t(wu, yu)));
                out.push(x.le(t(wu, yl)));
                out.push(x.le(t(wl, yu)));
            }
            _ => {}
        }
    }
    out
}

/// The directions of the states a mode's derivatives leave unchanged (w with wᵀJ = 0 at its
/// instants): the eigenvectors of Σ J Jᵀ its smallest eigenvalues have (Jacobi's method).
/// (and the mean Jacobian of the mode's derivatives, its pairs' eigenvectors guessed too)
fn conserved(m: &Model, tape: &Tape, samples: &[&Vec<f64>]) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let n = m.states.len();
    if n == 0 || samples.is_empty() {
        return (vec![], vec![]);
    }
    let mut g = vec![vec![0.0; n]; n];
    let mut mean = vec![vec![0.0; n]; n];
    for s in samples {
        // J[i][j] = ∂der_i/∂x_j by differences
        let der = |v: &[f64]| -> Vec<f64> { m.states.iter().map(|(_, d)| v[*d as usize]).collect() };
        let base = der(s);
        let mut jac = vec![vec![0.0; n]; n];
        for j in 0..n {
            let mut v = (*s).clone();
            let x = m.states[j].0 as usize;
            let dx = 1e-6 * v[x].abs().max(1.0);
            v[x] += dx;
            if point::solve(m, tape, &mut v).is_err() {
                return (vec![], vec![]);
            }
            let d = der(&v);
            for i in 0..n {
                jac[i][j] = (d[i] - base[i]) / dx;
                mean[i][j] += jac[i][j] / samples.len() as f64;
            }
        }
        for a in 0..n {
            for b in 0..n {
                g[a][b] += (0..n).map(|i| jac[a][i] * jac[b][i]).sum::<f64>();
            }
        }
    }
    let (vals, vecs) = jacobi(g);
    let scale = vals.iter().fold(0.0f64, |s, v| s.max(v.abs()));
    let sums = (0..n)
        .filter(|&k| vals[k].abs() <= 1e-10 * scale.max(1e-300))
        .map(|k| {
            let w: Vec<f64> = (0..n).map(|i| vecs[i][k]).collect();
            let big = w.iter().fold(0.0f64, |s, v| s.max(v.abs()));
            // (as 1 for its heaviest state, to six digits: a sum conserved exactly, not by 1e-10 a step)
            w.iter().map(|v| (v / big * 1e6).round() / 1e6).collect()
        })
        .collect();
    (sums, mean)
}

/// The left eigenvectors of each pair of states' block of a Jacobian `j` (real eigenvalues): the
/// coordinates w·(x_a, x_b) a linear lag of second order (a ram's position and speed) lets decay to
/// each mode's equilibrium, so bounded by the runs' extremes for all time; (a, b, w_a, w_b), w to six
/// digits, its larger 1.
fn pair_modes(j: &[Vec<f64>]) -> Vec<(usize, usize, f64, f64)> {
    let n = j.len();
    let mut out = vec![];
    for p in 0..n {
        for q in p + 1..n {
            let (a, b, c, d) = (j[p][p], j[p][q], j[q][p], j[q][q]);
            if b == 0.0 && c == 0.0 {
                continue;
            }
            let (tr, det) = (a + d, a * d - b * c);
            let disc = tr * tr - 4.0 * det;
            if !(disc >= 0.0) {
                continue;
            }
            for l in [(tr + disc.sqrt()) / 2.0, (tr - disc.sqrt()) / 2.0] {
                // (w·B = l·w: w = (c, l - a), or (l - d, b) where that one is 0)
                let (w1, w2) = if c.abs() + (l - a).abs() > 1e-12 * (a.abs() + d.abs() + 1.0) { (c, l - a) } else { (l - d, b) };
                let big = w1.abs().max(w2.abs());
                if big == 0.0 || !big.is_finite() {
                    continue;
                }
                let (w1, w2) = (nice(w1 / big), nice(w2 / big));
                if w1 != 0.0 && w2 != 0.0 {
                    out.push((p, q, w1, w2));
                }
            }
        }
    }
    out
}

fn jacobi(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.0; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _sweep in 0..100 {
        let off: f64 = (0..n).flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        if off < 1e-30 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let (c, s) = (1.0 / (t * t + 1.0).sqrt(), t / (t * t + 1.0).sqrt());
                for k in 0..n {
                    let (akp, akq) = (a[k][p], a[k][q]);
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for row in v.iter_mut() {
                    let (vkp, vkq) = (row[p], row[q]);
                    row[p] = c * vkp - s * vkq;
                    row[q] = s * vkp + c * vkq;
                }
            }
        }
    }
    ((0..n).map(|i| a[i][i]).collect(), v)
}

/// The invariants guessed from the runs' instants: each a bound the runs keep, a little beyond the
/// furthest they went (by shares of the range they spanned: the tightest one a step keeps survives).
fn guesses(m: &Model, tape: &Tape, samples: &[&Vec<f64>]) -> Vec<Cand> {
    let xs = boxed(m);
    let bools: Vec<u32> = m.pre.iter().map(|(pv, _)| *pv).filter(|pv| m.vars[*pv as usize].boolean).collect();
    let mut out = vec![];
    // a sum's bound over the samples (those under the guard): ≤ its largest, ≥ its smallest
    let bound = |out: &mut Vec<Cand>, guard: Option<(u32, bool)>, terms: Vec<(u32, f64)>, margins: &[f64]| {
        let vals: Vec<f64> = samples.iter().filter(|x| guard.map_or(true, |(p, v)| (x[p as usize] != 0.0) == v)).map(|x| lin(&terms, x)).collect();
        if vals.is_empty() {
            return;
        }
        // (its extremes and their span to six digits: bounds a step's exact relations meet, 5·2.1 = 10.5,
        // not 10.4999999999 against 10.5000000001)
        let (lo, hi) = vals.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
        let span = nice((hi - lo).max(1e-9 * hi.abs().max(lo.abs()).max(1.0)));
        let (lo, hi) = (nice(lo), nice(hi));
        for &k in margins {
            let neg: Vec<(u32, f64)> = terms.iter().map(|(v, a)| (*v, -a)).collect();
            // (a bound exactly at 0 or at a value the runs sat at: as it is first)
            out.push(Cand::Le { guard, terms: terms.clone(), c: hi + k * span });
            out.push(Cand::Le { guard, terms: neg, c: -(lo - k * span) });
        }
    };
    for &x in &xs {
        bound(&mut out, None, vec![(x, 1.0)], &[0.0, 1e-3, 1e-2, 5e-2]);
    }
    let range = |x: u32| samples.iter().map(|s| s[x as usize]).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    for (i, &a) in xs.iter().enumerate() {
        for &b in &xs[i + 1..] {
            // (two the runs keep equal, two timers' starts: equal, and as much apart as the runs were)
            bound(&mut out, None, vec![(a, 1.0), (b, -1.0)], &[0.0, 1e-3, 1e-2]);
            // (one at most a multiple of the other, both from 0: its largest ratio, a little more; the
            // other's values a tenth of its range and above)
            for (p, q) in [(a, b), (b, a)] {
                let (ql, qh) = range(q);
                let r = nice(samples.iter().filter(|x| x[q as usize] > ql + 0.1 * (qh - ql) && x[q as usize] > 0.0).map(|x| x[p as usize] / x[q as usize]).fold(f64::NEG_INFINITY, f64::max));
                if r.is_finite() && r > 0.0 && ql >= 0.0 && range(p).0 >= 0.0 {
                    for k in [1e-3, 1e-2, 5e-2] {
                        let terms = vec![(p, 1.0), (q, -nice(r * (1.0 + k)))];
                        let c = samples.iter().map(|x| lin(&terms, x)).fold(0.0f64, f64::max);
                        let c = if c < 1e-9 { 0.0 } else { nice(c * (1.0 + 1e-6)) };
                        out.push(Cand::Le { guard: None, terms, c });
                    }
                }
            }
        }
    }
    // the sums each mode keeps (its discrete values as the runs had them): bounded overall and in it
    let mut modes: std::collections::BTreeMap<Vec<bool>, Vec<&Vec<f64>>> = Default::default();
    for x in samples {
        modes.entry(bools.iter().map(|b| x[*b as usize] != 0.0).collect()).or_default().push(x);
    }
    let mut sums: Vec<Vec<f64>> = vec![];
    let mut pairs: Vec<(usize, usize, f64, f64)> = vec![];
    for group in modes.values() {
        let pick: Vec<&Vec<f64>> = group.iter().step_by((group.len() / 24).max(1)).copied().collect();
        let (found, mean) = conserved(m, tape, &pick);
        for w in found {
            if w.iter().filter(|v| **v != 0.0).count() > 1 && !sums.iter().any(|s| s.iter().zip(&w).all(|(a, b)| (a - b).abs() < 1e-6)) {
                sums.push(w);
            }
        }
        for pm in pair_modes(&mean) {
            if !pairs.iter().any(|o| o.0 == pm.0 && o.1 == pm.1 && (o.2 - pm.2).abs() < 1e-6 && (o.3 - pm.3).abs() < 1e-6) {
                pairs.push(pm);
            }
        }
    }
    // (a pair of states' mode coordinates: its extremes over the runs, a little beyond)
    for &(p, q, wp, wq) in &pairs {
        bound(&mut out, None, vec![(m.states[p].0, wp), (m.states[q].0, wq)], &[0.0, 1e-3, 1e-2]);
    }
    for w in &sums {
        let terms: Vec<(u32, f64)> = xs.iter().zip(w).filter(|(_, a)| **a != 0.0).map(|(x, a)| (*x, *a)).collect();
        bound(&mut out, None, terms.clone(), &[0.0, 1e-3, 1e-2, 5e-2]);
        for &b in &bools {
            for v in [true, false] {
                bound(&mut out, Some((b, v)), terms.clone(), &[1e-3]);
            }
        }
    }
    // (timers and counts: a discrete value's distance from the time, and two of them apart, each also
    // under a discrete value: a latch set since a hand has been on 0.5 s, its timer started that long ago)
    let reals: Vec<u32> = m.pre.iter().map(|(pv, _)| *pv).filter(|pv| !m.vars[*pv as usize].boolean).collect();
    let time = m.time;
    for &r in &reals {
        bound(&mut out, None, vec![(r, 1.0), (time, -1.0)], &[0.0, 1e-3]);
        for &b in &bools {
            for v in [true, false] {
                bound(&mut out, Some((b, v)), vec![(r, 1.0), (time, -1.0)], &[0.0]);
            }
        }
    }
    for (i, &r1) in reals.iter().enumerate() {
        for &r2 in &reals[i + 1..] {
            for &b in &bools {
                for v in [true, false] {
                    bound(&mut out, Some((b, v)), vec![(r1, 1.0), (r2, -1.0)], &[0.0]);
                }
            }
        }
    }
    // each state under each discrete value; the discrete values' implications
    for &b in &bools {
        for v in [true, false] {
            for &x in &xs {
                bound(&mut out, Some((b, v)), vec![(x, 1.0)], &[1e-3]);
            }
            for &c in &bools {
                for w in [true, false] {
                    if b != c || v != w {
                        out.push(Cand::Imp { p: (b, v), p2: None, q: (c, w) });
                    }
                }
            }
        }
    }
    out.retain(|c| samples.iter().all(|x| c.holds(x)));
    // two discrete values' implication of a third, where neither alone implies it and the two occur
    // together in a run (a car before the arm and the arm going up: the PLC's latch for it); none of
    // a value the runs never change
    let varying: Vec<u32> = bools.iter().copied().filter(|&b| samples.iter().any(|x| x[b as usize] != 0.0) && samples.iter().any(|x| x[b as usize] == 0.0)).collect();
    let held: std::collections::HashSet<((u32, bool), (u32, bool))> = out.iter().filter_map(|c| if let Cand::Imp { p, p2: None, q } = c { Some((*p, *q)) } else { None }).collect();
    let lits: Vec<(u32, bool)> = varying.iter().flat_map(|&b| [(b, true), (b, false)]).collect();
    let on = |x: &Vec<f64>, (b, v): (u32, bool)| (x[b as usize] != 0.0) == v;
    let mut more = vec![];
    for (i, &p) in lits.iter().enumerate() {
        for &p2 in lits[i + 1..].iter().filter(|p2| p2.0 != p.0) {
            let both: Vec<&Vec<f64>> = samples.iter().copied().filter(|x| on(x, p) && on(x, p2)).collect();
            if both.is_empty() {
                continue;
            }
            for &q in lits.iter().filter(|q| q.0 != p.0 && q.0 != p2.0 && !held.contains(&(p, **q)) && !held.contains(&(p2, **q))) {
                if both.iter().all(|x| on(x, q)) {
                    more.push(Cand::Imp { p, p2: Some(p2), q });
                }
            }
        }
    }
    out.extend(more);
    out
}

/// The induction: the requirements and the invariants guessed for them, base and step.
/// `extra`: invariants beside the guesses, in their words (an LLM's, [`parse_cand`]); those the runs
/// break or that are none left out.
#[allow(clippy::too_many_arguments)]
/// The certificates a proof by induction stands on, computed once for its rounds (a retry, a language
/// model's): the linear loop's, the flow the step takes, a Lyapunov function's where neither linear.
pub struct Certs {
    pub cert: Result<super::lti::Cert, String>,
    pub flowed: Result<Flow, String>,
    pub lyapunov: Option<Result<super::lyap::NlCert, String>>,
    /// each LyapunovFunction block's (its name): its V kept at most its Level by every step, or why not
    pub given: Vec<(String, Result<super::lyap::NlCert, String>)>,
}

/// `given`: the LyapunovFunction blocks, each its name, its V and its Level; `steps`, the runs' length,
/// for the search box their states span.
#[allow(clippy::too_many_arguments)]
pub fn certificates(m: &Model, tape: &Tape, inp: &Inputs, start: &[f64], reqs: &[Req], t0: f64, h: f64, given: &[(String, u32, f64)], steps: usize) -> Certs {
    // (a step that stops at a switch of the derivatives: no certificate of that step yet, Euler's stopped
    // step the induction's)
    if !live_switches(m, tape, inp).is_empty() {
        let why = "the states' derivatives switch within a step: Euler's step stopped at the switch, no certificate of it yet".to_string();
        return Certs { cert: Err(why.clone()), flowed: Err(why.clone()), lyapunov: None, given: given.iter().map(|g| (g.0.clone(), Err(why.clone()))).collect() };
    }
    let outs: Vec<u32> = reqs.iter().filter_map(|r| if let Req::InRange { u, .. } = r { Some(*u) } else { None }).collect();
    let settles: Vec<(u32, u32, u32, f64)> = reqs.iter().filter_map(|r| if let Req::Settles { trigger, u, reference, time, .. } = r { Some((*u, *reference, *trigger, *time)) } else { None }).collect();
    let cert = super::lti::certify(m, tape, inp, start, t0, h, &outs, &settles);
    let nl_settles: Vec<super::lyap::Settle> = reqs.iter().filter_map(|r| if let Req::Settles { u, reference, time, tol, .. } = r { Some((*u, *reference, *time, *tol)) } else { None }).collect();
    // (the flow between the samples, exact where linear in each mode; else Euler's step, said)
    let flowed = flow(m, tape, inp, start, t0, h).or_else(|why| cert.as_ref().map(|c| c.flow.clone()).map_err(|_| why));
    // (none, the loop not linear and the step Euler's: a Lyapunov function about its rest, Euler's step kept
    // within its level; its bounds are Euler's step's, no fact of an exact flow's frames)
    let lyapunov = match (&cert, &flowed) {
        (Err(why), Err(_)) if why != "no states" => {
            super::prove::progress("induction: a Lyapunov function about the rest");
            Some(super::lyap::certify(m, tape, inp, start, t0, h, &outs, &nl_settles))
        }
        _ => None,
    };
    // (a Lyapunov function given: checked by boxes over a search box the runs span, the step Euler's or the
    // flow's where it is exact in one mode)
    let given = if given.is_empty() {
        vec![]
    } else {
        super::prove::progress("induction: the Lyapunov functions given, by boxes");
        let runs = falsify::runs(m, tape, start, inp, t0, h, steps, flowed.as_ref().ok());
        let samples: Vec<&Vec<f64>> = runs.iter().flat_map(|r| r.claimed().iter()).collect();
        given
            .iter()
            .map(|(name, v, level)| {
                let r = match &flowed {
                    Ok(f) if f.gamma.len() > 1 => Err(format!("the plant's flow has {} modes: not by a Lyapunov function's boxes yet", f.gamma.len())),
                    Ok(f) => super::lyap::given(m, tape, inp, start, h, *v, *level, Some(&f.gamma[0].1), &samples, &nl_settles),
                    Err(_) => super::lyap::given(m, tape, inp, start, h, *v, *level, None, &samples, &nl_settles),
                };
                super::prove::progress(&match &r {
                    Ok(c) => format!("induction: {name}'s V kept at most {} by its boxes ({} boxes)", show(c.level), c.boxes),
                    Err(e) => format!("induction: {name}'s V not by its boxes: {e}"),
                });
                (name.clone(), r)
            })
            .collect()
    };
    Certs { cert, flowed, lyapunov, given }
}

/// The comparisons that switch the states' derivatives within a step, but those of constant inputs only
/// (their branch kept through every step).
fn live_switches(m: &Model, tape: &Tape, inp: &Inputs) -> Vec<N> {
    let constant = |n: N| -> bool {
        let mut st = vec![n];
        let mut seen = std::collections::HashSet::new();
        while let Some(n) = st.pop() {
            if !seen.insert(n) {
                continue;
            }
            match m.node(n) {
                Node::Var(v) => {
                    // (pre() of a continuous variable, any value: no constant either)
                    let free = inp.free.contains(&v) || inp.ranges.iter().any(|r| r.0 == v) || inp.constant.iter().any(|r| r.0 == v) || m.free_values.iter().any(|f| f.0 == v);
                    if m.vars[v as usize].kind != Kind::Input || free {
                        return false;
                    }
                }
                Node::Un(_, a) => st.push(a),
                Node::Bin(_, a, b) => st.extend([a, b]),
                Node::Ite(c, a, b) => st.extend([c, a, b]),
                _ => {}
            }
        }
        true
    };
    fabelica_prove::reach::switches(m, tape).into_iter().filter(|r| !constant(*r)).collect()
}

/// `from`: where it starts, each state's and pre value's range (a run's enclosure at its end, `--induct --until`),
/// not the point `start`; `start` then only a point among them, the runs' and the constant inputs'. `high`: by
/// requirement, a Within's Trigger high at the instant before that end in every state of it (no rise at its start).
#[allow(clippy::too_many_arguments)]
pub fn prove(m: &Model, tape: &Tape, start: &[f64], inp: &Inputs, reqs: &[Req], t0: f64, h: f64, steps: usize, extra: &[String], certs: &Certs, from: Option<&[(u32, f64, f64)]>, high: &[bool]) -> Result<Report, String> {
    // (a linear loop's certificate where the dynamics are linear in the region their switches keep from
    // the start: its bounds facts at every sample, of every frame; its region's flow where the flow is not
    // linear everywhere, a controller's output limited)
    // (from a set: none, each stands on the runs from a point)
    let unset: Result<super::lti::Cert, String> = Err("from a run's enclosure: no certificate, each stands on a run from a point".into());
    let (unl, ung) = (None, vec![]);
    let Certs { cert, flowed, lyapunov, given: lyap_given } = certs;
    let (cert, lyapunov, lyap_given) = if from.is_some() { (&unset, &unl, &ung) } else { (cert, lyapunov, lyap_given) };
    // (each state and pre value where it starts: its start's value, or in its range)
    let mut at_from: Vec<Option<(f64, f64)>> = vec![None; m.vars.len()];
    for &(v, lo, hi) in from.unwrap_or(&[]) {
        at_from[v as usize] = Some((lo, hi));
    }
    let starts = |i: usize, z: &Z| -> Bool {
        match (z, at_from[i]) {
            (Z::B(b), Some((lo, hi))) => if lo > 0.5 { b.clone() } else if hi < 0.5 { b.not() } else { Bool::from_bool(true) },
            (Z::R(r), Some((lo, hi))) => Bool::and(&[r.ge(num(lo)), r.le(num(hi))]),
            (Z::B(b), None) => if start[i] != 0.0 { b.clone() } else { b.not() },
            (Z::R(r), None) => r.eq(num(start[i])),
        }
    };
    let held_at_start = |i: usize| matches!(m.vars[i].kind, Kind::State | Kind::Pre);
    // (each certificate's bounds, what a step that stands on them names; a Lyapunov function given and kept:
    // its boxes' bounds facts too)
    #[allow(clippy::type_complexity)]
    let sources: Vec<(String, &Vec<(u32, f64, f64)>)> = match (cert, lyapunov) {
        (Ok(c), _) => Some(("the linear loop's bounds".to_string(), &c.bounds)),
        (_, Some(Ok(l))) => Some((format!("the Lyapunov function's bounds{}", l.taking(m)), &l.bounds)),
        _ => None,
    }
    .into_iter()
    .chain(lyap_given.iter().filter_map(|g| g.1.as_ref().ok().map(|c| (format!("{}'s bounds, V at most {}{}", g.0, short(c.level), c.taking(m)), &c.bounds))))
    .collect();
    let bounds: Vec<(u32, f64, f64)> = sources.iter().flat_map(|s| s.1.iter().copied()).collect();
    // (a rate's input between two frames one step apart: its change at most the rate times the step)
    let rated = |a: &str, b: &str| -> Vec<Bool> {
        inp.rates
            .iter()
            .map(|&(u, r)| {
                let d = Real::sub(&[Real::new_const(format!("u{u}@{b}")), Real::new_const(format!("u{u}@{a}"))]);
                Bool::and(&[d.le(num(r * h)), d.ge(num(-r * h))])
            })
            .collect()
    };
    let bounded_by = |f: &Frame, bs: &[(u32, f64, f64)]| -> Vec<Bool> { bs.iter().filter_map(|&(v, lo, hi)| if let Z::R(r) = &f.vars[v as usize] { Some(Bool::and(&[r.ge(num(lo)), r.le(num(hi))])) } else { None }).collect() };
    let bounded = |f: &Frame| bounded_by(f, &bounds);
    let fl = flowed.as_ref().ok();
    super::prove::progress("induction: runs with the inputs free");
    let runs = falsify::runs(m, tape, start, inp, t0, h, steps, fl);
    // (the runs' values themselves, not a copy)
    let samples: Vec<&Vec<f64>> = runs.iter().flat_map(|r| r.claimed().iter()).collect();
    // (none within the claim, its runs breaking the assumptions at once: z3's start decides whether they can
    // hold there at all)
    if samples.is_empty() && inp.assume.is_empty() {
        return Err("induction: no point run from the start".into());
    }
    // (from a set, a plant at rest after its run: the set's own bounds as the guesses, each state's and real pre value's
    // and a little beyond, each discrete value it decides as it is; not the runs' sums and implications, sitting at one
    // value, thousands z3 would ask after one another)
    let mut cands = match from {
        None => guesses(m, tape, &samples),
        Some(fr) => {
            let mut c = vec![];
            for &(v, lo, hi) in fr {
                if m.vars[v as usize].boolean {
                    if lo > 0.5 || hi < 0.5 {
                        c.push(Cand::Imp { p: (v, hi < 0.5), p2: None, q: (v, lo > 0.5) });
                    }
                    continue;
                }
                let span = (hi - lo).max(1e-9 * hi.abs().max(lo.abs()).max(1.0));
                for k in [0.0, 1e-3, 1e-2] {
                    c.push(Cand::Le { guard: None, terms: vec![(v, 1.0)], c: hi + k * span });
                    c.push(Cand::Le { guard: None, terms: vec![(v, -1.0)], c: -(lo - k * span) });
                }
            }
            c
        }
    };
    let ncands = cands.len();
    let mut fate: Vec<(String, &'static str, Option<usize>)> = vec![];
    for l in extra {
        match parse_cand(m, l) {
            None => fate.push((l.clone(), "unreadable", None)),
            Some(c) if !samples.iter().all(|x| c.holds(x)) => fate.push((l.clone(), "a run breaks it", None)),
            Some(c) => {
                fate.push((l.clone(), "", Some(cands.len())));
                cands.push(c);
            }
        }
    }
    let given = ncands..cands.len();
    cands.extend((0..reqs.len()).filter(|i| !matches!(reqs[*i], Req::Within { .. } | Req::Settles { .. })).map(Cand::Req));
    let mut facts = vec![];
    // (an input as the step has it: free, in its range, or as at the start)
    let input = |i: usize, tag: &str, facts: &mut Vec<Bool>| -> Option<Z> {
        let v = &m.vars[i];
        if v.kind != Kind::Input {
            return None;
        }
        let u = i as u32;
        if inp.free.contains(&u) {
            return Some(Z::B(Bool::new_const(format!("u{i}@{tag}"))));
        }
        // (pre() of a continuous variable: any value)
        if m.free_values.iter().any(|f| f.0 == u) {
            return Some(if v.boolean { Z::B(Bool::new_const(format!("u{i}@{tag}"))) } else { Z::R(Real::new_const(format!("u{i}@{tag}"))) });
        }
        if let Some(&(_, lo, hi)) = inp.ranges.iter().find(|r| r.0 == u) {
            let x = Real::new_const(format!("u{i}@{tag}"));
            facts.push(Bool::and(&[x.ge(num(lo)), x.le(num(hi))]));
            return Some(Z::R(x));
        }
        if let Some(&(_, lo, hi)) = inp.constant.iter().find(|r| r.0 == u) {
            let x = Real::new_const(format!("u{i}"));
            facts.push(Bool::and(&[x.ge(num(lo)), x.le(num(hi))]));
            return Some(Z::R(x));
        }
        Some(if v.boolean { Z::B(Bool::from_bool(start[i] != 0.0)) } else { Z::R(num(start[i])) })
    };
    let is_state: Vec<Option<usize>> = (0..m.vars.len()).map(|i| m.states.iter().position(|(x, _)| *x as usize == i)).collect();
    let pre_of: Vec<Option<u32>> = (0..m.vars.len()).map(|i| m.pre.iter().find(|(pv, _)| *pv as usize == i).map(|p| p.1)).collect();
    // (real arithmetic with products: z3's nonlinear solver; with counts, whole numbers too: its own choice)
    let solver = if m.vars.iter().any(|v| v.integer) { Solver::new() } else { Solver::new_for_logic("QF_NRA").unwrap_or_else(Solver::new) };
    let timeout = |ms: u32| {
        let mut params = Params::new();
        params.set_u32("timeout", ms);
        params
    };
    solver.set_params(&timeout(60_000));
    let tally = std::cell::Cell::new(None);
    let item = |c: &Cand, f: &Frame, time: &Real| -> Bool {
        match c {
            Cand::Le { guard, terms, c } => {
                let s = add_all(&terms.iter().map(|(v, a)| Real::mul(&[num(*a), f.vars[*v as usize].r()])).collect::<Vec<_>>());
                let body = s.le(num(*c));
                match guard {
                    Some((p, v)) => (if *v { f.vars[*p as usize].b() } else { f.vars[*p as usize].b().not() }).implies(body),
                    None => body,
                }
            }
            Cand::Imp { p, p2, q } => {
                let lit = |(x, v): (u32, bool)| if v { f.vars[x as usize].b() } else { f.vars[x as usize].b().not() };
                p2.map_or(lit(*p), |p2| Bool::and(&[lit(*p), lit(p2)])).implies(lit(*q))
            }
            Cand::Req(i) => req_at(&reqs[*i], f, time).unwrap_or(Bool::from_bool(true)),
        }
    };
    // (a node of constant inputs only: its value at the start)
    let fixed = |n: N| -> Option<f64> {
        let mut st = vec![n];
        let mut seen = std::collections::HashSet::new();
        while let Some(x) = st.pop() {
            if !seen.insert(x) {
                continue;
            }
            match m.node(x) {
                Node::Var(v) => {
                    // (pre() of a continuous variable, any value: no constant either)
                    let free = inp.free.contains(&v) || inp.ranges.iter().any(|r| r.0 == v) || inp.constant.iter().any(|r| r.0 == v) || m.free_values.iter().any(|f| f.0 == v);
                    if m.vars[v as usize].kind != Kind::Input || free {
                        return None;
                    }
                }
                Node::Un(_, a) => st.push(a),
                Node::Bin(_, a, b) => st.extend([a, b]),
                Node::Ite(c, a, b) => st.extend([c, a, b]),
                Node::Num(_) | Node::Bool(_) => {}
            }
        }
        Some(point::eval_node(m, n, start))
    };
    let lf = linear_forms(m, &fixed);
    // (a step stopped at a switch of the derivatives, located as the forward proof locates it: each a
    // comparison of a difference linear in the states, the time and the values the step holds)
    let sw = live_switches(m, tape, inp);
    let held: std::collections::HashSet<u32> = m.pre.iter().map(|p| p.1).collect();
    // (a value the step holds, fixed within it at the switch, its assignment left out there: each one the
    // tape solves by its assignment, none a loop's unknown or an equation's that stays; one no equation
    // sets, a requirement's bookkeeping the run keeps, is fixed with nothing against it)
    if !sw.is_empty() {
        let defined: std::collections::HashSet<u32> = m.eqs.iter().filter_map(|e| if let Eqn::Def { var, .. } = e { Some(*var) } else { None }).collect();
        let torn: std::collections::HashSet<u32> = tape.steps.iter().filter_map(|st| if let TStep::Loop(lp) = st { Some(lp.tears.clone()) } else { None }).flatten().collect();
        let solved: std::collections::HashSet<u32> = tape
            .steps
            .iter()
            .flat_map(|st| match st {
                TStep::Assign { var, .. } => vec![*var],
                TStep::Loop(lp) => lp.tears.iter().copied().chain(lp.assigns.iter().map(|a| a.1)).collect(),
            })
            .collect();
        if let Some(v) = held.iter().find(|v| torn.contains(v) || (solved.contains(v) && !defined.contains(v))) {
            let how = if torn.contains(v) { "in a loop of equations" } else { "by an equation, not assigned" };
            return Err(format!("induction: {}, a value a step holds, is solved {how}; a step stopped at a switch is not encoded for it yet", m.vars[*v as usize].name));
        }
    }
    let solved: Vec<(u32, N)> = tape.steps.iter().filter_map(|st| if let TStep::Assign { var, value, .. } = st { Some((*var, *value)) } else { None }).collect();
    // (a value that reads only values the step holds, inputs and unknowns defined by such: fixed within a
    // step, as a drive's target is with its run and its direction held and its speed a constant)
    let steady = |n: N| -> bool {
        // (an unknown's definition: its assignment, or the other side of an equation it stands alone on)
        let mut defs: std::collections::HashMap<u32, N> = solved.iter().copied().collect();
        for e in &m.eqs {
            match e {
                Eqn::Def { var, value } => {
                    defs.insert(*var, *value);
                }
                Eqn::Res { lhs, rhs } => {
                    for (x, y) in [(lhs, rhs), (rhs, lhs)] {
                        if let Node::Var(v) = m.node(*x) {
                            if m.vars[v as usize].kind == Kind::Unknown {
                                defs.entry(v).or_insert(*y);
                            }
                        }
                    }
                }
            }
        }
        // (each unknown once: steady, or not; one reached again while its definition is still being read, a cycle of
        // equations, x = y and y = x, grounds nothing: not steady)
        fn grounded(m: &Model, n: N, defs: &std::collections::HashMap<u32, N>, held: &std::collections::HashSet<u32>, known: &mut std::collections::HashMap<u32, bool>) -> bool {
            let (mut reads, mut seen) = (vec![], vec![false; m.nodes.len()]);
            m.reads(n, &mut reads, &mut seen);
            reads.into_iter().all(|v| match m.vars[v as usize].kind {
                Kind::Input | Kind::Pre => true,
                Kind::Unknown if held.contains(&v) => true,
                Kind::Unknown => match (known.get(&v), defs.get(&v)) {
                    (Some(&k), _) => k,
                    (None, None) => false,
                    (None, Some(&d)) => {
                        known.insert(v, false);
                        let k = grounded(m, d, defs, held, known);
                        known.insert(v, k);
                        k
                    }
                },
                _ => false,
            })
        }
        grounded(m, n, &defs, &held, &mut Default::default())
    };
    // (each switch: its comparison, its sides' nodes, and its difference linear in the states, the time and
    // values the step holds where it is; one that is not, a vessel's port open or shut by a value of its flow
    // loop, read from the instants solved at a leg's ends, as the forward proof's step reads it)
    #[allow(clippy::type_complexity)]
    let mut gforms: Vec<(Bin, Option<(Vec<(N, f64)>, f64)>, N, N)> = vec![];
    let lfh = if sw.is_empty() { vec![] } else { linear_forms_of(m, &fixed, &held, &solved) };
    for &r in &sw {
        let refuse = || {
            let (mut reads, mut seen) = (vec![], vec![false; m.nodes.len()]);
            m.reads(r, &mut reads, &mut seen);
            let names = reads.iter().take(4).map(|v| m.vars[*v as usize].name.clone()).collect::<Vec<_>>().join(", ");
            format!("induction: the states' derivatives switch within a step at {names}, not a comparison of two numbers; a step stopped there is not encoded for induction yet (the forward proof, without --induct, steps to it)")
        };
        let Node::Bin(op, a, b) = m.node(r) else { return Err(refuse()) };
        if !matches!(op, Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge) {
            return Err(refuse());
        }
        let mut terms: Vec<(N, f64)> = vec![];
        let mut linear = true;
        for (sgn, l) in [(1.0, &lfh[a.0 as usize]), (-1.0, &lfh[b.0 as usize])] {
            for (atom, c) in &l.0 {
                linear &= match m.node(*atom) {
                    Node::Var(v) => matches!(m.vars[v as usize].kind, Kind::State | Kind::Time | Kind::Input | Kind::Pre) || held.contains(&v),
                    // (a value of the values the step holds and the inputs only, fixed within it: a drive's
                    // target, its direction and its run held)
                    _ => steady(*atom),
                };
                match terms.iter_mut().find(|t| t.0 == *atom) {
                    Some(t) => t.1 += sgn * c,
                    None => terms.push((*atom, sgn * c)),
                }
            }
        }
        gforms.push((op, linear.then(|| (terms, lfh[a.0 as usize].1 - lfh[b.0 as usize].1)), a, b));
    }
    let mut alive: Vec<bool> = vec![true; cands.len()];
    let mut drop: Vec<Option<Drop>> = (0..cands.len()).map(|_| None).collect();
    let mut rounds = 0;
    // the base: the start (its states and discrete values), its inputs free
    // (from a set: each guess over its ranges, by intervals, the guesses read states and pre values only; the
    // requirements there proven by the run's enclosure, its last instant among its own; z3 not asked, the instant's
    // equations over a set more than it decides in its time)
    if from.is_some() {
        let lit = |(x, v): (u32, bool)| -> Option<bool> { at_from[x as usize].and_then(|(lo, hi)| if lo > 0.5 { Some(v) } else if hi < 0.5 { Some(!v) } else { None }) };
        for (k, c) in cands.iter().enumerate() {
            let holds = match c {
                Cand::Le { guard, terms, c } => {
                    let sup = terms.iter().map(|&(v, a)| at_from[v as usize].map_or(f64::INFINITY, |(lo, hi)| (a * lo).max(a * hi))).sum::<f64>();
                    guard.is_some_and(|g| lit(g) == Some(false)) || sup <= *c
                }
                Cand::Imp { p, p2, q } => lit(*q) == Some(true) || lit(*p) == Some(false) || p2.is_some_and(|p2| lit(p2) == Some(false)),
                Cand::Req(_) => true,
            };
            alive[k] &= holds;
        }
    } else {
        let mut bf = vec![];
        let fixed = |i: usize| -> Option<Z> {
            let v = &m.vars[i];
            match v.kind {
                Kind::State | Kind::Pre => Some(if v.boolean { Z::B(Bool::from_bool(start[i] != 0.0)) } else { Z::R(num(start[i])) }),
                Kind::Time => Some(Z::R(num(t0))),
                _ => None,
            }
        };
        let mut extra = vec![];
        let fb = frame(m, "b", &|i| fixed(i).or_else(|| input(i, "b", &mut vec![])), &mut bf, None, &lf);
        for i in 0..m.vars.len() {
            let _ = input(i, "b", &mut extra);
        }
        // (the assumptions at the start too, and the linear loop's bounds)
        extra.extend(inp.assume.iter().map(|&c| fb.vars[c as usize].b()));
        extra.extend(bounded(&fb));
        let tb = num(t0);
        let items: Vec<Bool> = cands.iter().map(|c| item(c, &fb, &tb)).collect();
        solver.push();
        for f in bf.iter().chain(&extra) {
            solver.assert(f);
        }
        // (the assumptions false at the start: no run to prove for, said rather than proven vacuously)
        if !inp.assume.is_empty() && solver.check() == SatResult::Unsat {
            return Err("induction: the assumptions do not hold at the start: no run they are claimed for".into());
        }
        loop {
            rounds += 1;
            solver.push();
            let open: Vec<usize> = (0..cands.len()).filter(|&k| alive[k]).collect();
            solver.assert(any(&open.iter().map(|&k| items[k].not()).collect::<Vec<_>>()));
            let c = cvc5_start(&solver, 60_000);
            let z = solver.check();
            match cvc5_settle(z, c, &tally) {
                SatResult::Unsat => {
                    solver.pop(1);
                    break;
                }
                // (cvc5's sat, z3 undecided: no values to tell which guess the start breaks)
                SatResult::Sat if z != SatResult::Sat => return Err("induction: z3 gave no answer at the start (timeout); cvc5 finds a guess broken there, without values".into()),
                SatResult::Sat => {
                    let model = solver.get_model().ok_or("induction: z3 gave no model")?;
                    let mut dropped = 0;
                    for &k in &open {
                        if model.eval(&items[k], true).and_then(|b| b.as_bool()) == Some(false) {
                            alive[k] = false;
                            dropped += 1;
                            if matches!(cands[k], Cand::Req(_)) {
                                drop[k] = Some(Drop::Base(values(&model, &fb)));
                            }
                        }
                    }
                    solver.pop(1);
                    if dropped == 0 {
                        return Err("induction: z3's state at the start breaks none of the guesses".into());
                    }
                }
                SatResult::Unknown => return Err("induction: z3 gave no answer at the start (timeout)".into()),
            }
        }
        solver.pop(1);
    }
    // the step: from any instant where the invariants hold to the next
    let (mut relax0, mut relax1) = (vec![], vec![]);
    let f0 = frame(m, "0", &|i| input(i, "0", &mut vec![]), &mut facts, Some(&mut relax0), &lf);
    // (the runs proven for keep the assumptions at every instant, this one and the next)
    facts.extend(inp.assume.iter().map(|&c| f0.vars[c as usize].b()));
    // (the certificates' bounds in this frame and the next, each under a mark of its own)
    let mut cert_facts: Vec<Vec<Bool>> = sources.iter().map(|s| bounded_by(&f0, s.1)).collect();
    for i in 0..m.vars.len() {
        let _ = input(i, "0", &mut facts);
    }
    let hh = num(h);
    let t_0 = f0.vars[m.time as usize].r();
    facts.push(t_0.ge(num(t0)));
    // (a step stopped at a switch, as the forward proof takes it, leg by leg: Euler's end e of the share of
    // the step left; each switch that crosses between the leg's ends at its θ, its difference's share there,
    // linear between them; at the first θ those crossing there on their new sides (two of one surface,
    // door <= 0 and door > 0, together) and those crossed before on theirs, the next leg from there; where the
    // last one crosses a switch too, its end swept)
    // (four legs where the switches are few, a cabin whose door closes, which arrives and whose door opens in one
    // step; three where many make z3's step more than it decides in its time, a batch plant's dozen)
    let legs: usize = if sw.len() <= 6 { 4 } else { 3 };
    let zero = || Real::from_rational(0, 1);
    // (the step's products, θ and a derivative, θ and a switch's change, the shares left, each relaxed over its
    // factors' ranges as the step's other products are: z3's step linear, exact where a factor is at a bound
    // of its range, as a drive's rate is; a number times either, as it is)
    fn prod(x: &Real, y: &Real, sx: Src, sy: Src, relax: &mut Vec<Relax>) -> Real {
        use z3::ast::Ast;
        if x.simplify().as_rational().is_some() || y.simplify().as_rational().is_some() {
            return Real::mul(&[x.clone(), y.clone()]);
        }
        let w = Real::fresh_const("prod");
        relax.push(Relax { n: N(u32::MAX), w: w.clone(), kind: RK::Prod(x.clone(), y.clone(), sx, sy) });
        w
    }
    let var_node: std::collections::HashMap<u32, N> = (0..m.nodes.len() as u32).filter_map(|i| if let Node::Var(v) = m.node(N(i)) { Some((v, N(i))) } else { None }).collect();
    let f_src: Vec<Src> = m.states.iter().map(|(_, d)| var_node.get(d).map_or(Src::Fix(f64::NEG_INFINITY, f64::INFINITY), |n| Src::Node(*n))).collect();
    let nonlinear = gforms.iter().any(|g| g.1.is_none());
    let stopped = |p: &Frame, tag: &str, facts: &mut Vec<Bool>, relax: &mut Vec<Relax>| -> Vec<Real> {
        let n = m.states.len();
        let kn = gforms.len();
        // (a switch's difference at states st and time tm, the values the step holds p's: its linear form; one
        // that is not, from the instant `at` solved there)
        let g = |k: usize, st: &[Real], tm: &Real, at: &[Z]| -> Real {
            let Some((terms, c)) = &gforms[k].1 else {
                let (_, _, a, b) = gforms[k];
                return Real::sub(&[at[a.0 as usize].r(), at[b.0 as usize].r()]);
            };
            let mut t = vec![num(*c)];
            for (atom, a) in terms {
                let val = match m.node(*atom) {
                    Node::Var(v) => match is_state[v as usize] {
                        Some(j) => st[j].clone(),
                        None if v == m.time => tm.clone(),
                        None => p.vars[v as usize].r(),
                    },
                    _ => p.nv[atom.0 as usize].r(),
                };
                t.push(Real::mul(&[num(*a), val]));
            }
            add_all(&t)
        };
        let side = |k: usize, d: &Real| -> Bool {
            match gforms[k].0 {
                Bin::Lt => d.lt(zero()),
                Bin::Le => d.le(zero()),
                Bin::Gt => d.gt(zero()),
                _ => d.ge(zero()),
            }
        };
        // (an instant within the step at states xs, time ts: the values the step holds p's, the switches in
        // `force` on the sides given)
        let instant = |xs: &[Real], ts: &Real, name: String, force: &[(N, Bool)], facts: &mut Vec<Bool>, relax: &mut Vec<Relax>| -> Frame {
            let fixed_s = |i: usize| -> Option<Z> {
                if let Some(j) = is_state[i] {
                    return Some(Z::R(xs[j].clone()));
                }
                if i == m.time as usize {
                    return Some(Z::R(ts.clone()));
                }
                let v = &m.vars[i];
                (v.kind == Kind::Input || v.kind == Kind::Pre || held.contains(&(i as u32))).then(|| p.vars[i].clone())
            };
            frame_with(m, &name, &fixed_s, facts, Some(relax), &lf, force, Some(&held))
        };
        let te = Real::add(&[p.vars[m.time as usize].r(), hh.clone()]);
        let mut x: Vec<Real> = m.states.iter().map(|(s, _)| p.vars[*s as usize].r()).collect();
        let mut f: Vec<Real> = m.states.iter().map(|(_, d)| p.vars[*d as usize].r()).collect();
        let mut at_x: Vec<Z> = p.nv.clone();
        let mut tm = p.vars[m.time as usize].r();
        // (the time from the step's start to the leg's: the legs by their durations, each product a duration and a
        // derivative, exact where the derivative is at a bound of its range, as a drive's rate is)
        let mut tau = num(0.0);
        let mut sides: Vec<Bool> = (0..kn).map(|k| side(k, &g(k, &x, &tm, &at_x))).collect();
        let mut crossed: Vec<Bool> = vec![Bool::from_bool(false); kn];
        let mut ends: Vec<(Bool, Vec<Real>)> = vec![];
        let mut swept: Vec<Real> = vec![];
        for leg in 0..legs {
            let rem = Real::sub(&[hh.clone(), tau.clone()]);
            let e: Vec<Real> = (0..n).map(|j| Real::add(&[x[j].clone(), prod(&rem, &f[j], Src::Fix(0.0, h), f_src[j], relax)])).collect();
            // (the instant at the leg's end, where a switch is read from one)
            let at_e: Vec<Z> = if nonlinear { instant(&e, &te, format!("e{leg}{tag}"), &[], facts, relax).nv } else { vec![] };
            let gk: Vec<Real> = (0..kn).map(|k| g(k, &x, &tm, &at_x)).collect();
            let ge: Vec<Real> = (0..kn).map(|k| g(k, &e, &te, &at_e)).collect();
            let new: Vec<Bool> = (0..kn).map(|k| side(k, &ge[k])).collect();
            // (one whose difference the leg does not change keeps its side: a drive resting at its end stop,
            // on the surface, the switch on the side it was left)
            let cross: Vec<Bool> = (0..kn).map(|k| Bool::and(&[sides[k].xor(&new[k]), gk[k].eq(ge[k].clone()).not()])).collect();
            let none = all(&cross.iter().map(|c| c.not()).collect::<Vec<_>>());
            ends.push((none.clone(), e));
            if leg + 1 == legs {
                // (crossing one in the last leg too: its end within the move the step's derivatives allow
                // over the time left, as the forward proof's sweep)
                swept = (0..n)
                    .map(|j| {
                        let ft = Real::fresh_const("swept");
                        relax.push(Relax { n: N(u32::MAX), w: ft.clone(), kind: RK::In(f_src[j]) });
                        Real::add(&[x[j].clone(), prod(&rem, &ft, Src::Fix(0.0, h), f_src[j], relax)])
                    })
                    .collect();
                break;
            }
            // (each crossing's time into the leg, δk, where its difference meets 0 on the line between the leg's
            // ends; the leg stops at the first, δ)
            let deltas: Vec<Real> = (0..kn).map(|k| Real::new_const(format!("delta{k}.{leg}@{tag}"))).collect();
            let delta = Real::new_const(format!("delta.{leg}@{tag}"));
            facts.push(Bool::and(&[delta.ge(zero()), delta.le(rem.clone())]));
            for k in 0..kn {
                let (_, _, a, b) = gforms[k];
                let meets = match &gforms[k].1 {
                    // (gk + Σ c·δk·f + c_t·δk = 0)
                    Some((terms, _)) => {
                        let mut t = vec![gk[k].clone()];
                        for (atom, c) in terms {
                            if let Node::Var(v) = m.node(*atom) {
                                if let Some(j) = is_state[v as usize] {
                                    t.push(Real::mul(&[num(*c), prod(&deltas[k], &f[j], Src::Fix(0.0, h), f_src[j], relax)]));
                                } else if v == m.time {
                                    t.push(Real::mul(&[num(*c), deltas[k].clone()]));
                                }
                            }
                        }
                        add_all(&t).eq(zero())
                    }
                    // (δk·(gk − ge) = gk·(h − τ): its share of the leg, the difference linear between the ends)
                    None => prod(&deltas[k], &Real::sub(&[gk[k].clone(), ge[k].clone()]), Src::Fix(0.0, h), Src::Change(a, b), relax).eq(prod(&gk[k], &rem, Src::Diff(a, b), Src::Fix(0.0, h), relax)),
                };
                facts.push(cross[k].implies(Bool::and(&[meets, deltas[k].ge(zero()), deltas[k].le(rem.clone()), delta.le(deltas[k].clone())])));
            }
            let first: Vec<Bool> = (0..kn).map(|k| Bool::and(&[cross[k].clone(), deltas[k].eq(delta.clone())])).collect();
            facts.push(none.not().implies(any(&first)));
            let xs: Vec<Real> = (0..n).map(|j| Real::add(&[x[j].clone(), prod(&delta, &f[j], Src::Fix(0.0, h), f_src[j], relax)])).collect();
            let ts = Real::add(&[tm.clone(), delta.clone()]);
            // (on their sides there: those crossing first their new ones, those crossed before as they were
            // left, the rest as they are, one read from an instant as the instant there has it)
            let was: Vec<Bool> = sides.clone();
            let free: Vec<Option<Bool>> = (0..kn).map(|k| gforms[k].1.is_none().then(|| Bool::fresh_const("side"))).collect();
            sides = (0..kn)
                .map(|k| {
                    let rest = match &free[k] {
                        Some(c) => c.clone(),
                        None => side(k, &g(k, &xs, &ts, &[])),
                    };
                    first[k].ite(&new[k], &crossed[k].ite(&was[k], &rest))
                })
                .collect();
            let force: Vec<(N, Bool)> = sw.iter().copied().zip(sides.iter().cloned()).collect();
            // (a switch read from the instant, not crossed here: either side, the instant solved on it; not tied to
            // the side the instant's difference then has, which a port opened or shut by its own flow may have on
            // neither, leaving the state no step at all and every invariant kept from it)
            let fs = instant(&xs, &ts, format!("s{leg}{tag}"), &force, facts, relax);
            crossed = (0..kn).map(|k| Bool::or(&[crossed[k].clone(), first[k].clone()])).collect();
            f = m.states.iter().map(|(_, d)| fs.vars[*d as usize].r()).collect();
            at_x = fs.nv;
            tau = Real::add(&[tau.clone(), delta.clone()]);
            x = xs;
            tm = ts;
        }
        (0..n).map(|j| ends.iter().rev().fold(swept[j].clone(), |acc, (none, e)| none.ite(&e[j], &acc))).collect()
    };
    // (a state after the step from frame p: the flow's x + Γ f(x) in the mode p holds, or Euler's)
    let advance = |p: &Frame, k: usize| -> Real {
        let (x, d) = m.states[k];
        let Some(fl) = fl else {
            return Real::add(&[p.vars[x as usize].r(), Real::mul(&[hh.clone(), p.vars[d as usize].r()])]);
        };
        let branch = |g: &Vec<Vec<f64>>| -> Real {
            let mut t = vec![p.vars[x as usize].r()];
            for (j, (_, dj)) in m.states.iter().enumerate() {
                if g[k][j] != 0.0 {
                    t.push(Real::mul(&[num(g[k][j]), p.vars[*dj as usize].r()]));
                }
            }
            add_all(&t)
        };
        let mut out = branch(&fl.gamma[0].1);
        for (bits, g) in fl.gamma.iter().skip(1) {
            if g[k] != fl.gamma[0].1[k] {
                let cond = all(&fl.modes.iter().zip(bits).map(|(v, b)| if *b { p.vars[*v as usize].b() } else { p.vars[*v as usize].b().not() }).collect::<Vec<_>>());
                out = cond.ite(&branch(g), &out);
            }
        }
        out
    };
    // (no node's range known: the located step's products exact)
    let no_range: Vec<(f64, f64)> = vec![(f64::NEG_INFINITY, f64::INFINITY); m.nodes.len()];
    let mut relax_s1 = vec![];
    let nx1: Option<Vec<Real>> = (!sw.is_empty()).then(|| stopped(&f0, "1", &mut facts, &mut relax_s1));
    let fixed1 = |i: usize| -> Option<Z> {
        if let Some(j) = is_state[i] {
            return Some(Z::R(match &nx1 {
                Some(nx) => nx[j].clone(),
                None => advance(&f0, j),
            }));
        }
        if let Some(src) = pre_of[i] {
            return Some(f0.vars[src as usize].clone());
        }
        if i == m.time as usize {
            return Some(Z::R(Real::add(&[t_0.clone(), hh.clone()])));
        }
        None
    };
    let f1 = frame(m, "1", &|i| fixed1(i).or_else(|| input(i, "1", &mut vec![])), &mut facts, Some(&mut relax1), &lf);
    facts.extend(inp.assume.iter().map(|&c| f1.vars[c as usize].b()));
    for (cf, s) in cert_facts.iter_mut().zip(&sources) {
        cf.extend(bounded_by(&f1, s.1));
    }
    facts.extend(rated("0", "1"));
    for i in 0..m.vars.len() {
        let _ = input(i, "1", &mut facts);
    }
    let t_1 = f1.vars[m.time as usize].r();
    // (the step's start: the run's first instant, or one an instant before it led to: its pre values
    // what that instant's discrete equations gave, its other values any, a pre value of an
    // expression so the expression of theirs: pre(a or b) with pre(a), pre(b))
    {
        let mut pv: Vec<Bool> = vec![];
        let fixedp = |i: usize| -> Option<Z> {
            if i == m.time as usize {
                return Some(Z::R(Real::sub(&[t_0.clone(), hh.clone()])));
            }
            input(i, "p", &mut vec![])
        };
        let vars: Vec<Z> = m
            .vars
            .iter()
            .enumerate()
            .map(|(i, v)| fixedp(i).unwrap_or_else(|| match () {
                _ if v.boolean => Z::B(Bool::new_const(format!("v{i}@p"))),
                _ if v.integer => Z::R(Real::from_int(&z3::ast::Int::new_const(format!("v{i}@p")))),
                _ => Z::R(Real::new_const(format!("v{i}@p"))),
            }))
            .collect();
        for i in 0..m.vars.len() {
            let _ = input(i, "p", &mut pv);
        }
        // (its side conditions, a square root's, left out: fewer facts, no less sound)
        let nv = nodes(m, &vars, &mut vec![], None, &lf, &[]);
        let held: std::collections::HashSet<u32> = m.pre.iter().map(|p| p.1).collect();
        let discrete = |v: u32| m.vars[v as usize].boolean || m.vars[v as usize].integer || held.contains(&v);
        let var_of = |n: N| if let Node::Var(v) = m.node(n) { Some(v) } else { None };
        for e in &m.eqs {
            match *e {
                Eqn::Def { var, value } if discrete(var) => pv.push(match (&vars[var as usize], &nv[value.0 as usize]) {
                    (Z::B(p), q) => p.iff(q.b()),
                    (p, q) => p.r().eq(q.r()),
                }),
                Eqn::Res { lhs, rhs } if var_of(lhs).is_some_and(discrete) || var_of(rhs).is_some_and(discrete) => pv.push(match (&nv[lhs.0 as usize], &nv[rhs.0 as usize]) {
                    (Z::B(p), Z::B(q)) => p.iff(q),
                    (p, q) => p.r().eq(q.r()),
                }),
                _ => {}
            }
        }
        for (pre, src) in &m.pre {
            pv.push(match (&f0.vars[*pre as usize], &vars[*src as usize]) {
                (Z::B(p), q) => p.iff(q.b()),
                (p, q) => p.r().eq(q.r()),
            });
        }
        let mut first = vec![t_0.eq(num(t0))];
        first.extend(m.pre.iter().map(|(p, _)| starts(*p as usize, &f0.vars[*p as usize])));
        first.extend(m.states.iter().map(|(x, _)| starts(*x as usize, &f0.vars[*x as usize])));
        facts.push(Bool::or(&[all(&first), all(&pv)]));
    }
    let at0: Vec<Bool> = cands.iter().map(|c| item(c, &f0, &t_0)).collect();
    let at1: Vec<Bool> = cands.iter().map(|c| item(c, &f1, &t_1)).collect();
    for f in &facts {
        solver.assert(f);
    }
    // (the certificates' bounds each under its mark, the marks true in a scope the core of what a step needs
    // leaves: it may name them)
    let cert_marks: Vec<Bool> = (0..sources.len()).map(|c| Bool::new_const(format!("cert{c}"))).collect();
    for (mk, cf) in cert_marks.iter().zip(&cert_facts) {
        solver.assert(mk.implies(all(cf)));
    }
    solver.push();
    for mk in &cert_marks {
        solver.assert(mk);
    }
    // (all at once: a counterexample drops what it breaks; where z3 cannot tell in time, each on its
    // own, one it cannot tell dropped: each kept by the step from all of them, all of them are)
    // (the box the bounds kept make: each state's and discrete value's tightest, an InRange kept
    // that holds from the start on one of them too)
    let xs = boxed(m);
    let var_node: std::collections::HashMap<u32, usize> = (0..m.nodes.len()).filter_map(|i| if let Node::Var(v) = m.node(N(i as u32)) { Some((v, i)) } else { None }).collect();
    // (an Active bound to true, or an input left at true: always active)
    let always = |a: u32| -> bool {
        if var_node.get(&a).is_some_and(|n| lf[*n].0.is_empty() && lf[*n].1 == 1.0) {
            return true;
        }
        let truth = |n: N| matches!(m.node(n), Node::Bool(true));
        let var = |n: N| matches!(m.node(n), Node::Var(x) if x == a);
        (m.vars[a as usize].kind == Kind::Input && !inp.free.contains(&a) && !m.free_values.iter().any(|f| f.0 == a) && start[a as usize] != 0.0)
            || m.eqs.iter().any(|e| match *e {
                Eqn::Def { var: x, value } => x == a && truth(value),
                Eqn::Res { lhs, rhs } => (var(lhs) && truth(rhs)) || (var(rhs) && truth(lhs)),
            })
    };
    let in_range = |k: usize| -> Option<(u32, f64, f64)> {
        let Cand::Req(i) = cands[k] else { return None };
        let Req::InRange { u, active, min, max, from, .. } = &reqs[i] else { return None };
        if *from > t0 || active.is_some_and(|a| !always(a)) {
            return None;
        }
        match &lf[*var_node.get(u)?] {
            (t, c) if *c == 0.0 && t.len() == 1 && t[0].1 == 1.0 => match m.node(t[0].0) {
                Node::Var(x) => Some((x, *min, *max)),
                _ => None,
            },
            _ => None,
        }
    };
    let bx = |alive: &[bool]| -> Vec<(f64, f64)> {
        xs.iter()
            .map(|x| {
                let mut b = (f64::NEG_INFINITY, f64::INFINITY);
                for (k, (c, a)) in cands.iter().zip(alive).enumerate() {
                    if !*a {
                        continue;
                    }
                    if let Cand::Le { guard: None, terms, c } = c {
                        if let [(v, k)] = terms[..] {
                            if v == *x && k == 1.0 {
                                b.1 = b.1.min(*c);
                            } else if v == *x && k == -1.0 {
                                b.0 = b.0.max(-c);
                            }
                        }
                    }
                    if let Some((v, lo, hi)) = in_range(k).filter(|r| r.0 == *x) {
                        let _ = v;
                        b = (b.0.max(lo), b.1.min(hi));
                    }
                }
                b
            })
            .collect()
    };
    let mut each = false;
    loop {
        rounds += 1;
        let open: Vec<usize> = (0..cands.len()).filter(|&k| alive[k]).collect();
        super::prove::progress(&format!("induction: z3's round {rounds}, {} of {} invariants guessed still kept", open.len(), cands.len()));
        solver.push();
        // (the products' and quotients' envelopes over the box the bounds still kept allow)
        let rr = ranges(m, tape, start, inp, &bx(&alive), t0, h);
        if let Some((r0, r1, _)) = &rr {
            let b = bx(&alive);
            for e in envelopes(m, &relax0, r0, Some(&b)).iter().chain(&envelopes(m, &relax1, r1, None)) {
                solver.assert(e);
            }
        }
        // (the located step's products over the step's box; none found, exact)
        for e in envelopes(m, &relax_s1, rr.as_ref().and_then(|r| r.2.as_deref()).unwrap_or(&no_range), None) {
            solver.assert(&e);
        }
        for &k in &open {
            solver.assert(&at0[k]);
        }
        if !each {
            solver.push();
            solver.assert(any(&open.iter().map(|&k| at1[k].not()).collect::<Vec<_>>()));
            let asked = std::time::Instant::now();
            let res = solver.check();
            let took = asked.elapsed().as_secs_f64();
            super::prove::progress(&format!(
                "induction: z3's round {rounds}: {} ({took:.1} s)",
                match res {
                    SatResult::Unsat => "every one kept",
                    SatResult::Sat => "some broken by a step",
                    SatResult::Unknown => "undecided, each on its own",
                }
            ));
            match res {
                SatResult::Unsat => {
                    solver.pop(2);
                    break;
                }
                SatResult::Sat => {
                    let model = solver.get_model().ok_or("induction: z3 gave no model")?;
                    let mut dropped = 0;
                    for &k in &open {
                        if model.eval(&at1[k], true).and_then(|b| b.as_bool()) == Some(false) {
                            alive[k] = false;
                            dropped += 1;
                            if matches!(cands[k], Cand::Req(_)) {
                                drop[k] = Some(Drop::Step(values(&model, &f0), values(&model, &f1)));
                            }
                        }
                    }
                    solver.pop(2);
                    if dropped == 0 {
                        each = true;
                    }
                    continue;
                }
                // (on to each on its own)
                SatResult::Unknown => solver.pop(1),
            }
        }
        // each on its own, a short time each; one it cannot tell in it dropped, but a requirement or a
        // sum of more than two states (z3's harder questions, the ones that matter) asked again longer
        // (from a set, its own bounds few: every one asked again longer)
        let weighty = |k: usize| from.is_some() || matches!(&cands[k], Cand::Req(_)) || matches!(&cands[k], Cand::Le { terms, .. } if terms.len() > 2);
        let mut dropped = 0;
        for (i, &k) in open.iter().enumerate() {
            if i % 100 == 0 {
                super::prove::progress(&format!("induction: z3's round {rounds}, each on its own: {i} of {}, {dropped} dropped", open.len()));
            }
            let mut res = SatResult::Unknown;
            for ms in if weighty(k) { &[5_000u32, 60_000][..] } else { &[5_000u32][..] } {
                solver.set_params(&timeout(*ms));
                solver.push();
                solver.assert(at1[k].not());
                let c = if *ms > 5_000 { cvc5_start(&solver, *ms) } else { None };
                let z = solver.check();
                res = cvc5_settle(z, c, &tally);
                // (z3's own sat only: after cvc5's its model is no witness)
                if let (SatResult::Sat, SatResult::Sat, Cand::Req(_), Some(model)) = (res, z, &cands[k], solver.get_model()) {
                    drop[k] = Some(Drop::Step(values(&model, &f0), values(&model, &f1)));
                }
                solver.pop(1);
                if res != SatResult::Unknown {
                    break;
                }
            }
            if res != SatResult::Unsat {
                alive[k] = false;
                dropped += 1;
                if res == SatResult::Unknown && matches!(cands[k], Cand::Req(_)) {
                    drop[k] = Some(Drop::Undecided);
                }
            }
        }
        solver.set_params(&timeout(60_000));
        solver.pop(1);
        if dropped == 0 {
            break;
        }
        each = false;
    }
    // (each requirement kept: the invariants its step needs, z3's core of those it was given, the
    // envelopes over the box the invariants make asserted as in the rounds; none: z3 did not tell)
    #[allow(clippy::type_complexity)]
    let needs: Vec<Option<(Vec<usize>, Vec<usize>)>> = {
        super::prove::progress("induction: the invariants each requirement needs");
        let kept: Vec<usize> = (0..cands.len()).filter(|&k| alive[k]).collect();
        solver.pop(1);
        solver.push();
        let b = bx(&alive);
        let rr = ranges(m, tape, start, inp, &b, t0, h);
        if let Some((r0, r1, _)) = &rr {
            for e in envelopes(m, &relax0, r0, Some(&b)).iter().chain(&envelopes(m, &relax1, r1, None)) {
                solver.assert(e);
            }
        }
        for e in envelopes(m, &relax_s1, rr.as_ref().and_then(|r| r.2.as_deref()).unwrap_or(&no_range), None) {
            solver.assert(&e);
        }
        let marks: Vec<Bool> = kept.iter().map(|k| Bool::new_const(format!("need{k}"))).collect();
        for (mk, &k) in marks.iter().zip(&kept) {
            solver.assert(mk.implies(&at0[k]));
        }
        // (some state at all that the invariants kept and the step's facts allow: none, a fault of the step's
        // encoding, which would keep every invariant; refused, said)
        if solver.check_assumptions(&marks.iter().chain(&cert_marks).cloned().collect::<Vec<_>>()) == SatResult::Unsat {
            return Err("induction: the step's facts and the invariants kept allow no state at all (z3): a fault of the step's encoding, nothing proven by it".into());
        }
        let mut p = timeout(5_000);
        p.set_bool("core.minimize", true);
        solver.set_params(&p);
        let out = (0..reqs.len())
            .map(|i| {
                let k = cands.iter().position(|c| matches!(c, Cand::Req(j) if *j == i)).filter(|&k| alive[k])?;
                solver.push();
                solver.assert(at1[k].not());
                let all_marks: Vec<Bool> = marks.iter().chain(&cert_marks).cloned().collect();
                let core = (solver.check_assumptions(&all_marks) == SatResult::Unsat).then(|| solver.get_unsat_core());
                solver.pop(1);
                core.map(|core| (kept.iter().zip(&marks).filter(|(&j, mk)| j != k && core.contains(*mk)).map(|(&j, _)| j).collect(), (0..cert_marks.len()).filter(|&c| core.contains(&cert_marks[c])).collect()))
            })
            .collect();
        solver.set_params(&timeout(60_000));
        solver.pop(1);
        for mk in &cert_marks {
            solver.assert(mk);
        }
        out
    };
    // (an InRange proven where the flow is exact, its U the states' linear sum and values held through a
    // step: between the samples too, where U keeps its margin inside its bounds at the samples, the
    // most the flow strays from the line between two of them; that margin's bound kept by a step with
    // the invariants, and at the start)
    let mut between: Vec<Option<bool>> = vec![None; reqs.len()];
    if let Some(flow) = fl {
        let b = bx(&alive);
        let rr = ranges(m, tape, start, inp, &b, t0, h);
        let var_node1: std::collections::HashMap<u32, usize> = (0..m.nodes.len()).filter_map(|i| if let Node::Var(v) = m.node(N(i as u32)) { Some((v, i)) } else { None }).collect();
        // (each derivative's greatest size over the box the invariants make)
        let big: Option<Vec<f64>> = rr.as_ref().map(|(r0, _, _)| m.states.iter().map(|(_, d)| var_node1.get(d).map_or(f64::INFINITY, |n| r0[*n].0.abs().max(r0[*n].1.abs()))).collect());
        for (i, r) in reqs.iter().enumerate() {
            let Req::InRange { u, min, max, .. } = r else { continue };
            if !cands.iter().zip(&alive).any(|(c, a)| *a && matches!(c, Cand::Req(j) if *j == i)) {
                continue;
            }
            let (Some(&nu), Some(big)) = (var_node1.get(u), &big) else { continue };
            // (an atom held through a step: of inputs, pre values, Booleans, counts, discrete values only,
            // an edge's 1 or 0 too)
            let steady = |n: N| -> bool {
                let mut st = vec![n];
                let mut seen = std::collections::HashSet::new();
                while let Some(x) = st.pop() {
                    if !seen.insert(x) {
                        continue;
                    }
                    match m.node(x) {
                        Node::Var(v) => {
                            let var = &m.vars[v as usize];
                            let ok = matches!(var.kind, Kind::Input | Kind::Pre) || var.boolean || var.integer || m.pre.iter().any(|p| p.1 == v);
                            if !ok {
                                return false;
                            }
                        }
                        Node::Un(_, a) => st.push(a),
                        Node::Bin(_, a, b) => st.extend([a, b]),
                        Node::Ite(c, a, b) => st.extend([c, a, b]),
                        Node::Num(_) | Node::Bool(_) => {}
                    }
                }
                true
            };
            let mut c = vec![0.0; m.states.len()];
            let mut held = true;
            for (a, k) in &lf[nu].0 {
                match m.node(*a) {
                    Node::Var(x) if m.states.iter().any(|(s, _)| *s == x) => c[m.states.iter().position(|(s, _)| *s == x).unwrap()] += k,
                    _ => held &= steady(*a),
                }
            }
            let margin = flow.stray.iter().map(|s| (0..c.len()).map(|j| (0..c.len()).map(|i| c[i].abs() * s[i][j]).sum::<f64>() * big[j]).sum::<f64>()).fold(0.0, f64::max);
            if !held || !margin.is_finite() {
                between[i] = Some(false);
                continue;
            }
            let tight = |f: &Frame| -> Bool {
                let uu = f.vars[*u as usize].r();
                let mut t = vec![];
                if max.abs() < 1e60 {
                    t.push(uu.le(num(max - margin)));
                }
                if min.abs() < 1e60 {
                    t.push(uu.ge(num(min + margin)));
                }
                all(&t)
            };
            // (at the start, by the runs' first instant; and kept by a step)
            // (at the start: a run's first instant; from a set, the set is more than its one point, not claimed)
            let at_start = from.is_none() && samples.first().is_some_and(|s0| s0[*u as usize] <= max - margin && s0[*u as usize] >= min + margin);
            solver.push();
            if let Some((r0, r1, _)) = &rr {
                for e in envelopes(m, &relax0, r0, Some(&b)).iter().chain(&envelopes(m, &relax1, r1, None)) {
                    solver.assert(e);
                }
            }
            // (the located step's products, as in the rounds)
            for e in envelopes(m, &relax_s1, rr.as_ref().and_then(|r| r.2.as_deref()).unwrap_or(&no_range), None) {
                solver.assert(&e);
            }
            for (k, a) in alive.iter().enumerate() {
                if *a {
                    solver.assert(&at0[k]);
                }
            }
            solver.assert(tight(&f0));
            solver.assert(tight(&f1).not());
            between[i] = Some(at_start && solver.check() == SatResult::Unsat);
            solver.pop(1);
        }
    }
    // (the runs' counterexamples first: a Within one of them violates needs no window)
    let cexs = falsify::falsify(m, tape, start, &runs, reqs, t0, h, steps, fl, &inp.assume, &inp.rates.iter().map(|r| r.0).collect::<Vec<_>>(), high);
    // Within, by its window: from any state the invariants allow where its Trigger rises, z3 looks for
    // steps within its Time without its Response, every state on the way one the invariants allow
    // (proven: each state a run reaches is), linked by the step; and from the start for the first steps.
    // Where it finds some, the steps before that state too (`back` of them, from any state the invariants
    // allow), so that a state no steps lead to, a ram fast at its top, is ruled out.
    let b_all = bx(&alive);
    let rr_all = ranges(m, tape, start, inp, &b_all, t0, h);
    let r_all = rr_all.as_ref().map(|r| r.0.clone());
    let rb_all = rr_all.and_then(|r| r.2);
    let kept: Vec<&Cand> = cands.iter().zip(&alive).filter(|(_, a)| **a).map(|(c, _)| c).collect();
    // (frames linked by the step: the first any state the invariants allow from t0 on, or the start)
    // (all the invariants up to frame `full`, after it the bounds the envelopes stand on and the discrete
    // values' implications: fewer facts for z3, no less sound)
    // (an LLM's kept, few, at every frame too)
    let given_kept: Vec<&Cand> = given.clone().filter(|k| alive[*k]).map(|k| &cands[k]).collect();
    let light: Vec<&Cand> = kept
        .iter()
        .copied()
        .filter(|c| matches!(c, Cand::Imp { .. }) || matches!(c, Cand::Le { guard: None, terms, .. } if terms.len() == 1) || given_kept.iter().any(|g| std::ptr::eq(*g, *c)))
        .collect();
    let chain = |len: usize, from_start: bool, tag: &str, facts: &mut Vec<Bool>, full: usize| -> Vec<Frame> {
        let mut fs: Vec<Frame> = vec![];
        for j in 0..len {
            let t = format!("{tag}{j}");
            let mut relax = vec![];
            let f = match fs.last() {
                None => {
                    let fixed = |i: usize| -> Option<Z> {
                        let v = &m.vars[i];
                        match v.kind {
                            Kind::State | Kind::Pre if from_start && from.is_none() => Some(if v.boolean { Z::B(Bool::from_bool(start[i] != 0.0)) } else { Z::R(num(start[i])) }),
                            Kind::Time if from_start => Some(Z::R(num(t0))),
                            _ => input(i, &t, &mut vec![]),
                        }
                    };
                    let f = frame(m, &t, &fixed, facts, Some(&mut relax), &lf);
                    if from_start && from.is_some() {
                        facts.extend((0..m.vars.len()).filter(|&i| held_at_start(i)).map(|i| starts(i, &f.vars[i])));
                    }
                    f
                }
                Some(p) => {
                    let mut relax_s = vec![];
                    let nx = (!sw.is_empty()).then(|| stopped(p, &t, facts, &mut relax_s));
                    facts.extend(envelopes(m, &relax_s, rb_all.as_deref().unwrap_or(&no_range), None));
                    let fixed = |i: usize| -> Option<Z> {
                        if let Some(k) = is_state[i] {
                            return Some(Z::R(match &nx {
                                Some(nx) => nx[k].clone(),
                                None => advance(p, k),
                            }));
                        }
                        if let Some(src) = pre_of[i] {
                            return Some(p.vars[src as usize].clone());
                        }
                        if i == m.time as usize {
                            return Some(Z::R(Real::add(&[p.vars[i].r(), hh.clone()])));
                        }
                        input(i, &t, &mut vec![])
                    };
                    frame(m, &t, &fixed, facts, Some(&mut relax), &lf)
                }
            };
            for i in 0..m.vars.len() {
                let _ = input(i, &t, facts);
            }
            if let Some(r0) = &r_all {
                facts.extend(envelopes(m, &relax, r0, Some(&b_all)));
            }
            let tm = f.vars[m.time as usize].r();
            if j == 0 && !from_start {
                facts.push(tm.ge(num(t0)));
            }
            for c in if j <= full { &kept } else { &light } {
                facts.push(item(c, &f, &tm));
            }
            facts.extend(inp.assume.iter().map(|&c| f.vars[c as usize].b()));
            facts.extend(bounded(&f));
            if j > 0 {
                facts.extend(rated(&format!("{tag}{}", j - 1), &t));
            }
            fs.push(f);
        }
        fs
    };
    let windows: Vec<Option<Win>> = reqs
        .iter()
        .zip(&cexs)
        .enumerate()
        .map(|(ri, (r, cex))| {
            let Req::Within { trigger, response, time, .. } = r else { return None };
            let high_here = high.get(ri).copied().unwrap_or(false);
            if !cex.is_empty() {
                return Some(Win::Undecided);
            }
            // (the samples up to its deadline: a Response first at the one after it is late)
            let n = (time / h + 1e-9).floor() as usize;
            // ponytail: a fixed cap; BatchSequence's 2200 steps ran for hours in z3. A window by intervals if one needs it
            if n > MAX_WINDOW {
                return Some(Win::TooLong(n));
            }
            super::prove::progress(&format!("induction: {}'s window, {n} steps", r.name()));
            let mut out = Win::Undecided;
            // (ponytail: at most 10 steps before; 40 made the query from the start take minutes)
            for back in [1usize, 10] {
                // (k rises, no Response from it through its deadline's sample)
                let late = |fs: &[Frame], k: usize, first: bool| -> Bool {
                    // (from a run's end its Trigger high the instant before: no rise at its first frame, answered in
                    // the run before)
                    if first && high_here {
                        return Bool::from_bool(false);
                    }
                    let mut c = vec![fs[k].vars[*trigger as usize].b()];
                    if !first {
                        c.push(fs[k - 1].vars[*trigger as usize].b().not());
                    }
                    c.extend((k..=k + n).map(|j| fs[j].vars[*response as usize].b().not()));
                    all(&c)
                };
                // (`only`: one rise from the start, its frames as many as its deadline takes: with assumptions a frame
                // past it would ask them of a run beyond the violation, ruling out some that break them later)
                let ask_k = |from_start: bool, only: Option<usize>| -> (SatResult, Option<(Vec<f64>, Vec<Vec<f64>>)>) {
                    // (the steps linear, products enclosed: z3's linear real arithmetic, where no counts)
                    let s = if m.vars.iter().any(|v| v.integer) { Solver::new() } else { Solver::new_for_logic("QF_LRA").unwrap_or_else(Solver::new) };
                    s.set_params(&timeout(120_000));
                    let mut facts = vec![];
                    let fs = chain(only.map_or(back, |k| k) + n + 1, from_start, if from_start { "ws" } else { "wb" }, &mut facts, back);
                    for f in &facts {
                        s.assert(f);
                    }
                    s.push();
                    match only {
                        Some(k) => s.assert(late(&fs, k, k == 0)),
                        None if from_start => s.assert(any(&(0..back).map(|k| late(&fs, k, k == 0)).collect::<Vec<_>>())),
                        None => s.assert(late(&fs, back, false)),
                    }
                    let c = cvc5_start(&s, 120_000);
                    let z = s.check();
                    let res = cvc5_settle(z, c, &tally);
                    // (z3's own sat only: after cvc5's its model is no witness, no values)
                    let model = (res == SatResult::Sat && z == SatResult::Sat).then(|| s.get_model()).flatten().map(|md| {
                        // (the frame it rises at: the first late one)
                        let k = match only {
                            Some(k) => k,
                            None if from_start => (0..back).find(|&k| md.eval(&late(&fs, k, k == 0), true).and_then(|b| b.as_bool()) == Some(true)).unwrap_or(0),
                            None => back,
                        };
                        (values(&md, &fs[k]), (k..=k + n).map(|j| values(&md, &fs[j])).collect())
                    });
                    // (none late: and some run of the chain at all? none, a fault of its encoding: nothing proven by it,
                    // undecided)
                    if res == SatResult::Unsat {
                        s.pop(1);
                        if s.check() == SatResult::Unsat {
                            return (SatResult::Unknown, None);
                        }
                    }
                    (res, model)
                };
                let ask = |from_start: bool| -> (SatResult, Option<(Vec<f64>, Vec<Vec<f64>>)>) {
                    if !from_start || inp.assume.is_empty() {
                        return ask_k(from_start, None);
                    }
                    // (with assumptions: each rise from the start on its own, the first a run breaks it with; one z3
                    // cannot decide ends it, undecided, not each of the others its full time too)
                    // ponytail: a fresh solver for each rise, up to 10 of 120 s; one solver with push/pop if it shows
                    for k in 0..back {
                        match ask_k(true, Some(k)) {
                            (SatResult::Unsat, _) => {}
                            other => return other,
                        }
                    }
                    (SatResult::Unsat, None)
                };
                let (a, wa) = ask(true);
                let (b, wb) = if a == SatResult::Unsat { ask(false) } else { (SatResult::Unknown, None) };
                match (a, b) {
                    (SatResult::Unsat, SatResult::Unsat) => {
                        out = Win::Proven;
                        break;
                    }
                    (SatResult::Sat, _) => {
                        out = wa.map_or(Win::NoValues, |(v, w)| Win::Broken(v, w));
                        break;
                    }
                    (_, SatResult::Sat) => out = wb.map_or(Win::NoValues, |(v, w)| Win::Broken(v, w)),
                    _ => {
                        out = Win::Undecided;
                        break;
                    }
                }
            }
            Some(out)
        })
        .collect();
    let mut windows = windows;
    // (a run that violates one: its counterexample; one proven that a run violates: a defect, said)
    let run_time = steps as f64 * h;
    let verdicts: Vec<Verdict> = reqs
        .iter()
        .zip(cexs)
        .enumerate()
        .map(|(i, (r, cex))| {
            let name = r.name().to_string();
            let k = cands.iter().position(|c| matches!(c, Cand::Req(j) if *j == i));
            let proven = k.is_some_and(|k| alive[k]);
            let quiet = format!("no violation in {} runs of {} s each with the inputs free", runs.len(), short(run_time));
            let who = if tally.get().is_some() { "z3 and cvc5" } else { "z3" };
            if let Some(c) = cex.first() {
                let detail = if proven { format!("{} (a run violates it, the induction proved it: a defect of the proof's)", c.why) } else { c.why.clone() };
                return Verdict { name, proven: false, detail, cex, cti: None, between: None, needs: None };
            }
            // (a LyapunovFunction block whose boxes show its V kept at most its Level: proven so)
            if let Some((_, Ok(g))) = lyap_given.iter().find(|g| g.0 == name) {
                return Verdict { name, proven: true, detail: String::new(), cex: vec![], cti: None, between: None, needs: Some(vec![format!("its boxes: V at most {} kept by every step ({} boxes)", short(g.level), g.boxes)]) };
            }
            let Some(k) = k else {
                return match windows[i].take() {
                    Some(Win::Proven) => Verdict { name, proven: true, detail: String::new(), cex: vec![], cti: None, between: None, needs: None },
                    Some(Win::Broken(v0, w)) => {
                        let cti = explain_window(m, tape, inp, r, &v0, &w, h, &samples, fl);
                        let from = cti.from.iter().map(|(n, v, b)| format!("{n} = {}", if *b { (*v != 0.0).to_string() } else { show(*v) })).collect::<Vec<_>>().join(", ");
                        let unreached = cti.unreached.iter().map(|(n, v, lo, hi)| format!("{n} = {} (the runs: {} to {})", show(*v), show(*lo), show(*hi))).collect::<Vec<_>>().join(", ");
                        let detail = match cti.exact {
                            "keeps" => format!("z3 finds steps from a state the invariants allow, its Trigger rising there, without its Response for its Time, the plant's exact steps from there with the same inputs not: z3's steps enclose its products over the invariants' bounds, too coarsely there ({from}); {quiet}"),
                            _ => format!(
                                "z3 found a state all the invariants found allow where its Trigger rises, and steps from there without its Response for its Time{}: {from}. {}; {quiet}: either it can be reached (a violation no run found) or an invariant that rules it out was not found",
                                if cti.exact == "violates" { " (the plant's exact steps with the same inputs too)" } else { "" },
                                if unreached.is_empty() { "Each of its values one the runs reached, not together".to_string() } else { format!("No run reached {unreached}") }
                            ),
                        };
                        Verdict { name, proven: false, detail, cex: vec![], cti: Some(cti), between: None, needs: None }
                    }
                    Some(Win::NoValues) => Verdict { name, proven: false, detail: format!("cvc5 found steps within its Time from where its Trigger rises that miss its Response, z3 could not decide them in 120 s (cvc5 gives no values); {quiet}"), cex: vec![], cti: None, between: None, needs: None },
                    Some(Win::TooLong(n)) => Verdict { name, proven: false, detail: format!("its window is {n} steps of {} s (its Time over the proof's step), more than the {MAX_WINDOW} the induction unrolls; {quiet}", short(h)), cex: vec![], cti: None, between: None, needs: None },
                    Some(Win::Undecided) => Verdict { name, proven: false, detail: format!("{who} could not decide its window (steps within its Time from where its Trigger rises) in 120 s; {quiet}"), cex: vec![], cti: None, between: None, needs: None },
                    None => {
                        // (a Settles by the linear loop's certificate: U − Reference from its Time on)
                        let j = reqs[..i].iter().filter(|q| matches!(q, Req::Settles { .. })).count();
                        let (tol, time) = if let Req::Settles { tol, time, .. } = r { (*tol, *time) } else { (0.0, 0.0) };
                        let forward = "the forward proof, without --induct, proves it over the experiment's time";
                        match cert.as_ref().map(|c| &c.settled[j]) {
                            Ok(Ok((lo, hi))) if -lo <= tol && *hi <= tol => Verdict { name, proven: true, detail: String::new(), cex: vec![], cti: None, between: None, needs: Some(vec![format!("the linear loop's certificate: U − Reference within {} … {} from {} s on", show(*lo), show(*hi), short(time))]) },
                            Ok(Ok((lo, hi))) => Verdict { name, proven: false, detail: format!("by the linear loop's certificate U − Reference lies between {} and {} from {} s on, not within its Tolerance of {}; {quiet}", show(*lo), show(*hi), short(time), short(tol)), cex: vec![], cti: None, between: None, needs: None },
                            Ok(Err(why)) => Verdict { name, proven: false, detail: format!("a Settles: {why} ({forward}); {quiet}"), cex: vec![], cti: None, between: None, needs: None },
                            Err(why) => {
                                // (by a Lyapunov function's fall: fabelica's own, or one given)
                                let own = lyapunov.as_ref().and_then(|l| l.as_ref().ok());
                                let nl: Vec<(String, &super::lyap::NlCert)> = own
                                    .map(|c| (format!("the Lyapunov function{}", c.taking(m)), c))
                                    .into_iter()
                                    .chain(own.and_then(|c| c.fall.as_deref()).map(|c| (format!("the Lyapunov function fitted to its fall{}", c.taking(m)), c)))
                                    .chain(lyap_given.iter().filter_map(|g| g.1.as_ref().ok().map(|c| (format!("{}'s V{}", g.0, c.taking(m)), c))))
                                    .collect();
                                match nl.iter().find_map(|(who, c)| c.settled.get(j).and_then(|s| s.as_ref().ok()).map(|s| (who, c.level, *s))) {
                                    Some((who, level, (steps, inner))) => Verdict { name, proven: true, detail: String::new(), cex: vec![], cti: None, between: None, needs: Some(vec![format!("{who}: V falls from {} to {} within {steps} steps ({} s), its set holding U − Reference within ±{}", short(level), short(inner), short(steps as f64 * h), short(tol))]) },
                                    None => {
                                        let nl_why: String = nl.iter().filter_map(|(who, c)| c.settled.get(j).and_then(|s| s.as_ref().err()).map(|e| format!("; by {who}: {e}"))).collect();
                                        Verdict { name, proven: false, detail: format!("a Settles: not proven by induction without a linear loop's certificate ({why}{nl_why}; {forward}); {quiet}"), cex: vec![], cti: None, between: None, needs: None }
                                    }
                                }
                            }
                        }
                    }
                };
            };
            if proven {
                return Verdict { name, proven: true, detail: String::new(), cex: vec![], cti: None, between: None, needs: None };
            }
            match drop[k].take() {
                Some(Drop::Step(v0, v1)) => {
                    let cti = explain(m, tape, inp, r, &v0, &v1, h, &samples);
                    let from = cti.from.iter().map(|(n, v, b)| format!("{n} = {}", if *b { (*v != 0.0).to_string() } else { show(*v) })).collect::<Vec<_>>().join(", ");
                    let unreached = cti.unreached.iter().map(|(n, v, lo, hi)| format!("{n} = {} (the runs: {} to {})", show(*v), show(*lo), show(*hi))).collect::<Vec<_>>().join(", ");
                    let detail = match cti.exact {
                        "keeps" => format!("z3's step breaks it from a state the invariants allow, the plant's exact step from there keeps it: z3's step encloses its products and functions over the invariants' bounds, too coarsely there ({from}); {quiet}"),
                        _ => format!(
                            "z3 found a state all the invariants found allow from which one step breaks it{}: {from}. {}; {quiet}: either it can be reached (a violation no run found) or an invariant that rules it out was not found",
                            if cti.exact == "violates" { " (the plant's exact step too)" } else { "" },
                            if unreached.is_empty() { "Each of its values one the runs reached, not together".to_string() } else { format!("No run reached {unreached}") }
                        ),
                    };
                    Verdict { name, proven: false, detail, cex: vec![], cti: Some(cti), between: None, needs: None }
                }
                Some(Drop::Base(v)) => {
                    // (z3's inputs at the start: a run with them, watched)
                    // (every input z3 chose, a constant's too)
                    let changes: Vec<falsify::Change> = inp.free.iter().chain(inp.ranges.iter().map(|r| &r.0)).chain(inp.constant.iter().map(|r| &r.0)).map(|&u| falsify::Change { k: 0, u, v: v[u as usize] }).filter(|c| c.v.is_finite()).collect();
                    let mut w = Watch::new(r);
                    match falsify::simulate(m, tape, start, &changes, t0, h, 1, 1, Some(&mut w), fl).1 {
                        Some((_, at, why)) => Verdict { name, proven: false, detail: why.clone(), cex: vec![Cex { changes, at, why }], cti: None, between: None, needs: None },
                        None => Verdict { name, proven: false, detail: format!("z3 finds it broken at the start with some inputs, a run with them not; {quiet}"), cex: vec![], cti: None, between: None, needs: None },
                    }
                }
                Some(Drop::Undecided) => Verdict { name, proven: false, detail: format!("{who} could not decide in 65 s whether one step keeps it; {quiet}"), cex: vec![], cti: None, between: None, needs: None },
                None => Verdict { name, proven: false, detail: format!("not kept by a step from the invariants found; {quiet}"), cex: vec![], cti: None, between: None, needs: None },
            }
        })
        .collect();
    // (as read: the tightest of each bound, none of the translation's own variables, $cond…)
    let inner = |v: u32| m.vars[v as usize].name.contains('$');
    let readable = |c: &Cand| match c {
        Cand::Le { guard, terms, .. } => !terms.iter().any(|(v, _)| inner(*v)) && !guard.is_some_and(|(g, _)| inner(g)),
        Cand::Imp { p, p2, q } => !inner(p.0) && !inner(q.0) && !p2.is_some_and(|p2| inner(p2.0)),
        Cand::Req(_) => true,
    };
    let shown: Vec<&Cand> = cands
        .iter()
        .zip(&alive)
        .filter(|(c, a)| **a && !matches!(c, Cand::Req(_)) && readable(c))
        .map(|(c, _)| c)
        .collect();
    // (one a tighter one implies left out: the same sum bound tighter, or without a guard; x - r·y ≤ c
    // where x - y ≤ c and y ≥ 0 are, r > 1)
    let tighter = |guard: &Option<(u32, bool)>, terms: &[(u32, f64)], k: f64| {
        let same = |t: &[(u32, f64)]| t.len() == terms.len() && t.iter().all(|x| terms.contains(x));
        shown.iter().any(|o| matches!(o, Cand::Le { guard: g, terms: t, c: ko } if (g == guard || g.is_none()) && same(t) && (*ko < k || (*ko == k && g.is_none() && guard.is_some()))))
    };
    let invariants = shown
        .iter()
        .filter(|c| match c {
            Cand::Le { guard, terms, c: k } => {
                let ratio = match terms[..] {
                    [(p, 1.0), (q, r)] if r < -1.0 => tighter(&None, &[(p, 1.0), (q, -1.0)], k + 1e-9) && tighter(&None, &[(q, -1.0)], 1e-9),
                    _ => false,
                };
                !tighter(guard, terms, *k) && !ratio
            }
            _ => true,
        })
        .map(|c| c.text(m))
        .fold(vec![], |mut out: Vec<String>, t| {
            if !out.contains(&t) {
                out.push(t);
            }
            out
        });
    let mut verdicts = verdicts;
    // (a LyapunovFunction block its boxes did not show kept: why, beside the induction's own detail)
    for v in verdicts.iter_mut().filter(|v| !v.proven) {
        if let Some((_, Err(why))) = lyap_given.iter().find(|g| g.0 == v.name) {
            v.detail = format!("{}; by its boxes not: {why}", v.detail);
        }
    }
    for ((v, b), need) in verdicts.iter_mut().zip(&between).zip(&needs) {
        if v.proven {
            v.between = *b;
            // (the translation's own values, $cond…, left out; one proven without a core, a Settles by the
            // linear loop's certificate, a Lyapunov function given by its boxes, keeps what it says)
            // (a certificate's bounds it stands on named, an InRange's U among them within its Min and Max said)
            if let (Some((ks, cs)), false) = (need, lyap_given.iter().any(|g| g.0 == v.name && g.1.is_ok())) {
                let u = reqs.iter().find_map(|q| match q {
                    Req::InRange { name, u, min, max, .. } if *name == v.name => Some((*u, *min, *max)),
                    _ => None,
                });
                let cert = |c: usize| -> String {
                    let (who, bs) = &sources[c];
                    match u.and_then(|(u, min, max)| bs.iter().find(|b| b.0 == u && b.1 >= min && b.2 <= max)) {
                        Some(&(u, lo, hi)) => format!("{who}: {} within {} … {}", m.vars[u as usize].name, show(lo), show(hi)),
                        None => format!("{who}, facts of every step"),
                    }
                };
                v.needs = Some(
                    ks.iter()
                        .filter(|&&k| readable(&cands[k]))
                        .map(|&k| match cands[k] {
                            Cand::Req(j) => format!("requirement {}", reqs[j].name()),
                            _ => cands[k].text(m),
                        })
                        .chain(cs.iter().map(|&c| cert(c)))
                        .collect(),
                );
            }
        }
    }
    let extra_kept = fate.iter().filter_map(|(l, _, k)| k.filter(|k| alive[*k]).map(|k| (l.clone(), cands[k].modelica(m)))).collect();
    let extra_fate = fate.into_iter().map(|(l, f, k)| (l, k.map_or(f, |k| if alive[k] { "kept" } else { "not kept by a step" }))).collect();
    let names = m
        .states
        .iter()
        .map(|(x, _)| (m.vars[*x as usize].name.clone(), "state"))
        .chain(m.pre.iter().filter(|(p, _)| !m.vars[*p as usize].name.contains('$')).map(|(p, _)| {
            let v = &m.vars[*p as usize];
            (v.name.clone(), if v.boolean { "discrete Boolean, its value at the step before" } else if v.integer { "count, its value at the step before" } else { "discrete value (a time recorded), at the step before" })
        }))
        .chain([("time".to_string(), "the time")])
        .collect();
    let breaking: Vec<f64> = runs.iter().filter_map(|r| r.cut).map(|k| t0 + k as f64 * h).collect();
    let assume_broken = (!inp.assume.is_empty()).then(|| (breaking.len(), breaking.iter().cloned().fold(f64::NEG_INFINITY, f64::max)));
    Ok(Report { verdicts, invariants, candidates: ncands, samples: samples.len(), rounds, runs: runs.len(), run_time, extra_kept, extra_fate, names, flow: flowed.as_ref().map(|f| f.gamma.len()).map_err(|e| e.clone()), linear: cert.as_ref().map(|c| (c.horizon, c.q, c.bounds.iter().map(|b| (m.vars[b.0 as usize].name.clone(), b.1, b.2)).collect(), c.region.clone())).map_err(|e| e.clone()), lyapunov: lyapunov.as_ref().map(|l| l.as_ref().map(|c| (c.level, c.boxes, c.bounds.iter().map(|b| (m.vars[b.0 as usize].name.clone(), b.1, b.2)).collect())).map_err(|e| e.clone())), cvc5: tally.get(), assume_broken })
}

/// A value as it is read: six significant digits, a Boolean's 0 or 1 as it is.
pub(super) fn show(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{}", nice(v));
    if s.len() > 12 { format!("{:.6e}", v) } else { s }
}

/// z3's counterexample to the step from `v0` (its next instant's `v1`), made readable: the states,
/// the discrete values and the inputs it starts from, the requirement's values after the step; the
/// plant's exact step from there (each instant solved as a run solves it); its values no run reached.
fn explain(m: &Model, tape: &Tape, inp: &Inputs, r: &Req, v0: &[f64], v1: &[f64], h: f64, samples: &[&Vec<f64>]) -> Cti {
    let name = |v: u32| m.vars[v as usize].name.clone();
    let mut from: Vec<(u32, String)> = m.states.iter().map(|(x, _)| (*x, name(*x))).collect();
    from.extend(m.pre.iter().filter(|(_, src)| !name(*src).contains('$')).map(|(pv, src)| (*pv, name(*src))));
    from.extend(inp.free.iter().chain(inp.ranges.iter().map(|r| &r.0)).chain(inp.constant.iter().map(|r| &r.0)).map(|u| (*u, name(*u))));
    let reads: Vec<u32> = match r {
        Req::Always { cond, active, .. } => [Some(*cond), *active].into_iter().flatten().collect(),
        Req::InRange { u, active, .. } => [Some(*u), *active].into_iter().flatten().collect(),
        _ => vec![],
    };
    let next = reads.iter().map(|v| (name(*v), v1[*v as usize])).collect();
    // (the plant's step: the given values of the first instant z3's, its unknowns solved; the next's
    // states by Euler, its inputs z3's)
    let exact = (|| {
        let mut x = v0.to_vec();
        point::solve(m, tape, &mut x).ok()?;
        let mut y = x.clone();
        let sw = fabelica_prove::reach::switches_of(m, tape);
        if sw.is_empty() {
            for (s, d) in &m.states {
                y[*s as usize] = x[*s as usize] + h * x[*d as usize];
            }
        } else {
            let nx = fabelica_prove::reach::step_point(m, tape, &sw, &x, x[m.time as usize], h)?;
            for ((s, _), v) in m.states.iter().zip(nx) {
                y[*s as usize] = v;
            }
        }
        for (pv, src) in &m.pre {
            y[*pv as usize] = x[*src as usize];
        }
        y[m.time as usize] = x[m.time as usize] + h;
        for u in inp.free.iter().chain(inp.ranges.iter().map(|r| &r.0)) {
            y[*u as usize] = v1[*u as usize];
        }
        point::solve(m, tape, &mut y).ok()?;
        Some(Watch::new(r).see(y[m.time as usize], &y).is_some())
    })();
    let unreached = from
        .iter()
        .filter_map(|(v, n)| {
            let (lo, hi) = samples.iter().map(|s| s[*v as usize]).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
            let x = v0[*v as usize];
            let tol = 1e-6 * (hi - lo).abs().max(x.abs()).max(1e-9);
            (x < lo - tol || x > hi + tol).then(|| (n.clone(), x, lo, hi))
        })
        .collect();
    Cti {
        from: from.into_iter().map(|(v, n)| (n, v0[v as usize], m.vars[v as usize].boolean)).collect(),
        next,
        exact: match exact {
            Some(true) => "violates",
            Some(false) => "keeps",
            None => "unsolved",
        },
        unreached,
    }
}

/// z3's window of a Within made readable: the state its Trigger rises at (`v0`), its frames (`w`, their
/// inputs the steps'); the plant's exact steps from there with those inputs, its monitor watching; its
/// values no run reached.
#[allow(clippy::too_many_arguments)]
fn explain_window(m: &Model, tape: &Tape, inp: &Inputs, r: &Req, v0: &[f64], w: &[Vec<f64>], h: f64, samples: &[&Vec<f64>], fl: Option<&Flow>) -> Cti {
    let mut cti = explain(m, tape, inp, r, v0, v0, h, samples);
    let changes: Vec<falsify::Change> = w
        .iter()
        .enumerate()
        .flat_map(|(k, f)| inp.free.iter().chain(inp.ranges.iter().map(|r| &r.0)).filter(|u| f[**u as usize].is_finite()).map(move |&u| falsify::Change { k, u, v: f[u as usize] }))
        .collect();
    let mut watch = Watch::new(r);
    let (vals, broken) = falsify::simulate(m, tape, v0, &changes, v0[m.time as usize], h, w.len(), 1, Some(&mut watch), fl);
    cti.exact = match (broken, vals.len()) {
        (Some(_), _) => "violates",
        (None, n) if n == w.len() => "keeps",
        _ => "unsolved",
    };
    if let Req::Within { trigger, response, .. } = r {
        cti.next = vec![(m.vars[*trigger as usize].name.clone(), v0[*trigger as usize]), (m.vars[*response as usize].name.clone(), w.last().map_or(f64::NAN, |f| f[*response as usize]))];
    }
    cti
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cvc5's answer taken where z3 has none, z3's where it has one (a stand-in answering unsat).
    #[test]
    fn cvc5_decides_where_z3_does_not() {
        let tally = std::cell::Cell::new(None);
        let child = || std::process::Command::new("sh").args(["-c", "echo unsat"]).stdout(std::process::Stdio::piped()).spawn().ok();
        assert!(cvc5_settle(SatResult::Unknown, child(), &tally) == SatResult::Unsat);
        assert!(cvc5_settle(SatResult::Sat, child(), &tally) == SatResult::Sat);
        assert!(cvc5_settle(SatResult::Unknown, None, &tally) == SatResult::Unknown);
        assert_eq!(tally.get(), Some((2, 1)));
    }
}
