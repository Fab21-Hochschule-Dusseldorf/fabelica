# Linearization

A process plant is nonlinear. A valve's flow grows with the square root of the pressure drop and with its characteristic, a tank's outflow depends on its level, a reaction's rate on its temperature through an exponential. The tools of control engineering (Bode diagrams, poles and zeros, gain and phase margins) apply to linear systems. Linearization connects the two: near one state of the plant, small deviations behave almost linearly, and the linear model describes how.

## A nonlinear plant, made linear

rumoca compiles a diagram into equations of the form ẋ = f(x, u), y = g(x, u): the states x, the inputs u, and the outputs y, which can be any variable of the model. At an operating point (x₀, u₀), each function is replaced by its tangent:

δẋ = A δx + B δu,  δy = C δx + D δu

where δ marks a deviation from the point and A, B, C, D are the matrices of partial derivatives: A = ∂f/∂x, B = ∂f/∂u, C = ∂g/∂x, D = ∂g/∂u. Everything the linear analysis shows follows from these four matrices: the Bode diagram is C (jωI − A)⁻¹ B + D, the poles are the eigenvalues of A, a step response is the linear model's answer to a unit step of one input.

The model is only as good as "small" is. A valve that opens from 50 % to 52 % behaves as its linear model says; one that opens from 5 % to 95 % passes through a different gain at every position.

## The operating point

Where to linearize matters as much as how. fabelica offers four points, and they answer different questions.

- **The run's state now.** In Real time the plant can be driven where you want it, by hand or by the PLC, and linearized there: the way a commissioning engineer would test a loop at the plant's actual condition.
- **A snapshot.** A state kept from a run earlier, the same idea at a moment chosen before.
- **The model's start.** The start values of the model, as it would begin a run.
- **The steady state.** All derivatives zero with the inputs held, searched from the run's state now or from the start. This is the classical operating point of control theory, and the one a controller is usually designed for.

The steady state is found by rumoca's trim: Newton steps on the exact matrix A, with Levenberg–Marquardt steps where A is singular or the Newton step does not reduce the derivatives. Where both stall, as at a start where drives still travel at their full rate and a tank fills towards its spill, it follows the plant instead: pseudo-transient continuation, implicit Euler steps that grow as the derivatives fall, so the search goes the way the plant would go and Newton finishes near the end. A is singular more often in a plant than in a textbook: a tank whose inflow and outflow balance at any level, or a drive at rest, has no unique steady state in that direction, and the damped step does not wander along it. The search stops when the largest |dx/dt| is below 10⁻¹⁰, or when no step reduces it further, and the result says how far it got. Not every plant has a steady state for the inputs given: a tank fed a fixed mass flow that nothing takes out has none.

A **point that is not steady** can still be linearized, and fabelica says so: *not steady*, with the largest |dx/dt| and the state it belongs to. At such a point the tangent has a constant term, f(x₀, u₀) ≠ 0, which the linear model drops. A, B, C and D then describe how small deviations evolve around a plant that is itself moving, and only for a short while. The poles still show the local dynamics; the step response and the steady gain assume a plant that would otherwise stay where it is, which this one does not.

A snapshot holds every variable's value, but only the states set the point; everything else follows from the equations. A state the snapshot has no value for (after the diagram changed, say) keeps its start value, and fabelica lists those. What was forced by hand in Real time is not part of the linearized model: it is built from the diagram as drawn. Open inputs keep their presets, unless they are added as inputs of the analysis, where they take their value at the operating point.

## Exact derivatives

The usual way to get A, B, C and D from a simulation model is by **finite differences**: perturb one state or input a little, evaluate the model again, and divide the change by the perturbation. It comes with forward or central differences, and it is the fallback wherever a model provides no derivatives of its own. Finite differences have two errors pulling in opposite directions. A large perturbation measures the curvature too; a small one loses digits to rounding, because two nearly equal numbers are subtracted. One size does not fit all states either, when a pressure in pascal and a level in metres sit side by side. And near a switch (a `min`, an `if`, a valve at its stop) a perturbation can cross it and report an average of both sides that neither side has.

fabelica's rumoca (its [fork](rumoca.md)) differentiates the model by **automatic differentiation** instead. Every operation of the compiled equations carries its derivative along with its value, in forward mode, one pass per state and per input; each pass gives a column of A and C, or of B and D. The results are exact up to rounding, whatever the scales. A model's algebraic variables are defined implicitly by its equations, as functions of the states and inputs; the derivatives go through the same algebraic solution the simulation uses, so an output deep inside an algebraic loop has its exact tangent too. At a switch, the derivative is that of the branch the operating point is on. Among the fork's tests, the matrices of a Standard Library tank draining through a valve agree with central differences to 10⁻⁶.

## Inputs, outputs and loops

The inputs and outputs of the linear model are chosen on the diagram, with **analysis points** on signal connections:

- **u, an input perturbation.** The connection becomes `to = from + u`: a small signal added where the signal arrives.
- **y, an output measurement.** The signal at the connection is an output of the linear model.
- **L, a loop opening.** The connection becomes `to = u`: the loop is cut there, and the signal that would have arrived is measured.

Open inputs of parts and any variable of the model can be added in the panel besides.

The operating point is always found with every loop closed, as the plant runs. Only then are the loops opened, and each opened connection is fed with the value its signal had at the point, so the plant stays where it was. The response from the opening's input to its own signal is the **loop transfer** L, taken with the sign of negative feedback (L = −∂from/∂u).

From L follow the loop's robustness measures. The **gain margin** is how much the loop gain could grow before the loop becomes unstable, read where the phase crosses −180°; the **phase margin** is how much phase lag it could take, read where |L| crosses 1. The **sensitivity** S = 1/(1 + L) says how much of a disturbance at that point remains with the loop closed; the **complementary sensitivity** T = L/(1 + L) = 1 − S says how much of a set point, or of measurement noise, passes through. Where |S| peaks, the loop amplifies disturbances instead of rejecting them. fabelica reports that peak, Ms: up to about 2 counts as robust, and it is also the reciprocal of the smallest distance of the Nyquist curve from the critical point −1. T is not shown on its own; a u point with both ends of its signal added as outputs gives both: the signal after the point responds as S, the one before it as −T.

## Why a moving drive linearizes to zero {#why-a-drive-can-linearize-to-nothing}

The Fabelica library's drives move a valve or a pump at a constant rate: a valve drive opens within TOpen and closes within TClose, a pump drive runs up within TUp. While a drive is moving, its position changes at that rate whatever its set point and wherever it is. The derivative of a constant is zero, so the exact linear model has no path through a drive that is moving at its limit, nor through one at its end position, nor through a valve at its stop. Its response is zero at every frequency, and fabelica says *no effect at this operating point* instead of drawing a flat line at −400 dB.

The drives with on/off commands (ValveDrive, ValveDriveOpenClose, ValveDrivePulse, PumpDrive and PumpDrivePulse) never pass a small signal through: their commands are Boolean, and Boolean signals are not linearized. Their positions are states that nothing changes, poles at zero that nothing excites. The positioner ValvePositioner is different: close to its set point it is a lag of 0.1 s and linearizes as one; only while it slews at its rate limit does it vanish from the linear model.

fabelica has no rule that counts a rate limit as a gain for the linearization. rumoca linearizes the equations as they are, and an exact derivative has no room for such a rule: at a rate limit, a small change of the set point indeed changes nothing at that instant. To see what the plant does around the drive, put the analysis point after it, on the connection from the drive's Y to the valve's Position, or linearize at a steady state, where a drive is at rest at its set point.

The same reason makes fabelica compute a channel's **steady gain** from its frequency response as ω goes to 0, not as D − C A⁻¹ B: a drive at rest is a zero eigenvalue of A, which makes A singular even where that drive has nothing to do with the channel.

## Modes and participation

The eigenvalues of A are the plant's **modes**: each real one a time constant, each complex pair an oscillation with its natural frequency and damping. Listed slowest first, they show what dominates the plant's response. In a model of a few hundred states, though, an eigenvalue alone does not say what in the plant it is.

The **participation** of the states answers that: for each mode, how much each state takes part in it, |vᵢ wᵢ| from the mode's right and left eigenvectors, scaled so the largest is 1. A slow mode carried by a tank's level and its temperature is that tank filling and warming; a fast, lightly damped one carried by a drive and a controller's integrator is the loop. fabelica lists for each mode the states that carry at least a tenth of the largest share, up to four.

Beside the modes, each channel from one input to one output has its **zeros**, the finite generalized eigenvalues of its Rosenbrock pencil, its frequency response, and its **step response**, computed exactly for the linear model with the matrix exponential rather than by a simulation.

## Limits

- The linear model holds for small deviations around its point. How small depends on the plant's nonlinearity there; overlaying several operating points shows how much the dynamics change between them.
- Discrete parts of the model, its Boolean signals, latches and `when` equations, are held as they are at the point. A switch that would flip for a larger deviation is invisible to the linear model.
- A model with more than 64 channels shows the first 64. The frequency responses solve a dense system per frequency, which is fine up to a few hundred states.
- The matrices can be copied for MATLAB, Python's `control` package or Modelica's LinearSystems2, for whatever fabelica does not show itself.
