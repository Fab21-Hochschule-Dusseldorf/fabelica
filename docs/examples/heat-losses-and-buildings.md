# Heat losses and buildings

Heat that leaves and heat that takes its time: a storage tank losing its heat through its wall overnight, a room heated by a heating curve, a district heating line whose water reaches the consumer twenty minutes later, and a house heated by three sources through a buffer store. See [Model heat losses, walls, radiators and rooms](../how-to/heat-and-buildings.md).

## Hot water storage overnight {#hotwaterstorage}

![The HotWaterStorage diagram: the storage tank, its steel wall, the insulation's heat loss to the surroundings and the heating band on the wall; the water's temperature indicated](../img/examples/HotWaterStorage.png)

**The plant.** A hot water storage tank of 500 l, 95 % full, at 60 °C, in a cellar at 15 °C (TA750). Its steel wall (120 kg) passes 1.2 kW/K to the water; 50 mm of mineral wool around it lose 3 W/K to the cellar. A heating band on the wall, under the insulation, gives E750_Q kW (0: off at night). The experiment is a night of 12 hours.

**What it shows.** [Heat losses](../how-to/heat-and-buildings.md): a HeatLoss through a WallCapacity, with the heat passed on through Q_In so that the band and the loss reach the same tank.

**Try it.** Set TA750 to 0 °C: the tank loses a third more, 60 K over the cellar instead of 45. Set E750_Q to 6 kW and plot `w750.T` beside TI750_PV: the wall runs ahead of the water.

**What you should see.** After 12 hours the water is at 57.24 °C: 2.8 K lost, 0.135 kW at the start. Cooling, the wall stays 0.10 K below the water; heated by the band at 6 kW for an hour, it runs 4.71 K ahead of it.

[Download HotWaterStorage.mo](HotWaterStorage.mo){ download="HotWaterStorage.mo" }

## Room heating by a heating curve {#roomheating}

![The RoomHeating diagram: the boiler's flow through mixing valve V755, the joint with the bypass, the pump, the flow temperature measured, the radiator, the return split back to the boiler and round the bypass; the room beside the radiator; the heating curve and the controller](../img/examples/RoomHeating.png)

**The plant.** A room (2 MJ/K, 150 W/K to the outside at TO755) is heated by a radiator of 6 kW (at 75/65/20 °C) in a mixing loop: the pump circulates the loop, the mixing valve V755 lets boiler water of 75 °C in and as much goes back, the rest of the return goes round through the bypass. A LookupTable1D, the heating curve, gives the flow temperature for the outside temperature (67 °C at −15 °C, 50.4 at 0, 30.3 at 15, 20 at 20), and the PI controller TIC755 holds it on the valve. QG755 adds internal gains. The room starts at 15 °C, and the experiment is a day.

**What it shows.** Weather-compensated heating: a curve laid out for this room and radiator holds it at 20 °C at any outside temperature, without measuring the room.

**Try it.** Set TO755 to −10 °C: the flow temperature rises to 61.5 °C, and the room still settles at 20 °C. Add QG755 = 1 kW of gains: the curve does not know of them, and the room gets 23.7 °C.

**What you should see.** At 0 °C outside the flow is held at 50.4 °C; at −10 °C at 61.47, at 15 °C at 30.3, at 19 °C at 22.9. After the day the room is within 0.1 K of 20 °C at each, and the radiator gives what the room loses: 150 W/K times the difference to the outside, 3 kW at 0 °C.

[Download RoomHeating.mo](RoomHeating.mo){ download="RoomHeating.mo" }

## District heating line {#districtheatingline}

![The DistrictHeatingLine diagram: the net's return into the boiler, the supply temperature measured at the plant, the long line in the ground, the temperature measured at the consumer, the consumer's valve; two controllers, a switch between them and the choice TIC770_FAR](../img/examples/DistrictHeatingLine.png)

**The plant.** A plant heats the net's return water (40 °C) in a boiler of up to 100 kW and sends it through 300 m of insulated DN 50 in the ground (TG770, 10 °C) to a consumer, whose valve V772 draws 0.48 kg/s at 50 %. Two PI controllers can set the boiler's power: TIC772 measures at the consumer, TIC771 at the plant; TIC770_FAR chooses, and the other follows in manual, so that the change is bumpless. TD770 is the line's transport time at the present flow.

**What it shows.** A control loop across a long line: the [LongPipe](../reference/library.md#longpipe) delays its water by its transport time and loses heat on the way. Measured at the consumer, the loop holds the right temperature but slowly, tuned for its longest dead time; measured at the plant, it is fast, but the consumer gets what the line leaves.

**Try it.** Switch TIC770_FAR off: TIC771 takes over without a jump, holds the plant at 70 °C within minutes, and the consumer gets 68 °C. Close V772_Y to 25 %: the transport time doubles to 40 minutes, and TIC772's swings take hours to die away.

**What you should see.** The transport time is 1214 s at the design flow. Started cold, the consumer sees nothing of the plant at first: at 500 s its water has cooled to 39.58 °C, as a line standing would. TIC772 then overshoots past 75 °C and after 8 hours holds 70 °C at the consumer, the plant 72.08 °C: the line's loss made up. With TIC771 the plant is at 70 °C after 10 minutes and the consumer gets 67.99 °C.

[Download DistrictHeatingLine.mo](DistrictHeatingLine.mo){ download="DistrictHeatingLine.mo" }

## Hybrid heating of a house {#hybridheating}

![The HybridHeating diagram: the house with its radiators, its pump and the mixing valve on the heating curve and its controller at the left; the heat pump with its pump and its controller at the top; the CHP unit with its pump at the right; the four buffer tanks in a row between the supply and the return header at the bottom; the log stove with its return boost, its thermostat and its pump at the bottom left](../img/examples/HybridHeating.png)

**The plant.** A house (650 W/K to the outside, 20 MJ/K; the outside temperature T_OUT, internal gains GAINS of 0.5 kW) is heated by its radiators (32 kW at 75/65/20 °C) from a supply header through the mixing valve M1 (Kvs 16, a three-point drive of 120 s): the heating curve asks for 50 °C − T_OUT at the supply, and a PI controller holds it. Between the supply and the return header lie four [buffer tanks](../reference/library.md#buffertank) of 500 l in a row, eight layers each, T1 at the cold end and T4 at the hot one. Three sources charge them: a [CHP unit](../reference/library.md#combinedheatpower) (5 kW electric, 9.5 kW of heat), heat led on T2's bottom (on below CHP_SP − 5 K, off above CHP_SP + 5 K); an air-to-water [heat pump](../reference/library.md#heatpump) (11.2 kW at 3.05 kW at A2/W35, its datasheet's map), on T4's top (HP_SP ± 2.5 K) and locked out while the stove's water is above 75 °C; and a water-heated [log stove](../reference/library.md#woodstove) (10 kW, 6 kW of it to the water) with its return boost, a thermostatic valve that lets the buffers' water in only above 60 °C. T4 holds a heating rod (HEATER). The day starts with the buffers at 45 to 60 °C.

**What it shows.** Several heat sources on one buffer store, each led by its own temperature in it, and the house drawing on the store by its own curve: the CHP unit, laid out for the base load, runs on, the heat pump covers what is left, and the stove's heat goes into the store and the room.

**Try it.** Set T_OUT to −10 °C: the curve asks for 60 °C, but the CHP unit and the heat pump give some 16.7 kW where the house loses 19.5 at 20 °C: the store falls to 50 °C, and the house cools to 16 °C within the day. Light the stove (FIRE): its 6 kW into the water and its warmth into the room bring the house to 22 °C, and the heat pump runs a quarter of the day.

**What you should see.** At 0 °C outside the supply is held at 50.0 °C, and the house settles at 21 °C. The CHP unit runs all day, 226 kWh of heat and 120 kWh of electricity. The heat pump starts three times and runs ten hours, 96 kWh of heat for 39 kWh of electricity (a COP of 2.5 at the store's 50 °C). The house takes 320 kWh: what the two gave, less what the buffers lose.

[Download HybridHeating.mo](HybridHeating.mo){ download="HybridHeating.mo" }

## Room temperature control, proven for all time {#roomtemperaturecontrol}

![The RoomTemperatureControl diagram as a signal flow: the set point SP into the PI controller tic, its output through the heater's gain power into the radiator, the radiator's heat into the room, the outside temperature TOUT and the internal gains GAINS into the room, the thermostat above taking the room's temperature back to the controller; the requirement blocks at the signals they watch, comfort and settled at the right](../img/examples/RoomTemperatureControl.png)

**The plant.** A room (2 MJ/K, 150 W/K to the outside at TOUT, internal gains GAINS) is heated by a radiator, its body and its water 134 kJ/K, 120 W/K to the room, from a heater of 10 kW. A thermostat on the wall measures the room with a lag of 2 min, and a PI controller (8 % per K, an integral time of 40 min) holds the set point SP of 21 °C. In the morning the room is at 19 °C, the radiator at 45 °C; it is −5 °C outside, with 0.25 kW of gains. The experiment is 12 hours.

Four [requirements](../how-to/requirements.md): comfort, *the room between 18 and 25 °C*; heater, *the heater never at its limits, between 1 and 99 %*; radiatorSafe, *the radiator never above 85 °C*, all three InRange; and settled, a Settles, *the room within 1 K of its set point from 6 h after the start on*.

**What it shows.** A control loop proven for all time. Between its limits the heater makes the loop linear, and its step between two samples is stable: a power of it contracts, a [Lyapunov function](../how-to/requirements.md#a-linear-loop-stable-and-bounded-for-all-time) of the loop. That bounds the room, the heater and the radiator for every set point and outside temperature in their ranges:

```sh
fabelica --mo-prove RoomTemperatureControl.mo --induct --const SP=20..22 --const TOUT=-10..-3 --range GAINS=0..0.5
```

All four are proven in some 60 s: the room between 18.08 and 24.55 °C, the heater between 15 and 81 %, the radiator between 37.8 and 82.6 °C, and from 6 h on the room within −0.80 and +0.93 K of its set point. With the gains constant too (`--const GAINS=0..0.5`) it is within −0.12 and +0.24 K by then: what the gains do at every step, in time with the loop's swing, keeps it that far from its rest. The gains may change at every step; the set point and the outside temperature hold, anywhere in their ranges. The bounds are the worst of all those runs, the loop's overshoot included, not one run's.

Two versions are not proven, and the proof says why: the heater would reach a limit, so the loop is no longer linear.

- With a heater of 6 kW the controller would need up to 126 % in a corner of the ranges.
- With the outside temperature changing at every step (`--range TOUT=-10..-3`), jumping in time with the loop's own swing, the heater would be driven down to −11 %. Changing by at most 0.72 K an hour in −10 to −5 °C (`--range TOUT=-10..-5 --rate TOUT=0.0002`), the heater and the radiator are proven, and the room stays above 17.89 °C, just short of comfort's 18; from 6 h on it is within −0.99 and +1.12 K of its set point, just short of settled's 1 K.

**Try it.** Run it: the room passes 21 °C after 53 minutes, overshoots to 22.23 °C and swings in. Set SP to 22 °C, or TOUT to −10 °C, and run again: each run stays within the bounds the proof gave. Raise the controller's gain Kp to 20: the loop swings more, and its proof ends at the heater's lower limit: the controller would ask for down to −48 %.

**What you should see.** The room is at 21.32 °C after an hour and at its highest, 22.23 °C, after 1 h 43 min; the heater is down to 28.1 % at 2 h 19 min. At four hours the room is at 20.59 °C, and from 6 h 21 min on within 0.1 K of 21 °C. The heater settles at 36.5 %: 3.65 kW, what the room loses at 26 K to the outside, less the gains. All four requirements hold.

![RoomTemperatureControl in the Requirements tab after its proof, set point and outside temperature constant in their ranges, the gains free in theirs, for all time: each requirement's verdict, its blocks marked in the diagram above](../img/examples/RoomTemperatureControl-proof.png)

[Download RoomTemperatureControl.mo](RoomTemperatureControl.mo){ download="RoomTemperatureControl.mo" }
