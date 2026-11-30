// Where a part sits in 3D, and moving it there: by the FixedTranslation its frame_a hangs on (its r),
// one put between where it has none. Pure, for the 3D view's handles and the properties' Position.
import type { Item } from "./types";
import { autoRoute, modifiers, type Lib } from "./geom.ts";

export const TRANSLATION = "Modelica.Mechanics.MultiBody.Parts.FixedTranslation";
type Sym = Extract<Item, { t: "sym" }>;
type Conn = Extract<Item, { t: "conn" }>;

/** What holds part `inst` where it is, by its frame_a: a FixedTranslation (`by` its index, `r` its
 *  vector, in its frame_a's axes, `frame` that frame), or a frame it is fixed to straight (`on` the
 *  connection's index, `frame` that connector: one goes between when it is moved), or why it cannot be
 *  moved by hand. `holder`: the part that holds it (not one moved along with it). */
export type Mount = { by: number; r: number[]; frame: string; holder: string } | { on: number; frame: string; holder: string } | { why: string };

const compOf = (ref: string) => (ref.includes(".") ? ref.slice(0, ref.indexOf(".")) : "");
/** What a connector is on: its component, or the model's own connector itself (`:frame_a`), each its own. */
const node = (ref: string) => compOf(ref) || `:${ref}`;
const symAt = (items: Item[], inst: string) => items.findIndex((x) => x.t === "sym" && x.attrs.InstName === inst);
/** A modifier's vector of three numbers, `r = {0.4, 0, -1e-3}`; none: not written so. */
export function vecOf(mods: string, name: string): number[] | null {
  const m = modifiers(mods).map((x) => x.replace(/^(?:(?:each|final)\s+)+/, "")).find((x) => new RegExp(`^${name}\\s*=`).test(x));
  const v = m && /^\s*\{([^{}]*)\}\s*$/.exec(m.slice(m.indexOf("=") + 1))?.[1].split(",").map((x) => (x.trim() ? Number(x.trim()) : NaN));
  return v && v.length === 3 && v.every(Number.isFinite) ? v : null;
}

/** The components linked by their frames' connections (the model's own connectors each a node, `node`), what
 *  stands fast. */
function frameLinks(items: Item[]) {
  const frame = (ref: string) => /(^|\.)frame(_\w+)?$/.test(ref);
  // (what stands fast: a World, a frame fixed in it, Parts.Fixed; a World written as text, `inner World world`;
  // the model's own frame_a, where a class of parts is mounted)
  const worlds = new Set([":frame_a", ...items.flatMap((x) => (x.t === "sym" && /(^|\.)(World|Fixed)$/.test(x.sym) ? [x.attrs.InstName] : x.t === "raw" ? [...x.line.matchAll(/\binner\s+(?:[\w.]*\.)?World\s+([A-Za-z_]\w*)/g)].map((m) => m[1]) : []))]);
  // (what holds a frame where it is: not a force's frames, a sensor's, a look's, a frame_resolve, which
  // leave it free)
  // (by their names as written too, `Forces.Spring` of an import)
  // (a cut sensor, a look of two frames, FixedShape2: those join their frames as a part does)
  // (and by their names alone, imported so, `Spring spring`: MultiBody's forces, sensors, looks)
  const bare = /(^|\.)(World(Force|Torque|ForceAndTorque)|Force|Torque|ForceAndTorque|LineForceWith\w+|Spring|Damper|SpringDamper\w*|Absolute\w+|Relative\w+|Distance|Power|Fixed(Shape|Frame|Arrow)|SignalArrow|Ground|Torus|VoluminousWheel|PipeWithScalarField)$/;
  const loose = new Set(items.flatMap((x) => (x.t === "sym" && ((/(^|\.)(Forces|Sensors|Visualizers)(\.\w+)+$/.test(x.sym) && !/\.(Cut\w*|FixedShape2)$/.test(x.sym)) || bare.test(x.sym)) ? [x.attrs.InstName] : [])));
  const holds = (ref: string) => frame(ref) && !/(^|\.)frame_resolve$/.test(ref) && !loose.has(compOf(ref));
  // (frames one by their connections, as Modelica's sets make them: connect(a, s.frame_a), connect(s.frame_a, b)
  // joins a and b, whatever s is; the parts of a set linked, not a sensor's, a force's, a look's own way from
  // one of its frames to another)
  const up = new Map<string, string>(), root = (x: string): string => ((p) => (p === x ? x : root(p)))(up.get(x) ?? x);
  for (const c of items) if (c.t === "conn" && frame(c.a) && frame(c.b)) up.set(root(c.a), root(c.b));
  const sets = new Map<string, string[]>();
  for (const c of items) if (c.t === "conn") for (const ref of [c.a, c.b]) if (holds(ref) && !sets.get(root(ref))?.includes(ref)) sets.set(root(ref), [...(sets.get(root(ref)) ?? []), ref]);
  // (each member to its set, a node of its own, `#set`: blocking one member blocks not the others' way through it;
  // each link with its set, `[member, #set, set]`)
  return { worlds, loose, holds, root, links: [...sets.entries()].flatMap(([k, g]) => g.map((r) => [node(r), `#${k}`, k])) };
}
/** Whether frame `ref` stands fast, a World's, a Fixed's, the model's own frame_a, or one with such a frame by its
 *  connections (a FixedTranslation's frame_a on the world's): its axes the world's. */
export function fixedFrame(items: Item[], ref: string) {
  const { worlds, links, root } = frameLinks(items);
  return worlds.has(node(ref)) || links.some(([n, set]) => set === `#${root(ref)}` && worlds.has(n));
}
/** The components reached from `from` by frames' connections, not across `not`. */
function reach(links: string[][], from: Iterable<string>, not: Set<string>) {
  const seen = new Set(from), todo = [...seen];
  while (todo.length) {
    const c = todo.pop()!;
    for (const [a, b] of links) for (const [x, y] of [[a, b], [b, a]]) if (x === c && !not.has(y) && !seen.has(y)) seen.add(y), todo.push(y);
  }
  return seen;
}

export function mountOf(items: Item[], inst: string): Mount {
  const me = `${inst}.frame_a`;
  // (held from that side: it leads to a World, or the model's own frame, not back through the part)
  const { worlds, links, holds, root, loose: follows } = frameLinks(items);
  // (a force, a sensor, a look: where what it is on is, not moved by a place of its own)
  if (follows.has(inst)) return { why: `${inst} is where the frames it is on are: move what it is on` };
  const rooted = (from: string[], not: string[]) => [...reach(links, from, new Set([inst, ...not]))].some((c) => worlds.has(c));
  const loose = `${inst} is held at its other side, what is at its frame_a hangs on it: move what holds it`;
  const tied = `${inst} is held another way as well (a closed loop), which a move would break: set it in the model`;
  // (what holds it there, of its frame_a's set: not a sensor, a force, a look also on it, nor a part that hangs
  // on it there, a load; what leads to what stands fast without it, or the model's own frame)
  // (held from its own side, not by way of this set, which those that hang on it share)
  const others = links.filter((l) => l[2] !== root(me)), outside = (r: string) => [...reach(others, [node(r)], new Set([inst]))].some((c) => worlds.has(c));
  const to = [...new Set(items.flatMap((c) => (c.t === "conn" ? [c.a, c.b] : [])))].filter((r) => r !== me && root(r) === root(me) && holds(r) && outside(r));
  // (held at another frame of its, its frame_b on the world: not by nothing)
  if (!to.length) return { why: [...reach(links, [inst], new Set())].some((c) => worlds.has(c)) ? loose : `${me} is held by nothing: where it is, its start values say` };
  if (to.length > 1) return { why: `${me} is fixed to ${to.length} frames: move what holds it` };
  for (const other of to) {
    const q = compOf(other), k = symAt(items, q);
    // (by its name as written too: `Parts.FixedTranslation` of an import)
    if (k < 0 || other !== `${q}.frame_b` || !/(^|\.)FixedTranslation$/.test((items[k] as Sym).sym)) continue;
    const r = vecOf((items[k] as Sym).attrs.Modifiers ?? "", "r");
    if (!r) return { why: `${q}.r, which places it, is not written as three numbers: set it in ${q}'s properties` };
    // (by its frame_a's set, not across it to what else is on its frame_b)
    if (!rooted([`#${root(`${q}.frame_a`)}`], [q])) return { why: loose };
    // (its frame_b's set, which it moves, held another way as well, not through it: a closed loop's, which a move would break)
    if (reach(links, worlds, new Set([q])).has(`#${root(`${q}.frame_b`)}`)) return { why: tied };
    return { by: k, r, frame: `${q}.frame_a`, holder: q };
  }
  // (on the model's own frame connector, `frame_a` of the diagram: none of its parts holds it, `:frame_a`)
  const holder = node(to[0]), on = items.findIndex((c) => c.t === "conn" && ((c.a === me && c.b === to[0]) || (c.b === me && c.a === to[0])));
  if (!rooted([holder], [])) return { why: loose };
  // (joined to it through another connector only: no one connection to put a part in)
  if (on < 0) return { why: `${me} is joined to ${to[0]} through another connector: move it in the diagram` };
  // (held another way as well, not by this connection: a closed loop's)
  if (reach(frameLinks(items.filter((_, k) => k !== on)).links, worlds, new Set()).has(inst)) return { why: tied };
  // (its frame_a still one with that frame another way, through a third connector, a sensor's on both: a part
  // put between would hold it twice)
  const joined = new Set([me]);
  for (let grew = true; grew; ) {
    grew = false;
    for (const [k, c] of items.entries()) if (c.t === "conn" && k !== on && joined.has(c.a) !== joined.has(c.b)) joined.add(c.a), joined.add(c.b), (grew = true);
  }
  if (joined.has(to[0])) return { why: tied };
  // (a linear analysis point on it: not taken apart for a part put between)
  if ((items[on] as Conn).ap) return { why: `its connection to ${to[0]} is a linear analysis point: move it in the diagram first` };
  return { on, frame: to[0], holder };
}

const num = (x: number) => String(Math.round(x * 1e6) / 1e6);
/** Where the vector of `name`'s modification is in `mods`, `r = {…}` among them, not one inside another's
 *  parentheses, `shape(r = {…})`: its braces' place. */
function vecSpan(mods: string, name: string): [number, number] | null {
  let depth = 0, from = 0, quoted = false;
  for (let i = 0; i <= mods.length; i++) {
    const ch = mods[i];
    if (quoted) { if (ch === "\\") i++; else if (ch === '"') quoted = false; continue; }
    if (ch === '"') quoted = true;
    else if ("({[".includes(ch ?? " ")) depth++;
    else if (")}]".includes(ch ?? " ")) depth--;
    else if (i === mods.length || (ch === "," && depth === 0)) {
      const seg = mods.slice(from, i), m = new RegExp(`^\\s*(?:(?:each|final)\\s+)*${name}\\s*=\\s*(\\{[^{}]*\\})\\s*$`).exec(seg);
      if (m) return ((k) => [k, k + m[1].length])(from + seg.lastIndexOf(m[1]));
      from = i + 1;
    }
  }
  return null;
}
/** A name no part of `items` has: `base`, else `base2` … */
const free = (items: Item[], base: string) => {
  // (a part's, and any name the model's text has, a component written there among them)
  const taken = new Set(items.flatMap((x) => (x.t === "sym" ? [x.attrs.InstName] : x.t === "raw" ? x.line.match(/[A-Za-z_]\w*/g) ?? [] : [])));
  let n = base;
  for (let k = 2; taken.has(n); k++) n = `${base}${k}`;
  return n;
};

/** `items` with part `inst` at `r` from what holds it (`mountOf`'s, in that frame's axes): its
 *  FixedTranslation's r set; else one put between, `at_<inst>`, beside it in the diagram, its two
 *  connections routed (`lib`: its class's symbol in it). A string: why not. */
export function placedAt(items: Item[], inst: string, r: number[], lib: Lib): Item[] | string {
  const m = mountOf(items, inst);
  if ("why" in m) return m.why;
  const vec = `r = {${r.map(num).join(", ")}}`;
  if ("by" in m) {
    // (its vector alone, where it is written: the model's text changed in that one place, its spacing and lines kept)
    const q = items[m.by] as Sym, was = q.attrs.Modifiers ?? "", at = vecSpan(was, "r");
    if (!at) return `${q.attrs.InstName}.r could not be found where it is written: set it in its properties`;
    const mods = was.slice(0, at[0]) + vec.slice(vec.indexOf("{")) + was.slice(at[1]);
    return items.map((x, k) => (k === m.by ? { ...q, attrs: { ...q.attrs, Modifiers: mods } } : x));
  }
  const part = items[symAt(items, inst)] as Sym, name = free(items, `at_${inst}`);
  const t: Sym = { t: "sym", sym: TRANSLATION, x: part.x - 64, y: part.y + 32, rot: "R0", attrs: { InstName: name, Modifiers: `${vec}, animation = false` } };
  const ends = (a: string, b: string): Conn => ({ t: "conn", a, b, p: [] });
  const next = [...items.filter((_, k) => k !== m.on), t, ends(m.frame, `${name}.frame_a`), ends(`${name}.frame_b`, `${inst}.frame_a`)];
  return autoRoute(next, lib, (c) => compOf(c.a) === name || compOf(c.b) === name);
}

/** The diagram's parts that move when part `inst` is moved (`m`, its mountOf): by a FixedTranslation's r,
 *  all that hangs on its frame_b (other parts there too); put on one of its own, itself; and all that
 *  hangs on those by their frames' connections. Not what is held from the other side as well (a closed
 *  loop's, a sensor's back to it), nor a World. */
export function movingWith(items: Item[], inst: string, m: Exclude<Mount, { why: string }>): Set<string> {
  // (put on one of its own: as the model is then, without the connection that one goes in, what hangs on its
  // frame_a, a load, its own)
  const its = "on" in m ? items.filter((_, k) => k !== m.on) : items;
  const { worlds, links, loose, root } = frameLinks(its);
  // (a FixedTranslation's: its frame_b's set, not back across its frame_a's; itself not moved, its r longer)
  const q = "by" in m ? m.holder : "", start = q ? [`#${root(`${q}.frame_b`)}`] : [inst], back = q ? [`#${root(`${q}.frame_a`)}`] : [node(m.frame)];
  // (what is held from the world's side too, not across the part, its FixedTranslation: fixed; the rest moves)
  const fixed = reach(links, [...back, ...worlds], new Set([inst, q, ...start].filter(Boolean)));
  const moving = reach(links, start, new Set([...fixed, ...worlds, q].filter((x) => x && x !== inst)));
  moving.delete(q);
  // (a look, a sensor on moving parts alone: along with them; a force to what stays stretches, not drawn moved)
  // (by its frames: a signal that drives it, a force's, from a block that does not move)
  const own = (ref: string, c: string) => compOf(ref) === c && /(^|\.)frame(_\w+)?$/.test(ref);
  const on = (c: string) => its.flatMap((x) => (x.t === "conn" && (own(x.a, c) || own(x.b, c)) ? [node(own(x.a, c) ? x.b : x.a)] : []));
  for (const c of loose) if (on(c).length && on(c).every((o) => moving.has(o))) moving.add(c);
  for (const c of moving) if (c.startsWith(":") || c.startsWith("#")) moving.delete(c); // (the model's own connectors, the sets: no parts)
  return moving;
}

const escRe = (t: string) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
/** What a start that does not run says of the diagram's parts (`err`, the preview's): those it names;
 *  where it is a start fixed once too often (a consistency check that fails), the parts that fix a start
 *  value of theirs, `fixed = true`, one of which is too many. */
export function startFault(said: string, items: Item[]): { named: string[]; fixing: string[]; /** its start it is that fails, not a check of it */ start: boolean } {
  const err = said.replace(/\b(e\.g|i\.e|cf|etc)\./gi, " "); // (its prose's abbreviations: no part's variable)
  const parts = items.flatMap((i) => (i.t === "sym" && i.attrs.InstName ? [[i.attrs.InstName, i.attrs.Modifiers ?? ""] as const] : []));
  // (as a message names a part: by a variable of it, `axis.slide.s`, `cells[2]`, or the part quoted; not a
  // word of its prose that a part is called too, `row=2`)
  // (nor a file's name in a path, `/models/tank.mo`)
  const named = parts.filter(([n]) => new RegExp(`(^|[^\\w./\\\\])${escRe(n)}(\\.(?=[A-Za-z_])|\\[)|[\`'"]${escRe(n)}[\`'"]`).test(err)).map(([n]) => n);
  const surplus = /surplus|consistency check/i.test(err);
  return { named, fixing: surplus ? parts.filter(([n, m]) => !named.includes(n) && /\bfixed\s*=\s*true\b/.test(m)).map(([n]) => n) : [], start: surplus || /initiali[sz]|initial (variable|value|equation)|residual/i.test(err) };
}
