# fabelica architecture

fabelica extends nomospice's editor (canvas, symbols, plots, git, MCP) with Modelica diagrams
simulated by [rumoca](https://github.com/CogniPilot/rumoca), typed connectors per physical domain,
a process library and a real-time mode coupled over OPC UA. Co-simulation of ngspice and Modelica comes last but needs
nothing beyond the signal bus below.

fabelica is developed independently. The third-party components it contains (among them ngspice, rumoca and the Modelica Standard Library) are listed with their licences in [NOTICE.md](NOTICE.md) and [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt); NOTICE.md also says where its own symbols and models come from. It ships no files of other simulation or automation products; model libraries found on the computer are used only once the user switches them on.

## Code

The backend is `src-tauri/src`. `main.rs` holds the app's commands, its menu and the command line's
modes; `schematic.rs` and `ngspice.rs` the SPICE side. The Modelica side is the module `modelica`,
one namespace (`modelica::load`, `modelica::start`, …) in files by what they do, each using those
before it:

| File | What it holds |
|---|---|
| `modelica.rs` | the map of its parts; the examples |
| `modelica/syntax.rs` | the text read: tokens, annotation values, placements, statements (no file, no state) |
| `modelica/diagram.rs` | a diagram loaded as items and written back; its name, scope, experiment |
| `modelica/spice_block.rs` | a schematic as a block in a diagram |
| `modelica/mcu_block.rs` | a microcontroller's firmware as a block in a diagram (`mcu_bridge.js`: its emulator) |
| `modelica/molib.rs` | library classes: symbols from Icon annotations, `MoLib` (find, resolve, members, units) |
| `modelica/edit.rs` | the icon editor, subsystems, the experiment's edits |
| `modelica/prepare.rs` | signals, lint, open inputs, forcing, and the text the compiler gets (`Prepared`) |
| `modelica/check.rs` | the quick and the full check, in kept rumoca sessions |
| `modelica/run.rs` | the run: its state, start, watchdog, control, results and traces |
| `modelica/cosim.rs` | the simulators a run steps beside rumoca, each a `Side` (`SpiceSide`: ngspice's deck of the SPICE blocks; `McuSide`: the MCU blocks' chips): started after the session, stepped before rumoca each step from the model's values at its start, their outputs the model's inputs over it; `between` steps (a chip restarted from a saved program), `finish`. The watchdog is told who is busy (`Busy`). A preview starts none: their outputs keep their start values. A new co-simulator (material flow) is another `Side`; its names and declarations come from `prepare.rs`, so that a check and a run compile the same text |
| `modelica/class_file.rs` | a class's own file, class copies |
| `modelica/linearize.rs`, `export.rs`, `preview.rs` | linearization, the code export, previews |
| `modelica/tests.rs` | its tests, and the Fabelica library's and the examples' |

A part's private items are `pub(super)` where another part uses them. Runs are kept by whose they
are (`run.rs`: `LIVE`, `RUN`): the app has one run at a time, whatever the window, as its couplings
and ngspice allow; a run to its end (the command line's, a test's) is its thread's own and goes on
beside others, so the tests run beside each other.

## Tests and the corpus

- `cargo test --release --bin fabelica` in `src-tauri` (NGSPICE_LIB set): some 220 tests in six
  minutes, beside each other. `modelica/tests.rs` holds the module's own and, the larger part, the
  Fabelica library's blocks and the examples against what they are to do by hand calculation.
- `scripts/corpus.py`: every example (and with `--models`, `--ref` the course's models) runs as
  its reference in `tests/corpus/` has it: its signals at 20 instants, every other variable's mean.
  It finds what no assertion asks for: a result that moved, a model that stops or no longer ends,
  and with `--repeat N` a model that does not run alike each time. Run it after a change of the
  library, after every update of the rumoca fork, and before a release (`scripts/macos-release.sh`
  does, three times each). A difference that is meant: `record --force Name`, said in the commit.
- `scripts/om-check.py`: every example against OpenModelica (in Docker): the text fabelica compiles
  for it (`fabelica --mo-text`), built and run there with the Fabelica library and the MSL fabelica
  brings, and both results compared at the corpus' instants, the signals and every variable both
  name. It tells what the corpus cannot: a result that is the same every time and wrong. Slow
  (a quarter of an hour); after a change of the solver's or the events' handling, and of the library's
  equations. Its docstring has the outcomes, the tolerance and OpenModelica's own two limits.
- What the compiler got wrong without a word is kept right by a test of its own
  (`the_compiler_s_silent_errors_stay_fixed`) and in the fork's `suite_core`.

## User interface

One window, three modes (mockups: variant D/D2 of the GUI canvas):

| Mode | Side panel | Center | Inspector | Bottom |
|---|---|---|---|---|
| Design | library, project | diagram | parameters | messages |
| Simulate | model tree: each part's parameters, its variables as a tree (ticked: plotted) | the plots (no diagram) | the selected part's parameters, the experiment | |
| Real time | couplings, snapshots | diagram with live values and operator controls (signal connectors nothing connects or sets left out), faceplates | live values, forcing | signal table; the trend above, or in a window of its own |

- A **project** is a folder: its `.mo` diagrams, couplings, snapshots and settings.
- **Operator controls** (switch, button, slider, display, bar, lamp, trend) are placed in the
  diagram; a separate operator screen is an HMI coupled over OPC UA.
- Every real-time run is recorded and can be opened afterwards like a batch run.
- **Live symbols**: an icon's `DynamicSelect(static, expr)` is parsed
  in `modelica.rs` (`MoShape.dyn`, with the icon-to-symbol map `m` for a dynamic extent or points);
  in Real time the diagram polls the names the expressions read (`mo_pick`, 4 per second) and
  `moexpr.ts` works them out. The Fabelica library's icons follow DIN EN ISO 10628-2 (equipment) and
  DIN EN 62424 (PCE tasks) and use it for a valve's opening, a pump running, a tank's level.
- **Vector connectors** (a tank with its ports at heights of their own): a connector
  `N[NumberOfPorts]` is one pin of its class with its size (`dim`), the long axis of its
  placement (`seg`) and, from `__fabelica(along = "…")`, its elements' fractions along it;
  `geom.ts` `instPins` lays the elements out per placed part from its parameters (`moexpr.ts`
  works `NumberOfPorts`, `PortHeights/ShellLength` out), and connections name them,
  `tank.N[2]`. Fewer elements: the connections to those gone go. The Fabelica library's tank passes the
  heights to Modelica.Fluid's OpenTank (`use_portsData`: above the level a port only takes in).
- **Size**: a part's extent against the standard ±10 is its `MoScale`; in the design a selected
  Modelica part is resized by its corners (tenths), its connections follow; the looks of its
  connectors keep their size (ItemView scales them back about their centres). In Real time the
  looks of the connectors without causality (fluid, heat, measuring point) are left out.
- **Forcing** (manual mode) overrides what is seen, the equations under it go on: a
  signal connection (`to = if force__to then forceval__to else from`), an input given a value
  and not connected (switched where it is given), and a value a part's class binds (`tank.level`,
  `Real level = vessel.level`: the part runs as a class extending its own with that binding
  switched, where its protected names are seen). All are inputs of the run, set by `mo_force`.
- **The plot in a window of its own** (Real time): `plot_window` opens `?plot=<the document's
  window>`; the document sends it its run and traces (`plot:state`), the runs' ticks go to it
  too, it fetches the values itself; closed, the document shows its plot again.
- Line style per domain (fluid thick, signals thin, binary dashed) and state fills (open/running
  filled, closed/off empty) are defaults, configurable per project.

## Documents

| File | Engine | Connectivity |
|---|---|---|
| `.asc` / `.asy` (as in nomospice) | ngspice | geometric wires, netlisted |
| `.mo`: one model per file, a Modelica diagram | rumoca | `connect()` equations |

A `.mo` diagram is the model itself: nothing is netlisted, rumoca compiles the file with its
source roots (the file's folder, the bundled `Fabelica` library, the Modelica Standard Library
4.1.0 bundled in `src-tauri/msl`, the project's library folders). A diagram of a package
(`within P;`) runs as a model of its own beside the package's root folder.

**Loading** (`modelica.rs`, our own statement-level scanner, not rumoca's AST, which drops the
annotations of `connect()`): the first class of the file is split into items.

- a component with `annotation(Placement(...))` → `sym` (type name, instance name, modifiers,
  position, rotation, mirroring)
- `connect(a.x, b.y) annotation(Line(points=...))` → `conn` (both ends, the bends between them)
- everything else (equations, other declarations, comments, whitespace) → `raw`, written back
  byte for byte

**Saving** writes each item's original text unless the item changed; new components go after
the last component, new connections into the equation section. A `git diff` after moving one part
shows one line.

**Coordinates:** 1 Modelica unit = 8 canvas units, y flipped. The usual 2-unit Modelica grid lands on the
16-unit grid; the usual placements (±10, ±100) stay on it.

## Symbols of Modelica classes

rumoca parses library classes (`rumoca_phase_parse::parse_to_ast`): a class's `Icon` graphics
and its connectors' `Placement`s, merged along `extends`, become a `SymbolDef`. Shapes keep their
Modelica colors; `%name` and `%param` texts are substituted. Each pin carries its connector's type
(`Fabelica.Interfaces.FluidPort`, `Modelica.Blocks.Interfaces.RealInput`, …).

## Connector types (domains)

One table maps connector types to a domain with a color and a legend entry:

| Domain | Color | Connectors |
|---|---|---|
| electrical (SPICE) | brown | every pin of an `.asc` schematic |
| fluid | yellow | `Fabelica.Interfaces.FluidPort` |
| analog signal | blue | `RealInput` / `RealOutput` |
| binary signal | violet | `BooleanInput` / `BooleanOutput` |
| heat | red | `HeatPort` |
| mechanical | green | `Flange`s |

A connection is drawn in its domain's color; connecting two domains is refused, two signal
outputs on one net are an error. The legend lists the domains used in the diagram. Saving writes
the color into `Line(color=...)`, so other Modelica tools show the same.

A graphic with `visible = DynamicSelect(static, expression)` is shown as each part's own
parameters say, in the design too (`designShapes`): the Fabelica library's tank lying or standing, a closed
one's roof. modelica.rs keeps a graphic hidden by its class (`off`) when it has such a dynamic
`visible`; moexpr reads an enumeration's literal as a string (`TankPosition.Horizontally`).

A sheet's main domain, the physical one (not a signal's) most of its connections are of, is
drawn in the symbols' ink instead, black or white with the theme, as a P&ID draws its process
lines: its connections, its connectors' looks, its junction dots, an icon's lines in the domain's
color (a Fabelica library pipe's) and its legend entry. Each domain's color goes through a CSS variable
`--dom-<domain>`, which the canvas sets for the main one only (`mainDomain`, `inkVars` in
domains.ts).

## Simulation

**Batch:** rumoca compiles the model; `experiment(StopTime, Interval)` sets the run; the results
go into nomospice's plot view (a click on a component or connection plots its variables).

**Real time**: a fixed cycle (default 100 ms) on a signal bus (name → value).

```
each cycle:  couplings read → model inputs → step Δt → model outputs → couplings write → canvas
```

- `rumoca_sim::SimulationSession` steps the model: `set_inputs`, `advance_to`, `get`.
- Coupling signals are the model's top-level `input`/`output` variables, bound to a coupling by
  name.
- Time factor, pause and single step; the canvas shows live values and has operator controls
  (switch, slider, display).
- Snapshots: a session's `state()` is saved; restoring restarts the session with
  `SimOptions.start_overrides` from it (rumoca cannot set a running session's state).

**OPC UA** (`async-opcua`, MPL-2.0): a coupling is a signal table (name, NodeId, type,
direction) plus a mode: *server* (a PLC, a PLC simulator or an HMI connects to fabelica) or *client*
(fabelica reads a PLC's outputs and writes its inputs). As a client, the server's address space is
browsed and its variables assigned to the diagram's signals (by hand or by matching names);
both modes take a login and Basic256Sha256 encryption.

**PROFINET** (`profinet.rs`): the signals are channels of the IO device stations a pn-device-sim
(our PROFINET IO device simulator, a program of its own) shows the PLC; fabelica is a client of its
HTTP API (`reqwest`, the updater's), reads the output channels and sets the input channels every
50 ms. It is a client coupling as the OPC UA client's: the same flag ends it, the same published
values feed it; `simulate_mo` takes it by its `profinet` argument (the simulator's address).

A run belongs to the window that started it: only that window steers it (inputs, pace, pause,
stop, snapshot, all by the run's id), and closing it stops the run and its coupling.

**Co-simulation** (later): another participant on the same bus, e.g. ngspice through its
synchronization callbacks (`ngSpice_Init_Sync`, external sources) or an FMU.

## The Fabelica library

Our Modelica library on Modelica.Fluid and Modelica.Media (`src-tauri/modelica/Fabelica`,
written by `scripts/library.py`: `python3 scripts/library.py src-tauri/modelica/Fabelica/package.mo`), in the terms of plant
simulators: its fields Process (System, Fittings, Valves, Pumps, Tanks, Measurements, HeatExchangers,
Burner, Separators, Reactors, Refrigeration), Thermal and Automation, beside Media and Interfaces,
its components' names, connectors (`A`, `B`, `N[i]`, `M[i]`, `Position`, `Speed`, `Measure`,
`PV`, `Above` …), parameters (`Kvs`, `Kv0`, `Characteristic`, `ShutoffPressure`,
`NumberOfPorts`, `PortHeights`, `LevelStart` …) and units (bar, degC, %, m3/h, mm, kW, kg/s:
values from a data sheet go in as they are); the drives (ValveDrive, ValveDriveOpenClose, ValveDrivePulse, ValvePositioner,
PumpDrive, PumpDrivePulse: what the PLC sees, their `Y` to a valve's `Position`, a pump's `Speed`) in Automation.Drives,
controllers and a loop's blocks (PIDController, TwoPointController, SplitRange, Selector, RatioStation, LeadLag, DeadTime,
SetpointRamp, LookupTable1D/2D) in Automation.Control, interlocks and sequences (LimitSwitch, Latch, OnDelay, OffDelay, Voter2oo3,
EdgeDetector, StepChain) in Automation.Logic, sequences drawn step by step with branches (InitialStep, Step, Transition,
TransitionWithSignal; sequence.rs checks their nets in the Check, guard.rs their conditions with z3; a recipe of ServiceSteps calls a PEA's procedures, recipe.rs gives its values for a run, leaves it out of exports and serving, and writes it as BatchML) in Automation.Sequence, the measurement as the PLC sees it (SensorLag, Transmitter, Noise, Quantizer) in
Automation.Instrumentation, heat's losses and delays (HeatLoss, WallCapacity, Radiator, Room, CombustionChamber) in Thermal; Process and Automation are packages of packages (the generator's `GROUPS`).
Its fluid ports are Modelica.Fluid's `FluidPort_a/b`, its heat ports Modelica.Thermal's, so
the Fabelica library and the MSL connect. A component holds the MSL one it is (protected): PressureBoundary
(`Boundary_pT`), FlowBoundary (`MassFlowSource_h`), Pipe (`StaticPipe`), LongPipe (a Pipe and its water in
`Internal.HeatExchangerChannel`'s cells, each losing heat to TAmbient), StorageTank (`OpenTank`
with its ports' heights; empty, a port lets nothing out; full, it spills to the ambient: Modelica.
Fluid's stops the run there), SteamDrum (the DrumBoiler's water and steam in equilibrium),
HeatExchanger (two `ClosedVolume`s, a `ThermalConductor`). Valves, the nozzle and the
orifice are a flow coefficient (`Internal.KvResistance`, VDI/VDE 2173: m_flow = Kv/3600
sqrt(rho dp/100)); so are the self-acting CheckValve and PressureReducer (their opening an
algebraic `Internal.ramp` of the pressure they feel, no events, so they cannot chatter) and the
Filter (its Kv falling with the dirt it collects); the pump a curve quadratic in the flow, scaled by the speed squared, a
check valve against the flow. Every component's medium is a `replaceable package Medium`
(constant-property water by default; a two-phase one for the drum); initial values are start
values (`DynamicFreeInitial`, the drives' positions free states), so a snapshot sets them (not the
drum's: free, rumoca starts it from no water; it has Modelica.Fluid's fixed ones). An open input
takes its class's start value (a preset: a drive's run times), else 0 or false. A diagram
needs `inner Modelica.Fluid.System system` (gravity; Modelica.Fluid asks for it in any tool).

**Nets**: a fluid net is what connections join through each component's medium
package (a pin carries it, `Medium`; a heat exchanger's sides `Medium_1`, `Medium_2`). A net
element (`Fabelica.Process.Net.NetMedium`; a port without flow, like Modelica.Fluid's absolute sensors) in a net
sets its medium: the editor writes `redeclare package Medium = …` into every component of that
net with each edit (`netMedia` in geom.ts; undone with it), so the file is plain Modelica. Two net
elements in one net: the one edited, else the first, sets both. Water and steam (IF97) costs: TankWithPlc
runs at about 10 times real time with it, against thousands with constant-property water.
A run reads all its values once a step (`state()`): rumoca's `get` works them all out for each
name it is asked.

**Mixtures, reactors, columns:** `Fabelica.Media.LiquidMixture` is a liquid of the
components A, B, C, D and I (one density, one heat capacity; `reducedX = false`), what a PressureBoundary
feeds is its `X`, a tank's start its `XStart`. Tanks are the library's `Internal.Vessel` on
`Internal.PartialReactingVessel`: Modelica.Fluid's `PartialLumpedVessel` (MSL 4.1.0, BSD-3),
copied by the generator from the bundled MSL with a source in its substance balances
(`mXi_source`). The StirredTankReactor is a closed tank whose reaction makes those sources (eight
schemes A + aB > cC + dD, first order in each, Arrhenius with the temperature in degC, its catalyst's
activity) and its heat (`ReactionEnthalpy`). The Column is a shortcut:
reflux vessel and sump real tanks, the trays a steady split by a separation factor after Fenske
(calibrated at `DesignDistillateFraction`, `DesignBottomsFraction`, sharper with more reflux), its boil-up from its reboiler's duty,
condensed as far as its condenser can. Every component is split by its boiling point: A and B
the keys, the others' separation factor the keys' to the power of where their boiling point lies
(`Internal.columnSplit`: the steady split of all five, sigma by bisection, robust where the
equations' own Newton finds the empty-liquid root). What the condenser cannot condense (boiling
below the cooling water + `MinTemperatureDifference`, or beyond its area) leaves at port I; with nothing taking it at I
a check valve puts it into the reflux vessel, so an open I keeps the mass balance. ponytail: a
tray's holdup and flooding not modelled.

**Linear analysis** (LinearPanel.tsx, modelica.rs `linearization`, linear.rs): analysis points on
signal connections (`__fabelica(analysis = "in" | "out" | "loop")` in the connect's annotation, the
canvas's u/y/L badges). The linearized model is the diagram prepared with a `LinPlan`: a point's
connection replaced by `to = from + u` (an input perturbation) or `to = u` (a loop opened), an open
input it varies by `inst.p = u`. The operating point: a run's snapshot (Real time: where the plant
was driven), the start, or rumoca's `trim_dae` (steady state, Newton/Levenberg–Marquardt on the
exact Jacobian, pseudo-transient continuation where they stall: our fork) from either. Linearized first with every loop closed (the point, its loop signals'
values), then with the loops opened there and fed with those values; `rumoca_sim::linearize_dae`
gives A, B, C, D by forward-mode AD through the algebraic projection (our fork). linear.rs (faer):
the modes (eigenvalues, participation of the states), each channel's
zeros (the Rosenbrock pencil's finite generalized eigenvalues), frequency response, exact step
response (the augmented matrix exponential), steady gain (H(jω→0)), a loop's gain and phase margins
and Ms (L = −H at its point: negative feedback); a channel without effect there said, not drawn.

**Learned controllers** (LearnPanel.tsx, learn.rs, `--mo-learn`): Fabelica.Automation.Learned.
MLPController, Y = Baseline + ResidualMax tanh(a network of two tanh layers), its weights parameters;
its twin Internal.MLPTraining has them as inputs. A training compiles the diagram once with the twin
(`compile_learning`: a `LinPlan`'s `extra` declarations `input Real learn__W1[..]` and equations
binding the block's weights to them), keeps a session per scenario on each worker (one per core,
each serving its scenarios, an idle one taking on one more: a session costs seconds, a restart a
millisecond; the weights are written into the restarted session before its initialization,
`reset_with_inputs` of our fork, so each episode runs as a new session made with them, its start's
events included: a reset followed by set_inputs would initialize with the session's own inputs)
and runs CMA-ES (Hansen's, full covariance,
its eigendecomposition by faer; a seeded SplitMix64) on the mean cost over the training's scenarios.
Scenarios draw states' start values (start overrides) and parameters (parameter overrides: set when
a session is made, lowered with it; a parameter that only sets a start value is folded at compile
time and does not count). The result runs in scenarios of another seed beside the baseline (weights
at 0). The task is the project's fabelica.json's `learn`, by file name. The block exports as GALEC
does: its observations are copied into a discrete array each cycle (an array of inputs as a
function's argument is refused by the C export, EL007), tanh is written through exp.

**Component library** (MoCatalog.tsx, catalog.ts `rankClasses`): a Modelica diagram's classes as
a tree of packages, the ones placed last first (localStorage), a search ranking them by the class's
own name, its package path, its description (a library's base classes after its parts). The class
chosen is drawn by `ClassIcon` (Schematic.tsx) with its connectors (their descriptions from the
backend's `Pin.desc`) and parameters, and what it does: `mo_preview` runs its short experiment in a
`fabelica --mo-preview` process of its own (the window's run stays; one at a time, 2 min at most) and
keeps the curves (or the failure) in the config folder's `previews/`, by what it ran. The
experiment is the library's own, `<Top>.Previews.<Class>` (the Fabelica library's from scripts/library.py:
valves, pumps, compressor, orifice, tank, reactor, drives), its `__fabelica(preview(title, x, y,
curves = {"label: x, y"}))` saying what to draw; else, for a block of signals alone, a step on its
first input and its outputs over time. The same ranking serves the quick search (a double-click on
an empty spot of the canvas: the part placed there), and a class dragged
from the Library panel lands where it is dropped.

**Checks before rumoca** (`lint` in modelica.rs, `mo_lint`): a fluid net whose parts have
different media, a part that needs a mixture in a net of a pure medium; a run stops there with
that message, the design marks the part red (its message on hover), and a failed run's errors
mark the parts they name. Open fluid ports are warnings.

## 3D

A station in 3D, from the same `.mo` files: what moves is Modelica,
what it looks like a parametric CAD file beside the class, drawn by three.js in the window.

- **Kinematics: Modelica.Mechanics.MultiBody** (MSL 4.1.0). rumoca runs it: 36 of its examples
  are certified in rumoca's MSL suite, closed loops among them (Fourbar1, Engine1a). Joints are
  driven by position (`useAxisFlange`, a `Position` source with `exact = false`), so a station is
  kinematic; its forces and torques are there when a drive is to be sized. A library
  `Fabelica.Handling` (conveyor, cylinder with its end switches, axis, gripper, rotary table,
  robot) shows the PLC signals, as Automation.Drives does. Where a part stands is the model
  itself (`world`, `FixedTranslation`): no layout file of its own.
- **The look: OpenSCAD beside the class.** `Conveyor.mo` names `Conveyor.scad` in
  `annotation(__fabelica(shape3d(file = "Conveyor.scad", frames = {"frame_a"})))`; the class's
  parameters go in as `-D L=…`, one run per moving part (`-D part="rod.frame_a"`: its frame's name), its origin the part's
  frame. OpenSCAD 2026.11 (GPL-2.0-or-later) runs as its official WebAssembly build (10 MB, 3 MB zipped) in a
  worker: no install, it sees only the files it is given, and its kernel (Manifold) gives a mesh
  for any parameters. 22–27 ms a part, the module's start (0.3 s) once; meshes cached by file
  and parameters. Parts of manufacturers and of the real model factory: glb files, converted from
  STEP once (FreeCAD), named the same way.
  Weighed against build123d and CadQuery (OpenCascade, exact B-rep, fillets, STEP): either needs
  Python and OpenCascade in the app (a venv of 750 MB, CadQuery's 1.4 GB), runs a library's code
  with the user's rights, and fails on parameters a fillet does not fit. build123d beats CadQuery
  on every count measured (size, speed, glTF in metres with named parts, its errors); in the
  browser (OCP.wasm, Pyodide) it is one person's project. The viewer takes meshes and part
  names only, so a `.py` beside the class can come later without touching it.
- **Mass properties from the mesh.** A closed mesh (every edge in two triangles, which Manifold
  guarantees) gives volume, centre of mass and inertia tensor exactly, by the tetrahedra of its
  triangles with the origin: against OpenCascade's exact values 0.2 % off at 1 000 triangles,
  0.03 % at 5 000; an OpenSCAD mesh (circles of 48 edges) 0.014 % off the analytic volume. A
  density per part, or the data sheet's mass scaling it, written into the part's `Body` as plain
  Modelica (see 2b). A mesh that is not closed (a converted STEP): a warning, the data sheet's mass.
- **The viewer: three.js in the window**, a centre view beside the diagram (Design: the start
  pose; Real time: live). Not Godot: a second process, its own selection, and a physics engine
  would split the state between two simulators (snapshots, a run alike each time, the corpus).
  rumoca's own viewer is three.js as well. A run sends each step the poses (`frame_a.r_0`,
  `frame_a.R.T`) of the parts that have a shape, not `mo_pick`'s four reads a second.
- **Workpieces and sensors** in Modelica too: a fixed pool of workpieces, each a position on a
  path; a light barrier a range on it. No physics engine.

Real time (fabelica 0.2.10's `--mo-run`, M-series Mac): a station of 15 joints driven by position
and 24 bodies (6 512 variables) runs 60 s in 2–5 s past its compilation, ≥ 12 times real time;
RobotR3's mechanics driven by position (1 875 variables) 16 s in 10 s with its compilation.
MSL's own shapes (`enableAnimation`) add 2 400 variables and nothing we draw: off. The cost is
the compilation, 30–35 s for the station: what keeps a session (`check.rs`) matters more than
the step. RobotR3's FullRobot (motors, gears with friction) stops at 1.35 s in rumoca: an event
iteration over 14 relations, its mode search takes 4; drives with friction are rumoca's limit.

Phases: (1) ✅ boxes at the frames of a running model: the toolbar's cube opens `View3D.tsx`
beside the diagram (or the plot); a run's bodies are the parts with `r_0` and `frame_a.R.T` of
their own, the outermost (`frames.ts`, checked by `scripts/frames-check.ts`), a link from
frame_a to frame_b where there is one; their poses by `mo_pick` once a frame (every step of the
run, no new command), the camera taking in where they have been until it is moved by hand.
Which way is up: the model's World's `n` as the compiled model has it (see below), else y (MSL's
own examples), a button to set it. (2) ✅ a class's
look: `molib.rs` reads `__fabelica(shape3d(file, frames))` (its own or a base's) into its symbol
(`Shape3d`: the file's text, the frames, its parameters' units), the file beside the class's
file or `modelica://P/...` in package P's folder (`MoLib` keeps each file's path). For each
part of the model whose class has one, `View3D.tsx` runs the file once a frame (`scad.ts`:
`-D part="frame_a"` and the class's parameters that the file assigns at its top level, as the
compiled model has them, m in mm, rad in degrees) in OpenSCAD's own WebAssembly build
(`src/openscad`, 2026.11-RC0, 10 MB, in a worker: `scad.worker.ts`), reads its OFF mesh in its
colors, draws it at that frame (mm to m) instead of the bodies inside the part; each file and
its assignments made once a window. Open: the mass properties into the part's Body (2b); the
look without a run (Design); `use`/`include` of another file; the licenses of what OpenSCAD's
build links, listed by them, before a release.
**Parameters from rumoca**: a run of a model with a part of a 3D look anywhere in it (a part of
a part, `station.conv`; an array's, `bottle[]`), or a World of its own, finds them in its
instance tree (`MoLib::shape_asks`: its own classes and theirs, not the MSL's, not a conditional
part) and adds a variable for each of their parameters, protected ones too, to what it compiles
(`Real shape3d__3 = station.conv.L;`, a Boolean as 1 or 0, an enumeration's literal by its number,
an array's first element's; `shape3d__n` the World's `n`), read at its start: the run's `shapes`
and `up`. The compiled model works out what the view would otherwise guess from the diagram's
text: a modifier naming the model's parameters, a protected parameter's binding, a part inside
another. A String parameter is none (said). Where the compiler refuses those variables the model
is compiled without them, said; a model with no such part and no World compiles as it was.
(2c) ✅ a look that changes as the run goes, and parts of an array: `shape3d(parts =
{Part(name, frame, scale, opacity, visible)})`, each a DynamicSelect as an icon's (`molib.rs`
hands its dynamic expression over: `Part3d`), worked out once a frame with the run's values of
the variables it names and the parameters' (`frames.ts` `lookOf`): a bottle's liquid scaled to
its level, a bottle drawn while it is on a belt. OpenSCAD runs once a part, not once a value:
what moves or grows in the run is the view's (a pose, a scale), what the parameters make is
OpenSCAD's. A part of an array (`Bottle bottle[N](…)`) is drawn for each element the run has
(`frames.ts` `elementsOf`, arrays of arrays too), one mesh for all. A pose need not be a MultiBody frame:
any `P.r_0`, `P.R` (`examples/3d/bottling/Pose.mo`). Example: `examples/3d/bottling/Line.mo`, a
main belt (`L`, `B`, `H` from the model) with a filler, bottles (their `level` a variable), a
pusher (`stroke`, `D`, `d`, its housing: OpenSCAD's) that pushes those too empty onto a cross
belt; kinematic (`BottleFlow`: positions in closed form, the push a state; `noEvent` where
rumoca has no events in array equations yet), each bottle's mass from its level and the main
belt's load and the pull its drive needs already worked out: where friction and the drive's
torque come in when the belt is kinetic (the belt's speed from its drive and inertia, a bottle's
from its friction on it). (2b) ✅ mass properties: a part of a look says what it is made of,
`Part(…, density = 7850)` or `mass = 0.3` (expressions of the class's parameters, the compiled
model's values), and of which Body (the one whose frame_a it is drawn at: `rod` of `rod.frame_a`,
a `body` it names only that one; a MultiBody Body only, its centre and inertia measured in that
frame); the 3D view works out its mass, centre and inertia from its mesh, exactly
(`frames.ts` `massOf`: the tetrahedra of its triangles, in its frame's axes and SI as a
MultiBody Body has them), shows them, and on a button writes them into the part as placed:
`pusher(rod(m = 0.5913, r_CM = {0.291, 0, 0}, I_11 = …))` (`withMass`; undone as an edit is).
Not written with each edit: the mesh needs the compiled model's parameters, which the mass would
change, so a written mass would always be a run behind and the file change unasked; by a
button it is the one the user saw. A part inside a part, an array's: its class sets its Body's.
(3) ✅ `Fabelica.Handling` (scripts/library.py): Conveyor, Cylinder, Swivel, Gripper, each a
valve's or contactor's Boolean in and its end switches out, as Automation.Drives; kinematic (its
way a state at the speed its times give, held at its ends, a `Position` source with `exact =
false` and 50 Hz holding the joint there: the source starts at its reference, no jump at the
start); its moving Body public, so that 2b can write it (`lift(rod(m = …))`); placed by its
frames, z up (a station's world `n = {0, 0, -1}`), a Cylinder's and a Gripper's axis their x, the
Swivel's tool flange `frame_b` x down, so that a Cylinder hangs from it as it is. Their looks are
the bundled library's resources: `src-tauri/modelica/Fabelica/Resources/Handling/*.scad`,
`modelica://Fabelica/Resources/Handling/…` (MLS 13.5), compiled in (`FABELICA_RESOURCES`) and
written beside its package.mo by `fabelica_root` (its folder's name hashes them too), which is the
bundled library's file in a MoLib now (`file_of`), and copied with it into a library folder
(`copy_fabelica_lib`); a class copy opened alone resolves them all the same. Station:
`examples/PickAndPlace.mo` (theme "Stations in 3D"): a swivel arm, a cylinder hanging from it, a
gripper at its rod, two conveyors; a StepChain of eight steps on the end switches, the commands
expressions of its active steps; 4.4 s a round, in Real time without overruns. Not yet: an axis
(electric, to a position) and a robot; a conveyor's belt drawn moving (its marks would need a
frame of their own).
(3b) ✅ picking (pulled forward from 5): a click on a part in 3D (a raycast; a click, not a drag:
that moves the camera, and only a drag or the wheel counts as moving it by hand) selects the
diagram's part it is in (`station` of `station.lift`; an array's element, not drawn in the
diagram, none) and tints it, itself (`station.lift`) while that selection stands; a part selected
in the diagram is tinted in 3D with all that is in it; a click on nothing selects nothing. A right
click (ctrl-click) opens its menu: Faceplate, Open class, Edit (of the diagram's part), plot its
frame's position, its masses into the model, look at it, fit all. (2d) ✅ masses anywhere: written
where the part is, `station(lift(rod(m = …)))`, `cells(each lift(…))`, and into an array's
declaration, which the diagram keeps as text (`bottle[N](…, each V = …)`: `frames.ts` `withMod`,
`declWith`); `Part(…, into = "mEmpty")` puts a part's mass (its volume where it has no density or
mass: `Part(name = "liquid", into = "V")`) into a parameter of the class instead of a Body's, in
that parameter's unit (SI, g, t, l, ml, dm3, cm3, mm3). The bottling line's bottles so: the glass a
shell of 2500 kg/m3 (0.285 kg, not the 0.35 kg estimated), the liquid 454 ml full (not 700 ml), into
`mEmpty` and `V` of `Bottle`, which `BottleFlow` takes (`feed(mEmpty = bottle[1].mEmpty, …)`):
the belt's load. A class's default is not written (its own window does that); a level's volume
where the bottle narrows (a table V(h) from the mesh) not yet.
(3c) ✅ the view: the camera fits all that has been seen as it looks at it (`frames.ts`
`fitDistance`: each corner of the box within the frame), from the view chosen (Iso, Front, Top,
Side; Fit: all again, following it) or, none chosen, the scene's own (`autoView`: a scene thin
across a horizontal axis, a pendulum on its rail, from the front, else from a corner); the floor a
grid under it as big as it is across; a double click on a part looks at it; "3D only" puts the view
in the diagram's place (the faceplates over it in Real time); the masses asked for, not over the scene.
(3d) ✅ a MultiBody model built by hand (the inverted pendulum as a tutorial's walkthrough):
MultiBody's own looks drawn as MSL draws them (`frames.ts` `mslShapes`, `mslMatrix`: each
Visualizers.Advanced.Shape of the run, a Body's cylinder to its centre of mass and its sphere, a
joint's box or cylinder, sized and coloured as the run says; its kind by its name, a shapeType set by
hand not read), a body with them no stick; a class placed as its annotation asks
(`defaultComponentName`, `defaultComponentPrefixes`: `inner ... World world`, which its parts'
`outer world` find); the properties as MSL's dialogs have them (a tab other than the first folded,
`Dialog(tab = "Animation")`; the start values of what is meant to be a state, `showStartAttribute`
or a `stateSelect` of its own, a Revolute's `phi`, written `phi(start = 0.3, fixed = true)`); a
parameter bound to nothing shows its start value (a Body's `m`); a conditional connector its class's
defaults leave out there where the component sets it (`axis` of a Prismatic with `useAxisFlange =
true`: `cond_pins`, geom.ts `instPins`).
(3e) ✅ the pendulum's controller and its look, built in the app: the linear analysis's **State
feedback** (beside LinearMPC) makes the LQR's gains for a channel's input over all the model's
states (each weighed 1, the input 1; `linear.rs` `lqr`: the Riccati equation's stabilizing solution
from the sign of the Hamiltonian, Newton's iteration scaled), at the linearization's point (its
states' values, `LinOut.x0`), as a RealExpression to paste: `y = u0 - K (x - x0)`, each term its own
sign (Modelica has no `a + -b`). A model's **own look**: its annotation's `shape3d`, its parts at its
components' frames (`pendulum.frame_a`), its file beside the model saved (`shape_asks`: the model
first, its parameters by their names); what it draws is no MultiBody look and no stick then.
**Make its look in OpenSCAD** (the 3D view's menu): an OpenSCAD file of the bodies' MultiBody looks
as they are (`frames.ts` `lookScad`: each body's at its frame_a, unit shapes by `multmatrix`, in mm,
coloured), the annotation set (`edit.rs` `set_shape3d`); **Edit its look** opens the file in its
program (`open_look`), and the view reads the looks' files again every 1.5 s (`mo_read_looks`):
saved, drawn anew. Not yet: a part's masses into a model's own look's bodies.
(3f) ✅ looks without a run: a document's 3D view without a run of its own shows its look at its
start, a moment after each edit (`doc_preview`: itself run for no time, a millisecond from its
start, as a slot of its own beside its run: its open inputs set as a run sets them); a part's class
alone (`look_preview`: a model of it alone, mounted on a World at its frame_a, the World's up its
look's, `shape3d(…, up = {0, 0, 1})`, the Handling parts' so; its parameters the part's own, or its
class's defaults where they name the model's): in the properties' **3D look** (its file ✓ or why
not, its parts at their frames, Edit for its own file, the look with the part's parameters) and
below the library's tree for a class chosen there; a document that is a part's class, not running
alone (its frame_a open), so too. A class's look seen alone draws all that is in it (no MultiBody
look of its joints beside it).
(3g) ✅ the 3D view in a window of its own ("Own window ↗", `view3d_window`: `?view3d=<the
document's window>`, as the linear analysis's): its document sends it its diagram, selection,
run's looks as they change and the run's progress each tick (`View3DWindow.tsx`); what it does to
the document (a part selected, masses written, a look made, a faceplate, its properties, a plot) it
sends back (`3d:do`, View3D's `toDoc`); closed, the view is back in its document's window, which
closes it with itself.
(3h) ✅ the tutorial "Build an inverted pendulum" (docs/tutorial/pendulum.md, its pictures by
docs/scenes/pendulum.js; the model it builds: examples/3d/pendulum/Pendulum.mo): built of MSL's
MultiBody parts by hand, a push by hand (`push`, an input of the diagram's own, set in the Signals
tab in Real time), it falls; linearized upright (poles ±5.81 1/s), its State feedback added to the
push by an Add block; pushed again, it catches itself; its own look made in OpenSCAD. The State
feedback's note says so for an input of the diagram's own (an Add block), not "connect it to".
(4) workpieces and sensors. Decided 2026-11-28, not begun (the 3D view as it is comes first): the
workpieces live in a physics engine in the backend, Rapier (rapier3d, Apache-2.0), coupled to the
run at each communication step (it reads the poses of what moves and the belts' speeds, steps on
at a fixed 1–2 ms, writes the sensors back as inputs, as the PLC coupling does); the machines, drives,
sensors' outputs and PLC signals stay Modelica; colliders are primitives (box, cylinder) of Modelica
components and of the Handling classes' parameters, the looks stay OpenSCAD; deterministic. Not a
pool of workpieces in Modelica (contacts N×M, no events in arrays, a source's count fixed) nor
1D tracks (each of collision bodies, curves, rotary tables, magazines, grippers a rule of its own).
Its cost: the workpieces are not in the .mo file (another Modelica tool sees no sensor switch), a
sensor a step late (20 ms, a PLC's cycle). The user's list: P0 workpieces, sources and sinks,
straight conveyors, cylinders and linear axes, light barriers and proximity sensors, parallel and
vacuum grippers, passive collision bodies, stoppers and pushers, buttons and signal lights; P1
rotary tables and curve conveyors, XYZ gantries, stack magazines and separators, encoders and
distance sensors, scales and RFID, machining and assembly stations;
(5) editing in 3D (a dragged part writes its `FixedTranslation.r`).

The plan of 2026-11-29, in this order, each part reviewed (`/code-review` rounds) before the next:

1. Results played back in the diagram, the plot and 3D together (first: the 2D animation serves those
   who use fabelica without 3D, as a plant simulator for a PLC):
   - [x] a run played back with a timeline, pause and single steps (`Playback.tsx`: the recorded
     steps `mo_step`, played at a speed, a slider);
   - [x] one time cursor for the diagram, the plot and the 3D view: the plot's cursor A once the run
     is over or paused (`cursorTime`, the store's `at`; `mo_pick`/`mo_values` at a time), sent to
     the plot's and the 3D view's windows of their own (`plot:cursor`, `3d:at`);
   - [x] the 2D diagram animated without 3D: the symbols' DynamicSelect in Simulate too; lines
     (`lines.ts`): a true Binary signal green, a fluid's or heat's way by an arrow (`m_flow`,
     `Q_flow`), faint without flow, a heat line by its temperature on the run's range (`mo_range`).
     Open: a fluid line's temperature (its connector has none: a medium's `h_outflow`, or the
     measuring points').
2. MultiBody and geometry:
   - [x] the common MSL MultiBody parts offered in the catalog: a package of its own, MultiBody 3D
     (`catalog.ts` MULTIBODY), ranked in a search as the Fabelica library's;
   - [x] more of MSL's visualizers and external geometry: a shape's shapeType and extra from the
     diagram's modifiers or its class's default (`mslKind`): cone, pipe, spring, a FixedFrame's
     arrows; STL, OBJ, DXF files by `modelica://` and `file:///` (`mo_shape_file`), in metres in
     their frame (MSL's);
   - [x] reusable assemblies with an OpenSCAD sidecar, their look following the MultiBody frames:
     Handling.LinearAxis and Handling.RotaryTable beside Conveyor, Cylinder, Swivel, Gripper;
   - [x] a stand-in look with a diagnosis one understands where geometry is missing: a file not read
     a pale box of its size, a shapeType not known a cylinder, each said.
3. Checking and parameterizing models through the 3D view:
   - [x] a part picked in 3D opens its model parameters at once: its properties beside the view, also
     with 3D alone and in its window of its own (an edit there into the document: `commit`'s sink);
   - [x] dimensions and positions changed interactively, previewed, undone as any edit: handles in 3D
     (TransformControls) and the properties' Position, x y z of the FixedTranslation that holds it
     (`place3d.ts`: `mountOf`, one `at_<part>` put between where none does), a number's label dragged;
     what moves along drawn so as it is dragged (`nudge`), one edit on release (`movePart`);
   - [x] the start configuration checked before a run (its look at its start, made anew after each edit:
     one that does not run said over the last that did, the parts it names marked, `startFault`);
     changes traceable in the Modelica model: each is a modifier, or a FixedTranslation of its own.
4. Animations exported:
   - [x] a run as a video, its time range, camera and frame rate chosen: each frame posed at its time and
     drawn at the size asked (`export3d.ts`, the view's `Scene3D`), H.264 by the webview's WebCodecs, MP4 by
     mediabunny (1.66.0, MPL-2.0), written by `export_bytes` (raw IPC);
   - [x] an exchangeable 3D animation format for further processing: glTF 2.0 (.glb, three's exporter), each
     part a node with its mesh, its poses at the frames an animation (scale 0 where it is not drawn);
   - [x] the exported animation checked against the playback in fabelica: read back, a video's frames and
     length, a glTF played and its parts' poses compared at each frame with what the view drew.

## MTP (branch `mtp`, issue #8)

A diagram of plant, logic and blocks of `Fabelica.Automation.MTP` is a PEA after VDI/VDE/NAMUR 2658
(Module Type Package), two ways with the same blocks, the same ids and the same recipe: **real**, its
logic exported as Structured Text / PLCopen XML onto a PLC whose OPC UA nodes the MTP fabelica writes
describes; **virtual**, fabelica itself the PEA, the model in real time behind its OPC UA server. Only
endpoint, namespace and node template differ in the MTP. The test POL is Recipol (RWTH IAT, MIT).
The handover (a spike that ran a recipe end to end, the plan, the standard) is issue #8.

Decided (2026-11-30, as the plan recommends): the blocks are in the Fabelica library (D1); the PLC
of phase 3 is a soft PLC on the VM (D2); a PLC's nodes are a STRUCT per block in `GVL_MTP` (D3).
2026-12-01: each sheet's newest edition at hand is the reference, sheet 3 its draft of 2019 (the 2020
file is damaged), and a second check beside Recipol is to be found (D4); Recipol's fixes go to the IAT,
as a PR and an issue, drafts shown first (D5).

Rules for every block: it goes through the ST and PLCopen export, and its C export gives cycle for
cycle what the run gives, before it counts as done. One table, `modelica/mtp.rs`, knows the
standard (each block's SUC path, each attribute's type, access and kind: Read, Held, Pulse,
AckAtStart, Const); the lifting, the server, the acknowledgements, the MTP writer and the PLC frame
all read it. A command is acknowledged by what runs the block (fabelica's server, the PLC frame),
not by the block. What rumoca and GALEC need: every clocked value assigned in the `when`, ports by
alias only (a clocked value read through an unclocked equation comes a tick late), plain variables
left of `=` in a `when`, no strings, no `div` of a variable, `Done`/`Fault` read with `pre`, the
blocks' Ts the export's cycle and the PLC task's.

- [x] **1 The library, PLC-ready.** `Automation.MTP`: Service (the full state machine, 16 states,
  its transient ones a cycle each; operation and source modes; CommandEn), Procedure,
  Ana/DInt/BinServParam (procedure and configuration parameters), Ana/Bin/DIntView,
  AnaProcessValueOut, AnaReportValue. Tests: the state machine through every loop and its refusals
  (the spike's sequence), parameters taken over as their procedure starts, modes and sources; the
  blocks exported as ST and PLCopen; their C export as the run, cycle for cycle; om-check alike.
  Done 2026-11-30, with the example DosingPEA (brought forward from 5: every part is in an example):
  OpenModelica computes it alike (26 signals, 498 inner variables within 8.6e-7 of their scale; it
  writes Batch's four constant Integer limits into no result). Found on the way: a part whose class
  binds a BooleanOutput or IntegerOutput (`Y = VOut`) could not be placed, the run's forcing switched
  it as a Real.
- [x] **2 The attribute table and the MTP writer** (offline): the structure from the diagram's
  instances and `connect`s, AML (CAEX 3.0) with UUIDv5 ids, the `.mtp` package (OPC zip) and a bare
  `.aml`; `--mo-export --to mtp`, File › Export MTP…, a lint. Done when Recipol reads it and a second
  export is byte for byte the first. Done 2026-12-01: `modelica/mtp.rs`, `--to mtp`, File › Export MTP…
  (endpoint as the coupling has it), the problems say what makes no PEA; `scripts/mtp-check.py`: Recipol's
  own parser reads DosingPEA's MTP. Recipol takes a configuration parameter, which sheet 4 (9.1.7) puts
  below its service, for a procedure (for D5's list). Valid against CAEX 3.0's schema (2026-12-01, `scripts/mtp-check.py --xsd`, AutomationML's XSD, not in the repository).
- [x] **3 A real PEA on the PLC:** done 2026-12-01: the lifting in the export, `frame_st`, the PLCopen
  writer's structures and frame program; the soft PLC's IDE imports and builds it, 0 errors; the frame's acknowledgement
  tested in C. Its structures as the frame program's variables, not a `GVL_MTP`: a PLCopen file's global
  variables are each vendor's own; the node template names them. The demo (its scripts outside the repository):
  DosingPEA's logic on the soft PLC, its plant in fabelica as the PLC's OPC UA client, Recipol runs Fill then
  Drain from the MTP pointed at the PLC (`scripts/mtp-e2e.py --pea`), every state seen, OK. Found on the way: a
  view has no Ts, the export asked for one. The blocks' attributes lifted to the FB's inputs and outputs,
  `TYPE`s, `GVL_MTP` and a frame program with conversions and acknowledgements; on the soft PLC, Recipol
  runs a recipe against the PLC while fabelica simulates the plant as its OPC UA client.
- [x] **4 A virtual PEA in fabelica:** the attributes as run inputs and server nodes in their MTP
  types, acknowledged after the tick that took them; `fabelica --mo-serve`; the same recipe against
  it, only the MTP changed. Done 2026-12-01 for the virtual side: Real time with the OPC UA server and
  `--mo-serve` lift the attributes (`mtp::lift_for_run`), their nodes as the MTP names them in MTP types,
  acknowledged after the tick (`mtp::acknowledged`, `opcua::acknowledge`); `scripts/mtp-e2e.py`: Recipol runs
  Fill then Drain on DosingPEA, OK. Recipol reads a parameter's value as an integer only (for D5's list).
  The same recipe against the PLC: with phase 3's demo.
- [x] **Monitors** (brought forward, 2026-12-01): AnaMon (sheet 3, table 25: six limits, each enabled by the
  PEA, set by the POL, active beyond it) and BinMon (table 35: flutter, counted once a cycle). A written
  attribute may start at a parameter of its block (VAHLim at AHLim): the lifting gives it as the input's start,
  the PLC frame as its structure's initial value; the table's test holds it against the library.
- [ ] **A second check (D4):** `scripts/mtp-compare.py` against MTPPy's example MTPs (github.com/p2o-lab/MTPPy,
  2026-12-01). MTPPy writes an older edition (CAEX 2.15: `OperationElement/AnaServParam`, `ServicesSet`,
  `ServiceProcedure`, `HealthStateView`, `Sync`); ours follows sheets 1 and 4 of 2022 (CAEX 3.0: `ServiceElement/
  ParameterElement`, `ServiceSet`, `ProcedureHealthView`, the Apply mechanism). By sheet 4 (2022) the table
  gained (2026-12-01): ServiceControl's `CommandInt`, `ProcedureInt` and the PEA's logic's mode requests
  (`StateOffAut` … `SrcExtAut`, with `ModeByLogic`/`SourceByLogic` its channels; tables 2, 3, 13), the parameters'
  `OSLevel`, `VInt`, `ApplyInt` and the same requests (table 16), the procedure's `CommandInfo` and `WQC` (table 15),
  the views' `OSLevel` (sheet 3: OSLevel and WQC). Left for phase 6, as the plan has them: `Sync` and the
  service-wide `ProcParamApply*`/`ConfigParamApply*`, `ReportValueFreeze`, the operator interaction (`PosTextID`,
  `Interact*`: text lists, a STRING), the texts (`VState0/1`, TagName). The class libraries in the file (2026-12-01):
  each class the MTP names, nested as its path has it, a data assembly's with its attributes and below its
  parent (`mtp::libraries`); every path resolves (`an_mtp_carries_the_classes_it_names`), CAEX 3.0 schema valid.
- [x] **5 Example and manual:** DosingPEA (tank, pump, valve, level; dosing and draining), how-to,
  reference, explanation. The Signals tab groups a PEA's MTP attributes by block, folded at first; a run's
  first plot leaves them out (4.5, 2026-12-01).

## Material flow (branch `rapier`, fabelica#29 P2)

Workpieces as rigid bodies of [Rapier](https://rapier.rs) (rapier3d 0.36, glam vectors,
`PhysicsWorld`), stepped beside rumoca as a third `Side` (cosim.rs). Decided by the user
2026-12-11 over an own discrete-event engine. A spike (scratchpad) showed: a belt as a contact's
tangent velocity carries a box at exactly its speed; a sensor collider's collision events time a
light barrier to a step of 1/240 s; two runs alike bit for bit; 3 to 9 µs a step.

Stage 1 (this branch):

- **Parts, package `Handling`**, as its others: a MultiBody `frame_a` (z up, mm), a 3D look,
  kinematic in Modelica. `Conveyor` exists (Run, Speed, Length, Width, Height; frame_a at the
  belt's start on the floor): Rapier takes each as a belt, its speed `Run`·`Speed` along frame_a's
  x. New: `WorkpieceSource` (a cube of Size and Mass let go at frame_a every Period s, or at each
  rising edge of `Release`; `Count`), `WorkpieceSink` (a catch box at frame_a, takes away what
  falls in; `Count`), `LightBarrier` (a beam across at frame_a; `Blocked`).
- **Signals**: a part's outputs come from hidden variables (`FlowCount`, `FlowBlocked`) that
  prepare.rs binds to the run's inputs `flow__<inst>__<x>` by modifiers, as `chip_pulls` does an
  MCU pin's pads; prepare.rs also lists the flow parts (inst, kind) for the run.
- **FlowSide**: made at the run's start where a source is, from the frames' `r_0` and `R.T` (read
  from the session) and the parts' parameters (their 3D look's values, `Shaped`); stepped in fixed
  substeps of 1/240 s since t0 up to each step's end, reading the belts' Run and the sources'
  Release at the step's start, setting the counts and barriers as inputs for the step. A preview
  builds none.
- Stage 2 (done): the workpieces in the 3D view. FlowSide records each step's workpieces (id,
  middle, quaternion, edge) per run (`flow::RECORDS`, each owner's last flow run, let go with its owner's thread); `mo_workpieces(run, at)`
  gives those of a time; View3D asks for them with each pose and keeps a cube mesh per id, drawn
  apart from the parts' poses (they move while every part stands).
- Stage 3 (done): statistics. A source's arrivals Fixed, Exponential (a Poisson process) or
  Uniform (Period ± Spread), each from its own SplitMix64 stream (the run's seed `--seed` xor the
  instance name's hash), its due arrivals waiting while its place is taken (counted as `blocked`).
  From `--warmup` on, the side sums up per substep (time in system, blocked, barrier occupied)
  and per workpiece (release time → lead time at its sink); `flow::stats` gives them, `--mo-run`
  prints them as `flow`, the log as a line; `--replications R` runs seeds S … S+R−1 and sums up
  each number with a 95 % confidence interval (`replications_summary`, Student's t).
- Stage 4 (done): a line with stations. `Distribution` (Fixed, Exponential, Uniform) for a
  source's arrivals and a station's times. A `Station` takes the workpiece whose middle reaches its
  place by making it kinematic where it is (the ones behind queue on the running belt: the buffer),
  processes it for a drawn time (paused while down: failures after an exponential operating time,
  MTBF, repaired in one with mean MTTR) and makes it dynamic again; blocked only while what it let
  go does not move (held up ahead), starved otherwise. A `Cylinder` of a flow diagram is a
  kinematic body at its rod's end (`Plate`), moved where the model has frame_b, one step later:
  the model's logic pushes the workpieces (a diverter). Workpieces have a kind (1, 2: `Share2`),
  a barrier's `Kind` says it, the 3D view colours it, sinks count kind 2. Example SortingLine.
- B1 stage 1 (#34, done): the machines' moving parts as kinematic bodies (`Mover`, on one of
  their part's frames, read each step as r_0 and R.T, interpolated over the substeps by
  `Pose::lerp`, the new quaternion's sign set to the last one's, else Rapier takes q to −q for
  a whole turn back): a Cylinder's plate, a RotaryTable's plate, a LinearAxis's carriage, a
  Swivel's arm; a `StarWheel` (convex wedges from its axis to its rim, the pockets cut out) and
  a `Guide` (a box, or ring pieces of 5° at most) on any frame. A workpiece class has a
  `Friction`; workpieces take the lower of theirs and what they meet's (`Min`), so a bottle's 0.3
  on a belt's 0.8 does not tip it (μ > r/h tips). Example StarWheelTransfer.
- B1 stage 2 (#34, done): sensors and workpiece data. A `Proximity` sensor casts a ray along its
  x each substep (Rapier's query pipeline, sensors left out; an inductive one's predicate takes a
  metal workpiece only, the class's `Material`); a `Camera` and an `Rfid` head are fields as a
  barrier's beam (`Counter.what`), present only for a workpiece, not a machine part in the field;
  tags are a map by workpiece id, written at a step's start on Write's rising edge. A `Filler`
  with `Hold = false` fills the workpiece under it without taking it (`under`), for a star wheel's
  pocket. Example FillingTurntable.
- B1 stage 3 (#34, done): gripping and assembly. A `Gripper` follows its frame_a (as a mover, no
  collider of its own): Close's rising edge takes the dynamic workpiece nearest its fingers' middle
  (40–100 mm along x, within its open jaws, ±20 mm) and holds it kinematic at its pose in the
  gripper's frame; Close falling lets it go, and `join` sets it straight on a workpiece whose top
  it is on (a fixed impulse joint, contacts off; `joined` by the lower one's id). Sensors see an
  assembly as its root (`root`), a sink takes it whole. Class `Cap`; example CappingTurntable.
- B1 stage 4a (#34, done): a `Fixture` of one's own shape: its `File` (an STL, binary or ASCII;
  beside the diagram, modelica://, file:///) read in prepare.rs (`class_file::shape_file`), a
  one-sided triangle mesh (`ORIENTED | FIX_INTERNAL_EDGES`: a two-sided thin plate let a cube sink
  to its middle; a mesh of negative volume turned) on a mover on its frame_a; its look a
  FixedShape of the same file, which View3D takes by the part's `File`; its `Friction`. SortingLine's chute.
- Then (open): a worker as a resource, setup times, priorities in a buffer; FMI (#29 P1) to put
  a plant's model into the line.

## Phases

1. ✅ Fork; rumoca steps a fluid network with stream connectors.
2. ✅ `.mo` diagrams: lossless open and save, Modelica symbols, colored connections, legend;
   placing (library panel, dialog), connections, inspector, copy and paste with connections.
   Views of the open element: Diagram, Icon (drawn, written as the Icon annotation), Text.
3. ✅ The Fabelica library on Modelica.Fluid (boundary, mass flow source, pipe, control and on/off valve with
   actuator, pump, tank, drum, heater, heat exchanger, transmitters), media per net (net
   element); runs with rumoca; plots in panes by unit, a Variables panel, arithmetic in traces. A
   diagram compiles with its folder's other models, the MSL and the project's library folders.
   Moist air (Modelica.Media.Air.MoistAir) runs in the library's parts: the air-to-water heat pump's
   evaporator takes the heat of what condenses (AirSourceHeatPump). Open: frost on the fins and defrosting.
4. ✅ Stepped runs: pacing, pause, stop, until stopped, live values, operator controls at the
   input connectors, snapshots. Open: a recorded run as a result tab of its own.
5. ✅ OPC UA server and client, both with login and encryption; the client browses the server
   and assigns its variables to signals; node ids by template and per signal; all in the
   project's `fabelica.json`. Open: server and client at once. ✅ PROFINET through pn-device-sim's
   stations (channels assigned per signal); open: starting pn-device-sim from fabelica.
6. ✅ The window's modes (Design, Simulate, Real time) with library and inspector panels.
7. ✅ Co-simulation: a SPICE schematic with port labels is a block in a diagram, stepped by
   ngspice with the model (signals in and out; several blocks as subcircuits of one deck). Open:
   electrical connectors across the solvers.
8. ⏳ MCU blocks (spike, branch `mcu-block`): `<Class>.mcu.json` in the diagram's folder (chip,
   firmware, pins; with MicroPython as the firmware, `main`: the program, run over the USB REPL
   as `mpremote run` does) is a block whose firmware runs in an emulator of its chip, stepped with
   the model as a SPICE block is (the same stub, `spice__` signals and exchange). An input is the
   voltage on its pin, held over the step (ADC pins GP26-GP29 converted, others a logic level),
   an output its pin's mean voltage over the step. The RP2350's Arm core runs in rp2350js (with
   fabelica's fixes, `scripts/rp2350js.patch`: its double coprocessor, FP context, `blx lr`,
   UMAAL, the QSPI flash's command framing, ...), bundled into the app as `rp2350js.cjs` by
   `scripts/rp2350js.sh`, in a node process of its own: the computer's Node.js 18 or later, else
   Node.js 26 LTS downloaded once into the app's data folder (`FABELICA_NODE` names one;
   `FABELICA_RP2350JS` a built rp2350js checkout to try instead). A block that names no firmware
   runs MicroPython 1.29.0's official build (the Pico 2 W's with a network), downloaded so too;
   each download is held against its SHA-256 in `mcu_block.rs` (`mcu_downloads_are_the_published_ones`).
   UART0, the program's prints and its errors go to the run's log (`Tick::log`, the first 5000
   lines); a firmware for another chip (a Pico's RP2040 UF2) is said before the run. The other
   `.py` files beside a program go onto the chip's file system first; a program, module or
   firmware saved during a run restarts its chip with it, the plant going on (developing in VS
   Code beside a Real time run); a traceback in the log opens its line in VS Code (`open_source`).
   The library's `Electronics` (scripts/library.py) are the parts at a chip's pins, Pin in V:
   sensors in their circuits (PT1000 and NTC in dividers, potentiometer, push button, a ratiometric
   pressure sensor, a 4-20 mA loop's shunt) and what an output drives (LED, relay module, hobby
   servo, MOSFET stage), an output pin's mean taken as the duty of a 3.3 V push-pull source; the
   examples `Pico*` (theme Microcontrollers) run them, each program in a folder of its own. An
   input pin's pull resistor as its program sets it (the pads register, `Pin.PULL_UP`) comes back
   with each step and goes to the part at the pin, a GPIOInput's or a PushButton's `ChipPull`, by
   a modifier prepare.rs gives it (`chip_pulls`, fabelica#28); a pin nothing in the model is at
   reads its pull in the bridge, at once, and floating the mains' 50 Hz, as does a part's pin. The
   block's `stepping` A2 has the erratum E9: the bridge latches an in pin held by its leak (above
   1 V at a step's start, until below 0.8 V) and says so with its pull (4 more); GPIOInput then leaks
   up to 120 uA towards 2.2 V. The latch is the bridge's, not the model's: a relation of a floating
   pin's voltage raised no event in rumoca, and the leak's two solutions left the solver at the low one.
   An in pin's pad also says the shares of the step the chip drove it high and low and its drive
   strength (`mcu_block::PAD`, four numbers a pin); a GPIOPin (GPIOInput extends it) drives its
   circuit with them behind 200 Ohm mA over the drive strength: open drain, a pin that is an output
   and an input in turn. rp2350js resets the pads as the RP2350 does (0x116, 4 mA; the patch). While both cores sleep (WFI/WFE, no PIO running)
   the bridge jumps to the clock's next alarm, at most to the step's end (the same edges, bit for
   bit): firmware that waits for its timer keeps real time (paced at 1, steps of 100 us: no
   overrun, `mcu_blocks_keep_real_time`; unpaced about 8 times real time in C, 3 in MicroPython),
   a busy loop without a sleep does not (0.6). `"network": "nat"`: a Pico 2 W's WiFi
   (rp2350js's CYW43 model) on a user-mode network (`mcu_net.js`, as a virtual machine's NAT: DHCP gives it
   10.0.2.15, 10.0.2.2 is this computer, TCP and UDP on its sockets; answers in real time, so a
   run with it belongs to the paced mode). Open: inbound connections, a closed deterministic
   network in fabelica (smoltcp) with its OPC UA server as a peer, a chip's pins in a SPICE block for timing in microseconds (an output a 0/3.3 V source with its
   drive's resistance switched at the step's edges, PWL; an input high-impedance with its
   thresholds or the ADC; ngspice in small steps, its node's edges back to the chip a step later:
   servo pulses, an HC-SR04's echo, RC filters, a relay coil's flyback),
   snapshots of the chip (rp2350js serializes), node bundled or rp2350js's C build.

Solvers: a run takes the explicit solver (rk, the fastest) unless its model's experiment asks
for another, `experiment(__fabelica_solver = "bdf")` (or "auto"), set in the model's
properties: a stiff model (a fast controller, MSL's HeatingSystem, RoomCO2WithControls) needs
the implicit BDF. Known limits: rumoca reproduces only part of the MSL (its blocks run, Fluid partly,
see Build); icons are edited as lines, rectangles and ellipses (moved ones keep their colors); a
package's diagram finds its package's classes by their full names only.

## Build

rumoca is a git dependency (crates.io has only 0.7), patched in `src-tauri/Cargo.toml` to the
branch `nomosim` of our fork (github.com/mprotogerakis/rumoca: upstream `main` plus our fixes). The fixes let MSL media run that upstream
refuses: a loop or comprehension binder shadows a local of its name (IF97 `cond_dTp`); a
function value only some paths assign starts from zero (IF97 `boilingcurve_p` returns `bpro`
with `bpro.cv` unset; MLS 12.4.4 calls that undefined, rumoca an error);
`Modelica.Utilities.Streams.error` is `assert(false, ..)`; a `while` without a static bound runs
at most 10000 passes (Brent's `solveOneNonlinearEquation`). The test
`msl_media_and_solvers_compute` guards them. With them MSL's DrumBoiler (IF97 water and steam)
runs; Fluid tanks, valves, pumps and pipes run with constant-property water, IF97 steam and gas
(DryAirNasa, MoistAir) volumes initialize, RoomCO2 and HeatingSystem (BDF) run; a class redeclare's own
modification (`redeclare model M = Base(a = 4)`) is lost (upstream too): use a short class
`model B4 = Base(a = 4)` instead. On the nix-darwin Mac:
`nix shell nixpkgs#cargo nixpkgs#rustc nixpkgs#pnpm`; tests need `NGSPICE_LIB` (a libngspice,
e.g. the one `scripts/macos-release.sh` builds).
