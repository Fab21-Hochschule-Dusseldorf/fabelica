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
