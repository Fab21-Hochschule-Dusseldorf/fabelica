# Build a machine in 3D

A machine in fabelica is Modelica's MultiBody: bodies, joints and the forces between them, connected at their frames. The 3D view (the cube in the toolbar) draws it as it moves. For a first one step by step, see the tutorial [Build an inverted pendulum](../tutorial/pendulum.md).

## Find the parts

The library has a group of its own, **MultiBody 3D**, at its top, beside the Fabelica library. It holds the parts a machine is mostly made of:

| Group | Parts |
|---|---|
| Bodies | World, Body, BodyBox, BodyCylinder, BodyShape, PointMass, Fixed, FixedTranslation, FixedRotation |
| Joints | Revolute, Prismatic, Cylindrical, Universal, Spherical, Planar, FreeMotion |
| Drives of a joint's axis | a force or position of Translational, a torque or position of Rotational, to a joint's axis flange (`useAxisFlange = true`) |
| Forces | WorldForce, WorldTorque, Spring, Damper, SpringDamperParallel |
| Sensors | AbsolutePosition, AbsoluteVelocity, RelativePosition, RelativeAngles, CutForce |
| Looks | FixedShape, FixedFrame, FixedArrow, SignalArrow |

The quick search (double-click the diagram) finds them before the rest of the Modelica Standard Library: *spring* gives MultiBody's Spring first.

## Use the library's assemblies

The library's **Handling** package has whole assemblies, each a class of MultiBody parts with its own look in OpenSCAD that follows its frames as it moves, and the signals a PLC sees:

| Assembly | Told by | Tells |
|---|---|---|
| Conveyor | Run | how far its belt has moved |
| Cylinder | Extend | its end switches |
| Swivel | Turn | its end switches |
| Gripper | Close | its end switches |
| LinearAxis | Target, in mm | InPosition, Position |
| RotaryTable | Target, in degrees | InPosition, Angle |

Each is placed by its frame_a; what it carries mounts on its frame_b, which moves with it: a RotaryTable on a LinearAxis's carriage, a Cylinder hanging from a Swivel's arm. See [Stations in 3D](../examples/stations-in-3d.md) and the [library reference](../reference/library.md#handling).

## How parts look

Each part is drawn as MultiBody describes it: a Body as a cylinder and a sphere, a joint as a box or a cylinder, a Spring as a coil. A part with a `shapeType` parameter (FixedShape, BodyShape, FixedTranslation, FixedRotation) is drawn as that one says:

| `shapeType` | Drawn as | `extra` |
|---|---|---|
| `"box"`, `"beam"` | a box | – |
| `"cylinder"`, `"gearwheel"` | a cylinder | – |
| `"sphere"` | a sphere | – |
| `"cone"` | a cone | its end's diameter to its start's (0: a point) |
| `"pipe"`, `"pipecylinder"` | a tube | its hole's diameter to its own |
| `"spring"` | a coil | its windings |
| `"modelica://Package/path/file.stl"`, `"file:///path/file.stl"` (or `.step`) | the file's shape | – |

`length`, `width` and `height` size each one, along `lengthDirection` and `widthDirection` from `r_shape`; a FixedShape needs them set even for a file.

## Use a CAD file

Set a FixedShape's or a BodyShape's `shapeType` to a file:

- `"modelica://MyLibrary/Resources/Shapes/piston.stl"`: in the folder of package MyLibrary, as Modelica's resources are found;
- `"file:///Users/me/shapes/piston.stl"`: anywhere.

STL (binary or text), OBJ and DXF (its 3DFACEs) are read. As Modelica says, the file's coordinates are in metres and in the part's frame: export it from your CAD program in metres, its origin where the part's frame is. With `extra = 1` the file is sized instead: its x by `length`, its y by `width`, its z by `height`. A STEP file (`.step`, `.stp`) is read as well, its solids meshed within 0.1 mm, in the millimetres its CAD program wrote, not in metres.

The part's `color` colours the whole file. A binary STL may have a colour for each face instead, as a CAD program exports a model's colours: its header's `COLOR=` and each face's 15 bits of red, green and blue (Materialise Magics's way; VisCAM's and SolidView's, without `COLOR=`, is not read); it is drawn in those, the part's `color` not laid over them. That workpieces meet a CAD shape, a star wheel, a guide, a chute, is [Bring a CAD part into the material flow](cad-in-the-material-flow.md).

The Modelica Standard Library's own resource files (its engine's DXF parts) are not part of fabelica: copy such a file beside your model and name it by your package or by `file:///`.

## Set it up in 3D

Before a run, the 3D view draws the model at its start: a moment after each edit it is run for no time and drawn anew.

![The IndexingStation in the 3D view alone: the rotary table selected on the linear axis's carriage, three arrows on it to drag it by; beside the view its properties, its Position (on axis.frame_b, x y z in metres) and its parameters Diameter, Height, Speed](../img/machines-in-3d/01-move.png)

- **Click a part** in the 3D view: it is selected in the diagram, and its properties are beside the view at once, also with the 3D view alone (**3D only**) and in a window of its own (**Own window**). What you change there goes into the model as any edit does; ++cmd+z++ takes it back.
- **Move it**: a selected part has arrows. Drag one, and the part moves along it, with what is mounted on it; let go, and the model is changed, once. Its properties' **Position** says where it sits in numbers, x y z in metres, in the axes of the frame that holds it (named above them; the world's, unless that frame is turned): type them, or drag the letter sideways (1 mm a pixel, with ++shift++ 10 mm).

    Moving a part sets the `r` of the FixedTranslation that holds it (the one whose frame_b its frame_a is on). Where none does, one goes between: `at_<part>`, a FixedTranslation with `animation = false`, beside the part in the diagram. That is all of it in the model.

- **Change a size**: drag a number parameter's name sideways, a Diameter, a Stroke; the look follows when you let go.
- **Its start, checked**: a start that does not run is said over the view, the last look that ran still drawn, and the parts the message names are marked orange. A start fixed once too often, a joint's angle fixed where the others decide it, names no part; the view then marks those that fix a start value of theirs (`fixed = true`): one of them less.

![The Modelica Standard Library's Fourbar1 with its slider's start fixed as well: over the view "Its start does not run" and "A start fixed once too often: j1, j2 fix a start value of theirs (fixed = true, marked orange)"; the four-bar drawn as it last ran, the joint j1 at its foot orange](../img/machines-in-3d/02-start.png)

## Export a run

A run's animation goes out of fabelica as a video or as a 3D scene: right-click the 3D view after a run, **Export animation…**. Choose:

- **As**: a video (MP4, H.264), to show or put in a slide; or a 3D scene (glTF 2.0, `.glb`), for Blender and other 3D programs, each part a node with its mesh and its poses as an animation.
- **From**, **To**: the run's time span to export (all of the run at first).
- **Frames**: how many a second (10 to 60).
- **Size** of a video: 1280 × 720, 1920 × 1080, or as the view is.

![The IndexingStation after a run in Simulate: over its 3D view the Export animation panel, a video from 0 to 6 s at 25 frames a second, 1280 × 720; below its Export button "fabelica-docs-IndexingStation.mp4 written; checked: read back: 151 frames (151 written), 6.040 s"](../img/machines-in-3d/03-export.png)

The camera is the view's as it is now: turn and zoom it first (a glTF has it as its camera, *fabelica-view*); while the export goes, it stays where it is. Each frame is the run at its time, as the playback shows it, also while the playback goes on; a part whose OpenSCAD look is still being made is waited for. The run's end is a frame of its own: 0 to 6 s at 10 frames a second are 61 frames, a video of 6.1 s.

A part whose look changes, a bottle filled, a lamp lit, has a node for each look in a glTF, shown while it is that one; one that changes among more than eight looks keeps its look at the start, and the result says which.

After writing, fabelica reads the file back and checks it. For a video it compares the frames and the length; for a glTF it plays the animation and compares each part's pose and size at each frame with what the view drew. The result shows below the button, for example *checked: … as drawn, to 0.00006 mm*. A system whose web view cannot encode H.264 video says so before it starts; a glTF can be exported there all the same.

## Stand-ins for shapes that cannot be drawn {#when-something-cannot-be-drawn}

The 3D view says why below it, and draws a stand-in:

- a file that cannot be read (not there, not STL, OBJ, DXF or STEP, no faces): a pale box of the part's length, width and height;
- a `shapeType` it does not know (`"1"`, an old numbered DXF): a cylinder of its size;
- a model whose bodies have no look at all (`animation = false` everywhere): blocks at their frames, and a note that says so.

## Give a part a look of its own

A class can have its own look: an OpenSCAD file beside it, made with the part's parameters, its pieces following the class's frames (`__fabelica(shape3d(...))`). The library's Handling parts are made so; see [Stations in 3D](../examples/stations-in-3d.md). **Make its look in OpenSCAD**, in the 3D view's menu (right-click it), starts one from what the view draws of a saved model. **Export as STEP…** in the same menu writes a part's look as an exact solid ([Export a part as STEP or STL](cad-in-the-material-flow.md#export-a-part-as-step-or-stl)).

Its parts change as the run goes, each by expressions of the class's parameters and variables, as an icon's `DynamicSelect`: `Part(name = "liquid", frame = "pose", scale = {1, 1, DynamicSelect(1, level)}, opacity = 0.35, visible = DynamicSelect(true, active > 0.5), color = DynamicSelect(20, T), colorRange = {20, 80})`. `scale` stretches the part along its frame's axes (a bottle's content by its level), `opacity` lets one see through it, `visible` hides it. `color` is `{r, g, b}` (0 to 255) as an icon's, or a number on a scale from blue through grey to red over `colorRange` (`{lo, hi}`, by default `{0, 1}`; beyond them its ends); the 3D view's legend, bottom left, gives each such scale, what it is of and its range. Many cells, each its own colour (a pipe's, a storage tank's layers), are an array of a class with such a look, each element its place and value by a modifier ([PipeTemperature](../examples/heat-and-temperature.md#pipetemperature)).

fabelica reads the file itself and draws it as OpenSCAD does, its `include <…>` and `use <…>` beside it; a part of a density or a mass gets its mass properties from its shapes, overlapping ones counted once. A part seen through (its `opacity`) and a file of what fabelica does not read yet (`text()`, an `import()` of anything but an STL file, a `linear_extrude` with a `twist`) OpenSCAD itself makes, built into fabelica, without the files it includes.

A class's look can be an STL file too, `shape3d(file = "Housing.stl")`, or a STEP file, `shape3d(file = "Housing.step")`, meshed within 0.1 mm: its triangles as they are, in millimetres as an OpenSCAD look's, in the frame the annotation names (`frame_a` where it names none; where it names several, the whole file at each), coloured where a binary file has Magics's colours by face; its mass properties from its mesh. It is not drawn anew as it is edited, and there is nothing to export of it.
