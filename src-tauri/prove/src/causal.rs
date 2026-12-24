//! An instant's equations in the order they are solved: a matching of equations to unknowns, its blocks
//! (strongly connected), each solved explicitly where its unknown occurs once on an invertible path, a
//! loop otherwise: torn into real unknowns it iterates on (as many residuals) and discrete ones it guesses
//! and checks against their definition (an event iteration's).

use crate::model::{Bin, Eqn, Kind, Model, Node, Un, N};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Loop {
    pub tears: Vec<u32>,
    /// (discrete unknown, its definition): guessed, then checked
    pub modes: Vec<(u32, N)>,
    pub assigns: Vec<(u32, N)>,
    /// each = 0
    pub residuals: Vec<N>,
}

#[derive(Clone, Debug)]
pub enum Step {
    Assign(u32, N),
    Loop(Loop),
}

pub struct Program {
    pub steps: Vec<Step>,
}

/// How a variable can be isolated from an equation: 2 by sums and constant factors, 1 by any factor, 0 not.
fn isolable(m: &Model, root: N, v: u32, memo: &mut HashMap<N, (u32, u8)>) -> (u32, u8) {
    if let Some(r) = memo.get(&root) {
        return *r;
    }
    let konst = |n: N| matches!(m.node(n), Node::Num(_));
    let r = match m.node(root) {
        Node::Var(x) if x == v => (1, 2),
        Node::Var(_) | Node::Num(_) | Node::Bool(_) => (0, 2),
        Node::Un(o, a) => {
            let (c, q) = isolable(m, a, v, memo);
            (c, if c == 0 { 2 } else if o == Un::Neg { q } else { 0 })
        }
        Node::Bin(o, a, b) => {
            let (ca, qa) = isolable(m, a, v, memo);
            let (cb, qb) = isolable(m, b, v, memo);
            let c = ca.saturating_add(cb);
            let q = if c == 0 {
                2
            } else if c > 1 {
                0
            } else {
                let (q, other) = if ca == 1 { (qa, b) } else { (qb, a) };
                match o {
                    Bin::Add | Bin::Sub => q,
                    Bin::Mul => q.min(if konst(other) { 2 } else { 1 }),
                    // a / b for a: times b; for b: a over the value
                    Bin::Div if ca == 1 => q.min(if konst(other) { 2 } else { 1 }),
                    Bin::Div => q.min(1),
                    _ => 0,
                }
            };
            (c, q)
        }
        Node::Ite(c, a, b) => {
            let n = isolable(m, c, v, memo).0 + isolable(m, a, v, memo).0 + isolable(m, b, v, memo).0;
            (n, if n == 0 { 2 } else { 0 })
        }
    };
    memo.insert(root, r);
    r
}

fn quality(m: &Model, lhs: N, rhs: N, v: u32) -> u8 {
    let mut memo = HashMap::new();
    let (cl, ql) = isolable(m, lhs, v, &mut memo);
    let (cr, qr) = isolable(m, rhs, v, &mut memo);
    match (cl, cr) {
        (1, 0) => ql,
        (0, 1) => qr,
        _ => 0,
    }
}

/// v from lhs = rhs, where it occurs once on an invertible path.
fn isolate(m: &mut Model, lhs: N, rhs: N, v: u32) -> Option<N> {
    let mut memo = HashMap::new();
    let (mut node, mut target) = if isolable(m, lhs, v, &mut memo).0 == 1 { (lhs, rhs) } else { (rhs, lhs) };
    loop {
        match m.node(node) {
            Node::Var(x) if x == v => return Some(target),
            Node::Un(Un::Neg, a) => {
                target = m.un(Un::Neg, target);
                node = a;
            }
            Node::Bin(o, a, b) => {
                let in_a = isolable(m, a, v, &mut memo).0 == 1;
                (node, target) = match (o, in_a) {
                    (Bin::Add, true) => (a, m.bin(Bin::Sub, target, b)),
                    (Bin::Add, false) => (b, m.bin(Bin::Sub, target, a)),
                    (Bin::Sub, true) => (a, m.bin(Bin::Add, target, b)),
                    (Bin::Sub, false) => (b, m.bin(Bin::Sub, a, target)),
                    (Bin::Mul, true) => (a, m.bin(Bin::Div, target, b)),
                    (Bin::Mul, false) => (b, m.bin(Bin::Div, target, a)),
                    (Bin::Div, true) => (a, m.bin(Bin::Mul, target, b)),
                    (Bin::Div, false) => (b, m.bin(Bin::Div, a, target)),
                    _ => return None,
                };
            }
            _ => return None,
        }
    }
}

pub fn program(m: &mut Model) -> Result<Program, String> {
    // equations as (reads, kind); a Boolean equation lhs = rhs is a definition
    let mut eqs: Vec<Eqn> = m.eqs.clone();
    for e in eqs.iter_mut() {
        if let Eqn::Res { lhs, rhs } = *e {
            for (a, b) in [(lhs, rhs), (rhs, lhs)] {
                if let Node::Var(v) = m.node(a) {
                    if m.vars[v as usize].boolean && m.vars[v as usize].kind == Kind::Unknown {
                        *e = Eqn::Def { var: v, value: b };
                        break;
                    }
                }
            }
        }
    }
    let nn = m.nodes.len();
    let unknown = |m: &Model, v: u32| m.vars[v as usize].kind == Kind::Unknown;
    let mut reads: Vec<Vec<u32>> = vec![];
    for e in &eqs {
        let mut out = vec![];
        let mut seen = vec![false; nn];
        match *e {
            Eqn::Res { lhs, rhs } => {
                m.reads(lhs, &mut out, &mut seen);
                m.reads(rhs, &mut out, &mut seen);
            }
            Eqn::Def { value, .. } => m.reads(value, &mut out, &mut seen),
        }
        out.retain(|&v| unknown(m, v));
        out.sort();
        out.dedup();
        reads.push(out);
    }
    // the unknowns: every one an equation reads or defines
    let mut unk: Vec<u32> = reads.iter().flatten().copied().collect();
    for e in &eqs {
        if let Eqn::Def { var, .. } = e {
            unk.push(*var);
        }
    }
    unk.sort();
    unk.dedup();
    let mut var_eq: HashMap<u32, usize> = HashMap::new();
    let mut eq_var: Vec<Option<u32>> = vec![None; eqs.len()];
    for (i, e) in eqs.iter().enumerate() {
        if let Eqn::Def { var, .. } = e {
            if var_eq.insert(*var, i).is_some() {
                return Err(format!("{} is defined twice", m.vars[*var as usize].name));
            }
            eq_var[i] = Some(*var);
        }
    }
    // candidates of each residual equation, the best isolable first
    let mut cand: Vec<Vec<u32>> = vec![vec![]; eqs.len()];
    for (i, e) in eqs.iter().enumerate() {
        if let Eqn::Res { lhs, rhs } = *e {
            let mut c: Vec<(u8, u32)> = reads[i].iter().filter(|v| !var_eq.contains_key(v) || eq_var[i].is_some()).map(|&v| (quality(m, lhs, rhs, v), v)).collect();
            c.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            cand[i] = c.into_iter().map(|x| x.1).collect();
        }
    }
    fn augment(i: usize, cand: &[Vec<u32>], var_eq: &mut HashMap<u32, usize>, eq_var: &mut [Option<u32>], seen: &mut HashSet<u32>, fixed: &HashSet<u32>) -> bool {
        for &v in &cand[i] {
            if fixed.contains(&v) || !seen.insert(v) {
                continue;
            }
            let free = match var_eq.get(&v) {
                None => true,
                Some(&j) => augment(j, cand, var_eq, eq_var, seen, fixed),
            };
            if free {
                var_eq.insert(v, i);
                eq_var[i] = Some(v);
                return true;
            }
        }
        false
    }
    let fixed: HashSet<u32> = var_eq.keys().copied().collect();
    // first by isolable candidates only, then by any
    for i in 0..eqs.len() {
        if eq_var[i].is_none() {
            let mut seen = HashSet::new();
            if !augment(i, &cand, &mut var_eq, &mut eq_var, &mut seen, &fixed) {
                return Err(format!("too many equations: no unknown left for equation {i} ({})", describe(m, &eqs[i])));
            }
        }
    }
    let unmatched: Vec<&str> = unk.iter().filter(|v| !var_eq.contains_key(v)).map(|v| m.vars[*v as usize].name.as_str()).collect();
    if !unmatched.is_empty() {
        return Err(format!("unknowns without an equation: {}", unmatched.join(", ")));
    }
    // blocks: Tarjan's strongly connected components, an equation's dependencies first
    let n = eqs.len();
    let succ: Vec<Vec<usize>> = (0..n).map(|i| reads[i].iter().filter_map(|v| var_eq.get(v).copied()).filter(|&j| j != i).collect()).collect();
    let blocks = tarjan(&succ);
    let mut steps = vec![];
    for b in blocks {
        if b.len() == 1 {
            let i = b[0];
            let v = eq_var[i].unwrap();
            match eqs[i] {
                Eqn::Def { var, value } => {
                    steps.push(Step::Assign(var, value));
                    continue;
                }
                Eqn::Res { lhs, rhs } => {
                    if quality(m, lhs, rhs, v) > 0 {
                        if let Some(x) = isolate(m, lhs, rhs, v) {
                            steps.push(Step::Assign(v, x));
                            continue;
                        }
                    }
                }
            }
        }
        steps.push(Step::Loop(tear(m, &eqs, &reads, &b, &eq_var)?));
    }
    Ok(Program { steps })
}

fn describe(m: &Model, e: &Eqn) -> String {
    let mut out = vec![];
    let mut seen = vec![false; m.nodes.len()];
    match *e {
        Eqn::Res { lhs, rhs } => {
            m.reads(lhs, &mut out, &mut seen);
            m.reads(rhs, &mut out, &mut seen);
        }
        Eqn::Def { value, .. } => m.reads(value, &mut out, &mut seen),
    }
    out.iter().take(6).map(|v| m.vars[*v as usize].name.clone()).collect::<Vec<_>>().join(", ")
}

fn tear(m: &mut Model, eqs: &[Eqn], reads: &[Vec<u32>], block: &[usize], eq_var: &[Option<u32>]) -> Result<Loop, String> {
    let vars: HashSet<u32> = block.iter().map(|&i| eq_var[i].unwrap()).collect();
    let mut known: HashSet<u32> = HashSet::new();
    let mut lp = Loop { tears: vec![], modes: vec![], assigns: vec![], residuals: vec![] };
    let mut rest: Vec<usize> = vec![];
    for &i in block {
        match eqs[i] {
            Eqn::Def { var, value } => {
                lp.modes.push((var, value));
                known.insert(var);
            }
            Eqn::Res { .. } => rest.push(i),
        }
    }
    loop {
        let mut progress = false;
        let mut k = 0;
        while k < rest.len() {
            let i = rest[k];
            let Eqn::Res { lhs, rhs } = eqs[i] else { unreachable!() };
            let open: Vec<u32> = reads[i].iter().copied().filter(|v| vars.contains(v) && !known.contains(v)).collect();
            if open.is_empty() {
                let r = m.bin(Bin::Sub, lhs, rhs);
                lp.residuals.push(r);
                rest.remove(k);
                progress = true;
                continue;
            }
            if open.len() == 1 && quality(m, lhs, rhs, open[0]) > 0 {
                if let Some(x) = isolate(m, lhs, rhs, open[0]) {
                    lp.assigns.push((open[0], x));
                    known.insert(open[0]);
                    rest.remove(k);
                    progress = true;
                    continue;
                }
            }
            k += 1;
        }
        if rest.is_empty() {
            break;
        }
        if !progress {
            // tear the unknown the remaining equations read most often
            let mut count: HashMap<u32, usize> = HashMap::new();
            for &i in &rest {
                for v in &reads[i] {
                    if vars.contains(v) && !known.contains(v) {
                        *count.entry(*v).or_default() += 1;
                    }
                }
            }
            let Some((&t, _)) = count.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))) else {
                return Err("a loop without unknowns".into());
            };
            if m.vars[t as usize].boolean {
                return Err(format!("{}: a Boolean in a loop of equations, not yet", m.vars[t as usize].name));
            }
            lp.tears.push(t);
            known.insert(t);
        }
    }
    if lp.residuals.len() != lp.tears.len() {
        return Err(format!("a loop with {} residuals for {} torn unknowns", lp.residuals.len(), lp.tears.len()));
    }
    Ok(lp)
}

fn tarjan(succ: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let n = succ.len();
    let (mut index, mut low, mut on) = (vec![usize::MAX; n], vec![0; n], vec![false; n]);
    let (mut stack, mut out, mut next) = (vec![], vec![], 0);
    for s in 0..n {
        if index[s] != usize::MAX {
            continue;
        }
        let mut call: Vec<(usize, usize)> = vec![(s, 0)];
        index[s] = next;
        low[s] = next;
        next += 1;
        stack.push(s);
        on[s] = true;
        while let Some(&mut (v, ref mut k)) = call.last_mut() {
            if *k < succ[v].len() {
                let w = succ[v][*k];
                *k += 1;
                if index[w] == usize::MAX {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on[w] = true;
                    call.push((w, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(u, _)) = call.last() {
                    low[u] = low[u].min(low[v]);
                }
                if low[v] == index[v] {
                    let mut comp = vec![];
                    loop {
                        let w = stack.pop().unwrap();
                        on[w] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    out.push(comp);
                }
            }
        }
    }
    out
}
