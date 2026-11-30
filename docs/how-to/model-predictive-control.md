# Use a model predictive controller

A model predictive controller (MPC) looks ahead. Every cycle it predicts, with a model of the plant, how its controlled variable will go over the next minutes for a plan of moves of its manipulated variable. It tries plans and keeps the one whose prediction stays nearest the set point, within the limits, with little movement. It sends that plan's first move, and the next cycle it plans again from what it then measures.

Where a PI controller reacts to a deviation, an MPC sees it coming: it keeps a level below its limit while it approaches it, and it takes a plant's nonlinearity into account because its model has it. The block **Fabelica.Automation.Predictive.MPC** is such a controller, for one manipulated and one controlled variable. The example [Model predictive level control](../examples/tanks-and-levels.md#levelmpc) sets it beside a PI controller.

## The block

| Connector | |
|---|---|
| **SP** | the set point of the controlled variable |
| **PV** | the controlled variable, measured |
| **Y** | the manipulated variable: the first move of the plan |

| Parameter | What it sets |
|---|---|
| **derivative**, **controlled** | the model (below) |
| **States**, **ModelParameters**, **XStart** | the model's number of states, its parameters, its state at the start |
| **Ts** | the cycle time: it plans once a cycle |
| **Horizon** | how far ahead it predicts |
| **Moves**, **StepsPerMove** | the plan: Moves moves over the horizon, each held for StepsPerMove prediction steps |
| **UMin**, **UMax** | the limits of the manipulated variable (hard: no plan passes them) |
| **YMin**, **YMax** | the limits of the controlled variable (soft: passing them costs LimitWeight) |
| **MoveWeight** | the cost of a move against the deviation: more, calmer and slower |
| **StateGain**, **DisturbanceGain** | the observer (below) |

The block is sampled: it runs once a cycle, as a PLC task runs it, and exports as C and as Structured Text ([Export a controller as code](export-code.md)).

## The model

The model is two functions:

- **derivative**: dx[i]/dt, the derivative of the state's i-th element, from the state x, the manipulated variable u, the disturbance d and the parameters p;
- **controlled**: the controlled variable from the state x and the parameters p.

The block comes with **TankLevel** (a tank's level: the feed through a valve, the outflow with the root of the level; p = cross section in m², feed at 100 % in m³/h, outflow at 1 m in m³/h), **FirstOrderLag** (p = gain, time constant) and **FirstState** (y = x[1]). A model of your own is a function that extends **Derivative** (or **Output**), in a file beside your diagram:

```modelica
function HeatedRoom "A room's air x[1] and walls x[2] in degC: heating u % of 5 kW into the air"
  extends Fabelica.Automation.Predictive.Derivative;
algorithm
  dxi := if i == 1 then (5000*u/100 - p[1]*(x[1] - x[2]) + d)/p[2]
         else (p[1]*(x[1] - x[2]) - p[3]*x[2])/p[4];
end HeatedRoom;
```

Its result is one element of the derivative, the i-th: a model of one state ignores i, a model of several gives each as `if i == 1 then … elseif i == 2 then …`.

and the block is set to it in its modifiers:

```modelica
Fabelica.Automation.Predictive.MPC tic(redeclare function derivative = HeatedRoom, States = 2, ModelParameters = {300, 1e6, 100, 2e7}, ...);
```

The model need not be the plant's whole model: a few states that catch its main behaviour are enough, and the observer corrects the rest. A model of the plant in fabelica is the place to check it.

## The observer

The model's state is not measured as such. Each cycle the block compares its prediction of the controlled variable with the measurement:

- **StateGain** says how much of the difference corrects each state. 1 for a state that is measured: the measurement itself. By default the first state takes it all and the others none: they go on as the model has them. Give a state that is not measured a correction of its own only where the model ties it to the measured one.
- **DisturbanceGain** says how much of it each cycle adds to the disturbance d, which the model takes as a load. This is what makes it hold the set point without an offset when the plant differs from the model or a load changes. 0 switches it off.

## A linear MPC

**Fabelica.Automation.Predictive.LinearMPC** predicts with a linear model around an operating point, `x' = A x + B (u - U0)`, `y = Y0 + C x + D (u - U0)`: a linearization of the plant. Its model needs no function of your own:

1. Linearize the plant in the [linear analysis](linear-analysis.md), with an analysis point on the manipulated variable (u) and one on the controlled variable (y), at the operating point it is to work at.
2. Choose that channel and click **LinearMPC**, then paste the controller into the diagram (⌘V) and connect it.

| Parameter | What it sets |
|---|---|
| **States**, **A**, **B**, **C**, **D** | the model |
| **U0**, **Y0** | the operating point: the manipulated and the controlled variable where the model was linearized |
| **Ts**, **Horizon**, **Moves**, **StepsPerMove**, **UMin** … **LimitWeight** | as the MPC's |
| **DisturbanceGain** | the observer: how fast a lasting difference between the measurement and the model becomes a disturbance (below); 1 by default |
| **F**, **ModelVersion** | the model's drift at its point (0 at a steady state); its version: changed, its state starts again at its new point (an [APC](advanced-process-control.md#give-the-plcs-linearmpc-its-model) gives it both) |

Its observer needs no setting up. At its first cycle it puts the model where the measurement is. From then on it takes what the measurement and the model differ by as a **Disturbance** that acts on the plant beside the manipulated variable, in its unit: a load that changed, or the plant away from the point its model was made at. The plan makes up for it, so the controlled variable comes to its set point without an offset. The gains are a Kalman filter's, worked out from the model each cycle, for a plant that integrates as for one that settles. **DisturbanceGain** sets its pace: more, and it follows a load faster and passes more of the measurement's noise on to the manipulated variable; 0, and what differs is an offset of the controlled variable alone (as DMC has it), which a slow plant makes up for only at its own pace.

It discretizes its model exactly, so fast modes need no short steps, and it predicts by superposition: the free response and each move's step response. Its plan is a quadratic problem it solves in a fixed number of sweeps. Each cycle costs a fraction of the MPC's, and its time is known in advance. Its matrices may be set while it runs: an [APC above it](../explanation/advanced-process-control.md) gives it the model at the plant's present point.

A linear model fits near its operating point. Far from it the offset makes up for the difference, at the pace of the model's own slowest mode: see [Linear model predictive level control](../examples/tanks-and-levels.md#levellinearmpc).

## Tuning

- **Horizon**: longer than the plant takes to settle after a move; a minute for the tank of the example.
- **Moves**: 1 holds one move over the whole horizon (calm, slower); 3 lets it plan a move first and settle later (faster).
- **StepsPerMove**: enough steps that the prediction is accurate; each is a Runge-Kutta step.
- **MoveWeight**: start with 0.5 and raise it where the manipulated variable moves too much.
- **Ts**: the PLC's cycle for it. Each cycle it predicts some hundred plans: on a PLC, give it a task of its own, every second or so.

## On a PLC

Exported as Structured Text, the controller runs on the PLC, and the plant can stay in fabelica, coupled to the PLC's inputs and outputs: [Test an exported controller on a PLC](plc-in-the-loop.md).
