# Command line and MCP

## Starting fabelica

```sh
fabelica [file] [--run]
fabelica --mcp
fabelica --mo-run model.mo [--lib DIR]… [--set NAME=EXPR]… [--param NAME=VALUE]… [--seed N] [--warmup T] [--replications R] [--at T,T…|--every DT|--samples N] [EXPR…|--signals] [--digest] [--verify]
fabelica --mo-test tests.json [--lib DIR]…
fabelica --mo-check model.mo [--lib DIR]…
fabelica --mo-structure model.mo [--lib DIR]…
fabelica --mo-lin model.mo [--lib DIR]… [--in NAME]… [--out NAME]… [--trim] [--from-run] [--full]
fabelica --mo-export model.mo --to c|c64|st|plcopen|mpy [--cycle S] [--into DIR] [--cc ARM-GCC] [--lib DIR]…
fabelica --mo-export model.mo --to mtp [--endpoint URL] [--namespace URI] [--ids TEMPLATE] [--into DIR] [--lib DIR]…
fabelica --mo-export model.mo --to batchml [--into DIR] [--lib DIR]…
fabelica --mo-export model.mo --to fmu [--fmi 2|3] [--cc COMPILER] [--into DIR] [--lib DIR]…
fabelica --mo-export model.mo --to fmu --fmi 3 --embedded [--cycle S] [--single] [--vectors INPUTS.csv] [--cc COMPILER] [--into DIR] [--lib DIR]…
fabelica --mo-serve model.mo [--port 4840] [--pace 1] [--lib DIR]…
fabelica --mo-text model.mo [--lib DIR]… [--unforced]
fabelica --mo-learn model.mo [--lib DIR]… [--write]
fabelica --shape-export part.scad --to part.step|part.stl [-D NAME=VALUE]…
fabelica --apc plant.apc
fabelica -V | --version
fabelica -h | --help
```

| Argument | Does |
|---|---|
| `file` | opens a Modelica diagram (`.mo`), an `.asc`, `.asy` or netlist file at start |
| `--run` | runs the file's analysis once it is open |
| `--mcp` | starts the MCP server on standard input and output instead of the app |
| `--mo-run` | runs a Modelica diagram's experiment without a window and prints, as JSON, each expression's value (a variable, or arithmetic over them as in a plot: `tank.T - 273.15`) at the times `--at` lists, every `--every` seconds, in the middle of each of `--samples` equal parts of the run, or at its end. Those times are steps of the run's own, also between the Interval's: each value is the solver's there, not the next step's, and `--every` may be finer than the Interval (a diagram with SPICE or MCU blocks or a material flow steps by its Interval only: there it is the next step's, and the log says so). A time outside the run, before its StartTime or after its StopTime, is an error, not the end's value. `--signals` in place of expressions: the diagram's own variables, its connectors at the boundary (a model without any: its first 30 by name). `--digest` adds every other variable as its mean over those times. `--set NAME=EXPR` gives an input of the diagram's, one of its connectors at the boundary or one its text declares without a placement (`Fabelica.Interfaces.RealInput W;`, `input Real k;`), by an expression of `time`: `--set "Button=time > 1 and time < 1.1"` presses a button for 0.1 s, `--set "Knob=20 + 40*time"` turns a knob, `--set "QZU=0.001*sin(time)"`; comparisons are 1 where they hold, joined by `and`, `or` and `not`, `true` and `false` are 1 and 0, and Modelica's functions `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `exp`, `log`, `log10`, `sqrt`, `abs`, `sign`, `floor`, `ceil`, `min`, `max`, `mod`, `rem` may be called. The input becomes an equation of the model's (its declaration an output): so the expression holds at every time, a switch is an event at its very time, and a sampled block's tick sees it whatever the Interval. An input the model inherits (`extends`) is set by the run, at each step's start and at the times its expression compares `time` with. So a submission runs against its plant as a whole, without a copy of the model. `--param NAME=VALUE` gives a parameter its value for this run, the model's own or a part's (`--param t1.A=0.3`), a number in the parameter's own unit; parameters bound to it follow (`h = 2*g` with `--param g=3` is 6). So an optimizer or a Monte Carlo study in Python or MATLAB calls fabelica once for each candidate. A parameter that sets the model's structure (an array's size, `NumberOfPorts`) cannot be changed so, nor a name that is no parameter: the run says which and does not start. An expression to print may compare too: `(L1 > 1) * 1`. `stats` says what the solver did: its `steps`, the trials it threw away (`rejected`), the Jacobians it formed (`jacobians`, an implicit solver's), its shortest step (`min_step`, s) and the `events` it located; the run's log ends with the same as a line. A diagram with a material flow (the Handling package's WorkpieceSource, WorkpieceSink, LightBarrier, Station and Filler) adds `flow`, its statistics of the time from `--warmup` seconds after the start on (0 by default; `from`, `span`), every count of that time but `on_their_way`, which is at the end: the workpieces let go (`let_go`), taken by a sink (`taken`), fallen off (`fell_off`), set on others (`set_on`, a cap on its bottle: from then on one with it, counted as one) and still `on_their_way` at the end; the `throughput_per_hour` into the sinks; each taken one's `lead_time` from its release to its sink (`n`, `mean`, `sd`, `min`, `max`, s); the `work_in_progress`, the workpieces in the plant on average; each source's share of the time it was `blocked` (its next one due, its place still taken) and each light barrier's it was `occupied`; each sink's workpieces (`taken`, of them of kind 2 `kind2`); each station's `finished` ones and its shares of the time `busy`, `blocked` (what it let go held up), `starved` and `down`; each filler's workpieces it let go (`let_go`) and what spilled (`spilled_ml`). A warm-up as long as the run or longer leaves no time to count: all 0, and the log says so. A source's random arrivals (`Arrivals`) and kinds (`Share2`), a station's processing times (`Times`) and failures follow `--seed` (1 by default): the same seed, the same run. `--replications R` runs the diagram R times, its seed one more each time, and prints each run's `seed` and `flow` under `runs` and, under `summary`, each of their numbers (`lead_time.mean`, `sources.source.blocked`) with its `mean`, `sd` and `ci95`, the half width of its 95 % confidence interval (Student's t, R − 1 degrees of freedom). A replication that stops before its end is left out of the summary and named under `error`, and the exit code is 1. Replications print no values: expressions, `--at`, `--every`, `--samples`, `--signals` and `--digest` are refused beside them, and a diagram without a material flow is refused, as is a warm-up as long as the run. A diagram with [requirement blocks](../how-to/requirements.md) adds `requirements`: each one's `inst`, `text` (its description), `verdict` (`holds`, `violated`, `not tested`) and, where violated, `at` (s) and `detail`; with `--replications` each run has its own. `--verify` makes the exit code 1 where one is violated or where the diagram has none, each violated one said on stderr. A run that stops before its end (an assertion, a solver that cannot go on) prints what it has with `error` and exits with 1 |
| `--mo-test` | runs a test file's cases without a window, one after the other, and prints, as JSON, each one passed or not, with its points, its checks' values and what stopped its run; then the points got of all. It exits with 0 where all passed, 1 where one failed, 2 where the file is no test file. A case's model that does not compile or run fails that case, not the others. See [A test file](#a-test-file) |
| `--mo-check` | checks a Modelica diagram as **Check** in the window does, without a run, and prints, as JSON, its `equations`, `unknowns` and `states` (none where it does not compile), each problem with its `severity`, `code`, `message`, `line` and `column`, and the counts of `errors` and `warnings`: the sequence check's findings among them (a step never active, a transition that never fires, a sequence that can come to a stop), and each sequence's `reachability` graph as the check builds it: its `steps`, its `markings` (the first its initial one, each the steps active in it), its `edges` (a `transition` firing `from` one marking `to` another), the markings it comes to a stop in (`deadlocks`), whether it is `complete`. Two chains that share a resource as a step both of them take and give back (a place of a Petri net) are one net: a deadlock between them is found, and two steps never active together show in its markings. It exits with 1 where there is an error |
| `--mo-structure` | prints, as JSON, the structure of a Modelica diagram as rumoca translates it, without a run: its `equations` and `unknowns`; its `state_candidates` (what appears under `der`), the `states` the solver integrates and those `demoted` (a constraint between states: the pendulum in Cartesian coordinates, two inertias coupled rigidly); the `blocks` of its BLT order, each with its `size`, `unknowns` and `equations`, a block of more than one an algebraic loop with its `tearing` (`algebraic_loops`, `largest_loop`). Where the structural analysis finds the system `singular` as it stands (a constraint between states, which the solver keeps as the manifold its states move on), the `unmatched_equations` and `unmatched_unknowns`. Its `index` by Pantelides' algorithm over the flat equations, and the equations it `differentiated` with how often (the pendulum: 3, its constraint twice); none for a model of array variables or equations |
| `--mo-lin` | linearizes a Modelica diagram without a window between its analysis points, the open inputs `--in` names and the variables `--out` names; at its start, where its run ends (`--from-run`), or at the steady state searched from there (`--trim`). Prints the operating point, A, B, C, D, the modes and each channel's steady gain and margins as JSON; `--full` adds the curves |
| `--mo-export` | exports a Modelica diagram as code run once a cycle, without a window ([Export a controller as code](../how-to/export-code.md)): `--to c` as C (`--to c64` in double precision), `--to st` as IEC 61131-3 Structured Text, `--to plcopen` as a PLCopen XML project of that Structured Text with an example program and notes, `--to mpy` as a native MicroPython module for a Raspberry Pi Pico 2 (the C, its wrapper, its test harness and the `.mpy`, built with the Arm compiler `--cc` names or one found), run every `--cycle` seconds (0.1 by default), into the folder `--into` (the diagram's by default; files of the same name there are replaced). Prints the files written as JSON. `--to mtp` writes the diagram's MTP instead ([Make a plant a process equipment assembly](../how-to/mtp.md)): `<Model>.mtp` and `<Model>.aml` (and the NodeSets of its type plate, `VDI2658-5-1.NodeSet2.xml` and `<Model>.NodeSet2.xml`), the POL pointed at the OPC UA server `--endpoint` (`opc.tcp://127.0.0.1:4840` by default), its namespace `--namespace` (`urn:fabelica:signals`), each attribute's node by `--ids` (`{instance}.{attribute}`); a second export of an unchanged diagram is the same, byte for byte. `--to batchml` writes the diagram's recipe, its sequence of ServiceSteps, as BatchML (`<Model>.batchml.xml`, [A recipe in the PEA's diagram](../how-to/mtp.md#a-recipe-in-the-peas-diagram)). A code or MTP export of a diagram with a recipe leaves it out and says so (`note`). `--to fmu` writes the diagram as it runs as `<Model>.fmu`, an FMU of FMI 2.0 (`--fmi 3`: 3.0) for co-simulation and model exchange, its connectors its inputs and outputs, with a binary for this computer built by the C compiler `--cc` names, else the one set in C Compiler… ([The C compiler](../how-to/export-fmu.md#the-c-compiler)), else one found (`cc`, `clang`, `gcc`; on a Mac for Apple silicon and Intel), else its sources only, which `note` says ([Export a diagram as an FMU](../how-to/export-fmu.md)); with `--embedded` (FMI 3.0 alone) the diagram's controller as its exported C in a co-simulation shell for a target that links it statically, one cycle of `--cycle` per step, its Reals double (`--single`: float), no heap, its profile in `extra/de.hs-duesseldorf.fabelica/embedded.json`, and with `--vectors` a table of inputs a cycle each run by the host's build of its C and by the diagram, `<Model>.vectors.csv` ([For a target that links it statically](../how-to/export-fmu.md#for-a-target-that-links-it-statically)) |
| `--mo-serve` | runs a Modelica diagram endlessly behind fabelica's OPC UA server on `--port` (4840), without a window, paced `--pace` simulated seconds a second (1: real time): its signals the server's nodes, and with MTP blocks in it a virtual PEA, their attributes the nodes its MTP names ([Make a plant a process equipment assembly](../how-to/mtp.md)). Where the folder's `fabelica.json` has the PROFINET coupling on (as **Real time**'s Coupling dialog saves it), the run is coupled to the pn-device-sim stations too, by the signals' channels, every 50 ms; the inputs on a channel are then the stations' alone, not written by the server's clients. A coupling that fails (no pn-device-sim, a channel that does not fit) is said on stderr, and the server serves on without it. Prints the endpoint, namespace and nodes as JSON once it serves; runs until stopped, and exits with 1 where the run ends |
| `--mcu-vscode` | makes VS Code ready to debug the program of an MCU block whose firmware is the MicroPython debugger (`fabelica --mcu-vscode Pico.mcu.json`): installs the debugger's extension and MicroPico with VS Code's `code`, and writes the block's two ports into its folder's `.vscode/settings.json` ([Debug in VS Code](../how-to/microcontroller.md#debug-in-vs-code-breakpoints-stepping-variables)). Prints what it did |
| `--mo-text` | prints, as JSON, the Modelica text fabelica compiles for a diagram (`text`) and the name of the model in it (`model`): the diagram with its open inputs given their values and the classes of its folder it places, to give another Modelica tool the same model (beside the Fabelica library and the Modelica Standard Library, which are not in it). A run's text has switches that force signals by hand (inputs named `force__…`, off unless set); `--unforced` leaves them out |
| `--shape-export` | writes an OpenSCAD file as an exact solid, without a window ([Export a part as STEP or STL](../how-to/cad-in-the-material-flow.md#export-a-part-as-step-or-stl)): `--to part.step` (or `.stp`) as STEP, its faces exact, a hole a cylinder; `--to part.stl` as STL, meshed within 0.01 mm. `-D NAME=VALUE` sets the file's variable as OpenSCAD's `-D` does (`-D Length=600`, `-D 'part="frame_a"'`). In mm, as OpenSCAD's. What the file echoed on stderr; 1 and the error where it cannot |
| `--mo-learn` | trains a diagram's learned controller by the task its project's fabelica.json keeps for it (`learn`, by the file's name), without a window ([Train a learned controller](../how-to/learn-a-controller.md)): each generation on stderr, the result as JSON (the weights, as the block's modifiers too, the validation against the baseline); `--write` puts the weights into the file |
| `--apc` | runs an APC application beside its PLC until stopped ([Run an APC beside a PLC](../how-to/advanced-process-control.md)): a line a cycle on stderr |
| `--lib DIR` | a library folder for the diagram, as the project's (a `Fabelica` library in it replaces the one fabelica brings); `--lib github:owner/repository@version`: a library of GitHub's as installed. The command line takes the libraries it is given: not a project's `fabelica.json`, not your list for every project (but `--mo-learn`, which takes its task from the project's `fabelica.json`, takes the libraries as the app does: the project's, yours for every project, and those given) |
| `--lib-install OWNER/REPO[@VERSION]` | downloads a Modelica library from GitHub and installs it (without a version: its latest release) for `--lib github:…` and the app's projects; prints its entry, folder and packages as JSON, and under `problems` what stands in the way of using it (it is read once as the compiler reads it) |
| `--version` (`-V`), `--help` (`-h`) | print the version or a short usage and exit, without a window |

An option the `--mo-…` commands do not know (`--parm`, or `"--param g=3"` passed as one word by a script) stops them with its name and exit code 2, before anything runs: a value is never left at its default without a word.

On macOS the program is `fabelica.app/Contents/MacOS/fabelica`.

## A test file

`--mo-test` reads a JSON file of cases, each a model run with its inputs and parameters and the values it should have, or the verdicts its [requirement blocks](../how-to/requirements.md) should get. So the students run a task's public tests against their own model, and a grader runs the hidden ones, with the submission's folder as `--lib`:

```json
{
  "rel": 0.01,
  "tests": [
    { "name": "Level at 4 V", "points": 2, "model": "TestRig.mo",
      "set": { "VIN": "4", "V2_POS": "100" },
      "param": { "v2.Kvs": 0.15 },
      "expect": [
        { "at": 600, "expr": "t2.vessel.fluidLevel*1000", "value": 57.5 },
        { "at": 60, "expr": "t2.N[2].m_flow", "value": 0, "abs": 1e-7 }
      ] }
  ]
}
```

| Key | Means |
|---|---|
| `tests` | the cases, run one after the other |
| `name`, `points` | how the case is shown, what it is worth (1 if not given) |
| `model` | the `.mo` file it runs, beside the test file: the submission's model itself, or a test model that places its classes with modifiers (`Task.TwoTanks sys(k = 0.02)`) |
| `set`, `param` | its inputs by expressions of time, its parameters' values, as `--set` and `--param` give them |
| `expect` | what it checks: the value of `expr` (a variable or arithmetic over them, as in a plot) at `at` s, else at the run's end, against `value` |
| `rel`, `abs` | a check passes where its value is off by at most `abs` plus `rel` times the size of `value`; given in a check, a case or the file (default `1e-3` and `1e-6`) |
| `check` | what the model's check should say, without a run: `equations`, `unknowns`, `states`, `errors`, `warnings` as numbers, `absent` and `present` as lists of texts a problem's message contains or not (`"absent": ["can come to a stop"]`: the sequence never comes to a stop). A case may have a `check` and no `expect` |
| `requirements` | the verdicts of the model's [requirement blocks](../how-to/requirements.md) in the run: `"hold"`, each of them holds; `"not violated"`, none is violated (one not tested passes); or each one's by its name, `{"settled": "holds", "reserve": "violated"}` (`holds`, `violated`, `not tested`). One check for each requirement; a model without requirement blocks fails `"hold"` and `"not violated"`. The test file says which run, the model what must hold in it: no values to work out |
| `timeout` | seconds a case's run may take, its compile not counted (default 60): then it stops and fails |

A case passes where all its checks do and its run reached its end.

## Environment

| Variable | Does |
|---|---|
| `NGSPICE_LIB` | the ngspice shared library to load, instead of the one next to the program or the system's |
| `FABELICA_LIBRARIES` | the folder Modelica libraries from GitHub are installed in and looked for, instead of the user's own ([Files](files.md#where-fabelica-keeps-its-things)) |

## MCP tools

The MCP server offers these tools to an AI assistant (see [Let an AI assistant use fabelica](../how-to/ai-assistant.md)). Each takes a schematic as `path` (an `.asc` or a netlist; absolute, or relative to where fabelica was started) or as `asc` text.

| Tool | Arguments | Returns |
|---|---|---|
| `simulate` | `path` or `asc`; `traces`: ngspice expressions; `points`: samples per trace (default 200, at most 5000) | the analysis and its scale, all vector names, operating-point values, `.meas` results, warnings, the log, and the traces asked for |
| `netlist` | `path` or `asc` | the netlist with warnings, each item's nets, each part's current expression and pin names |
| `read_schematic` | `path` or `asc` | parts (instance, symbol, value, pin nets), net labels, directives |
| `write_schematic` | `path`, `asc`, `overwrite` | writes the file; an existing one only with `overwrite` |
| `library_search` | `query`, `kind` (a model type or `SUBCKT`), `limit` | matching models and subcircuits |
| `library_get` | `name` | the part's kind, pins, library and symbol; the `.model` text only of fabelica's built-in models (a model library's text stays on the computer: in the netlist a comment line stands in its place, and for a circuit using one, or a file it includes, `simulate` passes on neither ngspice's log nor the warnings about the deck) |
| `examples` | | the example schematics as `.asc` text |
