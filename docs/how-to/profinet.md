# Couple to a PLC over PROFINET

In **Real time** a run can be the plant behind a PLC's PROFINET IO devices: pn-device-sim, our PROFINET IO device simulator (a program of its own), shows the PLC its stations, and fabelica reads and sets their channels. The PLC talks PROFINET to the stations as to remote I/O; it never sees fabelica.

!!! note "Teaching only"
    pn-device-sim is no PROFINET device: it is meant for university and teaching use, on a lab network or with the PLC on the same computer.

## Set up the stations

1. Start pn-device-sim and configure its stations in its page (`http://127.0.0.1:8099`): a station per IO device of the PLC's project, its modules in their slots. Its manual says how.
2. Connect the PLC to them. Each channel of a station has an id, `slot.subslot.dir.n`: `3.1.in.0` is the first input channel of slot 3, which the PLC reads, `4.1.out.1` the second output channel of slot 4, which the PLC writes.

## Give the signals their channels

The diagram's signals are its top-level input and output connectors, as for [OPC UA](opc-ua.md#give-the-diagram-its-signals).

1. In **Real time**, click **Coupling** (the network icon) and turn on **PROFINET** (the OPC UA server or client may stay on beside it).
2. **pn-device-sim address**: its page's address, `http://127.0.0.1:8099`.
3. Click **Browse**, open a station and give each signal its channel: click a signal, then a channel. A model's input (←) takes an output channel, which the PLC writes; a model's output (→) takes an input channel, which the PLC reads. Or type `station/channel id` beside the signal: `rio-1/3.1.in.0`. A signal without a channel is not coupled.
4. Click **OK** and run. Every 50 ms fabelica reads the output channels into the model's inputs and sets the input channels the model's outputs changed. The **Log** says `PROFINET: coupled to the stations at … every 50 ms`.

A channel's value is the one the station's page shows: on or off for a digital channel, the physical value for a channel with a unit (mA, V, °C: its range from the PLC's parameters or the station's own setting), else the normalized one, else the raw one. Set a channel's range in pn-device-sim, not in the model.

The channels are saved in the folder's `fabelica.json`. Without a window, `fabelica --mo-serve Plant.mo` runs the diagram in real time coupled the same way, as long as PROFINET is on there ([Command line](../reference/command-line.md)).

## IO-Link devices

A station of pn-device-sim may be an IO-Link master: a PROFINET station whose ports each carry an IO-Link device, a sensor, a valve, an actuator, described by its IODD. Its manual says how to configure the master and its devices. fabelica couples to the devices, not to the master's bytes: each device channel in its unit, as the device's card in pn-device-sim shows it.

1. In **Browse**, open the master's station: below its own channels are its ports, **Port 1: …**, each a folder of its device's channels.
2. Give a signal a device's channel as any other. Its id is `station/p<port>:<channel id>`: `iolm-1/p1:1.in.0` is the channel 1.in.0 of the device on port 1, which the PLC reads; `iolm-1/p2:2.out.0` one of port 2's, which the PLC writes.
3. A channel of one bit (a switching output, a flag) is on or off, a Boolean signal's; any other is a number in its unit (°C, mm, %, or a count where the IODD gives none).

The model's outputs set the devices' input data, as a sensor would; its inputs read what the PLC sends a device. The PLC decodes a port's bytes itself (pn-device-sim exports a function block for each device). [Tutorial: IO-Link devices on a simulated master](../tutorial/io-link.md) couples a tank to two of them.

A channel the station does not have, or one of the wrong direction, is named in the **Log**, and the run goes on uncoupled. A simulator that stops answering is said once in the **Log**, and again when all works (*working again*); then every output is set anew.
