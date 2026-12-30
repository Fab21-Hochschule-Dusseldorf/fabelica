//! What a model is to do, watched in each of its runs: its requirement blocks
//! (Fabelica.Automation.Requirements), each with its verdict: holds, violated (at the time it first was),
//! not tested (nothing it asks came about). Watched by the values at the run's start and at each of its
//! steps' ends, the values it records; the blocks' ReqState set back for their icons. A Boolean's change
//! is judged at its very time, a pulse between two samples too: the blocks record, at its event, when
//! Condition last turned false, when Trigger and Response last rose. A value (InRange's, Settles' U)
//! is judged at the samples: an excursion that comes and goes within one Interval is not seen. Of an
//! Always' Condition falling twice within one Interval the later fall's time is told (its block records
//! the last), its verdict the same; a Within's block keeps its earliest Trigger not answered yet.
// ponytail: a value sampled at the run's steps; its crossings' own instants if that matters

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ReqKind {
    Always,
    InRange,
    Within,
    Settles,
    /// a lemma: holds in every state, proven, a requirement's proof may use it
    Invariant,
    /// what the surroundings promise: a proof follows only the runs where it holds
    Assumption,
}

/// The classes a run watches, and what each is.
pub(super) const REQ_CLASSES: [(&str, ReqKind); 7] = [
    ("Fabelica.Automation.Requirements.Always", ReqKind::Always),
    ("Fabelica.Automation.Requirements.InRange", ReqKind::InRange),
    ("Fabelica.Automation.Requirements.Within", ReqKind::Within),
    ("Fabelica.Automation.Requirements.Settles", ReqKind::Settles),
    ("Fabelica.Automation.Requirements.Invariant", ReqKind::Invariant),
    ("Fabelica.Automation.Requirements.Assumption", ReqKind::Assumption),
    // (a Lyapunov function: an invariant, V at most its Level, a proof checks by boxes besides)
    ("Fabelica.Automation.Requirements.LyapunovFunction", ReqKind::Invariant),
];

/// What a requirement reads, in this order: its variables and parameters, each whether a Boolean; the
/// times its block records last (`ReqFalseAt`, `ReqTriggerAt`, `ReqResponseAt`: -1e10, none yet).
fn reads(k: ReqKind) -> &'static [(&'static str, bool)] {
    match k {
        ReqKind::Always => &[("Condition", true), ("Active", true), ("From", false), ("ReqFalseAt", false), ("ReqTestedAt", false)],
        ReqKind::InRange => &[("U", false), ("Active", true), ("Min", false), ("Max", false), ("From", false)],
        ReqKind::Within => &[("Trigger", true), ("Response", true), ("Time", false), ("ReqTriggerAt", false), ("ReqResponseAt", false), ("ReqLateAt", false), ("ReqAnsweredAt", false)],
        ReqKind::Settles => &[("Trigger", true), ("U", false), ("Reference", false), ("Tolerance", false), ("Time", false), ("ReqTriggerAt", false)],
        ReqKind::Invariant => &[("Condition", true), ("ReqFalseAt", false)],
        // (judged at the samples, as a proof judges it: no event recorded)
        ReqKind::Assumption => &[("Condition", true)],
    }
}

/// Why a requirement block was not watched.
pub(super) const UNWATCHED: &str = "not watched: its component declared with others (`Always a, b;`), which a run cannot bind; one component a declaration";

/// No time recorded yet (the blocks' start value of their `Req…At`).
const NONE: f64 = -1e10;

/// A requirement block of the model's, by its path (`tank.notFull`), and what it says (its declaration's
/// description).
#[derive(Clone, Debug)]
pub(super) struct ReqPart {
    pub inst: String,
    pub kind: ReqKind,
    pub text: String,
    /// an Always' Condition's alternatives as its modifier writes them (`not press.Down`, `HAND_L and
    /// HAND_R`), two or more; none where it has one, or its Condition is not written in the diagram
    pub alts: Vec<String>,
}

/// A Condition's alternatives, as written: its `or`s at the top, an `implies(a, b)`'s `not a` and b's, a
/// `not (a and b)`'s `not a` and `not b`; the Condition alone where it has none (an `if` at the top: alone).
pub(super) fn alternatives(cond: &str) -> Vec<String> {
    use super::syntax::{lex, matching};
    let e = cond.trim();
    let t = lex(e);
    let s = |k: usize| &e[t[k].s..t[k].e];
    // (in brackets as a whole: their inside)
    if !t.is_empty() && s(0) == "(" && matching(e, &t, 0) == Some(t.len() - 1) {
        return alternatives(&e[t[0].e..t[t.len() - 1].s]);
    }
    // (the tokens at depth 0, each with where it is)
    let mut d = 0;
    let top: Vec<usize> = (0..t.len()).filter(|&k| {
        let at = d == 0;
        match s(k) {
            "(" | "{" | "[" => d += 1,
            ")" | "}" | "]" => d -= 1,
            _ => {}
        }
        at
    }).collect();
    if top.iter().any(|&k| s(k) == "if") {
        return vec![e.to_string()];
    }
    let split = |w: &str| -> Vec<&str> {
        let mut parts = vec![];
        let mut from = 0;
        for &k in top.iter().filter(|&&k| s(k) == w) {
            parts.push(e[from..t[k].s].trim());
            from = t[k].e;
        }
        parts.push(e[from..].trim());
        parts
    };
    let ors = split("or");
    if ors.len() > 1 {
        return ors.into_iter().flat_map(alternatives).collect();
    }
    let not = |x: &str| {
        let simple = lex(x).iter().all(|k| matches!(&x[k.s..k.e], "." | "[" | "]") || matches!(k.k, super::syntax::Kind::Ident | super::syntax::Kind::Num) && &x[k.s..k.e] != "not");
        if simple { format!("not {x}") } else { format!("not ({x})") }
    };
    // (not (a and b): not a, not b)
    if t.len() > 2 && s(0) == "not" && s(1) == "(" && matching(e, &t, 1) == Some(t.len() - 1) {
        let inner = &e[t[1].e..t[t.len() - 1].s];
        let ands = alternatives_and(inner);
        if ands.len() > 1 {
            return ands.into_iter().map(|a| not(&a)).collect();
        }
    }
    // (implies(a, b), the library's function: not a, and b's)
    if let Some(k) = (0..t.len()).find(|&k| s(k) == "(") {
        let name = &e[..t[k].s];
        if (name == "implies" || name.ends_with(".implies")) && matching(e, &t, k) == Some(t.len() - 1) {
            let args = &e[t[k].e..t[t.len() - 1].s];
            let at = lex(args);
            let mut dd = 0;
            let comma = (0..at.len()).find(|&j| {
                let c = &args[at[j].s..at[j].e];
                let hit = dd == 0 && c == ",";
                match c {
                    "(" | "{" | "[" => dd += 1,
                    ")" | "}" | "]" => dd -= 1,
                    _ => {}
                }
                hit
            });
            if let Some(c) = comma {
                let (a, b) = (args[..at[c].s].trim(), args[at[c].e..].trim());
                return std::iter::once(not(a)).chain(alternatives(b)).collect();
            }
        }
    }
    vec![e.to_string()]
}

/// An expression's `and`s at the top, each as written (in brackets as a whole: their inside's).
fn alternatives_and(e: &str) -> Vec<String> {
    use super::syntax::{lex, matching};
    let e = e.trim();
    let t = lex(e);
    let s = |k: usize| &e[t[k].s..t[k].e];
    if !t.is_empty() && s(0) == "(" && matching(e, &t, 0) == Some(t.len() - 1) {
        return alternatives_and(&e[t[0].e..t[t.len() - 1].s]);
    }
    let mut d = 0;
    let mut parts = vec![];
    let mut from = 0;
    for k in 0..t.len() {
        match s(k) {
            "(" | "{" | "[" => d += 1,
            ")" | "}" | "]" => d -= 1,
            "and" if d == 0 => {
                parts.push(e[from..t[k].s].trim().to_string());
                from = t[k].e;
            }
            "or" | "if" if d == 0 => return vec![e.to_string()],
            _ => {}
        }
    }
    parts.push(e[from..].trim().to_string());
    parts
}

/// Why a requirement holds trivially: alternative `k` of `alts` never the one that held it, the others
/// always true (one `not x` among them: x never true).
pub(super) fn trivially(alts: &[String], k: usize) -> String {
    let others: Vec<&str> = alts.iter().enumerate().filter(|(j, _)| *j != k).map(|(_, a)| a.as_str()).collect();
    let why = match others.as_slice() {
        [one] if one.starts_with("not ") => {
            let x = one["not ".len()..].trim();
            let t = super::syntax::lex(x);
            let whole = t.len() > 1 && &x[t[0].s..t[0].e] == "(" && super::syntax::matching(x, &t, 0) == Some(t.len() - 1);
            format!("{} never true", if whole { x[t[0].e..t[t.len() - 1].s].trim() } else { x })
        }
        _ => format!("{} always true", others.join(" or ")),
    };
    format!("{why}, so {} never mattered", alts[k])
}

/// A run's variable of a requirement's: `req__<inst>__<x>`.
pub(super) fn req_signal(inst: &str, x: &str) -> String {
    format!("req__{}__{x}", inst.replace('.', "__").replace(['[', ']', ','], "_"))
}

/// The run's text's declarations of a requirement: its state, an input the run sets, and each value it
/// reads (a Boolean as 1 or 0; a parameter too: a session gives none).
pub(super) fn req_decls(p: &ReqPart) -> Vec<String> {
    std::iter::once(format!("input Real {}(start = 0);", req_signal(&p.inst, "state")))
        .chain(reads(p.kind).iter().map(|(v, b)| match b {
            true => format!("Real {} = if {}.{v} then 1 else 0;", req_signal(&p.inst, v), p.inst),
            false => format!("Real {} = {}.{v};", req_signal(&p.inst, v), p.inst),
        }))
        // (its Condition's alternatives, each 1 or 0: which held it; its relations the Condition's own, no
        // noEvent: a proof takes a relation under it for one that makes no events, its Condition's too)
        .chain(p.alts.iter().enumerate().map(|(k, a)| format!("Real {} = if {a} then 1 else 0;", req_signal(&p.inst, &format!("alt{k}")))))
        .collect()
}

/// The variables a run reads of a requirement, in this order: [`reads`]', then its alternatives'.
fn read_names(p: &ReqPart) -> Vec<String> {
    reads(p.kind).iter().map(|(v, _)| req_signal(&p.inst, v)).chain((0..p.alts.len()).map(|k| req_signal(&p.inst, &format!("alt{k}")))).collect()
}

/// A requirement's verdict at a run's end.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub inst: String,
    pub text: String,
    /// "holds", "violated", "not tested" (an assumption: "holds", "not met", "not tested")
    pub verdict: &'static str,
    /// violated: when it first was
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<f64>,
    /// why, in words (a violated one's values; one not tested, what did not come about)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// its block's kind: Always, InRange, Within, Settles, Invariant, Assumption
    pub kind: &'static str,
    /// holds, but trivially: an alternative of its Condition never the one that held it, why
    #[serde(skip_serializing_if = "String::is_empty")]
    pub trivially: String,
}

impl ReqKind {
    pub(super) fn name(self) -> &'static str {
        match self {
            ReqKind::Always => "Always",
            ReqKind::InRange => "InRange",
            ReqKind::Within => "Within",
            ReqKind::Settles => "Settles",
            ReqKind::Invariant => "Invariant",
            ReqKind::Assumption => "Assumption",
        }
    }
}

/// One requirement watched.
#[derive(Clone)]
struct Watch {
    part: ReqPart,
    /// a time it was checked at and held
    tested: bool,
    violated: Option<(f64, String)>,
    /// its Trigger at the sample before
    was: bool,
    /// Within: the Trigger not answered yet, since; Settles: the last Trigger
    since: Option<f64>,
    /// the last recorded time read of its block's (ReqFalseAt, ReqTriggerAt): a new one, a change since
    seen: f64,
    /// a sample seen: at the first, its block's times from before it (a run from a snapshot's, from the
    /// run the snapshot was taken in) taken as seen
    started: bool,
    /// a run from a snapshot: a Trigger on at its first sample was on before it, no rise of this run's
    resumed: bool,
    /// when its block last recorded it tested (a Within's Trigger answered, an Always' Condition holding
    /// as it became Active), as of the run's start (a snapshot's: the run before's); a later one tested it
    answered: f64,
    /// an Always' alternatives: each the only one true at a sample it was judged at
    needed: Vec<bool>,
}

const EPS: f64 = 1e-9;

impl Watch {
    /// The values at time `t` (as [`reads`] lists them): the first violation's words, the first time (its
    /// time [`Watch::violated`]'s).
    fn see(&mut self, t: f64, v: &[f64]) -> Option<String> {
        if self.violated.is_some() {
            return None;
        }
        if !self.started {
            self.started = true;
            let rec = match self.part.kind {
                ReqKind::Always => v[3],
                ReqKind::Within => v[5],
                ReqKind::Settles => v[5],
                ReqKind::InRange => NONE,
                ReqKind::Invariant => v[1],
                ReqKind::Assumption => NONE,
            };
            // (a run from a snapshot: one recorded at the snapshot's very time too, the run before's)
            let before = |x: f64| x < t - EPS * t.abs().max(1.0) || self.resumed && x <= t + EPS * t.abs().max(1.0);
            if before(rec) {
                self.seen = rec;
            }
            // (its block's record of being tested, as of the run's start: a Within's answer, an Always' hold)
            let tested_at = match self.part.kind {
                ReqKind::Within => v[6],
                ReqKind::Always => v[4],
                _ => NONE,
            };
            if before(tested_at) {
                self.answered = tested_at;
            }
            // (a Settles' last Trigger: as its block recorded it, else, on from the start, from here)
            if self.resumed && self.part.kind == ReqKind::Settles {
                self.was = v[0] > 0.5;
                self.since = if rec > NONE { Some(rec) } else { (v[0] > 0.5).then_some(t) };
            }
        }
        let on = |x: f64| x > 0.5;
        let after = |from: f64| t >= from - EPS * from.abs().max(1.0);
        let bad = match self.part.kind {
            ReqKind::Always => {
                let ok = on(v[1]) && after(v[2]);
                // (held while Active: at a sample, or by its block's record, an Active period between two)
                self.tested |= ok && on(v[0]) || v[4] > self.answered;
                // (its alternatives: the one alone true that held it)
                // (one the run cannot read: none said trivial)
                let alts = &v[5..];
                if alts.iter().any(|a| a.is_nan()) {
                    self.needed.fill(true);
                } else if ok && on(v[0]) {
                    if let [k] = (0..alts.len()).filter(|&k| on(alts[k])).collect::<Vec<_>>()[..] {
                        self.needed[k] = true;
                    }
                }
                // (false since the sample before, at its event, from From on: at that time, a pulse too)
                let fell = v[3];
                let new = fell > self.seen && fell >= v[2] - EPS * v[2].abs().max(1.0);
                self.seen = self.seen.max(fell);
                match () {
                    _ if new => Some((fell, "its Condition false".to_string())),
                    _ if ok && !on(v[0]) => Some((t, "its Condition false".to_string())),
                    _ => None,
                }
            }
            // (in every state: at each sample, and false between two, at its event)
            ReqKind::Assumption => {
                self.tested |= on(v[0]);
                (!on(v[0])).then(|| (t, "its Condition false".to_string()))
            }
            ReqKind::Invariant => {
                self.tested |= on(v[0]);
                let fell = v[1];
                let new = fell > self.seen;
                self.seen = self.seen.max(fell);
                match () {
                    _ if new => Some((fell, "its Condition false".to_string())),
                    _ if !on(v[0]) => Some((t, "its Condition false".to_string())),
                    _ => None,
                }
            }
            ReqKind::InRange => {
                let (u, min, max) = (v[0], v[2], v[3]);
                let ok = on(v[1]) && after(v[4]);
                let inside = u >= min && u <= max;
                self.tested |= ok && inside;
                (ok && !inside).then(|| (t, match () {
                    _ if u.is_nan() => "U not a number".to_string(),
                    _ if u < min => format!("U = {} below Min = {}", num(u), num(min)),
                    _ => format!("U = {} above Max = {}", num(u), num(max)),
                }))
            }
            ReqKind::Within => {
                // (its block's own records: the earliest Trigger not answered, the first Response since,
                // and when a Trigger's Time ran out unanswered, at that very time; a Trigger while one
                // waits counts from the earlier one)
                let (time, trigger, response, late) = (v[2], v[3], v[4], v[5]);
                // (tested: a Trigger answered, its block's record, also where another came since)
                self.tested |= v[6] > self.answered;
                // (waiting now: said with its verdict where the run ends so)
                self.since = (trigger > NONE && response < trigger).then_some(trigger);
                // (a Response at the deadline's very instant is in time, as the proof has it: its block records
                // no deadline then)
                let new = late > self.seen;
                // (within an event time's rounding: relative, at most a microsecond however long the run)
                let tol = (EPS * late.abs().max(1.0)).min(1e-6);
                self.seen = self.seen.max(late);
                // (the Trigger it ran out for: the one recorded, its Time on from it to then)
                // (the deadline as Trigger and Time give it, not as the event's search found it)
                let (rose, due) = if (trigger + time - late).abs() <= tol { (trigger, trigger + time) } else { (late - time, late) };
                new.then(|| (due, format!("no Response within {} s of the Trigger at {} s", num(time), num(rose))))
            }
            ReqKind::Settles => {
                let (u, reference, tolerance, time) = (v[1], v[2], v[3], v[4]);
                if let Some(at) = self.rose(v[5], on(v[0]), t) {
                    self.since = Some(at);
                }
                let settled = self.since.is_some_and(|t0| after(t0 + time));
                let near = (u - reference).abs() <= tolerance;
                self.tested |= settled && near;
                (settled && !near).then(|| (t, format!("U = {}, Reference = {}: more than Tolerance = {} apart {} s after the Trigger at {} s", num(u), num(reference), num(tolerance), num(t - self.since.unwrap_or(t)), num(self.since.unwrap_or(t)))))
            }
        };
        let (at, why) = bad?;
        self.violated = Some((at, why.clone()));
        Some(why)
    }

    /// Its Trigger's rise since the sample before, and when: at its event as its block recorded it
    /// (`at`), else, where Trigger is on now and was not at the sample before (at the start: true from
    /// it, recorded by no event), now.
    fn rose(&mut self, at: f64, on: bool, t: f64) -> Option<f64> {
        let new = at > self.seen;
        self.seen = self.seen.max(at);
        let sampled = on && !self.was;
        self.was = on;
        match () {
            _ if new => Some(at),
            _ if sampled => Some(t),
            _ => None,
        }
    }

    /// Its state for its icon: 0 not tested (yet), 1 holds (so far), 2 violated.
    fn state(&self) -> f64 {
        match (&self.violated, self.tested) {
            (Some(_), _) => 2.0,
            (None, true) => 1.0,
            _ => 0.0,
        }
    }

    fn verdict(&self) -> Verdict {
        let (verdict, at, detail) = match &self.violated {
            // (an assumption not met: the run outside the claim, no requirement violated)
            Some((t, why)) if self.part.kind == ReqKind::Assumption => ("not met", Some(*t), why.clone()),
            Some((t, why)) => ("violated", Some(*t), why.clone()),
            None if self.tested => ("holds", None, String::new()),
            None => ("not tested", None, match self.part.kind {
                ReqKind::Always | ReqKind::InRange => "never Active from its From on".to_string(),
                ReqKind::Within => "no Trigger answered".to_string(),
                ReqKind::Settles => "no Trigger its Time before the end".to_string(),
                ReqKind::Invariant | ReqKind::Assumption => "never checked".to_string(),
            }),
        };
        // (a Trigger that waits at the end: said)
        let detail = match (self.part.kind, self.since) {
            (ReqKind::Within, Some(t0)) if verdict != "violated" => format!("the Trigger at {} s not answered when the run ended", num(t0)),
            _ => detail,
        };
        let trivially = match self.needed.iter().position(|n| !n) {
            Some(k) if verdict == "holds" => trivially(&self.part.alts, k),
            _ => String::new(),
        };
        Verdict { inst: self.part.inst.clone(), text: self.part.text.clone(), verdict, at, detail, kind: self.part.kind.name(), trivially }
    }
}

/// A run's requirements, watched.
pub(super) struct Watched {
    watches: Vec<Watch>,
    /// the variables read, all requirements' in a row
    names: Vec<String>,
    /// their states could not be set for their icons (said once)
    unshown: bool,
    /// requirement blocks the run cannot bind (`Always a, b;`): their verdicts "not tested", said why
    unwatched: Vec<ReqPart>,
}

impl Watched {
    /// `resumed`: the run starts from a snapshot; `unwatched`: blocks it cannot watch.
    pub(super) fn new(parts: &[ReqPart], resumed: bool, unwatched: &[ReqPart]) -> Self {
        let names = parts.iter().flat_map(read_names).collect();
        let watches = parts.iter().map(|p| Watch { part: p.clone(), tested: false, violated: None, was: false, since: None, seen: NONE, started: false, resumed, answered: NONE, needed: vec![false; p.alts.len()] }).collect();
        Watched { watches, names, unshown: false, unwatched: unwatched.to_vec() }
    }

    /// The model's values now: each requirement's violation the first time, said; their states set, each
    /// time (rumoca: an input set at a time event's instant is lost, the step's at 600 s of a Step's
    /// startTime 600; a run from a snapshot starts with the snapshot's states).
    pub(super) fn sample(&mut self, s: &mut rumoca_sim::SimulationSession) -> Vec<String> {
        let t = s.time();
        let all = s.selected_values(&self.names).unwrap_or_default();
        let values: Vec<f64> = self.names.iter().enumerate().map(|(k, n)| all.get(k).copied().flatten().or_else(|| s.get(n).ok().flatten()).unwrap_or(f64::NAN)).collect();
        let mut said = vec![];
        // (the assumptions first: once one is not met, the run is outside the claim and the requirements'
        // verdicts stay as they were then, no later violation told)
        let mut offsets = vec![];
        let mut at = 0;
        for w in &self.watches {
            offsets.push(at);
            at += read_names(&w.part).len();
        }
        let mut order: Vec<usize> = (0..self.watches.len()).collect();
        order.sort_by_key(|&k| self.watches[k].part.kind != ReqKind::Assumption);
        // (when the first assumption was not met, an earlier sample's or this one's: a requirement violated
        // at or after it not told, one violated before it within this sample still)
        let before = self.outside();
        for k in order {
            if before.is_some() && self.watches[k].part.kind != ReqKind::Assumption {
                continue;
            }
            let cut = self.outside();
            let w = &mut self.watches[k];
            // (kept to roll back only where an assumption broke at this sample: a violation at it or after it)
            let kept = cut.as_ref().filter(|_| w.part.kind != ReqKind::Assumption).map(|_| w.clone());
            let (at, n) = (offsets[k], read_names(&w.part).len());
            if let Some(why) = w.see(t, &values[at..at + n]) {
                let when = w.violated.as_ref().map_or(t, |v| v.0);
                // (the sample the assumption was not met at: a violation before it inside the claim, one at it not)
                if let (Some(k), Some(c)) = (&kept, &cut) {
                    if when >= c.1 - EPS * c.1.abs().max(1.0) {
                        *w = k.clone();
                        continue;
                    }
                }
                let text = if w.part.text.is_empty() { String::new() } else { format!(": {}", w.part.text) };
                let what = if w.part.kind == ReqKind::Assumption { "assumption not met" } else { "requirement violated" };
                said.push(format!("{what}: {} at {} s{text} ({why})", w.part.inst, num(when)));
            }
        }
        // (outside the claim: a requirement not violated before then not tested, its icon so too)
        let out = self.outside().is_some();
        let set: Vec<(String, f64)> = self.watches.iter().map(|w| (req_signal(&w.part.inst, "state"), if out && w.part.kind != ReqKind::Assumption && w.violated.is_none() { 0.0 } else { w.state() })).collect();
        let batch: Vec<(&str, f64)> = set.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        // (said once: not at every step)
        if let Err(e) = s.set_inputs(&batch) {
            if !std::mem::replace(&mut self.unshown, true) {
                said.push(format!("requirements: their states not shown ({e})"));
            }
        }
        said
    }

    /// The first assumption not met, and when (none: every one met so far).
    fn outside(&self) -> Option<(String, f64)> {
        self.watches.iter().filter(|w| w.part.kind == ReqKind::Assumption).filter_map(|w| w.violated.as_ref().map(|v| (w.part.inst.clone(), v.0))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The verdicts, each said, and how many of each.
    pub(super) fn finish(&self) -> (Vec<Verdict>, Vec<String>) {
        // (a requirement not violated before an assumption was not met: judged only until then, not tested
        // as a whole, the run outside the claim after it)
        let cut = self.outside();
        let judged = |w: &Watch| {
            let mut v = w.verdict();
            if let (Some((a, at)), true, true) = (&cut, w.part.kind != ReqKind::Assumption, v.verdict != "violated") {
                v.verdict = "not tested";
                v.trivially.clear();
                v.detail = format!("judged until {} s only: the assumption {a} not met then (the run outside the claim)", num(*at));
            }
            v
        };
        let verdicts: Vec<Verdict> = self.watches.iter().map(judged).chain(self.unwatched.iter().map(|p| Verdict { inst: p.inst.clone(), text: p.text.clone(), verdict: "not tested", at: None, detail: UNWATCHED.into(), kind: p.kind.name(), trivially: String::new() })).collect();
        let assumed = |inst: &str| self.watches.iter().map(|w| &w.part).chain(&self.unwatched).any(|p| p.inst == inst && p.kind == ReqKind::Assumption);
        let mut said: Vec<String> = verdicts.iter().map(|v| {
            let at = v.at.map_or(String::new(), |t| format!(" at {} s", num(t)));
            let why = if !v.trivially.is_empty() { format!(" (trivially: {})", v.trivially) } else if v.detail.is_empty() { String::new() } else { format!(" ({})", v.detail) };
            format!("{} {}: {}{at}{why}", if assumed(&v.inst) { "assumption" } else { "requirement" }, v.inst, v.verdict)
        }).collect();
        let count = |x: &str| verdicts.iter().filter(|v| v.verdict == x && !assumed(&v.inst)).count();
        said.push(format!("requirements: {} hold, {} violated, {} not tested", count("holds"), count("violated"), count("not tested")));
        let unmet = verdicts.iter().filter(|v| v.verdict == "not met").count();
        if unmet > 0 {
            said.push(format!("assumptions: {unmet} not met: the run outside what a proof claims"));
        }
        (verdicts, said)
    }
}

/// The last runs' verdicts, by their ids.
static VERDICTS: Mutex<Vec<(u64, Vec<Verdict>)>> = Mutex::new(Vec::new());

pub(super) fn keep_verdicts(id: u64, v: Vec<Verdict>) {
    let mut s = VERDICTS.lock().unwrap_or_else(|e| e.into_inner());
    if s.len() >= 32 {
        s.remove(0);
    }
    s.push((id, v));
}

/// Run `id`'s requirements' verdicts, once it has ended; none, a model without requirements.
pub fn requirement_verdicts(id: u64) -> Option<Vec<Verdict>> {
    VERDICTS.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|s| s.0 == id).map(|s| s.1.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watch(kind: ReqKind) -> Watch {
        Watch { part: ReqPart { inst: "r".into(), kind, text: String::new(), alts: vec![] }, tested: false, violated: None, was: false, since: None, seen: NONE, started: false, resumed: false, answered: NONE, needed: vec![] }
    }

    /// Each kind's verdicts over a few samples: the first violation kept, its time; not tested where
    /// nothing it asks came about.
    #[test]
    fn requirements_are_judged() {
        // (Always: before From not looked at; inactive not either)
        let mut w = watch(ReqKind::Always);
        assert_eq!(w.see(0.0, &[0.0, 1.0, 1.0, NONE, NONE]), None);
        assert_eq!(w.verdict().verdict, "not tested");
        assert_eq!(w.see(1.0, &[1.0, 1.0, 1.0, NONE, NONE]), None);
        assert_eq!((w.state(), w.verdict().verdict), (1.0, "holds"));
        assert_eq!(w.see(2.0, &[0.0, 0.0, 1.0, NONE, NONE]), None);
        assert_eq!(w.see(3.0, &[0.0, 1.0, 1.0, NONE, NONE]).as_deref(), Some("its Condition false"));
        assert_eq!(w.see(4.0, &[0.0, 1.0, 1.0, NONE, NONE]), None);
        assert_eq!((w.state(), w.verdict().verdict, w.verdict().at), (2.0, "violated", Some(3.0)));
        // (InRange: its bounds and their words)
        let mut w = watch(ReqKind::InRange);
        assert_eq!(w.see(0.0, &[5.0, 1.0, 0.0, 10.0, 0.0]), None);
        assert_eq!(w.see(1.0, &[10.5, 1.0, 0.0, 10.0, 0.0]).as_deref(), Some("U = 10.5 above Max = 10"));
        let mut w = watch(ReqKind::InRange);
        assert_eq!(w.see(0.0, &[f64::NAN, 1.0, 0.0, 10.0, 0.0]).as_deref(), Some("U not a number"));
        // (Within, by its block's records: answered in time, holds; a second Trigger not answered: violated
        // at the deadline its block recorded)
        let mut w = watch(ReqKind::Within);
        assert_eq!(w.see(0.0, &[0.0, 0.0, 2.0, NONE, NONE, NONE, NONE]), None);
        assert_eq!(w.verdict().verdict, "not tested");
        assert_eq!(w.see(1.0, &[1.0, 0.0, 2.0, 1.0, NONE, NONE, NONE]), None);
        assert_eq!(w.see(2.0, &[1.0, 1.0, 2.0, 1.0, 2.0, NONE, 2.0]), None);
        assert_eq!(w.verdict().verdict, "holds");
        assert_eq!(w.see(4.0, &[1.0, 0.0, 2.0, 4.0, 2.0, NONE, 2.0]), None);
        assert_eq!(w.see(6.5, &[1.0, 0.0, 2.0, 4.0, 2.0, 6.0, 2.0]).as_deref(), Some("no Response within 2 s of the Trigger at 4 s"));
        assert_eq!(w.verdict().at, Some(6.0));
        // (a Response after the deadline: its block recorded the deadline running out)
        let mut w = watch(ReqKind::Within);
        assert_eq!(w.see(1.0, &[1.0, 0.0, 0.2, 1.0, NONE, NONE, NONE]), None);
        assert_eq!(w.see(1.5, &[1.0, 1.0, 0.2, 1.0, 1.25, 1.2, 1.25]).as_deref(), Some("no Response within 0.2 s of the Trigger at 1 s"));
        assert_eq!(w.verdict().at, Some(1.2));
        // (a run from a snapshot: its block's time from the run before, no violation of this one)
        let mut w = watch(ReqKind::Always);
        assert_eq!(w.see(100.0, &[1.0, 1.0, 0.0, 50.0, NONE]), None);
        assert_eq!(w.verdict().verdict, "holds");
        // (a run from a snapshot: its block's deadline and answer from the run before, neither this run's)
        let mut w = Watch { resumed: true, ..watch(ReqKind::Within) };
        assert_eq!(w.see(100.0, &[1.0, 1.0, 2.0, 40.0, 41.0, 30.0, 41.0]), None);
        assert_eq!(w.see(103.0, &[1.0, 1.0, 2.0, 40.0, 41.0, 30.0, 41.0]), None);
        assert_eq!(w.verdict().verdict, "not tested");
        // (resumed at the very time a deadline ran out in the run before: that one's, not this run's)
        let mut w = Watch { resumed: true, ..watch(ReqKind::Within) };
        assert_eq!(w.see(15.0, &[1.0, 0.0, 5.0, 10.0, NONE, 15.0, NONE]), None);
        assert_eq!(w.verdict().verdict, "not tested");
        // (a Trigger answered and another rising within one Interval: the second's deadline, its block's)
        let mut w = watch(ReqKind::Within);
        assert_eq!(w.see(0.0, &[0.0, 0.0, 2.0, NONE, NONE, NONE, NONE]), None);
        assert_eq!(w.see(2.0, &[1.0, 0.0, 2.0, 1.8, 1.3, NONE, 1.3]), None);
        assert_eq!(w.verdict().verdict, "holds");
        assert_eq!(w.see(4.0, &[1.0, 0.0, 2.0, 1.8, 1.3, 3.8, 1.3]).as_deref(), Some("no Response within 2 s of the Trigger at 1.8 s"));
        assert_eq!(w.verdict().at, Some(3.8));
        // (a Within resumed with its Trigger at 10 s still waiting: its deadline at 15 s told)
        let mut w = Watch { resumed: true, ..watch(ReqKind::Within) };
        assert_eq!(w.see(12.0, &[1.0, 0.0, 5.0, 10.0, NONE, NONE, NONE]), None);
        assert_eq!(w.see(16.0, &[1.0, 0.0, 5.0, 10.0, NONE, 15.0, NONE]).as_deref(), Some("no Response within 5 s of the Trigger at 10 s"));
        // (a Settles resumed from a snapshot: its Time from the Trigger its block recorded, checked on)
        let mut w = Watch { resumed: true, ..watch(ReqKind::Settles) };
        assert_eq!(w.see(100.0, &[1.0, 1.0, 1.0, 0.1, 10.0, 20.0]), None);
        assert_eq!(w.see(150.0, &[1.0, 3.0, 1.0, 0.1, 10.0, 20.0]).as_deref(), Some("U = 3, Reference = 1: more than Tolerance = 0.1 apart 130 s after the Trigger at 20 s"));
        // (a Trigger still waiting at the end: said with its verdict)
        let mut w = watch(ReqKind::Within);
        w.see(0.0, &[1.0, 0.0, 5.0, 0.0, NONE, NONE, NONE]);
        assert_eq!((w.verdict().verdict, w.verdict().detail.as_str()), ("not tested", "the Trigger at 0 s not answered when the run ended"));
        // (Settles: from Time after each Trigger near the Reference)
        let mut w = watch(ReqKind::Settles);
        assert_eq!(w.see(0.0, &[1.0, 0.0, 1.0, 0.1, 2.0, NONE]), None);
        assert_eq!(w.see(1.0, &[1.0, 0.5, 1.0, 0.1, 2.0, NONE]), None);
        assert_eq!(w.see(2.0, &[1.0, 0.95, 1.0, 0.1, 2.0, NONE]), None);
        assert_eq!(w.verdict().verdict, "holds");
        assert_eq!(w.see(3.0, &[0.0, 0.5, 1.0, 0.1, 2.0, NONE]).as_deref(), Some("U = 0.5, Reference = 1: more than Tolerance = 0.1 apart 3 s after the Trigger at 0 s"));
        // (a new Trigger: its Time again before it is checked)
        let mut w = watch(ReqKind::Settles);
        w.see(0.0, &[1.0, 1.0, 1.0, 0.1, 2.0, NONE]);
        w.see(2.0, &[1.0, 1.0, 1.0, 0.1, 2.0, NONE]);
        w.see(3.0, &[0.0, 1.0, 1.0, 0.1, 2.0, NONE]);
        assert_eq!(w.see(4.0, &[1.0, 0.0, 1.0, 0.1, 2.0, NONE]), None);
        assert_eq!(w.verdict().verdict, "holds");
        // (a pulse between two samples, recorded at its event by the block: judged at its time)
        let mut w = watch(ReqKind::Always);
        assert_eq!(w.see(1.0, &[1.0, 1.0, 0.0, NONE, NONE]), None);
        assert_eq!(w.see(2.0, &[1.0, 1.0, 0.0, 1.4, NONE]).as_deref(), Some("its Condition false"));
        assert_eq!(w.verdict().at, Some(1.4));
        // (one before From: not watched then)
        let mut w = watch(ReqKind::Always);
        assert_eq!(w.see(1.0, &[1.0, 1.0, 5.0, NONE, NONE]), None);
        assert_eq!(w.see(2.0, &[1.0, 1.0, 5.0, 1.4, NONE]), None);
        assert_eq!(w.verdict().verdict, "not tested");
        // (a Trigger's pulse between samples, unanswered: violated at the deadline its block recorded;
        // answered by a Response's pulse after it: holds)
        let mut w = watch(ReqKind::Within);
        assert_eq!(w.see(1.0, &[0.0, 0.0, 0.5, NONE, NONE, NONE, NONE]), None);
        assert_eq!(w.see(2.0, &[0.0, 0.0, 0.5, 1.3, NONE, 1.8, NONE]).as_deref(), Some("no Response within 0.5 s of the Trigger at 1.3 s"));
        assert_eq!(w.verdict().at, Some(1.8));
        let mut w = watch(ReqKind::Within);
        assert_eq!(w.see(1.0, &[0.0, 0.0, 0.5, NONE, NONE, NONE, NONE]), None);
        assert_eq!(w.see(2.0, &[0.0, 0.0, 0.5, 1.3, 1.5, NONE, 1.5]), None);
        assert_eq!(w.verdict().verdict, "holds");
        // (Settles: a Trigger's pulse, its Time from its event's time)
        let mut w = watch(ReqKind::Settles);
        assert_eq!(w.see(0.5, &[0.0, 0.0, 1.0, 0.1, 2.0, NONE]), None);
        assert_eq!(w.see(1.0, &[0.0, 0.0, 1.0, 0.1, 2.0, 0.6]), None);
        assert_eq!(w.see(3.0, &[0.0, 0.0, 1.0, 0.1, 2.0, 0.6]).as_deref(), Some("U = 0, Reference = 1: more than Tolerance = 0.1 apart 2.4 s after the Trigger at 0.6 s"));
    }

    /// A Within's deadlines as its block judges them in a run, at their very times.
    #[test]
    fn a_within_s_block_judges_its_deadlines() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let r = "Fabelica.Automation.Requirements";
        // (a Response at the deadline's very instant: in time; 0.05 s after it: late. A deadline missed,
        // then a second Trigger answered at its deadline, all within one Interval: the first told)
        let text = format!("model Deadlines\n  {r}.Within exact(Trigger = time > 1, Response = time > 1.25, Time = 0.25){PL};\n  {r}.Within late(Trigger = time > 1, Response = time > 1.3, Time = 0.25){PL};\n  {r}.Within twice(Trigger = time > 0.1 and time < 0.15 or time > 0.4, Response = time > 0.3 and time < 0.35 or time > 0.5, Time = 0.1){PL};\n  {r}.Within pending(Trigger = time > 0.2 and time < 0.25 or time > 0.8, Response = time > 0.3 and time < 0.35, Time = 5){PL};\n  {r}.Always spanning(Condition = not (time > 0.4 and time < 0.6), From = 0.5){PL};\n  {r}.Always brief(Condition = true, Active = time > 0.3 and time < 0.4){PL};\n  annotation(experiment(StopTime = 3, Interval = 1));\nend Deadlines;\n");
        let (id, _, _, _) = run_to_end_given(&load(&text), None, &[], &Given::default()).unwrap_or_else(|e| panic!("{e}"));
        let got: Vec<(String, &str, Option<f64>)> = requirement_verdicts(id).unwrap().into_iter().map(|v| (v.inst, v.verdict, v.at.map(|t| (t * 1e6).round() / 1e6))).collect();
        // (a Trigger answered and another still waiting at the end within one Interval: tested, holds; an
        // Always' Condition false from before its From into it, back before the next sample: violated at From)
        assert_eq!(got, [("exact".to_string(), "holds", None), ("late".to_string(), "violated", Some(1.25)), ("twice".to_string(), "violated", Some(0.2)), ("pending".to_string(), "holds", None), ("spanning".to_string(), "violated", Some(0.5)), ("brief".to_string(), "holds", None)]);
    }

    /// A run of each kind: its verdicts in its log, by its id, its blocks' states as it went.
    #[test]
    fn a_run_watches_its_requirements() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let r = "Fabelica.Automation.Requirements";
        let text = format!("model ReqRun\n  Modelica.Blocks.Sources.Ramp ramp(height = 2, duration = 2){PL};\n  Modelica.Blocks.Sources.Constant two(k = 2){PL};\n  Modelica.Blocks.Sources.BooleanStep cmd(startTime = 1){PL};\n  Modelica.Blocks.Sources.BooleanStep answer(startTime = 1.5){PL};\n  {r}.InRange low(Max = 1.55) \"Below 1.55\"{PL};\n  {r}.InRange ok(Min = -1, Max = 3){PL};\n  {r}.Settles settles(Time = 2.5, Tolerance = 0.01){PL};\n  {r}.Within quick(Time = 1) \"Answered within 1 s\"{PL};\n  {r}.Within slow(Time = 0.2){PL};\n  {r}.Always never(From = 10){PL};\n  Modelica.Blocks.Sources.BooleanStep stop(startTime = 1, startValue = true){PL};\n  {r}.Always calm{PL};\nequation\n  connect(ramp.y, low.U);\n  connect(ramp.y, ok.U);\n  connect(ramp.y, settles.U);\n  connect(two.y, settles.Reference);\n  connect(cmd.y, quick.Trigger);\n  connect(answer.y, quick.Response);\n  connect(cmd.y, slow.Trigger);\n  connect(answer.y, slow.Response);\n  connect(cmd.y, never.Condition);\n  connect(stop.y, calm.Condition);\n  annotation(experiment(StopTime = 3, Interval = 0.1));\nend ReqRun;\n");
        let (end, ended) = std::sync::mpsc::channel();
        let log = Arc::new(Mutex::new(vec![]));
        let lg = log.clone();
        let st = start_telling(&load(&text), None, &[], 0.0, false, None, move |t| {
            lg.lock().unwrap().extend(t.log);
            if t.done {
                _ = end.send(t.error);
            }
        }, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
        let error = ended.recv().unwrap();
        let log = log.lock().unwrap().clone();
        assert_eq!(error, None, "{log:?}");
        let v = requirement_verdicts(st.id).unwrap();
        let got: Vec<(&str, &str)> = v.iter().map(|v| (v.inst.as_str(), v.verdict)).collect();
        assert_eq!(got, [("low", "violated"), ("ok", "holds"), ("settles", "holds"), ("quick", "holds"), ("slow", "violated"), ("never", "not tested"), ("calm", "violated")], "{log:?}");
        assert!((v[0].at.unwrap() - 1.6).abs() < 1e-6 && (v[4].at.unwrap() - 1.2).abs() < 1e-6 && v[0].text == "Below 1.55", "{v:?}");
        assert!(log.iter().any(|l| l.starts_with("requirement violated: low at 1.6 s: Below 1.55 (U = 1.6") && l.ends_with("above Max = 1.55)")), "{log:?}");
        assert!(log.iter().any(|l| l == "requirement slow: violated at 1.2 s (no Response within 0.2 s of the Trigger at 1 s)"), "{log:?}");
        assert!(log.iter().any(|l| l == "requirements: 3 hold, 3 violated, 1 not tested"), "{log:?}");
        // (their states on their icons: set the step after each was told; calm's at a time event's instant,
        // its Condition's step at 1 s)
        let last = |n: &str| *trace(n, st.id, None).unwrap().unwrap_or_else(|e| panic!("{e}")).1.last().unwrap();
        assert_eq!((last("low.ReqState"), last("ok.ReqState"), last("never.ReqState"), last("calm.ReqState")), (2.0, 1.0, 0.0, 2.0), "{log:?}");
        assert!((v[6].at.unwrap() - 1.0).abs() < 1e-6, "{v:?}");
    }

    /// The examples' verdicts, as the manual gives them: LevelControlRequirements' controller too
    /// fast (its valve at 100 % at the step, the level 6 cm above its set point 300 s later), tuned
    /// to k 150, Ti 400 s all hold; PumpDryRunProtection's trip in time, its level never below
    /// 0.2 m (not tested), and with an on delay of 90 s both violated.
    #[test]
    fn the_examples_requirements_are_judged_as_the_manual_says() {
        let verdicts_set = |name: &str, params: &[(&str, f64)], set: &[(&str, &str)]| {
            let text = EXAMPLES.iter().find(|e| e.0 == name).unwrap().1;
            let given = Given { params: params.iter().map(|(n, v)| (n.to_string(), *v)).collect(), inputs: set.iter().map(|(n, e)| (n.to_string(), e.to_string())).collect(), ..Default::default() };
            let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &given).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(stopped, None, "{log:?}");
            // (to a tenth of a second: a Boolean's change is judged at its event's own time)
            requirement_verdicts(id).unwrap().into_iter().map(|v| (v.inst, v.verdict, v.at.map(|t| (t * 10.0).round() / 10.0))).collect::<Vec<_>>()
        };
        let verdicts = |name: &str, params: &[(&str, f64)]| verdicts_set(name, params, &[]);
        let s = |x: &str| x.to_string();
        assert_eq!(verdicts("LevelControlRequirements", &[]), [(s("noOverflow"), "holds", None), (s("settled"), "violated", Some(900.0)), (s("reserve"), "violated", Some(600.0))]);
        assert!(verdicts("LevelControlRequirements", &[("lic101.k", 150.0), ("lic101.Ti", 400.0)]).iter().all(|v| v.1 == "holds"));
        assert_eq!(verdicts("PumpDryRunProtection", &[]), [(s("tripsInTime"), "holds", None), (s("neverDry"), "not tested", None)]);
        assert_eq!(verdicts("PumpDryRunProtection", &[("dly710.T", 90.0)]), [(s("tripsInTime"), "violated", Some(421.1)), (s("neverDry"), "violated", Some(471.7))]);
        // (HeaterTrip2oo3: as given all hold, the instant two switches are on seen though it lasts no time;
        // two switches failed low: the water too hot, that instant never comes; one failed high: the trip at
        // the first sound switch, the water never warm enough)
        let held = |x: &str| (s(x), "holds", None);
        assert_eq!(verdicts("HeaterTrip2oo3", &[]), [held("notScalding"), held("heatsUp"), held("tripsInTime"), held("noSingleTrip")]);
        assert_eq!(verdicts("HeaterTrip2oo3", &[("tsh715b.UpperLimit", 200.0), ("tsh715c.UpperLimit", 200.0)]), [(s("notScalding"), "violated", Some(282.5)), held("heatsUp"), (s("tripsInTime"), "not tested", None), held("noSingleTrip")]);
        assert_eq!(verdicts("HeaterTrip2oo3", &[("tsh715c.UpperLimit", 20.0)]), [held("notScalding"), (s("heatsUp"), "violated", Some(300.0)), held("tripsInTime"), held("noSingleTrip")]);
        // (DutyStandbyPumps: its rules hold, with P2 not ready for a minute too; two not ready, one runs)
        let holds = [(s("asDemanded"), "holds", None), (s("onlyReady"), "holds", None), (s("fewestHours"), "holds", None)];
        assert_eq!(verdicts("DutyStandbyPumps", &[]), holds);
        assert_eq!(verdicts_set("DutyStandbyPumps", &[], &[("P2_OK", "not (time > 180 and time < 240)")]), holds);
        assert_eq!(verdicts_set("DutyStandbyPumps", &[], &[("P1_OK", "false"), ("P3_OK", "false")]), holds);
    }

    /// A requirement over a part whose vector input is bound by an expression of time, `duty(Ok = {true,
    /// not (time > 180 and time < 240), true})`: the run's hand forcing leaves an array input as it is (a
    /// scalar switch around it has not its shape, which the compiler refuses), and the selection follows it.
    #[test]
    fn a_vector_input_bound_by_an_expression_runs() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model VectorBound\n  Fabelica.Automation.Logic.DutyStandby duty(Demand = if time < 120 then 1 elseif time < 300 then 2 else 1, Hours = {{1200, 800, 950}}, Ok = {{true, not (time > 180 and time < 240), true}}){PL};\n  Fabelica.Automation.Requirements.Always onlyReady(Condition = (not duty.Run[1] or duty.Ok[1]) and (not duty.Run[2] or duty.Ok[2]) and (not duty.Run[3] or duty.Ok[3])){PL};\n  annotation(experiment(StopTime = 420, Interval = 0.5));\nend VectorBound;\n");
        let (id, _, log, stopped) = run_to_end_given(&load(&text), None, &[], &Given::default()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(stopped, None, "{log:?}");
        let at = |n: &str, t: f64| {
            let (x, y) = trace(n, id, None).unwrap().unwrap();
            y[x.partition_point(|s| *s < t - 1e-9).min(y.len() - 1)]
        };
        // (P2 not ready from 180 to 240 s: P1 runs in its place)
        assert_eq!([at("duty.Run[1]", 200.0), at("duty.Run[2]", 200.0), at("duty.Run[3]", 200.0)], [1.0, 0.0, 1.0]);
        assert_eq!([at("duty.Run[1]", 250.0), at("duty.Run[2]", 250.0)], [0.0, 1.0]);
        assert_eq!(requirement_verdicts(id).unwrap()[0].verdict, "holds");
    }

    /// A test file's cases with `requirements`: "hold" fails where one is violated or not tested,
    /// "not violated" lets one not tested pass, named verdicts each checked; a name of no block, a
    /// model without requirements fail; a verdict misspelt is refused.
    #[test]
    fn a_test_case_checks_its_requirements() {
        let dir = std::env::temp_dir().join(format!("fabelica-req-cases-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["LevelControlRequirements", "PumpDryRunProtection", "LevelControl"] {
            std::fs::write(dir.join(format!("{name}.mo")), EXAMPLES.iter().find(|e| e.0 == name).unwrap().1).unwrap();
        }
        let tuned = r#""param": {"lic101.k": 150, "lic101.Ti": 400}"#;
        let tests = format!(r#"{{"tests": [
            {{"name": "as given", "model": "LevelControlRequirements.mo", "requirements": "hold"}},
            {{"name": "tuned", "model": "LevelControlRequirements.mo", {tuned}, "requirements": "hold"}},
            {{"name": "named", "model": "LevelControlRequirements.mo", "requirements": {{"reserve": "violated", "noOverflow": "holds", "nope": "holds"}}}},
            {{"name": "not violated", "model": "PumpDryRunProtection.mo", "requirements": "not violated"}},
            {{"name": "hold, one not tested", "model": "PumpDryRunProtection.mo", "requirements": "hold"}},
            {{"name": "none", "model": "LevelControl.mo", "requirements": "hold"}},
            {{"name": "misspelt", "model": "LevelControl.mo", "requirements": {{"a": "held"}}}},
            {{"name": "not violated each", "model": "LevelControlRequirements.mo", "requirements": {{"noOverflow": "not violated", "settled": "not violated"}}}}
        ]}}"#);
        std::fs::write(dir.join("tests.json"), tests).unwrap();
        let r = run_tests(&dir.join("tests.json"), &[], None, false).unwrap_or_else(|e| panic!("{e}"));
        let _ = std::fs::remove_dir_all(&dir);
        let cases = r["tests"].as_array().unwrap();
        let passed: Vec<bool> = cases.iter().map(|c| c["passed"] == true).collect();
        assert_eq!(passed, [false, true, false, true, false, false, false, false], "{r:#}");
        // (each verdict a check of its own, its time and why where it fails)
        let first = cases[0]["checks"].as_array().unwrap();
        assert_eq!(first.iter().map(|c| (c["expr"].as_str().unwrap(), c["actual"].as_str().unwrap(), c["passed"] == true)).collect::<Vec<_>>(), [("requirement noOverflow", "holds", true), ("requirement settled", "violated", false), ("requirement reserve", "violated", false)]);
        assert!(first[1]["at"] == 900.0 && first[1]["error"].as_str().unwrap().starts_with("violated: U = 1.563"), "{:#}", first[1]);
        let named = cases[2]["checks"].as_array().unwrap();
        assert_eq!(named.iter().map(|c| c["passed"] == true).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(named[2]["error"], "no such requirement block");
        assert_eq!(cases[5]["checks"][0]["error"], "the model has no requirement blocks");
        assert_eq!(cases[7]["checks"].as_array().unwrap().iter().map(|c| c["passed"] == true).collect::<Vec<_>>(), [true, false]);
        assert!(cases[6]["error"].as_str().unwrap().contains("\"holds\", \"violated\", \"not tested\", \"not violated\" or (an assumption) \"not met\""), "{:#}", cases[6]);
    }
}
