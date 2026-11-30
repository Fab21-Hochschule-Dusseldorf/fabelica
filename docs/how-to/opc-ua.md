# Couple to a PLC over OPC UA

In **Real time** a run can be coupled to a PLC (or a PLC simulator, or an HMI) over OPC UA: fabelica is the OPC UA server the PLC connects to, or a client of the PLC's own server.

## Give the diagram its signals

The coupling signals are the diagram's own input and output connectors, placed at its top level: `RealInput` and `RealOutput` for analog values, `BooleanInput` and `BooleanOutput` for binary ones (Fabelica.Interfaces has them; type `realinput` in the Component Library).

1. Place one per signal and name it as the PLC knows it: `V101_Y`, `P101_ON`, `LT101_PV`. The name is the signal's.
2. Connect an input to what the PLC commands (a drive's command, a valve's **Position**), an output to what the PLC reads (a transmitter's **PV**, a drive's feedback).

An input is what the PLC writes into the model, an output what the model writes for the PLC. Run once to see them in the bottom panel's **Signals** tab. The example [TankWithPlc](../examples/tanks-and-levels.md#tankwithplc) has its PLC's signals so.

## Make fabelica the server

1. Choose **Real time** and click **Coupling** (the network icon) in the toolbar. It cannot be changed while a run goes.
2. **Mode**: **Server: clients connect to fabelica**.
3. **Port**: 4840 unless another is wanted. **Address**: the IP address the PLC reaches this computer at, if it is on another network than the default route's; empty, fabelica takes the default route's.
4. Optionally a **User** and **Password** a client must log in with (empty: anonymous), and **Signed and encrypted connections only** (Basic256Sha256, with fabelica's own certificate).
5. Click **OK** and run (++cmd+enter++). The **Log** (++cmd+l++) says where the server is:

    ```text
    OPC UA server: opc.tcp://192.168.0.10:4840/ (anonymous, no security); signals at ns=2;s=<name>
    ```

6. Connect the PLC, PLC simulator or HMI to that address. The signals are under *Objects → Signals*, each `ns=2;s=<signal>` (`ns=2;s=V101_Y`): Double, Boolean or Int32, the inputs writable, the outputs read only. A client may subscribe to them.

fabelica takes a written value of any number type, true as 1 and false as 0.

## Make fabelica a client of the PLC

1. In **Real time**, click **Coupling** and choose **Client: fabelica connects to a PLC**.
2. **Server address**: the PLC's OPC UA server, `opc.tcp://192.168.0.1:4840`.
3. **Node id of a signal without a variable of its own**: a template, `{name}` standing for the signal's name. For a PLC's data block `DB_Sim`: `ns=3;s="DB_Sim"."{name}"`.
4. Set **User**, **Password** and **Signed and encrypted (Basic256Sha256)** as the server asks.
5. Give the signals their variables. The list on the left has each signal, ← read from the server into the model, → written to it. Either type a node id beside a signal (empty: the template's), or click **Browse** and pick from the server's address space:
    - click a signal, then a variable: the variable is the signal's, and the next signal without one is selected;
    - **match names** beside a folder gives every signal the variable of its name below that folder (quotes and case do not count: `"V101_Y"` is `V101_Y`); **match names everywhere** does so for the whole server (its first 5000 nodes).
6. Click **OK** and run. Every 100 ms fabelica reads the inputs from the PLC and writes the outputs that changed, each in its variable's own type. The **Log** says `OPC UA client: coupled to … every 100 ms`.

A signal whose variable the server does not have is named in the **Log** (*no such variables at …*), and the run goes on uncoupled. A connection that breaks is said once in the **Log**, and again when all works (*working again*); then every output is written anew.

## Check the coupling while it runs

The **Signals** tab lists each signal with its OPC UA node and its value as the model has it. An input can be set there by hand, and any signal forced: the PLC's writes then do not count until it is released (see [Operate a plant by hand](operate-by-hand.md)).

The coupling starts with each run and ends with it, so the PLC sees no frozen plant. It is kept in `fabelica.json` in the diagram's folder; the password is not: it is kept until fabelica quits, and a run with a user but no password typed since is refused.

!!! warning "A lab network"
    fabelica trusts the other side's certificate as it comes. Without encryption a password crosses the network readable: turn encryption on where the PLC can. For the details see the [OPC UA coupling reference](../reference/opc-ua.md).
