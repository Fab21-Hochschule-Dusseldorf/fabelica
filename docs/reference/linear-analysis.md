# Linear analysis

fabelica linearizes a Modelica diagram at an operating point: x' = A x + B u, y = C x + D u, between the diagram's analysis points and the inputs and outputs added in the panel. The derivatives are exact (rumoca's automatic differentiation, no finite differences). Open it from the bottom panel's **Linear analysis** tab (Modelica diagrams only), or **Linear analysis…** in the canvas' or a signal connection's context menu.

## Analysis points

An analysis point sits on a connection of an analog signal (a Real output to a Real input). Right-click the connection:

| Menu item | Badge | Kept in the file as | In the linearized model | Adds |
|---|---|---|---|---|
| Analysis point: Input perturbation (u) | u | `__fabelica(analysis = "in")` | the connection becomes `to = from + u` | an input, named `from → to` |
| Analysis point: Output measurement (y) | y | `__fabelica(analysis = "out")` | unchanged; `from` is measured | an output, named `from` |
| Analysis point: Loop transfer, opened here (L) | L, the line broken either side | `__fabelica(analysis = "loop")` | the connection becomes `to = u` (the loop opened); `from` is measured | an input `from → to (L)` and an output `from (L)` |
| Remove analysis point | | the annotation removed | | |

`from` is the signal's output end, `to` its input end. Choosing the ticked kind again removes it. The annotation is written into the `connect` statement's annotation, beside its `Line`:

```modelica
connect(k.y, p1.u) annotation(Line(points = {{10, 0}, {20, 0}}), __fabelica(analysis = "loop"));
```

A linearization refuses an analysis point on a connection that is not a Real signal from an output to an input, and on a Boolean signal.

## Inputs and outputs added in the panel

| Field | Takes | In the linearized model |
|---|---|---|
| + input (an open one) | a part's Real input that nothing connects (`v101.Position`), or one of the diagram's own Real inputs; both suggested as you type (a Boolean one is refused) | an open input: `inst.p = u`, u at the operating point's value of it, else its preset (the start value its class gives it), else 0; the diagram's own input: differentiated along as it is |
| + output (any variable) | any variable of the model (suggested: the last run's variables) | measured |

A linearization needs at least one input (a u or L point, or an added input) and one output (a y or L point, or an added output). Inputs come in this order: the analysis points (u and L, in the diagram's order), then the added inputs; outputs: the y and L points, then the added outputs. × removes an added one.

## Operating points

| Button (Linearize at) | Operating point | Label |
|---|---|---|
| the run's state now | the last values of the window's run (Simulate or Real time): drive the plant there in Real time, then linearize; disabled without a run | t = *t* s (to the millisecond) |
| its start | the model's start values, at the experiment's `StartTime` | `its start` |
| steady state | searched from the run's state now, else from its start: all derivatives 0, the inputs held (rumoca's `trim_dae`: Newton steps on the exact A, Levenberg–Marquardt where those fail, else pseudo-transient continuation from the start; it stops at max \|dx/dt\| ≤ 1e-10 or where no step lowers it) | steady state from t = *t* s (\|dx/dt\| ≤ *r*), or from its start; *r* where the search ended |
| one per snapshot | the snapshot's values (the diagram's snapshots, taken with the toolbar's Snapshot in a run) | *snapshot* · t = *t* s |

At every operating point the diagram's own inputs (its coupling signals) are at their values there, else at their start values; open inputs not added are at their presets. Forcing by hand in Real time is not part of the linearized model.

## How a linearization runs

1. The model with every loop closed: each u and L point as `to = from + u`, u = 0. If asked, the steady state is searched in it. It gives the operating point's values, how steady it is, and each L point's signal value `from`.
2. With at least one L point, the model again with those loops opened (`to = u`), each opened loop's u set to its signal's value from step 1, so the opened model sits at the same point. Every channel then comes from this model, also those of u, y and added inputs and outputs.

Without an L point, step 1 gives the matrices.

## Sign convention

A loop's transfer is L = −H, where H = ∂from/∂u is the channel from the L point's input to its output, with the loop opened there: negative feedback.

On a loop's own channel (from the L point's input to its output) the Bode, Step and Nyquist tabs draw L itself, as the margins are read: the Nyquist plot's −1 is the critical point, and the phase crosses −180° where the gain margin is read. Every other channel is drawn as it is, H.

## The operating points list

| Shows | Means |
|---|---|
| checkbox, color | shown in the charts (overlaid), in that color |
| label | where (see above) |
| *n* states · steady | the largest \|dx/dt\| at the point is at most 1e-9 |
| *n* states · not steady: \|dx/dt\| *v* (*state*) | the largest \|dx/dt\| and its state; in warning color above 1e-6 · max(1, max \|Aᵢⱼ\|) |
| *n* states at their start values | a snapshot's linearization: the states the snapshot did not set (hover: their names) |
| × | remove it |

The last 8 linearizations are kept. The Modes and Matrices tabs show the first one shown (else the first). The analysis is not saved with the diagram; opening another file clears it.

## Result tabs

Above the charts, the channel (`input → output`, by name: every operating point shows the same one); not on Modes and Matrices. **LinearMPC** beside it copies a LinearMPC of that channel, its model this linearization, to paste into a diagram (⌘V): see [A model predictive controller of the channel](../how-to/linear-analysis.md#a-model-predictive-controller-of-the-channel). At most 64 channels (input by input, each to every output); a note says how many there are beyond.

| Tab | Shows |
|---|---|
| Bode | magnitude in dB and phase in ° (continuous, no 360° jumps) over ω in rad/s, logarithmic; one curve per operating point; a loop's channel: a line `loop: gain margin … dB at … rad/s · phase margin …° at … rad/s · Ms …` per operating point (`∞` for a margin that does not exist, `(> 2: little robustness)` beside an Ms above 2), its gain crossover marked `0 dB` |
| Step | the response to a unit step of the input, Δy over t in s, a deviation from the operating point; the steady gain of the first operating point shown, where there is one |
| Nyquist | Im over Re of the channel; negative frequencies dashed (the mirror image); −1 marked; ● the lowest frequency; hover: the frequency in Hz and the value; drag: pan, wheel: zoom, double-click: fit |
| Poles & zeros | × every pole of the model, ○ the channel's zeros, per operating point in its color; hover: the value; left of the imaginary axis: stable |
| Modes | per mode (the slowest first): the pole (`re ± j im`), ω₀ in rad/s, f₀ in Hz, ζ, τ in s, the states that carry it with a bar for their participation; an unstable mode (Re > 0) in red |
| Matrices | A = ∂ẋ/∂x, B = ∂ẋ/∂u, C = ∂y/∂x, D = ∂y/∂u as tables with the states', inputs' and outputs' names; **copy as** MATLAB (ss), Python (control), Modelica (LinearSystems2) |

The side column's button folds it away (the charts get its room); **own window** puts the analysis into a window of its own (1180 × 760), which follows the diagram, its run and its snapshots. Closed, the analysis comes back to the panel; meanwhile the panel offers *Bring it forward*.

## Definitions

| Quantity | As computed |
|---|---|
| frequencies | 400, logarithmic, from the decade three below the slowest pole or zero (\|λ\|, \|z\|) to the decade three above the fastest; none: 10⁻³ … 10³ rad/s |
| H(jω) | C (jωI − A)⁻¹ B + D |
| step | exact for the linear model: x(k+1) = Φ x(k) + Γ from the matrix exponential of [A b; 0 0]·Δt (Padé, scaling and squaring); 400 points over 6 times the slowest mode's τ, else 20/ω₀ of the fastest, else 10 s |
| steady gain | Re H(jε), ε = 10⁻⁷ × the slowest nonzero ω₀ (none: 10⁻⁹), if \|H\| at ε and 10ε agree within 10⁻⁴; else none (the channel integrates) |
| zeros | the finite generalized eigenvalues of the channel's Rosenbrock pencil ([A b; c d], [I 0; 0 0]), \|z\| < 10¹⁰ |
| mode | an eigenvalue λ of A, a complex pair once (its upper half) |
| ω₀, f₀ | \|λ\|; ω₀ / 2π |
| ζ | −Re λ / \|λ\| (1: a real stable pole; negative: unstable; 0 at λ = 0) |
| τ | −1 / Re λ, for Re λ < 0; else none (`–`) |
| participation | \|vᵢ wᵢ\| of state i (right and left eigenvector), scaled to the largest = 1; those of 0.1 and more, at most 4 |
| phase margin | at the lowest ω where \|L\| crosses 1: ∠L + 180°, in (−180°, 180°] |
| gain margin | at the lowest ω where the phase of L crosses −180° + k·360°: −20 log₁₀ \|L\| in dB |
| Ms | max 1 / \|1 + L(jω)\| over the frequencies drawn |

Crossings are interpolated between two frequencies, linear in log ω (magnitude as ln \|L\|). Margins are given for a loop's own channel only, and not for one without effect.

## No effect at this point

A channel whose \|H(jω)\| is below 10⁻¹⁴ at every frequency drawn is not drawn. Bode and Step name its operating points instead: *… : no effect at this operating point (an actuator at its stop or end position, a limit reached): its response is 0.*

## Copy as

What **copy as** puts on the clipboard, for the first operating point shown: its label as a comment, the matrices with every number at full precision, the names as in the tables. Its shape, for two states, one input and one output:

MATLAB (ss):

```matlab
% <label>
A = [a11 a12; a21 a22];
B = [b11; b21];
C = [c11 c12];
D = [d11];
sys = ss(A, B, C, D, 'StateName', {'x1', 'x2'}, 'InputName', {'u1'}, 'OutputName', {'y1'});
```

Python (control):

```python
# <label>
import control
A = [[a11, a12], [a21, a22]]
B = [[b11], [b21]]
C = [[c11, c12]]
D = [[d11]]
sys = control.ss(A, B, C, D, states=['x1', 'x2'], inputs=['u1'], outputs=['y1'])
```

Modelica (LinearSystems2):

```modelica
// <label>
Modelica_LinearSystems2.StateSpace ss(
  A = [a11, a12; a21, a22],
  B = [b11; b21],
  C = [c11, c12],
  D = [d11],
  xNames = {"x1", "x2"}, uNames = {"u1"}, yNames = {"y1"});
```

An input's name is its analysis point's (`k.y → p1.u (L)`) or the name added; a B, C or D the model has no entries for is written as zeros of its size.

## Messages

| Message | Cause |
|---|---|
| no run to linearize: start one (Real time or Simulate) and drive it where you want it | *the run's state now* without a run |
| the analysis point on *a* – *b*: no Real signal from an output to an input there | an analysis point on another kind of connection |
| the analysis point on *a* – *b*: a Boolean signal is not linearized | an analysis point on a Boolean signal |
| no input to linearize from: an analysis point on a signal (u or L), or an open input added | no u or L point, no input added |
| no output to linearize to: an analysis point on a signal (y or L), or a variable added | no y or L point, no output added |
| 64 of its *m* channels shown | more than 64 channels (inputs × outputs) |
