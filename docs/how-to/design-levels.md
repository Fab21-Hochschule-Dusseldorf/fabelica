# Plan a 4–20 mA loop: function, signal, current loop

A controller drives a valve. On a P&ID that is one line, *LIC101 → FV101*. For the PLC it is an analog output channel; for the electrician it is a current loop through a cable, a terminal strip and the positioner's input. fabelica shows the same connection at these levels: it simulates it as deep as you ask, and it plans the loop from a small standard of the project's. This is the first slice of [design levels](https://github.com/Fab21-Hochschule-Dusseldorf/fabelica/issues/43): one kind of connection, an analog output.

## The link: one block, three levels

Put an **OutputLoop** (Fabelica › Automation › Instrumentation) between the controller's output and the positioner's input. Its **Level** says how deep the connection is simulated:

| Level | Simulated | Y, what the positioner gets |
|---|---|---|
| **Function** (L0) | the value as it is | U |
| **Signal** (L1) | 4–20 mA: 4 mA at **RangeLow**, 20 mA at **RangeHigh**, held within 3.8 and 20.5 mA (NE 43); **WireBreak** or **ShortCircuit** leave the positioner without current | the value the positioner works out from its current; at rest (RangeLow) without current, **Fault** below 3.6 mA or above 21 mA |
| **Loop** (L2) | besides, the current loop: the output channel drives at most **CardVoltage** through the cable's two copper cores (**CableLength**, **CrossSection**) and the positioner's **Burden**; that caps the current | as Signal, from the capped current; **Limited** while the current asked for is more |

**Current** and **LoopResistance** are outputs too. The level is a parameter: set it on one link to look at that connection more closely while the rest stays ideal, or for all links at once in the **Loop plan** tab (*Simulate the links as Function, Signal, Loop*).

At Loop level, a long thin cable and a positioner of high input resistance show what they do: 2000 m of 0.5 mm² cores and 1000 Ω leave 21 V for 1140 Ω, at most 18.4 mA, and the valve opens to 90 % at most. The example [Level control through a 4-20 mA loop](../examples/measurement-chains.md#levelcontrolloop) has this loop.

## The loop plan

The **Loop plan** tab of the bottom panel lists every output link of the diagram with what a loop plan says of it:

- its designation in the three aspects of IEC 81346: the function (`=` the positioner's part), the product (`-AO` card and channel), the location (`+` the cabinet);
- the output card and channel, the two terminals, the cable (its type, length and cores);
- whether the card drives the signal's top, 20.5 mA, through the cable and the positioner, and if not, how far the valve still opens.

![The Loop plan tab of LevelControlLoop: one loop, fv101, with its designation, card and channel, terminals, cable, and whether the card drives it; the buttons that simulate all links as Function, Signal or Loop](../img/examples/LevelControlLoop-plan.png)

A click on a row selects its link in the diagram and opens what the row comes from. **Copy as CSV** puts the plan on the clipboard as a table, one loop a row: its designations, card and channel, terminals, cable and cores, whether the card drives it, its findings; a terminal and cable list to paste into a spreadsheet. The plan follows four rules, each named in it:

1. **Card and channel:** the loops, in the order of their names, fill the cards, as many channels a card as the standard says.
2. **Terminals:** two terminals a loop on the standard's strip, counted from its first terminal.
3. **Cable:** the shortest cable type of the standard that reaches the link's CableLength; a loop longer than any cable reaches gets the longest type, said so.
4. **The card's voltage:** 20.5 mA through the two cores of the planned cable and the positioner's Burden, against the link's CardVoltage.

The plan is a proposal and changes nothing in the diagram. Where the diagram says otherwise, it says so as a finding: a link that simulates other cores than the cable planned is told what the loop carries with its own cores, and which CrossSection would simulate the cable planned. The tab also lists what the plan does not check: polarity, isolation and an Ex barrier's resistance, the cable's voltage rating and its shield, the positioner's minimum current and its HART load, a card's derating with temperature.

## The project's standard

The standard is the folder's, in its `fabelica.json` under `standard`; **Settings › Loop plan standard** edits it. Each part left out takes the default:

| Key | Default | Is |
|---|---|---|
| `card` | `AO 8 × 4-20 mA` | the output card's type |
| `channels` | 8 | channels a card |
| `strip` | `X1` | the terminal strip |
| `first_terminal` | 1 | its first terminal |
| `cabinet` | `CAB1` | the location's designation |
| `cores` | `["white", "brown"]` | the + and − cores |
| `cables` | 0.75 mm² up to 300 m, 1.5 mm² up to 1000 m | each `{ "up_to_m": …, "type": "…", "cross_section": … }` |

The tab says which parts are the default's.

## On the command line

`fabelica --loop-plan model.mo` writes the plan as JSON, after the `standard` of the `fabelica.json` beside the model: `loops`, each with `designation`, `card`, `channel`, `terminals`, `cable`, `check` (`ok`, `says`, the resistance, the voltage needed, the highest current), `provenance` (the rule of each part) and `findings`; `unresolved` (a link not connected); `not_checked`; and `standard`, with `defaulted`.

## Limits

One kind of connection: an analog output. A transmitter's input loop has its own block, the [Transmitter](measurement-chains.md); fieldbus channels (PROFINET, IO-Link) are not planned. The plan is read only: what it proposes is not kept, and a hand's change of a planned terminal is not compared against a new plan. An AutomationML design file of the levels and a semantic zoom of the diagram come later.
