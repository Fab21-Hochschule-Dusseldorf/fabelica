# Advanced process control

A model predictive controller predicts its plant with a model of it. fabelica has the plant's model, and the question is where that model runs and in what form. fabelica's answer splits the work into two layers, as APC in the process industries usually does.

## Two layers: the PLC's MPC and the APC process {#two-layers}

```
fabelica (window)        control system / HMI
  engineering,            on/off, limits
  trends, tuning
        \                 /
         OPC UA (the APC process's server)
                 |
   APC process: fabelica without a window, the plant's full model,
   a nonlinear MPC, the model linearized again as the plant moves
                 |
         OPC UA (client to the PLC)
                 |
   PLC: basic control, interlocks, a linear MPC (exported code),
   the APC's heartbeat watched, local set points as the fallback
```

**The PLC** runs what must run every cycle, deterministically: its basic control loops and interlocks, and a model predictive controller of a linear model of the plant ([LinearMPC](#the-plcs-mpc), exported as Structured Text). It works without the layer above it.

**The APC process** runs on an industrial PC. It is fabelica itself, started without a window, with the plant's full model, the same one the engineer tested in fabelica. It reads the plant's measurements from the PLC, and from them and the model it computes:

- **a nonlinear MPC** of the full model, whose moves go to the PLC as set points of its controllers;
- **the model linearized anew** at the plant's present operating point, every few minutes, written into the PLC's LinearMPC as its matrices, so that the PLC's MPC always has a model that fits where the plant is.

The PLC stays in charge. It decides whether it takes what the APC sends (its mode "APC on"), limits it, and watches the APC's heartbeat: without one, it goes back to its own set points, and its LinearMPC keeps the last model it was given.

## The PLC's MPC

**Fabelica.Automation.Predictive.LinearMPC** predicts with a linear model `x' = A x + B (u - U0)`, `y = Y0 + C x + D (u - U0)` around an operating point (U0, Y0):

- the model is discretized exactly (the matrix exponential, at Startup and whenever its matrices change), so fast modes need no short steps;
- the prediction is the free response of its state plus the moves' step responses, and the plan of least cost is a small quadratic problem solved in a fixed number of sweeps, so its time per cycle is known in advance;
- an observer, a Kalman filter worked out from the model, starts the model where the measurement is and takes what the two differ by as a disturbance beside the manipulated variable, which makes it hold its set point without an offset.

Its model comes from fabelica's [linear analysis](linearization.md): linearize the plant between the manipulated variable and the controlled one, and the analysis gives a LinearMPC with that model, its operating point and a horizon fitted to its slowest mode, to paste into a diagram ([how](../how-to/model-predictive-control.md#a-linear-mpc)). States the controlled variable does not see, or the manipulated variable does not move, are left out. A linear model fits near its point; the example [LevelLinearMPC](../examples/tanks-and-levels.md#levellinearmpc) shows what happens away from it, and why the APC gives it a new one.

## The APC process

An **APC file** (`.apc`, JSON) describes one APC application:

- the plant's model: a diagram, with its manipulated variables (MVs: inputs), controlled variables (CVs: any of its variables) and measured disturbances (DVs: inputs);
- each MV's limits and move weight, and where it goes in the PLC (an OPC UA node);
- each CV's set point, its limits and weight, and where it is measured (an OPC UA node);
- the cycle, the horizon, the PLC's endpoint, its heartbeat and enable nodes, its own server's port.

`fabelica --apc plant.apc` runs it without a window, as a service of the industrial PC ([how](../how-to/advanced-process-control.md)). Each cycle it:

1. reads the measurements, the MVs as the PLC applies them and the DVs;
2. steps the full model with them: its estimate of the plant's state; the measurement less the model is an offset of each CV;
3. linearizes the full model exactly where it is now and predicts by that linearization: the CVs' drift there with the MVs held, and each move's response; then it solves the quadratic problem of the moves. Linearized anew each cycle, the prediction follows the plant's nonlinearity as the plant moves (successive linearization). Along its plan instead (`"prediction": "trajectory"`: the model simulated with last cycle's plan, linearized where each move starts), it follows the nonlinearity within the horizon too: a time-varying linear prediction, a step towards a nonlinear MPC that solves the full model itself;
4. writes the first moves and its heartbeat to the PLC.

It serves its own OPC UA server: its state (off, standby, on), each CV with its offset, set point, limits and prediction, each MV with its next move and limits. fabelica's window connects to it as its operator station (the bottom panel's **APC** tab), with trends; a control system's HMI can switch it on and off and set its set points and limits through the same variables.

## From engineering to operation

1. Model the plant in fabelica.
2. Lay out the APC: its MVs, CVs and DVs, their limits and weights, in its APC file, written by hand.
3. Test it in fabelica against the simulated plant (the APC started from the **APC** tab), also with the real PLC in the loop (PROFINET or OPC UA coupling): the APC's virtual commissioning.
4. Start the same APC file on the industrial PC, its OPC UA endpoint the real PLC's.
5. Watch and operate it from fabelica's window or the control system.

## Why not the full model in the PLC

The full model of a fluid plant has algebraic loops (the pressures and flows of a net solved together) and fast, stiff dynamics. Code for a PLC (eFMI's GALEC, which fabelica exports) computes each variable in turn, without a solver, so such a model cannot be exported today; a solver in the code is possible in principle (a Newton iteration of fixed steps, an implicit integration), but a nonlinear MPC evaluates its model tens of thousands of times a cycle, which a PLC cannot afford for a full model. One step of it a cycle, as a soft sensor, would be affordable; that is a possible later step.
