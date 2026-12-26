//! A language model asked for invariants (`--mo-prove --induct --llm SPEC`, or FABELICA_LLM): a
//! command that reads the prompt on standard input and writes its answer to standard output (`claude
//! -p`, `codex exec -`, `kic`), or an OpenAI-compatible API: `openrouter:MODEL` (key OPENROUTER_API_KEY),
//! `kiconnect:MODEL` (key KICONNECT_API_KEY, its URL KICONNECT_BASE_URL or KI:connect.nrw's). What it
//! proposes z3 proves or drops: it can make a proof possible, never a wrong one.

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
    if let Some(model) = spec.strip_prefix("openrouter:") {
        return api("https://openrouter.ai/api/v1".into(), "OPENROUTER_API_KEY", model);
    }
    if let Some(model) = spec.strip_prefix("kiconnect:") {
        return api(std::env::var("KICONNECT_BASE_URL").unwrap_or_else(|_| "https://chat.kiconnect.nrw/api/v1".into()), "KICONNECT_API_KEY", model);
    }
    // (a command: the prompt on its standard input, its answer on its standard output)
    use std::io::Write;
    // (the user's login shell, zsh or bash: its profile's PATH after the caller's, where an app started
    // from the Finder has a short one without claude's or codex's folder, a terminal's (a venv) going
    // first; another shell, sh)
    let shell = std::env::var("SHELL").ok().filter(|s| s.ends_with("/zsh") || s.ends_with("/bash"));
    let mut cmd = crate::git::command(if cfg!(windows) { "cmd" } else { shell.as_deref().unwrap_or("sh") });
    // (cmd reads its line as typed: quotes not escaped the way a program's arguments are)
    #[cfg(windows)]
    std::os::windows::process::CommandExt::raw_arg(cmd.arg("/C"), spec);
    #[cfg(not(windows))]
    match shell {
        Some(_) => _ = cmd.env("FABELICA_CALLER_PATH", std::env::var_os("PATH").unwrap_or_default()).args(["-lc", &format!("PATH=\"$FABELICA_CALLER_PATH:$PATH\"; {spec}")]),
        None => _ = cmd.args(["-c", spec]),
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
