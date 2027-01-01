# Material flow beside Modelica

A material flow is workpieces that come, ride on belts, are held, filled, capped, sorted and taken away. fabelica simulates them with a physics engine, Rapier, which runs beside the Modelica model. This page says why, how the two are coupled, and what follows from it. How to build one is in [Build a material flow](../how-to/material-flow.md).

## Why not in Modelica

A Modelica model has a fixed structure. It is compiled once; during the run no part is added and none goes away. A material flow's workpieces are made at a source and leave at a sink, so every workpiece that could ever be on the line would have to be in the model from the start. For a line that runs in circles that might do.

Worse, in Modelica bodies push each other only through connections. A workpiece would need a connection, a contact model, to every part it might touch during the run: each belt, each guide, each pocket of a star wheel, each other workpiece. Which ones it touches, and when, is what the simulation is to find out. That is no way to build a model.

A physics engine, as games use, has neither problem. Its bodies come and go while it runs, and it finds by itself which of them touch.

## How the two are coupled

Some of the Fabelica library's classes are parts of the material flow as well: conveyors, sources and sinks, light barriers and sensors, stations, buffers and fillers, cylinders, rotary tables, star wheels, guides, grippers, fixtures of one's own shape. Where a diagram places such a part and a WorkpieceSource, fabelica starts a Rapier world beside the model and runs both, step by step:

- **The model drives the machine.** At each step of the run the material flow reads the model's values: which belts run, where a cylinder's rod, a table's plate, a gripper is. The machines' parts move there in the physics as bodies that nothing stops. Their drives are the model's; a machine never stalls on a workpiece.
- **The physics moves the workpieces.** Rapier steps 240 times a second: the belts carry the workpieces by friction, they collide, wait in queues, are pushed, ride in pockets, tip over when pushed too hard. Nothing of that is written down as a rule; it is what the shapes, masses and friction give.
- **The model sees the workpieces.** At each step's end the material flow sets the model's inputs: what a light barrier, a camera, an RFID head, a proximity sensor sees, how many a sink took, whether a filler holds one. These are hidden inputs of the parts (`Flow…`); their outputs, `Blocked`, `Present`, `Count`, are what a controller in the model, or a PLC coupled to it, reads.

The workpieces themselves are not in the Modelica model. Their classes are Modelica classes, Bottle and Cap or one's own, whose parameters give their shape, mass, friction, material and what they hold, and whose annotation gives their look. A source makes them in the Rapier world while the run goes, a sink takes them out.

## Consequences for a run {#what-follows}

- What the physics decides can happen in a run as at a real station: a bottle that does not quite reach a pocket, a queue that jams at a corner, a part that tips. Where a simulator of rules needs a workaround, an invisible belt or a scripted hand-over, this one needs the right shapes.
- The shapes matter, down to a millimetre. A channel only as wide as the workpiece wedges it; a moving part that leaves less than its contact tolerance under it catches the workpieces' edges. A CAD model taken over as it is ([Bring a CAD part into the material flow](../how-to/cad-in-the-material-flow.md)) may need such things set right.
- The coupling is a step of the run, 10 ms in the examples: a sensor's signal reaches the model at the end of the step, a drive's motion the physics at its start. A pulse shorter than a step can be missed ([the step](../how-to/material-flow.md#the-step-what-the-model-sees-and-when)).
- Forces do not go back: the model's drives do not feel the workpieces' weight or a jam.
- The same seed gives the same run, so a material flow can be a test case, and replications of many seeds give statistics with confidence intervals.
