// OpenSCAD files read by fabelica itself (fabelica#35): their language evaluated to a tree of shapes
// (shape.rs), not rendered to triangles. A cylinder stays a cylinder, a linear_extrude a 2D outline
// and a height, a difference a difference: what is exact stays exact, and the physics takes each as
// the native shape it is. The whole language: values (numbers, strings, lists, ranges, functions),
// expressions, list comprehensions, functions and modules with their arguments, children(), `for`,
// `if`, `let`, `include` and `use`, `$fn`/`$fa`/`$fs` and the other special variables (dynamic: a
// module's `$fn` reaches what it calls). 2D shapes are worked out at once (polygons with holes,
// i_overlay); 3D ones stay a tree.

use super::shape::{self, Node, Outline, Region};
use openscad_rs::{Argument, BinaryOp, Expr, ExprKind, Parameter, Statement, UnaryOp};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A file and those it includes and uses (their names are in its text: `include <…>`, `use <…>`),
/// each read and parsed once, by its path, before any is evaluated.
pub(super) struct Files {
    root: PathBuf,
    files: HashMap<PathBuf, Src>,
}

pub(super) struct Src {
    path: PathBuf,
    text: String,
    statements: Vec<Statement>,
}

impl Src {
    /// `file:line: what`, the line of a byte offset in it.
    fn at(&self, offset: usize, what: impl std::fmt::Display) -> String {
        let line = self.text[..offset.min(self.text.len())].bytes().filter(|b| *b == b'\n').count() + 1;
        format!("{}:{line}: {what}", self.path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())
    }
}

/// The file at `path` and all it includes and uses, read.
pub(super) fn read(path: &Path) -> Result<Files, String> {
    let root = std::fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut files = HashMap::new();
    load(&root, &mut files)?;
    Ok(Files { root, files })
}

/// The file at `path` and all it includes and uses, read from `text` (a look's text as the 3D view
/// has it, a test's: what it includes beside `path`).
pub(super) fn read_text(path: &Path, text: &str) -> Result<Files, String> {
    let mut files = HashMap::new();
    let src = parse(path, text.to_string())?;
    let wanted = wanted(&src.statements);
    files.insert(path.to_path_buf(), src);
    for w in wanted {
        // (one not there: left out, said where it is named (Eval::missing), as OpenSCAD warns of it and goes on)
        if let Ok(p) = resolve(path, &w) {
            load(&p, &mut files)?;
        }
    }
    Ok(Files { root: path.to_path_buf(), files })
}

fn parse(path: &Path, text: String) -> Result<Src, String> {
    let statements = match openscad_rs::parse(&text) {
        Ok(ast) => ast.statements,
        Err(e) => {
            use openscad_rs::ParseError as P;
            let at = match &e {
                P::UnexpectedToken { span, .. } | P::UnexpectedEof { span, .. } | P::Custom { span, .. } | P::InvalidToken { span } => span.offset(),
            };
            let src = Src { path: path.to_path_buf(), text, statements: vec![] };
            return Err(src.at(at, e));
        }
    };
    Ok(Src { path: path.to_path_buf(), text, statements })
}

fn load(path: &Path, files: &mut HashMap<PathBuf, Src>) -> Result<(), String> {
    if files.contains_key(path) {
        return Ok(());
    }
    let text = text_of(path)?;
    let src = parse(path, text)?;
    let wanted = wanted(&src.statements);
    files.insert(path.to_path_buf(), src);
    for w in wanted {
        if let Ok(p) = resolve(path, &w) {
            load(&p, files)?;
        }
    }
    Ok(())
}

/// An OpenSCAD file's text as the 3D view reads a look's (mo_read_looks): any encoding, its BOM off.
pub(super) fn text_of(path: &Path) -> Result<String, String> {
    // (64 MB at most, as an external shape's STL file (class_file::shape_file): a file and what it
    // includes, a Fixture's, an export's)
    if let Some(m) = std::fs::metadata(path).ok().filter(|m| m.len() > 64 << 20) {
        return Err(format!("{}: {} MB, more than the 64 MB a look may have", path.display(), m.len() >> 20));
    }
    std::fs::read(path).map(|b| super::decode(&b).trim_start_matches('\u{feff}').to_string()).map_err(|e| format!("{}: {e}", path.display()))
}

/// The files a file's statements include and use, at any depth.
fn wanted(statements: &[Statement]) -> Vec<String> {
    let mut out = vec![];
    fn walk(s: &[Statement], out: &mut Vec<String>) {
        for st in s {
            match st {
                Statement::Include { path, .. } | Statement::Use { path, .. } => out.push(path.clone()),
                Statement::ModuleDefinition { body, .. } | Statement::Block { body, .. } => walk(body, out),
                Statement::ModuleInstantiation { children, .. } => walk(children, out),
                Statement::IfElse { then_body, else_body, .. } => {
                    walk(then_body, out);
                    walk(else_body.as_deref().unwrap_or_default(), out);
                }
                _ => {}
            }
        }
    }
    walk(statements, &mut out);
    out
}

/// A file named in `include <name>` or `use <name>` of the file at `from`: beside it.
fn resolve(from: &Path, name: &str) -> Result<PathBuf, String> {
    let p = from.parent().unwrap_or(Path::new(".")).join(name);
    std::fs::canonicalize(&p).map_err(|e| format!("{}: {name}: {e}", from.display()))
}

/// What the file at `path` makes (see [evaluate]), worked out in a thread of its own with a stack
/// for a deep recursion (OpenSCAD's own goes some thousands deep).
pub(super) fn evaluate_file(path: &Path) -> Result<(Node, Vec<String>), String> {
    deep(|| evaluate(&read(path)?, &[]))
}

/// `f` in a thread of a stack for a deep recursion: a file's evaluation, and the walks over the tree
/// it makes (shape.rs's look, pieces, mass; occ.rs's solid), as deep as the calls that made it.
pub(super) fn deep<T: Send>(f: impl FnOnce() -> Result<T, String> + Send) -> Result<T, String> {
    std::thread::scope(|s| match std::thread::Builder::new().stack_size(512 << 20).spawn_scoped(s, f) {
        Ok(h) => h.join().unwrap_or_else(|_| Err("the OpenSCAD file's evaluation failed".into())),
        Err(e) => Err(e.to_string()),
    })
}

/// What `text`, a file at `path` (what it includes beside it), makes with `defines` (`L=1600`, as
/// OpenSCAD's `-D` takes them: set after its own, each its value from the place of its first, as a
/// variable set twice is), in a thread of a stack for a deep recursion.
pub(super) fn evaluate_source(path: &Path, text: &str, defines: &[String]) -> Result<(Node, Vec<String>), String> {
    let text = format!("{text}\n{}", defines.iter().map(|d| format!("{d};\n")).collect::<String>());
    deep(|| evaluate(&read_text(path, &text)?, &[]))
}

/// What a file makes: its 3D shapes in one tree (in its own units, OpenSCAD's mm), what it echoed.
/// `defines`: values for its top-level variables, as OpenSCAD's `-D` gives them.
pub(super) fn evaluate<'a>(files: &'a Files, defines: &[(String, Value<'a>)]) -> Result<(Node, Vec<String>), String> {
    let ev = Eval { files: &files.files, used: Default::default(), notes: Default::default(), depth: Cell::new(0), steps: Cell::new(0), held: Default::default(), root: Default::default(), rooting: Cell::new(false), warned: Default::default() };
    let src = &files.files[&files.root];
    let top = Scope::new(None, None, None);
    for (n, v) in [("$fn", 0.0), ("$fa", 12.0), ("$fs", 2.0), ("$t", 0.0), ("PI", std::f64::consts::PI)] {
        top.vars.borrow_mut().insert(n.into(), Value::Num(v));
    }
    top.vars.borrow_mut().insert("$preview".into(), Value::Bool(false));
    let inner = Scope::new(Some(top.clone()), Some(top), None);
    let defines: HashMap<String, Value<'a>> = defines.iter().map(|(n, v)| (n.clone(), v.clone())).collect();
    // (a define as the file's own value of it, where the file has one: what depends on it after it too)
    let geoms = ev.block(src, &src.statements, &inner, &defines)?;
    // (a `!` one: it alone, as OpenSCAD draws it)
    let geoms = ev.root.take().unwrap_or(geoms);
    let mut notes = ev.notes.take();
    let all = union(geoms, &mut notes);
    let mut said = false;
    notes.retain(|n| n != LEFT_OUT || !std::mem::replace(&mut said, true));
    match all {
        Some(Geom::D3(n)) => Ok((n, notes)),
        Some(Geom::D2(..)) => Err(format!("{}: only 2D shapes, no 3D one (a linear_extrude of them?)", src.path.display())),
        None => Ok((Node::Union(vec![]), notes)),
    }
}

/// A value of the language.
#[derive(Clone, Debug)]
pub(super) enum Value<'a> {
    Undef,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    List(Rc<Vec<Value<'a>>>),
    Range(f64, f64, f64),
    Func(Rc<Lambda<'a>>),
}

pub(super) struct Lambda<'a> {
    src: &'a Src,
    params: &'a [Parameter],
    body: &'a Expr,
    scope: Rc<Scope<'a>>,
}

impl std::fmt::Debug for Lambda<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "function")
    }
}

impl<'a> Value<'a> {
    fn truthy(&self) -> bool {
        match self {
            Value::Undef => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0 && !n.is_nan(),
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
            Value::Range(..) | Value::Func(_) => true,
        }
    }

    fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }

    /// A list's items, a range's values (none of a range of more than a million).
    fn items(&self) -> Option<Vec<Value<'a>>> {
        match self {
            Value::List(l) => Some(l.as_ref().clone()),
            Value::Range(a, s, _) => self.range_len().map(|n| (0..n).map(|i| Value::Num(a + s * i as f64)).collect()),
            _ => None,
        }
    }

    /// A range's count of values, not made (none of more than a million, as [items]): its length and
    /// one value by its index without a million allocated each time, which no step limit counts.
    fn range_len(&self) -> Option<usize> {
        let Value::Range(a, s, b) = self else { return None };
        let n = if *s == 0.0 || (b - a) / s < 0.0 { 0.0 } else { ((b - a) / s + 1e-9).floor() + 1.0 };
        (n <= 1e6).then_some(n as usize)
    }

    /// A list of numbers as f64s; None where it is not one.
    fn nums(&self) -> Option<Vec<f64>> {
        match self {
            Value::List(l) => l.iter().map(Value::num).collect(),
            _ => None,
        }
    }

    fn list(v: Vec<Value<'a>>) -> Self {
        Value::List(Rc::new(v))
    }

    fn show(&self) -> String {
        match self {
            Value::Undef => "undef".into(),
            Value::Bool(b) => b.to_string(),
            Value::Num(n) => g6(*n),
            Value::Str(s) => format!("{s:?}"),
            Value::List(l) => format!("[{}]", l.iter().map(Value::show).collect::<Vec<_>>().join(", ")),
            Value::Range(a, s, b) => format!("[{} : {} : {}]", g6(*a), g6(*s), g6(*b)),
            Value::Func(_) => "function".into(),
        }
    }

    fn text(&self) -> String {
        match self {
            Value::Str(s) => s.to_string(),
            v => v.show(),
        }
    }
}

impl PartialEq for Value<'_> {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Value::Undef, Value::Undef) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::List(a), Value::List(b)) => a == b,
            (Value::Range(a, b, c), Value::Range(d, e, f)) => (a, b, c) == (d, e, f),
            _ => false,
        }
    }
}

/// A number as OpenSCAD prints it: a whole one as such, else six significant digits (`%g`).
fn g6(n: f64) -> String {
    if n.is_nan() {
        return "nan".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "inf" } else { "-inf" }.into();
    }
    if n == 0.0 {
        return "0".into();
    }
    // (`%g`: an exponent below -4 or above 5 written as one, 1e-05; the exponent the one after
    // rounding to six digits, as C's: 999999.5 1e+06, not 1000000)
    let s = format!("{:.5e}", n);
    let (m, x) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = x.parse().unwrap_or(0);
    if !(-4..6).contains(&e) {
        let m = m.trim_end_matches('0').trim_end_matches('.');
        return format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
    }
    let s = format!("{:.*}", (5 - e).max(0) as usize, n);
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// A scope: its own variables, functions and modules; the scope it is written in (its names'),
/// the one it was called from (its `$` variables'), the files it uses, its module's children.
pub(super) struct Scope<'a> {
    vars: RefCell<HashMap<String, Value<'a>>>,
    funcs: RefCell<HashMap<String, (&'a Src, &'a [Parameter], &'a Expr)>>,
    mods: RefCell<HashMap<String, (&'a Src, &'a [Parameter], &'a [Statement])>>,
    uses: RefCell<Vec<Rc<Scope<'a>>>>,
    parent: Option<Rc<Scope<'a>>>,
    caller: Option<Rc<Scope<'a>>>,
    kids: Option<Kids<'a>>,
}

/// A module's children: the statements it was given, where they were written.
#[derive(Clone)]
struct Kids<'a> {
    src: &'a Src,
    stmts: &'a [Statement],
    scope: Rc<Scope<'a>>,
}

impl<'a> Scope<'a> {
    fn new(parent: Option<Rc<Scope<'a>>>, caller: Option<Rc<Scope<'a>>>, kids: Option<Kids<'a>>) -> Rc<Self> {
        Rc::new(Scope { vars: Default::default(), funcs: Default::default(), mods: Default::default(), uses: Default::default(), parent, caller, kids })
    }

    /// A block's own scope inside this one: its names this one's, its children this one's.
    fn inner(self: &Rc<Self>) -> Rc<Self> {
        Scope::new(Some(self.clone()), Some(self.clone()), self.kids.clone())
    }

    /// A variable: a `$` one by who called (dynamic), any other by where it is written (lexical).
    fn var(&self, n: &str) -> Option<Value<'a>> {
        if let Some(v) = self.vars.borrow().get(n) {
            return Some(v.clone());
        }
        let next = if n.starts_with('$') { self.caller.as_ref().or(self.parent.as_ref()) } else { self.parent.as_ref() };
        next.and_then(|s| s.var(n))
    }
}

fn find_mod<'a>(s: &Rc<Scope<'a>>, n: &str) -> Option<((&'a Src, &'a [Parameter], &'a [Statement]), Rc<Scope<'a>>)> {
    let mut cur = Some(s.clone());
    while let Some(c) = cur {
        if let Some(d) = c.mods.borrow().get(n) {
            return Some((*d, c.clone()));
        }
        for u in c.uses.borrow().iter() {
            if let Some(d) = u.mods.borrow().get(n) {
                return Some((*d, u.clone()));
            }
        }
        cur = c.parent.clone();
    }
    None
}

fn find_fn<'a>(s: &Rc<Scope<'a>>, n: &str) -> Option<((&'a Src, &'a [Parameter], &'a Expr), Rc<Scope<'a>>)> {
    let mut cur = Some(s.clone());
    while let Some(c) = cur {
        if let Some(d) = c.funcs.borrow().get(n) {
            return Some((*d, c.clone()));
        }
        for u in c.uses.borrow().iter() {
            if let Some(d) = u.funcs.borrow().get(n) {
                return Some((*d, u.clone()));
            }
        }
        cur = c.parent.clone();
    }
    None
}

/// What a statement makes: a 2D shape (worked out) or a 3D one (a tree).
#[derive(Clone, Debug)]
pub(super) enum Geom {
    /// its polygons, and its outline as written (exact circles)
    D2(Region, Outline),
    D3(Node),
}

/// 2D shapes' polygons and outlines apart.
fn split2(gs: Vec<Geom>) -> (Vec<Region>, Vec<Outline>) {
    gs.into_iter().filter_map(|g| if let Geom::D2(r, o) = g { Some((r, o)) } else { None }).unzip()
}

/// Several outlines as one: one itself, more their union.
fn one(mut os: Vec<Outline>, f: fn(Vec<Outline>) -> Outline) -> Outline {
    if os.len() == 1 { os.pop().unwrap() } else { f(os) }
}

/// What [union] says of 2D shapes beside 3D ones; said once a file (evaluate), not once a union of a loop.
const LEFT_OUT: &str = "2D shapes beside 3D ones left out, as OpenSCAD leaves them";

/// Shapes as one: 3D ones as their union (2D ones beside them left out, said), else the 2D ones'.
fn union(gs: Vec<Geom>, notes: &mut Vec<String>) -> Option<Geom> {
    let (d3, d2): (Vec<_>, Vec<_>) = gs.into_iter().partition(|g| matches!(g, Geom::D3(_)));
    if !d3.is_empty() {
        if !d2.is_empty() {
            notes.push(LEFT_OUT.into());
        }
        let mut nodes: Vec<Node> = d3.into_iter().filter_map(|g| if let Geom::D3(n) = g { Some(n) } else { None }).collect();
        return Some(Geom::D3(if nodes.len() == 1 { nodes.pop()? } else { Node::Union(nodes) }));
    }
    let (regions, outlines) = split2(d2);
    (!regions.is_empty()).then(|| Geom::D2(shape::union2(regions), one(outlines, Outline::Union)))
}

/// Arguments as given: positional ones in order, named ones by name.
struct Args<'a> {
    pos: Vec<Value<'a>>,
    named: Vec<(&'a str, Value<'a>)>,
}

impl<'a> Args<'a> {
    /// The argument of this name, else the positional one at `i`.
    fn get(&self, name: &str, i: usize) -> Option<Value<'a>> {
        self.named.iter().rev().find(|(n, _)| *n == name).map(|x| x.1.clone()).or_else(|| self.pos.get(i).cloned()).filter(|v| !matches!(v, Value::Undef))
    }

    fn num(&self, name: &str, i: usize) -> Option<f64> {
        self.get(name, i).and_then(|v| v.num())
    }

    fn named(&self, name: &str) -> Option<Value<'a>> {
        self.named.iter().rev().find(|(n, _)| *n == name).map(|x| x.1.clone()).filter(|v| !matches!(v, Value::Undef))
    }
}

struct Eval<'a> {
    files: &'a HashMap<PathBuf, Src>,
    /// each used file's own scope (its modules, functions, its top-level variables), once
    used: RefCell<HashMap<PathBuf, Rc<Scope<'a>>>>,
    notes: RefCell<Vec<String>>,
    depth: Cell<usize>,
    /// blocks and expressions evaluated so far (STEPS at most)
    steps: Cell<u64>,
    /// the scopes function values were made in: a function value keeps its scope, and the scope may
    /// keep it (`f = function(x) …;`), a cycle let go when the evaluation is
    held: RefCell<Vec<std::rc::Weak<Scope<'a>>>>,
    /// what the first `!` (OpenSCAD's root) made, drawn alone, without what it is in
    root: RefCell<Option<Vec<Geom>>>,
    rooting: Cell<bool>,
    /// the places (file, offset) a variable not set was said at: each once, not each time a loop
    /// goes through it (its line counted from the file's start each time)
    warned: RefCell<std::collections::HashSet<(usize, usize)>>,
}

impl Drop for Eval<'_> {
    /// The scopes reached from those function values keep and from the used files' their variables
    /// and uses let go: the cycles through them broken, not leaked with each file evaluated.
    fn drop(&mut self) {
        let mut todo: Vec<Rc<Scope<'_>>> = self.held.take().iter().filter_map(std::rc::Weak::upgrade).collect();
        todo.extend(self.used.take().into_values());
        let mut seen = std::collections::HashSet::new();
        while let Some(s) = todo.pop() {
            if !seen.insert(Rc::as_ptr(&s)) {
                continue;
            }
            s.vars.borrow_mut().clear();
            todo.append(&mut s.uses.borrow_mut());
            todo.extend(s.parent.iter().chain(&s.caller).cloned().chain(s.kids.as_ref().map(|k| k.scope.clone())));
        }
    }
}

/// Calls deeper than this: an error, not the stack overflowing.
const DEPTH: usize = 3000;

/// Blocks and expressions an evaluation goes through at most: more an error, not a look that never
/// comes and a core busy till the app ends (a recursion that branches, loops in loops), as OpenSCAD's
/// worker is given up after a minute (scad.ts).
/// ponytail: a fixed count, some tens of seconds; a cancel from the view if files that big are wanted
const STEPS: u64 = 500_000_000;

/// A size OpenSCAD makes a shape of: a number above 0 (a cube of a side of 0 or less, a cylinder of
/// a height of 0 or less, a negative radius: nothing, not the shape turned inside out).
fn positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}

/// A point's index in a polyhedron's face or a polygon's path: one below 0 or not a number none it
/// has (usize::MAX, said there), not point 0 as the cast would have it.
fn index(i: f64) -> usize {
    if i >= 0.0 { i as usize } else { usize::MAX }
}

/// A sphere's or a rotate_extrude's corners at most: more an error, not allocated (aborting the app).
const CORNERS: usize = 2_000_000;

impl<'a> Eval<'a> {
    /// A block's statements (its includes' in their place): its modules, functions and the files it
    /// uses first, then its variables in order, then what it makes.
    fn block(&self, src: &'a Src, stmts: &'a [Statement], scope: &Rc<Scope<'a>>, defines: &HashMap<String, Value<'a>>) -> Result<Vec<Geom>, String> {
        self.step(src, stmts.first().map_or(0, |st| st.span().start))?;
        let items = self.prepare(src, stmts, scope, defines)?;
        let mut out = vec![];
        for (s, st) in &items {
            out.extend(self.statement(s, st, scope)?);
        }
        Ok(out)
    }

    /// A block's modules, functions, used files and variables set in `scope`; its statements (its
    /// includes' in their place).
    fn prepare(&self, src: &'a Src, stmts: &'a [Statement], scope: &Rc<Scope<'a>>, defines: &HashMap<String, Value<'a>>) -> Result<Vec<(&'a Src, &'a Statement)>, String> {
        let mut items: Vec<(&'a Src, &'a Statement)> = vec![];
        self.flat(src, stmts, &mut items, 0)?;
        for (s, st) in &items {
            match st {
                Statement::ModuleDefinition { name, params, body, .. } => _ = scope.mods.borrow_mut().insert(name.clone(), (*s, params.as_slice(), body.as_slice())),
                Statement::FunctionDefinition { name, params, body, .. } => _ = scope.funcs.borrow_mut().insert(name.clone(), (*s, params.as_slice(), body)),
                Statement::Use { path, span } if resolve(&s.path, path).is_err() => self.missing(s, span.start, path),
                Statement::Use { path, span } => {
                    let used = self.used(s, path).map_err(|e| s.at(span.start, e))?;
                    scope.uses.borrow_mut().push(used);
                }
                _ => {}
            }
        }
        for (name, s, expr) in assignments(&items) {
            let v = match defines.get(name) {
                Some(v) => v.clone(),
                None => self.expr(s, expr, scope)?,
            };
            scope.vars.borrow_mut().insert(name.to_string(), v);
        }
        Ok(items)
    }

    /// `stmts` with each `include <…>` the included file's statements, each bare `{ … }` its own (no
    /// scope of its own in OpenSCAD: `{ a = 45; } rotate(a) …` turns by 45).
    fn flat(&self, src: &'a Src, stmts: &'a [Statement], out: &mut Vec<(&'a Src, &'a Statement)>, depth: usize) -> Result<(), String> {
        for st in stmts {
            if let Statement::Block { body, .. } = st {
                self.flat(src, body, out, depth)?;
            } else if let Statement::Include { path, span } = st {
                if depth > 50 {
                    return Err(src.at(span.start, "includes nested more than 50 deep (a file including itself?)"));
                }
                match resolve(&src.path, path).ok().and_then(|p| self.files.get(&p)) {
                    Some(f) => self.flat(f, &f.statements, out, depth + 1)?,
                    None => self.missing(src, span.start, path),
                }
            } else {
                out.push((src, st));
            }
        }
        Ok(())
    }

    /// An `include` or `use` of a file not there: said once, left out, as OpenSCAD warns of it and
    /// goes on (a part drawn without it, a Fixture's run not stopped).
    fn missing(&self, src: &Src, at: usize, name: &str) {
        let n = src.at(at, format!("{name}: no such file beside it, left out"));
        let mut notes = self.notes.borrow_mut();
        if !notes.contains(&n) {
            notes.push(n);
        }
    }

    /// A used file's scope: its modules and functions, its own variables for them.
    fn used(&self, src: &'a Src, name: &str) -> Result<Rc<Scope<'a>>, String> {
        let p = resolve(&src.path, name)?;
        if let Some(s) = self.used.borrow().get(&p) {
            return Ok(s.clone());
        }
        let f = self.files.get(&p).ok_or_else(|| format!("{name}: not read"))?;
        let top = Scope::new(None, None, None);
        for (n, v) in [("$fn", 0.0), ("$fa", 12.0), ("$fs", 2.0), ("$t", 0.0), ("PI", std::f64::consts::PI)] {
            top.vars.borrow_mut().insert(n.into(), Value::Num(v));
        }
        let scope = Scope::new(Some(top.clone()), Some(top), None);
        self.used.borrow_mut().insert(p, scope.clone());
        let mut items = vec![];
        self.flat(f, &f.statements, &mut items, 0)?;
        for (s, st) in &items {
            match st {
                Statement::ModuleDefinition { name, params, body, .. } => _ = scope.mods.borrow_mut().insert(name.clone(), (*s, params.as_slice(), body.as_slice())),
                Statement::FunctionDefinition { name, params, body, .. } => _ = scope.funcs.borrow_mut().insert(name.clone(), (*s, params.as_slice(), body)),
                Statement::Use { path, span } if resolve(&s.path, path).is_err() => self.missing(s, span.start, path),
                Statement::Use { path, span } => {
                    let u = self.used(s, path).map_err(|e| s.at(span.start, e))?;
                    scope.uses.borrow_mut().push(u);
                }
                _ => {}
            }
        }
        for (name, s, expr) in assignments(&items) {
            let v = self.expr(s, expr, &scope)?;
            scope.vars.borrow_mut().insert(name.to_string(), v);
        }
        Ok(scope)
    }

    fn statement(&self, s: &'a Src, st: &'a Statement, scope: &Rc<Scope<'a>>) -> Result<Vec<Geom>, String> {
        match st {
            Statement::ModuleInstantiation { .. } => self.instance(s, st, scope),
            Statement::IfElse { condition, then_body, else_body, .. } => {
                let body = if self.expr(s, condition, scope)?.truthy() { then_body.as_slice() } else { else_body.as_deref().unwrap_or_default() };
                self.block(s, body, &scope.inner(), &HashMap::new())
            }
            Statement::Block { body, .. } => self.block(s, body, &scope.inner(), &HashMap::new()),
            _ => Ok(vec![]),
        }
    }

    fn args(&self, s: &'a Src, args: &'a [Argument], scope: &Rc<Scope<'a>>) -> Result<Args<'a>, String> {
        let mut out = Args { pos: vec![], named: vec![] };
        for a in args {
            let v = self.expr(s, &a.value, scope)?;
            match &a.name {
                Some(n) => out.named.push((n.as_str(), v)),
                None => out.pos.push(v),
            }
        }
        Ok(out)
    }

    /// Parameters bound in `call`: given ones, by position or name, then defaults (in `call`: one
    /// may name another before it); `$` arguments as `call`'s own; others not its parameters ignored.
    fn bind(&self, s: &'a Src, params: &'a [Parameter], args: &Args<'a>, call: &Rc<Scope<'a>>) -> Result<(), String> {
        for (i, p) in params.iter().enumerate() {
            let given = args.named.iter().rev().find(|(n, _)| *n == p.name).map(|x| x.1.clone()).or_else(|| args.pos.get(i).cloned());
            let v = match (given, &p.default) {
                (Some(v), _) => v,
                (None, Some(d)) => self.expr(s, d, call)?,
                (None, None) => Value::Undef,
            };
            call.vars.borrow_mut().insert(p.name.clone(), v);
        }
        for (n, v) in &args.named {
            if n.starts_with('$') {
                call.vars.borrow_mut().insert(n.to_string(), v.clone());
            }
        }
        Ok(())
    }

    /// One more step of the evaluation (STEPS at most).
    fn step(&self, s: &Src, at: usize) -> Result<(), String> {
        let n = self.steps.get() + 1;
        if n > STEPS {
            return Err(s.at(at, format!("more than {STEPS} steps evaluated (a recursion that branches, loops in loops?)")));
        }
        self.steps.set(n);
        Ok(())
    }

    fn deeper(&self, s: &'a Src, at: usize) -> Result<(), String> {
        let d = self.depth.get() + 1;
        if d > DEPTH {
            return Err(s.at(at, format!("calls nested more than {DEPTH} deep (a recursion without its end?)")));
        }
        self.depth.set(d);
        Ok(())
    }

    /// A module instantiation: a built-in one's shape, a module's, or a `for`, `let`, `echo`,
    /// `assert`, `children` of the language.
    fn instance(&self, s: &'a Src, st: &'a Statement, scope: &Rc<Scope<'a>>) -> Result<Vec<Geom>, String> {
        let Statement::ModuleInstantiation { name, args, children, modifiers, span } = st else { return Ok(vec![]) };
        // (`*` left out; `%` drawn as background only, no part of the shape)
        if modifiers.disable || modifiers.background {
            return Ok(vec![]);
        }
        // (`!`: the first one's shapes all that is drawn, not moved by what it is in, as OpenSCAD's root)
        if modifiers.root && !self.rooting.get() && self.root.borrow().is_none() {
            self.rooting.set(true);
            let g = self.instance(s, st, scope);
            self.rooting.set(false);
            *self.root.borrow_mut() = Some(g?);
            return Ok(vec![]);
        }
        let at = span.start;
        let err = |e: String| if e.contains(".scad:") { e } else { s.at(at, e) };
        match name.as_str() {
            "for" | "intersection_for" => {
                let mut runs: Vec<Vec<Geom>> = vec![];
                self.each(s, args, 0, &scope.inner(), &mut |sc| {
                    runs.push(self.block(s, children, sc, &HashMap::new())?);
                    Ok(())
                })?;
                if name == "for" {
                    return Ok(runs.into_iter().flatten().collect());
                }
                let mut notes = vec![];
                let mut nodes = vec![];
                let (mut regions, mut outlines) = (vec![], vec![]);
                for r in runs {
                    match union(r, &mut notes) {
                        Some(Geom::D3(n)) => nodes.push(n),
                        Some(Geom::D2(r, o)) => (regions.push(r), outlines.push(o)).1,
                        None => {}
                    }
                }
                self.notes.borrow_mut().extend(notes);
                // (of one run: that run, as a difference or an intersection of one child)
                return Ok(if nodes.len() == 1 { vec![Geom::D3(nodes.remove(0))] } else if !nodes.is_empty() { vec![Geom::D3(Node::Intersection(nodes))] } else if !regions.is_empty() { vec![Geom::D2(shape::intersection2(regions), one(outlines, Outline::Intersection))] } else { vec![] });
            }
            "let" => {
                let inner = scope.inner();
                for a in args {
                    let v = self.expr(s, &a.value, &inner)?;
                    inner.vars.borrow_mut().insert(a.name.clone().unwrap_or_default(), v);
                }
                return self.block(s, children, &inner, &HashMap::new());
            }
            "echo" => {
                let a = self.args(s, args, scope)?;
                let line = s.at(at, format!("ECHO: {}", a.pos.iter().map(Value::show).chain(a.named.iter().map(|(n, v)| format!("{n} = {}", v.show()))).collect::<Vec<_>>().join(", ")));
                self.notes.borrow_mut().push(line);
                return self.block(s, children, &scope.inner(), &HashMap::new());
            }
            "assert" => {
                let a = self.args(s, args, scope)?;
                if !a.get("condition", 0).is_some_and(|v| v.truthy()) {
                    return Err(s.at(at, format!("assertion failed{}", a.get("message", 1).map(|m| format!(": {}", m.text())).unwrap_or_default())));
                }
                return self.block(s, children, &scope.inner(), &HashMap::new());
            }
            "children" => {
                let Some(k) = scope.kids.clone() else { return Ok(vec![]) };
                let a = self.args(s, args, scope)?;
                let sc = Scope::new(Some(k.scope.clone()), Some(scope.clone()), k.scope.kids.clone());
                // (the children: what makes a shape among them, a bare block's and an include's in their
                // place; their variables theirs)
                let kids: Vec<_> = self.prepare(k.src, k.stmts, &sc, &HashMap::new())?.into_iter().filter(|x| child(x.1)).collect();
                let pick: Vec<usize> = match a.get("index", 0) {
                    None => (0..kids.len()).collect(),
                    // (one below 0: none, as OpenSCAD's out of its bounds, not the first)
                    Some(Value::Num(i)) => if i >= 0.0 { vec![i as usize] } else { vec![] },
                    Some(v) => v.items().unwrap_or_default().iter().filter_map(|x| x.num()).filter(|i| *i >= 0.0).map(|i| i as usize).collect(),
                };
                let mut out = vec![];
                for i in pick {
                    if let Some((xs, x)) = kids.get(i) {
                        out.extend(self.statement(xs, x, &sc)?);
                    }
                }
                return Ok(out);
            }
            _ => {}
        }
        let a = self.args(s, args, scope)?;
        // (a built-in's `$fn = 64` its own, for its shape and its children)
        let call = scope.inner();
        for (n, v) in &a.named {
            if n.starts_with('$') {
                call.vars.borrow_mut().insert(n.to_string(), v.clone());
            }
        }
        if let Some(((ms, params, body), def)) = find_mod(scope, name) {
            self.deeper(s, at)?;
            let callee = Scope::new(Some(def), Some(scope.clone()), Some(Kids { src: s, stmts: children, scope: scope.clone() }));
            self.bind(ms, params, &a, &callee)?;
            let mut items = vec![];
            self.flat(s, children, &mut items, 0)?;
            callee.vars.borrow_mut().insert("$children".into(), Value::Num(items.iter().filter(|x| child(x.1)).count() as f64));
            let r = self.block(ms, body, &callee, &HashMap::new());
            self.depth.set(self.depth.get() - 1);
            return r;
        }
        let kids = || -> Result<Option<Geom>, String> {
            let g = self.block(s, children, &call, &HashMap::new())?;
            let mut notes = vec![];
            let u = union(g, &mut notes);
            self.notes.borrow_mut().extend(notes);
            Ok(u)
        };
        let all = || -> Result<Vec<Option<Geom>>, String> {
            // (each child its own: a difference's first and the rest, one of nothing too (a `for` of
            // none, a module, a block, an `else` that draws nothing: a difference's first still, as
            // OpenSCAD's); an `if` of no branch taken and a `*` or `%` one no child; their variables set
            // first)
            let mut out = vec![];
            for (xs, x) in self.prepare(s, children, &call, &HashMap::new())? {
                if !child(x) || matches!(x, Statement::ModuleInstantiation { modifiers, .. } if modifiers.disable || modifiers.background) {
                    continue;
                }
                // (its condition evaluated once: an `echo()` in it said once)
                let g = match x {
                    Statement::IfElse { condition, then_body, else_body: None, .. } => {
                        if !self.expr(xs, condition, &call)?.truthy() {
                            continue;
                        }
                        self.block(xs, then_body, &call.inner(), &HashMap::new())?
                    }
                    _ => self.statement(xs, x, &call)?,
                };
                let mut notes = vec![];
                out.push(union(g, &mut notes));
                self.notes.borrow_mut().extend(notes);
            }
            Ok(out)
        };
        let fr = |r: f64| fragments(r, &call);
        let g: Option<Geom> = match name.as_str() {
            "cube" => {
                let size = match a.get("size", 0) {
                    Some(Value::Num(n)) => [n; 3],
                    Some(v) => v.nums().filter(|v| v.len() == 3).map(|v| [v[0], v[1], v[2]]).ok_or_else(|| err("cube: size a number or [x, y, z]".into()))?,
                    None => [1.0; 3],
                };
                let n = Node::Cube(size);
                if !size.iter().all(|x| positive(*x)) {
                    return Ok(vec![]);
                }
                Some(Geom::D3(if a.get("center", 1).is_some_and(|v| v.truthy()) { Node::Transform(shape::translation([-size[0] / 2.0, -size[1] / 2.0, -size[2] / 2.0]), Box::new(n)) } else { n }))
            }
            "sphere" => {
                let r = a.num("d", usize::MAX).map(|d| d / 2.0).or(a.num("r", 0)).unwrap_or(1.0);
                if !positive(r) {
                    return Ok(vec![]);
                }
                // (its rings times their corners bounded, not only $fn: a sphere of $fn = 1e5 not
                // allocated, which would abort the app)
                let n = fr(r);
                if n.div_ceil(2).saturating_mul(n) > CORNERS {
                    return Err(err(format!("sphere: {n} corners a ring, more than {CORNERS} in all ($fn, $fa, $fs)")));
                }
                Some(Geom::D3(Node::Sphere { r, n }))
            }
            "cylinder" => {
                let h = a.num("h", 0).unwrap_or(1.0);
                let r = a.num("d", usize::MAX).map(|d| d / 2.0).or(a.num("r", usize::MAX)).unwrap_or(1.0);
                let r1 = a.num("d1", usize::MAX).map(|d| d / 2.0).or(a.num("r1", 1)).unwrap_or(r);
                let r2 = a.num("d2", usize::MAX).map(|d| d / 2.0).or(a.num("r2", 2)).unwrap_or(r);
                if !(positive(h) && r1.is_finite() && r2.is_finite() && r1 >= 0.0 && r2 >= 0.0 && (r1 > 0.0 || r2 > 0.0)) {
                    return Ok(vec![]);
                }
                let n = Node::Cylinder { h, r1, r2, n: fr(r1.max(r2)) };
                Some(Geom::D3(if a.get("center", 3).is_some_and(|v| v.truthy()) { Node::Transform(shape::translation([0.0, 0.0, -h / 2.0]), Box::new(n)) } else { n }))
            }
            "polyhedron" => {
                let points: Vec<[f64; 3]> = a.get("points", 0).and_then(|v| v.items()).unwrap_or_default().iter().map(|p| p.nums().filter(|p| p.len() == 3).map(|p| [p[0], p[1], p[2]])).collect::<Option<_>>().ok_or_else(|| err("polyhedron: points [[x, y, z], …]".into()))?;
                // (an index below 0 or not a number one it does not have, said below, not point 0)
                let faces: Vec<Vec<usize>> = a.get("faces", 1).or(a.named("triangles")).and_then(|v| v.items()).unwrap_or_default().iter().map(|f| f.nums().map(|f| f.iter().map(|i| index(*i)).collect())).collect::<Option<_>>().ok_or_else(|| err("polyhedron: faces [[i, j, k, …], …]".into()))?;
                if faces.iter().flatten().any(|i| *i >= points.len()) {
                    return Err(err("polyhedron: a face names a point it does not have".into()));
                }
                // (a point of 0/0 or 1/0: said here, as a polygon's, not NaN corners in the look and the physics)
                if points.iter().flatten().any(|x| !x.is_finite()) {
                    return Err(err("polyhedron: a point not a finite number (0/0, 1/0)".into()));
                }
                Some(Geom::D3(Node::Polyhedron { points, faces }))
            }
            "square" => {
                let size = match a.get("size", 0) {
                    Some(Value::Num(n)) => [n; 2],
                    Some(v) => v.nums().filter(|v| v.len() == 2).map(|v| [v[0], v[1]]).ok_or_else(|| err("square: size a number or [x, y]".into()))?,
                    None => [1.0; 2],
                };
                if !size.iter().all(|x| positive(*x)) {
                    return Ok(vec![]);
                }
                let (x0, y0) = if a.get("center", 1).is_some_and(|v| v.truthy()) { (-size[0] / 2.0, -size[1] / 2.0) } else { (0.0, 0.0) };
                let r: Region = vec![vec![vec![[x0, y0], [x0 + size[0], y0], [x0 + size[0], y0 + size[1]], [x0, y0 + size[1]]]]];
                Some(Geom::D2(r.clone(), Outline::Polygons(r)))
            }
            "circle" => {
                let r = a.num("d", usize::MAX).map(|d| d / 2.0).or(a.num("r", 0)).unwrap_or(1.0);
                let n = fr(r);
                let poly: Region = if positive(r) { vec![vec![(0..n).map(|i| { let t = (360.0 * i as f64 / n as f64).to_radians(); [r * t.cos(), r * t.sin()] }).collect()]] } else { vec![] };
                // (one of fewer than shape::ROUND corners its polygon: a triangle, a square, a hexagon,
                // meant as such)
                Some(Geom::D2(poly.clone(), if positive(r) && n >= shape::ROUND { Outline::Circle([0.0, 0.0], r) } else { Outline::Polygons(poly) }))
            }
            "polygon" => {
                let points: Vec<[f64; 2]> = a.get("points", 0).and_then(|v| v.items()).unwrap_or_default().iter().map(|p| p.nums().filter(|p| p.len() >= 2).map(|p| [p[0], p[1]])).collect::<Option<_>>().ok_or_else(|| err("polygon: points [[x, y], …]".into()))?;
                // (a point of 0/0 or 1/0: said here, not a panic in the 2D booleans without a line)
                if points.iter().flatten().any(|x| !x.is_finite()) {
                    return Err(err("polygon: a point not a finite number (0/0, 1/0)".into()));
                }
                let paths: Vec<Vec<usize>> = match a.get("paths", 1) {
                    Some(v) => v.items().unwrap_or_default().iter().map(|p| p.nums().map(|p| p.iter().map(|i| index(*i)).collect())).collect::<Option<_>>().ok_or_else(|| err("polygon: paths [[i, j, …], …]".into()))?,
                    None => vec![(0..points.len()).collect()],
                };
                if paths.iter().flatten().any(|i| *i >= points.len()) {
                    return Err(err("polygon: a path names a point it does not have".into()));
                }
                let r = shape::even_odd(paths.iter().map(|p| p.iter().map(|i| points[*i]).collect()).collect());
                Some(Geom::D2(r.clone(), Outline::Polygons(r)))
            }
            "translate" | "rotate" | "scale" | "mirror" | "multmatrix" => {
                let m = match name.as_str() {
                    "translate" => {
                        let v = a.get("v", 0).and_then(|v| v.nums()).unwrap_or_default();
                        shape::translation([v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(0.0)])
                    }
                    "rotate" => match a.get("a", 0) {
                        Some(Value::Num(t)) => match a.get("v", 1).and_then(|v| v.nums()).filter(|v| v.len() == 3) {
                            Some(v) => shape::rotation_about([v[0], v[1], v[2]], t),
                            None => shape::rotation_xyz([0.0, 0.0, t]),
                        },
                        Some(v) => {
                            let v = v.nums().unwrap_or_default();
                            shape::rotation_xyz([v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(0.0)])
                        }
                        None => shape::IDENTITY,
                    },
                    "scale" => match a.get("v", 0) {
                        Some(Value::Num(k)) => shape::scaling([k, k, k]),
                        Some(v) => {
                            let v = v.nums().unwrap_or_default();
                            shape::scaling([v.first().copied().unwrap_or(1.0), v.get(1).copied().unwrap_or(1.0), v.get(2).copied().unwrap_or(1.0)])
                        }
                        None => shape::IDENTITY,
                    },
                    "mirror" => {
                        // (none given, or none of two or three numbers: across x, as OpenSCAD's)
                        let v = a.get("v", 0).and_then(|v| v.nums()).filter(|v| v.len() == 2 || v.len() == 3).unwrap_or_else(|| vec![1.0, 0.0, 0.0]);
                        shape::mirroring([v[0], v[1], v.get(2).copied().unwrap_or(0.0)])
                    }
                    _ => {
                        let rows = a.get("m", 0).and_then(|v| v.items()).unwrap_or_default();
                        let mut m = shape::IDENTITY;
                        for (i, r) in rows.iter().take(4).enumerate() {
                            for (j, x) in r.nums().ok_or_else(|| err("multmatrix: m a matrix of numbers".into()))?.into_iter().take(4).enumerate() {
                                m[i][j] = x;
                            }
                        }
                        m
                    }
                };
                // (a number of 0/0 or 1/0 in it: said here, not a panic in the 2D booleans or a body
                // nowhere in the physics)
                if m.iter().flatten().any(|x| !x.is_finite()) {
                    return Err(err(format!("{name}: a number not finite (0/0, 1/0)")));
                }
                match kids()? {
                    Some(Geom::D3(n)) => Some(Geom::D3(Node::Transform(m, Box::new(n)))),
                    Some(Geom::D2(r, o)) => {
                        let t = shape::transform2(&r, &m);
                        let exact = o.transformed(&m).unwrap_or_else(|| Outline::Polygons(t.clone()));
                        Some(Geom::D2(t, exact))
                    }
                    None => None,
                }
            }
            "union" | "group" | "render" => kids()?,
            "color" => {
                // (its alpha: the colour's fourth number, `color("red", 0.5)`'s second argument over it)
                let c = a.get("c", 0).and_then(|v| color(&v)).map(|c| match a.num("alpha", 1) {
                    Some(al) => [c[0], c[1], c[2], al as f32],
                    None => c,
                });
                match (kids()?, c) {
                    (Some(Geom::D3(n)), Some(c)) => Some(Geom::D3(Node::Color(c, Box::new(n)))),
                    (g, _) => g,
                }
            }
            "difference" | "intersection" | "hull" | "minkowski" => {
                let parts = all()?;
                // (a difference whose first child is nothing, an intersection with nothing: nothing, as
                // OpenSCAD's, not the next child in the first's place)
                let nothing = match name.as_str() {
                    "difference" => parts.first().is_some_and(Option::is_none),
                    "intersection" => parts.iter().any(Option::is_none),
                    _ => false,
                };
                let parts: Vec<Geom> = parts.into_iter().flatten().collect();
                // (2D or 3D by its first child that makes something, as OpenSCAD's: the others of the
                // other kind left out, not a cutter of a 2D first child taken for its base)
                if nothing {
                    None
                } else if matches!(parts.first(), Some(Geom::D3(_))) {
                    let mut nodes: Vec<Node> = parts.into_iter().filter_map(|g| if let Geom::D3(n) = g { Some(n) } else { None }).collect();
                    Some(Geom::D3(match name.as_str() {
                        // (one child, the others none (`if (holes) …` off): itself, as OpenSCAD has it,
                        // not cut in slabs as a difference, a polyhedron in it no error)
                        "difference" | "intersection" if nodes.len() == 1 => nodes.remove(0),
                        "difference" => Node::Difference(nodes),
                        "intersection" => Node::Intersection(nodes),
                        "hull" => Node::Hull(nodes),
                        _ => Node::Minkowski(nodes),
                    }))
                } else {
                    let (regions, outlines) = split2(parts);
                    (!regions.is_empty()).then_some(()).map(|_| match name.as_str() {
                        "difference" => Ok((shape::difference2(regions), Outline::Difference(outlines))),
                        "intersection" => Ok((shape::intersection2(regions), Outline::Intersection(outlines))),
                        "hull" => Ok({
                            let r = shape::hull2(&regions);
                            (r.clone(), Outline::Hull(outlines, r))
                        }),
                        _ => shape::minkowski2(&regions).map(|r| (r.clone(), Outline::Polygons(r))).map_err(err),
                    }).transpose()?.map(|(r, o)| Geom::D2(r, o))
                }
            }
            "offset" => match kids()? {
                Some(Geom::D2(..)) if [a.num("r", 0), a.num("delta", 1)].into_iter().flatten().any(|x| !x.is_finite()) => {
                    return Err(err("offset: r or delta not a finite number (0/0, 1/0)".into()));
                }
                Some(Geom::D2(r, o)) => {
                    let chamfer = a.get("chamfer", 2).is_some_and(|v| v.truthy());
                    // (OpenSCAD's order, `offset(r, delta, chamfer)`; r where both are given)
                    match (a.num("r", 0), a.num("delta", 1)) {
                        (Some(radius), _) => {
                            let g = shape::offset2(&r, radius, shape::Join::Round(fr(radius.abs())));
                            Some(Geom::D2(g.clone(), Outline::Offset(Box::new(o), radius, true, r, g)))
                        }
                        (None, Some(d)) if !chamfer => {
                            let g = shape::offset2(&r, d, shape::Join::Miter);
                            Some(Geom::D2(g.clone(), Outline::Offset(Box::new(o), d, false, r, g)))
                        }
                        (None, Some(d)) => {
                            let g = shape::offset2(&r, d, shape::Join::Chamfer);
                            Some(Geom::D2(g.clone(), Outline::Polygons(g)))
                        }
                        // (neither: r = 1, as OpenSCAD's offset() of no argument, not the shape as it is)
                        (None, None) => {
                            let g = shape::offset2(&r, 1.0, shape::Join::Round(fr(1.0)));
                            Some(Geom::D2(g.clone(), Outline::Offset(Box::new(o), 1.0, true, r, g)))
                        }
                    }
                }
                Some(Geom::D3(_)) => return Err(err("offset: of 2D shapes only".into())),
                None => None,
            },
            "linear_extrude" => {
                let v = a.get("v", usize::MAX).and_then(|v| v.nums());
                // (along a slanted v, sheared: said, not drawn straight up)
                if v.as_ref().is_some_and(|v| v.iter().take(2).any(|x| *x != 0.0)) {
                    return Err(err("linear_extrude along a slanted v: not yet (fabelica#35)".into()));
                }
                let h = a.num("height", 0).or_else(|| v.and_then(|v| v.get(2).copied())).unwrap_or(100.0);
                let twist = a.num("twist", usize::MAX).unwrap_or(0.0);
                let scale = a.get("scale", usize::MAX);
                if twist != 0.0 || scale.as_ref().is_some_and(|s| s.num() != Some(1.0) && s.nums() != Some(vec![1.0, 1.0])) {
                    return Err(err("linear_extrude with a twist or a scale: not yet (fabelica#35)".into()));
                }
                match kids()? {
                    Some(Geom::D2(..)) if !positive(h) => None,
                    Some(Geom::D2(region, outline)) => {
                        let n = Node::Extrude { region, h, outline };
                        // (`center` by its name: OpenSCAD's second argument is `v`)
                        Some(Geom::D3(if a.named("center").is_some_and(|v| v.truthy()) { Node::Transform(shape::translation([0.0, 0.0, -h / 2.0]), Box::new(n)) } else { n }))
                    }
                    Some(Geom::D3(_)) => return Err(err("linear_extrude: of 2D shapes only".into())),
                    None => None,
                }
            }
            "rotate_extrude" => {
                let angle = a.num("angle", usize::MAX).unwrap_or(360.0).clamp(-360.0, 360.0);
                match kids()? {
                    Some(Geom::D2(..)) if !positive(angle.abs()) => None,
                    Some(Geom::D2(region, outline)) => {
                        let r = region.iter().flatten().flatten().map(|p| p[0].abs()).fold(0.0, f64::max);
                        // (a point on the axis comes back from the 2D booleans' snapping some 1e-8 of the shape's
                        // size off it, to either side: that is on it)
                        let tol = 1e-6 * r.max(1.0);
                        if region.iter().flatten().flatten().any(|p| p[0] < -tol) && region.iter().flatten().flatten().any(|p| p[0] > tol) {
                            return Err(err("rotate_extrude: a shape on both sides of the y axis".into()));
                        }
                        let n = ((fr(r) as f64 * angle.abs() / 360.0).ceil() as usize).max(if angle.abs() >= 360.0 { 3 } else { 1 });
                        // (its steps times its outline's corners bounded, as a sphere's)
                        if n.saturating_mul(region.iter().flatten().map(Vec::len).sum()) > CORNERS {
                            return Err(err(format!("rotate_extrude: {n} steps of its outline, more than {CORNERS} corners in all ($fn, $fa, $fs)")));
                        }
                        // (from `start`: OpenSCAD's 180 where no angle is given, its corners from the
                        // -x axis (an odd $fn's not those from +x), else 0)
                        let start = a.num("start", usize::MAX).unwrap_or(if a.num("angle", usize::MAX).is_none() { 180.0 } else { 0.0 });
                        let n = Node::Revolve { region, angle, n, outline };
                        Some(Geom::D3(if start != 0.0 { Node::Transform(shape::rotation_xyz([0.0, 0.0, start]), Box::new(n)) } else { n }))
                    }
                    Some(Geom::D3(_)) => return Err(err("rotate_extrude: of 2D shapes only".into())),
                    None => None,
                }
            }
            "import" => {
                let f = a.get("file", 0).map(|v| v.text()).ok_or_else(|| err("import: file".into()))?;
                if !f.to_lowercase().ends_with(".stl") {
                    return Err(err(format!("import({f:?}): only STL files yet (fabelica#35)")));
                }
                let p = s.path.parent().unwrap_or(Path::new(".")).join(&f);
                // (64 MB at most, as a look's STL file (flow::scad_look))
                if let Some(m) = std::fs::metadata(&p).ok().filter(|m| m.len() > 64 << 20) {
                    return Err(err(format!("{f}: {} MB, more than the 64 MB a look may have", m.len() >> 20)));
                }
                let bytes = std::fs::read(&p).map_err(|e| err(format!("{f}: {e}")))?;
                // (a corner of nan or inf said by stl_triangles, at this line)
                let tris = super::flow::stl_triangles(&bytes).map_err(|e| err(format!("{f}: {e}")))?;
                let points: Vec<[f64; 3]> = tris.iter().flatten().map(|v| [v.x as f64, v.y as f64, v.z as f64]).collect();
                Some(Geom::D3(Node::Polyhedron { faces: (0..tris.len()).map(|k| vec![3 * k, 3 * k + 1, 3 * k + 2]).collect(), points }))
            }
            "text" | "surface" | "projection" | "resize" | "roof" => return Err(err(format!("{name}(): not yet (fabelica#35)"))),
            _ => return Err(err(format!("{name}: no such module"))),
        };
        Ok(g.into_iter().collect())
    }

    /// A `for`'s variables, each over its values in turn, the innermost last; `f` for each.
    fn each(&self, s: &'a Src, args: &'a [Argument], i: usize, scope: &Rc<Scope<'a>>, f: &mut dyn FnMut(&Rc<Scope<'a>>) -> Result<(), String>) -> Result<(), String> {
        let Some(a) = args.get(i) else { return f(scope) };
        let v = self.expr(s, &a.value, scope)?;
        let items = match &v {
            Value::Str(t) => t.chars().map(|c| Value::Str(c.to_string().into())).collect(),
            Value::Undef => vec![],
            // (a range of more than a million values: said, not gone through once as itself)
            Value::Range(..) => v.items().ok_or_else(|| s.at(a.value.span.start, "a range of more than a million values"))?,
            v => v.items().unwrap_or_else(|| vec![v.clone()]),
        };
        for x in items {
            let sc = scope.inner();
            sc.vars.borrow_mut().insert(a.name.clone().unwrap_or_default(), x);
            self.each(s, args, i + 1, &sc, f)?;
        }
        Ok(())
    }

    fn expr(&self, s: &'a Src, e: &'a Expr, scope: &Rc<Scope<'a>>) -> Result<Value<'a>, String> {
        self.step(s, e.span.start)?;
        let err = |m: String| s.at(e.span.start, m);
        Ok(match &e.kind {
            ExprKind::Number(n) => Value::Num(*n),
            ExprKind::String(t) => Value::Str(t.as_str().into()),
            ExprKind::BoolTrue => Value::Bool(true),
            ExprKind::BoolFalse => Value::Bool(false),
            ExprKind::Undef => Value::Undef,
            ExprKind::Identifier(n) => match scope.var(n) {
                Some(v) => v,
                None if n.starts_with('$') => Value::Undef,
                None => match find_fn(scope, n) {
                    // (a function's name as a value: the function)
                    Some(((fs, params, body), def)) => self.lambda(fs, params, body, def),
                    None => {
                        if self.warned.borrow_mut().insert((s as *const Src as usize, e.span.start)) {
                            self.notes.borrow_mut().push(s.at(e.span.start, format!("{n}: no such variable (undef)")));
                        }
                        Value::Undef
                    }
                },
            },
            ExprKind::UnaryOp { op, operand } => {
                let v = self.expr(s, operand, scope)?;
                match op {
                    UnaryOp::Not => Value::Bool(!v.truthy()),
                    UnaryOp::Plus => v,
                    UnaryOp::Negate => neg(&v),
                    UnaryOp::BinaryNot => v.num().map(|n| Value::Num(!(n as i64) as f64)).unwrap_or(Value::Undef),
                }
            }
            ExprKind::BinaryOp { op, left, right } => {
                let l = self.expr(s, left, scope)?;
                match op {
                    BinaryOp::LogicalAnd => return Ok(Value::Bool(l.truthy() && self.expr(s, right, scope)?.truthy())),
                    BinaryOp::LogicalOr => return Ok(Value::Bool(l.truthy() || self.expr(s, right, scope)?.truthy())),
                    _ => {}
                }
                let r = self.expr(s, right, scope)?;
                binary(*op, &l, &r)
            }
            ExprKind::Ternary { condition, then_expr, else_expr } => {
                if self.expr(s, condition, scope)?.truthy() { self.expr(s, then_expr, scope)? } else { self.expr(s, else_expr, scope)? }
            }
            ExprKind::FunctionCall { callee, args } => {
                // (`is_undef(x)` of a variable not set: true, not said as one, as OpenSCAD's)
                if let (ExprKind::Identifier(n), [x]) = (&callee.kind, &args[..]) {
                    if let (true, None, ExprKind::Identifier(v)) = (n == "is_undef", &x.name, &x.value.kind) {
                        if find_fn(scope, n).is_none() && scope.var(n).is_none() {
                            let set = scope.var(v).map_or_else(|| find_fn(scope, v).is_some(), |x| !matches!(x, Value::Undef));
                            return Ok(Value::Bool(!set));
                        }
                    }
                }
                let a = self.args(s, args, scope)?;
                if let ExprKind::Identifier(n) = &callee.kind {
                    if let Some(((fs, params, body), def)) = find_fn(scope, n) {
                        return self.call(s, e.span.start, fs, params, body, def, &a, scope);
                    }
                    if let Some(v) = scope.var(n) {
                        if let Value::Func(l) = v {
                            return self.call(s, e.span.start, l.src, l.params, l.body, l.scope.clone(), &a, scope);
                        }
                    }
                    if let Some(v) = self.builtin(n, &a, scope).map_err(err)? {
                        return Ok(v);
                    }
                    return Err(err(format!("{n}: no such function")));
                }
                match self.expr(s, callee, scope)? {
                    Value::Func(l) => self.call(s, e.span.start, l.src, l.params, l.body, l.scope.clone(), &a, scope)?,
                    v => return Err(err(format!("{} called: not a function", v.show()))),
                }
            }
            ExprKind::Index { object, index } => {
                let o = self.expr(s, object, scope)?;
                let i = self.expr(s, index, scope)?;
                match (o, i.num()) {
                    (Value::List(l), Some(i)) if i >= 0.0 => l.get(i as usize).cloned().unwrap_or(Value::Undef),
                    (Value::Str(t), Some(i)) if i >= 0.0 => t.chars().nth(i as usize).map(|c| Value::Str(c.to_string().into())).unwrap_or(Value::Undef),
                    (r @ Value::Range(a, s, _), Some(i)) if i >= 0.0 => r.range_len().filter(|n| (i as usize) < *n).map_or(Value::Undef, |_| Value::Num(a + s * (i as usize) as f64)),
                    _ => Value::Undef,
                }
            }
            ExprKind::MemberAccess { object, member } => {
                let o = self.expr(s, object, scope)?;
                let i = match member.as_str() {
                    "x" => 0,
                    "y" => 1,
                    "z" => 2,
                    _ => return Ok(Value::Undef),
                };
                match o {
                    Value::List(l) => l.get(i).cloned().unwrap_or(Value::Undef),
                    _ => Value::Undef,
                }
            }
            ExprKind::Vector(items) => {
                let mut out = vec![];
                for x in items {
                    self.element(s, x, scope, &mut out)?;
                }
                Value::list(out)
            }
            ExprKind::Range { start, step, end } => {
                let a = self.expr(s, start, scope)?.num();
                let b = self.expr(s, end, scope)?.num();
                let st = match step {
                    Some(x) => self.expr(s, x, scope)?.num(),
                    None => Some(1.0),
                };
                match (a, st, b) {
                    // (`[10 : 0]`, no step given: from 0 to 10, as OpenSCAD has had it)
                    (Some(a), Some(st), Some(b)) if step.is_none() && b < a => Value::Range(b, st, a),
                    (Some(a), Some(st), Some(b)) => Value::Range(a, st, b),
                    _ => Value::Undef,
                }
            }
            ExprKind::Let { assignments, body } => {
                let sc = scope.inner();
                for a in assignments {
                    let v = self.expr(s, &a.value, &sc)?;
                    sc.vars.borrow_mut().insert(a.name.clone().unwrap_or_default(), v);
                }
                self.expr(s, body, &sc)?
            }
            ExprKind::Assert { args, body } => {
                let a = self.args(s, args, scope)?;
                if !a.get("condition", 0).is_some_and(|v| v.truthy()) {
                    return Err(err(format!("assertion failed{}", a.get("message", 1).map(|m| format!(": {}", m.text())).unwrap_or_default())));
                }
                match body {
                    Some(b) => self.expr(s, b, scope)?,
                    None => Value::Undef,
                }
            }
            ExprKind::Echo { args, body } => {
                let a = self.args(s, args, scope)?;
                self.notes.borrow_mut().push(s.at(e.span.start, format!("ECHO: {}", a.pos.iter().map(Value::show).chain(a.named.iter().map(|(n, v)| format!("{n} = {}", v.show()))).collect::<Vec<_>>().join(", "))));
                match body {
                    Some(b) => self.expr(s, b, scope)?,
                    None => Value::Undef,
                }
            }
            ExprKind::AnonymousFunction { params, body } => self.lambda(s, params, body, scope.clone()),
            ExprKind::LcFor { .. } | ExprKind::LcForC { .. } | ExprKind::LcIf { .. } | ExprKind::LcLet { .. } | ExprKind::LcEach { .. } => {
                let mut out = vec![];
                self.element(s, e, scope, &mut out)?;
                Value::list(out)
            }
        })
    }

    /// A list's element: a value, or a list comprehension's (`for`, `if`, `let`, `each`) values.
    fn element(&self, s: &'a Src, e: &'a Expr, scope: &Rc<Scope<'a>>, out: &mut Vec<Value<'a>>) -> Result<(), String> {
        match &e.kind {
            ExprKind::LcFor { assignments, body } => {
                self.each(s, assignments, 0, scope, &mut |sc| self.element(s, body, sc, out))?;
            }
            ExprKind::LcForC { init, condition, update, body } => {
                let sc = scope.inner();
                for a in init {
                    let v = self.expr(s, &a.value, &sc)?;
                    sc.vars.borrow_mut().insert(a.name.clone().unwrap_or_default(), v);
                }
                let mut n = 0;
                while self.expr(s, condition, &sc)?.truthy() {
                    n += 1;
                    if n > 1_000_000 {
                        return Err(s.at(e.span.start, "a for(;;) of more than a million steps"));
                    }
                    self.element(s, body, &sc.inner(), out)?;
                    let next: Vec<(String, Value<'a>)> = update.iter().map(|a| Ok((a.name.clone().unwrap_or_default(), self.expr(s, &a.value, &sc)?))).collect::<Result<_, String>>()?;
                    for (n, v) in next {
                        sc.vars.borrow_mut().insert(n, v);
                    }
                }
            }
            ExprKind::LcIf { condition, then_expr, else_expr } => {
                if self.expr(s, condition, scope)?.truthy() {
                    self.element(s, then_expr, scope, out)?;
                } else if let Some(x) = else_expr {
                    self.element(s, x, scope, out)?;
                }
            }
            ExprKind::LcLet { assignments, body } => {
                let sc = scope.inner();
                for a in assignments {
                    let v = self.expr(s, &a.value, &sc)?;
                    sc.vars.borrow_mut().insert(a.name.clone().unwrap_or_default(), v);
                }
                self.element(s, body, &sc, out)?;
            }
            ExprKind::LcEach { body } => match self.expr(s, body, scope)? {
                Value::Str(t) => out.extend(t.chars().map(|c| Value::Str(c.to_string().into()))),
                v @ Value::Range(..) => out.extend(v.items().ok_or_else(|| s.at(e.span.start, "a range of more than a million values"))?),
                v => out.extend(v.items().unwrap_or_else(|| vec![v.clone()])),
            },
            _ => out.push(self.expr(s, e, scope)?),
        }
        Ok(())
    }

    /// A function value, its scope held to be let go with the evaluation (Eval's drop).
    fn lambda(&self, src: &'a Src, params: &'a [Parameter], body: &'a Expr, scope: Rc<Scope<'a>>) -> Value<'a> {
        self.held.borrow_mut().push(Rc::downgrade(&scope));
        Value::Func(Rc::new(Lambda { src, params, body, scope }))
    }

    #[allow(clippy::too_many_arguments)]
    fn call(&self, s: &'a Src, at: usize, fs: &'a Src, params: &'a [Parameter], body: &'a Expr, def: Rc<Scope<'a>>, a: &Args<'a>, caller: &Rc<Scope<'a>>) -> Result<Value<'a>, String> {
        self.deeper(s, at)?;
        let sc = Scope::new(Some(def), Some(caller.clone()), None);
        self.bind(fs, params, a, &sc)?;
        let r = self.expr(fs, body, &sc);
        self.depth.set(self.depth.get() - 1);
        r
    }

    /// A built-in function's value; None where there is none of that name.
    fn builtin(&self, n: &str, a: &Args<'a>, scope: &Rc<Scope<'a>>) -> Result<Option<Value<'a>>, String> {
        let x = |i: usize| a.pos.get(i).and_then(Value::num);
        let math = |f: fn(f64) -> f64| Ok(Some(x(0).map(|v| Value::Num(f(v))).unwrap_or(Value::Undef)));
        let arc = |f: fn(f64) -> f64| Ok(Some(x(0).map(|v| Value::Num(f(v).to_degrees())).unwrap_or(Value::Undef)));
        match n {
            "abs" => math(f64::abs),
            "sign" => math(|v| if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 }),
            "floor" => math(f64::floor),
            "ceil" => math(f64::ceil),
            "round" => math(f64::round),
            "sqrt" => math(f64::sqrt),
            "exp" => math(f64::exp),
            "ln" => math(f64::ln),
            "log" => Ok(Some(match (x(0), x(1)) {
                (Some(b), Some(v)) => Value::Num(v.ln() / b.ln()),
                (Some(v), None) => Value::Num(v.log10()),
                _ => Value::Undef,
            })),
            "pow" => Ok(Some(match (x(0), x(1)) {
                (Some(b), Some(e)) => Value::Num(b.powf(e)),
                _ => Value::Undef,
            })),
            "sin" => math(sin_deg),
            // (`+ 0.0`: cos(90) 0, not -0; tan(90) inf)
            "cos" => math(|v| sin_deg(v + 90.0) + 0.0),
            "tan" => math(|v| sin_deg(v) / (sin_deg(v + 90.0) + 0.0)),
            "asin" => arc(f64::asin),
            "acos" => arc(f64::acos),
            "atan" => arc(f64::atan),
            "atan2" => Ok(Some(match (x(0), x(1)) {
                (Some(y), Some(xx)) => Value::Num(y.atan2(xx).to_degrees()),
                _ => Value::Undef,
            })),
            "min" | "max" => {
                // (one list: its items; one number: itself, as OpenSCAD's)
                let vals: Vec<f64> = if a.pos.len() == 1 { a.pos[0].items().map(|v| v.iter().filter_map(Value::num).collect()).unwrap_or_else(|| a.pos[0].num().into_iter().collect()) } else { a.pos.iter().filter_map(Value::num).collect() };
                let f = if n == "min" { f64::min } else { f64::max };
                Ok(Some(vals.into_iter().reduce(f).map(Value::Num).unwrap_or(Value::Undef)))
            }
            "norm" => Ok(Some(a.pos.first().and_then(Value::nums).map(|v| Value::Num(v.iter().map(|x| x * x).sum::<f64>().sqrt())).unwrap_or(Value::Undef))),
            "cross" => Ok(Some(match (a.pos.first().and_then(Value::nums), a.pos.get(1).and_then(Value::nums)) {
                (Some(u), Some(v)) if u.len() == 3 && v.len() == 3 => Value::list(vec![Value::Num(u[1] * v[2] - u[2] * v[1]), Value::Num(u[2] * v[0] - u[0] * v[2]), Value::Num(u[0] * v[1] - u[1] * v[0])]),
                (Some(u), Some(v)) if u.len() == 2 && v.len() == 2 => Value::Num(u[0] * v[1] - u[1] * v[0]),
                _ => Value::Undef,
            })),
            "len" => Ok(Some(match a.pos.first() {
                Some(Value::List(l)) => Value::Num(l.len() as f64),
                Some(Value::Str(t)) => Value::Num(t.chars().count() as f64),
                Some(r @ Value::Range(..)) => r.range_len().map_or(Value::Undef, |n| Value::Num(n as f64)),
                _ => Value::Undef,
            })),
            "concat" => Ok(Some(Value::list(a.pos.iter().flat_map(|v| match v {
                Value::List(l) => l.as_ref().clone(),
                v => vec![v.clone()],
            }).collect()))),
            "lookup" => {
                let (Some(k), Some(t)) = (x(0).filter(|k| k.is_finite()), a.pos.get(1).and_then(Value::items)) else { return Ok(Some(Value::Undef)) };
                let t: Vec<(f64, f64)> = t.iter().filter_map(|p| p.nums().filter(|p| p.len() >= 2).map(|p| (p[0], p[1]))).collect();
                let Some(&(p0, v0)) = t.first() else { return Ok(Some(Value::Undef)) };
                // (OpenSCAD's: the nearest key at or below k and at or above it, in any order, a table
                // written downward too)
                let ((mut lo, mut lv), (mut hi, mut hv)) = ((p0, v0), (p0, v0));
                for &(p, v) in &t[1..] {
                    if p <= k && (p > lo || lo > k) {
                        (lo, lv) = (p, v);
                    }
                    if p >= k && (p < hi || hi < k) {
                        (hi, hv) = (p, v);
                    }
                }
                Ok(Some(Value::Num(if k <= lo {
                    hv
                } else if k >= hi {
                    lv
                } else {
                    let f = (k - lo) / (hi - lo);
                    hv * f + lv * (1.0 - f)
                })))
            }
            "str" => Ok(Some(Value::Str(a.pos.iter().map(Value::text).collect::<String>().into()))),
            "chr" => Ok(Some(Value::Str(a.pos.iter().flat_map(|v| v.items().unwrap_or_else(|| vec![v.clone()])).filter_map(|v| v.num()).filter_map(|c| char::from_u32(c as u32)).collect::<String>().into()))),
            "ord" => Ok(Some(match a.pos.first() {
                Some(Value::Str(t)) if t.chars().count() == 1 => Value::Num(t.chars().next().map(|c| c as u32 as f64).unwrap_or(0.0)),
                _ => Value::Undef,
            })),
            "is_undef" => Ok(Some(Value::Bool(matches!(a.pos.first(), None | Some(Value::Undef))))),
            "is_num" => Ok(Some(Value::Bool(matches!(a.pos.first(), Some(Value::Num(v)) if !v.is_nan())))),
            "is_bool" => Ok(Some(Value::Bool(matches!(a.pos.first(), Some(Value::Bool(_)))))),
            "is_string" => Ok(Some(Value::Bool(matches!(a.pos.first(), Some(Value::Str(_)))))),
            "is_list" => Ok(Some(Value::Bool(matches!(a.pos.first(), Some(Value::List(_)))))),
            "is_function" => Ok(Some(Value::Bool(matches!(a.pos.first(), Some(Value::Func(_)))))),
            "version" => Ok(Some(Value::list(vec![Value::Num(2021.0), Value::Num(1.0), Value::Num(0.0)]))),
            "version_num" => Ok(Some(Value::Num(20210100.0))),
            "rands" => {
                let (Some(lo), Some(hi), Some(k)) = (x(0), x(1), x(2)) else { return Ok(Some(Value::Undef)) };
                // (more than a million: said, not allocated, which would abort the app, as a range's)
                if k > 1e6 {
                    return Err("rands: more than a million values".into());
                }
                // (a seed's numbers the same each run; none given: 0)
                let mut seed = x(3).unwrap_or(0.0).to_bits() ^ 0x9e37_79b9_7f4a_7c15;
                Ok(Some(Value::list((0..k.max(0.0) as usize).map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    Value::Num(lo + (hi - lo) * (seed >> 11) as f64 / (1u64 << 53) as f64)
                }).collect())))
            }
            "search" => Ok(Some(search(a))),
            "parent_module" | "$parent_modules" => Ok(Some(Value::Undef)),
            _ => {
                let _ = scope;
                Ok(None)
            }
        }
    }
}

/// Whether a statement is a module's child (`children()`, `$children`): one that makes shapes; a `*`
/// one none, as OpenSCAD's parser drops it (`m() { *cube(1); sphere(1); }`: children(0) the sphere).
fn child(st: &Statement) -> bool {
    match st {
        Statement::ModuleInstantiation { modifiers, .. } => !modifiers.disable,
        Statement::IfElse { .. } => true,
        _ => false,
    }
}

/// A block's variables in the order they are set, as OpenSCAD sets them: one set twice in it its
/// last value, at the place of its first (`a = 1; b = a; a = 2;`: b is 2).
fn assignments<'a>(items: &[(&'a Src, &'a Statement)]) -> Vec<(&'a str, &'a Src, &'a Expr)> {
    let mut out: Vec<(&'a str, &'a Src, &'a Expr)> = vec![];
    for (s, st) in items {
        if let Statement::Assignment { name, expr, .. } = st {
            match out.iter_mut().find(|x| x.0 == name) {
                Some(x) => (x.1, x.2) = (*s, expr),
                None => out.push((name, *s, expr)),
            }
        }
    }
    out
}

/// A colour as `color()` takes it: [r, g, b(, a)] of 0 to 1, a name of SVG's, `#rgb`, `#rrggbb`
/// (sRGB, 0 to 1; its alpha left out); none of one it does not know.
fn color(v: &Value<'_>) -> Option<[f32; 4]> {
    if let Some(n) = v.nums().filter(|n| n.len() >= 3) {
        return Some([n[0] as f32, n[1] as f32, n[2] as f32, n.get(3).map_or(1.0, |a| *a as f32)]);
    }
    let Value::Str(t) = v else { return None };
    let t = t.trim().to_ascii_lowercase();
    // (#rgb, #rgba, #rrggbb, #rrggbbaa: its alpha its last digits)
    let hex: String = match t.strip_prefix('#') {
        // (hex digits only: `#a€` none, not its bytes cut in a character)
        Some(h) if !h.bytes().all(|b| b.is_ascii_hexdigit()) => return None,
        Some(h) if h.len() == 3 || h.len() == 4 => h.chars().map(|c| c.to_string().repeat(2)).collect(),
        Some(h) if h.len() == 6 || h.len() == 8 => h.to_string(),
        Some(_) => return None,
        None => SVG_COLORS.split(',').find_map(|e| e.split_once(':').filter(|(n, _)| *n == t).map(|x| x.1.to_string()))?,
    };
    let x = u32::from_str_radix(&hex[..6], 16).ok()?;
    let a = if hex.len() == 8 { u8::from_str_radix(&hex[6..], 16).ok()? as f32 / 255.0 } else { 1.0 };
    Some([(x >> 16 & 255) as f32 / 255.0, (x >> 8 & 255) as f32 / 255.0, (x & 255) as f32 / 255.0, a])
}

/// SVG's colour names, as OpenSCAD's `color("silver")` takes them.
const SVG_COLORS: &str = "aliceblue:f0f8ff,antiquewhite:faebd7,aqua:00ffff,aquamarine:7fffd4,azure:f0ffff,beige:f5f5dc,bisque:ffe4c4,black:000000,blanchedalmond:ffebcd,blue:0000ff,blueviolet:8a2be2,brown:a52a2a,burlywood:deb887,cadetblue:5f9ea0,chartreuse:7fff00,chocolate:d2691e,coral:ff7f50,cornflowerblue:6495ed,cornsilk:fff8dc,crimson:dc143c,cyan:00ffff,darkblue:00008b,darkcyan:008b8b,darkgoldenrod:b8860b,darkgray:a9a9a9,darkgreen:006400,darkgrey:a9a9a9,darkkhaki:bdb76b,darkmagenta:8b008b,darkolivegreen:556b2f,darkorange:ff8c00,darkorchid:9932cc,darkred:8b0000,darksalmon:e9967a,darkseagreen:8fbc8f,darkslateblue:483d8b,darkslategray:2f4f4f,darkslategrey:2f4f4f,darkturquoise:00ced1,darkviolet:9400d3,deeppink:ff1493,deepskyblue:00bfff,dimgray:696969,dimgrey:696969,dodgerblue:1e90ff,firebrick:b22222,floralwhite:fffaf0,forestgreen:228b22,fuchsia:ff00ff,gainsboro:dcdcdc,ghostwhite:f8f8ff,gold:ffd700,goldenrod:daa520,gray:808080,grey:808080,green:008000,greenyellow:adff2f,honeydew:f0fff0,hotpink:ff69b4,indianred:cd5c5c,indigo:4b0082,ivory:fffff0,khaki:f0e68c,lavender:e6e6fa,lavenderblush:fff0f5,lawngreen:7cfc00,lemonchiffon:fffacd,lightblue:add8e6,lightcoral:f08080,lightcyan:e0ffff,lightgoldenrodyellow:fafad2,lightgray:d3d3d3,lightgreen:90ee90,lightgrey:d3d3d3,lightpink:ffb6c1,lightsalmon:ffa07a,lightseagreen:20b2aa,lightskyblue:87cefa,lightslategray:778899,lightslategrey:778899,lightsteelblue:b0c4de,lightyellow:ffffe0,lime:00ff00,limegreen:32cd32,linen:faf0e6,magenta:ff00ff,maroon:800000,mediumaquamarine:66cdaa,mediumblue:0000cd,mediumorchid:ba55d3,mediumpurple:9370db,mediumseagreen:3cb371,mediumslateblue:7b68ee,mediumspringgreen:00fa9a,mediumturquoise:48d1cc,mediumvioletred:c71585,midnightblue:191970,mintcream:f5fffa,mistyrose:ffe4e1,moccasin:ffe4b5,navajowhite:ffdead,navy:000080,oldlace:fdf5e6,olive:808000,olivedrab:6b8e23,orange:ffa500,orangered:ff4500,orchid:da70d6,palegoldenrod:eee8aa,palegreen:98fb98,paleturquoise:afeeee,palevioletred:db7093,papayawhip:ffefd5,peachpuff:ffdab9,peru:cd853f,pink:ffc0cb,plum:dda0dd,powderblue:b0e0e6,purple:800080,rebeccapurple:663399,red:ff0000,rosybrown:bc8f8f,royalblue:4169e1,saddlebrown:8b4513,salmon:fa8072,sandybrown:f4a460,seagreen:2e8b57,seashell:fff5ee,sienna:a0522d,silver:c0c0c0,skyblue:87ceeb,slateblue:6a5acd,slategray:708090,slategrey:708090,snow:fffafa,springgreen:00ff7f,steelblue:4682b4,tan:d2b48c,teal:008080,thistle:d8bfd8,tomato:ff6347,turquoise:40e0d0,violet:ee82ee,wheat:f5deb3,white:ffffff,whitesmoke:f5f5f5,yellow:ffff00,yellowgreen:9acd32";

/// `search(match, in, num_returns = 1, index_col = 0)`, as OpenSCAD has it.
fn search<'a>(a: &Args<'a>) -> Value<'a> {
    let (Some(m), Some(t)) = (a.pos.first(), a.pos.get(1)) else { return Value::Undef };
    let num = a.get("num_returns_per_match", 2).and_then(|v| v.num()).unwrap_or(1.0) as usize;
    let col = a.get("index_col_num", 3).and_then(|v| v.num()).unwrap_or(0.0) as usize;
    let table: Vec<Value<'a>> = match t {
        Value::Str(s) => s.chars().map(|c| Value::Str(c.to_string().into())).collect(),
        v => v.items().unwrap_or_default(),
    };
    let key = |row: &Value<'a>| match row {
        Value::List(l) => l.get(col).cloned().unwrap_or(Value::Undef),
        v => v.clone(),
    };
    let find = |x: &Value<'a>| -> Vec<Value<'a>> {
        let hits = table.iter().enumerate().filter(|(_, r)| key(r) == *x).map(|(i, _)| Value::Num(i as f64));
        if num == 0 { hits.collect() } else { hits.take(num).collect() }
    };
    match m {
        Value::Num(_) => {
            let h = find(m);
            if num == 1 { h.into_iter().next().map(|v| Value::list(vec![v])).unwrap_or(Value::list(vec![])) } else { Value::list(h) }
        }
        Value::Str(s) => Value::list(s.chars().map(|c| {
            let h = find(&Value::Str(c.to_string().into()));
            if num == 1 { h.into_iter().next().unwrap_or(Value::list(vec![])) } else { Value::list(h) }
        }).collect()),
        Value::List(l) => Value::list(l.iter().map(|x| {
            let h = find(x);
            if num == 1 { h.into_iter().next().unwrap_or(Value::list(vec![])) } else { Value::list(h) }
        }).collect()),
        _ => Value::Undef,
    }
}

fn neg<'a>(v: &Value<'a>) -> Value<'a> {
    match v {
        Value::Num(n) => Value::Num(-n),
        Value::List(l) => Value::list(l.iter().map(neg).collect()),
        _ => Value::Undef,
    }
}

/// A binary operator's value, as OpenSCAD has it: on numbers, element-wise on lists of the same
/// length, a list times a number, the dot product and the matrix products.
fn binary<'a>(op: BinaryOp, l: &Value<'a>, r: &Value<'a>) -> Value<'a> {
    use BinaryOp as B;
    let num = |f: fn(f64, f64) -> f64| match (l, r) {
        (Value::Num(a), Value::Num(b)) => Value::Num(f(*a, *b)),
        _ => Value::Undef,
    };
    let cmp = |f: fn(std::cmp::Ordering) -> bool| match (l, r) {
        (Value::Num(a), Value::Num(b)) => a.partial_cmp(b).map(|o| Value::Bool(f(o))).unwrap_or(Value::Bool(false)),
        (Value::Str(a), Value::Str(b)) => Value::Bool(f(a.cmp(b))),
        (Value::Bool(a), Value::Bool(b)) => Value::Bool(f(a.cmp(b))),
        _ => Value::Bool(false),
    };
    let bits = |f: fn(i64, i64) -> i64| match (l, r) {
        (Value::Num(a), Value::Num(b)) => Value::Num(f(*a as i64, *b as i64) as f64),
        _ => Value::Undef,
    };
    match op {
        B::Add | B::Subtract => match (l, r) {
            (Value::Num(a), Value::Num(b)) => Value::Num(if op == B::Add { a + b } else { a - b }),
            // (lists of two lengths: the shorter's, as OpenSCAD adds them; `[x, y, z] + [5, 0]` 2D)
            (Value::List(a), Value::List(b)) => Value::list(a.iter().zip(b.iter()).map(|(x, y)| binary(op, x, y)).collect()),
            _ => Value::Undef,
        },
        B::Multiply => match (l, r) {
            (Value::Num(a), Value::Num(b)) => Value::Num(a * b),
            (Value::List(a), Value::Num(_)) => Value::list(a.iter().map(|x| binary(op, x, r)).collect()),
            (Value::Num(_), Value::List(b)) => Value::list(b.iter().map(|x| binary(op, l, x)).collect()),
            (Value::List(a), Value::List(b)) => {
                let vec = |l: &Rc<Vec<Value<'a>>>| l.iter().map(Value::num).collect::<Option<Vec<f64>>>();
                let mat = |l: &Rc<Vec<Value<'a>>>| l.iter().map(Value::nums).collect::<Option<Vec<Vec<f64>>>>().filter(|m| !m.is_empty() && m.iter().all(|r| r.len() == m[0].len()));
                match (vec(a), vec(b), mat(a), mat(b)) {
                    (Some(u), Some(v), _, _) if u.len() == v.len() => Value::Num(u.iter().zip(&v).map(|(x, y)| x * y).sum()),
                    (_, Some(v), Some(m), _) if m[0].len() == v.len() => Value::list(m.iter().map(|row| Value::Num(row.iter().zip(&v).map(|(x, y)| x * y).sum())).collect()),
                    (Some(u), _, _, Some(m)) if m.len() == u.len() => Value::list((0..m[0].len()).map(|j| Value::Num((0..u.len()).map(|i| u[i] * m[i][j]).sum())).collect()),
                    (_, _, Some(p), Some(q)) if p[0].len() == q.len() => Value::list(p.iter().map(|row| Value::list((0..q[0].len()).map(|j| Value::Num((0..q.len()).map(|k| row[k] * q[k][j]).sum())).collect())).collect()),
                    _ => Value::Undef,
                }
            }
            _ => Value::Undef,
        },
        B::Divide => match (l, r) {
            (Value::Num(a), Value::Num(b)) => Value::Num(a / b),
            (Value::List(a), Value::Num(_)) => Value::list(a.iter().map(|x| binary(op, x, r)).collect()),
            (Value::Num(_), Value::List(b)) => Value::list(b.iter().map(|x| binary(op, l, x)).collect()),
            _ => Value::Undef,
        },
        B::Modulo => num(|a, b| a % b),
        B::Exponent => num(f64::powf),
        B::Equal => Value::Bool(l == r),
        B::NotEqual => Value::Bool(l != r),
        B::Less => cmp(|o| o.is_lt()),
        B::LessEqual => cmp(|o| o.is_le()),
        B::Greater => cmp(|o| o.is_gt()),
        B::GreaterEqual => cmp(|o| o.is_ge()),
        B::BitwiseOr => bits(|a, b| a | b),
        B::BitwiseAnd => bits(|a, b| a & b),
        B::ShiftLeft => bits(|a, b| a << b.clamp(0, 63)),
        B::ShiftRight => bits(|a, b| a >> b.clamp(0, 63)),
        B::LogicalAnd => Value::Bool(l.truthy() && r.truthy()),
        B::LogicalOr => Value::Bool(l.truthy() || r.truthy()),
    }
}

/// The sine of degrees as OpenSCAD's: exact at multiples of 30 where it is 0, ±1/2 or ±1 (`sin(180)`
/// 0, not 1.2e-16; `cos(90)` 0), its angle folded into 0 to 90 first.
fn sin_deg(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let mut x = x.rem_euclid(360.0);
    let neg = x >= 180.0;
    if neg {
        x -= 180.0;
    }
    if x > 90.0 {
        x = 180.0 - x;
    }
    let s = if x == 30.0 {
        0.5
    } else if x == 45.0 {
        std::f64::consts::FRAC_1_SQRT_2
    } else if x == 60.0 {
        3f64.sqrt() / 2.0
    } else if x < 45.0 {
        x.to_radians().sin()
    } else {
        (90.0 - x).to_radians().cos()
    };
    if neg { -s } else { s }
}

/// The number of a circle's corners, as OpenSCAD makes it: `$fn` where given (3 at least), else by
/// `$fa` (the largest angle) and `$fs` (the largest side), 5 at least; `$fa` and `$fs` 0.01 at
/// least, as OpenSCAD clamps them (0: corners without end).
fn fragments(r: f64, scope: &Rc<Scope<'_>>) -> usize {
    let get = |n: &str, d: f64| scope.var(n).and_then(|v| v.num()).unwrap_or(d);
    let (fn_, fa, fs) = (get("$fn", 0.0), get("$fa", 12.0).max(0.01), get("$fs", 2.0).max(0.01));
    if r < 0.000_000_953_674_316_406_25 || !fn_.is_finite() {
        return 3;
    }
    // (a million at most: `$fn = 1e12`'s corners not allocated, which would abort the app)
    if fn_ > 0.0 {
        return (fn_.min(1e6) as usize).max(3);
    }
    (360.0 / fa).min(r * 2.0 * std::f64::consts::PI / fs).max(5.0).ceil() as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d::prelude::Vector;

    /// A file's text evaluated (beside `dir`, where what it includes and uses is): its tree, its
    /// echoes; in a thread of a stack as evaluate_file's.
    fn eval(dir: &Path, text: &str) -> Result<(Node, Vec<String>), String> {
        let (path, text) = (dir.join("main.scad"), text.to_string());
        std::thread::Builder::new().stack_size(512 << 20).spawn(move || evaluate(&read_text(&path, &text)?, &[])).unwrap().join().unwrap()
    }

    fn echoes(text: &str) -> Vec<String> {
        let dir = std::env::temp_dir();
        eval(&dir, text).unwrap().1.into_iter().map(|e| e.split_once("ECHO: ").map(|x| x.1.to_string()).unwrap_or(e)).collect()
    }

    #[test]
    fn a_section_with_a_corner_on_the_axis_turns() {
        // (Tank's fittings: a section from the axis's foot, the 2D booleans' snapping put that corner some
        // 1e-8 off the axis, outside, and it was taken for a shape on both sides of it)
        let dir = std::env::temp_dir();
        for t in ["rotate_extrude($fn = 48) polygon([[0, 15], [8.4, 15], [8.4, 0], [0, 0]]);", "rotate_extrude($fn = 48) polygon([[0, 43.5], [8.48, 43.5], [10, 42], [0, 42]]);"] {
            assert!(eval(&dir, t).is_ok(), "{t}: {:?}", eval(&dir, t).err());
        }
        assert!(eval(&dir, "rotate_extrude() translate([-2, 0]) square([4, 1]);").is_err());
    }

    #[test]
    fn a_colour_s_alpha_its_fourth_number_its_second_argument_or_its_last_hex_digits() {
        let dir = std::env::temp_dir();
        let alpha = |t: &str| match eval(&dir, t).unwrap().0 {
            Node::Color(c, _) => c,
            n => panic!("{t}: {n:?}"),
        };
        assert_eq!(alpha("color([0.2, 0.4, 0.6]) cube(1);"), [0.2, 0.4, 0.6, 1.0]);
        assert_eq!(alpha("color([0.2, 0.4, 0.6, 0.5]) cube(1);")[3], 0.5);
        assert_eq!(alpha("color(\"red\", 0.25) cube(1);"), [1.0, 0.0, 0.0, 0.25]);
        assert_eq!(alpha("color(c = [1, 1, 1, 0.9], alpha = 0.3) cube(1);")[3], 0.3);
        assert_eq!(alpha("color(\"#ff000080\") cube(1);")[3], 128.0 / 255.0);
        assert_eq!(alpha("color(\"#f008\") cube(1);")[3], 136.0 / 255.0);
        // (its look's faces each the colour with its alpha)
        let faces = super::super::shape::look(&eval(&dir, "color([0, 0, 1, 0.4]) cube(2);").unwrap().0).unwrap();
        assert!(faces.len() == 12 && faces.iter().all(|f| f.1 == Some([0.0, 0.0, 1.0, 0.4])));
    }

    #[test]
    fn the_language_values_functions_comprehensions_and_dynamic_special_variables() {
        let e = echoes(r#"
            function fac(n) = n <= 1 ? 1 : n * fac(n - 1);
            sq = function(x) x * x;
            v = [for (i = [1 : 4]) if (i % 2 == 0) i * 10];
            m = [[1, 2], [3, 4]];
            echo(fac(5), sq(3), v, [each [1, 2], 3], m * [1, 1], [1, 2, 3] * [4, 5, 6], len("abc"), str("a", 1.5, true));
            echo(let (a = 2, b = a + 1) a * b, [1, 2] + [3, 4], -[1, 2], cos(60), atan2(1, 1), max([3, 9, 4]), lookup(1.5, [[1, 10], [2, 20]]));
            echo(1 / 3, 1e10, [0 : 2 : 6][2], concat([1], [2, 3]), search(3, [1, 2, 3]), is_list([]), undef == undef);
            module m() { echo($fn); children(); }
            module outer() { $fn = 7; m() echo($fn); }
            outer();
            for (i = [0 : 1], j = ["a"]) echo(i, j);
            a = 1; b = a; a = 2; echo(b);
            echo(sin(180), cos(90), tan(45), sin(30), max(5), min([7]), [1, 2, 3] + [1, 1]);
        "#);
        assert_eq!(e[0], "120, 9, [20, 40], [1, 2, 3], [3, 7], 32, 3, \"a1.5true\"");
        assert_eq!(e[1], "6, [4, 6], [-1, -2], 0.5, 45, 9, 15");
        assert_eq!(e[2], "0.333333, 1e+10, 4, [1, 2, 3], [2], true, true");
        assert_eq!(&e[3..7], ["7", "7", "0, \"a\"", "1, \"a\""], "a module's $fn reaches what it calls, its children too");
        assert_eq!(e[7], "2", "a variable set twice: its last value, at its first place");
        assert_eq!(e[8], "0, 0, 1, 0.5, 5, 7, [2, 3]", "OpenSCAD's: exact at multiples of 90, max of one number, lists added to the shorter");
    }

    #[test]
    fn gaps_no_workpiece_goes_into_closed_for_the_physics_wide_ones_kept() {
        let dir = std::env::temp_dir();
        let n = |t: &str, gap: f64| shape::pieces(&shape::closed(&eval(&dir, t).unwrap().0, gap), 0.001).unwrap().0.len();
        // (a profile 20 x 10 with a groove 4 wide and a bore d 5: exact several pieces, closed by 10 one)
        let profile = "linear_extrude(100) difference() { square([20, 10]); translate([8, 7]) square([4, 4]); translate([10, 4]) circle(d = 5, $fn = 32); }";
        assert!(n(profile, 0.0) > 4 && n(profile, 10.0) == 1, "{} {}", n(profile, 0.0), n(profile, 10.0));
        // (a lever with two cross bores d 5: closed by 10 one block; a step 30 wide cut 5 deep kept)
        let lever = "difference() { cube([100, 20, 10]); for (x = [30, 70]) translate([x, 10, -1]) cylinder(d = 5, h = 12, $fn = 32); }";
        assert_eq!(n(lever, 10.0), 1);
        // (a slot, the hull of two cylinders d 4.4, through a bracket: closed by 10 too)
        let slot = "difference() { cube([70, 6, 15]); hull() for (x = [20, 30]) translate([x, -1, 7.5]) rotate([-90, 0, 0]) cylinder(d = 4.4, h = 8, $fn = 96); }";
        assert!(n(slot, 0.0) > 1 && n(slot, 10.0) == 1, "{} {}", n(slot, 0.0), n(slot, 10.0));
        let step = "difference() { cube([100, 40, 10]); translate([35, -1, 5]) cube([30, 42, 6]); }";
        assert!(n(step, 10.0) > 1, "{}", n(step, 10.0));
        // (a cutter of a Minkowski sum, a 25 mm cube rounded by 13: 51 wide, kept at 30; a slot 27 wide
        // sheared to some 44: not closed at 40)
        let mink = "difference() { cube([100, 100, 10]); translate([50, 50, -20]) minkowski() { cube(25, center = true); sphere(13, $fn = 16); } }";
        assert!(n(mink, 30.0) > 1, "{}", n(mink, 30.0));
        let shear = "multmatrix([[1, 1, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) linear_extrude(10) difference() { square([100, 100]); translate([0, 36.5]) square([100, 27]); }";
        assert!(n(shear, 40.0) > 1, "{}", n(shear, 40.0));
        // (a star wheel's pocket d 45 kept, at 10 as without)
        let wheel = "linear_extrude(2) difference() { circle(d = 200, $fn = 180); translate([100, 0]) circle(d = 45, $fn = 96); }";
        assert!(n(wheel, 10.0) > 1 && n(wheel, 10.0) < n(wheel, 0.0), "{} {}", n(wheel, 10.0), n(wheel, 0.0));
    }

    #[test]
    fn odd_inputs_as_openscad_takes_them() {
        let dir = std::env::temp_dir();
        // ($fa and $fs of 0: clamped to 0.01, OpenSCAD's 6284 corners of a circle r 10, not without end)
        let Node::Cylinder { n, .. } = eval(&dir, "$fa = 0; $fs = 0; cylinder(r = 10, h = 1);").unwrap().0 else { panic!() };
        assert_eq!(n, 6284);
        // (numbers of 0/0 or 1/0 in 2D: an error at their line, not a panic in the 2D booleans)
        for t in ["linear_extrude(1) offset(r = 0/0) square(1);", "linear_extrude(1) union() { square(1); translate([1/0, 0]) square(1); }", "linear_extrude(1) polygon([[0, 0], [1, 0], [0/0, 1]]);"] {
            let e = eval(&dir, t).err().unwrap_or_default();
            assert!(e.contains(":1:") && e.contains("finite"), "{t}: {e}");
        }
        // (a `*` child no child: the sphere children(0); two fine spheres' Minkowski sum said, not allocated)
        assert!(matches!(eval(&dir, "module m() children(0); m() { *cube(1); sphere(1); }").unwrap().0, Node::Sphere { .. }));
        let e = shape::pieces(&eval(&dir, "minkowski() { sphere(10, $fn = 200); sphere(5, $fn = 200); }").unwrap().0, 0.001).err().unwrap_or_default();
        assert!(e.contains("sums"), "{e}");
        // (a difference of one child left: that child; linear_extrude's second argument no centre)
        assert!(matches!(eval(&dir, "difference() { cube(1); if (false) sphere(1); }").unwrap().0, Node::Cube(_)));
        assert!(matches!(eval(&dir, "linear_extrude(10, true) square(5);").unwrap().0, Node::Extrude { .. }));
        // (a difference of nothing first, an intersection with nothing: nothing, not the next child;
        // a `*` first child none at all)
        assert!(matches!(eval(&dir, "difference() { for (i = []) cube(10); cube(5); }").unwrap().0, Node::Union(ref n) if n.is_empty()));
        assert!(matches!(eval(&dir, "module e() {} difference() { e(); cube(5); }").unwrap().0, Node::Union(ref n) if n.is_empty()));
        // (an `if` of no branch taken no child at all: the next one the first, as in OpenSCAD's render)
        assert!(matches!(eval(&dir, "difference() { if (false) cube(10); cube(5); }").unwrap().0, Node::Cube(s) if s == [5.0; 3]));
        assert!(matches!(eval(&dir, "intersection() { cube(5); if (false) cube(2); }").unwrap().0, Node::Cube(s) if s == [5.0; 3]));
        assert!(matches!(eval(&dir, "intersection() { cube(1); for (i = []) cube(2); }").unwrap().0, Node::Union(ref n) if n.is_empty()));
        assert!(matches!(eval(&dir, "difference() { *cube(10); cube(5); }").unwrap().0, Node::Cube(s) if s == [5.0; 3]));
        assert!(matches!(eval(&dir, "intersection_for (i = [1]) cube(i);").unwrap().0, Node::Cube(_)));
        // (PI OpenSCAD's own; a bare block no scope of its own, its children a module's; %g's exponent)
        assert_eq!(echoes("echo(PI); { a = 45; } echo(a); module m() echo($children); m() { { cube(1); cube(2); } }\necho(1e-5, 0.0001);"), ["3.14159", "45", "2", "1e-05, 0.0001"]);
        assert!(eval(&dir, "echo(rands(0, 1, 1e12));").unwrap_err().contains("more than a million"));
        // (lookup of a table written downward, of a key not a number; %g's exponent after rounding)
        assert_eq!(echoes("echo(lookup(5, [[10, 1], [0, 0]]), lookup(-1, [[10, 1], [0, 0]]), lookup(0/0, [[0, 0], [1, 1]]), 999999.7, 9.9999999);"), ["0.5, 0, undef, 1e+06, 10"]);
        // (2D first: the operation 2D, the cube no cutter's base; a slanted v said, not drawn straight up)
        assert!(eval(&dir, "linear_extrude(1) difference() { square(10); cube(5); }").is_ok_and(|(n, _)| matches!(n, Node::Extrude { .. })));
        assert!(eval(&dir, "linear_extrude(v = [1, 0, 10]) square(5);").unwrap_err().contains("slanted"));
        // (drawn: a difference of nothing first, an intersection with nothing, nothing; a sphere of too
        // many corners said, not allocated; a colour of other than hex digits none, not a panic)
        let faces = |t: &str| shape::look(&eval(&dir, t).unwrap().0).unwrap().len();
        assert_eq!((faces("difference() { linear_extrude(5) offset(delta = -3) square(5); cube(1); }"), faces("intersection() { cube(10); linear_extrude(5) offset(delta = -3) square(5); }")), (0, 0));
        assert!(eval(&dir, "sphere(1, $fn = 1e5);").unwrap_err().contains("corners"));
        assert!(matches!(eval(&dir, "color(\"#a€\") cube(1);").unwrap().0, Node::Cube(_)));
    }

    #[test]
    fn a_range_indexed_a_negative_index_and_a_note_of_a_loop_as_openscad_has_them() {
        let dir = std::env::temp_dir();
        // (a range's value and length without its million values made each time)
        assert_eq!(echoes("echo([0 : 999999][5], len([0 : 999999]), [0 : 2][3], [1 : 0.5 : 2][1]);\ncube(1);"), ["5, 1e+06, undef, 1.5"]);
        // (a face's or a path's index below 0: said, not point 0)
        for t in ["polyhedron([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]], [[0, 1, -1], [0, 2, 3]]);", "linear_extrude(1) polygon([[0, 0], [1, 0], [0, 1]], [[0, 1, -2]]);"] {
            assert!(eval(&dir, t).unwrap_err().contains("does not have"), "{t}");
        }
        // (2D shapes beside 3D ones in a loop: said once, not once a turn)
        let (_, notes) = eval(&dir, "for (i = [0 : 4]) translate([2 * i, 0, 0]) { cube(1); square(1); }").unwrap();
        assert_eq!(notes.iter().filter(|n| n.as_str() == LEFT_OUT).count(), 1, "{notes:?}");
    }

    #[test]
    fn a_deep_tree_let_go_on_the_evaluator_s_stack_not_the_caller_s() {
        // (2900 turns in each other, asked on a thread of 128 kB: their tree let go there would overflow
        // it, as one 40000 deep a Tauri command's 2 MB, aborting the app)
        let deep = "module c(n) { if (n > 0) rotate(1) c(n - 1); else cube(1); } c(2900);".to_string();
        let look = std::thread::Builder::new().stack_size(128 << 10).spawn(move || super::super::flow::scad_look(&deep, None, &[], false)).unwrap().join().unwrap().unwrap();
        assert_eq!(u32::from_le_bytes(look[..4].try_into().unwrap()), 12);
    }

    #[test]
    fn include_and_use_beside_the_file_a_used_files_variables_its_own() {
        let dir = std::env::temp_dir().join(format!("fabelica-scad-use-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("lib.scad"), "w = 4;\nfunction twice(x) = 2 * x * w / 4;\nmodule plate(h = 2) cube([w, w, h]);\nplate(99);\n").unwrap();
        std::fs::write(dir.join("vars.scad"), "k = 3;\n").unwrap();
        let (n, e) = eval(&dir, "use <lib.scad>\ninclude <vars.scad>\necho(twice(k), w);\nplate();\n").unwrap();
        // (a used file's module and function, its own w in them; its own instantiation not made; w
        // not the user's; an included file's k the user's)
        assert_eq!(e.iter().filter_map(|x| x.split_once("ECHO: ")).map(|x| x.1).collect::<Vec<_>>(), ["6, undef"]);
        assert!(e.iter().any(|x| x.ends_with("w: no such variable (undef)")), "{e:?}");
        let Node::Cube(s) = n else { panic!("{n:?}") };
        assert_eq!(s, [4.0, 4.0, 2.0]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn errors_say_the_file_and_the_line() {
        let dir = std::env::temp_dir();
        let e = eval(&dir, "cube(1);\n\nfoo(2);\n").unwrap_err();
        assert_eq!(e, "main.scad:3: foo: no such module");
        let e = eval(&dir, "x = [1, 2;\n").unwrap_err();
        assert!(e.starts_with("main.scad:1: "), "{e}");
        let e = eval(&dir, "function f(n) = f(n + 1);\necho(f(1));\n").unwrap_err();
        assert!(e.contains("more than 3000 deep"), "{e}");
        let e = eval(&dir, "linear_extrude(10, twist = 90) square(5);\n").unwrap_err();
        assert!(e.starts_with("main.scad:1: linear_extrude with a twist"), "{e}");
    }

    #[test]
    fn a_plate_with_two_holes_from_its_openscad_file_to_the_physics() {
        let dir = std::env::temp_dir();
        let (n, _) = eval(&dir, "difference() {\n    cube([80, 40, 5]);\n\n    for (x = [15, 65])\n        translate([x, 20, -1])\n            cylinder(h = 7, d = 6, $fn = 64);\n}\n").unwrap();
        let (p, made) = shape::pieces(&n, 0.001).unwrap();
        assert!(made.slabs > 0 && made.slabs < 150, "{made:?}");
        let inside = |x: f32, y: f32, z: f32| shape::holding(&p, Vector::new(x, y, z));
        assert_eq!((inside(0.015, 0.0201, 0.0025), inside(0.065, 0.0201, 0.0025), inside(0.04, 0.0201, 0.0025), inside(0.0185, 0.0201, 0.0025)), (0, 0, 1, 1));
    }

    #[test]
    fn two_d_shapes_their_booleans_offsets_and_extrusions() {
        let dir = std::env::temp_dir();
        // (a square less a circle, its corners rounded by offset(r) of an offset(delta), extruded
        // centred; a rotate_extrude of a square off the axis: a ring)
        let (n, _) = eval(&dir, "$fn = 32;\nlinear_extrude(4, center = true) offset(r = 2) offset(delta = -2) difference() { square(20, center = true); circle(5); }\ntranslate([100, 0, 0]) rotate_extrude() translate([10, 0]) square([5, 3]);\n").unwrap();
        let (p, made) = shape::pieces(&n, 0.001).unwrap();
        assert!(made.prisms > 0 && made.slabs == 0, "{made:?}");
        let inside = |x: f32, y: f32, z: f32| shape::holding(&p, Vector::new(x, y, z)) > 0;
        assert_eq!([inside(0.0, 0.0, 0.0), inside(0.008, 0.001, 0.0), inside(0.001, 0.009, -0.0019), inside(0.001, 0.009, 0.0021)], [false, true, true, false]);
        // (the corner rounded: at 45 degrees out by r 2 less than the square's corner, 0.83 mm in)
        assert_eq!([inside(0.0094, 0.0094, 0.0), inside(0.0098, 0.0098, 0.0)], [true, false]);
        assert_eq!([inside(0.112, 0.0005, 0.001), inside(0.1, 0.0, 0.001), inside(0.1005, 0.012, 0.001), inside(0.112, 0.0005, 0.004)], [true, false, true, false]);
    }

    #[test]
    fn as_openscad_draws_them_sizes_mirror_offset_includes_and_colours() {
        let dir = std::env::temp_dir();
        // (a cube of a negative side, a cylinder of a negative height, a sphere of r 0, an extrusion
        // down: nothing, as OpenSCAD's, not turned inside out; the cube beside them)
        let (n, _) = eval(&dir, "cube([10, -5, 3]); cylinder(h = -5, r = 2); sphere(0); linear_extrude(-5) square(3); translate([20, 0, 0]) cube(1);").unwrap();
        assert!(matches!(&n, Node::Transform(_, c) if matches!(**c, Node::Cube(_))), "{n:?}");
        // (mirror() of no vector: across x)
        let Node::Transform(m, _) = eval(&dir, "mirror() cube(1);").unwrap().0 else { panic!() };
        assert_eq!(m[0][0], -1.0);
        // (offset's second argument its delta)
        let Node::Extrude { region, .. } = eval(&dir, "linear_extrude(1) offset(undef, 2) square(5);").unwrap().0 else { panic!() };
        assert!(region.iter().flatten().flatten().any(|p| p[0] < -1.9), "{region:?}");
        // (offset() of no argument: r = 1, as OpenSCAD's)
        let Node::Extrude { region, .. } = eval(&dir, "linear_extrude(1) offset() square(5);").unwrap().0 else { panic!() };
        assert!(region.iter().flatten().flatten().any(|p| p[0] < -0.9) && region.iter().flatten().flatten().all(|p| p[0] > -1.01), "{region:?}");
        // (an include and a use of files not there: said, left out, the rest drawn; is_undef of a
        // variable not set not said)
        let (n, e) = eval(&dir, "include <no-such-file.scad>\nuse <no-such-lib.scad>\nif (is_undef(q)) cube(1);").unwrap();
        assert!(matches!(n, Node::Cube(_)) && e.len() == 2, "{n:?} {e:?}");
        // (colours: the outer one's; a difference's faces each its part's, the hole's walls the cutter's)
        let colours = |t: &str| shape::look(&eval(&dir, t).unwrap().0).unwrap().iter().filter_map(|f| f.1.map(|c| c.map(|x| x.round() as i32))).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(colours("color(\"red\") color(\"blue\") cube(1);"), [[1, 0, 0, 1]].into());
        assert_eq!(colours("difference() { union() { color(\"red\") cube(10); color(\"lime\") translate([0, 0, 10]) cube(10); } color(\"blue\") translate([2, 2, -1]) cylinder(r = 1, h = 30, $fn = 8); }"), [[1, 0, 0, 1], [0, 1, 0, 1], [0, 0, 1, 1]].into());
        // (one of a single colour its coplanar faces merged: fewer triangles than the same of two colours)
        let count = |t: &str| shape::look(&eval(&dir, t).unwrap().0).unwrap().len();
        let of = |c: &str| format!("difference() {{ union() {{ color(\"red\") cube(10); color(\"red\") translate([0, 0, 10]) cube(10); }} color(\"{c}\") translate([2, 2, -1]) cylinder(r = 1, h = 30, $fn = 8); }}");
        assert!(count(&of("red")) < count(&of("blue")), "{} {}", count(&of("red")), count(&of("blue")));
    }

    #[test]
    fn overlaps_a_turn_s_seam_and_a_root_as_openscad_renders_them() {
        let dir = std::env::temp_dir();
        // (two cutters that overlap: the block less their union, no face of one left in the other's hole)
        let faces = shape::look(&eval(&dir, "difference() { cube([20, 10, 10]); for (x = [8, 11]) translate([x, 5, -1]) cylinder(r = 3, h = 12, $fn = 16); }").unwrap().0).unwrap();
        let stray = faces.iter().filter(|(t, _)| {
            let (x, y) = ((t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][1] + t[1][1] + t[2][1]) / 3.0);
            (x - 8.0).hypot(y - 5.0) < 2.5 && (x - 11.0).hypot(y - 5.0) < 2.5
        }).count();
        assert_eq!(stray, 0, "of {} faces", faces.len());
        // (a full turn cut by a coloured part: Manifold's, its cut face the cutter's colour, not pieces)
        let colours = shape::look(&eval(&dir, "difference() { rotate_extrude($fn = 16) translate([5, 0]) square([2, 4]); color(\"blue\") translate([-20, -20, 2]) cube(40); }").unwrap().0).unwrap();
        assert!(colours.iter().any(|f| f.1 == Some([0.0, 0.0, 1.0, 1.0])), "{}", colours.len());
        // (`!`: that one alone, not moved by what it is in)
        assert!(matches!(eval(&dir, "cube(5); translate([9, 0, 0]) !sphere(1);").unwrap().0, Node::Sphere { .. }));
    }
}
