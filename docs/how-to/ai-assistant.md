# Let an AI assistant use fabelica

fabelica includes an MCP server: started with `--mcp`, it lets an AI assistant that speaks the Model Context Protocol read and write schematics, simulate them and search the model libraries. It uses the same libraries as the app.

## Set it up

Add fabelica to the assistant's MCP configuration, with the path to the fabelica program:

```json
{ "mcpServers": { "fabelica": { "command": "/Applications/fabelica.app/Contents/MacOS/fabelica", "args": ["--mcp"] } } }
```

On Windows the program is `fabelica.exe` in the installation folder.

## What the assistant can do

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

Open a schematic the assistant wrote in fabelica to see it, and save it from there.
