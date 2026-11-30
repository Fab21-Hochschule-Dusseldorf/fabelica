# Couple to a PLC over PROFINET

In **Real time** a run can be the plant behind a PLC's PROFINET IO devices: pn-device-sim, our PROFINET IO device simulator (a program of its own), shows the PLC its stations, and fabelica reads and sets their channels. The PLC talks PROFINET to the stations as to remote I/O; it never sees fabelica.

!!! note "Teaching only"
    pn-device-sim is no PROFINET device: it is meant for university and teaching use, on a lab network or with the PLC on the same computer.

## Set up the stations

1. Start pn-device-sim and configure its stations in its page (`http://127.0.0.1:8099`): a station per IO device of the PLC's project, its modules in their slots. Its manual says how.
2. Connect the PLC to them. Each channel of a station has an id, `slot.subslot.dir.n`: `3.1.in.0` is the first input channel of slot 3, which the PLC reads, `4.1.out.1` the second output channel of slot 4, which the PLC writes.

## Give the signals their channels

The diagram's signals are its top-level input and output connectors, as for [OPC UA](opc-ua.md#give-the-diagram-its-signals).

1. In **Real time**, click **Coupling** (the network icon) and choose **PROFINET: stations of a pn-device-sim**.
2. **pn-device-sim address**: its page's address, `http://127.0.0.1:8099`.
3. Click **Browse**, open a station and give each signal its channel: click a signal, then a channel. A model's input (←) takes an output channel, which the PLC writes; a model's output (→) takes an input channel, which the PLC reads. Or type `station/channel id` beside the signal: `rio-1/3.1.in.0`. A signal without a channel is not coupled.
4. Click **OK** and run. Every 50 ms fabelica reads the output channels into the model's inputs and sets the input channels the model's outputs changed. The **Log** says `PROFINET: coupled to the stations at … every 50 ms`.

A channel's value is the one the station's page shows: on or off for a digital channel, the physical value for a channel with a unit (mA, V, °C: its range from the PLC's parameters or the station's own setting), else the normalized one, else the raw one. Set a channel's range in pn-device-sim, not in the model.

A channel the station does not have, or one of the wrong direction, is named in the **Log**, and the run goes on uncoupled. A simulator that stops answering is said once in the **Log**, and again when all works (*working again*); then every output is set anew.
