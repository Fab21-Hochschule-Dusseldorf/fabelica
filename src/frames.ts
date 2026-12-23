// The bodies of a MultiBody run and where they are, and how a part's look is as the run goes: what
// the 3D view (View3D.tsx) draws.
import { blankComments, evalMo, type MoVal, type parseMo } from "./moexpr.ts";
import { modifiers } from "./geom.ts";

/** What a part's look does as the run goes: its scale along its frame's axes, its opacity, whether
 *  it is drawn (expressions of its class's parameters and variables; empty: as made). */
export type Dyn = { scale: string; opacity: string; visible: string; color: string; colorRange: string };

/** A number's colour on the 3D view's scale, `t` 0 to 1 (outside: its end): blue, through a light grey,
 *  to red (a diverging scale, its middle neutral), sRGB 0 to 255. */
export function scaleColor(t: number): number[] {
  const stops = [[59, 76, 192], [221, 221, 221], [180, 4, 38]], x = Math.min(Math.max(Number.isFinite(t) ? t : 0, 0), 1) * 2, k = Math.min(Math.floor(x), 1), f = x - k;
  return stops[k].map((a, i) => Math.round(a + (stops[k + 1][i] - a) * f));
}

/** A run's bodies: the parts with a position and an orientation of their own (`P.r_0`,
 *  `P.frame_a.R.T`: a Body, BodyShape, BodyBox, BodyCylinder; a joint has neither `r_0`), the
 *  outermost only (a BodyShape's inner Body is its own); `to`: it has a frame_b (drawn as a link). */
export function bodies(names: string[]): { name: string; to: boolean }[] {
  const has = new Set(names);
  const found = names.filter((n) => n.endsWith(".r_0[1]")).map((n) => n.slice(0, -".r_0[1]".length)).filter((p) => has.has(`${p}.frame_a.R.T[1,1]`));
  return found.filter((p) => !found.some((q) => p.startsWith(`${q}.`))).map((p) => ({ name: p, to: has.has(`${p}.frame_b.r_0[1]`) }));
}

/** The names a frame's pose is read from (`robot.b1.frame_a`, a part's `conveyor.frame_a`): its
 *  origin, its R.T row by row. */
export function frameNames(f: string): string[] {
  return [1, 2, 3].map((k) => `${f}.r_0[${k}]`).concat([1, 2, 3].flatMap((i) => [1, 2, 3].map((j) => `${f}.R.T[${i},${j}]`)));
}

/** The names a body's pose is read from, in `place`'s order: frame_a's, frame_b's origin if it has one. */
export function poseNames(b: { name: string; to: boolean }): string[] {
  return frameNames(`${b.name}.frame_a`).concat(b.to ? [1, 2, 3].map((k) => `${b.name}.frame_b.r_0[${k}]`) : []);
}

/** The matrix (column by column, as three.js's `Matrix4.fromArray` takes it) that puts a unit
 *  cube about the origin where a body is: a link from frame_a's origin to frame_b's, `w` thick,
 *  turned about its length as frame_a is; a body without frame_b (or of no length) a cube of `w`
 *  at frame_a. `p`: `poseNames`' values. R.T turns the world's coordinates into frame_a's, so
 *  frame_a's axes in the world are its rows. */
export function place(p: number[], w: number): number[] {
  const a = p.slice(0, 3), row = (i: number) => p.slice(3 + 3 * i, 6 + 3 * i);
  const d = p.length >= 15 ? [p[12] - a[0], p[13] - a[1], p[14] - a[2]] : [0, 0, 0], len = Math.hypot(...d);
  if (len < 1e-9) return [...row(0).map((v) => v * w), 0, ...row(1).map((v) => v * w), 0, ...row(2).map((v) => v * w), 0, ...a, 1];
  const x = d.map((v) => v / len);
  // (across it: frame_a's y, or its z where y lies along the link)
  let y = [0, 0, 0];
  for (const k of [1, 2]) {
    const r = row(k), along = r[0] * x[0] + r[1] * x[1] + r[2] * x[2];
    y = r.map((v, i) => v - along * x[i]);
    if (Math.hypot(...y) > 1e-6) break;
  }
  const ny = Math.hypot(...y);
  y = y.map((v) => v / ny);
  const z = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
  return [...d, 0, ...y.map((v) => v * w), 0, ...z.map((v) => v * w), 0, a[0] + d[0] / 2, a[1] + d[1] / 2, a[2] + d[2] / 2, 1];
}

/** A part's look now: its expressions worked out with the run's values of the variables they name
 *  (`live`: a number, an array's elements, `time`) and the parameters' (`stat`); one not worked out: as made. */
export function lookOf(l: { dyn: Partial<Record<keyof Dyn, ReturnType<typeof parseMo>>>; stat: Record<string, MoVal> }, live: Record<string, MoVal>) {
  const get = (n: string): MoVal | undefined => live[n] ?? l.stat[n];
  const num = (v: MoVal | undefined) => (typeof v === "number" && Number.isFinite(v) ? v : typeof v === "string" ? (v === "true" ? 1 : v === "false" ? 0 : undefined) : undefined);
  const val = (k: keyof Dyn) => (l.dyn[k] ? evalMo(l.dyn[k]!, get) : undefined);
  // (a number: along all three axes)
  const s = val("scale"), sc = Array.isArray(s) ? (s.length === 3 ? s.map(num) : undefined) : s === undefined ? undefined : [s, s, s].map(num);
  // (its colour: `{r, g, b}` as an icon's, or a number on the scale over its colorRange, `{0, 1}` by default)
  const c = val("color"), range = ((r) => (Array.isArray(r) && r.length === 2 && r.map(num).every((x) => x !== undefined) ? (r.map(num) as number[]) : [0, 1]))(val("colorRange"));
  const scalar = !Array.isArray(c) && num(c) !== undefined && range[1] !== range[0];
  const color = Array.isArray(c) ? (c.length === 3 && c.map(num).every((x) => x !== undefined) ? (c.map(num) as number[]) : undefined) : scalar ? scaleColor((num(c)! - range[0]) / (range[1] - range[0])) : undefined;
  // (`range`: its colour a number's on the scale, for the view's legend)
  return { scale: sc?.every((x) => x !== undefined) ? (sc as number[]) : undefined, opacity: num(val("opacity")), visible: ((v) => (v === undefined ? undefined : v !== 0))(num(val("visible"))), color, range: scalar ? range : undefined };
}

/** Whether `path` (a body's, a part's: `station.lift.rod`) is `inst` or in it: a body inside a part (the
 *  part's file draws it), what a part selected takes in. */
export const inside = (path: string, inst: string) => path === inst || path.startsWith(`${inst}.`) || path.startsWith(`${inst}[`);

/** The diagram's part a part or body of the run is in: `station.lift` → `station`, `bottle[3]` → `bottle`. */
export const topOf = (inst: string) => inst.split(/[.[]/)[0];

/** `m` (place's, column by column) scaled along its own axes by `s`. */
export const scaled = (m: number[], s?: number[]) => (s ? m.map((x, i) => (i < 12 && i % 4 < 3 ? x * s[Math.floor(i / 4)] : x)) : m);

/** The pattern of a part's path where `[]` stands after an array's name (`line.bottle[]`): any of
 *  its elements (`line.bottle[3]`, `[2,1]` …). */
const instPattern = (inst: string) => inst.split(".").map((s) => (s.endsWith("[]") ? `${esc(s.slice(0, -2))}\\[[\\d,]+\\]` : esc(s))).join("\\.");
const esc = (t: string) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** The elements of a part (`bottle[]`: an array's, of an array of parts too) the run has frame `frame`
 *  of; `any`: whether it has anything of it at all (none: a part of no elements, not a frame misnamed). */
export function elementsOf(inst: string, frame: string, names: string[]): { each: string[]; any: boolean } {
  // (the model's own look: its frame the model's, `pendulum.frame_a`)
  if (!inst) return { each: names.includes(`${frame}.r_0[1]`) ? [""] : [], any: true };
  const at = instPattern(inst), re = new RegExp(`^(${at})\\.${esc(frame)}\\.r_0\\[1\\]$`), within = new RegExp(`^${at}[.\\[]`);
  return { each: [...new Set(names.flatMap((n) => ((m) => (m ? [m[1]] : []))(re.exec(n))))], any: names.some((n) => within.test(n)) };
}

/** A closed mesh's volume, centre and inertia about that centre per unit density, by the tetrahedra
 *  of its triangles with the origin (exact for the mesh; its triangles turned either way alike):
 *  `pos` OpenSCAD's corners in mm, out in m (m3, m, m5), in its frame's axes, as a MultiBody Body
 *  has them (`r_CM`, `I_11 … I_32` = density times `J`). */
export function massOf(pos: ArrayLike<number>): { volume: number; cm: number[]; J: number[][] } {
  let v = 0;
  const c = [0, 0, 0], C = [[0, 0, 0], [0, 0, 0], [0, 0, 0]];
  for (let i = 0; i + 8 < pos.length; i += 9) {
    const [a, b, d] = [0, 3, 6].map((o) => [pos[i + o], pos[i + o + 1], pos[i + o + 2]].map((x) => x / 1000));
    const det = a[0] * (b[1] * d[2] - b[2] * d[1]) - a[1] * (b[0] * d[2] - b[2] * d[0]) + a[2] * (b[0] * d[1] - b[1] * d[0]), s = [0, 1, 2].map((k) => a[k] + b[k] + d[k]);
    v += det / 6;
    for (let j = 0; j < 3; j++) {
      c[j] += (det * s[j]) / 24;
      for (let k = 0; k < 3; k++) C[j][k] += (det / 120) * (a[j] * a[k] + b[j] * b[k] + d[j] * d[k] + s[j] * s[k]);
    }
  }
  // (turned inside out: all the other way)
  const sg = v < 0 ? -1 : 1, vol = v * sg, cm = c.map((x) => (vol ? (x * sg) / vol : 0));
  const M = C.map((r, j) => r.map((x, k) => x * sg - vol * cm[j] * cm[k])), tr = M[0][0] + M[1][1] + M[2][2];
  return { volume: vol, cm, J: M.map((r, j) => r.map((x, k) => (j === k ? tr - x : -x))) };
}

/** A number as a model gets it: to 4 digits, what is a rounding's noise (at most `floor`) 0. */
export const four = (x: number, floor = 0) => (Math.abs(x) <= floor ? "0" : String(+x.toPrecision(4)));

/** A Body's mass properties as its modification, `rod(m = 0.236, r_CM = {…}, I_11 = …)`: what is a
 *  rounding's noise (below 1e-9 of the largest, of a centre below a nanometre) 0, the rest to 4 digits. */
export const bodyMod = (body: string, m: number, cm: number[], I: number[][]) => `${body}(${bodyArgs(m, cm, I).join(", ")})`;

/** A Body's mass properties as its own modifiers, `m = 0.236`, `r_CM = {…}`, `I_11 = …` (`bodyMod`'s). */
export function bodyArgs(m: number, cm: number[], I: number[][]): string[] {
  const big = Math.max(...I.flat().map(Math.abs)), i = (j: number, k: number) => four(I[j][k], 1e-9 * big);
  return [`m = ${four(m)}`, `r_CM = {${cm.map((x) => four(x, 1e-9)).join(", ")}}`, `I_11 = ${i(0, 0)}`, `I_22 = ${i(1, 1)}`, `I_33 = ${i(2, 2)}`, `I_21 = ${i(1, 0)}`, `I_31 = ${i(2, 0)}`, `I_32 = ${i(2, 1)}`];
}

/** A part's modifiers with its Body's mass properties set (one of before replaced), the others as they were. */
export const withMass = (mods: string, body: string, m: number, cm: number[], I: number[][]) => withMod(mods, [{ name: "", array: false }], body, bodyMod(body, m, cm, I));

/** A run's path of a part, `station.cells[].lift`: its parts, each whether it is an array. */
export const partsOf = (inst: string) => inst.split(".").map((x) => ({ name: x.replace(/\[\]$/, ""), array: x.endsWith("[]") }));

/** `mods`, the modifiers of the part `at[0]` as placed (`pusher`, `bottle` of `bottle[N]`), with `set` (a
 *  modification of `name`: `rod(m = …)`, `mEmpty = 0.3`) where `at` goes inside it (`lift(rod(…))` of
 *  `station`); one of that name before replaced, the rest as it was; `each` in a part that is an array. */
export function withMod(mods: string, at: { name: string; array: boolean }[], name: string, set: string): string {
  const [here, next, ...rest] = at, each = here?.array ? "each " : "", key = next?.name ?? name;
  // (as written: its `each`, `final`, a redeclared one's `redeclare Cyl`)
  const lead = new RegExp(`^((?:each\\s+)?(?:final\\s+)?(?:redeclare\\s+(?:replaceable\\s+)?(?:[\\w.]+\\s+)?)?)${esc(key)}\\s*[(=]`), named = (x: string) => lead.test(x);
  // (one of it written dotted, `rod.m = 0.3`, `lift.rod.animation = false`: merged as one of its own
  // modifier, kept where this sets nothing of it)
  const list = foldDotted(modifiers(mods), key, named);
  const was = list.find((x) => named(x) && /^[^=]*\(/.test(x));
  if (!next) {
    // (one of it there before, `rod(animation = false, m = 1)`: its other arguments kept, those set over theirs)
    const argName = (a: string) => /^\s*(?:each\s+|final\s+)*([A-Za-z_]\w*)/.exec(a)?.[1] ?? a, own = modifiers(modParts(set).args);
    // (a value bound, `V = 0.0007`, into one of arguments of its own, `V(displayUnit = "l") = 0.001`: those kept)
    const bound = /^\s*([A-Za-z_]\w*)\s*=([\s\S]*)$/.exec(set);
    const merged = was && /^\s*[A-Za-z_]\w*\s*\(/.test(set) ? `${set.slice(0, set.indexOf("("))}(${[...modifiers(modParts(was).args).filter((a) => !own.some((b) => argName(b) === argName(a))), ...own].join(", ")})${modParts(set).tail}`
      : was && bound ? `${bound[1]}(${modParts(was).args}) =${bound[2]}` : set;
    // (its own `each`, `final`, `redeclare Cyl` kept)
    const pre = was ? lead.exec(was)?.[1] ?? "" : "", own_ = (each && !/\beach\s/.test(pre) ? each : "") + pre;
    return [...list.filter((x) => !named(x)), own_ + merged].join(", ");
  }
  // (one of the part inside, `lift(Stroke = 0.1)`, with this set in it)
  const inner = was ? modParts(was).args : "";
  return withMod(mods, [here], key, `${key}(${withMod(inner, [next, ...rest], name, set)})`);
}

/** `list` with the modifications of `n`'s own written dotted, `phi.start = 0.3`, `rod.m = 0.3`, in its
 *  modifier, `phi(start = 0.3)`: one it has, among its arguments; one binding it, `phi = 0.2`,
 *  `phi(start = 0.3) = 0.2` (`named`: whether a modifier is its own, as written). */
export function foldDotted(list: string[], n: string, named = (x: string) => new RegExp(`^(?:each\\s+)?(?:final\\s+)?${esc(n)}\\s*[(=]`).test(x)): string[] {
  const dot = new RegExp(`^(?:each\\s+)?(?:final\\s+)?${esc(n)}\\.([\\s\\S]+)$`), dots = list.flatMap((x) => ((d) => (d ? [d[1]] : []))(dot.exec(x)));
  if (!dots.length) return list;
  const plain = list.filter((x) => !dot.test(x)), had = plain.findIndex(named);
  if (had < 0) return [...plain, `${n}(${dots.join(", ")})`];
  return plain.map((x, k) => {
    if (k !== had) return x;
    const at = x.search(new RegExp(`(?<![\\w.])${esc(n)}\\s*[(=]`)) + n.length, rest = x.slice(at).trimStart();
    return rest.startsWith("(") ? `${x.slice(0, at)}(${[...modifiers(modParts(rest).args), ...dots].join(", ")})${modParts(rest).tail}` : `${x.slice(0, at)}(${dots.join(", ")}) ${rest}`;
  });
}

/** A declaration's text, `  Bottle bottle[N](r = feed.r) annotation(…);`, with the modifiers of its
 *  component `inst` made `f`'s of them; not its declaration (an equation, another's): null. */
export function declWith(text: string, inst: string, f: (mods: string) => string): string | null {
  if (!inst) return null;
  // (on any line of a chunk of the text, `model M\n  parameter Real L = 1;\n  inner World world;`, before its
  // equations; its comments and strings blanked, where they are; a statement's word, `when bottle.x`, no type)
  const bare = blankComments(text, true), cut = /^[ \t]*(?:initial[ \t]+)?(?:equation|algorithm)\b/m.exec(bare)?.index ?? bare.length;
  const word = "(?:(?:parameter|constant|discrete|input|output|flow|stream|inner|outer|final|replaceable|redeclare|each)[ \\t]+)*";
  const not = "(?!(?:when|elsewhen|if|elseif|else|for|while|connect|assert|terminate|reinit|return|break|end|then|loop|extends|import|annotation|within|protected|public)\\b)";
  // (its dimensions on its type too, `Bottle[N] bottle`; one of several names, `Bottle a, bottle`)
  const m = new RegExp(`^[ \\t]*${word}${not}[A-Za-z_][\\w.]*(?:\\[[^\\]]*\\])?[ \\t]+(?:[A-Za-z_]\\w*(?:\\[[^\\]]*\\])?[ \\t]*,[ \\t]*)*${esc(inst)}\\b([ \\t]*\\[[^\\]]*\\])?[ \\t]*`, "m").exec(bare.slice(0, cut));
  if (!m) return null;
  // (its modifiers' parenthesis on the next line, `Bottle bottle[N]\n    (r = feed.r)`, its all the same)
  const end = m.index + m[0].trimEnd().length, at = end + (/^\s*/.exec(bare.slice(end))?.[0].length ?? 0);
  if (bare[at] !== "(") return `${text.slice(0, end)}(${f("")})${text.slice(end)}`;
  let depth = 0, k = at;
  for (; k < bare.length; k++) if (bare[k] === "(") depth++; else if (bare[k] === ")" && --depth === 0) break;
  return `${text.slice(0, at)}(${f(text.slice(at + 1, k))})${text.slice(k + 1)}`;
}

/** The views of the 3D view: the way to the camera from what it looks at, in the world's axes (`zUp`
 *  which axis is up): from a corner above; the front a little from above; the side; from above. */
export type View = "iso" | "front" | "side" | "top";
export const VIEWS: Record<View, (zUp: boolean) => number[]> = {
  iso: (z) => (z ? [1, -1.2, 0.8] : [1, 0.8, 1.2]),
  front: (z) => (z ? [0, -1, 0.2] : [0, 0.2, 1]),
  side: (z) => (z ? [1, 0, 0.2] : [1, 0.2, 0]),
  top: (z) => (z ? [0, -0.001, 1] : [0, 1, 0.001]),
};

/** The view of a scene `size` big (x, y, z) none chose: the front, or the side, where it all lies in one
 *  upright plane (a pendulum on its rail: thin across it, a seventh of its other extents), else the corner's. */
export function autoView(size: number[], zUp: boolean): View {
  const across = zUp ? 1 : 2, up = zUp ? 2 : 1, big = (k: number) => Math.max(...size.filter((_, j) => j !== k));
  return size[across] < 0.15 * big(across) && size[0] >= size[across] ? "front" : size[0] < 0.15 * big(0) && size[up] > size[0] ? "side" : "iso";
}

/** How far from a box's centre a camera must be to see all of it, looking at it from `dir` (towards
 *  the camera) with `up`, its vertical field `fov` (degrees) and `aspect`: each corner within the
 *  frame, a tenth to spare. */
export function fitDistance(min: number[], max: number[], dir: number[], up: number[], fov: number, aspect: number): number {
  const norm = (v: number[]) => ((l) => v.map((x) => x / (l || 1)))(Math.hypot(...v));
  const cross = (a: number[], b: number[]) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const dot = (a: number[], b: number[]) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const back = norm(dir), right = norm(cross(up, back)), top = cross(back, right), c = min.map((x, k) => (x + max[k]) / 2);
  const tv = Math.tan((fov * Math.PI) / 360), th = tv * aspect;
  let d = 0;
  for (const x of [min[0], max[0]]) for (const y of [min[1], max[1]]) for (const z of [min[2], max[2]]) {
    const o = [x - c[0], y - c[1], z - c[2]];
    d = Math.max(d, dot(o, back) + Math.abs(dot(o, right)) / th, dot(o, back) + Math.abs(dot(o, top)) / tv);
  }
  return d * 1.1;
}

/** The size of a grid that takes in `x`: 1, 2 or 5 times a power of ten. */
export const niceSize = (x: number) => ((p) => [1, 2, 5, 10].map((k) => k * p).find((v) => v >= x)!)(10 ** Math.floor(Math.log10(Math.max(x, 1e-6))));

/** A MultiBody shape's kind as the 3D view draws it: MSL's shapeType (`pipecylinder` a pipe; a beam as
 *  a box, a gearwheel as a cylinder), `file` an external one's (`modelica://…`, `file:///…`: STL, OBJ, DXF). */
export type MslKind = "box" | "cylinder" | "sphere" | "cone" | "pipe" | "beam" | "gearwheel" | "spring" | "file";
/** A MultiBody shape of a run: its path, its kind, its `extra` (a cone's diameters' ratio, a pipe's
 *  inner to outer, a spring's windings), an external one's file. */
export type MslShape = { name: string; kind: MslKind; extra: number; file?: string; /** a shapeType not drawn (a cylinder stands in) */ unknown?: string; /** a pipe's hole in metres, its share of the pipe's width the run's (a BodyCylinder's) */ inner?: number };
/* (an external one's `extra`, MSL's: 0 its file as it is, in metres; 1 its file sized by length, width and height) */
/** The diagram's part of that name, as the shapes read it: its class, its modifiers (none: not one of the diagram's). */
export type PartOf = (inst: string) => { cls: string; mods: string } | undefined;

/** The parts whose look's shapeType is a parameter of theirs: their class's end, their shape's own
 *  name in it, its default (MSL's). */
const OWN_SHAPE: [RegExp, string, string][] = [
  [/\.Visualizers\.FixedShape$/, "vis", "box"],
  [/\.Visualizers\.FixedShape2$/, "shape", "box"],
  [/\.Parts\.BodyShape$/, "shape1", "cylinder"],
  [/\.Parts\.FixedTranslation$/, "shape", "cylinder"],
  [/\.Parts\.FixedRotation$/, "shape", "cylinder"],
  [/\.Parts\.Fixed$/, "shape", "cylinder"],
];
const KINDS = new Set(["box", "cylinder", "sphere", "cone", "pipe", "beam", "gearwheel", "spring"]);
/** The classes whose look `mslKind` knows by their modifiers. */
const SHAPE_OWNERS = /\.(Visualizers\.FixedShape2?|Parts\.(BodyShape|FixedTranslation|FixedRotation|Fixed|BodyBox|BodyCylinder)|Forces\.(Spring|SpringDamperParallel|SpringDamperSeries)|Handling\.Fixture)$/;
/** A shapeType as drawn: an external file's, one of MSL's (any other: a cylinder); its `extra`, else MSL's default. */
function ofType(t: string, extra = NaN): Omit<MslShape, "name"> {
  if (/^(modelica|file):\/\//.test(t)) return { kind: "file", extra: extra === 1 ? 1 : 0, file: t };
  const k = t === "pipecylinder" ? "pipe" : t;
  if (!KINDS.has(k)) return { kind: "cylinder", extra: 0, unknown: t };
  return { kind: k as MslKind, extra: Number.isFinite(extra) ? extra : k === "spring" ? 5 : 0 };
}

/** What a MultiBody shape is (its shapeType, a String of the model's, is no value of the run): as the
 *  diagram's part it is of says, its `shapeType` and `extra` modifiers or its class's default (a
 *  FixedShape's, a BodyShape's, a FixedTranslation's); as MSL draws it inside its parts (an arrow's
 *  head a cone, a Spring's line a spring, a BodyBox's box); else as its name says (a sphere, a box),
 *  a cylinder. One inside a part of the model's own class, `station.looks.panel.vis`, as the deepest part
 *  `part` knows says (the run's MultiBody shapes inside its parts, `Sim.msl`). */
export function mslKind(name: string, part: PartOf = () => undefined): Omit<MslShape, "name"> {
  // (the part it is of: the diagram's, `tips` of an array's element's `tips[2].vis`, or, where that is none of
  // a shape's classes, the first one inside it that `part` knows as one, `station.looks.panel` of `station.looks.panel.vis`)
  const path = name.split("."), last = path[path.length - 1];
  const known = (k: number) => part(path.slice(0, k).join(".")) ?? (k === 1 ? part(path[0].replace(/\[.*$/, "")) : undefined);
  const k = [...path.keys()].slice(1).find((j) => ((p) => p && SHAPE_OWNERS.test(p.cls))(known(j))) ?? 1;
  const top = known(k), sub = path.slice(k).join(".");
  // (a String or a number as written; one set by an expression, `extra = 0.5*k`: none, MSL's default)
  const str = (k: string) => (top ? new RegExp(`(?:^|[,(\\s])${k}\\s*=\\s*"([^"]*)"\\s*(?:,|\\)|$)`).exec(top.mods)?.[1] : undefined);
  const num = (k: string) => (top ? Number(new RegExp(`(?:^|[,(\\s])${k}\\s*=\\s*([-+]?[0-9.]+(?:[eE][-+]?[0-9]+)?)\\s*(?:,|\\)|$)`).exec(top.mods)?.[1] ?? NaN) : NaN);
  const own = top && OWN_SHAPE.find(([re, s]) => re.test(top.cls) && s === sub);
  // (a shapeType set by an expression, a parameter's: the class's default stands in, said)
  if (own && str("shapeType") === undefined && /(?:^|[,(\s])shapeType\s*=/.test(top.mods)) return { ...ofType(own[2], num("extra")), unknown: /(?:^|[,(\s])shapeType\s*=\s*([^,)]*)/.exec(top.mods)![1].trim() };
  if (own) return ofType(str("shapeType") ?? own[2], num("extra"));
  // (a material flow's Fixture: its File, a String as written, its look as it is)
  // (its File may be beside the diagram, `chute.stl`, as the run reads it)
  if (top && /\.Handling\.Fixture$/.test(top.cls) && sub === "look.vis") return str("File") ? { kind: "file", extra: 0, file: str("File")! } : { ...ofType("box"), unknown: /(?:^|[,(\s])File\s*=\s*([^,)]*)/.exec(top.mods)?.[1].trim() ?? "File" };
  if (top && /\.Parts\.BodyBox$/.test(top.cls) && sub === "frameTranslation.shape") return ofType("box");
  // (a BodyCylinder: a pipe, its hole innerDiameter, its diameter the run's width (MSL's default its length
  // over the World's defaultWidthFraction); a Spring's and a SpringDamperParallel's coil, their windings; a mass a sphere)
  if (top && /\.Parts\.BodyCylinder$/.test(top.cls) && sub === "frameTranslation.shape") return { ...ofType("pipe"), inner: num("innerDiameter") || 0 };
  if (top && /\.Forces\.SpringDamper(Parallel|Series)$/.test(top.cls) && sub === "shape") return ofType("spring", num("numberOfWindings"));
  if (/(^|\.)lineForce\.massShape$/.test(name)) return ofType("sphere");
  if (/(^|\.)lineForce\.lineShape$/.test(name)) return ofType("spring", top && /\.Forces\.Spring$/.test(top.cls) && path.length === 3 ? num("numberOfWindings") : NaN);
  if (/arrowHead\d?$/.test(last)) return ofType("cone", 0);
  return ofType(/sphere$|^shape2$/i.test(last) ? "sphere" : /box$/i.test(last) ? "box" : "cylinder");
}

/** MultiBody's own looks in a run (MSL's Visualizers.Advanced.Shape: a Body's cylinder and sphere, a
 *  joint's box or cylinder, a FixedTranslation's, a BodyShape's, a FixedShape's, a FixedFrame's arrows,
 *  a Spring's coil): each by its path, what it is by `mslKind`. The World's own (its axes, their labels)
 *  not: the view has axes of its own (ponytail: by the name `world`, as MultiBody's World asks to be named). */
export function mslShapes(names: string[], part: PartOf = () => undefined): MslShape[] {
  const has = new Set(names);
  return names.filter((n) => n.endsWith(".lengthDirection[1]")).map((n) => n.slice(0, -".lengthDirection[1]".length))
    .filter((s) => has.has(`${s}.r_shape[1]`) && has.has(`${s}.R.T[1,1]`) && !s.startsWith("world."))
    .map((name) => ({ name, ...mslKind(name, part) }));
}

/** The names a MultiBody shape's place, size and colour are read from, in `mslMatrix`'s order. */
export const mslShapeNames = (s: string) => [
  ...[1, 2, 3].map((k) => `${s}.r[${k}]`), ...[1, 2, 3].flatMap((i) => [1, 2, 3].map((j) => `${s}.R.T[${i},${j}]`)),
  ...["r_shape", "lengthDirection", "widthDirection"].flatMap((v) => [1, 2, 3].map((k) => `${s}.${v}[${k}]`)),
  `${s}.length`, `${s}.width`, `${s}.height`, ...[1, 2, 3].map((k) => `${s}.color[${k}]`),
];

/** The matrix (column by column) that puts a unit shape where a MultiBody shape is: the unit shape along
 *  its x from 0 to 1, across y and z from -0.5 to 0.5 (MSL's: `length` along `lengthDirection` from
 *  `r_shape`, `width` and `height` across it), `v` its `mslShapeNames`' values: its frame's origin `r`
 *  and `R.T` (the world into the frame: its rows the frame's axes), the rest in the frame's axes. */
export function mslMatrix(v: number[]): number[] {
  const T = [v.slice(3, 6), v.slice(6, 9), v.slice(9, 12)], toW = (x: number[]) => [0, 1, 2].map((i) => T[0][i] * x[0] + T[1][i] * x[1] + T[2][i] * x[2]);
  const norm = (x: number[]) => ((l) => (l > 1e-12 ? x.map((c) => c / l) : undefined))(Math.hypot(...x));
  const cross = (a: number[], b: number[]) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const e1 = norm(v.slice(15, 18)) ?? [1, 0, 0];
  // (across it: its width's way, made square to it; one along it, or none, any other)
  const e3 = norm(cross(e1, v.slice(18, 21))) ?? norm(cross(e1, [0, 1, 0])) ?? norm(cross(e1, [0, 0, 1]))!, e2 = cross(e3, e1);
  const o = toW(v.slice(12, 15)).map((x, k) => x + v[k]), [len, wid, hei] = v.slice(21, 24);
  const [a, b, c] = [e1, e2, e3].map(toW);
  return [...a.map((x) => x * len), 0, ...b.map((x) => x * wid), 0, ...c.map((x) => x * hei), 0, ...o, 1];
}

/** An OpenSCAD file of a model's own look, made of MultiBody's looks as the 3D view drew them: each
 *  body's at its frame (`part`), in mm, coloured as they were, to be made one's own. `bodies`: each
 *  body's frame, its pose then (`frameNames`' values) and its shapes then (`mslShapeNames`' values). */
export function lookScad(model: string, bodies: { frame: string; pose: number[]; shapes: { kind: string; extra?: number; file?: string; v: number[] }[] }[]): string {
  const f = (x: number) => String(+(Math.abs(x) < 5e-4 ? 0 : x).toFixed(3));
  const out = [
    `// ${model} (mm): its bodies as MultiBody drew them, each at its frame (\`part\`), made of unit shapes: make them your own`,
    `part = ${JSON.stringify(bodies[0]?.frame ?? "")};`,
    `// (along x from 0 to 1, across y and z from -0.5 to 0.5: as MultiBody's shapes are sized)`,
    `// (a cone's \`extra\` its end's diameter to its start's, a pipe's its hole's to its own)`,
    `module unit(kind, extra = 0) { if (kind == "box" || kind == "beam") translate([0, -0.5, -0.5]) cube(1); else if (kind == "sphere") translate([0.5, 0, 0]) sphere(d = 1, $fn = 32); else if (kind == "cone") rotate([0, 90, 0]) cylinder(d1 = 1, d2 = max(0, extra), h = 1, $fn = 32); else if (kind == "pipe") rotate([0, 90, 0]) difference() { cylinder(d = 1, h = 1, $fn = 32); translate([0, 0, -0.01]) cylinder(d = min(0.98, max(0, extra)), h = 1.02, $fn = 32); } else rotate([0, 90, 0]) cylinder(d = 1, h = 1, $fn = 32); }`,
  ];
  for (const b of bodies) {
    const o = b.pose.slice(0, 3), T = [b.pose.slice(3, 6), b.pose.slice(6, 9), b.pose.slice(9, 12)], into = (x: number[]) => T.map((r) => (r[0] * x[0] + r[1] * x[1] + r[2] * x[2]) * 1000);
    out.push(`if (part == ${JSON.stringify(b.frame)}) {`);
    for (const x of b.shapes) {
      // (its unit shape into the frame's axes: the world's axes and origin of `mslMatrix`, turned and moved into the frame's)
      // (a spring, MSL's height twice its wire: as a pipe of its width, its coil's room)
      const m = mslMatrix(x.kind === "spring" ? [...x.v.slice(0, 23), x.v[22], ...x.v.slice(24)] : x.v), cols = [into(m.slice(0, 3)), into(m.slice(4, 7)), into(m.slice(8, 11)), into([0, 1, 2].map((k) => m[12 + k] - o[k]))];
      const rows = [0, 1, 2].map((i) => `[${cols.map((c) => f(c[i])).join(", ")}]`);
      // (an external one: named, not drawn; OpenSCAD imports STL and OBJ, the file as it is in its frame)
      if (x.kind === "file") out.push(`  // ${x.file}: an external shape, not drawn here (import("…stl") in its frame, in mm)`);
      else out.push(`  color([${x.v.slice(24, 27).map((c) => f(c / 255)).join(", ")}]) multmatrix([${rows.join(", ")}, [0, 0, 0, 1]]) unit(${JSON.stringify(x.kind === "spring" ? "pipe" : x.kind)}${x.kind === "cone" || x.kind === "pipe" ? `, ${f(x.extra ?? 0)}` : x.kind === "spring" ? ", 0.8" : ""});`);
    }
    out.push("}");
  }
  return out.join("\n") + "\n";
}

/** A component's modifiers with variable `n`'s start value set (`phi(start = 0.3, fixed = true)`): in its
 *  modifier where it has one, its other arguments kept (fixed added only where it says nothing of
 *  it); emptied, its start out, and a modifier of nothing but start and fixed with it. */
export function withStart(list: string[], n: string, v: string): string[] {
  // (one of it however written: `phi(…)`, bound, `phi = 0.2`, each element's, `each phi(…)`, dotted, `phi.start = 0.3`)
  list = foldDotted(list, n);
  const named = new RegExp(`^((?:each\\s+)?(?:final\\s+)?)${esc(n)}\\s*(?=[(=])`), was = list.find((m) => named.test(m));
  const head = was ? named.exec(was)![1] : "", rest = was ? was.replace(named, "") : "";
  const { args: inner, tail } = rest.startsWith("(") ? modParts(rest) : { args: "", tail: rest && ` ${rest}` };
  const all = was ? modifiers(inner) : [];
  const args = all.filter((a) => !/^start\s*=/.test(a)), onlyField = all.every((a) => /^(start|fixed)\s*=/.test(a));
  const next = v.trim() ? [`start = ${v.trim()}`, ...args, ...(args.some((a) => /^fixed\s*=/.test(a)) ? [] : ["fixed = true"])] : args.filter((a) => !(onlyField && /^fixed\s*=/.test(a)));
  // (what binds it kept, `phi(start = 0.3) = 1`)
  const made = next.length ? `${head}${n}(${next.join(", ")})${tail}` : tail.trim() ? `${head}${n}${tail}` : "";
  return (was ? list.map((m) => (m === was ? made : m)) : [...list, made]).filter(Boolean);
}

/** A modifier's arguments, `start = 0.3` of `phi(start = 0.3) = 1`, and what follows their parenthesis, ` = 1`. */
export function modParts(m: string): { args: string; tail: string } {
  const at = m.indexOf("(");
  if (at < 0) return { args: "", tail: "" };
  // (a parenthesis in a string none: `displayUnit = "deg)"`)
  for (let j = at, d = 0, str = false; j < m.length; j++) {
    if (m[j] === '"' && m[j - 1] !== "\\") str = !str;
    else if (!str && m[j] === "(") d++;
    else if (!str && m[j] === ")" && --d === 0) return { args: m.slice(at + 1, j), tail: m.slice(j + 1) };
  }
  return { args: m.slice(at + 1), tail: "" };
}

/** The triangles of an ASCII DXF file's 3DFACEs (MSL's external shapes: in metres, in the shape's
 *  frame), their corners one after another; a quad as two triangles, a triangle's fourth corner its
 *  third. Its other entities, and its blocks, are not read. */
export function dxfFaces(text: string): Float32Array {
  const lines = text.split(/\r?\n/).map((l) => l.trim()), out: number[] = [];
  // (the ENTITIES section's: a BLOCKS section's are in their block's coordinates, placed by INSERTs, not read)
  let entities = false;
  for (let i = 0; i + 1 < lines.length; i += 2) {
    if (lines[i] === "0" && lines[i + 1] === "SECTION") entities = lines[i + 2] === "2" && lines[i + 3] === "ENTITIES";
    if (lines[i] === "0" && lines[i + 1] === "ENDSEC") entities = false;
    if (!entities || lines[i] !== "0" || lines[i + 1] !== "3DFACE") continue;
    // (group codes 10-13, 20-23, 30-33: the corners' x, y, z)
    const c: number[] = new Array(12).fill(NaN);
    let j = i + 2;
    for (; j + 1 < lines.length && lines[j] !== "0"; j += 2) {
      const code = Number(lines[j]), k = code >= 10 && code <= 13 ? (code - 10) * 3 : code >= 20 && code <= 23 ? (code - 20) * 3 + 1 : code >= 30 && code <= 33 ? (code - 30) * 3 + 2 : -1;
      if (k >= 0) c[k] = Number(lines[j + 1]);
    }
    i = j - 2;
    if (!c.slice(0, 9).every(Number.isFinite)) continue;
    const p = (n: number) => c.slice(n * 3, n * 3 + 3);
    out.push(...p(0), ...p(1), ...p(2));
    if (c.slice(9).every(Number.isFinite) && c.slice(9).some((x, k) => x !== c[6 + k])) out.push(...p(0), ...p(2), ...p(3));
  }
  return new Float32Array(out);
}
