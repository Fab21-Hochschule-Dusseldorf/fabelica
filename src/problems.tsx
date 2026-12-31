// A Modelica document's problems, kept as an editor's language server keeps them: rumoca's model
// check, run in the background a moment after each edit (in the diagram and in the text alike);
// fabelica's own look at the diagram (media, open fluid ports); a run's errors and warnings. The
// Problems tab lists them and goes to each, the status bar counts them, the diagram marks their
// parts, the Text view underlines them; the Log says what the last check found.
import { useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, CircleX, ListChecks, LoaderCircle } from "lucide-react";
import { dirOf, fileName, isModelicaDoc, setView, useS, type State } from "./store";
import { useProofMarks } from "./RequirementsPanel";
import { cn } from "@/lib/utils";

export type Severity = "error" | "warning";
export type Problem = {
  /** where in the checked text (UTF-16 positions); none: in no place of it */
  from: number | null;
  to: number | null;
  message: string;
  severity: Severity;
  /** rumoca's code (ED020, WD001 …) */
  code: string | null;
  /** what rumoca adds: where else, what helps */
  notes: string[];
  /** the diagram's part it is at */
  inst: string | null;
  /** who found it: rumoca's check, fabelica's look at the diagram, a run, a proof (the Requirements tab) */
  source: "check" | "lint" | "run" | "proof";
};

/** What the checks say of the text on show: the full one's (rumoca compiles the model as a run
 *  would: its size, its balance, its warnings; `all`: also rumoca's warnings about the libraries'
 *  insides, which the Log says, not the Problems), or the quick one's (`quick`: rumoca's editor
 *  diagnostics, names and types, of a text newer than the full one's). `busy`: a full one under way. */
export type Check = { k: "idle" | "ok" | "bad"; busy?: boolean; quick?: boolean; text?: string; summary?: string; at?: number; ms?: number; all?: Problem[]; fullText?: string };

/** Checked by itself as the document changes (a scene checks when it asks). */
export const checking = { auto: true };

const of = (message: string, source: Problem["source"], severity: Severity = "error"): Problem => ({ from: null, to: null, message, severity, code: null, notes: [], inst: null, source });

// ------------------------------------------------------------------------------- finding them

/** A backend call given up after `ms` (rumoca hangs on some models): its late answer not taken. */
function within<T>(ms: number, p: Promise<T>, what: string) {
  let timer = 0;
  return Promise.race([p, new Promise<never>((_, no) => (timer = window.setTimeout(() => no(what), ms)))]).finally(() => window.clearTimeout(timer));
}

/** One at a time: called while it runs, it runs once more after. */
function oneAtATime(f: () => Promise<void>) {
  let busy = false, again = false;
  const run = async (): Promise<void> => {
    if (busy) return void (again = true);
    busy = true;
    try { await f(); } finally {
      busy = false;
      if (again) (again = false), void run();
    }
  };
  return run;
}

// (each edit of the document counted: a check's result is shown if no newer one is; of one edit's
// two, the full one's)
let edits = 0, shown = -1, shownFull = false, forced = false, quickTimer = 0, fullTimer = 0, lintTimer = 0;
function show(seq: number, full: boolean) {
  // (of a text edited since: its places are not the text's any more, and a newer check is due)
  if (seq < edits || seq < shown || (seq === shown && shownFull && !full)) return false;
  return (shown = seq), (shownFull = full), true;
}

/** The text a check checks: the Text view's, else the diagram's as text. */
const textOf = (s: State) => (s.view === "text" ? Promise.resolve(s.text ?? "") : invoke<string>("mo_text", { items: s.items }).catch(() => null));

/** The full check: rumoca compiles the model as a run would (some seconds). */
const full = oneAtATime(async () => {
  const s = useS.getState(), seq = edits;
  // (not now, in the Icon view or without the text: a forced check stays forced for later)
  if (!isModelicaDoc(s.path) || s.view === "icon") return;
  const text = await textOf(s), c = useS.getState().check;
  if (text == null) return;
  const force = forced;
  forced = false;
  if (!force && text === c.text && !c.quick) return;
  const path = s.path, t0 = performance.now();
  useS.setState((now) => ({ check: { ...now.check, busy: true } }));
  try {
    type Checked = { summary: string; problems: Omit<Problem, "source">[] };
    // (longer than the backend waits for a session another check holds, three minutes)
    const r = await within(200_000, invoke<Checked>("mo_check_model", { text, dir: dirOf(path), libraries: s.libraries }), "The check did not end in over three minutes: rumoca may hang on this model. Run it to see more.").then(
      (ok) => ({ ok, problems: ok.problems }),
      (e: Omit<Problem, "source">[] | string) => ({ ok: null, problems: typeof e === "string" ? [of(e, "check")] : e }),
    );
    // (another document since, or a newer result: not shown)
    if (useS.getState().path !== path || !show(seq, true)) return;
    // (each once; a warning of no place in this text, about a library's insides: the Log's)
    const seen = new Set<string>();
    const all = r.problems.map((p) => ({ ...p, source: "check" as const })).filter((p) => !seen.has(`${p.from} ${p.message}`) && !!seen.add(`${p.from} ${p.message}`));
    useS.setState((now) => ({
      check: { k: r.ok ? "ok" : "bad", text, summary: r.ok?.summary, at: Date.now(), ms: performance.now() - t0, all, fullText: text },
      problems: { ...now.problems, check: all.filter((p) => p.severity === "error" || p.from != null) },
    }));
  } finally {
    useS.setState((now) => ({ check: { ...now.check, busy: false } }));
  }
});

/** The quick check, right after an edit: rumoca's editor diagnostics (about a second), names
 *  that resolve nowhere, types that do not fit, where they are. */
const quick = oneAtATime(async () => {
  const s = useS.getState(), seq = edits;
  if (!isModelicaDoc(s.path) || s.view === "icon") return;
  const text = await textOf(s);
  // (the text the full check checked, back from the Text or Icon view: its result stands)
  if (text == null || (text === useS.getState().check.text && !useS.getState().check.quick)) return;
  const path = s.path;
  const found = await within(200_000, invoke<Omit<Problem, "source">[]>("mo_quick_check", { text, dir: dirOf(path), libraries: s.libraries }), "").catch(() => null);
  if (!found || useS.getState().path !== path || !show(seq, false)) return;
  useS.setState((now) => ({
    check: { ...now.check, k: found.some((p) => p.severity === "error") ? "bad" : "ok", quick: true, text },
    problems: { ...now.problems, check: found.map((p) => ({ ...p, source: "check" as const })) },
  }));
});

/** The checks a moment from now: the quick one (none: `quickMs` < 0), then the full one. */
function soon(quickMs = 300, fullMs = 1500) {
  window.clearTimeout(quickTimer);
  window.clearTimeout(fullTimer);
  if (quickMs >= 0) quickTimer = window.setTimeout(() => void quick(), quickMs);
  fullTimer = window.setTimeout(() => void full(), fullMs);
}

/** The document's model checked fully, now (`force`: even if its text is the one checked last). */
export async function check(force = false) {
  forced ||= force;
  await full();
}

/** fabelica's own look at the diagram's parts (media of a net, a mixture needed, open fluid ports);
 *  of two under way, the later's result. */
let lints = 0;
function lintSoon() {
  window.clearTimeout(lintTimer);
  lintTimer = window.setTimeout(() => {
    const s = useS.getState();
    if (!isModelicaDoc(s.path) || s.view !== "diagram") return;
    const path = s.path, n = ++lints;
    void invoke<{ inst: string; error: boolean; message: string }[]>("mo_lint", { items: s.items, dir: dirOf(path), file: s.unwritten === path ? null : fileName(path), libraries: s.libraries })
      .then((f) => n === lints && useS.getState().path === path && useS.setState((now) => ({ problems: { ...now.problems, lint: f.map((x) => ({ ...of(x.message, "lint", x.error ? "error" : "warning"), inst: x.inst })) } })))
      .catch(() => {});
  }, 500);
}

// (the loop plan's standard or hand values written: its findings looked at again)
for (const e of ["fabelica:standard", "fabelica:plan"]) window.addEventListener(e, () => lintSoon());

/** Checked again as the document changes: its parts (the diagram), its text, its libraries. */
useS.subscribe((s, was) => {
  if (s.path !== was.path) (edits++, shown = -1, shownFull = false);
  if (!isModelicaDoc(s.path)) return;
  // (fabelica's own look: quick, also in a scene)
  if (s.path !== was.path || s.libraries !== was.libraries || (s.view === "diagram" && (s.items !== was.items || was.view !== "diagram"))) lintSoon();
  // (the Text view edited: the diagram's findings are of the parts as they were, looked at again back in the diagram)
  // (one under way too: its answer not taken)
  else if (s.view === "text" && was.view === "text" && s.text !== was.text) (lints++, s.problems.lint.length && useS.setState({ problems: { ...s.problems, lint: [] } }));
  if (!checking.auto) return;
  // (other libraries: the same text checked anew, its classes found elsewhere now)
  // (another folder too, by a Save As: its classes found elsewhere)
  if (s.path !== was.path || s.libraries !== was.libraries) return (forced = true), edits++, soon(-1, 300);
  if (s.view === "diagram" && (s.items !== was.items || was.view !== "diagram")) edits++, soon();
  // (the text as the full check checked it, the diagram's shown as text: nothing new to check)
  if (s.view === "text" && s.text !== was.text && !(s.text === s.check.text && !s.check.quick)) edits++, soon();
});

/** A run's errors and violated requirements, from its log, at the parts they name (its warnings,
 *  rumoca's about the libraries' insides: the Log's). */
function fromRun(s: Pick<State, "sim" | "items" | "path">): Problem[] {
  if (!isModelicaDoc(s.path)) return [];
  // (a run that goes on, or one there is: its error lines are its coupling's, say, not the model's)
  const going = s.sim?.run?.aborted === false;
  const names = s.items.flatMap((it) => (it.t === "sym" && it.attrs.InstName ? [it.attrs.InstName] : []));
  const named = (l: string) => names.filter((n) => new RegExp(`(^|[^\\w.])${n.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(\\.|\\b)`).test(l));
  // (one for each part it names, each marked; none: of no part)
  return (s.sim?.log ?? []).flatMap((l) => {
    // (its violated requirements, as they come: each at its block, or at the part it stands in, not at a
    // part its words name)
    const r = /^requirement violated: (\S+) at /.exec(l);
    if (r) return [{ ...of(l, "run"), inst: names.find((n) => r[1] === n || r[1].startsWith(`${n}.`) || r[1].startsWith(`${n}[`)) ?? null }];
    const e = going ? null : /^error:\s*(.*)$/is.exec(l);
    if (!e) return [];
    const at = named(e[1]);
    return at.length ? at.map((inst) => ({ ...of(e[1], "run"), inst })) : [of(e[1], "run")];
  });
}

/** Every problem of the document: the check's, fabelica's, the run's, the proof's violations (of the
 *  diagram as it is); errors first. */
export function useProblems() {
  const problems = useS((s) => s.problems), sim = useS((s) => s.sim), items = useS((s) => (s.view === "icon" && s.icon ? s.icon.stash.items : s.items)), path = useS((s) => s.path);
  const proof = useProofMarks();
  return useMemo(() => {
    const proven = [...proof].flatMap(([inst, m]) => (m.stale ? [] : m.reqs.filter((r) => r.verdict === "violated").map((r) => ({ ...of(`requirement ${r.inst} violated at ${r.at ?? "?"} s, proven by a counterexample: ${r.detail ?? ""}`, "proof"), inst }))));
    const all = [...problems.check, ...problems.lint, ...fromRun({ sim, items, path }), ...proven];
    return [...all.filter((p) => p.severity === "error"), ...all.filter((p) => p.severity !== "error")];
  }, [problems, sim, items, path, proof]);
}

// ------------------------------------------------------------------------------- going to them

/** Where a problem is: its part, selected in the diagram and brought into view; its place in the
 *  text, shown there (the Text view opened for one of no part). */
export async function goTo(p: Problem) {
  // (the Icon view's items are its graphics: the parts are the diagram's)
  if (useS.getState().view === "icon") await setView("diagram");
  const s = useS.getState();
  // (by its name in the items: leaving the Text view may parse them anew, other indices then)
  const find = () => (p.inst ? useS.getState().items.findIndex((it) => it.t === "sym" && it.attrs.InstName === p.inst) : -1);
  let k = find();
  if (p.from != null && (s.view === "text" || k < 0)) {
    if (s.view !== "text") await setView("text");
    return useS.setState((now) => ({ reveal: { from: p.from!, to: p.to ?? p.from!, n: (now.reveal?.n ?? 0) + 1 } }));
  }
  if (k < 0) return;
  if (s.view !== "diagram") (await setView("diagram"), (k = find()));
  if (k < 0) return;
  useS.setState({ sel: [k] });
  window.dispatchEvent(new CustomEvent("nomospice:show", { detail: [k] }));
}

/** Line and column of a position of a text (1-based). */
function lineCol(text: string | undefined, at: number) {
  if (text == null) return null;
  const before = text.slice(0, at), line = before.split("\n").length;
  return [line, at - before.lastIndexOf("\n")] as const;
}

/** Where a problem is, in words: its part, its line and column. */
export function placeOf(p: Problem, text = useS.getState().check.text) {
  const lc = p.from != null && p.source === "check" ? lineCol(text, p.from) : null;
  return [p.inst, lc && `Ln ${lc[0]}, Col ${lc[1]}`].filter(Boolean).join(" · ");
}

const WHO: Record<Problem["source"], string> = { check: "rumoca", lint: "fabelica", run: "run", proof: "proof" };

/** How many of the check's warnings only the Log says. */
const inLog = (c: Check) => (c.all ?? []).filter((p) => p.severity !== "error" && p.from == null).length;

// ------------------------------------------------------------------------------- the panel

/** The Problems tab: each problem, its source and code, where it is; a click goes there. */
export function ProblemsPanel() {
  const all = useProblems(), chk = useS((s) => s.check);
  if (!all.length)
    return (
      <div className="flex items-center gap-2 font-sans text-text-tertiary">
        {chk.quick && chk.k === "ok" ? <><LoaderCircle className={cn("h-3.5 w-3.5", chk.busy && "animate-spin")} /> No errors so far · the full check follows</>
          : chk.busy ? <><LoaderCircle className="h-3.5 w-3.5 animate-spin" /> Checking the model …</>
          : chk.k === "ok" ? <><ListChecks className="h-3.5 w-3.5 text-status-success" /> No problems · {chk.summary}{inLog(chk) > 0 && ` · rumoca's notes on the libraries' insides: ${inLog(chk)} in the Log`}</>
          : "No problems found."}
      </div>
    );
  return (
    <ul role="list" aria-label="Problems" className="font-sans">
      {all.map((p, i) => (
        <li key={i}>
          <button type="button" onClick={() => void goTo(p)} title="Go to it"
            className="flex w-full items-start gap-2 rounded-control px-1.5 py-0.5 text-left hover:bg-surface-hover">
            {p.severity === "error" ? <CircleX className="mt-px h-3.5 w-3.5 shrink-0 text-status-danger" /> : <AlertTriangle className="mt-px h-3.5 w-3.5 shrink-0 text-status-warning" />}
            <span className="min-w-0 flex-1">
              <span className="whitespace-pre-wrap text-text">{p.message}</span>
              <span className="ml-2 font-mono text-2xs text-text-tertiary">{WHO[p.source]}{p.code && `(${p.code})`}</span>
              {placeOf(p) && <span className="ml-2 font-mono text-2xs text-text-tertiary">[{placeOf(p)}]</span>}
              {p.notes.map((n, j) => <span key={j} className="block whitespace-pre-wrap text-xs text-text-secondary">{n}</span>)}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

/** The status bar's count of problems (a Modelica document's): a click shows them. */
export function ProblemCount({ className }: { className?: string }) {
  const all = useProblems(), chk = useS((s) => s.check), path = useS((s) => s.path);
  if (!isModelicaDoc(path)) return null;
  const errors = all.filter((p) => p.severity === "error").length, warnings = all.length - errors;
  return (
    <button type="button" aria-label="Problems" onClick={() => useS.setState({ panel: "problems" })}
      title={chk.busy ? "Checking the model …" : chk.quick ? "Quick check (names and types); the full check follows" : chk.summary ? `Checked: ${chk.summary}` : "Problems"}
      className={cn("flex items-center gap-1.5 px-2 hover:bg-surface-hover", className)}>
      {chk.busy ? <LoaderCircle className="h-3 w-3 animate-spin" /> : <CircleX className={cn("h-3 w-3", errors && "text-status-danger")} />}
      <span>{errors}</span>
      <AlertTriangle className={cn("h-3 w-3", warnings && "text-status-warning")} />
      <span>{warnings}</span>
    </button>
  );
}

/** What the last check said, for the Log: when, how long, the model's size or its problems. */
export function CheckLog() {
  const chk = useS((s) => s.check), problems = chk.all ?? [];
  if (!chk.at) return null;
  const when = new Date(chk.at).toLocaleTimeString();
  return (
    <div className="mb-1 border-b border-border pb-1">
      {/* (the full check's: its summary when it compiled, else its errors; a quick check since leaves it) */}
      <div className={chk.summary != null ? "text-text-secondary" : "text-status-danger"}>
        {when} check ({((chk.ms ?? 0) / 1000).toFixed(1)} s): {chk.summary ?? `${problems.filter((p) => p.severity === "error").length} error(s)`}
      </div>
      {problems.map((p, i) => (
        <div key={i} className={cn("whitespace-pre-wrap", p.severity === "error" ? "text-status-danger" : "text-status-warning")}>
          {p.severity}{p.code && `[${p.code}]`}{placeOf(p, chk.fullText) && ` (${placeOf(p, chk.fullText)})`}: {p.message}{p.notes.map((n) => `\n  ${n}`).join("")}
        </div>
      ))}
    </div>
  );
}
