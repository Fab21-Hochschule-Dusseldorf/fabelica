# Bring a CAD part into the material flow

Use this when the workpieces of a [material flow](material-flow.md) meet a shape the library's parts do not have: a star wheel with the pockets of your station, a curved guide, a chute, a dead plate. A **Fixture** (Fabelica › Handling) takes an STL file and makes it both the part's look and the body the workpieces meet, fixed or moving with a frame. The rest of the CAD model, what the workpieces never touch, can stand beside it as a look alone.

The example [SortingLine](../examples/stations-in-3d.md#sortingline) has one: the pushed cubes slide down `chute.stl` into their bin.

## Export the shapes

1. Export each part the workpieces touch as an **STL file in metres**. Its origin and axes are where the Fixture's frame will be: a star wheel's origin on its axis, at its underside, z up. Parts that stand still can as well keep the station's coordinates and be mounted at its origin.
2. Make each part a **closed mesh, its faces wound one way** (outward). fabelica takes a body's faces as one-sided and turns a file wound inward as a whole, by its volume; of several parts in one file, each must be wound outward itself. A file that is no body, a surface, a sheet (its volume another from each point it is taken from), it takes as it is wound: a workpiece meets each face from its front, the side its corners go round counterclockwise, so export a surface's faces towards the workpieces.
3. **Colours** are optional: a binary STL may carry a colour for each face (Materialise Magics's way: the header's `COLOR=` and four bytes, each face's 15 bits of red, green and blue, red lowest, its top bit clear; VisCAM's and SolidView's way, blue lowest, top bit set, no `COLOR=`, is not read). Without them the Fixture's `Color` is its colour.
4. Leave out what the workpieces should not meet: sensors' bodies, brackets, cables. Put them, the frame, the panels and all else into a second file, the **look alone**.
5. Export it **level**, z up. A model turned by a fraction of a degree puts steps of a millimetre between a belt and a plate, and a turning part tilts against its axis.
6. Leave **thin sheets** out of the file where the workpieces touch their edge, a guide ring of 2 mm, a rail's narrow face, and place a **Guide** (Fabelica › Handling) of the same radius, height and arc instead: a mesh's thin edge pushes a workpiece by its faces' ways, up and down, and tips it. Make what the workpieces stand on **one flat face**: not one with patched holes, not one with a second face laid over it.

## Place them in the diagram

1. Put the files where the diagram finds them:
    - beside the diagram, named as they are: `File = "chute.stl"`;
    - in a package's `Resources` folder: `File = "modelica://MyStation/Resources/wheel.stl"`, the package `MyStation.mo` beside the diagram;
    - anywhere, by its path: `File = "/Users/me/cad/wheel.stl"` or `File = "file:///Users/me/cad/wheel.stl"`.
2. Place a **Fixture** for each part the workpieces meet and set its parameters:
    - `File`, as a String written out, not an expression;
    - `Friction`: 0.3 for steel, 0.1 for a guide of smooth plastic. Workpieces take the lower of theirs and the Fixture's;
    - `Collision`: `Mesh`, its triangles as they are, or `Hulls`, each part's convex hull ([Keep it fast enough](#keep-it-fast-enough-for-real-time));
    - `Color`, where the file has none of its own.
3. Mount its `frame_a`:
    - a part that stands: to the World through a FixedTranslation, `r` where its file's origin is to be;
    - a part that moves: on the frame of what moves it, a star wheel on a RotaryTable's `frame_b`, a FixedTranslation between for its height.
4. Show the look alone with a **FixedShape** (MultiBody 3D › Visualizers) on the World: `shapeType = "modelica://MyStation/Resources/station.stl"`.
    Where it shows the belts, set `Show3D = false` on the Conveyors: their own frame, legs and motor would stand beside the CAD's. Sources and sinks too: they show nothing of the station.
5. Open the 3D view (the cube in the toolbar): each file stands where its frame puts it, in its own colours or in its `Color`.

## Keep it fast enough for real time

A run takes its time from the triangles each workpiece has near it, at every step of the physics: a CAD part brings thousands, a profile's slots, its screws and chamfers. A station of 74 000 triangles took 6 minutes for 120 s of its run; split as below, 72 s. To drive a real PLC the run must keep ahead of real time.

1. Split what the workpieces meet into two files, in the CAD program or a script:
    - the parts that are **convex towards the workpieces**: a rail, a post, a plate, a block. Their slots and screws on the far side do not matter;
    - the parts **hollow towards them**: a channel in one piece, a curve, a corner plate, a star wheel's pockets. A flat one can join the first file cut into convex pieces: its outline, at each height where it changes, split into convex polygons, each a prism of its own whose corners touch no other's. A star wheel of 9 500 triangles became 199 such prisms.
2. Give the first file a Fixture with `Collision = Hulls`. Each of its parts, triangles joined at their corners, becomes its convex hull: one body to the physics, exact on its convex sides. The run's log says how many: `material flow: guides: its 68310 triangles as 163 convex hulls`.
3. Give the second a Fixture with `Collision = Mesh`, the default, and as few triangles as the shape allows.
4. Test the split before you trust it: no part's hull may reach into a workpiece's way, a disc of its radius about its path from the belt's top to its own top. Test every millimetre of height: a plate of 5 mm lies between two coarser ones.
5. Time the run without a window, against its `StopTime`: `time fabelica --mo-run station.mo`.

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
| The run is slower than real time | the triangles near the workpieces: the convex parts in a Fixture of `Collision = Hulls` ([Keep it fast enough](#keep-it-fast-enough-for-real-time)) |
| Workpieces stop or tip at a Fixture of `Collision = Hulls` | a part hollow towards them, filled by its hull: into the file of `Collision = Mesh` |
| The 3D view draws a pale box | the file cannot be read: its name, its folder, its format |
| The run stops: *its File is to name an STL file* | `File` is empty or an expression: write the name out |

The parts' frames, sizes and limits are as in [Build a material flow](material-flow.md); the files' formats are listed in [Files and folders](../reference/files.md#file-types).
