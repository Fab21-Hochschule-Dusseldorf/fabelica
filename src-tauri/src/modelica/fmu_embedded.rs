//! The embedded FMU (`--to fmu --fmi 3 --embedded`): a diagram's controller as its exported C (GALEC:
//! a state struct, startup, recalibrate, dostep; no heap, every loop bounded) in an FMI 3.0
//! Co-Simulation shell for a target that links it statically: one instance in static memory, one
//! cycle per fmi3DoStep of exactly the cycle time, only the C library's memory functions besides
//! the model's own mathematics. Its profile, `extra/de.hs-duesseldorf.fabelica/embedded.json`, says
//! what a builder checks: the cycle, the memory, the stack, the external symbols, the loops' bounds
//! and how the host built it.

use super::fmu::{attribute, built, c_compiler, library_extension, Fmi};
use super::*;

/// Where the profile goes in the FMU (FMI 3.0, 2.5: `extra/`, by a reverse domain name).
const PROFILE: &str = "extra/de.hs-duesseldorf.fabelica/embedded.json";
const PROFILE_VERSION: u32 = 1;
/// The shell every embedded FMU shares: lifecycle, get and set, what it does not do.
const SHELL: &str = include_str!("../../fmi/embedded/shell.c");
/// How the host compiles the sources for the profile's symbols and stack (and a builder mirrors).
const HOST_FLAGS: [&str; 6] = ["-c", "-O2", "-std=c11", "-ffp-contract=off", "-fno-stack-protector", "-fstack-usage"];
/// The FMI types a get or set exists for, in the shell's order.
const TYPES: [&str; 11] = ["Float32", "Float64", "Int8", "UInt8", "Int16", "UInt16", "Int32", "UInt32", "Int64", "UInt64", "Boolean"];

/// A variable of the FMU: a member of the exported C's state.
struct Var {
    c: String,
    name: String,
    kind: String,
    fmi: &'static str,
    vr: u32,
}

impl Var {
    fn settable(&self) -> bool {
        self.kind == "input" || self.kind == "tunable_parameter"
    }
}

/// The diagram `text` as an embedded FMU into the folder `out`, its cycle `cycle` s; the host's C
/// compiler (`compiler`, else one found) builds its binary and measures what its profile says.
/// The file and a note.
pub fn export_embedded_fmu(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], cycle: f64, out: &std::path::Path, compiler: Option<&std::path::Path>) -> Result<(std::path::PathBuf, Option<String>), String> {
    let work = std::env::temp_dir().join(format!("fabelica-embedded-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    std::fs::create_dir(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let result = exported(text, dir, libs, cycle, out, compiler, &work);
    _ = std::fs::remove_dir_all(&work);
    result
}

fn exported(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], cycle: f64, out: &std::path::Path, compiler: Option<&std::path::Path>, work: &std::path::Path) -> Result<(std::path::PathBuf, Option<String>), String> {
    let written = export_code(text, dir, libs, CodeTarget::C, cycle, &work.join("c"))?;
    let header = written.iter().find(|p| p.extension().is_some_and(|e| e == "h") && !p.ends_with("rumoca_galec_kernels.h")).ok_or("the C export wrote no header")?;
    let name = header.file_stem().and_then(|s| s.to_str()).ok_or("the header's name")?.to_string();
    let h = std::fs::read_to_string(header).map_err(|e| e.to_string())?;
    let c = std::fs::read_to_string(header.with_extension("c")).map_err(|e| e.to_string())?;
    let tag = h.lines().find_map(|l| l.trim().strip_prefix("typedef struct ")?.strip_suffix("StateTag {")).ok_or("no state struct in the header")?.to_string();
    let vars = variables(&h)?;
    let real = vars.iter().map(|v| v.fmi).find(|t| t.starts_with("Float")).unwrap_or("Float64");
    let cc = c_compiler(compiler).map_err(|e| format!("an embedded FMU measures what its profile says with a C compiler: {e}"))?;
    let ts = format!("{cycle:?}");
    // (its identity a hash of what it holds: the same diagram, the same FMU)
    let token_of = |files: &[(String, String)]| {
        use sha2::Digest;
        let mut hash = sha2::Sha256::new();
        for (path, content) in files {
            hash.update(path.as_bytes());
            hash.update(content.as_bytes());
        }
        format!("{{{}}}", uuid::Builder::from_sha1_bytes(hash.finalize()[..16].try_into().unwrap_or([0; 16])).into_uuid())
    };
    const TOKEN: &str = "@TOKEN@";
    let wrapper = shell_c(&name, &tag, &ts, TOKEN, &vars);
    let src = work.join("sources");
    std::fs::create_dir_all(&src).map_err(|e| e.to_string())?;
    let include = work.join("include");
    std::fs::create_dir_all(&include).map_err(|e| e.to_string())?;
    for (n, t) in Fmi::Three.headers() {
        std::fs::write(include.join(n), t).map_err(|e| e.to_string())?;
    }
    let mut files = vec![
        (format!("sources/{name}.c"), c),
        (format!("sources/{name}.h"), h.clone()),
        (format!("sources/{name}_fmi3.c"), wrapper),
        ("sources/buildDescription.xml".to_string(), build_description(&name)),
    ];
    let token = token_of(&files);
    for f in files.iter_mut() {
        f.1 = f.1.replace(TOKEN, &token);
    }
    for (path, content) in &files {
        std::fs::write(work.join(path), content).map_err(|e| e.to_string())?;
    }
    let probe = probe(&cc, work, &name, &tag, &vars)?;
    let measured = measure(&cc, work, &name)?;
    files.push(("modelDescription.xml".into(), model_description(&name, &token, &ts, &vars, &probe.starts)));
    files.push((PROFILE.into(), profile(&name, &ts, real, &vars, &probe, &measured, &files[0].1)));
    let bytes: Vec<(String, Vec<u8>)> = files.into_iter().map(|(p, c)| (p, c.into_bytes())).collect();
    let (library, platforms, how) = built(&bytes, &name, Fmi::Three, Some(&cc))?;
    let binaries: Vec<(String, Vec<u8>)> = platforms.iter().map(|p| (format!("binaries/{p}/{name}.{}", library_extension()), library.clone())).collect();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).last_modified_time(zip::DateTime::default());
    use std::io::Write;
    for (path, content) in bytes.iter().chain(&binaries) {
        z.start_file(path.as_str(), opt).map_err(|e| e.to_string())?;
        z.write_all(content).map_err(|e| e.to_string())?;
    }
    let zipped = z.finish().map_err(|e| e.to_string())?.into_inner();
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let path = out.join(format!("{name}.fmu"));
    std::fs::write(&path, zipped).map_err(|e| format!("{}: {e}", path.display()))?;
    let stack = measured.stack.map_or("not determined".to_string(), |b| format!("{b} bytes at most"));
    Ok((path, Some(format!("{name}.fmu: an embedded FMU (FMI 3.0, co-simulation), one cycle of {} s per step, {} bytes of static memory, its stack {stack}; its sources, its profile ({PROFILE}) and a binary for {how} ({}).", num(cycle), probe.static_bytes, platforms.join(", ")))))
}

/// The state's members the FMU shows, each with its value reference: inputs, outputs, tunable and
/// calculated parameters, in the order of the state. An array or a type FMI has no scalar of, as an
/// input or output, is refused; a parameter of that kind is left out.
fn variables(header: &str) -> Result<Vec<Var>, String> {
    let mut vars = vec![];
    for (ty, c, name, kind) in export::members(header) {
        if !matches!(kind, "input" | "output" | "tunable_parameter" | "dependent_parameter") || name.starts_with("previous(") {
            continue;
        }
        let fmi = match ty {
            "float" => Some("Float32"),
            "double" => Some("Float64"),
            "int32_t" => Some("Int32"),
            "bool" => Some("Boolean"),
            _ => None,
        };
        let Some(fmi) = fmi.filter(|_| !c.contains('[')) else {
            if kind == "input" || kind == "output" {
                return Err(format!("{name}: an array or a {ty} as an input or output, which the embedded FMU does not take yet"));
            }
            continue;
        };
        vars.push(Var { c: c.to_string(), name: name.to_string(), kind: kind.to_string(), fmi, vr: vars.len() as u32 + 1 });
    }
    Ok(vars)
}

/// The FMU's own C: the model's cycle, identity and variables by value reference, then the shell.
fn shell_c(name: &str, tag: &str, ts: &str, token: &str, vars: &[Var]) -> String {
    let mut x = format!(
        "/* {name}_fmi3.c: {name}'s exported C as an FMI 3.0 Co-Simulation FMU for a target that links it\n   statically, written by fabelica. Its functions carry the prefix {name}_ unless\n   FMI3_OVERRIDE_FUNCTION_PREFIX is defined (a shared library's standard names). */\n\
#include <stdbool.h>\n#include <stddef.h>\n#include <stdint.h>\n#include <string.h>\n\
#ifndef FMI3_OVERRIDE_FUNCTION_PREFIX\n#define FMI3_FUNCTION_PREFIX {name}_\n#endif\n#include \"fmi3Functions.h\"\n#include \"{name}.h\"\n\n\
#define RMC_TS {ts}\n#define RMC_TOKEN \"{token}\"\n#define RMC_VARIABLES {}u\n#define RMC_STARTUP {tag}_startup\n#define RMC_RECALIBRATE {tag}_recalibrate\n#define RMC_DOSTEP {tag}_dostep\n\n\
static {tag}State rmc_state;\n/* A tunable parameter set: recalibrated before the next cycle. */\nstatic bool rmc_dirty;\n/* The independent variable, value reference 0: the time the last step ended at. */\nstatic fmi3Float64 rmc_time;\n\n",
        vars.len()
    );
    for t in TYPES {
        let of: Vec<&Var> = vars.iter().filter(|v| v.fmi == t).collect();
        let time = if t == "Float64" { "    case 0: *v = rmc_time; return 0;\n" } else { "" };
        let gets: String = time.to_string() + &of.iter().map(|v| format!("    case {}: *v = rmc_state.{}; return 0;\n", v.vr, v.c)).collect::<String>();
        let sets: String = of.iter().filter(|v| v.settable()).map(|v| format!("    case {}: rmc_state.{} = v;{} return 0;\n", v.vr, v.c, if v.kind == "input" { "" } else { " rmc_dirty = true;" })).collect();
        x += &format!("static int rmc_get_{t}(fmi3ValueReference vr, fmi3{t} *v) {{\n    (void)v;\n    switch (vr) {{\n{gets}    default: return 1;\n    }}\n}}\n");
        x += &format!("static int rmc_set_{t}(fmi3ValueReference vr, fmi3{t} v) {{\n    (void)v;\n    switch (vr) {{\n{sets}    default: return 1;\n    }}\n}}\n");
    }
    x + "\n" + SHELL
}

fn build_description(name: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<fmiBuildDescription fmiVersion=\"3.0\">\n  <BuildConfiguration modelIdentifier=\"{name}\">\n    <SourceFileSet language=\"C11\">\n      <SourceFile name=\"{name}.c\"/>\n      <SourceFile name=\"{name}_fmi3.c\"/>\n      <PreprocessorDefinition name=\"FMI3_OVERRIDE_FUNCTION_PREFIX\" value=\"1\" description=\"Export the unprefixed FMI 3 shared-library ABI; leave it out to link it statically with the prefix {name}_\"/>\n    </SourceFileSet>\n  </BuildConfiguration>\n</fmiBuildDescription>\n")
}

/// What a run of the exported code's startup on the host says: the static memory, the state's
/// size, each variable's start as it computes it.
struct Probe {
    static_bytes: usize,
    state_bytes: usize,
    starts: std::collections::HashMap<u32, String>,
}

fn probe(cc: &std::path::Path, work: &std::path::Path, name: &str, tag: &str, vars: &[Var]) -> Result<Probe, String> {
    let prints: String = vars.iter().map(|v| match v.fmi {
        "Float32" => format!("    printf(\"{} %.9g\\n\", (double)rmc_state.{});\n", v.vr, v.c),
        "Float64" => format!("    printf(\"{} %.17g\\n\", rmc_state.{});\n", v.vr, v.c),
        "Boolean" => format!("    printf(\"{} %s\\n\", rmc_state.{} ? \"true\" : \"false\");\n", v.vr, v.c),
        _ => format!("    printf(\"{} %ld\\n\", (long)rmc_state.{});\n", v.vr, v.c),
    }).collect();
    let main = format!("#include <stdio.h>\n#define FMI3_OVERRIDE_FUNCTION_PREFIX 1\n#include \"{name}_fmi3.c\"\nint main(void) {{\n    memset(&rmc_state, 0, sizeof rmc_state);\n    {tag}_startup(&rmc_state);\n    printf(\"%zu %zu\\n\", sizeof rmc_state + sizeof rmc + sizeof rmc_dirty + sizeof rmc_time, sizeof rmc_state);\n{prints}    return 0;\n}}\n");
    std::fs::write(work.join("probe.c"), main).map_err(|e| e.to_string())?;
    let exe = work.join(if cfg!(windows) { "probe.exe" } else { "probe" });
    let o = crate::git::command(&cc.to_string_lossy()).current_dir(work).args(["-O2", "-std=c11", "-ffp-contract=off", "-Iinclude", "-Isources", "probe.c"]).arg(format!("sources/{name}.c")).arg("-o").arg(&exe).args(if cfg!(target_os = "linux") { &["-lm"][..] } else { &[][..] }).output().map_err(|e| format!("{}: {e}", cc.display()))?;
    if !o.status.success() {
        return Err(format!("{} does not build its probe: {}", cc.display(), String::from_utf8_lossy(&o.stderr).lines().filter(|l| l.contains("error")).take(3).collect::<Vec<_>>().join("; ")));
    }
    let o = std::process::Command::new(&exe).output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&o.stdout).into_owned();
    let mut lines = said.lines();
    let sizes: Vec<usize> = lines.next().unwrap_or("").split_whitespace().filter_map(|n| n.parse().ok()).collect();
    let [static_bytes, state_bytes] = sizes[..] else { return Err(format!("its probe said {said:?}")) };
    let starts = lines.filter_map(|l| l.split_once(' ')).filter_map(|(vr, v)| Some((vr.parse().ok()?, v.to_string()))).collect();
    Ok(Probe { static_bytes, state_bytes, starts })
}

/// What its objects, built as HOST_FLAGS say, need and use: the symbols it takes from outside, its
/// stack at most (every function's frame summed: no recursion in the code, a call chain uses no
/// more; none where a frame is dynamic or not measured), the compiler's name.
struct Measured {
    externals: Vec<String>,
    stack: Option<u64>,
    compiler: String,
}

fn measure(cc: &std::path::Path, work: &std::path::Path, name: &str) -> Result<Measured, String> {
    let objects = work.join("objects");
    std::fs::create_dir_all(&objects).map_err(|e| e.to_string())?;
    let units = [format!("{name}.c"), format!("{name}_fmi3.c")];
    for u in &units {
        let obj = objects.join(u.replace(".c", ".o"));
        let o = crate::git::command(&cc.to_string_lossy()).current_dir(work).args(HOST_FLAGS).args(["-Iinclude", "-Isources"]).arg(format!("sources/{u}")).arg("-o").arg(&obj).output().map_err(|e| format!("{}: {e}", cc.display()))?;
        if !o.status.success() {
            return Err(format!("{} does not build {u}: {}", cc.display(), String::from_utf8_lossy(&o.stderr).lines().filter(|l| l.contains("error")).take(3).collect::<Vec<_>>().join("; ")));
        }
    }
    // (POSIX nm: `name type …`, U undefined; Mach-O names carry a leading underscore)
    let mut undefined = std::collections::BTreeSet::new();
    let mut defined = std::collections::BTreeSet::new();
    for u in &units {
        let o = std::process::Command::new("nm").arg("-P").arg(objects.join(u.replace(".c", ".o"))).output().map_err(|e| format!("nm: {e}"))?;
        for l in String::from_utf8_lossy(&o.stdout).lines() {
            let mut f = l.split_whitespace();
            let (Some(sym), Some(kind)) = (f.next(), f.next()) else { continue };
            let sym = if cfg!(target_os = "macos") { sym.strip_prefix('_').unwrap_or(sym) } else { sym }.to_string();
            if kind == "U" { undefined.insert(sym); } else if kind.chars().all(|k| k.is_ascii_uppercase()) { defined.insert(sym); }
        }
    }
    let externals = undefined.difference(&defined).cloned().collect();
    // (-fstack-usage: `file:line:col:function<TAB>bytes<TAB>static|dynamic|bounded` per function)
    let mut stack = Some(0u64);
    let mut frames = 0;
    for u in &units {
        let su = std::fs::read_to_string(objects.join(u.replace(".c", ".su"))).unwrap_or_default();
        for l in su.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            frames += 1;
            stack = match (stack, f.get(1).and_then(|b| b.parse::<u64>().ok()), f.get(2)) {
                (Some(s), Some(b), Some(&"static")) => Some(s + b),
                _ => None,
            };
        }
    }
    let compiler = crate::git::command(&cc.to_string_lossy()).arg("--version").output().ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(str::to_string)).unwrap_or_default();
    Ok(Measured { externals, stack: stack.filter(|_| frames > 0), compiler })
}

fn model_description(name: &str, token: &str, ts: &str, vars: &[Var], starts: &std::collections::HashMap<u32, String>) -> String {
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<fmiModelDescription fmiVersion=\"3.0\" modelName=\"{name}\" instantiationToken=\"{token}\" description=\"{name}'s exported code, one cycle of {ts} s per step, for a target that links it statically\" generationTool=\"fabelica {}\" variableNamingConvention=\"structured\">\n", env!("CARGO_PKG_VERSION"));
    x += &format!("  <CoSimulation modelIdentifier=\"{name}\" canHandleVariableCommunicationStepSize=\"false\" fixedInternalStepSize=\"{ts}\" canBeInstantiatedOnlyOncePerProcess=\"true\" canGetAndSetFMUState=\"false\" canSerializeFMUState=\"false\" providesDirectionalDerivatives=\"false\" providesAdjointDerivatives=\"false\" hasEventMode=\"false\" providesIntermediateUpdate=\"false\" canReturnEarlyAfterIntermediateUpdate=\"false\"/>\n");
    x += &format!("  <DefaultExperiment startTime=\"0\" stepSize=\"{ts}\"/>\n  <ModelVariables>\n    <Float64 name=\"time\" valueReference=\"0\" causality=\"independent\" variability=\"continuous\"/>\n");
    let esc = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    for v in vars {
        let (causality, variability) = match v.kind.as_str() {
            "input" => ("input", "discrete"),
            "output" => ("output", "discrete"),
            "tunable_parameter" => ("parameter", "tunable"),
            _ => ("calculatedParameter", "tunable"),
        };
        let start = if v.settable() { starts.get(&v.vr).map_or(String::new(), |s| format!(" start=\"{s}\"")) } else { String::new() };
        x += &format!("    <{} name=\"{}\" valueReference=\"{}\" causality=\"{causality}\" variability=\"{variability}\"{start}/>\n", v.fmi, esc(&v.name), v.vr);
    }
    x += "  </ModelVariables>\n  <ModelStructure>\n";
    for v in vars.iter().filter(|v| v.kind == "output") {
        x += &format!("    <Output valueReference=\"{}\"/>\n", v.vr);
    }
    for v in vars.iter().filter(|v| v.kind == "output" || v.kind == "dependent_parameter") {
        x += &format!("    <InitialUnknown valueReference=\"{}\"/>\n", v.vr);
    }
    x + "  </ModelStructure>\n</fmiModelDescription>\n"
}

/// The loops of the model's C: each `for`'s bound where it is a number, and whether any loop's is
/// not (a `while`, a `for` to a variable).
fn loops(c: &str) -> (usize, Option<u64>, usize) {
    let mut count = 0;
    let mut largest = Some(0u64);
    for l in c.lines().map(str::trim) {
        if l.starts_with("for (") {
            count += 1;
            let bound = l.split(';').nth(1).and_then(|cond| cond.split('<').nth(1)).map(|b| b.trim().trim_end_matches('u').trim_start_matches('=').trim()).and_then(|b| b.parse::<u64>().ok());
            largest = largest.zip(bound).map(|(a, b)| a.max(b));
        }
    }
    let whiles = c.lines().filter(|l| l.trim_start().starts_with("while") || l.contains("} while")).count();
    (count, largest, whiles)
}

fn profile(name: &str, ts: &str, real: &str, vars: &[Var], probe: &Probe, measured: &Measured, c: &str) -> String {
    let (count, largest, whiles) = loops(c);
    let names = |k: &str| vars.iter().filter(|v| v.kind == k).map(|v| serde_json::json!({ "name": v.name, "valueReference": v.vr, "type": v.fmi })).collect::<Vec<_>>();
    let host = format!("{} {}", std::env::consts::ARCH, std::env::consts::OS);
    let doc = serde_json::json!({
        "profile": "de.hs-duesseldorf.fabelica.embedded",
        "profileVersion": PROFILE_VERSION,
        "exporter": format!("fabelica {}", env!("CARGO_PKG_VERSION")),
        "model": name,
        "fmiVersion": "3.0",
        "interface": "CoSimulation",
        "cycle": { "seconds": ts.parse::<f64>().unwrap_or(0.0), "text": ts, "doStep": "one cycle per fmi3DoStep; its communication step the cycle within a relative 1e-9 (an importer's difference of two times), else fmi3Error; the outputs after it are that cycle's, which read the inputs set before it" },
        "real": if real == "Float32" { "binary32" } else { "binary64" },
        "continuousStates": 0,
        "instances": 1,
        "heap": false,
        "memory": { "staticBytes": probe.static_bytes, "stateBytes": probe.state_bytes, "measuredOn": host },
        "stackBytes": measured.stack,
        "stackMethod": "every function's frame (-fstack-usage) summed: the code has no recursion, so no call chain uses more; null where a frame is dynamic or was not measured",
        "externalSymbols": measured.externals,
        "loops": { "for": count, "largestBound": largest, "while": whiles, "getAndSet": "bounded by the number of variables" },
        "functionPrefix": format!("{name}_ (unless FMI3_OVERRIDE_FUNCTION_PREFIX is defined)"),
        "hostBuild": { "compiler": measured.compiler, "flags": HOST_FLAGS.join(" "), "on": host, "sources": [format!("sources/{name}.c"), format!("sources/{name}_fmi3.c")] },
        "variables": { "inputs": names("input"), "outputs": names("output"), "parameters": names("tunable_parameter"), "calculatedParameters": names("dependent_parameter") },
    });
    serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVEL_PI: &str = "model LevelPI\n  Fabelica.Interfaces.RealInput SP annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealInput PV annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealOutput Y annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Automation.Sampled.PIDController pi(Kp = 2, Tn = 20, Ts = 0.016) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(SP, pi.SP);\n  connect(PV, pi.PV);\n  connect(pi.Y, Y);\nend LevelPI;\n";

    /// A sampled PI as an embedded FMU: one instance (a second refused), no heap, its profile with
    /// the cycle, its sizes, the symbols it takes (memory functions alone) and its loops bounded;
    /// one fmi3DoStep of exactly the cycle a cycle, as the exported C's own dostep computes it,
    /// another step size refused; a parameter set before a step taken on.
    #[test]
    fn a_controller_exports_as_an_embedded_fmu() {
        let out = std::env::temp_dir().join(format!("fabelica-embedded-test-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&out);
        let Ok(cc) = c_compiler(None) else { return };
        let (path, note) = export_embedded_fmu(LEVEL_PI, None, &[], 0.016, &out, Some(&cc)).unwrap_or_else(|e| panic!("{e}"));
        let note = note.unwrap_or_default();
        assert!(note.contains("one cycle of 0.016 s per step"), "{note}");
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let read = |zip: &mut zip::ZipArchive<std::fs::File>, n: &str| { let mut s = String::new(); std::io::Read::read_to_string(&mut zip.by_name(n).unwrap(), &mut s).unwrap(); s };
        let xml = read(&mut zip, "modelDescription.xml");
        assert!(xml.contains("canHandleVariableCommunicationStepSize=\"false\" fixedInternalStepSize=\"0.016\" canBeInstantiatedOnlyOncePerProcess=\"true\"") && xml.contains("<Float64 name=\"time\" valueReference=\"0\" causality=\"independent\""), "{xml}");
        assert!(xml.contains("<Float32 name=\"SP\" valueReference=\"1\" causality=\"input\" variability=\"discrete\" start=\"0\"/>") && xml.contains("<Float32 name=\"pi.Kp\"") && xml.contains("causality=\"parameter\" variability=\"tunable\" start=\"2\""), "{xml}");
        let p: serde_json::Value = serde_json::from_str(&read(&mut zip, PROFILE)).unwrap();
        assert_eq!((p["heap"].as_bool(), p["instances"].as_u64(), p["continuousStates"].as_u64(), p["real"].as_str()), (Some(false), Some(1), Some(0), Some("binary32")), "{p}");
        let ext: Vec<&str> = p["externalSymbols"].as_array().unwrap().iter().filter_map(|s| s.as_str()).collect();
        assert!(ext.iter().all(|s| ["memset", "memcpy", "memcmp", "memmove", "strcmp"].contains(s)), "{ext:?}");
        assert!(p["memory"]["stateBytes"].as_u64().unwrap() > 0 && p["loops"]["while"].as_u64() == Some(0) && p["loops"]["largestBound"].as_u64().is_some(), "{p}");
        // (the shell as the target links it: statically, with the prefix; a driver of its own)
        let src = out.join("src");
        std::fs::create_dir_all(src.join("include")).unwrap();
        for n in ["LevelPI.c", "LevelPI.h", "LevelPI_fmi3.c"] {
            std::fs::write(src.join(n), read(&mut zip, &format!("sources/{n}"))).unwrap();
        }
        for (n, t) in Fmi::Three.headers() {
            std::fs::write(src.join("include").join(n), t).unwrap();
        }
        let token = attribute(&xml, "instantiationToken").unwrap();
        let driver = format!(r#"#include <stdio.h>
#include <string.h>
#define FMI3_FUNCTION_PREFIX LevelPI_
#include "fmi3Functions.h"
#include "LevelPI.h"
int main(void) {{
    fmi3Instance a = fmi3InstantiateCoSimulation("a", "{token}", NULL, fmi3False, fmi3False, fmi3False, fmi3False, NULL, 0, NULL, NULL, NULL);
    fmi3Instance b = fmi3InstantiateCoSimulation("b", "{token}", NULL, fmi3False, fmi3False, fmi3False, fmi3False, NULL, 0, NULL, NULL, NULL);
    if (a == NULL || b != NULL) return 1;
    static LevelPIState s; memset(&s, 0, sizeof s); LevelPI_startup(&s);
    fmi3ValueReference sp = 1, pv = 2, y = 3, kp = 4;
    fmi3Float32 v = 1.0f, w = 3.0f;
    if (fmi3SetFloat32(a, &kp, 1, &w, 1) != fmi3OK) return 2;
    s.Kp = 3.0f; LevelPI_recalibrate(&s);
    if (fmi3EnterInitializationMode(a, fmi3False, 0, 0, fmi3False, 0) != fmi3OK || fmi3ExitInitializationMode(a) != fmi3OK) return 3;
    fmi3Boolean e, t, r; fmi3Float64 last;
    for (int k = 0; k < 50; ++k) {{
        fmi3Float32 pvk = 0.5f + 0.01f * (fmi3Float32)k, out;
        fmi3SetFloat32(a, &sp, 1, &v, 1); fmi3SetFloat32(a, &pv, 1, &pvk, 1);
        s.SP = v; s.PV = pvk; LevelPI_dostep(&s);
        if (fmi3DoStep(a, 0.016 * k, 0.016, fmi3True, &e, &t, &r, &last) != fmi3OK) return 4;
        fmi3GetFloat32(a, &y, 1, &out, 1);
        if (memcmp(&out, &s.Y, sizeof out) != 0) {{ printf("cycle %d: %a, its C %a\n", k, out, s.Y); return 5; }}
    }}
    if (fmi3DoStep(a, 0.8, 0.02, fmi3True, &e, &t, &r, &last) != fmi3Error) return 6;
    fmi3FreeInstance(a);
    return 0;
}}
"#);
        std::fs::write(src.join("driver.c"), driver).unwrap();
        let exe = src.join("driver");
        let built = std::process::Command::new(&cc).current_dir(&src).args(["-O2", "-std=c11", "-ffp-contract=off", "-Iinclude", "-I.", "driver.c", "LevelPI.c", "LevelPI_fmi3.c", "-o"]).arg(&exe).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let ran = std::process::Command::new(&exe).output().unwrap();
        assert!(ran.status.success(), "the driver: {:?} {}", ran.status.code(), String::from_utf8_lossy(&ran.stdout));
        _ = std::fs::remove_dir_all(&out);
    }
}
