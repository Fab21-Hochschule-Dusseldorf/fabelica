// Self-check of src/frames.ts (the 3D view's bodies and their places): node scripts/frames-check.ts (pnpm check runs it)
import assert from "node:assert/strict";
import { autoView, bodies, dxfFaces, lookScad, withStart, mslKind, mslMatrix, mslShapeNames, mslShapes, declWith, elementsOf, fitDistance, inside, lookOf, massOf, niceSize, partsOf, place, poseNames, scaled, topOf, withMass, withMod } from "../src/frames.ts";
import { parseOff } from "../src/scad.ts";
import { evalMo, parseMo } from "../src/moexpr.ts";
import { fixedFrame, mountOf, movingWith, placedAt, startFault, TRANSLATION, vecOf } from "../src/place3d.ts";
import type { Item } from "../src/types.ts";
import { frameTimes, nodeNames, stlGeometry } from "../src/export3d.ts";

const pose = (b: string, to = false) => [`${b}.r_0[1]`, ...[1, 2, 3].map((k) => `${b}.frame_a.r_0[${k}]`), ...[1, 2, 3].flatMap((i) => [1, 2, 3].map((j) => `${b}.frame_a.R.T[${i},${j}]`)), ...(to ? [1, 2, 3].map((k) => `${b}.frame_b.r_0[${k}]`) : [])];
// (RobotR3's names as a run has them: a BodyShape and its inner Body, a joint, a body without frame_b)
const names = [...pose("m.b1", true), ...pose("m.b1.body"), "m.r1.frame_a.r_0[1]", "m.r1.frame_a.R.T[1,1]", ...pose("m.load"), "m.load.frame_b.r_0[2]", "m.world.frame_b.r_0[1]"];
assert.deepEqual(bodies(names), [{ name: "m.b1", to: true }, { name: "m.load", to: false }], "outermost bodies only, no joint; a link where frame_b.r_0[1] is there");
assert.equal(poseNames({ name: "m.b1", to: true }).length, 15);
assert.equal(poseNames({ name: "m.load", to: false }).length, 12);

const at = (m: number[], v: number[]) => [0, 1, 2].map((i) => m[i] * v[0] + m[4 + i] * v[1] + m[8 + i] * v[2] + m[12 + i]);
const near = (a: number[], b: number[], what: string) => assert.ok(a.every((v, i) => Math.abs(v - b[i]) < 1e-12), `${what}: ${a} against ${b}`);
const I = [1, 0, 0, 0, 1, 0, 0, 0, 1], c = Math.cos(Math.PI / 2), s = Math.sin(Math.PI / 2);
// a link along x: from frame_a's origin to frame_b's, w across
near(at(place([0, 0, 0, ...I, 1, 0, 0], 0.1), [-0.5, 0, 0]), [0, 0, 0], "a link starts at frame_a");
near(at(place([0, 0, 0, ...I, 1, 0, 0], 0.1), [0.5, 0.5, 0.5]), [1, 0.05, 0.05], "and ends at frame_b, w thick");
// frame_a turned 90° about x (R.T: the world into frame_a): its y is the world's z, the link turns with it
near(at(place([0, 0, 0, 1, 0, 0, 0, c, s, 0, -s, c, 1, 0, 0], 0.1), [0, 0.5, 0]), [0.5, 0, 0.05], "turned about its length as frame_a is");
// no frame_b: a cube of w at frame_a, frame_a's axes
near(at(place([2, 3, 4, ...I], 0.2), [0.5, 0.5, 0.5]), [2.1, 3.1, 4.1], "a body without frame_b: a cube at frame_a");
// a link along frame_a's y: across it frame_a's z, still a right-handed frame
const m = place([0, 0, 0, ...I, 0, 2, 0], 0.1), col = (k: number) => m.slice(4 * k, 4 * k + 3);
near(at(m, [0.5, 0, 0]), [0, 2, 0], "a link along y ends at frame_b");
const [x, y, z] = [col(0), col(1), col(2)].map((v) => v.map((e) => e / Math.hypot(...v)));
near([x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]], z, "right-handed");
near([y[0] * x[0] + y[1] * x[1] + y[2] * x[2]], [0], "across its length");

// a part's look as the run goes: a bottle's liquid scaled to its level, drawn while on a belt and not empty
const dyn = { scale: parseMo("{1, 1, level}"), opacity: parseMo("0.35"), visible: parseMo("active > 0.5 and level > 0.005") };
const look = (level: number, active: number) => lookOf({ dyn, stat: {} }, { level, active });
assert.deepEqual(look(0.6, 1), { scale: [1, 1, 0.6], opacity: 0.35, visible: true, color: undefined, range: undefined });
assert.equal(look(0, 1).visible, false, "empty: not drawn");
assert.equal(look(0.6, 0).visible, false, "off the belts: not drawn");
// (the run's time, an array's element as the run has them)
assert.equal(lookOf({ dyn: { visible: parseMo("time > 5") }, stat: {} }, { time: 6 }).visible, true);
assert.deepEqual(lookOf({ dyn: { scale: parseMo("{1, 1, h[2]}") }, stat: {} }, { h: [0.2, 0.7] }).scale, [1, 1, 0.7]);
// (a parameter it names: worked out before the run; a variable the run has no value of: as made)
assert.deepEqual(lookOf({ dyn: { scale: parseMo("{k, 1, 1}") }, stat: { k: 2 } }, {}).scale, [2, 1, 1]);
// (a colour: `{r, g, b}` as written; a number on the scale over its colorRange, blue to red, its ends held; none to work out: none)
assert.deepEqual(lookOf({ dyn: { color: parseMo("{255, 128, 0}") }, stat: {} }, {}).color, [255, 128, 0]);
assert.deepEqual(lookOf({ dyn: { color: parseMo("T"), colorRange: parseMo("{20, 80}") }, stat: {} }, { T: 20 }).color, [59, 76, 192]);
assert.deepEqual(lookOf({ dyn: { color: parseMo("T"), colorRange: parseMo("{20, 80}") }, stat: {} }, { T: 50 }).color, [221, 221, 221]);
assert.deepEqual(lookOf({ dyn: { color: parseMo("T"), colorRange: parseMo("{lo, hi}") }, stat: { lo: 20, hi: 80 } }, { T: 95 }).color, [180, 4, 38]);
assert.deepEqual(lookOf({ dyn: { color: parseMo("T"), colorRange: parseMo("{20, 80}") }, stat: {} }, { T: 50 }).range, [20, 80]);
assert.deepEqual(lookOf({ dyn: { color: parseMo("k") }, stat: {} }, { k: 0.25 }).color, [140, 149, 207]);
assert.equal(lookOf({ dyn: { color: parseMo("T") }, stat: {} }, {}).color, undefined);
assert.equal(lookOf({ dyn: { color: parseMo("{255, 128, 0}") }, stat: {} }, {}).range, undefined);
assert.equal(lookOf({ dyn: { visible: parseMo("active > 0.5") }, stat: {} }, {}).visible, undefined);
// (a part off by a Boolean parameter of its class, a Conveyor's Show3D: 1 or 0 as the run gives it)
assert.equal(lookOf({ dyn: { visible: parseMo("Show3D") }, stat: { Show3D: 0 } }, {}).visible, false);
assert.equal(lookOf({ dyn: { visible: parseMo("Show3D") }, stat: { Show3D: 1 } }, {}).visible, true);
// scaled along the part's own axes: a frame turned 90° about z (its x the world's y), its z halved
const turned = scaled(place([1, 2, 3, 0, 1, 0, -1, 0, 0, 0, 0, 1], 0.001), [1, 1, 0.5]);
near(at(turned, [0, 0, 100]), [1, 2, 3.05], "its own z halved");
near(at(turned, [100, 0, 0]), [1, 2.1, 3], "its own x along the world's y, as it was");


// a part's elements the run has its frame of: an array's, an array's in an array's, none of another name
const run = ["bottle[1].pose.r_0[1]", "bottle[12].pose.r_0[1]", "bottleX[1].pose.r_0[1]", "line[2].cyl[1].rod.frame_a.r_0[1]", "main.frame_a.r_0[1]", "empty.x", "line[1].cyl[1].y"];
assert.deepEqual(elementsOf("bottle[]", "pose", run), { each: ["bottle[1]", "bottle[12]"], any: true });
assert.deepEqual(elementsOf("line[].cyl[]", "rod.frame_a", run).each, ["line[2].cyl[1]"]);
assert.deepEqual(elementsOf("main", "frame_a", run), { each: ["main"], any: true });
// (a frame misnamed: nothing of it, though the part is there; a part of no elements: nothing at all)
assert.deepEqual(elementsOf("main", "frame_b", run), { each: [], any: true });
assert.deepEqual(elementsOf("none[]", "pose", run), { each: [], any: false });

// a mesh's mass properties: a box of a × b × c mm from (x0, y0, z0), as OpenSCAD's cube() makes it
const box = (a: number, b: number, c: number, o = [0, 0, 0], inside = false) => {
  const v = [[0, 0, 0], [a, 0, 0], [0, b, 0], [a, b, 0], [0, 0, c], [a, 0, c], [0, b, c], [a, b, c]].map((p) => p.map((x, k) => x + o[k]));
  const f = ["4 4 5 7 6", "4 2 3 1 0", "4 0 1 5 4", "4 1 3 7 5", "4 3 2 6 7", "4 2 0 4 6"].map((l) => (inside ? l.split(" ").slice(0, 1).concat(l.split(" ").slice(1).reverse()).join(" ") : l));
  return parseOff(`OFF\n8 6 0\n${v.map((p) => p.join(" ")).join("\n")}\n${f.join("\n")}\n`).pos;
};
const close = (x: number, y: number, what: string) => assert.ok(Math.abs(x - y) <= 1e-9 * Math.max(1, Math.abs(y)), `${what}: ${x} against ${y}`);
// (a 10 mm cube at the origin: 1e-6 m3, its centre at 5 mm, J_11 = V (b² + c²)/12, none off the diagonal)
const k = massOf(box(10, 10, 10));
close(k.volume, 1e-6, "volume"); k.cm.forEach((x) => close(x, 0.005, "centre")); close(k.J[0][0], (1e-6 * (1e-4 + 1e-4)) / 12, "J_11"); close(k.J[1][0], 0, "J_21");
// (a box of 40 × 20 × 10 mm away from the origin: its own axes' inertias, its centre where it is)
const q = massOf(box(40, 20, 10, [100, -50, 30])), V = 8e-6;
close(q.volume, V, "volume"); [0.12, -0.04, 0.035].forEach((x, i) => close(q.cm[i], x, "centre"));
// (against its largest: what is off the diagonal is the parallel axes' subtraction's rounding, 1e-13 of it)
const big = (V * (0.04 ** 2 + 0.02 ** 2)) / 12;
[[0.02 ** 2 + 0.01 ** 2, 0, 0], [0, 0.04 ** 2 + 0.01 ** 2, 0], [0, 0, 0.04 ** 2 + 0.02 ** 2]].forEach((r, i) => r.forEach((x, j) => assert.ok(Math.abs(q.J[i][j] - (V * x) / 12) <= 1e-9 * big, `J_${i + 1}${j + 1}: ${q.J[i][j]}`)));
// (turned inside out: the same)
assert.deepEqual(massOf(box(40, 20, 10, [100, -50, 30], true)).cm.map((x) => +x.toFixed(9)), q.cm.map((x) => +x.toFixed(9)));

// a part's modifiers with its Body's mass properties: one of before replaced, the others kept, noise 0
const inertia = [[1.5e-4, 2e-21, 0], [2e-21, 3.25e-4, 0], [0, 0, 4e-4]];
assert.equal(withMass("stroke = 0.3, rod(m = 1, r_CM = {0, 0, 0}), D = 0.032", "rod", 0.23567, [0.12, 1e-15, 0], inertia),
  "stroke = 0.3, D = 0.032, rod(m = 0.2357, r_CM = {0.12, 0, 0}, I_11 = 0.00015, I_22 = 0.000325, I_33 = 0.0004, I_21 = 0, I_31 = 0, I_32 = 0)");
assert.equal(withMass("", "rod", 2, [0, 0, 0.5], inertia).startsWith("rod(m = 2, r_CM = {0, 0, 0.5}"), true);
// what a click in 3D selects in the diagram, the part it is in; what a selected part tints, all inside it
assert.deepEqual(["station.lift", "bottle[3]", "gripper", "robot.b1.frame_a"].map(topOf), ["station", "bottle", "gripper", "robot"]);
assert.deepEqual([inside("station.lift", "station"), inside("bottle[3]", "bottle"), inside("lift", "lift"), inside("lift2", "lift"), inside("station", "station.lift")], [true, true, true, false, false]);
// a mass into the model where the part is: inside a part (`station(lift(rod(…)))`), `each` in an array's, one
// of before replaced; a name that only begins alike another's
const rod = "rod(m = 0.2)";
assert.equal(withMod("len = 1, lift(Stroke = 0.1, rod(m = 1))", partsOf("station.lift"), "rod", rod), "len = 1, lift(Stroke = 0.1, rod(m = 0.2))");
assert.equal(withMod("", partsOf("station.lift"), "rod", rod), "lift(rod(m = 0.2))");
assert.equal(withMod("", partsOf("station.cells[].lift"), "rod", rod), "cells(each lift(rod(m = 0.2)))");
assert.equal(withMod("r = feed.r, each mEmpty = 0.35", partsOf("bottle[]"), "mEmpty", "mEmpty = 0.285"), "r = feed.r, each mEmpty = 0.285");
assert.equal(withMod("rodOut = 1", partsOf("lift"), "rod", rod), "rodOut = 1, rod(m = 0.2)");
assert.equal(withMod("final rod(animation = false)", partsOf("lift"), "rod", rod), "final rod(animation = false, m = 0.2)");
assert.equal(withMod("redeclare Cyl lift(Stroke = 1)", partsOf("station.lift"), "rod", rod), "redeclare Cyl lift(Stroke = 1, rod(m = 0.2))");
assert.equal(withMod('V(displayUnit = "l") = 0.001', partsOf("bottle"), "V", "V = 0.0007"), 'V(displayUnit = "l") = 0.0007');
assert.equal(withMod("Stroke = 100, rod.m = 0.3, rod.k = 1", partsOf("lift"), "rod", rod), "Stroke = 100, rod(k = 1, m = 0.2)");
assert.equal(withMod("lift.rod.animation = false", partsOf("station.lift"), "rod", rod), "lift(rod(animation = false, m = 0.2))");
assert.equal(withMod("lift.rod(animation = false), k = 1", partsOf("station.lift"), "rod", rod), "k = 1, lift(rod(animation = false, m = 0.2))");
assert.equal(declWith("  Bottle[N] bottle(r = 1);", "bottle", (m) => `${m}, V = 2`), "  Bottle[N] bottle(r = 1, V = 2);");
assert.equal(declWith("  Bottle a, bottle;", "bottle", () => "V = 2"), "  Bottle a, bottle(V = 2);");
assert.equal(declWith("  Bottle bottle[N]\n    (r = feed.r) annotation(x);", "bottle", (m) => `${m}, each V = 1`), "  Bottle bottle[N]\n    (r = feed.r, each V = 1) annotation(x);");
assert.deepEqual(withStart(['phi(displayUnit = "deg)")'], "phi", "0.1"), ['phi(start = 0.1, displayUnit = "deg)", fixed = true)']);
// (a Body's other modifiers kept, those set over theirs)
assert.equal(withMod("Stroke = 100, rod(animation = false, m = 1, r_0(start = {0, 0, 0.5}))", partsOf("lift"), "rod", rod), "Stroke = 100, rod(animation = false, r_0(start = {0, 0, 0.5}), m = 0.2)");
// (an array's declaration, not drawn in the diagram: its text; an equation that names it is none)
const decl = '  Bottle bottle[N](r = feed.r, level = feed.level) "Bottles (x)" annotation(Placement(transformation(extent = {{-6, -10}, {6, 10}})));';
assert.equal(declWith(decl, "bottle", (m) => withMod(m, partsOf("bottle[]"), "V", "V = 0.000454")), '  Bottle bottle[N](r = feed.r, level = feed.level, each V = 0.000454) "Bottles (x)" annotation(Placement(transformation(extent = {{-6, -10}, {6, 10}})));');
assert.equal(declWith("  Bottle bottle[3] annotation(x);", "bottle", () => "each V = 1"), "  Bottle bottle[3](each V = 1) annotation(x);");
assert.deepEqual([declWith("  x = bottle[1].V;", "bottle", () => "z"), declWith("  connect(bottle[1].a, b);", "bottle", () => "z")], [null, null]);
// the view none chose: a pendulum on its rail (y up: thin along z) from the front; a station from a corner
assert.equal(autoView([1.88, 0.7, 0.16], false), "front");
assert.equal(autoView([0.66, 1.3, 0.5], true), "iso");
assert.equal(autoView([0.1, 0.5, 1.2], false), "side");
// a cube of 2 seen from the front (y up, 90° high, square): its near face (1 in front of its centre) and 1 to its edges, a tenth more
assert.ok(Math.abs(fitDistance([-1, -1, -1], [1, 1, 1], [0, 0, 1], [0, 1, 0], 90, 1) - 2.2) < 1e-9);
// (wider than high: the width decides, a wide window nearer)
assert.ok(fitDistance([-2, -0.1, -0.1], [2, 0.1, 0.1], [0, 0, 1], [0, 1, 0], 40, 2) < fitDistance([-2, -0.1, -0.1], [2, 0.1, 0.1], [0, 0, 1], [0, 1, 0], 40, 1));
assert.deepEqual([0.3, 1, 1.7, 2.6, 7, 13].map(niceSize), [0.5, 1, 2, 5, 10, 20]);
// MultiBody's own looks: found by their variables (not the World's); a cylinder from its frame along its length
// direction (frame turned 90° about z: its x the world's y), its width across it, 1 m up from r_shape
const shapeVars = (s: string) => mslShapeNames(s);
assert.deepEqual(mslShapes([...shapeVars("pend.cylinder"), ...shapeVars("pend.sphere"), ...shapeVars("slide.box"), ...shapeVars("world.x_arrowLine")]).map((x) => [x.name, x.kind]), [["pend.cylinder", "cylinder"], ["pend.sphere", "sphere"], ["slide.box", "box"]]);
// (a BodyShape's sphere, `shape2`; a BodyBox's box, its frameTranslation's shape; a BodyCylinder's a pipe, of no hole here: drawn whole)
const MB = "Modelica.Mechanics.MultiBody.";
const diagram: Record<string, { cls: string; mods: string }> = {
  box: { cls: `${MB}Parts.BodyBox`, mods: "r = {1, 0, 0}" }, cyl: { cls: `${MB}Parts.BodyCylinder`, mods: "" },
  tip: { cls: `${MB}Visualizers.FixedShape`, mods: 'shapeType = "cone", length = 0.2, extra = 0.25' },
  tube: { cls: `${MB}Parts.BodyShape`, mods: 'r = {0.5, 0, 0}, shapeType="pipe", extra=0.8' },
  cad: { cls: `${MB}Visualizers.FixedShape`, mods: 'shapeType = "modelica://MyLib/Resources/piston.stl"' },
  plain: { cls: `${MB}Visualizers.FixedShape`, mods: "length = 0.1" },
  coil: { cls: `${MB}Forces.Spring`, mods: "c = 100, numberOfWindings = 8" },
};
const part = (n: string) => diagram[n];
assert.deepEqual(mslShapes([...shapeVars("arm.shape1"), ...shapeVars("arm.shape2"), ...shapeVars("box.frameTranslation.shape"), ...shapeVars("cyl.frameTranslation.shape")], part).map((x) => x.kind), ["cylinder", "sphere", "box", "pipe"]);
// a shapeType and extra the diagram's part sets; its class's default; an external file; a Spring's coil, its windings; a FixedFrame's arrows
assert.deepEqual(["tip.vis", "tube.shape1", "tube.shape2", "plain.vis", "coil.lineForce.lineShape", "frame.x_arrowHead", "frame.x_arrowLine", "a.b.lineForce.lineShape"].map((n) => ((k) => [k.kind, k.extra])(mslKind(n, part))),
  [["cone", 0.25], ["pipe", 0.8], ["sphere", 0], ["box", 0], ["spring", 8], ["cone", 0], ["cylinder", 0], ["spring", 5]]);
assert.deepEqual(mslKind("cad.vis", part), { kind: "file", extra: 0, file: "modelica://MyLib/Resources/piston.stl" });
assert.deepEqual(mslKind("old.vis", () => ({ cls: `${MB}Visualizers.FixedShape`, mods: 'shapeType = "1"' })), { kind: "cylinder", extra: 0, unknown: "1" }, "a shapeType not drawn: a cylinder stands in, said");
// a material flow's Fixture: its File its look, as it is; none written as a String: a box stands in, said
assert.deepEqual(mslKind("wheel.look.vis", () => ({ cls: "Fabelica.Handling.Fixture", mods: 'File = "modelica://B1/Resources/wheel.stl"' })), { kind: "file", extra: 0, file: "modelica://B1/Resources/wheel.stl" });
assert.deepEqual(mslKind("wheel.look.vis", () => ({ cls: "Fabelica.Handling.Fixture", mods: "File = name" })), { kind: "box", extra: 0, unknown: "name" });
assert.deepEqual(mslKind("chute.look.vis", () => ({ cls: "Fabelica.Handling.Fixture", mods: 'File = "chute.stl"' })), { kind: "file", extra: 0, file: "chute.stl" }, "a file beside the diagram");
// (a shape inside a part of the model's own class, `station.looks.panel.vis`: as the deepest part known says, the
// run's MultiBody shapes inside its parts; the station `station` itself is no shape, an array's element its own)
{
  const nested: Record<string, { cls: string; mods: string }> = { station: { cls: "Hall.Station", mods: "" }, "station.looks.panel": { cls: `${MB}Visualizers.FixedShape`, mods: 'shapeType = "box"' }, "station.looks.funnel": { cls: `${MB}Visualizers.FixedShape`, mods: 'shapeType = "cone", extra = 0.3' }, "station.looks.marks[2]": { cls: `${MB}Visualizers.FixedShape`, mods: 'shapeType = "sphere"' } };
  assert.deepEqual(["station.looks.panel.vis", "station.looks.funnel.vis", "station.looks.marks[2].vis", "station.looks.other.vis"].map((n) => ((k) => [k.kind, k.extra])(mslKind(n, (i) => nested[i]))), [["box", 0], ["cone", 0.3], ["sphere", 0], ["cylinder", 0]]);
}
// a file sized by its length, width and height where extra = 1 (MSL's); a number set by an expression not read; an array's element's part;
// a BodyCylinder's pipe, its hole innerDiameter of its diameter; a Spring's mass a sphere
const more: Record<string, { cls: string; mods: string }> = {
  piston: { cls: `${MB}Parts.BodyShape`, mods: 'shapeType = "modelica://MyLib/piston.dxf", extra = 1, length = 0.08' },
  ratio: { cls: `${MB}Parts.BodyShape`, mods: 'shapeType = "pipe", extra = 0.5*k' },
  tips: { cls: `${MB}Visualizers.FixedShape`, mods: 'shapeType = "cone"' },
  rod: { cls: `${MB}Parts.BodyCylinder`, mods: "r = {1, 0, 0}, diameter = 0.1, innerDiameter = 0.08" },
  coil2: { cls: `${MB}Forces.Spring`, mods: "c = 10, numberOfWindings = 2*n" },
};
assert.deepEqual(["piston.shape1", "ratio.shape1", "tips[2].vis", "rod.frameTranslation.shape", "coil2.lineForce.massShape", "coil2.lineForce.lineShape"].map((n) => ((k) => [k.kind, k.extra])(mslKind(n, (i) => more[i]))),
  [["file", 1], ["pipe", 0], ["cone", 0], ["pipe", 0], ["sphere", 0], ["spring", 5]]);
assert.equal(mslKind("rod.frameTranslation.shape", (i) => more[i]).inner, 0.08, "a BodyCylinder's hole in metres: its share of the run's width");
assert.deepEqual(mslKind("sd.shape", () => ({ cls: `${MB}Forces.SpringDamperParallel`, mods: "c = 1, d = 1, numberOfWindings = 4" })), { kind: "spring", extra: 4 });
assert.deepEqual([mslKind("ss.shape", () => ({ cls: `${MB}Forces.SpringDamperSeries`, mods: "" })).kind, mslKind("ground.shape", () => ({ cls: `${MB}Parts.Fixed`, mods: 'shapeType = "box"' })).kind], ["spring", "box"]);
assert.deepEqual(mslKind("v.vis", () => ({ cls: `${MB}Visualizers.FixedShape`, mods: "shapeType = partShape, length = 1" })), { kind: "box", extra: 0, unknown: "partShape" }, "a shapeType set by an expression: its default, said");
// (a DXF's blocks not read: only its ENTITIES section's faces)
assert.equal(dxfFaces(["0", "SECTION", "2", "BLOCKS", "0", "3DFACE", "10", "9", "20", "9", "30", "9", "11", "8", "21", "9", "31", "9", "12", "9", "22", "8", "32", "9", "0", "ENDSEC", "0", "EOF"].join("\n")).length, 0);
// a DXF file's 3DFACEs: a triangle (its fourth corner its third) and a quad, as two triangles; other entities not
const dxf = ["0", "SECTION", "2", "ENTITIES", "0", "3DFACE", "8", "0", "10", "0", "20", "0", "30", "0", "11", "1", "21", "0", "31", "0", "12", "0", "22", "1", "32", "0", "13", "0", "23", "1", "33", "0",
  "0", "LINE", "10", "5", "20", "5", "30", "5", "11", "6", "21", "6", "31", "6",
  "0", "3DFACE", "10", "0", "20", "0", "30", "1", "11", "1", "21", "0", "31", "1", "12", "1", "22", "1", "32", "1", "13", "0", "23", "1", "33", "1", "0", "ENDSEC", "0", "EOF"].join("\r\n");
assert.deepEqual([...dxfFaces(dxf)], [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 1, 1, 1, 1, 0, 0, 1, 1, 1, 1, 0, 1, 1]);
const rot = [0, 1, 0, -1, 0, 0, 0, 0, 1]; // (R.T: the world's y is the frame's x)
const sm = mslMatrix([1, 2, 3, ...rot, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0.5, 0.02, 0.03, 255, 0, 0]);
assert.deepEqual([sm.slice(0, 3), sm.slice(4, 7), sm.slice(12, 15)].map((x) => x.map((c) => +c.toFixed(9))), [[0, 0.5, 0], [-0.02, 0, 0], [1, 2, 4]]);
// a model's own look made of its MultiBody looks: a pendulum's rod, 0.5 m up its frame's y, its width along x (so its height along -z, right-handed), at its frame (1 m along x)
const rodShape = [1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0.5, 0.02, 0.02, 0, 0, 255];
const scadText = lookScad("Pendulum", [{ frame: "pendulum.frame_a", pose: [1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1], shapes: [{ kind: "cylinder", v: rodShape }] }]);
assert.ok(scadText.includes('part = "pendulum.frame_a";') && scadText.includes('if (part == "pendulum.frame_a") {'), scadText);
assert.ok(scadText.includes('color([0, 0, 1]) multmatrix([[0, 20, 0, 0], [500, 0, 0, 0], [0, 0, -20, 0], [0, 0, 0, 1]]) unit("cylinder");'), scadText);
assert.deepEqual(elementsOf("", "pendulum.frame_a", ["pendulum.frame_a.r_0[1]"]), { each: [""], any: true });
// a start value set where the variable has a modifier: its other arguments kept, fixed added only if it says none;
// emptied: its start out (a modifier of start and fixed alone, gone)
assert.deepEqual(withStart(["k = 2", "w(start = 0, fixed = false, stateSelect = StateSelect.always)"], "w", "1"), ["k = 2", "w(start = 1, fixed = false, stateSelect = StateSelect.always)"]);
assert.deepEqual(withStart(["phi(displayUnit = \"deg\")"], "phi", "0.3"), ["phi(start = 0.3, displayUnit = \"deg\", fixed = true)"]);
assert.deepEqual(withStart(["phi(start = 0.3, fixed = true)", "k = 1"], "phi", ""), ["k = 1"]);
assert.deepEqual(withStart(["phi(start = 0.3, nominal = 2)"], "phi", ""), ["phi(nominal = 2)"]);
// (what binds it kept: `= 1` after its parenthesis, one in it too)
assert.deepEqual(withStart(["phi(start = 0.3) = 1"], "phi", "0.5"), ["phi(start = 0.5, fixed = true) = 1"]);
assert.deepEqual(withStart(["phi(start = 0.3, fixed = true) = f(2)"], "phi", ""), ["phi = f(2)"]);
// (bound without one, each element's: that one set, not a second)
assert.deepEqual(withStart(["phi = 0.2"], "phi", "0.3"), ["phi(start = 0.3, fixed = true) = 0.2"]);
assert.deepEqual(withStart(["phi = f(2)"], "phi", "0.3"), ["phi(start = 0.3, fixed = true) = f(2)"]);
assert.deepEqual(withStart(["each phi(start = 0)"], "phi", "1"), ["each phi(start = 1, fixed = true)"]);
// (dotted: in its own, not a second of it)
assert.deepEqual(withStart(["phi.start = 0.3"], "phi", "0.5"), ["phi(start = 0.5, fixed = true)"]);
assert.deepEqual(withStart(["phi = 0.2", "phi.fixed = false"], "phi", "1"), ["phi(start = 1, fixed = false) = 0.2"]);
assert.deepEqual(withStart(["each phi(start = 0.1)", "phi.fixed = true"], "phi", "0.3"), ["each phi(start = 0.3, fixed = true)"]);
assert.deepEqual(withStart([], "phi", "0.1"), ["phi(start = 0.1, fixed = true)"]);
// (no name: no declaration of it, not the model's header line)
assert.equal(declWith("model Pendulum", "", () => "x"), null);
// (on any line of a chunk, before its equations; a statement's word no type; a string's parenthesis none)
assert.equal(declWith("model M\n  parameter Real L = 1;\n  inner Modelica.Mechanics.MultiBody.World world;\nequation\n  when world.x then", "world", () => "n = {0, 0, -1}"), "model M\n  parameter Real L = 1;\n  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});\nequation\n  when world.x then");
assert.deepEqual([declWith("  when bottle.x then", "bottle", () => "z"), declWith("model M\nequation\n  Real bottle;", "bottle", () => "z")], [null, null]);
assert.equal(declWith('  Bottle bottle(label = "a)") "x (y)";', "bottle", (m) => `${m}, V = 1`), '  Bottle bottle(label = "a)", V = 1) "x (y)";');

// place3d: a part moved in 3D by the FixedTranslation that holds it, one put between where none does
{
  const sym = (n: string, c: string, mods = ""): Item => ({ t: "sym", sym: c, x: 0, y: 0, rot: "R0", attrs: { InstName: n, Modifiers: mods } });
  const conn = (a: string, b: string): Item => ({ t: "conn", a, b, p: [] });
  const items = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("axis", "Fabelica.Handling.LinearAxis"), sym("ft", TRANSLATION, "r = {0.1, 0, 0}, animation = false"), sym("table", "Fabelica.Handling.RotaryTable"), sym("ctl", "Modelica.Blocks.Sources.Constant"),
    conn("world.frame_b", "axis.frame_a"), conn("axis.frame_b", "ft.frame_a"), conn("ft.frame_b", "table.frame_a"), conn("ctl.y", "axis.Target")];
  assert.deepEqual(mountOf(items, "table"), { by: 2, r: [0.1, 0, 0], frame: "ft.frame_a", holder: "ft" }, "the table by ft's r");
  const moved = placedAt(items, "table", [0.2, 0.05, 0], {}) as Item[];
  assert.equal((moved[2] as Extract<Item, { t: "sym" }>).attrs.Modifiers, "r = {0.2, 0.05, 0}, animation = false", "ft's r set, its other modifiers kept");
  assert.deepEqual(mountOf(items, "axis"), { on: 5, frame: "world.frame_b", holder: "world" }, "the axis on the world straight");
  const put = placedAt(items, "axis", [0, 0.3, 0], {}) as Item[];
  assert.ok(put.some((x) => x.t === "sym" && x.attrs.InstName === "at_axis" && x.sym === TRANSLATION && x.attrs.Modifiers === "r = {0, 0.3, 0}, animation = false"), "one put between, at_axis");
  assert.ok(!put.some((x) => x.t === "conn" && x.a === "world.frame_b" && x.b === "axis.frame_a"), "its connection to the world replaced");
  assert.ok(put.some((x) => x.t === "conn" && x.a === "world.frame_b" && x.b === "at_axis.frame_a") && put.some((x) => x.t === "conn" && x.a === "at_axis.frame_b" && x.b === "axis.frame_a"), "by two through at_axis");
  assert.deepEqual([...movingWith(items, "axis", mountOf(items, "axis") as never)].sort(), ["axis", "ft", "table"], "moved along: what hangs on it by frames, not by a signal, not the World");
  assert.deepEqual([...movingWith(items, "table", mountOf(items, "table") as never)], ["table"], "not its holder");
  const two = [...items, sym("grip", "Fabelica.Handling.Gripper"), conn("ft.frame_b", "grip.frame_a")];
  assert.deepEqual([...movingWith(two, "table", mountOf(two, "table") as never)].sort(), ["grip", "table"], "by ft's r: all on its frame_b, the gripper too");
  assert.ok("why" in mountOf([sym("b", "Modelica.Mechanics.MultiBody.Parts.Body")], "b"), "on nothing: not moved by hand");
  assert.ok("why" in mountOf(items.map((x) => (x.t === "sym" && x.attrs.InstName === "ft" ? { ...x, attrs: { ...x.attrs, Modifiers: "r = {L, 0, 0}" } } : x)), "table"), "r an expression: not moved by hand");
  assert.deepEqual(vecOf("each r = {1, -2e-3, 0}, animation = false", "r"), [1, -0.002, 0]);
  assert.equal(vecOf("r = {0.1, , 0}", "r"), null, "an element left out: not three numbers");
  // (a FixedTranslation held at its frame_b by another part, nothing on its frame_a: it holds nothing)
  const back = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("ft", TRANSLATION, "r = {0.1, 0, 0}"), sym("table", "T"), sym("grip", "G"), conn("ft.frame_b", "table.frame_a"), conn("ft.frame_b", "grip.frame_a"), conn("world.frame_b", "grip.frame_b")];
  assert.ok("why" in mountOf(back, "table"), "ft held at its frame_b: not the table's holder");
  const sib = [...items, sym("grip", "Fabelica.Handling.Gripper"), conn("ft.frame_b", "grip.frame_a"), conn("world.frame_b", "grip.frame_b")];
  assert.ok("why" in mountOf(sib, "table"), "a sibling on ft's frame_b held by the world too: a closed loop, not moved by ft's r");
  const sprung = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("spring", "Modelica.Mechanics.MultiBody.Forces.Spring"), sym("body", "Modelica.Mechanics.MultiBody.Parts.Body"), conn("world.frame_b", "spring.frame_a"), conn("spring.frame_b", "body.frame_a")];
  assert.ok("why" in mountOf(sprung, "body"), "held by a spring alone: not held where it is");
  assert.ok("why" in mountOf(sprung.map((x) => (x.t === "sym" && x.attrs.InstName === "spring" ? { ...x, sym: "Forces.Spring" } : x)), "body"), "a spring by its name as an import writes it");
  const pushed = [...items, sym("wf", "Modelica.Mechanics.MultiBody.Forces.WorldForce"), sym("k", "Modelica.Blocks.Sources.Constant"), conn("table.frame_a", "wf.frame_b"), conn("k.y", "wf.force")];
  assert.ok(movingWith(pushed, "table", mountOf(pushed, "table") as never).has("wf"), "a force on it alone, a block driving it: along with it");
  const tied = [...items, sym("sp", "Modelica.Mechanics.MultiBody.Forces.Spring"), conn("ft.frame_b", "sp.frame_a"), conn("sp.frame_b", "world.frame_b")];
  assert.deepEqual([...movingWith(tied, "table", mountOf(tied, "table") as never)], ["table"], "a spring on ft's frame_b to the world: stretched, not drawn moving");
  const nested = items.map((x) => (x.t === "sym" && x.attrs.InstName === "ft" ? { ...x, attrs: { ...x.attrs, Modifiers: "shape(color = {1, 2, 3}, r = {9, 9, 9}), r = {0.1, 0, 0}" } } : x));
  assert.equal(((placedAt(nested, "table", [0.5, 0, 0], {}) as Item[])[2] as Extract<Item, { t: "sym" }>).attrs.Modifiers, "shape(color = {1, 2, 3}, r = {9, 9, 9}), r = {0.5, 0, 0}", "its own r, not one inside another's parentheses");
  const own = [sym("ft", TRANSLATION, "r = {1, 0, 0}"), sym("b", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), sym("c", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), conn("frame_a", "ft.frame_a"), conn("ft.frame_b", "b.frame_a"), conn("frame_b", "c.frame_a")];
  assert.ok("by" in mountOf(own, "b"), "a class of parts: on its own frame_a, which stands fast");
  assert.ok("why" in mountOf(own, "c"), "on its own frame_b, which does not: not held there");
  const load = [...items, sym("load", "Modelica.Mechanics.MultiBody.Parts.Body"), conn("table.frame_a", "load.frame_a")];
  assert.ok("by" in mountOf(load, "table"), "a load hanging on its frame_a: no second holder");
  assert.ok([...movingWith(load, "table", mountOf(load, "table") as never)].includes("load"), "and moved along with it");
  assert.deepEqual(startFault("singular system at the start, check the pump.", [sym("pump", "P"), sym("system", "S")]).named, [], "a sentence's end is no variable of it");
  const seen = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("body", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), sym("pos", "Modelica.Mechanics.MultiBody.Sensors.AbsolutePosition"), sym("ff", "Modelica.Mechanics.MultiBody.Visualizers.FixedFrame"),
    conn("world.frame_b", "body.frame_a"), conn("body.frame_a", "pos.frame_a"), conn("body.frame_b", "ff.frame_a")];
  assert.ok("on" in mountOf(seen, "body"), "a sensor also on its frame_a holds nothing");
  assert.deepEqual([...movingWith(seen, "body", mountOf(seen, "body") as never)].sort(), ["body", "ff", "pos"], "its look and its sensor along with it");
  const bridged = [...seen, sym("rel", "Modelica.Mechanics.MultiBody.Sensors.RelativePosition"), conn("body.frame_a", "rel.frame_a"), conn("rel.frame_b", "world.frame_b")];
  assert.ok(!movingWith(bridged, "body", mountOf(bridged, "body") as never).has("rel"), "a sensor from it to the world: not drawn moving");
  assert.ok("why" in mountOf(seen, "pos"), "a sensor: where what it is on is, no place of its own");
  const both = [...items, conn("world.frame_b", "table.frame_a")];
  assert.ok("why" in mountOf(both, "table"), "on ft's frame_b and the world's: fixed twice, ft's r not offered");
  const lines = items.map((x) => (x.t === "sym" && x.attrs.InstName === "ft" ? { ...x, attrs: { ...x.attrs, Modifiers: "r = {0.1, 0, 0},\n      animation = false" } } : x));
  assert.equal(((placedAt(lines, "table", [0.2, 0, 0], {}) as Item[])[2] as Extract<Item, { t: "sym" }>).attrs.Modifiers, "r = {0.2, 0, 0},\n      animation = false", "its vector alone changed, its lines kept");
  const short = items.map((x) => (x.t === "sym" && x.attrs.InstName === "ft" ? { ...x, sym: "Parts.FixedTranslation" } : x));
  assert.ok("by" in mountOf(short, "table"), "a FixedTranslation by its name as an import writes it");
  const written = [...items, { t: "raw", line: "  Modelica.Mechanics.MultiBody.Parts.FixedTranslation at_axis(r = {0, 0, 1});" } as Item];
  assert.ok((placedAt(written, "axis", [0, 0.3, 0], {}) as Item[]).some((x) => x.t === "sym" && x.attrs.InstName === "at_axis2"), "a name the model's text has: another");
  const hung = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("p", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), sym("b", "Modelica.Mechanics.MultiBody.Parts.Body"), conn("world.frame_b", "p.frame_b"), conn("b.frame_a", "p.frame_a")];
  assert.ok("why" in mountOf(hung, "p"), "held at its frame_b, a body hanging on its frame_a: not that body as its holder");
  const bolted = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("b", "Modelica.Mechanics.MultiBody.Parts.BodyShape"), conn("world.frame_b", "b.frame_b")];
  assert.match((mountOf(bolted, "b") as { why: string }).why, /held at its other side/, "held at its frame_b alone: said so, not 'held by nothing'");
  const fixed = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("f", "Modelica.Mechanics.MultiBody.Parts.Fixed", "r = {1, 0, 0}"), sym("b", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), conn("f.frame_b", "b.frame_a")];
  assert.deepEqual(mountOf(fixed, "b"), { on: 3, frame: "f.frame_b", holder: "f" }, "on a frame fixed in the world (Parts.Fixed): held by it");
  const raw: Item[] = [{ t: "raw", line: "  inner Modelica.Mechanics.MultiBody.World world;" }, sym("b", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), conn("world.frame_b", "b.frame_a")];
  assert.ok("on" in mountOf(raw, "b"), "on a World written as text: held by it");
  // (a closed loop: what is held from the world's side as well not drawn moving)
  const loop = [...items, sym("sup", "Modelica.Mechanics.MultiBody.Parts.FixedTranslation", "r = {1, 0, 0}"), sym("rail", "Modelica.Mechanics.MultiBody.Joints.Prismatic"), conn("world.frame_b", "sup.frame_a"), conn("sup.frame_b", "rail.frame_a"), conn("rail.frame_b", "table.frame_b")];
  assert.ok("why" in mountOf(loop, "table"), "held by the rail too: a closed loop, not moved");
  const ringed = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("p", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), sym("f2", TRANSLATION, "r = {1, 0, 0}"), conn("world.frame_b", "p.frame_a"), conn("p.frame_b", "f2.frame_a"), conn("f2.frame_b", "world.frame_b")];
  assert.ok("why" in mountOf(ringed, "p"), "on the world and back to it: a closed loop, not moved");
  const pointed = items.map((x) => (x.t === "conn" && x.a === "world.frame_b" ? { ...x, ap: "out" as const } : x));
  assert.ok("why" in mountOf(pointed, "axis"), "its connection a linear analysis point: not taken apart");
  const cut = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("cut", "Modelica.Mechanics.MultiBody.Sensors.CutForce"), sym("b", "Modelica.Mechanics.MultiBody.Parts.Body"), conn("world.frame_b", "cut.frame_a"), conn("cut.frame_b", "b.frame_a")];
  assert.ok("on" in mountOf(cut, "b"), "through a cut sensor, which joins its frames: held");
  const thru = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("body", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), sym("pos", "Modelica.Mechanics.MultiBody.Sensors.AbsolutePosition"), conn("world.frame_b", "body.frame_a"), conn("world.frame_b", "pos.frame_a"), conn("pos.frame_a", "body.frame_a")];
  assert.ok("why" in mountOf(thru, "body"), "one with the world's frame through a sensor's too: not taken apart");
  const junction = [...items, sym("sens", "Modelica.Mechanics.MultiBody.Sensors.AbsolutePosition"), conn("table.frame_b", "sens.frame_a"), conn("sens.frame_a", "world.frame_b")];
  assert.ok("why" in mountOf(junction, "table"), "a loop through a sensor's connector, one set with the world's frame: not moved by ft's r");
  const via = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("sens", "Modelica.Mechanics.MultiBody.Sensors.AbsolutePosition"), sym("body", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), conn("world.frame_b", "sens.frame_a"), conn("sens.frame_a", "body.frame_a")];
  assert.match((mountOf(via, "body") as { why: string }).why, /through another connector/, "held by the world through a sensor's connector: said so, not 'held by nothing'");
  assert.deepEqual(startFault("/Users/x/models/tank.mo:12:3: error", [sym("tank", "T")]).named, [], "a file's name in a path is no part of it");
  assert.deepEqual(startFault("check a start value, e.g. of phi", [sym("e", "E")]).named, [], "an abbreviation of its prose is no part's variable");
  assert.ok("why" in mountOf(sprung.map((x) => (x.t === "sym" && x.attrs.InstName === "spring" ? { ...x, sym: "Spring" } : x)), "body"), "a spring by its name alone: holds nothing");
  assert.ok(fixedFrame(items, "ft.frame_a") === false && fixedFrame([...items, conn("world.frame_b", "ft.frame_a")], "ft.frame_a"), "a frame one with the world's by its connection: the world's axes");
  const viaA = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("s", "Modelica.Mechanics.MultiBody.Sensors.AbsolutePosition"), sym("ft", TRANSLATION, "r = {0.1, 0, 0}"), sym("table", "T"), conn("world.frame_b", "s.frame_a"), conn("s.frame_a", "ft.frame_a"), conn("ft.frame_b", "table.frame_a")];
  assert.ok("by" in mountOf(viaA, "table"), "ft held by the world through a sensor's connector: its holder");
  const viaB = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("ft", TRANSLATION, "r = {0.1, 0, 0}"), sym("s", "Modelica.Mechanics.MultiBody.Sensors.AbsolutePosition"), sym("table", "T"), conn("world.frame_b", "ft.frame_a"), conn("ft.frame_b", "s.frame_a"), conn("s.frame_a", "table.frame_a")];
  assert.deepEqual([...movingWith(viaB, "table", mountOf(viaB, "table") as never)], ["table"], "on ft's frame_b through a sensor's connector: moved");
  const loaded = [sym("world", "Modelica.Mechanics.MultiBody.World"), sym("body", "Modelica.Mechanics.MultiBody.Parts.BodyBox"), sym("load", "Modelica.Mechanics.MultiBody.Parts.Body"), conn("world.frame_b", "body.frame_a"), conn("body.frame_a", "load.frame_a")];
  assert.deepEqual([...movingWith(loaded, "body", mountOf(loaded, "body") as never)].sort(), ["body", "load"], "on the world straight, a load on its frame_a: along with it");
}
// startFault: what a start that does not run says of the parts
{
  const sym = (n: string, c: string, mods = ""): Item => ({ t: "sym", sym: c, x: 0, y: 0, rot: "R0", attrs: { InstName: n, Modifiers: mods } });
  const items = [sym("j1", "Modelica.Mechanics.MultiBody.Joints.Revolute", "phi(start = 0.5, fixed = true)"), sym("j2", "Modelica.Mechanics.MultiBody.Joints.Prismatic", "s(fixed = true, start = 0.5)"), sym("b1", "Modelica.Mechanics.MultiBody.Parts.BodyShape"), sym("axis", "Fabelica.Handling.LinearAxis")];
  const surplus = "initial variable projection did not satisfy the complete residual system: max selected residual row=2 original_row=2 owner=surplus-check(every coordinate this row reads is determined elsewhere, so the row is an MLS 3.6 §8.6 consistency check the model does not satisfy) value=-7.000000e-1";
  assert.deepEqual(startFault(surplus, items), { named: [], fixing: ["j1", "j2"], start: true }, "a start fixed once too often: the parts that fix theirs");
  assert.deepEqual(startFault("`axis.Strok` is not a parameter of Fabelica.Handling.LinearAxis", items), { named: ["axis"], fixing: [], start: false }, "the parts it names; not its start that fails");
  assert.deepEqual(startFault("b10.x and xb1.y are not b1.z", items).named, ["b1"], "a name as a whole");
  assert.deepEqual(startFault("residual row=2 value=1 of axis", [...items, sym("row", "R"), sym("value", "V")]).named, [], "not a word of its prose: by a variable of it, or quoted");
}
// export3d: an animation's frames and its glTF nodes' names
{
  const t = frameTimes(0, 6, 10);
  assert.ok(t.length === 61 && t[0] === 0 && t[60] === 6 && Math.abs(t[1] - 0.1) < 1e-12, "0 to 6 s at 10 a second: 61 frames, both ends among them");
  assert.deepEqual(frameTimes(0, 0.01, 25), [0], "less than half a frame: one frame (a video of it as long as the run, not slower)");
  assert.ok(frameTimes(1, 2.05, 10).every((t, k) => Math.abs(t - (1 + k / 10)) < 1e-12), "1/fps apart in the run's time");
  assert.deepEqual(nodeNames(["axis.carriage", "axis.carriage", "cells[2]", "", "a b:c/d"]), ["axis_carriage", "axis_carriage_2", "cells_2_", "part", "a_b_c_d"], "no track's separators in them, each its own");
  assert.ok(nodeNames(["fabelica-view", "view"]).every((n) => /^\w+$/.test(n)), "letters, digits, _ alone: never the camera's name, fabelica-view");
}
console.log("frames-check: ok");
console.log("frames-check: place3d ok");

// (a symbol's String(y, significantDigits = 0), as the MSL's Integer blocks write their value: the
// integer as it is, not toPrecision(0), which throws; a Real's digits as asked)
{
  const str = (e: string, y: number) => evalMo(parseMo(e)!, (n) => (n === "y" ? y : undefined));
  assert.equal(str("String(y, significantDigits = 0)", 840), "840");
  assert.equal(str("String(y, significantDigits = 0)", 2.5), "2.5");
  assert.equal(str("String(y, significantDigits = 3)", 3.14159), "3.14");
}
{
  // a binary STL with colours: its header's COLOR= (yellow) where a face's bit 15 is set, else the face's
  // own 15 bits; sRGB made linear. Normals of 0 0 0 in the file, the view's own computed
  const stl = (color: boolean) => {
    const b = new DataView(new ArrayBuffer(84 + 2 * 50));
    if (color) [..."COLOR="].forEach((ch, i) => b.setUint8(i, ch.charCodeAt(0))), [255, 255, 0, 255].forEach((v, i) => b.setUint8(6 + i, v));
    b.setUint32(80, 2, true);
    [15 | (31 << 10), 0x8000].forEach((attr, f) => {
      [[0, 0, 0], [1, 0, 0], [0, 1, 0]].forEach((v, k) => v.forEach((x, j) => b.setFloat32(84 + f * 50 + 12 + 12 * k + 4 * j, x, true)));
      b.setUint16(84 + f * 50 + 48, attr, true);
    });
    return b.buffer;
  };
  // (linear once, not twice: the loader makes it so, a second pass would darken it)
  const lin = (x: number) => ((x + 0.055) / 1.055) ** 2.4, g = stlGeometry(stl(true)), col = g.getAttribute("color");
  const rgb = (i: number, want: number[], what: string) => assert.ok([col.getX(i), col.getY(i), col.getZ(i)].every((v, k) => Math.abs(v - want[k]) < 1e-6), what);
  rgb(0, [lin(15 / 31), 0, 1], "a face's own colour, linear");
  rgb(3, [1, 1, 0], "the header's colour where the face's bit 15 is set");
  assert.ok(Math.abs(g.getAttribute("normal").getZ(0) - 1) < 1e-6, "normals computed, not the file's 0 0 0");
  assert.equal(stlGeometry(stl(false)).getAttribute("color"), undefined, "no COLOR= in the header: no colours");
}
console.log("frames-check: export3d ok");
