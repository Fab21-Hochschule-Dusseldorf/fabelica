# Microcontrollers

A Raspberry Pi Pico 2 in the diagram, running MicroPython: each example's Pico is an [MCU block](../how-to/microcontroller.md), its program a `main.py` in a folder of its own beside the diagram, and its circuit parts of the Fabelica library's [Electronics](../reference/library.md#electronics): sensors in their circuits into the Pico's input pins, what its output pins drive. The first run downloads MicroPython (and Node.js, where the computer has none), once.

Open one, and its program comes with it into fabelica's own examples folder (on a Mac `~/Library/Application Support/de.fabelica.app/examples`, on Windows `%APPDATA%\de.fabelica.app\examples`): edit it there in VS Code while the run goes on in **Real time**, save, and the Pico restarts with it (see [Develop in VS Code](../how-to/microcontroller.md#develop-in-vs-code)). It is written there once: opened again, the example keeps your edits (delete the program's folder for the example's own). Saving the diagram elsewhere (**Save As**) takes neither the `.mcu.json` nor the program along: copy them beside it. What the program prints is in the **Log**.

## Hello Pico: a LED, a knob, a button {#picoleddimmer}

![The PicoLedDimmer diagram: the potentiometer and the push button into the Pico's GP26 and GP14, the LED at its GP15](../img/examples/PicoLedDimmer.png)

**The plant.** A potentiometer between 3V3 and GND, its wiper at GP26 (ADC0); a push button from GP14 to GND, the pin pulled up; a red LED with 220 Ω at GP15. The program reads the knob every 20 ms and sets the LED's PWM (1 kHz) to it; a press of the button switches the LED off and on.

**What it shows.** The Pico's pins as the circuit sees them: an ADC's reading, a digital input with its pull-up (pressed reads 0), a PWM output dimming a LED. The LED's mean current is the duty times what flows while the pin is high: 3.3 V less its forward voltage over 220 Ω and the pin's own 50 Ω.

**Try it.** In **Real time** move the slider of `Knob` and click `Button`: the LED follows, and the Log says *LED off*, *LED on*. Change `freq=1000` in `dimmer/main.py` to `freq=100` and save: a step of the model (1 ms) is now shorter than the PWM's period (10 ms), each step's mean 0 or 3.3 V, and `Brightness` blinks between 0 and 96 % at 100 Hz, its mean still 48 %. The model's Interval decides what a PWM looks like.

**What you should see.** The knob at 50 %: 1.65 V at GP15 (its mean over a step), 2.41 mA, a brightness of 48 %.

[Download PicoLedDimmer.mo](PicoLedDimmer.mo){ download="PicoLedDimmer.mo" }, its [DimmerPico.mcu.json](DimmerPico.mcu.json){ download="DimmerPico.mcu.json" } and its program [dimmer/main.py](dimmer/main.py){ download="main.py" }: the program in a folder `dimmer` beside the other two.

## Hot water: two-point control by relay and PT1000 {#picohotwater}

![The PicoHotWater diagram: the tank with its heater and its heat loss, the PT1000 at the tank into GP26, the relay and the LED at GP16 and GP15](../img/examples/PicoHotWater.png)

**The plant.** A tank of 10 l, 9 l of water at 20 °C in it, its heater of 2 kW switched by a relay module at GP16, its loss 5 W/K to its surroundings at 20 °C. A PT1000 in the tank, in a voltage divider (1 kΩ from 3V3 to GP26, the PT1000 from GP26 to GND), measures it; a LED at GP15 is lit while it heats. The program works the temperature out of the divider's voltage by IEC 60751 and switches the heater on below 59 °C and off above 61 °C, every 100 ms; a voltage no PT1000 gives (shorted, open) switches the heater off.

**What it shows.** A sensor's circuit and its resolution: the PT1000's 2.6 mV/K are 0.3 K a step of the Pico's 12-bit ADC, as the temperatures in the Log step. A two-point control through a relay, and the program's part in it: the conversion and the switching are a few lines of MicroPython.

**Try it.** Change `SETPOINT` in `hotwater/main.py` to 50 and save while it runs: the Pico restarts and the tank cools to its new band. Set the PT1000's `RRef` to 10 kΩ, and `R_REF` in the program to 10000 too: the voltage per kelvin falls to about 2/5, the resolution 2.5 times coarser. Set only one of them, and the program works out a wrong temperature: with only `RRef` changed it reads far below 0 °C and heats on.

**What you should see.** The tank reaches 59 °C after 770 s; from then on it swings between 59.0 and 61.1 °C, the heater switched 6 times in the half hour.

[Download PicoHotWater.mo](PicoHotWater.mo){ download="PicoHotWater.mo" }, its [HotWaterPico.mcu.json](HotWaterPico.mcu.json){ download="HotWaterPico.mcu.json" } and its program [hotwater/main.py](hotwater/main.py){ download="main.py" }: the program in a folder `hotwater` beside the other two.

## Level control: PWM pump and pressure sensor {#picolevelcontrol}

![The PicoLevelControl diagram: the pump from the feed into the tank, the outlet valve to the sink; the pressure sensor at the tank's bottom and the knob into GP26 and GP27, the MOSFET stage at GP16 driving the pump](../img/examples/PicoLevelControl.png)

**The plant.** A tank of 50 l, 1 m high, fed at its top by a pump, drained at its bottom through an outlet valve (Kvs 2, half open: the disturbance). A pressure sensor at its bottom, ratiometric over 0 to 0.1 bar, measures the level at GP26; a potentiometer at GP27 sets the set point, 0 to 1 m; the pump runs on a MOSFET stage driven by PWM at GP16. The program is a PI controller (300 % a metre, 60 s), every 50 ms, without wind-up at its limits.

**What it shows.** A process control loop on a microcontroller: the level from a pressure (0.098 bar a metre of water), the pump's speed from a PWM's duty, a PI controller in a dozen lines.

**Try it.** In **Real time** move `V_Y`, the outlet's position, and `SP`, the set point; watch `Level`. Tune `KP` and `TI` in `level/main.py`: the controller here overshoots by about 10 %.

**What you should see.** From 0.2 m the level reaches its set point of 0.5 m after 60 s, overshoots to 0.553 m at 110 s and is back at 0.50 m by 300 s; the pump then runs at some 12 %, as much as the outlet takes.

[Download PicoLevelControl.mo](PicoLevelControl.mo){ download="PicoLevelControl.mo" }, its [LevelPico.mcu.json](LevelPico.mcu.json){ download="LevelPico.mcu.json" } and its program [level/main.py](level/main.py){ download="main.py" }: the program in a folder `level` beside the other two.

## Room temperature: a servo on the radiator's valve {#picoroomtemperature}

![The PicoRoomTemperature diagram: the hot water through the radiator's valve and the radiator, the room; the NTC, the knob and the outside temperature's 4-20 mA loop into GP26, GP27 and GP28, the servo at GP16 turning the valve](../img/examples/PicoRoomTemperature.png)

**The plant.** A room of 200 kJ/K, 50 W/K to the outside at 5 °C, heated by a radiator (2 kW at 75/65/20 °C) on hot water of 60 °C. A hobby servo at GP16 turns the radiator's valve; a 10 kΩ NTC in a divider at GP26 measures the room (in air: a minute's lag); a potentiometer at GP27 sets the set point, 15 to 25 °C. The outside temperature comes from a 4-20 mA transmitter (−20 to 40 °C) across a 150 Ω shunt at GP28. The program is a PI controller (25 % a kelvin, 600 s) with the outside temperature fed forward, every second.

**What it shows.** A servo's PWM (1 to 2 ms in 20 ms) as a drive, an NTC's steep curve worked out by the Beta formula, an industrial 4-20 mA signal read by a microcontroller, and a feedforward of a disturbance.

**Try it.** In **Real time** at a pace of 50 or so, step `TOutside` to −10 °C: the feedforward opens the valve before the room has cooled. Set `KFF` to 0 in `room/main.py` and save: the room now sags first.

**What you should see.** From 15 °C the room reaches 20 °C after 41 minutes, overshoots to 21.0 °C at one hour, swings back to 19.4 °C and is at 20.2 °C after two hours, still settling, the valve half open.

[Download PicoRoomTemperature.mo](PicoRoomTemperature.mo){ download="PicoRoomTemperature.mo" }, its [RoomPico.mcu.json](RoomPico.mcu.json){ download="RoomPico.mcu.json" } and its program [room/main.py](room/main.py){ download="main.py" }: the program in a folder `room` beside the other two.
