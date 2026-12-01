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
EdgeDetector, StepChain) in Automation.Logic, the measurement as the PLC sees it (SensorLag, Transmitter, Noise, Quantizer) in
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
   examples `Pico*` (theme Microcontrollers) run them, each program in a folder of its own. While both cores sleep (WFI/WFE, no PIO running)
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
