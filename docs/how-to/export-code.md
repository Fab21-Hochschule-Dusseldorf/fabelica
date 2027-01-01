# Export a controller as code

A diagram can be exported as code that runs on a controller of its own: as **C** for a microcontroller, as a **native MicroPython module** for a Raspberry Pi Pico 2, or as **IEC 61131-3 Structured Text** for a PLC, as text or as a **PLCopen XML** file a PLC's project imports. The diagram may be built of Fabelica's blocks, of the Modelica Standard Library's (Modelica.Blocks) or of your own models and equations. The code runs once a cycle.

## What is exported

A diagram exports as one block of code:

- **its connectors** (Fabelica.Interfaces: RealInput, BooleanInput, RealOutput …) become the code's inputs and outputs;
- **Fabelica's control and logic blocks** (Automation.Control, Automation.Logic) become their sampled twins of Automation.Sampled, at the cycle time you give, also inside the models of the folder the diagram places;
- **everything else that changes continuously** is discretized: each state takes one Euler step a cycle, and events and time are seen once a cycle (see below);
- **its open inputs** take the values their properties give them, as in a run;
- **parameters** become inputs with their values as defaults (in C, members of the state).

Fabelica's fluid and heat parts (Process, Thermal) are not exported: export says which one is in the way. A recipe in the diagram (a sequence of ServiceSteps, [A recipe in the PEA's diagram](mtp.md#a-recipe-in-the-peas-diagram)) is left out, as on the PLC the POL calls the procedures, and the export's message says so. Neither is the Modelica Standard Library's StateGraph: its steps and transitions decide each other in the same instant, which a PLC's cycle cannot order. For a sequence on a PLC, draw it with the library's **Sequence** (steps, transitions, alternative and parallel branches, as the StateGraph's) or use a **StepChain** ([Build interlocks and sequences](interlocks-and-sequences.md#a-sequence-with-branches)): both run as a PLC's cycle runs them, a sequence's blocks at the export's cycle. A diagram that holds both the plant and its controller is split first. Select the controller's blocks, right-click and choose **Create subsystem**: the controller becomes a model of its own, its connections to the plant its connectors. Open that model and export it.

## How a continuous model is discretized

What has no sampled twin, a block of the MSL or a model of your own, fabelica discretizes at the cycle time Ts, as Modelica discretizes a clocked partition with `solverMethod = "ExplicitEuler"`:

| In the model | In the code, each cycle |
|---|---|
| a state `x` with `der(x) = f` | `x` steps on by `Ts·f`, `f` taken from the values at the cycle's start |
| `when c then … end when` | its equations take effect in the cycle in which `c` became true |
| `edge(b)`, `change(v)`, `pre(v)` | against the value of the cycle before |
| `time` | the cycles since the code's first call times Ts: 0 in the first, then Ts more each cycle; a switch at a time (`time > 1` in a modifier, a step's `startTime`) comes in the first cycle whose time has reached it, as in the run seen at each cycle |
| `initial()` | true in the first cycle |
| `delay(u, T)`, T fixed by parameters | the value of T/Ts cycles before |
| an initial equation `x = x0`, `pre(y) = y0`, `x = u` | the start, or the value in the first cycle |

A state's Euler step is stable while Ts is short against its time constants: below a lag's T, and well below for accuracy. Choose the cycle accordingly, or a sampled twin, whose lags are stable at any Ts.

What cannot be exported, and is said so:

- **equations solved together**, an algebraic loop: the code computes each variable in turn;
- **external C functions**, as the MSL's tables (CombiTable) and its random noise use;
- a steady-state start (`der(x) = 0` initially, `initType = SteadyState` on a state): set `initType` to `NoInit`, `InitialState` or `InitialOutput`;
- a delay of a time that changes; `terminal()`;
- `mod`, `rem` and `div` (rumoca's GALEC has none yet): write `x - floor(x/y)*y`;
- a sampled block whose Ts is not the cycle or a whole multiple of it: the code's cycle is its fastest block's.

## The sampled blocks

A PLC runs its program once a cycle: it reads its inputs, computes, and writes its outputs, which then hold until the next cycle. The package **Fabelica.Automation.Sampled** holds the controllers and logic blocks made that way, each with the parameters and connectors of its continuous twin and a cycle time **Ts**:

- integrals and lags take one step a cycle (an integral by Euler, a lag implicitly, stable at any Ts);
- times are counted in cycles (an on delay of 2 s at 0.1 s: 20 cycles);
- a dead time keeps the last T/Ts inputs;
- a step chain goes at most one step a cycle, and its Active and Step outputs give the state the last cycle left, so that a transition may read its own step.

On export, fabelica swaps each continuous block for its twin. To see how the controller behaves as the PLC will run it, place the sampled blocks in the diagram itself and run it: at a short cycle they follow their twins closely, at the PLC's cycle you see what the sampling does.

## Export

1. Open the diagram, with connectors for what goes in and out.
2. Choose **File > Export Code as C…**, **Export Code as MicroPython Module…**, **Export Code as Structured Text…** or **Export Code as PLCopen XML…**.
3. Enter the **cycle time**: the period the code will be called at.
4. Choose the folder. fabelica writes the files and lists them; files of the same name there are replaced.

Without a window: `fabelica --mo-export Model.mo --to st --cycle 0.1` (`--to c`, `--to c64`, `--to mpy`, `--to plcopen`) ([Command line](../reference/command-line.md)).

!!! warning "No warranty"
    The exported code is generated from a model and provided as it is, without warranty of any kind. It is not verified or certified, and not made for safety functions. Review and test it before it controls anything; whoever uses it is responsible for that use. Every exported file says so at its head.

## License of the exported code {#whose-the-code-is}

fabelica is under the AGPL; the code it exports is not. An additional permission to the license, the *code export exception* (`EXPORT-EXCEPTION.md` beside the license, and under About), lets you use the exported code and pass it on under terms of your choice, as source or compiled, in a product too: what it holds of the Fabelica library, translated, and of fabelica's own helper code puts no conditions on it. Two parts keep their makers' terms, both permissive: the code of rumoca's C target with its helper files `rumoca_galec_kernels` (Apache-2.0), and what is translated from the Modelica Standard Library's classes (BSD-3-Clause). The model itself is yours.

## The C code

C99 for a microcontroller: no dynamic memory, no library beyond `<math.h>`, written for the MISRA C profile (not certified). It comes from rumoca's embedded-C target:

- `Model.h`, `Model.c`: a struct `ModelState` holding the inputs, outputs, parameters and states, and the functions `Model_startup`, `Model_recalibrate` and `Model_dostep`;
- `rumoca_galec_kernels.h`, `.c`: helpers shared by every exported block.
- `Model.cmake`: the C as a library of a CMake project ([The C in a C application](#the-c-in-a-c-application)).

Its Reals are `float`, as a microcontroller's floating-point unit computes them. `--to c64` writes the same C in double precision, for a processor that computes doubles (`double`): its outputs then agree with the diagram's run to rounding. Build either with `-ffp-contract=off`, so that the compiler fuses no multiplication and addition into one: the same bits on every target.

```c
static ModelState s;
Model_startup(&s);                 /* once */
for (;;) {                         /* every Ts */
    s.LT_PV = read_level();
    Model_dostep(&s);
    write_valve(s.V_Y);
    if (s.rumoca_galec_error_signal_status & RUMOCA_GALEC_FAULT) { /* this cycle failed: its outputs are not to be trusted */ }
}
```

The status holds eFMI's error signals, a bit each. `RUMOCA_GALEC_FAULT` is set for a call that failed: an index out of range, a number beyond an integer's range. The NAN signal (4) is set where a comparison had a NaN operand, a broken sensor's NaN at an input, say: the comparison is false, and the call goes on.

After a parameter changes, call `Model_recalibrate`. Reals are `float`: a microcontroller's single-precision FPU computes them directly.

## The MicroPython module

The same C, wrapped as a native module for MicroPython (`.mpy`): a program on a Raspberry Pi Pico 2 imports it and calls it once a cycle, at the speed of compiled code. Beside the C, the export writes `Model_mpy.c`, the wrapper that makes the model's inputs, outputs and parameters Python's, and builds `Model.mpy` from them for the Pico 2's MicroPython 1.29. With them comes its test harness, `Model_test.py` ([below](#its-test-harness)).

fabelica brings no compiler: it builds the module with the computer's own.
- **The Arm compiler**, `arm-none-eabi-gcc`: the one named in the export's dialog (**Arm compiler**: the program, or its folder; `--cc` on the command line), and one named that is not there fails the export (what else the build lacks is said beside the files written). Else the first on the PATH, or the one the *Raspberry Pi Pico* extension of VS Code installed under `~/.pico-sdk/toolchain`. The [Arm GNU Toolchain](https://developer.arm.com/downloads/-/arm-gnu-toolchain-downloads) is the same compiler.
- **Python 3 with pyelftools and ar** (`pip install pyelftools ar`), which MicroPython's linker `mpy_ld.py` runs on: the first on the PATH that has them, Windows' `py` too, or the one the environment variable `FABELICA_PYTHON` names. Without `ar`, a model whose code calls the C library's mathematics (`sin`, `exp`) is not linked.
- **MicroPython's source**, of which the build takes the headers and the linker: fabelica downloads it at the first build, once, 10 MB from GitHub, checked against its SHA-256.

Without a compiler, the export writes the sources and says why the module is not built. `Model.mk` beside them builds it elsewhere: `make -f Model.mk MPY_DIR=<MicroPython's source at v1.29.0>`, its path without a space (make takes none).

Copy `Model.mpy` onto the Pico beside the program (`mpremote cp Model.mpy :`), or into the folder of an [MCU block](microcontroller.md)'s program, which copies it onto the emulated chip. In the program:

```python
import Ctl
from machine import ADC, PWM, Pin, Timer

adc, pwm = ADC(26), PWM(Pin(4), freq=20000)

def cycle(t):
    y = Ctl.step(1.0, adc.read_u16() * 3.3 / 65535)  # SP, PV: the inputs in their order
    pwm.duty_u16(int(min(max(y, 0.0), 1.0) * 65535))

Timer(period=int(Ctl.cycle * 1000), callback=cycle)
```

- `Ctl.step(…)` is one cycle: it takes the inputs in the order of the model's connectors and gives the output, or a tuple of them; `Ctl.inputs` and `Ctl.outputs` list their names. Call it every `Ctl.cycle` seconds, the export's cycle time.
- `Ctl.set("pid.Kp", 2.5)` sets a parameter by its name in the model, after which the module recalibrates; `Ctl.get(name)` reads an input, output, parameter or state.
- The import starts the controller; `Ctl.startup()` starts it again.
- `Ctl.status()` holds the last call's error signals, as the C's: `0x80000000` for a call that failed, whose outputs are not to be trusted.

The module holds one controller: two of the same model are two exports under two names.

### Its test harness

`Model_test.py` checks that the module on the chip computes what the model does. It holds 100 cycles of test inputs, a sine and a step on each Real input, a Boolean one switched on and off, an Integer one counted up. With them it holds the outputs that rumoca's interpreter of the exported algorithm code gives for those inputs: the code the C is made from, computed without any compiler. Run it on the Pico, the module beside it:

```
mpremote cp Ctl.mpy :
mpremote run Ctl_test.py
```

Or make it the program of an [MCU block](microcontroller.md) whose folder holds the module. It calls the module once a cycle and compares:
- a Real output within 1e-4 of its size, as the module reckons in single precision and the interpreter in double;
- a Boolean or Integer output exactly.

It says the first deviations with their cycle, then the result and the longest step against the cycle:

```
Ctl: passed, 100 cycles as fabelica computes them (largest difference 1.6e-06)
Ctl: a step takes at most 69 us, of a cycle of 100000 us
```

A module built with other settings than the firmware's, a firmware of another version, or a step longer than the cycle shows here before the module controls anything. A step's time measured in the emulator is close to the board's, not exact. An input or output that is an array is refused: export such a model as C. The build is for the Pico 2's Arm cores with the ABI its MicroPython is built with (floats in the integer registers, `softfp`); a module built for another board needs its own `ARCH`.

## The C in a C application

The exported C is plain C99, the same in a firmware of your own as in the module. `Ctl.cmake` beside it makes it a library of a CMake project, `Ctl_lib`, a pico-sdk project's say; named after the model, it replaces none of the project's own files, and two controllers go into one folder. In the project's `CMakeLists.txt`, after `pico_sdk_init()`:

```cmake
include(ctl/Ctl.cmake)                          # in the folder the export wrote
add_executable(app main.c)
target_link_libraries(app pico_stdlib Ctl_lib)
```

And in its program, the controller called once a cycle:

```c
#include "pico/stdlib.h"
#include "Ctl.h"

int main(void) {
    static CtlState s;
    Ctl_startup(&s);
    absolute_time_t next = get_absolute_time();
    for (;;) {
        s.SP = 1.0f;
        s.PV = read_level();                    /* your input */
        Ctl_dostep(&s);
        write_valve(s.Y);                       /* your output */
        next = delayed_by_ms(next, 100);        /* the export's cycle */
        sleep_until(next);
    }
}
```

The firmware it builds (`build/app.uf2`) runs in an [MCU block](microcontroller.md) as on the board: `"firmware": "build/app.uf2"` in its `.mcu.json`.

## The Structured Text

One file `Model.st`: a FUNCTION_BLOCK `Model`, and the FUNCTIONs it calls, named after it so that two exported blocks go into one PLC project. Reals are LREAL.

- **Call it once a cycle of its cycle time**: from a cyclic task of that period.
- **Its parameters** are inputs with their defaults. Set them in the call or before it; changed while it runs, what depends on them follows. A sampled block's Ts is not among them: it is the cycle, fixed in the code.
- **Error** is 1 for a cycle that failed: a NaN in what the block keeps from cycle to cycle or in an output, an index out of range, a number beyond DINT's range (where the C gives 0 and raises its OVERFLOW signal). Its outputs are not to be trusted, and the next call starts from the state before it. A NaN the block only compares is not a failure: a comparison with it is FALSE, so a NaN from a broken sensor's input, or one worked out inside (the root of a negative number), may switch a Boolean as a low value would.
- **NanSignal** is 1 for a cycle in which a comparison or a conversion to an integer had a NaN operand, as the C raises its NAN signal there: the comparison was FALSE, the conversion 0, and the call went on. The block has this output where it compares a Real or converts one to an integer. To act on a broken sensor before the call, check its input in the PLC program (`x <> x` is TRUE for a NaN), and keep a root's or a logarithm's argument in its range in the model.
- A name ST reserves (`ON`, `STEP`) is numbered (`ON2`): the file's head lists them.
- **Its array types** have names of their own (`Model_ARRAY_LREAL_3`), each a TYPE at its head, which goes into a data type (DUT) of the PLC's project: the standard makes each anonymous `ARRAY[…] OF …` a type of its own, which a strict compiler will not pass to a function's parameter.
- **A function's array input** is a VAR_IN_OUT, given by reference: matiec's C takes no array input by value (it copies a VAR_IN_OUT in and back out instead). The function only reads it, and a result never goes into an array the call is given: that goes through a variable of its own.
- **A number beyond REAL's range** (1e±37) in a calculation is written as a number within it times a power of two, exactly: `(1.0 * EXPT(LREAL#2.0, -1022))` for LREAL's least normal number, which the MSL's PID compares its gain with, `(1.9999999999999998 * EXPT(LREAL#2.0, 1023))` for its largest, the MSL's `Modelica.Constants.inf`. matiec, the compiler of open PLC runtimes, checks each LREAL number against REAL's range, and works a product of numbers out from 15 digits; EXPT it leaves to the run. A parameter's default that large stays a number: a declaration takes no call.

Paste it into a POU of your PLC's programming environment, or import it where the environment takes Structured Text files.

## The PLCopen XML

The same function block and functions as a PLCopen XML project (TC6 2.01), the exchange format a PLC's development environment imports whole: `Model.xml`, each unit with its interface as XML and its body as Structured Text. Where the plain text asks for every unit to be made and pasted by hand, one import brings them all.

Beside the block, the file holds an example of its wiring, the program `Model_Example`:

```
ctl(SP := SP_lo + INT_TO_LREAL(SP_raw)/FullScale*(SP_hi - SP_lo),
    PV := PV_lo + INT_TO_LREAL(PV_raw)/FullScale*(PV_hi - PV_lo));
IF NOT ctl.Error THEN
    Y_raw := LREAL_TO_INT(MAX(0.0, MIN(FullScale, (ctl.Y - Y_lo)/(Y_hi - Y_lo)*FullScale)));
END_IF;
```

- Each Real input and output of the block is an analog channel's count there (`_raw`), scaled to its range `_lo` … `_hi`; Booleans and Integers go as they are.
- The outputs are held where a call failed (Error).

**`Model_notes.txt`**, written with it, lists what stays to do by hand:

1. import the file into the PLC's project;
2. the task: a cyclic task of the export's cycle that calls the program (a task belongs to the PLC's configuration, the file holds none);
3. the channels: the program's variables mapped to the PLC's inputs and outputs, each listed with what it is;
4. the ranges: each analog value's `_lo` and `_hi`, and `FullScale`, the module's count at the end of its range;
5. parameters, faults and restart: what to decide for the plant.

The device configuration is not in the file: the PLC, its fieldbus, the modules and their addresses.

[Test an exported controller on a PLC](plc-in-the-loop.md) goes through it with a model predictive controller: exported, run on a PLC, holding a tank in fabelica through the PLC's analog channels.

## How the code is generated {#how-it-is-made}

fabelica translates the diagram with rumoca into eFMI's **GALEC** algorithm code: a block with its methods Startup, Recalibrate and DoStep, no recursion, no dynamic memory, every loop bounded. The C is rumoca's own from it; the Structured Text is fabelica's, and the PLCopen XML is that Structured Text unit by unit. fabelica's tests compile the C, drive it and the diagram's run with the same inputs and compare their outputs cycle by cycle: of Fabelica's sampled blocks, and of a controller of the MSL's continuous blocks, discretized. The Structured Text of controllers, logic, a model predictive controller, a sequence and a PEA with its frame is compiled by an independent IEC 61131-3 compiler, matiec's iec2c, in each build of the repository's workflow. Its C is compiled and run too: the Structured Text of a controller, a linear model predictive controller, a sequence and a PEA's logic, driven like the diagram's run, gives the same outputs cycle by cycle (to 1e-7 and closer, as it reckons in LREAL), and a failed call is taken back as though it had not been made. So the Structured Text also runs on the PLC runtimes built on matiec.

The Structured Text holds what its code needs:
- a value that nothing reads afterwards is not computed (an array's element may be, where the array is not split);
- a copy (a connection between blocks) is read where it comes from, and a value set only to be copied on is set where it goes (a step's state straight into its value for the next cycle);
- an IF that only picks one of two values is one assignment: `c AND a` or `c OR b` for a Boolean, `SEL(c, b, a)` otherwise, where both values may be worked out without harm (no division, no index but a number);
- a number fixed for the run, such as a block's Ts, is a number in the code, not a variable, and what it decides is worked out (`TRUE AND x` is `x`);
- an array named only by numbered elements, such as a step's grants, is a variable per element;
- a function of a few statements without an error signal, such as a sequence's test of all its branches, stands where it is called, its short loops unrolled; a larger one stays a FUNCTION;
- what Startup and Recalibrate both work out, the parameters' derived values, is written once: Recalibrate runs at every call, the rest of Startup at the first;
- a failed call is taken back only where it may fail after it wrote what the next call reads before it writes it, or an output a call does not always write. Where it fails before, as on a parameter out of range, it ends there and nothing is to be taken back.

A sequence of eight steps and transitions with a parallel branch and its join gives about 125 lines.
