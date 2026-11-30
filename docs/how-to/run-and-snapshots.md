# Run, pace and take snapshots

A Modelica diagram runs in one of two modes, chosen with the toolbar's **Design · Simulate · Real time** switch:

| | **Simulate** | **Real time** |
|---|---|---|
| A run goes | from its start to the StopTime | until you stop it |
| Pacing at first | off: as fast as it computes | 1 ×: as fast as the clock |
| You see | the plot where the diagram was, the model's parts and variables on the left, the Properties on the right | the diagram with live values and controls, the faceplates, a trend above it, the signals below |
| Coupling to a PLC (OPC UA, PROFINET) | none | as set for the diagram ([OPC UA](opc-ua.md), [PROFINET](profinet.md)) |

## Set the experiment

1. In **Design** or **Simulate**, click an empty spot so that nothing is selected. The Properties panel shows **Model**.
2. Set **StopTime**, the simulated seconds a run in **Simulate** goes, and **Interval**, the step of a run: how often it records its values, steps in **Real time** and exchanges values with a [SPICE block](spice-in-modelica.md). Press ++enter++ or leave the field.

fabelica writes them into the model's annotation, `annotation(experiment(StopTime = 1800, Interval = 0.5))`; its other settings stay as written. A model without them runs to 1 s in 500 steps. A new StopTime alone keeps the Interval; the Interval must be above 0 and at most the StopTime.

## Choose the solver

Below them, **Solver** chooses how rumoca integrates the model:

- **explicit (fast)**: the default, the fastest, for most plants;
- **implicit BDF (stiff models)**: for a model that crawls or stops with the explicit one, such as one with a fast controller or a heating loop;
- **automatic**: rumoca chooses.

The choice is written into the experiment annotation as `__fabelica_solver = "bdf"` (or `"auto"`); the explicit solver writes nothing. Other Modelica tools ignore it. Not every plant runs with every solver: if a run stops with one, try another.

## Run in Simulate

1. Choose **Simulate**, and press ++cmd+enter++ or click **Run**. In **Design**, ++cmd+enter++ switches to **Simulate** and runs.
2. Until the run steps, the button says **Halt**, and beside it the toolbar says what the start is doing, for how many seconds, and how far it is:

    ![The toolbar while a run starts: Halt, "Compiling the model", the seconds so far and a bar](../img/start-progress/1-compiling.png)

    | Phase | What happens |
    |---|---|
    | Reading the diagram | the diagram becomes Modelica text; its classes and units are looked up |
    | Compiling the model | rumoca compiles it. The first time after fabelica's start it reads the libraries too, which takes the longest; a model its check has compiled already takes no time here |
    | Building the simulation | the compiled model becomes a simulation and takes its start values |
    | Loading the SPICE blocks | ngspice loads the deck of a diagram's SPICE blocks (only where it has some) |
    | Making the coupling | a coupled run in **Real time** connects to its server or stations, or starts its own server |

    The bar goes by how long each phase took when this diagram was started before. A diagram started for the first time has nothing to go by: its bar only shows that the start goes on.

    Then the run goes to the StopTime. The clock beside the toolbar's controls shows the simulated time.
3. Tick variables to plot in the left panel's **Model · variables** tree, or in the bottom panel's **Variables** tab (++cmd+l++), where a part selected in the tree narrows the list to its own. With nothing plotted yet, the first run plots up to six of the diagram's output connectors, if it has any.

See [Plot and measure](plot-and-measure.md) for the plot itself. Parameters changed in the Properties panel take effect with the next run.

## Run in Real time

1. Choose **Real time** and press ++cmd+enter++ or click **Run**.
2. The run goes until you click **Stop**. **Pause** holds it, **Continue** goes on.
3. The diagram shows the plant's state: a valve's opening, a pump running, a tank's level. The plot above it is a trend; **The plot in a window of its own** (toolbar) gives the diagram the room, closing that window brings the plot back. If the diagram has input or output connectors, the bottom panel shows the **Signals**.

What you can do with the running plant: see [Operate a plant by hand](operate-by-hand.md).

## Pace a run

**Pacing** in the toolbar sets how fast simulated time runs against the clock: **off** (as fast as it computes), or 0.1 × to 600 ×. It takes effect at once, also while a run goes.

The clock shows the simulated time as h:mm:ss.s. A **!** after it means that steps took longer than the pace allows; point at the clock for how many. A run that falls behind does not catch up in a burst: it goes on at the pace from where it is.

## Take a snapshot

In **Real time**, while a run goes or after it, click **Snapshot** (the camera) in the toolbar. It keeps the state of the run now, every variable's value, named by its time: *Snapshot 0:12:30.0*.

The snapshots are kept per diagram in its folder's `fabelica.json`, once the diagram is saved there; a diagram not saved yet keeps them until its first save.

## Start a run from a snapshot

1. In **Simulate** or **Real time**, choose a snapshot in the list next to the clock (**from the start** is the model's own start). It is there once the diagram has a snapshot, and cannot be changed while a run goes.
2. Run. The run starts at the snapshot's time: the model's states (levels, temperatures, a drive's position) take the snapshot's values, the rest follows from them, and the diagram's input signals are as they were.

In **Simulate** the snapshot must lie before the StopTime; one at or past it is refused with a message in the **Log**.

## Runs and windows

A run belongs to the window that started it: only that window steers it, and closing the window stops it. Switching the mode while a run goes leaves it running at its pace; the next run is the new mode's.
