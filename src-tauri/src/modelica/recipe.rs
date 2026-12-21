//! A recipe in a PEA's diagram: a sequence with ServiceSteps (Fabelica.Automation.Sequence), each
//! connected to the procedure it calls (a Procedure's Call[i]). The steps call in the POL's place;
//! their Values, the procedure's parameters' by name, are found by the connections there are (step
//! to procedure, procedure to its parameters) and given to the parameters for a run as the POL gives
//! them (VExt, applied while the step is active). A service's configuration parameters are no
//! recipe's (VDI/VDE/NAMUR 2658-4, 2022-10, 6.2.4: the procedure parameters are recipe-relevant).

use super::*;

const SERVICE_STEP: &str = "Fabelica.Automation.Sequence.ServiceStep";

/// The ends connected to `end` (through others too: `a.p` to `b.p`, `b.p` to `c.p`), `end` not.
fn joined(items: &[Item], end: &str) -> Vec<String> {
    let (mut seen, mut todo) = (vec![end.to_string()], vec![end.to_string()]);
    while let Some(e) = todo.pop() {
        for it in items {
            let Item::Conn { a, b, .. } = it else { continue };
            for (x, y) in [(a, b), (b, a)] {
                if *x == e && !seen.contains(y) {
                    seen.push(y.clone());
                    todo.push(y.clone());
                }
            }
        }
    }
    seen.remove(0);
    seen
}

/// A step's procedure, by its Service's connection to a procedure's `Call[i]`.
pub(super) fn procedure_of(items: &[Item], step: &str) -> Option<String> {
    joined(items, &format!("{step}.Service")).into_iter().find_map(|e| e.split_once(".Call").map(|(p, _)| p.to_string()))
}

/// The service parameters by name at `port` (a procedure's Parameters, a service's Configuration).
/// (name, class)
fn parameters_at(items: &[Item], lib: &MoLib, scope: &str, port: &str) -> Vec<(String, String)> {
    let ends = joined(items, port);
    let class = |inst: &str| items.iter().find_map(|it| match it {
        Item::Sym { sym, attrs, .. } if attrs.get("InstName").is_some_and(|n| n == inst) => lib.resolve(scope, sym),
        _ => None,
    });
    ends.iter().filter_map(|e| e.strip_suffix(".Owner")).filter_map(|p| class(p).filter(|c| c.ends_with("ServParam")).map(|c| (p.to_string(), c))).collect()
}

/// A ServiceStep's Values (`"TargetLevel = 1.2, Slow = true"`, the string's contents) as (name, value).
pub(super) fn values(mods: &str) -> Vec<(String, String)> {
    let Some((_, v)) = linearize::modifier_values(mods).into_iter().find(|(k, _)| k == "Values") else { return vec![] };
    let v = v.trim().trim_matches('"');
    v.split(',').filter(|p| !p.trim().is_empty()).map(|p| match p.split_once('=') {
        Some((n, x)) => (n.trim().to_string(), x.trim().to_string()),
        None => (p.trim().to_string(), String::new()),
    }).collect()
}

/// The diagram's ServiceSteps: (instance, modifiers).
pub(super) fn service_steps(items: &[Item], lib: &MoLib, scope: &str) -> Vec<(String, String)> {
    items.iter().filter_map(|it| match it {
        Item::Sym { sym, attrs, .. } if lib.resolve(scope, sym).as_deref() == Some(SERVICE_STEP) => Some((attrs.get("InstName").cloned().unwrap_or_default(), attrs.get("Modifiers").cloned().unwrap_or_default())),
        _ => None,
    }).collect()
}

/// The recipe's values given to its procedures' parameters for a run, as the POL gives them: VExt
/// the active step's value, applied while it is active. A name that is no parameter of the step's
/// procedure, or a value that is none: refused, said where.
pub(super) fn give_values(items: &mut [Item], lib: &MoLib, scope: &str) -> Result<(), String> {
    let steps = service_steps(items, lib, scope);
    // (each parameter: the steps that set it, each with its value)
    let mut set: Vec<(String, Vec<(String, String)>)> = vec![];
    for (step, mods) in &steps {
        let vals = values(mods);
        if vals.is_empty() {
            continue;
        }
        let Some(proc) = procedure_of(items, step) else {
            return Err(format!("{step}: its Values ({}) are its procedure's parameters', but its Service is connected to no procedure (a Procedure's Call[i])", vals.iter().map(|v| v.0.as_str()).collect::<Vec<_>>().join(", ")));
        };
        let pars = parameters_at(items, lib, scope, &format!("{proc}.Parameters"));
        let service = joined(items, &format!("{proc}.Service")).into_iter().find_map(|e| e.split_once(".Procedures").map(|(s, _)| s.to_string()));
        let config = service.as_ref().map(|s| parameters_at(items, lib, scope, &format!("{s}.Configuration"))).unwrap_or_default();
        for (name, v) in vals {
            let Some((_, cls)) = pars.iter().find(|p| p.0 == name) else {
                if config.iter().any(|p| p.0 == name) {
                    return Err(format!("{step}: its Values name {name}, a configuration parameter of {}: a recipe gives its procedures' parameters alone (VDI/VDE/NAMUR 2658-4, 6.2.4), so make {name} a parameter of {proc} (its Owner to {proc}.Parameters)", service.as_deref().unwrap_or("its service")));
                }
                let known: Vec<&str> = pars.iter().map(|p| p.0.as_str()).collect();
                return Err(format!("{step}: its Values name {name}, which is no parameter of its procedure {proc} (its parameters: {})", if known.is_empty() { "none".into() } else { known.join(", ") }));
            };
            let ok = match cls.rsplit('.').next().unwrap_or("") {
                "BinServParam" => matches!(v.as_str(), "true" | "false"),
                "DIntServParam" => v.parse::<i64>().is_ok(),
                _ => v.parse::<f64>().is_ok(),
            };
            if !ok {
                return Err(format!("{step}: its value of {name}, \"{v}\", is no {}", if cls.ends_with("BinServParam") { "true or false" } else if cls.ends_with("DIntServParam") { "whole number" } else { "number" }));
            }
            match set.iter_mut().find(|s| s.0 == name) {
                Some(s) => s.1.push((step.clone(), v)),
                None => set.push((name, vec![(step.clone(), v)])),
            }
        }
    }
    for it in items.iter_mut() {
        let Item::Sym { attrs, .. } = it else { continue };
        let Some(by) = attrs.get("InstName").and_then(|n| set.iter().find(|s| s.0 == *n)).map(|s| s.1.clone()) else { continue };
        let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
        // (what it had: the value while no step of the recipe sets it)
        let had = linearize::modifier_values(&mods).into_iter().find(|(k, _)| k == "VExt").map_or("0".to_string(), |(_, v)| format!("({v})"));
        let had = if by.iter().any(|(_, v)| v == "true" || v == "false") && had == "0" { "false".to_string() } else { had };
        let vext = by.iter().rev().fold(had, |e, (s, v)| format!("if {s}.Active then {v} else {e}"));
        let apply = by.iter().map(|(s, _)| format!("{s}.Active")).collect::<Vec<_>>().join(" or ");
        attrs.insert("Modifiers".into(), linearize::with_modifiers(&mods, &[("VExt".into(), vext), ("ApplyExt".into(), apply)]));
    }
    Ok(())
}

/// The diagram without its recipe: each sequence with a ServiceStep (its blocks, those connected to
/// it through their ports), and their connections, the procedures' Call too; the names left out.
pub(super) fn without_recipe(items: &[Item], lib: &MoLib, scope: &str) -> (Vec<Item>, Vec<String>) {
    let steps = service_steps(items, lib, scope);
    if steps.is_empty() {
        return (items.to_vec(), vec![]);
    }
    let seq: std::collections::HashSet<String> = items.iter().filter_map(|it| match it {
        // (a superstate too, a class of the user's that extends SuperStep: a block of the sequence)
        Item::Sym { sym, attrs, .. } if lib.resolve(scope, sym).is_some_and(|q| q.starts_with("Fabelica.Automation.Sequence.") && !q.ends_with("In") && !q.ends_with("Out") || lib.extends_class(&q, sequence::SUPER, 0)) => attrs.get("InstName").cloned(),
        _ => None,
    }).collect();
    let inst = |end: &str| end.split(['.', '[']).next().unwrap_or("").to_string();
    // (through their sequence's ports alone: a signal from one of them, its Active, to a block of
    // another sequence leaves that one in)
    let seq_port = |end: &str| end.split_once('.').is_some_and(|(_, p)| matches!(p.split('[').next().unwrap_or(""), "inPort" | "outPort" | "abortPort"));
    let mut gone: Vec<String> = steps.into_iter().map(|s| s.0).collect();
    let mut k = 0;
    while k < gone.len() {
        for it in items {
            let Item::Conn { a, b, .. } = it else { continue };
            if !(seq_port(a) && seq_port(b)) {
                continue;
            }
            for (x, y) in [(inst(a), inst(b)), (inst(b), inst(a))] {
                if x == gone[k] && seq.contains(&y) && !gone.contains(&y) {
                    gone.push(y);
                }
            }
        }
        k += 1;
    }
    let kept = items.iter().filter(|it| match it {
        Item::Sym { attrs, .. } => !attrs.get("InstName").is_some_and(|n| gone.contains(n)),
        Item::Conn { a, b, .. } => !gone.contains(&inst(a)) && !gone.contains(&inst(b)),
        _ => true,
    }).cloned().collect();
    (kept, gone)
}

/// What an export of the diagram for the PLC (code, MTP) says of its recipe: left out, the POL calls.
pub fn recipe_note(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Option<String> {
    let items = load(text);
    let (_, gone) = without_recipe(&items, &MoLib::for_dir(dir, libs), &scope_of(text));
    // (an input that stays and that one of it fed, its Active, a procedure's Call aside: open in the
    // code; an output that only fed it, a sensor's, loses a reader alone)
    let lib = MoLib::for_dir(dir, libs);
    let scope = scope_of(text);
    let inst = |end: &str| end.split(['.', '[']).next().unwrap_or("").to_string();
    let port = |end: &str| end.split_once('.').map_or(String::new(), |(_, p)| p.split('[').next().unwrap_or("").to_string());
    let ty = |name: &str| items.iter().find_map(|it| match it {
        Item::Sym { sym, attrs, .. } if attrs.get("InstName").is_some_and(|n| n == name) => Some(sym.clone()),
        _ => None,
    });
    let feeds = |end: &str| ty(&inst(end)).and_then(|t| lib.symbol_in(&scope, &t)).and_then(|d| d.pins.into_iter().find(|p| p.name == port(end))).is_some_and(|p| p.dir == "out");
    let mut cut: Vec<&str> = items.iter().filter_map(|it| match it {
        Item::Conn { a, b, .. } if gone.contains(&inst(a)) != gone.contains(&inst(b)) => {
            let (g, k) = if gone.contains(&inst(a)) { (a, b) } else { (b, a) };
            (feeds(g) && port(k) != "Call").then_some(k.as_str())
        }
        _ => None,
    }).collect();
    cut.sort();
    cut.dedup();
    let cut = if cut.is_empty() { String::new() } else { format!(" Cut off from it and open in the code: {}; connect them otherwise, or make what they belong to a part of the recipe.", cut.join(", ")) };
    (!gone.is_empty()).then(|| format!("The recipe ({}) is left out: on the PEA the POL calls the procedures. Export it with File › Export BatchML….{cut}", gone.join(", ")))
}

/// A part's description, the string after its name and modifiers (as written: its statement).
fn description(it: &Item) -> Option<String> {
    let Item::Sym { extra, .. } = it else { return None };
    let src = extra.first()?;
    let mut depth = 0;
    for t in lex(src) {
        let w = &src[t.s..t.e];
        match (t.k, w) {
            (Kind::Punct, "(") => depth += 1,
            (Kind::Punct, ")") => depth -= 1,
            (Kind::Ident, "annotation") if depth == 0 => return None,
            (Kind::Str, _) if depth == 0 => return Some(w.trim_matches('"').to_string()),
            _ => {}
        }
    }
    None
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The diagram's recipe as BatchML (B2MML's BatchInformation, a MasterRecipe) as a POL reads it
/// (Recipol): its steps and transitions, ControlLinks between them; its InitialStep a Begin, an end
/// step (nOut = 0) an End, a ServiceStep an Operation, its RecipeElementID its number and its
/// procedure's ID in the PEA's MTP (001:…), its Values the parameters by their IDs there; a
/// transition's condition true as "True", a ServiceStep's Done as "Step <its id> == Completed". What
/// the recipe holds that BatchML here does not say (a wait, a signal, another condition, a plain step
/// in its middle, a loop back to its start) is refused, said where.
pub fn export_batchml(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], out: &std::path::Path) -> Result<Vec<std::path::PathBuf>, String> {
    let items = load(text);
    let lib = MoLib::for_dir(dir, libs);
    let scope = scope_of(text);
    let (_, recipe) = without_recipe(&items, &lib, &scope);
    if recipe.is_empty() {
        return Err("no recipe in the diagram: a sequence of ServiceSteps (Fabelica.Automation.Sequence), each connected to the procedure it calls".into());
    }
    // (its steps' Values as a run takes them: a name that is no parameter of the step's procedure, a
    // configuration parameter among them, or a value that is none refused here as there)
    give_values(&mut items.clone(), &lib, &scope)?;
    let pea = super::mtp::services_of(text, dir, libs)?;
    let sym = |inst: &str| items.iter().find(|it| matches!(it, Item::Sym { attrs, .. } if attrs.get("InstName").is_some_and(|n| n == inst)));
    let cls = |inst: &str| sym(inst).and_then(|it| match it {
        Item::Sym { sym, .. } => lib.resolve(&scope, sym).map(|q| q.rsplit('.').next().unwrap_or("").to_string()),
        _ => None,
    }).unwrap_or_default();
    let mods = |inst: &str| sym(inst).and_then(|it| match it {
        Item::Sym { attrs, .. } => attrs.get("Modifiers").cloned(),
        _ => None,
    }).unwrap_or_default();
    let get = |inst: &str, n: &str| linearize::modifier_values(&mods(inst)).into_iter().find(|(k, _)| k == n).map(|(_, v)| v.trim().to_string());
    // (its blocks from its start, as they follow: its steps S1…, its transitions T1…)
    let Some(start) = recipe.iter().find(|b| cls(b) == "InitialStep").cloned() else {
        return Err(format!("the recipe ({}) has no InitialStep: it begins there", recipe.join(", ")));
    };
    let inst = |end: &str| end.split(['.', '[']).next().unwrap_or("").to_string();
    let port = |end: &str| end.split_once('.').map_or(String::new(), |(_, p)| p.split('[').next().unwrap_or("").to_string());
    let (mut order, mut links) = (vec![start.clone()], vec![]);
    let mut k = 0;
    while k < order.len() {
        for it in &items {
            let Item::Conn { a, b, .. } = it else { continue };
            for (x, y) in [(a, b), (b, a)] {
                if inst(x) == order[k] && port(x) == "outPort" && recipe.contains(&inst(y)) {
                    links.push((inst(x), inst(y)));
                    if !order.contains(&inst(y)) {
                        order.push(inst(y));
                    }
                }
            }
        }
        k += 1;
    }
    if let Some(s) = order.iter().find(|b| sym(b).is_some_and(|it| matches!(it, Item::Sym { sym, .. } if lib.resolve(&scope, sym).is_some_and(|q| lib.extends_class(&q, sequence::SUPER, 0))))) {
        return Err(format!("{s}: a superstate in the recipe; a recipe's steps are ServiceSteps, each calling a procedure (make its steps the recipe's own)"));
    }
    let steps: Vec<&String> = order.iter().filter(|b| cls(b).ends_with("Step")).collect();
    let trans: Vec<&String> = order.iter().filter(|b| !cls(b).ends_with("Step")).collect();
    let sid = |b: &str| format!("S{}", steps.iter().position(|s| *s == b).unwrap_or(0) + 1);
    let tid = |b: &str| format!("T{}", trans.iter().position(|s| *s == b).unwrap_or(0) + 1);
    let id = |b: &str| if cls(b).ends_with("Step") { sid(b) } else { tid(b) };
    // (each step's recipe element: a Begin, an End, an Operation by its procedure's ID)
    let mut ops = 0;
    let mut element: Vec<(String, String, String, Vec<(String, String)>)> = vec![]; // (step, its element's ID, type, values)
    for &s in &steps {
        let n_in = get(s, "nIn").unwrap_or("1".into());
        let n_out = get(s, "nOut").unwrap_or("1".into());
        match cls(s).as_str() {
            "InitialStep" if n_in != "0" => return Err(format!("{s}: the recipe comes back to its InitialStep; a recipe runs once, from its InitialStep (nIn = 0) to an end step (nOut = 0)")),
            "InitialStep" => element.push((s.clone(), s.clone(), "Begin".into(), vec![])),
            _ if n_out == "0" => element.push((s.clone(), s.clone(), "End".into(), vec![])),
            "ServiceStep" => {
                let Some(proc) = procedure_of(&items, s) else {
                    return Err(format!("{s}: its Service is connected to no procedure (a Procedure's Call[i])"));
                };
                ops += 1;
                element.push((s.clone(), format!("{ops:03}:{}", super::mtp::gid(&[&pea.name, &proc])), "Operation".into(), values(&mods(s))));
            }
            _ => return Err(format!("{s}: a step in the middle of the recipe that calls no procedure; a recipe's steps are ServiceSteps (its first an InitialStep, its ends steps with nOut = 0)")),
        }
    }
    let elem_of = |s: &str| element.iter().find(|e| e.0 == s).map(|e| e.1.clone()).unwrap_or_default();
    // (each transition's condition as BatchML has it)
    let mut conds = vec![];
    for &t in &trans {
        if cls(t) == "TransitionWithSignal" {
            return Err(format!("{t}: its condition is a signal; in a recipe a transition's condition is true or a ServiceStep's Done (fill.Done)"));
        }
        if get(t, "WaitTime").is_some_and(|w| w.parse::<f64>().map_or(true, |w| w != 0.0)) {
            return Err(format!("{t}: it waits (WaitTime); a recipe's transition does not, its condition true or a ServiceStep's Done"));
        }
        let c = get(t, "Condition").unwrap_or("true".into());
        let c = match c.as_str() {
            "true" => "True".to_string(),
            _ => match c.strip_suffix(".Done").filter(|s| cls(s) == "ServiceStep" && recipe.iter().any(|r| r == s)) {
                Some(s) => format!("Step {} == Completed", elem_of(s)),
                None => return Err(format!("{t}: its condition {c}; in a recipe a transition's condition is true or a ServiceStep's Done (fill.Done)")),
            },
        };
        conds.push((tid(t), c));
    }
    // (the parameters: by their IDs in the MTP, their types and units as the PEA has them)
    let unit = |p: &str| {
        let u = get(p, "Unit").map(|u| u.rsplit('.').next().unwrap_or("").to_string()).unwrap_or_else(|| if cls(p) == "AnaServParam" { "percent".into() } else { "none".into() });
        match u.as_str() {
            "percent" => "%", "degC" => "°C", "m3h" => "m³/h", "kgs" => "kg/s", "minute" => "min", "none" => "", u => u,
        }.to_string()
    };
    let mut x = String::from("<?xml version='1.0' encoding='utf-8'?>\n<b2mml:BatchInformation xmlns:b2mml=\"http://www.mesa.org/xml/B2MML\">\n  <b2mml:MasterRecipe>\n");
    let name = model_name(text).unwrap_or_else(|| pea.name.clone());
    x += &format!("    <b2mml:ID>{}</b2mml:ID>\n", esc(&name));
    let t = lex(text);
    if let Some(d) = t.windows(3).find(|w| &text[w[0].s..w[0].e] == "model" && w[2].k == Kind::Str).map(|w| text[w[2].s..w[2].e].trim_matches('"').to_string()) {
        x += &format!("    <b2mml:Description>{}</b2mml:Description>\n", esc(&d));
    }
    x += "    <b2mml:ProcedureLogic>\n";
    for (k, (from, to)) in links.iter().enumerate() {
        let ty = |b: &str| if cls(b).ends_with("Step") { "Step" } else { "Transition" };
        x += &format!("      <b2mml:Link>\n        <b2mml:ID>L{}</b2mml:ID>\n", k + 1);
        x += &format!("        <b2mml:FromID>\n          <b2mml:FromIDValue>{}</b2mml:FromIDValue>\n          <b2mml:FromType>{}</b2mml:FromType>\n          <b2mml:IDScope>Internal</b2mml:IDScope>\n        </b2mml:FromID>\n", id(from), ty(from));
        x += &format!("        <b2mml:ToID>\n          <b2mml:ToIDValue>{}</b2mml:ToIDValue>\n          <b2mml:ToType>{}</b2mml:ToType>\n          <b2mml:IDScope>Internal</b2mml:IDScope>\n        </b2mml:ToID>\n", id(to), ty(to));
        x += "        <b2mml:LinkType>ControlLink</b2mml:LinkType>\n        <b2mml:Depiction>None</b2mml:Depiction>\n      </b2mml:Link>\n";
    }
    for (s, e, _, _) in &element {
        let desc = sym(s).and_then(description).unwrap_or_else(|| s.clone());
        x += &format!("      <b2mml:Step>\n        <b2mml:ID>{}</b2mml:ID>\n        <b2mml:Description>{}</b2mml:Description>\n        <b2mml:RecipeElementID>{}</b2mml:RecipeElementID>\n        <b2mml:RecipeElementVersion>1.0</b2mml:RecipeElementVersion>\n      </b2mml:Step>\n", sid(s), esc(&desc), esc(e));
    }
    for (t, c) in &conds {
        x += &format!("      <b2mml:Transition>\n        <b2mml:ID>{t}</b2mml:ID>\n        <b2mml:Condition>{}</b2mml:Condition>\n      </b2mml:Transition>\n", esc(c));
    }
    x += "    </b2mml:ProcedureLogic>\n";
    for (_, e, ty, vals) in &element {
        x += &format!("    <b2mml:RecipeElement>\n      <b2mml:ID>{}</b2mml:ID>\n      <b2mml:RecipeElementType>{ty}</b2mml:RecipeElementType>\n", esc(e));
        for (p, v) in vals {
            let dt = match cls(p).as_str() { "BinServParam" => "boolean", "DIntServParam" => "integer", _ => "double" };
            x += &format!("      <b2mml:Parameter>\n        <b2mml:ID>{}</b2mml:ID>\n        <b2mml:ParameterType>ProcessParameter</b2mml:ParameterType>\n        <b2mml:Value>\n          <b2mml:ValueString>{}</b2mml:ValueString>\n          <b2mml:DataInterpretation>Constant</b2mml:DataInterpretation>\n          <b2mml:DataType>{dt}</b2mml:DataType>\n          <b2mml:UnitOfMeasure>{}</b2mml:UnitOfMeasure>\n        </b2mml:Value>\n      </b2mml:Parameter>\n", super::mtp::gid(&[&pea.name, p]), esc(v), esc(&unit(p)));
        }
        x += "    </b2mml:RecipeElement>\n";
    }
    x += "  </b2mml:MasterRecipe>\n</b2mml:BatchInformation>\n";
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let to = out.join(format!("{name}.batchml.xml"));
    std::fs::write(&to, x).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(vec![to])
}

/// What a run served to a POL over OPC UA says of the diagram's recipe: left out, the POL calls.
pub fn recipe_served_note(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Option<String> {
    let text = write(items).ok()?;
    let (_, gone) = without_recipe(items, &MoLib::for_dir(dir, libs), &scope_of(&text));
    (!gone.is_empty()).then(|| format!("This run is served to a POL over OPC UA: the recipe in the diagram ({}) is left out, and the POL calls the procedures. To see the recipe call them, run it without the server coupling.", gone.join(", ")))
}
