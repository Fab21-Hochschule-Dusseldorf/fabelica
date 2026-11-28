# Draw a diagram's icon

A diagram placed in another diagram of its folder is drawn by its icon: the graphics of its `Icon` annotation, as in any Modelica tool. Draw them in the diagram's **Icon** view.

## Open the Icon view

In **Design**, choose **Icon** in the toolbar's **Diagram · Icon · Text** switch. The canvas shows:

- a dashed square: the icon's area, −100 to 100 in Modelica's units;
- the diagram's connectors, each in its own look, named, where the icon has them: their `iconTransformation`, else where the diagram places them. Drag one where the icon should have it, turn it with ++cmd+r++, mirror it with ++cmd+e++: leaving the view writes its `iconTransformation`, and its place in the diagram stays. The two places are apart: moving a connector in the diagram leaves it where the icon has it (one that had no `iconTransformation` yet gets its old place as one). Connectors are added and deleted in the diagram, not here;
- the icon's graphics, each to select and change.

## Draw

Choose a tool in the toolbar:

- **Line** (++w++): click where it starts, then at each corner; ++esc++ ends it.
- **Rectangle** and **Ellipse**: drag from corner to corner.
- **Polygon**: click its points; double-click, or click its first point again, to close it.
- **Text**: drag its box. `%name` in a text is the part's name where the diagram is placed.

With the select tool, drag a graphic to move it; a selected graphic's points are squares to drag. ++cmd+d++ duplicates it, ++backspace++ deletes it, ++cmd+z++ undoes a step.

## Set colors, lines and fills

Select a graphic; the Properties panel shows what Modelica has for it:

- a line: **Color**, **Thickness** (in mm, 0.25 the default), **Pattern**, **Arrow at the start**, **Arrow at the end**, **Smooth**;
- a rectangle, ellipse or polygon: **Line color**, **Line pattern**, **Line thickness**, **Fill**, **Fill color**, and a rectangle's **Corner radius**;
- a text: **Text**, **Color**, **Font size** (0 or empty: fitted to its box).

Each change is written into the graphic at once.

## Take the icon into the diagram

Choose **Diagram** (or **Text**) again. The graphics are written into the model's `Icon` annotation; graphics you did not touch stay as they were written. In the diagram the whole icon edit is one step to undo. Save the diagram, and the diagrams of the folder that place it draw it anew.

Graphics the Icon view does not edit, a turned rectangle, ellipse or text, or a bitmap, are drawn behind the others and kept as written. Edit those, and a graphic that changes with the run (`DynamicSelect`), in the **Text** view.

## Give the diagram its connectors

The connectors of the icon are the diagram's own top-level connectors. A signal connector, `RealInput`, `RealOutput`, `BooleanInput` or `BooleanOutput`, is placed from the Component Library (type `realinput`) and connected inside the diagram. A connector of another kind, such as a fluid port, is declared in the **Text** view.
