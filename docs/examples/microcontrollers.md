# Microcontrollers

A Raspberry Pi Pico 2 in the diagram, running MicroPython: each example's Pico is an [MCU block](../how-to/microcontroller.md), its program a `main.py` in a folder of its own beside the diagram, and its circuit parts of the Fabelica library's [Electronics](../reference/library.md#electronics): sensors in their circuits into the Pico's input pins, what its output pins drive. The first run downloads MicroPython (and Node.js, where the computer has none), once.

Open one, and its program comes with it into fabelica's own examples folder (on a Mac `~/Library/Application Support/de.fabelica.app/examples`, on Windows `%APPDATA%\de.fabelica.app\examples`): edit it there in VS Code while the run goes on in **Real time**, save, and the Pico restarts with it (see [Develop in VS Code](../how-to/microcontroller.md#develop-in-vs-code)). It is written there once: opened again, the example keeps your edits (delete the program's folder for the example's own). Saving the diagram elsewhere (**Save As**) takes neither the `.mcu.json` nor the program along: copy them beside it. What the program prints is in the **Log**.

## A LED dimmed by a knob, switched by a button {#picoleddimmer}

![The PicoLedDimmer diagram: the potentiometer and the push button into the Pico's GP26 and GP14, the LED at its GP15](../img/examples/PicoLedDimmer.png)

**The plant.** A potentiometer between 3V3 and GND, its wiper at GP26 (ADC0); a push button from GP14 to GND, the pin pulled up; a red LED with 220 Ω at GP15. The program reads the knob every 20 ms and sets the LED's PWM (1 kHz) to it; a press of the button switches the LED off and on.

**What it shows.** The Pico's pins as the circuit sees them: an ADC's reading, a digital input with its pull-up (pressed reads 0), a PWM output dimming a LED. The LED's mean current is the duty times what flows while the pin is high: 3.3 V less its forward voltage over 220 Ω and the pin's own 50 Ω.

**Try it.** In **Real time** move the slider of `Knob` and click `Button`: the LED follows, and the Log says *LED off*, *LED on*. Change `freq=1000` in `dimmer/main.py` to `freq=100` and save: a step of the model (1 ms) is now shorter than the PWM's period (10 ms), each step's mean 0 or 3.3 V, and `Brightness` blinks between 0 and 96 % at 100 Hz, its mean still 48 %. The model's Interval decides what a PWM looks like.

**What you should see.** The knob at 50 %: 1.65 V at GP15 (its mean over a step), 2.41 mA, a brightness of 48 %.

[Download PicoLedDimmer.mo](PicoLedDimmer.mo){ download="PicoLedDimmer.mo" }, its [DimmerPico.mcu.json](DimmerPico.mcu.json){ download="DimmerPico.mcu.json" } and its program [dimmer/main.py](dimmer/main.py){ download="main.py" }: the program in a folder `dimmer` beside the other two.

## The LED dimmer in C: a pico-sdk firmware, printf over USB, a debugger {#picoleddimmerc}

![The PicoLedDimmerC diagram: the circuit of PicoLedDimmer, its Pico running a C firmware](../img/examples/PicoLedDimmerC.png)

**The plant.** The circuit of [PicoLedDimmer](#picoleddimmer). The Pico runs a C firmware of the pico-sdk in place of MicroPython: `dimmer_c/main.c`, built into `dimmer_c/dimmer_c.uf2`, which comes built. Every 20 ms it reads the knob (ADC0, 12 bits) and sets the LED's PWM to it (1 kHz: 150 MHz / 3 / 50 000); a press of the button switches the LED off and on.

**What it shows.** A C firmware in an MCU block: the block's `"firmware"` is the `.uf2`, it has no program. What the firmware prints with `printf` goes out over USB (`pico_enable_stdio_usb`) into the Log. Its chip is debugged at its source from VS Code: a GDB server beside its USB serial, VS Code's Cortex-Debug attached to it ([Debug a C firmware](../how-to/microcontroller.md#debug-a-c-firmware-gdb-and-cortex-debug)).

**Try it.** Run it in **Real time**: the Log says *dimmer in C: the knob on GP26, …*; click `Button`: *LED off*. Build it yourself: open the folder `dimmer_c` in VS Code with the *Raspberry Pi Pico* extension (*Import Project*) and build; each build copies `dimmer_c.uf2` and `dimmer_c.elf` beside the sources, and the block restarts its chip with the new firmware. Debug it: select the block, **Set up VS Code for debugging** in its Properties, run the diagram in Real time and press F5 in VS Code. The chip stops; set a breakpoint on `on = !on;`, continue (F5) and click `Button`: it stops there. While it stands the LED keeps its level, and fabelica's time runs on.

**What you should see.** The knob at 50 %: 1.65 V at GP15 (its mean over a step), a brightness of 48 %, as with MicroPython.

[Download PicoLedDimmerC.zip](PicoLedDimmerC.zip){ download="PicoLedDimmerC.zip" }: the diagram, [PicoLedDimmerC.mo](PicoLedDimmerC.mo){ download="PicoLedDimmerC.mo" }, its [DimmerCPico.mcu.json](DimmerCPico.mcu.json){ download="DimmerCPico.mcu.json" } and the folder `dimmer_c` with the firmware, its sources and its `CMakeLists.txt`.

## A web page on a Pico 2 W: the knob's value, the LED switched from the browser {#picowebserver}

![The PicoWebServer diagram: the potentiometer into the Pico 2 W's GP26, the LED at its GP15](../img/examples/PicoWebServer.png)

**The plant.** A potentiometer between 3V3 and GND, its wiper at GP26; a red LED with 220 Ω at GP15. A Pico 2 W runs MicroPython (`web/main.py`): it dims the LED by PWM as the knob sets it, joins fabelica's network and serves a web page on its port 80, with the knob's value, the LED's state and two links, *on* and *off*.

**What it shows.** A server on the chip, reached from this computer: the block forwards this computer's port 8080 to the chip's 80 (`"forward": ["8080:80"]` in `WebPico.mcu.json`, **Ports in** in its Properties), so a browser here opens the chip's page at `http://localhost:8080`. The program waits for a request 20 ms at most (`select.poll`), so the LED follows the knob meanwhile.

**Try it.** Run it in **Real time** and open `http://localhost:8080` in a browser: *Knob: 50 %*, *LED: on*; the page reloads every 2 s. Move the slider of `Knob`, and click *off*: the LED goes dark, and the Log says *LED off from 10.0.2.2*, the address this computer has on the chip's network. [Network](../how-to/microcontroller.md#network) says how the chip reaches this computer and how this computer reaches the chip.

**What you should see.** The Log: *port 8080 on localhost forwarded to the chip's port 80*, then *on the network as 10.0.2.15*. The knob at 50 %: the page says *Knob: 50 %*, the LED's brightness 48 %.

[Download PicoWebServer.mo](PicoWebServer.mo){ download="PicoWebServer.mo" }, its [WebPico.mcu.json](WebPico.mcu.json){ download="WebPico.mcu.json" } and its program [web/main.py](web/main.py){ download="main.py" }: the program in a folder `web` beside the other two.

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

**Try it.** In **Real time** at a pace of 50 or so, step `TOutside` to −10 °C: the feedforward opens the valve before the room has cooled. Set `KFF` to 0 in `room/main.py` and save: the room now sags first. The servo takes each pulse's width, not the PWM's period: give `room/main.py` a PWM of 100 Hz with its pulse in nanoseconds (`freq=100`, `servo.duty_ns(int(pulse * 1e9))`), and the room runs as before.

**What you should see.** From 15 °C the room reaches 20 °C after 41 minutes, overshoots to 21.0 °C at one hour, swings back to 19.4 °C and is at 20.2 °C after two hours, still settling, the valve half open.

[Download PicoRoomTemperature.mo](PicoRoomTemperature.mo){ download="PicoRoomTemperature.mo" }, its [RoomPico.mcu.json](RoomPico.mcu.json){ download="RoomPico.mcu.json" } and its program [room/main.py](room/main.py){ download="main.py" }: the program in a folder `room` beside the other two.

## A bouncing push button: edges, interrupts, debouncing {#picobounce}

![The PicoBounce diagram: the bouncing push button from GP14 to ground, the pin's pull-up as an electrical part, the LED at GP15](../img/examples/PicoBounce.png)

**The plant.** A push button from GP14 to GND, its contact bouncing: after each press and each release it opens and closes again three times within 2 ms, ever faster. It is an electrical part (`Fabelica.Electronics.BouncingSwitch`), and so is the pin (`GPIOInput`) with its pull-up as the program sets it. `press` presses the button from 0.2 to 0.5 s and from 0.8 to 1.1 s. A red LED with 220 Ω at GP15.

**What it shows.** What a mechanical contact does to a digital input:
- An interrupt on the falling edge (`Pin.IRQ_FALLING`) sees each bounce. It toggles the LED at each edge, so the LED, meant to toggle once a press, ends where it was.
- A release bounces too, and its bounces are falling edges as well.
- The loop debounces: a press counts once the pin has held low for 20 ms.

The model steps every 5 µs (Simulate), short against the bounces, so the pin's voltage `GP14` in the plot shows each one ([Run a microcontroller in a diagram](../how-to/microcontroller.md#edges-in-microseconds)).

**Try it.** Run it in **Simulate**, plot `GP14` and zoom in on 0.2 s: the four falling edges of a press. Set the button's `Bounces` to 0: a clean contact, one edge a press, and the LED toggles as it was meant to: on after the first press, off after the second.

**What you should see.** The Log says *press 1 - edges the interrupt saw: 4 - LED off*, then *press 2 - edges the interrupt saw: 11 - LED on*: four edges for each press, three for the release between them, and the LED wherever the count of edges leaves it.

[Download PicoBounce.mo](PicoBounce.mo){ download="PicoBounce.mo" }, its [BouncePico.mcu.json](BouncePico.mcu.json){ download="BouncePico.mcu.json" } and its program [bounce/main.py](bounce/main.py){ download="main.py" }: the program in a folder `bounce` beside the other two.

## PWM into an RC low pass: ripple and frequency {#picopwmrc}

![The PicoPwmRc diagram: GP15 as an electrical source into 1 kOhm and 1 uF to ground, the capacitor's voltage back into GP26](../img/examples/PicoPwmRc.png)

**The plant.** GP15 as its circuit sees it (`Fabelica.Electronics.GPIOOutput`): the pin's push-pull stage behind its output resistance of 50 Ω. It drives 1 kΩ and 1 µF to ground, a time constant of 1.05 ms. The capacitor's voltage goes back to GP26 (ADC0) through `GPIOInput` without a pull resistor.

**What it shows.** What a low pass makes of a PWM:
- The capacitor's voltage `VC` has the PWM's mean, the duty times 3.3 V, and a ripple around it.
- The ripple shrinks as the frequency rises against the time constant: a tenth at ten times the frequency.
- The program measures it itself, the least and the greatest of 300 ADC readings.

The model steps every microsecond (Simulate), so `V15` in the plot is the PWM, each edge of it ([Edges in microseconds](../how-to/microcontroller.md#edges-in-microseconds)).

**Try it.** Run it in **Simulate** and plot `V15` and `VC`, zoomed in on 0.2 s and on 0.5 s. Set the capacitor's `C` to 10 µF: a tenth of the ripple again, and a slower start. Change the duty in `pwm/main.py` to 16384 (25 %): the mean falls to 0.83 V.

**What you should see.** The Log says *PWM 1000 Hz: the RC's voltage 1.27 to 2.03 V*, then *PWM 10000 Hz: the RC's voltage 1.61 to 1.69 V*. That is 0.76 V of ripple at 1 kHz and 0.08 V at 10 kHz, as 3.3 V × tanh(T/4τ) says for a 50 % PWM of period T.

[Download PicoPwmRc.mo](PicoPwmRc.mo){ download="PicoPwmRc.mo" }, its [PwmPico.mcu.json](PwmPico.mcu.json){ download="PwmPico.mcu.json" } and its program [pwm/main.py](pwm/main.py){ download="main.py" }: the program in a folder `pwm` beside the other two.

## Solenoid valves on 24 V: the freewheeling diode {#picosolenoid}

![The PicoSolenoid diagram: GP16 and GP17 through two 24-V outputs to two valves, a diode across valve 2's coil; the valves' end positions through PNP sensors and 24-V inputs back to GP2 and GP3](../img/examples/PicoSolenoid.png)

**The plant.** Two solenoid valves on 24 V, as at a PLC:
- **The outputs.** GP16 and GP17 each drive a high-side switch, a 24-V output (`Fabelica.Electronics.HighSideSwitch`). An output connects its valve's coil to L+ while its pin is high.
- **The coils.** 100 Ω and 0.2 H each (`Solenoid`): 0.24 A on, a time constant L/R of 2 ms. A valve opens from 0.15 A and closes below 0.05 A.
- **The difference.** Valve 1's coil has nothing across it. Valve 2's has a freewheeling diode.
- **The end positions.** Each valve's end position goes to a PNP sensor (`Sensor3Wire`) and through a 24-V input of type 3 (`Input24V`, on from 11 V, off at 5 V) back to GP2 and GP3.

**What it shows.** Switched off, a coil's current goes on and has to find a way:
- **Without a diode** it drives the output's voltage below 0 V until the output's clamp conducts, at L+ minus 48 V: −24 V. Against those 24 V the current dies fast.
- **With the diode** the current flows round through it, the output at −0.5 V. It dies only with the coil's own L/R.

So the diode protects the output, and the valve closes later.

**Try it.** Run it in **Simulate** and plot `out1.Out.v` and `out2.Out.v`, then `valve1.I` and `valve2.I`, zoomed in on the instant they are switched off. Set out1's `VClamp` to 30: the clamp at −6 V, and valve 1 closes after 2.0 ms. Turn the diode round: switched on, the output drives 110 A through it, and valve 2 never opens.

**What you should see.** The Log says *on: valve 1 open, valve 2 open*, then *off: valve 1 closed after 1.0 ms (the output's clamp), valve 2 closed after 3.1 ms (freewheeling diode)*. That is as the coil's current says: from 0.24 A down to 0.05 A with τ = 2 ms, driven down by 24 V or by 0.5 V.

[Download PicoSolenoid.mo](PicoSolenoid.mo){ download="PicoSolenoid.mo" }, its [ValvePico.mcu.json](ValvePico.mcu.json){ download="ValvePico.mcu.json" } and its program [valves/main.py](valves/main.py){ download="main.py" }: the program in a folder `valves` beside the other two.

## Pull resistors: internal, on the board, and missing {#picopull}

![The PicoPull diagram: four push buttons at GP10 to GP13, three of them to ground, one to 3.3 V, and a 10 kOhm resistor from GP13 to 3.3 V](../img/examples/PicoPull.png)

**The plant.** Four push buttons on a Pico 2, all pressed together from 0.4 to 0.6 s, again at 1.4 s and at 2.4 s:
- **GP10** to ground, with the pin's own pull-up (`Pin.PULL_UP`): released 1, pressed 0.
- **GP11** the same, but the program forgot `Pin.PULL_UP`. Released, the pin floats.
- **GP12** to 3.3 V, with the pin's own pull-down (`Pin.PULL_DOWN`): released 0, pressed 1.
- **GP13** to ground, with a 10 kΩ pull-up on the board and none in the program.

Each button is an electrical part (`BouncingSwitch` without bounces) in front of its pin (`GPIOPin`). An interrupt on each pin counts its presses.

**What it shows.** The parts at the pins take the pull resistor the program sets, as the chip's own resistors do. No wire is needed for it, and their `Pull` or `PullUp` does not count there.
- A floating pin picks up the mains through about 1 pF and reads it. GP11 goes up and down 50 times a second, and its interrupt counts 40 presses a second that nobody made: all of them but while the button holds the pin at 0 V.
- A pull-up on the board does what the pin's own does.
- A button to 3.3 V needs a pull-down, and reads 1 while pressed.

**Try it.** Run it in **Simulate** and plot `gp11.Pin`: between the presses the mains, clipped by the pin's clamp diodes at −0.3 V and 3.6 V. In `pull/main.py`, give GP11 its `Pin.PULL_UP`: it counts one press a second like the others. Set gp11's `CHum` to 0: the floating pin stays at 0 V, as if its button were pressed all the time.

Then select the Pico and set its **Stepping** to *A2*, the chip of the first Pico 2s, with the erratum E9 ([Pull resistors](../how-to/microcontroller.md#pull-resistors)). GP12 counts its first press and no more: released, the pin stays at 2.16 V against its pull-down (`gp12.Pin`, `gp12.Held`). GP11 stays at 2.2 V too, and counts only the presses: the leak hides the forgotten pull-up. Put 8.2 kΩ from GP12 to ground: it counts again.

**What you should see.** The Log says *GP10 1, GP11 40, GP12 1, GP13 1 presses counted*, then *GP10 2, GP11 80, GP12 2, GP13 2 presses counted*. With the stepping A2: *GP10 2, GP11 2, GP12 1, GP13 2 presses counted* at the second line.

[Download PicoPull.mo](PicoPull.mo){ download="PicoPull.mo" }, its [PullPico.mcu.json](PullPico.mcu.json){ download="PullPico.mcu.json" } and its program [pull/main.py](pull/main.py){ download="main.py" }: the program in a folder `pull` beside the other two.

## Two outputs on one line: open drain {#picoopendrain}

![The PicoOpenDrain diagram: GP14 and GP15 as electrical pins on one line, a 4.7 kOhm pull-up from the line to 3.3 V](../img/examples/PicoOpenDrain.png)

**The plant.** GP14 and GP15 of a Pico 2, each an open drain (`Pin.OPEN_DRAIN`), on one line with a 4.7 kΩ pull-up to 3.3 V. Each pin is an electrical part (`GPIOPin`) that takes its pad from the program: an open drain's 0 drives the line low behind the pin's output resistance, its 1 does not drive it at all.

**What it shows.** Either pin pulls the line to ground, neither drives it high; the pull-up does. So the line is 1 only while both let go: a wired AND. Each line of I2C works so, and so does a shared interrupt or reset line: no pin can fight another.

**Try it.** Run it in **Simulate** and plot `Line`, `gp14.I` and `gp15.I`. A pin that pulls the line low takes the pull-up's 0.7 mA; with both, each takes half. Make GP14 a push-pull output in `opendrain/main.py` (`Pin.OUT`): its 1 now drives the line high, and while GP15 pulls it low the two pins fight, 33 mA through their output resistances.

**What you should see.** The Log says *the line reads 1* while both pins are 1, and *the line reads 0* as soon as either is 0. The line is at 0.035 V with one pin low, 0.017 V with both.

[Download PicoOpenDrain.mo](PicoOpenDrain.mo){ download="PicoOpenDrain.mo" }, its [OpenDrainPico.mcu.json](OpenDrainPico.mcu.json){ download="OpenDrainPico.mcu.json" } and its program [opendrain/main.py](opendrain/main.py){ download="main.py" }: the program in a folder `opendrain` beside the other two.

## Latency and jitter of a pin interrupt: a logic analyzer {#picolatency}

![The PicoLatency diagram: a pulse generator into GP13 and GP14 of a Pico 2, GP15 and GP16 out to the diagram's boundary](../img/examples/PicoLatency.png)

**The plant.** A pulse every 2 ms, 3.3 V for 1 ms, at GP13 and GP14 of a Pico 2. A pin has one interrupt routine, so the signal comes in twice:
- A **hard** routine on GP14 makes GP15 follow it.
- A **soft** routine on GP13 makes GP16 follow it.
- Meanwhile the program's main loop makes garbage for the collector.

The model steps every microsecond, and the block records its pins as a logic analyzer does: `"vcd": true` in `LatencyPico.mcu.json`, **Logic analyzer** in its Properties.

**What it shows.** How long a program takes to answer an edge, and how much that varies:
- **The hard routine** runs at once, between two instructions: GP15 follows some 15 µs after the signal, always about the same.
- **The soft routine** waits until MicroPython is between two steps of its program, and for a collection of its garbage: GP16 follows 33 to 61 µs after the signal. That spread is the jitter.

**Try it.** Run it in **Simulate** and plot `GP14`, `Hard` and `Soft`, zoomed in on an edge at 0.05 s. Then open `pico.vcd` beside the diagram in PulseView (*File › Import Value Change Dump*) and measure with its cursors from each edge of GP14 to the edge of GP15 and of GP16. Take the garbage out of the main loop (`time.sleep_ms(1)` in its place): the soft routine's jitter shrinks.

**What you should see.** The Log says *following the signal*. In the record, GP15 follows each edge after 14.6 to 16.1 µs and GP16 after 33 to 61 µs, 40 µs in the middle. A Pico 2 is a little slower and varies more: its hard routine took 21 to 48 µs, measured on a board with the debugger's firmware (18 to 19 µs in the emulator with the same). The board's flash cache and its USB interrupts add jitter the emulator has not ([A logic analyzer](../how-to/microcontroller.md#a-logic-analyzer-latency-and-jitter)).

[Download PicoLatency.mo](PicoLatency.mo){ download="PicoLatency.mo" }, its [LatencyPico.mcu.json](LatencyPico.mcu.json){ download="LatencyPico.mcu.json" } and its program [latency/main.py](latency/main.py){ download="main.py" }: the program in a folder `latency` beside the other two.

## A stepper motor at STEP and DIR: each pulse counted, steps lost {#picostepper}

![The PicoStepper diagram: a Pico 2 whose GP2 and GP3 drive a stepper's Step and Dir, the stepper turning a pulley; on the right the outputs Commanded, Turned and StepMean](../img/examples/PicoStepper.png)

**The plant.** A stepper motor with its driver (`Fabelica.Electronics.Stepper`, a NEMA 17's values, 200 steps a turn) at GP2 (STEP) and GP3 (DIR) of a Pico 2, a pulley on its shaft of three and a half times its rotor's inertia. Each rising edge at STEP turns its field a step; its rotor follows with its inertia, pulled towards the field by its holding torque. The program (`stepper/main.py`) sends three turns: 200 steps forwards at 400 a second, 200 back at 2000 a second at once, 200 forwards with a ramp from 400 to 2000 a second. Each pulse is 5 µs long: the block counts every rising edge the chip sends, to the nanosecond, whatever the model's Interval (`ChipRises`); a model of the pins' mean voltages would see almost nothing of them (`StepMean`).

**Try it.** Run it in **Simulate** and plot `Commanded` and `Turned` together, then `StepMean`. Lengthen the ramp in the program (`min(k, 100)` and `/ 100` to 150) or shorten it, give the pulley more inertia (`J = 1e-4`) or the motor less torque (`HoldingTorque = 0.2`), and see where it loses steps.

**What you should see.** The first turn: `Turned` follows `Commanded` to 200. The second: `Commanded` falls to 0, `Turned` stays at about 196: started at 2000 steps a second, the rotor cannot catch up with its field and loses nearly every step. The third, with its ramp: `Commanded` rises to 200 again and `Turned` with it, by all its 200 steps, to 408: it follows, 208 steps off what was commanded, a whole number of four steps (a stepper's rotor stands only where its field is, or four steps from there). `StepMean` stays near 0 V.

[Download PicoStepper.mo](PicoStepper.mo){ download="PicoStepper.mo" }, its [StepperPico.mcu.json](StepperPico.mcu.json){ download="StepperPico.mcu.json" } and its program [stepper/main.py](stepper/main.py){ download="main.py" }: the program in a folder `stepper` beside the other two.

## An ultrasonic distance sensor: trigger, echo, a gauge {#picoultrasonic}

![The PicoUltrasonic diagram: a Pico 2 whose GP16 triggers the ultrasonic sensor, its echo back at GP17, the object's distance a sine into the sensor, a servo at GP18 as the gauge; on the right the outputs Actual and Shown](../img/examples/PicoUltrasonic.png)

**The plant.** An ultrasonic distance sensor (`Fabelica.Electronics.UltrasonicSensor`, an HC-SR04's timing) at a Pico 2: its Trig at GP16, its Echo at GP17. The object's distance is the model's, a sine from 10 to 60 cm and back in 2 s. Every 50 ms the program (`ultrasonic/main.py`) sends a pulse of 10 µs, measures the echo's length with `time_pulse_us`, 58 µs a cm, and shows the distance on a servo at GP18 as a gauge, 0 to 100 cm over 0 to 180°. The sensor takes every pulse the chip sends at Trig; its echo rises 0.45 ms after it and is high for the sound's way there and back. The chip sees its input pin as the model has it at each step: the model steps every 10 µs, so the echo's length is right to 10 µs, 1.7 mm.

**Try it.** Run it in **Simulate** and plot `Actual` and `Shown` together; the log has each measurement. Set the Interval to 1e-4: the run is faster and each measurement up to 1.7 cm off. Move the object beyond 4 m (`object.offset = 5`): no echo within the program's 30 ms, it reads 0. Set `sensor.SoundSpeed` to 331, air at 0 °C: everything reads 3.6 % farther.

**What you should see.** The log's measurements follow the object, 10.3 cm at the nearest and 60.3 cm at the farthest (the object 10.0 and 60.0 cm); `Shown` lags `Actual` by the 50 ms between measurements and the servo's way.

[Download PicoUltrasonic.mo](PicoUltrasonic.mo){ download="PicoUltrasonic.mo" }, its [UltrasonicPico.mcu.json](UltrasonicPico.mcu.json){ download="UltrasonicPico.mcu.json" } and its program [ultrasonic/main.py](ultrasonic/main.py){ download="main.py" }: the program in a folder `ultrasonic` beside the other two.

## Sensors on I2C and SPI: two buses, two drivers, a plausibility check {#picobussensors}

![The PicoBusSensors diagram: a Pico 2 whose GP4 and GP5 go to a BMP280's SDA and SCL, GP10, GP11 and GP13 to a MAX31865's SCK, SDI and CS, GP16 to a heater's MOSFET stage; the heater warms a room whose measuring point both sensors take](../img/examples/PicoBusSensors.png)

**The plant.** A room of 200 kJ/K, losing 50 W/K to the outside at 5 °C, heated by an electric heater of 1.5 kW behind a MOSFET stage at GP16 of a Pico 2. Two sensors measure it, both read over a bus:
- a BMP280 on I2C0 (`Fabelica.Electronics.BMP280`, SDA at GP4, SCL at GP5, its address 0x76), its temperature with a lag of 60 s;
- a PT1000 through a MAX31865 on SPI1 (`Fabelica.Electronics.MAX31865`, SCK at GP10, its SDI at the SPI's TX, GP11, CS at GP13, a 4300 Ω reference), with a lag of 30 s.

The program (`bus/main.py`) reads them with two small drivers beside it: `bus/bmp280.py` (the chip's id, its calibration words, the datasheet's integer formulas) and `bus/max31865.py` (a 1-shot conversion, 15 bits of the resistance, Callendar–Van Dusen solved for the temperature). Every second a PI controller sets the heater's PWM on the BMP280's temperature, its set point 21 °C. Where the two sensors differ by more than 1 K, it switches the heater off: a plausibility check.

**Try it.** Run it in **Simulate**; the log has `I2C devices: ['0x76']` from `i2c.scan()`, then both temperatures every two minutes. Plot `TRoom`, `air.T` and `rtd.T`. Then:
- Put a PT100 on the board (`rtd.R0 = 100`): the driver, made for a PT1000, reads −221.5 °C; the check switches the heater off and says why.
- Set the BMP280's address to 0x77 (`air.Address = 119`): the scan finds `0x77`, the driver nothing at 0x76, and the program stops with `OSError: [Errno 5] EIO`.
- Raise `QGains` in **Real time** and watch the controller back off.

**What you should see.** The room warms from 15 °C to 21 °C in about 40 minutes and stays there, the heater at about 53 %: the loss of 16 K × 50 W/K, 0.8 kW. The two sensors agree to some hundredths of a kelvin, the PT1000's in steps of about 0.034 K, a step of the MAX31865's 15 bits (0.13 Ω). The pressure reads 1013.2 hPa, the room's.

[Download PicoBusSensors.zip](PicoBusSensors.zip){ download="PicoBusSensors.zip" }: the diagram, [PicoBusSensors.mo](PicoBusSensors.mo){ download="PicoBusSensors.mo" }, its [BusPico.mcu.json](BusPico.mcu.json){ download="BusPico.mcu.json" } and the folder `bus` with the program and its two drivers.

## A pendulum's angle on an OLED: accelerometer, gyroscope, a complementary filter {#picopendulumdisplay}

![The PicoPendulumDisplay diagram: a Pico 2 whose GP4 and GP5 go to an SSD1306's SDA and SCL, GP6 and GP7 to an MPU6050's; the MPU6050 at the tip of a pendulum, a bar on a revolute joint with a damper](../img/examples/PicoPendulumDisplay.png)

**The plant.** A pendulum, a steel bar of 30 cm on a revolute joint with a little friction, hanging and given 4 rad/s at the start. At its tip an MPU6050 (`Fabelica.Electronics.MPU6050`, on I2C1: SDA at GP6, SCL at GP7) measures what the tip feels: its acceleration less gravity, and its angular velocity. An SSD1306 OLED (`Fabelica.Electronics.SSD1306`, on I2C0: SDA at GP4, SCL at GP5) shows what the program draws. The program (`pendulum/main.py`, its drivers `mpu6050.py` and `ssd1306.py` beside it) works out the angle from the vertical two ways:
- from the accelerometer alone, the direction of gravity: right at rest;
- with a complementary filter: the gyroscope's rate integrated over each cycle as it was, blended with 1 % of the accelerometer's angle so that it does not drift.

Twenty times a second it draws both and the pendulum at the filter's angle.

**Try it.** Run it in **Real time** and watch the OLED on its symbol; plot `Angle`, the angle as it is. The log has both angles every half second, with the time. Change the filter's share `K` in the program to 0.9 and to 1.0. Take the gyroscope's time step as fixed, `dt = 0.01`, though the cycle with a picture takes longer.

**What you should see.** The accelerometer's angle is about half the true one, of the other sign, as long as the pendulum swings: the tip's own acceleration is in what it measures. The filter starts off (its first angle the accelerometer's, taken while it swings) and after some 5 s follows `Angle` within 1 to 2 degrees, the swing dying away. With `K = 1` it keeps its first error; with 0.9 it is pulled towards the accelerometer's wrong angle.

[Download PicoPendulumDisplay.zip](PicoPendulumDisplay.zip){ download="PicoPendulumDisplay.zip" }: the diagram, [PicoPendulumDisplay.mo](PicoPendulumDisplay.mo){ download="PicoPendulumDisplay.mo" }, its [PendulumPico.mcu.json](PendulumPico.mcu.json){ download="PendulumPico.mcu.json" } and the folder `pendulum` with the program and its two drivers.

## A greenhouse monitor: 1-Wire, a DHT22, a character LCD and a LED bar {#picogreenhouse}

![The PicoGreenhouse diagram: a Pico 2 whose GP16 goes to a DS18B20, GP17 to a DHT22, GP18 to a WS2812 strip, GP26 and GP27 to an LCD1602; the sensors' measuring points a greenhouse's, its outside and sun two sines](../img/examples/PicoGreenhouse.png)

**The plant.** A greenhouse of 300 kJ/K, losing 150 W/K to the outside, in a day of an hour: the outside from 5 to 15 °C, the sun through the glass up to 1.5 kW. A DHT22 (`Fabelica.Electronics.DHT22`, at GP17) measures the air, its humidity from `RH`; a DS18B20 probe (`Fabelica.Electronics.DS18B20`, 1-Wire at GP16) the soil, which follows the air in some ten minutes. Every 10 s the program (`greenhouse/main.py`, its LCD driver `lcd1602.py` beside it) reads them with MicroPython's own `dht`, `onewire` and `ds18x20`, writes both on an LCD1602 (`Fabelica.Electronics.LCD1602`, on I2C1: SDA at GP26, SCL at GP27), and lights a LED of eight WS2812s (`Fabelica.Electronics.WS2812`, at GP18, set by `neopixel`) for each 5 °C of the air, from blue to red.

**Try it.** Run it in **Real time** at 50 × and watch the LCD and the LEDs on their symbols; move `RH`. In the program, read the probe without its 750 ms first: the reading before its first conversion is 85 °C, as a DS18B20's after power-on. Put a second probe on GP16 with another `Serial`: `probe.scan()` finds both.

**What you should see.** The air follows the outside and the sun, from 10 °C in the morning to 17 °C after noon; the soil lags it by some ten minutes, below it as the air warms and above it in the evening. The LCD shows both, the bar three LEDs at noon.

[Download PicoGreenhouse.zip](PicoGreenhouse.zip){ download="PicoGreenhouse.zip" }: the diagram, [PicoGreenhouse.mo](PicoGreenhouse.mo){ download="PicoGreenhouse.mo" }, its [GreenhousePico.mcu.json](GreenhousePico.mcu.json){ download="GreenhousePico.mcu.json" } and the folder `greenhouse` with the program and its LCD driver.

## A seven-segment digit: a countdown and a dimmed decimal point {#picosevensegment}

![The PicoSevenSegment diagram: a Pico 2 whose GP0 to GP7 go to a seven-segment digit's a to g and its decimal point; on the right the output Digit](../img/examples/PicoSevenSegment.png)

**The plant.** A common-cathode seven-segment digit (`Fabelica.Electronics.SevenSegment`), its segments a to g at GP0 to GP6 of a Pico 2 and its decimal point at GP7, each through its resistor. The program (`sevenseg/main.py`) counts down from 9 to 0, a digit a second, and again: each digit a pattern of the seven segments, a the lowest bit. The point is a PWM of 1 kHz at a quarter of its duty. Each segment is lit as bright as its pin's duty over the model's step; `Digit` is the digit its lit segments make.

**Try it.** Run it in **Real time** and watch the digit on its symbol; plot `Digit` and `digit.Lit[8]`, the point's brightness. Set the point's duty to a half (`65535 // 2`). Make it common anode (`digit.CommonAnode = true`): every pattern shows inverted, until the program writes `1 - bit`. Multiplex it: switch the segments off for three quarters of each millisecond, as four digits would share them, and see the digit a quarter as bright.

**What you should see.** `Digit` steps from 9 down to 0 once a second and starts again; `digit.Lit[8]` stays at 0.25. Segment a is dark for 1 and 4 only.

[Download PicoSevenSegment.mo](PicoSevenSegment.mo){ download="PicoSevenSegment.mo" }, its [SevenSegmentPico.mcu.json](SevenSegmentPico.mcu.json){ download="SevenSegmentPico.mcu.json" } and its program [sevenseg/main.py](sevenseg/main.py){ download="main.py" }: the program in a folder `sevenseg` beside the other two.
