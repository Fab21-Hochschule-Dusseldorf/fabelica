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
