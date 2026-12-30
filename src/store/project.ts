import { message } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import type { LearnTask } from "../types";
import { keepCoupling, migrated, noPassword, savedCoupling, withPassword, type Coupling } from "./coupling";
import { dirOf, failed, fileName, isModelicaDoc, loadSymbols } from "./doc";
import { useS, type State } from "./state";

const set = useS.setState;
const get = useS.getState;

export interface ProjectSlice {
  /** The project's Modelica library folders (packages in folders), beside the bundled library. */
  libraries: string[];
  /** Snapshots of Modelica runs (a model's state at a time), and the one the next run starts
   *  from (an index; null: from the model's start values). */
  // ponytail: kept while the document is open; a project's folder will hold them
  snapshots: { name: string; snap: { t: number; values: [string, number][]; /** its MCU blocks' chips' states, each block's file */ chips?: [string, string][] } }[];
  /** this diagram's training task for its learned controller (its project's fabelica.json, learn) */
  learn: LearnTask | null;
  /** A Modelica run's coupling: fabelica as an OPC UA server (a PLC or HMI connects to its port),
   *  as a client of a PLC's server (`template`: a signal's node id there, `{name}` its name), or
   *  PROFINET: the signals as channels of the IO device stations a pn-device-sim at `pn` shows a PLC
   *  (`channels`: a signal's `station/channel id`). */
  coupling: Coupling;
}

export function setCoupling(c: Coupling) {
  keepCoupling(c);
  useS.setState({ coupling: c });
  saveProject("coupling");
}
/** The project's settings written to its folder (a document in none: not). */
/** (writes one after another: each reads what the one before wrote) */
let projectQueue: Promise<unknown> = Promise.resolve();
/** What this window changed of its project, written to its folder's fabelica.json: the coupling,
 *  the library folders, or this diagram's snapshots (under its file name: the other diagrams' of
 *  the folder stay); the rest as the file has it (another window of the folder may have set it). */
export function saveProject(what: "coupling" | "snapshots" | "learn" | "prove", own?: unknown) {
  const s = useS.getState(), dir = isModelicaDoc(s.path) && s.path !== s.unwritten ? dirOf(s.path) : null;
  if (!dir) return;
  // (read, changed and written by the core under one lock: another window's change stays; `own`: a
  // tab's own setting, the Requirements tab's proof)
  const value = what === "coupling" ? noPassword(s.coupling) : what === "prove" ? own : s[what];
  projectQueue = projectQueue.catch(() => {}).then(() => invoke("project_update", { dir, key: what, value, file: what === "coupling" ? null : fileName(s.path) }))
    // (not written: the queue goes on, the Log says so, for the document it was of)
    .catch((e) => void (useS.getState().path === s.path && failed(`fabelica.json in ${dir} not written (${what}): ${e}`)));
}
/** A diagram saved in a folder for the first time, or in another one: the project there gets
 *  what this window set before (library folders added to the folder's, the snapshots, the
 *  coupling where the folder has none yet), and the window what that project has. */
export async function adoptProject(from?: string | null) {
  const { path, libraries, snapshots } = useS.getState(), dir = isModelicaDoc(path) ? dirOf(path) : null;
  if (!dir) return;
  // (another document in this window meanwhile: nothing of this one's is set on it or written for it)
  const same = () => useS.getState().path === path;
  // (its snapshots' chips' states copied along, fabelica#18: those in the folder it was in, by their places
  // there; those kept in the app's folder, an unsaved diagram's, by their places in this one now)
  const chips = snapshots.flatMap((s) => (s.snap.chips ?? []).map((c) => c[1]));
  const moved = new Map(chips.length ? await invoke<[string, string][]>("mo_adopt_chips", { from: from ?? dir, to: dir, chips }).catch(() => []) : []);
  if (moved.size && same()) useS.setState({ snapshots: useS.getState().snapshots.map((s) => (s.snap.chips ? { ...s, snap: { ...s.snap, chips: s.snap.chips.map(([i, f]): [string, string] => [i, moved.get(f) ?? f]) } } : s)) });
  const f = await projectFile(dir);
  if (!same()) return;
  if (f.coupling) useS.setState({ coupling: migrated(f.coupling) });
  else saveProject("coupling");
  saveProject("snapshots");
  // (its task: the window's, else the folder's for its file name)
  if (useS.getState().learn) saveProject("learn");
  else useS.setState({ learn: learnTask(f.learn[fileName(path)]) });
  // (its own libraries added to the folder's one by one, in the list as the core keeps it then:
  // an entry another window adds meanwhile stays, as a whole list written from here would lose it)
  let list = f.libraries;
  try {
    for (const add of libraries.filter((l) => !list.includes(l))) list = await invoke<string[]>("mo_project_libraries", { dir, change: { add } });
  } catch (e) {
    // (the folder's settings cannot be written: the window keeps its libraries, and says so)
    if (same()) await message(`This diagram's libraries could not be written into its folder's fabelica.json, and stay this window's alone: ${e}`, { title: "fabelica", kind: "warning" });
    return;
  }
  if (same() && list.join("\n") !== libraries.join("\n")) await setLibraries(list);
}
/** The window's libraries: known to the core, their classes' symbols loaded anew. (A project's
 *  list is changed in its file by the core, `mo_project_libraries`: never written whole from here.) */
export async function setLibraries(libraries: string[]) {
  useS.setState({ libraries });
  await loadSymbols(useS.getState().items, dirOf(useS.getState().path), { force: true });
}
/** The settings of the project a diagram is in (none: the defaults): read before its symbols,
 *  which its library folders are part of. */
export async function readProject(path: string | null): Promise<Pick<State, "coupling" | "snapshots" | "libraries" | "learn">> {
  const dir = isModelicaDoc(path) ? dirOf(path) : null;
  if (!dir) return { coupling: savedCoupling(), snapshots: [], libraries: [], learn: null };
  const f = await projectFile(dir), mine = f.snapshots[fileName(path)], task = f.learn[fileName(path)];
  return { coupling: f.coupling ? migrated(f.coupling) : savedCoupling(), snapshots: Array.isArray(mine) ? mine : [], libraries: f.libraries, learn: learnTask(task) };
}
/** A training task as fabelica.json has it, if it is one (written by hand: its lists lists, its
 *  block and episode there; else none, the Learn tab starts a task anew). */
function learnTask(t: unknown): LearnTask | null {
  if (!t || typeof t !== "object" || Array.isArray(t)) return null;
  const o = t as Record<string, unknown>;
  const lists = ["cost", "limits", "success", "starts", "parameters"].every((k) => (k === "cost" ? Array.isArray(o[k]) : o[k] === undefined || Array.isArray(o[k])));
  return lists && typeof o.block === "string" && typeof o.episode === "number" ? (o as LearnTask) : null;
}
/** This diagram's own entry under `key` in its folder's fabelica.json (the Requirements tab's proof
 *  setup); none: not saved in a folder, or none there. */
export async function projectEntry(key: string): Promise<unknown> {
  const s = useS.getState(), dir = isModelicaDoc(s.path) && s.path !== s.unwritten ? dirOf(s.path) : null;
  if (!dir) return undefined;
  try {
    const p = JSON.parse((await invoke<string | null>("project_read", { dir })) ?? "{}");
    return p?.[key]?.[fileName(s.path)];
  } catch {
    return undefined;
  }
}
/** A project folder's fabelica.json as written (none, damaged or not ours: empty) and its parts,
 *  each as far as it is what it should be. */
async function projectFile(dir: string) {
  let raw: Record<string, unknown> = {};
  try {
    const p = JSON.parse((await invoke<string | null>("project_read", { dir })) ?? "{}");
    if (p && typeof p === "object" && !Array.isArray(p)) raw = p;
  } catch { /* (as none: written anew when something is saved) */ }
  return {
    // (migrated as written: the defaults' server, client and profinet would hide an old `mode`)
    coupling: raw.coupling && typeof raw.coupling === "object" ? withPassword(migrated(raw.coupling as Partial<Coupling>)) : null,
    libraries: Array.isArray(raw.libraries) ? raw.libraries.filter((l): l is string => typeof l === "string") : [],
    snapshots: raw.snapshots && typeof raw.snapshots === "object" && !Array.isArray(raw.snapshots) ? (raw.snapshots as Record<string, unknown>) : {},
    learn: raw.learn && typeof raw.learn === "object" && !Array.isArray(raw.learn) ? (raw.learn as Record<string, unknown>) : {},
  };
}

/** The library sources changed: generated subckt boxes may differ now. */
export async function refreshLibrarySymbols() {
  // (its project's library folders as written now: another window may have added one)
  // (a list anew even where it reads the same: a library installed, removed or edited meanwhile
  // has other classes, which whatever follows the list asks for again)
  const path = get().path;
  const dir = isModelicaDoc(path) && path !== get().unwritten ? dirOf(path) : null;
  if (isModelicaDoc(path)) {
    let libraries = [...get().libraries];
    // (what this window is writing first: its own change, queued while the file was read, is not
    // overwritten with the file as it was before)
    for (let q: unknown = null; dir && q !== projectQueue;) {
      q = projectQueue;
      await projectQueue.catch(() => {});
      libraries = (await projectFile(dir)).libraries;
    }
    // (another document here meanwhile: its own project's libraries, as its load read them)
    if (get().path === path) set({ libraries });
  }
  await loadSymbols(get().items, dirOf(get().path), { force: true }); // the backend's set replaces ours
}
