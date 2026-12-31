# Modes, views and panels

A Modelica diagram's window has three **modes**, chosen in the toolbar: what a run is and what the window shows. In Design the diagram has three **views**. A SPICE schematic has neither: it is the schematic, its symbol and its netlist, as before.

## Modes

| | Design | Simulate | Real time |
|---|---|---|---|
| for | drawing the diagram | the experiment: a run to its StopTime, then its curves | running the plant: paced, until stopped, operated by hand or by a PLC |
| left | Library and Model | Model · variables | none: the diagram gets the room |
| centre | the diagram (or its Icon, its Text) | the plot (no diagram) | the diagram, live, with faceplates; the plot above it as a trend, or in a window of its own |
| right | Properties | Properties | none |
| bottom panel | closed on entering | as it was (Signals closed) | Signals when the run has signals; at most a fifth of the height (Linear analysis: as dragged) |
| a run | **Run** switches to Simulate | to the experiment's StopTime | until **Stop**: `Interval` after `Interval` |
| pacing on entering | as set | off (as fast as it computes), unless a run goes on | 1 × if it was off |
| Coupling | | | the toolbar's coupling, [OPC UA](opc-ua.md) or [PROFINET](../how-to/profinet.md) |

A run under way goes on when the mode changes, at its own pace; the next run is the new mode's.

### The toolbar of a Modelica diagram

| Item | Does |
|---|---|
| Design · Simulate · Real time | the mode |
| Diagram · Icon · Text | the view (Design only) |
| **Run** (++cmd+enter++) | compiles and runs the diagram (in Design: switches to Simulate first) |
| **Halt** | while it compiles: stops it |
| **Stop**, **Pause** / **Continue** | while it runs |
| Pacing | simulated seconds per second: off (as fast as it computes), 0.1, 0.5, 1, 2, 5, 10, 60, 600 ×; changes a run under way too |
| Coupling | (Real time) the coupling dialog: [OPC UA](opc-ua.md) server and client, [PROFINET](../how-to/profinet.md), each on or off, side by side; reads the couplings on, *Server :port · Client · PROFINET*; not while a run goes |
| Snapshot (camera) | (Real time) keeps the run's state now, named by its time |
| plot window | (Real time) the plot in a window of its own; closed, it is back above the diagram |
| Start a run from | (Simulate, Real time, when there are snapshots) *from the start*, or a snapshot |
| clock | the run's simulated time, h:mm:ss.s; a `!` after it: steps took longer than their paced time (hover: how many) |
| Select, Move, Connection, Component | (Design) the drawing tools; in the Icon view Line, Rectangle, Ellipse, Polygon, Text instead of Connection and Component |
| Rotate, Mirror, Duplicate, Delete | not in the toolbar, which keeps to one row: a part's context menu, the Edit menu and their keys (++cmd+r++, ++cmd+e++, ++cmd+d++, ++delete++; ++f5++ in a schematic: delete by clicking) |
| Search (++shift+cmd+p++) | the command palette: [every command, panel, setting and example](#search-settings-and-export) |
| Bottom panel (++cmd+l++) | the bottom panel |
| Settings (++cmd+comma++) | [Settings](#search-settings-and-export), every setting in one window |
| Manual (++f1++) | this manual; ++question++ shows the quick reference, a short list of the keys, the open document's kind first |

### Design

- Place a class: the Component Library (++p++, ++f2++, ++cmd+k++), the quick search (double-click an empty spot: typed words, ++enter++ places the best there), a click on a class in the Library panel (it follows the mouse; each click puts one down) or a drag from it (it lands where dropped).
- Connect: the Connection tool (++w++) from a connector over corners to a connector. Connecting two domains is refused. A connection is drawn in its domain's color (fluid thick, signals thin, binary dashed); the sheet's main physical domain in black or white; the legend at the top left lists the domains used.
- Every part's connectors are named, small, beside each; a signal connector nothing connects or sets shows only on the part selected or under the pointer, and while a connection is drawn.
- A selected part is resized by its corners (in tenths of its size); its connections follow.
- Before a run fabelica checks the diagram (one medium per fluid net, a mixture where a part needs one): a part with a problem is marked red, its message on hover; a failed run's errors mark the parts they name.

### Simulate

The plot takes the diagram's place; tick a variable in the Model tree, or in the Variables panel, to plot it. The first run of a diagram, with nothing plotted yet, plots up to six of its output signals by itself.

### Real time

- The diagram shows each part's state as its icon says (`DynamicSelect`): a valve's opening, a pump running, a tank's level and percentage, a transmitter's value; about four times a second.
- Left out: signal connectors nothing connects or sets, the circles of fluid, heat and measuring connectors (a signal's arrow stays), the `Modelica.Fluid.System`, the connectors' names.
- The diagram's own input connectors get an operator control while the run goes: a switch for a Boolean one, a slider over its `min` … `max` for a Real one (without them 0 … its start value, 1 at least).
- A click on a part opens its **faceplate** over the diagram (or its context menu's *Faceplate*): its values while the run goes (→ an input, ← an output), units, and a hand to force a signal or a value its class binds (`tank.level`); moved by its head, closed by ×. A new one is placed near its part, apart from the others.
- **Forcing** (manual mode, the hand): the value typed or ticked is what everything reading it sees while the equations under it go on; shown in amber; released, the model's or the PLC's value counts again.
- No drawing tools, no quick search and no drops from the library: the diagram is watched and steered.

## Views (Design)

| View | Shows | Notes |
|---|---|---|
| Diagram | the parts and connections | |
| Icon | the model's own icon, as a part of another diagram shows it | draw with Line (++w++), Rectangle, Ellipse, Polygon (click its points, double-click to end), Text; drag a selected graphic's points by their squares; move, turn and mirror the model's connectors where the icon has them; Properties: its line, fill and text. Leaving the view writes `annotation(Icon(…))` and each moved connector's `iconTransformation` |
| Text | the model's Modelica text | it becomes the diagram when you switch back, save or run. The model is checked by itself after each edit, its problems underlined where they are (++f8++, ++shift+f8++: the next, the one before; **Check**: now); Format (++shift+alt+f++); fold or show annotations; find and replace (++cmd+f++); completion as you type (++ctrl+space++); hover a name for what it is, ++f12++ or ++cmd++-click it for its declaration, ++shift+f12++ for its uses |

The Icon view's Properties:

| Graphic | Properties |
|---|---|
| Line | color, thickness (mm, 0.25 the default), pattern, arrow at the start and at the end, smooth |
| Text | text (`%name`: the part's name where it is placed), color, font size (0 or empty: fitted to its box) |
| Rectangle, Ellipse, Polygon | line color, line pattern, line thickness, fill pattern, fill color; a rectangle's corner radius |

## The left panel

| Tab | Mode | Shows |
|---|---|---|
| Library | Design | every class the diagram can place, as a tree of packages: this folder's, its SPICE blocks, Fabelica (the bundled library), the library folders, then the MSL as *Modelica (MSL)* (closed until opened). The search field narrows it. Hover a class: its full name and description. Click: place it; drag: drop it on the diagram. At its foot **Libraries…** opens the Modelica Libraries dialog: the project's libraries and yours, folders and libraries from GitHub, their versions ([Use Modelica libraries](../how-to/modelica-libraries.md)) |
| Model | Design | the diagram's parts by name; a click selects one. Open, a part lists its parameters (set, else its class's default in grey) and its connectors with what they are connected to (→ input, ← output, ◆ port) |
| Model · variables | Simulate | the same; after a run each part's variables as a tree by their names, its own first: a tick plots one, its value and unit beside it while a run goes, a hand to force it where it can be |

## Properties (right)

| Selected | Shows |
|---|---|
| nothing | **Model**: the experiment Simulate runs: StopTime, Interval (the step: the cycle of the run, of a SPICE block), Solver (explicit, the fastest; implicit BDF for stiff models; automatic). See [the experiment](diagram-files.md#the-experiment) |
| a connection | its two ends |
| a part | its name, class and description, **Open class ↗** (its class in a window of its own: a diagram of the folder to edit, a library's as text), then its sections below |

| Section | Has |
|---|---|
| Name | the instance name; a new one renames its connections |
| Parameters | each parameter: a field, its class's default as placeholder, its description below; during a run its value. **≈** beside it marks it to estimate from measured data, between the bounds then shown below it (the Identification tab; [Estimate a diagram's parameters](../how-to/estimate-parameters.md)) |
| Medium | a fluid part's medium package(s): set by its net's `NetMedium` (or by hand in the Text view), else *default*. On a `NetMedium`: a list of media, written into every part of its net |
| Inputs | a connected input: where from; an open one: a field for its value (its preset; placeholder: its class's start value, else 0 or false) |
| Outputs, Ports | where each goes, or *not connected*; during a run its value |
| Values | during a run, the part's other values |
| Other modifiers | the rest of its modifiers as Modelica writes them (`start = 1, min = 0`) |

A field takes its edit on ++enter++ or when left; ++esc++ restores it. The media a `NetMedium` offers: water with constant properties (the default), water and steam (IF97), air (ideal gas, constant properties), dry air (ideal gas), nitrogen, oxygen, carbon dioxide, glycol 47 % (tables), the liquid mixture of A, B, C, D and I, thermal oil with constant properties and the refrigerant R134a (the Fabelica library); another package, written in the Text view, shows as its name.

## The bottom panel

++cmd+l++ opens and closes it (open again on the tab last shown, at first the Log); drag its top edge to resize it, double-click the edge for the default height. Its tabs come in groups, a thin line between them: the output (Log, Problems), a run's values (Variables, Signals), verification (Requirements, Tests), the analyses (Linear analysis, Identification, Learn, APC), a SPICE schematic's netlist and results, the history. A tab shows only where the document and the run can use it.

| Tab | When | Shows |
|---|---|---|
| Log | always | what the last model check found (when, how long it took, the model's equations, unknowns and states, rumoca's warnings, also those about the libraries' insides) and the run's messages: the compiler's, the run's, the coupling's; errors red, warnings amber. A failed run opens it |
| Problems | a Modelica diagram | the diagram's errors and warnings, errors first: rumoca's (checked by itself after each edit, in the diagram and in the text: a quick check of names and types at once, about a second; the full check, as a run compiles the model, a moment after the last edit, a few seconds), fabelica's own (media of a net, open fluid ports) and a run's errors; each with who says so, rumoca's code, the part and the line and column, rumoca's notes. A click goes there: the part selected in the diagram, the place in the text. The tab counts them, and so does the status bar (✗ errors, ⚠ warnings, a click opens the tab) |
| Signals | a run with signals | the diagram's own input and output connectors (the [coupling signals](opc-ua.md#signals)): name, direction, type (Real, Bool), where the couplings take it (the server's node, the client's, the PROFINET channel), value; while the run goes, a field (a checkbox for a Bool) to set an input and *By hand* to force a signal |
| Variables | after a Modelica run | its variables, those of the selected part or connection (else all), narrowed by a filter; a tick plots one; at most 400 listed |
| Linear analysis | a Modelica diagram | analysis points, operating points and results: [Linear analysis](linear-analysis.md) |
| Identification | a Modelica diagram | the parameters marked ≈ fitted to measured data: the data (**Load CSV…**, **This run**, **Save this run as CSV…**), each input and output connector's column, the parameters to estimate and their bounds, **Fit**; then the estimates with their 95 % intervals, the fit of each output before and after, its measured and model curves, **Apply to the diagram** ([Estimate a diagram's parameters from measured data](../how-to/estimate-parameters.md)) |
| Learn | a Modelica diagram | a learned controller's training: the block, the task (episode, scenarios, generations; cost, limits, success; what the scenarios draw), **Train**, the cost by generation, the validation against the baseline alone, **Apply to the diagram**: [Train a learned controller](../how-to/learn-a-controller.md) |
| APC | a Modelica diagram | an APC process's operator station: its state, each controlled and manipulated variable with set points, limits and trends; **Connect** to its server, **Start an APC file…** to run one on this PC ([Run an APC beside a PLC](../how-to/advanced-process-control.md#operate-it)) |
| Tests | a Modelica diagram | a test file's cases, by default the `tests.json` beside the diagram (**Open test file…** for another): **Run all** runs each, the diagram as it is in the window, and lists it green or red with its points; a click shows its checks, what each value should be and is, and plots each expression with the value it should have. The file's form and the command line's `--mo-test`: [A test file](command-line.md#a-test-file) |
| Requirements | a Modelica diagram | each requirement block's verdict in the last run and its proof: [Check what a model is to do](../how-to/requirements.md#prove-them-in-the-window) |
| Loop plan | a Modelica diagram with an analog output link | each 4–20 mA loop's card, channel, terminals, cable and whether the card drives it, after the folder's standard; the links' Level for all at once: [Plan a 4–20 mA loop](../how-to/design-levels.md) |
| Netlist | a SPICE schematic | its netlist and warnings |
| Results, Operating point, Phasors | a SPICE run with such results | see [Analyses and directives](analyses-and-directives.md) |
| History | always | the file's version history (git): commit, compare, restore |

### What runs

Work that takes a while shows a turning ring wherever it is: on the tab whose work it is (Learn while it trains, Identification while it fits, APC while an APC process started here runs) and in the status bar, which then says what runs: the run while it starts and goes ("Run: Compiling the model…", "Run: 0:00:12.4 simulated"), a training ("Learn: generation 12 of 100"), a fit, an APC process (its last line), or how many run at once. A click there lists each with how far it is, **Show** (its tab) and **Stop**. The start of a run also has its bar in the toolbar, beside the Run it was started by: how far the start is, by the diagram's start before.

## The plot

The plot of a Modelica run is the same as a schematic's: one pane per unit, cursors, zoom, the trace table beside it ([The plot window](plot-window.md)). What it plots and where:

| | |
|---|---|
| a variable | ticked in the Model tree (Simulate) or the Variables panel; or *Add trace* with an expression of variables (arithmetic, as for a schematic) |
| Simulate | in the diagram's place |
| Real time | a trend above the diagram, at most 18 % of the height; the toolbar's plot window button gives it a window of its own (it follows the run), and closed, it is back |
| during a run | the curves grow with the run |

## Search, Settings and Export

- **Search** (++shift+cmd+p++, the field at the toolbar's right): type a few words, every one of them must be in an entry. It lists the window's commands with their keys (one that cannot run now greyed, with why), the bottom panel's tabs, the Settings pages and the examples; ++enter++ runs the one marked, ++up++ and ++down++ move.
- **Settings** (++cmd+comma++, the gear in the toolbar) has every setting in one window, by where it is kept: *this computer* (General: the theme, the panel's height; Modelica libraries; the C compiler; the language model; SPICE model libraries; where each is kept), *this folder*, in its `fabelica.json` (the coupling, the loop plan's standard), *this model*, in its own text (its experiment and the libraries it uses, set in Properties and on the Modelica libraries page). The menus' Modelica Libraries…, C Compiler…, Language Model… and the toolbar's coupling open their page. A page's OK saves it and closes the window.
- **Export…** (File menu, Search) lists every export by where it goes: to a controller (Structured Text, PLCopen XML, C, a MicroPython module), to another tool (FMU 2.0 and 3.0, MTP, BatchML), as a picture or data (SVG, the plot, a SPICE run's .raw); each with what it is and, where it cannot be written now, why. **Export…** there asks what the target needs and writes it, as its own menu entry does.

The status bar's right end says *ready*, *results* after a run (*stale* once the diagram has changed since), *simulation failed* (a click opens the Log).

