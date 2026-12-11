// The component library's tree: nomospice's own symbols by what they are, the schematic folder's
// and blocks, the model libraries by kind and source, the parts used last. Pure functions: the
// dialog (Dialogs.tsx) draws them, scripts/spice-check.ts checks them.
import type { LibEntry, SymbolDef } from "./types";

/** nomospice's own symbols by what they are, in the tree's order */
const OWN: [string, string[]][] = [
  ["Passive", ["res", "cap", "polcap", "ind"]],
  ["Sources", ["voltage", "current", "bv", "bi", "e", "g"]],
  ["Diodes", ["diode", "schottky", "zener", "led"]],
  ["Transistors", ["npn", "pnp", "nmos", "pmos", "njf", "pjf"]],
  ["Op-amps", ["opamp", "opamp2"]],
  ["Logic", ["and2", "nand2", "or2", "nor2", "xor2", "not", "dff"]],
  ["Switches and lines", ["sw", "csw", "tclose", "topen", "tline", "ltline", "jumper"]],
];
/** The groups of the symbols, in order: nomospice's, the folder's, blocks, others. */
export const PART_GROUPS = [...OWN.map(([g]) => g), "This folder", "Blocks", "Other symbols"];

/** The group a symbol is listed in. */
export function partGroup(d: SymbolDef): string {
  if (d.sheet) return "Blocks";
  if (d.file) return "This folder";
  return OWN.find(([, names]) => names.includes(d.name.toLowerCase()))?.[0] ?? "Other symbols";
}

/** The library's model kinds as the tree groups them: label, kinds (`|`-joined, as library_list takes them). */
export const MODEL_GROUPS: [string, string][] = [
  ["Diode models", "D"], ["BJT models", "NPN|PNP|LPNP"], ["MOSFET models", "NMOS|PMOS|VDMOS"], ["JFET models", "NJF|PJF"], ["Subcircuits", "SUBCKT"],
];
/** The group of a model kind (`NPN`: BJT models); another kind (a switch's SW, a core's): `Other models`. */
export function modelGroup(kind: string): string {
  return MODEL_GROUPS.find(([, ks]) => ks.split("|").includes(kind.toUpperCase()))?.[0] ?? "Other models";
}

/** A model group of a source: its label, the kinds in it (for library_list) and how many. */
export interface SourceGroup { group: string; source: string; kinds: string; count: number }

/** library_groups' (kind, source, count) as the tree's model groups: by group, then source. */
export function sourceGroups(counts: [string, string, number][]): SourceGroup[] {
  const by = new Map<string, SourceGroup>();
  for (const [kind, source, count] of counts) {
    const group = modelGroup(kind), key = `${group}\u0000${source}`;
    const g = by.get(key);
    if (g) (g.count += count), g.kinds.split("|").includes(kind) || (g.kinds += `|${kind}`);
    else by.set(key, { group, source, kinds: kind, count });
  }
  const order = [...MODEL_GROUPS.map(([g]) => g), "Other models"];
  return [...by.values()].sort((a, b) => order.indexOf(a.group) - order.indexOf(b.group) || a.source.localeCompare(b.source));
}

/** The parts used last, newest first, at most `max`; `e` put in front (once). */
export function remember(recent: LibEntry[], e: LibEntry, max = 10): LibEntry[] {
  return [e, ...recent.filter((r) => !(r.name === e.name && r.kind === e.kind))].slice(0, max);
}

/** Where a symbol's pin name is written: away from the symbol's middle (left pins left of the pin …). */
export function pinSide(d: SymbolDef, p: { x: number; y: number }): "left" | "right" | "top" | "bottom" {
  const xs = d.pins.map((q) => q.x), ys = d.pins.map((q) => q.y);
  const cx = (Math.min(...xs) + Math.max(...xs)) / 2, cy = (Math.min(...ys) + Math.max(...ys)) / 2;
  const dx = p.x - cx, dy = p.y - cy;
  return Math.abs(dx) >= Math.abs(dy) ? (dx < 0 ? "left" : "right") : dy < 0 ? "top" : "bottom";
}

/** A Modelica class as the library lists it (mo_classes): full name, description, kind. */
export type MoClass = [string, string, string];

/** The MSL's parts a machine in 3D is mostly made of (MultiBody's, and the 1D drives of a joint's
 *  axis): a package of their own at the top of the library, `MULTIBODY_PACKAGE`, and ranked in a
 *  search as the Fabelica library's, not among the MSL's thousands. */
export const MULTIBODY_PACKAGE = "MultiBody 3D";
const MB: [string, string[]][] = [
  ["Bodies", ["MultiBody.World", "MultiBody.Parts.Body", "MultiBody.Parts.BodyBox", "MultiBody.Parts.BodyCylinder", "MultiBody.Parts.BodyShape", "MultiBody.Parts.PointMass", "MultiBody.Parts.Fixed", "MultiBody.Parts.FixedTranslation", "MultiBody.Parts.FixedRotation"]],
  ["Joints", ["MultiBody.Joints.Revolute", "MultiBody.Joints.Prismatic", "MultiBody.Joints.Cylindrical", "MultiBody.Joints.Universal", "MultiBody.Joints.Spherical", "MultiBody.Joints.Planar", "MultiBody.Joints.FreeMotion"]],
  ["Drives of a joint's axis", ["Translational.Sources.Force", "Translational.Sources.Position", "Rotational.Sources.Torque", "Rotational.Sources.Position"]],
  ["Forces", ["MultiBody.Forces.WorldForce", "MultiBody.Forces.WorldTorque", "MultiBody.Forces.Spring", "MultiBody.Forces.Damper", "MultiBody.Forces.SpringDamperParallel"]],
  ["Sensors", ["MultiBody.Sensors.AbsolutePosition", "MultiBody.Sensors.AbsoluteVelocity", "MultiBody.Sensors.RelativePosition", "MultiBody.Sensors.RelativeAngles", "MultiBody.Sensors.CutForce"]],
  ["Looks", ["MultiBody.Visualizers.FixedShape", "MultiBody.Visualizers.FixedFrame", "MultiBody.Visualizers.FixedArrow", "MultiBody.Visualizers.SignalArrow"]],
];
export const MULTIBODY: [string, string[]][] = MB.map(([g, cs]) => [g, cs.map((c) => `Modelica.Mechanics.${c}`)]);
const COMMON = new Set(MULTIBODY.flatMap(([, cs]) => cs));

/** Whether `w` starts a word of a class's own name (`valve` in ControlValve) or its initials do (`cv`). */
function wordStart(own: string, w: string) {
  // (no lookbehind: WebKit before Safari 16.4 cannot parse it, and the whole script would fail)
  const words = own.replace(/([a-z])(?=[A-Z0-9])/g, "$1_").split(/(?=[A-Z][a-z])|_/).filter(Boolean).map((x) => x.toLowerCase());
  return words.some((x) => x.startsWith(w)) || (w.length > 1 && words.map((x) => x[0]).join("").startsWith(w));
}

/** The classes `q` finds, best first: each of its words in the class's own name (exactly, at its
 *  start, at a word of it or its initials, inside it), in its package's path or in its description;
 *  a library's base classes after the rest; then those used last, the Fabelica library's, the folder's and
 *  the common MultiBody parts before the MSL's, the shorter name. No `q`:
 *  those used last. */
export function rankClasses(q: string, all: MoClass[], recent: string[] = [], max = Infinity): MoClass[] {
  const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return recent.flatMap((r) => all.filter((c) => c[0] === r)).slice(0, max);
  const hits: { c: MoClass; score: number; rec: number; msl: number }[] = [];
  for (const c of all) {
    const own = c[0].slice(c[0].lastIndexOf(".") + 1), last = own.toLowerCase(), name = c[0].toLowerCase(), desc = c[1].toLowerCase();
    let score = 0;
    for (const w of words) {
      const s = last === w ? 0 : last.startsWith(w) ? 1 : wordStart(own, w) ? 2 : last.includes(w) ? 3 : name.includes(w) ? 4 : desc.includes(w) ? 6 : -1;
      if (s < 0) { score = -1; break; }
      score += s;
    }
    // (a library's base classes and interfaces: after the parts made of them)
    if (score >= 0) hits.push({ c, score: score + (/\.(BaseClasses|Interfaces|Icons|Internal|Utilities)\./.test(c[0]) ? 3 : 0), rec: ((r) => (r < 0 ? 99 : r))(recent.indexOf(c[0])), msl: c[0].startsWith("Modelica.") && !COMMON.has(c[0]) ? 1 : 0 });
  }
  hits.sort((a, b) => a.score - b.score || a.rec - b.rec || a.msl - b.msl || a.c[0].length - b.c[0].length || a.c[0].localeCompare(b.c[0]));
  return hits.slice(0, max).map((h) => h.c);
}

/** The classes placed last, newest first, at most `max`; `name` put in front (once). */
export function rememberName(recent: string[], name: string, max = 12): string[] {
  return [name, ...recent.filter((r) => r !== name)].slice(0, max);
}
