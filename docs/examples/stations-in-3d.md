# Stations in 3D

Stations of the library's [Handling](../reference/library.md#handling) parts: conveyors, cylinders, swivel drives and grippers, placed by their frames, moved by their valves, their end switches back to the program. Run one with the 3D view open (the cube in the toolbar): each part is drawn as its parameters make it, and moves as the run goes.

## Pick and place by a step chain {#pickandplace}

![The PickAndPlace diagram: on the left the three commands made from the step chain's steps (turn, lower, grip); in the middle the swivel drive, the cylinder hanging from its arm and the gripper at its rod, their end switches to the step chain on the right; below them the world and the two conveyors, each placed by a rotation](../img/examples/PickAndPlace.png)

**The station.** A swivel drive stands at the floor's origin, its arm 450 mm up and 250 mm long; from the arm's end hangs a cylinder of 100 mm stroke with a parallel gripper at its rod. Two conveyors of 700 mm run along y, their belts' tops 80 mm up: the infeed ends below the arm at home, the outfeed starts below it turned by 180°. A StepChain of eight steps is the program: 1 lower, 2 grip, 3 raise, 4 turn, 5 lower, 6 release, 7 raise, 8 turn back, each step on when the end switch of what it moved says so. Three expressions make the valves' commands from the active steps (lower in steps 1, 2, 5 and 6, grip in 2 to 5, turn in 4 to 7), and the chain starts again when it is done. STEP is the step, an Integer for the PLC.

**What it shows.** Kinematics in Modelica, the looks beside it. The parts are joints of Modelica.Mechanics.MultiBody, driven where their valves tell them in the times set: kinematic, whatever they carry. Where each stands is the model's own frames: the world, and a FixedRotation for each conveyor. Each part's look is an OpenSCAD file of the library, made with the part's parameters, so a shorter Stroke draws a shorter cylinder. The 3D view's panel shows each moving part's mass worked out of its look (the rod in steel, the arm in aluminium); "Into the model" writes it into the part's Body.

**Try it.** Run it in Real time with the 3D view open. Set lift's Stroke to 60: the cylinder is drawn shorter and the gripper stays higher, and a round still takes 4.4 s (the cylinder's times are set, not its speed). Set swivel's TTurn to 3 s: a round takes 8.4 s. Click "Into the model" beside lift.rod: its Body gets the mass of its look.

**What you should see.** A round takes 4.4 s: lowering and raising 0.5 s each (200 mm/s), gripping and releasing 0.2 s each, turning 1 s each way (180°/s), and it starts over at once. The gripper's flange is 275 mm above the floor at home, 175 mm lowered, and turned it is 250 mm on the other side of the column. The 3D view gives the rod 0.198 kg (its rod and piston in steel) and the arm 0.694 kg, where the model starts with estimates of 0.155 kg and 0.6 kg.

[Download PickAndPlace.mo](PickAndPlace.mo){ download="PickAndPlace.mo" }
