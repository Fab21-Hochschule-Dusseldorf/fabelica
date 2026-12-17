//! A diagram file: its text decoded and checked for syntax, loaded as items (placed components,
//! connections, the rest raw text) and written back changing only what was edited; and what its text
//! says of itself: its name and scope, its experiment and solver.

use super::*;

/// A Modelica file's text: UTF-8 as the language asks; one that is not (an old Latin-1 file) byte
/// for character, so nothing is lost: it is saved as UTF-8. A text of the days fabelica was named
/// nomosim by the names now ([renamed]): it is saved so.
pub fn decode(bytes: &[u8]) -> String {
    renamed(String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect()))
}

/// A text of the days fabelica was named nomosim by the names now: its library, `Nomosim` as a
/// word, `Fabelica`; its annotations, `__nomosim…`, `__fabelica…` (`__nomosim_solver` too). A name
/// that only holds it, `MyNomosim`, `NomosimRun`, as it is; a text of neither, as it is.
pub fn renamed(text: String) -> String {
    if !text.contains("Nomosim") && !text.contains("__nomosim") {
        return text;
    }
    let ident = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::with_capacity(text.len() + 16);
    let mut prev = None;
    let mut rest = text.as_str();
    while let Some(c) = rest.chars().next() {
        let (from, to) = if rest.starts_with("__nomosim") && !ident(prev) {
            ("__nomosim", "__fabelica")
        } else if rest.starts_with("Nomosim") && !ident(prev) && !ident(rest["Nomosim".len()..].chars().next()) {
            ("Nomosim", "Fabelica")
        } else {
            out.push(c);
            prev = Some(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        out.push_str(to);
        prev = to.chars().last();
        rest = &rest[from.len()..];
    }
    out
}

/// A text's syntax error as rumoca's parser words it (None: it parses).
pub fn check(text: &str) -> Option<String> {
    rumoca_phase_parse::parse_to_ast(text.trim_start_matches('\u{feff}'), "diagram.mo").err().map(|e| format!("{e:#}").lines().take(4).collect::<Vec<_>>().join(" "))
}

/// A problem of a Modelica text and where it is: `from`..`to` in UTF-16 units of the text (an
/// editor's positions); none: in no place of it (a class it uses, the model as a whole).
#[derive(Serialize, Debug)]
pub struct Problem {
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub message: String,
    /// "error" or "warning"
    pub severity: &'static str,
    /// rumoca's code for it (ED020, WD001 …); none: the parser's or fabelica's own
    pub code: Option<String>,
    /// what rumoca adds: where else, and what helps
    pub notes: Vec<String>,
    /// the diagram's component it is at: whose declaration, or the first of a connect
    pub inst: Option<String>,
}

/// The function calls a text's equations make for their effect alone (`check(x);`, outside a
/// when): the compiler leaves such an equation out without a word, and its assertions with it
/// (the Standard Library's `checkBoundary` goes the same way). A `terminate(..)` is evaluated,
/// alone (it ends the run at its start) and in the branches of if-equations, but not in a
/// for-equation. Each a warning at its place, with what is evaluated instead.
/// `Connections.root(..)` and its kin are the compiler's own.
pub fn calls_left_out(text: &str) -> Vec<Problem> {
    use rumoca_ir_ast::Equation;
    let body = text.trim_start_matches('\u{feff}');
    let lead = text.len() - body.len();
    let Ok(ast) = rumoca_phase_parse::parse_to_ast(body, "diagram.mo") else { return vec![] };
    // (`looped`: in a for-equation, where a terminate is left out as any other call)
    fn walk(eqs: &[Equation], looped: bool, out: &mut Vec<(String, usize, usize)>) {
        for e in eqs {
            match e {
                Equation::FunctionCall { comp, span, .. } => {
                    let name = comp.parts.iter().map(|p| p.ident.text.as_ref()).collect::<Vec<&str>>().join(".");
                    // (an assert written as a call is one; the connection graph's are the compiler's)
                    if name != "assert" && !name.starts_with("Connections.") && !(!looped && name == "terminate") {
                        out.push((name, span.start.0, span.end.0));
                    }
                }
                Equation::For { equations, .. } => walk(equations, true, out),
                Equation::If { cond_blocks, else_block } => {
                    cond_blocks.iter().for_each(|b| walk(&b.eqs, looped, out));
                    walk(else_block.as_deref().unwrap_or(&[]), looped, out);
                }
                _ => {}
            }
        }
    }
    // (the text's own classes: a class written inside one of them may be used nowhere, and a
    // warning there would speak of a run it has no part in)
    let mut found = vec![];
    for c in ast.classes.values() {
        walk(&c.equations, false, &mut found);
        walk(&c.initial_equations, false, &mut found);
    }
    found
        .into_iter()
        .map(|(name, a, b)| Problem {
            severity: "warning",
            notes: vec![if name == "terminate" {
                "what is evaluated: a terminate outside a for-equation, in a branch of an if-equation (if condition then terminate(\"..\"); end if;) or in a when".to_string()
            } else {
                format!("what is evaluated: a check as an equation of its own, assert(condition, \"message\"), or a function with a result that is used (ok = {name}(..))")
            }],
            ..Problem::at(text, a + lead, b + lead, format!("{name}(..) is called for its effect alone: the compiler leaves this equation out, and what it would do does not happen"))
        })
        .collect()
}

impl Problem {
    /// Of the bytes `from`..`to` of `text` (past its end: to its end).
    pub(super) fn at(text: &str, from: usize, to: usize, message: String) -> Self {
        let u = |mut b: usize| {
            b = b.min(text.len());
            while !text.is_char_boundary(b) {
                b -= 1;
            }
            text[..b].encode_utf16().count()
        };
        Problem { from: Some(u(from)), to: Some(u(to.max(from))), inst: inst_at(text, from), ..Problem::of(message) }
    }
    pub fn of(message: String) -> Self {
        Problem { from: None, to: None, message, severity: "error", code: None, notes: vec![], inst: None }
    }
}

/// The component whose declaration the byte `at` of a diagram's text is in, or the first one of
/// the connect it is in (none: an equation, a class's head).
pub(super) fn inst_at(text: &str, at: usize) -> Option<String> {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    // (a class's head: no component's; a section's keyword, `protected Real x;`: the statement's)
    let line = text[text[..at].rfind('\n').map_or(0, |i| i + 1)..].lines().next().unwrap_or("");
    let first = line.split_whitespace().next().unwrap_or("");
    if matches!(first, "model" | "block" | "class" | "connector" | "record" | "package" | "function" | "type" | "operator" | "partial" | "encapsulated" | "expandable" | "within" | "end") {
        return None;
    }
    // (its statement: from the `;` before it to the one after, neither in a string or a comment)
    let (mut start, mut end, mut quoted, mut comment, mut block) = (0, text.len(), false, false, false);
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '*' if block && chars.peek().is_some_and(|d| d.1 == '/') => _ = (chars.next(), block = false),
            _ if block => {}
            '\n' => comment = false,
            _ if comment => {}
            '\\' if quoted => _ = chars.next(),
            '"' => quoted = !quoted,
            '/' if !quoted && chars.peek().is_some_and(|d| d.1 == '/') => comment = true,
            '/' if !quoted && chars.peek().is_some_and(|d| d.1 == '*') => _ = (chars.next(), block = true),
            ';' if !quoted && i < at => start = i + 1,
            ';' if !quoted => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    // (the statement without its strings and comments: a description is no name)
    let mut stmt = String::new();
    let mut chars = text[start..end].chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                while let Some(d) = chars.next() {
                    if d == '\\' {
                        chars.next();
                    } else if d == '"' {
                        break;
                    }
                }
                stmt.push(' ');
            }
            '/' if chars.peek() == Some(&'/') => {
                while chars.next().is_some_and(|d| d != '\n') {}
                stmt.push(' ');
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                while let Some(d) = chars.next() {
                    if d == '*' && chars.peek() == Some(&'/') {
                        chars.next();
                        break;
                    }
                }
                stmt.push(' ');
            }
            _ => stmt.push(c),
        }
    }
    // (cut at the keyword `annotation(`, not at a name that has it: `annotationTank`)
    let cut = stmt.match_indices("annotation").map(|(k, _)| k).find(|&k| !stmt[..k].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') && stmt[k + 10..].trim_start().starts_with('('));
    let stmt = &stmt[..cut.unwrap_or(stmt.len())];
    let mut words = stmt.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).filter(|w| !w.is_empty() && !w.starts_with(|c: char| c.is_ascii_digit())).peekable();
    // (what opens a statement: a section, a class's head)
    loop {
        match words.peek().copied() {
            Some("equation" | "algorithm" | "initial" | "public" | "protected" | "encapsulated" | "partial" | "expandable") => _ = words.next(),
            Some("model" | "block" | "class" | "connector" | "record" | "package" | "function" | "type" | "operator") => _ = (words.next(), words.next()),
            _ => break,
        }
    }
    let prefix = ["parameter", "constant", "input", "output", "flow", "stream", "discrete", "inner", "outer", "replaceable", "redeclare", "final", "each"];
    let rest: Vec<&str> = words.skip_while(|w| prefix.contains(w)).collect();
    let reserved = |w: &str| KEYWORDS.contains(&w) && !matches!(w, "Real" | "Integer" | "Boolean" | "String");
    // (a declaration's name follows its type over blanks or its dimensions; an equation's second
    // word over `=`, `:=`, an operator: `PI.u = LT201_PV` declares nothing)
    let declares = |ty: &str| {
        // (the type as a word of its own: not the end of `equation` before `n = m`)
        let word = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
        let after = stmt.match_indices(ty).filter(|(k, _)| !stmt[..*k].ends_with(word)).map(|(k, _)| k + ty.len()).find(|&k| !stmt[k..].starts_with(word));
        after.is_some_and(|k| {
            let r = stmt[k..].trim_start();
            let r = if r.starts_with('[') { r.find(']').map_or("", |e| r[e + 1..].trim_start()) } else { r };
            r.starts_with(|c: char| c.is_alphabetic() || c == '_')
        })
    };
    match rest.as_slice() {
        ["connect", a, ..] => a.split('.').next().map(str::to_string),
        [ty, name, ..] if !reserved(ty) && !reserved(name) && !name.contains('.') && declares(ty) => Some(name.to_string()),
        _ => None,
    }
}

/// A text's syntax errors, where they are (none: it parses).
pub fn syntax(text: &str) -> Vec<Problem> {
    let body = text.trim_start_matches('\u{feff}');
    let lead = text.len() - body.len();
    let Err(errs) = rumoca_phase_parse::parse_to_ast_with_errors(body, "diagram.mo") else { return vec![] };
    errs.iter()
        .map(|e| {
            use rumoca_phase_parse::ParseError as E;
            let message = match e {
                E::SyntaxError { message, expected, .. } if !expected.is_empty() && expected.len() <= 12 => format!("{message} (expected {})", expected.join(" ")),
                E::SyntaxError { message, .. } | E::IoError { message, .. } => message.clone(),
                E::NoAstProduced { .. } => "no Modelica class in this text".into(),
            };
            // (to the end of its line at most: a parser that gave up there spans the rest of the text)
            let (from, to) = (e.span().start.0.min(body.len()), e.span().end.0);
            let eol = body[from..].find('\n').map_or(body.len(), |i| from + i);
            Problem::at(text, lead + from, lead + to.min(eol).max(from + 1), message)
        })
        .collect()
}

/// A Modelica text laid out as rumoca's formatter lays it out (its indentation made regular).
pub fn format(text: &str) -> Result<String, String> {
    let body = text.trim_start_matches('\u{feff}');
    let opts = rumoca_tool_fmt::FormatOptions { normalize_indentation: true, ..Default::default() };
    rumoca_tool_fmt::format(body, &opts).map(|f| format!("{}{f}", &text[..text.len() - body.len()])).map_err(|e| e.to_string())
}

pub fn is_diagram(path: &str) -> bool {
    std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("mo"))
}

/// The diagram's items: its components and connections, everything else as raw text in between.
/// A file without a model (a package, a function) is one raw item.
pub fn load(src: &str) -> Vec<Item> {
    let Some(sc) = scan(src) else { return vec![Item::Raw { line: src.to_string() }] };
    let mut items = vec![];
    let mut at = 0;
    for st in &sc.stmts {
        let text = &src[st.s..st.e];
        let item = match st.kind {
            Sk::Comp => comp_info(text).map(|c| {
                let mut attrs = BTreeMap::from([("InstName".to_string(), c.inst)]);
                if !c.mods.is_empty() {
                    attrs.insert("Modifiers".into(), c.mods);
                }
                if (c.place.kx, c.place.ky) != (1.0, 1.0) {
                    attrs.insert("MoScale".into(), format!("{} {}", c.place.kx, c.place.ky));
                }
                if !c.est.is_empty() {
                    attrs.insert("Estimate".into(), c.est);
                }
                Item::Sym { sym: c.ty, x: c.place.x, y: c.place.y, rot: c.place.rot, attrs, extra: vec![text.to_string()] }
            }),
            Sk::Conn => conn_info(text).map(|c| Item::Conn { a: c.a, b: c.b, p: c.p, extra: vec![text.to_string()], ap: c.ap }),
            Sk::Other => None,
        };
        if let Some(item) = item {
            if st.s > at {
                items.push(Item::Raw { line: src[at..st.s].to_string() });
            }
            items.push(item);
            at = st.e;
        }
    }
    if at < src.len() {
        items.push(Item::Raw { line: src[at..].to_string() });
    }
    items
}

/// The components a class's text declares without a placement (a tool's model that has no diagram):
/// class, name, modifiers each.
pub(super) fn unplaced(src: &str) -> Vec<(String, String, String)> {
    let Some(sc) = scan(src) else { return vec![] };
    // (the scan's components are those placed: one of none among its other statements, an equation not one)
    sc.stmts.iter().filter(|st| matches!(st.kind, Sk::Other)).filter_map(|st| comp_decl(&src[st.s..st.e])).collect()
}

pub(super) fn sym_place(x: i32, y: i32, rot: &str, attrs: &BTreeMap<String, String>) -> Place {
    let mut k = attrs.get("MoScale").map_or(vec![], |s| s.split_whitespace().filter_map(|v| v.parse().ok()).collect::<Vec<f64>>());
    k.resize(2, 1.0);
    Place { x, y, rot: rot.to_string(), kx: k[0], ky: k[1] }
}

/// A new component's declaration (`est`: its parameters to estimate, as `estimate(…)` holds them).
fn new_comp(prefixes: &str, ty: &str, inst: &str, mods: &str, p: &Place, est: &str) -> String {
    let mods = if mods.is_empty() { String::new() } else { format!("({mods})") };
    let est = if est.is_empty() { String::new() } else { format!(", __fabelica(estimate({est}))") };
    // (a component's prefixes as its class asks for them, `inner`: only words that are prefixes)
    let prefixes: String = prefixes.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| ["inner", "outer", "parameter", "constant", "discrete", "input", "output", "final", "replaceable"].contains(w)).map(|w| format!("{w} ")).collect();
    format!("{prefixes}{ty} {inst}{mods} annotation(Placement({}){est});", transformation(p))
}

/// A component as written, patched where it changed: its placement, its modifiers, its name
/// (its description, prefixes and other annotations stay). None: `src` is not its declaration.
fn comp_text(it: &Item, src: &str) -> Option<String> {
    let Item::Sym { sym, x, y, rot, attrs, .. } = it else { return None };
    let (inst, mods) = (attrs.get("InstName").map_or("", |s| s), attrs.get("Modifiers").map_or("", |s| s));
    let p = sym_place(*x, *y, rot, attrs);
    let c = comp_info(src).filter(|c| c.ty == *sym)?;
    let mut out = src.to_string();
    // (from the back: the earlier positions stay valid)
    if c.place != p {
        // (the model's connector moved in its diagram, its icon's place that one so far: its icon keeps it where it
        // was, written as its own iconTransformation; the diagram and the icon place it apart from now on)
        let stays = attrs.contains_key("MoIconStays") && !src.contains("iconTransformation");
        let call = if stays { format!("{}, {}", transformation(&p), placement("iconTransformation", &c.place)) } else { transformation(&p) };
        out.replace_range(c.tr_at.0..c.tr_at.1, &call);
    }
    if c.mods != mods {
        out.replace_range(c.mods_at.0..c.mods_at.1, &if mods.is_empty() { String::new() } else { format!("({mods})") });
    }
    if c.inst != inst {
        out.replace_range(c.inst_at.0..c.inst_at.1, inst);
    }
    // (its parameters to estimate, in its annotation: last, on the text as it is now)
    let est = attrs.get("Estimate").map_or("", |s| s.trim());
    let c = comp_info(&out)?;
    if c.est != est {
        let src = out.clone();
        match (c.est_at, c.fabelica_at) {
            // (gone: `estimate(…)` out, with `__fabelica(…)` if that was all it said)
            (Some(at), Some(nm)) if est.is_empty() => {
                let open = nm.0 + src[nm.0..].find('(').unwrap_or(0) + 1;
                if src[open..nm.1 - 1].trim() == &src[at.0..at.1] {
                    // (with the comma before it, or, first in the annotation, the one after)
                    match src[..nm.0].trim_end().strip_suffix(',') {
                        Some(r) => out.replace_range(r.len()..nm.1, ""),
                        None => out.replace_range(nm.0..src[nm.1..].find(|c: char| !c.is_whitespace() && c != ',').map_or(nm.1, |k| nm.1 + k), ""),
                    }
                } else {
                    match src[..at.0].trim_end().strip_suffix(',') {
                        Some(r) => out.replace_range(r.len()..at.1, ""),
                        None => out.replace_range(at.0..src[at.1..].find(|c: char| !c.is_whitespace() && c != ',').map_or(at.1, |k| at.1 + k), ""),
                    }
                }
            }
            (Some(at), _) => out.replace_range(at.0..at.1, &format!("estimate({est})")),
            // (into `__fabelica(…)`, after what it says; an empty one: its only argument)
            (None, Some(nm)) => {
                let open = nm.0 + src[nm.0..].find('(').unwrap_or(0) + 1;
                let sep = if src[open..nm.1 - 1].trim().is_empty() { "" } else { ", " };
                out.insert_str(nm.1 - 1, &format!("{sep}estimate({est})"));
            }
            (None, None) => out.insert_str(c.annotation_end, &format!(", __fabelica(estimate({est}))")),
        }
    }
    Some(out)
}

fn new_conn(a: &str, b: &str, p: &[i32], ap: &str) -> String {
    let mark = if ap.is_empty() { String::new() } else { format!("__fabelica(analysis = \"{ap}\")") };
    match (p.len() < 4, mark.is_empty()) {
        (true, true) => format!("connect({a}, {b});"),
        (true, false) => format!("connect({a}, {b}) annotation({mark});"),
        (false, true) => format!("connect({a}, {b}) annotation(Line(points = {}));", points(p)),
        (false, false) => format!("connect({a}, {b}) annotation(Line(points = {}), {mark});", points(p)),
    }
}

/// A connect statement with its linear analysis point `ap` (none: "") as fabelica writes it,
/// `__fabelica(analysis = "loop")` in its annotation, the rest as written.
fn with_analysis(st: &str, ap: &str) -> String {
    let t = lex(st);
    let tx = |k: usize| t.get(k).map_or("", |t| &st[t.s..t.e]);
    let mut out = st.to_string();
    // (the one there: replaced, or taken out with the comma before it)
    if let Some(k) = (0..t.len()).find(|&k| tx(k) == "__fabelica" && tx(k + 1) == "(" && tx(k + 2) == "analysis") {
        let Some(end) = matching(st, &t, k + 1) else { return out };
        if !ap.is_empty() {
            out.replace_range(t[k].s..t[end].e, &format!("__fabelica(analysis = \"{ap}\")"));
            return out;
        }
        let from = if k > 0 && tx(k - 1) == "," { t[k - 1].s } else { t[k].s };
        let to = if tx(k - 1) != "," && tx(end + 1) == "," { t[end + 1].e } else { t[end].e };
        out.replace_range(from..to, "");
        // (an annotation left empty: gone)
        let t2 = lex(&out);
        if let Some(a) = (0..t2.len()).find(|&j| &out[t2[j].s..t2[j].e] == "annotation" && t2.get(j + 2).is_some_and(|c| &out[c.s..c.e] == ")")) {
            let (s0, e0) = (t2[a].s, t2[a + 2].e);
            out.replace_range(s0..e0, "");
            out = out.replace(" ;", ";");
        }
        return out;
    }
    if ap.is_empty() {
        return out;
    }
    let mark = format!("__fabelica(analysis = \"{ap}\")");
    match (0..t.len()).find(|&k| tx(k) == "annotation" && tx(k + 1) == "(").and_then(|k| matching(st, &t, k + 1)) {
        Some(end) => out.insert_str(t[end].s, &format!(", {mark}")),
        None => match t.iter().rposition(|x| &st[x.s..x.e] == ";") {
            Some(semi) => out.insert_str(t[semi].s, &format!(" annotation({mark})")),
            None => out.push_str(&format!(" annotation({mark})")),
        },
    }
    out
}

fn conn_text(it: &Item, src: &str) -> String {
    let Item::Conn { a, b, p, ap, .. } = it else { return src.to_string() };
    let Some(c) = conn_info(src) else { return new_conn(a, b, p, ap) };
    if c.ap != *ap {
        return conn_text(it, &with_analysis(src, ap));
    }
    // (other ends, a part renamed: the call's names replaced, its line's color and the rest kept)
    let mut out = src.to_string();
    if c.a != *a || c.b != *b {
        let t = lex(src);
        let Some(close) = call_at(src, &t, 0) else { return new_conn(a, b, p, ap) };
        out = format!("connect({a}, {b}){}", &src[t[close].e..]);
    }
    let Some(c) = conn_info(&out) else { return new_conn(a, b, p, ap) };
    match c.pts_at {
        _ if c.p == *p => out,
        Some((s, e)) if p.len() >= 4 => {
            out.replace_range(s..e, &points(p));
            out
        }
        _ => new_conn(a, b, p, ap),
    }
}

/// The file of these items: each component and connection as it was written unless it changed;
/// new ones after the last of their kind (connections in an equation section, made if needed).
/// An error rather than a file that lost something: items a Modelica diagram cannot hold, or
/// parts for a file that has no model.
pub fn write(items: &[Item]) -> Result<String, String> {
    let (mut out, mut comps, mut conns) = (String::new(), vec![], vec![]);
    // a statement is its first item's: a copy of that item (a duplicate) is a new part
    let (mut seen, mut ends) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    for it in items {
        match it {
            Item::Raw { line } => out += line,
            Item::Sym { extra, sym, x, y, rot, attrs } => {
                // (each part a name, or a quoted one: 'My Valve')
                if sym.split('.').any(|s| s.is_empty() || !(s.chars().all(|c| c.is_alphanumeric() || c == '_') || (s.len() > 1 && s.starts_with('\'') && s.ends_with('\'')))) {
                    return Err(format!("{sym} is no Modelica class: a diagram holds Modelica components only"));
                }
                match extra.first().filter(|s| seen.insert(s.as_str())).and_then(|s| comp_text(it, s)) {
                    Some(text) => out += &text,
                    None => comps.push(new_comp(attrs.get("Prefixes").map_or("", |s| s), sym, attrs.get("InstName").map_or("", |s| s), attrs.get("Modifiers").map_or("", |s| s), &sym_place(*x, *y, rot, attrs), attrs.get("Estimate").map_or("", |s| s))),
                }
            }
            // (the same two ends twice: once; a copy with other ends: one more)
            Item::Conn { a, b, .. } if !ends.insert(if a < b { (a, b) } else { (b, a) }) => {}
            Item::Conn { extra, a, b, p, ap } => match extra.first() {
                Some(src) if seen.insert(src.as_str()) => out += &conn_text(it, src),
                _ => conns.push(new_conn(a, b, p, ap)),
            },
            _ => return Err("a Modelica diagram holds components and connections only: no wires, labels, texts or drawings".into()),
        }
    }
    insert(&mut out, &comps, &conns)?;
    Ok(out)
}

/// Where text goes that is put before `at`: the start of its line, where only blanks lead up to
/// it (the annotation or `end` there keeps its indentation).
pub(super) fn line_start(out: &str, at: usize) -> usize {
    let line = out[..at].rfind('\n').map_or(0, |n| n + 1);
    if out[line..at].trim().is_empty() { line } else { at }
}

/// Declarations after the model's last element and equations after its last equation (in an
/// equation section, made if there is none).
/// Components and connections added to a model's text; where and how much was added (in the
/// text as it was, the earlier first).
pub(super) fn insert(out: &mut String, comps: &[String], conns: &[String]) -> Result<Vec<(usize, usize)>, String> {
    if comps.is_empty() && conns.is_empty() {
        return Ok(vec![]);
    }
    let Some(sc) = scan(out) else { return Err("this file has no model to add components or connections to (a package or a connector)".into()) };
    let block = |v: &[String]| v.iter().map(|s| format!("\n  {s}")).collect::<String>();
    let mut ins = vec![];
    match sc.eqs_end {
        Some(at) if !conns.is_empty() => ins.push((at, block(&conns))),
        None if !conns.is_empty() => {
            ins.push((line_start(out, sc.tail), format!("equation{}\n", block(&conns))));
        }
        _ => {}
    }
    if !comps.is_empty() {
        ins.push((sc.elems_end, block(&comps)));
    }
    // the later position first (an element section may follow the equations): the earlier stays valid
    ins.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    ins.iter().for_each(|(at, text)| out.insert_str(*at, text));
    Ok(ins.iter().rev().map(|(at, text)| (*at, text.len())).collect())
}


/// `experiment(StopTime = …, Interval = …)` of the model: (stop, interval). Modelica's default
/// stop time is 1 s; without an interval, 500 steps.
pub fn experiment(src: &str) -> (f64, f64) {
    let (_, stop, dt) = experiment3(src);
    (stop, dt)
}

/// [`experiment`] with its StartTime first (0 without one).
/// The model's `experiment(…)` annotation, parsed (the model's own where the file is a diagram:
/// not another class's after it).
pub(super) fn experiment_of(src: &str) -> Option<V> {
    model_annotation(src, "experiment")
}

/// The model's annotation `name(…)`, parsed (`experiment`, `uses`): the model's own where the
/// file is a diagram, not another class's after it.
pub(super) fn model_annotation(src: &str, name: &str) -> Option<V> {
    let body = match scan(src) {
        Some(sc) if src[sc.tail..].starts_with("annotation") => &src[sc.tail..],
        // (a model without an annotation has none: a class after it in the file says its own)
        Some(_) => return None,
        // (a text that is no diagram: wherever it stands)
        None => src,
    };
    let body = { let t = lex(body); matching(body, &t, 1).map_or(body, |j| &body[..t[j].e]) };
    let src = body;
    let t = lex(src);
    let tx = |k: usize| t.get(k).map_or("", |t| &src[t.s..t.e]);
    (0..t.len()).rev().find(|&k| tx(k) == name && tx(k + 1) == "(").and_then(|k| Some(parse_value(&src[t[k].s..t[call_at(src, &t, k)?].e])))
}

/// The solver a model's runs take (`experiment(__fabelica_solver = "bdf")`): "rk" (explicit, the
/// fastest; no stiff model), "bdf" (implicit, for stiff models: a fast controller, a heating
/// loop), "auto"; "euler" and "implicit-euler", each with a fixed step (fabelica#29: what a lecture
/// on numerics shows, the explicit one unstable past 2/|λ|, the implicit one not).
pub fn solver_of(src: &str) -> String {
    match experiment_of(src).as_ref().and_then(|e| e.get("__fabelica_solver")) {
        Some(V::Str(s)) if matches!(s.as_str(), "bdf" | "auto" | "euler" | "implicit-euler") => s.clone(),
        _ => "rk".into(),
    }
}

/// The solver of a model's runs and its options: Euler's fixed step `__fabelica_step`, else the
/// Interval. The implicit one is rumoca's linearly implicit Euler, its Jacobian new at each step:
/// `(I - hJ) dx = h f(x)`, for a linear model implicit Euler itself.
pub(crate) fn solver_options(src: &str) -> (rumoca_sim::SimSolverMode, Option<rumoca_sim::BackendOptions>) {
    let step = || experiment_of(src).as_ref().and_then(|e| e.get("__fabelica_step")).and_then(V::num).filter(|h| *h > 0.0).unwrap_or(experiment3(src).2);
    match solver_of(src).as_str() {
        "bdf" => (rumoca_sim::SimSolverMode::Bdf, None),
        "auto" => (rumoca_sim::SimSolverMode::Auto, None),
        "euler" => (rumoca_sim::SimSolverMode::FixedStep, Some(rumoca_sim::fixed_step_backend_options(step(), 1))),
        "implicit-euler" => (
            rumoca_sim::SimSolverMode::VelImplicit,
            Some(rumoca_sim::BackendOptions::new(rumoca_sim::NumericalBackend::VelImplicit, rumoca_solver_velimplicit::VelImplicitConfig { step: step(), jacobian_reuse: 1, sparse_lu: true })),
        ),
        _ => (rumoca_sim::SimSolverMode::RkLike, None),
    }
}

pub fn experiment3(src: &str) -> (f64, f64, f64) {
    let e = experiment_of(src);
    let get = |n: &str| e.as_ref().and_then(|e| e.get(n)).and_then(V::num);
    let start = get("StartTime").unwrap_or(0.0);
    let stop = get("StopTime").filter(|v| *v > 0.0).unwrap_or(1.0);
    // (a run of no length, StartTime = StopTime: its steps as the StopTime's, never 0)
    let span = if stop > start { stop - start } else { stop.abs().max(1.0) };
    (start, stop, get("Interval").filter(|v| *v > 0.0).unwrap_or(span / 500.0))
}

/// The source with its model named `to` (its header and its `end`): a diagram saved under
/// another file name is the class of that name, as Modelica has it.
pub fn rename_model(src: &str, to: &str) -> String {
    let Some(from) = model_name(src) else { return src.to_string() };
    let t = lex(src);
    let tx = |k: usize| t.get(k).map_or("", |t| &src[t.s..t.e]);
    let head = (1..t.len()).find(|&k| tx(k) == from && CLASS_KW.contains(&tx(k - 1)));
    let end = (1..t.len()).rev().find(|&k| tx(k) == from && tx(k - 1) == "end");
    let mut out = src.to_string();
    for k in [end, head].into_iter().flatten() {
        out.replace_range(t[k].s..t[k].e, to);
    }
    out
}

/// The names a Modelica text uses (its identifiers, once each).
pub fn idents(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    lex(text).iter().filter(|t| t.k == Kind::Ident).map(|t| text[t.s..t.e].to_string()).filter(|n| seen.insert(n.clone())).collect()
}

/// The model's name: its first class's.
/// The class a diagram's text is, by its full name (`within` its package): where the names it
/// uses are looked up first (a library class's copy says `Interfaces.FluidPort`).
pub fn scope_of(src: &str) -> String {
    let src = src.trim_start_matches('\u{feff}');
    let t = lex(src);
    let tx = |k: &Tok| &src[k.s..k.e];
    let within: String = if t.first().is_some_and(|k| tx(k) == "within") { t[1..].iter().map(tx).take_while(|w| *w != ";").collect() } else { String::new() };
    [within, model_name(src).unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(".")
}

pub(super) fn model_name(src: &str) -> Option<String> {
    let t = lex(src);
    // (a folder's file: a connector, record, function … too)
    let k = (0..t.len()).find(|&k| CLASS_KW.contains(&&src[t[k].s..t[k].e]))?;
    t.get(k + 1).map(|t| src[t.s..t.e].to_string())
}
