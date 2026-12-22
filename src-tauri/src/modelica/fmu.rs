//! The FMU export: a diagram as a Functional Mock-up Unit (FMI 2.0 or 3.0) for co-simulation and
//! model exchange, from rumoca's C (its fmi2 and fmi3 targets): its sources, and a binary for this
//! computer when a C compiler is found.

use super::*;

/// The FMI standard an FMU follows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fmi {
    Two,
    Three,
}

impl std::str::FromStr for Fmi {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim() {
            "2" | "2.0" => Ok(Fmi::Two),
            "3" | "3.0" => Ok(Fmi::Three),
            _ => Err(format!("FMI {s}: 2 or 3")),
        }
    }
}

impl Fmi {
    fn target(self) -> &'static str {
        match self {
            Fmi::Two => "fmi2",
            Fmi::Three => "fmi3",
        }
    }

    /// The folders under `binaries/` this computer's library goes into: FMI 2's one name per
    /// system; FMI 3's architecture and system (a macOS library built for both architectures into
    /// both of its folders).
    pub(super) fn platforms(self, universal: bool) -> Vec<String> {
        let os = std::env::consts::OS;
        match self {
            // (Simulink on Apple silicon loads an FMI 2 library from binaries/maca64, MATLAB's name for
            // the platform, not the standard's darwin64: both there where it has Apple silicon's code)
            Fmi::Two if os == "macos" && (universal || std::env::consts::ARCH == "aarch64") => vec!["darwin64".into(), "maca64".into()],
            Fmi::Two => vec![match os {
                "macos" => "darwin64",
                "windows" => "win64",
                _ => "linux64",
            }
            .into()],
            Fmi::Three => {
                let system = match os {
                    "macos" => "darwin",
                    other => other,
                };
                let arches: &[&str] = if universal { &["aarch64", "x86_64"] } else { &[std::env::consts::ARCH] };
                arches.iter().map(|a| format!("{a}-{system}")).collect()
            }
        }
    }

    /// The FMI headers its C includes, as the standard gives them (2-clause BSD, src-tauri/fmi).
    pub(super) fn headers(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Fmi::Two => &[
                ("fmi2Functions.h", include_str!("../../fmi/fmi2/fmi2Functions.h")),
                ("fmi2FunctionTypes.h", include_str!("../../fmi/fmi2/fmi2FunctionTypes.h")),
                ("fmi2TypesPlatform.h", include_str!("../../fmi/fmi2/fmi2TypesPlatform.h")),
            ],
            Fmi::Three => &[
                ("fmi3Functions.h", include_str!("../../fmi/fmi3/fmi3Functions.h")),
                ("fmi3FunctionTypes.h", include_str!("../../fmi/fmi3/fmi3FunctionTypes.h")),
                ("fmi3PlatformTypes.h", include_str!("../../fmi/fmi3/fmi3PlatformTypes.h")),
            ],
        }
    }
}

/// Whether a diagram goes into an FMU: not a library's class, and nothing in it that runs beside the
/// model (an FMU, embedded or not, takes along only the model's own equations).
pub(super) fn exportable(p: &Prepared) -> Result<(), String> {
    if p.library {
        return Err(format!("{} is a class of the Fabelica library: place it in a diagram of your own and export that", p.name));
    }
    // (a SPICE block's circuit runs in ngspice, an MCU block's program in its chip's emulation, an
    // FMU block's FMU in its own code, beside the model: the FMU would hold the block's outputs as
    // inputs of its own, left at 0)
    if let Some((inst, b)) = p.placed.first() {
        let (kind, runs) = b.kind();
        return Err(format!("{} is not exported as an FMU: its {kind} {inst} runs in {runs} beside the model, which an FMU does not take along", p.name));
    }
    // (a material flow's workpieces move in fabelica's physics, an MQTT block talks to its broker from
    // fabelica: beside the model too, so the FMU's sensors would see no workpiece and no message)
    if let Some(f) = p.flows.first() {
        return Err(format!("{} is not exported as an FMU: its material flow ({}) moves in fabelica's physics beside the model, which an FMU does not take along", p.name, f.inst));
    }
    if let Some(m) = p.mqtts.first() {
        return Err(format!("{} is not exported as an FMU: its MQTT block {} talks to its broker from fabelica beside the model, which an FMU does not take along", p.name, m.inst));
    }
    Ok(())
}

/// A diagram as `<Model>.fmu` in the folder `out`, as it runs (its open inputs the FMU's inputs,
/// its parameters the FMU's), for co-simulation and model exchange alike; the file and a note: a
/// binary for this computer built by the C compiler `compiler` names or one found (cc, clang, gcc),
/// or why the FMU has its sources only. What rumoca's C cannot run yet (a homotopy, a delay) is
/// refused, said.
pub fn export_fmu(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], fmi: Fmi, out: &std::path::Path, compiler: Option<&std::path::Path>) -> Result<(std::path::PathBuf, Option<String>), String> {
    let p = prepare(&load(text), dir, libs, false)?;
    exportable(&p)?;
    let (src, model, roots) = p.compiled_with(p.prefix, libs);
    let c = rumoca::Compiler::new().model(&model).source_roots(&roots).compile_str(&src, &p.source()).map_err(|e| [format!("{e:#}")].into_iter().chain(p.broken.clone()).collect::<Vec<_>>().join("\n"))?;
    let name = model.rsplit('.').next().unwrap_or(&model).to_string();
    // (rumoca's reason, its C profile's own words where it gives them)
    let files = rumoca::render_target_files(&c, &model, fmi.target(), None).map_err(|e| {
        let e = format!("{e:#}");
        let why = if e.contains("unsupported-feature:external_tables") {
            "it reads an external table"
        } else {
            e.rsplit_once("FMI C profile: ").map_or(e.as_str(), |(_, w)| w)
        };
        format!("{name} is not exported as an FMU yet: {why} (what rumoca's C for an FMU does not run yet)")
    })?;
    let files: Vec<(String, Vec<u8>)> = files.into_iter().map(|f| {
        let content = if f.path == "modelDescription.xml" { full_array_starts(&constant_strings(&f.content)) } else { f.content };
        (f.path, content.into_bytes())
    }).collect();
    let files = reproducible(files);
    let xml = files.iter().find(|f| f.0 == "modelDescription.xml").map(|f| String::from_utf8_lossy(&f.1).into_owned()).ok_or("rumoca wrote no modelDescription.xml")?;
    let id = attribute(&xml, "modelIdentifier").ok_or("its modelDescription.xml names no modelIdentifier")?;
    // (FMI 2 names platforms for x86 alone, win64 and linux64: an ARM library has no folder there; an
    // FMU block's own build needs none)
    let arm2 = fmi == Fmi::Two && std::env::consts::OS != "macos" && std::env::consts::ARCH != "x86_64";
    let (binaries, note) = match if arm2 { Err(format!("FMI 2.0 has no platform folder for {} on {}, FMI 3.0 has", std::env::consts::OS, std::env::consts::ARCH)) } else { built(&files, &id, fmi, compiler) } {
        Ok((library, platforms, how)) => (
            platforms.iter().map(|p| (format!("binaries/{p}/{id}.{}", library_extension()), library.clone())).collect::<Vec<_>>(),
            format!("{name}.fmu has its sources and a binary for {how} ({}), for co-simulation and model exchange.", platforms.join(", ")),
        ),
        Err(why) => (vec![], format!("{name}.fmu has its sources only: {why}. An importer that builds an FMU's sources builds it, or a C compiler named with --cc.")),
    };
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).last_modified_time(zip::DateTime::default());
    use std::io::Write;
    for (path, bytes) in files.iter().chain(&binaries) {
        z.start_file(path.as_str(), opt).map_err(|e| e.to_string())?;
        z.write_all(bytes).map_err(|e| e.to_string())?;
    }
    let bytes = z.finish().map_err(|e| e.to_string())?.into_inner();
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let path = out.join(format!("{name}.fmu"));
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((path, Some(note)))
}

/// A model description with its String parameters (a measuring point's tag letters, a body's
/// shape name: names and labels, set in the diagram) declared as constants. Simulink (R2026b)
/// crashes as it sets an FMU's String parameter, FMI 2's and 3's alike; a constant it does not set.
fn constant_strings(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    // (FMI 3: <String name=… causality="parameter" …>; FMI 2: <ScalarVariable … causality="parameter" …> before its <String start=…/>)
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.find('>').map_or(rest.len(), |e| e + 1);
        let tag = &rest[..end];
        let string = tag.starts_with("<String name=") || (tag.starts_with("<ScalarVariable ") && rest[end..].trim_start().starts_with("<String"));
        if string && tag.contains("causality=\"parameter\"") {
            out.push_str(&tag.replace("causality=\"parameter\"", "causality=\"local\"").replace("variability=\"tunable\"", "variability=\"constant\"").replace("variability=\"fixed\"", "variability=\"constant\"").replace(" initial=\"exact\"", ""));
        } else {
            out.push_str(tag);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// An FMI 3 array's start written out for each of its elements where rumoca gives one value for
/// all (valid FMI 3.0, 2.4.7: "all values of the multi-dimensional array are equal to this value"):
/// Simulink reads that single value as the array's only one and then sets the array with too few.
fn full_array_starts(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(at) = rest.find(" start=\"") {
        // (the variable's opening tag holds the start; its <Dimension>s follow before its end tag)
        let tag_start = rest[..at].rfind('<').unwrap_or(0);
        let value_end = at + 8 + rest[at + 8..].find('"').unwrap_or(0);
        let value = &rest[at + 8..value_end];
        let tag_end = value_end + rest[value_end..].find('>').map_or(0, |e| e + 1);
        let name = rest[tag_start + 1..].split([' ', '>']).next().unwrap_or("");
        let body_end = rest[tag_end..].find(&format!("</{name}>")).map_or(tag_end, |e| tag_end + e);
        let body = &rest[tag_end..body_end];
        let mut count = 1usize;
        let mut sized = !rest[tag_start..tag_end].ends_with("/>") && body.contains("<Dimension ");
        for dimension in body.split("<Dimension ").skip(1) {
            match attribute(dimension.split('>').next().unwrap_or(""), "start").and_then(|n| n.parse::<usize>().ok()) {
                Some(n) => count = count.saturating_mul(n),
                None => sized = false, // (a structural parameter's extent: left as it is)
            }
        }
        out.push_str(&rest[..at + 8]);
        if sized && count > 1 && !value.trim().contains(' ') && !name.starts_with("Dimension") {
            out.push_str(&vec![value.trim(); count].join(" "));
        } else {
            out.push_str(value);
        }
        rest = &rest[value_end..];
    }
    out.push_str(rest);
    out
}

/// The FMU's identity (its GUID or instantiation token, and the model identifier spelled from it),
/// which rumoca draws at random, made a hash of what it identifies: an export of the same diagram by
/// the same fabelica is the same FMU on every computer, so binaries built for other platforms from
/// any one export's sources go into it (and a changed model gets another identity, as FMI wants).
fn reproducible(files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    use sha2::Digest;
    let Some(xml) = files.iter().find(|f| f.0 == "modelDescription.xml").map(|f| String::from_utf8_lossy(&f.1).into_owned()) else { return files };
    let Some(drawn) = attribute(&xml, "guid").or_else(|| attribute(&xml, "instantiationToken")).map(|g| g.trim_matches(['{', '}']).to_string()) else { return files };
    if uuid::Uuid::parse_str(&drawn).is_err() {
        return files;
    }
    let spellings = |id: &str| [id.to_string(), id.replace('-', "_")];
    let mut hash = sha2::Sha256::new();
    let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, bytes) in sorted {
        let text = spellings(&drawn).iter().fold(String::from_utf8_lossy(bytes).into_owned(), |t, s| t.replace(s.as_str(), ""));
        hash.update(path.as_bytes());
        hash.update([0]);
        hash.update(text.as_bytes());
        hash.update([0]);
    }
    let digest = hash.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    let identity = uuid::Builder::from_sha1_bytes(bytes).into_uuid().hyphenated().to_string();
    let (from, to) = (spellings(&drawn), spellings(&identity));
    files.into_iter().map(|(path, bytes)| match String::from_utf8(bytes) {
        Ok(text) => (path, from.iter().zip(&to).fold(text, |t, (f, n)| t.replace(f.as_str(), n)).into_bytes()),
        Err(e) => (path, e.into_bytes()),
    }).collect()
}

/// Whether a name is a C identifier, as an FMU's modelIdentifier is (its library's file name).
pub(super) fn c_identifier(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// An attribute's value, its first in an XML text.
pub(super) fn attribute(xml: &str, name: &str) -> Option<String> {
    let at = xml.find(&format!("{name}=\""))? + name.len() + 2;
    Some(xml[at..].split('"').next()?.to_string())
}

pub(super) fn library_extension() -> &'static str {
    match std::env::consts::OS {
        "macos" => "dylib",
        "windows" => "dll",
        _ => "so",
    }
}

pub(super) use super::cc::{c_compiler, cc_command};

/// The FMU's library for this computer, the folders it goes into and what it was built for: its
/// sources (those buildDescription.xml lists, with its definitions; FMI 2: modelDescription.xml's
/// SourceFiles; else every .c) compiled by
/// `compiler` or the first of cc, clang, gcc that answers; on macOS for both architectures where
/// the compiler can.
pub(super) fn built(files: &[(String, Vec<u8>)], id: &str, fmi: Fmi, compiler: Option<&std::path::Path>) -> Result<(Vec<u8>, Vec<String>, String), String> {
    if !c_identifier(id) {
        return Err(format!("{id:?} is no C identifier, as an FMU's modelIdentifier is"));
    }
    let cc = c_compiler(compiler)?;
    let work = std::env::temp_dir().join(format!("fabelica-fmu-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    // (a folder of its own: one that is there already, made by someone else, is not taken)
    std::fs::create_dir(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let result = (|| {
        let include = work.join("include");
        std::fs::create_dir_all(&include).map_err(|e| e.to_string())?;
        for (n, t) in fmi.headers() {
            std::fs::write(include.join(n), t).map_err(|e| e.to_string())?;
        }
        for (path, bytes) in files.iter().filter(|f| f.0.starts_with("sources/")) {
            // (a name that leaves the folder, `sources/../..`, an absolute one: refused, never written
            // outside it, as an FMU's zip may hold one)
            if !std::path::Path::new(path).components().all(|c| matches!(c, std::path::Component::Normal(_))) {
                return Err(format!("{path}: a source outside the FMU's sources"));
            }
            let to = work.join(path);
            std::fs::create_dir_all(to.parent().unwrap_or(&work)).map_err(|e| e.to_string())?;
            std::fs::write(to, bytes).map_err(|e| e.to_string())?;
        }
        // (the build description: its sources and definitions, FMI 3's prefix override among them)
        // (of its configurations the one of this library's modelIdentifier, as a description with one for
        // model exchange and one for co-simulation has them, else its first: their sources may share code)
        let build = files.iter().find(|f| f.0 == "sources/buildDescription.xml").map(|f| String::from_utf8_lossy(&f.1).into_owned()).map(|b| {
            let configs: Vec<&str> = b.split("<BuildConfiguration").skip(1).map(|c| c.split("</BuildConfiguration>").next().unwrap_or(c)).collect();
            configs.iter().find(|c| attribute(c.split('>').next().unwrap_or(""), "modelIdentifier").as_deref() == Some(id)).or(configs.first()).map_or(String::new(), |c| c.to_string())
        });
        let mut units: Vec<String> = build.as_deref().map(|b| b.split("<SourceFile name=\"").skip(1).filter_map(|s| s.split('"').next()).map(|s| format!("sources/{s}")).collect()).unwrap_or_default();
        // (its include directories, relative to sources/)
        let includes: Vec<String> = build.as_deref().map(|b| b.split("<IncludeDirectory ").skip(1).filter_map(|d| attribute(d, "name")).map(|n| format!("-Isources/{n}")).collect()).unwrap_or_default();
        // (FMI 2's are in modelDescription.xml, <SourceFiles> of an interface: one file that includes
        // the others, as the Reference FMUs' all.c, compiled alone; the co-simulation's, else model
        // exchange's: each may include the same code, both together would define it twice)
        if units.is_empty() && fmi == Fmi::Two {
            let md = files.iter().find(|f| f.0 == "modelDescription.xml").map(|f| String::from_utf8_lossy(&f.1).into_owned()).unwrap_or_default();
            let listed = |interface: &str| -> Vec<String> {
                let Some(list) = md.split(&format!("<{interface}")).nth(1).and_then(|s| s.split(&format!("</{interface}>")).next()).and_then(|s| s.split("<SourceFiles>").nth(1)).and_then(|s| s.split("</SourceFiles>").next()) else { return vec![] };
                list.split("<File ").skip(1).filter_map(|f| attribute(f, "name")).map(|n| format!("sources/{n}")).collect()
            };
            units = listed("CoSimulation");
            if units.is_empty() {
                units = listed("ModelExchange");
            }
        }
        if units.is_empty() {
            units = files.iter().filter(|f| f.0.starts_with("sources/") && f.0.ends_with(".c")).map(|f| f.0.clone()).collect();
        }
        let defines: Vec<String> = build.as_deref().map(|b| b.split("<PreprocessorDefinition ").skip(1).filter_map(|d| {
            let n = attribute(d, "name")?;
            Some(match attribute(d.split('>').next().unwrap_or(""), "value") { Some(v) => format!("-D{n}={v}"), None => format!("-D{n}") })
        }).collect()).unwrap_or_default();
        // (FMI 2 has no build description: its sources name their functions with the model's prefix for
        // a static link; a shared library exports the standard's names)
        let mut defines = defines;
        if fmi == Fmi::Two {
            defines.push("-DFMI2_OVERRIDE_FUNCTION_PREFIX".into());
        }
        let library = work.join(format!("{id}.{}", library_extension()));
        let compile = |arch: &[&str]| {
            let mut c = cc_command(&cc);
            c.current_dir(&work).args(arch).args(["-shared", "-O2", "-std=c11", "-ffp-contract=off"]).args(&defines).arg("-Iinclude").arg("-Isources").args(&includes).args(&units).arg("-o").arg(&library);
            // (Windows code is position independent anyway, and clang for MSVC refuses the flag)
            if std::env::consts::OS != "windows" {
                c.arg("-fPIC");
            }
            if std::env::consts::OS == "linux" {
                c.arg("-lm");
            }
            // (macOS: loadable from 11 on, Apple silicon's first, not from the building Mac's version on)
            if std::env::consts::OS == "macos" {
                c.arg("-mmacosx-version-min=11.0");
            }
            c.output()
        };
        // (macOS: one library for Apple silicon and Intel alike, where the compiler builds both)
        // (a fat Mach-O of both, not one a compiler that takes a single -arch wrote: Zig's)
        let fat = || std::fs::read(&library).ok().is_some_and(|b| matches!(object::FileKind::parse(&*b), Ok(object::FileKind::MachOFat32 | object::FileKind::MachOFat64)));
        let universal = std::env::consts::OS == "macos" && compile(&["-arch", "arm64", "-arch", "x86_64"]).is_ok_and(|o| o.status.success()) && fat();
        if !universal {
            let o = compile(&[]).map_err(|e| format!("{} does not start: {e}", cc.display()))?;
            if !o.status.success() {
                let said = String::from_utf8_lossy(&o.stderr);
                return Err(format!("{} does not build it: {}", cc.display(), said.lines().filter(|l| l.contains("error")).take(3).collect::<Vec<_>>().join("; ")));
            }
        }
        let bytes = std::fs::read(&library).map_err(|e| e.to_string())?;
        let how = match (std::env::consts::OS, universal) {
            ("macos", true) => "macOS (Apple silicon and Intel)".to_string(),
            (os, _) => format!("{os} ({})", std::env::consts::ARCH),
        };
        Ok((bytes, fmi.platforms(universal), how))
    })();
    _ = std::fs::remove_dir_all(&work);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIAGRAM: &str = "model FmuChain\n  Fabelica.Interfaces.BooleanInput Go(start = true);\n  Fabelica.Interfaces.IntegerOutput Step;\n  Fabelica.Automation.Logic.StepChain chain(N = 2, Start = Go, Reset = false, Transition = {time > 1, time > 2});\nequation\n  Step = chain.Step;\nend FmuChain;\n";

    /// A String parameter as a constant, FMI 3's and 2's form; a Float64 parameter as it was.
    #[test]
    fn string_parameters_become_constants() {
        let three = "<Float64 name=\"k\" valueReference=\"1\" causality=\"parameter\" variability=\"tunable\" initial=\"exact\" start=\"2\"/>\n<String name=\"tag\" valueReference=\"2\" causality=\"parameter\" variability=\"tunable\" initial=\"exact\" >\n  <Start value=\"LI\"/>\n</String>";
        let three = constant_strings(three);
        assert!(three.contains("<Float64 name=\"k\" valueReference=\"1\" causality=\"parameter\" variability=\"tunable\" initial=\"exact\""), "{three}");
        assert!(three.contains("<String name=\"tag\" valueReference=\"2\" causality=\"local\" variability=\"constant\" >"), "{three}");
        let two = "<ScalarVariable name=\"k\" valueReference=\"1\" causality=\"parameter\" variability=\"tunable\" initial=\"exact\">\n  <Real start=\"2\"/>\n</ScalarVariable>\n<ScalarVariable name=\"tag\" valueReference=\"2\" causality=\"parameter\" variability=\"fixed\" initial=\"exact\" >\n  <String start=\"LI\"/>\n</ScalarVariable>";
        let two = constant_strings(two);
        assert!(two.contains("name=\"k\" valueReference=\"1\" causality=\"parameter\" variability=\"tunable\" initial=\"exact\""), "{two}");
        assert!(two.contains("name=\"tag\" valueReference=\"2\" causality=\"local\" variability=\"constant\" >"), "{two}");
    }

    /// A step chain as an FMU of FMI 2 and 3: its sources, its connectors the FMU's input and output;
    /// where a C compiler is found, a library of the standard's function names that answers its version.
    #[test]
    fn a_diagram_exports_as_an_fmu_of_fmi_2_and_3() {
        let out = std::env::temp_dir().join(format!("fabelica-fmu-test-{}", std::process::id()));
        for (fmi, version) in [(Fmi::Two, "2.0"), (Fmi::Three, "3.0")] {
            let (path, note) = export_fmu(DIAGRAM, None, &[], fmi, &out, None).unwrap_or_else(|e| panic!("FMI {version}: {e}"));
            let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
            let names: Vec<String> = zip.file_names().filter_map(|n| n.ok().map(|n| n.into_owned())).collect();
            assert!(names.iter().any(|n| n == "sources/model.c"), "{names:?}");
            let mut xml = String::new();
            std::io::Read::read_to_string(&mut zip.by_name("modelDescription.xml").unwrap(), &mut xml).unwrap();
            assert!(xml.contains(&format!("fmiVersion=\"{version}")), "FMI {version}");
            for (name, causality) in [("Go", "input"), ("Step", "output")] {
                let at = xml.find(&format!("name=\"{name}\"")).unwrap_or_else(|| panic!("FMI {version}: no {name}"));
                assert!(xml[at..].split('>').next().unwrap().contains(&format!("causality=\"{causality}\"")), "FMI {version}: {name} an {causality}");
            }
            let note = note.unwrap_or_default();
            if fmi == Fmi::Two && std::env::consts::OS == "macos" && names.iter().any(|n| n.starts_with("binaries/darwin64/")) {
                assert!(names.iter().any(|n| n.starts_with("binaries/maca64/")), "Simulink on Apple silicon: {names:?}");
            }
            let Some(library) = names.iter().find(|n| n.starts_with("binaries/")) else {
                assert!(note.contains("sources only"), "{note}");
                continue;
            };
            #[cfg(unix)]
            {
                let file = out.join(format!("{}-{}", version, library.rsplit('/').next().unwrap()));
                let mut bytes = Vec::new();
                std::io::Read::read_to_end(&mut zip.by_name(library).unwrap(), &mut bytes).unwrap();
                std::fs::write(&file, bytes).unwrap();
                let get = if fmi == Fmi::Two { "fmi2GetVersion" } else { "fmi3GetVersion" };
                // SAFETY: a library this test built, its version function of the standard's signature
                let answer = unsafe {
                    let lib = libc::dlopen(std::ffi::CString::new(file.to_string_lossy().as_bytes()).unwrap().as_ptr(), libc::RTLD_NOW);
                    assert!(!lib.is_null(), "FMI {version}: {library} does not load");
                    let f = libc::dlsym(lib, std::ffi::CString::new(get).unwrap().as_ptr());
                    assert!(!f.is_null(), "FMI {version}: {library} has no {get}");
                    let f: extern "C" fn() -> *const std::ffi::c_char = std::mem::transmute(f);
                    std::ffi::CStr::from_ptr(f()).to_string_lossy().into_owned()
                };
                assert_eq!(answer, version);
                // (macOS: loadable from 11 on, whatever this Mac's version)
                if let Some(o) = std::process::Command::new("otool").arg("-l").arg(&file).output().ok().filter(|_| std::env::consts::OS == "macos") {
                    let said = String::from_utf8_lossy(&o.stdout);
                    assert!(said.lines().filter(|l| l.trim_start().starts_with("minos ")).all(|l| l.trim() == "minos 11.0") && said.contains("minos "), "{said}");
                }
            }
        }
        _ = std::fs::remove_dir_all(&out);
    }

    /// A one-value start of an FMI 3 array is written for each element; a scalar's, an array's of
    /// several values, a <Dimension>'s and one of a structural parameter's extent stay as they are.
    #[test]
    fn array_starts_are_written_out() {
        let xml = "<Boolean name=\"g\" valueReference=\"1\" causality=\"local\" variability=\"discrete\" initial=\"exact\" start=\"false\">\n  <Dimension start=\"2\"/>\n  <Dimension start=\"3\"/>\n</Boolean>\n<Float64 name=\"x\" valueReference=\"2\" start=\"1.5\"/>\n<Float64 name=\"v\" valueReference=\"3\" start=\"1 2\">\n  <Dimension start=\"2\"/>\n</Float64>\n<Float64 name=\"w\" valueReference=\"4\" start=\"0\">\n  <Dimension valueReference=\"9\"/>\n</Float64>";
        let out = full_array_starts(xml);
        assert!(out.contains("start=\"false false false false false false\">\n  <Dimension start=\"2\"/>\n  <Dimension start=\"3\"/>"), "{out}");
        assert!(out.contains("<Float64 name=\"x\" valueReference=\"2\" start=\"1.5\"/>"), "{out}");
        assert!(out.contains("start=\"1 2\">"), "{out}");
        assert!(out.contains("<Float64 name=\"w\" valueReference=\"4\" start=\"0\">"), "{out}");
    }

    /// Two exports of one diagram are the same FMU, its identity a hash of what it identifies (here
    /// sources only: the compiler is one that does not exist); another diagram gets another one.
    #[test]
    fn an_export_is_reproducible() {
        let out = std::env::temp_dir().join(format!("fabelica-fmu-same-{}", std::process::id()));
        let none = std::path::Path::new("/nonexistent/cc");
        let export = |text: &str, dir: &str| {
            let (path, _) = export_fmu(text, None, &[], Fmi::Three, &out.join(dir), Some(none)).unwrap();
            std::fs::read(path).unwrap()
        };
        let (a, b) = (export(DIAGRAM, "a"), export(DIAGRAM, "b"));
        assert!(a == b, "two exports of one diagram differ");
        let token = |bytes: &[u8]| {
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
            let mut xml = String::new();
            std::io::Read::read_to_string(&mut zip.by_name("modelDescription.xml").unwrap(), &mut xml).unwrap();
            attribute(&xml, "instantiationToken").unwrap()
        };
        let other = export(&DIAGRAM.replace("time > 2", "time > 3"), "c");
        assert_ne!(token(&a), token(&other));
        _ = std::fs::remove_dir_all(&out);
    }

    /// A diagram with a material flow is refused, said: its workpieces do not go into the FMU.
    #[test]
    fn a_material_flow_is_refused() {
        let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
        let text = std::fs::read_to_string(examples.join("SortingLine.mo")).unwrap();
        let e = export_fmu(&text, Some(&examples), &[], Fmi::Two, &std::env::temp_dir(), None).unwrap_err();
        assert!(e.contains("material flow") && e.contains("physics"), "{e}");
    }

    /// A diagram with a SPICE block is refused, said: ngspice does not go into the FMU.
    #[test]
    fn a_spice_block_is_refused() {
        let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
        let text = std::fs::read_to_string(examples.join("LevelControlAnalogFilter.mo")).unwrap();
        let e = export_fmu(&text, Some(&examples), &[], Fmi::Two, &std::env::temp_dir(), None).unwrap_err();
        assert!(e.contains("SPICE block ft740 runs in ngspice"), "{e}");
    }
}
