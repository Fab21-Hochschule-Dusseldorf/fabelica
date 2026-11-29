// A Modelica run played back, once it is over or paused: its time cursor (the plot's cursor A, the
// store's `at`), which the diagram's symbols, the faceplates and the 3D view show the run at, moved
// by a timeline, played at a speed, paused, stepped from one recorded step to the next.
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Pause, Play, StepBack, StepForward } from "lucide-react";
import { useShallow } from "zustand/react/shallow";
import { setTimeA, useS } from "./store";
import { siFixed } from "./spice";
import { speedsFor } from "./plotRange";
import { ToolbarButton } from "./ui/toolbar";

const speedLabel = (v: number) => `${v < 0.01 ? v.toExponential(0) : v} ×`;
/** A time of the run, in seconds; one of a run shorter than 10 ms (its `end`) with a prefix (µs, ns). */
export const runTime = (t: number, end: number) => (end >= 1e-2 ? `${+t.toFixed(4)} s` : siFixed(t, "s", 4));

export function Playback() {
  const { run, still, t, at } = useS(useShallow((s) => ({ run: s.mo && s.sim?.run?.id === s.mo.id ? s.mo.id : null, still: !!s.mo && (s.mo.done || s.mo.paused), t: s.mo?.t ?? null, at: s.at })));
  const [span, setSpan] = useState<[number, number] | null>(null), [playing, setPlaying] = useState(false), [speed, setSpeed] = useState(1);
  const steps = useRef<Promise<void>>(Promise.resolve());
  // (its first and last time once it is over or paused, again for each step a paused run makes; on again: not played)
  useEffect(() => {
    setPlaying(false);
    if (run == null || !still) return setSpan(null);
    let on = true;
    void invoke<[number, number, number] | null>("mo_step", { run, at: null, dir: 1 }).then((r) => on && setSpan(r && r[2] > r[1] ? [r[1], r[2]] : null), () => {});
    return () => void (on = false);
  }, [run, still, t]);
  // (played: the cursor on from where it is, by the clock's time times the speed; from the start
  // where it is at the end or has none; at the end it stops. Dragged meanwhile: on from there)
  useEffect(() => {
    if (!playing || !span) return;
    const [t0, end] = span, from = useS.getState().at, list = speedsFor(end - t0);
    const rate = list.includes(speed) ? speed : list.reduce((b, v) => (Math.abs(Math.log((end - t0) / v / 10)) < Math.abs(Math.log((end - t0) / b / 10)) ? v : b));
    if (from == null || from >= end) setTimeA(t0);
    let was = performance.now();
    const go = setInterval(() => {
      const now = performance.now(), next = Math.min(end, (useS.getState().at ?? t0) + ((now - was) / 1000) * rate);
      was = now;
      setTimeA(next);
      if (next >= end) setPlaying(false);
    }, 40);
    return () => clearInterval(go);
  }, [playing, speed, span]);
  if (run == null || !still || !span) return null;
  const [t0, end] = span, speeds = speedsFor(end - t0);
  // (a speed the run's own list has not: the one nearest to playing it whole in ten seconds)
  const shownSpeed = speeds.includes(speed) ? speed : speeds.reduce((b, v) => (Math.abs(Math.log((end - t0) / v / 10)) < Math.abs(Math.log((end - t0) / b / 10)) ? v : b));
  // (the recorded step after or before the cursor: the core's, which has the run's times; quick clicks one
  // after another, each from where the one before went)
  const step = (dir: 1 | -1) => {
    setPlaying(false);
    const mine = () => ((m) => !!m && m.id === run && (m.done || m.paused))(useS.getState().mo);
    steps.current = steps.current.then(() => (mine() ? invoke<[number, number, number] | null>("mo_step", { run, at: useS.getState().at, dir }) : null)).then((r) => void (r && mine() && setTimeA(r[0])), () => {});
  };
  return (
    <div role="toolbar" aria-label="Playback" className="flex h-9 shrink-0 items-center gap-1 border-t border-border bg-surface-panel-head px-2">
      <ToolbarButton label="Step back: the recorded step before" icon={<StepBack />} onClick={() => step(-1)} />
      <ToolbarButton label={playing ? "Pause the playback" : "Play the run back: the diagram, the plot's cursor A and the 3D view together"} icon={playing ? <Pause /> : <Play />} onClick={() => setPlaying(!playing)} />
      <ToolbarButton label="Step forward: the recorded step after" icon={<StepForward />} onClick={() => step(1)} />
      <input type="range" aria-label="Time" title="The run's time shown (the plot's cursor A)" min={t0} max={end} step="any" value={at ?? end}
        onChange={(e) => setTimeA(Number(e.target.value))} className="mx-2 min-w-0 flex-1 accent-[var(--selection)]" />
      <span className="shrink-0 font-mono text-2xs text-text-secondary" title={at == null ? "No cursor: the run's end" : "The plot's cursor A"}>{runTime(at ?? end, end)} / {runTime(end, end)}</span>
      <select aria-label="Playback speed" title="Playback speed: simulated time against the clock" value={shownSpeed} onChange={(e) => setSpeed(Number(e.target.value))}
        className="ml-1 h-6 shrink-0 rounded-control border border-border-control bg-surface-panel px-1 font-mono text-2xs text-text">
        {speeds.map((v) => <option key={v} value={v}>{speedLabel(v)}</option>)}
      </select>
    </div>
  );
}
