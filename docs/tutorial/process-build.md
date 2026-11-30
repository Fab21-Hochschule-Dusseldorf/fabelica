# Build a tank system

In this tutorial you draw a plant of your own: a feed, a valve, a tank, a second valve and an outlet. You place each part where you double-click, connect them, set what they need, and run them. It takes about fifteen minutes.

![A new, empty Modelica diagram in the design](../img/process-build/01-empty.png)

Click **New Modelica diagram** on the start page. You get an empty model in **Design**, with the **Library** on the left and the model's **Properties** on the right.

## Place the parts

![The quick search open where the diagram was double-clicked: "control valve" typed, the Fabelica library's ControlValve first, with its icon](../img/process-build/02-quick.png)

Double-click an empty spot on the left of the diagram. A search opens right there. Type `pressure boundary` and press ++enter++: a PressureBoundary, a boundary of the plant at a fixed pressure and temperature, lands where you clicked. Double-click to its right, type `control valve` and press ++enter++. The search ranks a class's own name first, so a few letters are enough: `cv` finds the ControlValve too.

![The parts placed: a PressureBoundary, a control valve, a storage tank, a second control valve, a second PressureBoundary turned to face left, and a NetMedium](../img/process-build/03-placed.png)

Place a **storage tank** to the right of the valve, a second **control valve** below and to the right of the tank, a second **pressure boundary** for the outlet, and a **net medium** below the outlet. To turn the outlet's PressureBoundary to face the line, select it and press ++ctrl+e++ (mirror). The NetMedium sets the medium of the fluid net it is connected to; its default is water. fabelica names each part after its class: pressureBoundary1, controlValve1, storageTank1, and so on.

!!! tip "Other ways to place a part"
    ++p++ opens the Component Library, where every class shows its icon, its connectors, its parameters and, for many, what it does. You can also drag a class from the Library panel onto the diagram. See [Place components](../how-to/place-components.md).

## Give the tank two ports

![The tank selected, NumberOfPorts set to 2: a second port halfway up its left side](../img/process-build/04-ports.png)

Click the tank. In its properties, set **NumberOfPorts** to `2` and press ++enter++. The tank now has two ports on its left side: N[1] at the bottom for the outlet, N[2] halfway up for the feed.

## Connect them

![All parts connected by black fluid lines: feed, valve, the tank's upper port; the tank's bottom port down and across to the second valve, to the outlet; the NetMedium on the outlet](../img/process-build/05-connected.png)

Press ++w++ for the connection tool. Click the feed's connector, then the first valve's left connector A. Connect the valve's right connector B to the tank's upper port N[2]. Then from the tank's bottom port N[1]: click it, click once below it to make a corner, and click the second valve's connector A. Finally connect the second valve's B to the outlet, and the NetMedium's connector to the outlet's line. Press ++esc++ when you are done. Fluid lines are drawn black; each part's connectors are named while you draw.

## Set what they need

![The feed PressureBoundary selected, its Pressure set to 3 bar](../img/process-build/06-feed.png)

A PressureBoundary is at 1 bar by default, the ambient pressure. Click the feed and set its **Pressure** to `3`: now there is something to push the water in. The outlet stays at 1 bar.

![The first valve selected: its input Position set to 60 %](../img/process-build/07-position.png)

A valve's **Position** is an input. Left unconnected it takes the value you give it in its properties: click the first valve and set **Input Position** to `60`, then the second to `40`. In a real plant a positioner or a PLC would set them; an input you leave empty takes 0 (closed).

## Run it

![Simulate: the tank's level rising from almost empty to 0.95 m in about 440 s, where it spills](../img/process-build/08-run.png)

Click an empty spot and set the model's **StopTime** to `600` seconds. Switch to **Simulate** and click **Run**. In the **Model · Variables** tree, open storageTank1 and tick **level**. The tank fills: the feed at 60 % brings in more than the outlet at 40 % can take, until the tank spills at 95 % of its height.

Before a run fabelica checks the diagram: if a part is marked with a red **!**, point at it to read what is wrong, such as two media in one net.

## What you have done

- placed parts with the quick search where you double-clicked;
- changed a part's parameter, which changed its connectors;
- connected fluid ports, with a corner in a line;
- set a boundary's pressure and two open inputs;
- set the experiment's length and plotted a variable.

Press ++cmd+s++ to save the diagram as a `.mo` file: it is plain Modelica, which other tools can read too.

Next: [Analyze a level control loop](level-loop.md) closes a loop around such a tank and analyzes it. The example [TankTransfer](../examples/tanks-and-levels.md#tanktransfer) is two such tanks, with a pump between them.
