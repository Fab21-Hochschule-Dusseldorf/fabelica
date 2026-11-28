# Flow and pressure

Valves and fittings in water lines: a pressure reduced by a control valve and by a self-acting one, a safety valve, a check valve and a filter behind a pump, an orifice that measures a flow, and one flow following another. See [Use check valves, pressure reducers and filters](../how-to/fittings.md) for the fittings that act by themselves.

## Pressure reducing station {#pressurereducingstation}

![The PressureReducingStation diagram: the supply at 10 bar, control valve PCV501 with its positioner, the pressure indicator, a joint to the consumer's hand valve and to safety valve PSV501 to the atmosphere](../img/examples/PressureReducingStation.png)

**The plant.** Water at 10 bar is reduced by the control valve PCV501 (set by PCV501_Y, 30 %) for a consumer behind the hand valve HV501, half open. The indicator PI501 measures the pressure behind the control valve and switches PSH501 above 5 bar. The safety valve PSV501 opens at 6 bar (5 bar over the atmosphere) and closes again at 5 bar.

**What it shows.** A safety valve doing its work when the control valve opens too far, and its blowdown: it closes well below where it opened.

**Try it.** In Real time set PCV501_Y to 100 %: the pressure rises, PSH501 comes on, the safety valve opens fully and blows 3.5 kg/s to the atmosphere, which holds the pressure at 5.5 bar. Set it back to 30 %: the safety valve closes as the pressure falls below 5 bar.

**What you should see.** At 30 % the pressure is 4.24 bar, the consumer gets 2.0 kg/s, PSH501 is off and the safety valve stays shut. At 100 % PSH501 is on and the safety valve is fully open, blowing off more than 0.1 kg/s.

[Download PressureReducingStation.mo](PressureReducingStation.mo){ download="PressureReducingStation.mo" }

## Building water supply {#buildingwatersupply}

![The BuildingWaterSupply diagram: the mains at 6 bar, backflow preventer BV790, pressure reducer PCV790, the building's header with consumers V791 and V792](../img/examples/BuildingWaterSupply.png)

**The plant.** A building takes its water from the mains at 6 bar, through the backflow preventer BV790 and the pressure reducer PCV790, which holds 4 bar (absolute) with a proportional band of 0.5 bar. Two consumers, V791 (open) and V792 (shut), draw from it. PI790_PV is the reducer's gauge.

**What it shows.** A self-acting regulator: it needs no drive and no signal, and like any proportional controller it gives way under load, its pressure the lower the more is drawn.

**Try it.** In Real time open V792_Y to 100 %: the pressure falls from 3.82 to 3.60 bar. Shut both: it rises to 4.00 bar, and the reducer closes.

**What you should see.** With one tap open, 3.816 bar and 1.395 kg/s; with both, 3.605 bar and 1.342 kg/s each; with both shut, 4.000 bar.

[Download BuildingWaterSupply.mo](BuildingWaterSupply.mo){ download="BuildingWaterSupply.mo" }

## Cooling water pump and filter {#coolingwaterloop}

![The CoolingWaterLoop diagram: the cold water tank T795, pump P795 with its motor, check valve CV795, filter F795 with its differential pressure switch, the coolers, the return basin T796](../img/examples/CoolingWaterLoop.png)

**The plant.** The pump P795 takes cooling water from the tank T795 (2 m of water) through the check valve CV795 and the filter F795 to the coolers and into the return basin T796, whose inlet lies above its level. The filter collects the water's dirt, here made fast (F795_DIRT, 0.15 of its free area per m³), and its differential pressure switch PDSH795 trips above 0.4 bar and goes off below 0.3 bar. A rising edge of F795_CLEAN is a backwash.

**What it shows.** A filter that clogs over a run, its alarm and its cleaning; and a check valve that opens only above 0.3 bar, so that T795's head (0.2 bar) cannot push water through the pump while it stands.

**Try it.** Watch PDI795_PV rise in Real time. When PDSH795 comes on, set F795_CLEAN to 1: the filter is clean within a second and the alarm goes off. Switch P795_ON off: CV795_ZSO goes off and the flow stops.

**What you should see.** Clean, the pump delivers 4.11 kg/s and the filter takes 0.137 bar. As the dirt grows the differential pressure climbs, and PDSH795 trips at 0.4 bar, near 987 s; after a backwash the differential pressure is back at its clean value and PDSH795 is off. With the pump stopped nothing flows and T796's level stays at 0.48 m; with a check valve opening at 0.05 bar instead, 0.87 kg/s would run through the stopped pump.

[Download CoolingWaterLoop.mo](CoolingWaterLoop.mo){ download="CoolingWaterLoop.mo" }

## Flow measuring run {#flowmeasuringrun}

![The FlowMeasuringRun diagram: a given flow through the inlet run, the orifice plate between its two pressure taps, the angle valve, the inlet nozzle into the measuring tank; the differential pressure computed from the two indicators](../img/examples/FlowMeasuringRun.png)

**The plant.** A given flow of water, FZ802 (2 kg/s), runs through 10 m of 50 mm pipe, the orifice plate FO802 (25 mm in the 50 mm pipe) between its two pressure taps, the angle valve HV802 and a nozzle into the bottom of a measuring tank of 1 m². PDI802_PV is the orifice's differential pressure in mbar, LI802_PV the tank's level.

**What it shows.** How an orifice measures a flow: its differential pressure grows with the square of the flow. The tank, whose level rises by what has passed, measures the same flow a second way.

**Try it.** Set FZ802 to 1 kg/s: the differential pressure falls to a quarter, 40 mbar, and the level rises half as fast. Throttle HV802 to 30 %: the pressures before the orifice rise, its difference does not, because the flow is given.

**What you should see.** At 2 kg/s the orifice takes 160.9 mbar, the inlet run some 25 mbar and the nozzle 130 mbar; the tank's level rises from 0.1 m to 1.305 m in the 600 s, 2 mm a second.

[Download FlowMeasuringRun.mo](FlowMeasuringRun.mo){ download="FlowMeasuringRun.mo" }

## Ratio control of two streams {#ratiocontrol}

![The RatioControl diagram: stream A with its flow measured and its hand-set valve, stream B with its flow measured and its control valve with positioner, the joint and the mixture's temperature; the ratio station, the flow controller and the characteristic curve](../img/examples/RatioControl.png)

**The plant.** Stream A (20 °C) runs through its flow meter and a valve set by hand, V704A_Y (40 %). Stream B (60 °C) runs through its flow meter and an equal-percentage control valve. The RatioStation makes FFC704_R (0.5) times stream A the set point of B's flow controller FIC704, whose output, a share of the valve's full flow, a LookupTable1D turns into the valve's position. The streams join, and TT704 measures the mixture.

**What it shows.** Ratio control, and a valve's characteristic made linear by its inverse curve, so that the controller sees one gain over the whole range. The mixture's temperature tells the ratio. See [Build a control loop](../how-to/controllers.md).

**Try it.** Close stream A to 20 %: stream B follows it down, and the mixture stays at 33.3 °C. Set FFC704_R to 1: equal streams, 40 °C.

**What you should see.** Stream A is 3.136 kg/s, stream B half of it, 1.568 kg/s; the controller's output is 20 % and the valve at 58.86 %; the mixture is (20 + 0.5 × 60)/1.5 = 33.33 °C. At the ratio 1 the controller's output is 40 % and the mixture 40 °C.

[Download RatioControl.mo](RatioControl.mo){ download="RatioControl.mo" }
