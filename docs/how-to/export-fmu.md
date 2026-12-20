# Export a diagram as an FMU

A diagram can be exported as a **Functional Mock-up Unit** (FMU), the standard package another simulation tool imports: Simulink's FMU Import block, OpenModelica, Python with FMPy, or a co-simulation of a production line. The FMU holds the diagram as it runs in fabelica, plant and controls alike, a step chain or a sequence among them. It follows **FMI 2.0** or **FMI 3.0**, and each FMU serves both **co-simulation** (it brings its own solver: the importer only says how far to go) and **model exchange** (the importer integrates it).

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
- **A binary for this computer**, built from those sources by a C compiler fabelica finds: `cc`, `clang` or `gcc` on the PATH, or the one `--cc` names. On a Mac it is one library for Apple silicon and Intel alike; an FMU of FMI 2.0 has it also under `binaries/maca64`, where Simulink on Apple silicon looks for it. Without a compiler the FMU holds its sources only, and the export says so: an importer that compiles an FMU's sources compiles it then, or export again on a computer with a compiler. A binary runs on the kind of computer it was built on: export on Windows for Simulink on Windows.

The diagram's experiment (its stop time, its interval) is not part of the FMU: set the stop time in the importer.

An export is reproducible: the same diagram exported again by the same fabelica, on any computer, is the same FMU, its GUID included. A changed diagram gets another GUID.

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
