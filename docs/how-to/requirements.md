# Check what a model is to do

A diagram can say what its plant and controllers are to do: *the level never above 1.9 m*, *the valve open within 5 s of its command*, *the level within 5 cm of its set point 5 min after a change*. Each such requirement is a block. Each run watches the blocks and gives each one a verdict. The command line turns the verdicts into an exit code, for a check in CI or for grading a submission.

![LevelControlRequirements after a run: its three requirement blocks, two orange (violated), one green (holds); Problems lists the two violations with their times](../img/requirements/verdicts.png)

## Put the blocks in the model

The blocks are in **Automation → Requirements**. They may stand anywhere in the model, inside a station's class too. Connect what they watch to their inputs. Write what each requires, in words, as its **description** in its properties: the verdicts quote it.

| Block | Requires |
|---|---|
| **Always** | Condition true while Active, from From on |
| **InRange** | U between Min and Max while Active, from From on |
| **Within** | after each Trigger (as it turns true), Response true within Time |
| **Settles** | from Time after each Trigger until the next, U within Tolerance of Reference |

- **Active** (Always, InRange): watched only while it is true. Left open it is true.
- **From** (Always, InRange): watched from this time on, so a start-up can be left out.
- **Trigger** (Within, Settles): left open it is true from the start, which is one Trigger at the start. Connect a set-point change, a command, a step's start to it.
- A Trigger that comes while Within still waits for a Response counts from the earlier one.

A condition of more than one signal goes through the logic blocks first, or it is an expression in the block's properties in place of a wire: *only a ready pump runs* is an Always with

```
Condition = (not duty.Run[1] or duty.Ok[1]) and (not duty.Run[2] or duty.Ok[2]) and (not duty.Run[3] or duty.Ok[3])
```

So a requirement says what a function block must do in terms of its own inputs and outputs, as a contract does. Over many units Modelica's reductions say it at once, nested too:

```
Condition = Modelica.Math.BooleanVectors.allTrue({not duty.Run[i] or duty.Ok[i] for i in 1:3})
```

An implication reads better as one: Automation.Requirements has three logic functions, pure Modelica, `implies(a, b)` (*b wherever a holds*, `not a or b`), `iff(a, b)` (both or neither) and `xor(a, b)` (exactly one). [TunnelTraffic](../examples/sequences-and-interlocks.md#tunneltraffic)'s *with more than 90 vehicles both fan groups run*:

```
Condition = Fabelica.Automation.Requirements.implies(tunnel.Vehicles > 90, fans.Fan1 and fans.Fan2)
```

A run evaluates them as Modelica does; a proof reads them as the `and`, `or` and `not` they are, and an [Invariant](#help-the-proof-invariants-and-assumptions)'s `implies(g, b)`, its premise a Boolean, is the guess `g => b` as `not g or b` is. For many signals at once, `allTrue` and `anyTrue` are Modelica.Math.BooleanVectors'.

## Run and read the verdicts

Each requirement gets one of three verdicts:

- **holds**: it was checked and never violated.
- **violated**, at a time: the first time it did not hold. For Within that is the deadline the Response missed: a Response that comes after it is late, also where the first sample after the deadline already sees it.
- **not tested**: what it asks never came about: never Active from From on, no Trigger answered, no Trigger its Time before the end.

A **holds** can be *trivial*. An Always' Condition written with `or`, `implies` or `not (a and b)` has alternatives: `not press.Down or HAND_L and HAND_R` holds where the ram is not driven, or where both hands are on. If one alternative is never the one that holds it, the run never asked what it is about. Held at every sample by `not press.Down`, the ram never driven, it never asked whether both hands were on. The Log says so: `requirement bothHands: holds (trivially: press.Down never true, so HAND_L and HAND_R never mattered)`. The Requirements tab marks it ◐. A test file's `"hold"` counts it as holding.

A Boolean's change between two samples is judged at its own time, a pulse too. Where an Always' Condition falls twice within one Interval, the later fall's time is told; the verdict is the same. A Within's block judges each deadline itself, at its very time, however many Triggers and Responses come within one Interval.

While the run goes on, each block's colour shows its verdict so far: grey not tested, green holds, orange violated. Its icon also shows the verdict as a word.

The **Log** says a violation as it comes:

```
requirement violated: settled at 900 s: The level within 5 cm of its set point 5 min after a set-point change (U = 1.563019, Reference = 1.5: more than Tolerance = 0.05 apart 300 s after the Trigger at 600 s)
```

At the end the Log gives each requirement's verdict and a count (`requirements: 1 hold, 2 violated, 0 not tested`). **Problems** lists each violated requirement as it comes, and its block gets a red mark: click the problem to select the block.

## Verify on the command line

```sh
fabelica --mo-run LevelControlRequirements.mo --verify
```

The JSON has `requirements`, each with its `inst`, `text` (the description), `verdict` and, where violated, `at` and `detail`. With `--verify` the exit code is 1 where a requirement is violated, or where the model has none. A requirement not tested does not fail it.

`--param` and `--set` vary the run: a parameter study, or a submission run against its plant, each with its verdicts. With `--replications`, each run lists its own under `runs`. See [Command line](../reference/command-line.md).

## Check them in a test file

A [test file](../reference/command-line.md#a-test-file) says which runs to make: each case its inputs and parameters. Its key `requirements` says what the verdicts should be, so the test file holds the scenarios and the model what must hold in them, and no case needs values worked out beforehand:

```json
{
  "tests": [
    { "name": "Set point step, as tuned", "points": 2, "model": "LevelControlRequirements.mo",
      "param": { "lic101.k": 150, "lic101.Ti": 400 },
      "requirements": "hold" },
    { "name": "Too fast: caught", "model": "LevelControlRequirements.mo",
      "requirements": { "reserve": "violated" } }
  ]
}
```

- `"hold"`: each requirement holds.
- `"not violated"`: none is violated; one not tested passes.
- An object: each named requirement's verdict, `holds`, `violated` or `not tested`.

Each verdict is one check in the case, in the **Tests** tab too, and `fabelica --mo-test tests.json` runs the same file.

## Prove them for every input in a range

A run checks one scenario. `--mo-prove` checks all of them at once: every state the run can reach with its inputs anywhere in the ranges given, at every step of the run. It proves all four kinds of requirement. For a Within or a Settles it follows, for each set of states on its own, when its Trigger last rose and whether its Response came or its Time is up.

```sh
fabelica --mo-prove HeaterTrip2oo3.mo --free H715_ON --free H715_ACK --until 120
```

- `--range NAME=LO..HI`: a Real input anywhere between LO and HI, a new value at every step (a disturbance).
- `--const NAME=LO..HI`: a Real input fixed through the run, anywhere between LO and HI (a valve left at an unknown opening).
- `--rate NAME=RATE`: a `--range` input that changes by at most RATE a second (an outside temperature's few K an hour, 0.0005 for 1.8 K an hour), anywhere in its range at the start. The proof by induction keeps to it, its steps and the runs it looks for violations in. The proof over the run takes the input as free at every step, a larger set, so a proof there holds with the rate too.
- `--free NAME`: a Boolean input true or false at every step (an operator's switch).
- `--param NAME=VALUE`: a parameter's value, as for `--mo-run` (a limit switch failed: its limit out of reach).
- `--until T`: the end of the time proven, the experiment's StopTime by default (taken to the step at or after it).

Every other input keeps its value from the start. The JSON lists each requirement with its `verdict`, and for one not proven its `at` and `detail`: the time and how far the reachable values went.

- `proven`: no state the run can reach leaves it.
- `violated`: at that step every state the run can reach violates it, the run's own among them; or, with inputs free, a run with them changing as its [counterexample](#when-one-does-not-hold-a-counterexample) says violates it.
- `not proven`: the reachable values reach outside it. That may be a violation, or an enclosure too wide to tell; with inputs free the detail says whether any of the runs fabelica tried violated it.

It also lists the range of each state at the end, the steps and pieces and the seconds it took. The exit code is 1 where a requirement is violated, not proven or not supported (one that reads a value or a parameter the translated model does not have).

HeaterTrip2oo3 with its operator's switches free for two minutes: all four of its requirements proven in seconds. With two of its temperature switches failed high (`--param tsh715b.UpperLimit=200 --param tsh715c.UpperLimit=200`), its trip never comes, and notScalding is violated at the step its run finds too.

What is proven is the plant as it flows between the samples, its control acting at them, as a PLC with the Interval as its cycle: the model rumoca translates, its algebraic loops solved as the simulator solves them, its discrete values from each step's values and held through the step. Each step is enclosed in four substeps or more. For each substep fabelica finds a set X̃ that every solution stays in over it: the states at its start, moved by the substep times the derivatives' range over X̃, grown until that range holds. The states at its end are those at its start plus the substep times the derivatives' mean along the flow. That mean is their enclosure over X̃, taken at the solutions' mean displacement, which lies in half the substep times their range. The sets of states are enclosed with affine and interval arithmetic, rounding included. An InRange proven so gets `between_samples`: true where its U stays inside its bounds over every substep's X̃, between the samples too.

Where the flow does not carry the proof, fabelica proves again over the run as it samples it. That happens where no X̃ is found in 16 substeps, where the pieces multiply past what the proof keeps, or where a requirement is left not proven. Each Interval is then one explicit Euler step. A step stops where it crosses a switch of the derivatives, a drive's ramp at its end or a level at a port's height, and goes on from there in the new mode, as the simulator does at an event; a second switch within the same step waits for the next one. The JSON's `flow` says which it was: `{"enclosed": true}`, or `{"enclosed": false, "at": …, "why": …}` with the verdicts of Euler's step. HeaterTrip2oo3, LevelControlRequirements, TunnelTraffic and TwoHandPress are proven over their flow. PumpDryRunProtection and BinLoading are proven over Euler's step. The pump's suction loop cannot be enclosed over a set of pump speeds, though it is solved at each point. The bin's mass reaches its full switch exactly at a sample, in a set 0.03 kg wide that the proof cannot cut along the switch. *Not proven* does not mean violated: the enclosure is larger than the set of states it holds, more so the wider the ranges and the longer the time. A run with the inputs at the values the detail names shows whether the violation is real. The proof can also stop: where a step's loop cannot be enclosed, the JSON says `stopped` with the time and the loop. That happens where a flow in a loop comes to a standstill: a pump below the speed that lifts against its delivery head, a valve closed in front of a vessel's port.

A PLC's code may be written as a PLC programmer writes it, in a `when sample(start, period)` of equations or of an algorithm. The proof steps from sample to sample, so a clock's instants must be samples: its period and its start a whole number of the proof's steps after the run's start. Where its period is shorter than the Interval, `sample(0, 0.1)` in a run of 0.5 s steps, the proof steps by the longest step that divides both (the JSON's `step`), its requirements judged at each, more often than the run judges them; where the plant's flow is not exact (by induction) or not enclosed (over the run), so that the proof would take Euler's step, the proof is refused: Euler's step of that length is another system than a run's Euler step at its Interval, and the message says to set the Interval to the cycle; a clock it cannot step to is refused with its period and start. Its tick at the run's start is already in the start values. A subscript the run decides, a step chain's `t[k]`, is read as the element it is; one outside the array's range reads its last element, where the simulator stops with an error (the step chain guards its index). `pre()` of a continuous variable, its value just before an instant, is taken as any value: a step from sample to sample cannot say it. A proof that needs it is not proven (a Transmitter's last good value before a fault, where the fault may come: still within its range); a linear loop's or a Lyapunov function's certificate whose dynamics read it is refused. The runs the invariants are guessed from take its value at the sample before. Some of Modelica.Fluid's functions are not taken yet, among them a pipe's detailed wall friction (a statement that assigns several outputs at once); the proof names the function.

## Prove them for all time, by induction

`--mo-prove` follows the run step by step to its end, and with inputs free the sets it follows grow with every step. `--induct` proves a requirement for every instant of every run, for all time, without following the run: it holds at the start, and one step from any state where it and the invariants found beside it hold leads to a state where they hold again.

```sh
fabelica --mo-prove BinLoading.mo --induct --free ES300 --free SF301_START --free SF301_STOP --free BC302_START --free BC302_STOP
```

The invariants are guessed and then proven. fabelica runs the model many times from its start with the inputs changing at random and gathers what its states and its discrete values keep to: bounds, differences, one at most a multiple of another, sums of the states that a step leaves unchanged (the material on its way and in a bin), sums along the directions a pair of states decays in (a ram's position and speed), timers' starts against the time and against each other, bounds under a discrete state (a latch set), and implications between discrete states, of one or of two (*a car before the arm and the arm going up: the latch for it set*, in [CarPark](../examples/sequences-and-interlocks.md#carpark)). A count, an Integer, is a whole number to z3 too: [TunnelTraffic](../examples/sequences-and-interlocks.md#tunneltraffic)'s invariants say that its PLC's count is the number of vehicles in the bore, between 0 and 91. [z3](https://github.com/Z3Prover/z3) then drops every guess that one step does not keep, until what is left keeps itself. The requirements among them that are left are proven. The step is the one `--mo-prove` takes, its products of two quantities enclosed by their ranges (those the invariants and the InRange requirements kept give), so that z3 decides each question quickly.

- `proven`: for all time, from the start, for every value the free inputs take at every step.
- `violated`: one of the runs violates it, and the simulator's run with the same inputs too: its [counterexample](#when-one-does-not-hold-a-counterexample).
- `not proven`: one step does not keep it with the invariants found, and no run confirmed a violation. The detail says [why](#when-one-is-not-proven-why).

The JSON lists the invariants kept (`invariants`), how many were guessed (`candidates`), the instants of the runs they were guessed from (`samples`), the runs and their length in seconds (`runs`, `run_time`). Each requirement proven gets `needs`: the invariants its step needs, other requirements among them, z3's unsat core over all it was given, a certificate's bounds below among them (`the linear loop's bounds: comfort.U within 18.0768 … 24.5531`; empty: a step keeps it on its own). For BinLoading with all five buttons free the five Always and InRange requirements are proven in seconds; among the invariants are *the feeder at most 1.014 times the belt's speed*, *the chute at most 2.1 kg*, *a stretch of the belt at most 10.5 kg* and *0.01·SF301's speed + chute + belt + bin at most 386.83 kg*, the material the feeder still delivers once it is stopped counted in.

A Within is proven by its window: z3 looks for steps from any state the invariants allow where its Trigger rises, as many as its Time takes, without its Response, every state on the way one the invariants allow (they are proven: every state a run reaches is one), and from the start for the first steps. None: proven for all time. Where it finds some from a state no steps lead to, it looks again with the 10 steps before that state too. [TwoHandPress](../examples/sequences-and-interlocks.md#twohandpress)'s stopsInTime, the ram standing within 0.25 s of a hand leaving, is proven so, its 25 steps in a fraction of a second, from invariants on the ram's position and speed. A long window with many free inputs is more than z3 decides in its 120 s: BinLoading's emptyAfterStop, 140 steps with five buttons free at each. A window of more than 1000 steps is not unrolled at all: not proven, and the detail says so ([BatchSequence](../examples/sequences-and-interlocks.md#batchsequence)'s batchThrough, 1100 s at 0.5 s, is 2200 steps). A Settles is proven by a [linear loop's certificate](#a-linear-loop-stable-and-bounded-for-all-time); without one it is left to `--mo-prove`, which follows its time window. A step whose states' derivatives switch within it stops there, as `--mo-prove`'s does: a drive's ramp at its target, a vessel's level at a port's height, a port above the level letting fluid in or shut. A switch linear in the states, the time and what the step holds (a drive's target, from its run and its direction) is located exactly. One read from the plant's loops (a Modelica.Fluid port's mode) is read from the instants solved at the legs' ends. The step's products, each a duration times a derivative, are enclosed over their ranges, split at 0, so that z3's step stays linear; they are exact where a derivative is at a bound of its range, as a drive's rate is. A step has four legs where a model has few switches and three where it has more; a switch crossed in the last leg too, its end is swept over what the derivatives allow. A fluid plant's step is still more than z3 decides in its time from the start: [BatchSequence](../examples/sequences-and-interlocks.md#batchsequence)'s guessed invariants fall for four rounds within seconds, then a round is undecided after 60 s and each one alone takes some 5 s, thousands of them. A plant that comes to rest is proven after its run instead, [below](#a-plant-that-comes-to-rest-the-run-then-all-time).

### The plant between the samples

The step `--induct` proves over is the flow between two samples wherever it can be. Where the plant is linear in its states, its matrix a function of the discrete values a step holds (a valve open, fans on, a drive's contactor), the state after a step is exactly x + Γ·f(x), Γ the integral of e^{As} over the step for that mode's A (one explicit Euler step is its first term, h·f(x)). Then *proven* holds for the plant as it flows, at every sample, the control acting at the samples, as a PLC with the Interval as its cycle; up to the rounding of Γ's coefficients. The JSON's `flow` says which step it was: `{"exact": true, "modes": n}`, or `{"exact": false, "why": …}` and Euler's step: a product of two states (a belt's speed times what it carries), a function of one, the time read. The runs the invariants are guessed from step as the proof does.

An InRange proven where the flow is exact gets `between_samples`: true where it holds between two samples too. Its U, the states' linear sum and values a step holds, keeps a margin inside its bounds at the samples, the most the flow can stray from the line between two of them, and that margin is kept by a step with the invariants. [TwoHandPress](../examples/sequences-and-interlocks.md#twohandpress)'s ram and [TunnelTraffic](../examples/sequences-and-interlocks.md#tunneltraffic)'s air are exact (2 and 8 modes); the tunnel's CO stays below 70 ppm between the samples too. [BinLoading](../examples/sequences-and-interlocks.md#binloading)'s belt is not linear: its proof holds for Euler's step at its Interval. `--mo-prove` without `--induct` encloses the flow of a plant that is not linear too ([above](#prove-them-for-every-input-in-a-range)), over the run's time.

Where a comparison switches the derivatives within a step, a drive running to its end stop, a door's ramp at its end, a limited integrator at its limit, the step is Euler's, stopped at the switch as the forward proof stops it: the comparison's two sides, linear between the step's ends, meet at a share θ of the step; there the step goes on, for the rest of it, with the comparison on its new side, and so on, leg by leg. Two comparisons of one surface, `door <= 0` and `door > 0`, cross together; one whose two sides a leg does not move apart keeps its side, a drive resting at its stop. z3 takes each leg's θ and the states at its stop exactly, the plant at the stop an instant of its own (the step's inputs and discrete values held). The comparison must be linear in the states, the time and values a step holds (a position against its stop, not a product of two states); the proof refuses one that is not and says which. Four legs: a step that crosses a switch in the fourth too, a switch crossed back and forth (a sliding mode), may end anywhere, and what needs it is not proven. The JSON's `flow` then says `"exact": false`, Euler's step stopped at the switch; there is no linear loop's or Lyapunov function's certificate of such a step yet. Each leg is a copy of the model for z3, so such a proof takes longer, the longer a Within's window.

### A linear loop: stable and bounded for all time

Where the plant and its controller are linear in the region their switches keep from the start (a controller's output between its limits), `--induct` proves the loop stable and bounds it for all time. Its exact step between two samples, x' = Φx + Γ(f₀ + Bω), is stable when a power of Φ contracts, ‖Φᴷ‖∞ ≤ q < 1: the largest of a state's next K steps then falls at least by q every K steps, a Lyapunov function of the loop. Every state, and every requirement's value linear in them, stays within bounds for all time: the start's transient towards the rest the `--const` inputs set, over every corner of their ranges, and the response to the `--range` inputs, which may change at every step, as the sum of the magnitudes of the loop's step response; its tail beyond K steps is bounded by q. Where every switch keeps its branch within those bounds, between the samples too (by the flow's stray from the line between two of them), the loop never leaves the region: the bounds hold at every sample of every run. They are then facts of every step the induction takes, and the region's flow is its exact flow. An input with a rate (`--rate`) moves the rest it sets slowly: the loop lags behind it, by its step response's magnitudes summed times the rate's change in a step, and the rest and the start's transient lie within the rate's reach of each other. A discrete value the loop's dynamics read must keep its value (a controller's manual switch left open); one that changes is a mode, and there is no such certificate yet.

A Settles whose Trigger stays true from the start (left open: true from the start) is proven so too: U − Reference, bounded over every step from its Time on, within its Tolerance. The transient of the start has decayed by then as far as the bounds say, and what keeps changing (an input free at every step, one with a rate) leaves its band around the rest. With an integral part the rest is the set point itself. A Settles whose Trigger changes is proven for every instant a Trigger can come at: the state then lies within the bounds, its gap to the rest the inputs set then within those bounds, and from its Time on that gap has shrunk as the step's powers say. The inputs after a Trigger are those declared, whatever set the Trigger off: a set point that may keep moving keeps moving in the proof too. That is looser than the Settles from the start.

The JSON's `linear` gives the `horizon` (K steps, in seconds), the `contraction` q, each value's `bounds` and each switch of the `region` with the values it lies between; or `why` there is none: a value not linear where the loop starts, a discrete value its dynamics read that changes, a loop that is not stable, or a switch that changes its branch within the bounds, a limit reached.

[RoomTemperatureControl](../examples/heat-losses-and-buildings.md#roomtemperaturecontrol) is proven so: its room between 18.08 and 24.55 °C for any set point from 20 to 22 °C and any outside temperature from −10 to −3 °C, the internal gains changing at every step, the heater between 15 and 81 %, and from 6 h on within −0.80 and +0.93 K of its set point (within −0.12 and +0.24 K with the gains constant). A `--range` input claims the worst any sequence of its values can do: an outside temperature new at every step anywhere from −10 to −3 °C, jumping in time with the loop's own swing, drives the heater to 0 %. The bounds reach −11 %, a limit reached, and there is no certificate. An outside temperature that is unknown but holds is a `--const` input; one that changes slowly has a rate. For −10 to −5 °C: free at every step, the heater would reach −4 %; at most 0.72 K an hour (`--rate TOUT=0.0002`), the heater stays between 17.2 and 82.7 %, the radiator below 84.8 °C, and the room above 17.89 °C, just short of comfort's 18; constant, all three are proven. The room is slow, its loop's time constant some hours: an outside temperature that turns at the worst instants keeps it behind its rest.

### A loop that is not linear: a Lyapunov function

Where there is no linear loop's certificate because the loop is not linear (a tank's outflow by the square root of its level, a function of a state), `--induct` looks for a Lyapunov function. It finds the rest the inputs' middles set (Newton's method), linearizes the proof's step there, x' = x + h·f(x), and takes V(x) = (x − x*)ᵀP(x − x*) with P from that step's discrete Lyapunov equation, scaled by how far each state goes in the linearized loop. A level L of V is kept by every step where L is at least V at the start and, for every box of its level set's bounding box and of the inputs' ranges, V lies above L throughout the box, or V after the step lies within L, or V falls over the box. Each step is taken in affine arithmetic over its box, so the correlations stay; V's change is reckoned as Σ Δz·(2z₀ + Δz), z = Lᵀ(x − x*) with P = LLᵀ, not as V after less V before, whose squares' errors would swamp a change as small as the step. A box that shows none of these is halved, along what V and its change there depend on, as many times as the model's size allows: some 6·10⁷ evaluations of its nodes for all levels, a million and a half boxes at most, so that a loop no level fits holds the proof up some seconds. The levels tried go from just above the start's V upwards; the smallest one kept is narrowed by halving. Then every state stays within the level set's bounding box at every sample of every run. Those bounds are facts of every step the induction takes, as a linear loop's are. A discrete value the dynamics read must keep its value, or be bounded by its own update: its update in affine arithmetic with every other value free, its own value from the start's on, until it stays within (a learned controller's correction through its tanh, a sampled output's limits). Such a value is taken as any value within that bound at every step, a disturbance like an input's range, and the step's `needs` name it (`learned.Residual any value within -3 … 3 (its update's own bound)`). One that is neither is a mode.

The JSON's `lyapunov` gives the `level`, the `boxes` it took and each value's `bounds`, or `why` there is none: no rest found, the step not stable at the rest, the time read, a loop of equations, or no level kept by every step (each one tried, with a state a step leads out of it). A step proven with those bounds names them as what it `needs`.

[DrainingTank](../examples/tanks-and-levels.md#drainingtank) is proven so, its level between 0.3 and 0.7 m for a second inflow anywhere between −0.002 and 0.002 m³/s at every step. The level set is wider than what the runs reach, but its bounds on the controller's integral part are what z3 lacked.

A Lyapunov function may also be given: a **LyapunovFunction** block of Automation.Requirements, its V a function of the model's variables and its Level a number. A run watches V at most its Level like an Invariant's Condition, and the proof by induction (`--induct`) checks it by the same boxes: V at its Level or below at the start, for every value of the `--const` inputs, and every box of a search box, those of the states the runs span widened by their span on each side, and of the inputs' ranges, either above its Level throughout or with a step that stays in the search box and leads to V within its Level, or lets V fall. A step that leaves the search box grows it by its width on that side, four times at most. Then V at most its Level holds at every sample of every run: proven, as the JSON's `needs` says (`its boxes: V at most 30 kept by every step`), and V's bound and the boxes' bounds on the states are facts of every step the induction takes; a requirement whose step stands on them names them in its `needs` (`lyap's bounds, V at most 30, facts of every step`). Where it is not kept, its verdict says why after "by its boxes not": V at the start above its Level, or the step that leaves the level set, or the search box, from where. The step is Euler's, or the plant's exact flow where it is exact in a single mode; some 3·10⁸ evaluations of the model's nodes, three million boxes at most. With `--const` inputs the boxes lie along the rest those inputs set (the states as that rest's linear part in them plus a deviation, the boxes over the deviation and the inputs), so a level set about a rest that moves with a set point is not a slanted tube that boxes cover only by the million. V's change over a step is reckoned by identities, Δ(a·b) = a₀·Δb + Δa·b₁, Δa² = Δa·(a₀ + a₁), Δ√a = Δa/(√a₀ + √a₁), not as V after less V before, whose own errors would swamp a change as small as the step; and a box is halved only along what V and its change there depend on.

The function fabelica finds is about one rest; one given may follow the rest its inputs set. In [DrainingTankAnySetPoint](../examples/tanks-and-levels.md#drainingtankanysetpoint), the draining tank started at its rest, 0.5 m, with a set point anywhere between 0.3 and 0.7 m, no level of fabelica's own is kept by every step, but

```modelica
Fabelica.Automation.Requirements.LyapunovFunction lyap(
  V = 641.76*(level.y - SP)^2 - 6.25*(level.y - SP)*(lic.integral - 50*sqrt(SP))
      + 0.16527*(lic.integral - 50*sqrt(SP))^2,
  Level = 30);
```

is, the level's error and the integral part's against their rest at that set point: 50·√SP is the pump's percentage that holds the level at SP. Its level set holds the tank's level between 0.05 and 0.95 m, proven so. Such a function is what a language model can propose too: a block to paste in, checked like any other.

A Settles is proven by a Lyapunov function's fall, fabelica's own or one given, where its U and its Reference read the loop's values: V's levels are halved from the one kept down to the first whose set holds U − Reference within its Tolerance and is itself kept; and each band between two halvings is left within an equal share of the Settles' Time, V falling over each of its boxes by the band's width over that share, or the step leading below it. From any state the runs reach, at any instant, U − Reference is then within its Tolerance after its Time, at every sample on: the verdict's `needs` says from which level to which in how many steps. Where fabelica's own function does not show it, a second is tried, its P from the step scaled by 1/r, r² halfway between the square of the step's spectral radius and 1: that one falls by at least r² a step about the rest, where the first may fall by little in some direction, and the `needs` name it *the Lyapunov function fitted to its fall*. The bound is coarse still: [DrainingTank](../examples/tanks-and-levels.md#drainingtank), its second inflow 0, settles within 2 cm of its set point in some 200 s; by the first function's fall that is proven within an hour, by the second's within 10 minutes, by neither within 5 (each halving of V takes some 45 steps). With an input that changes at every step, the levels near the rest are not kept (the input pushes V up there), and it is said. A function given may fall faster: in DrainingTankAnySetPoint, the level within 2 cm of any set point from 0.3 to 0.7 m 10 minutes after any instant is proven in some 20 s, within 1 cm after an hour in some 10 s.


### Controllers that compute: functions, sequences, plans

The proof reads a function's body as the run executes it: its assignments, its ifs, its for loops unrolled over their ranges, several outputs at once (`(Phi, Gam) := linearStep(A, B, t)`), assignments to a slice of an array. A while loop runs up to the bound rumoca proves for it, its passes ending at the first condition that is false; where the run decides the condition, a pass's values count only while every condition before held. `Modelica.Blocks.Sources.TimeTable`'s interpolation is such a loop. Where a function assigns a value, an error the proof's affine arithmetic carries for it becomes a symbol of its own once it has grown. An iteration that reads a value twice, directly and through another, then has the two cancel; kept as a bare bound, the error would double at each pass.

A sequence of [Automation.Sequence](../reference/library.md#automationsequence) is Boolean steps and transitions in its PLC task, each transition with its count of cycles: proven like latches. [CarParkSequence](../examples/sequences-and-interlocks.md#carparksequence) is [CarPark](../examples/sequences-and-interlocks.md#carpark)'s PLC as a sequence; its requirements, *exactly one step active* among them, are proven for all time with both car inputs free.

A [LinearMPC](../reference/library.md#automationpredictive) computes its plan each cycle in its functions: the observer's update, the model's step, 20 sweeps of coordinate descent. The proof by induction follows it as it runs; its plan and its estimate are discrete values whose bounds fabelica guesses from the runs and z3 proves. [DrainingTankLinearMPC](../examples/tanks-and-levels.md#drainingtanklinearmpc)'s guesses, some 36 000, are more than z3 decides in its time, together or one by one (its proof reported on 2026-12-28 stood on a step that allowed no state, since refused).

### A plant that comes to rest: the run, then all time

A batch plant does its batch and then stands: its sequence done, its drives off, nothing flowing. An induction from the start has to cover the batch in every step it can take. `--induct --until T` proves the run up to T by its enclosure first, as `--mo-prove` does, and then the time after T by induction from the set the run is in there:

```sh
fabelica --mo-prove BatchSequence.mo --induct --until 1200
```

In the Requirements tab it is *the run, then for all time*, closed at the experiment's StopTime.

From that set the invariants guessed are its own bounds: each state's and pre value's range at T, and a little beyond, and each discrete value as the set decides it. They hold there by intervals; z3 asks of each of them, up to 65 s each, whether a step keeps it. A requirement not proven over the run, or a Within still waiting for its Response at T, leaves the run's verdicts as they are, said in the note. The JSON gets `closed`: the run's start, its end, its steps and its states' ranges at the end.

The plant has to rest exactly, and a fluid net rests only where nothing leaks. [BatchSequence](../examples/sequences-and-interlocks.md#batchsequence)'s fill valve shuts tight (Kv0 0), a check valve behind its pump keeps the product header out of the tank, and the tank is filled at its bottom: a tight valve into a port above the level leaves that port's pressure undetermined in Modelica.Fluid's vessel. Its pump runs up and down in 10 s, so that the proof's solution of the pump, the check valve and the tank follows from one instant to the next. Three of its six requirements are proven so for all time; for two others z3 does not decide in its time that a step keeps the drives' positions and the tank's mass and energy, each question carrying the whole fluid net, and batchThrough's window is too long to unroll.

## When one does not hold: a counterexample

With inputs free, `--mo-prove`, with `--induct` or without, runs the model's step 32 times from its start: 24 runs with its inputs changing at random, each at a rate of its own, and 8 with its Boolean inputs changing as an operator presses buttons, a few changes close together and then a long hold. It watches each requirement in them as a run does. A run that violates one is cut down: its input changes are left out as long as it stays violated, and those left are moved as early as they still violate it (checked in four Euler steps to an Interval, so that a change does not move to where one step is too coarse for the plant). Then fabelica runs the simulator with those inputs. Where that run violates the requirement too, the verdict is `violated`, and the JSON has its `counterexample`:

- `changes`: each change of an input from the start, `at` (s), `input` and `value`.
- `run`: the simulator's verdict with them, `confirmed` where it is violated there too, and its time.
- `case`: a [test file](../reference/command-line.md#a-test-file)'s case with these inputs as expressions of time, the requirement `"not violated"`, to keep as a test: it fails until the model keeps the requirement under these inputs, and then it guards against a change that brings the violation back. Its `stop` ends its run at the violation itself, which its last instant judges (past it the inputs stay as last set, and an assumption they break later would fail the case even after the model is fixed). The tab offers it only for a counterexample a run confirmed.

Where the simulator's run does not confirm it, the verdict stays `not proven`, and the detail says that a run of the step violates it and the simulator's does not: an Interval too coarse for the plant's fastest parts. Up to three counterexamples are tried.

BinLoading's emptyAfterStop as it was first worded, *after a stop or the full bin the belt is empty within 70 s, but after an emergency stop*, is refuted that way, in seconds:

```
requirement emptyAfterStop violated: no Response within 70 s of the Trigger at 9.5 s
  counterexample, from the start with: 0.5 s BC302_START false, 8.5 s ES300 false, 9 s ES300 true, 9.5 s BC302_STOP false (confirmed by a run, violated at 79.5 s)
```

The emergency stop leaves the belt standing loaded, and a stop pressed after it starts no run-on: nothing ever empties the belt. A start during the run-on is another way, the stop withdrawn and the feeder running again. The requirement asked for more than the control is meant to do. Its wording now: *a stop of the running belt (its contactor on) leaves it empty within 70 s, unless a start withdraws it first or the emergency stop comes*.

## When one is not proven: why

A `not proven` comes with its reason in `detail`:

- *A Settles: not proven by induction without a linear loop's certificate.* Its time window is not encoded for induction; a [linear loop's certificate](#a-linear-loop-stable-and-bounded-for-all-time) proves it, and `--mo-prove` without `--induct` follows it over the experiment's time. The detail says why there is no certificate and whether one of the runs violated it. With one, *U − Reference lies between … from its Time on* says how far it may be.
- *z3 found a state all the invariants found allow where its Trigger rises, and steps from there without its Response for its Time* (a Within). Its `step_counterexample` gives that state, its Trigger and its Response, whether the plant's exact steps from there with the same inputs miss the Response too (`exact_step`), and its values no run reached.
- *z3 could not decide its window in 120 s* (a Within): its Time is many steps and its inputs many choices at each.
- *its window is … steps …, more than the 1000 the induction unrolls* (a Within): its Time over the proof's step. The forward proof, without `--induct`, follows it over the experiment's time.
- *z3 found a state all the invariants found allow from which one step breaks it.* That is z3's counterexample to the step, in the JSON as `step_counterexample`: the states, discrete values and inputs it starts `from`; the requirement's values after the step, `next`; whether the plant's exact step from there breaks it too, `exact_step` (`violates`; `keeps`, where z3's step, its products enclosed by their ranges, is coarser than the plant's; `unsolved`); and `unreached`, its values that no run reached, with the least and greatest the runs did. A state no run came near points to an invariant that is missing; where the runs reached each of its values, a violation no run has found yet is possible.
- *z3 could not decide in 65 s whether one step keeps it.* The question was too hard for z3 in that time.

`FABELICA_PROGRESS=1` prints on the command line what a proof is doing, as the window shows it: its runs, z3's rounds and what each round's question came to.

Where [cvc5](https://cvc5.github.io/) is installed, fabelica asks it the long questions beside z3: the start, a requirement's step given 60 s, a Within's window. fabelica finds cvc5 on the PATH, or where `FABELICA_CVC5` names it (`off`: not at all). cvc5 gets z3's question as SMT-LIB 2 at the same moment and the same time. Where z3 gives no answer in it, cvc5's decides: *unsat* proves; *sat* breaks the requirement, but without the values z3 gives for a counterexample. A detail then says *z3 and cvc5 could not decide*, or *cvc5 found steps … (cvc5 gives no values)*. The JSON's `cvc5` gives how many questions it was asked and how many it decided where z3 did not.

BinLoading with an added requirement *the bin never above 384 kg* is not proven: z3 shows the bin at 384 kg with 2.83 kg still on the belt, the plant's step from there breaks it, and no run got the bin above 382.98 kg. The invariant fabelica found for the material, at most 386.83 kg on its way and in the bin, is too loose to rule that state out.

## Prove them in the window

The **Requirements** tab of the bottom panel lists the diagram's requirement blocks. Each row shows the block's verdict in the last run (● holds, ✗ violated, ○ not tested) next to its proof's. A click on a row selects the block and opens what the verdicts say.

![CarPark in the Requirements tab, its two car inputs free, proven for all time: each requirement block marked ◆, countRight opened with the invariants a step needs for it](../img/requirements/prove.png)

- **Prove** proves them over one of four scopes:
  - *over the run as given*: the inputs as the diagram gives them, as `--mo-prove` alone;
  - *inputs free, over the run*: the inputs set below free, through the experiment's time;
  - *inputs free, for all time*: by induction, as `--induct`;
  - *the run, then for all time*: the run to the experiment's StopTime first, then the time after it by induction from where the run is there, as `--induct --until` with the StopTime: [a plant that comes to rest](#a-plant-that-comes-to-rest-the-run-then-all-time).
- **Inputs** sets each input of the diagram: as given, or free. A Boolean is then true or false at every step. A Real is *free in* a range (a new value at every step; with *at most … per s*, by at most that change a second) or *constant in* one. The setup is kept in the folder's `fabelica.json` under the diagram's file name.

While it proves, the tab says what it is doing (the run to the start, z3's rounds, a Within's window, a counterexample's run) and how long it has taken. **Cancel** stops it. The proof runs in a process of its own, so the window can be used meanwhile. By induction it can ask a language model for invariants and a Lyapunov function, where one is set and **Ask the language model for invariants and a Lyapunov function** is ticked ([below](#let-a-language-model-propose-invariants)); otherwise nothing of the diagram leaves the computer.

Afterwards each requirement block has a mark at its bottom left: ◆ proven, ✗ violated, ? not proven. A requirement proven, but [trivially](#met-trivially-and-a-plc-that-does-nothing), is marked ◇ in its row, and a run's trivial *holds* ◐. Below the counts the tab says whether a PLC that does nothing meets the requirements too. The marks turn grey when the diagram changes, until it is proven again. A violated requirement is listed in **Problems** too.

A row opened says more:

- **Proven** by induction: the invariants a step needs for it (`needs`).
- **Violated**: its counterexample's input changes, and whether the simulator's run with them violates it too. Three buttons:
  - **Show in plot** runs the diagram with those inputs. The plot gets the inputs it changes and what the requirement reads, with the cursor at the violation.
  - **Replay in Real time** makes the same run in Real time, to watch the plant go wrong. The couplings stay off: the inputs are the counterexample's, not a PLC's.
  - **Add to tests** writes the case into `tests.json` beside the diagram, which is made where there is none. The Tests tab runs it: it fails until the model keeps the requirement under these inputs.
- **Not proven**: the reason, and z3's state next to what the runs reached, each value no run reached marked. **Select its parts** selects the parts it names in the diagram.

Invariant and Assumption blocks ([below](#help-the-proof-invariants-and-assumptions)) have rows too, tagged so: an invariant with its verdicts as a requirement's, an assumption marked A, assumed. A [LyapunovFunction](#a-loop-that-is-not-linear-a-lyapunov-function) block is listed as an invariant.

## Help the proof: invariants and assumptions

Two more blocks in Automation.Requirements say what a proof may use rather than what the model is to do.

- **Invariant**: its Condition holds in every state the model can reach. It is a lemma: watched in every run like an Always, proven like one, and every requirement's proof by induction may use it. Where it does not hold, a run or the proof says so, and nothing that needed it is proven. The JSON lists it with `"kind": "Invariant"`; a requirement proven with its help names it under `needs`. By induction its Condition is also one of the guesses where it reads as one (bounds and implications as fabelica writes them, `not g or b` too, joined by `and`): its own bound then tightens the step that proves it.
- **Assumption**: its Condition holds in every run the requirements are claimed for: what the plant's surroundings promise (two buttons never pressed at once, the reset only with the bore empty). The proof follows only the runs where it holds: the proof over the run drops the states where it does not, the induction assumes it at every step, the runs that look for a counterexample stop where it breaks, and a counterexample whose run breaks it first is not confirmed. A run is watched for it: where it does not hold, its verdict is *not met*, no violation but the run outside the claim (`--verify` and a test case's "not violated" fail on it: such a run is no check of the requirements): a requirement violated before then is violated, any other is *not tested*, judged until then only. Where the assumptions hold in no state the run reaches, the proof says so instead of proving anything after that. An assumption is judged at the samples, by a proof and by a run alike; its Condition must read the model's variables (one that is a constant is refused), and each assumption its own declaration. By induction the JSON's `assumptions` says how many of its point runs broke one and by when; where every one did, its `note` (and the tab) says the proof may be about runs that end there, a claim about few runs or none.

Library parts can bring invariants of their own: `annotation(__fabelica(invariants = {"Angle >= 0", "Angle <= 90"}))` in a class (the Barrier's) gives each of its instances, at any depth and in a class that extends it too, those candidates for a proof by induction, its names prefixed (`barrier.Angle >= 0`), in the words a language model's are written in ([below](#let-a-language-model-propose-invariants)); a bound may be one of the class's parameters by its name (the Press's `Position <= Stroke`), negated too (`Residual >= -ResidualMax`). They are candidates like the guessed ones: z3 keeps those a step keeps. The JSON's `library_invariants` lists each with its part and its fate, and the Requirements tab shows them under its summary. Its limits where a run may not reach them help most: a feeder's or a belt's speed at most 100 %, the ram never past its bottom.

In the library: Feeder and BeltConveyor (their speed 0 to 100 %, the chute never below empty), Bin (its mass), TunnelBore (its vehicles and its CO), Barrier (its arm between 0 and 90 degrees), CarParkLane (its cars, at least one while one goes out), Press (the ram between its top and its bottom) and MLPController (its correction within ±ResidualMax). The material's bounds hold while what flows in is never negative: the parts behind them deliver none negative.

[TunnelTraffic](../examples/sequences-and-interlocks.md#tunneltraffic) has both: `Invariant countInRange(Condition = count.Count >= 0 and count.Count <= 91)` and `Assumption resetEmpty(Condition = not T0 or tunnel.Vehicles == 0)`, the operator's promise. With its reset T0 free too, all six requirements and the invariant are proven for all time, in seconds; without the assumption one press of T0 while vehicles are in the bore breaks the count. [CarPark](../examples/sequences-and-interlocks.md#carpark) with `Invariant armRange(Condition = barrier.Angle >= 0 and barrier.Angle <= 90)` proves it; one that says the arm stays below 45 degrees is violated by its first run.

In the JSON an invariant is listed with the requirements, its `kind` "Invariant"; an assumption with `"verdict": "assumed"`. A requirement not supported, an invariant not proven or violated makes the proof not proven (exit code 1); an assumption does not.

## Let a language model propose invariants

Where `--induct` leaves a requirement not proven, an invariant may be missing that fabelica did not guess. `--llm` asks a language model for some, with the diagram's text, the names an invariant may read, the invariants proven and z3's states that broke the step:

```sh
fabelica --mo-prove BinLoading.mo --induct --free ES300 --llm 'claude -p'
fabelica --mo-prove BinLoading.mo --induct --free ES300 --llm openrouter:VENDOR/MODEL
```

- A command: it gets the question on its standard input and answers on its standard output (`claude -p`, `codex exec -`, a script of one's own). It runs in `sh`; in the app with the PATH a terminal of the user's zsh or bash has, before the app's own, so it finds what a terminal finds also in an app started from the Finder; on the command line with the caller's PATH. **Cancel** stops it with the proof.
- `openrouter:MODEL`: OpenRouter's API, the key in `OPENROUTER_API_KEY`.
- `kiconnect:MODEL`: KI:connect.nrw's API, the key in `KICONNECT_API_KEY`, another address in `KICONNECT_BASE_URL`.

`FABELICA_LLM` gives the one `--llm` names where none is given (the command line's only: the window has its own). The model answers with invariants as fabelica writes them (`pre(stopping.Q) => sf301.Speed <= 0`); fabelica reads each one, leaves out those a run breaks, and proves the requirements again with the rest beside its own guesses. It asks again while one is not proven, at most three times, until the model has nothing new. The JSON's `llm` lists each invariant proposed with its fate: `kept`, `a run breaks it`, `not kept by a step` (z3 dropped it) or `unreadable`. What the model proposes is proven or dropped like any guess: it can make a proof possible, never a wrong one.

Where the loop is [not linear](#a-loop-that-is-not-linear-a-lyapunov-function), fabelica's own Lyapunov function is not kept and a requirement is still not proven, it asks the model once more, for a Lyapunov function, with why its own was not kept: up to three, each a line `V = EXPRESSION; Level = NUMBER`. Each is tried as a LyapunovFunction block beside the diagram, the invariants the model gave and the proof kept beside it as Invariant blocks, and the proof runs again with them; the first one kept answers, its note saying so, the blocks added not among its requirements. The JSON's `llm.lyapunov` lists each with its fate: `kept`, `unreadable` (a V only of names, numbers, operators and brackets is taken, since it goes into the block as written), or why its boxes do not keep it.

In the window, **Language Model…** (in the **fabelica** menu on a Mac, the **File** menu on Windows and Linux) sets the one a proof asks: none, a command, or a model of OpenRouter or KI:connect.nrw. An API key typed there stays in the app's memory for the session and is never written to a file; without one, the key comes from the environment variable above. Another model, or a key typed, takes effect only once a second question of fabelica's confirms it, saying what will run (a command, one line, runs in a shell) or where the diagram's text will go; a command is asked about once more in each session, before it first runs. The Requirements tab, proving for all time, then offers **Ask the language model for invariants and a Lyapunov function**, off until it is ticked. Under the summary it shows how many times the model was asked, each invariant and each Lyapunov function it proposed with its fate, and any error. **Copy the kept ones as blocks** puts those the proof kept on the clipboard: invariants as [Invariant](#help-the-proof-invariants-and-assumptions) blocks, written in Modelica (`g => b` as `not g or b`), a Lyapunov function as a LyapunovFunction block. Pasted into the diagram, a run watches each one and every proof uses them, with no model asked again. Like every requirement proven by induction they are proven at the samples: a run that watches one between two samples may see a value cross it there.

## Requirements met trivially, and a PLC that does nothing {#met-trivially-and-a-plc-that-does-nothing}

A requirement can be proven and still say nothing. Where what it is about never comes, it holds whatever the design would do there. And requirements that only say what must never happen are all met by a PLC that does nothing: a ram never driven is never driven without both hands. After each proof fabelica looks for both, on a copy of the model of its own, so the proof's verdicts stay as they are.

**Met trivially.** For each proven requirement it looks at what the requirement is about:

- an Always' or an InRange's Active, where it is set;
- a Within's or a Settles' Trigger;
- each alternative of an Always' Condition, as with a run above: that the others are not always true.

It first runs the model 32 times with the inputs free, as the proof has them, to find a run where each comes about. One that no run reaches is proven never to come, as the proof was: over the run, or by induction. The row then says *proven, trivially* and why: `press.Position > 1000 never true, so GO never mattered (proven never to come over the run to 1 s)`. Such a requirement is most likely not what it was meant to say, or the design never gets to where it matters. Where that proof fails, nothing is said to be trivial: the row says *not reached in the runs* (`unexercised`), as a run not tried may still bring it about.

**A PLC that does nothing.** Every signal from the control's blocks into the plant is held at 0 or false: the valve stays closed, the pump and the heater off, the ram not driven. The control's blocks are Fabelica.Automation's and Modelica.Blocks', but not its sources; the plant's parts are all others but the diagram's connectors. The requirements are then judged in 32 runs with the inputs free. A requirement it violates rejects it, and the tab says which one and when. If none does, the requirements do not ask the plant to do anything, and one is missing that does: a Within whose Trigger is a command or the plant's state, and whose Response is what is to come of it.

[TwoHandPress](../examples/sequences-and-interlocks.md#twohandpress) had five requirements of the kind that never ask: none rejected a PLC that never drives the ram. Its sixth, goesDown, does: *the ram is driven down within 0.05 s of both hands pressed within 0.5 s of each other, after both had let go, the foot switch pressed*. The PLC that does nothing breaks it after four button changes, and the PLC as built keeps it for all time. [BatchSequence](../examples/sequences-and-interlocks.md#batchsequence)'s batchThrough does the same for a sequence that never starts: *heated to 60 °C and drained within 1100 s of the operator's start*.

`--mo-prove` writes both into its JSON:

- `vacuity`: each requirement's premises and alternatives, each `reached` (with the run's input changes and when), `never` (proven), or `not reached`;
- `do_nothing`: the signals held, the runs, `rejected_by`, each requirement with its time, why, and its input changes, and `unchecked`, those the proof does not take, which it was not judged by;
- each requirement's row: `trivially`, where it is so, and `unexercised`, where what it is about came about in no run and was not proven never to come.

It also says them after the JSON:

```
requirement past proven, trivially: its Trigger never true (proven never to come over the run to 1 s)
a PLC that does nothing (press.Down held at 0): rejected by goes at 0.06 s
```

The PLC that does nothing is judged by runs, not proven. Only the signals from the library's control blocks are held: an MCU's program or an FMU stay as they are. Only an Always' Condition written in the diagram itself is split into its alternatives, not one bound in a part's class.

## What a verdict does and does not prove {#what-a-verdict-is-worth}

A Boolean's change, a Condition false, a Trigger or a Response, is judged at its very time: the blocks record it at its event, so a pulse shorter than the Interval counts too, even one that lasts no time, two switches on at once for the instant before the trip they cause takes effect. A value, InRange's and Settles' U, is watched at the run's start and at the end of each of its steps (its Interval): an excursion that comes and goes within one Interval is not seen. Watch a fast value with a shorter Interval, or through a limit switch, whose change is a Boolean's.

A step whose facts allow no state at all would keep every invariant: the induction checks that the invariants it keeps and the step's facts allow some state, and refuses the proof where they do not. A run's verdict is evidence about the runs that were made, not a proof. *Holds* means it held in this run, with these inputs and parameters. Try the cases that matter: other set points, disturbances, parameters at their limits, or prove them for all inputs in a range with `--mo-prove`.

The example [Level control and its requirements](../examples/tanks-and-levels.md#levelcontrolrequirements) has three requirements. Two of them are violated until its controller is tuned. The example [Pump dry-run protection](../examples/sequences-and-interlocks.md#pumpdryrunprotection) has a Within and an Always on its trip: one holds, the other is not tested until the trip comes too late. [Two-out-of-three heater trip](../examples/sequences-and-interlocks.md#heatertrip2oo3) catches a trip that does not come and one that comes too early, and [Three pumps, two on duty](../examples/sequences-and-interlocks.md#dutystandbypumps) states the rules of its duty and standby logic as requirements over the block's inputs and outputs.
