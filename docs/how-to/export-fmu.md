# Export a diagram as an FMU

A diagram can be exported as a **Functional Mock-up Unit** (FMU), the standard package another simulation tool imports: Simulink's FMU Import block, OpenModelica, Python with FMPy, or a co-simulation of a production line, fabelica's own among them ([an FMU block](fmu-block.md)). The FMU holds the diagram as it runs in fabelica, plant and controls alike, a step chain or a sequence among them. It follows **FMI 2.0** or **FMI 3.0**, and each FMU serves both **co-simulation** (it brings its own solver: the importer only says how far to go) and **model exchange** (the importer integrates it).

## Export it

1. Open the diagram and save it.
2. Choose **File → Export FMU (FMI 2.0)…** or **Export FMU (FMI 3.0)…**. FMI 2.0 is what most tools import; take FMI 3.0 where the importer offers it.
3. Choose the folder. fabelica writes `<Model>.fmu` there and says what it holds.

From the command line:

```
fabelica --mo-export LevelPlant.mo --to fmu --fmi 2 --into fmus
```

`--fmi 3` writes FMI 3.0. `--cc` names the C compiler to build the binary with (below).

## What the FMU holds

- **Its inputs and outputs** are the diagram's connectors (Fabelica.Interfaces: BooleanInput, RealOutput …): an importer drives the inputs and reads the outputs. A connector's start value is the input's until the importer sets it.
- **Its parameters** are the diagram's and its parts', with the values the diagram gives them. A String parameter (a measuring point's tag letters, a body's shape name) is a constant of the FMU: Simulink stops as it sets one.
- **Every other variable** can be read too (as a local variable), the parts' inner ones among them.
- **The C sources** of the model, as rumoca generates them.
- **A binary for this computer**, built from those sources by the C compiler set in [C Compiler…](#the-c-compiler) (by default the first one found), or the one `--cc` names. On a Mac it is one library for Apple silicon and Intel alike; an FMU of FMI 2.0 has it also under `binaries/maca64`, where Simulink on Apple silicon looks for it. Without a compiler the FMU holds its sources only, and the export says so: an importer that compiles an FMU's sources compiles it then, or export again on a computer with a compiler. A binary runs on the kind of computer it was built on: export on Windows for Simulink on Windows.

The diagram's experiment (its stop time, its interval) is not part of the FMU: set the stop time in the importer.

An export is reproducible: the same diagram exported again by the same fabelica, on any computer, is the same FMU, its GUID included. A changed diagram gets another GUID.

## The C compiler

fabelica builds an FMU's binary with a C compiler of this computer: the one an export ends in, and the library of an [FMU block](fmu-block.md) that brings its sources only. Choose it in **C Compiler…**, in the **fabelica** menu on a Mac, the **File** menu on Windows and Linux.

- **Automatic** takes the first one found: `cc`, `clang` or `gcc` on the PATH, and where their installers put them (Homebrew on a Mac; MSYS2, LLVM, TDM-GCC, Strawberry Perl and MATLAB's MinGW on Windows).
- The list shows each compiler found with its version; **Other…** takes a program of your own (`cc`, `clang`, `gcc` or `zig`). The choice holds for every project on this computer, the command line's too, where `--cc` names another for one export.
- **Check** builds a small library as an FMU's is built, and says what it was built for.
- Where none is found, or the one found does not build, **Download Zig** fetches [Zig](https://ziglang.org) (50 to 100 MB): clang with the C libraries of every system, under the MIT license. fabelica checks the download against its published SHA-256 and keeps it in its data folder; it is then the compiler found, or chosen where another was found first. Its first build takes some seconds longer, while it makes its C library for this computer. On a Mac, Apple's command line tools are the other way: `xcode-select --install` in Terminal.

## The examples as FMUs

Each release has fabelica's examples as FMUs to download, each with binaries for Windows (x86-64), Linux (x86-64) and macOS (Apple silicon and Intel): [all of them as FMI 2.0](https://github.com/Fab21-Hochschule-Dusseldorf/fabelica/releases/latest/download/fabelica-example-fmus-fmi2.zip), [all of them as FMI 3.0](https://github.com/Fab21-Hochschule-Dusseldorf/fabelica/releases/latest/download/fabelica-example-fmus-fmi3.zip). Each archive's README lists the examples that are not exported and why.

## Use it

In Python, with FMPy:

```python
from fmpy import simulate_fmu
result = simulate_fmu("LevelPlant.fmu", fmi_type="CoSimulation", stop_time=600, output_interval=1,
                      output=["LI101", "STEP"])
```

In Simulink, place an **FMU** block (search the Library Browser for FMU), choose the `.fmu` and its mode (Co-Simulation or Model Exchange): its ports are the diagram's connectors. Give a Boolean input a Boolean signal (a Constant whose output data type is inherited takes the port's).

A run of the FMU follows the run in fabelica: its events, a step chain's steps, a sequence's PLC cycle and timers come at the same times. Where an importer integrates the FMU itself (model exchange), its solver's tolerance decides how closely a continuous plant follows fabelica's: a transition waiting for a level may come a cycle earlier or later at a loose tolerance.

## For a target that links it statically

A controller can also go into an FMU for a target that links it into its own program: a partition of a separation kernel, a controller board without an operating system. Such a target has no heap and no file system, and it runs the controller once a cycle with a fixed stack. `--embedded` makes that FMU:

```
fabelica --mo-export LevelPI.mo --to fmu --fmi 3 --embedded --cycle 0.016
```

It is the diagram's controller as [Export a controller as code](export-code.md) writes it in C, in a shell of FMI 3.0 for co-simulation:

- **One cycle per step.** Each `fmi3DoStep` runs one cycle of the code; its step has to be the cycle (`fixedInternalStepSize`, within a billionth of it and the rounding of the step's time, as an importer's difference of two late times has it), else the step is refused. The outputs after a step are that cycle's, which read the inputs set before it.
- **No heap.** The one instance (`canBeInstantiatedOnlyOncePerProcess`) lives in static memory. Of the C library it needs at most its memory functions and `strcmp`, besides the mathematics the model uses; it logs through the importer's callback alone.
- **Its functions carry its model's name** (`LevelPI_fmi3DoStep`), so that several of them link into one program; defining `FMI3_OVERRIDE_FUNCTION_PREFIX` gives the standard names of a shared library, as the FMU's own binary has them.
- **What the diagram can hold** is what the C export takes: sampled and discrete blocks, a continuous block replaced by its sampled twin, a continuous state stepped by Euler once a cycle. A diagram the C export refuses (an algebraic loop, a fluid part) is refused here too.
- **Its parameters** can be set before and between steps; the code takes a new value on before its next cycle.
- **Every loop bounded**, its gets and sets too: one call takes at most as many value references as it has variables and `time`, a longer list (one that names a variable twice) refused.

- **Its Reals are double** (`Float64`), the C export's `--to c64`; `--single` makes them `float` (`Float32`), as a microcontroller computes them.
- **Its signals** are Real, Integer and Boolean, each a variable of its own (an Integer one an `Int32`): a field bus's raw values go in as they are.

**Reference vectors.** `--vectors inputs.csv` (a header with the inputs' names, a row a cycle, finite numbers; a `time` column is left out) writes `<Model>.vectors.csv` beside the FMU: each cycle's inputs and outputs as the host's build of the same C computes them, as numbers and as their bits (`Y_bits`), for a comparison bit for bit with the target's build, and beside them fabelica's own run of the diagram with the same inputs (`Y_diagram`, cycle k at k times the cycle), which agrees within a tolerance: it computes in double precision, its continuous blocks as they are.

Its profile, `extra/de.hs-duesseldorf.fabelica/embedded.json`, says what a builder checks before it links the FMU in: the cycle, the bytes of static memory and of the state, the stack at most (every function's frame summed; `null` where it cannot be determined), the symbols the code takes from outside (built freestanding, so that the C library's mathematics and memory functions are named even where the host's processor computes them itself: `floor`, `trunc`), the loops' bounds, and the compiler and flags the host built it with, so that a build for the target can follow them.

## What is not exported yet

The FMU's C runs what rumoca's C for an FMU runs. A diagram with one of these is refused, and the export says which:

- `terminate()`;
- a SPICE block or an MCU block: its circuit runs in ngspice, its program in the chip's emulation, beside the model, and an FMU does not take them along;
- a material flow (a source of workpieces, the conveyors and stations they pass): its workpieces move in fabelica's physics beside the model, so the FMU's sensors would never see one; and an MQTT block, which talks to its broker from fabelica;
- Modelica's synchronous clocks (`Clock`, `previous`, `sample(u, clock)`); a sampled block's `when sample(…)` exports.

A **dead time** (`delay`, the DeadTime block) is exported: the FMU keeps what entered it over the dead time and gives it out that much later, a jump as a jump at its very time. Points closer together than a 256th of the dead time are not all kept, which a dead time of a process signal does not notice.

The **Noise** block is exported: the FMU draws its random numbers with Modelica's generators (Modelica.Math.Random) as fabelica does, so a seed gives the same noise in the FMU as in fabelica's run.

A start the solver finds by **homotopy**, as Modelica.Fluid's vessels and valves ask for, is found in the FMU as in fabelica: it walks from the simplified system to the actual one, so it starts where fabelica's run starts. So is a start in which what the start solves for and a switch depend on each other, as a controller's start PV that a switch's state feeds: the FMU alternates the two until neither moves.

Some diagrams export but stop at the start in the importer (`fmi2ExitInitializationMode failed`): the start the C finds for the plant does not converge where fabelica's own solver does. Such a diagram runs in fabelica as before.
