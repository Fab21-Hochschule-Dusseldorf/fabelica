# Tutorials

Lessons that build on each other: four on process simulation, four on circuits, and one in 3D. Do each group in order; each lesson takes ten to twenty minutes and ends with what you have learned. You need fabelica [installed](../install.md). The tutorials use the macOS keys; on Windows and Linux press ++ctrl++ where they say ++cmd++.

## Process simulation

1. **[Your first process simulation](process-first.md)**: open a tank plant, read its parts, run it to its end in Simulate and paced in Real time, and operate it by hand.
2. **[Build a tank system](process-build.md)**: place parts with the quick search, connect them, set a boundary's pressure and the valves' positions, run it and plot the level.
3. **[Analyze a level control loop](level-loop.md)**: a PI controller holds a tank's level; raise its set point in Real time, linearize the loop at its steady state, read its margins, and compare a faster controller.
4. **[Control a level with a model predictive controller](mpc.md)**: linearize the tank, make a linear MPC of it at a button, put it in the PI controller's place and compare, then export it as Structured Text for a PLC.
5. **[IO-Link devices on a simulated master](io-link.md)**: a tank's sensor and valve as IO-Link devices of a master pn-device-sim simulates; couple the model to them, and close the loop with a PLC.

## Circuit simulation

1. **[Your first circuit](first-circuit.md)**: draw an RC low-pass, run a transient analysis, probe a voltage and a current, measure with cursors.
2. **[Frequency response](frequency-response.md)**: the same filter in an AC analysis: Bode plot, corner frequency, Nyquist plot, and two analyses in result tabs.
3. **[Sweeps and measurements](sweeps.md)**: run the filter for several capacitor values, measure each run, and simulate tolerances.
4. **[Your own block](blocks.md)**: turn the filter into a block with its own symbol and use it twice.

## 3D

1. **[Build an inverted pendulum](pendulum.md)**: a cart and a pendulum of MultiBody parts, watched in 3D; pushed by hand in Real time it falls; linearize it upright, make a state feedback (LQR) at a button that holds it, and give it a look of its own in OpenSCAD.

The circuit lessons and the model predictive controller's are also narrated videos of a few minutes, on their pages (the circuit lessons on YouTube too).

After the process lessons, the [examples](../examples/index.md) are 36 plants to explore by theme, each with what to try and what you should see.
