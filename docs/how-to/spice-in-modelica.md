# Use a circuit in a process diagram

A SPICE schematic in a diagram's folder, with input and output ports, is a component of that diagram: a **SPICE block**. During a run ngspice steps the circuit with the model (a co-simulation): the model sets the block's inputs, the circuit's voltages are its outputs. A sensor's signal conditioning, a filter or an analog controller can so be drawn as a circuit and run in the plant.

## Prepare the schematic

1. Draw the circuit and save it in the diagram's folder. Its file name is the block's class name, so it must be one Modelica takes: letters, digits and `_`, beginning with a letter (`Filter.asc`, not `rc filter.asc`).
2. Put a net label on each net the model sets or reads, and set its **Port** to input or output, as for [a block of your own](../tutorial/blocks.md#mark-the-ports). Port names are letters, digits and `_`, beginning with a letter; bidirectional ports are not taken.
    - An **input** port's net is driven by a voltage source against ground: its voltage is the signal's value.
    - An **output** port's voltage against ground is the signal's value.

ngspice steps the circuit at a fiftieth of the diagram's **Interval**, or finer where the schematic's own `.tran` asks for it (its maximum step, else its step). Other analyses, `.meas`, `.step`, `.options`, `.ic` and the like are left out of the co-simulation.

## Place and connect the block

1. In the diagram, in **Design**, open the Library panel's **SPICE blocks (this folder)**, or type the schematic's name in the Component Library, and place it. Its symbol is a box marked *SPICE*: the inputs on the left, the outputs on the right, named.
2. Connect them with signal connections, like any analog input and output.
3. Run, in **Simulate** or **Real time**. Every **Interval** ngspice runs the circuit over one step: its inputs as the model has them at the step's start, its outputs the model's for that step.

Several blocks, also several of one schematic, run as subcircuits of one ngspice circuit. Save the schematic and the diagrams of its folder take the change. A block's context menu, **Open class**, opens its schematic.

The example [Noisy level, filtered by a circuit](../examples/measurement-chains.md#levelcontrolanalogfilter) has one: an op-amp low-pass on a transmitter's line.

## Limits

- Only signals cross: an electrical connection between a Modelica part and the circuit is not possible.
- A SPICE block runs at the top level of the diagram that is run. A diagram of the folder placed inside it may not contain one; the run says so.
- All windows share one ngspice. Running a circuit in another window during a co-simulation stops the run (*no value from ngspice*). See [One ngspice, many windows](../explanation/windows-and-engine.md).
