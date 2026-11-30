# Build interlocks and sequences

The package `Fabelica.Automation.Logic` holds the blocks interlocks and sequences are built of: Boolean signals in and out. They sit beside the drives and the controllers in the group **Automation** of the Component Library. Built of them, a trip or a batch sequence runs in the simulation itself, without a PLC: to try a scheme, or to stand in for a part of the plant's own automation that the PLC under test does not have.

## Which block for what

| Block | What it does | Use it for |
|---|---|---|
| **LimitSwitch** | **Above** above UpperLimit, **Below** below LowerLimit, each back only once U is **Hysteresis** inside its limit | an alarm or a trip on any signal: a high temperature, a low level |
| **Latch** | **Set** sets **Q**, **Reset** resets it; both at once: **ResetPriority** says who wins | a trip that holds until acknowledged; a start/stop memory |
| **OnDelay** | **Y** follows U's rise once U has stayed 1 for **T** | riding through a short dip or spike; a hold time |
| **OffDelay** | **Y** follows U's fall once U has stayed 0 for **T** | a stirrer or a fan running on |
| **Voter2oo3** | **Y** while two of three channels are 1, **Discrepancy** while they disagree | a trip from three sensors that neither one failed sensor sets off nor one failed sensor stops |
| **EdgeDetector** | a pulse of **Width** at **Rising** and at **Falling** | a pulse drive's start and stop from a level |
| **StepChain** | a sequence of N steps: **Start**, **Transition[i]**, **Reset** in; **Step**, **Active[i]**, **Done** out | a batch: fill, heat, hold, drain |

The [reference](../reference/library.md#automationlogic) lists every parameter and connector, and in the Component Library each block's preview shows what it does.

## The conventions

- **A trip is fail-safe.** In a plant, the signal that lets a drive run is 1 while all is well: a contact closed, a line live. A broken wire or a lost supply reads as 0 and stops the drive. Build a trip the same way: a **permissive** that is 1 while the drive may run, combined with the run command by an AND (`Modelica.Blocks.Logical.And`), never a trip signal that has to be 1 to stop it.
- **A trip holds until acknowledged.** The permissive is a **Latch**: the trip on **Reset**, the acknowledgement on **Set**. With **ResetPriority** (the default) the trip wins while it lasts, so an acknowledgement while the level is still low does nothing; once the cause is gone, the acknowledgement brings the permissive back. Start it with **InitialState** 1, so that the plant may run from the start.
- **Switches have hysteresis.** A LimitSwitch's output switches back only once U is Hysteresis inside its limit: a low level switch at 0.3 m with a hysteresis of 0.1 m is on below 0.3 m and off again above 0.4 m. A switch without one can chatter where a signal hovers at its limit, which in the simulation means many events and a run that crawls or stops; so Hysteresis must be above 0 (a LimitSwitch with 0 stops the run, saying so). **UseUpperLimit** and **UseLowerLimit** decide the switch's equations: a side switched off has none, and makes no events; set them before a run. (An indicator's own switches, Above and Below, have none: use them where switching ends what drives the signal across, as a full tank's closing its fill valve.)
- **Delays.** An **OnDelay** passes U's rise once U has stayed 1 for T, its fall at once: a dip shorter than T passes nothing. An **OffDelay** passes the rise at once and the fall T late. **Remaining** says how long until Y follows.
- **Pulses.** A pulse drive (ValveDrivePulse, PumpDrivePulse) acts on the rising edges of its commands. An **EdgeDetector** makes them from a level: a pulse of Width (1 s) as U rises and one as it falls. A U that is 1 at the start is a rise there, as in a PLC's first cycle, whether it is an expression or an input of the diagram started at 1; a U of 0 at the start is no fall.
- **The step chain.** Start's rising edge enters step 1 from idle (Step 0) or from done; a Start of 1 at the start starts it there. Step i + 1 is entered when step i is active and **Transition[i]** holds; from the last step, with its transition, the chain is **Done** and Step is 0 again. **Reset** goes back to idle and holds it there; a start while it holds is not taken. **Active[i]** is 1 while step i is active, **Step** is the active step's number (an Integer: to a Real input through `Modelica.Blocks.Math.IntegerToReal`, which the checks before a run ask for). A transition may read its own step: a step's time is an OnDelay on its Active and its condition, back to its Transition.
- **A step passed at once.** A step whose transition already holds when it is entered is passed in the same instant. Its Active is 1 only within that instant's event iteration, so no recorded value and no plot shows it; but a block that reacts to edges does see it: an EdgeDetector on it gives a Rising and a Falling pulse at once, a Latch on it is set. Take pulses and latches only from a step that cannot be passed at once, that is, whose transition cannot already hold as it is entered (BatchSequence's hold is timed only from its own step on, so it never can).

## A trip with acknowledgement

A pump draws a tank down; below 0.3 m, held for 5 s, it trips, and runs again only once the trip is acknowledged and the level is back above 0.4 m. As Modelica text:

```modelica
model DryRun "A pump's dry-run trip: off 5 s after the level falls below 0.3 m, on again only once acknowledged"
  inner Modelica.Fluid.System system;
  Fabelica.Process.Net.PressureBoundary feed(Pressure = 2) "Feed at 2 bar";
  Fabelica.Process.Valves.Valve v1(Kvs = 5, Position = 100) "Feed valve";
  Fabelica.Process.Vessels.StorageTank tank(Volume = 2, ShellLength = 2, NumberOfPorts = 2, PortHeights = {1.5, 0}, LevelStart = 50, Q = 0) "2 m high, 1 m2";
  Fabelica.Process.Pumps.Pump p1(ShutoffPressure = 3, NominalPressure = 2, NominalMassFlow = 3) "The pump";
  Fabelica.Automation.Drives.PumpDrive m1(Dir = false, Speed = true, LowSpeed = 50, TUp = 1, TDown = 1) "Its motor";
  Fabelica.Process.Net.PressureBoundary header(Pressure = 3) "Header at 3 bar";
  Fabelica.Process.Measurements.LevelIndicator lt "The level in m";
  Fabelica.Automation.Logic.LimitSwitch lsl(UseUpperLimit = false, LowerLimit = 0.3, Hysteresis = 0.1) "Low level: below 0.3 m, until above 0.4 m";
  Fabelica.Automation.Logic.OnDelay low(T = 5) "Low for 5 s: a short dip does not trip";
  Fabelica.Automation.Logic.Latch ok(InitialState = true, Set = ack) "Permissive: the trip resets it, an acknowledgement sets it; the trip wins";
  Boolean run = true "The run command";
  Boolean ack = false "The acknowledgement";
equation
  connect(feed.A, v1.A);
  connect(v1.B, tank.N[1]);
  connect(tank.N[2], p1.A);
  connect(p1.B, header.A);
  connect(tank.M[1], lt.Measure);
  connect(lt.PV, lsl.U);
  connect(lsl.Below, low.U);
  connect(low.Y, ok.Reset);
  m1.Run = run and ok.Q;
  connect(m1.Y, p1.Speed);
  annotation(experiment(StopTime = 900, Interval = 0.5));
end DryRun;
```

The level falls from 1 m and passes 0.3 m after some 410 s; 5 s later the permissive `ok.Q` goes to 0 and the pump stops. The feed alone fills the tank again, past 0.4 m, but the pump stays off: `ack` is never 1. In a diagram, `run` and `ack` are inputs of the diagram (BooleanInput), set by the PLC or by hand in Real time; there the AND is a `Modelica.Blocks.Logical.And`.

## The examples

Each block is at work in one of the examples:

| Example | Shows |
|---|---|
| [PumpDryRunProtection](../examples/sequences-and-interlocks.md#pumpdryrunprotection) | a pump's dry-run protection: a low level switch with hysteresis, an on delay against short dips, a permissive latch that holds the trip until acknowledged |
| [HeaterTrip2oo3](../examples/sequences-and-interlocks.md#heatertrip2oo3) | a heater's two-out-of-three temperature trip: three switches a degree apart, the second trips, one alone only reports a discrepancy; the trip held, after the tank has cooled, until acknowledged on a rising edge |
| [BatchSequence](../examples/sequences-and-interlocks.md#batchsequence) | a batch by a step chain: fill, heat, hold, drain; the hold timed in its step at temperature, the heater keeping it there through a switch's hysteresis; the fill valve's and the drain pump's pulse drives started by edge detectors, the stirrer running on after the drain by an off delay |

In PumpDryRunProtection set P710_ACK while the level is still low: nothing happens. Set it once the level is above 0.4 m: the pump runs again.
