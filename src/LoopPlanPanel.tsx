// The bottom panel's Loop plan tab (fabelica#43, design levels): the diagram's 4-20 mA output links
// (OutputLoop) planned after the folder's standard (fabelica.json's `standard`): each loop's card and
// channel, terminals, cable and whether the card drives the signal through it, with the rule each comes
// from and what the plan does not check. Read only; and the links' Level, how deep each is simulated, set
// for all of them at once (the layers: the function, the signal, the current loop).
import { Fragment, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { commit, dirOf, useS } from "./store";
import { modifiers } from "./geom";
import { goTo } from "./problems";
import type { Item } from "./types";
import { cn } from "@/lib/utils";
import { planCsv, type Loop } from "./lib/loopPlan";

type Plan = { standard: { card: string; channels: number; strip: string; cabinet: string; defaulted: string[] }; loops: Loop[]; unresolved: string[]; not_checked: string[] };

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
    void invoke<Plan>("loop_plan", { items, dir, libraries }).then((p) => live && (setPlan(p), setError("")), (e) => live && setError(String(e)));
    return () => void (live = false);
  }, [items, dir, libraries, saved]);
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
                  <td className="py-0.5 pr-4">{l.level}</td>
                  <td className="py-0.5 pr-4 font-mono">{l.from ?? "–"} → {l.to ?? "–"}</td>
                  <td className="py-0.5 pr-4 font-mono">{l.designation.function} {l.designation.product} {l.designation.location}</td>
                  <td className="py-0.5 pr-4">{l.card} · {l.channel}</td>
                  <td className="py-0.5 pr-4 font-mono">{l.terminals.join(", ")}</td>
                  <td className="py-0.5 pr-4">{l.cable.type}, {l.cable.length} m</td>
                  <td className={cn("py-0.5", l.check.ok ? "text-status-success" : "text-status-warning")}>{l.check.ok ? "✓" : "⚠"} {l.check.says}{l.findings.length ? <span className="text-status-warning"> · {l.findings.length} finding{l.findings.length === 1 ? "" : "s"}</span> : ""}</td>
                </tr>
                {open === l.id && (
                  <tr>
                    <td colSpan={8} className="pb-2 pl-4 text-text-secondary">
                      {l.findings.map((f, k) => <div key={k} className="text-status-warning">⚠ {f}</div>)}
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
