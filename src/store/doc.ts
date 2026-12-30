import { message } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import type { GitStatus, Item, Netlist, Shape, SymbolDef } from "../types";
import { autoPlace, autoRoute, spread, modelicaItems, moScope, defOf, pinLine, symKey, type Lib } from "../geom";
import { mountOf, placedAt, TRANSLATION } from "../place3d";
import { rememberName } from "../catalog";
import type { Check, Problem } from "../problems";
import { readProject } from "./project";
import { NO_PLOT, track, useS, type State } from "./state";

const set = useS.setState;
const get = useS.getState;

export type Tool =
  | { k: "select" }
  | { k: "wire" }
  | { k: "place"; item: Item }
  /** pasted items following the cursor (positions relative to it), placed with a click */
  | { k: "paste"; items: Shape[] }
  | { k: "delete" }
  /** like select, but a drag moves the parts alone: their wires stay (LTspice's Move, F7) */
  | { k: "move" }
  /** a graphic of a Modelica icon drawn: a rectangle, ellipse or text from corner to corner, a
   *  polygon point by point */
  | { k: "shape"; kind: "RECTANGLE" | "CIRCLE" | "POLYGON" | "TEXT" };

/** The document and its editing: its items, undo history, selection and tool, its symbols, its file,
 *  how it is looked at, its problems. */
export interface DocSlice {
  items: Item[];
  /** What a Modelica diagram's model inherits (`extends Base`): its bases' parts and connections, drawn
   *  in the diagram as Modelica tools draw them, greyed; not the document's own, not saved, not undone. */
  inherited: Item[];
  past: Item[][];
  future: Item[][];
  sel: number[];
  tool: Tool;
  lib: Lib;
  path: string | null;
  dirty: boolean;
  /** Live netlist (connectivity, net names, warnings), computed for `netsItems`. */
  nets: Netlist | null;
  netsItems: Item[] | null;
  /** A Modelica document's problems by who found them (problems.tsx): rumoca's check, fabelica's look */
  problems: { check: Problem[]; lint: Problem[] };
  /** The last model check (problems.tsx) */
  check: Check;
  /** Where the Text view is to go (a problem's place); `n` new for each request */
  reveal: { from: number; to: number; n: number } | null;
  /** How the document is looked at: its diagram, its symbol, its text. A
   *  Modelica diagram's text is edited in `text` (null: not in that view); it becomes the
   *  diagram's items when the view is left, a run starts or the file is saved. */
  view: "diagram" | "text" | "icon";
  /** The view Design had when it was left for Simulate or Real time: given back on the way back. */
  designView: "diagram" | "text" | "icon";
  text: string | null;
  /** A Modelica model's icon being edited: `items` are its drawings meanwhile. The source it was
   *  read from, its graphics (as written; as a drawing where the editor can change one), the
   *  ones drawn behind, the model's connectors; and the diagram set aside. `ports`: the model's
   *  connectors as the icon has them (parts to move, turn, mirror; not to delete) */
  icon: { text: string; shapes: [string, Item | null, import("../types").MoShape | null][]; bg: import("../types").MoShape[]; ports: Item[]; stash: { items: Item[]; past: Item[][]; future: Item[][] } } | null;
  /** Counts the documents loaded (a Save As keeps the number: the same document) */
  doc: number;
  /** the document's path while no file is there yet (an opened netlist's .asc): its first save asks */
  unwritten: string | null;
  /** the schematics above this one, outermost first, when it was opened as a block's sheet */
  parents: string[];
  git: GitStatus | null;
  /** visual diff: the schematic of an older commit, overlaid on the current one */
  diff: { hash: string; items: Item[] } | null;
}

// ---------------------------------------------------------------- document

/** The document's file name ("untitled.asc" before its first save). */
export const fileName = (path: string | null | undefined) => path?.split(/[\\/]/).pop() || "untitled.asc";
export const dirOf = (path: string | null) => {
  if (!path) return null;
  const d = path.replace(/[\\/][^\\/]*$/, "");
  if (d === path) return null; // (a bare file name, a new symbol's: no folder yet)
  // a file at a root: "/" and "C:\" (a bare "C:" would be the current directory on that drive)
  return d === "" ? path[0] : /^[a-z]:$/i.test(d) ? `${d}\\` : d;
};
/** The open document's folder as a run takes it: none for one not saved yet (an example opened, `unwritten`). */
export const docDir = () => ((s) => (s.path !== s.unwritten ? dirOf(s.path) : null))(useS.getState());
/** `p` relative to the open schematic's folder when inside it (as LTspice writes includes). */
export const relToDoc = (p: string) => {
  const dir = dirOf(useS.getState().path)?.replace(/[\\/]+$/, ""); // (a root's own separator off)
  if (dir == null) return p;
  // Windows paths compare without case (a dialog may return c:\ for C:\); slashes: portablePaths at commit
  const [d, q] = /^[a-z]:/i.test(dir) ? [dir.toLowerCase(), p.toLowerCase()] : [dir, p];
  return q.startsWith(`${d}/`) || q.startsWith(`${d}\\`) ? p.slice(dir.length + 1) : p;
};

/** Live netlist only if it belongs to the current items (it lags edits by a debounce + IPC). */
export const currentNets = (s: { nets: Netlist | null; netsItems: Item[] | null; items: Item[] }) =>
  s.netsItems === s.items ? s.nets : null;

/** A symbol (.asy) is open: drawn on the canvas, nothing to simulate. */
export const isSymbolDoc = (path: string | null) => !!path && /\.asy$/i.test(path);
/** A Modelica diagram (.mo) is open: rumoca simulates it, not ngspice. */
export const isModelicaDoc = (path: string | null) => !!path && /\.mo$/i.test(path);

let netTimer: ReturnType<typeof setTimeout> | undefined;
export function refreshNets() {
  clearTimeout(netTimer);
  if (isSymbolDoc(get().path) || isModelicaDoc(get().path)) return set({ nets: null, netsItems: null }); // (a symbol, a Modelica diagram: no SPICE nets)
  netTimer = setTimeout(async () => {
    const { items, path } = get();
    const nets = await invoke<Netlist>("netlist", { items, dir: dirOf(path) });
    if (get().items === items) set({ nets, netsItems: items });
  }, 120);
}

/** An item as this document takes it: in a symbol a label is a pin (where its name shows, its
 *  number of its own when saved), a wire a line, and there are no parts or directives; in a
 *  schematic a label is a net label (its port kind, a name of one word). `copy`: a copy of a pin
 *  still there, which gets a number of its own (a cut pin pasted keeps its place). */
export function forDoc(it: Item, copy = false): Item | null {
  const symbol = isSymbolDoc(get().path);
  if (symbol && it.t === "sym") return null;
  if (symbol && it.t === "text" && it.directive) return { ...it, directive: false };
  if (symbol && it.t === "wire") return { t: "draw", kind: "LINE", width: "Normal", p: [it.x1, it.y1, it.x2, it.y2] };
  if (it.t === "conn" && !isModelicaDoc(get().path)) return null; // (a Modelica connection: a schematic has no place for it)
  if (it.t !== "flag") return it;
  const extra = (it.extra ?? []).map((l) => l.trimStart())
    .filter((l) => (symbol ? l.startsWith("PIN ") || (l.startsWith("PINATTR ") && !(copy && l.startsWith("PINATTR SpiceOrder "))) : l.startsWith("IOPIN ")));
  if (symbol) return { ...it, extra: pinLine(extra) ? extra : [`PIN ${it.x} ${it.y} NONE 8`, ...extra] };
  // (a pin into a schematic: a net label, named as one)
  const name = it.name.trim().replace(/\s+/g, "_");
  return name ? { ...it, name, extra } : null;
}

/** A symbol's items as it takes them (`forDoc`), whatever put them there (the same objects where
 *  nothing changes). */
const symbolItems = (items: Item[]) =>
  items.flatMap((it) => {
    const x = forDoc(it);
    const same = x === it || (x?.t === "flag" && it.t === "flag" && x.name === it.name && x.extra?.join("\n") === it.extra?.join("\n"));
    return !x ? [] : same ? [it] : [x];
  });

/** Part `inst` moved to `at(r)` from what holds it, in that frame's axes, `r` where it is (`placedAt`):
 *  one edit, undone as any; what went wrong, else null. Of the model as it is then: another edit made
 *  meanwhile, its axes kept. */
export async function movePart(inst: string, at: (r: number[]) => number[]): Promise<string | null> {
  // (a FixedTranslation to put between: its symbol, for its connections' way)
  // (there already, as mostly: no wait, which a look coming meanwhile would take the part's nudge in)
  const probe: Item = { t: "sym", sym: TRANSLATION, x: 0, y: 0, rot: "R0", attrs: {} };
  if (!defOf(get().lib, probe)) await loadSymbols([probe], undefined, { mo: true }).catch(() => {});
  // (nothing edited, for whatever reason, a fault among them: no nudge left waiting for a look that does not come)
  // (this part's nudge, or a drag's: not another part's whose edit's look is coming)
  const none = (why: string | null) => (((n) => n && (n.inst === inst || !n.done) && set({ nudge: null }))(get().nudge), why);
  try {
    const { items, lib } = get(), m = mountOf(items, inst);
    if ("why" in m) return none(m.why);
    const out = placedAt(items, inst, at("by" in m ? m.r : [0, 0, 0]), lib);
    if (typeof out === "string") return none(out);
    // (where it is already, to the micrometre: nothing edited, no look to wait for)
    if (JSON.stringify(out) === JSON.stringify(items)) return none(null);
    commit(out, [out.findIndex((x) => x.t === "sym" && x.attrs.InstName === inst)]);
    return null;
  } catch (e) {
    return none(String(e));
  }
}

/** Where this window's edits go instead of its own document (the 3D view's window of its own: to
 *  its document's window, made of the items it has now, `base`). */
let commitSink: ((base: Item[], items: Item[], sel?: number[]) => void) | null = null;
export const setCommitSink = (f: typeof commitSink) => void (commitSink = f);
export function commit(items: Item[], sel?: number[]) {
  // (here at once too, until the document sends them back: as edited, not as before; made a diagram's
  // as the document makes them, so that the next edit's `base` is the document's)
  if (commitSink) {
    const own = isModelicaDoc(get().path) ? modelicaItems(get().items, items, get().lib) : items;
    // (what is selected, as `commit` keeps it: by itself, or its part's name, among the items made)
    const was = (sel ? sel.map((k) => items[k]) : get().sel.map((k) => get().items[k])).filter(Boolean);
    const ownSel = was.map((x) => own.findIndex((y) => y === x || (x.t === "sym" && y.t === "sym" && x.attrs.InstName === y.attrs.InstName))).filter((k) => k >= 0);
    commitSink(get().items, own, ownSel);
    return void set({ items: own, sel: ownSel });
  }
  const { items: prev, past } = get();
  if (isSymbolDoc(get().path)) {
    // (one place for every way in: placed, pasted, converted, edited)
    const own = symbolItems(items);
    if (own.length !== items.length) sel = [];
    items = own;
  }
  if (get().view === "icon") {
    const own = items.filter((it) => it.t === "draw" || it.t === "sym"); // (an icon: drawings, and its connectors)
    if (own.length !== items.length) sel = []; // (indices moved)
    items = own;
  } else if (isModelicaDoc(get().path)) {
    const own = modelicaItems(prev, items, get().lib);
    // (indices moved, connections gone, a tank's ports fewer: what was selected, still selected)
    if (own.length !== items.length) {
      const was = (sel ? sel.map((k) => items[k]) : get().sel.map((k) => prev[k])).filter(Boolean); // (the old selection: of `prev`)
      sel = was.map((x) => own.findIndex((y) => y === x || (x.t === "sym" && y.t === "sym" && x.attrs.InstName === y.attrs.InstName))).filter((k) => k >= 0);
    }
    items = own;
  }
  set({ items, past: [...past.slice(-199), prev], future: [], dirty: true, stale: true, ...(sel && { sel }) });
  refreshNets();
}

export function undo() {
  const { past, items, future } = get();
  if (!past.length) return;
  set({ items: past[past.length - 1], past: past.slice(0, -1), future: [items, ...future], sel: [], dirty: true, stale: true });
  putBack(past[past.length - 1]);
  refreshNets();
}

export function redo() {
  const { past, items, future } = get();
  if (!future.length) return;
  set({ items: future[0], past: [...past, items], future: future.slice(1), sel: [], dirty: true, stale: true });
  putBack(future[0]);
  refreshNets();
}

/** What an undo or redo puts back outside the diagram (an MCU block's .mcu.json): by the items it
 *  goes with, each thing by its key. */
const outside = new WeakMap<Item[], Map<string, () => void>>();
const putBack = (items: Item[]) => outside.get(items)?.forEach((put) => put());

/** A change outside the diagram (`key`: what it changes) as one of its edits, undone and redone with
 *  them: `before` and `after` put each state back. The diagram itself stays as it is. */
export function outsideEdit(key: string, before: () => void, after: () => void) {
  const { items, past } = get();
  const next = [...items];
  const at = (its: Item[], put: () => void) => outside.set(its, (outside.get(its) ?? new Map()).set(key, put));
  at(items, before);
  at(next, after);
  set({ items: next, past: [...past.slice(-199), items], future: [] });
}

/** The folder whose symbols the library holds (the schematic's: its .asy are listed too), and the
 *  requests in order (each answer replaces the set: one at a time, none superseded unanswered). */
let symDir: string | null | undefined, symQueue: Promise<unknown> = Promise.resolve();
/** `dir`: the schematic's folder when the request runs, unless given (a document being loaded);
 *  `fresh`: a document is being loaded (the current one's symbols are not needed any more). */
export function loadSymbols(items: Item[] = [], dir?: string | null, opts: { force?: boolean; fresh?: boolean; mo?: boolean } = {}) {
  const job = symQueue.catch(() => {}).then(() => loadSymbolsNow(items, dir === undefined ? dirOf(get().path) : dir, opts));
  symQueue = job;
  return job;
}

/** `mo`: for a Modelica diagram (none: the open document's kind; a document being loaded says its own). */
async function loadSymbolsNow(items: Item[], dir: string | null, { force = false, fresh = false, mo = isModelicaDoc(get().path) }) {
  const moved = dir !== symDir || force; // another folder (or other libraries): ask again for all
  const want = (its: Item[]) => its.flatMap((it) => (it.t === "sym" ? [it.sym] : []));
  if (Object.keys(get().lib).length && !moved && want(items).every((n) => get().lib[symKey(n)])) return;
  // the answer replaces ours, and the backend may have dropped symbols it had cached (switched-off
  // libraries): ask for everything in use — the document, its undo history, a diff on show
  const s = get(), names = new Set(want(items));
  const placing = s.tool.k === "place" ? [s.tool.item] : s.tool.k === "paste" ? s.tool.items : []; // parts being placed, too
  // (in the Icon view: the diagram it is the icon of too)
  const stash = s.icon ? [s.icon.stash.items, ...s.icon.stash.past, ...s.icon.stash.future] : [];
  if (!fresh) for (const its of [s.items, ...s.past, ...s.future, s.diff?.items ?? [], placing, ...stash, s.inherited]) for (const it of its) if (it.t === "sym") names.add(it.sym);
  // (a diagram's with its 3D view: the FixedTranslation a part moved there may be put on, there at once, its edit made
  // without a wait)
  if (mo && s.show3d) names.add(TRANSLATION);
  // (a Modelica diagram's names are its classes first, its project's library folders with them)
  // (a library class's copy: its names as it has them, `Interfaces.FluidPort`, looked up inside it)
  // (and its own text but its components and connections: the classes written inside it, which
  // no file has while it is unsaved; the pendulum example's cart and controller)
  const own = items.some((it) => it.t === "raw") ? items : s.items;
  const defs = await invoke<SymbolDef[]>("symbols", { names: [...names], dir, mo, libraries: get().libraries, scope: mo ? moScope(own) : null, text: mo ? own.flatMap((it) => (it.t === "raw" ? [it.line] : [])).join("") : null });
  symDir = dir; // only once answered: a failed request is asked again next time
  set({ lib: Object.fromEntries(defs.map((d) => [d.name, d])) }); // the backend's whole set
}

// (what a Modelica diagram's model inherits: asked again as the text outside its parts and connections
// changes, `extends Base` written or taken out, or the file or its libraries do; its classes' symbols with it)
let inheritedKey = "", inheritedAgain = false;
// (its base edited and saved in another window: asked again as this one comes to the front)
window.addEventListener("focus", () => void ((inheritedAgain = true), useS.setState({})));
useS.subscribe((s, was) => {
  // (not at each of a run's ticks: only as the document, its parts or its libraries change)
  if (!inheritedAgain && s.items === was.items && s.path === was.path && s.libraries === was.libraries) return;
  if (inheritedAgain) (inheritedAgain = false), (inheritedKey = "");
  const raw = isModelicaDoc(s.path) ? s.items.flatMap((it) => (it.t === "raw" ? [it.line] : [])).join("") : "";
  const key = `${s.path}\n${JSON.stringify(s.libraries)}\n${raw}`;
  if (key === inheritedKey) return;
  inheritedKey = key;
  if (!/\bextends\b/.test(raw)) return void (s.inherited.length && set({ inherited: [] }));
  // (another document: the one before's not drawn under it while its own are asked for)
  if (s.path !== was.path && s.inherited.length) set({ inherited: [] });
  void invoke<[string, Item[]][]>("mo_inherited", { items: s.items, dir: dirOf(s.path), libraries: s.libraries }).then((bases) => {
    if (inheritedKey !== key) return;
    // (a base's connector of no placement that the model's own connection draws a line to, a superstate's
    // `enter` and `leave`: at that line's end, where the model has drawn it, not laid out elsewhere)
    const own = get().items;
    const inherited = bases.flatMap(([, its]) => its).map((it) => {
      if (it.t !== "sym" || !it.attrs.Unplaced) return it;
      const n = it.attrs.InstName, c = own.find((x): x is Extract<Item, { t: "conn" }> => x.t === "conn" && (x.a === n || x.b === n) && x.p.length >= 4);
      if (!c) return it;
      const k = c.a === n ? 0 : c.p.length - 2, { Unplaced: _, ...attrs } = it.attrs;
      return { ...it, x: c.p[k], y: c.p[k + 1], attrs };
    });
    set({ inherited });
    if (inherited.length) void loadSymbols(inherited).then(() => {
      // (parts of no placement, a tool's model with no diagram: laid out, their connections routed, to be drawn)
      const free = new Set(inherited.flatMap((it) => (it.t === "sym" && it.attrs.Unplaced ? [it.attrs.InstName ?? ""] : [])));
      if (inheritedKey !== key || !free.size) return;
      const lib = get().lib;
      // (a base drawn but for a few: those few spread, their lines routed; the base's drawing left as it is)
      if (inherited.some((it) => it.t === "sym" && !it.attrs.Unplaced)) {
        const loose = (end: string) => free.has(end.split(".")[0].replace(/\[.*$/, ""));
        return void set({ inherited: autoRoute(spread(inherited), lib, (c) => loose(c.a) || loose(c.b)) });
      }
      set({ inherited: autoRoute(autoPlace(spread(inherited), lib), lib) });
    });
  }).catch(() => void (inheritedKey === key && set({ inherited: [] })));
});

/** Git status of the open file (none for an unsaved document). */
export async function refreshGit() {
  const path = get().path;
  // (a document in no folder yet: none)
  const git = path && dirOf(path) ? await invoke<GitStatus>("git_status", { path }) : null;
  if (get().path === path) set({ git }); // an older file's status must not land on the new one
}

/** `unwritten`: the path is that of no file yet (its first save asks where). */
export async function loadDoc(items: Item[], path: string | null, unwritten = false) {
  if (get().mo && !get().mo!.done) await invoke("mo_stop", { run: get().mo!.id }).catch(() => {}); // (the document's run ends with it)
  track.docGen++; // (now: a run that answers while this loads is the old document's)
  // (its project's settings, or none: the coupling last used on this machine; Live mode is a
  // schematic's: a diagram's runs are started)
  set({ mo: null, watch: null, from: null, faceplates: [], forced: {}, linear: { runs: [], inputs: [], outputs: [] }, ...(await readProject(path)), moMode: "design", endless: false, view: "diagram", designView: "diagram", text: null, icon: null, ...(isModelicaDoc(path) && { live: false }) });
  await loadSymbols(items, dirOf(path), { fresh: true, force: true, mo: isModelicaDoc(path) }); // reopening reads edited symbols
  track.docGen++; // (and again: a run started while this loaded ran the old document)
  track.autoPlotted = new Set();
  set({ dialog: null, menu: null, tab: null, tabs: {}, shown: null, items, path, unwritten: unwritten ? path : null, parents: path && path === get().path ? get().parents : [], past: [], future: [], sel: [], dirty: false, sim: null, traces: [], stale: false, nets: null, netsItems: null, plot: NO_PLOT, problems: { check: [], lint: [] }, check: { k: "idle" }, reveal: null, panel: get().panel === "op" || (!isModelicaDoc(path) && ["signals", "variables", "problems", "linear", "ident", "learn", "apc", "tests", "requirements"].includes(get().panel ?? "")) ? null : get().panel, diff: null, tool: { k: "select" }, fitToken: get().fitToken + 1, doc: get().doc + 1 });
  refreshNets();
  refreshGit();
}

/** `spice`: LTspice's numbering (a subcircuit X is a U); a diagram's names as they are. */
export function nextInst(items: Item[], prefix: string, spice = true) {
  const p = spice && prefix === "X" ? "U" : prefix;
  const re = new RegExp(`^${p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(\\d+)$`, "i"); // (a Prefix attribute is any text: as text)
  let n = 0;
  for (const it of items) {
    const m = it.t === "sym" ? it.attrs.InstName?.match(re) : null;
    if (m) n = Math.max(n, +m[1]);
  }
  return `${p}${n + 1}`;
}

/** Start placing a symbol (LTspice: R, C, L, D, F2 ...); `value` e.g. a library model name. */
export function placeSymbol(name: string, value?: string) {
  const def = get().lib[symKey(name)];
  if (!def || isSymbolDoc(get().path)) return; // (a symbol holds no parts)
  const attrs: Record<string, string> = { Value: value ?? def.value };
  set({ tool: { k: "place", item: { t: "sym", sym: name, x: 0, y: 0, rot: "R0", attrs } }, sel: [] });
}

/** The library's entry for a new MCU block (Fabelica.Electronics): no class, a dialog that makes
 *  one, `<Name>.mcu.json` and its program beside the diagram, and places it. */
export const NEW_MCU = "Fabelica.Electronics.Pico 2 (new MCU block)";

/** Start placing a Modelica class (its symbol fetched first); named when placed. */
export async function placeMo(name: string) {
  if (name === NEW_MCU) return void set({ dialog: { k: "new-mcu" } });
  const item: Item = { t: "sym", sym: name, x: 0, y: 0, rot: "R0", attrs: {} };
  await loadSymbols([item]);
  usedMo(name);
  set({ tool: { k: "place", item }, sel: [], dialog: null });
}

const RECENT_MO = "fabelica.recentMo";
/** The Modelica classes placed last, newest first (the component library's and the quick search's). */
export function recentMo(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(RECENT_MO) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return []; // (no storage: no list)
  }
}
/** Class `name` placed: first among those placed last. */
export function usedMo(name: string) {
  try {
    localStorage.setItem(RECENT_MO, JSON.stringify(rememberName(recentMo(), name)));
  } catch { /* (no storage: no list) */ }
}

/** Place a part from the library browser (a generated subckt symbol is fetched first). */
export async function placePart(symbol: string, value: string) {
  await loadSymbols([{ t: "sym", sym: symbol, x: 0, y: 0, rot: "R0", attrs: {} }]);
  placeSymbol(symbol, value);
}

/** A copy's origin (Open class of a class that shares its file, `Stations.A5` of Stations.mo): the file
 *  it is saved into (none: a library built in), the project it was opened from. None: no copy. */
export const originOf = (path: string | null) => invoke<{ file: string | null; project: string | null } | null>("mo_origin", { path: path ?? "" }).catch(() => null);
/** The folder a document's classes are looked up in: its own, a copy's the project it was opened from. */
export const classDir = async (path: string | null) => (await originOf(path))?.project ?? dirOf(path);

/** A class's model in a window of its own: a diagram of the folder to edit,
 *  a library's file as text. Open already: that window comes forward. */
export async function openClass(name: string) {
  const path = await invoke<string | null>("mo_class_file", { name, dir: await classDir(get().path), libraries: get().libraries, scope: moScope(get().items) });
  if (!path) return void message(`${name}: no file of it found (a class of the MSL or a library is opened by its package's file)`, { title: "fabelica" });
  // (an MCU block: its program or its .mcu.json, in the editor, VS Code)
  if (/\.(py|mcu\.json)$/i.test(path)) return void invoke("open_source", { path, line: 1 }).catch((e) => void message(String(e), { title: "fabelica" }));
  if (await invoke<string | null>("doc_window", { path, focus: true, claim: false }).catch(() => null)) return;
  await invoke("new_window", { args: [path] });
}

/** The Text view's edits, or the Icon view's drawing, taken into the diagram: the document is
 *  its diagram's items again (the view stays the Text view; the Icon view is left). */
export async function applyView() {
  const { text, items, view } = get();
  if (view === "icon") return setView("diagram");
  if (text == null) return;
  if (text !== (await invoke<string>("mo_text", { items }).catch(() => null))) {
    // (the symbols of classes the text places first, before the diagram takes them: else one an
    // LTspice symbol's name stands for would be taken for a pasted LTspice part and dropped)
    const next = await invoke<Item[]>("mo_parse", { text });
    await loadSymbols(next, undefined, { mo: true }).catch(() => {});
    commit(next, []); // (parsed anew: the selection's indices are other items now)
  }
}
/** Create subsystem: the diagram's parts `insts` made the model `name` of their own, written beside the
 *  diagram (`name`.mo, its lines routed), one part of it in their place, its connections routed (⌘Z takes
 *  the diagram back; the new model's file stays). `superstate`: a sequence's part, a SuperStep (#22). */
export async function createSubsystem(insts: string[], name: string, superstate = false) {
  const s = get(), dir = dirOf(s.path);
  if (!s.path || !dir) throw new Error(`save the diagram first: the ${superstate ? "superstate" : "subsystem"} is written beside it`);
  const text = await invoke<string>("mo_text", { items: s.items });
  const [outer, model] = await invoke<[string, string]>("mo_subsystem", { text, insts, name, dir, libraries: s.libraries, superstate });
  const inner = await invoke<Item[]>("mo_parse", { text: model });
  await loadSymbols(inner, dir, { mo: true });
  await invoke("save_asc", { path: `${dir}/${name}.mo`, items: autoRoute(inner, get().lib) });
  const items = await invoke<Item[]>("mo_parse", { text: outer });
  await loadSymbols(items, dir, { mo: true, force: true });
  const sub = items.find((it) => it.t === "sym" && it.sym === name), inst = sub?.t === "sym" ? sub.attrs.InstName ?? "" : "";
  commit(autoRoute(items, get().lib, (c) => [c.a, c.b].some((r) => r.startsWith(`${inst}.`))), []);
}
/** Export code: the diagram's controllers and logic as C, Structured Text, PLCopen XML or a native MicroPython module (rumoca's GALEC), a
 *  cycle of `cycle` seconds, into a folder chosen (beside the diagram at first); the files written. */
export async function exportCode(target: "c" | "st" | "plcopen" | "mpy", cycle: number, out: string, compiler?: string) {
  await applyView(); // (the Text view's edits, the Icon view's drawing: the diagram)
  const s = get();
  const text = await invoke<string>("mo_text", { items: s.items });
  return invoke<[string[], string | null]>("mo_export_code", { text, dir: s.path ? dirOf(s.path) : null, libraries: s.libraries, target, cycle, out, compiler: compiler ?? null });
}
/** The diagram as an FMU of FMI `fmi` (2 or 3) into a folder: for co-simulation and model exchange, with a binary
 *  for this computer where a C compiler is found; the file written and a note (the binary, or why not). */
export async function exportFmu(fmi: "2" | "3", out: string) {
  await applyView();
  const s = get();
  const text = await invoke<string>("mo_text", { items: s.items });
  return invoke<[string[], string | null]>("mo_export_fmu", { text, dir: s.path ? dirOf(s.path) : null, libraries: s.libraries, fmi, out });
}
/** The diagram's recipe (its sequence of ServiceSteps) as BatchML into a folder; the files written. */
export async function exportBatchml(out: string) {
  await applyView();
  const s = get();
  const text = await invoke<string>("mo_text", { items: s.items });
  return invoke<string[]>("mo_export_batchml", { text, dir: s.path ? dirOf(s.path) : null, libraries: s.libraries, out });
}
/** The diagram's MTP (its blocks of Fabelica.Automation.MTP: a process equipment assembly) into a folder: the
 *  POL pointed at `endpoint`'s OPC UA server, `namespace`, each attribute's node by `ids`; the files written. */
export async function exportMtp(endpoint: string, namespace: string, ids: string, out: string) {
  await applyView();
  const s = get();
  const text = await invoke<string>("mo_text", { items: s.items });
  return invoke<[string[], string | null]>("mo_export_mtp", { text, dir: s.path ? dirOf(s.path) : null, libraries: s.libraries, endpoint, namespace, ids, out });
}
/** A view that could not be made: said in the log (a run's results and its run stay). */
const failed = (e: unknown) => {
  const sim = get().sim;
  set({ sim: sim ? { ...sim, log: [...sim.log, `error: ${e}`] } : { netlist: { text: "", nets: [], insts: [], probes: [], pin_currents: [], sheets: [], warnings: [] }, simulated: "", run: null, log: [String(e)], sweepable: [] }, panel: "log" });
  return null;
};
const drawKey = (it: Item) => (it.t === "draw" ? `${it.kind} ${it.p.join(" ")} ${it.src ?? ""}` : "");
/** The diagram with its icon as drawn now in the Icon view (`now`), and whether that changed it:
 *  kept graphics as they were written (in their order), new and changed ones after them; all as
 *  they were, the diagram as it was (its text untouched, not even re-joined). */
export async function withIcon(icon: NonNullable<State["icon"]>, now: Item[]): Promise<{ items: Item[]; changed: boolean }> {
  const drawn = now.filter((it) => it.t === "draw"), left = new Map<string, number>();
  drawn.forEach((it) => left.set(drawKey(it), (left.get(drawKey(it)) ?? 0) + 1));
  const kept = icon.shapes.flatMap(([src, it]): [string | null, Item | null][] => {
    if (!it) return [[src, null]];
    const k = drawKey({ ...it, src } as Item), n = left.get(k) ?? 0;
    return n ? (left.set(k, n - 1), [[src, null]]) : []; // (gone or changed, its points or its properties: not written as it was)
  });
  const fresh = drawn.filter((it) => ((n) => (n ? (left.set(drawKey(it), n - 1), true) : false))(left.get(drawKey(it)) ?? 0));
  // (its connectors: where they are now, if one moved, turned or was mirrored)
  const port = (it: Item) => (it.t === "sym" ? `${it.attrs.InstName} ${it.x} ${it.y} ${it.rot} ${it.attrs.MoScale ?? ""}` : "");
  const ports = now.filter((it) => it.t === "sym"), was = new Set(icon.ports.map(port));
  const moved = ports.some((it) => !was.has(port(it)));
  if (!fresh.length && kept.length === icon.shapes.length && !moved) return { items: icon.stash.items, changed: false };
  // (a moved graphic as it was written, at its new place: its colors and line kept)
  const text = await invoke<string>("mo_set_icon", { text: icon.text, graphics: [...kept.map(([src]) => [src, null, null]), ...fresh.map((it) => [null, it, it.t === "draw" ? it.src ?? null : null])], ports: moved ? ports : null });
  return text === icon.text ? { items: icon.stash.items, changed: false } : { items: await invoke<Item[]>("mo_parse", { text }), changed: true };
}
/** Look at the document as its diagram, its text, or (a Modelica model) its icon. */
export async function setView(view: State["view"]) {
  const s = get();
  if (view === s.view) return;
  if (s.view === "text") await applyView();
  if (s.view === "icon" && s.icon) {
    const { items, changed } = await withIcon(s.icon, get().items).catch((e) => (failed(e), { items: s.icon!.stash.items, changed: false }));
    set({ items, past: changed ? [...s.icon.stash.past.slice(-199), s.icon.stash.items] : s.icon.stash.past, future: changed ? [] : s.icon.stash.future, icon: null, view: "diagram", sel: [], ...(changed && { dirty: true, stale: true }) });
  }
  const mo = isModelicaDoc(s.path);
  if (view === "text" && mo) {
    const text = await invoke<string>("mo_text", { items: get().items }).catch(failed);
    if (text == null) return;
    set({ view, text, tool: { k: "select" }, sel: [] });
  } else if (view === "icon" && mo) {
    const { items, past, future } = get();
    const text = await invoke<string>("mo_text", { items }).catch(failed);
    const doc = text == null ? null : await invoke<NonNullable<State["icon"]>>("mo_icon", { text, dir: dirOf(s.path), libraries: s.libraries }).catch(failed);
    if (text == null || !doc) return;
    set({ view, text: null, icon: { ...doc, text, stash: { items, past, future } }, items: [...doc.shapes.flatMap(([src, it, mo]) => (it?.t === "draw" ? [{ ...it, src, ...(mo && { mo }) }] : [])), ...doc.ports], past: [], future: [], tool: { k: "select" }, sel: [], fitToken: get().fitToken + 1 });
    void loadSymbols(doc.ports); // (the connectors' own looks)
  } else set({ view: view === "icon" ? "diagram" : view, text: null, tool: { k: "select" }, sel: [] });
}
