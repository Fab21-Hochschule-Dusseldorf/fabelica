// The bottom panel's Requirements tab: each requirement block of the diagram, its verdict in the last
// run beside its proof's (fabelica --mo-prove): over the run as given, its inputs free over the run, or
// its inputs free for all time (by induction), or the run and then for all time (the run enclosed to its end, the time
// after it by induction from where the run is there: a plant come to rest); the inputs' setup kept in the folder's fabelica.json. A
// violation's counterexample shown in the plot, replayed in Real time or added to the test file; why
// one is not proven (z3's state beside what the runs reached); the invariants a step needs for one
// proven by induction. Its proof a process of its own (mo_prove): Cancel kills it. By induction it may
// ask the language model the Language Model dialog sets (below) for invariants.
import { useEffect, useMemo, useState } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { addTrace, applyView, dirOf, fileName, isModelicaDoc, moRunning, moStop, projectEntry, saveProject, setMoMode, setPlot, setTimeA, simulateWith, useS, type Given, type State } from "./store";
import { goTo } from "./problems";
import { setTask, Spinner } from "./activity";
import { useTests } from "./TestsPanel";
import { copyItems } from "./actions";
import { closeDialog, Field, Modal } from "./ui/dialog";
import type { Item, Shape } from "./types";
import { cn, MAC } from "@/lib/utils";

type Scope = "run" | "free" | "always" | "after";
type Mode = "given" | "free" | "range" | "const";
type InputSetup = { mode: Mode; lo?: number; hi?: number; rate?: number };
type Setup = { scope: Scope; inputs: Record<string, InputSetup> };
type Cex = { changes: { at: number; input: string; value: boolean | number }[]; at: number; why: string; run: { confirmed: boolean; verdict?: string; at?: number; error?: string }; case: Record<string, unknown>; past_stop_time: boolean; replay_stop?: number };
type Cti = { from: Record<string, number | boolean>; next: Record<string, number>; exact_step: string; unreached: { name: string; value: number; runs_min: number; runs_max: number }[] };
type ProofReq = { inst: string; text: string; kind?: string; verdict: "proven" | "violated" | "not proven" | "not supported" | "assumed"; at?: number | null; detail?: string; between_samples?: boolean; needs?: string[]; counterexample?: Cex; step_counterexample?: Cti; trivially?: string; unexercised?: string };
type Change = { at: number; input: string; value: boolean | number };
/** The requirements judged with every signal from the control's blocks into the plant held at 0. */
type DoNothing = { held: string[]; runs?: number; until?: number; rejected_by?: { inst: string; at: number; why: string; changes: Change[] }[]; unchecked?: string[] };
type Llm = { spec: string; rounds: number; proposed: { invariant: string; fate: string }[]; kept: { invariant: string; modelica: string | null }[]; error: string | null; lyapunov?: { V: string; Level: number | null; fate: string }[]; lyapunov_error?: string };
type Proof = { requirements: ProofReq[]; note?: string | null; llm?: Llm | null; library_invariants?: { inst: string; invariant: string; fate: string | null }[]; by?: "induction"; from: number; until?: number; closed?: { from: number; until: number } | null; step: number; invariants?: string[]; flow?: { enclosed?: boolean; exact?: boolean; at?: number; why?: string }; linear?: { horizon?: number; contraction?: number; bounds?: Record<string, [number, number]>; why?: string }; lyapunov?: { level?: number; boxes?: number; bounds?: Record<string, [number, number]>; why?: string } | null; stopped?: { at: number; why: string } | null; do_nothing?: DoNothing | null; vacuity_error?: string | null; seconds: number; proven: boolean };
/** The language model set (llm_state): its spec, none off; whether a key is known for an API's. */
type Lm = { spec: string | null; key: "typed" | "environment" | "none" | null };
type RunVerdict = { inst: string; text: string; verdict: "holds" | "violated" | "not tested" | "not met"; at?: number; detail?: string; trivially?: string };

const SCOPES: [Scope, string][] = [["run", "over the run as given"], ["free", "inputs free, over the run"], ["always", "inputs free, for all time"], ["after", "the run, then for all time"]];
/** A proof's time: over its run, for all time, or its run and then for all time. */
const spanOf = (p: Proof) => (p.closed ? `over ${num(p.closed.from)}–${num(p.closed.until)} s, then for all time` : p.by ? "for all time" : `over ${num(p.from)}–${num(p.until)} s`);
const KINDS = /(^|\.)Requirements\.(Always|InRange|Within|Settles|Invariant|Assumption|LyapunovFunction)$/;
/** What each kind of requirement reads, plotted with its counterexample. */
const READS: Record<string, string[]> = { Always: ["Condition"], InRange: ["U"], Within: ["Trigger", "Response"], Settles: ["U", "Reference"], Invariant: ["Condition"], Assumption: ["Condition"], LyapunovFunction: ["V"] };
const NO_SETUP: Setup = { scope: "run", inputs: {} };
/** The diagram's items, in the Icon view too (its graphics there the view's items).
 *  ponytail: the Text view's edits count once applied (leaving it, Prove): a proof stays current while one is typed */
const diagram = (s: State) => (s.view === "icon" && s.icon ? s.icon.stash.items : s.items);

/** The tab's state, kept while other tabs are shown: the setup, the proof under way (its step) or
 *  shown (the diagram it proved: another since, its verdicts greyed), the last run's verdicts (the
 *  diagram it ran, `ranOn`: another since, greyed too). */
export const useProve = create<{ doc: number; setup: Setup; busy: boolean; step: string; since: number; error: string; note: string; proof: Proof | null; proved: Item[] | null; open: string | null; run: { id: number; verdicts: RunVerdict[] } | null; ranOn: Item[] | null; lm: Lm | null; askLm: boolean }>(() => ({ doc: -1, setup: NO_SETUP, busy: false, step: "", since: 0, error: "", note: "", proof: null, proved: null, open: null, run: null, ranOn: null, lm: null, askLm: false }));
/** The language model set, read again; another than the tab's: its switch off again (ticked for the one shown). */
const loadLm = () => invoke<Lm>("llm_state").then((lm) => useProve.setState((p) => ({ lm, askLm: p.askLm && p.lm?.spec === lm.spec })), () => {});
/** The proofs asked: one asked since (or another document) takes the tab's, the earlier one's end not
 *  its. Their numbers rise across a reload of the page too (the core keeps the latest a window asked). */
let proofs = 0;
const nextTurn = () => (proofs = Math.max(proofs + 1, Date.now()));
useProve.subscribe((p) => setTask("prove", p.busy ? { label: "Prove", detail: p.step || "starting", panel: "requirements" } : null));

// (another document: its own setup, none of the other's verdicts, one under way cancelled; each run's
// verdicts once it has ended, this window's document's)
useS.subscribe((s, was) => {
  if (s.doc !== useProve.getState().doc) {
    const doc = s.doc;
    nextTurn();
    if (useProve.getState().busy) void invoke("mo_prove_stop", { turn: proofs });
    useProve.setState({ doc, setup: NO_SETUP, busy: false, step: "", proof: null, proved: null, run: null, ranOn: null, open: null, error: "", note: "", askLm: false });
    void projectEntry("prove").then((v) => useS.getState().doc === doc && useProve.getState().setup === NO_SETUP && useProve.setState({ setup: setupOf(v) ?? NO_SETUP }));
  }
  // (saved for the first time or under another name: its setup into that folder's fabelica.json, or the
  // folder's for it where the window has none)
  if (s.doc === was.doc && s.path !== was.path && isModelicaDoc(s.path) && s.path !== s.unwritten) {
    const setup = useProve.getState().setup, path = s.path;
    if (setup !== NO_SETUP) saveProject("prove", setup);
    else void projectEntry("prove").then((v) => useS.getState().path === path && useProve.getState().setup === NO_SETUP && useProve.setState({ setup: setupOf(v) ?? NO_SETUP }));
  }
  // (a run that starts: the last one's verdicts no longer this diagram's)
  if (s.mo && s.mo.id !== was.mo?.id) useProve.setState({ run: null, ranOn: diagram(s) });
  if (!isModelicaDoc(s.path) || !s.mo?.done || (was.mo?.done && was.mo.id === s.mo.id)) return;
  const id = s.mo.id, doc = s.doc;
  // (still this document's latest run when they come: a newer one's would be greyed under its name)
  void invoke<RunVerdict[] | null>("mo_requirements", { run: id }).then((v) => {
    if (useS.getState().doc === doc && useS.getState().mo?.id === id) useProve.setState({ run: v ? { id, verdicts: v } : null });
  });
});

/** A setup as fabelica.json has it, if it is one (written by hand: else none, the default). */
function setupOf(v: unknown): Setup | null {
  if (!v || typeof v !== "object") return null;
  const o = v as Record<string, unknown>;
  if (!SCOPES.some(([k]) => k === o.scope) || !o.inputs || typeof o.inputs !== "object") return null;
  const inputs: Record<string, InputSetup> = {};
  for (const [n, i] of Object.entries(o.inputs as Record<string, Partial<InputSetup>>)) {
    if (i && ["given", "free", "range", "const"].includes(i.mode as string)) inputs[n] = { mode: i.mode as Mode, lo: typeof i.lo === "number" ? i.lo : undefined, hi: typeof i.hi === "number" ? i.hi : undefined, rate: typeof i.rate === "number" ? i.rate : undefined };
  }
  return { scope: o.scope as Scope, inputs };
}

/** An input's mode as its kind has them (a hand-written fabelica.json, an input since of the other kind:
 *  a Boolean free or as given, a Real as given, free in or constant in a range). */
const modeOf = (i: InputSetup | undefined, boolean: boolean): Mode => (!i || i.mode === "given" ? "given" : boolean ? "free" : i.mode === "free" ? "given" : i.mode);

/** The diagram's own inputs (connectors at its boundary placed as parts), each whether a Boolean. */
function inputsOf(items: Item[]): [string, boolean][] {
  return items.flatMap((it) => (it.t === "sym" && it.attrs.InstName && /(^|\.)(Boolean|Real)Input$/.test(it.sym) ? [[it.attrs.InstName, /BooleanInput$/.test(it.sym)] as [string, boolean]] : []));
}

/** What the backend is asked (ProveAsk); Err: a range not given. */
function askOf(setup: Setup, inputs: [string, boolean][]) {
  const ask = { ranges: [] as [string, number, number][], constant: [] as [string, number, number][], free: [] as string[], rates: [] as [string, number][], induct: setup.scope === "always" || setup.scope === "after", close: setup.scope === "after" };
  if (setup.scope === "run") return ask;
  for (const [n, boolean] of inputs) {
    const i = setup.inputs[n], mode = modeOf(i, boolean);
    if (mode === "given") continue;
    if (boolean) {
      ask.free.push(n);
      continue;
    }
    if (!(Number.isFinite(i.lo) && Number.isFinite(i.hi) && i.lo! <= i.hi!)) throw new Error(`${n}: its range, from and to, the first not above the second`);
    (mode === "const" ? ask.constant : ask.ranges).push([n, i.lo!, i.hi!]);
    // (free in a range: at most a rate's change a second, where one is given)
    if (mode === "range" && i.rate !== undefined) {
      if (!(Number.isFinite(i.rate) && i.rate >= 0)) throw new Error(`${n}: its rate, a change a second of at least 0`);
      ask.rates.push([n, i.rate]);
    }
  }
  return ask;
}

export async function prove() {
  const st = useProve.getState();
  if (st.busy) return;
  const doc = useS.getState().doc, me = nextTurn(), mine = () => proofs === me && useS.getState().doc === doc;
  useProve.setState({ busy: true, step: "", since: Date.now(), error: "", note: "" });
  // (its steps as it tells them, listened for beside it: asked at once, a Cancel finds it under way)
  const listening = getCurrentWebviewWindow().listen<string>("prove:progress", ({ payload }) => mine() && useProve.setState({ step: payload }));
  try {
    // (the diagram as it is in the window, its Text view's edits taken first; a range not given said)
    if (useS.getState().view !== "diagram") await applyView();
    if (!mine()) return;
    const { path, libraries } = useS.getState(), items = diagram(useS.getState());
    const ask = askOf(st.setup, inputsOf(items));
    // (the language model asked where the tab says so, the one set when it is asked: by induction only)
    const proof = await invoke<Proof>("mo_prove", { items, dir: dirOf(path), libraries, ask, turn: me, llm: ask.induct && st.askLm ? st.lm?.spec ?? null : null });
    if (!mine()) return;
    // (the first not proven opened)
    useProve.setState({ proof, proved: items, open: proof.requirements.find((r) => r.verdict !== "proven")?.inst ?? null });
  } catch (e) {
    if (mine() && String(e) !== "cancelled") useProve.setState({ error: e instanceof Error ? e.message : String(e) });
    // (the language model changed in another window: the tab's shown again, its switch off)
    if (String(e).includes("language model was changed")) void loadLm();
  } finally {
    void listening.then((off) => off(), () => {});
    if (proofs === me) useProve.setState({ busy: false, step: "" });
  }
}

/** The proof under way cancelled: its process killed, the tab free at once. */
function cancel() {
  nextTurn();
  useProve.setState({ busy: false, step: "" });
  void invoke("mo_prove_stop", { turn: proofs });
}

/** A counterexample's run in this window, its inputs as it sets them: in the plot (the inputs it
 *  changes and what the requirement reads, the cursor at the violation), or in Real time. */
async function counterRun(r: ProofReq, realtime: boolean) {
  const c = r.counterexample!;
  if (moRunning(useS.getState())) await moStop();
  const before = useS.getState().mo?.id;
  setMoMode(realtime ? "realtime" : "simulate");
  const given: Given = {
    inputs: Object.entries((c.case.set ?? {}) as Record<string, string>),
    params: Object.entries((c.case.param ?? {}) as Record<string, number>),
    // (to the StopTime, a step past the violation where it comes later)
    stop: c.past_stop_time && typeof c.replay_stop === "number" ? c.replay_stop : null,
  };
  await simulateWith(given);
  const mo = useS.getState().mo;
  if (!mo || mo.id === before) return useProve.setState({ note: "", error: `${r.inst}'s counterexample: its run did not start (the Log says why)` });
  // (what to trace by the block's own class where the diagram has it: a LyapunovFunction's V, its kind an Invariant's)
  const sym = diagram(useS.getState()).find((it) => it.t === "sym" && it.attrs.InstName === r.inst);
  const cls = sym && sym.t === "sym" ? KINDS.exec(sym.sym)?.[2] : undefined;
  for (const n of [...new Set(c.changes.map((ch) => ch.input)), ...(READS[cls ?? r.kind ?? ""] ?? []).map((x) => `${r.inst}.${x}`)]) void addTrace(n, n, "");
  // (the violation where the simulator's run has it, the step's where it has none)
  const at = c.run.confirmed && c.run.at != null ? c.run.at : c.at;
  useProve.setState({ note: `${realtime ? "Real time replays" : "The plot shows"} ${r.inst}'s counterexample: its inputs as it sets them, the violation at ${num(at)} s${realtime ? "" : " under the cursor"}. The window is in ${realtime ? "Real time, its couplings off for this run" : "Simulate now"}.` });
  if (realtime) return;
  // (zoomed to its input changes and the violation; its end clears the cursor: set after it)
  const first = Math.min(at, ...c.changes.map((ch) => ch.at)), span = Math.max(at - first, 10 * (useProve.getState().proof?.step ?? 1));
  const place = () => (setPlot({ zoom: [Math.max(0, first - span / 4), at + span / 2] }), setTimeA(at));
  if (mo.done) return place();
  const off = useS.subscribe((s) => {
    if (s.mo?.id !== mo.id) off();
    else if (s.mo.done) (off(), place());
  });
}

/** A counterexample put into the test file of the diagram's folder (made where there is none): the
 *  Tests tab's, where that is one there, else its tests.json. */
async function addToTests(r: ProofReq) {
  const { path, unwritten } = useS.getState(), dir = dirOf(path);
  if (!dir || path === unwritten) return;
  const sep = dir.includes("\\") && !dir.includes("/") ? "\\" : "/";
  const chosen = useTests.getState().file, file = chosen && dirOf(chosen) === dir ? chosen : `${dir}${dir.endsWith(sep) ? "" : sep}tests.json`;
  try {
    await invoke("tests_add", { file, case: { ...r.counterexample!.case, model: fileName(path) } });
    useTests.setState({ result: null });
    useProve.setState({ note: `Added to ${fileName(file)} as "${r.counterexample!.case.name}"${!chosen || chosen === file ? ": the Tests tab runs it" : ` (the Tests tab has ${fileName(chosen)} open)`}, failing until the model keeps ${r.inst} under these inputs.`, error: "" });
  } catch (e) {
    useProve.setState({ error: String(e) });
  }
}

/** What the language model gave that the proof kept, to the clipboard: its invariants as Invariant blocks,
 *  its Lyapunov function as a LyapunovFunction block; pasted, a run watches each one, the next proof
 *  proves it with the rest. */
async function copyKept(llm: Llm) {
  const its = llm.kept.flatMap((k) => (k.modelica ? [k.modelica] : [])).map((c, i): Shape => ({ t: "sym", sym: "Fabelica.Automation.Requirements.Invariant", x: i * 400, y: 0, rot: "R0", attrs: { InstName: `invariant${i + 1}`, Modifiers: `Condition = ${c}`, MoScale: "2 2" } }));
  const v = llm.lyapunov?.find((l) => l.fate === "kept" && l.Level != null);
  if (v) its.push({ t: "sym", sym: "Fabelica.Automation.Requirements.LyapunovFunction", x: its.length * 400, y: 0, rot: "R0", attrs: { InstName: "lyapunov1", Modifiers: `V = ${v.V}, Level = ${v.Level}`, MoScale: "2 2" } });
  await copyItems(its);
  useProve.setState({ note: `${its.length === 1 ? "A block" : `${its.length} blocks`} copied: paste ${its.length === 1 ? "it" : "them"} into the diagram (${MAC ? "⌘V" : "Ctrl+V"}).` });
}

/** The Language Model dialog (the app menu on a Mac, File elsewhere): the one a proof by induction may ask for invariants (the
 *  Requirements tab asks it where it is told to), a command or an API's model; an API key for this
 *  session only, held by the core, never in a file. A command the core sets only once the user
 *  confirms it in a dialog of its own. */
export function LanguageModelDialog() {
  const [lm, setLm] = useState<Lm | null>(null);
  const [kind, setKind] = useState("off"), [text, setText] = useState(""), [key, setKey] = useState(""), [err, setErr] = useState("");
  // (saving: the core's question about a command open, OK (Return in this dialog) not asking a second one)
  const [saving, setSaving] = useState(false);
  useEffect(() => void invoke<Lm>("llm_state").then((v) => {
    const k = !v.spec ? "off" : /^(openrouter|kiconnect):/.test(v.spec) ? v.spec.split(":")[0] : "cmd";
    setLm(v); setKind(k); setText(k === "cmd" ? v.spec! : (v.spec ?? "").replace(/^\w+:/, ""));
  }, (e) => setErr(String(e))), []);
  const api = kind === "openrouter" || kind === "kiconnect", varName = kind === "openrouter" ? "OPENROUTER_API_KEY" : "KICONNECT_API_KEY";
  // (the key known for the service set, not for one chosen here since)
  const known = lm?.spec?.startsWith(`${kind}:`) ? lm.key : "none";
  const save = async () => {
    if (!lm || saving) return;
    if (kind !== "off" && !text.trim()) return setErr(kind === "cmd" ? "The command to run." : "The model's name.");
    setSaving(true);
    try {
      await invoke("llm_set", { spec: kind === "off" ? null : kind === "cmd" ? text.trim() : `${kind}:${text.trim()}`, key: api && key.trim() ? key.trim() : null });
      await loadLm();
      // (closed meanwhile, Escape while fabelica's question was open: another dialog since not closed)
      if (useS.getState().dialog?.k === "language-model") closeDialog();
    } catch (e) {
      setErr(String(e));
    } finally {
      setSaving(false);
    }
  };
  return (
    <Modal title="Language Model" onSubmit={() => void save()} wide>
      <p className="text-xs text-text-secondary">
        Where a proof by induction leaves a requirement not proven, it may ask a language model for invariants: the Requirements tab asks it where you tick it. Each invariant it gives is proven or dropped like fabelica's own guesses: it can make a proof possible, never a wrong one.
      </p>
      <Field label="Language model">
        <select aria-label="Language model" className="h-7 rounded-control border border-border-control bg-surface-panel px-1 text-xs text-text" value={kind} onChange={(e) => (setKind(e.target.value), setText(""), setKey(""), setErr(""))}>
          <option value="off">None</option>
          <option value="cmd">A command</option>
          <option value="openrouter">OpenRouter</option>
          <option value="kiconnect">KI:connect.nrw</option>
        </select>
      </Field>
      {kind !== "off" && (
        <Field label={kind === "cmd" ? "Command" : "Model"} hint={kind === "cmd" ? "run in a shell, the question on its standard input, the invariants from its output: claude -p, codex exec -" : "the model's name as the service lists it"}>
          <input data-autofocus className="h-7 rounded-control border border-border-control bg-surface-panel px-1.5 font-mono text-xs text-text" value={text} placeholder={kind === "cmd" ? "claude -p" : kind === "openrouter" ? "VENDOR/MODEL" : "MODEL"} onChange={(e) => setText(e.target.value)} />
        </Field>
      )}
      {api && (
        <Field label="API key" hint={known === "typed" ? "a key typed this session: another replaces it" : known === "environment" ? `${varName} of the environment; one typed here goes first` : `this session's only, never written to a file; or set ${varName}`}>
          <input type="password" autoComplete="off" className="h-7 rounded-control border border-border-control bg-surface-panel px-1.5 font-mono text-xs text-text" value={key} placeholder={known === "typed" ? "••••••••" : ""} onChange={(e) => setKey(e.target.value)} />
        </Field>
      )}
      {kind !== "off" && (
        <p className="text-2xs text-text-tertiary">
          {kind === "cmd" ? "The command gets" : `${kind === "openrouter" ? "OpenRouter" : "KI:connect.nrw"} gets`} the diagram's text, its requirements, the invariants proven and the states that broke the proof's step. Only when a proof asks it.
        </p>
      )}
      {saving && kind !== "off" && <p className="text-2xs text-text-secondary">Confirm it in fabelica's question…</p>}
      {err && <p className="whitespace-pre-wrap text-2xs text-status-warning">⚠ {err}</p>}
    </Modal>
  );
}

const num = (v: number | null | undefined, d = 5) => (v == null || !Number.isFinite(v) ? "–" : String(Number(v.toPrecision(d))));
/** The diagram's part a requirement (or a variable) of it stands in: `tank.notFull` in `tank`. */
const partOf = (name: string) => name.replace(/^pre\(/, "").split(/[.[]/)[0];

/** The proof's verdicts by the part each stands in, for the diagram's badges and the Problems: the
 *  worst of a part's; `stale`: the diagram changed since. */
export function useProofMarks() {
  const proof = useProve((p) => p.proof), proved = useProve((p) => p.proved), items = useS(diagram);
  return useMemo(() => {
    const out = new Map<string, { verdict: ProofReq["verdict"]; lines: string[]; stale: boolean; reqs: ProofReq[] }>();
    const rank = { violated: 3, "not proven": 2, "not supported": 1, proven: 0, assumed: -1 };
    for (const r of proof?.requirements ?? []) {
      const k = partOf(r.inst), m = out.get(k) ?? { verdict: r.verdict, lines: [], stale: proved !== items, reqs: [] };
      if (rank[r.verdict] > rank[m.verdict]) m.verdict = r.verdict;
      m.lines.push(`${r.inst}: ${r.verdict}${r.trivially ? ", trivially" : ""}${r.verdict === "proven" ? ` ${spanOf(proof!)}` : r.at != null ? ` at ${num(r.at)} s` : ""}`);
      m.reqs.push(r);
      out.set(k, m);
    }
    return out;
  }, [proof, proved, items]);
}

export const BADGE: Record<ProofReq["verdict"], [string, string]> = { proven: ["◆", "var(--status-success)"], violated: ["✗", "var(--danger, #dc2626)"], "not proven": ["?", "var(--status-warning)"], "not supported": ["–", "var(--text-tertiary)"], assumed: ["A", "var(--selection)"] };
const BTN = "h-6 rounded-control border border-border-control bg-surface-panel px-2 text-2xs text-text hover:bg-surface-hover disabled:opacity-40";
const HEAD = "mb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase";
const FIELD = "h-6 w-16 rounded-control border border-border-control bg-surface-panel px-1 text-2xs text-text";
const RUN: Record<RunVerdict["verdict"], [string, string]> = { holds: ["●", "text-status-success"], violated: ["✗", "text-status-danger"], "not tested": ["○", "text-text-tertiary"], "not met": ["!", "text-status-warning"] };

export function RequirementsPanel() {
  const items = useS(diagram), path = useS((s) => s.path), unwritten = useS((s) => s.unwritten);
  const { setup, busy, step, since, error, note, proof, proved, open, run, ranOn, lm, askLm } = useProve();
  const [, tick] = useState(0);
  useEffect(() => void loadLm(), []);
  // (the time it has taken, each second)
  useEffect(() => {
    if (!busy) return;
    const t = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(t);
  }, [busy]);
  const change = (s: Setup) => (useProve.setState({ setup: s }), saveProject("prove", s));
  const inputs = useMemo(() => inputsOf(items), [items]);
  const blocks = useMemo(() => items.flatMap((it) => (it.t === "sym" && it.attrs.InstName && KINDS.test(it.sym) ? [it.attrs.InstName] : [])), [items]);
  const kinds = useMemo(() => new Map(items.flatMap((it) => (it.t === "sym" && it.attrs.InstName && KINDS.test(it.sym) ? [[it.attrs.InstName, KINDS.exec(it.sym)![2].replace("LyapunovFunction", "Invariant")] as [string, string]] : []))), [items]);
  const stale = !!proof && proved !== items;
  // (the rows: the proof's, the run's, the diagram's blocks, each once; each with its run's verdict)
  const rows = useMemo(() => {
    const names = [...new Set([...(proof?.requirements.map((r) => r.inst) ?? []), ...(run?.verdicts.map((v) => v.inst) ?? []), ...blocks])];
    return names.map((inst) => ({ inst, p: proof?.requirements.find((r) => r.inst === inst), r: run?.verdicts.find((v) => v.inst === inst) }));
  }, [proof, run, blocks]);
  const count = (v: ProofReq["verdict"]) => proof?.requirements.filter((r) => r.verdict === v).length ?? 0;
  const trivial = proof?.requirements.filter((r) => r.trivially).length ?? 0;
  const scope = proof ? spanOf(proof) : "";

  return (
    <div className="flex h-full min-h-0 gap-3 font-sans text-xs">
      <div className="flex w-[19rem] shrink-0 flex-col gap-2 overflow-auto pr-3">
        <div>
          <div className={HEAD}>Prove</div>
          <select aria-label="What to prove" className="h-6 w-full rounded-control border border-border-control bg-surface-panel px-1 text-2xs text-text" value={setup.scope} disabled={busy} onChange={(e) => change({ ...setup, scope: e.target.value as Scope })}>
            {SCOPES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
          </select>
          <div className="mt-1 flex flex-wrap items-center gap-1">
            <button type="button" disabled={busy} onClick={() => void prove()} className="h-6 rounded-control bg-selection px-3 text-2xs font-medium text-white disabled:opacity-40">{busy ? "Proving …" : "Prove"}</button>
            {busy && <button type="button" className={BTN} onClick={cancel}>Cancel</button>}
          </div>
          {busy && <div className="mt-1 flex items-center gap-1.5 text-2xs text-text-secondary"><Spinner className="text-status-info" />{step || "starting"} · {Math.round((Date.now() - since) / 1000)} s</div>}
          {(setup.scope === "always" || setup.scope === "after") && (lm?.spec
            ? <label className="mt-1 flex items-center gap-1.5 text-2xs text-text-secondary" title={lm.spec}><input type="checkbox" checked={askLm} disabled={busy} onChange={(e) => useProve.setState({ askLm: e.target.checked })} />Ask the language model for invariants and a Lyapunov function <button type="button" className="underline" onClick={() => useS.setState({ dialog: { k: "language-model" } })}>Change…</button></label>
            : <div className="mt-1 text-2xs text-text-tertiary">No language model to ask for invariants: <button type="button" className="underline" onClick={() => useS.setState({ dialog: { k: "language-model" } })}>Language Model…</button></div>)}
        </div>
        {setup.scope !== "run" && (
          <div>
            <div className={HEAD}>Inputs</div>
            {!inputs.length && <div className="text-2xs text-text-tertiary">The diagram has no inputs of its own (Boolean or Real inputs at its boundary).</div>}
            {inputs.map(([n, boolean]) => {
              const i = setup.inputs[n] ?? { mode: "given" as Mode };
              const set = (j: InputSetup) => change({ ...setup, inputs: { ...setup.inputs, [n]: j } });
              const bound = (k: "lo" | "hi") => (
                <input aria-label={`${n}: ${k === "lo" ? "from" : "to"}`} type="number" className={FIELD} value={i[k] ?? ""} disabled={busy}
                  onChange={(e) => set({ ...i, [k]: e.target.value === "" ? undefined : Number(e.target.value) })} />
              );
              return (
                <div key={n} className="py-0.5">
                  <div className="flex items-center gap-1">
                    <span className="min-w-0 flex-1 truncate font-mono text-2xs" title={n}>{n}</span>
                    <select aria-label={`${n}: how`} className="h-6 rounded-control border border-border-control bg-surface-panel px-1 text-2xs text-text" value={modeOf(i, boolean)} disabled={busy} onChange={(e) => set({ ...i, mode: e.target.value as Mode })}>
                      <option value="given">as given</option>
                      {boolean ? <option value="free">free</option> : <><option value="range">free in</option><option value="const">constant in</option></>}
                    </select>
                    {modeOf(i, boolean) !== "given" && !boolean && <>{bound("lo")}{bound("hi")}</>}
                  </div>
                  {modeOf(i, boolean) === "range" && (
                    <label className="mt-0.5 flex items-center justify-end gap-1 text-2xs text-text-secondary" title="At most this change a second (an outside temperature's few K an hour: 0.0005); empty: any change at every step">
                      at most
                      <input aria-label={`${n}: rate`} type="number" min={0} className={FIELD} placeholder="any" value={i.rate ?? ""} disabled={busy}
                        onChange={(e) => set({ ...i, rate: e.target.value === "" ? undefined : Number(e.target.value) })} />
                      per s
                    </label>
                  )}
                </div>
              );
            })}
          </div>
        )}
        {proof && (
          <div className="text-2xs text-text-secondary">
            <b className="text-status-success">✓ {count("proven")}</b>{trivial ? <> (<b className="text-status-warning">{trivial} trivially</b>)</> : ""} · <b className="text-status-danger">✗ {count("violated")}</b> · <b className="text-status-warning">? {count("not proven")}</b>{count("not supported") ? ` · – ${count("not supported")} not supported` : ""} · {num(proof.seconds, 2)} s
            {proof.by ? ` · by induction, ${proof.invariants?.length ?? 0} invariants` : ""}
            {proof.flow && (proof.flow.enclosed || proof.flow.exact ? " · over the plant's flow" : " · over Euler's step")}
            {stale && <div className="mt-1 text-status-warning">The diagram changed since: Prove again.</div>}
            {proof.do_nothing && <DoNothingSaid d={proof.do_nothing} />}
            {proof.linear?.bounds && (
              <div className="mt-1">
                <div>A linear loop, stable: its step contracts by {num(proof.linear.contraction ?? 0, 3)} within {(proof.linear.horizon ?? 0) >= 3600 ? `${num((proof.linear.horizon ?? 0) / 3600, 3)} h` : `${num(proof.linear.horizon ?? 0, 4)} s`}. Its requirements' values for all time:</div>
                <ul className="ml-4 list-disc font-mono">{proof.requirements.filter((r) => proof.linear!.bounds![`${r.inst}.U`]).map((r) => <li key={r.inst}>{r.inst}: {num(proof.linear!.bounds![`${r.inst}.U`][0], 4)} … {num(proof.linear!.bounds![`${r.inst}.U`][1], 4)}</li>)}</ul>
              </div>
            )}
            {proof.lyapunov?.bounds && (
              <div className="mt-1">
                <div>A loop that is not linear: a Lyapunov function about its rest stays at most {num(proof.lyapunov.level ?? 0, 4)} at every step ({proof.lyapunov.boxes} boxes). Its requirements' values for all time:</div>
                <ul className="ml-4 list-disc font-mono">{proof.requirements.filter((r) => proof.lyapunov!.bounds![`${r.inst}.U`]).map((r) => <li key={r.inst}>{r.inst}: {num(proof.lyapunov!.bounds![`${r.inst}.U`][0], 4)} … {num(proof.lyapunov!.bounds![`${r.inst}.U`][1], 4)}</li>)}</ul>
              </div>
            )}
            {proof.linear?.why && proof.linear.why !== "no states" && !proof.lyapunov?.bounds && !proof.closed && <div className="mt-1 text-text-tertiary">No linear loop's certificate: {proof.linear.why}</div>}
            {proof.lyapunov?.why && <div className="mt-1 text-text-tertiary">No Lyapunov function's certificate: {proof.lyapunov.why}</div>}
            {proof.note && <div className="mt-1 text-status-warning">{proof.note}</div>}
            {proof.vacuity_error && <div className="mt-1 text-text-tertiary">Not looked at whether they are met trivially: {proof.vacuity_error}</div>}
            {!!proof.library_invariants?.length && (
              <div className="mt-1">
                <div>Its parts' own invariants:</div>
                <ul className="ml-4 list-disc font-mono">{proof.library_invariants.map((l) => <li key={l.invariant} className={l.fate === "kept" ? "" : "text-text-tertiary"}>{l.invariant} <span className="font-sans">{l.fate ?? "not used"}</span></li>)}</ul>
              </div>
            )}
            {proof.llm && (
              <div className="mt-1">
                <div>{!proof.llm.rounds ? (proof.llm.lyapunov ? "The language model not asked for invariants." : "The language model not asked: none left not proven.") : `The language model, ${proof.llm.rounds === 1 ? "asked once" : `asked ${proof.llm.rounds} times`} for invariants${proof.llm.proposed.length ? ":" : ", proposed none."}`}</div>
                <ul className="ml-4 list-disc font-mono">{proof.llm.proposed.map((l) => <li key={l.invariant} className={l.fate === "kept" ? "" : "text-text-tertiary"}>{l.invariant} <span className="font-sans">{l.fate}</span></li>)}</ul>
                {proof.llm.error && <div className="whitespace-pre-wrap text-status-danger">{proof.llm.error}</div>}
                {proof.llm.lyapunov && <div>{`Asked for a Lyapunov function${proof.llm.lyapunov.length ? ":" : ", it proposed none."}`}</div>}
                {proof.llm.lyapunov && <ul className="ml-4 list-disc font-mono">{proof.llm.lyapunov.map((l, i) => <li key={i} className={l.fate === "kept" ? "" : "text-text-tertiary"}>{l.Level == null ? l.V : `V = ${l.V}, Level = ${l.Level}`} <span className="font-sans">{l.fate}</span></li>)}</ul>}
                {proof.llm.lyapunov_error && <div className="whitespace-pre-wrap text-status-danger">{proof.llm.lyapunov_error}</div>}
                {(proof.llm.kept.some((k) => k.modelica) || proof.llm.lyapunov?.some((l) => l.fate === "kept")) && <button type="button" className={cn(BTN, "mt-1")} disabled={stale} title="What it gave and the proof kept as blocks: its invariants as Invariant blocks, its Lyapunov function as a LyapunovFunction block; a run watches each, the next proof proves them with the rest" onClick={() => void copyKept(proof.llm!)}>Copy the kept ones as blocks</button>}
              </div>
            )}
          </div>
        )}
        {note && <div className="text-2xs text-text-secondary">{note}</div>}
        {error && <div className="text-2xs whitespace-pre-wrap text-status-danger">{error}</div>}
      </div>
      <div className="min-w-0 flex-1 overflow-auto">
        {!rows.length && <p className="text-text-tertiary">No requirement blocks in this diagram: Fabelica.Automation.Requirements (Always, InRange, Within, Settles; Invariant, Assumption, LyapunovFunction) say what it is to do; each run judges them, Prove proves them. Those inside its parts show after a run or a proof.</p>}
        {!!rows.length && (
          <table className={cn("w-full border-collapse", stale && "opacity-60")}>
            <thead><tr className="text-left text-2xs text-text-tertiary"><th className="w-[1%] py-0.5 pr-6 font-normal whitespace-nowrap">requirement</th><th className="w-[1%] py-0.5 pr-6 font-normal whitespace-nowrap">this run</th><th className="py-0.5 font-normal">proof {scope}</th></tr></thead>
            <tbody>
              {rows.map(({ inst, p, r }) => (
                <Row key={inst} inst={inst} p={p} r={r} kind={p?.kind ?? kinds.get(inst)} ranStale={!!r && ranOn !== items} open={open === inst} proof={proof} canAdd={!!dirOf(path) && path !== unwritten} />
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}

function Row({ inst, p, r, kind, ranStale, open, proof, canAdd }: { inst: string; p?: ProofReq; r?: RunVerdict; kind?: string; ranStale: boolean; open: boolean; proof: Proof | null; canAdd: boolean }) {
  const text = p?.text || r?.text;
  const select = () => void goTo({ from: null, to: null, message: "", severity: "warning", code: null, notes: [], inst: partOf(inst), source: "proof" });
  const [glyph, color] = p ? BADGE[p.verdict] : ["", ""];
  const c = p?.counterexample, cti = p?.step_counterexample;
  return (
    <>
      <tr className={cn("cursor-pointer align-top hover:bg-surface-hover", open && "bg-surface-hover")} onClick={() => (useProve.setState({ open: open ? null : inst }), select())}>
        <td className="py-0.5 pr-6 font-mono text-2xs whitespace-nowrap" title={text}>{open ? "▾" : "▸"} {inst}{(kind === "Invariant" || kind === "Assumption") && <span className="ml-1.5 font-sans text-text-tertiary">{kind.toLowerCase()}</span>}</td>
        <td className={cn("py-0.5 pr-6 text-2xs whitespace-nowrap", ranStale && "opacity-50")} title={ranStale ? "the diagram changed since this run" : undefined}>{r ? <><span className={r.trivially ? "text-status-warning" : RUN[r.verdict][1]}>{r.trivially ? "◐" : RUN[r.verdict][0]}</span> {r.verdict}{r.trivially && ", trivially"}{r.at != null && ` at ${num(r.at)} s`}</> : <span className="text-text-tertiary">–</span>}</td>
        <td className="py-0.5 text-2xs">{p ? <><span style={{ color: p.trivially ? "var(--status-warning)" : color }}>{p.trivially ? "◇" : glyph}</span> {p.verdict}{p.trivially && ", trivially"}{!p.trivially && p.unexercised && <span className="text-status-warning">, not reached in the runs</span>}{p.verdict === "violated" && p.at != null ? ` at ${num(p.at)} s` : ""}{c ? ` · ${c.changes.length} input change${c.changes.length === 1 ? "" : "s"}${c.run.confirmed ? " · a run confirms" : ""}` : ""}</> : <span className="text-text-tertiary">–</span>}</td>
      </tr>
      {open && (
        <tr>
          <td colSpan={3} className="pb-2 pl-4 text-2xs text-text-secondary">
            {text && <div className="text-text-strong">{text}</div>}
            {r && r.detail && <div>This run: {r.detail}</div>}
            {r?.trivially && <div className="text-status-warning">This run holds it trivially: {r.trivially}. Nothing in the run put it to the test there.</div>}
            {p?.verdict === "proven" && (
              <div>
                {proof?.closed ? `Proven over ${num(proof.closed.from)}–${num(proof.closed.until)} s, no state the run can reach leaving it, and for all time after: from where the run is at ${num(proof.closed.until)} s, a step from any state the invariants allow keeps it.` : proof?.by ? "Proven for all time: it holds at the start, and a step from any state the invariants allow keeps it." : `Proven over ${num(proof?.from)}–${num(proof?.until)} s: no state the run can reach leaves it.`}
                {p.between_samples === true && " It holds between the samples too."}
                {p.between_samples === false && " Between the samples not proven."}
                {p.needs && (p.needs.length ? <><div className="mt-1">A step keeps it, given:</div><ul className="ml-4 list-disc font-mono">{p.needs.map((n) => <li key={n}>{n}</li>)}</ul></> : <div>A step keeps it on its own.</div>)}
                {p.unexercised && <div className="mt-1 text-status-warning">What it is about came about in none of the runs, and was not proven never to come: {p.unexercised}. Perhaps trivially; try inputs that bring it about.</div>}
                {p.trivially && <div className="mt-1 text-status-warning">But trivially: {p.trivially}. It holds without ever asking anything there: most likely not what it is meant to say, or the design never gets to where it matters.</div>}
              </div>
            )}
            {p?.verdict === "assumed" && <div>Assumed: the proof follows only the runs where it holds. A run where it does not is outside what the proof claims.</div>}
            {p && p.verdict !== "proven" && p.detail && <div className="whitespace-pre-wrap">{p.detail}</div>}
            {c && (
              <div className="mt-1">
                <table className="border-collapse font-mono">
                  <thead><tr className="text-left text-text-tertiary"><th className="pr-3 font-normal">at s</th><th className="pr-3 font-normal">input</th><th className="font-normal">set to</th></tr></thead>
                  <tbody>{c.changes.map((ch, k) => <tr key={k}><td className="pr-3">{num(ch.at)}</td><td className="pr-3">{ch.input}</td><td>{String(ch.value)}</td></tr>)}</tbody>
                </table>
                <div>{c.run.confirmed ? `A run of the simulator with these inputs violates it too, at ${num(c.run.at)} s.` : `A run of the simulator with these inputs does not violate it${c.run.error ? ` (${c.run.error})` : ""}.`}</div>
                <div className="mt-1 flex flex-wrap gap-1">
                  <button type="button" className={BTN} onClick={() => void counterRun(p!, false)}>Show in plot</button>
                  <button type="button" className={BTN} onClick={() => void counterRun(p!, true)}>Replay in Real time</button>
                  <button type="button" className={BTN} disabled={!canAdd || !c.run.confirmed} title={!c.run.confirmed ? "Its run did not confirm it: no test of the model" : canAdd ? "Into tests.json beside the diagram" : "Save the diagram first: its folder's tests.json"} onClick={() => void addToTests(p!)}>Add to tests</button>
                </div>
              </div>
            )}
            {cti && <Why cti={cti} />}
          </td>
        </tr>
      )}
    </>
  );
}

/** The PLC that does nothing: rejected by which requirement, or by none (they ask the plant for nothing). */
function DoNothingSaid({ d }: { d: DoNothing }) {
  if (!d.held.length) return <div className="mt-1 text-text-tertiary">No signal from the control's blocks into the plant: no PLC that does nothing tried.</div>;
  const held = d.held.join(", ");
  const by = d.rejected_by ?? [];
  const unchecked = d.unchecked ?? [];
  if (!by.length && unchecked.length) return <div className="mt-1 text-status-warning">A PLC that does nothing ({held} held at 0) meets every requirement checked {d.runs === 1 ? "in its run" : `in ${d.runs} runs with the inputs free`}, to {num(d.until)} s; not checked: <span className="font-mono">{unchecked.join(", ")}</span> (the proof does not take them).</div>;
  if (!by.length) return <div className="mt-1 text-status-warning">A PLC that does nothing ({held} held at 0) meets every requirement {d.runs === 1 ? "in its run" : `in ${d.runs} runs with the inputs free`}, to {num(d.until)} s: none asks the plant to do anything. Add one that does, a Within whose Trigger is a command or the plant's state, its Response what is to come of it.</div>;
  return (
    <div className="mt-1" title={by.map((b) => `${b.inst} at ${num(b.at)} s: ${b.why}${b.changes.length ? `, after ${b.changes.map((c) => `${c.input} ${String(c.value)} at ${num(c.at)} s`).join(", ")}` : ""}`).join("\n")}>
      A PLC that does nothing ({held} held at 0) is rejected by {by.map((b, k) => <span key={b.inst}>{k ? ", " : ""}<span className="font-mono">{b.inst}</span> at {num(b.at)} s</span>)}.
    </div>
  );
}

/** Why one is not proven: z3's state the invariants allow, from which a step breaks it, beside what
 *  the runs reached (a value none reached marked); its parts selected in the diagram. */
function Why({ cti }: { cti: Cti }) {
  const unreached = new Map(cti.unreached.map((u) => [u.name, u]));
  const names = Object.keys(cti.from);
  const parts = [...new Set(names.map(partOf))];
  const show = () => {
    const items = useS.getState().items;
    const sel = items.flatMap((it, k) => (it.t === "sym" && parts.includes(it.attrs.InstName ?? "") ? [k] : []));
    useS.setState({ sel });
    window.dispatchEvent(new CustomEvent("nomospice:show", { detail: sel }));
  };
  return (
    <div className="mt-1">
      <div>z3's state, which the invariants found allow{cti.exact_step === "violates" ? " (the plant's exact step from it breaks it too)" : cti.exact_step === "keeps" ? " (the plant's exact step from it keeps it: z3's step too coarse there)" : ""}:</div>
      <table className="border-collapse font-mono">
        <thead><tr className="text-left text-text-tertiary"><th className="pr-3 font-normal">value</th><th className="pr-3 font-normal">z3</th><th className="font-normal">the runs reached</th></tr></thead>
        <tbody>
          {names.map((n) => {
            const v = cti.from[n], u = unreached.get(n);
            return (
              <tr key={n} className={cn(u && "text-status-warning")}>
                <td className="pr-3">{n}</td>
                <td className="pr-3">{typeof v === "boolean" ? String(v) : num(v)}</td>
                <td>{u ? `${num(u.runs_min)} to ${num(u.runs_max)}: never this` : ""}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {parts.length > 0 && <button type="button" className={cn(BTN, "mt-1")} onClick={show}>Select its parts</button>}
    </div>
  );
}
