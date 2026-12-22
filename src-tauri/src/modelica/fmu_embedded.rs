//! The embedded FMU (`--to fmu --fmi 3 --embedded`): a diagram's controller as its exported C (GALEC:
//! a state struct, startup, recalibrate, dostep; no heap, every loop bounded) in an FMI 3.0
//! Co-Simulation shell for a target that links it statically: one instance in static memory, one
//! cycle per fmi3DoStep of exactly the cycle time, only the C library's memory functions besides
//! the model's own mathematics. Its profile, `extra/de.hs-duesseldorf.fabelica/embedded.json`, says
//! what a builder checks: the cycle, the memory, the stack, the external symbols, the loops' bounds
//! and how the host built it.

use super::fmu::{built, c_compiler, cc_command, library_extension, Fmi};
#[cfg(test)]
use super::fmu::attribute;
use super::*;

/// Where the profile goes in the FMU (FMI 3.0, 2.5: `extra/`, by a reverse domain name).
const PROFILE: &str = "extra/de.hs-duesseldorf.fabelica/embedded.json";
const PROFILE_VERSION: u32 = 1;
/// The shell every embedded FMU shares: lifecycle, get and set, what it does not do.
const SHELL: &str = include_str!("../../fmi/embedded/shell.c");
/// How the host compiles the sources for the profile's symbols and stack (and a builder mirrors):
/// freestanding, so that no function of the C library is taken as a built-in the host's processor
/// computes itself (floor, trunc, memcpy) and the symbols are those a target without its library calls.
const HOST_FLAGS: [&str; 7] = ["-c", "-O2", "-std=c11", "-ffreestanding", "-ffp-contract=off", "-fno-stack-protector", "-fstack-usage"];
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
pub fn export_embedded_fmu(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], cycle: f64, single: bool, out: &std::path::Path, compiler: Option<&std::path::Path>, vectors: Option<&std::path::Path>) -> Result<(Vec<std::path::PathBuf>, Option<String>), String> {
    let work = std::env::temp_dir().join(format!("fabelica-embedded-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    std::fs::create_dir(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let result = exported(text, dir, libs, cycle, single, out, compiler, vectors, &work);
    _ = std::fs::remove_dir_all(&work);
    result
}

#[allow(clippy::too_many_arguments)]
fn exported(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], cycle: f64, single: bool, out: &std::path::Path, compiler: Option<&std::path::Path>, vectors: Option<&std::path::Path>, work: &std::path::Path) -> Result<(Vec<std::path::PathBuf>, Option<String>), String> {
    super::fmu::exportable(&prepare(&load(text), dir, libs, false)?)?;
    // (its Reals double, the C for a processor with a floating-point unit; single, a microcontroller's)
    let written = export_code(text, dir, libs, if single { CodeTarget::C } else { CodeTarget::C64 }, cycle, &work.join("c"))?;
    let header = written.iter().find(|p| p.extension().is_some_and(|e| e == "h") && !p.ends_with("rumoca_galec_kernels.h")).ok_or("the C export wrote no header")?;
    let name = header.file_stem().and_then(|s| s.to_str()).ok_or("the header's name")?.to_string();
    let h = std::fs::read_to_string(header).map_err(|e| e.to_string())?;
    let c = std::fs::read_to_string(header.with_extension("c")).map_err(|e| e.to_string())?;
    let tag = h.lines().find_map(|l| l.trim().strip_prefix("typedef struct ")?.strip_suffix("StateTag {")).ok_or("no state struct in the header")?.to_string();
    let vars = variables(&h)?;
    // (the C's: single precision chosen, its Reals float, whatever its interface's variables are,
    // Integer and Boolean alone among them)
    let real = if single { "Float32" } else { "Float64" };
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
    let mut note = format!("{name}.fmu: an embedded FMU (FMI 3.0, co-simulation), one cycle of {} s per step, {} bytes of static memory, its stack {stack}; its sources, its profile ({PROFILE}) and a binary for {how} ({}).", num(cycle), probe.static_bytes, platforms.join(", "));
    let mut written = vec![path];
    if let Some(table) = vectors {
        let (csv, said) = vectors_csv(text, dir, libs, cycle, table, &cc, work, &name, &tag, &vars)?;
        let file = out.join(format!("{name}.vectors.csv"));
        std::fs::write(&file, csv).map_err(|e| format!("{}: {e}", file.display()))?;
        note += &format!(" {}: {said}", file.file_name().and_then(|f| f.to_str()).unwrap_or_default());
        written.push(file);
    }
    Ok((written, Some(note)))
}

/// A table of inputs, one row a cycle: its columns' names (a `time` column left out) and each row's
/// values (true and false as 1 and 0).
fn input_table(path: &std::path::Path) -> Result<(Vec<String>, Vec<Vec<f64>>), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = text.lines().enumerate().map(|(k, l)| (k + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#'));
    let head: Vec<String> = lines.next().ok_or_else(|| format!("{}: no header", path.display()))?.1.split(',').map(|c| c.trim().trim_matches('"').to_string()).collect();
    let keep: Vec<usize> = (0..head.len()).filter(|&k| head[k] != "time").collect();
    let mut rows = vec![];
    for (line, l) in lines {
        let cells: Vec<&str> = l.split(',').map(str::trim).collect();
        if cells.len() != head.len() {
            return Err(format!("{}, line {line}: {} values for {} columns", path.display(), cells.len(), head.len()));
        }
        // (a number: NaN or infinity no input the diagram's run takes, nor a value its C reads in)
        let value = |c: &str| match c { "true" => Some(1.0), "false" => Some(0.0), _ => c.parse::<f64>().ok().filter(|x| x.is_finite()) };
        rows.push(keep.iter().map(|&k| value(cells[k]).ok_or_else(|| format!("{}, line {line}: {:?} is no finite number", path.display(), cells[k]))).collect::<Result<Vec<f64>, String>>()?);
    }
    Ok((keep.iter().map(|&k| head[k].clone()).collect(), rows))
}

/// The reference vectors of a table of inputs: each cycle's outputs as the host build of the same C
/// computes them (the profile's flags; its inputs and outputs as numbers and as their bits, to
/// compare bit for bit), beside fabelica's own run of the diagram with the same inputs (cycle k at
/// k times the cycle, its inputs the row's; within a tolerance: it computes in double, its
/// continuous blocks as they are). The table, and what the run's outputs differ from the code's.
#[allow(clippy::too_many_arguments)]
fn vectors_csv(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], cycle: f64, table: &std::path::Path, cc: &std::path::Path, work: &std::path::Path, name: &str, tag: &str, vars: &[Var]) -> Result<(String, String), String> {
    let (columns, rows) = input_table(table)?;
    let ins: Vec<&Var> = columns.iter().map(|c| vars.iter().find(|v| v.kind == "input" && v.name == *c).ok_or_else(|| format!("{}: {c} is no input of {name}", table.display()))).collect::<Result<_, _>>()?;
    let outs: Vec<&Var> = vars.iter().filter(|v| v.kind == "output").collect();
    if rows.is_empty() {
        return Err(format!("{}: no rows", table.display()));
    }
    // (the host's: the inputs as the code takes them, each cycle's outputs, printed with their bits)
    let ty = |v: &Var| match v.fmi { "Float32" => "float", "Float64" => "double", "Int32" => "int32_t", _ => "bool" };
    let arrays: String = ins.iter().enumerate().map(|(j, _)| format!("static const double in{j}[{}] = {{{}}};\n", rows.len(), rows.iter().map(|r| format!("{:?}", r[j])).collect::<Vec<_>>().join(", "))).collect();
    let set: String = ins.iter().enumerate().map(|(j, v)| format!("        s.{} = ({})in{j}[k];\n", v.c, if v.fmi == "Boolean" { "bool" } else { ty(v) })).collect();
    let print = |v: &Var| match v.fmi {
        "Float32" => format!(r#"        {{ uint32_t b; memcpy(&b, &s.{0}, 4); printf(",%.9g,%08x", (double)s.{0}, (unsigned)b); }}"#, v.c) + "\n",
        "Float64" => format!(r#"        {{ uint64_t b; memcpy(&b, &s.{0}, 8); printf(",%.17g,%016llx", s.{0}, (unsigned long long)b); }}"#, v.c) + "\n",
        "Int32" => format!(r#"        printf(",%ld,%08lx", (long)s.{0}, (unsigned long)(uint32_t)s.{0});"#, v.c) + "\n",
        _ => format!(r#"        printf(",%d,%d", s.{0} ? 1 : 0, s.{0} ? 1 : 0);"#, v.c) + "\n",
    };
    let prints: String = ins.iter().chain(&outs).map(|v| print(v)).collect();
    let main = format!(
        r#"#define __USE_MINGW_ANSI_STDIO 1
#include <stdio.h>
#include <string.h>
#include <stdint.h>
#include "{name}.h"
{arrays}int main(void) {{
    static {tag}State s;
    memset(&s, 0, sizeof s);
    {tag}_startup(&s);
    for (int k = 0; k < {n}; ++k) {{
{set}        {tag}_dostep(&s);
        printf("%d", k);
{prints}        printf(",%s\n", (s.rumoca_galec_error_signal_status & RUMOCA_GALEC_FAULT) != 0u ? "fault" : "");
    }}
    return 0;
}}
"#,
        n = rows.len()
    );
    std::fs::write(work.join("vectors.c"), main).map_err(|e| e.to_string())?;
    let exe = work.join(if cfg!(windows) { "vectors.exe" } else { "vectors" });
    let flags: Vec<&str> = HOST_FLAGS.iter().copied().filter(|f| *f != "-c" && *f != "-fstack-usage").collect();
    let o = cc_command(&cc).current_dir(work).args(&flags).args(["-Isources", "vectors.c"]).arg(format!("sources/{name}.c")).arg("-o").arg(&exe).args(if cfg!(target_os = "linux") { &["-lm"][..] } else { &[][..] }).output().map_err(|e| format!("{}: {e}", cc.display()))?;
    if !o.status.success() {
        return Err(format!("{} does not build the vectors' program: {}", cc.display(), String::from_utf8_lossy(&o.stderr).lines().filter(|l| l.contains("error")).take(3).collect::<Vec<_>>().join("; ")));
    }
    let ran = std::process::Command::new(&exe).output().map_err(|e| e.to_string())?;
    let host = String::from_utf8_lossy(&ran.stdout).into_owned();
    // (a program that stopped part of the way, a crash: no vectors, not those it printed till then)
    if !ran.status.success() || host.lines().count() != rows.len() {
        return Err(format!("the vectors' program (the host's build) stopped after {} of {} cycles ({}){}", host.lines().count(), rows.len(), ran.status, String::from_utf8_lossy(&ran.stderr).lines().next().map_or(String::new(), |l| format!(": {l}"))));
    }
    // (the diagram's own run: its inputs the table's, set after each cycle for the next)
    let items = load(text);
    let (c, _, others) = crate::modelica::compile_driven(&items, dir, libs, &[])?;
    let (solver_mode, backend_options) = crate::modelica::solver_options(text);
    let row = |k: usize| columns.iter().cloned().zip(rows[k].iter().copied()).collect::<Vec<(String, f64)>>();
    // (the table's inputs over the diagram's own: a model written without a diagram's placements
    // has its inputs all the same, the compiled model's)
    let mut first: Vec<(String, f64)> = others.into_iter().filter(|(o, _)| !columns.contains(o)).collect();
    first.extend(row(0));
    let opts = rumoca_sim::SimOptions { t_start: 0.0, t_end: rows.len() as f64 * cycle, initial_inputs: first, solver_mode, backend_options, max_wall_seconds: Some(600.0), ..Default::default() };
    let mut session = crate::modelica::session_from(&c, opts, vec![])?;
    if let Some(n) = columns.iter().find(|n| !session.input_names().contains(n)) {
        return Err(format!("{n}: no input of the diagram's run (its inputs: {})", session.input_names().join(", ")));
    }
    let names: Vec<String> = outs.iter().map(|v| v.name.clone()).collect();
    let mut run = vec![];
    for k in 0..rows.len() {
        if k > 0 {
            let set: Vec<(&str, f64)> = columns.iter().map(String::as_str).zip(rows[k].iter().copied()).collect();
            session.set_inputs(&set).map_err(|e| e.to_string())?;
        }
        session.advance_to(k as f64 * cycle).map_err(|e| format!("the diagram's run at {} s: {e}", k as f64 * cycle))?;
        run.push(session.selected_values(&names).map_err(|e| e.to_string())?);
    }
    let mut csv = String::from("cycle,time");
    for v in ins.iter().chain(&outs) {
        csv += &format!(",{0},{0}_bits", v.name);
    }
    for v in &outs {
        csv += &format!(",{}_diagram", v.name);
    }
    csv += ",fault\n";
    let mut worst = 0.0f64;
    for (k, line) in host.lines().enumerate() {
        let mut cells: Vec<&str> = line.split(',').collect();
        let fault = cells.pop().unwrap_or("");
        let time = format!("{:?}", k as f64 * cycle);
        let diagram: Vec<String> = run.get(k).map(|r| r.iter().map(|x| x.map_or(String::new(), |x| format!("{x:?}"))).collect()).unwrap_or_default();
        for j in 0..outs.len() {
            let code = cells.get(1 + 2 * (ins.len() + j)).and_then(|c| c.parse::<f64>().ok());
            if let (Some(a), Some(Some(b))) = (code, run.get(k).map(|r| r[j])) {
                worst = worst.max((a - b).abs() / b.abs().max(1.0));
            }
        }
        csv += &format!("{},{time},{},{},{fault}\n", cells[0], cells[1..].join(","), diagram.join(","));
    }
    Ok((csv, format!("{} cycles, the code's outputs with their bits (the host's build, the profile's flags) beside the diagram's run, which differs from them by {worst:.1e} at most (relative to the value, at least 1).", rows.len())))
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
        // (and `time`, value reference 0, which a get may ask for beside all of them)
        vars.len() + 1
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
    // (MinGW's printf on msvcrt knows no %zu nor %llx without its C99 one)
    let main = format!("#define __USE_MINGW_ANSI_STDIO 1\n#include <stdio.h>\n#define FMI3_OVERRIDE_FUNCTION_PREFIX 1\n#include \"{name}_fmi3.c\"\nint main(void) {{\n    memset(&rmc_state, 0, sizeof rmc_state);\n    {tag}_startup(&rmc_state);\n    printf(\"%zu %zu\\n\", sizeof rmc_state + sizeof rmc + sizeof rmc_dirty + sizeof rmc_time, sizeof rmc_state);\n{prints}    return 0;\n}}\n");
    std::fs::write(work.join("probe.c"), main).map_err(|e| e.to_string())?;
    let exe = work.join(if cfg!(windows) { "probe.exe" } else { "probe" });
    let o = cc_command(&cc).current_dir(work).args(["-O2", "-std=c11", "-ffp-contract=off", "-Iinclude", "-Isources", "probe.c"]).arg(format!("sources/{name}.c")).arg("-o").arg(&exe).args(if cfg!(target_os = "linux") { &["-lm"][..] } else { &[][..] }).output().map_err(|e| format!("{}: {e}", cc.display()))?;
    if !o.status.success() {
        return Err(format!("{} does not build its probe: {}", cc.display(), String::from_utf8_lossy(&o.stderr).lines().filter(|l| l.contains("error")).take(3).collect::<Vec<_>>().join("; ")));
    }
    let o = std::process::Command::new(&exe).output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&o.stdout).into_owned();
    let mut lines = said.lines();
    let sizes: Vec<usize> = lines.next().unwrap_or("").split_whitespace().filter_map(|n| n.parse().ok()).collect();
    let [static_bytes, state_bytes] = sizes[..] else { return Err(format!("its probe said {said:?}")) };
    // (printf's inf and nan as xs:double writes them, INF and NaN)
    let xs = |v: &str| match v {
        "inf" => "INF".to_string(),
        "-inf" => "-INF".to_string(),
        "nan" | "-nan" => "NaN".to_string(),
        v => v.to_string(),
    };
    let starts = lines.filter_map(|l| l.split_once(' ')).filter_map(|(vr, v)| Some((vr.parse().ok()?, xs(v)))).collect();
    Ok(Probe { static_bytes, state_bytes, starts })
}

/// What its objects, built as HOST_FLAGS say, need and use: the symbols it takes from outside (the C
/// library's functions a freestanding build calls, whatever the host's processor computes itself), its
/// stack at most (every function's frame summed: no recursion in the code, a call chain uses no
/// more; none where a frame is dynamic or not measured), the compiler's name.
struct Measured {
    externals: Vec<String>,
    stack: Option<u64>,
    compiler: String,
    /// the flags it was built with: HOST_FLAGS, without -fstack-usage where the compiler has none
    flags: String,
}

fn measure(cc: &std::path::Path, work: &std::path::Path, name: &str) -> Result<Measured, String> {
    let objects = work.join("objects");
    std::fs::create_dir_all(&objects).map_err(|e| e.to_string())?;
    let units = [format!("{name}.c"), format!("{name}_fmi3.c")];
    // (a compiler without -fstack-usage, Apple's clang before 13: built without it, the stack not measured)
    let without: Vec<&str> = HOST_FLAGS.iter().copied().filter(|f| *f != "-fstack-usage").collect();
    let mut flags: &[&str] = &HOST_FLAGS;
    for u in &units {
        let obj = objects.join(u.replace(".c", ".o"));
        let build = |flags: &[&str]| cc_command(&cc).current_dir(work).args(flags).args(["-Iinclude", "-Isources"]).arg(format!("sources/{u}")).arg("-o").arg(&obj).output().map_err(|e| format!("{}: {e}", cc.display()));
        let mut o = build(flags)?;
        if !o.status.success() && flags.len() == HOST_FLAGS.len() {
            let again = build(&without)?;
            if again.status.success() {
                flags = &without;
                o = again;
            }
        }
        if !o.status.success() {
            return Err(format!("{} does not build {u}: {}", cc.display(), String::from_utf8_lossy(&o.stderr).lines().filter(|l| l.contains("error")).take(3).collect::<Vec<_>>().join("; ")));
        }
    }
    // (the objects' symbol tables, read here: ELF, Mach-O or COFF as the compiler wrote them, no nm
    // needed; undefined ones the code calls, global ones it defines; Mach-O names carry a leading underscore)
    let mut undefined = std::collections::BTreeSet::new();
    let mut defined = std::collections::BTreeSet::new();
    for u in &units {
        use object::{Object, ObjectSymbol};
        let bytes = std::fs::read(objects.join(u.replace(".c", ".o"))).map_err(|e| format!("{u}'s object: {e}"))?;
        let file = object::File::parse(&*bytes).map_err(|e| format!("{u}'s object does not read: {e}"))?;
        let macho = file.format() == object::BinaryFormat::MachO;
        for s in file.symbols() {
            let Ok(name) = s.name() else { continue };
            let name = if macho { name.strip_prefix('_').unwrap_or(name) } else { name }.to_string();
            if s.is_undefined() {
                undefined.insert(name);
            } else if s.is_global() && s.is_definition() {
                defined.insert(name);
            }
        }
    }
    let externals = undefined.difference(&defined).cloned().collect();
    // (-fstack-usage: `file:line:col:function<TAB>bytes<TAB>static|dynamic|bounded` per function; beside
    // the object, or where an older GCC writes it, the working folder; a unit without one: not measured)
    let mut stack = (flags.len() == HOST_FLAGS.len()).then_some(0u64);
    let mut frames = 0;
    for u in &units {
        let su = u.replace(".c", ".su");
        let Some(su) = [objects.join(&su), work.join(&su)].iter().find_map(|f| std::fs::read_to_string(f).ok()) else {
            stack = None;
            continue;
        };
        for l in su.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            frames += 1;
            stack = match (stack, f.get(1).and_then(|b| b.parse::<u64>().ok()), f.get(2)) {
                (Some(s), Some(b), Some(&"static")) => Some(s + b),
                _ => None,
            };
        }
    }
    let compiler = cc_command(&cc).arg("--version").output().ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(str::to_string)).unwrap_or_default();
    Ok(Measured { externals, stack: stack.filter(|_| frames > 0), compiler, flags: flags.join(" ") })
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
        "cycle": { "seconds": ts.parse::<f64>().unwrap_or(0.0), "text": ts, "doStep": "one cycle per fmi3DoStep; its communication step the cycle within a relative 1e-9 and 4 units in the last place of the communication point (an importer's difference of two times), else fmi3Error; the outputs after it are that cycle's, which read the inputs set before it" },
        "real": if real == "Float32" { "binary32" } else { "binary64" },
        "continuousStates": 0,
        "instances": 1,
        "heap": false,
        "memory": { "staticBytes": probe.static_bytes, "stateBytes": probe.state_bytes, "measuredOn": host },
        "stackBytes": measured.stack,
        "stackMethod": "every function's frame (-fstack-usage) summed: the code has no recursion, so no call chain uses more; null where a frame is dynamic or was not measured",
        "externalSymbols": measured.externals,
        "externalSymbolsMethod": "the symbol tables of the objects built freestanding (hostBuild.flags): every function of the C library the code calls, the mathematics and memory functions a processor might compute itself among them",
        "loops": { "for": count, "largestBound": largest, "while": whiles, "getAndSet": "bounded by the number of variables" },
        "functionPrefix": format!("{name}_ (unless FMI3_OVERRIDE_FUNCTION_PREFIX is defined)"),
        "hostBuild": { "compiler": measured.compiler, "flags": measured.flags, "on": host, "sources": [format!("sources/{name}.c"), format!("sources/{name}_fmi3.c")] },
        "variables": { "inputs": names("input"), "outputs": names("output"), "parameters": names("tunable_parameter"), "calculatedParameters": names("dependent_parameter") },
    });
    serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVEL_PI: &str = "model LevelPI\n  Fabelica.Interfaces.RealInput SP annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealInput PV annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealOutput Y annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Automation.Sampled.PIDController pi(Kp = 2, Tn = 20, Ts = 0.016) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(SP, pi.SP);\n  connect(PV, pi.PV);\n  connect(pi.Y, Y);\nend LevelPI;\n";

    /// The embedded FMU as an FMU block of a diagram's run, its cycle the Interval: the run's last
    /// step, cut at a StopTime that is no whole number of cycles, not taken (the FMU cannot vary its
    /// step, it would refuse it): the run ends at its StopTime, the controller's output there.
    #[test]
    fn an_embedded_fmu_runs_as_a_block_to_a_stop_between_cycles() {
        let dir = std::env::temp_dir().join(format!("fabelica-embedded-block-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let Ok(cc) = c_compiler(None) else { return };
        let (files, _) = export_embedded_fmu(LEVEL_PI, None, &[], 0.016, true, &dir, Some(&cc), None).unwrap_or_else(|e| panic!("{e}"));
        std::fs::rename(&files[0], dir.join("Pi.fmu")).unwrap();
        let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let src = format!("model Use\n  Pi p {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  p.SP = 1;\n  p.PV = 0.5;\n  connect(p.Y, Y);\n  annotation(experiment(StopTime = 0.1, Interval = 0.016));\nend Use;\n");
        let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
        let (t, y) = trace("Y", id, None).unwrap().unwrap();
        assert!((*t.last().unwrap() - 0.1).abs() < 1e-9 && *y.last().unwrap() > 0.0 && !log.iter().any(|l| l.contains("stopped")), "{t:?} {y:?} {log:?}");
        _ = std::fs::remove_dir_all(&dir);
    }

    /// A sampled PI as an embedded FMU: one instance (a second refused), no heap, its profile with
    /// the cycle, its sizes, the symbols it takes (memory functions alone) and its loops bounded;
    /// one fmi3DoStep of exactly the cycle a cycle, as the exported C's own dostep computes it,
    /// another step size refused; a parameter set before a step taken on.
    #[test]
    fn a_controller_exports_as_an_embedded_fmu() {
        let out = std::env::temp_dir().join(format!("fabelica-embedded-test-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&out);
        let Ok(cc) = c_compiler(None) else { return };
        let (files, note) = export_embedded_fmu(LEVEL_PI, None, &[], 0.016, true, &out, Some(&cc), None).unwrap_or_else(|e| panic!("{e}"));
        let path = files[0].clone();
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
        // (its variables and time: one get may ask for as many)
        let all = xml.split("</ModelVariables>").next().unwrap().matches("valueReference=\"").count();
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
    {{ fmi3ValueReference refs[{all}] = {{0}}; fmi3Float64 at[{all}]; if (fmi3GetFloat64(a, refs, {all}, at, {all}) != fmi3OK) return 8; }}
    /* (late in a run the cycle as the difference of two times is a rounding of the time's size off) */
    {{ fmi3Float64 t0 = 1e6 + 0.016 * 3, t1 = t0 + 0.016; if (fmi3DoStep(a, t0, t1 - t0, fmi3True, &e, &t, &r, &last) != fmi3OK) return 7; }}
    if (fmi3DoStep(a, 0.8, 0.02, fmi3True, &e, &t, &r, &last) != fmi3Error) return 6;
    fmi3FreeInstance(a);
    return 0;
}}
"#);
        std::fs::write(src.join("driver.c"), driver).unwrap();
        let exe = src.join("driver");
        let built = cc_command(&cc).current_dir(&src).args(["-O2", "-std=c11", "-ffp-contract=off", "-Iinclude", "-I.", "driver.c", "LevelPI.c", "LevelPI_fmi3.c", "-o"]).arg(&exe).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let ran = std::process::Command::new(&exe).output().unwrap();
        assert!(ran.status.success(), "the driver: {:?} {}", ran.status.code(), String::from_utf8_lossy(&ran.stdout));
        _ = std::fs::remove_dir_all(&out);
    }

    /// The same controller in double precision (the default), written without a diagram's
    /// placements: Float64 variables, a binary64 profile, and its reference vectors: the code's
    /// outputs with their bits beside the diagram's run, which agrees to rounding.
    #[test]
    fn a_controller_exports_in_double_precision_with_its_vectors() {
        let out = std::env::temp_dir().join(format!("fabelica-embedded-double-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let Ok(cc) = c_compiler(None) else { return };
        let table = out.join("in.csv");
        let rows: String = (0..100).map(|k| format!("{},{},{}\n", k as f64 * 0.016, if k < 50 { 1.0 } else { 1.2 }, 0.5 + 0.3 * (k as f64 / 8.0).sin())).collect();
        std::fs::write(&table, format!("time,SP,PV\n{rows}")).unwrap();
        // (written without a diagram's placements, as a model of its own text)
        let bare = "model LevelPI\n  Fabelica.Interfaces.RealInput SP(start = 50);\n  Fabelica.Interfaces.RealInput PV(start = 0);\n  Fabelica.Interfaces.RealOutput Y;\n  Fabelica.Automation.Sampled.PIDController pid(Kp = 2, Tn = 20, Ts = 0.016);\nequation\n  connect(SP, pid.SP);\n  connect(PV, pid.PV);\n  connect(pid.Y, Y);\n  pid.FF = 0;\n  pid.Manual = false;\n  pid.YManual = 0;\n  pid.Hold = false;\nend LevelPI;\n";
        let (files, note) = export_embedded_fmu(bare, None, &[], 0.016, false, &out, Some(&cc), Some(&table)).unwrap_or_else(|e| panic!("{e}"));
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&files[0]).unwrap()).unwrap();
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("modelDescription.xml").unwrap(), &mut xml).unwrap();
        assert!(xml.contains("<Float64 name=\"SP\" valueReference=\"1\"") && !xml.contains("<Float32"), "{xml}");
        let csv = std::fs::read_to_string(&files[1]).unwrap();
        let head: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
        assert_eq!(head, ["cycle", "time", "SP", "SP_bits", "PV", "PV_bits", "Y", "Y_bits", "Y_diagram", "fault"], "{csv}");
        let col = |n: &str| head.iter().position(|h| *h == n).unwrap();
        for line in csv.lines().skip(1) {
            let c: Vec<&str> = line.split(',').collect();
            let (y, bits, run) = (c[col("Y")].parse::<f64>().unwrap(), u64::from_str_radix(c[col("Y_bits")], 16).unwrap(), c[col("Y_diagram")].parse::<f64>().unwrap());
            assert!(f64::from_bits(bits) == y && (y - run).abs() <= 1e-12 * run.abs().max(1.0) && c[col("fault")].is_empty(), "{line}");
        }
        assert_eq!(csv.lines().count(), 101, "{note:?}");
        _ = std::fs::remove_dir_all(&out);
    }

    const LAB_SCAN: &str = "model LabScan\n  Modelica.Blocks.Interfaces.IntegerInput RawSensor annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.BooleanInput SensorValid annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.BooleanInput FeedbackValid annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.IntegerOutput Setpoint annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.BooleanOutput Accepted annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  parameter Real Ts = 0.001;\nequation\n  when sample(0, Ts) then\n    Accepted = SensorValid and FeedbackValid and RawSensor <= 16015;\n    Setpoint = if SensorValid and FeedbackValid and RawSensor <= 16015 then integer(RawSensor / 16) else 0;\n  end when;\nend LabScan;\n";

    /// A scan of Integer and Boolean signals (a sensor's raw value shifted by 4 bits, where both its
    /// validity bits are set and the result is at most 1000) as an embedded FMU: its Int32 and
    /// Boolean variables through FMI, statically linked, in all 262 144 cases as the reference in C.
    #[test]
    fn integer_and_boolean_signals_export_in_all_cases() {
        let out = std::env::temp_dir().join(format!("fabelica-embedded-scan-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&out);
        let Ok(cc) = c_compiler(None) else { return };
        let (files, _) = export_embedded_fmu(LAB_SCAN, None, &[], 0.001, false, &out, Some(&cc), None).unwrap_or_else(|e| panic!("{e}"));
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&files[0]).unwrap()).unwrap();
        let read = |zip: &mut zip::ZipArchive<std::fs::File>, n: &str| { let mut s = String::new(); std::io::Read::read_to_string(&mut zip.by_name(n).unwrap(), &mut s).unwrap(); s };
        let xml = read(&mut zip, "modelDescription.xml");
        assert!(xml.contains("<Int32 name=\"RawSensor\" valueReference=\"1\" causality=\"input\"") && xml.contains("<Boolean name=\"Accepted\" valueReference=\"5\" causality=\"output\""), "{xml}");
        // (its integer() a floor and a trunc of the C library: named, as a target without the library has to bring them)
        let p: serde_json::Value = serde_json::from_str(&read(&mut zip, PROFILE)).unwrap();
        let ext: Vec<&str> = p["externalSymbols"].as_array().unwrap().iter().filter_map(|s| s.as_str()).collect();
        assert!(ext.contains(&"floor") && ext.contains(&"trunc"), "{ext:?}");
        // (its Reals by the C chosen, not by its interface, Int32 and Boolean alone: double here, single below)
        assert_eq!(p["real"].as_str(), Some("binary64"), "{p}");
        let single = out.join("single");
        let (one, _) = export_embedded_fmu(LAB_SCAN, None, &[], 0.001, true, &single, Some(&cc), None).unwrap_or_else(|e| panic!("{e}"));
        let mut z1 = zip::ZipArchive::new(std::fs::File::open(&one[0]).unwrap()).unwrap();
        let p1: serde_json::Value = serde_json::from_str(&read(&mut z1, PROFILE)).unwrap();
        assert_eq!(p1["real"].as_str(), Some("binary32"), "{p1}");
        let src = out.join("src");
        std::fs::create_dir_all(src.join("include")).unwrap();
        for n in ["LabScan.c", "LabScan.h", "LabScan_fmi3.c"] {
            std::fs::write(src.join(n), read(&mut zip, &format!("sources/{n}"))).unwrap();
        }
        for (n, t) in Fmi::Three.headers() {
            std::fs::write(src.join("include").join(n), t).unwrap();
        }
        let token = attribute(&xml, "instantiationToken").unwrap();
        let driver = format!(r#"#include <stdio.h>
#define FMI3_FUNCTION_PREFIX LabScan_
#include "fmi3Functions.h"
int main(void) {{
    fmi3Instance a = fmi3InstantiateCoSimulation("a", "{token}", NULL, fmi3False, fmi3False, fmi3False, fmi3False, NULL, 0, NULL, NULL, NULL);
    if (a == NULL || fmi3EnterInitializationMode(a, fmi3False, 0, 0, fmi3False, 0) != fmi3OK || fmi3ExitInitializationMode(a) != fmi3OK) return 1;
    fmi3ValueReference raw = 1, valid[2] = {{2, 3}}, setpoint = 4, accepted = 5;
    fmi3Boolean e, t, r; fmi3Float64 last;
    long k = 0;
    for (fmi3Int32 x = 0; x < 65536; ++x) {{
        for (int bits = 0; bits < 4; ++bits, ++k) {{
            fmi3Boolean v[2] = {{(bits & 1) != 0, (bits & 2) != 0}};
            fmi3SetInt32(a, &raw, 1, &x, 1);
            fmi3SetBoolean(a, valid, 2, v, 2);
            if (fmi3DoStep(a, 0.001 * (double)k, 0.001, fmi3True, &e, &t, &r, &last) != fmi3OK) return 2;
            fmi3Int32 sp; fmi3Boolean ok;
            fmi3GetInt32(a, &setpoint, 1, &sp, 1);
            fmi3GetBoolean(a, &accepted, 1, &ok, 1);
            fmi3Boolean want = v[0] && v[1] && x <= 16015;
            if (ok != want || sp != (want ? (x >> 4) : 0)) {{ printf("raw %d, bits %d: %d %d\n", (int)x, bits, (int)sp, (int)ok); return 3; }}
        }}
    }}
    printf("%ld\n", k);
    return 0;
}}
"#);
        std::fs::write(src.join("driver.c"), driver).unwrap();
        let exe = src.join("driver");
        let built = cc_command(&cc).current_dir(&src).args(["-O2", "-std=c11", "-ffp-contract=off", "-Iinclude", "-I.", "driver.c", "LabScan.c", "LabScan_fmi3.c", "-o"]).arg(&exe).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let ran = std::process::Command::new(&exe).output().unwrap();
        assert!(ran.status.success() && String::from_utf8_lossy(&ran.stdout).trim() == "262144", "the driver: {:?} {}", ran.status.code(), String::from_utf8_lossy(&ran.stdout));
        _ = std::fs::remove_dir_all(&out);
    }
}
