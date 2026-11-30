# How a diagram runs

A SPICE schematic is a drawing, and fabelica turns it into a netlist before ngspice can run it. A Modelica diagram is different: the `.mo` file *is* the model. Its parts are component declarations, its connections are `connect` equations, and the drawing lives in their annotations. Nothing is netlisted. What runs is that text, with a few additions fabelica makes for the run, compiled by rumoca and stepped by one of its solvers.

## The diagram's text

fabelica reads a diagram with a scanner of its own, statement by statement. A component with a placement becomes a part, a `connect` with a line becomes a connection, and everything else (equations, other declarations, comments, blank lines) is kept as text and written back byte for byte. Saving rewrites only what changed: moving one part changes one line of the file, and the file stays a plain Modelica model, which other Modelica tools open as they would any other.

The names the diagram uses are looked up in its source roots: the diagram's folder, the bundled Fabelica library, the Modelica Standard Library 4.1.0 that ships with fabelica, and the project's library folders. A diagram that belongs to a package (`within P;`) runs as a model of its own, with the package's root folder as a source root.

## Checks before rumoca

Some mistakes rumoca would report in its own terms, deep inside a library class, or not at all. fabelica looks for them first, in the diagram as drawn:

- **One medium per fluid net.** Every Modelica.Fluid component carries its medium as a package. What a connection passes between two components (a specific enthalpy, mass fractions) only means something in one medium: an enthalpy of constant-property water read as one of steam is another temperature. A net whose parts have different media is an error; the parts that differ from the medium most of the net has are marked. A NetMedium in the net sets one medium for all of them (see [The Fabelica library](library.md#media-and-nets)).
- **A mixture where a part needs one.** A reactor or a column works on the components A, B, C, D and I. In a net of a pure medium there is nothing for it to react or to separate, so that is an error too.
- **An Integer into a Real.** A step chain's Step is an Integer; connected straight to a Real input or output it is an error, and the message names the block to put between them, `Modelica.Blocks.Math.IntegerToReal`.
- **Fluid ports connected to nothing** are warnings: nothing flows there, which may be what you meant.

An error stops the run before rumoca starts. The design marks the part red and shows the message when you hover over it. If rumoca fails later, the parts its errors name are marked the same way.

## The prepared model

What rumoca compiles is the diagram with some additions that exist only for the run. The file itself is not changed.

- **Open inputs.** An input of a component that nothing connects and that is given no value takes a preset: the start value its class gives it (a drive's run times, for example), else 0 or false. A diagram therefore runs without a source on every input, and in Real time each such input can be set by hand.
- **Forceable signals.** A signal connection from an output to an input becomes an equation, `to = if force__to then forceval__to else from`, with the switch and the value as inputs of the run. Forcing a signal by hand (manual mode) changes what the receiving side sees, while the equations of the sending side go on. A value that a component's class binds, such as a tank's level, can be forced the same way: the part runs as a class that extends its own with that binding switched.
- **The folder's other models** that the diagram places (a hierarchy of diagrams) are compiled with it, each one whole. One that does not parse stops only the diagrams that use it.
- **SPICE blocks.** A schematic in the diagram's folder with port labels can be placed as a component. ngspice runs all the blocks of the diagram as subcircuits of one deck, in step with the model. At each step it takes the blocks' inputs from the model's values at the start of the step and simulates the step; the blocks' outputs are then the model's inputs for that step. The exchange is explicit, so a signal that goes around through both sides is one step late. Only signals cross between the two solvers: electrical connections between a Modelica diagram and a schematic are not supported, and SPICE blocks run only at the top level of the diagram that is run.

## From Modelica to a DAE

rumoca compiles the prepared text in phases. It parses it, resolves every name through the source roots, instantiates the classes with their modifiers and redeclarations, and flattens them into one set of variables and equations. A structural analysis then assigns each equation the unknown it is solved for, differentiates equations where the model's index requires it, and selects the states. The result is a DAE: a system of differential and algebraic equations in the states, the algebraic unknowns, the inputs and the parameters.

The model check, which fabelica runs by itself a moment after each edit, stops at this point. It reports how many equations, unknowns and states the model has (in the **Log**), or what is wrong, at its place in the text where it is there (in the **Problems** tab), and rumoca's warnings. It compiles the model as a run does, the switches for operating its signals by hand among it (they count among its equations and unknowns), and keeps the result: a run of a diagram that has been checked starts without compiling it again, and so does a run started once more.

For a run, rumoca lowers the DAE to programs, compiles them to machine code and starts a session. Every input needs a value from the start, which is one more reason why open inputs get a preset. The session first solves the initialization: values for every variable that satisfy the equations and the model's initial conditions.

## The solvers

A session integrates the model with one of two methods. Each diagram chooses its own in the Inspector (with nothing selected) under Solver, and the choice is kept in its experiment annotation as `__fabelica_solver`.

| | explicit (default) | implicit BDF |
|---|---|---|
| method | Dormand–Prince 5(4), adaptive steps | backward differentiation formulas (Diffsol) |
| one step costs | a few evaluations of the equations | a nonlinear solve with the Jacobian |
| step size limited by | accuracy, and stability: the fastest time constant | accuracy |
| suits | most plants | stiff models |

A model is **stiff** when its time constants lie far apart: a fast controller on a slow tank, a small volume in a large heating loop. An explicit method has to take steps on the scale of the fastest time constant even after that motion has died away, or it becomes unstable. On a stiff model it crawls, or stops with an error. An implicit method stays stable with long steps and pays for it with more work per step. On a plant that is not stiff, the explicit method is the faster of the two, which is why it is the default.

*Automatic* lets rumoca decide once, before the run starts: BDF where its initial linearization of the model is available, else the explicit method. It does not switch methods after a failure.

Both methods choose their own step sizes. The experiment's **Interval** is not the integration step but the grid on which fabelica records values, applies new inputs, steps SPICE blocks and paces the run.

A step from one point of that grid to the next that has not come back after 30 seconds of the clock (a paced run's waits not counted; the run's first step, in which the model's code is made ready, has five minutes) ends the run, with *stopped at … s: its step from there has not come back* in the **Log**: the solver is stuck at that time, on equations it cannot solve there or on steps without end. rumoca's solver cannot be interrupted, so its computation is left to itself and goes on using a processor core until fabelica closes. A SPICE blocks' step that does not come back is halted in ngspice; while ngspice does not halt, every SPICE run after it is refused with a message, not left waiting (restart fabelica if it never does). Events without end at one instant end the run at once, with rumoca's own message.

## Real time pacing

Pacing says how many simulated seconds pass per second of the clock. It is off in Simulate by default (the run goes as fast as it computes) and 1 × in Real time; 0.1 × to 600 × can be chosen, also while a run goes. A paced run sleeps after each step until the next one is due, in short naps, so that Stop, Pause or a new pace take effect at once.

A step that ends more than 200 ms late counts as an **overrun**, and the clock in the toolbar shows a `!`. The schedule then starts again from the current time instead of catching up in a burst: a PLC sees a plant that ran slow for a moment, not one that jumps ahead.

This is pacing on an ordinary thread of the operating system, not hard real time. No step is guaranteed to finish in time, and a model too slow for its pace falls behind. A Real time run goes on until it is stopped; a run in Simulate ends at the experiment's StopTime.

## The run's record

A run records every variable at every step, in memory. The plots draw from this record while the run goes and after it ends. A run holds at most 2 million steps and 100 million values (about 800 MB). A run to its StopTime that would need more is refused before it starts; a run until stopped drops its oldest tenth when it is full and goes on, so Real time can run for days.

fabelica keeps the record of the latest run only. Starting a run stops the one before, but only once the new model has compiled: a diagram that fails to compile leaves the earlier run going.

## Snapshots

A **snapshot** is a run's state at one instant: the value of every variable at the last recorded step. Snapshots are kept with the project, in the folder's `fabelica.json`, per diagram, and the next run can start from one.

rumoca cannot change the state of a session that is running, so a run from a snapshot is a new session. It starts at the snapshot's time, with its inputs at the snapshot's values, and the snapshot's values of the model's continuous states seed its initialization; every other value follows from the equations. A state whose class fixes its initial value with an initial equation is solved from that equation again rather than restored. The Fabelica library's components therefore use free initial values (start values) wherever they can, a drive's position included; the boiler drum keeps Modelica.Fluid's fixed ones, so a snapshot does not restore it. A snapshot taken before the diagram changed still restores the states it has values for; names that are no longer states are left out. Discrete values (a latch's state, a step chain's step, a controller's held output, when an edge last came) are not restored: rumoca takes start values for continuous states only, so they start from their start values again.

## OPC UA and PROFINET

The **coupling signals** are the diagram's top-level input and output connectors, by their names. A coupling makes them available to a PLC, a PLC simulator or an HMI: over OPC UA in one of two roles, or over PROFINET as the channels of IO device stations.

As a **server**, fabelica serves each signal as a variable under Objects/Signals. Outputs can be read and subscribed to, inputs also written. A value written goes into the run before its next step; the outputs are published with the run's reports, at most every 50 ms.

As a **client**, fabelica couples to a PLC's server every 100 ms. It reads the PLC's variables for the model's inputs and passes on those that changed, and it writes the model's outputs that changed since the last cycle, each in the type of the PLC's variable. When the connection fails it says so once; when it works again, it writes every output anew, as a PLC that restarted needs.

The model's steps, its reports and the coupling's cycle each run on their own clock and meet in the latest values. A command from the PLC takes effect at the model's next step after the next coupling cycle, and the plant's answer reaches the PLC with a later report and cycle. For PLC logic and process dynamics of seconds, which is what virtual commissioning needs, this is ample; for closed loops of a few milliseconds it is not. A coupling ends with its run, so a PLC never sees a plant that has stopped but still looks alive.

Both roles take a login and Basic256Sha256 encryption. The other side's certificate is trusted as it comes: that suits a laboratory or commissioning network, not an open one.

Over **PROFINET**, fabelica does not talk to the PLC itself: pn-device-sim, a program of its own, shows the PLC its IO device stations, and fabelica reads and sets their channels through its HTTP interface every 50 ms. The PLC sees remote I/O and nothing of fabelica ([Couple to a PLC over PROFINET](../how-to/profinet.md)).
