# fabelica

!!! note "fabelica was nomosim"
    Until version 0.2.15 fabelica was called **nomosim**. An installed nomosim updates itself to fabelica and keeps its settings and libraries. A project made with nomosim is converted when one of its diagrams is opened: `Nomosim.…` becomes `Fabelica.…`, `nomosim.json` becomes `fabelica.json`, and the original files are kept in a folder `.nomosim-backup` beside them.

**fabelica simulates process plants for virtual commissioning, and circuits.** You draw a plant from tanks, valves, pumps, drives, heat exchangers, reactors and columns, run it in real time, operate it by hand or couple it to a PLC over OPC UA or PROFINET, analyze its control loops, and export its controllers as code for a PLC. The plant is a Modelica model: the bundled Fabelica library has the process components, and the whole Modelica Standard Library is there too. Circuits run with ngspice, and a circuit can sit inside a plant as one of its parts.

![The TankWithPlc example running in Real time: the tank filling, valves and pump in their colors, the level and the pump's feedback plotted above](img/process-first/04-realtime.png)

## Where to go

- **[Tutorials](tutorial/index.md)**: learn fabelica by doing. Four lessons on process simulation (a first run, a plant of your own, a control loop analyzed, a model predictive controller made and exported), four on circuits, and one in 3D (an inverted pendulum built and caught by a state feedback).
- **[Examples](examples/index.md)**: 43 plants to open and explore, by theme: tanks and levels, flow and pressure, heat, buildings, steam, gas and refrigeration, reactions, interlocks and measurement chains, stations in 3D, a process equipment assembly; and the Modelica Standard Library's own.
- **[How-to guides](how-to/index.md)**: recipes for particular tasks, such as placing components, coupling to a PLC, operating a plant by hand, analyzing a loop or using your own Modelica libraries.
- **[Reference](reference/index.md)**: the Fabelica library part by part, diagram files and their annotations, modes and panels, OPC UA, linear analysis, keys and menus.
- **[Explanation](explanation/index.md)**: how a diagram runs, the Fabelica library and how it is built, what linearization means, advanced process control, and rumoca, the Modelica engine.

## What it does

- **Diagrams of plants.** Place parts from the Component Library, by a quick search where you double-click, or by dragging them from the library panel; each shows its connectors and, for many, what it does (a valve's characteristic, a pump's curve). Connections take their color from what they carry: fluid, analog or binary signals.
- **Three modes.** *Design* to draw, *Simulate* to run the experiment and plot it, *Real time* to run it paced, with live values and faceplates on the diagram and its inputs at hand.
- **A PLC in the loop.** fabelica is an OPC UA server for a PLC, or a client of one, each coupling signal a node; or it is the plant behind a PLC's PROFINET IO devices, simulated by pn-device-sim, each signal a channel.
- **Controllers as code.** A diagram of controllers and logic exports as C for a microcontroller or as IEC 61131-3 Structured Text for a PLC, as text or as PLCopen XML with an example program.
- **Model predictive control.** An MPC of the plant's own model, a linear MPC made from a linearization at a button, and an APC process that runs the plant's full model beside a PLC.
- **Linear analysis**: analysis points on signals, an operating point where the run is (or its steady state), Bode, step, Nyquist, poles and zeros, the modes and the states that carry them, the matrices for MATLAB, Python or Modelica; exact derivatives.
- **Machines in 3D.** Modelica's MultiBody parts and the library's Handling assemblies (conveyors, cylinders, swivels, grippers, linear axes, rotary tables) drawn in a 3D view as the run moves them, in looks of OpenSCAD or from CAD files. A part is picked, moved and sized in the view, its start checked before a run; a run plays back and exports as an MP4 video or a glTF scene ([Build a machine in 3D](how-to/machines-in-3d.md)).
- **Circuits** in the widespread `.asc` format, with ngspice: transient, AC, noise, sweeps, poles and zeros.

## Get it

[Install it](install.md): a release for macOS or Windows, or built from source. fabelica is free software under the AGPL-3.0-or-later; it grew out of the circuit simulator [nomospice](https://github.com/mprotogerakis/nomospice).
