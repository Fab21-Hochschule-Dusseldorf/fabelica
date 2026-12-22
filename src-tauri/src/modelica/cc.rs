//! The C compiler fabelica builds with: an FMU's library (its export, an FMU block's sources), an
//! embedded FMU's measurements. The one set in the C Compiler dialog (`c-compiler.txt` in
//! fabelica's data folder, this computer's), else the first one found ([`candidates`]): cc, clang
//! or gcc on the PATH and where installers put them, the Zig fabelica downloaded ([`download_zig`]).

use super::*;

/// The Zig fabelica downloads where a computer has no C compiler (`zig cc`: clang with the C
/// libraries of every system, MIT), from ziglang.org, checked against its SHA-256 here (the
/// release's index.json): (system, architecture, file, SHA-256, MB).
pub const ZIG_VERSION: &str = "0.17.1";
const ZIG_BUILDS: [(&str, &str, &str, &str, u32); 6] = [
    ("windows", "x86_64", "zig-x86_64-windows-0.17.1.zip", "b03f477a1943673e02aca0f570e8030dffd536ce1f45cbc4d3326ec31159562e", 100),
    ("windows", "aarch64", "zig-aarch64-windows-0.17.1.zip", "4789895bdb1e312a2ea73b2a7c0a0cc8d2ab62ba6976e834a7c54cf443377c15", 96),
    ("macos", "aarch64", "zig-aarch64-macos-0.17.1.tar.xz", "75f1bc7a1e9852f17ec9a0c1895f767c4ec56d46bc8a834920eece1d0359dd8d", 54),
    ("macos", "x86_64", "zig-x86_64-macos-0.17.1.tar.xz", "9af07b20319fbd0c92ee46ad23e81d6a782b1aaea2cfb8dcbff35f1d2c7ddbb7", 60),
    ("linux", "x86_64", "zig-x86_64-linux-0.17.1.tar.xz", "3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a", 57),
    ("linux", "aarch64", "zig-aarch64-linux-0.17.1.tar.xz", "a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795", 53),
];

/// What is said where no compiler is found.
pub(super) const NONE_FOUND: &str = "no C compiler is found (cc, clang, gcc): fabelica's C Compiler dialog (File menu; on a Mac the fabelica menu) finds one or downloads one";

/// How a compiler is run: Zig as `zig cc`.
pub(super) fn cc_command(cc: &std::path::Path) -> std::process::Command {
    let mut c = crate::git::command(&cc.to_string_lossy());
    if cc.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("zig")) {
        c.arg("cc");
    }
    // (its own folder first on its PATH: a compiler found outside the PATH, MSYS2's or MATLAB's MinGW,
    // has its parts load their DLLs from there, which Windows finds through the PATH alone)
    if let Some(dir) = cc.parent().filter(|d| d.is_dir()) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        if let Ok(joined) = std::env::join_paths(std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&path))) {
            c.env("PATH", joined);
        }
    }
    c
}

/// Its first line to `--version`, if it answers.
fn version(cc: &std::path::Path) -> Option<String> {
    let o = cc_command(cc).arg("--version").output().ok().filter(|o| o.status.success())?;
    let first = String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").trim().to_string();
    Some(if first.is_empty() { "(answers, no version)".into() } else { first })
}

fn setting_file() -> std::path::PathBuf {
    app_data().join("c-compiler.txt")
}

/// The compiler set in the dialog; none: the first one found.
pub fn compiler_setting() -> Option<std::path::PathBuf> {
    let s = std::fs::read_to_string(setting_file()).ok()?;
    Some(s.trim()).filter(|s| !s.is_empty()).map(std::path::PathBuf::from)
}

/// The compiler set (none: the first one found).
pub fn set_compiler(path: Option<&str>) -> Result<(), String> {
    let f = setting_file();
    match path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => std::fs::create_dir_all(app_data()).and_then(|()| std::fs::write(&f, p)),
        None => std::fs::remove_file(&f).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
    .map_err(|e| format!("{}: {e}", f.display()))
}

fn zig_exe() -> std::path::PathBuf {
    app_data().join(format!("zig-{ZIG_VERSION}")).join(if cfg!(windows) { "zig.exe" } else { "zig" })
}

/// The compilers this computer may have, in the order an automatic choice asks them, with where
/// each comes from: cc, clang and gcc on the PATH and in the folders installers put them (an app
/// started from the Finder or the Start menu has a short PATH), the Zig downloaded. On a Mac
/// without its developer tools /usr/bin's are left out: stand-ins that open the tools' installer.
fn candidates() -> Vec<(std::path::PathBuf, &'static str)> {
    let exe = |n: &str| if cfg!(windows) { format!("{n}.exe") } else { n.to_string() };
    let mut dirs: Vec<(std::path::PathBuf, &'static str)> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).map(|d| (d, "on the PATH")).collect()).unwrap_or_default();
    if cfg!(target_os = "macos") {
        dirs.extend([("/opt/homebrew/bin", "Homebrew"), ("/usr/local/bin", "Homebrew"), ("/opt/homebrew/opt/llvm/bin", "Homebrew's LLVM"), ("/usr/local/opt/llvm/bin", "Homebrew's LLVM")].map(|(d, f)| (d.into(), f)));
    }
    if cfg!(windows) {
        dirs.extend([(r"C:\msys64\ucrt64\bin", "MSYS2"), (r"C:\msys64\mingw64\bin", "MSYS2"), (r"C:\msys64\clang64\bin", "MSYS2"), (r"C:\Program Files\LLVM\bin", "LLVM"), (r"C:\TDM-GCC-64\bin", "TDM-GCC"), (r"C:\Strawberry\c\bin", "Strawberry Perl")].map(|(d, f)| (d.into(), f)));
        // (MATLAB's MinGW add-on: a folder of each release)
        for r in std::fs::read_dir(r"C:\ProgramData\MATLAB\SupportPackages").into_iter().flatten().flatten() {
            dirs.push((r.path().join(r"3P.instrset\mingw_w64.instrset\bin"), "MATLAB's MinGW"));
        }
    }
    let stand_ins = cfg!(target_os = "macos") && !crate::git::command("xcode-select").arg("-p").output().is_ok_and(|o| o.status.success());
    let mut out: Vec<(std::path::PathBuf, &'static str)> = vec![];
    for (d, from) in dirs {
        if stand_ins && d.starts_with("/usr/bin") {
            continue;
        }
        for n in ["cc", "clang", "gcc"] {
            let f = d.join(exe(n));
            if f.is_file() && !out.iter().any(|o| o.0 == f) {
                out.push((f, from));
            }
        }
    }
    if zig_exe().is_file() {
        out.push((zig_exe(), "downloaded by fabelica"));
    }
    out
}

/// A compiler as the dialog shows it.
#[derive(Serialize, Clone, Debug)]
pub struct Compiler {
    pub path: String,
    pub version: String,
    pub from: String,
}

/// The compilers found that answer, as an automatic choice takes them (the first); of those in one
/// folder that answer alike (cc, clang and gcc of the developer tools), the first.
pub fn compilers_found() -> Vec<Compiler> {
    let mut out: Vec<Compiler> = vec![];
    for (p, from) in candidates() {
        let Some(version) = version(&p) else { continue };
        if out.iter().any(|o| o.version == version && std::path::Path::new(&o.path).parent() == p.parent()) {
            continue;
        }
        out.push(Compiler { path: p.to_string_lossy().into_owned(), version, from: from.into() });
    }
    out
}

/// The compiler a build takes: the one named (`--cc`: its program, or a folder with cc, clang or
/// gcc in it; `~` the home folder), else the one set in the dialog, else the first found.
pub(super) fn c_compiler(compiler: Option<&std::path::Path>) -> Result<std::path::PathBuf, String> {
    if let Some(c) = compiler {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(std::path::PathBuf::from);
        let c = match (c.strip_prefix("~"), &home) {
            (Ok(rest), Some(h)) => h.join(rest),
            _ => c.to_path_buf(),
        };
        return match c.is_dir() {
            true => ["cc", "clang", "gcc", "zig"].into_iter().flat_map(|n| [c.join(n), c.join(format!("{n}.exe"))]).find(|p| p.is_file()).ok_or_else(|| format!("{}: no cc, clang, gcc or zig in this folder", c.display())),
            false => Ok(c),
        };
    }
    if let Some(c) = compiler_setting() {
        return match version(&c) {
            Some(_) => Ok(c),
            None => Err(format!("the C compiler set in fabelica's C Compiler dialog, {}, does not answer: choose another there, or Automatic", c.display())),
        };
    }
    candidates().into_iter().map(|c| c.0).find(|c| version(c).is_some()).ok_or_else(|| NONE_FOUND.to_string())
}

/// The compiler a build takes now, as the dialog shows it; or why there is none.
pub fn compiler_in_use() -> Result<Compiler, String> {
    let cc = c_compiler(None)?;
    let from = if compiler_setting().is_some() { "set here" } else { candidates().into_iter().find(|c| c.0 == cc).map_or("found", |c| c.1) };
    Ok(Compiler { path: cc.to_string_lossy().into_owned(), version: version(&cc).unwrap_or_default(), from: from.into() })
}

/// Whether a compiler (none: the one a build takes) builds an FMU's library: a one-line C file
/// built as a shared library with the flags of an FMU, what it was built for said.
pub fn compiler_check(compiler: Option<&std::path::Path>) -> Result<String, String> {
    let cc = c_compiler(compiler)?;
    let t = std::time::Instant::now();
    let files = [("sources/probe.c".to_string(), b"int fabelica_probe(int x) { return x + 1; }\n".to_vec())];
    let (_, _, how) = super::fmu::built(&files, "probe", super::fmu::Fmi::Three, Some(&cc))?;
    Ok(format!("{} builds a library for {how} ({} s)", cc.display(), num((t.elapsed().as_secs_f64() * 10.0).round() / 10.0)))
}

/// What the download offers this computer: (file, MB), none where ziglang.org has no build for it.
pub fn zig_offer() -> Option<(&'static str, u32)> {
    ZIG_BUILDS.iter().find(|b| b.0 == std::env::consts::OS && b.1 == std::env::consts::ARCH).map(|b| (b.2, b.4))
}

/// Zig downloaded into fabelica's data folder (`zig-<version>`), if it is not there yet: checked
/// against its SHA-256, unpacked aside and renamed, never half there.
pub fn download_zig() -> Result<std::path::PathBuf, String> {
    download_zig_to(&zig_exe())
}

/// [`download_zig`] as `exe`, its folder Zig's.
fn download_zig_to(exe: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let (_, _, file, sum, _) = ZIG_BUILDS.iter().find(|b| b.0 == std::env::consts::OS && b.1 == std::env::consts::ARCH).ok_or_else(|| format!("ziglang.org has no Zig for this computer ({} {})", std::env::consts::OS, std::env::consts::ARCH))?;
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if exe.is_file() && version(exe).is_some() {
        return Ok(exe.to_path_buf());
    }
    let bytes = super::mcu_block::download(&format!("https://ziglang.org/download/{ZIG_VERSION}/{file}"))?;
    {
        use sha2::Digest;
        let got: String = sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if got != *sum {
            return Err(format!("{file} is not the one published (its SHA-256 is {got})"));
        }
    }
    let to = exe.parent().ok_or("no folder")?;
    let part = to.with_file_name(format!(".zig-{ZIG_VERSION}.part{}", std::process::id()));
    _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| format!("{}: {e}", part.display()))?;
    let done = (|| {
        if file.ends_with(".zip") {
            zip::ZipArchive::new(std::io::Cursor::new(&bytes)).and_then(|mut z| z.extract(&part)).map_err(|e| format!("{file}: {e}"))?;
        } else {
            // (a .tar.xz: the system's tar unpacks it, macOS's and Linux's know xz)
            let archive = part.join(file);
            std::fs::write(&archive, &bytes).map_err(|e| e.to_string())?;
            let o = crate::git::command("tar").arg("-xJf").arg(&archive).arg("-C").arg(&part).output().map_err(|e| format!("tar does not start: {e}"))?;
            if !o.status.success() {
                return Err(format!("tar does not unpack {file}: {}", String::from_utf8_lossy(&o.stderr).trim()));
            }
            _ = std::fs::remove_file(&archive);
        }
        // (the archive's one folder, zig-<arch>-<system>-<version>, is Zig's)
        let top = std::fs::read_dir(&part).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.is_dir()).ok_or_else(|| format!("{file} holds no folder"))?;
        _ = std::fs::remove_dir_all(to);
        std::fs::rename(&top, to).map_err(|e| format!("{}: {e}", to.display()))
    })();
    _ = std::fs::remove_dir_all(&part);
    done?;
    match version(exe) {
        Some(_) => Ok(exe.to_path_buf()),
        None => Err(format!("the Zig downloaded ({}) does not run on this computer", exe.display())),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn zig_runs_as_zig_cc() {
        let c = super::cc_command(std::path::Path::new("/x/zig"));
        assert_eq!(c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>(), ["cc"]);
        let c = super::cc_command(std::path::Path::new("/usr/bin/cc"));
        assert_eq!(c.get_args().count(), 0);
        // (each system fabelica ships for has a Zig to download)
        for (os, arch) in [("windows", "x86_64"), ("windows", "aarch64"), ("macos", "aarch64"), ("macos", "x86_64"), ("linux", "x86_64")] {
            assert!(super::ZIG_BUILDS.iter().any(|b| b.0 == os && b.1 == arch && b.2.contains(super::ZIG_VERSION) && b.3.len() == 64), "{os} {arch}");
        }
    }

    /// Zig downloaded (into a folder of the test's), checked, unpacked, and building an FMU's
    /// library as `zig cc`: a download of 50 to 100 MB, so asked for alone (`--ignored`).
    #[test]
    #[ignore]
    fn zig_downloads_and_builds_a_library() {
        let dir = std::env::temp_dir().join(format!("fabelica-zig-test-{}", std::process::id()));
        let exe = dir.join(format!("zig-{}", super::ZIG_VERSION)).join(if cfg!(windows) { "zig.exe" } else { "zig" });
        let got = super::download_zig_to(&exe).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(got, exe);
        assert!(super::version(&exe).is_some_and(|v| v.contains("clang")), "{:?}", super::version(&exe));
        let said = super::compiler_check(Some(&exe)).unwrap_or_else(|e| panic!("{e}"));
        assert!(said.contains("builds a library for"), "{said}");
        println!("{said}");
        // (a second time: there already, not fetched again)
        assert_eq!(super::download_zig_to(&exe), Ok(exe.clone()));
        std::fs::remove_dir_all(dir).ok();
    }

    /// The compiler a build takes builds an FMU's library, where this computer has one.
    #[test]
    fn the_compiler_found_builds_a_library() {
        if super::c_compiler(None).is_err() {
            return;
        }
        let said = super::compiler_check(None).unwrap_or_else(|e| panic!("{e}"));
        assert!(said.contains("builds a library for"), "{said}");
    }
}
