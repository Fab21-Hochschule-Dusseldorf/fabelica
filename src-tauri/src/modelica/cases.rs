//! A model's tests (`fabelica --mo-test tests.json`, fabelica#29): cases, each a model run with
//! its inputs and parameters and the values it should have at given times, or the verdicts its
//! requirement blocks should get, passed or not, with points. A case's model that does not compile
//! or run fails that case, not the others.

use super::*;
use serde_json::{json, Value};

/// The cases of the test file `file` (docs/reference/command-line.md: its form), one after the
/// other, as JSON: each passed or not, with its checks' values and what stopped it; the points
/// got of all. `open`: a model file as a window has it, its text unsaved (the Tests tab); `curves`:
/// each check's expression over the run too, for a plot. Err: a file that is no test file (not
/// JSON, no cases).
pub fn run_tests(file: &std::path::Path, libs: &[std::path::PathBuf], open: Option<(&std::path::Path, &str)>, curves: bool) -> Result<Value, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let spec: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let cases = spec.get("tests").and_then(Value::as_array).ok_or_else(|| format!("{}: no \"tests\", the list of its cases", file.display()))?;
    let dir = file.parent().unwrap_or(std::path::Path::new("."));
    // (a file's own defaults, else these: the tolerances, a case's time limit in s)
    let (rel, abs, limit) = (number(&spec, "rel", 1e-3), number(&spec, "abs", 1e-6), number(&spec, "timeout", 60.0));
    let (mut got, mut of, mut passed) = (0.0, 0.0, 0);
    let mut out = vec![];
    for (k, c) in cases.iter().enumerate() {
        let name = c.get("name").and_then(Value::as_str).map_or_else(|| format!("case {}", k + 1), String::from);
        let points = number(c, "points", 1.0);
        let started = std::time::Instant::now();
        let (checks, error) = match case(c, dir, libs, open, curves, number(c, "rel", rel), number(c, "abs", abs), number(c, "timeout", limit)) {
            Ok(r) => r,
            Err(e) => (vec![], Some(e)),
        };
        let ok = error.is_none() && !checks.is_empty() && checks.iter().all(|c| c["passed"] == true);
        of += points;
        if ok {
            got += points;
            passed += 1;
        }
        let mut o = json!({ "name": name, "points": if ok { points } else { 0.0 }, "of": points, "passed": ok, "seconds": (started.elapsed().as_secs_f64() * 10.0).round() / 10.0, "checks": checks });
        if let Some(e) = error {
            o["error"] = e.into();
        }
        out.push(o);
    }
    Ok(json!({ "points": got, "of": of, "passed": passed, "failed": cases.len() - passed, "tests": out }))
}

fn number(v: &Value, key: &str, or: f64) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(or)
}

/// One case: its checks, and what stopped its run before its end (an error, its time limit). Err:
/// a case that cannot run (no model, a model that does not compile, a name that is no input).
#[allow(clippy::too_many_arguments)]
fn case(c: &Value, dir: &std::path::Path, libs: &[std::path::PathBuf], open: Option<(&std::path::Path, &str)>, curves: bool, rel: f64, abs: f64, limit: f64) -> Result<(Vec<Value>, Option<String>), String> {
    let model = c.get("model").and_then(Value::as_str).ok_or("no \"model\": the .mo file it runs, beside the test file")?;
    let path = dir.join(model);
    // (the window's model as it has it, saved or not; the others as saved)
    let same = |a: &std::path::Path, b: &std::path::Path| a.canonicalize().ok().is_some_and(|x| b.canonicalize().is_ok_and(|y| x == y));
    let src = match open.filter(|(p, _)| same(p, &path)) {
        Some((_, text)) => text.to_string(),
        None => decode(&std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?),
    };
    // (inputs as --set: an expression of time, or a number; parameters as --param: a number)
    let inputs = c.get("set").and_then(Value::as_object).map_or_else(Vec::new, |o| o.iter().map(|(n, v)| (n.clone(), v.as_str().map_or_else(|| v.to_string(), String::from))).collect());
    let params = c.get("param").and_then(Value::as_object).map_or_else(|| Ok(vec![]), |o| o.iter().map(|(n, v)| v.as_f64().map(|x| (n.clone(), x)).ok_or_else(|| format!("param {n}: a number"))).collect::<Result<Vec<_>, String>>())?;
    let expect = c.get("expect").and_then(Value::as_array).filter(|e| !e.is_empty());
    let ck = c.get("check").and_then(Value::as_object);
    let reqs = c.get("requirements");
    if expect.is_none() && ck.is_none() && reqs.is_none() {
        return Err("no \"expect\", \"check\" nor \"requirements\": what it checks".into());
    }
    let mut checks = vec![];
    // (its model's check, without a run: counts as they should be, problems absent or present)
    if let Some(ck) = ck {
        let got = check_json(&src, path.parent(), libs);
        for (key, want) in ck {
            match (key.as_str(), want) {
                ("absent" | "present", Value::Array(texts)) => {
                    for t in texts.iter().filter_map(Value::as_str) {
                        let n = got["problems"].as_array().map_or(0, |ps| ps.iter().filter(|p| p["message"].as_str().is_some_and(|m| m.contains(t))).count());
                        let (ok, value) = if key == "absent" { (n == 0, 0) } else { (n > 0, 1) };
                        checks.push(json!({ "expr": format!("check: {key} \"{t}\""), "value": value, "actual": n, "passed": ok }));
                    }
                }
                (_, Value::Number(w)) => {
                    let actual = got[key.as_str()].as_f64();
                    let ok = actual.is_some_and(|a| Some(a) == w.as_f64());
                    let mut o = json!({ "expr": format!("check: {key}"), "value": w, "actual": actual, "passed": ok });
                    if actual.is_none() {
                        o["error"] = got["problems"].as_array().and_then(|p| p.first()).and_then(|p| p["message"].as_str()).unwrap_or("no such count").into();
                    }
                    checks.push(o);
                }
                _ => return Err(format!("check {key}: a number (equations, unknowns, states, errors, warnings) or a list of texts (absent, present)")),
            }
        }
    }
    if expect.is_none() && reqs.is_none() {
        return Ok((checks, None));
    }
    let given = Given { inputs, params, limit: Some(limit), ..Default::default() };
    // (its run to "stop", where given, in its experiment's StopTime's place: a counterexample past it)
    let src = match c.get("stop") {
        Some(v) => run_to(&src, v.as_f64().filter(|t| t.is_finite()).ok_or("stop: the run's end, a number of seconds")?)?,
        None => src,
    };
    let (id, _, _, stopped) = run_to_end_given(&load(&src), path.parent(), libs, &given)?;
    for e in expect.into_iter().flatten() {
        let expr = e.get("expr").and_then(Value::as_str).ok_or("an expect without \"expr\"")?;
        let want = e.get("value").and_then(Value::as_f64).ok_or_else(|| format!("{expr}: no \"value\", the number it should be"))?;
        let (r, a) = (number(e, "rel", rel), number(e, "abs", abs));
        // (at "at", else the run's end; past where the run stopped: none)
        let at = e.get("at").and_then(Value::as_f64);
        let traced = trace(expr, id, None);
        let actual: Result<(f64, f64), String> = match &traced {
            None => Err("no run".into()),
            Some(Err(x)) => Err(x.clone()),
            Some(Ok((x, y))) => {
                let end = x.last().copied().unwrap_or(0.0);
                let t = at.unwrap_or(end);
                if t > end + 1e-9 {
                    Err(format!("the run ended at {end} s"))
                } else {
                    Ok((t, y[x.partition_point(|s| *s < t - 1e-9).min(y.len().saturating_sub(1))]))
                }
            }
        };
        let ok = actual.as_ref().is_ok_and(|(_, v)| (v - want).abs() <= a + r * want.abs());
        let mut o = json!({ "at": actual.as_ref().map_or(at, |(t, _)| Some(*t)), "expr": expr, "value": want, "actual": actual.as_ref().ok().map(|(_, v)| *v), "passed": ok });
        if let Err(x) = actual {
            o["error"] = x.into();
        }
        // (for a plot: at most some 600 of its points)
        if let (true, Some(Ok((x, y)))) = (curves, &traced) {
            let k = x.len().div_ceil(600).max(1);
            let pick = |v: &Vec<f64>| v.iter().step_by(k).chain(v.last().filter(|_| (v.len() - 1) % k != 0)).copied().collect::<Vec<f64>>();
            o["curve"] = json!({ "t": pick(x), "y": pick(y) });
        }
        checks.push(o);
    }
    if let Some(r) = reqs {
        checks.extend(requirement_checks(r, &requirement_verdicts(id).unwrap_or_default())?);
    }
    Ok((checks, stopped))
}

/// A case's `requirements`, checked against its run's verdicts: "hold" (each requirement holds),
/// "not violated" (none is violated: one not tested passes), or each named one's verdict, `{"settled":
/// "holds", "reserve": "violated"}` ("not violated" there too: a counterexample's case, the model must not
/// come back to it). One check each; a model without requirements fails the first two.
fn requirement_checks(want: &Value, verdicts: &[Verdict]) -> Result<Vec<Value>, String> {
    let check = |inst: &str, value: &str, got: Option<&Verdict>, ok: bool| {
        let mut o = json!({ "at": got.and_then(|v| v.at), "expr": format!("requirement {inst}"), "value": value, "actual": got.map(|v| v.verdict), "passed": ok });
        match got {
            None => o["error"] = "no such requirement block".into(),
            Some(v) if !ok && !v.detail.is_empty() => o["error"] = format!("{}: {}", v.verdict, v.detail).into(),
            _ => {}
        }
        o
    };
    // ("hold", "not violated": over the requirements, an assumption not met failing "not violated" too; one
    // of assumptions alone has none)
    let reqs: Vec<&Verdict> = verdicts.iter().filter(|v| v.kind != "Assumption").collect();
    let unmet_by = verdicts.iter().find(|v| v.kind == "Assumption" && v.verdict == "not met");
    let unmet = unmet_by.is_some();
    let all = |value: &str, ok: &dyn Fn(&str) -> bool| match &reqs[..] {
        [] => vec![json!({ "at": null, "expr": "requirements", "value": value, "actual": null, "passed": false, "error": "the model has no requirement blocks" })],
        vs => vs.iter().map(|v| check(&v.inst, value, Some(*v), ok(v.verdict))).collect(),
    };
    // (a check failed by an assumption not met: said so, its row naming it)
    let said = |mut rows: Vec<Value>| {
        if let Some(a) = unmet_by {
            for r in rows.iter_mut().filter(|r| r["passed"] == false && r["error"].is_null()) {
                r["error"] = format!("the assumption {} not met at {} s: the run outside the claim", a.inst, num(a.at.unwrap_or(f64::NAN))).into();
            }
        }
        rows
    };
    const KINDS: [&str; 4] = ["holds", "violated", "not tested", "not met"];
    match want {
        Value::String(s) if s == "hold" => Ok(all("holds", &|v| v == "holds")),
        // (an assumption not met: the run outside the claim, no check of the requirements, as --verify has it)
        Value::String(s) if s == "not violated" => Ok(said(all("not violated", &|v| v != "violated" && !unmet))),
        Value::Object(o) => o.iter().map(|(inst, w)| match w.as_str().filter(|w| KINDS.contains(w) || *w == "not violated") {
            Some(w) => {
                let got = verdicts.iter().find(|v| v.inst == *inst);
                Ok(said(vec![check(inst, w, got, got.is_some_and(|v| if w == "not violated" { v.verdict != "violated" && v.verdict != "not met" && !unmet } else { v.verdict == w }))]).remove(0))
            }
            None => Err(format!("requirements {inst}: \"holds\", \"violated\", \"not tested\", \"not violated\" or (an assumption) \"not met\"")),
        }).collect(),
        _ => Err("requirements: \"hold\", \"not violated\", or each requirement's verdict by its name ({\"settled\": \"holds\"})".into()),
    }
}
