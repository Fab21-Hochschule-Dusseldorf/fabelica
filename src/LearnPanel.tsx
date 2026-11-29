// The bottom panel's Learn tab: a learned controller of the diagram (Nomosim.Automation.Learned.
// MLPController) trained on the diagram by CMA-ES. The task (what an episode costs, its limits,
// the scenarios it is tried in, the search) is kept in the project's nomosim.json under the
// diagram's file name; the training runs the diagram compiled once, each candidate's weights set
// into sessions kept per scenario; the result is checked on scenarios of their own against the
// baseline alone; Apply writes the weights into the block's parameters.
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { applyView, commit, dirOf, saveProject, useS } from "./store";
import { defOf, editMo, splitMods } from "./geom";
import { Chart } from "./LinearPanel";
import { useSize } from "./lib/useSize";
import type { Item, LearnTask } from "./types";

type Progress = { of: number; generation: number; generations: number; best: number; gen_best: number; gen_median: number; sigma: number; episodes: number; seconds: number };
type Episode = { cost: number; excess: number; success: boolean; failed: boolean; why?: string };
type Learned = { block: string; theta: number[]; modifiers: [string, string][]; cost: number; failed: number; start_cost: number; history: Progress[]; validation: { starts: [string, number][]; parameters: [string, number][] }[]; learned: Episode[]; baseline: Episode[]; judged: boolean; episodes: number; seconds: number; stopped: boolean };

/** The tab's state, kept while other tabs are shown. */
export const useLearn = create<{ busy: boolean; stopping: boolean; error: string; progress: Progress[]; result: Learned | null; resultOn: Item[] | null; doc: number }>(() => ({
  busy: false, stopping: false, error: "", progress: [], result: null, resultOn: null, doc: -1,
}));

const HEAD = "mb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase";
const INPUT = "h-6 min-w-0 rounded-control border border-border-control bg-surface-panel px-1 font-mono text-2xs text-text";
const fmt = (v: number, d = 4) => (!Number.isFinite(v) ? "–" : v !== 0 && (Math.abs(v) < 1e-3 || Math.abs(v) >= 1e5) ? v.toExponential(d - 1) : String(Number(v.toPrecision(d))));
// (as the core takes it: the library's MLPController, by its name or its package's)
const MLP = /^((.*\.)?Automation\.)?Learned\.MLPController$/;

/** The window's training: its number, by which the core stops it (none: 0), until the core has
 *  answered; busy until then (a stopped training still checks its result: no second one beside it). */
let training = 0;
/** Stop: the training ends at its next generation, and what it found is checked and shown. */
function stopTraining() {
  if (!training) return;
  useLearn.setState({ stopping: true });
  void invoke("learn_stop", { of: training });
}
// (another document: its training stopped, its result not this one's, whichever tab is shown;
// busy, stopping, until the core has answered)
let tossed = 0;
useS.subscribe((s, was) => {
  if (s.doc === was.doc || !training) return;
  tossed = training;
  useLearn.setState({ stopping: true });
  void invoke("learn_stop", { of: training, abandon: true });
});

/** A task to start from: the first learned controller, its output as the cost. */
const fresh = (block: string): LearnTask => ({ block, episode: 10, cost: [{ variable: `${block}.Y`, target: 0, weight: 1 }], limits: [], success: [], starts: [], parameters: [], scenarios: 4, validation: 8, generations: 100, population: 0, sigma: 0.5, seed: 0 });

/** The task changed: the store's, and its project's nomosim.json (a diagram in a folder). */
function setTask(task: LearnTask) {
  useS.setState({ learn: task });
  saveProject("learn");
}

/** A number typed as text, taken when the field is left or Enter is pressed (0. and - on the way
 *  to 0.5 and -1 are no numbers yet); empty: none (the task's default). */
function NumField({ value, onChange, label, disabled, w, int }: { value: number | null | undefined; onChange: (v: number | undefined) => void; label: string; disabled: boolean; w: string; int?: number }) {
  const shown = value == null || !Number.isFinite(value) ? "" : String(value);
  const [text, setText] = useState<string | null>(null);
  const take = () => {
    if (text === null) return;
    const t = text.trim(), v = Number(t);
    setText(null);
    if (t === "") onChange(undefined);
    // (a count: a whole number, at least `int`)
    else if (Number.isFinite(v)) onChange(int === undefined ? v : Math.max(int, Math.round(v)));
  };
  return <input aria-label={label} placeholder={label.split(": ").pop()} disabled={disabled} className={INPUT} style={{ width: w }} value={text ?? shown}
    onChange={(e) => setText(e.target.value)} onBlur={take} onKeyDown={(e) => e.key === "Enter" && take()} />;
}

type Col = { key: string; label: string; num?: boolean; w: string };
/** Rows of a list in the task (its cost terms, limits, ranges): each a line of fields, + and ×. */
function Rows<T extends Record<string, unknown>>({ title, rows, cols, blank, onChange, disabled, hint }: { title: string; rows: T[]; cols: Col[]; blank: T; onChange: (r: T[]) => void; disabled: boolean; hint: string }) {
  return (
    <div>
      <div className="flex items-center justify-between">
        <div className={HEAD} title={hint}>{title}</div>
        <button type="button" className="text-2xs text-text-tertiary hover:text-text-strong disabled:opacity-40" disabled={disabled} onClick={() => onChange([...rows, { ...blank }])}>+ add</button>
      </div>
      {rows.map((r, k) => (
        <div key={k} className="mb-0.5 flex items-center gap-1">
          {cols.map((c) => c.num
            ? <NumField key={c.key} label={`${title} ${k + 1}: ${c.label}`} disabled={disabled} w={c.w} value={r[c.key] as number | undefined}
                onChange={(v) => onChange(rows.map((x, j) => { if (j !== k) return x; const { [c.key]: _, ...rest } = x; return (v === undefined ? rest : { ...rest, [c.key]: v }) as T; }))} />
            : <input key={c.key} aria-label={`${title} ${k + 1}: ${c.label}`} placeholder={c.label} disabled={disabled} className={INPUT} style={{ width: c.w }}
                value={r[c.key] == null ? "" : String(r[c.key])}
                onChange={(e) => onChange(rows.map((x, j) => (j === k ? { ...x, [c.key]: e.target.value } : x)))} />)}
          <button type="button" aria-label={`Remove ${title} ${k + 1}`} disabled={disabled} className="px-1 text-text-tertiary hover:text-status-danger disabled:opacity-40" onClick={() => onChange(rows.filter((_, j) => j !== k))}>×</button>
        </div>
      ))}
    </div>
  );
}

export function LearnPanel() {
  const items = useS((s) => (s.view === "icon" && s.icon ? s.icon.stash.items : s.items)), path = useS((s) => s.path), unwritten = useS((s) => s.unwritten);
  const stored = useS((s) => s.learn);
  const { busy, stopping, error, progress, result, resultOn } = useLearn();
  const area = useRef<HTMLDivElement>(null), size = useSize(area);
  const doc = useS((s) => s.doc);
  useEffect(() => {
    if (useLearn.getState().doc === doc) return;
    useLearn.setState({ result: null, progress: [], error: "", doc });
  }, [doc]);
  const blocks = items.flatMap((it) => (it.t === "sym" && MLP.test(it.sym) && it.attrs.InstName ? [it.attrs.InstName] : []));
  const task = stored ?? (blocks.length ? fresh(blocks[0]) : null);
  // (a field emptied: its key left out, the task's default then)
  const edit = (patch: Partial<LearnTask>) => {
    if (!task) return;
    const next: Record<string, unknown> = { ...task, ...patch };
    for (const k of Object.keys(patch)) if (next[k] === undefined) delete next[k];
    setTask(next as LearnTask);
  };

  const train = async () => {
    if (!task || useLearn.getState().busy) return;
    const me = (training = 1 + Math.floor(Math.random() * 2 ** 52));
    const doc = useS.getState().doc, mine = () => training === me && tossed !== me && useS.getState().doc === doc;
    useLearn.setState({ busy: true, stopping: false, error: "", progress: [], result: null });
    let off = () => {};
    try {
      off = await getCurrentWebviewWindow().listen<Progress>("learn:progress", ({ payload }) => mine() && payload.of === me && useLearn.setState({ progress: [...useLearn.getState().progress, payload] }));
      if (useS.getState().view !== "diagram") await applyView();
      const { items, path, libraries } = useS.getState();
      // (another document opened meanwhile: not its items with this one's task)
      if (!mine()) return;
      const r = await invoke<Learned>("learn_train", { items, dir: dirOf(path), libraries, task, of: me });
      if (mine()) useLearn.setState({ result: r, resultOn: items });
    } catch (e) {
      if (mine()) useLearn.setState({ error: e instanceof Error ? e.message : String(e) });
    } finally {
      off();
      // (its own training answered: not busy any more, whichever document is open)
      if (training === me) (training = 0), useLearn.setState({ busy: false, stopping: false });
    }
  };

  // (the weights into the block's parameters: one change, undone by ⌘Z)
  const apply = async () => {
    if (!result) return;
    if (useS.getState().view !== "diagram") await applyView();
    const { items, lib } = useS.getState();
    if (items !== useLearn.getState().resultOn) return useLearn.setState({ error: "The diagram was edited since the training: its weights are of the diagram as it was. Train again to apply them." });
    const idx = items.findIndex((it) => it.t === "sym" && it.attrs.InstName === result.block);
    const it = items[idx];
    if (it?.t !== "sym") return useLearn.setState({ error: `${result.block}: no such block now` });
    const params = defOf(lib, it)?.params ?? [];
    // (its class's parameters as its symbol lists them: the weights among them, else nothing is written)
    const missing = result.modifiers.map(([k]) => k).filter((k) => !params.some((p) => p[0] === k));
    if (missing.length) return useLearn.setState({ error: `${result.block}: its class's parameters ${missing.join(", ")} are not known here (its symbol not loaded): nothing applied` });
    const { vals, rest } = splitMods(params, it.attrs.Modifiers ?? "");
    const out = editMo(items, it, result.block, params, { ...vals, ...Object.fromEntries(result.modifiers) }, rest);
    if (typeof out === "string") return useLearn.setState({ error: out });
    commit(out, []);
  };

  if (!task)
    return <p className="font-sans text-xs text-text-tertiary">Place a learned controller, Nomosim.Automation.Learned.MLPController, between a controller's output and what it drives: Baseline the controller's output, X what it is to see, Y in its place. Its weights are trained here, on this diagram.</p>;
  const off = busy;
  // (the runs that ran; those that failed counted apart)
  const mean = (e: Episode[]) => { const ran = e.filter((x) => !x.failed); return ran.length ? ran.reduce((a, b) => a + b.cost, 0) / ran.length : NaN; };
  const failed = (e: Episode[]) => (e.some((x) => x.failed) ? ` (${e.filter((x) => x.failed).length} failed)` : "");
  const ok = (e: Episode[]) => e.filter((x) => x.success).length;
  const shown = result?.history ?? progress;
  return (
    <div className="flex h-full min-h-0 gap-3 font-sans text-xs">
      <div className="flex w-[25rem] shrink-0 flex-col gap-3 overflow-auto pr-3">
        <label className="flex items-center gap-1.5">
          <span className="w-24 shrink-0 text-text-tertiary">Block</span>
          <select aria-label="The learned controller" value={task.block} disabled={off} onChange={(e) => edit({ block: e.target.value })} className={INPUT}>
            {[...new Set([task.block, ...blocks])].map((b) => <option key={b} value={b}>{b}</option>)}
          </select>
        </label>
        <div className="flex flex-wrap gap-x-3 gap-y-1">
          {([["episode", "Episode, s", task.episode], ["step", "Step, s", task.step], ["scenarios", "Scenarios", task.scenarios ?? 4], ["validation", "Validation", task.validation ?? 8], ["generations", "Generations", task.generations ?? 100], ["population", "Population (0: auto)", task.population ?? 0], ["sigma", "First step", task.sigma ?? 0.5], ["seed", "Seed", task.seed ?? 0]] as const).map(([k, label, v]) => (
            <label key={k} className="flex items-center gap-1">
              <span className="text-text-tertiary">{label}</span>
              <NumField label={label} disabled={off} w="4.5rem" value={v} int={({ scenarios: 1, validation: 1, generations: 1, population: 0, seed: 0 } as Record<string, number>)[k]} onChange={(x) => (k !== "episode" || x !== undefined) && edit({ [k]: x })} />
            </label>
          ))}
        </div>
        <Rows title="Cost" hint="Each term: its weight times (variable - target)², averaged over the episode's samples" disabled={off} rows={task.cost} blank={{ variable: "", target: 0, weight: 1 }}
          cols={[{ key: "variable", label: "variable", w: "11rem" }, { key: "target", label: "target", num: true, w: "4rem" }, { key: "weight", label: "weight", num: true, w: "4rem" }]} onChange={(cost) => edit({ cost })} />
        <Rows title="Limits" hint="A sample past one costs its weight times the excess², and the run counts as one that passed it" disabled={off} rows={task.limits ?? []} blank={{ variable: "", min: null, max: null, weight: 100 }}
          cols={[{ key: "variable", label: "variable", w: "9rem" }, { key: "min", label: "min", num: true, w: "3.5rem" }, { key: "max", label: "max", num: true, w: "3.5rem" }, { key: "weight", label: "weight", num: true, w: "3.5rem" }]} onChange={(limits) => edit({ limits })} />
        <Rows title="Success at the end" hint="A run is a success when at its end each of these is within its range (said in the validation)" disabled={off} rows={task.success ?? []} blank={{ variable: "", min: null, max: null }}
          cols={[{ key: "variable", label: "variable", w: "11rem" }, { key: "min", label: "min", num: true, w: "4rem" }, { key: "max", label: "max", num: true, w: "4rem" }]} onChange={(success) => edit({ success })} />
        <Rows title="Start values drawn" hint="A state's start value, drawn for each scenario from min to max" disabled={off} rows={task.starts ?? []} blank={{ name: "", min: 0, max: 0 }}
          cols={[{ key: "name", label: "state", w: "11rem" }, { key: "min", label: "min", num: true, w: "4rem" }, { key: "max", label: "max", num: true, w: "4rem" }]} onChange={(starts) => edit({ starts })} />
        <Rows title="Parameters drawn" hint="A parameter's value, drawn for each scenario from min to max (one that sets a start value counts as a start: give the state's)" disabled={off} rows={task.parameters ?? []} blank={{ name: "", min: 0, max: 0 }}
          cols={[{ key: "name", label: "parameter", w: "11rem" }, { key: "min", label: "min", num: true, w: "4rem" }, { key: "max", label: "max", num: true, w: "4rem" }]} onChange={(parameters) => edit({ parameters })} />
        <div className="flex items-center gap-2">
          {busy
            ? <button type="button" disabled={stopping} onClick={stopTraining} className="h-7 rounded-control border border-border-control bg-surface-panel px-3 text-xs font-medium text-text hover:bg-surface-hover disabled:opacity-40">{stopping ? "Stopping …" : "Stop"}</button>
            : <button type="button" disabled={!task.cost.length || !(task.episode > 0)} onClick={() => void train()} className="h-7 rounded-control bg-selection px-3 text-xs font-medium text-white disabled:opacity-40">Train</button>}
          {busy && <span className="text-2xs text-text-tertiary">{progress.length ? `generation ${progress[progress.length - 1].generation} of ${progress[progress.length - 1].generations}, ${progress[progress.length - 1].episodes} episodes, ${Math.round(progress[progress.length - 1].seconds)} s` : "compiling, making the sessions"} …</span>}
        </div>
        {!busy && (!path || path === unwritten) && <p className="text-2xs text-text-tertiary">Save the diagram to keep its task: it is kept in nomosim.json beside it.</p>}
        {error && <div className="text-2xs whitespace-pre-wrap text-status-danger">{error}</div>}
      </div>
      <div ref={area} className="flex min-w-0 flex-1 flex-col gap-2 overflow-auto">
        {!shown.length && !result && <p className="text-text-tertiary">Train: the diagram is run in the scenarios with each candidate's weights; CMA-ES moves them toward a lower cost. The result is then run in scenarios of its own, against the baseline alone (its weights at 0).</p>}
        {shown.length > 0 && (
          <div>
            <div className="flex flex-wrap gap-3 text-2xs text-text-secondary">
              <span style={{ color: "var(--series-1)" }}>— best so far</span>
              <span style={{ color: "var(--series-2)" }}>- - each generation's median</span>
            </div>
            <Chart w={Math.max(320, size.w - 12)} h={140} xLabel="generation" yLabel="cost"
              curves={[{ k: 0, x: shown.map((p) => p.generation), y: shown.map((p) => p.best) }, { k: 1, x: shown.map((p) => p.generation), y: shown.map((p) => p.gen_median), dash: true }]} />
          </div>
        )}
        {result && (
          <>
            <div className="flex flex-wrap items-center gap-3">
              <button type="button" disabled={items !== resultOn} onClick={() => void apply()} title={items !== resultOn ? "The diagram was edited since the training (or the weights applied): train again" : undefined} className="h-7 rounded-control bg-selection px-3 text-xs font-medium text-white disabled:opacity-40">Apply to the diagram</button>
              <span className="text-2xs text-text-tertiary">cost {fmt(result.start_cost)} → <b className="text-text-strong">{fmt(result.cost)}</b> in the training's scenarios{result.failed ? ` (${result.failed} failed)` : ""} · {result.episodes} episodes, {fmt(result.seconds, 3)} s{result.stopped ? " · stopped" : ""} · ⌘Z undoes Apply</span>
            </div>
            <div className="text-2xs text-text-secondary">Validation, {result.validation.length} scenarios of its own: cost {fmt(mean(result.learned))}{failed(result.learned)} learned against {fmt(mean(result.baseline))}{failed(result.baseline)} the baseline alone {result.judged ? ` · success ${ok(result.learned)} against ${ok(result.baseline)}` : ""}</div>
            <table className="w-full max-w-[52rem] border-collapse font-mono text-2xs">
              <thead><tr className="text-left text-text-tertiary"><th className="py-0.5 font-normal">scenario</th><th className="py-0.5 font-normal">learned</th><th className="py-0.5 font-normal">baseline</th></tr></thead>
              <tbody>
                {result.validation.map((sc, k) => {
                  const cell = (e: Episode) => (e.failed ? "failed" : `${fmt(e.cost)}${result.judged ? (e.success ? " ✓" : " ✗") : ""}${e.excess > 0 ? `, past a limit by ${fmt(e.excess, 2)}` : ""}`);
                  return (
                    <tr key={k}>
                      <td className="py-0.5 text-text-tertiary">{[...sc.starts, ...sc.parameters].map(([n, v]) => `${n} ${fmt(v, 3)}`).join(", ") || `#${k + 1}`}</td>
                      <td className="py-0.5 text-text-strong" title={result.learned[k].why}>{cell(result.learned[k])}</td>
                      <td className="py-0.5" title={result.baseline[k].why}>{cell(result.baseline[k])}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </>
        )}
      </div>
    </div>
  );
}
