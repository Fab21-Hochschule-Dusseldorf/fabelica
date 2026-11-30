# Install

## The release

The release for macOS (Apple Silicon, macOS 13.3 or later) is a disk image: open the `.dmg` of the [latest release](https://github.com/Fab21-Hochschule-Dusseldorf/fabelica/releases/latest) and drag fabelica into Applications. It comes with ngspice, the Modelica Standard Library and the manual, and keeps itself up to date: **fabelica → Check for Updates…**.

The app is not signed with an Apple developer certificate and not notarized, so macOS does not open it at the first start. Open it once by hand: start fabelica, close the message, then open **System Settings → Privacy & Security**, scroll to *"fabelica" was blocked* and click **Open Anyway** (on macOS 14 and older a right-click on the app and **Open** does the same). An update installed by the app itself needs this no more.

The release for Windows (x64) is an installer, `fabelica_…_x64-setup.exe` (or the `.msi`), with the same parts; it updates itself the same way (**Help → Check for Updates…**). The installers are not signed with a Windows certificate: SmartScreen warns at the first start, **More info → Run anyway** goes on. A release that has no Windows installer yet is a macOS one only.

There is no release for Linux: build it from source there.


## Build from source

You need Rust (stable), Node 20 or later, pnpm, CMake and Python 3 (a dependency is built from source), and the ngspice shared library for circuits (`brew install libngspice`, `apt install libngspice0`).

```sh
git clone https://github.com/Fab21-Hochschule-Dusseldorf/fabelica
cd fabelica
pnpm install
pnpm tauri dev                        # run it
MACOSX_DEPLOYMENT_TARGET=13.3 pnpm tauri build --bundles app    # the app, in src-tauri/target/release/bundle/
```

fabelica looks for ngspice in `NGSPICE_LIB`, next to its executable, in the usual Homebrew and Linux paths, and through the system loader. Process diagrams do not need it.

The Modelica Standard Library 4.1.0 and the Fabelica library come with it; the Modelica engine, rumoca, is compiled into the app (see [rumoca, the Modelica engine](explanation/rumoca.md)).

## Model libraries (optional)

For circuits, fabelica comes with its own symbols and a few default models (1N4148, 2N3904, 2N3906, switches); for more, add a model library: see [Use model libraries](how-to/model-libraries.md). For processes, add folders of your own Modelica packages: see [Use your own Modelica libraries](how-to/modelica-libraries.md).
