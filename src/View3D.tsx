// The 3D view beside the diagram: a run's MultiBody bodies where the run has them now (frames.ts), its
// parts whose class has a 3D look in its OpenSCAD file at their frames (scad.ts), with their
// parameters as the compiled model has them (the run's `shapes`: run.rs, molib.rs shape_asks).
import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { message, save } from "@tauri-apps/plugin-dialog";
import { checkGlb, checkMp4, exportGlb, exportMp4, type Scene3D, stlGeometry } from "./export3d";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { TransformControls } from "three/examples/jsm/controls/TransformControls.js";
import { OBJLoader } from "three/examples/jsm/loaders/OBJLoader.js";
import { toCreasedNormals } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { addTrace, commit, dirOf, docDir, loadSymbols, movePart, openClass, openFaceplate, useS } from "./store";
import { fixedFrame, mountOf, movingWith, startFault } from "./place3d";
import type { Item, Sim } from "./types";
import { isModelicaDoc } from "./store";
import { modifiers, moScope } from "./geom";
import { openMenu, type MenuItem } from "./Menu";
import { cn } from "@/lib/utils";
import { autoView, bodies, bodyArgs, bodyMod, dxfFaces, lookScad, mslMatrix, mslShapeNames, mslShapes, type MslKind, type MslShape, type PartOf, declWith, elementsOf, fitDistance, four, frameNames, inside, lookOf, scaleColor, massOf, niceSize, partsOf, place, poseNames, scaled, topOf, VIEWS, withMod, type Dyn, type View } from "./frames";
import { evalMo, moRefs, parseMo, type MoVal } from "./moexpr";
import { lookOf as coreLook, scadDefines, scadOwn, scadPart, type Look } from "./scad";

const COLORS = [0x4f7cac, 0xc0504d, 0x9bbb59, 0xd9a13b, 0x8064a2, 0x4bacc6];
// (a name inside a part, `frame_a` of `lift`; the model's own look's: the model's, `pendulum.frame_a`)
const at = (inst: string, n: string) => (inst ? `${inst}.${n}` : n);
const BUTTON = "rounded-control border border-border-control bg-surface-panel px-2 py-0.5 text-2xs text-text-secondary hover:text-text-strong";
const EXPORT_FIELD = "h-6 min-w-0 rounded-control border border-border-control bg-surface-panel px-1 text-2xs text-text";
/** What the 3D view does to its document: from a window of its own, sent to the document's (`3d:do`). */
export type DocAct = { what: "sel"; sel: number[] } | { what: "commit"; base: Item[]; items: Item[]; sel: number[]; /** the 3D window's edits counted */ seq?: number } | { what: "faceplate"; inst: string } | { what: "edit"; index: number } | { what: "trace"; names: string[]; unit: string };
/** A look made of the model's bodies' as they are now (`makeLookOn`): of the document's items `base`. */
export type LookAct = { base: Item[]; scad: string; parts: string[] };
let sink: ((a: DocAct) => void) | null = null, lookSink: ((a: LookAct) => Promise<string | null>) | null = null;
export const CHANGED = "The document changed meanwhile: nothing written into it. Do it again.";
const changed = (now: Item[], base: Item[]) => now !== base && JSON.stringify(now) !== JSON.stringify(base);
/** A commit of the 3D view's, made of the document's items `base` (before a pick, or in its window of
 *  its own: its copy): done where the document has them still, else said (not an edit lost). */
export function commitOn(a: { base: Item[]; items: Item[]; sel: number[] }, say = true): string | null {
  // (the document in its Text view, its Icon view: its items not the diagram's to edit, its text would take them back)
  const why = useS.getState().view !== "diagram" ? "The document shows its text or its icon: nothing written into it. Back to its diagram, then do it again." : changed(useS.getState().items, a.base) ? CHANGED : null;
  if (why) return void (say && message(why, { title: "fabelica" })), why;
  commit(a.items, a.sel);
  return null;
}
/** The model's look made, in the document's window: its file beside the model and the model's
 *  annotation naming it, where the document has `base` still (else none of it); what went wrong, else null. */
export async function makeLookOn(a: LookAct): Promise<string | null> {
  const { items, path } = useS.getState();
  if (changed(items, a.base)) return CHANGED;
  try {
    const now = await invoke<Item[]>("mo_make_look", { items, path, scad: a.scad, parts: a.parts });
    // (edited in the milliseconds it took: its file there, the model not naming it, said)
    if (changed(useS.getState().items, items)) return `${CHANGED} Its file is made: move it away first.`;
    commit(now, []);
    return null;
  } catch (e) {
    return String(e);
  }
}
/** Where the 3D view's acts on its document go (a window of its own: to the document's window). */
export const setDocSink = (f: (a: DocAct) => void, look: (a: LookAct) => Promise<string | null>) => void ((sink = f), (lookSink = look));
const toDoc = (a: DocAct) => {
  if (sink) {
    sink(a);
    if (a.what === "sel") useS.setState({ sel: a.sel }); // (here too: tinted at once)
    return;
  }
  if (a.what === "sel") useS.setState({ sel: a.sel });
  else if (a.what === "commit") commitOn(a);
  else if (a.what === "faceplate") openFaceplate(a.inst);
  else if (a.what === "edit") useS.setState({ sel: [a.index], dialog: { k: "edit", index: a.index } });
  else void (async () => { for (const n of a.names) await addTrace(n, n, a.unit); })();
};
// (what is selected, in 3D: tinted)
const PICKED = 0x3b82f6;
// (a part its start does not run for, as what went wrong names it: glowing orange, which MultiBody's red joints are not)
const FAULTY = 0xff7a00;
// (a part's mass properties from its look's mesh: of the Body it is of, or its mass, its volume where it
// has no density, for the parameter it goes into, in that one's unit; `was` its value now)
type Mass = { inst: string; part: string; body: string; into: string; unit: string; was?: MoVal; m: number; volume: number; cm: number[]; I: number[][] };
// (a mass, a volume in a parameter's unit: SI's, or one of these)
const PER_SI: Record<string, number> = { g: 1e3, t: 1e-3, l: 1e3, L: 1e3, ml: 1e6, mL: 1e6, dm3: 1e3, cm3: 1e6, mm3: 1e9 };
const intoValue = (x: Mass) => (x.m || x.volume) * (PER_SI[x.unit] ?? 1);
// (a run's path of an array's element, `cells[2].lift`, as its parts' pattern, `cells[].lift`)
const pattern = (inst: string) => inst.replace(/\[[\d,]+\]/g, "[]");

/** The diagram's item a part of the run is in: its part as placed, or the declaration of an array of them. */
const itemOf = (items: ReturnType<typeof useS.getState>["items"], inst: string) =>
  !topOf(inst) ? -1 : items.findIndex((i) => (i.t === "sym" && i.attrs.InstName === topOf(inst)) || (i.t === "raw" && declWith(i.line, topOf(inst), (m) => m) !== null));
// ponytail: an array's element of its own look (`line[2].belt`, fabelica#41) has none: one modifier sets all
// elements alike; an array of its values per element if asked
/** Where a mass goes in the diagram: the part it is in; the model's own look's, the Body component
 *  itself (its own `m = …`), none for a parameter of the model's own. */
const massItem = (items: ReturnType<typeof useS.getState>["items"], x: Mass) => ((y) => (/\[\d/.test(y.inst) ? -1 : y.inst ? itemOf(items, y.inst) : y.into ? -1 : items.findIndex((i) => i.t === "sym" && i.attrs.InstName === y.body)))(placedOf(x));
/** The model's own look's mass of a Body inside a part, `robot.b1`: as a part's, `b1` of `robot`. */
const placedOf = (x: Mass): Mass => (!x.inst && x.body.includes(".") ? { ...x, inst: x.body.slice(0, x.body.indexOf(".")), body: x.body.slice(x.body.indexOf(".") + 1) } : x);

/** A part's mass properties (the 3D view's, from its look's mesh) written into the diagram's part it
 *  is in, as its modifier where the path goes (`station(lift(rod(m = …)))`, `bottle(each V = …)`): its
 *  Body's, or the parameter it goes into; undone as an edit is. */
function intoModel(given: Mass) {
  const x = placedOf(given), { items } = useS.getState(), k = massItem(items, x), was = items[k], top = topOf(x.inst);
  // (the model's own look's Body: its own modifiers, `m = …, r_CM = …`, each set)
  const own = (mods: string) => bodyArgs(x.m, x.cm, x.I).reduce((m, a) => withMod(m, [{ name: "", array: false }], a.slice(0, a.indexOf(" =")), a), mods);
  const put = (mods: string) => (!x.inst ? own(mods) : withMod(mods, partsOf(x.inst), x.into || x.body, x.into ? `${x.into} = ${four(intoValue(x))}` : bodyMod(x.body, x.m, x.cm, x.I)));
  const now = was?.t === "sym" ? { ...was, attrs: { ...was.attrs, Modifiers: put(was.attrs.Modifiers ?? "") } } : was?.t === "raw" ? { ...was, line: declWith(was.line, top, put) ?? was.line } : null;
  if (now) toDoc({ what: "commit", base: items, items: items.map((i, j) => (j === k ? now : i)), sel: was.t === "sym" ? [k] : [] });
}

type Shape = NonNullable<Sim["shapes"]>[number]["shape"];
/** A look as its file is read again: its text, none where it is gone (said); the same where nothing changed. */
const reread = (s: Shape, text: string | null): Shape =>
  text === null ? (s.scad || !s.error ? { ...s, scad: "", error: `${s.path}: not there any more (deleted, renamed or not to be read)` } : s)
    : text === s.scad && !s.error ? s : { ...s, scad: text, error: undefined };
/** A look's file where it is: its path to read and select, copied on a click, opened in its program
 *  (OpenSCAD, else the text editor: saved there, the 3D view draws it anew). */
export function LookPath({ path, missing, error }: { path: string; missing?: boolean; /** another reason it is not drawn: over 1 MB, not to be read */ error?: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () => void navigator.clipboard?.writeText(path).then(() => (setCopied(true), setTimeout(() => setCopied(false), 1500)), () => {});
  return (
    <div className="text-2xs">
      <div className={cn("select-text break-all font-mono", missing || error ? "text-status-danger" : "text-text-strong")} title={path}>{missing ? `✗ ${path} (not there)` : error ? `✗ ${error}` : path}</div>
      <div className="mt-0.5 flex gap-3">
        <button type="button" onClick={copy} title="Its path to the clipboard" className="text-text-secondary underline-offset-2 hover:text-text-strong hover:underline">{copied ? "Copied ✓" : "Copy path"}</button>
        {!missing && <button type="button" onClick={() => void invoke("open_look", { path }).catch(() => {})} title="In its program (OpenSCAD, else the text editor): saved there, the 3D view draws it anew" className="text-text-secondary underline-offset-2 hover:text-text-strong hover:underline">Open ↗</button>}
      </div>
    </div>
  );
}

/** A look seen alone, at its start, without a run of the document's: a preview run's
 *  (`mo_look_preview`), its names and its parts' paths without the preview model's `it.` (the
 *  document's own class: its own components' names); `own`: the document's own, so its parts are the
 *  document's (selected, given their masses), else a part's class seen in a corner (nothing written). */
export type Preview3D = { id: number; names: string[]; shapes: NonNullable<Sim["shapes"]>; up?: number[] | null; note?: string; own?: boolean; /** the document as saved, alone on a World: not as edited */ saved?: boolean; /** its run's names before them (`it.`; the document's own run: none) */ prefix: string };
const PREFIX = "it.", bare = (n: string) => (n.startsWith(PREFIX) ? n.slice(PREFIX.length) : n === "it" ? "" : n);

const shapeFiles = new Map<string, { at: number; bytes: Promise<ArrayBuffer> }>();
/** The files' bytes of more than a minute ago dropped (a view closed: a minute after). */
const pruneShapeFiles = () => ((now) => shapeFiles.forEach((f, k) => now - f.at >= 60_000 && shapeFiles.delete(k)))(Date.now());
/** A look's faces (the core's, scaled by k) as geometry, its colours made linear, round faces shaded
 *  round; those seen through (an alpha under 1) apart in `userData.through`, each colour with its alpha
 *  (drawn after the others, not hiding what is behind them). */
function lookGeometry(look: Look, k = 1): THREE.BufferGeometry {
  const n = look.pos.length / 9, a = look.alpha, c = new THREE.Color();
  const make = (tris: number[], rgba: boolean) => {
    const w = rgba ? 4 : 3, pos = new Float32Array(9 * tris.length), col = look.col ? new Float32Array(3 * w * tris.length) : null;
    tris.forEach((t, j) => {
      for (let i = 0; i < 9; i++) pos[9 * j + i] = look.pos[9 * t + i];
      if (col && look.col)
        for (let v = 0; v < 3; v++) {
          c.setRGB(look.col[9 * t + 3 * v], look.col[9 * t + 3 * v + 1], look.col[9 * t + 3 * v + 2], THREE.SRGBColorSpace);
          col.set(rgba && a ? [c.r, c.g, c.b, a[t]] : [c.r, c.g, c.b], (3 * j + v) * w);
        }
    });
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
    if (col) g.setAttribute("color", new THREE.BufferAttribute(col, w));
    // (round faces shaded round, edges sharper than 30 degrees sharp: its corners matched in mm, then scaled)
    toCreasedNormals(g, Math.PI / 6);
    if (k !== 1) g.scale(k, k, k);
    return g;
  };
  const all = Array.from({ length: n }, (_, t) => t), through = a ? all.filter((t) => a[t] < 1) : [];
  const g = make(through.length && a ? all.filter((t) => a[t] >= 1) : all, false);
  if (through.length) {
    // (not enumerable: a glTF export's JSON.stringify of userData would write all its numbers into each primitive's extras)
    const t = make(through, true);
    Object.defineProperty(g.userData, "through", { value: t });
    // (its box theirs too: a part all seen through looked at and framed where it is, not at the origin)
    g.computeBoundingBox();
    t.computeBoundingBox();
    g.boundingBox!.union(t.boundingBox!);
  }
  return g;
}

/** An external shape's file (MSL's shapeType `modelica://…`, `file:///…`) as a geometry: STL (binary or
 *  text), OBJ, DXF (its 3DFACEs), as the file has it, in metres (MSL's); an OpenSCAD file as the core
 *  draws it (its look, as OpenSCAD draws it; its lengths mm). The folder and libraries of the
 *  document's to find a `modelica://` one in. */
async function readShape(uri: string): Promise<THREE.BufferGeometry> {
  // (the extension of its last part: `…/piston` has none; a path of its own as it is, a `#` in a
  // folder's name (`/Users/x/C#/plate.scad`) not a fragment, as the core's file_part has it)
  const own = /^(\/|\\\\|[a-z]:[\\/])/i.test(uri), { libraries, path } = useS.getState(), last = (own ? uri : uri.replace(/[?#].*$/, "")).toLowerCase().split(/[\\/]/).pop() ?? "", ext = last.includes(".") ? last.split(".").pop() : "";
  if (ext !== "stl" && ext !== "obj" && ext !== "dxf" && ext !== "scad" && ext !== "step" && ext !== "stp") throw new Error(`${uri}: an STL, OBJ, DXF, STEP or OpenSCAD file is drawn, ${ext ? `not .${ext}` : "and this name has no extension"}`);
  // (an array's dozen of one file, a scene built anew: the core asked for each file once a minute)
  const key = JSON.stringify([uri, dirOf(path), libraries]), was = shapeFiles.get(key), now = Date.now();
  const got = was && now - was.at < 60_000 ? was.bytes : invoke<ArrayBuffer>("mo_shape_file", { uri, dir: dirOf(path), libraries });
  if (got !== was?.bytes) {
    pruneShapeFiles();
    shapeFiles.set(key, { at: now, bytes: got });
    setTimeout(pruneShapeFiles, 61_000);
  }
  const bytes = await got.catch((e) => (shapeFiles.get(key)?.bytes === got && shapeFiles.delete(key), Promise.reject(e)));
  // (an OpenSCAD file: its look as the core draws it, mm, its colours and alphas exact; a STEP file its
  // mesh, the core's, mm)
  if (ext === "scad" || ext === "step" || ext === "stp") {
    const r = coreLook(bytes);
    if (!r.look) throw new Error(`${uri}: ${r.error ?? "no look"}`);
    return lookGeometry(r.look, 0.001);
  }
  if (ext === "stl") return stlGeometry(bytes);
  const text = new TextDecoder().decode(bytes);
  // (an OBJ's meshes as one; a DXF's faces)
  const pos = ext === "dxf" ? dxfFaces(text) : ((arrays) => arrays.reduce((out, a, k) => (out.set(a, arrays.slice(0, k).reduce((n, b) => n + b.length, 0)), out), new Float32Array(arrays.reduce((n, a) => n + a.length, 0))))(
    new OBJLoader().parse(text).children.flatMap((m) => (m instanceof THREE.Mesh ? [((g: THREE.BufferGeometry) => (g.index ? g.toNonIndexed() : g))(m.geometry).getAttribute("position").array as Float32Array] : [])));
  if (!pos.length) throw new Error(`${uri}: no faces in it`);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.computeVertexNormals();
  return g;
}

/** A class's look alone at its start, as `mo_look_preview` makes it (`slot`: whose: one run each). */
export async function lookPreview(cls: string, mods: string, slot: number, own = false, scope = ""): Promise<Preview3D> {
  // (the folder a run takes, an example's the start page opens there unwritten too: its looks' files there)
  const { libraries, path } = useS.getState(), dir = dirOf(path);
  const [id, names, shapes, up, note] = await invoke<[number, string[], NonNullable<Sim["shapes"]>, number[] | null, string]>("mo_look_preview", { class: cls, scope, mods, slot, dir, libraries });
  return { id, names: names.map(bare), shapes: shapes.map((x) => ({ ...x, inst: bare(x.inst) })), up, note, own, prefix: PREFIX };
}

/** The document's own look at its start: itself run for no time (its open inputs set as a run sets
 *  them, its parts' within it too); one that does not run alone, a part's class with its frame_a open:
 *  as a model of it alone mounted on a World (`lookPreview`). */
export async function docPreview(slot: number, live: () => boolean = () => true): Promise<Preview3D> {
  const { items, libraries, path } = useS.getState(), dir = dirOf(path);
  try {
    const [id, names, shapes, up, note] = await invoke<[number, string[], NonNullable<Sim["shapes"]>, number[] | null, string]>("mo_doc_preview", { items, slot, dir, libraries });
    return { id, names, shapes, up, note, own: true, prefix: "" };
  } catch (e) {
    // (not for one asked again since, `preview_turn`'s: the newer one is drawn, this one is not; not
    // for a model of a World of its own, which runs alone or is wrong: its error, not its saved file)
    // (its own, `inner`: an `outer` one is a part's, to mount on a World; a loaded one's in its declaration's text)
    const prefixed = (t: string) => /\binner\b/.test(/^\s*((?:(?:inner|outer|replaceable|final|redeclare)\s+)*)/.exec(t)?.[1] ?? "");
    const world = items.some((i) => (i.t === "sym" && /(^|\.)World$/.test(i.sym) && (/\binner\b/.test(i.attrs.Prefixes ?? "") || prefixed(i.extra?.[0] ?? ""))) || (i.t === "raw" && /\binner\s+(?:[A-Za-z_][\w.]*\s+)*?(?:[\w.]*\.)?World\s+[A-Za-z_]\w*(\s*[(;"]|\s+annotation\b)/.test(i.line)));
    // (nor for one asked over meanwhile: its fallback in the slot would take the newer one's turn)
    if (!dir || world || !live() || String(e).includes("asked again since")) throw e;
    const p = await lookPreview(moScope(items), "", slot, true, moScope(items)).catch(() => Promise.reject(e));
    return { ...p, saved: true, note: [`as saved, alone on a World: as it is, it does not run (${String(e).split("\n")[0]})`, p.note].filter(Boolean).join("; ") };
  }
}

export function View3D({ preview: given, compact, detached }: { preview?: Preview3D; compact?: boolean; /** in a window of its own */ detached?: boolean } = {}) {
  // (no run of the document's, the document a model saved: its own look at its start, made anew as it is saved)
  // (in Design always that look, its parts moved by hand there; a run's only in Simulate and Real time, as its
  // playback: else after a run its end shows, no part to move, until another document)
  const path = useS((s) => s.path), items = useS((s) => s.items), storeRun = useS((s) => (s.moMode !== "design" && s.mo && s.mo.id === s.sim?.run?.id ? s.mo.id : null));
  const [docLook, setDocLook] = useState<{ p?: Preview3D; busy?: boolean; err?: string }>({});
  const lastLook = useRef(docLook.p);
  lastLook.current = docLook.p;
  // (another document opened: its look not the one before's, nothing of that one's to select or write)
  const docNo = useS((s) => s.doc);
  useEffect(() => setDocLook({}), [docNo]);
  // (made anew a moment after the model is edited, as its check is: not a part moved, a line drawn
  // anew, which would build its scene again, its camera lost)
  const modelKey = useMemo(() => JSON.stringify(items.map((i) => (i.t === "sym" ? { ...i, x: 0, y: 0, rot: "" } : i.t === "conn" ? { ...i, p: [] } : i))), [items]);
  useEffect(() => {
    // (a run shown instead: none being made, none failed, its last look kept for the next edit)
    if (storeRun !== null && !given) setDocLook((d) => (d.busy || d.err ? { p: d.p } : d));
    if (given || storeRun !== null || !isModelicaDoc(path)) return;
    let on = true;
    // (the last one's look kept while the new one is made, its masses not offered: none written of the
    // model as it was; a part moved by hand drawn where it goes meanwhile, `nudge`)
    setDocLook((d) => ({ p: d.p, busy: true }));
    const t = setTimeout(() => {
      // (one that does not run: the last one's look kept, what went wrong said over it, the parts it names marked)
      void docPreview(1, () => on).then((p) => on && setDocLook({ p }), (e) => {
        if (!on) return;
        setDocLook((d) => ({ p: d.p, err: String(e) }));
        // (its run let go meanwhile, by a preview asked over after its first sample: none kept, nothing of it to draw or move)
        const kept = lastLook.current;
        // (asked for itself, its last time: none, no record of it)
        if (kept) void invoke<[unknown[], number | null]>("mo_range", { run: kept.id, names: [], after: null }).then(([, last]) => void (on && last == null && setDocLook((d) => (d.p === kept ? { err: d.err } : d))), () => {});
      });
    }, 800);
    return () => {
      on = false;
      clearTimeout(t);
    };
  }, [given, storeRun, path, modelKey, docNo]);
  const preview = given ?? (storeRun === null ? docLook.p : undefined);
  // (a part moved by hand, its edit made: drawn so until its look comes, then as that look has it)
  const unnudge = () => void (useS.getState().nudge?.done && useS.setState({ nudge: null }));
  useEffect(() => void (!given && unnudge()), [docLook.p]); // eslint-disable-line react-hooks/exhaustive-deps
  // (or none comes: it failed, or a run is shown instead; a class's look seen in its properties: none of it)
  useEffect(() => void (!given && (docLook.err || storeRun !== null) && unnudge()), [docLook.err, storeRun]); // eslint-disable-line react-hooks/exhaustive-deps
  // (its look made anew, the last one's drawn meanwhile: its masses not offered, none written of the model as it was)
  const stale = useRef(false);
  stale.current = (!!docLook.busy || !!docLook.err) && storeRun === null && preview === docLook.p;
  // (its start not run: the parts what went wrong names, those that fix a start value where one is too many)
  const fault = useMemo(() => (docLook.err && !given && storeRun === null ? startFault(docLook.err, items) : null), [docLook.err, given, storeRun, items]);
  const faulty = useRef<(inst: string) => boolean>(() => false);
  faulty.current = (n) => !!fault && [...fault.named, ...fault.fixing].some((x) => inside(n, x));
  // (the document's own view shown: the FixedTranslation's symbol, which a part moved here may need, loaded now,
  // a move then made without a wait, before a command chosen after it)
  useEffect(() => void (!given && loadSymbols([{ t: "sym", sym: "Modelica.Mechanics.MultiBody.Parts.FixedTranslation", x: 0, y: 0, rot: "R0", attrs: {} }], undefined, { mo: true }).catch(() => {})), [given]);
  // (the camera as moved by hand, kept from scene to scene of a document: an edit's look, a run)
  const kept = useRef<{ doc: number; zUp: boolean; pos: number[]; target: number[] } | null>(null);
  // (an animation's export: the scene there is, lent; its panel, what is asked of it, how it went)
  const exporter = useRef<Scene3D | null>(null), openExport = useRef<() => void>(() => {}), runNow = useRef(storeRun);
  runNow.current = storeRun;
  const [exp, setExp] = useState<{ kind: "mp4" | "glb"; from: number; to: number; fps: number; size: "view" | "720" | "1080"; run?: typeof storeRun; busy?: string; said?: string; ok?: boolean } | null>(null);
  // (opened: the run's span, as its playback has it; 25 frames a second, 1280 × 720)
  openExport.current = () => void invoke<[number, number, number] | null>("mo_step", { run: storeRun, at: null, dir: 1 }).then((r) => setExp({ kind: "mp4", from: r ? r[1] : 0, to: r ? r[2] : 1, fps: 25, size: "720", run: storeRun }), () => {});
  // (its run's, not the next one's: closed once another is run or it is let go; one going on stops, said)
  useEffect(() => setExp((x) => (x && !x.busy && x.run !== storeRun ? null : x)), [storeRun]);
  type ExportAsk = NonNullable<typeof exp>;
  // (the export itself, into `file`: its frames posed and drawn, written, read back and checked)
  const exportTo = async (e: ExportAsk, file: string) => {
    const s = exporter.current;
    // (its run let go or another run meanwhile, the save dialog open: not the other's over its times)
    if (e.run !== undefined && e.run !== runNow.current) return setExp(null);
    if (!s || e.busy || !(e.to > e.from) || !(e.fps > 0)) return;
    // (the view's size, or a video's usual ones)
    const [w, h] = e.size === "1080" ? [1920, 1080] : e.size === "720" ? [1280, 720] : [host.current?.clientWidth ?? 1280, host.current?.clientHeight ?? 720];
    const busy = (k: number, n: number) => setExp((x) => x && { ...x, busy: `frame ${k} of ${n}` });
    const write = (bytes: ArrayBuffer) => invoke("export_bytes", new Uint8Array(bytes), { headers: { path: encodeURIComponent(file) } });
    setExp({ ...e, busy: "starting", said: undefined });
    try {
      const ask = { from: e.from, to: e.to, fps: e.fps, w, h };
      // (a glTF's parts whose look changes more often than its nodes hold: as at the start, said)
      const checked = e.kind === "mp4"
        ? await exportMp4(s, ask, busy).then(async (r) => (await write(r.bytes), checkMp4(r.bytes, r.frames, e.fps)))
        : await exportGlb(s, ask, busy).then(async (r) => (await write(r.bytes), ((c) => ({ ...c, said: c.said + (r.changes.length ? `; ${r.changes.join(", ")}: ${r.changes.length > 1 ? "their looks change" : "its look changes"} more often than a glTF's nodes hold, as at the start` : "") }))(await checkGlb(r.bytes, r.times, r.nodes, r.poses, r.lookAt))));
      setExp((x) => x && { ...x, busy: undefined, ok: checked.ok, said: `${file.split(/[\\/]/).pop()} written; ${checked.ok ? "checked" : "check failed"}: ${checked.said}` });
    } catch (err) {
      setExp((x) => x && { ...x, busy: undefined, ok: false, said: String(err) });
    }
  };
  // (a scene's: into a file of its own, no dialog; dev builds)
  if (import.meta.env.DEV && !given) Object.assign(window, { scene3dExport: exportTo });
  const runExport = async () => {
    if (!exp || exp.busy) return;
    const ext = exp.kind, model = (path ?? "run").split(/[\\/]/).pop()!.replace(/\.mo$/i, ""), dir = dirOf(path);
    const target = await save({ defaultPath: `${dir ? `${dir}/` : ""}${model}.${ext}`, filters: [{ name: ext === "mp4" ? "Video (MP4)" : "glTF 3D scene (.glb)", extensions: [ext] }] });
    if (target) await exportTo(exp, target.toLowerCase().endsWith(`.${ext}`) ? target : `${target}.${ext}`);
  };
  // (the handles on the part selected, in the scene there is: its arrows to move it by)
  const handles = useRef<(inst: string | null) => void>(() => {});
  const storeNames = useS((s) => s.sim?.run?.vectors);
  const names = preview ? preview.names : storeNames;
  const run = preview ? preview.id : storeRun;
  // (its end read as the drawing goes: one more question then, the scene and its camera kept)
  const done = useS((s) => !!s.mo?.done) || !!preview, ended = useRef(done);
  useEffect(() => void (ended.current = done), [done]);
  // (a run paused: its poses stay, asked once more, not once a frame; and again for each tick it
  // reports meanwhile: a single step, a value set by hand)
  const pausedNow = useS((s) => !!s.mo?.paused) && !preview, paused = useRef(pausedNow);
  useEffect(() => void (paused.current = pausedNow), [pausedNow]);
  const moStore = useS((s) => s.mo), moNow = preview ? null : moStore, tick = useRef(moNow);
  useEffect(() => void (tick.current = moNow), [moNow]);
  // (the run's time cursor: its poses then, asked anew as it moves; a preview has none)
  const atStore = useS((s) => s.at), atNow = preview ? null : atStore, atRef = useRef(atNow);
  useEffect(() => void (atRef.current = atNow), [atNow]);
  // (a part's class in a corner: nothing of it the document's, nothing written to it)
  const mine = !preview || !!preview.own;
  // (3D only: in the diagram's place, where the diagram is shown)
  const doc = useS((s) => s.doc), only3d = useS((s) => s.only3d), diagramView = useS((s) => s.view === "diagram" && s.moMode !== "simulate"), realtime = useS((s) => s.moMode === "realtime"), docView = useS((s) => s.view);
  // (the view chosen, kept from run to run of a document: none, the one its scene asks for, `autoView`)
  const chosen = useRef<View | "auto">("auto"), toView = useRef<(v: View | "fit") => void>(() => {});
  useEffect(() => void (chosen.current = "auto"), [doc]);
  const storeShapes = useS((s) => s.sim?.shapes), storeUp = useS((s) => s.sim?.up), sel = useS((s) => s.sel);
  // (a preview's looks as their files are now: one saved since, its text, `fresh`)
  const [fresh, setFresh] = useState<{ of?: Preview3D; texts: Record<string, string | null> }>({ texts: {} });
  const shapes = useMemo(() => {
    const texts = fresh.of === preview ? fresh.texts : {};
    return preview ? preview.shapes.map((x) => (x.shape.path && x.shape.path in texts ? { ...x, shape: reread(x.shape, texts[x.shape.path]) } : x)) : storeShapes;
  }, [preview, storeShapes, fresh]);
  const up = preview ? preview.up ?? undefined : storeUp;
  // (the selection, tinted in 3D: the diagram's parts selected, all that is in them; a part clicked in 3D
  // itself, `station.lift` of `station`, as long as the selection is the one that click made)
  const tinted = useRef<(inst: string) => boolean>(() => false), picked = useRef<{ inst: string; sel: string } | null>(null), tint = useRef(() => {});
  useEffect(() => {
    const names = mine ? sel.flatMap((i) => ((x) => (x?.t === "sym" && x.attrs.InstName ? [x.attrs.InstName] : []))(items[i])) : [];
    if (picked.current && picked.current.sel !== JSON.stringify(sel)) picked.current = null;
    const p = picked.current?.inst;
    tinted.current = p ? (n) => inside(n, p) : (n) => names.some((x) => inside(n, x));
    tint.current();
  }, [sel, items, mine, fault]);
  // (the run's parts drawn by their class's OpenSCAD file: one part of its look each, what OpenSCAD is
  // given; by their text, so a run of the same parts makes nothing anew)
  const partsKey = useMemo(() => JSON.stringify((shapes ?? []).flatMap(({ inst, shape: s, values, skipped }) => {
    const val = new Map(values), defines = s.error ? [] : scadDefines(s.scad, (n) => val.get(n), s.units);
    // (a variable of its file's that is a parameter of the class given none: one of no number (a
    // String), an array where the file has one value)
    const own = s.error ? new Map() : scadOwn(s.scad);
    const unknown = [...(skipped ?? []), ...val.keys()].filter((n) => own.has(n) && !defines.some((d) => d.startsWith(`${n}=`)));
    const note = unknown.length ? `${inst}: ${unknown.join(", ")} not given its file (a String, or an array where it has one value): the file's own value drawn` : "";
    return s.parts.map((p) => {
      const dyn: Dyn = { scale: p.scale ?? "", opacity: p.opacity ?? "", visible: p.visible ?? "", color: p.color ?? "", colorRange: p.colorRange ?? "" };
      // (what they name that is a parameter: the compiled model's value; a variable: the run's, as it goes)
      const refs = [...new Set(Object.values(dyn).flatMap((e) => (e ? [...moRefs(parseMo(e))] : [])))];
      const stat = Object.fromEntries(refs.flatMap((n) => (val.has(n) ? [[n, val.get(n)!]] : [])));
      // (what it is made of: a density or a mass of the class's parameters; the Body they are of, the
      // one it is drawn at, `rod` of `rod.frame_a`, where it names none; not of its frame_b, which a
      // Body's r_CM is not measured from)
      const num = (e?: string) => ((n) => ((v) => (typeof v === "number" && Number.isFinite(v) ? v : 0))(n ? evalMo(n, (x) => val.get(x)) : undefined))(e ? parseMo(e) : null);
      // (the class's reading of it: one at whose frame_a it is drawn, a MultiBody Body; none else)
      const body = p.body ?? "";
      const into = p.into ?? "", unit = s.units.find(([n]) => n === into)?.[1] ?? "";
      return { inst, part: p.name, frame: p.frame, path: s.path ?? "", scad: s.scad, defines: [...defines, `part=${JSON.stringify(p.name)}`], error: s.error ?? "", note, dyn, refs, stat, density: num(p.density), mass: num(p.mass), made: !!(p.density || p.mass), body, into, unit, was: val.get(into) };
    });
  })), [shapes]);
  const found = useMemo(() => (run !== null && names ? bodies(names) : []), [run, names]);
  // (the world's up: as its World's gravity `n` says; none: MSL's default and examples, y)
  const worldZ = !!up && Math.abs(up[2]) > Math.abs(up[0]) && Math.abs(up[2]) > Math.abs(up[1]);
  // (set by hand for this document: another one opened, its World's again)
  const [upSet, setUp] = useState<{ doc: number; z: boolean } | null>(null), zUp = upSet?.doc === doc ? upSet.z : worldZ;
  const [said, setSaid] = useState<string[]>([]), [note, setNote] = useState<{ text: string; path?: string } | null>(null);
  // (the looks' files read again as they are edited: one changed, its part drawn anew from it)
  // (a run's in its shapes; a preview's beside its own, `fresh`)
  useEffect(() => {
    const paths = [...new Set((shapes ?? []).map((x) => x.shape.path ?? "").filter(Boolean))];
    if (!paths.length) return;
    const tick = setInterval(() => void invoke<(string | null)[]>("mo_read_looks", { paths }).then((texts) => {
      // (one gone, deleted, renamed, not to be read: null, its look no more, said)
      const now = new Map(paths.map((p, k) => [p, texts[k] ?? null] as const));
      const stale = (list?: Sim["shapes"]) => !!list?.some((x) => x.shape.path && now.has(x.shape.path) && reread(x.shape, now.get(x.shape.path)!) !== x.shape);
      if (preview) return void (stale(shapes) && setFresh((f) => ({ of: preview, texts: { ...(f.of === preview ? f.texts : {}), ...Object.fromEntries(now) } })));
      const sim = useS.getState().sim;
      if (!sim?.shapes || !stale(sim.shapes)) return;
      useS.setState({ sim: { ...sim, shapes: sim.shapes.map((x) => (x.shape.path && now.has(x.shape.path) ? { ...x, shape: reread(x.shape, now.get(x.shape.path)!) } : x)) } });
    }).catch(() => {}), 1500);
    return () => clearInterval(tick);
  }, [shapes, preview]);
  // (its parts' mass properties from their meshes: the Body they are of, its mass, centre, inertia)
  const [masses, setMasses] = useState<Mass[]>([]), massesNow = useRef(masses), [massesOpen, setMassesOpen] = useState(false);
  // (the colour scales of the parts coloured by a number: what, from, to)
  const [legend, setLegend] = useState<[string, number, number][]>([]), legendKey = useRef("");
  massesNow.current = masses;
  const host = useRef<HTMLDivElement>(null);
  // (each part with its elements the run has: itself, an array's, `bottle[3]`)
  const parts: { inst: string; frame: string; scad: string; defines: string[]; error: string; note: string; dyn: Dyn; refs: string[]; stat: Record<string, MoVal>; density: number; mass: number; made: boolean; body: string; part: string; path: string; into: string; unit: string; was?: MoVal; each: string[]; any: boolean }[] = useMemo(
    () => (JSON.parse(partsKey) as object[]).map((p) => ({ ...(p as { inst: string; frame: string }), ...elementsOf((p as { inst: string }).inst, (p as { frame: string }).frame, names ?? []) })) as never,
    [partsKey, names],
  );
  // (a body inside a part drawn by its file: the file draws it; one whose file is not there, or
  // failed in OpenSCAD, not)
  // (what the model's own look draws: the components at whose frames its parts are, `pendulum` of `pendulum.frame_a`)
  const own = useMemo(() => parts.filter((p) => !p.inst && !p.error).map((p) => p.frame.replace(/\.frame_[ab]$/, "")), [parts]);
  // (a class's look seen alone, mounted as a part: its file draws all that is in it, as in a model it does)
  const whole = !!preview?.prefix && parts.some((p) => !p.inst && !p.error);
  // (MultiBody's own looks, a Body's cylinder and sphere, a joint's box: not inside a part a file draws)
  // (the diagram's BodyBoxes: their box drawn as one; a string, the same from edit to edit)
  // (the diagram's parts that say what their MultiBody looks are, `mslKind`: their class, their modifiers; a
  // string, the same from edit to edit)
  // (of their modifiers only what the looks are made of: another edit, its `r`, leaves the scene and its camera as they are)
  const shapeParts = useMemo(() => JSON.stringify(items.flatMap((i) => (i.t === "sym" && /\.(Visualizers\.FixedShape2?|Parts\.(BodyShape|BodyBox|BodyCylinder|FixedTranslation|FixedRotation|Fixed)|Forces\.(Spring|SpringDamperParallel|SpringDamperSeries)|Handling\.Fixture)$/.test(i.sym) ? [[i.attrs.InstName ?? "", i.sym, modifiers(i.attrs.Modifiers ?? "").map((m) => m.replace(/^(?:(?:each|final)\s+)+/, "")).filter((m) => /^(shapeType|extra|innerDiameter|numberOfWindings|File)\s*=/.test(m)).join(", ")]] : []))), [items]);
  // (the diagram's parts, and the run's MultiBody shapes inside them, `station.looks.panel`: what they are)
  const storeMsl = useS((s) => s.sim?.msl);
  const partOf = useMemo<PartOf>(() => ((m) => (inst: string) => m.get(inst))(new Map([...(JSON.parse(shapeParts) as [string, string, string][]), ...(storeMsl ?? [])].map(([n, cls, mods]) => [n, { cls, mods }]))), [shapeParts, storeMsl]);
  // (the diagram's parts for the names of its own run or look; a class's seen alone, another's: none of them)
  const ownParts = useMemo<PartOf>(() => (!preview || preview.own ? partOf : () => undefined), [preview, partOf]);
  const msl = useMemo(() => (run !== null && names && !whole ? mslShapes(names, ownParts).filter((x) => !parts.some((p) => !p.error && p.inst && p.each.some((e) => inside(x.name, e))) && !own.some((c) => inside(x.name, c))) : []), [run, names, parts, own, whole, ownParts]);
  // (a body with looks of MultiBody's own: those, not a stick)
  const sticks = useMemo(() => found.filter((b) => !whole && !parts.some((p) => !p.error && p.inst && p.each.some((e) => inside(b.name, e))) && !own.some((c) => inside(b.name, c)) && !msl.some((x) => inside(x.name, b.name))), [found, parts, msl, own, whole]);
  // (a part the run has nothing of, an array of none, is none to draw: the view says so)
  const drawable = useMemo(() => parts.some((p) => !p.error && p.any) || msl.length > 0, [parts, msl]);

  useEffect(() => {
    const el = host.current;
    setSaid([...new Set(parts.flatMap((p) => [p.error, p.note]).filter(Boolean))]);
    setMasses([]);
    if (!el || run === null || (!sticks.length && !drawable)) return;
    const id = run;
    // (a preview's run: its names under the preview model's part, `it.`)
    const pick = (ns: string[], t: number | null) => invoke<(number | null)[]>("mo_pick", { run: id, names: preview?.prefix ? ns.map((n) => preview.prefix + n) : ns, at: t });
    // (a line said once: the parts of a bottle at one frame fail alike)
    const say = (line: string) => setSaid((s) => (s.includes(line) ? s : [...s, line]));
    // (no WebGL here, a webview without it: said, not the window's error over and over)
    const renderer = (() => {
      try {
        return new THREE.WebGLRenderer({ antialias: true, alpha: true });
      } catch (x) {
        say(`3D view: ${x instanceof Error ? x.message : String(x)}`);
        return null;
      }
    })();
    if (!renderer) return;
    renderer.setPixelRatio(devicePixelRatio);
    el.prepend(renderer.domElement);
    const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(40, 1, 0.01, 1000);
    camera.up.set(0, zUp ? 0 : 1, zUp ? 1 : 0);
    const controls = new OrbitControls(camera, renderer.domElement);
    // (its sky above, the world's up)
    const sky = new THREE.HemisphereLight(0xffffff, 0x80868f, 2.4);
    sky.position.copy(camera.up);
    scene.add(sky);
    const sun = new THREE.DirectionalLight(0xffffff, 1.6);
    sun.position.set(3, 5, 4);
    scene.add(sun);
    const unit = new THREE.BoxGeometry(1, 1, 1), made: (THREE.BufferGeometry | THREE.Material)[] = [];
    // (a part's faces seen through (lookGeometry's `through`): a mesh of them in its own, their alphas
    // their colours', drawn after what is solid)
    const seeThrough = (s: Shown, g: THREE.BufferGeometry) => {
      const t = g.userData.through as THREE.BufferGeometry | undefined;
      if (!t) return;
      const m = new THREE.Mesh(t, new THREE.MeshStandardMaterial({ vertexColors: true, transparent: true, depthWrite: false, side: THREE.DoubleSide, roughness: 0.3, metalness: 0.1 }));
      made.push(t, m.material);
      s.mesh.add(m);
    };
    const mesh = (geometry: THREE.BufferGeometry, material: THREE.Material) => {
      const m = new THREE.Mesh(geometry, material);
      m.matrixAutoUpdate = false;
      m.visible = false;
      scene.add(m);
      made.push(geometry, material);
      return m;
    };
    // (drawn anew only when something changed: a pose, a part made, the camera, the size)
    let dirty = true;
    controls.addEventListener("change", () => (dirty = true));
    // (what is drawn: a body as a stick, its scale how thick, set by the first pose; a part as its
    // file's mesh, in mm, empty until OpenSCAD has made it)
    // (a part's look: its pose's twelve names, then the run's variables its expressions name)
    type From = { r: string; names: string[]; array?: boolean };
    type Look = { dyn: Partial<Record<keyof Dyn, ReturnType<typeof parseMo>>>; stat: Record<string, MoVal>; from: From[] };
    // (the run's values of what a look names: a number, an array's elements, the run's time)
    const live = (from: From[], vals: number[], t?: number) => {
      const out: Record<string, MoVal> = {};
      let k = 0;
      for (const f of from) {
        const v = vals.slice(k, (k += f.names.length));
        if (f.r === "time" && !f.names.length) { if (t !== undefined) out.time = t; }
        else if (v.length && v.every(Number.isFinite)) out[f.r] = f.array ? v : v[0];
      }
      return out;
    };
    // (`inst`: the part's path in the run, an array's element's, `bottle[3]`; a body's)
    type Shown = { inst: string; names: string[]; /** its pose as it stands, read from no run: a workpiece class seen alone */ fixed?: number[]; mesh: THREE.Mesh; scale: number; ready: boolean; /** its look failed: none to wait for */ dead?: boolean; posed: boolean; look?: Look; /** its colour by a number, the expression (the legend's) */ colorBy?: string; /** its material's own colour while the run's is laid over it: back where the run's has no value */ own?: { vertexColors: boolean; color: THREE.Color }; msl?: MslShape; /** a spring's: the length to width its coil was made for */ coiled?: number; path?: string; /** its look's values, OpenSCAD's -D (`part="rod"`): its file made again with them, to export */ defines?: string[]; /** its look's OpenSCAD text: a library part's, of no path, exported from it */ scad?: string; /** an external file's own colours, by face: the shape's colour not laid over them */ painted?: boolean };
    const stick = (b: { name: string; to: boolean }, k: number): Shown => ({ inst: b.name, names: poseNames(b), mesh: mesh(unit, new THREE.MeshStandardMaterial({ color: COLORS[k % COLORS.length], roughness: 0.6 })), scale: 0, ready: true, posed: false });
    const shown: Shown[] = sticks.map(stick);
    // (MultiBody's own looks: a unit shape of each kind, along x from 0 to 1, across y and z from -0.5 to 0.5,
    // placed and sized as the run says, its colour its own; one of each kind and extra, made once)
    const units = new Map<string, THREE.BufferGeometry>();
    const shapeOf = (kind: MslKind, extra: number, coil = 0.1, aspect = 1) => {
      const key = `${kind} ${kind === "cone" || kind === "pipe" || kind === "spring" ? extra : ""} ${kind === "spring" ? `${coil} ${aspect}` : ""}`;
      let g = units.get(key);
      if (g) return g;
      const across = (h: THREE.BufferGeometry) => h.rotateZ(-Math.PI / 2); // (its y along the shape's x)
      if (kind === "box" || kind === "beam") g = new THREE.BoxGeometry(1, 1, 1).translate(0.5, 0, 0);
      else if (kind === "sphere") g = new THREE.SphereGeometry(0.5, 32, 16).translate(0.5, 0, 0);
      // (a cone: its start's diameter the shape's width, its end's `extra` of it)
      else if (kind === "cone") g = across(new THREE.CylinderGeometry(0.5 * Math.max(0, extra), 0.5, 1, 32)).translate(0.5, 0, 0);
      // (a pipe: its hole `extra` of its diameter)
      else if (kind === "pipe" && extra > 0) ((ri) => (g = across(new THREE.LatheGeometry([[ri, 0], [0.5, 0], [0.5, 1], [ri, 1], [ri, 0]].map(([x, y]) => new THREE.Vector2(x, y)), 32))))(0.5 * Math.min(0.98, extra));
      // (a spring: `extra` windings of a wire `coil` of its diameter thick, `aspect` its diameters long: sized by its diameter alone)
      else if (kind === "spring") {
        const n = Math.max(1, Math.round(extra)), r = 0.5 - coil;
        const helix = new THREE.CatmullRomCurve3(Array.from({ length: 16 * n + 1 }, (_, k) => ((t) => new THREE.Vector3(t * aspect, r * Math.cos(2 * Math.PI * n * t), r * Math.sin(2 * Math.PI * n * t)))(k / (16 * n))));
        g = new THREE.TubeGeometry(helix, 32 * n, coil, 8);
      } else g = across(new THREE.CylinderGeometry(0.5, 0.5, 1, 32)).translate(0.5, 0, 0);
      units.set(key, g);
      made.push(g);
      return g;
    };
    const mslShown = (x: (typeof msl)[number]): Shown => {
      const s: Shown = { inst: x.name.slice(0, x.name.lastIndexOf(".")), names: mslShapeNames(x.name), mesh: mesh(x.kind === "file" ? new THREE.BufferGeometry() : shapeOf(x.kind, x.extra), new THREE.MeshStandardMaterial({ roughness: 0.55, metalness: 0.1, side: x.kind === "file" ? THREE.DoubleSide : THREE.FrontSide })), scale: 1, ready: x.kind !== "file", posed: false, msl: x };
      if (x.unknown) say(`${x.name}: shapeType ${/^[^"]*$/.test(x.unknown) && !/^\d+$/.test(x.unknown) ? `${x.unknown} (an expression, not read)` : `"${x.unknown}"`} is not drawn here (MSL's own shapes are, and STL, OBJ and DXF files by modelica:// or file:///): a ${x.kind} of its size stands in`);
      // (an external file that cannot be read: a pale box of its length, width and height stands in, why said)
      if (x.file) void readShape(x.file).then((g) => {
        if (!on) return void g.dispose();
        made.push(g);
        s.mesh.geometry = g;
        // (a file of its own colours: drawn in them, white under them)
        if (g.getAttribute("color")) Object.assign(s.mesh.material as THREE.MeshStandardMaterial, { vertexColors: true, needsUpdate: true }), (s.painted = true), (s.mesh.material as THREE.MeshStandardMaterial).color.set(0xffffff);
        seeThrough(s, g);
        s.ready = true;
        dirty = true;
      }, (e) => {
        if (!on) return;
        say(`${x.name}: ${e instanceof Error ? e.message : String(e)}: a pale box of its length, width and height stands in`);
        s.msl = { ...x, kind: "box", file: undefined };
        s.mesh.geometry = shapeOf("box", 0);
        Object.assign(s.mesh.material as THREE.MeshStandardMaterial, { transparent: true, opacity: 0.35, depthWrite: false, needsUpdate: true });
        s.ready = true;
        dirty = true;
      });
      return s;
    };
    for (const x of msl) shown.push(mslShown(x));
    let on = true;
    // (each drawn thing tinted as the selection says)
    const tintAll = () => {
      for (const s of shown) {
        const want = tinted.current(s.inst) ? PICKED : faulty.current(s.inst) ? FAULTY : 0;
        // (its faces seen through too, a mesh inside its own (seeThrough))
        for (const o of [s.mesh, ...s.mesh.children]) {
          const m = (o as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined;
          if (m?.emissive && m.emissive.getHex() !== want) {
            m.emissive.setHex(want);
            m.emissiveIntensity = want === FAULTY ? 0.9 : want ? 0.5 : 1;
            dirty = true;
          }
        }
      }
    };
    tint.current = tintAll;
    // (a part moved by hand, `nudge`: its meshes and those moving along with it where it goes, over their
    // poses: `d` in its holder's frame's axes turned into the world's, as that frame's R.T says)
    const posedAt = new Map<THREE.Mesh, THREE.Matrix4>();
    let shift: THREE.Matrix4 | null = null, along: string[] = [], held = "", heldT: number[] | null = null;
    const nudged = () => {
      for (const s of shown) {
        const b = posedAt.get(s.mesh);
        if (!b) continue;
        s.mesh.matrix.copy(b);
        if (shift && along.some((n) => inside(s.inst, n))) s.mesh.matrix.premultiply(shift);
      }
      dirty = true;
    };
    // (its axes' T, the world into them: a vector of them in the world's, Tᵀ d; none known: the world's own)
    const turn = (T: number[] | null) => (T && T.length === 9 && T.every(Number.isFinite) ? T : [1, 0, 0, 0, 1, 0, 0, 0, 1]);
    const onNudge = (n: ReturnType<typeof useS.getState>["nudge"]) => {
      if (!preview?.own || preview.saved || given) return; // (a run's, a class's look seen in its properties, the file as saved: not the document's look at its start)
      if (!n) return void ((shift = null), (along = []), nudged());
      // (a look kept from before: not drawn moved on it, but for the edit it is being made anew for)
      if (stale.current && !n.done) return void ((shift = null), nudged());
      along = n.moving;
      // (its holder's axes, or a World's which turn nothing; none known: not drawn moved, as no handles are put on)
      const go = () => {
        const R = heldT && heldT.length === 9 && heldT.every(Number.isFinite) ? heldT : fixedFrame(useS.getState().items, n.frame) ? turn(null) : null;
        if (!R) return void ((shift = null), nudged());
        const w = [0, 1, 2].map((j) => R[j] * n.d[0] + R[3 + j] * n.d[1] + R[6 + j] * n.d[2]);
        shift = new THREE.Matrix4().makeTranslation(w[0], w[1], w[2]);
        nudged();
      };
      // (a handle's: its holder's axes with it, no waiting for them)
      if (n.T?.length === 9 && n.T.every(Number.isFinite)) (held = n.frame), (heldT = n.T);
      if (n.frame !== held) {
        // (another frame's axes: the world's until its own come, not the one before's; as the nudge is
        // then, one cleared or changed meanwhile as it is now; none to be had: the world's)
        held = n.frame;
        heldT = null;
        const now = (T: number[]) => void (on && held === n.frame && ((heldT = T), onNudge(useS.getState().nudge)));
        void pick(frameNames(n.frame).slice(3), atRef.current).then((v) => now(v.map((x) => x ?? NaN)), () => now([]));
      }
      go();
    };
    const unNudge = useS.subscribe((x, was) => void (x.nudge !== was.nudge && onNudge(x.nudge)));
    onNudge(useS.getState().nudge);
    // (the part selected, of the document's own look at its start, not in Real time: handles to move it by,
    // along the world's axes, in mm; what moves along drawn so as it is dragged, its edit on release, `movePart`)
    // (on the document's own view alone: not on a class's look seen in its properties)
    const anchor = new THREE.Object3D(), tc = given ? null : new TransformControls(camera, renderer.domElement);
    let grip: { inst: string; r: number[]; frame: string; moving: string[]; start: THREE.Vector3; T: number[] } | null = null;
    // (how far it is dragged, in its holder's frame's axes: T w, to the mm)
    const dragged = (g: NonNullable<typeof grip>) => ((w, R) => [0, 1, 2].map((i) => Math.round((R[3 * i] * w[0] + R[3 * i + 1] * w[1] + R[3 * i + 2] * w[2]) * 1e3) / 1e3))(anchor.position.clone().sub(g.start).toArray(), turn(g.T));
    if (tc) {
      // (not snapped where it is, to a grid of the world's: how far it is dragged, to the mm, `dragged`)
      scene.add(anchor, tc.getHelper());
      tc.setSize(0.7);
      // (a scene's: dragged as a hand drags them, their events without the pointer's picking; dev builds)
      if (import.meta.env.DEV) Object.assign(window, { scene3dHandles: { tc, anchor } });
      tc.addEventListener("change", () => void (dirty = true));
      tc.addEventListener("objectChange", () => void (grip && useS.setState({ nudge: { inst: grip.inst, frame: grip.frame, d: dragged(grip), moving: grip.moving, T: grip.T } })));
      tc.addEventListener("dragging-changed", (e) => {
        controls.enabled = !e.value && !lent;
        if (e.value || !grip) return;
        const g = grip, d = dragged(g);
        // (nothing edited: the handles back on the part, where it is still drawn; else their next drag counts this one too)
        const back = () => void (anchor.position.copy(g.start), anchor.updateMatrixWorld(), (dirty = true));
        if (d.every((x) => x === 0)) return void (useS.setState({ nudge: null }), back());
        useS.setState({ nudge: { inst: g.inst, frame: g.frame, d, moving: g.moving, done: true } });
        void movePart(g.inst, (r) => r.map((x, i) => Math.round((x + d[i]) * 1e6) / 1e6)).then((err) => void (err && say(err), !useS.getState().nudge?.done && back()));
      });
    }
    let askedFor = 0;
    handles.current = (inst) => {
      if (!tc) return;
      if (tc.dragging && !useS.getState().nudge?.done) useS.setState({ nudge: null });
      tc.detach();
      grip = null;
      dirty = true;
      const st = useS.getState(), me = ++askedFor;
      // (an edit's look not come yet: none, the look drawn is of the model before it; again as it comes)
      // (nor on a look kept from before, made anew or failed: its parts not where the model has them now)
      if (!inst || !preview?.own || preview.saved || st.moMode === "realtime" || st.view !== "diagram" || st.nudge?.done || stale.current) return;
      const m = mountOf(st.items, inst);
      if ("why" in m) return;
      void pick([...frameNames(`${inst}.frame_a`).slice(0, 3), ...frameNames(m.frame).slice(3)], null).then((v) => {
        // (its place and its holder's axes, all of them: none assumed, a move would go along others)
        // (its holder's axes read, or a World's, a Fixed's, which turn nothing, where its run has them not)
        const T = v.slice(3).map((x) => x ?? NaN), axes = T.every(Number.isFinite) ? T : fixedFrame(st.items, m.frame) ? [1, 0, 0, 0, 1, 0, 0, 0, 1] : null;
        if (!on || me !== askedFor || !axes || v.slice(0, 3).some((x) => x == null || !Number.isFinite(x))) return;
        anchor.position.set(v[0]!, v[1]!, v[2]!);
        anchor.updateMatrixWorld();
        grip = { inst, r: "by" in m ? m.r : [0, 0, 0], frame: m.frame, moving: [...movingWith(st.items, inst, m)], start: anchor.position.clone(), T: axes };
        tc.attach(anchor);
        dirty = true;
      });
    };
    // (the scene made anew for whatever reason: its handles on the part selected again)
    ((st) => ((it) => handles.current(it?.t === "sym" ? it.attrs.InstName ?? null : null))(st.sel.length === 1 ? st.items[st.sel[0]] : undefined))(useS.getState());
    // (a part whose file failed in OpenSCAD: what it said, and the bodies inside the part after all, in
    // MultiBody's own looks where they have them, else as sticks)
    const fell = new Set<string>();
    const failed = (p: (typeof parts)[number], why: unknown) => {
      say(`${at(p.inst, p.frame)}: ${why}`);
      // (the bodies at its frame's component, `rod` of `rod.frame_a`, the others' drawn by their Parts; one at
      // the part's own frame, `frame_a`: its bodies at no other of its Parts' frames; the model's own look's:
      // `pendulum` of `pendulum.frame_a`; a class's seen alone, all of it)
      const comp = p.frame.replace(/(^|\.)frame_[ab]$/, ""), key = `${p.inst} ${p.frame}`;
      if (fell.has(key)) return;
      fell.add(key);
      const others = parts.filter((q) => q.inst === p.inst && q.frame !== p.frame).map((q) => q.frame.replace(/(^|\.)frame_[ab]$/, "")).filter(Boolean);
      const homes = p.inst ? p.each.map((e) => (comp ? `${e}.${comp}` : e)) : [comp];
      // (a class seen alone, its part at its own frame: all of it but what its other parts draw)
      const inPart = (n: string) => (whole && !p.inst ? !others.some((o) => inside(n, o)) : homes.some((h) => !!h && inside(n, h)) && !(p.inst && !comp && others.some((o) => p.each.some((e) => inside(n, `${e}.${o}`))))), theirs = mslShapes(names ?? [], ownParts).filter((x) => inPart(x.name));
      for (const x of theirs) shown.push(mslShown(x));
      for (const b of found) if (inPart(b.name) && !theirs.some((x) => inside(x.name, b.name))) shown.push(stick(b, shown.length));
      tintAll();
      dirty = true;
    };
    const has = new Set(names);
    parts.forEach((p) => {
      if (p.error) return;
      // (a part the run has nothing of, an array of none: not there; a frame the run does not have, a
      // frame misnamed in shape3d, its R.T not recorded: said, not a part that never shows)
      // (a workpiece class's look, its parts at no frame: in a run the material flow's, at each workpiece; a
      // class seen alone, a preview's: at its origin, as it stands)
      const loose = !p.frame && !!preview;
      const each = loose ? [p.inst] : p.each, esc = (t: string) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      if (!p.any && !loose) return;
      const miss = loose ? undefined : each.length ? each.flatMap((e) => frameNames(at(e, p.frame))).find((n) => !has.has(n)) : at(p.inst, p.frame);
      if (miss) return failed(p, `the run has no ${miss} (the class's shape3d(parts or frames = ...))`);
      // (an array's elements the run has, `bottle[1].h[1]`, `[2]` …, in order)
      const elements = (base: string) => ((re) => (names ?? []).flatMap((n) => ((m) => (m ? [[+m[1], n] as const] : []))(re.exec(n))).sort((a, b) => a[0] - b[0]).map(([, n]) => n))(new RegExp(`^${esc(base)}\\[(\\d+)\\]$`));
      const dyn = Object.fromEntries((Object.keys(p.dyn) as (keyof Dyn)[]).filter((k) => p.dyn[k]).map((k) => [k, parseMo(p.dyn[k])]));
      const mine = each.map((e) => {
        // (what its look names, as the run has it: a variable of its own, an array's elements, `time` the run's)
        const from = p.refs.map((r) => (r === "time" ? { r, names: [] as string[] } : has.has(at(e, r)) ? { r, names: [at(e, r)] } : { r, names: elements(at(e, r)), array: true }));
        // (the model's own look's part: the component at its frame, `pendulum` of `pendulum.frame_a`, to select)
        const s: Shown = { inst: e || p.frame.replace(/\.frame_[ab]$/, ""), path: p.path, defines: p.defines, scad: p.scad, names: [...(loose ? [] : frameNames(at(e, p.frame))), ...from.flatMap((f) => f.names)], fixed: loose ? [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1] : undefined, mesh: mesh(new THREE.BufferGeometry(), new THREE.MeshStandardMaterial()), scale: 0.001, ready: false, posed: false, look: { dyn, stat: p.stat, from }, colorBy: p.dyn.color && !p.dyn.color.trim().startsWith("{") ? p.dyn.color.trim() : undefined };
        shown.push(s);
        return s;
      });
      // (a part seen through, its opacity set: OpenSCAD's own mesh, a union's insides not in it)
      void scadPart(p.scad, p.defines, { path: p.path, mass: p.made || !!p.into, exact: !!p.dyn.opacity }).then((r) => {
        if (!on) return;
        if (!r.look) return void mine.forEach((s) => (s.dead = true)), failed(p, r.error);
        if (r.warn) say(`${at(p.inst, p.frame)}: ${r.warn}`);
        // (its arrays shared by another part of the same file and values: copied, its colours made linear
        // here (OpenSCAD's are sRGB, three.js works in linear ones), its faces seen through apart)
        const pos = r.look.pos, col = r.look.col, g = lookGeometry(r.look);
        made.push(g);
        // (its mass properties, once for all of an array's: of the mesh, its frame's axes, m and kg)
        // (one that names what it is made of, its value not worked out, `density = rhoGlass` of none: no
        // mass, said; not its volume for one)
        if (p.made && !(p.mass > 0 || p.density > 0)) say(`${at(p.inst, p.part)}: what it is made of (its density, its mass) not worked out: no mass of it`);
        // (its volume into a parameter of a mass, `into = "mEmpty"` in kg, of nothing it is made of: none)
        else if (p.into && !p.made && /^(k?g|mg|t)$/.test(p.unit)) say(`${at(p.inst, p.part)}: ${p.into} is a mass, and it says nothing it is made of (density = …, mass = …): no mass of it`);
        else if (p.into || (p.body && (p.density || p.mass))) {
          // (the core's of its shapes, a union's overlaps once; OpenSCAD's mesh's own where it made it)
          const { volume, cm, J } = r.look.mass ?? massOf(pos), rho = p.mass ? p.mass / volume : p.density;
          if (volume > 0) setMasses((had) => [...had.filter((x) => !(x.inst === p.inst && x.part === p.part)), { inst: p.inst, part: p.part, body: p.into ? "" : p.body, into: p.into, unit: p.unit, was: p.was, m: rho * volume, volume, cm, I: J.map((r) => r.map((x) => x * rho)) }]);
        }
        // (one mesh for all of an array's parts, a material each: its opacity its own)
        for (const s of mine) {
          s.mesh.geometry = g;
          s.mesh.material = new THREE.MeshStandardMaterial({ vertexColors: !!col, color: col ? 0xffffff : 0xb0b4ba, roughness: 0.55, metalness: 0.1 });
          made.push(s.mesh.material);
          seeThrough(s, g);
          s.ready = true;
        }
        tintAll();
        dirty = true;
      }).catch((x) => on && (mine.forEach((s) => (s.dead = true)), failed(p, x)));
    });
    // (its size again: the camera on all once more, unless moved by hand; one of no size framed then)
    let reframe = () => {};
    const fit = () => {
      const w = el.clientWidth, h = el.clientHeight;
      renderer.setSize(w, h);
      camera.aspect = w / Math.max(h, 1);
      camera.updateProjectionMatrix();
      dirty = true;
      reframe();
    };
    const size = new ResizeObserver(fit);
    size.observe(el);
    fit();

    // (the poses asked for once a frame while the run goes, one question at a time; once more at its end.
    // The camera takes in all the bodies and parts have been anywhere, until it is moved by hand; the
    // first pose sets how thick a link is drawn and the floor's grid)
    let thick = 0, asking = false, asks = 0, drawn = 0, wait = 3000, asked = false, byHand = false, last = "", askedAt: unknown = null, askedWhen: number | null | undefined, shownWhen: number | null | undefined, grid: THREE.GridHelper | null = null;
    const seen = new THREE.Box3();
    // (away from its target from the start: moved by hand before the first pose, it has a distance to zoom)
    camera.position.set(...(VIEWS.iso(zUp) as [number, number, number])).normalize();
    // (as it was moved by hand in this document's scene before: so again)
    const docNow = useS.getState().doc;
    if (kept.current?.doc === docNow && kept.current.zUp === zUp) camera.position.fromArray(kept.current.pos), controls.target.fromArray(kept.current.target), (byHand = true);
    // (a scene's: the camera put where it looks from and at, as a hand would; dev builds)
    if (import.meta.env.DEV) Object.assign(window, { scene3dCamera: (pos: number[], target: number[]) => void (camera.position.fromArray(pos), controls.target.fromArray(target), controls.update(), (byHand = true), (dirty = true)) });
    // (the floor under all that has been seen, as big as it is across, in 20 squares; the camera on all of
    // it, from the view chosen or its scene's own, until it is moved by hand)
    const frame = () => {
      // (none while it has no size: a pane squeezed to nothing, its aspect 0, the camera's distance NaN)
      if (seen.isEmpty() || !el.clientWidth || !el.clientHeight) return;
      const size = seen.getSize(new THREE.Vector3()), c = seen.getCenter(new THREE.Vector3());
      if (grid) {
        const across = niceSize(Math.max(size.x, zUp ? size.y : size.z, 0.1) * 1.5);
        grid.scale.setScalar(across);
        grid.position.set(c.x, zUp ? c.y : seen.min.y - across * 1e-3, zUp ? seen.min.z - across * 1e-3 : c.z);
      }
      dirty = true;
      if (byHand) return;
      const dir = new THREE.Vector3(...VIEWS[chosen.current === "auto" ? autoView(size.toArray(), zUp) : chosen.current](zUp)).normalize();
      // (a scene of next to no size, its bodies all at one point: framed as 0.5 m across, as `thick` takes it)
      const box = seen.clone().expandByScalar(Math.max(0, 0.25 - size.length() / 2));
      controls.target.copy(c);
      camera.position.copy(c).addScaledVector(dir, Math.max(fitDistance(box.min.toArray(), box.max.toArray(), dir.toArray(), camera.up.toArray(), camera.fov, camera.aspect), 0.05));
    };
    reframe = () => void (!byHand && frame());
    toView.current = (v) => {
      if (v !== "fit") chosen.current = v;
      byHand = false;
      frame();
    };
    // (the material flow's workpieces, fabelica#29: cubes as the run's record has them at the time
    // asked, one mesh each by its id, made as it first comes and taken out once it is gone; they come
    // and go and move while every part stands, so drawn apart from the parts' poses; kind 2 blue)
    const cubes = new Map<number, THREE.Mesh>(), cubeLook = new THREE.MeshStandardMaterial({ color: 0xd97706, roughness: 0.5 }), cubeLook2 = new THREE.MeshStandardMaterial({ color: 0x2563eb, roughness: 0.5 });
    made.push(cubeLook, cubeLook2, unit);
    let cubesWere = "";
    // (a workpiece of a class, a bottle: its look's parts (its glass, its content), made once for the
    // run, drawn at its bottom's middle, its content as full as it is; until they are made, or
    // where it has no look, a box or cylinder of its size)
    type WpPart = { name: string; g?: THREE.BufferGeometry; mat: THREE.MeshStandardMaterial; mat2: THREE.MeshStandardMaterial };
    type WpLook = { size: number[]; shape: number; parts: WpPart[]; plain?: THREE.BufferGeometry };
    type WpClass = { name: string; shape: number; size: number[]; look?: { scad: string; parts: { name: string; opacity?: string }[]; units?: [string, string][]; error?: string; path?: string }; values: [string, MoVal][] };
    const classes = new Map<number, WpLook>(), groups = new Map<number, THREE.Group>(), plain = new THREE.MeshStandardMaterial({ color: 0x9ca3af, roughness: 0.5 }), plain2 = new THREE.MeshStandardMaterial({ color: 0x7fa0d8, roughness: 0.5 });
    made.push(plain, plain2);
    let looksOf: number | null = null, lastWps: Wp[] = [];
    const loadLooks = (run: number) => {
      if (looksOf === run) return;
      looksOf = run;
      void invoke<WpClass[]>("mo_workpiece_looks", { run }).then((cs) => {
        if (!on) return;
        cs.forEach((c, k) => {
          const look: WpLook = { size: c.size, shape: c.shape, parts: [] };
          classes.set(k + 1, look);
          if (!c.look || c.look.error) return;
          const val = new Map(c.values), defines = scadDefines(c.look.scad, (n) => val.get(n), c.look.units ?? []), scad = c.look.scad;
          for (const p of c.look.parts) {
            const op = Number(p.opacity), mat = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.3, ...(op > 0 && op < 1 ? { transparent: true, opacity: op, depthWrite: false } : {}) });
            // (a kind 2's tinted blue, its colours times a light blue, as the cubes' kind 2 is blue)
            const mat2 = mat.clone();
            mat2.color.setHex(0x7fb0ff);
            made.push(mat, mat2);
            const part: WpPart = { name: p.name, mat, mat2 };
            look.parts.push(part);
            // (one OpenSCAD could not make: said, its stand-in kept)
            const failed = (why: string) => say(`${c.name}: its look's part ${p.name}: ${why}`);
            void scadPart(scad, [...defines, `part=${JSON.stringify(p.name)}`], { path: c.look.path, exact: Number(p.opacity) > 0 && Number(p.opacity) < 1 }).then((r) => {
              if (!on) return;
              if (!r.look) return void failed(r.error ?? "not made");
              const pos = r.look.pos.slice(), col = r.look.col?.slice() ?? null, g = new THREE.BufferGeometry();
              g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
              if (col) {
                const c = new THREE.Color();
                for (let i = 0; i < col.length; i += 3) col.set(c.setRGB(col[i], col[i + 1], col[i + 2], THREE.SRGBColorSpace).toArray(), i);
                g.setAttribute("color", new THREE.BufferAttribute(col, 3));
              } else {
                // (no colours in its file: a plain grey, as a part's, not black)
                for (const [m, hex] of [[mat, 0xb0b4ba], [mat2, 0x7fa0d8]] as const) {
                  m.vertexColors = false;
                  m.color.setHex(hex);
                  m.needsUpdate = true;
                }
              }
              g.computeVertexNormals();
              // (OpenSCAD's mm to m)
              g.scale(0.001, 0.001, 0.001);
              made.push(g);
              part.g = g;
              cubesWere = "";
              workpieces(lastWps);
            });
          }
        });
        cubesWere = "";
        workpieces(lastWps);
      }, () => {});
    };
    const groupOf = (id: number, cls: number, kind: number) => {
      let grp = groups.get(id);
      if (!grp) {
        grp = new THREE.Group();
        grp.matrixAutoUpdate = false;
        scene.add(grp);
        groups.set(id, grp);
      }
      const look = classes.get(cls), ready = look?.parts.filter((p) => p.g) ?? [];
      // (its look's parts as they come; a box or cylinder of its size until then)
      const want = ready.length ? ready.map((p) => p.name) : ["plain"];
      if (grp.children.map((c) => c.name).join() !== want.join()) {
        grp.clear();
        if (ready.length) for (const p of ready) {
          const m = new THREE.Mesh(p.g, kind === 2 ? p.mat2 : p.mat);
          m.name = p.name;
          m.matrixAutoUpdate = false;
          grp.add(m);
        } else if (look) {
          // (one for all of the class's workpieces, made once)
          const [l, w, h] = look.size;
          if (!look.plain) made.push((look.plain = look.shape === 1 ? new THREE.CylinderGeometry(l / 2, l / 2, h, 24).rotateX(Math.PI / 2).translate(0, 0, h / 2) : new THREE.BoxGeometry(l, w, h).translate(0, 0, h / 2)));
          const m = new THREE.Mesh(look.plain, kind === 2 ? plain2 : plain);
          m.name = "plain";
          m.matrixAutoUpdate = false;
          grp.add(m);
        }
      }
      return grp;
    };
    type Wp = [number, number[], number[], number, number, number, number];
    const workpieces = (all: Wp[]) => {
      lastWps = all;
      const now = JSON.stringify(all);
      if (now === cubesWere) return;
      cubesWere = now;
      const here = new Set<number>();
      for (const [id, p, q, size, kind, cls, full] of all) {
        here.add(id);
        const at = new THREE.Vector3(p[0], p[1], p[2]), turn = new THREE.Quaternion(q[1], q[2], q[3], q[0]);
        if (cls > 0) {
          const grp = groupOf(id, cls, kind), h = classes.get(cls)?.size[2] ?? 0;
          // (its bottom's middle: its middle less half its height along its own z)
          grp.matrix.compose(at, turn, new THREE.Vector3(1, 1, 1)).multiply(new THREE.Matrix4().makeTranslation(0, 0, -h / 2));
          grp.matrixWorldNeedsUpdate = true;
          for (const c of grp.children) c.matrix.makeScale(1, 1, c.name === "content" ? Math.max(full, 1e-4) : 1), (c.visible = c.name !== "content" || full > 0);
          grp.visible = true;
          continue;
        }
        let m = cubes.get(id);
        // (its geometry and material the ones all cubes share, kept for the scene's end: not each a
        // copy of them in `made` as a cube comes again)
        if (!m) {
          m = new THREE.Mesh(unit, kind === 2 ? cubeLook2 : cubeLook);
          m.matrixAutoUpdate = false;
          scene.add(m);
          cubes.set(id, m);
        }
        m.matrix.compose(at, turn, new THREE.Vector3(size, size, size));
        m.visible = true;
      }
      // (one gone: out of the scene, not kept hidden, a long run's thousands; made again where a
      // time asked has it)
      for (const [id, m] of cubes) if (!here.has(id)) scene.remove(m), cubes.delete(id);
      for (const [id, g] of groups) if (!here.has(id)) scene.remove(g), groups.delete(id);
      dirty = true;
    };
    // (`at`: a time of its own, an export's, not the cursor's, which a playback moves meanwhile)
    const ask = (at?: number) => {
      // (one not answered, a request the webview lost under a long run's load (WebView2, fabelica#42): given
      // up after twice as long as the last answer took, 3 s to 10 s, and asked anew, not taken for asked (a
      // paused run's or a cursor's time asked again); an answer drawn where none after it has been; while
      // an export has the view, its own answers only)
      // ponytail: a backend slower than 10 s for each answer gets one more request every 10 s; count those
      // under way if that is ever seen
      const mine = ++asks, began = performance.now(), own = at !== undefined;
      const lost = setTimeout(() => void (mine === asks && ((asking = false), (askedAt = {}), (askedWhen = undefined))), wait);
      asking = true;
      // (what is drawn as it is asked: sticks added meanwhile are asked for next time)
      const end = ended.current || paused.current, these = shown.slice(), when = at === undefined ? atRef.current : at;
      askedAt = tick.current;
      askedWhen = when;
      return Promise.all([pick(these.flatMap((s) => s.names), when), invoke<Wp[]>("mo_workpieces", { run: id, at: when ?? null }).catch(() => [] as Wp[])]).then(([v, wps]) => {
        clearTimeout(lost);
        // (learnt from each answer, a late one's too: 10 s at most, a lost one's answer minutes later no harm)
        wait = Math.min(10000, Math.max(3000, 2 * (performance.now() - began)));
        if (mine === asks) asking = false;
        if (mine < drawn || (lent && !own)) return;
        drawn = mine;
        shownWhen = when;
        if (!on) return;
        if (!preview && id != null && wps.some((w) => w[5] > 0)) loadLooks(id);
        workpieces(preview ? [] : wps);
        // (a look kept from before whose run is let go now: none kept, not an empty view under its note)
        if (v.length && v.every((x) => x == null) && stale.current && preview && preview === lastLook.current) return void setDocLook((d) => (d.p === preview ? { err: d.err } : d));
        // (asked once the run was over or paused: its last poses; asked so even where it has none, not
        // again until it goes on)
        asked = end;
        // (the same poses, a run paused, and nothing made meanwhile: nothing drawn anew; the run's time
        // too where a look reads it, `visible = time > 5` in a scene that stands still)
        const t = when ?? (tick.current as { t?: number } | null)?.t;
        const now = JSON.stringify(these.some((it) => it.look?.from.some((f) => f.r === "time")) ? [v, t] : v), fresh = these.some((it) => it.ready && !it.posed);
        for (const it of these) it.posed ||= it.ready;
        if (now === last && !fresh) return;
        last = now;
        let k = 0;
        const poses = these.map((s) => [...(s.fixed ?? []), ...s.names.map(() => v[k++] ?? NaN)]);
        // (a part's look now: what its expressions say with the run's values)
        const looks = these.map((it, i) => it.look && lookOf(it.look, live(it.look.from, poses[i].slice(12), t)));
        // (the colour scales the parts drawn now are on, each once: the legend)
        const legendNow = new Set<string>();
        // (a frame's origin, a link's frame_b's: the first three values and, for a stick of a link, its
        // last three; a part not drawn, a bottle off the belts, not: the camera follows what is seen)
        poses.forEach((p, i) => { if (looks[i]?.visible !== false) for (const j of these[i].look || these[i].msl ? [0] : [0, 12]) if (j + 2 < p.length && p.slice(j, j + 3).every(Number.isFinite)) seen.expandByPoint(new THREE.Vector3(p[j], p[j + 1], p[j + 2])); });
        if (seen.isEmpty()) return;
        dirty = true;
        if (!thick) {
          const s = Math.max(seen.getSize(new THREE.Vector3()).length(), 0.5);
          thick = s * 0.025;
          grid = new THREE.GridHelper(1, 20, 0x8a919c, 0x5a606a);
          (grid.material as THREE.Material).transparent = true;
          (grid.material as THREE.Material).opacity = 0.35;
          if (zUp) grid.rotation.x = Math.PI / 2;
          const axes = new THREE.AxesHelper(s * 0.15);
          scene.add(grid, axes);
          made.push(grid.geometry, grid.material as THREE.Material, axes.geometry, axes.material as THREE.Material);
        }
        poses.forEach((p, j) => {
          const it = these[j], pose = it.look ? p.slice(0, 12) : p, look = looks[j];
          if (it.msl) {
            // (sized as the run says, its colour too: a prismatic's box as long as it is out; of no size, not drawn.
            // An external file: its coordinates in metres in the shape's frame, MSL's, not sized; a spring: its coil
            // round, its height (twice its wire) made into the wire's thickness, at its first pose)
            const file = it.msl.kind === "file" && it.msl.extra !== 1, spring = it.msl.kind === "spring";
            it.mesh.visible = it.ready && p.every(Number.isFinite) && (file || (p[21] > 1e-9 && p[22] > 1e-9 && p[23] > 1e-9));
            // (a spring's coil made for its length to its width, in steps of a tenth, as long and round as it is, anew
            // as it stretches to another step: sized by its width alone, its wire round; a few of each kept, not one a frame.
            // A BodyCylinder's pipe: its hole its share of its width, at its first pose)
            const step = (x: number, by: number) => by ** Math.round(Math.log(x) / Math.log(by));
            const aspect = spring ? step(p[21] / p[22], 1.1) : 0;
            if (spring && it.mesh.visible && it.coiled !== aspect) (it.coiled = aspect), (it.mesh.geometry = shapeOf("spring", it.msl.extra, Math.round(Math.min(0.2, Math.max(0.01, p[23] / 4 / p[22])) * 200) / 200, aspect));
            if (it.msl.inner && it.mesh.visible && !it.coiled) (it.coiled = 1), (it.mesh.geometry = shapeOf("pipe", Math.round(Math.min(0.98, it.msl.inner / p[22]) * 100) / 100));
            if (it.mesh.visible) {
              // (a spring's coil `aspect` widths long: its length exact, round within its step)
              it.mesh.matrix.fromArray(mslMatrix(file ? [...p.slice(0, 21), 1, 1, 1, ...p.slice(24)] : spring ? [...p.slice(0, 21), p[21] / aspect, p[22], p[22], ...p.slice(24)] : p));
              const m = it.mesh.material as THREE.MeshStandardMaterial, c = new THREE.Color().setRGB(p[24] / 255, p[25] / 255, p[26] / 255, THREE.SRGBColorSpace);
              if (!it.painted && !m.color.equals(c)) m.color.copy(c);
              const g = it.mesh.geometry;
              if (!g.boundingBox) g.computeBoundingBox();
              seen.union(new THREE.Box3().copy(g.boundingBox!).applyMatrix4(it.mesh.matrix));
            }
            return;
          }
          // (scaled to nothing, a bottle empty: not drawn, not a flat face its normals lost in a matrix of no inverse)
          it.mesh.visible = it.ready && pose.every(Number.isFinite) && (look?.visible ?? true) && !look?.scale?.some((k) => Math.abs(k) < 1e-9);
          if (it.mesh.visible) it.mesh.matrix.fromArray(scaled(place(pose, it.scale || thick), look?.scale));
          if (look && it.mesh.visible) {
            const m = it.mesh.material as THREE.MeshStandardMaterial, op = look.opacity ?? 1;
            if (m.opacity !== op) Object.assign(m, { opacity: op, transparent: op < 1, depthWrite: op >= 1, needsUpdate: true });
            // (its colour as the run has it now: over its file's own colours)
            if (look.color) {
              const c = new THREE.Color().setRGB(look.color[0] / 255, look.color[1] / 255, look.color[2] / 255, THREE.SRGBColorSpace);
              it.own ??= { vertexColors: m.vertexColors, color: m.color.clone() };
              if (m.vertexColors) Object.assign(m, { vertexColors: false, needsUpdate: true });
              if (!m.color.equals(c)) m.color.copy(c);
            } else if (it.own) {
              // (no value of it now, not recorded there: its own colours again, a painted STL's faces)
              Object.assign(m, { vertexColors: it.own.vertexColors, needsUpdate: true });
              m.color.copy(it.own.color);
              it.own = undefined;
            }
            if (look.range && it.colorBy) legendNow.add(JSON.stringify([it.colorBy, ...look.range]));
          }
          // (a part's mesh where it is: the camera takes it in whole, a conveyor's length beyond its frame)
          if (it.mesh.visible && it.scale) {
            const g = it.mesh.geometry;
            if (!g.boundingBox) g.computeBoundingBox();
            seen.union(new THREE.Box3().copy(g.boundingBox!).applyMatrix4(it.mesh.matrix));
          }
        });
        // (the legend anew only where its scales changed, not each frame)
        const key = [...legendNow].sort().join(";");
        if (key !== legendKey.current) (legendKey.current = key), setLegend([...legendNow].sort().map((x) => JSON.parse(x) as [string, number, number]));
        // (as posed, the moved part's over them again)
        for (const it of these) if (it.mesh.visible) posedAt.set(it.mesh, it.mesh.matrix.clone());
        nudged();
        frame();
      }).catch((e) => {
        clearTimeout(lost);
        if (mine === asks) asking = false;
        if (mine < drawn || (lent && !own)) return;
        // (an export's failed: stopped, not a frame of the poses before written)
        if (at !== undefined) throw e;
      });
    };
    // (a click on a part: the diagram's part it is in selected, itself tinted; on nothing: none. A
    // right click, or ctrl-click: that and its menu. Not a drag: the camera's)
    const ray = new THREE.Raycaster(), ndc = new THREE.Vector2();
    const hitAt = (e: MouseEvent) => {
      const r = renderer.domElement.getBoundingClientRect();
      ndc.set(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1);
      ray.setFromCamera(ndc, camera);
      // (its faces seen through too, a mesh inside its own (seeThrough): a glass of them all picked)
      const seenNow = shown.filter((s) => s.mesh.visible), h = ray.intersectObjects(seenNow.map((s) => s.mesh), true)[0];
      return h && seenNow.find((s) => s.mesh === h.object || s.mesh === h.object.parent);
    };
    const choose = (s?: Shown) => {
      // (a part's class in a corner: itself tinted, nothing of the document's selected)
      if (!mine) {
        tinted.current = s ? (n) => inside(n, s.inst) : () => false;
        tintAll();
        return -1;
      }
      const { items } = useS.getState(), i = s ? items.findIndex((x) => x.t === "sym" && x.attrs.InstName === topOf(s.inst)) : -1, next = i >= 0 ? [i] : [];
      picked.current = s ? { inst: s.inst, sel: JSON.stringify(next) } : null;
      toDoc({ what: "sel", sel: next });
      return i;
    };
    const lookAt = (s: Shown) => {
      const g = s.mesh.geometry;
      if (!g.boundingBox) g.computeBoundingBox();
      const b = new THREE.Box3().copy(g.boundingBox!).applyMatrix4(s.mesh.matrix), c = b.getCenter(new THREE.Vector3()), size = Math.max(b.getSize(new THREE.Vector3()).length(), 0.05);
      const d = camera.position.clone().sub(controls.target).normalize();
      byHand = true;
      controls.target.copy(c);
      camera.position.copy(c).addScaledVector(d, size * 2.5);
      dirty = true;
    };
    const menuOf = (s: Shown | undefined, i: number): MenuItem[] => {
      // (the camera on all again, as it was before it was moved by hand: asked once more, a run paused too)
      const all: MenuItem = { label: "Fit all in view", run: () => toView.current("fit") };
      // (a run's, not a look at its start's: its animation as a video, as a glTF)
      const exporting: MenuItem[] = preview ? [] : [{ label: "Export animation…", run: () => openExport.current() }];
      // (a look of the model's own, in OpenSCAD, made of MultiBody's as they are now: none yet, the model saved)
      // (of its Bodies' looks: a joint's, a FixedTranslation's alone, none to make it of)
      const make: MenuItem[] = !stale.current && mine && lookOwners().length && !parts.some((p) => !p.inst) && docDir() ? ["-", { label: "Make its look in OpenSCAD", run: () => void makeLook() }] : [];
      if (!s) return [all, ...exporting, ...make];
      // (its OpenSCAD file, a look's or a Fixture's, made with its values: as STEP or STL, fabelica#35)
      // (a library part's look, its file the app's copy and not named to the view: by its text)
      const scad = s.path && /\.scad$/i.test(s.path) ? { file: s.path, defines: s.defines ?? [] } : !s.path && s.scad ? { file: "", text: s.scad, defines: s.defines ?? [] } : s.msl?.file && /\.scad([?#].*)?$/i.test(s.msl.file) ? { file: s.msl.file, defines: [] } : null;
      const shape: MenuItem[] = scad ? (["step", "stl"] as const).map((ext) => ({ label: `Export as ${ext.toUpperCase()}…`, run: () => void exportShape(topOf(s.inst), scad, ext) })) : [];
      if (!mine) return [{ label: "Look at it", run: () => lookAt(s) }, ...shape, "-", all];
      const st = useS.getState(), it = st.items[i], top = topOf(s.inst), of = s.inst === top ? "" : ` of ${top}`;
      const part: MenuItem[] = it?.t !== "sym" ? [] : [
        ...(st.moMode === "realtime" ? [{ label: `Faceplate${of}`, run: () => toDoc({ what: "faceplate", inst: top }) }] : []),
        { label: `Open class${of}`, run: () => void openClass(it.sym) },
        { label: `Edit${of}…`, run: () => toDoc({ what: "edit", index: i }) },
        "-",
      ];
      // (its frame's origin, x y z: the first three of its pose's names)
      const plot: MenuItem = { label: `Plot ${s.inst}'s position`, run: () => toDoc({ what: "trace", names: s.names.slice(0, 3), unit: "m" }) };
      const mass: MenuItem[] = stale.current ? [] : massesNow.current.filter((x) => (x.inst ? x.inst === pattern(s.inst) : x.body === s.inst) && massItem(st.items, x) >= 0).map((x) => ({ label: x.into ? `${x.into} = ${four(intoValue(x))} ${x.unit} into the model` : `${x.body}'s mass into the model`, run: () => intoModel(x) }));
      const edit: MenuItem[] = s.path && /\.scad$/i.test(s.path) ? [{ label: "Edit its look (OpenSCAD)", run: () => void invoke("open_look", { path: s.path }).catch((e) => say(String(e))) }] : [];
      return [...part, plot, ...mass, ...edit, ...shape, { label: "Look at it", run: () => lookAt(s) }, "-", all, ...exporting, ...make];
    };
    // (a part's OpenSCAD file as STEP (exact faces) or STL, where the user picks, beside the model; mm)
    const exportShape = async (name: string, scad: { file: string; text?: string; defines: string[] }, ext: "step" | "stl") => {
      const { libraries, path } = useS.getState(), dir = dirOf(path);
      const picked = await save({ defaultPath: `${dir ? `${dir}/` : ""}${name}.${ext}`, filters: [ext === "step" ? { name: "STEP (exact solid)", extensions: ["step", "stp"] } : { name: "STL", extensions: ["stl"] }] });
      if (!picked) return;
      // (a name typed without its extension, which a Linux dialog does not add: given it, the core
      // writes by the extension)
      const out = /\.(step|stp|stl)$/i.test(picked) ? picked : `${picked}.${ext}`;
      // (what the core writes, by the name's extension: `x.stl` typed in the STEP dialog an STL)
      const as = /\.stl$/i.test(out) ? "stl" : "step";
      // (done a note, not the red of what went wrong)
      setNote({ text: `${name}: writing ${as.toUpperCase()}…` });
      // (what its file warned of, its echoes not, as a look's and a Fixture's are said)
      await invoke<string>("mo_shape_export", { file: scad.file, defines: scad.defines, out, dir, libraries, scad: scad.text ?? null }).then((said) => ((n) => setNote({ text: `${name} written as ${as === "step" ? "STEP, an exact solid" : "STL"} (mm): ${out}${n ? `\n${n}` : ""}` }))(said.split("\n").filter((l) => l && !l.includes("ECHO: ")).join("\n")), (e) => (setNote(null), say(`${name} not written as ${as.toUpperCase()}: ${String(e)}`)));
    };
    // (the model's bodies with MultiBody's looks, as they are now: an OpenSCAD file of them beside the
    // model, its parts at their frames, the model's annotation naming it)
    const lookOwners = () => found.filter((b) => msl.some((x) => inside(x.name, b.name)));
    const makeLook = async () => {
      const st = useS.getState(), owners = lookOwners();
      const of = (b: { name: string }) => msl.filter((x) => inside(x.name, b.name));
      // (a CAD file's shape: none in a look of OpenSCAD's, which would leave it out of the view once made)
      const cad = owners.flatMap((b) => of(b).filter((x) => x.kind === "file").map((x) => x.name));
      if (cad.length) return say(`Its look not made: ${cad.join(", ")} ${cad.length > 1 ? "are" : "is"} drawn from a CAD file (or stand${cad.length > 1 ? "" : "s"} in for one not read), which a look of OpenSCAD cannot hold yet; the model's MultiBody looks draw it as it is.`);
      const v = await pick(owners.flatMap((b) => [...frameNames(`${b.name}.frame_a`), ...of(b).flatMap((x) => mslShapeNames(x.name))]), atRef.current);
      // (a value the run has not, its record gone or a name it lacks: no file of zeros, said)
      if (v.some((x) => x == null || !Number.isFinite(x))) return say("Its look not made: the run has not each of its bodies' looks now. Run it again, then make it.");
      let k = 0;
      const got = owners.map((b) => ({ frame: `${b.name}.frame_a`, pose: v.slice(k, (k += 12)).map(Number), shapes: of(b).map((x) => ((vs) => ({ kind: x.kind, extra: x.inner ? Math.min(0.98, x.inner / vs[22]) : x.extra, file: x.file, v: vs }))(v.slice(k, (k += 27)).map(Number))) }));
      const model = (st.path ?? "").split(/[\\/]/).pop()!.replace(/\.mo$/i, "");
      const err = await (lookSink ?? makeLookOn)({ base: st.items, scad: lookScad(model, got), parts: got.map((b) => b.frame) });
      if (err) return say(err);
      setNote({ text: `${model}.scad made beside the model, of its bodies' looks as they are now: run it again to see it drawn from it; edit it, the view follows the file as it is saved.`, path: (st.path ?? "").replace(/\.mo$/i, ".scad") });
    };
    // (lent to an animation's export, export3d: posed at a run's time, its camera kept where it is, not
    // following what its poses show; drawn at a size, one pixel a pixel; as it was again when done)
    // (made anew meanwhile, a run, an edit, its WebGL let go: the export stopped, said, nothing drawn of what is gone)
    let lent: { byHand: boolean; seen: THREE.Box3 } | null = null, gone = false;
    const still = () => {
      if (gone) throw new Error("the 3D view was made anew meanwhile (a run, an edit): the export stopped; export again");
    };
    exporter.current = {
      async whole() {
        // (one whose look failed: none to wait for, drawn as the view draws it, its bodies)
        const making = () => shown.filter((s) => !s.ready && !s.dead);
        for (let k = 0; k < 600 && making().length; k++) await new Promise((r) => setTimeout(r, 100));
        return [...new Set(making().map((s) => s.inst || "a part"))];
      },
      camera: () => camera,
      async at(t) {
        still();
        // (its camera as it was asked: not turned by hand meanwhile, a video's view changing in it)
        if (!lent) (lent = { byHand, seen: seen.clone() }), (byHand = true), (controls.enabled = false);
        while (asking) await new Promise((r) => setTimeout(r, 5));
        if (shownWhen !== t) await ask(t);
        still();
      },
      draw(w, h) {
        still();
        // (on the view's own ground, as it is seen: not the canvas's nothing, which a video makes black)
        renderer.setClearColor(new THREE.Color().setStyle(getComputedStyle(el).backgroundColor), 1);
        renderer.setPixelRatio(1);
        renderer.setSize(w, h, false);
        camera.aspect = w / h;
        camera.updateProjectionMatrix();
        renderer.render(scene, camera);
        return renderer.domElement;
      },
      // (a part's faces seen through, a mesh inside its own (seeThrough): a node of their own at its pose)
      meshes: () => shown.filter((s) => s.ready).flatMap((s) => [s.mesh, ...s.mesh.children.filter((c): c is THREE.Mesh => c instanceof THREE.Mesh).map((c) => Object.defineProperties(new THREE.Mesh(c.geometry, c.material), { matrix: { value: s.mesh.matrix }, visible: { get: () => s.mesh.visible } }))].map((mesh) => ({ name: s.inst || "part", mesh }))),
      done() {
        if (gone) return;
        // (what was seen before it: the camera framed as it was, not on all the export went through)
        if (lent) (byHand = lent.byHand), seen.copy(lent.seen), (lent = null), (controls.enabled = true);
        renderer.setClearColor(0x000000, 0);
        renderer.setPixelRatio(devicePixelRatio);
        fit();
      },
    };
    let down: { x: number; y: number; menu: boolean } | null = null;
    // (a press on a handle is the handle's: no click on a part, the camera not moved by hand)
    const onDown = (e: PointerEvent) => void (down = tc?.axis || tc?.dragging ? null : { x: e.clientX, y: e.clientY, menu: e.button === 2 || (e.button === 0 && e.ctrlKey) });
    // (moved by hand: dragged or zoomed; a click, which selects, not)
    const onMove = (e: PointerEvent) => void (down && Math.hypot(e.clientX - down.x, e.clientY - down.y) > 4 && (byHand = true));
    const onWheel = () => void (byHand = true);
    // (a double click on a part: the camera on it)
    const onDouble = (e: MouseEvent) => ((s) => s && lookAt(s))(hitAt(e));
    const onUp = (e: PointerEvent) => {
      const d = down;
      down = null;
      if (!d || Math.hypot(e.clientX - d.x, e.clientY - d.y) > 4) return;
      const s = hitAt(e), i = choose(s);
      if (d.menu) openMenu(e.clientX, e.clientY, menuOf(s, i));
    };
    renderer.domElement.addEventListener("pointerdown", onDown);
    renderer.domElement.addEventListener("pointerup", onUp);
    renderer.domElement.addEventListener("pointermove", onMove);
    renderer.domElement.addEventListener("wheel", onWheel);
    renderer.domElement.addEventListener("dblclick", onDouble);
    tintAll();
    renderer.setAnimationLoop(() => {
      // (nothing to ask for, every part failed: not the run's records locked for it once a frame)
      // (not again of a look kept from before, being made anew: its run may be let go meanwhile, drawn as it
      // was; a scene made anew meanwhile, its first poses all the same)
      // (none of its own while lent to an export: its poses the export's times', not a playback's going on)
      if (!lent && !asking && shown.length && (!stale.current || !asked || shown.some((s) => s.ready && !s.posed)) && ((!ended.current && !paused.current) || !asked || tick.current !== askedAt || atRef.current !== askedWhen || shown.some((s) => s.ready && !s.posed))) ask();
      controls.update();
      if (dirty) (dirty = false), renderer.render(scene, camera);
    });
    return () => {
      on = false;
      tint.current = () => {};
      renderer.domElement.removeEventListener("pointerdown", onDown);
      renderer.domElement.removeEventListener("pointerup", onUp);
      renderer.domElement.removeEventListener("pointermove", onMove);
      renderer.domElement.removeEventListener("wheel", onWheel);
      renderer.domElement.removeEventListener("dblclick", onDouble);
      toView.current = () => {};
      renderer.setAnimationLoop(null);
      size.disconnect();
      controls.dispose();
      made.forEach((m) => m.dispose());
      renderer.dispose();
      // (its WebGL context let go now, not at a collection: a context a run, the browser keeps 16)
      renderer.forceContextLoss();
      unNudge();
      gone = true;
      exporter.current = null;
      // (a drag cut short, the scene made anew: what it drew of the part gone, nothing edited)
      if (tc?.dragging && !useS.getState().nudge?.done) useS.setState({ nudge: null });
      tc?.detach();
      tc?.dispose();
      handles.current = () => {};
      kept.current = byHand ? { doc: docNow, zUp, pos: camera.position.toArray(), target: controls.target.toArray() } : null;
      renderer.domElement.remove();
    };
  }, [run, names, found, sticks, parts, msl, drawable, zUp, preview, mine]); // eslint-disable-line react-hooks/exhaustive-deps
  // (the handles on the part selected: in the scene there is now, made anew)
  const pending = useS((s) => !!s.nudge?.done);
  // (by the part selected, not its selection's array, which a 3D window gets anew with each state of its document's)
  const selInst = ((it) => (it?.t === "sym" ? it.attrs.InstName ?? null : null))(sel.length === 1 ? items[sel[0]] : undefined);
  useEffect(() => handles.current(selInst), [selInst, run, preview, pending, stale.current, realtime, docView]); // eslint-disable-line react-hooks/exhaustive-deps
  // (said to its properties: whether a Position dragged is drawn here, on its look at its start as the model
  // is now; not on a look kept from before, a run's, none)
  const lookOwn = !given && storeRun === null && !!docLook.p && !docLook.p.saved && preview === docLook.p && !stale.current;
  useEffect(() => {
    if (given) return;
    // (no more its look as the model is now: a drag's nudge drawn on it gone, its edit's kept)
    if (!lookOwn && useS.getState().nudge && !useS.getState().nudge?.done) useS.setState({ nudge: null });
    useS.setState({ lookOwn });
    return () => useS.setState({ lookOwn: false });
  }, [lookOwn, given]);

  return (
    <div ref={host} className="relative h-full w-full overflow-hidden bg-surface-panel">
      {run === null || (!sticks.length && !drawable) ? (
        <div className="flex h-full items-center justify-center px-4 text-center text-xs text-text-tertiary">
          {run !== null ? ((e) => (e ? `No look of its parts to draw: ${e.split("\n")[0]}` : "The model has no MultiBody bodies, no part with a 3D look."))(parts.find((p) => p.error)?.error)
            : docLook.busy ? "Its look at its start…"
            : docLook.err ? `${fault?.start ? "Its start does not run" : "Its look at its start"}: ${docLook.err.split("\n")[0]}.${fault?.named.length ? ` That names ${fault.named.join(", ")}.` : ""}${fault?.fixing.length ? ` A start fixed once too often: ${fault.fixing.join(", ")} fix a start value (fixed = true); one of them less.` : ""}${fault?.start ? "" : " Run the model: its bodies and its parts' 3D looks are then here, as they move."}`
            : "Run the model: its bodies (Modelica.Mechanics.MultiBody) and its parts' 3D looks are then here, as they move."}
          {/* (the 3D view alone and nothing to draw: the way back to the diagram here too) */}
          {only3d && diagramView && !compact && !detached && <button type="button" onClick={() => useS.setState({ only3d: false })} title="The diagram beside the 3D view again" className={cn(BUTTON, "absolute left-2 top-2")}>Diagram too</button>}
        </div>
      ) : (
        <>
          <div className={cn("absolute left-2 top-2 flex gap-1", compact && "hidden")}>
            {([["iso", "Iso", "From a corner above"], ["front", "Front", "From the front, a little from above"], ["top", "Top", "From above"], ["side", "Side", "From the side"], ["fit", "Fit", "All of it in view again, the camera following it (double-click a part: the camera on it)"]] as const).map(([v, label, title]) => (
              <button key={v} type="button" onClick={() => toView.current(v)} title={title} className={BUTTON}>{label}</button>
            ))}
            {!compact && !detached && diagramView && <button type="button" onClick={() => useS.setState({ only3d: !only3d })} title={only3d ? "The diagram beside the 3D view again" : "The 3D view alone, in the diagram's place"} className={BUTTON}>{only3d ? "Diagram too" : "3D only"}</button>}
            {!compact && !detached && <button type="button" onClick={() => void invoke("view3d_window", { title: `${path?.split(/[\\/]/).pop() ?? "fabelica"} — 3D` }).catch((e) => setSaid((had) => [...had, String(e)]))} title="The 3D view in a window of its own (another screen, its own size; closed, it comes back here)" className={BUTTON}>Own window ↗</button>}
          </div>
          <button type="button" onClick={() => setUp({ doc, z: !zUp })} title="Which axis of the model's world is up (as its World's gravity n says; MSL's examples: y)"
            className={`absolute right-2 top-2 ${BUTTON}`}>{zUp ? "z up" : "y up"}</button>
        </>
      )}
      {/* (the masses of the parts that say what they are made of: asked for, not over the scene) */}
      {/* (its start checked before a run: one that does not run said over the last look that did, the parts it names marked) */}
      {fault && run !== null && (
        <div role="alert" className="absolute left-2 right-2 top-10 max-h-[40%] overflow-auto rounded-control border border-status-danger/40 bg-surface-panel p-2 text-2xs leading-snug text-status-danger">
          <div><span className="font-medium">{fault.start ? "Its start does not run" : "It does not run as it is"}</span>: {docLook.err!.split("\n")[0]}</div>
          {fault.named.length > 0 && <div className="mt-1">That names {fault.named.join(", ")} (marked orange).</div>}
          {fault.fixing.length > 0 && <div className="mt-1">A start fixed once too often: {fault.fixing.join(", ")} {fault.fixing.length > 1 ? "fix" : "fixes"} a start value of {fault.fixing.length > 1 ? "theirs" : "its"} (fixed = true, marked orange); one of them less, and the others decide it.</div>}
          <div className="mt-1 text-text-tertiary">{fault.named.length || fault.fixing.length ? "" : "That names none of the diagram's parts. "}Drawn: the last start that ran.</div>
        </div>
      )}
      {/* (its look at its start made anew: the last one's meanwhile, said; not its masses) */}
      {docLook.busy && !!docLook.p && storeRun === null && run !== null && <div className="pointer-events-none absolute bottom-2 left-1/2 -translate-x-1/2 text-2xs text-text-tertiary">its start anew…</div>}
      {!!masses.length && !massesOpen && !compact && !stale.current && !exp && (
        <button type="button" onClick={() => setMassesOpen(true)} title="The mass, centre and inertia of the parts whose look says what they are made of, from their meshes" className={`absolute bottom-2 right-2 ${BUTTON}`}>Masses ({masses.length})</button>
      )}
      {!!legend.length && (
        <div className="pointer-events-none absolute bottom-2 left-2 rounded-control border border-border bg-surface-panel p-2 text-2xs text-text-secondary">
          {legend.map(([what, lo, hi]) => (
            <div key={`${what}${lo}${hi}`} className="mb-1 font-mono last:mb-0">
              <div className="text-text-strong">{what}</div>
              <div className="h-2 w-32 rounded-sm" style={{ background: `linear-gradient(to right, ${[0, 0.5, 1].map((t) => `rgb(${scaleColor(t).join(",")})`).join(", ")})` }} />
              <div className="flex w-32 justify-between"><span>{four(lo)}</span><span>{four(hi)}</span></div>
            </div>
          ))}
        </div>
      )}
      {!!masses.length && massesOpen && !stale.current && (
        <div className="absolute bottom-2 right-2 max-h-[40%] max-w-[60%] overflow-auto rounded-control border border-border bg-surface-panel p-2 text-2xs text-text-secondary">
          <button type="button" onClick={() => setMassesOpen(false)} title="Close" className="float-right ml-2 text-text-tertiary hover:text-text-strong">×</button>
          {masses.map((x) => {
            const here = massItem(items, x) >= 0, what = x.into ? `${x.into} of ${x.inst}` : `${x.body}'s mass, centre and inertia`;
            return (
              <div key={`${x.inst}.${x.part}`} className="mb-1 font-mono">
                {x.into ? (
                  <><span className="text-text-strong">{x.inst} {x.part}</span>: {four(intoValue(x))} {x.unit || (x.m ? "kg" : "m³")} → {x.into}{typeof x.was === "number" ? ` (now ${four(x.was)})` : ""}{" "}</>
                ) : (
                  <><span className="text-text-strong">{x.inst}.{x.body}</span>: m {four(x.m)} kg, r_CM {"{"}{x.cm.map((v) => (Math.abs(v) < 1e-9 ? 0 : +v.toPrecision(3))).join(", ")}{"}"} m, I {x.I.map((r, i) => +r[i].toPrecision(3)).join(" / ")} kg·m²{" "}</>
                )}
                {here && (
                  <button type="button" onClick={() => intoModel(x)} title={`${what} from its look's mesh, as a modifier of the diagram's ${topOf(x.inst)}: plain Modelica, undone as any edit`} className="ml-1 rounded-control border border-border-control px-1 text-text-secondary hover:text-text-strong">Into the model</button>
                )}
              </div>
            );
          })}
        </div>
      )}
      {/* (a run's animation exported: what, from when to when, how many frames a second, how big; how it went, checked) */}
      {exp && (
        <div className="absolute bottom-2 left-2 z-10 w-[300px] rounded-control border border-border bg-surface-panel p-2 text-2xs text-text-secondary">
          <button type="button" onClick={() => !exp.busy && setExp(null)} title="Close" className="float-right ml-2 text-text-tertiary hover:text-text-strong">×</button>
          <div className="mb-1.5 font-medium text-text-strong">Export animation</div>
          <div className="grid grid-cols-[auto_1fr] items-center gap-x-2 gap-y-1">
            <span>As</span>
            <select aria-label="Export as" value={exp.kind} disabled={!!exp.busy} onChange={(ev) => setExp({ ...exp, kind: ev.target.value as "mp4" | "glb", said: undefined })} className={EXPORT_FIELD}>
              <option value="mp4">a video (MP4, H.264)</option>
              <option value="glb">a 3D scene (glTF 2.0, .glb)</option>
            </select>
            <span>From</span>
            <input aria-label="From" type="number" step="any" value={exp.from} disabled={!!exp.busy} onChange={(ev) => setExp({ ...exp, from: Number(ev.target.value) })} className={EXPORT_FIELD} />
            <span>To</span>
            <input aria-label="To" type="number" step="any" value={exp.to} disabled={!!exp.busy} onChange={(ev) => setExp({ ...exp, to: Number(ev.target.value) })} className={EXPORT_FIELD} />
            <span>Frames</span>
            <select aria-label="Frames a second" value={exp.fps} disabled={!!exp.busy} onChange={(ev) => setExp({ ...exp, fps: Number(ev.target.value) })} className={EXPORT_FIELD}>
              {[10, 25, 30, 50, 60].map((f) => <option key={f} value={f}>{f} a second</option>)}
            </select>
            {exp.kind === "mp4" && (<>
              <span>Size</span>
              <select aria-label="Size" value={exp.size} disabled={!!exp.busy} onChange={(ev) => setExp({ ...exp, size: ev.target.value as "view" | "720" | "1080" })} className={EXPORT_FIELD}>
                <option value="720">1280 × 720</option>
                <option value="1080">1920 × 1080</option>
                <option value="view">as the view is</option>
              </select>
            </>)}
          </div>
          <div className="mt-1 text-text-tertiary">Seen as the view is now; {exp.to > exp.from && exp.fps > 0 ? `${Math.max(1, Math.round((exp.to - exp.from) * exp.fps)) + 1} frames, the run's ${+(exp.to - exp.from).toPrecision(4)} s` : "from before to, please"}.</div>
          <button type="button" onClick={() => void runExport()} disabled={!!exp.busy || !(exp.to > exp.from)} className={cn(BUTTON, "mt-1.5 disabled:opacity-50")}>{exp.busy ?? "Export…"}</button>
          {exp.said && <div className={cn("mt-1.5 leading-snug", exp.ok ? "text-text-secondary" : "text-status-danger")}>{exp.said}</div>}
        </div>
      )}
      {/* (nothing of a look, its bodies drawn as blocks: why, not a riddle of cubes) */}
      {run !== null && !drawable && sticks.length > 0 && !note && !said.length && (
        <div className="pointer-events-none absolute bottom-2 left-2 max-w-[70%] text-2xs text-text-tertiary">
          Its bodies drawn as blocks: their MultiBody parts draw nothing of their own (animation = false), and no class of them has a look (__fabelica(shape3d(…))).
        </div>
      )}
      {note && (
        <div className="absolute bottom-2 left-2 max-w-[70%] rounded-control border border-border bg-surface-panel p-2 text-2xs text-text-secondary">
          <button type="button" onClick={() => setNote(null)} title="Close" className="float-right ml-2 text-text-tertiary hover:text-text-strong">×</button>{note.text}
          {note.path && <div className="mt-1.5"><LookPath path={note.path} /></div>}
        </div>
      )}
      {!!said.length && (
        <pre className="absolute bottom-2 left-2 max-h-[40%] max-w-[90%] overflow-auto whitespace-pre-wrap rounded-control border border-status-danger/40 bg-surface-panel p-2 font-mono text-2xs text-status-danger">{said.join("\n")}</pre>
      )}
    </div>
  );
}
