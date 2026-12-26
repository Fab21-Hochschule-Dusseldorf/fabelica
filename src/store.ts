import { message } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { emit, emitTo } from "@tauri-apps/api/event";
import type { GitStatus, Item, LearnTask, Netlist, Shape, Sim, SymbolDef, Trace, TraceData } from "./types";
import { autoPlace, autoRoute, spread, modelicaItems, moScope, defOf, funcsIn, funcsLeft, isNet, partCurrent, pinLine, POWER_ANY, POWER_CALL, powerExpr, powersIn, prefixOf, symKey, TWO_PORT_CALL, twoPortIn, vexpr, type Lib } from "./geom";
import { mountOf, placedAt, TRANSLATION } from "./place3d";
import { ANALYSIS, ANY_ANALYSIS, analysisLineIndex, analysisOptions, continuation, parseAnalysis, stripAnalyses, type Analysis, type FftWindow } from "./spice";
import { rememberName } from "./catalog";
import type { Check, Problem } from "./problems";

export type Tool =
  | { k: "select" }
  | { k: "wire" }
  | { k: "place"; item: Item }
  /** pasted items following the cursor (positions relative to it), placed with a click */
  | { k: "paste"; items: Shape[] }
  | { k: "delete" }
  /** like select, but a drag moves the parts alone: their wires stay (LTspice's Move, F7) */
  | { k: "move" }
  /** a graphic of a Modelica icon drawn: a rectangle, ellipse or text from corner to corner, a
   *  polygon point by point */
  | { k: "shape"; kind: "RECTANGLE" | "CIRCLE" | "POLYGON" | "TEXT" };

export type Dialog =
  /** raw: a directive as plain text, even when a form could edit it */
  | { k: "edit"; index: number; raw?: boolean; draft?: string }
  | { k: "new"; item: Item; at?: [number, number] }
  /** `add`: a new analysis of that kind (its own result tab) */
  | { k: "sim"; add?: Analysis }
  /** `replace`: choose a model for that part instead of placing a new one */
  | { k: "parts"; replace?: number; kind?: string; libraries?: boolean }
  | { k: "trace" }
  /** find parts, labels and texts by name */
  | { k: "find" }
  /** a pane's fixed y range (`pane`: its key in PlotView.y) */
  | { k: "yrange"; pane: string; unit: string; log: boolean }
  | { k: "xrange"; unit: string; log: boolean }
  | { k: "fft" }
  | { k: "about" }
  /** the quick reference: drawing, simulating, plotting, files */
  | { k: "help" }
  /** a symbol's attributes (Prefix, Value …) and type */
  | { k: "symattrs" }
  /** a Modelica run's OPC UA coupling */
  | { k: "coupling" }
  /** Create subsystem: of these parts, its name asked */
  | { k: "subsystem"; insts: string[]; superstate?: boolean }
  /** Export code: its cycle time asked, then its folder */
  | { k: "export-code"; target: "c" | "st" | "plcopen" | "mpy" }
  | { k: "export-mtp" }
  /** the Modelica libraries of the project and the user, their versions (MoLibraries.tsx) */
  | { k: "mo-libraries" }
  /** the C compiler fabelica builds FMUs with: found, chosen or downloaded (CCompiler.tsx) */
  | { k: "c-compiler" }
  /** the language model a proof by induction may ask for invariants (RequirementsPanel.tsx) */
  | { k: "language-model" }
  /** a new MCU block: its name asked, its files written beside the diagram, then placed */
  | { k: "new-mcu" };

export interface State {
  items: Item[];
  /** What a Modelica diagram's model inherits (`extends Base`): its bases' parts and connections, drawn
   *  in the diagram as Modelica tools draw them, greyed; not the document's own, not saved, not undone. */
  inherited: Item[];
  past: Item[][];
  future: Item[][];
  sel: number[];
  tool: Tool;
  lib: Lib;
  path: string | null;
  dirty: boolean;
  /** Live netlist (connectivity, net names, warnings), computed for `netsItems`. */
  nets: Netlist | null;
  netsItems: Item[] | null;
  /** Last simulation; `sim.netlist` is aligned with the items it ran on. */
  sim: Sim | null;
  running: boolean;
  /** Items changed since `sim` was computed. */
  stale: boolean;
  traces: Trace[];
  live: boolean;
  panel: "log" | "problems" | "netlist" | "op" | "history" | "signals" | "variables" | "linear" | "ident" | "learn" | "apc" | "tests" | "requirements" | null;
  /** A Modelica document's problems by who found them (problems.tsx): rumoca's check, fabelica's look */
  problems: { check: Problem[]; lint: Problem[] };
  /** The last model check (problems.tsx) */
  check: Check;
  /** Where the Text view is to go (a problem's place); `n` new for each request */
  reveal: { from: number; to: number; n: number } | null;
  /** A Modelica run (rumoca): its time and signals' values as last reported (Sim.signals' order),
   *  ended or not, paused, why it ended early, steps too slow for its pace. */
  mo: { id: number; t: number; values: number[]; done: boolean; paused: boolean; error?: string | null; overruns: number } | null;
  /** Open instance: this diagram is a component's class, shown with the values inside that component
   *  of window `from`'s run (its next runs too; none yet: null), its names there under `prefix`. */
  watch: { run: number | null; prefix: string; from: string } | null;
  /** A Modelica run's pace: simulated seconds per second (0: as fast as it computes). */
  pace: number;
  /** A Modelica run goes on until stopped (not to its experiment's StopTime). */
  endless: boolean;
  /** How the document is looked at: its diagram, its symbol, its text. A
   *  Modelica diagram's text is edited in `text` (null: not in that view); it becomes the
   *  diagram's items when the view is left, a run starts or the file is saved. */
  view: "diagram" | "text" | "icon";
  /** The view Design had when it was left for Simulate or Real time: given back on the way back. */
  designView: "diagram" | "text" | "icon";
  text: string | null;
  /** A Modelica model's icon being edited: `items` are its drawings meanwhile. The source it was
   *  read from, its graphics (as written; as a drawing where the editor can change one), the
   *  ones drawn behind, the model's connectors; and the diagram set aside. */
  /** Real time: the components whose faceplates are open over the diagram, in order. */
  faceplates: string[];
  /** The 3D view beside the diagram (or the plot): a MultiBody run's bodies as they move. */
  show3d: boolean;
  /** The diagram as its operator picture (VDI/VDE/NAMUR 2658-2): its plant's parts, pipes and
   *  measurement lines alone, as the MTP carries it. */
  picture: boolean;
  /** the 3D view alone, in the diagram's place */
  only3d: boolean;
  /** A part being moved by hand (a handle in 3D dragged, its Position scrubbed): `d` from where it is,
   *  in the axes of `frame` (what holds it); the parts `moving` along drawn so in 3D until its edit's
   *  look comes. None: none. */
  nudge: { inst: string; frame: string; d: number[]; moving: string[]; /** its edit made: until its look comes */ done?: boolean; /** `frame`'s R.T where known (a handle's) */ T?: number[] } | null;
  /** The document's 3D view is in a window of its own: none here to draw a part moved by hand. */
  view3dOut: boolean;
  /** The document's 3D view here draws its look at its start as the model is now: a part moved by hand
   *  drawn on it (not on a look kept from before, being made anew or failed, nor on a run's). */
  lookOwn: boolean;
  /** The time cursor of a Modelica run: the plot's cursor A, which the diagram's symbols, the
   *  faceplates and the 3D view show the run at (null: its latest). Kept by `cursorTime`. */
  at: number | null;
  /** Signals forced by hand in the run under way (manual mode): connector → value. */
  forced: Record<string, number>;
  /** `ports`: the model's connectors as the icon has them (parts to move, turn, mirror; not to delete) */
  icon: { text: string; shapes: [string, Item | null, import("./types").MoShape | null][]; bg: import("./types").MoShape[]; ports: Item[]; stash: { items: Item[]; past: Item[][]; future: Item[][] } } | null;
  /** What a Modelica diagram's window is for now (the three modes): drawing it, a run to its
   *  StopTime looked into, or a run until stopped, steered and coupled. */
  moMode: "design" | "simulate" | "realtime";
  /** The project's Modelica library folders (packages in folders), beside the bundled library. */
  libraries: string[];
  /** Snapshots of Modelica runs (a model's state at a time), and the one the next run starts
   *  from (an index; null: from the model's start values). */
  // ponytail: kept while the document is open; a project's folder will hold them
  snapshots: { name: string; snap: { t: number; values: [string, number][]; /** its MCU blocks' chips' states, each block's file */ chips?: [string, string][] } }[];
  /** this diagram's training task for its learned controller (its project's fabelica.json, learn) */
  learn: LearnTask | null;
  /** the linear analysis: its operating points' linearizations, the inputs and outputs added */
  linear: { runs: import("./LinearPanel").LinRun[]; inputs: string[]; outputs: string[] };
  /** the linear analysis is in a window of its own */
  linearOut: boolean;
  from: number | null;
  /** A Modelica run's coupling: fabelica as an OPC UA server (a PLC or HMI connects to its port),
   *  as a client of a PLC's server (`template`: a signal's node id there, `{name}` its name), or
   *  PROFINET: the signals as channels of the IO device stations a pn-device-sim at `pn` shows a PLC
   *  (`channels`: a signal's `station/channel id`). */
  coupling: Coupling;
  dialog: Dialog | null;
  fitToken: number;
  /** Counts the documents loaded (a Save As keeps the number: the same document) */
  doc: number;
  /** the document's path while no file is there yet (an opened netlist's .asc): its first save asks */
  unwritten: string | null;
  /** the schematics above this one, outermost first, when it was opened as a block's sheet */
  parents: string[];
  /** Waveform x-zoom and cursors A/B; reset per document and analysis kind. */
  plot: PlotView;
  menu: { x: number; y: number; items: import("./Menu").MenuItem[] } | null;
  git: GitStatus | null;
  /** visual diff: the schematic of an older commit, overlaid on the current one */
  diff: { hash: string; items: Item[] } | null;
  /** The result tab the user chose (an analysis kind); null: the schematic's active analysis. */
  tab: Analysis | null;
  /** The other tabs' results, kept while another tab is shown. */
  tabs: Partial<Record<Analysis, TabState>>;
  /** The tab `sim`, `traces`, `plot` belong to (what was last run or brought back). */
  shown: Analysis | null;
}

/** A result tab in the background: what `sim`, `traces`, `plot`, `stale` hold for the shown one;
 *  `at`: the items when it was put away (edited since: stale). */
interface TabState { sim: Sim | null; traces: Trace[]; plot: PlotView; stale: boolean; at: Item[] }

/** `kind`: the analysis these belong to; a run of another kind starts fresh. */
export interface PlotView {
  kind: string;
  zoom: [number, number] | null;
  a: number | null;
  b: number | null;
  /** the spectrum of lo..hi instead of the transient (zoom and cursors then in Hz; the time's
   *  kept to go back to) */
  fft: { lo: number; hi: number; time: { zoom: [number, number] | null; a: number | null; b: number | null } } | null;
  /** per pane (by its unit; `fft:` in the spectrum): log scale, fixed range */
  y: Record<string, { log?: boolean; lo?: number; hi?: number }>;
  /** an .ac result as a Nyquist or Nichols plot instead of the Bode panes */
  polar?: "nyquist" | "nichols";
  /** a frequency axis log (true) or linear (false); unset: log unless a linear sweep */
  xlog?: boolean;
  /** an .ac result's magnitude pane only, no phase */
  nophase?: boolean;
  /** each data point marked (where the simulator computed one) */
  points?: boolean;
  /** how the spectrum is computed: window, linear amplitude instead of dB, points (0: automatic) */
  fftOpts?: { window: FftWindow; lin: boolean; n: number };
}
const NO_PLOT: PlotView = { kind: "", zoom: null, a: null, b: null, fft: null, y: {} };
export const setPlot = (p: Partial<PlotView>) => useS.setState({ plot: { ...useS.getState().plot, ...p } });
/** Show the spectrum of lo..hi (zoom and cursors start afresh, in Hz), or the transient again. */
export function showFft(range: [number, number] | null) {
  const p = useS.getState().plot;
  if (range) setPlot({ fft: { lo: range[0], hi: range[1], time: p.fft?.time ?? { zoom: p.zoom, a: p.a, b: p.b } }, zoom: null, a: null, b: null });
  else if (p.fft) setPlot({ ...p.fft.time, fft: null });
}
export const setYAxis = (key: string, y: { log?: boolean; lo?: number; hi?: number }) => setPlot({ y: { ...useS.getState().plot.y, [key]: y } });
/** "tran:time", "ac:frequency" ... */
export const plotKind = (sim: Sim | null) => `${sim?.run?.plot.replace(/\d+$/, "") ?? ""}:${sim?.run?.scale ?? ""}`;
/** A Modelica run's time cursor: the plot's cursor A on its time axis (the spectrum shown: the
 *  time's A, kept), once the run is over or paused; while it goes, another analysis, a circuit's
 *  run, Design (no playback there), none: null (its latest). */
export const cursorTime = (s: Pick<State, "sim" | "mo" | "plot" | "moMode">) =>
  s.moMode !== "design" && s.mo && (s.mo.done || s.mo.paused) && ownPlot(s) ? timeA(s.plot) : null;
/** Whether the plot shown is the Modelica run's own, on its time axis. */
const ownPlot = (s: Pick<State, "sim" | "mo">) => !!s.mo && s.sim?.run?.id === s.mo.id && plotKind(s.sim) === "tran:time";
/** The plot's cursor A on the time axis (the spectrum shown: the time's, kept for it). */
export const timeA = (p: PlotView) => (p.fft ? p.fft.time.a : p.a);
/** Set the plot's cursor A on the time axis (the spectrum shown: the time's, kept for it); as it was, nothing. */
export function setTimeA(t: number | null) {
  const p = useS.getState().plot;
  if (timeA(p) !== t) setPlot(p.fft ? { fft: { ...p.fft, time: { ...p.fft.time, a: t } } } : { a: t });
}
/** A document's window: its `at` kept as its plot's cursor moves (a 3D window of its own is sent it).
 *  A run that starts, pauses, goes on or ends clears the cursor: its latest is what shows then, not a
 *  time set before (a value read off a trend while it ran); one set after that is the run's then. */
export const runState = (m: State["mo"]) => (m ? `${m.id}:${m.done ? "end" : m.paused ? "paused" : "on"}` : "");
export const keepCursorTime = () =>
  useS.subscribe((s, p) => {
    if (s.mo && runState(s.mo) !== runState(p.mo) && ownPlot(s)) setTimeA(null);
    const now = useS.getState(), at = cursorTime(now);
    if (at !== now.at) useS.setState({ at });
  });

/** A run's couplings, each on or off, side by side (fabelica#39): fabelica's OPC UA `server` (`port`,
 *  `host`, the address its endpoints name, none: the default route's network's; its clients' login
 *  `serverUser`, `serverPassword`, none: anonymous; `serverSecure`), its OPC UA `client` of a PLC (`url`,
 *  `template`, `nodes`: the node ids of signals the template does not give; its login `user`,
 *  `password`; `secure`: signed and encrypted), `profinet` (`pn`, the pn-device-sim's address;
 *  `channels`). Each input one source: a PROFINET channel takes it from the client's template.
 *  `mode`: a project's one coupling from before, read once ([migrated]). */
export interface Coupling { server: boolean; client: boolean; profinet: boolean; port: number; url: string; template: string; nodes?: Record<string, string>; user?: string; password?: string; secure?: boolean; host?: string; serverUser?: string; serverPassword?: string; serverSecure?: boolean; pn?: string; channels?: Record<string, string>; mqtt?: boolean; broker?: string; mqttUser?: string; mqttPassword?: string; clientId?: string; statusTopic?: string; mode?: "off" | "server" | "client" | "profinet" }
const COUPLING: Coupling = { server: false, client: false, profinet: false, port: 4840, url: "opc.tcp://192.168.0.1:4840", template: 'ns=3;s="DB_Sim"."{name}"', pn: "http://127.0.0.1:8099", broker: "mqtt://127.0.0.1:1883" };
/** A coupling as written, of today or from before (one `mode`: its switch on, a server's login its own). */
export function migrated(c: Partial<Coupling>): Coupling {
  const { mode, ...now } = { ...COUPLING, ...c };
  if (!mode || c.server !== undefined || c.client !== undefined || c.profinet !== undefined) return now;
  return { ...now, server: mode === "server", client: mode === "client", profinet: mode === "profinet", ...(mode === "server" && { serverUser: now.user, serverPassword: now.password, serverSecure: now.secure, user: undefined, password: undefined, secure: undefined }) };
}
/** Where a run's couplings take signal `g`, each that does: the server's node, the client's (its own or
 *  the template's, where no PROFINET channel takes the signal), its channel. */
export function couplingTargets(c: Coupling, g: { name: string; node?: string }): string[] {
  const channel = c.profinet ? c.channels?.[g.name]?.trim() || undefined : undefined, own = c.nodes?.[g.name]?.trim();
  return [...(c.server ? [`ns=2;s=${g.node ?? g.name}`] : []), ...(c.client && (own || !channel) ? [own || c.template.replace("{name}", g.name)] : []), ...(channel ? [channel] : [])];
}
// A project is a folder: its `fabelica.json` holds the coupling and the snapshots of the diagrams
// there. A diagram in no folder yet: the coupling last used on this machine (localStorage).
// A login's password is this session's only (by server and user): never in a file, nor in the
// browser's storage. (One in a project's file from before is used, and not written again.)
const passwords = new Map<string, string>();
const clientKey = (c: Coupling) => `${c.url}|${c.user ?? ""}`, serverKey = (c: Coupling) => `server ${c.port}|${c.serverUser ?? ""}`, mqttKey = (c: Coupling) => `${c.broker ?? ""}|${c.mqttUser ?? ""}`;
const withPassword = (c: Coupling): Coupling => ({ ...c, password: passwords.get(clientKey(c)) ?? c.password, serverPassword: passwords.get(serverKey(c)) ?? c.serverPassword, mqttPassword: passwords.get(mqttKey(c)) ?? c.mqttPassword });
const noPassword = ({ password: _, serverPassword: __, mqttPassword: ___, ...c }: Coupling) => c;
function savedCoupling(): Coupling {
  try {
    return withPassword(migrated(JSON.parse(localStorage.getItem("fabelica.coupling") ?? "{}")));
  } catch {
    return COUPLING;
  }
}
export function setCoupling(c: Coupling) {
  if (c.password) passwords.set(clientKey(c), c.password);
  if (c.serverPassword) passwords.set(serverKey(c), c.serverPassword);
  if (c.mqttPassword) passwords.set(mqttKey(c), c.mqttPassword);
  localStorage.setItem("fabelica.coupling", JSON.stringify(noPassword(c)));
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
  projectQueue = projectQueue.catch(() => {}).then(() => invoke("project_update", { dir, key: what, value, file: what === "coupling" ? null : fileName(s.path) })).catch(() => {});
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
async function readProject(path: string | null): Promise<Pick<State, "coupling" | "snapshots" | "libraries" | "learn">> {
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

export const useS = create<State>(() => ({
  items: [], inherited: [], past: [], future: [], sel: [], tool: { k: "select" }, lib: {}, path: null, dirty: false,
  nets: null, netsItems: null, sim: null, running: false, stale: false, traces: [], live: false, panel: null, problems: { check: [], lint: [] }, check: { k: "idle" }, reveal: null, dialog: null, mo: null, watch: null, pace: 0, endless: false, coupling: savedCoupling(), snapshots: [], learn: null, linear: { runs: [], inputs: [], outputs: [] }, linearOut: false, from: null, libraries: [], moMode: "design", view: "diagram", designView: "diagram", text: null, icon: null, faceplates: [], show3d: false, picture: false, only3d: false, nudge: null, view3dOut: false, lookOwn: false, at: null, forced: {},
  fitToken: 0, doc: 0, unwritten: null, parents: [], plot: NO_PLOT, menu: null, git: null, diff: null, tab: null, tabs: {}, shown: null,
}));
const set = useS.setState;
const get = useS.getState;

/** Cursor/hover readout: a separate store so pointer moves only re-render the status bar. */
/** A Modelica run's start, while the page waits for it: the phase it is in (as the core tells
 *  them, `mo:phase`; "wait" before the first), since when, since when the start goes, and what
 *  the phases done took. None: no start under way. */
export const useStart = create(() => ({ phase: null as string | null, since: 0, started: 0, took: {} as Record<string, number>, path: null as string | null }));
/** The core's phases of a start in their order ("spice" only where a diagram has SPICE blocks,
 *  "mcu" only where it has MCU blocks, "fmu" only where it has FMU blocks, "couple" only where the run is coupled; "download", what MCU
 *  blocks need, once, is none of them: no start before or after takes its time). */
export const PHASES = ["read", "compile", "build", "spice", "mcu", "fmu", "couple"];
/** What the phases of this diagram's start before took, in ms (none: started for the first time). */
export function startTimes(path: string | null): Record<string, number> | null {
  try {
    const t = JSON.parse(localStorage.getItem(`fabelica.start:${path ?? ""}`) ?? "null");
    return t && typeof t === "object" ? t : null;
  } catch {
    return null;
  }
}
/** The start's next phase (null: it is over; `ok`: its run is there, its times are kept for the next). */
function startPhase(phase: string | null, ok = false) {
  const s = useStart.getState(), now = Date.now();
  const took = s.phase && s.phase !== "wait" ? { ...s.took, [s.phase]: now - s.since } : s.took;
  if (phase) return useStart.setState({ phase, since: now, took });
  // (a start that compiled nothing, its check had done it: seconds less, kept as that all the same)
  if (ok && Object.keys(took).length) try { localStorage.setItem(`fabelica.start:${s.path ?? ""}`, JSON.stringify(took)); } catch { /* (a convenience) */ }
  useStart.setState({ phase: null, took: {} });
}

export const useStatus = create(() => ({ x: 0, y: 0, net: null as string | null, probe: null as string | null, zoom: 1 }));

// ---------------------------------------------------------------- document

/** The document's file name ("untitled.asc" before its first save). */
export const fileName = (path: string | null | undefined) => path?.split(/[\\/]/).pop() || "untitled.asc";
export const dirOf = (path: string | null) => {
  if (!path) return null;
  const d = path.replace(/[\\/][^\\/]*$/, "");
  if (d === path) return null; // (a bare file name, a new symbol's: no folder yet)
  // a file at a root: "/" and "C:\" (a bare "C:" would be the current directory on that drive)
  return d === "" ? path[0] : /^[a-z]:$/i.test(d) ? `${d}\\` : d;
};
/** The open document's folder as a run takes it: none for one not saved yet (an example opened, `unwritten`). */
export const docDir = () => ((s) => (s.path !== s.unwritten ? dirOf(s.path) : null))(useS.getState());
/** `p` relative to the open schematic's folder when inside it (as LTspice writes includes). */
export const relToDoc = (p: string) => {
  const dir = dirOf(useS.getState().path)?.replace(/[\\/]+$/, ""); // (a root's own separator off)
  if (dir == null) return p;
  // Windows paths compare without case (a dialog may return c:\ for C:\); slashes: portablePaths at commit
  const [d, q] = /^[a-z]:/i.test(dir) ? [dir.toLowerCase(), p.toLowerCase()] : [dir, p];
  return q.startsWith(`${d}/`) || q.startsWith(`${d}\\`) ? p.slice(dir.length + 1) : p;
};

/** Live netlist only if it belongs to the current items (it lags edits by a debounce + IPC). */
export const currentNets = (s: { nets: Netlist | null; netsItems: Item[] | null; items: Item[] }) =>
  s.netsItems === s.items ? s.nets : null;

let netTimer: ReturnType<typeof setTimeout> | undefined;
export function refreshNets() {
  clearTimeout(netTimer);
  if (isSymbolDoc(get().path) || isModelicaDoc(get().path)) return set({ nets: null, netsItems: null }); // (a symbol, a Modelica diagram: no SPICE nets)
  netTimer = setTimeout(async () => {
    const { items, path } = get();
    const nets = await invoke<Netlist>("netlist", { items, dir: dirOf(path) });
    if (get().items === items) set({ nets, netsItems: items });
  }, 120);
}

/** An item as this document takes it: in a symbol a label is a pin (where its name shows, its
 *  number of its own when saved), a wire a line, and there are no parts or directives; in a
 *  schematic a label is a net label (its port kind, a name of one word). `copy`: a copy of a pin
 *  still there, which gets a number of its own (a cut pin pasted keeps its place). */
export function forDoc(it: Item, copy = false): Item | null {
  const symbol = isSymbolDoc(get().path);
  if (symbol && it.t === "sym") return null;
  if (symbol && it.t === "text" && it.directive) return { ...it, directive: false };
  if (symbol && it.t === "wire") return { t: "draw", kind: "LINE", width: "Normal", p: [it.x1, it.y1, it.x2, it.y2] };
  if (it.t === "conn" && !isModelicaDoc(get().path)) return null; // (a Modelica connection: a schematic has no place for it)
  if (it.t !== "flag") return it;
  const extra = (it.extra ?? []).map((l) => l.trimStart())
    .filter((l) => (symbol ? l.startsWith("PIN ") || (l.startsWith("PINATTR ") && !(copy && l.startsWith("PINATTR SpiceOrder "))) : l.startsWith("IOPIN ")));
  if (symbol) return { ...it, extra: pinLine(extra) ? extra : [`PIN ${it.x} ${it.y} NONE 8`, ...extra] };
  // (a pin into a schematic: a net label, named as one)
  const name = it.name.trim().replace(/\s+/g, "_");
  return name ? { ...it, name, extra } : null;
}

/** A symbol's items as it takes them (`forDoc`), whatever put them there (the same objects where
 *  nothing changes). */
const symbolItems = (items: Item[]) =>
  items.flatMap((it) => {
    const x = forDoc(it);
    const same = x === it || (x?.t === "flag" && it.t === "flag" && x.name === it.name && x.extra?.join("\n") === it.extra?.join("\n"));
    return !x ? [] : same ? [it] : [x];
  });

/** Part `inst` moved to `at(r)` from what holds it, in that frame's axes, `r` where it is (`placedAt`):
 *  one edit, undone as any; what went wrong, else null. Of the model as it is then: another edit made
 *  meanwhile, its axes kept. */
export async function movePart(inst: string, at: (r: number[]) => number[]): Promise<string | null> {
  // (a FixedTranslation to put between: its symbol, for its connections' way)
  // (there already, as mostly: no wait, which a look coming meanwhile would take the part's nudge in)
  const probe: Item = { t: "sym", sym: TRANSLATION, x: 0, y: 0, rot: "R0", attrs: {} };
  if (!defOf(get().lib, probe)) await loadSymbols([probe], undefined, { mo: true }).catch(() => {});
  // (nothing edited, for whatever reason, a fault among them: no nudge left waiting for a look that does not come)
  // (this part's nudge, or a drag's: not another part's whose edit's look is coming)
  const none = (why: string | null) => (((n) => n && (n.inst === inst || !n.done) && set({ nudge: null }))(get().nudge), why);
  try {
    const { items, lib } = get(), m = mountOf(items, inst);
    if ("why" in m) return none(m.why);
    const out = placedAt(items, inst, at("by" in m ? m.r : [0, 0, 0]), lib);
    if (typeof out === "string") return none(out);
    // (where it is already, to the micrometre: nothing edited, no look to wait for)
    if (JSON.stringify(out) === JSON.stringify(items)) return none(null);
    commit(out, [out.findIndex((x) => x.t === "sym" && x.attrs.InstName === inst)]);
    return null;
  } catch (e) {
    return none(String(e));
  }
}

/** Where this window's edits go instead of its own document (the 3D view's window of its own: to
 *  its document's window, made of the items it has now, `base`). */
let commitSink: ((base: Item[], items: Item[], sel?: number[]) => void) | null = null;
export const setCommitSink = (f: typeof commitSink) => void (commitSink = f);
export function commit(items: Item[], sel?: number[]) {
  // (here at once too, until the document sends them back: as edited, not as before; made a diagram's
  // as the document makes them, so that the next edit's `base` is the document's)
  if (commitSink) {
    const own = isModelicaDoc(get().path) ? modelicaItems(get().items, items, get().lib) : items;
    // (what is selected, as `commit` keeps it: by itself, or its part's name, among the items made)
    const was = (sel ? sel.map((k) => items[k]) : get().sel.map((k) => get().items[k])).filter(Boolean);
    const ownSel = was.map((x) => own.findIndex((y) => y === x || (x.t === "sym" && y.t === "sym" && x.attrs.InstName === y.attrs.InstName))).filter((k) => k >= 0);
    commitSink(get().items, own, ownSel);
    return void set({ items: own, sel: ownSel });
  }
  const { items: prev, past } = get();
  if (isSymbolDoc(get().path)) {
    // (one place for every way in: placed, pasted, converted, edited)
    const own = symbolItems(items);
    if (own.length !== items.length) sel = [];
    items = own;
  }
  if (get().view === "icon") {
    const own = items.filter((it) => it.t === "draw" || it.t === "sym"); // (an icon: drawings, and its connectors)
    if (own.length !== items.length) sel = []; // (indices moved)
    items = own;
  } else if (isModelicaDoc(get().path)) {
    const own = modelicaItems(prev, items, get().lib);
    // (indices moved, connections gone, a tank's ports fewer: what was selected, still selected)
    if (own.length !== items.length) {
      const was = (sel ? sel.map((k) => items[k]) : get().sel.map((k) => prev[k])).filter(Boolean); // (the old selection: of `prev`)
      sel = was.map((x) => own.findIndex((y) => y === x || (x.t === "sym" && y.t === "sym" && x.attrs.InstName === y.attrs.InstName))).filter((k) => k >= 0);
    }
    items = own;
  }
  set({ items, past: [...past.slice(-199), prev], future: [], dirty: true, stale: true, ...(sel && { sel }) });
  refreshNets();
}

export function undo() {
  const { past, items, future } = get();
  if (!past.length) return;
  set({ items: past[past.length - 1], past: past.slice(0, -1), future: [items, ...future], sel: [], dirty: true, stale: true });
  putBack(past[past.length - 1]);
  refreshNets();
}

export function redo() {
  const { past, items, future } = get();
  if (!future.length) return;
  set({ items: future[0], past: [...past, items], future: future.slice(1), sel: [], dirty: true, stale: true });
  putBack(future[0]);
  refreshNets();
}

/** What an undo or redo puts back outside the diagram (an MCU block's .mcu.json): by the items it
 *  goes with, each thing by its key. */
const outside = new WeakMap<Item[], Map<string, () => void>>();
const putBack = (items: Item[]) => outside.get(items)?.forEach((put) => put());

/** A change outside the diagram (`key`: what it changes) as one of its edits, undone and redone with
 *  them: `before` and `after` put each state back. The diagram itself stays as it is. */
export function outsideEdit(key: string, before: () => void, after: () => void) {
  const { items, past } = get();
  const next = [...items];
  const at = (its: Item[], put: () => void) => outside.set(its, (outside.get(its) ?? new Map()).set(key, put));
  at(items, before);
  at(next, after);
  set({ items: next, past: [...past.slice(-199), items], future: [] });
}

/** The folder whose symbols the library holds (the schematic's: its .asy are listed too), and the
 *  requests in order (each answer replaces the set: one at a time, none superseded unanswered). */
let symDir: string | null | undefined, symQueue: Promise<unknown> = Promise.resolve();
/** `dir`: the schematic's folder when the request runs, unless given (a document being loaded);
 *  `fresh`: a document is being loaded (the current one's symbols are not needed any more). */
export function loadSymbols(items: Item[] = [], dir?: string | null, opts: { force?: boolean; fresh?: boolean; mo?: boolean } = {}) {
  const job = symQueue.catch(() => {}).then(() => loadSymbolsNow(items, dir === undefined ? dirOf(get().path) : dir, opts));
  symQueue = job;
  return job;
}

/** `mo`: for a Modelica diagram (none: the open document's kind; a document being loaded says its own). */
async function loadSymbolsNow(items: Item[], dir: string | null, { force = false, fresh = false, mo = isModelicaDoc(get().path) }) {
  const moved = dir !== symDir || force; // another folder (or other libraries): ask again for all
  const want = (its: Item[]) => its.flatMap((it) => (it.t === "sym" ? [it.sym] : []));
  if (Object.keys(get().lib).length && !moved && want(items).every((n) => get().lib[symKey(n)])) return;
  // the answer replaces ours, and the backend may have dropped symbols it had cached (switched-off
  // libraries): ask for everything in use — the document, its undo history, a diff on show
  const s = get(), names = new Set(want(items));
  const placing = s.tool.k === "place" ? [s.tool.item] : s.tool.k === "paste" ? s.tool.items : []; // parts being placed, too
  // (in the Icon view: the diagram it is the icon of too)
  const stash = s.icon ? [s.icon.stash.items, ...s.icon.stash.past, ...s.icon.stash.future] : [];
  if (!fresh) for (const its of [s.items, ...s.past, ...s.future, s.diff?.items ?? [], placing, ...stash, s.inherited]) for (const it of its) if (it.t === "sym") names.add(it.sym);
  // (a diagram's with its 3D view: the FixedTranslation a part moved there may be put on, there at once, its edit made
  // without a wait)
  if (mo && s.show3d) names.add(TRANSLATION);
  // (a Modelica diagram's names are its classes first, its project's library folders with them)
  // (a library class's copy: its names as it has them, `Interfaces.FluidPort`, looked up inside it)
  // (and its own text but its components and connections: the classes written inside it, which
  // no file has while it is unsaved; the pendulum example's cart and controller)
  const own = items.some((it) => it.t === "raw") ? items : s.items;
  const defs = await invoke<SymbolDef[]>("symbols", { names: [...names], dir, mo, libraries: get().libraries, scope: mo ? moScope(own) : null, text: mo ? own.flatMap((it) => (it.t === "raw" ? [it.line] : [])).join("") : null });
  symDir = dir; // only once answered: a failed request is asked again next time
  set({ lib: Object.fromEntries(defs.map((d) => [d.name, d])) }); // the backend's whole set
}

// (what a Modelica diagram's model inherits: asked again as the text outside its parts and connections
// changes, `extends Base` written or taken out, or the file or its libraries do; its classes' symbols with it)
let inheritedKey = "", inheritedAgain = false;
// (its base edited and saved in another window: asked again as this one comes to the front)
window.addEventListener("focus", () => void ((inheritedAgain = true), useS.setState({})));
useS.subscribe((s, was) => {
  // (not at each of a run's ticks: only as the document, its parts or its libraries change)
  if (!inheritedAgain && s.items === was.items && s.path === was.path && s.libraries === was.libraries) return;
  if (inheritedAgain) (inheritedAgain = false), (inheritedKey = "");
  const raw = isModelicaDoc(s.path) ? s.items.flatMap((it) => (it.t === "raw" ? [it.line] : [])).join("") : "";
  const key = `${s.path}\n${JSON.stringify(s.libraries)}\n${raw}`;
  if (key === inheritedKey) return;
  inheritedKey = key;
  if (!/\bextends\b/.test(raw)) return void (s.inherited.length && set({ inherited: [] }));
  // (another document: the one before's not drawn under it while its own are asked for)
  if (s.path !== was.path && s.inherited.length) set({ inherited: [] });
  void invoke<[string, Item[]][]>("mo_inherited", { items: s.items, dir: dirOf(s.path), libraries: s.libraries }).then((bases) => {
    if (inheritedKey !== key) return;
    // (a base's connector of no placement that the model's own connection draws a line to, a superstate's
    // `enter` and `leave`: at that line's end, where the model has drawn it, not laid out elsewhere)
    const own = get().items;
    const inherited = bases.flatMap(([, its]) => its).map((it) => {
      if (it.t !== "sym" || !it.attrs.Unplaced) return it;
      const n = it.attrs.InstName, c = own.find((x): x is Extract<Item, { t: "conn" }> => x.t === "conn" && (x.a === n || x.b === n) && x.p.length >= 4);
      if (!c) return it;
      const k = c.a === n ? 0 : c.p.length - 2, { Unplaced: _, ...attrs } = it.attrs;
      return { ...it, x: c.p[k], y: c.p[k + 1], attrs };
    });
    set({ inherited });
    if (inherited.length) void loadSymbols(inherited).then(() => {
      // (parts of no placement, a tool's model with no diagram: laid out, their connections routed, to be drawn)
      const free = new Set(inherited.flatMap((it) => (it.t === "sym" && it.attrs.Unplaced ? [it.attrs.InstName ?? ""] : [])));
      if (inheritedKey !== key || !free.size) return;
      const lib = get().lib;
      // (a base drawn but for a few: those few spread, their lines routed; the base's drawing left as it is)
      if (inherited.some((it) => it.t === "sym" && !it.attrs.Unplaced)) {
        const loose = (end: string) => free.has(end.split(".")[0].replace(/\[.*$/, ""));
        return void set({ inherited: autoRoute(spread(inherited), lib, (c) => loose(c.a) || loose(c.b)) });
      }
      set({ inherited: autoRoute(autoPlace(spread(inherited), lib), lib) });
    });
  }).catch(() => void (inheritedKey === key && set({ inherited: [] })));
});

/** Bumped on every document load; in-flight simulations of an older document are discarded. */
let docGen = 0;
/** Labelled nets are auto-plotted once per document and analysis, not every time the list is empty. */
let autoPlotted = new Set<string>();

/** Git status of the open file (none for an unsaved document). */
export async function refreshGit() {
  const path = get().path;
  // (a document in no folder yet: none)
  const git = path && dirOf(path) ? await invoke<GitStatus>("git_status", { path }) : null;
  if (get().path === path) set({ git }); // an older file's status must not land on the new one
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

/** `unwritten`: the path is that of no file yet (its first save asks where). */
export async function loadDoc(items: Item[], path: string | null, unwritten = false) {
  if (get().mo && !get().mo!.done) await invoke("mo_stop", { run: get().mo!.id }).catch(() => {}); // (the document's run ends with it)
  docGen++; // (now: a run that answers while this loads is the old document's)
  // (its project's settings, or none: the coupling last used on this machine; Live mode is a
  // schematic's: a diagram's runs are started)
  set({ mo: null, watch: null, from: null, faceplates: [], forced: {}, linear: { runs: [], inputs: [], outputs: [] }, ...(await readProject(path)), moMode: "design", endless: false, view: "diagram", designView: "diagram", text: null, icon: null, ...(isModelicaDoc(path) && { live: false }) });
  await loadSymbols(items, dirOf(path), { fresh: true, force: true, mo: isModelicaDoc(path) }); // reopening reads edited symbols
  docGen++; // (and again: a run started while this loaded ran the old document)
  autoPlotted = new Set();
  set({ dialog: null, menu: null, tab: null, tabs: {}, shown: null, items, path, unwritten: unwritten ? path : null, parents: path && path === get().path ? get().parents : [], past: [], future: [], sel: [], dirty: false, sim: null, traces: [], stale: false, nets: null, netsItems: null, plot: NO_PLOT, problems: { check: [], lint: [] }, check: { k: "idle" }, reveal: null, panel: get().panel === "op" || (!isModelicaDoc(path) && ["signals", "variables", "problems", "linear", "ident", "learn", "apc", "tests", "requirements"].includes(get().panel ?? "")) ? null : get().panel, diff: null, tool: { k: "select" }, fitToken: get().fitToken + 1, doc: get().doc + 1 });
  refreshNets();
  refreshGit();
}

/** `spice`: LTspice's numbering (a subcircuit X is a U); a diagram's names as they are. */
export function nextInst(items: Item[], prefix: string, spice = true) {
  const p = spice && prefix === "X" ? "U" : prefix;
  const re = new RegExp(`^${p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(\\d+)$`, "i"); // (a Prefix attribute is any text: as text)
  let n = 0;
  for (const it of items) {
    const m = it.t === "sym" ? it.attrs.InstName?.match(re) : null;
    if (m) n = Math.max(n, +m[1]);
  }
  return `${p}${n + 1}`;
}

/** Start placing a symbol (LTspice: R, C, L, D, F2 ...); `value` e.g. a library model name. */
export function placeSymbol(name: string, value?: string) {
  const def = get().lib[symKey(name)];
  if (!def || isSymbolDoc(get().path)) return; // (a symbol holds no parts)
  const attrs: Record<string, string> = { Value: value ?? def.value };
  set({ tool: { k: "place", item: { t: "sym", sym: name, x: 0, y: 0, rot: "R0", attrs } }, sel: [] });
}

/** The library's entry for a new MCU block (Fabelica.Electronics): no class, a dialog that makes
 *  one, `<Name>.mcu.json` and its program beside the diagram, and places it. */
export const NEW_MCU = "Fabelica.Electronics.Pico 2 (new MCU block)";

/** Start placing a Modelica class (its symbol fetched first); named when placed. */
export async function placeMo(name: string) {
  if (name === NEW_MCU) return void set({ dialog: { k: "new-mcu" } });
  const item: Item = { t: "sym", sym: name, x: 0, y: 0, rot: "R0", attrs: {} };
  await loadSymbols([item]);
  usedMo(name);
  set({ tool: { k: "place", item }, sel: [], dialog: null });
}

const RECENT_MO = "fabelica.recentMo";
/** The Modelica classes placed last, newest first (the component library's and the quick search's). */
export function recentMo(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(RECENT_MO) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return []; // (no storage: no list)
  }
}
/** Class `name` placed: first among those placed last. */
export function usedMo(name: string) {
  try {
    localStorage.setItem(RECENT_MO, JSON.stringify(rememberName(recentMo(), name)));
  } catch { /* (no storage: no list) */ }
}

/** Place a part from the library browser (a generated subckt symbol is fetched first). */
export async function placePart(symbol: string, value: string) {
  await loadSymbols([{ t: "sym", sym: symbol, x: 0, y: 0, rot: "R0", attrs: {} }]);
  placeSymbol(symbol, value);
}

// ---------------------------------------------------------------- simulation

const SLOTS = 8;
function freeSlot(traces: Trace[]) {
  const used = new Set(traces.map((t) => t.slot));
  for (let i = 0; i < SLOTS; i++) if (!used.has(i)) return i;
  return traces.length % SLOTS; // ponytail: >8 traces reuse colours; LTspice users rarely plot that many
}

async function fetchTrace(t: Trace): Promise<Trace> {
  const run = get().sim?.run;
  if (!run) return { ...t, data: undefined, error: "no simulation results: run the simulation" };
  const nl = get().sim!.netlist; // (the one the results were computed with)
  const fs = funcsIn(t.expr, nl.text), pre = twoPortIn(fs, nl), expr = powersIn(pre, nl); // (withDefs, its .func step kept)
  const left = funcsLeft(pre, nl.text); // (a parameter .step varies: in a .func, called by the user or another .func, or in the trace)
  if (left) return { ...t, data: undefined, error: left };
  const unknown = POWER_ANY.test(expr); // (P() of whatever: exprUnit's watts, so ours to explain)
  if ((t.power || expr !== pre || unknown) && !powerMode(get().sim)) return { ...t, data: undefined, error: "power: only in .tran and .dc results" };
  // (a .func of the user's named zin is no two-port quantity: asked after the .funcs are written out)
  if (TWO_PORT_CALL.test(expr) || (TWO_PORT_CALL.test(fs) && !run.plot.startsWith("ac")))
    return { ...t, data: undefined, error: "S11(V1), S21(V1), Zin(V1): an .ac result with .net I(R1) V1 (or .net V1: Zin and S11), the circuit terminated as measured: V1 the only AC source, of an amplitude not 0, with an Rser for S11 and S21, R1 the load (S12, S22, Rin=, Rout= are not computed)" };
  if (unknown) {
    const left = POWER_CALL.exec(expr)?.[1];
    return { ...t, data: undefined, error: `${left ? `P(${left}): no such two-pin part. ` : ""}P() is the power of a part with two pins, by its name: P(R1) (its menu's Plot power)` };
  }
  try {
    return { ...t, data: { ...(await invoke<TraceData>("trace", { expr, scale: run.scale, run: run.id })), run: run.id }, error: undefined };
  } catch (e) {
    return { ...t, data: undefined, error: String(e) };
  }
}

/** Clicking the schematic plots (LTspice probing): results with node voltages / device currents.
 *  Noise plots hold spectra only (traces are added by name). */
export const probeMode = (sim: Sim | null) => !!sim?.run && !isOp(sim) && !/^(noise|sens)/.test(sim.run.plot);
/** Power V·I is real power only in time and DC sweeps (in .ac it would be a complex product). */
export const powerMode = (sim: Sim | null) => /^(tran|dc)/.test(sim?.run?.plot ?? "");

/** Results without a scale (.op, .tf, .noise totals, .sens): a value table, nothing to plot or probe. */
export const isOp = (sim: Sim | null) => !!sim?.run && !sim.run.scale;
/** How a result is shown: curves, the s-plane (.pz has no scale but a view of its own), or a table only. */
export const viewOf = (sim: Sim | null): "none" | "plot" | "pz" | "table" => (!sim?.run ? "none" : sim.run.plot.startsWith("pz") ? "pz" : isOp(sim) ? "table" : "plot");
/** Identifies the loaded document; async work checks it before writing results back. */
export const docId = () => docGen;
/** Counts simulation starts: a trace fetched while a run started may belong to either circuit. */
let runSeq = 0;

// ---------------------------------------------------------------- result tabs

/** The analyses of the schematic, one per kind: the result tabs (see `analysisOptions`); parsed
 *  once per items array (the tab bar, the store and the dialogs all ask). */
const analysesCache = new WeakMap<Item[], ReturnType<typeof analysisOptions>>();
export const analysesOf = (items: Item[]) => {
  let o = analysesCache.get(items);
  if (!o) analysesCache.set(items, (o = analysisOptions(items.flatMap((it) => (it.t === "text" ? [it] : [])))));
  return o;
};

/** The tab shown: the chosen one while the schematic still has it, else its active analysis. */
export function currentTab(s: { tab: Analysis | null; items: Item[] }, o = analysesOf(s.items)): Analysis | null {
  if (s.tab && o.some((x) => x.kind === s.tab)) return s.tab;
  // only commented alternatives (LTspice's `;.tran …`): the first of them, so Run has one to run —
  // unless ngspice has an analysis of its own (.pss alone): that runs, under no tab's name
  return (o.find((x) => x.active) ?? (activeLines(s.items, ANY_ANALYSIS) ? undefined : o[0]))?.kind ?? null;
}

/** How many active analysis lines (of `re`) the schematic's directives hold. */
const activeLines = (items: Item[], re: RegExp) =>
  items.reduce((n, it) => n + (it.t === "text" && it.directive ? it.text.split("\n").filter((l) => re.test(l.trim())).length : 0), 0);

/** Index of the text item holding the analysis of `kind` (the active one first). */
export function analysisItem(items: Item[], kind: Analysis | null) {
  const holds = (it: Item) => it.t === "text" && analysisOptions([it]).some((o) => o.kind === kind);
  const active = items.findIndex((it) => it.t === "text" && it.directive && holds(it));
  return active >= 0 ? active : items.findIndex(holds);
}

/** What a run for tab `tab` gets: a chosen tab runs its analysis instead of the schematic's. The
 *  items keep their indices (the netlist's arrays are aligned with them), the analyses are taken
 *  out, the tab's line goes last. Simulation and root locus use it. */
export function simDeck(items: Item[], tab: Analysis | null, opts = analysesOf(items)) {
  // several active analyses (ngspice would run them all and show the last): the shown tab's alone;
  // the schematic's only active analysis runs as it is (the live netlist stays the schematic's)
  // (the form's kinds: an extra .pss beside one .op runs along as written, as before)
  // (none of ngspice's at all: only commented alternatives run the shown one; an active .pss alone
  // runs as written, and is not replaced by an alternative)
  const actives = activeLines(items, ANALYSIS), any = activeLines(items, ANY_ANALYSIS);
  // (a chosen tab whose analysis is gone: the shown one, as currentTab says)
  const kind = tab && opts.some((o) => o.kind === tab) ? tab : actives > 1 || !any ? currentTab({ tab, items }, opts) : null;
  const pick = kind ? opts.find((o) => o.kind === kind) : undefined;
  if (!pick || (pick.active && actives === 1)) return items;
  return [...items.map((it) => (it.t === "text" && it.directive ? { ...it, text: stripAnalyses(it.text) } : it)), { t: "text", x: 0, y: 0, text: pick.line, directive: true } as Item];
}

/** Show another result tab: the shown one is put away, the other's results come back (a tab
 *  that never ran runs now). Not while a simulation runs: its result belongs to the shown tab. */
export async function selectTab(kind: Analysis) {
  await idle(); // a run in progress belongs to the shown tab ("+" during a live run)
  const s = get();
  if (!analysesOf(s.items).some((o) => o.kind === kind)) return; // no such tab: the shown results stay
  if (s.shown === kind) {
    if (s.tab !== kind) set({ tab: kind });
    if (!s.sim) void simulate(); // shown already (an edit made it so) but never run: it runs now
    return;
  }
  set({ tab: kind, ...swapTo(s, kind) });
  if (!get().sim) void simulate();
}

/** `items` without the analysis of `kind` (the active one, or the commented alternative), and the
 *  index of the text it stood in; a text left empty goes. null: none such. */
function withoutAnalysis(items: Item[], kind: Analysis, active: boolean): [Item[], number] | null {
  const k = items.findIndex((it) => it.t === "text" && !!it.directive === active && analysisOptions([it]).some((o) => o.kind === kind));
  const it = items[k];
  if (it?.t !== "text") return null;
  const lines = it.text.split("\n"), li = analysisLineIndex(lines, kind, active);
  const drop = new Set([li, ...continuation(lines, li)]);
  const rest = lines.filter((_, j) => !drop.has(j));
  return [rest.some((l) => l.trim()) ? items.map((x, j) => (j === k ? { ...it, text: rest.join("\n") } : x)) : items.filter((_, j) => j !== k), k];
}

/** "×" on a result tab: its analysis leaves the schematic, the active line and commented ones of
 *  its kind alike (⌘Z brings them back, with the results). The schematic's own analysis closed:
 *  the first alternative left takes its place, so the file still has one to run (also in other
 *  simulators). The last tab stays. */
export function closeTab(kind: Analysis) {
  const { items, running } = get();
  const opts = analysesOf(items), o = opts.find((x) => x.kind === kind);
  if (running || !o || opts.length < 2) return;
  let next = items, at: Extract<Item, { t: "text" }> | null = null, kept = 0;
  for (let cut; (cut = withoutAnalysis(next, kind, true) ?? withoutAnalysis(next, kind, false)); next = cut[0]) {
    const was = next[cut[1]] as Extract<Item, { t: "text" }>;
    if (was.directive && !at) {
      // where the active one stood (below what stays of its text)
      at = was;
      kept = cut[0].length === next.length ? (cut[0][cut[1]] as Extract<Item, { t: "text" }>).text.split("\n").length : 0;
    }
  }
  // the first alternative as written in the file (by line, also within one comment)
  const first = next.flatMap((it) => {
    if (it.t !== "text" || it.directive || !analysisOptions([it]).length) return [];
    const lines = it.text.split("\n"), li = analysisLineIndex(lines, null, false), kind = parseAnalysis(lines[li].trim()).kind;
    return analysisOptions([it]).filter((o) => o.kind === kind);
  })[0];
  // (an active analysis left, also ngspice's own .pss: it runs as it is, none is added beside it)
  if (at && first && !activeLines(next, ANY_ANALYSIS)) {
    const moved = withoutAnalysis(next, first.kind, false);
    if (moved) next = [...moved[0], { t: "text", x: at.x, y: at.y + 32 * kept, text: first.line, directive: true }];
  }
  commit(next, []); // (a text may have gone: indices shift)
}

/** The shown results put away under their tab (if the schematic still has it), `kind`'s back. */
function swapTo(s: State, kind: Analysis | null): Partial<State> {
  const tabs = { ...s.tabs };
  // kept also when its analysis is gone: an undo brings the analysis back, and with it these
  if (s.shown) tabs[s.shown] = { sim: s.sim, traces: s.traces, plot: s.plot, stale: s.stale, at: s.items };
  const next = kind ? tabs[kind] : undefined;
  if (kind) delete tabs[kind];
  const sim = next?.sim ?? null, view = viewOf(sim);
  return {
    tabs, shown: kind, sim, traces: next?.traces ?? [], plot: next?.plot ?? NO_PLOT,
    stale: !sim || next!.stale || next!.at !== s.items, // no results yet: a run is due (live mode runs it)
    panel: view === "table" ? "op" : s.panel === "op" ? null : s.panel,
  };
}

// An edit deleted the shown results' analysis or made it another kind: the tab now shown gets
// its own results (none yet: Run), never the other analysis' under its name.
useS.subscribe((s, prev) => {
  // after an edit, or when a run ends (an edit during it was skipped: its results are filed meanwhile)
  if ((s.items === prev.items && !(prev.running && !s.running)) || s.running) return;
  const opts = analysesOf(s.items), cur = currentTab(s, opts);
  if (cur === s.shown || (!s.shown && !(cur && s.tabs[cur]))) return; // (nothing shown, nothing to bring back)
  const keep = !!s.tab && opts.some((o) => o.kind === s.tab);
  set({ tab: keep ? s.tab : null, ...swapTo(s, cur) });
});

/** A symbol (.asy) is open: drawn on the canvas, nothing to simulate. */
export const isSymbolDoc = (path: string | null) => !!path && /\.asy$/i.test(path);
/** A Modelica diagram (.mo) is open: rumoca simulates it, not ngspice. */
export const isModelicaDoc = (path: string | null) => !!path && /\.mo$/i.test(path);

/** Run the simulation; once more if another window's run took its results before they were read
 *  (all windows share the one ngspice, which holds the latest run's results only). */
export async function simulate() {
  if (await runOnce()) await runOnce();
}
/** [simulate] with what the run is given beside the diagram (a counterexample's run). */
export async function simulateWith(given: Given) {
  if (await runOnce(given)) await runOnce(given);
}

/** What a run is given beside the diagram (a counterexample's run, the Requirements tab): inputs by
 *  expressions of time, parameters' values, the end it runs to in its StopTime's place. */
export type Given = { inputs: [string, string][]; params: [string, number][]; stop: number | null };

/** One run; true: its results were gone before its traces were read. */
async function runOnce(given?: Given): Promise<boolean> {
  if (get().running || isSymbolDoc(get().path)) return false;
  const mo = isModelicaDoc(get().path); // (rumoca runs it: a time plot of its variables)
  if (mo && get().mo && !get().mo!.done) return false; // (under way: stopped first; its mode as it is)
  if (mo && get().view !== "diagram") await setView("diagram"); // (what was typed or drawn runs; a schematic's netlist view stays)
  // (Run while drawing: a run to look into, at the pace chosen while drawing)
  if (mo && get().moMode === "design") ((pace) => (setMoMode("simulate"), set({ pace })))(get().pace);
  const { items, path, tab } = get();
  const opts = analysesOf(items), deck = simDeck(items, tab, opts), shown = currentTab(get(), opts); // the tab these results are for
  const gen = docGen;
  runSeq++;
  set({ running: true });
  let gone = false;
  moStarting = mo ? gen : -1;
  moHalted = false;
  if (mo) useStart.setState({ phase: "wait", since: Date.now(), started: Date.now(), took: {}, path });
  let started = false;
  // (the couplings are Real time's, where they are set; each on or off, side by side; a counterexample's
  // run none: its inputs are its own, not a PLC's)
  const c = get().coupling, rt = get().moMode === "realtime" && !given, on = { server: rt && c.server, client: rt && c.client, profinet: rt && c.profinet, mqtt: rt && !!c.mqtt };
  try {
    const sim = mo ? await invoke<Sim>("simulate_mo", { items, dir: dirOf(path), libraries: get().libraries, pace: get().pace, endless: get().endless && !(given && get().moMode !== "realtime"), opcua: on.server ? c.port : null, client: on.client ? [c.url, c.template] : null, profinet: on.profinet ? c.pn?.trim() ?? "" : null, nodes: c.nodes ?? null, channels: c.channels ?? null, login: c.user ? [c.user, c.password ?? ""] : null, secure: !!c.secure, serverLogin: c.serverUser ? [c.serverUser, c.serverPassword ?? ""] : null, serverSecure: !!c.serverSecure, from: given ? null : get().snapshots[get().from ?? -1]?.snap ?? null, host: get().coupling.host?.trim() || null, mqtt: on.mqtt ? { url: c.broker ?? "", user: c.mqttUser ?? "", password: c.mqttPassword ?? "", client_id: c.clientId ?? "", status: c.statusTopic ?? "" } : null, given: given ?? null }) : await invoke<Sim>("simulate", { items: deck, dir: dirOf(path) });
    started = mo && !!sim.run;
    if (gen !== docGen) {
      if (mo && sim.run) void invoke("mo_stop", { run: sim.run.id }).catch(() => {}); // (its document is gone: its run too)
      return false; // another document was opened meanwhile
    }
    if (mo && sim.run && moHalted) await invoke("mo_stop", { run: sim.run.id }).catch(() => {}); // (halted while it compiled: stopped as it starts)
    // (its ticks may have come before this answer: kept if they are this run's, an error they told too)
    const early = mo && sim.run && get().mo?.id === sim.run.id ? get().mo!.error : null;
    if (mo && sim.run && moEarlyLog.id === sim.run.id) sim.log = [...sim.log, ...moEarlyLog.lines];
    moEarlyLog = { id: -1, lines: [] };
    if (early) sim.log = [...sim.log, early];
    if (mo && (early || sim.log.some((l) => l.startsWith("error:")))) set({ panel: "log" }); // (the OPC UA port taken, say)
    if (mo && sim.notice) void message(sim.notice, { title: "Recipe left out" }); // (the run goes on meanwhile)
    else if (mo && sim.signals?.length && (get().pace > 0 || get().endless)) set({ panel: "signals" });
    // (a run to look into: its variables are in the model tree on the left, the bottom panel stays as it is)
    if (mo && sim.run && get().mo?.id !== sim.run.id) set({ mo: { id: sim.run.id, t: 0, values: [], done: false, paused: false, overruns: 0 }, forced: {} });
    // edited next to the schematic: reloaded for the folder current when the request runs (a
    // document loaded meanwhile must not get the old folder back)
    if (sim.symbols) void loadSymbols(get().items, undefined, { force: true }).catch(() => {});
    const changed = get().items !== items; // edited while ngspice ran: results are already stale
    const op = isOp(sim);
    const newKind = !!sim.run && plotKind(sim) !== get().plot.kind;
    set({
      // the live netlist only from a run of the schematic as it is (a tab's run swaps its analysis)
      sim, shown, stale: changed, ...(!changed && deck === items && !mo && { nets: sim.netlist, netsItems: items }),
      // another analysis: fresh zoom/cursors, and old-kind data never drawn on the new axes
      ...(newKind && { plot: { ...NO_PLOT, kind: plotKind(sim) }, traces: get().traces.map((t) => ({ ...t, data: undefined })) }),
      panel: !sim.run || sim.run.aborted ? "log" : op ? "op" : get().panel === "op" && !sim.run.op.length ? null : get().panel,
    });
    if (sim.run && !op) {
      // merge by expr: traces added/removed while refetching must survive
      const fresh = await Promise.all(get().traces.map(fetchTrace));
      // (only the data: a trace's other settings, e.g. its axis, may have changed meanwhile)
      if (gen === docGen) set({ traces: get().traces.map((t) => { const f = fresh.find((x) => x.expr === t.expr); return f ? { ...t, data: f.data, error: f.error } : t; }) }), moCatchUp();
    }
    // first plottable run of a document: plot the labelled nets so there is something to look at
    // (.sens plots hold no nodes: they do not use up this one-time auto-plot)
    if (sim.run && !op && !sim.run.plot.startsWith("sens") && !autoPlotted.has(plotKind(sim)) && gen === docGen) {
      autoPlotted.add(plotKind(sim));
      const nets = new Set(items.flatMap((it, i) => (it.t === "flag" ? [sim.netlist.nets[i]?.[0]] : [])));
      if (get().traces.length) { /* the user already plotted something */ }
      else if (mo) for (const s of (sim.signals ?? []).filter((s) => !s.input && !s.node).slice(0, 6)) await addTraceNow(s.name, s.name, sim.units?.[s.name] ?? ""); // what the plant reports (a PEA's MTP attributes not)
      else if (sim.run.plot.startsWith("noise")) await addTraceNow("onoise", "onoise_spectrum", "V/√Hz"); // .noise v(...): volts
      else {
        // (a .step run: fewer, each is a family of curves)
        for (const n of [...nets].filter((n) => n && n !== "0").slice(0, sim.run.steps?.length ? 3 : 6)) await addTraceNow(`V(${n})`, vexpr(n), "V");
        // DC rails (vcc ...) would squash the signals on a shared axis: drop flat ones if any trace varies
        // (a loop: spreading 70k samples of a stepped trace into Math.min overflows the stack; gaps skipped)
        const flat = (t: Trace) => {
          if (!t.data) return false; // (failed: kept, so the check below sees it)
          let lo = Infinity, hi = -Infinity;
          for (const y of t.data?.re ?? []) if (y != null) (lo = Math.min(lo, y)), (hi = Math.max(hi, y));
          return hi - lo <= 1e-6 * Math.max(Math.abs(hi), Math.abs(lo), 1e-9);
        };
        const ts = get().traces;
        if (ts.some((t) => !flat(t))) set({ traces: ts.filter((t) => !flat(t)).slice(0, 4) });
      }
    }
    // (its traces, the auto-plotted too, failed for another window's run since: run once more)
    if (sim.run && !op && gen === docGen && !mo) gone = get().traces.some((t) => t.error) && (await invoke<number>("run_id")) !== sim.run.id;
  } catch (e) {
    // stale cleared so live mode does not retry a hard failure every 350 ms
    if (gen === docGen) set({ shown, sim: { netlist: get().nets ?? { text: "", nets: [], insts: [], probes: [], pin_currents: [], sheets: [], warnings: [] }, simulated: "", run: null, log: [`error: ${e}`], sweepable: [] }, panel: "log", stale: false });
  } finally {
    // (another start of this window's meanwhile: its own phases go on; another document meanwhile:
    // its phases were told to no one from then on, the times are none to keep)
    if (mo && moStarting === gen) startPhase(null, started && gen === docGen);
    moStarting = -1;
    set({ running: false });
  }
  return gone && gen === docGen;
}

export const idle = () =>
  new Promise<void>((resolve) => {
    if (!get().running) return resolve();
    const off = useS.subscribe((s) => !s.running && (off(), resolve()));
  });

/** Add a trace once no simulation is in flight (so it is evaluated against the final plot). */
export async function addTrace(label: string, expr: string, unit: string) {
  await idle();
  await addTraceNow(label, expr, unit);
}

async function addTraceNow(label: string, expr: string, unit: string, power = false) {
  const { traces, sim } = get();
  // (ngspice reads names in any case: P(R1) and p(r1) are one trace; Modelica's tank.T and tank.t are two)
  const same = (a: string, b: string) => (isModelicaDoc(get().path) ? a === b : a.toLowerCase() === b.toLowerCase());
  if (!sim?.run || isOp(sim) || traces.some((t) => same(t.expr, expr))) return;
  const gen = docGen;
  // a result tab brought back may hold a run ngspice no longer has (another tab or a root locus ran
  // since): run it again first (not from inside a run, e.g. simulate's auto-plot)
  if (!get().running && get().sim?.run && !isModelicaDoc(get().path) && get().sim!.run!.id !== (await invoke<number>("run_id"))) await simulate();
  let seq: number, t: Trace;
  do {
    seq = runSeq;
    t = await fetchTrace({ label, expr, unit, slot: 0, power: power || undefined });
    if (seq !== runSeq) await idle(); // a run started meanwhile: evaluate again on its result
  } while (seq !== runSeq);
  if (gen !== docGen || !get().sim?.run || isOp(get().sim)) return;
  const rest = get().traces.filter((x) => !same(x.expr, expr));
  set({ traces: [...rest, { ...t, slot: freeSlot(rest) }] }); // slot picked at insert time: concurrent adds differ
  moCatchUp();
}

export const removeTrace = (expr: string) => set({ traces: get().traces.filter((t) => t.expr !== expr) });
/** A trace onto its pane's right axis (own scale) or back to the left one. */
export const setTraceRight = (expr: string, right: boolean) => set({ traces: get().traces.map((t) => (t.expr === expr ? { ...t, right: right || undefined } : t)) });
/** Draw the trace in the pane of `unit` (on its right axis, its own unit there); undefined: its own pane. */
export const setTracePane = (expr: string, unit: string | undefined) => set({ traces: get().traces.map((t) => (t.expr === expr ? { ...t, pane: unit } : t)) });

/** Whether clicking `target` while probing can plot something (also picks the probe cursor). */
/** Whether `target` is something a probe can plot (structure only; see `probeMode` for the results). */
export function canProbe(target: Item | undefined, pin?: number) {
  const s = get();
  if (!target) return false;
  const nets = currentNets(s), i = s.items.indexOf(target);
  const net = nets?.nets[i]?.[0];
  const ground = net === "0" || (target.t === "flag" && /^(0|gnd)$/i.test(target.name));
  // parts: the backend says which have a current probe; without a fresh netlist, any known symbol
  // (without one: a subcircuit of more than two pins has currents per pin only)
  const def = target.t === "sym" ? defOf(s.lib, target) : undefined;
  const part = target.t === "sym" && (nets ? !!partCurrent(nets, i, pin) : !!def && (pin != null || !(prefixOf(target, def) === "X" && def.pins.length > 2)));
  return (isNet(target) && !ground) || part;
}

/** `expr` with the netlist's `.func`s and its `.net` (S11(V1) …) written out (geom's funcsIn, twoPortIn). */
const withDefs = (expr: string, nl: Netlist) => twoPortIn(funcsIn(expr, nl.text), nl);
/** `expr` as ngspice reads it, by the netlist the results were computed with (see powersIn too). */
export const ngspiceExpr = (expr: string, nl = get().sim?.netlist) => (nl ? powersIn(withDefs(expr, nl), nl) : expr);

/** A two-pin part's power by the name of its current: I(D1) -> P(D1). */
export const powerName = (current: string) => current.replace(/^I/, "P");


/** LTspice probe: wire/label -> V(net), part -> current. Re-runs first if the results are stale,
 *  so net names always come from the netlist the results were computed with. `ref`: the black
 *  probe of a differential one (another wire/label), V(net,ref); on ground or the same net: V(net). */
export async function probe(target: Item, power = false, pin?: number, ref?: Item) {
  // only things that can be plotted are worth a re-simulation (ground: as a differential probe's
  // red end, its black one elsewhere; nets not known yet after an edit: the re-run tells)
  if (!canProbe(target, pin) && !(ref && ref !== target && canProbe(ref))) return;
  await idle();
  if (get().stale) await simulate();
  const { sim, items, stale } = get();
  const i = items.indexOf(target); // edits during the await may have shifted indices
  if (!sim?.run || !probeMode(sim) || stale || i < 0) return; // e.g. the re-run turned out to be .noise
  if (target.t === "sym" && power) {
    if (!powerMode(sim)) return;
    // LTspice's power probe, as P(R1) where that names it back (rewired, it follows the part; the
    // same P(R1) typed is the same trace), else as the product (Px(U1:A) is no expression)
    const name = powerName(partCurrent(sim.netlist, i)), p = powerExpr(sim.netlist, i);
    if (p) await addTraceNow(name, POWER_CALL.exec(name)?.[0] === name ? name : p, "W", true);
  } else if (target.t === "sym") {
    const cur = partCurrent(sim.netlist, i, pin); // (also the expression: the backend reads the name)
    if (cur) await addTraceNow(cur, cur, "A");
  } else {
    const net = sim.netlist.nets[i]?.[0], j = ref ? items.indexOf(ref) : -1;
    const to = j >= 0 ? sim.netlist.nets[j]?.[0] : undefined;
    if (!net || (ref && j < 0)) return;
    if (to && to !== "0" && to !== net) await addTraceNow(`V(${net},${to})`, `${vexpr(net)}-${vexpr(to)}`, "V"); // (from ground: V(0,b))
    else if (net !== "0") await addTraceNow(`V(${net})`, vexpr(net), "V");
  }
}

// ---------------------------------------------------------------- a Modelica run under way

let moFetch = 0, moBusy = false;
/** The document generation this window is starting a run for (its ticks may come before its id). */
let moStarting = -1;
/** A Modelica run that ended while traces were fetched: what it added after their fetch, fetched
 *  on (its last tick's refetch did not have them, or had them older). */
function moCatchUp() {
  const m = get().mo;
  if (!m?.done || get().sim?.run?.id !== m.id) return;
  void (async () => {
    while (moBusy) await new Promise((r) => setTimeout(r, 10));
    await moRefetch(m.id);
  })();
}
/** Halt pressed while the run being started compiles (rumoca's compile cannot be cut short). */
let moHalted = false;
export const moHalt = () => void (moHalted = true);
/** The traces' data as the run has it now (while it goes: at most four times a second; what it
 *  added since, where a trace has this run's data already). */
/** The traces' values fetched anew for the run on show (a plot window's, given its traces). */
export async function refetchTraces() {
  const traces = await Promise.all(get().traces.map((t) => fetchTrace(t)));
  set({ traces });
}
/** What a document's plot window shows: its run and traces (their values it fetches itself). */
export type PlotState = { sim: State["sim"]; mo: State["mo"]; traces: Trace[] };
/** This document's plot is in a window of its own: sent what it shows (and again on each change). */
export function sendPlotState(to: string) {
  const s = get();
  void emitTo(to, "plot:state", { sim: s.sim, mo: s.mo, traces: s.traces.map((t) => ({ ...t, data: undefined })) } satisfies PlotState);
}

async function moRefetch(id: number) {
  if (moBusy) return;
  moBusy = true;
  try {
    const fresh = await Promise.all(get().traces.map(async (t): Promise<Trace> => {
      const d = t.data;
      if (d?.run !== id || t.error) return fetchTrace(t);
      try {
        const more = await invoke<TraceData>("trace", { expr: t.expr, scale: "time", run: id, after: d.x[d.x.length - 1] ?? null });
        // (new arrays: the plot keeps what it derives by theirs)
        // ponytail: the history copied four times a second; chunks when runs last days
        return { ...t, data: { ...d, x: d.x.concat(more.x), re: d.re.concat(more.re) } };
      } catch {
        return t; // (the run's record gone, another window's run in its place: what it has stays)
      }
    }));
    if (get().sim?.run?.id === id) set({ traces: get().traces.map((t) => { const f = fresh.find((x) => x.expr === t.expr); return f ? { ...t, data: f.data, error: f.error } : t; }) });
  } finally {
    moBusy = false;
  }
}
/** What a run's MCU blocks said in its ticks before its start was answered (`sim.run` not yet set). */
let moEarlyLog: { id: number; lines: string[] } = { id: -1, lines: [] };
// (this window's runs: the core tells the window that started one)
void getCurrentWebviewWindow().listen<{ id: number; t: number | null; values: number[]; done: boolean; error: string | null; overruns: number; log?: string[] }>("mo:tick", ({ payload: k }) => {
  const s = get(), same = s.mo?.id === k.id;
  // (the run on show, or a newer one being started for this document: not an older run's, nor
  // that of a document left meanwhile)
  if (!same && !(moStarting === docGen && (!s.mo || s.mo.id < k.id))) return;
  // (a run that broke off says no time or values: the last ones stay)
  const { log, ...tick } = k;
  set({ mo: { ...tick, t: k.t ?? (same ? s.mo!.t : 0), values: k.values.length || !same ? k.values : s.mo!.values, paused: same ? s.mo!.paused && !k.done : false } });
  // (what its MCU blocks' chips said: their UART, a MicroPython program's prints and errors; a run
  // being started, its start not yet answered: kept until it is)
  if (log?.length && s.sim?.run?.id === k.id) set({ sim: { ...get().sim!, log: [...get().sim!.log, ...log] } });
  else if (log?.length) moEarlyLog = moEarlyLog.id === k.id ? { id: k.id, lines: [...moEarlyLog.lines, ...log] } : { id: k.id, lines: log };
  if (k.error && s.sim?.run?.id === k.id) set({ sim: { ...get().sim!, log: [...get().sim!.log, k.error] }, panel: "log" });
  const now = Date.now();
  if (k.done || now - moFetch > 250) (moFetch = now), void (async () => { if (k.done) while (moBusy) await new Promise((r) => setTimeout(r, 10)); await moRefetch(k.id); })();
}).catch(() => {});

// (what this window's start is doing: only while one is under way for the document on show)
void getCurrentWebviewWindow().listen<string>("mo:phase", ({ payload }) => {
  if (moStarting === docGen && useStart.getState().phase) startPhase(payload);
}).catch(() => {});

void getCurrentWebviewWindow().listen<string>("mo:log", ({ payload }) => {
  const s = get();
  if (s.sim && s.mo && !s.mo.done) set({ sim: { ...s.sim, log: [...s.sim.log, payload] }, ...(payload.startsWith("error:") && { panel: "log" as const }) });
}).catch(() => {});

/** A component's faceplate, open over the diagram in Real time (open: brought to the top). */
export const openFaceplate = (inst: string) => set({ faceplates: [...get().faceplates.filter((f) => f !== inst), inst] });
export const closeFaceplate = (inst: string) => set({ faceplates: get().faceplates.filter((f) => f !== inst) });

/** The run this window's diagram shows: its own, else the one it watches (Open instance), whose names
 *  are its parts' under `shownPrefix`; and whether to ask for its values as it goes (a watched run's
 *  pauses and end are not told here: asked as if it went). */
export const shownRun = (s: State) => (s.mo ? (s.mo.id === s.sim?.run?.id ? s.mo.id : null) : s.watch?.run ?? null);
export const shownPrefix = (s: State) => (s.mo ? "" : s.watch?.prefix ?? "");
export const shownGoing = (s: State) => (s.mo ? !s.mo.done && !s.mo.paused : s.watch?.run != null);

/** A copy's origin (Open class of a class that shares its file, `Stations.A5` of Stations.mo): the file
 *  it is saved into (none: a library built in), the project it was opened from. None: no copy. */
const originOf = (path: string | null) => invoke<{ file: string | null; project: string | null } | null>("mo_origin", { path: path ?? "" }).catch(() => null);
/** The folder a document's classes are looked up in: its own, a copy's the project it was opened from. */
const classDir = async (path: string | null) => (await originOf(path))?.project ?? dirOf(path);

/** Open instance (Real time): component `inst`'s class `sym` in a window of its own, with the values
 *  inside it of the run shown here (its window's next runs too); open already: that window shows them
 *  from now on. A class not drawn in the diagram's folder (a library's): its faceplate here. A class of
 *  a file of the folder's that holds others too: its copy, as Open class opens it. */
export async function openInstance(inst: string, sym: string) {
  const s = get(), dir = await classDir(s.path);
  const path = await invoke<string | null>("mo_class_file", { name: sym, dir, libraries: s.libraries, scope: moScope(s.items) }).catch(() => null);
  const home = path && ((await originOf(path))?.file ?? path);
  if (!path || !home || !dir || path === s.path || !isModelicaDoc(path) || !home.startsWith(dir) || !/[\\/]/.test(home[dir.length] ?? "")) return openFaceplate(inst);
  const own = !s.watch || !!s.mo, watch: NonNullable<State["watch"]> = { run: shownRun(s), prefix: `${shownPrefix(s)}${inst}.`, from: own ? getCurrentWebviewWindow().label : s.watch!.from };
  const there = await invoke<string | null>("doc_window", { path, focus: true, claim: false }).catch(() => null);
  if (there) return void emitTo(there, "mo:watch", watch).catch(() => {});
  await invoke("new_window", { args: [path, "--watch", JSON.stringify(watch)] });
}
/** This window shows `watch`'s values (Open instance), in Real time's look. */
export function watchRun(watch: State["watch"]) {
  set({ watch });
  if (watch) setMoMode("realtime");
}
void getCurrentWebviewWindow().listen<State["watch"]>("mo:watch", ({ payload }) => watchRun(payload)).catch(() => {});
// (the watched window's next run: shown from its start; this window's own runs: told to its watchers)
void getCurrentWebviewWindow().listen<{ from: string; run: number }>("mo:run-of", ({ payload: p }) => {
  const w = get().watch;
  if (w && w.from === p.from && w.run !== p.run) set({ watch: { ...w, run: p.run } });
}).catch(() => {});
useS.subscribe((s, was) => void (s.mo && s.mo.id !== was.mo?.id && emit("mo:run-of", { from: getCurrentWebviewWindow().label, run: s.mo.id }).catch(() => {})));

/** A class's model in a window of its own: a diagram of the folder to edit,
 *  a library's file as text. Open already: that window comes forward. */
export async function openClass(name: string) {
  const path = await invoke<string | null>("mo_class_file", { name, dir: await classDir(get().path), libraries: get().libraries, scope: moScope(get().items) });
  if (!path) return void message(`${name}: no file of it found (a class of the MSL or a library is opened by its package's file)`, { title: "fabelica" });
  // (an MCU block: its program or its .mcu.json, in the editor, VS Code)
  if (/\.(py|mcu\.json)$/i.test(path)) return void invoke("open_source", { path, line: 1 }).catch((e) => void message(String(e), { title: "fabelica" }));
  if (await invoke<string | null>("doc_window", { path, focus: true, claim: false }).catch(() => null)) return;
  await invoke("new_window", { args: [path] });
}

/** A run's time as h:mm:ss.s (rounded once: 59.97 s is 0:01:00.0, not 0:00:60.0). */
export const clock = (t: number) => {
  const d = Math.round(t * 10);
  return `${Math.floor(d / 36000)}:${String(Math.floor(d / 600) % 60).padStart(2, "0")}:${((d % 600) / 10).toFixed(1).padStart(4, "0")}`;
};

/** The latest run's state now, kept as a snapshot named by its time. */
export async function moSnapshot() {
  const run = get().mo?.id;
  // (its MCU blocks' chips too, fabelica#18: their states beside the diagram, a written one's; an unwritten
  // one's, whose snapshots its folder's fabelica.json does not name, in the app's own folder)
  const snap = run == null ? null : await invoke<State["snapshots"][number]["snap"] | null>("mo_snapshot", { run, dir: get().path !== get().unwritten ? dirOf(get().path) : null });
  if (!snap || get().mo?.id !== run) return;
  const name = clock(snap.t);
  set({ snapshots: [...get().snapshots, { name: `Snapshot ${name}`, snap }] });
  saveProject("snapshots");
}

/** The Text view's edits, or the Icon view's drawing, taken into the diagram: the document is
 *  its diagram's items again (the view stays the Text view; the Icon view is left). */
export async function applyView() {
  const { text, items, view } = get();
  if (view === "icon") return setView("diagram");
  if (text == null) return;
  if (text !== (await invoke<string>("mo_text", { items }).catch(() => null))) {
    // (the symbols of classes the text places first, before the diagram takes them: else one an
    // LTspice symbol's name stands for would be taken for a pasted LTspice part and dropped)
    const next = await invoke<Item[]>("mo_parse", { text });
    await loadSymbols(next, undefined, { mo: true }).catch(() => {});
    commit(next, []); // (parsed anew: the selection's indices are other items now)
  }
}
/** Create subsystem: the diagram's parts `insts` made the model `name` of their own, written beside the
 *  diagram (`name`.mo, its lines routed), one part of it in their place, its connections routed (⌘Z takes
 *  the diagram back; the new model's file stays). `superstate`: a sequence's part, a SuperStep (#22). */
export async function createSubsystem(insts: string[], name: string, superstate = false) {
  const s = get(), dir = dirOf(s.path);
  if (!s.path || !dir) throw new Error(`save the diagram first: the ${superstate ? "superstate" : "subsystem"} is written beside it`);
  const text = await invoke<string>("mo_text", { items: s.items });
  const [outer, model] = await invoke<[string, string]>("mo_subsystem", { text, insts, name, dir, libraries: s.libraries, superstate });
  const inner = await invoke<Item[]>("mo_parse", { text: model });
  await loadSymbols(inner, dir, { mo: true });
  await invoke("save_asc", { path: `${dir}/${name}.mo`, items: autoRoute(inner, get().lib) });
  const items = await invoke<Item[]>("mo_parse", { text: outer });
  await loadSymbols(items, dir, { mo: true, force: true });
  const sub = items.find((it) => it.t === "sym" && it.sym === name), inst = sub?.t === "sym" ? sub.attrs.InstName ?? "" : "";
  commit(autoRoute(items, get().lib, (c) => [c.a, c.b].some((r) => r.startsWith(`${inst}.`))), []);
}
/** Export code: the diagram's controllers and logic as C, Structured Text, PLCopen XML or a native MicroPython module (rumoca's GALEC), a
 *  cycle of `cycle` seconds, into a folder chosen (beside the diagram at first); the files written. */
export async function exportCode(target: "c" | "st" | "plcopen" | "mpy", cycle: number, out: string, compiler?: string) {
  await applyView(); // (the Text view's edits, the Icon view's drawing: the diagram)
  const s = get();
  const text = await invoke<string>("mo_text", { items: s.items });
  return invoke<[string[], string | null]>("mo_export_code", { text, dir: s.path ? dirOf(s.path) : null, libraries: s.libraries, target, cycle, out, compiler: compiler ?? null });
}
/** The diagram as an FMU of FMI `fmi` (2 or 3) into a folder: for co-simulation and model exchange, with a binary
 *  for this computer where a C compiler is found; the file written and a note (the binary, or why not). */
export async function exportFmu(fmi: "2" | "3", out: string) {
  await applyView();
  const s = get();
  const text = await invoke<string>("mo_text", { items: s.items });
  return invoke<[string[], string | null]>("mo_export_fmu", { text, dir: s.path ? dirOf(s.path) : null, libraries: s.libraries, fmi, out });
}
/** The diagram's recipe (its sequence of ServiceSteps) as BatchML into a folder; the files written. */
export async function exportBatchml(out: string) {
  await applyView();
  const s = get();
  const text = await invoke<string>("mo_text", { items: s.items });
  return invoke<string[]>("mo_export_batchml", { text, dir: s.path ? dirOf(s.path) : null, libraries: s.libraries, out });
}
/** The diagram's MTP (its blocks of Fabelica.Automation.MTP: a process equipment assembly) into a folder: the
 *  POL pointed at `endpoint`'s OPC UA server, `namespace`, each attribute's node by `ids`; the files written. */
export async function exportMtp(endpoint: string, namespace: string, ids: string, out: string) {
  await applyView();
  const s = get();
  const text = await invoke<string>("mo_text", { items: s.items });
  return invoke<[string[], string | null]>("mo_export_mtp", { text, dir: s.path ? dirOf(s.path) : null, libraries: s.libraries, endpoint, namespace, ids, out });
}
/** A view that could not be made: said in the log (a run's results and its run stay). */
const failed = (e: unknown) => {
  const sim = get().sim;
  set({ sim: sim ? { ...sim, log: [...sim.log, `error: ${e}`] } : { netlist: { text: "", nets: [], insts: [], probes: [], pin_currents: [], sheets: [], warnings: [] }, simulated: "", run: null, log: [String(e)], sweepable: [] }, panel: "log" });
  return null;
};
const drawKey = (it: Item) => (it.t === "draw" ? `${it.kind} ${it.p.join(" ")} ${it.src ?? ""}` : "");
/** The diagram with its icon as drawn now in the Icon view (`now`), and whether that changed it:
 *  kept graphics as they were written (in their order), new and changed ones after them; all as
 *  they were, the diagram as it was (its text untouched, not even re-joined). */
export async function withIcon(icon: NonNullable<State["icon"]>, now: Item[]): Promise<{ items: Item[]; changed: boolean }> {
  const drawn = now.filter((it) => it.t === "draw"), left = new Map<string, number>();
  drawn.forEach((it) => left.set(drawKey(it), (left.get(drawKey(it)) ?? 0) + 1));
  const kept = icon.shapes.flatMap(([src, it]): [string | null, Item | null][] => {
    if (!it) return [[src, null]];
    const k = drawKey({ ...it, src } as Item), n = left.get(k) ?? 0;
    return n ? (left.set(k, n - 1), [[src, null]]) : []; // (gone or changed, its points or its properties: not written as it was)
  });
  const fresh = drawn.filter((it) => ((n) => (n ? (left.set(drawKey(it), n - 1), true) : false))(left.get(drawKey(it)) ?? 0));
  // (its connectors: where they are now, if one moved, turned or was mirrored)
  const port = (it: Item) => (it.t === "sym" ? `${it.attrs.InstName} ${it.x} ${it.y} ${it.rot} ${it.attrs.MoScale ?? ""}` : "");
  const ports = now.filter((it) => it.t === "sym"), was = new Set(icon.ports.map(port));
  const moved = ports.some((it) => !was.has(port(it)));
  if (!fresh.length && kept.length === icon.shapes.length && !moved) return { items: icon.stash.items, changed: false };
  // (a moved graphic as it was written, at its new place: its colors and line kept)
  const text = await invoke<string>("mo_set_icon", { text: icon.text, graphics: [...kept.map(([src]) => [src, null, null]), ...fresh.map((it) => [null, it, it.t === "draw" ? it.src ?? null : null])], ports: moved ? ports : null });
  return text === icon.text ? { items: icon.stash.items, changed: false } : { items: await invoke<Item[]>("mo_parse", { text }), changed: true };
}
/** Look at the document as its diagram, its text, or (a Modelica model) its icon. */
export async function setView(view: State["view"]) {
  const s = get();
  if (view === s.view) return;
  if (s.view === "text") await applyView();
  if (s.view === "icon" && s.icon) {
    const { items, changed } = await withIcon(s.icon, get().items).catch((e) => (failed(e), { items: s.icon!.stash.items, changed: false }));
    set({ items, past: changed ? [...s.icon.stash.past.slice(-199), s.icon.stash.items] : s.icon.stash.past, future: changed ? [] : s.icon.stash.future, icon: null, view: "diagram", sel: [], ...(changed && { dirty: true, stale: true }) });
  }
  const mo = isModelicaDoc(s.path);
  if (view === "text" && mo) {
    const text = await invoke<string>("mo_text", { items: get().items }).catch(failed);
    if (text == null) return;
    set({ view, text, tool: { k: "select" }, sel: [] });
  } else if (view === "icon" && mo) {
    const { items, past, future } = get();
    const text = await invoke<string>("mo_text", { items }).catch(failed);
    const doc = text == null ? null : await invoke<NonNullable<State["icon"]>>("mo_icon", { text, dir: dirOf(s.path), libraries: s.libraries }).catch(failed);
    if (text == null || !doc) return;
    set({ view, text: null, icon: { ...doc, text, stash: { items, past, future } }, items: [...doc.shapes.flatMap(([src, it, mo]) => (it?.t === "draw" ? [{ ...it, src, ...(mo && { mo }) }] : [])), ...doc.ports], past: [], future: [], tool: { k: "select" }, sel: [], fitToken: get().fitToken + 1 });
    void loadSymbols(doc.ports); // (the connectors' own looks)
  } else set({ view: view === "icon" ? "diagram" : view, text: null, tool: { k: "select" }, sel: [] });
}

/** Switch a Modelica diagram's mode: what its runs are (to the StopTime as fast as it computes;
 *  or until stopped, in real time unless paced otherwise) and which panel is at hand. */
export function setMoMode(moMode: State["moMode"]) {
  const s = get();
  if (moMode === s.moMode) return;
  // (Simulate and Real time show the diagram; Design's own view, the Text view say, is kept
  // and given back when Design comes back)
  if (s.moMode === "design") set({ designView: s.view });
  if (s.view !== "diagram") void setView("diagram");
  if (moMode === "design" && s.designView !== "diagram") {
    const back = s.designView;
    // (after the mode is set: setView asks for Design's)
    queueMicrotask(() => void (get().moMode === "design" && setView(back)));
  }
  // (the next run is the mode's; one under way goes on at its pace, which stays on show)
  const stopped = !moRunning(s);
  set({
    moMode, tool: { k: "select" },
    ...(moMode === "simulate" && { endless: false, ...(stopped && { pace: 0 }), panel: s.panel === "signals" ? null : s.panel }),
    ...(moMode === "realtime" && { endless: true, ...(stopped && { pace: s.pace || 1 }), panel: s.sim?.signals?.length ? "signals" as const : s.panel }),
    ...(moMode === "design" && { panel: null }),
  });
}

export const moRunning = (s: { mo: State["mo"] }) => !!s.mo && !s.mo.done;
/** Stop this window's run; it is over when the core says so (or, said nothing, once stopped). */
export async function moStop() {
  const id = get().mo?.id;
  if (id == null) return;
  await invoke("mo_stop", { run: id });
  const mo = get().mo; // (its last tick may have come meanwhile)
  if (mo?.id === id && !mo.done) set({ mo: { ...mo, done: true, paused: false } });
}
export function moPause(paused: boolean) {
  const mo = get().mo;
  if (!mo || mo.done) return;
  set({ mo: { ...mo, paused } });
  void invoke("mo_pause", { paused, run: mo.id });
}
export function setPace(pace: number) {
  set({ pace });
  if (moRunning(get())) void invoke("mo_pace", { pace, run: get().mo!.id }); // (this window's run: another's keeps its own)
}
/** An input of the run under way (shown at once; the run takes it with its next step). */
/** Where forcing signal `conn` by hand acts: itself if it is where a signal connection goes (a
 *  component's input, the diagram's output); else every such end it feeds (a component's output,
 *  the diagram's input). None: it cannot be forced (in no signal connection of the run). */
export function forceTargets(s: Pick<State, "sim" | "items">, conn: string) {
  const ends = new Set((s.sim?.forces ?? []).map((f) => f[0]));
  if (ends.has(conn)) return [conn];
  return s.items.flatMap((it) => (it.t === "conn" && (it.a === conn || it.b === conn) ? [it.a === conn ? it.b : it.a] : [])).filter((e) => ends.has(e));
}
/** Signal `conn` forced by hand to `value` while the run goes (manual mode: what the model
 *  or the PLC says does not count), or released (null). */
export function moForce(conn: string, value: number | null) {
  const s = get(), to = forceTargets(s, conn);
  if (!s.mo || s.mo.done || !to.length || (value != null && !Number.isFinite(value))) return;
  void invoke("mo_force", { to, value, run: s.mo.id }).catch(() => {});
  const { [conn]: _, ...rest } = s.forced;
  set({ forced: value == null ? rest : { ...rest, [conn]: value } });
}
export function moSet(name: string, value: number) {
  const { mo, sim } = get(), k = sim?.signals?.findIndex((s) => s.name === name) ?? -1;
  if (!mo || mo.done || k < 0 || !Number.isFinite(value)) return;
  set({ mo: { ...mo, values: mo.values.map((v, j) => (j === k ? value : v)) } });
  void invoke("mo_set", { name, value, run: mo.id });
}
