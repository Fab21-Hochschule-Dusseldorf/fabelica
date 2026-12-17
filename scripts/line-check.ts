// Self-check of the right-angled connections of src/geom.ts (squareLine, moveSegment, tidyLine, connShape):
// node scripts/line-check.ts (pnpm check runs it)
import { autoPlace, autoRoute, connShape, spread, instPins, modelicaItems, moveSegment, squareLine, symBox, tidyLine } from "../src/geom.ts";
import assert from "node:assert/strict";
import { lineLive, lineRefs } from "../src/lines.ts";
const h = (x: number, y: number) => ({ p: [x, y] as [number, number], side: "h" as const, domain: "" });
const v = (x: number, y: number) => ({ p: [x, y] as [number, number], side: "v" as const, domain: "" });
// routing: two along x across halfway (on the grid), two along y, one of each
assert.deepEqual(squareLine(h(0, 0), h(100, 48)), [[0, 0], [48, 0], [48, 48], [100, 48]]);
assert.deepEqual(squareLine(v(0, 0), v(64, 100)), [[0, 0], [0, 48], [64, 48], [64, 100]]);
assert.deepEqual(squareLine(h(0, 0), v(64, 100)), [[0, 0], [64, 0], [64, 100]]);
assert.deepEqual(squareLine(h(0, 0), h(100, 0)), [[0, 0], [100, 0]]);
// tidy: repeats and corners that are none
assert.deepEqual(tidyLine([[0, 0], [0, 0], [10, 0], [20, 0], [20, 5]]), [[0, 0], [20, 0], [20, 5]]);
// a middle segment moved: its neighbours follow
assert.deepEqual(moveSegment([[0, 0], [48, 0], [48, 48], [100, 48]], 1, [80, 10]), [[0, 0], [80, 0], [80, 48], [100, 48]]);
// an end segment: a corner left at its connector
assert.deepEqual(moveSegment([[0, 0], [48, 0], [48, 48], [100, 48]], 0, [20, -32]), [[0, 0], [0, -32], [48, -32], [48, 48], [100, 48]]);
// a straight one: a detour, both connectors kept
assert.deepEqual(moveSegment([[0, 0], [100, 0]], 0, [50, 32]), [[0, 0], [0, 32], [100, 32], [100, 0]]);
// a slanted one stays
assert.deepEqual(moveSegment([[0, 0], [100, 50]], 0, [50, 32]), [[0, 0], [100, 50]]);
// a part moved: a right-angled line stays so
const at = (pins: Record<string, ReturnType<typeof h>>) => (r: string) => pins[r] ?? null;
const c = { t: "conn" as const, a: "x.a", b: "y.b", p: [0, 0, 48, 0, 48, 48, 100, 48] };
assert.deepEqual(connShape(c, at({ "x.a": h(0, 16), "y.b": h(100, 48) })).pts, [[0, 16], [48, 16], [48, 48], [100, 48]]);
assert.deepEqual(connShape(c, at({ "x.a": h(0, 0), "y.b": h(120, 64) })).pts, [[0, 0], [48, 0], [48, 64], [120, 64]]);
// a straight one: a corner now; a slanted one: its ends follow, as before
assert.deepEqual(connShape({ ...c, p: [0, 0, 100, 0] }, at({ "x.a": h(0, 0), "y.b": h(100, 48) })).pts, [[0, 0], [48, 0], [48, 48], [100, 48]]);
assert.deepEqual(connShape({ ...c, p: [0, 0, 100, 50] }, at({ "x.a": h(0, 8), "y.b": h(100, 48) })).pts, [[0, 8], [100, 48]]);
// a running diagram's lines: a flow into b is along the line, out of a too; none, still; a Boolean; a temperature in its range
const vals = (o: Record<string, number>) => (n: string) => o[n];
assert.deepEqual(lineRefs("fluid", "v1.B", "t1.N[1]"), ["v1.B.m_flow", "t1.N[1].m_flow"]);
assert.deepEqual(lineLive("fluid", "v1.B", "t1.N[1]", vals({ "t1.N[1].m_flow": 0.4 })), { flow: 1 });
assert.deepEqual(lineLive("fluid", "v1.B", "t1.N[1]", vals({ "v1.B.m_flow": 0.4 })), { flow: -1 });
assert.deepEqual(lineLive("fluid", "a.A", "b.A", vals({ "b.A.m_flow": -1e-9 }), undefined, undefined, { fluid: 2, heat: 0 }), { flow: 0 }, "noise beside a flow of 2 kg/s");
assert.deepEqual(lineLive("fluid", "a.A", "b.A", vals({ "b.A.m_flow": 1e-8 }), undefined, undefined, { fluid: 1e-8, heat: 0 }), { flow: 0 }, "a plant standing still: its noise no flow");
assert.deepEqual(lineLive("fluid", "a.A", "b.A", vals({ "b.A.m_flow": 1e-5 }), undefined, undefined, { fluid: 1e-5, heat: 0 }), { flow: 1 });
assert.deepEqual(lineLive("fluid", "a.A", "b.A", vals({})), {});
// a branch: src.port of two lines, its m_flow their sum; the line's own end says, both shared none
const branch = vals({ "src.port.m_flow": -0.5, "p1.a.m_flow": 1, "p2.a.m_flow": -0.5 }), srcShared = (e: string) => e === "src.port";
// a connector of the model's own: its flow into the model goes from it along the line
assert.deepEqual([lineLive("fluid", "pipe.port_a", "port_a", vals({ "port_a.m_flow": 0.4 })), lineLive("fluid", "port_a", "pipe.port_a", vals({ "port_a.m_flow": 0.4 }))], [{ flow: -1 }, { flow: 1 }]);
assert.deepEqual(lineLive("fluid", "src.port", "pipes[1].port_a", vals({ "pipes[1].port_a.m_flow": 0.4 })), { flow: 1 }, "a component array's element's connector is no own one");
assert.deepEqual([lineLive("fluid", "p1.a", "src.port", branch, undefined, srcShared), lineLive("fluid", "p2.a", "src.port", branch, undefined, srcShared), lineLive("fluid", "p1.a", "src.port", branch, undefined, () => true)], [{ flow: -1 }, { flow: 1 }, {}]);
assert.deepEqual([lineLive("bool", "s.y", "n.u", vals({ "s.y": 1 })), lineLive("bool", "s.y", "n.u", vals({ "n.u": 0 })), lineLive("bool", "s.y", "n.u", vals({}))], [{ on: true }, { on: false }, {}]);
assert.deepEqual(lineLive("heat", "w.port", "r.port", vals({ "r.port.Q_flow": 50, "w.port.T": 330 }), [300, 340]), { flow: 1, heat: 0.75 });
assert.deepEqual(lineLive("heat", "w.port", "r.port", vals({ "w.port.T": 330 }), [330, 330.05]), {}, "a range of no size: no color");
console.log("line-check: ok");

// autoRoute: a line from p1's B to p2's A goes round p3, in its way, never through it
import type { Item, SymbolDef } from "../src/types.ts";
const part: SymbolDef = { name: "part", prefix: "", value: "", spice_line: "", desc: "", pins: [{ x: -80, y: 0, name: "A", domain: "fluid" }, { x: 80, y: 0, name: "B", domain: "fluid" }], shapes: [], windows: {}, mo: [{ k: "rect", p: [-80, -40, 80, 40], w: 1 }] } as unknown as SymbolDef;
const lib = { part };
const sym = (n: string, x: number, y: number): Item => ({ t: "sym", sym: "part", x, y, rot: "R0", attrs: { InstName: n } });
const diagram: Item[] = [sym("p1", 0, 0), sym("p2", 800, 0), sym("p3", 400, 0), { t: "conn", a: "p1.B", b: "p2.A", p: [] }];
const routed = autoRoute(diagram, lib);
const line = (routed[3] as Extract<Item, { t: "conn" }>).p, [bx0, by0, bx1, by1] = symBox(diagram[2] as Extract<Item, { t: "sym" }>, part);
assert.deepEqual([line.slice(0, 2), line.slice(-2)], [[80, 0], [720, 0]], "from connector to connector");
for (let k = 2; k < line.length; k += 2) {
  const [x0, y0, x1, y1] = [line[k - 2], line[k - 1], line[k], line[k + 1]];
  assert.ok(x0 === x1 || y0 === y1, "right-angled");
  const inside = Math.max(x0, x1) > bx0 && Math.min(x0, x1) < bx1 && Math.max(y0, y1) > by0 && Math.min(y0, y1) < by1;
  assert.ok(!inside, `not through p3: ${line}`);
}
// autoPlace: two parts on top of each other moved apart
const apart = autoPlace([sym("p1", 0, 0), sym("p2", 16, 0), { t: "conn", a: "p1.B", b: "p2.A", p: [] }], lib);
const [b1, b2] = [apart[0], apart[1]].map((it) => symBox(it as Extract<Item, { t: "sym" }>, part));
assert.ok(b2[0] - b1[2] >= 48 || b1[0] - b2[2] >= 48 || b2[1] - b1[3] >= 48 || b1[1] - b2[3] >= 48, "apart, with room for lines");
// a class placed with the prefixes it asks for, `inner` of a World: a component, not an LTspice part pasted in
const world: Item = { t: "sym", sym: "Modelica.Mechanics.MultiBody.World", x: 0, y: 0, rot: "R0", attrs: { InstName: "world", Prefixes: "inner" } };
assert.equal(modelicaItems([], [world], {}).length, 1, "a World placed as inner stays");
// a conditional connector its class leaves out (a Prismatic's `axis if useAxisFlange`): there where the part sets it
const prismatic = { name: "p", prefix: "", value: "", spice_line: "", desc: "", pins: [{ x: -100, y: 0, name: "frame_a" }], shapes: [], windows: {}, pin_labels: false, params: [["useAxisFlange", "false", ""]], cond_pins: [{ x: 0, y: 40, name: "axis", cond: "useAxisFlange" }] } as unknown as SymbolDef;
const slide = (mods: string) => ({ t: "sym", sym: "p", x: 0, y: 0, rot: "R0", attrs: { InstName: "slide", Modifiers: mods } }) as Extract<Item, { t: "sym" }>;
assert.deepEqual([slide(""), slide("useAxisFlange = true")].map((it) => instPins(it, prismatic).map((p) => p.name)), [["frame_a"], ["frame_a", "axis"]]);
// spread: parts of no placement, a and b connected, c not: a and b end closer to each other than to c,
// an array's element counted as its array; a placed part stays
const un = (n: string, x: number) => ({ t: "sym" as const, sym: "P", x, y: 0, rot: "R0", attrs: { InstName: n, Unplaced: "1" } });
const sp = spread([un("a", 0), un("c", 400), un("b", 800), { t: "sym", sym: "P", x: 5, y: 5, rot: "R0", attrs: { InstName: "fixed" } }, { t: "conn", a: "a.p", b: "b[2].p", p: [] }]);
const P = (n: string) => sp.find((it) => it.t === "sym" && it.attrs.InstName === n) as { x: number; y: number };
const dist = (u: { x: number; y: number }, w: { x: number; y: number }) => Math.hypot(u.x - w.x, u.y - w.y);
assert.ok(dist(P("a"), P("b")) < dist(P("a"), P("c")) && dist(P("a"), P("b")) < dist(P("b"), P("c")), JSON.stringify(sp));
assert.deepEqual([P("fixed").x, P("fixed").y], [5, 5]);
console.log("line-check: autoRoute, autoPlace, spread ok");
