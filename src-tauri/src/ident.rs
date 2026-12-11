//! Grey-box identification (the Identification tab): a diagram's parameters marked to estimate
//! (`__fabelica(estimate(Kvs(min = 5, max = 40)))` in a part's annotation), fitted to measured
//! data. The diagram is the model: it is simulated with the data's inputs, its outputs compared with
//! the data's, and the parameters moved (Levenberg–Marquardt) until they agree best. A dead time
//! has many valleys in the cost, so it starts where a coarse grid over its bounds finds the lowest,
//! and is then fitted with the others (the delayed history is interpolated: the cost is smooth in
//! it); never below a sample's time, where a delay would make the run step in microseconds.
use crate::modelica;
use crate::schematic::Item;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Measured data: a time column and the others, by their names.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Data {
    /// where it came from: a file's name, a run
    pub source: String,
    pub columns: Vec<String>,
    pub t: Vec<f64>,
    /// one per column, as long as `t`
    pub values: Vec<Vec<f64>>,
}

impl Data {
    fn column(&self, name: &str) -> Result<&[f64], String> {
        self.columns.iter().position(|c| c == name).map(|k| self.values[k].as_slice()).ok_or_else(|| format!("{name}: no such column in {}", self.source))
    }
}

/// A CSV file of measured data: a header of names, a row per sample. Its time is the column
/// named time (or t, Time, Zeit), else the first; separated by commas, semicolons or tabs (with
/// semicolons a decimal comma is read too). A row that is not all numbers is left out, as is
/// one with a value missing (NaN, inf: what loggers write for one).
pub fn read_csv(path: &Path) -> Result<Data, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    parse_csv(&decode(&bytes), &name)
}

/// A file's text: UTF-16, a spreadsheet's Unicode text, by its byte order mark; UTF-8 (a stray
/// byte in it replaced); Windows-1252, as a spreadsheet of Windows writes its umlauts and its
/// dashes, where most of its bytes above ASCII are no UTF-8.
fn decode(bytes: &[u8]) -> String {
    let wide = |be: bool| -> String { char::decode_utf16(bytes[2..].chunks_exact(2).map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })).map(|c| c.unwrap_or('\u{fffd}')).collect() };
    match bytes.get(..2) {
        Some([0xff, 0xfe]) => return wide(false),
        Some([0xfe, 0xff]) => return wide(true),
        _ => {}
    }
    let lossy = String::from_utf8_lossy(bytes);
    let (bad, high) = (lossy.matches('\u{fffd}').count(), bytes.iter().filter(|b| **b >= 0x80).count());
    if bad * 2 <= high {
        return lossy.into_owned();
    }
    // (0x80 … 0x9f: Windows-1252's €, dashes, quotes; the rest as Latin-1)
    let w: Vec<char> = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ".chars().collect();
    bytes.iter().map(|&b| if (0x80..0xa0).contains(&b) { w[b as usize - 0x80] } else { b as char }).collect()
}

fn parse_csv(text: &str, source: &str) -> Result<Data, String> {
    let mut lines = text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty());
    let head = lines.next().ok_or_else(|| format!("{source}: empty"))?;
    // (a line's fields: not split in a quoted name, `"Level, m"`; a separator at a line's end, as
    // loggers write it, no field)
    let split = |l: &str, sep: char| -> Vec<String> {
        let (mut f, mut cur, mut quoted) = (vec![], String::new(), false);
        for c in l.chars() {
            match c {
                '"' => quoted = !quoted,
                _ if c == sep && !quoted => f.push(std::mem::take(&mut cur).trim().to_string()),
                _ => cur.push(c),
            }
        }
        f.push(cur.trim().to_string());
        if f.len() > 1 && f.last().is_some_and(|v| v.is_empty()) {
            f.pop();
        }
        f
    };
    // (the separator that gives the header and the first row as many fields, at least two: a
    // semicolon or a tab before a comma, which may be a decimal one or in a name; none: the most)
    let first = text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()).nth(1).unwrap_or("");
    let seps = [';', '\t', ','];
    let sep = seps.into_iter().find(|&c| { let n = split(head, c).len(); n >= 2 && n == split(first, c).len() }).unwrap_or_else(|| seps.into_iter().max_by_key(|c| head.matches(*c).count()).unwrap_or(','));
    let fields = |l: &str| split(l, sep);
    let names = fields(head);
    if names.len() < 2 {
        return Err(format!("{source}: a time column and at least one other are needed"));
    }
    // (time, Zeit in any case, else a small t; a T is a temperature)
    let tcol = names.iter().position(|n| n.eq_ignore_ascii_case("time") || n.eq_ignore_ascii_case("zeit")).or_else(|| names.iter().position(|n| n == "t")).unwrap_or(0);
    let mut cols = vec![vec![]; names.len()];
    for l in lines {
        let row: Option<Vec<f64>> = fields(l).iter().map(|v| v.replace(if sep != ',' { ',' } else { '\u{0}' }, ".").parse::<f64>().ok()).collect();
        if let Some(row) = row.filter(|r| r.len() == names.len() && r.iter().all(|v| v.is_finite())) {
            row.into_iter().enumerate().for_each(|(k, v)| cols[k].push(v));
        }
    }
    let t = cols.remove(tcol);
    let mut columns = names;
    columns.remove(tcol);
    if t.len() < 3 {
        return Err(format!("{source}: fewer than three rows of numbers"));
    }
    if t.windows(2).any(|w| w[1] <= w[0]) {
        return Err(format!("{source}: its time does not increase from row to row"));
    }
    Ok(Data { source: source.into(), columns, t, values: cols })
}

/// The data of a run of this app: the variables `names` of run `id`, at its recorded times.
pub fn run_data(id: u64, names: &[String]) -> Result<Data, String> {
    if names.is_empty() {
        return Err("the diagram has no input or output connectors: a run of it has no signals to take".into());
    }
    let set = modelica::run_inputs(id).ok_or_else(|| "that run is no longer here: run it again".to_string())?;
    let mut t = vec![];
    let mut values = vec![];
    for n in names {
        let (tn, v) = modelica::trace(n, id, None).ok_or_else(|| "that run is no longer here: run it again".to_string())??;
        if t.is_empty() {
            t = tn;
        }
        // (a run still going records on between two names: its columns would not line up)
        if v.len() != t.len() {
            return Err("the run is still going: stop it, then take its data".into());
        }
        // (an input set during the run: its value at the sample it took effect, the one before
        // the sample that first shows it, as a source's step in the model shows at its time; the
        // fit, and the CSV saved, take it then. The first sample stays: the model started at it)
        let mut v = v;
        if set.contains(n) && v.len() > 2 {
            v.remove(1);
            v.push(v[v.len() - 1]);
        }
        values.push(v);
    }
    // (a sample of a value not got, NaN: left out, as a CSV's)
    let ok: Vec<usize> = (0..t.len()).filter(|&k| values.iter().all(|c| c[k].is_finite())).collect();
    let values = values.iter().map(|c| ok.iter().map(|&k| c[k]).collect()).collect();
    let t = ok.iter().map(|&k| t[k]).collect();
    Ok(Data { source: format!("run {id}"), columns: names.to_vec(), t, values })
}

/// Data as a CSV file: time, then one column per name.
pub fn write_csv(data: &Data, path: &Path) -> Result<(), String> {
    let mut out = format!("time,{}\n", data.columns.join(","));
    for (k, t) in data.t.iter().enumerate() {
        out.push_str(&t.to_string());
        for c in &data.values {
            out.push(',');
            out.push_str(&c[k].to_string());
        }
        out.push('\n');
    }
    std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

/// A parameter to estimate: `inst.name`, where it starts, its bounds; `delay`: a dead time,
/// searched rather than followed down its gradient.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Unknown {
    pub name: String,
    pub start: f64,
    pub min: f64,
    pub max: f64,
    #[serde(default)]
    pub delay: bool,
}

/// What a fit asks for: the unknowns, the diagram's inputs each from a column (its signal or a
/// part's open input), the variables measured each in a column, and where the model starts: at
/// rest at the first sample (its steady state there), or at its start values.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Ask {
    pub unknowns: Vec<Unknown>,
    pub inputs: Vec<(String, String)>,
    pub outputs: Vec<(String, String)>,
    pub at_rest: bool,
}

/// A fit done: the estimates and their 95 % intervals, the data's outputs and the model's before
/// and after (at the data's times), how well each agrees (100 %: exactly; 0 %: no better than
/// the mean), how long it took.
#[derive(Serialize, Debug, Default)]
pub struct Fitted {
    pub names: Vec<String>,
    /// where each started, its estimate, its 95 % interval (NaN: none), whether it went to a bound
    pub starts: Vec<f64>,
    pub values: Vec<f64>,
    pub ci: Vec<f64>,
    pub at_bound: Vec<bool>,
    /// a dead time at a sample's time, the least it can be here (not its bound)
    pub at_floor: Vec<bool>,
    pub t: Vec<f64>,
    pub outputs: Vec<String>,
    pub measured: Vec<Vec<f64>>,
    pub before: Vec<Vec<f64>>,
    pub after: Vec<Vec<f64>>,
    pub fit_before: Vec<f64>,
    pub fit_after: Vec<f64>,
    pub iterations: usize,
    pub runs: usize,
    pub seconds: f64,
}

/// At most this many samples are fitted (the data's evenly thinned): a run per evaluation.
const SAMPLES: usize = 1500;

/// The diagram compiled once, simulated with the data's inputs for parameters `x`.
struct Model<'a> {
    c: rumoca::CompilationResult,
    /// the model's driven inputs' names, and its other inputs at their start values
    names: Vec<String>,
    others: Vec<(String, f64)>,
    ask: &'a Ask,
    t: Vec<f64>,
    u: Vec<Vec<f64>>,
    solver: (rumoca_sim::SimSolverMode, Option<rumoca_sim::BackendOptions>),
    runs: std::sync::atomic::AtomicUsize,
    /// the fit's number, by which it is stopped
    of: u64,
}

/// The fits stopped, by the numbers their windows gave them: a fit stops at its next run, also
/// one stopped before it began. (ponytail: a number kept per Stop, a few bytes each, never
/// cleared.)
static STOPPED: std::sync::Mutex<std::collections::BTreeSet<u64>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Fit `of` stopped, at its next run.
pub fn stop(of: u64) {
    STOPPED.lock().unwrap_or_else(|e| e.into_inner()).insert(of);
}
fn stopped(of: u64) -> bool {
    STOPPED.lock().unwrap_or_else(|e| e.into_inner()).contains(&of)
}

impl Model<'_> {
    fn inputs(&self, k: usize) -> Vec<(String, f64)> {
        self.names.iter().cloned().zip(self.u.iter().map(|c| c[k])).chain(self.others.iter().cloned()).collect()
    }

    /// The measured variables' values at the data's times, the unknowns at `x` (an input changes
    /// at the sample that first shows it, as a run of this app records a step: exact for those,
    /// up to a sample late for a logger's; a dead time is known to a sample's time). Set only
    /// when it changes: each setting starts the integrator's steps anew.
    fn simulate(&self, x: &[f64]) -> Result<Vec<Vec<f64>>, String> {
        // (stopped: no slot taken for it, nor a run in the one it waited for)
        if stopped(self.of) {
            return Err("the fit was stopped".into());
        }
        let _slot = Slot::take();
        if stopped(self.of) {
            return Err("the fit was stopped".into());
        }
        self.runs.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let overrides: Vec<(String, f64)> = self.ask.unknowns.iter().map(|u| u.name.clone()).zip(x.iter().copied()).collect();
        let n = self.t.len();
        let opts = rumoca_sim::SimOptions { t_start: self.t[0], t_end: self.t[n - 1], initial_inputs: self.inputs(0), param_overrides: overrides, solver_mode: self.solver.0, backend_options: self.solver.1.clone(), ..Default::default() };
        let states = if self.ask.at_rest {
            let req = rumoca_sim::TrimRequest { t: self.t[0], states: vec![], lenient_states: true, inputs: self.inputs(0), fixed_states: vec![] };
            rumoca_sim::trim_dae(&self.c.dae, &opts, &req).map_err(|e| format!("its steady state at the first sample: {e}"))?.states
        } else {
            vec![]
        };
        let mut s = crate::modelica::session_from(&self.c, opts, states)?;
        // (the lowering's warnings, kept per thread for a run's log: not this run's to keep)
        _ = rumoca_sim::take_warnings();
        let mut out = vec![Vec::with_capacity(n); self.ask.outputs.len()];
        let mut set = self.inputs(0);
        for k in 0..n {
            if k > 0 {
                s.advance_to(self.t[k]).map_err(|e| format!("at {} s: {e}", self.t[k]))?;
                let u = self.inputs(k);
                if u != set {
                    s.set_inputs(&u.iter().map(|(a, v)| (a.as_str(), *v)).collect::<Vec<_>>()).map_err(|e| e.to_string())?;
                    set = u;
                }
            }
            for (j, (v, _)) in self.ask.outputs.iter().enumerate() {
                out[j].push(s.get(v).map_err(|e| e.to_string())?.ok_or_else(|| format!("{v}: not a variable of the model"))?);
            }
        }
        Ok(out)
    }
}

/// At most as many runs at once as the machine has cores (a fit's threads nest: a grid's points,
/// a Jacobian's columns); a run's slot given back when it ends, also by an error.
struct Slot;
static SLOTS: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
static SLOT_FREE: std::sync::Condvar = std::sync::Condvar::new();
impl Slot {
    fn take() -> Slot {
        let most = std::thread::available_parallelism().map_or(4, |n| n.get());
        let mut busy = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
        while *busy >= most {
            busy = SLOT_FREE.wait(busy).unwrap_or_else(|e| e.into_inner());
        }
        *busy += 1;
        Slot
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        *SLOTS.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        SLOT_FREE.notify_one();
    }
}

/// How well `model` agrees with `measured`: 100 % (1 − ‖y − ŷ‖ / ‖y − ȳ‖).
fn fit_percent(measured: &[f64], model: &[f64]) -> f64 {
    let mean = measured.iter().sum::<f64>() / measured.len() as f64;
    let e: f64 = measured.iter().zip(model).map(|(y, m)| (y - m).powi(2)).sum();
    let d: f64 = measured.iter().map(|y| (y - mean).powi(2)).sum();
    if d == 0.0 { if e == 0.0 { 100.0 } else { 0.0 } } else { 100.0 * (1.0 - (e / d).sqrt()) }
}

/// `a·x = b` for a small square `a` (Gauss, partial pivoting); none: singular.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        x[r] = (b[r] - (r + 1..n).map(|k| a[r][k] * x[k]).sum::<f64>()) / a[r][r];
    }
    Some(x)
}

/// The fit: the diagram simulated with the data's inputs, its parameters moved until its outputs
/// agree best with the data's (least squares, each output weighed by its spread). `say`: what it
/// is doing, now and then; `of`: its number, by which it is stopped.
pub fn fit(items: &[Item], dir: Option<&Path>, libs: &[std::path::PathBuf], data: &Data, ask: &Ask, of: u64, say: &dyn Fn(String)) -> Result<Fitted, String> {
    let t0 = std::time::Instant::now();
    // (a stopped fit's words not said: another fit of its window may be saying its own)
    let say = |m: String| if !stopped(of) { say(m) };
    if ask.unknowns.is_empty() {
        return Err("no parameter is marked to estimate: tick one in a part's Properties".into());
    }
    if ask.outputs.is_empty() {
        return Err("no measured output: map a column to a variable of the diagram".into());
    }
    if data.t.len() < 3 {
        return Err(format!("{}: fewer than three samples of numbers", data.source));
    }
    if let Some(u) = ask.unknowns.iter().find(|u| !(u.min < u.max) || !(u.min..=u.max).contains(&u.start)) {
        return Err(format!("{}: its bounds {} … {} do not hold its start {}", u.name, u.min, u.max, u.start));
    }
    // (the data thinned evenly to about SAMPLES, the samples where an input changes kept: a step
    // taken at its time, a short pulse not lost)
    let full_u = ask.inputs.iter().map(|(_, col)| data.column(col)).collect::<Result<Vec<_>, _>>()?;
    let step = data.t.len().div_ceil(SAMPLES).max(1);
    let changes = (1..data.t.len()).filter(|&k| full_u.iter().any(|c| c[k] != c[k - 1])).count();
    // (only inputs that hold between their steps, a PRBS's switches too: a measured one, noisy,
    // changes at nearly every sample, and is thinned plainly)
    let held = changes <= SAMPLES;
    let keep: Vec<usize> = (0..data.t.len()).filter(|&k| k % step == 0 || k + 1 == data.t.len() || (held && full_u.iter().any(|c| c[k] != c[k - 1]))).collect();
    let pick = |c: &[f64]| keep.iter().map(|&k| c[k]).collect::<Vec<f64>>();
    let t = pick(&data.t);
    let u: Vec<Vec<f64>> = full_u.iter().map(|c| pick(c)).collect();
    let measured = ask.outputs.iter().map(|(_, col)| data.column(col).map(|c| pick(c))).collect::<Result<Vec<_>, _>>()?;
    let driven: Vec<String> = ask.inputs.iter().map(|(s, _)| s.clone()).collect();
    say("compiling the diagram".into());
    if stopped(of) {
        return Err("the fit was stopped".into());
    }
    let (c, names, others) = modelica::compile_driven(items, dir, libs, &driven)?;
    let solver = modelica::solver_options(&modelica::write(items)?);
    let m = Model { c, names, others, ask, t: t.clone(), u, solver, runs: 0.into(), of };
    // (each output weighed by its spread: outputs of other units count alike)
    let spread: Vec<f64> = measured.iter().map(|y| {
        let mean = y.iter().sum::<f64>() / y.len() as f64;
        (y.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / y.len() as f64).sqrt()
    }).collect();
    // (one that stays flat, a level at rest: weighed as the one that moves most, not a million
    // times more; all flat: as they are)
    let most = spread.iter().copied().fold(0.0, f64::max);
    let scale: Vec<f64> = spread.iter().map(|&s| if s > 1e-6 * most && s > 0.0 { s } else if most > 0.0 { most } else { 1.0 }).collect();
    // (the data's sample time, not the thinned: a dead time is known to it; the median step, a
    // logger's pause or a dropped row no longer one)
    let mut steps: Vec<f64> = data.t.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.0).collect();
    steps.sort_by(f64::total_cmp);
    let dt = steps.get(steps.len() / 2).copied().unwrap_or(0.0);
    let lo: Vec<f64> = ask.unknowns.iter().map(|u| u.min).collect();
    let span: Vec<f64> = ask.unknowns.iter().map(|u| u.max - u.min).collect();
    let floor: Vec<f64> = ask.unknowns.iter().map(|u| if u.delay { dt } else { f64::NEG_INFINITY }).collect();
    if let Some(u) = ask.unknowns.iter().find(|u| u.delay && u.max < dt) {
        return Err(format!("{}: a dead time is known to a sample's time, {dt} s here: its largest estimate {} is below it", u.name, u.max));
    }
    let x_of = |z: &[f64]| z.iter().enumerate().map(|(i, z)| (lo[i] + z.clamp(0.0, 1.0) * span[i]).max(floor[i])).collect::<Vec<f64>>();
    // (where each can go, normalized: a dead time from a sample's time up, else its bounds: below
    // it, a dead time's runs are all alike and its gradient none)
    let zmin: Vec<f64> = (0..lo.len()).map(|i| if floor[i].is_finite() { ((floor[i] - lo[i]) / span[i]).clamp(0.0, 1.0) } else { 0.0 }).collect();
    let residuals = |m: &Model, z: &[f64]| -> Result<Vec<f64>, String> {
        // (a run that panics in rumoca: a run that failed, its trial rejected, not the fit's end)
        let y = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.simulate(&x_of(z)))).unwrap_or_else(|_| Err("a run of the fit stopped in rumoca".into()))?;
        Ok(y.iter().zip(&measured).zip(&scale).flat_map(|((y, d), s)| y.iter().zip(d).map(move |(a, b)| (a - b) / s)).collect())
    };
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
    let z0: Vec<f64> = ask.unknowns.iter().enumerate().map(|(i, u)| ((u.start - u.min) / (u.max - u.min)).max(zmin[i])).collect();
    // (the start's and the result's runs: a panic in rumoca said as theirs)
    let run = |x: &[f64], what: &str| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.simulate(x))).unwrap_or_else(|_| Err(format!("the run {what} stopped in rumoca")));
    let before = run(&x_of(&z0), "at the start values")?;
    let all: Vec<usize> = (0..z0.len()).collect();
    let delays: Vec<usize> = (0..z0.len()).filter(|&i| ask.unknowns[i].delay).collect();
    // (a finite difference: a dead time's a sample's worth at least)
    let h0: Vec<f64> = (0..z0.len()).map(|i| if ask.unknowns[i].delay { (dt / span[i]).clamp(1e-3, 0.5) } else { 1e-3 }).collect();
    // (a finite step of unknown i from z: toward the side with more room, at most h0, within
    // zmin … 1; the step as taken, by which the difference is divided; none: no room)
    let step = |z: &[f64], i: usize| -> Option<f64> {
        let (up, down) = (1.0 - z[i], z[i] - zmin[i]);
        let h = h0[i].min(up.max(down));
        (h > 1e-9).then(|| if up >= down { h } else { -h })
    };
    // (the residuals' change by a step of unknown i, per unit of z; no room: none, a zero column)
    let column = |m: &Model, z: &[f64], r: &[f64], i: usize| -> Result<Vec<f64>, String> {
        let Some(h) = step(z, i) else { return Ok(vec![0.0; r.len()]) };
        let mut zh = z.to_vec();
        zh[i] += h;
        residuals(m, &zh).map(|rh| rh.iter().zip(r).map(|(a, b)| (a - b) / h).collect())
    };
    let iterations = std::sync::atomic::AtomicUsize::new(0);
    // (the runs of a Jacobian's columns, of a grid's points: at once, on all cores)
    let each = |n: usize, f: &(dyn Fn(usize) -> Result<Vec<f64>, String> + Sync)| -> Result<Vec<Vec<f64>>, String> {
        std::thread::scope(|sc| (0..n).map(|k| sc.spawn(move || f(k))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a run of the fit stopped".into()))).collect())
    };
    // Levenberg–Marquardt over the unknowns (normalized to 0 … 1 between their bounds)
    let lm = |m: &Model, mut z: Vec<f64>, free: &[usize], most: usize| -> Result<(Vec<f64>, f64), String> {
        let mut r = residuals(m, &z)?;
        let mut c0 = cost(&r);
        let mut lambda = 1e-2;
        for _ in 0..most {
            if free.is_empty() {
                break;
            }
            iterations.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            // (a column whose run fails: the fit stays where it is)
            let jac = each(free.len(), &|k| column(m, &z, &r, free[k]));
            let Ok(jac) = jac else { break };
            let n = free.len();
            let jtj: Vec<Vec<f64>> = (0..n).map(|a| (0..n).map(|b| jac[a].iter().zip(&jac[b]).map(|(p, q)| p * q).sum()).collect()).collect();
            let jtr: Vec<f64> = (0..n).map(|a| jac[a].iter().zip(&r).map(|(p, q)| p * q).sum()).collect();
            let mut better = false;
            while lambda < 1e10 {
                let a: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| jtj[i][j] + if i == j { lambda * (jtj[i][i] + 1e-9) } else { 0.0 }).collect()).collect();
                let Some(d) = solve(a, jtr.iter().map(|v| -v).collect()) else { lambda *= 10.0; continue };
                let mut zn = z.clone();
                for (k, &i) in free.iter().enumerate() {
                    zn[i] = (z[i] + d[k]).clamp(zmin[i], 1.0);
                }
                // (a trial whose run fails, near a bound where the plant runs dry say: rejected)
                let Ok(rn) = residuals(m, &zn) else { lambda *= 4.0; continue };
                let cn = cost(&rn);
                if cn < c0 {
                    let gain = (c0 - cn) / c0.max(1e-300);
                    (z, r, c0, lambda) = (zn, rn, cn, (lambda / 3.0).max(1e-9));
                    better = gain > 1e-7;
                    break;
                }
                lambda *= 4.0;
            }
            if !better {
                break;
            }
        }
        Ok((z, c0))
    };
    // the dead times: each starts where a coarse grid over its bounds finds the lowest cost, the
    // others fitted a little at each of its points (a time constant would else stand in for a
    // dead time); then all are fitted together
    let mut z = z0.clone();
    for &d in &delays {
        say(format!("searching {}", ask.unknowns[d].name));
        let others: Vec<usize> = all.iter().copied().filter(|&i| !ask.unknowns[i].delay).collect();
        // (each point's fit, its cost last)
        let points = each(11, &|g| {
            let mut zz = z.clone();
            zz[d] = zmin[d] + (1.0 - zmin[d]) * g as f64 / 10.0;
            // (a point whose run fails or panics in rumoca: no candidate)
            let fitted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lm(&m, zz.clone(), &others, 4)));
            Ok(match fitted {
                Ok(Ok((mut zz, c))) => (zz.push(c), zz).1,
                _ => (zz.push(f64::INFINITY), zz).1,
            })
        })?;
        let best = points.into_iter().min_by(|a, b| a[a.len() - 1].total_cmp(&b[b.len() - 1])).ok_or("no point of the grid")?;
        // (every point's run failed: from where it started)
        if best[best.len() - 1].is_finite() {
            z = best[..best.len() - 1].to_vec();
        }
    }
    say("fitting".into());
    // (the iterations of this fit counted, not the grid's)
    iterations.store(0, std::sync::atomic::Ordering::Relaxed);
    let z = lm(&m, z, &all, 60)?.0;
    // its 95 % intervals: the residuals' spread through the parameters' sensitivities (of those
    // inside their bounds: one at a bound has none, NaN)
    say("its uncertainty".into());
    let r = residuals(&m, &z)?;
    let inside: Vec<usize> = all.iter().copied().filter(|&i| z[i] > zmin[i] + 1e-6 && z[i] < 1.0 - 1e-6).collect();
    let jac = each(inside.len(), &|k| column(&m, &z, &r, inside[k]));
    // (a column whose run fails: no intervals, the estimates stand)
    let (inside, jac) = match jac {
        Ok(jac) => (inside, jac),
        Err(_) => (vec![], vec![]),
    };
    let n = inside.len();
    let dof = (r.len() as f64 - n as f64).max(1.0);
    let s2 = cost(&r) / dof;
    let jtj: Vec<Vec<f64>> = (0..n).map(|a| (0..n).map(|b| jac[a].iter().zip(&jac[b]).map(|(p, q)| p * q).sum()).collect()).collect();
    let mut ci = vec![f64::NAN; z.len()];
    for (k, &i) in inside.iter().enumerate() {
        let mut e = vec![0.0; n];
        e[k] = 1.0;
        ci[i] = solve(jtj.clone(), e).map_or(f64::NAN, |col| 1.96 * (s2 * col[k]).max(0.0).sqrt() * span[i]);
    }
    let after = run(&x_of(&z), "at the estimates")?;
    Ok(Fitted {
        names: ask.unknowns.iter().map(|u| u.name.clone()).collect(),
        // (where the runs started: a dead time below a sample's time, at it)
        starts: x_of(&z0),
        values: x_of(&z),
        ci,
        at_bound: all.iter().map(|&i| z[i] <= 1e-6 || z[i] >= 1.0 - 1e-6).collect(),
        at_floor: all.iter().map(|&i| zmin[i] > 1e-6 && z[i] <= zmin[i] + 1e-6).collect(),
        outputs: ask.outputs.iter().map(|o| o.0.clone()).collect(),
        fit_before: measured.iter().zip(&before).map(|(y, m)| fit_percent(y, m)).collect(),
        fit_after: measured.iter().zip(&after).map(|(y, m)| fit_percent(y, m)).collect(),
        t,
        measured,
        before,
        after,
        iterations: iterations.into_inner(),
        runs: m.runs.into_inner(),
        seconds: t0.elapsed().as_secs_f64(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples' tank: IdentTankTwin's run (its feed valve stepped, its level measured 8 s late
    /// and with 1 mm of noise) the data; IdentTank's two valves' Kvs and its measurement's dead
    /// time, marked to estimate, come to the twin's 17, 22 and 8 s from 20, 20 and 2 s.
    #[test]
    fn the_examples_tank_is_identified() {
        let ex = |n: &str| modelica::EXAMPLES.iter().find(|e| e.0 == n).unwrap().1;
        let (id, _, log) = modelica::simulate(&modelica::load(ex("IdentTankTwin"))).unwrap_or_else(|e| panic!("{e}"));
        let data = run_data(id, &["V201_POS".into(), "LT201_PV".into()]).unwrap_or_else(|e| panic!("{e} {log:?}"));
        let ask = Ask {
            unknowns: vec![
                Unknown { name: "v201.Kvs".into(), start: 20.0, min: 5.0, max: 80.0, delay: false },
                Unknown { name: "v202.Kvs".into(), start: 20.0, min: 5.0, max: 80.0, delay: false },
                Unknown { name: "d201.T".into(), start: 2.0, min: 0.0, max: 30.0, delay: true },
            ],
            inputs: vec![("V201_POS".into(), "V201_POS".into())],
            outputs: vec![("LT201_PV".into(), "LT201_PV".into())],
            at_rest: false,
        };
        let f = fit(&modelica::load(ex("IdentTank")), None, &[], &data, &ask, 1, &|_| {}).unwrap_or_else(|e| panic!("{e}"));
        eprintln!("found {:?} ± {:?}, fit {:?} → {:?}, {} runs, {:.1} s", f.values, f.ci, f.fit_before, f.fit_after, f.runs, f.seconds);
        let v = &f.values;
        assert!((v[0] - 17.0).abs() < 0.5 && (v[1] - 22.0).abs() < 0.7 && (v[2] - 8.0).abs() < 2.0 && f.fit_after[0] > 98.0, "{f:?}");
    }

    /// The laboratory rig against a step test measured on one: its pump's voltage stepped between
    /// 1.3 and 5.8 V every 3 s from standstill, the flow sensor's voltage at 100 Hz
    /// (examples/LevelFlowRig-flow-steps.csv). The example's three marks, as the Identification
    /// tab fits them: the drive's gain goes from 1 to 1.1 (that rig ran a tenth higher than the
    /// one the example's curve was measured on), dead time and lag stay near their 0.16 s and
    /// 0.2 s, the fit goes to 90 %. What the model lacks stays: stopping takes the pump longer.
    #[test]
    fn the_rig_s_pump_is_fitted_to_a_measured_step_test() {
        let ex = modelica::EXAMPLES.iter().find(|e| e.0 == "LevelFlowRig").unwrap().1;
        let data = read_csv(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/LevelFlowRig-flow-steps.csv"))).unwrap_or_else(|e| panic!("{e}"));
        let ask = Ask {
            unknowns: vec![
                Unknown { name: "drive.k".into(), start: 1.0, min: 0.8, max: 1.3, delay: false },
                Unknown { name: "dead.T".into(), start: 0.16, min: 0.0, max: 0.5, delay: true },
                Unknown { name: "lag.T".into(), start: 0.2, min: 0.03, max: 1.0, delay: false },
            ],
            inputs: vec![("VIN".into(), "VIN".into())],
            outputs: vec![("XFLOW".into(), "XFLOW".into())],
            at_rest: false,
        };
        let f = fit(&modelica::load(ex), None, &[], &data, &ask, 1, &|_| {}).unwrap_or_else(|e| panic!("{e}"));
        eprintln!("found {:?} ± {:?}, fit {:?} → {:?}, {} runs, {:.1} s", f.values, f.ci, f.fit_before, f.fit_after, f.runs, f.seconds);
        let v = &f.values;
        assert!((v[0] - 1.1).abs() < 0.02 && (0.13..0.2).contains(&v[1]) && (0.15..0.25).contains(&v[2]) && f.fit_after[0] > 88.0 && f.fit_after[0] > f.fit_before[0] + 8.0, "{:?} {:?} {:?}", f.values, f.fit_before, f.fit_after);
    }

    /// A tool, not a test: what one evaluation costs (`cargo test --release -- --ignored times_an_evaluation --nocapture`).
    #[test]
    #[ignore]
    fn times_an_evaluation() {
        let place = |x: i32| format!("annotation(Placement(transformation(origin = {{{x}, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})))");
        let src = format!("model Plant\n  Fabelica.Interfaces.RealInput U(start = 0) {};\n  Modelica.Blocks.Continuous.FirstOrder p(k = 2, T = 6) {};\n  Fabelica.Automation.Control.DeadTime d(T = 1.5) {};\n  Fabelica.Interfaces.RealOutput Y {};\nequation\n  connect(U, p.u);\n  connect(p.y, d.U);\n  connect(d.Y, Y);\nend Plant;\n", place(-60), place(0), place(40), place(80));
        let items = modelica::load(&src);
        let ask = Ask { unknowns: vec![Unknown { name: "p.k".into(), start: 2.0, min: 0.1, max: 5.0, delay: false }], inputs: vec![("U".into(), "U".into())], outputs: vec![("Y".into(), "Y".into())], at_rest: false };
        let t0 = std::time::Instant::now();
        let (c, names, others) = modelica::compile_driven(&items, None, &[], &["U".to_string()]).unwrap();
        eprintln!("compile {:.2} s", t0.elapsed().as_secs_f64());
        let t: Vec<f64> = (0..241).map(|k| k as f64 * 0.25).collect();
        let u: Vec<f64> = t.iter().map(|t| if *t >= 5.0 { 1.0 } else { 0.0 }).collect();
        let mut m = Model { c, names, others, ask: &ask, t: t.clone(), u: vec![u], solver: (rumoca_sim::SimSolverMode::RkLike, None), runs: 0.into(), of: 4 };
        for k in 0..3 {
            let t1 = std::time::Instant::now();
            let opts = rumoca_sim::SimOptions { t_start: 0.0, t_end: 60.0, initial_inputs: m.inputs(0), param_overrides: vec![("p.k".into(), 2.0 + k as f64)], solver_mode: m.solver.0, ..Default::default() };
            let mut s = crate::modelica::session_from(&m.c, opts, vec![]).unwrap();
            let made = t1.elapsed().as_secs_f64();
            for j in 1..t.len() { s.set_inputs(&[("U", m.u[0][j - 1])]).unwrap(); s.advance_to(t[j]).unwrap(); }
            eprintln!("session {made:.3} s, run {:.3} s", t1.elapsed().as_secs_f64() - made);
        }
        let t2 = std::time::Instant::now();
        let y = m.simulate(&[3.0]).unwrap();
        eprintln!("simulate {:.3} s, Y at the end {}", t2.elapsed().as_secs_f64(), y[0][240]);
        let ask2 = Ask { at_rest: true, ..ask.clone() };
        m.ask = &ask2;
        let t3 = std::time::Instant::now();
        let r = m.simulate(&[3.0]);
        eprintln!("at rest {:.3} s, {:?}", t3.elapsed().as_secs_f64(), r.map(|y| y[0][240]));
    }

    /// CSV as people write it: commas, or semicolons with decimal commas; the time column by name.
    #[test]
    fn reads_csv() {
        let d = parse_csv("u,time,y\n1,0,2\n1,0.5,2.5\n0,1,3\n", "a.csv").unwrap();
        assert_eq!((d.columns.clone(), d.t.clone(), d.values[1].clone()), (vec!["u".to_string(), "y".to_string()], vec![0.0, 0.5, 1.0], vec![2.0, 2.5, 3.0]));
        let d = parse_csv("Zeit;LT101\n0;1,5\n2;1,75\nend;x\n4;2\n", "b.csv").unwrap();
        assert_eq!((d.t.clone(), d.values[0].clone()), (vec![0.0, 2.0, 4.0], vec![1.5, 1.75, 2.0]));
        assert!(parse_csv("t,y\n0,1\n0,2\n1,3\n", "c.csv").unwrap_err().contains("does not increase"));
        assert_eq!(parse_csv("t,y\n0,1\n1,NaN\n2,inf\n3,4\n4,5\n", "d.csv").unwrap().t, vec![0.0, 3.0, 4.0]);
        // (a byte order mark; a semicolon file with a comma in a name)
        let d = parse_csv("\"time\",\"Level, m\"\n0,1.5\n1,1.6\n2,1.7\n", "x.csv").unwrap();
        assert_eq!((d.columns.clone(), d.values[0].clone()), (vec!["Level, m".to_string()], vec![1.5, 1.6, 1.7]));
        let d = parse_csv("Zeit;Temperatur, °C, Fühler 1\n0;20,5\n1;21\n2;21,5\n", "y.csv").unwrap();
        assert_eq!(d.values[0], vec![20.5, 21.0, 21.5]);
        let d = parse_csv("s;u;T\n0;1;20\n1;1;30\n2;1;40\n", "t.csv").unwrap();
        assert_eq!((d.t.clone(), d.columns.clone()), (vec![0.0, 1.0, 2.0], vec!["u".to_string(), "T".to_string()]));
        let d = parse_csv("\u{feff}u,time,y\n1,0,2\n1,1,2\n1,2,2\n", "e.csv").unwrap();
        assert_eq!(d.columns, vec!["u".to_string(), "y".to_string()]);
        let d = parse_csv("Zeit;Füllstand, m\n0;1,5\n1;1,6\n2;1,7\n", "f.csv").unwrap();
        assert_eq!((d.columns.clone(), d.values[0].clone()), (vec!["Füllstand, m".to_string()], vec![1.5, 1.6, 1.7]));
        assert_eq!(parse_csv("Zeit\tLT201\n0\t1,5\n1\t1,6\n2\t1,7\n", "g.txt").unwrap().values[0], vec![1.5, 1.6, 1.7]);
        assert_eq!(parse_csv("Zeit;LT101;\n0;1,5;\n1;1,6;\n2;1,7;\n", "h.csv").unwrap().values[0], vec![1.5, 1.6, 1.7]);
        // (a spreadsheet of Windows: its dash and its umlaut; UTF-8's kept)
        assert_eq!(decode(b"Zeit;F\xfcllung \x96 m\xb3/h\n"), "Zeit;Füllung – m³/h\n");
        assert_eq!(decode("Füllung – m³".as_bytes()), "Füllung – m³");
    }

    /// A twin's parameters found again: a lag and a dead time behind a diagram's input, the data
    /// the twin's run (a step); the diagram starts off, its gain, its time constant and its dead
    /// time marked unknown, and the fit comes to the twin's.
    #[test]
    fn a_twin_s_parameters_are_found_again() {
        let place = |x: i32| format!("annotation(Placement(transformation(origin = {{{x}, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})))");
        let diagram = |k: f64, t: f64, d: f64| format!("model Plant\n  Fabelica.Interfaces.RealInput U(start = 0) {};\n  Modelica.Blocks.Continuous.FirstOrder p(k = {k}, T = {t}) {};\n  Fabelica.Automation.Control.DeadTime d(T = {d}) {};\n  Fabelica.Interfaces.RealOutput Y {};\nequation\n  connect(U, p.u);\n  connect(p.y, d.U);\n  connect(d.Y, Y);\n  annotation(experiment(StopTime = 60, Interval = 0.25));\nend Plant;\n", place(-60), place(0), place(40), place(80));
        // the twin: a step of the input at 5 s, recorded
        let n = 241;
        let t: Vec<f64> = (0..n).map(|k| k as f64 * 0.25).collect();
        let u: Vec<f64> = t.iter().map(|t| if *t >= 5.0 { 1.0 } else { 0.0 }).collect();
        let twin = modelica::load(&diagram(2.0, 6.0, 1.5));
        let ask_twin = Ask { unknowns: vec![], inputs: vec![("U".into(), "U".into())], outputs: vec![("Y".into(), "Y".into())], at_rest: true };
        let (c, names, others) = modelica::compile_driven(&twin, None, &[], &["U".to_string()]).unwrap();
        let tm = Model { c, names, others, ask: &ask_twin, t: t.clone(), u: vec![u.clone()], solver: (rumoca_sim::SimSolverMode::RkLike, None), runs: 0.into(), of: 3 };
        let y = tm.simulate(&[]).unwrap().remove(0);
        // (its window's fit stopped: no run more)
        stop(3);
        assert_eq!(tm.simulate(&[]).err().as_deref(), Some("the fit was stopped"));
        assert!((y[n - 1] - 2.0).abs() < 0.02 && y[24] < 1e-6, "the twin: {} at the end, {} at 6 s", y[n - 1], y[24]);
        let data = Data { source: "twin".into(), columns: vec!["U".into(), "Y".into()], t, values: vec![u, y] };
        // the diagram, off: gain 1, time constant 3 s, no dead time
        let model = modelica::load(&diagram(1.0, 3.0, 0.5));
        let ask = Ask {
            unknowns: vec![
                // (the bounds a ≈ in the Properties proposes: a factor of four, a dead time 0 … 10 s)
                Unknown { name: "p.k".into(), start: 1.0, min: 0.25, max: 4.0, delay: false },
                Unknown { name: "p.T".into(), start: 3.0, min: 0.75, max: 12.0, delay: false },
                Unknown { name: "d.T".into(), start: 0.5, min: 0.0, max: 10.0, delay: true },
            ],
            inputs: vec![("U".into(), "U".into())],
            outputs: vec![("Y".into(), "Y".into())],
            at_rest: true,
        };
        let f = fit(&model, None, &[], &data, &ask, 2, &|_| {}).unwrap_or_else(|e| panic!("{e}"));
        let v = &f.values;
        assert!((v[0] - 2.0).abs() < 0.05 && (v[1] - 6.0).abs() < 0.3 && (v[2] - 1.5).abs() < 0.3, "{f:?}");
        assert!(f.fit_after[0] > 98.0 && f.fit_before[0] < 70.0, "{:?} {:?}", f.fit_before, f.fit_after);
        assert!(f.ci.iter().all(|c| c.is_finite() && *c >= 0.0), "{:?}", f.ci);
        eprintln!("found {v:?} ± {:?} in {} runs, {:.1} s", f.ci, f.runs, f.seconds);
    }
}
