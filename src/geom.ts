import type { Item, Netlist, Shape, SymbolDef } from "./types";
import { balanced } from "./spice.ts"; // (with their extension, as node asks: scripts/spice-check.ts runs without a bundler)
import { evalMo, moRefs, paramsOf, parseMo, type MoVal } from "./moexpr.ts";

export const GRID = 16;
export type Pt = [number, number];
export type Box = [number, number, number, number];
type Sym = Extract<Item, { t: "sym" }>;
export type Lib = Record<string, SymbolDef>;

export const snap = (v: number) => Math.round(v / GRID) * GRID;
export const key = (x: number, y: number) => `${x},${y}`;
/** `Opamps\opamp` -> `opamp`; generated `subckt:BS/MMBF170` keys keep their `/` (schematic.rs sym_key). */
export const symKey = (name: string) => (/^subckt:/i.test(name) ? name : name.split(/[\\/]/).pop()!).toLowerCase();
export const defOf = (lib: Lib, it: Sym) => lib[symKey(it.sym)] as SymbolDef | undefined;

/** LTspice orientation: rotate n*90° clockwise, `M` negates x afterwards (same as schematic.rs). */
export function xform(rot: string, x: number, y: number): Pt {
  const n = rot.slice(1);
  const p: Pt = n === "90" ? [-y, x] : n === "180" ? [-x, -y] : n === "270" ? [y, -x] : [x, y];
  return rot[0] === "M" ? [-p[0] || 0, p[1]] : p;
}
/** `k`: the symbol's size (a Modelica component's extent against the standard ±10). */
export function matrix(rot: string, x: number, y: number, [kx, ky]: Pt = [1, 1]) {
  const [a, b] = xform(rot, 1, 0);
  const [c, d] = xform(rot, 0, 1);
  return `matrix(${a * kx} ${b * kx} ${c * ky} ${d * ky} ${x} ${y})`;
}
/** A placed Modelica component's size (its `MoScale`, modelica.rs: not an LTspice part's attribute); 1 1 otherwise. */
export const scaleOf = (it: Sym): Pt => {
  const k = it.attrs.MoScale?.split(/\s+/).map(Number);
  return [Number.isFinite(k?.[0]) ? k![0] : 1, Number.isFinite(k?.[1]) ? k![1] : 1]; // (0 as the core has it, not 1)
};
export const rotate = (rot: string) =>
  rot[0] === "M" ? `M${(+rot.slice(1) + 270) % 360}` : `R${(+rot.slice(1) + 90) % 360}`;
export const mirror = (rot: string) => (rot[0] === "M" ? "R" : "M") + rot.slice(1);

type PinDef = SymbolDef["pins"][number];
const placedPins = new WeakMap<Sym, { def: SymbolDef; pins: PinDef[] }>();
/** A part's connectors as its class has them, a vector one as one: its conditional ones too where the
 *  component sets their condition, `useAxisFlange = true` (`cond_pins`, which its class leaves out). */
export function pinsOn(it: Sym, def: SymbolDef): PinDef[] {
  if (!def.cond_pins?.length) return def.pins;
  const get = paramsOf(it, def), val = (e: string) => ((n) => (n ? evalMo(n, get) : undefined))(parseMo(e));
  return [...def.pins, ...def.cond_pins.filter((p) => ((v) => v === "true" || (typeof v === "number" && v !== 0))(val(p.cond ?? "")))];
}

/** A part's connectors as placed: a vector connector's elements (`ports[1]` …, as many as its
 *  size, `nPorts`, says) along its axis, each at its fraction of the way (the tank's ports at their
 *  heights), else spread evenly; the others as its class has them. */
export function instPins(it: Sym, def?: SymbolDef): PinDef[] {
  if (!def?.pins.some((p) => p.dim) && !def?.cond_pins?.length) return def?.pins ?? [];
  const had = placedPins.get(it);
  if (had?.def === def) return had.pins;
  const get = paramsOf(it, def), val = (e: string) => ((n) => (n ? evalMo(n, get) : undefined))(parseMo(e));
  const own = new Set(modifiers(it.attrs.Modifiers ?? "").map((m) => m.split("=")[0].trim().split(/\s+/).pop() ?? ""));
  const out = pinsOn(it, def).flatMap((p): PinDef[] => {
    if (!p.dim || p.seg?.length !== 4) return [p];
    // (a size not worked out here, `nPorts = N` of the model's: its class's, its connections on pins;
    // nor its class's, `y[size(B, 1)]`, CombiTimeTable's `nout`: the vector as one pin, as before)
    // (the part's own, worked out; one it sets but this cannot work out, `nPorts = N`: not its
    // class's either, the vector as one pin)
    const size = count(val(p.dim)) ?? ([...moRefs(parseMo(p.dim))].some((r) => own.has(r)) ? undefined : vecSize({ ...it, attrs: {} }, def, p.dim));
    if (size === undefined) return [{ ...p, dim: undefined, el: p.name }];
    const n = Math.min(64, size), along = p.along ? val(p.along) : undefined, [x1, y1, x2, y2] = p.seg;
    return Array.from({ length: n }, (_, k) => {
      const a = Array.isArray(along) ? along[k] : undefined, f = Math.max(0, Math.min(1, typeof a === "number" && Number.isFinite(a) ? a : (k + 0.5) / n));
      return { ...p, name: `${p.name}[${k + 1}]`, x: x1 + f * (x2 - x1), y: y1 + f * (y2 - y1), dim: undefined, el: p.name };
    });
  });
  placedPins.set(it, { def, pins: out });
  return out;
}
/** A vector connector's size as part `it` sets it (`nPorts`); none where it does not work out here
 *  (a name of the model's, `size(K, 2)` …). */
export function vecSize(it: Sym, def: SymbolDef, dim: string): number | undefined {
  const n = parseMo(dim);
  return count(n ? evalMo(n, paramsOf(it, def)) : undefined);
}
const count = (v: MoVal | undefined) => (typeof v === "number" && Number.isFinite(v) ? Math.max(0, Math.round(v)) : undefined);

/** Where connector `p` of part `it` (at size `k`) is. */
const pinPt = (it: Sym, [kx, ky]: Pt, p: PinDef): Pt => {
  const [dx, dy] = xform(it.rot, Math.round(p.x * kx), Math.round(p.y * ky)); // (rounded as modelica.rs does)
  return [it.x + dx, it.y + dy];
};
export function pins(it: Sym, def?: SymbolDef): Pt[] {
  const k = scaleOf(it);
  return instPins(it, def).map((p) => pinPt(it, k, p));
}

const localBoxes = new WeakMap<SymbolDef, Box>();
function localBox(def: SymbolDef): Box {
  let b = localBoxes.get(def);
  if (!b) {
    const xs: number[] = [], ys: number[] = [];
    for (const [, p] of def.shapes) for (let i = 0; i < 4; i += 2) xs.push(p[i]), ys.push(p[i + 1]);
    // (a Modelica icon's texts not: their boxes are wide, a neighbour would be hidden under them)
    for (const m of def.mo ?? []) if (m.k !== "text") for (let i = 0; i < m.p.length; i += 2) xs.push(m.p[i]), ys.push(m.p[i + 1]);
    for (const p of def.pins) xs.push(p.x), ys.push(p.y);
    b = xs.length ? [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)] : [-16, -16, 16, 16];
    localBoxes.set(def, b);
  }
  return b;
}

export function symBox(it: Sym, def?: SymbolDef): Box {
  const [x0, y0, x1, y1] = def ? localBox(def) : [-16, -16, 16, 16];
  const [kx, ky] = scaleOf(it);
  const a = xform(it.rot, x0 * kx, y0 * ky), b = xform(it.rot, x1 * kx, y1 * ky);
  return [it.x + Math.min(a[0], b[0]), it.y + Math.min(a[1], b[1]), it.x + Math.max(a[0], b[0]), it.y + Math.max(a[1], b[1])];
}

export const textLines = (t: string) => t.split("\n");

/** Anchors of labels drawn to the left (their wire leaves to the right), as "x,y". */
export function leftLabels(items: Item[]) {
  const out = new Set<string>();
  for (const w of items) {
    if (w.t !== "wire") continue;
    if (w.x2 > w.x1) out.add(key(w.x1, w.y1));
    if (w.x1 > w.x2) out.add(key(w.x2, w.y2));
  }
  return out;
}

/** A symbol pin's PIN line (a label in a symbol): where its name shows (LTspice's LEFT, RIGHT,
 *  TOP, BOTTOM, V…, NONE) and how far from the pin; null for a net label. */
export function pinLine(extra?: string[]) {
  const l = extra?.find((x) => x.trimStart().startsWith("PIN "));
  if (!l) return null;
  const [, , , just = "NONE", off = ""] = l.trim().split(/\s+/);
  return { just: just.toUpperCase(), off: +off || 0 }; // (none: 0, as a placed part reads it)
}

/** Label pill geometry (shared by drawing and hit-testing). */
export function labelRect(it: Extract<Item, { t: "flag" }>, left: boolean): Box {
  const w = it.name.length * 7.8 + 12, x = left ? it.x - 6 - w : it.x + 6;
  return [x, it.y - 10, x + w, it.y + 10];
}

/** `at`: where connectors are (a connection drawn without bends of its own: between them). */
export function box(it: Item, lib: Lib, left?: Set<string>, at?: ReturnType<typeof connPins>): Box | null {
  switch (it.t) {
    case "raw": return null;
    case "draw": return boxOf(outline(it)); // (what is drawn: an arc's drawn part, not its ellipse's box nor its rays)
    case "wire": return [Math.min(it.x1, it.x2), Math.min(it.y1, it.y2), Math.max(it.x1, it.x2), Math.max(it.y1, it.y2)];
    case "conn": {
      const pts = it.p.length >= 4 ? pairs(it.p) : at ? connShape(it, at).pts : [];
      return pts.length >= 2 ? boxOf(pts) : null;
    }
    case "flag": {
      if (pinLine(it.extra)) return [it.x - 6, it.y - 6, it.x + 6, it.y + 6]; // (a symbol's pin: its square)
      if (it.name === "0") return [it.x - 16, it.y, it.x + 16, it.y + 16];
      const r = labelRect(it, !!left?.has(key(it.x, it.y)));
      return [Math.min(r[0], it.x - 3), r[1], Math.max(r[2], it.x + 3), r[3]];
    }
    case "text": {
      const lines = textLines(it.text);
      return [it.x, it.y - 10, it.x + Math.max(...lines.map((l) => l.length)) * 7.6, it.y - 10 + lines.length * 17];
    }
    case "sym": return symBox(it, defOf(lib, it));
  }
}


export const union = (all: (Box | null)[]): Box | null => {
  const bs = all.filter((b): b is Box => !!b);
  return bs.length ? [Math.min(...bs.map((b) => b[0])), Math.min(...bs.map((b) => b[1])), Math.max(...bs.map((b) => b[2])), Math.max(...bs.map((b) => b[3]))] : null;
};
export const isShape = (it: Item): it is Shape => it.t !== "raw";

/** `it` moved by (dx, dy). */
export const shifted = (it: Shape, dx: number, dy: number): Shape =>
  it.t === "wire" ? { ...it, x1: it.x1 + dx, y1: it.y1 + dy, x2: it.x2 + dx, y2: it.y2 + dy }
  : it.t === "draw" || it.t === "conn" ? { ...it, p: it.p.map((v, k) => v + (k % 2 ? dy : dx)) }
  : { ...it, x: it.x + dx, y: it.y + dy };

function distSeg(p: Pt, x1: number, y1: number, x2: number, y2: number) {
  const dx = x2 - x1, dy = y2 - y1;
  const t = dx || dy ? Math.max(0, Math.min(1, ((p[0] - x1) * dx + (p[1] - y1) * dy) / (dx * dx + dy * dy))) : 0;
  return Math.hypot(p[0] - x1 - t * dx, p[1] - y1 - t * dy);
}

/** Strictly inside a wire (T-junction rule, same as schematic.rs). */
export function inside(p: Pt, w: Extract<Item, { t: "wire" }>) {
  const cross = (w.x2 - w.x1) * (p[1] - w.y1) - (w.y2 - w.y1) * (p[0] - w.x1);
  const dot = (p[0] - w.x1) * (w.x2 - w.x1) + (p[1] - w.y1) * (w.y2 - w.y1);
  return cross === 0 && dot > 0 && dot < (w.x2 - w.x1) ** 2 + (w.y2 - w.y1) ** 2;
}

const RANK = { flag: 0, text: 1, wire: 2, conn: 2, sym: 3, draw: 4 } as const;
/** An arc's start angle and its span, counter-clockwise on screen as GDI draws it (both rays
 *  alike: the whole ellipse); one rule for symbols' arcs and the schematic's own. */
export function arcSpan([x1, y1, x2, y2, sx, sy, ex, ey]: number[]): [number, number] {
  const cx = (x1 + x2) / 2, cy = (y1 + y2) / 2, rx = Math.abs(x2 - x1) / 2 || 1, ry = Math.abs(y2 - y1) / 2 || 1;
  const a0 = Math.atan2((sy - cy) / ry, (sx - cx) / rx);
  let span = a0 - Math.atan2((ey - cy) / ry, (ex - cx) / rx);
  if (span <= 1e-9) span += 2 * Math.PI;
  return [a0, span];
}

/** A drawing's outline as a polyline: a line, a rectangle's four sides, a circle's or an arc's
 *  drawn curve (arcSpan), in segments of a size that keeps a big one round. Kept per item. */
const OUTLINES = new WeakMap<object, Pt[]>();
export function outline(it: Extract<Item, { t: "draw" }>): Pt[] {
  const got = OUTLINES.get(it);
  if (got) return got;
  const [x1, y1, x2, y2] = it.p, k = it.kind;
  let o: Pt[];
  if (k === "LINE") o = pairs(it.p); // (a Modelica icon's line: any number of points)
  else if (k === "POLYGON") o = [...pairs(it.p), [x1, y1]];
  else if (k === "RECTANGLE" || k === "TEXT") o = [[x1, y1], [x2, y1], [x2, y2], [x1, y2], [x1, y1]];
  else {
    const cx = (x1 + x2) / 2, cy = (y1 + y2) / 2, rx = Math.abs(x2 - x1) / 2, ry = Math.abs(y2 - y1) / 2;
    const [a0, span] = k === "ARC" ? arcSpan(it.p) : [0, 2 * Math.PI];
    const n = Math.min(512, Math.max(32, Math.ceil(4 * Math.sqrt(Math.max(rx, ry))))); // (a 2000-unit radius: under half a unit off)
    o = Array.from({ length: n + 1 }, (_, j) => { const a = a0 - (span * j) / n; return [cx + rx * Math.cos(a), cy + ry * Math.sin(a)] as Pt; });
  }
  OUTLINES.set(it, o);
  return o;
}
export const pairs = (p: number[]): Pt[] => Array.from({ length: p.length >> 1 }, (_, j) => [p[2 * j], p[2 * j + 1]]);
const boxOf = (o: Pt[]): Box => [Math.min(...o.map((q) => q[0])), Math.min(...o.map((q) => q[1])), Math.max(...o.map((q) => q[0])), Math.max(...o.map((q) => q[1]))];
const inBox = (b: Box, p: Pt, tol: number) => p[0] >= b[0] - tol && p[0] <= b[2] + tol && p[1] >= b[1] - tol && p[1] <= b[3] + tol;
/** Whether p is on a drawing's outline (within tol; its box first): a frame is picked by its edge,
 *  not its inside, so the circuit it frames stays clickable. */
function onDrawing(it: Extract<Item, { t: "draw" }>, p: Pt, tol: number) {
  // (the box of its first two points first, without any trigonometry: an arc lies within its
  // ellipse's; a line or polygon of more points: theirs)
  const [x1, y1, x2, y2] = it.p, many = it.p.length > 4 && it.kind !== "ARC";
  if (!inBox(many ? boxOf(outline(it)) : [Math.min(x1, x2), Math.min(y1, y2), Math.max(x1, x2), Math.max(y1, y2)], p, tol)) return false;
  // (a Modelica icon's filled shape or text: picked anywhere inside it, as it is seen)
  if (it.mo && (it.mo.fill || it.kind === "TEXT")) return true;
  const o = outline(it);
  return o.some((a, j) => j > 0 && distSeg(p, o[j - 1][0], o[j - 1][1], a[0], a[1]) <= tol);
}
/** Topmost item under p; flags > texts > wires > symbols > drawings (`drawings` false: none of
 *  them, while probing: no target there; `only`: just the items it accepts, a differential
 *  probe's end a wire or label even under a text). */
export function hit(items: Item[], lib: Lib, p: Pt, tol: number, drawings = true, only?: (it: Item) => boolean, at?: ReturnType<typeof connPins>): number {
  let best = -1, rank = 9;
  const left = leftLabels(items);
  items.forEach((it, i) => {
    if (it.t === "raw" || RANK[it.t] > rank || (it.t === "draw" && !drawings) || (only && !only(it))) return; // equal rank: later = drawn on top wins
    const ok = it.t === "wire" ? distSeg(p, it.x1, it.y1, it.x2, it.y2) <= tol
      : it.t === "conn" ? connShape(it, (at ??= connPins(items, lib))).pts.some((a, j, o) => j > 0 && distSeg(p, o[j - 1][0], o[j - 1][1], a[0], a[1]) <= tol) // (as drawn)
      : it.t === "draw" ? onDrawing(it, p, tol)
      : inBox(box(it, lib, left)!, p, tol);
    if (ok) (best = i), (rank = RANK[it.t]);
  });
  return best;
}

/** Junction dots, unconnected pins, and whether a point is a connection (for ending wires). */
export function connectivity(items: Item[], lib: Lib) {
  let at: ReturnType<typeof connPins> | undefined;
  const pts = new Map<string, { p: Pt; ends: number; pins: number; flags: number; signal: number; domain?: string }>();
  const add = (p: Pt, k: "ends" | "pins" | "flags", signal = false, domain?: string) => {
    const e = pts.get(key(...p)) ?? { p, ends: 0, pins: 0, flags: 0, signal: 0 };
    e[k]++;
    if (signal) e.signal++;
    e.domain ??= domain;
    pts.set(key(...p), e);
  };
  const wires = items.filter((it): it is Extract<Item, { t: "wire" }> => it.t === "wire");
  for (const it of items) {
    if (it.t === "wire") add([it.x1, it.y1], "ends"), add([it.x2, it.y2], "ends");
    else if (it.t === "conn") (({ pts: ps, domain }) => ps.length >= 2 && (add(ps[0], "ends", false, domain), add(ps[ps.length - 1], "ends", false, domain)))(connShape(it, (at ??= connPins(items, lib)))); // (as drawn: ends on the pins)
    else if (it.t === "flag") add([it.x, it.y], "flags");
    else if (it.t === "sym") ((def) => ((own) => pins(it, def).forEach((p, k) => add(p, "pins", !!own[k]?.dir)))(instPins(it, def)))(defOf(lib, it)); // (a signal's: its causality)
  }
  // (a dot: where it is and the domain of a connection there, for its color; a wire's: none)
  const dots: [number, number, string?][] = [], open: Pt[] = [];
  // ponytail: O(points × wires); fine for hand-drawn schematics, add a spatial index past ~10k wires.
  for (const e of pts.values()) {
    const through = wires.filter((w) => inside(e.p, w)).length;
    const total = e.ends + e.pins + 2 * through;
    if (total >= 3 && e.ends + through > 0) dots.push([...e.p, e.domain]);
    // (open: a physical connector, a fluid port, a pin; a signal input open takes its preset, an
    // output open is read by no one: no hint)
    if (e.pins === 1 && total === 1 && !e.flags && !e.signal) open.push(e.p);
  }
  const isConn = (p: Pt) => pts.has(key(...p)) || wires.some((w) => inside(p, w));
  return { dots, open, isConn };
}

/** Rubber-band drag: selected items move, wire ends / flags touching them follow, and no
 *  connection is lost (LTspice keeps them too):
 *  - a wire whose both ends move (it joins two moving parts) moves whole, like a selected one;
 *  - an unselected wire ending inside a wholly moving wire (a T-leg) follows it;
 *  - a wire that stretches (one end, or a point inside it, moves) is first cut at the connection
 *    points inside it (T-junctions, pins, labels): only the piece at the moving point stretches,
 *    so a junction further along does not slide off the slanted wire.
 *  The cut pieces are appended (the items' indices, and so the selection, stay valid). */
export function dragPlan(items: Item[], lib: Lib, sel: Set<number>) {
  type Wire = Extract<Item, { t: "wire" }>;
  const conn: Pt[] = [];
  const moving = new Set<string>(), movingPts: Pt[] = [];
  const move = (p: Pt) => moving.has(key(...p)) || (moving.add(key(...p)), movingPts.push(p));
  // pins of parts that stay: a wire must not take a connection away from them (a selected wire's
  // end on one stays there: the wire stretches; with both ends on such pins it moves whole and is
  // bridged back to them, below)
  const fixed = new Set(items.flatMap((it, i) => (it.t === "sym" && !sel.has(i) ? pins(it, defOf(lib, it)).map((p) => key(...p)) : [])));
  items.forEach((it, i) => {
    const ps: Pt[] = it.t === "wire" ? [[it.x1, it.y1], [it.x2, it.y2]] : it.t === "flag" ? [[it.x, it.y]] : it.t === "sym" ? pins(it, defOf(lib, it)) : [];
    conn.push(...ps);
    if (sel.has(i)) ps.forEach((p) => (it.t !== "wire" || !fixed.has(key(...p))) && move(p));
  });
  const ends = (w: Wire): Pt[] => [[w.x1, w.y1], [w.x2, w.y2]];
  const pinned = (w: Wire) => conn.some((p) => inside(p, w) && fixed.has(key(...p))); // (cheap test first)
  // wires that move whole, and what hangs on them: a worklist, each wire once. A wire whose ends
  // both move joins (one with a resting part's pin on it stretches instead: the pin keeps its wires)
  const whole = new Set<number>(), work: number[] = [];
  const atEnd = new Map<string, number[]>(); // wires by end point
  items.forEach((it, i) => it.t === "wire" && ends(it).forEach((p) => atEnd.set(key(...p), [...(atEnd.get(key(...p)) ?? []), i])));
  const join = (i: number) => {
    const it = items[i];
    // both ends moving (selected or not; cheap test first), and no resting part's pin on it: else
    // it stretches around the pin
    if (whole.has(i) || it.t !== "wire" || !ends(it).every((p) => moving.has(key(...p))) || pinned(it)) return;
    whole.add(i), work.push(i);
  };
  items.forEach((_, i) => join(i));
  // a selected wire between two resting pins: it moves whole (T-legs on it follow, below), and new
  // wires keep those pins on it — its ends' and any resting pin inside it
  const bridged = items.flatMap((it, i): [Wire, Pt[]][] =>
    it.t === "wire" && sel.has(i) && ends(it).every((p) => fixed.has(key(...p)))
      ? (whole.add(i), work.push(i), [[it, [...ends(it), ...conn.filter((p) => fixed.has(key(...p)) && inside(p, it))]]])
      : []);
  // what can follow a whole wire: unselected wire ends and labels on it
  const followers = items.flatMap((o, j): Pt[] => (sel.has(j) ? [] : o.t === "wire" ? ends(o) : o.t === "flag" ? [[o.x, o.y]] : []));
  while (work.length) {
    const w = items[work.pop()!] as Wire;
    for (const p of followers) {
      if (!inside(p, w) || moving.has(key(...p)) || fixed.has(key(...p))) continue;
      move(p); // a T-leg follows
      (atEnd.get(key(...p)) ?? []).forEach(join); // its wire may now move whole too
    }
  }
  const all: Item[] = [], pieces: Item[] = [], groups: number[][] = []; // groups: a cut wire's pieces, in order
  items.forEach((it, i) => {
    if (it.t !== "wire" || whole.has(i) || !(ends(it).some((p) => moving.has(key(...p))) || movingPts.some((p) => inside(p, it)))) return void all.push(it);
    // cut where it matters only: at a moving point inside it, and at the nearest connection on
    // each side of every moving point (further junctions stay on an unmoved piece: no fragments)
    const d = (p: Pt) => Math.abs(p[0] - it.x1) + Math.abs(p[1] - it.y1); // along the wire
    const inner = [...new Map(conn.filter((p) => inside(p, it)).map((p) => [key(...p), p])).values()].sort((p, q) => d(p) - d(q));
    const marks = [...ends(it), ...inner].filter((p) => moving.has(key(...p))).map(d);
    const cuts = inner.filter((p, k) => moving.has(key(...p)) || marks.some((m) =>
      (d(p) > m && (k === 0 || d(inner[k - 1]) <= m)) || (d(p) < m && (k === inner.length - 1 || d(inner[k + 1]) >= m))));
    const pts: Pt[] = [[it.x1, it.y1], ...cuts, [it.x2, it.y2]];
    if (cuts.length) groups.push([all.length, ...cuts.map((_, k) => items.length + pieces.length + k)]);
    pts.slice(1).forEach(([x2, y2], k) => (k ? pieces : all).push({ ...it, x1: pts[k][0], y1: pts[k][1], x2, y2 }));
  });
  all.push(...pieces);
  // pieces that end up in line again (not stretched, or dragged back) become one wire again: a
  // junction inside a wire stays connected (LTspice's rule), so nothing is lost, and nothing piles up
  const rejoin = (out: Item[]): Item[] => {
    const gone = new Set<number>();
    for (const g of groups) {
      let cur = g[0];
      for (const k of g.slice(1)) {
        const [a, b] = [out[cur], out[k]] as Wire[];
        const [ux, uy, vx, vy] = [a.x2 - a.x1, a.y2 - a.y1, b.x2 - b.x1, b.y2 - b.y1];
        if (a.x2 === b.x1 && a.y2 === b.y1 && ux * vy === uy * vx && ux * vx + uy * vy > 0) (out[cur] = { ...a, x2: b.x2, y2: b.y2 }), gone.add(k);
        else cur = k;
      }
    }
    return gone.size ? out.filter((_, i) => !gone.has(i)) : out; // only appended pieces go: indices below stay
  };
  const bridges = (dx: number, dy: number): Item[] =>
    bridged.flatMap(([w, at]) => [...new Map(at.map((p) => [key(...p), p])).values()].map(([x, y]) => ({ ...w, x1: x, y1: y, x2: x + dx, y2: y + dy })));
  return (dx: number, dy: number): Item[] => [
    ...rejoin(all.map((it, i) => {
      if (it.t === "raw") return it;
      if (i < items.length && (whole.has(i) || (sel.has(i) && items[i].t !== "wire"))) {
        return shifted(it, dx, dy);
      }
      if (it.t === "wire") {
        const a = moving.has(key(it.x1, it.y1)), b = moving.has(key(it.x2, it.y2));
        return a || b ? { ...it, x1: it.x1 + (a ? dx : 0), y1: it.y1 + (a ? dy : 0), x2: it.x2 + (b ? dx : 0), y2: it.y2 + (b ? dy : 0) } : it;
      }
      if (it.t === "flag" && moving.has(key(it.x, it.y))) return { ...it, x: it.x + dx, y: it.y + dy };
      return it;
    })),
    ...bridges(dx, dy), // (zero-length while not moved: dropped on commit)
  ];
}

const zeroWire = (it: Item) => it.t === "wire" && it.x1 === it.x2 && it.y1 === it.y2;
export const dropZeroWires = (items: Item[]) => items.filter((it) => !zeroWire(it));
/** Drop zero-length wires and carry a selection (item indices) across the removal. */
export function dropZeroWiresKeepSel(items: Item[], sel: number[]) {
  const map = new Map<number, number>();
  const out = items.filter((it, i) => !zeroWire(it) && (map.set(i, map.size), true));
  return { items: out, sel: sel.flatMap((i) => (map.has(i) ? [map.get(i)!] : [])) };
}

/** Rotate a symbol in place: keep its bbox centre on the grid. */
export function rotateInPlace(it: Sym, lib: Lib, f: (r: string) => string): Sym {
  const def = defOf(lib, it);
  const [a, b, c, d] = symBox(it, def);
  const next = { ...it, rot: f(it.rot) };
  const [e, g, h, k] = symBox(next, def);
  return { ...next, x: it.x + snap((a + c - e - h) / 2), y: it.y + snap((b + d - g - k) / 2) };
}

/** A part's SPICE prefix letter: its own Prefix attribute (LTspice: X calls a subcircuit) over the
 *  symbol's, as the netlister has it. */
export const prefixOf = (it: Sym, def?: SymbolDef) => ((it.attrs.Prefix?.trim() || def?.prefix || "")[0] ?? "").toUpperCase();

/** A label's port kind (In, Out, BiDir; "" none): its IOPIN line. */
export const portOf = (extra?: string[]) => extra?.find((l) => l.startsWith("IOPIN "))?.split(/\s+/)[3] ?? "";

/** ngspice voltage expression. Always quoted: ngspice misparses 3V3/5V and reads gt/and/not as operators. */
export const vexpr = (net: string) => (net === "0" ? "0" : `v("${net}")`); // (ground: no vector)

/** `P(R1)` in a trace expression: what `power(name)` gives for that part (the voltage across it
 *  times its current); a name it gives nothing for stays as written. */
export const expandPowers = (expr: string, power: (name: string) => string) =>
  expr.replace(POWER_CALLS, (m, name: string) => ((p) => (p ? `(${p})` : m))(power(name)));
/** A part's power in a trace expression, `P(R1)` (its name: group 1). */
export const POWER_CALL = /\bP\s*\(\s*([^()\s,]+)\s*\)/i;
const POWER_CALLS = new RegExp(POWER_CALL.source, "gi");
/** P() of anything (exprUnit's watts): an expression that asks for a power. */
export const POWER_ANY = /\bP\s*\(/i;

/** `expr` with each call of `name` (any case, blanks before `(` too) replaced by what `f` makes of
 *  its arguments (split at the commas outside parentheses); null: left as written. */
function replaceCalls(expr: string, name: string, f: (args: string[]) => string | null): string {
  const re = new RegExp(`\\b${name}\\s*\\(`, "gi");
  let out = "", from = 0, m: RegExpExecArray | null;
  while ((m = re.exec(expr))) {
    let depth = 0, end = -1;
    const args: string[] = [];
    let start = m.index + m[0].length;
    for (let i = start - 1; i < expr.length; i++) {
      const c = expr[i];
      if (c === "(") depth++;
      else if (c === ")" && --depth === 0) { end = i; break; }
      else if (c === "," && depth === 1) args.push(expr.slice(start, i).trim()), (start = i + 1);
    }
    if (end < 0) break;
    args.push(expr.slice(start, end).trim());
    const r = f(args);
    if (r == null) { // (left as written, but what is called inside it is not)
      const upTo = m.index + m[0].length;
      out += expr.slice(from, upTo);
      from = re.lastIndex = upTo;
      continue;
    }
    out += expr.slice(from, m.index) + r;
    from = end + 1;
    re.lastIndex = end + 1;
  }
  return out + expr.slice(from);
}

/** The netlist's `.func f(x) {…}` in a trace expression, as LTspice's plot defs: ngspice's plot
 *  expressions know none. A call becomes its body, each parameter its argument in parentheses;
 *  calls of other functions in it too (10 rounds at most: a recursive one stops there). */
export function funcsIn(expr: string, text: string): string {
  const { funcs: defs, withParams } = deckDefs(text);
  if (!defs.length) return expr;
  for (let round = 0; round < 10; round++) {
    const before = expr;
    for (const d of defs) {
      // (all parameters at once: an argument's own letters are not a parameter's; any case, as SPICE)
      // (not a function's name: a parameter v is no V(out))
      if (d.stepped) continue; // (see funcsLeft)
      const re = new RegExp(`\\b(${d.params.join("|")})\\b(?!\\s*\\()`, "gi"), low = d.params.map((p) => p.toLowerCase());
      expr = replaceCalls(expr, d.name, (given) => {
        const args = given.length === 1 && !given[0] ? [] : given; // (`vt()`: none)
        if (args.length !== d.params.length) return null;
        // (in parentheses, an expression; inside a probe call, V(a): the name as given, no parentheses)
        const arg = (p: string, bare: boolean) => (bare ? args[low.indexOf(p.toLowerCase())] : `(${args[low.indexOf(p.toLowerCase())]})`);
        const probes = d.body.match(PROBE) ?? [];
        const filled = d.params.length ? d.body.split(PROBE).reduce((o, seg, k) => o + seg.replace(re, (p) => arg(p, false)) + (probes[k]?.replace(re, (p) => arg(p, true)) ?? ""), "") : d.body;
        return `(${withParams(filled)})`;
      });
    }
    if (expr === before) break;
  }
  return expr;
}

/** A .func: its name, parameters and body; `stepped`: a parameter .step varies that the body uses. */
type FuncDef = { name: string; params: string[]; body: string; stepped?: string };
/** The top level's .func and .param definitions of a netlist (a subcircuit's are its own), parsed
 *  once per text (the traces of a run all ask). */
let DEFS: { text: string; funcs: FuncDef[]; params: Map<string, string>; stepped: Map<string, string>; parts: Set<string>; lines: string[]; steppedIn: (s: string) => string | undefined; withParams: (body: string) => string } | null = null;
/** A probe call in an expression, `V(out)`, `I(R1)`, `Ib(Q1)`, `P(R1)`: its argument is a name, no expression. */
const PROBE = /\b(?:v|i|p|i[bcdegsx])\s*\([^)]*\)/gi;
function deckDefs(text: string) {
  if (DEFS?.text === text) return DEFS;
  let depth = 0;
  // (a line's `;` or `$` comment is not of its body; a statement continued on + lines is one line,
  // comment lines between them skipped, as SPICE does)
  const kept = text.split("\n").filter((l) => { const t = l.trim().toLowerCase(); depth = Math.max(0, depth + (t.startsWith(".subckt") ? 1 : t.startsWith(".ends") ? -1 : 0)); return depth === 0; }).map((l) => l.split(/;|\/\/|(?:^|\s)\$/)[0]);
  const joined: string[] = [];
  let last = -1;
  for (const l of kept) {
    const t = l.trim();
    if (t.startsWith("+") && last >= 0) joined[last] += " " + t.slice(1).trim();
    else {
      joined.push(l);
      if (t && !/^[*#]/.test(t)) last = joined.length - 1; // (`;`, `$` comments are cut above)
    }
  }
  const top = joined.join("\n");
  // (the top level's .param values too: a body's `Rs` means nothing to ngspice's plot expressions)
  const params = new Map<string, string>();
  for (const m of top.matchAll(/^\s*\.param\s+(.+)$/gim))
    for (const p of m[1].matchAll(/(\w+)\s*=\s*(\{[^}]*\}|'[^']*'|\S+)/g)) params.set(p[1].toLowerCase(), p[2].replace(/^[{']|[}']$/g, ""));
  // (a parameter .step varies, and each whose value depends on one: a value per step, which one
  // expression cannot hold; by the name it is stepped as, said so)
  const roots = new Map<string, string>();
  // (the netlist's own: a `* .step` the user commented out is none)
  for (const m of top.matchAll(/^\*\s*\.step\s+(?:(?:dec|oct|lin)\s+)?param\s+(\w+).*\(nomospice: one run per step\)\s*$/gim)) roots.set(m[1].toLowerCase(), m[1]);
  // (a part a .step varies itself, .step R1 …: its value differs per step too)
  const parts = new Set([...top.matchAll(/^\*\s*\.step\s+(?:(?:dec|oct|lin)\s+)?(?!param\b)(\w+).*\(nomospice: one run per step\)\s*$/gim)].map((m) => m[1].toLowerCase()));
  let rootsRe: RegExp | null = null; // (built anew when roots grows)
  const mentions = (body: string) => (roots.size ? body.replace(PROBE, "").match((rootsRe ??= new RegExp(`\\b(${[...roots.keys()].join("|")})\\b(?!\\s*\\()`, "i")))?.[1] : undefined);
  for (let round = 0; round < 8; round++) {
    let more = false;
    for (const [k, v] of params) {
      const hit = roots.has(k) ? undefined : mentions(v);
      if (hit) roots.set(k, roots.get(hit.toLowerCase())!), (rootsRe = null), (more = true);
    }
    if (!more) break;
  }
  // (a stepped one, by the name .step varies: `K2 (of K)`)
  const steppedIn = (body: string) => ((hit) => hit && (roots.get(hit.toLowerCase())!.toLowerCase() === hit.toLowerCase() ? hit : `${hit} (of ${roots.get(hit.toLowerCase())})`))(mentions(body));
  // (not a stepped one: left as its name, funcsLeft says it)
  const fixed = [...params.keys()].filter((k) => !roots.has(k));
  const names = fixed.length ? new RegExp(`\\b(${fixed.join("|")})\\b(?!\\s*\\()`, "gi") : null;
  const withParams = (body: string) => {
    if (!names) return body;
    for (let round = 0; round < 8; round++) {
      const before = body;
      const ps = body.match(PROBE) ?? [];
      body = body.split(PROBE).reduce((o, seg, k) => o + seg.replace(names, (n) => `(${params.get(n.toLowerCase())})`) + (ps[k] ?? ""), "");
      if (body === before) break;
    }
    return body;
  };
  const funcs = [...top.matchAll(/^\s*\.func(?:tion)?\s+(\w+)\s*\(([^)]*)\)\s*=?\s*(.+?)\s*$/gim)].map((m): FuncDef => {
    const body = m[3].replace(/^\{(.*)\}$/, "$1").replace(/^'(.*)'$/, "$1");
    const params = m[2].split(/[\s,]+/).filter(Boolean);
    // (its own parameters, R in .func par(R, x), are its own: no stepped .param of that name)
    return { name: m[1], params, body, stepped: steppedIn(params.length ? body.replace(new RegExp(`\\b(${params.join("|")})\\b(?!\\s*\\()`, "gi"), " ") : body) };
  });
  DEFS = { text, funcs, params, stepped: roots, parts, lines: text.split("\n"), steppedIn, withParams };
  return DEFS;
}

/** Why a trace (written out by funcsIn) cannot be plotted: a `.func` whose body uses a parameter
 *  that `.step` varies, or such a parameter in it otherwise, which one expression cannot hold per step. */
export function funcsLeft(expr: string, text: string): string | null {
  const { funcs, stepped, steppedIn } = deckDefs(text);
  if (!stepped.size) return null;
  const d = funcs.find((d) => d.stepped && new RegExp(`\\b${d.name}\\s*\\(`, "i").test(expr));
  const hit = d ? undefined : steppedIn(expr);
  return d ? `${d.name}(): its .func uses ${d.stepped}, which .step varies; a trace cannot take a value per step` : hit ? `the trace uses ${hit}, which .step varies; a trace cannot take a value per step` : null;
}

/** A two-port quantity of `.net` in a trace expression: S21(V1), S11(V1), Zin(V1). */
export const TWO_PORT_CALL = /\b(s11|s21|zin)\s*\(/i;

/** `.net [<out>] <V source> …` as it stands in the run's netlist: the output (`I(R1)`, `V(out, ref)`
 *  with blanks; none: a one-port), the source (a voltage source), the rest (Rin=, Rout=). */
export const NET_DIRECTIVE = /^\*\s*\.net\s+(?:([IV]\s*\([^)]*\)|\S+)\s+)?(V\S*)(.*?)\s*; nomospice: two-port\s*$/im; // (the netlist's mark: a `* .net` of the user's is none)

/** LTspice's `.net` (a comment in the run's netlist: ngspice has no such analysis) in a trace
 *  expression of an .ac result: Zin(V1), S11(V1) and S21(V1) of the two-port from source V1 to the
 *  load R1 (`.net I(R1) V1`), as the circuit terminates it: V1's Rser the input's reference
 *  impedance, R1 the output's (V1's AC amplitude the drive). One drive gives these only: S12, S22,
 *  other reference impedances (LTspice's Rin=, Rout=), V(out) without a load or a current source as
 *  the input would take more, as would another AC source (said: left as written). */
export function twoPortIn(expr: string, nl: Netlist): string {
  if (!TWO_PORT_CALL.test(expr)) return expr;
  const m = NET_DIRECTIVE.exec(nl.text);
  if (!m || /\b(rin|rout)\s*=/i.test(m[3])) return expr;
  const [, spec, src] = m, out = (spec ?? "").replace(/\s+/g, ""); // (`.net V1`, a one-port: Zin and S11 only)
  const { lines, params, stepped, parts } = deckDefs(nl.text);
  const nets = (inst: string) => nl.nets[nl.insts.findIndex((x) => x.toLowerCase() === inst.toLowerCase())];
  const across = (p?: string[]) => (p?.length === 2 ? `(${vexpr(p[0])}-${vexpr(p[1])})` : "");
  const vin = across(nets(src));
  if (!vin) return expr;
  // (the netlist's statements: + lines joined, comments cut, each with its subcircuit depth; a
  // .control block's none, `#` lines comments; words split at blanks, `=`, `,`, `AC=1` as ngspice reads it)
  let depth = 0, control = false;
  const logical: [string[], number][] = [];
  for (const raw of lines) {
    const l = raw.split(/;|\/\/|(?:^|\s)\$/)[0].trim();
    control = (control || /^\.control\b/i.test(l)) && !/^\.endc\b/i.test(l);
    if (!l || /^[*#]/.test(l) || control || /^\.endc\b/i.test(l)) continue;
    const w = (x: string) => x.split(/[\s=,]+/).filter(Boolean);
    if (l.startsWith("+") && logical.length) logical[logical.length - 1][0].push(...w(l.slice(1)));
    else if (!w(l).length) continue; // (a line of `=` alone: no statement)
    // (a stray .ends hides nothing)
    else logical.push([w(l), depth]), (depth = Math.max(0, depth + (/^\.subckt\b/i.test(l) ? 1 : /^\.ends\b/i.test(l) ? -1 : 0)));
  }
  // (a top-level element's words: indented, over + lines)
  const line = (name: string) => logical.find(([w, d]) => d === 0 && w[0].toLowerCase() === name.toLowerCase())?.[0];
  // (a value `{RL}` of a .param: the value itself, where that is a number; one .step varies: not)
  const resolved = (x?: string) => ((m) => (m && !stepped.has(m[1].toLowerCase()) ? params.get(m[1].toLowerCase()) ?? x : x))(x ? /^\{\s*(\w+)\s*\}$/.exec(x) : null);
  // (an amplitude written as 0, `0V`, `-0`, `0µ`, or a top-level .param of 0; in doubt, a drive)
  const zero = (x: string, top = true) => ((v) => /^[-+]?[0.]+(e[-+]?\d+)?[a-zµ]*$/i.test(v) && parseFloat(v) === 0)(top ? resolved(x)! : x);
  // (`AC 1`, also ngspice's `acmag=1`; the last one, as ngspice sets them in order)
  const lastAt = (w: string[], re: RegExp) => w.map((x, j) => (j >= 3 && re.test(x) ? j : -1)).reduce((a, b) => Math.max(a, b), -1);
  const acAt = (w: string[]) => lastAt(w, /^(ac|acmag)$/i);
  const acOf = (w: string[]) => ((k) => (k > 0 ? w[k + 1] ?? "1" : ""))(acAt(w));
  // (another AC drive, `V2 x 0 AC 1`, also over + lines or in a subcircuit (a V1 there too): the
  // voltages are not this source's alone)
  // ponytail: the netlist's own sources only, not those of an included file
  // (`acphase=` alone a drive too: its magnitude 1)
  if (logical.some(([w, d]) => /^[vi]/i.test(w[0]) && (d > 0 || w[0].toLowerCase() !== src.toLowerCase()) && (acOf(w) ? !zero(acOf(w), d === 0) : lastAt(w, /^acphase$/i) > 0))) return expr;
  const z0 = resolved(line(`R${src}_rser`)?.[3]);
  // (the AC amplitude after the nodes, `AC 1`: a node named ac is none; no AC part, or one of 0:
  // nothing drives the two-port, Zin would be 0/0)
  const own = line(src) ?? [], vs = acOf(own);
  if (!vs || zero(vs)) return expr;
  // (a drive of a phase, a number not 0 or a parameter's: not folded in; a waveform after it is none)
  // (`acphase=90` too)
  // (the phase after the amplitude, or `acphase=`: either not 0, a parameter's, a quoted one: not folded in)
  const kp = lastAt(own, /^acphase$/i), p2 = own[acAt(own) + 2];
  const turned = (p?: string) => !!p && (/^[{']/.test(p) || (Number.isFinite(parseFloat(p)) && parseFloat(p) !== 0));
  const phased = turned(p2 && /^[-+\d.{']/.test(p2) ? p2 : undefined) || (kp > 0 && turned(own[kp + 1]));
  const drive = nets(src)?.[0] === "0" ? `-${vs}` : vs; // (the source drawn with its + pin at ground: its EMF the other way)
  const zin = `(${vin}/(-I(${src})))`; // (I(V1): into its + pin)
  const r = /^I\((\w+)\)$/i.exec(out);
  // (a resistor of a plain value as the load, an Rser of one as the source's: else no reference)
  const plain = (x?: string) => !!x && /^[\d.]+(e[-+]?\d+)?[a-zµ]*$/i.test(x);
  // (the load to ground: its node's voltage, whichever way the resistor is drawn)
  const loadV = (p?: string[]) => (p?.length !== 2 ? "" : p[0] === "0" ? vexpr(p[1]) : p[1] === "0" ? vexpr(p[0]) : across(p));
  // (a load that .step varies itself: its value differs per step)
  const [vl, rl] = r && /^r/i.test(r[1]) && !parts.has(r[1].toLowerCase()) && plain(resolved(line(r[1])?.[3])) ? [loadV(nets(r[1])), resolved(line(r[1])?.[3])] : ["", undefined];
  let e = expr;
  for (const f of ["zin", "s11", "s21"]) {
    e = replaceCalls(e, f, ([s]) => s?.toLowerCase() !== src.toLowerCase() ? null
      : f === "zin" ? zin
      : !plain(z0) ? null
      : f === "s11" ? `((${zin}-(${z0}))/(${zin}+(${z0})))`
      : vl && rl && plain(vs) && !phased ? `(2*${vl}/(${drive})*sqrt((${z0})/(${rl})))` : null); // (S21 alone needs the drive)
  }
  return e;
}

/** A wire or a label: what has a net (a voltage to probe, a differential probe's end). */
export const isNet = (it: Item | undefined) => it?.t === "wire" || it?.t === "flag";

/** Whether part `i` of netlist `nl` runs one of nomospice's own model subcircuits (an op-amp's XU1, a
 *  gate's; as the netlister says: not a `.subckt` of the user's of that name): its insides and pin
 *  currents are no part of the user's circuit, so the operating point leaves them out of its table
 *  and drawing. A block, a `.subckt` of the user's, a library's model: shown as they are. */
export const modelSub = (nl: Netlist | null | undefined, i: number) => !!nl?.own_models?.[i];

/** The name of part `i`'s current, which is also its trace expression (the backend reads I(R1),
 *  Ib(Q1) …): into `pin` where that has a sensor, else the part's own (pin 1; a source's I(V1)).
 *  "": none (a subcircuit's current is per pin). */
export function partCurrent(nl: Netlist, i: number, pin?: number) {
  const named = nl.pin_currents?.[i] ?? [];
  return (pin != null && named[pin]) || (nl.probes[i] ? named[0] ?? "" : "");
}

/** Part `i`'s power if it has two pins: the voltage across it times the current into pin 1 —
 *  positive where it takes power (a resistor), negative where it gives it (a source); else "". */
export function powerExpr(nl: Netlist, i: number) {
  const pins = nl.nets[i], cur = partCurrent(nl, i);
  return cur && pins?.length === 2 ? `(${vexpr(pins[0])}-${vexpr(pins[1])})*${cur}` : "";
}

/** Each P(R1) in `expr` the product of voltage and current by netlist `nl` (a trace's P(R1)
 *  follows the part when it is rewired): the part by the name it is drawn with (its current's,
 *  I(D1)), else by its netlist's (XD1, a subcircuit U1's XU1). */
export function powersIn(expr: string, nl: Netlist) {
  const part = (n: string) => {
    const drawn = nl.insts.findIndex((_, j) => partCurrent(nl, j).toLowerCase() === `i(${n})`);
    return drawn >= 0 ? drawn : nl.insts.findIndex((x) => x.toLowerCase() === n || x.toLowerCase() === `x${n}`);
  };
  return expandPowers(expr, (n) => powerExpr(nl, part(n.toLowerCase())));
}

/** The pins of a Modelica diagram's connections: where `v1.port_b` (a top-level connector: `In1`)
 *  is, and its domain; null if no part has it. */
export function connPins(items: Item[], lib: Lib) {
  const byInst = new Map(items.flatMap((it) => (it.t === "sym" ? [[it.attrs.InstName ?? "", it] as const] : [])));
  /** (`side`: its way out of its part, along x from its left or right edge, along y from its top or bottom) */
  return (ref: string): { p: Pt; domain: string; side: "h" | "v" } | null => {
    const dot = ref.indexOf(".");
    const it = byInst.get(dot < 0 ? ref : ref.slice(0, dot)), pin = dot < 0 ? "" : ref.slice(dot + 1);
    const def = it && defOf(lib, it), own = it && def ? instPins(it, def) : [];
    // (a whole vector, `connect(mux.y, demux.u)`: at its centre)
    const q = own.find((q) => q.name === pin) ?? def?.pins.find((q) => q.dim && q.name === pin);
    if (!it || !q) return null;
    const p = pinPt(it, scaleOf(it), q), [x0, y0, x1, y1] = symBox(it, def);
    const side = Math.min(Math.abs(p[0] - x0), Math.abs(p[0] - x1)) <= Math.min(Math.abs(p[1] - y0), Math.abs(p[1] - y1)) ? "h" : "v";
    return { p, domain: q.domain ?? "", side };
  };
}

/** Whether each of a line's segments runs along x or along y. */
const square = (pts: Pt[]) => pts.every((q, j) => !j || q[0] === pts[j - 1][0] || q[1] === pts[j - 1][1]);

/** A line without its repeated points and the corners that are none (three in a row on one line). */
export function tidyLine(pts: Pt[]): Pt[] {
  const out: Pt[] = [];
  for (const q of pts) {
    const a = out[out.length - 2], b = out[out.length - 1];
    if (b && b[0] === q[0] && b[1] === q[1]) continue;
    if (a && b && ((a[0] === b[0] && b[0] === q[0]) || (a[1] === b[1] && b[1] === q[1]))) out[out.length - 1] = q;
    else out.push(q);
  }
  return out;
}

/** A right-angled line from connector `a` to `b` (connPins), out of each along its way out: two
 *  along x, across halfway; two along y, the same; one of each, one corner. */
export function squareLine(a: { p: Pt; side: string }, b: { p: Pt; side: string }): Pt[] {
  const [[ax, ay], [bx, by]] = [a.p, b.p];
  if (ax === bx || ay === by) return [a.p, b.p];
  if (a.side !== b.side) return tidyLine(a.side === "h" ? [a.p, [bx, ay], b.p] : [a.p, [ax, by], b.p]);
  const m = snap((a.side === "h" ? ax + bx : ay + by) / 2);
  return tidyLine(a.side === "h" ? [a.p, [m, ay], [m, by], b.p] : [a.p, [ax, m], [bx, m], b.p]);
}

/** Line `pts` with its segment `j` moved across its way to `to`: a level one up or down, an upright
 *  one sideways, its neighbours following; an end segment leaves a corner at its connector, which
 *  stays. A slanted one stays as it is. */
export function moveSegment(pts: Pt[], j: number, to: Pt): Pt[] {
  const q = pts.map((v) => [...v] as Pt);
  const level = q[j][1] === q[j + 1][1], upright = q[j][0] === q[j + 1][0];
  if (level === upright) return pts;
  if (j === q.length - 2) q.push([...q[q.length - 1]] as Pt);
  if (j === 0) q.unshift([...q[0]] as Pt), j++;
  if (level) q[j][1] = q[j + 1][1] = to[1];
  else q[j][0] = q[j + 1][0] = to[0];
  return tidyLine(q);
}

/** A connection as drawn: its ends on its pins (where they are now), its bends between; and its
 *  domain (either end's). */
export function connShape(it: Extract<Item, { t: "conn" }>, at: ReturnType<typeof connPins>): { pts: Pt[]; domain: string } {
  const a = at(it.a), b = at(it.b), pts = pairs(it.p), domain = a?.domain || b?.domain || "";
  if (pts.length < 2) return { pts: a && b ? [a.p, b.p] : [], domain };
  // (a right-angled line stays so as its ends move: the corner next to each end moves with it along
  // the end's segment's way; a straight one gets a corner. Any other: its ends on its pins)
  const q = tidyLine(pts), n = q.length;
  if (!square(q) || n < 2) {
    if (a) pts[0] = a.p;
    if (b) pts[pts.length - 1] = b.p;
    return { pts, domain };
  }
  if (n === 2) {
    const level = q[0][1] === q[1][1] ? "h" : "v";
    return { pts: squareLine({ p: a?.p ?? q[0], side: a?.side ?? level }, { p: b?.p ?? q[1], side: b?.side ?? level }), domain };
  }
  if (a) {
    if (q[0][1] === q[1][1]) q[1][1] = a.p[1];
    else q[1][0] = a.p[0];
    q[0] = a.p;
  }
  if (b) {
    if (q[n - 1][1] === q[n - 2][1]) q[n - 2][1] = b.p[1];
    else q[n - 2][0] = b.p[0];
    q[n - 1] = b.p;
  }
  return { pts: tidyLine(q), domain };
}

/** A Modelica diagram's items as it takes them, after an edit of `prev`:
 *  - only Modelica components and connections (no wires, labels, texts, drawings, LTspice parts:
 *    the file has no place for them; a class the diagram had stays, whatever symbol it got);
 *  - a deleted part's connections go with it: those the edit left as they were, that name a
 *    part `prev` had and the edit has not (a connection to anything else stays: an array
 *    element, an inherited or unplaced component, one typed in the Text view);
 *  - connections follow: the ends of changed ones, and of those of changed parts, on their pins.
 *  Renames rewrite the connections where they are made (renameRefs). Unchanged items stay the
 *  same objects (written as they were). */
export function modelicaItems(prev: Item[], items: Item[], lib: Lib): Item[] {
  const inst = (r: string) => r.split(".")[0];
  // (compared by what they say, not as objects: a text parsed anew is the same diagram where it says the same)
  // (its size too, resized: its connections follow; and a vector connector's part its modifiers,
  // nPorts = 3, its ports moved: not any part's, a parameter changed leaves its lines as they are)
  const vec = (it: Extract<Item, { t: "sym" }>) => !!defOf(lib, it)?.pins.some((p) => p.dim);
  const key = (it: Item) => (it.t === "sym" ? `${it.attrs.InstName} ${it.sym} ${it.x} ${it.y} ${it.rot} ${it.attrs.MoScale ?? ""} ${vec(it) ? it.attrs.Modifiers ?? "" : ""}` : it.t === "conn" ? `${it.a} ${it.b} ${it.p.join(",")}` : "");
  const was = new Set(prev.map(key)), old = { has: (it: Item) => was.has(key(it)) };
  const had = new Set(prev.flatMap((it) => (it.t === "sym" ? [it.sym] : [])));
  // (a connection of the same two ends twice: once, as the file has it)
  const ends = new Set<string>(), twice = (it: Item) => it.t === "conn" && ends.size === ends.add([it.a, it.b].sort().join(" ")).size;
  // (an LTspice part, pasted from a schematic: attributes a diagram's components do not have,
  // Value, SpiceModel …; not by its symbol, a class whose name an LTspice symbol has is still one)
  // (a component's own: its name, modifiers, scale, its icon's place kept, its parameters to estimate)
  // (Prefixes: a new one's `inner`, as its class asks to be placed)
  const spice = (it: Item) => it.t === "sym" && Object.keys(it.attrs).some((k) => !["InstName", "Modifiers", "MoScale", "MoIconStays", "Estimate", "Prefixes"].includes(k));
  let its = items.filter((it) => it.t === "raw" || (it.t === "conn" && !twice(it)) || (it.t === "sym" && (had.has(it.sym) || !spice(it))));
  const names = new Set(its.flatMap((it) => (it.t === "sym" ? [it.attrs.InstName ?? ""] : [])));
  // (one the text still names, its Placement taken away in the Text view, say: not gone)
  const named = (n: string) => /^[A-Za-z_]\w*$/.test(n) && hasName(its, n);
  const gone = new Set(prev.flatMap((it) => (it.t === "sym" && !names.has(it.attrs.InstName ?? "") && !named(it.attrs.InstName ?? "") ? [it.attrs.InstName ?? ""] : [])));
  if (gone.size) its = its.filter((it) => it.t !== "conn" || !old.has(it) || !(gone.has(inst(it.a)) || gone.has(inst(it.b))));
  // (a vector connector's element no longer there, nPorts made smaller: its connections the edit
  // left as they were go; one the edit makes, typed in the Text view, stays; a size not worked
  // out here, `nPorts = N` of the model's: they stay)
  const syms = new Map(its.flatMap((it) => (it.t === "sym" ? [[it.attrs.InstName ?? "", it] as const] : [])));
  const lost = (r: string) => {
    const m = /^([^.]+)\.(\w+)\[(\d+)\]$/.exec(r), it = m && syms.get(m[1]), def = it && defOf(lib, it), p = m && def?.pins.find((q) => q.dim && q.name === m[2]);
    const n = it && def && p ? vecSize(it, def, p.dim!) : undefined;
    return n !== undefined && +m![3] > n;
  };
  its = its.filter((it) => it.t !== "conn" || !old.has(it) || !(lost(it.a) || lost(it.b)));
  const moved = new Set(its.flatMap((it) => (it.t === "sym" && !old.has(it) ? [it.attrs.InstName ?? ""] : [])));
  const at = connPins(its, lib);
  return netMedia(prev, its.map((it) => {
    // (the model's connector moved here, its icon's place its diagram's so far, no iconTransformation of its
    // own: its icon keeps it where it was, the two places apart from now on; written so, see comp_text)
    if (it.t === "sym" && !old.has(it) && it.extra?.[0] && !it.extra[0].includes("iconTransformation") && !it.attrs.MoIconStays
      && ((d) => d?.pins.length === 1 && d.pins[0].name === "")(defOf(lib, it))) return { ...it, attrs: { ...it.attrs, MoIconStays: "1" } };
    if (it.t !== "conn" || it.p.length < 4 || !(!old.has(it) || moved.has(inst(it.a)) || moved.has(inst(it.b)))) return it;
    const p = connShape(it, at).pts.flat();
    return p.every((v, k) => v === it.p[k]) ? it : { ...it, p };
  }), lib);
}

/** Each part's signal connectors (inputs, outputs) not connected (an input given a value, `y =
 *  0.5`, too: its preset): what a running diagram leaves out, and the design but where it is wanted
 *  (the rest is clearer so). */
export function unwiredPins(items: Item[], lib: Lib): Map<string, Set<string>> {
  const wired = new Set(items.flatMap((it) => (it.t === "conn" ? [it.a, it.b].map((r) => r.replace(/\[[^\]]*\]$/, "")) : [])));
  const out = new Map<string, Set<string>>();
  for (const it of items) {
    const def = it.t === "sym" ? defOf(lib, it) : undefined;
    if (it.t !== "sym" || !def?.mo?.some((m) => m.pin)) continue;
    const inst = it.attrs.InstName ?? "";
    const off = pinsOn(it, def).filter((p) => p.name && p.dir && !wired.has(`${inst}.${p.name}`)).map((p) => p.name);
    if (off.length) out.set(inst, new Set(off));
  }
  return out;
}

/** The Fabelica library's net element: the medium of every component in its fluid net. */
export const NET = "Fabelica.Process.Net.NetMedium";
/** What a net without its own medium has: the Fabelica library's default. */
export const NET_MEDIUM = "Modelica.Media.Water.ConstantPropertyLiquidWater";
const redeclared = (p: string) => new RegExp(`^redeclare\\s+(?:replaceable\\s+)?package\\s+${p}\\s*=\\s*`);
/** The package a component's modifiers redeclare `p` to (`redeclare package Medium = …`). */
export function redeclaredTo(mods: string, p: string) {
  for (const m of modifiers(mods)) {
    const r = redeclared(p).exec(m);
    if (r) return m.slice(r[0].length).trim();
  }
}
/** Its modifiers with `p` redeclared to `to` (the one it had replaced, else added). */
export function redeclare(mods: string, p: string, to: string) {
  const all = modifiers(mods), k = all.findIndex((m) => redeclared(p).test(m)), m = `redeclare package ${p} = ${to}`;
  return (k < 0 ? [...all, m] : all.map((x, i) => (i === k ? m : x))).join(", ");
}

/** The diagram with its nets' media written: a fluid net (its components' ports joined by
 *  connections, through each component the package its port has, `Medium`; a heat exchanger's
 *  two sides `Medium_1`, `Medium_2`) that has a net element gets its medium, `redeclare package
 *  Medium = …` in each of its components (Modelica's way: each component its own medium). Nets
 *  without one are left as they are. Two net elements in one net: the one edited now, else the
 *  first, sets it for the other too (a net has one medium). */
export function netMedia(prev: Item[], items: Item[], lib: Lib): Item[] {
  const syms = new Map(items.flatMap((it) => (it.t === "sym" ? [[it.attrs.InstName ?? "", it] as const] : [])));
  if (![...syms.values()].some((it) => it.sym === NET)) return items;
  const port = (ref: string) => {
    const [inst, ...rest] = ref.split("."), it = syms.get(inst), name = rest.join(".").replace(/\[[^\]]*\]$/, "");
    const def = it && it.t === "sym" ? defOf(lib, it) : undefined, pin = it && it.t === "sym" && def ? pinsOn(it, def).find((p) => p.name === name) : undefined;
    return pin?.domain === "fluid" && pin.medium ? `${inst} ${pin.medium}` : undefined;
  };
  const up = new Map<string, string>(), root = (k: string): string => { const u = up.get(k); return !u || u === k ? k : root(u); };
  for (const it of items) {
    const a = it.t === "conn" ? port(it.a) : undefined, b = it.t === "conn" ? port(it.b) : undefined;
    if (a && b && root(a) !== root(b)) up.set(root(a), root(b));
  }
  const before = new Map(prev.flatMap((it) => (it.t === "sym" && it.sym === NET ? [[it.attrs.InstName ?? "", it.attrs.Modifiers ?? ""] as const] : [])));
  const media = new Map<string, string>();
  for (const [inst, it] of syms) {
    if (it.sym !== NET) continue;
    const r = root(`${inst} Medium`), m = redeclaredTo(it.attrs.Modifiers ?? "", "Medium") ?? NET_MEDIUM;
    if (!media.has(r) || before.get(inst) !== (it.attrs.Modifiers ?? "")) media.set(r, m);
  }
  return items.map((it) => {
    if (it.t !== "sym") return it;
    const was = it.attrs.Modifiers ?? "";
    const own = [...new Set(defOf(lib, it)?.pins.flatMap((p) => (p.domain === "fluid" && p.medium ? [p.medium] : [])) ?? [])];
    const mods = own.reduce((m, p) => ((to) => (to && redeclaredTo(m, p) !== to ? redeclare(m, p, to) : m))(media.get(root(`${it.attrs.InstName} ${p}`))), was);
    return mods === was ? it : { ...it, attrs: { ...it.attrs, Modifiers: mods } };
  });
}

/** What names part `from` named `to` instead: connections (`v101.port_a` → `v1.port_a`), and the
 *  equations, declarations and modifiers that use it (`tank.level > 1.8`; strings and comments,
 *  names that only end in it, `x.tank`, and a modifier's own name, `T` of `feed(T = 333.15)`, as
 *  they are). */
export function renameRefs(items: Item[], from: string, to: string): Item[] {
  if (from === to) return items;
  const ref = (r: string) => (r === from ? to : r.startsWith(`${from}.`) ? to + r.slice(from.length) : r);
  if (!/^[A-Za-z_]\w*$/.test(from)) return items.map((it) => (it.t === "conn" && (ref(it.a) !== it.a || ref(it.b) !== it.b) ? { ...it, a: ref(it.a), b: ref(it.b) } : it)); // (a quoted name, 'P 101': its connections)
  // (no lookbehind: older WebKit has none; what comes before a name is matched and given back)
  const re = (start: string) => new RegExp(`("(?:[^"\\\\]|\\\\.)*"|//[^\\n]*|/\\*[\\s\\S]*?\\*/)|((?:${start}[(,])\\s*(?:(?:final|each|redeclare|replaceable)\\s+)*${from}(?=\\s*(?:=(?!=)|\\()))|(^|[^\\w.])${from}(?!\\w)`, "g"); // (`final T = 1` too)
  const [inText, inMods] = [re(""), re("^|")]; // (a component's modifiers: `T = 1, …` from the start)
  const text = (t: string, r = inText) => t.replace(r, (m, kept?: string, mod?: string, pre?: string) => kept ?? mod ?? `${pre}${to}`);
  return items.map((it) => {
    if (it.t === "conn") return ref(it.a) !== it.a || ref(it.b) !== it.b ? { ...it, a: ref(it.a), b: ref(it.b) } : it;
    if (it.t === "raw") return ((line) => (line === it.line ? it : { ...it, line }))(text(it.line));
    const m = it.t === "sym" ? it.attrs.Modifiers : undefined;
    return it.t === "sym" && m && text(m, inMods) !== m ? { ...it, attrs: { ...it.attrs, Modifiers: text(m, inMods) } } : it;
  });
}

/** The connector of a Modelica diagram nearest to `p` within `tol`: how a connection names it
 *  (`v1.port_b`; a top-level connector: `In1`), where it is, its domain. */
export function pinNear(items: Item[], lib: Lib, p: Pt, tol: number): { ref: string; p: Pt; domain: string } | null {
  let best: { ref: string; p: Pt; domain: string } | null = null, d = tol;
  for (const it of items) {
    if (it.t !== "sym") continue;
    const def = defOf(lib, it), own = instPins(it, def);
    pins(it, def).forEach((q, k) => {
      const dist = Math.hypot(q[0] - p[0], q[1] - p[1]);
      if (dist <= d) (d = dist), (best = { ref: own[k].name ? `${it.attrs.InstName}.${own[k].name}` : it.attrs.InstName ?? "", p: q, domain: own[k].domain ?? "" });
    });
  }
  return best;
}

/** `a = 1, b(c = 2), d = {1, 2}` split at its top-level commas. */
export function modifiers(text: string): string[] {
  const out: string[] = [];
  let depth = 0, from = 0, str = false;
  // (by UTF-16 units, as slice counts: "💧" is two, and no quote or bracket)
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === '"' && text[i - 1] !== "\\") str = !str;
    else if (!str && "({[".includes(c)) depth++;
    else if (!str && ")}]".includes(c)) depth--;
    else if (!str && c === "," && !depth) out.push(text.slice(from, i)), (from = i + 1);
  }
  return [...out, text.slice(from)].map((m) => m.trim()).filter(Boolean);
}
type Params = [string, string, string][];
/** Where a modifier's value begins: its `=` outside brackets and strings (-1: none), `p(start = 2) = 5`. */
export const topEq = (m: string) => {
  let depth = 0, str = false;
  for (let i = 0; i < m.length; i++) {
    const c = m[i];
    if (c === '"' && m[i - 1] !== "\\") str = !str;
    else if (!str && "({[".includes(c)) depth++;
    else if (!str && ")}]".includes(c)) depth--;
    else if (!str && !depth && c === "=" && m[i + 1] !== "=") return i;
  }
  return -1;
};
/** A component's modifiers: its class's parameters' values (by name) and the other ones, as text. A
 *  parameter's own modifiers, `p(start = 2)` of `p(start = 2) = 5`, stay with the other ones. */
export function splitMods(params: Params, text: string) {
  const name = (m: string) => params.find(([n]) => new RegExp(`^${n}\\s*[=(]`).test(m))?.[0];
  const vals: Record<string, string> = {}, rest: string[] = [];
  for (const m of modifiers(text)) {
    const n = name(m), eq = topEq(m);
    if (!n || eq < 0) rest.push(m);
    else {
      vals[n] = m.slice(eq + 1).trim();
      if (m.slice(0, eq).trim() !== n) rest.push(m.slice(0, eq).trim());
    }
  }
  return { vals, rest: rest.join(", ") };
}
/** …and back to the modifiers' text (a parameter left empty: its default; one with modifiers of its
 *  own, `p(start = 2)`, given its value there: one modification of it, not two). */
export const joinMods = (params: Params, vals: Record<string, string>, rest: string) => {
  const others = modifiers(rest);
  const set = params.flatMap(([n]) => {
    const v = vals[n]?.trim(), k = others.findIndex((m) => new RegExp(`^${n}\\s*\\(`).test(m) && topEq(m) < 0);
    return v ? [`${k >= 0 ? others.splice(k, 1)[0] : n} = ${v}`] : [];
  });
  return [...set, ...others].join(", ");
};
/** The class a Modelica text is, by its full name (`within` its package): where the names it uses
 *  are looked up first (a library class's copy says `Interfaces.FluidPort`). */
export function moScopeOf(text: string) {
  const t = text.replace(/^\uFEFF/, "").replace(/\/\/[^\n]*|\/\*[\s\S]*?\*\//g, "");
  const within = /^\s*within\s+([\w.]+)\s*;/.exec(t)?.[1], name = /\b(?:model|block|connector|record|class|package|function|type)\s+([A-Za-z_]\w*)/.exec(t)?.[1];
  return [within, name].filter(Boolean).join(".");
}
/** A diagram's scope (`moScopeOf` its text outside its components and connections). */
export const moScope = (items: Item[]) => moScopeOf(items.flatMap((it) => (it.t === "raw" ? [it.line] : [])).join(""));
/** Modelica's own words: no names. */
export const MO_KEYWORDS = new Set("algorithm and annotation block break class connect connector constant constrainedby der discrete each else elseif elsewhen encapsulated end enumeration equation expandable extends external false final flow for function if import impure in initial inner input loop model not operator or outer output package parameter partial protected public pure record redeclare replaceable return stream then time true type when while within Real Integer Boolean String".split(" "));
/** Component `it` of a diagram named `name`, its class's parameters `vals` (empty: the default)
 *  and its other modifiers `rest`: the diagram's items so (the connections and the text that name
 *  it renamed with it; nothing changed: `items` themselves), or why not. The one way the inspector
 *  and the component dialog edit a component. */
export function editMo(items: Item[], it: Extract<Item, { t: "sym" }>, name: string, params: Params, vals: Record<string, string>, rest: string): Item[] | string {
  const n = name.trim(), bad = badName(items, it, n);
  if (bad) return bad;
  if (!balanced(rest) || Object.values(vals).some((v) => !balanced(v))) return "unbalanced brackets or quotes";
  const all = joinMods(params, vals, rest), was = splitMods(params, it.attrs.Modifiers ?? "");
  if (n === (it.attrs.InstName ?? "") && all === joinMods(params, was.vals, was.rest)) return items; // (not its modifiers in another order)
  const { Modifiers: _, ...attrs } = it.attrs;
  const next = { ...it, attrs: { ...attrs, InstName: n, ...(all && { Modifiers: all }) } };
  return renameRefs(items.map((x) => (x === it ? next : x)), it.attrs.InstName ?? "", n);
}
/** Why component `self` cannot be named `name` (none: it can): a word of Modelica's, another
 *  component's name, or one the model's text has (a parameter, an unplaced component …). */
export const badName = (items: Item[], self: Item, name: string) =>
  !/^[A-Za-z_]\w*$/.test(name) ? "a name of letters, digits and _" : MO_KEYWORDS.has(name) ? `${name} is a word of Modelica's own`
  : items.some((x) => x !== self && x.t === "sym" && x.attrs.InstName === name) ? "another component has this name"
  : self.t === "sym" && self.attrs.InstName !== name && hasName(items, name) ? "the model's text has this name already" : undefined;
/** Whether the model's text (its raw items, not their strings and comments) has `name` as a name
 *  of its own (not the end of another, `x.name`). */
export const hasName = (items: Item[], name: string) =>
  new RegExp(`(^|[^\\w.])${name}(?!\\w)`).test(items.flatMap((it) => (it.t === "raw" ? [it.line] : [])).join("\n").replace(/"(?:[^"\\]|\\.)*"|\/\/[^\n]*|\/\*[\s\S]*?\*\//g, " "));
/** A coupling signal by its connector's class (RealInput, BooleanOutput, IntegerOutput …): in or
 *  out, binary, integer or else analog; none: no signal. (The core's rule, `signals` in modelica.rs.) */
export const signalOf = (sym: string) => {
  const last = sym.split(".").pop() ?? sym;
  // (Real…, Boolean…, Integer… only: a model named GPIOInput is no signal, fabelica#25; ponytail: a
  // typed connector of another name neither, see signal_class in prepare.rs)
  return /^(Real|Boolean|Integer)\w*(Input|Output)$/.test(last) ? { input: last.endsWith("Input"), boolean: last.startsWith("Boolean"), integer: last.startsWith("Integer") } : null;
};
/** A signal's kind as the Signals tab and the OPC UA dialog name it. */
export const signalKind = (g: { boolean: boolean; integer?: boolean }) => (g.boolean ? "Bool" : g.integer ? "Integer" : "Real");

/** The diagram's connections routed around its parts (`which` of them; the others stay as they are,
 *  in the way as lines): each right-angled from connector to connector, leaving each straight out of
 *  its part, along the lines where it costs least: a part's area (and a clearance around it) is no
 *  way; a bend costs; a line of another connection already there along the same way costs much (two
 *  are not drawn on top of each other), crossing one a little; connections that share a connector
 *  share their way freely. Fluid lines first, then the signals, the shorter first. One that finds no
 *  way is right-angled as squareLine makes it. */
export function autoRoute(items: Item[], lib: Lib, which: (c: Extract<Item, { t: "conn" }>) => boolean = () => true): Item[] {
  const CLEAR = 8, STEP = 32, BEND = 48, ALONG = 600, ACROSS = 40;
  const at = connPins(items, lib);
  const boxes = new Map<string, Box>();
  for (const it of items) {
    const def = it.t === "sym" ? defOf(lib, it) : undefined;
    if (it.t === "sym" && def) {
      const b = symBox(it, def);
      boxes.set(it.attrs.InstName ?? "", [b[0] - CLEAR, b[1] - CLEAR, b[2] + CLEAR, b[3] + CLEAR]);
    }
  }
  // (a connector's way out: straight from its part's side, to the clearance's edge)
  const out = (ref: string): { p: Pt; e: Pt; d: number } | null => {
    const c = at(ref), b = boxes.get(ref.split(".")[0]);
    if (!c || !b) return null;
    const [x, y] = c.p, mx = (b[0] + b[2]) / 2, my = (b[1] + b[3]) / 2;
    // (d: 0 +x, 1 -x, 2 +y, 3 -y)
    const d = c.side === "h" ? (x < mx ? 1 : 0) : y < my ? 3 : 2;
    return { p: c.p, d, e: d === 0 ? [b[2], y] : d === 1 ? [b[0], y] : d === 2 ? [x, b[3]] : [x, b[1]] };
  };
  const conns = items.flatMap((it, k) => (it.t === "conn" && which(it) ? [{ it, k, a: out(it.a), b: out(it.b), dom: connShape(it, at).domain }] : []));
  if (!conns.length) return items;
  // the lines a route may run along: the parts' clearances' edges, the connectors' lines, and every STEP
  const all = [...boxes.values()];
  const ends = conns.flatMap((c) => [c.a, c.b].flatMap((o) => (o ? [o.p, o.e] : [])));
  const x0 = Math.min(...all.map((b) => b[0]), ...ends.map((p) => p[0])) - 4 * STEP, x1 = Math.max(...all.map((b) => b[2]), ...ends.map((p) => p[0])) + 4 * STEP;
  const y0 = Math.min(...all.map((b) => b[1]), ...ends.map((p) => p[1])) - 4 * STEP, y1 = Math.max(...all.map((b) => b[3]), ...ends.map((p) => p[1])) + 4 * STEP;
  const lines = (lo: number, hi: number, own: number[]) => {
    const s = new Set(own.map((v) => Math.round(v)));
    for (let v = Math.ceil(lo / STEP) * STEP; v <= hi; v += STEP) s.add(v);
    return [...s].filter((v) => v >= lo && v <= hi).sort((a, b) => a - b);
  };
  const xs = lines(x0, x1, [x0, x1, ...all.flatMap((b) => [b[0], b[2]]), ...ends.map((p) => p[0])]);
  const ys = lines(y0, y1, [y0, y1, ...all.flatMap((b) => [b[1], b[3]]), ...ends.map((p) => p[1])]);
  const nx = xs.length, ny = ys.length, N = nx * ny;
  const ix = new Map(xs.map((v, i) => [v, i])), iy = new Map(ys.map((v, j) => [v, j]));
  // (a node inside a part's clearance: no way through it; nor along an edge whose middle is inside one)
  const inNode = new Uint8Array(N), hOff = new Uint8Array(N), vOff = new Uint8Array(N);
  const first = (vs: number[], v: number) => { let lo = 0, hi = vs.length; while (lo < hi) { const m = (lo + hi) >> 1; if (vs[m] < v) lo = m + 1; else hi = m; } return lo; };
  for (const b of all) {
    const i0 = first(xs, b[0]), i1 = first(xs, b[2] + 1) - 1, j0 = first(ys, b[1]), j1 = first(ys, b[3] + 1) - 1;
    for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) {
      const n = i + j * nx, inX = xs[i] > b[0] && xs[i] < b[2], inY = ys[j] > b[1] && ys[j] < b[3];
      if (inX && inY) inNode[n] = 1;
      if (i < i1 && inY) hOff[n] = 1; // (from i to i + 1: its middle inside)
      if (j < j1 && inX) vOff[n] = 1;
    }
  }
  // (which connection's way each edge is: its net + 1; 0 none)
  const hUse = new Int32Array(N), vUse = new Int32Array(N);
  const root = new Map<string, string>(), find = (r: string): string => { const p = root.get(r) ?? r; if (p === r) return r; const q = find(p); root.set(r, q); return q; };
  for (const { it } of conns) root.set(find(it.a), find(it.b));
  const nets = new Map<string, number>(), netOf = (r: string) => { const k = find(r); if (!nets.has(k)) nets.set(k, nets.size + 1); return nets.get(k)!; };
  const rank = (d: string) => (d === "fluid" ? 0 : d === "real" ? 1 : 2);
  const len = (c: (typeof conns)[number]) => (c.a && c.b ? Math.abs(c.a.p[0] - c.b.p[0]) + Math.abs(c.a.p[1] - c.b.p[1]) : 0);
  conns.sort((p, q) => rank(p.dom) - rank(q.dom) || len(p) - len(q));
  const DX = [1, -1, 0, 0], DY = [0, 0, 1, -1], BACK = [1, 0, 3, 2];
  const cost = new Float64Array(N * 4), from = new Int32Array(N * 4), heap: number[] = [], prio: number[] = [];
  const push = (s: number, f: number) => {
    heap.push(s), prio.push(f);
    for (let k = heap.length - 1; k > 0;) { const p = (k - 1) >> 1; if (prio[p] <= prio[k]) break; [heap[p], heap[k]] = [heap[k], heap[p]]; [prio[p], prio[k]] = [prio[k], prio[p]]; k = p; }
  };
  const pop = () => {
    const s = heap[0], last = heap.pop()!, lp = prio.pop()!;
    if (heap.length) {
      heap[0] = last, prio[0] = lp;
      for (let k = 0; ;) { const l = 2 * k + 1, r = l + 1; let m = k; if (l < heap.length && prio[l] < prio[m]) m = l; if (r < heap.length && prio[r] < prio[m]) m = r; if (m === k) break; [heap[m], heap[k]] = [heap[k], heap[m]]; [prio[m], prio[k]] = [prio[k], prio[m]]; k = m; }
    }
    return s;
  };
  const routed = new Map<number, number[]>();
  for (const c of conns) {
    if (!c.a || !c.b) continue;
    const net = netOf(c.it.a), sa = ix.get(Math.round(c.a.e[0]))! + iy.get(Math.round(c.a.e[1]))! * nx, sb = ix.get(Math.round(c.b.e[0]))! + iy.get(Math.round(c.b.e[1]))! * nx;
    const arrive = BACK[c.b.d], [gx, gy] = [xs[sb % nx], ys[Math.floor(sb / nx)]];
    if (sa === sb) continue; // (exits on one spot: as squareLine makes it)
    cost.fill(Infinity), from.fill(-1), (heap.length = 0), (prio.length = 0);
    const h = (n: number) => Math.abs(xs[n % nx] - gx) + Math.abs(ys[Math.floor(n / nx)] - gy);
    cost[sa * 4 + c.a.d] = 0, push(sa * 4 + c.a.d, h(sa));
    let goal = -1;
    while (heap.length) {
      const s = pop(), n = s >> 2, d = s & 3, g = cost[s];
      if (g > cost[s]) continue;
      if (n === sb) {
        goal = s;
        break;
      }
      const i = n % nx, j = Math.floor(n / nx);
      for (let e = 0; e < 4; e++) {
        if (e === BACK[d]) continue;
        const ni = i + DX[e], nj = j + DY[e];
        if (ni < 0 || nj < 0 || ni >= nx || nj >= ny) continue;
        const m = ni + nj * nx;
        if (inNode[m] && m !== sb) continue;
        const edge = e === 0 ? n : e === 1 ? m : e === 2 ? n : m; // (an edge is kept at its lower end)
        if (e < 2 ? hOff[edge] : vOff[edge]) continue;
        const use = e < 2 ? hUse[edge] : vUse[edge];
        let step = Math.abs(xs[ni] - xs[i]) + Math.abs(ys[nj] - ys[j]) + (e === d ? 0 : BEND) + (use && use !== net ? ALONG : 0);
        // (across another's line at the node it comes to)
        const across = e < 2 ? (nj > 0 && vUse[m - nx] && vUse[m - nx] !== net) || (vUse[m] && vUse[m] !== net) : (ni > 0 && hUse[m - 1] && hUse[m - 1] !== net) || (hUse[m] && hUse[m] !== net);
        if (across) step += ACROSS;
        if (m === sb && e !== arrive) step += BEND; // (arriving the way into the part, or one bend more)
        const t = m * 4 + e;
        if (g + step < cost[t]) cost[t] = g + step, from[t] = s, push(t, g + step + h(m));
      }
    }
    if (goal < 0) continue;
    const path: number[] = [];
    for (let s = goal; s >= 0; s = from[s]) path.push(s >> 2);
    path.reverse();
    for (let k = 1; k < path.length; k++) {
      const p = path[k - 1], q = path[k], lo = Math.min(p, q);
      if (Math.abs(q - p) === 1) hUse[lo] = net;
      else vUse[lo] = net;
    }
    routed.set(c.k, [...c.a.p, ...path.flatMap((n) => [xs[n % nx], ys[Math.floor(n / nx)]]), ...c.b.p]);
  }
  return items.map((it, k) => {
    if (it.t !== "conn" || !which(it)) return it;
    const p = routed.get(k);
    const a = at(it.a), b = at(it.b);
    if (p) return { ...it, p: tidyLine(pairs(p)).flat() };
    return a && b ? { ...it, p: squareLine(a, b).flat() } : it;
  });
}

/** A connector's way out of its part (box `b`): 0 along +x, 1 along -x, 2 along +y, 3 along -y. */
const wayOut = (c: { p: Pt; side: string }, b: Box) => (c.side === "h" ? (c.p[0] < (b[0] + b[2]) / 2 ? 1 : 0) : c.p[1] < (b[1] + b[3]) / 2 ? 3 : 2);
const WAY: Pt[] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/** Parts of no placement (`attrs.Unplaced`: a class a tool wrote with no diagram, its parts drawn as it is
 *  inherited) spread out by their connections, force-directed (Fruchterman and Reingold): each pair pushed
 *  apart, each connection pulling its two parts together (an array's element counted as the array, `n[2]`
 *  as `n`), from where they are, on the grid; the other parts as they are. */
export function spread(items: Item[]): Item[] {
  const free = items.flatMap((it, k) => (it.t === "sym" && it.attrs.Unplaced ? [k] : []));
  if (free.length < 2) return items;
  const of = new Map(free.map((k, i) => [(items[k] as Sym).attrs.InstName ?? "", i]));
  const part = (end: string) => of.get(end.split(".")[0].replace(/\[.*$/, ""));
  const edges = items.flatMap((it) => (it.t === "conn" ? ((a, b) => (a !== undefined && b !== undefined && a !== b ? [[a, b]] : []))(part(it.a), part(it.b)) : []));
  // (each a little off where it is, the same each time: parts in a row would stay in it)
  const K = 200, N = 300, pos = free.map((k, i) => [(items[k] as Sym).x + ((i * 37) % 23) - 11, (items[k] as Sym).y + ((i * 53) % 29) - 14]);
  for (let step = 0; step < N; step++) {
    const d = pos.map(() => [0, 0]), most = K * (1 - step / N);
    for (let i = 0; i < pos.length; i++)
      for (let j = i + 1; j < pos.length; j++) {
        // (two on one spot: apart along x, the one after the other)
        const dy = pos[i][1] - pos[j][1], dx = pos[i][0] - pos[j][0] || (dy ? 0 : i - j), f = (K * K) / Math.max(dx * dx + dy * dy, 1);
        d[i][0] += dx * f, d[i][1] += dy * f, d[j][0] -= dx * f, d[j][1] -= dy * f;
      }
    for (const [i, j] of edges) {
      const dx = pos[i][0] - pos[j][0], dy = pos[i][1] - pos[j][1], f = Math.hypot(dx, dy) / K;
      d[i][0] -= dx * f, d[i][1] -= dy * f, d[j][0] += dx * f, d[j][1] += dy * f;
    }
    // (each moved at most as far as it may still go: less and less, so that it settles)
    pos.forEach((p, i) => ((m) => ((p[0] += (d[i][0] * Math.min(m, most)) / m), (p[1] += (d[i][1] * Math.min(m, most)) / m)))(Math.hypot(d[i][0], d[i][1]) || 1));
  }
  const out = items.slice();
  free.forEach((k, i) => (out[k] = { ...(out[k] as Sym), x: Math.round(pos[i][0] / GRID) * GRID, y: Math.round(pos[i][1] / GRID) * GRID }));
  return out;
}

/** The diagram's parts tidied where they are (its arrangement kept): parts that touch or overlap moved
 *  apart, room for lines between them; each turned the way (as it is, or mirrored) its connectors face
 *  what they are connected with; each moved so that its lines run straight: a fluid part to the
 *  fluid parts, a signal's block to what it is connected with (the process does not move for a
 *  signal), never onto another part. Its connections are to be routed anew (autoRoute). */
export function autoPlace(items: Item[], lib: Lib): Item[] {
  const GAP = 48;
  const cur = items.slice();
  const idx = cur.flatMap((it, k) => (it.t === "sym" && defOf(lib, it) ? [k] : []));
  const sym = (k: number) => cur[k] as Sym, box = (it: Sym) => symBox(it, defOf(lib, it));
  const fluid = (k: number) => defOf(lib, sym(k))!.pins.some((p) => p.domain === "fluid");
  const byInst = new Map(idx.map((k) => [sym(k).attrs.InstName ?? "", k]));
  const conns = items.filter((it): it is Extract<Item, { t: "conn" }> => it.t === "conn");
  const partOf = (ref: string) => byInst.get(ref.split(".")[0]) ?? -1;
  const mine = new Map(idx.map((k) => [k, conns.filter((c) => partOf(c.a) === k || partOf(c.b) === k)]));
  const clear = (k: number, it: Sym) => {
    const b = box(it);
    return idx.every((j) => j === k || ((c) => !(c[0] < b[2] + GAP && b[0] < c[2] + GAP && c[1] < b[3] + GAP && b[1] < c[3] + GAP))(box(sym(j))));
  };
  const moved = (it: Sym, dx: number, dy: number): Sym => ({ ...it, x: it.x + dx, y: it.y + dy });
  // apart: of two too near, the later moved off the earlier, the shorter way
  const spread = () => {
    for (let pass = 0; pass < 40; pass++) {
      let any = false;
      for (const a of idx) for (const b of idx) {
        if (a >= b) continue;
        const p = box(sym(a)), q = box(sym(b));
        const ox = Math.min(p[2], q[2]) - Math.max(p[0], q[0]) + GAP, oy = Math.min(p[3], q[3]) - Math.max(p[1], q[1]) + GAP;
        if (ox <= 0 || oy <= 0) continue;
        any = true;
        const sx = (q[0] + q[2]) >= (p[0] + p[2]) ? 1 : -1, sy = (q[1] + q[3]) >= (p[1] + p[3]) ? 1 : -1;
        cur[b] = ox <= oy ? moved(sym(b), sx * Math.ceil(ox / GRID) * GRID, 0) : moved(sym(b), 0, sy * Math.ceil(oy / GRID) * GRID);
      }
      if (!any) break;
    }
  };
  // how well part k, as `it`, faces what it is connected with: its connectors' ways out toward their partners
  const facing = (k: number, it: Sym) => {
    const was = cur[k];
    cur[k] = it;
    const at = connPins(cur, lib), b = box(it);
    let s = 0;
    for (const c of mine.get(k)!) {
      const [m, o] = partOf(c.a) === k ? [c.a, c.b] : [c.b, c.a];
      const p = at(m), q = at(o);
      if (!p || !q) continue;
      const [ux, uy] = WAY[wayOut(p, b)], vx = q.p[0] - p.p[0], vy = q.p[1] - p.p[1];
      s += ((ux * vx + uy * vy) / (Math.hypot(vx, vy) || 1)) * (fluid(partOf(o)) && fluid(k) ? 2 : 1);
    }
    cur[k] = was;
    return s;
  };
  // straight: each moved by what its lines want (a level line level, an upright one upright), the
  // weighted median of it, as far as it stays clear of the others; a signal's block follows the process
  const straighten = () => {
    for (let pass = 0; pass < 30; pass++) {
      let any = false;
      for (const k of [...idx.filter(fluid), ...idx.filter((k) => !fluid(k))]) {
        const at = connPins(cur, lib), b = box(sym(k)), dxs: [number, number][] = [], dys: [number, number][] = [];
        for (const c of mine.get(k)!) {
          const [m, o] = partOf(c.a) === k ? [c.a, c.b] : [c.b, c.a];
          const p = at(m), q = at(o), j = partOf(o);
          if (!p || !q || j < 0 || (fluid(k) && !fluid(j))) continue; // (the process does not move for a signal)
          const w = fluid(k) && fluid(j) ? 2 : 1, d = wayOut(p, b), vx = q.p[0] - p.p[0], vy = q.p[1] - p.p[1];
          if (p.side === "h" && q.side === "h" && Math.abs(vx) > Math.abs(vy) && Math.sign(vx) === WAY[d][0]) dys.push([vy, w]);
          if (p.side === "v" && q.side === "v" && Math.abs(vy) > Math.abs(vx) && Math.sign(vy) === WAY[d][1]) dxs.push([vx, w]);
        }
        const median = (vs: [number, number][]) => {
          if (!vs.length) return 0;
          vs.sort((p, q) => p[0] - q[0]);
          let half = vs.reduce((s, v) => s + v[1], 0) / 2;
          for (const [v, w] of vs) if ((half -= w) <= 0) return v;
          return vs[vs.length - 1][0];
        };
        const dx = Math.round(median(dxs)), dy = Math.round(median(dys));
        if (!dx && !dy) continue;
        // (the whole way, else half of it, else none)
        for (const f of [1, 0.5]) {
          const next = moved(sym(k), Math.round(dx * f), Math.round(dy * f));
          if (clear(k, next)) { cur[k] = next; any = true; break; }
        }
      }
      if (!any) break;
    }
  };
  spread();
  for (let pass = 0; pass < 2; pass++) for (const k of idx) {
    if (!mine.get(k)!.length) continue;
    const flip = { ...sym(k), rot: mirror(sym(k).rot) };
    if (facing(k, flip) > facing(k, sym(k)) + 0.5) cur[k] = flip;
  }
  spread();
  straighten();
  spread();
  return cur;
}
