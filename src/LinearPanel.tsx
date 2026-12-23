// Linear analysis of a Modelica diagram: the model linearized at an operating point (the run's
// state now, a snapshot, its start, or the steady state found from one) between its analysis
// points (u: an input perturbation, y: an output measurement, L: a loop opened there) and the
// inputs and outputs added here; then each channel's Bode diagram (a loop's margins and
// sensitivity peak), step response, Nyquist plot, poles and zeros, the modes (which states carry
// each), and the matrices to export. Several operating points overlaid.
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emitTo } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { ExternalLink, PanelLeftClose, PanelLeftOpen } from "lucide-react";
import { dirOf, fileName, useS } from "./store";
import { copyItems } from "./actions";
import { symKey } from "./geom";
import { Polar } from "./Nyquist";
import { initializeTheme } from "./lib/theme";
import { useSize } from "./lib/useSize";
import { cn } from "@/lib/utils";

export interface Mode { re: number; im: number; wn: number; zeta: number; tau: number | null; states: [string, number][] }
export interface Margins { gm_db: number | null; w_gm: number | null; pm_deg: number | null; w_pm: number | null; ms: number }
export interface Channel { input: number; output: number; zeros: [number, number][]; w: number[]; mag_db: number[]; phase_deg: number[]; re: number[]; im: number[]; t: number[]; step: number[]; dc_gain: number | null; margins: Margins | null; /** no effect at this point */ none: boolean }
export interface LinResult {
  label: string; t: number;
  lin: { a: number[][]; b: number[][]; c: number[][]; d: number[][]; states: string[]; inputs: string[]; outputs: string[] };
  analysis: { modes: Mode[]; channels: Channel[]; notes: string[] };
  /** the largest |ẋ| at the point and whose: ~0 a steady state */
  dx: number; dx_state: string;
  /** the snapshot's states the model did not take (its own start values there) */
  unset: string[];
  /** the inputs' and outputs' values at the point */
  u0?: number[]; y0?: number[];
  /** the states' values at the point, by name */
  x0?: [string, number][];
}
export interface LinRun extends LinResult { id: number; shown: boolean }

const TABS = ["Bode", "Step", "Nyquist", "Poles & zeros", "Modes", "Matrices"] as const;
const color = (k: number) => `var(--series-${(k % 8) + 1})`;
const fmt = (v: number, d = 3) => (!Number.isFinite(v) ? "–" : v !== 0 && (Math.abs(v) < 1e-3 || Math.abs(v) >= 1e5) ? v.toExponential(d - 1) : String(Number(v.toPrecision(d))));
let ids = 1;

/** What a document sends its linear analysis's window: its diagram, where it is, its run and snapshots,
 *  its signals; the first time also the analysis so far (the window keeps it from then on). */
interface LinearState {
  items: ReturnType<typeof useS.getState>["items"]; path: string | null; libraries: string[];
  mo: ReturnType<typeof useS.getState>["mo"]; snapshots: ReturnType<typeof useS.getState>["snapshots"];
  units?: Record<string, string>; signals?: { name: string; input: boolean; boolean: boolean }[];
  linear?: ReturnType<typeof useS.getState>["linear"];
}
const stateOf = (withLinear: boolean): LinearState => {
  const s = useS.getState();
  return { items: s.items, path: s.path, libraries: s.libraries, mo: s.mo, snapshots: s.snapshots, units: s.sim?.units, signals: s.sim?.signals, ...(withLinear && { linear: s.linear }) };
};

/** The document's side of its linear analysis's window: whether it is out; sent what it shows as
 *  that changes (not the run's every tick: its id and end); closed, the analysis comes back here. */
export function useLinearOut() {
  const [out, setOut] = useState(false);
  useEffect(() => {
    const me = getCurrentWebviewWindow(), to = `linear-${me.label}`;
    const hello = me.listen<string>("linear:hello", ({ payload }) => payload === to && (setOut(true), void emitTo(to, "linear:state", stateOf(true))));
    const closed = me.listen<{ from: string; linear: LinearState["linear"] }>("linear:closed", ({ payload }) => {
      if (payload.from !== to) return;
      setOut(false);
      if (payload.linear) useS.setState({ linear: payload.linear });
    });
    return () => void Promise.all([hello, closed]).then((fs) => fs.forEach((f) => f()));
  }, []);
  useEffect(() => {
    if (!out) return;
    const to = `linear-${getCurrentWebviewWindow().label}`;
    let last: unknown[] = [];
    return useS.subscribe((x) => {
      const now = [x.items, x.path, x.libraries, x.mo?.id, x.mo?.done, x.snapshots, x.sim?.units, x.sim?.signals];
      if (now.some((v, k) => v !== last[k])) (last = now), void emitTo(to, "linear:state", stateOf(false));
    });
  }, [out]);
  return out;
}

/** The linear analysis in a window of its own: what its document sends it, the whole window its own. */
export function LinearWindow({ parent }: { parent: string }) {
  const path = useS((s) => s.path);
  useEffect(() => {
    initializeTheme();
    const me = getCurrentWindow().label;
    const un = getCurrentWebviewWindow().listen<LinearState>("linear:state", ({ payload: p }) => {
      useS.setState((s) => ({ items: p.items, path: p.path, libraries: p.libraries, mo: p.mo, snapshots: p.snapshots, sim: s.sim ? { ...s.sim, units: p.units, signals: p.signals } : ({ units: p.units, signals: p.signals } as never), ...(p.linear && { linear: p.linear }) }));
    });
    void un.then(() => emitTo(parent, "linear:hello", me));
    // (closed: its analysis back to its document)
    const closing = getCurrentWindow().onCloseRequested(() => void emitTo(parent, "linear:closed", { from: me, linear: useS.getState().linear }));
    return () => {
      void un.then((f) => f());
      void closing.then((f) => f());
    };
  }, [parent]);
  useEffect(() => void getCurrentWindow().setTitle(`${path ? fileName(path) : "fabelica"} — linear analysis`), [path]);
  return <div className="h-screen bg-surface-panel p-3 text-text"><LinearPanel detached /></div>;
}

export function LinearPanel({ detached }: { detached?: boolean } = {}) {
  const { runs, inputs, outputs } = useS((s) => s.linear);
  const items = useS((s) => s.items), mo = useS((s) => s.mo), path = useS((s) => s.path), libraries = useS((s) => s.libraries), snapshots = useS((s) => s.snapshots);
  const units = useS((s) => s.sim?.units), signals = useS((s) => s.sim?.signals);
  const [tab, setTab] = useState<(typeof TABS)[number]>("Bode");
  const [busy, setBusy] = useState(""), [error, setError] = useState(""), [info, setInfo] = useState("");
  const [pair, setPair] = useState<[string, string] | null>(null);
  type Lin = ReturnType<typeof useS.getState>["linear"];
  const set = (f: (l: Lin) => Partial<Lin>) => useS.setState((s) => ({ linear: { ...s.linear, ...f(s.linear) } }));
  const points = items.flatMap((it) => (it.t === "conn" && it.ap ? [it] : []));
  const shown = runs.filter((r) => r.shown);
  const ref = shown[0] ?? runs[0];
  // (the channel: by names, so the overlaid operating points show the same one)
  const pairs = ref ? ref.lin.inputs.flatMap((u) => ref.lin.outputs.map((y) => [u, y] as [string, string])) : [];
  const cur = pair && pairs.some((p) => p[0] === pair[0] && p[1] === pair[1]) ? pair : pairs[0] ?? null;
  const chan = (r: LinRun) => {
    if (!cur) return undefined;
    const i = r.lin.inputs.indexOf(cur[0]), o = r.lin.outputs.indexOf(cur[1]);
    return r.analysis.channels.find((c) => c.input === i && c.output === o);
  };
  const linearize = async (how: "now" | "start" | "trim-now" | "trim-start" | number) => {
    setError("");
    setBusy("linearizing…");
    try {
      // (the operating point: the run's state now, a snapshot taken, or the model's start)
      const now = how === "now" || how === "trim-now";
      const op = typeof how === "number" ? snapshots[how]?.snap : now && mo ? await invoke<{ t: number; values: [string, number][] } | null>("mo_snapshot", { run: mo.id, chips: false }) : null;
      if (now && !op) throw new Error("no run to linearize: start one (Real time or Simulate) and drive it where you want it");
      const r = await invoke<LinResult>("mo_linearize", { items, dir: dirOf(path), libraries, op, trim: how === "trim-now" || how === "trim-start", inputs, outputs });
      const label = typeof how === "number" ? `${snapshots[how].name} · ${r.label}` : r.label;
      set((l) => ({ runs: [...l.runs, { ...r, label, id: ids++, shown: true }].slice(-8) }));
    } catch (e) {
      setError(String(e));
    }
    setBusy("");
  };
  // (a LinearMPC of the channel, its model this linearization: to the clipboard, pasted into a diagram)
  const linearMpc = async () => {
    if (!ref || !cur) return;
    // (a loop's channel, L to L: its output the controller's own, through it; not a plant to control)
    if (/\(L\)$/.test(cur[1])) {
      setInfo("");
      return setError(`${cur[1]} is the loop's own point: this channel runs through the controller back to its output. Choose the channel to the variable the MPC is to control (→ the level, a y point), then click LinearMPC.`);
    }
    const i = ref.lin.inputs.indexOf(cur[0]), o = ref.lin.outputs.indexOf(cur[1]);
    setError("");
    try {
      const [mods, kept, notes] = await invoke<[string, string[], string[]]>("mo_linear_mpc", { lin: ref.lin, input: i, output: o, u0: ref.u0?.[i] ?? 0, y0: ref.y0?.[o] ?? 0 });
      await copyItems([{ t: "sym", sym: "Fabelica.Automation.Predictive.LinearMPC", x: 0, y: 0, rot: "R0", attrs: { InstName: "lmpc", Modifiers: mods, MoScale: "1.6 1" } }]);
      setInfo([`A LinearMPC of ${cur[1]} by ${cur[0]}, its model linearized at ${ref.label} (its states: ${kept.join(", ")}), copied: paste it into the diagram (⌘V) and connect it.`, ...notes].join(" "));
    } catch (e) {
      setError(String(e));
    }
  };
  // (a state feedback of the channel's input, LQR over all the states: a block's expression to the clipboard)
  const stateFeedback = async () => {
    if (!ref || !cur) return;
    // (a loop's input, the loop opened at its point: no plant input a block drives)
    if (/\(L\)$/.test(cur[0])) {
      setInfo("");
      return setError(`${cur[0]} is the loop opened at its point, no input of the plant: choose a channel from an input the feedback is to drive (a force, a valve's opening), then click State feedback.`);
    }
    const i = ref.lin.inputs.indexOf(cur[0]);
    setError("");
    try {
      const [expr, notes] = await invoke<[string, string[]]>("mo_state_feedback", { lin: ref.lin, input: i, x0: ref.x0 ?? [], u0: ref.u0?.[i] ?? 0 });
      await copyItems([{ t: "sym", sym: "Modelica.Blocks.Sources.RealExpression", x: 0, y: 0, rot: "R0", attrs: { InstName: "stateFeedback", Modifiers: `y = ${expr}`, MoScale: "3.5 1" } }]);
      setInfo([`A state feedback of ${cur[0]} (LQR: its states ${ref.lin.states.join(", ")} each weighed 1, the input 1), linearized at ${ref.label}, copied: paste it into the diagram (⌘V) and ${cur[0].includes(".") ? `connect it to ${cur[0]}` : `add it to ${cur[0]}, an input of the diagram's own: an Add block, the feedback and ${cur[0]} into it, its sum where ${cur[0]} went`}.`, ...notes].join(" "));
    } catch (e) {
      setError(String(e));
    }
  };
  const [addIn, setAddIn] = useState(""), [addOut, setAddOut] = useState("");
  const [side, setSide] = useState(true);
  const area = useRef<HTMLDivElement>(null), size = useSize(area);
  // (the diagram's own inputs, and its parts' Real inputs left open: `v102.Position`)
  const lib = useS((s) => s.lib);
  const wiredEnds = new Set(items.flatMap((it) => (it.t === "conn" ? [it.a, it.b] : [])));
  const candidatesIn = [...(signals ?? []).filter((g) => g.input && !g.boolean).map((g) => g.name), ...items.flatMap((it) => {
    if (it.t !== "sym" || !it.attrs.InstName) return [];
    const def = lib[symKey(it.sym)];
    return (def?.pins ?? []).filter((p) => p.dir === "in" && p.domain === "real" && !p.dim && p.name && !wiredEnds.has(`${it.attrs.InstName}.${p.name}`)).map((p) => `${it.attrs.InstName}.${p.name}`);
  })];
  const candidatesOut = Object.keys(units ?? {}).sort();
  return (
    <div className="flex h-full min-h-0 gap-3 font-sans text-xs">
      {/* (room on the right for a scroll bar macOS lays over the content: the × buttons beside it, not under it) */}
      {side && <div className="flex w-[17rem] shrink-0 flex-col gap-2 overflow-auto pr-3">
        <div>
          <div className="mb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase">Linearize at</div>
          <div className="flex flex-wrap gap-1">
            <button type="button" disabled={!!busy || !mo} onClick={() => void linearize("now")} title="The run's state now: drive the plant in Real time where you want it, then linearize there" className={BTN}>the run's state now</button>
            <button type="button" disabled={!!busy} onClick={() => void linearize("start")} title="The model's start values" className={BTN}>its start</button>
            <button type="button" disabled={!!busy} onClick={() => void linearize(mo ? "trim-now" : "trim-start")} title={`The steady state (all derivatives 0, the inputs held), searched from ${mo ? "the run's state now" : "its start"}`} className={BTN}>steady state</button>
            {snapshots.map((s, k) => <button key={k} type="button" disabled={!!busy} onClick={() => void linearize(k)} title={`Snapshot at ${fmt(s.snap.t)} s`} className={BTN}>{s.name}</button>)}
          </div>
          {busy && <div className="mt-1 text-2xs text-text-tertiary">{busy}</div>}
          {error && <div className="mt-1 text-2xs whitespace-pre-wrap text-status-danger">{error}</div>}
        </div>
        <div>
          <div className="mb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase">Inputs and outputs</div>
          {!points.length && !inputs.length && !outputs.length && <p className="text-2xs leading-relaxed text-text-tertiary">Right-click a signal's connection: an analysis point (u, y or L, the loop opened there). Or add an input the diagram leaves open and any variable as an output here.</p>}
          {points.map((c, k) => <div key={k} className="flex items-center gap-1.5 font-mono"><Badge ap={c.ap!} />{c.a} → {c.b}</div>)}
          {inputs.map((n) => <div key={`i${n}`} className="flex items-center gap-1.5 font-mono"><Badge ap="in" />{n}<button type="button" aria-label={`Remove input ${n}`} className="ml-auto text-text-tertiary hover:text-text-strong" onClick={() => set((l) => ({ inputs: l.inputs.filter((x) => x !== n) }))}>×</button></div>)}
          {outputs.map((n) => <div key={`o${n}`} className="flex items-center gap-1.5 font-mono"><Badge ap="out" />{n}<button type="button" aria-label={`Remove output ${n}`} className="ml-auto text-text-tertiary hover:text-text-strong" onClick={() => set((l) => ({ outputs: l.outputs.filter((x) => x !== n) }))}>×</button></div>)}
          <form className="mt-1 flex gap-1" onSubmit={(e) => (e.preventDefault(), addIn.trim() && set((l) => ({ inputs: [...new Set([...l.inputs, addIn.trim()])] })), setAddIn(""))}>
            <input list="lin-in" aria-label="Add an input" placeholder="+ input (an open one)" value={addIn} onChange={(e) => setAddIn(e.target.value)} className={FIELD} spellCheck={false} />
            <datalist id="lin-in">{candidatesIn.map((n) => <option key={n} value={n} />)}</datalist>
          </form>
          <form className="mt-1 flex gap-1" onSubmit={(e) => (e.preventDefault(), addOut.trim() && set((l) => ({ outputs: [...new Set([...l.outputs, addOut.trim()])] })), setAddOut(""))}>
            <input list="lin-out" aria-label="Add an output" placeholder="+ output (any variable)" value={addOut} onChange={(e) => setAddOut(e.target.value)} className={FIELD} spellCheck={false} />
            <datalist id="lin-out">{candidatesOut.map((n) => <option key={n} value={n} />)}</datalist>
          </form>
        </div>
        {runs.length > 0 && (
          <div>
            <div className="mb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase">Operating points</div>
            {runs.map((r, k) => (
              <div key={r.id} className="flex items-start gap-1.5 py-0.5">
                <input type="checkbox" aria-label={`Show ${r.label}`} checked={r.shown} onChange={() => set((l) => ({ runs: l.runs.map((x) => (x.id === r.id ? { ...x, shown: !x.shown } : x)) }))} className="mt-0.5" />
                <span className="mt-1 inline-block h-0.5 w-3 shrink-0" style={{ background: color(k) }} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate" title={r.label}>{r.label}</span>
                  <span className={cn("block text-2xs", r.dx > 1e-6 * Math.max(1, ...r.lin.a.flat().map(Math.abs)) ? "text-status-warning" : "text-text-tertiary")}>
                    {r.lin.states.length} states · {r.dx > 1e-9 ? `not steady: |dx/dt| ${fmt(r.dx)} (${r.dx_state})` : "steady"}
                  </span>
                  {r.unset.length > 0 && <span className="block text-2xs text-status-warning" title={r.unset.join(", ")}>{r.unset.length} states at their start values</span>}
                </span>
                <button type="button" aria-label={`Remove ${r.label}`} className="text-text-tertiary hover:text-text-strong" onClick={() => set((l) => ({ runs: l.runs.filter((x) => x.id !== r.id) }))}>×</button>
              </div>
            ))}
          </div>
        )}
      </div>}
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex flex-wrap items-center gap-2 border-b border-border pb-1">
          <button type="button" aria-label={side ? "Hide the side column" : "Show the side column"} title={side ? "Hide the side column: the charts get its room" : "Show the side column"} onClick={() => setSide(!side)} className="grid h-6 w-6 place-items-center rounded-control text-text-tertiary hover:bg-surface-hover hover:text-text-strong">
            {side ? <PanelLeftClose className="h-3.5 w-3.5" /> : <PanelLeftOpen className="h-3.5 w-3.5" />}
          </button>
          <div role="tablist" className="flex">
            {TABS.map((t) => <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)} className={cn("h-6 border-b-2 px-2", tab === t ? "border-selection text-text-strong" : "border-transparent text-text-secondary hover:text-text-strong")}>{t}</button>)}
          </div>
          {pairs.length > 0 && tab !== "Modes" && tab !== "Matrices" && (
            <select aria-label="Channel" value={cur ? `${cur[0]}\u0000${cur[1]}` : ""} onChange={(e) => setPair(e.target.value.split("\u0000") as [string, string])} className="ml-auto h-6 max-w-[24rem] rounded-control border border-border-control bg-surface-panel px-1 font-mono text-2xs">
              {pairs.map(([u, y]) => <option key={`${u}\u0000${y}`} value={`${u}\u0000${y}`}>{u} → {y}</option>)}
            </select>
          )}
          {pairs.length > 0 && tab !== "Modes" && tab !== "Matrices" && (
            <button type="button" className={BTN} title="A LinearMPC of this channel, its model this linearization (the states between its input and output, its operating point): copied, to paste into a diagram (⌘V)" onClick={() => void linearMpc()}>LinearMPC</button>
          )}
          {pairs.length > 0 && tab !== "Modes" && tab !== "Matrices" && (
            <button type="button" className={BTN} title="A state feedback of this channel's input over all the model's states (LQR, its operating point this linearization's): a block's expression, copied, to paste into a diagram (⌘V) and connect to the input" onClick={() => void stateFeedback()}>State feedback</button>
          )}
          {!detached && (
            <button type="button" title="The linear analysis in a window of its own (its charts get the room; closed, it comes back here)" onClick={() => void invoke("linear_window", { title: `${path ? fileName(path) : "fabelica"} — linear analysis` })}
              className={cn("flex h-6 items-center gap-1 rounded-control px-1.5 text-2xs text-text-secondary hover:bg-surface-hover hover:text-text-strong", !(pairs.length > 0 && tab !== "Modes" && tab !== "Matrices") && "ml-auto")}>
              <ExternalLink className="h-3.5 w-3.5" />own window
            </button>
          )}
        </div>
        <div ref={area} className="min-h-0 flex-1 overflow-auto pt-1">
          {/* (above the chart: the LinearMPC's copy said where it is seen) */}
          {info && <p className="mb-1 text-2xs text-text-secondary">{info}</p>}
          {!ref ? <p className="text-text-tertiary">Linearize at an operating point (left): the diagram's analysis points and the inputs and outputs added there are its inputs and outputs.</p>
            : tab === "Bode" ? <Bode runs={shown.map((r) => ({ r, c: chan(r) }))} size={size} />
            : tab === "Step" ? <Step runs={shown.map((r) => ({ r, c: chan(r) }))} size={size} />
            : tab === "Nyquist" ? <NyquistOf runs={shown.map((r) => ({ r, c: chan(r) }))} size={size} />
            : tab === "Poles & zeros" ? <PoleZeroOf runs={shown.map((r) => ({ r, c: chan(r) }))} size={size} />
            : tab === "Modes" ? <Modes r={ref} />
            : <Matrices r={ref} />}
          {ref?.analysis.notes.map((n) => <p key={n} className="text-2xs text-status-warning">{n}</p>)}
        </div>
      </div>
    </div>
  );
}

const BTN = "h-6 rounded-control border border-border-control bg-surface-panel px-2 text-2xs text-text hover:bg-surface-hover disabled:opacity-40";
const FIELD = "h-6 w-full min-w-0 rounded-control border border-border-control bg-surface-panel px-1.5 font-mono text-2xs text-text";

/** An analysis point's badge, as on the diagram's connection. */
export function Badge({ ap }: { ap: "in" | "out" | "loop" }) {
  return <span className="grid h-3.5 w-3.5 shrink-0 place-items-center rounded-full border text-[8px] font-bold" style={{ borderColor: "var(--series-2)", color: "var(--series-2)" }}>{ap === "in" ? "u" : ap === "out" ? "y" : "L"}</span>;
}

type Shown = { r: LinRun; c: Channel | undefined }[];

/** Axes of a chart: x linear or logarithmic (decades), y linear; its curves in their colors. */
export function Chart({ curves, logx, xLabel, yLabel, w = 640, h = 150, marks = [], yZero }: { curves: { k: number; x: number[]; y: number[]; dash?: boolean }[]; logx?: boolean; xLabel: string; yLabel: string; w?: number; h?: number; marks?: { x: number; y: number; label: string }[]; yZero?: boolean }) {
  const [W, L, B, T, R] = [Math.max(240, w), 52, 22, 16, 10];
  h = Math.max(90, h);
  const xs = curves.flatMap((c) => c.x).filter((v) => Number.isFinite(v) && (!logx || v > 0)), ys = curves.flatMap((c) => c.y).filter(Number.isFinite);
  if (!xs.length || !ys.length) return <p className="text-text-tertiary">nothing to draw</p>;
  const tx = (v: number) => (logx ? Math.log10(v) : v);
  let [x0, x1] = [Math.min(...xs.map(tx)), Math.max(...xs.map(tx))], [y0, y1] = [Math.min(...ys, ...(yZero ? [0] : [])), Math.max(...ys, ...(yZero ? [0] : []))];
  if (x1 - x0 < 1e-12) x1 = x0 + 1;
  if (!(y1 - y0 >= Math.max(1e-12, 1e-9 * Math.max(Math.abs(y0), Math.abs(y1))))) (y0 -= 1), (y1 += 1); // (flat, or flat to a double's digits: ticks could not tell its ends apart)
  const pad = (y1 - y0) * 0.05;
  [y0, y1] = [y0 - pad, y1 + pad];
  const px = (v: number) => L + ((tx(v) - x0) / (x1 - x0)) * (W - L - R), py = (v: number) => h - B - ((v - y0) / (y1 - y0)) * (h - B - T);
  const step = ((s) => [1, 2, 5, 10].map((m) => m * 10 ** Math.floor(Math.log10(s))).find((v) => v >= s) ?? s)((y1 - y0) / 5);
  const yt: number[] = [];
  // (by their count: a step added to a large value may not change it, and such a loop never ends)
  for (let k = 0, v = Math.ceil(y0 / step) * step; k < 100 && v + k * step <= y1; k++) yt.push(Math.abs(v + k * step) < step * 1e-9 ? 0 : v + k * step);
  const xt: number[] = [];
  if (logx) for (let d = Math.ceil(x0); d <= Math.floor(x1); d++) xt.push(10 ** d);
  else { const s = ((s0) => [1, 2, 5, 10].map((m) => m * 10 ** Math.floor(Math.log10(s0))).find((v) => v >= s0) ?? s0)((x1 - x0) / 6); for (let k = 0, v = Math.ceil(x0 / s) * s; k < 100 && v + k * s <= x1; k++) xt.push(v + k * s); }
  return (
    <svg viewBox={`0 0 ${W} ${h}`} width={W} height={h} className="block" role="img" aria-label={`${yLabel} over ${xLabel}`}>
      <g stroke="var(--border-control)" strokeWidth={0.6}>
        {yt.map((v) => <line key={`y${v}`} x1={L} x2={W - R} y1={py(v)} y2={py(v)} strokeDasharray={v === 0 ? undefined : "2 3"} />)}
        {xt.map((v) => <line key={`x${v}`} y1={T} y2={h - B} x1={px(v)} x2={px(v)} strokeDasharray="2 3" />)}
      </g>
      <g className="fill-[var(--text-tertiary)]" fontSize={9}>
        {yt.map((v) => <text key={`y${v}`} x={L - 4} y={py(v) + 3} textAnchor="end">{fmt(v)}</text>)}
        {xt.map((v, k) => <text key={`x${v}`} x={px(v)} y={h - B + 11} textAnchor={k === xt.length - 1 && px(v) > W - R - 20 ? "end" : "middle"}>{logx && (v < 1e-3 || v >= 1e4) ? `1e${Math.round(Math.log10(v))}` : fmt(v)}</text>)}
        <text x={W - R} y={h - 2} textAnchor="end">{xLabel}</text>
        <text x={L} y={10}>{yLabel}</text>
      </g>
      {curves.map((c, j) => (
        <polyline key={j} fill="none" stroke={color(c.k)} strokeWidth={1.5} strokeDasharray={c.dash ? "4 3" : undefined} strokeLinejoin="round"
          points={c.x.map((x, i) => (Number.isFinite(x) && Number.isFinite(c.y[i]) && (!logx || x > 0) ? `${px(x).toFixed(1)},${py(c.y[i]).toFixed(1)}` : "")).filter(Boolean).join(" ")} />
      ))}
      {/* (a mark near the right edge: its label to its left, not cut off) */}
      {marks.map((m, j) => { const left = px(m.x) > W - R - 90; return <g key={j}><circle cx={px(m.x)} cy={py(m.y)} r={3} fill="var(--surface-panel)" stroke="var(--text-strong)" /><text x={px(m.x) + (left ? -5 : 5)} y={py(m.y) - 4} textAnchor={left ? "end" : "start"} fontSize={9} className="fill-[var(--text-secondary)]">{m.label}</text></g>; })}
    </svg>
  );
}

/** A channel without effect at its point, named (not drawn): a valve at its stop, a drive at its end. */
function Nothing({ runs }: { runs: Shown }) {
  const none = runs.filter((x) => x.c?.none);
  if (!none.length) return null;
  const moving = none.find((x) => x.r.dx > 1e-9);
  return (
    <p className="mb-1 text-2xs text-status-warning">
      {none.map((x) => x.r.label).join(", ")}: no effect at this operating point, its response is 0.{" "}
      {moving
        ? `It is no steady state: ${moving.r.dx_state} still moves, and a drive travelling at its full rate or a valve running to its stop passes no small change on. Click steady state, or let the run settle in Real time and linearize there.`
        : "An actuator is at its stop or end position, or a limit is reached."}
    </p>
  );
}

type Size = { w: number; h: number };
/** The charts' room: the area less the lines of text above them. */
const room = (s: Size, lines: number) => ({ w: s.w - 4, h: s.h - 8 - lines * 18 });

function Bode({ runs, size }: { runs: Shown; size: Size }) {
  const cs = runs.map((x, k) => ({ ...x, k })).filter((x) => x.c && !x.c.none);
  return (
    <div>
      <Nothing runs={runs} />
      {cs.map(({ r, c, k }) => c?.margins && (
        <p key={r.id} className="mb-1 font-mono text-2xs" style={{ color: color(k) }}>
          {`loop: gain margin ${c.margins.gm_db == null ? "∞" : `${fmt(c.margins.gm_db)} dB at ${fmt(c.margins.w_gm!)} rad/s`} · phase margin ${c.margins.pm_deg == null ? "∞" : `${fmt(c.margins.pm_deg)}° at ${fmt(c.margins.w_pm!)} rad/s`} · Ms ${fmt(c.margins.ms)}${c.margins.ms > 2 ? " (> 2: little robustness)" : ""}`}
        </p>
      ))}
      {((r) => {
        // (a low, wide room, the panel's: magnitude and phase side by side; else one above the other)
        const beside = r.h < 300 && r.w > 760, [w, h] = beside ? [r.w / 2 - 4, r.h] : [r.w, r.h / 2];
        return (
          <div className={beside ? "flex gap-2" : undefined}>
            <Chart logx w={w} h={h} xLabel="ω in rad/s" yLabel="magnitude in dB" curves={cs.map(({ c, k }) => ({ k, x: c!.w, y: c!.mag_db }))}
              marks={cs.flatMap(({ c }) => (c?.margins?.w_pm ? [{ x: c.margins.w_pm, y: 0, label: "0 dB" }] : []))} />
            <Chart logx w={w} h={h} xLabel="ω in rad/s" yLabel="phase in °" curves={cs.map(({ c, k }) => ({ k, x: c!.w, y: c!.phase_deg }))} />
          </div>
        );
      })(room(size, cs.filter((x) => x.c?.margins).length + runs.filter((x) => x.c?.none).length))}
    </div>
  );
}

function Step({ runs, size }: { runs: Shown; size: Size }) {
  const cs = runs.map((x, k) => ({ ...x, k })).filter((x) => x.c && !x.c.none);
  return (
    <div>
      <Nothing runs={runs} />
      <p className="mb-1 text-2xs text-text-tertiary">The linear model's response to a unit step of the input, as a deviation from the operating point{cs[0]?.c?.dc_gain != null ? `; steady gain ${fmt(cs[0].c!.dc_gain!)}` : ""}.</p>
      <Chart xLabel="t in s" yLabel="Δy" {...room(size, 1 + runs.filter((x) => x.c?.none).length)} yZero curves={cs.map(({ c, k }) => ({ k, x: c!.t, y: c!.step }))} />
    </div>
  );
}

function NyquistOf({ runs, size }: { runs: Shown; size: Size }) {
  const cs = runs.map((x, k) => ({ ...x, k })).filter((x) => x.c && !x.c.none);
  if (!cs.length) return null;
  return (
    <div style={{ height: Math.max(160, size.h - 8) }}>
      <Polar mode="nyquist" freqs={cs[0].c!.w.map((w) => w / (2 * Math.PI))} onHover={() => {}} others={[]}
        curves={cs.map(({ r, c, k }) => ({ label: r.label, slot: k, x: c!.re, y: c!.im }))} />
    </div>
  );
}

function PoleZeroOf({ runs, size }: { runs: Shown; size: Size }) {
  const all = runs.map((x, k) => ({ ...x, k }));
  const pts = all.flatMap(({ r, c }) => [...r.analysis.modes.flatMap((m) => [[m.re, m.im], [m.re, -m.im]]), ...(c?.zeros ?? [])]);
  if (!pts.length) return <p className="text-text-tertiary">no poles</p>;
  const { w: W, h: H } = ((r) => ({ w: Math.max(240, r.w), h: Math.max(120, r.h) }))(room(size, 1));
  const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
  const span = Math.max(1e-12, Math.max(...xs, 0) - Math.min(...xs, 0), 2 * Math.max(...ys.map(Math.abs)));
  const x0 = Math.min(...xs, 0) - span * 0.08, x1 = Math.max(...xs, 0) + span * 0.08, yh = Math.max(Math.max(...ys.map(Math.abs)), span * 0.15) * 1.15;
  const px = (v: number) => 40 + ((v - x0) / (x1 - x0)) * (W - 50), py = (v: number) => H / 2 - (v / yh) * (H / 2 - 12);
  return (
    <div>
      <p className="mb-1 text-2xs text-text-tertiary">× the poles (all of the model), ○ the channel's zeros; left of the axis: stable.</p>
      <svg viewBox={`0 0 ${W} ${H}`} width={W} height={H} className="block" role="img" aria-label="poles and zeros">
        <g stroke="var(--border-control)"><line x1={40} x2={W - 10} y1={py(0)} y2={py(0)} /><line x1={px(0)} x2={px(0)} y1={6} y2={H - 6} /></g>
        <g className="fill-[var(--text-tertiary)]" fontSize={9}><text x={42} y={py(0) - 3}>{fmt(x0)}</text><text x={W - 12} y={py(0) - 3} textAnchor="end">{fmt(x1)}</text><text x={px(0) + 3} y={14}>j{fmt(yh)}</text></g>
        {all.map(({ r, c, k }) => (
          <g key={r.id} stroke={color(k)} strokeWidth={1.6} fill="none">
            {r.analysis.modes.flatMap((m, j) => (m.im ? [[m.re, m.im], [m.re, -m.im]] : [[m.re, 0]]).map(([x, y], s) => <path key={`${j}-${s}`} d={`M${px(x) - 4} ${py(y) - 4}l8 8m0 -8l-8 8`}><title>{`${fmt(x)} ${y >= 0 ? "+" : "−"} j${fmt(Math.abs(y))}`}</title></path>))}
            {(c?.zeros ?? []).map(([x, y], j) => <circle key={`z${j}`} cx={px(x)} cy={py(y)} r={4}><title>{`zero ${fmt(x)} ${y >= 0 ? "+" : "−"} j${fmt(Math.abs(y))}`}</title></circle>)}
          </g>
        ))}
      </svg>
    </div>
  );
}

function Modes({ r }: { r: LinRun }) {
  return (
    <table className="w-full text-2xs">
      <thead className="text-left text-text-tertiary"><tr><th className="pr-3 font-normal">pole</th><th className="pr-3 font-normal">ω₀ rad/s</th><th className="pr-3 font-normal">f₀ Hz</th><th className="pr-3 font-normal">ζ</th><th className="pr-3 font-normal">τ s</th><th className="font-normal">carried by (participation)</th></tr></thead>
      <tbody className="font-mono">
        {r.analysis.modes.map((m, k) => (
          <tr key={k} className={cn("align-top", m.re > 0 && "text-status-danger")}>
            <td className="pr-3">{fmt(m.re)}{m.im ? ` ± j${fmt(m.im)}` : ""}</td>
            <td className="pr-3">{fmt(m.wn)}</td>
            <td className="pr-3">{fmt(m.wn / (2 * Math.PI))}</td>
            <td className="pr-3">{fmt(m.zeta)}</td>
            <td className="pr-3">{m.tau == null ? "–" : fmt(m.tau)}</td>
            <td>{m.states.map(([s, p]) => <span key={s} className="mr-2 inline-flex items-center gap-1"><span className="inline-block h-1.5 bg-[var(--series-1)]" style={{ width: `${Math.max(2, p * 28)}px` }} />{s}</span>)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** A matrix as code: MATLAB's `[1 2; 3 4]`, Python's `[[1, 2], [3, 4]]`, Modelica's `[1, 2; 3, 4]`. */
const mtx = (m: number[][], row: string, col: string, open: string, close: string, ro = "", rc = "") => `${open}${m.map((r) => `${ro}${r.map((v) => String(v)).join(col)}${rc}`).join(row)}${close}`;
const names = (ns: string[], q = "'") => ns.map((n) => `${q}${n}${q}`).join(", ");
function exportAs(r: LinRun, how: "matlab" | "python" | "modelica") {
  const { a, b, c, d, states, inputs, outputs } = r.lin;
  const f = (m: number[][], rows: number, cols: number) => (m.length ? m : Array.from({ length: rows }, () => Array(cols).fill(0)));
  const [A, B, C, D] = [f(a, 0, 0), f(b, states.length, inputs.length), f(c, outputs.length, states.length), f(d, outputs.length, inputs.length)];
  if (how === "matlab") return `% ${r.label}\nA = ${mtx(A, "; ", " ", "[", "]")};\nB = ${mtx(B, "; ", " ", "[", "]")};\nC = ${mtx(C, "; ", " ", "[", "]")};\nD = ${mtx(D, "; ", " ", "[", "]")};\nsys = ss(A, B, C, D, 'StateName', {${names(states)}}, 'InputName', {${names(inputs)}}, 'OutputName', {${names(outputs)}});\n`;
  if (how === "python") return `# ${r.label}\nimport control\nA = ${mtx(A, ", ", ", ", "[", "]", "[", "]")}\nB = ${mtx(B, ", ", ", ", "[", "]", "[", "]")}\nC = ${mtx(C, ", ", ", ", "[", "]", "[", "]")}\nD = ${mtx(D, ", ", ", ", "[", "]", "[", "]")}\nsys = control.ss(A, B, C, D, states=[${names(states)}], inputs=[${names(inputs)}], outputs=[${names(outputs)}])\n`;
  return `// ${r.label}\nModelica_LinearSystems2.StateSpace ss(\n  A = ${mtx(A, "; ", ", ", "[", "]")},\n  B = ${mtx(B, "; ", ", ", "[", "]")},\n  C = ${mtx(C, "; ", ", ", "[", "]")},\n  D = ${mtx(D, "; ", ", ", "[", "]")},\n  xNames = {${names(states, '"')}}, uNames = {${names(inputs, '"')}}, yNames = {${names(outputs, '"')}});\n`;
}

function Matrices({ r }: { r: LinRun }) {
  const [copied, setCopied] = useState("");
  const copy = (how: "matlab" | "python" | "modelica") => void navigator.clipboard.writeText(exportAs(r, how)).then(() => setCopied(how), () => setCopied(""));
  const block = (title: string, m: number[][], rows: string[], cols: string[]) => (
    <div className="mb-2">
      <div className="text-2xs font-medium text-text-secondary">{title}</div>
      <div className="overflow-auto">
        <table className="text-2xs">
          <thead><tr><th />{cols.map((c) => <th key={c} className="px-1 text-right font-normal whitespace-nowrap text-text-tertiary">{c}</th>)}</tr></thead>
          <tbody className="font-mono">{rows.map((rn, i) => <tr key={rn}><td className="pr-2 whitespace-nowrap text-text-tertiary">{rn}</td>{cols.map((_, j) => <td key={j} className={cn("px-1 text-right", !m[i]?.[j] && "text-text-tertiary")}>{fmt(m[i]?.[j] ?? 0, 4)}</td>)}</tr>)}</tbody>
        </table>
      </div>
    </div>
  );
  const { a, b, c, d, states, inputs, outputs } = r.lin;
  return (
    <div>
      <div className="mb-2 flex items-center gap-1">
        <span className="text-2xs text-text-tertiary">copy as</span>
        {(["matlab", "python", "modelica"] as const).map((h) => <button key={h} type="button" className={BTN} onClick={() => copy(h)}>{h === "matlab" ? "MATLAB (ss)" : h === "python" ? "Python (control)" : "Modelica (LinearSystems2)"}</button>)}
        {copied && <span className="text-2xs text-text-tertiary">copied</span>}
      </div>
      {block("A = ∂ẋ/∂x", a, states, states)}
      {block("B = ∂ẋ/∂u", b, states, inputs)}
      {block("C = ∂y/∂x", c, outputs, states)}
      {block("D = ∂y/∂u", d, outputs, inputs)}
    </div>
  );
}

/** For the store: no linearizations yet, no inputs or outputs added. */
export const NO_LINEAR = { runs: [] as LinRun[], inputs: [] as string[], outputs: [] as string[] };
