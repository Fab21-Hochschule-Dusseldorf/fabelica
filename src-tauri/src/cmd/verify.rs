//! Commands: requirements: tests, proofs (in a child process), the language model they may ask.

use crate::modelica;
use crate::schematic::Item;
use std::sync::Mutex;
use crate::cmd::{blocking, lib_dirs};
use crate::files::write_atomic;

/// The cases of test file `file` (the Tests tab, fabelica#29), the window's diagram `items` as it
/// is for the case whose model is its file `path`, each check's curve with it.
#[tauri::command]
pub(crate) async fn mo_test(file: String, items: Vec<Item>, path: Option<String>, libraries: Option<Vec<String>>) -> Result<serde_json::Value, String> {
    blocking(move || {
        let text = modelica::write(&items)?;
        let open = path.as_deref().map(|p| (std::path::Path::new(p), text.as_str()));
        modelica::run_tests(std::path::Path::new(&file), &lib_dirs(libraries), open, true)
    })
    .await?
}

/// What a `fabelica --mo-prove-child` process proves: the window's diagram as it is, where, as asked.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct ProveRequest {
    pub(crate) items: Vec<Item>,
    pub(crate) dir: Option<String>,
    pub(crate) libs: Vec<std::path::PathBuf>,
    pub(crate) msl: std::path::PathBuf,
    pub(crate) ask: modelica::ProveAsk,
}

/// The language model a proof may ask for invariants (the Language Model dialog): its spec as `--llm` takes
/// it, kept in the app's data folder; its API key this session's alone (typed in the dialog, never in a
/// file), else the environment's.
/// (with the variable it was typed for: handed on only to that service, another window's spec file
/// notwithstanding; forgotten when the dialog sets another)
pub(crate) static LLM_KEY: Mutex<Option<(&'static str, String)>> = Mutex::new(None);

/// The command the user confirmed in the core's question this session: a command another way wrote
/// into the spec file is asked again before it runs.
pub(crate) static LLM_CONFIRMED: Mutex<Option<String>> = Mutex::new(None);

/// The core's question about running command `s` (true: confirmed).
pub(crate) fn confirm_command(app: &tauri::AppHandle, s: &str) -> bool {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
    let ok = app
        .dialog()
        .message(format!("Run this command for invariants, with the diagram's text on its standard input?\n\n{s}"))
        .title("Language model")
        .buttons(MessageDialogButtons::OkCancelCustom("Run it".into(), "Cancel".into()))
        .blocking_show();
    if ok {
        *LLM_CONFIRMED.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.to_string());
    }
    ok
}

pub(crate) fn llm_file() -> std::path::PathBuf {
    modelica::app_data().join("language-model.txt")
}

/// The spec set, as the dialog sets one only (`spec_ok`): a file written past it not taken.
pub(crate) fn llm_spec() -> Option<String> {
    std::fs::read_to_string(llm_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && spec_ok(s))
}

/// A spec of printable ASCII, one line, not long: a line below the first, a right-to-left mark, a
/// character of no width could hide what the question shows.
pub(crate) fn spec_ok(s: &str) -> bool {
    s.len() <= 400 && s.chars().all(|c| (' '..='~').contains(&c))
}

/// The key variable an API spec reads (none: a command's).
pub(crate) fn llm_key_var(spec: &str) -> Option<&'static str> {
    if spec.starts_with("openrouter:") {
        Some("OPENROUTER_API_KEY")
    } else if spec.starts_with("kiconnect:") {
        Some("KICONNECT_API_KEY")
    } else {
        None
    }
}

/// The language model set: its spec (none: off), whether a key is known for it (typed this session, or
/// the environment's).
#[tauri::command]
pub(crate) fn llm_state() -> serde_json::Value {
    let spec = llm_spec();
    let var = spec.as_deref().and_then(llm_key_var);
    let typed = LLM_KEY.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(v, _)| Some(*v) == var);
    serde_json::json!({ "spec": spec, "key": var.map(|v| if typed { "typed" } else if std::env::var(v).is_ok() { "environment" } else { "none" }) })
}

/// The language model set (none: off), with its API key for this session (none: the one typed for that
/// service before, if one). Another one, or a key, set only once the user confirms it in a dialog of the
/// core's own (a command runs in a shell, an API gets the diagram's text): a page's script could not set
/// one past it.
#[tauri::command]
pub(crate) async fn llm_set(app: tauri::AppHandle, spec: Option<String>, key: Option<String>) -> Result<(), String> {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
    let spec = spec.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if spec.as_deref().is_some_and(|s| !spec_ok(s)) {
        return Err("a command or model name of one line, at most 400 characters, printable ASCII only".into());
    }
    let was = llm_spec();
    let key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
    // (another one, or a key typed: asked, the core's question, what is run or where the diagram goes;
    // the one set already, without a key, not asked again)
    let confirmed = LLM_CONFIRMED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(s) = spec.as_deref().filter(|s| was.as_deref() != Some(*s) || key.is_some() || (llm_key_var(s).is_none() && confirmed.as_deref() != Some(*s))) {
        let ok = match s.split_once(':').filter(|_| llm_key_var(s).is_some()) {
            // (the address it goes to named: KI:connect's may be another server's, KICONNECT_BASE_URL)
            Some((_, model)) => {
                let ask = format!("Send the diagram's text, its requirements and the proof's states to {} (model {model}) when a proof asks it for invariants{}?", modelica::llm_api_base(s).unwrap_or_default(), if key.is_some() { ", with the key typed" } else { "" });
                app.dialog().message(ask).title("Language model").buttons(MessageDialogButtons::OkCancelCustom("Send".into(), "Cancel".into())).blocking_show()
            }
            None => confirm_command(&app, s),
        };
        if !ok {
            return Err("not set: not confirmed".into());
        }
    }
    let f = llm_file();
    match &spec {
        Some(s) => std::fs::create_dir_all(modelica::app_data()).and_then(|()| std::fs::write(&f, s)),
        None => std::fs::remove_file(&f).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
    .map_err(|e| format!("{}: {e}", f.display()))?;
    // (a key for the service set, kept with its variable; none given, the one typed before kept)
    let mut k = LLM_KEY.lock().unwrap_or_else(|e| e.into_inner());
    // (another service, a command, none: the one typed forgotten, not used again unseen on a return)
    match (key, spec.as_deref().and_then(llm_key_var)) {
        (Some(key), Some(var)) => *k = Some((var, key)),
        (_, var) => {
            if k.as_ref().is_some_and(|(v, _)| Some(*v) != var) {
                *k = None;
            }
        }
    }
    Ok(())
}

/// Each window's latest turn asked (its page's count: a proof's, a Cancel's): a proof goes on while no
/// later one is asked, whichever of the two calls comes first.
pub(crate) static PROVES: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

/// Window `label`'s turn `turn` asked: a proof of an earlier one ends.
pub(crate) fn prove_turn(label: &str, turn: u64) {
    let mut p = PROVES.lock().unwrap_or_else(|e| e.into_inner());
    let k = p.iter().position(|x| x.0 == label).unwrap_or_else(|| (p.push((label.to_string(), 0)), p.len() - 1).1);
    p[k].1 = p[k].1.max(turn);
}

pub(crate) fn prove_latest(label: &str) -> u64 {
    PROVES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == label).map_or(0, |x| x.1)
}

/// The window's diagram `items` as it is, its requirements proven (the Requirements tab) by a
/// `fabelica --mo-prove-child` process of its own: killed when the window asks another proof or
/// cancels it (`mo_prove_stop`); its steps told to the window as `prove:progress` as it takes them.
/// ponytail: a cvc5 it started goes on to its own time limit (at most 120 s) once it is killed
#[tauri::command]
pub(crate) async fn mo_prove(window: tauri::Window, items: Vec<Item>, dir: Option<String>, libraries: Option<Vec<String>>, mut ask: modelica::ProveAsk, turn: u64, llm: Option<String>) -> Result<serde_json::Value, String> {
    use std::io::{BufRead, Read, Write};
    // (no language model from the page: its command runs in a shell, its API gets the diagram; the one the
    // Language Model dialog set, where the page asks for it, by induction only)
    // (`llm`: the one the tab shows; another set since, by another window, not asked)
    ask.llm = match llm.filter(|_| ask.induct) {
        Some(shown) if llm_spec().as_deref() == Some(shown.as_str()) => {
            // (a command run only once confirmed in this session's question: whatever wrote the file)
            if llm_key_var(&shown).is_none() && LLM_CONFIRMED.lock().unwrap_or_else(|e| e.into_inner()).as_deref() != Some(shown.as_str()) {
                let app = tauri::Manager::app_handle(&window).clone();
                let s = shown.clone();
                if !blocking(move || confirm_command(&app, &s)).await? {
                    return Err("the language model's command was not confirmed: not run".into());
                }
            }
            Some(shown)
        }
        Some(_) => return Err("the language model was changed since, in another window: look at the tab's again".into()),
        None => None,
    };
    let key = ask.llm.as_deref().and_then(llm_key_var).and_then(|v| LLM_KEY.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|(kv, _)| *kv == v));
    let label = window.label().to_string();
    prove_turn(&label, turn);
    let me = turn;
    blocking(move || {
        let req = ProveRequest { items, dir, libs: lib_dirs(libraries), msl: modelica::msl_dir().to_path_buf(), ask };
        let mut command = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        // (the key typed this session, to this process alone)
        if let Some((var, k)) = &key {
            command.env(var, k);
        }
        // (a command's PATH from the login shell, asked once by the app: not by each proof's process,
        // whose Cancel would leave that shell running)
        // (none found, empty: the process asks no shell of its own)
        if req.ask.llm.as_deref().is_some_and(|s| llm_key_var(s).is_none()) {
            command.env("FABELICA_PROFILE_PATH", modelica::llm_profile_path().unwrap_or_default());
        }
        // (a process group of its own: a cancel kills a language model's command it started too)
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command
            .arg("--mo-prove-child")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut stdout = child.stdout.take().ok_or("no stdout")?;
        let out = std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = stdout.read_to_end(&mut b);
            b
        });
        // (its steps to the window; anything else it says kept, its last line the error of one that failed)
        let stderr = child.stderr.take().ok_or("no stderr")?;
        let w = window.clone();
        let said = std::thread::spawn(move || {
            let mut last = String::new();
            for l in std::io::BufReader::new(stderr).lines().map_while(Result::ok) {
                match l.strip_prefix("progress: ") {
                    Some(p) => _ = tauri::Emitter::emit_to(&w, w.label(), "prove:progress", p),
                    None if !l.trim().is_empty() => last = l,
                    None => {}
                }
            }
            last
        });
        // (its request one line; its standard input kept open while it runs: closed, the app gone, it ends)
        let mut stdin = child.stdin.take();
        let written = stdin.as_mut().ok_or("no stdin").and_then(|i| i.write_all(&[serde_json::to_vec(&req).unwrap_or_default(), b"\n".to_vec()].concat()).map_err(|_| "the proof's process took no request"));
        let status = loop {
            if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
                break s;
            }
            if prove_latest(&label) > me || written.is_err() {
                kill_tree(&mut child);
                let _ = child.wait();
                return Err(written.err().unwrap_or("cancelled").to_string());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        drop(stdin);
        let (out, last) = (out.join().unwrap_or_default(), said.join().unwrap_or_default());
        if prove_latest(&label) > me {
            return Err("cancelled".into());
        }
        if !status.success() {
            return Err(if last.is_empty() { "the proof's process ended without a result".into() } else { last });
        }
        serde_json::from_slice::<Result<serde_json::Value, String>>(&out).map_err(|e| format!("the proof's process: {e}"))?
    })
    .await?
}

/// A proof's process killed with what it started (a language model's command): its process group, on
/// Windows its tree.
pub(crate) fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    let _ = crate::git::command("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).output();
    let _ = child.kill();
}

/// The window's proofs before turn `turn` cancelled (their processes killed).
#[tauri::command]
pub(crate) fn mo_prove_stop(window: tauri::Window, turn: u64) {
    prove_turn(window.label(), turn);
}

/// Run `run`'s requirements' verdicts, once it has ended (the Requirements tab); none: a model
/// without requirement blocks, or a run not ended.
#[tauri::command]
pub(crate) fn mo_requirements(run: u64) -> Option<Vec<modelica::Verdict>> {
    modelica::requirement_verdicts(run)
}

/// `case` added to test file `file` (a counterexample, the Requirements tab): the file made where
/// there is none; its other cases and settings as they are.
#[tauri::command]
pub(crate) async fn tests_add(file: String, case: serde_json::Value) -> Result<(), String> {
    // (a test file: no other file the page could have this write, the language model's spec)
    if !file.to_lowercase().ends_with(".json") {
        return Err(format!("{file}: not a test file (.json)"));
    }
    blocking(move || {
        let p = std::path::Path::new(&file);
        let mut spec: serde_json::Value = match std::fs::read_to_string(p) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{file}: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({ "tests": [] }),
            Err(e) => return Err(format!("{file}: {e}")),
        };
        spec.get_mut("tests").and_then(|t| t.as_array_mut()).ok_or_else(|| format!("{file}: no \"tests\", the list of its cases"))?.push(case);
        write_atomic(p, &serde_json::to_vec_pretty(&spec).map_err(|e| e.to_string())?).map_err(|e| format!("{file}: {e}"))
    })
    .await?
}
