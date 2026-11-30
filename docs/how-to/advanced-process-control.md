# Run an APC beside a PLC

An APC process is fabelica without its window, running a model predictive controller of a plant's full model beside the PLC that runs the plant. It reads the plant's measurements from the PLC by OPC UA, computes the moves of its manipulated variables, and writes them back: as set points of the PLC's controllers, or as positions. Why it is built that way is in [Advanced process control](../explanation/advanced-process-control.md).

## What it needs

- **The plant's model**: a diagram, as you would simulate it. Its manipulated variables (MVs) and measured disturbances (DVs) are inputs of it: the diagram's own inputs (`Fabelica.Interfaces.RealInput`), or open inputs of its parts (`v201.Position`, unconnected). Its controlled variables (CVs) are any of its variables (`LT201_PV`, `t201.level`).
- **The PLC's OPC UA server**, with a variable for each MV (what the APC writes), each CV and DV (what it reads), and, if the PLC watches it, a heartbeat and an enable switch.

## The APC file

An APC application is a JSON file beside the model, `plant.apc`. You write it yourself, in a text editor: fabelica runs it, but does not make it. The example [A tank for an APC](../examples/tanks-and-levels.md#apctank) comes with one, [ApcTank.apc](../examples/ApcTank.apc){ download="ApcTank.apc" }, to start from:

```json
{
  "model": "ApcTank.mo",
  "cycle": 2,
  "horizon": 60,
  "mvs": [{"name": "V201_POS", "node": "ns=2;s=V201_POS", "min": 0, "max": 100}],
  "cvs": [{"name": "LT201_PV", "node": "ns=2;s=LT201_PV", "setpoint": 1.5, "max": 1.75}],
  "dvs": [{"name": "V202_POS", "node": "ns=2;s=V202_POS"}],
  "plc": {"endpoint": "opc.tcp://localhost:4840/"},
  "server": 4850
}
```

It controls the level LT201_PV of the diagram ApcTank.mo beside it by the feed valve's position V201_POS, and measures the outlet valve's V202_POS, which it does not move. Its PLC is fabelica's own OPC UA server on this PC, for a [test against fabelica](#test-it-against-fabelica-first); for a real PLC, its endpoint and nodes are the PLC's, and it has a heartbeat and an enable switch: `"plc": {"endpoint": "opc.tcp://192.168.0.10:4840/", "heartbeat": "ns=4;s=APC.Heartbeat", "enable": "ns=4;s=APC.Enable"}`.

| Field | What it sets |
|---|---|
| **model**, **libraries** | the plant's diagram and the library folders it needs, beside the file (a library from GitHub as `github:owner/repository@version`, installed before) |
| **cycle** | how often it computes, in s |
| **horizon**, **moves**, **steps_per_move** | how far it predicts (s), in how many moves (3), of how many prediction steps each (10) |
| **mvs** | each manipulated variable: **name** (the model's input), **node** (where it writes it), **read** (where the PLC says what it applies; else **node**), **min**, **max** (0, 100), **move_weight** (0.5: its moves' cost, in parts of its range) |
| **cvs** | each controlled variable: **name** (the model's variable), **node** (where it is measured), **setpoint**, **min**, **max** (soft limits), **weight** (1) |
| **dvs** | each measured disturbance: **name** (the model's input), **node** |
| **limit_weight** | the cost of passing a CV's limit (1000) |
| **start** | where its model starts: `"model"`, the diagram's start values (the default), or `"trim"`, the steady state at what the plant has at the first cycle |
| **estimator**, **offset_filter** | how it estimates the plant's state: `"bias"`, the model stepped with what the plant got, the measurement less the model each CV's offset, of which it takes **offset_filter** a cycle (1: all of it; 0.2: a filtered offset). Kalman filters are to come |
| **prediction** | how it predicts: `"current"` (the default), by the model linearized where the plant is now, its drift there with the MVs held and each move's response; or `"trajectory"`, along its plan: the model simulated with last cycle's plan, linearized where each move starts, so that the prediction follows the plant's nonlinearity within the horizon too (a simulation and a linearization a move each cycle) |
| **deadline** | the part of a cycle its moves must be ready in (0.8): a later solution is not written, the PLC goes on with what it has |
| **plc** | **endpoint**; **heartbeat** (the node it counts up in each cycle); **enable** (a node the PLC sets while it takes the APC's moves; none: it writes); **sequence** (counted up once a cycle's moves are all written: the PLC takes a set as it changes); **quality** (1 for a cycle whose moves were written, 0 for one that was not: late, standby, failed); **user**, **password**, **secure** (signed and encrypted, Basic256Sha256) |
| **server** | the port of its own OPC UA server, its operator station's |
| **relinearize** | the PLC's LinearMPC given its model (below) |

## Run it

```
fabelica --apc plant.apc
```

It runs until stopped, and says what it does, a line a cycle: its state (on, standby), the moves it sent, what it could not read or write. Each cycle it:

1. steps its model with what the plant got, the MVs as the PLC applied them and the DVs as measured; the CVs as measured less the model's are their offsets;
2. linearizes the model there exactly, and predicts the CVs over the horizon by that linearization: their drift with the MVs held, and each move's response (or, `"prediction": "trajectory"`, simulates the model with its plan and linearizes it where each move starts);
3. finds the moves whose prediction stays nearest the set points, within the limits, with little movement;
4. writes the first moves, if it is on and they are ready by the deadline; then the set's number, its quality and its heartbeat.

On an industrial PC it runs as a service (systemd, a Windows service), started again if it stops.

## Operate it

In fabelica, open a diagram and the bottom panel's **APC** tab, enter the APC's server (`opc.tcp://<its PC's address>:4850/`, on the same PC `opc.tcp://localhost:4850/`) and **Connect**:

- its state: **on** (it writes), **standby** (it computes, the PLC has not enabled it), **off**;
- **On**: switches it on and off;
- each CV: measured, the model's, the offset, its set point and limits (to set), the prediction at the horizon, its trend;
- each MV: its value, the next move, its limits (to set), its trend.

**Start an APC file…** in the same tab runs an APC file as a process of this PC's, as `fabelica --apc` would, and connects to it once its server is up; its last lines are shown below the tables. **Stop the APC** ends it, and so does quitting fabelica.

A control system's HMI can do the same through the same server: the variables `State`, `On`, `Heartbeat`, `<CV>.PV`, `.Model`, `.Offset`, `.SP`, `.Min`, `.Max`, `.Predicted`, `<MV>.Value`, `.Next`, `.Min`, `.Max`, as `ns=2;s=<name>`.

## Test it against fabelica first

Before the real PLC, let fabelica be the plant. With the example:

1. Open the example **A tank for an APC**, ApcTank, and save it in a folder of your own as `ApcTank.mo`.
2. Put its APC file beside it: download [ApcTank.apc](../examples/ApcTank.apc){ download="ApcTank.apc" } into that folder, or save the file above there under that name.
3. Choose **Real time**, the OPC UA server coupling on port 4840, and click **Run**. The diagram's inputs and outputs are now variables of fabelica's server, `ns=2;s=V201_POS` and so on: the nodes of the APC file.
4. In the bottom panel's **APC** tab, click **Start an APC file…** and choose `ApcTank.apc`. The APC starts as a process of this PC's, connects to fabelica's server as to a PLC, and the tab connects to the APC's own server.

![The APC tab connected to the APC: its state on, the controlled variable LT201_PV at its set point of 1.5 m with its limit of 1.75 m and its trend, the manipulated variable V201_POS with its next move, the APC's last lines below](../img/apc/01-operator.png)

The APC opens the feed valve, brings the level from 1 m to its set point of 1.5 m and holds it there. Change the set point or the limit in the tab, or open the outlet valve V202_POS in the **Signals** tab, a disturbance the APC measures, and watch it. **Stop the APC** ends it.

For your own plant it is the same: your diagram, an APC file beside it with your diagram's inputs and outputs as nodes, `ns=2;s=<signal>`, and `"endpoint": "opc.tcp://localhost:4840/"` (on another PC, this one's address on its network, which the coupling's button shows). This is the APC's virtual commissioning; with the PLC in the loop (fabelica coupled to the PLC by PROFINET or OPC UA, the APC to the PLC), the PLC's program is tested with it.

## Give the PLC's LinearMPC its model

A [LinearMPC](model-predictive-control.md#a-linear-mpc) in the PLC holds its plant with a linear model; the APC can give it the model at the plant's present point every few minutes:

```json
"relinearize": {"every": 300, "change": 0.1, "mv": "V201_POS", "cv": "LT201_PV", "states": 1,
  "a": "ns=4;s=|var|PLC.App.Main.apc.A", "b": "…apc.B", "c": "…apc.C", "d": "…apc.D",
  "u0": "…apc.U0", "y0": "…apc.Y0", "f": "…apc.F", "version": "…apc.Version"}
```

Every **every** seconds, and whenever the MV has moved by **change** of its range since, it linearizes its model where the plant is, keeps the channel's states (those the MV moves and the CV sees) and writes A, B, C, D, the point U0 and Y0 and the drift F there (dx/dt: 0 at a steady state); then it counts **version** up. **states** must be the LinearMPC's number of states; a channel of another number is not written, and said.

Let the PLC take a model whole: write these nodes into variables of their own and copy them into the LinearMPC's parameters (its ModelVersion with them) when the version changes and the numbers are sound. A changed ModelVersion starts the LinearMPC's state again at its new point.

## What to look at

- **The model** need not be the plant's every detail, but where the plant's dynamics matter for the CVs it should have them: the APC predicts by it.
- **Its time a cycle**: a linearization of the model and a quadratic problem. A tank with its valves takes about 0.1 s; a model of hundreds of states, seconds. Give it a cycle it can keep.
- **Its writes are set points**: the PLC limits them and decides whether it takes them (enable). Without the heartbeat counting, the PLC goes back to its own set points.
