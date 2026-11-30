# Test an exported controller on a PLC

A controller designed in fabelica can run on the PLC as [exported code](export-code.md), while its plant stays in fabelica, coupled to the PLC's inputs and outputs. The PLC's program then meets the simulated plant before it meets the real one: its virtual commissioning. This page goes through it with the model predictive controller of [LevelMPC](../examples/tanks-and-levels.md#levelmpc): exported as Structured Text, run on a soft PLC, it holds the level of a tank in fabelica through an analog input and an analog output module of a [PROFINET station of pn-device-sim](profinet.md).

## What it needs

- **fabelica** and **pn-device-sim** on the PC. The station has an analog input module of 4-20 mA channels and an analog output module of 4-20 mA channels.
- **A PLC** with a PROFINET IO controller, programmable in IEC 61131-3 Structured Text. A soft PLC on the same PC (in a virtual machine) will do. Its project has the station as an IO device, with the same modules in the same slots.

## Split the plant and its controller

The controller becomes a diagram of its own, which is exported: three connectors and LevelMPC's model predictive controller, `TankController.mo` ([Create subsystem](export-code.md#what-is-exported) makes such a diagram from a selection).

```modelica
model TankController "The tank's model predictive level controller alone: what goes onto the PLC"
  Fabelica.Interfaces.RealInput SP "Level set point in m";
  Fabelica.Interfaces.RealInput PV "Level in m";
  Fabelica.Interfaces.RealOutput Y "Feed valve position in %";
  Fabelica.Automation.Predictive.MPC mpc(YMax = 1.75) "Model predictive level controller";
equation
  connect(SP, mpc.SP);
  connect(PV, mpc.PV);
  connect(mpc.Y, Y);
end TankController;
```

The plant keeps its signals as the PLC's channels carry them. The example [LevelMPCPlant](../examples/tanks-and-levels.md#levelmpcplant) is LevelMPC's tank with a test of ten minutes, the set point stepped and the outlet opened, and three signals of 4-20 mA:

| Signal | What it is | In the diagram |
|---|---|---|
| `LT201_MA` | the level, 0 to 2 m | a [Transmitter](measurement-chains.md) |
| `SP201_MA` | the test's set point, 0 to 2 m | a Transmitter (in a plant the operator sets it at the PLC) |
| `V201_MA` | the feed valve's position, closed to open | a RatioStation, Y = 6.25·U − 25 in % |

## Export the controller

Open TankController and choose **File > Export Code as Structured Text…**, at the cycle of the controller, 2 s (its Ts). The file holds the function block `TankController`, with the inputs `SP` and `PV`, the output `Y` and its parameters as inputs with their defaults, and the functions it calls.

## Write the PLC's program

Add the file's functions and function block to the PLC's application. A program converts the analog values, calls the block and writes its output; a cyclic task of 2 s, the export's cycle, calls the program:

```
PROGRAM NmLoop
VAR
    LT201 AT %IW4 : INT;  (* analog input, channel 0, 4-20 mA: the level, 0..2 m *)
    SP201 AT %IW6 : INT;  (* analog input, channel 2, 4-20 mA: the set point, 0..2 m *)
    V201 AT %QW2 : INT;   (* analog output, channel 1, 4-20 mA: the feed valve, 0..100 % *)
    lic201 : TankController;  (* the controller fabelica exported, called every 2 s *)
    level : LREAL;
    setpoint : LREAL;
END_VAR
(* the station's data: a set point of 0 is none (the test never sets 0): before the run, or the
   station's connection lost for a cycle; then the controller is not called and its output holds *)
IF SP201 > 0 THEN
    level := INT_TO_LREAL(LT201) / 27648.0 * 2.0;
    setpoint := INT_TO_LREAL(SP201) / 27648.0 * 2.0;
    lic201(SP := setpoint, PV := level);
    IF NOT lic201.Error THEN
        V201 := LREAL_TO_INT(LIMIT(0.0, lic201.Y, 100.0) / 100.0 * 27648.0);
    END_IF
END_IF
```

- **The addresses** are those your project gives the modules' channels.
- **27648** is the full scale of these modules' values: 0 at 4 mA, 27648 at 20 mA. Another module's may be another number; the station's page shows each channel's.
- **The controller runs on the station's data only.** Before the run, and for a cycle when the station's connection is lost and set up again, the inputs read 0: called then, the controller would take a level of 0 m and open the valve for that cycle. Here the set point tells (the test never sets 0); a plant's program asks the PLC for the station's state instead.
- **Its Error** holds the output: a cycle that failed gives no output to trust.

**As PLCopen XML**, the export saves most of this: choose **File > Export Code as PLCopen XML…** instead, and import the file into the PLC's project. The function block and its functions come in at once, and with them a program like the one above, `TankController_Example` ([The PLCopen XML](export-code.md#the-plcopen-xml)). What stays to do is in the notes written beside it: make the task of 2 s, give the program's `_raw` variables their addresses, set the ranges (0 to 2 for the level and the set point, 0 to 100 for the valve), and call the block on the station's data only.

Download the program and start the PLC (a cold start). It reads 4 mA on every input and waits.

## Couple fabelica to the station

Open LevelMPCPlant, choose **Real time** and [couple it over PROFINET](profinet.md#give-the-signals-their-channels), each signal to its channel (the station here `rio-1`):

| Signal | Channel | The PLC's |
|---|---|---|
| `LT201_MA` | `rio-1/3.1.in.0` | analog input, channel 0 |
| `SP201_MA` | `rio-1/3.1.in.2` | analog input, channel 2 |
| `V201_MA` | `rio-1/4.1.out.1` | analog output, channel 1 |

The channels' ranges, 4-20 mA, are the PLC's: its project's module parameters, which the station takes when the PLC connects. fabelica writes and reads milliamperes.

## Run it

Run at a pacing of 1×: the PLC's clock is the wall's, and the plant must keep its time. The set point reaches the PLC, the controller starts, and the PLC's analog output moves the feed valve.

![LevelMPCPlant after its ten minutes in Real time, coupled over PROFINET: the plot in mA of the level LT201_MA, the set point SP201_MA and the feed valve V201_MA, which the PLC's controller writes; the diagram with the tank, its transmitters and the valve's positioner input](../img/plc-in-the-loop/1-run.png)

On the step to 1.7 m the PLC opens the feed valve fully, eases it as the level comes near and holds the level below the limit of 1.75 m; when the outlet opens it opens the feed valve further, and on the step down it closes it until the level is near 1.2 m. The same test with the controller in fabelica (LevelMPC's, in a diagram of the tank without the PLC) gives:

| | On the PLC | In fabelica |
|---|---|---|
| highest level | 1.6998 m | 1.6998 m |
| within 2 cm of 1.7 m from | 210 s | 209 s |
| feed valve at 180 s, 300 s, 420 s | 33.7 %, 15.0 %, 25.9 % | 33.1 %, 14.9 %, 26.0 % |
| level at 700 s | 1.214 m | 1.215 m |

The level differs by 2 mm at most: the PLC's cycles are not those of fabelica's run (its task started earlier, its 2 s fall anywhere in fabelica's), the values pass the bus as 16-bit numbers, and the coupling adds its 50 ms. The controller is the same.

## What to look at

- **The scaling, three times alike**: the transmitter's range in the diagram, the conversion in the PLC's program, the module's range in its parameters. A wrong one shows as a level held at the wrong height.
- **The cycle**: the PLC's task runs at the cycle the code was exported for. At another, the controller's prediction and its moves are off by that factor.
- **Its start**: a controller that holds a state (an estimate, an integral) is started with the plant, or it starts from what idle inputs read. Between two runs, set the station's inputs back to 4 mA in its page (fabelica leaves them at their last values when it stops) and start the PLC cold.
- **Real time only**: with a PLC in the loop the plant cannot run faster than the PLC's clock.
- **A soft PLC in a virtual machine** sends its cycles unevenly, the more so while the virtual machine is not in front, and the station ends the connection when they stay away longer than its data hold time. The station's page says how often and what helps. Here 16 ms a cycle and a watchdog of 3 cycles (48 ms) lost the connection now and then; 32 ms and 10 cycles (320 ms), plenty for a task of 2 s, did not.
