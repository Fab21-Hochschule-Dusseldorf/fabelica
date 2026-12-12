# Explanation

Background: why fabelica works the way it does.

## Process simulation

- [How a diagram runs](how-a-diagram-runs.md): from a Modelica diagram's text to a run: the checks, the prepared model, rumoca's compile, the solvers, Real time pacing, snapshots and the coupling to a PLC (OPC UA, PROFINET).
- [The Fabelica library](library.md): fabelica's own library on Modelica.Fluid: its five fields, its conventions, its examples by theme, how a part is built, media and nets, mixtures, and what is simplified.
- [Linearization](linearization.md): what a linear model of a nonlinear plant means, operating points, exact derivatives, loops, and why a drive can vanish from it.
- [Advanced process control](advanced-process-control.md): an MPC of the plant's full model beside the PLC, the PLC's own linear MPC, and how they work together.
- [MTP: a PEA, real or virtual](mtp.md): a diagram as a process equipment assembly, its logic on a PLC or fabelica itself the PEA, one table of the guideline's attributes behind both.
- [rumoca and fabelica's fork](rumoca.md): the Modelica compiler fabelica uses, why it is a fork, what the fork fixed, and how it relates to upstream.
- [Material flow beside Modelica](material-flow.md): why the workpieces are bodies of a physics engine beside the model, how the two are coupled, and what follows from it.
- [Checked against OpenModelica](openmodelica.md): the examples' results beside those of an independent Modelica tool: what agrees, what differs and why, and how to run the comparison.

## Circuits

- [How a circuit simulation runs](how-it-works.md): from the drawing to the netlist, to ngspice, to the plot.
- [Hierarchy](hierarchy.md): how a block becomes a subcircuit, and where its parameters come from.
- [One ngspice, many windows](windows-and-engine.md): what is shared between windows, and what is not.
- [Compatibility](compatibility.md): files from other simulators, model libraries, and what fabelica ships.
