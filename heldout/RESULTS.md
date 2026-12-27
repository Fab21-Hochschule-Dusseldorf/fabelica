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
