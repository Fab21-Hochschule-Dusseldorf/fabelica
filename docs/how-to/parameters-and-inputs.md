# Set parameters and inputs

The **Properties** panel on the right shows the selected part: its name, parameters, medium, inputs, outputs and ports. It is there in **Design** and **Simulate**; with nothing selected it shows the model's experiment (see [Run, pace and take snapshots](run-and-snapshots.md#set-the-experiment)).

## Set a parameter

1. Select the part: click it in the diagram, or its row in the left panel's **Model** tab.
2. Under **Parameters**, type a value into the field. The grey text in an empty field is the class's default, the line below the parameter's description.
3. Press ++enter++ or leave the field: the value is taken. ++esc++ brings back the one before.

Leave a field empty for the default. A value is Modelica, in the parameter's unit: the Fabelica library takes plant units (bar, degC, %, m3/h, mm, kW), so values from a data sheet go in as they are. An array is written in braces: **PortHeights** `{1.5, 0}`.

**Name** renames the part; the connections and the model's text that name it follow. **Other modifiers** takes anything else Modelica allows in the part's modifiers, as it writes them: `start = 1`, `x(min = 0)`. What cannot be taken (a name in use, unbalanced brackets) is said in red below.

A double-click on the part in the diagram opens the same fields in a dialog. Either way the values are written into the part's declaration, `v101(Kvs = 20)`.

## Give an open input a value

An input needs no source: one that nothing is connected to takes a preset. Under **Inputs**:

- a connected input says where its signal comes from;
- an open input has a field: type its value (`0.5`, `true`). Empty, it takes the grey preset, its class's start value, else 0 or false.

The diagram runs without a source for it. In **Real time** it can be set by hand in the part's faceplate: see [Operate a plant by hand](operate-by-hand.md).

An input given an expression in the text, `window(U = HAND_L or HAND_R)`, shows it at its pin in the diagram, as a function block diagram writes a variable at a block's input; a long one is cut short there and shown whole when the pointer rests on it.

## See what a part is connected to

**Outputs** and **Ports** list the part's other connectors and what each is connected to. During a run a signal connector's value is shown beside it, and **Values** lists the part's other variables.

The left panel's **Model** tab lists the diagram's parts by name. Open one with its arrow for its parameters (as set, else the class's default) and its connectors with what they are connected to; after a run, for its variables.

## Read the connector names

![A drive pointed at in the design: its connectors named beside each](../img/ports/1b-hover.png)

In **Design** every part's connectors are named, small, beside each: above a connector on the left or right side, to the right of one at the top or bottom. A signal connector that nothing is connected to, and its name, appear when you point at the part, select it, or draw a connection. The names are not shown in **Real time**, nor in an exported diagram.

The Component Library lists a class's connectors with what each is and its description: see [Place components](place-components.md).
