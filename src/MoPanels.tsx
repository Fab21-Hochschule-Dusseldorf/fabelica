// The side panels of a Modelica diagram: the library and the model's components (left), the
// properties of what is selected (right: parameters, inputs, outputs), and in Real time the
// faceplates open over the diagram.
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { message, open } from "@tauri-apps/plugin-dialog";
import { useShallow } from "zustand/react/shallow";
import type { Item, MoShape, SymbolDef } from "./types";
import { addTrace, closeFaceplate, commit, dirOf, forceTargets, loadSymbols, moForce, movePart, openClass, outsideEdit, placeMo, removeTrace, shownGoing, shownPrefix, shownRun, useS } from "./store";
import { mountOf, movingWith } from "./place3d";
import { defOf, editMo, instPins, modifiers, moScope, NET, NET_MEDIUM, redeclare, redeclaredTo, splitMods, symKey } from "./geom";
import { siFixed } from "./spice";
import { CLASS_DRAG, componentsOnScreen } from "./Schematic";
import { cn } from "@/lib/utils";
import { defaultBounds, isDelay, parseEstimate, setMark, toNumber } from "./estimate";
import { Hand } from "lucide-react";
import { textField } from "./actions";

/** The media a net element offers (Modelica.Media's; any other package can be written in the Text
 *  view): Modelica.Fluid's components and the Fabelica library's compute with each of these in rumoca. */
const MEDIA: [string, string][] = [
  ["Modelica.Media.Water.ConstantPropertyLiquidWater", "Water, constant properties"],
  ["Modelica.Media.Water.StandardWater", "Water and steam (IF97)"],
  ["Fabelica.Media.LiquidMixture", "Liquid mixture of A, B, C, D, I (Fabelica: reactors, columns)"],
  ["Fabelica.Media.ThermalOil", "Thermal oil, constant properties (Fabelica)"],
  ["Fabelica.Media.R134a", "Refrigerant R134a, simplified (Fabelica: refrigeration cycles)"],
  ["Modelica.Media.Air.SimpleAir", "Air (ideal gas, constant properties)"],
  ["Modelica.Media.Air.DryAirNasa", "Dry air (ideal gas)"],
  ["Modelica.Media.IdealGases.SingleGases.N2", "Nitrogen"],
  ["Modelica.Media.IdealGases.SingleGases.O2", "Oxygen"],
  ["Modelica.Media.IdealGases.SingleGases.CO2", "Carbon dioxide"],
  ["Modelica.Media.Incompressible.Examples.Glycol47", "Glycol 47 % (tables)"],
];
const mediumName = (q: string) => MEDIA.find(([m]) => m === q)?.[1] ?? q;

const HEAD = "px-2 pt-2 pb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase";
// (a start value as the dialog sets it, `phi(start = 0.3, fixed = true)`, among the other modifiers)
const startOfMod = (n: string) => new RegExp(`^(?:each\\s+)?(?:final\\s+)?${n.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*\\(`);
const INPUT = "h-6 w-full min-w-0 rounded-control border border-border-control bg-surface-panel px-1.5 font-mono text-xs text-text";

import { useMoClasses } from "./moClasses";
import { MULTIBODY, MULTIBODY_PACKAGE } from "./catalog";
import { LookPath, lookPreview, View3D, type Preview3D } from "./View3D";
import { foldDotted, modParts, withStart } from "./frames";
import { blankComments } from "./moexpr";
export { useMoClasses };

/** A run's values of a component's variables (`inst`; "": the model's own) at its time cursor, else
 *  its latest, while it goes twice a second; none without a Modelica run. */
function useMoValues(inst: string | null) {
  // (Open instance: another window's run, the component's names under `prefix` there, given back without it)
  const run = useS(shownRun), going = useS(shownGoing), prefix = useS(shownPrefix);
  const [vals, setVals] = useState<[string, number][]>([]);
  useEffect(() => {
    if (run == null || inst == null) return setVals([]);
    // (one question at a time, the next with the cursor then: a playback is not torn down before an answer)
    let on = true, asking = false, again = false;
    const get = () => {
      if (asking) return void (again = true);
      asking = true;
      void invoke<[string, number][]>("mo_values", { run, inst: prefix ? (inst ? prefix + inst : prefix.slice(0, -1)) : inst, at: useS.getState().at })
        .then((v) => on && setVals(prefix ? v.map(([n, x]) => [n.startsWith(prefix) ? n.slice(prefix.length) : n, x]) : v), () => {})
        .finally(() => ((asking = false), on && again && ((again = false), get())));
    };
    get();
    // (once for each cursor and each paused run's step: a change that notifies twice asks once)
    let at = useS.getState().at, t = useS.getState().mo?.t;
    // (the store as it is now: see usePick)
    const moved = useS.subscribe(() => ((s) => (s.at !== at || (!!s.mo?.paused && s.mo.t !== t)) && ((at = s.at), (t = s.mo?.t), get()))(useS.getState()));
    const every = going ? setInterval(get, 500) : undefined;
    return () => ((on = false), moved(), clearInterval(every));
  }, [run, inst, going, prefix]);
  return vals;
}

/** A tree's row: open/closed (▸ ▾) where it has more below, its depth's indent. */
function TreeRow({ depth, open, onToggle, onClick, title, active, drag, children }: { depth: number; open?: boolean; onToggle?: () => void; onClick?: () => void; title?: string; active?: boolean; /** a class: dragged onto the diagram, placed there */ drag?: string; children: React.ReactNode }) {
  return (
    <div role="treeitem" aria-expanded={open} aria-selected={active} title={title} style={{ paddingLeft: 6 + depth * 12 }}
      draggable={!!drag} onDragStart={drag ? (e) => (e.dataTransfer.setData(CLASS_DRAG, drag), (e.dataTransfer.effectAllowed = "copy")) : undefined}
      className={cn("flex items-center gap-1 py-0.5 pr-2 text-xs", active ? "bg-selection/15 text-text-strong" : "text-text hover:bg-surface-hover")}>
      <button type="button" tabIndex={-1} aria-label={open ? "Close" : "Open"} onClick={onToggle} className={cn("w-3 shrink-0 text-2xs text-text-tertiary", !onToggle && "invisible")}>{open ? "▾" : "▸"}</button>
      <button type="button" onClick={onClick ?? onToggle} className="flex min-w-0 flex-1 items-baseline gap-1.5 truncate text-left">{children}</button>
    </div>
  );
}

/** A package tree of class names: packages by their dots, classes the leaves. */
export interface Pkg { name: string; full: string; pkgs: Map<string, Pkg>; classes: [string, string, string][] }
/** The classes as a tree of packages; `curated`: with the common MultiBody parts in a package of their
 *  own at the top too (`MULTIBODY`; not in a search's, where they would be listed twice). */
export function packageTree(classes: [string, string, string][], curated = true): Pkg {
  const root: Pkg = { name: "", full: "", pkgs: new Map(), classes: [] };
  const at = (parent: Pkg, name: string) => {
    let p = parent.pkgs.get(name);
    if (!p) parent.pkgs.set(name, (p = { name, full: parent.full ? `${parent.full}.${name}` : name, pkgs: new Map(), classes: [] }));
    return p;
  };
  for (const c of classes) {
    // (the folder's own models and its SPICE blocks: packages of their own at the top)
    if (c[2] === "spice") at(root, "SPICE blocks (this folder)").classes.push(c);
    else if (!c[0].includes(".")) at(root, "This folder").classes.push(c);
    else c[0].split(".").slice(0, -1).reduce(at, root).classes.push(c);
  }
  const by = new Map(classes.map((c) => [c[0], c]));
  if (curated) for (const [g, names] of MULTIBODY) ((cs) => cs.length && at(at(root, MULTIBODY_PACKAGE), g).classes.push(...cs))(names.flatMap((n) => (by.has(n) ? [by.get(n)!] : [])));
  return root;
}
/** The top packages in their order: the folder's, the Fabelica library, the library folders', the MSL last. */
export const rank = (n: string) => (n === "This folder" ? 0 : n.startsWith("SPICE") ? 1 : n === "Fabelica" ? 2 : n === MULTIBODY_PACKAGE ? 3 : n === "Modelica" ? 9 : 5);

/** The classes a diagram can place, as a tree of packages: a click places one. */
function LibraryTree() {
  const libraries = useS((s) => s.libraries);
  const [q, setQ] = useState("");
  const [shut, setShut] = useState<Record<string, boolean>>({});
  // (a class with a 3D look, chosen: its look with its class's defaults, below)
  const [look, setLook] = useState<string | null>(null);
  const choose = (name: string) => void placeMo(name).then(() => setLook(useS.getState().lib[symKey(name)]?.shape3d ? name : null), () => setLook(null));
  const hits = useMoClasses(q);
  const searching = !!q.trim();
  const tree = useMemo(() => packageTree(hits, !searching), [hits, searching]);
  // (open at first: the folder's and the Fabelica library's all through, a library folder's top; the MSL's
  // thousands closed until opened; all that a search finds, open)
  // (the common MultiBody parts: their groups' names shown, each opened when wanted)
  const isOpen = (p: Pkg, depth: number, top: string) => searching || (shut[p.full] ?? (top === MULTIBODY_PACKAGE ? depth === 0 : top !== "Modelica" && (rank(top) < 5 || depth === 0)));
  const rows: React.ReactNode[] = [];
  const walk = (p: Pkg, depth: number, top = "") => {
    const pkgs = [...p.pkgs.values()].sort((a, b) => (depth === 0 ? rank(a.name) - rank(b.name) : 0) || a.name.localeCompare(b.name));
    for (const k of pkgs) {
      const o = isOpen(k, depth, top || k.name);
      rows.push(
        <TreeRow key={`p:${k.full}`} depth={depth} open={o} onToggle={() => setShut({ ...shut, [k.full]: !o })} title={k.full}>
          <span className="font-medium text-text-secondary">{k.name === "Modelica" ? "Modelica (MSL)" : k.name}</span>
        </TreeRow>,
      );
      if (o) walk(k, depth + 1, top || k.name);
    }
    for (const [name, desc] of [...p.classes].sort((a, b) => a[0].localeCompare(b[0]))) {
      rows.push(
        <TreeRow key={`c:${p.full}/${name}`} depth={depth} drag={name} active={name === look} onClick={() => choose(name)} title={`${name}${desc ? `: ${desc}` : ""} · click to place, or drag it onto the diagram`}>
          <span className="truncate">{name.split(".").pop()}</span>
        </TreeRow>,
      );
    }
  };
  walk(tree, 0);
  return (
    <>
      <div className="px-2 pb-1"><input aria-label="Search the library" placeholder="Search …" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.stopPropagation()} spellCheck={false} className={INPUT} /></div>
      <div role="tree" aria-label="Library" className="min-h-0 flex-1 overflow-y-auto pb-2">
        {rows.length ? rows : <div className="px-2 py-1 text-xs text-text-tertiary">nothing found</div>}
      </div>
      {look && <ClassLook name={look} onClose={() => setLook(null)} />}
      <div className="border-t border-border px-2 py-1.5 text-2xs text-text-secondary">
        <button type="button" title="The libraries this diagram's classes come from: the project's, yours for every project, those of GitHub; their versions"
          onClick={() => useS.setState({ dialog: { k: "mo-libraries" } })} className="text-text-secondary hover:text-text-strong">
          Libraries…{libraries.length ? ` (${libraries.length} of this project)` : ""}
        </button>
      </div>
    </>
  );
}

/** What a component's connector is connected to (`v101.port_b` → `tank.ports[1]`). */
function partners(items: Item[], ref: string) {
  return items.flatMap((x) => (x.t === "conn" ? (x.a === ref ? [x.b] : x.b === ref ? [x.a] : []) : []));
}
const ARROW = { in: "→", out: "←" } as const;

/** A variable's name in its segments: at its dots, not those in a subscript (`vessel.ports[1].p`). */
const segments = (n: string) => n.match(/(?:[^.[\]]|\[[^\]]*\])+/g) ?? [n];
type VarNode = { name: string; full: string; leaf: boolean; kids: VarNode[] };
/** A part's variables as a tree by their names: its own first, then its parts' (`inlet`, `vessel`). */
function varTree(inst: string, names: string[]): VarNode[] {
  const root: VarNode = { name: inst, full: inst, leaf: false, kids: [] };
  for (const n of names) {
    let node = root, full = inst;
    // (inst "": the model's own variables, not a part's)
    for (const s of segments(inst ? n.slice(inst.length + 1) : n)) {
      full = full ? `${full}.${s}` : s;
      let kid = node.kids.find((k) => k.name === s);
      if (!kid) node.kids.push((kid = { name: s, full, leaf: false, kids: [] }));
      node = kid;
    }
    node.leaf = true;
  }
  const order = (ns: VarNode[]): VarNode[] => [...ns.filter((k) => !k.kids.length), ...ns.filter((k) => k.kids.length)].map((k) => ({ ...k, kids: order(k.kids) }));
  return order(root.kids);
}

/** A variable of the tree: ticked, plotted; its value now, its unit; forced by hand in a run. */
function VarRow({ node, depth, values }: { node: VarNode; depth: number; values: Map<string, number> }) {
  const [open, setOpen] = useState(false);
  const plotted = useS((s) => s.traces.some((t) => t.expr === node.full));
  const unit = useS((s) => s.sim?.units?.[node.full] ?? "");
  const force = useS((s) => s.sim?.forces?.find((f) => f[0] === node.full));
  // (a force is the run's present: at a playback's cursor, its mark stays, the value is the one then)
  const forced = useS((s) => s.forced[node.full]), cursor = useS((s) => (s.at == null ? null : true)); // (whether there is one: not each move)
  const v = values.get(node.full);
  return (
    <>
      {node.leaf ? (
        <div style={{ paddingLeft: 6 + depth * 12 }} className={cn("flex items-center gap-1.5 py-0.5 pr-2 text-xs", forced != null && "bg-status-warning-soft")}>
          <span className="w-3 shrink-0" />
          <input type="checkbox" aria-label={`Plot ${node.full}`} checked={plotted} onChange={(e) => (e.target.checked ? void addTrace(node.full, node.full, unit) : removeTrace(node.full))} />
          <span className={cn("min-w-0 flex-1 truncate font-mono", plotted ? "text-text-strong" : "text-text-secondary")} title={node.full}>{node.name}</span>
          {v != null && <span className={cn("shrink-0 font-mono text-2xs tabular-nums", forced != null ? "text-status-warning" : "text-text")}>{shown(cursor == null ? forced ?? v : v, unit)}{unit && unit !== "\u200b" ? ` ${unit}` : ""}</span>}
          {force && <Manual conn={node.full} boolean={force[1]} />}
        </div>
      ) : (
        <TreeRow depth={depth} open={open} onToggle={() => setOpen(!open)} title={node.full}>
          <span className="font-mono text-text-secondary">{node.name}</span>
        </TreeRow>
      )}
      {open && node.kids.map((k) => <VarRow key={k.full} node={k} depth={depth + 1} values={values} />)}
    </>
  );
}

/** A part of the model tree, open: its parameters (as set, else its class's), then its variables
 *  after a run (a tree), before one its connectors and what they are connected to. */
function PartRows({ inst, it, def, items, vectors }: { inst: string; it: Extract<Item, { t: "sym" }>; def: SymbolDef | undefined; items: Item[]; vectors: string[] | undefined }) {
  const live = useMoValues(inst), values = useMemo(() => new Map(live), [live]);
  const { vals } = splitMods(def?.params ?? [], it.attrs.Modifiers ?? "");
  const tree = useMemo(() => (vectors ? varTree(inst, vectors.filter((n) => n.startsWith(`${inst}.`))) : []), [vectors, inst]);
  return (
    <>
      {(def?.params ?? []).map(([n, dflt, desc]) => (
        <div key={`p:${n}`} style={{ paddingLeft: 18 }} title={desc} className="flex items-baseline gap-1.5 truncate py-0.5 pr-2 text-xs">
          <span className="w-3 shrink-0 text-2xs text-text-tertiary">P</span>
          <span className="font-mono text-text-secondary">{n}</span>
          <span className={cn("min-w-0 flex-1 truncate text-right font-mono text-2xs", vals[n] ? "text-text-strong" : "text-text-tertiary")}>{vals[n] || dflt || "—"}</span>
        </div>
      ))}
      {vectors
        ? tree.map((k) => <VarRow key={k.full} node={k} depth={1} values={values} />)
        : instPins(it, def).map((p) => {
            const ref = p.name ? `${inst}.${p.name}` : inst, to = partners(items, ref);
            return (
              <div key={ref} style={{ paddingLeft: 18 }} className="flex items-baseline gap-1.5 truncate py-0.5 pr-2 text-xs text-text-secondary" title={to.length ? `connected to ${to.join(", ")}` : "not connected"}>
                <span className="w-3 text-text-tertiary">{p.dir ? ARROW[p.dir] : "◆"}</span>
                <span className="font-mono">{p.name || inst}</span>
                <span className="truncate text-2xs text-text-tertiary">{to.length ? to.join(", ") : "—"}</span>
              </div>
            );
          })}
    </>
  );
}

/** The model's own variables (of no part: `x` of `der(x) = …`), after a run. */
function OwnRows({ names }: { names: string[] }) {
  const live = useMoValues(""), values = useMemo(() => new Map(live), [live]);
  const tree = useMemo(() => varTree("", names), [names]);
  return <>{tree.map((k) => <VarRow key={k.full} node={k} depth={0} values={values} />)}</>;
}

/** The model's components: a click selects one; open, its parameters
 *  and, after a run, its variables as a tree (ticked: plotted; forced by hand while it runs);
 *  then the model's own variables. */
function ModelTree() {
  const { items, lib, sel, vectors } = useS(useShallow((s) => ({ items: s.items, lib: s.lib, sel: s.sel, vectors: s.sim?.run && s.mo ? s.sim.run.vectors : undefined })));
  const [opened, setOpened] = useState<Record<string, boolean>>({});
  const parts = useMemo(() => items.flatMap((it, i) => (it.t === "sym" ? [{ i, it }] : [])).sort((a, b) => (a.it.attrs.InstName ?? "").localeCompare(b.it.attrs.InstName ?? "")), [items]);
  // (a variable of no part: the model's own, declared in its text; one of a part not placed, in
  // the Variables panel)
  const own = useMemo(() => (vectors ?? []).filter((n) => !n.includes(".") && !parts.some(({ it }) => ((i) => n === i || n.startsWith(`${i}.`) || n.startsWith(`${i}[`))(it.attrs.InstName ?? ""))), [vectors, parts]);
  return (
    <div role="tree" aria-label="Model" className="min-h-0 flex-1 overflow-y-auto pb-2">
      {parts.map(({ i, it }) => {
        const inst = it.attrs.InstName ?? "", def = defOf(lib, it), o = !!opened[inst];
        return (
          <div key={inst}>
            <TreeRow depth={0} open={o} onToggle={() => setOpened({ ...opened, [inst]: !o })} onClick={() => useS.setState({ sel: [i] })} active={sel.length === 1 && sel[0] === i} title={`${inst}: ${it.sym}${def?.desc ? ` · ${def.desc}` : ""}`}>
              <span className="font-mono">{inst}</span><span className="truncate text-2xs text-text-tertiary">{it.sym.split(".").pop()}</span>
            </TreeRow>
            {o && <PartRows inst={inst} it={it} def={def} items={items} vectors={vectors} />}
          </div>
        );
      })}
      {own.length > 0 && <div className="px-2 pt-2 pb-0.5 text-2xs text-text-tertiary">the model's own</div>}
      {own.length > 0 && <OwnRows names={own} />}
      {!vectors && <div className="px-2 pt-2 text-2xs text-text-tertiary">Run the model (⌘↵): its variables here, ticked to plot.</div>}
    </div>
  );
}

export function MoBrowser() {
  const design = useS((s) => s.moMode === "design");
  const [tab, setTab] = useState<"library" | "model">("library");
  const shown = design ? tab : "model";
  return (
    <aside aria-label="Browser" className={cn("flex shrink-0 flex-col border-r border-border bg-surface-panel", design ? "w-[230px]" : "w-[300px]")}>
      <div className="flex gap-1 px-2 pt-2 pb-1">
        {(design ? (["library", "model"] as const) : (["model"] as const)).map((k) => (
          <button key={k} type="button" aria-pressed={shown === k} onClick={() => setTab(k)}
            className={cn("rounded-control px-2 py-0.5 text-2xs font-medium tracking-wide uppercase", shown === k ? "bg-surface-hover text-text-strong" : "text-text-tertiary hover:text-text-strong")}>
            {k === "library" ? "Library" : design ? "Model" : "Model · variables"}
          </button>
        ))}
      </div>
      {shown === "library" ? <LibraryTree /> : <ModelTree />}
    </aside>
  );
}

/** The model's own 3D look in its properties: its file (`shape3d(file = …)` of its annotation, beside
 *  it), there or not, its path to copy, opened in its program. */
function ModelLook() {
  const { items, path } = useS(useShallow((s) => ({ items: s.items, path: s.path })));
  // (shape3d among __fabelica's entries, its file among its own arguments, `shape3d(up = {0, 0, 1}, file = …)`;
  // not in a comment; its parenthesis matched with its strings blanked, `Part(name = "a (b)")`)
  const file = useMemo(() => {
    const text = blankComments(items.flatMap((x) => (x.t === "raw" ? [x.line] : [])).join("\n")), bare = blankComments(text, true);
    // (the model's own: its annotation is its last element, after its classes' ends, `end Bottle;`)
    const own = /^\s*(?:(?:partial|encapsulated)\s+)*(?:model|block|class)\s+([A-Za-z_]\w*)/m.exec(bare)?.[1];
    const after = Math.max(0, ...[...bare.matchAll(/\bend\s+([A-Za-z_]\w*)\s*;/g)].filter((e) => e[1] !== own && !/^(if|for|when|while)$/.test(e[1])).map((e) => e.index + e[0].length));
    const m = [...bare.slice(after).matchAll(/__fabelica\s*\([\s\S]*?\bshape3d\s*\(/g)].pop(), at = m ? after + m.index + m[0].length : -1;
    return m ? /\bfile\s*=\s*"([^"]+)"/.exec(text.slice(at, at + modParts(bare.slice(at - 1)).args.length))?.[1] : undefined;
  }, [items]);
  // (beside the model, in the folder a run takes, an example's unwritten too; one of no folder: its file as named)
  const dir = dirOf(path);
  const at = !file || file.startsWith("modelica://") || !dir ? file : /^(\/|[A-Za-z]:[\\/])/.test(file) ? file : `${dir.replace(/[\\/]$/, "")}/${file}`;
  const [there, setThere] = useState(true);
  useEffect(() => {
    if (!at || at.startsWith("modelica://") || !dir) return;
    let on = true;
    void invoke<(string | null)[]>("mo_read_looks", { paths: [at] }).then((t) => on && setThere(t[0] != null), () => {});
    return () => void (on = false);
  }, [at, dir]);
  if (!at) return null;
  return (
    <Row label="3D look" hint="its own OpenSCAD, STL or STEP file, its annotation's shape3d: its parts at its components' frames">
      {at.startsWith("modelica://") || !dir ? <span className="break-all font-mono text-2xs text-text-strong" title={dir ? undefined : "beside the model, once it is saved"}>{at}</span> : <LookPath path={at} missing={!there} />}
    </Row>
  );
}

/** A library class's 3D look with its class's defaults, at its start, alone (a run of no time). */
function ClassLook({ name, onClose }: { name: string; onClose: () => void }) {
  const [p, setP] = useState<{ v?: Preview3D; err?: string }>({});
  useEffect(() => {
    let on = true;
    setP({});
    void lookPreview(name, "", 2, false, moScope(useS.getState().items)).then((v) => on && setP({ v }), (e) => on && setP({ err: String(e) }));
    return () => void (on = false);
  }, [name]);
  return (
    <div className="border-t border-border px-2 pt-1.5 pb-2">
      <div className="flex items-baseline gap-1 text-2xs text-text-secondary">
        <span className="min-w-0 flex-1 truncate" title={name}>{name.split(".").pop()} in 3D, as its class has it</span>
        <button type="button" aria-label="Close its look" onClick={onClose} className="text-text-tertiary hover:text-text-strong">×</button>
      </div>
      <div className="mt-1 h-[170px] overflow-hidden rounded-control border border-border">
        {p.v ? <View3D preview={p.v} compact /> : <div className="flex h-full items-center justify-center px-3 text-center text-2xs text-text-tertiary">{p.err ? p.err.split("\n")[0] : "its look at its start…"}</div>}
      </div>
    </div>
  );
}

/** A part's 3D look in its properties: its file (✓, or why not), its parts at their frames, its file to
 *  edit (its own, not a library's), and the look itself at its start, alone, with the part's parameters
 *  (a moment after it is chosen: a run of no time, `mo_look_preview`). */
function LookSection({ it, look }: { it: Extract<Item, { t: "sym" }>; look: NonNullable<SymbolDef["shape3d"]> }) {
  const mods = it.attrs.Modifiers ?? "", [p, setP] = useState<{ v?: Preview3D; err?: string; busy?: boolean }>({});
  useEffect(() => {
    let on = true;
    setP({ busy: true });
    // (one of an array's alone: its `each D = 0.06` D = 0.06)
    const one = modifiers(mods).map((m) => m.replace(/^\s*each\s+/, "")).join(", ");
    const t = setTimeout(() => void lookPreview(it.sym, one, 0, false, moScope(useS.getState().items)).then((v) => on && setP({ v }), (e) => on && setP({ err: String(e) })), 400);
    return () => {
      on = false;
      clearTimeout(t);
    };
  }, [it.sym, mods]);
  return (<>
    <div className={cn(HEAD, "pt-3")}>3D look</div>
    <Row label="File" hint={look.error || (look.path ? "its class's OpenSCAD file" : "drawn by the library's own OpenSCAD file")}>
      {look.path ? <LookPath path={look.path} missing={!!look.error && /no such file|cannot find|not found/i.test(look.error)} error={look.error} /> : <span className={cn("text-xs", look.error ? "text-status-danger" : "text-text-strong")}>{look.error ? `✗ ${look.error}` : "✓ the library's own"}</span>}
    </Row>
    {look.parts.map((x) => (
      <div key={x.name} className="flex items-baseline gap-1.5 px-2 py-0.5 text-2xs">
        <span className="font-mono text-text-strong">{x.name}</span>
        <span className="min-w-0 flex-1 truncate text-text-tertiary">{x.frame === x.name ? "at its frame" : `at ${x.frame}`}{x.density ? ` · density ${x.density}` : ""}{x.mass ? ` · mass ${x.mass}` : ""}{x.into ? ` · into ${x.into}` : ""}</span>
      </div>
    ))}
    <div className="mx-2 mt-1 h-[200px] overflow-hidden rounded-control border border-border" title="Its look at its start, alone, with its parameters here (a run of no time)">
      {p.v ? <View3D preview={p.v} compact /> : <div className="flex h-full items-center justify-center px-3 text-center text-2xs text-text-tertiary">{p.busy ? "its look at its start…" : p.err?.split("\n")[0]}</div>}
    </div>
    {p.v?.note && <div className="px-2 pt-1 text-2xs text-text-tertiary">{p.v.note}</div>}
  </>);
}

function Row({ label, hint, children }: { label: React.ReactNode; hint?: string; children: React.ReactNode }) {
  return (
    <label className="block px-2 py-1">
      <span className="flex items-baseline justify-between gap-2 font-mono text-xs text-text-strong">{label}</span>
      {children}
      {hint && <span className="mt-0.5 block text-2xs leading-snug text-text-tertiary">{hint}</span>}
    </label>
  );
}

/** A label dragged sideways: `value` changed by `step` a pixel (shift: ten times), shown beside it and said
 *  as it goes (`onMove`), taken on release (`onDone`). A click without a drag: the label's (its field). */
function Scrub({ value, step, onMove, onDone, onCancel, children }: { value: number; step: number; onMove?: (v: number) => void; onDone: (v: number) => void; onCancel?: () => void; children: React.ReactNode }) {
  const [now, setNow] = useState<number | null>(null);
  // (the drag's pointer captured by the label: its moves and its end there, out of the window too; one
  // cancelled, or the label gone, sets nothing)
  // (each move by its own distance, ten times with shift as it is then: shift pressed midway changes the rest)
  const drag = useRef<{ id: number; x0: number; x: number; at: number; from: number; v: number | null } | null>(null), dragged = useRef(false);
  const move = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d || e.pointerId !== d.id || (d.v === null && Math.abs(e.clientX - d.x0) < 3)) return;
    d.at += (e.clientX - d.x) * step * (e.shiftKey ? 10 : 1);
    d.x = e.clientX;
    // (by whole steps from where it began, not onto a grid of them: back there, as it was)
    d.v = +(d.from + Math.round((d.at - d.from) / step) * step).toPrecision(12);
    setNow(d.v);
    onMove?.(d.v);
  };
  const end = (e: React.PointerEvent, take: boolean) => {
    const d = drag.current;
    if (!d || e.pointerId !== d.id) return;
    drag.current = null;
    setNow(null);
    dragged.current = d.v !== null;
    // (back where it began: nothing edited)
    if (d.v !== null) void (take && d.v !== d.from ? onDone(d.v) : onCancel?.());
  };
  return (
    // (a field with an edit typed: that edit taken first, as leaving it does, and no drag over it from the value before)
    <span onPointerDown={(e) => void ((dragged.current = false), e.button === 0 && (textField() ? textField()?.blur() : ((drag.current = { id: e.pointerId, x0: e.clientX, x: e.clientX, at: value, from: value, v: null }), e.currentTarget.setPointerCapture(e.pointerId))))}
      onPointerMove={move} onPointerUp={(e) => end(e, true)} onPointerCancel={(e) => end(e, false)} onLostPointerCapture={(e) => end(e, false)}
      // (the click after a drag: not its label's, whose field would take the keys then, ⌘Z among them)
      onClickCapture={(e) => void (dragged.current && ((dragged.current = false), e.preventDefault(), e.stopPropagation()))}
      title="Drag sideways to change it (shift: ten times as fast)" className="cursor-ew-resize select-none">
      {children}{now !== null && <span className="ml-1.5 font-normal tabular-nums text-selection">{now}</span>}
    </span>
  );
}
/** A number's step a pixel when dragged: a hundredth of its order, `300` by 1, `0.08` by 0.0001. */
const stepOf = (v: number) => 10 ** (Math.floor(Math.log10(Math.abs(v) || 1)) - 2);

/** Where a part sits in 3D: x, y, z of what holds it, its FixedTranslation's r (`place3d`; none: one goes
 *  between as it is moved), each typed or dragged by 1 mm a pixel; the parts moving along drawn so in 3D as
 *  it is dragged, its edit on release, undone as any. */
function Position({ inst }: { inst: string }) {
  const items = useS((s) => s.items);
  const [note, setNote] = useState(""), [typed, setTyped] = useState(0);
  // (gone mid-drag, the part another selected: its drag's nudge with it)
  useEffect(() => () => void ((n) => n && !n.done && n.inst === inst && useS.setState({ nudge: null }))(useS.getState().nudge), [inst]);
  const m = mountOf(items, inst);
  if ("why" in m) return (<><div className={cn(HEAD, "pt-3")}>Position</div><div className="px-2 text-2xs leading-snug text-text-tertiary">{m.why}</div></>);
  const r = "by" in m ? m.r : [0, 0, 0], moving = [...movingWith(items, inst, m)];
  const to = (k: number, v: number) => r.map((x, i) => (i === k ? v : x));
  // (an edit's look not come yet, its part drawn where it went: that one kept, this one's edit made without; the
  // look drawn is of the model before it, not of `r`)
  // (the 3D view in a window of its own: none here to draw it, that window's look follows the edit)
  // (a look kept from before drawn: its parts elsewhere than `r` says, none drawn moved on it either)
  const nudge = (k: number, v: number, done = false) => void ((({ nudge: n, view3dOut, lookOwn }) => !n?.done && !view3dOut && lookOwn && useS.setState({ nudge: { inst, frame: m.frame, d: to(k, v).map((x, i) => x - r[i]), moving, done } }))(useS.getState()));
  const set = (k: number, v: number) => {
    // (its drag's nudge gone first: drawn moved no more where this one cannot be drawn; another's edit's kept)
    if (useS.getState().nudge && !useS.getState().nudge?.done) useS.setState({ nudge: null });
    if (Math.round(v * 1e6) === Math.round(r[k] * 1e6)) return void setNote("");
    nudge(k, v, true);
    // (its nudge cleared there, not another's; not made: the field as the part is again)
    void movePart(inst, (now) => now.map((x, i) => (i === k ? v : x))).then((e) => void (setNote(e ?? ""), e && setTyped((n) => n + 1)));
  };
  return (<>
    <div className={cn(HEAD, "pt-3")}>Position</div>
    <div className="px-2 text-2xs leading-snug text-text-tertiary">{"by" in m ? `in m from ${m.frame}: ${m.holder}.r` : `on ${m.frame}: moved, a FixedTranslation goes between (in m)`}{moving.length > 1 ? `; moves ${moving.filter((x) => x !== inst).join(", ")} along` : ""}</div>
    <div className="grid grid-cols-3 gap-1 px-2 py-1">
      {["x", "y", "z"].map((a, k) => (
        <label key={a} className="block min-w-0">
          <span className="font-mono text-xs text-text-strong"><Scrub value={r[k]} step={0.001} onMove={(v) => nudge(k, v)} onDone={(v) => set(k, v)} onCancel={() => void (!useS.getState().nudge?.done && useS.setState({ nudge: null }))}>{a}</Scrub></span>
          {/* (not a number typed: said, the field as it was again) */}
          <Field key={typed} label={`${inst} ${a}`} value={String(r[k])} onDone={(v) => ((x) => (Number.isFinite(x) ? set(k, x) : (setNote(`${a}: ${v} is not a number of metres`), setTyped((n) => n + 1))))(toNumber(v.replace(",", ".")))} />
        </label>
      ))}
    </div>
    {note && <div className="px-2 py-1 text-2xs text-status-danger">{note}</div>}
  </>);
}

/** A field that takes its edit on Enter or when left (Escape: as it was). */
function Field({ value, placeholder, onDone, label, disabled }: { value: string; placeholder?: string; onDone: (v: string) => void; label: string; disabled?: boolean }) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  return (
    <input aria-label={label} disabled={disabled} className={cn(INPUT, disabled && "opacity-60")} value={v} placeholder={placeholder} spellCheck={false} onChange={(e) => setV(e.target.value)} onBlur={() => v !== value && onDone(v)}
      onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") setV(value); }} />
  );
}

/** A signal's hand control (manual mode): forced to a value typed or ticked here while the
 *  run goes; released, the model's or the PLC's again. Nothing where it cannot be forced (in no
 *  signal connection, no run going). */
export function Manual({ conn, boolean }: { conn: string; boolean: boolean }) {
  const forced = useS((s) => s.forced[conn]);
  const can = useS((s) => !!s.mo && !s.mo.done && s.mo.id === s.sim?.run?.id && forceTargets(s, conn).length > 0);
  if (!can) return null;
  const on = forced != null;
  const typed = (el: HTMLInputElement) => moForce(conn, Number(el.value.trim().replace(",", ".")));
  // (held at the run's present value, never the one shown, which is a playback's cursor's or not yet
  // answered since it was cleared: a coupling signal's as the run reports it, a value Set on a paused run
  // in it at once; any other as the run recorded it last. None to be had: nothing forced, said)
  const force = async () => {
    const s = useS.getState(), k = s.sim?.signals?.findIndex((g) => g.name === conn) ?? -1;
    const signal = k >= 0 && s.mo && s.mo.id === s.sim?.run?.id ? s.mo.values[k] : undefined;
    const now = signal ?? (s.mo ? ((await invoke<(number | null)[]>("mo_pick", { run: s.mo.id, names: [conn], at: null }).catch(() => []))[0] ?? undefined) : undefined);
    if (now === undefined) return void message(`${conn} not forced: its present value could not be read.`, { title: "fabelica" });
    moForce(conn, boolean ? (now ? 1 : 0) : (now ?? 0));
  };
  return (
    <span className="inline-flex shrink-0 items-center gap-1">
      <button type="button" aria-pressed={on} aria-label={`${on ? "Release" : "Force"} ${conn} by hand`} title={on ? "By hand: click for automatic again" : "Force by hand (manual mode): held at the run's present value"}
        onClick={() => (on ? moForce(conn, null) : void force())}
        className={cn("inline-flex h-4 w-4 items-center justify-center rounded-control", on ? "bg-status-warning text-surface-panel" : "text-text-tertiary hover:bg-surface-hover hover:text-text-strong")}>
        <Hand className="h-3 w-3" />
      </button>
      {on && (boolean
        ? <input type="checkbox" aria-label={`${conn} by hand`} checked={forced > 0.5} onChange={(e) => moForce(conn, e.target.checked ? 1 : 0)} />
        : <input aria-label={`${conn} by hand`} key={conn} defaultValue={forced != null ? String(forced) : ""} spellCheck={false}
            onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") typed(e.currentTarget); }} onBlur={(e) => typed(e.currentTarget)}
            className="h-4 w-14 rounded-control border border-status-warning-border bg-surface-input px-1 text-right font-mono text-2xs text-text" />)}
    </span>
  );
}

/** A value as the panels show it: four significant digits, kept (its width does not jump as it
 *  changes); a binary one (its unit says so) as 0 or 1. */
const shown = (v: number | undefined, unit?: string) => (v == null ? "—" : unit === "\u200b" ? String(v) : siFixed(v, "", 4));

/** An MCU block's settings (its class's `.mcu.json`): */
type McuConfig = { board: string; stepping: string; firmware: string; program: string; network: string; forward: string[]; port: number | string | null; vcd: boolean; in: string[]; out: string[]; error: string | null };
const BOARDS = ["Pico 2", "Pico 2 W", "W5500-EVB-Pico2"];
/** The settings' writes, one after the other: a later change is not overwritten by an earlier one. */
let mcuWrites: Promise<unknown> = Promise.resolve();

/** An MCU block's settings, its class's `.mcu.json` beside the diagram: board, firmware
 *  (MicroPython's own, downloaded, or a file: a C build), program, network, pins. A change is
 *  written at once, the block's connectors its pins anew; every block of the class takes it. */
function McuSettings({ cls }: { cls: string }) {
  const dir = useS((s) => dirOf(s.path));
  // (the settings with the folder they were read from: another folder's, after a Save As, not shown)
  const [got, setGot] = useState<{ dir: string; cfg: McuConfig } | null>(null);
  const cfg = got && got.dir === dir ? got.cfg : null;
  const [err, setErr] = useState("");
  useEffect(() => {
    setErr("");
    if (!dir) return;
    let on = true, seen = "";
    // (after the writes under way; again when the window comes forward: changed in an editor, the
    // panel shows it, and the block's connectors follow its pins)
    const read = () => void (mcuWrites = mcuWrites.then(() => invoke<McuConfig>("mcu_config", { dir, class: cls }).then((c) => {
      if (!on) return;
      const now = JSON.stringify(c);
      if (seen && now !== seen) void loadSymbols(useS.getState().items, undefined, { force: true }).catch(() => {});
      seen = now;
      setGot({ dir, cfg: c });
      setErr(c.error ?? "");
    }).catch((e) => on && setErr(String(e)))));
    read();
    window.addEventListener("focus", read);
    return () => (on = false, window.removeEventListener("focus", read));
  }, [dir, cls]);
  if (!dir) return <div className="px-2 py-1 text-2xs text-text-secondary">Save the diagram: an MCU block's settings are its .mcu.json beside it.</div>;
  if (!cfg) return err ? <div className="px-2 py-1 text-2xs text-status-danger">{err}</div> : null;
  const write = (c: McuConfig) => {
    setGot({ dir, cfg: c });
    mcuWrites = mcuWrites.then(() => invoke<string | null>("mcu_set_config", { dir, class: cls, config: c })
      .then((e) => { setErr(e ?? ""); void loadSymbols(useS.getState().items, undefined, { force: true }).catch(() => {}); })
      .catch((e) => setErr(String(e))));
  };
  // (an edit as the diagram's, undone and redone with them)
  const save = (change: Partial<McuConfig>) => {
    const [before, next] = [cfg, { ...cfg, ...change }];
    if (JSON.stringify(next) === JSON.stringify(before)) return;
    outsideEdit(`${dir}/${cls}.mcu.json`, () => write(before), () => write(next));
    write(next);
  };
  // (a file picked: relative to the diagram's folder where it is in it, with /)
  const pick = async (name: string, extensions: string[]) => {
    const f = await open({ defaultPath: dir, filters: [{ name, extensions }] }).catch(() => null);
    if (typeof f !== "string") return null;
    const p = f.replace(/\\/g, "/"), d = dir.replace(/\\/g, "/").replace(/\/$/, "") + "/";
    return p.startsWith(d) ? p.slice(d.length) : p;
  };
  const pins = (v: string) => v.split(/[\s,;]+/).filter(Boolean).map((p) => p.toUpperCase());
  const micro = cfg.firmware.toLowerCase() === "micropython";
  const debug = cfg.firmware.toLowerCase() === "micropython debugger";
  const browse = (label: string, onPick: () => void) => (
    <button type="button" aria-label={label} title={label} onClick={onPick} className="h-6 shrink-0 rounded-control border border-border-control px-1.5 text-2xs text-text hover:bg-surface-hover">…</button>
  );
  return (
    <>
      <div className={cn(HEAD, "pt-3")}>Microcontroller</div>
      <div className="px-2 pb-1 text-2xs leading-snug text-text-secondary">{cls}.mcu.json: what every {cls} block runs and its pins.</div>
      <Row label="Board" hint="an RP2350 (its Arm cores); the Pico 2 W has the WiFi, the W5500-EVB-Pico2 Ethernet (its W5500 at GP16 to GP21)">
        <select aria-label="Board" value={cfg.board} className={INPUT} onChange={(e) => save({ board: e.target.value, ...(e.target.value === BOARDS[0] && { network: "none", forward: [] }) })}>
          {BOARDS.map((b) => <option key={b} value={b}>{b}</option>)}
        </select>
      </Row>
      <Row label="Logic analyzer" hint="its pins' levels recorded to the nanosecond, written as <instance>.vcd beside the diagram when a run ends: open it in PulseView or GTKWave (latency, jitter, a protocol)">
        <label className="flex items-center gap-1.5 text-2xs text-text">
          <input type="checkbox" aria-label="Record its pins as VCD" checked={cfg.vcd} onChange={(e) => save({ vcd: e.target.checked })} />
          Record its pins (VCD)
        </label>
      </Row>
      <Row label="Stepping" hint="the RP2350's: A4, made since 2025; A2, the first Pico 2s, with the erratum E9 (once high, an input pin with its pull-down stays at 2.2 V and reads 1)">
        <select aria-label="Stepping" value={cfg.stepping} className={INPUT} onChange={(e) => save({ stepping: e.target.value })}>
          <option value="A4">A4</option>
          <option value="A2">A2 (erratum E9)</option>
        </select>
      </Row>
      <Row label="Firmware" hint="MicroPython: the official build for the board, downloaded on the first run; with debugger: GHI's build with its source-level debugger for VS Code (breakpoints, stepping), its debug channel at the USB port + 1; a file: a C build (.uf2, .hex) beside the diagram, or a MicroPython of your own">
        <span className="flex items-center gap-1">
          <select aria-label="Firmware" value={debug ? "debugger" : micro ? "micropython" : "file"} className={INPUT} onChange={(e) => {
            if (e.target.value === "micropython") return save({ firmware: "MicroPython" });
            if (e.target.value === "debugger") return save({ firmware: "MicroPython debugger", network: "none", forward: [] });
            void pick("Firmware", ["uf2", "hex"]).then((f) => f && save({ firmware: f }));
          }}>
            <option value="micropython">MicroPython 1.29</option>
            <option value="debugger">MicroPython 1.29 with debugger (VS Code)</option>
            <option value="file">{micro || debug ? "A firmware file…" : cfg.firmware}</option>
          </select>
          {!micro && !debug && browse("Another firmware file", () => void pick("Firmware", ["uf2", "hex"]).then((f) => f && save({ firmware: f })))}
        </span>
      </Row>
      {(debug || !micro) && (
        <Row label="VS Code" hint={debug
          ? "installs the debugger's extension (Fab21's) and MicroPico in VS Code, and writes the two ports into the folder's .vscode/settings.json; then in VS Code: MicroPico: Initialize MicroPico project once, run in Real time, a breakpoint, F5"
          : "a C firmware: installs Cortex-Debug in VS Code and writes a launch.json that attaches it to the chip's GDB server (the port after its USB serial's), the ELF beside the .uf2 for its symbols; then run in Real time and F5 in VS Code"}>
          <button type="button" className="h-6 rounded-control border border-border-control px-2 text-2xs text-text hover:bg-surface-hover" onClick={() => {
            setErr("setting up VS Code…");
            void invoke<string>("mcu_setup_vscode", { dir, class: cls }).then((done) => (setErr(""), void message(done, { title: "VS Code set up for debugging" })), (e) => setErr(String(e)));
          }}>Set up VS Code for debugging</button>
        </Row>
      )}
      <Row label="Program" hint="with MicroPython, the program it runs (the other .py files of its folder go onto the chip too); saved during a run, the chip restarts with it. With the debugger, the one F5 puts on the chip, a board's that keeps its flash. A C build: none">
        <span className="flex items-center gap-1">
          <Field label="Program" value={cfg.program} placeholder="none: the REPL" onDone={(v) => save({ program: v.trim() })} />
          {browse("Pick the program", () => void pick("Python", ["py"]).then((f) => f && save({ program: f })))}
        </span>
      </Row>
      <Row label="Network" hint="NAT: the Pico 2 W's WiFi, the W5500-EVB-Pico2's Ethernet, on a network to this computer (10.0.2.2)">
        <select aria-label="Network" value={cfg.network} disabled={cfg.board === BOARDS[0]} className={INPUT} onChange={(e) => save({ network: e.target.value, ...(e.target.value !== "nat" && { forward: [] }) })}>
          <option value="none">none</option>
          <option value="nat">NAT to this computer</option>
        </select>
      </Row>
      {cfg.network === "nat" && (
        <Row label="Ports in" hint="ports of this computer forwarded to the chip's, this computer's:the chip's (8080:80: http://localhost:8080 reaches a web server on the chip); on localhost only, else an address before it (0.0.0.0:5020:502: from the whole network, a PLC's Modbus client)">
          <Field label="Ports in" value={cfg.forward.join(", ")} placeholder="8080:80" onDone={(v) => save({ forward: v.split(/[\s,]+/).filter(Boolean) })} />
        </Row>
      )}
      <Row label="USB port" hint="the TCP port its USB serial is served at while a run goes, RFC 2217: pyserial-miniterm --raw rfc2217://localhost:2217 for the REPL, mpremote connect rfc2217://localhost:2217 run or cp (none: a board's and a debugger's at 2217 or the next free one, in the log; a program's not served). A debugger's debug channel at the next port">
        <Field label="USB port" value={cfg.port == null ? "" : String(cfg.port)} placeholder="2217, or the next free" onDone={(v) => save({ port: v.trim() === "" ? null : /^\d+$/.test(v.trim()) ? Number(v.trim()) : v.trim() })} />
      </Row>
      <Row label="Input pins" hint="its pins the model sets, GP0 to GP29: GP26 to GP28 ADC, the others digital">
        <Field label="Input pins" value={cfg.in.join(", ")} placeholder="GP26, GP14" onDone={(v) => save({ in: pins(v) })} />
      </Row>
      <Row label="Output pins" hint="its pins the model reads: each one's mean voltage over a step (a PWM's duty times 3.3 V)">
        <Field label="Output pins" value={cfg.out.join(", ")} placeholder="GP15" onDone={(v) => save({ out: pins(v) })} />
      </Row>
      {err && <div className="px-2 py-1 text-2xs text-status-danger">{err}</div>}
    </>
  );
}

/** A link into the manual, offline in the browser: `page` one of its pages, `#…` a place on it. */
function ManualLink({ page, children }: { page: string; children: React.ReactNode }) {
  return <button type="button" className="mt-0.5 text-2xs text-text-secondary underline hover:text-text-strong" onClick={() => void invoke("open_manual", { page }).catch((e) => message(String(e), { kind: "error" }))}>{children}</button>;
}

/** The properties of the selected component: its name, parameters, inputs (connected,
 *  or a value of their own), outputs and ports; in a run its latest values. Nothing selected: the
 *  model's experiment. */
export function MoInspector() {
  const { items, sel, lib, units, show3d } = useS(useShallow((s) => ({ items: s.items, sel: s.sel, lib: s.lib, units: s.sim?.units, show3d: s.show3d })));
  const idx = sel.length === 1 ? sel[0] : -1, it = items[idx];
  const [exp, setExp] = useState<[number, number, string] | null>(null);
  const [note, setNote] = useState("");
  // (the experiment is in the model's text, not its parts: asked again when that changes)
  const text = useMemo(() => items.flatMap((x) => (x.t === "raw" ? [x.line] : [])).join("\u0000"), [items]);
  const part = it?.t === "sym";
  useEffect(() => {
    if (part) return;
    let on = true;
    void invoke<[number, number, string]>("mo_experiment", { items: useS.getState().items }).then((e) => on && setExp(e)).catch(() => on && setExp(null));
    return () => void (on = false);
  }, [text, part]);
  useEffect(() => setNote(""), [idx]);
  // (an example's: its entry in the manual, by the model's name)
  // (at a line's start: after a `within …;` or a comment too)
  const model = useMemo(() => /(?:^|[\n\u0000])\s*(?:partial\s+)?model\s+(\w+)/.exec(text)?.[1] ?? "", [text]);
  const [page, setPage] = useState<string | null>(null);
  useEffect(() => {
    let on = true;
    void invoke<string | null>("example_page", { name: model }).then((p) => on && setPage(p)).catch(() => on && setPage(null));
    return () => void (on = false);
  }, [model]);
  const values = useMoValues(part ? it.attrs.InstName ?? "" : null);
  const shell = (title: string, sub: string, body: React.ReactNode, actions?: React.ReactNode) => (
    <aside aria-label="Properties" className="flex w-[260px] shrink-0 flex-col overflow-y-auto border-l border-border bg-surface-panel pb-2">
      <div className={HEAD}>Properties</div>
      <div className="px-2 pb-1"><div className="truncate font-mono text-sm font-medium text-text-strong">{title}</div><div className="text-2xs leading-snug text-text-secondary">{sub}</div>{actions}</div>
      {body}
      {note && <div className="px-2 py-1 text-2xs text-status-danger">{note}</div>}
    </aside>
  );
  if (it?.t === "conn") return shell("Connection", `${it.a} – ${it.b}`, null);
  if (it?.t !== "sym") {
    // (StopTime alone: the Interval as the model has it, none: 500 steps of the new StopTime)
    // (the diagram as it is when set; edited meanwhile: not overwritten with the one before)
    const set = (stop: number, interval: number | null) => {
      const at = useS.getState().items;
      void invoke<Item[]>("mo_set_experiment", { items: at, stop, interval }).then((next) => (useS.getState().items === at ? (setNote(""), commit(next, [])) : setNote("the diagram changed meanwhile: set it again")), (e) => setNote(String(e)));
    };
    return shell("Model", sel.length > 1 ? `${sel.length} items selected` : "Select a component for its properties. The experiment is what Simulate runs.", exp && (<>
      <Row label="StopTime" hint="simulated seconds a run in Simulate goes"><Field label="StopTime" value={String(exp[0])} onDone={(v) => set(Number(v.replace(",", ".")), null)} /></Row>
      <Row label="Interval" hint="seconds per step: what a run records and its pace in Real time, a SPICE block's step (the OPC UA client polls every 100 ms)"><Field label="Interval" value={String(exp[1])} onDone={(v) => set(exp[0], Number(v.replace(",", ".")))} /></Row>
      <ModelLook />
      <Row label="Solver" hint="explicit: the fastest, for most plants; implicit (BDF): a stiff model, one that crawls or stops otherwise (a fast controller, a heating loop); Euler: the textbook methods with a fixed step, the Interval">
        <select aria-label="Solver" value={exp[2]} className={INPUT} onChange={(e) => {
          const at = useS.getState().items;
          void invoke<Item[]>("mo_set_solver", { items: at, solver: e.target.value }).then((next) => (useS.getState().items === at ? (setNote(""), commit(next, [])) : setNote("the diagram changed meanwhile: set it again")), (er) => setNote(String(er)));
        }}>
          <option value="rk">explicit (fast)</option>
          <option value="bdf">implicit BDF (stiff models)</option>
          <option value="auto">automatic</option>
          <option value="euler">Euler, explicit (fixed step)</option>
          <option value="implicit-euler">Euler, implicit (fixed step)</option>
        </select>
      </Row>
    </>), page ? <ManualLink page={page}>This example in the manual</ManualLink> : undefined);
  }
  const inst = it.attrs.InstName ?? "", def = defOf(lib, it);
  const pins = instPins(it, def).filter((p) => p.name), inputs = pins.filter((p) => p.dir === "in"), outputs = pins.filter((p) => p.dir === "out"), ports = pins.filter((p) => !p.dir);
  // (an input not connected takes a value of its own, a modifier `u = 0.5`;
  // not a vector's element, `u[1] = …` is no modifier)
  const params: [string, string, string][] = [...(def?.params ?? []), ...inputs.filter((p) => !p.el).map((p): [string, string, string] => [p.name, "", "input"])];
  const { vals, rest } = splitMods(params, it.attrs.Modifiers ?? "");
  const marks = parseEstimate(it.attrs.Estimate);
  const now = new Map(values);
  // (its fluid ports' media: the packages of its class they are redeclared to, `Medium`)
  // (its class's: a vector connector of no elements, nPorts = 0, still has its medium)
  const media = [...new Set((def?.pins ?? []).flatMap((p) => (p.domain === "fluid" && p.medium ? [p.medium] : [])))];
  // (as the component dialog edits it: a new name renames the connections and text naming it)
  const write = (name: string, v: Record<string, string>, r: string) => {
    const out = editMo(items, it, name, params, v, r);
    if (typeof out === "string") return setNote(out);
    setNote("");
    if (out !== items) commit(out, [idx]);
  };
  const setMods = (v: Record<string, string>, r: string) => write(inst, v, r);
  const live = (n: string) => (values.length ? <span className="font-normal tabular-nums text-selection">{shown(now.get(`${inst}.${n}`), units?.[`${inst}.${n}`])}{units?.[`${inst}.${n}`] ? ` ${units[`${inst}.${n}`]}` : ""}</span> : null);
  const pinRow = (p: SymbolDef["pins"][number]) => {
    const to = partners(items, `${inst}.${p.name}`);
    return (
      <div key={p.name} className="flex items-baseline gap-1.5 px-2 py-0.5 text-xs">
        <span className="font-mono text-text-strong">{p.name}</span>
        <span className="min-w-0 flex-1 truncate text-2xs text-text-tertiary" title={to.join(", ")}>{to.length ? `${p.dir === "in" ? "from" : "to"} ${to.join(", ")}` : "not connected"}</span>
        {live(p.name)}
      </div>
    );
  };
  const others = values.filter(([n]) => !pins.some((p) => n === `${inst}.${p.name}` || n.startsWith(`${inst}.${p.name}.`)));
  // (its dialog's: a tab's parameters and start values folded away, `Animation`; its start values, a
  // joint's angle, each `phi(start = …, fixed = true)` kept apart from the other modifiers)
  const tabOf = new Map(def?.tabs ?? []), tabs = [...new Set((def?.tabs ?? []).map(([, t]) => t))], starts = def?.starts ?? [];
  // (one of start and fixed alone the start field's; one with more, `phi(start = 0, nominal = 2)`, among
  // the other modifiers too, its start the field's: the field sets that, the rest left as written)
  // (one that binds it too, `phi(start = 0.3) = 1`, not the field's alone)
  const argsOf = (m: string) => modifiers(modParts(m).args);
  // (a start value written dotted, `phi.start = 0.3`, read as its own modifier's)
  const isStart = (m: string) => starts.some(([n]) => startOfMod(n).test(m)), restList = starts.reduce((l, [n]) => foldDotted(l, n), modifiers(rest));
  const fieldOnly = (m: string) => isStart(m) && !modParts(m).tail.trim() && argsOf(m).every((a) => /^(start|fixed)\s*=/.test(a));
  const startMods = restList.filter(fieldOnly), otherRest = restList.filter((m) => !fieldOnly(m)).join(", ");
  // (one of a start value's typed here, `phi(fixed = false)`: into the start field's, not a second of it;
  // its own arguments over the field's of their names)
  // (its name where it is the variable's own, `phi(…)`, `phi = 2`; not one of its attributes, `phi.nominal = 2`)
  const nameOf = (m: string) => /^\s*(?:each\s+|final\s+)*([A-Za-z_]\w*)\s*(?=[(=]|$)/.exec(m)?.[1] ?? "", key = (a: string) => a.split("=")[0].trim();
  const withHidden = (typed: string) => {
    const list = modifiers(typed), keep = startMods.filter((h) => !list.some((m) => nameOf(m) === nameOf(h)));
    return [...keep, ...list.map((m) => {
      const h = startMods.find((x) => nameOf(x) === nameOf(m)), n = nameOf(m);
      if (!h) return m;
      const paren = /^[^=]*\(/.test(m), own = paren ? argsOf(m) : [], head = /^\s*((?:each\s+|final\s+)*)/.exec(m)?.[1] ?? "", tail = paren ? modParts(m).tail : m.trimStart().slice(head.length + n.length);
      return `${head}${n}(${[...argsOf(h).filter((a) => !own.some((t) => key(t) === key(a))), ...own].join(", ")})${tail}`;
    })].join(", ");
  };
  const startOf = (n: string) => ((m) => (m ? argsOf(m).find((x) => /^start\s*=/.test(x))?.replace(/^start\s*=\s*/, "") ?? "" : ""))(restList.find((m) => startOfMod(n).test(m)));
  const setStart = (n: string, v: string) => setMods(vals, withStart(restList, n, v).join(", "));
  const startRow = ([n, dflt, desc]: [string, string, string]) => (
    <Row key={`start ${n}`} label={<>{n}{live(n)}</>} hint={`${desc ? `${desc}: ` : ""}its value at the start`}>
      <Field label={`${n} start`} value={startOf(n)} placeholder={dflt || "0"} onDone={(v) => setStart(n, v)} />
    </Row>
  );
  const paramRow = ([n, dflt, desc]: [string, string, string]) => {
    // (≈: estimated from measured data, between its bounds, in the Identification tab)
    const mark = marks.get(n), v = toNumber(vals[n] || dflt), delay = isDelay(it.sym, n);
    const mark_ = (m: { min: number; max: number } | null) => commit(setMark(items, idx, n, m), [idx]);
    return (
      <Fragment key={n}>
        <Row label={<>{Number.isFinite(v) ? <Scrub value={v} step={def?.ints?.includes(n) ? Math.max(1, stepOf(v)) : stepOf(v)} onDone={(x) => setMods({ ...vals, [n]: String(x) }, rest)}>{n}</Scrub> : n}{live(n)}</>} hint={desc}>
          <span className="flex items-center gap-1">
            <Field label={n} value={vals[n] ?? ""} placeholder={dflt} onDone={(v) => setMods({ ...vals, [n]: v }, rest)} />
            <button type="button" aria-label={`Estimate ${n} from measured data`} aria-pressed={!!mark} disabled={!mark && !Number.isFinite(v)}
              title={mark ? "estimated from measured data (Identification tab): click to hold it" : Number.isFinite(v) ? "estimate it from measured data (Identification tab)" : "a number first: it is where the estimate starts"}
              onClick={(e) => { e.preventDefault(); mark_(mark ? null : defaultBounds(v, delay)); }}
              className={cn("h-6 w-6 shrink-0 rounded-control font-mono text-sm disabled:opacity-40", mark ? "bg-selection/25 text-text-strong" : "text-text-tertiary hover:bg-surface-hover hover:text-text-strong")}>≈</button>
          </span>
        </Row>
        {mark && (
          <div className="flex items-center gap-1 px-2 pb-1.5 text-2xs text-text-tertiary">
            <span className="shrink-0">{delay ? "a dead time, between" : "estimated between"}</span>
            <Field label={`${n}: least estimate`} value={Number.isFinite(mark.min) ? String(mark.min) : ""} onDone={(x) => Number.isFinite(toNumber(x)) && !(toNumber(x) >= mark.max) && mark_({ ...mark, min: toNumber(x) })} />
            <span className="shrink-0">and</span>
            <Field label={`${n}: largest estimate`} value={Number.isFinite(mark.max) ? String(mark.max) : ""} onDone={(x) => Number.isFinite(toNumber(x)) && !(toNumber(x) <= mark.min) && mark_({ ...mark, max: toNumber(x) })} />
          </div>
        )}
      </Fragment>
    );
  };
  // (a part of the Fabelica library: its entry in the manual's reference, by its class's full name)
  const ref = it.sym.startsWith("Fabelica.") ? <ManualLink page={`reference/library.html#${it.sym.toLowerCase().replaceAll(".", "-")}`}>{it.sym.split(".").pop()} in the manual</ManualLink> : undefined;
  return shell(inst, `${it.sym}${def?.desc ? ` · ${def.desc}` : ""}`, (<>
    <Row label="Name"><Field label="Name" value={inst} onDone={(v) => write(v, vals, rest)} /></Row>
    {def?.desc?.endsWith(".mcu.json") && <McuSettings key={it.sym} cls={it.sym} />}
    {show3d && pins.some((p) => p.name === "frame_a") && <Position key={inst} inst={inst} />}
    {!!def?.params?.some(([n]) => !tabOf.has(n)) && <div className={cn(HEAD, "pt-3")}>Parameters</div>}
    {(def?.params ?? []).filter(([n]) => !tabOf.has(n)).map(paramRow)}
    {starts.some(([n]) => !tabOf.has(n)) && <div className={cn(HEAD, "pt-3")}>Initial values</div>}
    {starts.filter(([n]) => !tabOf.has(n)).map(startRow)}
    {tabs.map((t) => (
      <details key={t} className="pt-1">
        <summary className={cn(HEAD, "cursor-pointer select-none")}>{t}</summary>
        {(def?.params ?? []).filter(([n]) => tabOf.get(n) === t).map(paramRow)}
        {starts.filter(([n]) => tabOf.get(n) === t).map(startRow)}
      </details>
    ))}
    {def?.shape3d && <LookSection it={it} look={def.shape3d} />}
    {!!media.length && <div className={cn(HEAD, "pt-3")}>Medium</div>}
    {media.map((p) => {
      const now = redeclaredTo(it.attrs.Modifiers ?? "", p);
      return it.sym === NET ? (
        <Row key={p} label={p} hint="the medium of every component connected to this net element (written into them)">
          <select aria-label="Medium of the net" className={INPUT} value={now ?? NET_MEDIUM}
            onChange={(e) => commit(items.map((x, i) => (i === idx && x.t === "sym" ? { ...x, attrs: { ...x.attrs, Modifiers: redeclare(x.attrs.Modifiers ?? "", p, e.target.value) } } : x)), [idx])}>
            {[...MEDIA, ...(now && !MEDIA.some(([m]) => m === now) ? [[now, now] as [string, string]] : [])].map(([m, label]) => <option key={m} value={m}>{label}</option>)}
          </select>
        </Row>
      ) : (
        <Row key={p} label={p} hint={now ? "set by its net's net element (or by hand in the Text view)" : "its class's: place a NetMedium (Fabelica.Process.Net) in its net to set it"}>
          <span className="font-mono text-xs text-text-strong" title={now}>{now ? mediumName(now) : "default"}</span>
        </Row>
      );
    })}
    {!!inputs.length && <div className={cn(HEAD, "pt-3")}>Inputs</div>}
    {inputs.map((p) => {
      const to = partners(items, `${inst}.${p.name}`);
      return to.length || p.el ? pinRow(p) : (
        <Row key={p.name} label={<>{p.name}{live(p.name)}</>} hint={`not connected: its value here, as a preset (none: ${p.start || (p.domain === "bool" ? "false" : "0")}); in Real time by hand in its faceplate`}>
          <Field label={`Input ${p.name}`} value={vals[p.name] ?? ""} placeholder={`${p.start || (p.domain === "bool" ? "false" : "0")} (or connect it)`} onDone={(v) => setMods({ ...vals, [p.name]: v }, rest)} />
        </Row>
      );
    })}
    {!!outputs.length && <div className={cn(HEAD, "pt-3")}>Outputs</div>}
    {outputs.map(pinRow)}
    {!!ports.length && <div className={cn(HEAD, "pt-3")}>Ports</div>}
    {ports.map(pinRow)}
    {!!others.length && <div className={cn(HEAD, "pt-3")}>Values</div>}
    {others.map(([n, v]) => (
      <div key={n} className="flex items-baseline justify-between gap-2 px-2 py-0.5 font-mono text-xs"><span className="truncate text-text-secondary">{n.slice(inst.length + 1)}</span><span className="tabular-nums text-selection">{shown(v, units?.[n])}{units?.[n] ? ` ${units[n]}` : ""}</span></div>
    ))}
    <Row label="Other modifiers" hint="as Modelica writes them: start = 1, min = 0"><Field label="Other modifiers" value={otherRest} onDone={(v) => setMods(vals, withHidden(v.trim()))} /></Row>
  </>), (
    <div className="flex flex-wrap items-baseline gap-x-3">
      <button type="button" onClick={() => void openClass(it.sym)} className="mt-1 text-2xs text-text-secondary underline-offset-2 hover:text-text-strong hover:underline" title="Its class's model in a window of its own (a diagram of the folder to edit; a library's as text)">Open class ↗</button>
      {ref}
    </div>
  ));
}

/** A faceplate's size: fixed (its values scroll), so its place is worked out before it is drawn. */
const PLATE: [number, number] = [230, 200];

/** A component's faceplate over the diagram: its live values while the run goes; it stays
 *  open, moved by its head, until closed. Not placed yet: not shown. */
function Faceplate({ inst, at, onMove }: { inst: string; at: [number, number] | undefined; onMove: (p: [number, number]) => void }) {
  const { it, def, units } = useS(useShallow((s) => {
    const it = s.items.find((x): x is Extract<Item, { t: "sym" }> => x.t === "sym" && x.attrs.InstName === inst);
    return { it, def: it ? defOf(s.lib, it) : undefined, units: s.sim?.units };
  }));
  const values = useMoValues(inst), forced = useS((s) => s.forced), forces = useS((s) => s.sim?.forces), cursor = useS((s) => (s.at == null ? null : true));
  const drag = useRef<{ x: number; y: number; at: [number, number] } | null>(null);
  if (!it || !at) return null;
  const mine = (n: string) => (n === inst ? inst : n.slice(inst.length + 1));
  const dir = new Map((def?.pins ?? []).map((p) => [p.name, p.dir]));
  // (its signal connectors, Real and Boolean: forced by hand here)
  const signal = new Map((def?.pins ?? []).filter((p) => p.dir && (p.domain === "real" || p.domain === "bool")).map((p) => [p.name, p.domain === "bool"]));
  return (
    <div role="dialog" aria-label={`Faceplate ${inst}`} style={{ left: at[0], top: at[1], width: PLATE[0], height: PLATE[1] }}
      className="pointer-events-auto absolute flex flex-col overflow-hidden rounded-float border border-border bg-surface-panel/95 text-xs shadow-float backdrop-blur">
      <div className="flex cursor-move items-center gap-2 border-b border-border bg-surface-panel-head px-2 py-1"
        onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); drag.current = { x: e.clientX, y: e.clientY, at }; }}
        onPointerMove={(e) => { const d = drag.current; if (d) onMove([d.at[0] + e.clientX - d.x, d.at[1] + e.clientY - d.y]); }}
        onPointerUp={() => (drag.current = null)}>
        <span className="font-mono font-medium text-text-strong">{inst}</span>
        <span className="min-w-0 flex-1 truncate text-2xs text-text-tertiary">{it.sym.split(".").pop()}</span>
        <button type="button" aria-label={`Close the faceplate of ${inst}`} onPointerDown={(e) => e.stopPropagation()} onClick={() => closeFaceplate(inst)} className="px-1 text-text-tertiary hover:text-text-strong">×</button>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto py-1">
        {values.map(([n, v]) => {
          // (forced by hand: a signal connector, or a value the part's class binds, `tank.level`)
          const d = dir.get(mine(n).split(".")[0]), boolean = signal.get(mine(n)) ?? forces?.find((x) => x[0] === n)?.[1], f = forced[n];
          return (
            <div key={n} className={cn("flex items-center gap-2 px-2 py-0.5 font-mono", f != null && "bg-status-warning-soft")}>
              <span className="w-3 text-text-tertiary">{d ? ARROW[d] : ""}</span>
              <span className="min-w-0 flex-1 truncate text-text-secondary" title={n}>{mine(n)}</span>
              <span className={cn("tabular-nums", f != null ? "text-status-warning" : "text-text-strong")} title={f != null ? (cursor == null ? `by hand; the model: ${shown(v, units?.[n])}` : `by hand now: ${shown(f, units?.[n])}`) : undefined}>{shown(cursor == null ? f ?? v : v, units?.[n])}</span>
              {units?.[n] && <span className="text-2xs text-text-tertiary">{units[n]}</span>}
              {boolean != null && <Manual conn={n} boolean={boolean} />}
            </div>
          );
        })}
        {!values.length && <div className="px-2 py-1 text-text-tertiary">No values: run the diagram.</div>}
      </div>
    </div>
  );
}

/** Real time: the faceplates open over the diagram (a click on a component opens its own). A new
 *  one is placed by z3 (layout.rs): near its component, apart from the faceplates there and the
 *  diagram's components where there is room, on the canvas; those there stay where they are. */
export function Faceplates() {
  const faceplates = useS((s) => s.faceplates);
  const [at, setAt] = useState<Record<string, [number, number]>>({});
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const todo = faceplates.filter((f) => !at[f]), el = ref.current;
    if (!todo.length || !el) return;
    const area: [number, number] = [el.clientWidth, el.clientHeight], parts = componentsOnScreen();
    const r = (b: number[]) => b.map(Math.round);
    const fixed = faceplates.filter((f) => at[f]).map((f) => r([at[f][0], at[f][1], at[f][0] + PLATE[0], at[f][1] + PLATE[1]]));
    const boxes = todo.map((f) => [PLATE, r(parts.get(f) ?? [area[0] / 2, area[1] / 2, area[0] / 2, area[1] / 2])]);
    let on = true;
    // (no room for all apart: cascaded from the top left, as before)
    void invoke<[number, number][] | null>("layout_boxes", { layout: { area: r(area), boxes, fixed, avoid: [...parts.values()].map(r), gap: 8 } }).catch(() => null)
      .then((pos) => on && setAt((a) => ({ ...a, ...Object.fromEntries(todo.map((f, k) => [f, pos?.[k] ?? [16 + 24 * k, 16 + 24 * k]])) })));
    return () => void (on = false);
  }, [faceplates, at]);
  // (closed: its place forgotten, opened again it is placed anew)
  useEffect(() => setAt((a) => (Object.keys(a).every((f) => faceplates.includes(f)) ? a : Object.fromEntries(Object.entries(a).filter(([f]) => faceplates.includes(f))))), [faceplates]);
  return (
    <div ref={ref} className="pointer-events-none absolute inset-0 z-10">
      {faceplates.map((f) => <Faceplate key={f} inst={f} at={at[f]} onMove={(p) => setAt((a) => ({ ...a, [f]: p }))} />)}
    </div>
  );
}

/** A graphic's attribute as written in it (`lineColor`): its value's text; none: not given. */
const attrOf = (src: string, key: string) =>
  modifiers(src.slice(src.indexOf("(") + 1, src.lastIndexOf(")"))).map((m) => /^\s*(\w+)\s*=\s*([\s\S]*)$/.exec(m)).find((m) => m?.[1] === key)?.[2].trim();
/** A Modelica color `{r, g, b}` as an HTML one, and back. */
const hexOf = (v?: string) => ((c) => (c?.length === 3 ? `#${c.map((x) => Math.max(0, Math.min(255, x)).toString(16).padStart(2, "0")).join("")}` : undefined))(v?.match(/-?\d+/g)?.map(Number));
const rgbOf = (h: string) => `{${[1, 3, 5].map((k) => parseInt(h.slice(k, k + 2), 16)).join(", ")}}`;
const LINE_PATTERNS = ["Solid", "Dash", "Dot", "DashDot", "DashDotDot", "None"];
const FILL_PATTERNS = ["None", "Solid", "Horizontal", "Vertical", "Cross", "Forward", "Backward", "CrossDiag", "HorizontalCylinder", "VerticalCylinder", "Sphere"];
const ARROWS = ["None", "Open", "Filled", "Half"];

/** The Icon view's Properties: the selected graphic's line, fill and text as Modelica has them
 *  (lineColor, fillPattern, textString …), changed here and written into the graphic. */
export function IconInspector() {
  const { items, sel } = useS(useShallow((s) => ({ items: s.items, sel: s.sel })));
  const i = sel.length === 1 ? sel[0] : -1, it = items[i];
  const shell = (title: string, body: React.ReactNode) => (
    <aside aria-label="Properties" className="flex w-[260px] shrink-0 flex-col overflow-y-auto border-l border-border bg-surface-panel pb-2">
      <div className={HEAD}>Properties</div>
      <div className="px-2 pb-1 font-mono text-sm font-medium text-text-strong">{title}</div>
      {body}
    </aside>
  );
  if (it?.t !== "draw" || !it.src) return shell("Icon", <div className="px-2 text-2xs leading-snug text-text-secondary">Select a graphic for its line, fill and text. The toolbar draws lines, rectangles, ellipses, polygons and texts; a selected graphic's points are dragged by their squares.</div>);
  const src = it.src, get = (k: string) => attrOf(src, k);
  // (written into the graphic; changed meanwhile, by a drag or an undo: not over that)
  const set = (key: string, value: string | null) => void invoke<[string, MoShape] | null>("mo_graphic", { src, key, value }).then((r) => {
    const now = useS.getState().items;
    if (r && now[i] === it) commit(now.map((x, k) => (k === i ? { ...it, src: r[0], mo: r[1] } : x)), [i]);
  });
  const color = (key: string, label: string, fallback?: string) => (
    <Row label={label}><input type="color" aria-label={label} value={hexOf(get(key) ?? (fallback && get(fallback))) ?? "#000000"} onChange={(e) => set(key, rgbOf(e.target.value))} className="h-6 w-full cursor-pointer rounded-control border border-border-control bg-surface-panel" /></Row>
  );
  const pick = (key: string, label: string, prefix: string, options: string[], none = options[0]) => (
    <Row label={label}>
      <select aria-label={label} value={get(key)?.replace(`${prefix}.`, "") ?? none} onChange={(e) => set(key, e.target.value === none ? null : `${prefix}.${e.target.value}`)} className={INPUT}>
        {options.map((o) => <option key={o} value={o}>{o}</option>)}
      </select>
    </Row>
  );
  const number = (key: string, label: string, hint?: string) => <Row label={label} hint={hint}><Field label={label} value={get(key) ?? ""} placeholder="default" onDone={(v) => set(key, v.trim() ? v.trim().replace(",", ".") : null)} /></Row>;
  const kind = it.kind;
  if (kind === "LINE") {
    const arrows = (get("arrow")?.match(/Arrow\.(\w+)/g) ?? []).map((a) => a.slice(6));
    const arrow = (k: 0 | 1, label: string) => (
      <Row label={label}>
        <select aria-label={label} value={arrows[k] ?? "None"} onChange={(e) => { const a = [arrows[0] ?? "None", arrows[1] ?? "None"]; a[k] = e.target.value; set("arrow", a.every((x) => x === "None") ? null : `{Arrow.${a[0]}, Arrow.${a[1]}}`); }} className={INPUT}>
          {ARROWS.map((o) => <option key={o} value={o}>{o}</option>)}
        </select>
      </Row>
    );
    return shell("Line", <>{color("color", "Color")}{number("thickness", "Thickness", "in mm (0.25: the default)")}{pick("pattern", "Pattern", "LinePattern", LINE_PATTERNS)}{arrow(0, "Arrow at the start")}{arrow(1, "Arrow at the end")}
      <Row label="Smooth"><input type="checkbox" aria-label="Smooth" checked={get("smooth") === "Smooth.Bezier"} onChange={(e) => set("smooth", e.target.checked ? "Smooth.Bezier" : null)} /></Row></>);
  }
  if (kind === "TEXT") {
    const text = get("textString")?.replace(/^"|"$/g, "").replace(/\\"/g, '"') ?? "";
    return shell("Text", <>
      <Row label="Text" hint="%name: the component's name where it is placed"><Field label="Text" value={text} onDone={(v) => set("textString", JSON.stringify(v))} /></Row>
      {color("textColor", "Color", "lineColor")}{number("fontSize", "Font size", "0 or empty: fitted to its box")}
    </>);
  }
  return shell(kind === "RECTANGLE" ? "Rectangle" : kind === "CIRCLE" ? "Ellipse" : "Polygon", <>
    {color("lineColor", "Line color")}{pick("pattern", "Line pattern", "LinePattern", LINE_PATTERNS)}{number("lineThickness", "Line thickness", "in mm (0.25: the default)")}
    {pick("fillPattern", "Fill", "FillPattern", FILL_PATTERNS)}{color("fillColor", "Fill color")}
    {kind === "RECTANGLE" && number("radius", "Corner radius")}
  </>);
}
