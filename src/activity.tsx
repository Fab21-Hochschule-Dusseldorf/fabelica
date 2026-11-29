// What runs, said the same way wherever it is: a turning ring on the tab whose work runs, and in
// the status bar one segment for all of it (the run, a training, a fit), whose click lists each
// with how far it is, where it is shown and a stop. The run's start keeps its bar in the toolbar,
// beside the Run it was started by; the segment says it too, for when the toolbar is not looked at.
import { useEffect, useState } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { clock, isModelicaDoc, moHalt, moRunning, moStop, useS, type State } from "./store";
import { useStartPhase } from "./StartProgress";
import { StatusSegment } from "./ui/status-bar";
import { cn } from "./lib/utils";

/** A piece of work going on in a tab: what it is, how far, its tab, how it is stopped. */
export type Task = { label: string; detail: string; panel: NonNullable<State["panel"]>; stop?: () => void };

/** The tabs' work going on now, by an id of their own. */
export const useActivity = create<{ tasks: Record<string, Task> }>(() => ({ tasks: {} }));

/** Work `id` going on (a task), or done (null). */
export function setTask(id: string, task: Task | null) {
  const { [id]: _, ...rest } = useActivity.getState().tasks;
  useActivity.setState({ tasks: task ? { ...rest, [id]: task } : rest });
}

/** The ring that turns while something runs. */
export function Spinner({ className }: { className?: string }) {
  return <span aria-hidden className={cn("inline-block size-2.5 shrink-0 animate-spin rounded-full border-[1.5px] border-current border-t-transparent", className)} />;
}

/** The status bar's segment for what runs (none: nothing runs), and its list on a click. */
export function Activity() {
  const tasks = useActivity((s) => s.tasks);
  const running = useS((s) => s.running), live = useS(moRunning), t = useS((s) => s.mo?.t), path = useS((s) => s.path);
  const phase = useStartPhase();
  const [open, setOpen] = useState(false);
  // (the run as one of them: starting, stepping, or live in Real time)
  const run: Task | null = live
    ? { label: "Run", detail: `${clock(t ?? 0)} simulated`, panel: "log", stop: () => void moStop() }
    : running
      ? { label: "Run", detail: phase ?? "simulating…", panel: "log", stop: () => void (isModelicaDoc(path) ? moHalt() : invoke("halt")) }
      : null;
  const all = [...(run ? [run] : []), ...Object.values(tasks)];
  useEffect(() => void (all.length || setOpen(false)), [all.length]);
  // (Escape closes the list)
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [open]);
  if (!all.length) return null;
  const said = all.length === 1 ? `${all[0].label}: ${all[0].detail}` : `${all.length} running`;
  return (
    <>
      <StatusSegment sans className="text-status-info" onClick={() => setOpen(!open)} title="What runs: click for each, where it is shown and its stop">
        <Spinner />
        <span className="max-w-[22rem] truncate">{said}</span>
      </StatusSegment>
      {open && (
        <div role="dialog" aria-label="What runs" className="fixed right-2 bottom-[26px] z-50 w-[26rem] rounded-control border border-border bg-surface-panel p-2 font-sans text-xs shadow-float">
          {all.map((a, k) => (
            <div key={k} className="flex items-center gap-2 py-1">
              <Spinner className="text-status-info" />
              <span className="font-medium text-text-strong">{a.label}</span>
              <span className="min-w-0 flex-1 truncate text-text-secondary">{a.detail}</span>
              {a !== run && (
                <button type="button" className="h-6 rounded-control border border-border-control px-2 text-2xs hover:bg-surface-hover" onClick={() => (useS.setState({ panel: a.panel }), setOpen(false))}>Show</button>
              )}
              {a.stop && <button type="button" className="h-6 rounded-control border border-border-control px-2 text-2xs text-status-danger hover:bg-surface-hover" onClick={a.stop}>Stop</button>}
            </div>
          ))}
        </div>
      )}
    </>
  );
}
