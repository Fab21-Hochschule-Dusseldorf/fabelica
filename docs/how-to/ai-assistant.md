# Let an AI assistant use fabelica

fabelica includes an MCP server: started with `--mcp`, it lets an AI assistant that speaks the Model Context Protocol work with Modelica diagrams (the examples, check, run, prove their requirements, linearize, run test files, find the library's classes) and with SPICE schematics (read, write, simulate, search the model libraries). It uses the same libraries as the app.

## Set it up

Add fabelica to the assistant's MCP configuration, with the path to the fabelica program:

```json
{ "mcpServers": { "fabelica": { "command": "/Applications/fabelica.app/Contents/MacOS/fabelica", "args": ["--mcp"] } } }
```

On Windows the program is `fabelica.exe` in the installation folder.

## What the assistant can do

With Modelica diagrams. Each tool takes a diagram as a file (`path`), as text (`text`) or as one of the examples (`example`, by its name), and the Modelica libraries besides the configured ones (`libraries`).

| Tool | Does |
|---|---|
| `modelica_examples` | the examples, by theme and title; one by its name: its text, the files it brings, its page in the manual |
| `modelica_library` | the classes a diagram can use, by words of their names or descriptions; one by its name: its description, its parameters, inputs, outputs and parts with their types, its file |
| `write_schematic` | writes a diagram's text to a `.mo` file, where it parses (an existing file only when asked to overwrite it) |
| `modelica_check` | the check the window makes: errors and warnings, equations and variables; or the structure: states, BLT blocks, algebraic loops |
| `modelica_simulate` | runs a diagram to its end: the signals asked for at evenly spread instants or at given times, with parameters and inputs (expressions of time) set; its log, its solver's statistics, what stopped it, and each [requirement](requirements.md)'s verdict |
| `modelica_prove` | proves its requirements for every run asked, as `--mo-prove` does: inputs free, in ranges, constant or with a rate, over the experiment's time, for all time (`induct`), or the run and then for all time from where it is at its end (`induct` with `close` or `until`) |
| `modelica_linearize` | transfer functions, poles and zeros, margins and step response figures from its inputs to its outputs, at its start, where its run ends, or at its rest |
| `modelica_test` | runs a [test file](../reference/command-line.md#a-test-file): each case passed or not |

With SPICE schematics:

| Tool | Does |
|---|---|
| `simulate` | runs a schematic or netlist and returns the analysis, vector names, results, `.meas` values, warnings, the log, and the traces asked for (downsampled) |
| `netlist` | the SPICE netlist of a schematic, with each item's nets and each part's current expression |
| `read_schematic` | parts, net labels and directives of a schematic |
| `write_schematic` | writes `.asc` text to a file (an existing file only when asked to overwrite it) |
| `library_search` | searches the models and subcircuits of the libraries |
| `library_get` | a library part's kind, pins and library; the `.model` text only of fabelica's own default models |
| `examples` | the example schematics, a good starting point for the `.asc` format |

A model library's text stays on your computer: model files come with their makers' terms. The netlist the assistant gets has a comment line in place of each library definition, and when a circuit uses one (or a file it includes), a failed run's ngspice log and the warnings about the deck are not passed on; fabelica shows them.

Open a diagram or schematic the assistant wrote in fabelica to see it, and save it from there. A run the assistant starts stops after 300 s of computing; a proof may take minutes.
