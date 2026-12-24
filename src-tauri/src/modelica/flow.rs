//! Material flow (fabelica#29): workpieces as rigid bodies of Rapier, stepped beside the model as
//! a [`Side`]. The diagram's Handling parts say where they come and go and what sees them: a
//! WorkpieceSource lets cubes go, Conveyors carry them (a contact's tangent velocity, the belt's
//! speed along its frame's x), a LightBarrier sees them, a Station holds each for its processing,
//! a Cylinder's rod end pushes them, a RotaryTable's plate and a StarWheel on it carry them, Guides
//! lead them (the machines' moving parts: kinematic bodies where the model has them), a
//! WorkpieceSink takes them away. The others' places are their MultiBody frames' at the run's
//! start, their sizes their parameters (as their 3D looks have them, `Shaped`); the counts and the
//! barriers' states the model's inputs `flow__<inst>__<count|blocked>`, which prepare.rs binds to
//! the parts' `Flow…` variables.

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
    Station,
    /// a Cylinder: its rod's end (and Plate) a kinematic body where the model has it
    Pusher,
    Filler,
    /// the machines' moving parts, each a kinematic body where the model has its frame: a
    /// RotaryTable's plate, a LinearAxis's carriage, a Swivel's arm; a StarWheel, a Guide on theirs
    RotaryTable,
    LinearAxis,
    Swivel,
    StarWheel,
    Guide,
    /// a LeadIn: a nose at a belt's side the workpieces slide round
    LeadIn,
    /// a Channel: two profile rails along a belt; a GuideRing: a flat ring round a star wheel; a Plate: a
    /// dead plate the workpieces slide over (its Friction)
    Channel,
    GuideRing,
    Plate,
    /// sensors: a diffuse one along its x (a ray); a camera's field and an RFID head's, as a barrier's beam
    Proximity,
    Camera,
    Rfid,
    /// a Gripper: takes the workpiece between its jaws, carries it, sets it on another (joins it)
    Gripper,
    /// a Fixture: a body of an STL file's shape (a CAD part), on its frame_a
    Fixture,
    /// a MobileRobot: a kinematic body where the model has it, a belt on its top that drives with it
    MobileRobot,
    /// a Buffer: a stretch of a belt, the workpieces on it counted, a gate at its entry (its Capacity)
    Buffer,
    /// Workers: a pool of them, which stations of its number need for their setups and processing
    Workers,
    /// a Stopper: holds the workpiece that reaches its place while the model's Stop is on
    Stopper,
}

/// A part of the diagram the material flow takes (prepare.rs: top-level parts by their class).
#[derive(Clone, Debug)]
pub(super) struct FlowPart {
    pub(super) inst: String,
    pub(super) kind: FlowKind,
    /// a source's class of workpieces (`Workpiece = "Fabelica.Handling.Bottle"`), or why not
    pub(super) workpiece: Option<Result<WorkpieceClass, String>>,
    /// a Fixture's File read (m, in its frame_a's axes), or why not; its Friction
    pub(super) mesh: Option<Result<FixtureFile, String>>,
    pub(super) friction: Option<Result<f32, String>>,
    /// a Fixture's Collision: none its mesh; Convex its parts in convex pieces (true), Hulls each its
    /// hull (false) (convex.rs)
    pub(super) pieces: Option<bool>,
    /// a LightBarrier's Attribute: a parameter of the workpieces' class, its Value
    pub(super) attribute: Option<String>,
    /// the variables its class declares: the run binds only these of its outputs (a project's copy of
    /// an older library's class has fewer: a LightBarrier's FlowValue, a Station's FlowSetup)
    pub(super) vars: std::collections::HashSet<String>,
}

/// A Fixture's File read: an STL file's triangles, or an OpenSCAD file's shapes (fabelica#35) as
/// convex pieces, native where they are, with what was made of them.
#[derive(Clone)]
pub(super) enum FixtureFile {
    Triangles(Vec<[Vector; 3]>),
    Shapes(Vec<(Pose, SharedShape)>, String),
}

impl std::fmt::Debug for FixtureFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FixtureFile::Triangles(t) => write!(f, "{} triangles", t.len()),
            FixtureFile::Shapes(p, say) => write!(f, "{} pieces: {say}", p.len()),
        }
    }
}

/// Whether a file's name (a query or a fragment after it left out) is an OpenSCAD file's.
pub(super) fn is_scad(uri: &str) -> bool {
    super::class_file::file_part(uri).to_ascii_lowercase().ends_with(".scad")
}

/// A Fixture's File, `modelica://…`, `file:///…` or beside the diagram: an STL file's triangles, or
/// an OpenSCAD file's shapes (its lengths in mm, as OpenSCAD's) in convex pieces, its gaps narrower
/// than `detail` (m, its Detail) closed (shape::closed).
pub(super) fn fixture_file(uri: &str, detail: f64, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<FixtureFile, String> {
    // (a STEP file: its mesh (mm) in m, as an STL file's triangles, fabelica#35)
    if let Some(path) = super::class_file::shape_path(uri, dir, libs).ok().filter(|p| super::occ::is_step(p)) {
        let tris = stl_triangles(&super::occ::step_stl(&path)?)?;
        return Ok(FixtureFile::Triangles(tris.into_iter().map(|t| t.map(|v| v * 0.001)).collect()));
    }
    if !is_scad(uri) {
        return stl_triangles(&super::class_file::shape_file(uri, dir, libs)?).map(FixtureFile::Triangles);
    }
    let path = super::class_file::shape_path(uri, dir, libs)?;
    let (pieces, made, notes) = scad_pieces(&path, detail * 1000.0)?;
    if pieces.is_empty() {
        return Err(format!("{}: no 3D shape made", path.display()));
    }
    // (its warnings, not its echoes, as a look's are said)
    let notes: String = notes.iter().filter(|n| !n.contains("ECHO: ")).take(3).map(|n| format!("; {n}")).collect();
    Ok(FixtureFile::Shapes(pieces.clone(), format!("its OpenSCAD file as {} convex pieces ({}){notes}", pieces.len(), made.say())))
}

/// An OpenSCAD file's shapes in convex pieces (m), its gaps narrower than `gap` (mm) closed, what
/// was made of them, what it echoed.
fn scad_pieces(path: &std::path::Path, gap: f64) -> Result<(Vec<(Pose, SharedShape)>, super::shape::Made, Vec<String>), String> {
    let (node, notes) = super::scad::evaluate_file(path)?;
    // (its tree walked, and let go, on a stack as deep as the one it was made on: not this thread's,
    // which a tree some 40000 deep overflows, aborting the app)
    let (pieces, made) = super::scad::deep(move || super::shape::pieces(&super::shape::closed(&node, gap), 0.001))?;
    Ok((pieces, made, notes))
}

/// A look's OpenSCAD text (a library part's, a workpiece class's, the file at `path` where it has
/// one: what it includes beside it) with the class's values (`defines`, `L=1600`) for the 3D view
/// (fabelica#35): its triangles as OpenSCAD draws them (mm), their colours, its mass properties where
/// `mass` (massOf's, of its convex pieces), what it echoed and warned of. Binary, little-endian:
/// u32 triangles, u8 flags (1 colours, 2 mass, 4 alphas), 3 bytes; f32 x 9 each triangle's corners;
/// f32 x 9 its colours (sRGB 0 to 1; one of none -1); f32 each triangle's alpha (where one is under
/// 1: `color([r, g, b, a])`, `color(c, alpha)`); f64 x 13 volume, centre, inertia; the notes, UTF-8.
pub fn scad_look(text: &str, path: Option<&std::path::Path>, defines: &[String], mass: bool) -> Result<Vec<u8>, String> {
    // (a look of an STL file, `shape3d(file = "x.stl")`: its triangles as written (mm), its colours
    // where Magics's are in it; its mass the 3D view's of its mesh)
    // (a STEP file's: its mesh, mm, as an STL file's, fabelica#35)
    if let Some(p) = path.filter(|p| super::occ::is_step(p)) {
        return stl_look(&super::occ::step_stl(p)?).map_err(|e| format!("{}: {e}", p.display()));
    }
    if let Some(p) = path.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("stl"))) {
        // (64 MB at most, as an external shape's file (shape_file))
        if let Some(m) = std::fs::metadata(p).ok().filter(|m| m.len() > 64 << 20) {
            return Err(format!("{}: {} MB, more than the 64 MB a look may have", p.display(), m.len() >> 20));
        }
        return stl_look(&std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?).map_err(|e| format!("{}: {e}", p.display()));
    }
    let at = path.map(std::path::Path::to_path_buf).unwrap_or_else(|| std::env::temp_dir().join("look.scad"));
    let (node, notes) = super::scad::evaluate_source(&at, text, defines)?;
    // (its tree walked, and let go, on a stack as deep as the one it was made on)
    let (faces, mass) = super::scad::deep(move || Ok((super::shape::look(&node)?, if mass { super::shape::mass(&node).ok() } else { None })))?;
    let colored = faces.iter().any(|f| f.1.is_some());
    let seen_through = faces.iter().any(|f| f.1.is_some_and(|c| c[3] < 1.0));
    let mut out = (faces.len() as u32).to_le_bytes().to_vec();
    out.extend([colored as u8 | (mass.is_some() as u8) << 1 | (seen_through as u8) << 2, 0, 0, 0]);
    for (t, _) in &faces {
        for x in t.iter().flatten() {
            out.extend((*x as f32).to_le_bytes());
        }
    }
    if colored {
        for (_, c) in &faces {
            let c = c.map_or([-1.0; 3], |c| [c[0], c[1], c[2]]);
            for x in std::iter::repeat_n(c, 3).flatten() {
                out.extend(x.to_le_bytes());
            }
        }
    }
    if seen_through {
        for (_, c) in &faces {
            // (an alpha of 0/0 opaque, not NaN: the view draws a face under 1 seen through, 1 solid, NaN neither)
            out.extend(c.map_or(1.0f32, |c| if c[3] < 1.0 { c[3].max(0.0) } else { 1.0 }).to_le_bytes());
        }
    }
    if let Some((v, cm, j)) = mass {
        for x in std::iter::once(v).chain(cm).chain(j.into_iter().flatten()) {
            out.extend(x.to_le_bytes());
        }
    }
    out.extend(notes.join("\n").into_bytes());
    Ok(out)
}

/// An STL file as a look (scad_look's bytes): its triangles, a binary one's colours by face where its
/// header has `COLOR=` (Materialise Magics: 5 bits each, red lowest, the top bit clear where the face
/// has one; set, the header's own, as three's STL loader draws a Fixture's).
pub(super) fn stl_look(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut tris = stl_triangles(bytes)?;
    // (a body wound inward turned outward, as a Fixture's mesh is: the view draws a look's front faces only)
    if let (true, v) = body(&tris) {
        if v < 0.0 {
            tris.iter_mut().for_each(|t| t.swap(1, 2));
        }
    }
    // (`COLOR=` and its red, green, blue in the header's first 80 bytes: the last one before byte 70,
    // as three's STL loader takes it, which draws a Fixture's file: the same colours either way)
    let whole = (bytes.len() == 84 + 50 * tris.len()).then(|| (0..70).rev().find(|&i| &bytes[i..i + 6] == b"COLOR=")).flatten().map(|i| [bytes[i + 6], bytes[i + 7], bytes[i + 8]].map(|c| c as f32 / 255.0));
    let colours: Vec<Option<[f32; 3]>> = (0..tris.len()).map(|i| {
        let bits = if whole.is_some() { u16::from_le_bytes([bytes[84 + 50 * i + 48], bytes[84 + 50 * i + 49]]) } else { 0x8000 };
        if bits & 0x8000 == 0 { Some([bits & 31, bits >> 5 & 31, bits >> 10 & 31].map(|c| c as f32 / 31.0)) } else { whole }
    }).collect();
    let colored = colours.iter().any(Option::is_some);
    let mut out = (tris.len() as u32).to_le_bytes().to_vec();
    out.extend([colored as u8, 0, 0, 0]);
    for t in &tris {
        for v in t {
            out.extend([v.x, v.y, v.z].iter().flat_map(|x| x.to_le_bytes()));
        }
    }
    if colored {
        for c in &colours {
            for x in std::iter::repeat_n(c.unwrap_or([-1.0; 3]), 3).flatten() {
                out.extend(x.to_le_bytes());
            }
        }
    }
    Ok(out)
}

/// An STL file's triangles (binary, or ASCII: `solid … vertex x y z …`), as written.
pub(super) fn stl_triangles(bytes: &[u8]) -> Result<Vec<[Vector; 3]>, String> {
    // (binary where its size is its count's: 84 bytes and 50 a triangle; a binary header may begin with "solid" too)
    let binary = bytes.get(80..84).is_some_and(|b| 84 + 50 * u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize == bytes.len());
    // (a text one as three's loader takes it: a byte order mark, blanks before "solid")
    let ascii = !binary && bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes).trim_ascii_start().starts_with(b"solid");
    let tris: Vec<[Vector; 3]> = if ascii {
        let text = String::from_utf8_lossy(bytes);
        let v: Vec<Vector> = text.lines().map(|l| l.split_whitespace()).filter_map(|mut w| (w.next() == Some("vertex")).then_some(w)).map(|w| {
            let n: Vec<f32> = w.filter_map(|x| x.parse().ok()).collect();
            Vector::new(n.first().copied().unwrap_or(0.0), n.get(1).copied().unwrap_or(0.0), n.get(2).copied().unwrap_or(0.0))
        }).collect();
        v.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect()
    } else {
        let n = bytes.get(80..84).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("not an STL file: shorter than its header")?;
        if bytes.len() < 84 + 50 * n {
            return Err(format!("not an STL file: {n} triangles said, {} bytes", bytes.len()));
        }
        let f = |at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        (0..n).map(|k| {
            let at = 84 + 50 * k + 12;
            let v = |i: usize| Vector::new(f(at + 12 * i), f(at + 12 * i + 4), f(at + 12 * i + 8));
            [v(0), v(1), v(2)]
        }).collect()
    };
    if tris.is_empty() {
        // (a binary one whose header begins with "solid", bytes after its triangles: as binary)
        let n = bytes.get(80..84).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        if ascii && n > 0 && bytes.len() > 84 + 50 * n {
            return stl_triangles(&bytes[..84 + 50 * n]);
        }
        return Err("no triangles in it".into());
    }
    // (a corner of nan or inf, a broken export's: said, not NaN bodies in the physics (a Fixture's
    // convex pieces, its mesh) or a look of none)
    if tris.iter().flatten().any(|v| !v.is_finite()) {
        return Err("a corner not a finite number (nan, inf)".into());
    }
    Ok(tris)
}

/// A class of workpieces a source lets go: its shape to the physics (0 a box, 1 a cylinder
/// standing), its size along x, across and up (m), its mass (kg), its friction, what it holds (ml),
/// its look (the 3D view draws it with its parameters' values; its bottom's middle at the look's origin).
#[derive(Clone, Debug, Serialize)]
pub struct WorkpieceClass {
    pub name: String,
    pub shape: u8,
    pub size: [f32; 3],
    pub mass: f32,
    pub friction: f32,
    /// its edges' rounding to the physics (m)
    pub edge: f32,
    /// 0 plastic, 1 glass, 2 metal (an inductive sensor's)
    pub material: u8,
    pub volume: f64,
    pub look: Option<Shape3d>,
    pub values: Vec<(String, serde_json::Value)>,
}

/// The classes the material flow takes, and what each is.
pub(super) const FLOW_CLASSES: [(&str, FlowKind); 25] = [
    ("Fabelica.Handling.Conveyor", FlowKind::Conveyor),
    ("Fabelica.Handling.WorkpieceSource", FlowKind::Source),
    ("Fabelica.Handling.WorkpieceSink", FlowKind::Sink),
    ("Fabelica.Handling.LightBarrier", FlowKind::Barrier),
    ("Fabelica.Handling.Station", FlowKind::Station),
    ("Fabelica.Handling.Cylinder", FlowKind::Pusher),
    ("Fabelica.Handling.Filler", FlowKind::Filler),
    ("Fabelica.Handling.RotaryTable", FlowKind::RotaryTable),
    ("Fabelica.Handling.LinearAxis", FlowKind::LinearAxis),
    ("Fabelica.Handling.Swivel", FlowKind::Swivel),
    ("Fabelica.Handling.StarWheel", FlowKind::StarWheel),
    ("Fabelica.Handling.Guide", FlowKind::Guide),
    ("Fabelica.Handling.LeadIn", FlowKind::LeadIn),
    ("Fabelica.Handling.Channel", FlowKind::Channel),
    ("Fabelica.Handling.GuideRing", FlowKind::GuideRing),
    ("Fabelica.Handling.Plate", FlowKind::Plate),
    ("Fabelica.Handling.Proximity", FlowKind::Proximity),
    ("Fabelica.Handling.Camera", FlowKind::Camera),
    ("Fabelica.Handling.Rfid", FlowKind::Rfid),
    ("Fabelica.Handling.Gripper", FlowKind::Gripper),
    ("Fabelica.Handling.Fixture", FlowKind::Fixture),
    ("Fabelica.Handling.MobileRobot", FlowKind::MobileRobot),
    ("Fabelica.Handling.Buffer", FlowKind::Buffer),
    ("Fabelica.Handling.Workers", FlowKind::Workers),
    ("Fabelica.Handling.Stopper", FlowKind::Stopper),
];

/// The run's input a part's output comes from: `flow__<inst>__<x>`, a source's and a sink's
/// `count`, a barrier's `blocked` and `kind`, a station's `busy`, `down` and `count`.
pub(super) fn flow_signal(inst: &str, x: &str) -> String {
    // (a part's path a name: `a5.filler` `a5__filler`, `robot[2].gripper` `robot_2___gripper`)
    format!("flow__{}__{x}", inst.replace('.', "__").replace(['[', ']', ','], "_"))
}

/// Part `inst`'s look's values among `shapes` (its parameters as the run has them): by its path, an
/// array's element by its array's, `robot[2].gripper` by `robot[].gripper`, where the looks ask its
/// elements once (they cannot differ, molib.rs `shaped_in`).
fn shaped<'a>(shapes: &'a [Shaped], inst: &str) -> Option<&'a Shaped> {
    let fits = |p: &str| p.split('.').count() == inst.split('.').count() && p.split('.').zip(inst.split('.')).all(|(a, b)| a == b || a.strip_suffix("[]").is_some_and(|n| b.strip_prefix(n).is_some_and(|r| r.starts_with('['))));
    shapes.iter().find(|x| x.inst == inst).or_else(|| shapes.iter().find(|x| fits(&x.inst)))
}

/// A part's outputs as the run's inputs, with their start values: (its variable, the input).
pub(super) fn flow_outputs(part: &FlowPart) -> Vec<(&'static str, String)> {
    match part.kind {
        FlowKind::Source | FlowKind::Sink => vec![("FlowCount", flow_signal(&part.inst, "count"))],
        FlowKind::Barrier => vec![("FlowBlocked", flow_signal(&part.inst, "blocked")), ("FlowKind", flow_signal(&part.inst, "kind")), ("FlowContent", flow_signal(&part.inst, "content")), ("FlowValue", flow_signal(&part.inst, "value"))],
        FlowKind::Filler => vec![("FlowHolding", flow_signal(&part.inst, "holding")), ("FlowContent", flow_signal(&part.inst, "content")), ("FlowKind", flow_signal(&part.inst, "kind")), ("FlowCount", flow_signal(&part.inst, "count"))],
        FlowKind::Station => vec![("FlowBusy", flow_signal(&part.inst, "busy")), ("FlowDown", flow_signal(&part.inst, "down")), ("FlowCount", flow_signal(&part.inst, "count")), ("FlowSetup", flow_signal(&part.inst, "setup"))],
        FlowKind::Proximity => vec![("FlowPresent", flow_signal(&part.inst, "present")), ("FlowDistance", flow_signal(&part.inst, "distance"))],
        FlowKind::Camera => vec![("FlowPresent", flow_signal(&part.inst, "present")), ("FlowKind", flow_signal(&part.inst, "kind")), ("FlowContent", flow_signal(&part.inst, "content")), ("FlowClosed", flow_signal(&part.inst, "closed"))],
        FlowKind::Rfid => vec![("FlowPresent", flow_signal(&part.inst, "present")), ("FlowUid", flow_signal(&part.inst, "uid")), ("FlowData", flow_signal(&part.inst, "data"))],
        FlowKind::RotaryTable => vec![("FlowBlocked", flow_signal(&part.inst, "blocked"))],
        FlowKind::MobileRobot => vec![("FlowPresent", flow_signal(&part.inst, "present"))],
        FlowKind::Workers => vec![("FlowBusy", flow_signal(&part.inst, "busy"))],
        FlowKind::Stopper => vec![("FlowHolding", flow_signal(&part.inst, "holding"))],
        FlowKind::Buffer => vec![("FlowLevel", flow_signal(&part.inst, "level")), ("FlowFull", flow_signal(&part.inst, "full")), ("FlowCount", flow_signal(&part.inst, "count"))],
        FlowKind::Conveyor | FlowKind::Pusher | FlowKind::LinearAxis | FlowKind::Swivel | FlowKind::StarWheel | FlowKind::Guide | FlowKind::LeadIn | FlowKind::Channel | FlowKind::GuideRing | FlowKind::Plate | FlowKind::Gripper | FlowKind::Fixture => vec![],
    }
}

/// The workpiece `id` is set on (a cap's bottle), and so on down, by `joined`; itself where it is on
/// none: what a sensor sees of an assembly.
fn root(joined: &std::collections::HashMap<u32, Vec<(RigidBodyHandle, u32)>>, id: u32) -> u32 {
    let mut at = id;
    for _ in 0..=joined.len() {
        match joined.iter().find(|(_, v)| v.iter().any(|x| x.1 == at)) {
            Some((lower, _)) => at = *lower,
            None => break,
        }
    }
    at
}

/// The parts of the assembly `id` is the lowest of: itself, those set on it, and so on up.
fn parts(joined: &std::collections::HashMap<u32, Vec<(RigidBodyHandle, u32)>>, id: u32) -> Vec<u32> {
    let mut all = vec![id];
    let mut k = 0;
    while k < all.len() {
        all.extend(joined.get(&all[k]).into_iter().flatten().map(|x| x.1));
        k += 1;
    }
    all
}

/// Whether triangles `tris` are a body, its volume the same from wherever it is taken (within half of
/// it: a CAD export's seams and small holes), not a surface; and their volume (times 6, negative: wound
/// inward).
pub(super) fn body(tris: &[[Vector; 3]]) -> (bool, f64) {
    let (lo, hi) = tris.iter().flatten().fold((Vector::splat(f32::MAX), Vector::splat(f32::MIN)), |(l, h), v| (l.min(*v), h.max(*v)));
    let off = Vector::splat((hi - lo).length() + 1e-3);
    let from = |o: Vector| tris.iter().map(|t| {
        let [a, b, c] = t.map(|v| (v - o).as_dvec3());
        a.dot(b.cross(c))
    }).sum::<f64>();
    let (v1, v2) = (from(lo - off), from(hi + off));
    ((v1 - v2).abs() < 0.5 * v1.abs().max(v2.abs()), v1)
}

/// The pool Rapier's steps run on, at most 4 threads: its contacts with a CAD file's many convex pieces
/// are small tasks, and all of a machine's cores, its efficiency ones too, waited on each other more
/// than they worked (B1 for 120 s: 59 s on 18 threads, 39 s on 4). The whole run on it was slower
/// (50 s): it waits, and holds one of the four. None where it cannot be made: the global one.
pub(super) fn pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(std::thread::available_parallelism().map_or(4, |n| n.get().min(4))).thread_name(|i| format!("material flow {i}")).build().ok()).as_ref()
}

/// A box `lo` to `hi` in a frame's axes (m), a piece of a moving part's shape.
fn piece(lo: [f32; 3], hi: [f32; 3]) -> (Pose, SharedShape) {
    let half = Vector::new(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2.0;
    (Pose::from_translation(Vector::new(lo[0], lo[1], lo[2]) + half), SharedShape::cuboid(half.x, half.y, half.z))
}

/// A piece of a ring about z, from `z0` to `z1` up (m): at angle `a.0` (rad) from radius `a.1` to
/// `a.2`, at `b.0` from `b.1` to `b.2`; convex. None where it is too thin to be a body.
fn sector(a: (f32, f32, f32), b: (f32, f32, f32), z0: f32, z1: f32) -> Option<(Pose, SharedShape)> {
    let points: Vec<Vector> = [a, b].iter().flat_map(|(t, r0, r1)| [*r0, *r1].into_iter().flat_map(move |r| [z0, z1].into_iter().map(move |z| Vector::new(r * t.cos(), r * t.sin(), z)))).collect();
    SharedShape::convex_hull(&points).map(|s| (Pose::IDENTITY, s))
}

/// Rapier's fixed step: 240 a second (a box at a belt's 0.5 m/s moves 2 mm a step).
const H: f64 = 1.0 / 240.0;
/// A workpiece in a part deeper than this (m), as the physics lets it under load (a queue the belts
/// press on, a drive that turns on what it holds): said at the run's end, in its statistics (fabelica#36).
const DEEP: f32 = 0.002;
/// Steps a workpiece is to be deeper than DEEP in a part to be said (3: 12.5 ms)
const LASTS: u64 = 3;
/// A part a drive carries in a workpiece deeper than this share of the narrowest workpiece's width: the
/// drive stands, as at its torque limit, until the part is free (under 1 mm) (fabelica#36); a squeeze of a
/// few millimetres, a workpiece half in a pocket pushed into a guide, passes.
const BLOCK: f32 = 0.1;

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
        Self::named(at, inst, "frame_a")
    }
    /// Part `inst`'s frame `frame` (frame_b, plate.frame_a…), from the run's values (`at`).
    fn named(at: &dyn Fn(&str) -> Option<f64>, inst: &str, frame: &str) -> Result<Frame, String> {
        let get = |n: String| at(&n).ok_or_else(|| format!("{inst}: its {frame} is not known ({n}); is it mounted (world, FixedTranslation)?"));
        let r = |i: usize| get(format!("{inst}.{frame}.r_0[{i}]"));
        let t = |i: usize, j: usize| get(format!("{inst}.{frame}.R.T[{i},{j}]"));
        let row = |i: usize| -> Result<Vector, String> { Ok(Vector::new(t(i, 1)? as f32, t(i, 2)? as f32, t(i, 3)? as f32)) };
        Ok(Frame { at: Vector::new(r(1)? as f32, r(2)? as f32, r(3)? as f32), x: row(1)?, y: row(2)?, z: row(3)? })
    }
    /// Where it is and how it is turned, as Rapier's bodies have it.
    fn pose(&self) -> Pose {
        Pose::from_parts(self.at, Rotation::from_mat3(&rapier3d::parry::math::Matrix::from_cols(self.x, self.y, self.z)).normalize())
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

/// A mobile robot: its body where the model has it (a mover), its belt on top a collider of that body.
struct Robot {
    inst: String,
    body: RigidBodyHandle,
    deck: ColliderHandle,
    /// its belt's speed (m/s) while it runs
    speed: f64,
    /// its belt's length, width and top above the floor (m)
    size: [f32; 3],
}

struct Belt {
    inst: String,
    /// its upper run, a slab, and its ends round its rollers
    colliders: Vec<ColliderHandle>,
    /// along its frame's x, in the world
    along: Vector,
    /// m/s while it runs
    speed: f64,
}

struct Source {
    inst: String,
    at: Frame,
    /// its workpieces' size along x and across (a cube's edge), up (m); their class (0: cubes, else
    /// its index in `classes` and 1)
    size: f32,
    height: f32,
    class: u16,
    mass: f32,
    period: f64,
    released: bool,
    /// the releases asked so far (its period's, its Release's edges), at most one more than it let go
    due: u64,
    /// when its next one is asked (a period's: Arrivals fixed or at random)
    next: f64,
    /// Arrivals: 0 fixed, 1 exponential, 2 uniform within Period +- Spread
    kind: u8,
    spread: f64,
    rng: Rng,
    /// the share of kind 2, and the stream that draws each one's kind
    share2: f64,
    kinds: Rng,
    count: u64,
    /// after the warm-up: how long one asked waited for its place (blocked)
    blocked: f64,
}

/// A seeded random generator (SplitMix64, as learn.rs's): the same seed, the same arrivals.
struct Rng(u64);
impl Rng {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A part's own stream of the run's seed (none: 1): its name mixed in (FNV-1a).
fn stream(seed: Option<u64>, name: &str) -> Rng {
    Rng(seed.unwrap_or(1) ^ name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))
}

/// A time drawn as a Distribution says (0 fixed: `mean`; 1 exponential with `mean`; 2 uniform
/// within `mean` +- `spread`, a step at least).
fn draw(rng: &mut Rng, kind: u8, mean: f64, spread: f64) -> f64 {
    match kind {
        1 => -(1.0 - rng.uniform()).ln() * mean,
        2 => (mean + spread * (2.0 * rng.uniform() - 1.0)).max(H),
        _ => mean,
    }
}

impl Source {
    /// The time to its next one: its Period, or drawn (exponential with the mean Period, uniform
    /// within Period +- Spread).
    fn interval(&mut self) -> f64 {
        draw(&mut self.rng, self.kind, self.period, self.spread)
    }
}

/// A station on a belt: holds the workpiece whose middle reaches its place (kinematic: those
/// behind it wait), processes it for a drawn time, lets it go; fails and is repaired.
struct Station {
    inst: String,
    at: Frame,
    /// half its frame across the belt (m): what it takes
    across: f32,
    kind: u8,
    mean: f64,
    spread: f64,
    rng: Rng,
    mtbf: f64,
    mttr: f64,
    /// its setup for another kind (s), the kind it is set up for (1 at the start) and the setup left (s)
    setup_time: f64,
    set_for: u8,
    setup_left: f64,
    /// the pool of Workers it needs one of (0: none), and whether it has one
    pool: u32,
    has_worker: bool,
    /// the workpiece it holds (its body, its id) and the processing left (s); the one it let go
    /// until it is away (an edge past its place)
    holding: Option<(RigidBodyHandle, u32)>,
    left: f64,
    leaving: Option<(RigidBodyHandle, u32)>,
    /// those it took: not again
    taken: std::collections::HashSet<u32>,
    count: u64,
    /// down until then; the operating time to its next failure
    down_until: Option<f64>,
    to_failure: f64,
    /// busy, down and setting up at any of the step's substeps (a processing shorter than the Interval seen too)
    busy_seen: bool,
    down_seen: bool,
    setup_seen: bool,
    /// after the warm-up: how long busy, setting up, waiting for a worker, blocked, starved, down
    busy: f64,
    setup: f64,
    waiting: f64,
    blocked: f64,
    starved: f64,
    down: f64,
}

impl Station {
    /// It works on what it holds now: not down, its worker with it where it needs one.
    fn working(&self) -> bool {
        self.holding.is_some() && self.down_until.is_none() && (self.pool == 0 || self.has_worker)
    }
}

/// A stopper on a belt: holds the workpiece whose middle reaches its place (`take`) while the
/// model's Stop is on, lets it go when it is off; those it held, not again.
struct Stopper {
    inst: String,
    at: Frame,
    across: f32,
    /// the model's Stop as the step started
    stop: bool,
    holding: Option<(RigidBodyHandle, u32)>,
    taken: std::collections::HashSet<u32>,
    /// it held one at any of the step's substeps
    held_seen: bool,
}

/// A pool of Workers: its number, how many, how many work now; the stations waiting for one (by
/// their index, first come first served); after the warm-up, those working times the time.
struct Pool {
    inst: String,
    /// the other Workers parts of its Pool, merged into it: their Busy its too
    also: Vec<String>,
    number: u32,
    count: usize,
    busy: usize,
    queue: std::collections::VecDeque<usize>,
    busy_time: f64,
}

/// A buffer, a stretch of a belt: the workpieces on it, each since it came; its gate at its entry.
struct Buffer {
    inst: String,
    /// its entry, on the belt's top, x along it
    at: Frame,
    /// its stretch along x and half its width across (m); at most so many on it (0: no gate)
    length: f32,
    across: f32,
    capacity: usize,
    /// the one its gate holds while it is full; those it held: not again
    holding: Option<(RigidBodyHandle, u32)>,
    taken: std::collections::HashSet<u32>,
    /// those on it now, each since when; how many left it, which (one pushed back onto it in a jam,
    /// over its end again: not counted again)
    on: Vec<(u32, f64)>,
    count: u64,
    left: std::collections::HashSet<u32>,
    /// full at any of the step's substeps
    full_seen: bool,
    /// after the warm-up: how many left it, its level times the time, its largest, how long full,
    /// the time each that left spent on it
    passed: u64,
    level_time: f64,
    max_level: usize,
    full: f64,
    dwell: Vec<f64>,
}

/// A filler on a belt: holds the workpiece whose middle reaches its place (as a station does), the
/// model's Fill flowing into it, until a rising edge of Release lets it go.
struct Filler {
    inst: String,
    at: Frame,
    across: f32,
    /// it holds the one it fills (Hold); else it fills the one standing under it, held by another
    hold: bool,
    holding: Option<(RigidBodyHandle, u32)>,
    taken: std::collections::HashSet<u32>,
    /// the model's Fill (ml/s) and Release as the step started
    fill: f64,
    release: bool,
    count: u64,
    /// what spilled (more than a workpiece's Volume), ml; held at any of the step's substeps
    spilled: f64,
    held_seen: bool,
    /// its count and spill as the warm-up ended: the statistics' are those since
    from: (u64, f64),
}

/// A machine's moving part (a Cylinder's rod end with its Plate, a RotaryTable's plate, a StarWheel):
/// a kinematic body on one of its part's frames, moved where the model has that frame, a step later
/// (from the step before's pose to the step's start's, over the substeps).
struct Mover {
    inst: String,
    frame: &'static str,
    /// a Cylinder's (the start's log counts them apart)
    cylinder: bool,
    body: RigidBodyHandle,
    last: Pose,
}

struct Counter {
    inst: String,
    /// a Sink, a Barrier, a Camera or an Rfid head (a field as a barrier's beam)
    what: FlowKind,
    collider: ColliderHandle,
    count: u64,
    /// a barrier: the workpieces in its beam (ids), the one it saw last in the step; a sink: how many of kind 2
    inside: Vec<u32>,
    last_id: u32,
    kind2: u64,
    /// a barrier: blocked at any of the step's substeps (a pass shorter than the Interval seen too)
    seen: bool,
    /// a barrier: after the warm-up, how long a workpiece was in its beam
    occupied: f64,
    /// an RFID head: its Write as the step before started
    write: bool,
    /// a barrier's Attribute: the parameter of the workpieces' class it tells as its Value
    attribute: Option<String>,
}

/// A Gripper: its frame_a where the model has it (as a mover's), Close as the step before started,
/// how far across its open jaws reach (m), the workpiece it holds and where that is in its frame.
/// A rotary table whose turn a workpiece can hold (fabelica#36): the parts it carries (those whose pose in
/// its plate's frame stays as it turns), known once it has turned 1 deg; blocked while one of them is in a
/// workpiece deeper than BLOCK of its width.
struct Drive {
    inst: String,
    /// its plate's pose and each mover's pose in it as the run starts
    start: Option<(Pose, Vec<Pose>)>,
    carried: Option<Vec<RigidBodyHandle>>,
    blocked: bool,
    /// when it was first blocked, how often, how deep the part went
    first: Option<f64>,
    times: u32,
    deepest: f32,
}

struct Gripper {
    inst: String,
    last: Pose,
    close: bool,
    reach: f32,
    holding: Option<(RigidBodyHandle, u32, Pose)>,
}

/// A diffuse proximity sensor: a ray along its frame's x, `range` long (m); what it hit at the last
/// substep (how far), and whether at any of the step's.
struct Proximity {
    inst: String,
    at: Frame,
    range: f32,
    /// inductive: metal workpieces only
    metal: bool,
    /// the last hit of the step (m), whether the last substep had one, whether any had
    hit: Option<f32>,
    now: bool,
    seen: bool,
}

/// The material flow of a run: Rapier's world, stepped in fixed steps of [`H`] since the run's
/// start up to each step's end.
pub(super) struct FlowSide {
    /// the model's values it reads each step (rumoca's selected_values), as it found it needs them
    asked: Vec<String>,
    /// those the model has not (a Conveyor's `back` of a library copied before it had one): not looked
    /// for each step, rumoca's `get` working out every value for each
    absent: std::collections::HashSet<String>,
    /// the rotary tables a workpiece can hold
    drives: Vec<Drive>,
    /// each part a workpiece went into: the deepest (m), when, in how many steps deeper than DEEP
    deep: std::collections::BTreeMap<String, (f32, f64, u64)>,
    world: PhysicsWorld,
    belts: Vec<Belt>,
    robots: Vec<Robot>,
    hooks: Belts,
    sources: Vec<Source>,
    sinks: Vec<Counter>,
    barriers: Vec<Counter>,
    stations: Vec<Station>,
    buffers: Vec<Buffer>,
    pools: Vec<Pool>,
    stoppers: Vec<Stopper>,
    movers: Vec<Mover>,
    fillers: Vec<Filler>,
    proximity: Vec<Proximity>,
    grippers: Vec<Gripper>,
    /// the workpieces set on each one (a cap on a bottle), joined to it
    joined: std::collections::HashMap<u32, Vec<(RigidBodyHandle, u32)>>,
    /// each workpiece's tag, what an RFID head wrote to it
    tags: std::collections::HashMap<u32, f64>,
    /// its sources' classes of workpieces; each workpiece's class (0: a cube) and what it holds (ml)
    classes: Vec<WorkpieceClass>,
    class_of: std::collections::HashMap<u32, u16>,
    contents: std::collections::HashMap<u32, f64>,
    /// the classes (from 1) of no Volume a filler filled one of: said at the end
    unmeasured: std::collections::BTreeSet<u16>,
    /// the parts' housings, portals, posts as the workpieces meet them: (part, what, its box)
    obstacles: Vec<(String, &'static str, ColliderHandle)>,
    /// the Cylinders' rod ends: the machine parts a barrier's beam sees (a guide, a wheel, a housing
    /// it passes by, not)
    rod_ends: std::collections::HashSet<ColliderHandle>,
    /// what its start says of the layout: a housing that reaches into a belt
    notes: Vec<String>,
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
    /// the workpieces set on others (a cap on its bottle): from then on one with it, not counted again
    set_on: u64,
    /// the run's id: its workpieces' record's
    run: u64,
    /// the record's first time once its oldest steps were let go (a long run's: 200 000 steps at most)
    record_from: Option<f64>,
    /// the workpieces' places in the record
    recorded: usize,
    /// the last workpiece's id, and each one's edge (m)
    next_id: u32,
    sizes: std::collections::HashMap<u32, f32>,
    /// each one's kind, 1 or 2 (its source's Share2)
    kinds: std::collections::HashMap<u32, u8>,
    /// the statistics (fabelica#29, MuS V8): from this time on (the run's start and its warm-up);
    /// each workpiece's release; the lead times (release to sink) of those a sink took since; how
    /// long since, and the workpieces in it over that time (their mean the work in progress)
    from: f64,
    released_at: std::collections::HashMap<u32, f64>,
    leads: Vec<f64>,
    span: f64,
    in_system: f64,
    /// the counts as the warm-up ended (let go, fallen off, set on others, each sink's taken and
    /// kind 2, each station's finished): the statistics' counts are those since; none yet, none
    base: Option<(u64, u64, u64, Vec<(u64, u64)>, Vec<u64>)>,
}

/// A workpiece at a time: its id, its middle (m), its rotation (a quaternion: w, x, y, z), its edge
/// (m, a cube's), its kind (1 or 2), its class (0: a cube; else its look's in `workpiece_looks`,
/// from 1), how full it is (0 to 1). What the 3D view draws (`mo_workpieces`).
pub type Workpiece = (u32, [f32; 3], [f32; 4], f32, u8, u16, f32);

/// The runs' classes of workpieces, by (owner, run), each owner's last run's: their looks for the 3D view.
static LOOKS: Mutex<Vec<(u64, u64, Vec<WorkpieceClass>)>> = Mutex::new(Vec::new());

/// Run `run`'s classes of workpieces (a workpiece's class n is the n-th, from 1); none of a run
/// without.
pub fn workpiece_looks(run: u64) -> Vec<WorkpieceClass> {
    LOOKS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.1 == run).map(|x| x.2.clone()).unwrap_or_default()
}

/// The runs' workpieces, by (owner, run), each owner's last run's (as RUN keeps their values: another
/// window's runs, a Tests tab's, let none go): at each of their steps' ends, the time and each workpiece.
#[allow(clippy::type_complexity)]
static RECORDS: Mutex<Vec<(u64, u64, Vec<(f64, Vec<Workpiece>)>)>> = Mutex::new(Vec::new());

/// A record for run `run` of `owner`, its run before's let go; its classes' looks so too.
fn keep_record(owner: u64, run: u64, classes: &[WorkpieceClass]) {
    let mut r = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    r.retain(|x| x.0 != owner && x.1 != run);
    r.push((owner, run, vec![]));
    let mut l = LOOKS.lock().unwrap_or_else(|e| e.into_inner());
    l.retain(|x| x.0 != owner && x.1 != run);
    if !classes.is_empty() {
        l.push((owner, run, classes.to_vec()));
    }
}

/// `owner` is gone (its thread ended): its record and looks let go, as run.rs lets go its RUN.
pub(super) fn forget(owner: u64) {
    RECORDS.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x.0 != owner);
    LOOKS.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x.0 != owner);
}

/// Run `run`'s workpieces at time `at` (its last step at or before it; none: the latest), for the
/// 3D view; none of a run without a material flow.
pub fn workpieces(run: u64, at: Option<f64>) -> Vec<Workpiece> {
    let r = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    let Some((_, _, rec)) = r.iter().find(|x| x.1 == run) else { return vec![] };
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
    /// `seed`: the random arrivals' (none: 1, each source its own stream of it); `warmup`: the time
    /// from the start its statistics leave out.
    /// `owner`: whose run it is (its record replaces that owner's run before's).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn start(parts: &[FlowPart], at: &dyn Fn(&str) -> Option<f64>, shapes: &[Shaped], n: Option<[f64; 3]>, t0: f64, run: u64, owner: u64, seed: Option<u64>, warmup: f64) -> Result<Option<FlowSide>, String> {
        if !parts.iter().any(|p| p.kind == FlowKind::Source) {
            return Ok(None);
        }
        let mm = |inst: &str, n: &str, or: f64| -> f64 {
            shaped(shapes, inst).and_then(|x| x.values.iter().find(|v| v.0 == n)).and_then(|v| v.1.as_f64()).unwrap_or(or)
        };
        let down = n.map(|n| Vector::new(n[0] as f32, n[1] as f32, n[2] as f32).normalize_or_zero()).filter(|d| *d != Vector::ZERO).unwrap_or(Vector::NEG_Z);
        let mut world = PhysicsWorld::default();
        world.gravity = down * 9.81;
        world.integration_parameters.dt = H as f32;
        let (collision_send, collisions) = std::sync::mpsc::channel();
        let (force_send, _) = std::sync::mpsc::channel();
        let (tear_send, _) = std::sync::mpsc::channel();
        let events = ChannelEventCollector::new(collision_send, force_send, tear_send);
        let mut side = FlowSide { asked: vec![], absent: Default::default(), deep: Default::default(), drives: vec![], record_from: None, recorded: 0, world, belts: vec![], robots: vec![], hooks: Belts { speed: Default::default() }, sources: vec![], sinks: vec![], barriers: vec![], stations: vec![], buffers: vec![], pools: vec![], stoppers: vec![], movers: vec![], fillers: vec![], proximity: vec![], grippers: vec![], joined: Default::default(), tags: Default::default(), classes: vec![], class_of: Default::default(), contents: Default::default(), unmeasured: Default::default(), obstacles: vec![], rod_ends: Default::default(), notes: vec![], events, collisions, n: 0, t0, workpieces: 0, down, floor: f32::MIN, lost: 0, set_on: 0, run, next_id: 0, sizes: Default::default(), kinds: Default::default(), from: t0 + warmup.max(0.0), released_at: Default::default(), leads: vec![], span: 0.0, in_system: 0.0, base: None };
        // (a Distribution's literal, as the run has its looks' values)
        let distribution = |inst: &str, n: &str| match shaped(shapes, inst).and_then(|x| x.values.iter().find(|v| v.0 == n)).and_then(|v| v.1.as_str()) {
            Some("Exponential") => 1,
            Some("Uniform") => 2,
            _ => 0,
        };
        // (a third of the narrowest workpiece's width (mm), a gap none of them goes into: a Fixture's Detail
        // not given, a star wheel's)
        let narrowest = parts.iter().filter(|q| q.kind == FlowKind::Source).map(|q| match &q.workpiece {
            Some(Ok(c)) => c.size[0].min(c.size[1]) as f64 * 1000.0,
            _ => mm(&q.inst, "Size", 50.0),
        }).fold(f64::INFINITY, f64::min);
        let gap = if narrowest.is_finite() { narrowest / 3.0 } else { 0.0 };
        // (a part drawn by its look, Resources/Handling/<name>.scad, with its values: its shapes to the physics
        // without what is only seen (Physics = true), its gaps narrower than `gap` closed, as a Fixture's Detail)
        let drawn = |name: &str, inst: &str| -> Result<Vec<(Pose, SharedShape)>, String> {
            let file = format!("Resources/Handling/{name}.scad");
            let text = super::FABELICA_RESOURCES.iter().find(|r| r.0 == file).map_or("", |r| r.1);
            let defines: Vec<String> = shaped(shapes, inst).into_iter().flat_map(|x| x.values.iter()).map(|(n, v)| format!("{n}={v}")).chain(["Physics=true".into()]).collect();
            let (node, _) = super::scad::evaluate_source(std::path::Path::new(&file), text, &defines).map_err(|e| format!("{inst}: {e}"))?;
            super::scad::deep(move || super::shape::pieces(&super::shape::closed(&node, gap), 0.001)).map(|x| x.0).map_err(|e| format!("{inst}: {e}"))
        };
        for p in parts {
            let f = Frame::of(at, &p.inst)?;
            side.floor = side.floor.max(f.at.dot(down) + 1.0);
            let inst = p.inst.clone();
            match p.kind {
                FlowKind::Conveyor => {
                    // (its belt: Length along x from frame_a, Width across, its top Height above it)
                    let (l, w, h) = (mm(&inst, "Length", 1000.0) as f32 / 1000.0, mm(&inst, "Width", 100.0) as f32 / 1000.0, mm(&inst, "Height", 300.0) as f32 / 1000.0);
                    let t = 0.01;
                    let slab = ColliderBuilder::cuboid(l / 2.0, w / 2.0, t / 2.0).translation(f.point(l / 2.0, 0.0, h - t / 2.0)).rotation(f.rotation());
                    let mut colliders = vec![side.world.insert_collider(slab.friction(0.8).active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS).build(), None)];
                    // (its ends round, as the belt runs round its rollers: a cylinder across it at each, the belt's
                    // outer radius there, its top the belt's; a workpiece comes onto it up a curve, not against
                    // a step, and goes off it down one)
                    let r = (mm(&inst, "RollerRadius", 20.0) + mm(&inst, "BeltClearance", 0.0) + mm(&inst, "BeltThickness", 1.0)) as f32 / 1000.0;
                    if r > 0.0 {
                        for x in [0.0, l] {
                            let end = ColliderBuilder::cylinder(w / 2.0, r).translation(f.point(x, 0.0, h - r)).rotation(f.rotation());
                            colliders.push(side.world.insert_collider(end.friction(0.8).active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS).build(), None));
                        }
                    }
                    side.belts.push(Belt { inst, colliders, along: f.x, speed: mm(&p.inst, "Speed", 100.0) / 1000.0 });
                }
                FlowKind::MobileRobot => {
                    // (its body a box under its belt, what a workpiece falling off meets; its belt a slab on
                    // top, the belt's surface moving as it runs; both on platform.frame_a, moving with it)
                    let (l, w, h) = (mm(&inst, "DeckLength", 400.0) as f32 / 1000.0, mm(&inst, "DeckWidth", 300.0) as f32 / 1000.0, mm(&inst, "DeckHeight", 400.0) as f32 / 1000.0);
                    let t = 0.01;
                    let below = (h - t - 0.03).max(0.01);
                    let chassis = vec![(Pose::from_translation(Vector::new(0.0, 0.0, 0.03 + below / 2.0)), SharedShape::cuboid(l / 2.0, w / 2.0, below / 2.0))];
                    let c = side.mover(at, &inst, "platform.frame_a", chassis, 0.5, false)?;
                    let body = side.world.colliders.get(c).and_then(|x| x.parent()).ok_or_else(|| format!("{inst}: its body not made"))?;
                    let slab = ColliderBuilder::cuboid(l / 2.0, w / 2.0, t / 2.0).translation(Vector::new(0.0, 0.0, h - t / 2.0)).friction(0.8).active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
                    let deck = side.world.colliders.insert_with_parent(slab.build(), body, &mut side.world.bodies);
                    side.robots.push(Robot { inst, body, deck, speed: mm(&p.inst, "BeltSpeed", 150.0) / 1000.0, size: [l, w, h] });
                }
                FlowKind::Source => {
                    // (its class's size and mass, or a cube's of its own Size and Mass)
                    let class = match &p.workpiece {
                        Some(Err(e)) => return Err(format!("{inst}: {e}")),
                        Some(Ok(c)) => match side.classes.iter().position(|x| x.name == c.name) {
                            Some(k) => k as u16 + 1,
                            None => {
                                side.classes.push(c.clone());
                                side.classes.len() as u16
                            }
                        },
                        None => 0,
                    };
                    let (size, height, mass) = match class {
                        0 => ((mm(&inst, "Size", 50.0) / 1000.0) as f32, (mm(&inst, "Size", 50.0) / 1000.0) as f32, mm(&inst, "Mass", 0.2) as f32),
                        k => {
                            let c = &side.classes[k as usize - 1];
                            (c.size[0].max(c.size[1]), c.size[2], c.mass)
                        }
                    };
                    // (a body of no mass is one Rapier does not move: it would stay at the source, which lets none more go)
                    if !(size > 0.0 && mass > 0.0) {
                        return Err(format!("{inst}: its workpieces' size and mass are to be above 0 (Size and Mass, or its Workpiece class's Mass)"));
                    }
                    // (Release false before the start, as Modelica's edge() and a PLC's R_TRIG have it:
                    // one true at the start, a pulse's from 0, lets one go)
                    let kind = distribution(&p.inst, "Arrivals");
                    // (a Period shorter than a step of Rapier's as one: one at most lets go a step, and a
                    // Period of 1e-12 would turn the step's loop of arrivals that many times)
                    let period = mm(&p.inst, "Period", 2.0);
                    let period = if period > 0.0 { period.max(H) } else { period };
                    // (its own streams of the run's seed: its arrivals', its kinds')
                    let mut src = Source { inst, at: f, size, height, class, mass, period, released: false, due: 0, next: t0, kind, spread: mm(&p.inst, "Spread", 0.5), rng: stream(seed, &p.inst), share2: mm(&p.inst, "Share2", 0.0).clamp(0.0, 1.0), kinds: stream(seed, &format!("{}.kind", p.inst)), count: 0, blocked: 0.0 };
                    // (at random: its first after an interval of its own; fixed: one at the start)
                    if kind != 0 {
                        src.next = t0 + src.interval();
                    }
                    side.sources.push(src);
                }
                FlowKind::Sink => {
                    // (its box: Length along x, Width across, Height up, frame_a at its bottom's middle)
                    let (l, w, h) = (mm(&inst, "Length", 300.0) as f32 / 1000.0, mm(&inst, "Width", 300.0) as f32 / 1000.0, mm(&inst, "Height", 200.0) as f32 / 1000.0);
                    let collider = side.world.insert_collider(ColliderBuilder::cuboid(l / 2.0, w / 2.0, h / 2.0).translation(f.point(0.0, 0.0, h / 2.0)).rotation(f.rotation()).sensor(true).active_events(ActiveEvents::COLLISION_EVENTS).build(), None);
                    side.sinks.push(Counter { inst, what: FlowKind::Sink, collider, count: 0, inside: vec![], last_id: 0, kind2: 0, seen: false, occupied: 0.0, write: false, attribute: None });
                }
                FlowKind::Barrier => {
                    // (its beam: along y, Width long, thin, at frame_a)
                    let w = mm(&inst, "Width", 200.0) as f32 / 1000.0;
                    // (it sees a held workpiece too, kinematic at a station, and a Cylinder's plate:
                    // Rapier leaves a kinematic body and a fixed sensor out unless asked)
                    let collider = side.world.insert_collider(ColliderBuilder::cuboid(0.0025, w / 2.0, 0.0025).translation(f.at).rotation(f.rotation()).sensor(true).active_events(ActiveEvents::COLLISION_EVENTS).active_collision_types(ActiveCollisionTypes::default() | ActiveCollisionTypes::KINEMATIC_FIXED).build(), None);
                    // (its emitter's and receiver's posts, 20 mm square, at the beam's ends, as its look)
                    let s = 0.02;
                    for y in [-w / 2.0 - s, w / 2.0] {
                        side.obstacle(&inst, "post", &f, [-s / 2.0, y, -s], [s / 2.0, y + s, s]);
                    }
                    side.barriers.push(Counter { inst, what: FlowKind::Barrier, collider, count: 0, inside: vec![], last_id: 0, kind2: 0, seen: false, occupied: 0.0, write: false, attribute: p.attribute.clone() });
                }
                FlowKind::Camera | FlowKind::Rfid => {
                    // (a camera's field: Length along x, Width across, Height up from frame_a; an RFID
                    // head's: Range along x from its face, Range across and up; sensors that see a held
                    // workpiece too, as a barrier does)
                    let (lo, hi) = if p.kind == FlowKind::Camera {
                        let (l, w, h) = (mm(&inst, "Length", 80.0) as f32 / 1000.0, mm(&inst, "Width", 80.0) as f32 / 1000.0, mm(&inst, "Height", 200.0) as f32 / 1000.0);
                        ([-l / 2.0, -w / 2.0, 0.0], [l / 2.0, w / 2.0, h])
                    } else {
                        let r = mm(&inst, "Range", 40.0) as f32 / 1000.0;
                        ([0.0, -r / 2.0, -r / 2.0], [r, r / 2.0, r / 2.0])
                    };
                    let (half, mid) = (Vector::new(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2.0, f.point((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0));
                    let collider = side.world.insert_collider(ColliderBuilder::cuboid(half.x.max(1e-4), half.y.max(1e-4), half.z.max(1e-4)).translation(mid).rotation(f.rotation()).sensor(true).active_events(ActiveEvents::COLLISION_EVENTS).active_collision_types(ActiveCollisionTypes::default() | ActiveCollisionTypes::KINEMATIC_FIXED).build(), None);
                    side.barriers.push(Counter { inst, what: p.kind, collider, count: 0, inside: vec![], last_id: 0, kind2: 0, seen: false, occupied: 0.0, write: false, attribute: None });
                }
                FlowKind::Fixture => {
                    // (its mesh as a triangle mesh, oriented, its edges' contacts smoothed; one that will not
                    // build so (its topology): as it is)
                    let file = match &p.mesh {
                        Some(Ok(t)) => t,
                        Some(Err(e)) => return Err(format!("{inst}: its File, {e}")),
                        None => return Err(format!("{inst}: its File is to name an STL or OpenSCAD file (modelica://Package/…, file:///…)")),
                    };
                    if let Some(Err(e)) = &p.friction {
                        side.notes.push(format!("material flow: {inst}'s Friction {e} is no number it can read: 0.3 taken; write a number"));
                    }
                    let friction = p.friction.clone().and_then(Result::ok).unwrap_or(0.3).max(0.0);
                    // (an OpenSCAD file's shapes as they are: native, exact; its Collision not theirs)
                    let tris = match file {
                        FixtureFile::Shapes(pieces, say) => {
                            side.notes.push(format!("material flow: {inst}: {say}"));
                            side.mover(at, &inst, "frame_a", pieces.clone(), friction, false)?;
                            continue;
                        }
                        FixtureFile::Triangles(t) => t,
                    };
                    if let Some(cut) = p.pieces {
                        let (pieces, made) = super::convex::pieces(tris, cut);
                        if pieces.is_empty() {
                            return Err(format!("{inst}: its File has no part of any area, all its triangles' corners on lines"));
                        }
                        let more = [(made.open, "not closed as their hulls"), (made.none, "triangles of no area left out")].iter().filter(|x| x.0 > 0).map(|(n, w)| format!(", {n} {w}")).collect::<String>();
                        side.notes.push(if cut {
                            format!("material flow: {inst}: its {} triangles as {} convex pieces ({} parts convex, {} cut into prisms{more})", tris.len(), pieces.len(), made.convex, made.cut)
                        } else {
                            format!("material flow: {inst}: its {} triangles as {} convex hulls{more}", tris.len(), pieces.len())
                        });
                        side.mover(at, &inst, "frame_a", pieces, friction, false)?;
                        continue;
                    }
                    let vertices: Vec<Vector> = tris.iter().flatten().copied().collect();
                    // (one-sided, its contacts on the faces' fronts only (a thin plate's top and bottom both
                    // reach a workpiece); a body, its volume the same from wherever it is taken (a CAD export's
                    // seams and small holes but a little different), turned outward where its volume is
                    // negative. A surface, a sheet, no body: no inside to tell, its volume another from each
                    // point; its faces as they are wound, not turned by where its origin happens to be. Two-
                    // sided contacts were tried: a CAD export's thin rails then tip bottles over)
                    let (closed, volume) = body(tris);
                    let indices: Vec<[u32; 3]> = (0..tris.len() as u32).map(|k| if closed && volume < 0.0 { [3 * k, 3 * k + 2, 3 * k + 1] } else { [3 * k, 3 * k + 1, 3 * k + 2] }).collect();
                    let flags = TriMeshFlags::ORIENTED | TriMeshFlags::FIX_INTERNAL_EDGES | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES | TriMeshFlags::DELETE_DUPLICATE_TRIANGLES;
                    let shape = SharedShape::trimesh_with_flags(vertices.clone(), indices.clone(), flags).or_else(|_| SharedShape::trimesh(vertices, indices)).map_err(|e| format!("{inst}: its File's mesh: {e:?}"))?;
                    side.mover(at, &inst, "frame_a", vec![(Pose::IDENTITY, shape)], friction, false)?;
                }
                FlowKind::Gripper => {
                    // (its open jaws' half span, and a little: what it takes across)
                    let reach = ((mm(&p.inst, "Gap", 20.0) / 2.0 + mm(&p.inst, "Stroke", 10.0)) / 1000.0) as f32 + 0.005;
                    side.grippers.push(Gripper { inst, last: f.pose(), close: false, reach, holding: None });
                }
                FlowKind::Proximity => {
                    let principle = shaped(shapes, &p.inst).and_then(|x| x.values.iter().find(|v| v.0 == "Principle")).and_then(|v| v.1.as_str().map(str::to_string));
                    side.proximity.push(Proximity { inst, at: f, range: mm(&p.inst, "Range", 100.0).max(0.0) as f32 / 1000.0, metal: principle.as_deref() == Some("Inductive"), hit: None, now: false, seen: false });
                }
                FlowKind::Station => {
                    let (kind, mean, mtbf) = (distribution(&p.inst, "Times"), mm(&p.inst, "ProcessTime", 1.0).max(0.0), mm(&p.inst, "MTBF", 0.0).max(0.0));
                    let mut rng = stream(seed, &p.inst);
                    let to_failure = if mtbf > 0.0 { draw(&mut rng, 1, mtbf, 0.0) } else { f64::INFINITY };
                    // (its portal as its look: two posts beside the place, 20 mm square, from 60 mm below
                    // the belt's top to 80 above its tool, a crossbar over them, its tool Clearance above
                    // the belt: a workpiece taller hits it)
                    let (l, w, s, c) = (mm(&p.inst, "Length", 120.0) as f32 / 1000.0, mm(&p.inst, "Width", 200.0) as f32 / 1000.0, 0.02, mm(&p.inst, "Clearance", 200.0) as f32 / 1000.0);
                    let h = c + 0.08;
                    for y in [-w / 2.0 - s, w / 2.0] {
                        side.obstacle(&inst, "portal", &f, [-s / 2.0, y, -0.06], [s / 2.0, y + s, h]);
                    }
                    side.obstacle(&inst, "portal", &f, [-s / 2.0, -w / 2.0 - s, h], [s / 2.0, w / 2.0 + s, h + s]);
                    side.obstacle(&inst, "tool", &f, [-l / 2.0, -w / 4.0, c], [l / 2.0, w / 4.0, h]);
                    side.stations.push(Station { inst, across: mm(&p.inst, "Width", 200.0) as f32 / 2000.0, kind, mean, spread: mm(&p.inst, "Spread", 0.2), rng, mtbf, mttr: mm(&p.inst, "MTTR", 30.0).max(0.0), setup_time: mm(&p.inst, "SetupTime", 0.0).max(0.0), set_for: 1, setup_left: 0.0, pool: mm(&p.inst, "WorkerPool", 0.0).max(0.0).round() as u32, has_worker: false, at: f, holding: None, left: 0.0, leaving: None, taken: Default::default(), count: 0, down_until: None, to_failure, busy_seen: false, down_seen: false, setup_seen: false, busy: 0.0, setup: 0.0, waiting: 0.0, blocked: 0.0, starved: 0.0, down: 0.0 });
                }
                FlowKind::Stopper => {
                    side.stoppers.push(Stopper { inst, across: mm(&p.inst, "Width", 200.0) as f32 / 2000.0, at: f, stop: false, holding: None, taken: Default::default(), held_seen: false });
                }
                FlowKind::Workers => {
                    let (number, count) = (mm(&p.inst, "Pool", 1.0).max(0.0).round() as u32, mm(&p.inst, "Count", 1.0).max(0.0).round() as usize);
                    // (two Workers of one Pool: one pool of both's workers, said)
                    match side.pools.iter_mut().find(|q| q.number == number) {
                        Some(q) => {
                            q.count += count;
                            side.notes.push(format!("material flow: {inst} and {} are both Pool {number}: one pool of {} workers", q.inst, q.count));
                            q.also.push(inst);
                        }
                        None => side.pools.push(Pool { inst, also: vec![], number, count, busy: 0, queue: Default::default(), busy_time: 0.0 }),
                    }
                }
                FlowKind::Buffer => {
                    let capacity = mm(&p.inst, "Capacity", 0.0).max(0.0).round() as usize;
                    side.buffers.push(Buffer { inst, at: f, length: mm(&p.inst, "Length", 1000.0).max(0.0) as f32 / 1000.0, across: mm(&p.inst, "Width", 200.0) as f32 / 2000.0, capacity, holding: None, taken: Default::default(), on: vec![], count: 0, left: Default::default(), full_seen: false, passed: 0, level_time: 0.0, max_level: 0, full: 0.0, dwell: vec![] });
                }
                FlowKind::Filler => {
                    // (its column beside the belt, its arm over the place, its filling head 160 mm up, as its look)
                    let (w, s, h) = (mm(&p.inst, "Width", 200.0) as f32 / 1000.0, 0.03, 0.26);
                    side.obstacle(&inst, "column", &f, [-s / 2.0, w / 2.0, -0.06], [s / 2.0, w / 2.0 + s, h]);
                    side.obstacle(&inst, "arm", &f, [-s / 2.0, -0.02, h - s], [s / 2.0, w / 2.0 + s, h]);
                    side.obstacle(&inst, "filling head", &f, [-0.02, -0.02, 0.16], [0.02, 0.02, h - s]);
                    side.fillers.push(Filler { inst, at: f, across: w / 2.0, hold: mm(&p.inst, "Hold", 1.0) > 0.5, holding: None, taken: Default::default(), fill: 0.0, release: false, count: 0, spilled: 0.0, held_seen: false, from: (0, 0.0) });
                }
                FlowKind::Pusher => {
                    // (its rod's end, frame_b; its plate square, Plate (the rod's diameter without one),
                    // 10 mm thick, beyond the end along its axis)
                    let edge = mm(&p.inst, "Plate", 0.0).max(mm(&p.inst, "RodDiameter", 12.0)) as f32 / 1000.0;
                    // (its housing as its look: along x from frame_a, Housing long, Bore + 14 mm square)
                    let (stroke, bore) = (mm(&p.inst, "Stroke", 100.0), mm(&p.inst, "Bore", 32.0));
                    let (len, w) = (mm(&p.inst, "Housing", stroke + 0.5 * bore + 44.0) as f32 / 1000.0, (bore + 14.0) as f32 / 1000.0);
                    // (on frame_a, moved with it: a cylinder on an arm, on a carriage)
                    let c = side.mover(at, &inst, "frame_a", vec![piece([0.0, -w / 2.0, -w / 2.0], [len, w / 2.0, w / 2.0])], 0.5, true)?;
                    side.obstacles.push((inst.clone(), "housing", c));
                    let rod = side.mover(at, &inst, "frame_b", vec![piece([0.0, -edge / 2.0, -edge / 2.0], [0.01, edge / 2.0, edge / 2.0])], 0.3, true)?;
                    side.rod_ends.insert(rod);
                }
                FlowKind::RotaryTable => {
                    // (its plate, Diameter, 20 mm thick below frame_b, its top: the workpieces ride on it;
                    // smooth, as steel: what holds them is a nest, a StarWheel's pocket, and a belt that
                    // reaches over its rim pulls them off)
                    let r = mm(&p.inst, "Diameter", 300.0) as f32 / 2000.0;
                    side.mover(at, &inst, "frame_b", vec![(Pose::from_parts(Vector::new(0.0, 0.0, -0.01), Rotation::from_rotation_x(std::f32::consts::FRAC_PI_2)), SharedShape::cylinder(0.01, r))], 0.1, false)?;
                    side.drives.push(Drive { inst: inst.clone(), start: None, carried: None, blocked: false, first: None, times: 0, deepest: 0.0 });
                }
                FlowKind::LinearAxis => {
                    // (its rail as its look: Stroke and a carriage long, 80 mm wide, up to 20 mm below the
                    // carriage's top; the carriage 80 mm square, 20 high, its top's middle frame_b)
                    let (s, h) = (mm(&p.inst, "Stroke", 500.0) as f32 / 1000.0, mm(&p.inst, "Height", 60.0) as f32 / 1000.0);
                    // (the rail on frame_a, moved with it: an axis on another's carriage, a hoist on an arm)
                    let c = side.mover(at, &inst, "frame_a", vec![piece([0.0, -0.04, 0.0], [s + 0.08, 0.04, (h - 0.025).max(0.005)])], 0.5, false)?;
                    side.obstacles.push((inst.clone(), "rail", c));
                    side.mover(at, &inst, "frame_b", vec![piece([-0.04, -0.036, -0.02], [0.04, 0.036, 0.0])], 0.5, false)?;
                }
                FlowKind::Swivel => {
                    // (its column and drive as its look; its arm, 50 mm wide, 20 thick, Reach long, on
                    // arm.frame_a, turning with it)
                    let (reach, h) = (mm(&p.inst, "Reach", 200.0) as f32 / 1000.0, mm(&p.inst, "Height", 400.0) as f32 / 1000.0);
                    let c = side.mover(at, &inst, "frame_a", vec![piece([-0.03, -0.03, 0.0], [0.03, 0.03, (h - 0.07).max(0.005)]), piece([-0.05, -0.04, (h - 0.07).max(0.0)], [0.05, 0.04, (h - 0.01).max(0.005)])], 0.5, false)?;
                    side.obstacles.push((inst.clone(), "column", c));
                    side.mover(at, &inst, "arm.frame_a", vec![piece([-0.025, -0.025, 0.0], [reach + 0.02, 0.025, 0.02])], 0.5, false)?;
                }
                FlowKind::StarWheel => {
                    // (its sheets and pockets as its look draws them; not its holes, its bore, its mark)
                    side.mover(at, &inst, "frame_a", drawn("StarWheel", &inst)?, 0.3, false)?;
                }
                FlowKind::LeadIn => {
                    // (its nose as its look draws it; smooth, as printed plastic: a workpiece slides round it)
                    side.mover(at, &inst, "frame_a", drawn("LeadIn", &inst)?, 0.2, false)?;
                }
                FlowKind::Channel | FlowKind::GuideRing => {
                    // (its rails and their caps, its ring, as its look draws them; not its brackets, its pillars)
                    let name = if p.kind == FlowKind::Channel { "Channel" } else { "GuideRing" };
                    side.mover(at, &inst, "frame_a", drawn(name, &inst)?, 0.2, false)?;
                }
                FlowKind::Plate => {
                    if let Some(Err(e)) = &p.friction {
                        side.notes.push(format!("material flow: {inst}'s Friction {e} is no number it can read: 0.15 taken; write a number"));
                    }
                    let friction = p.friction.clone().and_then(Result::ok).unwrap_or(0.15).max(0.0);
                    side.mover(at, &inst, "frame_a", drawn("Plate", &inst)?, friction, false)?;
                }
                FlowKind::Guide => {
                    // (straight: Length along x from frame_a, Thickness across its middle; curved: Angle
                    // about frame_a's z from its x, its inner side at Radius, in pieces of 5 degrees at most;
                    // from Bottom to Top above frame_a)
                    let g = |n: &str, or: f64| mm(&p.inst, n, or) as f32 / 1000.0;
                    let (radius, th, lo, hi) = (g("Radius", 0.0), g("Thickness", 8.0).max(0.001), g("Bottom", 20.0), g("Top", 60.0));
                    let hi = hi.max(lo + 0.001);
                    let pieces = if radius > 0.0 {
                        let angle = (mm(&p.inst, "Angle", 90.0) as f32).to_radians();
                        let k = (angle.abs() / 5f32.to_radians()).ceil().max(1.0) as usize;
                        (0..k).filter_map(|i| sector((angle * i as f32 / k as f32, radius, radius + th), (angle * (i + 1) as f32 / k as f32, radius, radius + th), lo, hi)).collect()
                    } else {
                        vec![piece([0.0, -th / 2.0, lo], [g("Length", 300.0).max(0.001), th / 2.0, hi])]
                    };
                    side.mover(at, &inst, "frame_a", pieces, 0.2, false)?;
                }
            }
        }
        keep_record(owner, run, &side.classes);
        // (a housing, a portal, a post that reaches into a belt: said; the workpieces meet it there)
        for (inst, what, c) in &side.obstacles {
            for b in &side.belts {
                for bc in &b.colliders {
                    let (Some(x), Some(y)) = (side.world.colliders.get(*c), side.world.colliders.get(*bc)) else { continue };
                    if rapier3d::parry::query::intersection_test(x.position(), x.shape(), y.position(), y.shape()).is_ok_and(|r| r.intersecting) {
                        let note = format!("material flow: {inst}'s {what} reaches into {}: move it out of the belt (its frame, in the 3D view)", b.inst);
                        if !side.notes.contains(&note) {
                            side.notes.push(note);
                        }
                    }
                }
            }
        }
        // (a station that needs a worker of a pool there is none of: said, and it works without)
        for st in side.stations.iter_mut().filter(|st| st.pool > 0) {
            if !side.pools.iter().any(|p| p.number == st.pool) {
                side.notes.push(format!("material flow: {}'s WorkerPool {} names no Workers (their Pool): it works without a worker", st.inst, st.pool));
                st.pool = 0;
            }
        }
        Ok(Some(side))
    }

    /// Workpiece `id`'s height (m): its class's, a cube's edge.
    fn height(&self, id: u32) -> f32 {
        match self.class_of.get(&id) {
            Some(k) if *k > 0 => self.classes[*k as usize - 1].size[2],
            _ => self.sizes.get(&id).copied().unwrap_or(0.05),
        }
    }

    /// Workpiece `uid` (body `upper`) let go by a gripper: on another one's top, its middle within a
    /// quarter of that one's width of its axis and its bottom within 10 mm below to 30 mm above its
    /// top, it joins it, set straight on it (a cap on a bottle): a fixed joint, the two ride as one.
    fn join(&mut self, upper: RigidBodyHandle, uid: u32) {
        let Some(a) = self.world.bodies.get(upper) else { return };
        let (pa, ha) = (a.translation(), self.height(uid));
        // (of those it may be set on, the one whose top is nearest its bottom: a second cap on a capped
        // bottle on the first cap, not into it; not one of its own assembly, set on it: thin ones, under
        // 10 mm both, would close a loop that `parts` never leaves)
        let own = parts(&self.joined, uid);
        let found = self.world.bodies.iter().filter_map(|(h, b)| {
            let id = b.user_data as u32;
            let u = *b.rotation() * Vector::Z;
            let d = pa - b.translation();
            let along = d.dot(u);
            let gap = along - (self.height(id) + ha) / 2.0;
            (id != 0 && h != upper && !own.contains(&id) && (d - u * along).length() < 0.25 * self.sizes.get(&id).copied().unwrap_or(0.05) && gap > -0.01 && gap < 0.03).then_some((gap.abs(), h, id, *b.position(), b.linvel()))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, h, id, at, v)| (h, id, at, v));
        let Some((lower, lid, at, v)) = found else { return };
        let off = (self.height(lid) + ha) / 2.0;
        if let Some(a) = self.world.bodies.get_mut(upper) {
            a.set_position(at * Pose::from_translation(Vector::new(0.0, 0.0, off)), true);
            a.set_linvel(v, true);
            a.set_angvel(Vector::ZERO, true);
        }
        self.world.impulse_joints.insert(lower, upper, FixedJointBuilder::new().local_anchor1(Vector::new(0.0, 0.0, off)).contacts_enabled(false), true);
        self.joined.entry(lid).or_default().push((upper, uid));
        self.workpieces = self.workpieces.saturating_sub(1);
        self.set_on += 1;
        // (a tag written to it before, now the assembly's, where the lowest has none: read by the lowest)
        if let Some(v) = self.tags.remove(&uid) {
            self.tags.entry(root(&self.joined, lid)).or_insert(v);
        }
    }

    /// A machine's moving part: a kinematic body on part `inst`'s frame `frame` where the run starts
    /// (`at`), its shape `pieces` in that frame's axes; the model moves it (`step`).
    #[allow(clippy::too_many_arguments)]
    fn mover(&mut self, at: &dyn Fn(&str) -> Option<f64>, inst: &str, frame: &'static str, pieces: Vec<(Pose, SharedShape)>, friction: f32, cylinder: bool) -> Result<ColliderHandle, String> {
        if pieces.is_empty() {
            // (none comes of the parameters, a flat hull is one: parry's compound of none would panic)
            return Err(format!("{inst}: no shape to its parameters"));
        }
        let pose = Frame::named(at, inst, frame)?.pose();
        // (fixed while it stands, its contacts as stiff as a wall's: Rapier holds a body against a fixed one
        // twice as firmly as against a kinematic one, a queue pressed on a rail or a lead-in that stands 0.4
        // mm into it, not 1.5; kinematic from its first move on (step))
        let body = self.world.bodies.insert(RigidBodyBuilder::fixed().pose(pose).user_data(0).build());
        let shape = match pieces.as_slice() {
            [(at, one)] => ColliderBuilder::new(one.clone()).position(*at),
            _ => ColliderBuilder::compound(pieces),
        };
        let c = self.world.colliders.insert_with_parent(shape.friction(friction).build(), body, &mut self.world.bodies);
        self.movers.push(Mover { inst: inst.to_string(), frame, cylinder, body, last: pose });
        Ok(c)
    }

    /// A part's fixed box, `lo` to `hi` in its frame's axes (m): what a workpiece meets of it.
    fn obstacle(&mut self, inst: &str, what: &'static str, f: &Frame, lo: [f32; 3], hi: [f32; 3]) {
        let half = Vector::new(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2.0;
        let mid = f.point((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0);
        let c = self.world.insert_collider(ColliderBuilder::cuboid(half.x, half.y, half.z).translation(mid).rotation(f.rotation()).friction(0.5).build(), None);
        self.obstacles.push((inst.to_string(), what, c));
    }

    /// Whether a source's place is free: no workpiece within a cube's edge across of where its
    /// next one's would be.
    fn free(world: &PhysicsWorld, src: &Source) -> bool {
        let at = src.at.point(0.0, 0.0, src.height / 2.0 + 0.001);
        // (one in its column below it too, a workpiece across: frame_a some way above the belt, the
        // last one lying where it fell; one above it, within its height)
        let up = src.at.z;
        !world.bodies.iter().any(|(_, b)| {
            let d = b.translation() - at;
            let along = d.dot(up);
            b.user_data != 0 && (d - up * along).length() < src.size && along < src.height && along > -4.0 * src.height
        })
    }

    /// A source lets a cube go: its bottom at its frame_a, resting. Never asleep: Rapier puts a body
    /// slower than 0.1 m/s to sleep after 0.5 s and skips its contacts, so a cube on a slow belt
    /// would stop, and one on a stopped belt stay when it runs again.
    /// A workpiece of a class: a box of its size, or a cylinder standing (Rapier's along its y,
    /// turned up its z).
    fn release(world: &mut PhysicsWorld, src: &Source, classes: &[WorkpieceClass], id: u32) {
        let body = RigidBodyBuilder::dynamic().can_sleep(false).user_data(id as u128).translation(src.at.point(0.0, 0.0, src.height / 2.0 + 0.001)).rotation(src.at.rotation()).build();
        let (shape, size, edge) = match src.class {
            0 => (0, [src.size; 3], 0.001),
            k => (classes[k as usize - 1].shape, classes[k as usize - 1].size, classes[k as usize - 1].edge),
        };
        // (its edges rounded by its class's EdgeRadius, a cube's by 1 mm: a bottle's heel rides over
        // the seam where a plate meets a belt level with it, as a real one does, not caught by its edge
        // as a sharp one sinking a fraction of a millimetre into what it stands on is; within the
        // shape's size, never more than 0.4 of its smallest)
        let b = size.iter().fold(edge, |b, x| b.min(0.4 * x));
        let collider = match shape {
            1 => {
                let volume = std::f32::consts::PI * size[0] * size[0] / 4.0 * size[2];
                ColliderBuilder::round_cylinder(size[2] / 2.0 - b, size[0] / 2.0 - b, b).rotation(Vector::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0)).density(src.mass / volume.max(1e-12))
            }
            _ => ColliderBuilder::round_cuboid(size[0] / 2.0 - b, size[1] / 2.0 - b, size[2] / 2.0 - b, b).density(src.mass / (size[0] * size[1] * size[2]).max(1e-12)),
        };
        // (its friction on what it meets the lower of the two, as the slipperier surface has it: a bottle's
        // 0.3 on a belt's 0.8 slides as on its own, and does not tip, r/h, where the belt takes it)
        let friction = match src.class {
            0 => 0.8,
            k => classes[k as usize - 1].friction,
        };
        world.insert(body, collider.friction(friction).friction_combine_rule(CoefficientCombineRule::Min).active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS).build());
    }
}

impl FlowSide {
    /// The stations at substep `t`: one without a workpiece takes the first whose middle reaches
    /// its place (made kinematic where it is: those behind it wait on the belt); one that holds one
    /// processes it, unless it is down, and lets it go when its time is up (free again: the next
    /// comes once that one has moved on). Blocked while the one it let go does not move away (held
    /// up by those ahead), until it is an edge past its place. A failure comes after an operating
    /// time drawn with the mean MTBF, its repair takes one drawn with the mean MTTR.
    fn stations_step(&mut self, t: f64) {
        // (a cap set on a bottle: not taken, its bottle is)
        let set_on: std::collections::HashSet<u32> = self.joined.values().flatten().map(|x| x.1).collect();
        // (free workers to the stations that asked first)
        // ponytail: no walking times, a worker is there at once; a time per way between stations if asked
        for pool in &mut self.pools {
            while pool.busy < pool.count {
                let Some(k) = pool.queue.pop_front() else { break };
                self.stations[k].has_worker = true;
                pool.busy += 1;
            }
        }
        for (k, st) in self.stations.iter_mut().enumerate() {
            Self::forget(&self.world, &self.sizes, &mut st.taken, &st.at, st.across);
            // (the one it held taken away with its assembly, a part of it in a sink: none held, none
            // finished; its worker free, its place in the queue given up)
            if st.holding.is_some_and(|(h, _)| !self.world.bodies.contains(h)) {
                st.holding = None;
                Self::let_worker_go(&mut self.pools, st, k);
            }
            if st.down_until.is_some_and(|u| t >= u - 1e-9) {
                st.down_until = None;
                st.to_failure = draw(&mut st.rng, 1, st.mtbf, 0.0);
            }
            match st.holding {
                None => {
                    if let Some(got) = Self::take(&mut self.world, &self.sizes, &set_on, &mut st.taken, &st.at, st.across) {
                        st.holding = Some(got);
                        st.left = draw(&mut st.rng, st.kind, st.mean, st.spread);
                        // (one of another kind than it is set up for: its setup first)
                        let kind = self.kinds.get(&got.1).copied().unwrap_or(1);
                        if kind != st.set_for {
                            st.set_for = kind;
                            st.setup_left = st.setup_time;
                        }
                        // (one that needs a worker: a free one at once where none waits before it, else it asks)
                        if let Some(pool) = self.pools.iter_mut().find(|p| p.number == st.pool).filter(|_| st.pool > 0) {
                            if pool.queue.is_empty() && pool.busy < pool.count {
                                pool.busy += 1;
                                st.has_worker = true;
                            } else {
                                pool.queue.push_back(k);
                            }
                        }
                    }
                }
                Some((h, id)) => {
                    if st.working() {
                        // (its setup before its processing; a failure may come in either)
                        if st.setup_left > 1e-9 {
                            st.setup_left -= H;
                        } else {
                            st.left -= H;
                        }
                        if st.mtbf > 0.0 {
                            st.to_failure -= H;
                            if st.to_failure <= 0.0 {
                                st.down_until = Some(t + draw(&mut st.rng, 1, st.mttr, 0.0));
                            }
                        }
                    }
                    if st.left <= 1e-9 && st.setup_left <= 1e-9 && st.working() {
                        if let Some(b) = self.world.bodies.get_mut(h) {
                            b.set_body_type(RigidBodyType::Dynamic, true);
                        }
                        st.holding = None;
                        Self::let_worker_go(&mut self.pools, st, k);
                        st.leaving = Some((h, id));
                        st.count += 1;
                    }
                }
            }
            if let Some((h, id)) = st.leaving {
                let size = self.sizes.get(&id).copied().unwrap_or(0.05);
                if self.world.bodies.get(h).is_none_or(|b| (b.translation() - st.at.at).dot(st.at.x).abs() >= size) {
                    st.leaving = None;
                }
            }
            let setting = st.working() && st.setup_left > 1e-9;
            st.busy_seen |= st.working() && !setting;
            st.setup_seen |= setting;
            st.down_seen |= st.down_until.is_some();
        }
    }

    /// Station `st` (the `k`-th) done with its worker: the worker free again, or its place in the queue given up.
    fn let_worker_go(pools: &mut [Pool], st: &mut Station, k: usize) {
        let Some(pool) = pools.iter_mut().find(|p| p.number == st.pool).filter(|_| st.pool > 0) else { return };
        if st.has_worker {
            st.has_worker = false;
            pool.busy = pool.busy.saturating_sub(1);
        }
        pool.queue.retain(|x| *x != k);
    }

    /// The buffers at substep `t`: the workpieces on each (their rear edges past its entry, their
    /// middles not past its end, across within its Width, at the belt's top; not one its gate holds),
    /// each since it came; one whose middle went past its end left it. Where it has a Capacity and as many on it, its
    /// gate holds the next at its entry (`take`: those behind wait on the belt) and lets it go once
    /// fewer are on it. `counting`: after the warm-up.
    fn buffers_step(&mut self, t: f64, counting: bool) {
        let set_on: std::collections::HashSet<u32> = self.joined.values().flatten().map(|x| x.1).collect();
        for bf in &mut self.buffers {
            Self::forget(&self.world, &self.sizes, &mut bf.taken, &bf.at, bf.across);
            if bf.holding.is_some_and(|(h, _)| !self.world.bodies.contains(h)) {
                bf.holding = None;
            }
            let (o, x, z, held) = (bf.at.at, bf.at.x, bf.at.z, bf.holding.map(|h| h.1));
            // (each workpiece on it now; and of those on it before, those whose middles are past its end)
            let (mut now, mut past): (Vec<u32>, Vec<u32>) = (vec![], vec![]);
            // (and those that left it over its end not yet gone on from there: counted once, not again as they
            // rock at its end; gone on, a pallet's next lap is counted again)
            let mut at_end = std::collections::HashSet::new();
            for (_, b) in self.world.bodies.iter() {
                let (id, d) = (b.user_data as u32, b.translation() - o);
                let (along, size) = (d.dot(x), self.sizes.get(&id).copied().unwrap_or(0.05));
                if bf.left.contains(&id) && along > bf.length - size && along < bf.length + 2.0 * size {
                    at_end.insert(id);
                }
                if id != 0 && Some(id) != held && !set_on.contains(&id) && along >= size / 2.0 - 1e-4 && along < bf.length && (d - x * along - z * d.dot(z)).length() < bf.across && d.dot(z) > -0.01 && d.dot(z) < 0.3 {
                    now.push(id);
                } else if along >= bf.length && bf.on.iter().any(|o| o.0 == id) {
                    past.push(id);
                }
            }
            bf.left.retain(|id| at_end.contains(id));
            // (one that left it over its end; one gone otherwise, pushed off its side, taken up, set on
            // another: not counted)
            for (_, since) in bf.on.iter().filter(|(id, _)| past.contains(id) && bf.left.insert(*id)) {
                bf.count += 1;
                if counting {
                    bf.passed += 1;
                    bf.dwell.push(t - since);
                }
            }
            bf.on.retain(|(id, _)| now.contains(id));
            for id in now {
                if !bf.on.iter().any(|x| x.0 == id) {
                    bf.on.push((id, t));
                }
            }
            if bf.capacity > 0 {
                match bf.holding {
                    Some((h, _)) if bf.on.len() < bf.capacity => {
                        if let Some(b) = self.world.bodies.get_mut(h) {
                            b.set_body_type(RigidBodyType::Dynamic, true);
                        }
                        bf.holding = None;
                    }
                    // (not one on it already: the one that just filled it, its middle a hair past the entry, stays on it)
                    None if bf.on.len() >= bf.capacity => {
                        let skip: std::collections::HashSet<u32> = set_on.iter().copied().chain(bf.on.iter().map(|o| o.0)).collect();
                        bf.holding = Self::take(&mut self.world, &self.sizes, &skip, &mut bf.taken, &bf.at, bf.across);
                    }
                    _ => {}
                }
            }
            bf.full_seen |= bf.capacity > 0 && bf.on.len() >= bf.capacity;
        }
    }

    /// Workpieces `ids` taken out of the world (a sink's, fallen): out of the beams that had them, now,
    /// not a substep later when Rapier says they stopped (`removed()`, skipped).
    fn leave_beams(&mut self, ids: &[u32]) {
        for bar in &mut self.barriers {
            let n = bar.inside.iter().filter(|x| ids.contains(x)).count() as u64;
            bar.count = bar.count.saturating_sub(n);
            bar.inside.retain(|x| !ids.contains(x));
        }
    }

    /// The workpiece whose middle is at a place `at` now: within half its length along x, within
    /// `across`, at its top; held or not; not one in `skip` (a cap set on a bottle, one a gripper
    /// carries over it); the lowest.
    fn under(world: &PhysicsWorld, sizes: &std::collections::HashMap<u32, f32>, skip: &std::collections::HashSet<u32>, at: &Frame, across: f32) -> Option<(RigidBodyHandle, u32)> {
        let (o, x, z) = (at.at, at.x, at.z);
        world.bodies.iter().filter(|(_, b)| {
            let (id, d) = (b.user_data as u32, b.translation() - o);
            let along = d.dot(x);
            id != 0 && !skip.contains(&id) && along.abs() < sizes.get(&id).copied().unwrap_or(0.05) / 2.0 && (d - x * along - z * d.dot(z)).length() < across && d.dot(z) > -0.01 && d.dot(z) < 0.3
        }).min_by(|a, b| (a.1.translation() - o).dot(z).total_cmp(&(b.1.translation() - o).dot(z))).map(|(h, b)| (h, b.user_data as u32))
    }

    /// A station's or filler's grip at `at`: the first workpiece not taken yet whose middle reaches
    /// its place (at or past its middle the way it moves, within half its length; across within
    /// `across`, at the belt's top), made kinematic where it is: those behind it wait on the belt.
    /// The workpieces a place took and let go, `taken` (not taken again while they are there): those that
    /// went on, a length past the place or off it, forgotten, taken again when they come back (a pallet's
    /// next lap on a loop, a workpiece brought back). Each substep, by each place that takes.
    fn forget(world: &PhysicsWorld, sizes: &std::collections::HashMap<u32, f32>, taken: &mut std::collections::HashSet<u32>, at: &Frame, across: f32) {
        if taken.is_empty() {
            return;
        }
        let (o, x, z) = (at.at, at.x, at.z);
        let here: std::collections::HashSet<u32> = world.bodies.iter().filter_map(|(_, b)| {
            let (id, d) = (b.user_data as u32, b.translation() - o);
            let (along, size) = (d.dot(x), sizes.get(&id).copied().unwrap_or(0.05));
            (taken.contains(&id) && along.abs() < size && (d - x * along - z * d.dot(z)).length() < 2.0 * across + size).then_some(id)
        }).collect();
        taken.retain(|id| here.contains(id));
    }

    fn take(world: &mut PhysicsWorld, sizes: &std::collections::HashMap<u32, f32>, set_on: &std::collections::HashSet<u32>, taken: &mut std::collections::HashSet<u32>, at: &Frame, across: f32) -> Option<(RigidBodyHandle, u32)> {
        let (o, x, z) = (at.at, at.x, at.z);
        Self::forget(world, sizes, taken, at, across);
        let (h, id) = world.bodies.iter().find(|(_, b)| {
            let id = b.user_data as u32;
            let d = b.translation() - o;
            let (along, size) = (d.dot(x), sizes.get(&id).copied().unwrap_or(0.05));
            // (not one another station or filler holds, kinematic: its place overlapping this one's)
            id != 0 && b.is_dynamic() && !taken.contains(&id) && !set_on.contains(&id) && along.abs() < size / 2.0 && along * b.linvel().dot(x) >= 0.0
                && (d - x * along - z * d.dot(z)).length() < across && d.dot(z) > -0.01 && d.dot(z) < 0.3
        }).map(|(h, b)| (h, b.user_data as u32))?;
        if let Some(b) = world.bodies.get_mut(h) {
            b.set_body_type(RigidBodyType::KinematicPositionBased, true);
            b.set_linvel(Vector::ZERO, true);
            b.set_angvel(Vector::ZERO, true);
        }
        taken.insert(id);
        Some((h, id))
    }

    /// The fillers at substep `t`: one without a workpiece takes the next (`take`); the one it holds
    /// gets the model's Fill, what is more than its Volume spilled; a rising edge of Release lets
    /// it go.
    fn fillers_step(&mut self) {
        let skip: std::collections::HashSet<u32> = self.joined.values().flatten().map(|x| x.1).chain(self.grippers.iter().filter_map(|g| g.holding.map(|x| x.1))).collect();
        for fl in &mut self.fillers {
            Self::forget(&self.world, &self.sizes, &mut fl.taken, &fl.at, fl.across);
            // (the one it held taken away, by a sink with its assembly or a fall: let go, once)
            if let Some((_, id)) = fl.holding.filter(|(h, _)| !self.world.bodies.contains(*h)) {
                if !fl.hold && fl.taken.insert(id) {
                    fl.count += 1;
                }
                fl.holding = None;
            }
            if !fl.hold {
                // (one that fills what stands under it: the workpiece there now, held by another; the
                // one before counted as let go once it is no longer under it, once: back under it a
                // substep later, a flicker of its contact, not a second one)
                let now = Self::under(&self.world, &self.sizes, &skip, &fl.at, fl.across);
                if let Some((_, id)) = fl.holding.filter(|(_, id)| now.is_none_or(|n| n.1 != *id)) {
                    if fl.taken.insert(id) {
                        fl.count += 1;
                    }
                }
                fl.holding = now;
            } else if fl.holding.is_none() {
                fl.holding = Self::take(&mut self.world, &self.sizes, &skip, &mut fl.taken, &fl.at, fl.across);
            }
            if let Some((_, id)) = fl.holding {
                // (one of no Volume, a cube or a class without one, holds all it gets: none spills)
                let class = self.class_of.get(&id).copied().unwrap_or(0);
                let cap = (class > 0).then(|| self.classes[class as usize - 1].volume).filter(|v| *v > 0.0).unwrap_or(f64::INFINITY);
                // (one of a class of no Volume, none or no number, filled: said at the end, not a cap
                // that never comes under a filler)
                if class > 0 && cap.is_infinite() && fl.fill > 0.0 {
                    self.unmeasured.insert(class);
                }
                let c = self.contents.entry(id).or_insert(0.0);
                let now = *c + fl.fill.max(0.0) * H;
                fl.spilled += (now - cap).max(0.0);
                *c = now.min(cap);
                fl.held_seen = true;
            }
        }
    }

    /// Its statistics (MuS V8), all of the time from its warm-up's end on (`on_their_way` alone
    /// a count at the end): the workpieces let go, taken, fallen off; those a sink took per hour;
    /// their lead times, release to sink; the work in progress, the mean of the workpieces under
    /// way; each source's share of the time one waited for its place (blocked), each barrier's of
    /// the time it was blocked; each sink's and station's counts and a station's shares; each buffer's
    /// level, time full and its workpieces' time on it.
    fn stats(&self) -> serde_json::Value {
        let span = self.span.max(1e-12);
        let n = self.leads.len();
        // (a count since the warm-up ended; a run that ended before it, none)
        let base = self.base.as_ref();
        let since = |now: u64, then: Option<u64>| then.map_or(0, |b| now.saturating_sub(b));
        let mean = (n > 0).then(|| self.leads.iter().sum::<f64>() / n as f64);
        let sd = (n > 1).then(|| (self.leads.iter().map(|x| (x - mean.unwrap_or(0.0)).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt());
        serde_json::json!({
            "from": self.from,
            "span": self.span,
            "let_go": since(self.sources.iter().map(|x| x.count).sum::<u64>(), base.map(|b| b.0)),
            "taken": n,
            "fell_off": since(self.lost, base.map(|b| b.1)),
            "set_on": since(self.set_on, base.map(|b| b.2)),
            "on_their_way": self.workpieces,
            "throughput_per_hour": n as f64 / span * 3600.0,
            "lead_time": { "n": n, "mean": mean, "sd": sd, "min": self.leads.iter().copied().reduce(f64::min), "max": self.leads.iter().copied().reduce(f64::max) },
            "work_in_progress": self.in_system / span,
            "sources": self.sources.iter().map(|x| (x.inst.clone(), serde_json::json!({ "blocked": x.blocked / span }))).collect::<serde_json::Map<_, _>>(),
            "barriers": self.barriers.iter().filter(|x| x.what == FlowKind::Barrier).map(|x| (x.inst.clone(), serde_json::json!({ "occupied": x.occupied / span }))).collect::<serde_json::Map<_, _>>(),
            "sinks": self.sinks.iter().enumerate().map(|(k, x)| (x.inst.clone(), serde_json::json!({ "taken": since(x.count, base.map(|b| b.3[k].0)), "kind2": since(x.kind2, base.map(|b| b.3[k].1)) }))).collect::<serde_json::Map<_, _>>(),
            "fillers": self.fillers.iter().map(|x| (x.inst.clone(), serde_json::json!({ "let_go": since(x.count, base.map(|_| x.from.0)), "spilled_ml": base.map_or(0.0, |_| x.spilled - x.from.1) }))).collect::<serde_json::Map<_, _>>(),
            "stations": self.stations.iter().enumerate().map(|(k, x)| (x.inst.clone(), serde_json::json!({ "finished": since(x.count, base.map(|b| b.4[k])), "busy": x.busy / span, "setup": x.setup / span, "waiting": x.waiting / span, "blocked": x.blocked / span, "starved": x.starved / span, "down": x.down / span }))).collect::<serde_json::Map<_, _>>(),
            "workers": self.pools.iter().map(|x| (x.inst.clone(), serde_json::json!({ "count": x.count, "utilization": if x.count > 0 { x.busy_time / span / x.count as f64 } else { 0.0 } }))).collect::<serde_json::Map<_, _>>(),
            "buffers": self.buffers.iter().map(|x| {
                let n = x.dwell.len();
                (x.inst.clone(), serde_json::json!({ "passed": x.passed, "level": x.level_time / span, "max_level": x.max_level, "full": x.full / span, "dwell_time": { "n": n, "mean": (n > 0).then(|| x.dwell.iter().sum::<f64>() / n as f64), "max": x.dwell.iter().copied().reduce(f64::max) } }))
            }).collect::<serde_json::Map<_, _>>(),
            "into_parts": self.deep.iter().map(|(k, x)| (k.clone(), serde_json::json!({ "deepest_mm": x.0 as f64 * 1000.0, "at": x.1, "steps": x.2 }))).collect::<serde_json::Map<_, _>>(),
        })
    }
}

/// The last runs' material flow statistics, by run.
static STATS: Mutex<Vec<(u64, serde_json::Value)>> = Mutex::new(Vec::new());

fn keep_stats(run: u64, stats: serde_json::Value) {
    let mut s = STATS.lock().unwrap_or_else(|e| e.into_inner());
    s.retain(|x| x.0 != run);
    if s.len() >= 32 {
        s.remove(0);
    }
    s.push((run, stats));
}

/// Replications' statistics summed up (`--mo-run --replications R`): each number of theirs (a
/// path, `lead_time.mean`, `sources.source.blocked`) as its mean, standard deviation and the half
/// width of its 95 % confidence interval, Student's t with R - 1 degrees of freedom.
pub fn replications_summary(runs: &[serde_json::Value]) -> serde_json::Value {
    fn numbers(v: &serde_json::Value, at: &str, out: &mut Vec<(String, f64)>) {
        match v {
            serde_json::Value::Object(m) => m.iter().for_each(|(k, x)| numbers(x, &if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, out)),
            serde_json::Value::Number(n) => out.extend(n.as_f64().map(|x| (at.to_string(), x))),
            _ => {}
        }
    }
    // (t's 97.5 % quantile by degrees of freedom, 1 to 30; past them its Cornish-Fisher expansion
    // about the normal's, within 1e-3 of it: the normal's own 1.96 alone is 4 % short at 31)
    const T: [f64; 30] = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064, 2.060, 2.056, 2.052, 2.048, 2.045, 2.042];
    let each: Vec<Vec<(String, f64)>> = runs.iter().map(|r| {
        let mut out = vec![];
        numbers(r, "", &mut out);
        out
    }).collect();
    // (each number any of them has: one none in the first, `lead_time.mean` where its sinks took
    // nothing, the others' all the same)
    let mut paths: Vec<&String> = vec![];
    for (path, _) in each.iter().flatten() {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    let mut sum = serde_json::Map::new();
    for path in paths {
        let xs: Vec<f64> = each.iter().filter_map(|e| e.iter().find(|x| x.0 == *path).map(|x| x.1)).collect();
        let n = xs.len();
        let mean = xs.iter().sum::<f64>() / n.max(1) as f64;
        let sd = if n > 1 { (xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt() } else { 0.0 };
        let t = if n > 1 {
            let (z, v) = (1.959964f64, (n - 1) as f64);
            T.get(n - 2).copied().unwrap_or(z + (z.powi(3) + z) / (4.0 * v) + (5.0 * z.powi(5) + 16.0 * z.powi(3) + 3.0 * z) / (96.0 * v * v))
        } else {
            f64::NAN
        };
        let half = t * sd / (n as f64).sqrt();
        sum.insert(path.clone(), serde_json::json!({ "mean": mean, "sd": sd, "ci95": if half.is_finite() { serde_json::json!(half) } else { serde_json::Value::Null }, "n": n }));
    }
    serde_json::Value::Object(sum)
}

/// Run `run`'s material flow statistics (`--mo-run`'s `flow`), once it has ended; none of a run
/// without one.
pub fn flow_stats(run: u64) -> Option<serde_json::Value> {
    STATS.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|x| x.0 == run).map(|x| x.1.clone())
}

impl Side for FlowSide {
    fn step(&mut self, s: &mut rumoca_sim::SimulationSession, to: f64, _live: &Live) -> Result<(), String> {
        // (the belts' speeds and the sources' releases as the model has them at the step's start: the
        // values the step before read, those alone (rumoca's selected_values; not all of them in a map
        // by name, a quarter of B1's run); one not among them by itself (rumoca's `get` works them all
        // out for each name), asked for with them from the next step on)
        let asked = std::mem::take(&mut self.asked);
        let known = s.selected_values(&asked).unwrap_or_default();
        let all: std::collections::HashMap<&str, Option<f64>> = asked.iter().map(String::as_str).zip(known.into_iter().chain(std::iter::repeat(None))).collect();
        let (missed, gone) = (std::cell::RefCell::new(Vec::<String>::new()), std::cell::RefCell::new(Vec::<String>::new()));
        // (taken for the step, the closure's own, put back after it)
        let absent = std::mem::take(&mut self.absent);
        let look = |n: &str| {
            // (no such variable: not looked for again; one that failed to be worked out this once, asked again)
            let got = |n: &str| match s.get(n) {
                Ok(Some(v)) => Some(v),
                Ok(None) => {
                    gone.borrow_mut().push(n.to_string());
                    None
                }
                Err(_) => None,
            };
            match all.get(n) {
                _ if absent.contains(n) => None,
                Some(Some(v)) => Some(*v),
                Some(None) => got(n),
                None => {
                    missed.borrow_mut().push(n.to_string());
                    got(n)
                }
            }
        };
        let on = |n: String| look(&n).is_some_and(|v| v > 0.5);
        for b in &self.belts {
            // (back along -x with Reverse too: its `back`, there where Reverse is not, UseReverse false)
            let v = match (on(format!("{}.Run", b.inst)), on(format!("{}.back", b.inst))) {
                (true, false) => b.speed,
                (true, true) => -b.speed,
                _ => 0.0,
            };
            for c in &b.colliders {
                self.hooks.speed.insert(*c, b.along * v as f32);
            }
        }
        // (a mobile robot's belt along its x as it faces now, forward with Run, back with Reverse too)
        for r in &self.robots {
            let v = match (on(format!("{}.Run", r.inst)), on(format!("{}.Reverse", r.inst))) {
                (true, false) => r.speed,
                (true, true) => -r.speed,
                _ => 0.0,
            };
            let along = self.world.bodies.get(r.body).map_or(Vector::X, |b| b.rotation() * Vector::X);
            self.hooks.speed.insert(r.deck, along * v as f32);
        }
        for src in self.sources.iter_mut() {
            let now = on(format!("{}.Release", src.inst));
            if src.period <= 0.0 && now && !src.released {
                src.due = (src.due + 1).min(src.count + 1);
            }
            src.released = now;
        }
        // (each filler's Fill as the step starts, a rising edge of its Release: its workpiece let go)
        for fl in self.fillers.iter_mut() {
            fl.fill = look(&format!("{}.Fill", fl.inst)).unwrap_or(0.0);
            let now = on(format!("{}.Release", fl.inst));
            if fl.hold && now && !fl.release {
                if let Some((h, _)) = fl.holding.take() {
                    if let Some(b) = self.world.bodies.get_mut(h) {
                        b.set_body_type(RigidBodyType::Dynamic, true);
                    }
                    fl.count += 1;
                    // (let go at the step's start: Holding 0 over it, unless it takes the next one)
                    fl.held_seen = false;
                }
            }
            fl.release = now;
        }
        // (a stopper's Stop as the step starts: off, the one it holds let go)
        for sp in self.stoppers.iter_mut() {
            sp.stop = on(format!("{}.Stop", sp.inst));
            if !sp.stop {
                if let Some((h, _)) = sp.holding.take() {
                    if let Some(b) = self.world.bodies.get_mut(h) {
                        b.set_body_type(RigidBodyType::Dynamic, true);
                    }
                    // (let go at the step's start: Holding 0 over it, as a filler's)
                    sp.held_seen = false;
                }
            }
        }
        // (an RFID head's Write rising: its Value to the tag in its field as the step starts)
        for bar in self.barriers.iter_mut().filter(|b| b.what == FlowKind::Rfid) {
            let now = on(format!("{}.Write", bar.inst));
            if now && !bar.write {
                // (an assembly's tag is its lowest part's: a bottle's, not its cap's)
                if let Some(id) = bar.inside.last().copied() {
                    let v = look(&format!("{}.Value", bar.inst)).unwrap_or(0.0);
                    self.tags.insert(root(&self.joined, id), v);
                }
            }
            bar.write = now;
        }
        // (the machines' moving parts where the model has their frames now: reached over this step's substeps)
        let val = |n: &str| look(n);
        // (q and -q are the same turn: the one on the last's side, else Rapier takes the step from one
        // to the other for nearly a whole turn back, and throws all it meets)
        let aligned = |p: Pose, last: &Pose| if p.rotation.dot(last.rotation) < 0.0 { Pose::from_parts(p.translation, -p.rotation) } else { p };
        let grip_ends: Vec<Option<Pose>> = self.grippers.iter().map(|g| Frame::named(&val, &g.inst, "frame_a").ok().map(|f| aligned(f.pose(), &g.last))).collect();
        // (a gripper's Close rising: it takes the workpiece whose middle is between its fingers, where it
        // is as the step starts, and holds it where it is in its frame; falling: lets it go, onto another)
        let mut let_go: Vec<(RigidBodyHandle, u32)> = vec![];
        // (not a cap set on a bottle: its joint stays, the bottle would hang from it)
        let set_on: std::collections::HashSet<u32> = self.joined.values().flatten().map(|x| x.1).collect();
        // (up and down, across its jaws' way: within half the workpiece's height or width, 20 mm at least,
        // a tall bottle gripped from the side above its middle too)
        let (classes, class_of, sizes) = (&self.classes, &self.class_of, &self.sizes);
        let half = |id: u32| (class_of.get(&id).filter(|k| **k > 0).map_or(0.0, |k| classes[*k as usize - 1].size[2]).max(sizes.get(&id).copied().unwrap_or(0.05)) / 2.0).max(0.02);
        for g in &mut self.grippers {
            // (the one it held taken away with its assembly: none held)
            if g.holding.is_some_and(|x| !self.world.bodies.contains(x.0)) {
                g.holding = None;
            }
            let close = on(format!("{}.Close", g.inst));
            if close && !g.close && g.holding.is_none() {
                let (last, reach) = (g.last, g.reach);
                let mid = Vector::new(0.0675, 0.0, 0.0);
                g.holding = self.world.bodies.iter().filter(|(_, b)| b.user_data != 0 && b.is_dynamic() && !set_on.contains(&(b.user_data as u32))).map(|(h, b)| (h, b.user_data as u32, last.inverse_transform_point(b.translation()))).filter(|(_, id, l)| l.x > 0.04 && l.x < 0.1 && l.y.abs() < reach && l.z.abs() < half(*id))
                    .min_by(|a, b| (a.2 - mid).length().total_cmp(&(b.2 - mid).length())).map(|(h, id, _)| (h, id, last.inv_mul(self.world.bodies[h].position())));
                if let Some(b) = g.holding.and_then(|x| self.world.bodies.get_mut(x.0)) {
                    b.set_body_type(RigidBodyType::KinematicPositionBased, true);
                }
            } else if !close && g.close {
                if let Some((h, id, _)) = g.holding.take() {
                    if let Some(b) = self.world.bodies.get_mut(h) {
                        b.set_body_type(RigidBodyType::Dynamic, true);
                        let_go.push((h, id));
                    }
                }
            }
            g.close = close;
        }
        for (h, id) in let_go {
            self.join(h, id);
        }
        let ends: Vec<Option<Pose>> = self.movers.iter().map(|m| Frame::named(&val, &m.inst, m.frame).ok().map(|f| aligned(f.pose(), &m.last))).collect();
        // (each rotary table's parts: those whose pose in its plate's frame has stayed once it turned 1 deg)
        for d in self.drives.iter_mut().filter(|d| d.carried.is_none()) {
            let Ok(plate) = Frame::named(&val, &d.inst, "frame_b").map(|f| f.pose()) else { continue };
            let poses: Vec<Pose> = self.movers.iter().zip(&ends).map(|(m, e)| e.unwrap_or(m.last)).collect();
            match &d.start {
                None => d.start = Some((plate, poses.iter().map(|p| plate.inv_mul(p)).collect())),
                Some((p0, rel)) if p0.rotation.angle_between(plate.rotation) > 1f32.to_radians() => {
                    d.carried = Some(self.movers.iter().zip(&poses).zip(rel).filter(|((_, p), r0)| {
                        let r = plate.inv_mul(p);
                        (r.translation - r0.translation).length() < 1e-4 && r.rotation.angle_between(r0.rotation) < 1e-3
                    }).map(|((m, _), _)| m.body).collect());
                }
                _ => {}
            }
        }
        self.absent = absent;
        self.absent.extend(gone.into_inner());
        let (missed, mut asked) = (missed.into_inner(), asked);
        if !missed.is_empty() {
            asked.extend(missed);
            asked.sort();
            asked.dedup();
        }
        self.asked = asked;
        // (its steps since the run's start up to the step's end, each H long; counted as the loop
        // counts them: a plate's way not overshot, `k` not past 1)
        let (first, end) = (self.n, to - self.t0 + 1e-9);
        let more = move |n: u64| (n + 1) as f64 * H <= end;
        let steps = (first..).take_while(|n| more(*n)).count().max(1) as f32;
        // (the workpieces taken out in this step, by a sink or fallen: their entries let go at its end)
        let mut out: Vec<u32> = vec![];
        while more(self.n) {
            let t = self.t0 + self.n as f64 * H;
            // (the warm-up over: the counts so far, what the statistics' counts start from; at the
            // start of the first substep the statistics count, the one that ends past it)
            if self.base.is_none() && t + H > self.from + 1e-9 {
                self.base = Some((self.sources.iter().map(|x| x.count).sum(), self.lost, self.set_on, self.sinks.iter().map(|x| (x.count, x.kind2)).collect(), self.stations.iter().map(|x| x.count).collect()));
                self.fillers.iter_mut().for_each(|x| x.from = (x.count, x.spilled));
            }
            let k = (self.n + 1 - first) as f32 / steps;
            for (m, end) in self.movers.iter().zip(&ends) {
                if let (Some(end), Some(b)) = (end, self.world.bodies.get_mut(m.body)) {
                    if b.is_fixed() {
                        if (end.translation - m.last.translation).length() < 1e-7 && end.rotation.angle_between(m.last.rotation) < 1e-6 {
                            continue;
                        }
                        b.set_body_type(RigidBodyType::KinematicPositionBased, true);
                    }
                    b.set_next_kinematic_position(m.last.lerp(end, k));
                }
            }
            // (what a gripper holds, where it is in the gripper's frame as the gripper moves)
            for (g, end) in self.grippers.iter().zip(&grip_ends) {
                if let (Some(end), Some((h, _, rel))) = (end, g.holding) {
                    if let Some(b) = self.world.bodies.get_mut(h) {
                        b.set_next_kinematic_position(g.last.lerp(end, k) * rel);
                    }
                }
            }
            self.stations_step(t);
            self.buffers_step(t, t > self.from + 1e-9);
            // (a stopper whose Stop is on takes the next that reaches its place; one taken away, a fall: none held)
            let set_on: std::collections::HashSet<u32> = self.joined.values().flatten().map(|x| x.1).collect();
            for sp in self.stoppers.iter_mut() {
                Self::forget(&self.world, &self.sizes, &mut sp.taken, &sp.at, sp.across);
                if sp.holding.is_some_and(|(h, _)| !self.world.bodies.contains(h)) {
                    sp.holding = None;
                }
                if sp.stop && sp.holding.is_none() {
                    sp.holding = Self::take(&mut self.world, &self.sizes, &set_on, &mut sp.taken, &sp.at, sp.across);
                }
                sp.held_seen |= sp.holding.is_some();
            }
            self.fillers_step();
            for src in &mut self.sources {
                // (a source with a period: one asked at the start and each Period on)
                // (while its place is taken one waits, as in a magazine: the periods in between
                // let none more go, not a backlog that leaves at once when the belt runs again)
                while src.period > 0.0 && src.next <= t + 1e-9 {
                    src.next += src.interval();
                    src.due = (src.due + 1).min(src.count + 1);
                }
                // (one asked lets go where its place is free, as a magazine: one still lying there,
                // a stopped belt's, holds the next back, not one made inside it)
                if src.count < src.due && Self::free(&self.world, src) {
                    self.next_id += 1;
                    self.sizes.insert(self.next_id, src.size);
                    self.released_at.insert(self.next_id, t);
                    self.kinds.insert(self.next_id, if src.share2 > 0.0 && src.kinds.uniform() < src.share2 { 2 } else { 1 });
                    self.class_of.insert(self.next_id, src.class);
                    Self::release(&mut self.world, src, &self.classes, self.next_id);
                    src.count += 1;
                    self.workpieces += 1;
                }
            }
            // (on the material flow's pool, see pool)
            match pool() {
                Some(p) => p.install(|| self.world.step_with_events(&self.hooks, &self.events)),
                None => self.world.step_with_events(&self.hooks, &self.events),
            }
            self.n += 1;
            // (each proximity sensor's ray as the substep left the world: the first solid thing within
            // its range, an inductive one's a metal workpiece only)
            for px in &mut self.proximity {
                let (world, classes, class_of, metal) = (&self.world, &self.classes, &self.class_of, px.metal);
                let metal_workpiece = |_: ColliderHandle, c: &Collider| {
                    !metal || c.parent().and_then(|h| world.bodies.get(h)).map(|b| b.user_data as u32).filter(|id| *id != 0).and_then(|id| class_of.get(&id)).is_some_and(|k| *k > 0 && classes[*k as usize - 1].material == 2)
                };
                let hit = world.cast_ray(&Ray::new(px.at.at, px.at.x), px.range, true, QueryFilter::default().exclude_sensors().predicate(&metal_workpiece)).map(|h| h.1);
                (px.now, px.seen) = (hit.is_some(), px.seen || hit.is_some());
                px.hit = hit.or(px.hit);
            }
            let mut gone: Vec<u32> = vec![];
            // (the bodies a sink took: removed once all the substep's events are read, so that a beam's
            // event after the sink's still finds the body, and a second sink's does not count it again)
            let mut away: Vec<RigidBodyHandle> = vec![];
            while let Ok(e) = self.collisions.try_recv() {
                let (a, b) = (e.collider1(), e.collider2());
                // (the body of the collider that is not `x`'s, and its id: 0 a Cylinder's rod end)
                let other = |x: ColliderHandle| if x == a { b } else { a };
                let body_of = |c: ColliderHandle| self.world.colliders.get(c).and_then(|c| c.parent());
                let id_of = |c: ColliderHandle| body_of(c).and_then(|h| self.world.bodies.get(h)).map(|b| b.user_data as u32);
                if let Some(bar) = self.barriers.iter_mut().find(|x| x.collider == a || x.collider == b) {
                    // (a workpiece taken out left its beams as it went, `leave_beams`: Rapier's stop of it,
                    // a substep later, not counted again)
                    if e.removed() {
                        continue;
                    }
                    // (a machine part other than a rod end: not seen, a guide or a wheel the beam passes by)
                    if id_of(other(bar.collider)) == Some(0) && !self.rod_ends.contains(&other(bar.collider)) {
                        continue;
                    }
                    // (the barrier's count: what is in its beam now; the workpieces among it by id)
                    bar.count = if e.started() { bar.count + 1 } else { bar.count.saturating_sub(1) };
                    bar.seen |= e.started();
                    match id_of(other(bar.collider)).filter(|id| *id != 0) {
                        Some(id) if e.started() => {
                            bar.inside.push(id);
                            bar.last_id = id;
                        }
                        Some(id) => bar.inside.retain(|x| *x != id),
                        None => {}
                    }
                } else if let Some(sink) = self.sinks.iter_mut().find(|x| x.collider == a || x.collider == b).filter(|_| e.started()) {
                    // (a workpiece, not a Cylinder's rod end)
                    // (an assembly counted once, as its lowest: a cap's event first takes its bottle along)
                    let lowest = body_of(other(sink.collider)).and_then(|h| self.world.bodies.get(h)).map(|b| root(&self.joined, b.user_data as u32)).filter(|id| *id != 0);
                    if let Some(body) = lowest.and_then(|id| self.world.bodies.iter().find(|(_, b)| b.user_data as u32 == id)).map(|(h, _)| h).filter(|h| !away.contains(h)) {
                        // (its lead time, from its release to here: counted once the warm-up is over)
                        let now = self.t0 + self.n as f64 * H;
                        let id = lowest;
                        if let Some(at) = id.and_then(|id| self.released_at.remove(&id)) {
                            if now > self.from + 1e-9 {
                                self.leads.push(now - at);
                            }
                        }
                        // (kind 2 where it or what is set on it is, as a camera sees it)
                        if id.is_some_and(|id| parts(&self.joined, id).iter().any(|p| self.kinds.get(p) == Some(&2))) {
                            sink.kind2 += 1;
                        }
                        gone.extend(id);
                        away.push(body);
                        sink.count += 1;
                        self.workpieces = self.workpieces.saturating_sub(1);
                        // (what is set on it goes with it, and what is set on that, counted as one; the
                        // assembly kept till the step's outputs: a camera that saw its cap in this step
                        // tells of the bottle)
                        let mut lower: Vec<u32> = id.into_iter().collect();
                        while let Some(l) = lower.pop() {
                            for (uh, uid) in self.joined.get(&l).cloned().unwrap_or_default() {
                                if self.world.bodies.contains(uh) && !away.contains(&uh) {
                                    self.released_at.remove(&uid);
                                    gone.push(uid);
                                    away.push(uh);
                                    lower.push(uid);
                                }
                            }
                        }
                    }
                }
            }
            for h in away {
                self.world.remove_body(h);
            }
            // (one taken away: out of the beams that had it, whose stopped event names no body now)
            self.leave_beams(&gone);
            out.extend(gone);
            // (the statistics over this substep, once the warm-up is over: the work in progress,
            // how long the sources waited for their places, how long a beam was blocked, what the
            // stations did)
            if self.t0 + self.n as f64 * H > self.from + 1e-9 {
                for st in &mut self.stations {
                    // (blocked: the one it let go held up, slower than 10 mm/s)
                    let held = st.leaving.and_then(|(h, _)| self.world.bodies.get(h)).is_some_and(|b| b.linvel().length() < 0.01);
                    *match (st.down_until.is_some(), st.holding.is_some(), held) {
                        (true, ..) => &mut st.down,
                        (false, true, _) if !st.working() => &mut st.waiting,
                        (false, true, _) if st.setup_left > 1e-9 => &mut st.setup,
                        (false, true, _) => &mut st.busy,
                        (false, false, true) => &mut st.blocked,
                        (false, false, false) => &mut st.starved,
                    } += H;
                }
                for pool in &mut self.pools {
                    pool.busy_time += pool.busy as f64 * H;
                }
                for bf in &mut self.buffers {
                    bf.level_time += bf.on.len() as f64 * H;
                    bf.max_level = bf.max_level.max(bf.on.len());
                    if bf.capacity > 0 && bf.on.len() >= bf.capacity {
                        bf.full += H;
                    }
                }
                self.span += H;
                self.in_system += self.workpieces as f64 * H;
                for src in &mut self.sources {
                    if src.count < src.due {
                        src.blocked += H;
                    }
                }
                // (a workpiece in the beam: not a Cylinder's plate alone)
                for bar in &mut self.barriers {
                    if !bar.inside.is_empty() {
                        bar.occupied += H;
                    }
                }
            }
        }
        for (m, end) in self.movers.iter_mut().zip(ends) {
            m.last = end.unwrap_or(m.last);
        }
        for (g, end) in self.grippers.iter_mut().zip(grip_ends) {
            g.last = end.unwrap_or(g.last);
        }
        // (a workpiece in a part, deeper than DEEP: the part's deepest, by its name)
        let piece = |c: ColliderHandle| self.world.colliders.get(c).and_then(|c| c.parent()).and_then(|h| self.world.bodies.get(h)).is_some_and(|b| b.user_data != 0 && b.is_dynamic());
        let mut deepest: std::collections::HashMap<ColliderHandle, f32> = Default::default();
        for pair in self.world.narrow_phase.contact_pairs() {
            let (a, b) = (piece(pair.collider1), piece(pair.collider2));
            if a == b {
                continue;
            }
            // (where the contact's points overlap, how deep the two are in each other: the least way out
            // of it (Parry's contact); not the points' own distance along their normal, which on a flat
            // seat can lie across the part, a bottle standing on a plate counted as in it by its width)
            let touching = pair.manifolds().iter().flat_map(|m| m.points.iter()).any(|p| p.dist < -0.0002);
            let depth = if !touching {
                0.0
            } else {
                match (self.world.colliders.get(pair.collider1), self.world.colliders.get(pair.collider2)) {
                    (Some(c1), Some(c2)) => rapier3d::parry::query::contact(c1.position(), c1.shape(), c2.position(), c2.shape(), 0.0).ok().flatten().map_or(0.0, |c| -c.dist),
                    _ => 0.0,
                }
            };
            // (from 0.2 mm on, a contact's own give, its deepest kept: said from DEEP on)
            if depth > 0.0002 {
                let part = if a { pair.collider2 } else { pair.collider1 };
                let d = deepest.entry(part).or_insert(0.0);
                *d = d.max(depth);
            }
        }
        // (a table blocked while a part it carries is in a workpiece deeper than BLOCK of the narrowest
        // workpiece's width, free again under 1 mm)
        let narrowest = self.sources.iter().map(|x| x.size).fold(f32::INFINITY, f32::min);
        let block = if narrowest.is_finite() { BLOCK * narrowest } else { 0.005 };
        for d in &mut self.drives {
            let Some(carried) = &d.carried else { continue };
            let depth = deepest.iter().filter(|(c, _)| self.world.colliders.get(**c).and_then(|c| c.parent()).is_some_and(|h| carried.contains(&h))).map(|x| *x.1).fold(0.0f32, f32::max);
            if !d.blocked && depth > block {
                (d.blocked, d.times) = (true, d.times + 1);
                d.first.get_or_insert(to);
            } else if d.blocked && depth < 0.001 {
                d.blocked = false;
            }
            d.deepest = d.deepest.max(depth);
        }
        for (c, depth) in deepest {
            let body = self.world.colliders.get(c).and_then(|c| c.parent());
            let name = self.belts.iter().find(|b| b.colliders.contains(&c)).map(|b| b.inst.clone())
                .or_else(|| self.obstacles.iter().find(|o| o.2 == c).map(|o| format!("{} ({})", o.0, o.1)))
                .or_else(|| body.and_then(|h| self.movers.iter().find(|m| m.body == h)).map(|m| m.inst.clone()))
                .or_else(|| body.and_then(|h| self.world.bodies.get(h)).filter(|b| b.user_data != 0).map(|_| "a workpiece held".into()))
                .unwrap_or_else(|| "a part of no name".into());
            let e = self.deep.entry(name).or_insert((0.0, to, 0));
            if depth > e.0 {
                (e.0, e.1) = (depth, to);
            }
            e.2 += u64::from(depth > DEEP);
        }
        // (fallen off a belt or past a bin, below all its parts: taken out)
        // (an assembly as one: any part of it below, all of it taken out, counted once, by its lowest)
        let mut fallen: Vec<u32> = self.world.bodies.iter().filter(|(_, b)| b.user_data != 0 && b.translation().dot(self.down) > self.floor).map(|(_, b)| root(&self.joined, b.user_data as u32)).collect();
        fallen.sort_unstable();
        fallen.dedup();
        for lowest in fallen {
            self.lost += 1;
            self.workpieces = self.workpieces.saturating_sub(1);
            let all = parts(&self.joined, lowest);
            let parts: Vec<(RigidBodyHandle, u32)> = self.world.bodies.iter().filter(|(_, b)| all.contains(&(b.user_data as u32))).map(|(h, b)| (h, b.user_data as u32)).collect();
            for (h, id) in parts {
                self.released_at.remove(&id);
                self.leave_beams(&[id]);
                out.push(id);
                self.world.remove_body(h);
            }
        }
        // (where each one is at the step's end, for the 3D view; the oldest tenth let go of a long
        // run's, a real-time one's that goes on for days)
        let now: Vec<Workpiece> = self.world.bodies.iter().filter(|(_, b)| b.user_data != 0).map(|(_, b)| {
            let (p, q, id) = (b.translation(), b.rotation(), b.user_data as u32);
            let class = self.class_of.get(&id).copied().unwrap_or(0);
            let full = match class {
                0 => 0.0,
                k => (self.contents.get(&id).copied().unwrap_or(0.0) / self.classes[k as usize - 1].volume.max(1e-9)).clamp(0.0, 1.0) as f32,
            };
            (id, [p.x, p.y, p.z], [q.w, q.x, q.y, q.z], self.sizes.get(&id).copied().unwrap_or(0.05), self.kinds.get(&id).copied().unwrap_or(1), class, full)
        }).collect();
        if let Some((_, _, rec)) = RECORDS.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().find(|x| x.1 == self.run) {
            // (at most 200 000 steps and 2 million workpieces' places in all, some 100 MB: the oldest
            // tenth let go, again while there are more)
            self.recorded += now.len();
            if rec.len() >= 200_000 || self.recorded > 2_000_000 {
                let cut = rec.len() / 10 + 1;
                self.recorded -= rec.drain(..cut.min(rec.len())).map(|x| x.1.len()).sum::<usize>();
                self.record_from = rec.first().map(|x| x.0);
            }
            rec.push((to, now));
        }
        // (its outputs to the model gathered and set at once: rumoca works out the model's discrete
        // values once for them all, not once for each, a sixth of B1's run)
        let mut inputs: Vec<(String, f64)> = vec![];
        let mut set = |_: &mut rumoca_sim::SimulationSession, n: String, v: f64| -> Result<(), String> {
            inputs.push((n, v));
            Ok(())
        };
        for src in &self.sources {
            set(s, flow_signal(&src.inst, "count"), src.count as f64)?;
        }
        for sink in &self.sinks {
            set(s, flow_signal(&sink.inst, "count"), sink.count as f64)?;
        }
        // (a mobile robot's Present: a workpiece on its belt, its middle over the belt, its bottom on it)
        for r in &self.robots {
            let Some(pose) = self.world.bodies.get(r.body).map(|b| *b.position()) else { continue };
            let on = self.world.bodies.iter().any(|(_, b)| {
                let p = pose.inverse_transform_point(b.translation());
                b.user_data != 0 && p.x.abs() < r.size[0] / 2.0 && p.y.abs() < r.size[1] / 2.0 && p.z > r.size[2] - 0.005 && p.z < r.size[2] + 0.3
            });
            set(s, flow_signal(&r.inst, "present"), if on { 1.0 } else { 0.0 })?;
        }
        for d in &self.drives {
            set(s, flow_signal(&d.inst, "blocked"), if d.blocked { 1.0 } else { 0.0 })?;
        }
        // (a barrier blocked over the step where a workpiece was in its beam at any of its substeps;
        // its kind: the one in it, else the one that passed in the step)
        for bar in &mut self.barriers {
            // (a camera's and an RFID head's: a workpiece in the field, or one that passed in the step;
            // a machine part in it, a star wheel's tooth, not)
            // (an assembly seen as its lowest part: a capped bottle's kind, content and tag, not its cap's)
            let id = bar.inside.last().copied().or((bar.seen && bar.last_id != 0).then_some(bar.last_id)).map(|id| root(&self.joined, id));
            if bar.what == FlowKind::Rfid {
                set(s, flow_signal(&bar.inst, "present"), if id.is_some() { 1.0 } else { 0.0 })?;
                set(s, flow_signal(&bar.inst, "uid"), id.unwrap_or(0) as f64)?;
                set(s, flow_signal(&bar.inst, "data"), id.and_then(|id| self.tags.get(&id)).copied().unwrap_or(0.0))?;
            } else {
                if bar.what == FlowKind::Camera {
                    set(s, flow_signal(&bar.inst, "present"), if id.is_some() { 1.0 } else { 0.0 })?;
                } else {
                    set(s, flow_signal(&bar.inst, "blocked"), if bar.count > 0 || bar.seen { 1.0 } else { 0.0 })?;
                }
                // (an assembly's kind 2 where any of its parts is; a camera's closed where a part is set on it)
                let kind = id.map_or(0, |id| parts(&self.joined, id).iter().map(|p| self.kinds.get(p).copied().unwrap_or(1)).max().unwrap_or(1));
                let on_it = id.and_then(|id| self.joined.get(&id));
                set(s, flow_signal(&bar.inst, "kind"), kind as f64)?;
                if bar.what == FlowKind::Camera {
                    set(s, flow_signal(&bar.inst, "closed"), if on_it.is_some_and(|v| !v.is_empty()) { 1.0 } else { 0.0 })?;
                }
                // (what it holds: the one in it, else the one that passed in the step)
                let content = id.and_then(|id| self.contents.get(&id)).copied().unwrap_or(0.0);
                set(s, flow_signal(&bar.inst, "content"), content)?;
                // (its Attribute: that parameter of the one's class; 0 of a cube, of a class without it)
                if bar.what == FlowKind::Barrier {
                    let class = id.and_then(|id| self.class_of.get(&id)).filter(|k| **k > 0).map(|k| &self.classes[*k as usize - 1]);
                    let value = bar.attribute.as_ref().zip(class).and_then(|(a, c)| c.values.iter().find(|v| &v.0 == a)).and_then(|v| v.1.as_f64()).unwrap_or(0.0);
                    set(s, flow_signal(&bar.inst, "value"), value)?;
                }
            }
            // (what is in the beam at the step's end is in it as the next step starts: that step blocked
            // too, its kind and content that one's, though it leaves at the step's first substep, as a
            // station's busy carries over; a Cylinder's plate alone no kind)
            let now = bar.inside.last().copied();
            (bar.seen, bar.last_id) = (bar.count > 0, now.unwrap_or(0));
        }
        // (a proximity sensor present over the step where it saw something at any of its substeps; its
        // distance at the step's end, mm)
        for px in &mut self.proximity {
            set(s, flow_signal(&px.inst, "present"), if px.seen { 1.0 } else { 0.0 })?;
            // (present over the step where it saw something at any substep: how far, the last it saw)
            set(s, flow_signal(&px.inst, "distance"), (px.hit.filter(|_| px.seen).unwrap_or(px.range) * 1000.0) as f64)?;
            px.seen = px.now;
            px.hit = px.hit.filter(|_| px.now);
        }
        // (a filler holding over the step where it held one at any of its substeps; what that one holds)
        for fl in &mut self.fillers {
            let id = fl.holding.map(|x| x.1);
            set(s, flow_signal(&fl.inst, "holding"), if fl.held_seen || id.is_some() { 1.0 } else { 0.0 })?;
            set(s, flow_signal(&fl.inst, "content"), id.and_then(|id| self.contents.get(&id)).copied().unwrap_or(0.0))?;
            set(s, flow_signal(&fl.inst, "kind"), id.and_then(|id| self.kinds.get(&id)).copied().unwrap_or(0) as f64)?;
            set(s, flow_signal(&fl.inst, "count"), fl.count as f64)?;
            fl.held_seen = id.is_some();
        }
        // (a station busy or down over the step where it was at any of its substeps)
        for st in &mut self.stations {
            set(s, flow_signal(&st.inst, "busy"), if st.busy_seen { 1.0 } else { 0.0 })?;
            set(s, flow_signal(&st.inst, "down"), if st.down_seen { 1.0 } else { 0.0 })?;
            set(s, flow_signal(&st.inst, "count"), st.count as f64)?;
            set(s, flow_signal(&st.inst, "setup"), if st.setup_seen { 1.0 } else { 0.0 })?;
            let setting = st.working() && st.setup_left > 1e-9;
            st.busy_seen = st.working() && !setting;
            st.setup_seen = setting;
            st.down_seen = st.down_until.is_some();
        }
        for pool in &self.pools {
            for inst in std::iter::once(&pool.inst).chain(&pool.also) {
                set(s, flow_signal(inst, "busy"), pool.busy as f64)?;
            }
        }
        // (a stopper holding over the step where it held one at any of its substeps)
        for sp in &mut self.stoppers {
            set(s, flow_signal(&sp.inst, "holding"), if sp.held_seen { 1.0 } else { 0.0 })?;
            sp.held_seen = sp.holding.is_some();
        }
        // (a buffer's level at the step's end; full over the step where it was at any of its substeps)
        for bf in &mut self.buffers {
            set(s, flow_signal(&bf.inst, "level"), bf.on.len() as f64)?;
            set(s, flow_signal(&bf.inst, "full"), if bf.full_seen { 1.0 } else { 0.0 })?;
            set(s, flow_signal(&bf.inst, "count"), bf.count as f64)?;
            bf.full_seen = bf.capacity > 0 && bf.on.len() >= bf.capacity;
        }
        let batch: Vec<(&str, f64)> = inputs.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        s.set_inputs(&batch).map_err(|e| format!("material flow: {e}"))?;
        // (those taken out let go, once the outputs had them: a run that goes on for days keeps
        // only the workpieces under way)
        for id in out {
            self.sizes.remove(&id);
            self.kinds.remove(&id);
            self.class_of.remove(&id);
            self.contents.remove(&id);
            self.tags.remove(&id);
            self.joined.remove(&id);
            self.joined.values_mut().for_each(|v| v.retain(|x| x.1 != id));
            self.stations.iter_mut().for_each(|st| _ = st.taken.remove(&id));
            self.buffers.iter_mut().for_each(|bf| _ = (bf.taken.remove(&id), bf.left.remove(&id)));
            self.stoppers.iter_mut().for_each(|sp| _ = sp.taken.remove(&id));
            self.fillers.iter_mut().for_each(|fl| _ = fl.taken.remove(&id));
        }
        Ok(())
    }

    fn started(&self, from_snapshot: bool) -> Vec<String> {
        // (a snapshot holds no workpieces: from its time the belts are empty and the counts start at 0)
        let n = |k: usize, one: &str| format!("{k} {one}{}", if k == 1 { "" } else { "s" });
        let more = [(self.stations.len(), "station"), (self.buffers.len(), "buffer"), (self.stoppers.len(), "stopper"), (self.pools.iter().map(|p| p.count).sum::<usize>(), "worker"), (self.fillers.len(), "filler"), (self.movers.iter().filter(|m| m.cylinder).map(|m| &m.inst).collect::<std::collections::HashSet<_>>().len(), "cylinder"), (self.movers.iter().filter(|m| !m.cylinder).map(|m| &m.inst).chain(self.grippers.iter().map(|g| &g.inst)).collect::<std::collections::HashSet<_>>().len(), "machine part")].iter().filter(|x| x.0 > 0).map(|x| format!(", {}", n(x.0, x.1))).collect::<String>();
        let mut said = vec![format!("material flow: Rapier, {}, {}{more}, steps of {} ms{}", n(self.belts.len(), "belt"), n(self.sources.len(), "source"), num((H * 1e4).round() / 10.0), if from_snapshot { ", from the snapshot's time with no workpieces, its counts from 0" } else { "" })];
        said.extend(self.notes.iter().cloned());
        said
    }

    fn finish(&mut self) -> Vec<String> {
        let lost = if self.lost > 0 { format!(", {} fell off", self.lost) } else { String::new() } + &if self.set_on > 0 { format!(", {} set on others", self.set_on) } else { String::new() };
        let let_go = self.sources.iter().map(|x| x.count).sum::<u64>();
        let stats = self.stats();
        let mut said = vec![format!("material flow: {let_go} workpiece{} let go, {} on their way at the end{lost}", if let_go == 1 { "" } else { "s" }, self.workpieces)];
        // (a table a workpiece held: where it stood)
        for d in self.drives.iter().filter(|d| d.times > 0) {
            said.push(format!("material flow: {} held by a workpiece {} time{} from {} s on, a part it carries {:.1} mm in it: it stood, as at its torque limit (its Blocked)", d.inst, d.times, if d.times == 1 { "" } else { "s" }, num((d.first.unwrap_or(0.0) * 10.0).round() / 10.0), d.deepest * 1000.0));
        }
        // (workpieces the physics let into parts: a queue pressing too hard, a drive turning on one held)
        // (said where a part was deeper than DEEP for LASTS steps or more: a moment's depth, one step's, is a
        // contact's give at an impact or where it is measured across the seam of two of a part's convex pieces)
        if self.deep.values().any(|x| x.2 >= LASTS) {
            let mut parts: Vec<_> = self.deep.iter().filter(|x| x.1 .2 >= LASTS).collect();
            parts.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
            said.push(format!("material flow: workpieces into parts deeper than {} mm: {}", DEEP * 1000.0, parts.iter().map(|(k, x)| format!("{k} {:.1} mm at {} s ({} steps)", x.0 * 1000.0, num((x.1 * 10.0).round() / 10.0), x.2)).collect::<Vec<_>>().join(", ")));
        }
        said.extend(self.unmeasured.iter().map(|k| format!("material flow: {} has no Volume (a number, ml): it held all a filler gave it, as a cube does", self.classes[*k as usize - 1].name)));
        // (a long run's record: the 3D view shows its workpieces from then on, the plots all of it)
        if let Some(t) = self.record_from {
            said.push(format!("material flow: the 3D view's record of the workpieces keeps 200 000 steps or 2 million workpieces' places, from {} s on", num((t * 10.0).round() / 10.0)));
        }
        // (a run that ended before its warm-up did: its statistics all 0, said, not taken for a plant that did nothing)
        if self.base.is_none() {
            said.push(format!("material flow: the run ended before its warm-up did ({} s): no statistics", num(self.from)));
        }
        said.push(format!("material flow from {} s on: throughput {} per hour, lead time {}, work in progress {} on average", num(self.from), num((stats["throughput_per_hour"].as_f64().unwrap_or(0.0) * 10.0).round() / 10.0),
            stats["lead_time"]["mean"].as_f64().map_or("none".to_string(), |m| format!("{} s on average ({} workpieces)", num((m * 1000.0).round() / 1000.0), self.leads.len())), num((stats["work_in_progress"].as_f64().unwrap_or(0.0) * 100.0).round() / 100.0)));
        // (each station's shares of the time)
        let pc = |v: &serde_json::Value| format!("{} %", num((v.as_f64().unwrap_or(0.0) * 1000.0).round() / 10.0));
        for (inst, st) in stats["stations"].as_object().into_iter().flatten() {
            // (its setup only where it has one)
            let setup = if st["setup"].as_f64().unwrap_or(0.0) > 0.0 { format!(", setting up {}", pc(&st["setup"])) } else { String::new() }
                + &if st["waiting"].as_f64().unwrap_or(0.0) > 0.0 { format!(", waiting for a worker {}", pc(&st["waiting"])) } else { String::new() };
            said.push(format!("material flow, station {inst}: {} finished; busy {}{setup}, blocked {}, starved {}, down {}", st["finished"], pc(&st["busy"]), pc(&st["blocked"]), pc(&st["starved"]), pc(&st["down"])));
        }
        for (inst, w) in stats["workers"].as_object().into_iter().flatten() {
            said.push(format!("material flow, workers {inst}: {} of them, at work {} of the time on average", w["count"], pc(&w["utilization"])));
        }
        for (inst, bf) in stats["buffers"].as_object().into_iter().flatten() {
            let dwell = bf["dwell_time"]["mean"].as_f64().map_or("none left it".to_string(), |m| format!("{} s on it on average", num((m * 1000.0).round() / 1000.0)));
            said.push(format!("material flow, buffer {inst}: {} left it; {} on it on average, at most {}, full {}; {dwell}", bf["passed"], num((bf["level"].as_f64().unwrap_or(0.0) * 100.0).round() / 100.0), bf["max_level"], pc(&bf["full"])));
        }
        keep_stats(self.run, stats);
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part's look by its path, else by its array's asked once, at any level (fabelica#41).
    #[test]
    fn a_part_finds_its_look() {
        let shapes: Vec<Shaped> = ["line[1].belt", "c[].line[2].belt", "row[]"].iter().map(|i| Shaped { inst: i.to_string(), ..Default::default() }).collect();
        let of = |inst: &str| shaped(&shapes, inst).map(|s| s.inst.as_str());
        assert_eq!(of("line[1].belt"), Some("line[1].belt"));
        assert_eq!(of("line[2].belt"), None);
        assert_eq!(of("c[3].line[2].belt"), Some("c[].line[2].belt"));
        assert_eq!(of("c[3].line[1].belt"), None);
        assert_eq!(of("row[2,1]"), Some("row[]"));
        assert_eq!(of("rows[1]"), None);
    }
}
