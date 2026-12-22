# Use an FMU as a block

An FMU in a diagram's folder is a component of that diagram: an **FMU block**. The FMU is a model as a Functional Mock-up Unit for **co-simulation**, of **FMI 2.0** or **FMI 3.0**: from another simulation tool, or a diagram that fabelica [exported](export-fmu.md). During a run its own code steps it with the model (a co-simulation): the model sets the block's inputs, the FMU's outputs are the block's. A plant modelled elsewhere, a supplier's component or a lab rig exported once can so run in a plant or a production line.

## Put the FMU in the folder

1. Save the diagram and copy the `.fmu` into its folder. The file name is the block's class name, so it must be one Modelica takes: letters, digits and `_`, beginning with a letter (`LabRig.fmu`, not `lab rig.fmu`). Rename the file where it is not: the name inside the FMU does not matter. An FMU named as a diagram of the folder (`Plant.fmu` beside `Plant.mo`, as **Export FMU** writes it there) is that diagram's export, not a block: the name stays the diagram's.
2. The FMU must serve co-simulation. One for model exchange only is refused when the diagram runs, said.
3. It runs its binary for this computer: under `binaries/`, `darwin64` or `aarch64-darwin` on a Mac, `win64` or `x86_64-windows` on Windows, `linux64` or `x86_64-linux` on Linux. Where it has none that loads (an FMI 2.0 `darwin64` library with Intel's code alone, on Apple silicon) but its C sources, fabelica compiles them as the run starts (those its build description lists, for FMI 2.0 its `modelDescription.xml`), with the C compiler set in [C Compiler…](export-fmu.md#the-c-compiler), which also downloads one where the computer has none.

## Place and connect the block

1. In the diagram, in **Design**, open the Library panel's **This folder**, or type the file's name in the Component Library, and place it. Its symbol is a box marked *FMU*: the FMU's inputs on the left, its outputs on the right, named.
2. Connect them with signal connections. A Boolean variable of the FMU has a Boolean connector; a Real one and every integer type (Integer, Enumeration, FMI 3.0's Int8 to UInt64) a Real connector, its value rounded as it is set. An input left open has the FMU's start value.
3. Its **parameters** are the FMU's (fixed and tunable ones), with the FMU's start values, in **Properties** like any part's. The run gives them to the FMU before it initializes.
4. Run, in **Simulate** or **Real time**.

A name Modelica does not take is changed: `.`, `[`, `]` and the like become `_` (`tank.level` as `tank_level`), a Modelica keyword gets a `_` (`in` as `in_`). The connector's or parameter's description then gives the FMU's own name. String and Binary variables, arrays (FMI 3.0) and clocks are not in the block; the run's log names them.

## How it runs

- **At the start** each block's FMU is instantiated and initialized at the run's start time, with the block's parameters and its inputs as the model has them there. Its outputs are the model's from the first sample on.
- **Every Interval** the FMU computes one step (one DoStep): its inputs as the model has them at the step's start, its outputs the model's for that step. The outputs lag the inputs by up to one Interval: a loop closed through the block (a controller in the diagram, the plant in the FMU) wants an Interval short against its time constants.
- **Each block runs its own copy** of the FMU: two blocks of one FMU are independent, an FMU that allows one instance per process included.
- An FMU that steps by a fixed size of its own (a controller's cycle) wants the diagram's Interval to be that size. One that cannot vary its step (`canHandleVariableCommunicationStepSize` not true) does not take the run's last step where it is shorter, cut at the StopTime: its outputs stay as they were.
- A run **from a snapshot** starts the FMU anew at the snapshot's time: its own states are its start values, not those of the snapshot.
- What the FMU logs comes into the run's log, named by the block. An error of the FMU ends the run, with its message.
- An FMU that ends the simulation itself (terminateSimulation) ends the run after that step: its outputs there are the run's last values, the log says when.

The Modelica Association's [Reference FMUs](https://github.com/modelica/Reference-FMUs) run as blocks as their own results say, those of co-simulation and without arrays (`scripts/reference-fmus.py` in the source repository).

From the command line it runs the same, `--mo-run` with the FMU beside the diagram.

The example [Bottles dosed by the lab rig as an FMU](../examples/stations-in-3d.md#labrigfilling) has one: the laboratory rig, exported as an FMU, doses the bottles of a material flow.

## Limits

- Only signals cross: an electrical or fluid connection into an FMU is not possible.
- Co-simulation only. An FMU for model exchange only is refused.
- An FMU block runs at the top level of the diagram that is run. A diagram of the folder placed inside it may not contain one; the run says so.
- A diagram with an FMU block cannot be [exported as an FMU](export-fmu.md) or [trained](learn-a-controller.md): the FMU runs beside the model, not in it.
- The FMU's code runs inside fabelica. A step that does not come back is given up after 30 s, the first one after 5 minutes (the run ends, said); an FMU that crashes takes fabelica with it. It runs as a program of yours does, with your rights: run an FMU, and a project that brings one, only from where you would run a program from.
