// Export in one place (File > Export…): every target fabelica writes, grouped by where it goes, each
// with what it is and whether it can be written now (and why not). Export… runs the target's own way,
// its questions and its report as before.
import { useEffect, useRef, useState } from "react";
import { command, COMMANDS, offer } from "./commands";
import { fileName, useS } from "./store";
import { closeDialog } from "./ui/dialog";
import { cn } from "@/lib/utils";

/** The targets by group: the command that writes it, its name, what it is. */
const TARGETS: [string, [string, string, string][]][] = [
  ["To a controller", [
    ["export-st", "Structured Text (IEC 61131-3)", "A function block and its functions, run once a cycle, for a PLC's development environment; its cycle time is asked."],
    ["export-plcopen", "PLCopen XML", "The same as one PLCopen XML file (TC6 2.01) that a PLC project imports whole, with a program that calls it."],
    ["export-c", "C for a microcontroller", "A step function run once a cycle, with its state in a struct, for a microcontroller or a PLC that runs C."],
    ["export-mpy", "MicroPython module (Pico 2)", "A native module for a Raspberry Pi Pico 2's MicroPython, built for its Cortex-M33."],
  ]],
  ["To another tool", [
    ["export-fmu2", "FMU, FMI 2.0", "The diagram as a Functional Mock-up Unit for co-simulation in another tool; built with the C compiler set in Settings."],
    ["export-fmu3", "FMU, FMI 3.0", "The same for FMI 3.0."],
    ["export-mtp", "MTP (process module)", "The diagram as a process module after VDI/VDE/NAMUR 2658: its data assemblies, services and procedures and its operator picture, for a POL."],
    ["export-batchml", "BatchML (recipe)", "A recipe's sequence of service steps as a BatchML master recipe, for a POL."],
  ]],
  ["As a picture or data", [
    ["export-svg", "The drawing as SVG", "The diagram, schematic or symbol as a picture."],
    ["export-plot", "The plot as SVG", "The plot as it is shown, as a picture."],
    ["export-raw", "Results as .raw", "A SPICE run's results as an LTspice .raw file."],
  ]],
];

export function ExportDialog({ target }: { target?: string }) {
  const ref = useRef<HTMLDialogElement>(null);
  const s = useS();
  const [at, setAt] = useState(target ?? "export-st");
  useEffect(() => ref.current?.showModal(), []);
  const cmd = (id: string) => COMMANDS.find((c) => c.id === id);
  const can = (id: string) => (cmd(id) ? offer(cmd(id)!, s) : { enabled: false, why: "Not offered" });
  const chosen = TARGETS.flatMap((g) => g[1]).find((t) => t[0] === at)!;
  const ok = can(at);
  const go = () => {
    if (!ok.enabled) return;
    closeDialog();
    queueMicrotask(() => command(at));
  };
  return (
    <dialog ref={ref} onClose={closeDialog} aria-label="Export" className="m-auto h-[520px] max-h-[90vh] w-[820px] max-w-[95vw] overflow-hidden rounded-float border border-menu-border bg-menu-bg p-0 text-text shadow-dialog backdrop:bg-scrim open:flex">
      <nav aria-label="Export targets" className="flex w-[290px] shrink-0 flex-col overflow-y-auto border-r border-border py-2 text-xs">
        <div className="px-3 pb-2 text-sm font-medium text-text-strong">Export {fileName(s.path)}</div>
        {TARGETS.map(([group, targets]) => (
          <div key={group} className="flex flex-col">
            <div className="px-3 pt-2 pb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase">{group}</div>
            {targets.map(([id, name]) => (
              <button key={id} type="button" onClick={() => setAt(id)} onDoubleClick={() => (setAt(id), can(id).enabled && (closeDialog(), queueMicrotask(() => command(id))))} aria-current={at === id ? "true" : undefined}
                className={cn("px-3 py-1 text-left hover:bg-surface-hover", at === id && "border-l-2 border-selection bg-selection/10 font-medium text-text-strong", !can(id).enabled && "text-text-tertiary")}>{name}</button>
            ))}
          </div>
        ))}
      </nav>
      <div className="flex min-w-0 flex-1 flex-col gap-3 p-4 text-xs">
        <div className="text-base font-medium text-text-strong">{chosen[1]}</div>
        <p className="text-text-secondary">{chosen[2]}</p>
        {!ok.enabled && <p className="text-status-warning">Not now: {ok.why ?? "not for this document"}.</p>}
        <p className="text-text-tertiary">Export… asks what it needs (the folder, a cycle time) and says where it wrote and what it found.</p>
        <div className="mt-auto flex justify-end gap-2">
          <button type="button" onClick={closeDialog} className="h-7 rounded-control px-3 text-text-secondary hover:bg-surface-hover">Cancel</button>
          <button type="button" onClick={go} disabled={!ok.enabled} className="h-7 rounded-control bg-selection px-3 font-medium text-white disabled:opacity-40">Export…</button>
        </div>
      </div>
    </dialog>
  );
}
