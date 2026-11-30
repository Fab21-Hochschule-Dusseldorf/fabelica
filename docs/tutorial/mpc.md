# Control a level with a model predictive controller

In this tutorial a model predictive controller takes over a tank's level from a PI controller. You linearize the tank where it runs, let fabelica make a linear MPC of that model, put it in the PI controller's place and compare the two. Then you make the controller a model of its own and export it as Structured Text for a PLC. It takes about twenty minutes. You should know [how to analyze a level control loop](level-loop.md).

!!! tip "As a video"
    <video controls preload="none" poster="../img/mpc/05-mpc.png" style="width: 100%">
      <source src="../videos/mpc.mp4" type="video/mp4">
      <track kind="captions" src="../videos/mpc.vtt" srclang="en" label="English">
    </video>
    Its narrator's voice is synthetic.

![The LevelControl example: the PI controller lic101 above the tank, its output to the feed valve v101 with an orange L on that line, the level indicator's output back to the controller](../img/mpc/01-loop.png)

Open the example **Level control loop**, LevelControl, and save it in a folder of your own: the controller will become a model beside it. A PI controller, lic101, holds the tank's level by its feed valve v101. The orange L on the line from the controller to the valve is a linear analysis point, where fabelica opens the loop to measure the plant.

## Watch the PI controller

![Real time: the level held at 1 m, then, after the set point is raised to 1.4 m at 300 s, overshooting to 1.45 m and settling at 1.4 m](../img/mpc/02-pi.png)

Switch to **Real time**, set **Pacing** to 50× and click **Run**. At some 300 seconds set LIC101_SP to `1.4` in the **Signals** tab. The PI controller opens the feed valve, and the level overshoots to 1.45 m before it settles at 1.4 m, within a centimetre after some ten minutes.

## Linearize the plant and make an MPC of it

![The Linear analysis tab: the channel from the loop point to the tank's level, its step response rising to 0.215 m per percent over some 10000 s, and the LinearMPC button beside the channel](../img/mpc/03-linear.png)

Open the **Linear analysis** tab, add `tank.level` as an output and click **steady state**: fabelica linearizes the model where the run has settled, at 1.4 m with the feed valve at 13 %. Choose the channel from the loop point to **tank.level**: this is the plant, from the valve's position to the level. Its step response rises by 0.215 m per percent with a time constant of some 45 minutes. Click **LinearMPC**. fabelica makes a model predictive controller of this channel, its model the linearization and its operating point where it was made, and copies it.

## Put it in the PI controller's place

![The LinearMPC lmpc above the tank in the PI controller's place, mirrored, its set point from LIC101_SP, its measurement from the level indicator, its output to the feed valve; its properties on the right: the model's matrices A, B, C and D](../img/mpc/04-placed.png)

Stop the run and switch back to **Design**. Delete the PI controller, press ++cmd+v++ and click where it was. Press ++ctrl+e++ to mirror the new controller, so that its inputs face the set point and the level, and connect it: LIC101_SP to its SP, the level indicator's PV to its PV, and its Y to the feed valve's Position. A right-click on the empty diagram and **Route all connections** tidies the lines. Its properties hold the model: A, B, C and D, and the operating point U0 and Y0. fabelica proposed a horizon of four of the plant's time constants and a cycle of a thirtieth of it, the rule for a controller that waits for the plant. This valve fills the tank far faster than the tank settles by itself, so set **Horizon** to `60` and **Ts** to `2`: a minute ahead, every two seconds.

## Run it

![Real time with the LinearMPC: the level held at 1 m, then, after the set point is raised to 1.4 m at 300 s, rising to 1.4 m in some two minutes without overshoot](../img/mpc/05-mpc.png)

Run it in **Real time** again and raise the set point to `1.4` at 300 seconds. The model predictive controller opens the valve fully, eases it as its prediction comes near the set point, and brings the level to 1.4 m in some two minutes without overshoot. Its model was made at 1.4 m, while the tank started at 1 m, where it drains more slowly. The controller's observer put the model where the measurement was at its first cycle, and what the tank and its linear model differ by it takes as a disturbance beside the valve (`lmpc.Disturbance`), which its plan makes up for: the level holds at 1 m before the step and at 1.4 m after it. A linear model fits near its point; [Linear model predictive level control](../examples/tanks-and-levels.md#levellinearmpc) shows more of that.

## Make the controller a model of its own

![The Create Subsystem dialog: lmpc becomes a model of its own, LevelController.mo beside this diagram](../img/mpc/06-subsystem.png)

Code is exported from a diagram of the controller alone: the tank's fluid parts do not go onto a PLC. Right-click the controller and choose **Create subsystem**, name it `LevelController` and click **OK**. fabelica writes LevelController.mo beside the diagram, the controller with a connector for each of its lines, and puts it in the controller's place.

![LevelController: the LinearMPC with the connectors lmpc_SP and lmpc_PV in and lmpc_Y out](../img/mpc/07-controller.png)

Open LevelController. It holds the controller and three connectors, which become the code's inputs and output. Mirror the controller back and route its lines as before.

## Export it

![The Export Code as Structured Text dialog with a cycle time of 2 s](../img/mpc/08-export.png)

Choose **File**, **Export Code as Structured Text**, enter the cycle time `2`, the controller's Ts, and choose a folder. fabelica writes LevelController.st: a function block for a PLC, to be called once every two seconds by a cyclic task, and the functions it uses.

```
FUNCTION_BLOCK LevelController
VAR_INPUT
    lmpc_SP : LREAL := 0.0;
    lmpc_PV : LREAL := 0.0;
    (* parameters *)
    lmpc_A : ARRAY[1..1, 1..1] OF LREAL := [-0.000367068];
    lmpc_B : ARRAY[1..1] OF LREAL := [7.87374E-5];
    ...
END_VAR
VAR_OUTPUT
    lmpc_Y : LREAL := 0.0;
    Error : BOOL;
END_VAR
```

Its parameters are inputs with their defaults, so the PLC can set the model and the limits; **Error** marks a cycle whose outputs are not to be trusted. **File**, **Export Code as PLCopen XML** writes the same block as a file a PLC's development environment imports whole, with a program that calls it as an example of its wiring and notes on what stays to do by hand; **Export Code as C** makes the same controller for a microcontroller.

## What you have done

- watched a PI controller take a set point step;
- linearized the plant where it ran and made a model predictive controller of it at a button;
- put it in the loop, set its horizon and cycle, and compared it;
- made it a model of its own and exported it as Structured Text.

How the exported controller is tested on a PLC against the plant in fabelica, over PROFINET: [Test an exported controller on a PLC](../how-to/plc-in-the-loop.md). A controller whose model is the plant's nonlinear one, and its tuning: [Use a model predictive controller](../how-to/model-predictive-control.md). Why there are two, and what runs where: [Advanced process control](../explanation/advanced-process-control.md).
