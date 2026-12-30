//! A project's Modelica libraries: what is listed (folders, libraries of GitHub's), where an
//! installed one is kept, which packages each holds at which version, and what a diagram's
//! `uses` annotation asks of them (MLS 18.8.2: `version`, `uses`, `conversion(noneFromVersion)`;
//! MLS 13.4.1: a package's folder or file named `Name 1.2.3`).
//!
//! A listed entry is a folder of packages, or `github:owner/repo@ref`: that repository at that
//! tag, branch or commit, installed into the library store (once for every project). The lookup
//! order is the list's: the project's entries, the user's for every project, the user's library
//! folder, the bundled Fabelica library, the MSL. The first that has a package is the one loaded;
//! of a folder's `Name 1.0.0` and `Name 2.0.0` the highest.

use super::*;
use std::path::{Path, PathBuf};

/// A listed library of GitHub's: `github:owner/repo@ref`.
#[derive(Clone, Debug, PartialEq)]
pub struct GitHub {
    pub owner: String,
    pub repo: String,
    pub reference: String,
}

impl GitHub {
    pub fn entry(&self) -> String {
        format!("github:{}/{}@{}", self.owner, self.repo, self.reference)
    }
    /// Where it is kept, installed or not: a folder of its ref's name, a `/` in it written `%2F`
    /// (no ref has a `%`, so `feature/x` and `feature_x` are two folders).
    fn dir(&self, store: &Path) -> PathBuf {
        store.join("github").join(&self.owner).join(&self.repo).join(self.reference.replace('/', "%2F"))
    }
}

fn name_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// A tag, branch or commit as a path and a URL part take it: no way out of its folder.
fn ref_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 200 && !s.contains("..") && !s.starts_with(['/', '-', '.']) && !s.ends_with('/') && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./+".contains(c))
}

/// A listed entry that is a library of GitHub's (a folder's path: None).
pub fn github_entry(entry: &str) -> Option<GitHub> {
    let (at, reference) = entry.strip_prefix("github:")?.split_once('@')?;
    let (owner, repo) = at.split_once('/')?;
    (name_ok(owner) && name_ok(repo) && ref_ok(reference)).then(|| GitHub { owner: owner.into(), repo: repo.into(), reference: reference.into() })
}

/// What was typed for a library of GitHub's: `owner/repo`, with `@ref`, or its page's address
/// (also a tag's, a branch's or a commit's page): owner, repository, the ref if one is given.
pub fn github_source(input: &str) -> Result<(String, String, Option<String>), String> {
    let s = input.trim().trim_start_matches("github:").trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").trim_start_matches("github.com/");
    // (a page's address as the browser has it: …?tab=readme-ov-file, …#readme)
    let s = s.split(['?', '#']).next().unwrap_or(s).trim_end_matches('/');
    let (at, mut reference) = match s.split_once('@') {
        Some((a, r)) => (a, Some(r.to_string())),
        None => (s, None),
    };
    let mut parts = at.splitn(3, '/');
    let (owner, repo, rest) = (parts.next().unwrap_or(""), parts.next().unwrap_or("").trim_end_matches(".git"), parts.next().unwrap_or(""));
    // (a tag's, a branch's or a commit's page: …/tree/v1.2.0, …/releases/tag/v1.2.0, …/commit/0123abc)
    if let Some(r) = ["tree/", "releases/tag/", "commit/"].iter().find_map(|p| rest.strip_prefix(p)) {
        reference = Some(r.to_string());
    }
    if !name_ok(owner) || !name_ok(repo) {
        return Err(format!("{input}: not a repository of GitHub's (owner/repository, or its page's address)"));
    }
    if reference.as_deref().is_some_and(|r| !ref_ok(r)) {
        return Err(format!("{}: not a tag, branch or commit", reference.unwrap_or_default()));
    }
    Ok((owner.into(), repo.into(), reference))
}

/// Where installed libraries are kept, and the list of those for every project: in the app's
/// data folder (not Documents: thousands of files a cloud folder would sync; not `fabelica` on
/// Windows: the program's own folder there, which its uninstaller takes), the same for the app
/// and the command line. `FABELICA_LIBRARIES` names another.
pub fn library_store() -> PathBuf {
    // (NOMOSIM_LIBRARIES: its name of before)
    if let Some(d) = std::env::var_os("FABELICA_LIBRARIES").or_else(|| std::env::var_os("NOMOSIM_LIBRARIES")).filter(|d| !d.is_empty()) {
        return d.into();
    }
    app_data().join("modelica-libraries")
}

/// The app's data folder (the same for the app and the command line): its libraries, the Node.js
/// it downloaded for MCU blocks.
pub fn app_data() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default());
    let data = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map_or_else(|| home.join("AppData").join("Local"), PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME").filter(|d| !d.is_empty()).map_or_else(|| home.join(".local").join("share"), PathBuf::from)
    };
    data.join("de.fabelica.app")
}

/// A project's settings file: `fabelica.json` in its folder, else one of the days fabelica was
/// named nomosim, `nomosim.json`, where only that is there (read so; a change writes fabelica.json).
pub fn project_file(dir: &Path) -> PathBuf {
    let now = dir.join("fabelica.json");
    let before = dir.join("nomosim.json");
    if !now.is_file() && before.is_file() { before } else { now }
}

/// A project of the days fabelica was named nomosim, by the names now, on disk: its folder's `.mo`
/// files, its packages' there (a folder with a package.mo, all of it), its local library folders'
/// (as its settings list them, not a library installed from GitHub); its `nomosim.json` as
/// `fabelica.json` ([renamed]). Each file changed kept as it was in `.nomosim-backup` beside it, once.
/// The files changed; none where it has nothing of nomosim's (what a project opened again finds).
pub fn convert_nomosim_project(dir: &Path) -> Vec<PathBuf> {
    let keep = |p: &Path| {
        let Some(at) = p.parent().map(|d| d.join(".nomosim-backup")) else { return };
        let to = at.join(p.file_name().unwrap_or_default());
        if !to.exists() && std::fs::create_dir_all(&at).is_ok() {
            _ = std::fs::copy(p, to);
        }
    };
    let mut changed = vec![];
    let (before, now) = (dir.join("nomosim.json"), dir.join("fabelica.json"));
    if before.is_file() && !now.is_file() {
        keep(&before);
        if std::fs::rename(&before, &now).is_ok() {
            changed.push(now.clone());
        }
    }
    // (the folder's own, not its other folders': a model in the home folder converts not all of it)
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    let packages: Vec<PathBuf> = files.iter().filter(|p| p.join("package.mo").is_file()).cloned().collect();
    files.retain(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mo")));
    let settings = std::fs::read(project_file(dir)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let local: Vec<PathBuf> = settings.as_ref().and_then(|v| v.get("libraries")?.as_array().cloned()).unwrap_or_default().iter()
        .filter_map(|l| l.as_str()).filter(|l| !l.contains("://") && !l.starts_with("github:")).filter_map(|l| std::fs::canonicalize(dir.join(l)).ok()).filter(|p| p.is_dir()).collect();
    for d in packages.iter().chain(&local) {
        mo_files(d, &mut files, 0, 3000);
    }
    // (not the originals kept before)
    for f in files.into_iter().filter(|f| !f.components().any(|c| c.as_os_str() == ".nomosim-backup")) {
        let Ok(text) = std::fs::read(&f).map(String::from_utf8) else { continue };
        let Ok(text) = text else { continue };
        let new = renamed(text.clone());
        if new != text {
            keep(&f);
            if std::fs::write(&f, new).is_ok() {
                changed.push(f);
            }
        }
    }
    changed
}

/// The libraries listed for every project (`libraries.json` in the store).
pub fn user_entries_in(store: &Path) -> Vec<String> {
    std::fs::read(store.join("libraries.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn set_user_entries_in(store: &Path, entries: &[String]) -> Result<(), String> {
    std::fs::create_dir_all(store).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(entries).map_err(|e| e.to_string())? + "\n";
    // (written beside it and moved there: a write that breaks off leaves the list as it was, not
    // one that reads as empty and is then written as that)
    crate::files::write_atomic(&store.join("libraries.json"), text.as_bytes()).map_err(|e| e.to_string())
}

/// A change of a list of libraries: an entry added at its end (unless it is there), taken out, or
/// put in another's place. Applied to the list as it is kept then, under its lock: of two windows'
/// changes neither is lost, as a whole list written by each would lose the other's.
#[derive(serde::Deserialize, Clone, Debug, Default)]
pub struct ListChange {
    #[serde(default)]
    pub add: Option<String>,
    #[serde(default)]
    pub remove: Option<String>,
    #[serde(default)]
    pub replace: Option<(String, String)>,
}

/// `list` with `c` applied (an entry once). An entry to replace that is no longer listed is
/// refused: another window took it out or chose another version meanwhile, and which of the
/// entries there now would be meant is not to be told (a project may list two versions of one
/// repository).
pub fn changed_list(list: Vec<String>, c: &ListChange) -> Result<Vec<String>, String> {
    let mut out = list;
    if let Some((old, new)) = &c.replace {
        let at = out.iter().position(|e| e == old).ok_or_else(|| format!("{} is no longer in the list (changed in another window meanwhile): choose again", old.trim_start_matches("github:")))?;
        out[at] = new.clone();
    }
    if let Some(a) = c.add.as_ref().filter(|a| !a.is_empty()) {
        if !out.contains(a) {
            out.push(a.clone());
        }
    }
    out.retain(|e| Some(e) != c.remove.as_ref());
    let mut seen: Vec<String> = vec![];
    out.retain(|e| if seen.contains(e) { false } else { seen.push(e.clone()); true });
    Ok(out)
}

/// The user's list for every project changed, read and written under one lock; the list then.
pub fn change_user_entries_in(store: &Path, c: &ListChange) -> Result<Vec<String>, String> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let list = changed_list(user_entries_in(store), c)?;
    set_user_entries_in(store, &list)?;
    Ok(list)
}

/// A listed entry's folder (a library of GitHub's: where it is installed, there or not).
fn entry_folder(store: &Path, entry: &str) -> PathBuf {
    github_entry(entry).map_or_else(|| PathBuf::from(entry), |g| g.dir(store))
}

/// Whether `path` is in folder `dir`: as given, and as the system names both (a path through a
/// link, or Windows' `\\?\C:\…` of a file opened from the command line, is the same file; a
/// file not there yet: by its folder).
pub fn within(path: &Path, dir: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).or_else(|_| p.parent().map_or(Err(()), |d| std::fs::canonicalize(d).map(|d| d.join(p.file_name().unwrap_or_default())).map_err(drop))).unwrap_or_else(|_| p.to_path_buf());
    path.starts_with(dir) || real(path).starts_with(real(dir))
}

/// A file of a library installed from GitHub: kept as downloaded, so that a version listed is
/// that version in every project.
pub fn installed_file(path: &Path) -> bool {
    within(path, &library_store().join("github"))
}

/// A library of GitHub's as listed (`github:owner/repo@ref`): where it is kept, installed or not
/// (a folder's path: None).
pub fn github_folder(entry: &str) -> Option<PathBuf> {
    github_entry(entry).map(|g| g.dir(&library_store()))
}

/// [github_folder] for a library that is to be there (the command line's `--lib`, an APC file's
/// `libraries`): one not installed is said, with what installs it.
pub fn github_installed(entry: &str) -> Result<Option<PathBuf>, String> {
    match github_folder(entry) {
        Some(f) if !f.is_dir() => Err(format!("{entry} is not installed on this computer: fabelica --lib-install {}", entry.trim_start_matches("github:"))),
        // (meant as one of GitHub's and not understood, its version left out: said, not taken for a folder of that name)
        None if entry.starts_with("github:") => Err(format!("{entry}: not a library of GitHub's (github:owner/repository@version)")),
        f => Ok(f),
    }
}

/// The library folders a diagram's classes are looked up in, in their order: the project's
/// entries, the user's for every project, the user's own library folder (those there: a library
/// not installed yet has none).
/// The circuits a library keeps among its examples: the `.asc` files in a folder `Examples`, at any
/// depth, of a package it loads, named as its models are (`lectures.HSD.EI.PLT.Examples.RC.asc`; a
/// repository that is a package itself by its class's name, not its tag's folder; of `Lib 1.0` beside
/// `Lib 2.0` the one loaded, [loaded_roots]), and of its folders that are no package's, beside them,
/// under the library's name (a GitHub one's: its repository's). Each with its file. Not through
/// links (a lecture's `docs/models` is the same models again), not hidden folders.
pub fn asc_examples(folders: &[PathBuf]) -> Vec<(String, PathBuf)> {
    // (`outside`: not into a package's folder, those are the loaded roots' own. A folder's name with a
    // dot, `my.repo`, as `my_repo`: the start page parts a name at its dots, a package's has none)
    fn walk(dir: &Path, segs: &mut Vec<String>, outside: bool, out: &mut Vec<(String, PathBuf)>) {
        let Ok(read) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = read.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && !name.starts_with('.') && !(outside && e.path().join("package.mo").is_file()) {
                segs.push(name.replace('.', "_"));
                walk(&e.path(), segs, outside, out);
                segs.pop();
            } else if kind.is_file() && name.to_lowercase().ends_with(".asc") && segs.last().is_some_and(|d| d == "Examples") {
                out.push((format!("{}.{name}", segs.join(".")), e.path()));
            }
        }
    }
    let mut out = vec![];
    for root in loaded_roots(folders).iter().filter(|r| r.is_dir()) {
        if let Some(p) = package_at(root) {
            walk(root, &mut vec![p.name], false, &mut out);
        }
    }
    for f in folders.iter().filter(|f| f.is_dir() && !f.join("package.mo").is_file()) {
        let own = if installed_file(f) { f.parent() } else { Some(f.as_path()) };
        let name = own.and_then(|d| d.file_name()).map_or("Circuits".into(), |n| n.to_string_lossy().replace('.', "_"));
        walk(f, &mut vec![name], true, &mut out);
    }
    out
}

pub fn library_folders(project: &[String]) -> Vec<PathBuf> {
    library_folders_in(&library_store(), project)
}

pub fn library_folders_in(store: &Path, project: &[String]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    let listed = project.iter().cloned().chain(user_entries_in(store));
    // (those that are there: a library not installed, a folder on a drive that is away, are said
    // ([not_installed]) and stop no compile of a model that needs nothing of them)
    for f in listed.map(|e| entry_folder(store, &e)).filter(|f| f.is_dir()).chain(user_libraries().filter(|u| u.is_dir())) {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// A package a library folder holds: its name, its version ("" where it says none), its folder
/// or file.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub path: PathBuf,
    /// the versions it stands in for as it is (`conversion(noneFromVersion = …)`)
    #[serde(skip)]
    pub none_from: Vec<String>,
    /// the libraries it says it is made for, with their versions (its own `uses`)
    #[serde(skip)]
    pub uses: Vec<(String, String)>,
}

/// A folder's or file's name as a package's: `Name 1.2.3` is Name at 1.2.3 (MLS 13.4.1).
fn versioned(stem: &str) -> (&str, Option<&str>) {
    match stem.split_once(' ') {
        Some((n, v)) if v.starts_with(|c: char| c.is_ascii_digit()) => (n, Some(v)),
        _ => (stem, None),
    }
}

/// A version's numbers, to order versions by ("4.1.0" before "4.10.0"; a build's suffix not).
fn version_key(v: &str) -> Vec<u64> {
    v.split(['.', '-', '+', ' ']).map_while(|p| p.parse().ok()).collect()
}

/// A package's own name, and the version and the versions stood in for that its annotation gives.
fn annotated(file: &Path) -> (Option<String>, String, Vec<String>, Vec<(String, String)>) {
    let Some(d) = parsed(file) else { return Default::default() };
    let Some((class, c)) = d.classes.iter().next() else { return Default::default() };
    // (its arguments as one call's: `version = "1.0.0"` is none of [annotation]'s graphics and calls)
    let a = parse_value(&format!("annotation({})", c.annotation.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(", ")));
    let text = |v: &V| if let V::Str(s) = v { Some(s.clone()) } else { None };
    let none_from = match a.get("conversion") {
        Some(V::Call(_, args)) => args.iter().filter(|(n, _)| n == "noneFromVersion").filter_map(|(_, v)| text(v)).collect(),
        _ => vec![],
    };
    let uses = match a.get("uses") {
        Some(V::Call(_, args)) => args.iter().filter_map(|(n, v)| v.get("version").and_then(text).map(|v| (n.clone(), v))).collect(),
        _ => vec![],
    };
    (Some(class.clone()), a.get("version").and_then(text).unwrap_or_default(), none_from, uses)
}

/// The package a folder with a `package.mo`, or a `.mo` file, is.
fn package_at(path: &Path) -> Option<Package> {
    let file = if path.is_dir() { path.join("package.mo") } else { path.to_path_buf() };
    if !file.is_file() {
        return None;
    }
    let stem = if path.is_dir() { path.file_name() } else { path.file_stem() }?.to_string_lossy().into_owned();
    let (name, named) = versioned(&stem);
    let (class, version, none_from, uses) = annotated(&file);
    // (its name is its class's: an installed repository that is a package itself is in a folder
    // named by its tag; the folder's or file's name where the file does not parse)
    Some(Package { name: class.unwrap_or_else(|| name.to_string()), version: named.map_or(version, str::to_string), path: path.to_path_buf(), none_from, uses })
}

/// The packages of a library folder: the folder itself if it is one, else those in it (and
/// those one level further down where its top holds no package folder: a repository's `src/`,
/// an archive's own folder); by name, a name's highest version first.
pub fn packages_in(folder: &Path) -> Vec<Package> {
    fn level(dir: &Path) -> (Vec<Package>, Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
        entries.sort();
        let is_mo = |p: &Path| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mo"));
        let found = entries.iter().filter(|p| p.is_dir() || is_mo(p)).filter_map(|p| package_at(p)).collect();
        (found, entries.into_iter().filter(|p| p.is_dir()).collect())
    }
    let mut found = match package_at(folder).filter(|_| folder.is_dir()) {
        Some(p) => vec![p],
        None => {
            // (no package folder at its top: those a level down too, beside the top's loose files;
            // a repository with a demo model at its top and its library in `src/`)
            let (mut found, dirs) = level(folder);
            if !found.iter().any(|p| p.path.is_dir()) {
                found.extend(dirs.iter().flat_map(|d| level(d).0));
            }
            found
        }
    };
    found.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| version_key(&b.version).cmp(&version_key(&a.version))));
    found
}

/// What is loaded of library folders, in lookup order: each folder's packages, their folders or
/// files (of `Lib 1.0.0` beside `Lib 2.0.0` the higher; a package a folder before has too: not).
/// These are the compiler's source roots and what the class library reads, so that both take the
/// same: given the folders, the compiler would skip a folder whole for one package it has seen.
/// A folder in which no package is found at its top goes as it is (the compiler's own search).
pub(super) fn loaded_roots(folders: &[PathBuf]) -> Vec<PathBuf> {
    let (mut seen, mut out): (Vec<String>, Vec<PathBuf>) = (vec![], vec![]);
    for f in folders {
        let all = packages_in(f);
        if all.is_empty() {
            out.push(f.clone());
        }
        for p in all {
            // (a file's every top-level class, not its first alone: the compiler skips a root for
            // any name it has seen, `package A` and `package B` in one file claim both)
            let file = if p.path.is_dir() { p.path.join("package.mo") } else { p.path.clone() };
            let mut names: Vec<String> = parsed(&file).map(|d| d.classes.iter().map(|(n, _)| n.clone()).collect()).unwrap_or_default();
            if !names.contains(&p.name) {
                names.push(p.name);
            }
            if !names.iter().any(|n| seen.contains(n)) {
                seen.extend(names);
                out.push(p.path);
            }
        }
    }
    out
}

/// A library as the libraries' list shows it.
#[derive(serde::Serialize, Clone, Debug)]
pub struct LibraryInfo {
    /// as listed (a folder's path, `github:owner/repo@ref`); "" for what comes with fabelica
    pub entry: String,
    /// "project", "user" (for every project), "folder" (the user's library folder), "builtin"
    pub scope: &'static str,
    /// its folder (none: a library not installed yet)
    pub path: Option<PathBuf>,
    /// a library of GitHub's: `owner/repo` and its tag, branch or commit
    pub source: Option<String>,
    pub reference: Option<String>,
    /// a folder that is not there, a library not installed
    pub missing: bool,
    pub packages: Vec<Package>,
    /// its packages another library before it in the order has too: those are loaded, not these
    pub hidden: Vec<String>,
}

/// Every library of a project in lookup order, what comes with fabelica last.
pub fn libraries(project: &[String]) -> Vec<LibraryInfo> {
    libraries_in(&library_store(), project)
}

pub fn libraries_in(store: &Path, project: &[String]) -> Vec<LibraryInfo> {
    let mut out: Vec<LibraryInfo> = vec![];
    let listed = project.iter().map(|e| (e.clone(), "project")).chain(user_entries_in(store).into_iter().map(|e| (e, "user")));
    let own = user_libraries().filter(|u| u.is_dir()).map(|u| (u.to_string_lossy().into_owned(), "folder"));
    for (entry, scope) in listed.chain(own) {
        if out.iter().any(|l| l.entry == entry) {
            continue;
        }
        let (github, folder) = (github_entry(&entry), entry_folder(store, &entry));
        let there = folder.is_dir();
        out.push(LibraryInfo {
            scope,
            path: there.then(|| folder.clone()),
            source: github.as_ref().map(|g| format!("{}/{}", g.owner, g.repo)),
            reference: github.map(|g| g.reference),
            missing: !there,
            packages: if there { packages_in(&folder) } else { vec![] },
            hidden: vec![],
            entry,
        });
    }
    let folders: Vec<PathBuf> = out.iter().filter_map(|l| l.path.clone()).collect();
    let builtin = |packages| LibraryInfo { entry: String::new(), scope: "builtin", path: None, source: None, reference: None, missing: false, packages, hidden: vec![] };
    if fabelica_lib_in(&folders).is_none() {
        out.push(builtin(vec![bundled_fabelica()]));
    }
    out.push(builtin(packages_in(msl_dir())));
    // (the first in the order that has a package is the one loaded; of a folder's versions the highest)
    let mut seen: Vec<String> = vec![];
    for l in &mut out {
        let mut mine: Vec<String> = vec![];
        for p in &l.packages {
            if seen.contains(&p.name) && !l.hidden.contains(&p.name) {
                l.hidden.push(p.name.clone());
            }
            if !mine.contains(&p.name) {
                mine.push(p.name.clone());
            }
        }
        seen.extend(mine);
    }
    out
}

/// The Fabelica library as built into fabelica, as a package.
fn bundled_fabelica() -> Package {
    static ONE: std::sync::OnceLock<Package> = std::sync::OnceLock::new();
    ONE.get_or_init(|| {
        let root = fabelica_root();
        package_at(&root.join("Fabelica")).unwrap_or(Package { name: "Fabelica".into(), version: String::new(), path: root, none_from: vec![], uses: vec![] })
    })
    .clone()
}

/// The package named `name` that is loaded with library folders `folders`: theirs first (the
/// first that has it, its highest version), then what comes with fabelica.
fn loaded(name: &str, folders: &[PathBuf]) -> Option<(Package, bool)> {
    let of = |ps: Vec<Package>| ps.into_iter().find(|p| p.name == name);
    if let Some(p) = folders.iter().find_map(|f| of(packages_in(f))) {
        return Some((p, false));
    }
    (name == "Fabelica").then(bundled_fabelica).or_else(|| of(packages_in(msl_dir()))).map(|p| (p, true))
}

/// What a model's `uses` annotation asks for: each library with its version.
pub fn uses_of(src: &str) -> Vec<(String, String)> {
    match model_annotation(src, "uses") {
        Some(V::Call(_, args)) => args.into_iter().filter_map(|(n, v)| match v.get("version") {
            Some(V::Str(s)) => Some((n, s.clone())),
            _ => None,
        }).collect(),
        _ => vec![],
    }
}

/// A model's library versions against those loaded.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Use {
    pub name: String,
    /// what the model's `uses` says ("": it names the library not)
    pub wanted: String,
    /// what is loaded ("": no such library, or one that says no version)
    pub loaded: String,
    /// the library is there
    pub found: bool,
    /// one of fabelica's own (the Fabelica library as built in, the MSL)
    pub builtin: bool,
    /// they differ, and the loaded one does not say it stands in for the wanted one
    pub mismatch: bool,
}

/// The libraries a model's `uses` names, each against what is loaded for it. `known`: a name the
/// model's class library has otherwise (a package of the diagram's own folder): there, no library
/// of the lists, and nothing to hold a version against.
pub fn uses_against(src: &str, folders: &[PathBuf], known: &dyn Fn(&str) -> bool) -> Vec<Use> {
    uses_of(src).into_iter().map(|(name, wanted)| {
        let l = loaded(&name, folders);
        if l.is_none() && known(&name) {
            return Use { name, wanted, loaded: String::new(), found: true, builtin: false, mismatch: false };
        }
        let (have, builtin) = l.as_ref().map_or((String::new(), false), |(p, b)| (p.version.clone(), *b));
        let stands_in = l.as_ref().is_some_and(|(p, _)| p.none_from.contains(&wanted));
        // (fabelica's own library, newer than the model's: read as it is)
        let older_of_ours = builtin && name == "Fabelica" && version_key(&wanted) < version_key(&have);
        let mismatch = l.is_none() || (!have.is_empty() && have != wanted && !stands_in && !older_of_ours);
        Use { name, wanted, loaded: have, found: l.is_some(), builtin, mismatch }
    }).collect()
}

/// What a diagram's `uses` and the libraries loaded for it disagree on, as findings of the
/// model as a whole (warnings: it may run all the same).
pub fn version_findings(src: &str, folders: &[PathBuf], known: &dyn Fn(&str) -> bool) -> Vec<Finding> {
    uses_against(src, folders, known).into_iter().filter(|u| u.mismatch).map(|u| Finding {
        inst: String::new(),
        pin: String::new(),
        error: false,
        message: match (u.found, u.builtin) {
            (false, _) => format!("this model uses the library {} {}, which is not among the libraries (Modelica Libraries…)", u.name, u.wanted),
            (true, true) => format!("this model is made for {} {}; this fabelica has {} {}", u.name, u.wanted, u.name, u.loaded),
            (true, false) => format!("this model is made for {} {}; loaded is {} {} (Modelica Libraries…)", u.name, u.wanted, u.name, u.loaded),
        },
    }).collect()
}

/// The loaded libraries that say they are made for another Standard Library than the one fabelica
/// brings, by its first number (`uses(Modelica(version = "3.2.3"))` against 4.1.0): between those
/// the Standard Library renamed what every library uses (`Modelica.SIunits` is
/// `Modelica.Units.SI`), so such a library's classes do not compile, and what the compiler then
/// says is a long list of names it does not find. Said in one sentence each.
pub fn library_misfits(folders: &[PathBuf]) -> Vec<String> {
    let ours = packages_in(msl_dir()).into_iter().find(|p| p.name == "Modelica").map(|p| p.version).unwrap_or_default();
    let major = |v: &str| version_key(v).first().copied();
    loaded_roots(folders).iter().filter_map(|r| package_at(r)).filter_map(|p| {
        let made_for = p.uses.iter().find(|(n, _)| n == "Modelica").map(|(_, v)| v.clone())?;
        (major(&made_for).is_some() && major(&made_for) != major(&ours)).then(|| {
            format!("the library {}{} is made for the Modelica Standard Library {made_for}; fabelica brings {ours}, in which many of the names it uses are others: its classes will not compile (a version of it for the Standard Library {} is needed)",
                p.name, if p.version.is_empty() { String::new() } else { format!(" {}", p.version) }, major(&ours).map_or(ours.clone(), |m| m.to_string()))
        })
    }).collect()
}

/// What stands in the way of using the library in folder `folder`, found by reading it as the
/// compiler does (every package of it: a file that does not parse, a layout it refuses) and by
/// what it says it is made for ([library_misfits]); none: it reads. The compiler's cache of the
/// library is written by this, so its first use starts faster.
pub fn library_problems(folder: &Path) -> Vec<String> {
    let mut out = library_misfits(&[folder.to_path_buf()]);
    for root in loaded_roots(&[folder.to_path_buf()]) {
        if let Err(e) = rumoca_compile::source_roots::parse_source_root_with_cache(&root) {
            // (the compiler's words, their first lines: the file and the place are in them)
            let said: Vec<String> = format!("{e:#}").lines().map(str::trim_end).filter(|l| !l.is_empty()).take(6).map(str::to_string).collect();
            out.push(said.join("\n").replace(&format!("{}{}", folder.display(), std::path::MAIN_SEPARATOR), ""));
        }
    }
    out
}

/// The libraries a project or the user lists that are not there: a library of GitHub's not
/// installed on this computer, a folder that is not found; as findings of the model as a whole
/// (the command line and an APC file say it too: [github_installed]).
pub fn not_installed(project: &[String]) -> Vec<Finding> {
    let store = library_store();
    let mut out: Vec<Finding> = vec![];
    let mut listed: Vec<String> = vec![];
    for e in project.iter().cloned().chain(user_entries_in(&store)) {
        if listed.contains(&e) || entry_folder(&store, &e).is_dir() {
            continue;
        }
        let message = match github_entry(&e) {
            Some(_) => format!("the library {} is listed and not installed on this computer (Modelica Libraries…)", e.trim_start_matches("github:")),
            None => format!("the library folder {e} is listed and not found (Modelica Libraries…)"),
        };
        out.push(Finding { inst: String::new(), pin: String::new(), error: false, message });
        listed.push(e);
    }
    out
}

/// The versions of the libraries a model's text names, as its `uses` is to say them: every
/// loaded library with a version whose name the text uses (its own name not), and what its
/// `uses` says already of a library the text names that is not loaded.
pub fn uses_for(src: &str, folders: &[PathBuf]) -> Vec<(String, String)> {
    // (the names its `uses` says itself are none the model uses: a library no longer named goes)
    let names = idents(&set_uses(src, &[]).unwrap_or_else(|_| src.to_string()));
    // (its own library: a class `within Lib.Sub` is of Lib)
    let own = scope_of(src);
    let own = own.split('.').next().unwrap_or_default();
    let mut all: Vec<Package> = folders.iter().flat_map(|f| packages_in(f)).collect();
    if fabelica_lib_in(folders).is_none() {
        all.push(bundled_fabelica());
    }
    all.extend(packages_in(msl_dir()));
    // (the first of a name is the one loaded: where that says no version, a later one's is not the model's)
    let (mut seen, mut out): (Vec<String>, Vec<(String, String)>) = (vec![], vec![]);
    for p in all {
        if seen.contains(&p.name) {
            continue;
        }
        seen.push(p.name.clone());
        if !p.version.is_empty() && p.name != own && names.contains(&p.name) {
            out.push((p.name, p.version));
        }
    }
    // (a library its `uses` names that the text still names and none is loaded for, one not
    // installed on this computer, a package of the diagram's own folder: stays as it says it,
    // there is no loaded version to write in its place)
    out.extend(uses_of(src).into_iter().filter(|(n, _)| !seen.contains(n) && n != own && names.contains(n)));
    out
}

/// A repository's archive at a ref, unpacked into `into` without its own top folder: regular
/// files and folders alone (no links), none outside `into`, at most 1 GB and 200000 of them.
pub fn unpack_archive(tar_gz: &[u8], into: &Path) -> Result<(), String> {
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(tar_gz));
    let (mut total, mut entries): (u64, u32) = (0, 0);
    for e in ar.entries().map_err(|e| e.to_string())? {
        let mut e = e.map_err(|e| e.to_string())?;
        let kind = e.header().entry_type();
        let path = e.path().map_err(|e| e.to_string())?.into_owned();
        // (owner-repo-ref/…: its own folder goes)
        let rel: PathBuf = path.components().skip(1).collect();
        if rel.as_os_str().is_empty() || !(kind.is_file() || kind.is_dir()) {
            continue;
        }
        // (folders and empty files weigh nothing and fill a disk's table all the same)
        entries += 1;
        if entries > 200_000 {
            return Err("the archive has more than 200000 files and folders".into());
        }
        if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            return Err(format!("the archive has a file outside its folder: {}", path.display()));
        }
        let to = into.join(&rel);
        if kind.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
            continue;
        }
        total += e.size();
        if total > 1 << 30 {
            return Err("the archive is larger than 1 GB".into());
        }
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let mut f = std::fs::File::create(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        std::io::copy(&mut e, &mut f).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(())
}

/// A repository unpacked in `all`, its Modelica packages alone moved into `kept` (where they
/// were), with its license and readme files: a repository's tests, documentation and tools hold
/// packages and models of their own, which are none of the library's. A repository that is a
/// package itself: all of it, as that package's folder.
fn keep_packages(all: &Path, kept: &Path, repo: &str) -> Result<(), String> {
    let packages = packages_in(all);
    // (in a folder of its package's name: the compiler takes a package's name from its folder)
    if let Some(p) = packages.iter().find(|p| p.path == all) {
        // (a package.mo that does not parse names no class: the repository's name, not the
        // unpacking folder's, which [package_at] gave)
        let name = if all.file_name().is_some_and(|f| f.to_string_lossy() == p.name) { repo } else { &p.name };
        // (a quoted name is the archive's to choose, `'../../x'`: no way out of its folder)
        if name.contains(['/', '\\']) {
            return Err(format!("its package's name is no folder's name: {name}"));
        }
        std::fs::create_dir_all(kept).map_err(|e| e.to_string())?;
        return std::fs::rename(all, kept.join(name)).map_err(|e| e.to_string());
    }
    let about = |n: &str| ["license", "licence", "copying", "notice", "readme"].iter().any(|w| n.to_lowercase().starts_with(w));
    let top = std::fs::read_dir(all).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && p.file_name().is_some_and(|n| about(&n.to_string_lossy())));
    for from in packages.into_iter().map(|p| p.path).chain(top) {
        let to = kept.join(from.strip_prefix(all).map_err(|e| e.to_string())?);
        std::fs::create_dir_all(to.parent().unwrap_or(kept)).map_err(|e| e.to_string())?;
        std::fs::rename(&from, &to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(())
}

/// A downloaded archive installed as library `g`: unpacked beside its place, its packages moved
/// there (one installed before: replaced). An archive without a Modelica package is refused.
pub fn install_archive(store: &Path, g: &GitHub, tar_gz: &[u8]) -> Result<PathBuf, String> {
    // (one at a time: two windows' installs of v1.6.0 and v1.6.1 would unpack into one folder)
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = g.dir(store);
    let (all, kept) = (dir.with_extension(format!("all{}", std::process::id())), dir.with_extension(format!("part{}", std::process::id())));
    _ = (std::fs::remove_dir_all(&all), std::fs::remove_dir_all(&kept));
    std::fs::create_dir_all(&all).map_err(|e| format!("{}: {e}", all.display()))?;
    let done = unpack_archive(tar_gz, &all).and_then(|()| match packages_in(&all).is_empty() {
        true => Err(format!("{}/{} at {} holds no Modelica package (a folder with a package.mo, at its top or one below)", g.owner, g.repo, g.reference)),
        false => keep_packages(&all, &kept, &g.repo),
    });
    let done = done.and_then(|()| {
        // (the one installed before moved aside, and back where the new one cannot take its place:
        // a file of it held open on Windows leaves it whole, not half deleted and still listed as installed)
        let old = dir.with_extension(format!("old{}", std::process::id()));
        _ = std::fs::remove_dir_all(&old);
        let had = std::fs::rename(&dir, &old).is_ok();
        let moved = std::fs::rename(&kept, &dir).map_err(|e| format!("{}: {e}", dir.display()));
        // (the old one goes once the new one is there; one that does not come back to its place
        // stays where it was moved to, not deleted as the only copy)
        match &moved {
            Ok(()) => _ = std::fs::remove_dir_all(&old),
            Err(_) if had => _ = std::fs::rename(&old, &dir),
            Err(_) => {}
        }
        moved
    });
    _ = (std::fs::remove_dir_all(&all), std::fs::remove_dir_all(&kept));
    done.map(|()| dir)
}

/// An installed library of GitHub's removed from the store (its folders left empty too).
pub fn uninstall(store: &Path, g: &GitHub) -> Result<(), String> {
    let dir = g.dir(store);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    // (the repository's and the owner's folders, once empty)
    for d in dir.ancestors().skip(1).take(2) {
        _ = std::fs::remove_dir(d);
    }
    Ok(())
}

pub(super) fn http() -> Result<reqwest::Client, String> {
    let _ = rustls::crypto::ring::default_provider().install_default(); // (there already: the updater's, the same)
    // (GitHub's API answers no client without a name; nothing of the user's goes along)
    // (no answer for a minute: given up; no limit on the whole, a large library's download takes what its line gives)
    reqwest::Client::builder().user_agent("fabelica").connect_timeout(std::time::Duration::from_secs(30)).read_timeout(std::time::Duration::from_secs(60)).build().map_err(|e| e.to_string())
}

async fn api(http: &reqwest::Client, path: &str) -> Result<serde_json::Value, String> {
    let r = http.get(format!("https://api.github.com/repos/{path}")).header("Accept", "application/vnd.github+json").send().await.map_err(|e| format!("GitHub is not reached: {e}"))?;
    match r.status().as_u16() {
        200 => r.json().await.map_err(|e| e.to_string()),
        404 => Err("not found".into()),
        403 | 429 => Err("GitHub answers no more questions from this address for now (its limit for clients without a login): try again in an hour, or name the version yourself".into()),
        s => Err(format!("GitHub answered {s}")),
    }
}

/// The versions a repository offers: its tags, newest first (at most 100), and its default
/// branch last.
pub async fn github_versions(owner: &str, repo: &str) -> Result<Vec<String>, String> {
    if !name_ok(owner) || !name_ok(repo) {
        return Err(format!("{owner}/{repo}: not a repository of GitHub's"));
    }
    let http = http()?;
    let about = api(&http, &format!("{owner}/{repo}")).await.map_err(|e| if e == "not found" { format!("{owner}/{repo}: no such repository on GitHub (or a private one)") } else { e })?;
    // (not told: said, not taken for a repository without tags, whose default branch would be installed)
    let tags = api(&http, &format!("{owner}/{repo}/tags?per_page=100")).await?;
    let mut out: Vec<String> = tags.as_array().into_iter().flatten().filter_map(|t| t["name"].as_str().map(str::to_string)).filter(|t| ref_ok(t)).collect();
    // (the latest release first: tags come by name, not by date; also where it is none of the
    // 100 tags told)
    if let Some(latest) = api(&http, &format!("{owner}/{repo}/releases/latest")).await.ok().and_then(|r| r["tag_name"].as_str().map(str::to_string)).filter(|t| ref_ok(t)) {
        out.retain(|t| *t != latest);
        out.insert(0, latest);
    }
    out.extend(about["default_branch"].as_str().filter(|b| ref_ok(b)).map(str::to_string));
    Ok(out)
}

/// A folder's page (`…/tree/main/src`) read as a version, `main/src`: the version the repository
/// offers that it begins with, not the path after it (None: as it was read).
pub fn offered(source: &str, reference: &str, versions: &[String]) -> Option<String> {
    (source.contains("/tree/") && !versions.iter().any(|v| v == reference)).then(|| versions.iter().find(|v| reference.starts_with(&format!("{v}/"))).cloned()).flatten()
}

/// What was typed for a library of GitHub's as an entry to list: with the version typed, else the
/// repository's latest release (no release: its newest tag, no tag: its default branch).
pub async fn github_entry_for(source: &str) -> Result<GitHub, String> {
    let (owner, repo, reference) = github_source(source)?;
    let reference = match reference {
        // (a folder's page: GitHub asked which version its path begins with; a version typed plainly not)
        Some(r) if source.contains("/tree/") && r.contains('/') => {
            let versions = github_versions(&owner, &repo).await.unwrap_or_default();
            offered(source, &r, &versions).unwrap_or(r)
        }
        Some(r) => r,
        None => github_versions(&owner, &repo).await?.into_iter().next().ok_or_else(|| format!("{owner}/{repo} offers no version"))?,
    };
    Ok(GitHub { owner, repo, reference })
}

/// Library `g` downloaded from GitHub and installed into the store; its folder.
pub async fn github_install(store: &Path, g: &GitHub) -> Result<PathBuf, String> {
    let http = http()?;
    let url = format!("https://codeload.github.com/{}/{}/tar.gz/{}", g.owner, g.repo, g.reference);
    let mut r = http.get(&url).send().await.map_err(|e| format!("GitHub is not reached: {e}"))?;
    if !r.status().is_success() {
        return Err(match r.status().as_u16() {
            404 => format!("{}/{} has no tag, branch or commit {} (or is a private repository)", g.owner, g.repo, g.reference),
            s => format!("GitHub answered {s} for {}/{} at {}", g.owner, g.repo, g.reference),
        });
    }
    // (as it comes, given up past what is unpacked at most: no archive of any size whole in memory)
    let mut bytes: Vec<u8> = vec![];
    while let Some(c) = r.chunk().await.map_err(|e| format!("the download broke off: {e}"))? {
        if bytes.len() + c.len() > 1 << 30 {
            return Err("the archive is larger than 1 GB".into());
        }
        bytes.extend_from_slice(&c);
    }
    let (store, g) = (store.to_path_buf(), g.clone());
    tauri::async_runtime::spawn_blocking(move || install_archive(&store, &g, &bytes)).await.map_err(|e| e.to_string())?
}
