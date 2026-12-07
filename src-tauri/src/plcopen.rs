//! PLCopen XML (TC6, version 2.01) of the Structured Text export (st.rs): its functions and its
//! function block, each a POU with its interface as XML and its body as Structured Text, and a
//! program beside them that calls the block once, as an example of its wiring: analog counts in
//! and out, scaled to their ranges; no task, which is the PLC's configuration. A PLC's development environment imports the file whole, where
//! the plain text asks for each unit to be made and pasted by hand. With it, notes on what stays
//! to do by hand: the task, the channels, the ranges.
//!
//! Made from the Structured Text itself, read back unit by unit: what the two exports hold is the
//! same by construction.

type R<T> = Result<T, String>;

struct Var {
    name: String,
    ty: String,
    init: Option<String>,
    /// (an input that is a parameter: after the text's `(* parameters *)`)
    param: bool,
    doc: Option<String>,
}

struct Pou {
    kind: &'static str,
    name: String,
    ret: Option<String>,
    vars: Vec<(&'static str, Vec<Var>)>,
    /// (its pragmas `{attribute 'symbol' := 'readwrite'}`, the lines right before it)
    attrs: Vec<(String, String)>,
    body: String,
    doc: Option<String>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The Structured Text's units: `FUNCTION name : T` and `FUNCTION_BLOCK name`, their VAR sections
/// (a declaration a line), the statements after them.
fn pous(st: &str) -> R<Vec<Pou>> {
    let out = units(st)?;
    if !out.iter().any(|p| p.kind == "functionBlock") {
        return Err("the Structured Text has no whole function block".into());
    }
    Ok(out)
}

/// The units of `st`, as [pous] reads them, whatever they are.
fn units(st: &str) -> R<Vec<Pou>> {
    let (mut out, mut cur): (Vec<Pou>, Option<Pou>) = (vec![], None);
    let (mut section, mut body, mut param) = (false, false, false);
    let mut attrs: Vec<(String, String)> = vec![];
    for line in st.lines() {
        let Some(p) = &mut cur else {
            // (an attribute pragma before a unit: the unit's)
            if let Some((n, v)) = line.trim().strip_prefix("{attribute '").and_then(|r| r.strip_suffix("'}")).and_then(|r| r.split_once("' := '")) {
                attrs.push((n.to_string(), v.to_string()));
                continue;
            }
            if let Some(n) = line.strip_prefix("FUNCTION_BLOCK ") {
                cur = Some(Pou { kind: "functionBlock", name: n.trim().into(), ret: None, vars: vec![], attrs: std::mem::take(&mut attrs), body: String::new(), doc: None });
            } else if let Some(n) = line.strip_prefix("PROGRAM ") {
                cur = Some(Pou { kind: "program", name: n.trim().into(), ret: None, vars: vec![], attrs: std::mem::take(&mut attrs), body: String::new(), doc: None });
            } else if let Some(r) = line.strip_prefix("FUNCTION ") {
                let (n, t) = r.split_once(" : ").ok_or_else(|| format!("a function without its type: {line}"))?;
                cur = Some(Pou { kind: "function", name: n.trim().into(), ret: Some(t.trim().into()), vars: vec![], attrs: std::mem::take(&mut attrs), body: String::new(), doc: None });
            }
            (section, body, param) = (false, false, false);
            continue;
        };
        if line == "END_FUNCTION" || line == "END_FUNCTION_BLOCK" || line == "END_PROGRAM" {
            out.extend(cur.take());
        } else if body {
            p.body += line;
            p.body.push('\n');
        } else if section {
            let l = line.trim();
            if l == "END_VAR" {
                section = false;
            } else if l == "(* parameters *)" {
                param = true;
            } else {
                let (name, rest) = l.strip_suffix(';').and_then(|d| d.split_once(" : ")).ok_or_else(|| format!("not a declaration: {line}"))?;
                let (ty, init) = match rest.split_once(" := ") {
                    Some((t, i)) => (t, Some(i.to_string())),
                    None => (rest, None),
                };
                p.vars.last_mut().unwrap().1.push(Var { name: name.into(), ty: ty.into(), init, param, doc: None });
            }
        } else {
            let tag = match line {
                "VAR_INPUT" => "inputVars",
                "VAR_OUTPUT" => "outputVars",
                "VAR_IN_OUT" => "inOutVars",
                "VAR" => "localVars",
                "VAR_TEMP" => "tempVars",
                _ => "",
            };
            if tag.is_empty() {
                body = true;
                p.body += line;
                p.body.push('\n');
            } else {
                (section, param) = (true, false);
                p.vars.push((tag, vec![]));
            }
        }
    }
    if cur.is_some() {
        return Err("the Structured Text has a unit without its end".into());
    }
    Ok(out)
}

/// `st` with its named array types (`TYPE name : ARRAY[…] OF …;` `END_TYPE`, as st.rs writes them)
/// written where they are used, their declarations left out: PLCopen gives each variable its array
/// type itself.
fn arrays_inline(st: &str) -> String {
    let mut aliases: Vec<(String, String)> = vec![];
    let mut kept: Vec<&str> = vec![];
    let mut lines = st.lines().peekable();
    while let Some(l) = lines.next() {
        let alias = l.strip_prefix("TYPE ").and_then(|r| r.strip_suffix(';')).and_then(|r| r.split_once(" : ")).filter(|(_, t)| t.starts_with("ARRAY["));
        match alias {
            Some((n, t)) if lines.peek() == Some(&"END_TYPE") => {
                aliases.push((n.to_string(), t.to_string()));
                lines.next();
                if lines.peek() == Some(&"") {
                    lines.next();
                }
            }
            _ => kept.push(l),
        }
    }
    if aliases.is_empty() {
        return st.to_string();
    }
    let mut out = kept.join("\n") + if st.ends_with('\n') { "\n" } else { "" };
    // (the longest names first: `…_BOOL_12` before `…_BOOL_1`, its start)
    aliases.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    for (n, t) in aliases {
        out = out.replace(&format!(" : {n}"), &format!(" : {t}"));
    }
    out
}

/// The Structured Text's structures, `TYPE name :` `STRUCT` its fields `END_STRUCT;` `END_TYPE` (a PEA's
/// blocks' on the PLC): (name, its fields with their types).
fn structs(st: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<(String, String)>)> = vec![];
    let mut open = false;
    for line in st.lines() {
        if let Some(n) = line.strip_prefix("TYPE ").and_then(|r| r.strip_suffix(" :")) {
            out.push((n.trim().into(), vec![]));
            open = true;
        } else if line == "END_TYPE" {
            open = false;
        } else if let Some((n, t)) = line.trim().strip_suffix(';').and_then(|d| d.split_once(" : ")).filter(|_| open) {
            out.last_mut().unwrap().1.push((n.into(), t.into()));
        }
    }
    out
}

/// A type as XML: an elementary one its element, an array its dimensions and base type, any other
/// name a function block's.
fn ty_xml(t: &str) -> R<String> {
    if let Some(r) = t.strip_prefix("ARRAY[") {
        let (dims, base) = r.split_once("] OF ").ok_or_else(|| format!("not an array type: {t}"))?;
        let mut s = String::from("<array>");
        for d in dims.split(", ") {
            let (lo, hi) = d.split_once("..").ok_or_else(|| format!("not an array type: {t}"))?;
            s += &format!("<dimension lower=\"{lo}\" upper=\"{hi}\"/>");
        }
        return Ok(format!("{s}<baseType>{}</baseType></array>", ty_xml(base)?));
    }
    if let Some(base) = t.strip_prefix("POINTER TO ") {
        return Ok(format!("<pointer><baseType>{}</baseType></pointer>", ty_xml(base)?));
    }
    Ok(match t {
        "BOOL" | "BYTE" | "WORD" | "DWORD" | "INT" | "DINT" | "LINT" | "REAL" | "LREAL" => format!("<{t}/>"),
        "STRING" => "<string/>".into(),
        _ if t.starts_with("STRING[") && t.ends_with(']') => format!("<string length=\"{}\"/>", &t[7..t.len() - 1]),
        _ => format!("<derived name=\"{}\"/>", esc(t)),
    })
}

/// A structure's initial members, `VAHLim := 1.9, VState0 := 'a, b'`, split at the commas outside its
/// texts (an ST string's quote escaped as $').
fn outside_texts(s: &str) -> Vec<&str> {
    let (mut out, mut from, mut text, mut escaped) = (vec![], 0, false, false);
    for (i, c) in s.char_indices() {
        if text && c == '$' && !escaped {
            escaped = true;
            continue;
        }
        if c == '\'' && !escaped {
            text = !text;
        } else if c == ',' && !text && s[i..].starts_with(", ") {
            out.push(&s[from..i]);
            from = i + 2;
        }
        escaped = false;
    }
    out.push(&s[from..]);
    out
}

fn var_xml(v: &Var) -> R<String> {
    let mut s = format!("            <variable name=\"{}\">\n              <type>{}</type>\n", esc(&v.name), ty_xml(&v.ty)?);
    if let Some(i) = &v.init {
        let value = match (i.strip_prefix('[').and_then(|r| r.strip_suffix(']')), i.strip_prefix('(').and_then(|r| r.strip_suffix(')'))) {
            (Some(list), _) => format!("<arrayValue>{}</arrayValue>", list.split(", ").map(|x| format!("<value><simpleValue value=\"{}\"/></value>", esc(x))).collect::<String>()),
            // (a structure's, `(VAHLim := 1.9, …)`: its members')
            (_, Some(members)) => format!("<structValue>{}</structValue>", outside_texts(members).into_iter().map(|m| m.split_once(" := ").map_or(String::new(), |(n, x)| format!("<value member=\"{}\"><simpleValue value=\"{}\"/></value>", esc(n), esc(x)))).collect::<String>()),
            _ => format!("<simpleValue value=\"{}\"/>", esc(i)),
        };
        s += &format!("              <initialValue>{value}</initialValue>\n");
    }
    if let Some(d) = &v.doc {
        s += &format!("              <documentation><xhtml xmlns=\"http://www.w3.org/1999/xhtml\">{}</xhtml></documentation>\n", esc(d));
    }
    Ok(s + "            </variable>\n")
}

fn pou_xml(p: &Pou) -> R<String> {
    let mut s = format!("      <pou name=\"{}\" pouType=\"{}\">\n        <interface>\n", esc(&p.name), p.kind);
    if let Some(t) = &p.ret {
        s += &format!("          <returnType>{}</returnType>\n", ty_xml(t)?);
    }
    for (tag, vars) in &p.vars {
        s += &format!("          <{tag}>\n");
        for v in vars {
            s += &var_xml(v)?;
        }
        s += &format!("          </{tag}>\n");
    }
    // (its attributes as the IDE that has them writes them, in the interface after the variables: other
    // tools leave the vendor's data alone, handleUnknown)
    if !p.attrs.is_empty() {
        s += "          <addData>\n            <data name=\"http://www.3s-software.com/plcopenxml/attributes\" handleUnknown=\"implementation\">\n              <Attributes>\n";
        for (n, v) in &p.attrs {
            s += &format!("                <Attribute Name=\"{}\" Value=\"{}\" />\n", esc(n), esc(v));
        }
        s += "              </Attributes>\n            </data>\n          </addData>\n";
    }
    // (what the unit is: a comment at the head of its body, as an import need not take a POU's documentation)
    let head = p.doc.as_ref().map_or(String::new(), |d| format!("(* {d} *)\n"));
    s += &format!("        </interface>\n        <body>\n          <ST><xhtml xmlns=\"http://www.w3.org/1999/xhtml\">{}{}</xhtml></ST>\n        </body>\n", esc(&head), esc(&p.body));
    Ok(s + "      </pou>\n")
}

/// Now, as XML writes it (UTC).
fn now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    // (the date of a day's number since 1970: Howard Hinnant's civil_from_days)
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719468;
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// The example program of a function block: its Real inputs and outputs analog counts (`_raw`,
/// 0..FullScale over `_lo`..`_hi`), the others as they are; the block called once, its outputs
/// held where the call failed. With it, what of it is to be mapped: (variable, type, what it is).
/// Its own names (the instance, FullScale, a signal's `_raw`, `_lo`, `_hi`) keep clear of each
/// other and of the block's signals, whatever the case, as ST reads names: numbered where taken.
fn example(fb: &Pou, name: &str, units: &[String]) -> (Pou, Vec<[String; 3]>, String) {
    let var = |n: String, ty: &str, init: Option<&str>, doc: String| Var { name: n, ty: ty.into(), init: init.map(String::from), param: false, doc: Some(doc) };
    let of = |tag: &'static str| fb.vars.iter().filter(move |(t, _)| *t == tag).flat_map(|(_, v)| v).filter(|v| !v.param && v.name != "Error" && v.name != "NanSignal");
    // (the signals' own names first: a Boolean one stands in the program under its name)
    let mut taken: std::collections::HashSet<String> = of("inputVars").chain(of("outputVars")).map(|v| v.name.to_ascii_lowercase()).collect();
    // (and of the file's units: the block, its functions, this program)
    taken.extend(units.iter().map(|u| u.to_ascii_lowercase()));
    taken.insert(format!("{}_example", fb.name.to_ascii_lowercase()));
    let mut fresh = |want: String| {
        let mut n = want.clone();
        let mut k = 2;
        while !taken.insert(n.to_ascii_lowercase()) {
            n = format!("{want}{k}");
            k += 1;
        }
        n
    };
    let ctl = fresh("ctl".into());
    let full = fresh("FullScale".into());
    let mut vars = vec![var(ctl.clone(), &fb.name, None, format!("The controller: {} once a cycle", fb.name))];
    let (mut call, mut outs, mut map, mut analog) = (vec![], String::new(), vec![], false);
    for (v, input) in of("inputVars").map(|v| (v, true)).chain(of("outputVars").map(|v| (v, false))) {
        let what = if input { "input" } else { "output" };
        let (to, n) = (if input { "to" } else { "from" }, &v.name);
        if v.ty != "LREAL" {
            vars.push(var(n.clone(), &v.ty, None, format!("The {what} {n}: map it to its channel")));
            if input { call.push(format!("{n} := {n}")) } else { outs += &format!("    {n} := {ctl}.{n};\n") }
            map.push([n.clone(), v.ty.clone(), format!("{what}, {to} {}.{n}", fb.name)]);
            continue;
        }
        analog = true;
        let (raw, lo, hi) = (fresh(format!("{n}_raw")), fresh(format!("{n}_lo")), fresh(format!("{n}_hi")));
        vars.push(var(raw.clone(), "INT", None, format!("The analog {what}'s count for {n}: map it to its channel")));
        vars.push(var(lo.clone(), "LREAL", Some("0.0"), format!("{n} at a count of 0: set it to the channel's range")));
        vars.push(var(hi.clone(), "LREAL", Some("100.0"), format!("{n} at a count of {full}")));
        if input {
            call.push(format!("{n} := {lo} + INT_TO_LREAL({raw})/{full}*({hi} - {lo})"));
        } else {
            outs += &format!("    {raw} := LREAL_TO_INT(MAX(0.0, MIN({full}, ({ctl}.{n} - {lo})/({hi} - {lo})*{full})));\n");
        }
        map.push([raw, "INT".into(), format!("analog {what}, {to} {}.{n}", fb.name)]);
    }
    if analog {
        vars.push(var(full.clone(), "LREAL", Some("27648.0"), "An analog channel's count at the end of its range: the module's".into()));
    }
    let mut body = String::from("(* The inputs, analog counts as values of their ranges; the controller, once a cycle *)\n");
    body += &if call.is_empty() { format!("{ctl}();\n") } else { format!("{ctl}({});\n", call.join(",\n    ")) };
    if !outs.is_empty() {
        body += &format!("(* The outputs: held where the call failed *)\nIF NOT {ctl}.Error THEN\n{outs}END_IF;\n");
    }
    let doc = format!("An example of {}'s wiring: call it from a cyclic task, map its variables to the PLC's channels\n   and set their ranges (see {name}_notes.txt)", fb.name);
    (Pou { kind: "program", name: format!("{}_Example", fb.name), ret: None, vars: vec![("localVars", vars)], attrs: vec![], body, doc: Some(doc) }, map, full)
}

/// A PLCopen XML project's head, up to its types: the file's and its content's.
fn head(name: &str) -> String {
    let stamp = now();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<project xmlns=\"http://www.plcopen.org/xml/tc6_0200\">\n  <fileHeader companyName=\"\" productName=\"fabelica\" productVersion=\"{}\" creationDateTime=\"{stamp}\"/>\n  <contentHeader name=\"{}\" modificationDateTime=\"{stamp}\">\n    <coordinateInfo>\n      <fbd><scaling x=\"1\" y=\"1\"/></fbd>\n      <ld><scaling x=\"1\" y=\"1\"/></ld>\n      <sfc><scaling x=\"1\" y=\"1\"/></sfc>\n    </coordinateInfo>\n  </contentHeader>\n  <types>\n",
        env!("CARGO_PKG_VERSION"),
        esc(name)
    )
}

/// Its end, after the units. (No configuration with its task: a development environment takes one only
/// as a device of its own, and refuses the import's; the notes say what task to make.)
const TAIL: &str = "    </pous>\n  </types>\n  <instances>\n    <configurations/>\n  </instances>\n</project>\n";

/// A program of its own, `st` (one PROGRAM, as [pous] reads it), as a PLCopen XML project `name`; `doc`
/// what it is.
pub fn program(st: &str, name: &str, doc: &str) -> R<String> {
    let mut all = units(st)?;
    let p = all.first_mut().ok_or("no program in the Structured Text")?;
    p.doc = Some(doc.to_string());
    let mut xml = head(name) + "    <dataTypes/>\n    <pous>\n";
    for p in &all {
        xml += &pou_xml(p)?;
    }
    Ok(xml + TAIL)
}

/// The Structured Text export `st` of the diagram `name` (a cycle of `cycle` seconds) as a PLCopen
/// XML project, and the notes that go with it.
pub fn project(st: &str, name: &str, cycle: f64, about: &str) -> R<(String, String)> {
    let st = &arrays_inline(st);
    let mut all = pous(st)?;
    let k = all.iter().rposition(|p| p.kind == "functionBlock").unwrap();
    let functions = all.iter().filter(|p| p.kind == "function").count();
    let fb = all[k].name.clone();
    all[k].doc = Some(format!("{about}. Generated by fabelica. Call it once a cycle of {} s: a cyclic task of that period. Its parameters are inputs with their defaults. Error: this call failed, its outputs are not to be trusted, and the next call starts from the state before it.{} {} {}", crate::modelica::num(cycle), if st.contains("\n    NanSignal : BOOL;\n") { " NanSignal: a comparison or a conversion to an integer of this call had a NaN operand, a broken sensor's say: the comparison was false, the conversion 0, and the call went on (GALEC's NAN signal, as the exported C raises it)." } else { "" }, crate::st::NO_WARRANTY.replace("\n   ", " "), crate::st::FREE_TO_USE.replace("\n   ", " ")));
    let units: Vec<String> = all.iter().map(|p| p.name.clone()).collect();
    // (a PEA's: its frame is the program, its structures the MTP's nodes)
    let frame = all.iter().position(|p| p.kind == "program");
    let (prog, map, full, analog) = match frame {
        Some(f) => {
            all[f].doc = Some(format!("The frame of the PEA {name}: call it from a cyclic task of {} s. Its structures are the PEA's attributes, the nodes of its MTP: give them to the POL through the PLC's OPC UA server", crate::modelica::num(cycle)));
            let p = &all[f];
            let plant: Vec<[String; 3]> = p.vars.iter().flat_map(|(_, v)| v).filter(|v| !v.ty.starts_with("MTP_") && v.ty != fb).map(|v| [v.name.clone(), v.ty.clone(), "a plant's signal: map it to its channel".to_string()]).collect();
            (p.name.clone(), plant, String::new(), false)
        }
        None => {
            let (program, map, full) = example(&all[k], name, &units);
            let prog = program.name.clone();
            let analog = map.iter().any(|m| m[2].starts_with("analog"));
            all.push(program);
            (prog, map, full, analog)
        }
    };
    let types = structs(st);
    let mut xml = head(name);
    if types.is_empty() {
        xml += "    <dataTypes/>\n";
    } else {
        xml += "    <dataTypes>\n";
        for (n, fields) in &types {
            xml += &format!("      <dataType name=\"{}\">\n        <baseType>\n          <struct>\n", esc(n));
            for (f, t) in fields {
                xml += &format!("            <variable name=\"{}\">\n              <type>{}</type>\n            </variable>\n", esc(f), ty_xml(t)?);
            }
            xml += "          </struct>\n        </baseType>\n      </dataType>\n";
        }
        xml += "    </dataTypes>\n";
    }
    xml += "    <pous>\n";
    for p in &all {
        xml += &pou_xml(p)?;
    }
    xml += TAIL;
    // the notes: what the file holds, and what stays to do by hand
    let secs = crate::modelica::num(cycle);
    let width = map.iter().map(|m| m[0].len()).max().unwrap_or(0);
    let title = format!("{name}.xml: what stays to do by hand");
    let mut n = format!("{title}\n{}\n\n", "=".repeat(title.chars().count()));
    let calls = if functions == 0 { String::new() } else { format!("  - the {functions} functions it calls ({fb}_...);\n") };
    if frame.is_some() {
        n += &format!("{name}.xml holds, as PLCopen XML (TC6 2.01):\n  - the function block {about};\n{calls}  - the data types of its MTP blocks ({}), a structure each;\n  - the program {prog}, the PEA's frame: a structure of each block, which are the PEA's\n    attributes for the POL; it calls the block once a cycle with them and acknowledges what the\n    POL wrote as a pulse (a command, an Apply) once its cycle has taken it, the procedure chosen as\n    its service starts.\n\n", types.iter().map(|t| t.0.as_str()).collect::<Vec<_>>().join(", "));
    } else {
        n += &format!("{name}.xml holds, as PLCopen XML (TC6 2.01):\n  - the function block {about};\n{calls}  - the program {prog}, an example of the block's wiring: it reads the inputs, calls the\n    block once and writes the outputs.\n\n");
    }
    n += "1. Import it\n   In the PLC's development environment, import the file into the project (its import of\n   PLCopen XML, often in the Project menu) and take every object it offers.\n\n";
    n += &format!("2. The task\n   Make a cyclic task of {secs} s and add the program {prog} to it. No other period: the code\n   was made for this cycle, its timers and its models count on it. A different cycle: export again\n   with that cycle. (The file holds no task: a task belongs to the PLC's configuration.)\n\n");
    n += &format!("3. The channels\n   Map the program's variables to the PLC's inputs and outputs: in the device's I/O mapping, or\n   by an address in their declaration (AT %IW.., AT %QW..).\n");
    for m in &map {
        n += &format!("     {:width$}  {:5}  {}\n", m[0], m[1], m[2]);
    }
    n += "\n";
    if frame.is_some() {
        n += &format!("   The MTP's nodes: give the POL the program's structures through the PLC's OPC UA server,\n   read and written. The program carries the attribute that puts its variables into a symbol\n   configuration, read and written, where the IDE has one ({{attribute 'symbol' := 'readwrite'}}):\n   add a symbol configuration with OPC UA to the application. Then export the diagram's MTP for\n   it: File > Export MTP…, its endpoint the PLC's server, its node ids as the server names the\n   structures' fields, for example\n   |var|<PLC>.Application.{prog}.{{instance}}.{{attribute}} (fabelica --mo-export ... --to mtp --ids ...).\n\n");
    }
    if analog {
        n += &format!("4. The ranges\n   An analog value is a count, 0 at the start of its channel's range and {full} at its end.\n   Set in the program's declaration, as the channel has them:\n     <name>_lo, <name>_hi  the value at a count of 0 and at {full} (0.0 and 100.0 as exported;\n                           a level transmitter of 0 to 2 m: 0.0 and 2.0)\n     {full:<20}  the module's count at the end of its range (27648 as exported; its\n                           manual says)\n   (A name of the program that a signal of the block already has is numbered: {full}2.)\n   An input that comes from no channel, a set point from an operator station: give the call its\n   value itself in place of the scaled count.\n\n");
    }
    n += &format!("{}. Parameters, faults, restart\n   - The block's parameters are inputs with the diagram's values as their defaults. To change one\n     on the PLC, give it in the call.\n   - Error says that a call failed (an index out of range, a NaN in what the block keeps or gives):\n     the block's outputs are then not to be trusted. A NaN it only compares is none{}. Check an\n     analog input for one (x <> x) where a broken sensor may give it. The program holds its outputs meanwhile. Decide what the plant needs in that\n     case, a safe position for one.\n   - The block starts anew, its states at their start values, whenever its instance is initialized:\n     after a download and after a cold start.\n   - Before the fieldbus runs, and while a station is away, its inputs read 0: the program would\n     call the block with these. Call it only while the PLC says the station's data is valid.\n\n", if analog { 5 } else { 4 },
        // (the block's NanSignal, where it compares a Real)
        if st.contains("\n    NanSignal : BOOL;\n") { ": it sets\n     NanSignal instead (the comparison was FALSE, the call went on)" } else { "" });
    n += "Not in the file\n   The device configuration: the PLC, its fieldbus and its timing, the modules and their addresses.\n";
    n += &format!("\nNo warranty\n   {}\n", crate::st::NO_WARRANTY.split_once(": ").map_or(String::new(), |(_, t)| t[..1].to_uppercase() + &t[1..]));
    n += &format!("\nTerms\n   {}\n", crate::st::FREE_TO_USE.split_once(": ").map_or(String::new(), |(_, t)| t[..1].to_uppercase() + &t[1..]));
    Ok((xml, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A structure's members split at the commas outside its texts, a quote in one escaped.
    #[test]
    fn members_split_outside_their_texts() {
        assert_eq!(outside_texts("VAHLim := 1.9, VState0 := 'Off, then on', VState1 := 'It$'s on', V := 2"), ["VAHLim := 1.9", "VState0 := 'Off, then on'", "VState1 := 'It$'s on'", "V := 2"]);
        assert_eq!(ty_xml("STRING[255]").unwrap(), "<string length=\"255\"/>");
    }

    fn notes_of_odd(st: &str) -> String {
        project(st, "B", 1.0, "B").unwrap().1
    }

    /// A function, a function block with an array parameter and a comparison in its body: each a
    /// POU, the example program wired to the block's inputs and outputs, the XML's tags closed in
    /// their order, the notes with the task and the channels.
    #[test]
    fn structured_text_becomes_a_project() {
        let st = "(* about *)\n\nFUNCTION Ctl_gain : BOOL\nVAR_INPUT\n    u : LREAL;\nEND_VAR\nVAR_OUTPUT\n    y : LREAL;\nEND_VAR\ny := 2.0*u;\nCtl_gain := TRUE;\nEND_FUNCTION\n\nFUNCTION_BLOCK Ctl\nVAR_INPUT\n    PV : LREAL := 0.0;\n    START : BOOL := FALSE;\n    (* parameters *)\n    K : ARRAY[1..2, 1..2] OF LREAL := [1.0, 0.0, 0.0, 1.0];\nEND_VAR\nVAR_OUTPUT\n    Y : LREAL := 0.0;\n    ON2 : BOOL;\n    Error : BOOL;\nEND_VAR\nVAR\n    x : LREAL;\nEND_VAR\nVAR_TEMP\n    t : DINT;\nEND_VAR\nIF PV < 1.0 AND START THEN\n    Ctl_gain(u := PV, y => Y);\nEND_IF;\nEND_FUNCTION_BLOCK\n";
        let (xml, notes) = project(st, "Ctl", 0.05, "Ctl: a diagram's controllers and logic").unwrap();
        for want in [
            "<pou name=\"Ctl_gain\" pouType=\"function\">", "<returnType><BOOL/></returnType>", "<pou name=\"Ctl\" pouType=\"functionBlock\">", "<pou name=\"Ctl_Example\" pouType=\"program\">",
            "<variable name=\"K\">\n              <type><array><dimension lower=\"1\" upper=\"2\"/><dimension lower=\"1\" upper=\"2\"/><baseType><LREAL/></baseType></array></type>\n              <initialValue><arrayValue><value><simpleValue value=\"1.0\"/></value>",
            "IF PV &lt; 1.0 AND START THEN\n    Ctl_gain(u := PV, y =&gt; Y);", "<tempVars>", "<type><derived name=\"Ctl\"/></type>",
            "ctl2(PV := PV_lo + INT_TO_LREAL(PV_raw)/FullScale*(PV_hi - PV_lo),\n    START := START);", "    Y_raw := LREAL_TO_INT(MAX(0.0, MIN(FullScale, (ctl2.Y - Y_lo)/(Y_hi - Y_lo)*FullScale)));\n    ON2 := ctl2.ON2;\n",
            "<configurations/>", "<ST><xhtml xmlns=\"http://www.w3.org/1999/xhtml\">(* An example of Ctl's wiring:",
        ] {
            assert!(xml.contains(want), "{want:?} in\n{xml}");
        }
        // (no parameter and no Error in the example's wiring; its instance not the block's name in another case)
        assert!(!xml.contains("K_raw") && !xml.contains("Error_raw") && !xml.contains("Error := ctl") && !xml.contains("<variable name=\"ctl\">"), "{xml}");
        // (well formed: each tag closed in its order)
        let mut open: Vec<&str> = vec![];
        for tag in xml.split('<').skip(2).map(|t| &t[..t.find('>').unwrap()]) {
            let name = tag.split([' ', '/']).find(|s| !s.is_empty()).unwrap();
            if tag.starts_with('/') {
                assert_eq!(open.pop(), Some(name), "{xml}");
            } else if !tag.ends_with('/') {
                open.push(name);
            }
        }
        assert!(open.is_empty(), "{open:?}");
        for want in ["Make a cyclic task of 0.05 s and add the program Ctl_Example to it", "     PV_raw  INT    analog input, to Ctl.PV\n", "     START   BOOL   input, to Ctl.START\n", "     ON2     BOOL   output, from Ctl.ON2\n", "4. The ranges", "5. Parameters"] {
            assert!(notes.contains(want), "{want:?} in\n{notes}");
        }
        assert!(project("FUNCTION_BLOCK Ctl\nVAR\n", "Ctl", 0.05, "").is_err());
        assert_eq!(now().len(), 19);
        // (a block whose signals have the example's own names: the example's are numbered, whatever the case)
        let odd = "FUNCTION_BLOCK B\nVAR_INPUT\n    CTL : LREAL := 0.0;\n    fullscale : BOOL := FALSE;\n    ctl_raw : BOOL := FALSE;\nEND_VAR\nVAR_OUTPUT\n    Error : BOOL;\nEND_VAR\nEND_FUNCTION_BLOCK\n";
        let (xml, _) = project(odd, "B", 1.0, "B").unwrap();
        for want in ["<variable name=\"ctl2\">", "<variable name=\"FullScale2\">", "<variable name=\"CTL_raw2\">", "ctl2(CTL := CTL_lo + INT_TO_LREAL(CTL_raw2)/FullScale2*(CTL_hi - CTL_lo),\n    fullscale := fullscale,\n    ctl_raw := ctl_raw);"] {
            assert!(xml.contains(want), "{want:?} in\n{xml}");
        }
        assert!(notes_of_odd(odd).contains("FullScale2 at its end") && !notes_of_odd(odd).contains("functions it calls"));
        // (nor the block's own name, whatever its case: a diagram called ctl)
        let (xml, _) = project(&odd.replace("FUNCTION_BLOCK B\n", "FUNCTION_BLOCK Ctl\n").replace("    CTL : LREAL := 0.0;\n", ""), "Ctl", 1.0, "Ctl").unwrap();
        assert!(xml.contains("<variable name=\"ctl2\">\n              <type><derived name=\"Ctl\"/></type>"), "{xml}");
    }
}
