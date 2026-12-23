# Bring a CAD part into the material flow

Use this when the workpieces of a [material flow](material-flow.md) meet a shape the library's parts do not have: a star wheel with the pockets of your station, a curved guide, a chute, a dead plate. A **Fixture** (Fabelica › Handling) takes an STL or STEP file, or an OpenSCAD file, and makes it both the part's look and the body the workpieces meet, fixed or moving with a frame. The rest of the CAD model, what the workpieces never touch, can stand beside it as a look alone.

The example [SortingLine](../examples/stations-in-3d.md#sortingline) has one: the pushed cubes slide down `chute.stl` into their bin.

## Export the shapes

1. Export each part the workpieces touch as an **STL file in metres**. Its origin and axes are where the Fixture's frame will be: a star wheel's origin on its axis, at its underside, z up. Parts that stand still can as well keep the station's coordinates and be mounted at its origin.
2. Make each part a **closed mesh, its faces wound one way** (outward). fabelica takes a body's faces as one-sided and turns a file wound inward as a whole, by its volume; of several parts in one file, each must be wound outward itself. A file that is no body, a surface, a sheet (its volume another from each point it is taken from), it takes as it is wound: a workpiece meets each face from its front, the side its corners go round counterclockwise, so export a surface's faces towards the workpieces.
3. **Colours** are optional: a binary STL may carry a colour for each face (Materialise Magics's way: the header's `COLOR=` and four bytes, each face's 15 bits of red, green and blue, red lowest, its top bit clear; VisCAM's and SolidView's way, blue lowest, top bit set, no `COLOR=`, is not read). Without them the Fixture's `Color` is its colour.
4. Leave out what the workpieces should not meet: sensors' bodies, brackets, cables. Put them, the frame, the panels and all else into a second file, the **look alone**.
5. Export it **level**, z up. A model turned by a fraction of a degree puts steps of a millimetre between a belt and a plate, and a turning part tilts against its axis.
6. Leave **thin sheets** out of the file where the workpieces touch their edge, a guide ring of 2 mm, a rail's narrow face, and place a **Guide** (Fabelica › Handling) of the same radius, height and arc instead: a mesh's thin edge pushes a workpiece by its faces' ways, up and down, and tips it. Make what the workpieces stand on **one flat face**: not one with patched holes, not one with a second face laid over it.

### Or take a STEP file

A Fixture's `File` can as well be the **STEP file** your CAD program writes (`.step`, `.stp`), in its millimetres, its origin where the Fixture's frame will be. OpenCascade, built into fabelica, reads its solids and meshes them within 0.1 mm; the physics then takes them as an STL file's triangles, so steps 2 to 6 hold for it too. Its colours are not read: the Fixture's `Color` is its colour. Meshing a large assembly takes a while at its first run; the mesh is kept until the file changes. As an STL file of more than 64 MB, a STEP file whose mesh is larger is refused, and one of more than 256 MB is not meshed at all. A STEP file can be a class's look as well, `shape3d(file = "Housing.step")`, and a FixedShape's `shapeType`.

## Or write the part in OpenSCAD

A Fixture's `File` can be an **OpenSCAD file** (`.scad`), its lengths in mm as OpenSCAD's are. fabelica reads it itself, no OpenSCAD needed, and the physics takes its shapes as they are, not as triangles:

- a `cube` a box, a `cylinder` a cylinder (a cone where one radius is 0), a `sphere` a ball, a `hull()` one convex body;
- a `linear_extrude` of an outline (`polygon`, `circle`, `square`, their unions, differences, `offset`) its convex pieces as prisms;
- a `difference` or an `intersection` cut in slabs, in the frame it is written in: a plate's holes and a profile's slots exact where they run along its axes, within 0.2 mm on a slope;
- outlines within 0.05 mm of OpenSCAD's own: a hole of `$fn = 96` a polygon of some 15 corners to the physics.

A plate of 80 × 40 × 5 mm with two holes:

```openscad
difference() {
    cube([80, 40, 5]);
    for (x = [15, 65])
        translate([x, 20, -1])
            cylinder(h = 7, d = 6, $fn = 64);
}
```

`include <…>` and `use <…>` find their files beside the one that names them. `Collision` is not this file's; its `Detail` is: the narrowest gap a workpiece goes into. Holes, slots and grooves narrower than that are closed for the physics: a profile's groove, a bolt hole, a cross bore. Its outer faces and wider pockets stay exact, and its outlines are kept within a fiftieth of it. Left at -1, it is a third of the narrowest workpiece's width, the same on any computer. 0 keeps all of it exact. The run's log says what it made of them: `material flow: wheel: its OpenSCAD file as 556 convex pieces (4 convex hulls, 552 prisms of outlines)`, 1289 exact, and the file's `echo` lines after it. The 3D view draws the file as OpenSCAD does, in its `color()`s; a colour's alpha (`color([0.8, 0.9, 1, 0.4])`, `color("white", 0.5)`) shows what is behind it, a tank's water through its wall.

Not yet read: `linear_extrude` with a `twist` or a `scale`, `text()`, `surface()`, `projection()`, `resize()`, an `import()` of anything but an STL file, a `polyhedron` or an imported STL inside a `difference` or an `intersection`, a `minkowski` of shapes not convex. The run stops and says the file and its line.

### Export a part as STEP or STL

The same file, as an exact solid for a CAD program: in the 3D view, right-click the part and choose **Export as STEP…** or **Export as STL…**. This works for a Fixture of an OpenSCAD file and for a part whose class has an OpenSCAD look; the file is made with the values the part is drawn with, in millimetres. Or without a window:

```sh
fabelica --shape-export wheel.scad --to wheel.step
fabelica --shape-export wheel.scad --to wheel.stl -D Pockets=12
```

STEP gets its faces exact: a cylinder a cylinder, a hole a cylindrical face, a `circle` and the hull of circles of one radius (a slot) arcs, an `offset(r = …)` OpenCascade's own rounding; STL is the solid meshed within 0.01 mm, a union's overlaps one body. What is not exact yet goes as polygons, planes in STEP: an `offset` of an outline with holes, a 2D hull of other shapes than circles of one radius. Not exported yet: a `hull()` of solids other than parallel cylinders of one radius and one length (a slot), `minkowski()`, a `polyhedron`, an imported STL, a scale that is not the same along each axis.

## Place them in the diagram

1. Put the files where the diagram finds them:
    - beside the diagram, named as they are: `File = "chute.stl"`;
    - in a package's `Resources` folder: `File = "modelica://MyStation/Resources/wheel.stl"`, the package `MyStation.mo` beside the diagram;
    - anywhere, by its path: `File = "/Users/me/cad/wheel.stl"` or `File = "file:///Users/me/cad/wheel.stl"`.
2. Place a **Fixture** for each part the workpieces meet and set its parameters:
    - `File`, as a String written out, not an expression;
    - `Friction`: 0.3 for steel, 0.1 for a guide of smooth plastic. Workpieces take the lower of theirs and the Fixture's;
    - `Collision`: `Mesh`, its triangles as they are; `Convex`, convex pieces of them, fast; or `Hulls`, each part's convex hull, fastest, what is hollow filled ([Keep it fast enough](#keep-it-fast-enough-for-real-time));
    - `Color`, where the file has none of its own.
3. Mount its `frame_a`:
    - a part that stands: to the World through a FixedTranslation, `r` where its file's origin is to be;
    - a part that moves: on the frame of what moves it, a star wheel on a RotaryTable's `frame_b`, a FixedTranslation between for its height.
4. Show the look alone with a **FixedShape** (MultiBody 3D › Visualizers) on the World: `shapeType = "modelica://MyStation/Resources/station.stl"`.
    Where it shows the belts, set `Show3D = false` on the Conveyors: their own frame, legs and motor would stand beside the CAD's. Sources and sinks too: they show nothing of the station. And on the Fixtures, where the look shows what they are cut from.
5. Open the 3D view (the cube in the toolbar): each file stands where its frame puts it, in its own colours or in its `Color`.

## Keep it fast enough for real time

A run takes its time from the triangles each workpiece has near it, at every step of the physics: a CAD part brings thousands, a profile's slots, its screws and chamfers. A station of 74 000 triangles took 6 minutes for 120 s of its run as a mesh, 40 s in convex pieces. To drive a real PLC the run must keep ahead of real time.

1. Give the Fixtures of what the workpieces meet `Collision = Convex`. Each part of the file, triangles joined at their corners, becomes convex pieces at the run's start:
    - a convex part (a post, a block) its convex hull;
    - any other (a rail with its slots, a channel, a corner plate, a star wheel's pockets) prisms of its sections, cut across the axis that gives the fewest, at each place along it where its outline changes, and split into convex polygons. Exact where its faces stand or lie, within 0.2 mm on a slope.
2. Read the run's log: `material flow: guides: its 73992 triangles as 14740 convex pieces (10 parts convex, 133 cut into prisms, 36 not closed as their hulls)`. A part that is not closed, a surface with no inside, has no sections to cut: it becomes its hull, which fills what is hollow. Close it in the CAD program, or give it a Fixture of its own of `Collision = Mesh`.
3. Leave out of the file what the workpieces never meet, or give it a Fixture of its own of `Collision = Hulls`: each part costs pieces near the workpieces, a slotted profile several where its hull is one.
4. Time the run without a window, against its `StopTime`: `time fabelica --mo-run station.mo`.

## Check it in a run

Run with the 3D view open and follow a workpiece through the parts you added. The run's statistics count what fell off (`fell_off`, [Read the statistics](material-flow.md#read-the-statistics)); a workpiece that tips shows lying in the 3D view.

| You see | Look at |
|---|---|
| Workpieces sink into the shape or fall through it | the mesh: closed, its faces wound one way; walls of a millimetre or less are too thin for a fast workpiece |
| Workpieces lean in under a guide that holds them high | the guide as a thin sheet in the mesh: a Guide for it instead ([step 6](#export-the-shapes)) |
| Workpieces are shoved aside where they cross a spot of the floor | a patched hole or a face laid over another there: make the floor one flat face |
| Workpieces step or tip where a belt meets a plate of the file | their heights: the export level, the belts' `Height` the plate's top |
| A workpiece stops at a corner of a curved guide | the channel's width against the workpiece's: a millimetre of play is too little, the workpiece wedges; a curve made of few facets holds it at a corner |
| Workpieces tip as a moving part pushes them | the gap under the moving part: at least 2 mm above what the workpieces stand on, or their edges catch under it; how fast it moves; a guide that holds them high while the part pushes them low |
| Workpieces catch on something that is not in their way at the real station | a body in the file that the CAD places a little off, a sensor's, a bracket's: move it into the look alone |
| Workpieces slip out of a star wheel's pockets | the guides' `Friction`: too smooth and nothing holds them back as the wheel starts and stops |
| The run is slower than real time | the Fixtures of `Collision = Mesh`: `Convex` instead; the parts near the workpieces that give many pieces ([Keep it fast enough](#keep-it-fast-enough-for-real-time)) |
| Workpieces stop or tip at a Fixture of `Collision = Convex` | a part the log counts as not closed, filled by its hull: close it, or into a Fixture of `Collision = Mesh` |
| The 3D view draws a pale box | the file cannot be read: its name, its folder, its format |
| The run stops: *its File is to name an STL or OpenSCAD file* | `File` is empty or an expression: write the name out |
| The run stops: *wheel.scad:12: …* | the OpenSCAD file at that line: what it says is not there, or not read yet ([Or write the part in OpenSCAD](#or-write-the-part-in-openscad)) |

The parts' frames, sizes and limits are as in [Build a material flow](material-flow.md); the files' formats are listed in [Files and folders](../reference/files.md#file-types).
