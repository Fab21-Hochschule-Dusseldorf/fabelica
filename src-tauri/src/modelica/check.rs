//! Checking a diagram's text as a run would compile it: the quick check after each edit and the full
//! one, in rumoca sessions kept between checks (their libraries loaded once).

use super::*;

/// A Modelica diagram's text checked as a run compiles it: nothing wrong, what
/// it is (its equations, unknowns, states); else what is wrong, where in the text if it is there.
/// The sessions checks compile in, kept for the next one, one per set of source roots (a few:
/// windows of other packages or libraries do not take each other's): their roots (MSL among them)
/// loaded once. Made anew when a file of a library folder changed, and after many checks (what
/// one keeps grows). A check of roots whose session another check has out waits for it (a quick
/// check during a full one: else it would read the libraries anew).
pub(super) struct KeptSet {
    pub(super) free: Vec<Kept>,
    /// the roots of the sessions out, since when, for how many seconds at most they hold up others
    busy: Vec<(Vec<String>, std::time::Instant, u64)>,
}
pub(super) static KEPT: std::sync::Mutex<KeptSet> = std::sync::Mutex::new(KeptSet { free: Vec::new(), busy: Vec::new() });
static KEPT_BACK: std::sync::Condvar = std::sync::Condvar::new();
pub(super) struct Kept {
    roots: Vec<String>,
    /// the .mo files of the folders that can change (not the bundled MSL): their paths, times and
    /// sizes, hashed
    files: u64,
    uses: u32,
    pub(super) session: rumoca::Session,
}

/// Roots' session given back when a check is done, also when rumoca panicked in it (its session
/// then lost, the next check makes one).
struct Out(Vec<String>, std::time::Instant);
impl Drop for Out {
    fn drop(&mut self) {
        let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = g.busy.iter().position(|r| r.0 == self.0 && r.1 == self.1) {
            g.busy.remove(i);
        }
        KEPT_BACK.notify_all();
    }
}

/// The .mo files of folders, their paths, times and sizes hashed (a file replaced by an older one
/// too): scanned for each check, not kept for a while (a file saved meanwhile would be missed; a
/// library's thousand files take milliseconds).
fn files_of<'a>(dirs: impl Iterator<Item = &'a std::path::PathBuf>, own: Option<&std::path::Path>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut paths = vec![];
    for d in dirs {
        mo_files(d, &mut paths, 0, 20000);
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    // (the diagram's own file, in its package's folder: its text is the editor's, saved or not)
    for p in paths.iter().filter(|p| Some(p.as_path()) != own) {
        p.hash(&mut h);
        if let Ok(m) = p.metadata() {
            (m.modified().ok(), m.len()).hash(&mut h);
        }
    }
    h.finish()
}

/// `f` with the kept session of these roots, their changeable folders' files as `files` hashes them
/// ([files_of]). One that another compile has out is waited for.
fn with_kept<R>(roots: &[String], files: u64, f: impl FnOnce(&mut rumoca::Session) -> R) -> R {
    let found = {
        let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        // (for a check out less than half a minute, three for a new session parsing the libraries,
        // a minute after rumoca's update: one stuck in rumoca holds up no later ones, which make
        // a session of their own)
        let young = |g: &KeptSet| g.busy.iter().any(|(r, at, most)| r == roots && at.elapsed().as_secs() < *most);
        while young(&g) {
            g = KEPT_BACK.wait_timeout(g, std::time::Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner()).0;
        }
        let now = std::time::Instant::now();
        let found = g.free.iter().position(|k| k.roots == roots).map(|i| g.free.remove(i)).filter(|k| k.files == files && k.uses < 200);
        g.busy.push((roots.to_vec(), now, if found.is_some() { 30 } else { 180 }));
        (found, now)
    };
    let (found, now) = found;
    let out = Out(roots.to_vec(), now);
    let mut k = found.unwrap_or_else(|| Kept { roots: roots.to_vec(), files, uses: 0, session: rumoca::Session::new(rumoca::SessionConfig::default()) });
    k.uses += 1;
    let r = f(&mut k.session);
    {
        let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        // (one of these roots given back meanwhile by another check: this one, the newer, instead)
        g.free.retain(|o| o.roots != k.roots);
        g.free.insert(0, k);
        g.free.truncate(3);
    }
    drop(out);
    r
}

/// `f` with the kept session of these roots if it is free now; None while another compile has it
/// out or none is kept.
fn with_kept_if_free<R>(roots: &[String], files: u64, f: impl FnOnce(&mut rumoca::Session) -> R) -> Option<R> {
    let (mut k, now) = {
        let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if g.busy.iter().any(|(r, ..)| r == roots) {
            return None;
        }
        let i = g.free.iter().position(|k| k.roots == roots && k.files == files && k.uses < 200)?;
        let now = std::time::Instant::now();
        g.busy.push((roots.to_vec(), now, 30));
        (g.free.remove(i), now)
    };
    let out = Out(roots.to_vec(), now);
    k.uses += 1;
    let r = f(&mut k.session);
    {
        let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        g.free.retain(|o| o.roots != k.roots);
        g.free.insert(0, k);
        g.free.truncate(3);
    }
    drop(out);
    Some(r)
}

/// The last compiles by what they compiled (the roots, their folders' files, the model, its
/// text), and those under way: the check and the run compile the same text, so a run of a
/// diagram the check has compiled, and a run started again, compile nothing.
struct Compiles {
    done: Vec<(u64, Arc<rumoca::CompilationResult>)>,
    under_way: Vec<u64>,
}
static COMPILES: std::sync::Mutex<Compiles> = std::sync::Mutex::new(Compiles { done: Vec::new(), under_way: Vec::new() });
static COMPILED: std::sync::Condvar = std::sync::Condvar::new();

/// A compile under way, over when this goes (also where rumoca panicked in it): who waits for it
/// looks again.
struct UnderWay(u64);
impl Drop for UnderWay {
    fn drop(&mut self) {
        COMPILES.lock().unwrap_or_else(|e| e.into_inner()).under_way.retain(|k| *k != self.0);
        COMPILED.notify_all();
    }
}

/// `all`'s model `model` compiled, or as it was compiled before. A run started while the check
/// of the same text still compiles waits for that and takes its result; a compile of another
/// text goes into the kept session of these roots (the check's: `wait`, it waits for it) or,
/// while that is out, by itself.
/// `source`: the name the text is compiled by ([Prepared::source]).
#[allow(clippy::too_many_arguments)]
pub(super) fn compile_kept<'a>(roots: &[String], changeable: impl Iterator<Item = &'a std::path::PathBuf>, own: Option<&std::path::Path>, model: &str, all: &str, source: &str, wait: bool) -> Result<Arc<rumoca::CompilationResult>, rumoca::CompilerError> {
    use std::hash::{Hash, Hasher};
    let files = files_of(changeable, own);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (roots, files, model, all, source).hash(&mut h);
    let key = h.finish();
    let _mine = {
        let mut g = COMPILES.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(c) = g.done.iter().find(|c| c.0 == key) {
                return Ok(c.1.clone());
            }
            if !g.under_way.contains(&key) {
                break;
            }
            g = COMPILED.wait_timeout(g, std::time::Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner()).0;
        }
        g.under_way.push(key);
        UnderWay(key)
    };
    let compile = |s: &mut rumoca::Session| rumoca::Compiler::new().model(model).source_roots(roots).compile_str_in(s, all, source);
    let c = Arc::new(match wait {
        true => with_kept(roots, files, compile),
        false => with_kept_if_free(roots, files, compile).unwrap_or_else(|| rumoca::Compiler::new().model(model).source_roots(roots).compile_str(all, source)),
    }?);
    let mut g = COMPILES.lock().unwrap_or_else(|e| e.into_inner());
    g.done.insert(0, (key, c.clone()));
    // (four: the document's and a run's beside the 3D previews', a part's and a library class's)
    g.done.truncate(4);
    Ok(c)
}

/// The quick check of a diagram's text, after each edit: rumoca's editor diagnostics in the kept
/// session (about half a second), names that resolve nowhere and types that do not fit, at their
/// places in the text. Not the model's size, balance or warnings: those are check_model's (some
/// seconds). The libraries' own documents' diagnostics, lenient where a compile is strict, are
/// left out; so is all of it when rumoca cannot say (the full check will).
pub fn quick_check(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Vec<Problem> {
    let syn = syntax(text);
    if !syn.is_empty() {
        return syn;
    }
    let lead = text.len() - text.trim_start_matches('\u{feff}').len();
    let p = match prepare(&load(text), dir, libs, false) {
        Ok(p) => p,
        Err(e) => return vec![Problem::of(e)],
    };
    let (all, model) = p.compiled();
    let roots = roots_with_library(&p.root, libs);
    let place = placer(&p, lead);
    let own = dir.map(|d| d.join(format!("{}.mo", p.name.rsplit('.').next().unwrap_or(&p.name))));
    let Ok(d) = with_kept(&roots, files_of(libs.iter().chain(&p.root), own.as_deref()), |s| rumoca::Compiler::new().model(&model).source_roots(&roots).diagnostics_in(s, &all, &p.source())) else { return vec![] };
    d.diagnostics
        .iter()
        .filter_map(|x| {
            let severity = match x.severity {
                rumoca_core::DiagnosticSeverity::Error => "error",
                rumoca_core::DiagnosticSeverity::Warning => "warning",
                _ => return None,
            };
            let (a, b) = x.labels.first().and_then(&place)?;
            Some(Problem { severity, code: x.code.clone(), notes: x.notes.clone(), ..Problem::at(text, a, b, x.message.clone()) })
        })
        .chain(calls_left_out(text))
        .collect()
}

/// Nodes where a storage tank's port above its bottom meets another's and a third connector
/// (fabelica#30): above its level such a port takes in at its tank's gas pressure, so what comes
/// into the node from the third, a valve's outlet, goes into either, whatever the heights of their
/// lines. Two such ports alone, an overflow from one tank into another, are left alone.
// ponytail: by the ports' heights as written (above the bottom), not their levels in a run
pub(super) fn shared_upper_ports(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Vec<Problem> {
    const TANK: &str = "Fabelica.Process.Vessels.StorageTank";
    let items = load(text);
    let lib = MoLib::for_dir(dir, libs);
    let scope = scope_of(text);
    // (each tank's ports above its bottom: by its PortHeights, else as its default, all but N[1])
    let mut upper: std::collections::HashMap<String, Option<Vec<f64>>> = Default::default();
    for it in &items {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        if !lib.resolve(&scope, sym).is_some_and(|q| q == TANK || lib.extends_class(&q, TANK, 0)) {
            continue;
        }
        let mods = super::linearize::modifier_values(attrs.get("Modifiers").map_or("", |m| m.as_str()));
        let heights = mods.iter().find(|(k, _)| k == "PortHeights").and_then(|(_, v)| v.trim().strip_prefix('{')?.strip_suffix('}')?.split(',').map(|x| x.trim().parse().ok()).collect());
        upper.insert(attrs.get("InstName").cloned().unwrap_or_default(), heights);
    }
    let port = |end: &str| -> Option<String> {
        let (inst, rest) = end.trim().split_once('.')?;
        let i: usize = rest.strip_prefix("N[")?.strip_suffix(']')?.trim().parse().ok()?;
        let above = match upper.get(inst)? {
            Some(h) => h.get(i.wrapping_sub(1)).is_none_or(|&x| x > 0.0),
            None => i > 1,
        };
        above.then(|| inst.to_string())
    };
    // (the nodes: the connections' ends joined)
    let mut node: Vec<Vec<String>> = vec![];
    for it in &items {
        let Item::Conn { a, b, .. } = it else { continue };
        let (a, b) = (a.trim().to_string(), b.trim().to_string());
        let ia = node.iter().position(|n| n.contains(&a));
        let ib = node.iter().position(|n| n.contains(&b));
        match (ia, ib) {
            (Some(x), Some(y)) if x != y => {
                let m = node.remove(x.max(y));
                node[x.min(y)].extend(m);
            }
            (Some(_), Some(_)) => {}
            (Some(x), None) => node[x].push(b),
            (None, Some(y)) => node[y].push(a),
            (None, None) => node.push(vec![a, b]),
        }
    }
    node.iter()
        .filter_map(|n| {
            let tanks: Vec<&String> = n.iter().filter(|e| port(e).is_some()).collect();
            (tanks.len() >= 2 && n.len() >= 3).then(|| {
                let names = tanks.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", ");
                let (a, b) = super::sequence::decl_of(text, &port(tanks[tanks.len() - 1]).unwrap_or_default());
                Problem { severity: "warning", ..Problem::at(text, a, b, format!("{names} meet at one node with a third connector: above its level a tank's port takes in at its gas pressure, so what comes into the node goes into either tank, whatever the height of its line. Give each line a port and a node of its own (NumberOfPorts, PortHeights)")) }
            })
        })
        .collect()
}

/// A model's check as JSON (`--mo-check`, a test file's `check`, fabelica#29): its equations,
/// unknowns and states (none where it does not compile), each problem with its line and column
/// (1-based; none: at no place of the text), and how many errors and warnings.
pub fn check_json(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> serde_json::Value {
    let (counts, problems) = match check_model(text, dir, libs) {
        Ok(c) => (Some((c.summary, c.equations, c.unknowns, c.states)), c.problems),
        Err(p) => (None, p),
    };
    // (an editor's UTF-16 offset to a line and a column)
    let at = |u16: usize| {
        let (mut n, mut line, mut col) = (0usize, 1usize, 1usize);
        for ch in text.chars() {
            if n >= u16 {
                break;
            }
            n += ch.len_utf16();
            if ch == '\n' {
                (line, col) = (line + 1, 1);
            } else {
                col += 1;
            }
        }
        (line, col)
    };
    let list: Vec<serde_json::Value> = problems.iter().map(|p| {
        let place = p.from.map(at);
        serde_json::json!({ "severity": p.severity, "code": p.code, "message": p.message, "line": place.map(|x| x.0), "column": place.map(|x| x.1), "inst": p.inst, "notes": p.notes })
    }).collect();
    let errors = problems.iter().filter(|p| p.severity == "error").count();
    serde_json::json!({
        "summary": counts.as_ref().map(|c| c.0.clone()),
        "equations": counts.as_ref().map(|c| c.1),
        "unknowns": counts.as_ref().map(|c| c.2),
        "states": counts.as_ref().map(|c| c.3),
        // (each sequence's reachability graph, as the Check builds it: fabelica#29, V7)
        "reachability": super::sequence::graphs(text, dir, libs),
        "errors": errors,
        "warnings": problems.len() - errors,
        "problems": list,
    })
}

/// A model checked: what it is (its name, equations, unknowns, states), and its warnings.
#[derive(Serialize, Debug)]
pub struct Checked {
    pub summary: String,
    pub problems: Vec<Problem>,
    /// its equations, unknowns and states, as the summary says them (a test of a submission's)
    pub equations: usize,
    pub unknowns: usize,
    pub states: usize,
}

pub fn check_model(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<Checked, Vec<Problem>> {
    let syn = syntax(text);
    if !syn.is_empty() {
        return Err(syn);
    }
    check_as(text, dir, libs, false)
}

fn check_as(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], plain: bool) -> Result<Checked, Vec<Problem>> {
    let lead = text.len() - text.trim_start_matches('\u{feff}').len();
    // (as a run compiles it, the switches of its signals forced by hand among it: the run takes
    // this compile)
    let p = prepare_with(&load(text), dir, libs, true, &LinPlan { plain, ..Default::default() }).map_err(|e| vec![Problem::of(e)])?;
    let (all, model) = p.compiled();
    let roots = roots_with_library(&p.root, libs);
    let place = placer(&p, lead);
    let broken = p.broken.iter().map(|b| Problem::of(b.clone()));
    let placed = |label: Option<&rumoca_core::Label>, message: &str| match label.and_then(&place) {
        Some((a, b)) => Problem::at(text, a, b, message.to_string()),
        None => Problem::of(said(message)),
    };
    let own = dir.map(|d| d.join(format!("{}.mo", p.name.rsplit('.').next().unwrap_or(&p.name))));
    match compile_kept(&roots, libs.iter().chain(&p.root), own.as_deref(), &model, &all, &p.source(), true) {
        Ok(c) => {
            let b = &c.balance_detail;
            // (what the 3D view asks of the parts, `shape3d__k = lift.Stroke`: an equation and an
            // unknown each, not the model's own)
            let asks: usize = c.flat.variables.values().filter(|v| v.name.to_string().starts_with("shape3d__")).map(|v| v.dims.iter().product::<i64>().max(0) as usize).sum();
            let warnings = c.warnings.iter().map(|w| Problem { severity: "warning", code: w.code.clone(), notes: w.notes.clone(), ..placed(w.labels.first(), &w.message) });
            let (equations, unknowns, states) = (b.equations().saturating_sub(asks), b.unknowns().saturating_sub(asks), b.state_unknowns);
            Ok(Checked { summary: format!("{}: {equations} equations, {unknowns} unknowns, {states} of them states", p.name), problems: warnings.chain(calls_left_out(text)).chain(super::sequence::problems(text, dir, libs)).chain(shared_upper_ports(text, dir, libs)).collect(), equations, unknowns, states })
        }
        // (refused, with the variables a run's 3D view reads its parts' parameters by: checked without
        // them, as the run then runs: no error of what the model does not say)
        Err(_) if !plain && p.shaped.may_be_refused() => check_as(text, dir, libs, true),
        Err(rumoca::CompilerError::CompileDiagnosticsError { failures, .. }) if !failures.is_empty() => {
            Err(failures.iter().map(|f| Problem { code: f.error_code.clone(), notes: f.notes.clone(), ..placed(f.primary_label(), &f.error) }).chain(broken).chain(super::sequence::problems(text, dir, libs)).collect())
        }
        Err(e) => Err(std::iter::once(Problem::of(said(&format!("{e:#}")))).chain(broken).collect()),
    }
}
