# Tanks and levels

Tanks filled, pumped and drained, their levels measured, switched and held by controllers. Most of these tanks are 2 m high with a floor of 1 m², so a level in m is also the volume in m³. Their feed comes in at 1.5 m, above the level, so the tank never pushes back into the feed.

## Tank with pump and heater {#tankwithplc}

![The TankWithPlc diagram: the feed, valve V101 with its positioner, the tank with its level indicator, pump P101 with its motor, valve V102 with its positioner and the outlet; the PLC's signals at the edges](../img/examples/TankWithPlc.png)

**The plant.** A tank of 2 m³ between a feed at 3 bar and 60 °C and an outlet at the ambient 1 bar. The feed valve V101 lets water in; the pump P101 and the outlet valve V102 take it out at the bottom; a heater warms it with H101_Q kW; the indicator LT101 measures the level. Each valve has its positioner and the pump its motor, so the diagram's edge carries what a PLC would see: V101_Y, V102_Y (positions in %), P101_ON and H101_Q in, LT101_PV and P101_RUNNING out.

**What it shows.** A plant as virtual commissioning needs it: every actuator behind its drive, every measured value an output. It is the plant of the tutorial [Your first process simulation](../tutorial/process-first.md).

**Try it.** In Real time, set V102_Y to 90 %: the outlet valve opens further, and the level still rises, more slowly, because the fully open feed valve brings in 7.8 kg/s and the pump takes at most 6.2. Set V101_Y to 50 % as well, and the level falls until the tank is empty. Switch P101_ON off: P101_RUNNING goes to 0, and the water leaves through the stopped pump by gravity alone, about 1 kg/s.

**What you should see.** Run as it is, the level climbs from 0.5 m (25 %) and the tank is full, at 1.9 m, before the 600 s are over: the feed brings in 7.8 kg/s, the pump takes out 4.3. Linearized where the run ends (see [Analyze a loop linearly](../how-to/linear-analysis.md)), the feed valve's position raises the level and the outlet valve's lowers it.

[Download TankWithPlc.mo](TankWithPlc.mo){ download="TankWithPlc.mo" }

## Transfer between two tanks {#tanktransfer}

![The TankTransfer diagram: on/off valve XV301 into tank T301 with its level switches, pump P301 with its motor, check valve CV301 into tank T302, drain valve V302 with its open and close drive](../img/examples/TankTransfer.png)

**The plant.** Tank T301 (4 m³, 2 m high) is filled from 3 bar through the on/off valve XV301, whose drive reports open and closed (XV301_ZSO, XV301_ZSC). The pump P301 transfers its water through the check valve CV301 into tank T302 (6 m³, 2 m high: room for all of T301), which the drain valve V302 empties on its commands V302_OPEN and V302_CLOSE. T301's indicator also switches LSH301 above 1.7 m and LSL301 below 0.2 m.

**What it shows.** The binary side of a plant: commands in, limit switches and level switches out. And a [check valve](../how-to/fittings.md) that opens only above 0.3 bar, more than T301's head of at most 0.19 bar, so that nothing reaches T302 while the pump stands.

**Try it.** Switch P301_ON off at any time: the transfer stops, and T302 keeps its level. Then refill T301: switch XV301_OPEN on. Within its drive's 10 s XV301_ZSC goes off and XV301_ZSO on; the feed fills T301 at 5.9 kg/s, 3 mm a second, LSL301 goes off as the level passes 0.2 m, and LSH301 comes on at 1.7 m eight and a half minutes after that, where a PLC would close XV301 again. T302 meanwhile gets nothing: the check valve holds T301's head.

**What you should see.** As it is, a batch is transferred: T301 starts full at 1.8 m, LSH301 on, its feed closed (XV301_ZSC on), and the pump moves it into T302 at 6.4 kg/s. LSH301 goes off after 32 s, as the level passes 1.7 m; LSL301 comes on after 503 s, at 0.2 m. There a PLC would stop the pump; here it runs on, empties T301 after 564 s and then runs dry, since nothing in the plant stops it: that interlock is the PLC's (see [PumpDryRunProtection](sequences-and-interlocks.md#pumpdryrunprotection)). T302 rises from 0.2 to 1.39 m and does not spill. With the pump off from the start, nothing moves: T301 stays at 1.8 m, T302 at 0.2 m, and the check valve passes nothing.

[Download TankTransfer.mo](TankTransfer.mo){ download="TankTransfer.mo" }

## Level control loop {#levelcontrol}

![The LevelControl diagram: the controller lic101 above the tank, its output to the feed valve v101 with an analysis point on that line, the level indicator's output back to the controller, the outlet valve v102](../img/examples/LevelControl.png)

**The plant.** The tank of [TankWithPlc](#tankwithplc) without its pump and heater: water comes in through the feed valve v101 and leaves through the outlet valve v102 by gravity. A PI controller of the Modelica Standard Library (`LimPID`, 200 % per m, an integral time of 200 s) sets the feed valve so that the level follows LIC101_SP. The outlet valve's position V102_Y is the disturbance. An analysis point (L) on the controller's output is where a linear analysis opens the loop.

**What it shows.** A level loop, and how to analyze one: the tutorial [Analyze a level control loop](../tutorial/level-loop.md) runs it, linearizes it at its steady state and reads its margins.

**Try it.** Set LIC101_SP to 1.4 m in Real time: the level rises, overshoots a little to 1.45 m and settles; the feed valve settles at 13 %. Or open the outlet valve, V102_Y from 50 to 80 %: the level dips by some 2 cm and is back at 1 m a quarter of an hour later, the feed valve now at 17.6 % instead of 11.0 %.

**What you should see.** The level ends within 2 cm of its 1 m set point. Linearized at the steady state, the loop has a phase margin of more than 45° (74° in the tutorial) and no gain margin limit.

[Download LevelControl.mo](LevelControl.mo){ download="LevelControl.mo" }

## Level control with feedforward {#levelcontrolfeedforward}

![The LevelControlFeedforward diagram: the feed with its pressure measured, the feed valve, the tank, the outflow measured, the outlet valve; the set point through a ramp to the level controller, the characteristic map and a lag into its feedforward input](../img/examples/LevelControlFeedforward.png)

**The plant.** The same tank, its level held by the PIDController LIC701 (200 % per m, 200 s) on the feed valve V701. Its set point LIC701_SP (1.2 m) comes through a SetpointRamp of 2 mm a second. The outflow FT702 and the feed pressure PT701 are measured, and a LookupTable2D gives the feed valve's position that passes that outflow at that pressure; through a LeadLag of 3 s it goes to the controller's feedforward input. LIC701_MAN and LIC701_YMAN switch it to manual.

**What it shows.** A [feedforward](../how-to/controllers.md) that carries the valve: the feed follows the outflow before the level moves, at any feed pressure, and the controller's integral part is left with nothing to do.

**Try it.** Open the outlet valve, V702_Y from 50 to 80 %: the feedforward opens the feed valve within seconds, from 12 to 19 %, and the level moves by about a millimetre, where [LevelControl](#levelcontrol)'s dips by 2 cm. Plot `lic701.I`, the integral part: it stays near 0. Switch LIC701_MAN on, set LIC701_YMAN, then off again: the output goes on from where it was, without a jump.

**What you should see.** The ramp is at 1.1 m after 50 s and at 1.2 m from 100 s on, and the level follows. At the end the outflow is 0.949 kg/s and the controller's output 12.1 %, with an integral part of 0: what the map gives for that flow. With the feed at 2 bar instead of 3 (the boundary's Pressure), the output is 17.1 %, again from the map alone.

[Download LevelControlFeedforward.mo](LevelControlFeedforward.mo){ download="LevelControlFeedforward.mo" }

## Level control over MQTT {#levelcontrolmqtt}

![The LevelControlMqtt diagram: LevelControl's loop, its set point through a switch: the supervisor's from the MQTT block sp while remote and the broker's connection link are both true, else the local LIC101_SP; the level through a sampler to the MQTT block pv, and through a threshold of 1.8 m to the MQTT block alarm](../img/examples/LevelControlMqtt.png)

**The plant.** [LevelControl](#levelcontrol)'s tank and loop, with a supervisor over MQTT. Its set point comes through spSwitch: the supervisor's, the Subscribe block sp on `plant/t101/sp`, while the SubscribeBoolean remote on `plant/t101/remote` is true and the Connection block link says the broker is there; else the local LIC101_SP (1 m). The level goes through a Sampler of 5 s to the Publish block pv on `plant/t101/level` (retained), and above 1.8 m the PublishBoolean alarm sends `true` on `plant/t101/high`.

**What it shows.** [MQTT](../how-to/mqtt.md): what the model exchanges is in its blocks, the broker in the Coupling. A remote set point with the local one as its fallback when the supervisor lets go or the broker is lost; a value published at a pace of its own, not each step; an alarm sent as it comes and as it goes.

**Try it.** Start a broker (mosquitto) and, in Real time, turn on MQTT in the Coupling at `mqtt://127.0.0.1:1883`. Send `mosquitto_pub -r -t plant/t101/remote -m true` and `mosquitto_pub -r -t plant/t101/sp -m 1.4`, and watch `mosquitto_sub -v -t 'plant/#'`. Then the set point 1.85, then remote `false`.

**What you should see.** Without a broker the run is LevelControl's: the Log says the MQTT blocks are off and the level holds 1 m. Coupled, with remote and 1.4 m: the level rises to 1.43 m and settles at 1.4 m, a message on `plant/t101/level` every 5 s. At 1.85 m it overshoots to 1.90 m, and `plant/t101/high` says `true` once it passes 1.8 m. With remote `false` the set point is the local 1 m again, the alarm says `false`, and the level settles at 1 m.

[Download LevelControlMqtt.mo](LevelControlMqtt.mo){ download="LevelControlMqtt.mo" }

## Level control and its requirements {#levelcontrolrequirements}

![The LevelControlRequirements diagram: LevelControl's loop, its set point from a step sp, and three requirement blocks: noOverflow and settled on the level, reserve on the controller's output; settled's Trigger from the BooleanStep spChange](../img/examples/LevelControlRequirements.png)

**The plant.** [LevelControl](#levelcontrol)'s tank and PI controller, its set point from the step sp: 1 m, from 600 s 1.5 m. Three [requirement blocks](../how-to/requirements.md) say what the loop is to do: noOverflow, *the level never above 1.9 m* (InRange, Max 1.9); settled, *the level within 5 cm of its set point 5 min after a set-point change* (Settles, Time 300 s, Tolerance 0.05, its Trigger the BooleanStep spChange at 600 s); reserve, *the feed valve below 95 % after the start-up* (InRange on the controller's output, Max 95, From 60 s).

**What it shows.** [Requirements](../how-to/requirements.md): what a loop is to do, written into its diagram and judged in each run. A controller tuned for speed (Kp 200, Ti 200 s) runs its valve into its limit at the step and overshoots; one tuned too gently does not settle in time.

**Try it.** Run it and open **Problems**. Then tune lic101 so that all three hold: in the Design, its k and Ti; on the command line, `fabelica --mo-run LevelControlRequirements.mo --verify --param lic101.k=150 --param lic101.Ti=400`.

**What you should see.** As given, reserve is violated at 600 s (the valve at 100 %) and settled at 900 s (the level at 1.563 m, 6 cm above its set point, falling slowly); noOverflow holds (the level peaks at 1.57 m, at 840 s). Their icons turn orange as the run passes those times, noOverflow's green at its start. With k 150 and Ti 400 s all three hold and `--verify` exits with 0; with k 150 and Ti 200 s the valve keeps its reserve, but the level overshoots and settled is violated.

![LevelControlRequirements in the Requirements tab after its proof, over the run as given: each requirement's verdict, its blocks marked in the diagram above](../img/examples/LevelControlRequirements-proof.png)

[Download LevelControlRequirements.mo](LevelControlRequirements.mo){ download="LevelControlRequirements.mo" }

## Model predictive level control {#levelmpc}

![The LevelMPC diagram: two tanks alike, above T101 with the PI controller LIC101 on its feed valve V101, below T201 with the model predictive controller LIC201 on V201; the set point and the outlet valves' position shared](../img/examples/LevelMPC.png)

**The plant.** The tank of [LevelControl](#levelcontrol) twice: feed valves V101 and V201 from 3 bar, outlet valves V102 and V202 by gravity. Tank T101's level is held by LevelControl's PI controller LIC101, tank T201's by the model predictive controller LIC201 (`Fabelica.Automation.Predictive.MPC`). Both follow the same set point: 1.0 m, from 100 s 1.7 m, from 1300 s 1.2 m. At 800 s both outlet valves open from 50 to 90 %, a disturbance neither controller is told of. The level is not to pass 1.75 m.

**What it shows.** [Model predictive control](../how-to/model-predictive-control.md). Every 2 s the MPC predicts its tank's level a minute ahead, by a model of the tank (`TankLevel`: the feed by the valve, the outflow with the root of the level), for plans of three moves of the feed valve. It sends the first move of the plan whose level stays nearest the set point, below the limit, with little valve movement. Its observer compares each prediction with the measurement: it finds the outlet's new flow by itself and makes up for it.

**Try it.** Run it and plot `lt101.PV` and `lt201.PV`, and `lic101.y` and `lic201.Y`. Set the MPC's `YMax` to 1.72 m: it approaches 1.7 m more slowly and stays below. Raise its `MoveWeight` to 5: the valve moves more calmly, the level comes later. Export the MPC's controller as Structured Text ([Export a controller as code](../how-to/export-code.md)): it runs on a PLC as here.

**What you should see.** On the step to 1.7 m the PI controller's level overshoots to 1.78 m, past the limit, and takes a quarter of an hour to settle; the MPC's comes to 1.700 m in some 300 s without passing it. After the disturbance the MPC's level is back within 3 mm in 150 s, the PI controller's is still 2 cm short. On the step down the PI controller's level falls to 1.16 m, the MPC's not below 1.2 m.

[Download LevelMPC.mo](LevelMPC.mo){ download="LevelMPC.mo" }

## Linear model predictive level control {#levellinearmpc}

![The LevelLinearMPC diagram: two tanks alike, above T101 with the LinearMPC LIC101 on its feed valve V101, below T201 with the model predictive controller LIC201 on V201; the set point and the outlet valves' position shared](../img/examples/LevelLinearMPC.png)

**The plant.** [LevelMPC](#levelmpc)'s two tanks, the same set points and the same disturbance. Tank T201 keeps LevelMPC's model predictive controller, with the nonlinear model of the tank. Tank T101's controller is a LinearMPC (`Fabelica.Automation.Predictive.LinearMPC`): its model is the linear analysis's of the tank with its feed valve at 12 %, where the level is 1.18 m. Of the tank's two states there, the volume and the temperature, it keeps the volume, the one between the feed valve and the level: `dV/dt = -0.000399 V + 7.87e-5 (u - 12)`.

**What it shows.** [A linear MPC](../how-to/model-predictive-control.md#a-linear-mpc), its model a linearization. Near the point it was made at, it does what the nonlinear model does. Where the plant moves away, the outlet open to 90 %, the tank drains faster than its model says. Its observer takes the difference as a disturbance beside the feed valve (`lic101.Disturbance`: as if the valve were 11 % further closed), and the plan makes up for it: the level dips by 10 mm, the nonlinear MPC's by 5 mm, and comes back to its set point. A model that fits where the plant is leaves less to make up for; an APC that linearizes the plant anew as it moves gives it one ([Advanced process control](../explanation/advanced-process-control.md)).

**Try it.** Linearize the tank yourself: delete the controllers, set V101's position to 12 % by a constant with an analysis point (u) on it and one (y) on the level, find the steady state and click **LinearMPC** ([A model predictive controller of the channel](../how-to/linear-analysis.md#a-model-predictive-controller-of-the-channel)). Set LIC101's `DisturbanceGain` to 0: without its disturbance, what differs is an offset of the level alone, which it makes up for only at the pace of its model, some 40 minutes: past the disturbance it stays at 1.672 to 1.674 m. Linearize with the outlet at 90 % and the feed valve at 26 % (a level of 1.71 m) and give LIC101 that model (`A = [-0.000646]`, `B = {7.83e-5}`, `U0 = 26`, `Y0 = 1.71`): its Disturbance is now 11 % before the outlet opens and 0 after. It says how far the plant is from the model.

**What you should see.** Both come to 1.7 m in under 300 s and stay below the limit. After the disturbance the MPC's level dips to 1.695 m, the LinearMPC's to 1.690 m, and both are back at 1.700 m within 200 s. On the step down both come to 1.200 m.

[Download LevelLinearMPC.mo](LevelLinearMPC.mo){ download="LevelLinearMPC.mo" }

## A tank for a controller on a PLC {#levelmpcplant}

![The LevelMPCPlant diagram: tank T201 with its feed valve V201 and its outlet valve V202; the level's transmitter lt201_tx and the set point's sp_tx give 4-20 mA signals out, and V201's position comes in as 4-20 mA through v201_pos](../img/examples/LevelMPCPlant.png)

**The plant.** [LevelMPC](#levelmpc)'s tank T201 with its feed valve V201 and its outlet valve V202, and a test of ten minutes: the set point steps from 1.0 m to 1.7 m at 60 s and to 1.2 m at 420 s, and the outlet opens from 50 to 90 % at 300 s. Its controller is not in the diagram. The diagram's signals are what a PLC's analog channels carry, 4-20 mA:

- `LT201_MA`, the level, from a transmitter (`lt201_tx`, 0 to 2 m);
- `SP201_MA`, the test's set point, the same way (in a plant the operator sets it at the PLC);
- `V201_MA`, the feed valve's position, from the PLC's analog output: a RatioStation (`v201_pos`) makes 4-20 mA 0-100 %, Y = 6.25·U − 25.

**What it shows.** A controller exported as code, tested on the PLC against the plant: LevelMPC's model predictive controller, exported as Structured Text, runs on a PLC and holds this tank's level through the PLC's analog channels. [Test an exported controller on a PLC](../how-to/plc-in-the-loop.md) goes through it.

**Try it.** Run it alone: uncoupled, `V201_MA` stays at 4 mA, the feed valve shut, and the tank drains. Coupled to the PLC in **Real time** (over PROFINET or OPC UA), the PLC's program closes the loop.

[Download LevelMPCPlant.mo](LevelMPCPlant.mo){ download="LevelMPCPlant.mo" }

## A tank for an APC {#apctank}

![The ApcTank diagram: tank T201 with its feed valve V201 and its outlet valve V202, the feed valve's position V201_POS and the outlet valve's V202_POS coming in from the left and the right, the level indicator's LT201_PV going out](../img/examples/ApcTank.png)

**The plant.** [LevelLinearMPC](#levellinearmpc)'s tank T201 without a controller: its feed valve's position `V201_POS` and its outlet valve's `V202_POS` come in, its level `LT201_PV` goes out. Beside it comes an APC file, [ApcTank.apc](ApcTank.apc){ download="ApcTank.apc" }: an APC that holds the level at 1.5 m, below 1.75 m, by the feed valve, and measures the outlet valve as a disturbance. Its PLC is fabelica's own OPC UA server.

**What it shows.** An APC process beside a plant, tested against fabelica: the APC runs as a process of its own, reads the level and writes the feed valve's position through fabelica's server, as it would through a PLC's. [Run an APC beside a PLC](../how-to/advanced-process-control.md#test-it-against-fabelica-first) goes through it.

**Try it.** Run it alone: the feed valve at 30 % fills the tank from 1 m to 1.90 m, above the APC's limit. Then save it in a folder with ApcTank.apc beside it, run it in **Real time** with the OPC UA server coupling on port 4840, and start the APC from the **APC** tab: **Start an APC file…**, ApcTank.apc.

**What you should see.** The APC opens the feed valve and brings the level from 1 m to 1.49 m in two and a half minutes, without overshoot, and on to 1.4996 m after four.

[Download ApcTank.mo](ApcTank.mo){ download="ApcTank.mo" } · [Download ApcTank.apc](ApcTank.apc){ download="ApcTank.apc" }

## A tank to measure {#identtanktwin}

![The IdentTankTwin diagram: ApcTank's tank with a time table stepping the feed valve, the level indicator's output through a dead time and a noise to LT201_PV, and the feed valve's position out as V201_POS](../img/examples/IdentTankTwin.png)

**The plant.** [ApcTank](#apctank)'s tank as a real one would be, for [IdentTank](#identtank) to be fitted to: its valves' Kvs 17 and 22, its level measured 8 s late (`d201`) and with 1 mm of noise (`n201`). The test steps its feed valve to 15, 25, 10 and 20 % (`steps`), each held 30 minutes but the first; the valve's position goes out as `V201_POS`, the measured level as `LT201_PV`.

**What it shows.** Data for an identification: what a test on a plant records, here from a twin.

**Try it.** Run it in **Simulate**, then **Save this run as CSV…** in the Identification tab.

**What you should see.** The measured level, starting at 1.00 m, is 1.05 m at the end of the 15 % step, 1.90 m at the end of the 25 % one, 1.06 m at the end of the 10 % one and 1.49 m at the end.

[Download IdentTankTwin.mo](IdentTankTwin.mo){ download="IdentTankTwin.mo" }

## A tank whose parameters are estimated {#identtank}

![The IdentTank diagram: the same tank, ≈ on its feed valve, its outlet valve and the measurement's dead time d201, the feed valve's position in as V201_POS and the level out as LT201_PV](../img/examples/IdentTank.png)

**The plant.** The same tank as a sketch whose parameters are not known well: its valves' Kvs at 20, its measurement's dead time at 2 s, all three marked to estimate (≈) between 5 and 80, and 0 and 30 s.

**What it shows.** A grey-box identification: the diagram's structure known, its parameters estimated from a test on the plant ([Estimate a diagram's parameters from measured data](../how-to/estimate-parameters.md)).

**Try it.** In the Identification tab, **Load CSV…** the twin's run, then **Fit**; **Apply to the diagram**.

**What you should see.** v201.Kvs 17.00, v202.Kvs 22.01 and the dead time 8.1 s, each with its 95 % interval; the fit of the level from −11 % to 99.6 %.

[Download IdentTank.mo](IdentTank.mo){ download="IdentTank.mo" }

## A laboratory rig for flow and level {#levelflowrig}

![The LevelFlowRig diagram: above, the pump's voltage VIN through the drive's gain to the curve and to the limit switch that tells whether the motor runs, their product through a dead time and a lag to the pump's speed; below, the store TANK 1, valve V1, the gear pump, the flow sensor and the measuring tank TANK 2, its drain through V2 and its overflow back to the store; the sensors' voltages XFLOW and XLEVEL going out](../img/examples/LevelFlowRig.png)

**The plant.** A table-top rig for flow and level control, as a teaching laboratory has it, rebuilt from its manual and from measurements on one. A gear pump takes oil from the store, TANK 1 (350 ml), through valve V1 and a flow sensor into the measuring tank, TANK 2 (790 mm² across), which overflows at 150 mm and drains through valve V2, both back into the store. The pump's voltage `VIN`, −10 to 10 V, comes in, and `V2_POS`, the drain valve's position; the sensors' voltages go out: `XFLOW`, 1 V for 2 ml/s, and `XLEVEL`, 1 V for 20 mm.

**What it shows.** An actuator that is not linear, made of a curve and a switch. The motor has a dead zone with hysteresis: it starts only beyond 3.7 V and then runs on down to 3.05 V, backwards the same (`runs`, a LimitSwitch). While it runs, its flow follows a curve measured point by point on the rig, from 1.2 ml/s at 3 V to 11.5 ml/s at 10 V (`curve`, a LookupTable1D). Behind them come a dead time of 0.16 s and a lag of 0.2 s. The pump itself is a DisplacementPump: its flow follows its speed, either way. With V2 shut the level is the flow's integral; with V2 open it settles where the drain takes what the pump brings.

The diagram was checked against the rig under a controller: with a proportional controller of 0.3 V per mm and a set point of 100 mm it settles 9.5 mm low after 7.4 s, where the rig settled about 11 mm low after 7.6 s; with 0.69 V per mm, 2.8 mm low after 7 s, the rig about 3 mm after 7 to 8 s. The offset is the dead zone's: the pump stops once the controller asks for less than 3.05 V.

It also shows a plant's parameters estimated from a test on the plant itself. Beside the example comes a step test measured on such a rig, [LevelFlowRig-flow-steps.csv](LevelFlowRig-flow-steps.csv){ download="LevelFlowRig-flow-steps.csv" }: the pump's voltage stepped between 1.3 and 5.8 V every 3 s, the flow sensor's voltage every 10 ms. The drive's gain, the dead time and the lag are marked ≈. V2's Kvs and the measuring tank's volume are not: a test of the flow tells nothing about them, they want a test of the level. [Estimate a diagram's parameters from measured data](../how-to/estimate-parameters.md#a-test-measured-on-a-real-plant) goes through it.

**Try it.** Run it: `VIN` is at 6 V and V2 shut. Then run it in **Real time** and set `VIN` by hand: down to 3.2 V, to 2.9 V, back up to 3.5 V, and to 3.8 V. With the tank full, set `VIN` to 0 and `V2_POS` to 100. For the estimate, load the CSV in the **Identification** tab and click **Fit**.

**What you should see.** At 6 V the pump brings 6.4 ml/s (`XFLOW` 3.2 V), the level rises by 8 mm a second, and after 19 s the tank overflows at 151 mm (`XLEVEL` 7.6 V). At 3.2 V the pump runs on with 1.6 ml/s; at 2.9 V it stops, at 3.5 V it stays stopped, and at 3.8 V it starts again. With V2 open and the pump stopped the tank drains in about a minute, at first by 6 mm a second and slower as the level falls. The fit comes to a gain of 1.10 (the rig of the step test ran a tenth higher than the one the curve was measured on), a dead time of 0.16 s and a lag of 0.20 s, and agrees with the measured flow to 90 %. What is left is the pump's stopping, which takes longer than its starting: the diagram has one lag for both.

[Download LevelFlowRig.mo](LevelFlowRig.mo){ download="LevelFlowRig.mo" } · [Download LevelFlowRig-flow-steps.csv](LevelFlowRig-flow-steps.csv){ download="LevelFlowRig-flow-steps.csv" }

## Flow control, level override {#flowcontrolwithoverride}

![The FlowControlWithOverride diagram: the feed valve into the tank, the outflow measured, the outlet valve with its positioner; the flow controller and the level override into a selector, the smaller output to the positioner](../img/examples/FlowControlWithOverride.png)

**The plant.** A tank of 0.2 m² floor, fed through a valve nearly closed (V703_Y 5 %: 0.39 kg/s). The flow controller FIC703 holds the outflow at FIC703_SP (0.6 kg/s) on the outlet valve V704. A level controller LIC703, direct acting, has its set point at the lowest level allowed, 0.5 m. A Selector passes the smaller of the two outputs to the valve, and FIC703_THROUGH says whether the flow controller has it.

**What it shows.** An override: the flow controller draws the tank down, since more leaves than comes in, until the level reaches 0.5 m; there the level controller's output falls below the flow controller's and takes the valve, and the outflow becomes what flows in. The controller that has lost the valve runs to its limit and waits there without winding up. See [Build a control loop](../how-to/controllers.md).

**Try it.** Open the feed, V703_Y to 10 % (0.78 kg/s): the flow controller keeps the valve, and the level rises until the tank spills. Lower FIC703_SP below the feed's 0.39 kg/s once the override has the valve: the level rises again, and the flow controller takes the valve back.

**What you should see.** After a minute the outflow is 0.6 kg/s, FIC703_THROUGH is 1 and the override's output is at 100 %. At the end the level is 0.5 m, the outflow the feed's 0.392 kg/s, the valve between 32 and 33 %, FIC703_THROUGH is 0 and the flow controller waits at 100 %.

[Download FlowControlWithOverride.mo](FlowControlWithOverride.mo){ download="FlowControlWithOverride.mo" }

## Level of a draining tank, proven by a Lyapunov function {#drainingtank}

![The DrainingTank diagram as a block diagram: the set point SP into the PI controller lic, its output through the pump's gain into the sum inflow, the second inflow QD into it from above; the sum into the tank's integrator level; the level back to the controller, down through the square root root and the outlet's gain into the sum's negative input, and on to the requirement inBand at the right; pumpFree below the controller at its output](../img/examples/DrainingTank.png)

**The plant.** A tank of 0.5 m² drains freely through its outlet, 0.01·√h m³/s at a level h in m; a pump of 0.02 m³/s at 100 % fills it. The diagram builds it from blocks: an Integrator for the level (1/0.5 m² of what flows in and out), an Add3 for what flows in and out, a Sqrt and a Gain for the outlet, a Gain for the pump. A second inflow QD comes and goes (negative: drawn off). A PI controller (200 % per m, an integral time of 1 min) holds the level at its set point SP of 0.5 m; it starts at 0.4 m. The experiment is 20 minutes.

Two [requirements](../how-to/requirements.md): inBand, *the level between 0.3 and 0.7 m*, and pumpFree, *the pump never at its limits, between 1 and 99 %*.

**What it shows.** A loop that is not linear proven for all time. The outlet's square root rules out a [linear loop's certificate](../how-to/requirements.md#a-linear-loop-stable-and-bounded-for-all-time), and z3 alone does not get there: it finds a level of 0.68 m with the integral part at 144 %, a state no run comes near (the runs: 26 to 46 %), which the invariants it guesses do not rule out. A [Lyapunov function](../how-to/requirements.md#a-loop-that-is-not-linear-a-lyapunov-function) about the loop's rest does:

```sh
fabelica --mo-prove DrainingTank.mo --induct --range QD=-0.002..0.002
```

Both are proven in some 5 s, the second inflow anywhere between −0.002 and 0.002 m³/s at every step. The Lyapunov function's level set, shown kept by every step in some 7000 boxes, bounds the level to 0.16…0.84 m and the integral part to 19.6…51.1 %; with those bounds z3 rules out the state it found and proves the band. With the set point constant anywhere from 0.45 to 0.55 m as well, a level of the function is still kept, but its set reaches from 0.06 to 0.94 m: too wide for z3's step to keep the band, and the proof says from where.

**Try it.** Run it: the level passes 0.5 m after 30 s, overshoots to 0.5095 m at 50 s, and is within 1 mm of its set point from 200 s on. Set QD to 0.002 m³/s: the pump settles at 25.4 %; to −0.002, at 45.4 %. Change the outlet's gain, or the controller's: the proof finds the rest and the function anew.

**What you should see.** The pump starts at 55.4 % (the integral part's 35.36 % plus 200 % per m of the 0.1 m missing) and settles at 35.36 %, what the outlet passes at 0.5 m. Both requirements hold.

![DrainingTank in the Requirements tab after its proof, its second inflow free between −0.002 and 0.002 m³/s, for all time: each requirement's verdict, its blocks marked in the diagram above](../img/examples/DrainingTank-proof.png)

[Download DrainingTank.mo](DrainingTank.mo){ download="DrainingTank.mo" }

## Level of a draining tank at any set point, a Lyapunov function given {#drainingtankanysetpoint}

![The DrainingTankAnySetPoint diagram: the block diagram of DrainingTank, its set point SP into the PI controller lic, the pump, the sum, the tank's integrator, the outlet's square root and gain back to the sum; at the right the requirement inBand at the level and the LyapunovFunction block lyap](../img/examples/DrainingTankAnySetPoint.png)

**The plant.** The draining tank of [DrainingTank](#drainingtank), started at 0.5 m, its PI controller holding the level at a set point SP anywhere from 0.3 to 0.7 m. One requirement, inBand: *the level between 0.05 and 0.95 m*. And a [LyapunovFunction](../reference/library.md#fabelica-automation-requirements-lyapunovfunction) block, lyap, with a function of the level's error and of the integral part's distance from its rest, 50·√SP % (what the pump needs to hold the level at SP):

```modelica
V = 641.76*(level.y - SP)^2 - 6.25*(level.y - SP)*(lic.integral - 50*sqrt(SP))
    + 0.16527*(lic.integral - 50*sqrt(SP))^2,
Level = 30
```

**What it shows.** A [Lyapunov function given](../how-to/requirements.md#a-loop-that-is-not-linear-a-lyapunov-function) where fabelica finds none of its own:

```sh
fabelica --mo-prove DrainingTankAnySetPoint.mo --induct --const SP=0.3..0.7
```

The function fabelica looks for is about one rest, the set point's middle, 0.5 m; for a set point anywhere from 0.3 to 0.7 m no level of it is kept by every step (the JSON's `lyapunov` says why). The one given follows the rest that the set point sets, since it reads SP. Its level 30 holds V at the start for every set point, and in some 1100 boxes every step keeps V within it. Both are proven in some 3 s: lyap by its boxes, and inBand because V at most 30 holds the level within about 0.23 m of its set point. A block like this is what a language model, asked, can propose too.

**Try it.** Run it with SP at 0.3 or 0.7: the level moves from 0.5 m to its set point within some minutes and stays there, V falling from its start towards 0. Lower lyap's Level to 20: the proof refuses it, V at the start above 20 for a set point near 0.7 m (24.5) or 0.3 m (26.2), and a run with SP at 0.3 m violates it at once. Try a function of the level's error only, `(level.y - SP)^2` at a Level of 0.05: the proof shows the step from where the integral part drives the level away.

**What you should see.** The run holds inBand and lyap. V starts at 0 (the start is the rest of SP's 0.5 m) and stays at 0.

![DrainingTankAnySetPoint in the Requirements tab after its proof, its set point constant anywhere from 0.3 to 0.7 m, for all time: each requirement's verdict, its blocks marked in the diagram above](../img/examples/DrainingTankAnySetPoint-proof.png)

[Download DrainingTankAnySetPoint.mo](DrainingTankAnySetPoint.mo){ download="DrainingTankAnySetPoint.mo" }

## Level of a draining tank, a learned correction proven within its bound {#learneddrainingtank}

![The LearnedDrainingTank diagram: the block diagram of DrainingTank, the learned controller learned between the PI controller lic and the pump, the PI's output into its Baseline, what it sees written at its input X, the level's distance from the set point and the PI's output; at the right the requirement inBand at the level](../img/examples/LearnedDrainingTank.png)

**The plant.** The draining tank of [DrainingTank](#drainingtank), its PI controller's output corrected by a [learned controller](../how-to/learn-a-controller.md), learned: a network of two hidden layers of four neurons that sees the level's distance from its set point and the PI's output, and adds at most 3 % to the pump's command either way (ResidualMax), once a second. One requirement, inBand: *the level between 0.3 and 0.7 m*.

Its weights were trained in the Learn tab on this diagram (its task is in the examples' fabelica.json; opened from the start page, the Learn tab shows it): its cost the level's distance from 0.5 m, a level outside the band costing much more; its scenarios the level starting from 0.35 to 0.65 m and the outlet's gain ±20 %; 60 generations in 8 scenarios of 300 s from weights of 0, some 6700 runs in 6 s. The cost fell from 0.071 to 0.053; in 8 scenarios of its own the learned correction costs 0.044 to 0.059, the PI alone 0.064 to 0.099.

**What it shows.** A loop with a trained network in it proven for all time:

```sh
fabelica --mo-prove LearnedDrainingTank.mo --induct --range QD=-0.002..0.002
```

inBand is proven in some 6 s, the second inflow anywhere between −0.002 and 0.002 m³/s at every step. The proof does not follow the network through its 37 weights. It reads the network's arithmetic once, through all values free, and finds that whatever the network sees, its correction stays within −3 … 3 %. It then takes the correction as any value within that bound at every step, a disturbance like the second inflow, and finds a [Lyapunov function](../how-to/requirements.md#a-loop-that-is-not-linear-a-lyapunov-function) that every step keeps; the needs say so. The block brings its own bound as two invariants, Residual within ±ResidualMax, which the proof keeps.

So the proof holds for these weights, and for any others whose correction stays within the same bound: train it again, prove it again. The limit is what makes it provable: with ResidualMax at 4 % the Lyapunov function's set no longer fits the band, and inBand is not proven. What depends on what the network computes, not on its bound, is not proven this way either: the pump's command kept between 1 and 99 % (a correction of −3 % where the PI's output is low would take it below 1 %), or a Settles (a correction anywhere within ±3 % at every step keeps V from falling far enough).

**Try it.** Run it beside [DrainingTank](#drainingtank): the same start, 0.4 m. Set learned's ResidualMax to 0: the PI alone again. Raise it to 4 and prove: not proven, and the proof says why.

**What you should see.** The correction adds its full 3 % while the level rises: the level is at 0.4995 m after 20 s without overshooting (the PI alone: past 0.5 m at 30 s, up to 0.5095 m at 50 s, within 1 mm from 200 s). Then the correction turns to −2.4 % and stays there; the PI's integral part takes that over, its output settling at 37.7 % instead of 35.4 %, and the pump's command at 35.36 % as before.

![LearnedDrainingTank in the Requirements tab after its proof, its second inflow free between −0.002 and 0.002 m³/s, for all time: inBand proven, its needs naming the learned correction's bound](../img/examples/LearnedDrainingTank-proof.png)

[Download LearnedDrainingTank.mo](LearnedDrainingTank.mo){ download="LearnedDrainingTank.mo" }

## Level of a draining tank by a linear MPC, proven {#drainingtanklinearmpc}

![The DrainingTankLinearMPC diagram: the block diagram of DrainingTank, the PI controller replaced by the LinearMPC lic, the set point SP and the level into it, its output into the pump's gain; the requirements inBand at the level and pumpFree at the controller's output](../img/examples/DrainingTankLinearMPC.png)

**The plant.** The draining tank of [DrainingTank](#drainingtank), its PI controller replaced by a [LinearMPC](../reference/library.md#automationpredictive). Its model is the tank linearized at 0.5 m: dh/dt = −0.0141·(h − 0.5) + 0.0004·(u − 35.36), the outlet's square root replaced by its tangent there. It plans three moves of the pump over a minute, once a second, and sends the first. Its observer, a Kalman filter, estimates what acts beside the pump: here the second inflow QD, and what the straight line misses of the square root. Two requirements as in DrainingTank: inBand, *the level between 0.3 and 0.7 m*, and pumpFree, *the pump between 1 and 99 %*.

**What it shows.** A model predictive controller proven in its loop for all time:

```sh
fabelica --mo-prove DrainingTankLinearMPC.mo --induct --range QD=-0.002..0.002
```

Both are proven in some 12 minutes, the second inflow anywhere between −0.002 and 0.002 m³/s at every step. The proof follows the controller cycle by cycle as it runs: the observer's update, the model's step, and the plan's 20 sweeps of coordinate descent, each sweep a Newton step per move. The invariants it finds and proves: the level between 0.400 and 0.542 m, the pump between 22.1 and 48.9 %, the estimated disturbance within ±10.7 %, and the plan's moves bounded. No Lyapunov function is needed, and none is found: the controller's own states, its plan and its estimate, are discrete values that change, and z3 takes them as they are.

Two things in fabelica made this possible. The plan's line search halves a move only where a prediction passes YMin or YMax. Elsewhere the cost along a move is a quadratic and its Newton step its least, and the comparison would only tie in rounding. And the proof's affine arithmetic gives an error term its own symbol where a function assigns a value, once it has grown. Coordinate descent reads each move twice, directly and through the prediction; an error kept as a bare bound doubles at each such pass instead of cancelling.

Over the run as given, without `--induct`, the enclosure is tight at first: the pump's command 3·10⁻⁵ % wide after 5 s. It widens by some 15 % a step through the controller's states, 0.5 % wide after a minute: induction is the way to all time here.

**Try it.** Run it beside [DrainingTank](#drainingtank) and [LearnedDrainingTank](#learneddrainingtank): the same start, 0.4 m. Raise lic's MoveWeight from 0.5 to 5: calmer and slower. Set QD to 0.002 m³/s while it runs: the observer finds it and the pump makes up for it, without offset.

**What you should see.** The pump starts at 45.7 % and falls as the level rises: 0.446 m after 10 s, 0.484 m after 30 s, within 1 mm of 0.5 m from 76 s on, without overshoot, the pump settling at 35.36 %. Both requirements hold.

![DrainingTankLinearMPC in the Requirements tab after its proof, its second inflow free between −0.002 and 0.002 m³/s, for all time](../img/examples/DrainingTankLinearMPC-proof.png)

[Download DrainingTankLinearMPC.mo](DrainingTankLinearMPC.mo){ download="DrainingTankLinearMPC.mo" }
