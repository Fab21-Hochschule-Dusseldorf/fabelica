# Build a measurement chain

A controller never sees the process value itself. It sees what a sensor makes of it, slowed by a thermowell, carried as a 4–20 mA current, read by an analog input card with its resolution, with some noise on it. The package `Fabelica.Automation.Instrumentation` holds the blocks for this path. They sit between an indicator's **PV** and a controller's **PV**, in the group **Automation** of the Component Library, beside the drives, the controllers and the logic. With them a loop in the simulation behaves like a loop in the plant: late, a little restless, and with a signal that can fail.

## Which block for what

| Block | What it does | Use it for |
|---|---|---|
| **SensorLag** | one lag (**T1**) or two in series (**T1**, **T2**), set by **Order** | a sensor's response time; a thermometer in a thermowell |
| **Transmitter** | the value as a 4–20 mA **Current** and back as the PLC reads it (**Y**), **Fault** per NE 43 | the signal path to the PLC: its range, a wire break, a short circuit |
| **Noise** | adds band-limited noise of **Sigma**, correlation time **Tc**, repeatable by **Seed** | waves on a level, turbulence on a flow or a pressure |
| **Quantizer** | the value in steps of an analog input's **Bits**, read every **SamplePeriod** | the resolution and the cycle of a PLC's analog input |

The [reference](../reference/library.md#automationinstrumentation) lists every parameter and connector, and in the Component Library each block's preview shows what it does. A chain is wired in that order: indicator → SensorLag → Noise → Transmitter → Quantizer → controller, leaving out what you do not need.

## Sensor dynamics

A **SensorLag** of Order **First** is one lag of **T1**: after a step it is 63 % of the way after T1, 95 % after 3·T1. Order **Second** puts a second lag of **T2** behind it. That is a thermometer in a thermowell: the well's wall has to warm first (T1, often 20 to 60 s in a liquid), then the sensor inside it (T2, a few seconds). Two lags start slowly: the response bends upwards before it rises, and for T1 = T2 = T it is half way after 1.68·T and 90 % of the way after 3.89·T. On a ramp, the reading trails by T1 + T2.

The block starts at its input, so a run begins at rest, without a jump.

A loop tuned as if the sensor were fast overshoots when it is not. In the example [TemperatureTransmitter](../examples/measurement-chains.md#temperaturetransmitter), with its set point 2 K above the tank's temperature, the same PI controller overshoots by 0.86 K through the thermowell and by 0.32 K through a sensor of 1 s.

## 4–20 mA and NE 43

The **Transmitter** sends 4 mA at **RangeLow** and 20 mA at **RangeHigh** (both in the measured unit) and returns **Y**, the value the PLC computes from the current, within the range. Following NAMUR NE 43:

| Current | Means |
|---|---|
| 3.8 to 20.5 mA | the measuring signal; beyond the range it stops at 3.8 and 20.5 mA, so the PLC can tell "a little under or over the range" from a failure |
| below 3.6 mA | a failure: here a wire break (**WireBreak**, 0 mA) |
| above 21 mA | a failure: here a short circuit (**ShortCircuit**, 22 mA) |

**Fault** is 1 while the current is below 3.6 mA or above 21 mA. While it is, **Y** is whatever **FaultValue** says: **Hold** its last good value (as it came; with a fault from the start none was read, and Y is RangeLow), **Low** RangeLow, **High** RangeHigh. When the current is sound again, Y follows the value again.

In a diagram, connect WireBreak and ShortCircuit to Boolean inputs of the diagram, so that the PLC under test, or you by hand in Real time, can break the wire and see what the PLC program does.

## What a controller should do on a fault

A controller that keeps working on a failed signal does harm. With FaultValue **Low** and the controller left in automatic, a temperature controller sees 0 °C and heats with all it has; in TemperatureTransmitter that warms the tank by 1.8 K in a break of a minute, and afterwards the loop swings below its set point while the integral part winds down.

- **Hold the output.** Connect the transmitter's **Fault** to the PIDController's **Hold**. While Hold is 1 the output stays what it was as the fault came (with a fault from the start, YStart) and the integral part stands; when the fault is gone the controller goes on from the held value with the PV it then reads, without a bump, whatever the transmitter's Y did meanwhile. This is what TemperatureTransmitter does: during a wire break the heater keeps its power, the tank its temperature. Where the value reaches the controller later than Fault (an analog input read in a cycle, a filter), let the hold last a little past the fault, an **OffDelay** on Fault (TemperatureTransmitter: 2 s), so that the controller goes on with the sound value. **Manual** beats Hold.
- **Go to a safe value.** Where holding is not safe, connect Fault to **Manual** instead and give **YManual** a fixed value: 0 % closes a heating valve.
- **Trip in the safe direction.** For an interlock on a measured value, choose FaultValue so that a failed signal trips: **High** for a high temperature trip, **Low** for a low level trip. A broken wire then stops the plant, as a fail-safe trip must (see [Build interlocks and sequences](interlocks-and-sequences.md)). Or trip on **Fault** itself.
- **Report it.** Bring Fault out to the PLC as a Boolean output, as an alarm.

## Noise

**Noise** adds random noise of standard deviation **Sigma** (in the unit of its input) to its input. The noise is white noise, a new random number every **Ts**, through a lag of **Tc**, the correlation time: its band reaches up to about 1/(2π·Tc) Hz. Its mean is 0. It starts at 0 and has its full Sigma after a few Tc.

The noise is the same in every run for the same **Seed**, so a run can be repeated and two runs compared; another Seed gives another noise. Give each Noise in a model its own Seed, or two of them are the same noise. Each random number is an event; Ts is Tc unless set, so a Tc of 1 s makes one event a second. Any Ts gives Sigma. With a Ts of Tc/5 or less the noise is close to a first-order noise: values Tc apart are still correlated by 37 %. With Ts = Tc it holds somewhat more of its slow part (values Tc apart correlated by about 50 %), for five times fewer events. (The Standard Library's `Modelica.Blocks.Noise` blocks do not run in fabelica; Noise uses the Standard Library's random number generator itself.)

A **filter**, a lag of Tf in the PLC (a SensorLag of Order First, or a LeadLag with TLead 0), leaves √(Tc/(Tc + Tf)) of a first-order noise: a lag of 10 s on noise of 1 s leaves 30 % (drawn every Tc, about a third). It also delays the signal by Tf, so keep Tf well below the loop's own time. In the example [LevelControlNoisy](../examples/measurement-chains.md#levelcontrolnoisy) a level carries 10 mm of noise; without a filter the controller (200 % a m) keeps the outlet valve moving by some 2 % (a standard deviation), through a filter of 10 s by 0.75 %. A derivative part makes noise worse: keep **Tv** 0, or its **FilterRatio** small, on a noisy signal.

## Resolution

A **Quantizer** reads its input every **SamplePeriod** (the PLC's cycle) and gives it in steps of (RangeHigh − RangeLow)/(2^Bits − 1), the nearest one, within the range. 12 bits over 0 to 150 °C are steps of 0.037 K. A loop on a quantized value cannot settle between two steps; with an integral part it moves back and forth by one step, slowly. Because the input is read in a cycle and not at every crossing of a step, a loop around it cannot switch back and forth without end.

**Times on the grid of a cycle.** Noise draws at the times k·Ts and Quantizer reads at k·SamplePeriod. A condition on time that turns exactly at such an instant (`time > 600` beside a Quantizer reading every second) is taken only at the next event after it, a cycle late. Give such times off the grid: `time > 600.3`.

## A temperature loop through a thermowell

A tank flowed through by 0.1 kg/s of water at 20 °C, heated to 50 °C. Its temperature reaches the controller through a thermowell and a transmitter; from 600.3 to 660.3 s the wire is broken, and the controller holds its output:

```modelica
model ThermowellLoop "A tank's temperature through a thermowell and a 4-20 mA transmitter; on a wire break the heater holds its power"
  inner Modelica.Fluid.System system;
  Fabelica.Process.Net.PressureBoundary feed(Pressure = 3, Temperature = 20) "Feed at 3 bar, 20 degC";
  Fabelica.Process.Valves.Valve v1(Kvs = 1, Position = 25.5) "Feed valve: 0.1 kg/s";
  Fabelica.Process.Vessels.StorageTank tank(Volume = 0.2, ShellLength = 2, NumberOfPorts = 2, PortHeights = {1.5, 0}, LevelStart = 66.7, TemperatureStart = 50) "0.1 m2, flowed through";
  Fabelica.Process.Fittings.Nozzle outlet(Kvs = 1) "Outlet";
  Fabelica.Process.Net.PressureBoundary sink(Pressure = 1) "Outlet at 1 bar";
  Fabelica.Process.Measurements.TemperatureIndicator ti "The tank's temperature";
  Fabelica.Automation.Instrumentation.SensorLag well(Order = Fabelica.Automation.Instrumentation.LagOrder.Second, T1 = 30, T2 = 5) "Thermowell 30 s, sensor 5 s";
  Fabelica.Automation.Instrumentation.Transmitter tt(RangeLow = 0, RangeHigh = 150, WireBreak = time > 600.3 and time < 660.3, ShortCircuit = false) "0 to 150 degC on 4-20 mA";
  Fabelica.Automation.Control.PIDController tic(Kp = 30, Tn = 150, YStart = 41.82, SP = 50, FF = 0, Manual = false, YManual = 0) "PI: on a fault its output held";
equation
  connect(feed.A, v1.A);
  connect(v1.B, tank.N[1]);
  connect(tank.N[2], outlet.A);
  connect(outlet.B, sink.A);
  connect(tank.M[1], ti.Measure);
  connect(ti.PV, well.U);
  connect(well.Y, tt.U);
  connect(tt.Y, tic.PV);
  connect(tt.Fault, tic.Hold);
  tank.Q = 0.3*tic.Y "The heater: 30 kW at 100 %";
  annotation(experiment(StopTime = 1800, Interval = 0.5));
end ThermowellLoop;
```

From 600.3 to 660.3 s `tt.Current` is 0, `tt.Fault` 1, and `tic.Y` stays at 41.82 %: the tank stays at 50 °C. Remove `connect(tt.Fault, tic.Hold)` and set `FaultValue = Fabelica.Automation.Instrumentation.ValueOnFault.Low` to see what happens without the hold.

## The examples

| Example | Shows |
|---|---|
| [TemperatureTransmitter](../examples/measurement-chains.md#temperaturetransmitter) | a temperature loop through a thermowell (SensorLag of the second order), a transmitter with wire break and short circuit inputs and a 12-bit analog input; on a fault the controller holds its output |
| [LevelControlNoisy](../examples/measurement-chains.md#levelcontrolnoisy) | a level loop on a noisy level: the transmitter passes the noise on, the PLC filters it before the controller |

In TemperatureTransmitter set TT730_BREAK in Real time: TT730_MA drops to 0, TT730_FAULT comes on, and TIC730_Y stays where it was. In LevelControlNoisy compare LT735_PV, what the transmitter reads, with LIC735_PV, what the controller gets.
