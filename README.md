# <img src="docs/img/logo.svg" alt="" width="40" align="absmiddle"> fabelica

*fabelica was called nomosim until version 0.2.15. An installed nomosim updates itself to fabelica; a project of nomosim's is converted when one of its diagrams is opened (its originals kept in `.nomosim-backup`).*

**fabelica simulates process plants for virtual commissioning, and circuits.** You draw a plant from
tanks, valves, pumps, drives, heat exchangers, reactors and columns, run it in real time, operate it
by hand or couple it to a PLC over OPC UA or PROFINET and to other systems over MQTT, analyze its control loops, and export its
controllers as code for a PLC. A plant is a Modelica model, compiled and run by
[rumoca](https://github.com/CogniPilot/rumoca); a circuit is a schematic in the `.asc` format, run
by ngspice. The app is a Rust core with a React frontend (Tauri 2).

> **📖 Documentation: <https://fab21-hochschule-dusseldorf.github.io/fabelica/>**: tutorials, examples,
> how-to guides and a reference, with pictures made by the app itself.
> **⬇ Download:** [latest release](https://github.com/Fab21-Hochschule-Dusseldorf/fabelica/releases/latest)
> (macOS on Apple Silicon, Windows x64).

fabelica grew out of the circuit simulator [nomospice](https://github.com/mprotogerakis/nomospice) and
is developed independently. The third-party components it contains (among them ngspice, rumoca and
the Modelica Standard Library) are listed with their licenses in [NOTICE.md](NOTICE.md) and
[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt); NOTICE.md also says where its own symbols and
models come from. It ships no files of other simulation or automation products.

## What it does

### Process plants (Modelica)

- **Diagrams of plants.** Parts are placed from the Component Library, by a quick search where you
  double-click, or by dragging them from the library panel; each shows its connectors and, for many,
  what it does (a valve's characteristic, a pump's curve). Connections take their color from what
  they carry: fluid, analog or binary signals. A diagram is a `.mo` file any Modelica tool reads; one
  that extends a base shows the base's parts and connections greyed, its own drawn to them.
- **The Fabelica library**, bundled: process parts on `Modelica.Fluid` (vessels, valves, pumps,
  pipes, heat exchangers, separators, reactors, a column, combustion, refrigeration), heat (walls,
  radiators, rooms), drives, controllers, interlocks, step chains, sequences with branches (drawn as
  an SFC, exported to a PLC as they run) and measurement chains, and the media of a net. Its
  parameters and signals are in plant units (bar, °C, %, m³/h, mm, kW).
- **Three modes.** *Design* to draw, *Simulate* to run the experiment and plot it, *Real time* to
  run it paced, with live values and faceplates on the diagram and its inputs at hand; snapshots to
  start a run from.
- **A PLC in the loop.** fabelica is an OPC UA server for a PLC, a client of one, each coupling
  signal a node, and the plant behind a PLC's PROFINET IO devices (simulated by pn-device-sim), each
  coupling on or off beside the others, an input fed by one of them. The model's MQTT blocks
  (Subscribe, Publish, Connection) exchange messages over a broker: a fleet manager, a robot.
- **Controllers as code.** A diagram of controllers and logic exports as C for a microcontroller or
  as IEC 61131-3 Structured Text for a PLC, as text or as PLCopen XML.
- **Diagrams as FMUs.** A diagram exports as a Functional Mock-up Unit of FMI 2.0 or 3.0, for
  co-simulation and model exchange in other tools, with its C sources and a binary for the computer
  it is exported on; each release carries every example as FMUs for Windows, Linux and macOS. An
  FMU of another tool runs as a block of a diagram, and a controller exports as an FMU for a target
  that links it statically.
- **A microcontroller in the loop** (in the making): a Raspberry Pi Pico 2's firmware, a
  MicroPython program or a C build, runs as a block of the diagram in an emulator of its RP2350,
  its ADC and PWM pins on the plant's signals, a Pico 2 W's WiFi on a network to this computer.
  Node.js and MicroPython are downloaded on first use where the computer has none. The library's
  Electronics are what sits at its pins (PT1000, NTC, potentiometer, button, pressure sensor,
  4-20 mA shunt; LED, relay, servo, stepper, ultrasonic sensor, MOSFET stage), sensors and displays on
  its I2C, SPI and one-wire lines that its program reads with its usual drivers (BMP280, MPU6050,
  MAX31865, DS18B20, DHT22; an SSD1306 OLED, an LCD1602, WS2812 LEDs, a seven-segment digit, their
  picture on their symbols), its pins' pull resistors and output stages as circuits (the RP2350 A2's
  erratum E9 too), a logic analyzer's record of its pins for latency and jitter; a run from a
  snapshot goes on with its chips where they were; sixteen examples to start from, a new block from
  the library's *Pico 2* entry. Its MicroPython
  program can be debugged in VS Code, breakpoints and variables, with GHI Electronics' MicroPython
  Debugger in Fab21's fork, which reaches the emulated board over the network.
- **Model predictive control**: an MPC of the plant's own model, a linear MPC made from a
  linearization, and an APC process that runs the plant's model beside a PLC.
- **Linear analysis**: analysis points on signals, an operating point where the run is (or its
  steady state), Bode, step, Nyquist, poles and zeros, exact through dead times; the matrices for
  other tools.
- **Requirements**: what a plant and its controllers are to do, as blocks in the diagram (a
  condition that always holds, a value in its range, a response within a time, a value settled near
  its set point). Each run gives each one its verdict: on the diagram as it goes, in Problems, and
  on the command line (`--mo-run --verify`, its exit code), for a check in CI or for grading a
  submission.
  They are proven too (`--mo-prove`, or the Requirements tab): over the run for every input in a
  range, or for all time by induction, with invariants z3 checks (cvc5 beside it where installed);
  a violation comes as a counterexample the simulator confirms, a requirement not proven with the
  reason. A linear loop gets a stability certificate, a nonlinear one a Lyapunov function; invariants
  and assumptions are blocks of their own, and a language model may propose invariants.
- **Machines in 3D**: Modelica's MultiBody parts and the library's Handling assemblies (conveyors,
  cylinders, swivels, grippers, linear axes, rotary tables) drawn in a 3D view as the run moves
  them, in looks of OpenSCAD (bundled; fabelica evaluates the files itself and exports a part as an
  exact STEP or STL solid) or from CAD files (STL, STEP); a part coloured by a value, with its legend.
  A part is picked, moved and sized in the view, its start
  checked before a run; a run plays back and exports as an MP4 video or a glTF scene.
- **Material flow**: workpieces as rigid bodies (Rapier) beside the model, cubes or classes of
  their own (a bottle with its look and its content): sources with random arrivals, belts, light
  barriers that tell kinds and contents apart, stations with processing times and failures, fillers
  the model fills, cylinders that push them off, bins; rotary indexing tables with star wheels, guide
  rings and lead-ins, grippers that carry workpieces and set a cap on a bottle, proximity sensors,
  cameras and RFID heads, fixtures of an OpenSCAD, STL or STEP file's shape; buffers with a capacity,
  setup times between kinds, a pool of workers the stations share, stoppers that merge two lines, a
  workpiece's attributes a light barrier reads. The model sees and steers them
  as a PLC would; a run's statistics give throughput, lead time, work in progress, each station's
  busy, blocked, starved and down shares, from a warm-up on and over replications with 95 % intervals,
  and how deep the physics let a workpiece into a part. The parts may be at any depth of the model:
  a factory of stations, each a model of its parts, arrays of them, mobile robots carrying workpieces
  between them, is one world. The example *B1Station* is the Fab21 model factory's bottling station,
  its parts the library's (*Fabelica › Handling › Fab21*).
- **Process equipment assemblies (MTP)**: a diagram with the library's MTP blocks (services, procedures,
  parameters, indicators after VDI/VDE/NAMUR 2658) is a PEA; its MTP is exported for a process
  orchestration layer. Its logic runs on a PLC (Structured Text or PLCopen XML with the PEA's frame), or
  fabelica itself is the PEA behind its OPC UA server. A recipe drawn in its diagram (ServiceSteps that
  call its procedures) is simulated with it and exported as BatchML for the POL.
- **Identification**: parameters marked in a diagram are fitted to measured data.
- **Learned controllers**: a small neural network corrects a controller's output, its weights
  trained on the diagram itself by an evolution strategy (CMA-ES) over scenarios you give; it
  runs and exports like any other controller.
- **Modelica libraries**: the Modelica Standard Library 4.1.0 comes with the app; folders of your
  own and libraries from GitHub are added per project or for all of yours, at a version each; a
  diagram's `uses` annotation is held against what is loaded.
- **Text beside the diagram**: the model as Modelica text, with completion, problems as you type,
  and the compiler's diagnostics at their place.

### Circuits (ngspice)

- **Schematics** in the widespread `.asc` format (every unknown line kept), symbols in `.asy`,
  netlists opened as schematics; hierarchy by block symbols.
- **Analyses**: `.tran`, `.ac` (Bode, Nyquist, Nichols, group delay), `.dc`, `.op`, `.noise`, `.tf`,
  `.pz` with a root locus, `.sens`; `.step` sweeps and Monte Carlo; `.meas`; a result tab per
  analysis; Live mode re-runs on every edit.
- **Click to probe**: a wire for its voltage, a part for its current, a pin for its own; expressions
  over them; an FFT, cursors, averages and integrals; SVG, CSV and `.raw` export.
- **Forms instead of syntax** for sources, analyses and directives, each showing the SPICE text it
  writes; typing SPICE works everywhere.
- **Model libraries**: your own folders and the freeware Micro-Cap 12 library; libraries found on
  the computer are listed switched off until you switch them on.
- **Laplace sources, behavioral sources, transmission lines, logic gates**, and SPICE circuits as
  blocks of a Modelica diagram.

### Common to both

One document per window, a menu bar that shows the items of what the window holds, version history
with git, crash recovery for unsaved work, light and dark theme, automatic updates, and an MCP
server for AI assistants (`fabelica --mcp`). The command line runs, checks, tests, linearizes and
exports a diagram without a window: parameters and inputs given, a test file's cases with points
(also in the Tests tab), the solver's statistics, explicit and implicit Euler for teaching.

## What it does not do yet

fabelica is young, and so is its Modelica engine. Know this before you depend on it:

- **Not every Modelica model compiles.** rumoca does not cover everything the Modelica Standard
  Library and other libraries use. The bundled examples and the Fabelica library run; a model of your
  own may stop with a compiler message, and many third-party libraries do not compile yet. The
  manual's [page on rumoca](docs/explanation/rumoca.md) says what is known.
- **A model that does not start is hard to diagnose.** A failed initialization is reported in the
  compiler's terms, not always at the part that causes it.
- **Some models run slowly or stop.** Events that chatter (a valve or a pump at zero flow, a port
  above a tank's level) can slow a run by orders of magnitude; a step that does not return is ended
  after 30 seconds and said.
- **Results are checked against one other tool.** 38 of the examples (all
  but the inverted pendulum and the circuit in a plant) were compared with OpenModelica: all translate there, and the plants' steady and smooth behaviour
  agrees to a thousandth of a signal's scale. The comparison found four defects of fabelica's at
  events and dead times, all fixed since. The manual's
  [account of the comparison](docs/explanation/openmodelica.md) has the numbers. Nothing beyond those
  examples is checked.
- **Platforms.** Releases are an app for macOS on Apple Silicon and an installer for Windows x64.
  Neither is signed with a developer certificate: macOS and Windows ask before they open them the
  first time ([Install](docs/install.md) says how). Linux and Intel Macs build from source.
- **A microcontroller is emulated, and in part.** An MCU block runs a Pico 2's firmware in an
  emulator of its RP2350, on its Arm cores only (not its RISC-V ones). Its timing is the emulator's,
  close to the board's but not cycle-exact; only signals cross, an output pin as its mean over the
  model's step (a servo takes each pulse's width; the logic analyzer has each edge to 10 ns). A C
  firmware's output over USB is not shown yet. The first run downloads Node.js (some 60 MB, where
  the computer has none) and MicroPython, once: it needs the Internet then.
- **A proof covers the model, and not always.** What `--mo-prove` proves holds for the model as
  fabelica reads it, not for the plant it stands for. Many requirements end "not proven", z3 not
  deciding in its time; plants with fluid nets are proven over their run, for all time only in part
  (one batch plant after it comes to rest). A run's verdict is no proof at all: it holds for the runs
  made.
- **The first compile after a start** reads the libraries and takes some seconds; the toolbar says
  what the start is doing.
- **Material flow is young.** Workpieces are boxes or standing cylinders to the physics (any look),
  their edges rounded; the drives are kinematic (they go where the model says, whatever their load);
  no bulk material.
- **Libraries from GitHub** are taken from public repositories only.
- **Exported code** is not verified or certified, and not made for safety functions.
- **MTP** covers services, their parameters and indicators, not yet the active elements (valves, drives,
  the PID controller), interlocks, the operator's pictures or alarms. It is checked with one POL
  (Recipol), not imported into a process control system.

Problems and wishes: the [issues](https://github.com/Fab21-Hochschule-Dusseldorf/fabelica/issues).

## Documentation

**<https://fab21-hochschule-dusseldorf.github.io/fabelica/>**: tutorials, examples, how-to guides, a
reference and explanations ([Diátaxis](https://diataxis.fr)), with screenshots made by the app itself
(sources in [`docs/`](docs/index.md), see [How this documentation is made](docs/documentation.md)).
The app brings the manual along: **Help → fabelica Manual**.

## Download

[Releases](https://github.com/Fab21-Hochschule-Dusseldorf/fabelica/releases): a macOS app (Apple
Silicon, macOS 13.3 or later) and a Windows installer (x64), built by this repository's workflow.
Both include ngspice, the Modelica Standard Library and the manual; [Install](docs/install.md) says
how to open them the first time. The app looks for a newer release at startup (status
bar: *Update x.y.z*; *Check for Updates…* in the menu) and installs it after asking; updates are
signed and verified against the key built into the app.

## Build from source

| | |
|---|---|
| ngspice shared library | macOS `brew install libngspice` · Debian/Ubuntu `apt install libngspice0` · Windows: `NGSPICE_LIB=…\ngspice.dll` |
| Build | Rust (stable), Node ≥ 20, pnpm |

ngspice is loaded at runtime (`NGSPICE_LIB`, next to the executable, Homebrew/Linux paths, or the
system loader); its XSPICE code models are loaded too, which vendor macro models need.

```sh
pnpm install
pnpm tauri dev                                        # the app
pnpm tauri dev -- -- examples/LevelControl.mo --run   # open a diagram and run it
cd src-tauri && cargo test --release                  # the core's tests (a release build: plants run in them)
python3 scripts/corpus.py check                       # the examples' results against those recorded
pnpm tauri build                                      # installers
node scripts/licenses.mjs                             # after dependency changes: THIRD-PARTY-LICENSES.txt
scripts/rp2350js.sh                                   # after changing scripts/rp2350js.patch: the MCU blocks' emulator
SKIP_CORPUS=1 scripts/macos-release.sh                # the macOS app with its own ngspice, as the build workflow makes it
scripts/windows-release.sh                            # Windows installers, built on a Windows machine over ssh
NOTES_FILE=notes.md scripts/publish-release.sh        # a release of the workflow's installers, with its updater files
```

[ARCHITECTURE.md](ARCHITECTURE.md) says how the parts fit together.

## Command line and MCP

```sh
fabelica plant.mo --run                        # open a diagram and run it
fabelica --mo-run plant.mo tank.Level          # run it without a window, print values as JSON
fabelica --mo-run plant.mo --param t1.A=0.3 Y  # with a parameter of its own for this run
fabelica --mo-test tests.json --lib submission # a test file's cases against a submission, with points
fabelica --mo-run line.mo --warmup 10 --replications 10   # material flow statistics, 95 % intervals
fabelica --mo-lin plant.mo --in U --out Y      # linearize it
fabelica --mo-export plant.mo --to st          # export its controllers as Structured Text
fabelica --lib-install owner/repository        # install a Modelica library from GitHub
```

```json
{ "mcpServers": { "fabelica": { "command": "/path/to/fabelica", "args": ["--mcp"] } } }
```

The MCP tools take Modelica diagrams (`modelica_examples`, `modelica_library`, `modelica_check`,
`modelica_simulate`, `modelica_prove`, `modelica_linearize`, `modelica_test`) and SPICE schematics
(`simulate`, `netlist`, `read_schematic`, `write_schematic`, `library_search`, `library_get`,
`examples`). The manual's [command line page](docs/reference/command-line.md) has every option.

## License

AGPL-3.0-or-later (it includes code from OpenPCB). Third-party software and its licenses:
[NOTICE.md](NOTICE.md) (overview) and [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) (every
component with its full license text); in the app under About (ⓘ in the toolbar).

The code that the code export writes from a model is not under the AGPL: use it and pass it on under
terms of your choice ([EXPORT-EXCEPTION.md](EXPORT-EXCEPTION.md), an additional permission under the
license's section 7; what comes from others in it keeps their terms).

fabelica comes without warranty of any kind, as its license says (sections 15 and 16). It is a tool
for teaching, study and engineering work; neither the program nor its library is verified or
certified. What a simulation shows, and the code the code export writes, is yours to check before
anything depends on it, and it is not made for safety functions.

fabelica was written with the help of AI coding assistants, directed, reviewed and tested by its
author.

LTspice is a trademark of Analog Devices, Inc.; Micro-Cap is a trademark of Spectrum Software; MATLAB
is a registered trademark of The MathWorks, Inc. fabelica is an independent project, not affiliated
with or endorsed by them, and ships none of their files. It may read and write the LTspice file
formats for compatibility and import the Micro-Cap library.
