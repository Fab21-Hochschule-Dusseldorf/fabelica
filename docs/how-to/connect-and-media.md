# Connect parts and set the medium

Connections in a Modelica diagram are `connect()` equations: they join two connectors of one kind. A fluid net, the parts its fluid connections join, has one medium.

## Draw a connection

1. In **Design**, press ++w++ (or ++f3++), click **Connection** in the toolbar, or right-click an empty spot and choose **Connection**. Every part now shows all its connectors, the open signal ones too.
2. Click a connector.
3. Click empty spots for the corners: the line goes across first, then up or down. Or click none: from connector to connector the line is right-angled by itself, leaving each connector the way it points (across from a part's side, up or down from its top or bottom).
4. Click a connector of the same kind. One of another kind is refused, and the status bar says why, for example *fluid does not connect to real: connectors of one kind only*.

++esc++ or a double-click drops the connection being drawn; ++esc++ again leaves the tool. A connector can take several connections: where three or more meet, a dot is drawn. A small square marks a connector that nothing is connected to yet.

## Lay out the lines

A right-angled line stays right-angled when you move a part: the corner next to the moved end moves with it. To tidy the diagram or a line (++cmd+z++ takes each back):

- **Tidy up and route**: right-click an empty spot. The parts keep their arrangement: parts too near each other are moved apart, with room for lines between them; each part is turned to face what it is connected with (as it is, or mirrored); each is moved so that its lines run straight (a signal's block follows the process, not the other way), never onto another part. Then every connection is routed.
- **Route**: right-click a connection (with several selected: **Route these connections**), or an empty spot for **Route all connections**. Each line is laid out anew, right-angled from connector to connector and leaving each straight out of its part, around the parts, with as few bends as it can, not on top of another line, crossing as few as it can; lines from one connector share their way. Fluid lines are routed first, then the signals.
- **Move a segment**: select the connection; a small square sits on each of its straight segments. Drag it: a level segment moves up or down, an upright one sideways, and the segments beside it follow. Dragged at an end, the line gets a corner there and stays on its connector.

A tank's ports `N[1]`, `N[2]` … are one connector each; how many there are, and at which height, its **NumberOfPorts** and **PortHeights** say. Make them fewer and the connections of the ports that are gone are deleted.

## Read the colors

Each connection is drawn in its domain's color; the legend at the top left lists the domains the diagram has.

| Domain | Line | Connectors |
|---|---|---|
| Fluid | yellow-brown, thick | Modelica.Fluid's fluid ports (the Fabelica library's `A`, `B`, `N[i]`) |
| Analog signal | blue | `RealInput`, `RealOutput`; the Fabelica library's measuring points (`M[i]`, `Measure`) |
| Binary signal | violet, dashed | `BooleanInput`, `BooleanOutput` |
| Integer signal | teal, dotted | `IntegerInput`, `IntegerOutput` |
| Heat | red, thick | heat ports |
| Mechanical | green | flanges |
| Electrical | brown | pins |

The **main domain**, the physical one most of the diagram's connections are of (mostly fluid), is drawn in black, white in the dark theme, as a P&ID draws its process lines: its connections, connectors, junction dots, the lines in the icons that are drawn in its color, and its legend entry. Signals keep their colors. fabelica writes each connection's color into the file (`Line(color = …)`), so other Modelica tools show the same.

## Give a fluid net its medium

Modelica.Fluid connects parts of one medium. A net is what fluid connections join through a part: a heat exchanger's two sides are two nets, each with its NetMedium (see example [ProductCooler](../examples/heat-and-temperature.md#productcooler)).

1. Place a **NetMedium** (Fabelica.Process.Net; type `net medium` in the Component Library).
2. Connect its port to any fluid port of the net.
3. Select it and choose the **Medium** in the Properties panel: water with constant properties, water and steam (IF97), the Fabelica library's liquid mixture (see [Simulate mixtures and reactions](mixtures-and-reactions.md)), thermal oil or refrigerant R134a, air, dry air, nitrogen, oxygen, carbon dioxide or glycol 47 %.

fabelica writes `redeclare package Medium = …` into every part of that net, and again with each edit (undone with it), so the file stays plain Modelica. Select another part to see its medium: the one its net sets, or **default**, its class's own. With two NetMediums in one net, the one you edit sets the medium of both.

A net without a NetMedium keeps each part's own medium: constant-property water for most parts of the Fabelica library, water and steam for the drum, dry air for the compressor. Water and steam (IF97) boils, but costs: a plant runs much slower with it than with constant-property water.

Another Modelica.Media package is set by typing the line into the NetMedium's **Other modifiers**, for example `redeclare package Medium = Modelica.Media.Water.StandardWater`.

!!! note "The system"
    A diagram with Modelica.Fluid parts needs `inner Modelica.Fluid.System system` (gravity, ambient pressure and temperature). fabelica's examples have it as their first component; in a new diagram, place **Modelica.Fluid.System** from the Component Library: it is placed as `inner … system`, as its class asks, and only once. In the **Text** view it is this line below the `model` line:

    ```modelica
      inner Modelica.Fluid.System system annotation(Placement(transformation(origin = {-100, 66}, extent = {{-4, -4}, {4, 4}})));
    ```

    In **Real time** it is not drawn.

## Fix the problems fabelica marks

Shortly after each edit fabelica checks the diagram for what rumoca would refuse in its own terms:

- a fluid net whose parts have different media: *v101 has the medium StandardWater but its fluid net has ConstantPropertyLiquidWater: one net, one medium (place a NetMedium in the net to set it)*;
- a part that needs a mixture (a reactor, a column) in a net of a pure medium.

Such a part gets a red mark with an exclamation point at its top right (amber for a warning); point at it for the message. A run stops there and says the same in the **Log**. After a run that failed, the parts its errors name are marked too.

fabelica also checks the model by itself after each edit, in the diagram and in the Text view: at once its names and types (a quick check, about a second), then, a moment after the last edit, as a run compiles it (a few seconds). The first check after an update that brought a new rumoca reads the libraries anew, about a minute. The **Problems** tab lists what it finds, the status bar counts it (✗ errors, ⚠ warnings), and a click on a problem goes to its part or its place in the text, where it is underlined. ++f8++ in the Text view goes to the next one. Rumoca's notes about the libraries' insides (a parameter of a library class that cannot change in a run, say) are in the **Log**, with the model's size.
