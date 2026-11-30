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
| `"modelica://Package/path/file.stl"`, `"file:///path/file.stl"` | the file's shape | – |

`length`, `width` and `height` size each one, along `lengthDirection` and `widthDirection` from `r_shape`; a FixedShape needs them set even for a file.

## Use a CAD file

Set a FixedShape's or a BodyShape's `shapeType` to a file:

- `"modelica://MyLibrary/Resources/Shapes/piston.stl"`: in the folder of package MyLibrary, as Modelica's resources are found;
- `"file:///Users/me/shapes/piston.stl"`: anywhere.

STL (binary or text), OBJ and DXF (its 3DFACEs) are read. As Modelica says, the file's coordinates are in metres and in the part's frame: export it from your CAD program in metres, its origin where the part's frame is. With `extra = 1` the file is sized instead: its x by `length`, its y by `width`, its z by `height`.

The Modelica Standard Library's own resource files (its engine's DXF parts) are not part of fabelica: copy such a file beside your model and name it by your package or by `file:///`.

## Set it up in 3D

Before a run, the 3D view draws the model at its start: a moment after each edit it is run for no time and drawn anew.

- **Click a part** in the 3D view: it is selected in the diagram, and its properties are beside the view at once, also with the 3D view alone (**3D only**) and in a window of its own (**Own window**). What you change there goes into the model as any edit does; ++cmd+z++ takes it back.
- **Move it**: a selected part has arrows. Drag one, and the part moves along it, with what is mounted on it; let go, and the model is changed, once. Its properties' **Position** says where it sits in numbers, x y z in metres, in the axes of the frame that holds it (named above them; the world's, unless that frame is turned): type them, or drag the letter sideways (1 mm a pixel, with ++shift++ 10 mm).

    Moving a part sets the `r` of the FixedTranslation that holds it (the one whose frame_b its frame_a is on). Where none does, one goes between: `at_<part>`, a FixedTranslation with `animation = false`, beside the part in the diagram. That is all of it in the model.

- **Change a size**: drag a number parameter's name sideways, a Diameter, a Stroke; the look follows when you let go.
- **Its start, checked**: a start that does not run is said over the view, the last look that ran still drawn, and the parts the message names are marked orange. A start fixed once too often, a joint's angle fixed where the others decide it, names no part; the view then marks those that fix a start value of theirs (`fixed = true`): one of them less.

## When something cannot be drawn

The 3D view says why below it, and draws a stand-in:

- a file that cannot be read (not there, not STL, OBJ or DXF, no faces): a pale box of the part's length, width and height;
- a `shapeType` it does not know (`"1"`, an old numbered DXF): a cylinder of its size;
- a model whose bodies have no look at all (`animation = false` everywhere): blocks at their frames, and a note that says so.

## Give a part a look of its own

A class can have its own look: an OpenSCAD file beside it, made with the part's parameters, its pieces following the class's frames (`__fabelica(shape3d(...))`). The library's Handling parts are made so; see [Stations in 3D](../examples/stations-in-3d.md). **Make its look in OpenSCAD**, in the 3D view's menu (right-click it), starts one from what the view draws of a saved model.
