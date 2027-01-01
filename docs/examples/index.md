# Examples

fabelica comes with 47 examples, each a small Modelica diagram that runs as it opens, most of them of the [Fabelica library](../explanation/library.md). Here they are by theme. Each one's entry says what the plant is, what it shows, what to try, and what you should see: those numbers are the ones fabelica's own tests check, worked out by hand, so a plot that shows them is right.

**Open one in the app** from the start page: a new window (++cmd+n++) has them under **Fabelica**, by theme (click a theme to open it, or type into the filter above). It opens as an unsaved diagram; its first save asks where.

**The libraries' examples are there too:** under **Modelica** the Modelica Standard Library's, about 530 of them, and under its name each [library of yours](../how-to/modelica-libraries.md) that has a package `Examples`. They are the models in such a package that have an experiment, by the package that holds it (*Electrical.Analog › ChuaCircuit*). One opens as **Open class** opens a class: its own file, or a copy of its text where it shares a file with others. A library's circuits are there as well: the `.asc` files in a folder `Examples` of it (*lectures › HSD.EI.PLT › RC.asc*), each opened as its file; one of a library installed from GitHub is kept as downloaded, **Save As…** makes a copy of your own. Not every one of the MSL's runs in fabelica yet. Every example has its inputs at the edge of the diagram, with start values, so it runs as it is; in **Real time** you change them in the **Signals** tab, as a PLC would (see [Operate a plant by hand](../how-to/operate-by-hand.md)), and in **Design** you change a part's parameters in its properties.

**Download one** from its entry: a `.mo` file that fabelica opens as it is. It is plain Modelica: another tool reads it with the Modelica Standard Library 4.1.0 and the Fabelica library, which fabelica's source has in `src-tauri/modelica/Fabelica/package.mo`.

## Tanks and levels

Tanks filled, pumped and drained, their levels switched and controlled.

- [**Tank with pump and heater**](tanks-and-levels.md#tankwithplc) (`TankWithPlc`): a tank with its valves, pump and heater on a PLC's signals; the tutorials' plant.
- [**Transfer between two tanks**](tanks-and-levels.md#tanktransfer) (`TankTransfer`): an on/off valve, level switches, a pump and a check valve that holds while it stands.
- [**Level control loop**](tanks-and-levels.md#levelcontrol) (`LevelControl`): a PI controller on a tank's feed valve, analyzed linearly in a tutorial.
- [**Level control with feedforward**](tanks-and-levels.md#levelcontrolfeedforward) (`LevelControlFeedforward`): a set point ramp and a feedforward from a characteristic map that carries the valve.
- [**Level control over MQTT**](tanks-and-levels.md#levelcontrolmqtt) (`LevelControlMqtt`): the set point from a supervisor over MQTT, the local one as its fallback; the level and a high level alarm published.
- [**Level control and its requirements**](tanks-and-levels.md#levelcontrolrequirements) (`LevelControlRequirements`): three requirements watched in each run, two of them violated until the controller is tuned.
- [**Model predictive level control**](tanks-and-levels.md#levelmpc) (`LevelMPC`): a model predictive controller beside a PI controller; it keeps the level below its limit.
- [**Linear model predictive level control**](tanks-and-levels.md#levellinearmpc) (`LevelLinearMPC`): a LinearMPC, its model the linear analysis's, beside the nonlinear MPC.
- [**A tank for a controller on a PLC**](tanks-and-levels.md#levelmpcplant) (`LevelMPCPlant`): LevelMPC's tank with 4-20 mA signals, its MPC exported to a PLC.
- [**A tank for an APC**](tanks-and-levels.md#apctank) (`ApcTank`): a tank without a controller and an APC file beside it: an APC process holds its level.
- [**A tank that produces measured data**](tanks-and-levels.md#identtanktwin) (`IdentTankTwin`): the plant for IdentTank, its feed valve stepped, its level measured late and with noise.
- [**A tank whose parameters are estimated**](tanks-and-levels.md#identtank) (`IdentTank`): its valves' Kvs and its measurement's dead time marked to estimate, fitted to the twin's run.
- [**A laboratory rig for flow and level**](tanks-and-levels.md#levelflowrig) (`LevelFlowRig`): a gear pump with a dead zone, hysteresis and a measured curve fills a measuring tank; its drive fitted to a step test measured on such a rig.
- [**Flow control, level override**](tanks-and-levels.md#flowcontrolwithoverride) (`FlowControlWithOverride`): a level controller takes the valve over from a flow controller at the lowest level.
- [**Level of a draining tank, proven by a Lyapunov function**](tanks-and-levels.md#drainingtank) (`DrainingTank`): a tank draining through its outlet by the square root of its level, a PI controller on its pump; its level band proven for all time though the loop is not linear.
- [**Level of a draining tank at any set point, a Lyapunov function given**](tanks-and-levels.md#drainingtankanysetpoint) (`DrainingTankAnySetPoint`): the same tank with its set point anywhere from 0.3 to 0.7 m; a Lyapunov function given as a block, about the rest the set point sets, kept by every step where the one fabelica looks for is not.
- [**Level of a draining tank, a learned correction proven within its bound**](tanks-and-levels.md#learneddrainingtank) (`LearnedDrainingTank`): the same tank with a learned correction of its PI controller, trained in the Learn tab; its level band proven for all time with the weights it has, the correction a disturbance within its own bound.
- [**Level of a draining tank by a linear MPC**](tanks-and-levels.md#drainingtanklinearmpc) (`DrainingTankLinearMPC`): the same tank under a LinearMPC; its plan followed sweep by sweep by the proof, both requirements proven over its first 10 s, not for all time.

## Flow and pressure

Valves and fittings in water lines.

- [**Pressure reducing station**](flow-and-pressure.md#pressurereducingstation) (`PressureReducingStation`): a control valve from 10 bar and a safety valve that opens when it opens too far.
- [**Building water supply**](flow-and-pressure.md#buildingwatersupply) (`BuildingWaterSupply`): a self-acting pressure reducer, its pressure the lower the more is drawn.
- [**Cooling water pump and filter**](flow-and-pressure.md#coolingwaterloop) (`CoolingWaterLoop`): a filter that clogs, its alarm and backwash, a check valve behind the pump.
- [**Flow measuring run**](flow-and-pressure.md#flowmeasuringrun) (`FlowMeasuringRun`): an orifice's differential pressure against the flow, and a tank that measures it too.
- [**Ratio control of two streams**](flow-and-pressure.md#ratiocontrol) (`RatioControl`): one stream follows another, its valve's characteristic made linear.

## Heat and temperature

Water heated, cooled and mixed.

- [**Product cooler**](heat-and-temperature.md#productcooler) (`ProductCooler`): a heat exchanger between two nets, its cooling water set by a valve.
- [**Oil cooler with sand separator**](heat-and-temperature.md#oilcooler) (`OilCooler`): a plate heat exchanger on thermal oil, worked out by its transfer units.
- [**Tempered water station**](heat-and-temperature.md#temperedwaterstation) (`TemperedWaterStation`): a three-way mixing valve, a trim heater and a line to the consumer.
- [**Split-range temperature control**](heat-and-temperature.md#splitrangetemperature) (`SplitRangeTemperature`): one controller on a hot and a cold water valve.
- [**Two-point control with dead time**](heat-and-temperature.md#twopointtemperature) (`TwoPointTemperature`): a switching controller that swings wider than its band.
- [**Warm and cold water through a pipe, in colour**](heat-and-temperature.md#pipetemperature) (`PipeTemperature`): a pipe of cells, each drawn in the 3D view in its temperature's colour: slugs of warm water move along, smear out and cool.

## Heat losses and buildings

Heat that leaves, and heat that takes its time.

- [**Hot water storage overnight**](heat-losses-and-buildings.md#hotwaterstorage) (`HotWaterStorage`): a tank losing its heat through its wall and insulation.
- [**Room heating by a heating curve**](heat-losses-and-buildings.md#roomheating) (`RoomHeating`): a radiator in a mixing loop, its flow temperature from the outside temperature.
- [**District heating line**](heat-losses-and-buildings.md#districtheatingline) (`DistrictHeatingLine`): a loop across 300 m of line, measured at the consumer or at the plant.
- [**Hybrid heating of a house**](heat-losses-and-buildings.md#hybridheating) (`HybridHeating`): a CHP unit, an air-to-water heat pump and a log stove on four buffer tanks, the house on its heating curve.
- [**Room temperature control, proven for all time**](heat-losses-and-buildings.md#roomtemperaturecontrol) (`RoomTemperatureControl`): a radiator's PI loop proven stable, its room and heater bounded for every set point and outside temperature in their ranges.

## Steam, gas and refrigeration

Media that change their phase, or are gases.

- [**Steam boiler**](steam-gas-and-refrigeration.md#steamboiler) (`SteamBoiler`): water and steam after IF97, a burner, and no controllers yet.
- [**Gas turbine set**](steam-gas-and-refrigeration.md#gasturbine) (`GasTurbine`): compressor, combustion chamber and turbine on air and methane.
- [**Heat pump with R134a**](steam-gas-and-refrigeration.md#heatpump) (`HeatPump`): a refrigeration cycle, its superheat set by the expansion valve.
- [**Air-to-water heat pump with R410A**](steam-gas-and-refrigeration.md#airsourceheatpump) (`AirSourceHeatPump`): moist outdoor air as the source, laid out after a nameplate, its superheat controlled.

## Mixtures and reactions

The liquid mixture of A, B, C, D and I.

- [**Semi-batch reactor**](mixtures-and-reactions.md#semibatchreactor) (`SemiBatchReactor`): A dosed into B, reacting to C, heated, then drained, by pulses.
- [**Distillation column**](mixtures-and-reactions.md#distillationcolumn) (`DistillationColumn`): a feed of A and B split into distillate and bottoms.

## Sequences and interlocks

Protection and sequences beside the plant.

- [**Pump dry-run protection**](sequences-and-interlocks.md#pumpdryrunprotection) (`PumpDryRunProtection`): a low level trips the pump and holds it off until acknowledged.
- [**Two-out-of-three heater trip**](sequences-and-interlocks.md#heatertrip2oo3) (`HeaterTrip2oo3`): three temperature switches voted, a discrepancy reported.
- [**Three pumps, two on duty**](sequences-and-interlocks.md#dutystandbypumps) (`DutyStandbyPumps`): duty and standby by run hours, a pump not ready replaced at once; its rules as requirements.
- [**Batch by a step chain**](sequences-and-interlocks.md#batchsequence) (`BatchSequence`): fill, heat, hold and drain as a sequence of steps.
- [**Batch by a sequence with branches**](sequences-and-interlocks.md#batchbranches) (`BatchBranches`): an SFC of steps and transitions, a fault branch beside the fill, heating and a dwell in parallel; exported to a PLC as it runs.
- [**Batch with a superstate and an emergency stop**](sequences-and-interlocks.md#batchabort) (`BatchAbort`): the same batch as one superstate, aborted from any of its steps by an emergency stop, acknowledged and started again.
- [**Filtration station with backwash**](sequences-and-interlocks.md#filtrationstation) (`FiltrationStation`): a training plant's filter, its cake knocked off by compressed air under a pressure controller, run by two step chains.
- [**Loading a bin with bulk solids**](sequences-and-interlocks.md#binloading) (`BinLoading`): a screw feeder and a belt into a bin, interlocked in the order of the flow, with requirements on the control and on the plant.
- [**Traffic in a tunnel bore**](sequences-and-interlocks.md#tunneltraffic) (`TunnelTraffic`): vehicles counted at two loops, the portal light, the speed limit and the jet fans set by their number; the CO in the bore's air as a requirement.
- [**A press with a two-hand control**](sequences-and-interlocks.md#twohandpress) (`TwoHandPress`): the ram driven down only by both hands within 0.5 s and the foot switch; its rules watched by observers of their own, proven for all time.
- [**A car park with one barrier and two loops**](sequences-and-interlocks.md#carpark) (`CarPark`): cars told coming from going by the loop they reach first, counted, the barrier never down on a car; proven for all time, every car free.
- [**The car park as a sequence**](sequences-and-interlocks.md#carparksequence) (`CarParkSequence`): the same car park, its PLC a sequence of steps and transitions; proven for all time, every car free, exactly one step always active.

## Measurement chains

Between a measured value and its controller.

- [**Thermowell and 4-20 mA loop**](measurement-chains.md#temperaturetransmitter) (`TemperatureTransmitter`): a sensor's lag, a transmitter's faults, a controller that holds.
- [**Noisy level, filtered**](measurement-chains.md#levelcontrolnoisy) (`LevelControlNoisy`): noise on a level, and a filter in the PLC.
- [**Noisy level, filtered by a circuit**](measurement-chains.md#levelcontrolanalogfilter) (`LevelControlAnalogFilter`): the filter an op-amp circuit on the transmitter's line, run by ngspice with the plant (a SPICE block).
- [**A tank's sensor and valve as IO-Link devices**](measurement-chains.md#iolinktank) (`IOLinkTank`): its level and temperature to a PLC through an IO-Link sensor of a simulated master, the PLC's set point to an IO-Link valve.

## Mechanics

Bodies moved by a drive.

- [**Inverted pendulum on a cart**](mechanics.md#invertedpendulum) (`InvertedPendulum`): a MultiBody pendulum swung up by its energy, caught by a state feedback and held upright by a LinearMPC.

## Stations in 3D

Handling parts in a station, watched in the 3D view.

- [**Pick and place by a step chain**](stations-in-3d.md#pickandplace) (`PickAndPlace`): a swivel arm with a cylinder and a gripper between two conveyors, run by a step chain.
- [**An indexing station: a rotary table on a linear axis**](stations-in-3d.md#indexingstation) (`IndexingStation`): a servo axis carries a rotary table out and back, the table turns between, run by a step chain.
- [**A workpiece line: source, belt, light barrier, bin**](stations-in-3d.md#workpieceline) (`WorkpieceLine`): material flow, workpieces as rigid bodies (Rapier) carried by a belt past a light barrier into a bin.
- [**A sorting line: a station, two kinds, a pusher**](stations-in-3d.md#sortingline) (`SortingLine`): material flow with a processing station (its queue, its utilization), workpieces of two kinds at random, and a cylinder that pushes one kind off the belt.
- [**Two stations and a buffer: blocked, starved, the throughput**](stations-in-3d.md#bufferline) (`BufferLine`): a flow line of two stations of random times and a buffer of a capacity between them, the classic of the material flow: how the buffer's size sets the throughput; and the workers the stations share.
- [**Two lines merged onto one belt by turns: stoppers and the model's logic**](stations-in-3d.md#mergingline) (`MergingLine`): a junction of two belts, a stopper on each before it, and the model's own logic that lets one go at a time, by turns where both wait: the junction's capacity, queues, a gap too short.
- [**Bottles filled on a belt: a workpiece class and a filler**](stations-in-3d.md#bottlefilling) (`BottleFilling`): material flow with bottles, a class of workpieces with its own look, filled by a filler while the model's valve runs, half of them half full.
- [**Bottles dosed by the lab rig as an FMU**](stations-in-3d.md#labrigfilling) (`LabRigFilling`): the laboratory rig exported as an FMU and placed as a block, its pump dosing each bottle; how long a bottle stands at the filler comes from the rig's model.
- [**Bottles through a star wheel on a rotary indexing table**](stations-in-3d.md#starwheeltransfer) (`StarWheelTransfer`): bottles pushed into the pockets of a star wheel on an indexing table, carried round by it along a guide and pulled out by the outfeed belt; the table turns a pocket on once the next bottle waits.
- [**Bottles from a belt off the wheel's axis: a lead-in**](stations-in-3d.md#starwheelentry) (`StarWheelEntry`): Fab21 bottles in a channel on a belt that runs past a star wheel 100 mm off its axis; a lead-in pushes each over into the pocket waiting, the wheel turns them on over a dead plate inside a guide ring.
- [**A filling turntable: fill, inspect, tag, reject**](stations-in-3d.md#fillingturntable) (`FillingTurntable`): bottles filled in their star wheel pockets, a proximity sensor, a camera and RFID heads, the bad ones pushed off the outfeed by a cylinder.
- [**A capping turntable: a gripper sets caps on the bottles**](stations-in-3d.md#cappingturntable) (`CappingTurntable`): the filling turntable with a capper, a gripper on a swivel arm taking caps from a magazine and setting them on the bottles, which then ride with their caps as one.
- [**The bottling station B1 of the model factory**](stations-in-3d.md#b1station) (`B1Station`): the Fab21 model factory's bottling station B1, put together from the library's Handling parts as its CAD data has them; bottles filled, capped, screwed and inspected at the stations of a rotary indexing table.
- [**A mobile robot carries workpieces between stations**](stations-in-3d.md#mobilerobottransfer) (`MobileRobotTransfer`): a mobile robot with a belt on top docks at one station's belt end, takes a workpiece on, drives across to another station's belt and gives it off.

## Process equipment assemblies

A plant as a process equipment assembly (PEA) after VDI/VDE/NAMUR 2658, its services run by a process orchestration layer.

- [**A dosing tank as a process equipment assembly**](pea.md#dosingpea) (`DosingPEA`): the services Filling and Draining with their procedures, parameters and values, a recipe scripted in their inputs.
- [**A dosing tank with its recipe**](pea.md#dosingrecipe) (`DosingRecipe`): DosingPEA with a recipe in its diagram, ServiceSteps that fill and drain in the POL's place, exported as BatchML.
- [**Valves, a pump and an agitator as active elements**](pea.md#stirredtankpea) (`StirredTankPEA`): on/off valves and drives of sheet 3, their Interlock, Permit and Protect, a reset, and a valve whose monitoring finds it too slow.
- [**A level control loop of a PEA**](pea.md#levellooppea) (`LevelLoopPEA`): a PIDCtrl on an analog valve, its set point, manual mode and integral time set by the POL.
- [**A filling station: operation elements set by the POL**](pea.md#fillingstationpea) (`FillingStationPEA`): a tank filled and drained in batches, its release, fill level, product, number of batches and drain as operation elements, the batches counted in a DIntMon.
- [**A transfer to receiving PEAs: the service level**](pea.md#transferpea) (`TransferPEA`): a service pumping to one of two receivers, their level, readiness and route given by the POL as process values in, a parameter applied service-wide, a report value frozen, Completing held until the valves are closed.

## Microcontrollers

A Raspberry Pi Pico 2 running MicroPython in the diagram, its circuit of the library's Electronics.

- [**A LED dimmed by a knob, switched by a button**](microcontrollers.md#picoleddimmer) (`PicoLedDimmer`): an ADC, a digital input with its pull-up, a LED dimmed by PWM.
- [**The LED dimmer in C: a pico-sdk firmware, printf over USB, a debugger**](microcontrollers.md#picoleddimmerc) (`PicoLedDimmerC`): the same circuit with a C firmware, its printf in the Log, debugged from VS Code over GDB.
- [**A web page on a Pico 2 W: the knob's value, the LED switched from the browser**](microcontrollers.md#picowebserver) (`PicoWebServer`): a web server on the chip, reached from this computer's browser by a forwarded port.
- [**Hot water: two-point control by relay and PT1000**](microcontrollers.md#picohotwater) (`PicoHotWater`): a PT1000 in a divider, its resolution at the ADC, a heater on a relay.
- [**Level control: PWM pump and pressure sensor**](microcontrollers.md#picolevelcontrol) (`PicoLevelControl`): a PI controller in MicroPython, a pump on a MOSFET stage, the level from a pressure.
- [**Room temperature: a servo on the radiator's valve**](microcontrollers.md#picoroomtemperature) (`PicoRoomTemperature`): a servo as a drive, an NTC, a 4-20 mA signal, a feedforward.
- [**A bouncing push button: edges, interrupts, debouncing**](microcontrollers.md#picobounce) (`PicoBounce`): a contact's bounces as electrical parts, each an edge at an interrupt, a model step of 5 µs.
- [**PWM into an RC low pass: ripple and frequency**](microcontrollers.md#picopwmrc) (`PicoPwmRc`): an output pin as an electrical source, its PWM's edges, the ripple against the time constant.
- [**Solenoid valves on 24 V: the freewheeling diode**](microcontrollers.md#picosolenoid) (`PicoSolenoid`): 24-V outputs and inputs, a PNP sensor, a coil switched off into a clamp or a diode.
- [**Pull resistors: internal, on the board, and missing**](microcontrollers.md#picopull) (`PicoPull`): `Pin.PULL_UP` and `Pin.PULL_DOWN` as the program sets them, a floating pin picking up the mains.
- [**Two outputs on one line: open drain**](microcontrollers.md#picoopendrain) (`PicoOpenDrain`): `Pin.OPEN_DRAIN`, a pull-up on the board, a wired AND as on an I2C line.
- [**Latency and jitter of a pin interrupt: a logic analyzer**](microcontrollers.md#picolatency) (`PicoLatency`): a hard and a soft interrupt routine, the garbage collector, the pins recorded as a VCD for PulseView.
- [**A stepper motor at STEP and DIR: each pulse counted, steps lost**](microcontrollers.md#picostepper) (`PicoStepper`): a stepper and its driver at two pins of a Pico 2, every pulse counted to the nanosecond: a turn at 400 steps a second, one at 2000 without a ramp that loses its steps, one with a ramp that does not.
- [**An ultrasonic distance sensor: trigger, echo, a gauge**](microcontrollers.md#picoultrasonic) (`PicoUltrasonic`): a pulse at Trig, the echo's length measured by the program to the microsecond, the distance shown on a servo; the model steps every 10 µs, the echo's resolution.
- [**Sensors on I2C and SPI: two buses, two drivers, a plausibility check**](microcontrollers.md#picobussensors) (`PicoBusSensors`): a BMP280 on I2C and a PT1000 through a MAX31865 on SPI, read by drivers beside the program, both in a room a PI controller heats; where they disagree, the heater goes off.
- [**A pendulum's angle on an OLED: accelerometer, gyroscope, a complementary filter**](microcontrollers.md#picopendulumdisplay) (`PicoPendulumDisplay`): an MPU6050 at a pendulum's tip and an SSD1306 OLED on two I2C buses; the accelerometer's angle wrong while it swings, a complementary filter's right.
- [**A greenhouse monitor: 1-Wire, a DHT22, a character LCD and a LED bar**](microcontrollers.md#picogreenhouse) (`PicoGreenhouse`): a DS18B20 probe and a DHT22 read with MicroPython's own modules, shown on an LCD1602 and as a bar of WS2812 LEDs.
- [**A seven-segment digit: a countdown and a dimmed decimal point**](microcontrollers.md#picosevensegment) (`PicoSevenSegment`): a common-cathode digit at eight pins counting down; its decimal point a PWM, as bright as its duty.
