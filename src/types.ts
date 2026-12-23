import type { MoVal } from "./moexpr";
// Mirrors src-tauri/src/{schematic,ngspice}.rs (serde JSON).

export type Item =
  | { t: "wire"; x1: number; y1: number; x2: number; y2: number }
  | { t: "flag"; x: number; y: number; name: string; extra?: string[] }
  | { t: "sym"; sym: string; x: number; y: number; rot: string; attrs: Record<string, string>; extra?: string[] }
  | { t: "text"; x: number; y: number; text: string; directive: boolean; align?: string }
  /** The schematic's own drawing: LINE, RECTANGLE, CIRCLE or ARC as written, its pen (Normal,
   *  Wide), its points (x y pairs: two; an ARC four: box, start, end) and line style (1 dash … 4). */
  /** `src`: in the Icon view, the Icon graphic it was read from (moved: written as that, its colors kept) */
  /** (in a Modelica icon: `src` the graphic as written, `mo` how it is drawn: its colors, fill, text) */
  | { t: "draw"; kind: string; width: string; p: number[]; style?: number; src?: string; mo?: MoShape }
  /** A Modelica connection (.mo): its connectors (`v1.port_b`, a top-level `In1`) and its line
   *  (x y pairs, its ends on the connectors); `extra`: the statement as written. */
  | { t: "conn"; a: string; b: string; p: number[]; extra?: string[]; /** a linear analysis point on it: an input perturbation, an output measurement, the loop opened there */ ap?: "in" | "out" | "loop" }
  /** .asc lines nomospice does not interpret; kept so saving never loses them. Not drawn. In a
   *  .mo diagram: the text between its components and connections. */
  | { t: "raw"; line: string };

/** Items that live on the canvas (everything but raw lines). */
export type Shape = Exclude<Item, { t: "raw" }>;

export interface SymbolDef {
  name: string;
  /** a class of the Fabelica library's: its icon's colors the ISA-101 palette's roles (#24) */
  isa?: boolean;
  prefix: string;
  value: string;
  spice_line: string;
  desc: string;
  /** `just`: where its name is drawn (LEFT, RIGHT, TOP, BOTTOM, V…), `off` units from it; none: not */
  pins: { x: number; y: number; name: string; just?: string; off?: number; /** a Modelica connector's (fluid, real …) */ domain?: string; /** its causality: in, out (none: a port) */ dir?: "in" | "out"; /** a fluid port's medium: its class's package (`Medium`) */ medium?: string; /** a vector connector's size (`nPorts`), its elements' fractions of the way along `seg` (x1, y1, x2, y2) */ dim?: string; along?: string; seg?: number[]; /** an element's vector connector (`ports` of `ports[2]`; a vector of a size not worked out: its own name) */ el?: string; /** an input's start value: its preset while open */ start?: string; /** a Modelica connector's description */ desc?: string; /** a connector its class's defaults leave out: its condition (`useAxisFlange`), its look */ cond?: string; mo?: MoShape[] }[];
  /** a Modelica class's conditional connectors its defaults leave out, there for a component that sets them */
  cond_pins?: SymbolDef["pins"];
  shapes: [string, number[]][];
  windows: Record<string, [number, number]>;
  /** texts drawn with the symbol: x, y, justification (Left, Right, Center …), LTspice size, text */
  texts?: [number, number, string, number, string][];
  /** draw pin names (generated boxes for library subcircuits) */
  pin_labels: boolean;
  /** a hierarchical block: the schematic it stands for (its subcircuit) */
  sheet?: string;
  /** its file, if it is one of the schematic's folder (editable there) */
  file?: string;
  /** a Modelica class's icon, in its own colors (drawn instead of `shapes`) */
  mo?: MoShape[];
  /** a Modelica class's parameters: name, default (as written), description */
  params?: [string, string, string][];
  /** those of its parameters that are of an enumeration (their values literals) */
  enums?: string[];
  /** those of its parameters that are Integers (a value dragged in whole steps) */
  ints?: string[];
  /** a Modelica class's `defaultComponentName` and `defaultComponentPrefixes`: what a component of it is placed as */
  default_name?: string;
  default_prefixes?: string;
  /** the modifiers a component of it is placed with, as the class says (`__fabelica(placedWith = …)`) */
  default_modifiers?: string;
  /** a Modelica class's variables whose start value its dialog shows (name, start, description); the
   *  dialog's tab of a parameter or start value not on its first */
  starts?: [string, string, string][];
  tabs?: [string, string][];
  /** a Modelica class's look in 3D (`__fabelica(shape3d(...))`): its OpenSCAD file's text, its parts
   *  (OpenSCAD's `part`, the frame it is drawn at, its scale, opacity and whether it is drawn as
   *  expressions of the class's parameters and variables), its parameters' units; why there is no text */
  shape3d?: { scad: string; parts: { name: string; frame: string; scale?: string; opacity?: string; visible?: string; color?: string; colorRange?: string; density?: string; mass?: string; body?: string; into?: string }[]; units: [string, string][]; hidden?: [string, string][]; error?: string; /** the file it was read from */ path?: string };
}

/** A shape of a Modelica icon (modelica.rs): `line`/`poly` points, `rect`/`ellipse`/`text` the two
 *  corners of their extent, in symbol coordinates. */
export interface MoShape {
  k: "line" | "poly" | "rect" | "ellipse" | "text" | "image";
  p: number[];
  stroke?: [number, number, number];
  fill?: [number, number, number];
  w: number;
  dash?: boolean;
  /** `%name`: the instance's name */
  text?: string;
  r?: number;
  /** a connector's graphic: the connector's name */
  pin?: string;
  /** its DynamicSelects: attribute (fillColor, extent, textString …), expression */
  dyn?: [string, string][];
  /** where its icon coordinates go (a, b, c, d, e, f), for a dynamic extent or points */
  m?: number[];
  /** hidden as its class is: shown where the part's values make its dynamic `visible` true */
  off?: boolean;
  /** a text's horizontalAlignment (none: centered) */
  align?: "left" | "right";
  /** a value's unit drawn with its number as one text (see pairTexts): its string and color, and
   *  where the two meet */
  unit?: { text: string; stroke?: [number, number, number]; at: number };
  /** an image's picture (a display's, screens.ts): its data URL */
  src?: string;
}

/** A model or subcircuit in the indexed libraries (library.rs). */
export interface LibEntry {
  name: string;
  /** model type (D, NPN, NMOS ...) or SUBCKT */
  kind: string;
  pins: string[];
  source: string;
  file: string;
  /** symbol to place it with */
  symbol: string;
}

export interface GitStatus {
  repo: boolean;
  branch: string;
  /** clean | modified | untracked | added | new */
  file: string;
}

export interface GitCommit {
  hash: string;
  date: string;
  author: string;
  subject: string;
}

export interface LibSource {
  name: string;
  path: string;
  enabled: boolean;
}

export interface Netlist {
  text: string;
  nets: string[][];
  insts: string[];
  /** current into pin 1 as an ngspice expression ("" if none), aligned with items */
  probes: string[];
  /** per item, per pin: the name of the current into it where it has a sensor (I(R1), Ib(Q1),
   *  Ix(U1:OUT)), else ""; trace expressions take these names */
  pin_currents: string[][];
  /** per item: a block's schematic (the sheet it runs as), else "" */
  sheets: string[];
  /** aligned with items: runs one of nomospice's own model subcircuits (op-amp, gate) */
  own_models?: boolean[];
  warnings: string[];
}

export interface Run {
  /** which ngspice run: only the latest one's vectors can be traced */
  id: number;
  plot: string;
  scale: string;
  vectors: string[];
  /** name, re, im, unit ("V"/"A"/"") — for plots without a scale (.op, .tf, .pz, .noise totals) */
  op: [string, number, number, string][];
  /** ngspice gave up part-way: the data is partial */
  aborted: boolean;
  /** said about the run beyond ngspice's log (a .step not run, an operating point by ngspice's transient fallback) */
  notes?: string[];
  /** said when ngspice took the operating point from where a transient run ended (its last resort) */
  op_fallback?: string | null;
  /** `.meas` results: name, value (null: failed), the rest of ngspice's line (trig/targ, from/to),
   *  whether the value is on the x axis (a TRIG/TARG span, a WHEN point) */
  meas: [string, number | null, string, boolean][];
  /** a .step run: each step's label (R=1k), in order; a trace has one curve per step */
  steps?: string[];
}

export interface Sim {
  netlist: Netlist;
  /** the deck ngspice actually ran (current sensors, inlined includes): log line numbers refer to it */
  simulated: string;
  run: Run | null;
  log: string[];
  /** what a Modelica run's start tells explicitly (a recipe left out of a run served to a POL) */
  notice?: string;
  /** what a root locus can vary: .param names and R/C/L instances (by the sweep's own rules) */
  sweepable: string[];
  /** the schematic folder's symbols changed (edited there): the drawing reloads them */
  symbols?: boolean;
  /** a Modelica diagram's coupling signals (a run's ticks hold their values in this order) */
  signals?: { name: string; input: boolean; boolean: boolean; integer?: boolean; node?: string }[];
  /** a Modelica run's signals that can be forced by hand: where each goes to (a connector), Boolean */
  forces?: [string, boolean][];
  /** a Modelica run's variables' units (each plots in the pane of its unit) */
  units?: Record<string, string>;
  /** a Modelica run's parts of a 3D look, wherever they are (`station.conv`, `bottle[]`: an array's),
   *  their parameters as the compiled model has them (an array's: its first element's), those of
   *  no such value (a String) */
  shapes?: { inst: string; shape: NonNullable<SymbolDef["shape3d"]>; values: [string, MoVal][]; skipped?: string[] }[];
  /** a Modelica run's MultiBody shapes inside its parts (`station.looks.panel`): path, class, the modifiers
   *  their looks go by (`shapeType = "box"`), which the diagram's own parts do not tell */
  msl?: [string, string, string][];
  /** a Modelica run's World's gravity `n` (which way is up) */
  up?: [number, number, number];
}

export interface TraceData {
  x: number[];
  re: number[];
  im: number[] | null;
  /** a level (0.5, 3.3/2: numbers only) over the whole x range: a reference line on the top pane */
  constant?: boolean;
  /** a .step run: which steps (indices into Run.steps) its curves are, end to end */
  steps?: number[] | null;
  /** the run it is of (a Modelica run under way: fetched on from where it ends) */
  run?: number;
}

export interface Trace {
  label: string;
  expr: string;
  /** "V" | "A" | "" — picks the pane */
  unit: string;
  slot: number;
  data?: TraceData;
  error?: string;
  /** a power probe's V·I: real power only in .tran/.dc, not fetched in other analyses */
  power?: boolean;
  /** drawn against its pane's right axis (own scale: shapes of different size compared) */
  right?: boolean;
  /** drawn in the pane of this unit instead of its own (on the right axis there) */
  pane?: string;
}

/** A learned controller's training task (learn.rs's Task): the project's fabelica.json keeps it
 *  under `learn`, by the diagram's file name. */
export type LearnTask = {
  block: string;
  episode: number;
  step?: number | null;
  cost: { variable: string; target?: number; weight?: number }[];
  limits?: { variable: string; min?: number | null; max?: number | null; weight?: number }[];
  success?: { variable: string; min?: number | null; max?: number | null }[];
  starts?: { name: string; min: number; max: number }[];
  parameters?: { name: string; min: number; max: number }[];
  scenarios?: number;
  validation?: number;
  seed?: number;
  generations?: number;
  population?: number;
  sigma?: number;
};
