# rumoca and fabelica's fork

fabelica does not simulate Modelica itself. It hands every diagram to **rumoca**, an open-source Modelica compiler and simulator written in Rust by the CogniPilot project, under the Apache-2.0 license. rumoca parses Modelica, compiles a model into a DAE, lowers it to machine code and integrates it; fabelica uses it as a library, in the same process, through its stepping sessions (see [How a diagram runs](how-a-diagram-runs.md)).

rumoca is young and in active development; its own README warns of bugs and rough edges. A process plant built on Modelica.Fluid and Modelica.Media exercises corners of Modelica that few other models reach: media packages redeclared through several levels, functions with loops and records, volumes whose states are chosen by the medium. fabelica therefore builds against a **fork** of rumoca, `github.com/mprotogerakis/rumoca`, branch `nomosim`.

## Why a fork

fabelica needs what rumoca does not yet do, now: water and steam after IF97, gases and moist air, volumes that initialize, a linearization with exact derivatives. Each fix that gets a model of the Standard Library running is a change to rumoca's compiler or solver, and fabelica cannot wait for each to be released.

The fork stays close to upstream: it is rumoca's `main` as of 2 December 2026 (commit `e3a4babb`, past upstream's version 0.11.0) with 66 commits of its own. fabelica names rumoca by its release tag and redirects every rumoca crate to the fork's branch with a `[patch]` in `src-tauri/Cargo.toml`. The fork's commits name, as a rule, the Standard Library model or the rule of the Modelica Language Specification they are about, and what failed before; fabelica's own tests (`msl_media_and_solvers_compute`, among others) run models that need them.

## What it fixed

### Standard Library media

Modelica.Media is written for tools that accept its habits; rumoca was stricter, or wrong.

- **Functions as the media library writes them.** IF97's `boilingcurve_p` returns a record with one field unset on one branch, MoistAir and Brent's solver assign some values only on the paths that use them, `Modelica.Utilities.Streams.error` is called as a statement, and Brent's `solveOneNonlinearEquation` loops with `while` without a bound known at translation. The fork accepts these as a second attempt when the strict one fails: an unassigned value starts from zero, the error call is an `assert(false, …)`, the loop runs at most 10,000 passes. With this, IF97 water and steam compute, as in the Standard Library's DrumBoiler.
- **Names in their own scope.** A loop or comprehension variable shadows a function's local of the same name (IF97's `cond_dTp`). A dimension, a package constant's binding and a call spelled through a medium package resolve where they are written, not in the component that happens to reach them: the column's cooling water (water, one substance) no longer takes the size of the column's own five-substance mixture.
- **One medium function per medium.** Two classes, each with its own default medium, compiled into one model shared one medium function: a gas machine computed its density with the liquid's function, 1000 instead of 1.16 kg/m³, and said nothing. The fork resolves a medium function per component, and per owner when one declaration is reached through two.
- **Arrays and text.** A `fill` of an array keeps the array's axes (trace substances), a one-element array equation in a loop keeps its row (moist air has one), a text lookup in an initial algorithm is done at translation (the trace substance sensor), and a text field of a gas's data record is carried along without being evaluated as a number.

### Initialization of volumes

A Modelica.Fluid volume works best with the states its medium prefers, pressure and temperature or enthalpy, chosen by rumoca's state selection. When that selection fails, the volume keeps its mass and internal energy as states, starting at zero, where its specific energy U/m is undefined, and the run fails before its first step. Several fixes make that selection, and the initialization after it, hold:

- the selection differentiates through `smooth(0, if …)` and `min`/`max`, as the gas and moist-air media use them;
- a trial step or a trial guess stays inside the domain of the medium's functions, so an IF97 range assertion no longer vetoes the selection (a reboiler starting subcooled);
- a discrete value that a constant defines is read as that constant, which fixes the equations a closed volume selects for its ports;
- a volume reads the `inner` System's settings, not the class defaults, when those settings decide its initial equations;
- a pipe's initial equations over its array of elements compile;
- a torn block whose residual is down to the rounding of its terms counts as converged (steam in steady state balances energy flows of megawatts to a few watts);
- an initial Newton step from a start without flow stays within a bound, damped where it would not, and the initial residual is computed with the algebraic variables settled to the square of their tolerance.

With these, steam and gas volumes initialize, the Standard Library's CO₂ room runs, and its HeatingSystem initializes and runs on the implicit solver.

One more commit belongs here in effect: the implicit BDF solver depends on corrections in a maintenance fork of Diffsol, which rumoca applied only to builds inside its own workspace. An application that uses rumoca as a git dependency, as fabelica does, got the uncorrected Diffsol, and BDF runs stopped with a "sampler state … disagreement". The fork makes the corrected Diffsol a direct dependency.

### Diagnostics that name what is wrong

An unbalanced model used to report only its counts of equations and unknowns. It now names the unknowns left without an equation, or the equations left over, at most eight, each with its place in the source; an input of a part that is neither connected nor given a value is named as such, `` `col.RefluxSpeed` is an input of `col` with no connection and no binding``. A failure of the compiler's own bookkeeping says that it is a defect of rumoca, not of the model, and names the part of the model it was building. In fabelica these messages appear in the Check and mark the parts they name.

### Results that were wrong without a word

Two errors gave a run that looked right and was not. fabelica's regression corpus found the first: one build ran the same example with one of two results.

- **Two gases, each its own data.** Two media of one base package in one model, air (`DryAirNasa`) beside methane (`SingleGases.CH4`), both read one gas's molar mass and gas constant, which of the two changing from run to run: the compiler looked a record constant's member up by the record's declaration, which the two share. Each component reads its own package's record now.
- **A condition of time at a sample's instant.** `b = time > 6` beside `when sample(0, 2)` became true at 8, the next tick, not at 6: the condition's time event and the tick were handled as one event at the instant itself, where `6 > 6` is false, and nothing looked at the condition again. It is read just past the instant now, after the tick's own work.

Four more were found by comparing the examples with another tool ([Checked against OpenModelica](openmodelica.md)); each ran, and was off at an event:

- **A step on a controller's sample instant.** `when sample(0, 2) then y = u` beside a source that steps `u` at 4 s took the old `u` at 4 and the new one at 6: a model predictive controller answered a set point's step one cycle late where the step fell on its cycle. In the event of a tick the equations no clock owns settle first now.
- **A dead time behind a switching controller.** `delay()` read the last solver step before each switching event off a curve bent to the slope after the event: a dead time's output was off by up to 5 % of its span for as long as that step. An event leaves a kink in the delay's history now, which the interpolation does not cross.
- **An initial equation that reads what `when initial()` sets.** `parameter Real p0(fixed = false); initial equation p0 = v;` with `v` read through a block that samples its input at the start: `p0` kept the value from before that block's `when initial()` ran. The initial equations are solved again where the initial event moved what they read. A PID controller's derivative part started with a kick from it.
- **An event inside a step.** A level that reaches an overflow's edge chattered for two seconds on the explicit solver: the step's later stages lay past the edge while its relation was still held, the tank drained there within milliseconds and the step came back below the edge, so neither of its ends showed the crossing. A step whose stage lies past a root surface its end does not reach is now taken again, shorter, until it ends past the surface and the event is found. The implicit solver found the event, but kept the Jacobian of the edge itself, where the overflow does not flow yet, and the level rose 1.7 mm past it: it takes its Jacobian once more at the first point after an event's restart now.

### Initialization that does not depend on order

Upstream now expands each `extends` clause where it stands, as MLS 7.1 says, which puts a model's components in another order. Three examples then started differently, or not at all, though their equations were the same: the initialization depended on the order.

- **One loop, two views.** The initial projection checks its result against the whole system, but solved the rows it touched on a smaller view without the start the whole view uses. A loop with two solutions settled on one in one view and on the other in the other: a controller's measured value started at 40 instead of 33.3. The smaller view starts from the same values now.
- **A block singular at its start.** A pump that holds no volume, at zero flow, leaves its enthalpy undetermined: at that start point the block's Jacobian is singular. In the old order the flow was 4e-22, in the new one exactly 0, and the start stopped. The initial Newton steps through such a block on its least-squares tangent now, its residual still checked; a run itself still stops at a singular block.
- **A redeclared medium's constants.** A component that redeclares its medium had the medium's constants overwritten by the default package of the declaration: moist air's number of trace substances came out 0 instead of 1, and the model was refused as unbalanced. The component's own redeclaration is kept.

### Linearization and trim

Two commits give rumoca the [linearization](linearization.md) fabelica's linear analysis rests on: `linearize_dae`, the matrices A, B, C and D at an operating point between named inputs and outputs, each column one forward pass of automatic differentiation through the full algebraic solution; and `trim_dae`, the search for a steady state by Newton and Levenberg–Marquardt steps on that exact Jacobian.

### What released libraries write

Running the examples of fifteen libraries from GitHub showed that the first thing to stop most of them was not a missing construct but a check that refuses what the library writes and other Modelica tools accept. The fork accepts these, with a warning where one is due:

- A directory without a `package.mo` inside a package is no part of the package (MLS 13.4.1); it refused the whole library.
- A file that does not parse refuses the models that reach it, not every model of its library.
- `annotation(Evaluate = true)` on something that is no parameter or constant (a component, a class, an extends clause) has no effect, as the specification gives it none there.
- `parameter input` on a component is taken as a parameter.
- An `impure function` written in Modelica is accepted, as MLS 12.3 permits; what it asks of an impure call is still checked.
- An index into an array of size 0 in a branch a parameter rules out is not checked.
- An `outer` component declared with a partial class refers to its `inner`, whose class is concrete (MLS 5.4); a library declares the outer with the partial base all its fluids extend.

Upstream refuses these on purpose, and some of its tests say so: they fail on the fork. Behind the first refusal most libraries meet a second limit; [the libraries a diagram can use](../how-to/modelica-libraries.md) says what to expect.

## How upstream relates

The fork sends no pull requests. What it found is reported to rumoca as issues, each with a model that shows it:

| Issue | Subject | Status |
|---|---|---|
| [#684](https://github.com/CogniPilot/rumoca/issues/684) | A class redeclaration loses its own modification, silently | closed: fixed upstream |
| [#685](https://github.com/CogniPilot/rumoca/issues/685) | A loop or comprehension iterator that shadows a function local | closed as completed |
| [#686](https://github.com/CogniPilot/rumoca/issues/686) | IF97 water stops at run time: "`bpro__cv` is used without a value" | open |
| [#687](https://github.com/CogniPilot/rumoca/issues/687) | `Streams.error()` as a statement and an unbounded `while` | closed: fixed upstream in #755 |
| [#688](https://github.com/CogniPilot/rumoca/issues/688) | `SimulationSession::get(name)` builds every value for each call | closed: fixed upstream in #672 |
| [#695](https://github.com/CogniPilot/rumoca/issues/695)–[#699](https://github.com/CogniPilot/rumoca/issues/699), [#712](https://github.com/CogniPilot/rumoca/issues/712)–[#716](https://github.com/CogniPilot/rumoca/issues/716), [#745](https://github.com/CogniPilot/rumoca/issues/745) | delay, state selection, media constants and functions, array equations, `fill`, R134a, a Cranelift miscompile on AArch64, a regression of `m*der(h[i])` | closed: fixed upstream, each in its own way |
| [#719](https://github.com/CogniPilot/rumoca/issues/719) | A preferred state through `smooth` inside a function | closed: fixed upstream in #755 |
| [#751](https://github.com/CogniPilot/rumoca/issues/751) | Two packages extending one base read one constant record's members for both | closed: fixed upstream in #755 |
| [#752](https://github.com/CogniPilot/rumoca/issues/752) | A relation of time is switched late when a `sample` tick falls on its instant | open; fixed in the fork |
| [#753](https://github.com/CogniPilot/rumoca/issues/753) | A function-call equation without outputs is left out | open; `terminate` fixed in the fork |
| [#772](https://github.com/CogniPilot/rumoca/issues/772) | A modifier of `n` also sets a parameter `N` | open |
| [#773](https://github.com/CogniPilot/rumoca/issues/773) | A `FirstOrder` started in `SteadyState` beside a tank takes the tank's start temperature away | open; fixed in the fork |

A modification inside a class redeclaration, `redeclare model M = Base(a = 4)`, reaches its class now (#684). #688 is why fabelica reads all of a run's values once per step instead of asking for them one by one, which in the fork's base still computes all of them for every name.

Also open, in the fork as upstream: **a function called in an equation for its checks alone**, `check(x);` with no result, is left out without a word, and its assertions with it. The Standard Library's sources call `Modelica.Fluid.Utilities.checkBoundary` so: a boundary whose mass fractions do not sum to 1 runs as if they did. Write a check as an `assert` equation, or give the function a result and use it (`ok = check(x)`): these are evaluated. fabelica's check marks such an equation of a diagram's own text with a warning; one inside a library's class it does not see, which is why the Fabelica library's PressureBoundary checks its mass fractions itself. A `terminate(..)` went the same way and ends the run now ([#753](https://github.com/CogniPilot/rumoca/issues/753)): where the branch of an if-equation it stands in comes to hold, nested if-equations included, and at the run's start where it stands under no condition or its branch holds from the start. Only inside a for-equation it is still left out, and marked. The run's end says so: "ended by the model at 12 s" and the terminate's message; a model that ends at its start does not start, refused by that message.

What upstream fixes on its own reaches fabelica when the fork moves to a newer upstream. Until then, the fork is where fabelica's fixes to rumoca live, and its log (`git log e3a4babb..nomosim`) is the full list.
