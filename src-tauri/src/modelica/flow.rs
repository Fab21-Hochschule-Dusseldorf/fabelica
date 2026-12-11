//! Material flow (fabelica#29): workpieces as rigid bodies of Rapier, stepped beside the model as
//! a [`Side`]. The diagram's Handling parts say where they come and go and what sees them: a
//! WorkpieceSource lets cubes go, Conveyors carry them (a contact's tangent velocity, the belt's
//! speed along its frame's x), a LightBarrier sees them, a WorkpieceSink takes them away. Their
//! places are their MultiBody frames' at the run's start, their sizes their parameters (as their 3D
//! looks have them, `Shaped`); the counts and the barriers' states the model's inputs
//! `flow__<inst>__<count|blocked>`, which prepare.rs binds to the parts' `Flow…` variables.

use super::cosim::Side;
use super::*;
use rapier3d::prelude::*;

/// What a part of the diagram is to the material flow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum FlowKind {
    Conveyor,
    Source,
    Sink,
    Barrier,
}

/// A part of the diagram the material flow takes (prepare.rs: top-level parts by their class).
#[derive(Clone, Debug)]
pub(super) struct FlowPart {
    pub(super) inst: String,
    pub(super) kind: FlowKind,
}

/// The classes the material flow takes, and what each is.
pub(super) const FLOW_CLASSES: [(&str, FlowKind); 4] = [
    ("Fabelica.Handling.Conveyor", FlowKind::Conveyor),
    ("Fabelica.Handling.WorkpieceSource", FlowKind::Source),
    ("Fabelica.Handling.WorkpieceSink", FlowKind::Sink),
    ("Fabelica.Handling.LightBarrier", FlowKind::Barrier),
];

/// The run's input a part's output comes from: `flow__<inst>__<x>`, a source's and a sink's
/// `count`, a barrier's `blocked`.
pub(super) fn flow_signal(inst: &str, x: &str) -> String {
    format!("flow__{inst}__{x}")
}

/// A part's outputs as the run's inputs, with their start values: (its variable, the input).
pub(super) fn flow_outputs(part: &FlowPart) -> Vec<(&'static str, String)> {
    match part.kind {
        FlowKind::Source | FlowKind::Sink => vec![("FlowCount", flow_signal(&part.inst, "count"))],
        FlowKind::Barrier => vec![("FlowBlocked", flow_signal(&part.inst, "blocked"))],
        FlowKind::Conveyor => vec![],
    }
}

/// Rapier's fixed step: 240 a second (a box at a belt's 0.5 m/s moves 2 mm a step).
const H: f64 = 1.0 / 240.0;

/// A frame at the run's start: where it is (m) and its axes in the world.
struct Frame {
    at: Vector,
    x: Vector,
    y: Vector,
    z: Vector,
}

impl Frame {
    /// Part `inst`'s frame_a, from the run's values at its start (`at`): `r_0` and the rows of `R.T`
    /// (frame_a's axes).
    fn of(at: &dyn Fn(&str) -> Option<f64>, inst: &str) -> Result<Frame, String> {
        let get = |n: String| at(&n).ok_or_else(|| format!("{inst}: its frame_a is not known at the start ({n}); is it mounted (world, FixedTranslation)?"));
        let r = |i: usize| get(format!("{inst}.frame_a.r_0[{i}]"));
        let t = |i: usize, j: usize| get(format!("{inst}.frame_a.R.T[{i},{j}]"));
        let row = |i: usize| -> Result<Vector, String> { Ok(Vector::new(t(i, 1)? as f32, t(i, 2)? as f32, t(i, 3)? as f32)) };
        Ok(Frame { at: Vector::new(r(1)? as f32, r(2)? as f32, r(3)? as f32), x: row(1)?, y: row(2)?, z: row(3)? })
    }
    /// A point given in the frame's axes (m), in the world.
    fn point(&self, x: f32, y: f32, z: f32) -> Vector {
        self.at + self.x * x + self.y * y + self.z * z
    }
    /// Its rotation as an axis times its angle, as Rapier's builders take it.
    fn rotation(&self) -> Vector {
        // (the matrix whose columns are the axes, to a quaternion: Shepperd's way, the largest
        // of its four first for accuracy)
        let (m00, m01, m02) = (self.x.x, self.y.x, self.z.x);
        let (m10, m11, m12) = (self.x.y, self.y.y, self.z.y);
        let (m20, m21, m22) = (self.x.z, self.y.z, self.z.z);
        let tr = m00 + m11 + m22;
        let (w, x, y, z) = if tr > 0.0 {
            let s = (tr + 1.0).sqrt() * 2.0;
            (0.25 * s, (m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s)
        } else if m00 > m11 && m00 > m22 {
            let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
            ((m21 - m12) / s, 0.25 * s, (m01 + m10) / s, (m02 + m20) / s)
        } else if m11 > m22 {
            let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
            ((m02 - m20) / s, (m01 + m10) / s, 0.25 * s, (m12 + m21) / s)
        } else {
            let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
            ((m10 - m01) / s, (m02 + m20) / s, (m12 + m21) / s, 0.25 * s)
        };
        let (w, x, y, z) = if w < 0.0 { (-w, -x, -y, -z) } else { (w, x, y, z) };
        let half = (x * x + y * y + z * z).sqrt();
        if half < 1e-9 {
            return Vector::new(0.0, 0.0, 0.0);
        }
        let angle = 2.0 * half.atan2(w);
        Vector::new(x, y, z) * (angle / half)
    }
}

/// The belts, for Rapier's contacts: each belt's collider and its surface's velocity now.
struct Belts {
    speed: std::collections::HashMap<ColliderHandle, Vector>,
}

impl PhysicsHooks for Belts {
    fn modify_solver_contacts(&self, ctx: &mut ContactModificationContext) {
        // (a belt's surface moves: each contact's tangent velocity, as a conveyor's)
        let (belt, sign) = match (self.speed.get(&ctx.collider1), self.speed.get(&ctx.collider2)) {
            (Some(v), _) => (*v, 1.0),
            (_, Some(v)) => (*v, -1.0),
            _ => return,
        };
        if let ModifiableContacts::Rigid(m) = &mut ctx.contacts {
            for c in m.solver_contacts.iter_mut() {
                c.tangent_velocity = belt * sign;
            }
        }
    }
}

struct Belt {
    inst: String,
    collider: ColliderHandle,
    /// along its frame's x, in the world
    along: Vector,
    /// m/s while it runs
    speed: f64,
}

struct Source {
    inst: String,
    at: Frame,
    size: f32,
    mass: f32,
    period: f64,
    released: bool,
    /// the releases asked so far (its period's, its Release's edges), at most one more than it let go
    due: u64,
    /// its periods so far
    ticks: u64,
    count: u64,
}

struct Counter {
    inst: String,
    collider: ColliderHandle,
    count: u64,
    /// a barrier: blocked at any of the step's substeps (a pass shorter than the Interval seen too)
    seen: bool,
}

/// The material flow of a run: Rapier's world, stepped in fixed steps of [`H`] since the run's
/// start up to each step's end.
pub(super) struct FlowSide {
    world: PhysicsWorld,
    belts: Vec<Belt>,
    hooks: Belts,
    sources: Vec<Source>,
    sinks: Vec<Counter>,
    barriers: Vec<Counter>,
    events: ChannelEventCollector,
    collisions: std::sync::mpsc::Receiver<CollisionEvent>,
    /// Rapier's steps since the run's start, at t0
    n: u64,
    t0: f64,
    /// the workpieces now in the world
    workpieces: usize,
    /// gravity's direction (the model World's n), and how far along it a workpiece is lost: 1 m
    /// below the lowest part (fallen off a belt, past a bin: taken out, not simulated for ever)
    down: Vector,
    floor: f32,
    lost: u64,
    /// the run's id: its workpieces' record's
    run: u64,
    /// the last workpiece's id, and each one's edge (m)
    next_id: u32,
    sizes: std::collections::HashMap<u32, f32>,
}

/// A workpiece at a time: its id, its middle (m), its rotation (a quaternion: w, x, y, z), its edge
/// (m). What the 3D view draws (`mo_workpieces`).
pub type Workpiece = (u32, [f32; 3], [f32; 4], f32);

/// The last runs' workpieces, by run: at each of their steps' ends, the time and each workpiece.
#[allow(clippy::type_complexity)]
static RECORDS: Mutex<Vec<(u64, Vec<(f64, Vec<Workpiece>)>)>> = Mutex::new(Vec::new());

/// A record for run `run`, the oldest of four let go.
fn keep_record(run: u64) {
    let mut r = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    r.retain(|x| x.0 != run);
    if r.len() >= 4 {
        r.remove(0);
    }
    r.push((run, vec![]));
}

/// Run `run`'s workpieces at time `at` (its last step at or before it; none: the latest), for the
/// 3D view; none of a run without a material flow.
pub fn workpieces(run: u64, at: Option<f64>) -> Vec<Workpiece> {
    let r = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    let Some((_, rec)) = r.iter().find(|x| x.0 == run) else { return vec![] };
    let k = match at {
        Some(t) => rec.partition_point(|x| x.0 <= t + 1e-9).checked_sub(1),
        None => rec.len().checked_sub(1),
    };
    k.and_then(|k| rec.get(k)).map(|x| x.1.clone()).unwrap_or_default()
}

impl FlowSide {
    /// The world of the diagram's flow parts at the run's start: their frames from its values there
    /// (`at`, all read at once: rumoca's `get` works out every value for each name), their sizes
    /// from `shapes` (their 3D looks' parameters, mm), gravity along the World's `n` (none read: z
    /// up). None where it has no source.
    pub(super) fn start(parts: &[FlowPart], at: &dyn Fn(&str) -> Option<f64>, shapes: &[Shaped], n: Option<[f64; 3]>, t0: f64, run: u64) -> Result<Option<FlowSide>, String> {
        if !parts.iter().any(|p| p.kind == FlowKind::Source) {
            return Ok(None);
        }
        let mm = |inst: &str, n: &str, or: f64| -> f64 {
            shapes.iter().find(|x| x.inst == inst).and_then(|x| x.values.iter().find(|v| v.0 == n)).and_then(|v| v.1.as_f64()).unwrap_or(or)
        };
        let down = n.map(|n| Vector::new(n[0] as f32, n[1] as f32, n[2] as f32).normalize_or_zero()).filter(|d| *d != Vector::ZERO).unwrap_or(Vector::NEG_Z);
        let mut world = PhysicsWorld::default();
        world.gravity = down * 9.81;
        world.integration_parameters.dt = H as f32;
        let (collision_send, collisions) = std::sync::mpsc::channel();
        let (force_send, _) = std::sync::mpsc::channel();
        let (tear_send, _) = std::sync::mpsc::channel();
        let events = ChannelEventCollector::new(collision_send, force_send, tear_send);
        let mut side = FlowSide { world, belts: vec![], hooks: Belts { speed: Default::default() }, sources: vec![], sinks: vec![], barriers: vec![], events, collisions, n: 0, t0, workpieces: 0, down, floor: f32::MIN, lost: 0, run, next_id: 0, sizes: Default::default() };
        keep_record(run);
        for p in parts {
            let f = Frame::of(at, &p.inst)?;
            side.floor = side.floor.max(f.at.dot(down) + 1.0);
            let inst = p.inst.clone();
            match p.kind {
                FlowKind::Conveyor => {
                    // (its belt: Length along x from frame_a, Width across, its top Height above it)
                    let (l, w, h) = (mm(&inst, "Length", 1000.0) as f32 / 1000.0, mm(&inst, "Width", 100.0) as f32 / 1000.0, mm(&inst, "Height", 300.0) as f32 / 1000.0);
                    let t = 0.01;
                    let collider = side.world.insert_collider(ColliderBuilder::cuboid(l / 2.0, w / 2.0, t / 2.0).translation(f.point(l / 2.0, 0.0, h - t / 2.0)).rotation(f.rotation()).friction(0.8).active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS).build(), None);
                    side.belts.push(Belt { inst, collider, along: f.x, speed: mm(&p.inst, "Speed", 100.0) / 1000.0 });
                }
                FlowKind::Source => {
                    let size = mm(&inst, "Size", 50.0) as f32 / 1000.0;
                    let mass = mm(&inst, "Mass", 0.2) as f32;
                    // (Release false before the start, as Modelica's edge() and a PLC's R_TRIG have it:
                    // one true at the start, a pulse's from 0, lets one go)
                    side.sources.push(Source { inst, at: f, size, mass, period: mm(&p.inst, "Period", 2.0), released: false, due: 0, ticks: 0, count: 0 });
                }
                FlowKind::Sink => {
                    // (its box: Length along x, Width across, Height up, frame_a at its bottom's middle)
                    let (l, w, h) = (mm(&inst, "Length", 300.0) as f32 / 1000.0, mm(&inst, "Width", 300.0) as f32 / 1000.0, mm(&inst, "Height", 200.0) as f32 / 1000.0);
                    let collider = side.world.insert_collider(ColliderBuilder::cuboid(l / 2.0, w / 2.0, h / 2.0).translation(f.point(0.0, 0.0, h / 2.0)).rotation(f.rotation()).sensor(true).active_events(ActiveEvents::COLLISION_EVENTS).build(), None);
                    side.sinks.push(Counter { inst, collider, count: 0, seen: false });
                }
                FlowKind::Barrier => {
                    // (its beam: along y, Width long, thin, at frame_a)
                    let w = mm(&inst, "Width", 200.0) as f32 / 1000.0;
                    let collider = side.world.insert_collider(ColliderBuilder::cuboid(0.0025, w / 2.0, 0.0025).translation(f.at).rotation(f.rotation()).sensor(true).active_events(ActiveEvents::COLLISION_EVENTS).build(), None);
                    side.barriers.push(Counter { inst, collider, count: 0, seen: false });
                }
            }
        }
        Ok(Some(side))
    }

    /// Whether a source's place is free: no workpiece within a cube's edge across of where its
    /// next one's would be.
    fn free(world: &PhysicsWorld, src: &Source) -> bool {
        let at = src.at.point(0.0, 0.0, src.size / 2.0 + 0.001);
        // (one in its column below it too, a cube's edge across: frame_a some way above the belt,
        // the last one lying where it fell; one above it, within an edge)
        let up = src.at.z;
        !world.bodies.iter().any(|(_, b)| {
            let d = b.translation() - at;
            let along = d.dot(up);
            b.is_dynamic() && (d - up * along).length() < src.size && along < src.size && along > -4.0 * src.size
        })
    }

    /// A source lets a cube go: its bottom at its frame_a, resting. Never asleep: Rapier puts a body
    /// slower than 0.1 m/s to sleep after 0.5 s and skips its contacts, so a cube on a slow belt
    /// would stop, and one on a stopped belt stay when it runs again.
    fn release(world: &mut PhysicsWorld, src: &Source, id: u32) {
        let body = RigidBodyBuilder::dynamic().can_sleep(false).user_data(id as u128).translation(src.at.point(0.0, 0.0, src.size / 2.0 + 0.001)).rotation(src.at.rotation()).build();
        let volume = src.size * src.size * src.size;
        let collider = ColliderBuilder::cuboid(src.size / 2.0, src.size / 2.0, src.size / 2.0).density(src.mass / volume.max(1e-12)).friction(0.8).active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS).build();
        world.insert(body, collider);
    }
}

impl Side for FlowSide {
    fn step(&mut self, s: &mut rumoca_sim::SimulationSession, to: f64, _live: &Live) -> Result<(), String> {
        // (the belts' speeds and the sources' releases as the model has them at the step's start; all
        // values at once, as run.rs's `sample`: rumoca's `get` works them all out for each name)
        let all = s.state().map(|st| st.values).unwrap_or_default();
        let on = |n: String| all.get(&n).copied().or_else(|| s.get(&n).ok().flatten()).is_some_and(|v| v > 0.5);
        for b in &self.belts {
            let v = if on(format!("{}.Run", b.inst)) { b.speed } else { 0.0 };
            self.hooks.speed.insert(b.collider, b.along * v as f32);
        }
        for src in self.sources.iter_mut() {
            let now = on(format!("{}.Release", src.inst));
            if src.period <= 0.0 && now && !src.released {
                src.due = (src.due + 1).min(src.count + 1);
            }
            src.released = now;
        }
        // (its steps since the run's start up to the step's end, each H long)
        while (self.n + 1) as f64 * H <= to - self.t0 + 1e-9 {
            let t = self.t0 + self.n as f64 * H;
            for src in &mut self.sources {
                // (a source with a period: one asked at the start and each Period on)
                // (while its place is taken one waits, as in a magazine: the periods in between
                // let none more go, not a backlog that leaves at once when the belt runs again)
                if src.period > 0.0 && (src.ticks as f64) * src.period <= t - self.t0 + 1e-9 {
                    src.ticks += 1;
                    src.due = (src.due + 1).min(src.count + 1);
                }
                // (one asked lets go where its place is free, as a magazine: one still lying there,
                // a stopped belt's, holds the next back, not one made inside it)
                if src.count < src.due && Self::free(&self.world, src) {
                    self.next_id += 1;
                    self.sizes.insert(self.next_id, src.size);
                    Self::release(&mut self.world, src, self.next_id);
                    src.count += 1;
                    self.workpieces += 1;
                }
            }
            self.world.step_with_events(&self.hooks, &self.events);
            self.n += 1;
            while let Ok(e) = self.collisions.try_recv() {
                let (a, b) = (e.collider1(), e.collider2());
                if let Some(bar) = self.barriers.iter_mut().find(|x| x.collider == a || x.collider == b) {
                    // (the barrier's count: the workpieces in its beam now)
                    bar.count = if e.started() { bar.count + 1 } else { bar.count.saturating_sub(1) };
                    bar.seen |= e.started();
                } else if let Some(sink) = self.sinks.iter_mut().find(|x| x.collider == a || x.collider == b).filter(|_| e.started()) {
                    let other = if sink.collider == a { b } else { a };
                    if let Some(body) = self.world.colliders.get(other).and_then(|c| c.parent()) {
                        self.world.remove_body(body);
                        sink.count += 1;
                        self.workpieces = self.workpieces.saturating_sub(1);
                    }
                }
            }
        }
        // (fallen off a belt or past a bin, below all its parts: taken out)
        let fallen: Vec<RigidBodyHandle> = self.world.bodies.iter().filter(|(_, b)| b.translation().dot(self.down) > self.floor).map(|(h, _)| h).collect();
        for h in fallen {
            self.world.remove_body(h);
            self.workpieces = self.workpieces.saturating_sub(1);
            self.lost += 1;
        }
        // (where each one is at the step's end, for the 3D view; the oldest tenth let go of a long
        // run's, a real-time one's that goes on for days)
        let now: Vec<Workpiece> = self.world.bodies.iter().filter(|(_, b)| b.is_dynamic()).map(|(_, b)| {
            let (p, q, id) = (b.translation(), b.rotation(), b.user_data as u32);
            (id, [p.x, p.y, p.z], [q.w, q.x, q.y, q.z], self.sizes.get(&id).copied().unwrap_or(0.05))
        }).collect();
        if let Some((_, rec)) = RECORDS.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().find(|x| x.0 == self.run) {
            if rec.len() >= 200_000 {
                rec.drain(..20_000);
            }
            rec.push((to, now));
        }
        let set = |s: &mut rumoca_sim::SimulationSession, n: String, v: f64| s.set_input(&n, v).map_err(|e| format!("material flow {n}: {e}"));
        for src in &self.sources {
            set(s, flow_signal(&src.inst, "count"), src.count as f64)?;
        }
        for sink in &self.sinks {
            set(s, flow_signal(&sink.inst, "count"), sink.count as f64)?;
        }
        // (a barrier blocked over the step where a workpiece was in its beam at any of its substeps)
        for bar in &mut self.barriers {
            set(s, flow_signal(&bar.inst, "blocked"), if bar.count > 0 || bar.seen { 1.0 } else { 0.0 })?;
            bar.seen = false;
        }
        Ok(())
    }

    fn started(&self, from_snapshot: bool) -> Vec<String> {
        // (a snapshot holds no workpieces: from its time the belts are empty and the counts start at 0)
        vec![format!("material flow: Rapier, {} belt{}, {} source{}, steps of {} ms{}", self.belts.len(), if self.belts.len() == 1 { "" } else { "s" }, self.sources.len(), if self.sources.len() == 1 { "" } else { "s" }, num((H * 1e4).round() / 10.0), if from_snapshot { ", from the snapshot's time with no workpieces, its counts from 0" } else { "" })]
    }

    fn finish(&mut self) -> Vec<String> {
        let lost = if self.lost > 0 { format!(", {} fell off", self.lost) } else { String::new() };
        let let_go = self.sources.iter().map(|x| x.count).sum::<u64>();
        vec![format!("material flow: {let_go} workpiece{} let go, {} on their way at the end{lost}", if let_go == 1 { "" } else { "s" }, self.workpieces)]
    }
}
