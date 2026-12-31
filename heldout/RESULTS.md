# Held-out measurements

Plants written 2026-12-27 by an agent that had not seen the prover's code or the proof sections of the manual (no Invariant blocks, no annotations). Frozen: a fix tuned on these plants makes them no held-out set; reproducers of a construct go into the tests as small models of their own. Run: `python3 scripts/heldout.py`.

## 2026-12-27, fabelica 95958258

```
PedestrianCrossing.mo  (8 s, flow {"exact": false, "why": "no states"})
  noConflict               proven         
  served                   violated       no Response within 30 s of the Trigger at 33.5 s
  minGreen                 proven         
  aspect                   proven         
all: 3 proven, 1 violated
Lift.mo: condition Some("clock"): not yet
ThirdOrderLoop.mo: pre_algebraic: not yet (in expression 731)
BatchMixer.mo: a subscript that is not constant (in expression 235) (in Fabelica.Internal.stepAfter)
ThreeTanks.mo: statement Some("assignment_group"): not yet (in Modelica.Fluid.Pipes.BaseClasses.WallFriction.Detailed.Internal.m_flow_of_dp_fric)
```

## 2026-12-27, after the translation fixes (sample() clocks, pre() of continuous variables and states, run-time subscripts, constant Booleans no modes)

```
ThreeTanks.mo: the proof does not take this part of a fluid net's yet: statement Some("assignment_group"): not yet (in Modelica.Fluid.Pipes.BaseClasses.WallFriction.Detailed.Internal.m_flow_of_dp_fric) (…)
Lift.mo: induction: the states' derivatives switch within a step, at a comparison of door; a step stopped at a switch is not encoded for induction yet (the forward proof, without --induct, steps to it)
ThirdOrderLoop.mo  (27 s, flow {"exact": false, "why": "lag1.y's derivative not linear in lag3.y (a product of states, a function of one)"})
  outputLimits             proven
  pvRange                  not proven     z3 found a state all the invariants found allow from which one step breaks it (the plant's exact step too): lag1.y = 386.251, lag2.y = 1030, …
  overshoot                not proven     (the same)
  settles                  not proven     a Settles: not proven by induction yet (…); no violation in 24 runs of 1600 s
BatchMixer.mo  (58 s, flow {"exact": false, "why": "T's derivative not linear in V (a product of states, a function of one)"})
  heaterCovered            proven
  noShortCut               proven
  maxTemp                  proven
  estop                    proven
  batchTime                not proven     no Response within 1800 s of the Trigger at 0 s; a run of the proof's step violates it (…)
PedestrianCrossing.mo  (8 s, flow {"exact": false, "why": "no states"})
  noConflict               proven
  served                   violated       no Response within 30 s of the Trigger at 33.5 s
  minGreen                 proven
  aspect                   proven
all: 4 not proven, 8 proven, 1 violated
```

## 2026-12-27, with the linear loop's certificate

ThirdOrderLoop: no certificate, rightly: with SP free in 0..80 % at every step its controller reaches both limits ("tic.limited: a switch it passes changes its branch within the loop's bounds (between -233.366 and 130.144 where it starts at -75): a limit reached"); verdicts as before. BatchMixer's maxTemp not proven in this run, proven in the one before: z3's verdict on it varies between runs (no certificate for BatchMixer, so not its doing).

## 2026-12-27, with the Lyapunov certificate for loops that are not linear

As before: 7 proven, 1 violated, 5 not proven (BatchMixer's maxTemp again not proven, z3's verdict on it varying). ThirdOrderLoop: no level of a Lyapunov function kept with SP free in 0..80 % at every step (its controller reaches its limits); BatchMixer: its latch stopped.Q switches the dynamics, a mode. Neither proof gains from it; the Lyapunov search costs ThirdOrderLoop some 10 s (a box budget of 1.5 million).

## 2026-12-27, a clock at every step fixed (review round 2)

The measurements since the translation fixes counted a `when sample()` of an equation section wrongly where its period was the proof's step: rumoca writes its condition `sample(…) or not always`, and the proof took that as a value rising once, not as a tick at every step. BatchMixer's sampled step chain (its PLC cycle 0.1 s, the proof's step too) then advanced once; its proven verdicts there were not worth anything. Measured again:

```
BatchMixer.mo  (50 s, flow {"exact": false, "why": "T's derivative not linear in V (a product of states, a function of one)"})
  heaterCovered            not proven     z3 found a state all the invariants found allow from which one step breaks it (the plant's exact step too): V = 99.975, T = 59.975, stopped.Q = false, …
  noShortCut               proven
  maxTemp                  not proven     z3's step breaks it from a state the invariants allow, the plant's exact step from there keeps it: …
  estop                    proven
  batchTime                violated       no Response within 1800 s of the Trigger at 0 s
PedestrianCrossing.mo: as before (3 proven, served violated)
Lift.mo: as before (a switch within a step)
```

## 2026-12-27, a step stopped at a switch by induction

Lift no longer refused: its step stops at each switch of the derivatives (Euler's, located as the forward proof locates it, up to four legs). Its four requirements not proven in 108 s, each because a run of the proof's step violates it where the simulator's run with the same inputs does not (the forward proof, without `--induct`, finds the same runs of its step); the step at the PLC's cycle is not the simulator's there. The other plants as before: ThirdOrderLoop 1 proven, 3 not proven; BatchMixer refused (its cycle refines the step, the plant not linear); PedestrianCrossing 3 proven, served violated; ThreeTanks not taken (a fluid net's friction function).

```
all: 7 not proven, 4 proven, 1 violated
```

## 2026-12-28, an if within a when-equation; values a step holds that no equation sets

Measured after the step stopped at a switch (above), the review's round 3 refused Lift again: "served3.ReqAnsweredAt, a value a step holds, is solved in a loop of equations". The Within block's bookkeeping, which the run keeps, has no equation in the proof's model; held values without an assignment were refused although nothing pins them. Now only a held value the tape solves otherwise than by its assignment is refused (reproducer of our own: a ramp with a Within beside it).

Then the cause of "a run of the proof's step violates it where the simulator's does not": rumoca gives each branch of an if within a when-equation (or a when-algorithm) a guard of its own besides the when's trigger, and the proof's model read only the trigger. Every branch then took the first one's value: Lift's `mode` became 4 at every cycle, so the cabin, its outputs already stopped and the doors opening, drove on past the third floor's window. The proof's model now takes each branch's guard (reproducer of our own: a counter that wraps at 3, proven where it was "violated"). The library's step chain (Step, Transition, StepChain, ServiceStep) has such ifs too; LevelControlRequirements is the one example of them with requirements.

Lift (1155 s): its four requirements still not proven, now each by the induction itself, as with the other plants: z3's states no run reaches (the cabin at 6.03 m with its doors half open), served3's window undecided in 120 s. No run of the proof's step breaks them any more. The other plants as before.

```
all: 7 not proven, 4 proven, 1 violated
```

## 2026-12-28, fabelica's own Lyapunov function's change by its identity; needs name a certificate's bounds

Measured after 7203c36d: V's change over a box as Σ Δz·(2z₀ + Δz), boxes halved along what V depends on; each certificate's bounds under a mark z3's core may name. No verdict changed. ThirdOrderLoop (21 s): still no level of the function kept, a step from states where its controller is at a limit leads out of each level tried. Lift (885 s, was 1155 s): openAtFloor's state is now one the plant's exact step breaks too (z = 1, the doors shut), where z3's step was too coarse before; the other three as before.

```
all: 7 not proven, 4 proven, 1 violated
```

## 2026-12-28, for loops in functions; a discrete value bounded by its own update taken as a disturbance

Measured after the prover read functions with for loops (unrolled over their ranges, an element assigned in place), a Lyapunov certificate took a discrete value the dynamics read that changes as any value within the bound its own update gives it (where finite), and an invariant's bound could be a negated parameter. No verdict changed. ThreeTanks still not taken (its friction function's assignment group, not a loop). ThirdOrderLoop (21 s) as before. Lift (1114 s, the machine busier) as before.

```
all: 7 not proven, 4 proven, 1 violated
```

## 2026-12-28, while loops, assignment groups and slices in functions; an error a function assigns becomes a symbol

Measured after the prover read a function's bounded while loops (its passes ending at the first false continuation), its assignment groups (`(a, b) := f(x)`), its assertions and its assignments to slices, and after affine arithmetic gave an error grown beyond 1e-12 of a value a function assigns a symbol of its own (a LinearMPC's plan). No verdict changed. ThreeTanks is now taken past its friction function's assignment group and stops where BatchSequence and BatchAbort stop: induction refuses the switch of its pump drive's ramp (`p1_ACT.target` against `Y`), not linear in the states. ThirdOrderLoop (21 s) and Lift (1133 s) as before.

```
all: 7 not proven, 4 proven, 1 violated
```

## 2026-12-29, the located step linear for z3; switches read from instants

Measured after the induction's step stopped at a switch was encoded anew: its legs by their durations, each product a duration times a derivative enclosed over its ranges (split at 0) instead of z3's nonlinear arithmetic; a switch whose difference is not linear in the states read from the instants solved at the legs' ends (a Modelica.Fluid port's mode); a value the step holds in a switch's linear form (a drive's target); the tape's assignments and numbers solved as such in it (a vessel's level from its mass); three legs where a model has more than six switches, the last one's end swept. No verdict changed. ThreeTanks is taken past its drive's ramp now and stops at the start: z3 gives no answer to the base case in its time. ThirdOrderLoop 9 s (was 21 s); Lift 1440 s (was 1133 s), the same four not proven, z3's states other ones.

```
all: 7 not proven, 4 proven, 1 violated
```

## 2026-12-29, McCormick corners exact; a step that allows no state refused; a Newton homotopy

Measured after three changes, found while closing BatchSequence's run (`--induct --until`, which the held-out set does not use): the McCormick envelopes' corner products formed exactly by z3 instead of rounded in floating point (on a box all but a point, a plant at rest, the rounded constants left the envelope's sliver empty, a vacuous step that kept every invariant); a check after the rounds that the step's facts with the invariants kept allow some state at all, the proof refused where they do not; where Newton fails on a loop, a homotopy from its guess (the residuals' share at the guess taken away in 8 steps, else 64).

No verdict changed. Lift took 1982 s alone, past the script's 1800 s in the full run (1440 s before): the machine was busier (other applications at some 70 % of a core), and with each of the three changes switched off in turn it took the same time (some 2930 s each, the three at once). ThreeTanks still stops at the base case (z3 timeout), BatchMixer still refuses its PLC cycle.

```
all: 3 not proven, 4 proven, 1 violated   (Lift's four not proven: no answer within 1800 s)
```

## 2026-12-29, after eleven review rounds of the work since 0e8c9493

Measured after the review rounds' fixes to the prover: a value steady within a step only where its definitions ground it (a cycle x = y, y = x does not); a function's for loop counting down followed, a range not known at translation refused; a Within's window checked for some run of its chain at all; a switch read from an instant either side at a stop (not tied to the side the instant then has, which could leave a state no step); the Lyapunov certificate's bound of a discrete value only where its update keeps exactly that interval; forms kept in order after a fresh symbol beside a function's named ones; named symbols each proof's own.

No verdict changed. Lift took 167 s (1982 s before on a busier machine), its four requirements not proven for the same reasons; ThreeTanks still stops at the base case, BatchMixer still refuses its PLC cycle.

```
all: 7 not proven, 4 proven, 1 violated
```

## 2026-12-31, a Within's window capped at 1000 steps

Measured after a Within's window of more than 1000 steps was no longer unrolled (BatchSequence's batchThrough, 2200 steps, had run in z3 for hours). No verdict changed. Lift's served3, 1200 steps of 0.05 s, is now not proven for that reason, said in its detail, instead of z3 undecided after 120 s; Lift took 29 s. ThreeTanks still stops at the base case, BatchMixer still refuses its PLC cycle.

```
all: 7 not proven, 4 proven, 1 violated
```
