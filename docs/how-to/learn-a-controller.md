# Train a learned controller

A learned controller corrects another controller's output by a small neural network whose weights nomosim trains on the diagram itself: the plant as it is drawn, run again and again in scenarios you give, each run judged by a cost you give. What comes out is an ordinary block of the diagram, its weights its parameters: it runs in Simulate and Real time, and the code export writes it as C, Structured Text or PLCopen XML like any other controller.

It is meant for what a controller designed by hand does not reach everywhere: a swing-up that should work from more start positions, a loop that should hold across a plant's spread of parameters. It does not replace a controller you understand: it corrects one, by at most what you allow.

## Place the block

Place **Nomosim.Automation.Learned.MLPController** between a controller and what it drives:

- **Baseline**: the controller's output, the one corrected;
- **Y**: what goes on in its place, `Baseline + Residual`, within YMin..YMax;
- **X[1] .. X[NIn]**: what the network sees, the observations, as many as its parameter NIn says. Give it what a PLC would have: measured values, set points, the baseline itself. A periodic quantity, an angle, is better seen as its sine and cosine.

Its parameters:

- **NIn**, **H1**, **H2**: the observations, and the neurons of its two hidden layers (8 each to start with; more can learn more and take longer to train).
- **XMean**, **XScale**: each observation is seen as `(X - XMean)/XScale`; give each its middle and its spread, so that all come in at about -1 .. 1.
- **ResidualMax**: the largest correction, in Baseline's unit. Residual = ResidualMax tanh(the network's output): it never goes past it, whatever the weights.
- **Ts**: its cycle. It runs as a PLC task, every Ts.
- **W1, B1, W2, B2, W3, B3**: the weights, which the training sets. All at 0, the block passes its baseline as it is: the diagram runs as it did before.

## Say what is good

Open the bottom panel's **Learn** tab. It holds the training's task, which is kept with the diagram's project, in the nomosim.json beside it (save a new diagram first).

- **Episode**: how long a run lasts, in s; **Step**: how often the cost is sampled (empty: the diagram's Interval).
- **Cost**: terms, each a variable of the diagram, a target and a weight. A run costs the mean over its samples of each term's weight times (variable - target)². A variable is any of the diagram's, `plant.Position`, `control.BalanceActive`; one that is 1 when the goal is reached makes a good term with target 1 (the time it is not reached).
- **Limits**: a variable that must stay within min..max. A sample past it costs its weight times the excess squared, and the run is marked as one that passed it.
- **Success at the end**: what makes a run a success at its end, for the report.
- **Start values drawn**, **Parameters drawn**: what differs between the scenarios, each drawn from min to max: a state's start value (by its name, `plant.pivot.phi`) and parameters (`plant.AmplifierGain`). A parameter that only sets a start value does not count here: give the state itself.
- **Scenarios**: how many runs judge a candidate (its cost is their mean); **Validation**: how many other scenarios, drawn by another seed, check the result.
- **Generations**, **Population** (0: as CMA-ES chooses, 4 + 3 ln of the number of weights), **First step** (how far the first candidates lie from the start, in units of the weights), **Seed**.

A cost says what to optimize; it is not a safety limit. The block keeps its correction within ResidualMax and Y within YMin..YMax whatever it learned; what must never happen in the plant needs a protection of its own.

## Train

A diagram with [SPICE blocks](spice-in-modelica.md) cannot be trained yet: their circuits run with ngspice beside a run, not in a training's runs.

Click **Train**. nomosim compiles the diagram once, with the block's weights as inputs of the model, and makes a run session for each scenario on each core; each candidate's weights are set into them and the run started again, which costs a millisecond where compiling costs seconds. CMA-ES, an evolution strategy, draws the candidates of each generation around its mean, ranks them by their cost and moves the mean, its step and the shape of its distribution toward the better ones. It needs no gradient: saturation, friction, switching and events, which a plant is full of, do not stop it.

![The Learn tab after a short training of the inverted pendulum's correction: the task on the left (episode, scenarios, generations, the cost's terms), the cost by generation on the right, best so far and each generation's median falling; under it Apply to the diagram, the cost from 0.835 to 0.346 in the training's scenarios, and the validation in 8 scenarios of its own, learned against the baseline alone](../img/learn/1-trained.png)

The chart shows the best cost so far and each generation's median. **Stop** ends the training at its next generation; what it found so far is checked and shown.

## Read the result and apply it

The result is run in the validation's scenarios, which the training never saw, and so is the baseline alone (the block's weights at 0). For each scenario the table gives both costs, whether the run was a success and whether it passed a limit. A learned controller that is better in the training's scenarios but not in the validation's has learned the scenarios, not the plant: more scenarios, or a smaller network.

**Apply to the diagram** writes the weights into the block's parameters; ⌘Z takes them back. Run the diagram, compare it with the baseline, and export the controller as with any other (see [Export a controller as code](export-code.md)): the network goes along as a function of plain arithmetic, its tanh written through exp.

## From the command line

`nomosim --mo-learn plant.mo` trains by the task of plant.mo's project (its nomosim.json, under `learn`, by the file's name), saying each generation on stderr, and prints the result as JSON; `--write` puts the weights into the file. The task in nomosim.json:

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

## Try it

The example [Inverted pendulum on a cart](../examples/mechanics.md#invertedpendulum) has a learned correction of its swing-up, trained this way. Opened from the start page it brings its task along: the Learn tab shows it, and Train trains it again (from its weights; remove them, W1 .. B3, in the block's Properties to start from the swing-up as designed).
