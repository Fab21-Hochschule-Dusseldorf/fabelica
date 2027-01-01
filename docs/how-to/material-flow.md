# Build a material flow

A material flow in fabelica is workpieces that come, ride, wait, are processed, sorted and taken away. They are rigid bodies of the physics engine Rapier, run beside the Modelica model: the belts carry them by friction, a station holds one while the ones behind it queue on the belt, a cylinder's rod pushes one off. The model sees them through sensors and counts and steers them through belts and cylinders, as a PLC would. Examples to start from: [WorkpieceLine](../examples/stations-in-3d.md#workpieceline) (a source, a belt, a light barrier, a bin), [SortingLine](../examples/stations-in-3d.md#sortingline) (a station, two kinds, a pusher), [BottleFilling](../examples/stations-in-3d.md#bottlefilling) (a class of workpieces, a filler) [StarWheelTransfer](../examples/stations-in-3d.md#starwheeltransfer) (a star wheel on a rotary indexing table, guides) [FillingTurntable](../examples/stations-in-3d.md#fillingturntable) (filled in the pockets, sensors, a camera, RFID, a reject) and [CappingTurntable](../examples/stations-in-3d.md#cappingturntable) (a gripper sets caps on the bottles).

Why the workpieces are bodies of a physics engine beside the model, and what follows from it, is [Material flow beside Modelica](../explanation/material-flow.md). Shapes of your own CAD model, a star wheel, a guide, a chute: [Bring a CAD part into the material flow](cad-in-the-material-flow.md).

## The parts

All in the library's **Fabelica › Handling**:

| Part | What it does in the material flow | Tells the model |
|---|---|---|
| WorkpieceSource | lets a cube of Size and Mass go every Period s, at random (Arrivals) or at each rising edge of Release; of kind 1 or 2 (Share2) | Count |
| Conveyor | carries what lies on its belt at Speed while Run | |
| LightBarrier | sees what is in its beam; with an `Attribute` it tells that parameter of the workpiece's class | Blocked, Kind, Content, Value |
| Station | holds the workpiece that reaches its place for ProcessTime (Times), lets it go; fails (MTBF, MTTR); sets up for SetupTime where the workpiece's kind changes; with a WorkerPool it needs a worker of those Workers | Busy, Down, Count, Setup |
| Stopper | holds the workpiece that reaches its place while the model's Stop is 1, lets it go at 0; one at a time into a station, two lines onto one belt by the model's logic | Holding |
| Workers | Count workers, Pool their number: the stations of that WorkerPool share them, a free one to the station that asked first | Busy |
| Buffer | a stretch of the belt from its frame (Length, Width): counts the workpieces on it; with a Capacity its gate holds the next at its entry while that many are on it, those behind wait on the belt | Level, Full, Count |
| Filler | holds the workpiece that reaches its place while the model fills it (Fill, ml/s), lets it go at a rising edge of Release; with `Hold = false` it fills the one standing under it, which something else holds there (a star wheel's pocket) | Holding, Content, Kind, Count |
| Cylinder | its rod's end, with a pusher plate (Plate), pushes what is in its way; runs out while Extend | IsExtended, IsRetracted |
| WorkpieceSink | takes away what comes into its box, as a bin | Count |
| RotaryTable | its plate carries what stands on it, where the model turns it | InPosition, Angle |
| StarWheel | one or more sheets with pockets round their rim, round or U-shaped (parallel flanks, rounded mouths), the rim beyond the pitch circle where `OuterDiameter` says, a hub, holes for its look: on a RotaryTable's `frame_b` it carries a workpiece in each pocket round. The physics takes the same drawing as its look, without the holes | |
| Guide | a rail the workpieces slide along: straight, or curved round a star wheel; fixed or on a moving frame | |
| LeadIn | a nose at a belt's side, standing a few millimetres into the workpieces' way: one slides along its flank and round its tip, pushed over towards the other side, where a belt runs past a star wheel off its axis, towards the pocket that waits | |
| Channel | two profile rails along a belt, a workpiece's width and a little apart, each its own length (the one on a wheel's side ending sooner), with end caps; brackets for its look | |
| GuideRing | a flat ring of sheet round a star wheel that keeps the workpieces in its pockets, cut straight where a belt runs past (`Cut`), its ends' corners rounded; pillars for its look | |
| Plate | a dead plate the workpieces slide over where no belt carries them, its `Friction` | |
| Fixture | a shape of one's own, an STL file (`File`): its look and what the workpieces meet, as it is (a chute, a CAD star wheel with its pockets, a dead plate); fixed or on a moving frame; its `Friction` (0.1 for guides of smooth plastic) | |
| Proximity | a diffuse sensor along its x up to Range: optical, ultrasonic and capacitive see anything solid, inductive metal workpieces only (`Principle`) | Present, Distance |
| Camera | checks the workpiece in its field, a box over the place | Present, Kind, Content, Closed |
| Gripper | a rising edge of Close takes the workpiece between its fingers, which goes where the gripper goes; Close falling lets it go; let go on another workpiece's top, over its axis, it joins it (a cap on a bottle) | IsClosed, IsOpen |
| Rfid | reads the tag of the workpiece in its field; a rising edge of Write writes Value to it | Present, Uid, Data |
| LinearAxis, Swivel | their carriage and arm push and carry what is in their way, where the model has them | InPosition, Position; IsTurned, IsHome |

A diagram has a material flow where it places a WorkpieceSource.

## Workpieces of a class

A source lets cubes go of its own Size and Mass, or workpieces of a class its `Workpiece` names: `Workpiece = "Fabelica.Handling.Bottle"`, `"Fabelica.Handling.Fab21Bottle"` (the Fab21 model factory's bottle, 42.1 mm across, 76.6 mm high) or `"Fabelica.Handling.Cap"`, or a class of the diagram's folder. The class is not placed; its parameters say what the physics takes:

| Parameter | What it is |
|---|---|
| `Shape` | `WorkpieceShape.Cylinder` (standing) or `WorkpieceShape.Box`; without it, a cylinder where it has a `Diameter` |
| `Diameter`, `Height` (a cylinder) or `Length`, `Width`, `Height` (a box) | its size in mm |
| `Mass` | its mass in kg (empty) |
| `Volume` | what it holds in ml (a Filler fills it up to that, the rest spills); none: it holds all it gets, as a cube does |
| `Material` | `WorkpieceMaterial.Plastic`, `Glass` (the Bottle's) or `Metal`: an inductive sensor sees metal only; none: plastic |
| `Friction` | its friction, 0.3 for the Bottle (glass on steel, on a plastic belt); none: 0.8, a cube's. On what it meets the lower of the two counts. A tall workpiece on a belt that grips it harder than its radius over its centre of mass's height (0.4 for the Bottle) tips as the belt takes it |
| `EdgeRadius` | its edges' rounding in mm, a bottle's heel: 4 mm for the Bottle; none: 1 mm. It rides up onto a step lower than that, a belt lying on a plate |
| `BodyHeight`, `ShoulderHeight`, `NeckDiameter` | a bottle's shape, for its look: its body up to BodyHeight, a shoulder up to its neck; to the physics it is a cylinder of Diameter and Height |
| any other number | an attribute of its own: a LightBarrier whose `Attribute` names it gives it as its `Value` for the workpiece in its beam (`Attribute = "Priority"`), the model's logic decides by it |

A class of your own with attributes, in the diagram's folder:

```modelica
model Can "A can, of priority 3"
  extends Fabelica.Handling.Bottle(Diameter = 66, Height = 115, Volume = 330);
  parameter Real Priority = 3 "Its priority";
end Can;
```

A source with `Workpiece = "Can"` lets cans go; a LightBarrier with `Attribute = "Priority"` gives 3 as its `Value` while a can is in its beam, 0 while none is, and 0 for a workpiece of a class without it (a cube has none). An attribute is the class's: every workpiece of it has the same. What differs between the workpieces of one source is their kind (`Share2`) and what an RFID head writes to their tags.

Its look is its `shape3d`, an OpenSCAD file whose origin is the workpiece's bottom's middle, z up, of the parts `glass` (drawn as its `opacity` says) and `content` (drawn as full as the workpiece is). Copy `Fabelica.Handling.Bottle` and its `Bottle.scad` into the diagram's folder to make one of your own: the values written in the class are what the run takes (numbers, not expressions). Without one, the other parts are what they are without it: a conveyor's look, a cylinder's motion.

## Place the parts

Each part is placed by its MultiBody frame, `frame_a`, as a machine's parts are ([Build a machine in 3D](machines-in-3d.md)):

1. Place a **World** with `n = {0, 0, -1}`: gravity down along z, z up, as the Handling parts have it.
2. Connect each part's `frame_a` to the world through a **FixedTranslation**; its `r` is where the frame is, **in metres**, x along the belt. A part that is turned (a cylinder across the belt) gets a **FixedRotation** instead: `r` as before, its axis `n` and its `angle` in degrees (`n = {0, 0, 1}, angle = -90`: the part's x along the world's −y).
3. Set the parts' sizes, **in millimetres**: a conveyor's Length, Width and Height, a source's Size, a bin's Length, Width and Height.

Where each frame goes:

| Part | Its frame_a | For a belt whose top is 300 mm up |
|---|---|---|
| Conveyor | at its belt's start, on the floor; its belt along x | `r = {0, 0, 0}`, Height = 300 |
| WorkpieceSource | where a workpiece's bottom is let go, a little above the belt | `r = {0.1, 0, 0.305}` |
| LightBarrier | the beam's middle, the beam across the belt (its y), at a height the workpieces pass | `r = {1, 0, 0.325}` for a cube of 50 mm |
| Station | its place's middle on the belt's top, x along the belt | `r = {0.6, 0, 0.3}` |
| Cylinder | its housing's back; its rod runs out along its x | beside the belt, turned across it; its plate's middle at a workpiece's height |
| WorkpieceSink | the middle of its box's bottom | behind the belt's end, half the bin's length past it: `r = {1.65, 0, 0}` behind a belt of 1500 mm |
| RotaryTable | its foot; its plate's top Height above it | `r = {0, 0, 0.179}`, Height = 120: the plate's top 1 mm below the belt's, which lies on it |
| StarWheel | its middle, at its lowest sheet's underside, z its axis; its first pocket on its x | on the table's `frame_b`, through a FixedTranslation `r = {0, 0, 0.01}`: just above the plate |
| Proximity, Rfid | its face, its x towards the workpieces | over a pocket, facing down: a FixedRotation `n = {0, 1, 0}, angle = 90` turns its x down |
| Camera | its field's middle at its bottom, on the belt's or the plate's top | on the place it checks: `r = {0.13, -0.075, 0.3}` over a pocket |
| Fixture | its file's origin and axes, the file in metres; `File` a name beside the diagram (`chute.stl`), `modelica://Package/Resources/x.stl`, a path or `file:///…` | where the file's origin is to be: `r = {1.3, -0.08, 0.29}` for SortingLine's chute |
| Guide | straight: its start, the rail along its x; curved: its middle, the arc from its x on | a curved one round a wheel of Diameter 300: Radius = 183 (the rim, half a bottle of 60 mm, 3 mm), its frame on the wheel's axis at the plate's top |
| LeadIn | its tip, pointing along its x | at the belt's side, upstream of the wheel's reach, turned so its x points across the belt, its tip the millimetres into the workpieces' way it is to push them (a FixedRotation, `angle = 90`); the rail on that side ending at its base, the one on the other side before it |
| Channel | its start, on its middle line, at the belt's top; x along it | with the belt's frame, `r` the belt's start and its top: `{-0.7, -0.1, 0.3}` in StarWheelEntry |
| GuideRing | its middle, on the wheel's axis, at the plate's top; its cut along its x, towards its -y | on the wheel's axis, turned so its -y points to the belt |
| Plate | its top's middle | 1 mm below the belt's top, where the belt lies on it |

Open the 3D view (the cube in the toolbar) before the first run: every part stands where its frame puts it, and a part out of place shows at once.
A part of Fabelica.Handling or a Fixture with `Show3D = false` is not drawn there, all else the same: a source and a sink show nothing of the station, and a CAD look may show the belts, the axes and the grippers already.

## Which parts belong to the material flow {#what-the-material-flow-takes}

- The parts **at any depth of the model**: those the diagram places itself, those inside a placed model (a station of its own class), inherited (`extends`) or in an array (`line[2]`, `bins[3]`), each by its path (`a5.filler`, `line[2].barrier`); all of them in one world, so that a workpiece rides from one station's belt onto the next one's. A factory is a model of its stations:

    ```modelica
    model Factory
      Stations.A5 a5;
      Stations.B1 b1;
      Logistics.MobileRobot robot[3];
    end Factory;
    ```

    Each station class has a `frame_a` where it stands, its parts mounted on it; the factory places each on the World by a FixedTranslation. A part's parameters count as the factory gives them: `a5(source(Workpiece = "…"))`, a station class's `extends Station(belt(Speed = 150))`, over what the station's own declaration says. An array's size may be a number or a parameter (`robot[n]`, `n` as the factory sets it). Its elements may differ by an array of values, one for each: `Line line[2](belt(Speed = {100, 300}))` runs the first belt at 100 mm/s, the second at 300; with `each` all alike (`Line line[2](each belt(Speed = 200))`). Not taken: an array whose size is an expression to work out (`robot[2*n]`), a conditional or an `outer` part; the run's log names the sources, sinks, barriers and stations it left out, their outputs stay 0. A conveyor or cylinder left out is not named.
- The parts' places **at the run's start**: belts, sources, sensors (light barriers, proximity sensors, cameras, RFID heads), stations, fillers and bins stay where they were then. The machines' parts follow the model as it runs: a cylinder's housing and its rod end with its plate, a rotary table's plate, a linear axis's rail and carriage, a swivel's column and arm, a mobile robot (its belt on top carrying what lies on it as it drives), and a star wheel, guide or fixture on any of them (a cylinder on a moving carriage goes along, housing and plate).
- The parts' **housings, portals and posts**: a cylinder's housing, a station's portal and tool (its `Clearance` above the belt), a filler's column and filling head (160 mm above the belt), a barrier's posts are boxes the workpieces meet, as their looks are (a cylinder's housing moving with its frame): a part in the workpieces' way stops them or throws them off. One that reaches into a belt is said at the run's start (`material flow: pusher's housing reaches into belt`). A bin's walls and a source's magazine are not: a bin takes what comes into its box.
- **Edges**: a workpiece's edges are rounded by its class's `EdgeRadius` (a bottle's heel 4 mm, as a glass bottle's; a class without one and a source's cubes 1 mm). A workpiece at rest sinks a fraction of a millimetre into what it stands on: a sharp edge would catch at a belt's edge, the belt 1 mm thick on the plate (or level with it), and the workpiece tip; a rounded one rides up onto it, as a real bottle's heel does. A step higher than its rounding stops it.
- **Assemblies**: a workpiece a gripper lets go on another one's top, its middle within a quarter of that one's width of its axis and its bottom within 10 mm below to 30 mm above its top, is set straight on it and joined to it. The two ride as one, and a third set on them rides with them; sensors see the assembly as its lowest part (its kind, a bad one where any part is, its content, its tag), a camera says it is `Closed`, a bin takes it as one.
- A run **from a snapshot** starts with empty belts, the counts at 0.

## The step: what the model sees, and when

The model and the material flow meet once per step of the run, its **Interval** (the experiment's; 0.01 s in the examples). Within a step Rapier takes steps of its own, 1/240 s each.

- At a step's start the material flow reads the model: each belt's Run, each source's Release, each cylinder's rod end.
- At a step's end it sets the model's inputs: the counts, each barrier's Blocked and Kind, each station's Busy and Down. Blocked and Busy are 1 for the whole step where they were at any of its Rapier steps: a cube that passes a beam faster than the Interval is seen.
- A **Release** pulse shorter than the Interval can fall between two step starts and be missed: make it last a step or more (an EdgeDetector's Width), or set the source's Period instead.
- A **cylinder's plate** follows the rod a step later: from where the rod was at the step before to where it is at this step's start.

- Rapier's own step, 1/240 s, bounds what it sees: a workpiece that moves more than its own length and a beam's 5 mm in one of them, a short one on a fast belt (10 mm at 3 m/s), may pass a barrier unseen or a station without being taken.

A smaller Interval makes the coupling finer and the run slower.

## Read the statistics

`--mo-run` prints a diagram's material flow statistics as `flow` ([Command line](../reference/command-line.md)):

```sh
fabelica --mo-run SortingLine.mo --warmup 10 --replications 10
```

- `--warmup T` leaves the first T seconds out: every number of `flow` is of the time from `from` (the start plus T) to the run's end, `span` seconds long; `on_their_way` alone is a count at the end.
- `--seed N` draws the random arrivals, kinds, processing times and failures: the same seed, the same run.
- `--replications R` runs R seeds and gives each number's mean and its 95 % confidence interval.

A station's shares of the time add up to 1: `busy` (processing), `setup` (setting up for another kind), `waiting` (holding a workpiece while no worker of its WorkerPool is free), `blocked` (what it let go is held up by those ahead), `starved` (nothing to process) and `down` (failed). A station starts set up for kind 1; with a SetupTime a workpiece of the other kind waits that long first, and so does the next of kind 1 after it: few changes, little setup. A failure can come during a setup as well. A station keeps its worker from the setup until it lets the workpiece go, through a failure too; a worker is at a station as soon as it is free, with no way to walk. `workers` gives each Workers part's `utilization`: those working, on average, over its Count. A WorkerPool that names no Workers is said at the start, and that station works without a worker.

A buffer's `level` is how many were on it on average, `max_level` the most at once, `full` its share of the time with as many on it as its Capacity, `passed` how many left it over its end, `dwell_time` how long each of those was on it (`mean`, `max`). The workpieces on a belt keep their order: a buffer is first in, first out. Put it where something holds them up ahead, a station at its end: on a belt that runs free nothing waits, its level is the belt's speed and nothing more. Without a Capacity a queue grows back to the source; a long one pushes workpieces off the belt where no Guide or Channel keeps them on it (the log's *fell off*). A Capacity holds it at the buffer's entry instead, and the source waits (`sources`' `blocked`).

`into_parts` says, for each part a workpiece went into, how deep it went (`deepest_mm`), when (`at`) and in how many steps deeper than 2 mm (`steps`). A contact gives a fraction of a millimetre; more is a workpiece pressed where it cannot be: a queue jammed in a corner, a part in its way. The log says the parts it went into deeper than 2 mm for more than a moment, three steps of 1/240 s: a single step's depth is a contact's give at an impact, or measured where two of a part's convex pieces meet.

A RotaryTable stops where a workpiece holds its turn: when a part on its plate (a star wheel, a Fixture) is in a workpiece deeper than a tenth of the narrowest workpiece's width (6 mm for a bottle of 60), its `Blocked` is true and it stands, as its drive would at its torque limit, until the part is free again. A squeeze of a few millimetres, a workpiece only half in a pocket pushed into a guide ring, passes. The log says when. Without it, the wheel would turn through the workpiece.

## Troubleshooting {#when-it-does-not-do-what-you-expect}

| You see | Look at |
|---|---|
| The workpieces fall through the belt or drop from high above | the source's frame: just above the belt's top (Height, in mm, against `r`, in m) |
| Workpieces sink into a Fixture or fall through it | its file: a closed mesh, its faces wound one way (fabelica turns a mesh wound inward); thin walls of 1 mm or less let fast workpieces through: make them thicker |
| A proximity sensor is always Present | what is within its Range behind the workpieces: the belt, the plate, a star wheel's teeth; shorten its Range or move it, or make it inductive for metal workpieces |
| A barrier is never Blocked | its height: within the workpieces', above the belt's top; its beam across the belt, not along it (a FixedRotation turns it) |
| A station lets the workpieces pass | its frame on the belt's top and on the belt's line; its Width covers the belt |
| A buffer's Level stays 0 | its frame at its entry on the belt's top, x along the belt; its Width covers the belt |
| A cylinder runs out but pushes nothing | its plate's height and size (Plate), and when it runs out: the workpiece must be in front of the plate then (a barrier upstream and a delay, its way over the belt's speed, as SortingLine's OnDelay) |
| Workpieces stop at a part or are thrown off by it | its housing, portal or posts in their way: a barrier's post where a pusher pushes, a station narrower than the belt or its tool lower than the workpieces (`Clearance`), a cylinder too low |
| Workpieces tip over where a belt takes them from a plate or out of a pocket | a guide that holds them high while the belt pulls them low: put the guide at the height the belt and the wheel take them, and end it where the belt has them; the workpiece's `Friction`; a step where the plate meets the belt higher than its `EdgeRadius` |
| The table stops and its `Blocked` is true | the workpiece a part on its plate holds: in the 3D view where the table stands; a workpiece only half in a pocket's mouth, a guide in its way as it turns |
| The log says *workpieces into parts deeper than 2 mm* | where (`into_parts`'s `at`): a queue pressed into a corner, a workpiece wedged between a moving part and a fixed one |
| A pushed workpiece is not counted | the bin where it falls: beside the belt under its edge, wide enough for how far the plate throws it |
| The log says *reaches into belt* | a part's housing, portal or post in the belt: move it up or out to the side |
| The log says *left out* | a part in an array of a size to work out (`[2*n]`), a conditional or an `outer` one: give the array's size as a number or a parameter, the part unconditionally |
| The log says *its frame_a is not known* | the part is not connected to the World through a FixedTranslation or FixedRotation |
