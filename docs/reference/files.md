# Files and folders

## File types

| Extension | What | fabelica |
|---|---|---|
| `.asc` | schematic | opens and saves; Latin-1, or UTF-16 if needed; unknown lines kept |
| `.asy` | symbol | opens and saves in the symbol editor; a block symbol's `.asy` lies beside its `.asc` |
| `.cir`, `.net`, `.sp`, `.spi`, `.ckt` | SPICE netlist | opens as a schematic of one directive; saves as `.asc` beside it |
| `.lib`, `.sub`, `.mod`, `.inc` … | models | included with `.include`/`.lib`; searchable when in a model library folder |
| `.svg` | picture | exported schematic or plot |
| `.raw` | results | exported, ngspice's binary format |
| `.stl`, `.obj`, `.dxf` | 3D shape | drawn as a MultiBody shape's file (`shapeType`) or a Fixture's (`File`, then also what workpieces meet), in metres in the part's frame (a class's look, `shape3d(file = "x.stl")`, in millimetres: [Give a part a look of its own](../how-to/machines-in-3d.md#give-a-part-a-look-of-its-own)): STL binary or text, a binary one's colour by face where its header has `COLOR=` and each face's 15 bits of red, green and blue (Materialise Magics's way); OBJ's meshes, DXF's 3DFACEs. Found by `modelica://Package/…` (beside the package's file), `file:///…`, a Fixture's name alone beside the diagram, its path of its own as it is; 64 MB at most ([Build a machine in 3D](../how-to/machines-in-3d.md#use-a-cad-file), [Bring a CAD part into the material flow](../how-to/cad-in-the-material-flow.md)) |
| `.scad` | OpenSCAD look | the 3D look of a library part or a workpiece class, made with its parameters' values (`__fabelica(shape3d(…))`), coloured by its `color()` (one with an alpha seen through), read by fabelica itself ([Give a part a look of its own](../how-to/machines-in-3d.md#give-a-part-a-look-of-its-own)); a Fixture's `File`, its look and the body the workpieces meet, read by fabelica itself ([Bring a CAD part into the material flow](../how-to/cad-in-the-material-flow.md#or-write-the-part-in-openscad)) |
| `.mo` | Modelica diagram or library | opens and saves as a diagram (UTF-8); a folder's other `.mo` files are its models ([Diagram files](diagram-files.md)) |
| `fabelica.json` | a folder's project | the coupling and the snapshots of the diagrams there, the Modelica libraries |
| `.csv` | measured data | a header of names, a row per sample: a time column (`time`, `t`, `Zeit`, else the first) and one per signal; commas, semicolons (with decimal commas) or tabs. Loaded and written by the Identification tab ([Estimate a diagram's parameters](../how-to/estimate-parameters.md#bring-the-measured-data)) |
| `.apc` | APC application | JSON, run by `fabelica --apc` ([Run an APC beside a PLC](../how-to/advanced-process-control.md#the-apc-file)) |
| `.c`, `.h`, `.st`, `.xml` | exported code | written by Export Code: the model's C with its header and `rumoca_galec_kernels.h`, its Structured Text, or that as PLCopen XML with its `_notes.txt` ([Export a controller as code](../how-to/export-code.md)) |

Saving writes a new file next to the old one and then replaces it, so a failed save never leaves half a file.

## Where fabelica keeps its things

| What | Where |
|---|---|
| model library list | `libraries.json` in the configuration folder: `~/Library/Application Support/de.fabelica.app` (macOS), `%APPDATA%\de.fabelica.app` (Windows), `~/.config/de.fabelica.app` (Linux) |
| Modelica libraries installed from GitHub, and `libraries.json`, your list for every project | the library store, the folder `modelica-libraries` in `~/Library/Application Support/de.fabelica.app` (macOS), `%LOCALAPPDATA%\de.fabelica.app` (Windows), `~/.local/share/de.fabelica.app` (Linux); the environment variable `FABELICA_LIBRARIES` names another folder |
| recovery copies of unsaved work | `recovery-…json` in the data folder: the same folder on macOS and Windows, `~/.local/share/de.fabelica.app` on Linux |
| the Micro-Cap 12 library, unpacked from its CD archive | `libraries/Micro-Cap 12` in the data folder |
| crash reports of the app itself | `panic.log` in the configuration folder |

The theme and the panel sizes are kept by the app's web view.
