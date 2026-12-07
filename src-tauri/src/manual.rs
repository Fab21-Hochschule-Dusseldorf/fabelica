//! The manual the app brings, served on this computer alone (127.0.0.1, read only) for the browser:
//! a page opened from disk is kept to its own folder by some browsers (Safari: its styles and scripts
//! in ../assets not loaded, a place on it, `#…`, dropped), a page served by http is not.

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

static SERVED: Mutex<Option<u16>> = Mutex::new(None);

/// The port the manual in `dir` is served at: started the first time, for as long as the app runs (one
/// that failed to start tried again the next time).
pub fn port(dir: &Path) -> Result<u16, String> {
    let mut served = SERVED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(port) = *served {
        return Ok(port);
    }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("the manual could not be served: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            // (an accept that fails, out of file handles: a pause, not a loop at full speed)
            let Ok(stream) = stream else {
                std::thread::sleep(std::time::Duration::from_millis(100));
                continue;
            };
            let dir = dir.clone();
            std::thread::spawn(move || _ = answer(stream, &dir));
        }
    });
    *served = Some(port);
    Ok(port)
}

/// One request: the file its path names inside the manual, or 404.
fn answer(mut stream: TcpStream, dir: &Path) -> std::io::Result<()> {
    // (a connection that never asks, a browser's opened ahead: given up, its thread not kept)
    stream.set_read_timeout(Some(std::time::Duration::from_secs(30)))?;
    // (nor one that stops reading what it asked for)
    stream.set_write_timeout(Some(std::time::Duration::from_secs(30)))?;
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    // (its headers read too: a socket closed with them unread may be reset before the answer is; a part of
    // the file asked for, `Range: bytes=0-1`, as Safari asks for a video, which it plays only so)
    let (mut header, mut range) = (String::new(), None);
    while reader.read_line(&mut header)? > 2 {
        if let Some((_, v)) = header.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("range")) {
            range = v.trim().strip_prefix("bytes=").map(str::to_string);
        }
        header.clear();
    }
    let path = line.split_whitespace().nth(1).unwrap_or("/");
    let found = file_of(dir, &decode(path.split(['?', '#']).next().unwrap_or("/"))).and_then(|f| Some((std::fs::File::open(&f).ok()?, f)));
    let (status, body, kind, part) = match found {
        Some((mut file, f)) => {
            let len = file.metadata()?.len() as usize;
            match range.as_deref().and_then(|r| span(r, len)) {
                // (its span alone read: a video's many parts, not the whole file for each)
                Some((a, b)) => {
                    let mut body = vec![0; b - a + 1];
                    file.seek(SeekFrom::Start(a as u64))?;
                    file.read_exact(&mut body)?;
                    ("206 Partial Content", body, kind_of(&f), format!("Content-Range: bytes {a}-{b}/{len}\r\n"))
                }
                None => {
                    let mut body = vec![];
                    file.read_to_end(&mut body)?;
                    ("200 OK", body, kind_of(&f), String::new())
                }
            }
        }
        None => ("404 Not Found", b"not in the manual".to_vec(), "text/plain", String::new()),
    };
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\n{part}Connection: close\r\n\r\n", body.len())?;
    // (a HEAD asks for the headers alone)
    if line.starts_with("HEAD ") {
        return Ok(());
    }
    stream.write_all(&body)
}

/// A `Range: bytes=…` header's span of a file of `len` bytes, first and last byte: `a-b`, `a-`, `-n` (its
/// last n); none for one it cannot give (several spans, none inside the file): the whole file then.
fn span(r: &str, len: usize) -> Option<(usize, usize)> {
    let (a, b) = r.trim().split_once('-')?;
    let last = len.checked_sub(1)?;
    let (a, b) = match (a.trim().parse::<usize>().ok(), b.trim().parse::<usize>().ok()) {
        (Some(a), Some(b)) => (a, b.min(last)),
        (Some(a), None) if b.trim().is_empty() => (a, last),
        (None, Some(n)) if a.trim().is_empty() && n > 0 => (len.saturating_sub(n), last),
        _ => return None,
    };
    (a <= b).then_some((a, b))
}

/// The file a request's path names: inside `dir` (no `..`, no root), a folder's index.html.
fn file_of(dir: &Path, path: &str) -> Option<PathBuf> {
    let rel = Path::new(path.trim_start_matches('/'));
    if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    let f = dir.join(rel);
    let f = if f.is_dir() { f.join("index.html") } else { f };
    f.is_file().then_some(f)
}

/// A URL's path with its %XX bytes decoded.
fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) {
            (b'%', Some(v)) => (out.push(v), i += 3),
            (c, _) => (out.push(c), i += 1),
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn kind_of(f: &Path) -> &'static str {
    match f.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "xml" => "application/xml",
        "txt" | "mo" | "asc" => "text/plain; charset=utf-8",
        // (a video's subtitles: a browser takes a track of no other type)
        "vtt" => "text/vtt; charset=utf-8",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The manual's files by their paths, decoded; nothing outside it; a folder its index.html; the
    /// browser's request answered with the file and its type.
    #[test]
    fn serves_the_manual_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("fabelica-manual-serve-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("how to")).unwrap();
        std::fs::write(dir.join("index.html"), "<p>home</p>").unwrap();
        std::fs::write(dir.join("how to/a.css"), "p {}").unwrap();
        assert_eq!(decode("/how%20to/a.css"), "/how to/a.css");
        assert_eq!(file_of(&dir, "/how to/a.css"), Some(dir.join("how to/a.css")));
        assert_eq!(file_of(&dir, "/"), Some(dir.join("index.html")));
        assert_eq!((file_of(&dir, "/../etc/passwd"), file_of(&dir, "/how to/../index.html"), file_of(&dir, "//etc/passwd")), (None, None, None));
        let port = port(&dir).unwrap();
        let ask = |path: &str, more: &str| {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{more}Accept: */*\r\n\r\n").unwrap();
            let mut out = String::new();
            std::io::Read::read_to_string(&mut s, &mut out).unwrap();
            out
        };
        let get = |path: &str| ask(path, "");
        let css = get("/how%20to/a.css?v=1");
        assert!(css.starts_with("HTTP/1.1 200 OK\r\n") && css.contains("Content-Type: text/css") && css.ends_with("\r\n\r\np {}"), "{css}");
        // (a HEAD: its headers alone)
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "HEAD /how%20to/a.css HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let mut head = String::new();
        std::io::Read::read_to_string(&mut s, &mut head).unwrap();
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n") && head.contains("Content-Length: 4\r\n") && head.ends_with("\r\n\r\n"), "{head}");
        assert!(get("/../index.html").starts_with("HTTP/1.1 404"));
        // (a part of a file, as Safari asks for a video's: its bytes alone; one it cannot give, the whole)
        let part = ask("/how%20to/a.css", "Range: bytes=1-2\r\n");
        assert!(part.starts_with("HTTP/1.1 206 Partial Content\r\n") && part.contains("Content-Range: bytes 1-2/4\r\n") && part.ends_with("\r\n\r\n {"), "{part}");
        assert_eq!([span("0-1", 4), span("2-", 4), span("-3", 4), span("1-99", 4), span("4-5", 4), span("0-1,3-3", 4), span("0-", 0)], [Some((0, 1)), Some((2, 3)), Some((1, 3)), Some((1, 3)), None, None, None]);
        assert_eq!(kind_of(Path::new("videos/blocks.vtt")), "text/vtt; charset=utf-8");
        _ = std::fs::remove_dir_all(&dir);
    }
}
