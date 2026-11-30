# Build a control loop

The package `Fabelica.Automation.Control` holds controllers and the blocks a loop is built of. They sit beside the drives (`Fabelica.Automation.Drives`) in the group **Automation** of the Component Library. A loop built of them runs in the simulation itself, without a PLC: to try a control scheme, to tune it, or to stand in for a controller the PLC under test does not have.

## Which block for what

| Block | What it does | Use it for |
|---|---|---|
| **PIDController** | P, PI, PD or PID controller with limits, manual mode and a feedforward input | holding a level, a flow, a pressure, a temperature |
| **TwoPointController** | on below the set point, off above it, with a hysteresis | a heater, a compressor, a pump that only switches |
| **SplitRange** | one controller output on two actuators, one after the other | heating and cooling by one controller; a small and a large valve |
| **Selector** | the smaller or the larger of two signals, and which one | an override: a second controller takes the valve at a limit |
| **RatioStation** | `Y = Ratio · U + Bias` | one flow following another in a ratio |
| **LeadLag** | `K · (1 + TLead·s) / (1 + TLag·s)` | a feedforward with its timing; a lag alone as a filter |
| **DeadTime** | `Y(t) = U(t − T)` | a transport's delay: a measurement down a line, a conveyor |
| **SetpointRamp** | follows its input at a limited rate | set point changes that do not kick the loop |
| **LookupTable1D** | a characteristic curve from a table of points | a heating curve, a valve's characteristic made linear |
| **LookupTable2D** | a characteristic map over two inputs | a set point or a feedforward from two operating values |

The [reference](../reference/library.md#automationcontrol) lists every parameter and connector. In the Component Library each block's preview shows what it does.

A controller that predicts the plant by a model, with limits of both variables, is the model predictive controller of `Fabelica.Automation.Predictive` ([Use a model predictive controller](model-predictive-control.md)).

Each block has a sampled twin in `Fabelica.Automation.Sampled`, computed once a cycle as a PLC runs it: a loop built of them shows what the PLC's cycle does to it, and exports as C or Structured Text ([Export a controller as code](export-code.md)).

## The conventions

- **Units.** A controller's set point **SP** and process value **PV** are in the measured unit, whatever the indicator gives (m, bar, °C, kg/s). Its output **Y** is in %, from **YMin** to **YMax** (0 and 100): a valve's Position, a positioner's Value, a pump's Speed. The gain **Kp** is therefore in % of output per unit of PV: 200 for a level in m means the valve moves 2 % for a centimetre.
- **Times.** **Tn** is the integral time and **Tv** the derivative time, both in seconds; 0 switches the part off. The controller computes `Y = Kp · (e + 1/Tn · ∫e dt + Tv · de/dt) + FF`. The derivative part acts on PV alone, through a lag of Tv/FilterRatio, so a step of the set point does not kick the output. Without an integral part, **YStart** is the output's bias.
- **Which way it acts.** As it comes, the controller is reverse acting, the output **falls when PV rises above SP**: right for a heating valve, or for the inlet valve of a tank whose level it holds. With **DirectActing** it is direct acting, the output **rises when PV rises above SP**: right for a cooling valve, or for a tank's outlet valve. The same goes for the TwoPointController: on while PV is low, with DirectActing on while PV is high.
- **Limits.** Y stays between YMin and YMax. At a limit the integral part does not wind up: as soon as the deviation turns, Y leaves the limit.
- **Manual.** While the input **Manual** is 1, Y follows **YManual** (within the limits). The integral part follows too, so the change back to automatic is bumpless: Y goes on from where it was.
- **Hold.** While the input **Hold** is 1, Y stays what it was as Hold came (on from the start: YStart) and the integral part stands; released, Y goes on from there with PV as it is then. Connect a transmitter's Fault to it ([Build a measurement chain](measurement-chains.md)). Manual beats Hold.
- **Feedforward.** **FF** is added to the output, in % of it. Left open it is 0.
- **Open inputs.** In a diagram an input nothing is connected to takes its preset (FF and YManual 0, Manual and Hold off, a RatioStation's Ratio 1), or the value set in its properties. So a RatioStation's **Ratio** is set like a parameter, or connected.

## A level loop

Place a **PIDController** from Automation › Control, connect a level indicator's **PV** to its **PV**, a set point (an input of the diagram, or another block's output) to its **SP**, and its **Y** to the feed valve's **Position**. Set **Kp** and **Tn** in its properties. The loop as Modelica text:

```modelica
model LevelLoop "A tank's level held by a PI controller on its feed valve"
  inner Modelica.Fluid.System system;
  Fabelica.Process.Net.PressureBoundary feed(Pressure = 3) "Feed at 3 bar";
  Fabelica.Process.Valves.ControlValve v1(Kvs = 20) "Feed valve";
  Fabelica.Process.Vessels.StorageTank tank(Volume = 2, ShellLength = 2, NumberOfPorts = 2, PortHeights = {1.5, 0}, LevelStart = 50, Q = 0) "2 m high, 1 m2";
  Fabelica.Process.Valves.Valve v2(Kvs = 20, Position = 50) "Outlet valve, half open";
  Fabelica.Process.Net.PressureBoundary sink(Pressure = 1) "Outlet at 1 bar";
  Fabelica.Process.Measurements.LevelIndicator lt "The level in m";
  Fabelica.Automation.Control.PIDController lic(Kp = 200, Tn = 200, SP = 1.2, FF = 0, Manual = false, YManual = 0, Hold = false) "Level controller: 200 % a m, 200 s";
equation
  connect(feed.A, v1.A);
  connect(v1.B, tank.N[1]);
  connect(tank.N[2], v2.A);
  connect(v2.B, sink.A);
  connect(tank.M[1], lt.Measure);
  connect(lt.PV, lic.PV);
  connect(lic.Y, v1.Position);
  annotation(experiment(StopTime = 1800, Interval = 1));
end LevelLoop;
```

The level starts at 1 m and settles at the set point of 1.2 m, the feed valve at about 12 %: what then flows in is what the half-open outlet valve lets out. The controller acts as it comes, since more feed raises the level; on the outlet valve it would be DirectActing.

In text without a diagram, an input that nothing is connected to needs a value, as `FF = 0, Manual = false, YManual = 0, Hold = false` and the tank's `Q = 0` here. Placed in a diagram, they take their presets.

To see how the loop is tuned, mark its output as a loop analysis point and open [Linear analysis](linear-analysis.md).

## Tables

**LookupTable1D** reads `Y` from `U` by the points **X** (rising) and the values **Table**, one for each point, for example `X = {0, 30, 60, 100}`, `Table = {0, 60, 80, 100}`. **Interpolation** says what it gives between two points: Linear, Previous (the point before: steps) or Nearest (the nearer point). **Extrapolation** says what it gives beyond the first and the last point: Hold (the end's value) or Linear (the end segment's line on).

**LookupTable2D** reads `Y` from `U1` and `U2`: **X1** are the points of its rows, **X2** those of its columns, and **Table** has a value for each pair, written row by row: `[0, 10, 40; 20, 50, 70; 30, 80, 100]` for three points each. Between the points it is bilinear: in the middle of a cell it gives the mean of the cell's four corners.

Their symbols draw the curve from the table (the map: its first, middle and last column over U1), and in a run a dot where they are.

## The examples

Each block is at work in one of the examples:

| Example | Shows |
|---|---|
| [LevelControlFeedforward](../examples/tanks-and-levels.md#levelcontrolfeedforward) | a level loop with a set point ramp, manual mode and a feedforward from a characteristic map through a lag |
| [SplitRangeTemperature](../examples/heat-and-temperature.md#splitrangetemperature) | heating and cooling by one controller in split range |
| [FlowControlWithOverride](../examples/tanks-and-levels.md#flowcontrolwithoverride) | a flow controller with a level override through a selector |
| [RatioControl](../examples/flow-and-pressure.md#ratiocontrol) | a ratio control, its equal-percentage valve made linear by a characteristic curve |
| [TwoPointTemperature](../examples/heat-and-temperature.md#twopointtemperature) | a two-point controller on a heater, its measurement delayed by a dead time |

In FlowControlWithOverride the controller that does not have the valve runs to its limit and waits there; because it does not wind up, it comes back as soon as its deviation turns.
