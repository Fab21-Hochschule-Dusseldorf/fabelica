import { create } from "zustand";
import type { Analysis } from "../spice";
import type { Item } from "../types";
import { savedCoupling } from "./coupling";
import type { DocSlice } from "./doc";
import type { MoSlice } from "./mo";
import type { PlotSlice, PlotView } from "./plot";
import type { ProjectSlice } from "./project";
import type { SimSlice } from "./sim";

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
  /** the command palette: every command, panel, setting and example, by typing (CommandPalette.tsx) */
  | { k: "palette" }
  /** settings in one place, on a page (SettingsDialog.tsx; none: the document's default) */
  | { k: "settings"; page?: import("../SettingsDialog").SettingsPage }
  /** export in one place, on a target (a command's id: export-st …) (ExportDialog.tsx) */
  | { k: "export"; target?: string }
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

/** The window around the document: its bottom panel, dialog and context menu, the canvas's fit. */
export interface ChromeSlice {
  panel: "log" | "problems" | "netlist" | "op" | "history" | "signals" | "variables" | "linear" | "ident" | "learn" | "apc" | "tests" | "requirements" | "plan" | null;
  /** The diagram as its operator picture (VDI/VDE/NAMUR 2658-2): its plant's parts, pipes and
   *  measurement lines alone, as the MTP carries it. */
  picture: boolean;
  dialog: Dialog | null;
  fitToken: number;
  menu: { x: number; y: number; items: import("../Menu").MenuItem[] } | null;
}

/** The 3D view beside the diagram, and a part moved by hand in it. */
export interface View3dSlice {
  /** The 3D view beside the diagram (or the plot): a MultiBody run's bodies as they move. */
  show3d: boolean;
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
}

export interface LinearSlice {
  /** the linear analysis: its operating points' linearizations, the inputs and outputs added */
  linear: { runs: import("../LinearPanel").LinRun[]; inputs: string[]; outputs: string[] };
  /** the linear analysis is in a window of its own */
  linearOut: boolean;
}

/** The window's state: each concern's slice (store/*.ts) in one store, so that a run sets fields of
 *  several at once. */
export type State = DocSlice & SimSlice & PlotSlice & MoSlice & ProjectSlice & View3dSlice & LinearSlice & ChromeSlice;

export const NO_PLOT: PlotView = { kind: "", zoom: null, a: null, b: null, fft: null, y: {} };

export const useS = create<State>(() => ({
  items: [], inherited: [], past: [], future: [], sel: [], tool: { k: "select" }, lib: {}, path: null, dirty: false,
  nets: null, netsItems: null, sim: null, running: false, stale: false, traces: [], live: false, panel: null, problems: { check: [], lint: [] }, check: { k: "idle" }, reveal: null, dialog: null, mo: null, watch: null, pace: 0, endless: false, coupling: savedCoupling(), snapshots: [], learn: null, linear: { runs: [], inputs: [], outputs: [] }, linearOut: false, from: null, libraries: [], moMode: "design", view: "diagram", designView: "diagram", text: null, icon: null, faceplates: [], show3d: false, picture: false, only3d: false, nudge: null, view3dOut: false, lookOwn: false, at: null, forced: {},
  fitToken: 0, doc: 0, unwritten: null, parents: [], plot: NO_PLOT, menu: null, git: null, diff: null, tab: null, tabs: {}, shown: null,
}));

/** What document loads and runs keep beside the state, shared by the store's modules (none of it drawn). */
export const track = {
  /** Bumped on every document load; in-flight simulations of an older document are discarded. */
  docGen: 0,
  /** Labelled nets are auto-plotted once per document and analysis, not every time the list is empty. */
  autoPlotted: new Set<string>(),
  /** The document generation this window is starting a run for (its ticks may come before its id). */
  moStarting: -1,
  /** Halt pressed while the run being started compiles (rumoca's compile cannot be cut short). */
  moHalted: false,
  /** What a run's MCU blocks said in its ticks before its start was answered (`sim.run` not yet set). */
  moEarlyLog: { id: -1, lines: [] } as { id: number; lines: string[] },
};
/** Identifies the loaded document; async work checks it before writing results back. */
export const docId = () => track.docGen;

/** Cursor/hover readout: a separate store so pointer moves only re-render the status bar. */
export const useStatus = create(() => ({ x: 0, y: 0, net: null as string | null, probe: null as string | null, zoom: 1 }));
