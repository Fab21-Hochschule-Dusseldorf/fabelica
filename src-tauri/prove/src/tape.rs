//! The program's blocks as tapes of nodes (a node's id is greater than its operands'): what a block
//! evaluates once, and in a loop what it evaluates again for each guess of its torn unknowns.

use crate::causal::{Program, Step};
use crate::model::{Bin, Model, Node, Un, N};

pub trait Arith: Clone {
    fn konst(x: f64) -> Self;
    fn boolean(b: bool) -> Self;
    fn un(o: Un, a: &Self) -> Self;
    fn bin(o: Bin, a: &Self, b: &Self) -> Self;
    fn ite(c: &Self, a: &Self, b: &Self) -> Self;
    /// Whether [`Arith::named`] does anything (affine forms): the point arithmetic skips its lookup
    const NAMES: bool = false;
    /// A value a function's body assigns (affine forms: its grown error a symbol of its own)
    fn named(self) -> Self {
        self
    }
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub nodes: Vec<N>,
}

#[derive(Clone, Debug)]
pub enum TStep {
    Assign { seg: Seg, var: u32, value: N },
    Loop(TLoop),
}

#[derive(Clone, Debug)]
pub struct TLoop {
    /// evaluated once, before the loop
    pub before: Seg,
    pub tears: Vec<u32>,
    pub modes: Vec<u32>,
    /// in order: (its nodes, the unknown, its value)
    pub assigns: Vec<(Seg, u32, N)>,
    pub residuals: (Seg, Vec<N>),
    /// the modes' definitions: (nodes, mode, definition)
    pub checks: (Seg, Vec<(u32, N)>),
}

pub struct Tape {
    pub steps: Vec<TStep>,
}

fn cone(m: &Model, roots: &[N], done: &[bool], out: &mut Vec<N>, mark: &mut [bool]) {
    let mut stack: Vec<N> = roots.to_vec();
    while let Some(n) = stack.pop() {
        let i = n.0 as usize;
        if done[i] || mark[i] {
            continue;
        }
        mark[i] = true;
        out.push(n);
        match m.node(n) {
            Node::Un(_, a) => stack.push(a),
            Node::Bin(_, a, b) => stack.extend([a, b]),
            Node::Ite(c, a, b) => stack.extend([c, a, b]),
            _ => {}
        }
    }
}

pub fn tape(m: &Model, p: &Program) -> Tape {
    let nn = m.nodes.len();
    let mut done = vec![false; nn];
    let mut steps = vec![];
    for s in &p.steps {
        match s {
            Step::Assign(var, value) => {
                let mut nodes = vec![];
                let mut mark = vec![false; nn];
                cone(m, &[*value], &done, &mut nodes, &mut mark);
                nodes.sort();
                for n in &nodes {
                    done[n.0 as usize] = true;
                }
                // the variable's own node, read by later blocks, is set when it is assigned
                steps.push(TStep::Assign { seg: Seg { nodes }, var: *var, value: *value });
            }
            Step::Loop(lp) => {
                let mut lvars: Vec<u32> = lp.tears.clone();
                lvars.extend(lp.modes.iter().map(|x| x.0));
                lvars.extend(lp.assigns.iter().map(|x| x.0));
                let roots: Vec<N> = lp.assigns.iter().map(|a| a.1).chain(lp.residuals.iter().copied()).chain(lp.modes.iter().map(|x| x.1)).collect();
                let mut all = vec![];
                let mut mark = vec![false; nn];
                cone(m, &roots, &done, &mut all, &mut mark);
                all.sort();
                // which of them read the loop's own unknowns
                let mut dep = vec![false; nn];
                for &n in &all {
                    dep[n.0 as usize] = match m.node(n) {
                        Node::Var(v) => lvars.contains(&v),
                        Node::Un(_, a) => dep[a.0 as usize],
                        Node::Bin(_, a, b) => dep[a.0 as usize] || dep[b.0 as usize],
                        Node::Ite(c, a, b) => dep[c.0 as usize] || dep[a.0 as usize] || dep[b.0 as usize],
                        _ => false,
                    };
                }
                let before: Vec<N> = all.iter().copied().filter(|n| !dep[n.0 as usize]).collect();
                for n in &before {
                    done[n.0 as usize] = true;
                }
                let mut inloop = vec![false; nn];
                let seg_of = |roots: &[N], done: &[bool], inloop: &mut Vec<bool>| -> Seg {
                    let mut nodes = vec![];
                    let mut mark = vec![false; nn];
                    cone(m, roots, done, &mut nodes, &mut mark);
                    nodes.retain(|n| !inloop[n.0 as usize]);
                    nodes.sort();
                    for n in &nodes {
                        inloop[n.0 as usize] = true;
                    }
                    Seg { nodes }
                };
                // a torn or guessed unknown's node is read before anything assigns it
                let mut first: Vec<N> = vec![];
                for &v in lp.tears.iter().chain(lp.modes.iter().map(|x| &x.0)) {
                    if let Some(n) = all.iter().find(|n| m.node(**n) == Node::Var(v)) {
                        first.push(*n);
                    }
                }
                let mut assigns = vec![];
                let head = seg_of(&first, &done, &mut inloop);
                let mut pending = head.nodes.clone();
                for (v, x) in &lp.assigns {
                    let mut seg = seg_of(&[*x], &done, &mut inloop);
                    if !pending.is_empty() {
                        let mut nodes = std::mem::take(&mut pending);
                        nodes.extend(seg.nodes);
                        nodes.sort();
                        seg.nodes = nodes;
                    }
                    assigns.push((seg, *v, *x));
                    // the assigned unknown's node: evaluated with the next segment that reads it
                    if let Some(n) = all.iter().find(|n| m.node(**n) == Node::Var(*v)) {
                        inloop[n.0 as usize] = false;
                    }
                }
                let mut res = seg_of(&lp.residuals, &done, &mut inloop);
                if !pending.is_empty() {
                    res.nodes.extend(std::mem::take(&mut pending));
                    res.nodes.sort();
                }
                let roots: Vec<N> = lp.modes.iter().map(|x| x.1).collect();
                let chk = seg_of(&roots, &done, &mut inloop);
                for n in all.iter() {
                    done[n.0 as usize] = true;
                }
                steps.push(TStep::Loop(TLoop {
                    before: Seg { nodes: before },
                    tears: lp.tears.clone(),
                    modes: lp.modes.iter().map(|x| x.0).collect(),
                    assigns,
                    residuals: (res, lp.residuals.clone()),
                    checks: (chk, lp.modes.clone()),
                }));
            }
        }
    }
    Tape { steps }
}

/// Evaluates a segment's nodes into `nv`, reading variables from `vals`.
pub fn run<T: Arith>(m: &Model, seg: &Seg, nv: &mut [T], vals: &[T]) {
    run_forced(m, seg, nv, vals, &[])
}

/// As [`run`], the comparisons in `force` taken as given (a crossing's new side, within a step).
pub fn run_forced<T: Arith>(m: &Model, seg: &Seg, nv: &mut [T], vals: &[T], force: &[(N, bool)]) {
    for &n in &seg.nodes {
        if let Some(f) = force.iter().find(|f| f.0 == n) {
            nv[n.0 as usize] = T::boolean(f.1);
            continue;
        }
        let v = match m.node(n) {
            Node::Num(x) => T::konst(x),
            Node::Bool(b) => T::boolean(b),
            Node::Var(x) => vals[x as usize].clone(),
            Node::Un(o, a) => T::un(o, &nv[a.0 as usize]),
            Node::Bin(o, a, b) => T::bin(o, &nv[a.0 as usize], &nv[b.0 as usize]),
            Node::Ite(c, a, b) => T::ite(&nv[c.0 as usize], &nv[a.0 as usize], &nv[b.0 as usize]),
        };
        nv[n.0 as usize] = if T::NAMES && m.named.contains(&n) { v.named() } else { v };
    }
}
