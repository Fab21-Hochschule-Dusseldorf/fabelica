// What a Modelica run's start is doing while the page waits for it: its phase, the seconds so
// far and a bar. The bar is of this model's start before (how long each phase took then, kept
// by the diagram's path); a model started for the first time has none to go by, and its bar
// only says that something goes on.
import { useEffect, useState } from "react";
import { PHASES, startTimes, useStart } from "./store";
import { cn } from "./lib/utils";

const LABEL: Record<string, string> = {
  wait: "Starting", read: "Reading the diagram", compile: "Compiling the model", build: "Building the simulation", spice: "Loading the SPICE blocks", mcu: "Starting the MCU blocks", fmu: "Starting the FMU blocks",
  download: "Downloading Node.js and MicroPython for the MCU blocks (once)", couple: "Making the coupling",
};
const HINT = "Before a run steps: the diagram is read, rumoca compiles the model (the first time after fabelica's start it reads the libraries too), the simulation is built from it, ngspice loads a diagram's SPICE blocks, its MCU blocks' chips start (the first time, what they need and the computer has not is downloaded: Node.js, MicroPython), and a coupled run's coupling is made. The bar goes by this model's start before.";

/** The phase's name as the status bar says it. */
export function useStartPhase() {
  const phase = useStart((s) => s.phase);
  return phase ? `${LABEL[phase] ?? phase}…` : null;
}

export function StartProgress() {
  const { phase, since, started, took, path } = useStart();
  const [, tick] = useState(0);
  useEffect(() => {
    if (!phase) return;
    const t = setInterval(() => tick((n) => n + 1), 200);
    return () => clearInterval(t);
  }, [phase]);
  if (!phase) return null;
  const now = Date.now(), before = startTimes(path);
  // (of the start before: what its phases took; the ones done now at their share, the one going by its time so far)
  const total = before ? PHASES.reduce((a, p) => a + (before[p] ?? 0), 0) : 0;
  const done = PHASES.filter((p) => p in took).reduce((a, p) => a + (before?.[p] ?? 0), 0);
  const share = total > 0 ? Math.min(0.97, (done + Math.min(now - since, before?.[phase] ?? 0)) / total) : null;
  return (
    <span role="status" title={HINT} className="flex items-center gap-2 text-2xs text-text-secondary">
      <span className="whitespace-nowrap">{LABEL[phase] ?? phase} · {((now - started) / 1000).toFixed(0)} s</span>
      <span role="progressbar" aria-label="Start of the run" aria-valuemin={0} aria-valuemax={100} aria-valuenow={share == null ? undefined : Math.round(share * 100)}
        className="relative h-1.5 w-28 overflow-hidden rounded-full bg-surface-hover">
        <span className={cn("absolute inset-y-0 left-0 rounded-full bg-selection", share == null && "w-full animate-pulse opacity-60")} style={share == null ? undefined : { width: `${share * 100}%`, transition: "width 200ms linear" }} />
      </span>
    </span>
  );
}
