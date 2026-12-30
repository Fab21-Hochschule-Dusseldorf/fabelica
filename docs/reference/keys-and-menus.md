# Keys and menus

The keys are the macOS ones. On Windows and Linux press ++ctrl++ for ++cmd++. In fabelica, ++f1++ or the book in the toolbar opens this manual, ++question++ shows a short version of this page. A Modelica diagram has keys and menus of its own besides these: see [Modelica diagrams](#modelica-diagrams).

## Drawing

| Keys | Does |
|---|---|
| ++r++ ++c++ ++l++ ++d++ ++v++ ++i++ | place a resistor, capacitor, inductor, diode, voltage or current source |
| ++p++, ++f2++, ++cmd+k++ | any part: the component library (symbols, models, subcircuits) |
| ++g++ | ground |
| ++w++, ++f3++ | wire: click, click; ++esc++ ends it |
| ++n++, ++f4++ | net label |
| ++s++ | SPICE directive (`.tran`, `.param`, `.step` …) |
| ++t++ | comment |
| ++cmd+r++, ++cmd+e++ (or ++ctrl+r++, ++ctrl+e++) | rotate, mirror (the part being placed, or the selection) |
| drag | move parts; their wires follow |
| ++m++, ++f7++ | move parts off their wires; ++esc++ or ++f8++ ends it |
| ++cmd+c++ ++cmd+x++ ++cmd+v++ | copy, cut, paste (also between windows) |
| ++cmd+d++, ++f6++ | duplicate |
| ++cmd+z++, ++shift+cmd+z++ | undo, redo |
| ++f9++, ++shift+f9++, ++cmd+y++ | undo, redo, redo |
| ++cmd+a++ | select all |
| ++delete++, ++backspace++ | delete the selection |
| ++f5++ | the delete tool: click what goes |
| ++cmd+f++ | find parts, labels, texts |
| ++space++ | fit the view |
| ++cmd+equal++, ++cmd+minus++ | zoom in, out |
| double-click | edit a part (value, model, its L/W/area) |
| right-click | a part's or the canvas' menu |

## Simulating

| Keys | Does |
|---|---|
| ++cmd+enter++ | run |
| ++cmd+l++ | the log and the netlist |

## Files and windows

| Keys | Does |
|---|---|
| ++cmd+n++ | new window, an empty Modelica diagram |
| ++shift+cmd+p++ | Search: every command, panel, setting and example |
| ++cmd+comma++ | Settings |
| ++cmd+o++ | open (here while this window is empty, else in a window of its own) |
| ++cmd+s++, ++shift+cmd+s++ | save, save as |
| ++cmd+w++ | close the window (the last one is emptied) |
| ++cmd+comma++ | the libraries: a schematic's model libraries, a diagram's Modelica libraries |
| ++cmd+q++ | quit (asks each window with unsaved changes) |

## Plot

| Mouse | Does |
|---|---|
| click a wire, a part | plot its voltage, its current (near a pin: that pin's current) |
| drag from a wire to another | plot the voltage between them, `V(a,b)` |
| click, shift-click | cursor A, cursor B |
| shift-drag | the range A–B (average, RMS, integral) |
| drag, wheel, double-click | zoom; zoom and pan; see everything |
| right-click a trace's row | right axis, another unit's pane, group delay, remove |
| right-click the plot | FFT, Nyquist, Nichols, y axis, CSV, SVG, `.raw` |

## The menu bar

The menu bar shows the items of what the window in front holds: a schematic, a Modelica diagram, or a symbol.

| Menu | A schematic | A Modelica diagram | A symbol |
|---|---|---|---|
| fabelica (macOS) | About fabelica · Check for Updates… · Model Libraries… · C Compiler… · Language Model… · Services · Hide · Hide Others · Show All · Quit fabelica | the same, with **Modelica Libraries…** for Model Libraries… | as a schematic |
| File | New Window · New Symbol · Open… · Close · Save · Save As… · Create Block Symbol… · Export Schematic as SVG… · Export Plot as SVG… · Export Results as .raw… | New Window · Open… · Close · Save · Save As… · Export Diagram as SVG… · Export Plot as SVG… · Export Results as .raw… · Export Code as C… · Export Code as Structured Text… · Export Code as PLCopen XML… · Export Code as MicroPython Module… · Export MTP… · Export BatchML… · Export FMU (FMI 2.0)… · Export FMU (FMI 3.0)… | New Window · New Symbol · Open… · Close · Save · Save As… · Export Symbol as SVG… |
| Edit | Undo · Redo · Cut · Copy · Paste · Duplicate · Delete · Select All · Rotate · Mirror · Find… | the same | the same without Rotate and Mirror |
| Place | Wire · Ground · Net Label… · Resistor · Capacitor · Inductor · Diode · Voltage Source · Current Source · Component… · Comment… · SPICE Directive… · Select · Move · Delete Mode | Connection · Component… · Select · Move · Delete Mode | Line · Net Label… · Comment… · Select · Move · Delete Mode |
| Simulate | Run · Halt · Edit Simulation Command… · Live Mode · Add Trace… | Run · Halt · Check Model · Design · Simulate · Real Time (the modes) · Coupling (OPC UA, PROFINET)… · Take a Snapshot · Add Trace… | (none) |
| View | Fit to Window · Zoom In · Zoom Out · Schematic · Symbol · Netlist · Log & Netlist · Version History · Light or Dark Theme · Back to the Schematic Above · Enter Full Screen (macOS) | Fit to Window · Zoom In · Zoom Out · Diagram · Icon · Text (Design's views) · Log & Problems · Linear Analysis · Identification · Learn · APC · Tests · Version History · Light or Dark Theme · Back to the Diagram Above | Fit to Window · Zoom In · Zoom Out · Symbol · Netlist · Log & Netlist · Version History · Light or Dark Theme |
| Window (macOS) | Minimize · Zoom · the open windows · Merge All Windows | the same | the same |
| Help | fabelica Manual (this manual, offline, in the browser) · Quick Reference | the same | the same |

On Windows and Linux, File ends with the libraries item, C Compiler… ([The C compiler](../how-to/export-fmu.md#the-c-compiler)), Language Model… ([Let a language model propose invariants](../how-to/requirements.md#let-a-language-model-propose-invariants)) and Exit, and Help with Check for Updates… and About fabelica. ++cmd+comma++ opens the libraries of what the window holds: the model libraries of a schematic, the Modelica libraries of a diagram.

On Windows and Linux the menus show the keys but leave them to the window, so a key never runs twice.

## Modelica diagrams

In a `.mo` diagram the keys above for SPICE parts, labels and texts (++r++ ++c++ ++l++ ++d++ ++v++ ++i++ ++g++ ++n++ ++s++ ++t++) do nothing; the others work as on a schematic. These are the diagram's own. Modes, views and panels: [Modes, views and panels](modes-and-panels.md).

### Design

| Keys, mouse | Does |
|---|---|
| ++p++, ++f2++, ++cmd+k++ | the Component Library: the classes as a tree of packages, those placed last first; typing finds a class by its name, its package or its description; ++enter++ places the best |
| double-click an empty spot | the quick search: type a few letters, ++up++ ++down++ choose, ++enter++ places it there, ++esc++ closes it |
| click a class in the Library panel | place it: it follows the mouse, each click puts one down; ++esc++ or right-click ends it |
| drag a class from the Library panel | it lands where it is dropped |
| ++w++, ++f3++ | connection: click a connector, the corners, a connector of the same kind; ++esc++, right-click or double-click drops the one begun |
| drag a selected part's corner | resize it (in tenths); its connections follow |
| drag a selected connection's square | move that segment across its way: a level one up or down, an upright one sideways |
| ++cmd+r++, ++cmd+e++ | rotate, mirror (the part being placed, or the selection) |
| double-click a part | edit it: its name, parameters and other modifiers |
| right-click | a part's, a connection's or the diagram's menu (below) |

### Real time

| Mouse | Does |
|---|---|
| click a part | its faceplate over the diagram |
| click a switch, drag a slider | set the diagram's input connector it sits on |
| the hand in a faceplate, the Model tree or the Signals panel | force that value by hand; again: release it |

### Icon view

| Keys, mouse | Does |
|---|---|
| ++w++, ++f3++ | line: click, click; ++esc++, right-click or double-click ends it |
| the toolbar's Rectangle, Ellipse, Text | drag from corner to corner |
| the toolbar's Polygon | click its points, double-click when done |
| drag a selected graphic's squares | move its points |

### Text view

| Keys | Does |
|---|---|
| ++f8++, ++shift+f8++ | to the next problem, the one before (the model is checked by itself, a moment after each edit; **Check** checks it now) |
| ++ctrl+space++ | complete: keywords, the libraries' classes, a component's members (`tank.`) |
| hover a name | what it is (its class, its description); hover an underlined place: its problem, rumoca's code and notes |
| ++f12++, ++cmd++-click a name | to its declaration: a component's in this text; a class, or the class a member is of, opened |
| ++shift+f12++ | every use of the name at the cursor selected |
| ++cmd+f++, ++alt+cmd+g++ | find and replace; go to a line |
| ++cmd+slash++, ++shift+alt+f++ | comment out; format the text (rumoca's formatter) |
| ++alt+cmd+bracket-left++, ++alt+cmd+bracket-right++, the arrows beside the line numbers | fold, unfold: a class, a section, a bracket, an annotation (each one at its line) |
| ++ctrl+alt+bracket-left++, ++ctrl+alt+bracket-right++ | fold all, unfold all |
| ++cmd+d++, ++alt++-drag | select the next occurrence too; a rectangle: cursors on several lines |

### Context menus

| Right-click | Items |
|---|---|
| the diagram | Tidy up and route · Route all connections · Place component… (P) · Connection (W) · Run (⌘↵) · Linear analysis… · Paste · Select all · Fit view · Find… · Export diagram as SVG… |
| a part | Faceplate (Real time) · Open class (in Real time: Open instance) · Edit… · Create subsystem… · Rotate · Mirror · Duplicate · Copy · Cut · Delete |
| an analog signal's connection | Analysis point: Input perturbation (u) · Analysis point: Output measurement (y) · Analysis point: Loop transfer, opened here (L) (the one set ticked; choosing it again removes it) · Remove analysis point (when one is set) · Linear analysis… · Route · Copy · Cut · Delete |
| another connection | Route (several selected: Route these connections) · Copy · Cut · Delete |
| several items | Create subsystem… (parts of a diagram) · Rotate · Mirror · Copy · Cut · Delete *n* items |
| the icon (Icon view) | Line (W) · Paste · Select all · Fit view |
| a graphic (Icon view) | Duplicate · Copy · Cut · Delete |

### The menu bar in a diagram

**Place → Component…** opens the Component Library (not in the Icon view), **Place → Wire** draws a connection, **File → Export Schematic as SVG…** exports the diagram, **File → Export Code as C…** and **Export Code as Structured Text…** its controllers as code ([Export a controller as code](../how-to/export-code.md)). Ground, Net Label…, Resistor, Capacitor, Inductor, Diode, Voltage Source, Current Source, Comment…, SPICE Directive…, Edit Simulation Command…, Live Mode and Create Block Symbol… do nothing in a diagram.
