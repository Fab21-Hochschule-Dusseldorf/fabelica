# The Fabelica library

The **Fabelica library** is fabelica's own Modelica library: the plant's pipes, valves, pumps, tanks, indicators, heat exchangers, reactors and columns, its heat, and the drives, controllers and interlocks that run it. It is made for virtual commissioning, where a model of the plant stands in for the real one while the PLC program is tested against it. Its aim is therefore not dynamic process simulation for designing plants, but physically plausible values in pipe networks, simple to parametrize and stable in edge cases.

The library is built on Modelica.Fluid and Modelica.Media of the Modelica Standard Library and simulated by rumoca. Its components have the connectors, parameters and units of plant engineering. Underneath, the equations are Modelica, readable as text, and the parts connect to the Standard Library's own.

The library is bundled with fabelica and read only. It is generated: `scripts/library.py` writes `src-tauri/modelica/Fabelica/package.mo`. A copy of it in a library folder takes its place. This page is its overview: its fields, its conventions, and how it is built. The [reference](../reference/library.md) lists every part with its connectors and parameters, and the [examples](../examples/index.md) show the parts at work in small plants.

## Its six fields

A part's full name runs through its field and package: `Fabelica.Process.Valves.ControlValve`, `Fabelica.Thermal.Room`, `Fabelica.Automation.Control.PIDController`, `Fabelica.Handling.Cylinder`. In the Component Library the fields are the groups of the tree.

| Field | What is in it | How-to guides |
|---|---|---|
| [Process](../reference/library.md#processnet) | the plant: Net (NetMedium, PressureBoundary, FlowBoundary), Fittings, Valves, Pumps, Vessels, Measurements, HeatExchangers, Combustion, Separators, Reactors, Refrigeration | [Place components](../how-to/place-components.md), [Connect parts and set the medium](../how-to/connect-and-media.md), [Use check valves, pressure reducers and filters](../how-to/fittings.md), [Simulate mixtures and reactions](../how-to/mixtures-and-reactions.md) |
| [Thermal](../reference/library.md#thermal) | heat losses and delays: HeatLoss, WallCapacity, Radiator, Room, CombustionChamber; a house's heat sources: BufferTank, CombinedHeatPower, WoodStove, HeatPump | [Model heat losses, walls, radiators and rooms](../how-to/heat-and-buildings.md) |
| [Automation](../reference/library.md#automationdrives) | what runs the plant: Drives, Control, Logic, Instrumentation; Sampled, the control and logic blocks as a PLC runs them; Predictive, model predictive control; MTP, a process equipment assembly's services, parameters and indicators (VDI/VDE/NAMUR 2658) | [Build a control loop](../how-to/controllers.md), [Build interlocks and sequences](../how-to/interlocks-and-sequences.md), [Build a measurement chain](../how-to/measurement-chains.md), [Make a plant a process equipment assembly](../how-to/mtp.md) |
| [Handling](../reference/library.md#handling) | a station's moving parts in 3D: Conveyor, Cylinder, Swivel, Gripper, LinearAxis, RotaryTable; kinematic, on Modelica.Mechanics.MultiBody, each drawn from an OpenSCAD file of the library with its parameters | [Stations in 3D](../examples/stations-in-3d.md) |
| [Media](../reference/library.md#media) | media of the library's own: LiquidMixture, ThermalOil, R134a, R410A | [Connect parts and set the medium](../how-to/connect-and-media.md#give-a-fluid-net-its-medium), [Simulate mixtures and reactions](../how-to/mixtures-and-reactions.md) |
| [Interfaces](../reference/library.md#interfaces) | signal connectors: RealInput, RealOutput, BooleanInput, BooleanOutput, IntegerOutput, and the measuring point's MeasureOut and MeasureIn | [Couple to a PLC over OPC UA](../how-to/opc-ua.md), [Operate a plant by hand](../how-to/operate-by-hand.md) |

### Process

- **System.** A net's boundaries, PressureBoundary and FlowBoundary, and its NetMedium (see [Media and nets](#media-and-nets)).
- **Fittings.** Pipe, LongPipe (a liquid line that holds its contents: its transport time and its heat loss), Joint, Orifice, Nozzle and Filter.
- **Valves.** Valve and ControlValve, AngleValve, StopValve, SafetyValve, ThreeWayValve, and two that act by themselves: CheckValve (flow from A to B only, above its OpeningPressure; behind a pump it holds what gravity would push through it while it stands) and PressureReducer (a self-acting pressure reducing valve: its outlet at SetPressure, within its ProportionalBand). Their opening, and a Filter's dirt, follow what they feel without switching, so they do not chatter.
- **Pumps.** Pump, Compressor and Turbine, and the Shaft of a machine set (what drives it, what it drives and its inertia set its speed).
- **Tanks.** StorageTank and SteamDrum, and what goes on a tank: HeatingJacket, ElectricJacket, Agitator. A tank's ports sit on its wall at the heights its PortHeights gives; above the level a port only takes in. It takes in at the tank's gas pressure, whatever the height of the line to it: two such ports at one node with a valve's outlet share what the valve lets through, though in the plant the higher line would get none. So each line gets a port of its own, as the overflow of [LevelFlowRig](../examples/tanks-and-levels.md#levelflowrig) does; **Check** warns of such a node.
- **Measurements.** A MeasuringPoint in a line, and the level, pressure, temperature and flow indicators. An indicator reads a measuring point and gives PV in its unit of measure, chosen from a list (bar, mbar, Pa, psi …; °C, °F, K; m, mm, ft, in, %; kg/s … m³/h …), and switches Above and Below above and below its switching values.
- **HeatExchangers, Burner, Separators, Reactors, Refrigeration.** PlateHeatExchanger, HeatExchanger and ElectricHeater; the Burner; the Separator and the Column; the StirredTankReactor; and a refrigeration cycle's Evaporator, Condenser, Compressor and its superheat and subcooling indicators.

### Thermal

What gives heat its losses and delays: HeatLoss (UA in W/K to the surroundings at TAmbient), WallCapacity (a vessel's wall between a jacket and the contents), Radiator (a heating body in a water line, its heat output after EN 442 on its water, in cells), Room (a lumped room or building zone: its heat capacity, its loss to the outside, its temperature as T and as a measuring point) and CombustionChamber (a gas line heated by a burner's Q). A house's heat sources: BufferTank (a stratified buffer, its water in layers), CombinedHeatPower (an engine and its generator, its load ramped), WoodStove (a water-heated stove, its fire and embers) and HeatPump (air to water, its heat and power from the datasheet's map). Heat goes as Q in kW to a part's Q; HeatLoss and WallCapacity pass heat on through their Q_In, so that a heater and a loss reach one tank. A long line is a LongPipe in Process.Fittings: its water in cells, what enters it arrives at its outlet the transport time later, and it loses heat to TAmbient on the way.

### Automation

- **Drives.** A valve's or a pump's drive is a part of its own, apart from the valve or pump: ValveDrive, ValveDriveOpenClose, ValveDrivePulse and ValvePositioner for valves, PumpDrive and PumpDrivePulse for pumps. A drive is what the PLC sees (commands in; limit switches and feedbacks out), and its output Y goes to a valve's Position or a pump's Speed.
- **Control.** What a control loop is built of: PIDController and TwoPointController, SplitRange, Selector, RatioStation, LeadLag, DeadTime, SetpointRamp, and the tables LookupTable1D and LookupTable2D. They are thin blocks on the Standard Library's (`OnOffController`, `FirstOrder`, `FixedDelay`, `SlewRateLimiter`) or a few equations of their own.
- **Logic.** Interlocks and sequences, Boolean signals in and out: LimitSwitch (above and below its limits, with a hysteresis), Latch (set and reset; ResetPriority says which wins), OnDelay and OffDelay, Voter2oo3 (two out of three, and a discrepancy), EdgeDetector (pulses for a pulse drive) and StepChain (a sequence of steps and their transitions; Step its number, Active[i] each step). They are a few equations each, latched by `pre()`.
- **Sequence.** Sequences drawn step by step as a StateGraph or an SFC is: InitialStep and Step, Transition (its condition an expression) and TransitionWithSignal; a step with several transitions out chooses between them (the first port first), a transition into several steps starts parallel branches, one out of several joins them. Each block runs every Ts as a PLC's cycle runs it, a step's Active the step as the cycle starts, so that the simulation and the exported code run alike; the Check tests the sequence's net.
- **Instrumentation.** What lies between a measured value and the controller: SensorLag (a sensor's lag, of the first or the second order: a thermowell), Transmitter (4–20 mA with NAMUR NE 43's fault signals: a wire break, a short circuit; Fault, and Y held or at an end of the range), Noise (band-limited, repeatable by its Seed) and Quantizer (an analog input's bits and cycle).
- **Sampled.** The control and logic blocks as a PLC's cyclic task runs them, each with its continuous twin's parameters and connectors and a cycle Ts: integrals and lags a step a cycle, times counted in cycles. Export swaps the continuous blocks for them ([Export a controller as code](../how-to/export-code.md#the-sampled-blocks)).
- **Predictive.** Model predictive control: MPC, its model the plant's own as a function, and LinearMPC, a linear model around an operating point that the linear analysis makes at a button ([Use a model predictive controller](../how-to/model-predictive-control.md)).

### Media and Interfaces

**Media** holds the media the Standard Library lacks: LiquidMixture (the components A, B, C, D and I, see [Mixtures](#mixtures)), ThermalOil and the refrigerants R134a and R410A. Water, steam, air and the other gases are the Standard Library's. **Interfaces** holds the signal connectors: a diagram's inputs and outputs, which are also its signals for a PLC, and the connectors between parts.

## Its conventions

- **Plant units.** bar, °C, %, m³/h, mm, kW, kg/s, s: values from a data sheet go in as they are, and the parts convert to SI inside. A pressure is absolute, the ambient 1 bar; where a part takes a pressure difference instead, its description says so (a CheckValve's or a SafetyValve's OpeningPressure, from A to B).
- **Signals.** Analog signals are `Fabelica.Interfaces.RealInput` and `RealOutput`, binary ones `BooleanInput` and `BooleanOutput`, a step number `IntegerOutput`. A controller's set point and process value are in the measured unit, its output in %, to a valve's Position, a positioner's Value or a pump's Speed. An input left open takes its preset, or the value set in its properties. The diagram's own inputs and outputs at its top level are what a PLC writes and reads over [OPC UA](../how-to/opc-ua.md).
- **Connectors.** A and B at a line's ends, `N[i]` for a tank's ports and `M[i]` for its measuring points, Position for a valve, Speed for a pump, Measure, PV, Above and Below for an indicator, Q for heat in kW.
- **A net's medium.** Each fluid net has one medium, set by a NetMedium placed anywhere in it; fabelica writes it into every part of the net (see [Media and nets](#media-and-nets)). A heat exchanger's two sides are two nets.
- **Previews.** Each main part has a preview, `Fabelica.Previews.<Name>`: a short experiment the Component Library runs and draws when the part is chosen (a valve's opening characteristic, a pump's curve, a controller's step response). A library of your own can have them too: [Give your classes preview curves](../how-to/modelica-libraries.md#give-your-classes-preview-curves).
- **Symbols.** The icons follow DIN EN ISO 10628-2 for equipment and DIN EN 62424 for PCE tasks, drawn for fabelica, and in Real time they show their state: a valve's opening, a pump running, a tank's level.
- **Parameters.** Kvs, Kv0, Characteristic, ShutoffPressure, NominalPressure, NominalMassFlow, NumberOfPorts, PortHeights, LevelStart and the others: named as on a data sheet, each with its unit and description.

## The examples by theme

Every part of the plant and its control is at work in at least one of the [examples](../examples/index.md), small plants that run as they open (the sampled blocks are what [code export](../how-to/export-code.md) makes of the control and logic blocks):

- [Tanks and levels](../examples/tanks-and-levels.md): tanks with pumps and valves, level switches, level loops with a feedforward and an override, model predictive control and a tank for a controller on a PLC.
- [Flow and pressure](../examples/flow-and-pressure.md): pressure reducers, a safety valve, a check valve and a filter, an orifice, a ratio control.
- [Heat and temperature](../examples/heat-and-temperature.md): heat exchangers, a mixing valve and a heater, split-range and two-point temperature control.
- [Heat losses and buildings](../examples/heat-losses-and-buildings.md): a storage tank's loss, a room by a heating curve, a district heating line, a house's hybrid heating.
- [Steam, gas and refrigeration](../examples/steam-gas-and-refrigeration.md): a steam boiler, a gas turbine set, heat pumps with R134a and with R410A.
- [Mixtures and reactions](../examples/mixtures-and-reactions.md): a semi-batch reactor and a distillation column.
- [Sequences and interlocks](../examples/sequences-and-interlocks.md): a dry-run protection, a two-out-of-three trip, a batch by a step chain.
- [Measurement chains](../examples/measurement-chains.md): a thermowell and a transmitter's faults, a noisy level filtered.

Each part's entry in the [reference](../reference/library.md) names the examples that use it.

## How a part is built

Inside, each component holds the Standard Library component it corresponds to: a PressureBoundary a `Boundary_pT`, a FlowBoundary a `MassFlowSource_h`, a Pipe a `StaticPipe` (a LongPipe a Pipe and its water in cells), a tank a vessel after Modelica.Fluid's `OpenTank`, the SteamDrum the evaporator of Modelica.Fluid's DrumBoiler. Valves, the nozzle and the orifice are a flow coefficient after VDI/VDE 2173, ṁ = Kv/3600 · √(ρ·Δp/100) with Δp in Pa, with linear, quadratic, equal-percentage or polygon characteristics and a leakage Kv0 when closed. A pump follows a curve that is quadratic in the flow and scaled by the speed squared, with a check valve against the flow; standing, it lets flow through forwards, as a real one does, and a CheckValve behind it holds a head below its OpeningPressure.

The fluid ports are Modelica.Fluid's `FluidPort_a` and `FluidPort_b`, so a tank of the Fabelica library can feed a Modelica.Fluid pipe and a Modelica.Fluid source can feed one of its valves. Heat goes as a heat flow Q in kW on a signal: a heating jacket's or a burner's Q to a tank's Q. A diagram with fluid parts needs `inner Modelica.Fluid.System system` for the ambient pressure and temperature and gravity, as Modelica.Fluid requires in any tool.

## Media and nets

A **net** is what connections join. Its medium is set by a NetMedium placed anywhere in it: water and steam, a liquid, a gas or a mixture.

In Modelica, each component has its own medium, a replaceable package, fixed when the model is compiled. Connected components must share it, because what a connection passes (a specific enthalpy, mass fractions) is expressed in the medium's own terms. Two different media at one connection either fail to compile on mismatched sizes or, worse, compile and read the same numbers as different states.

The library puts the net on top of Modelica's rule. Its NetMedium carries only a medium. With every edit of the diagram, the editor writes `redeclare package Medium = …` into every component of the NetMedium's net, and the edit is undone with it. So the file states plainly which medium each part has, and any Modelica tool reads it the same way. When a net holds two NetMediums, the one just edited sets the medium for both. A heat exchanger has a medium for each side (`Medium_1`, `Medium_2`), so its two sides belong to two nets. A net without a NetMedium keeps each component's own medium, by default constant-property water, and the [checks before a run](how-a-diagram-runs.md#checks-before-rumoca) refuse a net whose parts disagree.

A medium cannot change while the model runs, since the package is part of the compiled model.

The medium is also the largest single cost of a model. With water and steam after IF97, a tank plant like the example [TankWithPlc](../examples/tanks-and-levels.md#tankwithplc) runs at about ten times real time; with constant-property water, at thousands. The simplest medium that answers the question is the right one.

## Mixtures

`Fabelica.Media.LiquidMixture` is a liquid of the components A, B, C, D and I (inert). It has one density and one heat capacity for all of them, and it keeps the mass fraction of each. The composition travels with the flow. What a PressureBoundary feeds is its `X`, a tank starts with its `XStart`, tanks mix what they receive, the reactor converts it and the column separates it.

The **StirredTankReactor** is a closed tank whose reaction is a source in its substance balances and a source of heat. It has eight schemes from A + B > C to A + 2B > C + 2D, a rate of first order in each reactant, `RateConstant·xA·xB·exp(−ActivationEnergy/(R·T))` with the temperature in °C, a back reaction, the catalyst's activity and the reaction enthalpy per kilogram of A. Modelica.Fluid's vessels have no term for a reaction, so the library's tanks are built on a copy of Modelica.Fluid's `PartialLumpedVessel` (MSL 4.1.0, BSD-3) with a source added to its substance balances.

A part that needs a mixture, a reactor or a column, declares its medium as a mixture medium, and the checks refuse it in a net of a pure one.

## What is simplified

- **The Column is a shortcut model.** Its reflux vessel and sump are real tanks. The trays in between are a steady split: each component goes to the distillate or the bottoms by a separation factor after Fenske. A and B are the light and heavy key; the keys' factor is calibrated at the operating point (DesignDistillateFraction, DesignBottomsFraction) and grows sharper with more reflux, and the other components' factors follow from where their boiling points lie between or beyond the keys'. The boil-up comes from the reboiler's duty, condensed as far as the condenser can. What it cannot condense (a component boiling below the cooling water plus MinTemperatureDifference, or more than its area can take) leaves at port I, or stays in the reflux vessel when nothing takes it at I, so the mass balance holds either way. The trays hold no liquid and cannot flood: a change in the feed reaches the products without the delay of the trays, and only the reflux vessel and the sump have dynamics of their own.
- **Pipes store nothing.** A Pipe is a static pressure drop from length, diameter, roughness and the medium's viscosity; an elbow counts as the length of its arc, without a bend loss of its own. A Joint mixes ideally and has no volume.
- **Tanks are ideally mixed.** A lying tank finds its level from its volume; a closed one sits over an isothermal gas cushion. An empty tank lets nothing out; an open, full one spills to the ambient (Modelica.Fluid's own tank would stop the run there). The agitator is shown turning, but mixing is ideal anyway.
- **A pipe's measuring point** computes temperature and density with the medium's reference composition, not the mixture's actual one.
- **Self-acting fittings have no time of their own.** A check valve's and a pressure reducer's opening follow the pressure at once, without the lag of a spring and a diaphragm; a filter is cleaned within a second of its Clean.
- **Drives move at a constant rate.** A valve drive opens within TOpen and closes within TClose; ValvePositioner follows its set point with a lag of 0.1 s, at most as fast as those times allow. That has consequences for [linear analysis](linearization.md#why-a-drive-can-linearize-to-nothing).

## Consequences of building on Modelica {#what-follows-from-modelica}

- **One equation system.** fabelica compiles the whole diagram (process, drives, controllers, signals) into one system of equations, and flows, pressures and enthalpies follow from Modelica.Fluid's balances and stream connectors. There is no flow-network solver beside it. What stores mass and energy is what does so in Modelica.Fluid: tanks and volumes, not pipes. The price is that the diagram is an ordinary model, stiff or not, so the choice of [solver](how-a-diagram-runs.md#the-solvers) matters.
- **Initial values are start values.** The library's components start from their start values rather than fixed initial equations, so a [snapshot](how-a-diagram-runs.md#snapshots) can restore them. The boiler drum is the exception.
- **The library is open.** The Fabelica library is Modelica text: a class can be read, copied and changed, and a project can carry its own copy of the library.
- **Not every component is there.** The library lacks, among others, a rupture disc, a shell-and-tube heat exchanger, a centrifuge, piston pumps and indicators for differential pressure and weight. The Standard Library's own components fill some of these gaps.
