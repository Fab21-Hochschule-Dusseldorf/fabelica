// A run's animation exported from the 3D view: an MP4 video (the webview's own H.264 encoder by
// WebCodecs, muxed by mediabunny) or a glTF 2.0 scene (.glb, three's exporter), its time range,
// frame rate and size chosen, the camera as the view has it; each read back and checked against
// what the view drew.
import * as THREE from "three";
import { GLTFExporter } from "three/examples/jsm/exporters/GLTFExporter.js";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { STLLoader } from "three/examples/jsm/loaders/STLLoader.js";
import { ALL_FORMATS, BufferSource, BufferTarget, CanvasSource, canEncodeVideo, Input, Mp4OutputFormat, Output, QUALITY_HIGH } from "mediabunny";

/** What the 3D view lends an export: its scene posed at a run's time, drawn at a size, its meshes
 *  (named for a glTF's nodes), and put back as it was when done. */
export interface Scene3D {
  /** Its parts made (an OpenSCAD part's mesh built), a minute at most: those that are not then. */
  whole(): Promise<string[]>;
  /** The view's camera as it is. */
  camera(): THREE.PerspectiveCamera;
  at(t: number): Promise<void>;
  draw(w: number, h: number): HTMLCanvasElement;
  meshes(): { name: string; mesh: THREE.Mesh }[];
  done(): void;
}
/** What is asked: the run's times from `from` to `to`, `fps` frames a second, `w` by `h` pixels. */
export type Ask = { from: number; to: number; fps: number; w: number; h: number };

/** The frames' times: from `from` on, `1/fps` apart in the run's time (a video of them plays as the run
 *  went, not slower), to `to` as near as whole frames come (a span shorter than half a frame: one frame). */
export const frameTimes = (from: number, to: number, fps: number) => Array.from({ length: Math.max(0, Math.round((to - from) * fps)) + 1 }, (_, k) => Math.min(to, from + k / fps));

/** A glTF node's name: letters, digits and `_` alone (an animation's track names it so, `.`, `[` would split
 *  it; a `-`, the camera's, never a part's), each its own. */
export function nodeNames(names: string[]) {
  const seen = new Set<string>();
  return names.map((n) => {
    const base = n.replace(/\W+/g, "_") || "part";
    let name = base;
    for (let k = 2; seen.has(name); k++) name = `${base}_${k}`;
    seen.add(name);
    return name;
  });
}

/** The run as an MP4: each frame posed and drawn, then encoded (H.264, even sizes). */
export async function exportMp4(s: Scene3D, a: Ask, said: (k: number, n: number) => void): Promise<{ bytes: ArrayBuffer; frames: number }> {
  const w = Math.max(2, a.w & ~1), h = Math.max(2, a.h & ~1), times = frameTimes(a.from, a.to, a.fps);
  if (!(await canEncodeVideo("avc", { width: w, height: h }))) throw new Error(`this system's webview cannot encode H.264 video of ${w} × ${h}`);
  const missing = await s.whole();
  if (missing.length) throw new Error(`${missing.join(", ")}: not made yet, after a minute; export when the view has drawn ${missing.length > 1 ? "them" : "it"}`);
  const target = new BufferTarget(), out = new Output({ format: new Mp4OutputFormat(), target });
  try {
    const src = new CanvasSource(s.draw(w, h), { codec: "avc", bitrate: QUALITY_HIGH });
    out.addVideoTrack(src, { frameRate: a.fps });
    await out.start();
    // (frames counted as a range is, its end in it: 0 to 6 s at 10 fps, 61 frames, the last at 6 s shown
    // a frame's time as each, so 6.1 s of video)
    for (const [k, t] of times.entries()) {
      await s.at(t);
      s.draw(w, h);
      await src.add(k / a.fps, 1 / a.fps);
      said(k + 1, times.length);
    }
    await out.finalize();
  } finally {
    s.done();
  }
  return { bytes: target.buffer!, frames: times.length };
}

/** An MP4 read back: its frames and its length as written (`frames` at `fps`), else what differs. */
export async function checkMp4(bytes: ArrayBuffer, frames: number, fps: number): Promise<{ ok: boolean; said: string }> {
  const track = await new Input({ source: new BufferSource(bytes), formats: ALL_FORMATS }).getPrimaryVideoTrack();
  if (!track) return { ok: false, said: "read back, it has no video" };
  const [stats, length] = [await track.computePacketStats(), await track.computeDuration()];
  const ok = stats.packetCount === frames && Math.abs(length - frames / fps) < 0.5 / fps;
  return { ok, said: `read back: ${stats.packetCount} frames (${frames} written), ${length.toFixed(3)} s (${(frames / fps).toFixed(3)} s)` };
}

/** Each part's pose at each frame: position, quaternion, scale (none drawn then: scale 0). */
type Poses = number[][][];
/** A glTF node of a part: its look (its mesh, its colour, its opacity) at the frames it has that look. */
type Node = { name: string; part: number; look: number };
// (a part's looks a glTF keeps as nodes of their own: more, a heat line's colour, as at its start)
const LOOKS = 8;

/** The run as a glTF scene: each part a node with its mesh, its poses at the frames an animation (linear
 *  between them), the times from 0 at `from`. A part whose look changes (a spring's coil made anew as it
 *  stretches, a colour, an opacity): a node for each look, shown (scaled 0 else) at the frames it has it;
 *  more looks than a glTF's nodes sensibly hold: as at its start, said (`changes`). */
export async function exportGlb(s: Scene3D, a: Ask, said: (k: number, n: number) => void): Promise<{ bytes: ArrayBuffer; times: number[]; nodes: Node[]; poses: Poses; lookAt: number[][]; changes: string[] }> {
  // (its parts made first: one still being built would be none of the scene's nodes)
  const missing = await s.whole();
  if (missing.length) throw new Error(`${missing.join(", ")}: not made yet, after a minute; export when the view has drawn ${missing.length > 1 ? "them" : "it"}`);
  const times = frameTimes(a.from, a.to, a.fps), parts = s.meshes(), poses: Poses = parts.map(() => []);
  // (the view's camera as it is now, as the export was asked: a glTF's camera of its own, a 3D program opens it
  // so; not as framed again after it; its name with a `-`, which no part's node has, nodeNames: no part's
  // animation taken for it)
  const camera = s.camera().clone();
  camera.name = "fabelica-view";
  const seen: { geometry: THREE.BufferGeometry; color: THREE.Color; opacity: number; m: THREE.MeshStandardMaterial }[][] = parts.map(() => []), lookAt: number[][] = parts.map(() => []);
  const p = new THREE.Vector3(), q = new THREE.Quaternion(), sc = new THREE.Vector3();
  try {
    for (const [k, t] of times.entries()) {
      await s.at(t);
      parts.forEach(({ mesh }, i) => {
        mesh.matrix.decompose(p, q, sc);
        poses[i].push([...p.toArray(), ...q.toArray(), ...(mesh.visible ? sc.toArray() : [0, 0, 0])]);
        const m = mesh.material as THREE.MeshStandardMaterial, had = seen[i].findIndex((l) => l.geometry === mesh.geometry && l.color.equals(m.color) && l.opacity === m.opacity);
        lookAt[i].push(had >= 0 ? had : seen[i].push({ geometry: mesh.geometry, color: m.color.clone(), opacity: m.opacity, m }) - 1);
      });
      said(k + 1, times.length);
    }
  } finally {
    s.done();
  }
  // (each part by itself, two of one name each its own)
  const many = parts.map((_, i) => seen[i].length > LOOKS), changes = [...new Set(parts.flatMap(({ name }, i) => (many[i] ? [name] : [])))];
  many.forEach((m, i) => void (m && ((seen[i] = seen[i].slice(0, 1)), (lookAt[i] = lookAt[i].map(() => 0)))));
  const wanted = parts.flatMap(({ name }, i) => seen[i].map((_, l) => ({ name: seen[i].length > 1 ? `${name}_look${l + 1}` : name, part: i, look: l })));
  const nodes: Node[] = ((ns) => wanted.map((w, k) => ({ ...w, name: ns[k] })))(nodeNames(wanted.map((w) => w.name)));
  const root = new THREE.Scene(), rel = times.map((t) => t - a.from), tracks: THREE.KeyframeTrack[] = [];
  root.add(camera);
  for (const { name, part, look } of nodes) {
    const l = seen[part][look], f = poses[part];
    // (its colours per vertex where it has them, an OpenSCAD part's)
    // (seen through by its colours' alphas too, a part's faces of color([r, g, b, a]))
    const node = new THREE.Mesh(l.geometry, new THREE.MeshStandardMaterial({ color: l.color, opacity: l.opacity, transparent: l.opacity < 1 || l.m.transparent, depthWrite: l.opacity >= 1, roughness: l.m.roughness, metalness: l.m.metalness, side: l.m.side, vertexColors: l.m.vertexColors }));
    node.name = name;
    const scale = (k: number) => (lookAt[part][k] === look ? f[k].slice(7, 10) : [0, 0, 0]);
    node.position.fromArray(f[0], 0);
    node.quaternion.fromArray(f[0], 3);
    node.scale.fromArray(scale(0));
    root.add(node);
    const of = (from: number, to: number) => f.flatMap((x) => x.slice(from, to));
    // (shown from a frame on, or no more, its look switched or its visible changed: at once, a key a hair before
    // that frame with the one before's scale, as the view switches it, not grown or shrunk over the frame before;
    // within a look and while shown, its scale as it changes, a spring's length)
    const shown = (k: number) => lookAt[part][k] === look && !(f[k][7] === 0 && f[k][8] === 0 && f[k][9] === 0), at: number[] = [], sv: number[] = [];
    rel.forEach((t, k) => {
      if (k && shown(k) !== shown(k - 1)) at.push(t - Math.min(1e-4, (t - rel[k - 1]) / 10)), sv.push(...scale(k - 1));
      at.push(t);
      sv.push(...scale(k));
    });
    tracks.push(new THREE.VectorKeyframeTrack(`${name}.position`, rel, of(0, 3)), new THREE.QuaternionKeyframeTrack(`${name}.quaternion`, rel, of(3, 7)), new THREE.VectorKeyframeTrack(`${name}.scale`, at, sv));
  }
  const bytes = (await new GLTFExporter().parseAsync(root, { binary: true, animations: [new THREE.AnimationClip("run", rel[rel.length - 1], tracks)] })) as ArrayBuffer;
  return { bytes, times: rel, nodes, poses, lookAt, changes };
}

/** A glTF read back and played: at each frame each part's node of the look it had then posed as drawn (as
 *  near as its 32-bit numbers keep it), the others not shown; else how far off. */
export async function checkGlb(bytes: ArrayBuffer, times: number[], nodes: Node[], poses: Poses, lookAt: number[][]): Promise<{ ok: boolean; said: string }> {
  const gltf = await new GLTFLoader().parseAsync(bytes.slice(0), "");
  const clip = gltf.animations[0], read = nodes.map((n) => gltf.scene.getObjectByName(n.name));
  if (!clip || read.some((x) => !x)) return { ok: false, said: `read back, ${clip ? `${read.filter((x) => !x).length} of its nodes are missing` : "it has no animation"}` };
  // (played once, held at its end: its last frame its own, not its first again)
  const mixer = new THREE.AnimationMixer(gltf.scene), action = mixer.clipAction(clip);
  action.setLoop(THREE.LoopOnce, 1);
  action.clampWhenFinished = true;
  action.play();
  const p = new THREE.Vector3(), q = new THREE.Quaternion(), sc = new THREE.Vector3();
  let dp = 0, da = 0, ds = 0, shownWrong = 0;
  times.forEach((t, k) => {
    // (at its key times as the glTF keeps them, 32-bit: each frame's own values, not the key a hair before a switch)
    mixer.setTime(Math.fround(t));
    gltf.scene.updateMatrixWorld(true);
    nodes.forEach((n, j) => {
      const f = poses[n.part][k], now = lookAt[n.part][k] === n.look, hidden = f[7] === 0 && f[8] === 0 && f[9] === 0;
      read[j]!.matrixWorld.decompose(p, q, sc);
      if (!now || hidden) return void (sc.length() > 1e-9 && shownWrong++); // (not its look then, or not drawn: not shown)
      dp = Math.max(dp, p.distanceTo(new THREE.Vector3(f[0], f[1], f[2])));
      da = Math.max(da, q.angleTo(new THREE.Quaternion(f[3], f[4], f[5], f[6])));
      // (its size too, a spring's as it stretches: relative, as 32-bit numbers keep it)
      const s0 = new THREE.Vector3(f[7], f[8], f[9]);
      ds = Math.max(ds, sc.distanceTo(s0) / (1 + s0.length()));
    });
  });
  // (as near as a glTF's 32-bit numbers keep them: a millionth of how far the parts are from the world's origin)
  const far = poses.flat().reduce((m, f) => Math.max(m, Math.hypot(f[0], f[1], f[2])), 0), ok = dp < 1e-6 * (1 + far) && da < 1e-5 && ds < 1e-6 && !shownWrong;
  const parts = new Set(nodes.map((n) => n.part)).size;
  return { ok, said: `read back and played: its ${parts} parts (${nodes.length} nodes) at its ${times.length} frames as drawn, to ${(dp * 1e3).toPrecision(2)} mm and ${((da * 180) / Math.PI).toPrecision(2)}°${ds >= 1e-6 ? `; its sizes off by ${ds.toPrecision(2)} of theirs` : ""}${shownWrong ? `; ${shownWrong} times a node shown that was not drawn then` : ""}` };
}

/** An STL file's faces for the view. Its own normals not taken: many files have none, 0 0 0, which draws
 *  them black. Its colours by face, where a binary one has them (its header's COLOR=, each face's 15 bits,
 *  as Materialise Magics writes them, red lowest, the top bit clear): sRGB, which the loader makes linear for the view. */
export function stlGeometry(bytes: ArrayBuffer): THREE.BufferGeometry {
  const g = new STLLoader().parse(bytes);
  g.deleteAttribute("normal");
  g.computeVertexNormals();
  return g;
}
