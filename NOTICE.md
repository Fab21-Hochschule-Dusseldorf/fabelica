# Third-party software

fabelica is licensed under the GNU Affero General Public License v3.0 or later ([LICENSE](LICENSE)).
It is built on the software below. The full license texts of every component, including all
Rust crates and JavaScript packages, are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt);
the app shows them under About (the ⓘ button in the toolbar).

| Component | Used for | License |
|---|---|---|
| [ngspice](https://ngspice.sourceforge.io) | Simulation engine (bundled with the Windows and macOS apps) | Modified BSD; parts LGPL-2.0+, GPL-2.0+, MPL-2.0, public domain |
| [Tauri](https://tauri.app) | App framework (Rust) | MIT OR Apache-2.0 |
| [React](https://react.dev) | User interface | MIT |
| [CodeMirror 6](https://codemirror.net) | The Text view's editor | MIT |
| [uPlot](https://github.com/leeoniya/uPlot) | Waveform plots | MIT |
| [three.js](https://threejs.org) | The 3D view | MIT |
| [Mediabunny](https://mediabunny.dev) | The 3D view's animation as a video (MP4) | MPL-2.0 |
| [OpenSCAD](https://openscad.org) | The 3D view: a class's OpenSCAD file made its parts (its WebAssembly build, bundled) | GPL-2.0-or-later; the build links CGAL (GPL-3.0-or-later) and others |
| [BOLTS](https://github.com/boltsparts/BOLTS) | The 3D view: the Handling parts' screws, its hexagon socket screws ISO 4762 and ISO 10642 (its OpenSCAD modules and tables, in the Conveyor's look) | LGPL-2.1-or-later |
| [Zustand](https://github.com/pmndrs/zustand) | App state | MIT |
| [Tailwind CSS, tailwind-merge, clsx](https://tailwindcss.com) | Styling | MIT |
| [Lucide](https://lucide.dev) | Icons | ISC |
| [IBM Plex (via Fontsource)](https://github.com/IBM/plex) | Fonts | OFL-1.1 |
| [Vite](https://vite.dev) | Build tool (small runtime helper in the app) | MIT |
| [OpenPCB](https://github.com/OpenPCB-app/OpenPCB) | Design tokens, theme, UI primitives (code adapted) | AGPL-3.0-or-later |
| [SwiftFlow](https://github.com/aaurelions/SwiftFlow) | Canvas interaction: zoom, MiniMap, Controls (code ported) | MIT |
| [rumoca](https://github.com/CogniPilot/rumoca) | Modelica compiler, simulator and formatter; reads the classes a diagram's symbols come from | Apache-2.0 |
| [Modelica Standard Library 4.1.0](https://github.com/modelica/ModelicaStandardLibrary) | Modelica classes to place and simulate (its .mo sources, bundled; without its Resources) | BSD-3-Clause |
| [async-opcua](https://github.com/FreeOpcUa/async-opcua) | OPC UA server coupling of a running model | MPL-2.0 |
| [Z3 (and its Rust bindings z3.rs)](https://github.com/Z3Prover/z3) | places faceplates over the diagram without overlaps | MIT |
| [libloading](https://github.com/nagisa/rust_libloading) | Loads the ngspice library | ISC |
| [serde, serde_json](https://serde.rs) | Data exchange | MIT OR Apache-2.0 |
| [LLVM OpenMP runtime](https://openmp.llvm.org) | Windows: needed by ngspice.dll | Apache-2.0 WITH LLVM-exception |
| [libsndfile](https://github.com/libsndfile/libsndfile) | Windows: needed by ngspice.dll | LGPL-2.1-or-later |
| [libsamplerate](https://github.com/libsndfile/libsamplerate) | Windows: needed by ngspice.dll | BSD-2-Clause |
| [rp2350js](https://github.com/c1570/rp2350js) | The MCU blocks' RP2350 emulator (bundled, with fabelica's fixes; runs in Node.js) | MIT |
| About 370 further Rust crates | Dependencies of Tauri, rumoca and the above | MIT, Apache-2.0, ISC, BSD, Zlib, Unicode-3.0, MPL-2.0 |

## Used, but not included

| Component | Used for | License |
|---|---|---|
| [Node.js](https://nodejs.org) | MCU blocks: runs their emulator; the installed one (18 or later), else the official 26 LTS build downloaded on first use, checked against its SHA-256 | MIT (with its bundled parts' licenses) |
| [MicroPython](https://micropython.org) | MCU blocks: the firmware MicroPython, the official build 1.29.0 for the Pico 2 / Pico 2 W, downloaded on first use, checked against its SHA-256 | MIT |
| [Git](https://git-scm.com) | Version history: runs the installed git | GPL-2.0 |
| tar / unzip | Micro-Cap library: unpacking the archive the user chose (system tools) | BSD-2-Clause / Info-ZIP |
| WebView2 (Windows), WebKit (macOS, Linux) | The system's web view | Microsoft license; LGPL-2.1 and BSD |
| [LTspice (Analog Devices)](https://www.analog.com/ltspice) | Optional: a local installation's symbols are read, its model library once the user switches it on | Proprietary (Analog Devices); not distributed with fabelica |
| [Micro-Cap 12 (Spectrum Software)](https://spectrum-soft.com/download/download.shtm) | Optional: model library unpacked from the CD archive (mc12cd.zip) the user chooses | Freeware since 2019; its models carry their makers' terms; not distributed with fabelica |

LTspice is a trademark of Analog Devices, Inc.; Micro-Cap of Spectrum Software; MATLAB is a registered trademark of The MathWorks, Inc. fabelica (a fork of nomospice) is an independent project, not affiliated with or endorsed by them, and ships none of their files: it reads and writes the LTspice file formats for compatibility. Origin of its own parts: the built-in circuit symbols are drawn for nomospice; the Fabelica library's icons are drawn by its generator (scripts/library.py); only what an .asc file depends on follows LTspice's symbols of the same name (pin positions, pin names and order, attribute names, where their labels sit). Its default device models (1N4148, 2N3904, 2N3906) are its own estimates from public datasheet values (forward voltage, current gain, transit frequency, junction capacitances, recovery time), not taken from a vendor's or LTspice's library; its op-amp, logic-gate, switch and line models are written for nomospice. Model libraries found on the computer (LTspice's, a Micro-Cap install) are listed switched off: they come with their own terms, and the user decides whether to use them. fabelica passes no model library's text to AI clients (MCP).
<!-- generated by scripts/licenses.mjs from src/third-party.json -->
