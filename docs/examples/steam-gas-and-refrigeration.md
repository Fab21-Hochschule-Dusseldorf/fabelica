# Steam, gas and refrigeration

Plants whose medium changes its phase or is a gas: a steam boiler on water and steam after IF97, a gas turbine set on air and methane, and a heat pump on the refrigerant R134a. They run slower than the water plants, because their media are more costly (see [Media and nets](../explanation/library.md#media-and-nets)).

## Steam boiler {#steamboiler}

![The SteamBoiler diagram: the feed water through control valve FV401 with its positioner into the steam drum B401, the burner's heat on the drum, its pressure and level indicated, the steam through control valve PV401 with its positioner to the header](../img/examples/SteamBoiler.png)

**The plant.** A boiler's steam drum, B401, of 10 m³, half full at 10 bar. Feed water (20 bar, 120 °C) comes in through the control valve FV401 (FV401_Y, 25 %); the burner heats the drum with B401_Q (2425 kW); the steam leaves through the control valve PV401 (PV401_Y, 80 %) to a header at 5 bar. PI401 and LI401 indicate the drum's pressure and level. Water and steam are `Modelica.Media.Water.StandardWater` (IF97).

**What it shows.** A two-phase vessel in balance, and a plant without its controllers: holding a drum's pressure and level is the PLC's work, here yours. Its inputs start where the drum holds: the burner evaporates as much as the steam valve lets out at 10 bar, and the feed valve lets in as much.

**Try it.** Raise B401_Q to 3000 kW: the pressure climbs, to 11.7 bar within ten minutes, where the steam valve passes what the burner now makes, 1.3 kg/s; against it less feed water gets in, 0.97 kg/s, and the level falls, by 2.5 cm in those ten minutes. Open FV401_Y to 30 % instead: 1.29 kg/s of feed water, the level rises by 3 cm in ten minutes, and the colder water pulls the pressure down a little, to 9.86 bar. Open PV401_Y to 90 %: the pressure falls, to 9.3 bar in ten minutes.

**What you should see.** The drum in balance: the burner's 2425 kW evaporate 2425/2272 = 1.067 kg/s (feed water at 505 kJ/kg, steam at 2777 kJ/kg), which the steam valve at 80 % passes at 10 bar and the feed valve at 25 % lets in. In the first seconds, while the positioners open the valves, the pressure rises to 10.09 bar; then it settles back, to 10.00 bar at 600 s, and the level stays at 1.00 m, within about a millimetre.

[Download SteamBoiler.mo](SteamBoiler.mo){ download="SteamBoiler.mo" }

## Gas turbine set {#gasturbine}

![The GasTurbine diagram: ambient air through measuring point 1 into compressor K804, measuring point 2, the combustion chamber with the burner's heat, measuring point 3, turbine T804, measuring point 4 to the exhaust, each point with a pressure and a temperature indicator; above them the shaft SH804 between turbine, compressor and the generator's load; to the right the speed governor SIC804 and the temperature limiter TIC804 on a selector that sets the fuel](../img/examples/GasTurbine.png)

**The plant.** The compressor K804 draws in ambient air (1 bar, 15 °C) and delivers it into the combustion chamber CC804 (200 l at some 4 bar), which the burner B804 heats by burning methane (50 MJ/kg). The hot gas expands in the turbine T804 to the ambient. Compressor, turbine and generator sit on one shaft, SH804 (5 kg·m² at 3000 1/min): the turbine drives the compressor, and the generator takes the rest, G804_LOAD (100 kW). The speed governor SIC804 sets the fuel to hold SIC804_SP (100 %). The limiter TIC804 takes the fuel over through the selector SEL804 once the turbine inlet would get hotter than TIC804_SP (800 °C). Pressure and temperature are shown at four points: before and after the compressor (1, 2), after the combustion chamber (3) and after the turbine (4). Only the fuel's heat reaches the air. Its mass, some 1 % of the air's, ends in the boundary `burnt`.

**What it shows.** A gas cycle on an ideal gas (`Modelica.Media.Air.DryAirNasa`) with the [Compressor](../reference/library.md#compressor), the [Turbine](../reference/library.md#turbine), the [Shaft](../reference/library.md#shaft) and the CombustionChamber of [Thermal](../how-to/heat-and-buildings.md). Most of the turbine's power goes to its own compressor. The shaft's speed follows from its power balance, and a governor with a limiter on a selector holds it.

**Try it.**

- Drop G804_LOAD to 20 kW. The shaft speeds up to about 103 % before the governor has taken the fuel back, then settles at 100 % again, the turbine inlet at some 460 °C.
- Raise G804_LOAD to 110 kW. The governor holds the speed with more fuel, the turbine inlet at 781 °C.
- Raise G804_LOAD to 140 kW, more than the set gives below its limit. The limiter takes the fuel (SEL804's U2Selected), the inlet stays near 800 °C, and the shaft slows down and comes to rest. A real set would shed its load or trip long before.

**What you should see.** At 100 kW the four points read 1 bar and 15 °C, 4.46 bar and 201 °C, 4.05 bar and 747 °C, 1.0 bar and 490 °C. The compressor takes 190 kW (JI804K_PV) and the turbine gives 290 kW (JI804T_PV), leaving 100 kW for the generator (JI804_PV), a sixth of the fuel's heat. That takes 0.012 kg/s of gas, 60 % of the governor's range. The delivery is above 4.3 bar from the start, as the chamber starts at its pressure.

[Download GasTurbine.mo](GasTurbine.mo){ download="GasTurbine.mo" }

## Heat pump with R134a {#heatpump}

![The HeatPump diagram: the evaporator with ground water on its other side, the suction gas measured, the compressor, the hot gas measured, the condenser with the heating water, the liquid measured, the expansion valve back into the evaporator; the coefficient of performance computed](../img/examples/HeatPump.png)

**The plant.** A heat pump on R134a. The evaporator E101 takes heat from ground water (12 °C); the compressor V102 (10 m³/h swept, 80 % isentropic efficiency, its speed SC102_Y) draws in through the measuring point M101 and delivers through M102 into the condenser E103, which warms heating water (its return at 25 °C); the expansion valve TV104 (TV104_Y, 38.4 %) throttles the condensate through M103 back into the evaporator. Outputs: the pressures, temperatures, superheat and subcooling, and the coefficient of performance COP.

**What it shows.** A refrigeration cycle on a [two-phase refrigerant](../reference/library.md#r134a) with the parts of [Process.Refrigeration](../reference/library.md#processrefrigeration), and how the expansion valve sets the superheat.

**Try it.** Close the expansion valve to 34 %: the superheat rises to 14.7 K, the evaporation pressure falls, and the COP drops to 5.2. Open it to 45 %: the superheat falls to 0, liquid reaches the compressor. Slow the compressor, SC102_Y to 70 %: less heat (5.6 kW instead of 7.0) at a better COP, 6.5.

**What you should see.** At its valve's 38.4 % it settles at the operating point it was laid out for: evaporating at 0 °C (2.93 bar), condensing at 45 °C (11.6 bar), 10 K of superheat, 15 K of subcooling, a COP of 5.38. What the condenser gives is what the evaporator takes plus the compressor's work.

[Download HeatPump.mo](HeatPump.mo){ download="HeatPump.mo" }

## Air-to-water heat pump with R410A {#airsourceheatpump}

![The AirSourceHeatPump diagram: the outdoor air through the finned evaporator and out, its temperature measured, the suction gas measured, the compressor, the hot gas measured, the plate condenser with the heating water and its supply temperature measured, the liquid measured, the expansion valve set by the superheat controller back into the evaporator; the coefficient of performance computed](../img/examples/AirSourceHeatPump.png)

**The plant.** An air-to-water heat pump on R410A, laid out after a nameplate: 11.2 kW of heat at 3.05 kW of electric power at A2/W35 (outdoor air at 2 °C, heating water from 30 to 35 °C, after EN 14511), a COP of 3.67, a supply of 55 °C at most. The fan draws the outdoor air (1.6 kg/s, some 4500 m³/h; moist, at EN 14511's A2(1): 2 °C, 1 °C wet bulb, 84 % relative humidity) through the finned evaporator E101; the scroll compressor V102 (7.32 m³/h swept, 51.8 % isentropic efficiency with its motor's losses, its speed SC102_Y) draws in through M101 and delivers through M102 into the plate condenser E103, which warms the heating water (0.54 kg/s); the electronic expansion valve TV104 throttles the liquid from M103 into the evaporator, its position set by the superheat controller TDC101 (set point TDC101_SP, 5 K). Outputs: the pressures, temperatures, superheat and subcooling, the cooled air's and the heating supply's temperature, and the COP.

**What it shows.** A heat pump whose source is moist air (Modelica.Media.Air.MoistAir: what condenses on the fins gives its heat too), on [R410A](../reference/library.md#r410a), a refrigerant of high pressures (6.8 bar evaporating, 22 bar condensing); a superheat controller in place of a fixed valve; and how outdoor and supply temperatures set what the heat pump gives.

**Try it.** Slow the compressor, SC102_Y to 70 %: 8.1 kW at a better COP, 3.90, the supply 33.6 °C. Raise TDC101_SP to 10 K: the evaporator holds less liquid, the evaporation pressure falls to 5.9 bar and the COP to 3.42. In the design, set the outdoor air (`outdoor`) to −7 °C with its moisture, X = {0.0018, 0.9982} (80 %): 9.3 kW at a COP of 3.28 (the datasheet, its defrosting included: 8.9 kW, 3.00). Set the heating return (`heating_return`) to 50 °C: the supply reaches 54.5 °C at 34 bar, with 10.1 kW at a COP of 2.51 (the datasheet's A2/W50: 2.52) and the hot gas at 117 °C.

**What you should see.** It settles at its nameplate: 11.2 kW of heat at 3.05 kW (COP 3.68), the supply at 35.0 °C, evaporating at −5 °C (6.79 bar) with the cooled air at −0.8 °C (moist air gives up its water's heat as it cools: dry, it would leave at −3 °C), condensing at 37 °C (22 bar) with 3.7 K of subcooling, the hot gas at 86 °C. What condenses leaves with the air as fog: no frost on the fins and no defrosting, which a real heat pump at 2 °C does now and then.

[Download AirSourceHeatPump.mo](AirSourceHeatPump.mo){ download="AirSourceHeatPump.mo" }
