# Process equipment assemblies

A process equipment assembly (PEA) after VDI/VDE/NAMUR 2658, the Module Type Package: a plant whose functions are services, each with a state machine every PEA has alike, run by a process orchestration layer (POL) through the attributes the guideline names. The library's [MTP](../reference/library.md#automationmtp) blocks are those services, their procedures, the parameters the POL sets and the values it reads, each run every Ts as a PLC task runs it.

## A dosing tank as a process equipment assembly {#dosingpea}

![The DosingPEA diagram: at the top the feed, V101 with its positioner, the tank with LT101, the pump P101 and V102 to the outlet, LSHH101 beside the level; below them the service Filling with its procedure Fill and Fill's parameters TargetLevel, Slow and Batch, its process value FillLevel and report value FilledLevel; the service Draining with its procedure Drain and its configuration parameter DrainLevel; the indicators Level, BatchInTank and PumpRunning](../img/examples/DosingPEA.png)

**The plant.** A tank of 2 m³ and 2 m high (1 m² across) is fed from 3 bar through V101 (Kvs 20, at 1.8 m) and drained at its bottom by the pump P101 through V102 to the ambient 1 bar. LT101 measures its level, 0.3 m at the start; LSHH101 switches at 1.9 m.

**What it shows.** Two services, each a Service with its state machine and one procedure. Filling's procedure Fill opens V101 until the level is TargetLevel, a procedure parameter: its VOut takes the POL's request as Fill starts, not before. Slow, a binary parameter of Fill, opens V101 to 30 % only; Batch, an integer one, is the batch's number, which BatchInTank shows. FillLevel is Fill's process value, FilledLevel its report value. Draining's procedure Drain runs the pump with V102 open until the level is DrainLevel, a configuration parameter of Draining. LSHH101 aborts Filling (its Fault). Every block runs each 0.5 s, as a PLC task would. A POL's recipe is scripted in the services' inputs: batch 7 and a level of 1.2 m applied at 10 s, Filling started at 12 s and reset at 200 s, Draining started at 220 s and reset at 500 s. Each block's variables are named as the guideline's attributes: CommandExt, ProcedureExt, StateCur, CommandEn, VExt, ApplyExt, VOut.

**Try it.** Run it in Simulate and plot Filling.StateCur, Draining.StateCur and lt101.PV. Set TargetLevel's VExt to 1.5: Fill runs on until 1.5 m. Set Slow's Start to true: the feed is 30 % of its flow, Fill is still running when the recipe resets Filling at 200 s, and the reset is not taken: Execute takes Stop, Hold, Pause, Restart and Abort, not Reset (its CommandEn, 856).

**What you should see.** Filling is Starting at 12 s (StateCur 8) and in Execute from 12.5 s (64, CommandEn 856). The feed runs at 7.84 kg/s, Kvs 20 on 2 bar: 28.3 m³/h. The level reaches 1.2 m at 132 s: Completing (65536), at 132.5 s Completed (131072); with V101 closing over its travel time, the level comes to rest at 1.24 m. Reset at 200 s, Filling is Idle (16) at 200.5 s. Draining is in Execute from 220.5 s, its pump runs from 221.5 s (its motor's start), and it is Completed at 385 s, the level at rest at 0.19 m. Batch's VOut is 7 from 12 s on.

[Download DosingPEA.mo](DosingPEA.mo){ download="DosingPEA.mo" }
