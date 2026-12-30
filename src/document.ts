import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { listen } from "@tauri-apps/api/event";
import { ask, message, open, save } from "@tauri-apps/plugin-dialog";
import type { Item } from "./types";
import { MO_KEYWORDS } from "./geom";
import { newItem } from "./actions";
import { adoptProject, applyView, commit, dirOf, docId, exportBatchml, exportFmu, fileName, isModelicaDoc, isSymbolDoc, loadDoc, loadSymbols, refreshGit, refreshLibrarySymbols, refreshNets, relToDoc, simulate, useS, watchRun, withIcon } from "./store";

// The document's lifecycle: open, save, Save As, close, recovery of unsaved work, a block's sheets,
// new symbols and diagrams, the examples, the export prompts.

/** Netlists the app opens (as schematics of them); the core's is_netlist decides, this list offers. */
const NETLIST_EXT = ["cir", "net", "sp", "spi", "ckt"];
const NETLIST = new RegExp(`\\.(${NETLIST_EXT.join("|")})$`, "i");
const OPEN_FILTERS = [{ name: "Diagram, schematic, netlist or symbol", extensions: ["mo", "asc", ...NETLIST_EXT, "asy"] }, { name: "Modelica diagram", extensions: ["mo"] }, { name: "LTspice schematic", extensions: ["asc"] }, { name: "SPICE netlist", extensions: NETLIST_EXT }, { name: "Symbol", extensions: ["asy"] }];
/** What a document saves as: a symbol as a symbol, else a schematic. */
const saveAs = (symbol: boolean, mo = false) => (symbol ? { ext: "asy", filters: [{ name: "Symbol", extensions: ["asy"] }] } : mo ? { ext: "mo", filters: [{ name: "Modelica diagram", extensions: ["mo"] }] } : { ext: "asc", filters: [{ name: "LTspice schematic", extensions: ["asc"] }] });

/** Unsaved-changes guard for everything that closes the document (or quits): save, don't, or stay.
 *  (custom buttons answer with their label; some platforms with Yes/No) */
async function discardOk(): Promise<boolean> {
  const { dirty, path } = useS.getState();
  if (!dirty) return true;
  const name = fileName(path);
  prompting++;
  try {
    const r = await message("Your changes are lost if you don't save them.", { title: `Save the changes to “${name}”?`, kind: "warning", buttons: { yes: "Save", no: "Don't Save", cancel: "Cancel" } });
    // (not written: stay; written, but changed meanwhile: asked again about those changes)
    if (r === "Save" || r === "Yes") return (await saveFile()) && (!useS.getState().dirty || discardOk());
    return r === "Don't Save" || r === "No";
  } finally {
    prompting--;
  }
}
/** Asking about unsaved changes now (Quit waits for that answer instead of asking too). */
let prompting = 0;
/** Recovery mirror: debounce timer and the last save in flight (a clear must come after it). */
let mirrorTimer: ReturnType<typeof setTimeout> | undefined;
let mirrorWrite: Promise<unknown> = Promise.resolve();
const recover = (cmd: "recovery_save" | "recovery_clear", args = {}) =>
  (mirrorWrite = mirrorWrite.then(() => invoke(cmd, args)).catch(() => {}));

/** Leaving for good: the recovery copy goes too (loads clear it via the dirty -> false mirror). */
const leave = async () => {
  if (!(await discardOk())) return false;
  clearTimeout(mirrorTimer);
  await recover("recovery_clear");
  return true;
};

/** The document's guards, installed once outside React (see App's installGuards): closing and quitting
 *  ask about unsaved changes, unsaved work is mirrored for recovery, symbols and libraries changed
 *  elsewhere are read again. */
export function installDocument() {
  getCurrentWindow().onCloseRequested(async (e) => {
    if (!(await leave())) e.preventDefault();
  });
  // Quit asks the windows in turn, in rounds (see quit_all): this one's unsaved changes, in front if
  // it has any; not again in the same Quit about the same ones (Don't Save) unless edited since
  let asking = false, settled: { no: number; items: unknown } | null = null, refused = -1; // (asking: asked again meanwhile)
  void getCurrentWebviewWindow().listen<number>("quit-ask", async ({ payload: no }) => {
    if (asking) return void invoke("quit_waiting"); // (asked again: still deciding)
    if (no === refused) return; // (asked again just before this window's Cancel ended that Quit)
    const s = useS.getState();
    // (asking already, closing it or saving: that answer first, the Quit waits for it, asking again)
    if (prompting) return void invoke("quit_waiting");
    if (!s.dirty || (settled?.no === no && s.items === settled.items)) return void invoke("quit_answer", { ok: true, asked: false });
    asking = true;
    let ok = false;
    try {
      await getCurrentWindow().setFocus().catch(() => {});
      ok = await discardOk();
      if (ok) settled = { no, items: useS.getState().items };
      else refused = no;
    } finally {
      asking = false;
      void invoke("quit_answer", { ok, asked: true });
    }
  });
  listen("libraries-changed", () => void refreshLibrarySymbols().catch(() => {}));
  // a symbol saved (by any window): this folder's schematic draws and netlists it anew
  listen<string>("symbols-changed", ({ payload }) => {
    const { items, path } = useS.getState();
    // (a symbol: every window of its folder; a diagram's folder model or SPICE block: its diagrams, not itself)
    const symbol = isSymbolDoc(payload);
    if (dirOf(payload) === dirOf(path) && payload !== path && (symbol || isModelicaDoc(path) || !isModelicaDoc(payload))) void loadSymbols(items, undefined, { force: true }).catch(() => {}).finally(refreshNets);
  });
  useS.subscribe((s, prev) => {
    // the file open here (opened again from another window: this one comes forward instead)
    if (s.path !== prev.path || s.unwritten !== prev.unwritten) resyncDoc();
    // mirror unsaved work for exits we cannot intercept (Dock > Quit, logout, crashes)
    if (s.items === prev.items && s.dirty === prev.dirty && s.path === prev.path && s.text === prev.text) return;
    clearTimeout(mirrorTimer);
    mirrorTimer = setTimeout(async () => {
      if (!s.dirty) return recover("recovery_clear");
      // (in the Text view: what is typed; in the Icon view: the diagram with the icon as drawn)
      const items = s.view === "text" && s.text != null ? await invoke<Item[]>("mo_parse", { text: s.text }).catch(() => s.items)
        : s.icon ? await withIcon(s.icon, s.items).then((r) => r.items, () => s.icon!.stash.items) : s.items;
      recover("recovery_save", { doc: { path: s.path, items, unwritten: useS.getState().unwritten } });
    }, 800);
  });
}

const fail = (what: string) => (e: unknown) => message(`${what}: ${e}`, { title: "fabelica", kind: "error" });

/** A window of its own, opened for `args` (a file, `--restore`, `--new-symbol <folder>`); none: an
 *  empty schematic. */
export const newWindow = (args: string[] = []) => invoke("new_window", { args }).catch(fail("Cannot open a window"));
/** The window that has `path` open, brought to the front (`claim`: none has it, it is this one's
 *  from now on: one window opens it, even if two try at once). */
const docWindow = (path: string, focus = true, claim = false) => invoke<string | null>("doc_window", { path, focus, claim }).catch(() => null);
/** Whether another window has `path` open (brought to the front if `focus`). */
const elsewhere = async (path: string, focus = true) => ((at) => !!at && at !== getCurrentWindow().label)(await docWindow(path, focus));
/** The file this window has open, told again (a claim that came to nothing). */
const resyncDoc = () => ((s) => void invoke("doc_path", { path: s.path && s.path !== s.unwritten ? s.path : null }).catch(() => {}))(useS.getState());
/** The empty diagram a new window starts with, while it is untouched: its path (none: another document). */
let fresh: string | null = null;
useS.subscribe((s) => void (fresh && (s.path !== fresh || s.dirty) && (fresh = null)));
/** This window holds nothing yet (untitled, untouched, or the empty diagram it started with): what is
 *  opened goes here, not into a new one. */
export const untouched = () => ((s) => !s.dirty && (!s.items.length && !s.path || !!fresh && s.path === fresh))(useS.getState());

/** Open a schematic: `path`, or one picked in the file dialog. Open already: its window comes
 *  forward; else here if this window holds nothing yet, otherwise in a window of its own. */
export async function openFile(path?: string) {
  if (path === undefined) {
    const picked = await open({ filters: OPEN_FILTERS, multiple: false });
    if (typeof picked !== "string") return;
    path = picked;
  }
  // (this window's own file: read again, as asked; another's: shown there; none: here, claimed)
  const here = untouched(), at = await docWindow(path, true, here);
  if (at && at !== getCurrentWindow().label) return;
  if (!at && !here) return void newWindow([path]);
  if (at && !(await discardOk())) return;
  try {
    await openPath(path);
  } catch (e) {
    resyncDoc();
    await fail(`Cannot open ${path}`)(e);
  }
}
/** `base.ext`, or `base-2.ext` … if that is taken: the name of no file there. */
async function freeName(base: string, ext: string) {
  let path = `${base}.${ext}`;
  for (let k = 2; await invoke<boolean>("path_exists", { path }); k++) path = `${base}-${k}.${ext}`;
  return path;
}

/** Open a schematic, or a netlist as a new schematic of it: beside it (its .includes found from
 *  there), never saved over it: name.asc, or name-2.asc … if that is taken. */
async function openPath(path: string) {
  // (a project of nomosim's days: its files by fabelica's names on disk first, said once)
  const converted = isModelicaDoc(path) ? await invoke<string[]>("mo_convert_nomosim", { dir: dirOf(path) ?? "" }).catch(() => []) : [];
  if (converted.length) void message(`This project was made with nomosim, fabelica's name before. ${converted.length} of its files now use fabelica's names (Nomosim → Fabelica, nomosim.json → fabelica.json):\n\n${converted.map(fileName).join("\n")}\n\nTheir originals are kept in .nomosim-backup beside them.`, { title: "fabelica" });
  const [items, netlist] = await invoke<[Item[], boolean]>("open_asc", { path });
  if (!netlist) return loadDoc(items, path);
  const asc = await freeName(path.replace(/\.[^./\\]*$/, ""), "asc");
  await loadDoc(items, asc, true); // (its first save asks where, offering this name: a file made there since is not overwritten unasked)
  useS.setState({ dirty: true });
}
let saveQueue: Promise<unknown> = Promise.resolve();

const MODEL_FILE = /\.(lib|sub|mod|inc|cir|sp|spi|bjt|dio|jft|mos)$/i; // (not .net: a whole circuit, LTspice's netlist of a schematic)
/** What dropping these files does (null: nothing). */
export const dropAction = (paths: string[]) =>
  paths.some((p) => /\.asc$/i.test(p)) ? "Open schematic" : paths.some(isModelicaDoc) ? "Open diagram" : paths.some(isSymbolDoc) ? "Open symbol"
    : paths.some((p) => MODEL_FILE.test(p)) && !isSymbolDoc(useS.getState().path) ? "Add as .include directive" : null; // (a symbol holds no directives)
/** Dropped files: a schematic opens, model files become `.include` directives (relative to the
 *  schematic's folder when inside it, as LTspice writes them). */
export async function dropFiles(paths: string[]) {
  if (useS.getState().dialog) return;
  // (a dropped .cir is a model to include, mostly: a netlist opens by File → Open)
  const asc = paths.find((p) => /\.asc$/i.test(p)) ?? paths.find(isModelicaDoc) ?? paths.find(isSymbolDoc);
  if (asc) return openFile(asc);
  const models = isSymbolDoc(useS.getState().path) ? [] : paths.filter((p) => MODEL_FILE.test(p));
  if (models.length) newItem({ t: "text", x: 0, y: 0, directive: true, text: models.map((p) => `.include "${relToDoc(p)}"`).join("\n") });
}

/** Save (as): true once the file is written. */
export async function saveFile(as = false): Promise<boolean> {
  // (a dialog to come: a Quit waits for it, as for discardOk's; a plain save does not stop a Quit)
  const { path, unwritten } = useS.getState(), asks = as || !path || path === unwritten;
  if (asks) prompting++;
  try {
    return await saveNow(as);
  } finally {
    if (asks) prompting--;
  }
}
async function saveNow(as: boolean): Promise<boolean> {
  const prev = useS.getState().path;
  const { ext, filters } = saveAs(isSymbolDoc(prev), isModelicaDoc(prev));
  let path = prev;
  if (as || !path || path === useS.getState().unwritten) path = await save({ filters, defaultPath: path ?? `untitled.${ext}` });
  if (!path) return false;
  if (/\.(as[cy]|mo)$/i.test(path) && (isSymbolDoc(path) !== isSymbolDoc(prev ?? "") || isModelicaDoc(path) !== isModelicaDoc(prev))) {
    // (a schematic is no symbol or Modelica diagram, nor the other way round: written as one, the other's lines are lost)
    const kind = isModelicaDoc(prev) ? "Modelica diagram saves as .mo" : isSymbolDoc(prev ?? "") ? "symbol saves as .asy" : "schematic saves as .asc";
    await message(`A ${kind}.`, { title: "fabelica" });
    return false;
  }
  // GTK save dialogs do not add the filter's extension, and checked for overwrite without it
  const bare = !path.toLowerCase().endsWith(`.${ext}`);
  if (bare) path += `.${ext}`;
  // (open in another window: the two would write over each other)
  if ((path !== prev || prev === useS.getState().unwritten) && (await elsewhere(path, false))) { // (a restored copy's first save too)
    await message(`${fileName(path)} is open in another window: close it there first.`, { title: "fabelica" });
    return false;
  }
  if (bare && (await invoke<boolean>("path_exists", { path })) && !(await ask(`${fileName(path)} already exists. Replace it?`, { title: "fabelica", kind: "warning" }))) return false;
  await applyView(); // (the Text view's edits, the Icon view's drawing are the document)
  let items = useS.getState().items;
  // (the Text view's text as saved: typed on during the save, that is not written, nor lost)
  let text = useS.getState().text;
  const doc = docId();
  // another folder: symbols from next to the old file go along on request (else its parts lose
  // them). Asked before the path changes, so no run (live mode) meanwhile looks in the new folder.
  const [from, to] = [dirOf(prev), dirOf(path)], names = items.flatMap((it) => (it.t === "sym" ? [it.sym] : []));
  const found = prev && from && to && from !== to
    ? await invoke<[string, boolean][]>("folder_symbols", { from, to, names, copy: false, doc: prev }).catch(async (e) => (await fail("Cannot check the old folder's symbols")(e), []))
    : [];
  const [own, clash] = [found.filter(([, c]) => !c).map(([f]) => f), found.filter(([, c]) => c).map(([f]) => f)];
  // a different file of the same name over there: it would be used instead (and is not overwritten)
  const differ = clash.length ? `\n\nThe new folder has its own, different ${clash.join(", ")}: the schematic will use ${clash.length > 1 ? "those" : "that one"} there.` : "";
  // decided now (Cancel stops the Save As), copied once the schematic is written (a failed save
  // leaves no copies behind); custom buttons answer with their label
  let carry = false;
  if (own.length) {
    const what = isModelicaDoc(prev) ? "The diagram uses models and blocks" : `The schematic uses ${own.some((f) => /\.asc$/i.test(f)) ? "symbols and block schematics" : "symbols"}`;
    const r = await message(`${what} from its old folder: ${own.join(", ")}. Copy them to the new folder?${differ}`, { title: "fabelica", buttons: { yes: "Copy", no: "Don't copy", cancel: "Cancel" } });
    if (r === "Cancel") return false;
    carry = r === "Copy" || r === "Yes";
  }
  if (!own.length && clash.length) await message(differ.trim(), { title: "fabelica" });
  if (doc !== docId()) return false;
  // (a diagram saved as Tank2.mo is the model Tank2: Modelica finds a class by its file's name;
  // at every save, as an edit that can be undone)
  const stem = fileName(path).replace(/\.mo$/i, "");
  if (isModelicaDoc(path) && /^[A-Za-z_]\w*$/.test(stem) && !MO_KEYWORDS.has(stem)) {
    const named = await invoke<Item[] | null>("mo_rename", { items, name: stem }).catch(() => null);
    if (named && doc === docId() && useS.getState().items === items) {
      commit(named, []); // (parsed anew: other indices)
      items = useS.getState().items; // (as the diagram takes them)
      // (the Text view shows it named so: else its text would name it back; not over what was
      // typed meanwhile)
      if (useS.getState().view === "text") {
        const shown = await invoke<string>("mo_text", { items }).catch(() => null);
        if (shown != null && useS.getState().text === text) useS.setState({ text: (text = shown) });
      }
    }
  }
  try {
    // saves are written in the order they were requested: a newer snapshot never loses to an older one
    const write = (saveQueue = saveQueue.catch(() => {}).then(() => invoke("save_asc", { path, items }).catch((e) => saveBundled(path, items, e))));
    await write;
    if (doc !== docId()) return false; // (written, but another document is open now: not the one asked about)
    if (carry) await invoke("folder_symbols", { from, to, names, copy: true, doc: prev }).catch(fail("Cannot copy all symbols"));
    const moved = path !== useS.getState().path; // relative .include paths now resolve elsewhere
    // another folder: includes and folder symbols resolve elsewhere, for every tab's results
    const tabs = Object.fromEntries(Object.entries(useS.getState().tabs).map(([k, t]) => [k, { ...t, stale: true }]));
    useS.setState({ path, dirty: useS.getState().items !== items || useS.getState().text !== text, ...(moved && { tabs, ...(useS.getState().sim && { stale: true }) }) });
    if (moved) void loadSymbols(useS.getState().items).catch(() => {}).finally(refreshNets); // the new folder's symbols
    const first = prev === useS.getState().unwritten || !prev;
    useS.setState({ unwritten: null }); // (a file now: saved without asking from here on)
    if (isModelicaDoc(path) && (moved || first)) void adoptProject(prev ? dirOf(prev) : null); // (its project there: what was set before, what the folder has)
    refreshGit();
    return true;
  } catch (e) {
    await fail(`Cannot save ${path}`)(e);
    return false;
  }
}
/** A class of the bundled Fabelica library saved (its copy, Open class): the library copied where it is edited
 *  from then on (the project's Libraries folder, or the user's own library folder), saved there;
 *  else the save's error as it was. */
async function saveBundled(path: string, items: Item[], e: unknown) {
  if (!String(e).startsWith("bundled:")) throw e;
  const r = await message("This class is part of the Fabelica library as built into fabelica, which is read only. To edit it, the Fabelica library is copied into a library folder (once): its classes are then used from there.\n\nInto this project: its Libraries folder, for this project only. Into my libraries: ~/Documents/fabelica/Libraries, for every project.",
    { title: "fabelica", kind: "info", buttons: { yes: "Into this project", no: "Into my libraries", cancel: "Cancel" } });
  if (r === "Cancel") throw "not saved: the Fabelica library stays as built into fabelica (the change is in this window, unsaved)";
  await invoke("mo_copy_fabelica_lib", { path, to: r === "Into this project" || r === "Yes" ? "project" : "user" });
  await refreshLibrarySymbols();
  await invoke("save_asc", { path, items });
}
async function newFile() {
  if (await discardOk()) await loadDoc([], null);
}
/** ⌘W: this window closes (asking about unsaved changes); the last one stays, as an empty schematic. */
export async function closeDoc() {
  if ((await invoke<number>("window_count").catch(() => 1)) > 1) await getCurrentWindow().close();
  else await newFile();
}
/** `name` with an extension (TankWithPlc.mo): a document of that kind, not yet a file (its first save asks). */
async function openExample(items: Item[], name?: string) {
  if (await discardOk()) await (name?.includes(".") ? loadDoc(items, name, true) : loadDoc(items, null));
}
/** One of the app's examples, by its name in the `examples` list: read as it is opened. */
export const openNamedExample = async (name: string) => {
  const items = await invoke<Item[]>("example", { name });
  // (one with SPICE blocks: in the folder their schematics are written to, still unwritten)
  const dir = await invoke<string | null>("example_dir", { name, dir: null });
  return openExample(items, dir ? `${dir}${dir.includes("\\") ? "\\" : "/"}${name}` : name);
};
/** A library's example (the MSL's, the user's), in its class's file as Open class finds it: here
 *  if this window holds nothing yet. */
export const openLibExample = async (name: string) => {
  const path = await invoke<string | null>("mo_class_file", { name, dir: null, libraries: useS.getState().libraries, scope: "" });
  if (!path) return void message(`${name}: no file of it found`, { title: "fabelica" });
  await openFile(path);
};
/** An empty Modelica diagram: a model to place components in. */
export const newDiagram = () => openExample([{ t: "raw", line: "model Untitled\nend Untitled;\n" }], "Untitled.mo");
/** An empty SPICE schematic: here if this window holds nothing yet, else in a window of its own. */
export const newSchematic = async () => (untouched() ? loadDoc([], null) : newWindow(["--schematic"]));
/** A new symbol to draw: its first save asks where (beside the schematics that place it, `dir`:
 *  of this window's). This window holds something: in a window of its own. */
export async function newSymbol(dir = dirOf(useS.getState().path)) {
  if (!untouched()) return void newWindow(["--new-symbol", dir ?? ""]);
  // (a name no file there has: the new symbol is no other one's)
  // (in the folder's own separator; a root's ends in one)
  const sep = dir?.includes("\\") ? "\\" : "/";
  const path = dir ? await freeName(`${dir.endsWith(sep) ? dir : dir + sep}untitled`, "asy") : "untitled.asy";
  await loadDoc([{ t: "raw", line: "SymbolType CELL" }, { t: "raw", line: "SYMATTR Prefix X" }], path, true);
}

/** A block's schematic in place of this one (`up`: the one above); the way back is kept. */
export async function openSheet(path: string, up = false) {
  if (await elsewhere(path)) return; // (open in another window: there)
  if (!(await discardOk())) return;
  // (after the save it may have asked for: where it went; a never written document has no way back)
  const { path: from, parents, unwritten } = useS.getState();
  try {
    await openPath(path);
    useS.setState({ parents: up ? parents.slice(0, -1) : from && from !== unwritten ? [...parents, from] : [] });
  } catch (e) {
    await fail(`Cannot open ${path}`)(e);
  }
}
/** This schematic's block symbol (`name.asy` beside it): placed in another schematic of the folder,
 *  it stands for this one, its port labels the pins. */
export async function blockSymbol() {
  // (saved first: a block runs the file, whose labels its pins must match)
  if (useS.getState().dirty && !(await saveFile())) return;
  const { path, unwritten, items } = useS.getState();
  if (!path || path === unwritten) return void message("Save the schematic first: its symbol goes beside it.", { title: "fabelica" });
  const name = fileName(path).replace(/\.asc$/i, "");
  try {
    const there = await invoke<string | null>("block_symbol", { path, items, replace: false });
    if (there) {
      if (!(await ask(`${there} already exists. Replace it with a new block symbol?`, { title: "fabelica", kind: "warning" }))) return;
      await invoke("block_symbol", { path, items, replace: true });
    }
  } catch (e) {
    return void message(String(e), { title: "No block symbol", kind: "warning" });
  }
  await message(`The block symbol ${name} is written. Place it (Component, ${name}) in a schematic in this folder: it stands for this one, its port labels are the pins.`, { title: "fabelica" });
}

/** Export code: a Modelica diagram's, its cycle time asked. */
export function exportCodeAsked(target: "c" | "st" | "plcopen" | "mpy") {
  if (!isModelicaDoc(useS.getState().path)) return void message("Code is exported from a Modelica diagram: its controllers and logic.", { title: "Export code" });
  useS.setState({ dialog: { k: "export-code", target } });
}

/** Export MTP: a Modelica diagram's, its endpoint and nodes asked. */
export function exportMtpAsked() {
  if (!isModelicaDoc(useS.getState().path)) return void message("An MTP is exported from a Modelica diagram of Fabelica.Automation.MTP's blocks.", { title: "Export MTP" });
  useS.setState({ dialog: { k: "export-mtp" } });
}

/** Export BatchML: a Modelica diagram's recipe (its ServiceSteps), into a folder asked. */
export async function exportBatchmlAsked() {
  const path = useS.getState().path;
  if (!isModelicaDoc(path)) return void message("BatchML is exported from a Modelica diagram with a recipe: a sequence of ServiceSteps, each connected to a PEA's procedure.", { title: "Export BatchML" });
  const out = await open({ directory: true, defaultPath: (path && dirOf(path)) || undefined, title: "Export the BatchML into" });
  if (typeof out !== "string") return;
  exportBatchml(out).then((files) => void message(`${files.map(fileName).join(", ")}: written into ${out}.`, { title: "BatchML exported" }),
    (e) => void message(String(e), { title: "Export BatchML", kind: "warning" }));
}

/** Export an FMU (FMI 2.0 or 3.0): a Modelica diagram's, into a folder asked. */
export async function exportFmuAsked(fmi: "2" | "3") {
  const path = useS.getState().path;
  if (!isModelicaDoc(path)) return void message("An FMU is exported from a Modelica diagram: the diagram as it runs.", { title: "Export FMU" });
  const out = await open({ directory: true, defaultPath: (path && dirOf(path)) || undefined, title: `Export the FMU (FMI ${fmi}.0) into` });
  if (typeof out !== "string") return;
  exportFmu(fmi, out).then(([files, note]) => void message(`${files.map(fileName).join(", ")}: written into ${out}.${note ? `\n\n${note}` : ""}`, { title: "FMU exported" }),
    (e) => void message(String(e), { title: "Export FMU", kind: "warning" }));
}

/** A schematic's symbol (its block symbol, name.asy beside it): opened to edit, made first if
 *  there is none. A symbol's schematic the other way round is File → Open. */
export async function openSymbolOf() {
  const { path, unwritten } = useS.getState();
  if (!path || path === unwritten) return void message("Save the schematic first: its symbol goes beside it.", { title: "fabelica" });
  const asy = path.replace(/\.asc$/i, ".asy");
  if (!(await invoke<boolean>("path_exists", { path: asy }))) {
    if (!(await ask(`${fileName(path)} has no symbol yet. Make its block symbol (its port labels are the pins)?`, { title: "fabelica" }))) return;
    const done = await invoke("block_symbol", { path, items: useS.getState().items, replace: false }).then(() => true).catch(async (e) => (await fail("Cannot make the symbol")(e), false));
    if (!done) return;
  }
  await openFile(asy);
}

/** The window's start: its symbols, the examples (by theme, to `examples`), then what it was opened
 *  for: the command line's file, unsaved work restored, a new symbol, Open instance (`--watch`). */
export async function boot(examples: (themes: [string, [string, string][]][]) => void) {
  await loadSymbols();
  const themes = new Map<string, [string, string][]>();
  for (const [theme, name, title] of await invoke<[string, string, string][]>("examples")) themes.set(theme, [...(themes.get(theme) ?? []), [name, title]]);
  examples([...themes]);
  // (the first window: the command line's; another: what it was opened for)
  const args = await invoke<string[]>("cli_args");
  const file = args.find((a) => /\.asc$/i.test(a) || isModelicaDoc(a) || isSymbolDoc(a) || NETLIST.test(a));
  const main = getCurrentWindow().label === "main";
  if (args.includes("--new-symbol")) return void newSymbol(args[args.indexOf("--new-symbol") + 1] || null);
  if (main || args.includes("--restore")) {
    const rec = await invoke<{ path: string | null; items: Item[]; unwritten?: string | null } | null>("recovery_take");
    // an empty document is a valid snapshot too (the user deleted everything)
    const restore = Array.isArray(rec?.items) && (await ask(`Restore unsaved changes${rec.path ? ` to ${rec.path}` : ""} from the last session?`, { title: "fabelica", kind: "info" }));
    await invoke("recovery_resolve", { keep: restore }).catch(() => {}); // restore: becomes this window's recovery file
    if (restore) {
      // (a document never written, an opened netlist's .asc: its first save asks, as it would have;
      // as the snapshot says, else by whether its file is there)
      const unwritten = !!rec!.path && (rec!.unwritten === rec!.path || !(await invoke<boolean>("path_exists", { path: rec!.path })));
      // (open in another window by now: restored as a copy, whose first save asks where)
      const other = rec!.path && !unwritten ? await docWindow(rec!.path, false, true) : null;
      await loadDoc(rec!.items, rec!.path, unwritten || (!!other && other !== getCurrentWindow().label));
      useS.setState({ dirty: true });
      // (the file asked for: in a window of its own, unless it is the one restored)
      if (file && !(await docWindow(file))) void newWindow([file, ...args.filter((a) => a === "--run")]);
    } else if (!main) return void getCurrentWindow().destroy(); // (opened only for it)
    // more unsaved work (several windows were open): each in a window of its own, asked there
    if (main) for (let k = await invoke<number>("recovery_count").catch(() => 0); k > 0; k--) void newWindow(["--restore"]);
    if (restore) return;
  }
  // (unless another window has the file by now: that one comes forward, one opened for it closes)
  // (this window's own claim, from before a reload of its page: opened here all the same)
  if (file && ((at) => at && at !== getCurrentWindow().label)(await docWindow(file, true, true))) return void (!main && getCurrentWindow().destroy());
  try {
    if (file) await openPath(file);
    // (nothing to open: an empty Modelica diagram, fabelica's own kind; `--schematic`, an empty schematic)
    else if (!args.includes("--schematic")) {
      await newDiagram();
      fresh = useS.getState().path;
    }
    if (args.includes("--run")) await simulate();
    // (Open instance: a component's class, with the values inside it of another window's run)
    if (file && args.includes("--watch")) watchRun(JSON.parse(args[args.indexOf("--watch") + 1]));
  } catch (e) {
    resyncDoc(); // (claimed, but maybe not opened: free again)
    await fail(`Cannot open ${file}`)(e);
  }
}
