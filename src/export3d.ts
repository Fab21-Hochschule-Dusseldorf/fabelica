// A run's animation exported from the 3D view: an MP4 video (the webview's own H.264 encoder by
// WebCodecs, muxed by mediabunny) or a glTF 2.0 scene (.glb, three's exporter), its time range,
// frame rate and size chosen, the camera as the view has it; each read back and checked against
// what the view drew.
import * as THREE from "three";
import { GLTFExporter } from "three/examples/jsm/exporters/GLTFExporter.js";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { ALL_FORMATS, BufferSource, BufferTarget, CanvasSource, canEncodeVideo, Input, Mp4OutputFormat, Output, QUALITY_HIGH } from "mediabunny";

/** What the 3D view lends an export: its scene posed at a run's time, drawn at a size, its meshes
 *  (named for a glTF's nodes), and put back as it was when done. */
export interface Scene3D {
  at(t: number): Promise<void>;
  draw(w: number, h: number): HTMLCanvasElement;
  meshes(): { name: string; mesh: THREE.Mesh }[];
  done(): void;
}
/** What is asked: the run's times from `from` to `to`, `fps` frames a second, `w` by `h` pixels. */
export type Ask = { from: number; to: number; fps: number; w: number; h: number };

/** The frames' times: from `from` to `to`, both ends among them, as near `fps` a second as fits. */
export const frameTimes = (from: number, to: number, fps: number) => ((n) => Array.from({ length: n + 1 }, (_, k) => from + (k * (to - from)) / n))(Math.max(1, Math.round((to - from) * fps)));

/** A glTF node's name: no `.`, `[`, `]`, `:`, `/`, space (an animation's track names them so), each its own. */
export function nodeNames(names: string[]) {
  const seen = new Set<string>();
  return names.map((n) => {
    const base = n.replace(/[\s.[\]:/]+/g, "_") || "part";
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
  const target = new BufferTarget(), out = new Output({ format: new Mp4OutputFormat(), target });
  try {
    const src = new CanvasSource(s.draw(w, h), { codec: "avc", bitrate: QUALITY_HIGH });
    out.addVideoTrack(src, { frameRate: a.fps });
    await out.start();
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

/** The run as a glTF scene: each part a node with its mesh, its poses at the frames an animation
 *  (linear between them), the times from 0 at `from`. */
export async function exportGlb(s: Scene3D, a: Ask, said: (k: number, n: number) => void): Promise<{ bytes: ArrayBuffer; times: number[]; names: string[]; poses: Poses }> {
  const times = frameTimes(a.from, a.to, a.fps), parts = s.meshes(), names = nodeNames(parts.map((x) => x.name)), poses: Poses = parts.map(() => []);
  const p = new THREE.Vector3(), q = new THREE.Quaternion(), sc = new THREE.Vector3();
  try {
    for (const [k, t] of times.entries()) {
      await s.at(t);
      parts.forEach(({ mesh }, i) => {
        mesh.matrix.decompose(p, q, sc);
        poses[i].push([...p.toArray(), ...q.toArray(), ...(mesh.visible ? sc.toArray() : [0, 0, 0])]);
      });
      said(k + 1, times.length);
    }
  } finally {
    s.done();
  }
  const root = new THREE.Scene(), rel = times.map((t) => t - a.from), tracks: THREE.KeyframeTrack[] = [];
  parts.forEach(({ mesh }, i) => {
    const m = mesh.material as THREE.MeshStandardMaterial, f = poses[i];
    const node = new THREE.Mesh(mesh.geometry, new THREE.MeshStandardMaterial({ color: m.color, opacity: m.opacity, transparent: m.transparent, roughness: m.roughness, metalness: m.metalness, side: m.side }));
    node.name = names[i];
    node.position.fromArray(f[0], 0);
    node.quaternion.fromArray(f[0], 3);
    node.scale.fromArray(f[0], 7);
    root.add(node);
    const of = (from: number, to: number) => f.flatMap((x) => x.slice(from, to));
    tracks.push(new THREE.VectorKeyframeTrack(`${names[i]}.position`, rel, of(0, 3)), new THREE.QuaternionKeyframeTrack(`${names[i]}.quaternion`, rel, of(3, 7)), new THREE.VectorKeyframeTrack(`${names[i]}.scale`, rel, of(7, 10)));
  });
  const bytes = (await new GLTFExporter().parseAsync(root, { binary: true, animations: [new THREE.AnimationClip("run", rel[rel.length - 1], tracks)] })) as ArrayBuffer;
  return { bytes, times: rel, names, poses };
}

/** A glTF read back and played: its parts' poses at its frames as drawn (as near as its 32-bit numbers
 *  keep them), else how far off. */
export async function checkGlb(bytes: ArrayBuffer, times: number[], names: string[], poses: Poses): Promise<{ ok: boolean; said: string }> {
  const gltf = await new GLTFLoader().parseAsync(bytes.slice(0), "");
  const clip = gltf.animations[0], nodes = names.map((n) => gltf.scene.getObjectByName(n));
  if (!clip || nodes.some((x) => !x)) return { ok: false, said: `read back, ${clip ? `${nodes.filter((x) => !x).length} of its parts are missing` : "it has no animation"}` };
  // (played once, held at its end: its last frame its own, not its first again)
  const mixer = new THREE.AnimationMixer(gltf.scene), action = mixer.clipAction(clip);
  action.setLoop(THREE.LoopOnce, 1);
  action.clampWhenFinished = true;
  action.play();
  const p = new THREE.Vector3(), q = new THREE.Quaternion(), sc = new THREE.Vector3();
  let dp = 0, da = 0;
  times.forEach((t, k) => {
    mixer.setTime(t);
    gltf.scene.updateMatrixWorld(true);
    nodes.forEach((node, i) => {
      const f = poses[i][k];
      if (f[7] === 0 && f[8] === 0 && f[9] === 0) return; // (not drawn then)
      node!.matrixWorld.decompose(p, q, sc);
      dp = Math.max(dp, p.distanceTo(new THREE.Vector3(f[0], f[1], f[2])));
      da = Math.max(da, q.angleTo(new THREE.Quaternion(f[3], f[4], f[5], f[6])));
    });
  });
  // (as near as a glTF's 32-bit numbers keep them: a millionth of how far the parts are from the world's origin)
  const far = poses.flat().reduce((m, f) => Math.max(m, Math.hypot(f[0], f[1], f[2])), 0), ok = dp < 1e-6 * (1 + far) && da < 1e-5;
  return { ok, said: `read back and played: its ${nodes.length} parts at its ${times.length} frames as drawn, to ${(dp * 1e3).toPrecision(2)} mm and ${((da * 180) / Math.PI).toPrecision(2)}°` };
}
