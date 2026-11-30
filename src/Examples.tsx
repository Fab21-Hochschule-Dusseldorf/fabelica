import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { cn } from "./lib/utils";
import { useS } from "./store";

type Leaf = { label: string; title?: string; mono?: boolean; open: () => void };
const NODE = "cursor-pointer select-none text-[11px] font-medium text-text-tertiary hover:text-text-strong";

/** The start page's examples as a tree, the way the MSL keeps them: fabelica's by theme, the
 *  circuits, then each library's (the MSL's, the user's) by the package that holds its `Examples`;
 *  a filter over all of them. `builtIn`: fabelica's examples by theme, "Circuits" among them. */
export function ExampleTree({ builtIn, openBuiltIn, openClass, openPath }: { builtIn: [string, [string, string][]][]; openBuiltIn: (name: string) => void; openClass: (name: string) => void; openPath: (path: string) => void }) {
  const libraries = useS((s) => s.libraries);
  // (a library's circuit with its file: `lectures.HSD.EI.PLT.Examples.RC.asc`, opened as that file)
  const [libs, setLibs] = useState<[string, string, string | null][]>([]);
  const [q, setQ] = useState("");
  useEffect(() => void invoke<[string, string, string | null][]>("mo_examples", { dir: null, libraries }).then(setLibs).catch(() => {}), [libraries]);

  const own = ([name, title]: [string, string]): Leaf => ({ label: title || `${name}.asc`, title: title ? name : undefined, mono: !title, open: () => openBuiltIn(name) });
  const tree: [string, [string, Leaf[]][]][] = [
    ["Fabelica", builtIn.filter(([t]) => t !== "Circuits").map(([t, list]) => [t, list.map(own)])],
    ["Circuits", builtIn.filter(([t]) => t === "Circuits").map(([, list]) => ["", list.map(own)])],
  ];
  // (Modelica.Electrical.Analog.Examples.ChuaCircuit: Modelica › Electrical.Analog › ChuaCircuit)
  const byLib = new Map<string, Map<string, Leaf[]>>();
  for (const [full, desc, file] of libs) {
    const segs = full.split("."), i = segs.indexOf("Examples");
    const group = segs.slice(1, i).join(".") || "Examples";
    const groups = byLib.get(segs[0]) ?? new Map<string, Leaf[]>();
    byLib.set(segs[0], groups.set(group, [...(groups.get(group) ?? []), { label: segs.slice(i + 1).join("."), title: file ?? (desc ? `${full}: ${desc}` : full), mono: !!file, open: () => (file ? openPath(file) : openClass(full)) }]));
  }
  for (const [lib, groups] of byLib) tree.push([lib, [...groups].sort(([a], [b]) => a.localeCompare(b))]);

  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  const hit = (l: Leaf) => words.every((w) => `${l.label} ${l.title ?? ""}`.toLowerCase().includes(w));
  const leaves = (list: Leaf[]) => (
    <div className="mt-1.5 grid grid-cols-2 gap-1.5">
      {list.map((l) => (
        <button key={l.label} title={l.title} onClick={l.open} className={cn("truncate rounded-control border border-border-control px-2 py-1.5 text-left text-xs text-text hover:bg-surface-hover hover:text-text-strong", l.mono && "font-mono")}>{l.label}</button>
      ))}
    </div>
  );
  return (
    <>
      <input aria-label="Filter the examples" placeholder="Filter the examples … (e.g. tank, PID, pendulum)" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.stopPropagation()} spellCheck={false}
        className="mt-3 h-6 w-full min-w-0 rounded-control border border-border-control bg-surface-panel px-1.5 text-xs text-text" />
      {/* (closed but fabelica's own; a filter opens what it finds) */}
      {tree.map(([top, groups]) => {
        const shown = groups.map(([g, list]) => [g, list.filter(hit)] as const).filter(([, list]) => list.length);
        if (!shown.length) return null;
        return (
          <details key={top} open={!!q || top === "Fabelica" || undefined} className="mt-2.5">
            <summary className={NODE}>{top} <span className="font-normal">· {shown.reduce((n, [, list]) => n + list.length, 0)}</span></summary>
            {shown.map(([g, list]) => !g ? <div key="">{leaves(list)}</div> : (
              <details key={g} open={!!q || undefined} className="ml-3 mt-1.5">
                <summary className={NODE}>{g} <span className="font-normal">· {list.length}</span></summary>
                {leaves(list)}
              </details>
            ))}
          </details>
        );
      })}
    </>
  );
}
