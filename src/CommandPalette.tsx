// The command palette (⇧⌘P): every command of the window's document, its panels, its settings and the
// examples, found by typing a few words. A command that cannot run now says why, as the toolbar would.
import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { commandsFor } from "./commands";
import { isModelicaDoc, useS, type State } from "./store";
import { openNamedExample } from "./document";
import { closeDialog } from "./ui/dialog";
import { cn, keys } from "@/lib/utils";
import { score } from "./lib/match";

/** One line of the palette: what it says, its group, its keys, and whether (and why not) it runs. */
type Entry = { label: string; group: string; keys?: string; enabled: boolean; why?: string; run: () => unknown };

const PANELS: [State["panel"], string, boolean][] = [
  ["log", "Log", false], ["problems", "Problems", true], ["variables", "Variables", true], ["signals", "Signals", true],
  ["requirements", "Requirements", true], ["tests", "Tests", true], ["linear", "Linear analysis", true], ["ident", "Identification", true],
  ["learn", "Learn", true], ["apc", "APC", true], ["netlist", "Netlist", false], ["history", "History", false],
];
const SETTINGS: [State["dialog"], string, boolean][] = [
  [{ k: "settings", page: "general" }, "General (theme)", true], [{ k: "settings", page: "mo-libraries" }, "Modelica libraries", true], [{ k: "settings", page: "spice-libraries" }, "SPICE model libraries", false],
  [{ k: "settings", page: "c-compiler" }, "C compiler", true], [{ k: "settings", page: "language-model" }, "Language model", true], [{ k: "settings", page: "coupling" }, "Coupling: OPC UA, PROFINET, MQTT", true],
  [{ k: "settings", page: "standard" }, "Loop plan standard", true],
  [{ k: "settings", page: "files" }, "Where settings are kept", true],
];

export function Palette() {
  const ref = useRef<HTMLDialogElement>(null);
  const [q, setQ] = useState("");
  const [at, setAt] = useState(0);
  const [examples, setExamples] = useState<[string, string, string][]>([]);
  useEffect(() => {
    ref.current?.showModal();
    void invoke<[string, string, string][]>("examples").then(setExamples, () => {});
  }, []);
  const entries = useMemo(() => {
    const s = useS.getState(), mo = isModelicaDoc(s.path);
    const out: Entry[] = commandsFor(s).map(({ command: c, enabled, why }) => ({ label: c.label.replace(/…$/, ""), group: "Command", keys: c.keys?.show, enabled, why, run: c.run }));
    for (const [k, label, forMo] of PANELS) if (forMo === mo || !forMo && (k !== "netlist" || !mo)) out.push({ label: `Panel: ${label}`, group: "Panel", enabled: true, run: () => useS.setState({ panel: k }) });
    for (const [d, label, forMo] of SETTINGS) if (forMo === mo || !label.includes("libraries") && !label.startsWith("Coupling")) out.push({ label: `Settings: ${label}`, group: "Settings", enabled: true, run: () => useS.setState({ dialog: d }) });
    out.push({ label: "Quick reference", group: "Help", keys: "F1", enabled: true, run: () => useS.setState({ dialog: { k: "help" } }) });
    for (const [theme, name, title] of examples) out.push({ label: `Example: ${title} (${name.replace(/\.mo$/, "")})`, group: theme, enabled: true, run: () => openNamedExample(name) });
    return out;
  }, [examples]);
  const shown = useMemo(() => {
    if (!q.trim()) return entries.filter((e) => e.group !== "Command" || e.enabled).slice(0, 60);
    return entries.map((e) => [e, score(`${e.label} ${e.group}`, q)] as const).filter((x) => x[1] != null).sort((a, b) => b[1]! - a[1]! || Number(b[0].enabled) - Number(a[0].enabled)).map((x) => x[0]).slice(0, 60);
  }, [entries, q]);
  useEffect(() => setAt(0), [q]);
  const go = (e: Entry | undefined) => {
    if (!e || !e.enabled) return;
    closeDialog();
    // (after the dialog has gone: a command that opens a dialog of its own is not closed with this one)
    queueMicrotask(() => void e.run());
  };
  const onKey = (ev: React.KeyboardEvent) => {
    if (ev.key === "ArrowDown") (ev.preventDefault(), setAt((a) => Math.min(a + 1, shown.length - 1)));
    else if (ev.key === "ArrowUp") (ev.preventDefault(), setAt((a) => Math.max(a - 1, 0)));
    else if (ev.key === "Enter") (ev.preventDefault(), go(shown[at]));
  };
  useEffect(() => document.querySelector(`[data-palette-row="${at}"]`)?.scrollIntoView({ block: "nearest" }), [at]);
  return (
    <dialog ref={ref} onClose={closeDialog} aria-label="Command palette" className="mx-auto mt-[12vh] w-[640px] rounded-float border border-menu-border bg-menu-bg p-0 text-text shadow-dialog backdrop:bg-scrim">
      <input aria-label="Search commands, panels, settings and examples" autoFocus value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={onKey} spellCheck={false}
        placeholder="Search commands, panels, settings, examples …" className="h-10 w-full border-b border-border bg-transparent px-3 text-sm outline-none" />
      <ul role="listbox" className="max-h-[50vh] overflow-y-auto py-1 text-xs">
        {shown.map((e, i) => (
          <li key={`${e.group}:${e.label}`} role="option" aria-selected={i === at} aria-disabled={!e.enabled} data-palette-row={i}
            onMouseMove={() => setAt(i)} onClick={() => go(e)} title={e.why}
            className={cn("flex cursor-default items-center gap-3 px-3 py-1.5", i === at && "bg-selection/15", !e.enabled && "text-text-tertiary")}>
            <span className="min-w-0 flex-1 truncate">{e.label}{!e.enabled && e.why && <span className="ml-2 text-2xs">· {e.why}</span>}</span>
            <span className="shrink-0 text-2xs text-text-tertiary">{e.group}</span>
            {e.keys && <kbd className="shrink-0 font-mono text-2xs text-text-secondary">{keys(e.keys)}</kbd>}
          </li>
        ))}
        {!shown.length && <li className="px-3 py-2 text-text-tertiary">Nothing found for “{q}”.</li>}
      </ul>
    </dialog>
  );
}
