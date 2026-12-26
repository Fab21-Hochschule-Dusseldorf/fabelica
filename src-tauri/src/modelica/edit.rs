//! Edits of a diagram's text that are not its items': a model's icon as the icon editor draws it, parts
//! made a subsystem of their own, the experiment and its solver.

use super::*;

/// A model's icon to edit: its graphics in order, each as written and, where the editor can
/// change it (a straight line, a rectangle, an ellipse), as a drawing; the rest drawn behind
/// (`bg`); the model's own connectors, where they sit (`pins`).
/// Icon canvas: 1 Modelica unit = 4, y downward (the icon's ±100 is ±400; the 16 grid is 4 units).
#[derive(Serialize, Debug, Default)]
pub struct IconDoc {
    /// each graphic as written, as a drawing to edit, and how it is drawn (its colors, fill, text)
    pub shapes: Vec<(String, Option<Item>, Option<MoShape>)>,
    pub bg: Vec<MoShape>,
    /// the model's connectors, as parts to move, turn and mirror where the icon has them (its
    /// iconTransformation, else its transformation; at the icon's scale: half the diagram's)
    pub ports: Vec<Item>,
}

const ICON_K: f64 = 4.0;
const ICON_TF: Tf = Tf { a: ICON_K, b: 0.0, c: 0.0, d: -ICON_K, e: 0.0, f: 0.0 };

/// Where a class's annotation, its Icon and the Icon's graphics are in the source (byte ranges
/// of what is inside their brackets), as far as they exist; else where the model ends.
struct IconAt {
    annotation: Option<(usize, usize)>,
    icon: Option<(usize, usize)>,
    graphics: Option<(usize, usize)>,
    end: usize,
}

fn icon_at(src: &str) -> Option<IconAt> {
    let sc = scan(src)?;
    let mut at = IconAt { annotation: None, icon: None, graphics: None, end: sc.tail };
    if !src[sc.tail..].starts_with("annotation") {
        return Some(at);
    }
    let t: Vec<Tok> = lex(&src[sc.tail..]).into_iter().map(|t| Tok { k: t.k, s: t.s + sc.tail, e: t.e + sc.tail }).collect();
    let tx = |k: usize| t.get(k).map_or("", |t| &src[t.s..t.e]);
    let inside = |k: usize| matching(src, &t, k).map(|j| (t[k].e, t[j].s, j));
    let (a0, a1, aj) = inside(1)?;
    at.annotation = Some((a0, a1));
    // (arguments of this level only: depth counted from the opening bracket)
    let arg = |from: usize, to: usize, name: &str| at_depth(src, &t, from, to, 0, |k| tx(k) == name && matches!(tx(k + 1), "(" | "="));
    if let Some(k) = arg(2, aj, "Icon") {
        let (i0, i1, ij) = inside(k + 1)?;
        at.icon = Some((i0, i1));
        if let Some(g) = arg(k + 2, ij, "graphics").filter(|&g| tx(g + 2) == "{") {
            let (g0, g1, _) = inside(g + 2)?;
            at.graphics = Some((g0, g1));
        }
    }
    Some(at)
}


/// A model's icon as the editor takes it; `dir`, `libs`: where its connectors' classes may be
/// besides the bundled libraries (the diagram's folder, the project's library folders).
pub fn icon(src: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<IconDoc, String> {
    let at = icon_at(src).ok_or("no model in this file: no icon to edit")?;
    let mut doc = IconDoc::default();
    let mut fixed = vec![];
    if let Some((g0, g1)) = at.graphics {
        let inner = &src[g0..g1];
        for (a, b) in top_level(inner) {
            let text = inner[a..b].trim().to_string();
            let v = parse_value(&text);
            // (each graphic to edit, as drawn: an origin and a rotation folded into its points; a
            // rotated rectangle, ellipse or text, and a bitmap, stay as they are, behind)
            match drawing(&v) {
                Some((it, look)) => doc.shapes.push((text, Some(it), Some(look))),
                None => {
                    fixed.push(v);
                    doc.shapes.push((text, None, None));
                }
            }
        }
    }
    shapes(&V::Call("Icon".into(), vec![("graphics".into(), V::Arr(fixed))]), &ICON_TF, &mut doc.bg, &|_| true);
    // the model's connectors: where the icon has them, to be moved here (their place in the diagram stays)
    let (lib, scope) = (MoLib::for_dir(dir, libs), scope_of(src));
    for st in scan(src).map(|s| s.stmts).unwrap_or_default().iter().filter(|s| s.kind == Sk::Comp) {
        let text = &src[st.s..st.e];
        if let Some(c) = comp_info(text) {
            if let Some(conn) = lib.resolve(&scope, &c.ty).and_then(|q| lib.is_connector(&q).map(|k| lib.domain(&q, k))) {
                // (where the icon has it: its iconTransformation, where it has one, as other diagrams draw it)
                let t = lex(text);
                let at = (0..t.len()).find(|&k| &text[t[k].s..t[k].e] == "iconTransformation").and_then(|k| Some(place_of(&parse_value(&text[t[k].s..t[call_at(text, &t, k)?].e]))?));
                let p = at.unwrap_or(c.place);
                let attrs = BTreeMap::from([("InstName".to_string(), c.inst), ("MoScale".to_string(), format!("{} {}", p.kx / 2.0, p.ky / 2.0))]);
                let _ = conn;
                doc.ports.push(Item::Sym { sym: c.ty, x: p.x / 2, y: p.y / 2, rot: p.rot, attrs, extra: vec![] });
            }
        }
    }
    Ok(doc)
}

/// An Icon graphic as a drawing of the icon editor (its points as drawn, in icon coordinates) and
/// how it is drawn; None: one the editor leaves as it is (rotated, other than a line or polygon; a
/// bitmap).
fn drawing(v: &V) -> Option<(Item, MoShape)> {
    let V::Call(k, _) = v else { return None };
    if v.get("rotation").and_then(V::num).is_some_and(|r| r != 0.0) && k != "Line" && k != "Polygon" {
        return None;
    }
    let mut one = vec![];
    shapes(&V::Call("Icon".into(), vec![("graphics".into(), V::Arr(vec![v.clone()]))]), &ICON_TF, &mut one, &|_| true);
    let look = one.into_iter().next()?;
    let kind = match look.k { "line" => "LINE", "poly" => "POLYGON", "rect" => "RECTANGLE", "ellipse" => "CIRCLE", _ => "TEXT" };
    Some((Item::Draw { kind: kind.into(), width: "Normal".into(), p: look.p.iter().map(|x| x.round() as i32).collect(), style: None }, look))
}

/// A graphic's attribute set, or removed (None), as the icon editor's properties change it (none:
/// as it is): its text and how it is drawn then.
pub fn graphic_set(src: &str, key: Option<&str>, value: Option<&str>) -> Option<(String, MoShape)> {
    let (open, close) = (src.find('(')?, src.rfind(')')?);
    let (call, inner) = (src[..open].trim(), &src[open + 1..close]);
    let mut args: Vec<String> = top_level(inner).into_iter().map(|(a, b)| inner[a..b].trim().to_string()).collect();
    if let Some(key) = key {
        let named = |a: &String| a.split('=').next().is_some_and(|n| n.trim() == key);
        match (args.iter().position(named), value) {
            (Some(k), Some(v)) => args[k] = format!("{key} = {v}"),
            (Some(k), None) => _ = args.remove(k),
            (None, Some(v)) => args.push(format!("{key} = {v}")),
            (None, None) => {}
        }
    }
    let text = format!("{call}({})", args.join(", "));
    let (_, look) = drawing(&parse_value(&text))?;
    Some((text, look))
}

/// A drawing of the icon editor as an Icon graphic; `was`: the graphic it was read as (moved,
/// resized, its points dragged: written as it was, its colors, line, fill and text kept, at its
/// new place; an origin and a rotation folded into the points it has now).
pub fn icon_graphic(it: &Item, was: Option<&str>) -> Option<String> {
    let Item::Draw { kind, p, .. } = it else { return None };
    if p.len() < 4 {
        return None;
    }
    let pt = |k: usize| format!("{{{}, {}}}", num(p[k] as f64 / ICON_K), num(-p[k + 1] as f64 / ICON_K));
    let (call, key) = match kind.to_uppercase().as_str() {
        "LINE" => ("Line", "points"),
        "POLYGON" => ("Polygon", "points"),
        "RECTANGLE" => ("Rectangle", "extent"),
        "CIRCLE" => ("Ellipse", "extent"),
        "TEXT" => ("Text", "extent"),
        _ => return None,
    };
    let n = if key == "points" { p.len() / 2 } else { 2 };
    let at = format!("{{{}}}", (0..n).map(|k| pt(2 * k)).collect::<Vec<_>>().join(", "));
    if let Some(w) = was.map(str::trim).filter(|w| w.starts_with(call) && w[call.len()..].trim_start().starts_with('(') && w.ends_with(')')) {
        let inner = &w[w.find('(')? + 1..w.len() - 1];
        let name = |a: &str| a.split('=').next().unwrap_or("").trim().to_string();
        let mut args: Vec<String> = top_level(inner).into_iter().map(|(a, b)| inner[a..b].trim().to_string()).filter(|a| !matches!(name(a).as_str(), "origin" | "rotation")).collect();
        match args.iter().position(|a| name(a) == key) {
            Some(k) => args[k] = format!("{key} = {at}"),
            None => args.insert(0, format!("{key} = {at}")),
        }
        return Some(format!("{call}({})", args.join(", ")));
    }
    Some(match call {
        "Line" => format!("Line(points = {at}, color = {{63, 63, 70}})"),
        "Polygon" => format!("Polygon(points = {at}, lineColor = {{63, 63, 70}}, fillColor = {{255, 255, 255}}, fillPattern = FillPattern.Solid)"),
        "Text" => format!("Text(extent = {at}, textString = \"Text\", textColor = {{63, 63, 70}})"),
        _ => format!("{call}(extent = {at}, lineColor = {{63, 63, 70}})"),
    })
}

/// The source with these graphics as the model's icon: its Icon's graphics replaced, or an Icon
/// (or the class's annotation) added.
pub fn set_icon(src: &str, graphics: &[String]) -> Result<String, String> {
    let at = icon_at(src).ok_or("no model in this file: no icon to write")?;
    let list = graphics.join(", ");
    let mut out = src.to_string();
    let lead = |inner: &str| if inner.trim().is_empty() { "" } else { ", " };
    match (at.graphics, at.icon, at.annotation) {
        (Some((a, b)), ..) => out.replace_range(a..b, &list),
        (None, Some((a, b)), _) => out.insert_str(a, &format!("graphics = {{{list}}}{}", lead(&src[a..b]))),
        (None, None, Some((a, b))) => out.insert_str(a, &format!("Icon(graphics = {{{list}}}){}", lead(&src[a..b]))),
        (None, None, None) => {
            out.insert_str(line_start(&out, at.end), &format!("  annotation(Icon(graphics = {{{list}}}));\n"));
        }
    }
    Ok(out)
}

/// A subsystem made of the parts `insts` of the model `src`: the new
/// model `name` holds them as they are written, the connections among them, and a connector for each
/// connection that leaves them (its type the inner connector's: a fluid port, a signal's input or
/// output, a measuring point's); its fluid parts take its own replaceable Medium. Returned: the model
/// with one part of the new class in their place (where the first of them was written), the connections
/// that left them now at its connectors; and the new class's text. One of them named elsewhere in the
/// model (an equation, a modifier): refused, so named. A signal left outside that one of them names (a
/// transition's `Condition = lsh730.Above`): an input of the subsystem's, the name inside that input's,
/// connected outside to it (an equation where it is no connector).
pub fn subsystem(src: &str, insts: &[String], name: &str, lib: &MoLib) -> Result<(String, String), String> {
    subsystem_of(src, insts, name, lib, false)
}

/// A superstate (#22) made of the steps and transitions `insts` of a sequence, as [`subsystem`] makes
/// one: its class extends Fabelica.Automation.Sequence.SuperStep (and its icon); the transition into
/// them enters at `enter`, the one out of them leaves from `leave`, outside at its inPort[1] and
/// outPort[1]; each step inside is reset by its abort (Reset = Abort). One way in and at most one out
/// (none: nOut = 0, only its abort leaves it), no InitialStep among them: else refused, so said.
pub fn superstate(src: &str, insts: &[String], name: &str, lib: &MoLib) -> Result<(String, String), String> {
    subsystem_of(src, insts, name, lib, true)
}

/// SuperStep's own names: no part or connector of a superstate takes one.
pub(super) const SUPER_MEMBERS: [&str; 18] = ["enter", "leave", "Reset", "Abort", "Active", "x", "entered", "ga", "again", "anew", "gOut", "Ts", "nIn", "nOut", "nAbort", "inPort", "outPort", "abortPort"];
const SUPER: &str = "Fabelica.Automation.Sequence.SuperStep";

/// The token after the name of the part `inst` in its declaration `text` and its sizes (`s[2]`):
/// the name after its type, a token of that text after a name or a size, not after a dot.
fn after_name(text: &str, inst: &str) -> Option<usize> {
    let t = lex(text);
    let k = (1..t.len()).find(|&k| &text[t[k].s..t[k].e] == inst && (t[k - 1].k == Kind::Ident || &text[t[k - 1].s..t[k - 1].e] == "]"))?;
    let mut j = k + 1;
    if t.get(j).is_some_and(|n| &text[n.s..n.e] == "[") {
        let mut d = 0;
        while let Some(n) = t.get(j) {
            match &text[n.s..n.e] {
                "[" => d += 1,
                "]" => d -= 1,
                _ => {}
            }
            j += 1;
            if d == 0 {
                break;
            }
        }
    }
    Some(j)
}

/// Where the modifiers of the part `inst` stand in its declaration `text`: the range inside its
/// parentheses (none: it has none).
fn mods_of(text: &str, inst: &str) -> Option<(usize, usize)> {
    let t = lex(text);
    let k = after_name(text, inst)?.checked_sub(1)?;
    if t.get(k + 1).is_none_or(|n| &text[n.s..n.e] != "(") {
        return None;
    }
    let mut d = 0;
    for tk in &t[k + 1..] {
        match &text[tk.s..tk.e] {
            "(" => d += 1,
            ")" => {
                d -= 1;
                if d == 0 {
                    return Some((t[k + 1].e, tk.s));
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether token k of `text` names a modifier, `x = …` or `x(start = …)`, not a value read (`x == …`:
/// `==` is two tokens).
fn modifier_name(text: &str, t: &[Tok], k: usize) -> bool {
    let tx = |k: usize| t.get(k).map_or("", |t| &text[t.s..t.e]);
    tx(k + 1) == "(" || (tx(k + 1) == "=" && tx(k + 2) != "=")
}

/// The names of SuperStep's members the part `inst` reads in its declaration `text` (as values: not
/// a modifier's name, `x = …` or `x(start = …)`, a member of another, its own name), each with whether it is Reset's value.
fn inherited(text: &str, inst: &str) -> Vec<(String, bool)> {
    let t = lex(text);
    let tx = |k: usize| &text[t[k].s..t[k].e];
    (0..t.len()).filter(|&k| t[k].k == Kind::Ident && SUPER_MEMBERS.contains(&tx(k)) && tx(k) != inst && !(k > 0 && tx(k - 1) == ".") && !modifier_name(text, &t, k))
        .map(|k| (tx(k).to_string(), k >= 2 && tx(k - 1) == "=" && tx(k - 2) == "Reset")).collect()
}

/// The value the part `inst` gives its modifier `key` in its declaration `text`, if it does.
pub(super) fn mod_of(text: &str, inst: &str, key: &str) -> Option<String> {
    let (a, b) = mods_of(text, inst)?;
    linearize::modifier_values(&text[a..b]).into_iter().find(|(k, _)| k == key).map(|(_, v)| v.trim().to_string())
}

fn subsystem_of(src: &str, insts: &[String], name: &str, lib: &MoLib, superstate: bool) -> Result<(String, String), String> {
    const SEQ: &str = "Fabelica.Automation.Sequence.";
    if !name.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("“{name}”: a model's name is letters, digits and _, a letter first"));
    }
    if KEYWORDS.contains(&name) {
        return Err(format!("“{name}”: a word of Modelica's own, no name"));
    }
    // (a class there already, a library's own, `Fabelica`, or one of the folder's: the new one would clash with it)
    if lib.has(name) {
        return Err(format!("“{name}”: a class of that name is there already (a library's or the folder's): name it otherwise"));
    }
    let sc = scan(src).ok_or("no model in this file")?;
    let scope = scope_of(src);
    let inner: std::collections::HashSet<&str> = insts.iter().map(String::as_str).collect();
    let head = |r: &str| r.split(['.', '[']).next().unwrap_or("").to_string();
    let comps: Vec<(&Stmt, CompInfo)> = sc.stmts.iter().filter(|s| s.kind == Sk::Comp).filter_map(|s| comp_info(&src[s.s..s.e]).map(|c| (s, c))).collect();
    let conns: Vec<(&Stmt, ConnInfo)> = sc.stmts.iter().filter(|s| s.kind == Sk::Conn).filter_map(|s| conn_info(&src[s.s..s.e]).map(|c| (s, c))).collect();
    let moved: Vec<&(&Stmt, CompInfo)> = comps.iter().filter(|(_, c)| inner.contains(c.inst.as_str())).collect();
    if moved.is_empty() || moved.len() != inner.len() {
        let missing: Vec<&str> = insts.iter().map(String::as_str).filter(|n| !moved.iter().any(|(_, c)| c.inst == *n)).collect();
        return Err(format!("no such placed parts: {}", missing.join(", ")));
    }
    // (one of them named elsewhere: an equation, a modifier, a part's binding: refused, as it would break)
    let mut used = vec![];
    for st in &sc.stmts {
        if st.kind == Sk::Conn || moved.iter().any(|(m, _)| m.s == st.s) {
            continue;
        }
        let text = &src[st.s..st.e];
        let t = lex(text);
        for (k, tok) in t.iter().enumerate() {
            let w = &text[tok.s..tok.e];
            if tok.k == Kind::Ident && inner.contains(w) && !(k > 0 && &text[t[k - 1].s..t[k - 1].e] == ".") {
                used.push(text.lines().next().unwrap_or("").trim().chars().take(60).collect::<String>());
                break;
            }
        }
    }
    if !used.is_empty() {
        return Err(format!("named outside its connections, not moved: {}", used.join("; ")));
    }
    // (a superstate's steps, a superstate among them too: reset by its abort; every block of its
    // sequence on its cycle; an InitialStep none of them)
    let seq_class = |ty: &str| lib.resolve(&scope, ty).and_then(|q| q.strip_prefix(SEQ).map(String::from));
    let nested = |ty: &str| lib.resolve(&scope, ty).is_some_and(|q| lib.extends_class(&q, SUPER, 0));
    let steps: Vec<&str> = moved.iter().filter(|(_, c)| seq_class(&c.ty).is_some_and(|k| k == "Step" || k == "ServiceStep") || nested(&c.ty)).map(|(_, c)| c.inst.as_str()).collect();
    // (this diagram a superstate's inside)
    let inside = sequence::superstate_inside(src, lib);
    // (a superstate that none leaves but its abort: no step of them leads out)
    let mut closed = false;
    let blocks: Vec<&str> = moved.iter().filter(|(_, c)| seq_class(&c.ty).is_some_and(|k| matches!(k.as_str(), "InitialStep" | "Step" | "ServiceStep" | "Transition" | "TransitionWithSignal")) || nested(&c.ty)).map(|(_, c)| c.inst.as_str()).collect();
    // (a superstate's cycle its blocks', where they have one of their own; else their classes' where
    // that is not SuperStep's 0.1, a superstate's class `extends SuperStep(Ts = 0.5)`)
    let block_ts = moved.iter().filter(|(_, c)| blocks.contains(&c.inst.as_str())).find_map(|(st, c)| mod_of(&src[st.s..st.e], &c.inst, "Ts"))
        .or_else(|| moved.iter().filter(|(_, c)| blocks.contains(&c.inst.as_str())).find_map(|(_, c)| lib.resolve(&scope, &c.ty).and_then(|q| lib.param_value(&q, "Ts", 0)))
            .filter(|v| v.trim().parse::<f64>().is_ok_and(|x| (x - 0.1).abs() > 1e-12)));
    // (one of them naming a declaration of this class's that is not drawn, `WaitTime = W` of a
    // `parameter Real W`: its new class would not have it, refused. A superstate's blocks' Ts aside,
    // which it rewrites to Ts = Ts, the instance's; the diagram's Ts too where that is theirs, Ts = Ts)
    let undrawn: Vec<String> = sc.stmts.iter().filter(|s| s.kind == Sk::Other).flat_map(|s| decl_name(&src[s.s..s.e])).filter(|n| !(superstate && n == "Ts" && block_ts.as_deref() == Some("Ts"))).collect();
    // (the class's name not one the diagram has: its part's type would be found as that)
    if comps.iter().any(|(_, o)| o.inst == name && !inner.contains(o.inst.as_str())) || undrawn.iter().any(|n| n == name) || (inside && SUPER_MEMBERS.contains(&name)) {
        return Err(format!("“{name}”: a name of the diagram's already ({}): its class would not be found by it; name it otherwise", if inside && SUPER_MEMBERS.contains(&name) { "a member of the superstate's" } else { "a part's or a parameter's" }));
    }
    for (st, part) in &moved {
        let mut text = src[st.s..st.e].to_string();
        if let Some((a, b)) = mods_of(&text, &part.inst).filter(|_| superstate && blocks.contains(&part.inst.as_str())) {
            let inner = text[a..b].to_string();
            let kept: Vec<&str> = top_level(&inner).into_iter().map(|(x, y)| &inner[x..y]).filter(|m| mod_parts(m).0 != "Ts").collect();
            text.replace_range(a..b, &kept.join(","));
        }
        let t = lex(&text);
        let tx = |k: usize| t.get(k).map_or("", |t| &text[t.s..t.e]);
        if let Some(k) = (0..t.len()).find(|&k| t[k].k == Kind::Ident && undrawn.iter().any(|n| n == tx(k)) && !(k > 0 && tx(k - 1) == ".") && !modifier_name(&text, &t, k)) {
            return Err(format!("{}: names {}, declared in this class but not drawn, which its new class would not have: give the value itself, or keep {} here", part.inst, tx(k), part.inst));
        }
    }
    if superstate {
        if let Some((_, c)) = moved.iter().find(|(_, c)| seq_class(&c.ty).is_some_and(|k| k == "InitialStep")) {
            return Err(format!("{} is an InitialStep: a superstate's steps are entered by its transition in (make it a Step, or leave it outside)", c.inst));
        }
        if steps.is_empty() {
            return Err("no step among them: a superstate is a part of a sequence, its steps and transitions".into());
        }
        // (a recipe is read from the diagram's top level: its steps not in a superstate)
        if let Some((_, c)) = moved.iter().find(|(_, c)| seq_class(&c.ty).is_some_and(|k| k == "ServiceStep")) {
            return Err(format!("{} is a recipe's step (a ServiceStep): a recipe is read from the diagram's top level; leave it outside the superstate", c.inst));
        }
        // (inside one already: what they read of it stays its, but its Ts (Ts = Ts the same) and its
        // Abort as their Reset (theirs the new one's now); another name would be the new one's)
        if inside {
            if let Some((c, v)) = moved.iter().find_map(|(st, c)| inherited(&src[st.s..st.e], &c.inst).into_iter().find(|(w, reset)| !(w == "Ts" || (w == "Abort" && *reset))).map(|(v, _)| (c, v))) {
                return Err(format!("{} reads {v}, the superstate's it is in: in a superstate made of it, {v} would be the new one's; take it in through a connection first", c.inst));
            }
        }
        // (a subsystem of a sequence's steps among them: the abort would not leave its steps)
        let chain_part = |ty: &str| lib.members(&scope, ty).iter().any(|m| ["StepIn", "StepOut", "TransitionIn", "TransitionOut"].iter().any(|k| m.1.ends_with(&format!("Sequence.{k}"))));
        if let Some((_, c)) = moved.iter().find(|(_, c)| !blocks.contains(&c.inst.as_str()) && chain_part(&c.ty)) {
            return Err(format!("{} holds a part of the sequence (a subsystem of its steps): the superstate's abort would not leave its steps; make it a superstate itself, or leave it outside", c.inst));
        }
        // (its blocks on one cycle: Ts = Ts is to change none's)
        let ts: Vec<(String, String)> = moved.iter().filter(|(_, c)| blocks.contains(&c.inst.as_str())).map(|(st, c)| {
            let default = || lib.resolve(&scope, &c.ty).and_then(|q| lib.param_value(&q, "Ts", 0)).unwrap_or_else(|| "0.1".into());
            (c.inst.clone(), mod_of(&src[st.s..st.e], &c.inst, "Ts").unwrap_or_else(default))
        }).collect();
        // (as numbers where they are: 0.10 is 0.1)
        let same = |a: &str, b: &str| match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
            (Ok(x), Ok(y)) => (x - y).abs() <= 1e-12 * x.abs().max(y.abs()),
            _ => a.trim() == b.trim(),
        };
        if ts.iter().any(|(_, v)| !same(v, &ts[0].1)) {
            return Err(format!("its blocks run at other cycles ({}): a superstate's run at its one; set the same Ts first", ts.iter().map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>().join(", ")));
        }
        if let Some((_, c)) = moved.iter().find(|(_, c)| SUPER_MEMBERS.contains(&c.inst.as_str())) {
            return Err(format!("{}: a superstate has a member of that name already (SuperStep's {}): rename it first", c.inst, c.inst));
        }
        // (in a superstate already, its steps' Reset = Abort, that one's: theirs now the new one's, which
        // that one's Abort resets)
        if let Some((_, c)) = moved.iter().find(|(st, c)| steps.contains(&c.inst.as_str()) && mod_of(&src[st.s..st.e], &c.inst, "Reset").is_some_and(|v| !(inside && v == "Abort"))) {
            return Err(format!("{} has a Reset of its own: in a superstate its Reset is the superstate's abort (Reset = Abort); take it off first", c.inst));
        }
    } else if inside {
        // (a subsystem of a superstate's parts that name what it inherits, its Abort, its Ts: a model
        // of their own has not that; a name as a value, not as a modifier's or a member's)
        if let Some((c, v)) = moved.iter().find_map(|(st, c)| inherited(&src[st.s..st.e], &c.inst).into_iter().next().map(|(v, _)| (c, v))) {
            return Err(format!("{} takes {v} from the superstate it is in, which a model of its own has not: keep it in this class, or make the steps around it a superstate inside this one (Create superstate)", c.inst));
        }
    }
    // (a part left outside that one of them names, a transition's `Condition = lsh730.Above`: its value
    // in through an input of the subsystem's own, the name inside that input's; outside, a connection
    // to it where it is a connector, else an equation)
    struct Named { path: String, port: String, ty: String, conn: bool, y: f64 }
    let mut named: Vec<Named> = vec![];
    let mut rewrites: Vec<(usize, usize, usize)> = vec![];
    for (st, part) in &moved {
        let text = &src[st.s..st.e];
        let t = lex(text);
        let tx = |k: usize| t.get(k).map_or("", |t| &text[t.s..t.e]);
        let mut k = 0;
        while k < t.len() {
            let outside = (t[k].k == Kind::Ident && !(k > 0 && tx(k - 1) == ".")).then(|| comps.iter().find(|(_, o)| o.inst == tx(k) && !inner.contains(o.inst.as_str()))).flatten();
            let Some((_, o)) = outside else {
                k += 1;
                continue;
            };
            let mut e = k;
            while tx(e + 1) == "." && t.get(e + 2).is_some_and(|t| t.k == Kind::Ident) {
                e += 2;
            }
            let path = text[t[k].s..t[e].e].to_string();
            if !named.iter().any(|n| n.path == path) {
                let class = lib.resolve(&scope, &o.ty).unwrap_or_else(|| o.ty.clone());
                let ty = match path.split_once('.') {
                    Some((_, member)) => lib.type_at(&class, member).unwrap_or_default(),
                    None => class,
                };
                let last = ty.rsplit('.').next().unwrap_or(&ty).to_string();
                let conn = super::prepare::signal_class(&last);
                // (a variable: of a type of Real's, Integer's or Boolean's, `Modelica.Units.SI.Height`, each base looked up)
                let mut base = ty.clone();
                for _ in 0..8 {
                    if conn || ["Real", "Integer", "Boolean"].contains(&base.as_str()) {
                        break;
                    }
                    let Some(b) = lib.find(&base).and_then(|c| c.extends.first().map(|e| e.base_name.to_string())) else { break };
                    base = lib.resolve(base.rsplit_once('.').map_or("", |p| p.0), &b).unwrap_or(b);
                }
                let of = if conn { last.as_str() } else { base.as_str() };
                let kind = if of.contains("Boolean") { "Boolean" } else if of.contains("Integer") { "Integer" } else if of.contains("Real") { "Real" } else { "" };
                if kind.is_empty() || !(conn || of == kind) {
                    return Err(format!("{}: names {path}, which stays outside and is no signal ({}): move it too, or connect it", part.inst, if ty.is_empty() { "of no type found" } else { &ty }));
                }
                let mut port = path.replace('.', "_");
                while comps.iter().any(|(_, o)| o.inst == port) || named.iter().any(|n| n.port == port) {
                    port.push('_');
                }
                let ty = if kind == "Integer" { "Modelica.Blocks.Interfaces.IntegerInput".to_string() } else { format!("Fabelica.Interfaces.{kind}Input") };
                named.push(Named { path: path.clone(), port, ty, conn, y: part.place.y as f64 });
            }
            let n = named.iter().position(|n| n.path == path).unwrap();
            rewrites.push((st.s + t[k].s, st.s + t[e].e, n));
            k = e + 1;
        }
    }
    // (its fluid parts' medium: the subsystem's own, by default the one they had)
    let medium_at = |text: &str| -> Option<(usize, usize, String)> {
        let t = lex(text);
        let tx = |k: usize| t.get(k).map_or("", |t| &text[t.s..t.e]);
        let k = (0..t.len()).find(|&k| tx(k) == "redeclare" && tx(k + 1) == "package" && tx(k + 2) == "Medium" && tx(k + 3) == "=")? + 4;
        let mut e = k;
        while tx(e + 1) == "." && t.get(e + 2).is_some_and(|t| t.k == Kind::Ident) {
            e += 2;
        }
        Some((t[k].s, t[e].e, text[t[k].s..t[e].e].to_string()))
    };
    let mut media: Vec<String> = moved.iter().filter_map(|(s, _)| medium_at(&src[s.s..s.e]).map(|m| m.2)).collect();
    media.sort();
    let medium = media.iter().max_by_key(|m| media.iter().filter(|n| n == m).count()).cloned();
    // the connectors: one for each inner connector a connection leaves them from
    struct Port { name: String, key: String, inners: Vec<String>, ty: String, medium: bool, side: f64, y: f64 }
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (_, c) in &moved {
        let (w, h) = (80.0 * c.place.kx, 80.0 * c.place.ky);
        x0 = x0.min(c.place.x as f64 - w);
        x1 = x1.max(c.place.x as f64 + w);
        y0 = y0.min(c.place.y as f64 - h);
        y1 = y1.max(c.place.y as f64 + h);
    }
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let mut ports: Vec<Port> = vec![];
    let mut edits: Vec<(usize, usize, String)> = vec![];
    let mut internal = vec![];
    // (each connection that leaves them: its inner end, its outer end, the inner connector's type and
    // direction)
    let mut crossing = vec![];
    for (st, c) in &conns {
        let (ia, ib) = (inner.contains(head(&c.a).as_str()), inner.contains(head(&c.b).as_str()));
        if ia && ib {
            internal.push(src[st.s..st.e].to_string());
            continue;
        }
        if !ia && !ib {
            continue;
        }
        let (r_in, r_out) = if ia { (&c.a, &c.b) } else { (&c.b, &c.a) };
        let (_, part) = moved.iter().find(|(_, m)| m.inst == head(r_in)).unwrap();
        let pin = r_in.split_once('.').map_or("", |p| p.1);
        let pin_name = pin.split('[').next().unwrap_or(pin);
        let Some((_, ty, ..)) = lib.members(&scope, &part.ty).into_iter().find(|m| m.0 == pin_name) else {
            return Err(format!("{r_in}: no such connector in {}", part.ty));
        };
        let dir = lib.symbol_in(&scope, &part.ty).and_then(|d| d.pins.into_iter().chain(d.cond_pins).find(|p| p.name == pin || p.name == pin_name)).map(|p| p.dir).unwrap_or_default();
        crossing.push((st, r_in.clone(), r_out.clone(), ty, dir, part.place.y as f64));
    }
    // (an input fed from outside by one signal that feeds several of them: one connector for all, named
    // after that signal, connected once outside)
    let shared = |r_out: &str| crossing.iter().filter(|c| c.2 == r_out && c.4 == "in").count() > 1;
    for (st, r_in, r_out, ty, dir, y) in &crossing {
        let key = if dir == "in" && shared(r_out) { format!("<{r_out}") } else { r_in.clone() };
        let first = !ports.iter().any(|p| p.key == key);
        if first {
            let medium = lib.member(ty, "Medium", 0).is_some();
            // (an input in from the left, an output out to the right; any other on the side of what it connects to)
            let partner = comps.iter().find(|(_, o)| o.inst == head(r_out)).map_or(cx, |(_, o)| o.place.x as f64);
            let side = if dir == "in" { -1.0 } else if dir == "out" { 1.0 } else if partner < cx { -1.0 } else { 1.0 };
            let mut port = key.trim_start_matches('<').replace(['.', '['], "_").replace(']', "");
            while comps.iter().any(|(_, o)| o.inst == port) || ports.iter().any(|p| p.name == port) || named.iter().any(|n| n.port == port) {
                port.push('_');
            }
            ports.push(Port { name: port, key: key.clone(), inners: vec![], ty: ty.clone(), medium, side, y: *y });
        }
        let p = ports.iter_mut().find(|p| p.key == key).unwrap();
        if !p.inners.contains(r_in) {
            p.inners.push(r_in.clone());
        }
        // (the connection, outside, now at the subsystem's connector; a shared one's once)
        let text = &src[st.s..st.e];
        // (the end itself, not a longer name that holds it: v1.B, not in pv1.B)
        let ident = |c: char| c.is_alphanumeric() || c == '_';
        let at = text.match_indices(r_in.as_str()).map(|(k, _)| k).find(|&k| !text[..k].ends_with(|c: char| ident(c) || c == '.') && !text[k + r_in.len()..].starts_with(ident)).ok_or_else(|| format!("{text}: its end {r_in} not as written"))?;
        if first || !key.starts_with('<') {
            edits.push((st.s + at, st.s + at + r_in.len(), format!("@SUB@.{}", p.name)));
        } else {
            let a = line_start(src, st.s);
            let a = if src[a..st.s].trim().is_empty() { a } else { st.s };
            let b = src[st.e..].find('\n').filter(|&n| src[st.e..st.e + n].trim().is_empty()).map_or(st.e, |n| st.e + n + 1);
            edits.push((a, b, String::new()));
        }
    }
    // (a superstate: its one way in at enter, its one way out at leave, both its base's; outside at
    // its inPort[1] and outPort[1])
    if superstate {
        let of = |k: &str| ports.iter().filter(|p| p.ty.ends_with(&format!("Sequence.{k}"))).map(|p| p.inners.join(", ")).collect::<Vec<_>>();
        let (ins, outs) = (of("StepIn"), of("StepOut"));
        if let Some(a) = outs.iter().find(|o| o.contains(".abortPort")) {
            return Err(format!("{a} leads out of them: a superstate's way out is its end step's outPort; take the abort's transition in too, or leave that superstate outside"));
        }
        let cut: Vec<String> = [of("TransitionIn"), of("TransitionOut")].concat();
        if !cut.is_empty() {
            return Err(format!("{}: a transition of these goes to a step outside them; a superstate holds its steps' transitions, the ones into it and out of it stay outside", cut.join(", ")));
        }
        // (none out: one its abort alone leaves, nOut = 0)
        closed = outs.is_empty();
        if ins.len() != 1 || outs.len() > 1 || ins[0].contains(", ") || outs.iter().any(|o| o.contains(", ")) {
            return Err(format!("a superstate has one way in, one transition into its first step, and at most one way out, one transition out of its end step (none: only its abort leaves it): here {} in ({}) and {} out ({}); make the others go through steps inside", ins.len(), ins.join("; "), outs.len(), outs.join("; ")));
        }
        let clash = ports.iter().filter(|p| !p.ty.contains("Sequence.Step")).map(|p| &p.name).chain(named.iter().map(|n| &n.port)).find(|n| SUPER_MEMBERS.contains(&n.as_str()));
        if let Some(p) = clash {
            return Err(format!("{p}: its connector would take the name of SuperStep's {p}: rename what it connects to first"));
        }
        for p in ports.iter_mut() {
            let (new, outside) = if p.ty.ends_with("Sequence.StepIn") { ("enter", "inPort[1]") } else if p.ty.ends_with("Sequence.StepOut") { ("leave", "outPort[1]") } else { continue };
            let old = format!("@SUB@.{}", p.name);
            edits.iter_mut().filter(|e| e.2 == old).for_each(|e| e.2 = format!("@SUB@.{outside}"));
            p.name = new.into();
        }
    }
    for n in &named {
        ports.push(Port { name: n.port.clone(), key: String::new(), inners: vec![], ty: n.ty.clone(), medium: false, side: -1.0, y: n.y });
    }
    // their places: in its diagram beside its parts, at their heights, apart; in its icon on its sides, spread
    let mut decls = String::new();
    let mut lines = String::new();
    for side in [-1.0, 1.0] {
        let mut these: Vec<&mut Port> = ports.iter_mut().filter(|p| p.side == side).collect();
        these.sort_by(|a, b| a.y.total_cmp(&b.y));
        let n = these.len();
        let mut last = f64::MIN;
        // (a superstate's signals: at its icon's lower edge, as a step's Active, its inputs on the left
        // and its outputs on the right of it; its sides are its sequence's ports)
        let signals = these.iter().filter(|p| !(superstate && (p.name == "enter" || p.name == "leave"))).count();
        let mut j = 0;
        for (k, p) in these.into_iter().enumerate() {
            p.y = p.y.max(last + 160.0);
            last = p.y;
            let x = if side < 0.0 { x0 - 160.0 } else { x1 + 160.0 };
            let iy = if n == 1 { 0.0 } else { 80.0 - 160.0 * k as f64 / (n - 1) as f64 };
            let mods = if p.medium { "(redeclare package Medium = Medium)" } else { "" };
            if !(superstate && (p.name == "enter" || p.name == "leave")) {
                let (ix, iy, rot) = if superstate {
                    // (on a grid of 5: a pin's place then whole in the diagram, where its line ends)
                    let at = if signals == 1 { 55.0 } else { (4.0 + 14.0 * j as f64 / (signals - 1) as f64).round() * 5.0 };
                    j += 1;
                    (side * if side < 0.0 { 110.0 - at } else { at }, -70.0, if side < 0.0 { ", rotation = 90" } else { ", rotation = -90" })
                } else {
                    (side * 110.0, iy, "")
                };
                decls += &format!("  {} {}{mods} annotation(Placement(transformation(origin = {{{}, {}}}, extent = {{{{-10, -10}}, {{10, 10}}}}), iconTransformation(origin = {{{}, {}}}, extent = {{{{-10, -10}}, {{10, 10}}}}{rot})));\n",
                p.ty, p.name, num(x / K), num(-p.y / K), num(ix), num(iy));
            }
            // (a named one's: none, its name the part's own now)
            for inner_end in &p.inners {
                if let Some((_, part)) = moved.iter().find(|(_, m)| m.inst == head(inner_end)) {
                    lines += &format!("  connect({}, {}) annotation(Line(points = {{{{{}, {}}}, {{{}, {}}}}}));\n", p.name, inner_end, num(x / K), num(-p.y / K), num(part.place.x as f64 / K), num(-part.place.y as f64 / K));
                }
            }
        }
    }
    let within = src.trim_start().strip_prefix("within").and_then(|r| r.split_once(';')).map(|(w, _)| format!("within{w};\n")).unwrap_or_default();
    let open = super::prepare::open_inputs(&super::diagram::load(src), lib, &scope);
    let mut body = String::new();
    if let Some(m) = &medium {
        body += &format!("  replaceable package Medium = {m} constrainedby Modelica.Media.Interfaces.PartialMedium \"Medium of its fluid parts\";\n");
    }
    body += &decls;
    for (s, _) in &moved {
        let mut text = src[s.s..s.e].to_string();
        for (a, b, n) in rewrites.iter().rev().filter(|(a, ..)| (s.s..s.e).contains(a)) {
            text.replace_range(a - s.s..b - s.s, &named[*n].port);
        }
        // (its modifiers, edited: those kept, those added; written in brackets where it had none)
        let part = moved.iter().find(|(m, _)| m.s == s.s).map(|(_, c)| c.inst.as_str()).unwrap_or("");
        let edit = |text: &mut String, keep: &dyn Fn(&str) -> bool, first: Vec<String>, last: Vec<String>| -> Result<(), String> {
            let (a, b, had) = match mods_of(text, part) {
                Some((a, b)) => (a, b, true),
                None => {
                    let t = lex(text);
                    let at = after_name(text, part).and_then(|j| t.get(j - 1)).map(|n| n.e).ok_or_else(|| format!("{part}: its declaration not as expected, its name not found after its type"))?;
                    (at, at, false)
                }
            };
            let inner = &text[a..b];
            let list: Vec<String> = first.into_iter().chain(top_level(inner).into_iter().map(|(x, y)| inner[x..y].trim().to_string()).filter(|m| keep(m))).chain(last).collect();
            let joined = list.join(", ");
            text.replace_range(a..b, &if had { joined } else { format!("({joined})") });
            Ok(())
        };
        // (a superstate's step: Reset = Abort, its abort; each block of its sequence: Ts = Ts, its cycle)
        if superstate && blocks.contains(&part) {
            let reset = if steps.contains(&part) { vec!["Reset = Abort".to_string()] } else { vec![] };
            edit(&mut text, &|m| !matches!(mod_parts(m).0, "Ts" | "Reset"), reset, vec!["Ts = Ts".into()])?;
        }
        // (an input of it that nothing gives a value, which a run of the diagram gives its preset: given it
        // here, where no run does it: in a class an input left open has no equation)
        let presets: Vec<String> = open.iter().filter(|(i, ..)| i == part).map(|(_, p, _, v)| format!("{p} = {v}")).collect();
        if !presets.is_empty() {
            edit(&mut text, &|_| true, vec![], presets)?;
        }
        body += "  ";
        body += &match medium_at(&text) {
            Some((a, b, _)) => format!("{}Medium{}", &text[..a], &text[b..]),
            None => text,
        };
        body += "\n";
    }
    let model = if superstate {
        // (its icon its base's: a step's, the chain inside it drawn small)
        format!("{within}model {name} \"Superstate: {}\"\n  extends Fabelica.Automation.Sequence.SuperStep{};\n{body}equation\n{}{lines}end {name};\n",
            insts.join(", "), if closed { "(nOut = 0)" } else { "" }, internal.iter().map(|c| format!("  {c}\n")).collect::<String>())
    } else {
        format!("{within}model {name} \"Subsystem: {}\"\n{body}equation\n{}{}{lines}  annotation(Icon(graphics = {{Rectangle(extent = {{{{-100, 100}}, {{100, -100}}}}, lineColor = {{63, 63, 70}}, fillColor = {{255, 255, 255}}, fillPattern = FillPattern.Solid), Text(extent = {{{{-100, 20}}, {{100, -20}}}}, textString = \"%name\", textColor = {{63, 63, 70}})}}));\nend {name};\n",
            insts.join(", "), internal.iter().map(|c| format!("  {c}\n")).collect::<String>(), "")
    };
    // the model: the first part's statement the subsystem's, the others and the connections among them gone
    let mut inst = format!("{}{}", name[..1].to_lowercase(), &name[1..]);
    // (inside a superstate: clear of SuperStep's members too, which it inherits)
    while comps.iter().any(|(_, o)| o.inst == inst && !inner.contains(o.inst.as_str())) || (inside && SUPER_MEMBERS.contains(&inst.as_str())) || KEYWORDS.contains(&inst.as_str()) || inst == name || undrawn.contains(&inst) {
        inst.push('1');
    }
    let size = if ports.len() > 4 { 20.0 } else { 10.0 };
    let mut list: Vec<String> = medium.iter().map(|m| format!("redeclare package Medium = {m}")).collect();
    // (a superstate's cycle its steps', where they have one of their own; inside another, that one's
    // Abort and cycle)
    if superstate {
        if inside {
            // (aborted with the one it is in, no abort of its own until one is connected)
            list.insert(0, "Reset = Abort".into());
            list.push("nAbort = 0".into());
        }
        if let Some(ts) = &block_ts {
            list.push(format!("Ts = {ts}"));
        }
    }
    let mods = if list.is_empty() { String::new() } else { format!("({})", list.join(", ")) };
    let decl = format!("{name} {inst}{mods} \"{}: {}\" annotation(Placement(transformation(origin = {{{}, {}}}, extent = {{{{-{size}, -{size}}}, {{{size}, {size}}}}})));", if superstate { "Superstate" } else { "Subsystem" }, insts.join(", "), num((cx / K / 2.0).round() * 2.0), num((-cy / K / 2.0).round() * 2.0));
    let whole_line = |s: usize, e: usize| {
        let a = line_start(src, s);
        let a = if src[a..s].trim().is_empty() { a } else { s };
        let b = src[e..].find('\n').filter(|&n| src[e..e + n].trim().is_empty()).map_or(e, |n| e + n + 1);
        (a, b)
    };
    let first = moved.iter().map(|(s, _)| s.s).min().unwrap();
    for (s, _) in &moved {
        if s.s == first {
            edits.push((s.s, s.e, decl.clone()));
        } else {
            let (a, b) = whole_line(s.s, s.e);
            edits.push((a, b, String::new()));
        }
    }
    for (st, c) in &conns {
        if inner.contains(head(&c.a).as_str()) && inner.contains(head(&c.b).as_str()) {
            let (a, b) = whole_line(st.s, st.e);
            edits.push((a, b, String::new()));
        }
    }
    // (the named ones outside: after the connections, or at the head of the equations)
    if !named.is_empty() {
        let extra: String = named.iter().map(|n| if n.conn { format!("  connect({}, @SUB@.{});\n", n.path, n.port) } else { format!("  @SUB@.{} = {};\n", n.port, n.path) }).collect();
        let at = match conns.iter().map(|(st, _)| st.e).max() {
            Some(e) => src[e..].find('\n').map_or(src.len(), |n| e + n + 1),
            None => src.find("\nequation").and_then(|k| src[k + 1..].find('\n').map(|n| k + 1 + n + 1)).ok_or("no equations to connect the subsystem in")?,
        };
        edits.push((at, at, extra));
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_string();
    for (a, b, s) in edits {
        out.replace_range(a..b, &s.replace("@SUB@", &inst));
    }
    Ok((out, model))
}

/// The source with its connectors where the Icon view has them (`ports`, as [`icon`] gives them,
/// moved, turned or mirrored): each moved one's `iconTransformation` written, set or added; one
/// where it was, as it was. Their places in the diagram stay.
pub fn set_icon_ports(src: &str, ports: &[Item]) -> Result<String, String> {
    let sc = scan(src).ok_or("no model in this file")?;
    let mut edits: Vec<(usize, usize, String)> = vec![];
    for st in sc.stmts.iter().filter(|s| s.kind == Sk::Comp) {
        let text = &src[st.s..st.e];
        let Some(c) = comp_info(text) else { continue };
        let Some(Item::Sym { x, y, rot, attrs, .. }) = ports.iter().find(|p| matches!(p, Item::Sym { attrs, .. } if attrs.get("InstName") == Some(&c.inst))) else { continue };
        let k: Vec<f64> = attrs.get("MoScale").map_or(vec![], |s| s.split_whitespace().filter_map(|v| v.parse().ok()).collect());
        let (kx, ky) = (k.first().copied().unwrap_or(0.5), k.get(1).copied().unwrap_or(0.5));
        let now = Place { x: x * 2, y: y * 2, rot: rot.clone(), kx: kx * 2.0, ky: ky * 2.0 };
        let t = lex(text);
        let tx = |k: usize| t.get(k).map_or("", |t| &text[t.s..t.e]);
        let it = (0..t.len()).find(|&k| tx(k) == "iconTransformation" && tx(k + 1) == "(").and_then(|k| Some((k, call_at(text, &t, k)?)));
        let was = it.and_then(|(a, b)| place_of(&parse_value(&text[t[a].s..t[b].e]))).unwrap_or(c.place.clone());
        // (as the Icon view had it, at its scale: an odd coordinate halved is no move)
        if (was.x / 2, was.y / 2, &was.rot, was.kx / 2.0, was.ky / 2.0) == (*x, *y, rot, kx, ky) {
            continue;
        }
        let call = placement("iconTransformation", &now);
        match it {
            Some((a, b)) => edits.push((st.s + t[a].s, st.s + t[b].e, call)),
            None => edits.push((st.s + c.tr_at.1, st.s + c.tr_at.1, format!(", {call}"))),
        }
    }
    let mut out = src.to_string();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    for (a, b, s) in edits {
        out.replace_range(a..b, &s);
    }
    Ok(out)
}

/// The source run to `stop` in its StopTime's place, its steps as they were (an Interval it does not
/// give would grow with the StopTime): a counterexample's run past it, a test case's `stop`.
pub fn run_to(src: &str, stop: f64) -> Result<String, String> {
    set_experiment(src, stop, Some(experiment3(src).2))
}

/// The source with the model's `experiment(StopTime, Interval)` set: replaced in its annotation,
/// or added (with the annotation, if the model has none).
/// `interval`: None, the model's own (or none) stays.
pub fn set_experiment(src: &str, stop: f64, interval: Option<f64>) -> Result<String, String> {
    // (as given: an Interval of 1e-7 stays one, not rounded as coordinates are)
    let full = |v: f64| if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") };
    experiment_with(src, &[("StopTime", Some(full(stop))), ("Interval", interval.map(full))], false)
}

/// The model's solver set (see [`solver_of`]; "rk", the default, written as none).
pub fn set_solver(src: &str, solver: &str) -> Result<String, String> {
    experiment_with(src, &[("__fabelica_solver", matches!(solver, "bdf" | "auto" | "euler" | "implicit-euler").then(|| format!("\"{solver}\"")))], true)
}

/// The model's `uses` annotation set to `uses` (library, version), as Modelica tools read it:
/// `uses(Modelica(version = "4.1.0"))`; none: taken out.
pub fn set_uses(src: &str, uses: &[(String, String)]) -> Result<String, String> {
    let was = uses_of(src);
    let gone: Vec<(&str, Option<String>)> = was.iter().filter(|(n, _)| !uses.iter().any(|(m, _)| m == n)).map(|(n, _)| (n.as_str(), None)).collect();
    // (a version is a library's to say: written as a string, whatever is in it)
    let set = uses.iter().map(|(n, v)| (n.as_str(), Some(format!("{n}(version = \"{}\")", v.replace('\\', "\\\\").replace('"', "\\\"")))));
    let out = annotation_with(src, "uses", &gone.into_iter().chain(set).collect::<Vec<_>>(), true, false)?;
    // (the model's own, an argument of its annotation: not the same letters in a text of the file,
    // or in a class after the model)
    let empty = scan(&out).filter(|_| uses.is_empty() && !was.is_empty()).and_then(|sc| {
        let t: Vec<Tok> = lex(&out[sc.tail..]).into_iter().map(|t| Tok { k: t.k, s: t.s + sc.tail, e: t.e + sc.tail }).collect();
        let tx = |k: usize| t.get(k).map_or("", |t| &out[t.s..t.e]);
        let end = matching(&out, &t, 1).map_or(t.len(), |e| e + 1);
        at_depth(&out, &t, 0, end, 1, |k| tx(k) == "uses" && tx(k + 1) == "(" && tx(k + 2) == ")").map(|k| (t[k].s, t[k + 2].e))
    });
    let Some((i, j)) = empty else { return Ok(out) };
    // (`uses()` left empty: gone with its comma, however the annotation is spaced, as another tool wrote it)
    let (before, after) = (out[..i].trim_end(), out[j..].trim_start());
    if let Some(rest) = after.strip_prefix(',') {
        return Ok(format!("{}{}", &out[..i], rest.trim_start()));
    }
    if let Some(pre) = before.strip_suffix(',') {
        return Ok(format!("{pre}{}", &out[j..]));
    }
    // (alone in its annotation: that statement goes, and its line where it had one to itself)
    let open = before.strip_suffix('(').and_then(|b| b.trim_end().strip_suffix("annotation")).map(|b| b.trim_end_matches([' ', '\t']));
    let close = after.strip_prefix(')').and_then(|a| a.trim_start().strip_prefix(';'));
    if let (Some(b), Some(a)) = (open, close) {
        let own_line = b.is_empty() || b.ends_with('\n');
        return Ok(format!("{b}{}", if own_line { a.strip_prefix("\r\n").or_else(|| a.strip_prefix('\n')).unwrap_or(a) } else { a }));
    }
    Ok(out)
}

/// The model's 3D look set: `call` its `shape3d(file = …, parts = {…})` in `__fabelica(…)` (one
/// there before replaced).
pub fn set_shape3d(src: &str, call: &str) -> Result<String, String> {
    annotation_with(src, "__fabelica", &[("shape3d", Some(call.to_string()))], false, false)
}

/// The model's experiment with arguments `edits` set (`remove`: a None taken out; else left).
fn experiment_with(src: &str, edits: &[(&str, Option<String>)], remove: bool) -> Result<String, String> {
    annotation_with(src, "experiment", edits, remove, true)
}

/// The model's annotation `name(…)` with arguments `edits` set (`remove`: a None taken out; else
/// left; `named`: written `key = value`, else the value alone, a modification: `Lib(version = …)`).
fn annotation_with(src: &str, name: &str, edits: &[(&str, Option<String>)], remove: bool, named: bool) -> Result<String, String> {
    let sc = scan(src).ok_or("no model in this file")?;
    let arg = |n: &str, v: &str| if named { format!("{n} = {v}") } else { v.to_string() };
    // (an argument's name: before its = or its bracket)
    let key = |a: &str| a.split(['=', '(']).next().map(str::trim).map(str::to_string);
    let given: Vec<String> = edits.iter().filter_map(|(n, v)| v.as_ref().map(|v| arg(n, v))).collect();
    if given.is_empty() && model_annotation(src, name).is_none() {
        return Ok(src.to_string());
    }
    let call = format!("{name}({})", given.join(", "));
    let mut out = src.to_string();
    if !src[sc.tail..].starts_with("annotation") {
        out.insert_str(line_start(&out, sc.tail), &format!("  annotation({call});\n"));
        return Ok(out);
    }
    let mut t: Vec<Tok> = lex(&src[sc.tail..]).into_iter().map(|t| Tok { k: t.k, s: t.s + sc.tail, e: t.e + sc.tail }).collect();
    // (the model's own annotation: not a class after it in the file)
    if let Some(end) = matching(src, &t, 1) {
        t.truncate(end + 1);
    }
    let tx = |k: usize| t.get(k).map_or("", |t| &src[t.s..t.e]);
    // (an argument of the annotation itself: one bracket deep)
    let at = at_depth(src, &t, 0, t.len(), 1, |k| tx(k) == name && tx(k + 1) == "(");
    match at.and_then(|k| call_at(src, &t, k).map(|j| (t[k + 1].e, t[j].s))) {
        // (these two set: its other settings, StartTime, Tolerance …, stay as written)
        Some((a, b)) => {
            let inner = &src[a..b];
            let mut args: Vec<String> = top_level(inner).iter().map(|&(x, y)| inner[x..y].trim().to_string()).collect();
            for (n, v) in edits {
                let k = args.iter().position(|a| key(a).as_deref() == Some(*n));
                match (v, k) {
                    (Some(v), Some(k)) => args[k] = arg(n, v),
                    (Some(v), None) => args.push(arg(n, v)),
                    (None, Some(k)) if remove => drop(args.remove(k)),
                    _ => {}
                }
            }
            out.replace_range(a..b, &args.join(", "));
        }
        None => {
            let open = t.get(1).filter(|_| tx(1) == "(").ok_or("the model's annotation is not understood")?.e;
            let empty = tx(2) == ")";
            out.insert_str(open, &if empty { call } else { format!("{call}, ") });
        }
    }
    Ok(out)
}
