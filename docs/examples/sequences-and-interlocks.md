# Sequences and interlocks

Plants with their protection and their sequence built in: a pump that must not run dry, a heater tripped by two of three temperature switches, a batch run by a step chain, and a training plant's filtration station with its sequences and a pressure controller. In a real plant these are the PLC's; here they stand beside the plant as blocks of [Automation.Logic](../how-to/interlocks-and-sequences.md), and every one of them is fail-safe: the actuator runs only while its command and its permissive are both 1.

## Pump dry-run protection {#pumpdryrunprotection}

![The PumpDryRunProtection diagram: the feed valve into tank T710, pump P710 with its motor to the header; the low level switch, the on delay, the permissive latch with its acknowledgement and the AND with the run command; on the right the requirements tripsInTime and neverDry, fed by the low level switch, the level indicator's Below and the pump not running](../img/examples/PumpDryRunProtection.png)

**The plant.** Tank T710 (2 m, 1 m²) is fed through V710 and drained by the pump P710 into a header at 3 bar. The low level switch LSL710 switches below 0.3 m and back above 0.4 m; held for 5 s by an OnDelay against short dips, it resets the permissive P710_OK, a Latch whose reset wins over its set, the acknowledgement P710_ACK. The pump runs while P710_RUN and P710_OK are both 1. Two [requirements](../how-to/requirements.md) watch the protection: tripsInTime, *the pump off within 10 s of a low level* (Within, its Trigger LSL710, its Response the pump not running), and neverDry, *the pump never runs with the level below 0.2 m* (Always, Active while the level indicator's Below says the level is under 0.2 m).

**What it shows.** A dry-run protection with the three things it needs: a switch with a hysteresis, a delay against short dips, and a trip that holds until it is acknowledged, and only once the cause is gone. Its requirements check the protection's timing, on logic: a response within a time, a condition while another one holds.

**Try it.** In Real time wait for the trip, then set P710_ACK while the level is still low: nothing happens. Set it again once the level is above 0.4 m: the pump runs again. Then set dly710's T to 90 s and run it again: the trip comes too late.

**What you should see.** The pump draws more (some 3 kg/s) than the feed brings (1.39 kg/s), so the level falls from 1 m and passes 0.3 m after some 410 s. 5 s later P710_OK and the pump go off, and the feed alone fills the tank again, 1.39 mm a second. Past 0.4 m LSL710 is off again, but the pump stays off to the end: nobody acknowledged. With P710_ACK held from the start the trip still wins while the level is low, and the pump runs again as the level passes 0.4 m. tripsInTime holds: LSL710 comes on at 411.5 s, the pump is off 5 s later. neverDry is not tested: the protection stops the pump at 0.29 m, so the level never gets below 0.2 m. With T 90 s both are violated: tripsInTime at 421.5 s, 10 s after the low level, and neverDry at 472 s, as the level passes 0.2 m with the pump still running.

[Download PumpDryRunProtection.mo](PumpDryRunProtection.mo){ download="PumpDryRunProtection.mo" }

## Two-out-of-three heater trip {#heatertrip2oo3}

![The HeaterTrip2oo3 diagram: tank T715 with its electric heater, its heat loss and its drain valve, three temperature switches at three heights, the two-out-of-three voter, the permissive latch with its acknowledgement through an edge detector and the AND with the heater's command](../img/examples/HeaterTrip2oo3.png)

**The plant.** Tank T715 holds 1 m of water at 70 °C, heated by an electric heater of 50 kW while H715_ON, and losing heat to the surroundings at 20 °C, 100 W per K (its HeatLoss hl715). Three temperature switches, TSH715A, B and C, switch at 79, 80 and 81 °C, a degree apart as three real ones are. A Voter2oo3 trips the heater when two of them have switched, through a permissive latch that holds until acknowledged: the rise of H715_ACK sets it again (an EdgeDetector), so that a held acknowledgement cannot keep re-arming the heater. One switch alone only reports a discrepancy, H715_DISC.

**What it shows.** Redundant sensors voted two out of three: a single switch that fails or switches early neither trips the plant nor keeps it from tripping. And a trip that holds after its cause has gone, until acknowledged.

**Try it.** In Real time, once the switches are back (H715_DISC off, after 328 s), set H715_ACK: H715_OK comes back, the heater with it, and trips again as the water reaches 80 °C, within half a minute. Leave H715_ACK on or set it back: only its rise acknowledges. Make one switch fail high: in the design set tsh715c's UpperLimit to 20 °C. H715_DISC is on from the start, and the trip now comes with the first sound switch, at 79 °C, after 168 s.

**What you should see.** The water warms by 0.054 K a second at first: 50 kW less 5 kW of loss, on 199 kg. At 79 °C, after 168 s, the first switch: H715_DISC comes on, no trip. At 80 °C, after 187 s, the second: H715_OK goes off, the heater with it. Now the tank cools by its loss, 0.43 K a minute: below 80 °C at once, so the voter lets go, and below 79 °C after 327 s, where H715_DISC goes off with the last switch. The heater stays off all the same, to the end: the trip holds until acknowledged. The third switch never switches.

[Download HeaterTrip2oo3.mo](HeaterTrip2oo3.mo){ download="HeaterTrip2oo3.mo" }

## Batch by a step chain {#batchsequence}

![The BatchSequence diagram: tank T720 with its stirrer and heater, the fill valve with its pulse drive at its top, drain pump P722 with its pulse drive at its bottom; the step chain with its transitions from the level and temperature switches, edge detectors, an off delay for the stirrer, the hold's on delay](../img/examples/BatchSequence.png)

**The plant.** Tank T720 (2 m, 1 m²) is filled at its top through the valve V721 and drained by the pump P722; it has a stirrer and an electric heater of 150 kW. A StepChain of four steps runs the batch, started by an operator's start at 10 s: 1 fill to 0.5 m (LSH720), 2 heat to 60 °C (TSH720), 3 hold for 2 minutes, 4 drain to 0.1 m (LSL720). EdgeDetectors give the fill valve's and the pump's pulse drives their open and close, start and stop at their steps' edges; the heater keeps 60 °C in step 3 by TSH720's hysteresis; the stirrer runs from step 2 on and 60 s past the drain (an OffDelay). B720_STEP is the step, an Integer for the PLC.

**What it shows.** A [sequence](../how-to/interlocks-and-sequences.md) as a step chain: transitions from switches and timers, actions from the active steps, and a hold that is timed only while the temperature is there.

**Try it.** Plot B720_STEP, `ti720.PV` and `lsh720.PV` (the level) together: each step's end is where its switch acts. Set hold720's T to 300 s in the design: the hold lasts 5 minutes.

**What you should see.** Step 1 from 11 s: the fill valve opens, the level rises 2.78 mm a second and passes 0.5 m at about 177 s. Step 2: the heater warms the tank's 512 kg by 45 K in some 640 s (512 kg × 4.184 kJ/(kg·K) × 45 K over 150 kW), and after the switch the water coasts on to 60.5 °C. Step 3 lasts exactly 120 s. Step 4: the pump drains to 0.1 m, the chain is done and the step back at 0, and the stirrer stops 60 s later. With a heat loss of 1 kW per K added, the heater keeps 59.5 to 60.5 °C through the hold, which still takes its 2 minutes once.

[Download BatchSequence.mo](BatchSequence.mo){ download="BatchSequence.mo" }

## Batch by a sequence with branches {#batchbranches}

![The BatchBranches diagram: on the left the sequence from top to bottom, Idle, the start, Fill with its two transitions (full, or the fill's timeout to Fault), the parallel branches Dwell and Heat, their join, Drain and the way back to Idle; on the right tank T730 with its stirrer and heater, the fill valve with its drive at its top, drain pump P732 with its drive at its bottom, the level and temperature switches](../img/examples/BatchBranches.png)

**The plant.** Tank T730 as in the step chain's batch (2 m, 1 m², 150 kW, a stirrer), filled through V731 and drained by P732. The batch is a [sequence](../how-to/interlocks-and-sequences.md#a-sequence-with-branches) of steps and transitions, drawn as an SFC from top to bottom. The operator's start at 10 s leaves Idle for Fill. Fill has two transitions: full (`lsh730.Above`), or not full within 10 minutes (WaitTime 600 s) to Fault, an end step. The full tank's is the step's first transition, so it wins should both hold at once. Full, the transition opens two parallel branches: Heat (the heater on until 60 °C, `ti730.Above`) and Dwell (at least 5 minutes). Their join waits for both, then Drain runs the pump down to 0.1 m (`lsl730.Below`), and the sequence is back in Idle. The conditions are written at the transitions; each step's Active drives its actuator.

**What it shows.** Branches as an SFC has them, a choice of two transitions and parallel branches with their join, in blocks that run as a PLC's cycle runs them, every 0.1 s. Export the sequence as code and it runs alike on the PLC. The Check tests its net: no branch lost, no join that never fires, no step it cannot reach.

**Try it.** Set t3's WaitTime to 100 s in the design: the fill takes longer, so the sequence ends in Fault and FAULT730 comes on. Set Drain's nOut to 2 and Check: Drain's second port is open, and the Check says which transition to connect there or which nOut to set.

**What you should see.** Fill from 10.1 s: the valve opens within 10 s, the level rises 2.78 mm a second and passes 0.5 m at 177 s. Heat and Dwell from then on. Dwell is done at 477 s and waits in Dwelt. The heater warms the 499 kg by 45 K in some 640 s (499 kg × 4.184 kJ/(kg·K) × 45 K over 150 kW is 626 s, the rest the valve's closing and the water's mixing). At 60 °C, at 820 s, Hot is passed in a cycle, as the join's other step has long been active: Drain, the pump drains 4.3 kg/s, and at 0.1 m, at 918 s, the sequence is back in Idle.

[Download BatchBranches.mo](BatchBranches.mo){ download="BatchBranches.mo" }

## Batch with a superstate and an emergency stop {#batchabort}

![The BatchAbort diagram: on the left the sequence from top to bottom, Idle, the start, the superstate Production drawn as a step with a small chain in it, Drained and the way back to Idle; beside Production the emergency stop's transition at its abort port, Stopped and the acknowledgement back to Idle; on the right tank T730 with its stirrer, heater, fill valve and drain pump as in BatchBranches](../img/examples/BatchAbort.png)

**The plant.** BatchBranches' tank, valve, heater and pump. Its batch is a [superstate](../how-to/interlocks-and-sequences.md#a-sequence-with-branches): **Create superstate…** made Fill, the fill's timeout to Fault, Heat and Dwell in parallel, their join and Drain the class BatchProduction, one level deeper. Outside, Production is a step between the start and Drained. The transition at its abort port is the emergency stop, from `stop730`. The step after it is Stopped, and the acknowledgement `ack730` leads back to Idle.

**What it shows.** A superstate aborted as a whole. The emergency stop fires from whichever of Production's steps are active, here Heat and Dwell together, and goes before every transition inside it. In that cycle all of them are left: the heater, the valve and the pump are off at once, without a transition of their own to Stopped. Started again, Production begins at its first step.

**Try it.** Open BatchProduction (its context menu, Open class): its steps each have Reset = Abort. Remove it from Heat and Check: the Check names Heat, which the stop would no longer leave. Set stop730 to `time >= 100 and time < 101`: the stop comes during the fill, and the valve shuts. Opening the example again writes its files afresh, BatchProduction's too: to keep a change, save the diagram and its class in a folder of your own.

**What you should see.** Fill from 10.1 s, Heat and Dwell from 176.6 s, as in BatchBranches. The stop at 400 s: Stopped from 400.1 s, heater, valve and pump off, the tank at 0.51 m and part warmed. The acknowledgement at 500 s: back to Idle. The start at 520 s: Production again, Fill passed at once (the tank is still full), Heat and Dwell, the drain from 940.1 s, Idle from 1037.6 s with the tank at 0.1 m.

[Download BatchAbort.mo](BatchAbort.mo){ download="BatchAbort.mo" } and its superstate, beside it: [Download BatchProduction.mo](BatchProduction.mo){ download="BatchProduction.mo" }

## Filtration station with backwash {#filtrationstation}

![The FiltrationStation diagram: in the middle the waste water tank VA1 with its stirrer, pump PL1, check valve VH4, the filter FL1, butterfly valve AF3 and the process water tank VE2, below it pump PL2 with the 3-way ball valve VV6, check valve VH5 and the hand valve VV7 to the downstream station; above it the compressed air through solenoid valve MB1, the proportional pressure regulator VC1, pressure sensor BP1 and check valve VH12 with the pressure controller PIC BP1; top left the rinse's step chain with its timers, bottom left the filtering's step chain, the overflow relay and the pumps' power](../img/examples/FiltrationStation.png)

**The plant.** The filtration station of a process training plant, its P&ID as built. Two tanks of 10 l: VA1 holds the dirty water (its stirrer AG4 keeps the dirt up), VE2 the filtered water. Filtering, the pump PL1 takes VA1's water through the check valve VH4 and the filter FL1, past the open butterfly valve AF3, into VE2; the filter's cake grows with each litre (FL1_DIRT, 40 per m³). Rinsing, the gate valve SM2 opens and AF3 closes (one relay, KF4), the 3-way ball valve VV6 turns to the filter, and the pump PL2 pushes VE2's water back through VH5 and the filter into VA1. Then compressed air knocks the cake off: the solenoid valve MB1 lets 6 bar onto the proportional pressure regulator VC1 (0 to 2 bar for 0 to 10 V), whose air goes through the check valve VH12 into the wet filter; its pressure, measured by BP1, is controlled by PIC BP1 with the operator panel's defaults, Kp 0.5 (% per % of 0 to 2 bar), Ti 2 s, Td 0. The capacitive sensors BG2 to BG5 (VA1 at 0.2 and 6 l, VE2 at 0.5 and 6 l), the float switches SG10 and SG11 that cut both pumps' power through the overflow relay KF10 above 9 l, and the valves' position switches SG6/BG7 (AF3 open, SM2 closed) and SG8/BG9 (AF3 closed, SM2 open) are the station's own. The operator's START, STOP and MODE_RINSE and the recipe's pressures are inputs.

Two step chains are the program. Filtering: PL1 and the stirrer run until VA1 is empty (BG3) or VE2 full (BG4); while a downstream station reports ready (DOWNSTREAM_READY), PL2 pumps the filtered water on to it through VV6 and the hand valve VV7, as long as VE2 has any (BG5). Rinsing: 1 the valves switch over, until SG8/BG9; 2 PL2 fills the filter for 3 s; 3 air at the prerinse's 500 mbar for 10 s; 4 air at the recipe's pressure for its time (recipe A 600 mbar 30 s, B 800 mbar 50 s, C 1000 mbar 90 s); 5 air off, PL2 off, and 1 s later (an OffDelay on KF4: the pump stands before the valves move) the valves back, until SG6/BG7. PL2 stops early if VE2 falls below BG5, so it never runs dry.

**What it shows.** A whole training station as virtual commissioning needs it: the plant with its sensors and interlocks as wired, and the PLC program's sequences and controller beside it. The filter's [Backwash](../reference/library.md#filter) input knocks the cake off as the air's flow says (10 per kg/s of air), so the recipes clean differently: the more pressure and time, the cleaner. The air's way through the wet filter back to VA1 is drawn as its own net (a nozzle against the filter's water); the tanks' size, the pumps' curves and the filter's Kvs are assumptions where the station's documentation gives none.

**Try it.** Plot PI_BP1, `pic_bp1.SP`, `pic_bp1.Y` and `fl1.Clogging` together. Set RECIPE_P to 1000 and t_recipe's T to 90 s (recipe C): the cake goes almost entirely. In Real time, after the rinse, switch MODE_RINSE off and START off and on again: the filter runs VA1's water back into VE2. Raise FL1_DIRT to 200: the filter clogs within a few litres and PL1 slows down. Switch DOWNSTREAM_READY on while it filters: PL2 takes the filtered water on, and VE2 stays near its lower sensor.

**What you should see.** The run rinses the half clogged filter (Clogging 0.5) once. The valves are switched over at 2 s, PL2 pushes VE2's water back through the filter from 2 s on (7.7 l/min at first, 9 l/min later, as the cake goes), and from 5 s the air blows. The pressure rises slowly, as a PI controller on a lag does: 402 mbar at the end of the prerinse (15 s), 571 mbar 10 s into the recipe, 600 mbar by 45 s, without overshoot, the controller then at 31 % (VC1 holds its set point: 600 of 2000 mbar). The cake comes off as e^-1.42: Clogging falls to 0.15. PL2 stops at 40 s, when VE2 is down to 0.5 l (BG5); at 45 s the air goes off, the valves follow 1 s later, and at 48 s they are back and the rinse is done: 5.6 l are in VA1 again. Filtering 6 l with a clean filter takes 34 s: PL1 starts at 10.7 l/min and slows to 9.7 l/min as the cake grows, and the filter is 21 % clogged after the 5.8 l (1 − e^(−40 × 0.00577)). With the filter half clogged PL1 manages 7.7 l/min. If BG4 failed, SG11 would cut PL1's power at 9 l in VE2, and nothing spills. With the downstream station ready, 5.5 of the 6 l go on to it while the filter runs: PL2 starts and stops around BG5's 0.5 l in VE2, and the filter ends after 35 s, with VA1 empty.

[Download FiltrationStation.mo](FiltrationStation.mo){ download="FiltrationStation.mo" }
