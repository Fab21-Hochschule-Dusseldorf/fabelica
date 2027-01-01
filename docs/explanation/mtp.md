# MTP: a PEA, real or virtual

A process equipment assembly (PEA) after VDI/VDE/NAMUR 2658 is a plant module with its own control, which a process orchestration layer (POL) runs through services. What the POL knows of the PEA is in its Module Type Package (MTP): the services, procedures, parameters and values, and for each of their attributes the OPC UA node to read or write. fabelica makes a PEA of a diagram, in two ways, from the same blocks.

## A real PEA on a PLC, a virtual PEA in fabelica {#two-ways-one-mtp}

```
                       POL (recipe)
                           |
              OPC UA, as the MTP describes it
                /                          \
   real PEA: a PLC                   virtual PEA: fabelica
   the diagram's logic,              the whole diagram, plant and
   exported as ST / PLCopen,         logic, in real time behind
   with the PEA's frame              its own OPC UA server
         |
   OPC UA (fabelica a client)
         |
   the plant, simulated in fabelica
```

**Real**: the PEA's logic (its services, procedures, parameters, what each procedure does) is exported as Structured Text or PLCopen XML and runs on a PLC. The PLC's OPC UA server gives the POL the attributes. fabelica simulates the plant around the PLC, coupled to it as an OPC UA client.

**Virtual**: fabelica is the PEA. It runs the whole diagram in real time, and its own OPC UA server gives the POL the same attributes.

In both, the POL runs the same recipe with the same ids. Only three things in the MTP differ: the endpoint, the namespace and the template of the node ids. A POL can thus be put into service against the virtual PEA, before there is a PLC, and the recipe runs unchanged against the real one.


## The recipe

What the POL runs, a recipe, can be drawn in fabelica too: in the PEA's diagram, a sequence of [ServiceSteps](../how-to/mtp.md#a-recipe-in-the-peas-diagram), each connected to the procedure it calls, its values the procedure's parameters'. Simulated, the steps are the POL: they start the procedures, set their parameters and wait for their services to complete, so that the recipe and the PEA are tried together before a POL is there. For the PEA itself the recipe is no part: its code, its MTP and the run behind the OPC UA server leave it out, and say so, as there the POL calls. Exported as BatchML (B2MML's master recipe), the same recipe goes to the POL, its steps by the IDs of the procedures and parameters in the PEA's MTP: the MTP and the recipe are therefore exported from the same diagram. [Run a recipe against a PEA on a PLC](../how-to/recipe-on-a-plc.md) goes the whole way.

## The blocks

The library's [MTP](../reference/library.md#automationmtp) blocks are the guideline's data objects: Service (the state machine of sheet 4), Procedure, the service parameters, the views and the monitors (AnaMon, DIntMon, BinMon), and the operation elements, values the POL gives the PEA's logic (AnaMan, DIntMan, BinMan and their Int variants). Each block's variables are named as its attributes are: `CommandExt`, `StateCur`, `VExt`, `ApplyExt`, `VAHLim`. They are written for a PLC: services, procedures, parameters and BinMon run once a cycle `Ts`, as a PLC task does, and they go through fabelica's code export like any sampled block. Their C export gives cycle for cycle what the run gives.

## The attribute table {#one-table}

What the guideline says about each attribute is in one table in fabelica: its type in the MTP (a command a DWORD, a value a REAL), and how it behaves:

- **read**: the PEA's, the POL reads it (`StateCur`, `V`);
- **held**: the POL writes it and it stays (`VExt`, `VAHLim`); some start at the block's own value, a limit at its `AHLim`, until the POL changes it;
- **pulse**: the POL writes it, and the PEA sets it back to 0 once a cycle has taken it (a command, an Apply, a mode's request);
- **taken at the start**: a procedure chosen, set back to 0 as its service starts with it.

Everything that has to know the attributes reads this table: the MTP writer, the lifting of the attributes to the exported function block's inputs and outputs, the PLC's frame program, and fabelica's OPC UA server in a virtual PEA. The two ways cannot drift apart. The table's test holds it against the library's blocks.

## Acknowledging a command {#the-acknowledgement}

Sheet 4 has the POL send a command only once `CommandEn` enables it, and has the PEA acknowledge it by setting the command back to 0. That acknowledgement is not the block's but the job of whatever runs the block. On a PLC, the frame program does it after each call that went through. In a virtual PEA, fabelica's server does it after the cycle that took the command. Both do it after the same rule from the table. A POL that waits for the acknowledgement before its next command sees the same PEA either way.

## What is checked

- The library: the state machine through each of its transitions, parameters taking their Apply at once where their ApplyEn allows (a configuration parameter's not in a transient state), the modes and sources, the monitors; OpenModelica computes DosingPEA alike.
- The MTP: it is valid against CAEX 3.0's schema and carries the classes it names, so that an AutomationML tool resolves them; Recipol (RWTH Aachen's POL) reads it, with the fixes its [issues 8 to 11](https://github.com/rwth-iat/Recipol/issues) describe; a second export is byte for byte the first. Compared with the MTPs of MTPPy (TU Dresden), which follow an earlier edition of the guideline, it has the 2022 edition's classes and attributes.
- Virtual: Recipol runs a recipe on DosingPEA, fill to a level and then drain (`scripts/mtp-e2e.py`).
- Real: the same recipe on a soft PLC that runs DosingPEA's logic, the plant simulated in fabelica.

What is not checked yet: the MTP imported into a process control system besides Recipol. Sheet 3 follows its edition of 2020-09.

## What is not there yet

Of the active elements of sheet 3 the valves and drives are there, on/off and analog (BinVlv, AnaVlv, BinDrv, AnaDrv and their Mon variants, after its edition of 2020-09; the examples [DosingPEA](../examples/pea.md#dosingpea) and [StirredTankPEA](../examples/pea.md#stirredtankpea)), the PID controller (PIDCtrl, [LevelLoopPEA](../examples/pea.md#levellooppea)) and the lock views (LockView4, 8, 16), and the operation elements ([FillingStationPEA](../examples/pea.md#fillingstationpea)). Of sheet 4's service level there are transient states held until the logic is through (`Busy`), parameters synced with their service and applied service-wide, report values frozen, and process values in ([TransferPEA](../examples/pea.md#transferpea)); not yet a report value's MissedValue flag. Texts: each block's TagName and TagDescription, and a service's position texts and its questions with their answers, in the MTP's TextSet, by their numbers; the texts a block carries at run time, a binary block's VState0 and VState1, a lock view's In1Txt …, and the PEA's identity (PeaInformationLabel), as constant strings on the PLC and String nodes on the OPC UA server; not yet the elements whose text changes at run time (StringView, StringServParam, StringProcessValueIn, a service's InteractAddInfo filled by the logic: GALEC, the PLC code fabelica exports, knows no strings), nor events and alarms beyond what AnaMon, DIntMon and BinMon report. The operator picture of sheet 2 is in the MTP, made from the diagram: its plant parts, pipes and measurement lines, its controllers with their function lines, each valve, pump and indicator linked to the block it shows ([Its operator picture](../how-to/mtp.md#its-operator-picture)); its symbols' eCl@ss classes are not yet.
