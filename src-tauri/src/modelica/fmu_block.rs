//! FMU blocks: an FMU in the diagram's folder (`<Class>.fmu`, FMI 2.0 or 3.0 for co-simulation) as
//! a block, its inputs and outputs the block's connectors and its parameters the block's
//! ([`read_fmu`]); a run steps it by its own code beside the model, one DoStep for each of the
//! run's steps ([`FmuSide`], a [`Side`] as the SPICE and MCU blocks are).

use super::cosim::Side;
use super::fmu::Fmi;
use super::*;
use std::ffi::{c_char, c_int, c_void, CStr, CString};

/// A variable's type in the FMU: what it is set and got as.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ty {
    F64,
    F32,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    Bool,
}

/// FMI 3.0's element of each type, the name of its functions (fmi3SetFloat64), in [`Ty`]'s order.
const TYPES3: [(&str, Ty); 11] = [("Float64", Ty::F64), ("Float32", Ty::F32), ("Int8", Ty::I8), ("UInt8", Ty::U8), ("Int16", Ty::I16), ("UInt16", Ty::U16), ("Int32", Ty::I32), ("UInt32", Ty::U32), ("Int64", Ty::I64), ("UInt64", Ty::U64), ("Boolean", Ty::Bool)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Causality {
    Input,
    Output,
    Parameter,
}

/// A variable of an FMU that its block has: an input, an output or a parameter.
#[derive(Clone, Debug)]
pub struct FmuVar {
    /// its name in the FMU
    pub name: String,
    /// its name as the block's connector or parameter, a Modelica name (`a.b` and `a[1]` as `a_b`, `a_1_`)
    pub port: String,
    pub vr: u32,
    pub ty: Ty,
    pub causality: Causality,
    pub start: Option<f64>,
    pub unit: Option<String>,
    pub description: Option<String>,
}

/// What an FMU's modelDescription.xml says of it as a block.
#[derive(Clone, Debug)]
pub struct FmuSpec {
    pub fmi: Fmi,
    /// its co-simulation's modelIdentifier: its library's name
    pub id: String,
    /// its guid (FMI 2.0), its instantiationToken (3.0)
    pub token: String,
    pub vars: Vec<FmuVar>,
    /// what makes it no block that runs (no co-simulation, a description that does not read): said by its run
    pub error: Option<String>,
    /// its inputs, outputs and parameters the block has not (arrays, strings, a name taken twice): said by its run
    pub left: Vec<String>,
    /// canHandleVariableCommunicationStepSize: false (the standard's default), each step the first's
    pub variable_step: bool,
}

impl FmuSpec {
    pub fn var(&self, port: &str) -> Option<&FmuVar> {
        self.vars.iter().find(|v| v.port == port)
    }
}

/// The run's variable of FMU block `inst`'s parameter `p`, bound to it: `fmupar__<inst>__<p>`.
pub(super) fn parameter(inst: &str, p: &str) -> String {
    format!("fmupar__{inst}__{p}")
}

/// An FMU's name as a Modelica name: what is no letter, digit or `_` a `_`, a `v` before a first
/// character that is no letter.
fn modelica_name(n: &str) -> String {
    let s: String = n.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if s.starts_with(|c: char| c.is_ascii_alphabetic()) { s } else { format!("v{s}") }
}

/// A modelDescription.xml as a block: its co-simulation's identifier, its inputs, outputs and parameters.
pub(super) fn description(xml: &str) -> Result<FmuSpec, String> {
    use quick_xml::events::Event;
    let attrs = |e: &quick_xml::events::BytesStart| -> Vec<(String, String)> {
        e.attributes().flatten().map(|a| (a.key.as_ref().to_string(), a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map(|v| v.into_owned()).unwrap_or_default())).collect()
    };
    let get = |a: &[(String, String)], k: &str| a.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let mut spec = FmuSpec { fmi: Fmi::Two, id: String::new(), token: String::new(), vars: vec![], error: None, left: vec![], variable_step: false };
    let (mut version, mut cs, mut in_vars, mut depth) = (None, false, false, 0usize);
    // (the variable being read: its element and attributes, an FMI 2.0 type element's, whether it has dimensions)
    let mut cur: Option<(String, Vec<(String, String)>, Option<(String, Vec<(String, String)>)>, bool)> = None;
    let mut r = quick_xml::Reader::from_str(xml);
    loop {
        let event = r.read_event().map_err(|e| format!("modelDescription.xml: {e}"))?;
        let (e, empty) = match &event {
            Event::Start(e) => (Some(e), false),
            Event::Empty(e) => (Some(e), true),
            Event::End(e) => {
                if in_vars {
                    if e.name().as_ref() == "ModelVariables" && depth == 0 {
                        in_vars = false;
                    } else {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            if let Some(c) = cur.take() {
                                take(&mut spec, c);
                            }
                        }
                    }
                }
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        let Some(e) = e else { continue };
        let name = e.name().as_ref().to_string();
        let a = attrs(e);
        match name.as_str() {
            "fmiModelDescription" => {
                version = get(&a, "fmiVersion");
                spec.token = get(&a, "guid").or_else(|| get(&a, "instantiationToken")).unwrap_or_default();
            }
            "CoSimulation" if !in_vars => {
                cs = true;
                spec.id = get(&a, "modelIdentifier").unwrap_or_default();
                spec.variable_step = get(&a, "canHandleVariableCommunicationStepSize").as_deref() == Some("true");
            }
            "ModelVariables" if !in_vars => in_vars = !empty,
            _ if in_vars && depth == 0 => {
                cur = Some((name, a, None, false));
                if empty {
                    if let Some(c) = cur.take() {
                        take(&mut spec, c);
                    }
                } else {
                    depth = 1;
                }
            }
            _ if in_vars => {
                if let Some(c) = cur.as_mut() {
                    match name.as_str() {
                        "Dimension" => c.3 = true,
                        "Real" | "Integer" | "Boolean" | "Enumeration" | "String" if c.0 == "ScalarVariable" && depth == 1 => c.2 = Some((name, a)),
                        _ => {}
                    }
                }
                if !empty {
                    depth += 1;
                }
            }
            _ => {}
        }
    }
    spec.fmi = match version.as_deref() {
        Some("2.0") => Fmi::Two,
        Some(v) if v.starts_with("3.") => Fmi::Three,
        Some(v) => return Err(format!("FMI {v}: an FMU block takes FMI 2.0 and 3.0")),
        None => return Err("modelDescription.xml without fmiVersion".into()),
    };
    if !cs {
        return Err("it is for model exchange only: an FMU block runs an FMU for co-simulation".into());
    }
    if spec.id.is_empty() {
        return Err("its CoSimulation has no modelIdentifier".into());
    }
    // (a C identifier, as the standard has it: the library's file name, never a path)
    if !super::fmu::c_identifier(&spec.id) {
        return Err(format!("its modelIdentifier {:?} is no C identifier", spec.id));
    }
    Ok(spec)
}

/// A variable read from the description into `spec`, if the block has it.
fn take(spec: &mut FmuSpec, (element, a, typed, array): (String, Vec<(String, String)>, Option<(String, Vec<(String, String)>)>, bool)) {
    let get = |a: &[(String, String)], k: &str| a.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let causality = match (get(&a, "causality").as_deref(), get(&a, "variability").as_deref()) {
        (Some("input"), _) => Causality::Input,
        (Some("output"), _) => Causality::Output,
        (Some("parameter"), v) if v != Some("constant") => Causality::Parameter,
        _ => return,
    };
    let name = get(&a, "name").unwrap_or_default();
    // (FMI 2.0's type an element inside the variable's, its start and unit there; 3.0's the variable's element)
    let (ty_name, ta) = match typed {
        Some((t, ta)) if element == "ScalarVariable" => (t, ta),
        _ if element == "ScalarVariable" => return spec.left.push(format!("{name} (no type)")),
        _ => (element.clone(), a.clone()),
    };
    let ty = match ty_name.as_str() {
        "Real" => Ty::F64,
        // (FMI 2.0's Integer and Enumeration an int, 3.0's Enumeration an Int64)
        "Integer" => Ty::I32,
        "Enumeration" if element == "ScalarVariable" => Ty::I32,
        "Enumeration" => Ty::I64,
        "Boolean" => Ty::Bool,
        t => match TYPES3.iter().find(|x| x.0 == t) {
            Some(x) => x.1,
            None => return spec.left.push(format!("{name} ({t})")),
        },
    };
    if array {
        return spec.left.push(format!("{name} (an array)"));
    }
    let Some(vr) = get(&a, "valueReference").and_then(|v| v.trim().parse::<u32>().ok()) else {
        return spec.left.push(format!("{name} (no valueReference)"));
    };
    let port = port_name(&modelica_name(&name));
    // (a name taken twice, `a.b` and `a_b`; or one the block has itself, an output's `<out>_spice`)
    let spice = |p: &str| format!("{p}_spice");
    if spec.vars.iter().any(|v| v.port == port || spice(&v.port) == port || (causality == Causality::Output && v.port == spice(&port))) {
        return spec.left.push(format!("{name} (its name {port} is another's)"));
    }
    let start = get(&ta, "start").and_then(|s| match s.trim() {
        "true" => Some(1.0),
        "false" => Some(0.0),
        s => s.parse::<f64>().ok(),
    });
    // (INF or NaN, as xs:double has them, no value a Modelica text writes: a parameter so left to the
    // FMU, its own start its value; an input or output without a start)
    if start.is_some_and(|x| !x.is_finite()) && causality == Causality::Parameter {
        return spec.left.push(format!("{name} (its start {}: the FMU's own)", get(&ta, "start").unwrap_or_default().trim()));
    }
    let start = start.filter(|x| x.is_finite());
    spec.vars.push(FmuVar { name, port, vr, ty, causality, start, unit: get(&ta, "unit").filter(|u| !u.is_empty()), description: get(&a, "description").filter(|d| !d.is_empty()) });
}

/// An FMU of a diagram's folder as a block, if its name can be a Modelica class's; one whose
/// description does not read is a block too, without connectors, its run saying why. Kept while its
/// modification time and size stay (a folder is asked at every request of the library).
// ponytail: every FMU ever asked for stays in memory, its description's, as spice_block keeps its schematics
pub(super) fn read_fmu(path: &std::path::Path) -> Option<SpiceBlock> {
    type Blocks = std::collections::HashMap<std::path::PathBuf, ((std::time::SystemTime, u64), Option<SpiceBlock>)>;
    static BLOCKS: std::sync::OnceLock<Mutex<Blocks>> = std::sync::OnceLock::new();
    let class = path.file_stem()?.to_str()?.to_string();
    if !class.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) || !class.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    // (its time and its size: one copied over it with its time kept, `cp -p`, an archive's, is another)
    let when = std::fs::metadata(path).and_then(|m| Ok((m.modified()?, m.len()))).ok()?;
    let cache = BLOCKS.get_or_init(Default::default);
    if let Some((t, b)) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
        if *t == when {
            return b.clone();
        }
    }
    let read = (|| {
        let mut z = zip::ZipArchive::new(std::fs::File::open(path).map_err(|e| e.to_string())?).map_err(|e| format!("no FMU (no zip archive): {e}"))?;
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut z.by_name("modelDescription.xml").map_err(|_| "no FMU: no modelDescription.xml in it".to_string())?, &mut xml).map_err(|e| format!("modelDescription.xml: {e}"))?;
        description(&xml)
    })();
    let spec = read.unwrap_or_else(|e| FmuSpec { fmi: Fmi::Two, id: String::new(), token: String::new(), vars: vec![], error: Some(e), left: vec![], variable_step: false });
    let ports = |c: Causality| spec.vars.iter().filter(|v| v.causality == c).map(|v| v.port.clone()).collect::<Vec<_>>();
    let b = Some(SpiceBlock { class, path: path.to_path_buf(), ins: ports(Causality::Input), outs: ports(Causality::Output), mcu: None, fmu: Some(spec) });
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_path_buf(), (when, b.clone()));
    b
}

/// A Modelica string's text: its quotes and backslashes escaped.
fn quoted(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

/// The Modelica class that stands for an FMU block: its parameters, its connectors (a Boolean one
/// for a Boolean variable, a Real one for the others), for each output an input the co-simulation
/// feeds (`<out>_spice`).
pub(super) fn stub(b: &SpiceBlock, f: &FmuSpec) -> String {
    let y = |k: usize, n: usize| 20 * (n as i32 - 1) - 40 * k as i32;
    let file = b.path.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
    let version = if f.fmi == Fmi::Two { "2.0" } else { "3.0" };
    let mut s = format!("model {} \"FMU block {}: FMI {version}, co-simulation\"\n", b.class, quoted(&file));
    // (an input's start too: the value an open one is given, the FMU's own, as an enumeration has no 0)
    let unit = |v: &FmuVar| v.unit.as_ref().filter(|_| matches!(v.ty, Ty::F64 | Ty::F32)).map_or(String::new(), |u| format!("(unit = \"{}\")", quoted(u)));
    let unit_start = |v: &FmuVar| {
        let start = v.start.map(|x| if v.ty == Ty::Bool { (x > 0.5).to_string() } else { format!("{x:?}") });
        match (unit(v), start) {
            (u, None) => u,
            (u, Some(x)) if u.is_empty() => format!("(start = {x})"),
            (u, Some(x)) => format!("{}, start = {x})", &u[..u.len() - 1]),
        }
    };
    let said = |v: &FmuVar| quoted(&match &v.description {
        Some(d) if v.port != v.name => format!("{d} ({})", v.name),
        Some(d) => d.clone(),
        None if v.port != v.name => v.name.clone(),
        None => String::new(),
    });
    for v in f.vars.iter().filter(|v| v.causality == Causality::Parameter) {
        let x = v.start.unwrap_or(0.0);
        let (ty, value) = match v.ty {
            Ty::Bool => ("Boolean", (x > 0.5).to_string()),
            Ty::F64 | Ty::F32 => ("Real", format!("{x:?}")),
            _ => ("Integer", format!("{}", x.round() as i64)),
        };
        s += &format!("  parameter {ty} {}{} = {value} \"{}\";\n", v.port, unit(v), said(v));
    }
    let kind = |v: &FmuVar, dir: &str| format!("Fabelica.Interfaces.{}{dir}", if v.ty == Ty::Bool { "Boolean" } else { "Real" });
    let mut texts = String::new();
    for (k, v) in f.vars.iter().filter(|v| v.causality == Causality::Input).enumerate() {
        let y = y(k, b.ins.len());
        s += &format!("  {} {}{} \"{}\" annotation(Placement(transformation(extent = {{{{-120, {}}}, {{-100, {}}}}})));\n", kind(v, "Input"), v.port, unit_start(v), said(v), y - 10, y + 10);
        // (a line of 14 units: an FMU's names are longer than a schematic's port labels, and a block's
        // inputs and outputs share a row)
        texts += &format!(", Text(extent = {{{{-95, {}}}, {{-5, {}}}}}, textString = \"{}\", horizontalAlignment = TextAlignment.Left)", y + 7, y - 7, v.port);
    }
    for (k, v) in f.vars.iter().filter(|v| v.causality == Causality::Output).enumerate() {
        let y = y(k, b.outs.len());
        s += &format!("  {} {}{} \"{}\" annotation(Placement(transformation(extent = {{{{100, {}}}, {{120, {}}}}})));\n  Fabelica.Interfaces.RealInput {}_spice \"from the FMU\";\n", kind(v, "Output"), v.port, unit(v), said(v), y - 10, y + 10, v.port);
        texts += &format!(", Text(extent = {{{{5, {}}}, {{95, {}}}}}, textString = \"{}\", horizontalAlignment = TextAlignment.Right)", y + 7, y - 7, v.port);
    }
    s += "equation\n";
    for v in f.vars.iter().filter(|v| v.causality == Causality::Output) {
        s += &format!("  {0} = {0}_spice{1};\n", v.port, if v.ty == Ty::Bool { " > 0.5" } else { "" });
    }
    s + &format!("  annotation(Icon(graphics = {{Rectangle(extent = {{{{-100, 100}}, {{100, -100}}}}, lineColor = {{14, 116, 144}}, fillColor = {{236, 247, 250}}, fillPattern = FillPattern.Solid, lineThickness = 0.5), Text(extent = {{{{-150, 150}}, {{150, 110}}}}, textString = \"%name\"), Text(extent = {{{{-90, -60}}, {{90, -95}}}}, textString = \"FMU\", textColor = {{14, 116, 144}}){texts}}}));\nend {};\n", b.class)
}

// ---- the co-simulation: an FMU's library, called through FMI's C functions ----

unsafe extern "C" {
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

/// What an instance's FMU said through its logger: its lines, the latest last.
type Heard = Mutex<Vec<String>>;

fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

fn status(s: c_int) -> &'static str {
    ["OK", "Warning", "Discard", "Error", "Fatal", "Pending"].get(s as usize).copied().unwrap_or("an unknown status")
}

// (FMI 2.0's logger is variadic: one with only the fixed arguments reads them where a variadic call
// puts them, on the platforms fabelica runs on)
// ponytail: a message's printf arguments are not filled in ("%s" stays), C variadics are not stable Rust
unsafe extern "C" fn log2(env: *mut c_void, _instance: *const c_char, st: c_int, category: *const c_char, message: *const c_char) {
    if let Some(h) = unsafe { (env as *const Heard).as_ref() } {
        h.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{}{}: {}", status(st), Some(text(category)).filter(|c| !c.is_empty()).map_or(String::new(), |c| format!(" [{c}]")), text(message)));
    }
}

unsafe extern "C" fn log3(env: *mut c_void, st: c_int, category: *const c_char, message: *const c_char) {
    unsafe { log2(env, std::ptr::null(), st, category, message) }
}

#[repr(C)]
struct Callbacks2 {
    logger: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *const c_char, *const c_char),
    allocate: unsafe extern "C" fn(usize, usize) -> *mut c_void,
    free: unsafe extern "C" fn(*mut c_void),
    step_finished: *const c_void,
    env: *mut c_void,
}

type Comp = *mut c_void;

/// FMI 2.0's functions a co-simulation calls.
struct Api2 {
    instantiate: unsafe extern "C" fn(*const c_char, c_int, *const c_char, *const c_char, *const Callbacks2, c_int, c_int) -> Comp,
    free: unsafe extern "C" fn(Comp),
    setup: unsafe extern "C" fn(Comp, c_int, f64, f64, c_int, f64) -> c_int,
    enter: unsafe extern "C" fn(Comp) -> c_int,
    exit: unsafe extern "C" fn(Comp) -> c_int,
    terminate: unsafe extern "C" fn(Comp) -> c_int,
    do_step: unsafe extern "C" fn(Comp, f64, f64, c_int) -> c_int,
    set_real: unsafe extern "C" fn(Comp, *const u32, usize, *const f64) -> c_int,
    set_int: unsafe extern "C" fn(Comp, *const u32, usize, *const c_int) -> c_int,
    set_bool: unsafe extern "C" fn(Comp, *const u32, usize, *const c_int) -> c_int,
    get_real: unsafe extern "C" fn(Comp, *const u32, usize, *mut f64) -> c_int,
    get_int: unsafe extern "C" fn(Comp, *const u32, usize, *mut c_int) -> c_int,
    get_bool: unsafe extern "C" fn(Comp, *const u32, usize, *mut c_int) -> c_int,
    /// (after a step's Discard: whether the FMU ended the run, fmi2Terminated, and when, fmi2LastSuccessfulTime)
    bool_status: Option<unsafe extern "C" fn(Comp, c_int, *mut c_int) -> c_int>,
    real_status: Option<unsafe extern "C" fn(Comp, c_int, *mut f64) -> c_int>,
}

/// FMI 3.0's functions a co-simulation calls; each type's setter and getter by [`TYPES3`]'s order
/// (one the library has not: null, an error if a variable of that type is set).
struct Api3 {
    instantiate: unsafe extern "C" fn(*const c_char, *const c_char, *const c_char, bool, bool, bool, bool, *const u32, usize, *mut c_void, unsafe extern "C" fn(*mut c_void, c_int, *const c_char, *const c_char), *const c_void) -> Comp,
    free: unsafe extern "C" fn(Comp),
    enter: unsafe extern "C" fn(Comp, bool, f64, f64, bool, f64) -> c_int,
    exit: unsafe extern "C" fn(Comp) -> c_int,
    terminate: unsafe extern "C" fn(Comp) -> c_int,
    do_step: unsafe extern "C" fn(Comp, f64, f64, bool, *mut bool, *mut bool, *mut bool, *mut f64) -> c_int,
    set: [*const c_void; 11],
    get: [*const c_void; 11],
}

enum Api {
    Two(Api2),
    Three(Api3),
}

/// A function of the library, by its name.
unsafe fn sym<T: Copy>(lib: &libloading::Library, name: &str) -> Result<T, String> {
    unsafe { lib.get::<T>(name.as_bytes()) }.map(|s| *s).map_err(|e| format!("{name}: {e}"))
}

impl Api {
    fn load(lib: &libloading::Library, fmi: Fmi) -> Result<Api, String> {
        unsafe {
            Ok(match fmi {
                Fmi::Two => Api::Two(Api2 {
                    instantiate: sym(lib, "fmi2Instantiate")?,
                    free: sym(lib, "fmi2FreeInstance")?,
                    setup: sym(lib, "fmi2SetupExperiment")?,
                    enter: sym(lib, "fmi2EnterInitializationMode")?,
                    exit: sym(lib, "fmi2ExitInitializationMode")?,
                    terminate: sym(lib, "fmi2Terminate")?,
                    do_step: sym(lib, "fmi2DoStep")?,
                    set_real: sym(lib, "fmi2SetReal")?,
                    set_int: sym(lib, "fmi2SetInteger")?,
                    set_bool: sym(lib, "fmi2SetBoolean")?,
                    get_real: sym(lib, "fmi2GetReal")?,
                    get_int: sym(lib, "fmi2GetInteger")?,
                    get_bool: sym(lib, "fmi2GetBoolean")?,
                    bool_status: sym(lib, "fmi2GetBooleanStatus").ok(),
                    real_status: sym(lib, "fmi2GetRealStatus").ok(),
                }),
                Fmi::Three => Api::Three(Api3 {
                    instantiate: sym(lib, "fmi3InstantiateCoSimulation")?,
                    free: sym(lib, "fmi3FreeInstance")?,
                    enter: sym(lib, "fmi3EnterInitializationMode")?,
                    exit: sym(lib, "fmi3ExitInitializationMode")?,
                    terminate: sym(lib, "fmi3Terminate")?,
                    do_step: sym(lib, "fmi3DoStep")?,
                    set: TYPES3.map(|(t, _)| sym::<*const c_void>(lib, &format!("fmi3Set{t}")).unwrap_or(std::ptr::null())),
                    get: TYPES3.map(|(t, _)| sym::<*const c_void>(lib, &format!("fmi3Get{t}")).unwrap_or(std::ptr::null())),
                }),
            })
        }
    }
}

/// A file's URI, as FMI 2.0 gives an FMU its resources: `file:///…`, what is not plain percent-encoded.
fn file_uri(p: &std::path::Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let enc: String = s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    if enc.starts_with('/') { format!("file://{enc}") } else { format!("file:///{enc}") }
}

/// An FMU block's instance in a run: its FMU unpacked into a folder of its own, its library loaded
/// from there (a library of its own: an FMU that runs once per process runs in two blocks), its
/// instance; all of it let go when it goes.
struct Instance {
    inst: String,
    file: String,
    spec: FmuSpec,
    api: Api,
    c: Comp,
    /// the FMU's time: its last communication point
    t: f64,
    /// initialized: terminated when it goes
    up: bool,
    /// a call answered Error (no Terminate then) or Fatal (no call at all then)
    failed: Option<c_int>,
    /// the time the FMU ended the run at (terminateSimulation): its outputs there the model's last step's
    ended: Option<(f64, String)>,
    /// its first step's size: one that cannot vary it takes no shorter one
    first_step: Option<f64>,
    heard: Box<Heard>,
    _callbacks: Option<Box<Callbacks2>>,
    lib: Option<libloading::Library>,
    dir: std::path::PathBuf,
    /// compiled here from its sources, no binary for this computer in it
    compiled: bool,
}

impl Drop for Instance {
    fn drop(&mut self) {
        if !self.c.is_null() && self.failed != Some(4) {
            unsafe {
                match &self.api {
                    Api::Two(f) => {
                        if self.up && self.failed.is_none() {
                            (f.terminate)(self.c);
                        }
                        (f.free)(self.c);
                    }
                    Api::Three(f) => {
                        if self.up && self.failed.is_none() {
                            (f.terminate)(self.c);
                        }
                        (f.free)(self.c);
                    }
                }
            }
        }
        // (its library unloaded, then its folder: Windows deletes no library in use)
        self.lib.take();
        _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Instance {
    /// Block `inst`'s FMU unpacked into a folder of the run's, its library loaded (compiled from its
    /// sources where it has no binary for this computer), instantiated for co-simulation.
    /// `compiling(true)` while its sources compile (the watchdog not on a compiler's minutes), then false.
    fn new(inst: &str, b: &SpiceBlock, run: u64, compiling: &dyn Fn(bool)) -> Result<Instance, String> {
        let spec = b.fmu.clone().ok_or("no FMU block")?;
        if let Some(e) = &spec.error {
            return Err(e.clone());
        }
        // (a folder of its own, made now: one that is there already, someone else's in a shared temp folder,
        // is not taken, the library it holds not loaded from a folder another can write to)
        let dir = std::env::temp_dir().join(format!("fabelica-fmu-{}-{run}-{inst}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
        std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let (lib, api, compiled) = match Self::load(b, &spec, &dir, compiling) {
            Ok(x) => x,
            Err(e) => {
                _ = std::fs::remove_dir_all(&dir);
                return Err(e);
            }
        };
        let file = b.path.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let mut me = Instance { inst: inst.into(), file, spec, api, c: std::ptr::null_mut(), t: 0.0, up: false, failed: None, ended: None, first_step: None, heard: Box::default(), _callbacks: None, lib: Some(lib), dir, compiled };
        let cstr = |s: &str| CString::new(s).map_err(|_| format!("{s}: a NUL in it"));
        let (name, token) = (cstr(inst)?, cstr(&me.spec.token)?);
        let env = &*me.heard as *const Heard as *mut c_void;
        let resources = me.dir.join("resources");
        me.c = match &me.api {
            Api::Two(f) => {
                let cb = Box::new(Callbacks2 { logger: log2, allocate: calloc, free, step_finished: std::ptr::null(), env });
                // (with its trailing slash, as FMI 3.0's path has it: an FMU that appends a file's name finds it)
                let uri = cstr(&format!("{}/", file_uri(&resources)))?;
                let c = unsafe { (f.instantiate)(name.as_ptr(), 1, token.as_ptr(), uri.as_ptr(), &*cb, 0, 0) };
                // (the FMU may keep the callbacks' address: kept as long as it is)
                me._callbacks = Some(cb);
                c
            }
            Api::Three(f) => {
                let path = cstr(&format!("{}{}", resources.display(), std::path::MAIN_SEPARATOR))?;
                unsafe { (f.instantiate)(name.as_ptr(), token.as_ptr(), path.as_ptr(), false, false, false, false, std::ptr::null(), 0, env, log3, std::ptr::null()) }
            }
        };
        if me.c.is_null() {
            return Err(format!("it was not instantiated{}", me.last()));
        }
        Ok(me)
    }

    /// The FMU unpacked into `dir`, its library for this computer loaded: its own, or compiled from
    /// its sources (as the FMU export builds one) where it has none.
    fn load(b: &SpiceBlock, spec: &FmuSpec, dir: &std::path::Path, compiling: &dyn Fn(bool)) -> Result<(libloading::Library, Api, bool), String> {
        let file = b.path.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let mut z = zip::ZipArchive::new(std::fs::File::open(&b.path).map_err(|e| format!("{}: {e}", b.path.display()))?).map_err(|e| format!("{file}: {e}"))?;
        z.extract(dir).map_err(|e| format!("{file} unpacked: {e}"))?;
        let ext = super::fmu::library_extension();
        let platforms = spec.fmi.platforms(false);
        let at = |p: &str| dir.join("binaries").join(p).join(format!("{}.{ext}", spec.id));
        let names: Vec<String> = (0..z.len()).filter_map(|k| z.by_index(k).ok().and_then(|e| e.name().ok().map(|n| n.into_owned()))).collect();
        let open = |f: &std::path::Path| -> Result<libloading::Library, String> {
            #[cfg(windows)]
            let lib = unsafe { libloading::os::windows::Library::load_with_flags(f, libloading::os::windows::LOAD_WITH_ALTERED_SEARCH_PATH) }.map(libloading::Library::from);
            #[cfg(not(windows))]
            let lib = unsafe { libloading::Library::new(f) };
            lib.map_err(|e| format!("its library {}: {e}", f.strip_prefix(dir).unwrap_or(f).display()))
        };
        // (each platform folder's library there tried in turn: FMI 2.0's darwin64 may hold Intel's code
        // alone, on Apple silicon; none that loads, its sources compiled where it has them)
        let mut tried = vec![];
        for f in platforms.iter().map(|p| at(p)).filter(|f| f.is_file()) {
            // (one that opens but lacks a function of the standard's, built for a static link: not
            // this computer's either)
            match open(&f).and_then(|lib| Api::load(&lib, spec.fmi).map(|api| (lib, api))) {
                Ok((lib, api)) => return Ok((lib, api, false)),
                Err(e) => tried.push(e),
            }
        }
        let none = || if tried.is_empty() { format!("it has no binary for this computer ({})", platforms.join(", ")) } else { tried.join("; ") };
        if !names.iter().any(|n| n.starts_with("sources/") && n.ends_with(".c")) {
            let has: std::collections::BTreeSet<&str> = names.iter().filter_map(|n| n.strip_prefix("binaries/")?.split('/').next().filter(|p| !p.is_empty())).collect();
            return Err(format!("{} and no sources{}", none(), if has.is_empty() || !tried.is_empty() { String::new() } else { format!("; it has binaries for {}", has.into_iter().collect::<Vec<_>>().join(", ")) }));
        }
        let mut files = vec![];
        // (a folder's own entry, `sources/`, as most zip tools write one: no file to compile)
        for n in names.iter().filter(|n| !n.ends_with('/')) {
            let mut e = z.by_name(n).map_err(|e| e.to_string())?;
            let mut bytes = vec![];
            std::io::Read::read_to_end(&mut e, &mut bytes).map_err(|e| e.to_string())?;
            files.push((n.clone(), bytes));
        }
        compiling(true);
        let built = super::fmu::built(&files, &spec.id, spec.fmi, None);
        compiling(false);
        let (bytes, _, _) = built.map_err(|e| format!("{}, and its sources did not compile: {e}", none()))?;
        // (beside its own, not over one tried: a library that did not fit may still be mapped)
        let f = dir.join("built").join(format!("{}.{ext}", spec.id));
        std::fs::create_dir_all(f.parent().unwrap_or(dir)).and_then(|()| std::fs::write(&f, bytes)).map_err(|e| format!("{}: {e}", f.display()))?;
        let lib = open(&f)?;
        let api = Api::load(&lib, spec.fmi)?;
        Ok((lib, api, true))
    }

    /// The FMU's last message, as said after an error: `: <message>`, or nothing.
    fn last(&self) -> String {
        self.heard.lock().unwrap_or_else(|e| e.into_inner()).last().map_or(String::new(), |m| format!(" ({m})"))
    }

    /// A call's status: Error and Fatal said, with the FMU's last message, and kept (what is called
    /// when it goes); Discard and Pending said.
    fn ok(&mut self, what: &str, st: c_int) -> Result<(), String> {
        if st <= 1 {
            return Ok(());
        }
        if st == 3 || st == 4 {
            self.failed = Some(st);
        }
        Err(format!("{what}: {}{}", status(st), self.last()))
    }

    fn set(&mut self, v: &FmuVar, x: f64) -> Result<(), String> {
        let (c, vr) = (self.c, v.vr);
        let st = match &self.api {
            Api::Two(f) => unsafe {
                match v.ty {
                    Ty::F64 | Ty::F32 => (f.set_real)(c, &vr, 1, &x),
                    Ty::Bool => (f.set_bool)(c, &vr, 1, &((x > 0.5) as c_int)),
                    _ => (f.set_int)(c, &vr, 1, &(x.round() as c_int)),
                }
            },
            Api::Three(f) => {
                let p = f.set[v.ty as usize];
                if p.is_null() {
                    return Err(format!("{}: its library has no fmi3Set{}", v.name, TYPES3[v.ty as usize].0));
                }
                macro_rules! set {
                    ($t:ty, $x:expr) => {{
                        let g: unsafe extern "C" fn(Comp, *const u32, usize, *const $t, usize) -> c_int = unsafe { std::mem::transmute(p) };
                        let x: $t = $x;
                        unsafe { g(c, &vr, 1, &x, 1) }
                    }};
                }
                match v.ty {
                    Ty::F64 => set!(f64, x),
                    Ty::F32 => set!(f32, x as f32),
                    Ty::I8 => set!(i8, x.round() as i8),
                    Ty::U8 => set!(u8, x.round() as u8),
                    Ty::I16 => set!(i16, x.round() as i16),
                    Ty::U16 => set!(u16, x.round() as u16),
                    Ty::I32 => set!(i32, x.round() as i32),
                    Ty::U32 => set!(u32, x.round() as u32),
                    Ty::I64 => set!(i64, x.round() as i64),
                    Ty::U64 => set!(u64, x.round() as u64),
                    Ty::Bool => set!(bool, x > 0.5),
                }
            }
        };
        self.ok(&format!("{} set to {}", v.name, num(x)), st)
    }

    fn get(&mut self, v: &FmuVar) -> Result<f64, String> {
        let (c, vr) = (self.c, v.vr);
        let (st, x) = match &self.api {
            Api::Two(f) => unsafe {
                match v.ty {
                    Ty::F64 | Ty::F32 => {
                        let mut x = 0.0;
                        ((f.get_real)(c, &vr, 1, &mut x), x)
                    }
                    Ty::Bool => {
                        let mut x: c_int = 0;
                        ((f.get_bool)(c, &vr, 1, &mut x), if x != 0 { 1.0 } else { 0.0 })
                    }
                    _ => {
                        let mut x: c_int = 0;
                        ((f.get_int)(c, &vr, 1, &mut x), x as f64)
                    }
                }
            },
            Api::Three(f) => {
                let p = f.get[v.ty as usize];
                if p.is_null() {
                    return Err(format!("{}: its library has no fmi3Get{}", v.name, TYPES3[v.ty as usize].0));
                }
                macro_rules! get {
                    ($t:ty, $zero:expr, $f:expr) => {{
                        let g: unsafe extern "C" fn(Comp, *const u32, usize, *mut $t, usize) -> c_int = unsafe { std::mem::transmute(p) };
                        let mut x: $t = $zero;
                        let st = unsafe { g(c, &vr, 1, &mut x, 1) };
                        (st, $f(x))
                    }};
                }
                match v.ty {
                    Ty::F64 => get!(f64, 0.0, |x: f64| x),
                    Ty::F32 => get!(f32, 0.0, |x: f32| x as f64),
                    Ty::I8 => get!(i8, 0, |x: i8| x as f64),
                    Ty::U8 => get!(u8, 0, |x: u8| x as f64),
                    Ty::I16 => get!(i16, 0, |x: i16| x as f64),
                    Ty::U16 => get!(u16, 0, |x: u16| x as f64),
                    Ty::I32 => get!(i32, 0, |x: i32| x as f64),
                    Ty::U32 => get!(u32, 0, |x: u32| x as f64),
                    Ty::I64 => get!(i64, 0, |x: i64| x as f64),
                    Ty::U64 => get!(u64, 0, |x: u64| x as f64),
                    Ty::Bool => get!(bool, false, |x: bool| if x { 1.0 } else { 0.0 }),
                }
            }
        };
        self.ok(&format!("{} read", v.name), st)?;
        Ok(x)
    }

    /// Its start at model time `t0`: its parameters the block's in the model (`s`), its inputs the
    /// model's values there, initialized; its outputs the model's inputs from there.
    fn start(&mut self, s: &mut rumoca_sim::SimulationSession, t0: f64) -> Result<(), String> {
        let vars = self.spec.vars.clone();
        let c = self.c;
        // (parameters before the initialization, as FMI has them set; one the session does not know
        // keeps the FMU's)
        for v in vars.iter().filter(|v| v.causality == Causality::Parameter) {
            if let Some(x) = s.get(&parameter(&self.inst, &v.port)).ok().flatten() {
                self.set(v, x)?;
            }
        }
        let st = match &self.api {
            Api::Two(f) => match unsafe { (f.setup)(c, 0, 0.0, t0, 0, 0.0) } {
                st if st > 1 => st,
                _ => unsafe { (f.enter)(c) },
            },
            Api::Three(f) => unsafe { (f.enter)(c, false, 0.0, t0, false, 0.0) },
        };
        self.ok("its initialization", st)?;
        self.up = true;
        for v in vars.iter().filter(|v| v.causality == Causality::Input) {
            let x = s.get(&signal(&self.inst, &v.port)).ok().flatten().unwrap_or(0.0);
            self.set(v, x)?;
        }
        let st = match &self.api {
            Api::Two(f) => unsafe { (f.exit)(c) },
            Api::Three(f) => unsafe { (f.exit)(c) },
        };
        self.ok("its initialization", st)?;
        self.t = t0;
        self.outputs(s)
    }

    /// Its outputs as the model's inputs.
    fn outputs(&mut self, s: &mut rumoca_sim::SimulationSession) -> Result<(), String> {
        for v in self.spec.vars.clone().iter().filter(|v| v.causality == Causality::Output) {
            let x = self.get(v)?;
            s.set_input(&signal(&self.inst, &v.port), x).map_err(|e| format!("{}: {e}", v.port))?;
        }
        Ok(())
    }

    /// One step: its inputs the model's values at the step's start, from its time on to `to`; its
    /// outputs there the model's inputs over the step.
    fn step(&mut self, s: &mut rumoca_sim::SimulationSession, to: f64) -> Result<(), String> {
        for v in self.spec.vars.clone().iter().filter(|v| v.causality == Causality::Input) {
            let x = s.get(&signal(&self.inst, &v.port)).ok().flatten().unwrap_or(0.0);
            self.set(v, x)?;
        }
        let (c, t, h) = (self.c, self.t, to - self.t);
        // (an FMU that cannot vary its step, a controller's cycle: the run's last step, cut at StopTime,
        // not taken; its outputs stay)
        if !self.spec.variable_step && h > 0.0 {
            match self.first_step {
                None => self.first_step = Some(h),
                Some(first) if h < first * (1.0 - 1e-6) => return Ok(()),
                _ => {}
            }
        }
        if h > 0.0 {
            // (its end, terminateSimulation: FMI 2's a Discard with its Terminated status, FMI 3's
            // flag, a Discard or not; its outputs at its last successful time still the model's)
            let (st, ended) = match &self.api {
                Api::Two(f) => {
                    let st = unsafe { (f.do_step)(c, t, h, 1) };
                    let (mut done, mut last) = (0, to);
                    let ended = st == 2 && f.bool_status.is_some_and(|g| unsafe { g(c, 3, &mut done) } <= 1 && done != 0);
                    if ended && f.real_status.is_some_and(|g| unsafe { g(c, 2, &mut last) } > 1) {
                        last = to;
                    }
                    (st, ended.then_some(last))
                }
                Api::Three(f) => {
                    let (mut event, mut ended, mut early, mut last) = (false, false, false, to);
                    let st = unsafe { (f.do_step)(c, t, h, true, &mut event, &mut ended, &mut early, &mut last) };
                    (st, ended.then_some(last))
                }
            };
            if ended.is_none() || st > 2 {
                self.ok(&format!("its step from {} s by {} s", num(t), num(h)), st)?;
            }
            self.ended = ended.map(|at| (at, self.last()));
            self.t = to;
        }
        self.outputs(s)
    }
}

/// The FMU blocks of a run: each block's FMU, its own library and instance.
pub(super) struct FmuSide {
    blocks: Vec<Instance>,
    /// how many lines the FMUs said in all (the first MCU_LINES of the run, as the MCU blocks')
    heard_n: usize,
    heard: Vec<String>,
}

impl FmuSide {
    /// The blocks' FMUs from model time `t0` (StartTime, or a snapshot's time: from their own start
    /// there), their parameters and inputs the model's; their outputs the model's inputs from there.
    pub(super) fn start(fmus: &[(String, SpiceBlock)], s: &mut rumoca_sim::SimulationSession, t0: f64, run: u64, live: &Live) -> Result<FmuSide, String> {
        sweep();
        let mut side = FmuSide { blocks: vec![], heard_n: 0, heard: vec![] };
        live.loading(true);
        let started = fmus.iter().try_for_each(|(inst, b)| {
            live.watch(t0, Some(Busy::Fmu(inst.clone())));
            // (a compiler's minutes without a limit: it ends, as a program does, and a stop gives the run up
            // at once; its library's start is watched as a step is)
            let compiling = |on: bool| live.watch(t0, Some(if on { Busy::Compile(inst.clone()) } else { Busy::Fmu(inst.clone()) }));
            let mut i = Instance::new(inst, b, run, &compiling).map_err(|e| format!("FMU block {inst}: {e}"))?;
            let done = i.start(s, t0).map_err(|e| format!("FMU block {inst}: {e}"));
            hear(&mut side.heard, &mut side.heard_n, &i);
            side.blocks.push(i);
            done
        });
        live.unwatch();
        live.loading(false);
        started.map(|()| side)
    }

}

/// The folders of FMU blocks and their builds that a fabelica gone left (a run given up during a step,
/// the app quit during a run: no instance dropped), `fabelica-fmu-<pid>-…` of a process that is no
/// more: removed once a process, at its first FMU block.
fn sweep() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let me = std::process::id();
        for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(pid) = name.strip_prefix("fabelica-fmu-").and_then(|r| r.split('-').next()).and_then(|p| p.parse::<u32>().ok()) else { continue };
            if pid != me && !alive(pid) {
                _ = std::fs::remove_dir_all(e.path());
            }
        }
    });
}

/// Whether a process of that id runs (one of another user's too).
pub(super) fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // (signal 0: none sent, only asked; EPERM, another user's, runs)
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
    }
    #[cfg(windows)]
    {
        // (unknown, said running: a folder kept rather than one in use removed)
        crate::git::command("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().map_or(true, |o| String::from_utf8_lossy(&o.stdout).split_whitespace().any(|w| w == pid.to_string()))
    }
}

/// What an instance's FMU said since, into the run's lines (the first MCU_LINES of the run, as the MCU blocks').
fn hear(heard: &mut Vec<String>, n: &mut usize, i: &Instance) {
    for l in std::mem::take(&mut *i.heard.lock().unwrap_or_else(|e| e.into_inner())) {
        *n += 1;
        if *n <= super::cosim::MCU_LINES {
            heard.push(format!("{}: {l}", i.inst));
        } else if *n == super::cosim::MCU_LINES + 1 {
            heard.push(format!("(what the FMU blocks say after {} lines is not shown)", super::cosim::MCU_LINES));
        }
    }
}

impl Side for FmuSide {
    fn step(&mut self, s: &mut rumoca_sim::SimulationSession, to: f64, live: &Live) -> Result<(), String> {
        // (as the MCU blocks: each one's step and the solver's timed apart)
        let mut error = None;
        for k in 0..self.blocks.len() {
            live.watch(s.time(), Some(Busy::Fmu(self.blocks[k].inst.clone())));
            if let Err(e) = self.blocks[k].step(s, to) {
                error = Some(format!("FMU block {} stopped at {} s: {e}", self.blocks[k].inst, num(s.time())));
            }
            hear(&mut self.heard, &mut self.heard_n, &self.blocks[k]);
            if error.is_some() {
                break;
            }
        }
        live.tag(None);
        error.map_or(Ok(()), Err)?;
        live.watch(s.time(), None);
        Ok(())
    }

    /// (a block that ended the run: ended after the model's step to its end, its values there sampled)
    fn between(&mut self, _t: f64, _live: &Live) -> Result<(), String> {
        match self.blocks.iter().find_map(|b| b.ended.as_ref().map(|e| (b, e))) {
            Some((b, (at, said))) => Err(format!("FMU block {} ended the run at {} s (terminateSimulation){said}", b.inst, num(*at))),
            None => Ok(()),
        }
    }

    fn said(&mut self) -> Vec<String> {
        std::mem::take(&mut self.heard)
    }

    fn started(&self, from_snapshot: bool) -> Vec<String> {
        self.blocks.iter().flat_map(|b| {
            let version = if b.spec.fmi == Fmi::Two { "2.0" } else { "3.0" };
            let mut l = vec![format!("FMU block {}: {}, FMI {version} co-simulation{}{}", b.inst, b.file, if b.compiled { ", compiled from its sources" } else { "" }, if from_snapshot { ", from its own start at the snapshot's time" } else { "" })];
            if !b.spec.left.is_empty() {
                l.push(format!("FMU block {}: not in the block: {}", b.inst, b.spec.left.join(", ")));
            }
            l
        }).collect()
    }

    fn finish(&mut self) -> Vec<String> {
        // (each one let go: terminated, freed, its library unloaded, its folder deleted)
        for b in std::mem::take(&mut self.blocks) {
            hear(&mut self.heard, &mut self.heard_n, &b);
        }
        std::mem::take(&mut self.heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plant exported by fabelica as an FMU of FMI 2.0 and 3.0, placed as a block: a parameter of
    /// the block's own, a Boolean input and output, its run as the plant's solution.
    #[test]
    fn an_fmu_runs_as_a_block() {
        let plant = "model Plant\n  Fabelica.Interfaces.RealInput u;\n  Fabelica.Interfaces.BooleanInput on(start = true);\n  Fabelica.Interfaces.RealOutput y;\n  Fabelica.Interfaces.BooleanOutput high;\n  parameter Real T = 2 \"Time constant\";\n  Real x(start = 1, fixed = true);\nequation\n  T*der(x) = (if on then u else 0) - x;\n  y = 2*x;\n  high = x > 1.5;\nend Plant;\n";
        let dir = std::env::temp_dir().join(format!("fabelica-fmu-block-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        for (fmi, class) in [(Fmi::Two, "Plant2"), (Fmi::Three, "Plant3")] {
            let (fmu, note) = super::super::export_fmu(plant, None, &[], fmi, &dir, None).unwrap_or_else(|e| panic!("{class}: {e}"));
            // (FMI 3.0's binary a library without the standard's functions, as one built for a static
            // link: it opens, does not fit, then its sources are compiled by the block's run, where a C
            // compiler is found, as the export's own are; FMI 2.0's with its binary, where one was)
            let mut z = zip::ZipArchive::new(std::fs::File::open(&fmu).unwrap()).unwrap();
            let mut w = zip::ZipWriter::new(std::fs::File::create(dir.join(format!("{class}.fmu"))).unwrap());
            // (with its folders' own entries, as `zip -r` writes them)
            w.add_directory("sources/", zip::write::SimpleFileOptions::default()).unwrap();
            for k in 0..z.len() {
                let mut e = z.by_index(k).unwrap();
                let name = e.name().unwrap().into_owned();
                if e.is_file() && fmi == Fmi::Three && name.starts_with("binaries/") {
                    w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                    let other = super::super::fmu::built(&[("sources/x.c".to_string(), b"int x(void) { return 1; }\n".to_vec())], "x", Fmi::Three, None).map_or(b"not a library".to_vec(), |b| b.0);
                    std::io::Write::write_all(&mut w, &other).unwrap();
                } else if e.is_file() {
                    w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                    std::io::copy(&mut e, &mut w).unwrap();
                }
            }
            w.finish().unwrap();
            std::fs::remove_file(&fmu).unwrap();
            let built = note.is_some_and(|n| !n.contains("sources only"));
            let b = spice_blocks(Some(&dir)).into_iter().find(|b| b.class == class).unwrap_or_else(|| panic!("{class}: no block"));
            assert_eq!((b.ins.clone(), b.outs.clone(), b.fmu.as_ref().and_then(|f| f.error.clone())), (vec!["u".to_string(), "on".into()], vec!["y".to_string(), "high".into()], None), "{class}");
            // (an input's start the FMU's: what an open one is given)
            assert!(b.stub().contains("BooleanInput on(start = true)"), "{class}: {}", b.stub());
            let sym = MoLib::for_dir(Some(&dir), &[]).symbol(class).unwrap();
            assert_eq!(sym.pins.iter().map(|p| (p.name.as_str(), p.domain.as_str())).collect::<Vec<_>>(), [("u", "real"), ("on", "bool"), ("y", "real"), ("high", "bool")], "{class}");
            // (its parameter T the block's: 3, not the FMU's 2; on until 4 s, u 0 until 1 s, then 2)
            let src = format!("model Use\n  {class} p(T = 3) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Fabelica.Interfaces.BooleanOutput H {pl};\nequation\n  p.u = if time < 1 then 0 else 2;\n  p.on = time < 4;\n  connect(p.y, Y);\n  connect(p.high, H);\n  annotation(experiment(StopTime = 6, Interval = 0.01));\nend Use;\n");
            let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{class}: {e}"));
            if !built {
                assert!(log.iter().any(|l| l.contains("no binary for this computer")), "{class}: {log:?}");
                continue;
            }
            let compiled = if fmi == Fmi::Three { ", compiled from its sources" } else { "" };
            assert!(log.iter().any(|l| l.starts_with(&format!("FMU block p: {class}.fmu, FMI {}.0 co-simulation{compiled}", if fmi == Fmi::Two { 2 } else { 3 }))), "{class}: {log:?}");
            let (t, y) = trace("Y", id, None).unwrap().unwrap();
            let (_, h) = trace("H", id, None).unwrap().unwrap();
            assert!((t.len(), *t.last().unwrap()) == (601, 6.0), "{class}: {log:?}");
            let at = |v: &[f64], x: f64| v[t.iter().position(|w| *w >= x - 1e-9).unwrap()];
            // y = 2x, x = e^(-t/3) to 1 s, 2 + (x1 - 2) e^(-(t - 1)/3) to 4 s, x4 e^(-(t - 4)/3) after;
            // the exchange a step late at most; at 0 s the FMU's initialized output (no start in its
            // description: 0 there before)
            let x1 = (-1.0f64 / 3.0).exp();
            let x4 = 2.0 + (x1 - 2.0) * (-1.0f64).exp();
            for (x, want) in [(0.0, 1.0), (0.5, (-0.5f64 / 3.0).exp()), (2.5, 2.0 + (x1 - 2.0) * (-0.5f64).exp()), (5.0, x4 * (-1.0f64 / 3.0).exp())] {
                assert!((at(&y, x) - 2.0 * want).abs() < 0.02, "{class}: y({x}) = {} not {}: {log:?}", at(&y, x), 2.0 * want);
            }
            // (high while x > 1.5: from about 3.83 s to 4.06 s)
            assert_eq!([at(&h, 2.0), at(&h, 3.95), at(&h, 5.0)], [0.0, 1.0, 0.0], "{class}");
            // (a diagram of its model's name beside it, its file named otherwise: the FMU that diagram's
            // export, no block)
            std::fs::write(dir.join(format!("{}_v2.mo", class.to_lowercase())), format!("model {class}\nend {class};\n")).unwrap();
            assert!(spice_blocks(Some(&dir)).iter().all(|b| b.class != class), "{class}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// FMI 2.0's sources: those its description lists (the Reference FMUs' all.c, which includes the
    /// others), not every .c beside them (a function defined twice then)
    #[test]
    fn an_fmi2_fmu_builds_the_sources_its_description_lists() {
        if super::super::cc::c_compiler(None).is_err() {
            return;
        }
        let files: Vec<(String, Vec<u8>)> = [
            // (model exchange's own file beside it: not compiled with the co-simulation's)
            ("modelDescription.xml", r#"<fmiModelDescription fmiVersion="2.0"><ModelExchange modelIdentifier="P"><SourceFiles><File name="me.c"/></SourceFiles></ModelExchange><CoSimulation modelIdentifier="P"><SourceFiles><File name="all.c"/></SourceFiles></CoSimulation></fmiModelDescription>"#),
            ("sources/all.c", "#include \"part.c\"\n"),
            ("sources/me.c", "#include \"part.c\"\n"),
            ("sources/part.c", "int part(void) { return 1; }\n"),
        ]
        .map(|(n, t)| (n.to_string(), t.as_bytes().to_vec()))
        .into();
        super::super::fmu::built(&files, "P", Fmi::Two, None).unwrap_or_else(|e| panic!("{e}"));
        // (an entry that leaves the sources, as a crafted FMU's zip may hold: refused, not written)
        let out: Vec<(String, Vec<u8>)> = vec![("sources/../../fabelica-slip.c".to_string(), b"int x;\n".to_vec())];
        assert!(super::super::fmu::built(&out, "P", Fmi::Three, None).unwrap_err().contains("outside the FMU's sources"));
    }

    /// FMI 3.0's sources: those of the build configuration of the library's modelIdentifier, with its
    /// definitions and include directories, not another configuration's beside it
    #[test]
    fn an_fmi3_fmu_builds_its_co_simulation_configuration() {
        if super::super::cc::c_compiler(None).is_err() {
            return;
        }
        let files: Vec<(String, Vec<u8>)> = [
            ("sources/buildDescription.xml", r#"<fmiBuildDescription fmiVersion="3.0"><BuildConfiguration modelIdentifier="P_me"><SourceFileSet><SourceFile name="me.c"/><PreprocessorDefinition name="ME"/></SourceFileSet></BuildConfiguration><BuildConfiguration modelIdentifier="P"><SourceFileSet><SourceFile name="cs.c"/><PreprocessorDefinition name="CS" value="1"/><IncludeDirectory name="inc"/></SourceFileSet></BuildConfiguration></fmiBuildDescription>"#),
            ("sources/cs.c", "#include \"part.h\"\n#if CS != 1 || defined(ME)\n#error not the co-simulation's\n#endif\nint part(void) { return PART; }\n"),
            ("sources/me.c", "int part(void) { return 2; }\n"),
            ("sources/inc/part.h", "#define PART 1\n"),
        ]
        .map(|(n, t)| (n.to_string(), t.as_bytes().to_vec()))
        .into();
        super::super::fmu::built(&files, "P", Fmi::Three, None).unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn descriptions_read_as_blocks() {
        let two = r#"<?xml version="1.0"?>
<fmiModelDescription fmiVersion="2.0" modelName="Plant" guid="{abc}">
  <CoSimulation modelIdentifier="Plant" canHandleVariableCommunicationStepSize="true"/>
  <ModelVariables>
    <ScalarVariable name="u" valueReference="1" causality="input" description="the &quot;flow&quot;"><Real start="0" unit="m3/s"/></ScalarVariable>
    <ScalarVariable name="tank.h" valueReference="2" causality="output"><Real/></ScalarVariable>
    <ScalarVariable name="on" valueReference="3" causality="output"><Boolean/></ScalarVariable>
    <ScalarVariable name="A" valueReference="4" causality="parameter" variability="fixed"><Real start="0.5"/></ScalarVariable>
    <ScalarVariable name="name" valueReference="5" causality="parameter" variability="fixed"><String start="x"/></ScalarVariable>
    <ScalarVariable name="x" valueReference="6"><Real/></ScalarVariable>
    <ScalarVariable name="in" valueReference="7" causality="input"><Integer start="2"/></ScalarVariable>
  </ModelVariables>
</fmiModelDescription>"#;
        let s = super::description(two).unwrap();
        assert_eq!((s.fmi, s.id.as_str(), s.token.as_str()), (super::Fmi::Two, "Plant", "{abc}"));
        let ports: Vec<_> = s.vars.iter().map(|v| (v.port.as_str(), v.causality, v.ty, v.start)).collect();
        use super::{Causality::*, Ty::*};
        assert_eq!(ports, vec![("u", Input, F64, Some(0.0)), ("tank_h", Output, F64, None), ("on", Output, Bool, None), ("A", Parameter, F64, Some(0.5)), ("in_", Input, I32, Some(2.0))]);
        assert_eq!(s.vars[0].description.as_deref(), Some("the \"flow\""));
        assert_eq!(s.vars[0].unit.as_deref(), Some("m3/s"));
        assert_eq!(s.left, vec!["name (String)"]);
        let three = r#"<fmiModelDescription fmiVersion="3.0" modelName="P" instantiationToken="t">
  <ModelExchange modelIdentifier="P_me"/><CoSimulation modelIdentifier="P"/>
  <ModelVariables>
    <Float64 name="time" valueReference="0" causality="independent"/>
    <Float64 name="y" valueReference="1" causality="output"/>
    <Float64 name="v" valueReference="2" causality="input" start="1 2"><Dimension start="2"/></Float64>
    <Boolean name="b" valueReference="3" causality="input" start="true"/>
    <Int32 name="n" valueReference="4" causality="parameter" variability="tunable" start="7"/>
    <Float64 name="yMax" valueReference="5" causality="parameter" variability="fixed" start="INF"/>
    <Float64 name="w" valueReference="6" causality="input" start="NaN"/>
  </ModelVariables>
</fmiModelDescription>"#;
        let s = super::description(three).unwrap();
        assert_eq!((s.fmi, s.id.as_str(), s.token.as_str()), (super::Fmi::Three, "P", "t"));
        let ports: Vec<_> = s.vars.iter().map(|v| (v.port.as_str(), v.causality, v.ty, v.start)).collect();
        assert_eq!(ports, vec![("y", Output, F64, None), ("b", Input, Bool, Some(1.0)), ("n", Parameter, I32, Some(7.0)), ("w", Input, F64, None)]);
        assert_eq!(s.left, vec!["v (an array)", "yMax (its start INF: the FMU's own)"]);
        assert!(super::description(&three.replace("<CoSimulation modelIdentifier=\"P\"/>", "")).unwrap_err().contains("model exchange only"));
        assert!(super::description(&three.replace("<CoSimulation modelIdentifier=\"P\"/>", "<CoSimulation modelIdentifier=\"../x\"/>")).unwrap_err().contains("no C identifier"));
    }
}
