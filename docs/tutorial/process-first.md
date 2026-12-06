# Your first process simulation

In this tutorial you open a small plant, look at its parts, run it once to its end and once in real time, and operate it by hand while it runs. It takes about ten minutes.

![The TankWithPlc example in the design: a feed, valve V101 with its positioner, a tank, its level indicator, pump P101 with its motor, valve V102 with its positioner, the outlet; signals to and from a PLC at the edges](../img/process-first/01-diagram.png)

Open the example **Tank with pump and heater** (TankWithPlc) from the start page: under **Fabelica**, click *Tanks and levels* to open it. It is a tank between a feed at 3 bar and an outlet at the ambient 1 bar: the feed valve V101 lets water in, the pump P101 and the outlet valve V102 take it out, a heater warms it and a level indicator measures it. The valves' positioners, the pump's motor and the heater take their commands from signals at the edge of the diagram (V101_Y, P101_ON, V102_Y, H101_Q); the level and the pump's feedback go out (LT101_PV, P101_RUNNING). In a plant these would come from a PLC.

The fluid lines are drawn black, the analog signals blue and the binary ones dashed violet; the legend in the corner says so. You are in **Design**, where you draw.

## Look at a part

![The tank selected: the Properties panel shows its class, its description and its parameters](../img/process-first/02-properties.png)

Click the tank. The **Properties** panel on the right shows what it is (Fabelica.Process.Vessels.StorageTank), what it does, and its parameters: a volume of 2 m³ and a height of 2 m, two ports, a level of 25 % at the start. A grey value is the class's default; a black one is set in this diagram. Click an empty spot to deselect it.

## Run it to its end

![Simulate: the pump's feedback and the level plotted over the 600 s of the experiment](../img/process-first/03-simulate.png)

Switch to **Simulate** at the top and click **Run**. The model runs its whole experiment, 600 seconds, as fast as it can, and plots the diagram's outputs: the pump runs from the start, and the level rises from 0.5 m until the tank is full at 1.9 m and spills. The **Model · Variables** tree on the left lists every part; tick a variable to plot it as well.

## Run it in real time

![Real time: the diagram with live values, the valves open and the pump running in a light grey with the words Open and Run, the tank's water at 31 %](../img/process-first/04-realtime.png)

Switch to **Real time**, set **Pacing** to 10× and click **Run**. Now the plant runs paced, ten simulated seconds per second, and the diagram is alive: the tank's water rises, the valves show their opening and the word Open, the pump says Run, the indicator shows the level in metres. Running, open or on is a light grey, stopped, closed or off a darker one, after ISA-101 (see [Operate a plant by hand](../how-to/operate-by-hand.md)). The plot above follows along.

## Operate it by hand

![The Signals panel: the outlet valve's set point at 90 %, the feed valve's at 50 %, and the level falling](../img/process-first/05-operate.png)

Open the **Signals** tab at the bottom. It lists the diagram's signals with their values. Type `90` into the **Set** field of V102_Y and press ++enter++. The positioner opens the outlet valve to 90 %, and the pump takes out more, 6.2 kg/s instead of 4.2; yet the level still rises, more slowly, because the feed valve, wide open, lets in 7.8 kg/s. Now type `50` into the **Set** field of V101_Y: the feed valve closes halfway and lets in 3.9 kg/s, less than the pump takes, and the level falls, by about 2 mm a second. This is what a PLC would do through OPC UA; the hand symbol beside each signal forces it, overriding even a PLC.

Click **Stop** when you have seen enough.

## What you have done

- opened a plant and read its parts' properties;
- run its experiment in **Simulate** and plotted it;
- run it paced in **Real time** with live values on the diagram;
- changed its inputs while it ran.

Next: [Build a tank system](process-build.md) draws a plant of your own. What else to try on this plant: its [example page](../examples/tanks-and-levels.md#tankwithplc).
