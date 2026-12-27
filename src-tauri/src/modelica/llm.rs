//! A language model asked for invariants (`--mo-prove --induct --llm SPEC`, or FABELICA_LLM): a
//! command that reads the prompt on standard input and writes its answer to standard output (`claude
//! -p`, `codex exec -`, `kic`), or an OpenAI-compatible API: `openrouter:MODEL` (key OPENROUTER_API_KEY),
//! `kiconnect:MODEL` (key KICONNECT_API_KEY, its URL KICONNECT_BASE_URL or KI:connect.nrw's). What it
//! proposes z3 proves or drops: it can make a proof possible, never a wrong one.

/// The address an API's spec sends to (KI:connect's from KICONNECT_BASE_URL where that is set); none: a
/// command.
pub fn api_base(spec: &str) -> Option<String> {
    match spec.split_once(':')?.0 {
        "openrouter" => Some("https://openrouter.ai/api/v1".into()),
        "kiconnect" => Some(std::env::var("KICONNECT_BASE_URL").unwrap_or_else(|_| "https://chat.kiconnect.nrw/api/v1".into())),
        _ => None,
    }
}

/// The model's answer to `prompt`.
pub fn ask(spec: &str, prompt: &str) -> Result<String, String> {
    let api = |base: String, key_var: &str, model: &str| -> Result<String, String> {
        let key = std::env::var(key_var).map_err(|_| format!("--llm {spec}: no {key_var} in the environment"))?;
        let body = serde_json::json!({ "model": model, "messages": [{ "role": "user", "content": prompt }] });
        let url = format!("{}/chat/completions", base.trim_end_matches('/'));
        tauri::async_runtime::block_on(async {
            let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(600)).build().map_err(|e| e.to_string())?;
            let res = client.post(&url).bearer_auth(key).json(&body).send().await.map_err(|e| format!("--llm {spec}: {e}"))?;
            let status = res.status();
            let v: serde_json::Value = res.json().await.map_err(|e| format!("--llm {spec}: {e}"))?;
            if !status.is_success() {
                return Err(format!("--llm {spec}: {status} {}", v["error"]["message"].as_str().unwrap_or("")));
            }
            v["choices"][0]["message"]["content"].as_str().map(String::from).ok_or_else(|| format!("--llm {spec}: no answer in its reply"))
        })
    };
    if let Some(base) = api_base(spec) {
        let (service, model) = spec.split_once(':').unwrap_or_default();
        return api(base, if service == "openrouter" { "OPENROUTER_API_KEY" } else { "KICONNECT_API_KEY" }, model);
    }
    // (a command: the prompt on its standard input, its answer on its standard output)
    use std::io::Write;
    let mut cmd = crate::git::command(if cfg!(windows) { "cmd" } else { "sh" });
    // (cmd reads its line as typed: quotes not escaped the way a program's arguments are)
    #[cfg(windows)]
    std::os::windows::process::CommandExt::raw_arg(cmd.arg("/C"), spec);
    #[cfg(not(windows))]
    {
        // (in the app, its proof's process told the login shell's PATH (FABELICA_PROFILE_PATH), what a
        // terminal has: it first, the app's own short one, the Finder's, after it, so claude's folder is
        // found and Homebrew's python3 goes before /usr/bin's; on the command line the caller's, a
        // terminal's or a script's own, as it is; an empty part would be the current folder: none)
        let caller = std::env::var("PATH").unwrap_or_default();
        let profile = std::env::var("FABELICA_PROFILE_PATH").unwrap_or_default();
        let parts = [profile.as_str(), caller.as_str()];
        let path: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
        cmd.args(["-c", spec]);
        if !path.is_empty() {
            cmd.env("PATH", path.join(":"));
        }
    }
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("--llm {spec}: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("--llm: no standard input")?;
    let text = prompt.to_string();
    let feed = std::thread::spawn(move || stdin.write_all(text.as_bytes()));
    let out = child.wait_with_output().map_err(|e| format!("--llm {spec}: {e}"))?;
    let _ = feed.join();
    if !out.status.success() {
        return Err(format!("--llm {spec}: {} {}", out.status, String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The user's login shell's PATH (zsh or bash), asked once: as a terminal's (interactive, its ~/.zshrc
/// read too, where installers put theirs), with no input and no output of its own, the PATH written to a
/// file, so what the profile prints, waits for or leaves running (an `exec zsh`, a banner, an agent)
/// touches no command of the model's; in a session of its own, without the caller's terminal (an
/// interactive shell would stop to take it); the file in a folder of this process's alone (not one
/// another user of /tmp could plant); none after 5 s (its group killed), or for another shell.
/// (asked by the app, handed to its proofs' processes as FABELICA_PROFILE_PATH; kept once found, asked
/// again after a shell too slow, its first start cold)
#[cfg(not(windows))]
pub fn profile_path() -> Option<String> {
    static PATH: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    if let Some(p) = PATH.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(p);
    }
    let found = (|| {
        let shell = std::env::var("SHELL").ok().filter(|s| s.ends_with("/zsh") || s.ends_with("/bash"))?;
        // (made here, failing where it is there already: no one else's)
        let dir = std::env::temp_dir().join(format!("fabelica-path-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
        std::fs::create_dir(&dir).ok()?;
        let _ = std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        let file = dir.join("path");
        let mut cmd = std::process::Command::new(shell);
        cmd.args(["-ilc", "printf %s \"$PATH\" > \"$FABELICA_PATH_FILE\""])
            .env("FABELICA_PATH_FILE", &file)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        // SAFETY: setsid only, between fork and exec
        unsafe {
            std::os::unix::process::CommandExt::pre_exec(&mut cmd, || {
                libc::setsid();
                Ok(())
            });
        }
        let Ok(mut child) = cmd.spawn() else {
            let _ = std::fs::remove_dir_all(&dir);
            return None;
        };
        let t = std::time::Instant::now();
        while !matches!(child.try_wait(), Ok(Some(_))) {
            if t.elapsed() > std::time::Duration::from_secs(5) {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
                let _ = child.wait();
                let _ = std::fs::remove_dir_all(&dir);
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let path = std::fs::read_to_string(&file).ok();
        let _ = std::fs::remove_dir_all(&dir);
        path.filter(|p| !p.is_empty())
    })();
    if let Some(p) = &found {
        *PATH.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.clone());
    }
    found
}

#[cfg(all(test, not(windows)))]
mod tests {
    /// The login shell's PATH read from its file, where the shell is zsh or bash (the folders a terminal
    /// has, `/bin` among them); none for another.
    #[test]
    fn the_login_shell_s_path_is_read() {
        let shell = std::env::var("SHELL").unwrap_or_default();
        let p = super::profile_path();
        if shell.ends_with("/zsh") || shell.ends_with("/bash") {
            assert!(p.as_deref().is_some_and(|p| p.split(":").any(|d| d == "/bin" || d == "/usr/bin")), "{p:?}");
        } else {
            assert!(p.is_none(), "{p:?}");
        }
    }
}

#[cfg(windows)]
pub fn profile_path() -> Option<String> {
    None
}
