// A class's OpenSCAD file made a part of the 3D view: what the file is given (the class's parameters
// as OpenSCAD has them), its look made by fabelica's core (fabelica#35: OpenSCAD's language read
// there, its shapes drawn as OpenSCAD draws them) or by OpenSCAD itself in a worker of its own (its
// mesh read, OFF, in its colors), each made once.
import { invoke } from "@tauri-apps/api/core";
import { ShapeUtils, Vector2 } from "three";
import { blankComments, type MoVal } from "./moexpr.ts";

/** The file's own variables: an assignment at a line's start (indented too) or after another's `;`
 *  or a block's `}` on its line (`L = 1000; B = 300;`), each with what its value is: "bool", "array" or "". (Read with its
 *  comments and strings blanked, written as Modelica writes them: one in a comment none, one after
 *  a block comment on its line its own.) */
export const scadOwn = (scad: string) => {
  // (at its top level: not a module's own, nor a call's argument on a line of its own, `cylinder(\n  h = 2)`)
  let depth = 0;
  const top = blankComments(scad, true).replace(/[^\n]/g, (c) => {
    if ("([{".includes(c)) return depth++, c;
    if (")]}".includes(c)) return (depth = Math.max(depth - 1, 0)), c;
    return depth ? " " : c;
  });
  // (each with what its own value is: a Boolean, an array, else "")
  // (after a block's `}` on its line too: `module m() { … } L = 3;`)
  return new Map([...top.matchAll(/(?:^[ \t]*|[;}][ \t]*)([A-Za-z_]\w*)\s*=(?!=)\s*(?:(true|false)\b|(\[))?/gm)].map((m) => [m[1], m[2] ? "bool" : m[3] ? "array" : ""] as const));
};

/** `-D` assignments: the file's own variables (`scadOwn`) that the class has as parameters, their
 *  values as OpenSCAD takes them: a length in mm, an angle in degrees; a string as a string, an
 *  array as one; a Boolean (a number here, 1 or 0) as true or false where the file's own value is one. */
export function scadDefines(scad: string, get: (name: string) => MoVal | undefined, units: [string, string][]): string[] {
  const unit = new Map(units), own = scadOwn(scad);
  // (to mm and degrees; mm, deg and a unit of no length or angle as they are)
  const scale = new Map([["m", 1000], ["dm", 100], ["cm", 10], ["um", 1e-3], ["km", 1e6], ["rad", 180 / Math.PI]]);
  const as = (v: MoVal, k: number): string | undefined => {
    // (12 digits: 30° is 30, not 29.999999999999996, for a file's `angle == 30` or `floor(L / pitch)`)
    if (typeof v === "number") return Number.isFinite(v) ? String(+(v * k).toPrecision(12)) : undefined;
    if (typeof v === "string") return JSON.stringify(v);
    const a = v.map((x) => as(x, k));
    return a.every((x) => x !== undefined) ? `[${a.join(",")}]` : undefined;
  };
  return [...own].flatMap(([n, kind]) => {
    const bool = kind === "bool";
    const got = get(n);
    // (a Boolean not worked out, NaN: left to the file's own, as a number is)
    // (an array for a value of the file's that is none, an array's parts given a value each,
    // `bottle[3](D = {…})`: the file's own, said, not the array as that one value)
    if (Array.isArray(got) && kind !== "array") return [];
    const s = got === undefined ? undefined : bool && typeof got === "number" ? (Number.isFinite(got) ? String(!!got) : undefined) : as(got, scale.get(unit.get(n) ?? "") ?? 1);
    return s === undefined ? [] : [`${n}=${s}`];
  });
}

/** A face's triangles, as indices of its corners `p`: a triangle itself; one of more corners (a
 *  primitive's sides, a lone polyhedron()'s faces, convex or not) ear-clipped in its plane, each
 *  turned as the face is. */
function triangles(p: number[][]): number[][] {
  if (p.length === 3) return [[0, 1, 2]];
  // (its normal by Newell's sum; flattened along the axis it points most along, the other two in turn)
  const nrm = [0, 1, 2].map((a) => p.reduce((s, q, k) => { const r = p[(k + 1) % p.length], b = (a + 1) % 3, c = (a + 2) % 3; return s + (q[b] - r[b]) * (q[c] + r[c]); }, 0));
  const a = [0, 1, 2].reduce((m, x) => (Math.abs(nrm[x]) > Math.abs(nrm[m]) ? x : m), 0), b = (a + 1) % 3, c = (a + 2) % 3;
  const flat = p.map((q) => new Vector2(q[b], q[c]));
  return ShapeUtils.triangulateShape(flat, []).map(([i, j, k]) => {
    const turn = (flat[j].x - flat[i].x) * (flat[k].y - flat[i].y) - (flat[j].y - flat[i].y) * (flat[k].x - flat[i].x);
    return turn * nrm[a] < 0 ? [i, k, j] : [i, j, k];
  });
}

// (OpenSCAD's own colors for a face given none, once there is a union or difference: its preview's
// yellow, a cut's green. ponytail: a face colored exactly so by color() is grey too)
const UNCOLORED = new Set(["249,215,44", "157,203,81"]);
/** An OFF mesh as triangles: their corners' positions and, where its faces have colors (OpenSCAD's:
 *  0..255 after a face's corners), their colors 0..1 (a face without, or of OpenSCAD's own: grey). */
export function parseOff(text: string): { pos: Float32Array; col: Float32Array | null } {
  const lines = text.split("\n").map((l) => l.trim()).filter((l) => l && !l.startsWith("#"));
  // (its counts on a line of their own or after OFF, as other writers put them)
  const head = /^C?OFF(?:\s+(.+))?$/.exec(lines[0] ?? ""), at0 = head?.[1] ? 1 : 2;
  if (!head || (!head[1] && lines.length < 2)) throw new Error("not an OFF mesh");
  const [nv, nf] = (head[1] ?? lines[1]).split(/\s+/).map(Number);
  const v = lines.slice(at0, at0 + nv).map((l) => l.split(/\s+/).slice(0, 3).map(Number));
  const pos: number[] = [], col: number[] = [];
  let colored = false;
  for (const l of lines.slice(at0 + nv, at0 + nv + nf)) {
    const f = l.split(/\s+/).map(Number), n = f[0], at = f.slice(1, 1 + n), c = f.slice(1 + n, 4 + n);
    const own = c.length === 3 && !UNCOLORED.has(c.join(","));
    colored ||= own;
    const rgb = own ? c.map((x) => x / 255) : [0.7, 0.7, 0.7];
    for (const t of triangles(at.map((i) => v[i]))) for (const k of t) pos.push(...v[at[k]]), col.push(...rgb);
  }
  return { pos: new Float32Array(pos), col: colored ? new Float32Array(col) : null };
}

// (`warn`: what OpenSCAD warned of making it, a `use <x.scad>` it could not open, a value not a number)
type Off = { off?: string; error?: string; warn?: string };
/** A part's look: its triangles' corners (mm, nine numbers each), their colours (sRGB, 0 to 1; null:
 *  none of its own), its mass properties where asked (massOf's: of its shapes, a union's overlaps
 *  counted once). Shared: copied before it is changed. */
export type Look = { pos: Float32Array; col: Float32Array | null; alpha?: Float32Array; mass?: { volume: number; cm: number[]; J: number[][] } };
type Made = { look?: Look; error?: string; warn?: string };
let worker: Worker | undefined, next = 0, watchdog: ReturnType<typeof setTimeout> | undefined;
const waiting = new Map<number, { key: string; scad: string; defines: string[]; done: (r: Off) => void }>();
// ponytail: every file and assignment made is kept until the window closes; an LRU when edits pile up
const made = new Map<string, Promise<Off>>(), looks = new Map<string, Promise<Made>>();
// ponytail: a fixed minute without an answer; a setting if a part takes OpenSCAD longer than that
const PATIENCE = 60_000;

/** A worker of its own (none there, or the last one gone). */
function start(): Worker {
  const w = new Worker(new URL("./scad.worker.ts", import.meta.url), { type: "module" });
  w.onmessage = (e: MessageEvent<{ id: number } & Off>) => {
    const a = waiting.get(e.data.id);
    waiting.delete(e.data.id);
    if (a && e.data.error) made.delete(a.key);
    // (an answer: the next part has its own minute)
    clearTimeout(watchdog);
    watchdog = waiting.size ? setTimeout(stuck, PATIENCE) : undefined;
    a?.done(e.data);
  };
  // (the worker itself failed, its module not loaded say)
  w.onerror = (e) => fail(`OpenSCAD's worker: ${e.message || "it failed"}`);
  return (worker = w);
}

/** The worker itself failed: what waits for it is told so, a part asked for next starts one anew. */
function fail(why: string) {
  worker?.terminate();
  worker = undefined;
  clearTimeout(watchdog);
  watchdog = undefined;
  for (const w of waiting.values()) (made.delete(w.key), w.done({ error: why }));
  waiting.clear();
}

/** A file that runs on and on: that part (the oldest asked, the one the worker is on) is told so;
 *  the worker goes, the parts behind it are asked of a new one, not failed with it. */
function stuck() {
  const first = waiting.entries().next().value;
  worker?.terminate();
  worker = undefined;
  watchdog = undefined;
  if (!first) return;
  const [id, w] = first;
  waiting.delete(id);
  made.delete(w.key);
  w.done({ error: `OpenSCAD: no answer in ${PATIENCE / 1000} s (a file that runs on and on?)` });
  if (!waiting.size) return;
  for (const [id, w] of waiting) if (!post(id, w)) return;
  watchdog = setTimeout(stuck, PATIENCE);
}

/** A part asked of the worker (one started if none there); false where none can be had (a webview
 *  that will not start one): what waits is told so, not thrown at the 3D view or a timer. */
function post(id: number, w: { scad: string; defines: string[] }) {
  try {
    (worker ?? start()).postMessage({ id, scad: w.scad, defines: w.defines });
    return true;
  } catch (x) {
    fail(`OpenSCAD's worker: ${x instanceof Error ? x.message : String(x)}`);
    return false;
  }
}

/** A part's mesh (OFF) or what OpenSCAD said: each file with its assignments made once, one at a
 *  time (one that failed: asked again next time). */
function scadOff(scad: string, defines: string[]): Promise<Off> {
  const key = JSON.stringify([scad, defines]);
  let p = made.get(key);
  if (!p) {
    const id = ++next;
    p = new Promise((done) => waiting.set(id, { key, scad, defines, done }));
    if (!post(id, { scad, defines })) return p;
    watchdog ??= setTimeout(stuck, PATIENCE);
    made.set(key, p);
  }
  return p;
}

/** The core's look (`mo_scad_look`'s bytes): u32 triangles, u8 flags (1 colours, 2 mass, 4 alphas),
 *  three bytes; f32 x 9 each triangle's corners; f32 x 9 their colours (-1: none of its own); f32 each
 *  triangle's alpha; f64 x 13 volume, centre, inertia; what it echoed and warned of (its echoes not
 *  said, as OpenSCAD's are not). */
export function lookOf(buf: ArrayBuffer): Made {
  const d = new DataView(buf), n = d.getUint32(0, true), flags = d.getUint8(4);
  let at = 8;
  const pos = new Float32Array(buf.slice(at, (at += 36 * n)));
  const col = flags & 1 ? new Float32Array(buf.slice(at, (at += 36 * n))).map((x) => (x < 0 ? 0.7 : x)) : null;
  const alpha = flags & 4 ? new Float32Array(buf.slice(at, (at += 4 * n))) : undefined;
  let mass: Look["mass"];
  if (flags & 2) {
    const x = Array.from({ length: 13 }, (_, i) => d.getFloat64(at + 8 * i, true));
    at += 104;
    mass = { volume: x[0], cm: x.slice(1, 4), J: [x.slice(4, 7), x.slice(7, 10), x.slice(10, 13)] };
  }
  const warn = new TextDecoder().decode(buf.slice(at)).split("\n").filter((l) => l && !l.includes("ECHO: ")).join("\n");
  return { look: { pos, col, ...(alpha && { alpha }), ...(mass && { mass }) }, ...(warn && { warn }) };
}

/** A part's look, each file with its assignments, its path (where what it includes is) and what it
 *  is asked made once: by fabelica's core, else (a file it cannot make yet: `text()`, an import of
 *  an SVG) by OpenSCAD itself; `exact`, a part seen through (its opacity), by OpenSCAD itself: the
 *  core's union of shapes that overlap keeps their faces inside, where they would show. */
export function scadPart(scad: string, defines: string[], opts: { path?: string; mass?: boolean; exact?: boolean } = {}): Promise<Made> {
  const key = JSON.stringify([scad, defines, opts.path ?? "", !!opts.mass, !!opts.exact]);
  let p = looks.get(key);
  if (!p) {
    // (a mesh it cannot read, parseOff's throw, said as the part's error too)
    const wasm = (): Promise<Made> => scadOff(scad, defines).then((r) => (r.off ? { look: parseOff(r.off), ...(r.warn && { warn: r.warn }) } : { error: r.error ?? "not made" })).catch((x) => ({ error: x instanceof Error ? x.message : String(x) }));
    // (an STL or STEP file's look, `shape3d(file = "x.stl")`: the core's always, OpenSCAD has no text
    // of it; one the core cannot read said, not OpenSCAD's empty mesh of no text drawn for it)
    const stl = /\.(stl|step|stp)$/i.test(opts.path ?? "");
    // (a mass asked of shapes the core has none of (a polyhedron, an import): OpenSCAD's mesh, a union
    // in it once, not the core's look, whose overlapping shapes keep their faces; the core's where it cannot,
    // and where the file includes, uses or imports others, which OpenSCAD's worker is not given: not a
    // look without them (a part seen through too: the core's, its files there)
    const others = /^\s*(include|use)\s*<|\bimport\s*\(/m.test(scad);
    // (bytes it cannot read, lookOf's throw: the part's error, not a rejection kept for the window's life)
    const core = (b: ArrayBuffer): Made => {
      try {
        return lookOf(b);
      } catch (x) {
        return { error: x instanceof Error ? x.message : String(x) };
      }
    };
    p = opts.exact && !stl && !others ? wasm() : invoke<ArrayBuffer>("mo_scad_look", { scad, path: opts.path || null, defines, mass: !!opts.mass }).then(core, (e) => (stl ? { error: String(e) } : wasm().then((r) => (r.look ? r : { error: String(e) })))).then((r) => (opts.mass && !stl && !others && r.look && !r.look.mass ? wasm().then((w) => (w.look ? w : r)) : r));
    looks.set(key, p);
    void p.then((r) => r.error && looks.delete(key));
  }
  return p;
}
