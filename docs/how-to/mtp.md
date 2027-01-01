# Make a plant a process equipment assembly (MTP)

A process equipment assembly (PEA) after VDI/VDE/NAMUR 2658 offers its functions as services, which a process orchestration layer (POL) runs: it chooses a procedure, sets its parameters, starts it, and watches its state. What the POL needs to know of a PEA, its services, procedures, parameters and values and where to read and write them, is its Module Type Package (MTP), a file it imports. In fabelica a PEA is a diagram with the blocks of the library's [MTP](../reference/library.md#automationmtp) package; its MTP is exported from it. The example [DosingPEA](../examples/pea.md#dosingpea) is one.

## Build its services

From **Fabelica › Automation › MTP**:

| Block | What it is | Connect |
|---|---|---|
| Service | a service with its state machine: Idle, Starting, Execute, Completing, Completed, Pausing, Paused, Holding, Held, Stopping, Stopped, Aborting, Aborted, Resetting and the rest, a command taken as the state allows (CommandEn). A transient state (Starting, Stopping …) holds while `Busy` is 1, until the logic is through with it. `ProcParamApplyExt`, `ConfigParamApplyExt` (and `…Op`, `…Int`) apply all its synced parameters at once; `ReportValueFreeze` freezes its report values. Its texts, in the MTP's TextSet: `PositionTexts` (the logic's `PosTextID` 1, 2 … says where it is) and `Questions`, each with its answers after a bar, `"Vessel clean?|Yes|No"` (the logic asks by `InteractQuestionID`, the operator answers by `InteractAnswerID`) | its `Procedures[i]` to its procedures, `Configuration` to its configuration parameters, `Fault` to what aborts it (an interlock), `Busy` to what its transient states wait for |
| Procedure | one of a service's procedures; `Execute` while it runs, `Starting` for the cycle it starts; `Done` from its logic ends it if it is self-completing (`SelfCompleting`), else the POL's Complete does. `CommandInfo` tells the POL which commands its service would take with it | its `Service` to the service's `Procedures[i]`: i is its ProcedureID. Its `Parameters` to its parameters and values |
| AnaServParam, DIntServParam, BinServParam | a parameter the POL sets: `VReq` the request of its source in force (VExt), within Min..Max, which its Apply (ApplyExt) takes into the value in force, `VOut`, at once where `ApplyEn` allows; `Y` is VOut. Synced (`Sync`, at the start `Synced`), its operation mode is its service's and the service's applies apply it too | its `Owner` to a procedure's `Parameters` (a procedure parameter: applied in any state, the POL applies it before a Start or a Restart) or to a service's `Configuration` (a configuration parameter: applied not while the service is in a transient state, its ApplyEn 0 there) |
| AnaView, DIntView, BinView | a value the POL reads (V), from `U` | `U` to the value |
| AnaProcessValueOut, AnaReportValue | a procedure's process value, its report value; a report value frozen while its service's `ReportValueFreeze` is set and in Completed, Stopped and Aborted, which take it anew as they come | `U` to the value, `Owner` to its procedure's `Parameters` |
| AnaProcessValueIn, DIntProcessValueIn, BinProcessValueIn | a process value the POL gives a procedure (`V`, another PEA's value, with its quality `VQC`); its unit and scale the POL may configure (`UnitExt`, `SclMinExt`, `SclMaxExt`, taken by `Apply`) | `Y` to the logic, `Owner` to its procedure's `Parameters` |
| AnaMon | an AnaView with limits: alarm, warning and tolerance, high and low (`AHEn`, `AHLim` …); `VAHAct` … while `U` is beyond a limit enabled. The POL may set the limits (`VAHLim` …) | `U` to the value |
| DIntMon | an AnaMon for whole numbers: its value and limits integers | `U` to the value |
| BinMon | a BinView that tells a fluttering signal: `VFlutAct` once `U` changed more than `VFlutCnt` times, each within `VFlutTi` of the one before, until it has kept its value for `VFlutTi`. The POL may set both | `U` to the value |
| BinVlv, MonBinVlv | an on/off valve's operating and control side (sheet 3): `Ctrl` opens or closes it, from the POL in Operator (`OpenOp`, `CloseOp`) or the PEA's logic in Automatic (`OpenAut`, `CloseAut`); `Intl` 0 (Interlock) and `Prot` 0 (Protect, latched until a reset) put it into its safe position (`SafeOpen`), `Perm` 0 (Permit) keeps it from leaving it. MonBinVlv monitors its feedback: `MonDynErr` if it does not follow a command within `MonDynTi`, `MonStatErr` if it leaves it unasked | `Ctrl` to the valve's drive (ValveDrive's `Open`); its end switches to `OpenSensor` and `CloseSensor` (without `OpenFbkFromCtrl`) |
| BinDrv, MonBinDrv | a drive's, the same for on and off and its direction: `FwdCtrl`, `RevCtrl` from `FwdOp`, `RevOp`, `StopOp` or `FwdAut`, `RevAut`, `StopAut` (Stop first); `Trip` 0 stops it. MonBinDrv monitors its running feedback; an error stops it | `FwdCtrl` to the motor (PumpDrive's `Run`); its running signal to `FwdSensor` |
| AnaVlv, MonAnaVlv | an analog valve's: `Pos`, its position set point, open on `PosInt` (the PEA's logic, source Internal) or `PosMan` (the POL, source Manual) within `Min`..`Max`, closed on `Min`; opened and closed as BinVlv; a lock puts it on `Max` or `Min` (`SafeOpen`) and it goes on as it was once the lock is gone. MonAnaVlv monitors its end switches and its position: `MonPosErr` while `PosFbk` stays further than `PosTolerance` from `Pos` for `MonPosTi` | `Pos` to the positioner's `Value`; its position to `PosSensor` (without `PosFbkFromCtrl`) |
| AnaDrv, MonAnaDrv | a drive's with its speed: as BinDrv, and `Rpm`, its speed set point, from `RpmInt` or `RpmMan` as the source says. MonAnaDrv: `RpmErr`, and alarms on the speed above `RpmAHLim` and, running, below `RpmALLim` | `FwdCtrl` to the motor's `Run`, `Rpm` to its `LowSpeed` (its `Speed` false); its speed to `RpmSensor` |
| PIDCtrl | a PID controller's: `MV` from `PV` and its set point `SP` (`SPInt` from the PEA's logic or `SPMan` from the POL, as the source says); in Automatic its algorithm with `P`, `Ti`, `Td`, which the POL may change, in Operator `MVMan`; its integral part held within `YMin`..`YMax`, taken over from manual without a bump | `PV` to the measured value, `MV` to an AnaVlv's `PosInt` or a positioner's `Value` |
| LockView4, LockView8, LockView16 | a lock's display and logic: `Out` the AND (`And`) or OR of its inputs used (`Use1` …), each inverted where `Invert1` …, active low as the locks are; none used, 1. `OutQC` the worst quality code of the inputs used | `In1` … to the signals, `Out` to an active element's `Perm`, `Intl` or `Prot` |
| AnaMan, DIntMan, BinMan | a value the POL gives the PEA's logic (an operation element): `VMan`, within `Min`..`Max` (AnaMan, DIntMan), its `Y` the one in force (`VOut`); `VRbk` the value as given (AnaMan, DIntMan), `VFbk` the quantity it acts on, worked out (`VOut`) or measured (`Fbk`, without `FbkFromOut`) | `Y` to the logic; what it acts on to `Fbk` |
| AnaManInt, DIntManInt, BinManInt | the same, its value `VInt` from the PEA's logic (source Internal) or `VMan` from the POL (source Manual), as the source says (`SrcIntOp`, `SrcManOp`; with `SourceByLogic`, `SrcIntAut`, `SrcManAut`) | `VInt` from the logic, `Y` to it |
| PeaInformationLabel | the PEA's identity (sheet 1): `Manufacturer`, `Model` (empty: the diagram's name), `SerialNumber`, its revisions and the other texts of its type plate; the operator's `AssetId`, `ComponentName` and `DeviceClass`, which the POL may set; `DeviceHealth`, the PEA's worst quality code (`Health`). One in a PEA | `Health` to the logic's worst quality code, if it has one |

On their symbols the valves and drives light a lamp in the color for deviations while they are in their safe position, a drive tripped or their monitoring in error. While Protect holds one there (`Prot` 0, latched) or a drive's `Trip` is 0, a box of alarm priority 1, Urgent, shows in its place: a protective function, as ISA-18.2 ranks it, drawn as LimitSwitch and AnaMon draw their alarms.

Each block's name and description in the diagram are its TagName and TagDescription in the MTP. A binary block's texts for its two values (`State0`, `State1`: VState0, VState1) and a lock view's texts for its inputs (`Text1` …: In1Txt …) are String parameters: in the MTP as the attributes' values, on the PLC as constant STRING fields, on fabelica's OPC UA server as String nodes. Services, procedures, parameters, BinMon, the valves and drives and the operation elements run once a cycle `Ts` (0.1 s; the same in all), as a PLC task runs them; the views follow their `U`. Its variables are named as the guideline's attributes: CommandExt, ProcedureExt, StateCur, CommandEn, ProcedureCur, VExt, ApplyExt, VReq, VOut, V and the others; the operation mode (Offline, Operator, Automatic) and the source (Internal, External) as the guideline has them, Operator at the start unless `ModeAtStart` says otherwise. The operator switches them (`StateAutOp`, `SrcExtOp`, …); with `ModeByLogic` or `SourceByLogic` the PEA's own logic does (`StateAutAut`, `SrcExtAut`, …), and the POL sees that in `StateChannel` and `SrcChannel`. A parameter's unit is a choice, `Unit`, written as its MTP code.

What does not make a PEA is said in **Problems** as you edit: a procedure of no service, two procedures on one ProcedureID, a service without a procedure, a parameter whose `Owner` is open.

## Export its MTP

**File › Export MTP…** asks where the POL finds the PEA:

![The Export MTP dialog over DosingPEA's diagram: Endpoint opc.tcp://localhost:4840, Namespace urn:fabelica:signals, Node ids {instance}.{attribute}](../img/mtp/01-export.png)

- **Endpoint**: the OPC UA server whose nodes the attributes are. At first as the project's coupling has it ([Couple to a PLC over OPC UA](opc-ua.md)): fabelica's own server and its port, or the PLC fabelica is a client of.
- **Namespace** of those nodes.
- **Node ids**: each attribute's node identifier, `{instance}` and `{attribute}` in it, `Filling.CommandExt` for fabelica's server. A PLC's as its OPC UA server names its variables, for example `|var|PLC.Application.GVL_MTP.{instance}.{attribute}`.

Then a folder: fabelica writes `<Model>.mtp`, the MTP proper (an AutomationML file, CAEX 3.0, in an OPC package), and `<Model>.aml` beside it, the same AML alone, for a POL that imports that. Beside them two NodeSets for a PLC's information model, the PEA's type plate after VDI/VDE/NAMUR 2658-5.1 (step 6 of [Run its logic on a PLC](#run-its-logic-on-a-plc)). Each service, procedure, parameter and attribute has an id of its own that stays the same from export to export, so a recipe that names them stays valid after the diagram changes elsewhere. From the command line: `fabelica --mo-export DosingPEA.mo --to mtp` ([Command line](../reference/command-line.md)).

The MTP describes the PEA's interface; a POL drives it through the OPC UA server the MTP names.

### Its operator picture

The diagram is the PEA's P&ID, and the MTP carries it as the PEA's operator picture (VDI/VDE/NAMUR 2658-2), which a POL draws with its own symbols:

- **What is in it:** the plant's parts from **Fabelica › Process** at their places in the diagram: vessels, valves, pumps, heat exchangers, indicators and the rest; the net's boundaries as its ends, a joint as a branch; a controller (a PIDCtrl) at its place, showing its block. Drives, logic, the other MTP blocks and the net's medium are not.
- **Its lines:** a connection of two fluid ports is a pipe, an indicator's connection to what it measures a measurement line. A controller has a function line to each symbol it is wired to: to the indicator whose value it takes, to the valve or pump whose block it drives (LevelLoopPEA's LIC301: from lt301, to v301 through V301), the way the signal goes. Other connections are not in it.
- **What a symbol shows:** a valve or a pump shows the active element that drives it, found through its drive (V101, a MonAnaVlv, through v101's ValvePositioner); an indicator shows the view or monitor its value goes to, a monitor before a view (DosingPEA's lt101: LevelLimits, not Level). Such a symbol is named as its block (V101), the others as their part (tank).
- **Where the diagram leaves it open,** two monitors on one indicator's value, **Problems** says so; the part's annotation says which: `__fabelica(hmi = "LevelLimits")`, in the Text tab after its placement: `annotation(Placement(…), __fabelica(hmi = "LevelLimits"))`.

**Operator picture** in the toolbar (the screen with a cog) shows the diagram as the picture: in Design what the MTP will carry, in Real time the plant alone with its values, as an operator sees it.

![DosingPEA in Real time with Operator picture on: the feed, V101, the tank with its level, lt101 with its value, the pump and V102 with their states, the sink; no drives, logic or MTP blocks](../img/mtp/03-picture.png)

The picture keeps the diagram's proportions, scaled into 1920 by 1080 pixels. Not in it yet: the symbols' eCl@ss classes (which sheet 2 asks for a static symbol, a tank) and more than one picture.

## Run its logic on a PLC

A real PEA: its services and their logic run on a PLC, fabelica simulates the plant around it.

1. **Its logic in a diagram of its own**: the MTP blocks and what their procedures do (sequences, interlocks), the plant's signals its connectors: select them, right-click one of them and choose **Create subsystem…** (a part named in an equation of the diagram's text cannot move: draw such a condition as a block, as DosingPEA's comparisons are). The blocks' `Ts` is the PLC task's cycle.
2. **File › Export Code as PLCopen XML…** with that cycle ([Export a controller as code](export-code.md)). For a diagram with MTP blocks the export lifts each block's attributes to the function block's inputs and outputs (`Filling_CommandExt`, `Filling_StateCur`) and adds the PEA's frame:
    - a data type for each kind of block, its attributes in their MTP types (`MTP_ServiceControl`: CommandExt a DWORD, …);
    - the program `<Model>_PEA`, in place of the example program: a structure of each block (`Filling.CommandExt`), which are the PEA's attributes for the POL; it calls the function block once a cycle with them and with the plant's signals, converts the types both ways, and acknowledges as the guideline says: a command, an Apply or a mode's request the POL wrote goes back to 0 once the cycle has taken it, the procedure chosen goes back to 0 as its service starts.

    The Structured Text export (`.st`) has the same at its end.
3. **On the PLC**: import the file, make a cyclic task of the cycle with the program `<Model>_PEA`, map the plant's signals to channels, and give the program's structures to the PLC's OPC UA server, read and written. The program carries the pragma `{attribute 'symbol' := 'readwrite'}` (in the PLCopen file as the IDE that knows it writes it), so where the IDE has a symbol configuration, adding one with OPC UA to the application is enough. The notes beside the file list these steps.
4. **Its MTP**: **File › Export MTP…** on the same diagram, the endpoint the PLC's OPC UA server, the node ids as it names the structures' fields, for example `|var|PLC.Application.<Model>_PEA.{instance}.{attribute}`.
5. **The plant**: a diagram of the plant coupled to the PLC as its OPC UA client ([Couple to a PLC over OPC UA](opc-ua.md)), its signals the PLC's channels.
6. **Its type plate, if wanted**: VDI/VDE/NAMUR 2658-5.1 has the PEA's OPC UA server show the PEA as a device, an instance of a type derived from `PeaDeviceType` in `DeviceSet` (OPC UA DI model), its variables those of the PEA Information Label. Where the PLC's development environment imports OPC UA information models (NodeSet2 files), fabelica's exports give it that:
    - the MTP export writes `VDI2658-5-1.NodeSet2.xml` (the sheet's abstract `PeaDeviceType`) and `<Model>.NodeSet2.xml` (`<Model>Type`, derived from it, in the namespace `urn:fabelica:pea:<Model>`);
    - the code export of a diagram with a `PeaInformationLabel` writes the program `<Model>_PeaDevice` in a file of its own (`<Model>_PeaDevice.xml`, `.st`): once a cycle it sets the instance's variables from the frame's label, its texts pointing at the frame's fields, `DeviceHealth` NORMAL while the PEA's worst quality code is good (16#FF), FAILURE else.

    On the PLC, before that file's import: install the two NodeSets (`VDI2658-5-1` first; they need the OPC UA base and DI models, which such an environment brings), add an information model of `urn:fabelica:pea:<Model>` named `OPC_UA_Symbols` to the application, take `<Model>Type` into it and generate its IEC declarations, make an instance of it named `<Model>_Device` in `DeviceSet`; then import `<Model>_PeaDevice.xml` and add the program to the frame's task. The PLCopen notes list these steps. The MTP's nodes stay the frame's: nothing changes in the MTP. Not yet: the sheet's own numeric NodeIds (in its digital appendix, not at hand: those of the NodeSets are fabelica's), the optional network addresses (12.4), and `DeviceManual`, optional, which the MTP carries as a static attribute.

[Run a recipe against a PEA on a PLC](recipe-on-a-plc.md) goes through these steps with DosingRecipe, its recipe run by a POL against the PLC.

## Run it as a virtual PEA

fabelica itself can be the PEA, the whole diagram (plant and logic) run behind its own OPC UA server, so that a POL is put into service without a PLC:

1. **Couple to a PLC over OPC UA** as the server ([Couple to a PLC over OPC UA](opc-ua.md)), and run the diagram in **Real time**. With MTP blocks in it, each block's attributes are nodes of the server, named as the MTP names them (`Filling.CommandExt` in `urn:fabelica:signals`), in their MTP types (a command a UInt32, a value a Float); what the POL writes is the block's, in place of what the diagram gives it (DosingPEA's scripted recipe gives way). A command, an Apply or a mode's request the POL wrote goes back to 0 once the blocks' cycle has taken it, the procedure chosen as its service starts.
2. **File › Export MTP…** with that server's endpoint (as the dialog has it at first) and the node ids `{instance}.{attribute}`, for the POL to import.

The **Signals** tab lists the diagram's own signals first, then a group for each MTP block, folded at first: click one to see its attributes with their nodes and values.

![DosingPEA in Real time behind fabelica's OPC UA server: the Signals tab with a group for each MTP block, Filling's unfolded, each attribute with its node ns=2;s=Filling.StateCur and its value](../img/mtp/02-signals.png)

Without a window, for a POL's tests: `fabelica --mo-serve DosingPEA.mo --port 4840` runs it in real time behind the server until stopped ([Command line](../reference/command-line.md)). fabelica's own test, `scripts/mtp-e2e.py`, has the POL Recipol run a recipe on DosingPEA so: fill to a level, then drain.

## A recipe in the PEA's diagram

A recipe, the steps a POL runs (fill to a level, then drain), is drawn in the PEA's diagram and simulated with it: a sequence of the [Sequence](../reference/library.md#automationsequence) package ([Build interlocks and sequences](interlocks-and-sequences.md#a-sequence-with-branches)) whose steps call the procedures. The example [DosingRecipe](../examples/pea.md#dosingrecipe) is one.

1. **Its steps.** An InitialStep to begin with (nIn = 0), a **ServiceStep** for each procedure it calls, a step with nOut = 0 at its end, transitions between them.
2. **Each ServiceStep to its procedure.** Set the procedure's `NumberOfCalls` to the steps that call it, 1 for one (0, its default, has no Call: the POL calls it), and connect each step's **Service** (at its top) to one of its **Call[i]** (at its bottom).
3. **Its values.** In the ServiceStep's properties, **Values**: its procedure's parameters by their names, `TargetLevel = 1.2, Batch = 7`. A number, a whole number for a DIntServParam, true or false for a BinServParam. A name that is none of them, or a configuration parameter of its service (no recipe's: VDI/VDE/NAMUR 2658-4, 6.2.4), the run and the BatchML export say so.
4. **Its transitions.** After a ServiceStep, `fillStep.Done`: its service has completed its procedure. The first transition, `true`.

In a run the steps call in the POL's place, where the service is in Automatic with the source External (`ModeAtStart`, as the POL needs it): a ServiceStep's values written to its parameters as it is entered (VExt, applied), its procedure started from Idle (Start, its ProcedureID), and once the step is left, its service reset (Reset). A step left by a reset of the recipe ([back to its initial position](interlocks-and-sequences.md#a-sequence-with-branches)) while its procedure runs aborts it (Abort), and once no step calls it, the service is reset. A command the POL writes still comes first. A procedure whose Call is open is the POL's, as before.

For the PEA itself the recipe is left out, and fabelica says so: **Export Code** and **Export MTP** in their message, a run behind the OPC UA server (**Real time** coupled as the server, `fabelica --mo-serve`), where the POL calls, in a message as it starts and in the log.

**File › Export BatchML…** writes the recipe as BatchML (`<Model>.batchml.xml`, B2MML's BatchInformation with a MasterRecipe) for the POL: its steps and transitions, ControlLinks between them; its InitialStep a Begin, its end steps End, each ServiceStep an Operation by its procedure's ID in the PEA's MTP (with its number before it, `001:…`) and its values by their parameters' IDs there; a transition `true` as `True`, `fillStep.Done` as `Step 001:… == Completed`. Export the MTP of the same diagram, so that the IDs are the same. What BatchML does not say here is refused, the part named: a transition that waits or whose condition is a signal or another expression, a plain step in the middle of the recipe, a recipe that comes back to its InitialStep. fabelica's test `scripts/mtp-e2e.py --model examples/DosingRecipe.mo --recipe DosingRecipe.batchml.xml --level 1.2` has the POL Recipol run it against the diagram served.
