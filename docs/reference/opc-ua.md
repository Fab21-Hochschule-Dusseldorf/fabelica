# OPC UA coupling

A Modelica run in **Real time** can be coupled to a PLC, a PLC simulator or an HMI over OPC UA: fabelica serves the model's signals, connects to the PLC's server, or both, beside a coupling over [PROFINET](../how-to/profinet.md): each coupling is on or off by itself, and they run side by side. They are kept in the project.

## Where it is set

| What | Where |
|---|---|
| the coupling dialog | the toolbar's **Coupling** button (Real time only; it reads the couplings on, *Server :port · Client · PROFINET*). Not while a run goes: the couplings start with the next run |
| the signals and their values | the bottom panel's **Signals**: name, direction, type, where the couplings take it (the server's node, the client's, the PROFINET channel), value, a field to set an input, *By hand* to force it |
| what the coupling says | the bottom panel's **Log**; an error there opens it |

A run in Design or Simulate is never coupled, whatever the dialog says.

## Signals

The coupling signals are the diagram's own connectors: every component drawn in the diagram (one with a `Placement`; not those inside a part) whose class name ends in `Input` or `Output`, such as `Modelica.Blocks.Interfaces.RealInput` or `Fabelica.Interfaces.BooleanOutput`. Its instance name is the signal's name.

| Connector class | Direction | Type | OPC UA data type (server) |
|---|---|---|---|
| `…Input`, its last name starting with `Boolean` | in: the PLC sets it | Bool | Boolean |
| `…Input`, its last name starting with `Integer` | in | Integer | Int32 |
| `…Input`, any other | in | Real | Double |
| `…Output`, its last name starting with `Boolean` | out: the PLC reads it | Bool | Boolean |
| `…Output`, its last name starting with `Integer` (a step chain's Step) | out | Integer | Int32 |
| `…Output`, any other | out | Real | Double |

- An input's value until the PLC sets one: its `start` modifier, a number or arithmetic of numbers (`273.15 + 60`); `true` is 1; none or `false`: 0. A `start` that names a parameter is refused when the run starts.
- A Bool is 1 or 0 to the model.
- A signal forced by hand (Signals panel, *By hand*): the value forced counts, not the model's (an output) nor the PLC's (an input).
- A run with no signals cannot be coupled as a client; the dialog asks for Input and Output connectors.

## Couplings

Each is switched on in the dialog by itself; none on: the run is not coupled.

| Coupling | fabelica | Each cycle |
|---|---|---|
| Server | an OPC UA server; a PLC, a PLC simulator or an HMI connects to it | the signals' values published with every report of the run (at most every 50 ms), subscribers told of changes; a client's write to an input goes to the model before its next step |
| Client | connects to the PLC's OPC UA server | every 100 ms: the inputs' variables read, those that changed given to the model; the outputs that changed written to the PLC |
| PROFINET | the stations of a pn-device-sim | every 50 ms ([Couple to a PLC over PROFINET](../how-to/profinet.md)) |
| MQTT | a client of an MQTT broker, for the model's MQTT blocks (`Fabelica.Automation.MQTT`), not for the diagram's signals | each step of the run: the messages that came taken at its start, the Publish blocks' changed values sent ([Exchange messages over MQTT](../how-to/mqtt.md)) |

Side by side, an output goes to every coupling that takes it; an input has one source:

- PROFINET takes the signals with a channel;
- the client takes the signals with a node id of their own, and by its template every other signal no channel takes;
- the server shows every signal; its clients write only the inputs neither of these feeds (the others are read-only there, showing the model's value);
- an input with a channel and a node id of its own both: neither client coupling starts, the Log says which (the dialog warns before).

The coupling starts once the model is compiled and running, and ends with the run: a PLC never sees a frozen plant. Closing the window stops the run and its coupling. A coupled run started in another window takes the coupling over.

## Server

| Field | Default | Does |
|---|---|---|
| Port | 4840 | the TCP port, 1 to 65535, on every network interface |
| Address | automatic | the address its endpoint names, which clients connect to: the computer's IP on the PLC's network. Empty: the interface of the default route (127.0.0.1 without a network) |
| User, Password | empty | a client must log in as this user; empty: anonymous (the server's own, not the client's) |
| Signed and encrypted connections only | off | the endpoint offers Basic256Sha256 Sign & Encrypt and nothing else; off: security None only |

The endpoint is `opc.tcp://<address>:<port>/`. Its address space:

| Node | Node id | Browse and display name | Access |
|---|---|---|---|
| folder *Signals*, under Objects | `ns=2;s=Signals` | `Signals` | |
| an input signal | `ns=2;s=<name>` | `<name>` | read, write; read where the client or PROFINET feeds it |
| an output signal | `ns=2;s=<name>` | `<name>` | read |

Namespace 2 is `urn:fabelica:signals`; application name `fabelica`, application and product URI `urn:fabelica`. A variable starts at 0 or false and takes the model's value with the run's first report; values that are not finite are not published. A write to an input takes Boolean, Double, Float, SByte, Byte, Int16, UInt16, Int32, UInt32, Int64 and UInt64 (a Boolean as 1 or 0); any other type is answered `BadTypeMismatch`. A port just freed by the run before is waited for up to 1 s.

## Client

| Field | Default | Does |
|---|---|---|
| Server address | `opc.tcp://192.168.0.1:4840` | the PLC's endpoint, `opc.tcp://…` |
| Node id of a signal without a variable of its own | `ns=3;s="DB_Sim"."{name}"` | the template: `{name}` stands for the signal's name (a PLC's data block `DB_Sim`); it must contain `{name}` |
| User, Password | empty | the login at the PLC's server; empty: anonymous (the client's own, not the server's) |
| Signed and encrypted | off | Basic256Sha256, Sign & Encrypt; off: security None |
| the signals' list | | each signal (← read from the server into the model, → written to it) with a node id of its own; empty: the template's (not for a signal with a PROFINET channel, while PROFINET is on) |

**Browse** lists the server's Objects folder; a click on a folder or object opens it (a variable opens too: a structure's members). Each level lists objects and variables, sorted by name, at most 5000 nodes in all; a variable shows its value's type (Boolean, Float, Double, Int16 …; none for a value that is no number).

| In the server list | Does |
|---|---|
| click a variable | its node id goes to the selected signal; the selection moves to the next signal without one |
| *match names* beside a folder | every signal gets the variable of its name found up to 4 levels below that folder |
| *match names everywhere* | the same from Objects |
| *Browse again* | a new session, the list read anew |

Names match without double quotes and in any case: the PLC's `"V101_Y"` is the signal `V101_Y`. A note says how many signals were found among how many variables. The browsing's session stays while the dialog is open.

**Coupling.** When the run starts, every signal's variable is read once: a variable missing or not readable ends the coupling with `no such variables at <url>, or none it can read: <signal> (<node id>: <status>), …`, the run goes on uncoupled. The connection must stand within 8 s. The type read then is the type written: an output goes to the PLC as Boolean (≠ 0), Float, SByte … UInt64 (rounded), or Double for any other. A server lost later is reconnected for as long as it takes; once back, every output is written anew.

An input's value read from the PLC reaches the model as it changes, and again once a second: a value set in the Signals panel holds a second at most; to hold it against the PLC, force it.

## Security

| What | How |
|---|---|
| encryption | Basic256Sha256 with Sign & Encrypt, or none; chosen per coupling |
| login | user name and password, or anonymous |
| fabelica's certificates and keys | created when first needed for an encrypted connection, in the data folder: `pki/server` and `pki/client` in `~/Library/Application Support/de.fabelica.app` (macOS), `%APPDATA%\de.fabelica.app` (Windows), `~/.local/share/de.fabelica.app` (Linux) |
| the other side's certificate | trusted as it comes, not checked: for a simulation on a lab network |
| the password | kept in memory until fabelica quits: in no file and not in the web view's storage. After a restart, a run with a login and no password is refused until it is typed again |

With a login and without encryption the dialog warns that the password crosses the network readable.

## The project file

The coupling is the `coupling` entry of `fabelica.json` in the diagram's folder (shared by the diagrams there), written whenever the dialog is closed with OK:

| Key | Value |
|---|---|
| `server`, `client`, `profinet` | each coupling on (`true`) or off ([PROFINET](../how-to/profinet.md)) |
| `port` | the server's port, a number |
| `host` | the server's address; missing or empty: automatic |
| `serverUser` | the server's login, its clients': missing or empty: anonymous |
| `serverSecure` | `true`: the server signed and encrypted only |
| `url` | the client's server address |
| `template` | the client's node id template, with `{name}` |
| `nodes` | the client's node ids of their own, signal name → node id |
| `user` | the client's login at the PLC; missing or empty: anonymous |
| `secure` | `true`: the client signed and encrypted |
| `pn` | PROFINET: the pn-device-sim's address, `http://127.0.0.1:8099` |
| `channels` | PROFINET: each signal's channel, signal name → `station/channel id` |
| `mqtt` | MQTT on (`true`) or off |
| `broker` | MQTT: the broker's address, `mqtt://127.0.0.1:1883` |
| `mqttUser` | MQTT: the login at the broker; missing or empty: anonymous |
| `clientId` | MQTT: the client ID; missing or empty: fabelica and a number of its own |
| `statusTopic` | MQTT: the topic of `online` and `offline`; missing or empty: none |

No password is written (`password`, the server's and the broker's neither); one in an older file is used and removed with the next write. A file from before with one `mode` (`"off"`, `"server"`, `"client"`, `"profinet"`) is read as that coupling on, a server's `user` and `secure` as its own; the next write has the switches. A diagram not saved in a folder yet, or in a folder without a `coupling` entry, uses the coupling last set on this computer; saving a diagram into a folder without one writes it there.

## Messages

| In the Log | Means |
|---|---|
| `OPC UA server: opc.tcp://…/ (anonymous, no security); signals at ns=2;s=<name>` | served; in the brackets the login (*anonymous*, *with a login*, or *with a login, unencrypted: its password readable on the network*) and the security (*no security*, *signed and encrypted only*) |
| `OPC UA client: coupled to <url> every 100 ms` | coupled as a client |
| `error: OPC UA server: port <n>: …` | the port is taken or not allowed |
| `error: OPC UA client: <url>: no connection within 8 s` | the server did not answer |
| `error: OPC UA client: no such variables at <url>, or none it can read: …` | these signals' node ids are not on the server, or it may not read them (the status says which) |
| `error: OPC UA client: <id> is no node id (ns=3;s=…)` | a node id, from the template or the signal's own, does not parse |
| `error: OPC UA client: the diagram has no signals to couple …` | no Input or Output connectors |
| `error: OPC UA client: …` while running | reading or writing failed; said as it starts, and as it changes once a second at most, not every cycle |
| `OPC UA client: working again` | all works again |
| `the coupling's login has no password …` | the run is refused: type the password in the dialog |
