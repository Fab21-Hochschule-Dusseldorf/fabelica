# Checked against OpenModelica

fabelica's results were compared with those of [OpenModelica](https://openmodelica.org), an independent Modelica compiler and solver, for all 38 example diagrams. This page is the account of that comparison: what agrees, what differs and why, and what it says about using the Fabelica library outside fabelica.

**The state compared:** fabelica 0.2.11 (rumoca at the revision that release was built with) against OpenModelica 1.27.1, on 2026-11-28. The four defects named below are fabelica's; the rest of this page says how things were on that day.

**Since then:** three of the four were fixed in the compiler in 0.2.12, the fourth, the level rig's chatter, after 0.6.0; the comparison was run again for the examples they touched.

| Model | In 0.2.11 | Now |
|---|---|---|
| LevelMPC, LevelLinearMPC | differ: the set point's step a cycle late | agree (largest distance 1.9e-4) |
| LevelControlNoisy | the PID's start value of PV off, inside only | agrees (7.8e-6) |
| HybridHeating | the same, inside only (0.80) | inside only, small (0.023: layer heat flows at single instants) |
| TwoPointTemperature | differs: the dead time off by 0.021 of its scale | the dead time to 0.0012; the signal still 0.0014 at three instants, inside OpenModelica's own spread on this limit cycle |
| LevelFlowRig | differs: chatter for two seconds at the overflow | agrees, on the explicit solver and on the implicit one (7.559 and 7.558 against 7.559 at 19 s) |

The level rig's chatter had another cause than first thought. An explicit step's later stages landed past the overflow's edge while the edge's relation was still held as before it; there the held branch drained the tank within milliseconds, so the step came back below the edge and passed its error test, and neither end of the step showed the crossing. The fork's solver now retakes such a step shorter until its end is past the edge, where the event is found: the level rises to 7.567 as in OpenModelica (7.532, 7.559, 7.565 at 18.75, 19 and 19.25 s against 7.528, 7.559, 7.565). The implicit solver (BDF) found the event, but restarted after it with a Jacobian taken at the edge itself, where the just-opened overflow carries no flow, and kept it for 0.7 s: each Newton correction against it was small and accepted, and the level rose 1.7 mm past the edge, within the tolerance of the tank's volume. The fork's BDF takes its Jacobian once more at the first accepted point after an event's restart; the level rises to 7.567 there too (7.533, 7.558, 7.564).

## Summary {#in-short}

The Fabelica library loads in OpenModelica as it is, and all 38 example diagrams translate there; 36
build and simulate with nothing added, the other two (the two with noise) once one C header of the
MSL is supplied that fabelica's own MSL folder leaves out. Of the 38, 31 give the same signals in
both tools within a thousandth of each signal's scale (21 of them in every one of several hundred
inner variables too, the other 10 with inner differences that are numerical zeros, solver
tolerance, or a state that acts on nothing), and of 211 signals 200 agree at all 20 instants. The
steady and smooth behaviour of the library's physics (vessels, valves, pumps, heat exchangers,
refrigerant cycle, columns, the continuous controllers) is confirmed by an independent compiler and
solver to a thousandth of a signal's scale, nine signals in ten to 2e-4. Where the two tools part, it is at events and delays, and
there four defects are on fabelica's side (rumoca's): a dead time that reads back wrong values for
the stretch before an event, a sampled controller that sees a set point step falling on its sample
instant one cycle late, two seconds of chatter where a level reaches a port's height, and an
initial equation for a parameter that is not honoured (latent in the examples, a derivative kick of
2000 % once a PID's derivative part is used). One difference is OpenModelica's own (its `delay()`
on a coarse output grid). So: results of the examples can be trusted for what the plants do; the
timing of things at events and behind dead times can be off by a controller cycle or by some
tenths of a kelvin for seconds, and those four defects are worth fixing.

## Run it yourself

The comparison is a script of the repository, `scripts/om-check.py`; it needs Docker and the image `openmodelica/openmodelica:v1.27.1-minimal`:

```sh
NGSPICE_LIB=… scripts/om-check.py                      # all examples, a quarter of an hour
scripts/om-check.py LevelControl                       # those whose name contains LevelControl
scripts/om-check.py --beside scripts/om-beside         # with the one C header the bundled MSL folder leaves out (the two noise models)
scripts/om-check.py IdentTank --refine 10              # OpenModelica on a finer output grid
```

It takes the text fabelica compiles for a diagram, `fabelica --mo-text MODEL.mo` ([Command line](../reference/command-line.md)), so that both tools are given the same model, open inputs bound as fabelica binds them.

## Method

1. `fabelica --mo-text` gives the model text; OpenModelica gets exactly that, the Fabelica library
   (`src-tauri/modelica/Fabelica/package.mo`) and fabelica's MSL 4.1.0 (`src-tauri/msl`), all mounted
   read-only. Top-level inputs are left open there: OpenModelica takes their `start`, which is the
   value fabelica sets (checked: the diagrams' input signals have the same values in both).
2. OpenModelica simulates the model's experiment with dassl at tolerance 1e-8 (rumoca works at
   1e-6; the reference is to be the tighter), the model's Interval as output grid, no extra rows
   at events.
3. fabelica runs the same model (`--mo-run … --at`), for the corpus' 20 instants (the middle of each
   of 20 parts of the run) and every variable OpenModelica's result has too: the diagram's own
   signals (211 over the 38 models) and 16 268 inner variables (constants and aliases OpenModelica
   leaves out of its result are not compared, a fifth of fabelica's names).
4. Tolerance: a variable differs where the two are apart by more than 1e-3 of its scale, the scale
   being its span over the samples of both runs, at least 1 % of its largest magnitude (and 1e-9
   absolute). For a level between 0.9 and 1.1 m that is 0.2 mm, for a temperature resting at 60 °C
   0.0006 K. It is strict on purpose; it also makes a difference of two large numbers (a heat
   flow between two bodies 0.1 K apart, a power surplus of three terms) differ where its terms
   agree to 1e-6, and those are named as such below.
5. To tell a tool's own solver error from a real difference, OpenModelica was run twice (1e-6 and
   1e-8) and its two results compared with the same measure.
6. Every signal on the whole output grid (451 000 points), a value counting as
   the same if it lies within the other tool's values one grid step either way. That is what shows
   how long a difference lasts, and that the 20 instants did not hide a transient on a signal.

### Distribution of the differences (1e-8 run)

| distance, in parts of the variable's scale | signals (211) | inner variables (16 268) |
|---|---|---|
| below 1e-9 (the same number) | 58.8 % | 41.0 % |
| 1e-9 … 1e-6 | 3.8 % | 8.5 % |
| 1e-6 … 1e-5 | 9.0 % | 10.0 % |
| 1e-5 … 1e-4 | 11.8 % | 15.4 % |
| 1e-4 … 1e-3 | 7.6 % | 8.5 % |
| 1e-3 … 1e-2 (differs) | 3.3 % (7) | 4.5 % |
| 1e-2 … 1e-1 (differs) | 1.9 % (4) | 1.4 % |
| above 1e-1 (differs) | 0 | 0.55 % |

Median 0 and 5e-13, 90 % below 2.2e-4 and 3.5e-4. Most of the inner variables past 1e-3 belong to
five models (HeatPump 290, LevelLinearMPC 188, LevelFlowRig 186, LevelMPC 93, DistillationColumn 73).

## The 38 models

Outcome as `om-check.py --beside scripts/om-beside` prints it at tolerance 1e-8; "differ" counts
variables past 1e-3 of their scale. Without `--beside` the two marked † are OM-COMPILE.

| Model | Outcome | Signals (differ) | Inner (differ) | Largest distance | Reading |
|---|---|---|---|---|---|
| AirSourceHeatPump | DIFFERS | 12 (1) | 1027 (62) | 0.0066 | tolerance: within OpenModelica's own spread |
| ApcTank | INSIDE | 3 (0) | 229 (11) | 0.00105 | one sample, just past the threshold; not examined further |
| BatchSequence | ok | 1 | 329 | 1.3e-4 | agrees |
| BuildingWaterSupply | ok | 3 | 142 | 0 | agrees |
| CoolingWaterLoop | INSIDE | 8 (0) | 369 (2) | 1 | direction of a flow that is zero |
| DistillationColumn | INSIDE | 6 (0) | 1566 (73) | 1 | 3 numerical zeros; 70 at 0.0012–0.0015, 2–5 samples: tolerance, not examined further |
| DistrictHeatingLine | ok | 8 | 650 | 7.6e-5 | agrees |
| FiltrationStation | INSIDE | 10 (0) | 1015 (1) | 1 | an off delay's memory set by fabelica at step changes; acts on nothing |
| FlowControlWithOverride | ok | 4 | 302 | 3.3e-6 | agrees |
| FlowMeasuringRun | ok | 4 | 302 | 4.7e-6 | agrees |
| GasTurbine | INSIDE | 10 (0) | 397 (1) | 0.022 | a difference of three large terms; within OpenModelica's own spread |
| HeatPump | DIFFERS | 10 (3) | 907 (290) | 0.43 | tolerance: within OpenModelica's own spread |
| HeaterTrip2oo3 | ok | 6 | 222 | 1.4e-6 | agrees |
| HotWaterStorage | INSIDE | 3 (0) | 149 (8) | 0.014 | one heat flow (8 names), 0.09 % apart: fabelica's tolerance on two bodies 0.1 K apart |
| HybridHeating | INSIDE | 19 (0) | 916 (29) | 0.80 | the PID's start value of PV (fabelica's defect, no effect here); 28 layer heat flows at 1–5 samples, not examined further |
| IdentTank | DIFFERS | 3 (1) | 233 (2) | 0.0038 | OpenModelica's `delay()` on a 5 s output grid; `--refine 10`: ok, 2e-7 |
| IdentTankTwin † | ok | 3 | 250 | 3.8e-6 | agrees, the noise too |
| LevelControl | ok | 3 | 261 | 9.7e-6 | agrees |
| LevelControlFeedforward | ok | 6 | 304 | 2.6e-5 | agrees |
| LevelControlNoisy † | INSIDE | 5 (0) | 272 (1) | 0.98 | the PID's start value of PV (fabelica's defect, no effect here) |
| LevelFlowRig | DIFFERS | 4 (2) | 438 (186) | 1 | fabelica chatters for 2.1 s where the level reaches the overflow |
| LevelLinearMPC | DIFFERS | 2 (2) | 593 (188) | 0.039 | fabelica's sampled controller sees the set point step a cycle late |
| LevelMPC | DIFFERS | 2 (1) | 508 (93) | 0.039 | the same |
| LevelMPCPlant | ok | 4 | 254 | 3.2e-4 | agrees |
| OilCooler | ok | 3 | 571 | 1.4e-4 | agrees |
| PressureReducingStation | ok | 3 | 147 | 1.2e-4 | agrees |
| ProductCooler | ok | 3 | 318 | 2.0e-4 | agrees |
| PumpDryRunProtection | ok | 7 | 254 | 7.6e-5 | agrees |
| RatioControl | ok | 3 | 177 | 1.2e-5 | agrees |
| RoomHeating | ok | 5 | 231 | 7.4e-5 | agrees |
| SemiBatchReactor | INSIDE | 8 (0) | 837 (50) | 1 | species that are exactly 0 in OpenModelica, 5e-9 in fabelica |
| SplitRangeTemperature | ok | 3 | 382 | 3.1e-6 | agrees |
| SteamBoiler | ok | 5 | 176 | 9.0e-5 | agrees |
| TankTransfer | INSIDE | 11 (0) | 467 (1) | 0.0013 | the enthalpy flow of a zero flow, one sample |
| TankWithPlc | ok | 6 | 282 | 8.6e-5 | agrees |
| TemperatureTransmitter | ok | 8 | 269 | 3.3e-9 | agrees |
| TemperedWaterStation | ok | 4 | 269 | 9.7e-5 | agrees |
| TwoPointTemperature | DIFFERS | 3 (1) | 253 (47) | 0.021 | fabelica's dead time reads back wrong values after each switching |

21 ok, 10 INSIDE, 7 DIFFERS; no model fails in fabelica, none fails to translate or to simulate in
OpenModelica. On the whole grid (point 6 of the method) signals are apart in five models only:
IdentTank (10–1290 s), LevelFlowRig (18.7–20.9 s), LevelMPC and LevelLinearMPC (102–245 s and
1302–1565 s) and TwoPointTemperature (three single points at 0.0011); in the other 33 no point of
any signal.

## The models whose signals differ

### LevelMPC, LevelLinearMPC: a set point step on a sample instant (fabelica's defect)

`LT201_PV` 1.33286 (fabelica) / 1.3466 at 150 s, 0.020 of its scale, 5 samples from 150 s; in
LevelLinearMPC `LT101_PV` 1.33291 / 1.34664 as well. The other tool's curve passes fabelica's value
2.000 s earlier: one cycle of the controller (`Ts = 2`). The set point comes from a
`Modelica.Blocks.Sources.TimeTable` that steps at 100 s and 1300 s, instants on which
`sample(0, 2)` of `Fabelica.Automation.Predictive.MPC` fires too. In OpenModelica the controller's
sample at 100 s works with the new set point (`lic201.Y` 100 % at 100 s); in fabelica with the old
one (`Y` stays 11.04 % until 102 s). Verified by running: with the table's steps moved to 101 s
and 1301 s both tools agree (largest distance 1.9e-4 and 3.7e-5). Inferred, from the language
specification's rule that everything at one event instant holds together: OpenModelica is right
and rumoca orders the two events. Any sampled block (`Automation.Sampled`, the MPCs) fed by a
source stepping on a multiple of its cycle is affected; the size is one cycle.

### TwoPointTemperature: the dead time after an event (fabelica's defect)

Signal `TT705_PV` 38.0308 / 38.0369 at 2250 s, 0.0016 of its scale (7 samples), which is inside
OpenModelica's own spread there (0.0026 between its two tolerances: a limit cycle). The finding is
behind it: `line705.Y`, the output of `Automation.Control.DeadTime` (T = 41.6 s, MSL's
`FixedDelay`, `delay()`), 41.968 / 41.890 at 270 s, 0.021 of its scale, 9 samples. Checked against
fabelica's own input: `Y(t)` departs from `U(t − 41.6)` by up to 0.22 K (of a span of 4 K) from 103
s to 122.5 s, with the error rising and falling like a parabola, and again after every switching
of the two-point controller; the median error is 8e-5 K. Those 20 s read back the stretch 61.4 …
81 s, the last solver step before the first switching event at 82 s, in which the input is a
straight line. OpenModelica's output stays within 0.004 K of its own delayed input. So rumoca's
delay history is interpolated wrongly across the long step that ends at an event. The switching
instants still agree to one output step (0.5 s) at 23 of 23 switchings. IdentTank's dead time, in a
run without events, is exact in fabelica. Verified by running; the cause inside rumoca is inferred.

### LevelFlowRig: chatter at a port's height (fabelica's defect)

`XLEVEL` 7.48322 / 7.55909 and `XFLOW` 3.16739 / 3.16721 at 19 s, one sample; 186 inner variables
at that sample. On a 0.05 s grid: from 18.75 s to 20.85 s, as the level of TANK 2 reaches its
overflow at 150 mm, fabelica's level goes 7.52, 7.47, 7.46, 7.46, 7.46, 7.32, 7.42, 7.50, 7.55 (every 0.25 s) and its port flow
jumps (0.199 kg/s at one point against 0.003–0.005), while OpenModelica's rises smoothly to 7.567
and stays. Largest departure 0.28 of 7.57 (3.7 %); before 18.7 s and after 20.9 s the tools agree.
Verified by running. It fits the event chatter at a vessel port already on record for rumoca (a
relation resting at numeric zero); that it is the same mechanism is inferred.

### IdentTank: OpenModelica's delay on a coarse output grid (OpenModelica's artefact)

`LT201_PV` 1.04925 / 1.04662 at 165 s, 0.0038 of its scale, 11 samples. It is the output of a
dead time of 2 s in a model with an Interval of 5 s. fabelica's value is `U(t − 2)` exactly
(1.049251 against the input 2 s earlier); OpenModelica's is the input about 11 s earlier, with
dassl, with a bounded step and with a fixed-step solver alike. On an output grid of 0.5 s or 0.05 s
OpenModelica gives 1.049251 too. With `om-check.py IdentTank.mo --refine 10` the model is ok
(largest distance 2e-7). Verified by running.

### HeatPump, AirSourceHeatPump: solver tolerance

HeatPump: `TDI103_PV` 14.7413 / 14.7394 (0.0051 of its scale), `TI101_PV` 9.97024 / 9.97115
(0.0037), `TDI101_PV` 9.87423 / 9.87568 (0.0035), all 20 samples; 290 inner variables, the worst
`e103.x[13]` (a vapour fraction near 0) 0.01672 / 0.01679. AirSourceHeatPump: `TDI103_PV` 3.60341 /
3.6031 (0.0049), 62 inner variables up to 0.0066. Absolute: one to two thousandths of a kelvin.
OpenModelica's own two runs differ by more on the same signals (0.0062, 0.0043, 0.0042; 0.010),
so fabelica is as near to the 1e-8 run as OpenModelica's own 1e-6 run, or nearer. On the whole grid, where the
start-up widens the scale, no point of these signals is apart. Verified by running; a modelling
difference is excluded to that precision.

## The models that differ inside only

- **LevelControlNoisy, HybridHeating: `x` of `Automation.Control.PIDController`** (0.9916 / −0.0084;
  6.997 / −7.845). `x` lags `PV − pv0`, and `pv0` is a parameter with `fixed = false` set by
  `initial equation pv0 = PV`. In OpenModelica `pv0` is PV at the start (1.0 m; 40.10 °C); in
  fabelica it is 0 in the one model and 54.94 in the other (worked out from `x`); in the other 13
  controllers of this class in the examples `x` agrees. With `Tv = 0`, as in every example, `x` acts on
  nothing. Verified by running a copy of LevelControlNoisy with `Tv = 5`: fabelica starts with
  `D` = 2000 % and the output at 100 % for two seconds, OpenModelica with `D` = 0 and the output at
  its start value 45.3 %; signals then differ by up to 0.62 of their scale. A defect on fabelica's
  side (rumoca takes PV before the initial equations are solved, inferred), latent in the examples.
- **FiltrationStation: `kf4_off.fell`** (`Automation.Logic.OffDelay`): fabelica sets it at 2 s and
  5 s, when the step chain moves on, although its input is 1 before and after; OpenModelica leaves
  it at −1e10 until the input falls at 45 s, from where both agree. The block's output is the same
  (verified). Inferred: rumoca evaluates `when not U` on a value of the event iteration that does
  not last. Beside it: OpenModelica at its default tolerance 1e-6 is itself 0.02 off its 1e-8 run
  in the signal `PI_BP1`; fabelica agrees with the tighter one.
- **HotWaterStorage**: the heat flow between water and wall (eight names for it), −124.35 / −124.46
  W at every sample, 0.09 %. The temperatures agree to 1e-4 K; the flow is 1200 W/K times a
  difference of 0.1 K. OpenModelica's own spread is 3e-5, so the 1e-4 K are fabelica's: inside its
  tolerance (3e-7 of the temperature). Inferred from the numbers, not examined further.
- **GasTurbine**: `sh804.Surplus` = Drive − Driven − Load, 0.00069 / 0.0000015 kW of terms of 290,
  190 and 100 kW that agree to 2e-6; OpenModelica's own spread on it is 0.013 of the scale.
- **DistillationColumn**: three numerical zeros (`inFlow[5]`, `s[5]`, `toI.dp` 4.6e-9 / −4.7e-38)
  and 70 variables of condenser and vessels at 0.0012–0.0015 for 2–5 samples (`c806.T_CW` 24.1480 /
  24.1474); OpenModelica's own spread 4e-4. Not examined further.
- **HybridHeating** (beside `tic.x`): 28 layer heat flows of the buffer tanks, 2–3 % of their scale
  at 1–5 of 20 samples (`t2.Qw[5]` −14.65 / −14.31), OpenModelica's own spread 0.5 %; all 19
  signals agree at all instants and on the whole grid. Not examined further.
- **SemiBatchReactor**: masses and fractions of species that are exactly 0 in OpenModelica and
  2e-6 kg, 5e-9 kg/kg in fabelica from 450 s (50 names).
- **CoolingWaterLoop**: `t795.vessel.inFlow[2]` and `s[2]`, the direction of a flow that is zero
  (−1.2e-5 / 3e-39).
- **ApcTank**: the overflow at one sample (850 s), 1.13394 / 1.13511 kg/s, 1.03e-3 against a
  threshold of 1e-3. Not examined further.
- **TankTransfer**: `t302.vessel.ports_H_flow[2]`, −0.005391 / −0.005384 W at one sample.

## What OpenModelica says of the library

Nothing of the library. By cause:

1. **`ModelicaRandom.h` not found (IdentTankTwin, LevelControlNoisy)**: the C compile of the
   generated code fails, `./om_includes.h:7:10: fatal error: 'ModelicaRandom.h' file not found`. The
   construct: the external C functions of `Modelica.Math.Random` behind `Modelica.Blocks.Noise`,
   whose header is in the MSL's `Resources/C-Sources`; `src-tauri/msl` brings no `Resources`, and
   the image has the compiled functions (`libModelicaExternalC`) but not this header. No change of
   the library: with a complete MSL the header is there. Verified with the prototypes supplied
   (`--beside scripts/om-beside`): both build, IdentTankTwin agrees to 3.8e-6 with its noise, so
   both tools draw the same random numbers.
2. **Two base classes fail a check on their own** (`checkAllModelsRecursive(Fabelica)`: 400 classes,
   398 pass): `Fabelica.Internal.Vessel` and `Fabelica.Internal.PartialReactingVessel`, "Constant
   Medium.singleState is used without having been given a value". They have a partial medium until
   a part redeclares it, and every use in the examples does. To pass alone, `Internal.Vessel` in
   `scripts/library.py` would need a default medium that is not partial; nothing depends on it.

What OpenModelica says without refusing, for use outside fabelica:

- **Start values that are not fixed** (37 of 38 models: "The initial conditions are not fully
  specified", "Assuming fixed start value for the following N variables": 2 in LevelControl, 54 in
  HybridHeating, 82 in HeatPump). The library's states carry `start = …` without `fixed = true`
  and without initial equations: the PID's `integral` and `x`, the drives' `Y`, `Rate`, the heat
  exchanger channels' `h[i]`, the refrigerant parts' `pr`, `h[i]`, `hS[i]`, a house's `T`, the
  vessels' volume and temperature. OpenModelica chooses to fix them, as rumoca does, so the results
  agree; another tool may choose otherwise. In `scripts/library.py`: `fixed = true` on each state's
  start (18 lines there have it, the rest not).
- **`unit = "%"`**: "Invalid unit expression '%'" in all 38; a notification, no effect.
- **Unit check** of `Refrigeration.SuperheatIndicator` and `SubcoolingIndicator`: `TSat =
  Medium.saturationTemperature(Measure.p*1e5) − 273.15` is called inconsistent (a pressure in bar
  times a bare number where Pa is expected); a warning, the value is right.
- "Alias variables with redundant start and/or conflicting nominal values" (31 models) and the
  note that the ModelicaServices at hand is not OpenModelica's own: no effect seen.

## What is verified and what is inferred

Verified by running: every row of the table; the distribution; OpenModelica's own spread (two full
runs); the whole-grid comparison of the signals; the library check; the two noise models with the
header; IdentTank on finer grids; the MPC models with the step moved off the sample instant; the
dead time against its own input in both tools; the level rig on a 0.05 s grid; the PID with a
derivative part.

Inferred: which tool is right where a set point steps on a sample instant (from the language
specification); the mechanisms inside rumoca behind the four defects; that HotWaterStorage's and
DistillationColumn's small inner differences are fabelica's solver tolerance; that the default run
of the final script would print 20 ok, 9 INSIDE, 7 DIFFERS, 2 OM-COMPILE (the full run without
`--beside` was made before a last change of the comparison, which treats one tool's largest number
and the other's infinity alike; after it LevelControlNoisy was run alone without `--beside`:
OM-COMPILE).

Limits of the check: 20 instants a run for the inner variables (a transient between two of them
is not seen there; the signals were compared on the whole grid for that); variables OpenModelica
keeps out of its result (constants, aliases) are not compared; no example places a SPICE block,
so the coupling to ngspice is not touched; OpenModelica leaves out a grid row now and then after
an event (5 of 67 000 rows, none at a sample instant); only the 38 examples' use of the library is
simulated, the other classes are checked for translating only.
