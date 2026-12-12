// A running diagram's dynamic graphics (Modelica's DynamicSelect, which animates
// icons): the expression of a graphic's attribute, worked out with the part's values, a tank's
// level, a valve's opening; and a part's parameters (its ports' heights). Numbers (a Boolean is 0
// or 1), strings, arrays (`{e for i in 1:n}`; + - * / ^ element-wise with a number); comparisons,
// and, or, not, if … then … elseif … else; min, max, abs, floor, ceil, integer, sqrt, noEvent,
// zeros, ones, fill, cat(1, …), String(x, format = ".1f" | significantDigits = n); an array's
// element `a[i]`, `a[i, j]`, its size(a, k), min and max of all it holds, a matrix `[a, b; c, d]`.
import type { Item, MoShape, SymbolDef } from "./types";
import { defOf, modifiers, topEq, type Lib } from "./geom.ts"; // (with its extension, as node asks: scripts/spice-check.ts runs without a bundler)

export type MoVal = number | string | MoVal[];
type Node =
  | { k: "num"; v: number }
  | { k: "str"; v: string }
  | { k: "name"; v: string }
  | { k: "arr"; v: Node[] }
  | { k: "un"; op: string; a: Node }
  | { k: "bin"; op: string; a: Node; b: Node }
  | { k: "if"; c: Node[]; v: Node[]; e: Node }
  | { k: "for"; e: Node; i: string; a: Node; b: Node }
  | { k: "call"; f: string; a: Node[]; named: Record<string, Node> };

function lex(src: string): string[] {
  const out: string[] = [];
  const re = /\s*(\d+\.?\d*(?:[eE][-+]?\d+)?|\.\d+(?:[eE][-+]?\d+)?|"(?:[^"\\]|\\.)*"|[A-Za-z_][\w]*(?:\.[A-Za-z_][\w]*)*|<=|>=|==|<>|[-+*/^(){}\[\],;<>=:])/gy;
  let m: RegExpExecArray | null, end = 0;
  while ((m = re.exec(src))) (out.push(m[1]), (end = re.lastIndex));
  return src.slice(end).trim() ? [] : out; // (something it does not read: none)
}

const KEYWORDS = new Set(["if", "then", "elseif", "else", "and", "or", "not", "true", "false", "for", "in"]);

/** An expression's tree; none where it is not one this reads. */
export function parseMo(src: string): Node | null {
  const t = lex(src);
  let i = 0;
  const peek = () => t[i], take = () => t[i++], want = (s: string) => (t[i] === s ? (i++, true) : false);
  const expr = (): Node => {
    if (want("if")) {
      const c = [expr()];
      want("then");
      const v = [expr()];
      while (want("elseif")) (c.push(expr()), want("then"), v.push(expr()));
      want("else");
      return { k: "if", c, v, e: expr() };
    }
    return or();
  };
  const bin = (next: () => Node, ops: string[]) => () => {
    let a = next();
    while (ops.includes(peek())) {
      const op = take();
      a = { k: "bin", op, a, b: next() };
    }
    return a;
  };
  const not = (): Node => (want("not") ? { k: "un", op: "not", a: not() } : cmp());
  const unary = (): Node => (peek() === "-" || peek() === "+" ? ((op) => ({ k: "un", op, a: unary() }) as Node)(take()) : pow());
  const pow = (): Node => {
    const a = primary();
    return want("^") ? { k: "bin", op: "^", a, b: unary() } : a;
  };
  const primary = (): Node => {
    const s = take();
    if (s === undefined) throw new Error("end");
    if (s === "(") {
      const e = expr();
      want(")");
      return e;
    }
    if (s === "{") {
      if (peek() === "}") return (take(), { k: "arr", v: [] });
      const first = expr();
      if (want("for")) {
        const i = take(), ok = want("in"), a = expr(), colon = want(":"), b = expr();
        if (!ok || !colon) throw new Error("for");
        want("}");
        return { k: "for", e: first, i, a, b };
      }
      const v: Node[] = [first];
      want(",");
      while (peek() !== "}" && peek() !== undefined) (v.push(expr()), want(","));
      want("}");
      return { k: "arr", v };
    }
    if (s === "[") {
      // (a matrix: its rows apart by `;`; a row that is a matrix or a vector itself, `[[1, 2]; [3, 4]]`
      // as the library writes a table's default: its rows, or that row)
      const rows: Node[] = [];
      let row: Node[] = [];
      const end = () => {
        const one = row.length === 1 && row[0].k === "arr" ? row[0].v : undefined;
        rows.push(...(one?.length && one.every((r) => r.k === "arr") ? one : [one ? row[0] : ({ k: "arr", v: row } as Node)]));
        row = [];
      };
      while (peek() !== "]" && peek() !== undefined) {
        row.push(expr());
        if (want(";")) end();
        else want(",");
      }
      want("]");
      end();
      return { k: "arr", v: rows };
    }
    if (s.startsWith('"')) return { k: "str", v: JSON.parse(s) };
    if (/^[\d.]/.test(s)) return { k: "num", v: Number(s) };
    if (s === "true" || s === "false") return { k: "num", v: s === "true" ? 1 : 0 };
    if (KEYWORDS.has(s)) throw new Error(s);
    if (peek() === "(") {
      take();
      const a: Node[] = [], named: Record<string, Node> = {};
      while (peek() !== ")" && peek() !== undefined) {
        if (/^[A-Za-z_]\w*$/.test(peek()) && t[i + 1] === "=") {
          const n = take();
          take();
          named[n] = expr();
        } else a.push(expr());
        want(",");
      }
      want(")");
      return { k: "call", f: s, a, named };
    }
    if (peek() === "[") {
      // (an element: the array, then its indices)
      take();
      const a: Node[] = [{ k: "name", v: s }];
      while (peek() !== "]" && peek() !== undefined) (a.push(expr()), want(","));
      want("]");
      return { k: "call", f: "[]", a, named: {} };
    }
    return { k: "name", v: s };
  };
  const mul = bin(unary, ["*", "/"]), add = bin(mul, ["+", "-"]);
  const cmp = bin(add, ["<", "<=", ">", ">=", "==", "<>"]);
  const and = bin(not, ["and"]);
  const or = bin(and, ["or"]);
  try {
    const n = expr();
    return i === t.length ? n : null;
  } catch {
    return null;
  }
}

/** The names an expression reads (`level`, `vessel.level`), not its functions'. */
export function moRefs(n: Node | null, out: Set<string> = new Set()): Set<string> {
  if (!n) return out;
  switch (n.k) {
    case "name": out.add(n.v); break;
    case "arr": n.v.forEach((x) => moRefs(x, out)); break;
    case "un": moRefs(n.a, out); break;
    case "bin": (moRefs(n.a, out), moRefs(n.b, out)); break;
    case "if": ([...n.c, ...n.v, n.e].forEach((x) => moRefs(x, out))); break;
    case "for": (moRefs(n.a, out), moRefs(n.b, out), [...moRefs(n.e)].filter((r) => r !== n.i).forEach((r) => out.add(r))); break;
    case "call": ([...n.a, ...Object.values(n.named)].forEach((x) => moRefs(x, out))); break;
  }
  return out;
}

const num = (v: MoVal | undefined) => (typeof v === "number" ? v : NaN);
/** `a op b`; with an array, element by element (with a number; two as long: + and - only, `*` of
 *  two is Modelica's scalar product, not read here). */
function binop(op: string, a: MoVal, b: MoVal): MoVal | undefined {
  if (Array.isArray(a) || Array.isArray(b)) {
    if (Array.isArray(a) && Array.isArray(b) && (a.length !== b.length || (op !== "+" && op !== "-"))) return undefined;
    const n = (Array.isArray(a) ? a : (b as MoVal[])).length;
    const out = Array.from({ length: n }, (_, k) => binop(op, Array.isArray(a) ? a[k] : a, Array.isArray(b) ? b[k] : b));
    return out.some((v) => v === undefined) ? undefined : (out as MoVal[]);
  }
  if (op === "+" && (typeof a === "string" || typeof b === "string")) return `${a}${b}`;
  if ((op === "==" || op === "<>") && typeof a === "string" && typeof b === "string") return +((a === b) === (op === "=="));
  const [x, y] = [num(a), num(b)];
  switch (op) {
    case "+": return x + y;
    case "-": return x - y;
    case "*": return x * y;
    case "/": return x / y;
    case "^": return x ** y;
    case "<": return +(x < y);
    case "<=": return +(x <= y);
    case ">": return +(x > y);
    case ">=": return +(x >= y);
    case "==": return +(x === y);
    case "<>": return +(x !== y);
    case "and": return +(!!x && !!y);
    case "or": return +(!!x || !!y);
  }
  return undefined;
}
/** An enumeration's literal by its name, as a string (`TankPosition.Horizontally`,
 *  `Fabelica.Process.Measurements.PressureUnit.mbar`: "Horizontally", "mbar"), compared as one.
 *  ponytail: told by its type's name (…Unit, …Position, …Characteristic, …Value, …Arrangement); read the
 *  library's enumerations when another names its own otherwise */
export const enumLiteral = (name: string) => /^(?:\w+\.)*[A-Z]\w*(?:Unit|Position|Characteristic|Value|Arrangement)\.(\w+)$/.exec(name)?.[1];

/** Its value with the names' values `get` has; none where one is missing. */
export function evalMo(n: Node, get: (name: string) => MoVal | undefined): MoVal | undefined {
  const ev = (x: Node) => evalMo(x, get);
  switch (n.k) {
    case "num": case "str": return n.v;
    case "name": return get(n.v) ?? enumLiteral(n.v);
    case "arr": {
      const v = n.v.map(ev);
      return v.some((x) => x === undefined) ? undefined : (v as MoVal[]);
    }
    case "un": {
      const a = ev(n.a);
      return a === undefined ? undefined : n.op === "not" ? (num(a) ? 0 : 1) : n.op === "-" ? binop("*", -1, a) : a;
    }
    case "bin": {
      let a = ev(n.a), b = ev(n.b);
      // (an enumeration parameter against its literal: `scheme == ReactionScheme.A_B`. The parameter is
      // its literal's own name; a dotted name beside it that is no value is the literal it is compared with)
      if (n.op === "==" || n.op === "<>") {
        const lit = (x: Node) => (x.k === "name" && x.v.includes(".") ? x.v.split(".").pop() : undefined);
        if (typeof a === "string" && b === undefined) b = lit(n.b);
        if (typeof b === "string" && a === undefined) a = lit(n.a);
      }
      return a === undefined || b === undefined ? undefined : binop(n.op, a, b);
    }
    case "for": {
      const [a, b] = [num(ev(n.a)), num(ev(n.b))];
      if (!Number.isFinite(a) || !Number.isFinite(b) || b - a > 1000) return undefined;
      const out: MoVal[] = [];
      for (let i = a; i <= b; i++) {
        const v = evalMo(n.e, (name) => (name === n.i ? i : get(name)));
        if (v === undefined) return undefined;
        out.push(v);
      }
      return out;
    }
    case "if": {
      for (let k = 0; k < n.c.length; k++) {
        const c = ev(n.c[k]);
        if (c === undefined) return undefined;
        if (num(c)) return ev(n.v[k]);
      }
      return ev(n.e);
    }
    case "call": {
      const a = n.a.map(ev);
      if (a.some((x) => x === undefined)) return undefined;
      const x = a.map(num), f = n.f.split(".").pop();
      const many = (k: number, v: MoVal) => (Number.isFinite(k) && k >= 0 && k <= 1000 ? Array.from({ length: k }, () => v) : undefined);
      switch (f) {
        case "zeros": return many(x[0], 0);
        case "ones": return many(x[0], 1);
        case "fill": return many(x[1], a[0]!);
        case "cat": return x[0] === 1 && a.slice(1).every(Array.isArray) ? (a.slice(1) as MoVal[][]).flat() : undefined;
        case "[]": return a.slice(1).reduce<MoVal | undefined>((v, i) => (Array.isArray(v) ? v[num(i) - 1] : undefined), a[0]);
        case "size": return ((v) => (Array.isArray(v) ? v.length : undefined))(x[1] === 2 && Array.isArray(a[0]) ? a[0][0] : a[0]);
        case "min": return Math.min(...(a as MoVal[]).flat(9).map(num));
        case "max": return Math.max(...(a as MoVal[]).flat(9).map(num));
        case "abs": return Math.abs(x[0]);
        case "floor": return Math.floor(x[0]);
        case "ceil": return Math.ceil(x[0]);
        case "integer": return Math.floor(x[0]);
        case "sqrt": return Math.sqrt(x[0]);
        case "noEvent": case "smooth": return a[a.length - 1];
        case "String": {
          if (typeof a[0] === "string") return a[0];
          const format = n.named.format ? ev(n.named.format) : undefined, sig = n.named.significantDigits ? num(ev(n.named.significantDigits)) : 6;
          const fixed = typeof format === "string" ? /\.(\d+)f/.exec(format) : null;
          // (significantDigits 0, as the MSL's Integer blocks write theirs: an integer as it is; digits
          // only where JavaScript takes them, 1 to 100, else it throws)
          const r = fixed ? x[0].toFixed(Math.min(100, Number(fixed[1]))) : sig >= 1 ? String(+x[0].toPrecision(Math.min(100, Math.round(sig)))) : Number.isInteger(x[0]) ? String(x[0]) : String(+x[0].toPrecision(6));
          return /^-0(\.0*)?$/.test(r) ? r.slice(1) : r; // (no "-0 %" for a drive run down a hair below 0)
        }
      }
      return undefined;
    }
  }
}

const parsed = new Map<string, Node | null>();
const parse = (e: string) => (parsed.has(e) ? parsed.get(e)! : (parsed.set(e, parseMo(e)), parsed.get(e)!));

/** A diagram's parts with dynamic graphics: for each, the names its expressions read, by their full
 *  names (`tank.level`): what a running diagram asks the run for. */
export function dynamicRefs(items: Item[], lib: Lib): string[] {
  const out = new Set<string>();
  for (const it of items) {
    const def = it.t === "sym" ? defOf(lib, it) : undefined;
    if (it.t !== "sym" || !def?.mo?.some((m) => m.dyn)) continue;
    for (const m of def.mo) for (const [, e] of m.dyn ?? []) moRefs(parse(e)).forEach((r) => out.add(`${it.attrs.InstName}.${r}`));
  }
  return [...out].sort();
}

/** A part's values by name: the run's (`live`), else what its modifiers or its class set, worked
 *  out (`nPorts = 3`, `portHeights = {1.5, 0}`, a default of the class's parameters). */
export function paramsOf(it: Extract<Item, { t: "sym" }>, def: SymbolDef, live: Record<string, number> = {}) {
  // (`final nPorts = 3`: nPorts's; `L(displayUnit = "mm") = 2`: L's, at its `=` outside brackets)
  const own = new Map(modifiers(it.attrs.Modifiers ?? "").flatMap((m) => ((k) => (k > 0 ? [[m.slice(0, k).replace(/\([\s\S]*$/, "").trim().replace(/^(?:(?:final|each)\s+)+/, ""), m.slice(k + 1).trim()] as const] : []))(topEq(m))));
  const busy = new Set<string>(), mineVal = new Map<string, MoVal | undefined>();
  const get = (name: string): MoVal | undefined => {
    const v = live[`${it.attrs.InstName}.${name}`];
    // (an enumeration's value: its literal, as its modifier or its class says; a run's is a number.
    // Which parameters are of an enumeration the library says, `enums`; a symbol without it: by
    // its default's type name)
    const literal = def.enums?.includes(name) || !!enumLiteral(def.params?.find(([n]) => n === name)?.[1] ?? "");
    if (literal) {
      const set = own.get(name) ?? def.params?.find(([n]) => n === name)?.[1] ?? "";
      if (/^\.?(?:\w+\.)+\w+$/.test(set)) return set.split(".").pop(); // (Type.literal: a bare name is another parameter)
    }
    if (v !== undefined && !literal) return v;
    // (its own modifier's value: in the scope of the model it is placed in, whose names this does
    // not know, `height = A` not the part's own A; a number, an array of numbers)
    const mine = own.get(name);
    // (not in the classes' cache: a value typed is no class's text, the cache would keep each one.
    // Once for this part's working out, though: a table's icon reads X and Table for every point)
    if (mine !== undefined) {
      if (!mineVal.has(name)) mineVal.set(name, ((n) => (n ? evalMo(n, () => undefined) : undefined))(parseMo(mine)));
      return mineVal.get(name);
    }
    const p = def.params?.find(([n]) => n === name)?.[1];
    if (p == null || p === "" || busy.has(name)) return undefined; // (none, or one that needs itself)
    busy.add(name);
    try {
      const n = parse(p);
      return n ? evalMo(n, get) : undefined;
    } finally {
      busy.delete(name);
    }
  };
  return get;
}

/** Modelica text with its comments blanked (`strings`: its strings too), each character a space, its
 *  lines kept: read as it is written where it is no comment, at the same places. */
export const blankComments = (text: string, strings = false) =>
  text.replace(/"(?:[^"\\]|\\.)*"|\/\*[\s\S]*?\*\/|\/\/[^\n]*/g, (m) => (m[0] === '"' && !strings ? m : m.replace(/[^\n]/g, " ")));

/** Whether a class's icon has graphics shown as a part's parameters say (`visible = DynamicSelect(…)`):
 *  its parts drawn by themselves, in the design too. */
export const hasVisibility = (def: SymbolDef) => !!def.mo?.some((m) => m.dyn?.some(([a]) => a === "visible"));

/** A part's graphics with their DynamicSelects worked out (the static ones where a value is
 *  missing); none where it has no dynamic one. */
export function dynamicShapes(it: Extract<Item, { t: "sym" }>, def: SymbolDef, live: Record<string, number>): MoShape[] | undefined {
  if (!def.mo?.some((m) => m.dyn)) return undefined;
  const get = paramsOf(it, def, live);
  const rgb = (v: MoVal | undefined) => (Array.isArray(v) && v.length === 3 && v.every((x) => typeof x === "number") ? (v as [number, number, number]) : undefined);
  return def.mo.flatMap((m): MoShape[] => {
    if (!m.dyn) return [m];
    let s: MoShape = { ...m };
    for (const [attr, e] of m.dyn) {
      const n = parse(e), v = n ? evalMo(n, get) : undefined;
      if (v === undefined) continue;
      if (attr === "visible") {
        if (!num(v)) return [];
        s = { ...s, off: false };
      } else if (attr === "fillColor") s = { ...s, fill: rgb(v) ?? s.fill };
      else if (attr === "lineColor" || attr === "color" || attr === "textColor") s = { ...s, stroke: rgb(v) ?? s.stroke };
      else if (attr === "textString" && typeof v === "string") s = { ...s, text: v };
      else if ((attr === "extent" || attr === "points") && Array.isArray(v) && m.m) {
        const [a, b, c, d, e2, f] = m.m;
        const pts = (v as MoVal[]).flatMap((p) => (Array.isArray(p) && p.length === 2 ? [[num(p[0]), num(p[1])]] : []));
        if (pts.every(([x, y]) => Number.isFinite(x) && Number.isFinite(y))) s = { ...s, p: pts.flatMap(([x, y]) => [a * x + c * y + e2, b * x + d * y + f]) };
      }
    }
    return [s];
  });
}
