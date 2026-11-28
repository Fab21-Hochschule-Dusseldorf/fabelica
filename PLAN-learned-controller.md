# Learned controllers (issue #6): the plan

A sketch on branch `learned-controller`; nothing is built yet. It goes when the work is done: what
stays is in the manual and ARCHITECTURE.md.

## The goal

A controller learned on a diagram's plant, in nomosim, without Python. It is trained by a
derivative-free search on the compiled diagram and kept as an ordinary block whose weights are
parameters. It runs in Simulate and Real time, and the code export writes it as C, ST and PLCopen
like any other controller. The first case is the inverted pendulum's swing-up, learned as a bounded
correction to its energy swing-up.

## What is decided

- **Training in Rust, in nomosim**: on the command line first, a tab later. Python is in neither
  the training nor the controller's path.
- **The search is CMA-ES.** It needs no gradients, so it works through saturation, friction, mode
  switches and events, which our plants are full of. It has few settings, is reproducible by its
  seed, and runs its candidates in parallel. PPO comes only if CMA-ES fails on the pendulum.
- **The policy is a block of the Nomosim library** with its weights as parameters, as LinearMPC
  carries A, B and C. No code is generated per policy.
- **Neutral names only**: no maker's or product's name, no thesis.
- **Two hidden layers** (the user, 2026-11-28).
- **The task lives in the project's nomosim.json** (the user, 2026-11-28), beside the coupling
  and the snapshots, under the diagram's file name.
- **The cores do the work, not an AI accelerator.** The time goes into simulating the plant:
  rumoca integrates the equations and handles events on the CPU, one episode per core. The
  network is a few thousand multiplications per step, and CMA-ES's own arithmetic on some hundred
  weights is small. The GPU (Metal) and the Neural Engine speed up large batched matrix products,
  which this has none of. This Mac (an M5 Pro, 6 + 12 cores) runs about 16 episodes at once.

## Step 0: measure (first)

- What one pendulum episode costs (30 s in steps of 20 ms) when the diagram is compiled once and
  run again with other parameters, as identification does it (`ident.rs`: `compile_driven` once,
  `Model::simulate` per trial). Also per step, and on all cores at once.
- It decides the network's size, the population, the scenarios per candidate, and whether an
  episode is shortened (the swing-up alone takes about 10 s).
- The budget to expect: CMA-ES on about 150 weights, a population of about 20, a few hundred
  generations, 4 scenarios per candidate: 10 to 30 thousand episodes. At 0.5 s each on 8 cores
  that is 10 to 30 minutes; on this Mac's 18 cores about half that.

## Step 1: the block `Nomosim.Automation.Learned.MLPController`

- **Sampled** every Ts, as the code export's sampled blocks are.
- **Inputs**:
  - `X[NIn]`: the observations, whatever the diagram connects;
  - `Baseline`: the controller it corrects;
  - `Enable`: Boolean.
- **Outputs**: `Y`, and `Fault`.
- **Its law**: `Y = clamp(Baseline + clamp(net(normalized X), ±ResidualMax), YMin, YMax)`. With
  `Enable` false, or an input that is not finite, `Y = Baseline` and `Fault` is set.
- **The network**:
  - two hidden layers of tanh (sizes H1, H2) and a linear output;
  - parameters `W1[H1, NIn]`, `b1`, `W2[H2, H1]`, `b2`, `w3[H2]`, `b3`, and the
    normalization `XMean[NIn]`, `XScale[NIn]`;
  - tanh written through exp, its argument clamped: the code export has no tanh (`st.rs` maps exp,
    not tanh).
- **Made like the rest of the library**: written by `scripts/library.py`, with its page in the
  reference.
- **Its test**: the export's C and ST against the Modelica output over a whole trajectory,
  saturation and the fallback included, as the export tests compare now.
- **A cross-check, not shipped**: the earlier prototype's frozen actor, loaded as the block's
  parameters, must give the prototype's outputs. That actor is 7→32→32→1, a residual of ±2 V
  during the swing-up; its weights are kept as Modelica in the other session's backup.

## Step 2: the training, `src-tauri/src/learn.rs` and `nomosim --mo-learn`

- **What is learned**: the MLPController components that the task names. The observations, the
  baseline and the action are whatever the diagram connects to the block.
- **The task**, in the project's nomosim.json under the diagram's file name, as its snapshots are
  kept (read and written through `project_update`); the diagram itself stays plain Modelica:
  - the cost: expressions over the diagram's variables, integrated over the episode, each with a
    weight (the angle's error², the cart's travel², the voltage²);
  - the limits, as penalties and as hard measures: |Position| < 0.45 m, |Voltage| ≤ 10 V;
  - the episode: its StopTime;
  - the scenarios: start values and parameters drawn from ranges (InitialAngleOffset 0.05 to
    0.15 either way, friction ±20 %, the amplifier's gain ±10 %), with the training seeds apart
    from the validation seeds.
- **The search**: CMA-ES, either the crate `cmaes` (pure Rust, runs a population in parallel,
  brings nalgebra along) or a sep-CMA-ES of our own (diagonal: about 150 lines, and good for
  thousands of weights). This is decided after step 0.
- **A candidate**:
  - its weights are driven parameters, its scenarios run in parallel, its cost is their mean;
  - a run that fails (rumoca panics, or a step does not return) costs a large finite value and
    does not end the training.
- **What it gives**:
  - the best weights, written into the block's modifiers as identification's result is applied;
  - a report: the cost by generation, and the validation's measures against the baseline alone.
- **Its check**: a plant whose optimum is known. A first-order tank under a linear policy: the
  learned gain must land on the LQR gain worked out by hand, within a few percent.

## Step 3: the pendulum

- InvertedPendulum gets the learned residual on its swing-up, as a variant of the example or as
  a switch in it, trained by step 2 in nomosim.
- It is compared with the classical swing-up in the same scenarios:
  - both directions;
  - parameter errors;
  - the drive limited to 20 N.
- The manual's page gets the numbers and the limits.

## Step 4: the tab (later)

- Laid out as Identification: Signals → Task → Scenarios → Training (progress, stop, resume from
  the last generation) → Validation → the block's parameters.

## Not now

- PPO;
- a gym interface for Python;
- manifests and checksums;
- weights changed while the controller runs;
- a policy without a baseline.

## Risks

- **What an episode costs** (step 0).
- **Hundreds of driven parameters** through `compile_driven`. If that is slow, the weights become
  one array parameter.
- **The block's export**: tanh through exp, LREAL's range; checked on the PLC VM.
- **A learned controller is not a safe one.** The block clamps and falls back, and the cost
  penalizes the limits. The manual says what hardware needs: limits measured on the rig, and a
  stop that does not depend on the controller.

## Open questions

- The sizes to start with: H1 and H2 of 8 each (about 150 weights for 7 observations) or 16
  (about 400), after step 0. The prototype had two of 32 (about 1300).
- A diagram moved without its nomosim.json loses its task, though its weights stay: the task
  goes with the project, as the coupling does.
