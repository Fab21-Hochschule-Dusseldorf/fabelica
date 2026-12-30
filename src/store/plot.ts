import type { FftWindow } from "../spice";
import type { Sim } from "../types";
import { useS, type State } from "./state";

export interface PlotSlice {
  /** Waveform x-zoom and cursors A/B; reset per document and analysis kind. */
  plot: PlotView;
}


/** `kind`: the analysis these belong to; a run of another kind starts fresh. */
export interface PlotView {
  kind: string;
  zoom: [number, number] | null;
  a: number | null;
  b: number | null;
  /** the spectrum of lo..hi instead of the transient (zoom and cursors then in Hz; the time's
   *  kept to go back to) */
  fft: { lo: number; hi: number; time: { zoom: [number, number] | null; a: number | null; b: number | null } } | null;
  /** per pane (by its unit; `fft:` in the spectrum): log scale, fixed range */
  y: Record<string, { log?: boolean; lo?: number; hi?: number }>;
  /** an .ac result as a Nyquist or Nichols plot instead of the Bode panes */
  polar?: "nyquist" | "nichols";
  /** a frequency axis log (true) or linear (false); unset: log unless a linear sweep */
  xlog?: boolean;
  /** an .ac result's magnitude pane only, no phase */
  nophase?: boolean;
  /** each data point marked (where the simulator computed one) */
  points?: boolean;
  /** how the spectrum is computed: window, linear amplitude instead of dB, points (0: automatic) */
  fftOpts?: { window: FftWindow; lin: boolean; n: number };
}
export const setPlot = (p: Partial<PlotView>) => useS.setState({ plot: { ...useS.getState().plot, ...p } });
/** Show the spectrum of lo..hi (zoom and cursors start afresh, in Hz), or the transient again. */
export function showFft(range: [number, number] | null) {
  const p = useS.getState().plot;
  if (range) setPlot({ fft: { lo: range[0], hi: range[1], time: p.fft?.time ?? { zoom: p.zoom, a: p.a, b: p.b } }, zoom: null, a: null, b: null });
  else if (p.fft) setPlot({ ...p.fft.time, fft: null });
}
export const setYAxis = (key: string, y: { log?: boolean; lo?: number; hi?: number }) => setPlot({ y: { ...useS.getState().plot.y, [key]: y } });
/** "tran:time", "ac:frequency" ... */
export const plotKind = (sim: Sim | null) => `${sim?.run?.plot.replace(/\d+$/, "") ?? ""}:${sim?.run?.scale ?? ""}`;
/** A Modelica run's time cursor: the plot's cursor A on its time axis (the spectrum shown: the
 *  time's A, kept), once the run is over or paused; while it goes, another analysis, a circuit's
 *  run, Design (no playback there), none: null (its latest). */
export const cursorTime = (s: Pick<State, "sim" | "mo" | "plot" | "moMode">) =>
  s.moMode !== "design" && s.mo && (s.mo.done || s.mo.paused) && ownPlot(s) ? timeA(s.plot) : null;
/** Whether the plot shown is the Modelica run's own, on its time axis. */
const ownPlot = (s: Pick<State, "sim" | "mo">) => !!s.mo && s.sim?.run?.id === s.mo.id && plotKind(s.sim) === "tran:time";
/** The plot's cursor A on the time axis (the spectrum shown: the time's, kept for it). */
export const timeA = (p: PlotView) => (p.fft ? p.fft.time.a : p.a);
/** Set the plot's cursor A on the time axis (the spectrum shown: the time's, kept for it); as it was, nothing. */
export function setTimeA(t: number | null) {
  const p = useS.getState().plot;
  if (timeA(p) !== t) setPlot(p.fft ? { fft: { ...p.fft, time: { ...p.fft.time, a: t } } } : { a: t });
}
/** A document's window: its `at` kept as its plot's cursor moves (a 3D window of its own is sent it).
 *  A run that starts, pauses, goes on or ends clears the cursor: its latest is what shows then, not a
 *  time set before (a value read off a trend while it ran); one set after that is the run's then. */
export const runState = (m: State["mo"]) => (m ? `${m.id}:${m.done ? "end" : m.paused ? "paused" : "on"}` : "");
export const keepCursorTime = () =>
  useS.subscribe((s, p) => {
    if (s.mo && runState(s.mo) !== runState(p.mo) && ownPlot(s)) setTimeA(null);
    const now = useS.getState(), at = cursorTime(now);
    if (at !== now.at) useS.setState({ at });
  });
