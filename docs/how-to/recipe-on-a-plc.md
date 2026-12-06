# Run a recipe against a PEA on a PLC

A recipe drawn and simulated in fabelica ([A recipe in the PEA's diagram](mtp.md#a-recipe-in-the-peas-diagram)) runs in the end on a process orchestration layer (POL), against a PEA whose logic runs on a PLC. This page goes the whole way with the example [DosingRecipe](../examples/pea.md#dosingrecipe): its logic onto the PLC, its plant in fabelica coupled to the PLC, its MTP and its recipe into the POL, which runs the recipe against the PLC: fill the tank to 1.2 m with batch 7, then drain it.

```
 POL  ── MTP (RecipeCtl.aml) + recipe (RecipeCtl.batchml.xml)
  │
  │ OPC UA: the attributes of RecipeCtl_PEA
  ▼
 PLC  ── RecipeCtl (the PEA's logic, exported as PLCopen XML) in a task of 0.5 s
  ▲
  │ OPC UA: LT101, PumpRuns in; V101, V102, Pump, PumpSpeed out
  │
 fabelica  ── the plant (tank, valves, pump) in Real time, the PLC's OPC UA client
```

## What it needs

- **fabelica**.
- **A PLC** programmable in IEC 61131-3 with an OPC UA server, whose IDE imports PLCopen XML. A soft PLC on the same PC (in a virtual machine) will do.
- **A POL** that reads an MTP and a recipe in BatchML, such as Recipol. Recipol as its repository has it needs the fixes its [issues 8 to 11](https://github.com/rwth-iat/Recipol/issues) describe for this recipe: a parameter's value that is no whole number (1.2 m), the parameter's source set to External, a command sent only once `CommandEn` enables it; fabelica's tests run with them.

## 1. The logic and the recipe as one model

1. Open **DosingRecipe** from the start page and save it in a folder of your own.
2. Select its logic and its recipe (shift-drag a box, shift-click the rest): the services Filling and Draining, the procedures Fill and Drain, the parameters TargetLevel, Slow, Batch and DrainLevel, the values FilledLevel, FillLevel, Level, BatchInTank and PumpRunning, the monitors LevelLimits and PumpSwitching, the active elements V101, V102 and P101, the lock view IS101, the logic slow101, notFill, notDrain, lshh101, fillDone and drainDone, and the recipe's Init, t0, fillStep, t1, drainStep, t2 and End.
3. Right-click one of them, **Create subsystem…**, and name the model `RecipeCtl`.

`RecipeCtl.mo` holds the PEA's logic and its recipe. Its connectors are what it exchanges with the plant: the level `lt101_PV` and the pump's run signal `pump_ACT_IsRunning` in, V101's position set point `V101_Pos`, V102's `V102_Ctrl` and the pump's run and speed `P101_FwdCtrl` and `P101_Rpm` out (a signal of the plant that feeds several of its blocks is one input). Open it with **Open class**; you may rename its connectors as the PLC's channels are named: `LT101`, `PumpRuns`, `V101`, `V102`, `Pump`, `PumpSpeed` in what follows.

The MTP and the recipe are exported from this one model: the IDs that tie the recipe's steps to the procedures and parameters are made of its name and its blocks' names.

## 2. Export it for the PLC

On RecipeCtl, **File › Export Code as PLCopen XML…**, its cycle 0.5 s (the blocks' `Ts`). The file holds RecipeCtl's function block and the PEA's frame, the program `RecipeCtl_PEA` ([Run its logic on a PLC](mtp.md#run-its-logic-on-a-plc)). The recipe is not in it: on the PLC the POL calls the procedures, and the export's message says so.

## 3. Onto the PLC

In the PLC's IDE:

1. **Import** `RecipeCtl.xml` into the application.
2. A **cyclic task** of 0.5 s that calls `RecipeCtl_PEA`.
3. The program's variables to the PLC's **OPC UA server**, read and written: the program carries the pragma `{attribute 'symbol' := 'readwrite'}`, so a symbol configuration with OPC UA in the application is enough.
4. **Build**, download and start it.

`RecipeCtl_notes.txt` beside the file lists what stays to do by hand. Here the plant's signals are not mapped to channels: fabelica writes `LT101` and `PumpRuns` and reads `V101`, `V102`, `Pump` and `PumpSpeed` over OPC UA, as the PLC's server names the program's variables.

## 4. Export the MTP and the recipe

On RecipeCtl:

1. **File › Export MTP…**: the endpoint the PLC's OPC UA server (`opc.tcp://<PLC>:4840`), the namespace and the node ids as the PLC's server names the frame's variables, for example `|var|<device>.Application.RecipeCtl_PEA.{instance}.{attribute}`. It writes `RecipeCtl.mtp` and `RecipeCtl.aml`, and says that the recipe is left out.
2. **File › Export BatchML…**: `RecipeCtl.batchml.xml`, the recipe: Fill as its first operation with TargetLevel 1.2 and Batch 7, Drain as its second, each by its procedure's ID in the MTP.

## 5. Couple the plant

The plant runs in fabelica, as the PLC's OPC UA client:

1. In the diagram you made the subsystem in, delete the subsystem's part (recipeCtl) and put the plant's signals in its place, connectors named as the frame's variables: `LT101` (a RealOutput from lt101.PV), `PumpRuns` (a BooleanOutput from pump_ACT.IsRunning), `V101` (a RealInput to v101_ACT.Value), `V102` (a BooleanInput to v102_ACT.Open), `Pump` (a BooleanInput to pump_ACT.Run), `PumpSpeed` (a RealInput to pump_ACT.LowSpeed). Save it as `RecipePlant.mo`.
2. **Couple to a PLC over OPC UA** as a client ([Couple to a PLC over OPC UA](opc-ua.md)): the PLC's endpoint, the node id of a signal `ns=<n>;s=|var|<device>.Application.RecipeCtl_PEA.{name}`.
3. Run it in **Real time**. The tank's level reaches the PLC, 0.3 m at the start.

## 6. Run the recipe

In the POL, load the MTP and the recipe and start it. In Recipol: put `RecipeCtl.aml` and `RecipeCtl.batchml.xml` into its `artifacts` folder, select both in its **File Manager**, **Inspect**, then **Sequential Function Chart** › **Execute Recipe**. Its **Execution Log** shows each step as the PEA answers.

## What you should see

The POL runs Fill and then Drain, as the recipe says, and the PLC's PEA answers as fabelica's did in the simulation of DosingRecipe:

| On the PLC | Filling | Draining |
|---|---|---|
| started by the POL | Starting (8), Execute (64): V101 opens | once Filling is reset: Starting, Execute; the pump runs, V102 opens |
| through | Completing (65536) at 1.2 m, Completed (131072) | Completing at 0.2 m, Completed |
| reset by the POL | Resetting (32768), Idle (16) | Resetting, Idle |

In the plant the feed valve is open for about 120 s, the level comes to rest at 1.22 m; the pump then runs about 165 s, and the level comes to rest at 0.19 m. On the PLC TargetLevel's VOut is 1.2 and BatchInTank shows 7: the recipe's values, which the POL wrote before it started Fill.

## When it does not run

- **The POL finds no nodes**: the MTP's endpoint, namespace or node ids are not the PLC's. Read one node with an OPC UA client to see how the PLC's server names them.
- **A step's procedure is not found**: the MTP and the recipe come from different models. Export both from RecipeCtl.
- **A service takes no command**: it starts in Operator. The services must be in Automatic with the source External (`ModeAtStart`), as a POL needs them; DosingRecipe's are.
- **The plant does not move**: the coupling's node ids, or the PLC's task does not run.
- **The recipe ran in fabelica instead**: Real time coupled as the server runs a diagram with a recipe as a PEA for a POL, the recipe left out; a run that is not served runs the recipe itself.

fabelica's test `scripts/mtp-e2e.py --pea opc.tcp://<PLC>:4840 --model RecipeCtl.mo --namespace URI --ids TEMPLATE --recipe RecipeCtl.batchml.xml --level 1.2` does steps 4 and 6 in one go once the PLC and the plant run, and checks what the PEA did.
