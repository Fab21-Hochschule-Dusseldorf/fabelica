// Self-check of src/scad.ts (what an OpenSCAD file is given, its mesh read): node scripts/scad-check.ts (pnpm check runs it)
import assert from "node:assert/strict";
import { lookOf, parseOff, scadDefines, scadOwn, scadPart } from "../src/scad.ts";

// the file's own variables only, as OpenSCAD takes them: m in mm, rad in degrees, arrays, strings; a
// Boolean (paramsOf's 1 or 0) as true or false where the file has one
const scad = "L = 1000;\nB = 300;\nangle=0;\nheads = [1, 2];\nmode = \"belt\";\nflag = false;\nmodule m() { inner = 1; }\n";
const values: Record<string, unknown> = { L: 1.6, B: 0.4, angle: Math.PI / 2, heads: [0.01, 0.02], mode: "roller", flag: 1, inner: 5, other: 3 };
const units: [string, string][] = [["L", "m"], ["B", "m"], ["angle", "rad"], ["heads", "m"]];
assert.deepEqual(scadDefines(scad, (n) => values[n] as never, units), ["L=1600", "B=400", "angle=90", "heads=[10,20]", "mode=\"roller\"", "flag=true"]);
// (as written, not off in the last digit: 30°, not 29.999999999999996; 1015 mm, not 1014.9999999999999)
assert.deepEqual(scadDefines("a = 0;\nL = 0;\n", (n) => (n === "a" ? Math.PI / 6 : 1.015), [["a", "rad"], ["L", "m"]]), ["a=30", "L=1015"]);
// (several on a line, as the examples write them: each; a comparison no assignment)
assert.deepEqual(scadDefines("L = 1000; B = 300; on = false;\nif (L == 2) cube(1);\n", (n) => ({ L: 2, B: 0.2, on: 1 })[n], [["L", "m"], ["B", "m"]]), ["L=2000", "B=200", "on=true"]);
// (a call's argument on a line of its own, a module's own: not the file's)
assert.deepEqual([...scadOwn("L = 1;\ncylinder(\n  h = L);\nmodule m() {\n  w = 3;\n}\n").keys()], ["L"]);
// (one after a module's `}` on its line: its own too)
assert.deepEqual([...scadOwn("module m() { w = 3; } L = 1;\n").keys()], ["L"]);
// (one indented at a line's start: its own too)
assert.deepEqual(scadDefines("  L = 1000;\n", () => 2, [["L", "m"]]), ["L=2000"]);
// (a value not worked out, not a number: left to the file's own)
assert.deepEqual(scadDefines("L = 1;\nB = 2;\n", (n) => (n === "L" ? NaN : undefined), []), []);
assert.deepEqual(scadDefines("flag = false;\n", () => NaN, []), [], "a Boolean too");
// (one in a comment none; one after a block comment on its line its own)
assert.deepEqual(scadDefines("/* B = 3; C = 4; */\n/* defaults */ L = 1000;\n", () => 2, [["L", "m"], ["B", "m"], ["C", "m"]]), ["L=2000"]);
// (a length in cm in mm too; a String "true" a string, not a Boolean)
assert.deepEqual(scadDefines("d = 0;\ns = \"\";\n", (n) => (n === "d" ? 2 : "true"), [["d", "cm"]]), ["d=20", "s=\"true\""]);
assert.deepEqual(scadDefines("a = 0;\nb = 0;\n", () => 2, [["a", "dm"], ["b", "um"]]), ["a=200", "b=0.002"]);

// (an array for a value of the file's that is none, an array's parts given a value each: the file's own;
// for one that is an array, as an array)
assert.deepEqual(scadDefines("D = 70;\nheads = [1];\n", (n) => (n === "D" ? [0.07, 0.08] : [0.01]), [["D", "m"], ["heads", "m"]]), ["heads=[10]"]);

// OpenSCAD's cube(10) without a color: six quads, a fan of two triangles each, no colors
const cube = "OFF\n8 6 0\n0 0 0 \n10 0 0 \n0 10 0 \n10 10 0 \n0 0 10 \n10 0 10 \n0 10 10 \n10 10 10 \n4 4 5 7 6\n4 2 3 1 0\n4 0 1 5 4\n4 1 3 7 5\n4 3 2 6 7\n4 2 0 4 6\n";
const c = parseOff(cube);
assert.equal(c.pos.length, 12 * 9);
assert.equal(c.col, null);
// (the fan's triangles cover the face: the top's two make its area, 100)
const area = (p: Float32Array, k: number) => { const [a, b, d] = [0, 1, 2].map((j) => [...p.slice(9 * k + 3 * j, 9 * k + 3 * j + 3)]); const u = b.map((x, i) => x - a[i]), w = d.map((x, i) => x - a[i]); return Math.hypot(u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]) / 2; };
assert.equal(area(c.pos, 0) + area(c.pos, 1), 100);
// colored triangles, as Manifold writes them: 0..255 after the corners
const tri = "OFF\n3 2 0\n0 0 0\n1 0 0\n0 1 0\n3 0 1 2 192 192 192\n3 0 2 1 0 0 0\n";
const t = parseOff(tri);
assert.deepEqual([...t.col!.slice(0, 3)].map((x) => Math.round(x * 255)), [192, 192, 192]);
assert.deepEqual([...t.col!.slice(9, 12)], [0, 0, 0]);
// a lone polyhedron()'s face as OpenSCAD writes it: an L of six corners, not convex; its triangles
// inside it (a fan from its first corner would cover its notch), each turned as it is (clockwise from +z)
const l = parseOff("OFF\n6 1 0\n0 0 0\n10 0 0\n10 2 0\n2 2 0\n2 10 0\n0 10 0\n6 5 4 3 2 1 0\n");
const turns = [0, 1, 2, 3].map((k) => { const [a, b, d] = [0, 1, 2].map((j) => [...l.pos.slice(9 * k + 3 * j, 9 * k + 3 * j + 3)]); return (b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0]); });
assert.equal(l.pos.length, 4 * 9);
assert.equal(turns.reduce((s, z) => s + Math.abs(z) / 2, 0), 36, "the L's area");
assert.ok(turns.every((z) => z < 0), `turned as the face: ${turns}`);
assert.throws(() => parseOff("solid x\n"), /not an OFF/);
// (OpenSCAD's own colors of a face given none, its preview's yellow, a cut's green: grey, none of its own)
assert.equal(parseOff("OFF\n3 1 0\n0 0 0\n1 0 0\n0 1 0\n3 0 1 2 249 215 44\n").col, null);
const own = parseOff("OFF\n4 2 0\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n3 0 1 2 157 203 81\n3 1 3 2 255 0 0\n").col!;
assert.deepEqual([...own.slice(0, 3), ...own.slice(9, 12)].map((x) => +x.toFixed(2)), [0.7, 0.7, 0.7, 1, 0, 0]);
assert.throws(() => parseOff("OFF\n"), /not an OFF/);
// (its counts after OFF on its first line)
assert.equal(parseOff(cube.replace("OFF\n", "OFF ")).pos.length, 12 * 9);

// (a part that runs on and on: it is told so, the part behind it is asked of a new worker, not failed with it)
type Fake = { onmessage?: (e: { data: unknown }) => void; postMessage(m: { id: number }): void; terminate(): void };
const workers: Fake[] = [], posts: [number, number][] = [];
let due: (() => void) | undefined;
Object.assign(globalThis, {
  Worker: class { constructor() { workers.push(this as unknown as Fake); } postMessage(m: { id: number }) { posts.push([workers.indexOf(this as unknown as Fake), m.id]); } terminate() {} },
  setTimeout: (f: () => void) => ((due = f), 1),
  clearTimeout: () => {},
});
// (`exact`: OpenSCAD itself, its worker, not the core first)
const slow = scadPart("slow", [], { exact: true }), behind = scadPart("behind", [], { exact: true });
due!();
assert.match((await slow).error ?? "", /no answer/);
assert.deepEqual(posts.map(([w]) => w), [0, 0, 1], "the one behind asked again of a new worker");
workers[1].onmessage!({ data: { id: posts[2][1], off: "OFF\n0 0 0\n" } });
assert.equal((await behind).look?.pos.length, 0);
// (no worker to be had, its constructor throwing: the part told so, not thrown at its caller)
(workers[1] as unknown as { onerror: (e: { message: string }) => void }).onerror({ message: "gone" });
Object.assign(globalThis, { Worker: class { constructor() { throw new Error("no workers here"); } } });
assert.match((await scadPart("none", [], { exact: true })).error ?? "", /OpenSCAD's worker: no workers here/);
// (the core's look: two triangles, their colours, one of none grey; its mass; what it warned of, its echoes not)
const said = new TextEncoder().encode("a.scad:1: ECHO: 1\na.scad:2: w: no such variable");
const buf = new ArrayBuffer(8 + 2 * 36 * 2 + 104 + said.length), dv = new DataView(buf);
dv.setUint32(0, 2, true);
dv.setUint8(4, 3);
new Float32Array(buf, 8, 18).set([0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 1, 0, 1, 1]);
new Float32Array(buf, 8 + 72, 18).set([1, 0, 0, 1, 0, 0, 1, 0, 0, -1, -1, -1, -1, -1, -1, -1, -1, -1]);
[2e-6, 0, 0.5, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1].forEach((x, i) => dv.setFloat64(8 + 144 + 8 * i, x, true));
new Uint8Array(buf, 8 + 144 + 104).set(said);
const core = lookOf(buf);
assert.deepEqual([core.look?.pos.length, [...(core.look?.col ?? []).slice(0, 3)], [...(core.look?.col ?? []).slice(9, 12)].map((x) => +x.toFixed(2))], [18, [1, 0, 0], [0.7, 0.7, 0.7]]);
assert.deepEqual([core.look?.mass?.volume, core.look?.mass?.cm, core.warn], [2e-6, [0, 0.5, 0], "a.scad:2: w: no such variable"]);
console.log("scad-check: ok");
