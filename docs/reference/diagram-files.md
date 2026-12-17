# Diagram files and annotations

A fabelica diagram is a Modelica file, `.mo`: one model, its components and their `connect()` equations. The file is the model itself; nothing is generated from it, and rumoca compiles it as it is. Other Modelica tools open it too.

## What fabelica reads

The diagram is the first class of the file: a `model`, `block`, `class`, `connector` or `record`, after an optional `within …;`. A file whose first class is a package, a function or a short class (`model A = B(…)`) has no diagram: its text is kept whole (the Text view shows it), and nothing can be placed in it.

| In the model | In the diagram |
|---|---|
| a component with `annotation(Placement(transformation(…)))` | a part: its class, name, modifiers, place, rotation, mirroring and size |
| `connect(a, b)`, with or without `annotation(Line(points = …))` | a connection: its two ends and the bends between them |
| everything else: equations, declarations without a `Placement`, arrays of components, comments, blank lines | text, kept as it is |
| `extends Base` | Base's parts and connections, and those its own bases have, drawn greyed under the model's own: to see, not to edit (they are Base's); the model's own connections to them drawn to their connectors. A part Base declares without a `Placement` (a model another tool wrote with no diagram) is drawn as its class's box, laid out by its connections, and a connection whose connectors have no place as a line between its two parts |

| Placement | Read as |
|---|---|
| `origin`, the extent's centre | the part's place; 1 Modelica unit is 8 canvas units, y upwards. The canvas grid is 2 units |
| `extent` | its size against the standard `{{-10, -10}, {10, 10}}`; an extent that runs backwards on x or y mirrors it |
| `rotation` | quarter turns; another angle is drawn at the nearest quarter turn |
| `iconTransformation` | where a connector sits in the class's icon (else its `transformation`) |

A file that is not UTF-8 (an old Latin-1 one) is read byte for byte and saved as UTF-8.

## What fabelica writes

Saving writes every statement as it was written unless it changed, so a `git diff` after moving one part shows one line.

| Change | Written |
|---|---|
| a part moved, turned, resized | its `transformation(…)` replaced; its description, prefixes and other annotations stay |
| a part's parameters, its name | its modifiers, its name replaced (a new name renames the connections and the text naming it) |
| a new part | after the last component: `Class name(modifiers) annotation(Placement(transformation(origin = {x, y}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));` (`rotation` only when turned; a mirrored one's extent runs backwards on x) |
| a connection's bends moved | its `points` replaced; its `color`, `thickness`, `pattern` stay |
| a new connection | at the end of the last equation section (an `equation` section added before the model's annotation if there is none): `connect(a, b) annotation(Line(points = {…}));`, or `connect(a, b);` with no bends |
| the same two ends connected twice | once |
| the diagram saved under another name | the model renamed to the file's name, at its head and its `end` |
| the Icon view's drawing | the model's `annotation(Icon(graphics = {…}))`: `Line`, `Polygon`, `Rectangle`, `Ellipse`, `Text`; a graphic moved or edited keeps its other attributes |
| the Text view's edits | the text as typed, parsed again into the diagram when you switch back, save or run |

Coordinates are written with at most six decimals. A new connection gets no `color`: the canvas draws every connection in its domain's color (the sheet's main domain in black or white), whatever its `Line` says.

## The experiment

The model's `annotation(experiment(…))` is what Simulate runs. The Properties panel, with nothing selected, sets it.

| Argument | Used as | Without it |
|---|---|---|
| `StartTime` | the run's start | 0 |
| `StopTime` | where a run in Simulate stops (Real time runs until stopped) | 1 |
| `Interval` | the step: the run's cycle, the values recorded, a SPICE block's exchange | (StopTime − StartTime) / 500 |
| `__fabelica_solver` | `"bdf"`: implicit (BDF), for stiff models; `"auto"`: rumoca chooses; `"euler"`, `"implicit-euler"`: Euler's methods with a fixed step | the explicit solver (`"rk"`, written as no argument) |
| `__fabelica_step` | the fixed step of `"euler"` and `"implicit-euler"`, in s | the Interval |
| any other (`Tolerance` …) | kept as written, not used | |

```modelica
annotation(experiment(StopTime = 600, Interval = 0.1, __fabelica_solver = "bdf"));
```

Setting StopTime alone keeps the model's Interval; the Interval must be above 0 and at most the StopTime. With no experiment at all, setting one adds it (and the annotation, if the model has none).

## fabelica's own annotations

Modelica lets a tool keep its own annotations under a name starting with `__`; other tools ignore them.

### `__fabelica(analysis = …)` on a connection

A connection's [linear analysis point](linear-analysis.md#analysis-points), beside its `Line`:

```modelica
connect(pi.y, valve.Position) annotation(Line(points = {{10, 0}, {20, 0}}), __fabelica(analysis = "loop"));
```

| Value | Point | Canvas badge |
|---|---|---|
| `"in"` | input perturbation (u) | u |
| `"out"` | output measurement (y) | y |
| `"loop"` | loop transfer, opened here (L) | L |

Removing the point removes the annotation, and an annotation left empty with it.

### `__fabelica(along = …)` on a vector connector

For library authors: where the elements of a vector connector, `N[NumberOfPorts]`, sit along its placement. It goes into the connector's declaration in the class:

```modelica
Modelica.Fluid.Interfaces.FluidPort_b N[2](redeclare each package Medium = Medium) "Feed water, steam"
  annotation(Placement(transformation(extent = {{-100, -90}, {-80, 90}})), __fabelica(along = "PortHeights/ShellLength"));
```

| | |
|---|---|
| the axis | the long side of the connector's placement: 0 at its bottom (a tall one) or left end (a wide one), 1 at the other end, turned with the part |
| the value | a Modelica expression in a string, worked out for each placed part from its own parameters; an array, one fraction per element, kept within 0 … 1 |
| without it | the elements spread evenly, element k of n at (k − ½) / n |
| the size | the vector's dimension, as the part sets it (`NumberOfPorts = 3`); at most 64 elements are drawn |

The elements are connected by their index, `tank.N[2]`. A part given fewer elements loses the connections of those gone.

### `__fabelica(preview(…))` on a library's preview

For library authors: what the Component Library draws for class `<Top>.<…>.<Name>` is the experiment `<Top>.Previews.<Name>`, a model of the library's own (of two classes of one name in different packages: of the one it holds a part of) (the Fabelica library's are listed with its [parts](library.md)). Its annotation says what to draw:

```modelica
annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Opening characteristic",
  x = "Position in %", y = "Kv in m³/h at Δp 1 bar",
  curves = {"Linear: pos.y, lin.m_flow*3.608", "Quadratic: pos.y, quad.m_flow*3.608"})));
```

| Argument | Is |
|---|---|
| `title` | the chart's title |
| `x`, `y` | the axes' labels |
| `curves` | one string per curve, `"label: x, y"`: the label, then two expressions of the preview's variables (arithmetic allowed); `time` as x is the time |
| `experiment` | `StopTime` (10 without), `Interval` (0.05 without) |

The preview runs once in a process of its own, at most 2 minutes, one at a time; its curves (or its failure) are kept in the config folder's `previews/`. A class without such a preview that has signal connectors alone shows its outputs after a step on its first input. Classes under a `Previews` package are not offered as parts, nor those under `Examples`, `UsersGuide`, `Internal`, `Obsolete` or a `Media` package.

## Annotations of classes fabelica draws

What fabelica takes from a library class to draw it (the MSL's, the Fabelica library's, your own):

| Annotation | Used for |
|---|---|
| `Icon(graphics = {…})`, merged along `extends` | its symbol: `Line`, `Polygon`, `Rectangle`, `Ellipse`, `Text` in their own colors |
| `%name`, `%parameter` in a `Text` | the part's name, its parameter's value |
| a connector's `Placement` | where the connector is on the symbol |
| `DynamicSelect(static, expression)` for `fillColor`, `lineColor`, `color`, `textColor`, `textString`, `extent`, `points` | in Real time, worked out from the run's values about four times a second (a valve's opening, a tank's level) |
| `visible = DynamicSelect(static, expression)` | shown as each part's own parameters say, in the design too (a tank lying or standing) |

## The project file, `fabelica.json`

A project is a folder: its diagrams share the `fabelica.json` beside them. fabelica writes it when a setting changes, read and changed under one lock so that two windows of the folder lose neither's change; keys it does not know stay. A damaged or missing file counts as empty. A diagram not yet saved in a folder keeps its settings in the window (its coupling: the one last used on this computer). Saved into a folder for the first time, or into another one, it takes the folder's coupling (or writes its own where the folder has none), adds its library folders to the folder's and writes its snapshots there.

```json
{
  "coupling": { "server": true, "client": false, "profinet": false, "port": 4840, "url": "opc.tcp://192.168.0.1:4840", "template": "ns=3;s=\"DB_Sim\".\"{name}\"" },
  "libraries": ["/Users/me/Modelica/MyPlant", "github:owner/repository@v1.2.0"],
  "snapshots": {
    "TankWithPlc.mo": [{ "name": "Snapshot 0:01:00.0", "snap": { "t": 60, "values": [["tank.level", 0.52]] } }]
  }
}
```

| Key | Holds |
|---|---|
| `coupling` | the couplings of the folder's diagrams, each on or off: `server`, `client`, `profinet`; `port`, `host`, `serverUser`, `serverSecure`, `url`, `template`, `nodes`, `user`, `secure` (see [OPC UA coupling](opc-ua.md#the-project-file); an older file's `mode` is read as one of them on); `pn`, the pn-device-sim's address, and `channels`, a signal's `station/channel id` (see [Couple to a PLC over PROFINET](../how-to/profinet.md)); never a password |
| `libraries` | the project's libraries in lookup order, set in **Modelica Libraries…** ([Use Modelica libraries](../how-to/modelica-libraries.md)): a folder of Modelica packages as its absolute path (each package a folder with a `package.mo`, or a `.mo` file), or a library of GitHub's as `github:owner/repository@version` (a tag, branch or commit), installed once on the computer |
| `snapshots` | by diagram file name: its snapshots, each a `name` (`Snapshot` and the run's time as h:mm:ss.s) and `snap`: `t`, the time in s, and `values`, every recorded variable's value then as name and value (a run started from it takes the states' values as its start values). A diagram with none has no entry |

Beside the project's libraries, every diagram also uses your libraries for every project (the list in `libraries.json` of the library store, see [Files](files.md#where-fabelica-keeps-its-things)) and `~/Documents/fabelica/Libraries` where it exists (neither in the project's file). A library folder that holds a `Fabelica` library (`Fabelica/package.mo` or `Fabelica.mo`) is used instead of the bundled one.

## What a diagram compiles with

| Source | |
|---|---|
| the diagram's own folder | its other `.mo` files: a class there is placed by its name |
| the folder's SPICE blocks | see below |
| the project's libraries, then yours for every project, then `~/Documents/fabelica/Libraries` | each folder's packages (a folder with a `package.mo` or a `.mo` file at its top, and one level below where the top holds no package folder), up to 3000 `.mo` files a package; the first folder that has a package is the one it is loaded from, of a folder's `Name 1.0.0` and `Name 2.0.0` the higher |
| the Fabelica library | bundled, unless a library folder holds one |
| the Modelica Standard Library 4.1.0 | bundled |

## SPICE blocks of the folder

A SPICE schematic (`.asc`) in the diagram's folder is a class the diagram can place, named after its file, when its name is a Modelica name (a letter first, then letters, digits, `_`) and it has port labels of the kind *In* or *Out*:

| In the schematic | In the diagram |
|---|---|
| file `Filter.asc` | class `Filter`, description *SPICE block Filter.asc*, in the Library panel with the folder's classes |
| a port label *In* named `in` | a `RealInput` on the left: the model sets that net's voltage, in V |
| a port label *Out* named `out` | a `RealOutput` on the right: that net's voltage |
| a port named as a Modelica keyword (`in`) | the connector gets a `_`: `in_` |
| a bidirectional port | none |

ngspice runs the block beside the model, step by step: each block a subcircuit, every block of the diagram in one deck, at the finest of the blocks' own `.tran` steps (the fourth argument if given, else the first), else at the experiment's Interval / 50. What is no circuit (analyses, `.meas`, `.options`, `.ic`, `.step`, control blocks) is left out of the deck. In the diagram file the block is a component like any other, `Filter f annotation(Placement(…));`: the class exists only while the `.asc` is beside it.
