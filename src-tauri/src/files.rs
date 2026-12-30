//! Files written whole or not at all: a temp file beside the target, synced, renamed over it.

use std::sync::Mutex;

pub(crate) static SAVES: Mutex<()> = Mutex::new(());

/// Write a uniquely named temp file next to the target, sync, rename: a full disk or crash never
/// truncates the user's file. Mode, and on macOS xattrs (Finder tags) and ACLs, carry over (the
/// temp file is private until then). Symlinks are written through; a file we may not write is
/// refused like a plain write. Where a rename cannot preserve the file (hard
/// links) or the folder is not writable, it falls back to an in-place write.
pub(crate) fn write_atomic(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let _serial = SAVES.lock().unwrap_or_else(|e| e.into_inner());
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let exists = path.exists();
    if exists {
        std::fs::OpenOptions::new().write(true).open(&path)?; // ownership, ACLs, read-only: as fs::write
    }
    #[cfg(unix)]
    if std::fs::metadata(&path).is_ok_and(|m| std::os::unix::fs::MetadataExt::nlink(&m) > 1) {
        return std::fs::write(&path, data); // a rename would split the hard link
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let prefix = format!("{name}.nomospice-");
    if let Some(dir) = path.parent().filter(|_| !name.is_empty()) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with(&prefix) && is_stale(&e.path()) {
                let _ = std::fs::remove_file(e.path()); // leftover of an interrupted save
            }
        }
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let mut tmp = path.clone().into_os_string();
    tmp.push(format!(".nomospice-{}-{nanos}", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    if exists {
        // private until copy_metadata applies the original mode; a new file just follows the umask
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    }
    let mut f = match opts.open(&tmp) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return std::fs::write(&path, data), // folder not writable
        Err(e) => return Err(e),
    };
    let res = f.write_all(data).and_then(|_| f.sync_all()).and_then(|_| {
        if exists {
            copy_metadata(&path, &tmp)?;
        }
        std::fs::rename(&tmp, &path)
    });
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Mode (via chmod, so the umask cannot strip group/other bits) and, on macOS, ACLs and
/// xattrs such as Finder tags. The modification time stays the new one.
pub(crate) fn copy_metadata(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::set_permissions(to, std::fs::metadata(from)?.permissions())?;
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{c_char, c_int, c_void, CString};
        use std::os::unix::ffi::OsStrExt;
        extern "C" {
            fn copyfile(from: *const c_char, to: *const c_char, state: *mut c_void, flags: u32) -> c_int;
        }
        const COPYFILE_ACL: u32 = 1 << 0;
        const COPYFILE_XATTR: u32 = 1 << 2;
        let (a, b) = (CString::new(from.as_os_str().as_bytes())?, CString::new(to.as_os_str().as_bytes())?);
        if unsafe { copyfile(a.as_ptr(), b.as_ptr(), std::ptr::null_mut(), COPYFILE_ACL | COPYFILE_XATTR) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Older than [`STALE`]: safe to treat as left behind by a dead process.
pub(crate) fn is_stale(p: &std::path::Path) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() > STALE)
}

pub(crate) const STALE: std::time::Duration = std::time::Duration::from_secs(60);

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn atomic_save_keeps_file_identity() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("nomospice-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.asc");
        std::fs::write(&f, "old").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o664)).unwrap();
        let link = dir.join("link.asc");
        let _ = std::os::unix::fs::symlink(&f, &link);
        #[cfg(target_os = "macos")]
        assert!(std::process::Command::new("/usr/bin/xattr").args(["-w", "user.nomospice", "tag"]).arg(&f).status().unwrap().success());
        super::write_atomic(&link, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new");
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "link replaced");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o664);
        #[cfg(target_os = "macos")]
        assert!(std::process::Command::new("/usr/bin/xattr").args(["-p", "user.nomospice"]).arg(&f).output().unwrap().status.success(), "xattr lost");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "temp file left behind");
        std::fs::remove_dir_all(dir).ok();
    }
}
