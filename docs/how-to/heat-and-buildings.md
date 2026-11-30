# Model heat losses, walls, radiators and rooms

A tank that never cools, a jacket that heats the contents the instant it is switched on, a room without walls: a plant model without these looks fine until the PLC program meets the real plant. The package `Fabelica.Thermal` holds the parts that give heat its delays and its losses: **HeatLoss**, **WallCapacity**, **Radiator**, **Room** and **CombustionChamber**. They are in the Component Library beside Tanks and HeatExchangers. A long line, whose water takes its time to get through and cools on the way, is a **LongPipe**, in Fittings beside the Pipe: see [Long lines](#long-lines-transport-time-and-heat-loss).

## How heat is wired

Heat goes as a signal: a heat flow **Q** in kW from one part to another part's **Q**, as a heating jacket's Q goes to a tank's Q. A part that needs a temperature reads it from a **measuring point** (a tank's `M[i]`, a wall's `MW`, a room's `M`, a line's MeasuringPoint) or from an input in °C. A positive Q heats what it goes to; a loss is a negative Q.

An input takes one connection, but a tank may have a heater and a loss at once. So the parts in between pass heat on: a HeatLoss adds its loss to what comes in at its **Q_In** and gives the sum at its Q, and so does a WallCapacity. Wire them as a chain, from the outside in:

    heater Q → HeatLoss Q_In … HeatLoss Q → WallCapacity Q_In … WallCapacity Q → tank Q

| Part | What it does | Connect |
|---|---|---|
| **HeatLoss** | Q = Q_In − UA·(T − TAmbient), T from its measuring point **M** | M to what loses the heat; Q to a tank's Q, a wall's Q_In, a heater's Power |
| **WallCapacity** | a wall of **Mass** and **cp** between a jacket and the contents, **UA_inner** to the contents; **TemperatureStart** as the tank's | M to the tank's measuring point; Q to the tank's Q; MW to a jacket's or a HeatLoss's M |
| **Radiator** | a heating body in a water line, heat output after EN 442, its water in **Cells** cells | A and B in the line; Q to a room's Q; TRoom from a room's T |
| **Room** | one temperature, a heat capacity and a loss to the outside | Q from a radiator; T or M to whatever reads the room's temperature |
| **CombustionChamber** | a gas line heated by a fuel's heat | A and B in the gas line; Q from a Burner's Q |

The [reference](../reference/library.md#thermal) lists every parameter and connector, and each part's preview in the Component Library shows what it does.

## Losses

**UA** is the heat that goes through the insulation per kelvin, in W/K. For an insulation it is its conductivity times its area over its thickness: 50 mm of mineral wool (0.04 W/(m·K)) on 3.7 m² is 0.04 · 3.7 / 0.05 = 3 W/K. A bare steel tank in still air loses some 10 W/(m²·K), so 37 W/K for the same area. For a room, UA is its transmission and ventilation loss coefficient in W/K: the design heat load divided by the design temperature difference.

**TAmbient** is the temperature of the surroundings, an input: connect it to a signal (the outside temperature, a Room's T), or leave it open and set its value in the HeatLoss's properties (20 °C unless you do), by hand in Real time too: a cold night.

A vessel of mass m and specific heat capacity cp cools exponentially towards TAmbient with the time constant m·cp/UA. Water of 0.1 m³ (416 kJ/K) through 100 W/K: 4165 s, a little over an hour, after which 37 % of its excess temperature is left. A 500 l hot water storage under 50 mm of insulation, 3 W/K: about eight days, so a night (12 h) costs it some 3 K of 60 °C. This is what the example [HotWaterStorage](../examples/heat-losses-and-buildings.md#hotwaterstorage) shows.

**A line's loss.** A Pipe (Fittings.Pipe) holds no water, so there is nothing in it to cool. A long line is a LongPipe, which holds its water and loses heat itself ([below](#long-lines-transport-time-and-heat-loss)). For a short one, put the loss where the water is held: into the next volume down the line (a tank's Q), or let an ElectricHeater stand for the line's content, its **Volume** that of the line, its **Power** from the HeatLoss's Q, the HeatLoss's M on a MeasuringPoint behind it. A heater that heats as well passes its power through the HeatLoss's Q_In.

## Walls

A jacket does not heat the contents directly: it heats the wall, and the wall the contents. A **WallCapacity** puts that wall in. It takes Q_In (the jacket's heat, or a HeatLoss's negative one), warms by Q_In − Q over Mass·cp, and gives Q = UA_inner·(T_wall − T_contents) to the contents. It starts at its **TemperatureStart**: give it the tank's. (It does not take the tank's temperature at the start by itself: a value taken at the start would be taken again when a run goes on from a snapshot, and the wall would lose what it held.)

The wall has two time constants: its own, Mass·cp/UA_inner (120 kg of steel, 60 kJ/K, through 1.2 kW/K: 50 s), and the contents', their heat capacity over UA_inner (often hours). After a step of the jacket's heat, the difference between wall and contents settles with the two combined, 1/(1/τ_wall + 1/τ_contents), faster than either, and then both rise together, the wall ahead by (P − loss) · C_contents / (UA_inner · (C_wall + C_contents)). A temperature controller on the contents sees this as a delay; a controller tuned without it overshoots.

For the jacket to exchange heat with the wall, not with the contents, connect the wall's **MW** to the jacket's M: MW is the contents' measuring point with the wall's temperature in it. A HeatLoss on the wall reads MW too: the heat leaves through the insulation on the wall.

## Radiators after EN 442

A **Radiator** gives the heat output its data sheet states, **Qn** at 75/65/20 °C (supply, return, room). EN 442 gives a radiator's output as Q = Qn · (ΔT/ΔTn)^n, with ΔT the logarithmic mean excess temperature of supply and return over the room (ΔTn = 49.8 K at 75/65/20 °C) and **n** the radiator exponent: 1.25 to 1.35 for panel radiators (1.3 is typical), up to 1.5 for convectors.

The Radiator applies this law to its water, not to its pipes: its content (**Volume**) is **Cells** cells in a row from A to B (4 by default, 3 to 5 are enough), and each cell gives the room

    Q_cell = Qn/Cells · (ΔT_cell / ΔTr)^n,   ΔT_cell = T_cell − T_room

with ΔTr chosen so that the radiator gives exactly Qn at 75/65/20 °C at its nominal flow, Qn over 10 K of water (48.6 K for 4 cells; it tends to EN 442's 49.8 K as the cells grow in number). The cells' temperatures fall along the flow, as a radiator's do, and the return leaves at the last one's. So:

- its output follows its own water: a radiator full of hot water gives heat while cold water flows in, until the cold water is through; with the pump stopped it gives the heat it holds and cools down;
- at half the excess temperature it gives 0.5^1.3 = 41 % of Qn, the exponent's law; at half its nominal flow (Qn 2 kW, 75 °C supply) its return falls from 65 to 57.6 °C and it still gives 87 %;
- in mild weather, a few K above the room, its output and its slope go smoothly to 0 (n > 1), and a radiator colder than the room takes heat from it;
- the flow may run either way.

The room's temperature comes in at **TRoom**, from a Room's T, or from a TemperatureIndicator's PV for a measuring point.

## Rooms

A **Room** is one temperature T for a room or a whole building zone: its heat capacity **C** in kJ/K (the air's, the furniture's and the walls' inner layers, some 50 to 100 kJ/K per m² of floor), its loss **UA** in W/K to **TOutside**, its heating **Q** (a radiator's) and internal gains **QGains** (people, devices, the sun), all in kW:

    C · dT/dt = Q + QGains − UA · (T − TOutside)

At rest, UA·(T − TOutside) = Q + QGains: 3 kW in a room of 150 W/K hold it 20 K above the outside. It gets there with the time constant C/UA: 2000 kJ/K over 150 W/K is 3.7 h. T is an output in °C, and **M** a measuring point, so a TemperatureIndicator reads the room as it reads a tank.

**A heating curve.** In the example [RoomHeating](../examples/heat-losses-and-buildings.md#roomheating) a radiator heats a room from a mixing loop: a pump circulates the loop, a mixing valve lets boiler water in, the rest of the return goes round through a bypass. The flow temperature's set point comes from a LookupTable1D over the outside temperature (67 °C at −15 °C, 50.4 °C at 0 °C, 30.3 °C at 15 °C, 20 °C at 20 °C), and a PIDController holds it on the valve. The curve was laid out for this room and radiator, so the room settles within 0.1 K of 20 °C whatever the outside temperature, from −10 °C to the mild 19 °C; a room whose curve is too steep gets too warm in the cold, one too flat too cool. A room thermostat instead is a PIDController on the room's T, its output on the valve.

## Combustion chambers

A **CombustionChamber** sits in a gas line (A to B): the net's medium (air, `Modelica.Media.Air.DryAirNasa`, or a flue gas of the Standard Library) takes the heat **Q** of a Burner, whose Q is its fuel flow times its HeatingValue. It is a small mixed volume (**Volume**), starting at **TemperatureStart** and **PressureStart**: give it the line's pressure (GasTurbine: 4 bar), or it starts at 1 bar and the line fills it with a surge. Its outlet leaves at its temperature T, which rises by Q/(ṁ·cp): 10 kW in 1 kg/s of air are 10 K. Its pressure loss is a flow coefficient **Kvs**: from a known pressure loss Δp (Pa) at a mass flow ṁ (kg/s) and a density ρ (kg/m³), Kvs = 3600·ṁ / √(ρ·Δp/100). The fuel's own mass is left out: a few % of the air's. The example [GasTurbine](../examples/steam-gas-and-refrigeration.md#gasturbine), a gas turbine set, burns its fuel in one. An ElectricHeater is the same volume, heated by its Power.

## Long lines: transport time and heat loss

A Pipe holds no water: what flows in at A leaves at B the same instant. A long line holds a lot: the water that leaves it went in a while ago, and it lost heat on its way. A **LongPipe** (Fittings) is such a line, for liquids: it takes its water's mass at its start, so a gas or steam in it stops the run with a message naming it. Its pressure loss is a Pipe's, from **Length**, **Diameter** (mm) and **Roughness**; it holds the water of its length, **Volume**, starting at **TemperatureStart**; it loses heat to the surroundings at **TAmbient**, an input (the ground, the air: a signal, or, open, its value in the properties, 20 °C unless you set it). It gives the temperature of the water leaving it (**T**), the **TransportTime** in s and the heat it loses (**Loss**, kW); **TP** is the temperature along it, from A to B, at its inlet what flows in (without flow, the water in its first cell). The flow may run either way.

**Transport time.** The water's mass over the mass flow, V·ρ/ṁ: 300 m of DN 50 hold 0.589 m³, 586 kg, and at 0.483 kg/s the water takes 1214 s through them, 20 minutes. A change of the temperature at the inlet arrives at the outlet that much later, if the flow stays as it is: TransportTime is reckoned from the present flow, and the water already in the line arrives on its own schedule. Without flow it would be endless; TransportTime then stops at **TransportTimeMax**, a day unless you set it. For a controller that measures behind the line, the transport time is a dead time in its loop, and it grows as the flow falls.

**The cells.** The water is held in **Cells** ideally mixed cells in a row (50 by default), each passing its water on to the next. A sharp step at the inlet therefore arrives as an S-curve, its middle on time (at 0.993 of the transport time for 50 cells), from 10 to 90 % over about 2.6/√Cells of the transport time: 0.80 of it for 10 cells, 0.36 for 50, 0.26 for 100. A real line keeps a front sharper than that; what a loop sees first, the transport time, is right with any number of cells. More cells cost run time: 100 take about half as long again as 50, 200 some ten times as long, and a line of 300 cells does not compile. Give each cell a kilogram or so of water: 50 cells in a short line of 5 l stopped a run where its flow passed the laminar region's edge.

**Heat loss.** **UAPerMetre** is the heat that goes through the insulation per metre and kelvin, in W/(m·K): for an insulation of conductivity λ from the pipe's diameter D to its own outer diameter Do, 2π·λ/ln(Do/D). 50 mm of mineral wool (0.04 W/(m·K)) on a pipe of 50 mm is 2π·0.04/ln(150/50) = 0.23 W/(m·K), on one of 100 mm 0.36. Along a line at rest the excess over the surroundings falls exponentially,

    T(x) = TAmbient + (T_in − TAmbient) · e^(−UAPerMetre · x / (ṁ · cp))

so the drop is small while UAPerMetre·Length is small beside ṁ·cp: 300 m at 0.23 W/(m·K) are 69 W/K, 0.483 kg/s of water 2021 W/K, and 70 °C water arrives with 3.4 % of its 60 K over the ground (10 °C) lost, at 68 °C. Without flow, the line's water cools towards TAmbient with the time constant m·cp/(UAPerMetre·Length): 586 kg through 69 W/K, almost 10 h.

**A loop through a line.** In the example [DistrictHeatingLine](../examples/heat-losses-and-buildings.md#districtheatingline) a plant heats water in a boiler and sends it through 300 m of DN 50 to a consumer. Two PI controllers can set the boiler's power, and **TIC770_FAR** chooses which: a Switch passes the chosen one's output on, and the other runs in manual with that output as its YManual, so it follows it and takes over without a jump.

- **TIC772** measures at the consumer (TT772). It holds 70 °C there exactly, whatever the line loses, but it sees what it does only a transport time later, and that grows as the consumer throttles: 20 min at the design flow (0.48 kg/s, its valve at 50 %), 40 min at half of it (25 %). The process gain grows likewise, about 1/(ṁ·cp): 0.48 K per kW at the design flow, 0.92 at half of it. A loop tuned for the design flow (Kp 0.3 %/K, Tn 300 s: a phase margin of 64° there) has none left at half of it and swings ever wider. So TIC772 is tuned for the least flow the example allows, the valve's 25 % (V772_Y's minimum): Kp 0.22 %/K, Tn 600 s, a phase margin of 53° and a gain margin of 2.3 there, 83° at the design flow. It is slow: started with the line cold at the design flow, it winds up while nothing arrives, the consumer's supply overshoots to 75.7 °C after 40 min, and the deviation then halves every hour or so, within 0.1 K of 70 °C after about 6 h. Started cold at the least flow, the overshoot is far larger (to 117 °C: 40 min in which the integral part grows), and it settles all the same.
- **TIC771** measures at the plant (TT771), behind the boiler's 20 l: Kp 1.4 %/K, Tn 40 s, the boiler's own time at the design flow. It holds 70 °C there within a few minutes (0.05 K five minutes after taking over at 72.7 °C), and the consumer gets 68 °C: what the line loses, which changes with the flow and the ground's temperature (TG770).

TD770 gives the transport time as it changes with the consumer's valve. Switching from TIC772 to TIC771 and back changes nothing at the boiler in that instant; what follows is the new controller's work.

Where only the delay matters and the flow does not change, a **DeadTime** block (Automation.Control) on the measured value does the same more cheaply (the example [TwoPointTemperature](../examples/heat-and-temperature.md#twopointtemperature)); a LongPipe follows the flow, and loses heat.
