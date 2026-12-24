//! Library classes as the editor shows them: a class's symbol drawn from its Icon annotation, and MoLib,
//! the classes a diagram can name (the Fabelica library, the MSL, its folder, the project's library folders):
//! found, resolved, their members and units. The parsed MSL and library files are kept by path and time.

use super::*;

/// A class's look in 3D, `annotation(__fabelica(shape3d(file = "Conveyor.scad", frames = {"frame_a",
/// "rod.frame_a"})))` or `parts = {Part(name = "liquid", frame = "pose", scale = {1, 1,
/// DynamicSelect(1, level)})}`: its OpenSCAD file's text (beside the class's file, or
/// `modelica://Package/Resources/...`, MLS 13.5), run once a part with `part` its name and the
/// class's parameters, drawn at its frame (none named: frame_a); the parameters' units (the 3D view
/// gives OpenSCAD a length in mm, an angle in degrees: its own way).
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Shape3d {
    pub scad: String,
    pub parts: Vec<Part3d>,
    pub units: Vec<(String, String)>,
    /// its protected parameters and constants with what binds them (`housing = stroke + 0.06`): none
    /// of what a part shows in the inspector, but what its file may be given as well
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<(String, String)>,
    /// why there is no text: the file not found, too big
    #[serde(skip_serializing_if = "String::is_empty")]
    pub error: String,
    /// the file it was read from (the 3D view reads it again as it is edited, opens it to edit)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub path: String,
    /// which way is up in its file (`shape3d(…, up = {0, 0, 1})`): a look of the class alone stands so
    #[serde(skip_serializing_if = "Option::is_none")]
    pub up: Option<[f64; 3]>,
}

/// A part of a class's 3D look: OpenSCAD's `part` (its name), the frame it is drawn at, and what
/// changes as the run goes, expressions of the class's parameters and variables as the 3D view works
/// them out (as written, or a `DynamicSelect`'s dynamic one, as in an icon): its scale along the
/// frame's axes (`{1, 1, level}`), its opacity, whether it is drawn (`not hidden`); empty: as made.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Part3d {
    pub name: String,
    pub frame: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scale: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub opacity: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub visible: String,
    /// its colour: `{r, g, b}` (0 to 255), or a number on a scale from blue to red over `color_range`
    /// (`{lo, hi}`, by default `{0, 1}`), each an expression as `scale`'s
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color: String,
    #[serde(skip_serializing_if = "String::is_empty", rename = "colorRange")]
    pub color_range: String,
    /// what it is made of, for its mass properties: its density (kg/m3) or its mass (kg), expressions
    /// of the class's parameters; the Body they are of (none named: the one whose frame it is drawn
    /// at, `rod` of `rod.frame_a`; none where that is no MultiBody Body, see `shape3d`)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub density: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mass: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub body: String,
    /// a parameter of the class its mass goes into instead of a Body's (its volume where it has no
    /// density or mass: `Part(name = "liquid", into = "V")`)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub into: String,
}

/// A URI's path with its escapes decoded (`my%20part.scad`: `my part.scad`, RFC 3986); a `%` without
/// two hex digits after it as written.
pub(super) fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = s.get(i + 1..i + 3).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()));
        match (b[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => {
                out.push(x);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A part of a model whose class has a 3D look ([Shape3d]), wherever it is in the model: one of its
/// own (`belt`), one of a part of it (`station.conv`), an array's (`bottle[]`: its elements are
/// those the run has; `line[2].belt` each, where they may differ); its parameters, protected ones
/// too, as the compiled model has them (`bottle[]`'s: its first element's: one mesh for all), each
/// value a number or an array's numbers.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Shaped {
    pub inst: String,
    pub shape: Shape3d,
    pub values: Vec<(String, serde_json::Value)>,
    /// its parameters of no such value (a String, an array of arrays): its file's own drawn, said
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
}

/// A part's protected parameter's binding as the part's outside sees it, `one` the part: each of its
/// class's parameters by the part's name (`Stroke + 0.5*Bore` → `lift.Stroke + 0.5*lift.Bore`), a protected
/// one, `hidden`, its binding in its place in turn; none past a depth of 8 (bindings in a circle).
fn from_outside(binding: &str, one: &str, hidden: &[(String, String)], publics: &[String], depth: usize) -> Option<String> {
    use super::syntax::{lex, Kind};
    if depth > 8 {
        return None;
    }
    let t = lex(binding);
    let (mut out, mut at) = (String::new(), 0);
    for (k, tok) in t.iter().enumerate() {
        let w = &binding[tok.s..tok.e];
        if tok.k != Kind::Ident || (k > 0 && &binding[t[k - 1].s..t[k - 1].e] == ".") {
            continue;
        }
        let instead = if publics.iter().any(|p| p == w) {
            format!("{one}.{w}")
        } else if let Some((_, b)) = hidden.iter().find(|(n, _)| n == w) {
            format!("({})", from_outside(b, one, hidden, publics, depth + 1)?)
        } else {
            continue;
        };
        out += &binding[at..tok.s];
        out += &instead;
        at = tok.e;
    }
    out += &binding[at..];
    Some(out)
}

/// An array of numbers as Modelica writes it, `{1, -2.5, 3e-3}`; none of anything else.
fn numbers(text: &str) -> Option<Vec<f64>> {
    let inner = text.trim().strip_prefix('{')?.strip_suffix('}')?.trim();
    if inner.is_empty() {
        return Some(vec![]);
    }
    inner.split(',').map(|x| x.trim().parse::<f64>().ok().filter(|x| x.is_finite())).collect()
}

/// A modifier by its path (`src.W`), its value as written, and for each name on its path whether
/// `each` stands before it (`st[2](each rx(Topic = {…}))`, from st: `rx.Topic`, [true, false]): an
/// array's value of one for each element is split by the subscripts of the levels without (MLS 7.2.5:
/// the `each` before a name in a component's modifier is of that component's elements).
type Mod = (String, String, Vec<bool>);

/// One argument of a modifier as rumoca's tree has it, `S = "x"`, `src(W = 1)`, under `prefix` (its
/// path so far, `eachs` its names'), `each` whether `each` stands before it; deeper ones deeper.
/// (The tree, not its text: its text drops an `each` inside.)
fn flat_arg(prefix: &str, eachs: &[bool], arg: &rumoca_ir_ast::Expression, each: bool, out: &mut Vec<Mod>) {
    use rumoca_ir_ast::Expression as E;
    let (target, deeper) = match arg {
        E::Modification { target, value, .. } => (target, Err(value)),
        E::ClassModification { target, modifications, each_flags, .. } => (target, Ok((modifications, each_flags))),
        E::Binary { op: rumoca_core::OpBinary::Assign, lhs, .. } => return flat_arg(prefix, eachs, lhs, each, out),
        _ => return,
    };
    let name = target.to_string();
    let path = if prefix.is_empty() { name.clone() } else { format!("{prefix}.{name}") };
    // (a dotted name, `rod.m = 1`: its `each` before its first)
    let eachs: Vec<bool> = eachs.iter().copied().chain([each]).chain(std::iter::repeat_n(false, name.matches('.').count())).collect();
    match deeper {
        Err(value) => out.push((path, value.to_string(), eachs)),
        Ok((args, flags)) => args.iter().enumerate().for_each(|(i, a)| flat_arg(&path, &eachs, a, flags.get(i).copied().unwrap_or(false), out)),
    }
}

/// A component's own modifiers, each by its path from it: `i(S = "x", src(W = 1))` `S`, `src.W`.
fn flat_mods(comp: &rumoca_ir_ast::Component, out: &mut Vec<Mod>) {
    use rumoca_ir_ast::Expression as E;
    for (k, e) in &comp.modifications {
        let each = comp.each_modifications.contains(k);
        // (rumoca keeps a modification deeper whole, `src(W = 1)`, a value by its value alone)
        let whole = match e {
            E::ClassModification { target, .. } => target.to_string() == *k,
            E::Binary { op: rumoca_core::OpBinary::Assign, lhs, .. } => matches!(&**lhs, E::ClassModification { target, .. } if target.to_string() == *k),
            _ => false,
        };
        match whole {
            true => flat_arg("", &[], e, each, out),
            false => out.push((k.clone(), e.to_string(), std::iter::once(each).chain(std::iter::repeat_n(false, k.matches('.').count())).collect())),
        }
    }
}

/// A material flow's part found in a model's hierarchy ([`MoLib::flow_in`]).
#[derive(Debug, Clone)]
pub(super) struct FlowFound {
    /// its path from the model, `a5.filler`, `robot[2].gripper`
    pub(super) path: String,
    /// its class by its full name
    pub(super) ty: String,
    /// the class that declares it, where its modifiers' names are looked up
    pub(super) owner: String,
    /// its declaration's modifiers, each its value as written (`Workpiece` → `"B1.Cap"`)
    pub(super) mods: Vec<(String, String)>,
    /// for each of `mods`, the subscripts of the arrays on its way from where it is written down to the
    /// part (`st[2]` holding `rx[2](Topic = {…})`: rx's 2 alone; `st[2](rx(Topic = {…}))`: st's;
    /// `st[2](each rx(Topic = {…}))`: rx's): an array's value of one for each element taken by them
    pub(super) subs: Vec<Vec<usize>>,
    /// its declaration's description (a requirement's words)
    pub(super) desc: String,
}

/// What a run of a model with parts of a 3D look asks of its compile ([MoLib::shape_asks]): a
/// variable for each of their parameters, bound to it (`Real shape3d__3 = belt.L;`), read at the
/// run's start; its World's gravity too (which way is up). None of it where there is neither.
#[derive(Clone, Debug, Default)]
pub struct ShapeAsks {
    pub decls: Vec<String>,
    /// each part: where it is, its look, its parameters' (name, variable (`=` and its values: given
    /// in numbers, no variable), an array, an enumeration's literals), those of none
    pub parts: Vec<(String, Shape3d, Vec<(String, String, bool, Vec<String>)>, Vec<String>)>,
    /// the variable that has the World's `n`
    pub world: Option<String>,
}

impl ShapeAsks {
    /// Whether its World's ask is of the model's own World, `world.n`: always there (a part's,
    /// `st.world.n`, maybe not, of a class redeclared).
    pub fn own_world(decl: &str) -> bool {
        decl.starts_with("Real shape3d__n[") && decl.split_once(" = ").is_some_and(|(_, w)| !w.trim_end_matches(".n;").contains('.'))
    }

    /// Whether the compiler may refuse what it asks: its parts' parameters (an array of none, a class
    /// redeclared), a part's World; not the model's own World alone (a model's own error is not
    /// compiled again without it).
    pub fn may_be_refused(&self) -> bool {
        !self.parts.is_empty() || self.decls.iter().any(|d| !Self::own_world(d))
    }
}

/// An annotation's value as an expression: a DynamicSelect's dynamic one, else the value itself
/// (`true`, `0.35`, `{1, 1, level}`); none for what is no value.
fn expr_text(v: &V) -> Option<String> {
    match v {
        V::Num(x) => Some(x.to_string()),
        V::Ref(r) => Some(r.clone()),
        // (as JSON writes it: the 3D view reads a string so, not Rust's `\u{1b}`)
        V::Str(t) => serde_json::to_string(t).ok(),
        V::Dyn(fixed, e) => if e.is_empty() { expr_text(fixed) } else { Some(e.clone()) },
        V::Arr(a) => a.iter().map(expr_text).collect::<Option<Vec<_>>>().map(|a| format!("{{{}}}", a.join(", "))),
        _ => None,
    }
}

/// The arguments of each `Part(…)` in an annotation's text, as written: name and value (a value of
/// an operator, `1 - k`, `not hidden`, is no value [`V`] keeps).
fn part_args(text: &str) -> Vec<Vec<(String, String)>> {
    // (a string's end, not a `\"` in it, `name = "a \"b\""`)
    let quote = |t: &str, i: usize| t[i..].starts_with('"') && t[..i].bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 0;
    // (a `Part(` of its own: not in a string, `file = "MyPart(2).scad"`, nor the end of another name, `BodyPart(`)
    let next = |t: &str| {
        let mut quoted = false;
        t.char_indices().find(|&(i, _)| {
            quoted ^= quote(t, i);
            !quoted && t[i..].starts_with("Part(") && !t[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_')
        }).map(|(i, _)| i)
    };
    let (mut out, mut rest) = (vec![], text);
    while let Some(i) = next(rest) {
        let s = &rest[i + 5..];
        let (mut depth, mut start, mut quoted, mut args, mut end) = (0i32, 0usize, false, vec![], s.len());
        for (j, ch) in s.char_indices() {
            match ch {
                '"' if quote(s, j) => quoted = !quoted,
                _ if quoted => {}
                '(' | '{' | '[' => depth += 1,
                ')' | '}' | ']' if depth > 0 => depth -= 1,
                ')' => {
                    args.push(&s[start..j]);
                    end = j;
                    break;
                }
                ',' if depth == 0 => {
                    args.push(&s[start..j]);
                    start = j + 1;
                }
                _ => {}
            }
        }
        out.push(args.iter().filter_map(|a| a.split_once('=').map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect());
        rest = &s[end..];
    }
    out
}

/// An argument as written with each `DynamicSelect(fixed, dynamic)` in it its dynamic expression,
/// in parentheses (`{2*k, 1, DynamicSelect(1, level)}`: `{2*k, 1, (level)}`); one without: its fixed one.
fn dynamic_of(text: &str) -> String {
    let mut out = text.to_string();
    // (one of its own: not the end of another name, `MyDynamicSelect(`, nor in a string)
    let find = |t: &str| {
        let mut quoted = false;
        t.char_indices().find(|&(i, ch)| {
            quoted ^= ch == '"' && t[..i].bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 0;
            !quoted && t[i..].starts_with("DynamicSelect(") && !t[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_')
        }).map(|(i, _)| i)
    };
    while let Some(i) = find(&out) {
        let s = &out[i + 14..];
        let (mut depth, mut comma, mut end, mut quoted) = (0i32, None, None, false);
        for (j, ch) in s.char_indices() {
            match ch {
                '"' if s[..j].bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 0 => quoted = !quoted,
                _ if quoted => {}
                '(' | '{' | '[' => depth += 1,
                ')' if depth == 0 => {
                    end = Some(j);
                    break;
                }
                ')' | '}' | ']' => depth -= 1,
                ',' if depth == 0 && comma.is_none() => comma = Some(j),
                _ => {}
            }
        }
        let Some(end) = end else { break };
        let pick = match comma {
            Some(c) if !s[c + 1..end].trim().is_empty() => &s[c + 1..end],
            Some(c) => &s[..c],
            None => &s[..end],
        };
        out = format!("{}({}){}", &out[..i], pick.trim(), &s[end + 1..]);
    }
    out
}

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
    /// a text's horizontalAlignment: "left" or "right" (none: centered)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub align: String,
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
                let align = match g.get("horizontalAlignment") {
                    Some(V::Ref(a)) if a.ends_with("Left") => "left",
                    Some(V::Ref(a)) if a.ends_with("Right") => "right",
                    _ => "",
                };
                MoShape { k: "text", p: pts(g.get("extent")), stroke: Some(color), w: 1.0, text: text.clone(), align: align.into(), ..Default::default() }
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

/// The folder that holds the bundled Fabelica library as files, `Fabelica/package.mo` and its
/// resources: a source root of a check's and a run's compile, read into their session once like the
/// MSL (as the beginning of every compile's text, its half megabyte was parsed and resolved each
/// time). Written when it is not there; a folder per version of the library.
/// Its name worked out once a process; its files looked at each time (a cache folder cleaned while it
/// runs: written again), one thread at a time (two wrote one `.part` file at once).
pub fn fabelica_root() -> std::path::PathBuf {
    let dir = library_dir().to_path_buf();
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    for (at, text) in fabelica_files() {
        let file = dir.join("Fabelica").join(at);
        if std::fs::metadata(&file).map_or(true, |m| m.len() != text.len() as u64) {
            // (written beside it and moved there: another window's compile reads no half of it)
            let part = file.with_extension(format!("{}.part", std::process::id()));
            _ = std::fs::create_dir_all(file.parent().unwrap());
            if std::fs::write(&part, text).is_ok() && std::fs::rename(&part, &file).is_err() {
                _ = std::fs::remove_file(&part);
            }
        }
    }
    dir
}

/// The same for the library's text as given (a linearization's, an export's, changed: a dead time cut
/// open, a twin's cycle): a folder per text, its resources beside it as the bundled one's; the
/// bundled text itself: [fabelica_root].
pub(super) fn library_root(text: &str) -> std::path::PathBuf {
    if text == FABELICA_LIB {
        return fabelica_root();
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    FABELICA_RESOURCES.hash(&mut h);
    let dir = LIBRARY_DIR.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("fabelica")).join(format!("library-{:016x}", h.finish()));
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    for (at, own) in fabelica_files() {
        let (file, text) = (dir.join("Fabelica").join(at), if at == "package.mo" { text } else { own });
        if std::fs::metadata(&file).map_or(true, |m| m.len() != text.len() as u64) {
            // (written beside it and moved there: another window's compile reads no half of it)
            let part = file.with_extension(format!("{}.part", std::process::id()));
            _ = std::fs::create_dir_all(file.parent().unwrap());
            if std::fs::write(&part, text).is_ok() && std::fs::rename(&part, &file).is_err() {
                _ = std::fs::remove_file(&part);
            }
        }
    }
    dir
}

/// The library's files written one thread at a time ([fabelica_root], [library_root]): two wrote one
/// `.part` file at once.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Where [fabelica_root] is, its files not looked at.
fn library_dir() -> &'static std::path::Path {
    static ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        FABELICA_LIB.hash(&mut h);
        FABELICA_RESOURCES.hash(&mut h);
        LIBRARY_DIR.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("fabelica")).join(format!("library-{:016x}", h.finish()))
    })
}

/// A look's file's text (its BOM off), kept while its modification time and size stay: a part's
/// symbol is looked up at every edit, its file not read each time.
fn look_text(p: &std::path::Path) -> Result<String, String> {
    static KEPT: std::sync::Mutex<Vec<(std::path::PathBuf, std::time::SystemTime, u64, String)>> = std::sync::Mutex::new(Vec::new());
    let m = std::fs::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if m.len() > 1 << 20 {
        return Err(format!("{}: over 1 MB", p.display()));
    }
    let stamp = m.modified().unwrap_or(std::time::UNIX_EPOCH);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.iter().find(|k| k.0 == p && k.1 == stamp && k.2 == m.len()) {
        return Ok(k.3.clone());
    }
    let text = std::fs::read(p).map(|b| decode(&b).trim_start_matches('\u{feff}').to_string()).map_err(|e| format!("{}: {e}", p.display()))?;
    kept.retain(|k| k.0 != p);
    kept.insert(0, (p.to_path_buf(), stamp, m.len(), text.clone()));
    kept.truncate(64);
    Ok(text)
}

pub fn msl_dir() -> &'static std::path::Path {
    MSL_DIR.get_or_init(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("msl"))
}

/// The MSL's classes, on first use, kept: from the compiler's cache of it, one file that a run's
/// compile reads too (parsed and written there the first time). Thousands of files read one by
/// one are what a virus scanner makes slow.
pub fn msl() -> &'static [std::sync::Arc<rumoca_ir_ast::StoredDefinition>] {
    MSL.get_or_init(|| match rumoca_compile::source_roots::parse_source_root_with_cache(msl_dir()) {
        Ok(root) => root.documents.into_iter().map(|d| d.into_definition()).collect(),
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
    /// the file each of `defs` was read from, by its address (the bundled library's, the MSL's: none);
    /// a class's sidecars (`__fabelica(shape3d(file = ...))`) are beside it
    paths: std::collections::HashMap<usize, std::path::PathBuf>,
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
        MoLib { defs: sources.iter().filter_map(|(file, text)| rumoca_phase_parse::parse_to_ast(text, file).ok()).map(std::sync::Arc::new).collect(), msl: None, paths: Default::default() }
    }

    /// The bundled library, the project's library folders `libs` (packages in folders), the
    /// `.mo` files of a folder, the MSL.
    pub fn for_dir(dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Self {
        static NOMO: std::sync::OnceLock<Vec<std::sync::Arc<rumoca_ir_ast::StoredDefinition>>> = std::sync::OnceLock::new();
        // (a library folder's copy of the Fabelica library, made there to be edited, instead of the bundled one)
        let bundled = if fabelica_lib_in(libs).is_some() { vec![] } else { NOMO.get_or_init(|| MoLib::new(&[("Fabelica/package.mo".to_string(), FABELICA_LIB.to_string())]).defs).clone() };
        let mut lib = MoLib { defs: bundled, msl: None, paths: Default::default() };
        // (its file, so that its resources are found: `modelica://Fabelica/Resources/…`)
        if let Some(d) = lib.defs.first() {
            // (its files there, written where they are missing: its looks' files read before any compile)
            lib.paths.insert(std::sync::Arc::as_ptr(d) as usize, fabelica_root().join("Fabelica").join("package.mo"));
        }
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
        for p in files {
            if let Some(d) = parsed(&p) {
                lib.paths.insert(std::sync::Arc::as_ptr(&d) as usize, p);
                lib.defs.push(d);
            }
        }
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
        self.found(q).map(|(_, c)| c)
    }

    /// A class by its full name and the parsed file it is in.
    fn found(&self, q: &str) -> Option<(&std::sync::Arc<rumoca_ir_ast::StoredDefinition>, &Class)> {
        // (a package may be in several files, `within` it: the first that holds the class, in the
        // files' order; the MSL's thousands by their index, many lookups per symbol)
        fn hit<'a>(d: &'a std::sync::Arc<rumoca_ir_ast::StoredDefinition>, q: &str) -> Option<(&'a std::sync::Arc<rumoca_ir_ast::StoredDefinition>, &'a Class)> {
            class_in(d, q).map(|c| (d, c))
        }
        let Some(at) = self.msl else { return self.defs.iter().find_map(|d| hit(d, q)) };
        let end = at + msl().len();
        self.defs[..at].iter().find_map(|d| hit(d, q)).or_else(|| {
            let mut files: Vec<u32> = q.match_indices('.').map(|m| m.0).chain([q.len()]).filter_map(|i| msl_index().get(&q[..i])).flatten().copied().collect();
            files.sort_unstable();
            files.dedup();
            files.into_iter().find_map(|i| hit(&self.defs[at + i as usize], q))
        }).or_else(|| self.defs[end..].iter().find_map(|d| hit(d, q)))
    }

    /// Which way is up in class `q` where it says none (`shape3d(…, up = …)`, its own or a base's):
    /// the way its parts' looks agree on, at any depth (a station of belts and bottles stands as they
    /// do); none where they disagree or none says.
    pub(super) fn parts_up(&self, q: &str) -> Option<[f64; 3]> {
        fn said(lib: &MoLib, q: &str, depth: usize) -> Option<[f64; 3]> {
            let c = lib.find(q).filter(|_| depth < 16)?;
            match annotation(&c.annotation).get("__fabelica").and_then(|n| n.get("shape3d")).and_then(|s| s.get("up").cloned()) {
                Some(V::Arr(a)) if a.len() == 3 => a.iter().map(|v| if let V::Num(x) = v { Some(*x) } else { None }).collect::<Option<Vec<f64>>>().map(|v| [v[0], v[1], v[2]]),
                _ => c.extends.iter().find_map(|e| lib.resolve(parent(q), &e.base_name.to_string()).and_then(|b| said(lib, &b, depth + 1))),
            }
        }
        fn walk(lib: &MoLib, q: &str, depth: usize, out: &mut Vec<[f64; 3]>) {
            for (_, ty, _, prefix) in lib.members("", q).into_iter().filter(|_| depth < 6) {
                if !prefix.is_empty() || ty.starts_with("Modelica.") || matches!(ty.as_str(), "Real" | "Integer" | "Boolean" | "String") {
                    continue;
                }
                match said(lib, &ty, 0) {
                    Some(u) => out.push(u),
                    None => walk(lib, &ty, depth + 1, out),
                }
            }
        }
        let mut ups = vec![];
        walk(self, q, 0, &mut ups);
        let first = *ups.first()?;
        ups.iter().all(|u| *u == first).then_some(first)
    }

    /// The 3D look of class `q`, its own `shape3d` or a base's (see [Shape3d]; its units not yet).
    fn shape3d(&self, q: &str, depth: usize) -> Option<Shape3d> {
        let c = self.find(q).filter(|_| depth < 16)?;
        let Some(s) = annotation(&c.annotation).get("__fabelica").and_then(|n| n.get("shape3d")).cloned() else {
            return c.extends.iter().find_map(|e| self.resolve(parent(q), &e.base_name.to_string()).and_then(|b| self.shape3d(&b, depth + 1)));
        };
        // (its parts' arguments as written, in their order: a DynamicSelect's dynamic one from [`V`];
        // from `__fabelica(…)` itself, not a Documentation before it that names shape3d, and from its
        // `shape3d(` on, not a `Part(` of another of its entries before it)
        let own = c.annotation.iter().map(|e| e.to_string()).find(|t| t.starts_with("__fabelica(") && t.contains("shape3d")).unwrap_or_default();
        let raw = part_args(own.find("shape3d(").map_or(&own[..], |i| &own[i..]));
        let file = match s.get("file") { Some(V::Str(f)) => f.clone(), _ => String::new() };
        let text = |p: &V, k: &str| match p.get(k) { Some(V::Str(x)) => Some(x.clone()), _ => None };
        let mut parts = match (s.get("parts"), s.get("frames")) {
            (Some(V::Arr(a)), _) => {
                // (the n-th `Part(` written is the n-th call of that name: a call of another name has none there)
                let mut seen = 0;
                a.iter().filter(|p| matches!(p, V::Call(..))).map(|p| {
                    let args = match p {
                        V::Call(f, _) if f.rsplit('.').next() == Some("Part") => {
                            seen += 1;
                            raw.get(seen - 1)
                        }
                        _ => None,
                    };
                    let frame = text(p, "frame").unwrap_or_else(|| "frame_a".into());
                    let raw_arg = |k: &str| args.and_then(|a| a.iter().find(|(n, _)| n == k)).map(|(_, v)| v.clone());
                    let written = |k: &str| raw_arg(k).filter(|v| !v.contains("DynamicSelect"));
                    // (an expression beside a DynamicSelect, `{2*k, 1, DynamicSelect(1, level)}`, [`V`] has not:
                    // as written, each DynamicSelect its dynamic one)
                    let dynamic = |k: &str| written(k).or_else(|| p.get(k).and_then(expr_text)).or_else(|| raw_arg(k).map(|v| dynamic_of(&v))).unwrap_or_default();
                    let (body, into) = (text(p, "body").unwrap_or_default(), text(p, "into").unwrap_or_default());
                    Part3d { name: text(p, "name").unwrap_or_else(|| frame.clone()), frame, scale: dynamic("scale"), opacity: dynamic("opacity"), visible: dynamic("visible"), color: dynamic("color"), color_range: dynamic("colorRange"), density: dynamic("density"), mass: dynamic("mass"), body, into }
                }).collect()
            }
            (_, Some(V::Arr(a))) => a.iter().filter_map(|v| if let V::Str(f) = v { Some(Part3d { name: f.clone(), frame: f.clone(), ..Default::default() }) } else { None }).collect(),
            _ => vec![Part3d { name: "frame_a".into(), frame: "frame_a".into(), ..Default::default() }],
        };
        // (the Body its mass goes into: the one it names or whose frame_a it is drawn at, `rod` of
        // `rod.frame_a`, where that is MultiBody's Body (a BodyBox, a joint has no m, r_CM, I to set);
        // none it names elsewhere: its mesh's centre and inertia are in the frame it is drawn at, a
        // Body's in its frame_a)
        for p in parts.iter_mut() {
            let at_a = p.frame.strip_suffix(".frame_a").unwrap_or_default().to_string();
            let b = if p.body.is_empty() || p.body == at_a { at_a } else { String::new() };
            p.body = if !b.is_empty() && self.type_at(q, &b).as_deref() == Some("Modelica.Mechanics.MultiBody.Parts.Body") { b } else { String::new() };
        }
        // (`modelica://P/x`: in package P's folder, the one its file is in; `P.Sub/x` that folder's Sub/x,
        // however Sub is stored (MLS 13.5); else beside the class's own file)
        let at = match file.starts_with("modelica://") {
            true => self.uri_path(&file),
            false => self.file_of(q).and_then(|f| f.parent()).map(|d| d.join(&file)),
        };
        // (not the bundled library's own: its copy in the app's cache is the app's, not to edit, never changing)
        // (an STL file's there too: the 3D view reads it by its path)
        // (or a STEP file's: its mesh, fabelica#35)
        let lower = file.to_ascii_lowercase();
        let stl = lower.ends_with(".stl") || lower.ends_with(".step") || lower.ends_with(".stp");
        let path = at.as_ref().filter(|p| stl || !p.starts_with(library_dir())).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let (scad, error) = match at {
            // (no file named: said so, not the class's folder read as one)
            _ if file.is_empty() => (String::new(), format!("{q}: its shape3d names no file (shape3d(file = \"{}.scad\"))", q.rsplit('.').next().unwrap_or(q))),
            // (an OpenSCAD file, `.scad`, as the 3D view reads it again and opens it, or an STL file,
            // the look its triangles (mm), its path all the 3D view needs: no other)
            _ if !lower.ends_with(".scad") && !stl => (String::new(), format!("{file}: no OpenSCAD, STL or STEP file (its name ends in .scad, .stl, .step or .stp)")),
            // (its "text" its size and time of change: written again, drawn anew, mo_read_looks)
            Some(p) if stl => match super::class_file::stl_stamp(&p) {
                Some(stamp) => (stamp, String::new()),
                None => (String::new(), format!("{file}: not found ({})", p.display())),
            },
            None if file.starts_with("modelica://") => (String::new(), format!("{file}: no package of that name read from a folder (modelica://Package/path, the package a library folder's or the project's)")),
            // (a class of no file: a model not saved yet, whose look is beside it once it is; the MSL's)
            None => (String::new(), format!("{file}: not found from {q}, which is in no file (save the model: its look is found beside it)")),
            // (a BOM off, as a .mo file's: the 3D view reads the file's own variables at a line's start)
            Some(p) => match look_text(&p) {
                Ok(t) => (t, String::new()),
                Err(e) => (String::new(), e),
            },
        };
        let up = match s.get("up") {
            Some(V::Arr(a)) if a.len() == 3 => a.iter().map(|v| if let V::Num(x) = v { Some(*x) } else { None }).collect::<Option<Vec<f64>>>().map(|v| [v[0], v[1], v[2]]),
            _ => None,
        };
        Some(Shape3d { scad, parts, units: vec![], hidden: vec![], error, path, up })
    }

    /// The type of class `q`'s component at `path` (`sub.rod`), its bases' components too.
    pub(super) fn type_at(&self, q: &str, path: &str) -> Option<String> {
        path.split('.').try_fold(q.to_string(), |cur, seg| self.members("", &cur).into_iter().find(|m| m.0 == seg).map(|m| m.1))
    }

    /// Whether class `q` has a World of its own, `inner … World world`: a model that runs alone (not
    /// one to mount on another's).
    pub fn has_world(&self, q: &str) -> bool {
        self.has_world_in(q, 0)
    }
    /// (its bases' too: one it inherits, `extends BaseStation`)
    fn has_world_in(&self, q: &str, depth: usize) -> bool {
        let Some(c) = self.find(q).filter(|_| depth < 16) else { return false };
        c.components.values().any(|comp| comp.inner && self.resolve(q, &comp.type_name.to_string()).as_deref() == Some("Modelica.Mechanics.MultiBody.World"))
            || c.extends.iter().filter_map(|e| self.resolve(parent(q), &e.base_name.to_string())).any(|b| self.has_world_in(&b, depth + 1))
    }

    /// Class `q`'s protected parameters and its constants with a binding (none of them in its symbol's
    /// parameters), its bases' first (see [Shape3d]).
    fn hidden_params(&self, q: &str, depth: usize) -> Vec<(String, String)> {
        let Some(c) = self.find(q).filter(|_| depth < 16) else { return vec![] };
        let mut out: Vec<(String, String)> = vec![];
        for e in &c.extends {
            let Some(b) = self.resolve(parent(q), &e.base_name.to_string()) else { continue };
            let mut base = self.hidden_params(&b, depth + 1);
            // (one its extends sets, `extends Cap(housing = 0.4)`: so, as [Self::draw_as] does a parameter's default)
            for m in e.modifications.iter().filter(|m| !m.redeclare) {
                if let Some((target, Some(value))) = modified(&m.expr) {
                    if let Some(h) = base.iter_mut().find(|h| h.0 == target) {
                        h.1 = value.to_string();
                    }
                }
            }
            out.append(&mut base);
        }
        for (name, comp) in &c.components {
            let v = format!("{:?}", comp.variability);
            if v.contains("Constant") || (comp.is_protected && v.contains("Parameter")) {
                if let Some(b) = &comp.binding {
                    out.push((name.clone(), b.to_string()));
                }
            }
        }
        out
    }

    /// These classes with model `src` read first, before the folder's file of its name (a diagram as it is
    /// now, saved or not); how many classes its text holds.
    pub(super) fn with_diagram(&self, src: &str) -> (MoLib, usize) {
        let mut lib = MoLib::new(&[("diagram".into(), src.to_string())]);
        let at = lib.defs.len();
        lib.defs.extend(self.defs.iter().cloned());
        lib.msl = self.msl.map(|m| m + at);
        lib.paths = self.paths.clone();
        (lib, at)
    }

    /// The material flow's parts in class `q` at any depth (a factory of stations, each a model of its
    /// parts): each component whose class `is_part` says, by its path from `q` (`at` the path so far:
    /// `a5.filler`; an array's elements each, `robot[2].gripper`), its class, the class that declares it
    /// and its modifiers (`Workpiece = "…"`): its declaration's, and over them those from outside, `outer`
    /// (the modifiers of `q`'s instance by their paths from it, `source.Workpiece`: the outermost one
    /// counts, MLS 7.2.4); into the others' classes, inherited ones too, not into the MSL's. An array's size
    /// a parameter gives, `robot[n]`, as `outer` or its class's default sets it. Not a conditional part (it
    /// may not be there), not an outer one (it is elsewhere), not a protected one inside a part (bound from
    /// outside, as Modelica does not let it be; `binds`: the parts found are bound so), not an array of a
    /// size worked out otherwise.
    pub(super) fn flow_in(&self, q: &str, at: &str, depth: usize, outer: &[Mod], outer_subs: &[Vec<usize>], is_part: &dyn Fn(&str) -> bool, binds: bool, out: &mut Vec<FlowFound>) {
        let Some(c) = self.find(q).filter(|_| depth < 8) else { return };
        for e in &c.extends {
            if let Some(b) = self.resolve(parent(q), &e.base_name.to_string()).filter(|b| !b.starts_with("Modelica.")) {
                let (mods, ms) = self.extends_mods(q, e, outer, outer_subs);
                self.flow_in(&b, at, depth + 1, &mods, &ms, is_part, binds, out);
            }
        }
        for (name, comp) in &c.components {
            let v = format!("{:?}", comp.variability);
            let t = comp.type_name.to_string();
            // (nor a protected one inside a part: its outputs bound from outside, `a5(filler.FlowCount = …)`,
            // Modelica refuses; the model's own, and those of its bases, are its own to bind)
            if v.contains("Parameter") || v.contains("Constant") || comp.outer || comp.condition.is_some() || comp.is_protected && !at.is_empty() && binds || matches!(t.as_str(), "Real" | "Integer" | "Boolean" | "String") {
                continue;
            }
            // (an MSL class only as a part asked for, a MultiBody shape; not looked into)
            let Some(ty) = self.resolve(q, &t).filter(|ty| !ty.starts_with("Modelica.") || is_part(ty)) else { continue };
            let part = is_part(&ty);
            if !part && self.find(&ty).is_none_or(|k| k.components.is_empty() && k.extends.is_empty()) {
                continue;
            }
            let (mods, kept) = self.mods_of(q, name, comp, outer);
            let mut ms: Vec<Vec<usize>> = kept.iter().map(|&i| outer_subs.get(i).cloned().unwrap_or_default()).collect();
            ms.resize(mods.len(), vec![]);
            let Some(subs) = self.elements(q, comp, outer) else { continue };
            for sub in subs {
                let path = if sub.is_empty() { format!("{at}{name}") } else { format!("{at}{name}[{sub}]") };
                // (this element's subscripts after those of the levels before, each modifier's; not one's
                // with `each` before it at this level)
                let here: Vec<usize> = sub.split(',').filter_map(|k| k.parse().ok()).collect();
                let ms_k: Vec<Vec<usize>> = ms.iter().zip(&mods).map(|(s, m)| if m.2.first() == Some(&true) { s.clone() } else { [s.as_slice(), &here].concat() }).collect();
                if part {
                    let desc = comp.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ");
                    out.push(FlowFound { path, ty: ty.clone(), owner: q.to_string(), mods: mods.iter().map(|m| (m.0.clone(), m.1.clone())).collect(), subs: ms_k, desc });
                } else {
                    self.flow_in(&ty, &format!("{path}."), depth + 1, &mods, &ms_k, is_part, binds, out);
                }
            }
        }
    }

    /// The modifiers an extends clause `e` of class `q` gives its base, by their paths from it: those
    /// from outside, `outer` (`subs` theirs), over its own.
    fn extends_mods(&self, q: &str, e: &rumoca_ir_ast::Extend, outer: &[Mod], subs: &[Vec<usize>]) -> (Vec<Mod>, Vec<Vec<usize>>) {
        let (mut mods, mut ms) = (outer.to_vec(), subs.to_vec());
        let from = mods.len();
        e.modifications.iter().for_each(|m| flat_arg("", &[], &m.expr, m.each, &mut mods));
        ms.resize(mods.len(), vec![]);
        self.absolute_workpieces(q, &mut mods[from..]);
        (mods, ms)
    }

    /// The modifiers of class `q`'s component `name`, each by its path from it: those from outside,
    /// `outer` (by their paths from `q`; `kept` which of them), over its declaration's.
    fn mods_of(&self, q: &str, name: &str, comp: &rumoca_ir_ast::Component, outer: &[Mod]) -> (Vec<Mod>, Vec<usize>) {
        let (mut mods, mut kept) = (vec![], vec![]);
        for (i, (k, v, eachs)) in outer.iter().enumerate() {
            if let Some(k) = k.strip_prefix(name).and_then(|k| k.strip_prefix('.')) {
                // (its `each` before `name` was of the elements of `q`'s instance, done)
                mods.push((k.to_string(), v.clone(), eachs.get(1..).unwrap_or_default().to_vec()));
                kept.push(i);
            }
        }
        let from = mods.len();
        flat_mods(comp, &mut mods);
        self.absolute_workpieces(q, &mut mods[from..]);
        (mods, kept)
    }

    /// The subscripts of class `q`'s component `comp`'s elements, `2`, `1,2` (a scalar's: one, empty),
    /// its size a number or a parameter of `q` as set from outside, `outer`, or by its default; none of a
    /// size worked out otherwise, nor of one 0.
    fn elements(&self, q: &str, comp: &rumoca_ir_ast::Component, outer: &[Mod]) -> Option<Vec<String>> {
        let size = |e: &str| e.trim().parse::<usize>().ok().or_else(|| {
            let v = outer.iter().find(|m| m.0 == e.trim()).map(|m| m.1.clone()).or_else(|| self.param_value(q, e.trim(), 0))?;
            v.trim().parse::<usize>().ok()
        });
        let shape: Vec<usize> = if comp.shape_expr.len() > comp.shape.len() { comp.shape_expr.iter().map(|e| size(&e.to_string())).collect::<Option<_>>()? } else { comp.shape.clone() };
        if shape.contains(&0) {
            return None;
        }
        let mut subs = vec![String::new()];
        for n in &shape {
            subs = subs.iter().flat_map(|s| (1..=*n).map(move |k| if s.is_empty() { k.to_string() } else { format!("{s},{k}") })).collect();
        }
        Some(subs)
    }

    /// Modifiers written in class `q`: a source's Workpiece class, `"Bottle"`, by its full name as seen
    /// from `q`, `"P.Bottle"`, where it is one: the same class wherever the part is that it reaches.
    fn absolute_workpieces(&self, q: &str, mods: &mut [Mod]) {
        for (_, v, _) in mods.iter_mut().filter(|(k, _, _)| k == "Workpiece" || k.ends_with(".Workpiece")) {
            let name = v.trim().trim_matches('"');
            if let Some(full) = self.resolve(q, name).filter(|_| v.trim().starts_with('"') && !name.is_empty()) {
                *v = format!("\"{full}\"");
            }
        }
    }

    /// The MultiBody shapes inside the model's parts (a station's FixedShape, `station.looks.panel`), which the
    /// 3D view does not find among the diagram's parts: each by its path, its class and the modifiers its
    /// look goes by (its `shapeType`, `extra`, …: a String is no value of the run), its declaration's and
    /// those from outside ([`Self::flow_in`]); a shape the diagram places itself not.
    pub(super) fn msl_shapes(&self, src: &str, scope: &str) -> Vec<(String, String, String)> {
        const SHAPES: [&str; 12] = ["Modelica.Mechanics.MultiBody.Visualizers.FixedShape", "Modelica.Mechanics.MultiBody.Visualizers.FixedShape2", "Modelica.Mechanics.MultiBody.Parts.BodyShape", "Modelica.Mechanics.MultiBody.Parts.FixedTranslation", "Modelica.Mechanics.MultiBody.Parts.FixedRotation", "Modelica.Mechanics.MultiBody.Parts.Fixed", "Modelica.Mechanics.MultiBody.Parts.BodyBox", "Modelica.Mechanics.MultiBody.Parts.BodyCylinder", "Modelica.Mechanics.MultiBody.Forces.Spring", "Modelica.Mechanics.MultiBody.Forces.SpringDamperParallel", "Modelica.Mechanics.MultiBody.Forces.SpringDamperSeries", "Fabelica.Handling.Fixture"];
        let (doc, _) = self.with_diagram(src);
        let mut found = vec![];
        // (a protected one too: its look read, nothing bound)
        doc.flow_in(scope, "", 0, &[], &[], &|ty| SHAPES.contains(&ty), false, &mut found);
        // (the model's own components the diagram draws; one it inherits, `panel` of a base, not)
        let own: Vec<String> = doc.find(scope).map_or(vec![], |c| c.components.keys().cloned().collect());
        found.into_iter().filter(|f| f.path.contains('.') || !own.contains(&f.path.split('[').next().unwrap_or(&f.path).to_string())).map(|f| {
            let mods: Vec<String> = f.mods.iter().filter(|(k, _)| matches!(k.as_str(), "shapeType" | "extra" | "innerDiameter" | "numberOfWindings" | "File")).map(|(k, v)| format!("{k} = {v}")).collect();
            (f.path, f.ty, mods.join(", "))
        }).collect()
    }

    /// What a run of model `src` (its class `scope`) asks of its compile for the parts of a 3D look
    /// in it ([ShapeAsks]), the model's text read first, before the folder's file of its name.
    /// `own`: the document's own file, saved or not (an example the start page opens in a folder,
    /// unwritten): where its classes' looks are beside it, the file there or not.
    pub(super) fn shape_asks(&self, src: &str, scope: &str, own: Option<&std::path::Path>) -> ShapeAsks {
        let (mut lib, at) = self.with_diagram(src);
        // (the diagram's own file, in its folder: where a look of its own, its inner classes' too, is
        // beside it; one saved there, else the one it is to be, `own`)
        // (it parsed: else the first is the bundled library's, its resources not to be looked for there)
        if let (Some(d), Some(p)) = (lib.defs.first().filter(|_| at == 1), self.file_of(scope).cloned().or_else(|| own.map(|o| o.to_path_buf()))) {
            lib.paths.insert(std::sync::Arc::as_ptr(d) as usize, p);
        }
        let (mut found, mut world) = (vec![], None);
        // (the model's own look first: its parts at its components' frames, `body2.frame_a`)
        if lib.shape3d(scope, 0).is_some() {
            found.push((String::new(), String::new(), scope.to_string()));
        }
        lib.shaped_in(scope, "", "", 0, &[], &mut found, &mut world);
        let mut asks = ShapeAsks::default();
        if found.is_empty() && world.is_none() {
            return asks; // (no part of a look, no World: nothing asked, the model compiled as it is)
        }
        for (inst, one, ty) in found {
            let Some(d) = lib.symbol_in("", &ty) else { continue };
            let Some(shape) = d.shape3d.clone() else { continue };
            let (mut wanted, mut skipped) = (vec![], vec![]);
            let publics: Vec<String> = d.params.iter().map(|p| p.0.clone()).collect();
            for name in d.params.iter().map(|p| &p.0).chain(shape.hidden.iter().map(|h| &h.0)) {
                // (a number, a Boolean as one, an array of numbers, an enumeration's literal by its
                // number; a String, an array of arrays: none)
                let Some((pt, dims)) = lib.param_type(&ty, name, 0) else { continue };
                let literals = lib.find(&pt).map(|c| c.enum_literals.iter().map(|l| l.ident.text.to_string()).collect::<Vec<_>>()).unwrap_or_default();
                let v = format!("shape3d__{}", asks.decls.len());
                // (the model's own: its parameter by its name; a part's protected one, which Modelica reads
                // not from outside (OpenModelica refuses `lift.Housing`), by its binding as the part sees it)
                let of = match shape.hidden.iter().find(|h| &h.0 == name).filter(|_| !one.is_empty()) {
                    None if one.is_empty() => name.clone(),
                    None => format!("{one}.{name}"),
                    Some((_, b)) => match from_outside(b, &one, &shape.hidden, &publics, 0) {
                        Some(x) => format!("({x})"),
                        None => {
                            skipped.push(name.clone());
                            continue;
                        }
                    },
                };
                // (an array the model's own part gives in numbers, by its modifier, `frame(StartX = {1, 2})`,
                // or by its class's default, `Color = {217, 214, 219}`: those values, no variable to read them
                // by (one an element, the run working each out every step: B1's frame, ducts and tank a
                // fifth of its run))
                // ponytail: the text's values, not a run's --param of the array (none sets an array)
                if dims == 1 && !one.is_empty() && !one.contains(['.', '[']) {
                    let given = lib.find(scope).and_then(|c| c.components.get(&one)).map(|c| c.modifications.get(name).map(|e| e.to_string()));
                    if let Some(values) = given.and_then(|m| m.or_else(|| lib.param_value(&ty, name, 0))).and_then(|t| numbers(&t)) {
                        wanted.push((name.clone(), format!("={}", serde_json::Value::from(values)), true, literals));
                        continue;
                    }
                }
                let decl = match (lib.builtin(&pt, 0), dims) {
                    (_, 0) if !literals.is_empty() => format!("Real {v} = Integer({of});"),
                    (Some("Boolean"), 0) => format!("Real {v} = if {of} then 1 else 0;"),
                    (Some("Real" | "Integer"), 0) => format!("Real {v} = {of};"),
                    (Some("Real" | "Integer"), 1) => format!("Real {v}[:] = {of};"),
                    _ => {
                        skipped.push(name.clone());
                        continue;
                    }
                };
                asks.decls.push(decl);
                wanted.push((name.clone(), v, dims > 0, literals));
            }
            asks.parts.push((inst, shape, wanted, skipped));
        }
        if let Some((_, w)) = world {
            asks.decls.push(format!("Real shape3d__n[3] = {w}.n;"));
            asks.world = Some("shape3d__n".into());
        }
        asks
    }

    /// The parts of class `q` whose class has a 3D look, and their parts' (see [Shaped]): `at` its
    /// path so far (`[]` after an array's name), `first` the same with an array's first element
    /// (`bottle[1]`), the class; the World's path. An array's elements each (`line[2]`) where a modifier
    /// without `each` may give them values of their own, `line[2](belt(Speed = {100, 300}))`, and its
    /// size is known ([`Self::elements`]); `outer` the modifiers of `q`'s instance ([`Self::flow_in`]'s).
    /// Not a conditional part (it may not be there), not an outer one (it is elsewhere), not into the
    /// MSL's classes (none has a look).
    fn shaped_in(&self, q: &str, at: &str, first: &str, depth: usize, outer: &[Mod], out: &mut Vec<(String, String, String)>, world: &mut Option<(usize, String)>) {
        let Some(c) = self.find(q).filter(|_| depth < 8) else { return };
        for e in &c.extends {
            if let Some(b) = self.resolve(parent(q), &e.base_name.to_string()).filter(|b| !b.starts_with("Modelica.")) {
                self.shaped_in(&b, at, first, depth + 1, &self.extends_mods(q, e, outer, &[]).0, out, world);
            }
        }
        for (name, comp) in &c.components {
            let v = format!("{:?}", comp.variability);
            let t = comp.type_name.to_string();
            // (nor an array of none, `b[0]`: no first element to read; one of a size a parameter gives
            // that is 0: the compile refuses, run without, see `start_as`)
            if v.contains("Parameter") || v.contains("Constant") || comp.outer || comp.condition.is_some() || comp.shape.contains(&0) || matches!(t.as_str(), "Real" | "Integer" | "Boolean" | "String") {
                continue;
            }
            let Some(ty) = self.resolve(q, &t) else { continue };
            let dims = comp.shape_expr.len().max(comp.shape.len());
            let (mods, _) = self.mods_of(q, name, comp, outer);
            // (each element, where they may differ; else all as the first, asked once)
            let own = dims > 0 && mods.iter().any(|m| m.2.first() == Some(&false));
            let each: Vec<(String, String)> = match self.elements(q, comp, outer).filter(|_| own) {
                Some(subs) => subs.iter().map(|k| (format!("{at}{name}[{k}]"), format!("{first}{name}[{k}]"))).collect(),
                None => vec![(format!("{at}{name}{}", if dims > 0 { "[]" } else { "" }), format!("{first}{name}{}", if dims > 0 { format!("[{}]", vec!["1"; dims].join(",")) } else { String::new() }))],
            };
            for (path, one) in each {
                // (the model's own World, inherited too; where it has none, a part's of its own, `it.world` of
                // a class seen alone; not one deeper, `st.arm.world`, maybe none of a class redeclared, `Arm =
                // ArmB`; nor one of an array, `w[n]`, which may have no first: its up not asked)
                if ty == "Modelica.Mechanics.MultiBody.World" {
                    let level = at.matches('.').count();
                    if !one.contains('[') && (level == 0 && world.as_ref().is_none_or(|w| w.0 > 0) || level == 1 && world.is_none()) {
                        *world = Some((level, one));
                    }
                    continue;
                }
                if ty.starts_with("Modelica.") {
                    continue;
                }
                if self.shape3d(&ty, 0).is_some() {
                    out.push((path.clone(), one.clone(), ty.clone()));
                }
                self.shaped_in(&ty, &format!("{path}."), &format!("{one}."), depth + 1, &mods, out, world);
            }
        }
    }

    /// The type of class `q`'s parameter `name` (its full name, or Real, Integer, Boolean, String)
    /// and how many dimensions it has, where it or a base declares it.
    pub(super) fn param_type(&self, q: &str, name: &str, depth: usize) -> Option<(String, usize)> {
        let c = self.find(q).filter(|_| depth < 16)?;
        if let Some(comp) = c.components.get(name) {
            let t = comp.type_name.to_string();
            let full = if matches!(t.as_str(), "Real" | "Integer" | "Boolean" | "String") { t } else { self.resolve(q, &t)? };
            // (its type's own dimensions too: `Types.Axis n` a Real[3])
            return Some((full.clone(), comp.shape_expr.len().max(comp.shape.len()) + self.type_dims(&full, 0)));
        }
        c.extends.iter().find_map(|e| self.resolve(parent(q), &e.base_name.to_string()).and_then(|b| self.param_type(&b, name, depth + 1)))
    }

    /// The dimensions a type has of its own (`type Axis = Real[3]`: 1), its bases' with them.
    fn type_dims(&self, q: &str, depth: usize) -> usize {
        let Some(c) = self.find(q).filter(|_| depth < 16) else { return 0 };
        c.array_subscripts.len() + c.extends.iter().filter_map(|e| self.resolve(parent(q), &e.base_name.to_string())).map(|b| self.type_dims(&b, depth + 1)).max().unwrap_or(0)
    }

    /// The built-in type a type is (`SI.Length`: Real), none for an enumeration.
    fn builtin(&self, q: &str, depth: usize) -> Option<&'static str> {
        if let Some(b) = ["Real", "Integer", "Boolean", "String"].into_iter().find(|b| *b == q) {
            return Some(b);
        }
        let c = self.find(q).filter(|c| depth < 16 && c.enum_literals.is_empty())?;
        c.extends.iter().find_map(|e| {
            let n = e.base_name.to_string();
            self.builtin(&n, depth + 1).or_else(|| self.resolve(parent(q), &n).and_then(|b| self.builtin(&b, depth + 1)))
        })
    }

    /// The unit of class `q`'s parameter `name`: as its declaration sets it (`Real L(unit = "m")`),
    /// else its type's (`SI.Length`), where it or a base declares it.
    fn param_unit(&self, q: &str, name: &str, depth: usize) -> Option<String> {
        let c = self.find(q).filter(|_| depth < 16)?;
        if let Some(comp) = c.components.get(name) {
            if let Some(u) = comp.modifications.get("unit") {
                return Some(u.to_string().trim_matches('"').to_string());
            }
            return self.resolve(q, &comp.type_name.to_string()).and_then(|t| self.type_unit(&t, 0));
        }
        c.extends.iter().find_map(|e| self.resolve(parent(q), &e.base_name.to_string()).and_then(|b| self.param_unit(&b, name, depth + 1)))
    }

    /// The file a `modelica://P/x` URI names (MLS 13.5): in package P's folder, the one its file is in;
    /// `P.Sub/x` that folder's Sub/x, however Sub is stored. None: no package P read from a folder.
    pub(super) fn uri_path(&self, uri: &str) -> Option<std::path::PathBuf> {
        let (pkg, rest) = uri.strip_prefix("modelica://")?.split_once('/')?;
        // (in the package's folder: not out of it by `..`)
        if rest.split(['/', '\\']).any(|s| unescape(s) == "..") {
            return None;
        }
        let mut subs = pkg.split('.');
        let mut d = self.file_of(subs.next()?)?.parent()?.to_path_buf();
        d.extend(subs);
        Some(d.join(unescape(rest)))
    }

    /// The file a class is written in, if it was read from one (the bundled library's: [fabelica_root]'s; not the MSL).
    fn file_of(&self, q: &str) -> Option<&std::path::PathBuf> {
        self.found(q).and_then(|(d, _)| self.paths.get(&(std::sync::Arc::as_ptr(d) as usize)))
    }

    /// What class `q`'s diagram inherits (a model that `extends` another shows that one's parts and
    /// connections, as Modelica tools draw them): each base by its full name, its components and
    /// connections as its own text has them, their classes by their full names as the base sees them;
    /// a base's bases before it, each once.
    pub fn inherited_items(&self, q: &str) -> Vec<(String, Vec<Item>)> {
        let mut out = vec![];
        self.inherited_into(q, 0, &mut out);
        out
    }
    fn inherited_into(&self, q: &str, depth: usize, out: &mut Vec<(String, Vec<Item>)>) {
        let Some(c) = self.find(q).filter(|_| depth < 8) else { return };
        for e in &c.extends {
            let Some(b) = self.resolve(parent(q), &e.base_name.to_string()) else { continue };
            if out.iter().any(|(n, _)| *n == b) {
                continue;
            }
            self.inherited_into(&b, depth + 1, out);
            // (its text in its file: a package's file holds it among others)
            let Some(src) = self.file_of(&b).and_then(|p| std::fs::read(p).ok()).map(|t| crate::schematic::decode(&t)) else { continue };
            let src = src.trim_start_matches('\u{feff}');
            let Some((from, to)) = class_range(src, &b) else { continue };
            let mut items: Vec<Item> = load(&src[from..to]).into_iter().filter_map(|it| match it {
                Item::Sym { sym, x, y, rot, attrs, extra } => Some(Item::Sym { sym: self.resolve(&b, &sym).unwrap_or(sym), x, y, rot, attrs, extra }),
                Item::Conn { .. } => Some(it),
                _ => None,
            }).collect();
            // (its parts of no placement, a tool's model with no diagram: on a grid 50 apart, `Unplaced`, the
            // diagram lays them out to draw them)
            // (parts only: a model, block or connector, not a variable of a type, `SI.Pressure dp`, nor a record)
            let part = |ty: &str| self.resolve(&b, ty).and_then(|q| self.find(&q)).is_some_and(|k| matches!(k.class_type.as_str(), "model" | "block" | "connector" | "class"));
            let free: Vec<_> = unplaced(&src[from..to]).into_iter().filter(|(ty, ..)| part(ty)).collect();
            let cols = (free.len() as f64).sqrt().ceil().max(1.0) as usize;
            items.extend(free.into_iter().enumerate().map(|(k, (ty, inst, mods))| {
                let mut attrs = std::collections::BTreeMap::from([("InstName".to_string(), inst), ("Unplaced".to_string(), "1".to_string())]);
                if !mods.is_empty() {
                    attrs.insert("Modifiers".into(), mods);
                }
                Item::Sym { sym: self.resolve(&b, &ty).unwrap_or(ty), x: (k % cols) as i32 * 400, y: (k / cols) as i32 * 400, rot: "R0".into(), attrs, extra: vec![] }
            }));
            out.push((b, items));
        }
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
            // (a Boolean's, a BooleanOutput's too, `BooleanOutput Y = VOut`, switched as one; an Integer's or a
            // String's not at all: a run forces Reals and Booleans)
            let last = ty.rsplit('.').next().unwrap_or("");
            if last.starts_with("Integer") || last == "String" {
                continue;
            }
            out.retain(|(n, ..)| n != name); // (a derived class's own binding: its)
            out.push((name.clone(), self.rooted(q, &binding.to_string()), last.starts_with("Boolean")));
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

    /// Whether class `q` is `base` or extends it, through its bases.
    pub(super) fn extends_class(&self, q: &str, base: &str, depth: usize) -> bool {
        q == base || self.find(q).filter(|_| depth < 12).is_some_and(|c| c.extends.iter().any(|e| self.resolve(parent(q), &e.base_name.to_string()).is_some_and(|b| self.extends_class(&b, base, depth + 1))))
    }

    /// Whether class `q` is the Fabelica library's or extends one of its classes (a superstate of a
    /// diagram's folder, `extends SuperStep`): its icon the library's, its colors the palette's.
    pub(super) fn of_library(&self, q: &str, depth: usize) -> bool {
        q.starts_with("Fabelica.") || self.find(q).filter(|_| depth < 12).is_some_and(|c| c.extends.iter().any(|e| self.resolve(parent(q), &e.base_name.to_string()).is_some_and(|b| self.of_library(&b, depth + 1))))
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
                // (as MSL's dialogs have them: a parameter on a tab of its own, `Dialog(tab = "Animation")`;
                // a variable whose start value the dialog shows, `phi(start = 0)` of a Revolute)
                let dialog = annotation(&comp.annotation).get("Dialog").cloned();
                let tab = dialog.as_ref().and_then(|g| match g.get("tab") { Some(V::Str(t)) if t != "General" => Some(t.clone()), _ => None });
                let desc = || comp.description.iter().map(|t| t.text.trim_matches('"').to_string()).collect::<Vec<_>>().join(" ");
                let variability = format!("{:?}", comp.variability);
                // (or one meant to be a state, as MultiBody's joints mark theirs: `phi(stateSelect = …)`, not `avoid`)
                let shown = dialog.as_ref().is_some_and(|g| matches!(g.get("showStartAttribute"), Some(V::Ref(r)) if r == "true"));
                let state = comp.modifications.get("stateSelect").is_some_and(|e| {
                    let t = e.to_string();
                    !t.ends_with("never") && !t.ends_with("avoid")
                });
                if !variability.contains("Parameter") && !variability.contains("Constant") && !comp.is_protected && (shown || state) && !d.starts.iter().any(|p| p.0 == *name) {
                    d.starts.push((name.clone(), comp.modifications.get("start").map(|e| e.to_string()).unwrap_or_default(), desc()));
                    d.tabs.extend(tab.clone().map(|t| (name.clone(), t)));
                }
                // (and an input its class puts into the dialog, MLS 18.7: a StateGraph transition's
                // `condition`, a BooleanExpression's `y`: an expression the instance binds)
                let asked = format!("{:?}", comp.causality).starts_with("Input") && dialog.is_some() && comp.binding.is_some();
                if (variability.contains("Parameter") || asked) && !comp.is_protected && !d.params.iter().any(|p| p.0 == *name) {
                    // (none bound: its start value, what Modelica takes then, a Body's `m(start = 1)`)
                    let dflt = comp.binding.as_ref().map(|e| e.to_string()).or_else(|| comp.modifications.get("start").map(|e| e.to_string())).unwrap_or_default();
                    d.params.push((name.clone(), dflt, desc()));
                    d.tabs.extend(tab.map(|t| (name.clone(), t)));
                    let ty = self.resolve(q, &comp.type_name.to_string()).and_then(|t| self.find(&t));
                    if ty.is_some_and(|t| !t.enum_literals.is_empty()) {
                        d.enums.push(name.clone());
                    }
                    // (an Integer, or a type of one, `type Count = Integer(min = 1)`, of one of those …)
                    // (each base looked up where the type that names it is)
                    let (mut at, mut int) = (self.resolve(q, &comp.type_name.to_string()), comp.type_name.to_string() == "Integer");
                    for _ in 0..8 {
                        let Some(full) = at.clone().filter(|_| !int) else { break };
                        let Some(base) = self.find(&full).and_then(|c| c.extends.first()).map(|e| e.base_name.to_string()) else { break };
                        int = base == "Integer";
                        at = self.resolve(parent(&full), &base);
                    }
                    if int {
                        d.ints.push(name.clone());
                    }
                }
            }
            let Some(ty) = self.resolve(q, &comp.type_name.to_string()) else { continue };
            let Some(conn) = self.is_connector(&ty) else { continue };
            // (a conditional connector, `if useHeatPort`, its parameter's default false: not among its
            // connectors, there for a component that sets it, `cond_pins`)
            let off = comp.condition.as_ref().map(|e| e.to_string()).filter(|e| self.condition(q, e) == Some(false));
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
            let look: Vec<MoShape> = base.mo.into_iter().map(|mut s| {
                s.pin = name.clone();
                s
            }).collect();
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
            let pin = Pin { x: x.round() as i32, y: y.round() as i32, name: name.clone(), domain: self.domain(&ty, conn).into(), dir: dir.into(), medium, dim, along, seg, start, desc, ..Default::default() };
            match off {
                Some(cond) => d.cond_pins.push(Pin { cond, mo: look, ..pin }),
                None => {
                    d.mo.extend(look);
                    d.pins.push(pin);
                }
            }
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
    /// Whether member `m` of class `name` (by `scope`), its own or a base's, is an array (`Ok[N]`).
    pub fn member_is_array(&self, scope: &str, name: &str, m: &str) -> bool {
        fn walk(lib: &MoLib, q: &str, m: &str, depth: usize) -> Option<bool> {
            let c = lib.find(q).filter(|_| depth < 16)?;
            if let Some(comp) = c.components.get(m) {
                return Some(comp.shape_expr.len().max(comp.shape.len()) > 0);
            }
            c.extends.iter().find_map(|e| walk(lib, &lib.resolve(parent(q), &e.base_name.to_string())?, m, depth + 1))
        }
        self.resolve(scope, name).and_then(|q| walk(self, &q, m, 0)).unwrap_or(false)
    }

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

    /// The value class `q` gives its parameter `name`: its own binding, else its extends' modifier
    /// (`extends SuperStep(nOut = 0)`), else its bases'.
    pub(super) fn param_value(&self, q: &str, name: &str, depth: usize) -> Option<String> {
        let c = self.find(q).filter(|_| depth < 16)?;
        if let Some(comp) = c.components.get(name) {
            return comp.binding.as_ref().map(|b| b.to_string());
        }
        for e in &c.extends {
            for m in e.modifications.iter().filter(|m| !m.redeclare) {
                if let Some((target, Some(value))) = modified(&m.expr) {
                    if target == name {
                        return Some(value.to_string());
                    }
                }
            }
        }
        c.extends.iter().find_map(|e| self.resolve(parent(q), &e.base_name.to_string()).and_then(|b| self.param_value(&b, name, depth + 1)))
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
        let mut d = SymbolDef { name: crate::schematic::sym_key(name), desc, isa: self.of_library(&q, 0), ..Default::default() };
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
        if let Some(mut s) = self.shape3d(&q, 0) {
            s.hidden = self.hidden_params(&q, 0);
            s.units = d.params.iter().map(|p| &p.0).chain(s.hidden.iter().map(|h| &h.0)).filter_map(|n| self.param_unit(&q, n, 0).map(|u| (n.clone(), u))).collect();
            d.shape3d = Some(s);
        }
        if let Some(conn) = self.is_connector(&q) {
            // (a connector placed in a diagram: a pin itself, at its centre; the canvas names it)
            d.pins = vec![Pin { name: String::new(), domain: self.domain(&q, conn).into(), ..Default::default() }];
        }
        Some(d)
    }
}

#[cfg(test)]
mod tests {
    /// A station of the library's z-up parts stands as they do; one of no look says none.
    #[test]
    fn a_class_stands_as_its_parts_do() {
        let text = "package P\n  model Plant\n    Fabelica.Handling.Conveyor belt;\n  end Plant;\n  model Station\n    Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a;\n    Plant plant;\n    parameter Real k = 1;\n  end Station;\n  model Plain\n    Modelica.Blocks.Sources.Constant c;\n  end Plain;\nend P;\n";
        let (lib, _) = super::MoLib::for_dir(None, &[]).with_diagram(text);
        assert_eq!(lib.parts_up("P.Station"), Some([0.0, 0.0, 1.0]));
        assert_eq!(lib.parts_up("P.Plain"), None);
    }

    /// An array's value of one for each element taken at the level it is written: a station's own
    /// `rx[2](Topic = {…})` by rx's subscript, the factory's `st[2](rx(…))` by st's, its
    /// `st[2](each rx(…))` by rx's (fabelica#41), `st[2](one(each …))` by st's alone.
    #[test]
    fn each_modifier_knows_its_subscripts() {
        let text = "package P\n  model Station\n    Fabelica.Automation.MQTT.Subscribe rx[2](Topic = {\"a/1\", \"a/2\"});\n    Fabelica.Automation.MQTT.Subscribe one;\n  end Station;\n  model Factory\n    Station st[2](one(Topic = {\"s/1\", \"s/2\"}));\n    Station ev[2](each rx(Topic = {\"e/1\", \"e/2\"}), one(each QoS = 1));\n  end Factory;\nend P;\n";
        let (lib, _) = super::MoLib::for_dir(None, &[]).with_diagram(text);
        let mut found = vec![];
        lib.flow_in("P.Factory", "", 0, &[], &[], &|ty| ty == "Fabelica.Automation.MQTT.Subscribe", true, &mut found);
        let subs = |path: &str, n: &str| found.iter().find(|f| f.path == path).map(|f| f.subs[f.mods.iter().position(|m| m.0 == n).unwrap()].clone());
        assert_eq!(subs("st[1].rx[2]", "Topic"), Some(vec![2]));
        assert_eq!(subs("st[2].one", "Topic"), Some(vec![2]));
        assert_eq!(subs("ev[2].rx[1]", "Topic"), Some(vec![1]));
        assert_eq!(subs("ev[2].one", "QoS"), Some(vec![2]));
        let topic = found.iter().find(|f| f.path == "ev[2].rx[1]").and_then(|f| f.mods.iter().find(|m| m.0 == "Topic")).map(|m| m.1.clone());
        assert_eq!(topic.as_deref(), Some("{\"e/1\", \"e/2\"}"));
    }

    /// A look part's colour (fabelica#32): its dynamic expression and its range as written.
    #[test]
    fn a_look_part_reads_its_colour() {
        let text = "package P\n  model Cell\n    input Real T;\n    annotation(__fabelica(shape3d(file = \"C.scad\", parts = {Part(name = \"water\", frame = \"frame_a\", color = DynamicSelect(20, T), colorRange = {20, 80}), Part(name = \"tube\", frame = \"frame_a\", color = {200, 220, 240})})));\n  end Cell;\nend P;\n";
        let (lib, _) = super::MoLib::for_dir(None, &[]).with_diagram(text);
        let parts = lib.shape3d("P.Cell", 0).unwrap().parts;
        assert_eq!((parts[0].color.as_str(), parts[0].color_range.as_str()), ("T", "{20, 80}"));
        assert_eq!((parts[1].color.as_str(), parts[1].color_range.as_str()), ("{200, 220, 240}", ""));
    }

    /// Every file of the library's Resources is bundled (FABELICA_RESOURCES): the app writes only those
    /// beside its package.mo, a look's file not among them is missing there.
    #[test]
    fn every_resource_is_bundled() {
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/modelica/Fabelica"));
        let mut files = vec![];
        let mut dirs = vec![root.join("Resources")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else {
                    files.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let missing: Vec<&String> = files.iter().filter(|f| !super::FABELICA_RESOURCES.iter().any(|r| r.0 == f.as_str())).collect();
        assert!(!files.is_empty() && missing.is_empty(), "not bundled: {missing:?}");
    }

    /// The parts of a look in an array whose elements a modifier without `each` may set apart, asked
    /// each (`line[2](belt(Speed = {100, 300}))`, fabelica#41); those it cannot, once, as the first.
    #[test]
    fn an_array_of_looks_asks_each_element_where_they_differ() {
        let text = "package P\n  model Line\n    Fabelica.Handling.Conveyor belt;\n  end Line;\n  model Cell\n    Line line[2];\n  end Cell;\n  model Factory\n    Line line[2](belt(Speed = {100, 300}));\n    Line same[2](each belt(Speed = 200));\n    Fabelica.Handling.Conveyor row[2];\n    Cell c[2](each line(belt(Length = {500, 700})));\n  end Factory;\nend P;\n";
        let asks = super::MoLib::for_dir(None, &[]).shape_asks(text, "P.Factory", None);
        let insts: Vec<&str> = asks.parts.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(insts, ["line[1].belt", "line[2].belt", "same[].belt", "row[]", "c[].line[1].belt", "c[].line[2].belt"]);
        for of in ["line[2].belt.Speed", "same[1].belt.Speed", "c[1].line[2].belt.Length"] {
            assert!(asks.decls.iter().any(|d| d.ends_with(&format!("= {of};"))), "{of}: {:?}", asks.decls);
        }
    }
}
