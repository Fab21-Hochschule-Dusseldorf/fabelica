//! Library classes as the editor shows them: a class's symbol drawn from its Icon annotation, and MoLib,
//! the classes a diagram can name (the Fabelica library, the MSL, its folder, the project's library folders):
//! found, resolved, their members and units. The parsed MSL and library files are kept by path and time.

use super::*;

/// A shape of a Modelica icon in symbol coordinates (y downward): `line` and `poly` take their
/// points, `rect`, `ellipse` and `text` the two corners of their extent.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct MoShape {
    pub k: &'static str,
    pub p: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<[u8; 3]>,
    /// stroke width on screen
    pub w: f64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dash: bool,
    /// a text's string (`%name`: the instance's name)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// a rectangle's corner radius
    #[serde(skip_serializing_if = "is_zero")]
    pub r: f64,
    /// a connector's graphic: the connector's name (what a run's diagram leaves out when it is
    /// not connected)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pin: String,
    /// its `DynamicSelect`s: attribute (`fillColor`, `extent`, `textString` …), expression
    #[serde(rename = "dyn", skip_serializing_if = "Vec::is_empty")]
    pub dynamic: Vec<(String, String)>,
    /// where its icon coordinates go (a, b, c, d, e, f: x' = a x + c y + e, y' = b x + d y + f), for
    /// a dynamic extent or points
    #[serde(skip_serializing_if = "Option::is_none")]
    pub m: Option<[f64; 6]>,
    /// hidden as its class is (`visible = DynamicSelect(false, …)`): shown where a part's own values
    /// make its dynamic `visible` true (a tank lying, a closed one's roof)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// An affine map: `(a x + c y + e, b x + d y + f)`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tf {
    pub(super) a: f64,
    pub(super) b: f64,
    pub(super) c: f64,
    pub(super) d: f64,
    pub(super) e: f64,
    pub(super) f: f64,
}

impl Tf {
    fn ap(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }
    /// `o` after `self`.
    fn then(&self, o: &Tf) -> Tf {
        let (e, f) = o.ap((self.e, self.f));
        Tf { a: o.a * self.a + o.c * self.b, b: o.b * self.a + o.d * self.b, c: o.a * self.c + o.c * self.d, d: o.b * self.c + o.d * self.d, e, f }
    }
    fn scale(&self) -> f64 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
}

/// Icon coordinates (±100, y up) to symbol coordinates (±80, y down).
const ROOT: Tf = Tf { a: 0.8, b: 0.0, c: 0.0, d: -0.8, e: 0.0, f: 0.0 };

/// A graphic's own `origin` and `rotation`.
fn item_tf(g: &V) -> Tf {
    let o = g.get("origin").and_then(V::nums).filter(|v| v.len() == 2).map_or((0.0, 0.0), |v| (v[0], v[1]));
    let r = g.get("rotation").and_then(V::num).unwrap_or(0.0).to_radians();
    Tf { a: r.cos(), b: r.sin(), c: -r.sin(), d: r.cos(), e: o.0, f: o.1 }
}

/// A placement's map from the placed class's icon (±100) into the coordinates it is placed in.
// ponytail: assumes every icon's coordinate system is ±100 (Modelica's default); read the class's
// Icon(coordinateSystem(extent …)) when a library uses another
fn placed(tr: &V) -> Option<Tf> {
    let ext = tr.get("extent")?.pts().filter(|e| e.len() == 2)?;
    let ((x1, y1), (x2, y2)) = (ext[0], ext[1]);
    let (sx, sy) = ((x2 - x1) / 200.0, (y2 - y1) / 200.0);
    let fit = Tf { a: sx, b: 0.0, c: 0.0, d: sy, e: (x1 + x2) / 2.0, f: (y1 + y2) / 2.0 };
    Some(fit.then(&item_tf(tr)))
}

/// `visible`: whether a graphic's `visible = …` holds (a parameter's default decides it).
pub(super) fn shapes(icon: &V, tf: &Tf, out: &mut Vec<MoShape>, visible: &dyn Fn(&V) -> bool) {
    let Some(V::Arr(gs)) = icon.get("graphics") else { return };
    for g in gs {
        let V::Call(kind, args) = g else { continue };
        // (a DynamicSelect: its static value drawn; the dynamic one kept for a running diagram)
        let dynamic: Vec<(String, String)> = args.iter().filter_map(|(k, v)| match v { V::Dyn(_, e) if !e.is_empty() => Some((k.clone(), e.clone())), _ => None }).collect();
        let fixed = V::Call(kind.clone(), args.iter().map(|(k, v)| (k.clone(), match v { V::Dyn(s, _) => (**s).clone(), v => v.clone() })).collect());
        let g = &fixed;
        let off = g.get("visible").is_some_and(|v| !visible(v));
        if off && !dynamic.iter().any(|(k, _)| k == "visible") {
            continue;
        }
        let tf = item_tf(g).then(tf);
        let pts = |v: Option<&V>| v.and_then(V::pts).unwrap_or_default().into_iter().flat_map(|p| { let (x, y) = tf.ap(p); [x, y] }).collect::<Vec<_>>();
        let line = |color: &str, thick: &str, default_thick: f64| {
            let none = g.get("pattern").is_some_and(|p| p.is_ref("None"));
            let stroke = (!none).then(|| g.get(color).and_then(V::rgb).unwrap_or([0, 0, 0]));
            let w = (g.get(thick).and_then(V::num).unwrap_or(default_thick) * 6.4).max(1.0);
            let dash = g.get("pattern").is_some_and(|p| !p.is_ref("Solid") && !p.is_ref("None"));
            (stroke, w, dash)
        };
        let fill = || (g.get("fillPattern").is_some_and(|p| !p.is_ref("None"))).then(|| g.get("fillColor").and_then(V::rgb).unwrap_or([0, 0, 0]));
        let s = match kind.as_str() {
            "Line" => {
                let (stroke, w, dash) = line("color", "thickness", 0.25);
                MoShape { k: "line", p: pts(g.get("points")), stroke, w, dash, ..Default::default() }
            }
            "Polygon" | "Rectangle" | "Ellipse" => {
                let (stroke, w, dash) = line("lineColor", "lineThickness", 0.25);
                let (k, p) = match kind.as_str() {
                    "Polygon" => ("poly", pts(g.get("points"))),
                    "Rectangle" => ("rect", pts(g.get("extent"))),
                    _ => ("ellipse", pts(g.get("extent"))), // ponytail: whole ellipses; startAngle/endAngle ignored
                };
                let r = g.get("radius").and_then(V::num).unwrap_or(0.0) * tf.scale();
                MoShape { k, p, stroke, fill: fill(), w, dash, r, ..Default::default() }
            }
            "Text" => {
                let Some(V::Str(text)) = g.get("textString") else { continue };
                let color = g.get("textColor").or(g.get("lineColor")).and_then(V::rgb).unwrap_or([0, 0, 0]);
                MoShape { k: "text", p: pts(g.get("extent")), stroke: Some(color), w: 1.0, text: text.clone(), ..Default::default() }
            }
            _ => continue, // (Bitmap)
        };
        let s = if dynamic.is_empty() { s } else { MoShape { m: Some([tf.a, tf.b, tf.c, tf.d, tf.e, tf.f]), dynamic, off, ..s } };
        if s.p.len() >= 4 {
            out.push(s);
        }
    }
}

/// A Boolean's "unit": nothing to read (its axis says 0 and 1), but a pane of its own.
pub const BINARY: &str = "\u{200b}";

/// The Modelica Standard Library (4.1.0) that comes with the app: its folder (set at startup to
/// the bundled one; the source tree's in tests and dev builds) and its classes, parsed once.
static MSL_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
static MSL: std::sync::OnceLock<Vec<std::sync::Arc<rumoca_ir_ast::StoredDefinition>>> = std::sync::OnceLock::new();

pub fn set_msl_dir(dir: std::path::PathBuf) {
    _ = MSL_DIR.set(dir);
}

static LIBRARY_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Where the bundled Fabelica library is kept as a file ([fabelica_root]): the app's cache folder.
pub fn set_library_dir(dir: std::path::PathBuf) {
    _ = LIBRARY_DIR.set(dir);
}

/// The folder that holds the bundled Fabelica library as a file, `Fabelica/package.mo`: a source
/// root of a check's and a run's compile, read into their session once like the MSL (as the
/// beginning of every compile's text, its half megabyte was parsed and resolved each time).
/// Written when it is not there; a folder per version of the library.
pub fn fabelica_root() -> std::path::PathBuf {
    library_root(FABELICA_LIB)
}

/// The same for the library's text as given (a linearization's, an export's, changed): a folder
/// per text.
pub(super) fn library_root(text: &str) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    let dir = LIBRARY_DIR.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("fabelica")).join(format!("library-{:016x}", h.finish()));
    let file = dir.join("Fabelica").join("package.mo");
    if std::fs::metadata(&file).map_or(true, |m| m.len() != text.len() as u64) {
        // (written beside it and moved there: another window's compile reads no half of it)
        let part = dir.join(format!("package.{}.part", std::process::id()));
        _ = std::fs::create_dir_all(dir.join("Fabelica"));
        if std::fs::write(&part, text).is_ok() && std::fs::rename(&part, &file).is_err() {
            _ = std::fs::remove_file(&part);
        }
    }
    dir
}

pub fn msl_dir() -> &'static std::path::Path {
    MSL_DIR.get_or_init(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("msl"))
}

/// The MSL's classes, on first use, kept: from the compiler's cache of it, one file that a run's
/// compile reads too (parsed and written there the first time). Thousands of files read one by
/// one are what a virus scanner makes slow.
pub fn msl() -> &'static [std::sync::Arc<rumoca_ir_ast::StoredDefinition>] {
    MSL.get_or_init(|| match rumoca_compile::source_roots::parse_source_root_with_cache(msl_dir()) {
        Ok(root) => root.documents.into_iter().map(|d| std::sync::Arc::new(d.1)).collect(),
        // (a library the compiler does not take as a whole: its files that parse, each by itself)
        Err(_) => {
            let mut files = vec![];
            mo_files(msl_dir(), &mut files, 0, usize::MAX);
            files.iter().filter_map(|p| rumoca_phase_parse::parse_to_ast(&decode(&std::fs::read(p).ok()?), &p.to_string_lossy()).ok().map(std::sync::Arc::new)).collect()
        }
    })
}

/// A `.mo` file parsed (None: it does not parse), kept while its modification time stays: a
/// library folder's thousands of files are parsed once, not at every request.
// ponytail: every file ever asked for stays in memory; an eviction when sessions see many libraries
pub(super) fn parsed(p: &std::path::Path) -> Option<std::sync::Arc<rumoca_ir_ast::StoredDefinition>> {
    type Parsed = std::collections::HashMap<std::path::PathBuf, (std::time::SystemTime, Option<std::sync::Arc<rumoca_ir_ast::StoredDefinition>>)>;
    static PARSED: std::sync::OnceLock<Mutex<Parsed>> = std::sync::OnceLock::new();
    let cache = PARSED.get_or_init(Default::default);
    let when = std::fs::metadata(p).and_then(|m| m.modified()).ok()?;
    if let Some((t, d)) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(p) {
        if *t == when {
            return d.clone();
        }
    }
    let text = decode(&std::fs::read(p).ok()?);
    let d = rumoca_phase_parse::parse_to_ast(text.trim_start_matches('\u{feff}'), &p.to_string_lossy()).ok().map(std::sync::Arc::new);
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(p.to_path_buf(), (when, d.clone()));
    d
}

/// The `.mo` files below a folder, at most `cap` (the MSL's: all of them).
// ponytail: a library folder's are read and parsed anew for every request, at most 3000 files: a
// cache by folder and modification time when a library as large as the MSL is in daily use
pub(super) fn mo_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>, depth: usize, cap: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if out.len() >= cap {
            return;
        }
        if p.is_dir() && depth < 16 {
            mo_files(&p, out, depth + 1, cap);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mo")) {
            out.push(p);
        }
    }
}

/// Parsed Modelica sources: the bundled library, the project folder's files.
pub struct MoLib {
    pub(super) defs: Vec<std::sync::Arc<rumoca_ir_ast::StoredDefinition>>,
    /// where in `defs` the MSL's files stand, all of them in [msl]'s order: looked up by
    /// [msl_index] (none: a library without the MSL, or one put together by hand)
    msl: Option<usize>,
}

/// The MSL's top-level classes by their full names (`Modelica.Blocks.Continuous`, a file's
/// `within` and its class): the files of [msl] that hold each. A class is looked up in the few
/// files its name's beginnings point to, not in all 2 500.
fn msl_index() -> &'static std::collections::HashMap<String, Vec<u32>> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<String, Vec<u32>>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = std::collections::HashMap::<String, Vec<u32>>::new();
        for (i, d) in msl().iter().enumerate() {
            let within: Vec<&str> = d.within.iter().flat_map(|w| &w.name).map(|s| &*s.text).collect();
            for name in d.classes.keys() {
                index.entry(within.iter().copied().chain([name.as_str()]).collect::<Vec<_>>().join(".")).or_default().push(i as u32);
            }
        }
        index
    })
}

/// The class `q` (its full name) where the file `d` holds it.
pub(super) fn class_in<'a>(d: &'a rumoca_ir_ast::StoredDefinition, q: &str) -> Option<&'a Class> {
    let mut inner = q;
    for seg in d.within.iter().flat_map(|w| &w.name) {
        inner = inner.strip_prefix(&*seg.text).and_then(|r| r.strip_prefix('.'))?;
    }
    let mut segs = inner.split('.');
    let c = segs.next().and_then(|head| d.classes.get(head))?;
    segs.filter(|s| !s.is_empty()).try_fold(c, |c, seg| c.classes.get(seg))
}

type Class = rumoca_ir_ast::ClassDef;

/// A modification's target and the value it binds, if one (`level = 2*x`, `level(start = 0) = 1`;
/// `level(start = 0)`, `final level`: none).
fn modified(e: &rumoca_ir_ast::Expression) -> Option<(String, Option<&rumoca_ir_ast::Expression>)> {
    use rumoca_ir_ast::Expression as E;
    match e {
        E::Modification { target, value, .. } => Some((target.to_string(), Some(&**value))),
        E::Binary { op: rumoca_core::OpBinary::Assign, lhs, rhs, .. } => match &**lhs {
            E::ClassModification { target, .. } => Some((target.to_string(), Some(&**rhs))),
            _ => None,
        },
        E::ClassModification { target, .. } => Some((target.to_string(), None)),
        _ => None,
    }
}

/// What `head` stands for by import `imp`, if it imports it (`pi` by `import Modelica.Constants.pi;`:
/// Modelica.Constants.pi; `SI` by `import Modelica.Units.SI;`: Modelica.Units.SI).
fn imported(imp: &rumoca_ir_ast::Import, head: &str) -> Option<String> {
    use rumoca_ir_ast::Import as I;
    let path = imp.base_path().to_string();
    match imp {
        I::Qualified { .. } => (path.rsplit('.').next() == Some(head)).then_some(path),
        I::Renamed { alias, .. } => (&*alias.text == head).then_some(path),
        I::Unqualified { .. } => Some(format!("{path}.{head}")),
        I::Selective { names, .. } => names.iter().any(|n| &*n.text == head).then(|| format!("{path}.{head}")),
    }
}

fn parent(q: &str) -> &str {
    q.rfind('.').map_or("", |i| &q[..i])
}

pub(super) fn annotation(exprs: &[rumoca_ir_ast::Expression]) -> V {
    V::Call("annotation".into(), exprs.iter().filter_map(|e| match parse_value(&e.to_string()) {
        v @ V::Call(..) => {
            let V::Call(n, _) = &v else { unreachable!() };
            Some((n.clone(), v))
        }
        _ => None,
    }).collect())
}

impl MoLib {
    /// Each source parsed (one that fails to parse is left out).
    pub fn new(sources: &[(String, String)]) -> Self {
        MoLib { defs: sources.iter().filter_map(|(file, text)| rumoca_phase_parse::parse_to_ast(text, file).ok()).map(std::sync::Arc::new).collect(), msl: None }
    }

    /// The bundled library, the project's library folders `libs` (packages in folders), the
    /// `.mo` files of a folder, the MSL.
    pub fn for_dir(dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Self {
        static NOMO: std::sync::OnceLock<Vec<std::sync::Arc<rumoca_ir_ast::StoredDefinition>>> = std::sync::OnceLock::new();
        // (a library folder's copy of the Fabelica library, made there to be edited, instead of the bundled one)
        let bundled = if fabelica_lib_in(libs).is_some() { vec![] } else { NOMO.get_or_init(|| MoLib::new(&[("Fabelica/package.mo".to_string(), FABELICA_LIB.to_string())]).defs).clone() };
        let mut lib = MoLib { defs: bundled, msl: None };
        // ponytail: the folder's SPICE blocks are read and netlisted at every request (small files)
        lib.defs.extend(MoLib::new(&spice_blocks(dir).iter().map(|b| (b.path.to_string_lossy().into_owned(), b.stub())).collect::<Vec<_>>()).defs);
        let mut files = vec![];
        // (each loaded package its own 3000 files: a big one leaves the next its classes; what is
        // loaded of the folders, as the compiler takes it: [loaded_roots])
        for l in loaded_roots(libs) {
            let mut own = vec![];
            match l.is_file() {
                true => own.push(l),
                false => mo_files(&l, &mut own, 0, 3000),
            }
            files.extend(own);
        }
        // (as a diagram is read: any encoding, .mo in any case)
        if let Some(rd) = dir.and_then(|d| std::fs::read_dir(d).ok()) {
            files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mo"))));
        }
        lib.defs.extend(files.iter().filter_map(|p| parsed(p)));
        lib.msl = Some(lib.defs.len());
        lib.defs.extend(msl().iter().cloned()); // (last: a class of the project's own comes first)
        lib
    }

    /// With the classes of an open diagram's own text first (one not saved, or saved before its
    /// classes were edited: the folder's file has them not, or not so); a text that does not
    /// parse adds none.
    pub fn with_text(mut self, text: &str) -> Self {
        let own = MoLib::new(&[("(the diagram)".to_string(), text.to_string())]).defs;
        self.msl = self.msl.map(|at| at + own.len()); // (the MSL's place moves up by them)
        self.defs.splice(0..0, own);
        self
    }

    /// Whether it has a class of that full name.
    pub fn has(&self, q: &str) -> bool {
        self.find(q).is_some()
    }

    /// A class by its full name.
    pub(super) fn find(&self, q: &str) -> Option<&Class> {
        // (a package may be in several files, `within` it: the first that holds the class, in the
        // files' order; the MSL's thousands by their index, many lookups per symbol)
        let Some(at) = self.msl else { return self.defs.iter().find_map(|d| class_in(d, q)) };
        let end = at + msl().len();
        self.defs[..at].iter().find_map(|d| class_in(d, q)).or_else(|| {
            let mut files: Vec<u32> = q.match_indices('.').map(|m| m.0).chain([q.len()]).filter_map(|i| msl_index().get(&q[..i])).flatten().copied().collect();
            files.sort_unstable();
            files.dedup();
            files.into_iter().find_map(|i| class_in(&self.defs[at + i as usize], q))
        }).or_else(|| self.defs[end..].iter().find_map(|d| class_in(d, q)))
    }

    /// `name` as seen from inside class `scope`: its full name (the innermost enclosing match).
    // ponytail: no imports; Modelica's lookup of the first identifier only, then descent
    pub(super) fn resolve(&self, scope: &str, name: &str) -> Option<String> {
        self.lexical(scope, name).or_else(|| self.inherited(scope, name))
    }

    /// `name` found through what classes inherit (the lexical lookup failed): `Medium.AbsolutePressure`
    /// in Modelica.Fluid's FluidPort (Medium a short class of PartialMedium, which declares it), or
    /// `Medium.MassFlowRate` in PartialTwoPortTransport (Medium declared in its base PartialTwoPort).
    fn inherited(&self, scope: &str, name: &str) -> Option<String> {
        let (head, rest) = name.split_once('.').unwrap_or((name, ""));
        if matches!(head, "Real" | "Integer" | "Boolean" | "String" | "StateSelect" | "AssertionLevel") {
            return None;
        }
        let mut s = scope;
        loop {
            let first = if s.is_empty() { Some(head.to_string()).filter(|h| self.find(h).is_some()) } else { self.member(s, head, 0) };
            if let Some(q) = first.and_then(|f| rest.split('.').filter(|r| !r.is_empty()).try_fold(f, |q, seg| self.member(&q, seg, 0))) {
                return Some(q);
            }
            if s.is_empty() {
                return None;
            }
            s = parent(s);
        }
    }

    fn lexical(&self, scope: &str, name: &str) -> Option<String> {
        self.looked_up(scope, name, &|c| self.find(c).is_some())
    }

    /// `name` as scope `scope` looks it up, the nearest scope first, itself and its imports: one `is`
    /// takes (a class; a class or a constant).
    fn looked_up(&self, scope: &str, name: &str, is: &dyn Fn(&str) -> bool) -> Option<String> {
        let (head, rest) = name.split_once('.').unwrap_or((name, ""));
        let with = |base: String| if rest.is_empty() { base } else { format!("{base}.{rest}") };
        let mut s = scope;
        loop {
            let cand = if s.is_empty() { name.to_string() } else { format!("{s}.{name}") };
            if is(&cand) {
                return Some(cand);
            }
            // (the enclosing class's imports: `SI.Voltage` by `import Modelica.Units.SI;`)
            for imp in (!s.is_empty()).then(|| self.find(s)).flatten().map_or(&[][..], |c| &c.imports[..]) {
                if let Some(c) = imported(imp, head).map(|b| with(b)).filter(|c| is(c)) {
                    return Some(c);
                }
            }
            if s.is_empty() {
                return None;
            }
            s = parent(s);
        }
    }

    /// The values class `q` defines by a binding, its own and its bases' (`Real level(unit = "m") =
    /// vessel.level`): public, not final, not a parameter, an input or an output, one number each;
    /// (name, binding, Boolean). What a run lets the hand force, as it lets it force a signal: whatever
    /// reads it sees the forced value, the equations under it go on.
    pub fn bound_values(&self, q: &str) -> Vec<(String, String, bool)> {
        let mut out = vec![];
        self.bound_into(q, &mut out, 0);
        out
    }
    fn bound_into(&self, q: &str, out: &mut Vec<(String, String, bool)>, depth: usize) {
        let Some(c) = self.find(q).filter(|_| depth < 12) else { return };
        for e in &c.extends {
            if let Some(b) = self.resolve(parent(q), &e.base_name.to_string()) {
                self.bound_into(&b, out, depth + 1);
            }
            // (a base's value its extends binds anew, `extends B(level = 2*vessel.level)`: so, as this class
            // reads it; one bound final: not to be forced)
            for m in e.modifications.iter().filter(|m| !m.redeclare) {
                let Some((target, value)) = modified(&m.expr) else { continue };
                if let Some(k) = out.iter().position(|v| v.0 == target) {
                    let v = value.map(|v| v.to_string());
                    match v.as_deref() {
                        // (made final: not to be forced)
                        _ if m.final_ => _ = out.remove(k),
                        Some(v) => out[k].1 = self.rooted(q, v),
                        None => {}
                    }
                }
            }
            // (deselected, `extends B(break level)`: gone)
            out.retain(|v| !e.break_names.contains(&v.0));
        }
        for (name, comp) in &c.components {
            let (var, causal) = (format!("{:?}", comp.variability), format!("{:?}", comp.causality));
            let Some(binding) = comp.binding.as_ref().filter(|_| !comp.is_protected && !comp.is_final && comp.shape.is_empty() && comp.shape_expr.is_empty()) else { continue };
            if var.contains("Parameter") || var.contains("Constant") || causal.starts_with("Input") || causal.starts_with("Output") {
                continue;
            }
            // (a number: not a part, a record or a connector)
            let ty = comp.type_name.to_string();
            if self.resolve(q, &ty).is_some_and(|t| self.has_parts(&t, 0)) {
                continue;
            }
            out.retain(|(n, ..)| n != name); // (a derived class's own binding: its)
            out.push((name.clone(), self.rooted(q, &binding.to_string()), ty.rsplit('.').next() == Some("Boolean")));
        }
    }

    /// A binding of class `q` as it reads outside it, in the `extends` modifier of a class at the top
    /// level (a run's forceable copy of a part): a class or function its class finds in its
    /// enclosing packages (`Internal.lim` in `Fabelica.Thermal`) spelled from the root
    /// (`Fabelica.Internal.lim`); its own components and member classes (`Medium`) as they are.
    fn rooted(&self, q: &str, text: &str) -> String {
        let t = lex(text);
        let tx = |k: usize| t.get(k).map_or("", |t| &text[t.s..t.e]);
        // (a for-iterator's name, `i` in `for i in 1:3`: its own, wherever it is read)
        let iters: Vec<&str> = (0..t.len()).filter(|&k| t[k].k == Kind::Ident && tx(k + 1) == "in").map(tx).collect();
        let (mut out, mut at, mut k) = (String::new(), 0, 0);
        while k < t.len() {
            // (a function's named argument, `x` in `f(x = u)`, is no name to look up)
            let named = tx(k + 1) == "=" && tx(k + 2) != "=";
            if t[k].k != Kind::Ident || (k > 0 && tx(k - 1) == ".") || named || iters.contains(&tx(k)) {
                k += 1;
                continue;
            }
            // (the dotted name from here: `Internal.lim`)
            let mut end = k;
            while tx(end + 1) == "." && t.get(end + 2).is_some_and(|t| t.k == Kind::Ident) {
                end += 2;
            }
            // (its head looked up as `q` would, its imports too: `Types.Init.SteadyState`, a package's
            // constant `Internal.k`, `pi` by `import Modelica.Constants.pi;` in it)
            let head = tx(k);
            if self.member(q, head, 0).is_none() && !self.has_component(q, head, 0) {
                if let Some(full) = self.found_as(q, head).filter(|f| f != head) {
                    out.push_str(&text[at..t[k].s]);
                    out.push_str(&full);
                    at = t[k].e;
                }
            }
            k = end + 1;
        }
        out.push_str(&text[at..]);
        out
    }

    /// Where `head`, a name in class `q`, is found as `q` looks it up: a class (`lexical`), or a
    /// constant of an enclosing package (`k`) or one imported (`pi` by `import Modelica.Constants.pi;`).
    /// (the nearest scope first, its classes, constants and imports together, as Modelica looks up)
    fn found_as(&self, q: &str, head: &str) -> Option<String> {
        self.looked_up(q, head, &|c| self.find(c).is_some() || self.has_component(parent(c), c.rsplit('.').next().unwrap_or(""), 0))
    }

    /// Whether class `q` has a component `name`, its own or a base's.
    fn has_component(&self, q: &str, name: &str, depth: usize) -> bool {
        let Some(c) = self.find(q).filter(|_| depth < 12) else { return false };
        c.components.contains_key(name) || c.extends.iter().any(|e| self.resolve(parent(q), &e.base_name.to_string()).is_some_and(|b| self.has_component(&b, name, depth + 1)))
    }

    /// The class `seg` of class `q`: its own, or one a base of it declares.
    pub(super) fn member(&self, q: &str, seg: &str, depth: usize) -> Option<String> {
        let own = format!("{q}.{seg}");
        if self.find(&own).is_some() {
            return Some(own);
        }
        let c = self.find(q).filter(|_| depth < 12)?;
        c.extends.iter().find_map(|e| self.lexical(parent(q), &e.base_name.to_string()).and_then(|b| self.member(&b, seg, depth + 1)))
    }

    /// A connector's domain: what its connections are drawn as.
    // ponytail: by the connector's name (the MSL's and the Fabelica library's), then its base type; a project
    // setting may map more connectors later
    pub(super) fn domain(&self, q: &str, c: &Class) -> &'static str {
        self.domain_of(q, c, 0)
    }
    fn domain_of(&self, q: &str, c: &Class, depth: usize) -> &'static str {
        let last = q.rsplit('.').next().unwrap_or(q);
        let base = c.extends.first().map(|e| e.base_name.to_string()).unwrap_or_default();
        let own = match last {
            n if n.contains("FluidPort") => "fluid",
            n if n.starts_with("HeatPort") => "heat",
            n if n.starts_with("Flange") => "mech",
            "Pin" | "PositivePin" | "NegativePin" => "elec",
            n if n.starts_with("Real") || n.starts_with("Measure") || base == "Real" => "real",
            n if n.starts_with("Boolean") || base == "Boolean" => "bool",
            n if n.starts_with("Integer") || base == "Integer" => "int",
            _ => "other",
        };
        if own != "other" || depth > 8 {
            return own;
        }
        // (else what it extends: a rotational Support is a Flange)
        c.extends.iter().filter_map(|e| self.resolve(parent(q), &e.base_name.to_string())).filter_map(|b| self.find(&b).map(|bc| self.domain_of(&b, bc, depth + 1))).find(|d| *d != "other").unwrap_or("other")
    }

    /// Whether a class or one of its bases draws an icon.
    fn has_icon(&self, q: &str, depth: usize) -> bool {
        let Some(c) = self.find(q).filter(|_| depth < 16) else { return false };
        annotation(&c.annotation).get("Icon").and_then(|i| i.get("graphics")).is_some_and(|g| !matches!(g, V::Arr(a) if a.is_empty()))
            || c.extends.iter().any(|e| self.resolve(parent(q), &e.base_name.to_string()).is_some_and(|b| self.has_icon(&b, depth + 1)))
    }

    pub(super) fn is_connector(&self, q: &str) -> Option<&Class> {
        self.find(q).filter(|c| c.class_type.as_str() == "connector")
    }

    /// A class's icon and connectors (its bases' first), mapped by `tf`.
    fn draw(&self, q: &str, tf: &Tf, d: &mut SymbolDef, depth: usize) {
        self.draw_as(q, tf, d, depth, true);
    }
    /// `graphics`: its icon's graphics too (not a base's that `extends .. annotation(IconMap(
    /// primitivesVisible = false))` hides, MLS 18.6.2: its connectors stay).
    fn draw_as(&self, q: &str, tf: &Tf, d: &mut SymbolDef, depth: usize, graphics: bool) {
        let Some(c) = self.find(q).filter(|_| depth < 16) else { return };
        for e in &c.extends {
            if let Some(b) = self.resolve(parent(q), &e.base_name.to_string()) {
                let hidden = annotation(&e.annotation).get("IconMap").and_then(|m| m.get("primitivesVisible")).is_some_and(|v| matches!(v, V::Ref(r) if r == "false"));
                self.draw_as(&b, tf, d, depth + 1, graphics && !hidden);
                // (a base's parameter its extends sets, `extends Boundary(p = 101325)`: its default so)
                for m in e.modifications.iter().filter(|m| !m.redeclare) {
                    if let Some((target, Some(value))) = modified(&m.expr) {
                        if let Some(p) = d.params.iter_mut().find(|p| p.0 == target) {
                            p.1 = value.to_string();
                        }
                    }
                }
            }
        }
        if let Some(icon) = annotation(&c.annotation).get("Icon").filter(|_| graphics) {
            shapes(icon, tf, &mut d.mo, &|v| match v {
                V::Ref(r) if r == "false" => false,
                V::Ref(r) => self.condition(q, r) != Some(false),
                _ => true,
            });
        }
        for (name, comp) in &c.components {
            if depth == 0 || !d.name.is_empty() {
                if format!("{:?}", comp.variability).contains("Parameter") && !comp.is_protected && !d.params.iter().any(|p| p.0 == *name) {
                    let desc = comp.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ");
                    d.params.push((name.clone(), comp.binding.as_ref().map(|e| e.to_string()).unwrap_or_default(), desc));
                    if self.resolve(q, &comp.type_name.to_string()).and_then(|t| self.find(&t)).is_some_and(|t| !t.enum_literals.is_empty()) {
                        d.enums.push(name.clone());
                    }
                }
            }
            let Some(ty) = self.resolve(q, &comp.type_name.to_string()) else { continue };
            let Some(conn) = self.is_connector(&ty) else { continue };
            // (a conditional connector, `if useHeatPort`: not there when its parameter's default is false)
            if comp.condition.as_ref().is_some_and(|e| self.condition(q, &e.to_string()) == Some(false)) {
                continue;
            }
            // (in an icon: its iconTransformation where it has one)
            let Some(pl) = annotation(&comp.annotation).get("Placement").and_then(|p| p.get("iconTransformation").or(p.get("transformation"))).and_then(placed) else { continue };
            let at = pl.then(tf);
            // (a vector connector, `ports[nPorts]`: its size, the long axis of its placement, its
            // elements' look drawn once at the short side's size about the icon's origin)
            // ponytail: the elements' look unrotated, a class drawn at the root
            let dim = comp.shape_expr.first().and_then(|s| match s { rumoca_ir_ast::Subscript::Expression(e) => Some(e.to_string()), _ => None }).or_else(|| comp.shape.first().map(|n| n.to_string())).unwrap_or_default();
            // (its own axes' lengths as placed, rotated or not: the long one is the way along)
            let (w, h) = (pl.a.hypot(pl.b) * 200.0, pl.c.hypot(pl.d) * 200.0);
            let (seg, along) = if dim.is_empty() {
                (vec![], String::new())
            } else {
                let ((x1, y1), (x2, y2)) = if h >= w { (at.ap((0.0, -100.0)), at.ap((0.0, 100.0))) } else { (at.ap((-100.0, 0.0)), at.ap((100.0, 0.0))) };
                let along = match annotation(&comp.annotation).get("__fabelica").and_then(|n| n.get("along")) { Some(V::Str(e)) => e.clone(), _ => String::new() };
                (vec![x1, y1, x2, y2].into_iter().map(|v| (v * 1e6).round() / 1e6).collect(), along)
            };
            let el = Tf { a: w.min(h) / 200.0, b: 0.0, c: 0.0, d: w.min(h) / 200.0, e: 0.0, f: 0.0 }.then(tf);
            let mut base = SymbolDef::default();
            self.draw(&ty, if dim.is_empty() { &at } else { &el }, &mut base, depth + 1);
            d.mo.extend(base.mo.into_iter().map(|mut s| {
                s.pin = name.clone();
                s
            }));
            let (x, y) = at.ap((0.0, 0.0));
            // (in or out: the component's own causality, else its connector class's, RealInput's)
            // (rumoca keeps its Causality type to itself: read by its name)
            let causal = |c: String| if c.starts_with("Input") { "in" } else if c.starts_with("Output") { "out" } else { "" };
            let dir = Some(causal(format!("{:?}", comp.causality))).filter(|d| !d.is_empty()).unwrap_or_else(|| causal(format!("{:?}", conn.causality)));
            // (a fluid port's medium: the class's package it is redeclared to, `port_a(redeclare
            // package Medium = Medium)`, a heat exchanger's `Medium_1`: what a net sets)
            let medium = comp.modifications.get("Medium").map(|e| e.to_string().trim_end_matches("()").to_string()).filter(|m| !m.is_empty() && m.chars().all(|c| c.is_alphanumeric() || c == '_')).unwrap_or_default();
            let start = if dir == "in" { comp.modifications.get("start").map(|e| e.to_string()).or_else(|| comp.start_is_modification.then(|| comp.start.to_string())).unwrap_or_default() } else { String::new() };
            let desc = comp.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ");
            d.pins.push(Pin { x: x.round() as i32, y: y.round() as i32, name: name.clone(), domain: self.domain(&ty, conn).into(), dir: dir.into(), medium, dim, along, seg, start, desc, ..Default::default() });
        }
    }

    /// The units of a model's variables by their full names (`tank.level` → m), as its classes
    /// declare them; a Boolean has [`BINARY`] (binary signals plot apart from analog ones).
    pub fn units(&self, model: &str) -> std::collections::HashMap<String, String> {
        let mut out = std::collections::HashMap::new();
        if let Some(q) = self.resolve("", model) {
            self.units_of(&q, "", &mut out, 0);
        }
        out
    }

    /// Whether a class has components, its own or inherited (a model of parts, not a number).
    fn has_parts(&self, q: &str, depth: usize) -> bool {
        let Some(c) = self.find(q).filter(|_| depth < 12) else { return false };
        !c.components.is_empty() || c.extends.iter().any(|e| self.resolve(parent(q), &e.base_name.to_string()).is_some_and(|b| self.has_parts(&b, depth + 1)))
    }

    /// A type's unit, as it or a type it extends sets it (`type Voltage = ElectricPotential`,
    /// `type ElectricPotential = Real(final unit = "V")`).
    fn type_unit(&self, q: &str, depth: usize) -> Option<String> {
        let c = self.find(q).filter(|_| depth < 12)?;
        c.extends.iter().find_map(|e| {
            let own = e.modifications.iter().find_map(|m| {
                let s = m.expr.to_string();
                let v = s.trim_start().trim_start_matches("final").trim_start().strip_prefix("unit")?.trim_start().strip_prefix('=')?.trim();
                Some(v.trim_matches('"').to_string()).filter(|u| v.starts_with('"') && !u.is_empty())
            });
            own.or_else(|| self.resolve(parent(q), &e.base_name.to_string()).and_then(|b| self.type_unit(&b, depth + 1)))
        })
    }

    fn units_of(&self, q: &str, prefix: &str, out: &mut std::collections::HashMap<String, String>, depth: usize) {
        let Some(c) = self.find(q).filter(|_| depth < 12) else { return };
        for e in &c.extends {
            if let Some(b) = self.resolve(parent(q), &e.base_name.to_string()) {
                self.units_of(&b, prefix, out, depth + 1);
            }
        }
        for (name, comp) in &c.components {
            let full = if prefix.is_empty() { name.clone() } else { format!("{prefix}.{name}") };
            let ty = comp.type_name.to_string();
            let class = self.resolve(q, &ty).filter(|t| self.has_parts(t, 0));
            match class {
                Some(t) => {
                    self.units_of(&t, &full, out, depth + 1);
                    // (an indicator's PV: in its Unit, the part's or its class's)
                    let uom = self.find(&t).and_then(|c| c.components.get("Unit")).and_then(|d| comp.modifications.get("Unit").map(|e| e.to_string()).or_else(|| d.binding.as_ref().map(|e| e.to_string())));
                    if let Some(lit) = uom.as_deref().and_then(|v| v.trim().rsplit('.').next()) {
                        out.insert(format!("{full}.PV"), match lit { "percent" => "%".into(), "inch" => "in".into(), l => l.replace('_', "/") });
                    }
                }
                // (a number, or a connector that is one: RealInput, BooleanOutput; its unit its own,
                // else its type's: SI.Voltage's V)
                None => {
                    let unit = comp.modifications.get("unit").map(|e| e.to_string().trim_matches('"').to_string()).filter(|u| !u.is_empty())
                        .or_else(|| self.resolve(q, &ty).and_then(|t| self.type_unit(&t, 0)));
                    if let Some(u) = unit.or_else(|| ty.rsplit('.').next().filter(|t| t.starts_with("Boolean")).map(|_| BINARY.to_string())) {
                        out.insert(full, u);
                    }
                }
            }
        }
    }

    /// The libraries' examples, as the MSL has them: the models in a package `Examples` (at any
    /// depth) that have an experiment (the ones that run; not their utilities): full name, description.
    pub fn examples(&self) -> Vec<(String, String)> {
        fn walk(c: &Class, q: String, out: &mut Vec<(String, String)>) {
            if [".Obsolete", ".Internal", ".UsersGuide"].iter().any(|x| q.contains(x)) {
                return;
            }
            if q.contains(".Examples.") && matches!(c.class_type.as_str(), "model" | "block") && !c.partial && annotation(&c.annotation).get("experiment").is_some() {
                out.push((q.clone(), c.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ")));
            }
            for (name, n) in &c.classes {
                walk(n, format!("{q}.{name}"), out);
            }
        }
        let mut out = vec![];
        for d in &self.defs {
            let within = d.within.as_ref().map(|w| w.to_string()).unwrap_or_default();
            for (name, c) in &d.classes {
                walk(c, if within.is_empty() { name.clone() } else { format!("{within}.{name}") }, &mut out);
            }
        }
        let mut seen = std::collections::HashSet::new();
        out.retain(|c| seen.insert(c.0.clone()));
        out
    }

    /// The classes a diagram can place: models and blocks that are whole (not partial), and the
    /// signal connectors (a model's own inputs and outputs): full name, description, kind.
    pub fn classes(&self) -> Vec<(String, String, &'static str)> {
        fn walk(c: &Class, q: String, out: &mut Vec<(String, String, &'static str)>) {
            let desc = c.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ");
            let last = q.rsplit('.').next().unwrap_or(&q);
            // (the MSL's examples, tests and internals are not parts to place)
            // (a library's previews, `Previews.Pump`: the component library's experiments, not parts)
            if [".Examples", ".UsersGuide", ".Internal", ".Obsolete", "ModelicaServices", "ModelicaReference", ".Media.", ".Previews"].iter().any(|x| q.contains(x)) {
                return;
            }
            match c.class_type.as_str() {
                "model" | "block" if !c.partial => { let kind = if desc.starts_with("SPICE block") { "spice" } else { "model" }; out.push((q.clone(), desc, kind)) }
                "connector" if last.ends_with("Input") || last.ends_with("Output") => out.push((q.clone(), desc, "signal")),
                _ => {}
            }
            for (name, n) in &c.classes {
                walk(n, format!("{q}.{name}"), out);
            }
        }
        let mut out = vec![];
        for d in &self.defs {
            let within = d.within.as_ref().map(|w| w.to_string()).unwrap_or_default();
            for (name, c) in &d.classes {
                walk(c, if within.is_empty() { name.clone() } else { format!("{within}.{name}") }, &mut out);
            }
        }
        // (a class in two places, the library's and a copy of it opened beside: once, the library's)
        let mut seen = std::collections::HashSet::new();
        out.retain(|c| seen.insert(c.0.clone()));
        out
    }

    /// Every class a text can name, for completing names as they are typed: full name,
    /// description, kind (model, package, function …); not the MSL's obsolete ones.
    pub fn names(&self) -> Vec<(String, String, String)> {
        fn walk(c: &Class, q: String, out: &mut Vec<(String, String, String)>) {
            if [".Obsolete", "ModelicaReference", ".UsersGuide"].iter().any(|x| q.contains(x)) {
                return;
            }
            let desc = c.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ");
            out.push((q.clone(), desc, c.class_type.as_str().to_string()));
            for (name, n) in &c.classes {
                walk(n, format!("{q}.{name}"), out);
            }
        }
        let mut out = vec![];
        for d in &self.defs {
            let within = d.within.as_ref().map(|w| w.to_string()).unwrap_or_default();
            for (name, c) in &d.classes {
                walk(c, if within.is_empty() { name.clone() } else { format!("{within}.{name}") }, &mut out);
            }
        }
        // (a package in several files: once)
        let mut seen = std::collections::HashSet::new();
        out.retain(|n| seen.insert(n.0.clone()));
        out
    }

    /// A class's components, its bases' too: name, full type name, description, prefix
    /// (parameter, constant, input, output; none).
    pub fn members(&self, scope: &str, name: &str) -> Vec<(String, String, String, String)> {
        fn walk(lib: &MoLib, q: &str, out: &mut Vec<(String, String, String, String)>, depth: usize) {
            let Some(c) = lib.find(q).filter(|_| depth < 16) else { return };
            for e in &c.extends {
                if let Some(b) = lib.resolve(parent(q), &e.base_name.to_string()) {
                    walk(lib, &b, out, depth + 1);
                }
            }
            for (name, comp) in &c.components {
                if out.iter().any(|m| m.0 == *name) {
                    continue;
                }
                let ty = comp.type_name.to_string();
                let desc = comp.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ");
                // (rumoca keeps its Variability and Causality types to itself: read by their names)
                let (v, c) = (format!("{:?}", comp.variability), format!("{:?}", comp.causality));
                let prefix = if v.starts_with("Parameter") { "parameter" } else if v.starts_with("Constant") { "constant" } else if c.starts_with("Input") { "input" } else if c.starts_with("Output") { "output" } else { "" };
                out.push((name.clone(), lib.resolve(q, &ty).unwrap_or(ty), desc, prefix.into()));
            }
        }
        let mut out = vec![];
        if let Some(q) = self.resolve(scope, name) {
            walk(self, &q, &mut out, 0);
        }
        out
    }

    /// The start value component `name` of class `q` or a class it extends declares (`TOpen(start =
    /// 10)`: an open input's preset); none: it declares none.
    pub(super) fn start_of(&self, q: &str, name: &str, depth: usize) -> Option<String> {
        let c = self.find(q).filter(|_| depth < 16)?;
        match c.components.get(name) {
            Some(comp) => comp.modifications.get("start").map(|e| e.to_string()).or_else(|| comp.start_is_modification.then(|| comp.start.to_string())),
            None => c.extends.iter().find_map(|e| self.resolve(parent(q), &e.base_name.to_string()).and_then(|b| self.start_of(&b, name, depth + 1))),
        }
    }

    /// The condition of component `name` of class `q` or a class it extends (`use_u` of
    /// `RealInput u if use_u`); none: it has none.
    pub(super) fn condition_of(&self, q: &str, name: &str, depth: usize) -> Option<String> {
        let c = self.find(q).filter(|_| depth < 16)?;
        match c.components.get(name) {
            Some(comp) => comp.condition.as_ref().map(|e| e.to_string()),
            None => c.extends.iter().find_map(|e| self.resolve(parent(q), &e.base_name.to_string()).and_then(|b| self.condition_of(&b, name, depth + 1))),
        }
    }

    /// A condition of a class `q` as its parameters' defaults decide it (`useHeatPort`,
    /// `not useSupport`); None: not decided so (an expression, a parameter without a default).
    // ponytail: by the class's defaults, not an instance's modifiers: a resistor placed with
    // useHeatPort = true shows no heat port
    pub(super) fn condition(&self, q: &str, text: &str) -> Option<bool> {
        let t = text.trim();
        if let Some(rest) = t.strip_prefix("not ") {
            return self.condition(q, rest).map(|b| !b);
        }
        self.bool_param(q, t, 0)
    }

    fn bool_param(&self, q: &str, name: &str, depth: usize) -> Option<bool> {
        let c = self.find(q).filter(|_| depth < 12)?;
        if let Some(comp) = c.components.get(name) {
            return match comp.binding.as_ref().map(|e| e.to_string()).as_deref().map(str::trim) {
                Some("true") => Some(true),
                Some("false") => Some(false),
                _ => None,
            };
        }
        c.extends.iter().find_map(|e| self.resolve(parent(q), &e.base_name.to_string()).and_then(|b| self.bool_param(&b, name, depth + 1)))
    }

    /// The symbol of a class by its full name (or as seen from the top: the folder's own classes).
    #[cfg(test)]
    pub fn symbol(&self, name: &str) -> Option<SymbolDef> {
        self.symbol_in("", name)
    }

    /// The symbol of a class by its name as used inside class `scope` (a library class's copy:
    /// `Interfaces.FluidPort` of Fabelica.Vessels.OpenTank).
    pub fn symbol_in(&self, scope: &str, name: &str) -> Option<SymbolDef> {
        let q = self.resolve(scope, name)?;
        let c = self.find(&q)?;
        let desc = c.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ");
        let mut d = SymbolDef { name: crate::schematic::sym_key(name), desc, ..Default::default() };
        // (the name and prefixes a component of it is placed with, as the class says: MLS 18.2)
        let own = parse_value(&format!("annotation({})", c.annotation.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(", ")));
        let text = |k: &str| match own.get(k) { Some(V::Str(s)) => s.clone(), _ => String::new() };
        (d.default_name, d.default_prefixes) = (text("defaultComponentName"), text("defaultComponentPrefixes"));
        if let Some(V::Str(m)) = own.get("__fabelica").and_then(|n| n.get("placedWith")) {
            d.default_modifiers = m.clone();
        }
        self.draw(&q, &ROOT, &mut d, 0);
        // (a class without an icon of its own, a diagram of the folder say: a box with its name,
        // its connectors on it)
        if self.is_connector(&q).is_none() && !self.has_icon(&q, 0) {
            let mut body = vec![];
            shapes(&parse_value("Icon(graphics = {Rectangle(extent = {{-100, 100}, {100, -100}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 140}, {150, 100}}, textString = \"%name\")})"), &ROOT, &mut body, &|_| true);
            body.append(&mut d.mo);
            d.mo = body;
        }
        if let Some(conn) = self.is_connector(&q) {
            // (a connector placed in a diagram: a pin itself, at its centre; the canvas names it)
            d.pins = vec![Pin { name: String::new(), domain: self.domain(&q, conn).into(), ..Default::default() }];
        }
        Some(d)
    }
}
