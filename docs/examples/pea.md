# Process equipment assemblies

A process equipment assembly (PEA) after VDI/VDE/NAMUR 2658, the Module Type Package: a plant whose functions are services, each with a state machine every PEA has alike, run by a process orchestration layer (POL) through the attributes the guideline names. The library's [MTP](../reference/library.md#automationmtp) blocks are those services, their procedures, the parameters the POL sets and the values it reads, each run every Ts as a PLC task runs it.

## A dosing tank as a process equipment assembly {#dosingpea}

![The DosingPEA diagram: at the top the feed, V101 with its positioner, the tank with LT101, the pump P101 and V102 to the outlet, LSHH101 beside the level; below them the service Filling with its procedure Fill and Fill's parameters TargetLevel, Slow and Batch, its process value FillLevel and report value FilledLevel; the service Draining with its procedure Drain and its configuration parameter DrainLevel; the indicators Level, BatchInTank and PumpRunning, the monitors LevelLimits and PumpSwitching, the comparisons fillDone and drainDone that end Fill and Drain; the active elements V101, V102 and P101 in front of the valves' and the pump's drives, and the lock view IS101 beside LSHH101](../img/examples/DosingPEA.png)

**The plant.** A tank of 2 m³ and 2 m high (1 m² across) is fed from 3 bar through V101 (Kvs 20, at 1.8 m) and drained at its bottom by the pump through V102 to the ambient 1 bar. V101 has a positioner, V102 a drive, the pump a motor whose speed is set. LT101 measures its level, 0.3 m at the start; LSHH101 switches at 1.9 m.

**What it shows.** Two services, each a Service with its state machine and one procedure. Filling's procedure Fill opens V101 until the level is TargetLevel, a procedure parameter: the POL writes its request (VExt, shown in VReq) and applies it (ApplyExt), which takes it into VOut at once, before it starts Fill. Slow, a binary parameter of Fill, opens V101 to 30 % only; Batch, an integer one, is the batch's number, which BatchInTank shows. FillLevel is Fill's process value, FilledLevel its report value. Draining's procedure Drain runs the pump with V102 open until the level is DrainLevel, a configuration parameter of Draining. LSHH101 aborts Filling (its Fault) and, through IS101, a LockView4 with its input inverted, interlocks V101: an overfill protection that closes the feed whatever the logic asks. Two comparison blocks end the procedures: fillDone (the level at TargetLevel or above) and drainDone (at DrainLevel or below), parts of the diagram, so that the PEA's logic can be selected and made a subsystem of its own for a PLC (see below). LevelLimits, an AnaMon, watches the level against four limits, alarm and warning high and low, which the POL may change; PumpSwitching, a BinMon, watches the pump's run signal for flutter. The valves and the pump are commanded through active elements of sheet 3 (2020-09), as a PEA's logic commands its equipment: V101, a MonAnaVlv, opens while Fill runs, on 100 % or 30 % (Slow, through slow101), its position from the positioner monitored; V102, a BinVlv, and P101, a MonAnaDrv on the pump, while Drain runs, the pump at RpmMan, 100 %, the speed the POL may set, its running signal and speed monitored. The POL can switch each to Operator and open, close, start and stop it itself (OpenOp, FwdOp …). Every block runs each 0.5 s, as a PLC task would. A POL's recipe is scripted in the services' inputs: batch 7 and a level of 1.2 m applied at 10 s, Filling started at 12 s and reset at 200 s, Draining started at 220 s and reset at 500 s. Each block's variables are named as the guideline's attributes: CommandExt, ProcedureExt, StateCur, CommandEn, VExt, ApplyExt, VOut.

**Its requirements.** Five [requirements](../how-to/requirements.md) at the right, what the PEA promises its POL: noOverfill, *the level never up to its high alarm, 1.85 m*; notDry, *never drained below its low alarm, 0.1 m*, so the pump never runs dry; fillOrDrain, *filling and draining never at once* (`v101_ACT.Value < 1 or not v102_ACT.Open`: the feed valve and the outlet valve never open together); pumpWithOutlet, *the pump runs only with the outlet valve open*; fillsInTime, *a fill ends within 3 minutes* (a Within from the feed valve's opening to its shutting). They read the plant's drives, not the PEA's logic, so Create subsystem below still takes the logic as it is. The proof over the run (the Requirements tab, *the run as given*; `fabelica --mo-prove DosingPEA.mo`) proves all five in some 10 s. Asked to fill to 1.9 m, the PEA holds the target at TargetLevel's Max, 1.8 m, so the tank does not overfill; the fill then takes longer than its 3 minutes, and the proof finds fillsInTime violated.

**Try it.** Run it in Simulate and plot Filling.StateCur, Draining.StateCur and lt101.PV. Set TargetLevel's VExt to 1.5: Fill runs on until 1.5 m. Set Slow's Start to true: the feed is 30 % of its flow, Fill is still running when the recipe resets Filling at 200 s, and the reset is not taken: Execute takes Stop, Hold, Pause, Restart and Abort, not Reset (its CommandEn, 856). The slow fill also breaks fillsInTime, and fillOrDrain too: the POL starts Draining at 220 s while Fill still runs, and nothing in the PEA locks one service against the other. The run's log and Problems report both.

**What you should see.** Filling is Starting at 12 s (StateCur 8) and in Execute from 12.5 s (64, CommandEn 856). The feed runs at 7.84 kg/s, Kvs 20 on 2 bar: 28.3 m³/h. The level reaches 1.2 m at 132 s: Completing (65536), at 132.5 s Completed (131072); with V101 closing over its travel time, the level comes to rest at 1.24 m. Reset at 200 s, Filling is Idle (16) at 200.5 s. Draining is in Execute from 220.5 s, its pump runs from 221.5 s (its motor's start), and it is Completed at 385 s, the level at rest at 0.19 m. Batch's VOut is 7 from 12 s on. LevelLimits' warning low (0.25 m) is active from 377 s (VWLAct); PumpSwitching reports no flutter, the pump switched once.

**Its logic for a PLC.** Save the example in a folder of your own, select its logic (the services, procedures, parameters, views and monitors, the active elements V101, V102 and P101, the lock view IS101, slow101, notFill, notDrain, LSHH101, fillDone and drainDone) and right-click one of them: **Create subsystem…**. The new model holds the PEA's logic, the level, V101's position, the pump's running signal and speed its inputs, V101's set point, V102's command and the pump's run and speed its outputs; export it for the PLC and export its MTP ([Make a plant a process equipment assembly](../how-to/mtp.md#run-its-logic-on-a-plc)).

![DosingPEA in the Requirements tab after its proof over the run as given: its five requirements proven](../img/examples/DosingPEA-proof.png)

[Download DosingPEA.mo](DosingPEA.mo){ download="DosingPEA.mo" }

## A dosing tank with its recipe {#dosingrecipe}

![The DosingRecipe diagram: DosingPEA's plant and logic, and below them its recipe from left to right, Init, t0, fillStep, t1, drainStep, t2 and End, fillStep's line to Fill's Call and drainStep's to Drain's](../img/examples/DosingRecipe.png)

**The plant and its PEA.** DosingPEA's ([above](#dosingpea)), its services Filling and Draining, without the POL's commands and values scripted in their inputs; its valves and pump behind active elements without monitoring (V101 an AnaVlv, P101 an AnaDrv).

**What it shows.** A recipe in the PEA's diagram, a sequence of the library's [Sequence](../reference/library.md#automationsequence) package: its InitialStep Init, the ServiceStep fillStep, which calls Fill (its Service connected to Fill's Call[1]), its Values `TargetLevel = 1.2, Batch = 7`; the ServiceStep drainStep, which calls Drain; the end step End. A transition after a ServiceStep fires on its Done (`fillStep.Done`): its service has completed. The steps call in the POL's place: a ServiceStep's values go to its procedure's parameters as the POL writes them (VExt, applied), its procedure is started from Idle, and once the step is left, its service is reset. Exported for a PLC or as an MTP, or run behind the OPC UA server for a POL, the recipe is left out: there the POL calls. **File › Export BatchML…** writes it for the POL ([A recipe in the PEA's diagram](../how-to/mtp.md#a-recipe-in-the-peas-diagram)).

**Try it.** Run it in Simulate and plot Filling.StateCur, Draining.StateCur and lt101.PV. Set fillStep's Values to `TargetLevel = 1.5, Batch = 8`: Fill runs on until 1.5 m, BatchInTank shows 8. Export its BatchML and open it: Fill and Drain are its operations, by their IDs in the PEA's MTP.

**What you should see.** Filling is Starting at 0.5 s (StateCur 8), its TargetLevel 1.2 m and BatchInTank 7, in Execute from 1 s (64) and Completed at 121 s (131072), the level at 1.2 m. fillStep is left: Filling is reset (Resetting at 121.5 s, Idle at 122 s), and Draining starts at 121.5 s, the cycle after, in Execute from 122 s until it is Completed at 286.5 s, the level at 0.2 m. End is active from 287 s on, Draining Idle at 287.5 s; the level comes to rest at 0.19 m.

[Download DosingRecipe.mo](DosingRecipe.mo){ download="DosingRecipe.mo" }

## Valves, a pump and an agitator as active elements {#stirredtankpea}

![The StirredTankPEA diagram: at the top the feed, V201 with its drive, the tank with its agitator and the agitator's motor, LT201 and LS201 with the lock view IS201 and notLow; the pump with its motor and V202 with its drive to the outlet; below them the active elements XV201, M201, P201 and XV202, and notRun between P201 and XV202](../img/examples/StirredTankPEA.png)

**The plant.** A tank of 2 m³ and 2 m high (1 m² across) is fed from 3 bar through the on/off valve V201 (Kvs 30, at 1.8 m) and drained at its bottom by a pump through V202 to the ambient 1 bar; an agitator stirs it. Each valve has a drive with end switches, the pump and the agitator a motor. LT201 measures the level, 0.2 m at the start; LS201 switches above 1.6 m and below 0.3 m. From 480 s V201's drive needs 30 s to open instead of 10: its spindle sticks.

**What it shows.** The active elements of VDI/VDE/NAMUR 2658-3 (2020-09), each in front of the plant's drive as its operating and control side, here in Automatic: the PEA's logic commands them (OpenAut, FwdAut …, scripted in their inputs), in Operator the POL would (OpenOp, FwdOp …).
- **XV201**, a MonBinVlv: its Interlock is the level not high (IS201, a LockView8, LS201's Above inverted), so a high level closes it, its safe position, and it may open again once the level is down. Its end switches give OpenFbk and CloseFbk, monitored: open within 15 s of the command (MonDynTi) and no change unasked (MonStatTi).
- **M201**, a BinDrv on the agitator: its Permit is the level not low. It does not start before the level is up; once running, a low level does not stop it (a Permit only keeps an element from switching on).
- **P201**, a MonBinDrv on the pump: its Protect is the level not low, dry running. A Protect is latched: the pump stays stopped until a reset (ResetAut, ResetOp) once the level is up again. Its motor's running signal is its feedback, monitored.
- **XV202**, a BinVlv: open while P201 is commanded to run (notRun closes it).

**Try it.** Run it in Simulate and plot lt201.PV, XV201.Ctrl, XV201.SafePosAct, XV201.MonDynErr, P201.FwdCtrl and P201.Protect. Remove P201's ResetAut: its Protect, latched by the low level at the start, keeps the pump from ever running. Set XV201's ModeAtStart to `Fabelica.Automation.MTP.Types.Operator`: the PEA's OpenAut is not heard, XV201 stays closed until the POL opens it (OpenOp).

**What you should see.** XV201 opens at 10.5 s, its open switch at 20.5 s. P201's Protect is latched from the start (the level 0.2 m); M201 waits for its Permit and starts at 28.5 s, the level at 0.35 m. The level is high at 134.5 s: XV201 is in its safe position, closed (SafePosAct), the level at rest at 1.66 m. P201 is reset at 190.5 s and runs from 200.5 s (its feedback at 201.5 s), XV202 open; the level is down from high at 222 s, XV201's Interlock gone, but the logic now asks it to stay closed. At 413.5 s the level is low: P201's Protect stops it and XV202 closes, while M201 runs on. At 500.5 s the logic opens XV201 again; with its sticking spindle it is not open at 515.5 s: MonDynErr, and it closes into its safe position at 516 s and stays there, the level at 0.35 m. M201 stops at 550.5 s.

[Download StirredTankPEA.mo](StirredTankPEA.mo){ download="StirredTankPEA.mo" }

## A level control loop of a PEA {#levellooppea}

![The LevelLoopPEA diagram: at the top the feed, V301's valve with its positioner, the tank with LT301, LSH301 and the lock view IS301, and the open outlet valve to the sink; below them the controller LIC301 and the active element V301 that drives the positioner](../img/examples/LevelLoopPEA.png)

**The plant.** A tank of 2 m³ and 2 m high (1 m² across) is fed from 3 bar through a valve (Kvs 20) with a positioner and drains through an open outlet (Kvs 30) to the ambient 1 bar, the more the higher its level. LT301 measures the level, 0.5 m at the start.

**What it shows.** A control loop of a PEA as the active elements of VDI/VDE/NAMUR 2658-3 (2020-09) have it: LIC301, a PIDCtrl, gives its MV to V301, an AnaVlv open in Automatic, as its internal set point (PosInt); V301 drives the positioner. LSH301 interlocks V301 above 1.8 m through IS301, a LockView16: a high level closes the feed whatever the controller asks (not reached here). The POL runs the controller through its attributes, scripted in its inputs: the set point SPMan (its source Manual) 1 m, 1.4 m from 300 s; Operator at 600 s with MVMan 10 %, the valve then held there; Automatic again at 800 s, and Ti, its integral time, from 500 s down to 200 s with it. The controller runs each 0.5 s: P 100 % of the valve per metre, its integral part held within MV's limits, its derivative (none here, Td 0) on PV.

**Try it.** Run it in Simulate and plot lt301.PV, LIC301.SP and LIC301.MV. Leave Ti at 500 s (remove its expression from LIC301's modifiers): after the hand-over at 800 s the level climbs back far more slowly. Set Tn to 30 s: the loop swings, the tank, which hardly levels itself out, being nearly an integrator.

**What you should see.** The level comes up to 1 m, 1.02 at 300 s; MV settles near 40 %. From 300 s it rises to 1.4 m, 1.43 at 600 s at most. In Operator MV is 10 % and the level falls, to 1.02 m at 800 s. Back in Automatic, MV goes on from 10 % without a bump and the integral part takes it up; the level is down to 0.97 m at 900 s and back at 1.4 m near 1420 s, 1.42 at 1600 s.

[Download LevelLoopPEA.mo](LevelLoopPEA.mo){ download="LevelLoopPEA.mo" }

## A filling station: operation elements set by the POL {#fillingstationpea}

![The FillingStationPEA diagram: the feed, the feed valve with its positioner and HC401 beside it, the tank with LT401 and LS401, the outlet valve with its drive and XV402 beside it, the sink; below them HS400, NB401, QC401, the PEA's logic fill and count, and the monitor NB402](../img/examples/FillingStationPEA.png)

**The plant.** A tank of 2 m³ and 2 m high (1 m² across) is fed from 3 bar through a valve (Kvs 20) with a positioner and drained at its bottom through an on/off valve (Kvs 60) to the ambient 1 bar. LT401 measures the level, 0.2 m at the start.

**What it shows.** The operation elements of VDI/VDE/NAMUR 2658-3 (2020-09): values the POL gives the PEA's logic, each in its VMan, and the one in force in its VOut. The POL's actions are scripted in their inputs. The PEA's logic, `fill`, fills the tank in batches: from the low level 0.3 m, while released and with batches left, up to the fill level; between batches XV402 drains it.
- **HS400**, a BinMan: the release, the POL's switch, on at 20 s.
- **LS401**, an AnaMan: the fill level, 1.5 m, 1.2 m from 2100 s, within its VMin..VMax 0.5..1.7 m. Its feedback VFbk is the level it acts on, LT401's.
- **NB401**, a DIntMan: the batches wanted, 5.
- **QC401**, a DIntManInt: the product, 1 from the PEA's logic (its source Internal), until the POL takes it over at 1000 s (SrcManOp) with its VMan 2.
- **HC401**, an AnaManInt: the feed valve's opening, the logic's while filling, 80 % for product 1 and 40 % for product 2, to the positioner.
- **XV402**, a BinManInt: the drain, the logic's while not filling, until the POL takes it over at 2500 s with its VMan off.
- **NB402**, a DIntMon: the batches started, counted by the logic (`count`); its warning high above 4, its alarm high above 5.

**Try it.** Run it in Simulate and plot lt401.PV, fill.Q, HC401.VOut and NB402.V. Set NB401's ManualStart to 3: after the third batch the tank drains empty, by 1800 s. Set HC401's SourceAtStart to `Fabelica.Automation.MTP.Types.Man`: the POL's 30 % is in force from the start, whatever the logic asks, so the feed keeps running while the tank drains, and only two batches start by 3000 s.

**What you should see.** The first batch starts at 20 s with the release, the feed at 80 %; it ends at 238 s at 1.5 m and the tank drains. The second runs from 521 s to 718 s. At 1000 s the POL makes the product 2: the third batch, from 1001 s, fills at 40 % and takes until 1389 s. The fourth runs from 1669 s to 2057 s; at 2100 s, while it drains, the POL lowers the fill level to 1.2 m. The fifth starts at 2337 s and NB402 warns: the last batch. At 2500 s the POL takes the drain over and keeps it closed: the fifth batch ends at 2629.5 s at 1.2 m and stays in the tank, 1.21 m at 3000 s. No sixth batch starts: five were wanted.

[Download FillingStationPEA.mo](FillingStationPEA.mo){ download="FillingStationPEA.mo" }

## A transfer to receiving PEAs: the service level {#transferpea}

![The TransferPEA diagram: the tank with LT501, the transfer pump with its drive, the branch to route 1's valve and receiver A and route 2's valve and receiver B; below them the service Transfer, its procedure Discharge and, in a column under it, TargetLevel, MovedLevel, ReceiverLevel, ReceiverReady and Route; Info, the PEA's identity, beside them](../img/examples/TransferPEA.png)

**The plant.** A tank of 2 m³ and 2 m high (1 m² across), 1.6 m full, is emptied by a pump into one of two receiving PEAs, each through its on/off valve (route 1 to receiver A, route 2 to receiver B). LT501 measures the level.

**What it shows.** The service level of VDI/VDE/NAMUR 2658-4 (2022-10), on the service Transfer and its procedure Discharge. Discharge pumps while it runs and the receiver is ready, on the route the POL gives, until the level is TargetLevel or the receiver is 90 % full. The POL's actions are scripted in the blocks' inputs.
- **Applied service-wide:** TargetLevel is synced with its service (`Synced`, the POL's `Sync`). The service's ProcParamApplyExt at 10 s applies its VExt, 0.3 m, without the parameter's own ApplyExt.
- **Process values in:** ReceiverLevel (an AnaProcessValueIn), the receiver's level from the POL, 50 % rising by 1 % every 10 s; ReceiverReady (a BinProcessValueIn), not ready from 150 to 200 s; Route (a DIntProcessValueIn), 2 from 250 s. Each passes the POL's value on to the logic.
- **A transient state held:** Transfer's Busy is 1 while a valve is not closed. Completing, Stopping and Aborting last until both are closed, as a state change (SC) after the work in them is done.
- **A report value frozen:** MovedLevel, the level Discharge left, is frozen while the POL sets ReportValueFreeze (100 to 120 s) and again as the service is Completed.
- **Position texts:** Transfer's PosTextID, set by the logic, says where it is: 1 Pumping, 2 Waiting for the receiver, 3 Closing the valves; the texts are in the MTP, the number is what goes over OPC UA.
- **Its identity:** Info, a PeaInformationLabel, names its maker, revisions, serial number and manual; its model is the diagram's name, TransferPEA. These texts are in the MTP and are String nodes on fabelica's OPC UA server, where the POL may set its AssetId.

**Try it.** Run it in Simulate and plot lt501.PV, Transfer.StateCur, v502.Position, v503.Position and MovedLevel.V. Remove Transfer's Busy: Completing lasts a cycle, Completed comes at 266.5 s while the valves are still closing, and MovedLevel keeps 0.296 m though the level goes on to 0.292 m. Let the receiver fill faster (ReceiverLevel's V `50 + time/4`): Discharge ends at 160.5 s, the receiver at 90 %. Remove TargetLevel's `Synced`: the service's apply does not reach it, and Discharge stops at its start value, 0.5 m.

**What you should see.** TargetLevel's request, VReq, is 0.3 m from the start; the service's apply at 10 s takes it into VOut at once, and Discharge starts with it at 20 s and runs from 20.5 s, the pump from 21.5 s. From 100 to 120 s MovedLevel stays at 1.10 m while the level falls. At 150 s the receiver is not ready: the pump stops at 0.78 m and runs again from 201 s. At 250 s the route changes: v502 closes and v503 opens. At 266 s the level is 0.3 m and Discharge is done; Completing waits 10 s for the valves and the service is Completed at 276 s, MovedLevel frozen at 0.29 m.

[Download TransferPEA.mo](TransferPEA.mo){ download="TransferPEA.mo" }
