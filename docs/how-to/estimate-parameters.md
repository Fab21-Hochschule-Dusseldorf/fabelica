# Estimate a diagram's parameters from measured data

Sketch the plant as a diagram whose structure is right but some of whose parameters are not known, a valve's Kvs, a heat transfer coefficient, a measurement's dead time, and let fabelica find them from a test on the plant. The diagram is the model: fabelica simulates it with the test's inputs and moves the unknown parameters until its outputs agree best with the measured ones.

![IdentTank's diagram with ≈ on its two valves and on the measurement's dead time; the feed valve's Properties with Kvs marked ≈, estimated between 5 and 80](../img/identify/01-marked.png)

## Mark what is not known

Select a part and click **≈** beside a parameter in its Properties. Its value now is where the estimate starts; below it, the bounds it is estimated between (a factor of four either way to begin with, a dead time from 0). The part shows ≈ in the diagram. Click ≈ again to hold the parameter at its value.

The marks are kept in the part's annotation, `__fabelica(estimate(Kvs(min = 5, max = 80)))`, which other Modelica tools pass over: the diagram simulates everywhere as before.

## Bring the measured data

Open the bottom panel's **Identification** tab.

- **Load CSV…**: a file with a header of names and a row per sample. The time column is named `time` (or `t`, `Zeit`), else it is the first; the others are named as the diagram's input and output connectors. Commas, semicolons (then also decimal commas) or tabs separate them.
- **This run**: this window's last run, its signals as the data.
- **Save this run as CSV…**: a run as a file, the data for another diagram. A twin of the plant, a copy of the diagram with the true parameters, gives data to try the estimate on.

Under **Signals and columns** each of the diagram's inputs (u) and outputs (y) gets its column, those of the same name by themselves. An input without a column stays at its start value; an output without one is not compared.

The test should move the plant: steps of the inputs, each held long enough for the outputs to settle, or a sequence of them. What the data does not show, the estimate cannot find.

## Fit

Tick **at rest at the first sample** if the plant was in its steady state when the test began and the diagram's start values do not say where it was: the model then starts in its steady state at the first sample's inputs. Else it starts from its start values, as in the examples. Then click **Fit**.

![The Identification tab after the fit: v201.Kvs 17.00, v202.Kvs 22.01 and d201.T 8.13 s with their 95 % intervals; the fit of the level 99.6 %, the measured level and the model's before and after over the test](../img/identify/02-fitted.png)

fabelica simulates the diagram with the data's inputs, a run for each guess, and moves the marked parameters between their bounds until its outputs agree best (least squares, Levenberg–Marquardt; each output weighed by its spread). A dead time first: a coarse grid over its bounds, the others fitted a little at each of its points, else a time constant would stand in for it. The runs go on all cores. A small model takes seconds, the examples' tank under a minute; what it is doing shows beside the button.

The result:

- each parameter, where it started, its estimate and its 95 % interval (*at its bound*: it went to one, the bounds may be too narrow or the data cannot tell it; *at a sample's time*: a dead time as short as the data can tell; *not determined*: the data cannot tell it apart from another parameter);
- for each output, how well the model agrees with the data before and after, in % (100 %: exactly; 0 %: no better than the data's mean), and the measured output with the model's before (dashed) and after over the test.

**Apply to the diagram** writes the estimates into the parts' parameters; ⌘Z takes them back. Once the diagram is edited after the fit, the estimates are of the diagram as it was: Apply is off until the next fit.

## Try it with the examples

1. Open the example **A tank that produces measured data**, IdentTankTwin, choose **Simulate** and run it: its feed valve is stepped 15, 25, 10 and 20 %, its level measured 8 s late and with 1 mm of noise.
2. In the **Identification** tab, **Save this run as CSV…**.
3. Open the example **A tank whose parameters are estimated**, IdentTank: the same tank, its valves' Kvs at 20 and its measurement's dead time at 2 s, all three marked ≈.
4. **Load CSV…** the file, then **Fit**.

It comes to the twin's 17, 22 and 8 s (17.00, 22.01 and 8.1 s), the fit from −11 % to 99.6 %.

## A test measured on a real plant

The example **A laboratory rig for flow and level**, LevelFlowRig, comes with a step test measured on such a rig, [LevelFlowRig-flow-steps.csv](../examples/LevelFlowRig-flow-steps.csv){ download="LevelFlowRig-flow-steps.csv" }: the pump's voltage `VIN` stepped between 1.3 and 5.8 V every 3 s, the flow sensor's voltage `XFLOW` every 10 ms, 26 s of it.

1. Open the example. Its drive's gain (`drive`), its dead time (`dead`) and its lag (`lag`) are marked ≈.
2. In the **Identification** tab, **Load CSV…** the file. `VIN` and `XFLOW` find their columns by themselves; leave **at rest at the first sample** off, the pump stands at the test's start as the diagram's does.
3. **Fit**. It takes a minute or two.

It comes to a gain of 1.10, a dead time of 0.16 s and a lag of 0.20 s, each within a few thousandths, and the fit goes from 71 % to 90 %. The gain says that the rig of the step test ran a tenth higher than the one the example's curve was measured on.

Three things make this fit work, and they are what a real plant asks for more often than a twin does:

- **The actuator's curve comes first.** The pump's flow over its voltage is not a line, and below 3 V it does not run at all. The diagram has that curve as a table, measured point by point at rest. Without it the estimate would have to explain a bent characteristic with a gain and two times, and could not.
- **Hysteresis decides which data is of use.** The motor starts beyond 3.7 V and then runs on down to 3.05 V. A voltage between the two gives one flow or none, depending on where it came from: the test's 3.29 V finds the pump running. The diagram's limit switch follows that; a curve alone would not. Measure such a curve from one side only, each point approached from full speed, as this one was.
- **The test begins where the diagram does.** The file starts with the pump standing. A record that begins in the middle of a movement compares the diagram's start with something else for its first seconds.

What stays is in the residuals: the pump takes longer to stop than to start, and the diagram has one lag for both. No values of the three parameters make up for that; it would take another part.

The same diagram is ready for a test of the level. Mark V2's **Kvs** and the measuring tank's **Volume** ≈, and bring a CSV with `VIN`, `V2_POS` and `XLEVEL`: the tank filled with V2 shut tells the volume (its cross-section), its draining with V2 open the Kvs. With the flow test alone the two cannot be told, and are best left unmarked: an estimate the data says nothing about wanders to a bound, and takes the others' intervals with it.

## What to look at

- **A dead time is known to a sample's time.** An input's change takes effect at the sample that first shows it (exact for a run of fabelica, a source's step as an input set by hand during the run; up to a sample late for a logger's), and a dead time is never estimated below one sample.
- **Large intervals**: two parameters that act alike (a valve's Kvs and the pressure in front of it) cannot both be told from the data. Hold one of them.
- **Noise** widens the intervals but does not shift the estimates; a test that moves the plant little against its noise tells little.
- **A wrong structure** shows as a fit that stays well below 100 % and residuals with a pattern: no parameter values make up for a part the plant has and the diagram lacks.
