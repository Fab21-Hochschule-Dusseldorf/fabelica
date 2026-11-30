# Analyze a level control loop

In this tutorial a PI controller holds a tank's level. You raise its set point while the plant runs, linearize the loop where it has settled, read how robust it is, and compare a faster controller. It takes about fifteen minutes. You should know [your first process simulation](process-first.md).

![The LevelControl example: the controller lic101 above the tank, its output to the feed valve v101 with an orange L on that line, the level indicator's output back to the controller](../img/level-loop/01-loop.png)

Open the example **Level control loop** (LevelControl). The tank is the one of TankWithPlc, without pump and heater: water comes in through the feed valve v101 and leaves through the outlet valve v102 by gravity. The level indicator lt101 measures the level, and the controller lic101, a PI controller from the Modelica Standard Library (`Modelica.Blocks.Continuous.LimPID`, gain 200 %/m, integral time 200 s, output limited to 0…100 %), sets the feed valve's position so that the level follows its set point LIC101_SP. The outlet valve's position V102_Y is the disturbance.

The small orange **L** on the line from the controller to the feed valve is a linear analysis point: there fabelica will open the loop to measure it. You put one on any signal's connection with a right-click, **Analysis point**: **u** perturbs the signal, **y** measures it, **L** does both with the loop opened there.

## Raise the set point

![Real time: the level held at 1 m, then, after the set point is raised to 1.4 m at 300 s, rising with a small overshoot to 1.45 m and settling at 1.4 m](../img/level-loop/02-setpoint.png)

Switch to **Real time**, set **Pacing** to 50× and click **Run**. The level stays near its 1 m set point (it dips a little at first, while the integral action builds up). In the **Signals** tab set LIC101_SP to `1.4`: the controller opens the feed valve, the level rises, overshoots a little to 1.45 m and settles at 1.4 m after some ten minutes of plant time. The feed valve settles at 13 %.

## Linearize the loop

![The Linear analysis tab: linearized at the steady state; the loop's Bode diagram, its gain margin infinite, its phase margin 74.4 degrees at 0.0165 rad/s](../img/level-loop/03-bode.png)

Open the **Linear analysis** tab and add `tank.level` as an output (**+ output**). Then click **steady state**: fabelica searches the steady state from where the run is (all derivatives 0, the set point held), and linearizes the model there between its analysis points and the outputs added. This takes a second or two. With the loop opened at the L point, the first channel is the loop transfer L itself, from the point back to the point.

The line above the chart says how robust the loop is: no gain margin limit (the phase never reaches −180°, so no gain makes it unstable), a phase margin of 74.4° at the crossover frequency of 0.0165 rad/s, and a sensitivity peak Ms of about 1. A phase margin above 45° and an Ms below 2 are a well-damped loop. The Bode diagram shows why: below the crossover the controller's integral action and the tank make L fall at 20 dB per decade, and the phase dips only briefly towards −150°.

## Look at the plant

![The Step tab of the channel from the loop point to the tank's level: the level rising to 0.215 m per percent of valve position over about 10000 s](../img/level-loop/04-step.png)

Choose the channel **lic101.y → v101.Position (L) → tank.level** at the top right and open **Step**. This is the plant with the loop open: how the level answers a step of one percent in the feed valve's position. It rises by 0.215 m in the end, with a time constant of some 45 minutes: a slow, self-regulating tank, because the outflow grows with the level.

![The Modes tab: a pole at 0 carried by the controller's integrator, the tank's at -0.000367 1/s (2720 s), the water temperature's at -0.000734 1/s](../img/level-loop/05-modes.png)

**Modes** lists the poles of the open loop and which states carry each: the controller's integrator at 0, the tank's volume with a time constant of 2720 s, and the water's temperature, which mixes towards the feed's. **Matrices** has A, B, C and D with their names, to copy for MATLAB, Python or Modelica.

## Compare a faster controller

![Two operating points in one Bode diagram: the original controller's loop and one with four times its gain, the second crossing 0 dB four times higher at 0.0632 rad/s with a phase margin of 85.8 degrees](../img/level-loop/06-compare.png)

Select the controller and set its gain **k** to `800`. Click **steady state** again: a second operating point joins the first, and both are drawn on top of each other. With four times the gain the loop crosses 0 dB four times higher, at 0.0632 rad/s: it settles four times faster. Its phase margin is even larger, 85.8°, because the crossover moves away from the dip of the phase. Untick an operating point to hide it, or click × to remove it.

## What you have done

- run a control loop in Real time and changed its set point;
- linearized it at its steady state between an analysis point and a variable;
- read its loop transfer's margins and its sensitivity peak;
- looked at the open plant's step response and modes;
- compared two controller settings in one diagram.

For every tab and number see [Analyze a loop linearly](../how-to/linear-analysis.md) and the [Linear analysis reference](../reference/linear-analysis.md); for what linearizing a plant means, and where it ends, see [Linearization](../explanation/linearization.md).

More level loops, with a feedforward, an override or a noisy level, are among the [examples](../examples/tanks-and-levels.md).
