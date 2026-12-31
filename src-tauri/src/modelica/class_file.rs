//! A class's own file: the file to open a class in a window of its own, a copy of its text alone where
//! it shares its file with others (the Fabelica library's, most of the MSL's), where a copy came from, and
//! its edits written back into the file it is from; the Fabelica library as a folder of the user's.

use super::*;

/// The file to open class `name` (as named inside class `scope`) in a window of its own: the
/// folder's model's own file, a library's file that is the class alone; a class that shares its
/// file with others (the Fabelica library's, a package's, most of the MSL's): a copy of its text alone,
/// `within` its package, in a folder of its own (a diagram of the class, not of its package).
pub fn class_file(name: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], scope: &str) -> Option<std::path::PathBuf> {
    let full = MoLib::for_dir(dir, libs).resolve(scope, name).unwrap_or_else(|| name.to_string());
    let segs: Vec<&str> = full.split('.').collect();
    // (its window: the library folders it was opened with; its project, the opener's folder;
    // the user's for every project not: every window has those, and a list of the user's changes)
    let user = library_folders(&[]);
    let origin = |root: Option<&std::path::Path>| Origin {
        project: dir.map(|d| d.to_path_buf()),
        libraries: libs.iter().map(|l| l.as_path()).chain(root).filter(|l| !user.iter().any(|u| u == l) && *l != msl_dir()).fold(vec![], |mut v: Vec<std::path::PathBuf>, l| { if !v.iter().any(|x| x == l) { v.push(l.to_path_buf()) } v }),
        ..Default::default()
    };
    if segs[0] == "Fabelica" && fabelica_lib_in(libs).is_none() {
        return class_copy(&full, FABELICA_LIB, origin(None));
    }
    // (the folder's own models: a file of their name, or one that holds that model)
    if segs.len() == 1 {
        let rd = dir.and_then(|d| std::fs::read_dir(d).ok())?;
        let files: Vec<std::path::PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mo"))).collect();
        return files.iter().find(|p| p.file_stem().is_some_and(|s| s == segs[0])).cloned()
            .or_else(|| files.into_iter().find(|p| std::fs::read(p).ok().map(|b| decode(&b)).and_then(|t| model_name(t.trim_start_matches('\u{feff}'))).as_deref() == Some(segs[0])))
            // (a SPICE block: its schematic)
            .or_else(|| dir.map(|d| d.join(format!("{}.asc", segs[0]))).filter(|p| p.is_file()))
            // (an MCU block: its program, else its .mcu.json: for an editor, not a window of fabelica's)
            .or_else(|| {
                let json = dir?.join(format!("{}.mcu.json", segs[0]));
                if !json.is_file() {
                    return None;
                }
                let m = read_mcu(&json)?.mcu?;
                Some(m.program.filter(|s| s.is_file()).unwrap_or(json))
            });
    }
    // (a package in folders: `A/B/C.mo`, `A/B/C/package.mo`, or the file of a package above that
    // holds it; the MSL's top folder has its version in its name, `Modelica 4.1.0`)
    let roots: Vec<std::path::PathBuf> = libs.iter().cloned().chain(dir.map(|d| d.to_path_buf())).chain(std::iter::once(msl_dir().to_path_buf())).collect();
    for root in roots {
        // (a library folder's package as it is loaded, [packages_in]: of `Lib 1.0.0` and `Lib 2.0.0`
        // the higher, one a level below the folder's top; else by its name in the folder. The
        // project's folder and the MSL by name alone: a package in a subfolder of the project is
        // none that is loaded, and would stand before the MSL's)
        let by_name = || std::fs::read_dir(&root).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|f| { let f = f.to_string_lossy(); f == segs[0] || f.starts_with(&format!("{} ", segs[0])) || f == format!("{}.mo", segs[0]) }));
        let top = libs.contains(&root).then(|| packages_in(&root).into_iter().find(|p| p.name == segs[0]).map(|p| p.path)).flatten().or_else(by_name);
        let Some(mut at) = top else { continue };
        if at.is_file() {
            return own_or_copy(&full, &at, origin(Some(&root)));
        }
        let mut best = at.join("package.mo");
        for seg in &segs[1..] {
            if at.join(format!("{seg}.mo")).is_file() {
                return own_or_copy(&full, &at.join(format!("{seg}.mo")), origin(Some(&root)));
            }
            at = at.join(seg);
            if !at.is_dir() {
                break;
            }
            best = at.join("package.mo");
        }
        return if best.is_file() { own_or_copy(&full, &best, origin(Some(&root))) } else { None };
    }
    None
}

/// `file` if it is class `q` itself, else a copy of `q`'s text out of it (`origin`: where from).
fn own_or_copy(q: &str, file: &std::path::Path, origin: Origin) -> Option<std::path::PathBuf> {
    let text = decode(&std::fs::read(file).ok()?);
    if scope_of(&text) == q {
        return Some(file.to_path_buf());
    }
    class_copy(q, &text, Origin { file: Some(file.to_path_buf()), ..origin })
}

// ------------------------------------------------------------------------------ class copies

/// Where a class's copy (Open class of a class that shares its file) comes from: the file it is
/// saved back into (none: the bundled Fabelica library, read only), the class, the project it was opened
/// from (a library copied for it goes there), the library folders it was opened with.
#[derive(Serialize, serde::Deserialize, Debug, Clone, Default)]
pub struct Origin {
    pub file: Option<std::path::PathBuf>,
    pub class: String,
    pub project: Option<std::path::PathBuf>,
    pub libraries: Vec<std::path::PathBuf>,
    /// its file is of a library installed from GitHub (said to the page, not kept)
    #[serde(default, skip_deserializing)]
    pub installed: bool,
}

/// A save of the bundled Fabelica library's class: the frontend asks where the Fabelica library goes to be edited.
pub const BUNDLED: &str = "bundled: the Fabelica library is built into fabelica and read only";

/// The origin of a class's copy at `path` (None: not a copy), beside it in its folder.
pub fn origin_of(path: &std::path::Path) -> Option<Origin> {
    serde_json::from_slice(&std::fs::read(path.parent()?.join(".origin.json")).ok()?).ok()
}

pub fn set_origin(path: &std::path::Path, o: &Origin) -> Result<(), String> {
    let dir = path.parent().ok_or("no folder")?;
    std::fs::write(dir.join(".origin.json"), serde_json::to_vec_pretty(o).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    // (the copy's window: the library folders it was opened with, as its project's)
    let pj = dir.join("fabelica.json");
    let mut p = std::fs::read(project_file(dir)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    p.insert("libraries".into(), o.libraries.iter().map(|l| serde_json::Value::String(l.to_string_lossy().into_owned())).collect());
    std::fs::write(pj, serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// The user's own library folder, a library folder of every project: ~/Documents/fabelica/Libraries.
pub fn user_libraries() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| std::path::PathBuf::from(h).join("Documents").join("fabelica").join("Libraries"))
}

/// The Fabelica library of a library folder (the first of `libs` that has one), which stands in for the
/// bundled one: copied there to be edited.
pub fn fabelica_lib_in(libs: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
    // (as it is loaded, [packages_in]: also `Fabelica 1.2.3`, and one a level below the folder's top)
    libs.iter().flat_map(|l| packages_in(l)).find(|p| p.name == "Fabelica").map(|p| if p.path.is_dir() { p.path.join("package.mo") } else { p.path })
}

/// The bundled Fabelica library copied into library folder `root` to be edited there (one there already:
/// kept as it is); its file.
pub fn copy_fabelica_lib(root: &std::path::Path) -> Result<std::path::PathBuf, String> {
    if let Some(f) = fabelica_lib_in(&[root.to_path_buf()]) {
        return Ok(f);
    }
    for (at, text) in fabelica_files() {
        let f = root.join("Fabelica").join(at);
        std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&f, text).map_err(|e| e.to_string())?;
    }
    Ok(root.join("Fabelica").join("package.mo"))
}

/// Where class `q` is in the text of its file: from its line's start (its prefixes, `partial
/// model`) to its end's `;` (rumoca's location of it).
pub(super) fn class_range(src: &str, q: &str) -> Option<(usize, usize)> {
    let def = rumoca_phase_parse::parse_to_ast(src, "class.mo").ok()?;
    let within = def.within.as_ref().map(|w| w.to_string()).unwrap_or_default();
    let inner = if within.is_empty() { q } else { q.strip_prefix(&within)?.strip_prefix('.')? };
    let mut segs = inner.split('.');
    let mut c = def.classes.get(segs.next()?)?;
    for seg in segs {
        c = c.classes.get(seg)?;
    }
    let (a, b) = (c.location.start as usize, (c.location.end as usize).min(src.len()));
    let a = src[..a].rfind('\n').map_or(0, |i| i + 1);
    let b = if src[..b].trim_end().ends_with(';') { b } else { src[b..].find(';').map_or(b, |i| b + i + 1) };
    Some((a, b))
}

/// A copy of class `q`'s text out of `src` (the file it is in) as a file of its own: `within` its
/// package, its lines less the indentation it has there, its origin beside it; written again only
/// when it differs (a window that has it open keeps it).
fn class_copy(q: &str, src: &str, origin: Origin) -> Option<std::path::PathBuf> {
    let src = src.trim_start_matches('\u{feff}');
    let (a, b) = class_range(src, q)?;
    let text = &src[a..b];
    let indent = text.bytes().take_while(|c| *c == b' ' || *c == b'\t').count();
    let body: Vec<&str> = text.lines().map(|l| &l[l.bytes().take(indent).take_while(|c| *c == b' ' || *c == b'\t').count()..]).collect();
    let out = match q.rsplit_once('.') {
        Some((pkg, _)) => format!("within {pkg};\n{}\n", body.join("\n")),
        None => format!("{}\n", body.join("\n")),
    };
    // (a folder of its own per class and file: the bundled Fabelica library's tank and a project's edited
    // one are two copies)
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    origin.file.hash(&mut h);
    let to = std::env::temp_dir().join("fabelica-classes").join(format!("{q}-{:08x}", h.finish() as u32));
    std::fs::create_dir_all(&to).ok()?;
    let file = to.join(format!("{}.mo", q.rsplit('.').next()?));
    if std::fs::read(&file).ok().map(|b| decode(&b)).as_deref() != Some(out.as_str()) {
        std::fs::write(&file, &out).ok()?;
    }
    set_origin(&file, &Origin { class: q.to_string(), ..origin }).ok()?;
    Some(file)
}

/// A class's copy saved back: its text, without its `within` clause and indented as the class is
/// there, in place of class `q` in `file_text` (the file it came from, its other classes as they
/// are there now); the file's new text.
pub fn splice(copy: &str, file_text: &str, q: &str) -> Result<String, String> {
    let bom = if file_text.starts_with('\u{feff}') { "\u{feff}" } else { "" };
    let src = file_text.trim_start_matches('\u{feff}');
    let (a, b) = class_range(src, q).ok_or_else(|| format!("{q} is not in its file any more: not saved there"))?;
    let pad: String = src[a..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let copy = copy.trim_start_matches('\u{feff}');
    let t = lex(copy);
    let body = match t.first().filter(|k| &copy[k.s..k.e] == "within") {
        Some(_) => t.iter().find(|k| &copy[k.s..k.e] == ";").map_or(copy, |k| &copy[k.e..]),
        None => copy,
    };
    let nl = if src.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<String> = body.trim().lines().map(|l| if l.trim().is_empty() { String::new() } else { format!("{pad}{l}") }).collect();
    Ok(format!("{bom}{}{}{}", &src[..a], lines.join(nl), &src[b..]))
}

/// An external shape's file read (MSL's shapeType `modelica://P/x.stl`, `file:///x.stl`; STL, OBJ, DXF
/// as the 3D view reads them): its bytes; an OpenSCAD file's look as OpenSCAD draws it, mm, its colours
/// and alphas exact (scad_look's bytes, fabelica#35). Not a file, or one of more than 64 MB: said.
pub fn shape_file(uri: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<Vec<u8>, String> {
    let path = shape_path(uri, dir, libs)?;
    if super::flow::is_scad(uri) {
        let text = super::scad::text_of(&path)?;
        return super::flow::scad_look(&text, Some(&path), &[], false);
    }
    // (a STEP file: its mesh, mm, as a look of an STL file's: fabelica#35)
    if super::occ::is_step(&path) {
        return super::flow::stl_look(&super::occ::step_stl(&path)?).map_err(|e| format!("{}: {e}", path.display()));
    }
    match std::fs::metadata(&path) {
        Ok(m) if m.len() > 64 << 20 => Err(format!("{}: {} MB, more than the 64 MB a look may have", path.display(), m.len() >> 20)),
        Ok(_) => std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Where an external shape's file is: `modelica://Package/…`, `file:///…`, a path of its own, or a
/// name beside the diagram.
pub fn shape_path(uri: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<std::path::PathBuf, String> {
    let uri = file_part(uri);
    let path = match uri.strip_prefix("file://").map(|p| p.strip_prefix("localhost").unwrap_or(p)) {
        // (`file:///C:/x`: the drive's, not `/C:/x`; a host's other than this one's: none to read)
        Some(p) if !p.starts_with('/') => return Err(format!("{uri}: a file of another host; name it file:///path")),
        Some(p) => std::path::PathBuf::from(unescape(if cfg!(windows) && p.len() > 3 && p.as_bytes()[1].is_ascii_alphabetic() && p.as_bytes()[2] == b':' { &p[1..] } else { p })),
        // (the MSL's own resources, its engine's DXF files, are not part of fabelica's copy of it)
        None if uri.starts_with("modelica://Modelica/") || uri.starts_with("modelica://Modelica.") => return Err(format!("{uri}: the Modelica Standard Library's resource files are not part of fabelica; copy the file beside your model and name it modelica://YourPackage/… or file:///…")),
        // (a name with no scheme, `chute.stl`: beside the diagram, in its folder; a path of its own as it is)
        None if std::path::Path::new(uri).is_absolute() => std::path::PathBuf::from(uri),
        None if !uri.contains("://") => dir.map(|d| d.join(uri)).ok_or_else(|| format!("{uri}: a file beside the diagram, which is not saved yet; save it, or name the file modelica://Package/… or file:///…"))?,
        None => MoLib::for_dir(dir, libs).uri_path(uri).ok_or_else(|| format!("{uri}: no package of that name read from a folder (modelica://Package/path)"))?,
    };
    Ok(path)
}

/// A shape file's name without its query or fragment (`piston.stl#v2`); a path of its own as it is,
/// a `#` in a folder's name (`C:\C#\look.scad`, a look's path the 3D view exports) not a fragment.
pub(super) fn file_part(uri: &str) -> &str {
    if std::path::Path::new(uri).is_absolute() { uri } else { &uri[..uri.find(['?', '#']).unwrap_or(uri.len())] }
}

/// An STL look's "text" to the 3D view: its size and when it changed, a comment (no OpenSCAD variable
/// in it), so that the view draws it anew once it is written again, as it does an OpenSCAD file whose
/// text changed; none where it is no file.
pub fn stl_stamp(p: &std::path::Path) -> Option<String> {
    let m = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    Some(format!("// STL, {} bytes, changed {t}\n", m.len()))
}
