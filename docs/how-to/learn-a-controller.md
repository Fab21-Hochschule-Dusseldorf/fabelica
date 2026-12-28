# Train a learned controller

A learned controller corrects another controller's output by a small neural network whose weights fabelica trains on the diagram itself: the plant as it is drawn, run again and again in scenarios you give, each run judged by a cost you give. What comes out is an ordinary block of the diagram, its weights its parameters: it runs in Simulate and Real time, and the code export writes it as C, Structured Text or PLCopen XML like any other controller.

It is meant for what a controller designed by hand does not reach everywhere: a swing-up that should work from more start positions, a loop that should hold across a plant's spread of parameters. It does not replace a controller you understand: it corrects one, by at most what you allow.

In short:

1. **Place the block** in the diagram: a training trains a learned controller the diagram already has, a `Fabelica.Automation.Learned.MLPController` between a controller and what it drives. Without one the Learn tab has nothing to train and says so.
2. **Say what is good** in the bottom panel's **Learn** tab: a cost over the diagram's variables, limits, and the scenarios a candidate is tried in.
3. **Train**, watch the cost fall, **read the validation** against the baseline alone, and **Apply** the weights to the block.

## Place the block

Place **Fabelica.Automation.Learned.MLPController** between a controller and what it drives:

- **Baseline**: the controller's output, the one corrected;
- **Y**: what goes on in its place, `Baseline + Residual`, within YMin..YMax;
- **X[1] .. X[NIn]**: what the network sees, the observations, as many as its parameter NIn says. Give it what a PLC would have: measured values, set points, the baseline itself. A periodic quantity, an angle, is better seen as its sine and cosine.
- **Fault**: true for a cycle in which an observation is not a finite number, a broken sensor's NaN or an infinity. For that cycle there is no correction: Y is the baseline. The network starts again with the next good cycle. The exported code does the same; for a NaN it also raises its NAN signal for that cycle, the C in its error status, the Structured Text as NanSignal (see [Export a controller as code](export-code.md)); an infinity sets only Fault.

Its parameters:

- **NIn**, **H1**, **H2**: the observations, and the neurons of its two hidden layers (8 each to start with; more can learn more and take longer to train).
- **XMean**, **XScale**: each observation is seen as `(X - XMean)/XScale`; give each its middle and its spread, so that all come in at about -1 .. 1.
- **ResidualMax**: the largest correction, in Baseline's unit. Residual = ResidualMax tanh(the network's output): it never goes past it, whatever the weights.
- **Ts**: its cycle. It runs as a PLC task, every Ts.
- **W1, B1, W2, B2, W3, B3**: the weights, which the training sets. All at 0, the block passes its baseline as it is: the diagram runs as it did before.

## Say what is good

Open the bottom panel's **Learn** tab (View › Learn). It holds the training's task, which is kept with the diagram's project, in the fabelica.json beside it (save a new diagram first). Its link at the top leads here; every field's name says what it means when the pointer rests on it.

**Block** is the learned controller the training trains, one of the diagram's MLPControllers. Under it: how many observations and neurons it has, how many weights that makes, and whether they are trained (a training starts from them) or at 0 (the baseline alone).

The task's numbers:

| Field | What it says | Empty or new |
|---|---|---|
| Episode, s | How long a run lasts, from the diagram's StartTime. Long enough for what is to be learned to happen, not longer: a run's cost is paid on every one of them. | 10 |
| Step, s | How often the cost is sampled, in s. | the diagram's Interval |
| Scenarios | How many runs judge a candidate; its cost is their mean. With nothing drawn (below) one run, the scenarios would all be alike. | 4 |
| Validation | How many other scenarios, drawn by another seed, check the result against the baseline alone. | 8 |
| Generations | How many generations of candidates CMA-ES draws. | 100 |
| Population | Candidates in a generation. | 0: 4 + 3 ln of the number of weights |
| First step | How far the first candidates lie from the start, in units of the weights: 0.3 to 0.5 from weights at 0, less to go on from trained ones. | 0.5 |
| Seed | The random numbers' seed: the same seed, the same scenarios and the same training. | 0 |

Its lists, each row a line, **+ add** for another, **×** to take one away:

| List | A row | What it does |
|---|---|---|
| Cost | variable, target (empty: 0), weight (empty: 1) | A run costs the mean over its samples of each term's weight times (variable − target)². A variable is any of the diagram's, as a plot names it: `plant.Position`, `control.Energy`. One that is 1 when the goal is reached makes a good term with target 1: what it costs is the time it is not reached. |
| Limits | variable, min, max (empty: none), weight (empty: 100) | A sample past the limit costs its weight times the excess squared, and the run is marked as one that passed it. |
| Success at the end | variable, min, max | A run is a success when, at its end, each of these is within its range; the validation counts them. Without rows nothing is judged a success. |
| Start values drawn | state, min, max | A state's start value (a variable the model integrates, `plant.pivot.phi`), drawn for each scenario from min to max. A parameter that only sets a start value does not count here: give the state itself. |
| Parameters drawn | parameter, min, max | A parameter's value (`plant.AmplifierGain`), drawn for each scenario from min to max. |

A cost says what to optimize; it is not a safety limit. The block keeps its correction within ResidualMax and Y within YMin..YMax whatever it learned; what must never happen in the plant needs a protection of its own.

## Train

A diagram with [SPICE blocks](spice-in-modelica.md) cannot be trained yet: their circuits run with ngspice beside a run, not in a training's runs.

Click **Train**. fabelica compiles the diagram once, with the block's weights as inputs of the model, and makes a run session for each scenario on each core; each candidate's weights are set into them and the run started again, which costs a millisecond where compiling costs seconds. CMA-ES, an evolution strategy, draws the candidates of each generation around its mean, ranks them by their cost and moves the mean, its step and the shape of its distribution toward the better ones. It needs no gradient: saturation, friction, switching and events, which a plant is full of, do not stop it.

![The Learn tab after a short training of the inverted pendulum's correction: the task on the left (episode, scenarios, generations, the cost's terms), the cost by generation on the right, best so far and each generation's median falling; under it Apply to the diagram, the cost from 0.835 to 0.346 in the training's scenarios, and the validation in 8 scenarios of its own, learned against the baseline alone](../img/learn/1-trained.png)

The chart shows the best cost so far and each generation's median. While it trains, the Learn tab's label has a turning ring and the status bar says the generation; a click there lists what runs with **Show** and **Stop**, from any tab ([What runs](../reference/modes-and-panels.md#what-runs)). **Stop** ends the training at its next generation; what it found so far is checked and shown.

## Read the result and apply it

The result is run in the validation's scenarios, which the training never saw, and so is the baseline alone (the block's weights at 0). For each scenario the table gives both costs, whether the run was a success and whether it passed a limit. A learned controller that is better in the training's scenarios but not in the validation's has learned the scenarios, not the plant: more scenarios, or a smaller network.

**Apply to the diagram** writes the weights into the block's parameters; ⌘Z takes them back. Run the diagram, compare it with the baseline, and export the controller as with any other (see [Export a controller as code](export-code.md)): the network goes along as a function of plain arithmetic, its tanh written through exp.

## From the command line

`fabelica --mo-learn plant.mo` trains by the task of plant.mo's project (its fabelica.json, under `learn`, by the file's name), saying each generation on stderr, and prints the result as JSON; `--write` puts the weights into the file. The task in fabelica.json:

```json
{
  "learn": {
    "plant.mo": {
      "block": "learned",
      "episode": 12,
      "cost": [{ "variable": "BalanceActive", "target": 1, "weight": 1 }, { "variable": "Position", "weight": 1 }],
      "limits": [{ "variable": "Position", "min": -0.5, "max": 0.5, "weight": 100 }],
      "success": [{ "variable": "BalanceActive", "min": 0.5 }],
      "starts": [{ "name": "plant.pivot.phi", "min": 2.94, "max": 3.34 }],
      "parameters": [{ "name": "plant.AmplifierGain", "min": 6.75, "max": 8.25 }],
      "scenarios": 8, "validation": 16, "generations": 150, "seed": 1, "sigma": 0.3
    }
  }
}
```

## Prove it

A learned controller in a loop can be proven like any other ([Requirements](requirements.md#a-loop-that-is-not-linear-a-lyapunov-function)): `--mo-prove --induct` reads the network's arithmetic, finds the bound its correction stays within whatever it sees, and takes the correction as any value within that bound at every step, a disturbance. What is proven so holds for the weights it has and for any others whose correction stays within the same bound; what depends on what the network computes is not proven this way. The smaller ResidualMax, the likelier the proof: [LearnedDrainingTank](../examples/tanks-and-levels.md#learneddrainingtank) keeps its level band with a correction of 3 %, not with 4 %.

## Try it

The example [Inverted pendulum on a cart](../examples/mechanics.md#invertedpendulum) has a learned correction of its swing-up, trained this way. Opened from the start page it brings its task along: the Learn tab shows it, and Train trains it again (from its weights; remove them, W1 .. B3, in the block's Properties to start from the swing-up as designed).
