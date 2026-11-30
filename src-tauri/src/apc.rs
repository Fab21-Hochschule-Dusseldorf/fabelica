//! The APC process: `fabelica --apc plant.apc` runs a model predictive controller of a plant's full
//! model beside a PLC (docs/explanation/advanced-process-control.md). Each cycle it steps the model
//! with what the plant got (its estimate of the plant's state; the measurement less the model an
//! offset of each controlled variable), linearizes the model there exactly (rumoca), predicts by
//! that linearization from the point on (its drift there with the moves held, and each move's step
//! response) and solves the moves' quadratic problem: successive linearization. It reads and writes
//! the PLC by OPC UA, serves its own state as an OPC UA server, and gives the PLC's LinearMPC its
//! model at the plant's present point every so often.

use crate::linear::{expm, Lin};
use faer::Mat;
use serde::Deserialize;
use std::path::{Path, PathBuf};

fn hundred() -> f64 {
    100.0
}
fn half() -> f64 {
    0.5
}
fn one() -> f64 {
    1.0
}
fn big() -> f64 {
    1e10
}
fn minus_big() -> f64 {
    -1e10
}
fn three() -> usize {
    3
}
fn ten() -> usize {
    10
}
fn thousand() -> f64 {
    1000.0
}
fn five_minutes() -> f64 {
    300.0
}
fn most_of_it() -> f64 {
    0.8
}

/// A manipulated variable: an input of the model (a part's open input, `v201.Position`, or the
/// diagram's own), where the APC writes it in the PLC (`node`) and where the PLC says what it
/// applies (`read`; none: what it was sent), its limits and the weight of its moves.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Mv {
    pub name: String,
    #[serde(default)]
    pub node: Option<String>,
    #[serde(default)]
    pub read: Option<String>,
    #[serde(default)]
    pub min: f64,
    #[serde(default = "hundred")]
    pub max: f64,
    #[serde(default = "half")]
    pub move_weight: f64,
}

/// A controlled variable: a variable of the model, where the PLC has it measured, its set point,
/// its limits (soft) and its weight.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Cv {
    pub name: String,
    #[serde(default)]
    pub node: Option<String>,
    pub setpoint: f64,
    #[serde(default = "minus_big")]
    pub min: f64,
    #[serde(default = "big")]
    pub max: f64,
    #[serde(default = "one")]
    pub weight: f64,
}

/// A measured disturbance: an input of the model, where the PLC has it measured.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Dv {
    pub name: String,
    #[serde(default)]
    pub node: Option<String>,
}

/// The PLC: its OPC UA endpoint, the node the APC counts its heartbeat up in, the node by which
/// the PLC lets it write (none: it writes; the PLC sets it while it takes the APC's moves), the
/// nodes of its handshake: `sequence` counted up after each set of moves is written whole (the PLC
/// takes a set when it changes), `quality` 1 for a cycle whose moves were written, 0 for one that
/// was not (late, failed, standby).
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Plc {
    pub endpoint: String,
    #[serde(default)]
    pub heartbeat: Option<String>,
    #[serde(default)]
    pub enable: Option<String>,
    #[serde(default)]
    pub sequence: Option<String>,
    #[serde(default)]
    pub quality: Option<String>,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub secure: bool,
}

/// The PLC's LinearMPC given the model of one channel (`mv` → `cv`) at the plant's present point:
/// every `every` seconds, and when the MV has moved by `change` of its range since; the nodes of
/// its parameters (`f` its drift there, `version` counted up once all are written: the PLC takes
/// the model as it changes), its number of states.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Relinearize {
    #[serde(default = "five_minutes")]
    pub every: f64,
    pub mv: String,
    pub cv: String,
    pub states: usize,
    pub a: String,
    pub b: String,
    pub c: String,
    pub d: String,
    pub u0: String,
    pub y0: String,
    #[serde(default)]
    pub f: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub change: Option<f64>,
}

/// How the APC estimates the plant's state: the model stepped with what the plant got, the
/// measurement less the model each CV's offset (filtered by `offset_filter`). (An extended Kalman
/// filter and a moving horizon estimator are the next kinds.)
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Estimator {
    #[default]
    Bias,
}

/// Where the APC's model starts: its diagram's start values, or the steady state at what the plant
/// has at the first cycle.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    #[default]
    Model,
    Trim,
}

/// How it predicts: by the model linearized where it is now (its drift there with the MVs held,
/// each move's response: one linearization a cycle), or along the plan (the model simulated with
/// last cycle's plan, linearized where each move starts: the prediction follows the plant's
/// nonlinearity within the horizon too, at a linearization a move and a simulation a cycle).
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Prediction {
    #[default]
    Current,
    Trajectory,
}

/// An APC application (a `.apc` file, JSON).
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// the plant's model: a diagram, beside the .apc file
    pub model: String,
    #[serde(default)]
    pub libraries: Vec<String>,
    /// its cycle, s
    pub cycle: f64,
    /// how far it predicts, s
    pub horizon: f64,
    #[serde(default = "three")]
    pub moves: usize,
    #[serde(default = "ten")]
    pub steps_per_move: usize,
    #[serde(default = "thousand")]
    pub limit_weight: f64,
    #[serde(default)]
    pub start: Start,
    #[serde(default)]
    pub estimator: Estimator,
    #[serde(default)]
    pub prediction: Prediction,
    /// how much of a cycle's offset it takes (1: all; less: the offset filtered, b = (1 - a) b + a e)
    #[serde(default = "one")]
    pub offset_filter: f64,
    /// the part of a cycle its moves must be ready in (0.8): later, they are not written
    #[serde(default = "most_of_it")]
    pub deadline: f64,
    pub mvs: Vec<Mv>,
    pub cvs: Vec<Cv>,
    #[serde(default)]
    pub dvs: Vec<Dv>,
    #[serde(default)]
    pub plc: Option<Plc>,
    /// its own OPC UA server's port (none: no server)
    #[serde(default)]
    pub server: Option<u16>,
    #[serde(default)]
    pub relinearize: Option<Relinearize>,
}

impl Config {
    pub fn read(path: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let c: Config = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if c.mvs.is_empty() || c.cvs.is_empty() {
            return Err(format!("{}: an APC needs a manipulated and a controlled variable at least", path.display()));
        }
        if !(c.cycle > 0.0 && c.horizon > 0.0 && c.moves > 0 && c.steps_per_move > 0) {
            return Err(format!("{}: its cycle, horizon, moves and steps_per_move must be above 0", path.display()));
        }
        if !(c.offset_filter > 0.0 && c.offset_filter <= 1.0 && c.deadline > 0.0 && c.deadline <= 1.0) {
            return Err(format!("{}: its offset_filter and deadline must be above 0 and at most 1", path.display()));
        }
        if let Some(m) = c.mvs.iter().find(|m| !(m.max >= m.min)) {
            return Err(format!("{}: {}'s max below its min", path.display(), m.name));
        }
        Ok(c)
    }
}

/// What a cycle came to: the moves to send now, the controlled variables predicted over
/// the horizon with it, the model's values and their offsets, the linearization it predicted by.
pub struct Cycle {
    pub mvs: Vec<f64>,
    pub predicted: Vec<Vec<f64>>,
    pub model: Vec<f64>,
    pub offsets: Vec<f64>,
    pub lin: Lin,
    /// the states' drift at the point (dx/dt with the MVs as applied)
    pub drift: Vec<f64>,
}

/// The APC's computation, without its PLC: the model compiled, its estimate of the plant.
pub struct Engine {
    pub cfg: Config,
    c: rumoca::CompilationResult,
    /// the model's inputs: the manipulated variables', then the disturbances'
    inputs: Vec<String>,
    /// its other inputs, at their start values
    others: Vec<(String, f64)>,
    est: Option<rumoca_sim::SimulationSession>,
    plan: Vec<Vec<f64>>,
    offsets: Vec<f64>,
}

impl Engine {
    /// The model of `cfg`, its files beside `dir`.
    pub fn new(cfg: Config, dir: &Path) -> Result<Engine, String> {
        let path = dir.join(&cfg.model);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let items = crate::modelica::load(&text);
        // (a folder beside the file, or a library of GitHub's as installed: github:owner/repo@version)
        let libs = cfg.libraries.iter().map(|l| Ok(crate::modelica::github_installed(l)?.unwrap_or_else(|| dir.join(l)))).collect::<Result<Vec<PathBuf>, String>>()?;
        let names: Vec<String> = cfg.mvs.iter().map(|m| m.name.clone()).chain(cfg.dvs.iter().map(|d| d.name.clone())).collect();
        let (c, inputs, others) = crate::modelica::compile_driven(&items, path.parent(), &libs, &names)?;
        Ok(Engine { cfg, c, inputs, others, est: None, plan: vec![], offsets: vec![] })
    }

    fn opts(&self, t: f64, u: &[(String, f64)]) -> rumoca_sim::SimOptions {
        rumoca_sim::SimOptions { t_start: t, t_end: t + 1e7, initial_inputs: u.to_vec(), solver_mode: rumoca_sim::SimSolverMode::RkLike, ..Default::default() }
    }

    /// A cycle at time `t`: the controlled variables measured, the manipulated variables as the
    /// plant applies them, the disturbances measured; `cvs` the controlled variables' set points and
    /// limits now (an operator's), `mvs` the manipulated variables' limits.
    pub fn cycle(&mut self, t: f64, measured: &[f64], applied: &[f64], dvs: &[f64], cvs: &[Cv], mvs: &[Mv]) -> Result<Cycle, String> {
        let (nu, ny) = (self.cfg.mvs.len(), self.cfg.cvs.len());
        let err = |e: rumoca_sim::SimulationDiagnosticError| e.to_string();
        let u: Vec<(String, f64)> = self.inputs.iter().cloned().zip(applied.iter().chain(dvs).copied()).chain(self.others.iter().cloned()).collect();
        // the estimate: the model stepped with what the plant got; at the first cycle, from its
        // start values or its steady state at what the plant has then
        if self.est.is_none() {
            let states = match self.cfg.start {
                Start::Model => vec![],
                Start::Trim => rumoca_sim::trim_dae(&self.c.dae, &self.opts(t, &u), &rumoca_sim::TrimRequest { t, states: vec![], lenient_states: true, inputs: u.clone(), fixed_states: vec![] }).map_err(err)?.states,
            };
            self.est = Some(crate::modelica::session_from(&self.c, self.opts(t, &u), states)?);
            self.plan = applied.iter().map(|v| vec![*v; self.cfg.moves]).collect();
        }
        let est = self.est.as_mut().unwrap();
        est.ensure_end_time(t);
        est.advance_to(t).map_err(err)?;
        // (what the plant gets from now on, until the next cycle)
        est.set_inputs(&u.iter().map(|(n, v)| (n.as_str(), *v)).collect::<Vec<_>>()).map_err(err)?;
        let state: Vec<(String, f64)> = est.state().map_err(err)?.values.into_iter().collect();
        let model: Vec<f64> = self.cfg.cvs.iter().map(|c| est.get(&c.name).map_err(err)?.ok_or_else(|| format!("{}: not a variable of the model", c.name))).collect::<Result<_, _>>()?;
        // the model linearized where it is: its drift there, each manipulated variable's effect;
        // the manipulated variables a tenth of their range off their stops (a valve shut moves
        // nothing at its stop: there its effect is 0), what they lack of that a drift too
        let at: Vec<f64> = applied.iter().zip(mvs).map(|(a, m)| {
            let r = 0.1 * (m.max - m.min);
            if r > 0.0 { a.clamp(m.min + r, m.max - r) } else { *a }
        }).collect();
        let ul: Vec<(String, f64)> = self.inputs.iter().cloned().zip(at.iter().chain(dvs).copied()).chain(self.others.iter().cloned()).collect();
        let req = rumoca_sim::LinearizationRequest {
            t,
            states: state,
            lenient_states: true,
            inputs: ul.clone(),
            input_names: self.inputs[..nu].to_vec(),
            output_names: self.cfg.cvs.iter().map(|c| c.name.clone()).collect(),
        };
        let lin = rumoca_sim::linearize_dae(&self.c.dae, &self.opts(t, &ul), &req).map_err(err)?;
        let drift: Vec<f64> = (0..lin.states.len()).map(|i| lin.state_derivatives[i] + (0..nu).map(|k| lin.b[i][k] * (applied[k] - at[k])).sum::<f64>()).collect();
        // (the estimate's correction: the offset, filtered; the place of a Kalman filter's)
        let a = match self.cfg.estimator {
            Estimator::Bias if !self.offsets.is_empty() => self.cfg.offset_filter,
            Estimator::Bias => 1.0,
        };
        let offsets: Vec<f64> = measured.iter().zip(&model).enumerate().map(|(k, (m, y))| (1.0 - a) * self.offsets.get(k).copied().unwrap_or(0.0) + a * (m - y)).collect();
        self.offsets = offsets.clone();
        let n = lin.states.len();
        let dt = self.cfg.horizon / (self.cfg.moves * self.cfg.steps_per_move) as f64;
        // (exactly discretized: exp([A, B, f0; 0, 0, 0] dt) = [Phi, Gam, Gf; 0, I, 0])
        let m = n + nu + 1;
        let aug = Mat::<f64>::from_fn(m, m, |i, j| {
            if i >= n {
                0.0
            } else if j < n {
                lin.a[i][j] * dt
            } else if j < n + nu {
                lin.b[i][j - n] * dt
            } else {
                drift[i] * dt
            }
        });
        let e = expm(&aug);
        let steps = self.cfg.moves * self.cfg.steps_per_move;
        // the plan: last cycle's one move on, within the limits now
        let start: Vec<Vec<f64>> = self.plan.iter().enumerate().map(|(mv, p)| (0..self.cfg.moves).map(|k| p[(k + 1).min(p.len() - 1)].clamp(mvs[mv].min, mvs[mv].max)).collect()).collect();
        let (free, g, base) = match self.cfg.prediction {
            Prediction::Current => {
                let step = |z: &[f64], v: &[f64], drift: f64| -> Vec<f64> {
                    (0..n).map(|i| (0..n).map(|j| e[(i, j)] * z[j]).sum::<f64>() + (0..nu).map(|k| e[(i, n + k)] * v[k]).sum::<f64>() + e[(i, n + nu)] * drift).collect()
                };
                let out = |z: &[f64], v: &[f64], c: usize| (0..n).map(|j| lin.c[c][j] * z[j]).sum::<f64>() + (0..nu).map(|k| lin.d[c][k] * v[k]).sum::<f64>();
                // the free response (the moves held where they are: its drift) and the step responses
                let mut free = vec![vec![0.0; steps]; ny];
                let mut z = vec![0.0; n];
                for s in 0..steps {
                    z = step(&z, &vec![0.0; nu], 1.0);
                    for c in 0..ny {
                        free[c][s] = model[c] + offsets[c] + out(&z, &vec![0.0; nu], c);
                    }
                }
                // g[c][s][k][mv]: a unit of manipulated variable mv over move k alone
                let mut g = vec![vec![vec![vec![0.0; nu]; self.cfg.moves]; steps]; ny];
                for mv in 0..nu {
                    for k in 0..self.cfg.moves {
                        let mut z = vec![0.0; n];
                        for s in 0..steps {
                            let mut v = vec![0.0; nu];
                            v[mv] = if s / self.cfg.steps_per_move == k { 1.0 } else { 0.0 };
                            z = step(&z, &v, 0.0);
                            for c in 0..ny {
                                g[c][s][k][mv] = out(&z, &v, c);
                            }
                        }
                    }
                }
                (free, g, applied.iter().map(|a| vec![*a; self.cfg.moves]).collect::<Vec<_>>())
            }
            Prediction::Trajectory => {
                let state: Vec<(String, f64)> = self.est.as_ref().unwrap().state().map_err(err)?.values.into_iter().collect();
                let (free, g) = self.along(t, state, &start, dvs, mvs, &offsets)?;
                (free, g, start.clone())
            }
        };
        let (plan, predicted) = plan(&free, &g, &start, &base, applied, cvs, mvs, self.cfg.limit_weight);
        self.plan = plan.clone();
        let lin = Lin {
            a: lin.a,
            b: lin.b,
            c: lin.c,
            d: lin.d,
            states: lin.states,
            inputs: self.cfg.mvs.iter().map(|m| m.name.clone()).collect(),
            outputs: self.cfg.cvs.iter().map(|c| c.name.clone()).collect(),
        };
        Ok(Cycle { mvs: plan.iter().map(|p| p[0]).collect(), predicted, model, offsets, lin, drift })
    }

    /// The prediction along `plan`: the model simulated from `state` with the plan's moves (its
    /// free response, the offsets added), linearized where each move starts (the MVs a tenth of
    /// their range off their stops), each move's response by those linearizations in turn
    /// (g[c][s][k][mv]: a unit of mv over move k, against the plan).
    #[allow(clippy::type_complexity)]
    fn along(&self, t: f64, state: Vec<(String, f64)>, plan: &[Vec<f64>], dvs: &[f64], mvs: &[Mv], offsets: &[f64]) -> Result<(Vec<Vec<f64>>, Vec<Vec<Vec<Vec<f64>>>>), String> {
        let (nu, ny, moves, spm) = (self.cfg.mvs.len(), self.cfg.cvs.len(), self.cfg.moves, self.cfg.steps_per_move);
        let dt = self.cfg.horizon / (moves * spm) as f64;
        let err = |e: rumoca_sim::SimulationDiagnosticError| e.to_string();
        let inputs = |k: usize, off: bool| -> Vec<(String, f64)> {
            let u = (0..nu).map(|mv| {
                let r = if off { 0.1 * (mvs[mv].max - mvs[mv].min) } else { 0.0 };
                if r > 0.0 { plan[mv][k].clamp(mvs[mv].min + r, mvs[mv].max - r) } else { plan[mv][k] }
            });
            self.inputs.iter().cloned().zip(u.chain(dvs.iter().copied())).chain(self.others.iter().cloned()).collect()
        };
        let mut sim = crate::modelica::session_from(&self.c, self.opts(t, &inputs(0, false)), state)?;
        let mut free = vec![vec![0.0; moves * spm]; ny];
        let mut blocks = vec![];
        let mut names: Option<Vec<String>> = None;
        for k in 0..moves {
            let tk = t + (k * spm) as f64 * dt;
            let st: Vec<(String, f64)> = sim.state().map_err(err)?.values.into_iter().collect();
            let req = rumoca_sim::LinearizationRequest { t: tk, states: st, lenient_states: true, inputs: inputs(k, true), input_names: self.inputs[..nu].to_vec(), output_names: self.cfg.cvs.iter().map(|c| c.name.clone()).collect() };
            let l = rumoca_sim::linearize_dae(&self.c.dae, &self.opts(tk, &inputs(k, true)), &req).map_err(err)?;
            if names.get_or_insert_with(|| l.states.clone()) != &l.states {
                return Err("the model's states changed along the plan: predict at the current point (prediction: current)".into());
            }
            let n = l.states.len();
            let e = expm(&Mat::<f64>::from_fn(n + nu, n + nu, |i, j| if i >= n { 0.0 } else if j < n { l.a[i][j] * dt } else { l.b[i][j - n] * dt }));
            blocks.push((e, l.c, l.d));
            sim.set_inputs(&inputs(k, false).iter().map(|(a, v)| (a.as_str(), *v)).collect::<Vec<_>>()).map_err(err)?;
            for j in 0..spm {
                sim.ensure_end_time(tk + (j + 1) as f64 * dt);
                sim.advance_to(tk + (j + 1) as f64 * dt).map_err(err)?;
                for (c, cv) in self.cfg.cvs.iter().enumerate() {
                    free[c][k * spm + j] = sim.get(&cv.name).map_err(err)?.unwrap_or(f64::NAN) + offsets[c];
                }
            }
        }
        let n = names.map_or(0, |s| s.len());
        let mut g = vec![vec![vec![vec![0.0; nu]; moves]; moves * spm]; ny];
        for mv in 0..nu {
            for m in 0..moves {
                let mut z = vec![0.0; n];
                for s in 0..moves * spm {
                    let (e, cm, dm) = &blocks[s / spm];
                    let v = if s / spm == m { 1.0 } else { 0.0 };
                    z = (0..n).map(|i| (0..n).map(|j| e[(i, j)] * z[j]).sum::<f64>() + e[(i, n + mv)] * v).collect();
                    for c in 0..ny {
                        g[c][s][m][mv] = (0..n).map(|j| cm[c][j] * z[j]).sum::<f64>() + dm[c][mv] * v;
                    }
                }
            }
        }
        Ok((free, g))
    }
}

/// The plan of least cost: the prediction `free + Σ g (plan - base)` (`base` the moves the free
/// response was made with), each controlled variable's
/// weighted squared deviation from its set point and (by `wl`) past its limits, each manipulated
/// variable's moves (in parts of its range) by its weight; by coordinate descent, 30 sweeps, each
/// move's cost along it a quadratic (piecewise past a limit), its least by a Newton step within the
/// manipulated variable's limits, halved where the cost would rise. The plan, its prediction.
#[allow(clippy::too_many_arguments)]
pub fn plan(free: &[Vec<f64>], g: &[Vec<Vec<Vec<f64>>>], start: &[Vec<f64>], base: &[Vec<f64>], applied: &[f64], cvs: &[Cv], mvs: &[Mv], wl: f64) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let (ny, nu) = (free.len(), start.len());
    let steps = free.first().map_or(0, Vec::len);
    let moves = start.first().map_or(0, Vec::len);
    let mut p = start.to_vec();
    let mut y: Vec<Vec<f64>> = (0..ny).map(|c| (0..steps).map(|s| free[c][s] + (0..nu).map(|mv| (0..moves).map(|k| g[c][s][k][mv] * (p[mv][k] - base[mv][k])).sum::<f64>()).sum::<f64>()).collect()).collect();
    let over = |c: usize, v: f64| if v > cvs[c].max { v - cvs[c].max } else if v < cvs[c].min { v - cvs[c].min } else { 0.0 };
    let cost_along = |y: &[Vec<f64>], p: &[Vec<f64>], mv: usize, k: usize, dv: f64| -> f64 {
        let cm = mvs[mv].move_weight / (mvs[mv].max - mvs[mv].min).max(1e-9).powi(2);
        let at = |j: usize| if j == k { p[mv][j] + dv } else { p[mv][j] };
        let before = if k == 0 { applied[mv] } else { at(k - 1) };
        let mut j = cm * (at(k) - before).powi(2) + if k + 1 < moves { cm * (at(k + 1) - at(k)).powi(2) } else { 0.0 };
        for c in 0..ny {
            for s in 0..steps {
                let v = y[c][s] + g[c][s][k][mv] * dv;
                j += cvs[c].weight * (v - cvs[c].setpoint).powi(2) + wl * over(c, v).powi(2);
            }
        }
        j
    };
    for _ in 0..30 {
        for mv in 0..nu {
            for k in 0..moves {
                let cm = mvs[mv].move_weight / (mvs[mv].max - mvs[mv].min).max(1e-9).powi(2);
                let before = if k == 0 { applied[mv] } else { p[mv][k - 1] };
                let mut grad = 2.0 * cm * (p[mv][k] - before);
                let mut h = 2.0 * cm;
                if k + 1 < moves {
                    grad -= 2.0 * cm * (p[mv][k + 1] - p[mv][k]);
                    h += 2.0 * cm;
                }
                for c in 0..ny {
                    for s in 0..steps {
                        let gk = g[c][s][k][mv];
                        let o = over(c, y[c][s]);
                        grad += 2.0 * cvs[c].weight * (y[c][s] - cvs[c].setpoint) * gk + 2.0 * wl * o * gk;
                        h += 2.0 * (cvs[c].weight + if o != 0.0 { wl } else { 0.0 }) * gk * gk;
                    }
                }
                let mut dv = if h > 0.0 { (p[mv][k] - grad / h).clamp(mvs[mv].min, mvs[mv].max) - p[mv][k] } else { 0.0 };
                let j0 = cost_along(&y, &p, mv, k, 0.0);
                let mut tries = 0;
                while cost_along(&y, &p, mv, k, dv) > j0 && tries < 10 {
                    dv /= 2.0;
                    tries += 1;
                }
                if cost_along(&y, &p, mv, k, dv) > j0 {
                    dv = 0.0;
                }
                p[mv][k] += dv;
                for c in 0..ny {
                    for s in 0..steps {
                        y[c][s] += g[c][s][k][mv] * dv;
                    }
                }
            }
        }
    }
    (p, y)
}

/// `fabelica --apc FILE`: the APC application run beside its PLC until stopped; what it does said
/// on stderr, a line a cycle.
pub fn run(path: &Path) -> Result<(), String> {
    let cfg = Config::read(path)?;
    run_cycles(cfg, path.parent().unwrap_or(Path::new(".")), None).map(|_| ())
}

/// The APC application `cfg` (its files beside `dir`) run beside its PLC: `cycles` of it (a
/// test's), else until stopped. The controlled variables as measured last.
fn run_cycles(cfg: Config, dir: &Path, cycles: Option<usize>) -> Result<Vec<f64>, String> {
    let plc = cfg.plc.clone().ok_or("the APC file names no plc: an endpoint to read and write")?;
    let mut engine = Engine::new(cfg.clone(), dir)?;
    let login = plc.user.clone().map(|u| (u, plc.password.clone().unwrap_or_default()));
    let mut client = crate::opcua::Client::open(&plc.endpoint, login, plc.secure)?;
    let node = |n: &Option<String>, what: &str| n.clone().ok_or_else(|| format!("{what}: no node in the PLC"));
    let cv_nodes: Vec<String> = cfg.cvs.iter().map(|c| node(&c.node, &c.name)).collect::<Result<_, _>>()?;
    let mv_nodes: Vec<String> = cfg.mvs.iter().map(|m| node(&m.node, &m.name)).collect::<Result<_, _>>()?;
    let mv_reads: Vec<String> = cfg.mvs.iter().map(|m| m.read.clone().or(m.node.clone()).unwrap_or_default()).collect();
    let dv_nodes: Vec<String> = cfg.dvs.iter().map(|d| node(&d.node, &d.name)).collect::<Result<_, _>>()?;
    // its own server: what it does, and what an operator sets (on, set points, limits)
    let op = std::sync::Arc::new(std::sync::Mutex::new(Operator { on: true, cvs: cfg.cvs.clone(), mvs: cfg.mvs.clone() }));
    let signals = server_signals(&cfg);
    if let Some(port) = cfg.server {
        let op = op.clone();
        let url = crate::opcua::serve(port, None, None, false, &signals, move |name, v| op.lock().unwrap_or_else(|e| e.into_inner()).set(name, v))?;
        eprintln!("apc: its server at {url}");
    }
    let t0 = std::time::Instant::now();
    let (mut beat, mut sequence, mut version) = (0.0, 0.0, 0.0);
    // (the last relinearization: when, at what MV)
    let mut relinearized: (f64, Option<f64>) = (f64::NEG_INFINITY, None);
    let mut last = vec![];
    for _ in 0..cycles.unwrap_or(usize::MAX) {
        let t = t0.elapsed().as_secs_f64();
        let due = t0 + std::time::Duration::from_secs_f64(t + cfg.deadline * cfg.cycle);
        let mut written = false;
        let o = op.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let on = o.on && match &plc.enable { Some(n) => client.read(std::slice::from_ref(n)).map(|v| v[0] != 0.0).unwrap_or(false), None => true };
        let measured = client.read(&cv_nodes);
        let applied = client.read(&mv_reads);
        let dvs = if dv_nodes.is_empty() { Ok(vec![]) } else { client.read(&dv_nodes) };
        let mut line = format!("apc: {t:.1} s");
        match (measured, applied, dvs) {
            (Ok(y), Ok(u), Ok(d)) => match engine.cycle(t, &y, &u, &d, &o.cvs, &o.mvs).inspect(|_| last = y.clone()) {
                Ok(c) => {
                    // (its moves written only in time: later, the PLC goes on with what it has)
                    let late = std::time::Instant::now() > due;
                    if on && !late {
                        let w: Vec<(String, f64)> = mv_nodes.iter().cloned().zip(c.mvs.iter().copied()).collect();
                        match client.write(&w) {
                            Ok(()) => written = true,
                            Err(e) => line += &format!(", not written: {e}"),
                        }
                        // (the set whole: its number, the PLC's sign to take it)
                        if let (true, Some(n)) = (written, &plc.sequence) {
                            sequence += 1.0;
                            if let Err(e) = client.write(&[(n.clone(), sequence)]) {
                                line += &format!(", sequence not written: {e}");
                            }
                        }
                    }
                    line += &format!(", {}: {}", if late { "late" } else if on { "on" } else { "standby" }, cfg.mvs.iter().zip(&c.mvs).map(|(m, v)| format!("{} {v:.3}", m.name)).collect::<Vec<_>>().join(", "));
                    if late {
                        line += &format!(" (ready {:.2} s into its cycle of {} s: not written)", t0.elapsed().as_secs_f64() - t, cfg.cycle);
                    }
                    // (the PLC's LinearMPC: every so often, or once the MV moved far enough)
                    if let Some(r) = cfg.relinearize.as_ref() {
                        let k = cfg.mvs.iter().position(|m| m.name == r.mv);
                        let moved = match (k, relinearized.1, r.change) {
                            (Some(k), Some(was), Some(ch)) => (u[k] - was).abs() >= ch * (o.mvs[k].max - o.mvs[k].min),
                            _ => false,
                        };
                        if t - relinearized.0 >= r.every || moved {
                            relinearized = (t, k.map(|k| u[k]));
                            line += &match relinearize(&mut client, r, &c, &u, &mut version) {
                                Ok(()) => format!(", the PLC's LinearMPC given its model ({})", if moved { "the MV moved" } else { "due" }),
                                Err(e) => format!(", the PLC's LinearMPC not given its model: {e}"),
                            };
                        }
                    }
                    let mut values = vec![if on { 2.0 } else { 1.0 }, if o.on { 1.0 } else { 0.0 }, beat];
                    for (k, cv) in o.cvs.iter().enumerate() {
                        values.extend([y[k], c.model[k], c.offsets[k], cv.setpoint, cv.min, cv.max, *c.predicted[k].last().unwrap_or(&f64::NAN)]);
                    }
                    for (k, mv) in o.mvs.iter().enumerate() {
                        values.extend([u[k], c.mvs[k], mv.min, mv.max]);
                    }
                    crate::opcua::publish(&values);
                }
                Err(e) => line += &format!(", the model: {e}"),
            },
            (y, u, d) => line += &format!(", not read: {}", [y.err(), u.err(), d.err()].into_iter().flatten().collect::<Vec<_>>().join("; ")),
        }
        if let Some(q) = &plc.quality {
            if let Err(e) = client.write(&[(q.clone(), if written { 1.0 } else { 0.0 })]) {
                line += &format!(", quality not written: {e}");
            }
        }
        beat += 1.0;
        if let Some(h) = &plc.heartbeat {
            if let Err(e) = client.write(&[(h.clone(), beat)]) {
                line += &format!(", heartbeat not written: {e}");
            }
        }
        eprintln!("{line}");
        let next = (t / cfg.cycle).floor() * cfg.cycle + cfg.cycle;
        std::thread::sleep(std::time::Duration::from_secs_f64((next - t0.elapsed().as_secs_f64()).max(0.0)));
    }
    Ok(last)
}

/// What an operator sets through the APC's server.
#[derive(Clone)]
struct Operator {
    on: bool,
    cvs: Vec<Cv>,
    mvs: Vec<Mv>,
}

impl Operator {
    fn set(&mut self, name: &str, v: f64) {
        if name == "On" {
            self.on = v != 0.0;
        }
        for cv in &mut self.cvs {
            match name.strip_prefix(&format!("{}.", cv.name)) {
                Some("SP") => cv.setpoint = v,
                Some("Min") => cv.min = v,
                Some("Max") => cv.max = v,
                _ => {}
            }
        }
        for mv in &mut self.mvs {
            match name.strip_prefix(&format!("{}.", mv.name)) {
                Some("Min") => mv.min = v,
                Some("Max") => mv.max = v,
                _ => {}
            }
        }
    }
}

/// The APC's server's variables: its state (0 off, 1 standby, 2 on), On (an operator's switch),
/// its heartbeat; each controlled variable's measurement, model, offset, set point, limits and
/// prediction at the horizon; each manipulated variable's value, next move and limits. An operator
/// writes On, the set points and the limits.
fn server_signals(cfg: &Config) -> Vec<crate::modelica::Signal> {
    let sig = |name: String, input: bool| crate::modelica::Signal { name, input, boolean: false, integer: false };
    let mut s = vec![sig("State".into(), false), sig("On".into(), true), sig("Heartbeat".into(), false)];
    for cv in &cfg.cvs {
        for (p, input) in [("PV", false), ("Model", false), ("Offset", false), ("SP", true), ("Min", true), ("Max", true), ("Predicted", false)] {
            s.push(sig(format!("{}.{p}", cv.name), input));
        }
    }
    for mv in &cfg.mvs {
        for (p, input) in [("Value", false), ("Next", false), ("Min", true), ("Max", true)] {
            s.push(sig(format!("{}.{p}", mv.name), input));
        }
    }
    s
}

/// The PLC's LinearMPC given its channel's model at the present point: A, B, C, D, U0, Y0, its
/// drift F there, then its version counted up.
fn relinearize(client: &mut crate::opcua::Client, r: &Relinearize, c: &Cycle, applied: &[f64], version: &mut f64) -> Result<(), String> {
    let i = c.lin.inputs.iter().position(|n| *n == r.mv).ok_or_else(|| format!("{}: not a manipulated variable", r.mv))?;
    let j = c.lin.outputs.iter().position(|n| *n == r.cv).ok_or_else(|| format!("{}: not a controlled variable", r.cv))?;
    let m = crate::linear::channel(&c.lin, i, j)?;
    let n = m.states.len();
    if n != r.states {
        return Err(format!("the channel's model has {n} states, the PLC's LinearMPC {}", r.states));
    }
    client.write_array(&r.a, &m.a.concat(), &[n as u32, n as u32])?;
    client.write_array(&r.b, &m.b.iter().map(|x| x[0]).collect::<Vec<_>>(), &[n as u32])?;
    client.write_array(&r.c, &m.c[0], &[n as u32])?;
    client.write(&[(r.d.clone(), m.d[0][0]), (r.u0.clone(), applied[i]), (r.y0.clone(), c.model[j] + c.offsets[j])])?;
    if let Some(f) = &r.f {
        let drift: Vec<f64> = m.states.iter().map(|s| c.lin.states.iter().position(|n| n == s).map_or(0.0, |k| c.drift[k])).collect();
        client.write_array(f, &drift, &[n as u32])?;
    }
    if let Some(v) = &r.version {
        *version += 1.0;
        client.write(&[(v.clone(), *version)])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The operator station reaches an APC process's server: the PLC a stand-in here (two lags
    /// behind fabelica's server), the APC a process of its own (the built binary, `fabelica --apc`),
    /// its server read and a set point written as the APC tab does. A tool, not run with the rest:
    /// it needs the binary built (`cargo build`).
    #[test]
    #[ignore]
    fn the_operator_station_reaches_the_apc_s_server() {
        let _one = crate::opcua::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("fabelica-apc-op-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let place = |x: i32| format!("annotation(Placement(transformation(origin = {{{x}, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})))");
        std::fs::write(dir.join("Lags.mo"), format!("model Lags\n  Modelica.Blocks.Continuous.FirstOrder p1(k = 2, T = 3) {};\nend Lags;\n", place(0))).unwrap();
        let sig = |name: &str, input: bool| crate::modelica::Signal { name: name.into(), input, boolean: false, integer: false };
        let url = crate::opcua::serve(48425, None, None, false, &[sig("PV", false), sig("V_SP", true)], |_, _| {}).unwrap();
        crate::opcua::publish(&[1.0, 0.0]);
        let host = url.trim_start_matches("opc.tcp://").split(':').next().unwrap().to_string();
        std::fs::write(dir.join("op.apc"), format!(r#"{{"model": "Lags.mo", "cycle": 1, "horizon": 10, "mvs": [{{"name": "p1.u", "node": "ns=2;s=V_SP"}}], "cvs": [{{"name": "p1.y", "node": "ns=2;s=PV", "setpoint": 3}}], "plc": {{"endpoint": "opc.tcp://{host}:48425/"}}, "server": 48426}}"#)).unwrap();
        let mut apc = std::process::Command::new(concat!(env!("CARGO_MANIFEST_DIR"), "/target/debug/fabelica")).arg("--apc").arg(dir.join("op.apc")).stderr(std::fs::File::create(dir.join("apc.log")).unwrap()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(8));
        let apc_url = format!("opc.tcp://{host}:48426/");
        let got = crate::opcua::browse(&apc_url, None, false, None, 3).map(|n| n.into_iter().filter(|n| n.variable && n.id.contains(";s=")).map(|n| (n.name, n.id)).collect::<Vec<_>>());
        crate::opcua::browse_end();
        let read = got.clone().and_then(|names| {
            let mut c = crate::opcua::Client::open(&apc_url, None, false)?;
            c.write(&[(names.iter().find(|n| n.0 == "p1.y.SP").ok_or("no p1.y.SP")?.1.clone(), 2.5)])?;
            std::thread::sleep(std::time::Duration::from_secs(2));
            c.read(&names.iter().map(|n| n.1.clone()).collect::<Vec<_>>()).map(|v| names.iter().map(|n| n.0.clone()).zip(v).collect::<Vec<_>>())
        });
        _ = apc.kill();
        crate::opcua::stop();
        let log = std::fs::read_to_string(dir.join("apc.log")).unwrap_or_default();
        _ = std::fs::remove_dir_all(&dir);
        let read = read.unwrap_or_else(|e| panic!("{e}\n{got:?}\n{log}"));
        assert!(read.iter().any(|(n, v)| n == "p1.y.SP" && *v == 2.5) && read.iter().any(|(n, v)| n == "State" && *v == 2.0), "{read:?}\n{log}");
    }

    /// The APC beside a PLC by OPC UA: the PLC a stand-in, fabelica's own server, with two lags
    /// behind it stepped in real time (its set point V_SP the APC writes, its PV the second lag's
    /// output; its server at this PC's network address, the APC's endpoint `localhost`); 30
    /// cycles of 0.5 s bring PV to its set point, and the heartbeat counts them.
    #[test]
    fn the_apc_runs_beside_a_plc_by_opc_ua() {
        let _one = crate::opcua::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("fabelica-apc-plc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let place = |x: i32| format!("annotation(Placement(transformation(origin = {{{x}, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})))");
        let lags = format!("model Lags\n  Modelica.Blocks.Continuous.FirstOrder p1(k = 2, T = 3) {};\n  Modelica.Blocks.Continuous.FirstOrder p2(k = 1, T = 1) {};\nequation\n  connect(p1.y, p2.u) annotation(Line(points = {{{{11, 0}}, {{29, 0}}}}));\nend Lags;\n", place(0), place(40));
        std::fs::write(dir.join("Lags.mo"), &lags).unwrap();
        // the PLC: its variables, the plant behind them stepped in real time
        let sig = |name: &str, input: bool| crate::modelica::Signal { name: name.into(), input, boolean: false, integer: false };
        let sp = std::sync::Arc::new(std::sync::Mutex::new(0.0));
        let (sp2, beat) = (sp.clone(), std::sync::Arc::new(std::sync::Mutex::new(0.0)));
        let beat2 = beat.clone();
        crate::opcua::serve(48422, None, None, false, &[sig("PV", false), sig("V_SP", true), sig("Beat", true)], move |n, v| match n {
            "V_SP" => *sp2.lock().unwrap() = v,
            "Beat" => *beat2.lock().unwrap() = v,
            _ => {}
        }).unwrap();
        let (pc, names, others) = crate::modelica::compile_driven(&crate::modelica::load(&lags), Some(&dir), &[], &["p1.u".into()]).unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (stop2, sp3, beat3) = (stop.clone(), sp.clone(), beat.clone());
        let plant = std::thread::spawn(move || {
            let inputs = |u: f64| names.iter().cloned().zip([u]).chain(others.iter().cloned()).collect::<Vec<_>>();
            let opts = rumoca_sim::SimOptions { t_start: 0.0, t_end: 1e6, initial_inputs: inputs(0.0), solver_mode: rumoca_sim::SimSolverMode::RkLike, ..Default::default() };
            let mut s = crate::modelica::session_from(&pc, opts, vec![]).unwrap();
            let t0 = std::time::Instant::now();
            let mut y = 0.0;
            while !stop2.load(std::sync::atomic::Ordering::SeqCst) {
                s.advance_to(t0.elapsed().as_secs_f64()).unwrap();
                y = s.get("p2.y").unwrap().unwrap();
                let u = *sp3.lock().unwrap();
                s.set_inputs(&inputs(u).iter().map(|(n, v)| (n.as_str(), *v)).collect::<Vec<_>>()).unwrap();
                crate::opcua::publish(&[y, u, *beat3.lock().unwrap()]);
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            y
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        let cfg: Config = serde_json::from_str(r#"{"model": "Lags.mo", "cycle": 0.5, "horizon": 12, "mvs": [{"name": "p1.u", "node": "ns=2;s=V_SP", "min": 0, "max": 5, "move_weight": 0.05}], "cvs": [{"name": "p2.y", "node": "ns=2;s=PV", "setpoint": 3}], "plc": {"endpoint": "opc.tcp://localhost:48422/", "heartbeat": "ns=2;s=Beat"}}"#).unwrap();
        let last = run_cycles(cfg, &dir, Some(30)).unwrap_or_else(|e| panic!("{e}"));
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let y = plant.join().unwrap();
        crate::opcua::stop();
        _ = std::fs::remove_dir_all(&dir);
        assert!((y - 3.0).abs() < 0.1 && (last[0] - 3.0).abs() < 0.15 && *beat.lock().unwrap() >= 29.0, "PV {y}, {last:?} measured last, heartbeat {}", beat.lock().unwrap());
    }

    /// The APC beside a plant: the tank of LevelLinearMPC (its feed valve the manipulated variable,
    /// its level the controlled one), the plant the same model run on its own, its outlet opened
    /// as a disturbance the APC is not told of. It brings the level to its set point, keeps it
    /// below its limit, and holds it past the disturbance: the full model, linearized each cycle.
    #[test]
    fn the_apc_holds_a_tank_s_level_by_its_full_model() {
        tank("current", 5.0);
    }

    /// The same, its prediction along its plan (a simulation and a linearization a move a cycle).
    #[test]
    fn the_apc_holds_a_tank_s_level_predicting_along_its_plan() {
        tank("trajectory", 10.0);
    }

    fn tank(prediction: &str, cycle: f64) {
        let dir = std::env::temp_dir().join(format!("fabelica-apc-{prediction}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = include_str!("../../examples/LevelLinearMPC.mo");
        // (the plant alone: T201, its feed valve and outlet valve inputs open)
        let keep = |l: &&str| !["lic101", "lic201", "t101", "v101", "v102", "feed1", "sink1", "lt101", "LT101", "lic_sp", "outlet", "water.A, sink1"].iter().any(|k| l.contains(k));
        let plant: String = "model Tank\n".to_string() + &src.lines().skip(1).filter(keep).collect::<Vec<_>>().join("\n").replace("end LevelLinearMPC;", "end Tank;").replacen("equation\n", "equation\n  connect(water.A, sink2.A) annotation(Line(points = {{110, 34}, {110, -100}, {70, -100}}));\n", 1);
        std::fs::write(dir.join("Tank.mo"), &plant).unwrap();
        let cfg: Config = serde_json::from_str(&format!(r#"{{"model": "Tank.mo", "start": "trim", "prediction": "{prediction}", "cycle": {cycle}, "horizon": 120, "mvs": [{{"name": "v201.Position"}}], "cvs": [{{"name": "lt201.PV", "setpoint": 1.5, "max": 1.6}}], "dvs": [{{"name": "v202.Position"}}]}}"#)).unwrap();
        let mut apc = Engine::new(cfg.clone(), &dir).unwrap_or_else(|e| panic!("{e}"));
        // the plant: the same model, stepped by the APC's moves
        let items = crate::modelica::load(&plant);
        let (pc, names, others) = crate::modelica::compile_driven(&items, Some(&dir), &[], &["v201.Position".into(), "v202.Position".into()]).unwrap();
        let mut u = vec![12.0, 50.0];
        let inputs = |u: &[f64]| names.iter().cloned().zip(u.iter().copied()).chain(others.iter().cloned()).collect::<Vec<_>>();
        let opts = rumoca_sim::SimOptions { t_start: 0.0, t_end: 1e6, initial_inputs: inputs(&u), solver_mode: rumoca_sim::SimSolverMode::RkLike, ..Default::default() };
        let tr = rumoca_sim::trim_dae(&pc.dae, &opts, &rumoca_sim::TrimRequest { t: 0.0, states: vec![], lenient_states: true, inputs: inputs(&u), fixed_states: vec![] }).unwrap();
        let mut plant_run = crate::modelica::session_from(&pc, opts, tr.states).unwrap();
        let (mut top, mut at400, mut at900) = (f64::MIN, 0.0, 0.0);
        for k in 0..(1000.0 / cycle) as usize {
            let t = k as f64 * cycle;
            plant_run.advance_to(t).unwrap();
            let y = plant_run.get("lt201.PV").unwrap().unwrap();
            if t > 0.0 {
                top = top.max(y);
            }
            if t == 400.0 {
                at400 = y;
            }
            at900 = y;
            // (the outlet opened at 500 s: the APC measures it, a disturbance it is told of)
            u[1] = if t >= 500.0 { 80.0 } else { 50.0 };
            let c = apc.cycle(t, &[y], &u[..1], &u[1..], &cfg.cvs, &cfg.mvs).unwrap_or_else(|e| panic!("{t} s: {e}"));
            u[0] = c.mvs[0];
            plant_run.set_inputs(&inputs(&u).iter().map(|(n, v)| (n.as_str(), *v)).collect::<Vec<_>>()).unwrap();
        }
        _ = std::fs::remove_dir_all(&dir);
        assert!((at400 - 1.5).abs() < 0.01 && top < 1.6 && (at900 - 1.5).abs() < 0.01, "{at400} at 400 s, {top} at most, {at900} at 995 s");
    }
}

