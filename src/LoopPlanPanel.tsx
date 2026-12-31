// The bottom panel's Loop plan tab (fabelica#43, design levels): the diagram's 4-20 mA output links
// (OutputLoop) planned after the folder's standard (fabelica.json's `standard`): each loop's card and
// channel, terminals, cable and whether the card drives the signal through it, with the rule each comes
// from and what the plan does not check; a loop's channel, first terminal and cable set by hand, kept in
// fabelica.json against the rule's value (a conflict where the rule moves); and the links' Level, how deep
// each is simulated, set for one or all of them at once (the layers: the function, the signal, the current loop).
import { Fragment, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { commit, dirOf, fileName, useS } from "./store";
import { modifiers } from "./geom";
import { goTo } from "./problems";
import type { Item } from "./types";
import { cn } from "@/lib/utils";
import { keep, planCsv, type Field, type Kept, type Loop } from "./lib/loopPlan";
import { saveLoopPlanAml } from "./svgExport";

type Plan = { standard: { card: string; channels: number; strip: string; cabinet: string; defaulted: string[]; cables: { type: string }[] }; loops: Loop[]; kept: Kept | null; unresolved: string[]; not_checked: string[] };
const FIELD_NAME: Record<Field, string> = { channel: "card.channel", terminal: "first terminal", cable: "cable" };

/** A link of the diagram's (by its class's short name: the plan resolves it fully). */
export const isLink = (it: Item) => it.t === "sym" && /(^|\.)OutputLoop$/.test(it.sym);
const LEVELS = ["Function", "Signal", "Loop"] as const;

/** The links the plan resolved (`ids`: its loops), each Level set to `level` as its modifier (one edit,
 *  undone as one); a component of another class of the same short name stays as it is. */
function setLevels(level: (typeof LEVELS)[number], ids: string[]) {
  const items = useS.getState().items.map((it) => {
    if (!isLink(it) || it.t !== "sym" || !ids.includes(it.attrs.InstName ?? "")) return it;
    const mods = modifiers(it.attrs.Modifiers ?? "").filter((m) => !/^Level\s*=/.test(m));
    return { ...it, attrs: { ...it.attrs, Modifiers: [`Level = Fabelica.Automation.Instrumentation.LinkLevel.${level}`, ...mods].join(", ") } };
  });
  commit(items);
}

/** A ✎ where a loop's value is set by hand (red: in conflict with its rule's). */
const mark = (l: Loop, f: Field) => l.hand[f] && <span className={l.hand[f]!.conflict ? "text-status-danger" : "text-text-tertiary"} title={`set by hand; the rule gives ${l.derived[f]}`}> ✎</span>;
const conflicts = (l: Loop) => Object.values(l.hand).filter((h) => h?.conflict).length;

/** A loop's channel, first terminal and cable, each set by hand (applied when the field is left), the
 *  rule's value beside it and a way back to it. */
function HandValues({ l, cables, saved, set }: { l: Loop; cables: string[]; saved: boolean; set: (f: Field, v: string | number | null) => void }) {
  const field = "h-6 rounded-control border border-border-control bg-surface-panel px-1 font-mono text-2xs text-text disabled:opacity-50";
  const back = (f: Field) => l.hand[f] && <button type="button" onClick={() => set(f, null)} title={`Back to the rule's ${l.derived[f]}`} className="text-text-tertiary hover:text-text-strong">↺</button>;
  const leave = (f: Field, v: string | number) => v !== "" && v !== (f === "channel" ? `${l.card}.${l.channel}` : f === "terminal" ? l.terminal : l.cable.type) && set(f, v);
  return (
    <div className="mt-1 flex flex-wrap items-center gap-3" title={saved ? "Kept in the folder's fabelica.json, against the rule's value: a conflict where the rule later gives another" : "Save the diagram first: hand values are kept in its folder's fabelica.json"}>
      <span className="text-text-tertiary">By hand:</span>
      <label className="flex items-center gap-1">card.channel
        <input aria-label={`${l.id} card.channel`} disabled={!saved} defaultValue={`${l.card}.${l.channel}`} className={cn(field, "w-14")}
          onBlur={(e) => leave("channel", e.currentTarget.value.trim())} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
        {back("channel")}
      </label>
      <label className="flex items-center gap-1">first terminal
        <input aria-label={`${l.id} first terminal`} type="number" min={1} disabled={!saved} defaultValue={l.terminal} className={cn(field, "w-14")}
          onBlur={(e) => e.currentTarget.value && leave("terminal", Number(e.currentTarget.value))} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
        {back("terminal")}
      </label>
      <label className="flex items-center gap-1">cable
        <select aria-label={`${l.id} cable`} disabled={!saved} value={l.cable.type} onChange={(e) => leave("cable", e.currentTarget.value)} className={field}>
          {[...new Set([...cables, l.cable.type])].map((c) => <option key={c} value={c}>{c}</option>)}
        </select>
        {back("cable")}
      </label>
    </div>
  );
}

export function LoopPlanPanel() {
  const items = useS((s) => s.items), path = useS((s) => s.path), unwritten = useS((s) => s.unwritten), libraries = useS((s) => s.libraries);
  const [plan, setPlan] = useState<Plan | null>(null);
  const [error, setError] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  useEffect(() => setCopied(false), [plan]);
  const dir = path && path !== unwritten ? dirOf(path) : null;
  // (the standard saved in Settings: planned again)
  const [saved, setSaved] = useState(0);
  useEffect(() => {
    const again = () => setSaved((n) => n + 1);
    window.addEventListener("fabelica:standard", again);
    return () => window.removeEventListener("fabelica:standard", again);
  }, []);
  useEffect(() => {
    let live = true;
    void invoke<Plan>("loop_plan", { items, dir, file: dir && path ? fileName(path) : null, libraries }).then((p) => live && (setPlan(p), setError("")), (e) => live && setError(String(e)));
    return () => void (live = false);
  }, [items, dir, path, libraries, saved]);
  // (the diagram's hand values as last written: two edits before the first is planned again each build on
  // the one before, written one after the other; the plan's once none is on its way)
  const kept = useRef<{ file: string; map: Kept } | null>(null), writing = useRef(0), queue = useRef(Promise.resolve());
  useEffect(() => {
    if (!writing.current && plan && path) kept.current = { file: fileName(path), map: plan.kept ?? {} };
  }, [plan, path]);
  // (a hand value set or dropped: the diagram's whole entry written, planned again)
  const hand = (l: Loop, field: Field, value: string | number | null, base = l.derived[field]) => {
    if (!dir || !path || !plan) return;
    const file = fileName(path);
    if (kept.current?.file !== file) kept.current = { file, map: plan.kept ?? {} };
    const map = (kept.current.map = keep(kept.current.map, l.id, field, value, base));
    writing.current += 1;
    queue.current = queue.current
      .then(() => invoke("project_update", { dir, key: "loop_plan", value: Object.keys(map).length ? map : null, file }))
      .then(() => void (setSaved((n) => n + 1), window.dispatchEvent(new Event("fabelica:plan"))), (e) => setError(String(e)))
      .finally(() => void (writing.current -= 1));
  };
  if (error) return <div className="font-sans text-status-danger">{error}</div>;
  if (!plan) return <div className="font-sans text-text-tertiary">Planning …</div>;
  const levels = new Set(plan.loops.map((l) => l.level));
  return (
    <div className="flex flex-col gap-2 font-sans text-xs">
      <div className="flex flex-wrap items-center gap-3">
        <span className="text-text-secondary">
          {plan.loops.length} loop{plan.loops.length === 1 ? "" : "s"} after {dir ? "this folder's standard" : "the default standard"}: {plan.standard.card}, terminals on {plan.standard.strip}, cabinet {plan.standard.cabinet}
          {plan.standard.defaulted.length > 0 && <span className="text-text-tertiary"> (default: {plan.standard.defaulted.join(", ")})</span>}
        </span>
        <button type="button" disabled={!plan.loops.length} onClick={() => void navigator.clipboard.writeText(planCsv(plan.loops)).then(() => setCopied(true))}
          className="h-6 rounded-control border border-border-control px-2 text-text-secondary hover:bg-surface-hover disabled:opacity-40">{copied ? "Copied" : "Copy as CSV"}</button>
        <button type="button" disabled={!plan.loops.length} title="The loops, their designations, cables and terminals as an AutomationML file (CAEX 3.0) beside the diagram, for an engineering tool"
          onClick={() => void saveLoopPlanAml({ items, dir, file: dir && path ? fileName(path) : null, libraries })}
          className="h-6 rounded-control border border-border-control px-2 text-text-secondary hover:bg-surface-hover disabled:opacity-40">Save as AutomationML…</button>
        <span className="ml-auto flex items-center gap-1 text-text-secondary">
          Simulate the links as
          {LEVELS.map((l) => (
            <button key={l} type="button" onClick={() => setLevels(l, plan.loops.map((x) => x.id))} title={l === "Function" ? "L0: the value as it is" : l === "Signal" ? "L1: 4-20 mA, NE 43, a wire break" : "L2: the current loop, the card's voltage against cable and positioner"}
              className={cn("h-6 rounded-control border border-border-control px-2 hover:bg-surface-hover", levels.size === 1 && levels.has(l) && "bg-selection/15 font-medium text-text-strong")}>{l}</button>
          ))}
        </span>
      </div>
      {!plan.loops.length && <div className="text-text-tertiary">No analog output link in the diagram: place an OutputLoop (Fabelica › Automation › Instrumentation) between a controller and a positioner.</div>}
      {plan.loops.length > 0 && (
        <table className="w-full border-collapse">
          <thead><tr className="text-left text-2xs text-text-tertiary">{["loop", "simulated", "from → to", "designation", "card · channel", "terminals", "cable", "the card drives it"].map((h) => <th key={h} className="py-0.5 pr-4 font-normal whitespace-nowrap">{h}</th>)}</tr></thead>
          <tbody>
            {plan.loops.map((l) => (
              <Fragment key={l.id}>
                <tr className={cn("cursor-pointer align-top hover:bg-surface-hover", open === l.id && "bg-surface-hover")}
                  onClick={() => (setOpen(open === l.id ? null : l.id), void goTo({ from: null, to: null, message: "", severity: "warning", code: null, notes: [], inst: l.id, source: "proof" }))}>
                  <td className="py-0.5 pr-4 font-mono">{open === l.id ? "▾" : "▸"} {l.id}</td>
                  <td className="py-0.5 pr-4" onClick={(e) => e.stopPropagation()}>
                    {/* (one link a level deeper or higher, the rest as they are) */}
                    <select aria-label={`${l.id} simulated as`} value={l.level} onChange={(e) => setLevels(e.currentTarget.value as (typeof LEVELS)[number], [l.id])}
                      className="h-5 rounded-control border border-border-control bg-surface-panel px-1 text-2xs text-text">
                      {LEVELS.map((v) => <option key={v} value={v}>{v}</option>)}
                    </select>
                  </td>
                  <td className="py-0.5 pr-4 font-mono">{l.from ?? "–"} → {l.to ?? "–"}</td>
                  <td className="py-0.5 pr-4 font-mono">{l.designation.function} {l.designation.product} {l.designation.location}</td>
                  <td className="py-0.5 pr-4">{l.card} · {l.channel}{mark(l, "channel")}</td>
                  <td className="py-0.5 pr-4 font-mono">{l.terminals.join(", ")}{mark(l, "terminal")}</td>
                  <td className="py-0.5 pr-4">{l.cable.type}, {l.cable.length} m{mark(l, "cable")}</td>
                  <td className={cn("py-0.5", l.check.ok ? "text-status-success" : "text-status-warning")}>{l.check.ok ? "✓" : "⚠"} {l.check.says}{l.findings.length ? <span className="text-status-warning"> · {l.findings.length} finding{l.findings.length === 1 ? "" : "s"}</span> : ""}{conflicts(l) ? <span className="text-status-danger"> · {conflicts(l)} conflict{conflicts(l) === 1 ? "" : "s"}</span> : ""}</td>
                </tr>
                {open === l.id && (
                  <tr>
                    <td colSpan={8} className="pb-2 pl-4 text-text-secondary">
                      {(Object.keys(FIELD_NAME) as Field[]).filter((f) => l.hand[f]?.conflict).map((f) => (
                        <div key={f} className="flex flex-wrap items-center gap-2 text-status-danger">
                          ⚠ {FIELD_NAME[f]} {String(l.hand[f]!.value)} set by hand when the rule gave {String(l.hand[f]!.base)}; it gives {String(l.derived[f])} now
                          <button type="button" onClick={() => hand(l, f, l.hand[f]!.value)} className="h-5 rounded-control border border-border-control px-1.5 text-text-secondary hover:bg-surface-hover">Keep {String(l.hand[f]!.value)}</button>
                          <button type="button" onClick={() => hand(l, f, null)} className="h-5 rounded-control border border-border-control px-1.5 text-text-secondary hover:bg-surface-hover">Take {String(l.derived[f])}</button>
                        </div>
                      ))}
                      {l.findings.map((f, k) => <div key={k} className="text-status-warning">⚠ {f}</div>)}
                      <HandValues key={JSON.stringify([l.card, l.channel, l.terminal, l.cable.type])} l={l} cables={plan.standard.cables.map((c) => c.type)} saved={!!dir} set={(f, v) => hand(l, f, v)} />
                      <div className="mt-1">Cores: {l.cable.cores.join(", ")}; the loop's resistance {Math.round(l.check.resistance)} Ω, {l.check.needed.toFixed(2)} V needed at 20.5 mA of the card's {l.check.card_voltage} V.</div>
                      <div className="mt-1 text-text-tertiary">Where each comes from:</div>
                      <ul className="ml-4 list-disc text-text-tertiary">{Object.entries(l.provenance).map(([k, v]) => <li key={k}>{v}</li>)}</ul>
                    </td>
                  </tr>
                )}
              </Fragment>
            ))}
          </tbody>
        </table>
      )}
      {plan.unresolved.map((u, k) => <div key={k} className="text-status-warning">⚠ {u}</div>)}
      <div className="text-text-tertiary">Not checked by the plan: {plan.not_checked.join("; ")}.</div>
    </div>
  );
}
