import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { emitTo } from "@tauri-apps/api/event";
import { message } from "@tauri-apps/plugin-dialog";
import { exportSchematic, isShown } from "./Schematic";
import { checkForUpdate } from "./updater";
import { saveRaw } from "./svgExport";
import { check } from "./problems";
import { mirror, rotate } from "./geom";
import { editorCommand } from "./MoEditor";
import { copySelection, deleteSelection, duplicate, installClipboardEvents, newItem, pasteClipboard, placeFlag, swallow, TEXT_FIELD, textField, transform } from "./actions";
import { relay3dMenu, sentEdits } from "./View3DWindow";
import { MAC } from "./lib/utils";
import { isModelicaDoc, isSymbolDoc, moHalt, moRunning, moSnapshot, placeSymbol, redo, setMoMode, setView, simulate, undo, useS, viewOf, type State } from "./store";
import { blockSymbol, closeDoc, exportBatchmlAsked, exportCodeAsked, exportFmuAsked, exportMtpAsked, installDocument, newDiagram, newSchematic, newSymbol, newWindow, openFile, openSymbolOf, saveFile } from "./document";

// The commands: of the menu bar (by its ids, see build_menu), the toolbar, the keys, in one table.

/** What a window holds, as the menu bar and the commands go by it. */
export type DocKind = "schematic" | "symbol" | "diagram";
export const docKind = (path: string | null): DocKind => (isModelicaDoc(path) ? "diagram" : isSymbolDoc(path) ? "symbol" : "schematic");

/** A key that runs a command: `key` as KeyboardEvent.key has it, in lower case; `mod`: with ⌘ or Ctrl
 *  (unset: with neither); `shift`, `alt`: with or without (unset: either); `pc`: on Windows and Linux
 *  alone; `direct`: the command's own `run`, not by `command()` (F9 undoes the diagram, also where the
 *  Text view's editor takes ⌘Z). */
export interface Key { key: string; mod?: boolean; shift?: boolean; alt?: boolean; pc?: boolean; direct?: boolean }

export interface Command {
  /** the menu bar's id, where it has the command */
  id: string;
  /** as the toolbar names it, where it has a button (its aria-label: the docs scenes find it so) */
  label: string;
  /** its keys as shown (`show`, as the toolbar's tooltip has it: `keys()` writes ⌘ as Ctrl off the Mac),
   *  and those that run it (`match`; cut, copy and paste go by the clipboard's own way, see `onKey`) */
  keys?: { show: string; match?: Key[] };
  /** the documents it is for */
  kinds: readonly DocKind[];
  run: () => unknown;
  /** whether it can run now, its document of its kinds (unset: then always) */
  enabled?: (s: State) => boolean;
  /** why it cannot (`enabled` false) */
  why?: (s: State) => string;
}

const ALL = ["schematic", "symbol", "diagram"] as const, SCHEMATIC = ["schematic"] as const, DIAGRAM = ["diagram"] as const;
const NO_SYMBOL = ["schematic", "diagram"] as const, NO_DIAGRAM = ["schematic", "symbol"] as const;
const key = (k: string, more: Omit<Key, "key"> = {}): Key => ({ key: k, ...more });
const mod = (k: string, more: Omit<Key, "key" | "mod"> = {}): Key => ({ key: k, mod: true, ...more });

/** The libraries of what the window holds (app menu, ⌘/Ctrl+,): a diagram's Modelica libraries,
 *  else the model library folders (the component dialog's library view). */
const openLibraries = () => useS.setState({ dialog: { k: "settings" } });
const viewsOffered = (s: State) => !isModelicaDoc(s.path) || s.moMode === "design";
const DESIGN_VIEWS = () => "A diagram's views are Design's: in Simulate and Real time it shows the diagram";
const NO_RESULTS = () => "No results yet: run it first";

export const moveTool = () => useS.setState({ tool: { k: "move" } });

/** ⌘L: the bottom panel closed, or open again on the tab last shown (a run's results only while
 *  there are any). */
let lastPanel: Exclude<ReturnType<typeof useS.getState>["panel"], null> = "log";
useS.subscribe((s) => void (s.panel && (lastPanel = s.panel)));
export const togglePanel = () => {
  const s = useS.getState();
  useS.setState({ panel: s.panel ? null : lastPanel === "op" && !s.sim?.run?.op.length ? "log" : lastPanel });
};

export const COMMANDS: readonly Command[] = [
  // File
  { id: "palette", label: "Search commands…", keys: { show: "⇧⌘P", match: [mod("p", { shift: true })] }, kinds: ALL, run: () => useS.setState({ dialog: { k: "palette" } }) },
  { id: "new", label: "New window", keys: { show: "⌘N", match: [mod("n")] }, kinds: ALL, run: () => newWindow() },
  { id: "new-diagram", label: "New Modelica diagram", kinds: ALL, run: () => newDiagram() },
  { id: "new-schematic", label: "New SPICE schematic", kinds: ALL, run: () => newSchematic() },
  { id: "open", label: "Open", keys: { show: "⌘O", match: [mod("o")] }, kinds: ALL, run: () => openFile() },
  // (macOS: File → Close takes ⌘W)
  { id: "close", label: "Close", keys: { show: "⌘W", match: [mod("w", { pc: true })] }, kinds: ALL, run: () => closeDoc() },
  { id: "save", label: "Save", keys: { show: "⌘S", match: [mod("s", { shift: false })] }, kinds: ALL, run: () => saveFile() },
  { id: "save-as", label: "Save As…", keys: { show: "⇧⌘S", match: [mod("s", { shift: true })] }, kinds: ALL, run: () => saveFile(true) },
  { id: "new-symbol", label: "New Symbol", kinds: ALL, run: () => newSymbol() },
  { id: "block-symbol", label: "Create Block Symbol…", kinds: SCHEMATIC, run: () => blockSymbol() },
  { id: "export", label: "Export…", kinds: ALL, run: () => useS.setState({ dialog: { k: "export" } }) },
  { id: "export-svg", label: "Export as SVG…", kinds: ALL, run: () => exportSchematic() },
  // (the plot shown, which writes itself: a run's plot, a diagram's out of Design)
  { id: "export-plot", label: "Export Plot as SVG…", kinds: NO_SYMBOL, run: () => window.dispatchEvent(new Event("nomospice:export-plot")),
    enabled: (s) => ["plot", "pz"].includes(viewOf(s.sim)) && !(isModelicaDoc(s.path) && s.moMode === "design"), why: () => "No plot shown: run it first (a diagram's plot shows in Simulate and Real time)" },
  { id: "export-raw", label: "Export Results as .raw…", kinds: SCHEMATIC, run: () => saveRaw(), enabled: (s) => !!s.sim?.run, why: NO_RESULTS },
  { id: "export-c", label: "Export Code as C…", kinds: NO_SYMBOL, run: () => exportCodeAsked("c") },
  { id: "export-st", label: "Export Code as Structured Text…", kinds: NO_SYMBOL, run: () => exportCodeAsked("st") },
  { id: "export-plcopen", label: "Export Code as PLCopen XML…", kinds: NO_SYMBOL, run: () => exportCodeAsked("plcopen") },
  { id: "export-mpy", label: "Export Code as MicroPython Module…", kinds: NO_SYMBOL, run: () => exportCodeAsked("mpy") },
  { id: "export-mtp", label: "Export MTP…", kinds: ALL, run: () => exportMtpAsked() },
  { id: "export-batchml", label: "Export BatchML…", kinds: ALL, run: () => void exportBatchmlAsked() },
  { id: "export-fmu2", label: "Export FMU (FMI 2.0)…", kinds: ALL, run: () => void exportFmuAsked("2") },
  { id: "export-fmu3", label: "Export FMU (FMI 3.0)…", kinds: ALL, run: () => void exportFmuAsked("3") },
  { id: "libraries", label: "Settings…", keys: { show: "⌘,", match: [mod(",")] }, kinds: ALL, run: () => openLibraries() },
  { id: "mo-libraries", label: "Modelica Libraries…", kinds: ALL, run: () => useS.setState({ dialog: { k: "settings", page: "mo-libraries" } }) },
  { id: "spice-libraries", label: "Model Libraries…", kinds: ALL, run: () => useS.setState({ dialog: { k: "settings", page: "spice-libraries" } }) },
  { id: "c-compiler", label: "C Compiler…", kinds: ALL, run: () => useS.setState({ dialog: { k: "c-compiler" } }) },
  { id: "language-model", label: "Language Model…", kinds: ALL, run: () => useS.setState({ dialog: { k: "language-model" } }) },
  { id: "check-updates", label: "Check for Updates…", kinds: ALL, run: () => checkForUpdate(true) },
  { id: "about", label: "About & licenses", kinds: ALL, run: () => useS.setState({ dialog: { k: "about" } }) },
  { id: "help", label: "Quick reference", keys: { show: "?", match: [key("?")] }, kinds: ALL, run: () => useS.setState({ dialog: { k: "help" } }) },
  // (F1 the manual, as help is elsewhere; ? the quick reference)
  { id: "manual", label: "Manual: tutorials, how-to guides, the library's reference", keys: { show: "F1", match: [key("f1")] }, kinds: ALL, run: () => invoke("open_manual").catch((e) => message(String(e), { kind: "error" })) },
  // Edit
  { id: "undo", label: "Undo", keys: { show: "⌘Z", match: [mod("z", { shift: false }), key("f9", { shift: false, direct: true })] }, kinds: ALL, run: () => undo() },
  { id: "redo", label: "Redo", keys: { show: "⇧⌘Z", match: [mod("z", { shift: true }), mod("y"), key("f9", { shift: true, direct: true })] }, kinds: ALL, run: () => redo() },
  { id: "cut", label: "Cut", keys: { show: "⌘X" }, kinds: ALL, run: () => copySelection(true) },
  { id: "copy", label: "Copy", keys: { show: "⌘C" }, kinds: ALL, run: () => copySelection() },
  { id: "paste", label: "Paste", keys: { show: "⌘V" }, kinds: ALL, run: () => pasteClipboard() },
  { id: "select-all", label: "Select All", keys: { show: "⌘A", match: [mod("a")] }, kinds: ALL, run: () => useS.setState({ sel: useS.getState().items.flatMap((it, i) => (it.t === "raw" || !isShown(it) ? [] : [i])) }) },
  { id: "duplicate", label: "Duplicate", keys: { show: "⌘D / F6", match: [mod("d"), key("f6")] }, kinds: ALL, run: () => duplicate() },
  { id: "delete", label: "Delete selection", keys: { show: "Del", match: [key("delete"), key("backspace")] }, kinds: ALL, run: () => deleteSelection() },
  { id: "rotate", label: "Rotate", keys: { show: "⌃R", match: [mod("r")] }, kinds: NO_SYMBOL, run: () => transform(rotate) },
  { id: "mirror", label: "Mirror", keys: { show: "⌃E", match: [mod("e")] }, kinds: NO_SYMBOL, run: () => transform(mirror) },
  { id: "find", label: "Find…", keys: { show: "⌘F", match: [mod("f", { shift: false, alt: false })] }, kinds: ALL, run: () => useS.setState({ dialog: { k: "find" } }) },
  { id: "cancel", label: "Cancel, select nothing", keys: { show: "Esc", match: [key("escape")] }, kinds: ALL, run: () => (window.dispatchEvent(new Event("nomospice:cancel")), useS.setState({ sel: [] })) },
  // Place (LTspice's keys)
  { id: "wire", label: "Wire", keys: { show: "W / F3", match: [key("w"), key("f3")] }, kinds: ALL, run: () => useS.setState({ tool: { k: "wire" }, sel: [] }) },
  { id: "ground", label: "Ground", keys: { show: "G", match: [key("g")] }, kinds: SCHEMATIC, run: () => placeFlag("0") },
  { id: "label", label: "Net label", keys: { show: "N / F4", match: [key("n"), key("f4")] }, kinds: NO_DIAGRAM, run: () => newItem({ t: "flag", x: 0, y: 0, name: "" }) },
  { id: "res", label: "Resistor", keys: { show: "R", match: [key("r")] }, kinds: SCHEMATIC, run: () => placeSymbol("res") },
  { id: "cap", label: "Capacitor", keys: { show: "C", match: [key("c")] }, kinds: SCHEMATIC, run: () => placeSymbol("cap") },
  { id: "ind", label: "Inductor", keys: { show: "L", match: [key("l")] }, kinds: SCHEMATIC, run: () => placeSymbol("ind") },
  { id: "diode", label: "Diode", keys: { show: "D", match: [key("d")] }, kinds: SCHEMATIC, run: () => placeSymbol("diode") },
  { id: "voltage", label: "Voltage source", keys: { show: "V", match: [key("v")] }, kinds: SCHEMATIC, run: () => placeSymbol("voltage") },
  { id: "current", label: "Current source", keys: { show: "I", match: [key("i")] }, kinds: SCHEMATIC, run: () => placeSymbol("current") },
  { id: "component", label: "Component", keys: { show: "P / F2 / ⌘K", match: [key("p"), key("f2"), mod("k")] }, kinds: NO_SYMBOL, run: () => useS.setState({ dialog: { k: "parts" } }),
    enabled: (s) => s.view !== "icon", why: () => "An icon is drawn: no component is placed in it" },
  { id: "comment", label: "Comment", keys: { show: "T", match: [key("t")] }, kinds: NO_DIAGRAM, run: () => newItem({ t: "text", x: 0, y: 0, text: "", directive: false }) },
  { id: "directive", label: "SPICE directive", keys: { show: "S", match: [key("s")] }, kinds: SCHEMATIC, run: () => newItem({ t: "text", x: 0, y: 0, text: "", directive: true }) },
  // Tools (F7/F8 as LTspice has them; on a Mac they are media keys unless fn is held: M too)
  { id: "select", label: "Select (drag: wires follow)", keys: { show: "Esc / F8", match: [key("f8")] }, kinds: ALL, run: () => useS.setState({ tool: { k: "select" } }) },
  { id: "move", label: "Move (wires stay)", keys: { show: "M / F7", match: [key("m"), key("f7")] }, kinds: ALL, run: () => moveTool() },
  { id: "delete-tool", label: "Delete mode", kinds: ALL, run: () => useS.setState({ tool: { k: "delete" } }) },
  // (the toolbar's Delete and F5: the selection, else Delete mode)
  { id: "erase", label: "Delete", keys: { show: "Del / F5", match: [key("f5")] }, kinds: ALL, run: () => (useS.getState().sel.length ? deleteSelection() : useS.setState({ tool: { k: "delete" } })) },
  // Simulate
  { id: "run", label: "Run", keys: { show: "⌘↵", match: [mod("enter")] }, kinds: NO_SYMBOL, run: () => simulate() },
  { id: "halt", label: "Halt", kinds: ALL, run: () => (isModelicaDoc(useS.getState().path) ? moHalt() : useS.getState().running && invoke("halt")) },
  { id: "sim-command", label: "Edit simulation command", kinds: SCHEMATIC, run: () => useS.setState({ dialog: { k: "sim" } }) },
  { id: "live", label: "Live: re-run on every edit", kinds: SCHEMATIC, run: () => useS.setState({ live: !useS.getState().live }) },
  { id: "add-trace", label: "Add Trace…", kinds: NO_SYMBOL, run: () => useS.setState({ dialog: { k: "trace" } }), enabled: (s) => !!s.sim?.run, why: NO_RESULTS },
  { id: "check", label: "Check Model", kinds: DIAGRAM, run: () => (useS.setState({ panel: "log" }), check(true)) },
  { id: "mode-design", label: "Design", kinds: DIAGRAM, run: () => setMoMode("design") },
  { id: "mode-simulate", label: "Simulate", kinds: DIAGRAM, run: () => setMoMode("simulate") },
  { id: "mode-realtime", label: "Real time", kinds: DIAGRAM, run: () => setMoMode("realtime") },
  { id: "coupling", label: "Couplings…", kinds: DIAGRAM, run: () => useS.setState({ dialog: { k: "coupling" } }), enabled: (s) => !moRunning(s), why: () => "Not while the run goes: stop it first" },
  { id: "snapshot", label: "Take a Snapshot", kinds: DIAGRAM, run: () => moSnapshot(), enabled: (s) => !!s.mo, why: () => "No run to take it of" },
  // View
  { id: "fit", label: "Fit to Window", keys: { show: "Space", match: [key(" ")] }, kinds: ALL, run: () => window.dispatchEvent(new Event("nomospice:fit")) },
  // (+: where = needs Shift, a German keyboard)
  { id: "zoom-in", label: "Zoom In", keys: { show: "⌘=", match: [mod("="), mod("+")] }, kinds: ALL, run: () => window.dispatchEvent(new CustomEvent("nomospice:zoom", { detail: 1 })) },
  { id: "zoom-out", label: "Zoom Out", keys: { show: "⌘-", match: [mod("-")] }, kinds: ALL, run: () => window.dispatchEvent(new CustomEvent("nomospice:zoom", { detail: -1 })) },
  { id: "panel", label: "Bottom panel", keys: { show: "⌘L", match: [mod("l")] }, kinds: ALL, run: () => togglePanel() },
  { id: "history", label: "Version History", kinds: ALL, run: () => useS.setState({ panel: "history" }) },
  { id: "panel-linear", label: "Linear Analysis", kinds: DIAGRAM, run: () => useS.setState({ panel: "linear" }) },
  { id: "panel-ident", label: "Identification", kinds: DIAGRAM, run: () => useS.setState({ panel: "ident" }) },
  { id: "panel-learn", label: "Learn", kinds: DIAGRAM, run: () => useS.setState({ panel: "learn" }) },
  { id: "panel-apc", label: "APC", kinds: DIAGRAM, run: () => useS.setState({ panel: "apc" }) },
  { id: "panel-tests", label: "Tests", kinds: DIAGRAM, run: () => useS.setState({ panel: "tests" }) },
  { id: "panel-problems", label: "Problems", kinds: DIAGRAM, run: () => useS.setState({ panel: "problems" }) },
  { id: "panel-requirements", label: "Requirements", kinds: DIAGRAM, run: () => useS.setState({ panel: "requirements" }) },
  // (a diagram's views are Design's: as its toolbar offers them)
  { id: "view-diagram", label: "Diagram view", kinds: ALL, run: () => setView("diagram"), enabled: viewsOffered, why: DESIGN_VIEWS },
  { id: "view-text", label: "Text view", kinds: ALL, run: () => setView("text"), enabled: viewsOffered, why: DESIGN_VIEWS },
  // (a schematic's: its block symbol opened)
  { id: "view-icon", label: "Icon view", kinds: ALL, run: () => (isModelicaDoc(useS.getState().path) ? setView("icon") : openSymbolOf()),
    enabled: (s) => (isModelicaDoc(s.path) ? viewsOffered(s) : !isSymbolDoc(s.path)), why: (s) => (isSymbolDoc(s.path) ? "A symbol is drawn as it is" : DESIGN_VIEWS()) },
  { id: "theme", label: "Light or Dark Theme", kinds: ALL, run: () => window.dispatchEvent(new Event("nomospice:theme")) },
  { id: "up", label: "Back to the Schematic Above", kinds: ALL, run: () => window.dispatchEvent(new Event("nomospice:up")) },
];
const BY_ID = new Map(COMMANDS.map((c) => [c.id, c]));

/** The shown keys and the label of command `id`, as a toolbar button takes them (`label`, `hotkey`). */
export const bar = (id: string) => ((c) => ({ label: c?.label ?? id, hotkey: c?.keys?.show }))(BY_ID.get(id));

const KIND_NAME: Record<DocKind, string> = { schematic: "a schematic", symbol: "a symbol", diagram: "a Modelica diagram" };
/** Whether command `c` can run in the window as `s` has it, and why not. */
export function offer(c: Command, s: State): { enabled: boolean; why?: string } {
  const kind = docKind(s.path);
  if (!c.kinds.includes(kind)) return { enabled: false, why: c.kinds.length === 1 ? `Only in ${KIND_NAME[c.kinds[0]]}` : `Not in ${KIND_NAME[kind]}` };
  if (c.enabled && !c.enabled(s)) return { enabled: false, why: c.why?.(s) };
  return { enabled: true };
}
/** The commands for the document open now (a command palette's list), each with whether it can run
 *  and why not; `all`: also those for other kinds of documents. */
export const commandsFor = (s: State = useS.getState(), all = false) =>
  COMMANDS.filter((c) => all || c.kinds.includes(docKind(s.path))).map((c) => ({ command: c, ...offer(c, s) }));

/** A menu bar command for this window. Undo, Redo, Select All (Linux: Cut, Copy, Paste) in a text
 *  field are its own. (Its keys reach it only where the page lets them: see `onKey`.) */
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
  const c = BY_ID.get(id);
  if (c && offer(c, useS.getState()).enabled) void c.run();
}

/** The command key event `e` runs, and how (`direct`, see Key); none: none. */
export function hotkey(e: KeyboardEvent): { command: Command; key: Key } | undefined {
  const k = e.key.toLowerCase(), held = e.metaKey || e.ctrlKey;
  for (const c of COMMANDS)
    for (const h of c.keys?.match ?? [])
      if (h.key === k && !!h.mod === held && (h.shift ?? e.shiftKey) === e.shiftKey && (h.alt ?? e.altKey) === e.altKey && !(h.pc && MAC)) return { command: c, key: h };
}

/** Typing into a text field, or in a dialog (a focused checkbox or button must not swallow the hotkeys). */
const typing = (e: KeyboardEvent) => e.target instanceof HTMLElement && e.target.closest(`${TEXT_FIELD},select,dialog`) !== null;

/** The document window's keys (App listens with it). */
export function onKey(e: KeyboardEvent) {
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
  // copy, cut, paste of items, by key (WebKit sends no copy event without a text selection);
  // selected text anywhere (the log, the netlist): its own copy
  if (mod && (k === "c" || k === "x")) return void (!sel?.toString() && copySelection(k === "x") && e.preventDefault());
  if (mod && k === "v") return e.preventDefault(), pasteClipboard(); // (a selection does not matter: typing does, see above)
  const hit = hotkey(e);
  if (!hit) return;
  // deferred: a dialog opened by this key must not receive the same keystroke
  e.preventDefault();
  setTimeout(() => (hit.key.direct ? hit.command.run() : command(hit.command.id)));
}

/** Installed once, outside React: quitting must keep working even if the UI tree crashed. */
export function installGuards() {
  // a mouse click must not leave focus on a button (Windows/Linux webviews focus it): Space/Enter
  // would then "click" it again instead of reaching the app hotkeys (e.g. Run turned Halt).
  // Keyboard (Tab) focus is unaffected; dialogs keep normal focus handling.
  document.addEventListener("mousedown", (e) => {
    const t = e.target as Element | null;
    if (t?.closest?.("button, input[type=checkbox], input[type=radio]") && !t.closest("dialog")) e.preventDefault();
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
  installClipboardEvents();
  installDocument();
}
