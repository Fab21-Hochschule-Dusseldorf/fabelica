# Stations in 3D

Stations of the library's [Handling](../reference/library.md#handling) parts: conveyors, cylinders, swivel drives and grippers, placed by their frames, moved by their valves, their end switches back to the program. Run one with the 3D view open (the cube in the toolbar): each part is drawn as its parameters make it, and moves as the run goes.

## Pick and place by a step chain {#pickandplace}

![The PickAndPlace diagram: on the left the three commands made from the step chain's steps (turn, lower, grip); in the middle the swivel drive, the cylinder hanging from its arm and the gripper at its rod, their end switches to the step chain on the right; below them the world and the two conveyors, each placed by a rotation](../img/examples/PickAndPlace.png)

**The station.** A swivel drive stands at the floor's origin, its arm 450 mm up and 250 mm long; from the arm's end hangs a cylinder of 100 mm stroke with a parallel gripper at its rod. Two conveyors of 700 mm run along y, their belts' tops 80 mm up: the infeed ends below the arm at home, the outfeed starts below it turned by 180°. A StepChain of eight steps is the program: 1 lower, 2 grip, 3 raise, 4 turn, 5 lower, 6 release, 7 raise, 8 turn back, each step on when the end switch of what it moved says so. Three expressions make the valves' commands from the active steps (lower in steps 1, 2, 5 and 6, grip in 2 to 5, turn in 4 to 7), and the chain starts again when it is done. STEP is the step, an Integer for the PLC.

**What it shows.** Kinematics in Modelica, the looks beside it. The parts are joints of Modelica.Mechanics.MultiBody, driven where their valves tell them in the times set: kinematic, whatever they carry. Where each stands is the model's own frames: the world, and a FixedRotation for each conveyor. Each part's look is an OpenSCAD file of the library, made with the part's parameters, so a shorter Stroke draws a shorter cylinder. The 3D view's panel shows each moving part's mass worked out of its look (the rod in steel, the arm in aluminium); "Into the model" writes it into the part's Body.

**Try it.** Run it in Real time with the 3D view open. Set lift's Stroke to 60: the cylinder is drawn shorter and the gripper stays higher, and a round still takes 4.4 s (the cylinder's times are set, not its speed). Set swivel's TTurn to 3 s: a round takes 8.4 s. Click "Into the model" beside lift.rod: its Body gets the mass of its look.

**What you should see.** A round takes 4.4 s: lowering and raising 0.5 s each (200 mm/s), gripping and releasing 0.2 s each, turning 1 s each way (180°/s), and it starts over at once. The gripper's flange is 275 mm above the floor at home, 175 mm lowered, and turned it is 250 mm on the other side of the column. The 3D view gives the rod 0.198 kg (its rod and piston in steel) and the arm 0.694 kg, where the model starts with estimates of 0.155 kg and 0.6 kg.

[Download PickAndPlace.mo](PickAndPlace.mo){ download="PickAndPlace.mo" }

## An indexing station: a rotary table on a linear axis {#indexingstation}

![The IndexingStation diagram: the world, the linear axis and the rotary table on its carriage; on the left the two targets made from the step chain's steps; the axis's and the table's InPosition to the step chain on the right](../img/examples/IndexingStation.png)

**The station.** A servo linear axis of 400 mm stroke lies on the floor along x; on its carriage stands a rotary indexing table of 300 mm. A StepChain of four steps is the program: 1 out to 300 mm, 2 a quarter turn, 3 back to 0, 4 turn back, each step on when the axis or the table says it is in position. Two expressions make the targets from the active steps (the axis out in steps 1 and 2, the table turned in steps 2 and 3), and the chain starts again when it is done.

**What it shows.** Assemblies that carry each other: the table is placed on the axis's frame_b, so it rides with the carriage, and its plate turns with its own frame_b. Each draws its own look from an OpenSCAD file of the library, its rail and carriage, its housing and plate, each at its frame. A servo's target is a number, not a valve: the axis goes where it is told at up to its speed and slows over its last bit.

**Try it.** Run it with the 3D view open, then play it back from the bar under the diagram. Set axis.Speed to 500: the axis's steps take 0.72 s. Set table.Target's 90 (in quarter) to 180: a half turn, twice as long.

**What you should see.** A round takes 4.9 s: out 1.32 s (300 mm at 250 mm/s and its approach), a quarter turn 1.14 s (90° at 90°/s), back and turn back the same, and it starts over at once. The plate's top is 180 mm above the floor, 340 mm along x when the axis is out.

[Download IndexingStation.mo](IndexingStation.mo){ download="IndexingStation.mo" }

## A workpiece line: source, belt, light barrier, bin {#workpieceline}

![The WorkpieceLine diagram: the world and four FixedTranslations placing the belt, the source above it, the light barrier across it and the bin behind its end; a BooleanConstant runs the belt; on the right the outputs Blocked, Released and Collected.](../img/examples/WorkpieceLine.png)

**The plant.** Material flow: a WorkpieceSource lets a cube of 50 mm and 0.2 kg go onto a belt every 2 s, 100 mm from its start; the belt, 1.5 m long, carries it at 200 mm/s past a LightBarrier at 1 m into a WorkpieceSink, a bin behind its end. The workpieces are rigid bodies of Rapier, run beside the model: the belt carries them by its contact, the barrier sees each one, the bin takes it away. Each part sits where its frame is (world and FixedTranslation, z up, in m); its sizes are its parameters in mm. The model's outputs: `Blocked`, the barrier's; `Released` and `Collected`, the source's and the bin's counts.

**Try it.** Run it with the 3D view open: the cubes drop out of the source's magazine, ride the belt past the barrier's posts and fall into the bin; the bar under the diagram plays the run back, the cubes with it. Plot `Blocked`, `Released` and `Collected`. Set belt.Speed to 400: the barrier sees each cube after 2.2 s and for half as long. Set source.Period to 0 and connect a pulse to source.Release: a cube at each rising edge. Set source.Arrivals to Exponential: the cubes come at random, 2 s apart on average, and the source waits while the last one still lies under it; run it from the command line with statistics and ten seeds, the first 5 s left out: `fabelica --mo-run WorkpieceLine.mo --warmup 5 --replications 10` ([Command line](../reference/command-line.md)).

**What you should see.** The barrier blocks 4.41 s after each release for 0.27 s (the cube's 50 mm and the beam's 5 mm at 200 mm/s); the first cube falls into the bin at 7.26 s. In 30 s the source lets 15 go and the bin takes 12: three are still on the belt. The run's log names the material flow (`material flow: Rapier, 1 belt, 1 source, steps of 4.2 ms`) and at its end how many are on their way, then its statistics: a throughput of 1440 an hour, a lead time of 7.258 s, 3.3 workpieces in the plant on average.

[Download WorkpieceLine.mo](WorkpieceLine.mo){ download="WorkpieceLine.mo" }

## A sorting line: a station, two kinds, a pusher {#sortingline}

![The SortingLine diagram: the world, the source, the belt, the station, the light barrier, the cylinder beside the belt on a FixedRotation, the chute and the two bins, each placed by its frame; above them the belt's run signal and the sorting logic, IntegerToBoolean, EdgeDetector, OnDelay and Latch, which drives the cylinder; on the right the outputs Sorted, Passed and Busy.](../img/examples/SortingLine.png)

**The plant.** A line of material flow with a station and a pusher ([Build a material flow](../how-to/material-flow.md) says how such a line is put together). A WorkpieceSource lets a cube go every 3 s on average (Arrivals exponential), 40 % of them of kind 2 (Share2), onto a belt of 2 m at 200 mm/s. At 0.6 m a Station holds each cube for 1.5 to 2.5 s (Times uniform) and lets it go; those that come meanwhile wait behind it on the running belt. At 1.3 m a LightBarrier tells the kinds apart (`Kind`); at 1.4 m a pneumatic Cylinder beside the belt, its axis across it and a pusher plate of 120 mm at its rod (Plate), pushes each kind 2 off the belt; it slides down a chute into a bin beside it. The chute is a Fixture: a shape of one's own, the STL file `chute.stl` beside the diagram, which is both its look and what the cubes meet. Kind 1 rides on into the bin behind the belt's end. The cylinder is the model's: an EdgeDetector on `Kind ≥ 2` starts an OnDelay of 0.48 s, the cube's way from the barrier to the plate (0.125 m at 0.2 m/s, less the 0.14 s the plate takes to reach it); then a Latch runs the cylinder out until its end switch `IsExtended` resets it. The material flow moves the plate where the model has the rod's end, and the plate pushes the cube. The barrier stands before the pusher, not at it: its posts would stand in the pushed cube's way.

**Try it.** Run it with the 3D view open: kind 2 is blue. Plot `Busy`, `Sorted` and `Passed`. Set station.ProcessTime to 3.5: the station becomes the bottleneck, a queue grows on the belt in front of it, and the source holds back when it reaches its place. Set station.MTBF to 10 and station.MTTR to 5: the station fails now and then (`station.Down`). Set station.SetupTime to 2: at each change of kind it sets up for 2 s first (`station.Setup`); with 40 % of kind 2 at random, a fifth of the time goes into setting up and it finishes 17 instead of 19. From the command line, with statistics over ten seeds: `fabelica --mo-run SortingLine.mo --warmup 10 --replications 10` gives each station's shares of the time busy, blocked, starved and down, the throughput and the lead time, each with its 95 % confidence interval.

**What you should see.** With the seed 1 in 60 s the source lets 21 go; the side bin takes 6, all of kind 2, the end bin 12, all of kind 1; 3 are on their way at the end. The station finishes 19 and is busy 61 % of the time, starved 39 %, never blocked: nothing holds up what it lets go. The run's log ends with a line for the station.

[Download SortingLine.mo](SortingLine.mo){ download="SortingLine.mo" } and its chute, [chute.stl](chute.stl){ download="chute.stl" }, beside it

## Two stations and a buffer: blocked, starved, the throughput {#bufferline}

![The BufferLine diagram: the world, the source, the belt, the first station, the buffer, the second station, the bin and the workers, each placed by its frame; the belt's run signal; on the right the outputs Level, Full and Finished.](../img/examples/BufferLine.png)

**The plant.** The classic of the material flow: a flow line of two stations whose times vary, and a buffer between them. A WorkpieceSource lets a cube go every second onto a belt of 1.5 m at 200 mm/s, more than the line takes: the first station never waits for work from outside. At 0.4 m the first Station holds each cube for a time drawn exponential with a mean of 2 s, at 0.9 m the second the same. Between them, from 70 mm behind the first station's place, a Buffer of 400 mm with Capacity 3: the cubes queue on it in front of the second station, and while three are on it its gate holds the next at its entry. That one stands right behind the first station, so the first station cannot let go the one after it: it is *blocked*. When the second station has emptied the buffer it waits for work: it is *starved*. The bin behind the belt's end takes them. Each station needs a worker (`WorkerPool = 1`) of the two Workers beside the belt: one for each, so neither waits.

**Try it.** Run it with the 3D view open and plot `Level` and `Full`. Then compare capacities with statistics over ten seeds: `fabelica --mo-run BufferLine.mo --warmup 30 --replications 10 --param buffer.Capacity=1`, then 3 and 6. A larger buffer decouples the two stations: the first is blocked less, the second starved less, and the line finishes more per hour; each cube spends longer in the buffer. Make the times fixed (`Times = Fabelica.Handling.Distribution.Fixed` for both): with no variation a buffer gains nothing. Make the second station slower (`ProcessTime = 2.5`): it is the bottleneck, the buffer is full most of the time, and a larger one does not help. Give the two stations one worker (`--param workers.Count=1`): the worker becomes the bottleneck, at work 99 % of the time; each station waits for it 44 % of the time (`waiting`), and the line finishes 873 ± 38 per hour.

**What you should see.** With the seed 1 in 300 s the first station finishes 120, the second 114, 1368 per hour; the first is blocked 13 % of the time, the second starved 28 %. The buffer holds 1.76 on average and is full 36 % of the time; a cube spends 4.4 s on it, 2 s of them riding its 400 mm. Over ten seeds after a warm-up of 30 s:

| Capacity | per hour | first blocked | second starved | in the buffer | full | time in it |
|---|---|---|---|---|---|---|
| 1 | 1145 ± 44 | 29 % | 36 % | 0.85 | 85 % | 2.7 s |
| 3 | 1340 ± 67 | 16 % | 23 % | 2.03 | 48 % | 5.5 s |
| 6 | 1439 ± 56 | 9 % | 18 % | 3.81 | 31 % | 9.5 s |

Both stations are starved a little even with a large buffer: after each let-go the next cube has to move up 50 mm, a quarter of a second at the belt's speed.

[Download BufferLine.mo](BufferLine.mo){ download="BufferLine.mo" }

## Two lines merged onto one belt by turns: stoppers and the model's logic {#mergingline}

![The MergingLine diagram: the world, the main belt with line A's source and stopper, line B's belt on a FixedRotation with its source and stopper, the guide and the bin, each placed by its frame; the belts' run signal; on the right the output Collected.](../img/examples/MergingLine.png)

**The plant.** Two lines join: line A starts on the main belt (2 m at 200 mm/s), line B's belt meets it at a right angle at 0.85 m, its end at the main belt's side; a Guide along the far side keeps what comes from line B on the main belt. Each source lets a cube go every 5 s on average (exponential). Before the junction each line has a Stopper: while its `Stop` is 1 it holds the cube that reaches it, and those behind wait on the belt. The model's own logic (its Text) lets one go at a time: when the junction is free, `Gap` seconds after the last release, and a stopper holds one, it opens that stopper until it holds none (`openA`, `openB`); where both wait, the line whose turn it is goes (`last`, by turns). That is a PLC's job written in Modelica: a decision in a `when`, the stopper held open until the cube has left it.

**Try it.** Run it with the 3D view open and watch the stoppers take turns. Plot `stopA.Holding` and `stopB.Holding`. Let both lines go faster, a cube every 3 s (`--param sourceA.Period=3 --param sourceB.Period=3`, ten seeds with `--warmup 30 --replications 10`): the junction takes at most one every 2 s, 1800 per hour, and the line finishes 1841 ± 23 per hour; the queues grow back, line B's so long that it pushes cubes off its belt, which has no guide (8 a run). Shorten the gap to 1.5 s (`--param Gap=1.5`): 2297 ± 76 per hour and no queue to the sources; look in the 3D view whether the cubes still pass the junction apart. Give line A priority instead of turns: `last = if stopA.Holding then 1 else 2`.

**What you should see.** With the seed 1 in 300 s line A lets 50 go and line B 63; the bin takes 112, one is on its way at the end, none falls off. The line finishes 1344 per hour, a cube takes 13.0 s from its source to the bin.

[Download MergingLine.mo](MergingLine.mo){ download="MergingLine.mo" }

## Bottles filled on a belt: a workpiece class and a filler {#bottlefilling}

![The BottleFilling diagram: the world, the source, the belt, the filler, the check barrier, the bin, the tank and the fittings under it, each placed by its frame; above them the belt's run signal and the filling logic, three expressions: the target, the valve's flow and when a bottle is full; on the right the outputs Filled and Checked.](../img/examples/BottleFilling.png)

**The plant.** Bottles instead of cubes: the WorkpieceSource's `Workpiece = "Fabelica.Handling.Bottle"` names a class of workpieces, which is not placed itself. Its parameters say its shape to the physics (a cylinder standing, 60 mm across, 150 mm high), its mass and what it holds (250 ml); its look is a glass with its content. A bottle every 5 s, 30 % of kind 2, rides a belt at 150 mm/s to a Filler at 0.7 m, which holds it while the model fills it: `fill`, the valve, gives 50 ml/s while the bottle holds less than its target, 250 ml, a kind 2 half of it; `full` lets it go once it is there. A LightBarrier at 1.4 m tells what each bottle holds (`Content`), the bin behind the belt's end takes them. Above the filler hangs its supply tank (Tank, its look alone: a plastic tank in its holder, water 150 mm deep in it), under its outlet a ball valve and the tube down to the filler (Fittings, their looks alone).

**Try it.** Run it with the 3D view open: each bottle stops under the filling head, fills up, rides on; the kind 2 ones are half full. Plot `Checked` and `filler.Content`. Make the valve slower (`fill`'s 50 to 25): the filler becomes the bottleneck, the bottles queue in front of it and the source waits. Let `full` hold a bottle longer than its target: what is more than 250 ml spills (the statistics' `spilled_ml`). A class of one's own: copy `Fabelica.Handling.Bottle` into the diagram's folder, change its parameters and its look (an OpenSCAD file of parts `glass` and `content`), and name it in `Workpiece`.

**What you should see.** In 60 s the source lets 12 go, the filler fills 11, the bin takes 9; `Checked` is 250 ml for kind 1 and 125 ml for kind 2. The filler holds a bottle 84 % of the time. No bottle tips over: a bottle is a cylinder standing on the belt, carried by friction as a cube is.

[Download BottleFilling.mo](BottleFilling.mo){ download="BottleFilling.mo" }

## Bottles dosed by the lab rig as an FMU {#labrigfilling}

![The LabRigFilling diagram: below, the bottling line of BottleFilling, each part placed by its frame: the world, the source, the belt, the filler, the check barrier, the bin; above them the dosing logic, four expressions: need, what the held bottle still needs, pump, the pump's voltage, drain, the drain valve, and full, which lets a bottle go; the lab rig as an FMU block, LabRig, its inputs VIN and V2_POS, its outputs XFLOW and XLEVEL, and rate, its flow into the filler; on the right the outputs Flow, Filled and Checked.](../img/examples/LabRigFilling.png)

**The plant.** The bottling line of [Bottles filled on a belt](#bottlefilling), its filler fed by the laboratory rig of [A laboratory rig for flow and level](tanks-and-levels.md#levelflowrig), not as a diagram but as an FMU. `LabRig.fmu`, beside the diagram, is LevelFlowRig exported as an FMU of FMI 3.0 (File → Export FMU (FMI 3.0)…, renamed), with binaries for Windows, macOS and Linux. In the diagram it is a block, `rig` ([Use an FMU as a block](../how-to/fmu-block.md)): its inputs VIN, the pump's voltage, and V2_POS, the drain valve; its outputs XFLOW, the flow meter (1 V for 2 ml/s), and XLEVEL; its parameters the rig's. Its own code steps it beside the model, a step each 10 ms. A bottle every 8 s rides to the filler, where the rig's gear pump doses it 50 ml (`Dose`). `need` is what the held bottle still needs; `pump` gives 10 V while that is more than 8 ml (`Slow`), then 4.5 V, and switches off once it is 1 ml (`Coast`), which the pump still delivers as it runs down. `rate`, the measured flow, flows into the bottle; `full` lets it go once it holds its dose and the flow has stopped. V2 stays open: the rig's measuring tank drains back into its store.

**Try it.** Run it with the 3D view open, and plot `Flow` and `filler.Content`: the full flow after the pump's dead time and run-up, the slow last millilitres, the flow running down. How long a bottle stands at the filler comes from the rig's model, not from a number in the line. Let a bottle come every 5 s (`source`'s Period): the filler is now the bottleneck, and the bottles queue in front of it. Change the rig itself: its parameters are the block's, so `rig(dead_T = 0.5)` gives it a dead time of 0.5 s, and each bottle gets 52.5 ml. Dose without the slow stage (`Slow` = 0): 54 ml, 0.2 s sooner; without stopping early (`Coast` = 0): 51.4 ml.

**What you should see.** In 60 s the source lets 8 bottles go, the filler doses 7, the bin takes 6. Each bottle gets 50.4 ml (`Checked`) and stands 6.0 s at the filler, three quarters of the 8 s between two bottles.

[Download LabRigFilling.zip](LabRigFilling.zip){ download="LabRigFilling.zip" }: the model, [LabRigFilling.mo](LabRigFilling.mo){ download="LabRigFilling.mo" }, and the FMU, which it needs beside it.

## Bottles through a star wheel on a rotary indexing table {#starwheeltransfer}

![The StarWheelTransfer diagram: the world and the parts each placed by its frame: the source, the infeed belt with its two rails, the light barrier, the rotary table with the star wheel on its plate, the curved guide, the outfeed belt and the bin; above them the indexing logic, an expression, an on delay, a triggered add and its conversion to the table's target; on the right the output Transferred.](../img/examples/StarWheelTransfer.png)

**The plant.** A star wheel, as on a filling machine's turntable: the infeed belt pushes each bottle into a pocket of a StarWheel with 12 pockets, which sits on a RotaryTable's plate. Once the table is in position and the light barrier `waiting` sees the next bottle wait behind the one in the pocket, for 0.6 s, `turned` adds a pocket, 30 deg, to the table's target. A curved Guide round the wheel, low where the wheel and the belts take the bottles, keeps them in their pockets from the infeed round to the outfeed, which runs in under the last pocket and pulls each bottle out as its pocket comes round. Two straight guides keep the bottles on the infeed. The bottles stand on the plate and ride with it; its steel is smooth, what carries them is the pocket.

**Try it.** Run it with the 3D view open and watch a bottle go in at the left, round the front and out at the right. Raise the guide to 80 to 120 mm (`rim`'s Bottom and Top): the outfeed pulls the bottles' feet out while the guide holds them high, and 6 of them tip over and fall off. Give the bottles a cube's grip: copy `Fabelica.Handling.Bottle` into the folder with `Friction = 0.8` and name it in `source`'s Workpiece; the outfeed now grips harder than a bottle stands (0.8 against its radius over its centre of mass's height, 0.4), yet all 14 get through upright: the low guide holds each by its foot, under its centre of mass, where the pull cannot tip it. Lengthen `settled`'s delay to 1.5 s: the table waits longer for each bottle, 9 get through instead of 14.

**What you should see.** In 40 s the source lets 27 go, the bin takes 14, none falls; the table turns 23 pockets, 690 deg. Every bottle stands upright all the way.

[Download StarWheelTransfer.mo](StarWheelTransfer.mo){ download="StarWheelTransfer.mo" }

## Bottles from a belt off the wheel's axis: a lead-in {#starwheelentry}

![The StarWheelEntry diagram: the world and the parts each placed by its frame: the source, the belt, the channel along it, the lead-in, the dead plate, the rotary table with the star wheel, the guide ring; above them the belt's run and the table's target, a pocket on every 3 s](../img/examples/StarWheelEntry.png)

**The plant.** A star wheel's entry as the model factory's bottling station B1 has it: the belt does not run at the wheel's axis but past it, 100 mm off. Fab21 bottles (`Fabelica.Handling.Fab21Bottle`, 42.1 mm across) ride on it in a Channel, two profile rails 1 mm clear of them with end caps and brackets; the rail on the wheel's side ends before a LeadIn, whose tip stands 4 mm into their way from the other side. Each bottle slides along its flank and round its tip and is pushed over towards the wheel; the belt brings it on into the pocket waiting there. A StarWheel of two 2 mm sheets with U pockets of 45 mm, their mouths rounded by 8 mm, on a small RotaryTable turns a pocket on, clockwise, every 3 s. The bottles slide over a Plate, the dead plate, 1 mm below the belt's top, on four posts of slot profile 50 x 50 (Profile, its look alone), a wiring duct with its lid on the floor between two of them (WiringDuct), and a GuideRing between the wheel's sheets keeps them in their pockets: a ring of sheet cut straight 72 mm from the axis towards the belt, open there, so it stays clear of the bottles waiting on it and of the one the lead-in has pushed over.

**Try it.** Run it with the 3D view open and watch a bottle round the lead-in's tip and into its pocket. Take the lead-in out of their way, `toLeadIn`'s y from -0.11705 to -0.13405: the bottles go in as before, the belt alone brings them home at this angle of the wheel; a lead-in is for a wheel whose stations fix an angle the belt alone does not fit. Turn the wheel to 10 deg (`lift`'s angle): the pocket has gone on before the next bottle is home, and only two of the four pockets get one. Cut the ring at 77 mm instead (`ring`'s `Cut`): no bottle reaches a pocket, the one pushed over at the lead-in's tip meets the ring's end and stays there.

**What you should see.** In 14 s the source lets 10 go; the wheel turns four pockets, 120 deg, three bottles ride round in their pockets 150 mm from its axis and a fourth waits in the one at the entry; none falls. No bottle goes deeper than about 1 mm into a part, for a moment where the next one runs up (the run's statistics, `into_parts`).

[Download StarWheelEntry.mo](StarWheelEntry.mo){ download="StarWheelEntry.mo" }

## A filling turntable: fill, inspect, tag, reject {#fillingturntable}

![The FillingTurntable diagram: the world and the parts each placed by its frame: the source, the infeed belt with its rails, the proximity sensor over the infeed pocket, the rotary table with its star wheel and guide, the filler, the camera and the RFID head at 330 deg, the outfeed belt with the second RFID head and the reject cylinder over it, the two bins; above them the filling valve, the indexing logic, the verdict written to the tag and the reject logic; on the right the outputs Good and Rejected.](../img/examples/FillingTurntable.png)

**The plant.** The star wheel of [StarWheelTransfer](#starwheeltransfer) as a small filling station, as the model factory's bottling station B1 has it. A Proximity sensor 250 mm over the infeed pocket sees a bottle's top within its 150 mm (the wheel and the plate below are out of its range). A Filler at the front pocket with `Hold = false` fills the bottle standing in its pocket: `valve` gives 100 ml/s while the table stands, up to 250 ml. The table turns a pocket on once it is in position, a bottle is in the infeed pocket and the one at the filler is full, for 0.3 s. At 330 deg a Camera checks each bottle's kind and fill level, and an RFID head beside it writes the verdict to the bottle's tag (`verdict`: 1 good, 2 bad, a bottle of kind 2 or one not full). On the outfeed a second RFID head reads the tag; a bad one is pushed across the belt by a Cylinder into `rejected`, the good ones ride on into `good`. A quarter of the bottles are bad (`Share2`).

**Try it.** Run it with the 3D view open: the blue bottles are the bad ones; watch them filled like the others, then pushed off. Plot `seated.Distance` (100 mm while a bottle is in the pocket, 150 mm, its Range, while none is), `inspect.Content` and `reader.Data`. Make the valve slower (`valve`'s 100 to 50): the filler becomes the bottleneck, the table waits for it, and 5 bottles get through in 60 s instead of 11. Set `Share2` to 0.5: 5 are pushed off, all of them bad. Make the sensor inductive (`seated`'s `Principle = SensingPrinciple.Inductive`): it sees no glass, and the table never turns.

**What you should see.** In 60 s the source lets 24 go; 9 good bottles reach the end and the 2 bad ones that got that far are pushed off, none falls, none spills. Every bottle the camera sees at the standing table holds 250 ml.

[Download FillingTurntable.mo](FillingTurntable.mo){ download="FillingTurntable.mo" }

## A capping turntable: a gripper sets caps on the bottles {#cappingturntable}

![The CappingTurntable diagram: the parts of the filling turntable, and below them the capper: the proximity sensor at 300 deg, the cap magazine with its source, the swivel drive, the cylinder hanging from its arm and the gripper at its rod; on the right the capper's step chain, its commands to the drives made from its steps and the magazine's release.](../img/examples/CappingTurntable.png)

**The plant.** The [filling turntable](#fillingturntable) with a capper at 300 deg, between the filler and the camera, as B1 has it. Caps (`Fabelica.Handling.Cap`) come from a magazine, a WorkpieceSource on a small plate at a bottle's height. A Swivel on its column carries a Cylinder hanging from its arm and a Gripper at the cylinder's rod, as in [PickAndPlace](#pickandplace): once the table stands with a bottle at the capper (`atCapper`, a Proximity sensor looking in from the side), its step chain lowers the gripper onto the cap, grips, raises, turns, lowers onto the bottle, lets go, raises and turns back. A cap let go on a bottle's top, over its axis, joins it: the two ride as one, and the camera sees the bottle `Closed`. The table turns on only once the bottle at the capper is capped (`chain.Done`). The verdict now also calls a bottle without its cap bad.

**Try it.** Run it with the 3D view open and watch the arm take a cap from the magazine and set it on the bottle in its pocket. Plot `chain.Step`, `inspect.Closed` and `reader.Data`. Make the arm slower (`swivel`'s TTurn 1 s to 2 s): the capper becomes the bottleneck, 8 bottles get through in 90 s instead of 11.

**What you should see.** In 90 s the source lets 23 bottles go and the magazine 15 caps; 9 good bottles, each with its cap, reach the end, and the 2 bad ones that got that far are pushed off; none falls. The camera sees every bottle at the standing table full and closed.

[Download CappingTurntable.mo](CappingTurntable.mo){ download="CappingTurntable.mo" }

## The bottling station B1 of the model factory {#b1station}

![The bottling station B1 in the 3D view during a run, seen from the front between its posts: the tank and its valves over the filling unit on the left, the capping unit's gripper setting a cap in the middle, the rotary-linear unit with its cap gripper on the right, the rotary indexing table with its star wheel, guide ring and bottles below them, the belts in front.](../img/examples/B1Station.png)

**The plant.** The bottling station B1 of the Fab21 model factory of Hochschule Düsseldorf, put together from the library's [Handling](../reference/library.md#handling) parts with the parameters its CAD data has: the frame of slot profiles with its fasteners, the belts, the rotary indexing table with its star wheel, guide ring and lead-in, the laser and reflex sensors, the RFID heads, the rotary-linear unit (a Swivel and a Cylinder, Look RotaryLinear) with its cap gripper (Gripper, Look Cap), the holder under the table (Look Parallel), the filling unit's linear drive (Cylinder, Look Slide), the tank with its fittings, the wiring ducts. Most of them are the ready-made classes of [`Fabelica.Handling.Fab21`](../reference/library.md#fabelica-handling-fab21), each a class of the library with B1's values, so that a part differs only where it does (a sensor's clamp turned, the front belt longer). The bottles are `Fabelica.Handling.Fab21Bottle`, their caps `Fabelica.Handling.Fab21Cap`. What only B1 has is in its package B1 (`B1.mo`, its OpenSCAD files in `Resources/`): the inspector camera, the station's own plates, brackets and enclosures, the filling unit's parts. The guides are a Fixture of an OpenSCAD file, which fabelica reads itself and gives the physics as native shapes. Physics and look know the same places: each part stands, and each station works, where the CAD has it.

**How it runs.** The table stops twice a turn. At its entry stop a bottle comes off the front belt into the pocket there (`bg4`). At its outlet stop its pockets stand under the stations: the filler fills the bottle under its hose, the capping unit takes a cap from its magazine and sets it on the next bottle (a linear drive, a hoist and a gripper of the library, standing in: the cap station is not part of B1), the holder under the table grips the bottle at the screwer while the rotary-linear unit lowers its gripper onto the cap and turns it, and the camera checks the bottle at the quality check; the bottle in the outlet pocket leaves onto the front belt, a bad one onto the reject profile.

**Try it.** Run it with the 3D view open; the station's look takes a few seconds to be made. Plot `table.Turned`, `filler.Content` and `screwHoist.Travel`, and watch the filler, the capping unit and the screwer at the outlet stop. Right-click the star wheel in the 3D view and choose **Export as STEP…**: its OpenSCAD file as an exact solid.

**What you should see.** In 120 s the source lets 30 bottles go and the magazine 15 caps; the station is slower, so the bottles queue on the infeed. The filler fills 16, 14 get their caps, and the first 8 leave capped onto the front belt, some 67 s after they were let go; none falls, none spills.

The HSD logo on the inspector camera (in `Resources/camera.scad`) is a mark of Hochschule Düsseldorf and not under fabelica's licence.

[Download B1Station.zip](B1Station.zip){ download="B1Station.zip" }: the model, [B1Station.mo](B1Station.mo){ download="B1Station.mo" }, its package B1 and its OpenSCAD files in Resources/, which the model needs beside it.

## A mobile robot carries workpieces between stations {#mobilerobottransfer}

![The MobileRobotTransfer example in the 3D view during a run: on the left belt A with its source at its start, a cube on it; in the middle the mobile robot, a round body on the floor with a belt on its top, driving across with a cube on its belt; on the right belt B and the bin behind its end.](../img/examples/MobileRobotTransfer.png)

**The plant.** Two stations' belts 1.5 m apart, and a `Fabelica.Handling.MobileRobot` between them: a robot that drives over the floor along a route of waypoints (`X`, `Y`, `Heading`), omnidirectionally, and carries a belt on its top. At waypoint 1 it stands docked at belt A's end, its belt's top as high as belt A's; at waypoint 2 at belt B's start. The source lets a cube go onto belt A every 8 s; a light barrier at belt A's end holds the belt while the robot is not there to take the cube. Docked at A, the robot's belt runs (`Run`) and takes the cube on; once it has been on for 1.5 s (`loaded`, an on-delay of its `Present`), `Target` goes to 2 and the robot drives across, its belt carrying the cube along. Docked at B, its belt gives the cube off onto belt B, which carries it into the bin; with the cube off, `Target` goes back to 1.

**Try it.** Run it with the 3D view open and watch the cube ride across on the robot. Plot `robot.PosX`, `robot.PosY` and `robot.Present`. Give the robot a waypoint between the two (`X = {1205, 2000, 1395}`, `Y = {0, 300, 1500}`, `Heading = {0, 90, 0}`, `target`'s 2 to 3): it drives round it, turning as it goes, and back the same way. Make it faster (`Speed = 800`): it waits longer at belt A, the source being slower than it.

**What you should see.** In 40 s the source lets 5 cubes go; the robot takes the first at about 6 s, is at belt B at about 10 s, and the bin has it by 18 s; 2 in the bin by the end, none falls.

[Download MobileRobotTransfer.mo](MobileRobotTransfer.mo){ download="MobileRobotTransfer.mo" }
