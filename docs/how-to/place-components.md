# Place components

A Modelica diagram's parts are classes: the Fabelica library's, the Modelica Standard Library's (MSL), those of your [library folders](modelica-libraries.md), the other diagrams of the same folder and its [SPICE blocks](spice-in-modelica.md). Place them in **Design** mode in one of three ways: the Component Library, the quick search on the diagram, or the Library panel.

## Find a class in the Component Library

![The Component Library: a control valve chosen, its connectors, parameters and opening characteristic](../img/catalog/1-valve.png)

1. Press ++p++ (or ++f2++, ++cmd+k++), click **Component** in the toolbar, or right-click an empty spot of the diagram and choose **Place component…**.
2. Type a few words, such as `valve`, `pump`, `first order` or `PID`. Each word must be found; the classes are ranked:
    - a word that is a class's own name, or begins it, first; then one that begins a word of it, or its initials (`cv` finds **ControlValve**); then one inside its name, in its package's path, in its description;
    - a library's base classes, interfaces and icons after the parts made of them;
    - among equals, the classes you placed last, then the Fabelica library's and the folder's before the MSL's, then the shorter name.

    Without words the dialog shows a tree: **Recently used**, **This folder**, **SPICE blocks (this folder)**, **Fabelica**, your library folders' packages, and the **Modelica Standard Library** (closed at first). ++arrow-up++ and ++arrow-down++ choose, ++arrow-right++ and ++arrow-left++ open and close a package.
3. Look at the class on the right:
    - its full name, where it is from, and the name a placed part gets (`controlValve1`);
    - its icon and its connectors: a filled triangle is an input, a hollow one an output, a dot a port, each in its domain's color. Point at a connector in the list to find it in the icon;
    - what it does: the curves of a short experiment, such as a valve's opening characteristic, a pump's curve or a block's step response. It runs once, when you rest on the class, and is kept;

        ![A pump's curve: its pressure rise over its mass flow at 100, 75 and 50 % speed](../img/catalog/2-pump.png)

        ![An MSL block, FirstOrder: its step response](../img/catalog/3-block.png)

    - its parameters with their defaults (**all … parameters** shows the rest).
4. Press ++enter++, click **Place** or double-click the class. The part follows the pointer: click to put it down, click again for another. ++ctrl+r++ rotates it, ++ctrl+e++ mirrors it, ++esc++ or a right-click ends.

## Search right where the part goes

![The quick search open on the diagram, listing control valves](../img/catalog/4-quick.png)

1. Double-click an empty spot of the diagram.
2. Type a few letters. The best nine classes are listed with their icons, ranked as in the Component Library; before you type, those you placed last.
3. Choose one with ++arrow-up++ and ++arrow-down++ and press ++enter++, or click it: it is placed where you double-clicked, and selected. ++esc++ or a click elsewhere closes the search.

In a SPICE schematic the same double-click finds symbols. Before you type, it offers the common parts: resistor, capacitor, inductor, voltage and current source, diode, NPN transistor, NMOS transistor and op-amp.

![The quick search in a circuit: "res" typed, the resistor first](../img/catalog/6-spice-quick.png)

## Place from the Library panel

In **Design**, the left panel's **Library** tab lists the classes as a tree of packages: the folder's own and the Fabelica library's open, the MSL's closed until you open them. The **Search …** field above it narrows the tree to the classes whose name or description has what you type. Point at a class for its full name and description.

- Click a class: it follows the pointer, as when placed from the Component Library.
- Drag a class onto the diagram: it lands where you drop it.

![A pump placed by the quick search and a control valve dropped from the Library panel, the valve still selected](../img/catalog/5-placed.png)

## After placing

- Rename the part, set its parameters and give its open inputs a value in the Properties panel: see [Set parameters and inputs](parameters-and-inputs.md).
- Resize a part: select it and drag a corner. It grows or shrinks about its centre, in tenths; its connections follow, its connectors keep their size.
- See the class's own model: right-click the part and choose **Open class** (see [Use Modelica libraries](modelica-libraries.md#open-a-class)).

## Make a subsystem

A group of parts that belong together, a heating circuit's return boost or a pump with its controller, becomes a model of its own:

1. Select the parts (shift-drag a box round them, or shift-click them), right-click one of them and choose **Create subsystem…**.
2. Name the new model, for example `ReturnBoost`, and press ++enter++.

fabelica writes `ReturnBoost.mo` beside the diagram: the parts as they were set, the connections among them, and a connector for each connection that left them, of the inner connector's type (a fluid port, a signal's input or output, a measuring point's); a signal from outside that feeds several of them is one input, named after it (`lt101_PV`). Its fluid parts take its own replaceable `Medium`, by default the one they had. In its icon, inputs sit on the left, outputs on the right, fluid ports on the side of what they connect to. In the diagram, one `ReturnBoost` part takes their place and the connections that left them now end at its connectors, routed anew. Open it with **Open class** to arrange it; its icon is drawn in its **Icon** view.

A part that names a signal staying outside, as a transition's `Condition = lsh730.Above`, gets it through an input of the new model (`lsh730_Above`), connected to that signal in the diagram. A part that is named outside its connections, in an equation or another part's modifier, is not moved: fabelica refuses and says where. ++cmd+z++ takes the diagram back; the new model's file stays.

