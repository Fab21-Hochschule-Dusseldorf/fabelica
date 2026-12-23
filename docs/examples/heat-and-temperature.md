# Heat and temperature

Water heated, cooled and mixed: heat exchangers between two nets, a mixing valve with a trim heater, and two temperature loops, one in split range, one switching. See [Build a control loop](../how-to/controllers.md) for the controllers and [Connect parts and set the medium](../how-to/connect-and-media.md) for the two nets of a heat exchanger.

## Product cooler {#productcooler}

![The ProductCooler diagram: the product through its flow meter, the heat exchanger, its temperature measuring point and the hand valve; the cooling water through control valve TV201 with its positioner and the exchanger's other side](../img/examples/ProductCooler.png)

**The plant.** A product (water, 80 °C, 3 bar) runs through the flow measuring point FI201, the heat exchanger HX201 (20 m², 2000 W/(m²·K)), the temperature measuring point TI201 and the hand valve HV201, half open. Its cooling water (15 °C, 3 bar) runs through the control valve TV201, set by TV201_Y, and the exchanger's other side. Each side is a net of its own, with its own NetMedium.

**What it shows.** A heat exchanger between two nets, each with its medium; the product's temperature set by the cooling water's valve.

**Try it.** Open TV201_Y to 100 %: the product leaves at 41.9 °C instead of 50.5. Close it to 10 %: 69.5 °C. The exchanger, 40 kW/K, is large enough for the cooling water's flow to decide.

**What you should see.** The product, 1.96 kg/s, leaves at 50.5 °C; the cooling water, as much at 50 %, leaves at 44.5 °C. The exchanger passes 241 kW: with both sides ideally mixed, (80 − 15)/(1/40 + 1/8.19 + 1/8.19) kW, 40 kW/K its K·A, 8.19 kW/K each side's flow times its heat capacity.

[Download ProductCooler.mo](ProductCooler.mo){ download="ProductCooler.mo" }

## Oil cooler with sand separator {#oilcooler}

![The OilCooler diagram: thermal oil through the plate heat exchanger, its temperature measuring point and the hand valve; river water by the river pump P805 through the sand separator, its underflow back to the river, control valve TV805 with its positioner and the exchanger in counter flow](../img/examples/OilCooler.png)

**The plant.** Thermal oil (90 °C, 4 bar) runs through a plate heat exchanger (5 m², 800 W/(m²·K)), the measuring point TI805 and the hand valve HV805, half open. Its cooling water comes from the river (12 °C): the river pump P805, at full speed (6 bar at no flow, 2 bar at 2 kg/s), sends it through the sand separator S805, whose underflow, S805_Y of what enters (5 %), goes back to the river with the sand, then through the control valve TV805 and the exchanger, in counter flow.

**What it shows.** A cooler worked out by its number of transfer units: the oil's and the water's heat capacity flows, K·A, and the effectiveness of counter flow. A pump on its curve, which delivers more only at less pressure, so that what the separator takes is missing at the cooler. And the [thermal oil](../reference/library.md#thermaloil), a medium of the Fabelica library.

**Try it.** Raise S805_Y to 20 %: the separator sends 0.42 kg/s back to the river. The pump, its pressure falling from 2.0 to 1.57 bar, delivers only 0.1 kg/s more, 2.1 kg/s, so the cooler gets 1.68 kg/s instead of 1.9, and the oil leaves 0.7 K warmer, at 52.7 °C: the oil's side, not the water's, limits this cooler. Close TV805_Y to 20 %: the cooling water falls to 1.17 kg/s and the oil leaves at 55 °C.

**What you should see.** 2.24 kg/s of oil; the pump delivers 2.0 kg/s of water at 2.0 bar, of which 5 % leaves the separator with the sand and 1.9 kg/s go on through the cooler. The effectiveness is 0.487, so the oil cools by 0.487 × (90 − 12) = 38 K, to 52 °C, giving up 187 kW.

[Download OilCooler.mo](OilCooler.mo){ download="OilCooler.mo" }

## Tempered water station {#temperedwaterstation}

![The TemperedWaterStation diagram: hot and cold water into three-way valve TV801 with its positioner, the trim heater E801, the line to the consumer, the temperature and flow measured, the consumer's hand valve](../img/examples/TemperedWaterStation.png)

**The plant.** The three-way valve TV801 mixes hot water (80 °C) at its way A with cold water (15 °C) at its way B; TV801_Y is the share of the hot way. The trim heater E801 adds E801_P (40 kW, at most 60), and 30 m of 40 mm pipe with four elbows take the water to a consumer behind the hand valve HV801, half open. TI801 and FI801 measure at the line's end.

**What it shows.** A [three-way valve](../reference/library.md#threewayvalve) that mixes, an electric heater in a line, and a pipe's pressure loss.

**Try it.** Set TV801_Y to 100 % and E801_P to 0: the consumer gets the hot water alone, 80 °C. Turn the heater up instead: each 10 kW add some 1.4 K.

**What you should see.** At 50 % the ways are equal, and hot and cold mix to 47.5 °C; the heater's 40 kW add 40/(1.68 × 4.184) = 5.7 K, so the consumer gets 1.68 kg/s at 53.2 °C. Fully to the hot way and unheated, 80 °C.

[Download TemperedWaterStation.mo](TemperedWaterStation.mo){ download="TemperedWaterStation.mo" }

## Split-range temperature control {#splitrangetemperature}

![The SplitRangeTemperature diagram: cold water, hot water and the feed into the tank, its outlet nozzle; the temperature to the controller, its output through the split range to the two valves](../img/examples/SplitRangeTemperature.png)

**The plant.** A tank, fed at 30 °C through V701, is tempered by cold water (10 °C, valve V702C) and hot water (90 °C, valve V702H), and runs off through a nozzle at its bottom. One PI controller, TIC702, holds TT702 at TIC702_SP (40 °C) through a SplitRange: from 0 to 50 % of its output the cold water valve goes from open to closed, from 50 to 100 % the hot water valve from closed to open.

**What it shows.** Heating and cooling by one controller in [split range](../how-to/controllers.md): at 50 % both valves are shut.

**Try it.** Set TIC702_SP to 25 °C in Real time: the output falls through 50 %, the hot water valve closes and the cold water valve opens. Open the feed, V701_Y: more water at 30 °C, and the valve that tempers it opens further.

**What you should see.** At 40 °C hot water must add a fifth of the feed, (40 − 30)/(90 − 40): the controller stands at 55 %, the hot water valve at 10 %, the cold one shut. At 25 °C cold water must add a third, (30 − 25)/(25 − 10): the output is 41.7 %, the cold water valve at 16.7 %, the hot one shut.

[Download SplitRangeTemperature.mo](SplitRangeTemperature.mo){ download="SplitRangeTemperature.mo" }

## Two-point control with dead time {#twopointtemperature}

![The TwoPointTemperature diagram: the feed into the tank with its electric heater, the outlet nozzle and a measuring point down the line; the temperature through a dead time to the two-point controller, its output as the heater's power](../img/examples/TwoPointTemperature.png)

**The plant.** A tank, flowed through by 0.12 kg/s of water at 20 °C, has an electric heater of 20 kW, switched by a TwoPointController: on below 39 °C, off above 41 °C. The temperature is measured down the outlet line, which takes 41.6 s to get there: a DeadTime of 41.6 s.

**What it shows.** A switching controller and what a dead time does to it: the tank swings wider than the controller's band, because the controller learns of every turn 41.6 s late.

**Try it.** Plot `tank.T` and `line705.Y`, what the controller sees: the second is the first, 41.6 s later. Set the dead time, line705's T, to 10 s: the swing narrows to about 38.8 to 41.2 °C.

**What you should see.** After the first 20 minutes the tank swings between 38.0 and 42.0 °C, though the controller switches exactly at 39 and 41 °C. By hand: heating, the tank runs towards 60.65 °C with a time constant of 780 s, and in the 41.6 s before the controller sees 41 °C it gets to 42.02 °C; cooling, it gets to 38.01 °C.

[Download TwoPointTemperature.mo](TwoPointTemperature.mo){ download="TwoPointTemperature.mo" }

## Warm and cold water through a pipe, in colour {#pipetemperature}

![The PipeTemperature diagram: the world, the inlet's pulse, the pipe and the output Tout.](../img/examples/PipeTemperature.png)

**The plant.** Water flows at 0.1 m/s through a pipe of 2 m, the class `Pipe` beside the diagram: 20 cells of 100 mm, each mixed (`T[i]`), each cooling towards the room with a time constant of 120 s. At the inlet a pulse gives 80 °C for 5 s every 20 s, else 20 °C. Each cell is a `Pipe.Cell`, a class with a look of its own (`PipeCell.scad`): a glass tube and the water in it, whose `color` is its temperature on a scale from blue to red over `colorRange = {20, 80}` ([Build a machine in 3D](../how-to/machines-in-3d.md)). The cells are an array inside the pipe, `Cell cell[n]`, each given its place and its temperature by a modifier (`x = {…}`, `T = T`); the diagram draws no array, the 3D view draws each cell.

**Try it.** Run it with the 3D view open and play it back: each slug of warm water moves along the pipe, red at the inlet, and arrives at the outlet wider and cooler; the legend at the bottom left gives the scale. Plot `Tout`. Set the pipe's `v` to 0.2: the slugs pass in half the time and arrive warmer. Set its `tau` to 30: they cool on the way.

**What you should see.** The first slug's warmest reaches the outlet at 21.5 s, the pipe's 20 s plus half the slug; there `Tout` rises to 42.1 °C, not 80: 20 mixed cells smear a slug of 5 s out over the pipe, more than a real pipe's dispersion does (more cells, less smear), and it loses a sixth of its warmth to the room on the way. The pipe's middle, `pipe.T[10]`, is 48.7 °C at 10 s, 30 s and 50 s: each the same phase of the inlet's 20-s pulse.

[Download PipeTemperature.mo](PipeTemperature.mo){ download="PipeTemperature.mo" } and its pipe, [Pipe.mo](Pipe.mo){ download="Pipe.mo" } and [PipeCell.scad](PipeCell.scad){ download="PipeCell.scad" }, beside it
