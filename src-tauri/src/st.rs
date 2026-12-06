//! IEC 61131-3 Structured Text from rumoca's GALEC algorithm code (eFMI): its block a
//! FUNCTION_BLOCK, called once a cycle of its period; its functions FUNCTIONs. The block's
//! Startup runs at its first call (without its parameters' defaults: those are its inputs'
//! initial values, so that what the PLC program sets stays), Recalibrate at every later one (its
//! dependent parameters follow a parameter set online), then DoStep. An error signal (an index out
//! of range, a number beyond DINT's range) sets its output Error and ends the call; a NaN in what it
//! keeps or gives sets Error at the call's end.
//!
//! The algorithm code comes as rumoca's template context, serialized (`algorithm_code`).

use serde_json::Value as V;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

type R<T> = Result<T, String>;

/// IEC 61131-3's keywords, its elementary types and the standard functions a name must not be
/// (compared case-insensitively, as ST does).
const RESERVED: &[&str] = &[
    "ACTION", "AND", "ANY", "ARRAY", "AT", "BY", "CASE", "CLASS", "CONFIGURATION", "CONSTANT", "CONTINUE", "DO", "ELSE", "ELSIF",
    "END_ACTION", "END_CASE", "END_CLASS", "END_CONFIGURATION", "END_FOR", "END_FUNCTION", "END_FUNCTION_BLOCK", "END_IF",
    "END_INTERFACE", "END_METHOD", "END_PROGRAM", "END_REPEAT", "END_RESOURCE", "END_STEP", "END_STRUCT", "END_TRANSITION",
    "END_TYPE", "END_VAR", "END_WHILE", "EN", "ENO", "EXIT", "EXTENDS", "F_EDGE", "FALSE", "FINAL", "FOR", "FROM", "FUNCTION",
    "FUNCTION_BLOCK", "IF", "IMPLEMENTS", "INITIAL_STEP", "INTERFACE", "INTERVAL", "METHOD", "MOD", "NON_RETAIN", "NOT", "NULL",
    "OF", "ON", "OR", "OVERLAP", "OVERRIDE", "PRIORITY", "PRIVATE", "PROGRAM", "PROTECTED", "PUBLIC", "R_EDGE", "READ_ONLY",
    "READ_WRITE", "REF", "REF_TO", "REPEAT", "RESOURCE", "RETAIN", "RETURN", "SINGLE", "STEP", "STRUCT", "SUPER", "TASK",
    "THEN", "THIS", "TO", "TRANSITION", "TRUE", "TYPE", "UNTIL", "USING", "VAR", "VAR_ACCESS", "VAR_CONFIG", "VAR_EXTERNAL",
    "VAR_GLOBAL", "VAR_IN_OUT", "VAR_INPUT", "VAR_OUTPUT", "VAR_TEMP", "WHILE", "WITH", "XOR", "BOOL", "BYTE", "WORD",
    "DWORD", "LWORD", "SINT", "INT", "DINT", "LINT", "USINT", "UINT", "UDINT", "ULINT", "REAL", "LREAL", "TIME", "DATE",
    "TOD", "DT", "STRING", "WSTRING", "CHAR", "WCHAR", "ABS", "SQRT", "LN", "LOG", "EXP", "EXPT", "SIN", "COS", "TAN", "ASIN",
    "ACOS", "ATAN", "MIN", "MAX", "LIMIT", "SEL", "MUX", "TRUNC", "MOVE",
    // (IEC 61131-3 IDEs' set and reset assignments, S= and R=: a name R or S is read as one)
    "R", "S",
    // (matiec's C names a function's parameter X `__X`, and gcc takes __PHI, __GIMPLE and __RTL as
    // keywords of its own: a parameter Phi would compile with clang, not with gcc)
    "PHI", "GIMPLE", "RTL",
    // (matiec's C names a block's variable X `X`, and <math.h> and <stdio.h> have these as macros)
    "NAN", "INFINITY", "HUGE_VAL", "HUGE_VALF", "HUGE_VALL", "FP_NAN", "FP_INFINITE", "FP_ZERO", "FP_NORMAL", "FP_SUBNORMAL",
    "MATH_ERRNO", "MATH_ERREXCEPT", "M_E", "M_LOG2E", "M_LOG10E", "M_LN2", "M_LN10", "M_PI", "M_PI_2", "M_PI_4", "M_1_PI", "M_2_PI",
    "M_2_SQRTPI", "M_SQRT2", "M_SQRT1_2", "EOF", "OVERFLOW", "UNDERFLOW", "DOMAIN", "SING", "TLOSS", "PLOSS", "HUGE", "MAXFLOAT",
    "X_TLOSS", "FP_ILOGB0", "FP_ILOGBNAN", "FP_SNAN", "FP_QNAN", "FP_SUPERNORMAL", "BUFSIZ", "FOPEN_MAX", "FILENAME_MAX", "TMP_MAX",
    "SEEK_SET", "SEEK_CUR", "SEEK_END", "L_tmpnam", "NULL",
];

/// The name of a GALEC declaration or reference (`ident` or `quoted`, with or without its span).
fn galec_name(n: &V) -> R<String> {
    let v = &n["value"];
    v.as_str().or_else(|| v[0].as_str()).map(str::to_string).ok_or_else(|| format!("a name without its text: {n}"))
}

/// One scope's names: each GALEC name a unique ST identifier.
/// Whether `name` is one ST reserves (a keyword, a type, a standard function …; case aside).
pub fn reserved(name: &str) -> bool {
    RESERVED.iter().any(|k| k.eq_ignore_ascii_case(name))
}

#[derive(Default, Clone)]
struct Names {
    used: HashSet<String>,
    map: HashMap<String, String>,
}

impl Names {
    fn with(taken: &[&str]) -> Self {
        let mut n = Names::default();
        n.used.extend(RESERVED.iter().map(|k| k.to_ascii_lowercase()));
        n.used.extend(taken.iter().map(|k| k.to_ascii_lowercase()));
        n
    }

    /// A free identifier like `want` (as `ident`): a keyword's or a taken one's (case aside)
    /// numbered on.
    fn fresh(&mut self, want: &str) -> String {
        let s = ident(want);
        let mut out = s.clone();
        let mut k = 1;
        while self.used.contains(&out.to_ascii_lowercase()) {
            k += 1;
            out = format!("{s}{k}");
        }
        self.used.insert(out.to_ascii_lowercase());
        out
    }

    fn add(&mut self, galec: &str) -> String {
        if let Some(n) = self.map.get(galec) {
            return n.clone();
        }
        let n = self.fresh(galec);
        self.map.insert(galec.to_string(), n.clone());
        n
    }

    fn get(&self, galec: &str) -> R<String> {
        self.map.get(galec).cloned().ok_or_else(|| format!("`{galec}` is used but not declared"))
    }
}

/// `want` as an ST identifier: letters, digits and single underscores, not a digit first.
fn ident(want: &str) -> String {
    let mut s = String::new();
    for c in want.chars() {
        let c = if c.is_ascii_alphanumeric() { c } else { '_' };
        if !(c == '_' && (s.is_empty() || s.ends_with('_'))) {
            s.push(c);
        }
    }
    let mut s = s.trim_end_matches('_').to_string();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, 'v');
    }
    s
}

fn scalar_type(kind: &str) -> R<&'static str> {
    match kind {
        "real" => Ok("LREAL"),
        "integer" => Ok("DINT"),
        "boolean" => Ok("BOOL"),
        k => Err(format!("a value of type {k}")),
    }
}

/// A declaration's ST type: its scalar's, an ARRAY of its fixed extents.
fn decl_type(decl: &V) -> R<String> {
    if decl["ty"]["kind"] != "primitive" {
        return Err(format!("a declaration of kind {}: records are not exported", decl["ty"]["kind"]));
    }
    let t = scalar_type(decl["ty"]["value"]["kind"].as_str().unwrap_or(""))?;
    let dims = decl["dimensions"].as_array().cloned().unwrap_or_default();
    if dims.is_empty() {
        return Ok(t.to_string());
    }
    let mut ext = vec![];
    for d in dims {
        match (d["kind"].as_str(), d["value"]["kind"].as_str(), d["value"]["value"].as_i64()) {
            (Some("expr"), Some("integer"), Some(n)) => ext.push(format!("1..{n}")),
            _ => return Err(format!("an array of a size not fixed in its code: {d}")),
        }
    }
    Ok(format!("ARRAY[{}] OF {t}", ext.join(", ")))
}

/// A type by its scalar and extents (a hoisted value's).
fn value_type(e: &V) -> R<String> {
    let t = scalar_type(e["scalar"]["kind"].as_str().unwrap_or(""))?;
    let ext: Vec<i64> = e["extents"].as_array().map(|a| a.iter().filter_map(V::as_i64).collect()).unwrap_or_default();
    Ok(if ext.is_empty() { t.to_string() } else { format!("ARRAY[{}] OF {t}", ext.iter().map(|n| format!("1..{n}")).collect::<Vec<_>>().join(", ")) })
}

/// A real literal as ST writes one: always with its point (`1.0`, `1.0E-6`).
pub(crate) fn real(v: f64) -> R<String> {
    if !v.is_finite() {
        return Err(format!("the value {v}"));
    }
    let s = format!("{v:?}");
    let (m, e) = s.split_once('e').map_or((s.as_str(), None), |(m, e)| (m, Some(e)));
    let m = if m.contains('.') { m.to_string() } else { format!("{m}.0") };
    Ok(match e {
        Some(e) => format!("{m}E{e}"),
        None => m,
    })
}

/// A real literal in an expression: beyond REAL's range (1e±37) a number within it times a power of
/// two, `(1.0 * EXPT(LREAL#2.0, -1022))` for LREAL's least normal number, exact: matiec checks an
/// LREAL literal against REAL's range (the standard does not), and works a product of numbers out
/// from 15 digits again; EXPT it leaves to the run. A declaration's start takes no call.
fn real_expr(v: f64) -> R<String> {
    if v == 0.0 || !v.is_finite() || (1e-37..=1e37).contains(&v.abs()) {
        return real(v);
    }
    // (its number scaled in two halves: 2^1074, a subnormal's, is no f64)
    let e = (v.abs().log2().floor() as i32).clamp(-1074, 1023);
    Ok(format!("({} * EXPT(LREAL#2.0, {e}))", real(v * 2f64.powi(-e / 2) * 2f64.powi(-e - -e / 2))?))
}

fn is_literal(e: &V) -> bool {
    match e["kind"].as_str() {
        Some("bool" | "integer" | "real") => true,
        Some("array") => e["value"].as_array().is_some_and(|a| a.iter().all(is_literal)),
        _ => false,
    }
}

/// A literal's text: an array's as an initial value (`[1.0, 2.0]`; a matrix's flat, its last
/// index fastest, as ST initializes one).
fn literal(e: &V, to_real: bool) -> R<String> {
    match e["kind"].as_str() {
        Some("bool") => Ok(if e["value"].as_bool() == Some(true) { "TRUE" } else { "FALSE" }.into()),
        Some("integer") => {
            let n = e["value"].as_i64().ok_or("an integer without its value")?;
            if to_real { real(n as f64) } else { Ok(n.to_string()) }
        }
        Some("real") => real(e["value"].as_f64().ok_or("a real without its value")?),
        Some("array") => {
            let mut a = vec![];
            for x in e["value"].as_array().unwrap() {
                let t = literal(x, to_real)?;
                a.push(if x["kind"] == "array" { t[1..t.len() - 1].to_string() } else { t });
            }
            Ok(format!("[{}]", a.join(", ")))
        }
        k => Err(format!("a literal of kind {k:?}")),
    }
}

/// A function of the code: its ST name, inputs, outputs (each its GALEC name), error signals,
/// whether it compares a Real (itself or by a call: its output NanSignal).
struct Func {
    st: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    signals: bool,
    nan: bool,
    names: Names,
}

/// What prints a scope (the block's methods, or a function): its names, the temporaries it
/// declares, the helpers it calls.
struct Printer<'a> {
    names: Names,
    funcs: &'a HashMap<String, Func>,
    helpers: &'a mut BTreeMap<&'static str, String>,
    prefix: &'a str,
    temps: Vec<(String, String)>,
    /// whether the scope has its Error (the block; a function of error signals)
    error: bool,
    /// the temporary a function's result goes to where only its outputs are wanted (IEC 61131-3
    /// calls a function inside an expression only)
    called: Option<String>,
    /// whether the scope has its NanSignal, GALEC's NAN signal: a Real comparison had a NaN operand
    nan: bool,
}

/// A helper's start: x's nearest whole number in $F (LINT: no overflow below 2^52, where every
/// LREAL is whole; a NaN to the ELSE).
const WHOLE: &str = "IF ABS(x) < 4.5E15 THEN\n    $F := LINT_TO_LREAL(LREAL_TO_LINT(x));\n    ";

fn indent(depth: usize) -> String {
    "    ".repeat(depth)
}

impl Printer<'_> {
    fn temp(&mut self, hint: &str, ty: String) -> String {
        let n = self.names.fresh(hint);
        self.temps.push((n.clone(), ty));
        n
    }

    fn reference(&mut self, r: &V, pre: &mut Vec<String>, depth: usize) -> R<String> {
        let part = match r["kind"].as_str() {
            Some("local") => &r["value"],
            Some("state") => {
                let parts = r["value"].as_array().ok_or("a reference without its parts")?;
                if parts.len() != 1 {
                    return Err("a reference into a record: records are not exported".into());
                }
                &parts[0]
            }
            k => return Err(format!("a reference of kind {k:?}")),
        };
        let mut s = self.names.get(&galec_name(&part["name"])?)?;
        if let Some(subs) = part["subscripts"].as_array().filter(|a| !a.is_empty()) {
            let subs = subs.iter().map(|e| self.expr(e, pre, depth)).collect::<R<Vec<_>>>()?;
            s += &format!("[{}]", subs.join(", "));
        }
        Ok(s)
    }

    /// An expression as a Real where one is wanted (an Integer converted).
    fn as_real(&mut self, e: &V, pre: &mut Vec<String>, depth: usize) -> R<String> {
        // (an Integer's literal as a Real's: 0.0, not DINT_TO_LREAL(0))
        if e["kind"] == "integer" {
            return literal(e, true).map(|s| if s.starts_with('-') { format!("({s})") } else { s });
        }
        let s = self.expr(e, pre, depth)?;
        Ok(if e["scalar"]["kind"] == "integer" { format!("DINT_TO_LREAL({s})") } else { s })
    }

    /// An expression; what ST has no expression for (a conditional, an array's literal) is
    /// worked out before it, in `pre`, into a temporary.
    fn expr(&mut self, e: &V, pre: &mut Vec<String>, depth: usize) -> R<String> {
        let v = &e["value"];
        match e["kind"].as_str() {
            Some("bool" | "integer" | "real") => {
                let s = if e["kind"] == "real" { real_expr(v.as_f64().ok_or("a real without its value")?)? } else { literal(e, false)? };
                Ok(if s.starts_with('-') { format!("({s})") } else { s })
            }
            Some("ref") => self.reference(v, pre, depth),
            Some("paren") => Ok(format!("({})", self.expr(v, pre, depth)?)),
            Some("neg") => Ok(format!("(-{})", self.reference(v, pre, depth)?)),
            Some("not") => Ok(format!("NOT ({})", self.expr(v, pre, depth)?)),
            Some("size") => {
                let dim = v["dimension"]["value"].as_i64().ok_or("size() of a dimension not fixed")? as usize;
                v["array"]["extents"].get(dim - 1).and_then(V::as_i64).map(|n| n.to_string()).ok_or_else(|| format!("size() of an array of no fixed size: {e}"))
            }
            Some("binary") => {
                let op = v["op"]["kind"].as_str().unwrap_or("");
                let (l, r) = (&v["lhs"], &v["rhs"]);
                // (a Real to an Integer power, real(n) or n: its exponent a DINT, as EXPT of a
                // negative base and an LREAL exponent is undefined on many runtimes)
                if op == "pow" && e["scalar"]["kind"] == "real" {
                    let n = &r["value"]["arguments"][0];
                    let int = if r["kind"] == "call" && galec_name(&r["value"]["function"]).is_ok_and(|f| f == "real") && n["scalar"]["kind"] == "integer" { Some(n) } else { Some(r).filter(|r| r["scalar"]["kind"] == "integer") };
                    if let Some(n) = int {
                        return Ok(format!("EXPT({}, {})", self.as_real(l, pre, depth)?, self.expr(n, pre, depth)?));
                    }
                }
                let mixed = l["scalar"]["kind"] != r["scalar"]["kind"] && (l["scalar"]["kind"] == "real" || r["scalar"]["kind"] == "real");
                let (a, b) = if e["scalar"]["kind"] == "real" || mixed {
                    (self.as_real(l, pre, depth)?, self.as_real(r, pre, depth)?)
                } else {
                    (self.expr(l, pre, depth)?, self.expr(r, pre, depth)?)
                };
                // (a Real compared: a NaN operand raises the NAN signal, as GALEC has it; one
                // worked out, through a temporary, so that it is worked out once)
                let mut terms = vec![];
                let (a, b) = if self.nan && real_comparison(e) {
                    let ind = indent(depth);
                    let mut once = |x: &V, s: String, pre: &mut Vec<String>| {
                        if x["scalar"]["kind"] != "real" || matches!(x["kind"].as_str(), Some("real" | "integer")) || { let n = s.trim_matches(|c| c == '(' || c == ')'); n.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') && n.parse::<f64>().is_ok() } {
                            return s;
                        }
                        let plain = s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || "_[], +-".contains(c));
                        let s = if plain { s } else {
                            let t = self.temp("cmp", "LREAL".into());
                            pre.push(format!("{ind}{t} := {s};\n"));
                            t
                        };
                        terms.push(format!("({s} <> {s})"));
                        s
                    };
                    let a = once(l, a, pre);
                    let b = once(r, b, pre);
                    if !terms.is_empty() {
                        pre.push(format!("{ind}NanSignal := NanSignal OR {};\n", terms.join(" OR ")));
                    }
                    (a, b)
                } else {
                    (a, b)
                };
                let o = match op {
                    "pow" => return Ok(format!("EXPT({a}, {b})")),
                    "mul" => "*",
                    "div" => "/",
                    "add" => "+",
                    "sub" => "-",
                    "lt" => "<",
                    "gt" => ">",
                    "le" => "<=",
                    "ge" => ">=",
                    "eq" => "=",
                    "ne" => "<>",
                    "and" => "AND",
                    "or" => "OR",
                    o => return Err(format!("the operator {o}")),
                };
                // (a NaN unequal to anything, but GALEC's comparison with one is false, `<>` too)
                if op == "ne" && !terms.is_empty() {
                    return Ok(format!("(({a} <> {b}) AND NOT ({}))", terms.join(" OR ")));
                }
                Ok(format!("({a} {o} {b})"))
            }
            Some("call") => self.builtin(v, pre, depth),
            // (an IF of two ways folded, `fold`'s: both worked out, one taken)
            Some("sel") => {
                let c = self.expr(&v["cond"], pre, depth)?;
                let real = e["scalar"]["kind"] == "real";
                let (a, b) = if real { (self.as_real(&v["else"], pre, depth)?, self.as_real(&v["then"], pre, depth)?) } else { (self.expr(&v["else"], pre, depth)?, self.expr(&v["then"], pre, depth)?) };
                Ok(format!("SEL({c}, {a}, {b})"))
            }
            Some("if") => {
                let branches: Vec<(V, V)> = v["branches"].as_array().ok_or("a conditional without branches")?.iter().map(|b| (b[0].clone(), b[1].clone())).collect();
                self.select(e, &branches, &v["else_value"], pre, depth)
            }
            Some("bounded_selection") => {
                let g = &v["galec"];
                let branches: Vec<(V, V)> = g["branches"].as_array().ok_or("a selection without branches")?.iter().map(|b| (b[0].clone(), b[1].clone())).collect();
                self.select(e, &branches, &g["else_value"], pre, depth)
            }
            Some("array") => {
                let t = self.temp("arr", value_type(e)?);
                self.fill(&t, e, pre, depth)?;
                Ok(t)
            }
            k => Err(format!("an expression of kind {k:?}")),
        }
    }

    /// A conditional's value into a temporary, by IF … ELSIF … ELSE.
    fn select(&mut self, e: &V, branches: &[(V, V)], other: &V, pre: &mut Vec<String>, depth: usize) -> R<String> {
        let t = self.temp("sel", value_type(e)?);
        let real = e["scalar"]["kind"] == "real";
        let mut text = String::new();
        let mut closes = 0;
        for (k, (c, x)) in branches.iter().enumerate() {
            let mut cpre = vec![];
            let cond = self.expr(c, &mut cpre, depth + closes)?;
            // (a later condition worked out first: in the ELSE, a nested IF)
            if k > 0 && !cpre.is_empty() {
                text += &format!("{}ELSE\n", indent(depth + closes));
                closes += 1;
            }
            text += &cpre.concat();
            text += &format!("{}{} {cond} THEN\n", indent(depth + closes), if k == 0 || !cpre.is_empty() { "IF" } else { "ELSIF" });
            let mut bpre = vec![];
            let val = if real { self.as_real(x, &mut bpre, depth + closes + 1)? } else { self.expr(x, &mut bpre, depth + closes + 1)? };
            text += &bpre.concat();
            text += &format!("{}{t} := {val};\n", indent(depth + closes + 1));
        }
        let mut opre = vec![];
        let val = if real { self.as_real(other, &mut opre, depth + closes + 1)? } else { self.expr(other, &mut opre, depth + closes + 1)? };
        text += &format!("{}ELSE\n", indent(depth + closes));
        text += &opre.concat();
        text += &format!("{}{t} := {val};\n", indent(depth + closes + 1));
        for k in (0..=closes).rev() {
            text += &format!("{}END_IF;\n", indent(depth + k));
        }
        pre.push(text);
        Ok(t)
    }

    /// An array's literal into `target`, element by element.
    fn fill(&mut self, target: &str, e: &V, pre: &mut Vec<String>, depth: usize) -> R<()> {
        self.fill_at(target, "", e, e["scalar"]["kind"] == "real", pre, depth)
    }

    /// An array literal's elements, each by all its subscripts (`at`: the outer ones; a row's
    /// elements one by one, as ST assigns no part of an array).
    fn fill_at(&mut self, target: &str, at: &str, e: &V, real: bool, pre: &mut Vec<String>, depth: usize) -> R<()> {
        let items = e["value"].as_array().ok_or("an array without its elements")?;
        for (k, x) in items.iter().enumerate() {
            let at = format!("{at}{}{}", if at.is_empty() { "" } else { ", " }, k + 1);
            if x["kind"] == "array" {
                self.fill_at(target, &at, x, real, pre, depth)?;
            } else {
                let v = if real { self.as_real(x, pre, depth)? } else { self.expr(x, pre, depth)? };
                pre.push(format!("{}{target}[{at}] := {v};\n", indent(depth)));
            }
        }
        Ok(())
    }

    fn helper(&mut self, name: &'static str, text: impl FnOnce(&str) -> String) -> String {
        let st = format!("{}_{name}", self.prefix);
        if !self.helpers.contains_key(name) {
            self.helpers.insert(name, text(&st));
        }
        st
    }

    /// A GALEC builtin's call.
    fn builtin(&mut self, call: &V, pre: &mut Vec<String>, depth: usize) -> R<String> {
        let f = galec_name(&call["function"])?;
        let args = call["arguments"].as_array().cloned().unwrap_or_default();
        if self.funcs.contains_key(&f) {
            return Err(format!("the function {f} called inside an expression"));
        }
        let mut a = vec![];
        for x in &args {
            a.push(if matches!(f.as_str(), "real" | "imin" | "imax") { self.expr(x, pre, depth)? } else { self.as_real(x, pre, depth)? });
        }
        let one = |name: &str, a: &[String]| format!("{name}({})", a.join(", "));
        let unary = |body: &str| { let body = body.to_string(); move |st: &str| format!("FUNCTION {st} : LREAL\nVAR_INPUT\n    x : LREAL;\nEND_VAR\n{}\nEND_FUNCTION\n", body.replace("$F", st)) };
        Ok(match (f.as_str(), a.len()) {
            ("real", 1) if args[0]["kind"] == "integer" => literal(&args[0], true)?,
            ("real", 1) => format!("DINT_TO_LREAL({})", a[0]),
            // (a NaN: 0 and the NAN signal, as the C has it; a value out of DINT's range: the error
            // signal, where the scope has one, the C's OVERFLOW having no output here)
            ("integer", 1) if self.error => {
                let x = self.temp("r", "LREAL".into());
                let ind = indent(depth);
                let nan = if self.nan { format!("{ind}IF {x} <> {x} THEN\n{ind}    NanSignal := TRUE;\n{ind}    {x} := 0.0;\n{ind}END_IF;\n") } else { String::new() };
                pre.push(format!("{ind}{x} := {};\n{nan}{ind}IF NOT ({x} > -2147483649.0 AND {x} < 2147483648.0) THEN\n{ind}    Error := TRUE;\n{ind}    RETURN;\n{ind}END_IF;\n", a[0]));
                format!("TRUNC({x})")
            }
            ("integer", 1) => format!("TRUNC({})", a[0]),
            ("min" | "imin", 2) => one("MIN", &a),
            ("max" | "imax", 2) => one("MAX", &a),
            ("absolute", 1) => one("ABS", &a),
            ("sqrt", 1) => one("SQRT", &a),
            ("exp", 1) => one("EXP", &a),
            ("ln", 1) => one("LN", &a),
            ("lg", 1) => one("LOG", &a),
            ("sin" | "cos" | "tan" | "asin" | "acos" | "atan", 1) => one(&f.to_ascii_uppercase(), &a),
            ("pi", 0) => "3.141592653589793".into(),
            ("euler", 0) => "2.718281828459045".into(),
            ("isNaN", 1) => format!("({0} <> {0})", a[0]),
            // (a whole number rounded again: itself, also a NaN or beyond 2^52)
            ("roundDown" | "roundUp", 1) if args[0]["kind"] == "call" && galec_name(&args[0]["value"]["function"]).is_ok_and(|g| g == "roundDown" || g == "roundUp") => a[0].clone(),
            ("roundDown", 1) => {
                let h = self.helper("floor", unary(&format!("{WHOLE}IF $F > x THEN\n        $F := $F - 1.0;\n    END_IF;\nELSE\n    $F := x;\nEND_IF;")));
                one(&h, &a)
            }
            ("roundUp", 1) => {
                let h = self.helper("ceil", unary(&format!("{WHOLE}IF $F < x THEN\n        $F := $F + 1.0;\n    END_IF;\nELSE\n    $F := x;\nEND_IF;")));
                one(&h, &a)
            }
            ("sign", 1) => {
                let h = self.helper("sign", unary("IF x > 0.0 THEN\n    $F := 1.0;\nELSIF x < 0.0 THEN\n    $F := -1.0;\nELSE\n    $F := 0.0;\nEND_IF;"));
                one(&h, &a)
            }
            ("fractional", 1) => {
                let h = self.helper("fractional", unary(&format!("{WHOLE}IF x >= 0.0 AND $F > x THEN\n        $F := $F - 1.0;\n    ELSIF x < 0.0 AND $F < x THEN\n        $F := $F + 1.0;\n    END_IF;\n    $F := x - $F;\nELSE\n    $F := x - x;\nEND_IF;")));
                one(&h, &a)
            }
            (f, n) => return Err(format!("the builtin {f} with {n} arguments has no Structured Text here")),
        })
    }

    /// A statement list at `depth`, in a scope whose error signal is `error` (none: Error is not
    /// set there).
    fn stmts(&mut self, list: &V, depth: usize) -> R<String> {
        let mut out = String::new();
        for w in list.as_array().into_iter().flatten() {
            out += &self.stmt(&w["node"], depth)?;
        }
        Ok(out)
    }

    fn stmt(&mut self, s: &V, depth: usize) -> R<String> {
        let v = &s["value"];
        let ind = indent(depth);
        let mut pre = vec![];
        let text = match s["kind"].as_str() {
            Some("assignment") => {
                let target = self.reference(&v["target"], &mut pre, depth)?;
                let x = &v["value"];
                // (an array's literal element by element; one that reads its target, as a swap
                // `y := {y[2], y[1]}`, into a temporary first)
                if x["kind"] == "array" && var_of(&v["target"]).is_some_and(|(k, _)| names(x, &k)) {
                    let t = self.temp("arr", value_type(x)?);
                    self.fill(&t, x, &mut pre, depth)?;
                    format!("{ind}{target} := {t};\n")
                } else if x["kind"] == "array" {
                    self.fill(&target, x, &mut pre, depth)?;
                    String::new()
                } else {
                    let val = if v["target"]["scalar"]["kind"] == "real" { self.as_real(x, &mut pre, depth)? } else { self.expr(x, &mut pre, depth)? };
                    format!("{ind}{target} := {val};\n")
                }
            }
            Some("multi_assignment" | "call") => {
                let call = if s["kind"] == "call" { v } else { &v["call"] };
                let f = galec_name(&call["function"])?;
                let funcs = self.funcs;
                let Func { st, inputs, outputs, signals, nan, names } = funcs.get(&f).ok_or_else(|| format!("the builtin {f} with more than one result has no Structured Text here"))?;
                let args = call["arguments"].as_array().cloned().unwrap_or_default();
                let targets = if s["kind"] == "call" { vec![] } else { v["targets"].as_array().cloned().unwrap_or_default() };
                if args.len() != inputs.len() || targets.len() > outputs.len() {
                    return Err(format!("a call of {f} with {} arguments and {} results", args.len(), targets.len()));
                }
                let mut binds = vec![];
                for (x, p) in args.iter().zip(inputs) {
                    let val = self.expr(x, &mut pre, depth)?;
                    binds.push(format!("{} := {val}", names.get(p)?));
                }
                // (a result into a variable the call is given by reference, an array: through a
                // temporary, so that no runtime writes it while the function still reads it)
                let mut after = String::new();
                for (t, p) in targets.iter().zip(outputs) {
                    let r = self.reference(t, &mut pre, depth)?;
                    if var_of(t).is_some_and(|(k, _)| args.iter().any(|x| x["extents"].as_array().is_some_and(|e| !e.is_empty()) && self::names(x, &k))) {
                        let tmp = self.temp("result", value_type(t)?);
                        binds.push(format!("{} => {tmp}", names.get(p)?));
                        after += &format!("{ind}{r} := {tmp};\n");
                    } else {
                        binds.push(format!("{} => {r}", names.get(p)?));
                    }
                }
                let c = match self.called.clone() {
                    Some(c) => c,
                    None => {
                        let c = self.temp("called", "BOOL".into());
                        self.called = Some(c.clone());
                        c
                    }
                };
                // (its NAN signal the caller's too, also where it failed)
                let mut nan_line = String::new();
                if *nan {
                    let t = self.temp("nan_signal", "BOOL".into());
                    binds.push(format!("NanSignal => {t}"));
                    nan_line = format!("{ind}NanSignal := NanSignal OR {t};\n");
                }
                if *signals {
                    let failed = self.temp("failed", "BOOL".into());
                    binds.push(format!("Error => {failed}"));
                    format!("{ind}{c} := {st}({});\n{nan_line}{ind}IF {failed} THEN\n{ind}    Error := TRUE;\n{ind}    RETURN;\n{ind}END_IF;\n{after}", binds.join(", "))
                } else {
                    format!("{ind}{c} := {st}({});\n{nan_line}{after}", binds.join(", "))
                }
            }
            // (an IF TRUE alone: its body)
            Some("if") if v["else_body"].is_null() && v["branches"].as_array().is_some_and(|b| b.len() == 1 && b[0]["condition"]["kind"] == "expression" && b[0]["condition"]["value"]["kind"] == "bool" && b[0]["condition"]["value"]["value"] == true) => {
                self.stmts(&v["branches"][0]["body"], depth)?
            }
            Some("if") => {
                let mut text = String::new();
                let mut closes = 0;
                for (k, b) in v["branches"].as_array().into_iter().flatten().enumerate() {
                    if b["condition"]["kind"] != "expression" {
                        return Err(format!("a condition of kind {}", b["condition"]["kind"]));
                    }
                    let mut cpre = vec![];
                    let d = depth + closes;
                    let cond = self.expr(&b["condition"]["value"], &mut cpre, d)?;
                    if k > 0 && !cpre.is_empty() {
                        text += &format!("{}ELSE\n", indent(d));
                        closes += 1;
                    }
                    let d = depth + closes;
                    text += &cpre.concat();
                    let kw = if k == 0 || !cpre.is_empty() { "IF" } else { "ELSIF" };
                    text += &format!("{}{kw} {cond} THEN\n", indent(d));
                    // (a branch without a statement: the empty one, as ST asks for one)
                    let body = self.stmts(&b["body"], d + 1)?;
                    text += &if body.is_empty() { format!("{};\n", indent(d + 1)) } else { body };
                }
                if v["else_body"].as_array().is_some_and(|b| !b.is_empty()) {
                    text += &format!("{}ELSE\n", indent(depth + closes));
                    text += &self.stmts(&v["else_body"], depth + closes + 1)?;
                }
                for k in (0..=closes).rev() {
                    text += &format!("{}END_IF;\n", indent(depth + k));
                }
                text
            }
            Some("for") => {
                // (its iterator a name of its own, for its body: never an input's or a state's of
                // that name, nor another loop's)
                let a = self.expr(&v["start"], &mut pre, depth)?;
                let b = self.expr(&v["stop"], &mut pre, depth)?;
                let by = if v["step"].is_null() { String::new() } else { format!(" BY {}", self.expr(&v["step"], &mut pre, depth)?) };
                let g = if v["iterator"].is_null() { None } else { Some(galec_name(&v["iterator"])?) };
                let it = self.temp(g.as_deref().unwrap_or("i"), "DINT".into());
                let was = g.as_ref().map(|g| (g.clone(), self.names.map.insert(g.clone(), it.clone())));
                let body = self.stmts(&v["body"], depth + 1);
                if let Some((g, was)) = was {
                    match was {
                        Some(w) => self.names.map.insert(g, w),
                        None => self.names.map.remove(&g),
                    };
                }
                format!("{ind}FOR {it} := {a} TO {b}{by} DO\n{}{ind}END_FOR;\n", body?)
            }
            Some("signal") => {
                format!("{ind}Error := TRUE;\n{ind}RETURN;\n")
            }
            k => return Err(format!("a statement of kind {k:?}")),
        };
        Ok(pre.concat() + &text)
    }
}

/// A function block's taking back of a failed call: its state kept at each call (`keep`), put back
/// at the next after a failure (`restore`), a NaN in its Reals a failure (`nan`).
#[derive(Default)]
struct Rollback {
    keep: String,
    restore_lines: String,
    restore: String,
    nan_terms: Vec<String>,
    nan: String,
}

impl Rollback {
    fn finish(&mut self) {
        if !self.restore_lines.is_empty() {
            self.restore = format!("(* the last call failed: back to the state before it *)\nIF Error THEN\n{}END_IF;\n", self.restore_lines);
        }
        for chunk in self.nan_terms.chunks(8) {
            self.nan += &format!("IF {} THEN\n    Error := TRUE;\nEND_IF;\n", chunk.join(" OR "));
        }
    }
}

/// What a call of the block reads of it before writing it (GALEC names): Startup the first time,
/// Recalibrate after it, then DoStep. And what it writes whole on every way through.
fn carried(startup: &[V], recal: &[V], step: &[V]) -> (HashSet<String>, HashSet<String>) {
    let mut read = HashSet::new();
    let (mut a, mut b) = (HashSet::new(), HashSet::new());
    let dead = (walk(startup, &mut a, &mut read), walk(recal, &mut b, &mut read));
    let mut written = match dead {
        (true, true) => return (read, HashSet::new()),
        (true, false) => b,
        (false, true) => a,
        (false, false) => a.intersection(&b).cloned().collect(),
    };
    walk(step, &mut written, &mut read);
    // (a method's locals start anew at each call)
    read.retain(|n| !n.starts_with("l:"));
    (read, written)
}

/// The block's variables named in `e` (an expression, a subscript) not in `written`, into `read`;
/// a method's locals too, as `l:` and their name.
fn reads(e: &V, written: &HashSet<String>, read: &mut HashSet<String>) {
    match e {
        V::Object(o) => {
            let n = match o.get("kind").and_then(V::as_str) {
                Some("state") => o.get("value").and_then(|p| p.get(0)).and_then(|p| galec_name(&p["name"]).ok()),
                Some("local") => o.get("value").and_then(|p| galec_name(&p["name"]).ok()).map(|n| format!("l:{n}")),
                _ => None,
            };
            if let Some(n) = n.filter(|n| !written.contains(n)) {
                read.insert(n);
            }
            o.values().for_each(|v| reads(v, written, read));
        }
        V::Array(a) => a.iter().for_each(|v| reads(v, written, read)),
        _ => {}
    }
}

/// Through a statement list: what it reads of the block before writing it into `read`, what it
/// writes whole on every way on into `written`. True where every way ends in an error signal.
fn walk(list: &[V], written: &mut HashSet<String>, read: &mut HashSet<String>) -> bool {
    // (a whole variable written; an element's subscripts read, the variable not written whole; a
    // local's subscripts read too)
    let write = |t: &V, written: &mut HashSet<String>, read: &mut HashSet<String>| {
        if t["kind"] == "state" {
            let part = &t["value"][0];
            reads(&part["subscripts"], written, read);
            if part["subscripts"].as_array().is_none_or(Vec::is_empty) {
                written.extend(galec_name(&part["name"]).ok());
            }
        } else {
            reads(&t["value"]["subscripts"], written, read);
        }
    };
    for w in list {
        let (s, v) = (&w["node"], &w["node"]["value"]);
        match s["kind"].as_str() {
            Some("assignment") => {
                reads(&v["value"], written, read);
                write(&v["target"], written, read);
            }
            Some("multi_assignment" | "call") => {
                reads(&if s["kind"] == "call" { v } else { &v["call"] }["arguments"], written, read);
                for t in v["targets"].as_array().into_iter().flatten() {
                    write(t, written, read);
                }
            }
            Some("if") => {
                let mut ways = vec![];
                let mut always = false;
                for b in v["branches"].as_array().into_iter().flatten() {
                    reads(&b["condition"], written, read);
                    let mut w = written.clone();
                    if !walk(b["body"].as_array().map_or(&[], Vec::as_slice), &mut w, read) {
                        ways.push(w);
                    }
                    // (a condition TRUE: no way past it)
                    if b["condition"]["value"]["kind"] == "bool" && b["condition"]["value"]["value"] == true {
                        always = true;
                        break;
                    }
                }
                if !always {
                    let mut w = written.clone();
                    if !walk(v["else_body"].as_array().map_or(&[], Vec::as_slice), &mut w, read) {
                        ways.push(w);
                    }
                }
                let Some(first) = ways.pop() else { return true };
                *written = ways.iter().fold(first, |a, w| a.intersection(w).cloned().collect());
            }
            Some("for") => {
                for x in [&v["start"], &v["stop"], &v["step"]] {
                    reads(x, written, read);
                }
                walk(v["body"].as_array().map_or(&[], Vec::as_slice), &mut written.clone(), read);
            }
            Some("signal") => return true,
            _ => {}
        }
    }
    false
}

/// Whether `e` may fail: an Integer converted from a Real (a NaN, beyond DINT's range).
fn can_fail(e: &V) -> bool {
    match e {
        V::Object(o) => (o.get("kind").and_then(V::as_str) == Some("call") && o.get("value").is_some_and(|c| galec_name(&c["function"]).is_ok_and(|f| f == "integer"))) || o.values().any(can_fail),
        V::Array(a) => a.iter().any(can_fail),
        _ => false,
    }
}

/// Whether `e` does more than give its value: it may fail ([`can_fail`]), or it compares a Real,
/// which raises GALEC's NAN signal on a NaN (the ST's NanSignal): not dropped, nor worked out
/// where it would not have been.
fn effects(e: &V) -> bool {
    can_fail(e) || compares(e, &HashSet::new())
}

/// Whether `e` (statements, an expression) may set Error: a signal, an Integer of a Real, a call of
/// a function of error signals.
fn may_fail(e: &V, funcs: &HashMap<String, Func>) -> bool {
    match e {
        V::Object(o) => {
            let kind = o.get("kind").and_then(V::as_str);
            let call = match kind {
                Some("signal") => return true,
                Some("call") => &o["value"],
                Some("multi_assignment") => &o["value"]["call"],
                _ => &V::Null,
            };
            galec_name(&call["function"]).is_ok_and(|f| f == "integer" || funcs.get(&f).is_some_and(|f| f.signals)) || o.values().any(|v| may_fail(v, funcs))
        }
        V::Array(a) => a.iter().any(|v| may_fail(v, funcs)),
        _ => false,
    }
}

/// Whether a failure in `list` may come after it wrote one of `kept` (the block's GALEC names): only
/// then is a failed call to be taken back, else it ends before it changed what the next call sees.
/// `dirty`: one written before it; on return, after it.
fn exposed(list: &[V], kept: &HashSet<String>, funcs: &HashMap<String, Func>, dirty: &mut bool) -> bool {
    for w in list {
        let (s, v) = (&w["node"], &w["node"]["value"]);
        let mut written = HashSet::new();
        writes(s, &mut written);
        let hits = written.iter().any(|k| k.strip_prefix("s:").is_some_and(|n| kept.contains(n)));
        if s["kind"] == "if" {
            let mut after = *dirty;
            for b in v["branches"].as_array().into_iter().flatten() {
                let mut d = *dirty;
                if (*dirty && may_fail(&b["condition"], funcs)) || exposed(b["body"].as_array().map_or(&[], Vec::as_slice), kept, funcs, &mut d) {
                    return true;
                }
                after |= d;
            }
            let mut d = *dirty;
            if exposed(v["else_body"].as_array().map_or(&[], Vec::as_slice), kept, funcs, &mut d) {
                return true;
            }
            *dirty = after || d;
            continue;
        }
        // (an assignment fails before it writes its variable; a loop's turn, a call's outputs, an
        // array's elements one by one may fail after a write)
        let at_once = s["kind"] == "assignment" && v["value"]["kind"] != "array";
        if may_fail(s, funcs) && (*dirty || (hits && !at_once)) {
            return true;
        }
        *dirty |= hits;
    }
    false
}

/// `a` and `b` alike but for where they come from in the source (traces, spans).
fn same(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Object(x), V::Object(y)) => {
            let keys = |o: &serde_json::Map<String, V>| o.iter().filter(|(k, v)| !matches!(k.as_str(), "trace" | "span") && !v.as_object().is_some_and(|p| p.contains_key("source") && p.contains_key("start"))).map(|(k, _)| k.clone()).collect::<BTreeSet<_>>();
            let k = keys(x);
            k == keys(y) && k.iter().all(|k| same(&x[k], &y[k]))
        }
        (V::Array(x), V::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        // (a name's span in its array: `["x", {source …}]`)
        (V::Object(o), V::Null) | (V::Null, V::Object(o)) => o.contains_key("source") && o.contains_key("start"),
        _ => a == b,
    }
}

/// The arrays of `arrays` (`var_of`'s keys, with their extents) that `lists` name only element by
/// element, each by numbers, split: each element a variable of its own, `a[2]` named `a[2]`.
/// Returns them with their elements.
fn scalarize(lists: &mut [&mut Vec<V>], arrays: &HashMap<String, Vec<i64>>) -> HashMap<String, BTreeSet<Vec<i64>>> {
    fn visit(e: &mut V, f: &mut dyn FnMut(&mut V)) {
        if matches!(e["kind"].as_str(), Some("state" | "local")) && !e["value"].is_null() {
            f(e);
        }
        match e {
            V::Object(o) => o.values_mut().for_each(|v| visit(v, f)),
            V::Array(a) => a.iter_mut().for_each(|v| visit(v, f)),
            _ => {}
        }
    }
    let index = |subs: &V, ext: &[i64]| -> Option<Vec<i64>> {
        let s = subs.as_array()?;
        let at: Vec<i64> = s.iter().map(|x| (x["kind"] == "integer").then(|| x["value"].as_i64()).flatten()).collect::<Option<_>>()?;
        (at.len() == ext.len() && at.iter().zip(ext).all(|(i, n)| (1..=*n).contains(i))).then_some(at)
    };
    // (one of them set whole to an array's literal: element by element, as it is printed)
    fn expand(list: &mut Vec<V>, arrays: &HashMap<String, Vec<i64>>) {
        fn items(e: &V, at: Vec<i64>, out: &mut Vec<(Vec<i64>, V)>) {
            if e["kind"] != "array" {
                return out.push((at, e.clone()));
            }
            for (k, x) in e["value"].as_array().into_iter().flatten().enumerate() {
                items(x, [at.clone(), vec![k as i64 + 1]].concat(), out);
            }
        }
        let body = |b: &mut V, arrays| if let Some(l) = b.as_array_mut() { expand(l, arrays) };
        let mut out = vec![];
        for mut w in list.drain(..) {
            let s = &mut w["node"];
            match s["kind"].as_str() {
                Some("assignment") if s["value"]["value"]["kind"] == "array" && whole(&s["value"]["target"]).is_some_and(|k| arrays.contains_key(&k) && !names(&s["value"]["value"], &k)) => {
                    let mut xs = vec![];
                    items(&s["value"]["value"], vec![], &mut xs);
                    for (at, x) in xs {
                        let mut t = s["value"]["target"].clone();
                        let subs = V::Array(at.iter().map(|i| serde_json::json!({ "rank": 0, "extents": [], "scalar": { "kind": "integer" }, "kind": "integer", "value": i })).collect());
                        if t["kind"] == "state" { t["value"][0]["subscripts"] = subs } else { t["value"]["subscripts"] = subs }
                        t["rank"] = 0.into();
                        t["extents"] = V::Array(vec![]);
                        out.push(serde_json::json!({ "node": { "kind": "assignment", "value": { "target": t, "value": x } } }));
                    }
                    continue;
                }
                Some("if") => {
                    for b in s["value"]["branches"].as_array_mut().into_iter().flatten() {
                        body(&mut b["body"], arrays);
                    }
                    body(&mut s["value"]["else_body"], arrays);
                }
                Some("for") => body(&mut s["value"]["body"], arrays),
                _ => {}
            }
            out.push(w);
        }
        *list = out;
    }
    for l in lists.iter_mut() {
        expand(l, arrays);
    }
    let mut split: HashMap<String, BTreeSet<Vec<i64>>> = arrays.keys().map(|k| (k.clone(), BTreeSet::new())).collect();
    for l in lists.iter_mut() {
        for w in l.iter_mut() {
            visit(w, &mut |r| {
                if let Some((k, subs)) = var_of(r) {
                    if let Some(ext) = arrays.get(&k) {
                        match index(subs, ext) {
                            Some(at) => { split.get_mut(&k).map(|s| s.insert(at)); }
                            None => { split.remove(&k); }
                        }
                    }
                }
            });
        }
    }
    for l in lists.iter_mut() {
        for w in l.iter_mut() {
            visit(w, &mut |r| {
                let Some((k, subs)) = var_of(r) else { return };
                let Some(at) = split.contains_key(&k).then(|| index(subs, &arrays[&k])).flatten() else { return };
                let name = format!("{}[{}]", &k[2..], at.iter().map(i64::to_string).collect::<Vec<_>>().join(","));
                let part = if r["kind"] == "state" { &mut r["value"][0] } else { &mut r["value"] };
                part["name"] = serde_json::json!({ "kind": "quoted", "value": [name] });
                part["subscripts"] = V::Array(vec![]);
            });
        }
    }
    split
}

/// `list` without what writes a variable of the block that nothing reads after it, nor an IF or a
/// loop left empty. `live`: what is read after it, on return what is read before it. What may fail
/// stays.
fn prune(list: &[V], live: &mut HashSet<String>) -> Vec<V> {
    let none = HashSet::new();
    let body = |v: &V| v.as_array().map_or(&[][..], Vec::as_slice).to_vec();
    let mut out = vec![];
    for w in list.iter().rev() {
        let (s, v) = (&w["node"], &w["node"]["value"]);
        let mut w = w.clone();
        match s["kind"].as_str() {
            Some("assignment") => {
                let t = &v["target"];
                if t["kind"] == "state" || t["kind"] == "local" {
                    let part = if t["kind"] == "state" { &t["value"][0] } else { &t["value"] };
                    let name = galec_name(&part["name"]).ok().map(|n| if t["kind"] == "local" { format!("l:{n}") } else { n });
                    if name.as_ref().is_some_and(|n| !live.contains(n)) && !effects(v) {
                        continue;
                    }
                    if part["subscripts"].as_array().is_none_or(Vec::is_empty) {
                        name.map(|n| live.remove(&n));
                    }
                }
                reads(&t["value"], &none, live);
                reads(&v["value"], &none, live);
            }
            Some("multi_assignment" | "call") => {
                for t in v["targets"].as_array().into_iter().flatten() {
                    if let Some(k) = whole(t) {
                        live.remove(k.strip_prefix("s:").unwrap_or(&k));
                    }
                }
                for t in v["targets"].as_array().into_iter().flatten() {
                    reads(&t["value"], &none, live);
                }
                reads(&if s["kind"] == "call" { v } else { &v["call"] }["arguments"], &none, live);
            }
            Some("if") => {
                let after = std::mem::take(live);
                let mut branches = vec![];
                let mut always = false;
                for b in v["branches"].as_array().into_iter().flatten() {
                    let mut l = after.clone();
                    let mut b = b.clone();
                    b["body"] = V::Array(prune(&body(&b["body"]), &mut l));
                    live.extend(l);
                    reads(&b["condition"], &none, live);
                    always = b["condition"]["value"]["kind"] == "bool" && b["condition"]["value"]["value"] == true;
                    branches.push(b);
                    if always {
                        break;
                    }
                }
                let mut l = after.clone();
                let rest = if always { vec![] } else { prune(&body(&v["else_body"]), &mut l) };
                if !always {
                    live.extend(l);
                }
                if rest.is_empty() && branches.iter().all(|b| b["body"].as_array().is_some_and(Vec::is_empty)) && !effects(&v["branches"]) {
                    *live = after;
                    continue;
                }
                w["node"]["value"]["branches"] = V::Array(branches);
                w["node"]["value"]["else_body"] = if rest.is_empty() { V::Null } else { V::Array(rest) };
            }
            Some("for") => {
                // (what the body reads before writing it, at each turn: until no more)
                let mut l = live.clone();
                loop {
                    let mut x = l.clone();
                    prune(&body(&v["body"]), &mut x);
                    let n = l.len();
                    l.extend(x);
                    if l.len() == n {
                        break;
                    }
                }
                let new = prune(&body(&v["body"]), &mut l.clone());
                let bounds = [&v["start"], &v["stop"], &v["step"]];
                if new.is_empty() && !bounds.iter().any(|b| effects(b)) {
                    continue;
                }
                live.extend(l);
                for x in bounds {
                    reads(x, &none, live);
                }
                w["node"]["value"]["body"] = V::Array(new);
            }
            Some("signal") => live.clear(),
            _ => {}
        }
        out.push(w);
    }
    out.reverse();
    out
}

/// A reference's variable (`s:` the block's, `l:` a local's) and its subscripts.
fn var_of(r: &V) -> Option<(String, &V)> {
    let (kind, part) = match r["kind"].as_str()? {
        "state" => ("s", &r["value"][0]),
        "local" => ("l", &r["value"]),
        _ => return None,
    };
    Some((format!("{kind}:{}", galec_name(&part["name"]).ok()?), &part["subscripts"]))
}

/// A reference's variable where it is the whole of it.
fn whole(r: &V) -> Option<String> {
    var_of(r).filter(|(_, s)| s.as_array().is_none_or(Vec::is_empty)).map(|(k, _)| k)
}

/// `e` with each reference to a copy (`copies`) one to what it is a copy of, an element's subscripts
/// kept; a value read of one that holds a literal (a copy of it too) the literal.
fn substitute(e: &mut V, copies: &HashMap<String, V>) {
    // (a value read of a variable that holds a literal: the literal)
    if e["kind"] == "ref" {
        if let Some(lit) = whole(&e["value"]).and_then(|k| copies.get(&k)).filter(|s| is_literal(s)) {
            *e = lit.clone();
            return;
        }
    }
    if let Some((src, subs)) = var_of(e).and_then(|(k, s)| Some((copies.get(&k)?.clone(), s.clone()))).filter(|(src, _)| !is_literal(src)) {
        *e = src;
        if e["kind"] == "state" { e["value"][0]["subscripts"] = subs } else { e["value"]["subscripts"] = subs }
        return substitute_subscripts(e, copies);
    }
    match e {
        V::Object(o) => o.values_mut().for_each(|v| substitute(v, copies)),
        V::Array(a) => a.iter_mut().for_each(|v| substitute(v, copies)),
        _ => {}
    }
}

/// The variables a statement may write, whole or an element (as `var_of` names them).
fn writes(s: &V, out: &mut HashSet<String>) {
    let v = &s["value"];
    let list = |b: &V, out: &mut HashSet<String>| b.as_array().into_iter().flatten().for_each(|w| writes(&w["node"], out));
    match s["kind"].as_str() {
        Some("assignment") => out.extend(var_of(&v["target"]).map(|(k, _)| k)),
        Some("multi_assignment") => out.extend(v["targets"].as_array().into_iter().flatten().filter_map(|t| var_of(t).map(|(k, _)| k))),
        Some("if") => {
            v["branches"].as_array().into_iter().flatten().for_each(|b| list(&b["body"], out));
            list(&v["else_body"], out);
        }
        Some("for") => {
            out.extend(galec_name(&v["iterator"]).ok().map(|i| format!("l:{i}")));
            list(&v["body"], out);
        }
        _ => {}
    }
}

/// `list` with what reads a copy (`a := b;`, whole variables of one type; `a := 1.5;`, a literal of
/// a's type) reading what it copies, as long as neither is written again; `copies` what holds before
/// it, on return after it.
fn propagate(list: &[V], copies: &mut HashMap<String, V>) -> Vec<V> {
    // (a variable written: no copy of it, none of what it was a copy of)
    let forget = |copies: &mut HashMap<String, V>, written: &HashSet<String>| {
        copies.retain(|k, src| !written.contains(k) && !var_of(src).is_some_and(|(s, _)| written.contains(&s)));
    };
    let ext = |e: &V| e["extents"].as_array().cloned().unwrap_or_default();
    let mut out = vec![];
    for w in list {
        let mut w = w.clone();
        let s = &mut w["node"];
        let mut written = HashSet::new();
        writes(s, &mut written);
        let kind = s["kind"].as_str().unwrap_or("").to_string();
        let v = &mut s["value"];
        match kind.as_str() {
            "assignment" => {
                substitute(&mut v["value"], copies);
                substitute_subscripts(&mut v["target"], copies);
                forget(copies, &written);
                let (t, x) = (&v["target"], &v["value"]);
                if let Some(a) = whole(t) {
                    if x["kind"] == "ref" && whole(&x["value"]).is_some_and(|b| b != a) && t["scalar"]["kind"] == x["scalar"]["kind"] && ext(t) == ext(x) {
                        copies.insert(a, x["value"].clone());
                    } else if matches!(x["kind"].as_str(), Some("bool" | "integer" | "real")) && t["scalar"]["kind"] == x["scalar"]["kind"] && ext(t).is_empty() {
                        copies.insert(a, x.clone());
                    }
                }
            }
            "multi_assignment" | "call" => {
                substitute(if kind == "call" { &mut v["arguments"] } else { &mut v["call"]["arguments"] }, copies);
                v["targets"].as_array_mut().into_iter().flatten().for_each(|t| substitute_subscripts(t, copies));
                forget(copies, &written);
            }
            "if" => {
                for b in v["branches"].as_array_mut().into_iter().flatten() {
                    substitute(&mut b["condition"], copies);
                    b["body"] = V::Array(propagate(b["body"].as_array().map_or(&[], Vec::as_slice), &mut copies.clone()));
                }
                if let Some(e) = v["else_body"].as_array().cloned() {
                    v["else_body"] = V::Array(propagate(&e, &mut copies.clone()));
                }
                forget(copies, &written);
            }
            "for" => {
                // (its body from what no turn of it writes)
                forget(copies, &written);
                for k in ["start", "stop", "step"] {
                    substitute(&mut v[k], copies);
                }
                v["body"] = V::Array(propagate(v["body"].as_array().map_or(&[], Vec::as_slice), &mut copies.clone()));
            }
            _ => {}
        }
        out.push(w);
    }
    out
}

/// A target's subscripts with `substitute`'s copies, not the target.
fn substitute_subscripts(t: &mut V, copies: &HashMap<String, V>) {
    let subs = if t["kind"] == "state" { &mut t["value"][0]["subscripts"] } else { &mut t["value"]["subscripts"] };
    substitute(subs, copies);
}

/// `list` with each IF whose first condition is TRUE as that branch's statements, in its place
/// (rumoca wraps an equation's statements in one).
fn flatten(list: &[V]) -> Vec<V> {
    let body = |v: &V| V::Array(flatten(v.as_array().map_or(&[][..], Vec::as_slice)));
    let mut out = vec![];
    for w in list {
        let mut w = w.clone();
        let s = &mut w["node"];
        match s["kind"].as_str() {
            Some("if") => {
                let first = &s["value"]["branches"][0]["condition"];
                if first["kind"] == "expression" && first["value"]["kind"] == "bool" && first["value"]["value"] == true {
                    out.extend(flatten(s["value"]["branches"][0]["body"].as_array().map_or(&[][..], Vec::as_slice)));
                    continue;
                }
                for b in s["value"]["branches"].as_array_mut().into_iter().flatten() {
                    b["body"] = body(&b["body"]);
                }
                if !s["value"]["else_body"].is_null() {
                    s["value"]["else_body"] = body(&s["value"]["else_body"]);
                }
            }
            Some("for") => s["value"]["body"] = body(&s["value"]["body"]),
            _ => {}
        }
        out.push(w);
    }
    out
}

/// `startup` without each `x := 1.5;` that gives a protected variable (of `protected`) a literal of its
/// type before Startup names it otherwise, and those literals by the variables' names.
fn starts(startup: &[V], protected: &HashSet<String>) -> (Vec<V>, HashMap<String, V>) {
    let (mut named, mut starts, mut out) = (HashSet::new(), HashMap::new(), vec![]);
    for w in startup {
        let (s, v) = (&w["node"], &w["node"]["value"]);
        if s["kind"] == "assignment" {
            let (t, x) = (&v["target"], &v["value"]);
            if let Some(n) = whole(t).and_then(|k| k.strip_prefix("s:").map(String::from)).filter(|n| protected.contains(n) && !named.contains(n)) {
                // (a Real beyond REAL's range stays in Startup, where it is written as a product: a
                // declaration takes none, and matiec no such literal)
                let printable = x["value"].as_f64().is_none_or(|v| x["kind"] != "real" || real_expr(v).is_ok_and(|s| !s.starts_with('(')));
                if matches!(x["kind"].as_str(), Some("bool" | "integer" | "real")) && printable && t["scalar"]["kind"] == x["scalar"]["kind"] && t["extents"].as_array().is_none_or(Vec::is_empty) {
                    starts.insert(n, x.clone());
                    continue;
                }
            }
        }
        reads(w, &HashSet::new(), &mut named);
        out.push(w.clone());
    }
    (out, starts)
}

/// How often each local is named in `e`, written or read.
fn local_uses(e: &V, uses: &mut HashMap<String, usize>) {
    if let Some((k, _)) = var_of(e).filter(|(k, _)| k.starts_with("l:")) {
        *uses.entry(k).or_default() += 1;
    }
    match e {
        V::Object(o) => o.values().for_each(|v| local_uses(v, uses)),
        V::Array(a) => a.iter().for_each(|v| local_uses(v, uses)),
        _ => {}
    }
}

/// `list` with `t := e; x := t;` as `x := e;`, a function's result `t` then `x` its result, where the
/// local t is named nowhere else in its method (`uses`).
fn coalesce(list: &[V], uses: &HashMap<String, usize>) -> Vec<V> {
    let body = |v: &V| V::Array(coalesce(v.as_array().map_or(&[][..], Vec::as_slice), uses));
    let ext = |e: &V| e["extents"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<V> = vec![];
    for w in list {
        let mut w = w.clone();
        let s = &mut w["node"];
        match s["kind"].as_str() {
            Some("for") => s["value"]["body"] = body(&s["value"]["body"]),
            Some("if") => {
                for b in s["value"]["branches"].as_array_mut().into_iter().flatten() {
                    b["body"] = body(&b["body"]);
                }
                if !s["value"]["else_body"].is_null() {
                    s["value"]["else_body"] = body(&s["value"]["else_body"]);
                }
            }
            Some("assignment") => {
                let (x, t) = (&s["value"]["target"], &s["value"]["value"]);
                let local = (t["kind"] == "ref").then(|| whole(&t["value"])).flatten().filter(|k| k.starts_with("l:") && uses.get(k) == Some(&2));
                if let (Some(k), Some(prev)) = (local, out.last_mut()) {
                    if x["scalar"]["kind"] == t["scalar"]["kind"] && ext(x) == ext(t) {
                        let p = &mut prev["node"];
                        if p["kind"] == "assignment" && whole(&p["value"]["target"]).as_ref() == Some(&k) {
                            p["value"]["target"] = x.clone();
                            continue;
                        }
                        // (not where x, or its index, is another of the call's results: the call's
                        // bindings would take the index before the call)
                        if p["kind"] == "multi_assignment" && !p["value"]["targets"].as_array().into_iter().flatten().any(|o| var_of(o).is_some_and(|(k, _)| names(x, &k))) {
                            if let Some(o) = p["value"]["targets"].as_array_mut().into_iter().flatten().find(|o| whole(o).as_ref() == Some(&k)) {
                                *o = x.clone();
                                continue;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        // (`t := e;` before the one statement that reads t, in its value or its first condition: e
        // there, where e cannot fail and is of t's type)
        let s = &mut w["node"];
        let read = match s["kind"].as_str() {
            Some("assignment") => Some(&mut s["value"]["value"]),
            Some("if") => Some(&mut s["value"]["branches"][0]["condition"]),
            _ => None,
        };
        if let (Some(read), Some(prev)) = (read, out.last()) {
            let p = &prev["node"];
            let (t, e) = (&p["value"]["target"], &p["value"]["value"]);
            let k = (p["kind"] == "assignment").then(|| whole(t)).flatten().filter(|k| k.starts_with("l:") && uses.get(k) == Some(&2));
            if let Some(k) = k.filter(|k| names(read, k) && t["scalar"] == e["scalar"] && ext(t).is_empty() && ext(e).is_empty() && !effects(e)) {
                fn put(x: &mut V, k: &str, e: &V) {
                    if x["kind"] == "ref" && whole(&x["value"]).as_deref() == Some(k) {
                        *x = e.clone();
                        return;
                    }
                    match x {
                        V::Object(o) => o.values_mut().for_each(|v| put(v, k, e)),
                        V::Array(a) => a.iter_mut().for_each(|v| put(v, k, e)),
                        _ => {}
                    }
                }
                // (not where t is read negated, `-t`: GALEC's neg takes a variable, not e)
                let mut put_in = read.clone();
                put(&mut put_in, &k, &e.clone());
                if !names(&put_in, &k) {
                    *read = put_in;
                    out.pop();
                }
            }
        }
        out.push(w);
    }
    out
}

/// `e` (a statement, an expression) with what its literals decide worked out: `TRUE AND x` is x,
/// `x OR x` x, `NOT FALSE` TRUE, a SEL of a literal condition its value. What may fail stays.
fn simplify(e: &mut V) {
    match e {
        V::Object(o) => o.values_mut().for_each(simplify),
        V::Array(a) => a.iter_mut().for_each(simplify),
        _ => return,
    }
    let lit = |x: &V| (x["kind"] == "bool").then(|| x["value"].as_bool()).flatten();
    let boolean = |b: bool| serde_json::json!({ "rank": 0, "extents": [], "scalar": { "kind": "boolean" }, "kind": "bool", "value": b });
    let v = &e["value"];
    let new = match e["kind"].as_str() {
        Some("binary") if matches!(v["op"]["kind"].as_str(), Some("and" | "or")) => {
            let (l, r) = (&v["lhs"], &v["rhs"]);
            // (AND's unit TRUE, its zero FALSE; OR's the other way)
            let unit = v["op"]["kind"] == "and";
            match (lit(l), lit(r)) {
                (Some(b), _) if b == unit => Some(r.clone()),
                (_, Some(b)) if b == unit => Some(l.clone()),
                (Some(_), _) if !effects(r) => Some(boolean(!unit)),
                (_, Some(_)) if !effects(l) => Some(boolean(!unit)),
                _ if same(l, r) => Some(l.clone()),
                _ => None,
            }
        }
        Some("not") => match (lit(v), v["kind"].as_str()) {
            (Some(b), _) => Some(boolean(!b)),
            (_, Some("not")) => Some(v["value"].clone()),
            _ => None,
        },
        Some("paren") if is_literal(v) => Some(v.clone()),
        Some("sel") => lit(&v["cond"]).filter(|_| !effects(&v["then"]) && !effects(&v["else"])).map(|c| v[if c { "then" } else { "else" }].clone()),
        _ => None,
    };
    if let Some(n) = new {
        *e = n;
    }
}

/// `list` with each `y := x;` of a variable x of the block that `keep` (what is read after the
/// call) holds not, and that its methods (`uses`) name only there and where it is set, as that
/// assignment setting y: where nothing between them names y.
fn retarget(list: &[V], uses: &HashMap<String, usize>, keep: &HashSet<String>) -> Vec<V> {
    let mut out: Vec<V> = list.to_vec();
    let ext = |e: &V| e["extents"].as_array().cloned().unwrap_or_default();
    let mut i = 0;
    while i < out.len() {
        let s = &out[i]["node"];
        let (t, x) = (&s["value"]["target"], &s["value"]["value"]);
        let from = (s["kind"] == "assignment" && x["kind"] == "ref").then(|| whole(&x["value"])).flatten().filter(|k| k.strip_prefix("s:").is_some_and(|n| !keep.contains(n)) && uses.get(k) == Some(&2));
        if let (Some(k), Some(y)) = (from, whole(t).filter(|_| t["scalar"] == x["scalar"] && ext(t) == ext(x))) {
            let def = out[..i].iter().rposition(|w| w["node"]["kind"] == "assignment" && whole(&w["node"]["value"]["target"]).as_ref() == Some(&k));
            if let Some(j) = def.filter(|&j| !out[j + 1..i].iter().any(|w| names(w, &y))) {
                out[j]["node"]["value"]["target"] = t.clone();
                out.remove(i);
                continue;
            }
        }
        i += 1;
    }
    out
}

/// A comparison with a Real operand (GALEC: false on a NaN, which raises its NAN signal).
fn real_comparison(e: &V) -> bool {
    e["kind"] == "binary" && matches!(e["value"]["op"]["kind"].as_str(), Some("lt" | "gt" | "le" | "ge" | "eq" | "ne")) && [&e["value"]["lhs"], &e["value"]["rhs"]].iter().any(|x| x["scalar"]["kind"] == "real")
}

/// Whether `e` holds a Real comparison, or calls one of the functions `nan` (that hold one).
fn compares(e: &V, nan: &HashSet<String>) -> bool {
    match e {
        V::Object(o) => {
            let call = match o.get("kind").and_then(V::as_str) {
                Some("call") => &o["value"],
                Some("multi_assignment") => &o["value"]["call"],
                _ => &V::Null,
            };
            // (a conversion to an integer too: a NaN raises the NAN signal there, as GALEC has it)
            real_comparison(e) || galec_name(&call["function"]).is_ok_and(|f| nan.contains(&f) || f == "integer") || o.values().any(|v| compares(v, nan))
        }
        V::Array(a) => a.iter().any(|v| compares(v, nan)),
        _ => false,
    }
}

/// The functions `e` (statements) calls, each how often.
fn calls(e: &V, out: &mut HashMap<String, usize>) {
    match e {
        V::Object(o) => {
            let call = match o.get("kind").and_then(V::as_str) {
                Some("call") => &o["value"],
                Some("multi_assignment") => &o["value"]["call"],
                _ => &V::Null,
            };
            if let Ok(f) = galec_name(&call["function"]) {
                *out.entry(f).or_default() += 1;
            }
            o.values().for_each(|v| calls(v, out));
        }
        V::Array(a) => a.iter().for_each(|v| calls(v, out)),
        _ => {}
    }
}

/// A loop's turns where its bounds are numbers: its iterator's values.
fn turns(v: &V) -> Option<Vec<i64>> {
    let n = |x: &V| (x["kind"] == "integer").then(|| x["value"].as_i64()).flatten();
    let by = if v["step"].is_null() { 1 } else { n(&v["step"])? };
    let (a, b) = (n(&v["start"])?, n(&v["stop"])?);
    (by != 0).then(|| (0..).map(|k| a + k * by).take_while(|i| if by > 0 { *i <= b } else { *i >= b }).take(1000).collect())
}

/// How many statements `list` runs through, a loop of numbers' body each turn.
fn size(list: &[V]) -> usize {
    list.iter().map(|w| {
        let v = &w["node"]["value"];
        let body = |b: &V| size(b.as_array().map_or(&[][..], Vec::as_slice));
        1 + match w["node"]["kind"].as_str() {
            Some("if") => v["branches"].as_array().into_iter().flatten().map(|b| body(&b["body"])).sum::<usize>() + body(&v["else_body"]),
            Some("for") => body(&v["body"]) * turns(v).map_or(1, |t| t.len()),
            _ => 0,
        }
    }).sum()
}

/// `list` with each loop whose bounds are numbers and that runs through at most 16 statements
/// as its turns one after another, its iterator's value a number in each.
fn unroll(list: &[V]) -> Vec<V> {
    fn put(x: &mut V, it: &str, i: i64) {
        // (`-i` too: its number negated)
        let neg = x["kind"] == "neg";
        if (x["kind"] == "ref" || neg) && x["value"]["kind"] == "local" && galec_name(&x["value"]["value"]["name"]).is_ok_and(|n| n == it) && x["value"]["value"]["subscripts"].as_array().is_none_or(Vec::is_empty) {
            *x = serde_json::json!({ "rank": 0, "extents": [], "scalar": { "kind": "integer" }, "kind": "integer", "value": if neg { -i } else { i } });
            return;
        }
        // (an inner loop over an iterator of the same name: its own within its body)
        if x["kind"] == "for" && galec_name(&x["value"]["iterator"]).is_ok_and(|n| n == it) {
            for k in ["start", "stop", "step"] {
                put(&mut x["value"][k], it, i);
            }
            return;
        }
        match x {
            V::Object(o) => o.values_mut().for_each(|v| put(v, it, i)),
            V::Array(a) => a.iter_mut().for_each(|v| put(v, it, i)),
            _ => {}
        }
    }
    let mut out = vec![];
    for w in list {
        let small = size(std::slice::from_ref(w)) <= 17;
        let mut w = w.clone();
        let s = &mut w["node"];
        let body = |b: &V| V::Array(unroll(b.as_array().map_or(&[][..], Vec::as_slice)));
        match s["kind"].as_str() {
            Some("for") => {
                let v = &s["value"];
                let it = galec_name(&v["iterator"]).ok();
                if let (Some(it), Some(t)) = (it, turns(v).filter(|_| small)) {
                    for i in t {
                        let mut b = v["body"].clone();
                        put(&mut b, &it, i);
                        out.extend(unroll(b.as_array().map_or(&[][..], Vec::as_slice)));
                    }
                    continue;
                }
                s["value"]["body"] = body(&s["value"]["body"]);
            }
            Some("if") => {
                for b in s["value"]["branches"].as_array_mut().into_iter().flatten() {
                    b["body"] = body(&b["body"]);
                }
                if !s["value"]["else_body"].is_null() {
                    s["value"]["else_body"] = body(&s["value"]["else_body"]);
                }
            }
            _ => {}
        }
        out.push(w);
    }
    out
}

/// `list` with each call of a function of `defs` as its statements: an input given as a variable
/// (or its element) read where the function reads it, else a new local set to it; its outputs and
/// locals new locals of the block, declared into `decls`; its loops of a few turns unrolled.
/// `n` numbers the calls.
fn inline(list: &[V], defs: &HashMap<String, V>, decls: &mut Vec<(String, V)>, n: &mut usize) -> R<Vec<V>> {
    // (a reference to a local of a declaration, whole)
    let local = |name: &str, d: &V| {
        let ext: Vec<V> = d["dimensions"].as_array().into_iter().flatten().map(|x| x["value"]["value"].clone()).collect();
        serde_json::json!({ "rank": ext.len(), "extents": ext, "scalar": d["ty"]["value"], "kind": "local", "value": { "name": { "kind": "quoted", "value": [name] }, "subscripts": [] } })
    };
    // (a function's name, read or written, as what it stands for (`map`: its inputs, outputs and
    // locals), its own subscripts after that one's; a loop's iterator, within its loop only, the
    // local `{tag}.i`. What it stands for is the caller's: not renamed again.)
    fn rename(x: &mut V, map: &HashMap<String, V>, tag: &str) {
        if x["kind"] == "local" && x["value"].is_object() {
            if let Some(to) = galec_name(&x["value"]["name"]).ok().and_then(|g| map.get(&g)) {
                let mut subs = x["value"]["subscripts"].clone();
                rename(&mut subs, map, tag);
                let mut to = to.clone();
                let part = if to["kind"] == "state" { &mut to["value"][0] } else { &mut to["value"] };
                let mut s = part["subscripts"].as_array().cloned().unwrap_or_default();
                s.extend(subs.as_array().cloned().unwrap_or_default());
                part["subscripts"] = V::Array(s);
                for k in ["rank", "extents", "scalar"] {
                    to[k] = x[k].clone();
                }
                *x = to;
                return;
            }
        }
        if x["kind"] == "for" {
            if let Ok(g) = galec_name(&x["value"]["iterator"]) {
                let name = format!("{tag}.{g}");
                for k in ["start", "stop", "step"] {
                    rename(&mut x["value"][k], map, tag);
                }
                let mut inner = map.clone();
                inner.insert(g, serde_json::json!({ "kind": "local", "value": { "name": { "kind": "quoted", "value": [name] }, "subscripts": [] } }));
                x["value"]["iterator"] = serde_json::json!({ "kind": "quoted", "value": [name] });
                rename(&mut x["value"]["body"], &inner, tag);
                return;
            }
        }
        match x {
            V::Object(o) => o.values_mut().for_each(|v| rename(v, map, tag)),
            V::Array(a) => a.iter_mut().for_each(|v| rename(v, map, tag)),
            _ => {}
        }
    }
    let mut out = vec![];
    for w in list {
        let mut w = w.clone();
        let s = &mut w["node"];
        let kind = s["kind"].as_str().unwrap_or("").to_string();
        match kind.as_str() {
            "if" => {
                for b in s["value"]["branches"].as_array_mut().into_iter().flatten() {
                    b["body"] = V::Array(inline(b["body"].as_array().map_or(&[][..], Vec::as_slice), defs, decls, n)?);
                }
                if let Some(e) = s["value"]["else_body"].as_array().cloned() {
                    s["value"]["else_body"] = V::Array(inline(&e, defs, decls, n)?);
                }
            }
            "for" => s["value"]["body"] = V::Array(inline(s["value"]["body"].as_array().map_or(&[][..], Vec::as_slice), defs, decls, n)?),
            "call" | "multi_assignment" => {
                let call = if kind == "call" { &s["value"] } else { &s["value"]["call"] };
                if let Some(f) = galec_name(&call["function"]).ok().and_then(|g| defs.get(&g)) {
                    *n += 1;
                    let short = galec_name(&f["name"])?.rsplit('.').next().unwrap_or("f").to_string();
                    let tag = format!("{short}_{n}");
                    let params = f["parameters"].as_array().cloned().unwrap_or_default();
                    let (ins, outs): (Vec<&V>, Vec<&V>) = params.iter().partition(|p| p["direction"]["kind"] != "output");
                    let args = call["arguments"].as_array().cloned().unwrap_or_default();
                    let n_targets = if kind == "call" { 0 } else { s["value"]["targets"].as_array().map_or(0, Vec::len) };
                    if args.len() != ins.len() || n_targets > outs.len() {
                        return Err(format!("a call of {short} with {} arguments and {n_targets} results", args.len()));
                    }
                    let mut map = HashMap::new();
                    let mut body = vec![];
                    // (a call's numbers count in its method: one of Startup and the same one of
                    // Recalibrate name their locals alike, one variable of the same type)
                    let fresh = |g: &str, d: &V, decls: &mut Vec<(String, V)>| -> R<V> {
                        let (mut name, mut d) = (format!("{tag}.{g}"), d.clone());
                        loop {
                            d["name"] = serde_json::json!({ "kind": "quoted", "value": [name] });
                            match decls.iter().find(|(n, _)| *n == name) {
                                None => decls.push((name.clone(), d.clone())),
                                Some((_, was)) if decl_type(was)? != decl_type(&d)? => {
                                    name += "_";
                                    continue;
                                }
                                Some(_) => {}
                            }
                            return Ok(local(&name, &d));
                        }
                    };
                    for (p, x) in ins.iter().zip(&args) {
                        let g = galec_name(&p["decl"]["name"])?;
                        if x["kind"] == "ref" {
                            map.insert(g, x["value"].clone());
                        } else {
                            let r = fresh(&g, &p["decl"], decls)?;
                            body.push(serde_json::json!({ "node": { "kind": "assignment", "value": { "target": r, "value": x } } }));
                            map.insert(g, r);
                        }
                    }
                    let mut results = vec![];
                    for p in &outs {
                        let g = galec_name(&p["decl"]["name"])?;
                        let r = fresh(&g, &p["decl"], decls)?;
                        results.push(r.clone());
                        map.insert(g, r);
                    }
                    for l in f["locals"].as_array().into_iter().flatten() {
                        let g = galec_name(&l["name"])?;
                        let r = fresh(&g, l, decls)?;
                        map.insert(g, r);
                    }
                    let mut stmts = f["statements"].clone();
                    rename(&mut stmts, &map, &tag);
                    body.extend(unroll(stmts.as_array().map_or(&[][..], Vec::as_slice)));
                    let targets = if kind == "call" { vec![] } else { s["value"]["targets"].as_array().cloned().unwrap_or_default() };
                    for (t, r) in targets.iter().zip(&results) {
                        let x = serde_json::json!({ "rank": r["rank"], "extents": r["extents"], "scalar": r["scalar"], "kind": "ref", "value": r });
                        body.push(serde_json::json!({ "node": { "kind": "assignment", "value": { "target": t, "value": x } } }));
                    }
                    out.extend(inline(&body, defs, decls, n)?);
                    continue;
                }
            }
            _ => {}
        }
        out.push(w);
    }
    Ok(out)
}

/// Whether `e` names the variable `k` (`var_of`'s key), read or written.
fn names(e: &V, k: &str) -> bool {
    var_of(e).is_some_and(|(v, _)| v == k)
        || match e {
            V::Object(o) => o.values().any(|v| names(v, k)),
            V::Array(a) => a.iter().any(|v| names(v, k)),
            _ => false,
        }
}

/// How often each variable is named in `e` (`var_of`'s keys), written or read.
fn var_uses(e: &V, uses: &mut HashMap<String, usize>) {
    if let Some((k, _)) = var_of(e) {
        *uses.entry(k).or_default() += 1;
    }
    match e {
        V::Object(o) => o.values().for_each(|v| var_uses(v, uses)),
        V::Array(a) => a.iter().for_each(|v| var_uses(v, uses)),
        _ => {}
    }
}

/// Whether `e` may be worked out where its IF would not have: no division, no power, no index but
/// a number, no call but MIN, MAX, ABS and a conversion to Real; nothing that fails or traps.
fn harmless(e: &V) -> bool {
    let fixed = |r: &V| var_of(r).is_some_and(|(_, s)| s.as_array().is_none_or(|a| a.iter().all(|x| x["kind"] == "integer")));
    let v = &e["value"];
    match e["kind"].as_str() {
        Some("bool" | "integer" | "real") => true,
        Some("ref" | "neg") => fixed(v),
        Some("not" | "paren") => harmless(v),
        // (a Real compared: its NAN signal only where its IF would have compared it)
        Some("binary") => !matches!(v["op"]["kind"].as_str(), Some("div" | "pow")) && !real_comparison(e) && harmless(&v["lhs"]) && harmless(&v["rhs"]),
        Some("call") => galec_name(&v["function"]).is_ok_and(|f| matches!(f.as_str(), "min" | "max" | "imin" | "imax" | "absolute" | "real")) && v["arguments"].as_array().is_some_and(|a| a.iter().all(harmless)),
        Some("sel") => harmless(&v["cond"]) && harmless(&v["then"]) && harmless(&v["else"]),
        _ => false,
    }
}

/// `list` with each IF of two ways that each set one and the same variable (not an array) to a
/// `harmless` value as that one assignment: a Boolean's `c AND a`, `c OR b` (their NOT c's), else
/// SEL(c, b, a).
fn fold(list: &[V]) -> Vec<V> {
    let body = |v: &V| fold(v.as_array().map_or(&[][..], Vec::as_slice));
    list.iter().map(|w| {
        let mut w = w.clone();
        let s = &mut w["node"];
        match s["kind"].as_str() {
            Some("for") => s["value"]["body"] = V::Array(body(&s["value"]["body"])),
            Some("if") => {
                let v = &mut s["value"];
                for b in v["branches"].as_array_mut().into_iter().flatten() {
                    b["body"] = V::Array(body(&b["body"]));
                }
                if !v["else_body"].is_null() {
                    v["else_body"] = V::Array(body(&v["else_body"]));
                }
                fn one(l: &V) -> Option<&V> {
                    l.as_array().filter(|l| l.len() == 1).map(|l| &l[0]["node"]).filter(|n| n["kind"] == "assignment").map(|n| &n["value"])
                }
                let b = &v["branches"][0];
                if let (Some(1), "expression", Some(x), Some(y)) = (v["branches"].as_array().map(Vec::len), b["condition"]["kind"].as_str().unwrap_or(""), one(&b["body"]), one(&v["else_body"])) {
                    let (t, c, a, o) = (&x["target"], &b["condition"]["value"], &x["value"], &y["value"]);
                    if same(t, &y["target"]) && whole(t).is_some() && t["extents"].as_array().is_none_or(Vec::is_empty) && harmless(a) && harmless(o) {
                        let bool_ = |x: &V, b: bool| x["kind"] == "bool" && x["value"] == b;
                        let op = |op: &str, l: V, r: &V| serde_json::json!({ "kind": "binary", "scalar": { "kind": "boolean" }, "extents": [], "value": { "op": { "kind": op }, "lhs": l, "rhs": r } });
                        let not = |c: &V| serde_json::json!({ "kind": "not", "scalar": { "kind": "boolean" }, "extents": [], "value": c });
                        let value = match t["scalar"]["kind"].as_str() {
                            _ if same(a, o) && !effects(c) => a.clone(),
                            Some("boolean") if bool_(o, false) => op("and", c.clone(), a),
                            Some("boolean") if bool_(a, true) => op("or", c.clone(), o),
                            Some("boolean") if bool_(o, true) => op("or", not(c), a),
                            Some("boolean") if bool_(a, false) => op("and", not(c), o),
                            _ => serde_json::json!({ "kind": "sel", "scalar": t["scalar"], "extents": [], "value": { "cond": c, "then": a, "else": o } }),
                        };
                        *s = serde_json::json!({ "kind": "assignment", "value": { "target": t, "value": value } });
                    }
                }
            }
            _ => {}
        }
        w
    }).collect()
}

/// What every exported file says of itself (its lines a comment's, indented as the headers are):
/// the export's dialog and the manual say the same.
pub const NO_WARRANTY: &str = "No warranty: this code is generated from a model and provided as it is, without warranty of\n   any kind. It is not verified or certified, and not made for safety functions. Review and test it\n   before it controls anything; whoever uses it is responsible for that use.";

/// And whose it is: fabelica's license leaves it free (EXPORT-EXCEPTION.md).
pub const FREE_TO_USE: &str = "Terms: fabelica's license (the AGPL) puts no conditions on this code: use it and pass it on under\n   terms of your choice (fabelica's code export exception). What comes from others in it keeps their\n   terms: rumoca's embedded C code and its rumoca_galec_kernels files (Apache-2.0), and what is\n   translated from classes of the Modelica Standard Library (BSD-3-Clause).";

/// The period a GALEC algorithm code is to be called at, its base clock's: what its Startup sets
/// the clock's period variable to.
pub fn base_period(ac: &V) -> Option<f64> {
    let block = &ac["package"]["block"];
    let all: Vec<&V> = block["interface"].as_array()?.iter().chain(block["protected"].as_array()?.iter()).collect();
    // (its ordinal counts the interface, then the protected variables, from 1)
    let name = galec_name(&all.get((ac["package"]["clock_variable_ordinal"].as_u64()? as usize).checked_sub(1)?)?["decl"]["name"]).ok()?;
    block["startup"]["statements"].as_array()?.iter().map(|w| &w["node"]).find_map(|s| {
        let t = &s["value"]["target"];
        (s["kind"] == "assignment" && t["kind"] == "state" && galec_name(&t["value"][0]["name"]).ok()? == name).then(|| s["value"]["value"]["value"].as_f64()).flatten()
    })
}

/// The ST of a GALEC algorithm code (rumoca's template context `algorithm_code`): its block as a
/// FUNCTION_BLOCK `name`, called every `cycle` seconds; `about` its comment.
pub fn structured_text(ac: &V, name: &str, cycle: f64, about: &str) -> R<String> {
    let block = &ac["package"]["block"];
    if block["compartments"].as_array().is_some_and(|a| !a.is_empty()) {
        return Err("its code has records: they are not exported".into());
    }
    let mut global = Names::with(&[]);
    let fb = global.fresh(name);
    // (the helpers' names, `{fb}_floor` …: no function of the code's takes one)
    for h in ["floor", "ceil", "sign", "fractional"] {
        global.used.insert(format!("{fb}_{h}").to_ascii_lowercase());
    }
    let mut helpers: BTreeMap<&'static str, String> = BTreeMap::new();
    // the functions: each its own scope; their names the block's prefix, so that two exports go
    // into one PLC project
    let mut funcs: HashMap<String, Func> = HashMap::new();
    let defs: Vec<V> = block["protected_functions"].as_array().into_iter().chain(block["public_functions"].as_array()).flatten().cloned().collect();
    for f in &defs {
        let g = galec_name(&f["name"])?;
        let short = g.rsplit('.').next().unwrap_or(&g).to_string();
        let st = global.fresh(&format!("{fb}_{short}"));
        let mut names = Names::with(&[&st, "Error", "NanSignal"]);
        let (mut inputs, mut outputs) = (vec![], vec![]);
        for p in f["parameters"].as_array().into_iter().flatten() {
            let n = galec_name(&p["decl"]["name"])?;
            names.add(&n);
            if p["direction"]["kind"] == "output" { outputs.push(n) } else { inputs.push(n) }
        }
        for l in f["locals"].as_array().into_iter().flatten() {
            names.add(&galec_name(&l["name"])?);
        }
        let signals = f["signals"].as_array().is_some_and(|a| !a.is_empty());
        funcs.insert(g, Func { st, inputs, outputs, signals, nan: false, names });
    }
    // (those that compare a Real, themselves or by a call of one that does)
    let mut nan: HashSet<String> = HashSet::new();
    loop {
        let more: Vec<String> = defs.iter().filter_map(|f| galec_name(&f["name"]).ok().filter(|g| !nan.contains(g) && compares(&f["statements"], &nan))).collect();
        if more.is_empty() {
            break;
        }
        nan.extend(more);
    }
    for g in &nan {
        if let Some(f) = funcs.get_mut(g) {
            f.nan = true;
        }
    }
    // the block's scope: its interface, its protected state, its methods' locals
    let taken: Vec<&str> = funcs.values().map(|f| f.st.as_str()).chain(std::iter::once(fb.as_str())).collect();
    let mut names = Names::with(&taken);
    names.used.insert("error".into());
    names.used.insert("nansignal".into());
    let initialized = names.fresh("Initialized");
    let iface = block["interface"].as_array().cloned().unwrap_or_default();
    for e in &iface {
        names.add(&galec_name(&e["decl"]["name"])?);
    }
    let mut protected = block["protected"].as_array().cloned().unwrap_or_default();
    let methods = [&block["startup"], &block["recalibrate"], &block["do_step"]];
    let mut local_decls: Vec<(String, V)> = vec![];
    for m in methods {
        for l in m["locals"].as_array().into_iter().flatten() {
            let g = galec_name(&l["name"])?;
            match local_decls.iter().find(|(n, _)| *n == g) {
                Some((_, was)) if decl_type(was)? != decl_type(l)? => return Err(format!("the local {g} of two types")),
                Some(_) => {}
                None => local_decls.push((g, l.clone())),
            }
        }
    }
    // a parameter's default: its literal in Startup, which then leaves it to the PLC program
    let params: HashSet<String> = iface.iter().filter(|e| !matches!(e["kind"]["kind"].as_str(), Some("input" | "output"))).filter_map(|e| galec_name(&e["decl"]["name"]).ok()).collect();
    let mut defaults: HashMap<String, V> = HashMap::new();
    let mut startup = block["startup"]["statements"].as_array().cloned().unwrap_or_default();
    startup.retain(|w| {
        let s = &w["node"];
        let t = &s["value"]["target"];
        let target = (s["kind"] == "assignment" && t["kind"] == "state").then(|| t["value"][0]["name"].clone()).and_then(|n| galec_name(&n).ok());
        match target.filter(|n| params.contains(n) && is_literal(&s["value"]["value"]) && t["value"][0]["subscripts"].as_array().is_none_or(Vec::is_empty)) {
            Some(n) => {
                defaults.insert(n, s["value"]["value"].clone());
                false
            }
            None => true,
        }
    });
    let method = |m: &str| block[m]["statements"].as_array().cloned().unwrap_or_default();
    let (mut recal, mut step) = (method("recalibrate"), method("do_step"));
    // (a function of few statements in place, where it has no error signal and its arrays have
    // fixed sizes: so that the passes below see through it, as through a sequence's allTrue of two.
    // A larger one stays a FUNCTION, to be read and tested on its own.)
    fn plain(list: &V) -> bool {
        list.as_array().into_iter().flatten().all(|w| {
            let v = &w["node"]["value"];
            match w["node"]["kind"].as_str() {
                Some("assignment" | "multi_assignment" | "call") => true,
                Some("if") => v["branches"].as_array().into_iter().flatten().all(|b| plain(&b["body"])) && (v["else_body"].is_null() || plain(&v["else_body"])),
                Some("for") => plain(&v["body"]),
                _ => false,
            }
        })
    }
    let fixed = |d: &V| d["dimensions"].as_array().into_iter().flatten().all(|x| x["kind"] == "expr" && x["value"]["kind"] == "integer");
    let inlinable: HashMap<String, V> = defs.iter().filter(|f| {
        f["signals"].as_array().is_none_or(Vec::is_empty) && plain(&f["statements"]) && f["statements"].as_array().is_some_and(|l| size(l) <= 16) && f["parameters"].as_array().into_iter().flatten().all(|p| fixed(&p["decl"])) && f["locals"].as_array().into_iter().flatten().all(fixed)
    }).filter_map(|f| Some((galec_name(&f["name"]).ok()?, f.clone()))).collect();
    startup = inline(&startup, &inlinable, &mut local_decls, &mut 0)?;
    recal = inline(&recal, &inlinable, &mut local_decls, &mut 0)?;
    step = inline(&step, &inlinable, &mut local_decls, &mut 0)?;
    // (an array named only element by element, each by a number: each element a variable of its
    // own, which the passes below take as any other; a sequence's step keeps its grants so)
    let extents = |d: &V| -> Option<Vec<i64>> {
        let dims = d["dimensions"].as_array().filter(|a| !a.is_empty())?;
        dims.iter().map(|x| (x["kind"] == "expr").then(|| x["value"]["value"].as_i64()).flatten()).collect()
    };
    let mut arrays = HashMap::new();
    for e in &protected {
        if let (Ok(g), Some(x)) = (galec_name(&e["decl"]["name"]), extents(&e["decl"])) {
            arrays.insert(format!("s:{g}"), x);
        }
    }
    for (g, l) in &local_decls {
        if let Some(x) = extents(l) {
            arrays.insert(format!("l:{g}"), x);
        }
    }
    let split = scalarize(&mut [&mut startup, &mut recal, &mut step], &arrays);
    let elements = |key: String, d: &V| -> Option<Vec<V>> {
        let at = split.get(&key)?;
        Some(at.iter().map(|at| {
            let mut d = d.clone();
            let n = format!("{}[{}]", &key[2..], at.iter().map(i64::to_string).collect::<Vec<_>>().join(","));
            d["name"] = serde_json::json!({ "kind": "quoted", "value": [n] });
            d["dimensions"] = V::Array(vec![]);
            d
        }).collect())
    };
    protected = protected.into_iter().flat_map(|e| match galec_name(&e["decl"]["name"]).ok().and_then(|g| elements(format!("s:{g}"), &e["decl"])) {
        Some(ds) => ds.into_iter().map(|d| serde_json::json!({ "kind": e["kind"], "decl": d, "start": null })).collect(),
        None => vec![e],
    }).collect();
    for e in &protected {
        names.add(&galec_name(&e["decl"]["name"])?);
    }
    let mut locals: Vec<(String, String)> = vec![];
    for (g, l) in local_decls {
        for d in elements(format!("l:{g}"), &l).unwrap_or_else(|| vec![l]) {
            let g = galec_name(&d["name"])?;
            names.add(&g);
            locals.push((g, decl_type(&d)?));
        }
    }
    // (what writes what nothing reads after it left out: read after a call are its interface and
    // what the next call, Recalibrate and DoStep, reads before it writes it)
    // (first rumoca's IF TRUE around an equation's statements undone, an IF of two ways folded, a
    // temporary's value set where it goes, a copy's reader reading what it copies, so that the IF's
    // temporary and the copy are read no more)
    // (twice: what a literal decides, worked out, makes copies again)
    let slim = |l: &[V]| {
        let mut l = l.to_vec();
        for _ in 0..2 {
            l = fold(&flatten(&l));
            l.iter_mut().for_each(simplify);
            let mut uses = HashMap::new();
            l.iter().for_each(|w| local_uses(w, &mut uses));
            l = propagate(&coalesce(&l, &uses), &mut HashMap::new());
            l.iter_mut().for_each(simplify);
        }
        l
    };
    // (again while it changes, at most four times: what one leaves out lets an IF fold, a copy go)
    for _ in 0..4 {
        let (s, r, d) = (slim(&startup), slim(&recal), slim(&step));
        let (mut live, _) = carried(&r, &r, &d);
        live.extend(iface.iter().filter_map(|e| galec_name(&e["decl"]["name"]).ok()));
        let d = prune(&d, &mut live);
        let (r, s) = (prune(&r, &mut live.clone()), prune(&s, &mut live));
        let done = (&s, &r, &d) == (&startup, &recal, &step);
        (startup, recal, step) = (s, r, d);
        if done {
            break;
        }
    }
    // (a literal Startup gives a protected variable before naming it otherwise: its start, in its
    // declaration; one no method writes then a constant, a value read of it the literal)
    let names_of: HashSet<String> = protected.iter().filter_map(|e| galec_name(&e["decl"]["name"]).ok()).collect();
    let (mut startup, starts) = starts(&startup, &names_of);
    let mut changed = HashSet::new();
    for l in [&startup, &recal, &step] {
        l.iter().for_each(|w| writes(&w["node"], &mut changed));
    }
    let constants: HashMap<String, V> = starts.iter().map(|(n, v)| (format!("s:{n}"), v.clone())).filter(|(k, _)| !changed.contains(k)).collect();
    for w in startup.iter_mut().chain(recal.iter_mut()).chain(step.iter_mut()) {
        substitute(w, &constants);
        simplify(w);
    }
    // (`x := e; … y := x;` as `y := e;` where nothing else reads x, as a step's state into its
    // previous value)
    let (mut keep, _) = carried(&startup, &recal, &step);
    keep.extend(iface.iter().filter_map(|e| galec_name(&e["decl"]["name"]).ok()));
    let mut uses = HashMap::new();
    for list in [&startup, &recal, &step] {
        list.iter().for_each(|w| var_uses(w, &mut uses));
    }
    let (startup, recal, step) = (retarget(&startup, &uses, &keep), retarget(&recal, &uses, &keep), retarget(&step, &uses, &keep));
    let (read, written) = carried(&startup, &recal, &step);
    let mut used = HashSet::new();
    for list in [&startup, &recal, &step] {
        list.iter().for_each(|s| reads(s, &HashSet::new(), &mut used));
    }
    let protected: Vec<V> = protected.into_iter().filter(|e| galec_name(&e["decl"]["name"]).is_ok_and(|g| used.contains(&g))).collect();
    let mut uses = HashMap::new();
    for list in [&startup, &recal, &step] {
        list.iter().for_each(|w| local_uses(w, &mut uses));
    }
    locals.retain(|(g, _)| uses.contains_key(&format!("l:{g}")));
    // (a Startup that ends as Recalibrate does, as where both work out the same parameters: the
    // rest of it at the first call, then Recalibrate at every one)
    let once = startup.len().checked_sub(recal.len()).filter(|&k| startup[k..].iter().zip(&recal).all(|(a, b)| same(a, b)));
    // (the functions the block still calls, and those they call)
    let mut needed: HashSet<String> = HashSet::new();
    let mut todo: Vec<String> = vec![];
    for list in [&startup, &recal, &step] {
        let mut c = HashMap::new();
        list.iter().for_each(|w| calls(w, &mut c));
        todo.extend(c.into_keys());
    }
    while let Some(g) = todo.pop() {
        if let Some(f) = defs.iter().find(|f| galec_name(&f["name"]).is_ok_and(|n| n == g)).filter(|_| needed.insert(g.clone())) {
            let mut c = HashMap::new();
            calls(&f["statements"], &mut c);
            todo.extend(c.into_keys());
        }
    }
    let mut out_funcs = String::new();
    for f in &defs {
        let g = galec_name(&f["name"])?;
        if !needed.contains(&g) {
            continue;
        }
        let fu = &funcs[&g];
        let (st, names, signals, nan) = (fu.st.clone(), fu.names.clone(), fu.signals, fu.nan);
        let mut p = Printer { names, funcs: &funcs, helpers: &mut helpers, prefix: &fb, temps: vec![], error: signals, called: None, nan };
        let body = p.stmts(&f["statements"], 0)?;
        let mut text = format!("FUNCTION {st} : BOOL\n");
        // (an array input by reference, VAR_IN_OUT: matiec's C takes no array input by value (it
        // copies a VAR_IN_OUT in and back out); a Modelica function does not assign its inputs)
        let (mut outs, mut ins, mut refs) = (String::new(), String::new(), String::new());
        for q in f["parameters"].as_array().into_iter().flatten() {
            let t = decl_type(&q["decl"])?;
            let line = format!("    {} : {t};\n", p.names.get(&galec_name(&q["decl"]["name"])?)?);
            if q["direction"]["kind"] == "output" { outs += &line } else if t.starts_with("ARRAY[") { refs += &line } else { ins += &line }
        }
        if signals {
            outs += "    Error : BOOL;\n";
        }
        if nan {
            outs += "    NanSignal : BOOL;\n";
        }
        for (section, vars) in [("VAR_INPUT", ins), ("VAR_IN_OUT", refs), ("VAR_OUTPUT", outs)] {
            if !vars.is_empty() {
                text += &format!("{section}\n{vars}END_VAR\n");
            }
        }
        let locals: Vec<String> = f["locals"].as_array().into_iter().flatten().map(|l| Ok(format!("    {} : {};\n", p.names.get(&galec_name(&l["name"])?)?, decl_type(l)?))).collect::<R<_>>()?;
        if !locals.is_empty() || !p.temps.is_empty() {
            text += "VAR\n";
            text += &locals.concat();
            text += &p.temps.iter().map(|(n, t)| format!("    {n} : {t};\n")).collect::<String>();
            text += "END_VAR\n";
        }
        if signals {
            text += "Error := FALSE;\n";
        }
        if nan {
            text += "NanSignal := FALSE;\n";
        }
        text += &format!("{body}{st} := TRUE;\nEND_FUNCTION\n\n");
        out_funcs += &text;
    }
    // (the block's NanSignal where a call of it may compare a Real)
    let fb_nan = [&startup, &recal, &step].iter().any(|l| compares(&V::Array(l.to_vec()), &nan));
    let mut p = Printer { names, funcs: &funcs, helpers: &mut helpers, prefix: &fb, temps: vec![], error: true, called: None, nan: fb_nan };
    let start = p.stmts(&V::Array(startup[..once.unwrap_or(startup.len())].to_vec()), 1)?;
    let recal_text = p.stmts(&V::Array(recal.clone()), if once.is_some() { 0 } else { 1 })?;
    let step_text = p.stmts(&V::Array(step.clone()), 0)?;
    let decl = |e: &V, p: &Printer, init: Option<&V>| -> R<String> {
        let n = p.names.get(&galec_name(&e["decl"]["name"])?)?;
        let t = decl_type(&e["decl"])?;
        let real = t.ends_with("LREAL");
        let init = match init.filter(|v| is_literal(v)) {
            Some(v) => format!(" := {}", literal(v, real)?),
            None => String::new(),
        };
        Ok(format!("    {n} : {t}{init};\n"))
    };
    let (mut inputs, mut outputs, mut pars) = (String::new(), String::new(), String::new());
    for e in &iface {
        match e["kind"]["kind"].as_str() {
            Some("input") => inputs += &decl(e, &p, Some(&e["start"]))?,
            Some("output") => outputs += &decl(e, &p, Some(&e["start"]))?,
            _ => {
                let g = galec_name(&e["decl"]["name"])?;
                pars += &decl(e, &p, defaults.get(&g).or(Some(&e["start"])))?;
            }
        }
    }
    let mut vars = String::new();
    for e in &protected {
        vars += &decl(e, &p, galec_name(&e["decl"]["name"]).ok().and_then(|g| starts.get(&g)))?;
    }
    // a failed call (an error signal, a NaN): Error, and the next call starts from the state
    // before it, as GALEC's methods are taken back on a fault (the C's at once). Kept at each call
    // what the next may see of it: what a call reads before it writes it, an output a call does not
    // write on every way; nothing where no failure may follow a write of it (`exposed`): there the
    // failed call ends before it changed what the next one sees
    let mut rollback = Rollback::default();
    let (mut ks, mut kept, mut kept_g): (Vec<String>, Vec<(String, String)>, HashSet<String>) = (vec![], vec![], HashSet::new());
    for e in protected.iter().chain(iface.iter().filter(|e| e["kind"]["kind"] == "output")) {
        let g = galec_name(&e["decl"]["name"])?;
        let n = p.names.get(&g)?;
        let t = decl_type(&e["decl"])?;
        // (a protected one no method writes: what it starts with)
        if e["kind"]["kind"] != "output" && !changed.contains(&format!("s:{g}")) {
            continue;
        }
        if read.contains(&g) || (e["kind"]["kind"] == "output" && !written.contains(&g)) {
            kept.push((n.clone(), t.clone()));
            kept_g.insert(g.clone());
        }
        // (a NaN in a Real it keeps or gives: x <> x; an array's element by element, a loop a
        // dimension. One that a call only compares, a sensor's NaN at an input or one it works out
        // (a root of a negative number), is none: it
        // makes the comparison FALSE, which may change a Boolean's state. GALEC raises its NAN
        // signal there and goes on, as rumoca's C does: the ST's NanSignal, set by `real_comparison`'s
        // check. The manual
        // says so.)
        if !read.contains(&g) && e["kind"]["kind"] != "output" {
            continue;
        }
        if t == "LREAL" {
            rollback.nan_terms.push(format!("({n} <> {n})"));
        } else if let Some(ext) = t.strip_prefix("ARRAY[").and_then(|r| r.strip_suffix("] OF LREAL")) {
            let ns: Vec<&str> = ext.split(", ").filter_map(|d| d.strip_prefix("1..")).collect();
            while ks.len() < ns.len() {
                ks.push(p.temp("k", "DINT".into()));
            }
            let at = format!("{n}[{}]", ks[..ns.len()].join(", "));
            let ind = indent(ns.len());
            let mut s = format!("{ind}IF {at} <> {at} THEN\n{ind}    Error := TRUE;\n{ind}END_IF;\n");
            for (j, (k, m)) in ks.iter().zip(&ns).enumerate().rev() {
                s = format!("{0}FOR {k} := 1 TO {m} DO\n{s}{0}END_FOR;\n", indent(j));
            }
            rollback.nan += &s;
        }
    }
    // (Initialized where Startup has more than Recalibrate, set at the call's end: a failed first
    // call's Startup runs again)
    let init = if once.is_some() { !start.is_empty() } else { !start.is_empty() || !recal_text.is_empty() };
    let failing = |a: &[V], b: &[V]| {
        let mut dirty = false;
        exposed(a, &kept_g, &funcs, &mut dirty) || exposed(b, &kept_g, &funcs, &mut dirty)
    };
    if failing(&startup, &step) || failing(&recal, &step) || !rollback.nan_terms.is_empty() || !rollback.nan.is_empty() {
        let first = init.then(|| (initialized.clone(), "BOOL".to_string()));
        for (n, t) in first.into_iter().chain(kept) {
            let b = p.names.fresh(&format!("before_{n}"));
            vars += &format!("    {b} : {t};\n");
            rollback.restore_lines += &format!("    {n} := {b};\n");
            rollback.keep += &format!("{b} := {n};\n");
        }
    }
    rollback.finish();
    // (an array among them kept in the block, VAR: not set to zero at each call, and matiec's C has no
    // start for an array of VAR_TEMP; each is set before it is read)
    let mut temps = String::new();
    for (n, t) in locals.iter().map(|(g, t)| Ok((p.names.get(g)?, t.clone()))).collect::<R<Vec<_>>>()?.into_iter().chain(p.temps.iter().cloned()) {
        if t.starts_with("ARRAY[") { vars += &format!("    {n} : {t};\n") } else { temps += &format!("    {n} : {t};\n") }
    }
    // (an input's, output's or parameter's name ST takes otherwise: said)
    let renamed: Vec<String> = iface.iter().filter_map(|e| galec_name(&e["decl"]["name"]).ok()).filter_map(|g| {
        let n = p.names.get(&g).ok()?;
        (n != ident(&g)).then(|| format!("{g} is {n}"))
    }).collect();
    let mut text = String::new();
    text += &format!("(* {about}\n   Generated by fabelica from rumoca's GALEC algorithm code (eFMI). Call {fb} once a cycle of {} s (Ts):\n   a cyclic task of that period. Its parameters are inputs with their defaults: set them in the call\n   or before it; changed while it runs, what depends on them follows. Error: this call failed (an\n   error signal: an index out of range; a NaN in what it keeps or gives; one it only compares is\n   none): its outputs are not to be trusted, and the next call starts from the state before it.{}{}\n\n   {NO_WARRANTY}\n\n   {FREE_TO_USE} *)\n\n", real(cycle)?,
        if fb_nan { "\n   NanSignal: a comparison or a conversion to an integer of this call had a NaN operand, a broken\n   sensor's say: the comparison was false, the conversion 0, and the call went on (GALEC's NAN signal,\n   as the exported C raises it)." } else { "" },
        if renamed.is_empty() { String::new() } else { format!("\n   Named otherwise here (a keyword of ST's, or a name taken): {}.", renamed.join(", ")) });
    for h in helpers.values() {
        text += h;
        text += "\n";
    }
    text += &out_funcs;
    text += &format!("FUNCTION_BLOCK {fb}\nVAR_INPUT\n{inputs}");
    if !pars.is_empty() {
        text += &format!("    (* parameters *)\n{pars}");
    }
    if init {
        vars += &format!("    {initialized} : BOOL;\n");
    }
    text += &format!("END_VAR\nVAR_OUTPUT\n{outputs}    Error : BOOL;\n{}END_VAR\n", if fb_nan { "    NanSignal : BOOL;\n" } else { "" });
    if !vars.is_empty() {
        text += &format!("VAR\n{vars}END_VAR\n");
    }
    if !temps.is_empty() {
        text += &format!("VAR_TEMP\n{temps}END_VAR\n");
    }
    // (Startup at the first call, Recalibrate after it; or what Startup has before Recalibrate at
    // the first, then Recalibrate at every call. ST takes no empty branch.)
    let methods = match (once.is_some(), start.is_empty(), recal_text.is_empty()) {
        (true, true, _) => recal_text,
        (true, false, _) => format!("IF NOT {initialized} THEN\n{start}END_IF;\n{recal_text}"),
        (false, true, true) => String::new(),
        (false, true, false) => format!("IF {initialized} THEN\n{recal_text}END_IF;\n"),
        (false, false, true) => format!("IF NOT {initialized} THEN\n{start}END_IF;\n"),
        (false, false, false) => format!("IF NOT {initialized} THEN\n{start}ELSE\n{recal_text}END_IF;\n"),
    };
    let set = if init { format!("{initialized} := TRUE;\n") } else { String::new() };
    text += &format!("{}Error := FALSE;\n{}{}{methods}{step_text}{set}{}END_FUNCTION_BLOCK\n", rollback.restore, if fb_nan { "NanSignal := FALSE;\n" } else { "" }, rollback.keep, rollback.nan);
    Ok(named_arrays(&text, &fb))
}

/// `st` with each array type declared once by a name of its own (`<fb>_ARRAY_LREAL_2x3`), each in a
/// TYPE of its own before its first unit: IEC 61131-3 gives each anonymous `ARRAY[…] OF …` a type of its own,
/// so a strict compiler refuses one passed to a function's parameter of the same spelling.
fn named_arrays(st: &str, fb: &str) -> String {
    let mut types: Vec<(String, String)> = vec![];
    let mut out = String::new();
    let mut rest = st;
    while let Some(k) = rest.find("ARRAY[") {
        let Some(len) = rest[k..].find("] OF ").map(|e| e + 5) else { break };
        let base: String = rest[k + len..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let ty = &rest[k..k + len + base.len()];
        let dims: Vec<String> = rest[k + 6..k + len - 5].split(", ").map(|d| d.strip_prefix("1..").map_or_else(|| d.replace("..", "to"), String::from)).collect();
        let name = format!("{fb}_ARRAY_{base}_{}", dims.join("x"));
        if !types.iter().any(|t| t.0 == name) {
            types.push((name.clone(), ty.to_string()));
        }
        out += &rest[..k];
        out += &name;
        rest = &rest[k + len + base.len()..];
    }
    out += rest;
    if types.is_empty() {
        return out;
    }
    // (each a TYPE of its own, as an IDE keeps a data type: one object each)
    let block: String = types.iter().map(|(n, t)| format!("TYPE {n} : {t};\nEND_TYPE\n\n")).collect();
    // (after the header's comment, before the first unit)
    let at = out.find("*)\n\n").map_or(0, |k| k + 4);
    out.insert_str(at, &block);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_st_identifiers() {
        let mut n = Names::with(&[]);
        assert_eq!(n.add("previous(x)"), "previous_x");
        assert_eq!(n.add("rumoca.tmp.clocked0.shift.y.call43.result1"), "rumoca_tmp_clocked0_shift_y_call43_result1");
        assert_eq!(n.add("On"), "On2", "a keyword");
        assert_eq!(n.add("Phi"), "Phi2", "gcc's __PHI, once matiec's C");
        assert_eq!(n.add("y"), "y");
        assert_eq!(n.add("Y"), "Y2", "case aside, taken");
        assert_eq!(n.add("__x"), "x");
        assert_eq!(n.add("1st"), "v1st");
        assert_eq!(n.add("y"), "y", "the same name again: the same identifier");
    }

    /// A function's loop over i beside its input i: the loop's own name (one i, the input, would
    /// be declared twice and overwritten). (The function has an error signal, so that it is not
    /// put in place of its call.)
    #[test]
    fn a_loop_has_its_own_iterator() {
        let name = |n: &str| serde_json::json!({ "kind": "ident", "value": n });
        let int = |n: &str| serde_json::json!({ "dimensions": [], "name": name(n), "ty": { "kind": "primitive", "value": { "kind": "integer" } } });
        let iref = |n: &str| serde_json::json!({ "kind": "ref", "scalar": { "kind": "integer" }, "extents": [], "value": { "kind": "local", "value": { "name": name(n), "subscripts": [] } } });
        let lit = |v: i64| serde_json::json!({ "kind": "integer", "scalar": { "kind": "integer" }, "extents": [], "value": v });
        let assign = |t: &str, e: serde_json::Value| serde_json::json!({ "node": { "kind": "assignment", "value": { "target": { "kind": "local", "scalar": { "kind": "integer" }, "value": { "name": name(t), "subscripts": [] } }, "value": e } } });
        let call = serde_json::json!({ "node": { "kind": "call", "value": { "function": name("count"), "arguments": [lit(2)] } } });
        let f = serde_json::json!({
            "name": name("count"), "kind": { "kind": "stateless" }, "signals": [name("e")], "locals": [],
            "parameters": [{ "decl": int("i"), "direction": { "kind": "input" } }, { "decl": int("y"), "direction": { "kind": "output" } }],
            "statements": [assign("y", iref("i")), { "node": { "kind": "for", "value": { "iterator": name("i"), "start": lit(1), "stop": lit(3), "step": null,
                "body": [assign("y", serde_json::json!({ "kind": "binary", "scalar": { "kind": "integer" }, "extents": [], "value": { "op": { "kind": "add" }, "lhs": iref("y"), "rhs": iref("i") } }))] } } }],
        });
        let ac = serde_json::json!({ "package": { "block": {
            "name": name("B"), "interface": [], "protected": [], "compartments": [], "protected_functions": [f], "public_functions": [],
            "startup": { "locals": [], "statements": [] }, "recalibrate": { "locals": [], "statements": [] }, "do_step": { "locals": [], "statements": [call] },
        } } });
        let st = structured_text(&ac, "B", 0.1, "B").unwrap();
        let func = &st[st.find("FUNCTION B_count").unwrap()..st.find("END_FUNCTION\n").unwrap()];
        assert!(func.contains("    i : DINT;\n") && func.contains("    i2 : DINT;\n") && func.contains("FOR i2 := 1 TO 3 DO\n    y := (y + i2);") && func.contains("y := i;"), "{func}");
    }

    /// A small function in place keeps its names apart from its caller's: its input i beside its
    /// loop over i, called in the block's own loop over i with u[i]. o[k] is u[k] + 1 + 2 + 3.
    #[test]
    fn a_function_in_place_keeps_its_names_apart() {
        let name = |n: &str| serde_json::json!({ "kind": "ident", "value": n });
        let int = |n: &str, dims: usize| serde_json::json!({ "dimensions": if dims > 0 { serde_json::json!([{ "kind": "expr", "value": { "kind": "integer", "value": dims } }]) } else { serde_json::json!([]) }, "name": name(n), "ty": { "kind": "primitive", "value": { "kind": "integer" } } });
        let lref = |n: &str| serde_json::json!({ "kind": "ref", "scalar": { "kind": "integer" }, "extents": [], "value": { "kind": "local", "scalar": { "kind": "integer" }, "extents": [], "value": { "name": name(n), "subscripts": [] } } });
        let state = |n: &str, sub: V| serde_json::json!({ "kind": "state", "scalar": { "kind": "integer" }, "extents": [], "value": [{ "name": name(n), "subscripts": [sub] }] });
        let lit = |v: i64| serde_json::json!({ "kind": "integer", "scalar": { "kind": "integer" }, "extents": [], "value": v });
        let assign = |t: &str, e: V| serde_json::json!({ "node": { "kind": "assignment", "value": { "target": { "kind": "local", "scalar": { "kind": "integer" }, "extents": [], "value": { "name": name(t), "subscripts": [] } }, "value": e } } });
        let add = |a: V, b: V| serde_json::json!({ "kind": "binary", "scalar": { "kind": "integer" }, "extents": [], "value": { "op": { "kind": "add" }, "lhs": a, "rhs": b } });
        let f = serde_json::json!({
            "name": name("count"), "kind": { "kind": "stateless" }, "signals": [], "locals": [],
            "parameters": [{ "decl": int("i", 0), "direction": { "kind": "input" } }, { "decl": int("y", 0), "direction": { "kind": "output" } }],
            "statements": [assign("y", lref("i")), { "node": { "kind": "for", "value": { "iterator": name("i"), "start": lit(1), "stop": lit(3), "step": null,
                "body": [assign("y", add(lref("y"), lref("i")))] } } }],
        });
        let u = serde_json::json!({ "kind": "ref", "scalar": { "kind": "integer" }, "extents": [], "value": state("u", lref("i")) });
        let call = serde_json::json!({ "node": { "kind": "multi_assignment", "value": { "targets": [state("o", lref("i"))], "call": { "function": name("count"), "arguments": [u] } } } });
        let zeros = serde_json::json!({ "kind": "array", "value": [lit(0), lit(0)] });
        let ac = serde_json::json!({ "package": { "block": {
            "name": name("B"), "protected": [], "compartments": [], "protected_functions": [f], "public_functions": [],
            "interface": [{ "kind": { "kind": "input" }, "decl": int("u", 2), "start": zeros }, { "kind": { "kind": "output" }, "decl": int("o", 2), "start": zeros }],
            "startup": { "locals": [], "statements": [] }, "recalibrate": { "locals": [], "statements": [] },
            "do_step": { "locals": [], "statements": [{ "node": { "kind": "for", "value": { "iterator": name("i"), "start": lit(1), "stop": lit(2), "step": null, "body": [call] } } }] },
        } } });
        let st = structured_text(&ac, "B", 0.1, "B").unwrap();
        assert!(!st.contains("FUNCTION B_count") && st.contains("FOR i := 1 TO 2 DO\n    count_1_y := u[i];\n    count_1_y := (count_1_y + 1);\n    count_1_y := (count_1_y + 2);\n    count_1_y := (count_1_y + 3);\n    o[i] := count_1_y;\nEND_FOR;"), "{st}");
    }

    /// What the passes leave keeps its values: `t := u + 1; o := -t;` keeps t (GALEC's neg takes a
    /// variable), and `a := y; y := {a[2], a[1]};` swaps y's elements through a temporary, not
    /// element by element into y.
    #[test]
    fn a_negated_read_and_a_swap_keep_their_values() {
        let name = |n: &str| serde_json::json!({ "kind": "ident", "value": n });
        let decl = |n: &str, dims: usize| serde_json::json!({ "dimensions": if dims > 0 { serde_json::json!([{ "kind": "expr", "value": { "kind": "integer", "value": dims } }]) } else { serde_json::json!([]) }, "name": name(n), "ty": { "kind": "primitive", "value": { "kind": "integer" } } });
        let var = |kind: &str, n: &str, subs: Vec<V>, ext: Vec<i64>| {
            let part = serde_json::json!({ "name": name(n), "subscripts": subs });
            serde_json::json!({ "kind": kind, "scalar": { "kind": "integer" }, "extents": ext, "value": if kind == "state" { serde_json::json!([part]) } else { part } })
        };
        let lit = |v: i64| serde_json::json!({ "kind": "integer", "scalar": { "kind": "integer" }, "extents": [], "value": v });
        let read = |r: V| serde_json::json!({ "kind": "ref", "scalar": { "kind": "integer" }, "extents": r["extents"], "value": r });
        let set = |t: V, e: V| serde_json::json!({ "node": { "kind": "assignment", "value": { "target": t, "value": e } } });
        let plus = serde_json::json!({ "kind": "binary", "scalar": { "kind": "integer" }, "extents": [], "value": { "op": { "kind": "add" }, "lhs": read(var("state", "u", vec![], vec![])), "rhs": lit(1) } });
        let neg = serde_json::json!({ "kind": "neg", "scalar": { "kind": "integer" }, "extents": [], "value": var("local", "t", vec![], vec![]) });
        let swap = serde_json::json!({ "kind": "array", "scalar": { "kind": "integer" }, "extents": [2], "value": [read(var("state", "a", vec![lit(2)], vec![])), read(var("state", "a", vec![lit(1)], vec![]))] });
        let zeros = serde_json::json!({ "kind": "array", "value": [lit(0), lit(0)] });
        let ac = serde_json::json!({ "package": { "block": {
            "name": name("B"), "compartments": [], "protected_functions": [], "public_functions": [],
            "protected": [{ "kind": { "kind": "variable" }, "decl": decl("a", 2), "start": zeros }],
            "interface": [{ "kind": { "kind": "input" }, "decl": decl("u", 0), "start": lit(0) }, { "kind": { "kind": "output" }, "decl": decl("o", 0), "start": lit(0) }, { "kind": { "kind": "output" }, "decl": decl("y", 2), "start": zeros }],
            "startup": { "locals": [], "statements": [] }, "recalibrate": { "locals": [], "statements": [] },
            "do_step": { "locals": [decl("t", 0)], "statements": [
                set(var("local", "t", vec![], vec![]), plus), set(var("state", "o", vec![], vec![]), neg),
                set(var("state", "a", vec![], vec![2]), read(var("state", "y", vec![], vec![2]))), set(var("state", "y", vec![], vec![2]), swap)] },
        } } });
        let st = structured_text(&ac, "B", 0.1, "B").unwrap();
        assert!(st.contains("t := (u + 1);\no := (-t);"), "{st}");
        assert!(st.contains("arr[1] := y[2];\narr[2] := y[1];\ny := arr;"), "{st}");
    }

    /// Three things the passes must see: a variable read only as an index into a local array, an
    /// inner loop over an iterator of the outer one's name in a function put in place (2 × (1 + 2
    /// + 3)), and the same small function in Startup and Recalibrate (Recalibrate written once).
    #[test]
    fn what_the_passes_must_see() {
        let name = |n: &str| serde_json::json!({ "kind": "ident", "value": n });
        let int = |n: &str, dims: usize| serde_json::json!({ "dimensions": if dims > 0 { serde_json::json!([{ "kind": "expr", "value": { "kind": "integer", "value": dims } }]) } else { serde_json::json!([]) }, "name": name(n), "ty": { "kind": "primitive", "value": { "kind": "integer" } } });
        let var = |kind: &str, n: &str, subs: Vec<V>| {
            let part = serde_json::json!({ "name": name(n), "subscripts": subs });
            serde_json::json!({ "kind": kind, "scalar": { "kind": "integer" }, "extents": [], "value": if kind == "state" { serde_json::json!([part]) } else { part } })
        };
        let lit = |v: i64| serde_json::json!({ "kind": "integer", "scalar": { "kind": "integer" }, "extents": [], "value": v });
        let read = |r: V| serde_json::json!({ "kind": "ref", "scalar": { "kind": "integer" }, "extents": [], "value": r });
        let set = |t: V, e: V| serde_json::json!({ "node": { "kind": "assignment", "value": { "target": t, "value": e } } });
        let add = |a: V, b: V| serde_json::json!({ "kind": "binary", "scalar": { "kind": "integer" }, "extents": [], "value": { "op": { "kind": "add" }, "lhs": a, "rhs": b } });
        let block = |protected: V, iface: V, funcs: V, startup: V, recal: V, step: V, locals: V| serde_json::json!({ "package": { "block": {
            "name": name("B"), "compartments": [], "protected_functions": funcs, "public_functions": [], "protected": protected, "interface": iface,
            "startup": { "locals": [], "statements": startup }, "recalibrate": { "locals": [], "statements": recal }, "do_step": { "locals": locals, "statements": step } } } });
        let io = serde_json::json!([{ "kind": { "kind": "input" }, "decl": int("u", 0), "start": lit(0) }, { "kind": { "kind": "output" }, "decl": int("y", 0), "start": lit(0) }]);
        // (idx only an index into tmp: still read by the next call, its write kept)
        let idx = || read(var("state", "idx", vec![]));
        let ac = block(serde_json::json!([{ "kind": { "kind": "variable" }, "decl": int("idx", 0), "start": lit(1) }]), io.clone(), serde_json::json!([]),
            serde_json::json!([set(var("state", "idx", vec![]), lit(1))]), serde_json::json!([]),
            serde_json::json!([set(var("local", "tmp", vec![lit(1)]), lit(0)), set(var("local", "tmp", vec![lit(2)]), lit(0)), set(var("local", "tmp", vec![idx()]), read(var("state", "u", vec![]))),
                set(var("state", "y", vec![]), read(var("local", "tmp", vec![lit(1)]))), set(var("state", "idx", vec![]), lit(2))]),
            serde_json::json!([int("tmp", 2)]));
        let st = structured_text(&ac, "B", 0.1, "B").unwrap();
        assert!(st.contains("idx := 2;"), "{st}");
        // (for i in 1:2 loop for i in 1:3 loop s := s + i: the inner i its own)
        let inner = serde_json::json!({ "node": { "kind": "for", "value": { "iterator": name("i"), "start": lit(1), "stop": lit(3), "step": null, "body": [set(var("local", "s", vec![]), add(read(var("local", "s", vec![])), read(var("local", "i", vec![]))))] } } });
        let sum = serde_json::json!({ "name": name("sum"), "kind": { "kind": "stateless" }, "signals": [], "locals": [], "parameters": [{ "decl": int("s", 0), "direction": { "kind": "output" } }],
            "statements": [set(var("local", "s", vec![]), lit(0)), { "node": { "kind": "for", "value": { "iterator": name("i"), "start": lit(1), "stop": lit(2), "step": null, "body": [inner] } } }] });
        let call = |t: &str| serde_json::json!({ "node": { "kind": "multi_assignment", "value": { "targets": [var("state", t, vec![])], "call": { "function": name("sum"), "arguments": [] } } } });
        let ac = block(serde_json::json!([]), io.clone(), serde_json::json!([sum.clone()]), serde_json::json!([]), serde_json::json!([]), serde_json::json!([call("y")]), serde_json::json!([]));
        let st = structured_text(&ac, "B", 0.1, "B").unwrap();
        assert!(st.matches(" + 1)").count() == 2 && st.matches(" + 3)").count() == 2, "{st}");
        // (q := sum() in Startup and Recalibrate: Recalibrate's at every call, no Initialized)
        let ac = block(serde_json::json!([{ "kind": { "kind": "variable" }, "decl": int("q", 0), "start": lit(0) }]), io, serde_json::json!([sum]),
            serde_json::json!([call("q")]), serde_json::json!([call("q")]), serde_json::json!([set(var("state", "y", vec![]), read(var("state", "q", vec![])))]), serde_json::json!([]));
        let st = structured_text(&ac, "B", 0.1, "B").unwrap();
        assert!(!st.contains("Initialized"), "{st}");
    }

    /// `(P) := f(P)` of an array P: f's array input is a VAR_IN_OUT, so its result goes to P
    /// through a temporary after the call, never while f reads P.
    #[test]
    fn a_result_into_an_array_given_goes_through_a_temporary() {
        let name = |n: &str| serde_json::json!({ "kind": "ident", "value": n });
        let arr = |n: &str| serde_json::json!({ "dimensions": [{ "kind": "expr", "value": { "kind": "integer", "value": 2 } }], "name": name(n), "ty": { "kind": "primitive", "value": { "kind": "real" } } });
        let p = serde_json::json!({ "kind": "state", "scalar": { "kind": "real" }, "extents": [2], "value": [{ "name": name("P"), "subscripts": [] }] });
        let local = |n: &str| serde_json::json!({ "kind": "local", "scalar": { "kind": "real" }, "extents": [2], "value": { "name": name(n), "subscripts": [] } });
        let f = serde_json::json!({
            "name": name("next"), "kind": { "kind": "stateless" }, "signals": [name("e")], "locals": [],
            "parameters": [{ "decl": arr("M"), "direction": { "kind": "input" } }, { "decl": arr("N"), "direction": { "kind": "output" } }],
            "statements": [{ "node": { "kind": "assignment", "value": { "target": local("N"), "value": { "kind": "ref", "scalar": { "kind": "real" }, "extents": [2], "value": local("M") } } } }],
        });
        let call = serde_json::json!({ "node": { "kind": "multi_assignment", "value": { "targets": [p.clone()], "call": { "function": name("next"), "arguments": [{ "kind": "ref", "scalar": { "kind": "real" }, "extents": [2], "value": p }] } } } });
        let zeros = serde_json::json!({ "kind": "array", "value": [{ "kind": "real", "value": 0.0 }, { "kind": "real", "value": 0.0 }] });
        let ac = serde_json::json!({ "package": { "block": {
            "name": name("B"), "protected": [], "compartments": [], "protected_functions": [f], "public_functions": [],
            "interface": [{ "kind": { "kind": "output" }, "decl": arr("P"), "start": zeros }],
            "startup": { "locals": [], "statements": [] }, "recalibrate": { "locals": [], "statements": [] },
            "do_step": { "locals": [], "statements": [call] },
        } } });
        let st = structured_text(&ac, "B", 0.1, "B").unwrap();
        assert!(st.contains("B_next(M := P, N => result, Error => failed);") && st.contains("END_IF;\nP := result;"), "{st}");
    }

    /// `(t, k) := f(); best[k] := t;` stays two statements: as `(best[k], k) := f()` the call's
    /// binding would take k before the call.
    #[test]
    fn a_result_goes_where_the_new_index_says() {
        let name = |n: &str| serde_json::json!({ "kind": "ident", "value": n });
        let int = |n: &str, dims: usize| serde_json::json!({ "dimensions": if dims > 0 { serde_json::json!([{ "kind": "expr", "value": { "kind": "integer", "value": dims } }]) } else { serde_json::json!([]) }, "name": name(n), "ty": { "kind": "primitive", "value": { "kind": "integer" } } });
        let local = |n: &str| serde_json::json!({ "kind": "local", "scalar": { "kind": "integer" }, "extents": [], "value": { "name": name(n), "subscripts": [] } });
        let lref = |n: &str| serde_json::json!({ "kind": "ref", "scalar": { "kind": "integer" }, "extents": [], "value": local(n) });
        let lit = |v: i64| serde_json::json!({ "kind": "integer", "scalar": { "kind": "integer" }, "extents": [], "value": v });
        let set = |t: V, e: V| serde_json::json!({ "node": { "kind": "assignment", "value": { "target": t, "value": e } } });
        // (an error signal: not put in place)
        let f = serde_json::json!({
            "name": name("pick"), "kind": { "kind": "stateless" }, "signals": [name("e")], "locals": [],
            "parameters": [{ "decl": int("m", 0), "direction": { "kind": "output" } }, { "decl": int("idx", 0), "direction": { "kind": "output" } }],
            "statements": [set(local("m"), lit(7)), set(local("idx"), lit(2))],
        });
        let best = serde_json::json!({ "kind": "state", "scalar": { "kind": "integer" }, "extents": [], "value": [{ "name": name("best"), "subscripts": [lref("k")] }] });
        let call = serde_json::json!({ "node": { "kind": "multi_assignment", "value": { "targets": [local("t"), local("k")], "call": { "function": name("pick"), "arguments": [] } } } });
        let zeros = serde_json::json!({ "kind": "array", "value": [lit(0), lit(0)] });
        let ac = serde_json::json!({ "package": { "block": {
            "name": name("B"), "protected": [], "compartments": [], "protected_functions": [f], "public_functions": [],
            "interface": [{ "kind": { "kind": "output" }, "decl": int("best", 2), "start": zeros }],
            "startup": { "locals": [], "statements": [] }, "recalibrate": { "locals": [], "statements": [] },
            "do_step": { "locals": [int("t", 0), int("k", 0)], "statements": [call, set(best, lref("t"))] },
        } } });
        let st = structured_text(&ac, "B", 0.1, "B").unwrap();
        assert!(st.contains("m => t, idx => k") && st.contains("best[k] := t;"), "{st}");
    }

    /// A failed call is taken back only where it may fail after it wrote what the next call reads:
    /// an Integer of a Real after a write of x, not before it, not in x's own assignment; a write
    /// in an IF's branch counts.
    #[test]
    fn a_failure_after_a_write_is_taken_back() {
        let name = |n: &str| serde_json::json!({ "kind": "quoted", "value": [n] });
        let set = |t: &str, e: V| serde_json::json!({ "node": { "kind": "assignment", "value": { "target": { "kind": "state", "scalar": { "kind": "integer" }, "value": [{ "name": name(t), "subscripts": [] }] }, "value": e } } });
        let one = serde_json::json!({ "kind": "integer", "scalar": { "kind": "integer" }, "extents": [], "value": 1 });
        let u = serde_json::json!({ "kind": "ref", "scalar": { "kind": "real" }, "extents": [], "value": { "kind": "state", "value": [{ "name": name("u"), "subscripts": [] }] } });
        let int = serde_json::json!({ "kind": "call", "scalar": { "kind": "integer" }, "extents": [], "value": { "function": name("integer"), "arguments": [u] } });
        let cond = serde_json::json!({ "kind": "expression", "value": { "kind": "bool", "value": true, "scalar": { "kind": "boolean" }, "extents": [] } });
        let branch = serde_json::json!({ "node": { "kind": "if", "value": { "branches": [{ "condition": cond, "body": [set("x", one.clone())] }], "else_body": null } } });
        let kept: HashSet<String> = ["x".to_string()].into();
        let funcs = HashMap::new();
        let taken = |l: &[V]| exposed(l, &kept, &funcs, &mut false);
        assert!(taken(&[set("x", one.clone()), set("y", int.clone())]));
        assert!(!taken(&[set("y", int.clone()), set("x", one.clone())]));
        assert!(!taken(&[set("x", int.clone())]));
        assert!(!taken(&[set("z", one.clone()), set("y", int.clone())]), "z is not kept");
        assert!(taken(&[branch, set("y", int)]));
    }

    #[test]
    fn reals_have_their_point() {
        assert_eq!(real(1.0).unwrap(), "1.0");
        assert_eq!(real(0.1).unwrap(), "0.1");
        assert_eq!(real(1e-6).unwrap(), "1.0E-6");
        assert_eq!(real(-2.5e10).unwrap(), "-25000000000.0");
        assert_eq!(real(1.5e300).unwrap(), "1.5E300");
        assert!(real(f64::NAN).is_err());
        // (in an expression one beyond REAL's range a number within it times a power of two, exact)
        for v in [f64::MIN_POSITIVE, 1.0E300, -1.0E-60, 1.0E60, -3.4E38, 5e-324, -1e-310, f64::MAX, -f64::MAX] {
            let s = real_expr(v).unwrap();
            let (m, e) = s.strip_prefix('(').and_then(|s| s.strip_suffix("))")).and_then(|s| s.split_once(" * EXPT(LREAL#2.0, ")).unwrap_or_else(|| panic!("{v}: {s}"));
            let (m, e): (f64, i32) = (m.parse().unwrap(), e.parse().unwrap());
            assert!((1.0..2.0).contains(&m.abs()) && m * 2f64.powi(e / 2) * 2f64.powi(e - e / 2) == v, "{v}: {s}");
        }
        assert_eq!(real_expr(0.25).unwrap(), "0.25");
        assert_eq!(real_expr(f64::MAX).unwrap(), "(1.9999999999999998 * EXPT(LREAL#2.0, 1023))");
    }

    /// A matrix's initial value flat, as ST takes one.
    #[test]
    fn a_matrix_literal_is_flat() {
        let r = |v: f64| serde_json::json!({ "kind": "real", "value": v });
        let m = serde_json::json!({ "kind": "array", "value": [{ "kind": "array", "value": [r(0.0), r(50.0)] }, { "kind": "array", "value": [r(50.0), r(100.0)] }] });
        assert_eq!(literal(&m, true).unwrap(), "[0.0, 50.0, 50.0, 100.0]");
    }
}
