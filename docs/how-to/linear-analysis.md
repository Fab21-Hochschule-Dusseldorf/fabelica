# Analyze a loop linearly

The **Linear analysis** panel linearizes a diagram at an operating point: between the inputs and outputs you mark, it gives the Bode diagram, the step response, the Nyquist plot, the poles and zeros, the modes and the matrices A, B, C, D. The derivatives are exact (rumoca's automatic differentiation), not finite differences. The tutorial [Analyze a level control loop](../tutorial/level-loop.md) does it step by step on the example [LevelControl](../examples/tanks-and-levels.md#levelcontrol).

## Mark the inputs and outputs

Right-click the connection of an analog signal from an output to an input (a blue one between Real signal connectors; a measuring point's line is none, and offers no analysis point) and choose an analysis point:

- **Analysis point: Input perturbation (u)**: an input of the linear model, added to the signal there;
- **Analysis point: Output measurement (y)**: an output, the signal there;
- **Analysis point: Loop transfer, opened here (L)**: the loop opened at this connection, for its loop transfer, gain and phase margins and sensitivity peak.

The connection gets a badge, **u**, **y** or **L** (a loop's line broken either side of it). Choose the same item again, or **Remove analysis point**, to take it away. The points are saved with the diagram, in the connection's annotation (`__fabelica(analysis = "loop")`). A binary signal is not linearized.

Open the panel: **Linear analysis…** in the same menu (or in the menu of an empty spot), or the bottom panel's **Linear analysis** tab (++cmd+l++).

Inputs and outputs without a point on the diagram are added on the panel's left, under **Inputs and outputs**:

- **+ input (an open one)**: an input of a part that nothing is connected to, such as `v102.Position`, or one of the diagram's own analog inputs, such as `V102_Y` (both are suggested as you type); press ++enter++;
- **+ output (any variable)**: any variable of the model, such as `tank.level`; press ++enter++.

After a run both fields suggest names. **×** removes an added one.

## Choose the operating point

Under **Linearize at**, click where:

- **the run's state now**: where a run of this window is, or ended. In **Real time**, drive the plant where you want it (a level, a valve's opening), then click;
- **its start**: the model's start values;
- **steady state**: the state where all derivatives are 0, the inputs held, searched from the run's state now (without a run: from its start);
- a snapshot by its name (see [Run, pace and take snapshots](run-and-snapshots.md#take-a-snapshot)).

Each linearization is added under **Operating points** in its own color: its number of states and whether it is steady. *not steady: |dx/dt| …* names the state that still changes most: the curves then describe the plant only for the moment. *… states at their start values* means the snapshot did not set those. Untick an operating point to hide it, tick several to overlay them; **×** removes one. The panel keeps the last eight.

The model linearized is the diagram as it is now, edits since the run included.

## Read the results

![The Linear analysis panel: the Bode diagram from the outlet valve's position to the level](../img/linear/1-bode.png)

Choose the channel, input → output, in the list at the top right, and a tab:

- **Bode**: magnitude in dB and phase in degrees over ω in rad/s. For a loop (**L**) the line above gives its gain margin, phase margin (each with its frequency) and Ms, the peak of the sensitivity; Ms above 2 is marked as little robustness. fabelica takes the loop as negative feedback.
- **Step**: the linear model's response to a unit step of the input, as a deviation from the operating point, with the steady gain.
- **Nyquist**: the frequency response in the complex plane.
- **Poles & zeros**: × the model's poles, ○ the channel's zeros; left of the axis is stable. Point at one for its value.
- **Modes**: each pole with its natural frequency ω₀ and f₀, its damping ζ and time constant τ, and the states that carry it, with bars for their participation. An unstable mode is red.
- **Matrices**: A, B, C and D with their rows and columns named.

**Modes** and **Matrices** are of the whole model, not a channel: they show the first operating point ticked.

![The Modes tab: each mode's frequency, damping, time constant and the states carrying it](../img/linear/4-modes.png)

A channel that has no effect at the operating point (an actuator at its stop, a limit reached) is named above the chart instead of drawn: its response is 0. Linearize somewhere else.

### Dead times

A **DeadTime** block in the diagram is kept as what it is. Its output answers nothing at once, so fabelica cuts it open for the linearization and closes it again in the analysis:

- **Bode**, **Nyquist**, a loop's margins and the **Step** response have the dead time as it is: the phase falls by ω·T on and on, the step's answer begins T late. That holds for a dead time in a feedback too.
- **Poles & zeros**, **Modes**, **Matrices** and a LinearMPC's model need a model of finitely many states: there a Padé approximant of order 3 stands in the dead time's place, with three states named after the block, `dead (Padé 1)` to `(Padé 3)`. It is right in phase up to some 3/T rad/s; its poles and zeros are among those shown.

A note above the chart names the dead times and their times. The operating point takes what leaves a dead time from the run (**the run's state now**), and at **its start** or a **steady state** what enters it.

It makes no difference where a DeadTime stands: in the diagram or inside a part of your own, a subsystem, however deep; the note names it by its path, `pump.dead`. A sampled dead time (Automation.Sampled) is not treated so: a channel through it shows no effect.

## Export the matrices

![The Matrices tab: A, B, C and D, with the buttons to copy them](../img/linear/5-matrices.png)

On the **Matrices** tab, click one of **copy as**:

- **MATLAB (ss)**: `A = […]; … sys = ss(A, B, C, D, 'StateName', …)`;
- **Python (control)**: for the python-control package, `control.ss(A, B, C, D, states = …)`;
- **Modelica (LinearSystems2)**: a `Modelica_LinearSystems2.StateSpace` record.

The text, with the names of the states, inputs and outputs, is on the clipboard; paste it where you need it.

## A model predictive controller of the channel

Choose a channel, from the manipulated variable to the controlled one, and click **LinearMPC** at the top. In a loop opened at an L point that is the channel from the L point to the controlled variable (… (L) → `tank.level`), not the first one listed, L to L, which runs through the controller back to its own output: that one the button refuses. Then a [LinearMPC](model-predictive-control.md#a-linear-mpc) with this linearization as its model is on the clipboard. Paste it into the diagram (⌘V) and connect its SP, PV and Y. It keeps the states between the channel's input and output (those the input moves and the output sees), its operating point is where you linearized, its horizon four times its slowest time constant. Shorten the horizon for a faster response.

## Enlarge the charts {#give-the-analysis-room}

![The side column hidden: in the low, wide panel the magnitude and the phase side by side](../img/linear/6-wide.png)

- The button at the top left hides the side column; the charts take its room.
- **own window** moves the analysis into a window of its own, *… — linear analysis*. The bottom panel then says so and can bring it forward. Close that window and the analysis is back in the panel, with everything done there.

For what the numbers mean see [Linearization](../explanation/linearization.md); every field is listed in the [Linear analysis reference](../reference/linear-analysis.md).
