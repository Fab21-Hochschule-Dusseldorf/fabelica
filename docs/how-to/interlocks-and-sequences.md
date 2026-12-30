# Build interlocks and sequences

The package `Fabelica.Automation.Logic` holds the blocks interlocks and sequences are built of: Boolean signals in and out. They sit beside the drives and the controllers in the group **Automation** of the Component Library. Built of them, a trip or a batch sequence runs in the simulation itself, without a PLC: to try a scheme, or to stand in for a part of the plant's own automation that the PLC under test does not have.

## Which block for what

| Block | What it does | Use it for |
|---|---|---|
| **LimitSwitch** | **Above** above UpperLimit, **Below** below LowerLimit, each back only once U is **Hysteresis** inside its limit | an alarm or a trip on any signal: a high temperature, a low level; **Priority** (1 Urgent … 4 Low) lights its lamps in that alarm's colour with its number |
| **Latch** | **Set** sets **Q**, **Reset** resets it; both at once: **ResetPriority** says who wins | a trip that holds until acknowledged; a start/stop memory |
| **And**, **Or** | & and ≥1 of IEC 61131-3: **Y** while every input is (And), while one is (Or); 2 to 4 inputs (**N**), each and Y negated by its **Not** parameter, a circle at it | the conditions of a set or a reset, as a function block diagram writes them |
| **OnDelay** | **Y** follows U's rise once U has stayed 1 for **T** | riding through a short dip or spike; a hold time |
| **OffDelay** | **Y** follows U's fall once U has stayed 0 for **T** | a stirrer or a fan running on |
| **Voter2oo3** | **Y** while two of three channels are 1, **Discrepancy** while they disagree | a trip from three sensors that neither one failed sensor sets off nor one failed sensor stops |
| **EdgeDetector** | a pulse of **Width** at **Rising** and at **Falling** | a pulse drive's start and stop from a level |
| **UpDownCounter** | **Count** up at each rise of **Up**, down at each rise of **Down**, both at once as it was; **Reset** to 0 | vehicles in a tunnel or a car park, parts in a buffer: a PLC's CTUD |
| **StepChain** | a sequence of N steps: **Start**, **Transition[i]**, **Reset** in; **Step**, **Active[i]**, **Done** out | a batch: fill, heat, hold, drain |

The [reference](../reference/library.md#automationlogic) lists every parameter and connector, and in the Component Library each block's preview shows what it does.

A PLC's logic is drawn as a function block diagram draws it: a block's input bound to a variable or an expression (`U1 = HAND_L`, `U3 = pre(armed.Q)`, `U4 = count.Count < 20`) shows it at its pin, so a network needs no wire from each input it reads; a wire goes from one block's output to the next block's input within a network, and a network reads another's result by its name (`Reset = loopsFree.Y`). [TwoHandPress](../examples/sequences-and-interlocks.md#twohandpress), [CarPark](../examples/sequences-and-interlocks.md#carpark) and [BinLoading](../examples/sequences-and-interlocks.md#binloading) are written so.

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

## A sequence with branches

A StepChain runs its steps one after the other. A sequence that chooses between transitions, or runs branches in parallel, is drawn with the package `Fabelica.Automation.Sequence`, step by step and transition by transition, as a StateGraph or an SFC is:

| Block | What it is |
|---|---|
| **InitialStep**, **Step** | a step: entered by its transitions in (**inPort[1..nIn]**), left by its transitions out (**outPort[1..nOut]**); **Active** while it is active |
| **Transition** | a transition, its **Condition** an expression you write in its dialog (`lsh730.Above`, `level.PV > 0.5`), shown at its bar |
| **TransitionWithSignal** | the same, its condition a Boolean signal connected to it |
| **ServiceStep** | a step of a recipe: it calls a procedure of a PEA in the POL's place, its **Done** once the service has completed ([A recipe in the PEA's diagram](mtp.md#a-recipe-in-the-peas-diagram)) |
| **SuperStep** | a superstate: a part of a sequence one level deeper, aborted as a whole by the transition at its **abortPort** (below) |

- **Connections.** A step's `outPort[i]` goes to a transition's `inPort[j]`, a transition's `outPort[j]` to a step's `inPort[i]`. Set nIn and nOut to as many as are connected: a first step that none enters has nIn = 0, an end step that none leaves nOut = 0.
- **Alternative branches.** A step with several transitions out (nOut > 1) is left by one of them, the first that may fire: `outPort[1]` before `outPort[2]`. Where two may fire at once, the first port's does. A step with several transitions in (nIn > 1) joins alternatives again.
- **Parallel branches.** A transition with several steps out (nOut > 1) starts them all; one with several steps in (nIn > 1) is a join: it fires once all of them are active, and leaves them all.
- **When a transition fires.** Once all its steps are active and have been for **WaitTime**, its condition holds and each of its steps lets it (a step lets the first of its transitions that may fire).
- **The cycle.** Each block runs every **Ts** (0.1 s), as a PLC's cyclic task does, and a step is left by at most one transition a cycle. **Active** is the step as the cycle starts: a step is active from the cycle after its transition fires, and so a condition may read any step, its own too, without a loop. A step whose transition holds as it is entered is passed in one cycle.
- **Drawn as an SFC.** Rotate the blocks so that the sequence runs from top to bottom: each block's in port then at its top, its out port at its bottom, its Active or its condition's pin at its side.
- **On a PLC.** [Export the code](export-code.md): the sequence runs on the PLC as it runs in fabelica, its blocks' Ts the export's cycle. Modelica's own StateGraph is not exported, its steps and transitions deciding each other within an instant.
- **The Check** tests the sequence's net: a port left open, a block of another Ts, a sequence without an InitialStep, a step not reset with its sequence (its Reset not its InitialStep's), a step that is never active, a join whose steps are never active together, a step entered while it is still active (a branch lost, parallel branches not joined), a sequence that can come to a stop outside its end steps, or that once in a part of itself never gets back to its initial step nor to an end step. A sequence that goes on in a subsystem (**Create subsystem** on some of its blocks) is checked in each diagram by its ports and conditions; which steps it reaches is not checked across them.
- **Back to the initial position.** A sequence reset from outside, as a PLC puts its SFC back into its initial state: bind every step's **Reset** (in its dialog's group *Reset*) to the same signal, `Reset = resetButton`. While it holds, the InitialStep is entered and held there, every other step is left, and none of their transitions fires; once it falls, the sequence runs on from its initial step, in that cycle already where the InitialStep's transition holds. A superstate with that Reset is aborted, its steps with it (theirs is Reset = Abort). A recipe's ServiceStep left by it while its procedure runs aborts the procedure ([A recipe in the PEA's diagram](mtp.md#a-recipe-in-the-peas-diagram)). A step whose Reset is another signal, or none, would stay active beside the initial step: the Check says so.
- **A superstate.** A part of a sequence one level deeper, which a single transition can abort from whichever of its steps is active. Select its steps and transitions, then **Create superstate…** from the context menu. It needs one way in, one transition into its first step, and at most one way out, one transition out of its end step; with none, only its abort leaves it, and its class extends SuperStep(nOut = 0). No InitialStep may be inside. Its class extends **SuperStep**. Outside it is a step: **inPort**, **outPort**, **Active** while one of its steps is, and **abortPort[1]**. A transition at abortPort[1] goes before every transition inside it, and before the one out of it. When it fires, all the steps inside are left in that cycle: each has **Reset = Abort**, and **Ts = Ts**, which Create superstate sets. A superstate inside another has Reset = Abort too, and is aborted with it; with nAbort = 0 it has no abortPort of its own. Entered again, also by its own abort's transition, the superstate starts at its first step; aborted into itself, it enters that step the cycle after, in which it is Active with none of its steps yet, and its abort's wait starts anew. Left by its way out and entered again in one cycle, it stays active and its abort's wait runs on, as a step's transitions' do: for a timeout of each pass, put a step between its way out and its way back in. The Check names a step inside without its Reset, a superstate that no transition aborts (its abortPort open), and a parallel branch inside that is still active when the superstate is left from its end step.
- **Conditions checked too.** The Check reads each condition as a formula and asks a solver (Z3) whether it can hold: a condition that never holds (`level > 2 and level < 1`); one that holds only where a transition before it at its step holds too, which then always goes first (unless that one waits longer); one that reads which steps are active and never holds where its own steps are. A condition by a signal is followed back through the logic in the diagram (And, Or, Not, comparisons with a threshold, the library's delays, voter and limit switch) to what it cannot look into: the diagram's connectors and the plant's measurements, which may take any value. A step's WaitTime may pass or not.

## The examples

Each block is at work in one of the examples:

| Example | Shows |
|---|---|
| [PumpDryRunProtection](../examples/sequences-and-interlocks.md#pumpdryrunprotection) | a pump's dry-run protection: a low level switch with hysteresis, an on delay against short dips, a permissive latch that holds the trip until acknowledged |
| [HeaterTrip2oo3](../examples/sequences-and-interlocks.md#heatertrip2oo3) | a heater's two-out-of-three temperature trip: three switches a degree apart, the second trips, one alone only reports a discrepancy; the trip held, after the tank has cooled, until acknowledged on a rising edge |
| [BatchSequence](../examples/sequences-and-interlocks.md#batchsequence) | a batch by a step chain: fill, heat, hold, drain; the hold timed in its step at temperature, the heater keeping it there through a switch's hysteresis; the fill valve's and the drain pump's pulse drives started by edge detectors, the stirrer running on after the drain by an off delay |
| [BatchBranches](../examples/sequences-and-interlocks.md#batchbranches) | a batch by a sequence with branches, drawn as an SFC: the fill's two transitions (full, or a timeout to a fault step), heating and a dwell in parallel and their join, the conditions written at the transitions |
| [BatchAbort](../examples/sequences-and-interlocks.md#batchabort) | the same batch as a superstate (SuperStep), which an emergency stop aborts from any of its steps |

In PumpDryRunProtection set P710_ACK while the level is still low: nothing happens. Set it once the level is above 0.4 m: the pump runs again.
