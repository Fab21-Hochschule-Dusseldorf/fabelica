import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { emit, emitTo } from "@tauri-apps/api/event";
import { create } from "zustand";
import type { Trace, TraceData } from "../types";
import { moScope } from "../geom";
import { classDir, dirOf, isModelicaDoc, originOf, setView } from "./doc";
import { saveProject } from "./project";
import { fetchTrace } from "./sim";
import { track, useS, type State } from "./state";

const set = useS.setState;
const get = useS.getState;

/** A Modelica diagram's run: its mode, the run under way or watched, its pace, what is forced, the
 *  faceplates open, the snapshot the next run starts from. */
export interface MoSlice {
  /** A Modelica run (rumoca): its time and signals' values as last reported (Sim.signals' order),
   *  ended or not, paused, why it ended early, steps too slow for its pace. */
  mo: { id: number; t: number; values: number[]; done: boolean; paused: boolean; error?: string | null; overruns: number } | null;
  /** Open instance: this diagram is a component's class, shown with the values inside that component
   *  of window `from`'s run (its next runs too; none yet: null), its names there under `prefix`. */
  watch: { run: number | null; prefix: string; from: string } | null;
  /** A Modelica run's pace: simulated seconds per second (0: as fast as it computes). */
  pace: number;
  /** A Modelica run goes on until stopped (not to its experiment's StopTime). */
  endless: boolean;
  /** Real time: the components whose faceplates are open over the diagram, in order. */
  faceplates: string[];
  /** The time cursor of a Modelica run: the plot's cursor A, which the diagram's symbols, the
   *  faceplates and the 3D view show the run at (null: its latest). Kept by `cursorTime`. */
  at: number | null;
  /** Signals forced by hand in the run under way (manual mode): connector → value. */
  forced: Record<string, number>;
  /** What a Modelica diagram's window is for now (the three modes): drawing it, a run to its
   *  StopTime looked into, or a run until stopped, steered and coupled. */
  moMode: "design" | "simulate" | "realtime";
  from: number | null;
}

/** A Modelica run's start, while the page waits for it: the phase it is in (as the core tells
 *  them, `mo:phase`; "wait" before the first), since when, since when the start goes, and what
 *  the phases done took. None: no start under way. */
export const useStart = create(() => ({ phase: null as string | null, since: 0, started: 0, took: {} as Record<string, number>, path: null as string | null }));
/** The core's phases of a start in their order ("spice" only where a diagram has SPICE blocks,
 *  "mcu" only where it has MCU blocks, "fmu" only where it has FMU blocks, "couple" only where the run is coupled; "download", what MCU
 *  blocks need, once, is none of them: no start before or after takes its time). */
export const PHASES = ["read", "compile", "build", "spice", "mcu", "fmu", "couple"];
/** What the phases of this diagram's start before took, in ms (none: started for the first time). */
export function startTimes(path: string | null): Record<string, number> | null {
  try {
    const t = JSON.parse(localStorage.getItem(`fabelica.start:${path ?? ""}`) ?? "null");
    return t && typeof t === "object" ? t : null;
  } catch {
    return null;
  }
}
/** The start's next phase (null: it is over; `ok`: its run is there, its times are kept for the next). */
export function startPhase(phase: string | null, ok = false) {
  const s = useStart.getState(), now = Date.now();
  const took = s.phase && s.phase !== "wait" ? { ...s.took, [s.phase]: now - s.since } : s.took;
  if (phase) return useStart.setState({ phase, since: now, took });
  // (a start that compiled nothing, its check had done it: seconds less, kept as that all the same)
  if (ok && Object.keys(took).length) try { localStorage.setItem(`fabelica.start:${s.path ?? ""}`, JSON.stringify(took)); } catch { /* (a convenience) */ }
  useStart.setState({ phase: null, took: {} });
}

// ---------------------------------------------------------------- a Modelica run under way

let moFetch = 0, moBusy = false;
/** A Modelica run that ended while traces were fetched: what it added after their fetch, fetched
 *  on (its last tick's refetch did not have them, or had them older). */
export function moCatchUp() {
  const m = get().mo;
  if (!m?.done || get().sim?.run?.id !== m.id) return;
  void (async () => {
    while (moBusy) await new Promise((r) => setTimeout(r, 10));
    await moRefetch(m.id);
  })();
}
export const moHalt = () => void (track.moHalted = true);
/** The traces' data as the run has it now (while it goes: at most four times a second; what it
 *  added since, where a trace has this run's data already). */
async function moRefetch(id: number) {
  if (moBusy) return;
  moBusy = true;
  try {
    const fresh = await Promise.all(get().traces.map(async (t): Promise<Trace> => {
      const d = t.data;
      if (d?.run !== id || t.error) return fetchTrace(t);
      try {
        const more = await invoke<TraceData>("trace", { expr: t.expr, scale: "time", run: id, after: d.x[d.x.length - 1] ?? null });
        // (new arrays: the plot keeps what it derives by theirs)
        // ponytail: the history copied four times a second; chunks when runs last days
        return { ...t, data: { ...d, x: d.x.concat(more.x), re: d.re.concat(more.re) } };
      } catch {
        return t; // (the run's record gone, another window's run in its place: what it has stays)
      }
    }));
    if (get().sim?.run?.id === id) set({ traces: get().traces.map((t) => { const f = fresh.find((x) => x.expr === t.expr); return f ? { ...t, data: f.data, error: f.error } : t; }) });
  } finally {
    moBusy = false;
  }
}
// (this window's runs: the core tells the window that started one)
void getCurrentWebviewWindow().listen<{ id: number; t: number | null; values: number[]; done: boolean; error: string | null; overruns: number; log?: string[] }>("mo:tick", ({ payload: k }) => {
  const s = get(), same = s.mo?.id === k.id;
  // (the run on show, or a newer one being started for this document: not an older run's, nor
  // that of a document left meanwhile)
  if (!same && !(track.moStarting === track.docGen && (!s.mo || s.mo.id < k.id))) return;
  // (a run that broke off says no time or values: the last ones stay)
  const { log, ...tick } = k;
  set({ mo: { ...tick, t: k.t ?? (same ? s.mo!.t : 0), values: k.values.length || !same ? k.values : s.mo!.values, paused: same ? s.mo!.paused && !k.done : false } });
  // (what its MCU blocks' chips said: their UART, a MicroPython program's prints and errors; a run
  // being started, its start not yet answered: kept until it is)
  if (log?.length && s.sim?.run?.id === k.id) set({ sim: { ...get().sim!, log: [...get().sim!.log, ...log] } });
  else if (log?.length) track.moEarlyLog = track.moEarlyLog.id === k.id ? { id: k.id, lines: [...track.moEarlyLog.lines, ...log] } : { id: k.id, lines: log };
  if (k.error && s.sim?.run?.id === k.id) set({ sim: { ...get().sim!, log: [...get().sim!.log, k.error] }, panel: "log" });
  const now = Date.now();
  if (k.done || now - moFetch > 250) (moFetch = now), void (async () => { if (k.done) while (moBusy) await new Promise((r) => setTimeout(r, 10)); await moRefetch(k.id); })();
}).catch(() => {});

// (what this window's start is doing: only while one is under way for the document on show)
void getCurrentWebviewWindow().listen<string>("mo:phase", ({ payload }) => {
  if (track.moStarting === track.docGen && useStart.getState().phase) startPhase(payload);
}).catch(() => {});

void getCurrentWebviewWindow().listen<string>("mo:log", ({ payload }) => {
  const s = get();
  if (s.sim && s.mo && !s.mo.done) set({ sim: { ...s.sim, log: [...s.sim.log, payload] }, ...(payload.startsWith("error:") && { panel: "log" as const }) });
}).catch(() => {});

/** A component's faceplate, open over the diagram in Real time (open: brought to the top). */
export const openFaceplate = (inst: string) => set({ faceplates: [...get().faceplates.filter((f) => f !== inst), inst] });
export const closeFaceplate = (inst: string) => set({ faceplates: get().faceplates.filter((f) => f !== inst) });

/** The run this window's diagram shows: its own, else the one it watches (Open instance), whose names
 *  are its parts' under `shownPrefix`; and whether to ask for its values as it goes (a watched run's
 *  pauses and end are not told here: asked as if it went). */
export const shownRun = (s: State) => (s.mo ? (s.mo.id === s.sim?.run?.id ? s.mo.id : null) : s.watch?.run ?? null);
export const shownPrefix = (s: State) => (s.mo ? "" : s.watch?.prefix ?? "");
export const shownGoing = (s: State) => (s.mo ? !s.mo.done && !s.mo.paused : s.watch?.run != null);

/** Open instance (Real time): component `inst`'s class `sym` in a window of its own, with the values
 *  inside it of the run shown here (its window's next runs too); open already: that window shows them
 *  from now on. A class not drawn in the diagram's folder (a library's): its faceplate here. A class of
 *  a file of the folder's that holds others too: its copy, as Open class opens it. */
export async function openInstance(inst: string, sym: string) {
  const s = get(), dir = await classDir(s.path);
  const path = await invoke<string | null>("mo_class_file", { name: sym, dir, libraries: s.libraries, scope: moScope(s.items) }).catch(() => null);
  const home = path && ((await originOf(path))?.file ?? path);
  if (!path || !home || !dir || path === s.path || !isModelicaDoc(path) || !home.startsWith(dir) || !/[\\/]/.test(home[dir.length] ?? "")) return openFaceplate(inst);
  const own = !s.watch || !!s.mo, watch: NonNullable<State["watch"]> = { run: shownRun(s), prefix: `${shownPrefix(s)}${inst}.`, from: own ? getCurrentWebviewWindow().label : s.watch!.from };
  const there = await invoke<string | null>("doc_window", { path, focus: true, claim: false }).catch(() => null);
  if (there) return void emitTo(there, "mo:watch", watch).catch(() => {});
  await invoke("new_window", { args: [path, "--watch", JSON.stringify(watch)] });
}
/** This window shows `watch`'s values (Open instance), in Real time's look. */
export function watchRun(watch: State["watch"]) {
  set({ watch });
  if (watch) setMoMode("realtime");
}
void getCurrentWebviewWindow().listen<State["watch"]>("mo:watch", ({ payload }) => watchRun(payload)).catch(() => {});
// (the watched window's next run: shown from its start; this window's own runs: told to its watchers)
void getCurrentWebviewWindow().listen<{ from: string; run: number }>("mo:run-of", ({ payload: p }) => {
  const w = get().watch;
  if (w && w.from === p.from && w.run !== p.run) set({ watch: { ...w, run: p.run } });
}).catch(() => {});
useS.subscribe((s, was) => void (s.mo && s.mo.id !== was.mo?.id && emit("mo:run-of", { from: getCurrentWebviewWindow().label, run: s.mo.id }).catch(() => {})));

/** A run's time as h:mm:ss.s (rounded once: 59.97 s is 0:01:00.0, not 0:00:60.0). */
export const clock = (t: number) => {
  const d = Math.round(t * 10);
  return `${Math.floor(d / 36000)}:${String(Math.floor(d / 600) % 60).padStart(2, "0")}:${((d % 600) / 10).toFixed(1).padStart(4, "0")}`;
};

/** The latest run's state now, kept as a snapshot named by its time. */
export async function moSnapshot() {
  const run = get().mo?.id;
  // (its MCU blocks' chips too, fabelica#18: their states beside the diagram, a written one's; an unwritten
  // one's, whose snapshots its folder's fabelica.json does not name, in the app's own folder)
  const snap = run == null ? null : await invoke<State["snapshots"][number]["snap"] | null>("mo_snapshot", { run, dir: get().path !== get().unwritten ? dirOf(get().path) : null });
  if (!snap || get().mo?.id !== run) return;
  const name = clock(snap.t);
  set({ snapshots: [...get().snapshots, { name: `Snapshot ${name}`, snap }] });
  saveProject("snapshots");
}

/** Switch a Modelica diagram's mode: what its runs are (to the StopTime as fast as it computes;
 *  or until stopped, in real time unless paced otherwise) and which panel is at hand. */
export function setMoMode(moMode: State["moMode"]) {
  const s = get();
  if (moMode === s.moMode) return;
  // (Simulate and Real time show the diagram; Design's own view, the Text view say, is kept
  // and given back when Design comes back)
  if (s.moMode === "design") set({ designView: s.view });
  if (s.view !== "diagram") void setView("diagram");
  if (moMode === "design" && s.designView !== "diagram") {
    const back = s.designView;
    // (after the mode is set: setView asks for Design's)
    queueMicrotask(() => void (get().moMode === "design" && setView(back)));
  }
  // (the next run is the mode's; one under way goes on at its pace, which stays on show)
  const stopped = !moRunning(s);
  set({
    moMode, tool: { k: "select" },
    ...(moMode === "simulate" && { endless: false, ...(stopped && { pace: 0 }), panel: s.panel === "signals" ? null : s.panel }),
    ...(moMode === "realtime" && { endless: true, ...(stopped && { pace: s.pace || 1 }), panel: s.sim?.signals?.length ? "signals" as const : s.panel }),
    ...(moMode === "design" && { panel: null }),
  });
}

export const moRunning = (s: { mo: State["mo"] }) => !!s.mo && !s.mo.done;
/** Stop this window's run; it is over when the core says so (or, said nothing, once stopped). */
export async function moStop() {
  const id = get().mo?.id;
  if (id == null) return;
  await invoke("mo_stop", { run: id });
  const mo = get().mo; // (its last tick may have come meanwhile)
  if (mo?.id === id && !mo.done) set({ mo: { ...mo, done: true, paused: false } });
}
export function moPause(paused: boolean) {
  const mo = get().mo;
  if (!mo || mo.done) return;
  set({ mo: { ...mo, paused } });
  void invoke("mo_pause", { paused, run: mo.id });
}
export function setPace(pace: number) {
  set({ pace });
  if (moRunning(get())) void invoke("mo_pace", { pace, run: get().mo!.id }); // (this window's run: another's keeps its own)
}
/** An input of the run under way (shown at once; the run takes it with its next step). */
/** Where forcing signal `conn` by hand acts: itself if it is where a signal connection goes (a
 *  component's input, the diagram's output); else every such end it feeds (a component's output,
 *  the diagram's input). None: it cannot be forced (in no signal connection of the run). */
export function forceTargets(s: Pick<State, "sim" | "items">, conn: string) {
  const ends = new Set((s.sim?.forces ?? []).map((f) => f[0]));
  if (ends.has(conn)) return [conn];
  return s.items.flatMap((it) => (it.t === "conn" && (it.a === conn || it.b === conn) ? [it.a === conn ? it.b : it.a] : [])).filter((e) => ends.has(e));
}
/** Signal `conn` forced by hand to `value` while the run goes (manual mode: what the model
 *  or the PLC says does not count), or released (null). */
export function moForce(conn: string, value: number | null) {
  const s = get(), to = forceTargets(s, conn);
  if (!s.mo || s.mo.done || !to.length || (value != null && !Number.isFinite(value))) return;
  void invoke("mo_force", { to, value, run: s.mo.id }).catch(() => {});
  const { [conn]: _, ...rest } = s.forced;
  set({ forced: value == null ? rest : { ...rest, [conn]: value } });
}
export function moSet(name: string, value: number) {
  const { mo, sim } = get(), k = sim?.signals?.findIndex((s) => s.name === name) ?? -1;
  if (!mo || mo.done || k < 0 || !Number.isFinite(value)) return;
  set({ mo: { ...mo, values: mo.values.map((v, j) => (j === k ? value : v)) } });
  void invoke("mo_set", { name, value, run: mo.id });
}
