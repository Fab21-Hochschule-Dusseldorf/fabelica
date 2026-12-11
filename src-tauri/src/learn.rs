//! Learned controllers: a diagram's MLPController (Fabelica.Automation.Learned) trained on its
//! plant by CMA-ES. The diagram is compiled once with the block's twin, whose weights are inputs
//! of the model; each worker keeps a session per scenario it runs and resets it for each episode
//! (a session costs seconds to make, a reset a millisecond). An episode's cost is what the task
//! says of the diagram's variables; a candidate's, its mean over the training scenarios. The best
//! is checked on scenarios of their own (other seeds) against the baseline alone, weights at 0.

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Condvar, Mutex};

use crate::modelica;
use crate::schematic::Item;

/// What is learned and how it is judged: the project's fabelica.json keeps it under `learn`, by
/// the diagram's file name.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Task {
    /// the MLPController at the diagram's top level
    pub block: String,
    /// how long an episode runs, s
    pub episode: f64,
    /// the cost's sampling step, s (none: the diagram's Interval)
    #[serde(default)]
    pub step: Option<f64>,
    /// what an episode costs: each term's weight times its variable's squared distance from its
    /// target, averaged over the episode's samples
    pub cost: Vec<Term>,
    /// limits: a sample past one costs its weight times the excess squared (averaged as the
    /// terms are), and the run counts as one that passed it
    #[serde(default)]
    pub limits: Vec<Limit>,
    /// what makes a run a success, at its end: each variable within its range (for the report)
    #[serde(default)]
    pub success: Vec<Limit>,
    /// what a scenario draws, each uniformly from min to max: start values of the model's states
    #[serde(default)]
    pub starts: Vec<Range>,
    /// … and parameters
    #[serde(default)]
    pub parameters: Vec<Range>,
    /// how many scenarios a candidate runs, and the validation's
    #[serde(default = "four")]
    pub scenarios: usize,
    #[serde(default = "eight")]
    pub validation: usize,
    #[serde(default)]
    pub seed: u64,
    /// the search: generations, the population (0: CMA-ES's own, 4 + 3 ln n), its first step
    #[serde(default = "hundred")]
    pub generations: usize,
    #[serde(default)]
    pub population: usize,
    #[serde(default = "half")]
    pub sigma: f64,
}
fn four() -> usize {
    4
}
fn eight() -> usize {
    8
}
fn hundred() -> usize {
    100
}
fn half() -> f64 {
    0.5
}
fn one() -> f64 {
    1.0
}
fn hundred_f() -> f64 {
    100.0
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Term {
    pub variable: String,
    #[serde(default)]
    pub target: f64,
    #[serde(default = "one")]
    pub weight: f64,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Limit {
    pub variable: String,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default = "hundred_f")]
    pub weight: f64,
}
impl Limit {
    /// How far `v` is past it (0: within).
    fn excess(&self, v: f64) -> f64 {
        if !v.is_finite() {
            return f64::INFINITY; // (a run that ended in NaN or infinity: past every limit)
        }
        self.min.map_or(0.0, |m| (m - v).max(0.0)).max(self.max.map_or(0.0, |m| (v - m).max(0.0)))
    }
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Range {
    pub name: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
}

/// A seeded random generator (SplitMix64): the same seed, the same training.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn uniform(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Normally distributed (Box–Muller).
    fn gauss(&mut self) -> f64 {
        let u = self.uniform().max(1e-300);
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * self.uniform()).cos()
    }
}

/// CMA-ES, the (μ/μ_w, λ) evolution strategy with rank-one and rank-μ updates of its covariance
/// and cumulative step-size adaptation (Hansen, "The CMA Evolution Strategy: A Tutorial", 2016):
/// `ask` the candidates, `tell` their costs, lower better.
pub struct Cma {
    n: usize,
    pub lambda: usize,
    weights: Vec<f64>,
    mueff: f64,
    cc: f64,
    cs: f64,
    c1: f64,
    cmu: f64,
    damps: f64,
    chin: f64,
    pub mean: Vec<f64>,
    pub sigma: f64,
    /// the covariance (row-major), its eigenvectors (column k: the k-th), the square roots of its eigenvalues
    c: Vec<f64>,
    b: Vec<f64>,
    d: Vec<f64>,
    pc: Vec<f64>,
    ps: Vec<f64>,
    evals: usize,
    eigen_at: usize,
    rng: Rng,
}

impl Cma {
    pub fn new(mean: Vec<f64>, sigma: f64, lambda: usize, seed: u64) -> Self {
        let n = mean.len().max(1);
        let lambda = if lambda >= 2 { lambda } else { 4 + (3.0 * (n as f64).ln()).floor() as usize };
        let mu = lambda / 2;
        let raw: Vec<f64> = (0..mu).map(|i| (mu as f64 + 0.5).ln() - ((i + 1) as f64).ln()).collect();
        let sum: f64 = raw.iter().sum();
        let weights: Vec<f64> = raw.iter().map(|w| w / sum).collect();
        let mueff = 1.0 / weights.iter().map(|w| w * w).sum::<f64>();
        let nf = n as f64;
        let cc = (4.0 + mueff / nf) / (nf + 4.0 + 2.0 * mueff / nf);
        let cs = (mueff + 2.0) / (nf + mueff + 5.0);
        let c1 = 2.0 / ((nf + 1.3).powi(2) + mueff);
        let cmu = (1.0 - c1).min(2.0 * (mueff - 2.0 + 1.0 / mueff) / ((nf + 2.0).powi(2) + mueff));
        let damps = 1.0 + 2.0 * (((mueff - 1.0) / (nf + 1.0)).sqrt() - 1.0).max(0.0) + cs;
        let chin = nf.sqrt() * (1.0 - 1.0 / (4.0 * nf) + 1.0 / (21.0 * nf * nf));
        let eye: Vec<f64> = (0..n * n).map(|k| if k / n == k % n { 1.0 } else { 0.0 }).collect();
        Cma { n, lambda, weights, mueff, cc, cs, c1, cmu, damps, chin, mean, sigma, c: eye.clone(), b: eye, d: vec![1.0; n], pc: vec![0.0; n], ps: vec![0.0; n], evals: 0, eigen_at: 0, rng: Rng(seed ^ 0x5EED) }
    }

    /// λ candidates: the mean plus σ B D z, z standard normal.
    pub fn ask(&mut self) -> Vec<Vec<f64>> {
        let n = self.n;
        (0..self.lambda)
            .map(|_| {
                let dz: Vec<f64> = (0..n).map(|k| self.d[k] * self.rng.gauss()).collect();
                (0..n).map(|i| self.mean[i] + self.sigma * (0..n).map(|k| self.b[i * n + k] * dz[k]).sum::<f64>()).collect()
            })
            .collect()
    }

    /// The candidates `ask` gave and their costs: the mean, the paths, the covariance and the step moved.
    pub fn tell(&mut self, xs: &[Vec<f64>], costs: &[f64]) {
        let n = self.n;
        let mut order: Vec<usize> = (0..xs.len()).collect();
        order.sort_by(|a, b| costs[*a].total_cmp(&costs[*b]));
        self.evals += xs.len();
        let old = self.mean.clone();
        self.mean = (0..n).map(|i| self.weights.iter().zip(&order).map(|(w, &k)| w * xs[k][i]).sum()).collect();
        let y: Vec<f64> = (0..n).map(|i| (self.mean[i] - old[i]) / self.sigma).collect();
        // (C^-1/2 y = B D^-1 B' y)
        let bty: Vec<f64> = (0..n).map(|k| (0..n).map(|i| self.b[i * n + k] * y[i]).sum::<f64>() / self.d[k]).collect();
        let z: Vec<f64> = (0..n).map(|i| (0..n).map(|k| self.b[i * n + k] * bty[k]).sum()).collect();
        let cs = (self.cs * (2.0 - self.cs) * self.mueff).sqrt();
        for i in 0..n {
            self.ps[i] = (1.0 - self.cs) * self.ps[i] + cs * z[i];
        }
        let psn = self.ps.iter().map(|v| v * v).sum::<f64>().sqrt();
        let gens = self.evals as f64 / self.lambda as f64;
        let hsig = psn / (1.0 - (1.0 - self.cs).powf(2.0 * gens)).sqrt() / self.chin < 1.4 + 2.0 / (n as f64 + 1.0);
        let ccf = (self.cc * (2.0 - self.cc) * self.mueff).sqrt();
        for i in 0..n {
            self.pc[i] = (1.0 - self.cc) * self.pc[i] + if hsig { ccf * y[i] } else { 0.0 };
        }
        let steps: Vec<Vec<f64>> = order.iter().take(self.weights.len()).map(|&k| (0..n).map(|i| (xs[k][i] - old[i]) / self.sigma).collect()).collect();
        let keep = 1.0 - self.c1 - self.cmu + if hsig { 0.0 } else { self.c1 * self.cc * (2.0 - self.cc) };
        for i in 0..n {
            for j in 0..=i {
                let rank_mu: f64 = self.weights.iter().zip(&steps).map(|(w, s)| w * s[i] * s[j]).sum();
                let v = keep * self.c[i * n + j] + self.c1 * self.pc[i] * self.pc[j] + self.cmu * rank_mu;
                self.c[i * n + j] = v;
                self.c[j * n + i] = v;
            }
        }
        self.sigma *= ((self.cs / self.damps) * (psn / self.chin - 1.0)).min(1.0).exp();
        // (the eigendecomposition, every so many evaluations: its cost is n³, the candidates' n²)
        if (self.evals - self.eigen_at) as f64 > self.lambda as f64 / (self.c1 + self.cmu) / n as f64 / 10.0 {
            self.eigen_at = self.evals;
            let m = faer::Mat::from_fn(n, n, |i, j| self.c[i * n + j]);
            if let Ok(e) = m.self_adjoint_eigen(faer::Side::Lower) {
                let (u, s) = (e.U(), e.S().column_vector());
                for k in 0..n {
                    self.d[k] = s[k].max(1e-20).sqrt();
                    for i in 0..n {
                        self.b[i * n + k] = u[(i, k)];
                    }
                }
            }
        }
    }
}

/// A learned controller's sizes and weights as its component in the diagram has them.
#[derive(Clone, Debug)]
pub struct Block {
    pub inst: String,
    pub nin: usize,
    pub h1: usize,
    pub h2: usize,
    /// the weights in a training's order (`modelica::weight_shapes`): none, the block has none set
    pub theta: Option<Vec<f64>>,
}

impl Block {
    pub fn of(items: &[Item], inst: &str) -> Result<Block, String> {
        let Some(Item::Sym { sym, attrs, .. }) = items.iter().find(|it| matches!(it, Item::Sym { attrs, .. } if attrs.get("InstName").is_some_and(|n| n == inst))) else {
            return Err(format!("{inst}: no component of that name at the diagram's top level"));
        };
        // (the library's block alone: a training runs its twin, not a class of its own)
        if !(sym == "Fabelica.Automation.Learned.MLPController" || sym.ends_with(".Automation.Learned.MLPController") || sym == "Automation.Learned.MLPController" || sym == "Learned.MLPController") {
            return Err(format!("{inst} is a {sym}: a training trains a Fabelica.Automation.Learned.MLPController"));
        }
        let mods = modelica::modifier_values(attrs.get("Modifiers").map_or("", |m| m.as_str()));
        // (its sizes as numbers: they size the training's inputs)
        let int = |k: &str, d: usize| match mods.iter().find(|m| m.0 == k) {
            None => Ok(d),
            Some(m) => m.1.trim().parse::<usize>().ok().filter(|n| *n > 0).ok_or_else(|| format!("{inst}.{k} = {}: a training needs it written as a whole number above 0", m.1.trim())),
        };
        let (nin, h1, h2) = (int("NIn", 1)?, int("H1", 8)?, int("H2", 8)?);
        let shapes = modelica::weight_shapes(nin, h1, h2);
        // (a weight it does not set: its class's, 0; none set: none)
        let mut theta = vec![];
        let mut any = false;
        for (w, dims) in &shapes {
            let want = dims.iter().product::<usize>().max(1);
            let Some(v) = mods.iter().find(|m| m.0 == *w) else {
                theta.extend(std::iter::repeat_n(0.0, want));
                continue;
            };
            any = true;
            let nums: Vec<f64> = v.1.split(|c: char| c == '{' || c == '}' || c == ',').map(str::trim).filter(|x| !x.is_empty()).map(|x| x.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{inst}.{w}: {x} is not a number (a training reads its weights written as numbers)"))).collect::<Result<_, _>>()?;
            if nums.len() != want {
                return Err(format!("{inst}.{w}: {} numbers where its size is {want}", nums.len()));
            }
            theta.extend(nums);
        }
        Ok(Block { inst: inst.into(), nin, h1, h2, theta: any.then_some(theta) })
    }

    /// How many weights.
    pub fn len(&self) -> usize {
        modelica::weight_shapes(self.nin, self.h1, self.h2).iter().map(|s| s.1.iter().product::<usize>()).sum()
    }

    /// The weights as the block's modifiers say them: `W1 = {{..}, ..}`, …
    pub fn modifiers(&self, theta: &[f64]) -> Vec<(String, String)> {
        let mut k = 0;
        modelica::weight_shapes(self.nin, self.h1, self.h2)
            .into_iter()
            .map(|(w, dims)| {
                let take = |k: &mut usize, n: usize| { let s = theta[*k..*k + n].iter().map(|v| number(*v)).collect::<Vec<_>>().join(", "); *k += n; s };
                let v = match dims.as_slice() {
                    [] => take(&mut k, 1),
                    [n] => format!("{{{}}}", take(&mut k, *n)),
                    [r, c] => format!("{{{}}}", (0..*r).map(|_| format!("{{{}}}", take(&mut k, *c))).collect::<Vec<_>>().join(", ")),
                    _ => unreachable!(),
                };
                (w.to_string(), v)
            })
            .collect()
    }

    /// The diagram with these weights in the block's modifiers.
    pub fn written(&self, items: &[Item], theta: &[f64]) -> Vec<Item> {
        let mut items = items.to_vec();
        let set = self.modifiers(theta);
        if let Some(Item::Sym { attrs, .. }) = items.iter_mut().find(|it| matches!(it, Item::Sym { attrs, .. } if attrs.get("InstName").is_some_and(|n| *n == self.inst))) {
            let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
            attrs.insert("Modifiers".into(), modelica::with_modifiers(&mods, &set));
        }
        items
    }
}

/// A weight as the diagram says it: the shortest decimal that reads back as the very number (the
/// diagram runs the weights the training found and checked, not rounded ones).
fn number(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let s = format!("{v:?}");
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

/// What one run of a scenario gave: its cost, the largest excess over a limit (0: none passed),
/// whether it ended a success, whether it failed (rumoca refused a step).
#[derive(Serialize, Clone, Debug, Default)]
pub struct Episode {
    pub cost: f64,
    pub excess: f64,
    pub success: bool,
    pub failed: bool,
    /// why it failed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// A failed run's cost: worse than any that ran, whatever its cost (a candidate with one is ranked
/// last; said as null, and the run as failed).
const FAILED: f64 = f64::INFINITY;

/// A scenario: the start values and parameters a session is made with.
#[derive(Serialize, Clone, Debug)]
pub struct Scenario {
    pub starts: Vec<(String, f64)>,
    pub parameters: Vec<(String, f64)>,
}

fn scenarios(task: &Task, count: usize, seed: u64) -> Vec<Scenario> {
    let mut rng = Rng(seed);
    let draw = |rng: &mut Rng, rs: &[Range]| rs.iter().map(|r| (r.name.clone(), r.min + (r.max - r.min) * rng.uniform())).collect();
    (0..count.max(1)).map(|_| Scenario { starts: draw(&mut rng, &task.starts), parameters: draw(&mut rng, &task.parameters) }).collect()
}

/// The diagram compiled for training, and how a run is made of it.
struct Model {
    c: rumoca::CompilationResult,
    others: Vec<(String, f64)>,
    solver: (rumoca_sim::SimSolverMode, Option<rumoca_sim::BackendOptions>),
    /// the weights' inputs in the training's order
    names: Vec<String>,
    /// the variables read at each sample: the cost's, the limits', the success's
    reads: Vec<String>,
    step: f64,
    /// where an episode starts: the diagram's StartTime
    t0: f64,
    task: Task,
}

impl Model {
    /// The model's inputs: the diagram's own at their start values, the weights.
    fn inputs(&self, theta: &[f64]) -> Vec<(String, f64)> {
        self.others.iter().cloned().chain(self.names.iter().cloned().zip(theta.iter().copied())).collect()
    }

    fn session(&self, sc: &Scenario, theta: &[f64]) -> Result<rumoca_sim::SimulationSession, String> {
        let inputs = self.inputs(theta);
        let opts = rumoca_sim::SimOptions { t_start: self.t0, t_end: self.t0 + self.task.episode, initial_inputs: inputs, param_overrides: sc.parameters.clone(), solver_mode: self.solver.0, backend_options: self.solver.1.clone(), max_wall_seconds: Some(120.0), ..Default::default() };
        modelica::session_from(&self.c, opts, sc.starts.clone())
    }

    /// A run of `s`, its weights `theta` set, from its start.
    fn episode(&self, s: &mut rumoca_sim::SimulationSession, theta: &[f64], fresh: bool) -> Result<Episode, String> {
        // (the session made anew with these weights, as a new one runs, its start's events too)
        if !fresh {
            let set: Vec<(&str, f64)> = self.names.iter().map(|n| n.as_str()).zip(theta.iter().copied()).collect();
            s.reset_with_inputs(self.t0, &set).map_err(|e| e.to_string())?;
        }
        let task = &self.task;
        // (samples a step apart, the last at the episode's end)
        let n = (task.episode / self.step - 1e-9).ceil().max(1.0) as usize;
        let time = |k: usize| self.t0 + (k as f64 * self.step).min(task.episode);
        let (mut cost, mut excess) = (0.0, 0.0f64);
        let mut last = vec![0.0; self.reads.len()];
        for k in 1..=n {
            s.advance_to(time(k)).map_err(|e| format!("at {} s: {e}", time(k)))?;
            let v = s.selected_values(&self.reads).map_err(|e| e.to_string())?;
            for (j, x) in v.iter().enumerate() {
                last[j] = x.ok_or_else(|| format!("{}: not a variable of the model", self.reads[j]))?;
            }
            let at = |name: &str| last[self.reads.iter().position(|r| r == name).unwrap()];
            for t in &task.cost {
                cost += t.weight * (at(&t.variable) - t.target).powi(2);
            }
            for l in &task.limits {
                let e = l.excess(at(&l.variable));
                cost += l.weight * e * e;
                excess = excess.max(e);
            }
        }
        let at = |name: &str| last[self.reads.iter().position(|r| r == name).unwrap()];
        let success = task.success.iter().all(|l| l.excess(at(&l.variable)) == 0.0);
        let cost = cost / n as f64;
        // (a run whose values went past what a number holds: one that failed, the plant gone)
        if !cost.is_finite() {
            return Ok(Episode { cost: FAILED, excess, success: false, failed: true, why: Some("its values went past what a number holds".into()) });
        }
        Ok(Episode { cost, excess, success, failed: false, why: None })
    }
}

/// The trainings stopped, by the numbers their windows gave them (as identification's fits).
static STOPPED: Mutex<std::collections::BTreeSet<u64>> = Mutex::new(std::collections::BTreeSet::new());

/// Training `of` stopped, at its next generation.
pub fn stop(of: u64) {
    STOPPED.lock().unwrap_or_else(|e| e.into_inner()).insert(of);
}
fn stopped(of: u64) -> bool {
    STOPPED.lock().unwrap_or_else(|e| e.into_inner()).contains(&of)
}

/// The trainings going, by their windows' labels: a window closed stops its own.
static OWNED: Mutex<Vec<(String, u64)>> = Mutex::new(vec![]);

/// Training `of` of window `label`, while it lasts.
pub struct Owned(u64);
impl Owned {
    pub fn new(label: &str, of: u64) -> Owned {
        OWNED.lock().unwrap_or_else(|e| e.into_inner()).push((label.to_string(), of));
        Owned(of)
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        OWNED.lock().unwrap_or_else(|e| e.into_inner()).retain(|o| o.1 != self.0);
    }
}

/// The trainings whose windows closed: not checked either, nobody reads their result.
static CLOSED: Mutex<std::collections::BTreeSet<u64>> = Mutex::new(std::collections::BTreeSet::new());

/// Training `of` stopped and not checked: nobody reads its result (its window opened another document).
pub fn abandon(of: u64) {
    CLOSED.lock().unwrap_or_else(|e| e.into_inner()).insert(of);
    stop(of);
}

/// The trainings of window `label` stopped (it is closed).
pub fn stop_window(label: &str) {
    for (_, of) in OWNED.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|o| o.0 == label) {
        CLOSED.lock().unwrap_or_else(|e| e.into_inner()).insert(*of);
        stop(*of);
    }
}

/// A generation done: its number, the best cost so far, this generation's best and median, the step.
#[derive(Serialize, Clone, Debug)]
pub struct Progress {
    /// the training's number (its window's: a stopped one's last generation is not the next one's)
    pub of: u64,
    pub generation: usize,
    pub generations: usize,
    pub best: f64,
    pub gen_best: f64,
    pub gen_median: f64,
    pub sigma: f64,
    pub episodes: usize,
    pub seconds: f64,
}

/// A training done.
#[derive(Serialize, Debug)]
pub struct Learned {
    pub block: String,
    /// the weights found, and as the block's modifiers say them
    pub theta: Vec<f64>,
    pub modifiers: Vec<(String, String)>,
    /// its cost in the training's scenarios (of the runs that ran: `failed` did not), and the start's
    pub cost: f64,
    pub failed: usize,
    pub start_cost: f64,
    pub history: Vec<Progress>,
    /// the validation's scenarios, each run with the weights found and with the baseline alone
    pub validation: Vec<Scenario>,
    pub learned: Vec<Episode>,
    pub baseline: Vec<Episode>,
    /// whether success was judged: the task says what success is
    pub judged: bool,
    pub episodes: usize,
    pub seconds: f64,
    /// stopped before its last generation
    pub stopped: bool,
}

/// Jobs for the workers: per scenario a queue of (candidate, weights); the results by candidate.
struct Work {
    queues: Vec<std::collections::VecDeque<(usize, Arc<Vec<f64>>)>>,
    results: Vec<(usize, usize, Episode)>,
    open: usize,
    done: bool,
}

/// Runs candidates in scenarios on `workers` threads, each keeping a session per scenario it
/// serves: worker k serves the scenarios s with s ≡ k (mod workers) when there are fewer workers
/// than scenarios, else scenario k mod S.
struct Pool<'a> {
    model: &'a Model,
    scenarios: &'a [Scenario],
    work: Arc<(Mutex<Work>, Condvar)>,
}

impl<'a> Pool<'a> {

    /// Each candidate's run in each scenario, by candidate then scenario.
    fn run(&self, thetas: &[Vec<f64>]) -> Vec<Vec<Episode>> {
        let (m, cv) = &*self.work;
        {
            let mut w = m.lock().unwrap_or_else(|e| e.into_inner());
            for (c, theta) in thetas.iter().enumerate() {
                let theta = Arc::new(theta.clone());
                for s in 0..self.scenarios.len() {
                    w.queues[s].push_back((c, theta.clone()));
                }
            }
            w.open = thetas.len() * self.scenarios.len();
            w.results.clear();
        }
        cv.notify_all();
        let mut w = m.lock().unwrap_or_else(|e| e.into_inner());
        while w.open > 0 {
            w = cv.wait(w).unwrap_or_else(|e| e.into_inner());
        }
        let mut out = vec![vec![Episode::default(); self.scenarios.len()]; thetas.len()];
        for (c, s, e) in w.results.drain(..) {
            out[c][s] = e;
        }
        out
    }

    fn worker(&self, mut serves: Vec<usize>) {
        let (m, cv) = &*self.work;
        // (its own scenarios first; idle, one scenario more of another's queue, the longest, its
        // session made for it and kept: a generation does not wait for a scenario few serve)
        let own = serves.len();
        let mut sessions: Vec<Option<rumoca_sim::SimulationSession>> = (0..self.scenarios.len()).map(|_| None).collect();
        loop {
            let job = {
                let mut w = m.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if w.done {
                        return;
                    }
                    if let Some((s, j)) = serves.iter().find_map(|&s| w.queues[s].pop_front().map(|j| (s, j))) {
                        break (s, j);
                    }
                    if serves.len() == own {
                        if let Some(t) = (0..w.queues.len()).filter(|t| !serves.contains(t) && w.queues[*t].len() > 1).max_by_key(|t| w.queues[*t].len()) {
                            serves.push(t);
                            continue;
                        }
                    }
                    w = cv.wait(w).unwrap_or_else(|e| e.into_inner());
                }
            };
            let (s, (c, theta)) = job;
            let ep = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Episode, String> {
                let fresh = sessions[s].is_none();
                if fresh {
                    sessions[s] = Some(self.model.session(&self.scenarios[s], &theta)?);
                }
                self.model.episode(sessions[s].as_mut().unwrap(), &theta, fresh)
            }));
            let ep = match ep {
                Ok(Ok(e)) => e,
                // (a run that failed or panicked: its session made anew for the next)
                Ok(Err(e)) => Episode { cost: FAILED, failed: true, why: Some(e), ..Default::default() },
                Err(_) => Episode { cost: FAILED, failed: true, why: Some("rumoca stopped with a panic".to_string()), ..Default::default() },
            };
            if ep.failed {
                sessions[s] = None;
            }
            let mut w = m.lock().unwrap_or_else(|e| e.into_inner());
            w.results.push((c, s, ep));
            w.open -= 1;
            if w.open == 0 {
                cv.notify_all();
            }
        }
    }
}

/// Runs `f` with a pool of workers over `scenarios`, then ends them.
fn with_pool<R>(model: &Model, scenarios: &[Scenario], f: impl FnOnce(&Pool) -> R) -> R {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let workers = cores.saturating_sub(1).max(1);
    let s = scenarios.len();
    let work = Arc::new((Mutex::new(Work { queues: vec![Default::default(); s], results: vec![], open: 0, done: false }), Condvar::new()));
    let pool = Pool { model, scenarios, work: work.clone() };
    // (the workers ended however `f` ends, a panic too: else the scope would wait for them)
    struct Done(Arc<(Mutex<Work>, Condvar)>);
    impl Drop for Done {
        fn drop(&mut self) {
            self.0 .0.lock().unwrap_or_else(|e| e.into_inner()).done = true;
            self.0 .1.notify_all();
        }
    }
    std::thread::scope(|scope| {
        // (every worker: one scenario each, a scenario's share of them; fewer workers than
        // scenarios, several scenarios each)
        for k in 0..workers {
            let serves: Vec<usize> = if workers >= s { vec![k % s] } else { (0..s).filter(|x| x % workers == k).collect() };
            let pool = &pool;
            scope.spawn(move || pool.worker(serves));
        }
        let _done = Done(work.clone());
        f(&pool)
    })
}

/// The diagram compiled for `task`'s training, its block, and the weights it starts from; what the
/// task names checked against the model first (one session of its first scenario): a variable it
/// reads, a start value it draws (a state's), a parameter, the weights' inputs.
fn prepare(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], task: &Task) -> Result<(Model, Block, Vec<f64>), String> {
    if !(task.episode > 0.0) || task.cost.is_empty() {
        return Err("the task needs an episode longer than 0 s and a cost of at least one term".into());
    }
    if !(task.sigma > 0.0 && task.sigma.is_finite()) {
        return Err(format!("its first step {} is to be above 0: how far the first candidates lie from the start", task.sigma));
    }
    let block = Block::of(items, &task.block)?;
    // (full CMA-ES keeps an n×n covariance and decomposes it: past some thousand weights too much)
    if block.len() > 2000 {
        return Err(format!("{}: {} weights, more than a training takes (2000): fewer neurons (H1, H2) or observations", block.inst, block.len()));
    }
    let (c, others) = modelica::compile_learning(items, dir, libs, &block.inst, (block.nin, block.h1, block.h2))?;
    let text = modelica::write(items)?;
    let (t0, _, interval) = modelica::experiment3(&text);
    let step = task.step.filter(|s| *s > 0.0).unwrap_or(interval);
    let mut reads: Vec<String> = vec![];
    for v in task.cost.iter().map(|t| &t.variable).chain(task.limits.iter().map(|l| &l.variable)).chain(task.success.iter().map(|l| &l.variable)) {
        if v.trim().is_empty() {
            return Err("a cost term, limit or success without its variable".into());
        }
        if !reads.contains(v) {
            reads.push(v.clone());
        }
    }
    let theta0 = block.theta.clone().unwrap_or_else(|| vec![0.0; block.len()]);
    let mut model = Model { c, others, solver: modelica::solver_options(&text), names: vec![], reads, step, t0, task: task.clone() };
    // (the weights' inputs by the names the model gives them: `learn__W1[1,2]`, row-major)
    for (w, dims) in modelica::weight_shapes(block.nin, block.h1, block.h2) {
        let mut idx = vec![1usize; dims.len()];
        for _ in 0..dims.iter().product::<usize>().max(1) {
            model.names.push(if dims.is_empty() { format!("learn__{w}") } else { format!("learn__{w}[{}]", idx.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")) });
            for d in (0..dims.len()).rev() {
                idx[d] += 1;
                if idx[d] <= dims[d] {
                    break;
                }
                idx[d] = 1;
            }
        }
    }
    // (a start value drawn for something that is no state: the scenarios would not differ in it)
    let first = &scenarios(task, 1, task.seed)[0];
    if let Some(r) = task.starts.iter().find(|r| r.name.trim().is_empty()) {
        return Err(format!("a start value drawn without its state's name (from {} to {})", r.min, r.max));
    }
    if !task.starts.is_empty() {
        let opts = rumoca_sim::SimOptions { t_start: model.t0, t_end: model.t0 + task.episode, initial_inputs: model.inputs(&theta0), solver_mode: model.solver.0, backend_options: model.solver.1.clone(), ..Default::default() };
        let probe = rumoca_sim::eval_dae_at(&model.c.dae, &opts, &[], model.t0).map_err(|e| format!("the model's states: {e}"))?;
        if let Some(r) = task.starts.iter().find(|r| !probe.state_names.contains(&r.name)) {
            return Err(format!("{}: no state of the model, its start value cannot be drawn (a state is a variable the model integrates; a parameter that sets one's start counts as none)", r.name));
        }
    }
    let mut s = model.session(first, &theta0).map_err(|e| format!("a run of its first scenario: {e}"))?;
    s.advance_to(model.t0 + model.step.min(task.episode)).map_err(|e| format!("a run of its first scenario: {e}"))?;
    let got = s.selected_values(&model.reads).map_err(|e| e.to_string())?;
    if let Some(k) = got.iter().position(|v| v.is_none()) {
        return Err(format!("{}: not a variable of the model (a cost term's, a limit's or a success's)", model.reads[k]));
    }
    Ok((model, block, theta0))
}

/// Trains `task`'s block on the diagram `items` (training `of`, by which it is stopped),
/// `say` told each generation.
pub fn train(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], task: &Task, of: u64, say: &dyn Fn(&Progress)) -> Result<Learned, String> {
    let t0 = std::time::Instant::now();
    let (model, block, theta0) = prepare(items, dir, libs, task)?;
    // (nothing drawn: every scenario alike, one is enough, for the validation too)
    let alike = task.starts.is_empty() && task.parameters.is_empty();
    let train_sc = scenarios(task, if alike { 1 } else { task.scenarios }, task.seed);
    // (a candidate's runs: first how many failed, then the mean cost of those that ran; one that
    // ran in none, infinitely bad)
    let judge = |eps: &[Episode]| {
        let ran: Vec<f64> = eps.iter().filter(|e| !e.failed).map(|e| e.cost).collect();
        (eps.len() - ran.len(), if ran.is_empty() { f64::INFINITY } else { ran.iter().sum::<f64>() / ran.len() as f64 })
    };
    let better = |a: (usize, f64), b: (usize, f64)| a.0 < b.0 || (a.0 == b.0 && a.1 < b.1);
    let mut cma = Cma::new(theta0.clone(), task.sigma, task.population, task.seed);
    let mut history = vec![];
    let (mut best, mut best_cost, mut start_cost, mut episodes, mut was_stopped) = (theta0.clone(), (0usize, f64::INFINITY), f64::INFINITY, 0usize, false);
    with_pool(&model, &train_sc, |pool| {
        // (where it starts, counted too: a training never ends worse than it began)
        // (the start runs in every scenario: one where it does not is one the plant fails in, said)
        let start = pool.run(std::slice::from_ref(&theta0));
        if let Some(k) = start[0].iter().position(|e| e.failed) {
            let sc = &train_sc[k];
            let drawn: Vec<String> = sc.starts.iter().chain(&sc.parameters).map(|(n, v)| format!("{n} = {v:.6}")).collect();
            return Err(format!("the start's run of scenario {} ({}) failed: {}", k + 1, if drawn.is_empty() { "as the diagram is".to_string() } else { drawn.join(", ") }, start[0][k].why.clone().unwrap_or_default()));
        }
        best_cost = judge(&start[0]);
        start_cost = best_cost.1;
        episodes += train_sc.len();
        for g in 1..=task.generations {
            if stopped(of) {
                was_stopped = true;
                break;
            }
            let xs = cma.ask();
            let runs = pool.run(&xs);
            episodes += xs.len() * train_sc.len();
            let judged: Vec<(usize, f64)> = runs.iter().map(|r| judge(r)).collect();
            for (x, c) in xs.iter().zip(&judged) {
                if better(*c, best_cost) {
                    best_cost = *c;
                    best = x.clone();
                }
            }
            // (CMA-ES goes by their order alone: told their ranks)
            let mut order: Vec<usize> = (0..xs.len()).collect();
            order.sort_by(|a, b| judged[*a].0.cmp(&judged[*b].0).then(judged[*a].1.total_cmp(&judged[*b].1)));
            let mut ranks = vec![0.0; xs.len()];
            for (r, k) in order.iter().enumerate() {
                ranks[*k] = r as f64;
            }
            cma.tell(&xs, &ranks);
            let costs: Vec<f64> = order.iter().map(|k| if judged[*k].0 > 0 { f64::INFINITY } else { judged[*k].1 }).collect();
            let p = Progress { of, generation: g, generations: task.generations, best: best_cost.1, gen_best: costs[0], gen_median: costs[costs.len() / 2], sigma: cma.sigma, episodes, seconds: t0.elapsed().as_secs_f64() };
            say(&p);
            history.push(p);
        }
        // (its window closed or another document opened: nothing more run, nobody reads it)
        if CLOSED.lock().unwrap_or_else(|e| e.into_inner()).contains(&of) {
            return Ok(());
        }
        // (the distribution's mean too: often better than the best of one generation)
        let m = pool.run(std::slice::from_ref(&cma.mean));
        episodes += train_sc.len();
        if better(judge(&m[0]), best_cost) {
            best = cma.mean.clone();
            best_cost = judge(&m[0]);
        }
        Ok(())
    })?;
    if CLOSED.lock().unwrap_or_else(|e| e.into_inner()).contains(&of) {
        return Err("its window was closed, or another document opened".into());
    }
    // the validation: other scenarios, the weights found and the baseline alone (weights at 0)
    let valid = scenarios(task, if alike { 1 } else { task.validation }, task.seed.wrapping_add(0x9E37_79B9));
    let zero = vec![0.0; block.len()];
    let runs = with_pool(&model, &valid, |pool| pool.run(&[best.clone(), zero]));
    episodes += 2 * valid.len();
    let mut runs = runs.into_iter();
    Ok(Learned { block: block.inst.clone(), modifiers: block.modifiers(&best), cost: best_cost.1, failed: best_cost.0, start_cost, judged: !task.success.is_empty(), theta: best, history, validation: valid, learned: runs.next().unwrap(), baseline: runs.next().unwrap(), episodes, seconds: t0.elapsed().as_secs_f64(), stopped: was_stopped })
}

/// A diagram's project's library folders, as its fabelica.json lists them (none: none).
pub fn project_libraries(path: &std::path::Path) -> Vec<String> {
    let read = || -> Option<Vec<String>> {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::modelica::project_file(path.parent()?)).ok()?).ok()?;
        Some(v.get("libraries")?.as_array()?.iter().filter_map(|l| l.as_str().map(str::to_string)).collect())
    };
    read().unwrap_or_default()
}

/// A diagram's training task as its project's fabelica.json keeps it (`learn`, by its file name).
pub fn task_of(path: &std::path::Path) -> Result<Task, String> {
    let dir = path.parent().ok_or("the diagram's folder")?;
    let file = path.file_name().and_then(|f| f.to_str()).ok_or("the diagram's file name")?;
    let project = std::fs::read_to_string(crate::modelica::project_file(dir)).map_err(|_| format!("no fabelica.json beside {file}: its task is kept there, under learn"))?;
    let v: serde_json::Value = serde_json::from_str(&project).map_err(|e| format!("fabelica.json: {e}"))?;
    let t = v.get("learn").and_then(|l| l.get(file)).ok_or_else(|| format!("fabelica.json has no task for {file} (learn → {file})"))?;
    serde_json::from_value(t.clone()).map_err(|e| format!("fabelica.json, the task of {file}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CMA-ES finds the minimum of functions whose minimum is known: a sphere, an ellipsoid of
    /// condition 1e6 (its covariance has to learn the axes) and Rosenbrock's valley, within the
    /// evaluations the tutorial's implementation needs.
    #[test]
    fn cma_es_finds_known_minima() {
        let fs: [(&str, fn(&[f64]) -> f64, usize, usize); 3] = [
            ("sphere", |x| x.iter().map(|v| v * v).sum(), 10, 4000),
            ("ellipsoid", |x| x.iter().enumerate().map(|(i, v)| 1e6f64.powf(i as f64 / (x.len() - 1) as f64) * v * v).sum(), 10, 20000),
            ("rosenbrock", |x| x.windows(2).map(|w| 100.0 * (w[1] - w[0] * w[0]).powi(2) + (1.0 - w[0]).powi(2)).sum(), 8, 30000),
        ];
        for (name, f, n, budget) in fs {
            let mut cma = Cma::new(vec![0.5; n], 0.5, 0, 7);
            let (mut best, mut evals) = (f64::INFINITY, 0);
            while evals < budget && best > 1e-10 {
                let xs = cma.ask();
                let c: Vec<f64> = xs.iter().map(|x| f(x)).collect();
                best = c.iter().copied().fold(best, f64::min);
                evals += xs.len();
                cma.tell(&xs, &c);
            }
            assert!(best <= 1e-10, "{name}: {best} after {evals} evaluations");
        }
        // (the same seed, the same search)
        let run = || { let mut c = Cma::new(vec![1.0; 5], 0.3, 0, 3); let xs = c.ask(); c.tell(&xs, &xs.iter().map(|x| x[0]).collect::<Vec<_>>()); c.ask() };
        assert_eq!(run(), run());
    }

    #[test]
    fn a_weight_is_written_as_it_reads_back() {
        let vs = [0.0, 1.0, -0.5, 0.1234567890123, 123456.789, 1.0e-7, -2.5e-3, 1.0 / 3.0];
        assert_eq!(vs.map(number)[..7], ["0", "1", "-0.5", "0.1234567890123", "123456.789", "1e-7", "-0.0025"]);
        assert!(vs.iter().all(|v| number(*v).parse::<f64>().unwrap() == *v));
    }

    const PL: &str = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";

    fn task(json: &str) -> Task {
        serde_json::from_str(json).unwrap()
    }

    /// A session made with one candidate's weights, reset and given another's, runs as a new
    /// session made with the other's, its first cycle too: x' = Y as a hold samples it, from a
    /// correction of 0 (A) or of tanh(2) (B, its output bias), Ts 0.1 s, sampled every 0.02 s.
    #[test]
    fn a_reset_session_runs_as_a_new_one() {
        // (x integrates a hold that samples the block's output at the start: downstream of it,
        // sampled logic sees the candidate's first value too)
        let src = format!("model Hold\n  Real x(start = 0, fixed = true);\n  discrete Real held(start = 0, fixed = true);\n  Fabelica.Automation.Learned.MLPController net(NIn = 1, H1 = 1, H2 = 1, ResidualMax = 1, Ts = 0.1) {PL};\nequation\n  net.X[1] = 1;\n  net.Baseline = 0;\n  when sample(0, 0.1) then\n    held = net.Y;\n  end when;\n  der(x) = held;\n  annotation(experiment(StopTime = 1, Interval = 0.02));\nend Hold;\n");
        let t = task(r#"{"block": "net", "episode": 0.3, "step": 0.02, "cost": [{"variable": "x"}]}"#);
        let (model, block, _) = prepare(&crate::modelica::load(&src), None, &[], &t).unwrap_or_else(|e| panic!("{e}"));
        let a = vec![0.0; block.len()];
        let mut b = a.clone();
        *b.last_mut().unwrap() = 2.0;
        let sc = &scenarios(&t, 1, 0)[0];
        let mut fresh = model.session(sc, &b).unwrap();
        let want = model.episode(&mut fresh, &b, true).unwrap().cost;
        let mut reused = model.session(sc, &a).unwrap();
        let zero = model.episode(&mut reused, &a, true).unwrap().cost;
        let got = model.episode(&mut reused, &b, false).unwrap().cost;
        // (x = 0.964 t from t = 0: its mean square over 0.02 .. 0.3 s)
        let by_hand = (1..=15).map(|k| (2f64.tanh() * k as f64 * 0.02).powi(2)).sum::<f64>() / 15.0;
        assert!(zero == 0.0 && (want - by_hand).abs() < 1e-6 * by_hand, "A {zero}, B new {want}, by hand {by_hand}");
        assert!((got - want).abs() < 1e-9 * want, "B after a reset {got}, B new {want}");
    }

    /// A training learns a mapping it is told: Y = 0.8 sin(t) from X = sin(t), its baseline 0. Its
    /// cost falls to a hundredth of the baseline's; the validation, the same scenario run in a new
    /// session, gives the very cost the training's reset sessions gave (a session reset and given
    /// new weights runs as a new one).
    #[test]
    fn a_training_learns_a_mapping() {
        let src = format!("model Fit\n  Fabelica.Automation.Learned.MLPController net(NIn = 1, H1 = 3, H2 = 3, ResidualMax = 2, Ts = 0.05) {PL};\n  Fabelica.Interfaces.RealOutput E {PL};\nequation\n  net.X[1] = sin(time);\n  net.Baseline = 0;\n  E = net.Y - 0.8*sin(time);\n  annotation(experiment(StopTime = 6.3, Interval = 0.05));\nend Fit;\n");
        let items = crate::modelica::load(&src);
        let t = task(r#"{"block": "net", "episode": 6.3, "cost": [{"variable": "E"}], "scenarios": 1, "validation": 2, "generations": 250, "seed": 1}"#);
        let r = train(&items, None, &[], &t, 0, &|_| {}).unwrap_or_else(|e| panic!("{e}"));
        let base = r.baseline[0].cost;
        assert!((base - 0.32).abs() < 0.02, "the baseline's cost {base}: mean of (0.8 sin t)^2 over a period");
        assert!(r.cost < 0.01 * base && r.cost <= r.start_cost, "learned {} against the baseline's {base}; in new sessions {:?}; {:?}", r.cost, r.learned, r.history.last());
        assert!(r.learned.iter().all(|e| (e.cost - r.cost).abs() <= 1e-9 * r.cost.max(1e-12)), "{} in the training, {:?} in new sessions", r.cost, r.learned);
        // (written into the diagram: the block's modifiers, read back as the same weights)
        let block = Block::of(&items, "net").unwrap();
        let back = Block::of(&crate::modelica::load(&crate::modelica::write(&block.written(&items, &r.theta)).unwrap()), "net").unwrap();
        let theta = back.theta.unwrap();
        assert!(theta.iter().zip(&r.theta).all(|(a, b)| (a - b).abs() <= 1e-5 * b.abs().max(1.0)), "{theta:?} read back, {:?} found", r.theta);
    }

    /// A training learns to control: an integrator x' = u, started anywhere in -1 .. 1, its cost
    /// x^2 + 0.1 u^2 (the best linear law u = -3.16 x); the baseline, u = 0, leaves x where it starts.
    #[test]
    fn a_training_learns_to_control_an_integrator() {
        let src = format!("model Integ\n  Real x(start = 0.5, fixed = true);\n  Fabelica.Automation.Learned.MLPController net(NIn = 1, H1 = 4, H2 = 4, ResidualMax = 5, Ts = 0.05) {PL};\n  Fabelica.Interfaces.RealOutput U {PL};\nequation\n  der(x) = net.Y;\n  net.X[1] = x;\n  net.Baseline = 0;\n  U = net.Y;\n  annotation(experiment(StopTime = 5, Interval = 0.05));\nend Integ;\n");
        let items = crate::modelica::load(&src);
        let t = task(r#"{"block": "net", "episode": 5, "cost": [{"variable": "x"}, {"variable": "U", "weight": 0.1}], "starts": [{"name": "x", "min": -1, "max": 1}], "scenarios": 6, "validation": 8, "generations": 250, "seed": 2}"#);
        let r = train(&items, None, &[], &t, 0, &|_| {}).unwrap_or_else(|e| panic!("{e}"));
        let mean = |e: &[Episode]| e.iter().map(|e| e.cost).sum::<f64>() / e.len() as f64;
        let (l, b) = (mean(&r.learned), mean(&r.baseline));
        assert!(r.learned.iter().chain(&r.baseline).all(|e| !e.failed), "{r:?}");
        assert!(l < 0.25 * b, "validation: learned {l}, baseline {b}; in the training {} from {}; {:?}", r.cost, r.start_cost, r.history.last());
    }

    /// Step 0 of the plan: what an episode of the pendulum costs, compiled once, run again with
    /// other parameters (as a training runs it), alone and on all cores.
    #[test]
    #[ignore]
    fn episode_cost() {
        use std::time::Instant;
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples"));
        let text = std::fs::read_to_string(dir.join("InvertedPendulum.mo")).unwrap();
        let items = crate::modelica::load(&text);
        let t0 = Instant::now();
        let (c, _, others) = crate::modelica::compile_driven(&items, Some(dir), &[], &[]).unwrap();
        eprintln!("compile: {:?}", t0.elapsed());
        let (solver, backend_options) = crate::modelica::solver_options(&text);
        let opts = rumoca_sim::SimOptions { t_start: 0.0, t_end: 30.0, initial_inputs: others.clone(), solver_mode: solver, backend_options, ..Default::default() };
        let t1 = Instant::now();
        let mut s = crate::modelica::session_from(&c, opts, vec![]).unwrap();
        eprintln!("a session: {:?}", t1.elapsed());
        for _ in 0..3 {
            let t1 = Instant::now();
            s.reset(0.0).unwrap();
            for k in 1..=1500 {
                s.advance_to(k as f64 * 0.02).unwrap();
            }
            eprintln!("an episode of 30 s after a reset: {:?}", t1.elapsed());
        }
    }
}
