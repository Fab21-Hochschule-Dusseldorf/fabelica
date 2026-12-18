//! The Modelica text as far as a diagram needs it read: tokens, annotation values, placements, and a
//! class's statements with their components and connections (rumoca's own parser keeps no annotation
//! of a connect). No file, no state.

use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    Ident,
    Num,
    Str,
    Punct,
}

/// A token and its bytes in the source; whitespace and comments are not tokens.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tok {
    pub(super) k: Kind,
    pub(super) s: usize,
    pub(super) e: usize,
}

pub(super) fn lex(src: &str) -> Vec<Tok> {
    let b = src.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    // (a quoted identifier or string: to its closing quote, skipping escaped ones)
    let quoted = |mut i: usize, q: u8| {
        i += 1;
        while i < b.len() && b[i] != q {
            i += if b[i] == b'\\' { 2 } else { 1 };
        }
        (i + 1).min(b.len())
    };
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if src[i..].starts_with('\u{feff}') {
            i += 3; // (a byte order mark: no token)
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i += 2;
            while i < b.len() && !(b[i] == b'*' && b.get(i + 1) == Some(&b'/')) {
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        let s = i;
        let k = if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            Kind::Ident
        } else if c == b'\'' {
            i = quoted(i, b'\'');
            Kind::Ident
        } else if c == b'"' {
            i = quoted(i, b'"');
            Kind::Str
        } else if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                i += 1;
                if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                    i += 1;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            Kind::Num
        } else {
            i += src[i..].chars().next().map_or(1, char::len_utf8);
            Kind::Punct
        };
        out.push(Tok { k, s, e: i });
    }
    out
}

// --------------------------------------------------------------------------- annotation values

/// An annotation's value: what graphics and placements are made of. Anything else (arithmetic,
/// `if`) is `Other`.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum V {
    Num(f64),
    Str(String),
    Ref(String),
    Arr(Vec<V>),
    /// `Name(arg = value, sub(...))`: the named arguments and modifications
    Call(String, Vec<(String, V)>),
    /// `DynamicSelect(static, dynamic)`: the static value, the dynamic one as written (what a
    /// running diagram works out with the part's values: a valve's opening, a tank's level)
    Dyn(Box<V>, String),
    Other,
}

impl V {
    pub(super) fn get(&self, k: &str) -> Option<&V> {
        match self {
            V::Call(_, a) => a.iter().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        }
    }
    pub(super) fn num(&self) -> Option<f64> {
        if let V::Num(x) = self { Some(*x) } else { None }
    }
    pub(super) fn nums(&self) -> Option<Vec<f64>> {
        if let V::Arr(a) = self { a.iter().map(V::num).collect() } else { None }
    }
    pub(super) fn pts(&self) -> Option<Vec<(f64, f64)>> {
        if let V::Arr(a) = self {
            a.iter().map(|p| p.nums().filter(|v| v.len() == 2).map(|v| (v[0], v[1]))).collect()
        } else {
            None
        }
    }
    pub(super) fn rgb(&self) -> Option<[u8; 3]> {
        self.nums().filter(|v| v.len() == 3).map(|v| [v[0] as u8, v[1] as u8, v[2] as u8])
    }
    pub(super) fn is_ref(&self, tail: &str) -> bool {
        matches!(self, V::Ref(r) if r.rsplit('.').next() == Some(tail))
    }
}

struct Parser<'a> {
    src: &'a str,
    t: &'a [Tok],
    i: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, t: &'a [Tok]) -> Self {
        Parser { src, t, i: 0 }
    }
    fn text(&self, k: usize) -> &'a str {
        self.t.get(k).map_or("", |t| &self.src[t.s..t.e])
    }
    fn peek(&self) -> Option<&'a str> {
        (self.i < self.t.len()).then(|| self.text(self.i))
    }
    /// `a.b.c`
    fn name(&mut self) -> Option<String> {
        if self.t.get(self.i)?.k != Kind::Ident {
            return None;
        }
        let mut s = self.text(self.i).to_string();
        self.i += 1;
        while self.peek() == Some(".") && self.t.get(self.i + 1).is_some_and(|t| t.k == Kind::Ident) {
            s.push('.');
            s += self.text(self.i + 1);
            self.i += 2;
        }
        Some(s)
    }
    /// To the end of the current argument: `,` `;` or a closing bracket at this depth.
    fn skip(&mut self) {
        let mut d = 0;
        while let Some(s) = self.peek() {
            match s {
                "(" | "{" | "[" => d += 1,
                ")" | "}" | "]" if d == 0 => return,
                ")" | "}" | "]" => d -= 1,
                "," | ";" if d == 0 => return,
                _ => {}
            }
            self.i += 1;
        }
    }
    fn value(&mut self) -> V {
        let v = self.primary();
        if matches!(self.peek(), Some("," | ")" | "}" | "]" | ";") | None) {
            v
        } else {
            self.skip(); // (an operator follows: an expression, not a plain value)
            V::Other
        }
    }
    fn primary(&mut self) -> V {
        let Some(s) = self.peek() else { return V::Other };
        match s {
            "-" => {
                self.i += 1;
                match self.primary() {
                    V::Num(x) => V::Num(-x),
                    _ => V::Other,
                }
            }
            "+" => {
                self.i += 1;
                self.primary()
            }
            "{" => {
                self.i += 1;
                let mut a = vec![];
                loop {
                    match self.peek() {
                        None => break,
                        Some("}") => {
                            self.i += 1;
                            break;
                        }
                        Some(",") => {
                            self.i += 1;
                            continue;
                        }
                        _ => {}
                    }
                    let at = self.i;
                    a.push(self.value());
                    if self.i == at {
                        self.i += 1;
                    }
                }
                V::Arr(a)
            }
            _ => match self.t[self.i].k {
                Kind::Num => {
                    self.i += 1;
                    s.parse().map_or(V::Other, V::Num)
                }
                Kind::Str => {
                    self.i += 1;
                    V::Str(s[1..s.len().saturating_sub(1).max(1)].replace("\\\"", "\"").replace("\\\\", "\\"))
                }
                Kind::Ident => {
                    let n = self.name().unwrap_or_default();
                    if n == "DynamicSelect" && self.peek() == Some("(") {
                        return self.dynamic();
                    }
                    if self.peek() == Some("(") { V::Call(n, self.args()) } else { V::Ref(n) }
                }
                Kind::Punct => {
                    self.skip();
                    V::Other
                }
            },
        }
    }
    /// `(static, dynamic)` of a `DynamicSelect`: the static value, the dynamic expression's text.
    fn dynamic(&mut self) -> V {
        self.i += 1;
        let fixed = self.value();
        if self.peek() == Some(",") {
            self.i += 1;
        }
        let (from, mut depth) = (self.i, 0);
        while let Some(s) = self.peek() {
            match s {
                "(" | "{" | "[" => depth += 1,
                ")" | "}" | "]" if depth == 0 => break,
                ")" | "}" | "]" => depth -= 1,
                _ => {}
            }
            self.i += 1;
        }
        let text = if self.i > from { self.src[self.t[from].s..self.t[self.i - 1].e].to_string() } else { String::new() };
        if self.peek() == Some(")") {
            self.i += 1;
        }
        V::Dyn(Box::new(fixed), text)
    }
    /// `(a = 1, b(c = 2), ...)`: named arguments and modifications (positional ones are dropped).
    fn args(&mut self) -> Vec<(String, V)> {
        self.i += 1;
        let mut out = vec![];
        loop {
            match self.peek() {
                None => break,
                Some(")") => {
                    self.i += 1;
                    break;
                }
                Some(",") => {
                    self.i += 1;
                    continue;
                }
                _ => {}
            }
            let at = self.i;
            while matches!(self.peek(), Some("each" | "final" | "redeclare" | "replaceable")) {
                self.i += 1;
            }
            let back = self.i;
            match self.name() {
                Some(n) if self.peek() == Some("=") => {
                    self.i += 1;
                    out.push((n, self.value()));
                }
                Some(_) if self.peek() == Some("(") => {
                    self.i = back;
                    if let v @ V::Call(..) = self.value() {
                        let V::Call(n, _) = &v else { unreachable!() };
                        out.push((n.clone(), v));
                    }
                }
                _ => {
                    self.i = back;
                    self.value();
                }
            }
            if self.i == at {
                self.i += 1;
            }
        }
        out
    }
}

/// The value of an annotation (or any expression) written as text.
pub(super) fn parse_value(src: &str) -> V {
    let t = lex(src);
    Parser::new(src, &t).value()
}

// ------------------------------------------------------------------------------ placements

/// Where a component sits on the canvas: its anchor, orientation (as LTspice's: R0 … M270) and
/// size against a standard component (extent ±10: 1).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) rot: String,
    pub(super) kx: f64,
    pub(super) ky: f64,
}

const ROTS: [&str; 8] = ["R0", "R90", "R180", "R270", "M0", "M90", "M180", "M270"];

/// The images of (1,0) and (0,1) on screen.
fn orient(rot: &str) -> [i32; 4] {
    let (a, b) = xform(rot, 1, 0);
    let (c, d) = xform(rot, 0, 1);
    [a, b, c, d]
}

/// Quarter turns counter-clockwise (y up).
fn turn(q: i32, (x, y): (f64, f64)) -> (f64, f64) {
    match q.rem_euclid(4) {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    }
}

/// The screen orientation of a Modelica rotation `q` (quarter turns) after mirroring by `fx`, `fy`
/// (an extent's signs): y flipped, mirrored, turned, flipped back.
fn screen(q: i32, fx: f64, fy: f64) -> [i32; 4] {
    let img = |(x, y): (f64, f64)| {
        let (u, v) = turn(q, (fx * x, fy * -y));
        (u.round() as i32, (-v).round() as i32)
    };
    let (a, b) = img((1.0, 0.0));
    let (c, d) = img((0.0, 1.0));
    [a, b, c, d]
}

pub(super) fn place_of(tr: &V) -> Option<Place> {
    let ext = tr.get("extent")?.pts().filter(|e| e.len() == 2)?;
    let o = tr.get("origin").and_then(V::nums).filter(|v| v.len() == 2).map_or((0.0, 0.0), |v| (v[0], v[1]));
    // ponytail: rotations in quarter turns only; another angle is drawn at the nearest one
    let q = (tr.get("rotation").and_then(V::num).unwrap_or(0.0) / 90.0).round() as i32;
    let ((x1, y1), (x2, y2)) = (ext[0], ext[1]);
    let (dx, dy) = turn(q, ((x1 + x2) / 2.0, (y1 + y2) / 2.0));
    let (sx, sy) = ((x2 - x1) / 200.0, (y2 - y1) / 200.0);
    let m = screen(q, sx.signum(), sy.signum());
    let rot = ROTS.iter().find(|r| orient(r) == m)?;
    Some(Place {
        x: (K * (o.0 + dx)).round() as i32,
        y: (-K * (o.1 + dy)).round() as i32,
        rot: rot.to_string(),
        kx: (sx.abs() * 10.0 * 1e6).round() / 1e6,
        ky: (sy.abs() * 10.0 * 1e6).round() / 1e6,
    })
}

/// A number as Modelica text: `30`, `4.5`, `-0.125`.
pub(crate) fn num(v: f64) -> String {
    let v = (v * 1e6).round() / 1e6; // (no float noise in the file: 1.4, not 1.4000000000000001)
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") }
}

pub(super) fn transformation(p: &Place) -> String {
    placement("transformation", p)
}

/// A placement's call, `transformation(…)` or `iconTransformation(…)`, for `p`.
pub(super) fn placement(call: &str, p: &Place) -> String {
    let m = orient(&p.rot);
    let (q, fx) = (0..4).flat_map(|q| [(q, 1.0), (q, -1.0)]).find(|&(q, fx)| screen(q, fx, 1.0) == m).unwrap_or((0, 1.0));
    let (w, h) = (10.0 * p.kx * fx, 10.0 * p.ky);
    let rot = if q == 0 { String::new() } else { format!(", rotation = {}", q * 90) };
    format!("{call}(origin = {{{}, {}}}, extent = {{{{{}, {}}}, {{{}, {}}}}}{rot})", num(p.x as f64 / K), num(-p.y as f64 / K), num(-w), num(-h), num(w), num(h))
}

pub(super) fn points(p: &[i32]) -> String {
    let pts: Vec<String> = p.chunks(2).map(|c| format!("{{{}, {}}}", num(c[0] as f64 / K), num(-c[1] as f64 / K))).collect();
    format!("{{{}}}", pts.join(", "))
}

// -------------------------------------------------------------------------------- statements

/// What a statement of the model is to the diagram.
#[derive(Debug, PartialEq)]
pub(super) enum Sk {
    Comp,
    Conn,
    Other,
}

#[derive(Debug)]
pub(super) struct Stmt {
    pub(super) s: usize,
    pub(super) e: usize,
    pub(super) kind: Sk,
}

/// The model's statements, and where new components and connections go.
#[derive(Debug, Default)]
pub(super) struct Scan {
    pub(super) stmts: Vec<Stmt>,
    /// after the last element (or the class header): new components
    pub(super) elems_end: usize,
    /// after the last equation of the last equation section, if there is one: new connections
    pub(super) eqs_end: Option<usize>,
    /// the class annotation or `end`: where an equation section for them would go
    pub(super) tail: usize,
}

pub(super) const CLASS_KW: [&str; 8] = ["model", "block", "class", "connector", "record", "package", "function", "type"];
const CLASS_PREFIX: [&str; 11] = ["encapsulated", "partial", "final", "expandable", "pure", "impure", "operator", "replaceable", "redeclare", "inner", "outer"];

pub(super) fn scan(src: &str) -> Option<Scan> {
    let t = lex(src);
    let tx = |k: usize| t.get(k).map_or("", |t| &src[t.s..t.e]);
    let mut i = 0;
    if tx(0) == "within" {
        while i < t.len() && tx(i) != ";" {
            i += 1;
        }
        i += 1;
    }
    while CLASS_PREFIX.contains(&tx(i)) {
        i += 1;
    }
    if !matches!(tx(i), "model" | "block" | "class" | "connector" | "record") || tx(i + 2) == "=" {
        return None; // (a package, a function, a short class: no diagram of its own)
    }
    let name = tx(i + 1);
    i += 2;
    while t.get(i).is_some_and(|t| t.k == Kind::Str) || (tx(i) == "+" && t.get(i + 1).is_some_and(|t| t.k == Kind::Str)) {
        i += 1;
    }
    let mut sc = Scan { elems_end: t.get(i.saturating_sub(1)).map_or(0, |t| t.e), ..Default::default() };
    // (`public`: new components go after its elements, not into a protected section)
    let (mut eq, mut elems, mut nested, mut public) = (false, true, 0, true);
    // the end of the statement starting at k: its `;` at bracket depth 0
    let stmt_end = |mut k: usize| {
        let mut d = 0;
        while k < t.len() {
            match tx(k) {
                "(" | "{" | "[" => d += 1,
                ")" | "}" | "]" => d -= 1,
                ";" if d == 0 => return k,
                _ => {}
            }
            k += 1;
        }
        t.len() - 1
    };
    while i < t.len() {
        match tx(i) {
            "end" if tx(i + 1) == name && tx(i + 2) == ";" => {
                if sc.tail == 0 {
                    sc.tail = t[i].s; // (no class annotation)
                }
                break;
            }
            "public" | "protected" => {
                (elems, eq, public) = (true, false, tx(i) == "public");
                i += 1;
                continue;
            }
            "equation" => {
                (elems, eq) = (false, true);
                i += 1;
                continue;
            }
            "algorithm" => {
                (elems, eq) = (false, false);
                i += 1;
                continue;
            }
            "initial" if matches!(tx(i + 1), "equation" | "algorithm") => {
                (elems, eq) = (false, false);
                i += 2;
                continue;
            }
            _ => {}
        }
        let s = i;
        let mut kind = Sk::Other;
        let mut e = stmt_end(i);
        if tx(i) == "annotation" {
            sc.tail = t[i].s; // the class annotation (written last)
        } else if elems {
            let mut k = i;
            while CLASS_PREFIX.contains(&tx(k)) {
                k += 1;
            }
            if CLASS_KW.contains(&tx(k)) && tx(k + 2) != "=" {
                // a class defined inside: to its `end name;`
                let inner = tx(k + 1);
                let mut j = k + 2;
                while j < t.len() && !(tx(j) == "end" && tx(j + 1) == inner && tx(j + 2) == ";") {
                    j += 1;
                }
                e = (j + 2).min(t.len() - 1);
            } else if comp_info(&src[t[s].s..t[e].e]).is_some() {
                kind = Sk::Comp;
            }
            if public {
                sc.elems_end = t[e].e;
            }
        } else if eq {
            if nested == 0 && tx(i) == "connect" && conn_info(&src[t[s].s..t[e].e]).is_some() {
                kind = Sk::Conn;
            }
            // the blocks (for, if, when, while) opened and closed in it: one starts where an
            // equation starts (the statement's, after `then`, `loop`, `else`), not in an
            // expression (`y = if a then 1 else 2`); a connect inside one is the block's
            let (mut start, mut expr, mut k) = (true, false, s);
            while k <= e {
                match tx(k) {
                    "for" | "if" | "when" | "while" if start && !expr => (nested, start) = (nested + 1, false),
                    "end" if start && matches!(tx(k + 1), "for" | "if" | "when" | "while") => {
                        (nested, start) = (nested - 1, false);
                        k += 1;
                    }
                    "then" | "loop" | "else" if !expr => start = true,
                    // (an equation's `=`, not a comparison's: `>=`, `<=`, `==`)
                    "=" if !matches!(tx(k.wrapping_sub(1)), "<" | ">" | "=" | ":" | "~") && tx(k + 1) != "=" => (start, expr) = (false, true),
                    ";" => (start, expr) = (true, false),
                    _ => start = false,
                }
                k += 1;
            }
            sc.eqs_end = Some(t[e].e);
        }
        sc.stmts.push(Stmt { s: t[s].s, e: t[e].e, kind });
        i = e + 1;
    }
    if sc.tail == 0 {
        sc.tail = src.len();
    }
    Some(sc)
}

/// A component declaration with a placement.
#[derive(Debug)]
pub(super) struct CompInfo {
    pub(super) ty: String,
    pub(super) inst: String,
    /// bytes of the instance name
    pub(super) inst_at: (usize, usize),
    /// the modifiers' text (inside the parentheses), "" if none
    pub(super) mods: String,
    /// bytes of `(…)` after the name, or where it would go
    pub(super) mods_at: (usize, usize),
    pub(super) place: Place,
    /// bytes of `transformation(…)`
    pub(super) tr_at: (usize, usize),
    /// its parameters to estimate from data, `__fabelica(estimate(Kvs(min = 5, max = 40)))`: the
    /// text inside `estimate(…)`, "" if none
    pub(super) est: String,
    /// bytes of `estimate(…)`, and of the `__fabelica(…)` it is in (none: where the annotation closes)
    pub(super) est_at: Option<(usize, usize)>,
    pub(super) fabelica_at: Option<(usize, usize)>,
    /// the byte of the annotation's closing `)`
    pub(super) annotation_end: usize,
}

const COMP_PREFIX: [&str; 12] = ["final", "inner", "outer", "replaceable", "redeclare", "parameter", "constant", "discrete", "input", "output", "flow", "stream"];

/// The index of the `)` closing the call `name(…)` whose name is token k.
pub(super) fn call_at(src: &str, t: &[Tok], k: usize) -> Option<usize> {
    (t.get(k + 1).is_some_and(|t| &src[t.s..t.e] == "(")).then(|| matching(src, t, k + 1)).flatten()
}

/// The first token from `from` to `to` that is at bracket depth `depth` (counted from `from`) and
/// that `hit` takes: an argument of a call, of an annotation, not one nested deeper.
pub(super) fn at_depth(src: &str, t: &[Tok], from: usize, to: usize, depth: i32, hit: impl Fn(usize) -> bool) -> Option<usize> {
    let mut d = 0;
    (from..to.min(t.len())).find(|&k| {
        let ok = d == depth && hit(k);
        match &src[t[k].s..t[k].e] {
            "(" | "{" | "[" => d += 1,
            ")" | "}" | "]" => d -= 1,
            _ => {}
        }
        ok
    })
}

/// The token closing the bracket at token `k` (any of `(`, `{`, `[`; nested ones counted).
pub(super) fn matching(src: &str, t: &[Tok], k: usize) -> Option<usize> {
    let mut d = 0;
    (k..t.len()).find(|&j| {
        match &src[t[j].s..t[j].e] {
            "(" | "{" | "[" => d += 1,
            ")" | "}" | "]" => d -= 1,
            _ => {}
        }
        d == 0
    })
}

/// The names a declaration declares, drawn or not (`parameter Real W = 300, V = 2`: W, V; `Real[3] v`:
/// v; none: an extends, an import, a class, an equation, `when c then`).
pub(super) fn decl_name(st: &str) -> Vec<String> {
    decl_names(st).unwrap_or_default()
}

fn decl_names(st: &str) -> Option<Vec<String>> {
    let t = lex(st);
    let mut p = Parser::new(st, &t);
    while COMP_PREFIX.contains(&p.peek()?) {
        p.i += 1;
    }
    if KEYWORDS.contains(&p.peek()?) && !matches!(p.peek()?, "Real" | "Integer" | "Boolean" | "String") {
        return None;
    }
    p.name()?;
    // (each at the declaration's top level, first or after a comma: `[3]` and modifiers passed)
    let (mut names, mut d, mut next) = (vec![], 0, true);
    for n in &t[p.i..] {
        let w = &st[n.s..n.e];
        match w {
            "(" | "[" | "{" => d += 1,
            ")" | "]" | "}" => d -= 1,
            "," if d == 0 => next = true,
            ";" if d == 0 => break,
            _ if d == 0 && next && n.k == Kind::Ident => {
                names.push(w.to_string());
                next = false;
            }
            // (a type's name followed by anything but a name, `y = …`, `x[1] := …`: an equation, no declaration)
            _ if d == 0 && next => return None,
            _ => {}
        }
    }
    Some(names)
}

pub(super) fn comp_info(st: &str) -> Option<CompInfo> {
    let t = lex(st);
    let tx = |k: usize| t.get(k).map_or("", |t| &st[t.s..t.e]);
    let mut p = Parser::new(st, &t);
    while COMP_PREFIX.contains(&p.peek()?) {
        p.i += 1;
    }
    if matches!(p.peek()?, "extends" | "import") {
        return None;
    }
    let ty = p.name()?;
    if t.get(p.i)?.k != Kind::Ident || tx(p.i + 1) == "[" || tx(p.i) == "annotation" {
        return None; // (an array of components: not drawn)
    }
    let inst = tx(p.i).to_string();
    let inst_at = (t[p.i].s, t[p.i].e);
    let after = t[p.i].e;
    let (mods, mods_at) = match call_at(st, &t, p.i) {
        Some(j) => (st[t[p.i + 1].e..t[j].s].trim().to_string(), (t[p.i + 1].s, t[j].e)),
        None => (String::new(), (after, after)),
    };
    let a = (0..t.len()).find(|&k| tx(k) == "annotation")?;
    let pl = (a..t.len()).find(|&k| tx(k) == "Placement")?;
    let tr = (pl..t.len()).find(|&k| tx(k) == "transformation" && tx(k + 1) == "(")?;
    let end = call_at(st, &t, tr)?;
    let place = place_of(&parse_value(&st[t[tr].s..t[end].e]))?;
    let a_end = call_at(st, &t, a)?;
    // (its marks of parameters to estimate: `__fabelica(…, estimate(…))` in the annotation)
    let nm = (a..a_end).find(|&k| tx(k) == "__fabelica" && tx(k + 1) == "(").and_then(|k| Some((k, call_at(st, &t, k)?)));
    let es = nm.and_then(|(k, e)| (k..e).find(|&j| tx(j) == "estimate" && tx(j + 1) == "(").and_then(|j| Some((j, call_at(st, &t, j)?))));
    let est = es.map_or(String::new(), |(j, e)| st[t[j + 1].e..t[e].s].trim().to_string());
    Some(CompInfo { ty, inst, inst_at, mods, mods_at, place, tr_at: (t[tr].s, t[end].e), est, est_at: es.map(|(j, e)| (t[j].s, t[e].e)), fabelica_at: nm.map(|(k, e)| (t[k].s, t[e].e)), annotation_end: t[a_end].s })
}

/// A component declaration: its class, its name, where modifiers go (after its name and its array's
/// dimensions) and the text between its modifiers' parentheses where it has them (bytes of `st`).
struct Decl {
    ty: String,
    inst: String,
    after: usize,
    mods: Option<(usize, usize)>,
}

/// A component declaration's parts ([Decl]), with a placement or without one (a part a tool wrote with
/// no diagram, `Valve v1(cq = 0.2);`, an array of them by its name, `Joint n[3]`); none for a parameter,
/// a constant, a discrete variable or a variable of a built-in type.
fn decl(st: &str) -> Option<Decl> {
    let t = lex(st);
    let tx = |k: usize| t.get(k).map_or("", |t| &st[t.s..t.e]);
    let mut p = Parser::new(st, &t);
    while COMP_PREFIX.contains(&p.peek()?) {
        if matches!(p.peek()?, "parameter" | "constant" | "discrete") {
            return None;
        }
        p.i += 1;
    }
    if matches!(p.peek()?, "extends" | "import") {
        return None;
    }
    let ty = p.name()?;
    // (the type's dimensions, `Station[2] a5`: the name after them)
    if tx(p.i) == "[" {
        let mut depth = 0;
        while p.i < t.len() {
            depth += match tx(p.i) { "[" => 1, "]" => -1, _ => 0 };
            p.i += 1;
            if depth == 0 {
                break;
            }
        }
    }
    // (a keyword, `model` of a class defined inside, `Real` a built-in type's: none)
    if KEYWORDS.contains(&ty.as_str()) || t.get(p.i)?.k != Kind::Ident || tx(p.i) == "annotation" {
        return None;
    }
    let inst = tx(p.i).to_string();
    // (an array's dimensions, `[3]`: its modifiers after them)
    let mut at = p.i;
    if tx(at + 1) == "[" {
        at += 1;
        let mut depth = 0;
        while at < t.len() {
            depth += match tx(at) { "[" => 1, "]" => -1, _ => 0 };
            if depth == 0 {
                break;
            }
            at += 1;
        }
    }
    let mods = call_at(st, &t, at).map(|j| (t[at + 1].e, t[j].s));
    Some(Decl { ty, inst, after: t.get(at)?.e, mods })
}

/// A component declaration's class, name and modifiers ([decl]).
pub(super) fn comp_decl(st: &str) -> Option<(String, String, String)> {
    let d = decl(st)?;
    let mods = d.mods.map_or(String::new(), |(a, b)| st[a..b].trim().to_string());
    Some((d.ty, d.inst, mods))
}

/// Model `src` with its component `inst`'s declaration given the modifiers `set`, merged with its own as
/// [`super::linearize::with_modifiers`] merges them: the material flow's bindings of a part the diagram
/// does not draw (an array of stations, a part of no place).
pub(super) fn with_decl_modifiers(src: &str, inst: &str, set: &[(String, String)]) -> Option<String> {
    let sc = scan(src)?;
    let st = sc.stmts.iter().find(|st| decl(&src[st.s..st.e]).is_some_and(|d| d.inst == inst))?;
    let text = &src[st.s..st.e];
    let d = decl(text)?;
    let out = match d.mods {
        Some((a, b)) => format!("{}{}{}", &text[..a], with_nested(&text[a..b], set), &text[b..]),
        None => format!("{}({}){}", &text[..d.after], with_nested("", set), &text[d.after..]),
    };
    Some(format!("{}{out}{}", &src[..st.s], &src[st.e..]))
}

/// Model `src` with its inherited component `inst` given the modifiers `set` in its extends clause,
/// `extends Base(inst(…))`: a material flow's part or MQTT block of a base class the model extends,
/// the first whose base `declares` it (by the base's name as written).
pub(super) fn with_extends_modifiers(src: &str, inst: &str, set: &[(String, String)], declares: &dyn Fn(&str) -> bool) -> Option<String> {
    let sc = scan(src)?;
    // (its base's name, `P.Base`: the tokens up to its modifiers, the last one's index)
    let base = |text: &str| {
        let t = lex(text);
        let mut at = 1;
        while t.get(at + 1).is_some_and(|x| &text[x.s..x.e] == ".") {
            at += 2;
        }
        let name: String = t.get(1..=at)?.iter().map(|x| &text[x.s..x.e]).collect();
        Some((name, t, at))
    };
    let (st, (_, t, at)) = sc.stmts.iter().filter(|st| lex(&src[st.s..st.e]).first().is_some_and(|t| &src[st.s + t.s..st.s + t.e] == "extends")).find_map(|st| base(&src[st.s..st.e]).filter(|b| declares(&b.0)).map(|b| (st, b)))?;
    let text = &src[st.s..st.e];
    let merged = |mods: &str| nested_into(mods, inst, set);
    let out = match call_at(text, &t, at) {
        Some(j) => format!("{}{}{}", &text[..t[at + 1].e], merged(&text[t[at + 1].e..t[j].s]), &text[t[j].s..]),
        None => format!("{}({}){}", &text[..t.get(at)?.e], merged(""), &text[t[at].e..]),
    };
    Some(format!("{}{out}{}", &src[..st.s], &src[st.e..]))
}

/// Modifiers `mods` with `set` given inside `inst`'s own modifier, merged into one it has already, each
/// dotted key nested too (`filler.FlowCount` → `filler(FlowCount = …)`): rumoca takes no dotted name in
/// an extends clause.
fn nested_into(mods: &str, inst: &str, set: &[(String, String)]) -> String {
    let mut out: Vec<String> = top_level(mods).into_iter().map(|(a, b)| mods[a..b].trim().to_string()).collect();
    let mine = |m: &str| super::prepare::mod_parts(m).0 == inst && super::prepare::mod_parts(m).2.is_none() && m.ends_with(')');
    // (one written dotted, `filler.Volume = 2`, folded in: `filler(Volume = 2, FlowCount = …)`)
    let mut folded: Vec<(String, String)> = vec![];
    out.retain(|m| {
        let (name, head, v) = super::prepare::mod_parts(m);
        // (its prefix, `each filler.Volume = 2`, `final rx.Topic = "a"`, kept with its argument: `filler(each Volume = 2)`)
        let prefix = head.strip_suffix(name).map(str::trim).filter(|p| matches!(*p, "" | "each" | "final" | "each final" | "final each"));
        let (Some(rest), Some(prefix), Some(v)) = (name.strip_prefix(inst).and_then(|r| r.strip_prefix('.')), prefix, v) else { return true };
        if !prefix.is_empty() && rest.contains('.') {
            return true; // ponytail: `each a.b.c = 1` kept as written, its prefix two levels down not placed
        }
        folded.push((if prefix.is_empty() { rest.to_string() } else { format!("{prefix} {rest}") }, v.to_string()));
        false
    });
    folded.extend(set.iter().cloned());
    let at = out.iter().position(|m| mine(m));
    // (its modifier as written, before its brackets and in them; one for each element of an array, `each
    // filler(Volume = 2)`, its `each` taken into its arguments, `filler(each Volume = 2, …)`: the run's
    // binding an array, one value for each element, not given to each whole)
    let (mut head, mut was) = at.map_or((inst.to_string(), String::new()), |k| {
        let open = out[k].find('(').unwrap_or(out[k].len());
        (out[k][..open].trim().to_string(), out[k][open + 1..out[k].len() - 1].to_string())
    });
    if let Some(bare) = head.strip_prefix("each ") {
        was = top_level(&was).into_iter().map(|(a, b)| was[a..b].trim()).map(|x| if x.starts_with("each ") { x.to_string() } else { format!("each {x}") }).collect::<Vec<_>>().join(", ");
        head = bare.trim_start().to_string();
    }
    let inner = with_nested(&was, &folded);
    match at {
        Some(k) => out[k] = format!("{head}({inner})"),
        None => out.push(format!("{inst}({inner})")),
    }
    out.join(", ")
}

/// Modifiers `mods` with `set`, a dotted key nested into its sub-part's modifier (`filler.FlowCount` into
/// `filler(Volume = 2)`, `filler(Volume = 2, FlowCount = …)`): not the sub-part modified twice.
pub(super) fn with_nested(mods: &str, set: &[(String, String)]) -> String {
    let plain: Vec<(String, String)> = set.iter().filter(|(k, _)| !k.contains('.')).cloned().collect();
    let mut out = super::linearize::with_modifiers(mods, &plain);
    let mut heads: Vec<&str> = set.iter().filter_map(|(k, _)| k.split_once('.').map(|x| x.0)).collect();
    heads.dedup();
    for h in heads {
        let sub: Vec<(String, String)> = set.iter().filter_map(|(k, v)| Some((k.strip_prefix(h)?.strip_prefix('.')?.to_string(), v.clone()))).collect();
        out = nested_into(&out, h, &sub);
    }
    out
}

/// A `connect(a, b)` and its line.
#[derive(Debug)]
pub(super) struct ConnInfo {
    pub(super) a: String,
    pub(super) b: String,
    /// canvas points of `Line(points = …)`
    pub(super) p: Vec<i32>,
    /// bytes of the points' value, if there is one
    pub(super) pts_at: Option<(usize, usize)>,
    /// its linear analysis point (`__fabelica(analysis = "in")`): "in", "out", "loop" or none
    pub(super) ap: String,
}

pub(super) fn conn_info(st: &str) -> Option<ConnInfo> {
    let t = lex(st);
    let tx = |k: usize| t.get(k).map_or("", |t| &st[t.s..t.e]);
    if tx(0) != "connect" {
        return None;
    }
    let close = call_at(st, &t, 0)?;
    let comma = (2..close).find(|&k| tx(k) == "," && (2..k).filter(|&j| tx(j) == "[").count() == (2..k).filter(|&j| tx(j) == "]").count())?;
    let refs = |r: std::ops::Range<usize>| r.map(tx).collect::<String>();
    let (a, b) = (refs(2..comma), refs(comma + 1..close));
    let mut c = ConnInfo { a, b, p: vec![], pts_at: None, ap: String::new() };
    if let Some(k) = (close..t.len()).find(|&k| tx(k) == "analysis" && tx(k + 1) == "=" && t.get(k + 2).is_some_and(|t| t.k == Kind::Str) && (close..k).any(|j| tx(j) == "__fabelica")) {
        c.ap = tx(k + 2).trim_matches('"').to_string();
    }
    if let Some(k) = (close..t.len()).find(|&k| tx(k) == "points" && tx(k + 1) == "=" && tx(k + 2) == "{") {
        let end = matching(st, &t, k + 2)?;
        let v = parse_value(&st[t[k + 2].s..t[end].e]);
        c.p = v.pts()?.iter().flat_map(|&(x, y)| [(K * x).round() as i32, (-K * y).round() as i32]).collect();
        c.pts_at = Some((t[k + 2].s, t[end].e));
    }
    Some(c)
}


/// Modelica's own words: no names.
pub const KEYWORDS: [&str; 64] = ["algorithm", "and", "annotation", "block", "break", "class", "connect", "connector", "constant", "constrainedby", "der", "discrete", "each", "else", "elseif", "elsewhen", "encapsulated", "end", "enumeration", "equation", "expandable", "extends", "external", "false", "final", "flow", "for", "function", "if", "import", "impure", "in", "initial", "inner", "input", "loop", "model", "not", "operator", "or", "outer", "output", "package", "parameter", "partial", "protected", "public", "pure", "record", "redeclare", "replaceable", "return", "stream", "then", "time", "true", "type", "when", "while", "within", "Real", "Integer", "Boolean", "String"];


/// `text` split at its top-level commas (each part's range).
pub(super) fn top_level(text: &str) -> Vec<(usize, usize)> {
    let (mut out, mut d, mut from) = (vec![], 0, 0);
    for t in lex(text) {
        match &text[t.s..t.e] {
            "(" | "{" | "[" => d += 1,
            ")" | "}" | "]" => d -= 1,
            "," if d == 0 => {
                out.push((from, t.s));
                from = t.e;
            }
            _ => {}
        }
    }
    out.push((from, text.len()));
    out.into_iter().filter(|(a, b)| !text[*a..*b].trim().is_empty()).collect()
}
