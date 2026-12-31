import { useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { emitTo, listen } from "@tauri-apps/api/event";
import { ask, message, open, save } from "@tauri-apps/plugin-dialog";
import {
  Camera, Code, Component, Copy, FilePlus, FlipHorizontal2, FolderOpen, Moon, MousePointer2, Move, Network, Pause, Play, Redo2, RotateCw, Save,
  BookOpen, Circle, CircleHelp, Info, Pentagon, Plus, Scissors, X, ScrollText, SlidersHorizontal, Spline, Square, Sun, Tag, Type, Undo2, Zap,
  PictureInPicture2, Box, MonitorCog,
} from "lucide-react";
import type { Item } from "./types";
import { exportSchematic, isShown, Schematic } from "./Schematic";
import { Measurements, Waveform } from "./Waveform";
import { PoleZero } from "./PoleZero";
import { ExampleTree } from "./Examples";
import { checkForUpdate, installUpdate, useUpdate } from "./updater";
import { Dialogs } from "./Dialogs";
import { Activity, Spinner, useActivity } from "./activity";
import { StartProgress } from "./StartProgress";
import { MO_KEYWORDS } from "./geom";
import { Boundary } from "./Boundary";
import { analysesOf, closeTab, couplingTargets, exportBatchml, exportFmu, currentTab, dirOf, fileName, docId, isModelicaDoc, isSymbolDoc, viewOf, loadDoc, loadSymbols, placeSymbol, plotKind, probeMode, redo, refreshGit, refreshLibrarySymbols, refreshNets, relToDoc, selectTab, simulate, undo, useS, useStatus, adoptProject, withIcon, clock, moHalt, moPause, moRunning, moSet, moSnapshot, moStop, setMoMode, setView, applyView, setPace, addTrace, removeTrace, runState, sendPlotState, setTimeA, timeA, watchRun } from "./store";
import { saveRaw } from "./svgExport";
import { History } from "./History";
import { Faceplates, IconInspector, Manual, MoBrowser, MoInspector } from "./MoPanels";
import { LinearPanel, useLinearOut } from "./LinearPanel";
import { ApcPanel } from "./ApcPanel";
import { IdentPanel } from "./IdentPanel";
import { LearnPanel } from "./LearnPanel";
import { TestsPanel } from "./TestsPanel";
import { RequirementsPanel } from "./RequirementsPanel";
import { View3D } from "./View3D";
import { Playback, runTime } from "./Playback";
import { usePick } from "./lib/usePick";
import { relay3dMenu, sentEdits, useView3dOut, view3dWindow } from "./View3DWindow";
import { check, CheckLog, ProblemCount, ProblemsPanel, useProblems } from "./problems";
import { mirror, modelSub, rotate, signalKind } from "./geom";
import { ANALYSES, si, siFixed, tokens } from "./spice";
import { editorCommand, MoEditor, NetlistView } from "./MoEditor";
import { copySelection, deleteSelection, duplicate, installClipboardEvents, newItem, pasteClipboard, placeFlag, swallow, TEXT_FIELD, textField, transform } from "./actions";
import { ContextMenu, openMenu } from "./Menu";
import { Toolbar, ToolbarButton, ToolbarSeparator, ToolbarSpacer } from "./ui/toolbar";
import { StatusBar, StatusSegment } from "./ui/status-bar";
import { initializeTheme, updateThemePreference, type ThemeMode } from "./lib/theme";
import { cn, keys, MAC } from "./lib/utils";

/** Phasor as magnitude ∠ phase in degrees, the way the lecture writes it (230 V ∠ −120.0°). */
const polar = (re: number, im: number, unit: string) => {
  const deg = (Math.atan2(im, re) * 180) / Math.PI;
  return `${si(Math.hypot(re, im), unit, 4)} ∠ ${(Math.abs(deg) < 0.05 ? 0 : deg).toFixed(1).replace("-", "−")}°`;
};

const glyph = (d: string) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeLinecap="round" strokeLinejoin="round"><path d={d} /></svg>
);
const G = {
  res: glyph("M2 12h4l1.5-4 3 8 3-8 3 8 1.5-4h4"),
  cap: glyph("M2 12h8M10 5v14M14 5v14M14 12h8"),
  ind: glyph("M2 12h2.5a2.5 2.5 0 0 1 5 0a2.5 2.5 0 0 1 5 0a2.5 2.5 0 0 1 5 0H22"),
  diode: glyph("M2 12h6M16 12h6M8 6v12l8-6zM16 6v12"),
  gnd: glyph("M12 3v9M4 12h16l-8 9z"),
  volt: glyph("M12 2v3M12 19v3M12 5a7 7 0 1 0 0 14a7 7 0 1 0 0-14M9 12c1-2.5 2-2.5 3 0s2 2.5 3 0"),
};

/** Netlists the app opens (as schematics of them); the core's is_netlist decides, this list offers. */
const NETLIST_EXT = ["cir", "net", "sp", "spi", "ckt"];
const NETLIST = new RegExp(`\\.(${NETLIST_EXT.join("|")})$`, "i");
const OPEN_FILTERS = [{ name: "Schematic, diagram, netlist or symbol", extensions: ["asc", "mo", ...NETLIST_EXT, "asy"] }, { name: "LTspice schematic", extensions: ["asc"] }, { name: "Modelica diagram", extensions: ["mo"] }, { name: "SPICE netlist", extensions: NETLIST_EXT }, { name: "Symbol", extensions: ["asy"] }];
/** What a document saves as: a symbol as a symbol, else a schematic. */
const saveAs = (symbol: boolean, mo = false) => (symbol ? { ext: "asy", filters: [{ name: "Symbol", extensions: ["asy"] }] } : mo ? { ext: "mo", filters: [{ name: "Modelica diagram", extensions: ["mo"] }] } : { ext: "asc", filters: [{ name: "LTspice schematic", extensions: ["asc"] }] });
/** Typing into a text field, or in a dialog (a focused checkbox or button must not swallow the hotkeys). */
const typing = (e: KeyboardEvent) => e.target instanceof HTMLElement && e.target.closest(`${TEXT_FIELD},select,dialog`) !== null;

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

/** The libraries of what the window holds (app menu, ⌘/Ctrl+,): a diagram's Modelica libraries,
 *  else the model library folders (the component dialog's library view). */
const openLibraries = () => useS.setState({ dialog: isModelicaDoc(useS.getState().path) ? { k: "mo-libraries" } : { k: "parts", libraries: true } });

/** Installed once, outside React: quitting must keep working even if the UI tree crashed. */
export function installGuards() {
  // a mouse click must not leave focus on a button (Windows/Linux webviews focus it): Space/Enter
  // would then "click" it again instead of reaching the app hotkeys (e.g. Run turned Halt).
  // Keyboard (Tab) focus is unaffected; dialogs keep normal focus handling.
  document.addEventListener("mousedown", (e) => {
    const t = e.target as Element | null;
    if (t?.closest?.("button, input[type=checkbox], input[type=radio]") && !t.closest("dialog")) e.preventDefault();
  });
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
  // the menu bar's commands, for this window when it is the focused one. The 3D view's window of its own: a
  // text field's of its properties where one has the keys, else its document's, that field left first (its
  // edit into the document before the command); here, outside React, which a fault there may take down
  const me = getCurrentWebviewWindow();
  if (!me.label.startsWith("view3d-")) {
    void me.listen<string>("menu", (e) => command(e.payload));
    // (its 3D view's window's, not of a field there: the document's, not of a field here that kept the keys
    // while that window was in front, which is left first, taking its edit as leaving a field does)
    void me.listen<{ id: string; after: number }>("3d:menu", (e) => relay3dMenu(e.payload, (id) => void (textField()?.blur(), command(id))));
  } else {
    const forward = (id: string) => void (textField()?.blur(), emitTo(me.label.slice("view3d-".length), "3d:menu", { id, after: sentEdits() }));
    void me.listen<string>("menu", ({ payload: id }) => {
      const field = textField();
      if (field && ["undo", "redo", "cut", "copy", "paste"].includes(id)) return void document.execCommand(id);
      if (field && id === "select-all") return field.select();
      if (field && ["duplicate", "delete", "rotate", "mirror"].includes(id)) return;
      forward(id);
    });
    // (the document's keys as App takes them, where no field has them: Delete everywhere; Windows, Linux, which
    // have no keys of a menu's, Ctrl's too)
    // (not a key a field takes, a choice, a dialog, nor one while its menu is open, as App's `typing`)
    window.addEventListener("keydown", (e) => {
      if (e.repeat || useS.getState().menu || (e.target instanceof Element && e.target.closest(`${TEXT_FIELD},select,dialog`))) return;
      const k = e.key.toLowerCase();
      // (Ctrl+W: this window closed, as ⌘W closes it, not its document)
      if (e.ctrlKey && !MAC && k === "w") return void (e.preventDefault(), getCurrentWindow().close());
      const id = e.ctrlKey && !MAC ? ({ z: e.shiftKey ? "redo" : "undo", y: "redo", s: e.shiftKey ? "save-as" : "save", d: "duplicate", enter: "run", a: "select-all", r: "rotate", e: "mirror", o: "open", k: "component", l: "panel", ",": "libraries" } as Record<string, string>)[k]
        : !e.ctrlKey && !e.metaKey && (k === "delete" || k === "backspace") ? "delete" : undefined;
      if (id) e.preventDefault(), forward(id);
    });
  }
  // Windows: WebView2's own browser keys never act, whatever the page does with the key: Ctrl+R
  // and F5 would reload the page and lose the schematic, Ctrl+P print, Ctrl+F find, Ctrl+N a window
  // (by the key's place, as WebView2 takes them: a Cyrillic layout's Ctrl+К is Ctrl+R; Alt+← → would
  // leave the page). ponytail: a list; WebView2's AreBrowserAcceleratorKeysEnabled(false) on each
  // window would cover every such key (needs the webview2-com crate on Windows)
  if (!MAC) window.addEventListener("keydown", (e) => void (((e.ctrlKey && /^Key[RPSONFGJUHT]$/.test(e.code)) || /^(F(3|5|7|11|12)|BrowserRefresh|BrowserBack|BrowserForward)$/.test(e.code) || (e.altKey && /^Arrow(Left|Right)$/.test(e.code))) && e.preventDefault()), true);
  listen("libraries-changed", () => void refreshLibrarySymbols().catch(() => {}));
  // a symbol saved (by any window): this folder's schematic draws and netlists it anew
  listen<string>("symbols-changed", ({ payload }) => {
    const { items, path } = useS.getState();
    // (a symbol: every window of its folder; a diagram's folder model or SPICE block: its diagrams, not itself)
    const symbol = isSymbolDoc(payload);
    if (dirOf(payload) === dirOf(path) && payload !== path && (symbol || isModelicaDoc(path) || !isModelicaDoc(payload))) void loadSymbols(items, undefined, { force: true }).catch(() => {}).finally(refreshNets);
  });
  installClipboardEvents();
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
const newWindow = (args: string[] = []) => invoke("new_window", { args }).catch(fail("Cannot open a window"));
/** The window that has `path` open, brought to the front (`claim`: none has it, it is this one's
 *  from now on: one window opens it, even if two try at once). */
const docWindow = (path: string, focus = true, claim = false) => invoke<string | null>("doc_window", { path, focus, claim }).catch(() => null);
/** Whether another window has `path` open (brought to the front if `focus`). */
const elsewhere = async (path: string, focus = true) => ((at) => !!at && at !== getCurrentWindow().label)(await docWindow(path, focus));
/** The file this window has open, told again (a claim that came to nothing). */
const resyncDoc = () => ((s) => void invoke("doc_path", { path: s.path && s.path !== s.unwritten ? s.path : null }).catch(() => {}))(useS.getState());
/** This window holds nothing yet (untitled, untouched): what is opened goes here, not into a new one. */
const untouched = () => ((s) => !s.items.length && !s.dirty && !s.path)(useS.getState());

/** Open a schematic: `path`, or one picked in the file dialog. Open already: its window comes
 *  forward; else here if this window holds nothing yet, otherwise in a window of its own. */
async function openFile(path?: string) {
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
const dropAction = (paths: string[]) =>
  paths.some((p) => /\.asc$/i.test(p)) ? "Open schematic" : paths.some(isModelicaDoc) ? "Open diagram" : paths.some(isSymbolDoc) ? "Open symbol"
    : paths.some((p) => MODEL_FILE.test(p)) && !isSymbolDoc(useS.getState().path) ? "Add as .include directive" : null; // (a symbol holds no directives)
/** Dropped files: a schematic opens, model files become `.include` directives (relative to the
 *  schematic's folder when inside it, as LTspice writes them). */
async function dropFiles(paths: string[]) {
  if (useS.getState().dialog) return;
  // (a dropped .cir is a model to include, mostly: a netlist opens by File → Open)
  const asc = paths.find((p) => /\.asc$/i.test(p)) ?? paths.find(isModelicaDoc) ?? paths.find(isSymbolDoc);
  if (asc) return openFile(asc);
  const models = isSymbolDoc(useS.getState().path) ? [] : paths.filter((p) => MODEL_FILE.test(p));
  if (models.length) newItem({ t: "text", x: 0, y: 0, directive: true, text: models.map((p) => `.include "${relToDoc(p)}"`).join("\n") });
}

/** Save (as): true once the file is written. */
async function saveFile(as = false): Promise<boolean> {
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
  // (the save's own edits, each one that can be undone: the items parsed anew, other indices)
  const adopt = async (next: Item[] | null) => {
    if (!next || doc !== docId() || useS.getState().items !== items) return;
    useS.setState({ items: next, past: [...useS.getState().past.slice(-199), items], future: [], sel: [] });
    items = next;
    // (the Text view shows it so: else its text would change it back; not over what was typed meanwhile)
    if (useS.getState().view === "text") {
      const shown = await invoke<string>("mo_text", { items }).catch(() => null);
      if (shown != null && useS.getState().text === text) useS.setState({ text: (text = shown) });
    }
  };
  // (a library's diagram, its blocks copied along into a folder of its own: its `within` would
  // still take them from the library's package, not the copies beside it)
  if (carry && isModelicaDoc(path) && to) await adopt(await invoke<Item[] | null>("mo_unwithin", { items, dir: to }).catch(() => null));
  // (a diagram saved as Tank2.mo is the model Tank2: Modelica finds a class by its file's name; at every save)
  const stem = fileName(path).replace(/\.mo$/i, "");
  if (isModelicaDoc(path) && /^[A-Za-z_]\w*$/.test(stem) && !MO_KEYWORDS.has(stem)) await adopt(await invoke<Item[] | null>("mo_rename", { items, name: stem }).catch(() => null));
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
async function closeDoc() {
  if ((await invoke<number>("window_count").catch(() => 1)) > 1) await getCurrentWindow().close();
  else await newFile();
}
/** `name` with an extension (TankWithPlc.mo): a document of that kind, not yet a file (its first save asks). */
async function openExample(items: Item[], name?: string) {
  if (await discardOk()) await (name?.includes(".") ? loadDoc(items, name, true) : loadDoc(items, null));
}
/** One of the app's examples, by its name in the `examples` list: read as it is opened. */
const openNamedExample = async (name: string) => {
  const items = await invoke<Item[]>("example", { name });
  // (one with SPICE blocks: in the folder their schematics are written to, still unwritten)
  const dir = await invoke<string | null>("example_dir", { name, dir: null });
  return openExample(items, dir ? `${dir}${dir.includes("\\") ? "\\" : "/"}${name}` : name);
};
/** A library's example (the MSL's, the user's), in its class's file as Open class finds it: here
 *  if this window holds nothing yet. */
const openLibExample = async (name: string) => {
  const path = await invoke<string | null>("mo_class_file", { name, dir: null, libraries: useS.getState().libraries, scope: "" });
  if (!path) return void message(`${name}: no file of it found`, { title: "fabelica" });
  await openFile(path);
};
/** An empty Modelica diagram: a model to place components in. */
const newDiagram = () => openExample([{ t: "raw", line: "model Untitled\nend Untitled;\n" }], "Untitled.mo");
/** A new symbol to draw: its first save asks where (beside the schematics that place it, `dir`:
 *  of this window's). This window holds something: in a window of its own. */
async function newSymbol(dir = dirOf(useS.getState().path)) {
  if (!untouched()) return void newWindow(["--new-symbol", dir ?? ""]);
  // (a name no file there has: the new symbol is no other one's)
  // (in the folder's own separator; a root's ends in one)
  const sep = dir?.includes("\\") ? "\\" : "/";
  const path = dir ? await freeName(`${dir.endsWith(sep) ? dir : dir + sep}untitled`, "asy") : "untitled.asy";
  await loadDoc([{ t: "raw", line: "SymbolType CELL" }, { t: "raw", line: "SYMATTR Prefix X" }], path, true);
}

/** A block's schematic in place of this one (`up`: the one above); the way back is kept. */
async function openSheet(path: string, up = false) {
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
async function blockSymbol() {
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
function exportCodeAsked(target: "c" | "st" | "plcopen" | "mpy") {
  if (!isModelicaDoc(useS.getState().path)) return void message("Code is exported from a Modelica diagram: its controllers and logic.", { title: "Export code" });
  useS.setState({ dialog: { k: "export-code", target } });
}

/** Export MTP: a Modelica diagram's, its endpoint and nodes asked. */
function exportMtpAsked() {
  if (!isModelicaDoc(useS.getState().path)) return void message("An MTP is exported from a Modelica diagram of Fabelica.Automation.MTP's blocks.", { title: "Export MTP" });
  useS.setState({ dialog: { k: "export-mtp" } });
}

/** Export BatchML: a Modelica diagram's recipe (its ServiceSteps), into a folder asked. */
async function exportBatchmlAsked() {
  const path = useS.getState().path;
  if (!isModelicaDoc(path)) return void message("BatchML is exported from a Modelica diagram with a recipe: a sequence of ServiceSteps, each connected to a PEA's procedure.", { title: "Export BatchML" });
  const out = await open({ directory: true, defaultPath: (path && dirOf(path)) || undefined, title: "Export the BatchML into" });
  if (typeof out !== "string") return;
  exportBatchml(out).then((files) => void message(`${files.map(fileName).join(", ")}: written into ${out}.`, { title: "BatchML exported" }),
    (e) => void message(String(e), { title: "Export BatchML", kind: "warning" }));
}

/** Export an FMU (FMI 2.0 or 3.0): a Modelica diagram's, into a folder asked. */
async function exportFmuAsked(fmi: "2" | "3") {
  const path = useS.getState().path;
  if (!isModelicaDoc(path)) return void message("An FMU is exported from a Modelica diagram: the diagram as it runs.", { title: "Export FMU" });
  const out = await open({ directory: true, defaultPath: (path && dirOf(path)) || undefined, title: `Export the FMU (FMI ${fmi}.0) into` });
  if (typeof out !== "string") return;
  exportFmu(fmi, out).then(([files, note]) => void message(`${files.map(fileName).join(", ")}: written into ${out}.${note ? `\n\n${note}` : ""}`, { title: "FMU exported" }),
    (e) => void message(String(e), { title: "Export FMU", kind: "warning" }));
}

const viewsOffered = () => !isModelicaDoc(useS.getState().path) || useS.getState().moMode === "design";
/** What the menu bar's items do, by id (see build_menu), as the toolbar, hotkeys and context menus. */
const C: Record<string, () => unknown> = {
  open: () => openFile(), close: closeDoc, save: () => saveFile(), "save-as": () => saveFile(true),
  "new-symbol": () => newSymbol(), "block-symbol": blockSymbol,
  "export-svg": () => exportSchematic(),
  "export-plot": () => window.dispatchEvent(new Event("nomospice:export-plot")),
  "export-raw": () => useS.getState().sim?.run && saveRaw(),
  "export-c": () => exportCodeAsked("c"), "export-st": () => exportCodeAsked("st"), "export-plcopen": () => exportCodeAsked("plcopen"), "export-mpy": () => exportCodeAsked("mpy"), "export-mtp": exportMtpAsked, "export-batchml": () => void exportBatchmlAsked(), "export-fmu2": () => void exportFmuAsked("2"), "export-fmu3": () => void exportFmuAsked("3"),
  libraries: () => openLibraries(), "c-compiler": () => useS.setState({ dialog: { k: "c-compiler" } }), "language-model": () => useS.setState({ dialog: { k: "language-model" } }), "check-updates": () => checkForUpdate(true),
  about: () => useS.setState({ dialog: { k: "about" } }), help: () => useS.setState({ dialog: { k: "help" } }),
  manual: () => invoke("open_manual").catch((e) => message(String(e), { kind: "error" })),
  undo: () => undo(), redo: () => redo(), cut: () => copySelection(true), copy: () => copySelection(), paste: () => pasteClipboard(),
  "select-all": () => useS.setState({ sel: useS.getState().items.flatMap((it, i) => (it.t === "raw" || !isShown(it) ? [] : [i])) }),
  duplicate: () => duplicate(), delete: () => deleteSelection(), rotate: () => transform(rotate), mirror: () => transform(mirror),
  find: () => useS.setState({ dialog: { k: "find" } }),
  wire: () => useS.setState({ tool: { k: "wire" }, sel: [] }), ground: () => placeFlag("0"), label: () => newItem({ t: "flag", x: 0, y: 0, name: "" }),
  res: () => placeSymbol("res"), cap: () => placeSymbol("cap"), ind: () => placeSymbol("ind"), diode: () => placeSymbol("diode"),
  voltage: () => placeSymbol("voltage"), current: () => placeSymbol("current"), component: () => useS.setState({ dialog: { k: "parts" } }),
  comment: () => newItem({ t: "text", x: 0, y: 0, text: "", directive: false }), directive: () => newItem({ t: "text", x: 0, y: 0, text: "", directive: true }),
  select: () => useS.setState({ tool: { k: "select" } }), move: () => moveTool(), "delete-tool": () => useS.setState({ tool: { k: "delete" } }),
  run: () => simulate(), halt: () => (isModelicaDoc(useS.getState().path) ? moHalt() : useS.getState().running && invoke("halt")), "sim-command": () => useS.setState({ dialog: { k: "sim" } }),
  live: () => useS.setState({ live: !useS.getState().live }), "add-trace": () => useS.getState().sim?.run && useS.setState({ dialog: { k: "trace" } }),
  fit: () => window.dispatchEvent(new Event("nomospice:fit")),
  "zoom-in": () => window.dispatchEvent(new CustomEvent("nomospice:zoom", { detail: 1 })), "zoom-out": () => window.dispatchEvent(new CustomEvent("nomospice:zoom", { detail: -1 })),
  panel: () => togglePanel(), history: () => useS.setState({ panel: "history" }),
  "panel-linear": () => useS.setState({ panel: "linear" }), "panel-ident": () => useS.setState({ panel: "ident" }), "panel-learn": () => useS.setState({ panel: "learn" }), "panel-apc": () => useS.setState({ panel: "apc" }), "panel-tests": () => useS.setState({ panel: "tests" }),
  // (a diagram's views are Design's: as its toolbar offers them)
  "view-diagram": () => viewsOffered() && setView("diagram"), "view-text": () => viewsOffered() && setView("text"),
  "view-icon": () => (isModelicaDoc(useS.getState().path) ? viewsOffered() && setView("icon") : !isSymbolDoc(useS.getState().path) && openSymbolOf()),
  check: () => (useS.setState({ panel: "log" }), check(true)),
  "mode-design": () => setMoMode("design"), "mode-simulate": () => setMoMode("simulate"), "mode-realtime": () => setMoMode("realtime"),
  coupling: () => !moRunning(useS.getState()) && useS.setState({ dialog: { k: "coupling" } }), snapshot: () => useS.getState().mo && moSnapshot(),
  theme: () => window.dispatchEvent(new Event("nomospice:theme")), up: () => window.dispatchEvent(new Event("nomospice:up")),
};
/** Commands a Modelica diagram has no use for: LTspice's parts, labels, texts and analyses. */
const NOT_IN_DIAGRAMS = new Set(["ground", "label", "res", "cap", "ind", "diode", "voltage", "current", "comment", "directive", "sim-command", "live", "block-symbol"]);
/** Commands of a Modelica diagram alone: its check, modes, couplings, analyses. */
const ONLY_IN_DIAGRAMS = new Set(["check", "mode-design", "mode-simulate", "mode-realtime", "coupling", "snapshot", "panel-linear", "panel-ident", "panel-learn", "panel-apc", "panel-tests"]);
/** Commands a symbol has no use for (no parts, directives or analyses; drawn upright). */
const NOT_IN_SYMBOLS = new Set(["component", "directive", "ground", "res", "cap", "ind", "diode", "voltage", "current", "rotate", "mirror", "run", "sim-command", "live", "add-trace", "export-plot", "export-raw", "block-symbol", "export-c", "export-st", "export-plcopen", "export-mpy"]);

/** A hotkey: the menu bar's command `id`, by the same rules. */
const go = (id: string) => () => command(id);

/** A menu bar command for this window. Undo, Redo, Select All (Linux: Cut, Copy, Paste) in a text
 *  field are its own. (Its keys reach it only where the page lets them: see the keydown handler.) */
export function command(id: string) {
  const field = textField();
  // (the Text view's editor: its own Undo, Redo, Select All, Find; not over another field's)
  if ((!field || field.closest(".cm-editor")) && editorCommand(id)) return;
  if (field && (id === "undo" || id === "redo" || id === "cut" || id === "copy" || id === "paste")) return void document.execCommand(id);
  if (field && id === "select-all") return field.select();
  if (field && ["duplicate", "delete", "rotate", "mirror"].includes(id)) return; // (⌃R in a field: no part turns)
  const s = useS.getState();
  if (s.menu) useS.setState({ menu: null }); // (clicked in the menu bar)
  // a dialog open: ⌘W closes it (as Esc); the rest waits (it would replace the dialog and lose its edits)
  if (s.dialog) return void (id === "close" && useS.setState({ dialog: null }));
  if (isSymbolDoc(s.path) && NOT_IN_SYMBOLS.has(id)) return;
  if (!isModelicaDoc(s.path) && ONLY_IN_DIAGRAMS.has(id)) return;
  if (isModelicaDoc(s.path) && NOT_IN_DIAGRAMS.has(id)) return;
  if (s.view === "icon" && id === "component") return; // (an icon is drawn: no component placed there)
  void C[id]?.();
}

let booted = false;

/** That ngspice took the run's operating point from a transient run (see ngspice.rs), while its
 *  results are shown: the status bar counts it, the netlist panel lists it. */
const fallback = (run: { op_fallback?: string | null } | null | undefined) => (run?.op_fallback ? [run.op_fallback] : []);

export function App() {
  // (the run's state, not its ticks: those re-draw its clock only)
  const s = useS(useShallow((x) => ({
    hasItems: x.items.length > 0, sim: x.sim, tool: x.tool, selCount: x.sel.length, canUndo: x.past.length > 0, canRedo: x.future.length > 0,
    running: x.running, live: x.live, stale: x.stale, panel: x.panel, moOn: !!x.mo, moLive: moRunning(x), moPaused: !!x.mo?.paused, pace: x.pace, endless: x.endless, coupling: x.coupling, snapshots: x.snapshots, from: x.from, moMode: x.moMode, view: x.view, path: x.path, dirty: x.dirty, warnings: x.nets?.warnings, git: x.git, parents: x.parents, show3d: x.show3d, picture: x.picture, only3d: x.only3d, watch: x.watch,
  })));
  const [mode, setMode] = useState<ThemeMode>(() => initializeTheme().mode);
  const [split, setSplit] = useState(0.45);
  const [drop, setDrop] = useState<string | null>(null); // what releasing the dragged files would do

  // the menu bar's items are those of what the window holds (see build_menu)
  const menuKind = isModelicaDoc(s.path) ? "diagram" : isSymbolDoc(s.path) ? "symbol" : "schematic";
  useEffect(() => void invoke("menu_kind", { kind: menuKind }).catch(() => {}), [menuKind]);

  useEffect(() => {
    if (getCurrentWindow().label !== "main") return; // (once, not per window)
    const t = setTimeout(() => void checkForUpdate(), 4000); // a newer release on GitHub? (quietly, after startup)
    return () => clearTimeout(t);
  }, []);

  useEffect(() => {
    // files dragged in from the Finder / Explorer (Tauri's native drag & drop)
    const un = getCurrentWebview().onDragDropEvent(({ payload: p }) => {
      if (p.type === "enter") setDrop(dropAction(p.paths));
      else if (p.type === "leave") setDrop(null);
      else if (p.type === "drop") (setDrop(null), void dropFiles(p.paths));
    });
    return () => void un.then((f) => f());
  }, []);
  // (the examples by theme: [theme, [name, title][]][])
  const [examples, setExamples] = useState<[string, [string, string][]][]>([]);
  const mainRef = useRef<HTMLDivElement>(null);
  const view = viewOf(s.sim);
  const pz = view === "pz";
  const moDoc = isModelicaDoc(s.path), drawing = moDoc && s.moMode === "design";
  const showWave = (view === "plot" || pz) && !drawing; // (a diagram being drawn: the canvas alone)
  // (the plot in a window of its own: it asks for what to show; closed, the plot is here again)
  const [plotOut, setPlotOut] = useState(false);
  // (Simulate: no diagram, the plot instead; the plot in a window of its own: the diagram here)
  const simOnly = moDoc && s.moMode === "simulate" && s.view === "diagram" && !plotOut;
  // (the linear analysis in a window of its own: sent the diagram and run; closed, back here)
  const linearOut = useLinearOut(), view3dOut = useView3dOut();
  useEffect(() => useS.setState({ view3dOut }), [view3dOut]);
  // (the 3D view alone, in the diagram's place: the diagram's, not the Text view's, the icon's or Simulate's plot)
  const alone3d = moDoc && s.show3d && s.only3d && !view3dOut && s.view === "diagram" && !simOnly;
  // (3D alone: a part picked in it, its properties beside it at once)
  const partSel = useS((x) => x.sel.length === 1 && x.items[x.sel[0]]?.t === "sym");
  useEffect(() => useS.setState({ linearOut }), [linearOut]);
  // (the time cursor with the plot's window: the diagram here shows the run at the one set there, and that
  // window's follows this one's as the playback moves it. This window's is the cursor: each set there,
  // numbered, is taken and answered with the number it took last (`ack`), so that the plot window keeps
  // one of its own not yet taken over an answer to an older one, and two set at once end as one. Heard
  // from the start, before that window can set one)
  // (`epoch`: the run's state's, which clears the cursor: one set there before it is not taken here)
  const cursorOut = useRef({ a: null as number | null, ack: 0, epoch: 0, run: "" });
  useEffect(() => {
    const me = getCurrentWebviewWindow(), plot = `plot-${me.label}`, c = cursorOut.current;
    const hello = me.listen<string>("plot:hello", ({ payload }) => {
      if (payload !== plot) return;
      setPlotOut(true);
      sendPlotState(plot);
      // (a window anew: its numbers from 0 again)
      c.a = timeA(useS.getState().plot);
      c.ack = 0;
      void emitTo(plot, "plot:cursor", { t: c.a, ack: c.ack, epoch: c.epoch });
    });
    const closed = me.listen<string>("plot:closed", ({ payload }) => payload === plot && setPlotOut(false));
    const cursor = me.listen<{ t: number | null; seq: number; epoch: number }>("plot:cursor", ({ payload: p }) => {
      if (p.epoch !== c.epoch) return;
      c.ack = p.seq;
      c.a = p.t;
      setTimeA(p.t);
      void emitTo(plot, "plot:cursor", { t: p.t, ack: c.ack, epoch: c.epoch });
    });
    return () => void Promise.all([hello, closed, cursor]).then((fs) => fs.forEach((f) => f()));
  }, []);
  useEffect(() => {
    if (!plotOut) return;
    const plot = `plot-${getCurrentWebviewWindow().label}`, c = cursorOut.current;
    // (sent again when its run, the run's end or its traces change; the values it fetches itself; the
    // time cursor as it moves here)
    let last = "";
    c.run = runState(useS.getState().mo);
    // (the store as it is now, not the state handed over: a change made in a listener before this one, the cursor's
    // `at`, comes to the later listeners first, then the state from before it)
    return useS.subscribe(() => {
      const x = useS.getState();
      const key = `${x.sim?.run?.id}|${x.mo?.id}|${x.mo?.done}|${x.traces.map((t) => `${t.expr}:${t.unit}:${t.slot}`).join(",")}`;
      if (key !== last) (last = key), sendPlotState(plot);
      // (the run's state changed: it cleared the cursor, a new epoch, sent though the cursor was clear
      // before; the plot window takes it whatever it sent)
      const fresh = runState(x.mo) !== c.run;
      if (fresh) (c.run = runState(x.mo)), c.epoch++;
      if (fresh || timeA(x.plot) !== c.a) (c.a = timeA(x.plot)), void emitTo(plot, "plot:cursor", { t: c.a, ack: c.ack, epoch: c.epoch });
    });
  }, [plotOut]);

  useEffect(() => {
    if (booted) return; // StrictMode mounts twice in dev: restore/open/run exactly once
    booted = true;
    (async () => {
      await loadSymbols();
      const themes = new Map<string, [string, string][]>();
      for (const [theme, name, title] of await invoke<[string, string, string][]>("examples")) themes.set(theme, [...(themes.get(theme) ?? []), [name, title]]);
      setExamples([...themes]);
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
        if (args.includes("--run")) await simulate();
        // (Open instance: a component's class, with the values inside it of another window's run)
        if (file && args.includes("--watch")) watchRun(JSON.parse(args[args.indexOf("--watch") + 1]));
      } catch (e) {
        resyncDoc(); // (claimed, but maybe not opened: free again)
        await fail(`Cannot open ${file}`)(e);
      }
    })();
  }, []);

  useEffect(() => {
    // (from the schematic's menus) a block's schematic, the one above, a block symbol of this one
    const sheet = (e: Event) => void openSheet((e as CustomEvent<string>).detail);
    const up = () => void (useS.getState().parents.length && openSheet(useS.getState().parents.at(-1)!, true));
    const sym = () => void blockSymbol();
    const newSym = () => void newSymbol();
    window.addEventListener("nomospice:new-symbol", newSym);
    window.addEventListener("nomospice:sheet", sheet);
    window.addEventListener("nomospice:up", up);
    window.addEventListener("nomospice:block-symbol", sym);
    return () => (window.removeEventListener("nomospice:new-symbol", newSym), window.removeEventListener("nomospice:sheet", sheet), window.removeEventListener("nomospice:up", up), window.removeEventListener("nomospice:block-symbol", sym));
  }, []);

  useEffect(() => {
    // (the menu's; another window's switch reaches this one as a storage event)
    const toggle = () => setMode((m) => updateThemePreference(m === "dark" ? "light" : "dark").mode);
    const synced = (e: StorageEvent) => void (e.key === "theme" && setMode(initializeTheme().mode));
    window.addEventListener("nomospice:theme", toggle);
    window.addEventListener("storage", synced);
    return () => (window.removeEventListener("nomospice:theme", toggle), window.removeEventListener("storage", synced));
  }, []);

  useEffect(() => {
    const onFocus = () => refreshGit(); // commits made in a terminal
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);

  useEffect(() => {
    let on = true;
    // (a class's copy, Open class: the class, and the file it is saved into)
    void invoke<{ file: string | null; class: string; installed?: boolean } | null>("mo_origin", { path: s.path ?? "" }).catch(() => null).then((o) => {
      if (!on) return;
      const where = !o ? "" : !o.file ? " — the Fabelica library as built in (read only)" : `${/[\\/]msl[\\/]/.test(o.file) ? " — the MSL (read only)" : o.installed ? " — an installed library (read only)" : ` — in ${fileName(o.file)}`}`;
      // (Open instance: whose values it shows)
      const of = s.watch ? ` — ${s.watch.prefix.slice(0, -1)}, live` : "";
      getCurrentWindow().setTitle(`${s.dirty ? "● " : ""}${o ? o.class : fileName(s.path)}${of}${where} — fabelica`).catch(() => {});
    });
    return () => void (on = false);
  }, [s.path, s.dirty, s.watch]);

  // Live mode: re-simulate shortly after every edit (and again if edits landed during a run)
  useEffect(() => {
    if (!s.live || !s.stale || s.running || !s.hasItems) return;
    const t = setTimeout(simulate, 350);
    return () => clearTimeout(t);
  }, [s.live, s.hasItems, s.stale, s.running]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const st = useS.getState();
      if (typing(e) || st.dialog || st.menu) return void (swallow(e, !!st.menu) && e.preventDefault());
      const modKey = e.metaKey || e.ctrlKey;
      // plain Space/Enter on a focused button or checkbox operate that control (⌘↵ still runs)
      if (!modKey && (e.key === " " || e.key === "Enter") && e.target instanceof HTMLElement && e.target.closest("button,input,a")) return;
      // with text selected in the log/netlist panel, ⌘A selects that panel's text and Delete is the text's
      const sel = window.getSelection();
      const anchor = sel?.anchorNode;
      const panelText = sel && !sel.isCollapsed ? (anchor instanceof Element ? anchor : anchor?.parentElement)?.closest("[data-selectable]") : null;
      if (panelText && modKey && e.key.toLowerCase() === "a") return e.preventDefault(), sel!.selectAllChildren(panelText);
      if (panelText && (e.key === "Delete" || e.key === "Backspace")) return;
      const mod = e.metaKey || e.ctrlKey, k = e.key.toLowerCase();
      if (e.repeat && mod && "sonwv".includes(k)) return e.preventDefault(); // held ⌘S/⌘O/⌘N/⌘V: once
      // deferred: a dialog opened by this key must not receive the same keystroke
      const run = (f: () => unknown) => (e.preventDefault(), setTimeout(f));
      if (mod) {
        if (k === "z") return run(go(e.shiftKey ? "redo" : "undo"));
        if (k === "y") return run(go("redo"));
        if (k === "r") return run(go("rotate"));
        if (k === "e") return run(go("mirror"));
        if (k === "a") return run(go("select-all"));
        if (k === "d") return run(go("duplicate"));
        // copy, cut, paste of items, by key (WebKit sends no copy event without a text selection);
        // selected text anywhere (the log, the netlist): its own copy
        const text = !!sel?.toString();
        if ((k === "c" || k === "x") && !text) return void (copySelection(k === "x") && e.preventDefault());
        if (k === "v") return e.preventDefault(), pasteClipboard(); // (a selection does not matter: typing does, see above)
        if (k === "s") return run(go(e.shiftKey ? "save-as" : "save"));
        if (k === "o") return run(go("open"));
        if (k === "n") return run(newWindow);
        if (k === "k") return run(go("component"));
        if (k === "f" && !e.shiftKey && !e.altKey) return run(go("find"));
        if (k === ",") return run(go("libraries"));
        if (k === "w" && !MAC) return run(go("close")); // Ctrl+W closes the window (macOS: File → Close takes ⌘W)
        if (k === "l") return run(go("panel"));
        if (k === "=" || k === "+") return run(go("zoom-in")); // (+: where = needs Shift, a German keyboard)
        if (k === "-") return run(go("zoom-out"));
        if (k === "enter") return run(go("run"));
        return;
      }
      const map: Record<string, () => unknown> = {
        escape: () => (window.dispatchEvent(new Event("nomospice:cancel")), useS.setState({ sel: [] })),
        r: go("res"), c: go("cap"), l: go("ind"), d: go("diode"), v: go("voltage"), i: go("current"), g: go("ground"),
        w: go("wire"), f3: go("wire"), n: go("label"), f4: go("label"), s: go("directive"), t: go("comment"), p: go("component"), f2: go("component"),
        delete: deleteSelection, backspace: deleteSelection,
        f5: () => (useS.getState().sel.length ? deleteSelection() : useS.setState({ tool: { k: "delete" } })),
        f6: duplicate, f9: e.shiftKey ? redo : undo,
        // (F7/F8 as LTspice has them; on a Mac they are media keys unless fn is held: M too)
        // (F1 the manual, as help is elsewhere; ? the quick reference)
        f1: go("manual"), "?": go("help"), f7: moveTool, m: moveTool, f8: go("select"), " ": go("fit"),
      };
      // (a symbol holds no parts, directives or analyses)
      if (map[k]) run(map[k]);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const tool = s.tool;
  const placing = (name: string) => tool.k === "place" && tool.item.t === "sym" && tool.item.sym === name;
  const hint =
    tool.k === "wire" ? "Wire: click to start / add corner · ends on pins and wires · right-click cancels · Esc done"
    : tool.k === "place" ? "Click to place · ⌃R rotate · ⌃E mirror · Esc / right-click done"
    : tool.k === "paste" ? "Click to paste · Esc / right-click cancel"
    : tool.k === "delete" ? "Click items to delete · Esc done"
    : pz ? "Poles × and zeros ○ in the s-plane: hover for f₀ and damping · root locus in the panel on the right"
    : showWave && s.sim?.run?.plot.startsWith("noise") ? "Noise spectra: Add trace → onoise_spectrum / inoise_spectrum · totals in Results"
    : showWave && s.sim?.run?.plot.startsWith("sens") ? "Sensitivities: Add trace → a part name (e.g. r1) · right-click to edit"
    : tool.k === "move" ? `Move: drag the selection off the rest (unselected wires and labels stay) · Esc / F8: drag with wires again${probeMode(s.sim) && !isModelicaDoc(s.path) ? " · click a wire or part to plot it" : ""}`
    : showWave && isModelicaDoc(s.path) ? "Click a part or connection: its variables in the Variables panel · double/right-click to edit"
    : showWave ? "Click a wire to plot V · drag wire to wire: V(a,b) · click a part to plot I · right-click to edit"
    : "Drag to move · shift-drag box select · double/right-click to edit · ⌘↵ run";

  const startSplit = (e: React.PointerEvent) => {
    const r = mainRef.current!.getBoundingClientRect(), max = Math.min(0.8, roomFor(e.currentTarget.previousElementSibling as HTMLElement) / r.height);
    const grab = e.clientY - e.currentTarget.getBoundingClientRect().top; // (where in the handle: no jump)
    drag(e, (ev) => setSplit(Math.min(max, Math.max(0.15, (ev.clientY - grab - r.top) / r.height))));
  };

  const run = s.sim?.run;
  // (the netlist's, and the run's operating point by ngspice's fallback)
  const warnings = [...(s.warnings ?? []), ...fallback(run)];
  const errors = s.sim && !s.sim.run;

  const symbolDoc = isSymbolDoc(s.path); // (a symbol holds no parts, no ground)
  return (
    <div className="flex h-full flex-col">
      <Toolbar className="gap-1 px-2">
        <span className="mr-3 font-mono text-sm font-medium tracking-tight text-text-strong">fab<span className="text-selection">elica</span></span>
        <ToolbarButton label="New window" hotkey="⌘N" icon={<FilePlus />} onClick={() => newWindow()} />
        <ToolbarButton label="Open" hotkey="⌘O" icon={<FolderOpen />} onClick={() => openFile()} />
        <ToolbarButton label="Save" hotkey="⌘S" icon={<Save />} onClick={() => saveFile()} />
        <ToolbarSeparator />
        <ToolbarButton label="Undo" hotkey="⌘Z" icon={<Undo2 />} disabled={!s.canUndo} onClick={undo} />
        <ToolbarButton label="Redo" hotkey="⇧⌘Z" icon={<Redo2 />} disabled={!s.canRedo} onClick={redo} />
        <ToolbarSeparator />
        {moDoc && (<>
          <div role="group" aria-label="Mode" className="flex rounded-control bg-surface-hover p-0.5">
            {([["design", "Design"], ["simulate", "Simulate"], ["realtime", "Real time"]] as const).map(([k, label]) => (
              <button key={k} type="button" aria-pressed={s.moMode === k} onClick={() => setMoMode(k)}
                className={cn("h-6 rounded-control px-2.5 text-xs", s.moMode === k ? "bg-surface-panel font-medium text-text-strong shadow-float" : "text-text-secondary hover:text-text-strong")}>{label}</button>
            ))}
          </div>
          <ToolbarButton label="3D view beside the diagram: the run's MultiBody bodies as they move" icon={<Box />} pressable active={s.show3d} onClick={() => useS.setState({ show3d: !s.show3d })} />
          <ToolbarButton label="Operator picture: the plant's parts, pipes and measurement lines alone, as the MTP's picture has them (VDI/VDE/NAMUR 2658-2)" icon={<MonitorCog />} pressable active={s.picture} onClick={() => useS.setState({ picture: !s.picture })} />
          <ToolbarSeparator />
        </>)}
        {(!moDoc || drawing) && (<>
          <div role="group" aria-label="View" className="flex rounded-control bg-surface-hover p-0.5">
            {([["diagram", symbolDoc ? "Symbol" : moDoc ? "Diagram" : "Schematic"], ...(symbolDoc ? [] : [["icon", moDoc ? "Icon" : "Symbol"]]), ["text", moDoc ? "Text" : "Netlist"]] as [string, string][]).map(([k, label]) => (
              <button key={k} type="button" aria-pressed={s.view === k} onClick={() => (k === "icon" && !moDoc ? void openSymbolOf() : void setView(k as "diagram" | "text" | "icon"))}
                className={cn("h-6 rounded-control px-2.5 text-xs", s.view === k ? "bg-surface-panel font-medium text-text-strong shadow-float" : "text-text-secondary hover:text-text-strong")}>{label}</button>
            ))}
          </div>
          <ToolbarSeparator />
        </>)}
        {s.moLive ? (<>
          <ToolbarButton label="Stop" icon={<Square />} onClick={moStop} className="text-status-danger">Stop</ToolbarButton>
          <ToolbarButton label={s.moPaused ? "Continue" : "Pause"} icon={s.moPaused ? <Play /> : <Pause />} onClick={() => moPause(!s.moPaused)} />
        </>) : s.running ? (
          <ToolbarButton label="Halt" icon={<Square />} onClick={() => (isModelicaDoc(s.path) ? moHalt() : invoke("halt"))} className="text-status-danger">Halt</ToolbarButton>
        ) : (
          <ToolbarButton label="Run" hotkey="⌘↵" icon={<Play />} disabled={symbolDoc} onClick={simulate} className="text-status-success">Run</ToolbarButton>
        )}
        {/* (a diagram's run being started: what the start is doing, and how far it is) */}
        <StartProgress />
        {isModelicaDoc(s.path) ? (<>
          {/* simulation pacing: simulated seconds per second */}
          <label className="flex items-center gap-1 text-2xs text-text-secondary" title="Simulation pacing: how fast simulated time runs against the clock (also while a run goes)">
            Pacing
            <select aria-label="Simulation pacing" value={s.pace} onChange={(e) => setPace(Number(e.target.value))}
              className="h-6 rounded-control border border-border-control bg-surface-panel px-1 font-mono text-2xs text-text">
              <option value={0}>off</option>
              {[...new Set([0.1, 0.5, 1, 2, 5, 10, 60, 600, s.pace])].filter((p) => p > 0).sort((a, b) => a - b).map((p) => <option key={p} value={p}>{p} ×</option>)}
            </select>
          </label>
          {s.moMode === "realtime" && (<>
          <ToolbarButton label="Couplings of a run, each on or off, side by side: fabelica's OPC UA server, its OPC UA client of a PLC, PROFINET (stations of a pn-device-sim)" icon={<Network />} pressable active={s.coupling.server || s.coupling.client || s.coupling.profinet} disabled={s.moLive}
            onClick={() => useS.setState({ dialog: { k: "coupling" } })}>{[s.coupling.server && `Server :${s.coupling.port}`, s.coupling.client && "Client", s.coupling.profinet && "PROFINET", s.coupling.mqtt && "MQTT"].filter(Boolean).join(" · ") || undefined}</ToolbarButton>
          <ToolbarButton label="Snapshot: keep the run's state now, to start a run from it" icon={<Camera />} disabled={!s.moOn} onClick={() => void moSnapshot()} />
          </>)}
          {/* (Simulate and Real time: the plot in a window of its own, the diagram where it was) */}
          {s.moMode !== "design" && (
          <ToolbarButton label="The plot in a window of its own (the diagram gets the room)" icon={<PictureInPicture2 />} pressable active={plotOut}
            onClick={() => void invoke("plot_window", { title: `${s.path ? fileName(s.path) : "fabelica"} — plot` })} />
          )}
          {/* (a snapshot starts a run of either mode: chosen where it applies) */}
          {s.moMode !== "design" && !!s.snapshots.length && (
            <select aria-label="Start a run from" title="What the next run starts from" value={s.from ?? -1} disabled={s.moLive} onChange={(e) => useS.setState({ from: Number(e.target.value) < 0 ? null : Number(e.target.value) })}
              className="h-6 max-w-40 rounded-control border border-border-control bg-surface-panel px-1 text-2xs text-text">
              <option value={-1}>from the start</option>
              {s.snapshots.map((n, k) => <option key={k} value={k}>{n.name}</option>)}
            </select>
          )}
          <MoClock />
        </>) : (<>
          <ToolbarButton label="Edit simulation command" disabled={symbolDoc} icon={<SlidersHorizontal />} onClick={() => useS.setState({ dialog: { k: "sim" } })} />
          <ToolbarButton label="Live: re-run on every edit" icon={<Zap />} pressable active={s.live} onClick={() => useS.setState({ live: !s.live })} />
        </>)}
        {(!moDoc || drawing) && (<>
        <ToolbarSeparator />
        <ToolbarButton label="Select (drag: wires follow)" hotkey="Esc / F8" icon={<MousePointer2 />} pressable active={tool.k === "select"} onClick={() => useS.setState({ tool: { k: "select" } })} />
        <ToolbarButton label="Move (wires stay)" hotkey="M / F7" icon={<Move />} pressable active={tool.k === "move"} onClick={moveTool} />
        <ToolbarButton label={moDoc && s.view === "icon" ? "Line" : moDoc ? "Connection: from a connector over corners to a connector" : "Wire"} hotkey="W / F3" icon={<Spline />} pressable active={tool.k === "wire"} onClick={() => useS.setState({ tool: { k: "wire" } })} />
        {/* (an icon: its graphics drawn, their points dragged, their colors in the Properties) */}
        {moDoc && s.view === "icon" && ([["RECTANGLE", "Rectangle: drag from corner to corner", <Square key="r" />], ["CIRCLE", "Ellipse: drag from corner to corner", <Circle key="c" />], ["POLYGON", "Polygon: click its points, double-click when done", <Pentagon key="p" />], ["TEXT", "Text: drag its box", <Type key="t" />]] as const).map(([kind, label, icon]) => (
          <ToolbarButton key={kind} label={label} icon={icon} pressable active={tool.k === "shape" && tool.kind === kind} onClick={() => useS.setState({ tool: { k: "shape", kind }, sel: [] })} />
        ))}
        {!moDoc && (<>
        <ToolbarButton label="Ground" disabled={symbolDoc} hotkey="G" icon={G.gnd} pressable active={tool.k === "place" && tool.item.t === "flag" && tool.item.name === "0"} onClick={() => placeFlag("0")} />
        <ToolbarButton label="Net label" hotkey="N / F4" icon={<Tag />} onClick={() => newItem({ t: "flag", x: 0, y: 0, name: "" })} />
        <ToolbarButton label="Resistor" disabled={symbolDoc} hotkey="R" icon={G.res} pressable active={placing("res")} onClick={() => placeSymbol("res")} />
        <ToolbarButton label="Capacitor" disabled={symbolDoc} hotkey="C" icon={G.cap} pressable active={placing("cap")} onClick={() => placeSymbol("cap")} />
        <ToolbarButton label="Inductor" disabled={symbolDoc} hotkey="L" icon={G.ind} pressable active={placing("ind")} onClick={() => placeSymbol("ind")} />
        <ToolbarButton label="Diode" disabled={symbolDoc} hotkey="D" icon={G.diode} pressable active={placing("diode")} onClick={() => placeSymbol("diode")} />
        <ToolbarButton label="Voltage source" disabled={symbolDoc} hotkey="V" icon={G.volt} pressable active={placing("voltage")} onClick={() => placeSymbol("voltage")} />
        </>)}
        <ToolbarButton label="Component" disabled={symbolDoc} hotkey="P / F2 / ⌘K" icon={<Component />} onClick={() => useS.setState({ dialog: { k: "parts" } })} />
        {!moDoc && (<>
        <ToolbarSeparator />
        <ToolbarButton label="Comment" hotkey="T" icon={<Type />} onClick={() => newItem({ t: "text", x: 0, y: 0, text: "", directive: false })} />
        <ToolbarButton label="SPICE directive" hotkey="S" disabled={symbolDoc} icon={<Code />} onClick={() => newItem({ t: "text", x: 0, y: 0, text: "", directive: true })} />
        </>)}
        <ToolbarSeparator />
        <ToolbarButton label="Rotate" hotkey="⌃R" icon={<RotateCw />} disabled={symbolDoc} onClick={() => transform(rotate)} />
        <ToolbarButton label="Mirror" hotkey="⌃E" icon={<FlipHorizontal2 />} disabled={symbolDoc} onClick={() => transform(mirror)} />
        <ToolbarButton label="Duplicate" hotkey="⌘D / F6" icon={<Copy />} disabled={s.selCount !== 1} onClick={duplicate} />
        <ToolbarButton label="Delete" hotkey="Del / F5" icon={<Scissors />} pressable active={tool.k === "delete"} onClick={() => (s.selCount ? deleteSelection() : useS.setState({ tool: { k: "delete" } }))} />
        </>)}
        <ToolbarSpacer />
        <ToolbarButton label="Log & netlist" hotkey="⌘L" icon={<ScrollText />} pressable active={!!s.panel} onClick={togglePanel} />
        <ToolbarButton label="Toggle theme" icon={mode === "dark" ? <Sun /> : <Moon />} onClick={() => setMode(updateThemePreference(mode === "dark" ? "light" : "dark").mode)} />
        <ToolbarButton label="Manual: tutorials, how-to guides, the library's reference" hotkey="F1" icon={<BookOpen />} onClick={go("manual")} />
        <ToolbarButton label="Quick reference" hotkey="?" icon={<CircleHelp />} onClick={() => useS.setState({ dialog: { k: "help" } })} />
        <ToolbarButton label="About & licenses" icon={<Info />} onClick={() => useS.setState({ dialog: { k: "about" } })} />
      </Toolbar>

      <AnalysisTabs />{/* outside mainRef: the splitter measures from the waveform pane's top */}
      <div ref={mainRef} className="flex min-h-0 flex-1 flex-col">
        {showWave && !simOnly && !(plotOut && s.moMode !== "design") && (
          <>
            <div style={{ height: `${(moDoc && s.moMode === "realtime" ? Math.min(split, 0.18) : split) * 100}%` }} className="min-h-0">{/* (real time: a trend above the diagram, which is what is watched and steered) */}{pz ? <PoleZero run={s.sim!.run!} /> : <Waveform key={`${mode}:${plotKind(s.sim)}`} />}</div>
            <div onPointerDown={startSplit} className="h-[5px] shrink-0 cursor-row-resize touch-none select-none border-y border-border bg-surface-panel-head hover:bg-selection/40" />
          </>
        )}
        {/* the schematic keeps a share: when the panes need more (a smaller window, the plot opening
            next to a tall panel) they give way (flex-shrink), the bottom panel first */}
        <div data-fill style={{ minHeight: `${FILL_MIN * 100}%` }} className="relative flex flex-1">
          {/* (Design: library and components; Simulate: components and their variables; Real time: the diagram whole) */}
          {/* (the 3D view alone: the diagram kept, out of sight) */}
          {moDoc && s.view === "diagram" && s.moMode !== "realtime" && !alone3d && <MoBrowser />}
          {/* (out of sight with its size kept: not refitted when it is back, its pan and zoom as they were) */}
          <div className={cn("relative min-w-0 flex-1", alone3d && "pointer-events-none invisible absolute inset-0")}>
          {/* (Simulate: the plot where the diagram was; the variables to plot are ticked in the tree) */}
          {simOnly ? (showWave ? <Waveform key={`${mode}:${plotKind(s.sim)}`} /> : (
            <div className="flex h-full items-center justify-center text-xs text-text-tertiary">Run the model ({keys("⌘↵")}): its variables then in the tree, ticked to plot.</div>
          )) : s.view === "text" ? <TextView /> : <Schematic />}
          {moDoc && s.moMode === "realtime" && s.view === "diagram" && !alone3d && <Faceplates />}
          {!s.hasItems && s.view === "diagram" && (tool.k === "select" || tool.k === "move") && (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
              <div className="pointer-events-auto max-h-full w-[520px] overflow-auto rounded-float border border-border bg-surface-panel p-4 shadow-float">
                <div className="text-sm font-medium text-text-strong">Start a schematic</div>
                <p className="mt-1 text-xs text-text-secondary">
                  Place parts with <kbd>R</kbd> <kbd>C</kbd> <kbd>L</kbd> <kbd>D</kbd> <kbd>V</kbd> <kbd>G</kbd>, draw wires with <kbd>W</kbd>, add <kbd>S</kbd> a directive like <code>.tran 1m</code>, then run with {keys("⌘↵")}. Or start a diagram, or open an example:
                </p>
                <div className="mt-3 grid grid-cols-2 gap-1.5">
                  <button onClick={() => newDiagram()} className="rounded-control border border-dashed border-border-control px-2 py-1.5 text-left text-xs text-text-secondary hover:bg-surface-hover">New Modelica diagram</button>
                  <button onClick={() => openFile()} className="rounded-control border border-dashed border-border-control px-2 py-1.5 text-left text-xs text-text-secondary hover:bg-surface-hover">Open .asc…</button>
                  {/* (the manual, offline: where to begin, and all of it) */}
                  <button onClick={() => void invoke("open_manual", { page: "tutorial/index.html" }).catch((e) => message(String(e), { kind: "error" }))} className="rounded-control border border-border-control px-2 py-1.5 text-left text-xs text-text hover:bg-surface-hover"><BookOpen className="mr-1 inline size-3.5 align-[-2px]" />First steps: the tutorials</button>
                  <button onClick={go("manual")} className="rounded-control border border-border-control px-2 py-1.5 text-left text-xs text-text hover:bg-surface-hover"><BookOpen className="mr-1 inline size-3.5 align-[-2px]" />The manual (F1)</button>
                </div>
                <ExampleTree builtIn={examples} openBuiltIn={(name) => void openNamedExample(name)} openClass={(name) => void openLibExample(name)} openPath={(path) => void openFile(path)} />

              </div>
            </div>
          )}
          </div>
          {/* (the 3D view alone in Real time: the faceplates over it, as over the diagram) */}
          {/* (the 3D view in a window of its own: its place here says so, and brings it forward) */}
          {moDoc && s.show3d && !view3dOut && <div className="relative min-w-0 flex-1 border-l border-border"><View3D />{alone3d && s.moMode === "realtime" && <Faceplates />}</div>}
          {moDoc && s.show3d && view3dOut && (
            <div className="flex w-[180px] shrink-0 items-center justify-center border-l border-border px-3 text-center text-2xs text-text-tertiary">
              <p>The 3D view is in a window of its own. <button type="button" className="underline underline-offset-2 hover:text-text-strong" onClick={view3dWindow}>Bring it forward</button> (closed, it comes back here).</p>
            </div>
          )}
          {moDoc && s.view === "diagram" && s.moMode !== "realtime" && (!alone3d || partSel) && <MoInspector />}
          {moDoc && s.view === "icon" && !alone3d && <IconInspector />}
        </div>
        {/* (a Modelica run over or paused: played back, the diagram, the plot and 3D at one time) */}
        {moDoc && s.moMode !== "design" && <Playback />}
        {s.panel && <BottomPanel />}
      </div>

      <StatusBar>
        {s.parents.length > 0 && (
          <StatusSegment onClick={() => window.dispatchEvent(new Event("nomospice:up"))} title={`Back to ${s.parents.at(-1)}, which this schematic is a block of`}>
            ↑ {fileName(s.parents.at(-1)!)}
          </StatusSegment>
        )}
        <StatusSegment flex sans>{keys(hint)}</StatusSegment>
        {s.git && (
          <StatusSegment onClick={() => useS.setState({ panel: "history" })} title="Version history (git)">
            {s.git.repo ? <>⎇ {s.git.branch}{s.git.file !== "clean" && <span className={s.git.file === "modified" ? "text-status-warning" : "text-text-tertiary"}> · {s.git.file}</span>}</> : "no git"}
          </StatusSegment>
        )}
        <CursorStatus />
        <ProblemCount className="h-full border-r border-border" />
        <UpdateStatus />
        {warnings.length > 0 && (
          <StatusSegment className="text-status-warning" onClick={() => useS.setState({ panel: "netlist" })} title={warnings.join("\n")}>
            {warnings.length} warning{warnings.length > 1 ? "s" : ""}
          </StatusSegment>
        )}
        {/* (what runs, with its ring: the run while it starts, a training, a fit) */}
        <Activity />
        {!s.running && (
          <StatusSegment className={cn((errors || run?.aborted) && "text-status-danger")} onClick={() => useS.setState({ panel: "log" })}>
            {errors ? "simulation failed" : run ? `${run.plot}${run.aborted ? " (aborted, partial)" : ""}${s.stale ? " (stale)" : ""}` : symbolDoc ? "symbol" : moDoc ? "rumoca ready" : "ngspice ready"}
          </StatusSegment>
        )}
      </StatusBar>
      <Boundary onReset={() => useS.setState({ dialog: null })}>
        <Dialogs />
      </Boundary>
      {drop && (
        <div className="pointer-events-none fixed inset-0 z-40 flex items-center justify-center bg-scrim">
          <div className="rounded-float border-2 border-dashed border-selection bg-surface-panel px-6 py-4 text-sm font-medium text-text-strong shadow-float">{drop}</div>
        </div>
      )}
      <ContextMenu />
    </div>
  );
}

/** One tab per analysis in the schematic (commented alternatives too); each keeps its own results,
 *  traces, zoom and cursors. "+" adds an analysis; double-click edits the tab's. */
function AnalysisTabs() {
  const items = useS((s) => s.items), tab = useS((s) => s.tab), running = useS((s) => s.running);
  const opts = analysesOf(items); // (cached per items array)
  if (!opts.length) return null;
  const cur = currentTab({ tab, items }, opts);
  const name = (k: string) => ANALYSES.find(([a]) => a === k)?.[1] ?? k;
  const more = ANALYSES.filter(([k]) => !opts.some((o) => o.kind === k));
  return (
    <div role="tablist" className="flex shrink-0 items-end gap-0.5 border-b border-border bg-surface-panel-head px-2 pt-1 text-xs">
      {opts.map((o) => (
        <div key={o.kind} className={cn("group -mb-px flex items-center rounded-t-control border", o.kind === cur ? "border-border border-b-surface-panel bg-surface-panel font-medium text-text-strong" : "border-transparent text-text-secondary hover:text-text-strong")}>
          <button
            type="button" role="tab" aria-selected={o.kind === cur} disabled={running && o.kind !== cur}
            title={`${o.line}${o.active ? "" : "\nAlternative analysis (a comment in the schematic)"}\nDouble-click to edit`}
            onClick={() => selectTab(o.kind)} onDoubleClick={() => useS.setState({ dialog: { k: "sim" } })}
            className={cn("py-1 pl-3 disabled:opacity-50", opts.length > 1 ? "pr-1" : "pr-3")}
          >
            {name(o.kind)}
          </button>
          {opts.length > 1 && (
            // (the analysis leaves the schematic; ⌘Z brings it back)
            <button type="button" disabled={running} aria-label={`Close ${name(o.kind)}`} title={`Remove this analysis from the schematic (${keys("⌘Z")} brings it back)`}
              onClick={() => closeTab(o.kind)}
              className={cn("mr-1 flex h-4 w-4 items-center justify-center rounded-control text-text-tertiary hover:bg-surface-hover hover:text-text-strong disabled:opacity-50", o.kind !== cur && "opacity-0 focus-visible:opacity-100 group-hover:opacity-100")}>
              <X className="h-3 w-3" />
            </button>
          )}
        </div>
      ))}
      {!!more.length && (
        <button type="button" disabled={running} title="Add an analysis (it gets its own result tab)" aria-label="Add an analysis" className="disabled:opacity-50 mb-0.5 rounded-control px-1.5 py-0.5 text-text-secondary hover:bg-surface-hover hover:text-text-strong"
          onClick={(e) => openMenu(e.clientX, e.clientY, more.map(([k, label]) => ({ label, run: () => useS.setState({ dialog: { k: "sim", add: k } }) })))}>
          <Plus className="h-3.5 w-3.5" />
        </button>
      )}
    </div>
  );
}

/** "Update x.y.z" when a newer release is out; click to install (or the download progress). */
function UpdateStatus() {
  const { update, busy } = useUpdate();
  if (!update) return null;
  return (
    <StatusSegment className="text-status-info" onClick={() => void installUpdate()} title={`fabelica ${update.version} is available: click to install and restart`}>
      {busy || `Update ${update.version}`}
    </StatusSegment>
  );
}

function CursorStatus() {
  const { x, y, net, probe, zoom } = useStatus();
  return (
    <>
      {probe && <StatusSegment className="text-text-strong">click: plot {probe}</StatusSegment>}
      {net && <StatusSegment className="text-text-strong">net {net}</StatusSegment>}
      <StatusSegment>{x}, {y}</StatusSegment>
      <StatusSegment>{Math.round(zoom * 100)}%</StatusSegment>
    </>
  );
}

const moveTool = () => useS.setState({ tool: { k: "move" } });

/** ⌘L: the bottom panel closed, or open again on the tab last shown (a run's results only while
 *  there are any). */
let lastPanel: Exclude<ReturnType<typeof useS.getState>["panel"], null> = "netlist";
useS.subscribe((s) => void (s.panel && (lastPanel = s.panel)));
const togglePanel = () => {
  const s = useS.getState();
  useS.setState({ panel: s.panel ? null : lastPanel === "op" && !s.sim?.run?.op.length ? "log" : lastPanel });
};

/** A drag on a splitter handle (left button): `move` gets the pointer (captured by the handle, so
 *  none once it is unmounted) until the button is up or the gesture cancelled; then `done`. */
function drag(e: React.PointerEvent, move: (ev: PointerEvent) => void, done?: () => void) {
  if (e.button !== 0) return;
  const el = e.currentTarget as HTMLElement, id = e.pointerId;
  el.setPointerCapture(id);
  // (not a second finger's; no button held: the release went elsewhere, e.g. another window)
  const mine = (ev: PointerEvent) => ev.pointerId === id && (ev.buttons ? move(ev) : end(ev));
  const end = (ev: PointerEvent) => {
    if (ev.pointerId !== id) return;
    if (el.hasPointerCapture(id)) el.releasePointerCapture(id); // (released elsewhere: not by itself)
    el.removeEventListener("pointermove", mine);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", end);
    done?.();
  };
  el.addEventListener("pointermove", mine);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", end);
}

/** The schematic's minimum share of the area below the toolbar; the bottom panel's minimum height
 *  and default share. */
const FILL_MIN = 0.25, PANEL_MIN = 80, PANEL_SHARE = 0.32;

/** How tall pane `el` may get by dragging (so its edge stays under the pointer): its height plus the
 *  room the schematic ([data-fill]) has above its share and, for the plot, the room the bottom panel
 *  ([data-panel], which shrinks first) has above its minimum. */
const roomFor = (el: HTMLElement) => {
  const box = el.parentElement!, fill = box.querySelector<HTMLElement>(":scope > [data-fill]")!, panel = box.querySelector<HTMLElement>(":scope > [data-panel]");
  return el.offsetHeight + Math.max(0, fill.offsetHeight - FILL_MIN * box.clientHeight) + (panel && panel !== el ? Math.max(0, panel.offsetHeight - PANEL_MIN) : 0);
};

/** ngspice's .tf results (Transfer_function, output_impedance_at_V(out), v1#Input_impedance) named
 *  for what they are, with units from the statement `.tf <output> <input source>`. */
function tfName(n: string, line: string): [string, string] | null {
  const [out = "the output", src = "the input"] = tokens(line).slice(1);
  const fromI = /^i/i.test(src), toI = /^i\(/i.test(out);
  if (/^transfer_function$/i.test(n)) return [`Gain ${out}/${src}`, fromI === toI ? "" : toI ? "S" : "Ω"];
  if (/^output_impedance/i.test(n)) return [`Output resistance at ${out}`, "Ω"];
  if (/#input_impedance$/i.test(n)) return [`Input resistance at ${src}`, "Ω"];
  return null;
}

/** A schematic's symbol (its block symbol, name.asy beside it): opened to edit, made first if
 *  there is none. A symbol's schematic the other way round is File → Open. */
async function openSymbolOf() {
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

/** The document as text: a Modelica diagram's source, edited here (taken into the diagram when
 *  the view is left, the file saved or a run started); a schematic's netlist, to read. */
function TextView() {
  const { nets, mo } = useS(useShallow((s) => ({ nets: s.nets, mo: isModelicaDoc(s.path) })));
  return mo ? <MoEditor /> : <NetlistView text={nets?.text || "* The netlist: nothing to netlist yet."} />;
}

/** Simulated time as h:mm:ss.s */

/** A Modelica diagram's coupling signals: their values as the run reports them; an input is set
 *  here while it runs (the run takes it with its next step). */
/** A value typed into the Signals panel, set: only once typed (a focus that changed nothing sets no
 *  old value over the PLC's), and a number. */
function setTyped(name: string, el: HTMLInputElement) {
  const text = el.value.trim().replace(",", ".");
  if (el.dataset.typed !== "1" || !text || !Number.isFinite(Number(text))) return;
  delete el.dataset.typed;
  moSet(name, Number(text));
}

/** A log line, a traceback's `File "regler.py", line 12` in it a link: the file (beside the
 *  diagram, or where its path says) at that line in the editor (VS Code). */
function SourceLink({ line }: { line: string }) {
  const path = useS((s) => s.path);
  const m = /File "([^"<>]+)", line (\d+)/.exec(line);
  if (!m) return <>{line}</>;
  const file = /^([a-zA-Z]:)?[\\/]/.test(m[1]) ? m[1] : `${dirOf(path) ?? ""}/${m[1]}`;
  const open = () => void invoke("open_source", { path: file, line: Number(m[2]) }).catch((e) => void message(String(e), { title: "fabelica" }));
  return (
    <>
      {line.slice(0, m.index)}
      <button type="button" title="Open in the editor (VS Code)" onClick={open} className="underline underline-offset-2 hover:text-text-strong">{m[0]}</button>
      {line.slice(m.index + m[0].length)}
    </>
  );
}

/** The run's simulated time (and its overruns): its own, re-drawn with every tick. */
function MoClock() {
  const [t, overruns] = useS(useShallow((s) => [s.mo?.t, s.mo?.overruns ?? 0]));
  return t == null ? null : <span className="px-1 font-mono text-2xs text-text-secondary" title={overruns ? `${overruns} steps took longer than their paced time` : "Simulated time"}>{clock(t)}{overruns ? " !" : ""}</span>;
}

/** A signal's value: in its own unit where it has one (%, kW, m: 0.53704 m, not 537.04m),
 *  five digits, its decimals fixed by its decade (no jumping); else with SI prefixes. */
function inUnit(x: number, unit?: string) {
  if (!unit) return siFixed(x, "", 5);
  const d = Math.max(0, Math.min(6, 4 - Math.floor(Math.log10(Math.abs(x) || 1))));
  return `${x.toFixed(d)} ${unit === "degC" ? "°C" : unit}`;
}

function Signals() {
  const { sim, mo, forced } = useS(useShallow((s) => ({ sim: s.sim, mo: s.mo, forced: s.forced })));
  const live = !!mo && !mo.done && mo.id === sim?.run?.id;
  const coupling = useS((s) => s.coupling);
  // (a playback's cursor: the values then, as the diagram shows them; Set and By hand act on the run as it is)
  const cursor = useS((s) => s.at != null), run = mo?.id === sim?.run?.id ? mo?.id ?? null : null, key = sim?.signals?.map((g) => g.name).join("\n") ?? "";
  const names = useMemo(() => (key ? key.split("\n") : []), [key]);
  // (asked only while there is a cursor; its answer says which time it is of)
  const atPick = usePick(cursor ? run : null, names, false), atValues = cursor && atPick.at != null ? names.map((n) => atPick.v[n] ?? null) : null;
  // (a PEA's MTP attributes, their nodes `Filling.CommandExt`: a group of each block, folded at first, below
  // the plant's own signals)
  const [unfolded, setUnfolded] = useState<Set<string>>(new Set());
  const doc = useS((s) => s.doc);
  useEffect(() => setUnfolded(new Set()), [doc]); // (another document: its groups folded again)
  if (!sim?.signals?.length) return <div className="text-text-tertiary">No coupling signals: run a Modelica diagram that has input or output connectors.</div>;
  return (
    <table className="border-separate border-spacing-x-4">
      <thead><tr className="text-left text-text-tertiary"><th className="font-normal">Signal</th><th className="font-normal">Direction</th><th className="font-normal">Type</th><th className="font-normal">Coupled to</th><th className="w-28 text-right font-normal" title={atValues == null ? undefined : "At the playback's time (the plot's cursor A)"}>{atValues == null ? "Value" : `Value at ${runTime(atPick.at!, mo?.t ?? atPick.at!)}`}</th><th className="font-normal">Set</th><th className="font-normal" title="Forced by hand while the run goes (manual mode): the model's or the PLC's value does not count">By hand</th></tr></thead>
      <tbody>
        {(() => {
          const groups = new Map<string, number[]>(), own: number[] = [];
          sim.signals.forEach((g, k) => (g.node ? groups.set(g.node.split(".")[0], [...(groups.get(g.node.split(".")[0]) ?? []), k]) : own.push(k)));
          const toggle = (b: string) => setUnfolded((u) => { const n = new Set(u); if (!n.delete(b)) n.add(b); return n; });
          return [...own.map((k) => row(k)), ...[...groups].flatMap(([b, ks]) => [
            <tr key={`mtp ${b}`} className="text-text-secondary">
              <td colSpan={7} className="pt-1">
                <button type="button" aria-expanded={unfolded.has(b)} onClick={() => toggle(b)} title="The block's MTP attributes, the nodes a POL reads and writes">{unfolded.has(b) ? "▾" : "▸"} {b} <span className="text-text-tertiary">· MTP, {ks.length} attributes</span></button>
              </td>
            </tr>,
            ...(unfolded.has(b) ? ks.map((k) => row(k, sim.signals![k].node!.split(".")[1])) : []),
          ])];
        })()}
      </tbody>
    </table>
  );
  function row(k: number, attribute?: string) {
    const sg = sim!, g = sg.signals![k];
    // (`now`: the run's present, which Set and By hand act on; `v`: the one shown, the cursor's while there is one)
    const now = mo?.id === sg.run?.id ? mo?.values[k] : undefined, v = atValues ? atValues[k] ?? undefined : now, f = forced[g.name];
    const cell = (x: number | undefined) => (x == null ? "–" : g.boolean ? (x ? "1" : "0") : g.integer ? String(Math.round(x)) : inUnit(x, sg.units?.[g.name]));
    return (
      <tr key={g.name}>
        <td className="text-text-strong" title={attribute ? g.name : undefined}>{attribute ? <span className="pl-4">{attribute}</span> : g.name}</td>
        <td className="text-text-secondary">{g.input ? "in" : "out"}</td>
        <td className="text-text-secondary">{signalKind(g)}</td>
        <td className="text-text-tertiary">{couplingTargets(coupling, g).join(" · ") || "–"}</td>
        {/* (its digits kept, in a column of its own width: the table does not jump as a value changes) */}
        <td className={cn("w-28 text-right tabular-nums", f != null ? "text-status-warning" : "text-text-strong")} title={f != null ? (atValues ? `by hand now: ${cell(f)}` : "by hand") : undefined}>{cell(atValues ? v : f ?? v)}</td>
        <td>
          {g.input && live && (g.boolean
            ? <input type="checkbox" aria-label={`${g.name} on`} checked={!!now} onChange={(e) => moSet(g.name, e.target.checked ? 1 : 0)} />
            : <input aria-label={`Set ${g.name}`} defaultValue={now ?? 0} key={`${sg.run?.id}${now == null}`} onInput={(e) => (e.currentTarget.dataset.typed = "1")} onKeyDown={(e) => { if (e.key === "Enter") setTyped(g.name, e.currentTarget); e.stopPropagation(); }}
                onBlur={(e) => setTyped(g.name, e.currentTarget)} className="h-5 w-24 rounded-control border border-border-control bg-surface-panel px-1 text-right" />)}
        </td>
        <td>{live && <Manual conn={g.name} boolean={g.boolean} />}</td>
      </tr>
    );
  }
}

/** A Modelica run's variables, to plot by a tick: those of the part or
 *  connection selected in the diagram, or all; narrowed by a filter. */
function Variables() {
  // (the selection's names as one string: the same while it is the same)
  const { vectors, traces, sel } = useS(useShallow((s) => {
    const it = s.sel.length === 1 ? s.items[s.sel[0]] : undefined;
    return { vectors: s.sim?.run?.vectors, traces: s.traces, sel: it?.t === "sym" ? it.attrs.InstName ?? "" : it?.t === "conn" ? `${it.a} ${it.b}` : "" };
  }));
  const own = useMemo(() => (sel ? sel.split(" ") : null), [sel]);
  const [q, setQ] = useState("");
  const plotted = useMemo(() => new Set(traces.map((t) => t.expr)), [traces]);
  const shown = useMemo(() => {
    const t = q.trim().toLowerCase();
    // (a part's: its name and what is below it; a connection's: both its connectors')
    const mine = (n: string) => !own || own.some((o) => n === o || n.startsWith(`${o}.`));
    return (vectors ?? []).filter((n) => mine(n) && (!t || n.toLowerCase().includes(t)));
  }, [vectors, own, q]);
  if (!vectors) return <div className="text-text-tertiary">No results yet: run the diagram.</div>;
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-2">
        <input aria-label="Filter variables" placeholder="Filter …" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.stopPropagation()} spellCheck={false}
          className="h-5 w-56 rounded-control border border-border-control bg-surface-panel px-1" />
        <span className="text-text-tertiary">{own ? `${own.join(", ")}: ` : ""}{shown.length} of {vectors.length} variables{own ? " · click the empty canvas for all" : " · select a part or a connection for its own"}</span>
      </div>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-x-4">
        {shown.slice(0, 400).map((n) => (
          <label key={n} className="flex items-center gap-1.5 truncate">
            <input type="checkbox" checked={plotted.has(n)} onChange={(e) => (e.target.checked ? void addTrace(n, n, useS.getState().sim?.units?.[n] ?? "") : removeTrace(n))} />
            <span className={plotted.has(n) ? "text-text-strong" : "text-text-secondary"}>{n}</span>
          </label>
        ))}
      </div>
      {shown.length > 400 && <div className="text-text-tertiary">… {shown.length - 400} more: narrow the filter</div>}
    </div>
  );
}

function BottomPanel() {
  const { panel, sim, nets, linearOut } = useS(useShallow((s) => ({ panel: s.panel, sim: s.sim, nets: s.nets, linearOut: s.linearOut })));
  // (Real time: the diagram is what is watched and steered; the panel lower)
  const realtime = useS((s) => s.moMode === "realtime" && isModelicaDoc(s.path));
  const [simulated, setSimulated] = useState(false);
  const isOpPlot = !!sim?.run?.plot.startsWith("op");
  const phasors = !!sim?.run?.plot.startsWith("ac"); // a table from .ac means one frequency: phasors
  // (the model subcircuits of the run, an op-amp's XU1, and the run's own nets, which stay rows even
  // when a label reads like one's insides, X1.OUT)
  const [models, ownNets] = useMemo(() => {
    const nl = sim?.netlist;
    return [new Set((nl?.insts ?? []).filter((_, i) => modelSub(nl, i)).map((x) => x.toLowerCase())), new Set((nl?.nets ?? []).flat().map((n) => n.toLowerCase()))];
  }, [sim]);
  // .tf: its statement (output, input source) names the results (only that line: no re-render per edit)
  // (the line that ran, from the deck: an edit since does not relabel these numbers)
  const tf = useMemo(() => (sim?.run?.plot.startsWith("tf") ? /^[ \t]*(\.tf[ \t].*)$/im.exec(sim.simulated)?.[1].trim() ?? ".tf" : null), [sim]);
  const problems = useProblems().length;
  // (the tabs whose work runs: a ring on their label)
  const working = useActivity((a) => a.tasks), busyTabs = Object.values(working).map((t) => t.panel);
  const tabs: [typeof panel, string][] = [["log", "Log"], ...(isModelicaDoc(useS.getState().path) ? [["problems", problems ? `Problems ${problems}` : "Problems"] as [typeof panel, string]] : []), ...(sim?.signals?.length ? [["signals", "Signals"] as [typeof panel, string]] : []), ...(sim?.run && isModelicaDoc(useS.getState().path) ? [["variables", "Variables"] as [typeof panel, string]] : []), ...(isModelicaDoc(useS.getState().path) ? [["linear", "Linear analysis"] as [typeof panel, string], ["ident", "Identification"] as [typeof panel, string], ["learn", "Learn"] as [typeof panel, string], ["apc", "APC"] as [typeof panel, string], ["tests", "Tests"] as [typeof panel, string], ["requirements", "Requirements"] as [typeof panel, string]] : []), ["netlist", "Netlist"], ...(sim?.run?.op.length ? [["op", isOpPlot ? "Operating point" : phasors ? "Phasors" : "Results"] as [typeof panel, string]] : []), ["history", "History"]];
  // its share of the area (it scales with the window, like the plot's split): dragged at the top
  // edge, kept across sessions
  const [share, setShare] = useState(() => {
    const v = Number(localStorage.getItem("nomospice.panelShare"));
    return v > 0 && v < 1 ? v : PANEL_SHARE; // (more than fits: the panel gives way)
  });
  const ref = useRef<HTMLDivElement>(null);
  const resize = (e: React.PointerEvent) => {
    const el = ref.current!, room = el.parentElement!.clientHeight, bottom = el.getBoundingClientRect().bottom, max = roomFor(el);
    const grab = e.clientY - (bottom - el.offsetHeight); // (where in the handle: no jump)
    let f = 0;
    drag(e, (ev) => setShare((f = Math.max(PANEL_MIN, Math.min(max, bottom - ev.clientY + grab)) / room)),
      () => f && localStorage.setItem("nomospice.panelShare", String(f)));
  };
  return (
    <div ref={ref} data-panel style={{ height: `${(realtime && panel !== "linear" && panel !== "ident" && panel !== "learn" && panel !== "apc" && panel !== "tests" && panel !== "requirements" ? Math.min(share, 0.2) : share) * 100}%`, minHeight: PANEL_MIN }} className="flex shrink-[1000] flex-col border-t border-border bg-surface-panel">
      <div onPointerDown={resize} onDoubleClick={() => (setShare(PANEL_SHARE), localStorage.removeItem("nomospice.panelShare"))} title="Drag to resize · double-click: default height"
        className="relative z-10 -mt-[3px] h-[5px] shrink-0 cursor-row-resize touch-none select-none hover:bg-selection/40" />
      <div className="flex h-[26px] shrink-0 items-center border-b border-border bg-surface-panel-head px-1">
        {tabs.map(([k, label]) => (
          <button key={k} onClick={() => useS.setState({ panel: k })}
            className={cn("flex h-full items-center gap-1.5 border-b-2 px-3 text-xs", panel === k ? "border-selection text-text-strong" : "border-transparent text-text-secondary hover:text-text-strong")}>
            {label}
            {busyTabs.includes(k!) && <Spinner className="text-status-info" />}
          </button>
        ))}
        <button type="button" aria-label="Close the panel" title={`Close (${keys("⌘L")} opens it again)`} onClick={togglePanel}
          className="ml-auto flex h-5 w-5 items-center justify-center rounded-control text-text-tertiary hover:bg-surface-hover hover:text-text-strong">
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
      <div data-selectable className="min-h-0 flex-1 overflow-auto p-2 font-mono text-xs leading-[18px] select-text">
        {panel === "log" && <CheckLog />}
        {panel === "log" && (sim?.log.length
          ? sim.log.map((l, i) => <div key={i} className={cn("whitespace-pre-wrap", /^warning\[[A-Z]+\d+\]/.test(l) ? "text-status-warning" : /error|fatal|singular/i.test(l) ? "text-status-danger" : /warning/i.test(l) ? "text-status-warning" : "text-text-secondary")}><SourceLink line={l} /></div>)
          : <div className="text-text-tertiary">No simulation output yet.</div>)}
        {panel === "problems" && <ProblemsPanel />}
        {panel === "history" && <History />}
        {panel === "signals" && <Signals />}
        {panel === "variables" && <Variables />}
        {panel === "linear" && (linearOut ? (
          <p className="font-sans text-text-secondary">The linear analysis is in a window of its own. <button type="button" className="underline underline-offset-2 hover:text-text-strong" onClick={() => void invoke("linear_window", { title: "" })}>Bring it forward</button> (closed, it comes back here).</p>
        ) : <LinearPanel />)}
        {panel === "ident" && <IdentPanel />}
        {panel === "learn" && <LearnPanel />}
        {panel === "tests" && <TestsPanel />}
        {panel === "requirements" && <RequirementsPanel />}
        {panel === "apc" && <ApcPanel />}
        {panel === "netlist" && (
          <>
            {[...(nets?.warnings ?? []), ...fallback(sim?.run)].map((w, i) => <div key={i} className="text-status-warning">⚠ {w}</div>)}
            {sim?.simulated && (
              <label className="mb-1 flex items-center gap-1.5 font-sans text-2xs text-text-tertiary">
                {/* blur: a label click focuses the box on Windows/Linux and Space would re-toggle it */}
                <input type="checkbox" checked={simulated} onChange={(e) => (setSimulated(e.target.checked), e.target.blur())} />
                as simulated (current sensors, inlined includes: the log's line numbers refer to this)
              </label>
            )}
            <pre className="text-text">{simulated && sim?.simulated ? sim.simulated : nets?.text ?? ""}</pre>
          </>
        )}
        {panel === "op" && <Measurements xUnit="" />}
        {panel === "op" && sim?.run?.notes?.map((n) => (
          <p key={n} className="mb-1 max-w-[70ch] font-sans text-2xs text-status-warning">{n.replace(/^Warning: /, "")}</p>
        ))}
        {panel === "op" && tf && (
          <p className="mb-1 max-w-[70ch] font-sans text-2xs text-text-tertiary">
            Small-signal DC transfer (.tf): the circuit linearised at its operating point. The gain is how much the output changes per unit change of the input source; the output resistance is what a load at the output sees, the input resistance what the input source sees. No frequency dependence (capacitors open, inductors shorted): for that, use .ac.
          </p>
        )}
        {panel === "op" && (
          <table className="w-auto">
            <tbody>
              {sim?.run?.op.map(([full, v, im, unit0]) => {
                // ngspice's vector type gives the unit; @dev[...] and the like stay as written
                // (a .step run: `out [R=1k]`, named as without its step, the step after it)
                const [, n, step] = /^(.*?)( \[[^\]]*\])?$/.exec(full)!;
                // (in the operating point or its phasors, not the insides of nomospice's own op-amp or
                // gate, `xu1.mid`, `b.xu1.b3#branch`, `@q.xu1.q1[ic]`; a block's nets are the user's, so
                // is a label with a dot, 3.3V; a .tf's or .sens's rows were asked for by name)
                // ponytail: a model in a block (x1.xu1.mid) still listed: its model is in the block's sheet
                const inside = (isOpPlot || phasors) && !ownNets.has(n.toLowerCase()) && /^@?(?:[a-z]\.)?(x[^.]+)\./i.exec(n);
                if (inside && models.has(inside[1].toLowerCase())) return null;
                const named = tf && tfName(n, tf);
                const unit = named ? named[1] : unit0;
                const name = (named ? named[0] : !isOpPlot && !phasors ? n : unit === "A" && n.endsWith("#branch") ? `I(${((b) => nets?.insts.find((x) => x.toLowerCase() === b) ?? b)(n.replace("#branch", ""))})` /* a source's, as drawn */ : unit === "V" && !/[@(]/.test(n) ? `V(${n})` : n) + (step ?? "");
                return (
                  <tr key={full}>
                    <td className="pr-6 text-text-secondary">{name}</td>
                    <td className="text-right text-text-strong">{phasors ? (n === "frequency" ? si(v, "Hz") : polar(v, im, unit)) : `${si(v, unit, 5)}${im ? ` ${im < 0 ? "−" : "+"} j${si(Math.abs(im), unit, 5)}` : ""}`}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
