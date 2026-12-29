//! rumoca's DAE, in the form its templates read (`dae_template_json`), as the scalar equations of one
//! instant of the sampled run: parameters folded, functions inlined, arrays and structured families
//! scalarized. A when-equation fires at the instant its condition is true and was false at the one before.

use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct N(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Un {
    Neg,
    Not,
    Abs,
    Sign,
    Sqrt,
    Exp,
    Log,
    Log10,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Floor,
    Ceil,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Min,
    Max,
    Atan2,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Node {
    Num(f64),
    Bool(bool),
    Var(u32),
    Un(Un, N),
    Bin(Bin, N, N),
    Ite(N, N, N),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Num(u64),
    Bool(bool),
    Var(u32),
    Un(Un, N),
    Bin(Bin, N, N),
    Ite(N, N, N),
}

/// What a scalar is at an instant: solved there (algebraic, derivative, discrete), or given to it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Unknown,
    State,
    Pre,
    Input,
    Time,
}

#[derive(Clone, Debug)]
pub struct Var {
    pub name: String,
    pub kind: Kind,
    pub boolean: bool,
    /// an Integer's (a count): whole numbers only
    pub integer: bool,
}

#[derive(Clone, Debug)]
pub enum Eqn {
    /// lhs = rhs
    Res { lhs: N, rhs: N },
    /// var := value
    Def { var: u32, value: N },
}

#[derive(Default)]
pub struct Model {
    pub nodes: Vec<Node>,
    keys: HashMap<Key, N>,
    pub vars: Vec<Var>,
    by_name: HashMap<(String, Kind), u32>,
    pub eqs: Vec<Eqn>,
    /// (state, its derivative)
    pub states: Vec<(u32, u32)>,
    /// (pre value, the unknown it is the previous value of)
    pub pre: Vec<(u32, u32)>,
    pub time: u32,
    /// Every scalar parameter's value, by name
    pub params: HashMap<String, f64>,
    /// The comparisons conditions read (relations): where a set's states lie relative to them
    pub relations: Vec<N>,
    /// The comparisons that make no events: under noEvent or smooth, in a function's body
    pub smooth: std::collections::HashSet<N>,
    /// The values a function's body assigns: an error of theirs that has grown becomes a symbol of its own
    /// (affine arithmetic's error term, read twice in an iteration, the coordinate descent of a linear
    /// MPC's plan, doubles at each pass where it does not cancel as a symbol does)
    pub named: std::collections::HashSet<N>,
    /// Each periodic clock's (`sample(phase, period)`) tick, a Boolean unknown, its period and its phase
    pub clocks: Vec<(u32, f64, f64)>,
    /// pre() of a continuous variable, its value just before an instant, which a step from sample to
    /// sample cannot say: any value (an input of its own, unbounded), and the variable it is of
    pub free_values: Vec<(u32, u32)>,
    walked: std::collections::HashSet<N>,
}

impl Model {
    fn mk(&mut self, n: Node) -> N {
        let k = match n {
            Node::Num(x) => Key::Num(if x == 0.0 { 0 } else { x.to_bits() }),
            Node::Bool(b) => Key::Bool(b),
            Node::Var(v) => Key::Var(v),
            Node::Un(o, a) => Key::Un(o, a),
            Node::Bin(o, a, b) => Key::Bin(o, a, b),
            Node::Ite(c, a, b) => Key::Ite(c, a, b),
        };
        if let Some(&id) = self.keys.get(&k) {
            return id;
        }
        let id = N(self.nodes.len() as u32);
        self.nodes.push(n);
        self.keys.insert(k, id);
        id
    }
    pub fn num(&mut self, x: f64) -> N {
        self.mk(Node::Num(x))
    }
    pub fn boolean(&mut self, b: bool) -> N {
        self.mk(Node::Bool(b))
    }
    pub fn node(&self, n: N) -> Node {
        self.nodes[n.0 as usize]
    }
    fn c(&self, n: N) -> Option<f64> {
        match self.node(n) {
            Node::Num(x) => Some(x),
            Node::Bool(b) => Some(b as u8 as f64),
            _ => None,
        }
    }
    fn b(&self, n: N) -> Option<bool> {
        match self.node(n) {
            Node::Bool(b) => Some(b),
            Node::Num(x) => Some(x != 0.0),
            _ => None,
        }
    }
    pub fn var(&mut self, name: &str, kind: Kind, boolean: bool) -> u32 {
        if let Some(&v) = self.by_name.get(&(name.to_string(), kind)) {
            return v;
        }
        let v = self.vars.len() as u32;
        self.vars.push(Var { name: name.to_string(), kind, boolean, integer: false });
        self.by_name.insert((name.to_string(), kind), v);
        v
    }
    /// The comparisons under these nodes: no events
    fn mark_smooth(&mut self, roots: Vec<N>) {
        let mut st = roots;
        while let Some(n) = st.pop() {
            if !self.walked.insert(n) {
                continue;
            }
            match self.node(n) {
                Node::Bin(o, a, b) => {
                    if matches!(o, Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge) {
                        self.smooth.insert(n);
                    }
                    st.extend([a, b]);
                }
                Node::Un(_, a) => st.push(a),
                Node::Ite(c, a, b) => st.extend([c, a, b]),
                _ => {}
            }
        }
    }

    /// The clocks read at a run's samples, h apart from t0, as the proof steps: none at the start, its
    /// tick there already in the run's start values; one that ticks at each sample true from its phase on
    /// (no floor of the time for a solver); one whose instants are not all samples refused, a step would
    /// miss them.
    pub fn clocks_at(&mut self, t0: f64, h: f64) -> Result<(), String> {
        for (var, period, phase) in self.clocks.clone() {
            let whole = |x: f64| (x / h - (x / h).round()).abs() < 1e-6;
            if !whole(period) || !whole(phase - t0) {
                return Err(format!("sample({phase}, {period}): its instants are not all at the run's samples, {h} s apart from {t0} s; the proof steps from sample to sample: an Interval that divides its period and its start"));
            }
            let t = self.v(self.time);
            let lo = self.num(if phase > t0 + h / 2.0 { phase - h / 2.0 } else { t0 + h / 2.0 });
            let mut value = self.bin(Bin::Ge, t, lo);
            if (period / h).round() != 1.0 {
                // (its instants a whole number of periods after its phase)
                let (ph, pe) = (self.num(phase), self.num(period));
                let d = self.bin(Bin::Sub, t, ph);
                let q = self.bin(Bin::Div, d, pe);
                let half = self.num(0.5);
                let qh = self.bin(Bin::Add, q, half);
                let whole = self.un(Un::Floor, qh);
                let off = self.bin(Bin::Sub, q, whole);
                let off = self.un(Un::Abs, off);
                let eps = self.num(1e-6);
                let near = self.bin(Bin::Le, off, eps);
                value = self.bin(Bin::And, value, near);
            }
            for e in self.eqs.iter_mut() {
                if let Eqn::Def { var: v, value: x } = e {
                    if *v == var {
                        *x = value;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn find(&self, name: &str, kind: Kind) -> Option<u32> {
        self.by_name.get(&(name.to_string(), kind)).copied()
    }
    pub fn v(&mut self, var: u32) -> N {
        self.mk(Node::Var(var))
    }
    pub fn un(&mut self, o: Un, a: N) -> N {
        if let Some(x) = self.c(a) {
            let r = match o {
                Un::Neg => -x,
                Un::Not => return self.boolean(x == 0.0),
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
            };
            return self.num(r);
        }
        match (o, self.node(a)) {
            (Un::Neg, Node::Un(Un::Neg, x)) | (Un::Not, Node::Un(Un::Not, x)) => x,
            _ => self.mk(Node::Un(o, a)),
        }
    }
    pub fn bin(&mut self, o: Bin, a: N, b: N) -> N {
        use Bin::*;
        if let (Some(x), Some(y)) = (self.c(a), self.c(b)) {
            let r = match o {
                Add => x + y,
                Sub => x - y,
                Mul => x * y,
                Div => x / y,
                Pow => x.powf(y),
                Min => x.min(y),
                Max => x.max(y),
                Atan2 => x.atan2(y),
                Lt => return self.boolean(x < y),
                Le => return self.boolean(x <= y),
                Gt => return self.boolean(x > y),
                Ge => return self.boolean(x >= y),
                Eq => return self.boolean(x == y),
                Ne => return self.boolean(x != y),
                And => return self.boolean(x != 0.0 && y != 0.0),
                Or => return self.boolean(x != 0.0 || y != 0.0),
            };
            return self.num(r);
        }
        let (ca, cb) = (self.c(a), self.c(b));
        match o {
            And => match (self.b(a), self.b(b)) {
                (Some(false), _) | (_, Some(false)) => return self.boolean(false),
                (Some(true), _) => return b,
                (_, Some(true)) => return a,
                _ => {}
            },
            Or => match (self.b(a), self.b(b)) {
                (Some(true), _) | (_, Some(true)) => return self.boolean(true),
                (Some(false), _) => return b,
                (_, Some(false)) => return a,
                _ => {}
            },
            Add if ca == Some(0.0) => return b,
            Add | Sub if cb == Some(0.0) => return a,
            Sub if ca == Some(0.0) => return self.un(Un::Neg, b),
            Mul if ca == Some(0.0) || cb == Some(0.0) => return self.num(0.0),
            Mul if ca == Some(1.0) => return b,
            Mul | Div if cb == Some(1.0) => return a,
            Pow if cb == Some(1.0) => return a,
            Pow if cb == Some(0.0) => return self.num(1.0),
            _ => {}
        }
        self.mk(Node::Bin(o, a, b))
    }
    pub fn ite(&mut self, c: N, a: N, b: N) -> N {
        match self.b(c) {
            Some(true) => return a,
            Some(false) => return b,
            None if a == b => return a,
            None => {}
        }
        // if x > y then x else y: a maximum (a limiter's branches), so enclosed as one
        if let Node::Bin(op @ (Bin::Gt | Bin::Ge | Bin::Lt | Bin::Le), x, y) = self.node(c) {
            let greater = matches!(op, Bin::Gt | Bin::Ge);
            if (a, b) == (x, y) {
                return self.bin(if greater { Bin::Max } else { Bin::Min }, x, y);
            }
            if (a, b) == (y, x) {
                return self.bin(if greater { Bin::Min } else { Bin::Max }, x, y);
            }
        }
        self.mk(Node::Ite(c, a, b))
    }
    /// The variables a node reads.
    pub fn reads(&self, n: N, out: &mut Vec<u32>, seen: &mut Vec<bool>) {
        let mut stack = vec![n];
        while let Some(n) = stack.pop() {
            if std::mem::replace(&mut seen[n.0 as usize], true) {
                continue;
            }
            match self.node(n) {
                Node::Var(v) => out.push(v),
                Node::Un(_, a) => stack.push(a),
                Node::Bin(_, a, b) => stack.extend([a, b]),
                Node::Ite(c, a, b) => stack.extend([c, a, b]),
                _ => {}
            }
        }
    }
}

#[derive(Clone, Debug)]
enum V {
    S(N),
    A(Vec<V>),
    R(Vec<V>),
    Str,
}

impl V {
    fn flat(&self, out: &mut Vec<N>) {
        match self {
            V::S(n) => out.push(*n),
            V::A(xs) | V::R(xs) => xs.iter().for_each(|x| x.flat(out)),
            V::Str => {}
        }
    }
    fn flatv(&self) -> Vec<N> {
        let mut v = vec![];
        self.flat(&mut v);
        v
    }
    fn s(&self) -> Result<N, String> {
        match self {
            V::S(n) => Ok(*n),
            _ => Err("an array or record where a scalar is read".into()),
        }
    }
    fn items(&self) -> Result<&Vec<V>, String> {
        match self {
            V::A(xs) => Ok(xs),
            _ => Err("a scalar where an array is read".into()),
        }
    }
}

#[derive(Clone, Default)]
struct Env {
    binders: HashMap<(i64, i64), i64>,
    params: Vec<V>,
    defs: HashMap<i64, V>,
    vt: Option<usize>,
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(-1)
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(|a| a.as_slice()).unwrap_or(&[])
}

/// Monitors the run keeps for a requirement's verdict, and the run's text's copies of what they read
/// (`req__…`): not part of the plant or its controller.
fn monitor(name: &str) -> bool {
    name.starts_with("req__") || [".ReqState", ".ReqFalseAt", ".ReqTriggerAt", ".ReqResponseAt", ".ReqLateAt", ".ReqAnsweredAt", ".ReqTestedAt"].iter().any(|s| name.ends_with(s))
}

struct Tr<'a> {
    ex: &'a [Value],
    vars: &'a [Value],
    funcs: &'a [Value],
    domains: &'a [Value],
    clocks: &'a [Value],
    conds: &'a [Value],
    rels: &'a [Value],
    m: Model,
    pcache: HashMap<usize, V>,
    cond_var: HashMap<i64, (u32, u32)>,
    depth: usize,
    overrides: &'a HashMap<String, f64>,
}

pub fn build(ctx: &Value) -> Result<Model, String> {
    build_with(ctx, &HashMap::new())
}

/// The model with some scalar parameters given other values (a fault: a switch's limit out of reach).
pub fn build_with(ctx: &Value, overrides: &HashMap<String, f64>) -> Result<Model, String> {
    let sy = &ctx["systems"];
    let mut t = Tr {
        ex: arr(&ctx["expressions"]),
        vars: arr(&ctx["variables"]),
        funcs: arr(&ctx["functions"]),
        domains: arr(&ctx["domains"]),
        clocks: arr(&sy["clocks"]["clocks"]),
        conds: arr(&sy["conditions"]["conditions"]),
        rels: arr(&sy["conditions"]["relations"]),
        m: Model::default(),
        pcache: HashMap::new(),
        cond_var: HashMap::new(),
        depth: 0,
        overrides,
    };
    t.m.time = t.m.var("time", Kind::Time, false);
    let env = Env::default();
    for ow in arr(&sy["continuous"]["owners"]) {
        if ow["kind"] == "residual" {
            let ps = t.pairs(int(&ow["residual"]) as usize, &env, None)?;
            t.push_res(ps);
        } else {
            let did = int(&ow["domain"]) as usize;
            for body in arr(&ow["bodies"]) {
                for tup in t.tuples(did)? {
                    let mut e2 = env.clone();
                    for (i, v) in tup.iter().enumerate() {
                        e2.binders.insert((did as i64, i as i64), *v);
                    }
                    let ps = t.pairs(int(body) as usize, &e2, Some(&tup))?;
                    t.push_res(ps);
                }
            }
        }
    }
    for ow in arr(&sy["discrete_values"]["owners"]) {
        let tg = arr(&ow["targets"]);
        if tg.len() != 1 || !tg[0]["scalar_selection"].is_null() {
            return Err(format!("a discrete equation with {} targets or a selected element: not yet", tg.len()));
        }
        let vid = int(&tg[0]["variable"]) as usize;
        let name = t.vars[vid]["name"].as_str().unwrap_or("").to_string();
        if monitor(&name) {
            continue;
        }
        let now = t.var_value(vid, Kind::Unknown)?.flatv();
        let branches = arr(&ow["branches"]);
        let held: Vec<N> = if branches.iter().any(|b| b["activation"]["kind"] == "when") {
            t.var_value(vid, Kind::Pre)?.flatv()
        } else {
            vec![]
        };
        let mut val: Option<Vec<N>> = if held.is_empty() { None } else { Some(held) };
        for br in branches.iter().rev() {
            let ve = int(&arr(&br["values"])[0]["expression"]) as usize;
            let bd = &t.ex[ve]["binder_domain"];
            let v = if !bd.is_null() && arr(&t.ex[ve]["value_type"]["dimensions"]).is_empty() && now.len() > 1 {
                let did = int(bd) as usize;
                let mut out = vec![];
                for tup in t.tuples(did)? {
                    let mut e2 = env.clone();
                    for (i, x) in tup.iter().enumerate() {
                        e2.binders.insert((did as i64, i as i64), *x);
                    }
                    out.push(t.tr(ve, &e2)?.s()?);
                }
                out
            } else {
                t.tr(ve, &env)?.flatv()
            };
            let a = &br["activation"];
            val = Some(match a["kind"].as_str() {
                Some("always") => v,
                Some("when") => {
                    let fire = t.fires(a)?;
                    let prev = val.ok_or("a when-equation without a value to hold")?;
                    v.iter().zip(prev).map(|(&x, p)| t.m.ite(fire, x, p)).collect()
                }
                k => return Err(format!("activation {k:?}: not yet")),
            });
        }
        for (n, v) in now.iter().zip(val.unwrap_or_default()) {
            let Node::Var(var) = t.m.node(*n) else { return Err(format!("{name}: its target is no variable")) };
            t.m.eqs.push(Eqn::Def { var, value: v });
        }
    }
    for r in arr(&sy["discrete_real"]["residuals"]) {
        let a = &r["activation"];
        // (a monitor's left out, its condition with it: that may read a monitor's value, a Within's
        // Trigger's time)
        let pairs: Vec<(N, N)> = t.pairs(int(&r["residual"]) as usize, &env, None)?.into_iter().filter(|(l, _)| !matches!(t.m.node(*l), Node::Var(v) if monitor(&t.m.vars[v as usize].name))).collect();
        if pairs.is_empty() {
            continue;
        }
        let fire = if a["kind"] == "when" { t.fires(a)? } else { t.m.boolean(true) };
        for (l, rv) in pairs {
            let Node::Var(var) = t.m.node(l) else { return Err("a discrete real equation whose left side is no variable".into()) };
            let name = t.m.vars[var as usize].name.clone();
            let pre = t.m.var(&format!("pre({name})"), Kind::Pre, false);
            if !t.m.pre.iter().any(|p| p.0 == pre) {
                t.m.pre.push((pre, var));
            }
            let pv = t.m.v(pre);
            let value = t.m.ite(fire, rv, pv);
            t.m.eqs.push(Eqn::Def { var, value });
        }
    }
    for (vid, v) in t.vars.iter().enumerate() {
        if v["role"] == "parameter" && int(&v["scalar_count"]) == 1 {
            if let Ok(V::S(n)) = t.param(vid) {
                if let Some(x) = t.m.c(n) {
                    let name = v["name"].as_str().unwrap_or("").to_string();
                    t.m.params.insert(name, x);
                }
            }
        }
    }
    // the conditions whose rise fires a when: their value at this instant, the next one's pre
    let cvs: Vec<(i64, (u32, u32))> = t.cond_var.iter().map(|(k, v)| (*k, *v)).collect();
    for (cid, (now, _)) in cvs {
        let value = t.cond(cid)?;
        t.m.eqs.push(Eqn::Def { var: now, value });
    }
    Ok(t.m)
}

impl<'a> Tr<'a> {
    fn push_res(&mut self, ps: Vec<(N, N)>) {
        for (l, r) in ps {
            // a monitor's own equation (ReqState = 0) is left out with it
            if let Node::Var(v) = self.m.node(l) {
                if monitor(&self.m.vars[v as usize].name) {
                    continue;
                }
            }
            self.m.eqs.push(Eqn::Res { lhs: l, rhs: r });
        }
    }

    /// A for loop's index tuples, each binder from its lower to its upper bound by its step (down where the step is
    /// negative, n:-1:1); a bound or a step that is not a whole number refused, not taken as an empty range.
    fn tuples(&self, did: usize) -> Result<Vec<Vec<i64>>, String> {
        let d = &self.domains[did];
        let mut out = vec![vec![]];
        for b in arr(&d["domain"]["binders"]) {
            let (Some(lo), Some(hi)) = (b["lower"].as_i64(), b["upper"].as_i64()) else {
                return Err("a for loop's range not whole numbers known at translation".into());
            };
            let st = if b["step"].is_null() { 1 } else { b["step"].as_i64().ok_or("a for loop's step not a whole number known at translation")? };
            let vals: Vec<i64> = match st {
                0 => return Err("a for loop's step 0".into()),
                st if st > 0 => (lo..=hi).step_by(st as usize).collect(),
                st => (hi..=lo).rev().step_by(st.unsigned_abs() as usize).collect(),
            };
            out = out.iter().flat_map(|t| vals.iter().map(move |v| [t.clone(), vec![*v]].concat())).collect();
        }
        Ok(out)
    }

    fn pairs(&mut self, eid: usize, env: &Env, project: Option<&[i64]>) -> Result<Vec<(N, N)>, String> {
        let pj = |v: V| -> Result<V, String> {
            let mut v = v;
            if let Some(p) = project {
                for &i in p {
                    if let V::A(xs) = &v {
                        v = xs.get((i - 1) as usize).cloned().ok_or("a family row outside its array")?;
                    } else {
                        break;
                    }
                }
            }
            Ok(v)
        };
        let o = &self.ex[eid]["operation"];
        if o["kind"] == "binary" && (o["operator"] == "subtract" || o["operator"] == "elementwise_subtract") {
            let l = pj(self.tr(int(&o["lhs"]) as usize, env)?)?.flatv();
            let r = pj(self.tr(int(&o["rhs"]) as usize, env)?)?.flatv();
            if l.len() != r.len() {
                return Err("an equation whose sides differ in size".into());
            }
            return Ok(l.into_iter().zip(r).collect());
        }
        let zero = self.m.num(0.0);
        Ok(pj(self.tr(eid, env)?)?.flatv().into_iter().map(|x| (x, zero)).collect())
    }

    fn shape(flat: &[N], dims: &[i64]) -> V {
        if dims.is_empty() {
            return flat.first().map(|n| V::S(*n)).unwrap_or(V::A(vec![]));
        }
        if dims[0] <= 0 {
            return V::A(vec![]);
        }
        let n = dims[0] as usize;
        let step = flat.len() / n;
        V::A((0..n).map(|i| Self::shape(&flat[i * step..(i + 1) * step], &dims[1..])).collect())
    }

    fn dims(v: &Value) -> Vec<i64> {
        arr(&v["value_type"]["dimensions"]).iter().map(int).collect()
    }

    fn var_value(&mut self, vid: usize, kind: Kind) -> Result<V, String> {
        let v = &self.vars[vid];
        let boolean = v["value_type"]["scalar"] == "boolean";
        let integer = v["value_type"]["scalar"] == "integer";
        if v["value_type"]["scalar"] == "record" {
            return Err(format!("{}: a record variable, not yet", v["name"]));
        }
        let names: Vec<String> = arr(&v["scalar_names"]).iter().map(|s| s.as_str().unwrap_or("").to_string()).collect();
        let dims = Self::dims(v);
        let mut flat = vec![];
        for n in &names {
            let var = match kind {
                Kind::Pre => {
                    let pre = self.m.var(&format!("pre({n})"), Kind::Pre, boolean);
                    let now = self.m.var(n, Kind::Unknown, boolean);
                    if !self.m.pre.iter().any(|p| p.0 == pre) {
                        self.m.pre.push((pre, now));
                    }
                    self.m.vars[now as usize].integer |= integer;
                    self.m.vars[pre as usize].integer |= integer;
                    pre
                }
                k => {
                    let x = self.m.var(n, k, boolean);
                    self.m.vars[x as usize].integer |= integer;
                    x
                }
            };
            flat.push(self.m.v(var));
        }
        Ok(Self::shape(&flat, &dims))
    }

    /// pre() of a continuous variable as any value: an input of its own, unbounded, beside the variable.
    fn pre_free(&mut self, vid: usize) -> Result<V, String> {
        let now = self.var_value(vid, Kind::Unknown)?.flatv();
        let names: Vec<String> = arr(&self.vars[vid]["scalar_names"]).iter().map(|s| s.as_str().unwrap_or("").to_string()).collect();
        let boolean = self.vars[vid]["value_type"]["scalar"] == "boolean";
        let mut flat = vec![];
        for (n, x) in names.iter().zip(now) {
            let Node::Var(of) = self.m.node(x) else { return Err(format!("pre({n}): no variable")) };
            let free = self.m.var(&format!("pre({n})"), Kind::Input, boolean);
            if !self.m.free_values.iter().any(|f| f.0 == free) {
                self.m.free_values.push((free, of));
            }
            flat.push(self.m.v(free));
        }
        Ok(Self::shape(&flat, &Self::dims(&self.vars[vid])))
    }

    fn der_value(&mut self, vid: usize) -> Result<V, String> {
        let v = &self.vars[vid];
        let names: Vec<String> = arr(&v["scalar_names"]).iter().map(|s| s.as_str().unwrap_or("").to_string()).collect();
        let dims = Self::dims(v);
        let mut flat = vec![];
        for n in &names {
            let x = self.m.var(n, Kind::State, false);
            let d = self.m.var(&format!("der({n})"), Kind::Unknown, false);
            if !self.m.states.iter().any(|s| s.0 == x) {
                self.m.states.push((x, d));
            }
            flat.push(self.m.v(d));
        }
        Ok(Self::shape(&flat, &dims))
    }

    fn param(&mut self, vid: usize) -> Result<V, String> {
        if let Some(v) = self.pcache.get(&vid) {
            return Ok(v.clone());
        }
        let v = &self.vars[vid];
        if let Some(x) = v["name"].as_str().and_then(|n| self.overrides.get(n)) {
            let r = V::S(self.m.num(*x));
            self.pcache.insert(vid, r.clone());
            return Ok(r);
        }
        let at = &v["attributes"];
        let n = int(&v["scalar_count"]).max(0) as usize;
        let bv = arr(&at["binding_values"]);
        // (rumoca's values folded from the defaults; with parameters given other values, its binding
        // evaluated instead: a parameter derived from one given follows it, as the run's does)
        let folded = self.overrides.is_empty() || at["binding"].is_null();
        let r = if folded && bv.len() == n && n > 0 && bv.iter().all(|x| x.is_number() || x.is_boolean()) {
            let flat: Vec<N> = bv
                .iter()
                .map(|x| match x {
                    Value::Bool(b) => self.m.boolean(*b),
                    _ if v["value_type"]["scalar"] == "boolean" => self.m.boolean(x.as_f64().unwrap_or(0.0) != 0.0),
                    _ => self.m.num(x.as_f64().unwrap_or(f64::NAN)),
                })
                .collect();
            Self::shape(&flat, &Self::dims(v))
        } else if !at["binding"].is_null() {
            self.tr(int(&at["binding"]) as usize, &Env::default())?
        } else if !at["start"].is_null() {
            self.tr(int(&at["start"]) as usize, &Env::default())?
        } else {
            return Err(format!("parameter {} without a value", v["name"]));
        };
        self.pcache.insert(vid, r.clone());
        Ok(r)
    }

    fn concrete(&self, v: &V) -> Result<i64, String> {
        match v {
            V::S(n) => self.m.c(*n).map(|x| x as i64).ok_or_else(|| "a subscript that is not constant".to_string()),
            _ => Err("an array as a subscript".into()),
        }
    }

    fn tr(&mut self, eid: usize, env: &Env) -> Result<V, String> {
        self.depth += 1;
        if self.depth > 400 {
            return Err("expressions nested too deep (a recursive function?)".into());
        }
        let r = self.tr_(eid, env);
        self.depth -= 1;
        r.map_err(|e| if e.contains(" (in ") { e } else { format!("{e} (in expression {eid})") })
    }

    fn tr_(&mut self, eid: usize, env: &Env) -> Result<V, String> {
        let e = &self.ex[eid];
        let o = &e["operation"];
        let kind = o["kind"].as_str().unwrap_or("");
        Ok(match kind {
            "literal" => {
                let (lk, lv) = o["value"].as_object().and_then(|m| m.iter().next()).ok_or("a literal without value")?;
                match lk.as_str() {
                    "boolean" => V::S(self.m.boolean(lv.as_bool().unwrap_or(false))),
                    "integer" | "real" => V::S(self.m.num(lv.as_f64().unwrap_or(f64::NAN))),
                    "enumeration" => V::S(self.m.num(lv.as_f64().or_else(|| lv["ordinal"].as_f64()).unwrap_or(0.0))),
                    "string" => V::Str,
                    k => return Err(format!("literal {k}: not yet")),
                }
            }
            "coordinate" => {
                let c = &o["coordinate"];
                let id = int(&c["id"]) as usize;
                match c["kind"].as_str().unwrap_or("") {
                    "parameter" | "constant" => self.param(id)?,
                    "input" => self.var_value(id, Kind::Input)?,
                    "state" => self.var_value(id, Kind::State)?,
                    "algebraic" | "discrete_real" | "discrete_value" => self.var_value(id, Kind::Unknown)?,
                    "derivative" => self.der_value(id)?,
                    "pre_discrete_real" | "pre_discrete_value" => self.var_value(id, Kind::Pre)?,
                    // (pre() of a continuous variable: its value just before the instant, its left limit, which
                    // a step from sample to sample cannot say: any value, a proof that needs it not proven)
                    "pre_algebraic" => self.pre_free(id)?,
                    // (a state's: it does not jump at an event)
                    "pre_state" => self.var_value(id, Kind::State)?,
                    "time" => V::S(self.m.v(self.m.time)),
                    "condition" => V::S(self.cond(int(&c["id"]))?),
                    "binder" => {
                        let v = env.binders.get(&(int(&c["domain"]), int(&c["ordinal"]))).ok_or("a binder outside its domain")?;
                        V::S(self.m.num(*v as f64))
                    }
                    "function_parameter" => env.params.get(int(&c["ordinal"]) as usize).cloned().ok_or("a function parameter not given")?,
                    k => return Err(format!("{k}: not yet")),
                }
            }
            "unary" => {
                let a = self.tr(int(&o["operand"]) as usize, env)?;
                let op = match o["operator"].as_str() {
                    Some("negate") | Some("elementwise_negate") => Some(Un::Neg),
                    Some("not") => Some(Un::Not),
                    Some("plus") | Some("elementwise_plus") => None,
                    k => return Err(format!("unary {k:?}: not yet")),
                };
                match op {
                    Some(op) => self.map1(&a, &mut |m, x| m.un(op, x))?,
                    None => a,
                }
            }
            "binary" => {
                let opname = o["operator"].as_str().unwrap_or("");
                let a = self.tr(int(&o["lhs"]) as usize, env)?;
                if let V::S(n) = a {
                    if opname == "and" && self.m.b(n) == Some(false) || opname == "or" && self.m.b(n) == Some(true) {
                        return Ok(a);
                    }
                }
                let b = self.tr(int(&o["rhs"]) as usize, env)?;
                self.binary(opname, a, b)?
            }
            "conditional" => {
                let ops: Vec<usize> = arr(&o["operands"]).iter().map(|x| int(x) as usize).collect();
                self.conditional(&ops, env)?
            }
            "array" => V::A(arr(&o["elements"]).iter().map(|x| self.tr(int(x) as usize, env)).collect::<Result<_, _>>()?),
            "record" => V::R(arr(&o["fields"]).iter().map(|x| self.tr(int(x) as usize, env)).collect::<Result<_, _>>()?),
            "field" => {
                let b = self.tr(int(&o["base"]) as usize, env)?;
                let f = int(&o["field"]) as usize;
                Self::field(&b, f)?
            }
            "index" => {
                let b = self.tr(int(&o["base"]) as usize, env)?;
                let subs: Vec<Value> = arr(&o["subscripts"]).to_vec();
                self.index(b, &subs, env)?
            }
            "array_update" => {
                let b = self.tr(int(&o["base"]) as usize, env)?;
                let v = self.tr(int(&o["value"]) as usize, env)?;
                self.update(b, arr(&o["subscripts"]), v, env)?
            }
            "range" => {
                let st = int(&o["start"]["value"]);
                let sp = int(&o["stop"]["value"]);
                let step = if o["explicit_step"].is_null() { 1 } else { int(&o["explicit_step"]["value"]) };
                let mut xs = vec![];
                let mut i = st;
                while (step > 0 && i <= sp) || (step < 0 && i >= sp) {
                    xs.push(V::S(self.m.num(i as f64)));
                    i += step;
                }
                V::A(xs)
            }
            "comprehension" => {
                let did = int(&o["domain"]) as usize;
                let body = int(&o["body"]) as usize;
                let mut xs = vec![];
                for tup in self.tuples(did)? {
                    let mut e2 = env.clone();
                    for (i, v) in tup.iter().enumerate() {
                        e2.binders.insert((did as i64, i as i64), *v);
                    }
                    xs.push(self.tr(body, &e2)?);
                }
                let ext: Vec<i64> = arr(&self.domains[did]["extents"]).iter().map(int).collect();
                if ext.len() > 1 {
                    let flat: Vec<N> = xs.iter().flat_map(|x| x.flatv()).collect();
                    Self::shape(&flat, &ext)
                } else {
                    V::A(xs)
                }
            }
            "builtin" => {
                let args: Vec<V> = arr(&o["arguments"]).iter().map(|x| self.tr(int(x) as usize, env)).collect::<Result<_, _>>()?;
                let mut e2 = env.clone();
                e2.vt = Some(eid);
                self.builtin(o["builtin"].as_str().unwrap_or(""), args, &e2)?
            }
            "call" => {
                let args: Vec<V> = arr(&o["arguments"]).iter().map(|x| self.tr(int(x) as usize, env)).collect::<Result<_, _>>()?;
                self.call(int(&o["function"]) as usize, int(&o["output"]) as usize, args)?
            }
            "function_value" | "function_conditional_output" => {
                env.defs.get(&int(&o["definition"])).cloned().ok_or("a function value read before it is assigned")?
            }
            "string_conversion" => V::Str,
            k => return Err(format!("expression {k}: not yet")),
        })
    }

    fn field(b: &V, f: usize) -> Result<V, String> {
        match b {
            V::R(xs) => xs.get(f).cloned().ok_or_else(|| "a record field outside its record".to_string()),
            V::A(xs) => Ok(V::A(xs.iter().map(|x| Self::field(x, f)).collect::<Result<_, _>>()?)),
            _ => Err("a field of a scalar".into()),
        }
    }

    fn index(&mut self, b: V, subs: &[Value], env: &Env) -> Result<V, String> {
        let Some(s) = subs.first() else { return Ok(b) };
        let rest = &subs[1..];
        match s["kind"].as_str() {
            Some("whole") => Ok(V::A(b.items()?.clone().into_iter().map(|x| self.index(x, rest, env)).collect::<Result<_, _>>()?)),
            Some("index") => {
                let iv = self.tr(int(&s["expression"]) as usize, env)?;
                let Ok(i) = self.concrete(&iv) else {
                    // (a subscript the run decides, a step chain's t[k]: each element where it is that
                    // one, the last where none is)
                    let (i, items) = (iv.s()?, b.items()?.clone());
                    let mut acc = self.index(items.last().cloned().ok_or("an empty array subscripted")?, rest, env)?;
                    for (k, x) in items.iter().enumerate().rev().skip(1) {
                        let x = self.index(x.clone(), rest, env)?;
                        let kn = self.m.num((k + 1) as f64);
                        let c = self.m.bin(Bin::Eq, i, kn);
                        acc = self.ite_v(c, &x, &acc)?;
                    }
                    return Ok(acc);
                };
                let x = b.items()?.get((i - 1) as usize).cloned().ok_or("a subscript outside its array")?;
                self.index(x, rest, env)
            }
            Some("slice") => {
                let iv = self.tr(int(&s["expression"]) as usize, env)?;
                let items = b.items()?.clone();
                let mut out = vec![];
                for i in iv.items()?.clone() {
                    let i = self.concrete(&i)?;
                    out.push(self.index(items.get((i - 1) as usize).cloned().ok_or("a slice outside its array")?, rest, env)?);
                }
                Ok(V::A(out))
            }
            k => Err(format!("subscript {k:?}: not yet")),
        }
    }

    fn map1(&mut self, a: &V, f: &mut dyn FnMut(&mut Model, N) -> N) -> Result<V, String> {
        Ok(match a {
            V::S(n) => V::S(f(&mut self.m, *n)),
            V::A(xs) => V::A(xs.iter().map(|x| self.map1(x, f)).collect::<Result<_, _>>()?),
            _ => return Err("an operation on a record or string".into()),
        })
    }

    fn map2(&mut self, a: &V, b: &V, f: &mut dyn FnMut(&mut Model, N, N) -> N) -> Result<V, String> {
        Ok(match (a, b) {
            (V::S(x), V::S(y)) => V::S(f(&mut self.m, *x, *y)),
            (V::A(xs), V::A(ys)) => {
                if xs.len() != ys.len() {
                    return Err("arrays of different sizes".into());
                }
                V::A(xs.iter().zip(ys).map(|(x, y)| self.map2(x, y, f)).collect::<Result<_, _>>()?)
            }
            (V::A(xs), y @ V::S(_)) => V::A(xs.iter().map(|x| self.map2(x, y, f)).collect::<Result<_, _>>()?),
            (x @ V::S(_), V::A(ys)) => V::A(ys.iter().map(|y| self.map2(x, y, f)).collect::<Result<_, _>>()?),
            _ => return Err("an operation on a record or string".into()),
        })
    }

    fn sum(&mut self, xs: &[N]) -> N {
        let mut r = self.m.num(0.0);
        for &x in xs {
            r = self.m.bin(Bin::Add, r, x);
        }
        r
    }

    fn binary(&mut self, op: &str, a: V, b: V) -> Result<V, String> {
        let ew = op.starts_with("elementwise_");
        let op = op.trim_start_matches("elementwise_");
        let bop = match op {
            "add" => Bin::Add,
            "subtract" => Bin::Sub,
            "multiply" => Bin::Mul,
            "divide" => Bin::Div,
            "power" => Bin::Pow,
            "less" => Bin::Lt,
            "less_equal" => Bin::Le,
            "greater" => Bin::Gt,
            "greater_equal" => Bin::Ge,
            "equal" => Bin::Eq,
            "not_equal" => Bin::Ne,
            "and" => Bin::And,
            "or" => Bin::Or,
            k => return Err(format!("binary {k}: not yet")),
        };
        if bop == Bin::Mul && !ew {
            if let (V::A(x), V::A(y)) = (&a, &b) {
                let mat = |v: &Vec<V>| v.first().map(|e| matches!(e, V::A(_))).unwrap_or(false);
                return match (mat(x), mat(y)) {
                    (false, false) => {
                        let p: Vec<N> = x.iter().zip(y).map(|(p, q)| Ok(self.m.bin(Bin::Mul, p.s()?, q.s()?))).collect::<Result<_, String>>()?;
                        Ok(V::S(self.sum(&p)))
                    }
                    (true, false) => {
                        let mut out = vec![];
                        for row in x {
                            let r = self.binary("multiply", row.clone(), b.clone())?;
                            out.push(r);
                        }
                        Ok(V::A(out))
                    }
                    (false, true) => {
                        let cols = y[0].items()?.len();
                        let mut out = vec![];
                        for j in 0..cols {
                            let col = V::A(y.iter().map(|r| r.items().map(|c| c[j].clone())).collect::<Result<_, _>>()?);
                            out.push(self.binary("multiply", a.clone(), col)?);
                        }
                        Ok(V::A(out))
                    }
                    (true, true) => {
                        let mut out = vec![];
                        for row in x {
                            out.push(self.binary("multiply", row.clone(), b.clone())?);
                        }
                        Ok(V::A(out))
                    }
                };
            }
        }
        self.map2(&a, &b, &mut |m, x, y| m.bin(bop, x, y))
    }

    fn conditional(&mut self, ops: &[usize], env: &Env) -> Result<V, String> {
        if ops.len() == 1 {
            return self.tr(ops[0], env);
        }
        let c = self.tr(ops[0], env)?.s()?;
        match self.m.b(c) {
            Some(true) => return self.tr(ops[1], env),
            Some(false) => return self.conditional(&ops[2..], env),
            None => {}
        }
        let a = self.tr(ops[1], env)?;
        let b = self.conditional(&ops[2..], env)?;
        self.ite_v(c, &a, &b)
    }

    fn ite_v(&mut self, c: N, a: &V, b: &V) -> Result<V, String> {
        Ok(match (a, b) {
            (V::S(x), V::S(y)) => V::S(self.m.ite(c, *x, *y)),
            (V::A(xs), V::A(ys)) | (V::R(xs), V::R(ys)) => {
                let r: Vec<V> = xs.iter().zip(ys).map(|(x, y)| self.ite_v(c, x, y)).collect::<Result<_, _>>()?;
                if matches!(a, V::A(_)) {
                    V::A(r)
                } else {
                    V::R(r)
                }
            }
            (V::Str, _) | (_, V::Str) => V::Str,
            _ => return Err("branches of different shapes".into()),
        })
    }

    fn builtin(&mut self, name: &str, a: Vec<V>, env: &Env) -> Result<V, String> {
        let un = |n: &str| -> Option<Un> {
            Some(match n {
                "abs" => Un::Abs,
                "sign" => Un::Sign,
                "sqrt" => Un::Sqrt,
                "exp" => Un::Exp,
                "log" => Un::Log,
                "log10" => Un::Log10,
                "sin" => Un::Sin,
                "cos" => Un::Cos,
                "tan" => Un::Tan,
                "asin" => Un::Asin,
                "acos" => Un::Acos,
                "atan" => Un::Atan,
                "sinh" => Un::Sinh,
                "cosh" => Un::Cosh,
                "tanh" => Un::Tanh,
                "floor" => Un::Floor,
                "ceil" => Un::Ceil,
                _ => return None,
            })
        };
        if let Some(op) = un(name) {
            return self.map1(&a[0], &mut |m, x| m.un(op, x));
        }
        let arg = |i: usize| a.get(i).cloned().ok_or_else(|| format!("{name}: an argument missing"));
        Ok(match name {
            "no_event" | "smooth" => {
                let v = arg(if name == "smooth" { 1 } else { 0 })?;
                self.m.mark_smooth(v.flatv());
                v
            }
            "homotopy" => arg(0)?,
            "integer" => self.map1(&arg(0)?, &mut |m, x| m.un(Un::Floor, x))?,
            "div" | "rem" | "mod" => {
                let name = name.to_string();
                self.map2(&arg(0)?, &arg(1)?, &mut |m, x, y| {
                    let q = m.bin(Bin::Div, x, y);
                    let k = if name == "mod" {
                        m.un(Un::Floor, q)
                    } else {
                        let z = m.num(0.0);
                        let pos = m.bin(Bin::Ge, q, z);
                        let f = m.un(Un::Floor, q);
                        let c = m.un(Un::Ceil, q);
                        m.ite(pos, f, c)
                    };
                    if name == "div" {
                        k
                    } else {
                        let ky = m.bin(Bin::Mul, k, y);
                        m.bin(Bin::Sub, x, ky)
                    }
                })?
            }
            "atan2" => self.map2(&arg(0)?, &arg(1)?, &mut |m, x, y| m.bin(Bin::Atan2, x, y))?,
            "min" | "max" => {
                let op = if name == "min" { Bin::Min } else { Bin::Max };
                if a.len() == 1 {
                    let xs = a[0].flatv();
                    let mut r = *xs.first().ok_or("min/max of an empty array")?;
                    for &x in &xs[1..] {
                        r = self.m.bin(op, r, x);
                    }
                    V::S(r)
                } else {
                    self.map2(&arg(0)?, &arg(1)?, &mut |m, x, y| m.bin(op, x, y))?
                }
            }
            "sum" => V::S(self.sum(&arg(0)?.flatv())),
            "product" => {
                let mut r = self.m.num(1.0);
                for x in arg(0)?.flatv() {
                    r = self.m.bin(Bin::Mul, r, x);
                }
                V::S(r)
            }
            "size" => {
                let mut v = arg(0)?;
                let d = if a.len() > 1 { self.concrete(&a[1])? } else { 1 };
                for _ in 1..d {
                    v = v.items()?.first().cloned().ok_or("size of an empty array")?;
                }
                V::S(self.m.num(v.items()?.len() as f64))
            }
            "fill" | "zeros" | "ones" => {
                let (v, dims) = match name {
                    "fill" => (a[0].clone(), &a[1..]),
                    "zeros" => (V::S(self.m.num(0.0)), &a[..]),
                    _ => (V::S(self.m.num(1.0)), &a[..]),
                };
                let ds: Vec<i64> = dims.iter().map(|d| self.concrete(d)).collect::<Result<_, _>>()?;
                fn mk(v: &V, ds: &[i64]) -> V {
                    if ds.is_empty() {
                        v.clone()
                    } else {
                        V::A((0..ds[0].max(0)).map(|_| mk(v, &ds[1..])).collect())
                    }
                }
                mk(&v, &ds)
            }
            "promoted_cat1" | "promoted_cat2" => {
                let dim = if name.ends_with('1') { 1 } else { 2 };
                let rank = env.vt.map(|e| Self::dims(&self.ex[e]).len()).unwrap_or(1);
                fn rk(x: &V) -> usize {
                    match x {
                        V::A(xs) => 1 + xs.first().map(rk).unwrap_or(0),
                        _ => 0,
                    }
                }
                fn promote(x: V, r: usize) -> V {
                    if r == 0 {
                        return x;
                    }
                    match x {
                        V::A(xs) if rk(&V::A(xs.clone())) < r => V::A(xs.into_iter().map(|y| promote(y, r - 1)).collect()),
                        V::A(xs) => V::A(xs),
                        s => V::A(vec![promote(s, r - 1)]),
                    }
                }
                fn cat(xs: Vec<V>, d: usize) -> Result<V, String> {
                    if d == 1 {
                        let mut out = vec![];
                        for x in xs {
                            out.extend(x.items()?.clone());
                        }
                        return Ok(V::A(out));
                    }
                    let n = xs.first().map(|x| x.items().map(|i| i.len())).transpose()?.unwrap_or(0);
                    let mut out = vec![];
                    for i in 0..n {
                        out.push(cat(xs.iter().map(|x| x.items().map(|it| it[i].clone())).collect::<Result<_, _>>()?, d - 1)?);
                    }
                    Ok(V::A(out))
                }
                cat(a.into_iter().map(|x| promote(x, rank.max(1))).collect(), dim)?
            }
            "transpose" => {
                let rows = arg(0)?.items()?.clone();
                let n = rows.first().map(|r| r.items().map(|c| c.len())).transpose()?.unwrap_or(0);
                V::A((0..n).map(|j| Ok(V::A(rows.iter().map(|r| r.items().map(|c| c[j].clone())).collect::<Result<_, _>>()?))).collect::<Result<_, String>>()?)
            }
            "vector" => V::A(arg(0)?.flatv().into_iter().map(V::S).collect()),
            "identity" => {
                let n = self.concrete(&arg(0)?)?;
                V::A((0..n).map(|i| V::A((0..n).map(|j| V::S(self.m.num((i == j) as u8 as f64))).collect())).collect())
            }
            k => return Err(format!("builtin {k}: not yet")),
        })
    }

    fn call(&mut self, fid: usize, output: usize, args: Vec<V>) -> Result<V, String> {
        let f = &self.funcs[fid];
        let fname = f["name"].as_str().unwrap_or("?").to_string();
        if !f["external"].is_null() {
            return Err(format!("{fname}: an external function, not yet"));
        }
        let mut env = Env { params: args, ..Env::default() };
        let mut cur: HashMap<i64, V> = HashMap::new();
        let stmts = arr(&f["statements"]).to_vec();
        // (a comparison first made in a function's body: none of its relations make events)
        let n0 = self.m.nodes.len();
        self.run(fid, &stmts, &mut env, &mut cur).map_err(|e| format!("{e} (in {fname})"))?;
        for i in n0..self.m.nodes.len() {
            if let Node::Bin(Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge, ..) = self.m.nodes[i] {
                self.m.smooth.insert(N(i as u32));
            }
        }
        let res = int(arr(&f["results"]).get(output).ok_or("a function output not there")?);
        env.defs.get(&res).cloned().ok_or_else(|| format!("{fname}: its output is never assigned"))
    }

    fn run(&mut self, fid: usize, stmts: &[Value], env: &mut Env, cur: &mut HashMap<i64, V>) -> Result<(), String> {
        let defs = arr(&self.funcs[fid]["definitions"]).to_vec();
        for s in stmts {
            match s["kind"].as_str() {
                Some("assignment") => {
                    let di = int(&s["definition"]);
                    let d = &defs[di as usize];
                    let v = self.tr(int(&d["rhs"]) as usize, env)?;
                    self.m.named.extend(v.flatv());
                    env.defs.insert(di, v.clone());
                    cur.insert(int(&d["target"]), v);
                }
                // ((a, b) := f(x): an assignment of each output; an assertion changes no value)
                Some("assignment_group") => self.run(fid, arr(&s["statements"]), env, cur)?,
                Some("assertion") => {}
                Some("conditional") => {
                    let mut arms = vec![];
                    for br in arr(&s["branches"]) {
                        let c = self.tr(int(&br["condition"]) as usize, env)?.s()?;
                        let mut sub = cur.clone();
                        if self.m.b(c) != Some(false) {
                            self.run(fid, arr(&br["statements"]), env, &mut sub)?;
                        }
                        arms.push((c, sub));
                    }
                    let mut fb = cur.clone();
                    self.run(fid, arr(&s["fallback"]), env, &mut fb)?;
                    for out in arr(&s["outputs"]) {
                        let oi = int(out);
                        let t = int(&defs[oi as usize]["target"]);
                        let mut v = fb.get(&t).cloned();
                        for (c, sub) in arms.iter().rev() {
                            v = match (sub.get(&t), v) {
                                (Some(a), Some(b)) => Some(self.ite_v(*c, a, &b)?),
                                (Some(a), None) => Some(a.clone()),
                                (None, b) => b,
                            };
                        }
                        let v = v.ok_or("a conditional output never assigned")?;
                        env.defs.insert(oi, v.clone());
                        cur.insert(t, v);
                    }
                }
                Some("for") => {
                    // (a for loop: its carried values seeded before it, set at each pass's start, taken from
                    // the pass's end, and read after it; unrolled over its range)
                    let funcs = self.funcs;
                    let fd = &funcs[fid]["folds"][int(&s["fold"]) as usize];
                    // (a bounded while: its passes end at the first false continuation, read before each
                    // pass's body; where the run decides it, a pass's values kept only while all held)
                    let cont = fd["continuation"].as_i64();
                    let mut alive: Option<N> = None;
                    let did = int(&fd["domain"]) as usize;
                    let ids = |k: &str| arr(&fd[k]).iter().map(int).collect::<Vec<i64>>();
                    let (targets, pdefs, udefs, odefs) = (ids("targets"), ids("parameter_definitions"), ids("update_definitions"), ids("output_definitions"));
                    let read = |env: &Env, ds: &[i64]| ds.iter().map(|d| env.defs.get(d).cloned().ok_or("a loop's value read before it is assigned")).collect::<Result<Vec<V>, _>>();
                    let mut vals = read(env, &ids("initial_definitions"))?;
                    for tup in self.tuples(did)? {
                        for (i, v) in tup.iter().enumerate() {
                            env.binders.insert((did as i64, i as i64), *v);
                        }
                        for ((p, t), v) in pdefs.iter().zip(&targets).zip(&vals) {
                            env.defs.insert(*p, v.clone());
                            cur.insert(*t, v.clone());
                        }
                        if let Some(ci) = cont {
                            let c = self.tr(ci as usize, env)?.s()?;
                            let c = alive.map_or(c, |a| self.m.bin(Bin::And, a, c));
                            match self.m.b(c) {
                                Some(false) => break,
                                Some(true) => alive = None,
                                None => alive = Some(c),
                            }
                        }
                        self.run(fid, arr(&s["statements"]), env, cur)?;
                        let new = read(env, &udefs)?;
                        vals = match alive {
                            None => new,
                            Some(c) => new.iter().zip(&vals).map(|(n, o)| self.ite_v(c, n, o)).collect::<Result<_, _>>()?,
                        };
                    }
                    for ((o, t), v) in odefs.iter().zip(&targets).zip(vals) {
                        env.defs.insert(*o, v.clone());
                        cur.insert(*t, v);
                    }
                }
                k => return Err(format!("statement {k:?}: not yet")),
            }
        }
        Ok(())
    }

    /// `b` with its element at `subs` set to `v` (an assignment to an array's element in a function).
    fn update(&mut self, b: V, subs: &[Value], v: V, env: &Env) -> Result<V, String> {
        let Some(s) = subs.first() else { return Ok(v) };
        // (a slice, P[i, 1:n] := …: each of its elements set from the value's)
        if s["kind"].as_str() == Some("slice") {
            let at = self.tr(int(&s["expression"]) as usize, env)?;
            let (at, vs) = (at.items()?.clone(), v.items()?.clone());
            let mut items = b.items()?.clone();
            for (i, x) in at.iter().zip(vs) {
                let i = self.concrete(i).map_err(|_| "an assignment to elements the run decides: not yet")? as usize - 1;
                let old = items.get(i).cloned().ok_or("an assignment outside its array")?;
                items[i] = self.update(old, &subs[1..], x, env)?;
            }
            return Ok(V::A(items));
        }
        if s["kind"].as_str() != Some("index") {
            return Err(format!("an assignment to a subscript {:?}: not yet", s["kind"]));
        }
        let iv = self.tr(int(&s["expression"]) as usize, env)?;
        let i = self.concrete(&iv).map_err(|_| "an assignment to an element the run decides: not yet")? - 1;
        let mut items = b.items()?.clone();
        let x = items.get(i as usize).cloned().ok_or("an assignment outside its array")?;
        items[i as usize] = self.update(x, &subs[1..], v, env)?;
        Ok(V::A(items))
    }

    fn cond(&mut self, cid: i64) -> Result<N, String> {
        let o = self.conds.get(cid as usize).ok_or("a condition not there")?["operation"].clone();
        Ok(match o["kind"].as_str() {
            Some("relation") => {
                let r = &self.rels[int(&o["relation"]) as usize];
                let n = self.tr(int(&r["expression"]) as usize, &Env::default())?.s()?;
                if !matches!(self.m.node(n), Node::Bool(_)) && !self.m.relations.contains(&n) {
                    self.m.relations.push(n);
                }
                n
            }
            Some("and") => {
                let (a, b) = (self.cond(int(&o["lhs"]))?, self.cond(int(&o["rhs"]))?);
                self.m.bin(Bin::And, a, b)
            }
            Some("or") => {
                let (a, b) = (self.cond(int(&o["lhs"]))?, self.cond(int(&o["rhs"]))?);
                self.m.bin(Bin::Or, a, b)
            }
            Some("not") => {
                let a = self.cond(int(&o["condition"]))?;
                self.m.un(Un::Not, a)
            }
            Some("always") => self.m.boolean(true),
            // a step of the run is never its initial instant
            Some("initial") => self.m.boolean(false),
            Some("discrete") => self.tr(int(&o["expression"]) as usize, &Env::default())?.s()?,
            Some("clock") => self.clock(int(&o["clock"]))?,
            k => return Err(format!("condition {k:?}: not yet")),
        })
    }

    /// A periodic clock's tick (`when sample(phase, period)`): true at its instants, the time a whole
    /// number of periods after its phase ([`Model::clocks_at`] reads it at a run's samples).
    fn clock(&mut self, k: i64) -> Result<N, String> {
        let name = format!("$clock{k}");
        if let Some(v) = self.m.find(&name, Kind::Unknown) {
            return Ok(self.m.v(v));
        }
        let o = &self.clocks.get(k as usize).ok_or("a clock not there")?["operation"];
        let frac = |v: &Value| v["num"].as_f64().zip(v["den"].as_f64()).map(|(n, d)| n / d);
        let (Some("periodic"), Some(period), Some(phase), Some("absolute")) = (o["kind"].as_str(), frac(&o["lattice"]["period"]), frac(&o["lattice"]["phase"]), o["anchor"].as_str()) else {
            return Err(format!("a clock {}: not yet", o["kind"]));
        };
        if !(period > 0.0) {
            return Err(format!("sample({phase}, {period}): a period above 0 is needed"));
        }
        let var = self.m.var(&name, Kind::Unknown, true);
        let (t, ph, pe) = (self.m.v(self.m.time), self.m.num(phase), self.m.num(period));
        let d = self.m.bin(Bin::Sub, t, ph);
        let q = self.m.bin(Bin::Div, d, pe);
        let half = self.m.num(0.5);
        let qh = self.m.bin(Bin::Add, q, half);
        let whole = self.m.un(Un::Floor, qh);
        let off = self.m.bin(Bin::Sub, q, whole);
        let off = self.m.un(Un::Abs, off);
        let eps = self.m.num(1e-6);
        let near = self.m.bin(Bin::Le, off, eps);
        let lo = self.m.num(phase - 1e-6 * period);
        let after = self.m.bin(Bin::Ge, t, lo);
        let value = self.m.bin(Bin::And, after, near);
        self.m.eqs.push(Eqn::Def { var, value });
        self.m.clocks.push((var, period, phase));
        Ok(self.m.v(var))
    }

    /// A condition's value as a variable of its own and its pre value, the condition at the step before.
    fn cond_var_of(&mut self, cid: i64) -> (u32, u32) {
        match self.cond_var.get(&cid) {
            Some(p) => *p,
            None => {
                let now = self.m.var(&format!("$cond{cid}"), Kind::Unknown, true);
                let pre = self.m.var(&format!("pre($cond{cid})"), Kind::Pre, true);
                self.m.pre.push((pre, now));
                self.cond_var.insert(cid, (now, pre));
                (now, pre)
            }
        }
    }

    /// Whether a condition reads a clock's tick.
    fn has_clock(&self, cid: i64) -> bool {
        let Some(o) = self.conds.get(cid as usize).map(|c| &c["operation"]) else { return false };
        match o["kind"].as_str() {
            Some("clock") => true,
            Some("and" | "or" | "any_rise") => self.has_clock(int(&o["lhs"])) || self.has_clock(int(&o["rhs"])),
            Some("not") => self.has_clock(int(&o["condition"])),
            _ => false,
        }
    }

    /// A condition with a clock just before the instant: every tick false there, the rest as at the step
    /// before (its own pre value).
    fn left(&mut self, cid: i64) -> Result<N, String> {
        let o = self.conds.get(cid as usize).ok_or("a condition not there")?["operation"].clone();
        Ok(match o["kind"].as_str() {
            Some("clock") => self.m.boolean(false),
            Some("and") => {
                let (a, b) = (self.left(int(&o["lhs"]))?, self.left(int(&o["rhs"]))?);
                self.m.bin(Bin::And, a, b)
            }
            Some("or") => {
                let (a, b) = (self.left(int(&o["lhs"]))?, self.left(int(&o["rhs"]))?);
                self.m.bin(Bin::Or, a, b)
            }
            Some("not") => {
                let a = self.left(int(&o["condition"]))?;
                self.m.un(Un::Not, a)
            }
            Some("always") => self.m.boolean(true),
            Some("initial") => self.m.boolean(false),
            _ => {
                let (_, pre) = self.cond_var_of(cid);
                self.m.v(pre)
            }
        })
    }

    /// True at the instant the condition turns true: the condition's own value at the instant
    /// before is kept as a pre value. One with a clock (`when sample(0, 1) and running`): true now and not
    /// just before the instant, where its ticks are false: at each tick it holds at, a clock at every
    /// step too.
    /// A when-equation's branch fires: its trigger rises, and its guard holds where it has one of its own
    /// (an if within the when: `if pre(mode) == 0 then mode := 4; elseif …`, each branch the trigger and
    /// its own condition; without it every branch took the first one's value)
    fn fires(&mut self, a: &Value) -> Result<N, String> {
        let trigger = int(&a["trigger"]);
        let rise = self.rises(trigger)?;
        match a["guard"].as_i64().filter(|g| *g != trigger) {
            Some(g) => {
                let c = self.cond(g)?;
                Ok(self.m.bin(Bin::And, rise, c))
            }
            None => Ok(rise),
        }
    }

    fn rises(&mut self, cid: i64) -> Result<N, String> {
        let o = self.conds.get(cid as usize).ok_or("a condition not there")?["operation"].clone();
        if o["kind"] == "clock" {
            return self.clock(int(&o["clock"]));
        }
        if o["kind"] != "any_rise" && self.has_clock(cid) {
            let now = self.cond(cid)?;
            let before = self.left(cid)?;
            let nb = self.m.un(Un::Not, before);
            return Ok(self.m.bin(Bin::And, now, nb));
        }
        if o["kind"] == "any_rise" {
            let (a, b) = (self.rises(int(&o["lhs"]))?, self.rises(int(&o["rhs"]))?);
            return Ok(self.m.bin(Bin::Or, a, b));
        }
        let (now, pre) = self.cond_var_of(cid);
        let (n, p) = (self.m.v(now), self.m.v(pre));
        let np = self.m.un(Un::Not, p);
        Ok(self.m.bin(Bin::And, n, np))
    }
}
