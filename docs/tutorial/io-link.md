# IO-Link devices on a simulated master

In this tutorial a tank's sensor and its feed valve become IO-Link devices on a PLC's IO-Link master. pn-device-sim, our PROFINET IO device simulator, plays the master and the two devices; fabelica plays the tank behind them. The PLC sees the master on PROFINET as it would see the real hardware, and the devices' values in their units come from the running model. It takes about twenty minutes, and the PLC is optional: without one, pn-device-sim's demo network stands in for it.

!!! note "Teaching only"
    pn-device-sim is no PROFINET device: it is meant for university and teaching use, on a lab network or with the PLC on the same computer.

## What you need

- **fabelica** and **pn-device-sim** on the same computer.
- **The GSDML file of an IO-Link master** that follows the PROFINET IO-Link profile, from its manufacturer. pn-device-sim brings none: it simulates the master your file describes.
- **A PLC**, if you want to close the loop: a soft PLC on the same computer will do (see [Test an exported controller on a PLC](../how-to/plc-in-the-loop.md)).

## 1. The master and its two devices

The two devices here are made up, described by their channels in the rig file instead of an IODD: port 1 a sensor with a temperature, a distance and a switching output; port 2 a proportional valve with its position and an error flag in, its set point and enable out.

Save this as `rig.json` in a folder of its own, and the master's GSDML file as `gsdml/master.xml` beside it (pn-device-sim's source has this rig as `examples/iolink-master`). The station takes the file's first head module; if the file does not fix the IO-Link module in slot 1, name it in `slots` as the file does (pn-device-sim's page lists the modules: **Configure**, **Add station**).

```json
{
  "interface": "demo",
  "stations": [
    {"name": "iolm-1", "gsdml": "gsdml/master.xml"}
  ],
  "ioLinkPorts": [
    {"port": 1, "name": "Temperature and distance sensor", "pdInBits": 32, "channels": [
      {"id": "1.in.0", "name": "Temperature", "bitOffset": 16, "bitLength": 16, "signed": true, "scale": 0.1, "unit": "°C"},
      {"id": "1.in.1", "name": "Distance", "bitOffset": 2, "bitLength": 14, "unit": "mm"},
      {"id": "1.in.2", "name": "Switching output", "bitOffset": 0, "bitLength": 1}
    ]},
    {"port": 2, "name": "Proportional valve", "pdInBits": 16, "pdOutBits": 16, "channels": [
      {"id": "2.in.0", "name": "Position", "bitOffset": 1, "bitLength": 15, "scale": 0.1, "unit": "%"},
      {"id": "2.in.1", "name": "Error", "bitOffset": 0, "bitLength": 1},
      {"id": "2.out.0", "name": "Setpoint", "dir": "out", "bitOffset": 1, "bitLength": 15, "scale": 0.1, "unit": "%"},
      {"id": "2.out.1", "name": "Enable", "dir": "out", "bitOffset": 0, "bitLength": 1}
    ]}
  ]
}
```

Start it: `pn-device-sim rig.json`. Its page, `http://127.0.0.1:8099`, shows the master **iolm-1** exchanging data with the demo network's PLC, and a card for each device: the sensor's values at 0, the valve's set point at 0, as the demo PLC sends it. Real devices work the same with their IODD instead of `channels` (pn-device-sim's manual: *Simulate IO-Link devices*).

## 2. The tank in fabelica

Open the example **A tank's sensor and valve as IO-Link devices** (IOLinkTank, under *Measurement chains*). A tank, half full of water at 15 °C, is fed with warm water through the valve v1 and drains through an open outlet. Its signals at the edges are named after the devices' channels:

| Signal | Direction | The device's channel |
|---|---|---|
| Distance | out, mm | the sensor's 1.in.1: from the sensor, 2.1 m above the bottom, to the water |
| Temperature | out, °C | the sensor's 1.in.0 |
| Full | out, on or off | the sensor's switching output 1.in.2: above 1.6 m |
| Position | out, % | the valve's 2.in.0 |
| Setpoint | in, % | the valve's 2.out.0, which the PLC writes |
| Enable | in, on or off | the valve's 2.out.1, which the PLC writes |

## 3. Couple the tank to the devices

1. Switch to **Real time**, click **Coupling** and choose **PROFINET: stations of a pn-device-sim**, at `http://127.0.0.1:8099`.
2. Click **Browse** and open **iolm-1**: below the master's own channels are its ports, **Port 1: Temperature and distance sensor** and **Port 2: Proportional valve**. Open them.
3. Give each signal its channel: click the signal, then the channel. Or type it beside the signal, `station/p<port>:<channel>`:
    - Distance `iolm-1/p1:1.in.1`, Temperature `iolm-1/p1:1.in.0`, Full `iolm-1/p1:1.in.2`
    - Position `iolm-1/p2:2.in.0`, Setpoint `iolm-1/p2:2.out.0`, Enable `iolm-1/p2:2.out.1`
4. Click **OK**, set **Pacing** to 10× and **Run**.

![IOLinkTank in Real time, coupled: the Signals tab names each signal's device channel, iolm-1/p1:1.in.1 for the distance](../img/io-link/01-coupled.png)

The **Signals** tab shows each signal's channel, and the **Log** says `PROFINET: coupled to the stations at http://127.0.0.1:8099 every 50 ms`. On pn-device-sim's page the sensor's card now follows the tank: its temperature at 15 °C, its distance growing from 1100 mm as the tank drains, its switching output off. The demo PLC keeps the valve shut (set point 0, not enabled), so the valve's position stays at 0.

## 4. With a PLC

Replace the demo network by the PLC (pn-device-sim's manual: *Connect a soft PLC on the same computer*), and configure the master in the PLC's project as pn-device-sim's manual describes: the same GSDML file, the station name **iolm-1**, each port's submodule as the device's card names it. A device card's link **Function block for the PLC (PLCopen XML)** exports a function block that decodes the device's bytes into its values, for the PLC's IDE to import.

A two-point level control is a few lines of Structured Text. The function blocks are named after the devices, their values after the channels: the sensor's `Distance_2` (its second channel), the valve's `Set_Setpoint_3` and `Set_Enable_4`. Each takes its port's input bytes, the device's data and the PQI byte, and the valve's gives the bytes of its output data; the addresses are those the PLC's project gives the ports.

```iecst
VAR
    sensor : FB_IOL_Temperature_and_distance_sensor_P1;
    valve : FB_IOL_Proportional_valve_P2;
    port1 AT %IB4 : ARRAY[0..4] OF BYTE;     (* port 1's input: 4 data bytes and the PQI *)
    port2 AT %IB9 : ARRAY[0..2] OF BYTE;     (* port 2's input: 2 data bytes and the PQI *)
    port2Out AT %QB4 : ARRAY[0..1] OF BYTE;  (* port 2's output: 2 data bytes *)
END_VAR

sensor(InByte0 := port1[0], InByte1 := port1[1], InByte2 := port1[2], InByte3 := port1[3], InByte4 := port1[4]);
IF sensor.Distance_2 > 900 THEN          (* level below 1.2 m *)
    valve.Set_Enable_4 := TRUE;
    valve.Set_Setpoint_3 := 80.0;
ELSIF sensor.Distance_2 < 600 THEN       (* level above 1.5 m *)
    valve.Set_Enable_4 := FALSE;
END_IF;
valve(InByte0 := port2[0], InByte1 := port2[1], InByte2 := port2[2]);
port2Out[0] := valve.OutByte0;
port2Out[1] := valve.OutByte1;
```

Run it, and run the tank again in fabelica: now the PLC's set point reaches the valve through the master, the tank fills and empties between the two levels, and the sensor's values the PLC reads come from the model. The PLC never sees fabelica: only its IO-Link master and the devices on its ports.

## What next

- [Couple to a PLC over PROFINET](../how-to/profinet.md#io-link-devices): the coupling's rules, a device's channels among a station's.
- pn-device-sim's manual: devices from their IODD, a device unplugged or in error, the PLC's configuration.
