# Simulate mixtures and reactions

The Fabelica library's reactor and column work on a liquid mixture, `Fabelica.Media.LiquidMixture`: the components A, B, C, D and I (inert), with one density (997.337 kg/m³) and one heat capacity (4.18 kJ/(kg·K)) for all. Its mass fractions are written in that order, `{A, B, C, D, I}`; without any, the liquid is all I.

## Make a net a mixture

1. Place a **NetMedium** (Fabelica.Process.Net) and connect it to any fluid port of the net (see [Connect parts and set the medium](connect-and-media.md#give-a-fluid-net-its-medium)).
2. Select it and choose **Liquid mixture of A, B, C, D, I** in its **Medium** list. fabelica writes the mixture into every part of the net (in the text: `redeclare package Medium = Fabelica.Media.LiquidMixture`).
3. Give the mixture where it comes from:
    - a **PressureBoundary** feeds what its **X** says, such as `{0.5, 0.5, 0, 0, 0}` for half A, half B;
    - a tank starts with its **XStart**.

    The fractions add up to 1.

A reactor or a column in a net of a pure medium is marked red before a run: *… needs a mixture (its components: Fabelica.Media.LiquidMixture) …*.

## Run a reaction in a StirredTankReactor

`Fabelica.Process.Reactors.StirredTankReactor` is a stirred tank reactor: closed, over a gas cushion, its liquid the mixture. A and B react to C (and D) at first order in each.

1. Place it and connect its ports `N[1]`, `N[2]` …: their number is **NumberOfPorts**, their heights over the bottom **PortHeights**. Measuring points `M[i]` (**NumberOfMeasuringPoints**, **MeasuringPointHeights**) go to indicators.
2. Choose **Reaction**, one of eight schemes from `Fabelica.Process.Reactors.ReactionScheme.AB_C` (A + B > C) to `Fabelica.Process.Reactors.ReactionScheme.A2B_C2D` (A + 2B > C + 2D).
3. Set the rate: **RateConstant** and the activation energy **ActivationEnergy**; for a back reaction **RateConstantBack** and **ActivationEnergyBack** (0: none). The rate is in kg of A per m³ and second, its temperature in °C:

    r = RateConstant · xA · xB · exp(−ActivationEnergy / (R · T)) · CatalystActivity / 100, less the back reaction

4. Set **ReactionEnthalpy**, in kJ per kg of A converted: negative for an exothermic reaction, which heats the liquid.
5. Set where it starts: **LevelStart**, **TemperatureStart**, **PressureStart** (its gas cushion) and **xA_Start** … **xI_Start**.
6. Its inputs: **Q**, the heat into the liquid in kW (negative: cooling), and **CatalystActivity** in % (100 if left open).

During a run, plot or watch in its faceplate `level`, `T`, `p_gas`, the fractions `xA` … `xI`, the rate `r` and the reaction's heat `Q_reaction`. In the Component Library its preview shows a batch of A and B reacting to C at 50 °C.

## Separate the mixture in a Column

`Fabelica.Process.Separators.Column` is a shortcut model of a distillation column. It splits all five components by their boiling points: A is the light key, B the heavy key, C, D and I go where their boiling points lie. The reflux vessel and the sump are real tanks; tray holdup and flooding are not modelled.

1. Connect its ports: **F** the feed, **D** the distillate (from the reflux vessel), **B** the bottoms (from the sump), **I** what the condenser does not condense. The feed's net is the mixture.
2. Connect its condenser's cooling water (**CoolingIn**, **CoolingOut**) and its reboiler's heating medium (**HeatingIn**, **HeatingOut**): each is a net of its own, constant-property water unless a NetMedium there says otherwise.
3. Set the boiling points at the column's pressure: **BoilingPointLight** (A), **BoilingPointHeavy** (B) and **BoilingPointsOther** for C, D and I (by default the heavy key's: they go down with B).
4. Set the operating point the separation is calibrated at: **DesignFeed**, **DesignFeedFraction**, **DesignDistillateFraction**, **DesignBottomsFraction**, **DesignReflux**, **DesignBoilup**, **DesignReboilerDuty**. More reflux than there makes the split sharper; **MaxSplit** limits it.
5. Set the condenser: **CondenserArea**, **CondenserK** and **MinTemperatureDifference**. A component boiling below the cooling water's temperature plus MinTemperatureDifference is not condensed, nor what is beyond the condenser's area: that leaves at **I**.
6. Steer it with its inputs **RefluxSpeed** (the reflux pump) and **RefluxPosition** (the reflux valve), both in % and 100 if left open. Its boil-up follows from the reboiler's duty.

Connect **I** to where the vapour goes. If nothing takes it there, a check valve puts it into the reflux vessel, so the mass balance holds.

Its measuring outputs **RefluxVessel**, **RefluxFlow**, **Bottom** and **Measurement[i]** (trays by **MeasuringPointTrays**) go to indicators. Watch `xD` and `xB` (A in the distillate and the bottoms), `X_D` and `X_B` (all five), `T_top`, `Q_Reb`, `Q_Cond`, `m_flow_I` and `CondenserOverloaded`.

The examples [SemiBatchReactor](../examples/mixtures-and-reactions.md#semibatchreactor) and [DistillationColumn](../examples/mixtures-and-reactions.md#distillationcolumn) run a reactor and a column on the mixture. For each parameter see the [reference of the Fabelica library](../reference/library.md).
