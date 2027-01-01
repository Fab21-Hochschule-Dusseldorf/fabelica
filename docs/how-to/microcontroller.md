# Run a microcontroller in a diagram

A Raspberry Pi Pico 2's firmware can run as a component of a diagram: an **MCU block**. Its RP2350 is emulated, the firmware unchanged, a MicroPython program or a C build of the pico-sdk. During a run the chip steps with the model: the model sets the voltages on its input pins, the voltages on its output pins are the block's outputs. A controller written for the Pico meets a simulated plant before it meets the real one.

MCU blocks are in the making: what they do and do not do yet is under [Limits](#limits). The [microcontroller examples](../examples/microcontrollers.md) are seven to start from: a LED, a two-point control, a level control, a room's temperature, a bouncing button, a PWM into an RC and valves on 24 V.

## What it needs

Nothing to install for MicroPython. The first run of a diagram with an MCU block fetches what the computer does not have yet, once, into fabelica's data folder: the start says *Downloading Node.js and MicroPython for the MCU blocks (once)*. Each download is checked against the SHA-256 fabelica holds for it.

- **Node.js**, which the emulator runs in: the computer's own if it has one of version 18 or later (on the PATH, or where its installers put it), else the official Node.js 26 LTS from [nodejs.org](https://nodejs.org), some 60 MB. The environment variable `FABELICA_NODE` names another.
- **MicroPython**, the firmware *MicroPython*: the official build 1.29.0 from [micropython.org](https://micropython.org/download/RPI_PICO2/), `RPI_PICO2` for the Pico 2, `RPI_PICO2_W` for the Pico 2 W. The W5500-EVB-Pico2 has no official build: name a firmware file built for it ([Ethernet](#ethernet-the-w5500-evb-pico2)).
- **A firmware of your own**, a C build of the pico-sdk or another MicroPython, as a `.uf2` file for the Pico 2. A firmware for the first Pico (RP2040) does not run; the run says so.

Without the Internet, name a firmware file and have Node.js 18 or later on the computer.

## Describe the block

The quickest way to a block: in **Design**, the Library panel's **Fabelica › Electronics › Pico 2 (new MCU block)** (or type *pico* in the Component Library or the quick search). It asks for the block's name, `Pico` (`Pico2` where the folder has one), writes `<Name>.mcu.json` beside the diagram, a Pico 2 with MicroPython and no pins yet, and its program `<name>/main.py` from a template, and places the block. A name the folder has already, a block's, a model's, a SPICE block's or that program's, is refused: nothing is overwritten. Save a new diagram first: the files need its folder.

![The New MCU Block dialog over a diagram: the Library panel's Electronics package with the entry Pico 2 (new MCU block), the dialog naming Pico.mcu.json and its program pico/main.py, the name Pico offered.](../img/new-mcu-block/1-dialog.png)

The block is a file `<Name>.mcu.json` in the diagram's folder. Its file name is the block's class name, so it must be one Modelica takes: letters, digits and `_`, beginning with a letter. Each of its keys is also in the **Properties** panel when a block of it is selected in **Design**, under *Microcontroller*: a change there is written to the file at once, and the block's connectors follow its pins. It is undone and redone like an edit of the diagram. When the file is changed in an editor, the panel shows the change once fabelica's window comes to the front again. Every block of the class runs what it says.

A **Save As** into another folder offers to copy the block along: its `.mcu.json`, its program (in its subfolder, if it has one), the modules beside the program, and a firmware file it names in the folder. A library's diagram copied so leaves its package (its `within` goes), unless the new folder is one of that package: its block is then the copy beside it, not the library's.

A MicroPython controller, `Pico.mcu.json`, beside its program `regler.py`:

```json
{
  "board": "Pico 2",
  "firmware": "MicroPython",
  "program": "regler.py",
  "network": "none",
  "in": ["GP26"],
  "out": ["GP4"]
}
```

| Key | What it is |
|---|---|
| `board` | `"Pico 2"`, `"Pico 2 W"` (with WiFi) or `"W5500-EVB-Pico2"` (WIZnet's, with Ethernet: a W5500 at GP16 to GP21): each an RP2350, run on its Arm cores. Without it: the Pico 2 |
| `stepping` | the RP2350's: `"A4"`, made since 2025, or `"A2"`, the first Pico 2s', with the erratum E9 ([Pull resistors](#pull-resistors)). Without it: A4 |
| `firmware` | `"MicroPython"`: the official MicroPython for the board, downloaded. Else the firmware file, a C build's `.uf2` (or Intel `.hex`), relative to the folder. Without it: MicroPython |
| `program` | with MicroPython: the program it runs once it has started, as `mpremote run` does. Without it: none, the block is a board: MicroPython runs the `main.py` of its file system, or its REPL waits, and its flash is kept ([REPL, run and upload](#repl-run-and-upload)) |
| `network` | `"none"`, or `"nat"`: the Pico 2 W's WiFi or the W5500-EVB-Pico2's Ethernet on a network to this computer ([below](#network)) |
| `forward` | ports of this computer forwarded to the chip's, `["8080:80"]`: a client at this computer's port 8080 reaches the chip's server on port 80 ([below](#network)). On `localhost` only; `"0.0.0.0:5020:502"` on every address of this computer's. This computer's port from 1024 on; with the network `"nat"` only |
| `vcd` | `true`: its pins recorded as a logic analyzer does, into `<instance>.vcd` beside the diagram when a run ends ([A logic analyzer](#a-logic-analyzer-latency-and-jitter)) |
| `port` | the TCP port its USB serial is served at while a run goes, RFC 2217 ([REPL, run and upload](#repl-run-and-upload)). Without it: a board's (no `program`) at 2217 or the next free one, a program's not at all |
| `in` | the input pins, `GP0` to `GP29`: the block's inputs, in volts |
| `out` | the output pins: the block's outputs, in volts |

- An **input** on an ADC pin (`GP26` to `GP29`) is converted, 0 to 3.3 V over 12 bits; on any other pin it is a logic level, high above 1.65 V. It holds over the model's step.
- An **output** is its pin's mean voltage over the step: a PWM's duty cycle times 3.3 V, a pin switched high and low its share of the time high. A `Servo` at an output pin takes each pulse's width instead, to the nanosecond whatever the step: a PWM of any period, or pulses the program makes itself with `time.sleep_us`. A `Stepper` whose `Step` is at an output pin takes every rising edge the chip sends, none lost however short the pulses and the step ([PicoStepper](../examples/microcontrollers.md#picostepper)); the edges of one model step are signed by `Dir` as it is at the step's end, so a program that reverses turns `Dir` an Interval before its next steps; so does an `UltrasonicSensor`'s `Trig` ([PicoUltrasonic](../examples/microcontrollers.md#picoultrasonic)).

The program reads and writes the pins as it would on the board:

```python
from machine import ADC, PWM, Pin, Timer

adc = ADC(26)
pwm = PWM(Pin(4), freq=20000, duty_u16=0)
integ = 0.0

def cycle(t):
    global integ
    e = 1000 - adc.read_u16() * 3300 / 65535   # set point 1 V, in mV
    u = 0.0005 * e + integ
    if (u < 1 or e < 0) and (u > 0 or e > 0):  # anti-windup
        integ += 0.025 * e * 0.001
    pwm.duty_u16(int(min(max(u, 0.0), 1.0) * 65535 + 0.5))

Timer(freq=1000, callback=cycle)
```

A C firmware needs no `program`: `"firmware": "ctrl.uf2"`, the `.uf2` the pico-sdk builds for the Pico 2 (`PICO_BOARD=pico2`, the Arm cores).

## Place and connect the block

1. In the diagram, in **Design**, make a new block (**Pico 2 (new MCU block)**, above), or place one the folder has: the Library panel's **This folder**, or its name typed in the Component Library. Its symbol is a box marked with its board, *Pico 2*: the input pins on the left, the output pins on the right.
2. Connect them with signal connections, like any analog input and output: a PWM output into the plant's actuator, a sensor's voltage into an ADC pin.
3. Set the diagram's **Interval** to a few PWM periods or more (20 kHz: 0.1 ms), so that a step's mean is a steady value.
4. Run, in **Simulate** or **Real time**. The chip starts from power-on with the run; MicroPython takes some 20 ms to start the program, some 100 ms with modules beside it.

What the chip says goes to the run's **Log**, line by line with the block's name: the program's `print`s, its errors with their traceback (naming the program's file), and a C firmware's `printf`, over USB (`pico_enable_stdio_usb`) as over UART0 (`pico_enable_stdio_uart`; over USB it does not show yet). A `.mcu.json` that cannot be read, a pin that is none, a firmware for another chip: the run says so as it starts. The first 5000 lines are shown.

A firmware that waits for its timer between its cycles, as the program above does, runs many times faster than real time when unpaced and keeps real time in **Real time**. One that loops without waiting runs at about half real time.

## Pull resistors

The pull resistor a program sets on an input pin, `Pin(14, Pin.IN, Pin.PULL_UP)`, is the pin's own, as on the board, and needs no wire:
- **A part at the pin takes it.** A `PushButton` or a `GPIOPin` (`GPIOInput`, its earlier name) at an input pin takes the pull its program sets. Its own `PullUp` or `Pull` counts only where no chip sets one.
- **A pin with no pull and nothing driving it floats.** It picks up the mains through its coupling `CHum`, 1 pF, and reads 50 Hz: a released button whose pull-up the program forgot. An interrupt on it counts a hundred edges a second. With an **Interval** of 1 ms or less the 50 Hz show as they are; a longer step samples them less often.
- **A pin nothing in the model is at** reads its pull: 1 with `Pin.PULL_UP`, 0 with `Pin.PULL_DOWN`. With none it floats, and the run's **Log** says so: *GP12 floats: an input with no pull resistor …*.
- **Until the program sets one**, a pin has the RP2350's after its reset: a pull-down.
- **When it counts.** At once, as on the board: the chip's step ends where the program sets a pull on a pin with a part at it, the model takes it, and the chip reads the pin's new level when it goes on. A program needs no wait between `Pin(…, Pin.PULL_UP)` and its first `value()`. Meanwhile the chip runs behind the model, by 50 ms or two of the model's steps at most, and catches up at the next step without such a change; a program that changes pulls more often than that reads the level of before until then. A pull set while the program drives the pin counts once it lets go, at the model's next step.
- **The erratum E9 of the RP2350 A2**, the first Pico 2s' chip (`"stepping": "A2"`):
  - With its input buffer on, a pin leaks up to 120 µA towards 2.2 V once it was above about 1 V. Against the pin's own pull-down it stays there, at 2.16 V as measured on a board, and reads 1: a button to 3.3 V counts its first press and then no more.
  - A floating pin stays at 2.2 V too.
  - An outside pull-down of 8.2 kΩ or less takes the pin below the chip's threshold. So does a pull-up with the button to ground.
  - The A4 stepping, made since 2025, has not the leak. A `GPIOPin` at the pin shows it, a `PushButton` not.

These are in [the pull resistors](../examples/microcontrollers.md#picopull).

## Output stages

A `GPIOPin` at an input pin is the whole pin as its circuit sees it: what the program reads there, and what it drives.
- **An output.** While the program drives the pin (`Pin.OUT`), its push-pull stage drives the circuit behind the output resistance of its drive strength: 100, 50, 25 or 17 Ω at 2, 4, 8 or 12 mA. A LED without a series resistor takes what that resistance leaves it.
- **An open drain.** `Pin.OPEN_DRAIN`: its 0 drives the pin low, its 1 not at all; a pull-up does, as on an I2C line. The program reads the line ([open drain](../examples/microcontrollers.md#picoopendrain)).
- **The drive strength.** After its reset a pin has 4 mA, MicroPython's too. MicroPython for the RP2350 has no `drive=`: set it in the pin's pads register, bits 5 and 4, `mem32[0x40038004 + 4 * n]`. A C program has `gpio_set_drive_strength`.
- **A step's mean.** The pin drives the share of the model's step it was an output, high or low: a PWM with a step longer than its period is its mean. What the program reads after it lets go of a pin is the circuit's voltage at the next step.

## Sensors and displays on I2C, SPI and one wire

Library parts with a bus answer the program as the real ones do: their registers, their calibration, their conversions, read and written with a driver for them. What a sensor measures comes from the model, a measuring point as for the analog sensors, or a body's motion. A display shows on its symbol what the program draws, in **Simulate** at the cursor, in **Real time** as it goes.

| Part | Bus | What | MicroPython |
|---|---|---|---|
| `BMP280` | I2C, 0x76 or 0x77 | pressure and temperature | a driver of its own: its calibration words, the datasheet's formulas |
| `MPU6050` | I2C, 0x68 or 0x69 | acceleration less gravity and angular velocity, at its `frame_a` on a MultiBody body | `readfrom_mem(0x68, 0x3B, 14)` |
| `SSD1306` | I2C, 0x3C or 0x3D | OLED, 128 x 64 pixels | `framebuf`, a driver as micropython-lib's `ssd1306` |
| `LCD1602` | I2C, 0x27 or 0x3F | 16 x 2 characters, an HD44780 behind a PCF8574 | 4-bit mode, its own characters (CGRAM) |
| `MAX31865` | SPI | a PT100's or PT1000's resistance, 15 bits | 1-shot conversions |
| `DS18B20` | 1-Wire | temperature, 1/16 K | `onewire`, `ds18x20`: scan, `convert_temp`, `read_temp` |
| `DHT22` | its own one-wire protocol | temperature and humidity | `dht.DHT22(pin).measure()` |
| `WS2812` | its own one-wire protocol | a strip of RGB LEDs | `neopixel`, or a PIO program |
| `SevenSegment` | a pin each | a digit, its brightness the pins' duty | `Pin(n, Pin.OUT)`, `PWM` ([PicoSevenSegment](../examples/microcontrollers.md#picosevensegment)) |

1. In the block's `.mcu.json`, list the part's pins under **out**: an I2C's SDA and SCL; an SPI's SCK, its TX (the part's SDI) and a pin for the part's CS; a one-wire part's data pin.
2. Connect the part's pins to them. The run takes the bus from the pins, as the RP2350 has them, and refuses a pin of another function, saying which:
    - `SDA` and `SCL` at one I2C's: I2C0 SDA at GP0, 4, 8, …, SCL at GP1, 5, 9, …; I2C1 SDA at GP2, 6, 10, …, SCL at GP3, 7, 11, ….
    - `SCK` at an SPI's SCK (SPI0: GP2, 6, 18, 22; SPI1: GP10, 14, 26), `SDI` at its TX one above, `CS` at any output pin. The SPI's RX, where the part's SDO goes on the board (two below SCK), needs no wire: name it in the program, `miso=Pin(12)`, as on the board.
    - A one-wire part's `DQ`, `Data` or `DIN` at any output pin; several DS18B20s on one pin, each of its own `Serial`.
3. Talk to it as on the board: `I2C(0, sda=Pin(4), scl=Pin(5))` and `readfrom_mem`; `SPI(1, …)` and a `Pin` as its chip select; MicroPython's own `onewire`, `ds18x20`, `dht` and `neopixel`. `i2c.scan()` finds a part at its address, a `SoftI2C` on the same pins reads it too, and an address no part has raises `OSError` 5 (EIO).

Several parts share an I2C at different addresses (a part's `Address`), or an SPI with a CS each. An I2C or SPI part's reading is there at once: a conversion's time and the bus's clock are not modelled; a DS18B20's conversion and a DHT22's answer are timed as the real ones'.

![The PicoPendulumDisplay diagram in Real time: the SSD1306's symbol shows what the Pico draws, the filter's and the accelerometer's angles and the pendulum](../img/mcu-displays/oled.png)

![The PicoGreenhouse diagram in Real time: the LCD1602's symbol shows Air 17.0 °C 65 % and Soil 15.2 °C, the WS2812 strip three LEDs lit](../img/mcu-displays/lcd-leds.png)

The examples [PicoBusSensors](../examples/microcontrollers.md#picobussensors), [PicoPendulumDisplay](../examples/microcontrollers.md#picopendulumdisplay) and [PicoGreenhouse](../examples/microcontrollers.md#picogreenhouse) have them, with drivers beside their programs.

## Develop in VS Code

The diagram's folder is the program's project: open it in VS Code and keep the diagram running in fabelica's **Real time** beside it.

- **Edit and save.** When the program, a module beside it or the firmware it names is saved while the run goes on, the chip restarts with it from power-on, as after the board's reset; the plant goes on from where it is. The log says *regler.py changed: its chip restarted at 12.3 s*. A file still being written is waited for; one the chip cannot start with (a firmware for another chip, say) is said, and the chip before goes on.
- **Modules.** The other `.py` files in the program's folder go onto the chip's file system before the program runs, as `mpremote cp` puts them: `import pid` finds `pid.py` beside `regler.py`, as on the board. So do its `.mpy` files: modules compiled with `mpy-cross`, or a native module built from C, for the firmware's MicroPython version, a diagram's controller among them ([The MicroPython module](export-code.md#the-micropython-module)). So do the files of its subfolders that are packages (an `__init__.py` in them), and all of `lib` (what mip installs there, `lib/umqtt/simple.py`), at their paths from the program's folder (`mpremote cp -r`): `from mylib import pid` finds `mylib/pid.py`, `import pid` finds `lib/pid.py`, a traceback names it so. Other folders beside a program, another program's or a venv, stay off the chip. Not a hidden folder or `__pycache__`; 512 KB at most in all.
- **Open class.** On the block (its context menu), it opens the block's program in VS Code; a C firmware's block, its `.mcu.json`.
- **Errors.** A traceback in the log names the files as the folder has them; click `File "pid.py", line 5` and VS Code opens that line.
- **A watchdog.** `machine.WDT` works as on the board: fed within its timeout it holds; not fed, the chip resets, its pins at their reset state (an output goes off). A program the block runs comes back to MicroPython's prompt after the reset, not started again; a board's `main.py` on its file system starts again.
- **Completion.** The MicroPico extension (or Raspberry Pi's *Raspberry Pi Pico* extension, which brings it) completes `machine`, `time` and the rest: its command *MicroPico: Initialize MicroPico Project* sets up the folder.
- **C.** The *Raspberry Pi Pico* extension builds the firmware, `build/ctrl.uf2` say: name that in `"firmware"`, and each build restarts the chip with it. The example [PicoLedDimmerC](../examples/microcontrollers.md#picoleddimmerc) copies its `.uf2` and `.elf` beside its sources after each build (its `CMakeLists.txt`), so the block's `"firmware"` stays one path.

The same program then goes onto the board unchanged, with MicroPico's *Upload project to Pico*.

## REPL, run and upload

While a run goes on, the chip's USB serial is on this computer at a TCP port, by RFC 2217, as a board's serial port would be: no driver, no rights of an administrator. The log names it, *USB serial on rfc2217://localhost:2217*: the port in the block's `"port"` (the **USB port** in its Properties), else 2217 or the next free one. A block without a program has one always; a block with a program only where it names its `"port"`. Each block has its own; give each one in `"port"` for a fixed one. A program of this computer that speaks RFC 2217 can connect to it while the run goes on; a plain TCP connection (socat's `tcp:`, a web page's request) is closed. `mpremote` runs and uploads as on a board, and pyserial's terminal, which comes with mpremote, is the REPL:

```
mpremote connect rfc2217://localhost:2217 run main.py
mpremote connect rfc2217://localhost:2217 cp main.py :
pyserial-miniterm --raw rfc2217://localhost:2217
```

`pip install mpremote` puts `pyserial-miniterm` on the PATH; Homebrew's mpremote keeps it in `$(brew --prefix mpremote)/libexec/bin`. `mpremote … repl` over RFC 2217 works on Windows only: on macOS and Linux it waits on a serial device of the system and stops at a port of the network (`'Serial' object has no attribute 'fd'`). There it has a serial device:

**On macOS and Linux the USB serial is a serial device of this computer too**, a pseudo-terminal, linked as `/tmp/fabelica-<Name>` (the block's class, as its `.mcu.json` is named). The log names it beside the port: *USB serial on /tmp/fabelica-Pico too (/dev/ttys004)*. A program that opens a serial device by its path has the REPL there, as on a board's port, and beside an RFC 2217 client, not in its place:

```
mpremote connect /tmp/fabelica-Pico repl
mpremote connect /tmp/fabelica-Pico run main.py
screen /tmp/fabelica-Pico
```

An editor's serial port too, where it takes a port by its path (one that lists only the USB devices it finds does not see it). What the chip sends while no program has the device open is dropped once its buffer is full, as a port with nothing on it does. The link goes with its run; a run ended by force leaves it, and the class's next run replaces it. **On Windows** a serial port (COM) is a driver's: there RFC 2217 alone, which mpremote and pyserial take as they are. A program that takes nothing but a COM port needs a virtual port pair (the open-source com0com) with a bridge of one of its ports to RFC 2217 (com0com's hub4com, its `com2tcp-rfc2217`).

In the REPL, Ctrl-C stops what runs and Ctrl-D restarts MicroPython, as on the board; Ctrl-] leaves it. While a terminal is connected, what the chip sends over USB goes to it, not to the log. The chip runs as the model does: in **Real time** at its pace; a paused run holds the chip too.

A block **without a program** is a board: its flash is kept in `<Name>.flash` beside its `.mcu.json`, so what was copied onto its file system is there at the next run, and MicroPython runs its `main.py` at the start, as a board does after power-on. Of two blocks of one board class, in one diagram or in two runs at once, the first keeps the flash and serves its USB serial; the second starts with an empty file system, its USB serial not served. Delete the file for an empty file system. A run with another firmware keeps it aside as `<Name>.flash.fw-…` and takes it back when that firmware runs again; of other firmwares' file systems the last one only. A block **with a program** starts with an empty one at each run: its program and modules are copied on, as `mpremote run` does it.

As VS Code tasks (*Terminal → Run Task*), in `.vscode/tasks.json` of the folder:

```json
{
  "version": "2.0.0",
  "tasks": [
    { "label": "Pico: REPL", "type": "shell", "command": "pyserial-miniterm --raw rfc2217://localhost:2217", "problemMatcher": [] },
    { "label": "Pico: run this file", "type": "shell", "command": "mpremote connect rfc2217://localhost:2217 run ${file}", "problemMatcher": [] },
    { "label": "Pico: upload this file", "type": "shell", "command": "mpremote connect rfc2217://localhost:2217 cp ${file} :", "problemMatcher": [] }
  ]
}
```

MicroPico itself cannot connect to such a port; for completion it serves as before.

## Debug in VS Code: breakpoints, stepping, variables

The [MicroPython Debugger](https://github.com/ghi-electronics/micropython-vsc-extension) of GHI Electronics debugs a MicroPython program in VS Code at its source: breakpoints, stepping, the call stack, variables and a watch window, on a board over USB. It needs its own build of MicroPython on the chip, with a second USB serial port for its debug channel. The block runs that build as it runs a board's and serves both ports: the REPL at the block's `"port"`, the debug channel at the next one, by RFC 2217. The log says it: *debug channel (USB CDC 2) on rfc2217://localhost:2218*.

[Fab21's fork of it](https://github.com/Fab21-Hochschule-Dusseldorf/micropython-vsc-extension) reaches such ports over the network, `rfc2217://`, on Windows, macOS and Linux alike. fabelica brings both, the build and the extension:

1. **The firmware**: in the block's Properties, **Firmware** *MicroPython 1.29 with debugger (VS Code)* (`"firmware": "MicroPython debugger"` in its `.mcu.json`), downloaded on the first run as MicroPython's own is (GHI's RP2350 build, from the fork's release). Give it a **USB port**, 2217 say: the debug channel is the next one. Its chip is a board's: its flash is kept from run to run, and a program the block names is not put on it at the start; that is the program F5 puts on the chip, the debugger's way (a program started anew at each run, with a Ctrl-C at the chip's boot, would end the debugger's restart into waiting for it). Back to *MicroPython 1.29*, the block runs its program again. The build has no WiFi.
2. **VS Code**: the button **Set up VS Code for debugging** under it installs the debugger's extension (the fork's, `fab21.micropython-debugger`) and MicroPico, whose MicroPython stubs give the editor's hints and completion, and writes the two ports into the folder's `.vscode/settings.json`, its other settings kept:

    ```json
    {
      "micropython-debugger.replPort": "rfc2217://localhost:2217",
      "micropython-debugger.debugPort": "rfc2217://localhost:2218"
    }
    ```

    And it writes the debug configuration into `.vscode/launch.json`, its `"program"` the block's program (`${workspaceFolder}/dimmer/main.py`, say), else `main.py` beside the `.mcu.json`: the file the chip runs as `main.py`, its folder what goes onto the chip. It needs VS Code's command `code`: in Applications on macOS, installed on Windows, on the PATH on Linux. From the command line: `fabelica --mcu-vscode Pico.mcu.json`. GHI's own extension (`ghielectronics.micropython-debugger`), if there, is said: keep only one of the two.
3. **In VS Code**, open the `.mcu.json`'s folder itself, not one above it (`${workspaceFolder}` is that folder, and the settings are its); once for it: *MicroPico: Initialize MicroPico project* (its settings join the two ports, whichever comes first).
4. **Debug**: run the diagram in **Real time**, set a breakpoint in `main.py`, press F5. It writes the program's folder's files onto the chip, restarts the chip and stops at the breakpoint, the call stack and the variables on the left; F5 runs on, F10 and F11 step. *MicroPython: Open Device Console* is the REPL in a terminal. The plant runs on while the program stands at a breakpoint, as on a board: what the program should have switched meanwhile, it does not.

By hand instead: the `.vsix` from the fork's [latest release](https://github.com/Fab21-Hochschule-Dusseldorf/micropython-vsc-extension/releases/latest) by *Extensions → … → Install from VSIX…*, MicroPico from the Extensions, the two settings above, `"program"` in `launch.json` (F5 offers to make one: its `${workspaceFolder}/main.py` has to be the program's path), and the firmware file ([`micropython-rp2350-generic-….uf2`](https://github.com/Fab21-Hochschule-Dusseldorf/micropython-vsc-extension/releases/latest)) beside the `.mcu.json`, named as its `"firmware"`.

The chip's reset (the debugger's restart, `machine.reset()`) is the chip's own: its flash kept, its USB serial enumerated anew on the same ports. No firmware update is offered for a board reached over the network. With a real Pico 2 on USB, the same extension finds the board itself: leave the two port settings out.

## Debug a C firmware: GDB and Cortex-Debug

A block whose firmware is a file of its own, a C build of the pico-sdk, serves a GDB server beside its USB serial, at the next port: the log says *GDB server on localhost:2218*. GDB reaches the running firmware there as over a debug probe: breakpoints, single steps, the call stack, registers and memory, both cores as two threads.

- **VS Code**: the button **Set up VS Code for debugging** in the block's Properties installs VS Code's [Cortex-Debug](https://marketplace.visualstudio.com/items?itemName=marus25.cortex-debug) and writes a configuration into the folder's `.vscode/launch.json` that attaches it to the chip (`"request": "attach"`, `"servertype": "external"`, `"gdbTarget": "localhost:2218"`), the symbols from the ELF beside the `.uf2` (`dimmer_c/dimmer_c.elf`: the pico-sdk builds both). GDB is the *Raspberry Pi Pico* extension's where that is installed, else `arm-none-eabi-gdb` from the PATH. From the command line: `fabelica --mcu-vscode Pico.mcu.json`.
- **Debug**: run the diagram in **Real time**, then F5 in VS Code. The chip stops as GDB connects, as on a probe; set breakpoints and continue. When the debug session ends, the chip runs on.
- **By hand**: `arm-none-eabi-gdb dimmer_c/dimmer_c.elf`, then `target extended-remote localhost:2218`, `break main.c:40`, `continue`.
- **While it stands**, at a breakpoint or stopped by GDB, the chip's clock stands too, as the RP2350's timer pauses while a core is halted: `time_us_64()` goes on after the pause from where it stopped. The model runs on, as a plant does: the outputs keep their levels, inputs change without the firmware reading them. Unpaced, the run would go on to its end while the chip stands: debug in Real time.
- Each build restarts the chip, and GDB's connection with it: start the debug session again (F5).

## Network

With `"board": "Pico 2 W"` and `"network": "nat"` (and the Pico 2 W's MicroPython, or a firmware of your own for it), the chip's WiFi is on a network of its own to this computer, as a virtual machine's is; with the W5500-EVB-Pico2 its Ethernet ([below](#ethernet-the-w5500-evb-pico2)):

- It joins any network name with any password (a scan shows one, `fabelica`) and gets its address by DHCP: `10.0.2.15`. The W5500's cable is plugged in, and it gets the same address.
- `10.0.2.2` is this computer: a server on it, at `localhost` there, is reached at that address. The names `localhost` and `host.fabelica` mean it too.
- Other addresses and names reach the Internet through this computer, by TCP and UDP. Multicast and broadcast (mDNS, say) stay inside.

The program reaches what this computer reaches, its own services on `localhost` among them, as any program on it would: run only programs you trust with a network.

```python
import network, socket, time
w = network.WLAN(network.STA_IF)
w.active(True)
w.connect("fabelica", "any password")
while not w.isconnected():
    time.sleep_ms(50)
s = socket.socket()
s.connect(socket.getaddrinfo("10.0.2.2", 8080)[0][-1])
```

**Connections to the chip.** A server the program runs (HTTP, Modbus/TCP, MQTT's broker) is reached from this computer by a port forwarded to it: `"forward": ["8080:80"]` in the `.mcu.json`, **Ports in** in the Properties. A client at this computer's port 8080 (a browser at `http://localhost:8080`) is carried to the chip's port 80, as a connection from `10.0.2.2`; the log says *port 8080 on localhost forwarded to the chip's port 80*. The port listens on `localhost` alone; `"0.0.0.0:5020:502"` opens it to the whole network, a PLC's Modbus client on another machine reaching the chip's port 502. Before the chip is on the network, and on a port it does not listen on, the client's connection is closed. The example [PicoWebServer](../examples/microcontrollers.md#picowebserver) serves a page so.

```python
import socket
s = socket.socket()
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("0.0.0.0", 80))
s.listen(2)
client, addr = s.accept()  # addr: 10.0.2.2, this computer
```

The network's answers come in real time, while the chip runs in the model's time: a run with a network belongs in **Real time**.

### Ethernet: the W5500-EVB-Pico2

WIZnet's W5500-EVB-Pico2 is a Pico 2 with a W5500 Ethernet chip on SPI0: MISO GP16, CS GP17, SCK GP18, MOSI GP19, its reset at GP20, its interrupt at GP21. These six pins are the W5500's, not the block's. MicroPython's driver `network.WIZNET5K()` takes them as they are; lwIP on the chip does TCP/IP, the W5500 carries its Ethernet frames (its socket 0 in MACRAW mode), and DHCP starts once the link is up:

```python
import network, time
nic = network.WIZNET5K()
nic.active(True)
while not nic.isconnected():
    time.sleep_ms(50)
print(nic.ifconfig()[0])  # 10.0.2.15
```

Sockets, forwarded ports and `10.0.2.2` work as with the Pico 2 W's WiFi. The W5500's own TCP/IP works too, its sockets in TCP or UDP mode as WIZnet's ioLibrary uses them (a C firmware, or a MicroPython built without lwIP): a CONNECT becomes a connection from this computer, a socket listening on the chip's port takes a forwarded port's client, UDP goes through a UDP socket of this computer's; `10.0.2.2` is this computer there as well. DHCP and DNS do not go through these sockets: such a program sets the chip's address itself (`10.0.2.15`, gateway `10.0.2.2`).

MicroPython has no build for this board, only for the first W5500-EVB-Pico (RP2040). A build for it: in MicroPython's source (1.29), copy `ports/rp2/boards/W5500_EVB_PICO` to `W5500_EVB_PICO2`, and in its `mpconfigboard.cmake` set `PICO_BOARD` to `pico2`, add `set(PICO_PLATFORM "rp2350")` and raise `MICROPY_HW_FLASH_STORAGE_BYTES` to `3145728`; then `make -C mpy-cross`, `make -C ports/rp2 BOARD=W5500_EVB_PICO2 submodules` and `make -C ports/rp2 BOARD=W5500_EVB_PICO2` (the Arm GCC and CMake needed; with GCC 15, set `CFLAGS=-Wno-error=array-bounds` for the last, as mbedtls stops on a false warning there). Name `ports/rp2/build-W5500_EVB_PICO2/firmware.uf2` as the block's `firmware`.

## Edges in microseconds

An output pin's value is its mean over the model's step, an input is read at the step's start. With a step of 1 ms a PWM is its duty, and a contact's bounce falls between two steps. For what happens within microseconds, make the step short against it: in **Simulate** set the experiment's **Interval** to a few microseconds (5 µs for a bouncing button, 1 µs for a PWM's edges). A step costs about 10 µs of computing, so a simulated second at 1 µs takes some ten seconds: run the stretch you want to look at.

Put the circuit at the pins as electrical parts of the MSL's `Modelica.Electrical.Analog`. `Fabelica.Electronics` has the pins themselves:
- `GPIOOutput` is an output pin's push-pull stage, its voltage behind its output resistance;
- `GPIOPin` is a pin as its circuit sees it: its node's voltage to the chip, its pull resistor and, while the program drives it, its output stage, as the program sets them ([Output stages](#output-stages));
- `BouncingSwitch` is a contact that bounces.

For 24 V, as at a PLC, `Fabelica.Electronics` also has:
- `Input24V`, an input of type 1 or 3 after IEC 61131-2 in front of a pin;
- `HighSideSwitch`, an output that switches L+, with its clamp for an inductive load;
- `Sensor3Wire`, a PNP or NPN sensor;
- `Solenoid`, a valve's coil.

These are in [the solenoid valves on 24 V](../examples/microcontrollers.md#picosolenoid).

Between them goes any circuit of resistors, capacitors, coils and diodes, as in [the bouncing push button](../examples/microcontrollers.md#picobounce).

## A logic analyzer: latency and jitter

Tick the block's **Logic analyzer** in its Properties (`"vcd": true`). Each run then writes `<instance>.vcd` beside the diagram as it ends:
- **What it holds:** each of the block's pins and every other pin that changed, each change to 10 ns of the chip's clock.
- **How to open it:** in PulseView (*File › Import Value Change Dump*) or GTKWave, the programs of a USB logic analyzer.
- **What to measure there with the cursors:** from an input's edge to the edge the program makes of it is the interrupt's latency, and its spread over many edges is the jitter.

What to expect:
- **In the emulator,** MicroPython's hard interrupt routine answers some 15 µs after the edge, with a microsecond of jitter. A soft one takes 20 to 60 µs, longer while the garbage collector runs ([the example](../examples/microcontrollers.md#picolatency)).
- **On a Pico 2** it is a little slower and varies more. Its flash cache and its USB interrupts add jitter the emulator has not. Measured by the chip itself, with the debugger's firmware: a hard routine 21 to 48 µs on the board, 18 to 19 µs in the emulator.
- **The edge's own timing:** an input's edge comes at the model's step, so a step of 1 µs gives it to the microsecond.
- **Interrupts on outputs:** a pin interrupt fires on an output's own edges too, as on the board.
- **Timing in the program:** take `time.ticks_us()`. The core's SysTick reads -1 in the emulator.

## Limits

- Only the RP2350's Arm cores, and of the boards the Pico 2, the Pico 2 W and the W5500-EVB-Pico2.
- GDB sees a core's general registers, its xPSR and its stack pointers and masks, not the FPU's registers; watchpoints are not there.
- An emulator, not the board: a program's timing is close to the board's, not cycle-exact. It has no flash cache and no SysTick: an interrupt's latency hardly varies there, and `time.ticks_us()` is the clock to measure with.
- A pin's pad, its pull, its output stage and the A2 stepping's erratum E9, at a `GPIOPin` on an input pin; an output pin's part takes its mean voltage only ([fabelica#28](https://github.com/Fab21-Hochschule-Dusseldorf/fabelica/issues/28)). A program's change of a pin's output stage reaches the circuit at the model's next step; a pull, at once ([Pull resistors](#pull-resistors)).
- The first run needs the Internet, once, for Node.js (where the computer has none) and MicroPython ([What it needs](#what-it-needs)).
- Only signals cross, as with a [SPICE block](spice-in-modelica.md): an output is a mean over the step, an input read at its start ([Edges in microseconds](#edges-in-microseconds)).
- One terminal at a time on a block's USB serial, as on a serial port.
- Parts on a bus: those of the table ([Sensors and displays](#sensors-and-displays-on-i2c-spi-and-one-wire)); an I2C or SPI part's reading at once, a MAX31865's faults, an OLED's scrolling and an LCD's cursor not modelled.
- A run from a snapshot goes on with the chip where it was ([Start a run from a snapshot](run-and-snapshots.md#start-a-run-from-a-snapshot)), but for a Pico 2 W on the network: its connections are this computer's, so its chip starts from power-on.
- Connections from outside only to ports forwarded to the chip (`"forward"`), each from `10.0.2.2`; no IPv6, no IP fragments.
- MicroPython's network stack holds little: data a program has not read yet on two or three connections can leave no room for the next one, as on the board.
