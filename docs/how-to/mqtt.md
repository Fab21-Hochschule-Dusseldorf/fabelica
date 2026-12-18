# Exchange messages over MQTT

In **Real time** a model can send and receive messages over an MQTT broker: a simulated station tells a fleet manager, a mobile robot, an IoT device or a dashboard what a real one would, and takes their messages. The model says what it exchanges, with blocks; the Coupling says which broker.

## Put the blocks in the model

The blocks are in **Automation → MQTT**. They may stand anywhere in the model, inside a station's class too, and each names its topic.

| Block | Does |
|---|---|
| **Subscribe** | Y: the last message's value on Topic, a number; Count: how many messages came |
| **SubscribeBoolean** | Y: true where the last message is `true`, `on` or a number above 0.5 |
| **Publish** | sends U on Topic when it changed, and once at the start |
| **PublishBoolean** | sends U as `true` or `false` |
| **Connection** | Connected: while the run is connected to the broker |

- **Topic**: a Subscribe's may be a filter: `+` one level, `#` all levels below (`line/+/order`).
- **Field**: the messages are JSON objects, the value at this field (`state`, `order.id` for one inside another; a Publish sends `{"order": {"id": 7}}` for it). Empty: the message itself, `4.5` or `true`.
- **QoS**: 0, at most once; 1, at least once (the broker confirms it).
- **Retain** (Publish): the broker keeps the last message for those who subscribe later.

Each message counts, two equal ones in a row too: react to `change(sub.Count)`, not to a change of Y. A counter published sends one message each time it counts, so a Publish of a TriggeredAdd's count is a command sent once per pulse.

A value that changes at every step is sent at every step, one message each Interval: put a sampler before the Publish to send less.

## Set the broker

![The Coupling dialog with MQTT on: the broker's address, the client ID, a login, the status topic](../img/mqtt/dialog.png)

1. In **Real time**, click **Coupling** and turn on **MQTT** (OPC UA and PROFINET may stay on beside it).
2. **Broker**: `mqtt://host:1883`, or `mqtts://host:8883` for TLS (the broker's certificate is checked against the computer's).
3. **Client ID**: empty, fabelica makes one; two clients of one ID push each other out of the broker.
4. **User** and **Password**, where the broker asks for a login. The password is kept until fabelica quits, in no file: after a restart a run with a user and no password does not start until you type it again.
5. **Status topic**, optional: `online` (retained) once connected, `offline` at the run's end and, as the broker's last will, when it loses the connection.
6. Click **OK** and run.

The **Log** says `MQTT: broker …, subscribed to …; publishing …`, then `MQTT: connected to … at … s`. The run starts at once and does not wait for the broker: until the connection is up a Subscribe's Y is 0 and Connected false. A lost connection is tried again each second. At the end the Log counts the messages received and sent.

A subscription the broker refuses (its access rules) is said in the Log, once. A Publish's NaN or infinity is not sent; one the broker cannot take yet (no connection, its queue full) is sent once the connection is back.

One run at a time is coupled, as with OPC UA and PROFINET: a run started in another window with MQTT on takes it over, and the first one's Log says so.

With MQTT off, a model with MQTT blocks still runs: nothing is sent, and the Log says so.

## When messages are taken

The run takes the messages that came at the start of each of its steps (its Interval) and sends the Publish blocks' values as the step before ended them, never from inside the equations. A message's time in the model is therefore the next step's start: an Interval of 0.02 s is within 20 ms.
