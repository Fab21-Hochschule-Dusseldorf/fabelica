# Mixtures and reactions

Plants on the Fabelica library's liquid mixture of A, B, C, D and I: a reactor dosed, heated and drained, and a distillation column. See [Simulate mixtures and reactions](../how-to/mixtures-and-reactions.md).

## Semi-batch reactor {#semibatchreactor}

![The SemiBatchReactor diagram: the feed tank with its agitator and electric jacket, dosing pump P803 with its pulse drive, the reactor with its heating jacket and hot water valve, its temperature and level indicated, drain valve V803 with its pulse drive; pulse sources beside each drive](../img/examples/SemiBatchReactor.png)

**The plant.** The feed tank T803 (1 m³, 80 % full of A) is stirred and kept warm by its electric jacket (E803_Q, 30 kW). The dosing pump P803 doses A into the reactor R803 (2 m³ under a gas cushion of 1.2 bar, 30 % full of B in its solvent I), where A + B react to C, giving off 300 kJ per kg of A. Hot water of 80 °C through the valve TV803 heats the reactor's jacket. The drain valve V803 empties the reactor. The pump and the drain valve have pulse drives, and the pulses come from sources beside them: the pump starts at 120 s and stops at 420 s; the valve opens at 900 s, stops at 905 s half way, and closes at 1100 s.

**What it shows.** A [StirredTankReactor](../reference/library.md#stirredtankreactor) on the mixture, semi-batch: what is dosed thins and feeds the reaction. And pulse drives, as a PLC's start and stop commands would drive them.

**Try it.** Plot `r803.xA`, `r803.xB` and `r803.xC`: A rises while it is dosed and is used up, C grows. Close the hot water valve, TV803_Y to 0: the reactor ends at 40 °C instead of 57 °C. Change a pulse's time in its BooleanExpression, as a sequence would.

**What you should see.** In the first 119 s the jacket warms the feed tank by 1.07 K. The pump runs from 120 s to 420 s and stands before and after, dosing some 300 kg of A, which thins the reactor's inert accordingly. The jacket gives 2 kW per K it is warmer than the reactor. The drain valve is at 30 % at 903 s, at 50 % from 905 s and shut again at 1106 s, and the level has fallen by more than 0.1 m. At the end more than half of the reactor's liquid is C, above 40 °C, and its fractions add up to 1.

[Download SemiBatchReactor.mo](SemiBatchReactor.mo){ download="SemiBatchReactor.mo" }

## Distillation column {#distillationcolumn}

![The DistillationColumn diagram: the feed through valve FV806 into the column, its condenser with cooling water, its reboiler with hot water through valve TV806, the reflux valve, distillate and bottoms through their hand valves, the levels and the top temperature indicated](../img/examples/DistillationColumn.png)

**The plant.** A feed of 40 % A and 60 % B (60 °C, 3 bar) runs through the feed valve FV806 into the column C806. Its reboiler is heated by hot water (125 °C) through the valve TV806, its condenser cooled by cooling water (20 °C); the reflux is set by its valve RV806_Y. Distillate and bottoms run off by gravity through their hand valves. LI806 and LI807 indicate the levels of the reflux vessel and the sump, TI806 the temperature at the top tray.

**What it shows.** The [Column](../reference/library.md#column), a shortcut model: its reflux vessel and sump are tanks, its trays a steady split (see [What is simplified](../explanation/library.md#what-is-simplified)). At its operating point it splits the feed into a distillate of 90 % A and bottoms of 10 % A.

**Try it.** Open the reflux valve, RV806_Y from 32 to 40 %: the distillate gets purer (96.7 % A) and less (0.15 kg/s instead of 0.19), the bottoms take more A, and the top cools by 2 K. Throttle the heating, TV806_Y to 55 %: the boil-up falls to 0.53 kg/s, less distillate comes off, and the bottoms keep 16 % A instead of 10.

**What you should see.** 0.5 kg/s of feed become 0.1875 kg/s of distillate at 90 % A and 0.3125 kg/s of bottoms at 10 % A: D/F = (0.4 − 0.1)/(0.9 − 0.1) = 0.375, and what comes in as A goes out as A. The reflux is 0.375 kg/s, the boil-up the distillate plus the reflux, and the reboiler takes 1175 kW. The levels hold from 900 s on, and the top tray is at 68.5 °C.

[Download DistillationColumn.mo](DistillationColumn.mo){ download="DistillationColumn.mo" }
