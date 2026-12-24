# Check what a model is to do

A diagram can say what its plant and controllers are to do: *the level never above 1.9 m*, *the valve open within 5 s of its command*, *the level within 5 cm of its set point 5 min after a change*. Each such requirement is a block. Each run watches the blocks and gives each one a verdict. The command line turns the verdicts into an exit code, for a check in CI or for grading a submission.

![LevelControlRequirements after a run: its three requirement blocks, two orange (violated), one green (holds); Problems lists the two violations with their times](../img/requirements/verdicts.png)

## Put the blocks in the model

The blocks are in **Automation → Requirements**. They may stand anywhere in the model, inside a station's class too. Connect what they watch to their inputs. Write what each requires, in words, as its **description** in its properties: the verdicts quote it.

| Block | Requires |
|---|---|
| **Always** | Condition true while Active, from From on |
| **InRange** | U between Min and Max while Active, from From on |
| **Within** | after each Trigger (as it turns true), Response true within Time |
| **Settles** | from Time after each Trigger until the next, U within Tolerance of Reference |

- **Active** (Always, InRange): watched only while it is true. Left open it is true.
- **From** (Always, InRange): watched from this time on, so a start-up can be left out.
- **Trigger** (Within, Settles): left open it is true from the start, which is one Trigger at the start. Connect a set-point change, a command, a step's start to it.
- A Trigger that comes while Within still waits for a Response counts from the earlier one.

A condition of more than one signal goes through the logic blocks first: *the pump never on while the valve is shut* is an Always whose Condition is `not (pump and not valve)`.

## Run and read the verdicts

Each requirement gets one of three verdicts:

- **holds**: it was checked and never violated.
- **violated**, at a time: the first time it did not hold. For Within that is the deadline the Response missed.
- **not tested**: what it asks never came about: never Active from From on, no Trigger answered, no Trigger its Time before the end.

While the run goes on, each block's colour shows its verdict so far: grey not tested, green holds, orange violated. Its icon also shows the verdict as a word.

The **Log** says a violation as it comes:

```
requirement violated: settled at 900 s: The level within 5 cm of its set point 5 min after a set-point change (U = 1.563019, Reference = 1.5: more than Tolerance = 0.05 apart 300 s after the Trigger at 600 s)
```

At the end the Log gives each requirement's verdict and a count (`requirements: 1 hold, 2 violated, 0 not tested`). **Problems** lists each violated requirement as it comes, and its block gets a red mark: click the problem to select the block.

## Verify on the command line

```sh
fabelica --mo-run LevelControlRequirements.mo --verify
```

The JSON has `requirements`, each with its `inst`, `text` (the description), `verdict` and, where violated, `at` and `detail`. With `--verify` the exit code is 1 where a requirement is violated, or where the model has none. A requirement not tested does not fail it.

`--param` and `--set` vary the run: a parameter study, or a submission run against its plant, each with its verdicts. With `--replications`, each run lists its own under `runs`. See [Command line](../reference/command-line.md).

## Check them in a test file

A [test file](../reference/command-line.md#a-test-file) says which runs to make: each case its inputs and parameters. Its key `requirements` says what the verdicts should be, so the test file holds the scenarios and the model what must hold in them, and no case needs values worked out beforehand:

```json
{
  "tests": [
    { "name": "Set point step, as tuned", "points": 2, "model": "LevelControlRequirements.mo",
      "param": { "lic101.k": 150, "lic101.Ti": 400 },
      "requirements": "hold" },
    { "name": "Too fast: caught", "model": "LevelControlRequirements.mo",
      "requirements": { "reserve": "violated" } }
  ]
}
```

- `"hold"`: each requirement holds.
- `"not violated"`: none is violated; one not tested passes.
- An object: each named requirement's verdict, `holds`, `violated` or `not tested`.

Each verdict is one check in the case, in the **Tests** tab too, and `fabelica --mo-test tests.json` runs the same file.

## What a verdict is worth

The blocks are watched at the run's start and at the end of each of its steps (its Interval). A violation that comes and goes within one Interval is not seen. Watch a fast signal with a shorter Interval.

A verdict is evidence about the runs that were made, not a proof. *Holds* means it held in this run, with these inputs and parameters. Try the cases that matter: other set points, disturbances, parameters at their limits.

The example [Level control and its requirements](../examples/tanks-and-levels.md#levelcontrolrequirements) has three requirements. Two of them are violated until its controller is tuned. The example [Pump dry-run protection](../examples/sequences-and-interlocks.md#pumpdryrunprotection) has a Within and an Always on its trip: one holds, the other is not tested until the trip comes too late.
