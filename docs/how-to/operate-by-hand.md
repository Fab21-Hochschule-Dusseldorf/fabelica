# Operate a plant by hand

In **Real time** the diagram is the operator's screen (try it on the example [TankWithPlc](../examples/tanks-and-levels.md#tankwithplc)): the symbols show the plant's state, a click opens a part's faceplate, the diagram's inputs have controls, and any signal can be forced by hand (manual mode). Start a run first: choose **Real time** and press ++cmd+enter++ (see [Run, pace and take snapshots](run-and-snapshots.md)).

## Watch the plant

While the run goes, the symbols show what their icons say: a valve's opening, a pump running, a tank's level as a fill and in %, a transmitter's value. Their colors follow the high-performance HMI of ISA-101: a state in greys, running, open or on a light grey and stopped, closed or off a darker one, and the state as a word beside the symbol as well (Open/Closed, Run/Stop, On/Off; a part's parameter **ShowState** turns it off); what a vessel holds one muted blue whatever its medium; a live value's number in dark blue, its unit in grey, a set point (a controller's SP, an operator's value) in cyan; colour only for what is abnormal, a drive's discrepancy or a fault. An alarm shows its priority (ISA-18.2) as a box in the palette's alarm colour with its number: 1 Urgent red (a protective function, a trip), 2 High orange, 3 Medium yellow, 4 Low violet. A LimitSwitch's lamps and an indicator's switches (LI, PI, TI, FI: a box beside the bubble) take it from their parameter **Priority**, whose None keeps a switch a state in greys; an AnaMon shows the worst limit its value is beyond, alarm as 2, warning as 3, tolerance as 4. A Binary signal that is true is drawn in the palette's green. The connections keep their domain's colour. The palette is in the library, `Fabelica/Resources/Palette/isa101.json`, with its light and dark values, for an HMI that reads the diagram. Connectors nothing is connected to are left out, and so are the circles of the fluid, heat and measuring ports: the lines meet the symbols, a signal's arrow stays.

## Open a faceplate

1. Click a part, or right-click it and choose **Faceplate**.
2. The faceplate opens beside the part, apart from the others, and shows the part's values as the run goes: → marks an input, ← an output.
3. Drag it by its head to move it; **×** closes it. Open as many as you like; a click on a part whose faceplate is open brings that one to the top.

## Look inside a part

A part whose class is a diagram of your folder, a subsystem or a superstate made with **Create subsystem…** or **Create superstate…**, has its own parts. Right-click it and choose **Open instance**: its class's diagram opens in a window of its own and shows the run's values inside that part, its symbols and lines as live as the diagram's. A click on a part there opens its faceplate; **Open instance** there goes one level deeper. The window follows the diagram's next runs too. Values are read there, not set: inputs and forcing stay in the diagram's window. A part of a library's class has no diagram of yours: **Open instance** opens its faceplate.

![BatchAbort's superstate production opened as an instance in Real time: Heat and Dwell active, heat_Active true](../img/open-instance/instance.png)

## Set the diagram's inputs

The diagram's own input connectors (a `RealInput` or `BooleanInput` placed in the diagram: what a PLC sets) have a control beside them while the run goes:

- a binary input a switch: click it to turn it on or off;
- an analog input a slider from its **min** to its **max** (set as the connector's modifiers, such as `min = 0, max = 100`, or `min = -10, max = 10` for a voltage; a `Fabelica.Interfaces.RealInput` newly placed has `start = 0, min = 0, max = 100`, the range of a valve's or a drive's setpoint in %: change them in its Properties for another quantity; without them from 0 to its start value, to 1 at least, which suits few inputs: give an input you steer by hand its range): drag it or click where you want it.

The bottom panel's **Signals** tab (++cmd+l++) lists all of the diagram's signals: name, direction, type, OPC UA node (with PROFINET: channel) and value. For an input, type a value under **Set** and press ++enter++, or tick a binary one.

With a PLC coupled the PLC writes these inputs too: as an [OPC UA](opc-ua.md) server, its next change counts again; as an OPC UA client or over PROFINET, its value within a second (each is read anew once a second). To hold a value against the PLC, force it.

## Force a signal by hand

Forcing overrides what is seen; the equations under it go on. What the model or the PLC says no longer counts until you release it.

1. Find the hand button: in a faceplate beside a signal connector or a value that can be forced, or in the **Signals** tab's **By hand** column.
2. Click it. The signal is forced, at its value now.
3. Type the value it should have and press ++enter++, or tick a binary one.
4. Click the hand again to release it: the model's or the PLC's value counts again.

A forced value is shown in orange, its row marked; in a faceplate, pointing at it says the model's own value. A new run starts with nothing forced.

What can be forced:

- a signal connection from an output to an input, analog or binary: forced where it goes in, so the part that reads it sees the forced value. Forcing a part's output forces every connection it feeds;
- a part's input that nothing is connected to: its preset or the value given in the Properties panel;
- a value a part's class works out, such as a tank's `level`: what reads it (an indicator, and through it the PLC) sees the forced value, while the tank itself goes on filling or emptying;
- the diagram's own signals: an input forces the connections it feeds, an output what the PLC reads.

In **Simulate**, while a paced run goes, the same hand buttons are in the **Model · variables** tree.
