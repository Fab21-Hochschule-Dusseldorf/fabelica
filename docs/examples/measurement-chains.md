# Measurement chains

What lies between a measured value and its controller: a thermowell's lag, a 4–20 mA transmitter and its faults, an analog input's bits, noise and a filter. See [Build a measurement chain](../how-to/measurement-chains.md).

## Thermowell and 4-20 mA loop {#temperaturetransmitter}

![The TemperatureTransmitter diagram: the feed into tank T730 with its electric heater and outlet; the temperature through the thermowell's lag, the transmitter with its fault inputs, the analog input to the controller, its output as the heater's power; the fault holding the controller through an off delay](../img/examples/TemperatureTransmitter.png)

**The plant.** Tank T730 is flowed through by 0.1 kg/s of water at 20 °C and heated by an electric heater of 30 kW, 0.3 kW for each % of the controller's output. Its temperature reaches the controller through a thermowell (a SensorLag of the second order: the well's 30 s and the sensor's 5 s), the transmitter TT730 (0 to 150 °C on 4–20 mA) and the PLC's analog input (12 bits, read every second). TT730_BREAK and TT730_SHORT break its wire or short it. On a fault the transmitter's Fault holds the PI controller TIC730's output, until 2 s past the fault.

**What it shows.** A [measurement chain](../how-to/measurement-chains.md) with NAMUR NE 43's fault signals, and a controller that holds its output on a faulty signal instead of acting on it; and what a slow sensor does to a loop tuned as if it were fast.

**Try it.** Set TT730_BREAK in Real time: TT730_MA drops to 0, TT730_FAULT comes on, TIC730_Y stays where it was, and the tank stays at 50 °C. Clear it: the controller goes on from there. Raise TIC730_SP to 52 °C: the tank overshoots by almost a kelvin.

**What you should see.** At 50 °C the transmitter sends 4 + 16 × 50/150 = 9.333 mA, and the controller holds the heater at 41.82 % (12.55 kW). Through a wire break of a minute the heater keeps 12.55 kW and the tank 50 °C. Were the fault's value the range's low end (the transmitter's FaultValue) and nothing held, the controller would read 0 °C, heat with all 30 kW, and the tank would rise 1.8 K in that minute and then swing below its set point. A step of the set point to 52 °C overshoots by 0.86 K through the thermowell, by 0.32 K through a sensor of 1 s.

[Download TemperatureTransmitter.mo](TemperatureTransmitter.mo){ download="TemperatureTransmitter.mo" }

## Noisy level, filtered {#levelcontrolnoisy}

![The LevelControlNoisy diagram: the feed valve into tank T735, its outlet valve; the level with noise added, the transmitter, the PLC's filter, the controller on the outlet valve](../img/examples/LevelControlNoisy.png)

**The plant.** Tank T735 (2 m, 1 m²) is fed through V735 (V735_Y, the disturbance) and drained through the control valve V736. The level carries the waves of its surface, a Noise of 10 mm with a correlation time of 1 s, and reaches the PLC through the transmitter LT735 (0 to 2 m on 4–20 mA). The PLC filters it, a lag of 10 s, before the PI controller LIC735, which opens the outlet valve as the level rises.

**What it shows.** Noise on a measured value, what it does to a valve, and a filter against it that leaves the loop's own speed alone.

**Try it.** Plot LT735_PV, what the transmitter reads, beside LIC735_PV, what the controller gets, and LIC735_Y, the valve. Set the filter's T1 (f735) to 1 s: the valve gets restless again.

**What you should see.** The noise on the reading is 10 mm (a standard deviation), and the level stays at 1 m. Without the filter the controller (200 % per m) moves the valve by 2 % (200 × 0.010); through the filter by less than 0.4 of that, but not below 0.6 %.

[Download LevelControlNoisy.mo](LevelControlNoisy.mo){ download="LevelControlNoisy.mo" }

## Noisy level, filtered by a circuit {#levelcontrolanalogfilter}

![The LevelControlAnalogFilter diagram: the feed valve into tank T740, its outlet valve; the level with noise added, the transmitter, its 0-10 V line through the SPICE block ft740, the PLC's analog input, the controller on the outlet valve](../img/examples/LevelControlAnalogFilter.png)

**The plant.** [LevelControlNoisy](#levelcontrolnoisy)'s tank and loop, as tank T740, with the filter in the hardware instead of the PLC. The transmitter LT740 puts the level on a 0–10 V line (5 V a m, lt740_v); the line passes ft740, an active low-pass of the second order drawn as a circuit, and the PLC's analog input (ai740) reads it back in m for the PI controller LIC740. ft740 is a [SPICE block](../how-to/spice-in-modelica.md): its class is the schematic LevelFilter.asc beside the diagram, a Sallen-Key low-pass of unity gain (an op-amp, R1 = R2 = 100 kΩ, C1 = 100 µF, C2 = 47 µF), which ngspice runs with the model, step by step. Opened from the start page, the example opens in a folder of the app's own (its data folder's `examples`) with LevelFilter.asc written there; saved elsewhere, it needs LevelFilter.asc beside it ([download it](LevelFilter.asc){ download="LevelFilter.asc" }).

**What it shows.** A circuit as a part of a plant: the signal conditioning between a transmitter and a PLC, simulated as the electronics it is, with ngspice, while rumoca runs the tank and the controller.

**Try it.** Plot LT740_PV, what the transmitter reads, beside LIC740_PV, what the controller gets, and LIC740_Y, the valve. Open the circuit (ft740's context menu: Open class), make C1 1000 µF and C2 470 µF, save it, and run the diagram again: a tenth of the corner frequency.

**What you should see.** The filter's corner is f₀ = 1/(2π R √(C1 C2)) = 0.023 Hz, its Q = √(C1 C2)/(2 C2) = 0.73; at rest it passes the level as it is (1 m on the line is 5 V, read as 1 m). From 300 s on, the reading scatters by 11.1 mm (a standard deviation) and what the controller gets by 4.2 mm; the valve moves by 0.86 %, where the PLC's lag of 10 s of LevelControlNoisy leaves it 0.75 %. With ten times the capacitors the valve moves by 0.49 %, but the level itself by 2.2 mm instead of 1.2 mm: the controller sees it later.

[Download LevelControlAnalogFilter.mo](LevelControlAnalogFilter.mo){ download="LevelControlAnalogFilter.mo" }

## A tank's sensor and valve as IO-Link devices {#iolinktank}

![The IOLinkTank diagram: the warm feed, valve v1 with its positioner, the tank with its level and temperature indicators, the open outlet; at the edges the signals Setpoint and Enable in, Distance, Temperature, Full and Position out](../img/examples/IOLinkTank.png)

**The plant.** A tank of 2 m³ and 2 m high (1 m² across), half full of water at 15 °C, is fed with water at 35 °C from 3 bar through valve v1 (Kvs 10) and its positioner, and drains through an open outlet (Kvs 5) to the ambient 1 bar.

**What it shows.** A plant whose sensor and actuator are IO-Link devices on a PLC's IO-Link master, simulated by pn-device-sim: its signals are named after their channels. The sensor, mounted 2.1 m above the tank's bottom, gives its **Distance** to the water in mm, the **Temperature** in °C and a switching output **Full**, on above 1.6 m; the valve takes its **Setpoint** in % and **Enable** from the PLC and gives its **Position** back. [Tutorial: IO-Link devices on a simulated master](../tutorial/io-link.md) couples them.

**Try it.** In Real time, set Setpoint to 80 and Enable on in the **Signals** tab, as the PLC would: the tank fills.

**What you should see.** Left alone, the valve is closed and the tank drains: the distance grows from 1100 mm to 1344 mm in 600 s, the temperature stays at 15 °C. With the valve at 80 %, the distance falls, Full is on from 231 s (499 mm), and the level settles where the outlet takes what the valve gives, 192 mm below the sensor; the warm feed brings the temperature to 28.9 °C at 600 s.

[Download IOLinkTank.mo](IOLinkTank.mo){ download="IOLinkTank.mo" }

## Level control through a 4-20 mA loop {#levelcontrolloop}

![The LevelControlLoop diagram: LevelControl's tank, its feed and outlet valves and its PI controller LIC101, the controller's output to the feed valve's positioner through the analog output link fv101](../img/examples/LevelControlLoop.png)

**The plant.** [LevelControl](tanks-and-levels.md#levelcontrol)'s tank T101 and its PI controller LIC101, the controller's output now reaching the feed valve's positioner through an analog output link, fv101 (an OutputLoop, [Plan a 4–20 mA loop](../how-to/design-levels.md)): 4–20 mA from the PLC's output card over 2000 m of cable with 0.5 mm² cores to a positioner of 1000 Ω, simulated as a current loop (its Level Loop).

**What it shows.** One connection simulated down to its wiring while the rest of the plant stays as it was. The card drives at most 21 V; through the loop's 1140 Ω that is 18.42 mA, so the valve opens to 90.13 % at most. The **Loop plan** tab plans the loop after the default standard: card AO1, channel 1, terminals X1:1 and X1:2, and the longest cable of the standard, 2 × 1.5 mm², as 2000 m is longer than any of its cables reaches. On those cores the card's 21 V carry 20.06 mA, short of the 20.5 mA of NE 43's headroom but enough for the valve to open fully; the tab says so, and says as a finding that the link simulates 0.5 mm² cores, with which the loop carries 18.42 mA, 90.13 % at most. The **Problems** tab lists both findings as warnings at fv101.

**Try it.** In Real time set LIC101_SP to 1.8: the controller asks for 100 %, fv101's lamp lights (Limited), the valve stays at 90.13 %. Set fv101's CrossSection to 1.5, the cable planned: the valve opens fully. In the Loop plan tab, *Simulate the links as Function*: the link passes the controller's value as it is. Open fv101's row and set its first terminal to 5 by hand, then change the standard's first terminal in **Settings › Loop plan standard** (save the example in a folder of your own first): the row shows a conflict, to keep the hand value or take the rule's.

**What you should see.** As given, the level holds 1 m with the feed valve at 11 %: the loop carries 5.76 mA, far from its limit. With LIC101_SP at 1.8 from 600 s, the controller goes to 100 % and the valve to 90.13 % (18.42 mA, Limited) until about 690 s; the level reaches 1.8 m at about 750 s, overshoots to 1.90 m at about 830 s and settles at 1.8 m.

![LevelControlLoop's Loop plan tab: fv101, simulated as a loop, from lic101.y to v101.Position, its designation, card 1 channel 1, terminals X1:1 and X1:2, the 2 × 1.5 mm² cable of 2000 m, and the card capping the current at 20.06 mA, two findings](../img/examples/LevelControlLoop-plan.png)

[Download LevelControlLoop.mo](LevelControlLoop.mo){ download="LevelControlLoop.mo" }

