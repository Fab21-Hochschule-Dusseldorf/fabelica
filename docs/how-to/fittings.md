# Use check valves, pressure reducers and filters

Some fittings act by themselves, without a drive or a signal: a check valve opens when the pressure pushes it, a pressure reducer throttles until its outlet is at its set pressure, a filter's pressure loss grows as it collects dirt. The Fabelica library has them as **CheckValve** and **PressureReducer** in `Process.Valves` and **Filter** in `Process.Fittings`. The [reference](../reference/library.md#processvalves) lists every parameter and connector, and each part's preview in the Component Library shows what it does.

| Part | What it does | Connect |
|---|---|---|
| **CheckValve** | flow from A to B only, once the pressure difference passes **OpeningPressure**; fully open **OpeningBand** above it | A and B in the line; **IsOpen** (its disc lifted) and **m_flow** (kg/s) to the PLC, if you like |
| **PressureReducer** | holds the pressure at B at **SetPressure** (bar, absolute), within its **ProportionalBand** | A and B in the line; **PressureOut** is its gauge; **SetPressure** a signal or a value in its properties |
| **Filter** | a pressure loss that grows with the dirt it collects | A and B in the line; **dP** (bar) to a LimitSwitch; **Clean** from the PLC |

## Check valves

A **CheckValve** is shut up to the pressure difference from A to B of its **OpeningPressure** (its spring), then opens in proportion over **OpeningBand** to its **Kvs**. Shut, and against the flow, it lets only its leak **Kv0** through. Its opening follows the pressure difference without switching, so it does not chatter, however slowly the pressure crosses its opening point. A partly open check valve takes about its opening pressure from the line, as a real one does.

A pump that stands lets water through forwards, as a real centrifugal pump does; its own check valve only stops the flow backwards. So where gravity would push water through a stopped pump (from a tank standing higher, or into a tank whose inlet lies above its level), put a CheckValve behind the pump with an **OpeningPressure** above that head: 2 m of water is 0.2 bar, so 0.3 bar holds it. The examples [CoolingWaterLoop](../examples/flow-and-pressure.md#coolingwaterloop) and [TankTransfer](../examples/tanks-and-levels.md#tanktransfer) do this; with an opening pressure below the head, the water runs through the stopped pump.

**StopValve** is a check valve without a spring: it opens at any pressure difference from A to B. It stops a flow backwards, not a head forwards.

A **DisplacementPump**, a gear, piston, diaphragm or hose pump, holds a head when it stands: its flow follows its **Speed**, forwards and with a negative speed backwards, **NominalMassFlow** at 100 %. The pressure it works against takes a share of it, its slip, all of full speed's flow at **StallPressure**; standing, it lets only that slip back. Against a shut valve or a tank run dry at its inlet it pulls the pressure there down, by as much as StallPressure at full speed; its flow then is what is left, none. It suits a metering pump and a laboratory rig's gear pump, as in the example [LevelFlowRig](../examples/tanks-and-levels.md#levelflowrig).

## Pressure reducers

A **PressureReducer** throttles by itself: closed while the pressure at its outlet B is at **SetPressure** or above, fully open at SetPressure − **ProportionalBand** and below, in proportion between. The more is drawn behind it, the further the outlet falls below the set pressure, within the band; once it is fully open, its **Kvs** limits the flow and the outlet falls further. Pressures are absolute, as everywhere in the Fabelica library: 4 bar is about 3 bar on a gauge.

**SetPressure** is an input: leave it open and set its value in the properties (3 bar unless you do), or connect a signal to change it in a run. **PressureOut** gives the outlet's pressure in bar.

Closed, the reducer leaks **Kv0**. With nothing drawn behind it, the outlet rises until that leak and what the consumers' closed valves leak are equal: keep its Kv0 below theirs (the default is a hundredth of a valve's), and the outlet stays at its set pressure. The example [BuildingWaterSupply](../examples/flow-and-pressure.md#buildingwatersupply) feeds a building from the mains at 6 bar through a reducer at 4 bar: 3.82 bar with one tap open, 3.60 with two, 4.00 with both shut.

## Filters

A **Filter** has the pressure loss of its **Kvs** when clean. Dirt closes the share **Clogging** of its free area, and its flow coefficient goes with the free area, Kv = Kv0 + (Kvs − Kv0) · (1 − Clogging). At the same flow, its pressure loss is the clean one over (1 − Clogging)²: twice the clean loss at 29 % clogged, four times at 50 %. Fully clogged it still passes its **Kv0**, so a pump or a fixed flow behind it meets a large pressure loss, not a wall.

Each cubic metre that passes from A to B closes the share **CloggingRate** (in 1/m³) of the area still free; the volume is counted at the density of what comes in at A. A flow backwards, from B to A, brings no dirt and takes none away. After V m³ from clean, Clogging is 1 − e^(−CloggingRate · V), and the pressure loss e^(2 · CloggingRate · V) times the clean one: it rises slowly at first, then steeply. CloggingRate is an input: set it in the properties, or connect a signal (dirtier water, a trainer's task). **CloggingStart** starts the filter dirty.

For a differential pressure alarm, connect **dP** to a LimitSwitch (Automation.Logic) with its UpperLimit at the alarm's value and a Hysteresis below it. A rising edge of **Clean** makes the filter clean again within a second: a backwash, or a new element, as the PLC or the operator commands it. Its dirt is a state of its own, so a run from a snapshot goes on with the dirt the snapshot holds. The example [CoolingWaterLoop](../examples/flow-and-pressure.md#coolingwaterloop) has a cooling water filter whose PDSH795 trips at 0.4 bar and goes off after a backwash.

There is no separate strainer: it is a Filter with a larger Kvs and a small CloggingRate.
