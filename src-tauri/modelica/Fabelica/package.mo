package Fabelica "Library for virtual commissioning in seven fields: the plant's process parts (Process), heat losses, walls, radiators and rooms (Thermal), drives, controllers, interlocks and measurement chains (Automation), a station's moving parts in 3D (Handling), what sits at a microcontroller's pins (Electronics), the media of its nets (Media), signal connectors (Interfaces); units: bar, degC, %, m3/h, mm, kW, kg/s; on Modelica.Fluid and Modelica.Media, the medium of a net set by its NetMedium"
  package Interfaces "Signal connectors (the fluid and heat ones are Modelica.Fluid's and Modelica.Thermal's)"
    connector RealInput = input Real "Analog signal in" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {37, 99, 235}, fillColor = {37, 99, 235}, fillPattern = FillPattern.Solid)}), __fabelica(placedWith = "start = 0, min = 0, max = 100"));
    connector RealOutput = output Real "Analog signal out" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {37, 99, 235}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    connector BooleanInput = input Boolean "Binary signal in" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {124, 58, 237}, fillColor = {124, 58, 237}, fillPattern = FillPattern.Solid)}));
    connector BooleanOutput = output Boolean "Binary signal out" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {124, 58, 237}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    connector IntegerOutput = output Integer "Integer signal out (a step's number)" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {14, 116, 144}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    connector MeasureOut "A measuring point's values: level in m, pressure in bar, temperature in degC, mass flow in kg/s"
      output Real L(unit = "m") "Level";
      output Real p(unit = "bar") "Pressure";
      output Real T(unit = "degC") "Temperature";
      output Real F(unit = "kg/s") "Mass flow";
      output Real D(unit = "kg/m3") "Density";
      output Real H(unit = "m") "Height of its vessel (a pipe's: 0)";
      annotation(Icon(graphics = {Ellipse(extent = {{-100, 100}, {100, -100}}, lineColor = {37, 99, 235}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    end MeasureOut;
    connector MeasureIn "A measuring point's values, read"
      input Real L(unit = "m") "Level";
      input Real p(unit = "bar") "Pressure";
      input Real T(unit = "degC") "Temperature";
      input Real F(unit = "kg/s") "Mass flow";
      input Real D(unit = "kg/m3") "Density";
      input Real H(unit = "m") "Height of its vessel (a pipe's: 0)";
      annotation(Icon(graphics = {Ellipse(extent = {{-100, 100}, {100, -100}}, lineColor = {37, 99, 235}, fillColor = {37, 99, 235}, fillPattern = FillPattern.Solid)}));
    end MeasureIn;
  end Interfaces;

  package Media "Media of the library's nets beside the MSL's: a liquid mixture, a thermal oil, refrigerants (R134a, R410A)"
    package LiquidMixture "Liquid mixture of the components A, B, C, D and I (inert), for the reactor and the column: one density and one heat capacity for all (LiquidDensity, CpLiquid); its mass fractions X in the order A, B, C, D, I"
      extends Modelica.Media.Interfaces.PartialMixtureMedium(mediumName = "LiquidMixture", substanceNames = {"A", "B", "C", "D", "I"}, singleState = true, reducedX = false, fixedX = false,
        reference_X = {0, 0, 0, 0, 1}, ThermoStates = Modelica.Media.Interfaces.Choices.IndependentVariables.pTX,
        Temperature(min = 200, max = 600, start = 293.15, nominal = 300), AbsolutePressure(start = 1e5, nominal = 1e5));
      constant Real LiquidDensity(unit = "kg/m3") = 997.337 "Density of the liquid";
      constant Real CpLiquid(unit = "J/(kg.K)") = 4180 "Specific heat capacity of the liquid (4.18 kJ/(kg.K))";
      constant Real T0(unit = "K") = 273.15 "Where its enthalpy is 0";
      redeclare record extends ThermodynamicState "Pressure, temperature, mass fractions"
        AbsolutePressure p;
        Temperature T;
        MassFraction X[nX];
      end ThermodynamicState;
      redeclare model extends BaseProperties(final standardOrderComponents = true, p(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default), T(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default), Xi(each stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default)) "(its states p, T, Xi, as the MSL asks of a medium: else the start values of a volume are lost)"
      equation
        d = LiquidDensity;
        h = CpLiquid*(T - T0);
        u = h;
        R_s = 0;
        MM = 0.018;
        state.p = p;
        state.T = T;
        state.X = X;
      end BaseProperties;
      redeclare function extends setState_pTX
      algorithm
        state := ThermodynamicState(p = p, T = T, X = X);
      end setState_pTX;
      redeclare function extends setState_phX
      algorithm
        state := ThermodynamicState(p = p, T = T0 + h/CpLiquid, X = X);
      end setState_phX;
      redeclare function extends setState_psX
      algorithm
        state := ThermodynamicState(p = p, T = T0*exp(s/CpLiquid), X = X);
      end setState_psX;
      redeclare function extends setState_dTX
      algorithm
        state := ThermodynamicState(p = 1e5, T = T, X = X);
      end setState_dTX;
      redeclare function extends density
      algorithm
        d := LiquidDensity;
      end density;
      redeclare function extends temperature
      algorithm
        T := state.T;
      end temperature;
      redeclare function extends pressure
      algorithm
        p := state.p;
      end pressure;
      redeclare function extends specificEnthalpy
      algorithm
        h := CpLiquid*(state.T - T0);
      end specificEnthalpy;
      redeclare function extends specificInternalEnergy
      algorithm
        u := CpLiquid*(state.T - T0);
      end specificInternalEnergy;
      redeclare function extends specificHeatCapacityCp
      algorithm
        cp := CpLiquid;
      end specificHeatCapacityCp;
      redeclare function extends specificHeatCapacityCv
      algorithm
        cv := CpLiquid;
      end specificHeatCapacityCv;
      redeclare function extends dynamicViscosity
      algorithm
        eta := 1e-3;
      end dynamicViscosity;
      redeclare function extends thermalConductivity
      algorithm
        lambda := 0.6;
      end thermalConductivity;
    end LiquidMixture;
    package ThermalOil "Thermal oil, incompressible, of constant properties (a mineral heat transfer oil near 50 degC)"
      constant Real CpOil(unit = "J/(kg.K)") = 2200 "Specific heat capacity";
      constant Real DensityOil(unit = "kg/m3") = 870 "Density";
      constant Real ViscosityOil(unit = "Pa.s") = 0.02 "Dynamic viscosity";
      final constant Modelica.Media.Interfaces.Types.Basic.FluidConstants[1] oilConstants(each chemicalFormula = "", each structureFormula = "", each casRegistryNumber = "", each iupacName = "thermal oil", each molarMass = 0.3);
      extends Modelica.Media.Interfaces.PartialSimpleMedium(mediumName = "ThermalOil", cp_const = CpOil, cv_const = CpOil, d_const = DensityOil, eta_const = ViscosityOil, lambda_const = 0.13, a_const = 1400, T_min = 253.15, T_max = 593.15, T0 = 273.15, MM_const = 0.3, fluidConstants = oilConstants);
    end ThermalOil;
    package R134a "R134a (1,1,1,2-tetrafluoroethane), simplified for refrigeration cycles: saturation after Antoine, saturated liquid and vapour cubic in the saturation temperature, the superheated vapour's temperature, entropy and density over its enthalpy above the dew line and ln p; fitted to the reference equation of state (Tillner-Roth and Baehr, CoolProp) from -25 to 65 degC (0.9 to 19 bar) and up to 80 kJ/kg above the dew line, within 0.3 % in pressure and 0.15 kJ/kg in enthalpy; its viscosity fitted to the reference correlation (Huber, Laesecke and Perkins, as CoolProp has it): at saturation within 0.3 %, the superheated vapour's within 1 %, the liquid's subcooled by up to 30 K at up to 18 bar (the saturated liquid's at its temperature) within 2 %, some 3 % beyond (scripts/r134a_fit.py --check); the liquid's enthalpy that of the saturated liquid at its temperature; IIR reference (h' = 200 kJ/kg, s' = 1 kJ/(kg.K) at 0 degC); states p and h"
      extends Modelica.Media.Interfaces.PartialTwoPhaseMedium(mediumName = "R134a", substanceNames = {"R134a"}, singleState = false, onePhase = false, smoothModel = true,
        ThermoStates = Modelica.Media.Interfaces.Choices.IndependentVariables.ph, fluidConstants = r134aConstants, h_default = 4e5,
        SpecificEnthalpy(start = 4e5, nominal = 4e5), AbsolutePressure(start = 3e5, nominal = 1e6), Temperature(start = 273.15, nominal = 300), Density(start = 10, nominal = 100));
      constant Modelica.Media.Interfaces.Types.TwoPhase.FluidConstants[1] r134aConstants(each chemicalFormula = "CF3CH2F", each structureFormula = "1,1,1,2-tetrafluoroethane", each iupacName = "tetrafluoroethane", each casRegistryNumber = "811-97-2",
        each molarMass = 0.102032, each criticalMolarVolume = 0.102032/511.9, each criticalTemperature = 374.21, each criticalPressure = 4.0593e6, each triplePointTemperature = 169.85, each triplePointPressure = 389.56,
        each meltingPoint = 172.15, each normalBoilingPoint = 247.076, each acentricFactor = 0.32684, each dipoleMoment = 1.99, each hasCriticalData = true);
      constant Real compressibility(unit = "1/Pa") = 3e-9 "Of the liquid (its density otherwise that of the saturated liquid at its temperature)";
      redeclare record extends ThermodynamicState "Pressure and specific enthalpy"
        AbsolutePressure p "Pressure";
        SpecificEnthalpy h "Specific enthalpy";
      end ThermodynamicState;
      redeclare model extends BaseProperties(p(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default), h(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default)) "(what Modelica.Fluid's sources and volumes ask of a medium: a net of R134a may end in a PressureBoundary or FlowBoundary)"
      equation
        T = T_ph(p, h);
        d = d_ph(p, h);
        u = h - p/d;
        MM = 0.102032;
        R_s = Modelica.Constants.R/MM;
        state.p = p;
        state.h = h;
        // (state.phase, which nothing here reads, is left unset: with `state.phase = 0` rumoca does not
        // come back from a model with a pipe on this medium, checked 2026-11-18)
        sat.psat = p;
        sat.Tsat = tsat(p);
      end BaseProperties;
      function tsat "Saturation temperature in K at p in Pa (Antoine)"
        input Real p;
        output Real T;
      algorithm
        T := 2185.31575/(9.97386757 - log(max(p, 1e3)/1e5)) - (-27.6251174);
      end tsat;
      function hl "Saturated liquid's specific enthalpy in J/kg"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e3*(200.018337 + t*(1.34086569 + t*(0.00128238397 + t*(1.11704464e-05))));
      end hl;
      function hv "Saturated vapour's specific enthalpy in J/kg"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e3*(398.575699 + t*(0.587241314 + t*(-0.000985278445 + t*(-1.67918677e-05))));
      end hv;
      function sl "Saturated liquid's specific entropy in J/(kg.K)"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e3*(1.0000382 + t*(0.0048836721 + t*(-4.58892028e-06 + t*(3.8305409e-08))));
      end sl;
      function sv "Saturated vapour's specific entropy in J/(kg.K)"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e3*(1.72704001 + t*(-0.000552381251 + t*(6.70984051e-06 + t*(-7.23619307e-08))));
      end sv;
      function dl "Saturated liquid's density in kg/m3"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := (1294.60225 + t*(-3.27913549 + t*(-0.00652168369 + t*(-9.93871401e-05))));
      end dl;
      function dv "Saturated vapour's density in kg/m3"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := exp(2.66927314 + t*(0.0349646477 + t*(-0.000124476072 + t*(7.00754418e-07))));
      end dv;
      function mul "Saturated liquid's dynamic viscosity in Pa.s"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := exp(-8.23028578 + t*(-0.0127759326 + t*(1.94558267e-05 + t*(-3.31116693e-07))));
      end mul;
      function muv "Saturated vapour's dynamic viscosity in Pa.s"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e-6*(10.7334672 + t*(0.035772303 + t*(5.8809522e-06 + t*(3.17051721e-06))));
      end muv;
      function vT "Superheated vapour: T - Tsat in K"
        input Real dh;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, -0.693147181), 3.40119738);
        Real X = min(dh, 100);
      algorithm
        y := X*(1.2855285 + L*(-0.177065579 + L*(0.0449985337 + L*(-0.0181655879))) + X*(-0.00132980762 + L*(0.00184870456 + L*(-0.000819523833 + L*(0.000234385257))) + X*(8.53851913e-07 + L*(-9.63026746e-06 + L*(5.20396187e-06 + L*(-1.32070563e-06)))))) + (dh - X)*(1.2855285 + L*(-0.177065579 + L*(0.0449985337 + L*(-0.0181655879))) + 2*X*(-0.00132980762 + L*(0.00184870456 + L*(-0.000819523833 + L*(0.000234385257)))) + 3*X^2*(8.53851913e-07 + L*(-9.63026746e-06 + L*(5.20396187e-06 + L*(-1.32070563e-06)))));
      end vT;
      function vTdh "Its derivative by dh"
        input Real dh;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, -0.693147181), 3.40119738);
        Real X = min(dh, 100);
      algorithm
        y := 1.2855285 + L*(-0.177065579 + L*(0.0449985337 + L*(-0.0181655879))) + 2*X*(-0.00132980762 + L*(0.00184870456 + L*(-0.000819523833 + L*(0.000234385257)))) + 3*X^2*(8.53851913e-07 + L*(-9.63026746e-06 + L*(5.20396187e-06 + L*(-1.32070563e-06))));
      end vTdh;
      function vs "Superheated vapour: s - s'' in kJ/(kg.K)"
        input Real dh;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, -0.693147181), 3.40119738);
        Real X = min(dh, 100);
      algorithm
        y := X*(0.00401875014 + L*(-0.000273853351 + L*(-6.83172296e-05 + L*(1.40588432e-05))) + X*(-9.14009577e-06 + L*(4.87600655e-07 + L*(1.35150167e-06 + L*(-3.06270217e-07))) + X*(1.95063165e-08 + L*(4.73173734e-09 + L*(-9.82520233e-09 + L*(2.24535857e-09)))))) + (dh - X)*(0.00401875014 + L*(-0.000273853351 + L*(-6.83172296e-05 + L*(1.40588432e-05))) + 2*X*(-9.14009577e-06 + L*(4.87600655e-07 + L*(1.35150167e-06 + L*(-3.06270217e-07)))) + 3*X^2*(1.95063165e-08 + L*(4.73173734e-09 + L*(-9.82520233e-09 + L*(2.24535857e-09)))));
      end vs;
      function vd "Superheated vapour: ln(d/d'')"
        input Real dh;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, -0.693147181), 3.40119738);
        Real X = min(dh, 100);
      algorithm
        y := X*(-0.00547950343 + L*(-0.00154091563 + L*(0.00157306528 + L*(-0.000455758419))) + X*(1.49865043e-05 + L*(3.79425006e-05 + L*(-3.24095939e-05 + L*(8.10119846e-06))) + X*(-4.84872003e-09 + L*(-2.6863892e-07 + L*(2.21719644e-07 + L*(-5.28656024e-08)))))) + (dh - X)*(-0.00547950343 + L*(-0.00154091563 + L*(0.00157306528 + L*(-0.000455758419))) + 2*X*(1.49865043e-05 + L*(3.79425006e-05 + L*(-3.24095939e-05 + L*(8.10119846e-06)))) + 3*X^2*(-4.84872003e-09 + L*(-2.6863892e-07 + L*(2.21719644e-07 + L*(-5.28656024e-08)))));
      end vd;
      function vh "Superheated vapour: h - h'' in kJ/kg at s - s'' = ds"
        input Real ds;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, -0.693147181), 3.40119738);
        Real X = min(ds, 100);
      algorithm
        y := X*(248.67928 + L*(15.5368633 + L*(7.08978222 + L*(-0.778761604))) + X*(150.405258 + L*(22.7613592 + L*(-17.375174 + L*(2.77657899))) + X*(40.3249406 + L*(-0.793483048 + L*(2.54843809 + L*(0.412236674)))))) + (ds - X)*(248.67928 + L*(15.5368633 + L*(7.08978222 + L*(-0.778761604))) + 2*X*(150.405258 + L*(22.7613592 + L*(-17.375174 + L*(2.77657899)))) + 3*X^2*(40.3249406 + L*(-0.793483048 + L*(2.54843809 + L*(0.412236674)))));
      end vh;
      function tl "The liquid's temperature in degC at its specific enthalpy h (the saturated liquid's at it; Newton, 3 steps)"
        input Real h;
        output Real t;
      algorithm
        t := (h/1e3 - 200.018337)/1.34086569;
        for k in 1:3 loop
          t := t - (hl(t) - h)/(1e3*(1.34086569 + t*(0.00256476794 + t*3.35113393e-05)));
        end for;
      end tl;
      function T_ph "Temperature in K"
        input Real p;
        input Real h;
        output Real T;
      protected
        Real ts = tsat(p) - 273.15;
        Real hv_ = hv(ts);
      algorithm
        T := 273.15 + (if h < hl(ts) then tl(h) elseif h <= hv_ then ts else ts + vT((h - hv_)/1e3, log(p/1e5)));
      end T_ph;
      function d_ph "Density in kg/m3"
        input Real p;
        input Real h;
        output Real d;
      protected
        Real ts = tsat(p) - 273.15;
        Real hl_ = hl(ts);
        Real hv_ = hv(ts);
        Real t;
      algorithm
        if h < hl_ then
          t := tl(h);
          d := dl(t)*(1 + compressibility*(p - 1e5*exp(9.97386757 - 2185.31575/(t + 273.15 + (-27.6251174)))));
        elseif h <= hv_ then
          d := 1/((h - hl_)/(hv_ - hl_)/dv(ts) + (hv_ - h)/(hv_ - hl_)/dl(ts));
        else
          d := dv(ts)*exp(vd((h - hv_)/1e3, log(p/1e5)));
        end if;
      end d_ph;
      function s_ph "Specific entropy in J/(kg.K)"
        input Real p;
        input Real h;
        output Real s;
      protected
        Real ts = tsat(p) - 273.15;
        Real hl_ = hl(ts);
        Real hv_ = hv(ts);
      algorithm
        s := if h < hl_ then sl(tl(h)) elseif h <= hv_ then sl(ts) + (h - hl_)/(hv_ - hl_)*(sv(ts) - sl(ts)) else sv(ts) + 1e3*vs((h - hv_)/1e3, log(p/1e5));
      end s_ph;
      function h_ps "Specific enthalpy in J/kg at p and s (below the bubble line: along the saturation temperature)"
        input Real p;
        input Real s;
        output Real h;
      protected
        Real ts = tsat(p) - 273.15;
        Real sl_ = sl(ts);
        Real sv_ = sv(ts);
      algorithm
        h := if s > sv_ then hv(ts) + 1e3*vh((s - sv_)/1e3, log(p/1e5)) elseif s >= sl_ then hl(ts) + (s - sl_)/(sv_ - sl_)*(hv(ts) - hl(ts)) else hl(ts) + (ts + 273.15)*(s - sl_);
      end h_ps;
      function h_pT "Specific enthalpy in J/kg at p and T: liquid at and below the saturation temperature, vapour above (Newton, 6 steps)"
        input Real p;
        input Real T;
        output Real h;
      protected
        Real ts = tsat(p) - 273.15;
        Real L = log(p/1e5);
        Real dh = T - 273.15 - ts;
      algorithm
        if dh <= 0 then
          h := hl(T - 273.15);
        else
          for k in 1:6 loop
            dh := dh - (vT(dh, L) - (T - 273.15 - ts))/vTdh(dh, L);
          end for;
          h := hv(ts) + 1e3*dh;
        end if;
      end h_pT;
      redeclare function extends setState_phX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h);
      end setState_phX;
      redeclare function extends setState_pTX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h_pT(p, T));
      end setState_pTX;
      redeclare function extends setState_psX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h_ps(p, s));
      end setState_psX;
      redeclare function extends pressure
      algorithm
        p := state.p;
      end pressure;
      redeclare function extends specificEnthalpy
      algorithm
        h := state.h;
      end specificEnthalpy;
      redeclare function extends temperature
      algorithm
        T := T_ph(state.p, state.h);
      end temperature;
      redeclare function extends density
      algorithm
        d := d_ph(state.p, state.h);
      end density;
      redeclare function extends specificEntropy
      algorithm
        s := s_ph(state.p, state.h);
      end specificEntropy;
      redeclare function extends specificInternalEnergy
      algorithm
        u := state.h - state.p/d_ph(state.p, state.h);
      end specificInternalEnergy;
      redeclare function extends isentropicEnthalpy
      algorithm
        h_is := h_ps(p_downstream, s_ph(refState.p, refState.h));
      end isentropicEnthalpy;
      redeclare function extends density_derp_h "(central differences)"
      algorithm
        ddph := (d_ph(1.0001*state.p, state.h) - d_ph(0.9999*state.p, state.h))/(2e-4*state.p);
      end density_derp_h;
      redeclare function extends density_derh_p "(central differences)"
      algorithm
        ddhp := (d_ph(state.p, state.h + 10) - d_ph(state.p, state.h - 10))/20;
      end density_derh_p;
      redeclare function extends dynamicViscosity "(the liquid's: the saturated liquid's at its temperature; the vapour's: the saturated vapour's at its pressure and 0.04 uPa.s more for each K above it; wet vapour by its quality, after McAdams)"
      protected
        Real ts "Saturation temperature in degC";
        Real hl_;
        Real hv_;
        Real x "Quality";
      algorithm
        // (set here, not where they are declared: rumoca reads `state` there as the partial medium's)
        ts := tsat(state.p) - 273.15;
        hl_ := hl(ts);
        hv_ := hv(ts);
        x := min(max((state.h - hl_)/(hv_ - hl_), 0), 1);
        // (within their fits' range: a solver's trial far outside it would find any viscosity)
        eta := 1/(x/(muv(min(max(ts, -40), 80)) + 4.06932453e-08*min(max(T_ph(state.p, state.h) - 273.15 - ts, 0), 150)) + (1 - x)/mul(min(max(if state.h < hl_ then tl(state.h) else ts, -40), 80)));
      end dynamicViscosity;
      redeclare function extends specificHeatCapacityCp "(central differences; wet vapour, whose temperature its heat does not change: 1e6 J/(kg.K))"
      algorithm
        cp := 1000/max(T_ph(state.p, state.h + 500) - T_ph(state.p, state.h - 500), 1e-3);
      end specificHeatCapacityCp;
      redeclare function extends saturationTemperature
      algorithm
        T := tsat(p);
      end saturationTemperature;
      redeclare function extends saturationPressure
      algorithm
        p := 1e5*exp(9.97386757 - 2185.31575/(T + (-27.6251174)));
      end saturationPressure;
      redeclare function extends bubbleEnthalpy
      algorithm
        hl := Fabelica.Media.R134a.hl(sat.Tsat - 273.15);
      end bubbleEnthalpy;
      redeclare function extends dewEnthalpy
      algorithm
        hv := Fabelica.Media.R134a.hv(sat.Tsat - 273.15);
      end dewEnthalpy;
      redeclare function extends bubbleEntropy
      algorithm
        sl := Fabelica.Media.R134a.sl(sat.Tsat - 273.15);
      end bubbleEntropy;
      redeclare function extends dewEntropy
      algorithm
        sv := Fabelica.Media.R134a.sv(sat.Tsat - 273.15);
      end dewEntropy;
      redeclare function extends bubbleDensity
      algorithm
        dl := Fabelica.Media.R134a.dl(sat.Tsat - 273.15);
      end bubbleDensity;
      redeclare function extends dewDensity
      algorithm
        dv := Fabelica.Media.R134a.dv(sat.Tsat - 273.15);
      end dewDensity;
    end R134a;
    package R410A "R410A (difluoromethane and pentafluoroethane, 50/50 % by mass) as a pure fluid, its glide being 0.1 K: simplified for heat pumps and air conditioning as R134a is (saturation after Antoine, saturated liquid and vapour cubic in the saturation temperature, the superheated vapour over its enthalpy above the dew line and ln p); fitted to the pseudo-pure equation of state (Lemmon, as CoolProp has it) from -30 to 60 degC (2.7 to 38 bar) and up to 80 kJ/kg above the dew line, within 0.5 % in pressure and 0.3 kJ/kg in enthalpy; its viscosity at saturation within 2.2 %, the superheated vapour's and the subcooled liquid's within 15 % (near the critical point, 71 degC; scripts/r134a_fit.py R410A --check); IIR reference (h' = 200 kJ/kg, s' = 1 kJ/(kg.K) at 0 degC); states p and h"
      extends Modelica.Media.Interfaces.PartialTwoPhaseMedium(mediumName = "R410A", substanceNames = {"R410A"}, singleState = false, onePhase = false, smoothModel = true,
        ThermoStates = Modelica.Media.Interfaces.Choices.IndependentVariables.ph, fluidConstants = r410aConstants, h_default = 4e5,
        SpecificEnthalpy(start = 4e5, nominal = 4e5), AbsolutePressure(start = 8e5, nominal = 2e6), Temperature(start = 273.15, nominal = 300), Density(start = 30, nominal = 100));
      constant Modelica.Media.Interfaces.Types.TwoPhase.FluidConstants[1] r410aConstants(each chemicalFormula = "CH2F2 + CHF2CF3", each structureFormula = "difluoromethane and pentafluoroethane, 50/50 % by mass", each iupacName = "R410A", each casRegistryNumber = "75-10-5 + 354-33-6",
        each molarMass = 0.0725854, each criticalMolarVolume = 0.0725854/459.03, each criticalTemperature = 344.494, each criticalPressure = 4.9012e6, each triplePointTemperature = 200, each triplePointPressure = 29160,
        each meltingPoint = 200, each normalBoilingPoint = 221.708, each acentricFactor = 0.296, each dipoleMoment = 0, each hasCriticalData = true);
      constant Real compressibility(unit = "1/Pa") = 3e-9 "Of the liquid (its density otherwise that of the saturated liquid at its temperature)";
      redeclare record extends ThermodynamicState "Pressure and specific enthalpy"
        AbsolutePressure p "Pressure";
        SpecificEnthalpy h "Specific enthalpy";
      end ThermodynamicState;
      redeclare model extends BaseProperties(p(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default), h(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default)) "(what Modelica.Fluid's sources and volumes ask of a medium: a net of R410A may end in a PressureBoundary or FlowBoundary)"
      equation
        T = T_ph(p, h);
        d = d_ph(p, h);
        u = h - p/d;
        MM = 0.0725854;
        R_s = Modelica.Constants.R/MM;
        state.p = p;
        state.h = h;
        // (state.phase, which nothing here reads, is left unset: with `state.phase = 0` rumoca does not
        // come back from a model with a pipe on this medium, checked 2026-11-18)
        sat.psat = p;
        sat.Tsat = tsat(p);
      end BaseProperties;
      function tsat "Saturation temperature in K at p in Pa (Antoine)"
        input Real p;
        output Real T;
      algorithm
        T := 2268.0395/(10.5930258 - log(max(p, 1e3)/1e5)) - (-6.76725542);
      end tsat;
      function hl "Saturated liquid's specific enthalpy in J/kg"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e3*(200.045375 + t*(1.50138904 + t*(0.00226378521 + t*(4.31956971e-05))));
      end hl;
      function hv "Saturated vapour's specific enthalpy in J/kg"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e3*(421.318409 + t*(0.331912674 + t*(-0.00313033415 + t*(-6.90120862e-05))));
      end hv;
      function sl "Saturated liquid's specific entropy in J/(kg.K)"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e3*(1.00012533 + t*(0.00543555763 + t*(-2.73130903e-06 + t*(1.27554597e-07))));
      end sl;
      function sv "Saturated vapour's specific entropy in J/(kg.K)"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e3*(1.81037745 + t*(-0.00186630594 + t*(4.4589932e-06 + t*(-2.25219265e-07))));
      end sv;
      function dl "Saturated liquid's density in kg/m3"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := (1169.57982 + t*(-3.85420548 + t*(-0.0126041302 + t*(-0.000326132394))));
      end dl;
      function dv "Saturated vapour's density in kg/m3"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := exp(3.42108763 + t*(0.0320116116 + t*(-8.64358637e-05 + t*(1.19352984e-06))));
      end dv;
      function mul "Saturated liquid's dynamic viscosity in Pa.s"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := exp(-8.71183565 + t*(-0.0124025304 + t*(-1.10310546e-05 + t*(-3.00126901e-07))));
      end mul;
      function muv "Saturated vapour's dynamic viscosity in Pa.s"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := 1e-6*(12.0527359 + t*(0.0515892525 + t*(0.000120613669 + t*(1.51994377e-05))));
      end muv;
      function vT "Superheated vapour: T - Tsat in K"
        input Real dh;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, 0.955511445), 3.68887945);
        Real X = min(dh, 100);
      algorithm
        y := X*(1.95317623 + L*(-1.19935979 + L*(0.506644575 + L*(-0.0835029961))) + X*(-0.0122901713 + L*(0.0201308707 + L*(-0.00875212756 + L*(0.00125860392))) + X*(7.55173692e-05 + L*(-0.000130516119 + L*(5.7397517e-05 + L*(-7.93745131e-06)))))) + (dh - X)*(1.95317623 + L*(-1.19935979 + L*(0.506644575 + L*(-0.0835029961))) + 2*X*(-0.0122901713 + L*(0.0201308707 + L*(-0.00875212756 + L*(0.00125860392)))) + 3*X^2*(7.55173692e-05 + L*(-0.000130516119 + L*(5.7397517e-05 + L*(-7.93745131e-06)))));
      end vT;
      function vTdh "Its derivative by dh"
        input Real dh;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, 0.955511445), 3.68887945);
        Real X = min(dh, 100);
      algorithm
        y := 1.95317623 + L*(-1.19935979 + L*(0.506644575 + L*(-0.0835029961))) + 2*X*(-0.0122901713 + L*(0.0201308707 + L*(-0.00875212756 + L*(0.00125860392)))) + 3*X^2*(7.55173692e-05 + L*(-0.000130516119 + L*(5.7397517e-05 + L*(-7.93745131e-06))));
      end vTdh;
      function vs "Superheated vapour: s - s'' in kJ/(kg.K)"
        input Real dh;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, 0.955511445), 3.68887945);
        Real X = min(dh, 100);
      algorithm
        y := X*(0.00449452673 + L*(-0.000373102922 + L*(-3.62148094e-05 + L*(7.66992117e-06))) + X*(-1.42180992e-05 + L*(6.02931738e-06 + L*(-1.08359212e-06 + L*(9.39793837e-08))) + X*(4.348272e-08 + L*(-3.1608673e-08 + L*(6.56547082e-09 + L*(-3.87217624e-10)))))) + (dh - X)*(0.00449452673 + L*(-0.000373102922 + L*(-3.62148094e-05 + L*(7.66992117e-06))) + 2*X*(-1.42180992e-05 + L*(6.02931738e-06 + L*(-1.08359212e-06 + L*(9.39793837e-08)))) + 3*X^2*(4.348272e-08 + L*(-3.1608673e-08 + L*(6.56547082e-09 + L*(-3.87217624e-10)))));
      end vs;
      function vd "Superheated vapour: ln(d/d'')"
        input Real dh;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, 0.955511445), 3.68887945);
        Real X = min(dh, 100);
      algorithm
        y := X*(0.00142562424 + L*(-0.0120248923 + L*(0.0060997091 + L*(-0.00100712135))) + X*(-0.000133740363 + L*(0.000230300889 + L*(-0.000109064677 + L*(1.64838033e-05))) + X*(1.03522226e-06 + L*(-1.57291483e-06 + L*(7.31328046e-07 + L*(-1.07502213e-07)))))) + (dh - X)*(0.00142562424 + L*(-0.0120248923 + L*(0.0060997091 + L*(-0.00100712135))) + 2*X*(-0.000133740363 + L*(0.000230300889 + L*(-0.000109064677 + L*(1.64838033e-05)))) + 3*X^2*(1.03522226e-06 + L*(-1.57291483e-06 + L*(7.31328046e-07 + L*(-1.07502213e-07)))));
      end vd;
      function vh "Superheated vapour: h - h'' in kJ/kg at s - s'' = ds"
        input Real ds;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, 0.955511445), 3.68887945);
        Real X = min(ds, 100);
      algorithm
        y := X*(220.265305 + L*(21.2077587 + L*(2.74368599 + L*(-0.0514783444))) + X*(292.68708 + L*(-240.421834 + L*(105.16861 + L*(-15.6732064))) + X*(-409.416315 + L*(742.209125 + L*(-326.304416 + L*(45.720482)))))) + (ds - X)*(220.265305 + L*(21.2077587 + L*(2.74368599 + L*(-0.0514783444))) + 2*X*(292.68708 + L*(-240.421834 + L*(105.16861 + L*(-15.6732064)))) + 3*X^2*(-409.416315 + L*(742.209125 + L*(-326.304416 + L*(45.720482)))));
      end vh;
      function tl "The liquid's temperature in degC at its specific enthalpy h (the saturated liquid's at it; Newton, 3 steps)"
        input Real h;
        output Real t;
      algorithm
        t := (h/1e3 - 200.045375)/1.50138904;
        for k in 1:3 loop
          t := t - (hl(t) - h)/(1e3*(1.50138904 + t*(0.00452757042 + t*0.000129587091)));
        end for;
      end tl;
      function T_ph "Temperature in K"
        input Real p;
        input Real h;
        output Real T;
      protected
        Real ts = tsat(p) - 273.15;
        Real hv_ = hv(ts);
      algorithm
        T := 273.15 + (if h < hl(ts) then tl(h) elseif h <= hv_ then ts else ts + vT((h - hv_)/1e3, log(p/1e5)));
      end T_ph;
      function d_ph "Density in kg/m3"
        input Real p;
        input Real h;
        output Real d;
      protected
        Real ts = tsat(p) - 273.15;
        Real hl_ = hl(ts);
        Real hv_ = hv(ts);
        Real t;
      algorithm
        if h < hl_ then
          t := tl(h);
          d := dl(t)*(1 + compressibility*(p - 1e5*exp(10.5930258 - 2268.0395/(t + 273.15 + (-6.76725542)))));
        elseif h <= hv_ then
          d := 1/((h - hl_)/(hv_ - hl_)/dv(ts) + (hv_ - h)/(hv_ - hl_)/dl(ts));
        else
          d := dv(ts)*exp(vd((h - hv_)/1e3, log(p/1e5)));
        end if;
      end d_ph;
      function s_ph "Specific entropy in J/(kg.K)"
        input Real p;
        input Real h;
        output Real s;
      protected
        Real ts = tsat(p) - 273.15;
        Real hl_ = hl(ts);
        Real hv_ = hv(ts);
      algorithm
        s := if h < hl_ then sl(tl(h)) elseif h <= hv_ then sl(ts) + (h - hl_)/(hv_ - hl_)*(sv(ts) - sl(ts)) else sv(ts) + 1e3*vs((h - hv_)/1e3, log(p/1e5));
      end s_ph;
      function h_ps "Specific enthalpy in J/kg at p and s (below the bubble line: along the saturation temperature)"
        input Real p;
        input Real s;
        output Real h;
      protected
        Real ts = tsat(p) - 273.15;
        Real sl_ = sl(ts);
        Real sv_ = sv(ts);
      algorithm
        h := if s > sv_ then hv(ts) + 1e3*vh((s - sv_)/1e3, log(p/1e5)) elseif s >= sl_ then hl(ts) + (s - sl_)/(sv_ - sl_)*(hv(ts) - hl(ts)) else hl(ts) + (ts + 273.15)*(s - sl_);
      end h_ps;
      function h_pT "Specific enthalpy in J/kg at p and T: liquid at and below the saturation temperature, vapour above (Newton, 6 steps)"
        input Real p;
        input Real T;
        output Real h;
      protected
        Real ts = tsat(p) - 273.15;
        Real L = log(p/1e5);
        Real dh = T - 273.15 - ts;
      algorithm
        if dh <= 0 then
          h := hl(T - 273.15);
        else
          for k in 1:6 loop
            dh := dh - (vT(dh, L) - (T - 273.15 - ts))/vTdh(dh, L);
          end for;
          h := hv(ts) + 1e3*dh;
        end if;
      end h_pT;
      redeclare function extends setState_phX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h);
      end setState_phX;
      redeclare function extends setState_pTX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h_pT(p, T));
      end setState_pTX;
      redeclare function extends setState_psX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h_ps(p, s));
      end setState_psX;
      redeclare function extends pressure
      algorithm
        p := state.p;
      end pressure;
      redeclare function extends specificEnthalpy
      algorithm
        h := state.h;
      end specificEnthalpy;
      redeclare function extends temperature
      algorithm
        T := T_ph(state.p, state.h);
      end temperature;
      redeclare function extends density
      algorithm
        d := d_ph(state.p, state.h);
      end density;
      redeclare function extends specificEntropy
      algorithm
        s := s_ph(state.p, state.h);
      end specificEntropy;
      redeclare function extends specificInternalEnergy
      algorithm
        u := state.h - state.p/d_ph(state.p, state.h);
      end specificInternalEnergy;
      redeclare function extends isentropicEnthalpy
      algorithm
        h_is := h_ps(p_downstream, s_ph(refState.p, refState.h));
      end isentropicEnthalpy;
      redeclare function extends density_derp_h "(central differences)"
      algorithm
        ddph := (d_ph(1.0001*state.p, state.h) - d_ph(0.9999*state.p, state.h))/(2e-4*state.p);
      end density_derp_h;
      redeclare function extends density_derh_p "(central differences)"
      algorithm
        ddhp := (d_ph(state.p, state.h + 10) - d_ph(state.p, state.h - 10))/20;
      end density_derh_p;
      redeclare function extends dynamicViscosity "(the liquid's: the saturated liquid's at its temperature; the vapour's: the saturated vapour's at its pressure and 0.04 uPa.s more for each K above it; wet vapour by its quality, after McAdams)"
      protected
        Real ts "Saturation temperature in degC";
        Real hl_;
        Real hv_;
        Real x "Quality";
      algorithm
        // (set here, not where they are declared: rumoca reads `state` there as the partial medium's)
        ts := tsat(state.p) - 273.15;
        hl_ := hl(ts);
        hv_ := hv(ts);
        x := min(max((state.h - hl_)/(hv_ - hl_), 0), 1);
        // (within their fits' range: a solver's trial far outside it would find any viscosity)
        eta := 1/(x/(muv(min(max(ts, -30), 60)) + 4.03081377e-08*min(max(T_ph(state.p, state.h) - 273.15 - ts, 0), 150)) + (1 - x)/mul(min(max(if state.h < hl_ then tl(state.h) else ts, -30), 60)));
      end dynamicViscosity;
      redeclare function extends specificHeatCapacityCp "(central differences; wet vapour, whose temperature its heat does not change: 1e6 J/(kg.K))"
      algorithm
        cp := 1000/max(T_ph(state.p, state.h + 500) - T_ph(state.p, state.h - 500), 1e-3);
      end specificHeatCapacityCp;
      redeclare function extends saturationTemperature
      algorithm
        T := tsat(p);
      end saturationTemperature;
      redeclare function extends saturationPressure
      algorithm
        p := 1e5*exp(10.5930258 - 2268.0395/(T + (-6.76725542)));
      end saturationPressure;
      redeclare function extends bubbleEnthalpy
      algorithm
        hl := Fabelica.Media.R410A.hl(sat.Tsat - 273.15);
      end bubbleEnthalpy;
      redeclare function extends dewEnthalpy
      algorithm
        hv := Fabelica.Media.R410A.hv(sat.Tsat - 273.15);
      end dewEnthalpy;
      redeclare function extends bubbleEntropy
      algorithm
        sl := Fabelica.Media.R410A.sl(sat.Tsat - 273.15);
      end bubbleEntropy;
      redeclare function extends dewEntropy
      algorithm
        sv := Fabelica.Media.R410A.sv(sat.Tsat - 273.15);
      end dewEntropy;
      redeclare function extends bubbleDensity
      algorithm
        dl := Fabelica.Media.R410A.dl(sat.Tsat - 273.15);
      end bubbleDensity;
      redeclare function extends dewDensity
      algorithm
        dv := Fabelica.Media.R410A.dv(sat.Tsat - 273.15);
      end dewDensity;
    end R410A;
  end Media;

  package Internal "What the components are made of"
    constant Boolean CutDeadTimes = false "fabelica sets it for a linearization's compile: every DeadTime is cut open there (it gives what leaves one, lin__w, and reads what enters it, lin__z)";
    model KvResistance "A flow coefficient Kv in m3/h between two ports (VDI/VDE 2173): m_flow = Kv/3600*sqrt(rho*dp/100), regularized below 100 Pa; rho upstream"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      input Real Kv(unit = "m3/h") "Flow coefficient";
    protected
      Real d = Modelica.Fluid.Utilities.regStep(dp, Medium.density(state_a), Medium.density(state_b), 100) "Density upstream (smooth through 0, as Modelica.Fluid's valves)";
    equation
      m_flow = Kv/3600*sqrt(d/100)*Modelica.Fluid.Utilities.regRoot(dp, 100);
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = inStream(port_a.h_outflow);
    end KvResistance;

    function columnSplit "A column's steady split of each component between its vapour up and its liquid down: c = V*y + L*x, y = Sv*x/sigma with sigma = sum(Sv*x); sigma by bisection (h(sigma) = sum(Sv*c/(L*sigma + V*Sv)) - 1 falls), then Newton"
      input Real c[5] "Each component in";
      input Real Sv[5] "Each component's separation factor";
      input Real V "Vapour up";
      input Real L "Liquid down, above 0";
      output Real y[5] "The vapour's composition";
      output Real x[5] "The liquid's composition";
    protected
      Real lo = 0;
      Real hi = 2*max(Sv) + 1 "sigma lies between the smallest and the largest Sv";
      Real s = 0;
      Real h;
      Real dh;
    algorithm
      // ponytail: 50 halvings (sigma to 1e-15 of hi), unrolled; a few Newton steps for its derivatives
      for k in 1:50 loop
        s := (lo + hi)/2;
        h := sum(Sv[i]*c[i]/(L*s + V*Sv[i]) for i in 1:5) - 1;
        if h > 0 then
          lo := s;
        else
          hi := s;
        end if;
      end for;
      for k in 1:2 loop
        h := sum(Sv[i]*c[i]/(L*s + V*Sv[i]) for i in 1:5) - 1;
        dh := -sum(L*Sv[i]*c[i]/(L*s + V*Sv[i])^2 for i in 1:5);
        s := if dh < -1e-300 then s - h/dh else s;
      end for;
      y := {Sv[i]*c[i]/(L*s + V*Sv[i]) for i in 1:5};
      x := {c[i]*s/(L*s + V*Sv[i]) for i in 1:5};
    end columnSplit;

    function lim "x held between lo and hi; at a limit itself, or a solver's rounding past it (a drive settled at 100.00002 %), its slope from inside: a valve fully open can only close, a drive at full speed only slow down, as a linearization there should see it (min and max would give it none)"
      input Real x;
      input Real lo;
      input Real hi;
      output Real y;
    protected
      Real tol = 1e-4*(hi - lo) "Past a limit by less: still inside (y as far past it, harmless)";
    algorithm
      y := if x > hi + tol then hi elseif x < lo - tol then lo else x;
    end lim;

    function ramp "x held between 0 and 1, its corners rounded inside: 0 up to x = 0, 1 from x = 1, (x - 0.02)/0.96 from 0.04 to 0.96, a parabola between (once differentiable, without events: a function's relations make none). A self-acting valve's opening from what it feels: shut where it is to be shut, and it neither jumps nor chatters"
      input Real x;
      output Real y;
    algorithm
      y := if x <= 0 then 0 elseif x < 0.04 then x^2/0.0768 elseif x < 0.96 then (x - 0.02)/0.96 elseif x < 1 then 1 - (1 - x)^2/0.0768 else 1;
    end ramp;

    function segment "The segment of the rising points x that u lies in, x[i] to x[i + 1]: before the first point the first, after the last the last"
      input Real x[:];
      input Real u;
      output Integer i;
    algorithm
      i := 1;
      for k in 2:size(x, 1) - 1 loop
        if u >= x[k] then
          i := k;
        end if;
      end for;
    end segment;

    function shifted "A dead time's buffer one cycle on: u first, the oldest dropped; restart: all u"
      input Real b[:] "The buffer, newest first";
      input Real u "The newest";
      input Boolean restart "Fill it with u";
      output Real y[size(b, 1)];
    algorithm
      y[1] := u;
      for i in 2:size(b, 1) loop
        y[i] := if restart then u else b[i - 1];
      end for;
    end shifted;

    function last "An array's last element"
      input Real b[:];
      output Real y;
    algorithm
      y := b[size(b, 1)];
    end last;

    function stepAfter "A step chain's step after a cycle: k the step now (0: idle), t its transitions; a start enters step 1 from idle, a reset goes back to idle, the last step's transition to idle (done)"
      input Integer k;
      input Boolean t[:];
      input Boolean go "A start";
      input Boolean reset;
      output Integer next;
    algorithm
      next := k;
      if reset then
        next := 0;
      elseif go and k == 0 then
        next := 1;
      elseif k > 0 and k <= size(t, 1) then
        if t[k] then
          next := if k == size(t, 1) then 0 else k + 1;
        end if;
      end if;
    end stepAfter;

    function oneHot "n flags, the k-th set (none for k outside 1..n)"
      input Integer k;
      input Integer n;
      output Boolean y[n];
    algorithm
      for i in 1:n loop
        y[i] := i == k;
      end for;
    end oneHot;

    function rising "Whether a table's points rise (two alike: a step)"
      input Real x[:];
      output Boolean ok;
    algorithm
      ok := true;
      for i in 1:size(x, 1) - 1 loop
        ok := ok and x[i + 1] >= x[i];
      end for;
    end rising;
    function interpolate "A table's value at u: y over the rising points x; between two points linear, the point before (steps) or the nearer point; beyond the ends the end's value, or the end segment's line on"
      input Real x[:] "Points, rising";
      input Real y[:] "The value at each";
      input Real u;
      input Automation.Control.TableInterpolation interpolation;
      input Automation.Control.TableExtrapolation extrapolation;
      output Real v;
    protected
      Integer i "Its segment's start";
      Integer j "and end (a single point: the same)";
      Real w "Where u lies in it: 0 at its start, 1 at its end";
    algorithm
      i := segment(x, u);
      j := min(i + 1, size(x, 1));
      w := if x[j] - x[i] > 1e-12 then (u - x[i])/(x[j] - x[i]) elseif u >= x[i] then 1.0 else 0.0; // (a doubled point, a step: its value before it, its next value from it on)
      if w < 0 or w > 1 then
        w := if extrapolation == Automation.Control.TableExtrapolation.Linear then w else min(1.0, max(0.0, w));
        v := y[i] + w*(y[j] - y[i]);
      elseif interpolation == Automation.Control.TableInterpolation.Linear then
        v := y[i] + w*(y[j] - y[i]);
      elseif interpolation == Automation.Control.TableInterpolation.Previous then
        v := if w >= 1 then y[j] else y[i];
      else
        v := if w >= 0.5 then y[j] else y[i];
      end if;
    end interpolate;

    function interpolate2 "A table's value at (u1, u2): bilinear in its cell of the rising points x1 (its rows) and x2 (its columns); beyond its edges the edge's value, or the edge cell's surface on"
      input Real x1[:] "Points of its rows, rising";
      input Real x2[:] "Points of its columns, rising";
      input Real table[:, :] "The value at each pair";
      input Real u1;
      input Real u2;
      input Automation.Control.TableExtrapolation extrapolation;
      output Real v;
    protected
      Integer i1;
      Integer j1;
      Integer i2;
      Integer j2;
      Real w1;
      Real w2;
    algorithm
      i1 := segment(x1, u1);
      j1 := min(i1 + 1, size(x1, 1));
      i2 := segment(x2, u2);
      j2 := min(i2 + 1, size(x2, 1));
      w1 := if x1[j1] - x1[i1] > 1e-12 then (u1 - x1[i1])/(x1[j1] - x1[i1]) elseif u1 >= x1[i1] then 1.0 else 0.0;
      w2 := if x2[j2] - x2[i2] > 1e-12 then (u2 - x2[i2])/(x2[j2] - x2[i2]) elseif u2 >= x2[i2] then 1.0 else 0.0;
      if extrapolation == Automation.Control.TableExtrapolation.Hold then
        w1 := min(1.0, max(0.0, w1));
        w2 := min(1.0, max(0.0, w2));
      end if;
      v := (1 - w1)*((1 - w2)*table[i1, i2] + w2*table[i1, j2]) + w1*((1 - w2)*table[j1, i2] + w2*table[j1, j2]);
    end interpolate2;

    function kv "A valve's flow coefficient: Kvs by its characteristic at the position, Kv0 at least"
      input Process.Valves.ValveCharacteristic c;
      input Real position "0..100 %";
      input Real Kvs;
      input Real Kv0;
      input Real polygon[:, 2] "Points (position %, Kv % of Kvs): with Polygon";
      output Real Kv;
    protected
      Real x = lim(position/100, 0, 1);
      Real y "Polygon: its Kv at x, linear between its points, its ends' beyond them";
    algorithm
      y := interpolate(polygon[:, 1], polygon[:, 2], position, Automation.Control.TableInterpolation.Linear, Automation.Control.TableExtrapolation.Hold)/100;
      Kv := max(Kv0, Kvs*(if c == Process.Valves.ValveCharacteristic.Linear then x elseif c == Process.Valves.ValveCharacteristic.Quadratic then x*x elseif c == Process.Valves.ValveCharacteristic.Polygon then max(0, y) elseif x > 0.02 then 50^(x - 1) else x/0.02*50^(0.02 - 1)));
    end kv;

    partial model PartialReactingVessel
    "Modelica.Fluid's PartialLumpedVessel (MSL 4.1.0, BSD-3-Clause, copied by scripts/library.py) with a source in its substance balances: a reaction's (mXi_source)"
      extends Modelica.Fluid.Interfaces.PartialLumpedVolume;

      // Port definitions
      parameter Integer nPorts=0 "Number of ports"
        annotation(Evaluate=true, Dialog(connectorSizing=true, tab="General",group="Ports"));
      Modelica.Fluid.Vessels.BaseClasses.VesselFluidPorts_b ports[nPorts](redeclare each package Medium = Medium)
      "Fluid inlets and outlets"
        annotation (Placement(transformation(extent={{-40,-10},{40,10}},
          origin={0,-100})));

      // Port properties
      parameter Boolean use_portsData=true
      "= false to neglect pressure loss and kinetic energy"
        annotation(Evaluate=true, Dialog(tab="General",group="Ports"));
      parameter Modelica.Fluid.Vessels.BaseClasses.VesselPortsData[if use_portsData then nPorts else 0]
      portsData "Data of inlet/outlet ports"
        annotation(Dialog(tab="General",group="Ports",enable= use_portsData));

      parameter Medium.MassFlowRate m_flow_nominal = if system.use_eps_Re then system.m_flow_nominal else 1e2*system.m_flow_small
      "Nominal value for mass flow rates in ports"
        annotation(Dialog(tab="Advanced", group="Port properties"));
      parameter Modelica.Units.SI.MassFlowRate m_flow_small(min=0) = if system.use_eps_Re then system.eps_m_flow*m_flow_nominal else system.m_flow_small
      "Regularization range at zero mass flow rate"
        annotation(Dialog(tab="Advanced", group="Port properties"));
      parameter Boolean use_Re = system.use_eps_Re
      "= true, if turbulent region is defined by Re, otherwise by m_flow_small"
        annotation(Dialog(tab="Advanced", group="Port properties"), Evaluate=true);

      Medium.EnthalpyFlowRate ports_H_flow[nPorts];
      Medium.MassFlowRate ports_mXi_flow[nPorts,Medium.nXi];
      input Medium.MassFlowRate[Medium.nXi] mXi_source "Substance sources: a reaction's";
      Medium.MassFlowRate[Medium.nXi] sum_ports_mXi_flow
      "Substance mass flows through ports";
      Medium.ExtraPropertyFlowRate ports_mC_flow[nPorts,Medium.nC];
      Medium.ExtraPropertyFlowRate[Medium.nC] sum_ports_mC_flow
      "Trace substance mass flows through ports";

      // Heat transfer through boundary
      parameter Boolean use_HeatTransfer = false
      "= true to use the HeatTransfer model"
          annotation (Dialog(tab="Assumptions", group="Heat transfer"));
      replaceable model HeatTransfer =
          Modelica.Fluid.Vessels.BaseClasses.HeatTransfer.IdealHeatTransfer
        constrainedby
      Modelica.Fluid.Vessels.BaseClasses.HeatTransfer.PartialVesselHeatTransfer
      "Wall heat transfer"
          annotation (Dialog(tab="Assumptions", group="Heat transfer",enable=use_HeatTransfer),choicesAllMatching=true);
      HeatTransfer heatTransfer(
        redeclare package Medium = Medium,
        final n=1,
        final states = {medium.state},
        final use_k = use_HeatTransfer)
          annotation (Placement(transformation(
            extent={{-10,-10},{30,30}},
            rotation=90,
            origin={-50,-10})));
      Modelica.Thermal.HeatTransfer.Interfaces.HeatPort_a heatPort if use_HeatTransfer
        annotation (Placement(transformation(extent={{-110,-10},{-90,10}})));

      // Conservation of kinetic energy
      Medium.Density[nPorts] portInDensities
      "Densities of the fluid at the device boundary";
      Modelica.Units.SI.Velocity[nPorts] portVelocities
      "Velocities of fluid flow at device boundary";
      Modelica.Units.SI.EnergyFlowRate[nPorts] ports_E_flow
      "Flow of kinetic and potential energy at device boundary";

      // Note: should use fluidLevel_start - portsData.height
      Real[nPorts] s(each start = fluidLevel_max)
      "Curve parameters for port flows vs. port pressures; for further details see, Modelica Tutorial: Ideal switching devices";
      Real[nPorts] ports_penetration
      "Penetration of port with fluid, depending on fluid level and port diameter";

      // treatment of pressure losses at ports
      Modelica.Units.SI.Area[nPorts] portAreas = {Modelica.Constants.pi/4*portsData_diameter[i]^2 for i in 1:nPorts};
      Medium.AbsolutePressure[nPorts] vessel_ps_static
      "Static pressures inside the vessel at the height of the corresponding ports, zero flow velocity";

      // determination of turbulent region
      constant Modelica.Units.SI.ReynoldsNumber Re_turbulent = 100 "cf. suddenExpansion";
      Modelica.Units.SI.MassFlowRate[nPorts] m_flow_turbulent;

  protected
      input Modelica.Units.SI.Height fluidLevel = 0
      "Level of fluid in the vessel for treating heights of ports";
      parameter Modelica.Units.SI.Height fluidLevel_max = 1
      "Maximum level of fluid in the vessel";
      parameter Modelica.Units.SI.Area vesselArea = Modelica.Constants.inf
      "Area of the vessel used to relate to cross flow area of ports";

      // Treatment of use_portsData=false to neglect portsData and to not require its specification either in this case.
      // Remove portsData conditionally if use_portsData=false. Simplify their use in model equations by always
      // providing portsData_diameter and portsData_height, independent of the use_portsData setting.
      // Note: this moreover serves as work-around if a tool does not support a zero sized portsData record.
      Modelica.Blocks.Interfaces.RealInput[nPorts]
      portsData_diameter_internal = portsData.diameter if use_portsData and nPorts > 0;
      Modelica.Blocks.Interfaces.RealInput[nPorts] portsData_height_internal = portsData.height if use_portsData and nPorts > 0;
      Modelica.Blocks.Interfaces.RealInput[nPorts] portsData_zeta_in_internal = portsData.zeta_in if use_portsData and nPorts > 0;
      Modelica.Blocks.Interfaces.RealInput[nPorts] portsData_zeta_out_internal = portsData.zeta_out if use_portsData and nPorts > 0;
      Modelica.Blocks.Interfaces.RealInput[nPorts] portsData_diameter;
      Modelica.Blocks.Interfaces.RealInput[nPorts] portsData_height;
      Modelica.Blocks.Interfaces.RealInput[nPorts] portsData_zeta_in;
      Modelica.Blocks.Interfaces.RealInput[nPorts] portsData_zeta_out;
      Modelica.Blocks.Interfaces.BooleanInput[nPorts] regularFlow(each start=true);
      Modelica.Blocks.Interfaces.BooleanInput[nPorts] inFlow(each start=false);

    equation
      mb_flow = sum(ports.m_flow);
      mbXi_flow = sum_ports_mXi_flow + mXi_source;
      mbC_flow  = sum_ports_mC_flow;
      Hb_flow = sum(ports_H_flow) + sum(ports_E_flow);
      Qb_flow = heatTransfer.Q_flows[1];

      // Only one connection allowed to a port to avoid unwanted ideal mixing
      for i in 1:nPorts loop
        assert(cardinality(ports[i]) <= 1,"
each ports[i] of volume can at most be connected to one component.
If two or more connections are present, ideal mixing takes
place with these connections, which is usually not the intention
of the modeller. Increase nPorts to add an additional port.
");
      end for;
      // Check for correct solution
      assert(fluidLevel <= fluidLevel_max, "Vessel is overflowing (fluidLevel > fluidLevel_max = " + String(fluidLevel) + ")");

      // Boundary conditions

      // treatment of conditional portsData
      connect(portsData_diameter, portsData_diameter_internal);
      connect(portsData_height, portsData_height_internal);
      connect(portsData_zeta_in, portsData_zeta_in_internal);
      connect(portsData_zeta_out, portsData_zeta_out_internal);
      if not use_portsData then
        portsData_diameter = zeros(nPorts);
        portsData_height = zeros(nPorts);
        portsData_zeta_in = zeros(nPorts);
        portsData_zeta_out = zeros(nPorts);
      end if;

      // actual definition of port variables
      for i in 1:nPorts loop
        portInDensities[i] = Medium.density(Medium.setState_phX(vessel_ps_static[i], inStream(ports[i].h_outflow), inStream(ports[i].Xi_outflow)));
        if use_portsData then
          // dp = 0.5*zeta*d*v*|v|
          // Note: assume vessel_ps_static for portVelocities to avoid algebraic loops for ports.p
          portVelocities[i] = smooth(0, ports[i].m_flow/portAreas[i]/Medium.density(Medium.setState_phX(vessel_ps_static[i], actualStream(ports[i].h_outflow), actualStream(ports[i].Xi_outflow))));
          // Note: the penetration should not go too close to zero as this would prevent a vessel from running empty
          ports_penetration[i] = Modelica.Fluid.Utilities.regStep(fluidLevel - portsData_height[i] - 0.1*portsData_diameter[i], 1, 1e-3, 0.1*portsData_diameter[i]);
          m_flow_turbulent[i]=if not use_Re then m_flow_small else
            max(m_flow_small, (Modelica.Constants.pi/8)*portsData_diameter[i]
                               *(Medium.dynamicViscosity(Medium.setState_phX(vessel_ps_static[i], inStream(ports[i].h_outflow), inStream(ports[i].Xi_outflow)))
                                 + Medium.dynamicViscosity(medium.state))*Re_turbulent);
        else
          // an infinite port diameter is assumed
          portVelocities[i] = 0;
          ports_penetration[i] = 1;
          m_flow_turbulent[i] = Modelica.Constants.inf;
        end if;

        // fluid flow through ports
        regularFlow[i] = fluidLevel >= portsData_height[i];
        if portsData_height[i] >= fluidLevel_max then
          inFlow[i] = not regularFlow[i];
        else
          inFlow[i] = not regularFlow[i] and s[i] > 0;
        end if;
        if regularFlow[i] then
          // regular operation: fluidLevel is above ports[i]
          // Note: >= covers default values of zero as well
          if use_portsData then
            /* Without regularization
               ports[i].p = vessel_ps_static[i] + 0.5*ports[i].m_flow^2/portAreas[i]^2
                            * noEvent(if ports[i].m_flow>0 then zeta_in[i]/portInDensities[i] else -zeta_out[i]/medium.d);
            */

            ports[i].p = vessel_ps_static[i] + (0.5/portAreas[i]^2*Modelica.Fluid.Utilities.regSquare2(ports[i].m_flow, m_flow_turbulent[i],
                              (portsData_zeta_in[i] - 1 + portAreas[i]^2/vesselArea^2)/portInDensities[i]*ports_penetration[i],
                              (portsData_zeta_out[i] + 1 - portAreas[i]^2/vesselArea^2)/medium.d/ports_penetration[i]));
            /*
              // alternative formulation m_flow=f(dp); not allowing the ideal portsData_zeta_in[i]=1 though
              ports[i].m_flow = smooth(2, portAreas[i]*Modelica.Fluid.Utilities.regRoot2(ports[i].p - vessel_ps_static[i], dp_small,
                                     2*portInDensities[i]/portsData_zeta_in[i],
                                     2*medium.d/portsData_zeta_out[i]));
            */
          else
            ports[i].p = vessel_ps_static[i];
          end if;
          s[i] = fluidLevel - portsData_height[i];

        elseif inFlow[i] then
          // ports[i] is above fluidLevel and has inflow
          ports[i].p = vessel_ps_static[i];
          s[i] = ports[i].m_flow;

        else
          // ports[i] is above fluidLevel, preventing outflow
          ports[i].m_flow = noEvent(if ports[i].p > vessel_ps_static[i] then 1e-10 else 1e-14)*(ports[i].p - vessel_ps_static[i]);
          s[i] = (ports[i].p - vessel_ps_static[i] - system.dp_small)/Medium.p_default*(portsData_height[i] - fluidLevel);
        end if;

        ports[i].h_outflow  = medium.h;
        ports[i].Xi_outflow = medium.Xi;
        ports[i].C_outflow  = C;

        ports_H_flow[i] = ports[i].m_flow * actualStream(ports[i].h_outflow)
        "Enthalpy flow";
        ports_E_flow[i] = ports[i].m_flow*(0.5*portVelocities[i]*portVelocities[i] + system.g*portsData_height[i])
        "Flow of kinetic and potential energy";
        ports_mXi_flow[i,:] = ports[i].m_flow * actualStream(ports[i].Xi_outflow)
        "Component mass flow";
        ports_mC_flow[i,:]  = ports[i].m_flow * actualStream(ports[i].C_outflow)
        "Trace substance mass flow";
      end for;

      for i in 1:Medium.nXi loop
        sum_ports_mXi_flow[i] = sum(ports_mXi_flow[:,i]);
      end for;

      for i in 1:Medium.nC loop
        sum_ports_mC_flow[i]  = sum(ports_mC_flow[:,i]);
      end for;

      connect(heatPort, heatTransfer.heatPorts[1]) annotation (Line(
          points={{-100,0},{-87,0},{-87,0},{-74,0}}, color={191,0,0}));
    end PartialReactingVessel;

    model Vessel "Modelica.Fluid's OpenTank, standing or lying (a horizontal cylinder: its level from its volume), open to the ambient or closed over a gas cushion (a fixed amount of gas, isothermal: p*V constant)"
      import Modelica.Constants.pi;
      parameter Boolean horizontal = false "Lying: a horizontal cylinder";
      parameter Boolean closed = false "Closed: a gas cushion above the liquid";
      parameter Modelica.Units.SI.Volume V_total "Its volume";
      parameter Modelica.Units.SI.Length len "Its height (standing) or length (lying)";
      parameter Modelica.Units.SI.AbsolutePressure p_ambient "Ambient pressure (open)";
      parameter Modelica.Units.SI.AbsolutePressure p_gas_start = p_ambient "The cushion's pressure at the start (closed)";
      parameter Modelica.Units.SI.Height level_start "Its level at the start";
      final parameter Modelica.Units.SI.Length R = sqrt(V_total/(pi*len)) "Lying: its radius";
      final parameter Modelica.Units.SI.Height height = if horizontal then 2*R else len "Its inner height";
      Modelica.Units.SI.Height level(stateSelect = StateSelect.never, start = max(level_start, Modelica.Constants.eps)) "Level (from its volume: a lying one's solved for)";
      Modelica.Units.SI.Volume V(stateSelect = StateSelect.prefer, start = V_start) "Volume of the liquid";
      Modelica.Units.SI.AbsolutePressure p_gas "Pressure above the liquid: the cushion's, or the ambient";
      extends PartialReactingVessel(final fluidVolume = V, final fluidLevel = level, final fluidLevel_max = height, final vesselArea = if horizontal then 2*R*len else V_total/len, heatTransfer(surfaceAreas = {if horizontal then 2*R*len else V_total/len + 2*sqrt(V_total/len*pi)*level}), final initialize_p = false, final p_start = p_gas_start);
    protected
      parameter Real l0 = max(level_start, Modelica.Constants.eps);
      parameter Modelica.Units.SI.Volume V_start = if horizontal then len*(R^2*acos(1 - l0/R) - (R - l0)*sqrt(2*R*l0 - l0^2)) else V_total/len*l0;
      parameter Real pV = p_gas_start*(V_total - V_start) "Closed: its cushion's p*V";
    equation
      V = if horizontal then len*(R^2*acos(1 - level/R) - (R - level)*sqrt(2*R*level - level^2)) else V_total/len*level;
      p_gas = if closed then pV/max(V_total - V, 1e-3*V_total) else p_ambient;
      medium.p = p_gas;
      if Medium.singleState or energyDynamics == Modelica.Fluid.Types.Dynamics.SteadyState then
        Wb_flow = 0;
      else
        Wb_flow = -p_gas*der(V);
      end if;
      for i in 1:nPorts loop
        vessel_ps_static[i] = max(0, level - portsData_height[i])*system.g*medium.d + p_gas;
      end for;
    end Vessel;

    model CompressorCurve "A compressor's curve between two ports: the pump's (n^2*dp0 - k*m_flow^2, against the flow k0); the gas leaves at T_in*(p_b/p_a)^((kappa - 1)/kappa), polytropic"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Air.DryAirNasa);
      input Real n "Speed 0..1";
      parameter Real dp0 "Pressure rise at zero flow and full speed in Pa";
      input Real k "Fall of the pressure rise with the flow squared in Pa/(kg/s)^2";
      input Real k0 "Against the flow in Pa/(kg/s)^2";
      parameter Real kappa = 1.4 "Polytropic exponent";
      Real T_out(unit = "K") = Medium.temperature(state_a)*(max(port_b.p, 100)/max(port_a.p, 100))^((kappa - 1)/kappa) "Temperature it leaves at";
      Medium.ThermodynamicState state_out "Where it leaves (rumoca: a state of its own, not a call in a call)";
    equation
      -dp = n^2*dp0 - noEvent(if m_flow >= 0 then k else k0)*m_flow*abs(m_flow);
      port_a.h_outflow = inStream(port_b.h_outflow);
      state_out = Medium.setState_pTX(port_b.p, T_out, Medium.reference_X) "(ponytail: a mixture's composition its reference one here)";
      port_b.h_outflow = Medium.specificEnthalpy(state_out);
    end CompressorCurve;

    model TurbineCurve "A turbine between two ports: m_flow = C*sqrt(d_in*dp), its gas expanded polytropic, both from its operating point; against the flow kv0"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Air.DryAirNasa);
      parameter Real m_op "kg/h";
      parameter Real P_op "kW";
      parameter Real p_in_op "bar";
      parameter Real p_out_op "bar";
      parameter Real T_in_op "degC";
      parameter Real eta "%";
      parameter Real kv0 "m3/h";
      // (its operating point's values, an ideal gas's from its inlet's: rumoca works out no
      // medium's function of constants; its cp at the inlet's temperature)
      Real d_op = Medium.density(state_a)*p_in_op*1e5/max(port_a.p, 1)*Medium.temperature(state_a)/(T_in_op + 273.15) "Density at the operating point's inlet";
      Real e0 = 1 - P_op*1000/(m_op/3600*Medium.specificHeatCapacityCp(state_a)*(T_in_op + 273.15)) "1 - (T_out/T_in) at the operating point";
      Real e = noEvent(if e0 > 0 and e0 < 1 then log(max(e0, 1e-9))/log(p_out_op/p_in_op) else 0.4/1.4) "(n - 1)/n of its expansion (isentropic, air's, where the operating point says none)";
      Real C = m_op/3600/sqrt(d_op*(p_in_op - p_out_op)*1e5) "m_flow = C*sqrt(d_in*dp)";
      Medium.ThermodynamicState state_poly "Where a polytropic expansion ends (rumoca: a state of its own, not a call in a call)";
      Real h_poly = Medium.specificEnthalpy(state_poly);
      Real h_out = inStream(port_a.h_outflow) - eta/100*max(0, inStream(port_a.h_outflow) - h_poly) "Where it ends, its power taken";
      Real P = max(0, m_flow)*(inStream(port_a.h_outflow) - h_out)/1000 "Its power in kW";
      Medium.ThermodynamicState state_out "Where it leaves (rumoca: a state of its own, not a call in a call)";
      Real T_out = Medium.temperature(state_out) "Temperature it leaves at";
    equation
      m_flow = noEvent(if dp >= 0 then C*sqrt(Medium.density(state_a)) else kv0/3600*sqrt(1000/1e5))*Modelica.Fluid.Utilities.regRoot(dp, 100);
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = h_out;
      state_out = Medium.setState_phX(port_b.p, h_out, Medium.reference_X);
      state_poly = Medium.setState_pTX(port_b.p, Medium.temperature(state_a)*(max(port_b.p, 100)/max(port_a.p, 100))^e, Medium.reference_X);
    end TurbineCurve;

    model PumpCurve "A pump's curve between two ports: pressure rise n^2*dp0 - k*m_flow^2; against the flow k0 (a Kv0 at 1000 kg/m3)"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      input Real n "Speed 0..1";
      parameter Real dp0 "Pressure rise at zero flow and full speed in Pa";
      parameter Real k "Fall of the pressure rise with the flow squared in Pa/(kg/s)^2";
      parameter Real k0 "Against the flow in Pa/(kg/s)^2";
    equation
      -dp = n^2*dp0 - noEvent(if m_flow >= 0 then k else k0)*m_flow*abs(m_flow);
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = inStream(port_a.h_outflow);
    end PumpCurve;

    model DisplacementCurve "A positive displacement pump between two ports: the mass flow n*m0, less its slip, the pressure rise over r"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      input Real n "Speed -1..1";
      parameter Real m0 "Mass flow at full speed against no pressure in kg/s";
      parameter Real r "Slip: pressure rise per mass flow it takes, in Pa/(kg/s)";
    equation
      m_flow = n*m0 + dp/r;
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = inStream(port_a.h_outflow);
    end DisplacementCurve;

    model DryOutlet "A tank's port: fluid in freely, out only as far as open says (0..1)"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      parameter Real k = 0.1 "Mass flow per pressure difference, fully open, in kg/(s.Pa)";
      input Real open "How far out: 0..1";
    equation
      // (a: outside, b: the vessel; dp > 0 is fluid going in)
      m_flow = k*dp*noEvent(if dp > 0 then 1 else open);
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = inStream(port_a.h_outflow);
    end DryOutlet;
    model HeatExchangerChannel "One side of a discretized heat exchanger: N ideally mixed cells in a row from port_a to port_b, each a share V/N of its holdup, upwind either way; the flow by a flow coefficient Kv (as KvResistance); heat Q_flow[i] into cell i, as its exchange with the other side reckons it from Tm[i], the mean of what flows in and out (second order along the plate)"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      parameter Integer N(min = 1) = 20 "Number of cells";
      parameter Modelica.Units.SI.Volume V "Its holdup";
      parameter Modelica.Units.SI.Temperature T_start "Temperature at the start";
      input Real Kv(unit = "m3/h") "Flow coefficient";
      input Modelica.Units.SI.HeatFlowRate Q_flow[N] "Heat into each cell";
      input Real G(unit = "W/K") "A cell's heat conductance to the other side";
      Modelica.Units.SI.SpecificEnthalpy h[N](each start = h_start) "Specific enthalpy of each cell, what leaves it (the states, free: a snapshot restores them)";
      Modelica.Units.SI.Temperature Tn[N + 1] "Temperatures from port_a to port_b: what comes in at port_a, then what leaves each cell";
      Modelica.Units.SI.Temperature Tm[N] "Mean temperature of each cell: of what flows in and what flows out";
      Real inflow = (m_flow*cp)^2/sqrt((m_flow*cp)^4 + G^4 + 1e-12) "How much of what flows in counts in a cell's mean temperature: 1 where its heat capacity flow is well above G (second order along the plate), falling with the square of m_flow cp/G where it is not, 0 at a standstill. The outlets of a cell and of the one beside it then never cross, in counter or parallel flow (with the plain mean a cell's does from G = 2 m_flow cp on: 8 degC from water of 80 against 20 degC), and what stands before an inlet does not come in; for a slow flow, what flows in counts from the side it comes from only (blended within a tenth of the flow whose m_flow cp is G)";
    protected
      parameter Modelica.Units.SI.SpecificEnthalpy h_start = Medium.specificEnthalpy_pTX(Medium.p_default, T_start, Medium.X_default);
      parameter Modelica.Units.SI.Mass m = V/N*Medium.density_pTX(Medium.p_default, T_start, Medium.X_default) "Mass in a cell";
      Real d = Modelica.Fluid.Utilities.regStep(dp, Medium.density(state_a), Medium.density(state_b), 100) "Density upstream";
      Modelica.Units.SI.SpecificHeatCapacity cp = Medium.specificHeatCapacityCp(state_a) "Its heat capacity (steam's is half of water's)";
      Modelica.Units.SI.SpecificEnthalpy ha[N] "What flows into each cell from the port_a side";
      Modelica.Units.SI.SpecificEnthalpy hb[N] "What flows into each cell from the port_b side";
    equation
      m_flow = Kv/3600*sqrt(d/100)*Modelica.Fluid.Utilities.regRoot(dp, 100);
      port_a.h_outflow = h[1];
      port_b.h_outflow = h[N];
      ha[1] = inStream(port_a.h_outflow);
      hb[N] = inStream(port_b.h_outflow);
      for i in 2:N loop
        ha[i] = h[i - 1];
        hb[i - 1] = h[i];
      end for;
      Tn[1] = Medium.temperature_phX(port_a.p, ha[1], Medium.X_default);
      for i in 1:N loop
        Tn[i + 1] = Medium.temperature_phX(port_a.p, h[i], Medium.X_default);
        Tm[i] = Medium.temperature_phX(port_a.p, h[i] + inflow*(Modelica.Fluid.Utilities.regStep(m_flow, ha[i], hb[i], 0.1*max(G, 1e-3)/cp) - h[i])/2, Medium.X_default);
        m*der(h[i]) = noEvent(max(m_flow, 0))*(ha[i] - h[i]) + noEvent(max(-m_flow, 0))*(hb[i] - h[i]) + Q_flow[i];
      end for;
    end HeatExchangerChannel;
    function upwind "An enthalpy flow through a face: m_flow times the enthalpy upstream, ha (side a) for m_flow > 0, hb against it; smooth within m_small"
      input Real m_flow;
      input Real ha;
      input Real hb;
      input Real m_small = 1e-5;
      output Real H;
    algorithm
      H := m_flow*(ha + hb)/2 + sqrt(m_flow^2 + m_small^2)*(ha - hb)/2;
    end upwind;
    function radiatorExcess "A radiator's reference excess dTr: Cells cells in a row, each giving Qn/Cells*(x/dTr)^n (x its excess over the room), give Qn at 75/65/20 degC at their nominal flow, Qn over 10 K. Back from the return (x = 45 K) to the supply, x[i - 1] = x[i] + 10/Cells*(x[i]/dTr)^n has to reach 55 K: dTr by bisection"
      input Integer Cells "Number of cells";
      input Real n "Radiator exponent";
      output Real dTr "The reference excess in K";
    protected
      Real lo = 30;
      Real hi = 80;
      Real x;
    algorithm
      for k in 1:60 loop
        dTr := (lo + hi)/2;
        x := 45;
        for i in 1:Cells loop
          x := x + 10/Cells*(x/dTr)^n;
        end for;
        if x > 55 then
          lo := dTr;
        else
          hi := dTr;
        end if;
      end for;
    end radiatorExcess;
  end Internal;

  package Process "The plant's process parts: the net's medium and boundaries (Net), pipes and fittings (Fittings), valves (Valves), pumps, compressors and turbines (Pumps), vessels (Vessels), measuring points and indicators (Measurements), heat exchangers and heaters (HeatExchangers), burners (Combustion), separators (Separators), reactors (Reactors), refrigeration and heat pump cycles (Refrigeration); fluid parts on Modelica.Fluid"
    package Net "Net parametrization and the net's boundaries"
      model NetMedium "Net parametrization: the medium of its fluid net; fabelica writes it into every component of the net"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the net";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
      equation
        // (no flow: like Modelica.Fluid's absolute sensors)
        A.m_flow = 0;
        A.h_outflow = Medium.h_default;
        A.Xi_outflow = Medium.X_default[1:Medium.nXi];
        A.C_outflow = zeros(Medium.nC);
        annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -45}}, color = {63, 63, 70}), Rectangle(extent = {{-80, 45}, {80, -45}}, radius = 20, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-70, 30}, {70, -30}}, textString = "Net", textColor = {63, 63, 70}), Line(points = {{0, -45}, {0, -100}}, color = {63, 63, 70}), Text(extent = {{-150, 79}, {150, 49}}, textString = "%name")}));
      end NetMedium;

      model PressureBoundary "Boundary of the net at a fixed pressure and temperature: a source or a sink; its arrow, running, the way the fluid goes"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Pressure(unit = "bar") = 1.0 "Pressure p, absolute (a source feeds only what is below it; an open tank is at its AmbientPressure)";
        parameter Real Temperature(unit = "degC") = 20.0 "Temperature T of what flows out";
        parameter Real X[Medium.nX](each unit = "kg/kg") = Medium.reference_X "Mass fractions of what flows out: a mixture's components (LiquidMixture: A, B, C, D, I)";
        Modelica.Fluid.Interfaces.FluidPort_b A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Real m_flow(unit = "kg/s") = -A.m_flow "Mass flow into the net";
      protected
        Modelica.Fluid.Sources.Boundary_pT node(redeclare package Medium = Medium, p = Pressure*1e5, T = Temperature + 273.15, X = X, nPorts = 1);
      equation
        // (the MSL's source checks this by a call, checkBoundary, which rumoca leaves out without a word)
        // (a fraction a rounding below 0 is a 0: the media take it so)
        assert(min(X) > -1e-9 and abs(sum(X) - 1) < 1e-6, "PressureBoundary: its mass fractions X must not be negative and must sum to 1; their least is " + String(min(X)) + ", their sum " + String(sum(X)));
        connect(node.ports[1], A);
        annotation(Icon(graphics = {Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Polygon(points = DynamicSelect({{-80, 25}, {20, 25}, {20, 50}, {80, 0}, {20, -50}, {20, -25}, {-80, -25}, {-80, 25}}, if m_flow >= 0 then {{-80, 25}, {20, 25}, {20, 50}, {80, 0}, {20, -50}, {20, -25}, {-80, -25}, {-80, 25}} else {{80, 25}, {-20, 25}, {-20, 50}, {-80, 0}, {-20, -50}, {-20, -25}, {80, -25}, {80, 25}}), lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{-150, 84}, {150, 54}}, textString = "%name")}));
      end PressureBoundary;

      model FlowBoundary "Boundary of the net at a given mass flow and specific enthalpy: flow into the net, A to the net positive"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Enthalpy(unit = "kJ/kg") = 100.0 "Specific enthalpy h of what flows in";
        Interfaces.RealInput MassFlow(unit = "kg/s", start = 0) "Mass flow into the net in kg/s" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
      protected
        Modelica.Fluid.Sources.MassFlowSource_h node(redeclare package Medium = Medium, use_m_flow_in = true, h = Enthalpy*1e3, nPorts = 1);
      equation
        connect(MassFlow, node.m_flow_in);
        connect(node.ports[1], A);
        annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Polygon(points = {{-80, 25}, {20, 25}, {20, 50}, {80, 0}, {20, -50}, {20, -25}, {-80, -25}, {-80, 25}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-70, 18}, {15, -18}}, textString = "F"), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{-100, -55}, {-2.1, -90}}, textString = DynamicSelect("", String(MassFlow, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.1, -55}, {100, -90}}, textString = DynamicSelect("", "kg/s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 84}, {150, 54}}, textString = "%name")}));
      end FlowBoundary;
    end Net;

    package Fittings "Pipes, junctions, orifices, filters"
      model Pipe "Pipe: pressure drop from length, diameter, wall roughness and elbows, the medium's own viscosity (Modelica.Fluid StaticPipe)"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Diameter(unit = "mm") = 200 "Inner diameter";
        parameter Real Length(unit = "m") = 1.0 "Length";
        parameter Real Roughness(unit = "mm") = 0.05 "Wall roughness";
        parameter Integer Elbows = 0 "Number of 90 degree elbows";
        parameter Real BendRatio = 5.0 "Ratio of an elbow's bend radius to the diameter";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      protected
        // ponytail: an elbow as its arc's length of straight pipe; its own bend loss not
        Modelica.Fluid.Pipes.StaticPipe pipe(redeclare package Medium = Medium, length = Length + Elbows*Modelica.Constants.pi/2*BendRatio*Diameter/1000, diameter = Diameter/1000, roughness = Roughness/1000);
      equation
        connect(A, pipe.port_a);
        connect(pipe.port_b, B);
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {-100, 0}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {100, 0}}, color = {168, 123, 0}, thickness = 0.45), Line(points = {{-100, 12}, {-100, -12}}, color = {63, 63, 70}), Line(points = {{100, 12}, {100, -12}}, color = {63, 63, 70}), Text(extent = {{-100, -15}, {-2.1, -50}}, textString = DynamicSelect("", String(m_flow, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.1, -15}, {100, -50}}, textString = DynamicSelect("", "kg/s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 46}, {150, 16}}, textString = "%name")}));
      end Pipe;

      model LongPipe "Long pipe that holds its liquid (not a gas or steam: its mass is taken at TemperatureStart and the medium's default pressure): a change of temperature at its inlet reaches its outlet after the transport time, the liquid's mass over the mass flow, and the liquid loses UAPerMetre*Length*(T - TAmbient) to the surroundings on its way; its pressure loss a Pipe's. Its water in Cells ideally mixed cells in a row, upwind either way: a sharp change at the inlet arrives spread over 2.6/sqrt(Cells) of the transport time (10 to 90 %), its middle on time; the temperatures along it in TP"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Length(unit = "m") = 100 "Length";
        parameter Real Diameter(unit = "mm") = 100 "Inner diameter";
        parameter Real Roughness(unit = "mm") = 0.05 "Wall roughness";
        parameter Real UAPerMetre(unit = "W/(m.K)") = 0.36 "Heat loss coefficient per metre to the surroundings, in W/(m.K): an insulation's 2*pi*lambda/ln(Do/D), lambda its conductivity, Do its outer diameter (50 mm of mineral wool, 0.04 W/(m.K), on a pipe of 100 mm: 0.36 W/(m.K)); 0: none";
        parameter Integer Cells = 50 "Number of cells along it: a change at the inlet arrives spread over 2.6/sqrt(Cells) of the transport time, 10 to 90 % (50: 0.36 of it, 100: 0.26); more cells cost more, steeply from some 100 on";
        parameter Real TemperatureStart(unit = "degC") = 20.0 "Temperature of its water at the start";
        parameter Real TransportTimeMax(unit = "s") = 86400 "Largest TransportTime: what it gives without flow (a day)";
        final parameter Real Volume(unit = "m3") = Modelica.Constants.pi/4*(Diameter/1000)^2*Length "Its water content";
        Interfaces.RealInput TAmbient(unit = "degC", start = 20) "Temperature of the surroundings in degC (the soil, the air): a signal, or, open, its value in the properties" annotation(Placement(transformation(origin = {60, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Interfaces.RealOutput Loss(unit = "kW") "Heat lost to the surroundings in kW" annotation(Placement(transformation(origin = {-50, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.RealOutput TransportTime(unit = "s") "Transport time in s at the present flow, its water's mass over the mass flow: what a change at its inlet would take to reach its outlet while the flow stays as it is (the water already in it arrives on its own schedule); at most TransportTimeMax" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.RealOutput T(unit = "degC") "Temperature in degC of the water leaving it: at B, the flow reversed at A" annotation(Placement(transformation(origin = {50, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Real TP[Cells + 1](each unit = "degC") = {noEvent(if m_flow >= 0 then (if k == 1 then TInA else water.Tn[k]) elseif k <= Cells then water.Tn[k + 1] else TInB) - 273.15 for k in 1:Cells + 1} "Temperatures along it, TP[k] at (k - 1)/Cells of its length from A: at the inlet what flows in (at rest the water in its first cell), then each cell's water where it leaves the cell (either way)";
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        Real dP(unit = "bar") = (A.p - B.p)/1e5 "Pressure loss";
      protected
        parameter Real Holdup(unit = "kg") = Volume*Medium.density_pTX(Medium.p_default, TemperatureStart + 273.15, Medium.X_default) "Mass of its water";
        Real TInA(unit = "K") = water.Tn[2] + water.inflow*(water.Tn[1] - water.Tn[2]) "At A what flows in, as the cells weigh it: without flow the first cell's water, not what stands outside";
        Real TInB(unit = "K") = water.Tn[Cells + 1] + water.inflow*(Medium.temperature_phX(B.p, inStream(B.h_outflow), Medium.X_default) - water.Tn[Cells + 1]) "At B, the flow reversed, what flows in; without flow the last cell's water";
        Pipe friction(redeclare package Medium = Medium, Length = Length, Diameter = Diameter, Roughness = Roughness) "Its pressure loss";
        // (the cells' own flow coefficient so large that their pressure loss is nil beside the pipe's)
        Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = Cells, V = Volume, T_start = TemperatureStart + 273.15, Kv = 1e5, G = UAPerMetre*Length/Cells);
      equation
        connect(A, friction.A);
        connect(friction.B, water.port_a);
        connect(water.port_b, B);
        assert(Holdup > 300*Volume, getInstanceName() + ": a LongPipe holds a liquid; its medium's density at TemperatureStart is " + String(Holdup/Volume) + " kg/m3, a gas's or steam's");
        water.Q_flow = {-water.G*(water.Tm[i] - TAmbient - 273.15) for i in 1:Cells};
        T = noEvent(if m_flow >= 0 then TP[Cells + 1] else TP[1]);
        TransportTime = Holdup/max(abs(m_flow), Holdup/TransportTimeMax);
        Loss = -sum(water.Q_flow)/1000;
        annotation(Icon(graphics = {Line(points = {{60, 90}, {60, 26}}, color = {37, 99, 235}), Line(points = {{-50, -90}, {-50, -26}}, color = {37, 99, 235}), Line(points = {{0, -90}, {0, -26}}, color = {37, 99, 235}), Line(points = {{50, -90}, {50, -26}}, color = {37, 99, 235}), Rectangle(extent = {{-90, 26}, {90, -26}}, lineColor = {63, 63, 70}, fillColor = {232, 232, 232}, fillPattern = FillPattern.Solid), Line(points = {{-90, 12}, {-78, 26}}, color = {63, 63, 70}), Line(points = {{-78, 12}, {-66, 26}}, color = {63, 63, 70}), Line(points = {{-66, 12}, {-54, 26}}, color = {63, 63, 70}), Line(points = {{-54, 12}, {-42, 26}}, color = {63, 63, 70}), Line(points = {{-42, 12}, {-30, 26}}, color = {63, 63, 70}), Line(points = {{-30, 12}, {-18, 26}}, color = {63, 63, 70}), Line(points = {{-18, 12}, {-6, 26}}, color = {63, 63, 70}), Line(points = {{-6, 12}, {6, 26}}, color = {63, 63, 70}), Line(points = {{6, 12}, {18, 26}}, color = {63, 63, 70}), Line(points = {{18, 12}, {30, 26}}, color = {63, 63, 70}), Line(points = {{30, 12}, {42, 26}}, color = {63, 63, 70}), Line(points = {{42, 12}, {54, 26}}, color = {63, 63, 70}), Line(points = {{54, 12}, {66, 26}}, color = {63, 63, 70}), Line(points = {{66, 12}, {78, 26}}, color = {63, 63, 70}), Line(points = {{78, 12}, {90, 26}}, color = {63, 63, 70}), Line(points = {{-90, -26}, {-78, -12}}, color = {63, 63, 70}), Line(points = {{-78, -26}, {-66, -12}}, color = {63, 63, 70}), Line(points = {{-66, -26}, {-54, -12}}, color = {63, 63, 70}), Line(points = {{-54, -26}, {-42, -12}}, color = {63, 63, 70}), Line(points = {{-42, -26}, {-30, -12}}, color = {63, 63, 70}), Line(points = {{-30, -26}, {-18, -12}}, color = {63, 63, 70}), Line(points = {{-18, -26}, {-6, -12}}, color = {63, 63, 70}), Line(points = {{-6, -26}, {6, -12}}, color = {63, 63, 70}), Line(points = {{6, -26}, {18, -12}}, color = {63, 63, 70}), Line(points = {{18, -26}, {30, -12}}, color = {63, 63, 70}), Line(points = {{30, -26}, {42, -12}}, color = {63, 63, 70}), Line(points = {{42, -26}, {54, -12}}, color = {63, 63, 70}), Line(points = {{54, -26}, {66, -12}}, color = {63, 63, 70}), Line(points = {{66, -26}, {78, -12}}, color = {63, 63, 70}), Line(points = {{78, -26}, {90, -12}}, color = {63, 63, 70}), Rectangle(extent = {{-90, 12}, {90, -12}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {100, 0}}, color = {168, 123, 0}, thickness = 0.45), Text(extent = {{-100, 60}, {30, 32}}, textString = DynamicSelect("", if TransportTime < TransportTimeMax then "τ = " + String(TransportTime, format = ".0f") + " s" else "no flow"), textColor = {71, 92, 167}), Text(extent = {{-150, 144}, {150, 114}}, textString = "%name")}));
      end LongPipe;

      model Joint "Junction of three branches: ideally mixed, no volume"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_a B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_a C(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
      equation
        connect(A, B);
        connect(A, C);
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-10, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {10, 0}}, color = {63, 63, 70}), Line(points = {{0, -90}, {0, -10}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {100, 0}}, color = {168, 123, 0}, thickness = 0.45), Line(points = {{0, 0}, {0, -100}}, color = {168, 123, 0}, thickness = 0.45), Ellipse(extent = {{-10, 10}, {10, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 44}, {150, 14}}, textString = "%name")}));
      end Joint;

      model Orifice "Orifice plate: pressure drop of a sharp-edged orifice in a pipe"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real PipeDiameter(unit = "mm") = 200 "Diameter of the pipe";
        parameter Real OrificeDiameter(unit = "mm") = 40 "Diameter of the orifice";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
      protected
        // (the loss of a thin sharp-edged orifice, contraction 0.61, at the pipe's velocity: zeta;
        // as a flow coefficient, Kv = 36000 A sqrt(2/zeta) with the pipe's area A)
        parameter Real beta2 = (OrificeDiameter/PipeDiameter)^2;
        parameter Real zeta = (1/(0.61*beta2) - 1)^2;
        Internal.KvResistance orifice(redeclare package Medium = Medium, Kv = 36000*Modelica.Constants.pi/4*(PipeDiameter/1000)^2*sqrt(2/zeta));
      equation
        connect(A, orifice.port_a);
        connect(orifice.port_b, B);
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-6, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {6, 0}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {100, 0}}, color = {168, 123, 0}, thickness = 0.45), Line(points = {{-6, 50}, {-6, -50}}, color = {63, 63, 70}, thickness = 0.35), Line(points = {{6, 50}, {6, -50}}, color = {63, 63, 70}, thickness = 0.35), Text(extent = {{-150, 84}, {150, 54}}, textString = "%name")}));
      end Orifice;

      model Nozzle "Nozzle: the pressure drop of a vessel's or apparatus' connection piece, by its Kvs"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Kvs);
      equation
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Polygon(points = {{-80, 40}, {80, 15}, {80, -15}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{-150, 74}, {150, 44}}, textString = "%name")}));
      end Nozzle;

      model Filter "Filter: a pressure loss that grows with the dirt it collects. Clean, its Kvs; the dirt closes the share Clogging of its free area, and a flow coefficient goes with the free area, Kv = Kv0 + (Kvs - Kv0)*(1 - Clogging): at the same flow its pressure loss is the clean one over (1 - Clogging)^2, and fully clogged it still passes Kv0. Each m3 passed from A to B closes the share CloggingRate of the area still free (dirt lands at random, and only what lands on free area closes some), so after V m3 from clean Clogging = 1 - e^(-CloggingRate*V) and its pressure loss is e^(2*CloggingRate*V) times the clean one: slow at first, steep towards the end. Only flow from A to B brings dirt, its volume at the density of what comes in at A; backwards it does not clog. Backwash knocks its dirt off: the share Backwash of it each second (the cake knocked off by water and compressed air pushed through it backwards, at the rate their flow makes), so that its dirt falls as e^(-Backwash*t) while it lasts. dP for a differential pressure switch; a rising edge of Clean (a new element) makes it clean within a second"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Kvs(unit = "m3/h") = 20.0 "Flow coefficient kVS, clean";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, fully clogged";
        parameter Real CloggingStart = 0.0 "Clogging at the start, 0..1: a dirty filter to start with (0.5: four times the clean pressure loss)";
        Interfaces.RealInput CloggingRate(unit = "1/m3", start = 0.01) "Share of the free area each m3 passed from A to B closes, in 1/m3 (0.01: 1 - e^-1 = 63 % clogged after 100 m3): a signal (dirtier water, a trainer's task), or, open, its value in the properties" annotation(Placement(transformation(origin = {-40, 70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.RealInput Backwash(unit = "1/s", start = 0) "Share of its dirt knocked off each second, in 1/s (0.1: e^-1 = 37 % left after 10 s): a backwash's, from the flow of what is pushed through it backwards (compressed air and water), or, open, its value in the properties" annotation(Placement(transformation(origin = {0, 70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.BooleanInput Clean "Rising edge: clean again within a second (Clogging 0), a new element or a backwash done at once" annotation(Placement(transformation(origin = {40, 70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Interfaces.RealOutput dP(unit = "bar") "Pressure difference A to B in bar, for a differential pressure switch" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Real Clogging = 1 - exp(-dirt) "Share of its free area closed by dirt, 0..1";
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      protected
        Real dirt(start = -log(1 - min(CloggingStart, 0.999999))) "The dirt it holds, as -ln of the free share it leaves: CloggingRate more for each m3 passed from A to B (a state, free: a snapshot restores it)";
        Medium.ThermodynamicState inflow "What comes in at A";
        Real rho(unit = "kg/m3") = Medium.density(inflow) "Its density: the volume passed from the mass";
        discrete Real cleanedAt(unit = "s", start = -1e10, fixed = true) "When Clean last rose (none yet: long before the start)";
        discrete Real begun(unit = "s", start = 0) "When this run began: a run from a snapshot at the snapshot's time";
        Boolean cleaning = time < cleanedAt + 1 "Being cleaned: within a second of Clean's rise";
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Kv0 + (Kvs - Kv0)*exp(-dirt));
      equation
        inflow = Medium.setState_phX(A.p, inStream(A.h_outflow), inStream(A.Xi_outflow));
        // (cleaned within its second, with a time constant of 0.05 s: e^-20 of the dirt is left; rumoca:
        // a reinit of the state beside a tank stops the run at its start, and a discrete value is not
        // restored from a snapshot)
        der(dirt) = if cleaning then -dirt/0.05 else CloggingRate*noEvent(max(m_flow, 0))/rho - max(Backwash, 0)*dirt;
        when initial() then
          begun = time;
        end when;
        // (a Clean of 1 as a run begins is no rise: a run from a snapshot taken after a cleaning,
        // its Clean still 1, would clean it again)
        when Clean then
          cleanedAt = if time > begun then time else pre(cleanedAt);
        end when;
        dP = (A.p - B.p)/1e5;
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{-40, 60}, {-40, 50}}, color = {37, 99, 235}), Line(points = {{0, 60}, {0, 50}}, color = {37, 99, 235}), Line(points = {{40, 60}, {40, 50}}, color = {124, 58, 237}), Line(points = {{-90, 0}, {-70, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {70, 0}}, color = {63, 63, 70}), Line(points = {{0, -60}, {0, -50}}, color = {37, 99, 235}), Rectangle(extent = {{-70, 50}, {70, -50}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-70, 0}}, color = {63, 63, 70}), Line(points = {{70, 0}, {100, 0}}, color = {63, 63, 70}), Rectangle(extent = DynamicSelect({{-6, 48}, {0, -48}}, {{-6 - 60*Clogging, 48}, {0, -48}}), lineColor = {160, 160, 164}, fillColor = {160, 160, 164}, fillPattern = FillPattern.Solid), Line(points = {{0, 50}, {0, -50}}, color = {63, 63, 70}, thickness = 0.5, pattern = LinePattern.Dash), Text(extent = {{14, -54}, {55.2, -84}}, textString = DynamicSelect("", String(dP, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{58.8, -54}, {100, -84}}, textString = DynamicSelect("", "bar"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 114}, {150, 84}}, textString = "%name")}));
      end Filter;
    end Fittings;

    package Valves "Valves; their drives: Automation.Drives"
      type ValveCharacteristic = enumeration(Linear "Linear", Quadratic "Quadratic", EqualPercentage "Equal percentage (rangeability 50)", Polygon "Polygon (CharacteristicPoints)") "Valve characteristic";

      model Valve "Valve, cock, flap or gate valve: flow by its Kvs, characteristic and position; Kv0 when closed"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter ValveCharacteristic Characteristic = ValveCharacteristic.Linear "Valve characteristic: opening against position";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, fully open";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, closed (its leakage)";
        parameter Real CharacteristicPoints[:, 2] = [0, 0; 100, 100] "Polygon: its points (position in %, Kv in % of Kvs), the positions rising; with Characteristic Polygon";
        Interfaces.RealInput Position(unit = "%", start = 0) "Valve position 0..100 % (from its drive's Y)" annotation(Placement(transformation(origin = {0, 80}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, Position, Kvs, Kv0, CharacteristicPoints));
      equation
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{0, 70}, {0, 0}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Polygon(points = {{-80, 40}, {0, 0}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{80, 40}, {0, 0}, {80, -40}, {80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{0, 0}, {0, 70}}, color = {63, 63, 70}), Text(extent = {{-100, -45}, {-2, -78}}, textString = DynamicSelect("", String(Position, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2, -45}, {100, -78}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -82}, {150, -112}}, textString = "%name"), Text(extent = {{30, 72}, {110, 44}}, textString = DynamicSelect("", if ShowState then (if Position > 1 then "Open" else "Closed") else ""), textColor = {63, 63, 70})}));
      end Valve;

      model ControlValve "Control valve with diaphragm actuator: flow by its Kvs, characteristic and position; Kv0 when closed"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter ValveCharacteristic Characteristic = ValveCharacteristic.Linear "Valve characteristic: opening against position";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, fully open";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, closed (its leakage)";
        parameter Real CharacteristicPoints[:, 2] = [0, 0; 100, 100] "Polygon: its points (position in %, Kv in % of Kvs), the positions rising; with Characteristic Polygon";
        Interfaces.RealInput Position(unit = "%", start = 0) "Valve position 0..100 % (from its drive's Y)" annotation(Placement(transformation(origin = {0, 80}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, Position, Kvs, Kv0, CharacteristicPoints));
      equation
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{0, 70}, {0, 65}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Polygon(points = {{-80, 40}, {0, 0}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{80, 40}, {0, 0}, {80, -40}, {80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{0, 0}, {0, 40}}, color = {63, 63, 70}), Polygon(points = {{30, 40}, {27.7, 49.6}, {21.2, 57.7}, {11.5, 63.1}, {0, 65}, {-11.5, 63.1}, {-21.2, 57.7}, {-27.7, 49.6}, {-30, 40}, {30, 40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-100, -45}, {-2, -78}}, textString = DynamicSelect("", String(Position, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2, -45}, {100, -78}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -82}, {150, -112}}, textString = "%name"), Text(extent = {{30, 72}, {110, 44}}, textString = DynamicSelect("", if ShowState then (if Position > 1 then "Open" else "Closed") else ""), textColor = {63, 63, 70})}));
      end ControlValve;

      model AngleValve "Angle valve: flow by its Kvs, characteristic and position; Kv0 when closed; B below"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter ValveCharacteristic Characteristic = ValveCharacteristic.Linear "Valve characteristic: opening against position";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, fully open";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, closed (its leakage)";
        parameter Real CharacteristicPoints[:, 2] = [0, 0; 100, 100] "Polygon: its points (position in %, Kv in % of Kvs), the positions rising; with Characteristic Polygon";
        Interfaces.RealInput Position(unit = "%", start = 0) "Valve position 0..100 % (from its drive's Y)" annotation(Placement(transformation(origin = {0, 80}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, Position, Kvs, Kv0, CharacteristicPoints));
      equation
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{0, 70}, {0, 0}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{0, -90}, {0, -80}}, color = {63, 63, 70}), Polygon(points = {{-80, 40}, {0, 0}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{-40, -80}, {0, 0}, {40, -80}, {-40, -80}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{0, -80}, {0, -100}}, color = {63, 63, 70}), Line(points = {{0, 0}, {0, 70}}, color = {63, 63, 70}), Text(extent = {{0, 50}, {47.9, 15}}, textString = DynamicSelect("", String(Position, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{52.1, 50}, {100, 15}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 124}, {150, 94}}, textString = "%name"), Text(extent = {{30, -62}, {120, -90}}, textString = DynamicSelect("", if ShowState then (if Position > 1 then "Open" else "Closed") else ""), textColor = {63, 63, 70})}));
      end AngleValve;

      model StopValve "Check valve: open for flow from A to B, closed against it (Kv0)"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, open";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, against the flow";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Kv0 + (Kvs - Kv0)*Modelica.Fluid.Utilities.regStep(A.p - B.p, 1, 0, 100));
      equation
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Polygon(points = {{-80, 40}, {0, 0}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{80, 40}, {0, 0}, {80, -40}, {80, 40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{-150, 74}, {150, 44}}, textString = "%name")}));
      end StopValve;

      model SafetyValve "Safety valve: opens as the pressure difference A to B passes OpeningPressure, within OpeningTime; closes below it by Blowdown"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter ValveCharacteristic Characteristic = ValveCharacteristic.Linear "Valve characteristic: opening against position";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, fully open";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, closed (its leakage)";
        parameter Real CharacteristicPoints[:, 2] = [0, 0; 100, 100] "Polygon: its points (position in %, Kv in % of Kvs), the positions rising; with Characteristic Polygon";
        parameter Real OpeningPressure(unit = "bar") = 10.0 "Opening pressure difference A to B";
        parameter Real OpeningTime(unit = "s") = 0.0 "Time to open fully (0: at once)";
        parameter Real Blowdown(unit = "bar") = 1.0 "It closes again this far below the opening pressure";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
        Real Position(unit = "%", start = 0) "Valve position 0..100 %";
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        discrete Boolean opening(start = false, fixed = true) "Open, or opening";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, Position, Kvs, Kv0, CharacteristicPoints));
      equation
        // (a latch on its last value: above the opening pressure open, below it less the hysteresis
        // closed; above already at the start: open)
        opening = if A.p - B.p > OpeningPressure*1e5 then true elseif A.p - B.p < (OpeningPressure - Blowdown)*1e5 then false else pre(opening);
        der(Position) = if opening and Position < 100 then 100/max(OpeningTime, 0.01) elseif not opening and Position > 0 then -100/max(OpeningTime, 0.01) else 0;
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{0, -90}, {0, -80}}, color = {63, 63, 70}), Polygon(points = {{-80, 40}, {0, 0}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{-40, -80}, {0, 0}, {40, -80}, {-40, -80}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{0, -80}, {0, -100}}, color = {63, 63, 70}), Line(points = {{0, 0}, {0, 20}, {-15, 30}, {15, 45}, {-15, 60}, {15, 75}, {0, 85}}, color = {63, 63, 70}), Text(extent = {{-150, 119}, {150, 89}}, textString = "%name"), Text(extent = {{30, -62}, {120, -90}}, textString = DynamicSelect("", if ShowState then (if Position > 1 then "Open" else "Closed") else ""), textColor = {63, 63, 70})}));
      end SafetyValve;

      model ThreeWayValve "Three-way valve: AB to A open by Position, AB to B by 100 % less it"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter ValveCharacteristic Characteristic = ValveCharacteristic.Linear "Valve characteristic: opening against position";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, fully open";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, closed (its leakage)";
        parameter Real CharacteristicPoints[:, 2] = [0, 0; 100, 100] "Polygon: its points (position in %, Kv in % of Kvs), the positions rising; with Characteristic Polygon";
        Interfaces.RealInput Position(unit = "%", start = 0) "Position 0..100 %: the way AB to A (from its drive's Y)" annotation(Placement(transformation(origin = {0, 80}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a AB(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
      protected
        Internal.KvResistance toA(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, Position, Kvs, Kv0, CharacteristicPoints));
        Internal.KvResistance toB(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, 100 - Position, Kvs, Kv0, CharacteristicPoints));
      equation
        connect(AB, toA.port_a);
        connect(toA.port_b, A);
        connect(AB, toB.port_a);
        connect(toB.port_b, B);
        annotation(Icon(graphics = {Line(points = {{0, 70}, {0, 0}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Line(points = {{0, -90}, {0, -80}}, color = {63, 63, 70}), Polygon(points = {{-80, 40}, {0, 0}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{80, 40}, {0, 0}, {80, -40}, {80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{-40, -80}, {0, 0}, {40, -80}, {-40, -80}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Position < 99 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{0, -80}, {0, -100}}, color = {63, 63, 70}), Line(points = {{0, 0}, {0, 70}}, color = {63, 63, 70}), Text(extent = {{10, 60}, {52.9, 25}}, textString = DynamicSelect("", String(Position, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{57.1, 60}, {100, 25}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 124}, {150, 94}}, textString = "%name")}));
      end ThreeWayValve;

      model CheckValve "Check valve with a spring: lets flow from A to B only, once the pressure difference A to B passes OpeningPressure; above it, it opens in proportion over OpeningBand to its Kvs, and below it and against the flow it is closed (Kv0). Its opening follows the pressure difference smoothly, without events, so it does not chatter. Behind a pump, an OpeningPressure above the static head holds what gravity would push through the pump while it stands. IsOpen: its disc lifted (on above 5 %, off below 1 %)"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, fully open";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, closed and against the flow (its leakage)";
        parameter Real OpeningPressure(unit = "bar") = 0.05 "Opening (cracking) pressure difference A to B: its spring; above a pump, more than the static head it is to hold";
        parameter Real OpeningBand(unit = "bar") = 0.05 "It opens fully this far above OpeningPressure (its spring's travel; 0.001 bar at least)";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Interfaces.BooleanOutput IsOpen "Its disc lifted: on as it opens past 5 %, off once it is below 1 % again" annotation(Placement(transformation(origin = {50, 100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput m_flow(unit = "kg/s") "Mass flow from A to B in kg/s" annotation(Placement(transformation(origin = {-50, 100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Real Opening(unit = "%") = 100*Fabelica.Internal.ramp((A.p - B.p - OpeningPressure*1e5)/max(OpeningBand*1e5, 100)) "Opening 0..100 %: shut up to OpeningPressure and against the flow, fully open OpeningBand above it";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Kv0 + (Kvs - Kv0)*Opening/100);
      equation
        IsOpen = if Opening > 5 then true elseif Opening < 1 then false else pre(IsOpen);
        m_flow = A.m_flow;
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Line(points = {{50, 90}, {50, 25}}, color = {124, 58, 237}), Line(points = {{-50, 90}, {-50, 25}}, color = {37, 99, 235}), Polygon(points = {{-80, 40}, {0, 0}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if IsOpen then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{80, 40}, {0, 0}, {80, -40}, {80, 40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{0, 0}, {0, 22}, {-15, 31}, {15, 45}, {-15, 59}, {15, 73}, {0, 82}}, color = {63, 63, 70}), Text(extent = {{-100, -45}, {-2, -78}}, textString = DynamicSelect("", String(m_flow, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2, -45}, {100, -78}}, textString = DynamicSelect("", "kg/s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -82}, {150, -112}}, textString = "%name"), Text(extent = {{30, 72}, {110, 44}}, textString = DynamicSelect("", if ShowState then (if IsOpen then "Open" else "Closed") else ""), textColor = {63, 63, 70})}));
      end CheckValve;

      model PressureReducer "Pressure reducing valve, self-acting: holds the pressure at its outlet B (absolute) at SetPressure by its own opening, a spring against the outlet's pressure; no drive, no signal needed. Closed at SetPressure and above, fully open at SetPressure - ProportionalBand and below, in proportion between: the more is drawn, the further the outlet falls below SetPressure, within the band; its Kvs limits what it passes. SetPressure: a signal, or, open, its value in the properties; PressureOut: its gauge. Closed, it leaks Kv0: with nothing drawn behind it, the outlet rises towards the inlet's pressure as far as that leak outweighs what is drawn"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, fully open";
        parameter Real Kv0(unit = "m3/h") = 0.00000001 "Flow coefficient kV0, closed (its leakage): less than what its consumers leak, closed, or the outlet creeps up";
        parameter Real ProportionalBand(unit = "bar") = 0.5 "Fully open this far below SetPressure (0.001 bar at least): the outlet's fall from no flow to its full opening";
        Interfaces.RealInput SetPressure(unit = "bar", start = 3) "Outlet pressure it holds, absolute, in bar: a signal, or, open, its value in the properties" annotation(Placement(transformation(origin = {0, 80}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Interfaces.RealOutput PressureOut(unit = "bar") "Outlet pressure in bar, absolute: its gauge" annotation(Placement(transformation(origin = {60, 80}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Real Opening(unit = "%") = 100*Fabelica.Internal.ramp((SetPressure*1e5 - B.p)/max(ProportionalBand*1e5, 100)) "Opening 0..100 %: closed at SetPressure, fully open ProportionalBand below it";
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = Kv0 + (Kvs - Kv0)*Opening/100);
      equation
        PressureOut = B.p/1e5;
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{60, 70}, {60, 44}}, color = {37, 99, 235}), Polygon(points = {{-80, 40}, {0, 0}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Opening > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{80, 40}, {0, 0}, {80, -40}, {80, 40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Opening > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{0, 0}, {0, 36}}, color = {63, 63, 70}), Ellipse(extent = {{-32, 52}, {32, 36}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{0, 52}, {0, 55}, {-9, 58}, {9, 62}, {-9, 66}, {0, 69}}, color = {63, 63, 70}), Line(points = {{32, 44}, {90, 44}, {90, 0}}, color = {63, 63, 70}), Text(extent = {{-100, -45}, {-2, -78}}, textString = DynamicSelect("", String(PressureOut, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2, -45}, {100, -78}}, textString = DynamicSelect("", "bar"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -82}, {150, -112}}, textString = "%name"), Text(extent = {{-110, 72}, {-30, 44}}, textString = DynamicSelect("", if ShowState then (if Opening > 1 then "Open" else "Closed") else ""), textColor = {63, 63, 70})}));
      end PressureReducer;
    end Valves;

    package Pumps "Pumps, compressors and turbines; their drives: Automation.Drives"
      model Pump "Pump: pressure rise quadratic in the mass flow, through ShutoffPressure and NominalPressure at NominalMassFlow, scaled by the speed squared; against the flow a check valve (Kv0)"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real ShutoffPressure(unit = "bar") = 5.0 "Pressure rise at zero flow (the shut-off head), the whole of it: larger than NominalPressure, or the pressure rise would grow with the flow";
        parameter Real NominalPressure(unit = "bar") = 4.0 "Pressure rise at NominalMassFlow";
        parameter Real NominalMassFlow(unit = "kg/s") = 1.0 "Mass flow at the nominal point";
        parameter Real Kv0(unit = "m3/h") = 0.001 "Flow coefficient against the flow (a check valve)";
        Interfaces.RealInput Speed(unit = "%", start = 0) "Speed 0..100 % (from its drive's Y, above it)" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        Real dP(unit = "bar") = (B.p - A.p)/1e5 "Pressure rise";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.PumpCurve curve(redeclare package Medium = Medium, n = Fabelica.Internal.lim(Speed/100, 0, 1), dp0 = ShutoffPressure*1e5, k = (ShutoffPressure - NominalPressure)*1e5/NominalMassFlow^2, k0 = 100/1000*(3600/Kv0)^2);
      equation
        assert(ShutoffPressure > NominalPressure, "ShutoffPressure, the pressure rise at zero flow, must be larger than NominalPressure: else the pump's pressure rise grows with its flow, and against a head it has no steady flow");
        connect(A, curve.port_a);
        connect(curve.port_b, B);
        annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 80}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Ellipse(extent = {{-80, 80}, {80, -80}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if abs(Speed) > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{0, 80}, {80, 0}, {0, -80}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{-100, -85}, {-1.7, -113}}, textString = DynamicSelect("", String(Speed, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.7, -85}, {100, -113}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -117}, {150, -147}}, textString = "%name"), Text(extent = {{-130, 112}, {-30, 84}}, textString = DynamicSelect("", if ShowState then (if abs(Speed) > 1 then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
      end Pump;

      model DisplacementPump "Positive displacement pump (gear, piston, diaphragm, hose): its flow follows its speed, forwards (A to B) and with a negative Speed backwards; the pressure it works against takes its share (its slip), at StallPressure all of full speed's flow. A metering pump, a laboratory rig's gear pump"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real NominalMassFlow(unit = "kg/s") = 1.0 "Mass flow at Speed 100 %, against no pressure";
        parameter Real StallPressure(unit = "bar") = 10.0 "Pressure rise that takes all of the flow at Speed 100 %: its slip grows with the pressure, linearly; above 0";
        Interfaces.RealInput Speed(unit = "%", start = 0) "Speed -100..100 %: forwards above 0, backwards below" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        Real dP(unit = "bar") = (B.p - A.p)/1e5 "Pressure rise";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.DisplacementCurve curve(redeclare package Medium = Medium, n = Fabelica.Internal.lim(Speed/100, -1, 1), m0 = NominalMassFlow, r = StallPressure*1e5/NominalMassFlow);
      equation
        assert(StallPressure > 0 and NominalMassFlow > 0, "DisplacementPump: its NominalMassFlow and its StallPressure must be above 0");
        connect(A, curve.port_a);
        connect(curve.port_b, B);
        annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 80}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Ellipse(extent = {{-80, 80}, {80, -80}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if abs(Speed) > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Ellipse(extent = {{-56, 28}, {0, -28}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{0, 28}, {56, -28}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{-100, -85}, {-1.7, -113}}, textString = DynamicSelect("", String(Speed, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.7, -85}, {100, -113}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -117}, {150, -147}}, textString = "%name"), Text(extent = {{-130, 112}, {-30, 84}}, textString = DynamicSelect("", if ShowState then (if abs(Speed) > 1 then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
      end DisplacementPump;

      model Compressor "Compressor: pressure rise quadratic in the volume flow at normal conditions, through ShutoffPressure and NominalPressure at NominalVolumeFlow, scaled by the speed squared; the gas compressed polytropic (PolytropicExponent); against the flow a check valve (Kv0)"
        replaceable package Medium = Modelica.Media.Air.DryAirNasa constrainedby Modelica.Media.Interfaces.PartialMedium "Medium: a gas (set by the net's NetMedium)";
        parameter Real ShutoffPressure(unit = "bar") = 5.0 "Pressure rise at zero flow (the shut-off head), the whole of it: larger than NominalPressure, or the pressure rise would grow with the flow";
        parameter Real NominalPressure(unit = "bar") = 4.0 "Pressure rise at NominalVolumeFlow";
        parameter Real NominalVolumeFlow(unit = "m3/s") = 1.0 "Volume flow at the nominal point, at normal conditions (0 degC, 1.01325 bar)";
        parameter Real Kv0(unit = "m3/h") = 0.001 "Flow coefficient against the flow (a check valve)";
        parameter Real PolytropicExponent = 1.4 "Polytropic exponent of its compression";
        Interfaces.RealInput Speed(unit = "%", start = 0) "Speed 0..100 % (from its drive's Y, above it)" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Interfaces.RealOutput P(unit = "kW") "Shaft power in kW: its mass flow times the enthalpy it adds" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        Real dP(unit = "bar") = (B.p - A.p)/1e5 "Pressure rise";
        Real T_out(unit = "degC") = compression.T_out - 273.15 "Temperature at its outlet";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        // (an ideal gas's, from its inlet's, A's: rumoca works out no medium's function of constants; not
        // compression's state_a, which is protected there)
        Medium.ThermodynamicState inlet = Medium.setState_phX(A.p, inStream(A.h_outflow), inStream(A.Xi_outflow)) "Its inlet's state";
        Real d_N = Medium.density(inlet)*101325/max(A.p, 1)*Medium.temperature(inlet)/273.15 "Its gas's density at normal conditions (0 degC, 1.01325 bar)";
        Internal.CompressorCurve compression(redeclare package Medium = Medium, n = Fabelica.Internal.lim(Speed/100, 0, 1), dp0 = ShutoffPressure*1e5, k = (ShutoffPressure - NominalPressure)*1e5/(NominalVolumeFlow*d_N)^2, k0 = 100/d_N*(3600/max(Kv0, 1e-9))^2, kappa = PolytropicExponent);
      equation
        assert(ShutoffPressure > NominalPressure, "ShutoffPressure, the pressure rise at zero flow, must be larger than NominalPressure: else the compressor's pressure rise grows with its flow, and against a head it has no steady flow");
        connect(A, compression.port_a);
        connect(compression.port_b, B);
        P = max(0, m_flow)*(B.h_outflow - inStream(A.h_outflow))/1000;
        annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 80}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Line(points = {{0, -90}, {0, -80}}, color = {37, 99, 235}), Ellipse(extent = {{-80, 80}, {80, -80}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if abs(Speed) > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-43.8, 67.9}, {68.9, 39.4}}, color = {63, 63, 70}), Line(points = {{-43.8, -67.9}, {68.9, -39.4}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{15, -82}, {80.7, -112}}, textString = DynamicSelect("", String(Speed, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{84.3, -82}, {150, -112}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 144}, {150, 114}}, textString = "%name"), Text(extent = {{-150, -82}, {-15, -112}}, textString = DynamicSelect("", if ShowState then (if abs(Speed) > 1 then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
      end Compressor;

      model Turbine "Turbine: a gas expanded from In to Out, polytropic; its flow coefficient and polytropic exponent from its operating point (OP_...); its power P in kW, times its Efficiency; against the flow a check valve (Kv0)"
        replaceable package Medium = Modelica.Media.Air.DryAirNasa constrainedby Modelica.Media.Interfaces.PartialMedium "Medium: a gas (set by the net's NetMedium)";
        parameter Real DesignGasFlow(unit = "kg/h") = 5000 "Gas flow at the operating point";
        parameter Real DesignPower(unit = "kW") = 200 "Power at the operating point";
        parameter Real DesignInletPressure(unit = "bar") = 15 "Pressure at its inlet at the operating point";
        parameter Real DesignOutletPressure(unit = "bar") = 5 "Pressure at its outlet at the operating point";
        parameter Real DesignInletTemperature(unit = "degC") = 400 "Temperature at its inlet at the operating point";
        parameter Real Efficiency(unit = "%") = 100 "Efficiency";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient against the flow (a check valve)";
        Modelica.Fluid.Interfaces.FluidPort_a In(redeclare package Medium = Medium) "Inlet" annotation(Placement(transformation(extent = {{-60, 90}, {-40, 110}})));
        Modelica.Fluid.Interfaces.FluidPort_b Out(redeclare package Medium = Medium) "Outlet" annotation(Placement(transformation(extent = {{40, -110}, {60, -90}})));
        Interfaces.RealOutput P(unit = "kW") "Power in kW (its shaft)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Real m_flow(unit = "kg/s") = In.m_flow "Mass flow from In to Out";
        Real dP(unit = "bar") = (In.p - Out.p)/1e5 "Pressure difference over it";
        Real T_out(unit = "degC") = expansion.T_out - 273.15 "Temperature at its outlet";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.TurbineCurve expansion(redeclare package Medium = Medium, m_op = DesignGasFlow, P_op = DesignPower, p_in_op = DesignInletPressure, p_out_op = DesignOutletPressure, T_in_op = DesignInletTemperature, eta = Efficiency, kv0 = Kv0) "(its parameters named otherwise: rumoca reads DesignGasFlow = DesignGasFlow as the expansion's own)";
      equation
        connect(In, expansion.port_a);
        connect(expansion.port_b, Out);
        P = expansion.P;
        annotation(Icon(graphics = {Line(points = {{-50, 90}, {-50, 25}}, color = {63, 63, 70}), Line(points = {{50, -90}, {50, -75}}, color = {63, 63, 70}), Line(points = {{100, 0}, {50, 0}}, color = {37, 99, 235}), Polygon(points = {{-50, 25}, {50, 75}, {50, -75}, {-50, -25}, {-50, 25}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if P > 0.1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-50, 100}, {-50, 25}}, color = {63, 63, 70}), Line(points = {{50, -75}, {50, -100}}, color = {63, 63, 70}), Line(points = {{50, 0}, {100, 0}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-100, -85}, {-31.7, -113}}, textString = DynamicSelect("", String(P, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{-28.3, -85}, {40, -113}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 144}, {150, 114}}, textString = "%name"), Text(extent = {{45, -85}, {150, -113}}, textString = DynamicSelect("", if ShowState then (if P > 0.1 then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
      end Turbine;

      model Shaft "Shaft of a machine set: what drives it (a turbine's P at Drive), what it drives (a compressor's P at Driven, a generator's Load) and its inertia set its speed, Inertia*w*dw/dt = Drive - Driven - Load (braked to a stop, it stays at rest); Speed in % of NominalSpeed to a compressor's or a pump's Speed"
        parameter Real Inertia(unit = "kg.m2") = 10 "Moment of inertia of all on the shaft (rotors, coupling, generator)";
        parameter Real NominalSpeed(unit = "1/min") = 3000 "Speed at 100 %";
        parameter Real SpeedStart(unit = "%") = 100 "Speed at the start";
        Interfaces.RealInput Drive(unit = "kW", start = 0) "Power driving it in kW (a turbine's P)" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput Driven(unit = "kW", start = 0) "Power a machine on it takes in kW (a compressor's P)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealInput Load(unit = "kW", start = 0) "Power taken off in kW (a generator's load): a signal, or, open, its value in the properties" annotation(Placement(transformation(origin = {0, -110}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput Speed(unit = "%") "Speed in % of NominalSpeed" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Real n(unit = "1/min") = w*30/Modelica.Constants.pi "Speed";
        Real Surplus(unit = "kW") = Drive - Driven - Load "Power left to speed it up (negative: it slows down)";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        parameter Real w_nom = NominalSpeed*Modelica.Constants.pi/30 "Speed at 100 % in rad/s";
        Real w(start = SpeedStart/100*w_nom, fixed = true) "Angular speed in rad/s";
      equation
        // (power is torque times speed; below 1 % of its speed taken as at 1 %: a shaft at rest has no torque from no power;
        // braked to a stop, it stays there until what drives it exceeds its load: it does not turn backwards)
        Inertia*der(w) = if w > 0 or Surplus > 0 then Surplus*1000/max(w, 0.01*w_nom) else 0;
        Speed = w/w_nom*100;
        annotation(Icon(graphics = {Line(points = {{-100, 40}, {-60, 40}}, color = {37, 99, 235}), Line(points = {{-100, -40}, {-60, -40}}, color = {37, 99, 235}), Line(points = {{0, -100}, {0, -70}}, color = {37, 99, 235}), Rectangle(extent = {{-100, 8}, {100, -8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-20, 70}, {20, -70}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Speed > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-60, 40}, {-100, 40}}, color = {63, 63, 70}), Line(points = {{-60, -40}, {-100, -40}}, color = {63, 63, 70}), Line(points = {{-60, 40}, {-60, 8}}, color = {63, 63, 70}), Line(points = {{-60, -40}, {-60, -8}}, color = {63, 63, 70}), Line(points = {{0, -70}, {0, -100}}, color = {63, 63, 70}), Text(extent = {{30, -40}, {88.2, -70}}, textString = DynamicSelect("", String(n, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{91.8, -40}, {150, -70}}, textString = DynamicSelect("", "1/min"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 104}, {150, 74}}, textString = "%name"), Text(extent = {{-150, -40}, {-30, -70}}, textString = DynamicSelect("", if ShowState then (if Speed > 1 then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
      end Shaft;
    end Pumps;

    package Vessels "Tanks and drums, and what a tank carries: jackets and an agitator"
      type TankPosition = enumeration(Vertically "Standing", Horizontally "Lying") "A tank's position";

      model StorageTank "Storage tank, standing or lying (Position), open or closed over a gas cushion (Closed): ports N[i] at their heights (above the level a port only takes in, at the gas pressure: two such at one node with a valve's outlet share its flow whatever the height of their lines, so give each line a port of its own), measuring points M[i]; heat Q in kW; empty: no outflow, open and full: it spills"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Volume(unit = "m3") = 1.0 "Volume V";
        parameter Real ShellLength(unit = "m") = 1.0 "Height (standing) or length (lying)";
        parameter TankPosition Position = TankPosition.Vertically "Standing (Vertically) or lying (Horizontally: a horizontal cylinder)";
        parameter Boolean Closed = false "Closed: a gas cushion above the liquid, compressed as it fills";
        parameter Real PressureStart(unit = "bar") = 1.0 "Closed: the gas cushion's pressure at the start";
        parameter Integer NumberOfPorts = 1 "Number of ports N";
        parameter Integer NumberOfMeasuringPoints = 1 "Number of measuring points M";
        parameter Real PortHeights[NumberOfPorts](each unit = "m") = {(i - 1)*Height/NumberOfPorts for i in 1:NumberOfPorts} "Height of each port over the bottom";
        parameter Real MeasuringPointHeights[NumberOfMeasuringPoints](each unit = "m") = zeros(NumberOfMeasuringPoints) "Height of each measuring point over the bottom";
        parameter Real AmbientPressure(unit = "bar") = 1.0 "Ambient pressure";
        parameter Real LevelStart(unit = "%") = 3.0 "Initial level, of its inner height";
        parameter Real XStart[Medium.nX](each unit = "kg/kg") = Medium.reference_X "Initial mass fractions: a mixture's components (LiquidMixture: A, B, C, D, I)";
        parameter Real TemperatureStart(unit = "degC") = 20.0 "Initial temperature";
        parameter Real FreeboardPercent(unit = "%") = 5 "Part of the volume it does not fill: above, it spills";
        parameter Real HeelPercent(unit = "%") = 0.5 "Part of the volume that stays when it runs empty: no outflow below";
        parameter Real PortDiameter(unit = "mm") = 0 "Inner diameter of its ports, their loss the velocity head; 0: sized for its volume in 3 min at 2.5 m/s (a small tank emptied faster wants wider ones)";
        final parameter Real Height(unit = "m") = if Position == TankPosition.Horizontally then 2*sqrt(Volume/(3.14159265358979*ShellLength)) else ShellLength "Its inner height: a lying one's diameter";
        Real level(unit = "m") = vessel.level "Level L";
        Real p_gas(unit = "bar") = vessel.p_gas/1e5 "Pressure above the liquid: the gas cushion's (closed), the ambient (open)";
        Real X[Medium.nX](each unit = "kg/kg") = vessel.medium.X "Mass fractions of its liquid (a mixture's components)";
        Real V_liquid(unit = "m3") = vessel.V "Volume of its liquid";
        Real mXi_source[Medium.nXi](each unit = "kg/s") = zeros(Medium.nXi) "Substance sources within (a reactor's reaction)";
        Real Q_inner(unit = "kW") = 0 "Heat from within (a reactor's reaction) in kW";
        Real T(unit = "degC") = vessel.medium.T - 273.15 "Temperature T";
        Real overflow(unit = "kg/s") = spill.m_flow "Mass flow it spills";
        Modelica.Fluid.Interfaces.FluidPort_b N[NumberOfPorts](redeclare each package Medium = Medium) "Ports, at their heights" annotation(Placement(transformation(extent = {{-100, -90}, {-80, 90}})), __fabelica(along = "if Position == TankPosition.Horizontally then 0.5 + (PortHeights/Height - 0.5)*110/180 else PortHeights/Height"));
        Interfaces.MeasureOut M[NumberOfMeasuringPoints] "Measuring points, at their heights" annotation(Placement(transformation(extent = {{80, -90}, {100, 90}})), __fabelica(along = "if Position == TankPosition.Horizontally then 0.5 + (MeasuringPointHeights/Height - 0.5)*110/180 else MeasuringPointHeights/Height"));
        Interfaces.RealInput Q(unit = "kW", start = 0) "Heat flow into the liquid in kW" annotation(Placement(transformation(origin = {0, -110}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
      protected
        parameter Real dPort = if PortDiameter > 0 then PortDiameter/1000 else sqrt(4*Volume/(180*2.5*Modelica.Constants.pi)) "Its ports' diameter: PortDiameter, or its volume in 3 min at 2.5 m/s";
        parameter Real heights[NumberOfPorts + 1] = cat(1, PortHeights, {(1 - FreeboardPercent/100)*Height}) "The ports' and the spill's (rumoca: not in the record's modifier)";
        parameter Real diameters[NumberOfPorts + 1] = cat(1, fill(dPort, NumberOfPorts), {0.5*sqrt(Volume/ShellLength)}) "The ports'; the spill's wide, half the tank's width: what overflows, out";
        parameter Real level_min = max(1e-3, HeelPercent/100*Height);
        Internal.Vessel vessel(redeclare package Medium = Medium, horizontal = Position == TankPosition.Horizontally, closed = Closed, V_total = Volume, len = ShellLength, level_start = LevelStart/100*Height, T_start = TemperatureStart + 273.15, X_start = XStart, mXi_source = mXi_source, p_ambient = AmbientPressure*1e5, p_gas_start = PressureStart*1e5, nPorts = NumberOfPorts + 1, use_portsData = true, portsData(diameter = diameters, height = heights), use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
        Internal.DryOutlet dry[NumberOfPorts](redeclare each package Medium = Medium) "Let out only while the tank is not empty";
        Modelica.Fluid.Valves.ValveLinear spill(redeclare package Medium = Medium, m_flow_nominal = 100, dp_nominal = 1e3) "Opens as the level passes the top";
        Modelica.Fluid.Sources.Boundary_pT ambient(redeclare package Medium = Medium, p = AmbientPressure*1e5, T = system.T_ambient, nPorts = 1) "Where it spills to";
        Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow heating;
        outer Modelica.Fluid.System system;
      equation
        for i in 1:NumberOfPorts loop
          connect(N[i], dry[i].port_a);
          connect(dry[i].port_b, vessel.ports[i]);
          dry[i].open = max(1e-9, min(1, (level - level_min)/level_min));
        end for;
        for i in 1:NumberOfMeasuringPoints loop
          M[i].L = level;
          M[i].p = p_gas + max(0, level - MeasuringPointHeights[i])*Medium.density(vessel.medium.state)*system.g/1e5;
          M[i].T = T;
          M[i].F = 0;
          M[i].D = Medium.density(vessel.medium.state);
          M[i].H = Height;
        end for;
        heating.Q_flow = (Q + Q_inner)*1000;
        connect(heating.port, vessel.heatPort);
        connect(vessel.ports[NumberOfPorts + 1], spill.port_a);
        connect(spill.port_b, ambient.ports[1]);
        // (a crack open below the top, 1e-6: closed, its port above the level leaves the block over
        // its pressure and flow singular, no Jacobian there for a steady state's search or a
        // linearization; it lets nothing through, the port above the level only takes in. A closed
        // tank's crack 1e-9: the same for its gas cushion, and below the ambient it draws in some
        // mg/s at most)
        spill.opening = if Closed then 1e-9 else max(1e-6, min(1, (level - heights[NumberOfPorts + 1])/(0.01*Height)));
        annotation(Icon(graphics = {Line(points = {{0, -100}, {0, -90}}, color = {37, 99, 235}), Rectangle(extent = DynamicSelect({{-80, -90}, {80, -30}}, {{-80, -90}, {80, -90 + 180*min(1, max(0, level/Height))}}), lineColor = {147, 194, 228}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid, visible = DynamicSelect(true, Position == TankPosition.Vertically)), Line(points = {{-80, 100}, {-80, -90}, {80, -90}, {80, 100}}, color = {63, 63, 70}, thickness = 0.3, visible = DynamicSelect(true, Position == TankPosition.Vertically)), Line(points = {{-80, 100}, {80, 100}}, color = {63, 63, 70}, thickness = 0.3, visible = DynamicSelect(false, Closed and Position == TankPosition.Vertically)), Rectangle(extent = DynamicSelect({{-75, -55}, {75, 0}}, {{-75, -55}, {75, -55 + 110*min(1, max(0, level/Height))}}), lineColor = {147, 194, 228}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid, visible = DynamicSelect(false, Position == TankPosition.Horizontally)), Line(points = {{-75, 55}, {75, 55}}, color = {63, 63, 70}, thickness = 0.3, visible = DynamicSelect(false, Position == TankPosition.Horizontally)), Line(points = {{-75, -55}, {75, -55}}, color = {63, 63, 70}, thickness = 0.3, visible = DynamicSelect(false, Position == TankPosition.Horizontally)), Line(points = {{-75, 55}, {-80.2, 53.1}, {-85, 47.6}, {-89.1, 38.9}, {-92.3, 27.5}, {-94.3, 14.2}, {-95, 0}, {-94.3, -14.2}, {-92.3, -27.5}, {-89.1, -38.9}, {-85, -47.6}, {-80.2, -53.1}, {-75, -55}}, color = {63, 63, 70}, thickness = 0.3, visible = DynamicSelect(false, Position == TankPosition.Horizontally)), Line(points = {{75, -55}, {80.2, -53.1}, {85, -47.6}, {89.1, -38.9}, {92.3, -27.5}, {94.3, -14.2}, {95, 0}, {94.3, 14.2}, {92.3, 27.5}, {89.1, 38.9}, {85, 47.6}, {80.2, 53.1}, {75, 55}}, color = {63, 63, 70}, thickness = 0.3, visible = DynamicSelect(false, Position == TankPosition.Horizontally)), Text(extent = {{-80, 20}, {-2.4, -20}}, textString = DynamicSelect("", String(100*level/Height, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.4, 20}, {80, -20}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-80, 92}, {-1.8, 62}}, textString = DynamicSelect("", String(p_gas, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right, visible = DynamicSelect(false, Closed)), Text(extent = {{1.8, 92}, {80, 62}}, textString = DynamicSelect("", "bar"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left, visible = DynamicSelect(false, Closed)), Text(extent = {{-150, 134}, {150, 104}}, textString = "%name")}));
      end StorageTank;

      model SteamDrum "Boiler drum for water and steam: closed, water and steam in equilibrium, level and pressure from mass and energy; N[1] the feed water at its bottom, N[2] the steam at its top; heat Q in kW (Modelica.Fluid DrumBoiler's evaporator)"
        replaceable package Medium = Modelica.Media.Water.StandardWater constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Two-phase medium (set by the net's NetMedium)";
        parameter Real Volume(unit = "m3") = 1.0 "Volume V";
        parameter Real ShellLength(unit = "m") = 1.0 "Height";
        parameter Real LevelStart(unit = "%") = 50 "Initial level, of the volume";
        parameter Real PressureStart(unit = "bar") = 1.0 "Initial pressure";
        parameter Real PortHeights[2](each unit = "m") = {0, ShellLength} "Height of its ports: the feed water at the bottom, the steam at the top";
        parameter Real m_D = 300*Volume "Mass of the drum metal in kg";
        parameter Real cp_D = 500 "Specific heat capacity of the drum metal in J/(kg.K)";
        Real p(unit = "bar") = evaporator.p/1e5 "Pressure";
        Real T(unit = "degC") = evaporator.T - 273.15 "Temperature (boiling)";
        Real level(unit = "m") = evaporator.V_l/Volume*ShellLength "Level";
        Modelica.Fluid.Interfaces.FluidPort_b N[2](redeclare each package Medium = Medium) "Feed water, steam" annotation(Placement(transformation(extent = {{-100, -90}, {-80, 90}})), __fabelica(along = "PortHeights/ShellLength"));
        Interfaces.MeasureOut M "Measuring point" annotation(Placement(transformation(extent = {{80, -10}, {100, 10}})));
        Interfaces.RealInput Q(unit = "kW", start = 0) "Heat flow in kW" annotation(Placement(transformation(origin = {0, -110}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
      protected
        Modelica.Fluid.Examples.DrumBoiler.BaseClasses.EquilibriumDrumBoiler evaporator(redeclare package Medium = Medium, m_D = m_D, cp_D = cp_D, V_t = Volume, V_l_start = LevelStart/100*Volume, p_start = PressureStart*1e5, energyDynamics = Modelica.Fluid.Types.Dynamics.FixedInitial, massDynamics = Modelica.Fluid.Types.Dynamics.FixedInitial) "(fixed initial values, as in Modelica.Fluid's DrumBoiler: free ones start from no water)";
        Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow heating;
      equation
        connect(N[1], evaporator.port_a);
        connect(evaporator.port_b, N[2]);
        heating.Q_flow = Q*1000;
        connect(heating.port, evaporator.heatPort);
        M.L = level;
        M.p = p;
        M.T = T;
        M.F = 0;
        M.D = evaporator.rho_l;
        M.H = ShellLength;
        annotation(Icon(graphics = {Line(points = {{0, -100}, {0, -80}}, color = {37, 99, 235}), Rectangle(extent = DynamicSelect({{-80, -80}, {80, -10}}, {{-80, -80}, {80, -80 + 140*min(1, max(0, level/ShellLength))}}), lineColor = {147, 194, 228}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-80, 60}, {80, -80}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.None), Polygon(points = {{25, 60}, {23.1, 67.7}, {17.7, 74.1}, {9.6, 78.5}, {0, 80}, {-9.6, 78.5}, {-17.7, 74.1}, {-23.1, 67.7}, {-25, 60}, {25, 60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{0, 80}, {0, 95}}, color = {63, 63, 70}), Text(extent = {{-80, 45}, {-1.8, 15}}, textString = DynamicSelect("", String(p, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.8, 45}, {80, 15}}, textString = DynamicSelect("", "bar"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 129}, {150, 99}}, textString = "%name")}));
      end SteamDrum;

      model HeatingJacket "Heating jacket of a tank: its medium through it from A to B (Kvs), a mixed volume; the heat flow k times Area times its temperature over the tank's (from the tank's measuring point M) to the tank (Q in kW, to its Q), the less the lower its level (LevelDependence); Q_In further heat into its medium (negative: a loss to the ambient)"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS of its passage";
        parameter Real LevelDependence(unit = "%") = 0 "How much the heat flow falls with the tank's level: 100 % none with the tank empty";
        parameter Real Volume(unit = "m3") = 0.1 "Its volume";
        parameter Real Area(unit = "m2") = 10 "Heat transfer area";
        parameter Real k(unit = "kW/(m2.K)") = 1 "Heat transfer coefficient";
        parameter Real TemperatureStart(unit = "degC") = 20 "Temperature at the start";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -50}, {-90, -30}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, 30}, {110, 50}})));
        Interfaces.MeasureIn M "The tank's measuring point (at its bottom)" annotation(Placement(transformation(origin = {-40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.RealOutput Q(unit = "kW") "Heat flow to the tank in kW (to its Q)" annotation(Placement(transformation(origin = {40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealInput Q_In(unit = "kW", start = 0) "Further heat into its medium in kW, besides the tank's (negative: a loss to the ambient)" annotation(Placement(transformation(extent = {{-120, 10}, {-100, 30}})));
        Real T(unit = "degC") = jacket.medium.T - 273.15 "Its temperature";
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance inlet(redeclare package Medium = Medium, Kv = Kvs);
        Modelica.Fluid.Vessels.ClosedVolume jacket(redeclare package Medium = Medium, V = Volume, nPorts = 2, use_portsData = false, use_HeatTransfer = true, T_start = TemperatureStart + 273.15, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
        Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow out;
      equation
        connect(A, inlet.port_a);
        connect(inlet.port_b, jacket.ports[1]);
        connect(jacket.ports[2], B);
        Q = k*Area*(1 - LevelDependence/100*(1 - min(1, max(0, M.L/max(M.H, 1e-9)))))*(T - M.T);
        out.Q_flow = (Q_In - Q)*1000;
        connect(out.port, jacket.heatPort);
        annotation(Icon(graphics = {Line(points = {{-90, -40}, {-80, -40}}, color = {63, 63, 70}), Line(points = {{90, 40}, {80, 40}}, color = {63, 63, 70}), Line(points = {{-40, 90}, {-40, -40}}, color = {37, 99, 235}), Line(points = {{40, 90}, {40, -40}}, color = {37, 99, 235}), Line(points = {{-100, 20}, {-80, 20}}, color = {37, 99, 235}), Line(points = {{-80, 60}, {-80, -60}, {80, -60}, {80, 60}}, color = {63, 63, 70}), Line(points = {{-60, 60}, {-60, -40}, {60, -40}, {60, 60}}, color = {63, 63, 70}), Rectangle(extent = {{-80, -40}, {-60, 60}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.1 or Q < -0.1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{60, -40}, {80, 60}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.1 or Q < -0.1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-80, -60}, {80, -40}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.1 or Q < -0.1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, -40}, {-80, -40}}, color = {63, 63, 70}), Line(points = {{80, 40}, {100, 40}}, color = {63, 63, 70}), Text(extent = {{-60, 20}, {-2.4, -20}}, textString = DynamicSelect("", String(Q, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.4, 20}, {60, -20}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -64}, {150, -94}}, textString = "%name"), Text(extent = {{-60, 95}, {60, 65}}, textString = DynamicSelect("", if ShowState then (if Q > 0.1 then "Heat" elseif Q < -0.1 then "Cool" else "Off") else ""), textColor = {63, 63, 70})}));
      end HeatingJacket;

      model ElectricJacket "Electric heating jacket of a tank: the heating power Q_In in kW to the tank (Q, to its Q)"
        Interfaces.RealInput Q_In(unit = "kW", start = 0) "Heating power in kW" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Q(unit = "kW") "Heat flow to the tank in kW (to its Q)" annotation(Placement(transformation(origin = {40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      equation
        Q = Q_In;
        annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Line(points = {{40, 90}, {40, -40}}, color = {37, 99, 235}), Line(points = {{-80, 60}, {-80, -60}, {80, -60}, {80, 60}}, color = {63, 63, 70}), Line(points = {{-60, 60}, {-60, -40}, {60, -40}, {60, 60}}, color = {63, 63, 70}), Line(points = {{-70, 50}, {-62, 40}, {-78, 25}, {-62, 10}, {-78, -5}, {-62, -20}, {-70, -30}}, color = DynamicSelect({63, 63, 70}, if Q > 0.1 then {63, 63, 70} else {128, 128, 128})), Line(points = {{70, 50}, {62, 40}, {78, 25}, {62, 10}, {78, -5}, {62, -20}, {70, -30}}, color = DynamicSelect({63, 63, 70}, if Q > 0.1 then {63, 63, 70} else {128, 128, 128})), Text(extent = {{-60, 20}, {-2.4, -20}}, textString = DynamicSelect("", String(Q, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.4, 20}, {60, -20}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -64}, {150, -94}}, textString = "%name"), Text(extent = {{-60, 95}, {60, 65}}, textString = DynamicSelect("", if ShowState then (if Q > 0.1 then "On" else "Off") else ""), textColor = {63, 63, 70})}));
      end ElectricJacket;

      model Agitator "Agitator of a tank: turns as its Speed (%%) says, shown; mixing is ideal in the tank anyway"
        Interfaces.RealInput Speed(unit = "%", start = 0) "Speed 0..100 % (from its drive's Y, above it)" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      equation
        annotation(Icon(graphics = {Ellipse(extent = {{-20, 90}, {20, 50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if abs(Speed) > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-20, 85}, {20, 55}}, textString = "M"), Line(points = {{0, 50}, {0, -60}}, color = {63, 63, 70}), Polygon(points = {{-60, -52}, {-5, -52}, {-5, -72}, {-60, -60}, {-60, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if abs(Speed) > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{60, -52}, {5, -52}, {5, -72}, {60, -60}, {60, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if abs(Speed) > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, -76}, {150, -106}}, textString = "%name"), Text(extent = {{25, 85}, {120, 55}}, textString = DynamicSelect("", if ShowState then (if abs(Speed) > 1 then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
      end Agitator;
    end Vessels;

    package Measurements "Measuring points and indicators"
      model MeasuringPoint "Measuring point in a pipe: its Measure the mass flow (absolute, kg/s), the pressure at A (bar) and the temperature (degC)"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Interfaces.MeasureOut Measure "The flow, pressure and temperature" annotation(Placement(transformation(origin = {0, 40}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
      protected
        // ponytail: a mixture's composition its medium's reference one here
        Real h = noEvent(if A.m_flow >= 0 then inStream(A.h_outflow) else inStream(B.h_outflow)) "Specific enthalpy of what passes";
      equation
        A.m_flow + B.m_flow = 0;
        A.p = B.p;
        A.h_outflow = inStream(B.h_outflow);
        B.h_outflow = inStream(A.h_outflow);
        A.Xi_outflow = inStream(B.Xi_outflow);
        B.Xi_outflow = inStream(A.Xi_outflow);
        A.C_outflow = inStream(B.C_outflow);
        B.C_outflow = inStream(A.C_outflow);
        Measure.F = abs(A.m_flow);
        Measure.p = A.p/1e5;
        Measure.T = Medium.temperature(Medium.setState_phX(A.p, h, Medium.reference_X)) - 273.15;
        Measure.L = 0;
        Measure.D = Medium.density(Medium.setState_phX(A.p, h, Medium.reference_X));
        Measure.H = 0;
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-12, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {12, 0}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {100, 0}}, color = {168, 123, 0}, thickness = 0.45), Line(points = {{0, 12}, {0, 30}}, color = {63, 63, 70}), Ellipse(extent = {{-12, 12}, {12, -12}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, -16}, {150, -46}}, textString = "%name")}));
      end MeasuringPoint;

      type LevelUnit = enumeration(m "m", mm "mm", ft "ft", inch "in", percent "%") "Unit of a level indicator";

      type PressureUnit = enumeration(bar "bar", mbar "mbar", Pa "Pa", kPa "kPa", MPa "MPa", psi "psi", atm "atm", Torr "Torr", mmHg "mmHg", inHg "inHg", inWC "inWC", mWS "mWS") "Unit of a pressure indicator";

      type TemperatureUnit = enumeration(degC "°C", degF "°F", K "K") "Unit of a temperature indicator";

      type FlowUnit = enumeration(kg_s "kg/s", kg_min "kg/min", kg_h "kg/h", kg_d "kg/d", g_s "g/s", g_min "g/min", g_h "g/h", g_d "g/d", t_s "t/s", t_min "t/min", t_h "t/h", t_d "t/d", lb_s "lb/s", lb_min "lb/min", lb_h "lb/h", lb_d "lb/d", m3_s "m³/s", m3_min "m³/min", m3_h "m³/h", m3_d "m³/d", l_s "l/s", l_min "l/min", l_h "l/h", l_d "l/d", ml_s "ml/s", ml_min "ml/min", ml_h "ml/h", ml_d "ml/d") "Unit of a flow indicator";

      model LevelIndicator "Level indicator: the level of its measuring point (Measure) as PV in its unit Unit, switches above and below"
        parameter String FunctionCode = "LI" "Its PCE task (DIN EN 62424)";
        parameter LevelUnit Unit = LevelUnit.m "Unit of PV and the switching values";
        parameter Boolean UseUpperLimit = false "Switch above UpperLimit";
        parameter Real UpperLimit = 0.0 "Upper switching value, in Unit";
        parameter Boolean UseLowerLimit = false "Switch below LowerLimit";
        parameter Real LowerLimit = 0.0 "Lower switching value, in Unit";
        parameter Fabelica.Automation.Logic.AlarmPriority Priority = Fabelica.Automation.Logic.AlarmPriority.None "Its alarm's priority while Above or Below is on (ISA-18.2: 1 Urgent, a protective function, a trip; 2 High; 3 Medium; 4 Low): a box beside its bubble in the palette's alarm color with its number; None, no alarm";
        Interfaces.MeasureIn Measure "Its measuring point" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput PV "Level in Unit" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Above "Above UpperLimit" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanOutput Below "Below LowerLimit" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      equation
        PV = if Unit == LevelUnit.m then (Measure.L) else if Unit == LevelUnit.mm then (Measure.L*1000) else if Unit == LevelUnit.ft then (Measure.L/0.3048) else if Unit == LevelUnit.inch then (Measure.L/0.0254) else if Unit == LevelUnit.percent then (100*Measure.L/max(Measure.H, 1e-9)) else Measure.L;
        // (a side switched off without its relation: an indicator that only shows makes no events)
        Above = if UseUpperLimit then PV > UpperLimit else false;
        Below = if UseLowerLimit then PV < LowerLimit else false;
        annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -55}}, color = {37, 99, 235}), Line(points = {{100, 40}, {37.6, 40}}, color = {37, 99, 235}), Line(points = {{100, 0}, {55, 0}}, color = {124, 58, 237}), Line(points = {{100, -40}, {37.6, -40}}, color = {124, 58, 237}), Ellipse(extent = {{-55, 55}, {55, -55}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-55, 0}, {55, 0}}, color = {63, 63, 70}), Text(extent = {{-45, 42}, {45, 10}}, textString = "LI"), Text(extent = {{-50, -8}, {50, -30}}, textString = DynamicSelect("", String(PV, significantDigits = 4) + " " + (if Unit == LevelUnit.m then "m" else if Unit == LevelUnit.mm then "mm" else if Unit == LevelUnit.ft then "ft" else if Unit == LevelUnit.inch then "in" else if Unit == LevelUnit.percent then "%" else "")), textColor = {71, 92, 167}), Rectangle(extent = {{42, 66}, {68, 42}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {226, 31, 40} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {236, 134, 41} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {245, 225, 27} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {145, 106, 173} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, (Above or Below) and Priority <> Fabelica.Automation.Logic.AlarmPriority.None)), Text(extent = {{42, 66}, {68, 42}}, textString = DynamicSelect("", if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then "1" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then "2" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then "3" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then "4" else ""), textColor = DynamicSelect({255, 255, 255}, if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {255, 255, 255} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {255, 255, 255} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {63, 63, 63} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {255, 255, 255} else {255, 255, 255}), visible = DynamicSelect(false, (Above or Below) and Priority <> Fabelica.Automation.Logic.AlarmPriority.None)), Text(extent = {{-150, 89}, {150, 59}}, textString = "%name")}));
      end LevelIndicator;

      model PressureIndicator "Pressure indicator: the pressure of its measuring point (Measure) as PV in its unit Unit, switches above and below"
        parameter String FunctionCode = "PI" "Its PCE task (DIN EN 62424)";
        parameter PressureUnit Unit = PressureUnit.bar "Unit of PV and the switching values";
        parameter Boolean UseUpperLimit = false "Switch above UpperLimit";
        parameter Real UpperLimit = 0.0 "Upper switching value, in Unit";
        parameter Boolean UseLowerLimit = false "Switch below LowerLimit";
        parameter Real LowerLimit = 0.0 "Lower switching value, in Unit";
        parameter Fabelica.Automation.Logic.AlarmPriority Priority = Fabelica.Automation.Logic.AlarmPriority.None "Its alarm's priority while Above or Below is on (ISA-18.2: 1 Urgent, a protective function, a trip; 2 High; 3 Medium; 4 Low): a box beside its bubble in the palette's alarm color with its number; None, no alarm";
        Interfaces.MeasureIn Measure "Its measuring point" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput PV "Pressure in Unit" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Above "Above UpperLimit" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanOutput Below "Below LowerLimit" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      equation
        PV = if Unit == PressureUnit.bar then (Measure.p) else if Unit == PressureUnit.mbar then (Measure.p*1000) else if Unit == PressureUnit.Pa then (Measure.p*1e5) else if Unit == PressureUnit.kPa then (Measure.p*100) else if Unit == PressureUnit.MPa then (Measure.p/10) else if Unit == PressureUnit.psi then (Measure.p*14.5037738) else if Unit == PressureUnit.atm then (Measure.p/1.01325) else if Unit == PressureUnit.Torr then (Measure.p*750.061683) else if Unit == PressureUnit.mmHg then (Measure.p*750.061683) else if Unit == PressureUnit.inHg then (Measure.p*29.5299831) else if Unit == PressureUnit.inWC then (Measure.p*401.865) else if Unit == PressureUnit.mWS then (Measure.p*10.1971621) else Measure.p;
        // (a side switched off without its relation: an indicator that only shows makes no events)
        Above = if UseUpperLimit then PV > UpperLimit else false;
        Below = if UseLowerLimit then PV < LowerLimit else false;
        annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -55}}, color = {37, 99, 235}), Line(points = {{100, 40}, {37.6, 40}}, color = {37, 99, 235}), Line(points = {{100, 0}, {55, 0}}, color = {124, 58, 237}), Line(points = {{100, -40}, {37.6, -40}}, color = {124, 58, 237}), Ellipse(extent = {{-55, 55}, {55, -55}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-55, 0}, {55, 0}}, color = {63, 63, 70}), Text(extent = {{-45, 42}, {45, 10}}, textString = "PI"), Text(extent = {{-50, -8}, {50, -30}}, textString = DynamicSelect("", String(PV, significantDigits = 4) + " " + (if Unit == PressureUnit.bar then "bar" else if Unit == PressureUnit.mbar then "mbar" else if Unit == PressureUnit.Pa then "Pa" else if Unit == PressureUnit.kPa then "kPa" else if Unit == PressureUnit.MPa then "MPa" else if Unit == PressureUnit.psi then "psi" else if Unit == PressureUnit.atm then "atm" else if Unit == PressureUnit.Torr then "Torr" else if Unit == PressureUnit.mmHg then "mmHg" else if Unit == PressureUnit.inHg then "inHg" else if Unit == PressureUnit.inWC then "inWC" else if Unit == PressureUnit.mWS then "mWS" else "")), textColor = {71, 92, 167}), Rectangle(extent = {{42, 66}, {68, 42}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {226, 31, 40} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {236, 134, 41} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {245, 225, 27} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {145, 106, 173} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, (Above or Below) and Priority <> Fabelica.Automation.Logic.AlarmPriority.None)), Text(extent = {{42, 66}, {68, 42}}, textString = DynamicSelect("", if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then "1" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then "2" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then "3" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then "4" else ""), textColor = DynamicSelect({255, 255, 255}, if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {255, 255, 255} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {255, 255, 255} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {63, 63, 63} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {255, 255, 255} else {255, 255, 255}), visible = DynamicSelect(false, (Above or Below) and Priority <> Fabelica.Automation.Logic.AlarmPriority.None)), Text(extent = {{-150, 89}, {150, 59}}, textString = "%name")}));
      end PressureIndicator;

      model TemperatureIndicator "Temperature indicator: the temperature of its measuring point (Measure) as PV in its unit Unit, switches above and below"
        parameter String FunctionCode = "TI" "Its PCE task (DIN EN 62424)";
        parameter TemperatureUnit Unit = TemperatureUnit.degC "Unit of PV and the switching values";
        parameter Boolean UseUpperLimit = false "Switch above UpperLimit";
        parameter Real UpperLimit = 0.0 "Upper switching value, in Unit";
        parameter Boolean UseLowerLimit = false "Switch below LowerLimit";
        parameter Real LowerLimit = 0.0 "Lower switching value, in Unit";
        parameter Fabelica.Automation.Logic.AlarmPriority Priority = Fabelica.Automation.Logic.AlarmPriority.None "Its alarm's priority while Above or Below is on (ISA-18.2: 1 Urgent, a protective function, a trip; 2 High; 3 Medium; 4 Low): a box beside its bubble in the palette's alarm color with its number; None, no alarm";
        Interfaces.MeasureIn Measure "Its measuring point" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput PV "Temperature in Unit" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Above "Above UpperLimit" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanOutput Below "Below LowerLimit" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      equation
        PV = if Unit == TemperatureUnit.degC then (Measure.T) else if Unit == TemperatureUnit.degF then (Measure.T*1.8 + 32) else if Unit == TemperatureUnit.K then (Measure.T + 273.15) else Measure.T;
        // (a side switched off without its relation: an indicator that only shows makes no events)
        Above = if UseUpperLimit then PV > UpperLimit else false;
        Below = if UseLowerLimit then PV < LowerLimit else false;
        annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -55}}, color = {37, 99, 235}), Line(points = {{100, 40}, {37.6, 40}}, color = {37, 99, 235}), Line(points = {{100, 0}, {55, 0}}, color = {124, 58, 237}), Line(points = {{100, -40}, {37.6, -40}}, color = {124, 58, 237}), Ellipse(extent = {{-55, 55}, {55, -55}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-55, 0}, {55, 0}}, color = {63, 63, 70}), Text(extent = {{-45, 42}, {45, 10}}, textString = "TI"), Text(extent = {{-50, -8}, {50, -30}}, textString = DynamicSelect("", String(PV, significantDigits = 4) + " " + (if Unit == TemperatureUnit.degC then "°C" else if Unit == TemperatureUnit.degF then "°F" else if Unit == TemperatureUnit.K then "K" else "")), textColor = {71, 92, 167}), Rectangle(extent = {{42, 66}, {68, 42}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {226, 31, 40} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {236, 134, 41} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {245, 225, 27} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {145, 106, 173} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, (Above or Below) and Priority <> Fabelica.Automation.Logic.AlarmPriority.None)), Text(extent = {{42, 66}, {68, 42}}, textString = DynamicSelect("", if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then "1" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then "2" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then "3" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then "4" else ""), textColor = DynamicSelect({255, 255, 255}, if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {255, 255, 255} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {255, 255, 255} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {63, 63, 63} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {255, 255, 255} else {255, 255, 255}), visible = DynamicSelect(false, (Above or Below) and Priority <> Fabelica.Automation.Logic.AlarmPriority.None)), Text(extent = {{-150, 89}, {150, 59}}, textString = "%name")}));
      end TemperatureIndicator;

      model FlowIndicator "Flow indicator: the flow of its measuring point (Measure) as PV in its unit Unit, switches above and below"
        parameter String FunctionCode = "FI" "Its PCE task (DIN EN 62424)";
        parameter FlowUnit Unit = FlowUnit.kg_s "Unit of PV and the switching values";
        parameter Boolean UseUpperLimit = false "Switch above UpperLimit";
        parameter Real UpperLimit = 0.0 "Upper switching value, in Unit";
        parameter Boolean UseLowerLimit = false "Switch below LowerLimit";
        parameter Real LowerLimit = 0.0 "Lower switching value, in Unit";
        parameter Fabelica.Automation.Logic.AlarmPriority Priority = Fabelica.Automation.Logic.AlarmPriority.None "Its alarm's priority while Above or Below is on (ISA-18.2: 1 Urgent, a protective function, a trip; 2 High; 3 Medium; 4 Low): a box beside its bubble in the palette's alarm color with its number; None, no alarm";
        Interfaces.MeasureIn Measure "Its measuring point" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput PV "Flow in Unit" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Above "Above UpperLimit" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanOutput Below "Below LowerLimit" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      equation
        PV = if Unit == FlowUnit.kg_s then (Measure.F*1) else if Unit == FlowUnit.kg_min then (Measure.F*1*60) else if Unit == FlowUnit.kg_h then (Measure.F*1*3600) else if Unit == FlowUnit.kg_d then (Measure.F*1*86400) else if Unit == FlowUnit.g_s then (Measure.F*1000) else if Unit == FlowUnit.g_min then (Measure.F*1000*60) else if Unit == FlowUnit.g_h then (Measure.F*1000*3600) else if Unit == FlowUnit.g_d then (Measure.F*1000*86400) else if Unit == FlowUnit.t_s then (Measure.F*0.001) else if Unit == FlowUnit.t_min then (Measure.F*0.001*60) else if Unit == FlowUnit.t_h then (Measure.F*0.001*3600) else if Unit == FlowUnit.t_d then (Measure.F*0.001*86400) else if Unit == FlowUnit.lb_s then (Measure.F*2.20462262) else if Unit == FlowUnit.lb_min then (Measure.F*2.20462262*60) else if Unit == FlowUnit.lb_h then (Measure.F*2.20462262*3600) else if Unit == FlowUnit.lb_d then (Measure.F*2.20462262*86400) else if Unit == FlowUnit.m3_s then (Measure.F*1/max(Measure.D, 1e-9)) else if Unit == FlowUnit.m3_min then (Measure.F*1/max(Measure.D, 1e-9)*60) else if Unit == FlowUnit.m3_h then (Measure.F*1/max(Measure.D, 1e-9)*3600) else if Unit == FlowUnit.m3_d then (Measure.F*1/max(Measure.D, 1e-9)*86400) else if Unit == FlowUnit.l_s then (Measure.F*1000/max(Measure.D, 1e-9)) else if Unit == FlowUnit.l_min then (Measure.F*1000/max(Measure.D, 1e-9)*60) else if Unit == FlowUnit.l_h then (Measure.F*1000/max(Measure.D, 1e-9)*3600) else if Unit == FlowUnit.l_d then (Measure.F*1000/max(Measure.D, 1e-9)*86400) else if Unit == FlowUnit.ml_s then (Measure.F*1e6/max(Measure.D, 1e-9)) else if Unit == FlowUnit.ml_min then (Measure.F*1e6/max(Measure.D, 1e-9)*60) else if Unit == FlowUnit.ml_h then (Measure.F*1e6/max(Measure.D, 1e-9)*3600) else if Unit == FlowUnit.ml_d then (Measure.F*1e6/max(Measure.D, 1e-9)*86400) else Measure.F;
        // (a side switched off without its relation: an indicator that only shows makes no events)
        Above = if UseUpperLimit then PV > UpperLimit else false;
        Below = if UseLowerLimit then PV < LowerLimit else false;
        annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -55}}, color = {37, 99, 235}), Line(points = {{100, 40}, {37.6, 40}}, color = {37, 99, 235}), Line(points = {{100, 0}, {55, 0}}, color = {124, 58, 237}), Line(points = {{100, -40}, {37.6, -40}}, color = {124, 58, 237}), Ellipse(extent = {{-55, 55}, {55, -55}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-55, 0}, {55, 0}}, color = {63, 63, 70}), Text(extent = {{-45, 42}, {45, 10}}, textString = "FI"), Text(extent = {{-50, -8}, {50, -30}}, textString = DynamicSelect("", String(PV, significantDigits = 4) + " " + (if Unit == FlowUnit.kg_s then "kg/s" else if Unit == FlowUnit.kg_min then "kg/min" else if Unit == FlowUnit.kg_h then "kg/h" else if Unit == FlowUnit.kg_d then "kg/d" else if Unit == FlowUnit.g_s then "g/s" else if Unit == FlowUnit.g_min then "g/min" else if Unit == FlowUnit.g_h then "g/h" else if Unit == FlowUnit.g_d then "g/d" else if Unit == FlowUnit.t_s then "t/s" else if Unit == FlowUnit.t_min then "t/min" else if Unit == FlowUnit.t_h then "t/h" else if Unit == FlowUnit.t_d then "t/d" else if Unit == FlowUnit.lb_s then "lb/s" else if Unit == FlowUnit.lb_min then "lb/min" else if Unit == FlowUnit.lb_h then "lb/h" else if Unit == FlowUnit.lb_d then "lb/d" else if Unit == FlowUnit.m3_s then "m³/s" else if Unit == FlowUnit.m3_min then "m³/min" else if Unit == FlowUnit.m3_h then "m³/h" else if Unit == FlowUnit.m3_d then "m³/d" else if Unit == FlowUnit.l_s then "l/s" else if Unit == FlowUnit.l_min then "l/min" else if Unit == FlowUnit.l_h then "l/h" else if Unit == FlowUnit.l_d then "l/d" else if Unit == FlowUnit.ml_s then "ml/s" else if Unit == FlowUnit.ml_min then "ml/min" else if Unit == FlowUnit.ml_h then "ml/h" else if Unit == FlowUnit.ml_d then "ml/d" else "")), textColor = {71, 92, 167}), Rectangle(extent = {{42, 66}, {68, 42}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {226, 31, 40} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {236, 134, 41} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {245, 225, 27} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {145, 106, 173} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, (Above or Below) and Priority <> Fabelica.Automation.Logic.AlarmPriority.None)), Text(extent = {{42, 66}, {68, 42}}, textString = DynamicSelect("", if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then "1" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then "2" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then "3" elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then "4" else ""), textColor = DynamicSelect({255, 255, 255}, if (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {255, 255, 255} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {255, 255, 255} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {63, 63, 63} elseif (Above or Below) and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {255, 255, 255} else {255, 255, 255}), visible = DynamicSelect(false, (Above or Below) and Priority <> Fabelica.Automation.Logic.AlarmPriority.None)), Text(extent = {{-150, 89}, {150, 59}}, textString = "%name")}));
      end FlowIndicator;
    end Measurements;

    package HeatExchangers "Heat exchangers and heaters"
      type FlowArrangement = enumeration(CounterFlow "Counter flow", ParallelFlow "Parallel flow") "How a heat exchanger's two sides run along each other";

      model PlateHeatExchanger "Plate heat exchanger, discretized (HeatExchanger along its plate): product side P1 to P2, service side S1 to S2, each N ideally mixed cells; product cell i and the service cell beside it pass K times Area/N times the difference of their mean temperatures (of what flows in and out); counter or parallel flow; the temperature profile along the plate in TP and TS"
        replaceable package Medium_1 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the product side (set by its net)";
        replaceable package Medium_2 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the service side (set by its net)";
        parameter Real Area(unit = "m2") = 10 "Exchange area";
        parameter Real K(unit = "W/(m2.K)") = 500 "Heat transfer coefficient";
        parameter FlowArrangement Arrangement = FlowArrangement.CounterFlow "Counter flow: S1, the service side's inlet, beside P2, the product side's outlet; parallel flow: beside P1";
        parameter Integer N = 20 "Number of cells per side along the plate (enough: K*Area/N well below a side's m_flow*cp)";
        parameter Real ProductKvs(unit = "m3/h") = 100 "Flow coefficient of the product side";
        parameter Real ServiceKvs(unit = "m3/h") = 100 "Flow coefficient of the service side";
        parameter Real ProductVolume(unit = "m3") = 0.01 "Holdup of the product side";
        parameter Real ServiceVolume(unit = "m3") = 0.01 "Holdup of the service side";
        parameter Real TemperatureStart(unit = "degC") = 20.0 "Initial temperature of both sides";
        Real TP[N + 1](each unit = "degC") = {sideP.Tn[k] - 273.15 for k in 1:N + 1} "Temperatures of the product side along the plate, TP[k] at (k - 1)/N of it: TP[1] at P1, TP[N + 1] at P2";
        Real TS[N + 1](each unit = "degC") = {(if Arrangement == FlowArrangement.CounterFlow then sideS.Tn[N + 2 - k] else sideS.Tn[k]) - 273.15 for k in 1:N + 1} "Temperatures of the service side along the plate, each beside TP's";
        Real Q(unit = "kW") = sum(sideP.Q_flow)/1000 "Heat flow from the service side to the product side";
        Modelica.Fluid.Interfaces.FluidPort_a P1(redeclare package Medium = Medium_1) "Product in" annotation(Placement(transformation(extent = {{-110, 30}, {-90, 50}})));
        Modelica.Fluid.Interfaces.FluidPort_b P2(redeclare package Medium = Medium_1) "Product out" annotation(Placement(transformation(extent = {{90, 30}, {110, 50}})));
        Modelica.Fluid.Interfaces.FluidPort_a S1(redeclare package Medium = Medium_2) "Service in" annotation(Placement(transformation(extent = {{90, -50}, {110, -30}})));
        Modelica.Fluid.Interfaces.FluidPort_b S2(redeclare package Medium = Medium_2) "Service out" annotation(Placement(transformation(extent = {{-110, -50}, {-90, -30}})));
      protected
        Internal.HeatExchangerChannel sideP(redeclare package Medium = Medium_1, N = N, V = ProductVolume, T_start = TemperatureStart + 273.15, Kv = ProductKvs, G = K*Area/N);
        Internal.HeatExchangerChannel sideS(redeclare package Medium = Medium_2, N = N, V = ServiceVolume, T_start = TemperatureStart + 273.15, Kv = ServiceKvs, G = K*Area/N);
      equation
        connect(P1, sideP.port_a);
        connect(sideP.port_b, P2);
        connect(S1, sideS.port_a);
        connect(sideS.port_b, S2);
        sideP.Q_flow = {K*Area/N*((if Arrangement == FlowArrangement.CounterFlow then sideS.Tm[N + 1 - i] else sideS.Tm[i]) - sideP.Tm[i]) for i in 1:N};
        sideS.Q_flow = {-(if Arrangement == FlowArrangement.CounterFlow then sideP.Q_flow[N + 1 - i] else sideP.Q_flow[i]) for i in 1:N};
        annotation(Icon(graphics = {Line(points = {{-90, 40}, {-80, 40}}, color = {63, 63, 70}), Line(points = {{90, 40}, {80, 40}}, color = {63, 63, 70}), Line(points = {{90, -40}, {80, -40}}, color = {63, 63, 70}), Line(points = {{-90, -40}, {-80, -40}}, color = {63, 63, 70}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-48, 52}, {-48, -52}}, color = {63, 63, 70}), Line(points = {{-24, 52}, {-24, -52}}, color = {63, 63, 70}), Line(points = {{0, 52}, {0, -52}}, color = {63, 63, 70}), Line(points = {{24, 52}, {24, -52}}, color = {63, 63, 70}), Line(points = {{48, 52}, {48, -52}}, color = {63, 63, 70}), Line(points = {{-100, 40}, {-80, 40}}, color = {63, 63, 70}), Line(points = {{80, 40}, {100, 40}}, color = {63, 63, 70}), Line(points = {{-100, -40}, {-80, -40}}, color = {63, 63, 70}), Line(points = {{80, -40}, {100, -40}}, color = {63, 63, 70}), Line(points = {{-80, 40}, {80, 40}}, color = {63, 63, 70}), Polygon(points = {{58, 48}, {74, 40}, {58, 32}, {58, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {80, -40}}, color = {63, 63, 70}), Polygon(points = {{-58, -32}, {-74, -40}, {-58, -48}, {-58, -32}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid, visible = DynamicSelect(true, Arrangement == FlowArrangement.CounterFlow)), Polygon(points = {{58, -32}, {74, -40}, {58, -48}, {58, -32}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid, visible = DynamicSelect(false, Arrangement == FlowArrangement.ParallelFlow)), Text(extent = {{-100, -70}, {-2.1, -105}}, textString = DynamicSelect("", String(Q, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.1, -70}, {100, -105}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end PlateHeatExchanger;

      model HeatExchanger "Heat exchanger: product side P1 to P2, service side S1 to S2, heat flow K times Area times their temperature difference; two ideally mixed volumes"
        replaceable package Medium_1 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the product side (set by its net)";
        replaceable package Medium_2 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the service side (set by its net)";
        parameter Real Area(unit = "m2") = 10 "Exchange area";
        parameter Real K(unit = "W/(m2.K)") = 500 "Heat transfer coefficient";
        parameter Real ProductKvs(unit = "m3/h") = 100 "Flow coefficient of the product side";
        parameter Real ServiceKvs(unit = "m3/h") = 100 "Flow coefficient of the service side";
        parameter Real TemperatureStart(unit = "degC") = 20.0 "Initial temperature of both sides";
        Real TP(unit = "degC") = sideP.medium.T - 273.15 "Temperature of the product side";
        Real TS(unit = "degC") = sideS.medium.T - 273.15 "Temperature of the service side";
        Real Q(unit = "kW") = wall.Q_flow/1000 "Heat flow from the service side to the product side";
        Modelica.Fluid.Interfaces.FluidPort_a P1(redeclare package Medium = Medium_1) "Product in" annotation(Placement(transformation(extent = {{-110, 30}, {-90, 50}})));
        Modelica.Fluid.Interfaces.FluidPort_b P2(redeclare package Medium = Medium_1) "Product out" annotation(Placement(transformation(extent = {{90, 30}, {110, 50}})));
        Modelica.Fluid.Interfaces.FluidPort_a S1(redeclare package Medium = Medium_2) "Service in" annotation(Placement(transformation(extent = {{90, -50}, {110, -30}})));
        Modelica.Fluid.Interfaces.FluidPort_b S2(redeclare package Medium = Medium_2) "Service out" annotation(Placement(transformation(extent = {{-110, -50}, {-90, -30}})));
      protected
        Internal.KvResistance inP(redeclare package Medium = Medium_1, Kv = ProductKvs);
        Internal.KvResistance inS(redeclare package Medium = Medium_2, Kv = ServiceKvs);
        Modelica.Fluid.Vessels.ClosedVolume sideP(redeclare package Medium = Medium_1, V = 0.01, T_start = TemperatureStart + 273.15, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
        Modelica.Fluid.Vessels.ClosedVolume sideS(redeclare package Medium = Medium_2, V = 0.01, T_start = TemperatureStart + 273.15, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
        Modelica.Thermal.HeatTransfer.Components.ThermalConductor wall(G = K*Area);
      equation
        connect(P1, inP.port_a);
        connect(inP.port_b, sideP.ports[1]);
        connect(sideP.ports[2], P2);
        connect(S1, inS.port_a);
        connect(inS.port_b, sideS.ports[1]);
        connect(sideS.ports[2], S2);
        connect(sideS.heatPort, wall.port_a);
        connect(wall.port_b, sideP.heatPort);
        annotation(Icon(graphics = {Line(points = {{-90, 40}, {-63.3, 40}}, color = {63, 63, 70}), Line(points = {{90, 40}, {63.3, 40}}, color = {63, 63, 70}), Line(points = {{90, -40}, {63.3, -40}}, color = {63, 63, 70}), Line(points = {{-90, -40}, {-63.3, -40}}, color = {63, 63, 70}), Ellipse(extent = {{-75, 75}, {75, -75}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 40}, {-55, 40}, {-35, -35}, {-10, 40}, {15, -35}, {40, 40}, {55, 40}, {100, 40}}, color = {63, 63, 70}), Line(points = {{-100, -40}, {-66, -40}}, color = {63, 63, 70}), Line(points = {{66, -40}, {100, -40}}, color = {63, 63, 70}), Text(extent = {{-100, -80}, {-2.1, -115}}, textString = DynamicSelect("", String(Q, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.1, -80}, {100, -115}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 109}, {150, 79}}, textString = "%name")}));
      end HeatExchanger;

      model ElectricHeater "Electric heater in a line: its power Power in kW all into the medium (negative: cooling); an ideally mixed volume"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Volume(unit = "m3") = 0.1 "Volume";
        parameter Real Kvs(unit = "m3/h") = 360 "Flow coefficient: from a pressure loss dp (Pa) at a mass flow m_flow (kg/s) and a density rho (kg/m3), 3600*m_flow/sqrt(rho*dp/100)";
        parameter Real TemperatureStart(unit = "degC") = 20.0 "Initial temperature";
        parameter Real PressureStart(unit = "bar") = 1.01325 "Initial pressure: in a gas line its line's (a liquid's follows at once)";
        Interfaces.RealInput Power(unit = "kW", start = 0) "Electric power in kW" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Real T(unit = "degC") = volume.medium.T - 273.15 "Temperature in it and at its outlet";
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        Real dP(unit = "bar") = (A.p - B.p)/1e5 "Pressure loss";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance inlet(redeclare package Medium = Medium, Kv = Kvs);
        Modelica.Fluid.Vessels.ClosedVolume volume(redeclare package Medium = Medium, V = Volume, T_start = TemperatureStart + 273.15, p_start = PressureStart*1e5, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
        Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow heating;
      equation
        connect(A, inlet.port_a);
        connect(inlet.port_b, volume.ports[1]);
        connect(volume.ports[2], B);
        heating.Q_flow = Power*1000;
        connect(heating.port, volume.heatPort);
        annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 50}}, color = {37, 99, 235}), Rectangle(extent = {{-90, 50}, {90, -50}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-70, 0}, {-50, 35}, {-20, -35}, {10, 35}, {40, -35}, {70, 0}}, color = DynamicSelect({63, 63, 70}, if Power > 0.001 then {63, 63, 70} else {128, 128, 128})), Line(points = {{-100, 0}, {-90, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{-100, -60}, {-2.1, -95}}, textString = DynamicSelect("", String(Power, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.1, -60}, {100, -95}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -99}, {150, -129}}, textString = "%name"), Text(extent = {{20, 85}, {110, 57}}, textString = DynamicSelect("", if ShowState then (if Power > 0.001 then "On" elseif Power < -0.001 then "Cool" else "Off") else ""), textColor = {63, 63, 70})}));
      end ElectricHeater;
    end HeatExchangers;

    package Combustion "Burners"
      model Burner "Burner: its fuel through it from A to B (Kvs); lit by Ignition while fuel flows, its heat Q = mass flow times HeatingValue (kW), to a tank's or heat exchanger's Q; no fuel: the flame goes out"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real HeatingValue(unit = "MJ/kg") = 10.0 "Heating value of its fuel (natural gas 53, fuel oil 45)";
        parameter Real Kvs(unit = "m3/h") = 0.1 "Flow coefficient kVS";
        parameter Real Kv0(unit = "m3/h") = 0.000001 "Flow coefficient kV0, its leakage";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -70}, {-90, -50}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -70}, {110, -50}})));
        Interfaces.BooleanInput Ignition "Ignition: lights it while fuel flows" annotation(Placement(transformation(extent = {{-120, 20}, {-100, 40}})));
        Interfaces.RealOutput Q(unit = "kW") "Heat flow in kW" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Boolean burning(start = false) "Its flame burns";
        Real m_flow(unit = "kg/s") = A.m_flow "Fuel mass flow from A to B";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = max(Kv0, Kvs));
      equation
        connect(A, resistance.port_a);
        connect(resistance.port_b, B);
        burning = if m_flow <= 1e-6 then false elseif Ignition then true else pre(burning) "(a latch: lit by Ignition, out without fuel)";
        Q = if burning then m_flow*HeatingValue*1000 else 0;
        annotation(Icon(graphics = {Line(points = {{-90, -60}, {0, -60}}, color = {63, 63, 70}), Line(points = {{90, -60}, {0, -60}}, color = {63, 63, 70}), Line(points = {{-100, 30}, {-18.8, 30}}, color = {124, 58, 237}), Line(points = {{0, 90}, {0, 25}}, color = {37, 99, 235}), Line(points = {{-100, -60}, {100, -60}}, color = {168, 123, 0}, thickness = 0.45), Polygon(points = {{-30, -40}, {30, -40}, {0, -60}, {-30, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Polygon(points = {{0, -35}, {-30, 0}, {-15, 40}, {0, 25}, {10, 70}, {30, 10}, {0, -35}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if burning then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{40, 40}, {68.2, 10}}, textString = DynamicSelect("", String(Q, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{71.8, 40}, {100, 10}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -74}, {150, -104}}, textString = "%name"), Text(extent = {{40, 5}, {100, -25}}, textString = DynamicSelect("", if ShowState then (if burning then "On" else "Off") else ""), textColor = {63, 63, 70})}));
      end Burner;
    end Combustion;

    package Separators "Separators"
      model Separator "Separator: its main stream between A and B (Kvs); out of C the part RateA (from A) or RateB (from B) of what enters, in %, at its temperature and composition; nothing into C"
        replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
        parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS of its main stream";
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b C(redeclare package Medium = Medium) "What it separates" annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
        Interfaces.RealInput RateA(unit = "%", start = 0) "Part separated of what enters at A, 0..100 %" annotation(Placement(transformation(origin = {-50, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.RealInput RateB(unit = "%", start = 0) "Part separated of what enters at B, 0..100 %" annotation(Placement(transformation(origin = {50, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow in at A";
        Real m_flow_C(unit = "kg/s") = -C.m_flow "Mass flow out of C";
        // (a medium's own composition where it has a fixed one, else the mass fractions it carries,
        // the last of them the rest where the medium leaves it out, none below 0, summing to 1, as
        // the source checks them)
        Real X_C[Medium.nX](each unit = "kg/kg") = if Medium.fixedX then Medium.reference_X else noEvent(if sum(x) > 1e-9 then x/sum(x) else Medium.reference_X) "Composition of what leaves at C: as it enters";
      protected
        Internal.KvResistance main(redeclare package Medium = Medium, Kv = Kvs);
        Modelica.Fluid.Sources.MassFlowSource_h out(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_h_in = true, use_X_in = true) "What leaves at C: as it enters";
        Modelica.Fluid.Sensors.MassFlowRate inA(redeclare package Medium = Medium);
        Modelica.Fluid.Sources.MassFlowSource_h taken(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_h_in = true) "Taken from the main stream";
        Medium.MassFraction xi[Medium.nXi] = noEvent(if inA.m_flow >= 0 then inStream(A.Xi_outflow) else inStream(B.Xi_outflow)) "Composition of what enters";
        Real x[Medium.nX] = cat(1, {max(0, xi[i]) for i in 1:Medium.nXi}, fill(max(0, 1 - sum(xi)), Medium.nX - Medium.nXi)) "All its mass fractions, none below 0";
      equation
        connect(A, inA.port_a);
        connect(inA.port_b, main.port_a);
        connect(main.port_b, B);
        connect(taken.ports[1], main.port_a);
        connect(out.ports[1], C);
        // (what C gets is taken out of the stream where it enters)
        out.m_flow_in = Fabelica.Internal.lim(RateA/100, 0, 1)*max(0, inA.m_flow) + Fabelica.Internal.lim(RateB/100, 0, 1)*max(0, -main.m_flow);
        taken.m_flow_in = -out.m_flow_in;
        out.h_in = noEvent(if inA.m_flow >= 0 then inStream(A.h_outflow) else inStream(B.h_outflow));
        taken.h_in = out.h_in;
        out.X_in = X_C;
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Line(points = {{0, -90}, {0, -80}}, color = {63, 63, 70}), Line(points = {{-50, 90}, {-50, 50}}, color = {37, 99, 235}), Line(points = {{50, 90}, {50, 50}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 50}, {80, -50}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{-40, 50}, {-10, -20}}, color = {63, 63, 70}), Line(points = {{40, 50}, {10, -20}}, color = {63, 63, 70}), Polygon(points = {{-20, -50}, {20, -50}, {0, -80}, {-20, -50}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{0, -80}, {0, -100}}, color = {63, 63, 70}), Text(extent = {{-80, -55}, {-51.8, -85}}, textString = DynamicSelect("", String(m_flow_C, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{-48.2, -55}, {-20, -85}}, textString = DynamicSelect("", "kg/s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 144}, {150, 114}}, textString = "%name")}));
      end Separator;

      model Column "Distillation column, shortcut: the feed F (LiquidMixture: A, B, C, D, I) split into distillate D and bottoms B, each component by its boiling point: A the light key (BoilingPointLight), B the heavy key (BoilingPointHeavy), C, D and I at theirs (BoilingPointsOther) between or beyond them; the keys' separation factor from the operating point (DesignDistillateFraction, DesignBottomsFraction) after Fenske, sharper with more reflux, each other component's the keys' to the power of where its boiling point lies; its boil-up from the reboiler's duty (steam HeatingIn to HeatingOut), condensed (cooling water CoolingIn to CoolingOut) into the reflux vessel as far as its condenser can: a component boiling below its cooling water + MinTemperatureDifference is not, nor what its area cannot take; that leaves at I and, where I takes nothing, stays in the reflux vessel; reflux by its pump (RefluxSpeed) and valve (RefluxPosition); temperatures from the composition and the boiling points"
        replaceable package Medium = Fabelica.Media.LiquidMixture constrainedby Modelica.Media.Interfaces.PartialMixtureMedium "Medium of the column: a mixture, A its light boiler (set by the net's NetMedium)";
        replaceable package Medium_CW = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Cooling water of its condenser (set by its net)";
        replaceable package Medium_ST = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Heating medium of its reboiler (set by its net; constant-property water by default: hot water up to 130 degC)";
        parameter Real Diameter(unit = "m") = 2 "Diameter of the column";
        parameter Integer Trays = 10 "Number of trays";
        parameter Integer FeedTray = 5 "Feed tray";
        parameter Real CondenserArea(unit = "m2") = 300 "Area of its condenser";
        parameter Real CondenserK(unit = "W/(m2.K)") = 1000 "Heat transfer coefficient of its condenser";
        parameter Real RefluxZeroFlowHead(unit = "bar") = 5 "Reflux pump: pressure rise at zero flow";
        parameter Real RefluxNominalPressure(unit = "bar") = 4 "Reflux pump: pressure rise at its nominal flow";
        parameter Real RefluxNominalMassflow(unit = "kg/s") = 5 "Reflux pump: nominal flow";
        parameter Real RefluxVesselDiameter(unit = "m") = 1 "Diameter of the reflux vessel";
        parameter Real RefluxVesselVolume(unit = "m3") = 1 "Volume of the reflux vessel";
        parameter Real DesignFeed(unit = "kg/s") = 6 "Feed at the operating point";
        parameter Real DesignFeedFraction(unit = "kg/kg") = 0.4 "Feed's light boiler at the operating point";
        parameter Real DesignDistillateFraction(unit = "kg/kg") = 0.9 "Distillate's light boiler at the operating point";
        parameter Real DesignBottomsFraction(unit = "kg/kg") = 0.1 "Bottoms' light boiler at the operating point";
        parameter Real DesignReflux(unit = "kg/s") = 4.5 "Reflux at the operating point";
        parameter Real DesignBoilup(unit = "kg/s") = 6.75 "Boil-up at the operating point";
        parameter Real DesignReboilerDuty(unit = "kW") = 14100 "Reboiler duty at the operating point";
        parameter Real ReboilerArea(unit = "m2") = 400 "Area of its reboiler";
        parameter Real ReboilerK(unit = "W/(m2.K)") = 1000 "Heat transfer coefficient of its reboiler";
        parameter Integer NumberOfMeasuringPoints = 1 "Number of measuring points at the column";
        parameter Integer MeasuringPointTrays[NumberOfMeasuringPoints] = fill(Trays, NumberOfMeasuringPoints) "Tray of each measuring point (1 the top)";
        parameter Real TrayLevel(unit = "mm") = 50 "Liquid level on a tray";
        parameter Real VaporizationHeatLight(unit = "kJ/kg") = 1100 "Heat of vaporization of the light boiler";
        parameter Real VaporizationHeatHeavy(unit = "kJ/kg") = 2200 "Heat of vaporization of the heavy boiler";
        parameter Real BoilingPointLight(unit = "degC") = 65 "Boiling point of the light boiler at the column's pressure";
        parameter Real BoilingPointHeavy(unit = "degC") = 100 "Boiling point of the heavy boiler at the column's pressure";
        parameter Real BoilingPointsOther[3](each unit = "degC") = {BoilingPointHeavy, BoilingPointHeavy, BoilingPointHeavy} "Boiling points of C, D and I at the column's pressure (by default the heavy boiler's: they go with it)";
        parameter Real VaporizationHeatsOther[3](each unit = "kJ/kg") = {VaporizationHeatHeavy, VaporizationHeatHeavy, VaporizationHeatHeavy} "Heats of vaporization of C, D and I";
        parameter Real MaxSplit = 0.9999 "Sharpest split of the keys: at most MaxSplit of the light key at the top with 1 - MaxSplit in the sump";
        parameter Real RefluxVesselLevelStart(unit = "%") = 50 "Initial level of the reflux vessel";
        parameter Real SumpLevelStart(unit = "%") = 50 "Initial level of the column's sump";
        parameter Real MinTemperatureDifference(unit = "K") = 5 "Smallest temperature difference in its condenser: a component boiling below the cooling water + MinTemperatureDifference is not condensed";
        parameter Real CoolingKvs(unit = "m3/h") = 100 "Flow coefficient of the condenser's cooling water";
        parameter Real RefluxKvs(unit = "m3/h") = 20 "Flow coefficient of the reflux valve";
        parameter Real HeatingKvs(unit = "m3/h") = 100 "Flow coefficient of the reboiler's heating side";
        parameter Real TopPressure(unit = "bar") = 1.0 "Pressure of the column";
        Modelica.Fluid.Interfaces.FluidPort_a F(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b D(redeclare package Medium = Medium) "Distillate" annotation(Placement(transformation(extent = {{90, 50}, {110, 70}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) "Bottoms" annotation(Placement(transformation(extent = {{90, -110}, {110, -90}})));
        Modelica.Fluid.Interfaces.FluidPort_b I(redeclare package Medium = Medium) "Not condensed at its top" annotation(Placement(transformation(extent = {{10, 110}, {30, 130}})));
        Modelica.Fluid.Interfaces.FluidPort_a CoolingIn(redeclare package Medium = Medium_CW) "Cooling water in" annotation(Placement(transformation(extent = {{50, 110}, {70, 130}})));
        Modelica.Fluid.Interfaces.FluidPort_b CoolingOut(redeclare package Medium = Medium_CW) "Cooling water out" annotation(Placement(transformation(extent = {{90, 110}, {110, 130}})));
        Modelica.Fluid.Interfaces.FluidPort_a HeatingIn(redeclare package Medium = Medium_ST) "Heating medium in" annotation(Placement(transformation(extent = {{-70, -130}, {-50, -110}})));
        Modelica.Fluid.Interfaces.FluidPort_b HeatingOut(redeclare package Medium = Medium_ST) "Heating medium out" annotation(Placement(transformation(extent = {{-30, -130}, {-10, -110}})));
        Interfaces.RealInput RefluxSpeed(unit = "%", start = 100) "Speed of the reflux pump 0..100 %" annotation(Placement(transformation(extent = {{-120, 70}, {-100, 90}})));
        Interfaces.RealInput RefluxPosition(unit = "%", start = 100) "Position of the reflux valve 0..100 %" annotation(Placement(transformation(extent = {{-120, 40}, {-100, 60}})));
        Interfaces.MeasureOut RefluxVessel "The reflux vessel's level, pressure, temperature" annotation(Placement(transformation(extent = {{90, 80}, {110, 100}})));
        Interfaces.MeasureOut RefluxFlow "The reflux's flow" annotation(Placement(transformation(extent = {{90, 20}, {110, 40}})));
        Interfaces.MeasureOut Bottom "The sump's level, pressure, temperature" annotation(Placement(transformation(extent = {{90, -80}, {110, -60}})));
        Interfaces.MeasureOut Measurement[NumberOfMeasuringPoints] "Pressure and temperature on its trays (MeasuringPointTrays)" annotation(Placement(transformation(extent = {{90, -50}, {110, 10}})));
        Real m_flow_F(unit = "kg/s") = F.m_flow "Feed";
        Real R(unit = "kg/s") = reflux.ports[1].m_flow "Reflux";
        Real V(unit = "kg/s") = DesignBoilup*Q_Reb/DesignReboilerDuty "Boil-up, from the reboiler's duty";
        Real Q_Reb(unit = "kW") = ReboilerK*ReboilerArea*max(0, Medium_ST.temperature(steam.medium.state) - 273.15 - sump.T)/1000 "Reboiler duty";
        Real T_CW(unit = "degC") = Medium_CW.temperature(cooling.medium.state) - 273.15 "Cooling water in its condenser";
        Real kappa[Medium.nX] "Each component: 1 condensable, 0 not (boiling below T_CW + MinTemperatureDifference), a ramp over MinTemperatureDifference";
        Real m_flow_condensable(unit = "kg/s") = V*sum(Y .* kappa) "What its condenser could condense";
        Real hV_cond(unit = "kJ/kg") = sum(Y .* kappa .* hV)/max(1e-9, sum(Y .* kappa)) "Heat of vaporization of that";
        Real Q_CondMax(unit = "kW") = CondenserK*CondenserArea*max(0, T_top - T_CW)/1000 "What its condenser's area takes";
        Real m_flow_condensed(unit = "kg/s") = min(m_flow_condensable, Q_CondMax/max(1e-9, hV_cond)) "Condensed into the reflux vessel";
        Real m_flow_gas(unit = "kg/s") = V - m_flow_condensed "Not condensed: out at I";
        Real m_flow_I(unit = "kg/s") = -I.m_flow "Out at I";
        Real Q_Cond(unit = "kW") = m_flow_condensed*hV_cond "Condenser duty";
        Boolean CondenserOverloaded = m_flow_condensed < m_flow_condensable - 1e-6 "More to condense than its area takes";
        Real Y[Medium.nX](each unit = "kg/kg") "Composition of the vapour at its top";
        Real X_L[Medium.nX](each unit = "kg/kg") "Composition of the liquid down to its sump";
        Real y(unit = "kg/kg") = Y[1] "Light boiler in the vapour at its top";
        Real x_L(unit = "kg/kg") = X_L[1] "Light boiler in the liquid down to its sump";
        Real T_top(unit = "degC") = sum(Y .* TS) "Temperature at its top";
        Real T_down(unit = "degC") = sum(X_L .* TS) "Temperature of the liquid down";
        Real xD(unit = "kg/kg") = refluxVessel.X[1] "Distillate's light boiler";
        Real xB(unit = "kg/kg") = sump.X[1] "Bottoms' light boiler";
        Real X_D[Medium.nX](each unit = "kg/kg") = refluxVessel.X "Distillate's composition";
        Real X_B[Medium.nX](each unit = "kg/kg") = sump.X "Bottoms' composition";
      protected
        parameter Real DesignSeparationFactor = DesignDistillateFraction/(1 - DesignDistillateFraction)*(1 - DesignBottomsFraction)/DesignBottomsFraction "Separation factor at the operating point";
        parameter Real RefluxVesselHeight = 4*RefluxVesselVolume/(Modelica.Constants.pi*RefluxVesselDiameter^2) "Height of the reflux vessel";
        // ponytail: LiquidMixture's five components (A, B, C, D, I) spelled out
        parameter Real TS[Medium.nX] = {BoilingPointLight, BoilingPointHeavy, BoilingPointsOther[1], BoilingPointsOther[2], BoilingPointsOther[3]} "Boiling points";
        parameter Real hV[Medium.nX] = {VaporizationHeatLight, VaporizationHeatHeavy, VaporizationHeatsOther[1], VaporizationHeatsOther[2], VaporizationHeatsOther[3]} "Heats of vaporization";
        parameter Real theta[Medium.nX] = (fill(BoilingPointHeavy, Medium.nX) - TS)/(BoilingPointHeavy - BoilingPointLight) "Where each boiling point lies: 1 the light key's, 0 the heavy key's";
        Real S = min((MaxSplit/(1 - MaxSplit))^2, DesignSeparationFactor^(0.3 + 0.7*min(1.5, max(0, R)/DesignReflux))) "The keys' separation factor now: sharper with more reflux";
        Real Sv[Medium.nX] = {S^theta[1], S^theta[2], S^theta[3], S^theta[4], S^theta[5]} "Each component's separation factor against the heavy key";
        Real L = max(1e-6, m_flow_F + max(0, R)) "Liquid down (constant molar overflow)";
        Real XF[Medium.nX] = noEvent(if F.m_flow > 0 then inStream(F.Xi_outflow) else {DesignFeedFraction, 1 - DesignFeedFraction, 0, 0, 0}) "Feed's composition";
        Real cIn[Medium.nX] = max(0, m_flow_F)*XF + max(0, R)*refluxVessel.X + V*sump.X "Each component into the column";
        Medium.MassFraction Xtop[Medium.nX] = (Y .* kappa + 1e-9*Y)/(sum(Y .* kappa) + 1e-9) "Condensate's composition";
        Medium.MassFraction Xgas[Medium.nX] = (V*Y - m_flow_condensed*Xtop + 1e-9*Y)/(m_flow_gas + 1e-9) "Composition of what is not condensed";
        Medium.MassFraction Xdown[Medium.nX] = X_L/max(1e-9, sum(X_L)) "Liquid down's composition";
        Modelica.Fluid.Sources.Boundary_pT feed(redeclare package Medium = Medium, p = TopPressure*1e5, T = 293.15, nPorts = 1) "The column takes the feed at its pressure";
        Modelica.Fluid.Sources.Boundary_pT reflux(redeclare package Medium = Medium, p = TopPressure*1e5, T = 293.15, nPorts = 1) "The column takes the reflux at its top";
        Vessels.StorageTank refluxVessel(redeclare package Medium = Medium, Volume = RefluxVesselVolume, ShellLength = RefluxVesselHeight, NumberOfPorts = 4, PortHeights = {0, 0, 0, 0}, AmbientPressure = TopPressure, LevelStart = RefluxVesselLevelStart, TemperatureStart = DesignDistillateFraction*BoilingPointLight + (1 - DesignDistillateFraction)*BoilingPointHeavy, XStart = {DesignDistillateFraction, 1 - DesignDistillateFraction, 0, 0, 0}, Q = 0) "Its reflux vessel";
        Vessels.StorageTank sump(redeclare package Medium = Medium, Volume = Modelica.Constants.pi/4*Diameter^2*2, ShellLength = 2, NumberOfPorts = 3, PortHeights = {0, 0, 0}, AmbientPressure = TopPressure, LevelStart = SumpLevelStart, TemperatureStart = DesignBottomsFraction*BoilingPointLight + (1 - DesignBottomsFraction)*BoilingPointHeavy, XStart = {DesignBottomsFraction, 1 - DesignBottomsFraction, 0, 0, 0}, Q = 0) "Its sump";
        Modelica.Fluid.Sources.MassFlowSource_T condensate(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_T_in = true, use_X_in = true) "Its condensed boil-up";
        Modelica.Fluid.Sources.MassFlowSource_T gas(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_T_in = true, use_X_in = true) "What is not condensed: out at I, else back into the reflux vessel";
        Internal.KvResistance toI(redeclare package Medium = Medium, Kv = 1000) "Its line to I (MSL's sources take one connection)";
        Internal.KvResistance back(redeclare package Medium = Medium, Kv = 1e-6 + 100*Modelica.Fluid.Utilities.regStep(back.dp, 1, 0, 100)) "A check valve: what I does not take into the reflux vessel";
        Modelica.Fluid.Sources.MassFlowSource_T down(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_T_in = true, use_X_in = true) "Its liquid down";
        Modelica.Fluid.Sources.MassFlowSource_T boilUp(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true) "What its reboiler evaporates";
        Internal.PumpCurve pump(redeclare package Medium = Medium, n = Fabelica.Internal.lim(RefluxSpeed/100, 0, 1), dp0 = RefluxZeroFlowHead*1e5, k = (RefluxZeroFlowHead - RefluxNominalPressure)*1e5/RefluxNominalMassflow^2, k0 = 1e12) "Its reflux pump";
        Internal.KvResistance valve(redeclare package Medium = Medium, Kv = max(1e-6, RefluxKvs*Fabelica.Internal.lim(RefluxPosition/100, 0, 1))) "Its reflux valve";
        Internal.KvResistance cwIn(redeclare package Medium = Medium_CW, Kv = CoolingKvs);
        Modelica.Fluid.Vessels.ClosedVolume cooling(redeclare package Medium = Medium_CW, V = 0.5, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial) "Its condenser's cooling side";
        Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow toCooling;
        Internal.KvResistance stIn(redeclare package Medium = Medium_ST, Kv = HeatingKvs);
        Modelica.Fluid.Vessels.ClosedVolume steam(redeclare package Medium = Medium_ST, V = 0.5, nPorts = 2, use_portsData = false, use_HeatTransfer = true, T_start = 373.15, p_start = 3e5, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial) "Its reboiler's heating side";
        Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow fromSteam;
      equation
        // (the column: each component in = in its vapour up + in its liquid down; its vapour as its liquid by its Sv, normalized)
        (Y, X_L) = Internal.columnSplit(cIn, Sv, V, L);
        connect(F, feed.ports[1]);
        connect(refluxVessel.N[1], D);
        connect(refluxVessel.N[2], pump.port_a);
        connect(pump.port_b, valve.port_a);
        connect(valve.port_b, reflux.ports[1]);
        connect(condensate.ports[1], refluxVessel.N[3]);
        condensate.m_flow_in = m_flow_condensed;
        condensate.T_in = T_top + 273.15;
        condensate.X_in = abs(Xtop)/sum(abs(Xtop));
        for i in 1:Medium.nX loop
          kappa[i] = min(1, max(0, (TS[i] - T_CW - MinTemperatureDifference)/max(1e-6, MinTemperatureDifference)));
        end for;
        gas.m_flow_in = m_flow_gas;
        gas.T_in = T_top + 273.15;
        gas.X_in = abs(Xgas)/sum(abs(Xgas));
        connect(gas.ports[1], toI.port_a);
        connect(toI.port_b, I);
        connect(toI.port_b, back.port_a);
        connect(back.port_b, refluxVessel.N[4]);
        connect(sump.N[1], B);
        connect(down.ports[1], sump.N[2]);
        down.m_flow_in = L;
        down.T_in = T_down + 273.15;
        down.X_in = abs(Xdown)/sum(abs(Xdown));
        connect(boilUp.ports[1], sump.N[3]);
        boilUp.m_flow_in = -V;
        connect(CoolingIn, cwIn.port_a);
        connect(cwIn.port_b, cooling.ports[1]);
        connect(cooling.ports[2], CoolingOut);
        toCooling.Q_flow = Q_Cond*1000;
        connect(toCooling.port, cooling.heatPort);
        connect(HeatingIn, stIn.port_a);
        connect(stIn.port_b, steam.ports[1]);
        connect(steam.ports[2], HeatingOut);
        fromSteam.Q_flow = -Q_Reb*1000;
        connect(fromSteam.port, steam.heatPort);
        connect(refluxVessel.M[1], RefluxVessel);
        connect(sump.M[1], Bottom);
        RefluxFlow.L = 0;
        RefluxFlow.p = TopPressure;
        RefluxFlow.T = refluxVessel.T;
        RefluxFlow.F = abs(R);
        RefluxFlow.D = Medium.density(Medium.setState_pTX(TopPressure*1e5, refluxVessel.T + 273.15, refluxVessel.X));
        RefluxFlow.H = 0;
        for i in 1:NumberOfMeasuringPoints loop
          Measurement[i].L = TrayLevel/1000;
          Measurement[i].p = TopPressure;
          Measurement[i].T = T_top + (T_down - T_top)*(MeasuringPointTrays[i] - 1)/max(1, Trays - 1);
          Measurement[i].F = 0;
          Measurement[i].D = Medium.density(Medium.setState_pTX(TopPressure*1e5, Measurement[i].T + 273.15, Xdown));
          Measurement[i].H = 0;
        end for;
        annotation(Icon(graphics = {Line(points = {{-90, 0}, {-40, 0}}, color = {63, 63, 70}), Line(points = {{90, 60}, {40, 60}}, color = {63, 63, 70}), Line(points = {{90, -100}, {40, -100}}, color = {63, 63, 70}), Line(points = {{20, 110}, {20, 100}}, color = {63, 63, 70}), Line(points = {{60, 110}, {60, 100}}, color = {63, 63, 70}), Line(points = {{90, 120}, {60, 120}}, color = {63, 63, 70}), Line(points = {{-60, -110}, {-60, -90}}, color = {63, 63, 70}), Line(points = {{-20, -110}, {-20, -100}}, color = {63, 63, 70}), Line(points = {{-100, 80}, {-40, 80}}, color = {37, 99, 235}), Line(points = {{-100, 50}, {-40, 50}}, color = {37, 99, 235}), Line(points = {{90, 90}, {40, 90}}, color = {37, 99, 235}), Line(points = {{90, 30}, {40, 30}}, color = {37, 99, 235}), Line(points = {{90, -70}, {40, -70}}, color = {37, 99, 235}), Line(points = {{90, -20}, {40, -20}}, color = {37, 99, 235}), Rectangle(extent = {{-40, 100}, {40, -100}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{40, 100}, {37, 105.7}, {28.3, 110.6}, {15.3, 113.9}, {0, 115}, {-15.3, 113.9}, {-28.3, 110.6}, {-37, 105.7}, {-40, 100}, {40, 100}}, color = {63, 63, 70}), Line(points = {{-40, 70}, {25, 70}}, color = {63, 63, 70}), Line(points = {{-25, 45}, {40, 45}}, color = {63, 63, 70}), Line(points = {{-40, 20}, {25, 20}}, color = {63, 63, 70}), Line(points = {{-25, -5}, {40, -5}}, color = {63, 63, 70}), Line(points = {{-40, -30}, {25, -30}}, color = {63, 63, 70}), Line(points = {{-25, -55}, {40, -55}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {-40, 0}}, color = {63, 63, 70}), Line(points = {{40, 60}, {100, 60}}, color = {63, 63, 70}), Line(points = {{40, -100}, {100, -100}}, color = {63, 63, 70}), Line(points = {{60, 120}, {60, 100}, {100, 100}, {100, 120}}, color = {63, 63, 70}), Line(points = {{0, 115}, {0, 120}, {10, 120}}, color = {63, 63, 70}), Line(points = {{-60, -120}, {-60, -90}, {-20, -90}, {-20, -120}}, color = {63, 63, 70}), Text(extent = {{-40, -60}, {40, -90}}, textString = DynamicSelect("", String(xD, format = ".2f")), textColor = {71, 92, 167}), Text(extent = {{-150, 164}, {150, 134}}, textString = "%name")}));
      end Column;
    end Separators;

    package Reactors "Reactors"
      type ReactionScheme = enumeration(AB_C "A + B > C", AB_2C "A + B > 2C", A2B_C "A + 2B > C", A2B_2C "A + 2B > 2C", AB_CD "A + B > C + D", AB_C2D "A + B > C + 2D", A2B_CD "A + 2B > C + D", A2B_C2D "A + 2B > C + 2D") "A reactor's reaction scheme";

      model StirredTankReactor "Stirred tank reactor: its liquid a mixture of A, B, C, D and I (Fabelica.Media.LiquidMixture), A and B reacting to C (and D) as Reaction says, of first order in each, at RateConstant*xA*xB*exp(-ActivationEnergy/(R*T)) times CatalystActivity, back at RateConstantBack; its reaction heat ReactionEnthalpy; closed over a gas cushion; ports N[i] at their heights, measuring points M[i], heat Q in kW"
        replaceable package Medium = Fabelica.Media.LiquidMixture constrainedby Modelica.Media.Interfaces.PartialMixtureMedium "Medium: a mixture of A, B, C, D, I (set by the net's NetMedium)";
        parameter Real Volume(unit = "m3") = 1.0 "Volume of the tank";
        parameter Real Height(unit = "m") = 1.0 "Height of the reactor";
        parameter Real RateConstant(unit = "kg/(m3.s)") = 30 "Reaction constant of the reaction";
        parameter Real RateConstantBack(unit = "kg/(m3.s)") = 0 "Reaction constant of the back reaction (0: none)";
        parameter ReactionScheme Reaction = ReactionScheme.AB_C "Reaction scheme";
        parameter Integer NumberOfPorts = 2 "Number of ports N";
        parameter Real PortHeights[NumberOfPorts](each unit = "m") = zeros(NumberOfPorts) "Height of each port over the bottom";
        parameter Integer NumberOfMeasuringPoints = 1 "Number of measuring points M";
        parameter Real MeasuringPointHeights[NumberOfMeasuringPoints](each unit = "m") = zeros(NumberOfMeasuringPoints) "Height of each measuring point over the bottom";
        parameter Real ActivationEnergy(unit = "kJ/kg") = 30.0 "Activation energy of the reaction";
        parameter Real ActivationEnergyBack(unit = "kJ/kg") = 30.0 "Activation energy of the back reaction";
        parameter Real ReactionEnthalpy(unit = "kJ/kg") = 0 "Reaction enthalpy per kg of A converted (negative: exothermic)";
        parameter Real TemperatureStart(unit = "degC") = 20.0 "Initial temperature";
        parameter Real PressureStart(unit = "bar") = 1.0 "Initial pressure of its gas cushion";
        parameter Real LevelStart(unit = "%") = 20.0 "Initial level";
        parameter Real xA_Start(unit = "kg/kg") = 0.0 "Initial mass fraction of A";
        parameter Real xB_Start(unit = "kg/kg") = 0.0 "Initial mass fraction of B";
        parameter Real xC_Start(unit = "kg/kg") = 0.0 "Initial mass fraction of C";
        parameter Real xD_Start(unit = "kg/kg") = 0.0 "Initial mass fraction of D";
        parameter Real xI_Start(unit = "kg/kg") = 1.0 "Initial mass fraction of I (inert)";
        parameter Real FreeboardPercent(unit = "%") = 5.0 "Part of the volume it does not fill";
        parameter Real HeelPercent(unit = "%") = 0.5 "Part of the volume that stays when it runs empty";
        Modelica.Fluid.Interfaces.FluidPort_b N[NumberOfPorts](redeclare each package Medium = Medium) "Ports, at their heights" annotation(Placement(transformation(extent = {{-100, -90}, {-80, 90}})), __fabelica(along = "PortHeights/Height"));
        Interfaces.MeasureOut M[NumberOfMeasuringPoints] "Measuring points, at their heights" annotation(Placement(transformation(extent = {{80, -90}, {100, 90}})), __fabelica(along = "MeasuringPointHeights/Height"));
        Interfaces.RealInput Q(unit = "kW", start = 0) "Heat flow into the liquid in kW" annotation(Placement(transformation(origin = {0, -110}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealInput CatalystActivity(unit = "%", start = 100) "Activity of the catalyst 0..100 %" annotation(Placement(transformation(origin = {-50, 110}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Real level(unit = "m") = tank.level "Level";
        Real T(unit = "degC") = tank.T "Temperature";
        Real p_gas(unit = "bar") = tank.p_gas "Pressure of its gas cushion";
        Real xA(unit = "kg/kg") = tank.X[1] "Mass fraction of A";
        Real xB(unit = "kg/kg") = tank.X[2] "Mass fraction of B";
        Real xC(unit = "kg/kg") = tank.X[3] "Mass fraction of C";
        Real xD(unit = "kg/kg") = tank.X[4] "Mass fraction of D";
        Real xI(unit = "kg/kg") = tank.X[5] "Mass fraction of I";
        Real r(unit = "kg/(m3.s)") = RateConstant*xA*xB*exp(-ActivationEnergy/(R*max(T, 0.1)))*Fabelica.Internal.lim(CatalystActivity/100, 0, 1) - RateConstantBack*xC*(if d > 0 then xD else 1)*exp(-ActivationEnergyBack/(R*max(T, 0.1)))*Fabelica.Internal.lim(CatalystActivity/100, 0, 1) "Reaction rate: A converted per volume (the temperature in degC)";
        Real Q_reaction(unit = "kW") = -ReactionEnthalpy*r*tank.V_liquid "Heat of its reaction";
      protected
        constant Real R = 8.314 "Gas constant of the rate";
        parameter Real a = if Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_C or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_2C or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_CD or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_C2D then 2 else 1 "B per A";
        parameter Real c = if Reaction == Fabelica.Process.Reactors.ReactionScheme.AB_2C or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_2C then 2 else 1 "C per A";
        parameter Real d = if Reaction == Fabelica.Process.Reactors.ReactionScheme.AB_CD or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_CD then 1 elseif Reaction == Fabelica.Process.Reactors.ReactionScheme.AB_C2D or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_C2D then 2 else 0 "D per A";
        // (reactants of one molar mass, products of another: per kg of A, a kg of B; (1 + a)/(c + d) kg per mol share of C and D)
        Vessels.StorageTank tank(redeclare package Medium = Medium, Volume = Volume, ShellLength = Height, Closed = true, PressureStart = PressureStart, NumberOfPorts = NumberOfPorts, PortHeights = PortHeights, NumberOfMeasuringPoints = NumberOfMeasuringPoints, MeasuringPointHeights = MeasuringPointHeights, LevelStart = LevelStart, TemperatureStart = TemperatureStart, XStart = {xA_Start, xB_Start, xC_Start, xD_Start, xI_Start}, FreeboardPercent = FreeboardPercent, HeelPercent = HeelPercent,
          mXi_source = {-1, -a, c*(1 + a)/(c + d), d*(1 + a)/(c + d), 0}*r*tank.V_liquid, Q_inner = Q_reaction) "Its vessel";
      equation
        for i in 1:NumberOfPorts loop
          connect(N[i], tank.N[i]);
        end for;
        for i in 1:NumberOfMeasuringPoints loop
          connect(tank.M[i], M[i]);
        end for;
        connect(Q, tank.Q);
        annotation(Icon(graphics = {Line(points = {{0, -100}, {0, -80}}, color = {37, 99, 235}), Line(points = {{-50, 100}, {-50, 89.1}}, color = {37, 99, 235}), Rectangle(extent = DynamicSelect({{-80, -80}, {80, -40}}, {{-80, -80}, {80, -80 + 150*min(1, max(0, level/Height))}}), lineColor = {147, 194, 228}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid), Line(points = {{-80, 70}, {-80, -80}, {80, -80}, {80, 70}}, color = {63, 63, 70}, thickness = 0.3), Line(points = {{80, 70}, {73.9, 79.6}, {56.6, 87.7}, {30.6, 93.1}, {0, 95}, {-30.6, 93.1}, {-56.6, 87.7}, {-73.9, 79.6}, {-80, 70}, {80, 70}}, color = {63, 63, 70}, thickness = 0.3), Line(points = {{0, 95}, {0, -50}}, color = {63, 63, 70}), Polygon(points = {{-45, -42}, {-3, -42}, {-3, -58}, {-45, -50}, {-45, -42}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{45, -42}, {3, -42}, {3, -58}, {45, -50}, {45, -42}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-78, 40}, {-43.6, 14}}, textString = DynamicSelect("", String(T, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{-40.4, 40}, {-6, 14}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 154}, {150, 124}}, textString = "%name")}));
      end StirredTankReactor;
    end Reactors;

    package Refrigeration "Refrigeration and heat pump cycles: evaporator, compressor, condenser (their refrigerant Fabelica.Media.R134a or R410A, as the NetMedium sets it; the expansion valve a Valves.ControlValve)"
      model Evaporator "Evaporator of a refrigeration cycle: the refrigerant from P1 (below) to P2 (above) boils and is superheated by the service side (water, brine) from S1 to S2, in counterflow; each side in Nodes cells, the heat flow of a pair its heat transfer coefficient (K boiling, KSinglePhase superheated) times Area/Nodes times their temperature difference; the refrigerant at one pressure (no pressure drop), its mass and energy balanced in each cell; Q the heat it takes up"
        replaceable package Medium_1 = Fabelica.Media.R134a constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Refrigerant (set by its net)";
        replaceable package Medium_2 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the service side: water, brine (set by its net)";
        parameter Integer Nodes = 20 "Cells of each side";
        parameter Real Area(unit = "m2") = 1 "Exchange area";
        parameter Real K(unit = "W/(m2.K)") = 720 "Heat transfer coefficient where the refrigerant boils or condenses";
        parameter Real KSinglePhase(unit = "W/(m2.K)") = 215 "Heat transfer coefficient where it is vapour or liquid";
        parameter Real VolumeP(unit = "l") = 2 "Volume of the refrigerant side";
        parameter Real VolumeS(unit = "l") = 5 "Volume of the service side";
        parameter Real ServiceKvs(unit = "m3/h") = 10 "Flow coefficient of the service side";
        parameter Real PressureStart(unit = "bar") = 2.9 "Initial pressure of the refrigerant";
        parameter Real EnthalpyStart(unit = "kJ/kg") = 330 "Initial specific enthalpy of the refrigerant, all cells: with the pressure, its charge";
        parameter Real TemperatureStart(unit = "degC") = 12 "Initial temperature of the service side";
        Modelica.Fluid.Interfaces.FluidPort_a P1(redeclare package Medium = Medium_1) "Refrigerant in" annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
        Modelica.Fluid.Interfaces.FluidPort_b P2(redeclare package Medium = Medium_1) "Refrigerant out" annotation(Placement(transformation(extent = {{-10, 90}, {10, 110}})));
        Modelica.Fluid.Interfaces.FluidPort_a S1(redeclare package Medium = Medium_2) "Service side in" annotation(Placement(transformation(extent = {{-70, 40}, {-50, 60}})));
        Modelica.Fluid.Interfaces.FluidPort_b S2(redeclare package Medium = Medium_2) "Service side out" annotation(Placement(transformation(extent = {{-70, -60}, {-50, -40}})));
        Interfaces.RealOutput Q(unit = "kW") "Heat flow taken up in kW" annotation(Placement(transformation(extent = {{50, -10}, {70, 10}})));
        Real p(unit = "bar") = pr/1e5 "Pressure of the refrigerant";
        Real TSat(unit = "degC") = Medium_1.saturationTemperature(pr) - 273.15 "Its saturation temperature";
        Real T[Nodes](each unit = "degC") "Temperature of the refrigerant, each cell from P1";
        Real x[Nodes] "Its vapour quality, each cell: below 0 liquid, above 1 vapour";
        Real TS[Nodes](each unit = "degC") "Temperature of the service side, each cell from S1";
        Real Superheat(unit = "K") = T[Nodes] - TSat "Superheat at its outlet";
        Real M(unit = "kg") = VolumeP/1000/Nodes*sum(d) "Refrigerant in it";
        Real m_flow(unit = "kg/s") = P1.m_flow "Refrigerant flow in at P1";
        Real m_flowS(unit = "kg/s") = mS "Flow of the service side, S1 to S2";
      protected
        parameter Real Vc = VolumeP/1000/Nodes "Volume of a refrigerant cell";
        parameter Real Vs = VolumeS/1000/Nodes "Volume of a service cell";
        parameter Real hS0 = Medium_2.specificEnthalpy_pTX(1e5, TemperatureStart + 273.15, Medium_2.reference_X);
        Real pr(start = PressureStart*1e5, stateSelect = StateSelect.prefer) "Pressure of the refrigerant in Pa (one for all cells: no pressure drop)";
        Real h[Nodes](each start = EnthalpyStart*1e3, each stateSelect = StateSelect.prefer) "Specific enthalpy of the refrigerant, each cell";
        Medium_1.ThermodynamicState state[Nodes];
        Medium_1.SaturationProperties sat;
        Real hl = Medium_1.bubbleEnthalpy(sat) "Specific enthalpy of the saturated liquid";
        Real hv = Medium_1.dewEnthalpy(sat) "Of the saturated vapour";
        Real d[Nodes] "Density of each cell";
        Real ddp[Nodes] "Its derivative by the pressure";
        Real ddh[Nodes] "Its derivative by the enthalpy";
        Real m[Nodes + 1] "Mass flow through each face, from P1";
        Real H[Nodes + 1] "Enthalpy flow through each face";
        Real Qc[Nodes] "Heat flow into each refrigerant cell";
        Real hS[Nodes](each start = hS0, each stateSelect = StateSelect.prefer) "Specific enthalpy of the service side, each cell";
        Medium_2.ThermodynamicState stateS[Nodes];
        Real dS = Medium_2.density(stateS[1]) "(ponytail: the service side incompressible, its density that of its first cell)";
        Real mS;
        Real HS[Nodes + 1];
      equation
        sat = Medium_1.setSat_p(pr);
        P1.p = pr;
        P2.p = pr;
        P1.m_flow = m[1];
        P2.m_flow = -m[Nodes + 1];
        P1.h_outflow = h[1];
        P2.h_outflow = h[Nodes];
        P1.Xi_outflow = inStream(P2.Xi_outflow);
        P1.C_outflow = inStream(P2.C_outflow);
        P2.Xi_outflow = inStream(P1.Xi_outflow);
        P2.C_outflow = inStream(P1.C_outflow);
        S1.Xi_outflow = inStream(S2.Xi_outflow);
        S1.C_outflow = inStream(S2.C_outflow);
        S2.Xi_outflow = inStream(S1.Xi_outflow);
        S2.C_outflow = inStream(S1.C_outflow);
        H[1] = Internal.upwind(m[1], inStream(P1.h_outflow), h[1]);
        H[Nodes + 1] = Internal.upwind(m[Nodes + 1], h[Nodes], inStream(P2.h_outflow));
        HS[1] = Internal.upwind(mS, inStream(S1.h_outflow), hS[1]);
        HS[Nodes + 1] = Internal.upwind(mS, hS[Nodes], inStream(S2.h_outflow));
        for i in 1:Nodes - 1 loop
          H[i + 1] = Internal.upwind(m[i + 1], h[i], h[i + 1]);
          HS[i + 1] = Internal.upwind(mS, hS[i], hS[i + 1]);
        end for;
        for i in 1:Nodes loop
          state[i] = Medium_1.setState_phX(pr, h[i]);
          d[i] = Medium_1.density(state[i]);
          ddp[i] = Medium_1.density_derp_h(state[i]);
          ddh[i] = Medium_1.density_derh_p(state[i]);
          T[i] = Medium_1.temperature(state[i]) - 273.15;
          stateS[i] = Medium_2.setState_phX(S1.p, hS[i], Medium_2.reference_X);
          TS[i] = Medium_2.temperature(stateS[i]) - 273.15;
          x[i] = (h[i] - hl)/(hv - hl);
          Qc[i] = Area/Nodes*Modelica.Fluid.Utilities.regStep(x[i] - 1, KSinglePhase, Modelica.Fluid.Utilities.regStep(x[i], K, KSinglePhase, 0.1), 0.1)*(TS[Nodes + 1 - i] - T[i]);
          // mass and energy of a refrigerant cell (U = M*h - V*p), of a service cell
          Vc*(ddp[i]*der(pr) + ddh[i]*der(h[i])) = m[i] - m[i + 1];
          Vc*(d[i]*der(h[i]) - der(pr)) = H[i] - H[i + 1] - h[i]*(m[i] - m[i + 1]) + Qc[i];
          Vs*dS*der(hS[i]) = HS[i] - HS[i + 1] - Qc[Nodes + 1 - i];
        end for;
        mS = ServiceKvs/3600*sqrt(dS/100)*Modelica.Fluid.Utilities.regRoot(S1.p - S2.p, 100);
        S1.m_flow = mS;
        S2.m_flow = -mS;
        S1.h_outflow = hS[1];
        S2.h_outflow = hS[Nodes];
        Q = sum(Qc)/1000;
        annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -80}}, color = {63, 63, 70}), Line(points = {{0, 90}, {0, 80}}, color = {63, 63, 70}), Rectangle(extent = {{-50, 80}, {50, -80}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-50, 60}, {50, 60}}, color = {63, 63, 70}), Line(points = {{-50, -60}, {50, -60}}, color = {63, 63, 70}), Line(points = {{0, -60}, {0, 60}}, color = {63, 63, 70}), Line(points = {{-15, -40}, {15, -40}}, color = {63, 63, 70}), Line(points = {{-15, -20}, {15, -20}}, color = {63, 63, 70}), Line(points = {{-15, 0}, {15, 0}}, color = {63, 63, 70}), Line(points = {{-15, 20}, {15, 20}}, color = {63, 63, 70}), Line(points = {{-15, 40}, {15, 40}}, color = {63, 63, 70}), Text(extent = {{10, 125}, {78.2, 95}}, textString = DynamicSelect("", String(Q, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{81.8, 125}, {150, 95}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 159}, {150, 129}}, textString = "%name")}));
      end Evaporator;

      model Condenser "Condenser of a refrigeration cycle: the refrigerant from P1 (above) to P2 (below) is cooled, condensed and subcooled by the service side (heating water) from S1 to S2, in counterflow; each side in Nodes cells, the heat flow of a pair its heat transfer coefficient (K condensing, KSinglePhase superheated or subcooled) times Area/Nodes times their temperature difference; the refrigerant at one pressure (no pressure drop), its mass and energy balanced in each cell; Q the heat it gives off"
        replaceable package Medium_1 = Fabelica.Media.R134a constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Refrigerant (set by its net)";
        replaceable package Medium_2 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the service side: water, brine (set by its net)";
        parameter Integer Nodes = 20 "Cells of each side";
        parameter Real Area(unit = "m2") = 1 "Exchange area";
        parameter Real K(unit = "W/(m2.K)") = 740 "Heat transfer coefficient where the refrigerant boils or condenses";
        parameter Real KSinglePhase(unit = "W/(m2.K)") = 220 "Heat transfer coefficient where it is vapour or liquid";
        parameter Real VolumeP(unit = "l") = 2 "Volume of the refrigerant side";
        parameter Real VolumeS(unit = "l") = 5 "Volume of the service side";
        parameter Real ServiceKvs(unit = "m3/h") = 10 "Flow coefficient of the service side";
        parameter Real PressureStart(unit = "bar") = 11.6 "Initial pressure of the refrigerant";
        parameter Real EnthalpyStart(unit = "kJ/kg") = 273.6 "Initial specific enthalpy of the refrigerant, all cells: with the pressure, its charge";
        parameter Real TemperatureStart(unit = "degC") = 30 "Initial temperature of the service side";
        Modelica.Fluid.Interfaces.FluidPort_a P1(redeclare package Medium = Medium_1) "Refrigerant in" annotation(Placement(transformation(extent = {{-10, 90}, {10, 110}})));
        Modelica.Fluid.Interfaces.FluidPort_b P2(redeclare package Medium = Medium_1) "Refrigerant out" annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
        Modelica.Fluid.Interfaces.FluidPort_a S1(redeclare package Medium = Medium_2) "Service side in" annotation(Placement(transformation(extent = {{50, -60}, {70, -40}})));
        Modelica.Fluid.Interfaces.FluidPort_b S2(redeclare package Medium = Medium_2) "Service side out" annotation(Placement(transformation(extent = {{50, 40}, {70, 60}})));
        Interfaces.RealOutput Q(unit = "kW") "Heat flow given off in kW" annotation(Placement(transformation(origin = {-60, 0}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
        Real p(unit = "bar") = pr/1e5 "Pressure of the refrigerant";
        Real TSat(unit = "degC") = Medium_1.saturationTemperature(pr) - 273.15 "Its saturation temperature";
        Real T[Nodes](each unit = "degC") "Temperature of the refrigerant, each cell from P1";
        Real x[Nodes] "Its vapour quality, each cell: below 0 liquid, above 1 vapour";
        Real TS[Nodes](each unit = "degC") "Temperature of the service side, each cell from S1";
        Real Subcooling(unit = "K") = TSat - T[Nodes] "Subcooling at its outlet";
        Real M(unit = "kg") = VolumeP/1000/Nodes*sum(d) "Refrigerant in it";
        Real m_flow(unit = "kg/s") = P1.m_flow "Refrigerant flow in at P1";
        Real m_flowS(unit = "kg/s") = mS "Flow of the service side, S1 to S2";
      protected
        parameter Real Vc = VolumeP/1000/Nodes "Volume of a refrigerant cell";
        parameter Real Vs = VolumeS/1000/Nodes "Volume of a service cell";
        parameter Real hS0 = Medium_2.specificEnthalpy_pTX(1e5, TemperatureStart + 273.15, Medium_2.reference_X);
        Real pr(start = PressureStart*1e5, stateSelect = StateSelect.prefer) "Pressure of the refrigerant in Pa (one for all cells: no pressure drop)";
        Real h[Nodes](each start = EnthalpyStart*1e3, each stateSelect = StateSelect.prefer) "Specific enthalpy of the refrigerant, each cell";
        Medium_1.ThermodynamicState state[Nodes];
        Medium_1.SaturationProperties sat;
        Real hl = Medium_1.bubbleEnthalpy(sat) "Specific enthalpy of the saturated liquid";
        Real hv = Medium_1.dewEnthalpy(sat) "Of the saturated vapour";
        Real d[Nodes] "Density of each cell";
        Real ddp[Nodes] "Its derivative by the pressure";
        Real ddh[Nodes] "Its derivative by the enthalpy";
        Real m[Nodes + 1] "Mass flow through each face, from P1";
        Real H[Nodes + 1] "Enthalpy flow through each face";
        Real Qc[Nodes] "Heat flow into each refrigerant cell";
        Real hS[Nodes](each start = hS0, each stateSelect = StateSelect.prefer) "Specific enthalpy of the service side, each cell";
        Medium_2.ThermodynamicState stateS[Nodes];
        Real dS = Medium_2.density(stateS[1]) "(ponytail: the service side incompressible, its density that of its first cell)";
        Real mS;
        Real HS[Nodes + 1];
      equation
        sat = Medium_1.setSat_p(pr);
        P1.p = pr;
        P2.p = pr;
        P1.m_flow = m[1];
        P2.m_flow = -m[Nodes + 1];
        P1.h_outflow = h[1];
        P2.h_outflow = h[Nodes];
        P1.Xi_outflow = inStream(P2.Xi_outflow);
        P1.C_outflow = inStream(P2.C_outflow);
        P2.Xi_outflow = inStream(P1.Xi_outflow);
        P2.C_outflow = inStream(P1.C_outflow);
        S1.Xi_outflow = inStream(S2.Xi_outflow);
        S1.C_outflow = inStream(S2.C_outflow);
        S2.Xi_outflow = inStream(S1.Xi_outflow);
        S2.C_outflow = inStream(S1.C_outflow);
        H[1] = Internal.upwind(m[1], inStream(P1.h_outflow), h[1]);
        H[Nodes + 1] = Internal.upwind(m[Nodes + 1], h[Nodes], inStream(P2.h_outflow));
        HS[1] = Internal.upwind(mS, inStream(S1.h_outflow), hS[1]);
        HS[Nodes + 1] = Internal.upwind(mS, hS[Nodes], inStream(S2.h_outflow));
        for i in 1:Nodes - 1 loop
          H[i + 1] = Internal.upwind(m[i + 1], h[i], h[i + 1]);
          HS[i + 1] = Internal.upwind(mS, hS[i], hS[i + 1]);
        end for;
        for i in 1:Nodes loop
          state[i] = Medium_1.setState_phX(pr, h[i]);
          d[i] = Medium_1.density(state[i]);
          ddp[i] = Medium_1.density_derp_h(state[i]);
          ddh[i] = Medium_1.density_derh_p(state[i]);
          T[i] = Medium_1.temperature(state[i]) - 273.15;
          stateS[i] = Medium_2.setState_phX(S1.p, hS[i], Medium_2.reference_X);
          TS[i] = Medium_2.temperature(stateS[i]) - 273.15;
          x[i] = (h[i] - hl)/(hv - hl);
          Qc[i] = Area/Nodes*Modelica.Fluid.Utilities.regStep(x[i] - 1, KSinglePhase, Modelica.Fluid.Utilities.regStep(x[i], K, KSinglePhase, 0.1), 0.1)*(TS[Nodes + 1 - i] - T[i]);
          // mass and energy of a refrigerant cell (U = M*h - V*p), of a service cell
          Vc*(ddp[i]*der(pr) + ddh[i]*der(h[i])) = m[i] - m[i + 1];
          Vc*(d[i]*der(h[i]) - der(pr)) = H[i] - H[i + 1] - h[i]*(m[i] - m[i + 1]) + Qc[i];
          Vs*dS*der(hS[i]) = HS[i] - HS[i + 1] - Qc[Nodes + 1 - i];
        end for;
        mS = ServiceKvs/3600*sqrt(dS/100)*Modelica.Fluid.Utilities.regRoot(S1.p - S2.p, 100);
        S1.m_flow = mS;
        S2.m_flow = -mS;
        S1.h_outflow = hS[1];
        S2.h_outflow = hS[Nodes];
        Q = -sum(Qc)/1000;
        annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 80}}, color = {63, 63, 70}), Line(points = {{0, -90}, {0, -80}}, color = {63, 63, 70}), Rectangle(extent = {{-50, 80}, {50, -80}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-50, 80}, {50, -80}}, color = {63, 63, 70}), Line(points = {{-50, -80}, {50, 80}}, color = {63, 63, 70}), Line(points = {{-30, 80}, {-30, -80}}, color = {63, 63, 70}), Line(points = {{-10, 80}, {-10, -80}}, color = {63, 63, 70}), Line(points = {{10, 80}, {10, -80}}, color = {63, 63, 70}), Line(points = {{30, 80}, {30, -80}}, color = {63, 63, 70}), Text(extent = {{10, 125}, {78.2, 95}}, textString = DynamicSelect("", String(Q, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{81.8, 125}, {150, 95}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 159}, {150, 129}}, textString = "%name")}));
      end Condenser;

      model Compressor "Refrigerant compressor, of displacement type (reciprocating, scroll): it takes in at A its swept volume flow (NominalVolumeFlow at Speed 100 %) times its volumetric efficiency (from its clearance volume and the pressure ratio) at the density at A, and compresses it to the pressure at B with its isentropic efficiency (Efficiency); P its shaft power"
        replaceable package Medium = Fabelica.Media.R134a constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Refrigerant (set by the net's NetMedium)";
        parameter Real NominalVolumeFlow(unit = "m3/h") = 10 "Swept volume flow at 100 % speed";
        parameter Real Efficiency(unit = "%") = 80 "Isentropic efficiency";
        parameter Real Clearance(unit = "%") = 4 "Clearance volume, in % of the swept volume (re-expanding polytropic, n = 1.1)";
        Interfaces.RealInput Speed(unit = "%", start = 100) "Speed 0..100 %" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) "Suction" annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
        Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) "Discharge" annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
        Interfaces.RealOutput P(unit = "kW") "Shaft power in kW" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
        Real h_in(unit = "kJ/kg") = inStream(A.h_outflow)/1000 "Specific enthalpy taken in";
        Real h_is(unit = "kJ/kg") "Specific enthalpy at the pressure at B, isentropic";
        Real h_out(unit = "kJ/kg") = B.h_outflow/1000 "Specific enthalpy at its outlet";
        Real T_in(unit = "degC") = Medium.temperature(inlet) - 273.15 "Temperature taken in";
        Real T_out(unit = "degC") = Medium.temperature(outlet) - 273.15 "Temperature at its outlet";
        Real VolumetricEfficiency(unit = "1") = max(0, 1 - Clearance/100*((max(B.p, A.p)/max(A.p, 1e3))^(1/1.1) - 1)) "Of its swept volume, what it takes in";
        parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
      protected
        Medium.ThermodynamicState inlet;
        Medium.ThermodynamicState outlet;
      equation
        inlet = Medium.setState_phX(A.p, inStream(A.h_outflow));
        outlet = Medium.setState_phX(B.p, B.h_outflow);
        A.m_flow + B.m_flow = 0;
        A.m_flow = Fabelica.Internal.lim(Speed/100, 0, 1)*NominalVolumeFlow/3600*VolumetricEfficiency*Medium.density(inlet);
        h_is*1000 = Medium.isentropicEnthalpy(B.p, inlet);
        B.h_outflow = inStream(A.h_outflow) + noEvent(max(h_is*1000 - inStream(A.h_outflow), 0))/max(Efficiency/100, 0.01); // (no work back from a lower pressure at B: it is no turbine)
        A.h_outflow = inStream(B.h_outflow);
        A.Xi_outflow = inStream(B.Xi_outflow);
        A.C_outflow = inStream(B.C_outflow);
        B.Xi_outflow = inStream(A.Xi_outflow);
        B.C_outflow = inStream(A.C_outflow);
        P = m_flow*(h_out - h_in);
        annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 80}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Line(points = {{0, -90}, {0, -80}}, color = {37, 99, 235}), Ellipse(extent = {{-80, 80}, {80, -80}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if abs(Speed) > 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-43.8, 67.9}, {68.9, 39.4}}, color = {63, 63, 70}), Line(points = {{-43.8, -67.9}, {68.9, -39.4}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Text(extent = {{15, -82}, {80.7, -112}}, textString = DynamicSelect("", String(P, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{84.3, -82}, {150, -112}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 144}, {150, 114}}, textString = "%name"), Text(extent = {{-150, -82}, {-15, -112}}, textString = DynamicSelect("", if ShowState then (if abs(Speed) > 1 then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
      end Compressor;

      model SuperheatIndicator "Superheat indicator of a refrigerant (TDI): its temperature above the saturation temperature at its pressure (negative: subcooled), from its measuring point's (Measure) temperature and pressure; PV in K"
        replaceable package Medium = Fabelica.Media.R134a constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Refrigerant: R134a unless set here (its measuring point's net does not set it: an indicator has no fluid port)";
        parameter String FunctionCode = "TDI" "Its PCE task (DIN EN 62424)";
        Interfaces.MeasureIn Measure "Its measuring point" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput PV(unit = "K") "Superheat in K" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Real TSat(unit = "degC") = Medium.saturationTemperature(Measure.p*1e5) - 273.15 "Saturation temperature at its pressure";
      equation
        PV = Measure.T - TSat;
        annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -55}}, color = {37, 99, 235}), Line(points = {{100, 40}, {37.6, 40}}, color = {37, 99, 235}), Ellipse(extent = {{-55, 55}, {55, -55}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-55, 0}, {55, 0}}, color = {63, 63, 70}), Text(extent = {{-45, 42}, {45, 10}}, textString = "TDI"), Text(extent = {{-50, -8}, {-1.3, -30}}, textString = DynamicSelect("", String(PV, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, -8}, {50, -30}}, textString = DynamicSelect("", "K"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 89}, {150, 59}}, textString = "%name")}));
      end SuperheatIndicator;

      model SubcoolingIndicator "Subcooling indicator of a refrigerant (TDI): its temperature below the saturation temperature at its pressure (negative: superheated), from its measuring point's (Measure) temperature and pressure; PV in K"
        replaceable package Medium = Fabelica.Media.R134a constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Refrigerant: R134a unless set here (its measuring point's net does not set it: an indicator has no fluid port)";
        parameter String FunctionCode = "TDI" "Its PCE task (DIN EN 62424)";
        Interfaces.MeasureIn Measure "Its measuring point" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput PV(unit = "K") "Subcooling in K" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Real TSat(unit = "degC") = Medium.saturationTemperature(Measure.p*1e5) - 273.15 "Saturation temperature at its pressure";
      equation
        PV = TSat - Measure.T;
        annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -55}}, color = {37, 99, 235}), Line(points = {{100, 40}, {37.6, 40}}, color = {37, 99, 235}), Ellipse(extent = {{-55, 55}, {55, -55}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-55, 0}, {55, 0}}, color = {63, 63, 70}), Text(extent = {{-45, 42}, {45, 10}}, textString = "TDI"), Text(extent = {{-50, -8}, {-1.3, -30}}, textString = DynamicSelect("", String(PV, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, -8}, {50, -30}}, textString = DynamicSelect("", "K"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 89}, {150, 59}}, textString = "%name")}));
      end SubcoolingIndicator;
    end Refrigeration;
  end Process;

  package Thermal "Heat losses, a vessel's wall, radiators, rooms, buffer tanks, a heat pump, a combined heat and power unit, a water-heated stove and a combustion chamber: heat flows in kW as signals, to a part's Q; temperatures from a measuring point or an input"
    model HeatLoss "Heat loss to the surroundings of a vessel, its wall or a line: Q = Q_In - UA*(T - TAmbient) in kW, T from its measuring point M; the loss takes Q below Q_In while T is above TAmbient. Q to a tank's Q, a WallCapacity's Q_In or an ElectricHeater's Power (a line's: a LongPipe loses its own); Q_In passes a jacket's or a heater's heat on, so that both reach one Q. TAmbient from a signal, or, open, its value in the properties"
      parameter Real UA(unit = "W/K") = 5.0 "Heat transfer coefficient times area to the surroundings, in W/K: an insulation's conductivity times its area over its thickness (50 mm of mineral wool, 0.04 W/(m.K), on 4 m2: 3.2 W/K)";
      Interfaces.MeasureIn M "Measuring point of what loses the heat: a tank's, a wall's (MW), a line's" annotation(Placement(transformation(origin = {-40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput Q(unit = "kW") "Heat flow in kW, Q_In less the loss (to a tank's Q, a wall's Q_In)" annotation(Placement(transformation(origin = {40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
      Interfaces.RealInput Q_In(unit = "kW", start = 0) "Heat passed on to Q in kW: a jacket's, a heater's" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealInput TAmbient(unit = "degC", start = 20) "Temperature of the surroundings in degC: a signal, or, open, its value in the properties" annotation(Placement(transformation(origin = {110, 0}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
      Real Loss(unit = "kW") = UA/1000*(M.T - TAmbient) "The loss in kW, positive while warmer than the surroundings";
    equation
      Q = Q_In - Loss;
      annotation(Icon(graphics = {Line(points = {{-40, 90}, {-40, 48}}, color = {37, 99, 235}), Line(points = {{40, 90}, {40, 48}}, color = {37, 99, 235}), Line(points = {{-100, 0}, {-50, 0}}, color = {37, 99, 235}), Line(points = {{100, 0}, {50, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 48}, {80, 40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-80, 40}, {80, 12}}, lineColor = {63, 63, 70}, fillColor = {232, 232, 232}, fillPattern = FillPattern.Solid), Line(points = {{-80, 12}, {-70, 40}, {-60, 12}, {-50, 40}, {-40, 12}, {-30, 40}, {-20, 12}, {-10, 40}, {0, 12}, {10, 40}, {20, 12}, {30, 40}, {40, 12}, {50, 40}, {60, 12}, {70, 40}, {80, 12}}, color = {63, 63, 70}), Line(points = {{-50, 6}, {-50, -28}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{-50, -40}, {-57, -26}, {-43, -26}, {-50, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{0, 6}, {0, -28}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{0, -40}, {-7, -26}, {7, -26}, {0, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{50, 6}, {50, -28}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{50, -40}, {43, -26}, {57, -26}, {50, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{-100, -45}, {-1.8, -75}}, textString = DynamicSelect("", String(Loss, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.8, -45}, {100, -75}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -79}, {150, -109}}, textString = "%name")}));
    end HeatLoss;

    model WallCapacity "Heat capacity of a vessel's wall between a jacket and the contents: the wall takes Q_In (a jacket's heat, a HeatLoss's) and gives UA_inner*(T - T contents) to the contents (Q, to the tank's Q), so the heat reaches them later: Mass*cp*dT/dt = Q_In - Q. It starts at TemperatureStart: set it as the tank's. MW is the contents' measuring point (M) with the wall's temperature, for a jacket's or a HeatLoss's M"
      parameter Real Mass(unit = "kg") = 200 "Mass of the wall (with a jacket: of the wall between it and the contents)";
      parameter Real cp(unit = "kJ/(kg.K)") = 0.5 "Specific heat capacity of the wall (steel 0.5, glass 0.8)";
      parameter Real UA_inner(unit = "W/K") = 1000 "Heat transfer coefficient times area from the wall to the contents, in W/K";
      parameter Real TemperatureStart(unit = "degC") = 20.0 "Temperature at the start: as the tank's (its TemperatureStart)";
      Interfaces.MeasureIn M "The contents' measuring point (the tank's)" annotation(Placement(transformation(origin = {-40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.MeasureOut MW "The contents' measuring point with the wall's temperature: for a jacket's or a HeatLoss's M" annotation(Placement(transformation(origin = {-40, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput Q(unit = "kW") "Heat flow to the contents in kW (to the tank's Q)" annotation(Placement(transformation(origin = {40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
      Interfaces.RealInput Q_In(unit = "kW", start = 0) "Heat into the wall in kW: a jacket's Q, a HeatLoss's (negative: a loss)" annotation(Placement(transformation(origin = {40, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
      Real T(unit = "degC", start = TemperatureStart) "The wall's temperature";
    equation
      // (its state T started from its start value, not fixed: a snapshot's value restores it)
      Mass*cp*der(T) = Q_In - Q;
      Q = UA_inner/1000*(T - M.T);
      MW.T = T;
      MW.L = M.L;
      MW.p = M.p;
      MW.F = M.F;
      MW.D = M.D;
      MW.H = M.H;
      annotation(Icon(graphics = {Line(points = {{-40, 90}, {-40, 22}}, color = {37, 99, 235}), Line(points = {{-40, -90}, {-40, -22}}, color = {37, 99, 235}), Line(points = {{40, 90}, {40, 22}}, color = {37, 99, 235}), Line(points = {{40, -90}, {40, -22}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 22}, {80, -22}}, lineColor = {63, 63, 70}, fillColor = {232, 232, 232}, fillPattern = FillPattern.Solid), Line(points = {{-80, -22}, {-60, 22}}, color = {63, 63, 70}), Line(points = {{-60, -22}, {-40, 22}}, color = {63, 63, 70}), Line(points = {{-40, -22}, {-20, 22}}, color = {63, 63, 70}), Line(points = {{-20, -22}, {0, 22}}, color = {63, 63, 70}), Line(points = {{0, -22}, {20, 22}}, color = {63, 63, 70}), Line(points = {{20, -22}, {40, 22}}, color = {63, 63, 70}), Line(points = {{40, -22}, {60, 22}}, color = {63, 63, 70}), Line(points = {{60, -22}, {80, 22}}, color = {63, 63, 70}), Line(points = {{0, -80}, {0, -36}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{0, -24}, {-7, -38}, {7, -38}, {0, -24}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{0, 26}, {0, 60}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{0, 72}, {-7, 58}, {7, 58}, {0, 72}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{8, 62}, {52.2, 32}}, textString = DynamicSelect("", String(T, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{55.8, 62}, {100, 32}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 144}, {150, 114}}, textString = "%name")}));
    end WallCapacity;

    model Radiator "Radiator in a water line, A to B (Kvs): its water in Cells ideally mixed cells in a row, upwind either way; each gives the room Qn/Cells*(dT/dTr)^n, EN 442's law on its own excess dT over the room (TRoom; below it, it takes heat from the room). dTr such that it gives Qn at 75/65/20 degC at its nominal flow, Qn over 10 K (as Cells grows, 49.8 K, EN 442's logarithmic mean); Q in kW to a room's Q. Its heat follows its water, with the flow either way or none"
      replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
      parameter Real Qn(unit = "kW") = 2.0 "Nominal heat output, at 75/65/20 degC (supply, return, room: EN 442)";
      parameter Real n = 1.3 "Radiator exponent (EN 442): panel radiators 1.25 to 1.35, convectors up to 1.5";
      parameter Integer Cells = 4 "Number of cells along it (3 to 5)";
      parameter Real Volume(unit = "m3") = 0.01 "Its water content";
      parameter Real Kvs(unit = "m3/h") = 2.0 "Flow coefficient";
      parameter Real TemperatureStart(unit = "degC") = 20.0 "Temperature of its water at the start";
      Interfaces.RealInput TRoom(unit = "degC", start = 20) "Temperature of the room in degC (a Room's T)" annotation(Placement(transformation(origin = {40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
      Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
      Interfaces.RealOutput Q(unit = "kW") "Heat flow to the room in kW (to its Q)" annotation(Placement(transformation(origin = {-40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
      Real TCells[Cells](each unit = "degC") = {water.Tn[i + 1] - 273.15 for i in 1:Cells} "Temperatures of its cells, from A to B";
      Real T(unit = "degC") = noEvent(if m_flow >= 0 then TCells[Cells] else TCells[1]) "Temperature of the water leaving it: the return's";
      Real TSupply(unit = "degC") = water.Tn[1] - 273.15 "Temperature of what flows in at A";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
    protected
      parameter Real dTr(unit = "K") = Internal.radiatorExcess(Cells, n) "A cell's reference excess: Cells cells give Qn at 75/65/20 degC";
      Real Qc[Cells](each unit = "kW") "Each cell's heat to the room (its slope 0 at the room's temperature: n above 1)";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = Cells, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = -1000*Qc);
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      // (the number of cells is Cells, not N: rumoca applies a modifier of n, the exponent, to an N
      // as well)
      for i in 1:Cells loop
        Qc[i] = Qn/Cells*noEvent(if TCells[i] >= TRoom then ((TCells[i] - TRoom)/dTr)^n else -((TRoom - TCells[i])/dTr)^n);
      end for;
      Q = sum(Qc);
      annotation(Icon(graphics = {Line(points = {{40, 90}, {40, 45}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-74, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {74, 0}}, color = {63, 63, 70}), Line(points = {{-40, 90}, {-40, 45}}, color = {37, 99, 235}), Rectangle(extent = {{-74, 45}, {-58, -45}}, radius = 6, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.01 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-52, 45}, {-36, -45}}, radius = 6, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.01 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-30, 45}, {-14, -45}}, radius = 6, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.01 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-8, 45}, {8, -45}}, radius = 6, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.01 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{14, 45}, {30, -45}}, radius = 6, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.01 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{36, 45}, {52, -45}}, radius = 6, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.01 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{58, 45}, {74, -45}}, radius = 6, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.01 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-74, 0}}, color = {63, 63, 70}), Line(points = {{74, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{-66, 38}, {66, 38}}, color = {63, 63, 70}), Line(points = {{-66, -38}, {66, -38}}, color = {63, 63, 70}), Text(extent = {{-100, -52}, {-2, -85}}, textString = DynamicSelect("", String(Q, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2, -52}, {100, -85}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -89}, {150, -119}}, textString = "%name"), Text(extent = {{-100, 85}, {100, 55}}, textString = DynamicSelect("", if ShowState then (if Q > 0.01 then "On" else "Off") else ""), textColor = {63, 63, 70})}));
    end Radiator;

    model Room "Room or building zone, lumped: one temperature T, C*dT/dt = Q + QGains - UA*(T - TOutside); T in degC out, and as a measuring point M (for a TemperatureIndicator). At rest T = TOutside + (Q + QGains)/UA; it gets there with the time constant C/UA"
      parameter Real C(unit = "kJ/K") = 2000 "Heat capacity: the air's, the furniture's, the walls' inner layers (some 50 to 100 kJ/K a m2 of floor)";
      parameter Real UA(unit = "W/K") = 150 "Loss coefficient to the outside, transmission and ventilation, in W/K";
      parameter Real TemperatureStart(unit = "degC") = 20.0 "Temperature at the start";
      Interfaces.RealInput Q(unit = "kW", start = 0) "Heating in kW: a radiator's Q" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
      Interfaces.RealInput QGains(unit = "kW", start = 0) "Internal gains in kW: people, devices, the sun" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
      Interfaces.RealInput TOutside(unit = "degC", start = 0) "Outside temperature in degC" annotation(Placement(transformation(origin = {0, 110}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput T(unit = "degC", start = TemperatureStart) "Its temperature in degC" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Interfaces.MeasureOut M "Its measuring point: its temperature" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
    equation
      // (its state T started from its start value, not fixed: a snapshot's value restores it)
      C*der(T) = Q + QGains - UA/1000*(T - TOutside);
      M.T = T;
      M.L = 0;
      M.p = 1.01325;
      M.F = 0;
      M.D = 1.2;
      M.H = 0;
      annotation(Icon(graphics = {Line(points = {{-100, 40}, {-57.3, 40}}, color = {37, 99, 235}), Line(points = {{-100, -40}, {-70, -40}}, color = {37, 99, 235}), Line(points = {{0, 100}, {0, 85}}, color = {37, 99, 235}), Line(points = {{100, 40}, {57.3, 40}}, color = {37, 99, 235}), Line(points = {{100, -40}, {70, -40}}, color = {37, 99, 235}), Polygon(points = {{-70, -80}, {-70, 30}, {0, 85}, {70, 30}, {70, -80}, {-70, -80}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-15, -80}, {15, -35}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-60, 18}, {-2.4, -22}}, textString = DynamicSelect("", String(T, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{2.4, 18}, {60, -22}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -84}, {150, -114}}, textString = "%name")}));
    end Room;

    model BufferTank "Buffer tank, stratified: its water in Cells ideally mixed layers from A (bottom) to B (top), upwind either way: what is charged at B pushes the coldest water out at A, what is drawn at B leaves from the top (plug flow); a layer warmer than the one above it passes heat to it through MixingConductance (buoyancy); each layer loses UA/Cells to TAmbient; Heater (an electric heating rod, kW) heats the layer at HeaterHeight. TTop and TBottom out, every layer's temperature in T"
      replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
      parameter Real Volume(unit = "m3") = 0.5 "Its water content";
      parameter Integer Cells = 10 "Number of layers (10 to 20)";
      parameter Real UA(unit = "W/K") = 2.5 "Loss coefficient to the surroundings, all of it, in W/K (500 l under 100 mm of insulation: some 2 to 3 W/K)";
      parameter Real MixingConductance(unit = "W/K") = 500 "Buoyancy: heat conductance from a layer to the one above it while it is the warmer, in W/K";
      parameter Real HeaterHeight(unit = "%") = 50 "Height of the heating rod, in % of the tank's from the bottom: its layer";
      parameter Real Kvs(unit = "m3/h") = 50 "Flow coefficient of its connections (large: hardly a pressure loss)";
      parameter Real TemperatureStart(unit = "degC") = 40.0 "Temperature of its water at the start";
      Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) "Bottom" annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
      Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) "Top" annotation(Placement(transformation(extent = {{-10, 90}, {10, 110}})));
      Interfaces.RealInput Heater(unit = "kW", start = 0) "Electric heating rod in kW" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealInput TAmbient(unit = "degC", start = 20) "Temperature of the surroundings in degC" annotation(Placement(transformation(origin = {110, 0}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
      Interfaces.RealOutput TTop(unit = "degC") "Temperature of the top layer in degC" annotation(Placement(transformation(extent = {{100, 50}, {120, 70}})));
      Interfaces.RealOutput TBottom(unit = "degC") "Temperature of the bottom layer in degC" annotation(Placement(transformation(extent = {{100, -70}, {120, -50}})));
      Real T[Cells](each unit = "degC") = {water.Tn[i + 1] - 273.15 for i in 1:Cells} "Temperatures of its layers, from the bottom (A) to the top (B)";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A (bottom) to B (top)";
      Real Energy(unit = "kWh") = sum(T)/Cells*Volume*4.18*1000/3600 "Heat held above 0 degC, in kWh (water's 4.18 kJ/(kg.K))";
    protected
      Real Qw[Cells](each unit = "W") "Heat into each layer";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = Cells, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = Qw);
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      for i in 1:Cells loop
        Qw[i] = -UA/Cells*(T[i] - TAmbient) + (if max(0, min(HeaterHeight, 99.9))/100*Cells >= i - 1 and max(0, min(HeaterHeight, 99.9))/100*Cells < i then 1000*Heater else 0)
          + (if i > 1 then MixingConductance*noEvent(max(T[i - 1] - T[i], 0)) else 0) - (if i < Cells then MixingConductance*noEvent(max(T[i] - T[i + 1], 0)) else 0);
      end for;
      TTop = T[Cells];
      TBottom = T[1];
      annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -85}}, color = {63, 63, 70}), Line(points = {{0, 90}, {0, 85}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {-45, 0}}, color = {37, 99, 235}), Line(points = {{100, 0}, {45, 0}}, color = {37, 99, 235}), Line(points = {{100, 60}, {45, 60}}, color = {37, 99, 235}), Line(points = {{100, -60}, {45, -60}}, color = {37, 99, 235}), Rectangle(extent = {{-45, 85}, {45, -85}}, radius = 25, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-43, 83}, {43, 0}}, radius = 23, lineColor = {147, 194, 228}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-43, 0}, {43, -83}}, radius = 23, lineColor = {147, 194, 228}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-43, 20}, {43, -20}}, lineColor = {147, 194, 228}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid), Text(extent = {{-42, 62}, {-1.7, 34}}, textString = DynamicSelect("", String(TTop, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.7, 62}, {42, 34}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-42, -34}, {-1.7, -62}}, textString = DynamicSelect("", String(TBottom, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.7, -34}, {42, -62}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 144}, {150, 114}}, textString = "%name")}));
    end BufferTank;

    model CombinedHeatPower "Combined heat and power unit (an engine and its generator), phenomenological: while Run it burns fuel at Load (MinLoad to 100 %) of FuelPower, rising slowly from a start (RampTime: the cold engine spared) and falling at once; ElectricPower and ThermalPower at full load, in proportion to the fuel below it, the rest the exhaust's and the casing's. The heat warms the engine (EngineCapacity); its cooling thermostat (ThermostatTemperature, open over 10 K above it) passes it through the plate heat exchanger (UA) to the heating water in its line, A (return) to B (supply), Volume of it. It stops (Running 0) while its return is above MaxReturnTemperature or the engine above MaxEngineTemperature, until both are 5 K below; stopped, the hot engine still warms the water flowing through"
      replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
      parameter Real ElectricPower(unit = "kW") = 5.0 "Electric power at full load";
      parameter Real ThermalPower(unit = "kW") = 9.5 "Heat to the heating water at full load";
      parameter Real FuelPower(unit = "kW") = 17.0 "The fuel's heat (lower heating value) at full load";
      parameter Real FuelHeatingValue(unit = "kWh/l") = 10.0 "Lower heating value of the fuel, for FuelFlow (heating oil some 10 kWh/l)";
      parameter Real MinLoad(unit = "%") = 50 "Lowest load it modulates down to";
      parameter Real RampTime(unit = "s") = 600 "Time from a start to full load (95 %)";
      parameter Real EngineCapacity(unit = "kJ/K") = 100 "Heat capacity of the engine and its cooling water (an engine of 150 kg with 10 l of coolant: some 100 kJ/K)";
      parameter Real ThermostatTemperature(unit = "degC") = 80 "Cooling thermostat: starts to open, fully open 10 K above";
      parameter Real UA(unit = "kW/K") = 1.0 "Plate heat exchanger from the engine's cooling water to the heating water, in kW/K";
      parameter Real LossUA(unit = "W/K") = 10 "The engine's loss to its room (TAmbient 20 degC) while it is hot";
      parameter Real MaxReturnTemperature(unit = "degC") = 60 "Highest return: above it the unit stops";
      parameter Real MaxEngineTemperature(unit = "degC") = 98 "Highest engine temperature: above it the unit stops";
      parameter Real Volume(unit = "m3") = 0.005 "Its heating water";
      parameter Real Kvs(unit = "m3/h") = 4.0 "Flow coefficient of its heating water line";
      parameter Real TemperatureStart(unit = "degC") = 20.0 "Temperature of the engine and its water at the start";
      Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) "Return" annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
      Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) "Supply" annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
      Interfaces.BooleanInput Run "Run: start and keep running (while not stopped by its own protection)" annotation(Placement(transformation(origin = {-60, 110}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealInput Load(unit = "%", start = 100) "Load in % (held between MinLoad and 100 %)" annotation(Placement(transformation(origin = {0, 110}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.BooleanOutput Running "Running: Run and not stopped by its protection" annotation(Placement(transformation(extent = {{100, 50}, {120, 70}})));
      Interfaces.RealOutput P(unit = "kW") "Electric power in kW" annotation(Placement(transformation(origin = {-60, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput Q(unit = "kW") "Heat to the heating water in kW" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput Fuel(unit = "kW") "The fuel's heat in kW" annotation(Placement(transformation(origin = {60, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Real TEngine(unit = "degC", start = TemperatureStart) "Temperature of the engine and its cooling water";
      Real Rate(start = 0) "Its load as it runs, 0..1 of full load";
      Real FuelFlow(unit = "l/h") = Fuel/FuelHeatingValue "Fuel in l/h";
      Real TReturn(unit = "degC") = water.Tn[1] - 273.15 "Temperature of what flows in at A";
      Real T(unit = "degC") = water.Tn[3] - 273.15 "Temperature at its outlet B: the supply's";
      Real Opening = Fabelica.Internal.lim((TEngine - ThermostatTemperature)/10, 0, 1) "The thermostat's opening, 0..1";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
    protected
      Real target "Load it goes to, 0..1";
      Modelica.Blocks.Logical.Hysteresis protection(uLow = -5, uHigh = 0, pre_y_start = false) "Its protection: on above a limit, off 5 K below both";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = 2, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = {500*Q, 500*Q});
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      protection.u = max(TReturn - MaxReturnTemperature, TEngine - MaxEngineTemperature);
      Running = Run and not protection.y;
      target = if Running then Fabelica.Internal.lim(Load, MinLoad, 100)/100 else 0;
      // (up as a first order lag reaching 95 % in RampTime; down within seconds: the fuel is cut)
      der(Rate) = (target - Rate)/noEvent(if target > Rate then max(RampTime/3, 0.01) else 2);
      Fuel = FuelPower*Rate;
      P = ElectricPower*Rate;
      // (its loss at a running temperature, 5 K above the thermostat, made good: ThermalPower reaches the water)
      EngineCapacity*der(TEngine) = (ThermalPower + LossUA/1000*(ThermostatTemperature - 15))*Rate - Q - LossUA/1000*(TEngine - 20);
      Q = UA*Opening*(TEngine - (water.Tn[2] + water.Tn[3])/2 + 273.15);
      annotation(Icon(graphics = {Line(points = {{-60, 100}, {-60, 70}}, color = {124, 58, 237}), Line(points = {{0, 100}, {0, 70}}, color = {37, 99, 235}), Line(points = {{100, 60}, {90, 60}}, color = {124, 58, 237}), Line(points = {{-60, -90}, {-60, -70}}, color = {37, 99, 235}), Line(points = {{0, -90}, {0, -70}}, color = {37, 99, 235}), Line(points = {{60, -90}, {60, -70}}, color = {37, 99, 235}), Rectangle(extent = {{-90, 70}, {90, -70}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-75, 45}, {10, -45}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Running then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-60, 45}, {-60, 55}}, color = {63, 63, 70}), Line(points = {{-40, 45}, {-40, 55}}, color = {63, 63, 70}), Line(points = {{-20, 45}, {-20, 55}}, color = {63, 63, 70}), Line(points = {{-5, 45}, {-5, 55}}, color = {63, 63, 70}), Ellipse(extent = {{20, 35}, {80, -35}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{25, 25}, {75, -25}}, textString = "G"), Line(points = {{10, 0}, {20, 0}}, color = {63, 63, 70}), Text(extent = {{-88, -48}, {88, -68}}, textString = DynamicSelect("", String(P, format = ".1f") + " kWel  " + String(Q, format = ".1f") + " kWth"), textColor = {71, 92, 167}), Text(extent = {{-150, 154}, {150, 124}}, textString = "%name"), Text(extent = {{95, -62}, {165, -90}}, textString = DynamicSelect("", if ShowState then (if Running then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
    end CombinedHeatPower;

    model WoodStove "Water-heated log stove, phenomenological: while Fire burns it gives NominalPower times Power (%: its air) to its body, the fire rising within TIgnition and dying down within TBurnout once Fire goes off (the embers); the body (BodyCapacity, its steel and fire bricks) gives the room UARoom*(TBody - TRoom) and the water jacket UAWater*(TBody - its water), which flows from A (return) to B (supply), Volume of it. Both coefficients such that at nominal power the body is at BodyTemperature and the water at 60 degC gets WaterPower: without flow the jacket's water heats up (above 100 degC the safety valve's business: not modelled)"
      replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
      parameter Real NominalPower(unit = "kW") = 10.0 "Its nominal heat output, room and water together";
      parameter Real WaterPower(unit = "kW") = 6.0 "Its water jacket's share at nominal power, the water at 60 degC";
      parameter Real BodyTemperature(unit = "degC") = 250 "Temperature of its body at nominal power";
      parameter Real BodyCapacity(unit = "kJ/K") = 130 "Heat capacity of its body: steel and fire bricks (120 kg of steel, 80 kg of bricks: some 130 kJ/K)";
      parameter Real TIgnition(unit = "s") = 600 "Time for the fire to get going (63 %)";
      parameter Real TBurnout(unit = "s") = 1800 "Time for it to die down once Fire is off (63 %): the embers";
      parameter Real Volume(unit = "m3") = 0.01 "Water in its jacket";
      parameter Real Kvs(unit = "m3/h") = 3.0 "Flow coefficient of its water jacket";
      parameter Real TemperatureStart(unit = "degC") = 20.0 "Temperature of its body and water at the start";
      Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) "Return" annotation(Placement(transformation(extent = {{-110, -50}, {-90, -30}})));
      Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) "Supply" annotation(Placement(transformation(extent = {{90, -50}, {110, -30}})));
      Interfaces.BooleanInput Fire "Fire: lit and fed with wood" annotation(Placement(transformation(origin = {-60, 110}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealInput Power(unit = "%", start = 100) "Burning rate in % of nominal (its air)" annotation(Placement(transformation(origin = {0, 110}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealInput TRoom(unit = "degC", start = 20) "Temperature of the room in degC (a Room's T)" annotation(Placement(transformation(origin = {60, 110}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput QRoom(unit = "kW") "Heat to the room in kW (to a Room's QGains)" annotation(Placement(transformation(origin = {-40, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput QWater(unit = "kW") "Heat to the water in kW" annotation(Placement(transformation(origin = {40, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput TWater(unit = "degC") "Temperature of the water in its jacket, at its outlet, in degC: for its pump's thermostat (it reads the stove's water also while nothing flows)" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Real TBody(unit = "degC", start = TemperatureStart) "Temperature of its body";
      Real Firepower(unit = "kW", start = 0) "Heat of the fire into its body";
      Real T(unit = "degC") = water.Tn[3] - 273.15 "Temperature at its outlet B: the supply's";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
    protected
      parameter Real UAWater(unit = "kW/K") = WaterPower/max(BodyTemperature - 60, 1) "Body to water";
      parameter Real UARoom(unit = "kW/K") = (NominalPower - WaterPower)/max(BodyTemperature - 20, 1) "Body to room";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = 2, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = {500*QWater, 500*QWater});
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      der(Firepower) = (if Fire then NominalPower*Fabelica.Internal.lim(Power, 0, 100)/100 - Firepower else -Firepower)/max(if Fire then TIgnition else TBurnout, 0.01);
      BodyCapacity*der(TBody) = Firepower - QRoom - QWater;
      TWater = T;
      QRoom = UARoom*(TBody - TRoom);
      QWater = UAWater*(TBody - (water.Tn[2] + water.Tn[3])/2 + 273.15);
      annotation(Icon(graphics = {Line(points = {{-90, -40}, {-70, -40}}, color = {63, 63, 70}), Line(points = {{90, -40}, {70, -40}}, color = {63, 63, 70}), Line(points = {{-60, 100}, {-60, 90}}, color = {124, 58, 237}), Line(points = {{0, 100}, {0, 90}}, color = {37, 99, 235}), Line(points = {{60, 100}, {60, 90}}, color = {37, 99, 235}), Line(points = {{-40, -90}, {-40, -80}}, color = {37, 99, 235}), Line(points = {{40, -90}, {40, -80}}, color = {37, 99, 235}), Line(points = {{100, 40}, {70, 40}}, color = {37, 99, 235}), Rectangle(extent = {{-70, 90}, {70, -80}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-50, 70}, {50, -10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Firepower > 0.5 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{-20, -5}, {-25, 15}, {-10, 35}, {-5, 20}, {5, 45}, {15, 25}, {25, 10}, {20, -5}, {-20, -5}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Firepower > 0.5 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, -30}, {70, -50}}, lineColor = {63, 63, 70}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid), Line(points = {{-100, -40}, {-70, -40}}, color = {63, 63, 70}), Line(points = {{70, -40}, {100, -40}}, color = {63, 63, 70}), Text(extent = {{-70, -55}, {-1.4, -78}}, textString = DynamicSelect("", String(T, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.4, -55}, {70, -78}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 154}, {150, 124}}, textString = "%name"), Text(extent = {{-50, -86}, {50, -112}}, textString = DynamicSelect("", if ShowState then (if Firepower > 0.5 then "On" else "Off") else ""), textColor = {63, 63, 70})}));
    end WoodStove;

    model HeatPump "Air-to-water heat pump, phenomenological: while Run its heat to the water and its electric power follow its map, the datasheet's points over the air's temperature (rows, TAirPoints) and the supply's (columns, TSupplyPoints: its outlet's), bilinear between them and on along the edge cells beyond; the heat rises within TStart after a start (the refrigerant cycle) and stops at once. It stops (Running 0) while its supply is above MaxSupplyTemperature or the air below MinAirTemperature, until 5 K inside. The water flows from A (return) to B (supply), Volume of it in its condenser; defrosting as the datasheet's points hold it (EN 14511 includes it)"
      replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net's NetMedium)";
      parameter Real TAirPoints[:](each unit = "degC") = {-7, 2, 10} "The map's air temperatures, rising";
      parameter Real TSupplyPoints[:](each unit = "degC") = {35, 50} "The map's supply temperatures, rising";
      parameter Real HeatMap[size(TAirPoints, 1), size(TSupplyPoints, 1)](each unit = "kW") = [8.87, 7.79; 11.2, 9.84; 15.41, 13.54] "Heat to the water at each air (row) and supply (column) temperature";
      parameter Real PowerMap[size(TAirPoints, 1), size(TSupplyPoints, 1)](each unit = "kW") = [2.96, 3.79; 3.05, 3.91; 3.06, 3.92] "Electric power at each air (row) and supply (column) temperature";
      parameter Real TStart(unit = "s") = 60 "Time constant of the heat after a start (the refrigerant cycle getting going)";
      parameter Real MaxSupplyTemperature(unit = "degC") = 60 "Highest supply: above it it stops";
      parameter Real MinAirTemperature(unit = "degC") = -15 "Lowest air temperature: below it it stops";
      parameter Real Volume(unit = "m3") = 0.002 "Its heating water (in its condenser)";
      parameter Real Kvs(unit = "m3/h") = 6.0 "Flow coefficient of its heating water side";
      parameter Real TemperatureStart(unit = "degC") = 30.0 "Temperature of its water at the start";
      Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) "Return" annotation(Placement(transformation(extent = {{-110, -50}, {-90, -30}})));
      Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) "Supply" annotation(Placement(transformation(extent = {{90, -50}, {110, -30}})));
      Interfaces.BooleanInput Run "Run: its compressor on (while not stopped by its own protection)" annotation(Placement(transformation(origin = {-60, 110}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealInput TAir(unit = "degC", start = 2) "Temperature of the air it takes its heat from, in degC" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
      Interfaces.BooleanOutput Running "Running: Run and not stopped by its protection" annotation(Placement(transformation(extent = {{100, 50}, {120, 70}})));
      Interfaces.RealOutput Q(unit = "kW") "Heat to the water in kW" annotation(Placement(transformation(origin = {-20, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput P(unit = "kW") "Electric power in kW" annotation(Placement(transformation(origin = {40, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Real Rate(start = 0) "Its output as it runs, 0..1";
      Real T(unit = "degC") = water.Tn[3] - 273.15 "Temperature at its outlet B: the supply's";
      Real TReturn(unit = "degC") = water.Tn[1] - 273.15 "Temperature of what flows in at A";
      Real COP = Q/max(P, 0.01) "Coefficient of performance: its heat over its electric power";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
    protected
      Modelica.Blocks.Logical.Hysteresis protection(uLow = -5, uHigh = 0, pre_y_start = false) "Its protection: on beyond a limit, off 5 K inside both";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = 2, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = {500*Q, 500*Q});
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      protection.u = max(T - MaxSupplyTemperature, MinAirTemperature - TAir);
      Running = Run and not protection.y;
      der(Rate) = ((if Running then 1 else 0) - Rate)/noEvent(if Running then max(TStart, 0.01) else 2);
      Q = Rate*Fabelica.Internal.interpolate2(TAirPoints, TSupplyPoints, HeatMap, TAir, T, Fabelica.Automation.Control.TableExtrapolation.Linear);
      P = Rate*Fabelica.Internal.interpolate2(TAirPoints, TSupplyPoints, PowerMap, TAir, T, Fabelica.Automation.Control.TableExtrapolation.Linear);
      annotation(Icon(graphics = {Line(points = {{-90, -40}, {-80, -40}}, color = {63, 63, 70}), Line(points = {{90, -40}, {80, -40}}, color = {63, 63, 70}), Line(points = {{-60, 100}, {-60, 80}}, color = {124, 58, 237}), Line(points = {{-100, 40}, {-80, 40}}, color = {37, 99, 235}), Line(points = {{100, 60}, {80, 60}}, color = {124, 58, 237}), Line(points = {{-20, -90}, {-20, -80}}, color = {37, 99, 235}), Line(points = {{40, -90}, {40, -80}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 80}, {80, -80}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-65, 65}, {5, -5}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Running then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Polygon(points = {{-30, 30}, {-50, 52}, {-38, 56}, {-30, 30}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Polygon(points = {{-30, 30}, {-8, 8}, {-4, 20}, {-30, 30}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Polygon(points = {{-30, 30}, {-52, 8}, {-40, 4}, {-30, 30}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Polygon(points = {{-30, 30}, {-8, 52}, {-20, 56}, {-30, 30}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-80, -30}, {80, -50}}, lineColor = {63, 63, 70}, fillColor = {147, 194, 228}, fillPattern = FillPattern.Solid), Line(points = {{-100, -40}, {-80, -40}}, color = {63, 63, 70}), Line(points = {{80, -40}, {100, -40}}, color = {63, 63, 70}), Text(extent = {{10, 60}, {42.2, 30}}, textString = DynamicSelect("", String(Q, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{45.8, 60}, {78, 30}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{10, 25}, {78, -5}}, textString = DynamicSelect("", "COP " + String(COP, format = ".2f")), textColor = {71, 92, 167}), Text(extent = {{-150, 154}, {150, 124}}, textString = "%name"), Text(extent = {{-50, -86}, {50, -112}}, textString = DynamicSelect("", if ShowState then (if Running then "Run" else "Stop") else ""), textColor = {63, 63, 70})}));
    end HeatPump;

    model CombustionChamber "Combustion chamber in a gas line, A to B (Kvs): the gas (the net's medium: air, a flue gas) takes the fuel's heat Q in kW, a Burner's; an ideally mixed volume, its temperature the outlet's. The fuel's own mass is left out (a few % of the air's); PressureStart the line's"
      replaceable package Medium = Modelica.Media.Air.DryAirNasa constrainedby Modelica.Media.Interfaces.PartialMedium "Medium: a gas (set by the net's NetMedium)";
      parameter Real Volume(unit = "m3") = 0.1 "Volume";
      parameter Real Kvs(unit = "m3/h") = 100 "Flow coefficient: from a pressure loss dp (Pa) at a mass flow m_flow (kg/s) and a density rho (kg/m3), 3600*m_flow/sqrt(rho*dp/100)";
      parameter Real TemperatureStart(unit = "degC") = 20.0 "Initial temperature";
      parameter Real PressureStart(unit = "bar") = 1.01325 "Initial pressure: in a gas line its line's (a liquid's follows at once)";
      Interfaces.RealInput Q(unit = "kW", start = 0) "Heat of the fuel in kW: a Burner's Q" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
      Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));
      Modelica.Fluid.Interfaces.FluidPort_b B(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));
      Real T(unit = "degC") = volume.medium.T - 273.15 "Temperature in it and at its outlet";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      Real dP(unit = "bar") = (A.p - B.p)/1e5 "Pressure loss";
      parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
    protected
      Internal.KvResistance inlet(redeclare package Medium = Medium, Kv = Kvs);
      Modelica.Fluid.Vessels.ClosedVolume volume(redeclare package Medium = Medium, V = Volume, T_start = TemperatureStart + 273.15, p_start = PressureStart*1e5, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
      Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow heating;
    equation
      connect(A, inlet.port_a);
      connect(inlet.port_b, volume.ports[1]);
      connect(volume.ports[2], B);
      heating.Q_flow = Q*1000;
      connect(heating.port, volume.heatPort);
      annotation(Icon(graphics = {Line(points = {{0, -90}, {0, -40}}, color = {37, 99, 235}), Line(points = {{-90, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{90, 0}, {80, 0}}, color = {63, 63, 70}), Line(points = {{-100, 0}, {-80, 0}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Polygon(points = {{-80, 40}, {40, 40}, {80, 18}, {80, -18}, {40, -40}, {-80, -40}, {-80, 40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{-55, 0}, {-50, 14}, {-36, 24}, {-16, 22}, {0, 13}, {16, 17}, {55, 0}, {16, -17}, {0, -13}, {-16, -22}, {-36, -24}, {-50, -14}, {-55, 0}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q > 0.1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{0, -40}, {0, -90}}, color = {63, 63, 70}), Text(extent = {{-100, 82}, {-1.9, 50}}, textString = DynamicSelect("", String(T, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.9, 82}, {100, 50}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 116}, {150, 86}}, textString = "%name"), Text(extent = {{10, -85}, {100, -113}}, textString = DynamicSelect("", if ShowState then (if Q > 0.1 then "On" else "Off") else ""), textColor = {63, 63, 70})}));
    end CombustionChamber;
  end Thermal;

  package Automation "The drives of valves and pumps (Drives), controllers and the blocks a control loop is built of (Control), interlocks and sequences (Logic), the measurement as the PLC sees it (Instrumentation), the controllers and logic as a PLC runs them (Sampled), model predictive control (Predictive), controllers learned on the plant (Learned), the services, procedures and parameters of a process equipment assembly after VDI/VDE/NAMUR 2658 (MTP), sequences of steps and transitions with branches (Sequence)"
    package Drives "Drives of valves and pumps (ValveDrive, ValveDriveOpenClose, ValveDrivePulse, ValvePositioner; PumpDrive, PumpDrivePulse): what the PLC sees; their Y to a valve's Position, a pump's Speed"
      type InitialValue = enumeration(Closed "Closed", Open "Open") "A valve drive's position at the start";

      model ValveDrive "Valve drive with one command: Open 1 opens it within TOpen, 0 closes it within TClose"
        parameter Real HighLimit(unit = "%") = 95 "Pre-limit switch Hi";
        parameter Real LowLimit(unit = "%") = 5 "Pre-limit switch Lo";
        parameter InitialValue InitialPosition = InitialValue.Closed "Position at the start";
        Interfaces.BooleanInput Open "1: open, 0: close" annotation(Placement(transformation(extent = {{-120, 35}, {-100, 55}})));
        Interfaces.RealInput TOpen(unit = "s", start = 10) "Time to open fully" annotation(Placement(transformation(extent = {{-120, -32}, {-100, -12}})));
        Interfaces.RealInput TClose(unit = "s", start = 10) "Time to close fully" annotation(Placement(transformation(extent = {{-120, -55}, {-100, -35}})));
        Interfaces.RealOutput Y(unit = "%", start = if InitialPosition == InitialValue.Open then 100 else 0) "Position 0..100 % (to the valve's Position, below it)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.BooleanOutput IsOpen "Limit switch: fully open" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanOutput Hi "Pre-limit switch: open, at HighLimit" annotation(Placement(transformation(extent = {{100, 12}, {120, 32}})));
        Interfaces.BooleanOutput Lo "Pre-limit switch: closed, at LowLimit" annotation(Placement(transformation(extent = {{100, -32}, {120, -12}})));
        Interfaces.BooleanOutput IsClosed "Limit switch: fully closed" annotation(Placement(transformation(extent = {{100, -55}, {120, -35}})));
      equation
        der(Y) = if Open and Y < 100 then 100/max(TOpen, 0.01) elseif not Open and Y > 0 then -100/max(TClose, 0.01) else 0;
        IsOpen = Y >= 99.999;
        IsClosed = Y <= 0.001;
        Hi = Y >= HighLimit;
        Lo = Y <= LowLimit;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {-80, 46}}, color = {63, 63, 70}), Polygon(points = {{-80, 54}, {-84, 44}, {-76, 44}, {-80, 54}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {28, -10}}, color = {63, 63, 70}), Polygon(points = {{36, -10}, {26, -6}, {26, -14}, {36, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-75, -10}, {-55, 38}, {-15, 38}, {5, -10}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-100, -22}, {-65, -22}, {-65, -24}}, color = {63, 63, 70}), Polygon(points = {{-65, -13}, {-70, -24}, {-60, -24}, {-65, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, -45}, {-5, -45}, {-5, -24}}, color = {63, 63, 70}), Polygon(points = {{-5, -13}, {-10, -24}, {0, -24}, {-5, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{40, 30}, {67.4, 4}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{70.6, 30}, {98, 4}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end ValveDrive;

      model ValveDriveOpenClose "Valve drive with open and close commands: Open opens, Close closes; both or neither: it stays"
        parameter Real HighLimit(unit = "%") = 95 "Pre-limit switch Hi";
        parameter Real LowLimit(unit = "%") = 5 "Pre-limit switch Lo";
        parameter InitialValue InitialPosition = InitialValue.Closed "Position at the start";
        Interfaces.BooleanInput Open "Open" annotation(Placement(transformation(extent = {{-120, 35}, {-100, 55}})));
        Interfaces.BooleanInput Close "Close" annotation(Placement(transformation(extent = {{-120, 12}, {-100, 32}})));
        Interfaces.RealInput TOpen(unit = "s", start = 10) "Time to open fully" annotation(Placement(transformation(extent = {{-120, -32}, {-100, -12}})));
        Interfaces.RealInput TClose(unit = "s", start = 10) "Time to close fully" annotation(Placement(transformation(extent = {{-120, -55}, {-100, -35}})));
        Interfaces.RealOutput Y(unit = "%", start = if InitialPosition == InitialValue.Open then 100 else 0) "Position 0..100 % (to the valve's Position, below it)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.BooleanOutput IsOpen "Limit switch: fully open" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanOutput Hi "Pre-limit switch: open, at HighLimit" annotation(Placement(transformation(extent = {{100, 12}, {120, 32}})));
        Interfaces.BooleanOutput Lo "Pre-limit switch: closed, at LowLimit" annotation(Placement(transformation(extent = {{100, -32}, {120, -12}})));
        Interfaces.BooleanOutput IsClosed "Limit switch: fully closed" annotation(Placement(transformation(extent = {{100, -55}, {120, -35}})));
      equation
        der(Y) = if Open and not Close and Y < 100 then 100/max(TOpen, 0.01) elseif Close and not Open and Y > 0 then -100/max(TClose, 0.01) else 0;
        IsOpen = Y >= 99.999;
        IsClosed = Y <= 0.001;
        Hi = Y >= HighLimit;
        Lo = Y <= LowLimit;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {-80, 46}}, color = {63, 63, 70}), Polygon(points = {{-80, 54}, {-84, 44}, {-76, 44}, {-80, 54}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {28, -10}}, color = {63, 63, 70}), Polygon(points = {{36, -10}, {26, -6}, {26, -14}, {36, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-75, -10}, {-55, 38}, {-15, 38}, {5, -10}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-100, -22}, {-65, -22}, {-65, -24}}, color = {63, 63, 70}), Polygon(points = {{-65, -13}, {-70, -24}, {-60, -24}, {-65, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, -45}, {-5, -45}, {-5, -24}}, color = {63, 63, 70}), Polygon(points = {{-5, -13}, {-10, -24}, {0, -24}, {-5, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{40, 30}, {67.4, 4}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{70.6, 30}, {98, 4}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end ValveDriveOpenClose;

      model ValveDrivePulse "Valve drive with open, close and stop pulses: a rising edge of Open opens, of Close closes, of Stop stops it where it is"
        parameter Real HighLimit(unit = "%") = 95 "Pre-limit switch Hi";
        parameter Real LowLimit(unit = "%") = 5 "Pre-limit switch Lo";
        parameter InitialValue InitialPosition = InitialValue.Closed "Position at the start";
        Interfaces.BooleanInput Open "Open (rising edge)" annotation(Placement(transformation(extent = {{-120, 35}, {-100, 55}})));
        Interfaces.BooleanInput Close "Close (rising edge)" annotation(Placement(transformation(extent = {{-120, 12}, {-100, 32}})));
        Interfaces.BooleanInput Stop "Stop (rising edge)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealInput TOpen(unit = "s", start = 10) "Time to open fully" annotation(Placement(transformation(extent = {{-120, -32}, {-100, -12}})));
        Interfaces.RealInput TClose(unit = "s", start = 10) "Time to close fully" annotation(Placement(transformation(extent = {{-120, -55}, {-100, -35}})));
        Interfaces.RealOutput Y(unit = "%", start = if InitialPosition == InitialValue.Open then 100 else 0) "Position 0..100 % (to the valve's Position, below it)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.BooleanOutput IsOpen "Limit switch: fully open" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanOutput Hi "Pre-limit switch: open, at HighLimit" annotation(Placement(transformation(extent = {{100, 12}, {120, 32}})));
        Interfaces.BooleanOutput Lo "Pre-limit switch: closed, at LowLimit" annotation(Placement(transformation(extent = {{100, -32}, {120, -12}})));
        Interfaces.BooleanOutput IsClosed "Limit switch: fully closed" annotation(Placement(transformation(extent = {{100, -55}, {120, -35}})));
        Integer dir(start = 0, fixed = true) "Moving: 1 opening, -1 closing, 0 still";
      equation
        when edge(Open) then
          dir = 1;
        elsewhen edge(Close) then
          dir = -1;
        elsewhen edge(Stop) then
          dir = 0;
        end when;
        der(Y) = if dir > 0 and Y < 100 then 100/max(TOpen, 0.01) elseif dir < 0 and Y > 0 then -100/max(TClose, 0.01) else 0;
        IsOpen = Y >= 99.999;
        IsClosed = Y <= 0.001;
        Hi = Y >= HighLimit;
        Lo = Y <= LowLimit;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {-80, 46}}, color = {63, 63, 70}), Polygon(points = {{-80, 54}, {-84, 44}, {-76, 44}, {-80, 54}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {28, -10}}, color = {63, 63, 70}), Polygon(points = {{36, -10}, {26, -6}, {26, -14}, {36, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-75, -10}, {-55, 38}, {-15, 38}, {5, -10}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-100, -22}, {-65, -22}, {-65, -24}}, color = {63, 63, 70}), Polygon(points = {{-65, -13}, {-70, -24}, {-60, -24}, {-65, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, -45}, {-5, -45}, {-5, -24}}, color = {63, 63, 70}), Polygon(points = {{-5, -13}, {-10, -24}, {0, -24}, {-5, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{40, 30}, {67.4, 4}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{70.6, 30}, {98, 4}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end ValveDrivePulse;

      model ValvePositioner "Valve positioner: its position follows Value (0..100 %), at most as fast as TOpen and TClose allow"
        parameter Real HighLimit(unit = "%") = 95 "Pre-limit switch Hi";
        parameter Real LowLimit(unit = "%") = 5 "Pre-limit switch Lo";
        parameter InitialValue InitialPosition = InitialValue.Closed "Position at the start";
        Interfaces.RealInput Value(unit = "%", start = 0) "Position set point 0..100 %" annotation(Placement(transformation(extent = {{-120, 35}, {-100, 55}})));
        Interfaces.RealInput TOpen(unit = "s", start = 10) "Time to open fully" annotation(Placement(transformation(extent = {{-120, -32}, {-100, -12}})));
        Interfaces.RealInput TClose(unit = "s", start = 10) "Time to close fully" annotation(Placement(transformation(extent = {{-120, -55}, {-100, -35}})));
        Interfaces.RealOutput Y(unit = "%", start = if InitialPosition == InitialValue.Open then 100 else 0) "Position 0..100 % (to the valve's Position, below it)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.BooleanOutput IsOpen "Limit switch: fully open" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanOutput Hi "Pre-limit switch: open, at HighLimit" annotation(Placement(transformation(extent = {{100, 12}, {120, 32}})));
        Interfaces.BooleanOutput Lo "Pre-limit switch: closed, at LowLimit" annotation(Placement(transformation(extent = {{100, -32}, {120, -12}})));
        Interfaces.BooleanOutput IsClosed "Limit switch: fully closed" annotation(Placement(transformation(extent = {{100, -55}, {120, -35}})));
      equation
        der(Y) = max(-100/max(TClose, 0.01), min(100/max(TOpen, 0.01), (Fabelica.Internal.lim(Value, 0, 100) - Y)/0.1));
        IsOpen = Y >= 99.999;
        IsClosed = Y <= 0.001;
        Hi = Y >= HighLimit;
        Lo = Y <= LowLimit;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {-80, 46}}, color = {63, 63, 70}), Polygon(points = {{-80, 54}, {-84, 44}, {-76, 44}, {-80, 54}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {28, -10}}, color = {63, 63, 70}), Polygon(points = {{36, -10}, {26, -6}, {26, -14}, {36, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-75, -10}, {-55, 38}, {-15, 38}, {5, -10}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-100, -22}, {-65, -22}, {-65, -24}}, color = {63, 63, 70}), Polygon(points = {{-65, -13}, {-70, -24}, {-60, -24}, {-65, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, -45}, {-5, -45}, {-5, -24}}, color = {63, 63, 70}), Polygon(points = {{-5, -13}, {-10, -24}, {0, -24}, {-5, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{40, 30}, {67.4, 4}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{70.6, 30}, {98, 4}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end ValvePositioner;

      model PumpDrive "Pump drive: Run 1 runs it up within TUp, 0 down within TDown; Dir backwards, Speed 0 at the low speed LowSpeed; IsRunning at the speed chosen"
        Interfaces.BooleanInput Run "1: run, 0: stop" annotation(Placement(transformation(extent = {{-117, 38}, {-103, 52}})));
        Interfaces.BooleanInput Dir "Direction: 0 forwards, 1 backwards (switched only while it stands)" annotation(Placement(transformation(extent = {{-117, 23}, {-103, 37}})));
        Interfaces.BooleanInput Speed(start = true) "1: full speed, 0: low speed LowSpeed" annotation(Placement(transformation(extent = {{-117, 8}, {-103, 22}})));
        Interfaces.RealInput LowSpeed(unit = "%", start = 50) "Low speed 0..100 %" annotation(Placement(transformation(extent = {{-117, -7}, {-103, 7}})));
        Interfaces.RealInput TUp(unit = "s", start = 1) "Run-up time, standstill to full speed" annotation(Placement(transformation(extent = {{-117, -37}, {-103, -23}})));
        Interfaces.RealInput TDown(unit = "s", start = 1) "Run-down time, full speed to standstill" annotation(Placement(transformation(extent = {{-117, -52}, {-103, -38}})));
        Interfaces.RealOutput Y(unit = "%", start = 0) "Speed -100..100 %, negative backwards (to the pump's Speed, below it)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.BooleanOutput IsRunning "Running feedback: at the speed chosen" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanOutput IsReverse "Direction feedback: 1 backwards" annotation(Placement(transformation(extent = {{100, 12}, {120, 32}})));
        Interfaces.BooleanOutput AtFullSpeed "Speed feedback: at full speed" annotation(Placement(transformation(extent = {{100, -32}, {120, -12}})));
        Boolean back(start = false) "Turning backwards: Dir as it was when it last stood";
      protected
        Real target(unit = "%") = (if back then -1 else 1)*(if Run then (if Speed then 100 else Fabelica.Internal.lim(LowSpeed, 0, 100)) else 0) "Where it runs to";
        parameter Real still = 0.1 "Standing: its speed below this, in %";
      equation
        back = if abs(Y) < still then Dir else pre(back) "(a latch: its direction changes while it stands)";
        // (away from standstill within TUp, towards it within TDown; still at its target)
        der(Y) = if Y < target - 1e-3 then (if Y >= 0 then 100/max(TUp, 0.01) else 100/max(TDown, 0.01)) elseif Y > target + 1e-3 then (if Y > 0 then -100/max(TDown, 0.01) else -100/max(TUp, 0.01)) else 0;
        IsRunning = Run and abs(Y - target) < 0.01;
        AtFullSpeed = abs(Y) >= 99.99;
        IsReverse = back;
        annotation(Icon(graphics = {Line(points = {{-103, 45}, {-100, 45}}, color = {124, 58, 237}), Line(points = {{-103, 30}, {-100, 30}}, color = {124, 58, 237}), Line(points = {{-103, 15}, {-100, 15}}, color = {124, 58, 237}), Line(points = {{-103, 0}, {-100, 0}}, color = {37, 99, 235}), Line(points = {{-103, -30}, {-100, -30}}, color = {37, 99, 235}), Line(points = {{-103, -45}, {-100, -45}}, color = {37, 99, 235}), Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {-80, 46}}, color = {63, 63, 70}), Polygon(points = {{-80, 54}, {-84, 44}, {-76, 44}, {-80, 54}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {28, -10}}, color = {63, 63, 70}), Polygon(points = {{36, -10}, {26, -6}, {26, -14}, {36, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-75, -10}, {-65, 13}, {-52, 13}, {-42, 38}, {-15, 38}, {5, -10}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-100, -30}, {-70, -30}, {-70, -24}}, color = {63, 63, 70}), Polygon(points = {{-70, -13}, {-75, -24}, {-65, -24}, {-70, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, -45}, {-5, -45}, {-5, -24}}, color = {63, 63, 70}), Polygon(points = {{-5, -13}, {-10, -24}, {0, -24}, {-5, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{40, 30}, {67.4, 4}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{70.6, 30}, {98, 4}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end PumpDrive;

      model PumpDrivePulse "Pump drive with start and stop pulses: a rising edge of Start runs it, of Stop stops it; Dir backwards, Speed 0 at the low speed LowSpeed; IsRunning at the speed chosen"
        Interfaces.BooleanInput Start "Start (rising edge)" annotation(Placement(transformation(extent = {{-117, 38}, {-103, 52}})));
        Interfaces.BooleanInput Stop "Stop (rising edge)" annotation(Placement(transformation(extent = {{-117, 23}, {-103, 37}})));
        Interfaces.BooleanInput Dir "Direction: 0 forwards, 1 backwards (switched only while it stands)" annotation(Placement(transformation(extent = {{-117, 8}, {-103, 22}})));
        Interfaces.BooleanInput Speed(start = true) "1: full speed, 0: low speed LowSpeed" annotation(Placement(transformation(extent = {{-117, -7}, {-103, 7}})));
        Interfaces.RealInput LowSpeed(unit = "%", start = 50) "Low speed 0..100 %" annotation(Placement(transformation(extent = {{-117, -22}, {-103, -8}})));
        Interfaces.RealInput TUp(unit = "s", start = 1) "Run-up time, standstill to full speed" annotation(Placement(transformation(extent = {{-117, -37}, {-103, -23}})));
        Interfaces.RealInput TDown(unit = "s", start = 1) "Run-down time, full speed to standstill" annotation(Placement(transformation(extent = {{-117, -52}, {-103, -38}})));
        Interfaces.RealOutput Y(unit = "%", start = 0) "Speed -100..100 %, negative backwards (to the pump's Speed, below it)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        Interfaces.BooleanOutput IsRunning "Running feedback: at the speed chosen" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanOutput IsReverse "Direction feedback: 1 backwards" annotation(Placement(transformation(extent = {{100, 12}, {120, 32}})));
        Interfaces.BooleanOutput AtFullSpeed "Speed feedback: at full speed" annotation(Placement(transformation(extent = {{100, -32}, {120, -12}})));
        Boolean on(start = false, fixed = true) "Running, or running up";
        Boolean back(start = false) "Turning backwards: Dir as it was when it last stood";
      protected
        Real target(unit = "%") = (if back then -1 else 1)*(if on then (if Speed then 100 else Fabelica.Internal.lim(LowSpeed, 0, 100)) else 0) "Where it runs to";
        parameter Real still = 0.1 "Standing: its speed below this, in %";
      equation
        when edge(Start) then
          on = true;
        elsewhen edge(Stop) then
          on = false;
        end when;
        back = if abs(Y) < still then Dir else pre(back) "(a latch: its direction changes while it stands)";
        // (away from standstill within TUp, towards it within TDown; still at its target)
        der(Y) = if Y < target - 1e-3 then (if Y >= 0 then 100/max(TUp, 0.01) else 100/max(TDown, 0.01)) elseif Y > target + 1e-3 then (if Y > 0 then -100/max(TDown, 0.01) else -100/max(TUp, 0.01)) else 0;
        IsRunning = on and abs(Y - target) < 0.01;
        AtFullSpeed = abs(Y) >= 99.99;
        IsReverse = back;
        annotation(Icon(graphics = {Line(points = {{-103, 45}, {-100, 45}}, color = {124, 58, 237}), Line(points = {{-103, 30}, {-100, 30}}, color = {124, 58, 237}), Line(points = {{-103, 15}, {-100, 15}}, color = {124, 58, 237}), Line(points = {{-103, 0}, {-100, 0}}, color = {124, 58, 237}), Line(points = {{-103, -15}, {-100, -15}}, color = {37, 99, 235}), Line(points = {{-103, -30}, {-100, -30}}, color = {37, 99, 235}), Line(points = {{-103, -45}, {-100, -45}}, color = {37, 99, 235}), Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {-80, 46}}, color = {63, 63, 70}), Polygon(points = {{-80, 54}, {-84, 44}, {-76, 44}, {-80, 54}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -10}, {28, -10}}, color = {63, 63, 70}), Polygon(points = {{36, -10}, {26, -6}, {26, -14}, {36, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-75, -10}, {-65, 13}, {-52, 13}, {-42, 38}, {-15, 38}, {5, -10}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-100, -30}, {-70, -30}, {-70, -24}}, color = {63, 63, 70}), Polygon(points = {{-70, -13}, {-75, -24}, {-65, -24}, {-70, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, -45}, {-5, -45}, {-5, -24}}, color = {63, 63, 70}), Polygon(points = {{-5, -13}, {-10, -24}, {0, -24}, {-5, -13}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{40, 30}, {67.4, 4}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{70.6, 30}, {98, 4}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end PumpDrivePulse;
    end Drives;

    package Control "Controllers and the blocks a control loop is built of: PID and two-point controller, split range, selector, ratio station, lead-lag, dead time, set point ramp, characteristic curve and map; a controller's output in %, its SP and PV in the measured unit"
      type Selection = enumeration(Min "The smaller input", Max "The larger input") "What a Selector lets through";

      type TableInterpolation = enumeration(Linear "Linear between two points", Previous "The point before: steps", Nearest "The nearer point") "A table's value between its points";

      type TableExtrapolation = enumeration(Hold "The end's value", Linear "The end segment's line on") "A table's value beyond its ends";

      model PIDController "PID controller: Y = Kp*(e + integral of e/Tn + Tv*de/dt) + FF in %, e = SP - PV, held between YMin and YMax (the integral part does not wind up there: Y leaves a limit as soon as the deviation turns). Y falls as PV rises above SP (heating, a tank's inlet valve); with DirectActing it rises (cooling, a tank's outlet valve). Manual: Y follows YManual, and back in automatic it goes on from there. Hold (a measurement's fault): Y holds what it was as Hold came (YStart, on from the start), the integral part stands, and released Y goes on from the held value with PV as it is then. Manual beats Hold, Hold beats automatic"
        parameter Real Kp = 1.0 "Gain: % of output per unit of PV";
        parameter Real Tn(unit = "s") = 10.0 "Integral time (0: no integral part, a P or PD controller)";
        parameter Real Tv(unit = "s") = 0.0 "Derivative time (0: no derivative part); it acts on PV, so a step of SP does not kick";
        parameter Real FilterRatio = 10.0 "Derivative filter: a lag of Tv/FilterRatio on the derivative part";
        parameter Boolean DirectActing = false "false, reverse acting: the output falls as PV rises above SP (heating, a tank's inlet valve); true, direct acting: it rises (cooling, a tank's outlet valve)";
        parameter Real YMin(unit = "%") = 0.0 "Lower limit of Y";
        parameter Real YMax(unit = "%") = 100.0 "Upper limit of Y";
        parameter Real YStart(unit = "%") = 0.0 "The integral part at the start; without one (Tn = 0) the output's bias";
        Interfaces.RealInput SP "Set point, in the unit of PV" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput PV "Process value" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealInput FF(unit = "%", start = 0) "Feedforward, added to the output, in % of it" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanInput Manual "1: manual, Y follows YManual; 0: automatic" annotation(Placement(transformation(origin = {-60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealInput YManual(unit = "%", start = 0) "Output in manual" annotation(Placement(transformation(origin = {-20, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Hold(start = false) "1: Y holds what it was as Hold came (from the start: YStart), the integral part stands; released, Y goes on from there, bumpless (a measurement's Fault). Manual beats Hold" annotation(Placement(transformation(origin = {20, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput Y(unit = "%") "Output YMin..YMax (to a positioner's Value, a valve's Position, a pump's Speed)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Real e = (if DirectActing then -1 else 1)*(SP - PV) "Deviation, as it acts on the output";
        Real P(unit = "%") = Kp*e "Proportional part";
        Real I(unit = "%") = integral + offset "Integral part; in manual it follows, while held it stands, so that the change back is bumpless";
        Real D(unit = "%") "Derivative part";
      protected
        parameter Real TTrack(unit = "s") = 0.1 "In manual the integral part follows the manual output within this time";
        parameter Real Kaw(unit = "1/s") = if Tn > 0 then 1/Tn else 0 "At a limit the integral part is led back at this rate";
        parameter Real Ki(unit = "1/s") = if Tn > 0 then Kp/Tn else 0 "Gain of the integral part";
        parameter Real TFilter(unit = "s") = if Tv > 0 then max(Tv/max(FilterRatio, 1e-6), 1e-3) else 1 "Lag of the derivative part (without one: any, not a stiff one)";
        parameter Real pv0(fixed = false) "PV at the start";
        Real x(start = 0) "PV's change since, as the derivative part's lag has it";
        Real v(unit = "%") = P + I + D + FF "The output before its limits";
        Real limited(unit = "%") = max(YMin, min(YMax, v)) "The output within its limits";
        Real hand(unit = "%") = max(YMin, min(YMax, YManual)) "The manual output within the limits";
        Boolean holding = Hold and not Manual "Held: Hold, and not in manual";
        Real integral(unit = "%", start = YStart) "The integral part, less its offset";
        discrete Real offset(unit = "%", start = 0) "What a release of the hold set the integral part by";
        discrete Real held(unit = "%", start = 0) "The output held";
      equation
        // (the derivative part: of PV as it acts, through a lag of Tv/FilterRatio; of PV less what
        // it is at the start, so that it starts at 0 (rumoca: an initial equation x = PV fails beside a plant;
        // OpenModelica: an equation pv0 = PV in a when-equation fails where PV hangs on Y algebraically))
        der(x) = (-(if DirectActing then -1 else 1)*(PV - pv0) - x)/TFilter;
        D = Kp*Tv*(-(if DirectActing then -1 else 1)*(PV - pv0) - x)/TFilter;
        // (the integral part: in manual it follows what makes the automatic output YManual. Past a
        // limit it is led back within its own time Tn (back-calculation, smooth: stopping it there by
        // a switch chatters where the proportional part falls while it rises): it then rests where
        // the output less the proportional part is the limit, so Y stays at the limit while the
        // deviation keeps its sign, however it shrinks, and leaves it as it turns. Without an integral
        // time it is a bias, and stays what it is)
        der(integral) = if Manual then (hand - v)/TTrack elseif holding then 0 else Ki*e + Kaw*(limited - v);
        // (held: the output as the hold came, its value before that instant; from the start YStart. At
        // the release the integral part is set, by its offset, so that the output goes on from the
        // held value with PV as it is then, whatever PV did meanwhile (rumoca: a reinit of the
        // integral beside a plant fails its initialization, even one that never comes))
        when {initial() and holding, edge(holding)} then
          held = if initial() then max(YMin, min(YMax, YStart)) else pre(Y);
        end when;
        when pre(holding) and not holding then
          offset = held - pre(P) - pre(D) - pre(FF) - pre(integral);
        end when;
        Y = if Manual then hand elseif holding then held else limited;
      initial equation
        pv0 = PV;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-8, -40}}, color = {63, 63, 70}), Polygon(points = {{0, -40}, {-10, -36}, {-10, -44}, {0, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-68, -40}, {-68, -12}, {-14, 34}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{8, 56}, {96, 26}}, textString = DynamicSelect("PID", if Tn > 0 and Tv > 0 then "PID" elseif Tn > 0 then "PI" elseif Tv > 0 then "PD" else "P"), visible = DynamicSelect(true, true)), Text(extent = {{8, 22}, {96, 0}}, textString = DynamicSelect("", "SP " + String(SP, significantDigits = 3)), textColor = {14, 155, 170}), Text(extent = {{8, -4}, {50.6, -28}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{53.4, -4}, {96, -28}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{8, -32}, {96, -56}}, textString = DynamicSelect("", if Manual then "manual" elseif Hold then "hold" else ""), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end PIDController;

      model TwoPointController "Two-point controller: On as PV falls below SP - Hysteresis/2, off as it rises above SP + Hysteresis/2, between them as it was (heating); with DirectActing on above, off below (cooling)"
        parameter Real Hysteresis = 1.0 "Width of the band around SP in which it stays as it is, in the unit of PV";
        parameter Boolean DirectActing = false "false: on while PV is low (heating); true: on while PV is high (cooling)";
        Interfaces.RealInput SP "Set point, in the unit of PV" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput PV "Process value" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanOutput On "On" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.RealOutput Y(unit = "%") "100 % while On, else 0" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      protected
        Modelica.Blocks.Logical.OnOffController onOff(bandwidth = Hysteresis, pre_y_start = false);
      equation
        onOff.reference = (if DirectActing then -1 else 1)*SP;
        onOff.u = (if DirectActing then -1 else 1)*PV;
        On = onOff.y;
        Y = if On then 100 else 0;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if On then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-75, 28}, {20, 28}, {20, -28}, {75, -28}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-20, 28}, {-20, -28}, {20, -28}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{20, 5}, {15, 15}, {25, 15}, {20, 5}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Polygon(points = {{-20, -5}, {-25, -15}, {-15, -15}, {-20, -5}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end TwoPointController;

      model SplitRange "Split range: one controller output on two actuators. Y1 falls from 100 to 0 % as U rises from 0 to Split - DeadBand/2, Y2 rises from 0 to 100 % as U rises from Split + DeadBand/2 to 100 (cooling below the split, heating above)"
        parameter Real Split(unit = "%") = 50.0 "Where the one range ends and the other begins";
        parameter Real DeadBand(unit = "%") = 0.0 "Around Split neither output moves; negative: the ranges overlap by it";
        Interfaces.RealInput U(unit = "%") "Input 0..100 % (a controller's Y)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y1(unit = "%") "Output of the lower range: 100 % at U = 0, 0 from Split - DeadBand/2" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.RealOutput Y2(unit = "%") "Output of the upper range: 0 up to Split + DeadBand/2, 100 % at U = 100" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      equation
        Y1 = Fabelica.Internal.lim(100*(1 - U/max(Split - DeadBand/2, 1e-6)), 0, 100);
        Y2 = Fabelica.Internal.lim(100*(U - Split - DeadBand/2)/max(100 - Split - DeadBand/2, 1e-6), 0, 100);
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-75, -35}, {75, -35}}, color = {63, 63, 70}), Line(points = {{-75, 35}, {-5, -35}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{5, -35}, {75, 35}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-45, 55}, {45, 30}}, textString = DynamicSelect("", String(Y1, format = ".0f") + " | " + String(Y2, format = ".0f") + " %"), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end SplitRange;

      model Selector "Selector: the smaller (Select Min) or the larger (Max) of its two inputs goes through, for an override control; U2Selected tells which"
        parameter Selection Select = Selection.Min "Min: the smaller input goes through; Max: the larger";
        Interfaces.RealInput U1 "First input" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput U2 "Second input" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealOutput Y "The input selected" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanOutput U2Selected "1: U2 is through, 0: U1" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      protected
        Real ahead = if Select == Selection.Min then U1 - U2 else U2 - U1 "U2 before U1, by this much";
      equation
        Y = U1 - (if Select == Selection.Min then 1 else -1)*max(ahead, 0);
        // (a latch: equal inputs, or within a rounding of each other, leave it as it was)
        U2Selected = if ahead > 1e-6 then true elseif ahead < -1e-6 then false else pre(U2Selected);
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 40}, {-45, 40}}, color = {63, 63, 70}), Line(points = {{-100, -40}, {-45, -40}}, color = {63, 63, 70}), Ellipse(extent = {{-49, 44}, {-41, 36}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-49, -36}, {-41, -44}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Ellipse(extent = {{6, 4}, {14, -4}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{10, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = DynamicSelect({{-45, 40}, {10, 0}}, if U2Selected then {{-45, -40}, {10, 0}} else {{-45, 40}, {10, 0}}), color = {63, 63, 70}, thickness = 0.5), Text(extent = {{20, 52}, {96, 18}}, textString = DynamicSelect("MIN", if Select == Selection.Min then "MIN" else "MAX"), visible = DynamicSelect(true, true)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Selector;

      model RatioStation "Ratio station: Y = Ratio*U + Bias, a flow's set point from another flow; its Ratio set here or connected"
        parameter Real Bias = 0.0 "Added to the output";
        Interfaces.RealInput U "Input (the flow that leads)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealInput Ratio(start = 1) "Ratio of Y to U" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput Y "Ratio*U + Bias (the set point of the flow that follows)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      equation
        Y = Ratio*U + Bias;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-8, -40}}, color = {63, 63, 70}), Polygon(points = {{0, -40}, {-10, -36}, {-10, -44}, {0, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-14, 34}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-80, -40}, {-14, -8}}, color = {63, 63, 70}), Text(extent = {{8, 50}, {96, 12}}, textString = DynamicSelect("", "× " + String(Ratio, significantDigits = 3)), textColor = {14, 155, 170}, visible = DynamicSelect(true, true)), Text(extent = {{8, 6}, {96, -22}}, textString = DynamicSelect("", String(Y, significantDigits = 4)), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end RatioStation;

      model LeadLag "Lead-lag: K*(1 + TLead*s)/(1 + TLag*s), for a dynamic feedforward; a step of U jumps to K*TLead/TLag of it and settles at K. At rest at the start"
        parameter Real K = 1.0 "Gain";
        parameter Real TLead(unit = "s") = 10.0 "Lead time (0: a lag alone)";
        parameter Real TLag(unit = "s") = 5.0 "Lag time, above 0";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "Output" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      protected
        discrete Real u0(start = 0) "U at the start";
        Modelica.Blocks.Continuous.FirstOrder lag(k = 1, T = max(TLag, 1e-6), initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0);
      equation
        // (the lag carries U's change since the start, from 0: rumoca: a lag started at rest by
        // der(y) = 0 behind a plant's state takes that state's start value away)
        when initial() then
          u0 = U;
        end when;
        lag.u = U - u0;
        Y = K*(u0 + lag.y + TLead*(U - u0 - lag.y)/max(TLag, 1e-6));
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {22, -40}}, color = {63, 63, 70}), Polygon(points = {{30, -40}, {20, -36}, {20, -44}, {30, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-65, -40}, {-65, 36}, {-58, 20}, {-48, 8}, {-34, 0}, {-14, -4}, {16, -5}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-65, -5}, {16, -5}}, color = {160, 160, 164}), Text(extent = {{34, 30}, {96, 4}}, textString = "1+T s"), Line(points = {{38, 0}, {92, 0}}, color = {63, 63, 70}), Text(extent = {{34, -4}, {96, -30}}, textString = "1+T s"), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LeadLag;

      model DeadTime "Dead time: Y(t) = U(t - T), a transport's delay (what a pipe's end sees of its inlet); until T has passed, U as it was at the start"
        parameter Real T(unit = "s") = 1.0 "Dead time";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The input, T earlier" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Real lin__w "What leaves it (as it runs: its delayed input; a linearization cuts the dead time open here and gives it)";
        Real lin__z = U "What enters it (a linearization reads it)";
      protected
        Modelica.Blocks.Nonlinear.FixedDelay delayed(delayTime = max(T, 1e-6)) "(none, T = 0: a microsecond, the delay asks for one above 0)";
      equation
        delayed.u = U;
        // (a dead time passes no small change on at once: a linearization has it cut open,
        // Internal.CutDeadTimes set for its compile, gives lin__w and reads lin__z, and closes it again
        // in its analysis)
        if Fabelica.Internal.CutDeadTimes then
          Y = lin__w;
        else
          lin__w = delayed.y;
          Y = delayed.y;
        end if;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {72, -40}}, color = {63, 63, 70}), Polygon(points = {{80, -40}, {70, -36}, {70, -44}, {80, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-55, -40}, {-55, 25}, {60, 25}}, color = {160, 160, 164}), Line(points = {{-80, -40}, {5, -40}, {5, 25}, {60, 25}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-50, -10}, {0, -10}}, color = {63, 63, 70}), Polygon(points = {{0, -10}, {-9, -6}, {-9, -14}, {0, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{10, 15}, {51.2, -15}}, textString = DynamicSelect("", String(T, significantDigits = 3)), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right, visible = DynamicSelect(true, true)), Text(extent = {{54.8, 15}, {96, -15}}, textString = DynamicSelect("", "s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left, visible = DynamicSelect(true, true)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end DeadTime;

      model SetpointRamp "Set point ramp: Y follows U, rising at most by RateUp and falling at most by RateDown a second; at the start at U, or at YStart and from there to U"
        parameter Real RateUp(unit = "1/s") = 1.0 "Fastest rise of Y, in units of U a second";
        parameter Real RateDown(unit = "1/s") = 1.0 "Fastest fall of Y, in units of U a second";
        parameter Boolean StartAtInput = true "true: Y starts at U; false: at YStart, and runs to U from there";
        parameter Real YStart = 0.0 "Y at the start, with StartAtInput false";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The input, its rate of change limited" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      protected
        discrete Real u0(start = 0) "U at the start (with StartAtInput false: 0)";
        Modelica.Blocks.Nonlinear.SlewRateLimiter limiter(Rising = max(RateUp, 1e-9), Falling = -max(RateDown, 1e-9), Td = 0.01, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = if StartAtInput then 0 else YStart);
      equation
        // (the limiter carries U's change since the start, from 0 (with StartAtInput false: U, from
        // YStart): rumoca: a limiter started at rest by der(y) = 0 behind a plant's state takes that
        // state's start value away)
        when initial() then
          u0 = if StartAtInput then U else 0;
        end when;
        limiter.u = U - u0;
        Y = u0 + limiter.y;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -35}, {-60, -35}, {-60, 35}, {30, 35}, {30, -35}, {80, -35}}, color = {160, 160, 164}), Line(points = {{-80, -35}, {-60, -35}, {-15, 35}, {30, 35}, {75, -35}, {80, -35}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-40, 20}, {40, -8}}, textString = DynamicSelect("", String(Y, significantDigits = 4)), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end SetpointRamp;

      model LookupTable1D "Characteristic curve: Y from U by a table, the values Table over the rising points X; between two points linear, in steps or the nearer point's (Interpolation), beyond the ends the end's value or the end segment's line on (Extrapolation)"
        parameter Real X[:] = {0, 50, 100} "Points of U, rising";
        parameter Real Table[size(X, 1)] = {0, 50, 100} "Y at each point";
        parameter TableInterpolation Interpolation = TableInterpolation.Linear "Between two points: linear, the point before (steps) or the nearer point";
        parameter TableExtrapolation Extrapolation = TableExtrapolation.Hold "Beyond the ends: the end's value, or the end segment's line on";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The table's value at U" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      equation
        assert(Fabelica.Internal.rising(X), "LookupTable1D: its points X must rise (a point twice is a step)");
        Y = Fabelica.Internal.interpolate(X, Table, U, Interpolation, Extrapolation);
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {-80, 44}}, color = {63, 63, 70}), Polygon(points = {{-80, 52}, {-84, 42}, {-76, 42}, {-80, 52}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {72, -45}}, color = {63, 63, 70}), Polygon(points = {{80, -45}, {70, -41}, {70, -49}, {80, -45}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = DynamicSelect({{-70, -40}, {0, 15}, {70, 40}}, {{-70 + 140*(X[i] - X[1])/max(X[size(X, 1)] - X[1], 1e-9), -40 + 80*(Table[i] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X, 1)}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, true)), Ellipse(extent = DynamicSelect({{-5, 20}, {5, 10}}, {{-70 + 140*(min(max(U, X[1]), X[size(X, 1)]) - X[1])/max(X[size(X, 1)] - X[1], 1e-9) - 5, -40 + 80*(min(max(Y, min(Table)), max(Table)) - min(Table))/max(max(Table) - min(Table), 1e-9) + 5}, {-70 + 140*(min(max(U, X[1]), X[size(X, 1)]) - X[1])/max(X[size(X, 1)] - X[1], 1e-9) + 5, -40 + 80*(min(max(Y, min(Table)), max(Table)) - min(Table))/max(max(Table) - min(Table), 1e-9) - 5}}), lineColor = {71, 92, 167}, fillColor = {71, 92, 167}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LookupTable1D;

      model LookupTable2D "Characteristic map: Y from U1 and U2 by a table, the values Table over the rising points X1 (its rows) and X2 (its columns), bilinear in between; beyond the edges the edge's value or the edge cell's surface on (Extrapolation)"
        parameter Real X1[:] = {0, 100} "Points of U1, rising: the table's rows";
        parameter Real X2[:] = {0, 100} "Points of U2, rising: the table's columns";
        parameter Real Table[size(X1, 1), size(X2, 1)] = [0, 50; 50, 100] "Y at each pair of points";
        parameter TableExtrapolation Extrapolation = TableExtrapolation.Hold "Beyond the edges: the edge's value, or the edge cell's surface on";
        Interfaces.RealInput U1 "First input: along the table's rows" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput U2 "Second input: along the table's columns" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealOutput Y "The table's value at U1 and U2" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      equation
        assert(Fabelica.Internal.rising(X1) and Fabelica.Internal.rising(X2), "LookupTable2D: its points X1 and X2 must rise");
        Y = Fabelica.Internal.interpolate2(X1, X2, Table, U1, U2, Extrapolation);
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {-80, 44}}, color = {63, 63, 70}), Polygon(points = {{-80, 52}, {-84, 42}, {-76, 42}, {-80, 52}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {72, -45}}, color = {63, 63, 70}), Polygon(points = {{80, -45}, {70, -41}, {70, -49}, {80, -45}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = DynamicSelect({{-70, -40}, {70, 0}}, {{-70 + 140*(X1[i] - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9), -40 + 80*(Table[i, 1] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X1, 1)}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, true)), Line(points = DynamicSelect({{-70, -20}, {70, 20}}, {{-70 + 140*(X1[i] - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9), -40 + 80*(Table[i, integer((size(X2, 1) + 1)/2)] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X1, 1)}), color = {63, 63, 70}, thickness = 0.5), Line(points = DynamicSelect({{-70, 0}, {70, 40}}, {{-70 + 140*(X1[i] - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9), -40 + 80*(Table[i, size(X2, 1)] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X1, 1)}), color = {63, 63, 70}, thickness = 0.5), Ellipse(extent = DynamicSelect({{-5, 15}, {5, 5}}, {{-70 + 140*(min(max(U1, X1[1]), X1[size(X1, 1)]) - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9) - 5, -40 + 80*(min(max(Y, min(Table)), max(Table)) - min(Table))/max(max(Table) - min(Table), 1e-9) + 5}, {-70 + 140*(min(max(U1, X1[1]), X1[size(X1, 1)]) - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9) + 5, -40 + 80*(min(max(Y, min(Table)), max(Table)) - min(Table))/max(max(Table) - min(Table), 1e-9) - 5}}), lineColor = {71, 92, 167}, fillColor = {71, 92, 167}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LookupTable2D;
    end Control;

    package Logic "Interlocks and sequences: limit switch, latch, on and off delay, two-out-of-three voter, edge detector, step chain; Boolean signals in and out; an alarm's priority"
      type AlarmPriority = enumeration(None "None: no alarm, a state in greys", Urgent "1 Urgent: a protective function, a trip", High "2 High", Medium "3 Medium", Low "4 Low") "An alarm's priority (ISA-18.2): its color and number on the symbol, from the palette (ISA-101)";

      model LimitSwitch "Limit switch: Above as U rises above UpperLimit, Below as it falls below LowerLimit; each switches back only once U is Hysteresis inside its limit again. The alarm or trip switch on any signal: a high temperature, a low level; with a Priority its lamps light in that alarm's color, with its number. UseUpperLimit and UseLowerLimit decide its equations (a side switched off has none): set them before a run"
        parameter Real UpperLimit = 90.0 "Above switches on above it, in the unit of U";
        parameter Real LowerLimit = 10.0 "Below switches on below it, in the unit of U";
        parameter Real Hysteresis = 1.0 "An output switches back once U is this far inside its limit, in the unit of U; above 0 (a switch without one chatters)";
        parameter Boolean UseUpperLimit = true "Switch Above at UpperLimit (false: Above stays 0); set before a run";
        parameter Boolean UseLowerLimit = true "Switch Below at LowerLimit (false: Below stays 0); set before a run";
        parameter AlarmPriority Priority = AlarmPriority.None "Its alarm's priority while Above or Below is on (ISA-18.2: 1 Urgent, a protective function, a trip; 2 High; 3 Medium; 4 Low): its lamp in the palette's alarm color with its number; None, no alarm";
        Interfaces.RealInput U "The signal watched" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Above "1 above UpperLimit, until U is below UpperLimit - Hysteresis" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Below "1 below LowerLimit, until U is above LowerLimit + Hysteresis" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      equation
        assert(Hysteresis > 0, "LimitSwitch: its Hysteresis must be above 0 (a switch without one chatters)");
        // (latches on their last values: within the hysteresis as they were; a side switched off
        // without its relations, so it makes no events)
        Above = if UseUpperLimit then (if U > UpperLimit then true elseif U < UpperLimit - Hysteresis then false else pre(Above)) else false;
        Below = if UseLowerLimit then (if U < LowerLimit then true elseif U > LowerLimit + Hysteresis then false else pre(Below)) else false;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, 0}, {-79.6, 10.9}, {-74.2, 21}, {-68.8, 29.7}, {-63.3, 36.4}, {-57.9, 40.6}, {-52.5, 42}, {-47.1, 40.6}, {-41.7, 36.4}, {-36.2, 29.7}, {-30.8, 21}, {-25.4, 10.9}, {-20, 0}, {-14.6, -10.9}, {-9.2, -21}, {-3.8, -29.7}, {1.7, -36.4}, {7.1, -40.6}, {12.5, -42}, {17.9, -40.6}, {23.3, -36.4}, {28.8, -29.7}, {34.2, -21}, {39.6, -10.9}, {45, 0}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-90, 25}, {50, 25}}, color = {63, 63, 70}, pattern = LinePattern.Dash, visible = DynamicSelect(true, UseUpperLimit)), Line(points = {{-90, -25}, {50, -25}}, color = {63, 63, 70}, pattern = LinePattern.Dash, visible = DynamicSelect(true, UseLowerLimit)), Rectangle(extent = {{62, 50}, {88, 30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {226, 31, 40} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {236, 134, 41} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {245, 225, 27} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {145, 106, 173} elseif Above then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{62, 50}, {88, 30}}, textString = DynamicSelect("", if Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then "1" elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.High then "2" elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then "3" elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then "4" elseif Above then "" else ""), textColor = DynamicSelect({255, 255, 255}, if Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {255, 255, 255} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {255, 255, 255} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {63, 63, 63} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {255, 255, 255} elseif Above then {255, 255, 255} else {255, 255, 255})), Rectangle(extent = {{62, -30}, {88, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {226, 31, 40} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {236, 134, 41} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {245, 225, 27} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {145, 106, 173} elseif Below then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{62, -30}, {88, -50}}, textString = DynamicSelect("", if Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then "1" elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.High then "2" elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then "3" elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then "4" elseif Below then "" else ""), textColor = DynamicSelect({255, 255, 255}, if Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {255, 255, 255} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {255, 255, 255} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {63, 63, 63} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {255, 255, 255} elseif Below then {255, 255, 255} else {255, 255, 255})), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LimitSwitch;

      model Latch "Latch: Set sets Q, Reset resets it, neither leaves it as it is. Both at once: with ResetPriority Reset wins (a run latch: stop before start), else Set (a trip latch whose Set is the trip). Q starts at InitialState"
        parameter Boolean ResetPriority = true "Set and Reset at once: true, Reset wins (Q 0); false, Set wins (Q 1)";
        parameter Boolean InitialState = false "Q at the start, until Set or Reset";
        Interfaces.BooleanInput Set "1: Q becomes 1" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.BooleanInput Reset "1: Q becomes 0" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanOutput Q(start = InitialState, fixed = true) "The state held" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      equation
        Q = if ResetPriority then (if Reset then false elseif Set then true else pre(Q)) else (if Set then true elseif Reset then false else pre(Q));
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-92, 56}, {-30, 24}}, textString = DynamicSelect("S", if ResetPriority then "S" else "S1"), visible = DynamicSelect(true, true)), Text(extent = {{-92, -24}, {-30, -56}}, textString = DynamicSelect("R1", if ResetPriority then "R1" else "R"), visible = DynamicSelect(true, true)), Text(extent = {{40, 16}, {92, -16}}, textString = "Q"), Rectangle(extent = {{-18, 18}, {18, -18}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Latch;

      model OnDelay "On delay: Y follows U's rise once U has stayed 1 for T, its fall at once; a pulse shorter than T passes nothing. Remaining: the time left until Y follows"
        parameter Real T(unit = "s") = 5.0 "Delay time";
        Interfaces.BooleanInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Y "The input, delayed" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.RealOutput Remaining(unit = "s") "Time left until Y follows U, in s (0 while it does)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      protected
        discrete Real rose(unit = "s", start = 0, fixed = true) "When U last rose (1 from the start: the start)";
      equation
        when U then
          rose = time;
        end when;
        // (pre(U): not at U's rise itself, where the rise before may still stand for rose: a pulse
        // shorter than T would pass)
        Y = U and pre(U) and time >= rose + T;
        Remaining = if U and not Y then max(0, rose + T - time) else 0;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, 10}, {-70, 10}, {-70, 40}, {10, 40}, {10, 10}, {40, 10}}, color = {160, 160, 164}, thickness = 0.5), Line(points = {{-85, -45}, {-40, -45}, {-40, -15}, {10, -15}, {10, -45}, {40, -45}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{42, 48}, {68.2, 18}}, textString = DynamicSelect("", String(T, significantDigits = 3)), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right, visible = DynamicSelect(true, true)), Text(extent = {{71.8, 48}, {98, 18}}, textString = DynamicSelect("", "s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left, visible = DynamicSelect(true, true)), Rectangle(extent = {{62, 10}, {88, -10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Y then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end OnDelay;

      model OffDelay "Off delay: Y follows U's rise at once, its fall once U has stayed 0 for T (a fan or a stirrer running on); a gap shorter than T passes nothing. Remaining: the time left until Y follows"
        parameter Real T(unit = "s") = 5.0 "Delay time";
        Interfaces.BooleanInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Y "The input, delayed" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.RealOutput Remaining(unit = "s") "Time left until Y follows U, in s (0 while it does)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      protected
        discrete Real fell(unit = "s", start = -1e10, fixed = true) "When U last fell (0 from the start: long before it)";
      equation
        when not U then
          fell = time;
        end when;
        // (pre(U): still 1 at U's fall itself, where the fall before may still stand for fell)
        Y = U or pre(U) or time < fell + T;
        Remaining = if Y and not U then max(0, fell + T - time) else 0;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, 10}, {-70, 10}, {-70, 40}, {-10, 40}, {-10, 10}, {40, 10}}, color = {160, 160, 164}, thickness = 0.5), Line(points = {{-85, -45}, {-70, -45}, {-70, -15}, {20, -15}, {20, -45}, {40, -45}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{42, 48}, {68.2, 18}}, textString = DynamicSelect("", String(T, significantDigits = 3)), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right, visible = DynamicSelect(true, true)), Text(extent = {{71.8, 48}, {98, 18}}, textString = DynamicSelect("", "s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left, visible = DynamicSelect(true, true)), Rectangle(extent = {{62, 10}, {88, -10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Y then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end OffDelay;

      model Voter2oo3 "Two-out-of-three voter: Y while at least two of the channels U1, U2, U3 are 1 (one channel alone, failed or spurious, neither trips nor stops a trip); Discrepancy while they do not all agree"
        Interfaces.BooleanInput U1 "First channel" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.BooleanInput U2 "Second channel" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanInput U3 "Third channel" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanOutput Y "1 while two or three of the channels are 1" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Discrepancy "1 while the channels do not all agree" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      equation
        Y = U1 and U2 or U1 and U3 or U2 and U3;
        Discrepancy = (U1 or U2 or U3) and not (U1 and U2 and U3);
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-90, 50}, {-70, 30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if U1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-90, 10}, {-70, -10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if U2 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-90, -30}, {-70, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if U3 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-70, 40}, {-28, 12}}, color = {63, 63, 70}), Line(points = {{-70, 0}, {-28, 0}}, color = {63, 63, 70}), Line(points = {{-70, -40}, {-28, -12}}, color = {63, 63, 70}), Text(extent = {{-28, 20}, {54, -20}}, textString = "2oo3"), Rectangle(extent = {{62, 50}, {88, 30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Y then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{62, -30}, {88, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Discrepancy then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{62, -30}, {88, -50}}, textString = "≠"), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Voter2oo3;

      model EdgeDetector "Edge detector: a pulse of Width at Rising as U rises, at Falling as it falls (a pulse drive's start and stop from a step's or a switch's level); a U of 1 at the start is a rise there (as in a PLC's first cycle), a U of 0 no fall"
        parameter Real Width(unit = "s") = 1.0 "Length of a pulse: long enough for a pulse drive to see it and for a solver step";
        Interfaces.BooleanInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Rising "1 for Width from each rise of U" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Falling "1 for Width from each fall of U" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      protected
        discrete Real rose(unit = "s", start = -1e10, fixed = true) "When U last rose (none yet: long before the start)";
        discrete Real fell(unit = "s", start = -1e10, fixed = true) "When U last fell (none yet: long before the start)";
      equation
        // (a U of 1 at the start: a rise, whatever its value before it)
        when {initial() and U, U} then
          rose = time;
        end when;
        when not U then
          fell = time;
        end when;
        Rising = time < rose + Width;
        Falling = time < fell + Width;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, -30}, {-45, -30}, {-45, 30}, {25, 30}, {25, -30}, {50, -30}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{-45, 14}, {-52, -4}, {-38, -4}, {-45, 14}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Polygon(points = {{25, -14}, {18, 4}, {32, 4}, {25, -14}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = {{62, 50}, {88, 30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Rising then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{62, -30}, {88, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Falling then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end EdgeDetector;

      model StepChain "Step chain: a sequence of N steps. Start's rising edge enters step 1 from idle (or done); step i + 1 is entered when step i is active and Transition[i] holds, and from the last step, its transition holding, the chain is done; Reset goes back to idle (step 0) and holds it there. A Start of 1 at the start starts it there. Active and Done follow the chain one event iteration later, so a transition may read its own step (a step's time: an OnDelay on its Active). A step whose transition already holds as it is entered is passed in the same instant: its Active is 1 for that instant's event iteration alone, never in a recorded value, but what reacts to its edges (an EdgeDetector, a Latch) sees a rise and a fall"
        parameter Integer N = 5 "Number of steps";
        Interfaces.BooleanInput Start "Rising edge (or 1 at the start): from idle or done to step 1" annotation(Placement(transformation(extent = {{-120, 70}, {-100, 90}})));
        Interfaces.BooleanInput Reset "1: back to idle (step 0), and held there" annotation(Placement(transformation(extent = {{-120, -90}, {-100, -70}})));
        Interfaces.BooleanInput Transition[N] "Transition[i]: on from step i to step i + 1 (from the last: done)" annotation(Placement(transformation(extent = {{-120, 60}, {-100, -60}})));
        Interfaces.IntegerOutput Step(start = 0) "The active step 1..N; 0: idle" annotation(Placement(transformation(extent = {{100, 70}, {120, 90}})));
        Interfaces.BooleanOutput Active[N](each start = false) "Active[i]: step i is active" annotation(Placement(transformation(extent = {{100, 60}, {120, -60}})));
        Interfaces.BooleanOutput Done(start = false) "1 once the last step's transition has held, until the next start or Reset" annotation(Placement(transformation(extent = {{100, -90}, {120, -70}})));
      protected
        Boolean go = initial() and Start or edge(Start) "A start: Start's rise, or Start 1 at the start";
        Boolean next[N](each start = false, each fixed = true) "Each step's state as this event iteration leaves it: Active one iteration later, so that a transition may read its own step";
        Boolean nextDone(start = false, fixed = true) "Done, as this event iteration leaves it";
        Boolean idle = sum(if pre(next[i]) then 1 else 0 for i in 1:N) == 0 "No step active";
      equation
        // (each step a latch on its last value: entered when the step before it is active and its
        // transition holds, left when its own holds; in one instant through as many as hold)
        next[1] = not Reset and (idle and go or pre(next[1]) and not Transition[1]);
        for i in 2:N loop
          next[i] = not Reset and (pre(next[i - 1]) and Transition[i - 1] or pre(next[i]) and not Transition[i]);
        end for;
        nextDone = not Reset and (pre(next[N]) and Transition[N] or pre(nextDone) and not go);
        Active = pre(next);
        Done = pre(nextDone);
        Step = sum(if Active[i] then i else 0 for i in 1:N);
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 100}, {100, -100}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{0, 58}, {0, -58}}, color = {63, 63, 70}), Line(points = DynamicSelect({{-15, 36}, {15, 36}}, {{-15, 60 - 120*1/N}, {15, 60 - 120*1/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, N > 1)), Line(points = DynamicSelect({{-15, 12}, {15, 12}}, {{-15, 60 - 120*2/N}, {15, 60 - 120*2/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, N > 2)), Line(points = DynamicSelect({{-15, -12}, {15, -12}}, {{-15, 60 - 120*3/N}, {15, 60 - 120*3/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, N > 3)), Line(points = DynamicSelect({{-15, -36}, {15, -36}}, {{-15, 60 - 120*4/N}, {15, 60 - 120*4/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, N > 4)), Line(points = DynamicSelect({{-15, -60}, {15, -60}}, {{-15, 60 - 120*5/N}, {15, 60 - 120*5/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 5)), Line(points = DynamicSelect({{-15, -84}, {15, -84}}, {{-15, 60 - 120*6/N}, {15, 60 - 120*6/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 6)), Line(points = DynamicSelect({{-15, -108}, {15, -108}}, {{-15, 60 - 120*7/N}, {15, 60 - 120*7/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 7)), Line(points = DynamicSelect({{-15, -132}, {15, -132}}, {{-15, 60 - 120*8/N}, {15, 60 - 120*8/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 8)), Line(points = DynamicSelect({{-15, -156}, {15, -156}}, {{-15, 60 - 120*9/N}, {15, 60 - 120*9/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 9)), Rectangle(extent = DynamicSelect({{-40, 56.4}, {40, 39.6}}, {{-40, 60 - 120*(1 - 0.5)/N + 42/N}, {40, 60 - 120*(1 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 1)), Rectangle(extent = DynamicSelect({{-40, 32.4}, {40, 15.6}}, {{-40, 60 - 120*(2 - 0.5)/N + 42/N}, {40, 60 - 120*(2 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 2 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 2)), Rectangle(extent = DynamicSelect({{-40, 8.4}, {40, -8.4}}, {{-40, 60 - 120*(3 - 0.5)/N + 42/N}, {40, 60 - 120*(3 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 3 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 3)), Rectangle(extent = DynamicSelect({{-40, -15.6}, {40, -32.4}}, {{-40, 60 - 120*(4 - 0.5)/N + 42/N}, {40, 60 - 120*(4 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 4 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 4)), Rectangle(extent = DynamicSelect({{-40, -39.6}, {40, -56.4}}, {{-40, 60 - 120*(5 - 0.5)/N + 42/N}, {40, 60 - 120*(5 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 5 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 5)), Rectangle(extent = DynamicSelect({{-40, -63.6}, {40, -80.4}}, {{-40, 60 - 120*(6 - 0.5)/N + 42/N}, {40, 60 - 120*(6 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 6 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 6)), Rectangle(extent = DynamicSelect({{-40, -87.6}, {40, -104.4}}, {{-40, 60 - 120*(7 - 0.5)/N + 42/N}, {40, 60 - 120*(7 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 7 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 7)), Rectangle(extent = DynamicSelect({{-40, -111.6}, {40, -128.4}}, {{-40, 60 - 120*(8 - 0.5)/N + 42/N}, {40, 60 - 120*(8 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 8 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 8)), Rectangle(extent = DynamicSelect({{-40, -135.6}, {40, -152.4}}, {{-40, 60 - 120*(9 - 0.5)/N + 42/N}, {40, 60 - 120*(9 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 9 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 9)), Rectangle(extent = DynamicSelect({{-40, -159.6}, {40, -176.4}}, {{-40, 60 - 120*(10 - 0.5)/N + 42/N}, {40, 60 - 120*(10 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 10 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 10)), Text(extent = {{-90, -66}, {90, -94}}, textString = DynamicSelect("", if Done then "done" elseif Step > 0 then "step " + String(Step) else "idle"), textColor = {71, 92, 167}), Text(extent = {{-150, 134}, {150, 104}}, textString = "%name")}));
      end StepChain;
    end Logic;

    package Sequence "Sequences drawn as steps and transitions: alternative branches (a step with transitions out at several ports, the first of most priority), parallel branches (a transition into several steps) and their joins (a transition out of several). Run as a PLC's cycle runs them, each block every Ts, a transition a cycle at most per step; simulated and exported as C and Structured Text alike. A step's Active is the step as the cycle starts, so a condition may read any step. A recipe's ServiceStep calls a procedure of a PEA (MTP) in the POL's place, its chain exported as BatchML. A SuperStep is a part of a sequence one level deeper, which a transition may abort as a whole"
      connector StepOut "A step's port to a transition that leaves it: its Active and Grant to it, the transition's Want and Fire from it"
        output Boolean Active "The step is active, as the cycle starts";
        output Boolean Grant "The step lets this transition fire: of its transitions that want to, the first by port";
        input Boolean Want "The transition wants to fire: its steps active, its wait over, its condition holding";
        input Boolean Fire "The transition fires: the step is left";
        annotation(Icon(graphics = {Polygon(points = {{-80, 80}, {80, 0}, {-80, -80}, {-80, 80}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid)}));
      end StepOut;
      connector StepIn "A step's port from a transition that enters it"
        input Boolean Fire "The transition fires: the step is entered";
        annotation(Icon(graphics = {Polygon(points = {{-80, 80}, {80, 0}, {-80, -80}, {-80, 80}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
      end StepIn;
      connector TransitionIn "A transition's port from a step it leaves: to the step's outPort[i]"
        input Boolean Active;
        input Boolean Grant;
        output Boolean Want;
        output Boolean Fire;
        annotation(Icon(graphics = {Polygon(points = {{-80, 80}, {80, 0}, {-80, -80}, {-80, 80}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
      end TransitionIn;
      connector TransitionOut "A transition's port to a step it enters: to the step's inPort[i]"
        output Boolean Fire;
        annotation(Icon(graphics = {Polygon(points = {{-80, 80}, {80, 0}, {-80, -80}, {-80, 80}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid)}));
      end TransitionOut;

      package Internal "What the steps and transitions are made of"
        function anyTrue "Whether any of u is true"
          input Boolean u[:];
          output Boolean y;
        algorithm
          y := false;
          for i in 1:size(u, 1) loop
            y := y or u[i];
          end for;
        end anyTrue;

        function allTrue "Whether all of u are true"
          input Boolean u[:];
          output Boolean y;
        algorithm
          y := true;
          for i in 1:size(u, 1) loop
            y := y and u[i];
          end for;
        end allTrue;

        function firstTrue "u's first true element alone: the transition of most priority that wants to fire"
          input Boolean u[:];
          output Boolean y[size(u, 1)];
        protected
          Boolean seen;
        algorithm
          seen := false;
          for i in 1:size(u, 1) loop
            y[i] := u[i] and not seen;
            seen := seen or u[i];
          end for;
        end firstTrue;
      end Internal;

      model InitialStep "The first step of a sequence: active at the start: entered when one of its transitions in (inPort[1..nIn]) fires, left when one of its transitions out (outPort[1..nOut]) does, the first port the one of most priority. Active is the step as each cycle starts: from the cycle after the transition that enters it. nIn = 0: a step that none enters (a sequence's first); nOut = 0: an end step, left by none"
        parameter Integer nIn = 1 "Transitions that enter it: inPort[1..nIn]; 0, none (set before a run)" annotation(Evaluate = true);
        parameter Integer nOut = 1 "Transitions that leave it: outPort[1..nOut], outPort[1] the one of most priority; 0, none: an end step (set before a run)" annotation(Evaluate = true);
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
        input Boolean Reset = false "Left at once, none of its transitions let fire: in a SuperStep, Reset = Abort, its abort" annotation(Dialog(group = "Superstate"));
        StepIn inPort[nIn] "From the transitions that enter it" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));
        StepOut outPort[nOut] "To the transitions that leave it, outPort[1] the one of most priority" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));
        Interfaces.BooleanOutput Active(start = true, fixed = true) "The step is active, as the cycle starts" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      protected
        discrete Boolean x(start = true, fixed = true) "Active, as this cycle leaves it";
        discrete Boolean entered(start = false, fixed = true) "A transition into it fires this cycle";
        discrete Boolean left(start = false, fixed = true) "A transition out of it fires this cycle";
        discrete Boolean g[max(nOut, 1)](each start = false, each fixed = true) "Which of its transitions it lets fire this cycle";
      equation
        when sample(0, Ts) then
          Active = pre(x);
          if nOut == 1 then
            g = {outPort[1].Want and not Reset};
            left = outPort[1].Fire;
          elseif nOut > 1 then
            g = Internal.firstTrue(outPort.Want and fill(not Reset, nOut));
            left = Internal.anyTrue(outPort.Fire);
          else
            g = {false};
            left = false;
          end if;
          if nIn == 1 then
            entered = inPort[1].Fire;
          elseif nIn > 1 then
            entered = Internal.anyTrue(inPort.Fire);
          else
            entered = false;
          end if;
          x = Active and not left and not Reset or entered;
        end when;
        for i in 1:nOut loop
          outPort[i].Active = Active;
          outPort[i].Grant = g[i];
        end for;
        annotation(Icon(graphics = {Rectangle(extent = {{-60, 60}, {60, -60}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Active then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-50, 50}, {50, -50}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.None), Line(points = {{-100, 0}, {-60, 0}}, color = {63, 63, 70}, visible = DynamicSelect(true, nIn > 0)), Line(points = {{60, 0}, {100, 0}}, color = {63, 63, 70}, visible = DynamicSelect(true, nOut > 0)), Line(points = {{-100, 40}, {-100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nIn > 1)), Line(points = {{100, 40}, {100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nOut > 1)), Text(extent = {{-150, 115}, {150, 85}}, textString = "%name")}));
      end InitialStep;

      model Step "A step of a sequence: entered when one of its transitions in (inPort[1..nIn]) fires, left when one of its transitions out (outPort[1..nOut]) does, the first port the one of most priority. Active is the step as each cycle starts: from the cycle after the transition that enters it. nIn = 0: a step that none enters (a sequence's first); nOut = 0: an end step, left by none"
        parameter Integer nIn = 1 "Transitions that enter it: inPort[1..nIn]; 0, none (set before a run)" annotation(Evaluate = true);
        parameter Integer nOut = 1 "Transitions that leave it: outPort[1..nOut], outPort[1] the one of most priority; 0, none: an end step (set before a run)" annotation(Evaluate = true);
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
        input Boolean Reset = false "Left at once, none of its transitions let fire: in a SuperStep, Reset = Abort, its abort" annotation(Dialog(group = "Superstate"));
        StepIn inPort[nIn] "From the transitions that enter it" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));
        StepOut outPort[nOut] "To the transitions that leave it, outPort[1] the one of most priority" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));
        Interfaces.BooleanOutput Active(start = false, fixed = true) "The step is active, as the cycle starts" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      protected
        discrete Boolean x(start = false, fixed = true) "Active, as this cycle leaves it";
        discrete Boolean entered(start = false, fixed = true) "A transition into it fires this cycle";
        discrete Boolean left(start = false, fixed = true) "A transition out of it fires this cycle";
        discrete Boolean g[max(nOut, 1)](each start = false, each fixed = true) "Which of its transitions it lets fire this cycle";
      equation
        when sample(0, Ts) then
          Active = pre(x);
          if nOut == 1 then
            g = {outPort[1].Want and not Reset};
            left = outPort[1].Fire;
          elseif nOut > 1 then
            g = Internal.firstTrue(outPort.Want and fill(not Reset, nOut));
            left = Internal.anyTrue(outPort.Fire);
          else
            g = {false};
            left = false;
          end if;
          if nIn == 1 then
            entered = inPort[1].Fire;
          elseif nIn > 1 then
            entered = Internal.anyTrue(inPort.Fire);
          else
            entered = false;
          end if;
          x = Active and not left and not Reset or entered;
        end when;
        for i in 1:nOut loop
          outPort[i].Active = Active;
          outPort[i].Grant = g[i];
        end for;
        annotation(Icon(graphics = {Rectangle(extent = {{-60, 60}, {60, -60}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Active then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-60, 0}}, color = {63, 63, 70}, visible = DynamicSelect(true, nIn > 0)), Line(points = {{60, 0}, {100, 0}}, color = {63, 63, 70}, visible = DynamicSelect(true, nOut > 0)), Line(points = {{-100, 40}, {-100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nIn > 1)), Line(points = {{100, 40}, {100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nOut > 1)), Text(extent = {{-150, 115}, {150, 85}}, textString = "%name")}));
      end Step;

      model ServiceStep "A recipe's step: while active, it calls the procedure of a PEA its Service is connected to (a Procedure's Call[i]) in the POL's place, its Values (TargetLevel = 1.2) the procedure's parameters' by their names, written and applied as it is entered; Done once the service has completed (the service is reset once it is left). Further a step of a sequence: entered when one of its transitions in (inPort[1..nIn]) fires, left when one of its transitions out (outPort[1..nOut]) does, the first port the one of most priority. Active is the step as each cycle starts: from the cycle after the transition that enters it. nIn = 0: a step that none enters (a sequence's first); nOut = 0: an end step, left by none"
        parameter String Values = "" "Its procedure's parameters' values, by their names: TargetLevel = 1.2, Slow = 0.8" annotation(Dialog(group = "Recipe"));
        Fabelica.Automation.MTP.CallPort Service "To the procedure it calls: a Procedure's Call[i]" annotation(Placement(transformation(extent = {{-10, 100}, {10, 120}})));
        output Boolean Done(start = false, fixed = true) "Its service has completed the procedure (while it is active)";
        parameter Integer nIn = 1 "Transitions that enter it: inPort[1..nIn]; 0, none (set before a run)" annotation(Evaluate = true);
        parameter Integer nOut = 1 "Transitions that leave it: outPort[1..nOut], outPort[1] the one of most priority; 0, none: an end step (set before a run)" annotation(Evaluate = true);
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
        input Boolean Reset = false "Left at once, none of its transitions let fire: in a SuperStep, Reset = Abort, its abort" annotation(Dialog(group = "Superstate"));
        StepIn inPort[nIn] "From the transitions that enter it" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));
        StepOut outPort[nOut] "To the transitions that leave it, outPort[1] the one of most priority" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));
        Interfaces.BooleanOutput Active(start = false, fixed = true) "The step is active, as the cycle starts" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      protected
        discrete Boolean x(start = false, fixed = true) "Active, as this cycle leaves it";
        discrete Boolean entered(start = false, fixed = true) "A transition into it fires this cycle";
        discrete Boolean left(start = false, fixed = true) "A transition out of it fires this cycle";
        discrete Boolean g[max(nOut, 1)](each start = false, each fixed = true) "Which of its transitions it lets fire this cycle";
      equation
        when sample(0, Ts) then
          Active = pre(x);
          if nOut == 1 then
            g = {outPort[1].Want and not Reset};
            left = outPort[1].Fire;
          elseif nOut > 1 then
            g = Internal.firstTrue(outPort.Want and fill(not Reset, nOut));
            left = Internal.anyTrue(outPort.Fire);
          else
            g = {false};
            left = false;
          end if;
          if nIn == 1 then
            entered = inPort[1].Fire;
          elseif nIn > 1 then
            entered = Internal.anyTrue(inPort.Fire);
          else
            entered = false;
          end if;
          x = Active and not left and not Reset or entered;
          Done = Active and Service.State == Fabelica.Automation.MTP.Types.Completed;
        end when;
        for i in 1:nOut loop
          outPort[i].Active = Active;
          outPort[i].Grant = g[i];
        end for;
        Service.Present = true;
        Service.Request = Active;
        annotation(Icon(graphics = {Rectangle(extent = {{-60, 60}, {60, -60}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Active then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{0, 60}, {0, 100}}, color = {91, 33, 182}), Text(extent = {{-56, 40}, {56, -40}}, textString = "S", textColor = {91, 33, 182}), Text(extent = {{-150, -95}, {150, -125}}, textString = "%Values", visible = DynamicSelect(true, Values <> "")), Line(points = {{-100, 0}, {-60, 0}}, color = {63, 63, 70}, visible = DynamicSelect(true, nIn > 0)), Line(points = {{60, 0}, {100, 0}}, color = {63, 63, 70}, visible = DynamicSelect(true, nOut > 0)), Line(points = {{-100, 40}, {-100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nIn > 1)), Line(points = {{100, 40}, {100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nOut > 1)), Text(extent = {{-150, 115}, {150, 85}}, textString = "%name")}));
      end ServiceStep;

      partial model SuperStep "A superstate: a part of a sequence one level deeper, a class that extends this one (Create superstate on its steps and transitions). Outside it is a step: entered when one of its transitions in (inPort[1..nIn]) fires, left when one of its transitions out (outPort[1..nOut], from its end step) does, or aborted by a transition at abortPort[1..nAbort] (abortPort[1] of most priority), which may fire whichever of its steps is active and goes before all other transitions of them (nAbort = 0: none, aborted only with the superstate it is in). Inside, enter leads to its first step and its end step to leave; each of its steps, and a superstate inside it, has Reset = Abort, which leaves them all in the cycle it is aborted. Active: one of its steps is active, as the cycle starts. Aborted into itself, it enters its first step anew the cycle after: Active in that cycle, with none of its steps yet, and its aborts' waits (WaitTime) start anew. Left and entered again in one cycle, it stays active and their waits run on, as a step's transitions' do: a timeout for each pass needs a step between its way out and its way back in. Inside another superstate it has Reset = Abort too: aborted with that one"
        parameter Integer nIn = 1 "Transitions that enter it: inPort[1..nIn] (set before a run)" annotation(Evaluate = true);
        parameter Integer nOut = 1 "Transitions that leave it from its end step: outPort[1..nOut], outPort[1] the one of most priority; 0, none: left only by its abort, set in its class (extends SuperStep(nOut = 0)), whose end step then leads to no leave (set before a run)" annotation(Evaluate = true);
        parameter Integer nAbort = 1 "Transitions that abort it: abortPort[1..nAbort], abortPort[1] the one of most priority; 0, none: aborted only with the superstate it is in (set before a run)" annotation(Evaluate = true);
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
        input Boolean Reset = false "Aborted with the superstate it is in: there, Reset = Abort" annotation(Dialog(group = "Superstate"));
        StepIn inPort[nIn] "From the transitions that enter it" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));
        StepOut outPort[nOut] "To the transitions that leave it from its end step, outPort[1] the one of most priority" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));
        StepOut abortPort[nAbort] "To the transition that aborts it: it may fire whichever of its steps is active, and goes before every other" annotation(Placement(transformation(extent = {{100, -80}, {120, -60}})));
        Interfaces.BooleanOutput Active(start = false, fixed = true) "One of its steps is active, as the cycle starts (or, aborted into itself, the first is entered anew)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        discrete Boolean Abort(start = false, fixed = true) "Aborted this cycle, by its abortPort or with the superstate it is in: each step inside is left (its Reset = Abort)";
      protected
        TransitionOut enter "To its first step's inPort: fires as it is entered";
        TransitionIn leave "From its end step's outPort: its transitions out (outPort) as that step's";
        discrete Boolean x(start = false, fixed = true) "Active, as this cycle leaves it";
        discrete Boolean entered(start = false, fixed = true) "A transition into it fires this cycle";
        discrete Boolean ga[max(nAbort, 1)](each start = false, each fixed = true) "Which of its aborts may fire: before every other transition, unless the superstate it is in is aborted";
        discrete Boolean again(start = false, fixed = true) "Entered in the cycle it is aborted: its first step entered the cycle after";
        discrete Boolean anew(start = false, fixed = true) "Aborted into itself the cycle before: its first step entered anew this cycle, its aborts' waits from 0";
        discrete Boolean gOut[max(nOut, 1)](each start = false, each fixed = true) "Which of its transitions out its end step lets fire";
      equation
        when sample(0, Ts) then
          Active = pre(x);
          if nAbort == 1 then
            ga = {abortPort[1].Want and not Reset};
            Abort = abortPort[1].Fire or Reset;
          elseif nAbort > 1 then
            ga = Internal.firstTrue(abortPort.Want and fill(not Reset, nAbort));
            Abort = Internal.anyTrue(abortPort.Fire) or Reset;
          else
            ga = {false};
            Abort = Reset;
          end if;
          if nIn == 1 then
            entered = inPort[1].Fire;
          elseif nIn > 1 then
            entered = Internal.anyTrue(inPort.Fire);
          else
            entered = false;
          end if;
          x = Active and not (leave.Fire or Abort) or entered;
          again = entered and Abort;
          anew = pre(again);
          // (its transitions out: the first that wants, as a step's)
          if nOut > 1 then
            gOut = Internal.firstTrue(outPort.Want);
          else
            gOut = {nOut == 1};
          end if;
        end when;
        // (entered in the cycle it is aborted, aborted into itself: its first step the cycle after, entered
        // anew, its transitions' waits from 0)
        if nIn == 1 then
          enter.Fire = (inPort[1].Fire or anew) and not Abort;
        elseif nIn > 1 then
          enter.Fire = (Internal.anyTrue(inPort.Fire) or anew) and not Abort;
        else
          enter.Fire = false;
        end if;
        if nOut == 1 then
          outPort[1].Active = leave.Active;
          outPort[1].Grant = leave.Grant;
          leave.Want = outPort[1].Want;
          leave.Fire = outPort[1].Fire;
        elseif nOut > 1 then
          for i in 1:nOut loop
            outPort[i].Active = leave.Active;
            outPort[i].Grant = leave.Grant and gOut[i];
          end for;
          leave.Want = Internal.anyTrue(outPort.Want);
          leave.Fire = Internal.anyTrue(outPort.Fire);
        else
          // (none leaves it: its end step's port none, what it would give false)
          leave.Want = false;
          leave.Fire = false;
          leave.Active = false;
          leave.Grant = false;
        end if;
        // (aborted into itself: its aborts' steps not active in the cycle it is entered anew, before its
        // first step is, their waits from 0; left and entered in one cycle, its first step active at once,
        // they run on as a step's transitions' do)
        for i in 1:nAbort loop
          abortPort[i].Active = Active and not anew;
          abortPort[i].Grant = ga[i];
        end for;
        annotation(Icon(graphics = {Rectangle(extent = {{-60, 60}, {60, -60}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Active then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-36, 46}, {36, 16}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.None), Line(points = {{0, 16}, {0, -16}}, color = {63, 63, 70}), Rectangle(extent = {{-36, -16}, {36, -46}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.None), Line(points = {{-100, 0}, {-60, 0}}, color = {63, 63, 70}, visible = DynamicSelect(true, nIn > 0)), Line(points = {{60, 0}, {100, 0}}, color = {63, 63, 70}, visible = DynamicSelect(true, nOut > 0)), Line(points = {{60, -50}, {80, -70}, {100, -70}}, color = {63, 63, 70}, pattern = LinePattern.Dash, visible = DynamicSelect(true, nAbort > 0)), Line(points = {{-100, 40}, {-100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nIn > 1)), Line(points = {{100, 40}, {100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nOut > 1)), Text(extent = {{-150, 115}, {150, 85}}, textString = "%name")}));
      end SuperStep;

      model Transition "A transition of a sequence, its condition an expression: it fires once all its steps (inPort[1..nIn], more than one: a join) are active, have been for WaitTime, its Condition holds and each of its steps lets it (of a step's transitions that want to, the one at its first port); it then leaves them and enters its steps out (outPort[1..nOut], more than one: parallel branches). One cycle each"
        parameter Integer nIn = 1 "Steps it leaves: inPort[1..nIn]; more than one, they join (set before a run)" annotation(Evaluate = true);
        parameter Integer nOut = 1 "Steps it enters: outPort[1..nOut]; more than one, parallel branches start (set before a run)" annotation(Evaluate = true);
        parameter Real WaitTime(unit = "s") = 0 "How long its steps must have been active before it may fire";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
        input Boolean Condition = true "It may fire while this holds: an expression of the diagram's signals" annotation(Dialog(group = "Fire condition"));
        TransitionIn inPort[nIn] "From the steps it leaves, each to a step's outPort[i]" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));
        TransitionOut outPort[nOut] "To the steps it enters, each to a step's inPort[i]" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));
        output Boolean Fire(start = false, fixed = true) "1 for the cycle it fires";
      protected
        parameter Integer NW = integer(ceil(WaitTime/Ts - 1e-6)) "WaitTime, in cycles";
        discrete Integer n(start = 0, fixed = true) "Cycles its steps have all been active, this one the first";
        discrete Boolean Want(start = false, fixed = true) "Its steps are active, its wait is over and its condition holds";
      equation
        when sample(0, Ts) then
          if nIn == 1 then
            n = if inPort[1].Active then pre(n) + 1 else 0;
            Fire = Want and inPort[1].Grant;
          else
            n = if Internal.allTrue(inPort.Active) then pre(n) + 1 else 0;
            Fire = Want and Internal.allTrue(inPort.Grant);
          end if;
          Want = Condition and n > NW;
        end when;
        for i in 1:nIn loop
          inPort[i].Want = Want;
          inPort[i].Fire = Fire;
        end for;
        for i in 1:nOut loop
          outPort[i].Fire = Fire;
        end for;
        annotation(Icon(graphics = {Line(points = {{-100, 0}, {100, 0}}, color = {63, 63, 70}), Rectangle(extent = {{-7, 50}, {7, -50}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, 40}, {-100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nIn > 1)), Line(points = {{-94, 40}, {-94, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nIn > 1)), Line(points = {{100, 40}, {100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nOut > 1)), Line(points = {{94, 40}, {94, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nOut > 1)), Text(extent = {{-150, -105}, {150, -135}}, textString = "%Condition", visible = DynamicSelect(true, not Condition)), Text(extent = {{-150, -105}, {150, -135}}, textString = "%WaitTime s", visible = DynamicSelect(false, WaitTime > 0 and Condition)), Text(extent = {{-150, 110}, {150, 80}}, textString = "%name")}));
      end Transition;

      model TransitionWithSignal "A transition of a sequence, its condition a signal: it fires once all its steps (inPort[1..nIn], more than one: a join) are active, have been for WaitTime, its Condition holds and each of its steps lets it (of a step's transitions that want to, the one at its first port); it then leaves them and enters its steps out (outPort[1..nOut], more than one: parallel branches). One cycle each"
        parameter Integer nIn = 1 "Steps it leaves: inPort[1..nIn]; more than one, they join (set before a run)" annotation(Evaluate = true);
        parameter Integer nOut = 1 "Steps it enters: outPort[1..nOut]; more than one, parallel branches start (set before a run)" annotation(Evaluate = true);
        parameter Real WaitTime(unit = "s") = 0 "How long its steps must have been active before it may fire";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
        Interfaces.BooleanInput Condition "It may fire while this is 1" annotation(Placement(transformation(origin = {0, -60}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        TransitionIn inPort[nIn] "From the steps it leaves, each to a step's outPort[i]" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));
        TransitionOut outPort[nOut] "To the steps it enters, each to a step's inPort[i]" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));
        output Boolean Fire(start = false, fixed = true) "1 for the cycle it fires";
      protected
        parameter Integer NW = integer(ceil(WaitTime/Ts - 1e-6)) "WaitTime, in cycles";
        discrete Integer n(start = 0, fixed = true) "Cycles its steps have all been active, this one the first";
        discrete Boolean Want(start = false, fixed = true) "Its steps are active, its wait is over and its condition holds";
      equation
        when sample(0, Ts) then
          if nIn == 1 then
            n = if inPort[1].Active then pre(n) + 1 else 0;
            Fire = Want and inPort[1].Grant;
          else
            n = if Internal.allTrue(inPort.Active) then pre(n) + 1 else 0;
            Fire = Want and Internal.allTrue(inPort.Grant);
          end if;
          Want = Condition and n > NW;
        end when;
        for i in 1:nIn loop
          inPort[i].Want = Want;
          inPort[i].Fire = Fire;
        end for;
        for i in 1:nOut loop
          outPort[i].Fire = Fire;
        end for;
        annotation(Icon(graphics = {Line(points = {{-100, 0}, {100, 0}}, color = {63, 63, 70}), Rectangle(extent = {{-7, 50}, {7, -50}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-100, 40}, {-100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nIn > 1)), Line(points = {{-94, 40}, {-94, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nIn > 1)), Line(points = {{100, 40}, {100, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nOut > 1)), Line(points = {{94, 40}, {94, -40}}, color = {63, 63, 70}, visible = DynamicSelect(false, nOut > 1)), Text(extent = {{0, -80}, {120, -110}}, textString = "%WaitTime s", visible = DynamicSelect(false, WaitTime > 0)), Text(extent = {{-150, 110}, {150, 80}}, textString = "%name")}));
      end TransitionWithSignal;
    end Sequence;

    package Instrumentation "The measurement as the PLC sees it: a sensor's lag, a 4-20 mA transmitter with NE 43's fault signals, noise, an ADC's steps; signal blocks between a measured value and a controller"
      type LagOrder = enumeration(First "One lag, T1", Second "Two lags in series, T1 and T2 (a sensor in a thermowell)") "A sensor's order";

      type ValueOnFault = enumeration(Hold "Its last good value", Low "RangeLow", High "RangeHigh") "What a transmitter's Y is while its current is faulty";

      model SensorLag "Sensor lag: Y follows U through one lag of T1 (Order First) or through two in series, T1 and T2 (Second: a sensor in a thermowell, the well's lag and the sensor's own); a step of U is 63 % through after T1 (First). At rest at the start: Y starts at U"
        parameter LagOrder Order = LagOrder.First "First: one lag, T1; Second: two in series, T1 and T2 (set before a run)";
        parameter Real T1(unit = "s") = 10.0 "Time constant of the first lag (in a thermowell, the well's), above 0";
        parameter Real T2(unit = "s") = 2.0 "Time constant of the second lag (the sensor's own), above 0; with Order Second";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The input, lagged" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      protected
        discrete Real u0(start = 0) "U at the start";
        Modelica.Blocks.Continuous.FirstOrder lag1(k = 1, T = max(T1, 1e-6), initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0);
        Modelica.Blocks.Continuous.FirstOrder lag2(k = 1, T = if Order == LagOrder.Second then max(T2, 1e-6) else 1, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0) "(with Order First: any, not a stiff one)";
      equation
        assert(T1 > 0 and (Order == LagOrder.First or T2 > 0), "SensorLag: its time constants must be above 0");
        // (the lags carry U's change since the start, from 0: rumoca: a lag started at rest by
        // der(y) = 0 behind a plant's state takes that state's start value away)
        when initial() then
          u0 = U;
        end when;
        lag1.u = U - u0;
        lag2.u = lag1.y;
        Y = u0 + (if Order == LagOrder.Second then lag2.y else lag1.y);
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {72, -40}}, color = {63, 63, 70}), Polygon(points = {{80, -40}, {70, -36}, {70, -44}, {80, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-60, -40}, {-60, 28}, {70, 28}}, color = {160, 160, 164}), Line(points = {{-60, -40}, {-49.2, -13.6}, {-38.3, 2.6}, {-27.5, 12.5}, {-16.7, 18.5}, {-5.8, 22.2}, {5, 24.5}, {15.8, 25.8}, {26.7, 26.7}, {37.5, 27.2}, {48.3, 27.5}, {59.2, 27.7}, {70, 27.8}}, color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, Order == LagOrder.First)), Line(points = {{-60, -40}, {-49.2, -26.2}, {-38.3, -6.2}, {-27.5, 8.5}, {-16.7, 17.5}, {-5.8, 22.6}, {5, 25.3}, {15.8, 26.6}, {26.7, 27.3}, {37.5, 27.7}, {48.3, 27.8}, {59.2, 27.9}, {70, 28}}, color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, Order == LagOrder.Second)), Text(extent = {{-30, 0}, {70, -26}}, textString = DynamicSelect("", if Order == LagOrder.Second then String(T1, significantDigits = 3) + " + " + String(T2, significantDigits = 3) + " s" else String(T1, significantDigits = 3) + " s"), textColor = {71, 92, 167}, visible = DynamicSelect(true, true)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end SensorLag;

      model Transmitter "Transmitter: the measured value U as a 4-20 mA signal, and back as the PLC reads it. Current: 4 mA at RangeLow, 20 mA at RangeHigh, held within 3.8 and 20.5 mA beyond the range (NE 43's measuring signal); 0 mA while WireBreak, 22 mA while ShortCircuit. Y: the value the PLC works out from the current, within RangeLow and RangeHigh. Fault below 3.6 mA or above 21 mA (NE 43's failure signals); while it lasts Y is its last good value (a fault from the start: RangeLow, none was read), RangeLow or RangeHigh (FaultValue)"
        parameter Real RangeLow = 0.0 "U at 4 mA, in its unit";
        parameter Real RangeHigh = 100.0 "U at 20 mA, in its unit, above RangeLow";
        parameter ValueOnFault FaultValue = ValueOnFault.Hold "Y during a fault: Hold, its last good value (a fault from the start: RangeLow, none was read); Low, RangeLow; High, RangeHigh (set before a run)";
        Interfaces.RealInput U "The measured value, in its unit" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanInput WireBreak(start = false) "1: the loop's wire broken, no current" annotation(Placement(transformation(origin = {-40, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput ShortCircuit(start = false) "1: the loop shorted, 22 mA" annotation(Placement(transformation(origin = {40, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput Current(unit = "mA") "The loop's current in mA" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.RealOutput Y "What the PLC reads, in the unit of U, within RangeLow and RangeHigh" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanOutput Fault "1 while the current is below 3.6 mA or above 21 mA (NE 43)" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      protected
        discrete Real held(start = 0) "Its last good value";
      equation
        assert(RangeHigh > RangeLow, "Transmitter: its RangeHigh must be above its RangeLow");
        Current = if WireBreak then 0 elseif ShortCircuit then 22 else min(max(4 + 16*(U - RangeLow)/(RangeHigh - RangeLow), 3.8), 20.5);
        // (the sound current stays within 3.8 and 20.5 mA: below 3.6 or above 21 mA by these alone)
        Fault = WireBreak or ShortCircuit;
        // (the last good value: what the PLC read before the fault came, U just before it and within
        // the range (U may change at the fault's own instant: that value was never read); with a
        // fault from the start none was read: RangeLow)
        when {initial(), Fault} then
          held = if initial() then RangeLow else min(max(pre(U), RangeLow), RangeHigh);
        end when;
        Y = if not Fault then min(max(RangeLow + (Current - 4)/16*(RangeHigh - RangeLow), RangeLow), RangeHigh) elseif FaultValue == ValueOnFault.Low then RangeLow elseif FaultValue == ValueOnFault.High then RangeHigh else held;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 56}, {90, 30}}, textString = "4-20 mA"), Text(extent = {{-90, 22}, {-18.7, -6}}, textString = DynamicSelect("", String(Current, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{-15.3, 22}, {56, -6}}, textString = DynamicSelect("", "mA"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Rectangle(extent = {{-85, -30}, {45, -48}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = DynamicSelect({{-85, -30}, {-14, -48}}, {{-85, -30}, {-85 + 130*min(max(Current, 0), 22)/22, -48}}), lineColor = {71, 92, 167}, fillColor = {71, 92, 167}, fillPattern = FillPattern.Solid), Line(points = {{-61.4, -26}, {-61.4, -52}}, color = {63, 63, 70}), Line(points = {{33.2, -26}, {33.2, -52}}, color = {63, 63, 70}), Rectangle(extent = {{62, -30}, {88, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Fault then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{62, -30}, {88, -50}}, textString = "!"), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Transmitter;

      model Noise "Noise: U plus random noise of standard deviation Sigma and correlation time Tc, band-limited: white noise through a lag of Tc, its band up to 1/(2 pi Tc). Its mean 0; it starts at 0 (Y at U) and has its full Sigma after a few Tc. The same Seed, the same noise in every run; another Seed, another noise: give each Noise its own. A new random number every Ts, an event each"
        parameter Real Sigma = 1.0 "Standard deviation of the noise, in the unit of U";
        parameter Real Tc(unit = "s") = 1.0 "Correlation time: the lag the white noise passes, above 0 (its band up to 1/(2 pi Tc) Hz)";
        parameter Integer Seed = 1 "Seed of the random numbers: the same, the same noise";
        parameter Real Ts(unit = "s") = Tc "A new random number every Ts, an event each, above 0: any Ts gives Sigma; one well below Tc gives a smoother noise for more events";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The input and the noise" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      protected
        parameter Real White = Sigma/sqrt(1 - Tc/Ts*(1 - exp(-Ts/Tc))) "The white noise's deviation that gives Sigma behind the lag (over a period Ts on the average: (1 - Tc/Ts*(1 - exp(-Ts/Tc))) times its square)";
        parameter Integer state0[Modelica.Math.Random.Generators.Xorshift128plus.nState] = Modelica.Math.Random.Generators.Xorshift128plus.initialState(Seed, 0) "The generator's state at the start, from the seed";
        Integer state[Modelica.Math.Random.Generators.Xorshift128plus.nState](start = state0, each fixed = true) "The generator's state";
        discrete Real r(start = 0.5, fixed = true) "The random number drawn, uniform in (0, 1]";
        discrete Real w(start = 0, fixed = true) "The white noise drawn, held";
        discrete Real x(start = 0, fixed = true) "The lag's output at the last draw";
        discrete Real drawn(unit = "s", start = 0, fixed = true) "When the last random number was drawn";
      equation
        assert(Tc > 0 and Ts > 0, "Noise: its Tc and its Ts must be above 0");
        // (a random number every Ts, by the MSL's xorshift128+, made normal by the MSL's quantile;
        // the lag's output worked out exactly from the last draw on)
        when sample(0, Ts) then
          (r, state) = Modelica.Math.Random.Generators.Xorshift128plus.random(pre(state));
          x = pre(x)*exp(-(time - pre(drawn))/Tc) + pre(w)*(1 - exp(-(time - pre(drawn))/Tc));
          w = White*Modelica.Math.Distributions.Normal.quantile(r, 0, 1);
          drawn = time;
        end when;
        Y = U + x*exp(-(time - drawn)/Tc) + w*(1 - exp(-(time - drawn)/Tc));
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, -12}, {85, -12}}, color = {160, 160, 164}), Line(points = {{-85, -12}, {-75.6, 2}, {-66.1, -18}, {-56.7, 10}, {-47.2, -30}, {-37.8, -8}, {-28.3, -36}, {-18.9, -2}, {-9.4, 8}, {0, -16}, {9.4, -34}, {18.9, 4}, {28.3, -22}, {37.8, 12}, {47.2, -26}, {56.7, -10}, {66.1, -32}, {75.6, 0}, {85, -12}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-90, 56}, {90, 30}}, textString = DynamicSelect("", "σ " + String(Sigma, significantDigits = 3) + ", " + String(Tc, significantDigits = 3) + " s"), textColor = {71, 92, 167}, visible = DynamicSelect(true, true)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Noise;

      model Quantizer "Quantizer: an analog input's resolution and its cycle. Every SamplePeriod U is read, within RangeLow and RangeHigh in steps of (RangeHigh - RangeLow)/(2^Bits - 1) (the codes 0 to 2^Bits - 1, the range's ends among them): Y the nearest step, beyond the range its end, held until the next reading"
        parameter Real RangeLow = 0.0 "U at the code 0, in its unit";
        parameter Real RangeHigh = 100.0 "U at the highest code, in its unit, above RangeLow";
        parameter Integer Bits = 12 "Resolution in bits, 1 to 30";
        parameter Real SamplePeriod(unit = "s") = 0.1 "How often U is read (the PLC's cycle), above 0: an event each";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The input in steps, as last read" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      protected
        parameter Real Step = (RangeHigh - RangeLow)/(2^Bits - 1) "One step: the least significant bit, in the unit of U";
      equation
        assert(RangeHigh > RangeLow and Bits >= 1 and Bits <= 30 and SamplePeriod > 0, "Quantizer: its RangeHigh must be above its RangeLow, its Bits 1 to 30, its SamplePeriod above 0");
        // (read in a cycle, as a PLC does: read at every crossing of a step, a loop around it
        // would switch back and forth without end)
        when sample(0, SamplePeriod) then
          Y = RangeLow + Step*floor((min(max(U, RangeLow), RangeHigh) - RangeLow)/Step + 0.5);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {-80, 44}}, color = {63, 63, 70}), Polygon(points = {{-80, 52}, {-84, 42}, {-76, 42}, {-80, 52}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {72, -45}}, color = {63, 63, 70}), Polygon(points = {{80, -45}, {70, -41}, {70, -49}, {80, -45}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-70, -40}, {70, 40}}, color = {160, 160, 164}), Line(points = {{-70, -40}, {-60, -40}, {-60, -28.6}, {-40, -28.6}, {-40, -17.1}, {-20, -17.1}, {-20, -5.7}, {0, -5.7}, {0, 5.7}, {20, 5.7}, {20, 17.1}, {40, 17.1}, {40, 28.6}, {60, 28.6}, {60, 40}, {70, 40}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-74, 56}, {-28.6, 30}}, textString = DynamicSelect("", String(Bits)), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right, visible = DynamicSelect(true, true)), Text(extent = {{-25.4, 56}, {20, 30}}, textString = DynamicSelect("", "bit"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left, visible = DynamicSelect(true, true)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Quantizer;
    end Instrumentation;

    package Sampled "The controllers and logic blocks sampled every Ts, as a PLC's cyclic task runs them: each cycle its inputs read, its state one cycle on (integrals and lags by Euler, times by counted cycles), its outputs held until the next. Their continuous twins' parameters and connectors, and a cycle time Ts. What fabelica exports as C and as IEC 61131-3 Structured Text; a diagram's continuous blocks are exported as these"
      model PIDController "PID controller: Y = Kp*(e + integral of e/Tn + Tv*de/dt) + FF in %, e = SP - PV, held between YMin and YMax (the integral part does not wind up there: Y leaves a limit as soon as the deviation turns). Y falls as PV rises above SP (heating, a tank's inlet valve); with DirectActing it rises (cooling, a tank's outlet valve). Manual: Y follows YManual, and back in automatic it goes on from there. Hold (a measurement's fault): Y holds what it was as Hold came (YStart, on from the start), the integral part stands, and released Y goes on from the held value with PV as it is then. Manual beats Hold, Hold beats automatic. Sampled every Ts, as a PLC task runs it"
        parameter Real Kp = 1.0 "Gain: % of output per unit of PV";
        parameter Real Tn(unit = "s") = 10.0 "Integral time (0: no integral part, a P or PD controller)";
        parameter Real Tv(unit = "s") = 0.0 "Derivative time (0: no derivative part); it acts on PV, so a step of SP does not kick";
        parameter Real FilterRatio = 10.0 "Derivative filter: a lag of Tv/FilterRatio on the derivative part";
        parameter Boolean DirectActing = false "false, reverse acting: the output falls as PV rises above SP (heating, a tank's inlet valve); true, direct acting: it rises (cooling, a tank's outlet valve)";
        parameter Real YMin(unit = "%") = 0.0 "Lower limit of Y";
        parameter Real YMax(unit = "%") = 100.0 "Upper limit of Y";
        parameter Real YStart(unit = "%") = 0.0 "The integral part at the start; without one (Tn = 0) the output's bias";
        Interfaces.RealInput SP "Set point, in the unit of PV" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput PV "Process value" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealInput FF(unit = "%", start = 0) "Feedforward, added to the output, in % of it" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanInput Manual "1: manual, Y follows YManual; 0: automatic" annotation(Placement(transformation(origin = {-60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealInput YManual(unit = "%", start = 0) "Output in manual" annotation(Placement(transformation(origin = {-20, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Hold(start = false) "1: Y holds what it was as Hold came (from the start: YStart), the integral part stands; released, Y goes on from there, bumpless (a measurement's Fault). Manual beats Hold" annotation(Placement(transformation(origin = {20, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput Y(unit = "%") "Output YMin..YMax (to a positioner's Value, a valve's Position, a pump's Speed)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
        discrete Real e(start = 0) "Deviation, as it acts on the output";
        discrete Real P(unit = "%", start = 0) "Proportional part";
        discrete Real I(unit = "%", start = 0) "Integral part; in manual it follows, while held it stands, so that the change back is bumpless";
        discrete Real D(unit = "%", start = 0) "Derivative part";
      protected
        parameter Real Kaw(unit = "1/s") = if Tn > 0 then 1/Tn else 0.0 "At a limit the integral part is led back at this rate";
        parameter Real Ki(unit = "1/s") = if Tn > 0 then Kp/Tn else 0.0 "Gain of the integral part";
        parameter Real TFilter(unit = "s") = if Tv > 0 then max(Tv/max(FilterRatio, 1e-6), 1e-3) else 1.0 "Lag of the derivative part";
        parameter Real sgn = if DirectActing then -1.0 else 1.0 "-1: direct acting";
        discrete Boolean first(start = true) "Its first cycle";
        discrete Boolean holding(start = false) "Held: Hold, and not in manual";
        discrete Real x(start = 0) "PV as it acts, through the derivative part's lag";
        discrete Real v(unit = "%", start = 0) "The output before its limits";
        discrete Real limited(unit = "%", start = 0) "The output within its limits";
        discrete Real hand(unit = "%", start = 0) "The manual output within the limits";
        discrete Real held(unit = "%", start = 0) "The output held";
      equation
        when sample(0, Ts) then
          first = false;
          e = sgn*(SP - PV);
          P = Kp*e;
          // (the derivative part: of PV as it acts, through a lag of TFilter, implicit so that any Ts is stable;
          // from the first cycle on, so that it starts at 0)
          x = if pre(first) then -sgn*PV else pre(x) + Ts/(TFilter + Ts)*(-sgn*PV - pre(x));
          D = if pre(first) then 0.0 else Kp*Tv*(x - pre(x))/Ts;
          hand = max(YMin, min(YMax, YManual));
          holding = Hold and not Manual;
          held = if pre(first) then max(YMin, min(YMax, YStart)) elseif holding and not pre(holding) then pre(Y) else pre(held);
          // (the integral part: YStart at first; in manual what makes the output YManual; held, it stands, and
          // released, it goes on from the held output; past a limit led back within Tn (back-calculation))
          I = if pre(first) then YStart elseif Manual then hand - P - D - FF elseif holding then pre(I) elseif pre(holding) then held - P - D - FF
              else pre(I) + Ts*(Ki*e + Kaw*(pre(limited) - pre(v)));
          v = P + I + D + FF;
          limited = max(YMin, min(YMax, v));
          Y = if Manual then hand elseif holding then held else limited;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-8, -40}}, color = {63, 63, 70}), Polygon(points = {{0, -40}, {-10, -36}, {-10, -44}, {0, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-68, -40}, {-68, -12}, {-14, 34}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{8, 56}, {96, 26}}, textString = DynamicSelect("PID", if Tn > 0 and Tv > 0 then "PID" elseif Tn > 0 then "PI" elseif Tv > 0 then "PD" else "P"), visible = DynamicSelect(true, true)), Text(extent = {{8, 22}, {96, 0}}, textString = DynamicSelect("", "SP " + String(SP, significantDigits = 3)), textColor = {14, 155, 170}), Text(extent = {{8, -4}, {50.6, -28}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{53.4, -4}, {96, -28}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{8, -32}, {96, -56}}, textString = DynamicSelect("", if Manual then "manual" elseif Hold then "hold" else ""), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end PIDController;

      model TwoPointController "Two-point controller: On as PV falls below SP - Hysteresis/2, off as it rises above SP + Hysteresis/2, between them as it was (heating); with DirectActing on above, off below (cooling). Sampled every Ts, as a PLC task runs it"
        parameter Real Hysteresis = 1.0 "Width of the band around SP in which it stays as it is, in the unit of PV";
        parameter Boolean DirectActing = false "false: on while PV is low (heating); true: on while PV is high (cooling)";
        Interfaces.RealInput SP "Set point, in the unit of PV" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput PV "Process value" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanOutput On "On" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.RealOutput Y(unit = "%") "100 % while On, else 0" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        parameter Real sgn = if DirectActing then -1.0 else 1.0 "-1: direct acting";
      equation
        when sample(0, Ts) then
          On = sgn*PV < sgn*SP - Hysteresis/2 or pre(On) and sgn*PV < sgn*SP + Hysteresis/2;
          Y = if On then 100.0 else 0.0;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if On then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-75, 28}, {20, 28}, {20, -28}, {75, -28}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-20, 28}, {-20, -28}, {20, -28}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{20, 5}, {15, 15}, {25, 15}, {20, 5}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Polygon(points = {{-20, -5}, {-25, -15}, {-15, -15}, {-20, -5}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end TwoPointController;

      model SplitRange "Split range: one controller output on two actuators. Y1 falls from 100 to 0 % as U rises from 0 to Split - DeadBand/2, Y2 rises from 0 to 100 % as U rises from Split + DeadBand/2 to 100 (cooling below the split, heating above). Sampled every Ts, as a PLC task runs it"
        parameter Real Split(unit = "%") = 50.0 "Where the one range ends and the other begins";
        parameter Real DeadBand(unit = "%") = 0.0 "Around Split neither output moves; negative: the ranges overlap by it";
        Interfaces.RealInput U(unit = "%") "Input 0..100 % (a controller's Y)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y1(unit = "%") "Output of the lower range: 100 % at U = 0, 0 from Split - DeadBand/2" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.RealOutput Y2(unit = "%") "Output of the upper range: 0 up to Split + DeadBand/2, 100 % at U = 100" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      equation
        when sample(0, Ts) then
          Y1 = Fabelica.Internal.lim(100*(1 - U/max(Split - DeadBand/2, 1e-6)), 0, 100);
          Y2 = Fabelica.Internal.lim(100*(U - Split - DeadBand/2)/max(100 - Split - DeadBand/2, 1e-6), 0, 100);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-75, -35}, {75, -35}}, color = {63, 63, 70}), Line(points = {{-75, 35}, {-5, -35}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{5, -35}, {75, 35}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-45, 55}, {45, 30}}, textString = DynamicSelect("", String(Y1, format = ".0f") + " | " + String(Y2, format = ".0f") + " %"), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end SplitRange;

      model Selector "Selector: the smaller (Select Min) or the larger (Max) of its two inputs goes through, for an override control; U2Selected tells which. Sampled every Ts, as a PLC task runs it"
        parameter Control.Selection Select = Control.Selection.Min "Min: the smaller input goes through; Max: the larger";
        Interfaces.RealInput U1 "First input" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput U2 "Second input" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealOutput Y "The input selected" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanOutput U2Selected "1: U2 is through, 0: U1" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        discrete Real ahead(start = 0) "U2 before U1, by this much";
      equation
        when sample(0, Ts) then
          ahead = if Select == Control.Selection.Min then U1 - U2 else U2 - U1;
          Y = U1 - (if Select == Control.Selection.Min then 1.0 else -1.0)*max(ahead, 0.0);
          // (equal inputs, or within a rounding of each other, leave it as it was)
          U2Selected = if ahead > 1e-6 then true elseif ahead < -1e-6 then false else pre(U2Selected);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 40}, {-45, 40}}, color = {63, 63, 70}), Line(points = {{-100, -40}, {-45, -40}}, color = {63, 63, 70}), Ellipse(extent = {{-49, 44}, {-41, 36}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-49, -36}, {-41, -44}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Ellipse(extent = {{6, 4}, {14, -4}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{10, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = DynamicSelect({{-45, 40}, {10, 0}}, if U2Selected then {{-45, -40}, {10, 0}} else {{-45, 40}, {10, 0}}), color = {63, 63, 70}, thickness = 0.5), Text(extent = {{20, 52}, {96, 18}}, textString = DynamicSelect("MIN", if Select == Selection.Min then "MIN" else "MAX"), visible = DynamicSelect(true, true)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Selector;

      model RatioStation "Ratio station: Y = Ratio*U + Bias, a flow's set point from another flow; its Ratio set here or connected. Sampled every Ts, as a PLC task runs it"
        parameter Real Bias = 0.0 "Added to the output";
        Interfaces.RealInput U "Input (the flow that leads)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealInput Ratio(start = 1) "Ratio of Y to U" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput Y "Ratio*U + Bias (the set point of the flow that follows)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      equation
        when sample(0, Ts) then
          Y = Ratio*U + Bias;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-8, -40}}, color = {63, 63, 70}), Polygon(points = {{0, -40}, {-10, -36}, {-10, -44}, {0, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-14, 34}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-80, -40}, {-14, -8}}, color = {63, 63, 70}), Text(extent = {{8, 50}, {96, 12}}, textString = DynamicSelect("", "× " + String(Ratio, significantDigits = 3)), textColor = {14, 155, 170}, visible = DynamicSelect(true, true)), Text(extent = {{8, 6}, {96, -22}}, textString = DynamicSelect("", String(Y, significantDigits = 4)), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end RatioStation;

      model LeadLag "Lead-lag: K*(1 + TLead*s)/(1 + TLag*s), for a dynamic feedforward; a step of U jumps to K*TLead/TLag of it and settles at K. At rest at the start. Sampled every Ts, as a PLC task runs it"
        parameter Real K = 1.0 "Gain";
        parameter Real TLead(unit = "s") = 10.0 "Lead time (0: a lag alone)";
        parameter Real TLag(unit = "s") = 5.0 "Lag time, above 0";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "Output" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        discrete Boolean first(start = true) "Its first cycle";
        discrete Real L(start = 0) "U through the lag";
      equation
        when sample(0, Ts) then
          first = false;
          // (U through the lag, implicit: stable at any Ts; at rest at the start)
          L = if pre(first) then U else pre(L) + Ts/(max(TLag, 1e-6) + Ts)*(U - pre(L));
          Y = K*(L + TLead*(U - L)/max(TLag, 1e-6));
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {22, -40}}, color = {63, 63, 70}), Polygon(points = {{30, -40}, {20, -36}, {20, -44}, {30, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-65, -40}, {-65, 36}, {-58, 20}, {-48, 8}, {-34, 0}, {-14, -4}, {16, -5}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-65, -5}, {16, -5}}, color = {160, 160, 164}), Text(extent = {{34, 30}, {96, 4}}, textString = "1+T s"), Line(points = {{38, 0}, {92, 0}}, color = {63, 63, 70}), Text(extent = {{34, -4}, {96, -30}}, textString = "1+T s"), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LeadLag;

      model DeadTime "Dead time: Y(t) = U(t - T), a transport's delay (what a pipe's end sees of its inlet); until T has passed, U as it was at the start. Sampled every Ts, as a PLC task runs it"
        parameter Real T(unit = "s") = 1.0 "Dead time";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The input, T earlier" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        parameter Integer N = max(1, integer(T/Ts + 0.5)) "Its buffer: T in cycles (set before a run)";
        discrete Boolean first(start = true) "Its first cycle";
        discrete Real buffer[N](each start = 0) "U of the last N cycles, newest first";
      equation
        when sample(0, Ts) then
          first = false;
          buffer = Fabelica.Internal.shifted(pre(buffer), U, pre(first));
          Y = if T < Ts/2 then U elseif pre(first) then U else Fabelica.Internal.last(pre(buffer));
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-80, 40}}, color = {63, 63, 70}), Polygon(points = {{-80, 48}, {-84, 38}, {-76, 38}, {-80, 48}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {72, -40}}, color = {63, 63, 70}), Polygon(points = {{80, -40}, {70, -36}, {70, -44}, {80, -40}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -40}, {-55, -40}, {-55, 25}, {60, 25}}, color = {160, 160, 164}), Line(points = {{-80, -40}, {5, -40}, {5, 25}, {60, 25}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-50, -10}, {0, -10}}, color = {63, 63, 70}), Polygon(points = {{0, -10}, {-9, -6}, {-9, -14}, {0, -10}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{10, 15}, {51.2, -15}}, textString = DynamicSelect("", String(T, significantDigits = 3)), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right, visible = DynamicSelect(true, true)), Text(extent = {{54.8, 15}, {96, -15}}, textString = DynamicSelect("", "s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left, visible = DynamicSelect(true, true)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end DeadTime;

      model SetpointRamp "Set point ramp: Y follows U, rising at most by RateUp and falling at most by RateDown a second; at the start at U, or at YStart and from there to U. Sampled every Ts, as a PLC task runs it"
        parameter Real RateUp(unit = "1/s") = 1.0 "Fastest rise of Y, in units of U a second";
        parameter Real RateDown(unit = "1/s") = 1.0 "Fastest fall of Y, in units of U a second";
        parameter Boolean StartAtInput = true "true: Y starts at U; false: at YStart, and runs to U from there";
        parameter Real YStart = 0.0 "Y at the start, with StartAtInput false";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The input, its rate of change limited" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        discrete Boolean first(start = true) "Its first cycle";
      equation
        when sample(0, Ts) then
          first = false;
          Y = if pre(first) then (if StartAtInput then U else YStart) else pre(Y) + max(-RateDown*Ts, min(RateUp*Ts, U - pre(Y)));
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -35}, {-60, -35}, {-60, 35}, {30, 35}, {30, -35}, {80, -35}}, color = {160, 160, 164}), Line(points = {{-80, -35}, {-60, -35}, {-15, 35}, {30, 35}, {75, -35}, {80, -35}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-40, 20}, {40, -8}}, textString = DynamicSelect("", String(Y, significantDigits = 4)), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end SetpointRamp;

      model LookupTable1D "Characteristic curve: Y from U by a table, the values Table over the rising points X; between two points linear, in steps or the nearer point's (Interpolation), beyond the ends the end's value or the end segment's line on (Extrapolation). Sampled every Ts, as a PLC task runs it"
        parameter Real X[:] = {0, 50, 100} "Points of U, rising";
        parameter Real Table[size(X, 1)] = {0, 50, 100} "Y at each point";
        parameter Control.TableInterpolation Interpolation = Control.TableInterpolation.Linear "Between two points: linear, the point before (steps) or the nearer point";
        parameter Control.TableExtrapolation Extrapolation = Control.TableExtrapolation.Hold "Beyond the ends: the end's value, or the end segment's line on";
        Interfaces.RealInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput Y "The table's value at U" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      equation
        when sample(0, Ts) then
          Y = Fabelica.Internal.interpolate(X, Table, U, Interpolation, Extrapolation);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {-80, 44}}, color = {63, 63, 70}), Polygon(points = {{-80, 52}, {-84, 42}, {-76, 42}, {-80, 52}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {72, -45}}, color = {63, 63, 70}), Polygon(points = {{80, -45}, {70, -41}, {70, -49}, {80, -45}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = DynamicSelect({{-70, -40}, {0, 15}, {70, 40}}, {{-70 + 140*(X[i] - X[1])/max(X[size(X, 1)] - X[1], 1e-9), -40 + 80*(Table[i] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X, 1)}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, true)), Ellipse(extent = DynamicSelect({{-5, 20}, {5, 10}}, {{-70 + 140*(min(max(U, X[1]), X[size(X, 1)]) - X[1])/max(X[size(X, 1)] - X[1], 1e-9) - 5, -40 + 80*(min(max(Y, min(Table)), max(Table)) - min(Table))/max(max(Table) - min(Table), 1e-9) + 5}, {-70 + 140*(min(max(U, X[1]), X[size(X, 1)]) - X[1])/max(X[size(X, 1)] - X[1], 1e-9) + 5, -40 + 80*(min(max(Y, min(Table)), max(Table)) - min(Table))/max(max(Table) - min(Table), 1e-9) - 5}}), lineColor = {71, 92, 167}, fillColor = {71, 92, 167}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LookupTable1D;

      model LookupTable2D "Characteristic map: Y from U1 and U2 by a table, the values Table over the rising points X1 (its rows) and X2 (its columns), bilinear in between; beyond the edges the edge's value or the edge cell's surface on (Extrapolation). Sampled every Ts, as a PLC task runs it"
        parameter Real X1[:] = {0, 100} "Points of U1, rising: the table's rows";
        parameter Real X2[:] = {0, 100} "Points of U2, rising: the table's columns";
        parameter Real Table[size(X1, 1), size(X2, 1)] = [0, 50; 50, 100] "Y at each pair of points";
        parameter Control.TableExtrapolation Extrapolation = Control.TableExtrapolation.Hold "Beyond the edges: the edge's value, or the edge cell's surface on";
        Interfaces.RealInput U1 "First input: along the table's rows" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput U2 "Second input: along the table's columns" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealOutput Y "The table's value at U1 and U2" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      equation
        when sample(0, Ts) then
          Y = Fabelica.Internal.interpolate2(X1, X2, Table, U1, U2, Extrapolation);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {-80, 44}}, color = {63, 63, 70}), Polygon(points = {{-80, 52}, {-84, 42}, {-76, 42}, {-80, 52}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-80, -45}, {72, -45}}, color = {63, 63, 70}), Polygon(points = {{80, -45}, {70, -41}, {70, -49}, {80, -45}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = DynamicSelect({{-70, -40}, {70, 0}}, {{-70 + 140*(X1[i] - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9), -40 + 80*(Table[i, 1] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X1, 1)}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, true)), Line(points = DynamicSelect({{-70, -20}, {70, 20}}, {{-70 + 140*(X1[i] - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9), -40 + 80*(Table[i, integer((size(X2, 1) + 1)/2)] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X1, 1)}), color = {63, 63, 70}, thickness = 0.5), Line(points = DynamicSelect({{-70, 0}, {70, 40}}, {{-70 + 140*(X1[i] - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9), -40 + 80*(Table[i, size(X2, 1)] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X1, 1)}), color = {63, 63, 70}, thickness = 0.5), Ellipse(extent = DynamicSelect({{-5, 15}, {5, 5}}, {{-70 + 140*(min(max(U1, X1[1]), X1[size(X1, 1)]) - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9) - 5, -40 + 80*(min(max(Y, min(Table)), max(Table)) - min(Table))/max(max(Table) - min(Table), 1e-9) + 5}, {-70 + 140*(min(max(U1, X1[1]), X1[size(X1, 1)]) - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9) + 5, -40 + 80*(min(max(Y, min(Table)), max(Table)) - min(Table))/max(max(Table) - min(Table), 1e-9) - 5}}), lineColor = {71, 92, 167}, fillColor = {71, 92, 167}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LookupTable2D;

      model LimitSwitch "Limit switch: Above as U rises above UpperLimit, Below as it falls below LowerLimit; each switches back only once U is Hysteresis inside its limit again. The alarm or trip switch on any signal: a high temperature, a low level; with a Priority its lamps light in that alarm's color, with its number. UseUpperLimit and UseLowerLimit decide its equations (a side switched off has none): set them before a run. Sampled every Ts, as a PLC task runs it"
        parameter Real UpperLimit = 90.0 "Above switches on above it, in the unit of U";
        parameter Real LowerLimit = 10.0 "Below switches on below it, in the unit of U";
        parameter Real Hysteresis = 1.0 "An output switches back once U is this far inside its limit, in the unit of U; above 0 (a switch without one chatters)";
        parameter Boolean UseUpperLimit = true "Switch Above at UpperLimit (false: Above stays 0); set before a run";
        parameter Boolean UseLowerLimit = true "Switch Below at LowerLimit (false: Below stays 0); set before a run";
        parameter Logic.AlarmPriority Priority = Logic.AlarmPriority.None "Its alarm's priority while Above or Below is on (ISA-18.2: 1 Urgent, a protective function, a trip; 2 High; 3 Medium; 4 Low): its lamp in the palette's alarm color with its number; None, no alarm";
        Interfaces.RealInput U "The signal watched" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Above "1 above UpperLimit, until U is below UpperLimit - Hysteresis" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Below "1 below LowerLimit, until U is above LowerLimit + Hysteresis" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      equation
        when sample(0, Ts) then
          Above = if UseUpperLimit then (if U > UpperLimit then true elseif U < UpperLimit - Hysteresis then false else pre(Above)) else false;
          Below = if UseLowerLimit then (if U < LowerLimit then true elseif U > LowerLimit + Hysteresis then false else pre(Below)) else false;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, 0}, {-79.6, 10.9}, {-74.2, 21}, {-68.8, 29.7}, {-63.3, 36.4}, {-57.9, 40.6}, {-52.5, 42}, {-47.1, 40.6}, {-41.7, 36.4}, {-36.2, 29.7}, {-30.8, 21}, {-25.4, 10.9}, {-20, 0}, {-14.6, -10.9}, {-9.2, -21}, {-3.8, -29.7}, {1.7, -36.4}, {7.1, -40.6}, {12.5, -42}, {17.9, -40.6}, {23.3, -36.4}, {28.8, -29.7}, {34.2, -21}, {39.6, -10.9}, {45, 0}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-90, 25}, {50, 25}}, color = {63, 63, 70}, pattern = LinePattern.Dash, visible = DynamicSelect(true, UseUpperLimit)), Line(points = {{-90, -25}, {50, -25}}, color = {63, 63, 70}, pattern = LinePattern.Dash, visible = DynamicSelect(true, UseLowerLimit)), Rectangle(extent = {{62, 50}, {88, 30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {226, 31, 40} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {236, 134, 41} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {245, 225, 27} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {145, 106, 173} elseif Above then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{62, 50}, {88, 30}}, textString = DynamicSelect("", if Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then "1" elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.High then "2" elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then "3" elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then "4" elseif Above then "" else ""), textColor = DynamicSelect({255, 255, 255}, if Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {255, 255, 255} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {255, 255, 255} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {63, 63, 63} elseif Above and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {255, 255, 255} elseif Above then {255, 255, 255} else {255, 255, 255})), Rectangle(extent = {{62, -30}, {88, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {226, 31, 40} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {236, 134, 41} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {245, 225, 27} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {145, 106, 173} elseif Below then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{62, -30}, {88, -50}}, textString = DynamicSelect("", if Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then "1" elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.High then "2" elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then "3" elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then "4" elseif Below then "" else ""), textColor = DynamicSelect({255, 255, 255}, if Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Urgent then {255, 255, 255} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.High then {255, 255, 255} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Medium then {63, 63, 63} elseif Below and Priority == Fabelica.Automation.Logic.AlarmPriority.Low then {255, 255, 255} elseif Below then {255, 255, 255} else {255, 255, 255})), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LimitSwitch;

      model Latch "Latch: Set sets Q, Reset resets it, neither leaves it as it is. Both at once: with ResetPriority Reset wins (a run latch: stop before start), else Set (a trip latch whose Set is the trip). Q starts at InitialState. Sampled every Ts, as a PLC task runs it"
        parameter Boolean ResetPriority = true "Set and Reset at once: true, Reset wins (Q 0); false, Set wins (Q 1)";
        parameter Boolean InitialState = false "Q at the start, until Set or Reset";
        Interfaces.BooleanInput Set "1: Q becomes 1" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.BooleanInput Reset "1: Q becomes 0" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanOutput Q(start = InitialState, fixed = true) "The state held" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      equation
        when sample(0, Ts) then
          Q = if ResetPriority then (if Reset then false elseif Set then true else pre(Q)) else (if Set then true elseif Reset then false else pre(Q));
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-92, 56}, {-30, 24}}, textString = DynamicSelect("S", if ResetPriority then "S" else "S1"), visible = DynamicSelect(true, true)), Text(extent = {{-92, -24}, {-30, -56}}, textString = DynamicSelect("R1", if ResetPriority then "R1" else "R"), visible = DynamicSelect(true, true)), Text(extent = {{40, 16}, {92, -16}}, textString = "Q"), Rectangle(extent = {{-18, 18}, {18, -18}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Q then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Latch;

      model OnDelay "On delay: Y follows U's rise once U has stayed 1 for T, its fall at once; a pulse shorter than T passes nothing. Remaining: the time left until Y follows. Sampled every Ts, as a PLC task runs it"
        parameter Real T(unit = "s") = 5.0 "Delay time";
        Interfaces.BooleanInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Y "The input, delayed" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.RealOutput Remaining(unit = "s") "Time left until Y follows U, in s (0 while it does)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        parameter Integer NT = max(0, integer(ceil(T/Ts - 1e-6))) "Its delay, in cycles";
        discrete Integer n(start = 0) "Cycles U has been 1, this one the first";
      equation
        when sample(0, Ts) then
          n = if not U then 0 elseif pre(n) > NT then NT + 1 else pre(n) + 1;
          Y = U and n > NT;
          Remaining = if U and not Y then (NT - n + 1)*Ts else 0.0;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, 10}, {-70, 10}, {-70, 40}, {10, 40}, {10, 10}, {40, 10}}, color = {160, 160, 164}, thickness = 0.5), Line(points = {{-85, -45}, {-40, -45}, {-40, -15}, {10, -15}, {10, -45}, {40, -45}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{42, 48}, {68.2, 18}}, textString = DynamicSelect("", String(T, significantDigits = 3)), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right, visible = DynamicSelect(true, true)), Text(extent = {{71.8, 48}, {98, 18}}, textString = DynamicSelect("", "s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left, visible = DynamicSelect(true, true)), Rectangle(extent = {{62, 10}, {88, -10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Y then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end OnDelay;

      model OffDelay "Off delay: Y follows U's rise at once, its fall once U has stayed 0 for T (a fan or a stirrer running on); a gap shorter than T passes nothing. Remaining: the time left until Y follows. Sampled every Ts, as a PLC task runs it"
        parameter Real T(unit = "s") = 5.0 "Delay time";
        Interfaces.BooleanInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Y "The input, delayed" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.RealOutput Remaining(unit = "s") "Time left until Y follows U, in s (0 while it does)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        parameter Integer NT = max(0, integer(ceil(T/Ts - 1e-6))) "Its delay, in cycles";
        discrete Integer m(start = NT + 1) "Cycles U has been 0, this one the first (from the start: long since)";
      equation
        when sample(0, Ts) then
          m = if U then 0 elseif pre(m) > NT then NT + 1 else pre(m) + 1;
          Y = U or m <= NT;
          Remaining = if Y and not U then (NT - m + 1)*Ts else 0.0;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, 10}, {-70, 10}, {-70, 40}, {-10, 40}, {-10, 10}, {40, 10}}, color = {160, 160, 164}, thickness = 0.5), Line(points = {{-85, -45}, {-70, -45}, {-70, -15}, {20, -15}, {20, -45}, {40, -45}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{42, 48}, {68.2, 18}}, textString = DynamicSelect("", String(T, significantDigits = 3)), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right, visible = DynamicSelect(true, true)), Text(extent = {{71.8, 48}, {98, 18}}, textString = DynamicSelect("", "s"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left, visible = DynamicSelect(true, true)), Rectangle(extent = {{62, 10}, {88, -10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Y then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end OffDelay;

      model Voter2oo3 "Two-out-of-three voter: Y while at least two of the channels U1, U2, U3 are 1 (one channel alone, failed or spurious, neither trips nor stops a trip); Discrepancy while they do not all agree. Sampled every Ts, as a PLC task runs it"
        Interfaces.BooleanInput U1 "First channel" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.BooleanInput U2 "Second channel" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanInput U3 "Third channel" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanOutput Y "1 while two or three of the channels are 1" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Discrepancy "1 while the channels do not all agree" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      equation
        when sample(0, Ts) then
          Y = U1 and U2 or U1 and U3 or U2 and U3;
          Discrepancy = (U1 or U2 or U3) and not (U1 and U2 and U3);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-90, 50}, {-70, 30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if U1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-90, 10}, {-70, -10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if U2 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{-90, -30}, {-70, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if U3 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-70, 40}, {-28, 12}}, color = {63, 63, 70}), Line(points = {{-70, 0}, {-28, 0}}, color = {63, 63, 70}), Line(points = {{-70, -40}, {-28, -12}}, color = {63, 63, 70}), Text(extent = {{-28, 20}, {54, -20}}, textString = "2oo3"), Rectangle(extent = {{62, 50}, {88, 30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Y then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{62, -30}, {88, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Discrepancy then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{62, -30}, {88, -50}}, textString = "≠"), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Voter2oo3;

      model EdgeDetector "Edge detector: a pulse of Width at Rising as U rises, at Falling as it falls (a pulse drive's start and stop from a step's or a switch's level); a U of 1 at the start is a rise there (as in a PLC's first cycle), a U of 0 no fall. Sampled every Ts, as a PLC task runs it"
        parameter Real Width(unit = "s") = 1.0 "Length of a pulse: long enough for a pulse drive to see it and for a solver step";
        Interfaces.BooleanInput U "Input" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Rising "1 for Width from each rise of U" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Falling "1 for Width from each fall of U" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        parameter Integer NW = max(1, integer(ceil(Width/Ts - 1e-6))) "A pulse, in cycles";
        discrete Boolean first(start = true) "Its first cycle";
        discrete Boolean u(start = false) "U as this cycle saw it";
        discrete Integer r(start = 0) "Cycles left of the rising pulse";
        discrete Integer f(start = 0) "Cycles left of the falling pulse";
      equation
        when sample(0, Ts) then
          first = false;
          u = U;
          // (a U of 1 in the first cycle: a rise, as in a PLC's first cycle)
          r = if U and (pre(first) or not pre(u)) then NW elseif pre(r) > 0 then pre(r) - 1 else 0;
          f = if not U and not pre(first) and pre(u) then NW elseif pre(f) > 0 then pre(f) - 1 else 0;
          Rising = r > 0;
          Falling = f > 0;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, -30}, {-45, -30}, {-45, 30}, {25, 30}, {25, -30}, {50, -30}}, color = {63, 63, 70}, thickness = 0.5), Polygon(points = {{-45, 14}, {-52, -4}, {-38, -4}, {-45, 14}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Polygon(points = {{25, -14}, {18, 4}, {32, 4}, {25, -14}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = {{62, 50}, {88, 30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Rising then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = {{62, -30}, {88, -50}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Falling then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end EdgeDetector;

      model StepChain "Step chain: a sequence of N steps. Start's rising edge enters step 1 from idle (or done); step i + 1 is entered when step i is active and Transition[i] holds, and from the last step, its transition holding, the chain is done; Reset goes back to idle (step 0) and holds it there. A Start of 1 at the start starts it there. Active and Done follow the chain one event iteration later, so a transition may read its own step (a step's time: an OnDelay on its Active). A step whose transition already holds as it is entered is passed in the same instant: its Active is 1 for that instant's event iteration alone, never in a recorded value, but what reacts to its edges (an EdgeDetector, a Latch) sees a rise and a fall. Sampled every Ts, as a PLC task runs it"
        parameter Integer N = 5 "Number of steps";
        Interfaces.BooleanInput Start "Rising edge (or 1 at the start): from idle or done to step 1" annotation(Placement(transformation(extent = {{-120, 70}, {-100, 90}})));
        Interfaces.BooleanInput Reset "1: back to idle (step 0), and held there" annotation(Placement(transformation(extent = {{-120, -90}, {-100, -70}})));
        Interfaces.BooleanInput Transition[N] "Transition[i]: on from step i to step i + 1 (from the last: done)" annotation(Placement(transformation(extent = {{-120, 60}, {-100, -60}})));
        Interfaces.IntegerOutput Step(start = 0) "The active step 1..N; 0: idle" annotation(Placement(transformation(extent = {{100, 70}, {120, 90}})));
        Interfaces.BooleanOutput Active[N](each start = false) "Active[i]: step i is active" annotation(Placement(transformation(extent = {{100, 60}, {120, -60}})));
        Interfaces.BooleanOutput Done(start = false) "1 once the last step's transition has held, until the next start or Reset" annotation(Placement(transformation(extent = {{100, -90}, {120, -70}})));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in" annotation(Evaluate = true);
      protected
        discrete Boolean first(start = true) "Its first cycle";
        discrete Boolean started(start = false) "Start as this cycle saw it";
        discrete Boolean done(start = false) "Done, as this cycle leaves it";
        discrete Integer k(start = 0) "The step this cycle leaves active (0: idle)";
      equation
        when sample(0, Ts) then
          first = false;
          started = Start;
          k = Fabelica.Internal.stepAfter(pre(k), Transition, Start and (pre(first) or not pre(started)), Reset);
          done = not Reset and (pre(k) == N and k == 0 or pre(done) and not (Start and not pre(started)));
          Step = pre(k);
          Done = pre(done);
          Active = Fabelica.Internal.oneHot(pre(k), N);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 100}, {100, -100}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{0, 58}, {0, -58}}, color = {63, 63, 70}), Line(points = DynamicSelect({{-15, 36}, {15, 36}}, {{-15, 60 - 120*1/N}, {15, 60 - 120*1/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, N > 1)), Line(points = DynamicSelect({{-15, 12}, {15, 12}}, {{-15, 60 - 120*2/N}, {15, 60 - 120*2/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, N > 2)), Line(points = DynamicSelect({{-15, -12}, {15, -12}}, {{-15, 60 - 120*3/N}, {15, 60 - 120*3/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, N > 3)), Line(points = DynamicSelect({{-15, -36}, {15, -36}}, {{-15, 60 - 120*4/N}, {15, 60 - 120*4/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, N > 4)), Line(points = DynamicSelect({{-15, -60}, {15, -60}}, {{-15, 60 - 120*5/N}, {15, 60 - 120*5/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 5)), Line(points = DynamicSelect({{-15, -84}, {15, -84}}, {{-15, 60 - 120*6/N}, {15, 60 - 120*6/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 6)), Line(points = DynamicSelect({{-15, -108}, {15, -108}}, {{-15, 60 - 120*7/N}, {15, 60 - 120*7/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 7)), Line(points = DynamicSelect({{-15, -132}, {15, -132}}, {{-15, 60 - 120*8/N}, {15, 60 - 120*8/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 8)), Line(points = DynamicSelect({{-15, -156}, {15, -156}}, {{-15, 60 - 120*9/N}, {15, 60 - 120*9/N}}), color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, N > 9)), Rectangle(extent = DynamicSelect({{-40, 56.4}, {40, 39.6}}, {{-40, 60 - 120*(1 - 0.5)/N + 42/N}, {40, 60 - 120*(1 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 1 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 1)), Rectangle(extent = DynamicSelect({{-40, 32.4}, {40, 15.6}}, {{-40, 60 - 120*(2 - 0.5)/N + 42/N}, {40, 60 - 120*(2 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 2 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 2)), Rectangle(extent = DynamicSelect({{-40, 8.4}, {40, -8.4}}, {{-40, 60 - 120*(3 - 0.5)/N + 42/N}, {40, 60 - 120*(3 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 3 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 3)), Rectangle(extent = DynamicSelect({{-40, -15.6}, {40, -32.4}}, {{-40, 60 - 120*(4 - 0.5)/N + 42/N}, {40, 60 - 120*(4 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 4 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 4)), Rectangle(extent = DynamicSelect({{-40, -39.6}, {40, -56.4}}, {{-40, 60 - 120*(5 - 0.5)/N + 42/N}, {40, 60 - 120*(5 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 5 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, N >= 5)), Rectangle(extent = DynamicSelect({{-40, -63.6}, {40, -80.4}}, {{-40, 60 - 120*(6 - 0.5)/N + 42/N}, {40, 60 - 120*(6 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 6 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 6)), Rectangle(extent = DynamicSelect({{-40, -87.6}, {40, -104.4}}, {{-40, 60 - 120*(7 - 0.5)/N + 42/N}, {40, 60 - 120*(7 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 7 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 7)), Rectangle(extent = DynamicSelect({{-40, -111.6}, {40, -128.4}}, {{-40, 60 - 120*(8 - 0.5)/N + 42/N}, {40, 60 - 120*(8 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 8 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 8)), Rectangle(extent = DynamicSelect({{-40, -135.6}, {40, -152.4}}, {{-40, 60 - 120*(9 - 0.5)/N + 42/N}, {40, 60 - 120*(9 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 9 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 9)), Rectangle(extent = DynamicSelect({{-40, -159.6}, {40, -176.4}}, {{-40, 60 - 120*(10 - 0.5)/N + 42/N}, {40, 60 - 120*(10 - 0.5)/N - 42/N}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Step == 10 then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, N >= 10)), Text(extent = {{-90, -66}, {90, -94}}, textString = DynamicSelect("", if Done then "done" elseif Step > 0 then "step " + String(Step) else "idle"), textColor = {71, 92, 167}), Text(extent = {{-150, 134}, {150, 104}}, textString = "%name")}));
      end StepChain;
    end Sampled;

    package Predictive "Model predictive control: a controller that each cycle predicts, by a model you give as a function, how its controlled variable goes over a horizon for a plan of moves of its manipulated variable, and sends the first move of the plan of least cost; limits of both, an observer for the state and an unmeasured disturbance. Its model a function of your own (extends Derivative, Output) or TankLevel, FirstOrderLag. Sampled: it runs as a PLC task, and exports as C and Structured Text"
      partial function Derivative "A predictive controller's model: dx[i]/dt, the derivative of the state's i-th element, from the state x, the manipulated variable u, the disturbance d (as the controller estimates it) and the parameters p (a number, not an array: as OpenModelica calls a function argument)"
        input Real x[:] "State";
        input Real u "Manipulated variable";
        input Real d "Disturbance, as estimated";
        input Real p[:] "Parameters";
        input Integer i "The state's element whose derivative";
        output Real dxi "dx[i]/dt";
      end Derivative;

      partial function Output "A predictive controller's model: the controlled variable from the state x and the parameters p"
        input Real x[:] "State";
        input Real p[:] "Parameters";
        output Real y "Controlled variable";
      end Output;

      function TankLevel "Model of a tank's level x[1] in m: feed p[2] m3/h at u = 100 %, outflow p[3] m3/h at a level of 1 m (with the root of the level), cross section p[1] m2; the disturbance d a flow in m3/s besides"
        extends Derivative;
      algorithm
        dxi := (p[2]/3600.0*u/100.0 - p[3]/3600.0*sqrt(max(x[1], 0.0)) + d)/p[1];
      end TankLevel;

      function FirstOrderLag "Model of a first-order lag: x[1] towards p[1]*u in p[2] s, the disturbance d added to its input"
        extends Derivative;
      algorithm
        dxi := (p[1]*(u + d) - x[1])/max(p[2], 1e-6);
      end FirstOrderLag;

      function FirstState "The controlled variable: the first state"
        extends Output;
      algorithm
        y := x[1];
      end FirstState;

      function rk4 "The state after dt: a Runge-Kutta step of the model f"
        input Real x[:];
        input Real u;
        input Real d;
        input Real p[:];
        input Real dt;
        input Derivative f;
        output Real next[size(x, 1)];
      protected
        Real k1[size(x, 1)];
        Real k2[size(x, 1)];
        Real k3[size(x, 1)];
        Real k4[size(x, 1)];
        Real xs[size(x, 1)] "Where a slope is taken";
      algorithm
        for i in 1:size(x, 1) loop
          k1[i] := f(x, u, d, p, i);
        end for;
        xs := x + dt/2.0*k1;
        for i in 1:size(x, 1) loop
          k2[i] := f(xs, u, d, p, i);
        end for;
        xs := x + dt/2.0*k2;
        for i in 1:size(x, 1) loop
          k3[i] := f(xs, u, d, p, i);
        end for;
        xs := x + dt*k3;
        for i in 1:size(x, 1) loop
          k4[i] := f(xs, u, d, p, i);
        end for;
        next := x + dt/6.0*(k1 + 2.0*k2 + 2.0*k3 + k4);
      end rk4;

      function cost "The cost of a plan of moves u from the state x0: at each prediction step the controlled variable's deviation from r (its weight w) and its passing yMin or yMax, each move's change"
        input Real x0[:];
        input Real u[:] "The plan: its moves, each held for size(w, 1) prediction steps";
        input Real uPrev "The move before";
        input Real r "Set point";
        input Real d;
        input Real p[:];
        input Real w[:] "A move's prediction steps' weights";
        input Real dt "A prediction step";
        input Real uSpan;
        input Real yMin;
        input Real yMax;
        input Real wMove;
        input Real wLimit;
        input Derivative f;
        input Output g;
        output Real J;
      protected
        Real x[size(x0, 1)];
        Real y;
        Real over;
        Real move;
        Real before;
      algorithm
        // (each index a loop's own: nothing that can fault, as C code taken back on a fault needs)
        x := x0;
        J := 0.0;
        before := uPrev;
        for k in 1:size(u, 1) loop
          move := (u[k] - before)/uSpan;
          J := J + wMove*move*move;
          before := u[k];
          for j in 1:size(w, 1) loop
            x := rk4(x, u[k], d, p, dt, f);
            y := g(x, p);
            over := max(0.0, y - yMax) + max(0.0, yMin - y);
            J := J + w[j]*(y - r)*(y - r) + wLimit*over*over;
          end for;
        end for;
      end cost;

      function plan "The plan of least cost, each move between uMin and uMax: coordinate descent from uStart, three sweeps; a move's range on a grid of nine points, then a golden section search in the cells beside the best (where it stood, or a grid point); never worse than where it stood"
        input Real x0[:];
        input Real uStart[:] "Where it starts: last cycle's plan, one on";
        input Real uPrev;
        input Real r;
        input Real d;
        input Real p[:];
        input Real w[:];
        input Real dt;
        input Real uMin;
        input Real uMax;
        input Real yMin;
        input Real yMax;
        input Real wMove;
        input Real wLimit;
        input Derivative f;
        input Output g;
        output Real u[size(uStart, 1)];
      protected
        Real lo;
        Real hi;
        Real a;
        Real b;
        Real fa;
        Real fb;
        Real ua[size(uStart, 1)];
        Real ub[size(uStart, 1)];
        Real span;
        Real best;
        Real fbest;
      algorithm
        span := max(uMax - uMin, 1e-9);
        for k in 1:size(u, 1) loop
          u[k] := min(uMax, max(uMin, uStart[k]));
        end for;
        for sweep in 1:3 loop
          for m in 1:size(u, 1) loop
            for j in 1:size(u, 1) loop
              ua[j] := u[j];
              ub[j] := u[j];
            end for;
            // (the best so far: where it stands, then the grid's points; its cost not finite, a NaN
            // or overflowed, the largest number, which any finite one betters)
            best := u[m];
            fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
            fbest := if fa <= 1.7976931348623157e308 then fa else 1.7976931348623157e308;
            for i in 0:8 loop
              ua[m] := uMin + i*(uMax - uMin)/8.0;
              fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
              if fa < fbest then
                best := ua[m];
                fbest := fa;
              end if;
            end for;
            lo := max(uMin, best - (uMax - uMin)/8.0);
            hi := min(uMax, best + (uMax - uMin)/8.0);
            a := hi - 0.6180339887*(hi - lo);
            b := lo + 0.6180339887*(hi - lo);
            ua[m] := a;
            ub[m] := b;
            fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
            fb := cost(x0, ub, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
            for k in 1:16 loop
              if fa < fb then
                hi := b;
                b := a;
                fb := fa;
                a := hi - 0.6180339887*(hi - lo);
                ua[m] := a;
                fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
              else
                lo := a;
                a := b;
                fa := fb;
                b := lo + 0.6180339887*(hi - lo);
                ub[m] := b;
                fb := cost(x0, ub, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
              end if;
            end for;
            ua[m] := (lo + hi)/2.0;
            fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
            u[m] := if fa < fbest then ua[m] else best;
          end for;
        end for;
      end plan;

      function observed "The state as the measurement corrects the prediction: x + L*e, e the measurement less the prediction"
        input Real x[:];
        input Real L[size(x, 1)];
        input Real e;
        output Real corrected[size(x, 1)];
      algorithm
        corrected := x + L*e;
      end observed;

      function shiftedPlan "Last cycle's plan one move on: where this cycle's search starts"
        input Real u[:];
        output Real next[size(u, 1)];
      algorithm
        for k in 1:size(u, 1) - 1 loop
          next[k] := u[k + 1];
        end for;
        next[size(u, 1)] := u[size(u, 1)];
      end shiftedPlan;

      function firstMove "A plan's first move"
        input Real u[:];
        output Real y;
      algorithm
        y := u[1];
      end firstMove;

      function linearStep "The step of a linear model x' = A x + B v over a time t, v held: Phi = exp(A t) and Gam, its integral times B; by scaling and squaring (a Taylor series of order 12 of A h, h = t/2^s, then s doublings), exact for any t, however fast the model's modes"
        input Real A[:, :];
        input Real B[size(A, 1)];
        input Real t;
        output Real Phi[size(A, 1), size(A, 1)];
        output Real Gam[size(A, 1)];
      protected
        Real h;
        Real nrm;
        Real row;
        Real s "The doublings (a Real: no Integer to overflow)";
        Real P[size(A, 1), size(A, 1)] "The sum of (A h)^k/(k + 1)!";
        Real T[size(A, 1), size(A, 1)];
        Real g[size(A, 1)];
      algorithm
        // (h = t/2^s: the norm of A h at most 0.5)
        nrm := 0.0;
        for i in 1:size(A, 1) loop
          row := 0.0;
          for j in 1:size(A, 1) loop
            row := row + abs(A[i, j]);
          end for;
          nrm := max(nrm, row*abs(t));
        end for;
        h := t;
        s := 0.0;
        for k in 1:60 loop
          if nrm > 0.5 then
            nrm := nrm/2.0;
            h := h/2.0;
            s := s + 1.0;
          end if;
        end for;
        // (P by Horner's scheme: I + A h/2 (I + A h/3 (... (I + A h/13))))
        for i in 1:size(A, 1) loop
          for j in 1:size(A, 1) loop
            P[i, j] := if i == j then 1.0 else 0.0;
          end for;
        end for;
        for k in 1:12 loop
          for i in 1:size(A, 1) loop
            for j in 1:size(A, 1) loop
              T[i, j] := 0.0;
              for l in 1:size(A, 1) loop
                T[i, j] := T[i, j] + A[i, l]*P[l, j];
              end for;
            end for;
          end for;
          for i in 1:size(A, 1) loop
            for j in 1:size(A, 1) loop
              P[i, j] := (if i == j then 1.0 else 0.0) + h*T[i, j]/(14.0 - k);
            end for;
          end for;
        end for;
        // (Phi = I + A h P, Gam = h P B)
        for i in 1:size(A, 1) loop
          g[i] := 0.0;
          for j in 1:size(A, 1) loop
            T[i, j] := 0.0;
            for l in 1:size(A, 1) loop
              T[i, j] := T[i, j] + A[i, l]*P[l, j];
            end for;
            g[i] := g[i] + P[i, j]*B[j];
          end for;
        end for;
        for i in 1:size(A, 1) loop
          Gam[i] := h*g[i];
          for j in 1:size(A, 1) loop
            Phi[i, j] := (if i == j then 1.0 else 0.0) + h*T[i, j];
          end for;
        end for;
        // (s doublings: Gam(2 h) = Gam(h) + Phi(h) Gam(h), Phi(2 h) = Phi(h)^2)
        for k in 1:60 loop
          if k <= s then
            for i in 1:size(A, 1) loop
              g[i] := Gam[i];
              for j in 1:size(A, 1) loop
                g[i] := g[i] + Phi[i, j]*Gam[j];
                T[i, j] := 0.0;
                for l in 1:size(A, 1) loop
                  T[i, j] := T[i, j] + Phi[i, l]*Phi[l, j];
                end for;
              end for;
            end for;
            for i in 1:size(A, 1) loop
              Gam[i] := g[i];
              for j in 1:size(A, 1) loop
                Phi[i, j] := T[i, j];
              end for;
            end for;
          end if;
        end for;
      end linearStep;

      function stepState "A linear model's state step over a time t: exp(A t)"
        input Real A[:, :];
        input Real t;
        output Real Phi[size(A, 1), size(A, 1)];
      protected
        Real Gam[size(A, 1)];
      algorithm
        (Phi, Gam) := linearStep(A, fill(0.0, size(A, 1)), t);
      end stepState;

      function stepInput "A linear model's input step over a time t, the input held: the integral of exp(A s) over 0..t, times B"
        input Real A[:, :];
        input Real B[size(A, 1)];
        input Real t;
        output Real Gam[size(A, 1)];
      protected
        Real Phi[size(A, 1), size(A, 1)];
      algorithm
        (Phi, Gam) := linearStep(A, B, t);
      end stepInput;

      function linearNext "A linear model's state a step on: Phi x + Gam v + f"
        input Real x[:];
        input Real Phi[size(x, 1), size(x, 1)];
        input Real Gam[size(x, 1)];
        input Real v "The input, as its deviation from the operating point";
        input Real f[size(x, 1)] "The drift's step";
        output Real next[size(x, 1)];
      algorithm
        for i in 1:size(x, 1) loop
          next[i] := Gam[i]*v + f[i];
          for j in 1:size(x, 1) loop
            next[i] := next[i] + Phi[i, j]*x[j];
          end for;
        end for;
      end linearNext;

      function linearOutput "A linear model's output: y0 + C x + D v"
        input Real x[:];
        input Real C[size(x, 1)];
        input Real D;
        input Real v "The input, as its deviation from the operating point";
        input Real y0;
        output Real y;
      algorithm
        y := y0 + D*v;
        for i in 1:size(x, 1) loop
          y := y + C[i]*x[i];
        end for;
      end linearOutput;

      function stepResponses "A linear model's controlled variable at each prediction step [move k, its step j] for a unit of move m alone (held over its part of the horizon, 0 elsewhere): G[k, j, m]"
        input Real Phi[:, :];
        input Real Gam[size(Phi, 1)];
        input Real C[size(Phi, 1)];
        input Real D;
        input Real u[:] "A plan (its size: the moves)";
        input Real w[:] "A move's steps' weights (their number: the steps)";
        output Real G[size(u, 1), size(w, 1), size(u, 1)];
      protected
        Real x[size(Phi, 1)];
        Real xn[size(Phi, 1)];
        Real v;
      algorithm
        for m in 1:size(u, 1) loop
          for i in 1:size(Phi, 1) loop
            x[i] := 0.0;
          end for;
          for k in 1:size(u, 1) loop
            v := if k == m then 1.0 else 0.0;
            for j in 1:size(w, 1) loop
              for i in 1:size(Phi, 1) loop
                xn[i] := Gam[i]*v;
                for l in 1:size(Phi, 1) loop
                  xn[i] := xn[i] + Phi[i, l]*x[l];
                end for;
              end for;
              G[k, j, m] := D*v;
              for i in 1:size(Phi, 1) loop
                x[i] := xn[i];
                G[k, j, m] := G[k, j, m] + C[i]*x[i];
              end for;
            end for;
          end for;
        end for;
      end stepResponses;

      function freeResponse "A linear model's controlled variable with no move from the state x on, at each prediction step [move, step]: y0 + C z, z stepped by Phi z + f"
        input Real x[:];
        input Real Phi[size(x, 1), size(x, 1)];
        input Real f[size(x, 1)] "The drift's step";
        input Real C[size(x, 1)];
        input Real y0;
        input Real u[:] "A plan (its size: the moves)";
        input Real w[:] "A move's steps' weights (their number: the steps)";
        output Real yf[size(u, 1), size(w, 1)];
      protected
        Real z[size(x, 1)];
        Real zn[size(x, 1)];
      algorithm
        for i in 1:size(x, 1) loop
          z[i] := x[i];
        end for;
        for k in 1:size(u, 1) loop
          for j in 1:size(w, 1) loop
            for i in 1:size(x, 1) loop
              zn[i] := f[i];
              for l in 1:size(x, 1) loop
                zn[i] := zn[i] + Phi[i, l]*z[l];
              end for;
            end for;
            yf[k, j] := y0;
            for i in 1:size(x, 1) loop
              z[i] := zn[i];
              yf[k, j] := yf[k, j] + C[i]*z[i];
            end for;
          end for;
        end for;
      end freeResponse;

      function restartedIf "The state, or 0 (its operating point) where its model changed"
        input Real x[:];
        input Boolean restart;
        output Real y[size(x, 1)];
      algorithm
        for i in 1:size(x, 1) loop
          y[i] := if restart then 0.0 else x[i];
        end for;
      end restartedIf;

      function startedIf "The observer's covariance, or at the start its first: the states unknown (1e4 times the measurement's variance, through C: a float carries that), the disturbance 0"
        input Real M[:, :];
        input Boolean start;
        input Real C[:];
        output Real M0[size(M, 1), size(M, 2)];
      protected
        Real cc;
      algorithm
        cc := 1e-30;
        for i in 1:size(C, 1) loop
          cc := cc + C[i]*C[i];
        end for;
        for i in 1:size(M, 1) loop
          for j in 1:size(M, 2) loop
            M0[i, j] := if not start then M[i, j] elseif i == j and i <= size(C, 1) then 1e4/cc else 0.0;
          end for;
        end for;
      end startedIf;

      function disturbanceDrift "The variance by which the observer lets the disturbance drift in a cycle, the measurement's 1: (k/g)^2, g what a unit of the manipulated variable held over the horizon does to the controlled one (G's last step, all moves)"
        input Real G[:, :, :] "Each move's step response";
        input Real k "The disturbance gain";
        output Real q;
      protected
        Real g;
      algorithm
        g := 0.0;
        for m in 1:size(G, 3) loop
          g := g + G[size(G, 1), size(G, 2), m];
        end for;
        q := if abs(g) > 1e-30 then (k/g)*(k/g) else 0.0;
      end disturbanceDrift;

      function observerGain "A Kalman filter's gain for the state and, last, the disturbance (an input beside the manipulated variable): K = M h'/(h M h' + 1), h = [C, D], M their covariance before the measurement, the measurement's variance 1"
        input Real M[:, :];
        input Real C[:];
        input Real D;
        output Real K[size(M, 1)];
      protected
        Real s;
      algorithm
        s := 1.0;
        for i in 1:size(M, 1) loop
          K[i] := M[i, size(M, 1)]*D;
          for j in 1:size(C, 1) loop
            K[i] := K[i] + M[i, j]*C[j];
          end for;
        end for;
        for i in 1:size(C, 1) loop
          s := s + C[i]*K[i];
        end for;
        s := s + D*K[size(M, 1)];
        for i in 1:size(M, 1) loop
          K[i] := K[i]/s;
        end for;
      end observerGain;

      function covarianceNext "The observer's covariance a cycle on: Aa (M - K h M) Aa' + Q, Aa = [Phi, Gam; 0, 1] (the disturbance an input that stays), Q the disturbance's drift q alone"
        input Real M[:, :];
        input Real K[size(M, 1)];
        input Real Phi[:, :];
        input Real Gam[size(Phi, 1)];
        input Real C[size(Phi, 1)];
        input Real D;
        input Real q;
        output Real next[size(M, 1), size(M, 2)];
      protected
        Real hm[size(M, 1)];
        Real P[size(M, 1), size(M, 2)];
        Real T[size(M, 1), size(M, 2)];
      algorithm
        // (P = M - K h M, the covariance after the measurement)
        for j in 1:size(M, 1) loop
          hm[j] := D*M[size(M, 1), j];
          for i in 1:size(Phi, 1) loop
            hm[j] := hm[j] + C[i]*M[i, j];
          end for;
        end for;
        for i in 1:size(M, 1) loop
          for j in 1:size(M, 1) loop
            P[i, j] := M[i, j] - K[i]*hm[j];
          end for;
        end for;
        // (T = Aa P)
        for j in 1:size(M, 1) loop
          for i in 1:size(Phi, 1) loop
            T[i, j] := Gam[i]*P[size(M, 1), j];
            for l in 1:size(Phi, 1) loop
              T[i, j] := T[i, j] + Phi[i, l]*P[l, j];
            end for;
          end for;
          T[size(M, 1), j] := P[size(M, 1), j];
        end for;
        // (next = T Aa' + Q)
        for i in 1:size(M, 1) loop
          for j in 1:size(Phi, 1) loop
            next[i, j] := T[i, size(M, 1)]*Gam[j];
            for l in 1:size(Phi, 1) loop
              next[i, j] := next[i, j] + T[i, l]*Phi[j, l];
            end for;
          end for;
          next[i, size(M, 1)] := T[i, size(M, 1)];
        end for;
        next[size(M, 1), size(M, 1)] := next[size(M, 1), size(M, 1)] + q;
        // (kept symmetric against rounding)
        for i in 1:size(M, 1) loop
          for j in 1:i loop
            next[i, j] := (next[i, j] + next[j, i])/2.0;
            next[j, i] := next[i, j];
          end for;
        end for;
      end covarianceNext;

      function correctedBy "The state as the measurement corrects it: x + K e, K's first elements the state's"
        input Real x[:];
        input Real K[:];
        input Real e;
        output Real corrected[size(x, 1)];
      algorithm
        for i in 1:size(x, 1) loop
          corrected[i] := x[i] + K[i]*e;
        end for;
      end correctedBy;

      function lastOf "A vector's last element (the observer's gain: the disturbance's)"
        input Real u[:];
        output Real y;
      algorithm
        y := u[size(u, 1)];
      end lastOf;

      function driftWith "The drift's step with a disturbance beside the manipulated variable: f + Gam d"
        input Real f[:];
        input Real Gam[size(f, 1)];
        input Real d;
        output Real fd[size(f, 1)];
      algorithm
        for i in 1:size(f, 1) loop
          fd[i] := f[i] + Gam[i]*d;
        end for;
      end driftWith;

      function linearPlan "The plan of least cost of a linear model's prediction yf + G v: coordinate descent, 20 sweeps; along a move the cost a quadratic (piecewise, where the prediction passes a limit), its least by a Newton step kept within vMin..vMax, halved where the cost would rise"
        input Real yf[:, :] "The prediction with no move [move, step]";
        input Real G[size(yf, 1), size(yf, 2), size(yf, 1)] "Each move's step response";
        input Real vStart[size(yf, 1)] "Where it starts";
        input Real vPrev "The move sent last";
        input Real r "Set point";
        input Real w[size(yf, 2)] "A move's steps' weights";
        input Real vMin;
        input Real vMax;
        input Real yMin;
        input Real yMax;
        input Real wMove;
        input Real wLimit;
        input Real span "The manipulated variable's range: a move's unit";
        output Real v[size(yf, 1)];
      protected
        Real y[size(yf, 1), size(yf, 2)];
        Real c;
        Real a;
        Real b;
        Boolean after;
        Real g;
        Real h;
        Real dv;
        Real over;
        Real yt;
        Real J0;
        Real J1;
      algorithm
        c := wMove/(span*span);
        for k in 1:size(v, 1) loop
          v[k] := min(vMax, max(vMin, vStart[k]));
        end for;
        for k in 1:size(yf, 1) loop
          for j in 1:size(yf, 2) loop
            y[k, j] := yf[k, j];
            for m in 1:size(v, 1) loop
              y[k, j] := y[k, j] + G[k, j, m]*v[m];
            end for;
          end for;
        end for;
        for sweep in 1:20 loop
          for m in 1:size(v, 1) loop
            // (the moves beside it: before the first, the one sent last)
            a := vPrev;
            b := 0.0;
            after := m < size(v, 1);
            for q in 1:size(v, 1) loop
              if q == m - 1 then
                a := v[q];
              end if;
              if q == m + 1 then
                b := v[q];
              end if;
            end for;
            g := 2.0*c*(v[m] - a) - (if after then 2.0*c*(b - v[m]) else 0.0);
            h := 2.0*c + (if after then 2.0*c else 0.0);
            J0 := c*(v[m] - a)*(v[m] - a) + (if after then c*(b - v[m])*(b - v[m]) else 0.0);
            for k in 1:size(yf, 1) loop
              for j in 1:size(yf, 2) loop
                over := if y[k, j] > yMax then y[k, j] - yMax elseif y[k, j] < yMin then y[k, j] - yMin else 0.0;
                g := g + 2.0*w[j]*(y[k, j] - r)*G[k, j, m] + 2.0*wLimit*over*G[k, j, m];
                h := h + 2.0*(w[j] + (if y[k, j] > yMax or y[k, j] < yMin then wLimit else 0.0))*G[k, j, m]*G[k, j, m];
                J0 := J0 + w[j]*(y[k, j] - r)*(y[k, j] - r) + wLimit*over*over;
              end for;
            end for;
            dv := if h > 0.0 then min(vMax, max(vMin, v[m] - g/h)) - v[m] else 0.0;
            // (halved while the cost would rise: past a limit's kink)
            J1 := J0;
            for trial in 1:10 loop
              J1 := c*(v[m] + dv - a)*(v[m] + dv - a) + (if after then c*(b - v[m] - dv)*(b - v[m] - dv) else 0.0);
              for k in 1:size(yf, 1) loop
                for j in 1:size(yf, 2) loop
                  yt := y[k, j] + G[k, j, m]*dv;
                  over := if yt > yMax then yt - yMax elseif yt < yMin then yt - yMin else 0.0;
                  J1 := J1 + w[j]*(yt - r)*(yt - r) + wLimit*over*over;
                end for;
              end for;
              if J1 > J0 then
                dv := dv/2.0;
              end if;
            end for;
            dv := if J1 > J0 then 0.0 else dv;
            v[m] := v[m] + dv;
            for k in 1:size(yf, 1) loop
              for j in 1:size(yf, 2) loop
                y[k, j] := y[k, j] + G[k, j, m]*dv;
              end for;
            end for;
          end for;
        end for;
      end linearPlan;

      model MPC "Model predictive controller: each cycle the plan of Moves moves of its manipulated variable over the horizon whose predicted controlled variable (its model: derivative, controlled) stays nearest the set point, within YMin..YMax, with little movement; the first move out. An observer corrects the model's state by the measurement and estimates an unmeasured disturbance, so that it holds the set point without offset"
        replaceable function derivative = TankLevel constrainedby Derivative "The model: dx/dt from the state x, the manipulated variable u, the disturbance d, the parameters ModelParameters (a function of your own: extends Derivative)";
        replaceable function controlled = FirstState constrainedby Output "The model's controlled variable from its state (a function of your own: extends Output)";
        parameter Integer States = 1 "Number of the model's states";
        parameter Real ModelParameters[:] = {1, 28.35, 3.13} "The model's parameters p (TankLevel: cross section in m2, feed at 100 % in m3/h, outflow at 1 m in m3/h)";
        parameter Real XStart[States] = fill(0.0, States) "The model's state at the start (corrected by the first measurement)";
        parameter Real Ts(unit = "s") = 2 "Cycle time" annotation(Evaluate = true);
        parameter Real Horizon(unit = "s") = 60 "How far it looks ahead";
        parameter Integer Moves = 3 "Moves of the manipulated variable over the horizon, each held for its part (1: one move held throughout)";
        parameter Integer StepsPerMove = 10 "Prediction steps of a move (each a Runge-Kutta step): the horizon in Moves*StepsPerMove steps";
        parameter Real UMin = 0 "Lower limit of the manipulated variable";
        parameter Real UMax = 100 "Upper limit of the manipulated variable";
        parameter Real YMin = -1e10 "Lower limit of the controlled variable (soft: passing it costs LimitWeight)";
        parameter Real YMax = 1e10 "Upper limit of the controlled variable (soft)";
        parameter Real MoveWeight = 0.5 "Weight of a move, in parts of the range UMax - UMin, against the controlled variable's deviation: more, calmer and slower";
        parameter Real LimitWeight = 1000 "Weight of passing a limit of the controlled variable";
        parameter Real StateGain[States] = {if i == 1 then 1.0 else 0.0 for i in 1:States} "Observer: how much of the measurement's error corrects each state (1, a measured state: the measurement itself); by default the first state alone, the others as the model has them";
        parameter Real DisturbanceGain = 0.15 "Observer: how much of the measurement's error a cycle adds to the disturbance d, in d's unit per the controlled variable's (0: none; offset-free control needs some)";
        Interfaces.RealInput SP "Set point of the controlled variable" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput PV "Controlled variable, measured" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealOutput Y(start = 0) "Manipulated variable UMin..UMax: the first move of the plan" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        discrete Real Disturbance(start = 0) "The disturbance d, as estimated";
        discrete Real Predicted(start = 0) "The controlled variable it predicts for the next cycle";
      protected
        parameter Real weights[StepsPerMove] = fill(1.0, StepsPerMove) "A move's prediction steps' weights";
        discrete Boolean first(start = true) "Its first cycle";
        discrete Real x[States](each start = 0) "The model's state, as the measurement corrects it";
        discrete Real predicted[States](each start = 0) "The state it predicted for this cycle";
        discrete Real moves[Moves](each start = 0) "The plan";
        discrete Real e(start = 0) "The measurement less the prediction";
      equation
        assert(UMax >= UMin, "MPC: its UMax must not be below its UMin");
        when sample(0, Ts) then
          first = false;
          // (the observer: the prediction corrected by the measurement; the disturbance as it accumulates)
          e = PV - controlled(if pre(first) then XStart else pre(predicted), ModelParameters);
          x = observed(if pre(first) then XStart else pre(predicted), StateGain, e);
          Disturbance = if pre(first) then 0.0 else pre(Disturbance) + DisturbanceGain*e;
          // (the plan of least cost from last cycle's, one move on; its first move out)
          moves = plan(x, shiftedPlan(pre(moves)), pre(Y), SP, Disturbance, ModelParameters, weights, Horizon/(Moves*StepsPerMove), UMin, UMax, YMin, YMax, MoveWeight, LimitWeight, function derivative(), function controlled());
          Y = firstMove(moves);
          predicted = rk4(x, Y, Disturbance, ModelParameters, Ts, function derivative());
          Predicted = controlled(predicted, ModelParameters);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, -40}, {85, -40}}, color = {63, 63, 70}), Line(points = {{-10, -45}, {-10, 45}}, color = {160, 160, 164}), Line(points = {{-85, -25}, {-60, -20}, {-35, -5}, {-10, 10}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-10, 10}, {20, 22}, {50, 26}, {85, 27}}, color = {37, 99, 235}, thickness = 0.5, pattern = LinePattern.Dash), Line(points = {{-85, 28}, {85, 28}}, color = {63, 63, 70}, pattern = LinePattern.Dot), Text(extent = {{-80, 55}, {-20, 35}}, textString = "MPC"), Text(extent = {{15, 0}, {95, -30}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end MPC;

      model LinearMPC "Linear model predictive controller: its model x' = A x + B (u - U0), y = Y0 + C x + D (u - U0) around an operating point (a linearization of the plant: fabelica's linear analysis gives one), discretized exactly; each cycle the plan of Moves moves of its manipulated variable over the horizon whose prediction (the free response and the moves' step responses) stays nearest the set point, within YMin..YMax, with little movement, a quadratic problem solved in a fixed number of sweeps; the first move out. An observer (a Kalman filter) starts the model where the measurement is and estimates a disturbance beside the manipulated variable, so that it holds the set point without offset though the plant differs from its model; its matrices may be set while it runs (by an APC above it)"
        parameter Integer States = 1 "Number of the model's states";
        parameter Real A[States, States] = -0.1*identity(States) "The model: x' = A x + B (u - U0)";
        parameter Real B[States] = fill(0.1, States) "The model's input vector";
        parameter Real C[States] = {if i == 1 then 1.0 else 0.0 for i in 1:States} "The model's output: y = Y0 + C x + D (u - U0)";
        parameter Real D = 0 "The model's feedthrough";
        parameter Real F[States] = fill(0.0, States) "The model's drift at its operating point: dx/dt there (0 at a steady state)";
        parameter Integer ModelVersion = 0 "Its model's version: when it changes (an APC gave it a new model), the model's state starts again at its new operating point, and the observer with it (its disturbance at 0)";
        parameter Real U0 = 0 "The manipulated variable at the model's operating point";
        parameter Real Y0 = 0 "The controlled variable at the model's operating point";
        parameter Real Ts(unit = "s") = 2 "Cycle time" annotation(Evaluate = true);
        parameter Real Horizon(unit = "s") = 60 "How far it looks ahead";
        parameter Integer Moves = 3 "Moves of the manipulated variable over the horizon, each held for its part (1: one move held throughout)";
        parameter Integer StepsPerMove = 10 "Prediction steps of a move: the horizon in Moves*StepsPerMove steps (exact steps of the model: as many as the cost's resolution needs)";
        parameter Real UMin = 0 "Lower limit of the manipulated variable";
        parameter Real UMax = 100 "Upper limit of the manipulated variable";
        parameter Real YMin = -1e10 "Lower limit of the controlled variable (soft: passing it costs LimitWeight)";
        parameter Real YMax = 1e10 "Upper limit of the controlled variable (soft)";
        parameter Real MoveWeight = 0.5 "Weight of a move, in parts of the range UMax - UMin, against the controlled variable's deviation: more, calmer and slower";
        parameter Real LimitWeight = 1000 "Weight of passing a limit of the controlled variable";
        parameter Real StateGain[States] = fill(0.0, States) "No longer used (the observer works its gains out by itself): kept so that a diagram that sets it still runs; to go with a later version";
        parameter Real DisturbanceGain = 1 "Observer: how fast a lasting difference between the measurement and the model becomes a disturbance beside the manipulated variable, which the plan then makes up for (more: faster, and more of the measurement's noise in the manipulated variable; 0: none, the difference an offset of the controlled variable alone, as DMC has it)";
        Interfaces.RealInput SP "Set point of the controlled variable" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput PV "Controlled variable, measured" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealOutput Y(start = 0) "Manipulated variable UMin..UMax: the first move of the plan" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        discrete Real Disturbance(start = 0) "The disturbance as estimated: what acts on the plant beside the manipulated variable, in its unit";
        discrete Real Offset(start = 0) "The measurement less the model: the controlled variable's offset";
        discrete Real Predicted(start = 0) "The controlled variable it predicts for the next cycle";
      protected
        parameter Real weights[StepsPerMove] = fill(1.0, StepsPerMove) "A move's prediction steps' weights";
        discrete Real Phi[States, States](each start = 0) "The model's state step over a prediction step";
        discrete Real Gam[States](each start = 0) "Its input step";
        discrete Real PhiTs[States, States](each start = 0) "The model's state step over a cycle";
        discrete Real GamTs[States](each start = 0) "Its input step";
        discrete Real GamF[States](each start = 0) "The drift's step over a prediction step";
        discrete Real GamFTs[States](each start = 0) "The drift's step over a cycle";
        discrete Integer version(start = 0) "The model's version last cycle";
        discrete Real G[Moves, StepsPerMove, Moves](each start = 0) "Each move's step response";
        discrete Boolean first(start = true) "Its first cycle";
        discrete Real vSent(start = 0) "The move sent last, as its deviation from U0";
        discrete Real xp[States](each start = 0) "The model's state a cycle on, before the measurement";
        discrete Real x[States](each start = 0) "The model's state, as the measurement corrects it";
        discrete Real v[Moves](each start = 0) "The plan, as deviations from U0";
        discrete Real e(start = 0) "The measurement less the model";
        discrete Real M[States + 1, States + 1](each start = 0) "The observer's covariance of the state and the disturbance, before the measurement";
        discrete Real K[States + 1](each start = 0) "The observer's gain: the state's, then the disturbance's";
        discrete Real dWas(start = 0) "The disturbance the cycle starts from: last cycle's, 0 with a new model";
      equation
        assert(UMax >= UMin, "LinearMPC: its UMax must not be below its UMin");
        when sample(0, Ts) then
          first = false;
          // (the model discretized: each cycle, as its matrices may change while it runs)
          Phi = stepState(A, Horizon/(Moves*StepsPerMove));
          Gam = stepInput(A, B, Horizon/(Moves*StepsPerMove));
          PhiTs = stepState(A, Ts);
          GamTs = stepInput(A, B, Ts);
          GamF = stepInput(A, F, Horizon/(Moves*StepsPerMove));
          GamFTs = stepInput(A, F, Ts);
          version = ModelVersion;
          G = stepResponses(Phi, Gam, C, D, pre(v), weights);
          // (the model a cycle on with the move sent and the disturbance; the measurement less it corrects the
          // state and the disturbance by a Kalman filter's gain, at the start the state alone: the model
          // starts where the measurement is; what is left an offset)
          vSent = if pre(first) then 0.0 else pre(Y) - U0;
          // (a new model: the observer starts anew with it, as at the first cycle: the disturbance it
          // estimated was the old model's, its covariance the old model's too)
          dWas = if ModelVersion <> pre(version) then 0.0 else pre(Disturbance);
          xp = linearNext(restartedIf(pre(x), ModelVersion <> pre(version)), PhiTs, GamTs, vSent + dWas, GamFTs);
          e = PV - linearOutput(xp, C, D, vSent + dWas, Y0);
          K = observerGain(startedIf(pre(M), pre(first) or ModelVersion <> pre(version), C), C, D);
          x = correctedBy(xp, K, e);
          Disturbance = dWas + lastOf(K)*e;
          M = covarianceNext(startedIf(pre(M), pre(first) or ModelVersion <> pre(version), C), K, PhiTs, GamTs, C, D, disturbanceDrift(G, DisturbanceGain));
          Offset = PV - linearOutput(x, C, D, vSent + Disturbance, Y0);
          // (the plan of least cost from last cycle's, one move on: the free response, the disturbance in it, and the moves' step responses)
          v = linearPlan(freeResponse(x, Phi, driftWith(GamF, Gam, Disturbance), C, Y0 + Offset + D*Disturbance, pre(v), weights), G, shiftedPlan(pre(v)), vSent, SP, weights, UMin - U0, UMax - U0, YMin, YMax, MoveWeight, LimitWeight, max(UMax - UMin, 1e-9));
          Y = U0 + firstMove(v);
          Predicted = linearOutput(linearNext(x, PhiTs, GamTs, Y - U0 + Disturbance, GamFTs), C, D, Y - U0 + Disturbance, Y0) + Offset;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-85, -40}, {85, -40}}, color = {63, 63, 70}), Line(points = {{-10, -45}, {-10, 45}}, color = {160, 160, 164}), Line(points = {{-85, -25}, {-60, -20}, {-35, -5}, {-10, 10}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-10, 10}, {20, 22}, {50, 26}, {85, 27}}, color = {37, 99, 235}, thickness = 0.5, pattern = LinePattern.Dash), Line(points = {{-85, 28}, {85, 28}}, color = {63, 63, 70}, pattern = LinePattern.Dot), Text(extent = {{-80, 55}, {-20, 35}}, textString = "LMPC"), Text(extent = {{15, 0}, {95, -30}}, textString = DynamicSelect("", String(Y, format = ".0f")), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LinearMPC;
    end Predictive;

    package Learned "Controllers learned on the plant: a small neural network that corrects another controller's output, its weights trained by fabelica on the diagram (Learn). Sampled: it runs as a PLC task, and exports as C and Structured Text"
      package Internal "What the learned controllers are made of"
        function squash "tanh(x), written through exp (the code export has no tanh), its argument held within -20..20"
          input Real x;
          output Real y;
        algorithm
          y := 1 - 2/(exp(2*min(max(x, -20), 20)) + 1);
        end squash;

        function forward "A network's output: the observations x normalized, (x - mean)/scale, through two hidden layers of tanh, W1 and W2, to a linear output W3"
          input Real x[:] "Observations";
          input Real mean[size(x, 1)];
          input Real scale[size(x, 1)];
          input Real W1[:, size(x, 1)];
          input Real B1[size(W1, 1)];
          input Real W2[:, size(W1, 1)];
          input Real B2[size(W2, 1)];
          input Real W3[size(W2, 1)];
          input Real B3;
          output Real y "The network's output";
        protected
          Real h1[size(W1, 1)];
          Real h2[size(W2, 1)];
        algorithm
          for i in 1:size(W1, 1) loop
            h1[i] := B1[i];
            for j in 1:size(x, 1) loop
              h1[i] := h1[i] + W1[i, j]*(x[j] - mean[j])/max(scale[j], 1e-9);
            end for;
            h1[i] := squash(h1[i]);
          end for;
          for i in 1:size(W2, 1) loop
            h2[i] := B2[i];
            for j in 1:size(W1, 1) loop
              h2[i] := h2[i] + W2[i, j]*h1[j];
            end for;
            h2[i] := squash(h2[i]);
          end for;
          y := B3;
          for i in 1:size(W2, 1) loop
            y := y + W3[i]*h2[i];
          end for;
        end forward;
        model MLPTraining "MLPController with its weights as inputs: what a training compiles once and runs with each candidate's weights"
          parameter Integer NIn = 1 "Number of observations, the elements of X";
          parameter Integer H1 = 8 "Neurons of the first hidden layer";
          parameter Integer H2 = 8 "Neurons of the second hidden layer";
          input Real W1[H1, NIn] "The first hidden layer's weights: row i, neuron i's of each observation (normalized)";
          input Real B1[H1] "The first hidden layer's biases";
          input Real W2[H2, H1] "The second hidden layer's weights: row i, neuron i's of each neuron of the first";
          input Real B2[H2] "The second hidden layer's biases";
          input Real W3[H2] "The output's weights of the second hidden layer's neurons";
          input Real B3 "The output's bias";
          parameter Real XMean[NIn] = fill(0.0, NIn) "Each observation's middle: the network sees (X - XMean)/XScale";
          parameter Real XScale[NIn] = fill(1.0, NIn) "Each observation's spread, above 0 (taken as 1e-9 at least): the network sees (X - XMean)/XScale";
          parameter Real ResidualMax = 1 "The largest correction: Residual = ResidualMax*tanh(the network's output), in Baseline's unit";
          parameter Real YMin = -1e10 "Lower limit of Y";
          parameter Real YMax = 1e10 "Upper limit of Y";
          parameter Real Ts(unit = "s") = 0.02 "Cycle time" annotation(Evaluate = true);
          Interfaces.RealInput X[NIn] "Observations: what the network sees, X[1] .. X[NIn]" annotation(Placement(transformation(extent = {{-120, 50}, {-100, -10}})));
          Interfaces.RealInput Baseline "The output of the controller it corrects" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
          Interfaces.RealOutput Y(start = 0) "Baseline + Residual, within YMin..YMax" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
          Interfaces.BooleanOutput Fault(start = false) "An observation that is not a finite number this cycle (NaN, infinite): Residual 0 and Y the baseline for the cycle, the observations held as the cycle before" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
          discrete Real Residual(start = 0) "The correction, -ResidualMax..ResidualMax, each cycle";
        protected
          discrete Real x[NIn](each start = 0) "The observations as this cycle read them";
        equation
          when sample(0, Ts) then
            Fault = sum(if abs(X[i]) < Modelica.Constants.inf then 0 else 1 for i in 1:NIn) > 0 "a NaN or an infinity (inf, the largest number, the C's float infinity): a comparison with a NaN is false";
            x = if Fault then pre(x) else X;
            Residual = if Fault then 0 else ResidualMax*squash(forward(x, XMean, XScale, W1, B1, W2, B2, W3, B3));
          end when;
          Y = min(max(Baseline + Residual, YMin), YMax);
          annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-55, 30}, {-21, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 30}, {-21, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 30}, {-21, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 30}, {-21, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 0}, {-21, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 0}, {-21, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 0}, {-21, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 0}, {-21, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, -30}, {-21, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, -30}, {-21, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, -30}, {-21, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, -30}, {-21, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 36}, {23, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 36}, {23, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 36}, {23, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 36}, {23, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 12}, {23, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 12}, {23, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 12}, {23, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 12}, {23, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -12}, {23, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -12}, {23, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -12}, {23, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -12}, {23, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -36}, {23, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -36}, {23, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -36}, {23, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -36}, {23, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{37, 36}, {63, 0}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{37, 12}, {63, 0}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{37, -12}, {63, 0}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{37, -36}, {63, 0}}, color = {63, 63, 70}, thickness = 0.25), Ellipse(extent = {{-69, 37}, {-55, 23}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-69, 7}, {-55, -7}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-69, -23}, {-55, -37}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-21, 43}, {-7, 29}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-21, 19}, {-7, 5}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-21, -5}, {-7, -19}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-21, -29}, {-7, -43}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23, 43}, {37, 29}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23, 19}, {37, 5}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23, -5}, {37, -19}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23, -29}, {37, -43}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{63, 7}, {77, -7}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
        end MLPTraining;
      end Internal;

      model MLPController "A controller learned on its plant: a correction of another controller's output, Y = Baseline + Residual within YMin..YMax, Residual = ResidualMax*tanh(a network's output) each cycle of Ts. The network sees the observations X normalized, (X - XMean)/XScale, through two hidden layers of tanh (H1 and H2 neurons) to a linear output; its weights W1, B1, W2, B2, W3, B3 are parameters, which fabelica trains on the diagram it is placed in (Learn: a cost over runs of the diagram in scenarios of its own, by CMA-ES). With its weights at 0 it passes the baseline. An observation that is not a finite number (NaN, infinite) sets Fault and makes Y the baseline for that cycle. Sampled: it runs as a PLC task, and exports as C and Structured Text"
        parameter Integer NIn = 1 "Number of observations, the elements of X";
        parameter Integer H1 = 8 "Neurons of the first hidden layer";
        parameter Integer H2 = 8 "Neurons of the second hidden layer";
        parameter Real W1[H1, NIn] = fill(0.0, H1, NIn) "The first hidden layer's weights: row i, neuron i's of each observation (normalized)";
        parameter Real B1[H1] = fill(0.0, H1) "The first hidden layer's biases";
        parameter Real W2[H2, H1] = fill(0.0, H2, H1) "The second hidden layer's weights: row i, neuron i's of each neuron of the first";
        parameter Real B2[H2] = fill(0.0, H2) "The second hidden layer's biases";
        parameter Real W3[H2] = fill(0.0, H2) "The output's weights of the second hidden layer's neurons";
        parameter Real B3 = 0 "The output's bias";
        parameter Real XMean[NIn] = fill(0.0, NIn) "Each observation's middle: the network sees (X - XMean)/XScale";
        parameter Real XScale[NIn] = fill(1.0, NIn) "Each observation's spread, above 0 (taken as 1e-9 at least): the network sees (X - XMean)/XScale";
        parameter Real ResidualMax = 1 "The largest correction: Residual = ResidualMax*tanh(the network's output), in Baseline's unit";
        parameter Real YMin = -1e10 "Lower limit of Y";
        parameter Real YMax = 1e10 "Upper limit of Y";
        parameter Real Ts(unit = "s") = 0.02 "Cycle time" annotation(Evaluate = true);
        Interfaces.RealInput X[NIn] "Observations: what the network sees, X[1] .. X[NIn]" annotation(Placement(transformation(extent = {{-120, 50}, {-100, -10}})));
        Interfaces.RealInput Baseline "The output of the controller it corrects" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealOutput Y(start = 0) "Baseline + Residual, within YMin..YMax" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanOutput Fault(start = false) "An observation that is not a finite number this cycle (NaN, infinite): Residual 0 and Y the baseline for the cycle, the observations held as the cycle before" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        discrete Real Residual(start = 0) "The correction, -ResidualMax..ResidualMax, each cycle";
      protected
        discrete Real x[NIn](each start = 0) "The observations as this cycle read them";
      equation
        when sample(0, Ts) then
          Fault = sum(if abs(X[i]) < Modelica.Constants.inf then 0 else 1 for i in 1:NIn) > 0 "a NaN or an infinity (inf, the largest number, the C's float infinity): a comparison with a NaN is false";
          x = if Fault then pre(x) else X;
          Residual = if Fault then 0 else ResidualMax*Internal.squash(Internal.forward(x, XMean, XScale, W1, B1, W2, B2, W3, B3));
        end when;
        Y = min(max(Baseline + Residual, YMin), YMax);
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-55, 30}, {-21, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 30}, {-21, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 30}, {-21, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 30}, {-21, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 0}, {-21, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 0}, {-21, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 0}, {-21, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, 0}, {-21, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, -30}, {-21, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, -30}, {-21, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, -30}, {-21, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-55, -30}, {-21, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 36}, {23, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 36}, {23, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 36}, {23, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 36}, {23, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 12}, {23, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 12}, {23, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 12}, {23, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, 12}, {23, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -12}, {23, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -12}, {23, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -12}, {23, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -12}, {23, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -36}, {23, 36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -36}, {23, 12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -36}, {23, -12}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{-7, -36}, {23, -36}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{37, 36}, {63, 0}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{37, 12}, {63, 0}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{37, -12}, {63, 0}}, color = {63, 63, 70}, thickness = 0.25), Line(points = {{37, -36}, {63, 0}}, color = {63, 63, 70}, thickness = 0.25), Ellipse(extent = {{-69, 37}, {-55, 23}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-69, 7}, {-55, -7}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-69, -23}, {-55, -37}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-21, 43}, {-7, 29}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-21, 19}, {-7, 5}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-21, -5}, {-7, -19}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-21, -29}, {-7, -43}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23, 43}, {37, 29}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23, 19}, {37, 5}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23, -5}, {37, -19}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23, -29}, {37, -43}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{63, 7}, {77, -7}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end MLPController;
    end Learned;

    package MTP "A process equipment assembly (PEA) after VDI/VDE/NAMUR 2658 (Module Type Package): its services with their state machine, their procedures, the parameters the POL sets and the values it reads, as blocks a PLC runs (sampled every Ts, exported as C and Structured Text). Each block's attributes are named as the guideline's; fabelica writes the MTP of a diagram of them"
      package Types "The codes of VDI/VDE/NAMUR 2658: operation and source modes, the states (StateCur), the commands (CommandOp/Int/Ext, CommandEn's bits), the units (VUnit)"
        constant Integer Off = 1, Operator = 2, Automatic = 3 "Operation modes";
        constant Integer Int = 1, Ext = 2 "Source modes: internal (the PEA), external (the POL)";
        constant Integer Man = 2 "An active element's source mode Manual (sheet 3): the POL's set point, as Ext a service's";
        constant Integer Stopped = 4, Starting = 8, Idle = 16, Paused = 32, Execute = 64, Stopping = 128, Aborting = 256, Aborted = 512, Holding = 1024, Held = 2048, Unholding = 4096, Pausing = 8192, Resuming = 16384, Resetting = 32768, Completing = 65536, Completed = 131072 "States: StateCur";
        constant Integer Reset = 2, Start = 4, Stop = 8, Hold = 16, Unhold = 32, Pause = 64, Resume = 128, Abort = 256, Restart = 512, Complete = 1024 "Commands, and the bits of CommandEn";
        type Unit = enumeration(percent "%", bar "bar", degC "°C", K "K", m3h "m³/h", kgs "kg/s", m "m", mm "mm", l "l", kW "kW", s "s", minute "min", none "no unit") "A value's unit, written as its MTP code (VUnit)";
      end Types;

      connector ProcedurePort "A service's port to one of its procedures"
        output Integer State "The service's StateCur";
        output Boolean Selected "This procedure is ProcedureCur";
        output Boolean Online "The service is not Offline";
        output Integer Mode "The service's operation mode: its synced parameters' (Sync)";
        output Boolean ApplyExt, ApplyOp, ApplyInt "The service's ProcParamApplyExt, …Op, …Int: its synced procedure parameters apply";
        output Boolean Freeze "The service's ReportValueFreeze";
        input Boolean Done "The procedure's logic is through";
        input Boolean SelfCompleting "The procedure ends by itself (Done)";
        input Boolean Recipe "A recipe's step is connected to the procedure (a ServiceStep): it calls it, not the POL";
        input Boolean Request "A recipe's step calls the procedure now";
        annotation(Icon(graphics = {Rectangle(extent = {{-80, 80}, {80, -80}}, lineColor = {91, 33, 182}, fillColor = {91, 33, 182}, fillPattern = FillPattern.Solid)}));
      end ProcedurePort;
      connector ProcedureSocket "A procedure's link to its service: to the service's Procedures[i], i its ProcedureID"
        input Integer State;
        input Boolean Selected;
        input Boolean Online;
        input Integer Mode;
        input Boolean ApplyExt, ApplyOp, ApplyInt;
        input Boolean Freeze;
        output Boolean Done;
        output Boolean SelfCompleting;
        output Boolean Recipe;
        output Boolean Request;
        annotation(Icon(graphics = {Rectangle(extent = {{-80, 80}, {80, -80}}, lineColor = {91, 33, 182}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
      end ProcedureSocket;
      connector ParameterPort "Where parameters and values connect: a procedure's (its procedure parameters, its process values and report values) or a service's Configuration"
        output Integer State "The service's StateCur";
        output Boolean Take "VOut takes VReq now";
        output Integer Mode "The service's operation mode: a synced parameter's (Sync)";
        output Boolean ApplyExt, ApplyOp, ApplyInt "The service's applies for its synced parameters (ProcParamApply…, ConfigParamApply…)";
        output Boolean Freeze "The service's ReportValueFreeze: its report values frozen";
        annotation(Icon(graphics = {Polygon(points = {{0, 90}, {90, 0}, {0, -90}, {-90, 0}, {0, 90}}, lineColor = {91, 33, 182}, fillColor = {91, 33, 182}, fillPattern = FillPattern.Solid)}));
      end ParameterPort;
      connector ParameterSocket "A parameter's or a value's link to its procedure or service"
        input Integer State;
        input Boolean Take;
        input Integer Mode;
        input Boolean ApplyExt, ApplyOp, ApplyInt;
        input Boolean Freeze;
        annotation(Icon(graphics = {Polygon(points = {{0, 90}, {90, 0}, {0, -90}, {-90, 0}, {0, 90}}, lineColor = {91, 33, 182}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
      end ParameterSocket;
      connector CallPort "A recipe's step's link to the procedure it calls (a ServiceStep's Service, to a procedure's Call[i])"
        output Boolean Present "The step is there: the recipe calls the procedure, not the POL";
        output Boolean Request "The step calls the procedure: while it is active";
        input Integer State "The service's StateCur";
        annotation(Icon(graphics = {Ellipse(extent = {{-80, 80}, {80, -80}}, lineColor = {91, 33, 182}, fillColor = {91, 33, 182}, fillPattern = FillPattern.Solid)}));
      end CallPort;
      connector CallSocket "A procedure's link to a recipe's step that calls it (left open: the POL calls it)"
        input Boolean Present;
        input Boolean Request;
        output Integer State;
        annotation(Icon(graphics = {Ellipse(extent = {{-80, 80}, {80, -80}}, lineColor = {91, 33, 182}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
      end CallSocket;

      package Internal "The state machine's rules and the modes', as functions"
        function mode "The operation mode after a cycle's requests: Off and Automatic each reached from Operator, Operator from both; Off before Operator before Automatic (sheet 3, 7.10.1)"
          input Integer m;
          input Boolean off, op, aut;
          output Integer next;
        algorithm
          next := m;
          if m == Types.Off and op then
            next := Types.Operator;
          elseif m == Types.Operator and off then
            next := Types.Off;
          elseif m == Types.Operator and aut then
            next := Types.Automatic;
          elseif m == Types.Automatic and op then
            next := Types.Operator;
          end if;
        end mode;

        function source "The source mode after a cycle's requests (Ext before Int)"
          input Integer s;
          input Boolean int, ext;
          output Integer next;
        algorithm
          next := if ext then Types.Ext elseif int then Types.Int else s;
        end source;

        function selected "n flags, the p-th set"
          input Integer p;
          input Integer n;
          output Boolean y[n];
        algorithm
          for i in 1:n loop
            y[i] := i == p;
          end for;
        end selected;

        function level "The level of state s (sheet 4, 6.2.2.1): a command of a level is taken in the states of that level and those below it"
          input Integer s;
          output Integer l;
        algorithm
          l := if s == Types.Execute or s == Types.Pausing or s == Types.Paused or s == Types.Resuming then 1
            elseif s == Types.Starting or s == Types.Completing or s == Types.Unholding then 2
            elseif s == Types.Holding or s == Types.Held then 3
            elseif s == Types.Stopping or s == Types.Stopped then 4 else 5;
        end level;

        function commandEn "CommandEn: the bits of the commands state s takes (req: the procedure requested; cont: the current procedure is continuous)"
          input Integer s;
          input Integer req;
          input Boolean cont;
          output Integer en;
        protected
          Integer l = level(s);
        algorithm
          en := (if s == Types.Completed or s == Types.Stopped or s == Types.Aborted then Types.Reset else 0)
            + (if s == Types.Idle and req > 0 then Types.Start else 0)
            + (if l <= 3 then Types.Stop else 0)
            + (if l <= 2 then Types.Hold else 0)
            + (if s == Types.Held then Types.Unhold else 0)
            + (if s == Types.Execute then Types.Pause + Types.Restart else 0)
            + (if s == Types.Paused then Types.Resume else 0)
            + (if l <= 4 then Types.Abort else 0)
            + (if l == 1 and cont then Types.Complete else 0);
        end commandEn;

        function takes "Whether state s takes command cmd: CommandEn's rule without its bits (the code export has no div of a variable)"
          input Integer s;
          input Integer cmd;
          input Integer req;
          input Boolean cont;
          output Boolean ok;
        protected
          Integer l = level(s);
        algorithm
          ok := cmd == Types.Reset and (s == Types.Completed or s == Types.Stopped or s == Types.Aborted)
            or cmd == Types.Start and s == Types.Idle and req > 0
            or cmd == Types.Stop and l <= 3
            or cmd == Types.Hold and l <= 2
            or cmd == Types.Unhold and s == Types.Held
            or (cmd == Types.Pause or cmd == Types.Restart) and s == Types.Execute
            or cmd == Types.Resume and s == Types.Paused
            or cmd == Types.Abort and l <= 4
            or cmd == Types.Complete and l == 1 and cont;
        end takes;

        function called "The first procedure a recipe's step calls, its ProcedureID; 0: none"
          input Boolean r[:];
          output Integer i;
        algorithm
          i := 0;
          for k in size(r, 1):-1:1 loop
            if r[k] then
              i := k;
            end if;
          end for;
        end called;

        function anyOf "Whether any of r is true"
          input Boolean r[:];
          output Boolean y;
        algorithm
          y := false;
          for k in 1:size(r, 1) loop
            y := y or r[k];
          end for;
        end anyOf;

        function serviceNext "The service's state after a cycle: a fault aborts; else a command the state takes; else a transient state's end once the PEA's logic is no longer busy in it (SC); else Execute's own end, a self-completing procedure done"
          input Integer s;
          input Integer cmd;
          input Integer req;
          input Boolean cont;
          input Boolean done;
          input Boolean fault;
          input Boolean busy "The PEA's logic still works in the transient state: no state change (SC) yet";
          output Integer next;
        protected
          Integer c = if takes(s, cmd, req, cont) then cmd else 0 "The command, if taken";
        algorithm
          next := if fault and level(s) <= 4 then Types.Aborting
            elseif c == Types.Abort then Types.Aborting
            elseif c == Types.Stop then Types.Stopping
            elseif c == Types.Hold then Types.Holding
            elseif c == Types.Complete then Types.Completing
            elseif c == Types.Pause then Types.Pausing
            elseif c == Types.Resume then Types.Resuming
            elseif c == Types.Unhold then Types.Unholding
            elseif c == Types.Restart or c == Types.Start then Types.Starting
            elseif c == Types.Reset then Types.Resetting
            elseif busy and not steady(s) then s
            elseif s == Types.Starting or s == Types.Unholding or s == Types.Resuming then Types.Execute
            elseif s == Types.Execute and done then Types.Completing
            elseif s == Types.Completing then Types.Completed
            elseif s == Types.Pausing then Types.Paused
            elseif s == Types.Holding then Types.Held
            elseif s == Types.Stopping then Types.Stopped
            elseif s == Types.Aborting then Types.Aborted
            elseif s == Types.Resetting then Types.Idle
            else s;
        end serviceNext;

        function steady "Whether state s is not a transient one: a configuration parameter takes its request then"
          input Integer s;
          output Boolean y;
        algorithm
          y := s == Types.Idle or s == Types.Execute or s == Types.Paused or s == Types.Held or s == Types.Completed or s == Types.Stopped or s == Types.Aborted;
        end steady;

        function unitCode "A unit's MTP code (VUnit)"
          input Types.Unit u;
          output Integer code;
        algorithm
          code := if u == Types.Unit.percent then 1342 elseif u == Types.Unit.bar then 1137 elseif u == Types.Unit.degC then 1001 elseif u == Types.Unit.K then 1000 elseif u == Types.Unit.m3h then 1349 elseif u == Types.Unit.kgs then 1322 elseif u == Types.Unit.m then 1010 elseif u == Types.Unit.mm then 1013 elseif u == Types.Unit.l then 1038 elseif u == Types.Unit.kW then 1190 elseif u == Types.Unit.s then 1054 elseif u == Types.Unit.minute then 1058 else 0;
        end unitCode;
      end Internal;

      model Service "A service of the PEA (ServiceControl, VDI/VDE/NAMUR 2658-4): the full state machine (16 states, its transient ones a cycle each), run once a cycle Ts as a PLC task runs it. The POL commands it by CommandExt and chooses a procedure by ProcedureExt (in Automatic with the source External; in Operator by CommandOp and ProcedureOp); where a recipe's ServiceStep is connected to one of its procedures, the steps do so in the POL's place (Start from Idle, Reset once none calls). StateCur, CommandEn and ProcedureCur report. Its procedures connect to Procedures[i], i their ProcedureID; its configuration parameters to Configuration. Fault aborts it. A procedure's Done (self-completing) and Fault are taken a cycle later, as a PLC reads what the logic after it wrote"
        parameter Integer NumberOfProcedures = 1 "Its procedures: Procedures[1..n], each a ProcedureID";
        parameter Integer ModeAtStart = Types.Operator "Its operation mode at the start: Types.Off (1), Operator (2), Automatic (3)";
        parameter Integer SourceAtStart = Types.Ext "Its source mode at the start (in Automatic): Types.Int (1), Ext (2)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source mode (SrcIntAut, SrcExtAut; SrcChannel 1), not the operator (SrcIntOp, SrcExtOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        parameter String PositionTexts[:] = fill("", 0) "Its position texts, PosTextID 1, 2 … (in the MTP's TextSet)" annotation(Dialog(group = "Texts"));
        parameter String Questions[:] = fill("", 0) "Its questions to the operator, each with its answers after a bar, \"Vessel clean?|Yes|No\": InteractQuestionID 1, 2 …, InteractAnswerID 1, 2 … (in the MTP's TextSet)" annotation(Dialog(group = "Texts"));
        ProcedurePort Procedures[NumberOfProcedures] "To its procedures, Procedures[i] to the one whose ProcedureID is i" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        ParameterPort Configuration "To its configuration parameters" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        Interfaces.BooleanInput Fault "The PEA aborts it (an interlock)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanInput Busy "1 while the PEA's logic still works in a transient state (Starting, Stopping, Aborting …): the state holds until it is 0, its state change (SC); open, 0: a cycle each" annotation(Placement(transformation(extent = {{-120, -40}, {-100, -20}})));
        input Boolean ProcParamApplyExt = false, ProcParamApplyOp = false "The POL, the operator: all synced procedure parameters apply (pulses)";
        input Boolean ConfigParamApplyExt = false, ConfigParamApplyOp = false "The POL, the operator: all synced configuration parameters apply (pulses)";
        input Boolean ProcParamApplyInt = false, ConfigParamApplyInt = false "The PEA's logic: all synced procedure, configuration parameters apply";
        input Boolean ReportValueFreeze = false "The POL: its report values frozen";
        output Boolean ProcParamApplyEn = true, ConfigParamApplyEn = true "It takes a service-wide apply (its parameters take requests)";
        input Integer CommandOp = 0, CommandExt = 0, CommandInt = 0 "A command (a pulse): by the operator, by the POL, by the PEA";
        input Integer ProcedureOp = 0, ProcedureExt = 0, ProcedureInt = 0 "The procedure chosen (its ProcedureID; 0: none): by the operator, by the POL, by the PEA";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean SrcIntOp = false, SrcExtOp = false "The operator asks for the source Internal, External";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntAut = false, SrcExtAut = false "The PEA's logic asks for the source Internal, External (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level";
        input Integer PosTextID = 0 "From the PEA's logic: where it is, a position text's number (0: none)";
        input Integer InteractQuestionID = 0 "From the PEA's logic: a question to the operator, its number (0: none)";
        input Integer InteractAnswerID = 0 "The operator's answer, its number (the POL writes it; back to 0 once a cycle has taken it)";
        output Integer StateCur(start = Types.Idle, fixed = true) "Its state (Types: Idle 16, Execute 64 …)";
        output Integer CommandEn(start = 0, fixed = true) "The commands it takes now, a bit each";
        output Integer ProcedureCur(start = 0, fixed = true) "The procedure it runs (0: none)";
        output Integer ProcedureReq(start = 0, fixed = true) "The procedure requested, kept";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Boolean SrcIntAct(start = false, fixed = true), SrcExtAct(start = false, fixed = true) "The source mode";
        output Boolean StateChannel = ModeByLogic, SrcChannel = SourceByLogic "Who switches the modes: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source mode";
        discrete Integer cmd(start = 0, fixed = true) "The command of this cycle, from the source its modes say";
        discrete Integer req(start = 0, fixed = true) "The procedure requested this cycle";
        discrete Boolean steady(start = true, fixed = true) "Not in a transient state: its configuration parameters take their requests";
        discrete Boolean sel[NumberOfProcedures](each start = false, each fixed = true) "Which procedure is ProcedureCur";
        discrete Integer called(start = 0, fixed = true) "The procedure a recipe's step calls this cycle (0: none)";
        discrete Integer rcmd(start = 0, fixed = true) "The recipe's command this cycle";
        Boolean recipe = Internal.anyOf(Procedures.Recipe) "A recipe's steps call its procedures, in the POL's place";
        Boolean finished = sum(if Procedures[i].Done and Procedures[i].SelfCompleting and ProcedureCur == i then 1 else 0 for i in 1:NumberOfProcedures) > 0 "Its self-completing procedure is through";
        Boolean continuous = sum(if not Procedures[i].SelfCompleting and ProcedureCur == i then 1 else 0 for i in 1:NumberOfProcedures) > 0 "Its procedure is continuous: Complete ends it";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          src = Internal.source(pre(src), if SrcChannel then SrcIntAut else SrcIntOp, if SrcChannel then SrcExtAut else SrcExtOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          SrcIntAct = src == Types.Int;
          SrcExtAct = src == Types.Ext;
          // (a recipe's steps in the POL's place where one is connected, the POL's commands first: the
          // procedure a step calls started from Idle, the service reset once no step calls any more)
          called = Internal.called(Procedures.Request);
          rcmd = if not recipe then 0 elseif called > 0 and pre(StateCur) == Types.Idle then Types.Start elseif called == 0 and (pre(StateCur) == Types.Completed or pre(StateCur) == Types.Stopped or pre(StateCur) == Types.Aborted) then Types.Reset else 0;
          cmd = if m == Types.Operator then CommandOp elseif m == Types.Automatic then (if src == Types.Ext then (if CommandExt <> 0 then CommandExt else rcmd) else CommandInt) else 0;
          req = if m == Types.Operator then ProcedureOp elseif m == Types.Automatic then (if src == Types.Ext then (if ProcedureExt > 0 then ProcedureExt else called) else ProcedureInt) else 0;
          // (the request kept: what runs the PEA acknowledges ProcedureExt as the service starts)
          ProcedureReq = if req > 0 then req else pre(ProcedureReq);
          // (a command as the state before takes it, with this cycle's procedure request)
          StateCur = if m == Types.Off then pre(StateCur) else Internal.serviceNext(pre(StateCur), cmd, ProcedureReq, pre(continuous), pre(finished), pre(Fault), pre(Busy));
          // (taken as it enters Starting: one the POL chooses while Busy holds it there stays for the next start)
          ProcedureCur = if StateCur == Types.Starting and pre(StateCur) <> Types.Starting then ProcedureReq elseif StateCur == Types.Idle then 0 else pre(ProcedureCur);
          CommandEn = if m == Types.Off then 0 else Internal.commandEn(StateCur, ProcedureReq, pre(continuous));
          sel = Internal.selected(ProcedureCur, NumberOfProcedures);
          steady = Internal.steady(StateCur);
        end when;
        // (ports by alias only: a clocked value read through an unclocked expression comes a tick late)
        for i in 1:NumberOfProcedures loop
          Procedures[i].State = StateCur;
          Procedures[i].Selected = sel[i];
          Procedures[i].Online = not StateOffAct;
          Procedures[i].Mode = m;
          Procedures[i].ApplyExt = ProcParamApplyExt;
          Procedures[i].ApplyOp = ProcParamApplyOp;
          Procedures[i].ApplyInt = ProcParamApplyInt;
          Procedures[i].Freeze = ReportValueFreeze;
        end for;
        Configuration.State = StateCur;
        Configuration.Take = steady;
        Configuration.Mode = m;
        Configuration.ApplyExt = ConfigParamApplyExt;
        Configuration.ApplyOp = ConfigParamApplyOp;
        Configuration.ApplyInt = ConfigParamApplyInt;
        Configuration.Freeze = ReportValueFreeze;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "SERVICE", textColor = {63, 63, 70}), Text(extent = {{-94, 22}, {94, -8}}, textString = DynamicSelect("", if StateCur == 4 then "Stopped" elseif StateCur == 8 then "Starting" elseif StateCur == 16 then "Idle" elseif StateCur == 32 then "Paused" elseif StateCur == 64 then "Execute" elseif StateCur == 128 then "Stopping" elseif StateCur == 256 then "Aborting" elseif StateCur == 512 then "Aborted" elseif StateCur == 1024 then "Holding" elseif StateCur == 2048 then "Held" elseif StateCur == 4096 then "Unholding" elseif StateCur == 8192 then "Pausing" elseif StateCur == 16384 then "Resuming" elseif StateCur == 32768 then "Resetting" elseif StateCur == 65536 then "Completing" elseif StateCur == 131072 then "Completed" else ""), textColor = {71, 92, 167}), Text(extent = {{-94, -14}, {94, -44}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then (if SrcExtAct then "Aut Ext" else "Aut Int") else "Op"), textColor = {91, 33, 182}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Service;

      model Procedure "A procedure of a service (ProcedureHealthView): its instance name the procedure's, connected to the service's Procedures[i] (i its ProcedureID). Execute while it runs, Starting for the cycle it starts (its logic resets); Done from its logic ends it if it is self-completing, else Complete does. Its procedure parameters, process values and report values connect to Parameters; a recipe's ServiceStep that calls it to Call[i] (NumberOfCalls of them; 0, the POL calls it)"
        parameter Boolean SelfCompleting = true "It ends by itself, by Done; else it runs until Complete or Stop (continuous)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        parameter Integer NumberOfCalls = 0 "Recipe steps that call it (ServiceSteps), connected to Call[1..n]; 0, the POL calls it" annotation(Evaluate = true);
        ProcedureSocket Service "To its service's Procedures[i], i its ProcedureID" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        CallSocket Call[NumberOfCalls] "From the recipe's steps that call it (ServiceSteps), each connected: NumberOfCalls of them" annotation(Placement(transformation(extent = {{-10, -80}, {10, -60}})));
        ParameterPort Parameters "To its procedure parameters, process values and report values" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanInput Done "Its logic is through (a self-completing procedure)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanOutput Execute(start = false, fixed = true) "It runs" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanOutput Starting(start = false, fixed = true) "The cycle it starts: its logic resets" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        output Integer CommandInfo(start = 0, fixed = true) "The commands its service would take with it as its procedure: CommandEn's bits, 0 Offline";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Boolean present(start = false, fixed = true) "A recipe's step is connected to it: the recipe calls, not the POL";
        discrete Boolean request(start = false, fixed = true) "A recipe's step calls it this cycle";
      equation
        Service.Done = Done;
        Service.SelfCompleting = SelfCompleting;
        // (Call read in the cycle only; none, the POL's procedure. An empty Call's fields only in a
        // structural branch: rumoca does not flatten them; a Call left open has no equation in Modelica)
        Service.Recipe = present;
        Service.Request = request;
        for i in 1:NumberOfCalls loop
          Call[i].State = Service.State;
        end for;
        if NumberOfCalls > 0 then
          when sample(0, Ts) then
            present = Internal.anyOf(Call.Present);
            request = Internal.anyOf(Call.Request);
          end when;
        else
          present = false;
          request = false;
        end if;
        when sample(0, Ts) then
          Execute = Service.Selected and Service.State == Types.Execute;
          Starting = Service.Selected and Service.State == Types.Starting;
          CommandInfo = if Service.Online then Internal.commandEn(Service.State, 1, not SelfCompleting) else 0;
        end when;
        Parameters.State = Service.State;
        Parameters.Take = Starting;
        Parameters.Mode = Service.Mode;
        Parameters.ApplyExt = Service.ApplyExt;
        Parameters.ApplyOp = Service.ApplyOp;
        Parameters.ApplyInt = Service.ApplyInt;
        Parameters.Freeze = Service.Freeze;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "PROC", textColor = {63, 63, 70}), Text(extent = {{-94, 22}, {94, -8}}, textString = DynamicSelect("", if Execute then "Execute" elseif Starting then "Starting" else ""), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end Procedure;

      model AnaServParam "An analog service parameter (AnaServParam): requested by the POL (VExt), the operator (VOp) or the PEA (VInt), applied into VReq by its Apply within Min..Max; a procedure parameter's VOut takes VReq as its procedure starts (Start, Restart), a configuration parameter's at once (but not in a transient state). Y: VOut, to the procedure's logic"
        parameter Real Start = 0 "VOut at the start";
        parameter Real Min = 0 "Least value taken (VMin)";
        parameter Real Max = 100 "Greatest value taken (VMax)";
        parameter Real SclMin = Min "Scale's start (VSclMin)";
        parameter Real SclMax = Max "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        parameter Integer ModeAtStart = Types.Operator "Its operation mode at the start: Types.Off (1), Operator (2), Automatic (3)";
        parameter Integer SourceAtStart = Types.Ext "Its source mode at the start (in Automatic): Types.Int (1), Ext (2)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source mode (SrcIntAut, SrcExtAut; SrcChannel 1), not the operator (SrcIntOp, SrcExtOp)";
        parameter Boolean Synced = false "Sync at the start: its operation mode its service's";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        ParameterSocket Owner "To a procedure's Parameters (a procedure parameter: VOut takes VReq as it starts) or to a service's Configuration (at once)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.RealOutput Y = VOut "VOut, to the logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Real VExt = 0, VOp = 0, VInt = 0 "The value requested by the POL, by the operator, by the PEA";
        input Boolean ApplyExt = false, ApplyOp = false, ApplyInt = false "Its request applied (a pulse)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean SrcIntOp = false, SrcExtOp = false "The operator asks for the source Internal, External";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntAut = false, SrcExtAut = false "The PEA's logic asks for the source Internal, External (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        input Boolean Sync = Synced "Its operation mode synchronised with its service's (the POL switches it): then the service's ProcParamApply… or ConfigParamApply… apply it too";
        output Real VReq(start = Start, fixed = true) "The value requested";
        output Real VOut(start = Start, fixed = true) "The value in force";
        output Real VFbk = VOut "Its feedback: VOut";
        output Real VMin = Min, VMax = Max "Its limits";
        output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Boolean ApplyEn = true "It takes a request";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Boolean SrcIntAct(start = false, fixed = true), SrcExtAct(start = false, fixed = true) "The source mode";
        output Boolean StateChannel = ModeByLogic, SrcChannel = SourceByLogic "Who switches the modes: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source mode";
      equation
        when sample(0, Ts) then
          m = if Sync then Owner.Mode else Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          src = Internal.source(pre(src), if SrcChannel then SrcIntAut else SrcIntOp, if SrcChannel then SrcExtAut else SrcExtOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          SrcIntAct = src == Types.Int;
          SrcExtAct = src == Types.Ext;
          VReq = if m == Types.Operator and (ApplyOp or Sync and Owner.ApplyOp) then min(Max, max(Min, VOp))
            elseif m == Types.Automatic and src == Types.Ext and (ApplyExt or Sync and Owner.ApplyExt) then min(Max, max(Min, VExt))
            elseif m == Types.Automatic and src == Types.Int and (ApplyInt or Sync and Owner.ApplyInt) then min(Max, max(Min, VInt))
            else pre(VReq);
          VOut = if Owner.Take then VReq else pre(VOut);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "ANA PAR", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(VOut)), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaServParam;

      model DIntServParam "An integer service parameter (DIntServParam): as AnaServParam, its values whole numbers. Y: VOut, to the procedure's logic"
        parameter Integer Start = 0 "VOut at the start";
        parameter Integer Min = 0 "Least value taken (VMin)";
        parameter Integer Max = 100 "Greatest value taken (VMax)";
        parameter Integer SclMin = Min "Scale's start (VSclMin)";
        parameter Integer SclMax = Max "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        parameter Integer ModeAtStart = Types.Operator "Its operation mode at the start: Types.Off (1), Operator (2), Automatic (3)";
        parameter Integer SourceAtStart = Types.Ext "Its source mode at the start (in Automatic): Types.Int (1), Ext (2)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source mode (SrcIntAut, SrcExtAut; SrcChannel 1), not the operator (SrcIntOp, SrcExtOp)";
        parameter Boolean Synced = false "Sync at the start: its operation mode its service's";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        ParameterSocket Owner "To a procedure's Parameters (a procedure parameter: VOut takes VReq as it starts) or to a service's Configuration (at once)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.IntegerOutput Y = VOut "VOut, to the logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Integer VExt = 0, VOp = 0, VInt = 0 "The value requested by the POL, by the operator, by the PEA";
        input Boolean ApplyExt = false, ApplyOp = false, ApplyInt = false "Its request applied (a pulse)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean SrcIntOp = false, SrcExtOp = false "The operator asks for the source Internal, External";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntAut = false, SrcExtAut = false "The PEA's logic asks for the source Internal, External (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        input Boolean Sync = Synced "Its operation mode synchronised with its service's (the POL switches it): then the service's ProcParamApply… or ConfigParamApply… apply it too";
        output Integer VReq(start = Start, fixed = true) "The value requested";
        output Integer VOut(start = Start, fixed = true) "The value in force";
        output Integer VFbk = VOut "Its feedback: VOut";
        output Integer VMin = Min, VMax = Max "Its limits";
        output Integer VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Boolean ApplyEn = true "It takes a request";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Boolean SrcIntAct(start = false, fixed = true), SrcExtAct(start = false, fixed = true) "The source mode";
        output Boolean StateChannel = ModeByLogic, SrcChannel = SourceByLogic "Who switches the modes: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source mode";
      equation
        when sample(0, Ts) then
          m = if Sync then Owner.Mode else Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          src = Internal.source(pre(src), if SrcChannel then SrcIntAut else SrcIntOp, if SrcChannel then SrcExtAut else SrcExtOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          SrcIntAct = src == Types.Int;
          SrcExtAct = src == Types.Ext;
          VReq = if m == Types.Operator and (ApplyOp or Sync and Owner.ApplyOp) then min(Max, max(Min, VOp))
            elseif m == Types.Automatic and src == Types.Ext and (ApplyExt or Sync and Owner.ApplyExt) then min(Max, max(Min, VExt))
            elseif m == Types.Automatic and src == Types.Int and (ApplyInt or Sync and Owner.ApplyInt) then min(Max, max(Min, VInt))
            else pre(VReq);
          VOut = if Owner.Take then VReq else pre(VOut);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "DINT PAR", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(VOut)), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end DIntServParam;

      model BinServParam "A binary service parameter (BinServParam): as AnaServParam, its value true or false (no limits). Y: VOut, to the procedure's logic"
        parameter Boolean Start = false "VOut at the start";
        parameter String State0 = "Off" "VState0: its text for false (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String State1 = "On" "VState1: its text for true (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter Integer ModeAtStart = Types.Operator "Its operation mode at the start: Types.Off (1), Operator (2), Automatic (3)";
        parameter Integer SourceAtStart = Types.Ext "Its source mode at the start (in Automatic): Types.Int (1), Ext (2)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source mode (SrcIntAut, SrcExtAut; SrcChannel 1), not the operator (SrcIntOp, SrcExtOp)";
        parameter Boolean Synced = false "Sync at the start: its operation mode its service's";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        ParameterSocket Owner "To a procedure's Parameters (a procedure parameter: VOut takes VReq as it starts) or to a service's Configuration (at once)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanOutput Y = VOut "VOut, to the logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Boolean VExt = false, VOp = false, VInt = false "The value requested by the POL, by the operator, by the PEA";
        input Boolean ApplyExt = false, ApplyOp = false, ApplyInt = false "Its request applied (a pulse)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean SrcIntOp = false, SrcExtOp = false "The operator asks for the source Internal, External";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntAut = false, SrcExtAut = false "The PEA's logic asks for the source Internal, External (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        input Boolean Sync = Synced "Its operation mode synchronised with its service's (the POL switches it): then the service's ProcParamApply… or ConfigParamApply… apply it too";
        output Boolean VReq(start = Start, fixed = true) "The value requested";
        output Boolean VOut(start = Start, fixed = true) "The value in force";
        output Boolean VFbk = VOut "Its feedback: VOut";
        output Boolean ApplyEn = true "It takes a request";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Boolean SrcIntAct(start = false, fixed = true), SrcExtAct(start = false, fixed = true) "The source mode";
        output Boolean StateChannel = ModeByLogic, SrcChannel = SourceByLogic "Who switches the modes: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source mode";
      equation
        when sample(0, Ts) then
          m = if Sync then Owner.Mode else Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          src = Internal.source(pre(src), if SrcChannel then SrcIntAut else SrcIntOp, if SrcChannel then SrcExtAut else SrcExtOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          SrcIntAct = src == Types.Int;
          SrcExtAct = src == Types.Ext;
          VReq = if m == Types.Operator and (ApplyOp or Sync and Owner.ApplyOp) then VOp
            elseif m == Types.Automatic and src == Types.Ext and (ApplyExt or Sync and Owner.ApplyExt) then VExt
            elseif m == Types.Automatic and src == Types.Int and (ApplyInt or Sync and Owner.ApplyInt) then VInt
            else pre(VReq);
          VOut = if Owner.Take then VReq else pre(VOut);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "BIN PAR", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if VOut then "1" else "0"), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end BinServParam;

      model AnaView "An analog indicator (AnaView): V is U, for the POL to read"
        parameter Real SclMin = 0 "Scale's start (VSclMin)";
        parameter Real SclMax = 100 "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        Interfaces.RealInput U "The value shown" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        output Real V = U "The value";
        output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Integer WQC = 255 "Worst quality code: good";
      equation
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "ANA VIEW", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(V)), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaView;

      model DIntView "An integer indicator (DIntView): V is U, for the POL to read"
        parameter Integer SclMin = 0 "Scale's start (VSclMin)";
        parameter Integer SclMax = 100 "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        Modelica.Blocks.Interfaces.IntegerInput U "The value shown" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        output Integer V = U "The value";
        output Integer VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Integer WQC = 255 "Worst quality code: good";
      equation
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "DINT VIEW", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(V)), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end DIntView;

      model BinView "A binary indicator (BinView): V is U, for the POL to read"
        parameter String State0 = "Off" "VState0: its text for false (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String State1 = "On" "VState1: its text for true (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        Interfaces.BooleanInput U "The value shown" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        output Boolean V = U "The value";
        output Integer WQC = 255 "Worst quality code: good";
      equation
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "BIN VIEW", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if V then "1" else "0"), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end BinView;

      model AnaMon "An analog indicator with limit monitoring (AnaMon, an AnaView): V is U, for the POL to read; each limit enabled (AHEn …: alarm, warning and tolerance, high and low) monitored, V..Act while U is beyond it. The POL may set the limits (VAHLim …); a limit's start is the block's (AHLim …). On its symbol the worst limit U is beyond as an alarm: alarm 2 High, warning 3 Medium, tolerance 4 Low (ISA-18.2's priorities)"
        parameter Real SclMin = 0 "Scale's start (VSclMin)";
        parameter Real SclMax = 100 "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        parameter Boolean AHEn = false "Its alarm high limit monitored (VAHEn)";
        parameter Real AHLim = 95 "Its alarm high limit at the start (VAHLim, which the POL may set)";
        parameter Boolean WHEn = false "Its warning high limit monitored (VWHEn)";
        parameter Real WHLim = 90 "Its warning high limit at the start (VWHLim, which the POL may set)";
        parameter Boolean THEn = false "Its tolerance high limit monitored (VTHEn)";
        parameter Real THLim = 85 "Its tolerance high limit at the start (VTHLim, which the POL may set)";
        parameter Boolean TLEn = false "Its tolerance low limit monitored (VTLEn)";
        parameter Real TLLim = 15 "Its tolerance low limit at the start (VTLLim, which the POL may set)";
        parameter Boolean WLEn = false "Its warning low limit monitored (VWLEn)";
        parameter Real WLLim = 10 "Its warning low limit at the start (VWLLim, which the POL may set)";
        parameter Boolean ALEn = false "Its alarm low limit monitored (VALEn)";
        parameter Real ALLim = 5 "Its alarm low limit at the start (VALLim, which the POL may set)";
        Interfaces.RealInput U "The value shown" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        output Real V = U "The value";
        output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        input Real VAHLim = AHLim "The alarm high limit (the POL may set it)";
        output Boolean VAHEn = AHEn "The alarm high limit monitored";
        output Boolean VAHAct = AHEn and U > VAHLim "U beyond the alarm high limit";
        input Real VWHLim = WHLim "The warning high limit (the POL may set it)";
        output Boolean VWHEn = WHEn "The warning high limit monitored";
        output Boolean VWHAct = WHEn and U > VWHLim "U beyond the warning high limit";
        input Real VTHLim = THLim "The tolerance high limit (the POL may set it)";
        output Boolean VTHEn = THEn "The tolerance high limit monitored";
        output Boolean VTHAct = THEn and U > VTHLim "U beyond the tolerance high limit";
        input Real VTLLim = TLLim "The tolerance low limit (the POL may set it)";
        output Boolean VTLEn = TLEn "The tolerance low limit monitored";
        output Boolean VTLAct = TLEn and U < VTLLim "U beyond the tolerance low limit";
        input Real VWLLim = WLLim "The warning low limit (the POL may set it)";
        output Boolean VWLEn = WLEn "The warning low limit monitored";
        output Boolean VWLAct = WLEn and U < VWLLim "U beyond the warning low limit";
        input Real VALLim = ALLim "The alarm low limit (the POL may set it)";
        output Boolean VALEn = ALEn "The alarm low limit monitored";
        output Boolean VALAct = ALEn and U < VALLim "U beyond the alarm low limit";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Integer WQC = 255 "Worst quality code: good";
      equation
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "ANA MON", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(V)), textColor = {71, 92, 167}), Rectangle(extent = {{64, -28}, {92, -54}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if VAHAct or VALAct then {236, 134, 41} elseif VWHAct or VWLAct then {245, 225, 27} elseif VTHAct or VTLAct then {145, 106, 173} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, VAHAct or VALAct or VWHAct or VWLAct or VTHAct or VTLAct)), Text(extent = {{64, -28}, {92, -54}}, textString = DynamicSelect("", if VAHAct or VALAct then "2" elseif VWHAct or VWLAct then "3" elseif VTHAct or VTLAct then "4" else ""), textColor = DynamicSelect({255, 255, 255}, if VAHAct or VALAct then {255, 255, 255} elseif VWHAct or VWLAct then {63, 63, 63} elseif VTHAct or VTLAct then {255, 255, 255} else {255, 255, 255}), visible = DynamicSelect(false, VAHAct or VALAct or VWHAct or VWLAct or VTHAct or VTLAct)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaMon;

      model DIntMon "An integer indicator with limit monitoring (DIntMon, a DIntView): as AnaMon, its value and limits whole numbers"
        parameter Integer SclMin = 0 "Scale's start (VSclMin)";
        parameter Integer SclMax = 100 "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        parameter Boolean AHEn = false "Its alarm high limit monitored (VAHEn)";
        parameter Integer AHLim = 95 "Its alarm high limit at the start (VAHLim, which the POL may set)";
        parameter Boolean WHEn = false "Its warning high limit monitored (VWHEn)";
        parameter Integer WHLim = 90 "Its warning high limit at the start (VWHLim, which the POL may set)";
        parameter Boolean THEn = false "Its tolerance high limit monitored (VTHEn)";
        parameter Integer THLim = 85 "Its tolerance high limit at the start (VTHLim, which the POL may set)";
        parameter Boolean TLEn = false "Its tolerance low limit monitored (VTLEn)";
        parameter Integer TLLim = 15 "Its tolerance low limit at the start (VTLLim, which the POL may set)";
        parameter Boolean WLEn = false "Its warning low limit monitored (VWLEn)";
        parameter Integer WLLim = 10 "Its warning low limit at the start (VWLLim, which the POL may set)";
        parameter Boolean ALEn = false "Its alarm low limit monitored (VALEn)";
        parameter Integer ALLim = 5 "Its alarm low limit at the start (VALLim, which the POL may set)";
        Modelica.Blocks.Interfaces.IntegerInput U "The value shown" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        output Integer V = U "The value";
        output Integer VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        input Integer VAHLim = AHLim "The alarm high limit (the POL may set it)";
        output Boolean VAHEn = AHEn "The alarm high limit monitored";
        output Boolean VAHAct = AHEn and U > VAHLim "U beyond the alarm high limit";
        input Integer VWHLim = WHLim "The warning high limit (the POL may set it)";
        output Boolean VWHEn = WHEn "The warning high limit monitored";
        output Boolean VWHAct = WHEn and U > VWHLim "U beyond the warning high limit";
        input Integer VTHLim = THLim "The tolerance high limit (the POL may set it)";
        output Boolean VTHEn = THEn "The tolerance high limit monitored";
        output Boolean VTHAct = THEn and U > VTHLim "U beyond the tolerance high limit";
        input Integer VTLLim = TLLim "The tolerance low limit (the POL may set it)";
        output Boolean VTLEn = TLEn "The tolerance low limit monitored";
        output Boolean VTLAct = TLEn and U < VTLLim "U beyond the tolerance low limit";
        input Integer VWLLim = WLLim "The warning low limit (the POL may set it)";
        output Boolean VWLEn = WLEn "The warning low limit monitored";
        output Boolean VWLAct = WLEn and U < VWLLim "U beyond the warning low limit";
        input Integer VALLim = ALLim "The alarm low limit (the POL may set it)";
        output Boolean VALEn = ALEn "The alarm low limit monitored";
        output Boolean VALAct = ALEn and U < VALLim "U beyond the alarm low limit";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Integer WQC = 255 "Worst quality code: good";
      equation
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "DINT MON", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(V)), textColor = {71, 92, 167}), Rectangle(extent = {{64, -28}, {92, -54}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if VAHAct or VALAct then {236, 134, 41} elseif VWHAct or VWLAct then {245, 225, 27} elseif VTHAct or VTLAct then {145, 106, 173} else {128, 128, 128}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, VAHAct or VALAct or VWHAct or VWLAct or VTHAct or VTLAct)), Text(extent = {{64, -28}, {92, -54}}, textString = DynamicSelect("", if VAHAct or VALAct then "2" elseif VWHAct or VWLAct then "3" elseif VTHAct or VTLAct then "4" else ""), textColor = DynamicSelect({255, 255, 255}, if VAHAct or VALAct then {255, 255, 255} elseif VWHAct or VWLAct then {63, 63, 63} elseif VTHAct or VTLAct then {255, 255, 255} else {255, 255, 255}), visible = DynamicSelect(false, VAHAct or VALAct or VWHAct or VWLAct or VTHAct or VTLAct)), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end DIntMon;

      model BinMon "A binary indicator with flutter monitoring (BinMon, a BinView): V is U, for the POL to read; with FlutEn, VFlutAct says that U flutters: it changed more than VFlutCnt times, each within VFlutTi of the one before; it clears once U has kept its value for VFlutTi. The POL may set VFlutTi and VFlutCnt. Counted once a cycle Ts, as a PLC task runs it"
        parameter Boolean FlutEn = true "Flutter monitored (VFlutEn)";
        parameter Real FlutTi(unit = "s") = 10 "VFlutTi at the start: U kept that long is no flutter";
        parameter Integer FlutCnt = 5 "VFlutCnt at the start: the changes allowed, each within VFlutTi of the one before";
        parameter String State0 = "Off" "VState0: its text for false (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String State1 = "On" "VState1: its text for true (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput U "The value shown" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        output Boolean V = U "The value";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        input Real VFlutTi = FlutTi "U kept that long is no flutter, in s (the POL may set it)";
        input Integer VFlutCnt = FlutCnt "The changes allowed, each within VFlutTi of the one before (the POL may set it)";
        output Boolean VFlutEn = FlutEn "Flutter monitored";
        output Boolean VFlutAct(start = false, fixed = true) "U flutters";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Boolean first(start = true) "Its first cycle";
        discrete Boolean last(start = false, fixed = true) "U at the cycle before (its first: U, no change)";
        discrete Boolean changed(start = false, fixed = true) "U changed since the cycle before";
        discrete Integer window(start = 0, fixed = true) "VFlutTi in cycles (whole ones: a sum of Ts compared with a time is off by its rounding)";
        discrete Integer quiet(start = 0, fixed = true) "Cycles since U changed last";
        discrete Integer count(start = 0, fixed = true) "Its changes, each within VFlutTi of the one before";
      equation
        when sample(0, Ts) then
          first = false;
          changed = not pre(first) and (U and not pre(last) or not U and pre(last));
          last = U;
          window = integer(VFlutTi/Ts + 0.5);
          quiet = if changed then 0 else min(pre(quiet) + 1, 1000000000);
          count = if not changed then pre(count) elseif pre(quiet) < window then pre(count) + 1 else 1;
          VFlutAct = FlutEn and count > VFlutCnt and quiet < window;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "BIN MON", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if VFlutAct then "flutters" elseif V then "1" else "0"), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end BinMon;

      model BinVlv "An on/off valve's operating and control side (BinVlv, VDI/VDE/NAMUR 2658-3): Ctrl, open or closed, to the plant's valve drive. In Operator the POL opens and closes it (OpenOp, CloseOp), in Automatic the PEA's logic (OpenAut, CloseAut; both at once: its safe position). Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position SafeOpen; Permit (Perm 0) keeps it from leaving it. OpenFbk and CloseFbk from Ctrl, or from the plant's end position switches (OpenSensor, CloseSensor). Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean SafeOpen = false "Its safe position (SafePos): open (true) or closed (false)";
        parameter Boolean HasSafePos = true "It has a safe position (SafePosEn); false, a lock holds it where it is";
        parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";
        parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";
        parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";
        parameter Boolean OpenFbkFromCtrl = true "OpenFbk worked out from Ctrl (OpenFbkCalc); false, OpenSensor";
        parameter Boolean CloseFbkFromCtrl = true "CloseFbk worked out from Ctrl (CloseFbkCalc); false, CloseSensor";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput OpenAut "The PEA's logic: open (in Automatic)" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.BooleanInput CloseAut "The PEA's logic: close (in Automatic)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanInput ResetAut "The PEA's logic: reset (Protect, a monitored error)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanInput Perm(start = true) "1: switching on permitted (Permit)" annotation(Placement(transformation(origin = {-60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Intl(start = true) "1: no interlock (0: its safe position)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Prot(start = true) "1: no protective trip (0: its safe position, latched until a reset)" annotation(Placement(transformation(origin = {60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanOutput Ctrl(start = SafeOpen, fixed = true) "1: open, 0: closed; to the valve's drive" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanInput OpenSensor "The valve's open end position switch (without OpenFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanInput CloseSensor "The valve's closed end position switch (without CloseFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        input Boolean OpenOp = false, CloseOp = false "The operator's open and close (pulses, in Operator)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean SafePos = SafeOpen, SafePosEn = HasSafePos "Its safe position: open (1) or closed (0); whether it has one";
        output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";
        output Boolean OpenFbkCalc = OpenFbkFromCtrl, CloseFbkCalc = CloseFbkFromCtrl "Its feedbacks worked out from Ctrl (1) or sensed (0)";
        output Boolean OpenFbk(start = SafeOpen, fixed = true), CloseFbk(start = not SafeOpen, fixed = true) "Open, closed";
        output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";
        output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";
        input Boolean ResetOp = false "The operator's reset (a pulse): Protect, once Prot is 1 again, and a monitored error";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          Permit = not PermEn or Perm;
          Interlock = not IntlEn or Intl;
          Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
          SafePosAct = not Interlock or not Protect;
          Ctrl = if SafePosAct then (if SafePosEn then SafePos else pre(Ctrl))
            elseif StateOffAct then pre(Ctrl)
            elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (StateOpAct and CloseOp or StateAutAct and CloseAut) then SafePos
            elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (Permit or SafePos) then true
            elseif (StateOpAct and CloseOp or StateAutAct and CloseAut) and (Permit or not SafePos) then false
            else pre(Ctrl);
          OpenFbk = if OpenFbkCalc then Ctrl else OpenSensor;
          CloseFbk = if CloseFbkCalc then not Ctrl else CloseSensor;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "BIN VLV", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if SafePosAct then "Safe" elseif OpenFbk then "Open" elseif CloseFbk then "Closed" else "Moving"), textColor = {71, 92, 167}), Text(extent = {{-94, -26}, {50, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"), textColor = {91, 33, 182}), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if SafePosAct then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end BinVlv;

      model MonBinVlv "An on/off valve's operating and control side (MonBinVlv, VDI/VDE/NAMUR 2658-3): Ctrl, open or closed, to the plant's valve drive. In Operator the POL opens and closes it (OpenOp, CloseOp), in Automatic the PEA's logic (OpenAut, CloseAut; both at once: its safe position). Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position SafeOpen; Permit (Perm 0) keeps it from leaving it. OpenFbk and CloseFbk from Ctrl, or from the plant's end position switches (OpenSensor, CloseSensor); their disagreement with Ctrl monitored (Feedback Monitoring): MonDynErr if they do not follow a command within MonDynTi, MonStatErr if they leave it unasked for MonStatTi, each until a reset. Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean SafeOpen = false "Its safe position (SafePos): open (true) or closed (false)";
        parameter Boolean HasSafePos = true "It has a safe position (SafePosEn); false, a lock holds it where it is";
        parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";
        parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";
        parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";
        parameter Boolean OpenFbkFromCtrl = true "OpenFbk worked out from Ctrl (OpenFbkCalc); false, OpenSensor";
        parameter Boolean CloseFbkFromCtrl = true "CloseFbk worked out from Ctrl (CloseFbkCalc); false, CloseSensor";
        parameter Boolean Monitor = true "MonEn at the start: its feedback monitored (the POL may switch it)";
        parameter Boolean MonitorSafePos = true "A monitored error puts it into its safe position (MonSafePos; a drive: stopped); false, it holds";
        parameter Real StaticTime(unit = "s") = 5 "MonStatTi: how long the feedback may leave what it was commanded to unasked";
        parameter Real DynamicTime(unit = "s") = 10 "MonDynTi: how long the feedback may take to follow a command";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput OpenAut "The PEA's logic: open (in Automatic)" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.BooleanInput CloseAut "The PEA's logic: close (in Automatic)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.BooleanInput ResetAut "The PEA's logic: reset (Protect, a monitored error)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        Interfaces.BooleanInput Perm(start = true) "1: switching on permitted (Permit)" annotation(Placement(transformation(origin = {-60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Intl(start = true) "1: no interlock (0: its safe position)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Prot(start = true) "1: no protective trip (0: its safe position, latched until a reset)" annotation(Placement(transformation(origin = {60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanOutput Ctrl(start = SafeOpen, fixed = true) "1: open, 0: closed; to the valve's drive" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
        Interfaces.BooleanInput OpenSensor "The valve's open end position switch (without OpenFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanInput CloseSensor "The valve's closed end position switch (without CloseFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
        input Boolean OpenOp = false, CloseOp = false "The operator's open and close (pulses, in Operator)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean SafePos = SafeOpen, SafePosEn = HasSafePos "Its safe position: open (1) or closed (0); whether it has one";
        output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";
        output Boolean OpenFbkCalc = OpenFbkFromCtrl, CloseFbkCalc = CloseFbkFromCtrl "Its feedbacks worked out from Ctrl (1) or sensed (0)";
        output Boolean OpenFbk(start = SafeOpen, fixed = true), CloseFbk(start = not SafeOpen, fixed = true) "Open, closed";
        output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";
        output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";
        input Boolean ResetOp = false "The operator's reset (a pulse): Protect, once Prot is 1 again, and a monitored error";
        input Boolean MonEn = Monitor "Its feedback monitored (the POL may switch it)";
        output Boolean MonSafePos = MonitorSafePos "A monitored error puts it into its safe position";
        output Real MonStatTi = StaticTime, MonDynTi = DynamicTime "Its monitoring times, in s";
        output Boolean MonStatErr(start = false, fixed = true) "Static error: the feedback left what it was commanded to, unasked, for MonStatTi";
        output Boolean MonDynErr(start = false, fixed = true) "Dynamic error: the feedback did not follow a command within MonDynTi";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Boolean changed(start = false, fixed = true) "The command changed this cycle";
        discrete Integer since(start = 0, fixed = true) "Cycles since the command changed";
        discrete Boolean reached(start = true, fixed = true) "The feedback agreed with the command since it changed";
        discrete Integer away(start = 0, fixed = true) "Cycles the feedback has disagreed after it had agreed";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          Permit = not PermEn or Perm;
          Interlock = not IntlEn or Intl;
          Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
          SafePosAct = not Interlock or not Protect or (pre(MonStatErr) or pre(MonDynErr)) and MonSafePos;
          Ctrl = if SafePosAct then (if SafePosEn then SafePos else pre(Ctrl))
            elseif StateOffAct then pre(Ctrl)
            elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (StateOpAct and CloseOp or StateAutAct and CloseAut) then SafePos
            elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (Permit or SafePos) then true
            elseif (StateOpAct and CloseOp or StateAutAct and CloseAut) and (Permit or not SafePos) then false
            else pre(Ctrl);
          OpenFbk = if OpenFbkCalc then Ctrl else OpenSensor;
          CloseFbk = if CloseFbkCalc then not Ctrl else CloseSensor;
          changed = Ctrl and not pre(Ctrl) or pre(Ctrl) and not Ctrl;
          since = if changed then 0 else min(pre(since) + 1, 1000000000);
          reached = if changed then not (Ctrl and (not OpenFbk or CloseFbk) or not Ctrl and (OpenFbk or not CloseFbk)) else pre(reached) or not (Ctrl and (not OpenFbk or CloseFbk) or not Ctrl and (OpenFbk or not CloseFbk));
          away = if reached and (Ctrl and (not OpenFbk or CloseFbk) or not Ctrl and (OpenFbk or not CloseFbk)) then min(pre(away) + 1, 1000000000) else 0;
          MonDynErr = MonEn and (pre(MonDynErr) and not (ResetOp or ResetAut) or not reached and since >= integer(MonDynTi/Ts + 0.5));
          MonStatErr = MonEn and (pre(MonStatErr) and not (ResetOp or ResetAut) or away > 0 and away >= integer(MonStatTi/Ts + 0.5));
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "MON BIN VLV", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if SafePosAct then "Safe" elseif OpenFbk then "Open" elseif CloseFbk then "Closed" else "Moving"), textColor = {71, 92, 167}), Text(extent = {{-94, -26}, {50, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"), textColor = {91, 33, 182}), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if SafePosAct or MonStatErr or MonDynErr then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end MonBinVlv;

      model BinDrv "A drive's operating and control side, on and off and its direction (BinDrv, VDI/VDE/NAMUR 2658-3): FwdCtrl and RevCtrl to the plant's motor. In Operator the POL starts and stops it (FwdOp, RevOp, StopOp), in Automatic the PEA's logic (FwdAut, RevAut, StopAut); Stop before Fwd and Rev, Fwd and Rev at once leave it as it was; a direction not enabled (Forward, Reverse) is not taken. Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeRunning: forward, else stopped); Permit (Perm 0) keeps it from starting; Trip 0 (its motor protection) stops it. FwdFbk and RevFbk from the controls, or from the plant (FwdSensor, RevSensor). Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean SafeRunning = false "Its safe position (SafePos): running forward (true) or stopped (false)";
        parameter Boolean Forward = true "It may run forward (FwdEn)";
        parameter Boolean Reverse = false "It may run in reverse (RevEn)";
        parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";
        parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";
        parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";
        parameter Boolean FwdFbkFromCtrl = true "FwdFbk worked out from FwdCtrl (FwdFbkCalc); false, FwdSensor";
        parameter Boolean RevFbkFromCtrl = true "RevFbk worked out from RevCtrl (RevFbkCalc); false, RevSensor";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput FwdAut "The PEA's logic: run forward (in Automatic)" annotation(Placement(transformation(extent = {{-120, 35}, {-100, 55}})));
        Interfaces.BooleanInput RevAut "The PEA's logic: run in reverse (in Automatic)" annotation(Placement(transformation(extent = {{-120, 5}, {-100, 25}})));
        Interfaces.BooleanInput StopAut "The PEA's logic: stop (in Automatic)" annotation(Placement(transformation(extent = {{-120, -25}, {-100, -5}})));
        Interfaces.BooleanInput ResetAut "The PEA's logic: reset (Protect, a monitored error)" annotation(Placement(transformation(extent = {{-120, -55}, {-100, -35}})));
        Interfaces.BooleanInput Perm(start = true) "1: switching on permitted (Permit)" annotation(Placement(transformation(origin = {-75, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Intl(start = true) "1: no interlock (0: its safe position)" annotation(Placement(transformation(origin = {-25, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Prot(start = true) "1: no protective trip (0: its safe position, latched until a reset)" annotation(Placement(transformation(origin = {25, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Trip(start = true) "Its motor protection: 1 no error, 0 tripped (stops it)" annotation(Placement(transformation(origin = {75, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanOutput FwdCtrl(start = false, fixed = true) "1: run forward; to the motor" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanOutput RevCtrl(start = false, fixed = true) "1: run in reverse; to the motor" annotation(Placement(transformation(extent = {{100, 5}, {120, 25}})));
        Interfaces.BooleanInput FwdSensor "The motor runs forward, as the plant reports it (without FwdFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -25}, {120, -5}})));
        Interfaces.BooleanInput RevSensor "The motor runs in reverse, as the plant reports it (without RevFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -55}, {120, -35}})));
        input Boolean FwdOp = false, RevOp = false, StopOp = false "The operator's forward, reverse, stop (pulses, in Operator)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean SafePos = SafeRunning "Its safe position: running (1) or stopped (0)";
        output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";
        output Boolean FwdEn = Forward, RevEn = Reverse "Its directions enabled";
        output Boolean FwdFbkCalc = FwdFbkFromCtrl, RevFbkCalc = RevFbkFromCtrl "Its feedbacks worked out from the controls (1) or sensed (0)";
        output Boolean FwdFbk(start = false, fixed = true), RevFbk(start = false, fixed = true) "Running forward, in reverse";
        output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";
        output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";
        input Boolean ResetOp = false "The operator's reset (a pulse): Protect, once Prot is 1 again, and a monitored error";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer run(start = 0, fixed = true) "1 forward, -1 reverse, 0 stopped";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          Permit = not PermEn or Perm;
          Interlock = not IntlEn or Intl;
          Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
          SafePosAct = not Interlock or not Protect;
          run = if SafePosAct then (if SafePos then 1 else 0)
            elseif not Trip then 0
            elseif StateOffAct then pre(run)
            elseif StateOpAct and StopOp or StateAutAct and StopAut then 0
            elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn then pre(run)
            elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (Permit or pre(run) == 1) then 1
            elseif (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn and (Permit or pre(run) == -1) then -1
            else pre(run);
          FwdCtrl = run == 1;
          RevCtrl = run == -1;
          FwdFbk = if FwdFbkCalc then FwdCtrl else FwdSensor;
          RevFbk = if RevFbkCalc then RevCtrl else RevSensor;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "BIN DRV", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if SafePosAct then "Safe" elseif not Trip then "Trip" elseif FwdFbk then "Fwd" elseif RevFbk then "Rev" else "Stop"), textColor = {71, 92, 167}), Text(extent = {{-94, -26}, {50, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"), textColor = {91, 33, 182}), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if SafePosAct or not Trip then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end BinDrv;

      model MonBinDrv "A drive's operating and control side, on and off and its direction (MonBinDrv, VDI/VDE/NAMUR 2658-3): FwdCtrl and RevCtrl to the plant's motor. In Operator the POL starts and stops it (FwdOp, RevOp, StopOp), in Automatic the PEA's logic (FwdAut, RevAut, StopAut); Stop before Fwd and Rev, Fwd and Rev at once leave it as it was; a direction not enabled (Forward, Reverse) is not taken. Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeRunning: forward, else stopped); Permit (Perm 0) keeps it from starting; Trip 0 (its motor protection) stops it. FwdFbk and RevFbk from the controls, or from the plant (FwdSensor, RevSensor); their disagreement with the controls monitored (Feedback Monitoring): MonDynErr if they do not follow a command within MonDynTi, MonStatErr if they leave it unasked for MonStatTi, each until a reset; an error stops it with MonSafePos. Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean SafeRunning = false "Its safe position (SafePos): running forward (true) or stopped (false)";
        parameter Boolean Forward = true "It may run forward (FwdEn)";
        parameter Boolean Reverse = false "It may run in reverse (RevEn)";
        parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";
        parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";
        parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";
        parameter Boolean FwdFbkFromCtrl = true "FwdFbk worked out from FwdCtrl (FwdFbkCalc); false, FwdSensor";
        parameter Boolean RevFbkFromCtrl = true "RevFbk worked out from RevCtrl (RevFbkCalc); false, RevSensor";
        parameter Boolean Monitor = true "MonEn at the start: its feedback monitored (the POL may switch it)";
        parameter Boolean MonitorSafePos = true "A monitored error puts it into its safe position (MonSafePos; a drive: stopped); false, it holds";
        parameter Real StaticTime(unit = "s") = 5 "MonStatTi: how long the feedback may leave what it was commanded to unasked";
        parameter Real DynamicTime(unit = "s") = 10 "MonDynTi: how long the feedback may take to follow a command";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput FwdAut "The PEA's logic: run forward (in Automatic)" annotation(Placement(transformation(extent = {{-120, 35}, {-100, 55}})));
        Interfaces.BooleanInput RevAut "The PEA's logic: run in reverse (in Automatic)" annotation(Placement(transformation(extent = {{-120, 5}, {-100, 25}})));
        Interfaces.BooleanInput StopAut "The PEA's logic: stop (in Automatic)" annotation(Placement(transformation(extent = {{-120, -25}, {-100, -5}})));
        Interfaces.BooleanInput ResetAut "The PEA's logic: reset (Protect, a monitored error)" annotation(Placement(transformation(extent = {{-120, -55}, {-100, -35}})));
        Interfaces.BooleanInput Perm(start = true) "1: switching on permitted (Permit)" annotation(Placement(transformation(origin = {-75, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Intl(start = true) "1: no interlock (0: its safe position)" annotation(Placement(transformation(origin = {-25, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Prot(start = true) "1: no protective trip (0: its safe position, latched until a reset)" annotation(Placement(transformation(origin = {25, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Trip(start = true) "Its motor protection: 1 no error, 0 tripped (stops it)" annotation(Placement(transformation(origin = {75, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanOutput FwdCtrl(start = false, fixed = true) "1: run forward; to the motor" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanOutput RevCtrl(start = false, fixed = true) "1: run in reverse; to the motor" annotation(Placement(transformation(extent = {{100, 5}, {120, 25}})));
        Interfaces.BooleanInput FwdSensor "The motor runs forward, as the plant reports it (without FwdFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -25}, {120, -5}})));
        Interfaces.BooleanInput RevSensor "The motor runs in reverse, as the plant reports it (without RevFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -55}, {120, -35}})));
        input Boolean FwdOp = false, RevOp = false, StopOp = false "The operator's forward, reverse, stop (pulses, in Operator)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean SafePos = SafeRunning "Its safe position: running (1) or stopped (0)";
        output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";
        output Boolean FwdEn = Forward, RevEn = Reverse "Its directions enabled";
        output Boolean FwdFbkCalc = FwdFbkFromCtrl, RevFbkCalc = RevFbkFromCtrl "Its feedbacks worked out from the controls (1) or sensed (0)";
        output Boolean FwdFbk(start = false, fixed = true), RevFbk(start = false, fixed = true) "Running forward, in reverse";
        output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";
        output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";
        input Boolean ResetOp = false "The operator's reset (a pulse): Protect, once Prot is 1 again, and a monitored error";
        input Boolean MonEn = Monitor "Its feedback monitored (the POL may switch it)";
        output Boolean MonSafePos = MonitorSafePos "A monitored error puts it into its safe position";
        output Real MonStatTi = StaticTime, MonDynTi = DynamicTime "Its monitoring times, in s";
        output Boolean MonStatErr(start = false, fixed = true) "Static error: the feedback left what it was commanded to, unasked, for MonStatTi";
        output Boolean MonDynErr(start = false, fixed = true) "Dynamic error: the feedback did not follow a command within MonDynTi";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer run(start = 0, fixed = true) "1 forward, -1 reverse, 0 stopped";
        discrete Boolean changed(start = false, fixed = true) "The command changed this cycle";
        discrete Integer since(start = 0, fixed = true) "Cycles since the command changed";
        discrete Boolean reached(start = true, fixed = true) "The feedback agreed with the command since it changed";
        discrete Integer away(start = 0, fixed = true) "Cycles the feedback has disagreed after it had agreed";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          Permit = not PermEn or Perm;
          Interlock = not IntlEn or Intl;
          Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
          SafePosAct = not Interlock or not Protect or (pre(MonStatErr) or pre(MonDynErr)) and MonSafePos;
          run = if SafePosAct then (if SafePos and not (pre(MonStatErr) or pre(MonDynErr)) then 1 else 0)
            elseif not Trip then 0
            elseif StateOffAct then pre(run)
            elseif StateOpAct and StopOp or StateAutAct and StopAut then 0
            elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn then pre(run)
            elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (Permit or pre(run) == 1) then 1
            elseif (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn and (Permit or pre(run) == -1) then -1
            else pre(run);
          FwdCtrl = run == 1;
          RevCtrl = run == -1;
          FwdFbk = if FwdFbkCalc then FwdCtrl else FwdSensor;
          RevFbk = if RevFbkCalc then RevCtrl else RevSensor;
          changed = run <> pre(run);
          since = if changed then 0 else min(pre(since) + 1, 1000000000);
          reached = if changed then not (FwdFbk and not FwdCtrl or FwdCtrl and not FwdFbk or RevFbk and not RevCtrl or RevCtrl and not RevFbk) else pre(reached) or not (FwdFbk and not FwdCtrl or FwdCtrl and not FwdFbk or RevFbk and not RevCtrl or RevCtrl and not RevFbk);
          away = if reached and (FwdFbk and not FwdCtrl or FwdCtrl and not FwdFbk or RevFbk and not RevCtrl or RevCtrl and not RevFbk) then min(pre(away) + 1, 1000000000) else 0;
          MonDynErr = MonEn and (pre(MonDynErr) and not (ResetOp or ResetAut) or not reached and since >= integer(MonDynTi/Ts + 0.5));
          MonStatErr = MonEn and (pre(MonStatErr) and not (ResetOp or ResetAut) or away > 0 and away >= integer(MonStatTi/Ts + 0.5));
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "MON BIN DRV", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if SafePosAct then "Safe" elseif not Trip then "Trip" elseif FwdFbk then "Fwd" elseif RevFbk then "Rev" else "Stop"), textColor = {71, 92, 167}), Text(extent = {{-94, -26}, {50, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"), textColor = {91, 33, 182}), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if SafePosAct or not Trip or MonStatErr or MonDynErr then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end MonBinDrv;

      model AnaVlv "An analog valve's operating and control side (AnaVlv, VDI/VDE/NAMUR 2658-3): Pos, its position set point, to the plant's positioner. Open, it follows its set point within Min..Max: PosInt from the PEA's logic or PosMan from the POL, as its source says (Internal, Manual); closed, Min. In Operator the POL opens and closes it (OpenOp, CloseOp), in Automatic the PEA's logic (OpenAut, CloseAut). Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeOpen: Max, else Min; without HasSafePos it holds), and it goes on as it was once they are gone; Permit (Perm 0) keeps it from leaving it. OpenFbk, CloseFbk and PosFbk worked out from Pos or from the plant (OpenSensor, CloseSensor, PosSensor). Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean SafeOpen = false "Its safe position (SafePos): Max (true) or Min (false)";
        parameter Boolean HasSafePos = true "It has a safe position (SafePosEn); false, a lock holds Pos where it is";
        parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";
        parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";
        parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";
        parameter Real Min = 0 "The least position taken (PosMin)";
        parameter Real Max = 100 "The greatest position taken (PosMax)";
        parameter Real SclMin = Min "Its scale's start (PosSclMin)";
        parameter Real SclMax = Max "Its scale's end (PosSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (PosUnit)";
        parameter Real ManualStart = 0 "PosMan at the start: the POL's set point";
        parameter Boolean OpenFbkFromCtrl = true "OpenFbk worked out, Pos at Max (OpenFbkCalc); false, OpenSensor";
        parameter Boolean CloseFbkFromCtrl = true "CloseFbk worked out, Pos at Min (CloseFbkCalc); false, CloseSensor";
        parameter Boolean PosFbkFromCtrl = true "PosFbk worked out, Pos (PosFbkCalc); false, PosSensor";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA's logic; Types.Man (2), Manual, the POL's";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput OpenAut "The PEA's logic: open (in Automatic)" annotation(Placement(transformation(extent = {{-120, 35}, {-100, 55}})));
        Interfaces.BooleanInput CloseAut "The PEA's logic: close (in Automatic)" annotation(Placement(transformation(extent = {{-120, 5}, {-100, 25}})));
        Interfaces.RealInput PosInt "The PEA's logic's position set point (source Internal)" annotation(Placement(transformation(extent = {{-120, -25}, {-100, -5}})));
        Interfaces.BooleanInput ResetAut "The PEA's logic: reset (Protect, a monitored error)" annotation(Placement(transformation(extent = {{-120, -55}, {-100, -35}})));
        Interfaces.BooleanInput Perm(start = true) "1: switching on permitted (Permit)" annotation(Placement(transformation(origin = {-60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Intl(start = true) "1: no interlock (0: its safe position)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Prot(start = true) "1: no protective trip (0: its safe position, latched until a reset)" annotation(Placement(transformation(origin = {60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput Pos(start = Min, fixed = true) "The position set point in force; to the valve's positioner (Value)" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanInput OpenSensor "The valve's open end position switch (without OpenFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, 5}, {120, 25}})));
        Interfaces.BooleanInput CloseSensor "The valve's closed end position switch (without CloseFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -25}, {120, -5}})));
        Interfaces.RealInput PosSensor "The valve's position as measured (without PosFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -55}, {120, -35}})));
        input Boolean OpenOp = false, CloseOp = false "The operator's open and close (pulses, in Operator)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";
        input Boolean SrcIntAut = false, SrcManAut = false "The PEA's logic asks for the source Internal, Manual (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean SafePos = SafeOpen, SafePosEn = HasSafePos "Its safe position: Max (1) or Min (0); whether it has one";
        output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";
        output Boolean OpenAct(start = false, fixed = true), CloseAct(start = true, fixed = true) "It is set to open, to close";
        output Real PosMin = Min, PosMax = Max "Its set point's limits";
        output Real PosSclMin = SclMin, PosSclMax = SclMax "Its scale";
        output Integer PosUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        input Real PosMan = ManualStart "The POL's set point (Manual)";
        output Real PosRbk(start = 0, fixed = true) "The set point read back: PosInt or PosMan, as the source says";
        output Boolean OpenFbkCalc = OpenFbkFromCtrl, CloseFbkCalc = CloseFbkFromCtrl, PosFbkCalc = PosFbkFromCtrl "Its feedbacks worked out from Pos (1) or sensed (0)";
        output Boolean OpenFbk(start = false, fixed = true), CloseFbk(start = true, fixed = true) "At its open, its closed end";
        output Real PosFbk(start = Min, fixed = true) "Its position";
        output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";
        output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";
        input Boolean ResetOp = false "The operator's reset (a pulse): Protect, once Prot is 1 again, and a monitored error";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";
        output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
          SrcIntAct = src == Types.Int;
          SrcManAct = src == Types.Man;
          Permit = not PermEn or Perm;
          Interlock = not IntlEn or Intl;
          Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
          SafePosAct = not Interlock or not Protect;
          // (a lock leaves it as it was set: it goes on so once the lock is gone)
          OpenAct = if SafePosAct or StateOffAct then pre(OpenAct)
            elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (StateOpAct and CloseOp or StateAutAct and CloseAut) then SafePos
            elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (Permit or SafePos) then true
            elseif (StateOpAct and CloseOp or StateAutAct and CloseAut) and (Permit or not SafePos) then false
            else pre(OpenAct);
          CloseAct = not OpenAct;
          PosRbk = if SrcIntAct then PosInt else PosMan;
          Pos = if SafePosAct then (if SafePosEn then (if SafePos then PosMax else PosMin) else pre(Pos)) elseif OpenAct then min(PosMax, max(PosMin, PosRbk)) else PosMin;
          PosFbk = if PosFbkCalc then Pos else PosSensor;
          OpenFbk = if OpenFbkCalc then Pos >= PosMax else OpenSensor;
          CloseFbk = if CloseFbkCalc then Pos <= PosMin else CloseSensor;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "ANA VLV", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if SafePosAct then "Safe" elseif OpenAct then String(Pos, significantDigits = 3) + " %" else "Closed"), textColor = {71, 92, 167}), Text(extent = {{-94, -26}, {50, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"), textColor = {91, 33, 182}), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if SafePosAct then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaVlv;

      model MonAnaVlv "An analog valve's operating and control side (MonAnaVlv, VDI/VDE/NAMUR 2658-3): Pos, its position set point, to the plant's positioner. Open, it follows its set point within Min..Max: PosInt from the PEA's logic or PosMan from the POL, as its source says (Internal, Manual); closed, Min. In Operator the POL opens and closes it (OpenOp, CloseOp), in Automatic the PEA's logic (OpenAut, CloseAut). Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeOpen: Max, else Min; without HasSafePos it holds), and it goes on as it was once they are gone; Permit (Perm 0) keeps it from leaving it. OpenFbk, CloseFbk and PosFbk worked out from Pos or from the plant (OpenSensor, CloseSensor, PosSensor); their disagreement monitored (Feedback Monitoring: MonDynErr, MonStatErr, each until a reset), and the position: PosReachedFbk within PosTolerance, MonPosErr while it is not reached for MonPosTi. Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean SafeOpen = false "Its safe position (SafePos): Max (true) or Min (false)";
        parameter Boolean HasSafePos = true "It has a safe position (SafePosEn); false, a lock holds Pos where it is";
        parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";
        parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";
        parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";
        parameter Real Min = 0 "The least position taken (PosMin)";
        parameter Real Max = 100 "The greatest position taken (PosMax)";
        parameter Real SclMin = Min "Its scale's start (PosSclMin)";
        parameter Real SclMax = Max "Its scale's end (PosSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (PosUnit)";
        parameter Real ManualStart = 0 "PosMan at the start: the POL's set point";
        parameter Boolean OpenFbkFromCtrl = true "OpenFbk worked out, Pos at Max (OpenFbkCalc); false, OpenSensor";
        parameter Boolean CloseFbkFromCtrl = true "CloseFbk worked out, Pos at Min (CloseFbkCalc); false, CloseSensor";
        parameter Boolean PosFbkFromCtrl = true "PosFbk worked out, Pos (PosFbkCalc); false, PosSensor";
        parameter Boolean Monitor = true "MonEn at the start: its feedback monitored (the POL may switch it)";
        parameter Boolean MonitorSafePos = true "A monitored error puts it into its safe position (MonSafePos; a drive: stopped); false, it holds";
        parameter Real StaticTime(unit = "s") = 5 "MonStatTi: how long the feedback may leave what it was commanded to unasked";
        parameter Real DynamicTime(unit = "s") = 10 "MonDynTi: how long the feedback may take to follow a command";
        parameter Real Tolerance = 2 "PosTolerance: PosFbk this near Pos is the position reached";
        parameter Real PositionTime(unit = "s") = 15 "MonPosTi: how long the position may stay unreached";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA's logic; Types.Man (2), Manual, the POL's";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput OpenAut "The PEA's logic: open (in Automatic)" annotation(Placement(transformation(extent = {{-120, 35}, {-100, 55}})));
        Interfaces.BooleanInput CloseAut "The PEA's logic: close (in Automatic)" annotation(Placement(transformation(extent = {{-120, 5}, {-100, 25}})));
        Interfaces.RealInput PosInt "The PEA's logic's position set point (source Internal)" annotation(Placement(transformation(extent = {{-120, -25}, {-100, -5}})));
        Interfaces.BooleanInput ResetAut "The PEA's logic: reset (Protect, a monitored error)" annotation(Placement(transformation(extent = {{-120, -55}, {-100, -35}})));
        Interfaces.BooleanInput Perm(start = true) "1: switching on permitted (Permit)" annotation(Placement(transformation(origin = {-60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Intl(start = true) "1: no interlock (0: its safe position)" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Prot(start = true) "1: no protective trip (0: its safe position, latched until a reset)" annotation(Placement(transformation(origin = {60, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.RealOutput Pos(start = Min, fixed = true) "The position set point in force; to the valve's positioner (Value)" annotation(Placement(transformation(extent = {{100, 35}, {120, 55}})));
        Interfaces.BooleanInput OpenSensor "The valve's open end position switch (without OpenFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, 5}, {120, 25}})));
        Interfaces.BooleanInput CloseSensor "The valve's closed end position switch (without CloseFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -25}, {120, -5}})));
        Interfaces.RealInput PosSensor "The valve's position as measured (without PosFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -55}, {120, -35}})));
        input Boolean OpenOp = false, CloseOp = false "The operator's open and close (pulses, in Operator)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";
        input Boolean SrcIntAut = false, SrcManAut = false "The PEA's logic asks for the source Internal, Manual (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean SafePos = SafeOpen, SafePosEn = HasSafePos "Its safe position: Max (1) or Min (0); whether it has one";
        output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";
        output Boolean OpenAct(start = false, fixed = true), CloseAct(start = true, fixed = true) "It is set to open, to close";
        output Real PosMin = Min, PosMax = Max "Its set point's limits";
        output Real PosSclMin = SclMin, PosSclMax = SclMax "Its scale";
        output Integer PosUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        input Real PosMan = ManualStart "The POL's set point (Manual)";
        output Real PosRbk(start = 0, fixed = true) "The set point read back: PosInt or PosMan, as the source says";
        output Boolean OpenFbkCalc = OpenFbkFromCtrl, CloseFbkCalc = CloseFbkFromCtrl, PosFbkCalc = PosFbkFromCtrl "Its feedbacks worked out from Pos (1) or sensed (0)";
        output Boolean OpenFbk(start = false, fixed = true), CloseFbk(start = true, fixed = true) "At its open, its closed end";
        output Real PosFbk(start = Min, fixed = true) "Its position";
        output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";
        output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";
        input Boolean ResetOp = false "The operator's reset (a pulse): Protect, once Prot is 1 again, and a monitored error";
        input Boolean MonEn = Monitor "Its feedback monitored (the POL may switch it)";
        output Boolean MonSafePos = MonitorSafePos "A monitored error puts it into its safe position";
        output Real MonStatTi = StaticTime, MonDynTi = DynamicTime "Its monitoring times, in s";
        output Boolean MonStatErr(start = false, fixed = true) "Static error: the feedback left what it was commanded to, unasked, for MonStatTi";
        output Boolean MonDynErr(start = false, fixed = true) "Dynamic error: the feedback did not follow a command within MonDynTi";
        output Boolean PosReachedFbk(start = true, fixed = true) "PosFbk within PosTolerance of Pos";
        output Real PosTolerance = Tolerance, MonPosTi = PositionTime "Its position's tolerance; how long it may stay unreached, in s";
        output Boolean MonPosErr(start = false, fixed = true) "The position not reached for MonPosTi";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";
        output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source";
        discrete Boolean changed(start = false, fixed = true) "The command changed this cycle";
        discrete Integer since(start = 0, fixed = true) "Cycles since the command changed";
        discrete Boolean reached(start = true, fixed = true) "The feedback agreed with the command since it changed";
        discrete Integer away(start = 0, fixed = true) "Cycles the feedback has disagreed after it had agreed";
        discrete Boolean openEnd(start = false, fixed = true), closeEnd(start = true, fixed = true) "Pos at its ends: what the end switches should say";
        discrete Integer apart(start = 0, fixed = true) "Cycles the position has not been reached";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
          SrcIntAct = src == Types.Int;
          SrcManAct = src == Types.Man;
          Permit = not PermEn or Perm;
          Interlock = not IntlEn or Intl;
          Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
          SafePosAct = not Interlock or not Protect or (pre(MonStatErr) or pre(MonDynErr)) and MonSafePos;
          // (a lock leaves it as it was set: it goes on so once the lock is gone)
          OpenAct = if SafePosAct or StateOffAct then pre(OpenAct)
            elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (StateOpAct and CloseOp or StateAutAct and CloseAut) then SafePos
            elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (Permit or SafePos) then true
            elseif (StateOpAct and CloseOp or StateAutAct and CloseAut) and (Permit or not SafePos) then false
            else pre(OpenAct);
          CloseAct = not OpenAct;
          PosRbk = if SrcIntAct then PosInt else PosMan;
          Pos = if SafePosAct then (if SafePosEn then (if SafePos then PosMax else PosMin) else pre(Pos)) elseif OpenAct then min(PosMax, max(PosMin, PosRbk)) else PosMin;
          PosFbk = if PosFbkCalc then Pos else PosSensor;
          OpenFbk = if OpenFbkCalc then Pos >= PosMax else OpenSensor;
          CloseFbk = if CloseFbkCalc then Pos <= PosMin else CloseSensor;
          openEnd = Pos >= PosMax;
          closeEnd = Pos <= PosMin;
          changed = openEnd and not pre(openEnd) or pre(openEnd) and not openEnd or closeEnd and not pre(closeEnd) or pre(closeEnd) and not closeEnd;
          since = if changed then 0 else min(pre(since) + 1, 1000000000);
          reached = if changed then not (OpenFbk and not openEnd or openEnd and not OpenFbk or CloseFbk and not closeEnd or closeEnd and not CloseFbk) else pre(reached) or not (OpenFbk and not openEnd or openEnd and not OpenFbk or CloseFbk and not closeEnd or closeEnd and not CloseFbk);
          away = if reached and (OpenFbk and not openEnd or openEnd and not OpenFbk or CloseFbk and not closeEnd or closeEnd and not CloseFbk) then min(pre(away) + 1, 1000000000) else 0;
          MonDynErr = MonEn and (pre(MonDynErr) and not (ResetOp or ResetAut) or not reached and since >= integer(MonDynTi/Ts + 0.5));
          MonStatErr = MonEn and (pre(MonStatErr) and not (ResetOp or ResetAut) or away > 0 and away >= integer(MonStatTi/Ts + 0.5));
          PosReachedFbk = abs(PosFbk - Pos) <= PosTolerance;
          apart = if PosReachedFbk then 0 else min(pre(apart) + 1, 1000000000);
          MonPosErr = MonEn and apart > 0 and apart >= integer(MonPosTi/Ts + 0.5);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "MON ANA VLV", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if SafePosAct then "Safe" elseif OpenAct then String(Pos, significantDigits = 3) + " %" else "Closed"), textColor = {71, 92, 167}), Text(extent = {{-94, -26}, {50, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"), textColor = {91, 33, 182}), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if SafePosAct or MonStatErr or MonDynErr or MonPosErr then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end MonAnaVlv;

      model AnaDrv "A drive's operating and control side with its speed (AnaDrv, VDI/VDE/NAMUR 2658-3): FwdCtrl and RevCtrl to the plant's motor, Rpm its speed set point within Min..Max, from the PEA's logic (RpmInt) or the POL (RpmMan) as its source says (Internal, Manual). In Operator the POL starts and stops it (FwdOp, RevOp, StopOp), in Automatic the PEA's logic (FwdAut, RevAut, StopAut); Stop before Fwd and Rev, Fwd and Rev at once leave it as it was. Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeRunning: forward, else stopped); Permit (Perm 0) keeps it from starting; Trip 0 stops it. FwdFbk, RevFbk and RpmFbk worked out or from the plant (FwdSensor, RevSensor, RpmSensor). Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean SafeRunning = false "Its safe position (SafePos): running forward (true) or stopped (false)";
        parameter Boolean Forward = true "It may run forward (FwdEn)";
        parameter Boolean Reverse = false "It may run in reverse (RevEn)";
        parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";
        parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";
        parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";
        parameter Real Min = 0 "The least speed taken (RpmMin)";
        parameter Real Max = 100 "The greatest speed taken (RpmMax)";
        parameter Real SclMin = Min "Its scale's start (RpmSclMin)";
        parameter Real SclMax = Max "Its scale's end (RpmSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (RpmUnit)";
        parameter Real ManualStart = 100 "RpmMan at the start: the POL's set point";
        parameter Boolean FwdFbkFromCtrl = true "FwdFbk worked out from FwdCtrl (FwdFbkCalc); false, FwdSensor";
        parameter Boolean RevFbkFromCtrl = true "RevFbk worked out from RevCtrl (RevFbkCalc); false, RevSensor";
        parameter Boolean RpmFbkFromCtrl = true "RpmFbk worked out, Rpm while it runs (RpmFbkCalc); false, RpmSensor";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA's logic; Types.Man (2), Manual, the POL's";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput FwdAut "The PEA's logic: run forward (in Automatic)" annotation(Placement(transformation(extent = {{-120, 40}, {-100, 60}})));
        Interfaces.BooleanInput RevAut "The PEA's logic: run in reverse (in Automatic)" annotation(Placement(transformation(extent = {{-120, 15}, {-100, 35}})));
        Interfaces.BooleanInput StopAut "The PEA's logic: stop (in Automatic)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealInput RpmInt "The PEA's logic's speed set point (source Internal)" annotation(Placement(transformation(extent = {{-120, -35}, {-100, -15}})));
        Interfaces.BooleanInput ResetAut "The PEA's logic: reset (Protect, a monitored error)" annotation(Placement(transformation(extent = {{-120, -60}, {-100, -40}})));
        Interfaces.BooleanInput Perm(start = true) "1: switching on permitted (Permit)" annotation(Placement(transformation(origin = {-75, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Intl(start = true) "1: no interlock (0: its safe position)" annotation(Placement(transformation(origin = {-25, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Prot(start = true) "1: no protective trip (0: its safe position, latched until a reset)" annotation(Placement(transformation(origin = {25, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Trip(start = true) "Its motor protection: 1 no error, 0 tripped (stops it)" annotation(Placement(transformation(origin = {75, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanOutput FwdCtrl(start = false, fixed = true) "1: run forward; to the motor" annotation(Placement(transformation(extent = {{100, 40}, {120, 60}})));
        Interfaces.BooleanOutput RevCtrl(start = false, fixed = true) "1: run in reverse; to the motor" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
        Interfaces.RealOutput Rpm(start = 0, fixed = true) "The speed set point in force; to the motor's speed (a PumpDrive's LowSpeed, its Speed 0)" annotation(Placement(transformation(extent = {{100, 0}, {120, 20}})));
        Interfaces.BooleanInput FwdSensor "The motor runs forward, as the plant reports it (without FwdFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -20}, {120, 0}})));
        Interfaces.BooleanInput RevSensor "The motor runs in reverse, as the plant reports it (without RevFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
        Interfaces.RealInput RpmSensor "The motor's speed as measured (without RpmFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -60}, {120, -40}})));
        input Boolean FwdOp = false, RevOp = false, StopOp = false "The operator's forward, reverse, stop (pulses, in Operator)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";
        input Boolean SrcIntAut = false, SrcManAut = false "The PEA's logic asks for the source Internal, Manual (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean SafePos = SafeRunning "Its safe position: running (1) or stopped (0)";
        output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";
        output Boolean FwdEn = Forward, RevEn = Reverse "Its directions enabled";
        output Real RpmMin = Min, RpmMax = Max "Its set point's limits";
        output Real RpmSclMin = SclMin, RpmSclMax = SclMax "Its scale";
        output Integer RpmUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        input Real RpmMan = ManualStart "The POL's set point (Manual)";
        output Real RpmRbk(start = 0, fixed = true) "The set point read back: RpmInt or RpmMan, as the source says";
        output Boolean FwdFbkCalc = FwdFbkFromCtrl, RevFbkCalc = RevFbkFromCtrl, RpmFbkCalc = RpmFbkFromCtrl "Its feedbacks worked out (1) or sensed (0)";
        output Boolean FwdFbk(start = false, fixed = true), RevFbk(start = false, fixed = true) "Running forward, in reverse";
        output Real RpmFbk(start = 0, fixed = true) "Its speed";
        output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";
        output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";
        input Boolean ResetOp = false "The operator's reset (a pulse): Protect, once Prot is 1 again, and a monitored error";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";
        output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source";
        discrete Integer run(start = 0, fixed = true) "1 forward, -1 reverse, 0 stopped";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
          SrcIntAct = src == Types.Int;
          SrcManAct = src == Types.Man;
          Permit = not PermEn or Perm;
          Interlock = not IntlEn or Intl;
          Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
          SafePosAct = not Interlock or not Protect;
          run = if SafePosAct then (if SafePos then 1 else 0)
            elseif not Trip then 0
            elseif StateOffAct then pre(run)
            elseif StateOpAct and StopOp or StateAutAct and StopAut then 0
            elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn then pre(run)
            elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (Permit or pre(run) == 1) then 1
            elseif (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn and (Permit or pre(run) == -1) then -1
            else pre(run);
          FwdCtrl = run == 1;
          RevCtrl = run == -1;
          RpmRbk = if SrcIntAct then RpmInt else RpmMan;
          Rpm = min(RpmMax, max(RpmMin, RpmRbk));
          FwdFbk = if FwdFbkCalc then FwdCtrl else FwdSensor;
          RevFbk = if RevFbkCalc then RevCtrl else RevSensor;
          RpmFbk = if RpmFbkCalc then (if run <> 0 then Rpm else 0) else RpmSensor;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "ANA DRV", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if SafePosAct then "Safe" elseif not Trip then "Trip" elseif FwdFbk or RevFbk then String(RpmFbk, significantDigits = 3) + " %" else "Stop"), textColor = {71, 92, 167}), Text(extent = {{-94, -26}, {50, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"), textColor = {91, 33, 182}), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if SafePosAct or not Trip then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaDrv;

      model MonAnaDrv "A drive's operating and control side with its speed (MonAnaDrv, VDI/VDE/NAMUR 2658-3): FwdCtrl and RevCtrl to the plant's motor, Rpm its speed set point within Min..Max, from the PEA's logic (RpmInt) or the POL (RpmMan) as its source says (Internal, Manual). In Operator the POL starts and stops it (FwdOp, RevOp, StopOp), in Automatic the PEA's logic (FwdAut, RevAut, StopAut); Stop before Fwd and Rev, Fwd and Rev at once leave it as it was. Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeRunning: forward, else stopped); Permit (Perm 0) keeps it from starting; Trip 0 stops it. FwdFbk, RevFbk and RpmFbk worked out or from the plant (FwdSensor, RevSensor, RpmSensor); their disagreement monitored (Feedback Monitoring: MonDynErr, MonStatErr, each until a reset; an error stops it with MonSafePos), RpmErr = Rpm - RpmFbk, alarms on RpmFbk above RpmAHLim and, running, below RpmALLim. Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean SafeRunning = false "Its safe position (SafePos): running forward (true) or stopped (false)";
        parameter Boolean Forward = true "It may run forward (FwdEn)";
        parameter Boolean Reverse = false "It may run in reverse (RevEn)";
        parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";
        parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";
        parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";
        parameter Real Min = 0 "The least speed taken (RpmMin)";
        parameter Real Max = 100 "The greatest speed taken (RpmMax)";
        parameter Real SclMin = Min "Its scale's start (RpmSclMin)";
        parameter Real SclMax = Max "Its scale's end (RpmSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (RpmUnit)";
        parameter Real ManualStart = 100 "RpmMan at the start: the POL's set point";
        parameter Boolean FwdFbkFromCtrl = true "FwdFbk worked out from FwdCtrl (FwdFbkCalc); false, FwdSensor";
        parameter Boolean RevFbkFromCtrl = true "RevFbk worked out from RevCtrl (RevFbkCalc); false, RevSensor";
        parameter Boolean RpmFbkFromCtrl = true "RpmFbk worked out, Rpm while it runs (RpmFbkCalc); false, RpmSensor";
        parameter Boolean Monitor = true "MonEn at the start: its feedback monitored (the POL may switch it)";
        parameter Boolean MonitorSafePos = true "A monitored error puts it into its safe position (MonSafePos; a drive: stopped); false, it holds";
        parameter Real StaticTime(unit = "s") = 5 "MonStatTi: how long the feedback may leave what it was commanded to unasked";
        parameter Real DynamicTime(unit = "s") = 10 "MonDynTi: how long the feedback may take to follow a command";
        parameter Boolean HighAlarm = false "Its speed above RpmAHLim an alarm (RpmAHEn)";
        parameter Boolean LowAlarm = false "Its speed below RpmALLim, while it runs, an alarm (RpmALEn)";
        parameter Real HighLimit = 100 "RpmAHLim at the start (the POL may set it)";
        parameter Real LowLimit = 0 "RpmALLim at the start (the POL may set it)";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA's logic; Types.Man (2), Manual, the POL's";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanInput FwdAut "The PEA's logic: run forward (in Automatic)" annotation(Placement(transformation(extent = {{-120, 40}, {-100, 60}})));
        Interfaces.BooleanInput RevAut "The PEA's logic: run in reverse (in Automatic)" annotation(Placement(transformation(extent = {{-120, 15}, {-100, 35}})));
        Interfaces.BooleanInput StopAut "The PEA's logic: stop (in Automatic)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealInput RpmInt "The PEA's logic's speed set point (source Internal)" annotation(Placement(transformation(extent = {{-120, -35}, {-100, -15}})));
        Interfaces.BooleanInput ResetAut "The PEA's logic: reset (Protect, a monitored error)" annotation(Placement(transformation(extent = {{-120, -60}, {-100, -40}})));
        Interfaces.BooleanInput Perm(start = true) "1: switching on permitted (Permit)" annotation(Placement(transformation(origin = {-75, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Intl(start = true) "1: no interlock (0: its safe position)" annotation(Placement(transformation(origin = {-25, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Prot(start = true) "1: no protective trip (0: its safe position, latched until a reset)" annotation(Placement(transformation(origin = {25, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanInput Trip(start = true) "Its motor protection: 1 no error, 0 tripped (stops it)" annotation(Placement(transformation(origin = {75, -70}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
        Interfaces.BooleanOutput FwdCtrl(start = false, fixed = true) "1: run forward; to the motor" annotation(Placement(transformation(extent = {{100, 40}, {120, 60}})));
        Interfaces.BooleanOutput RevCtrl(start = false, fixed = true) "1: run in reverse; to the motor" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
        Interfaces.RealOutput Rpm(start = 0, fixed = true) "The speed set point in force; to the motor's speed (a PumpDrive's LowSpeed, its Speed 0)" annotation(Placement(transformation(extent = {{100, 0}, {120, 20}})));
        Interfaces.BooleanInput FwdSensor "The motor runs forward, as the plant reports it (without FwdFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -20}, {120, 0}})));
        Interfaces.BooleanInput RevSensor "The motor runs in reverse, as the plant reports it (without RevFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
        Interfaces.RealInput RpmSensor "The motor's speed as measured (without RpmFbkFromCtrl)" annotation(Placement(transformation(extent = {{100, -60}, {120, -40}})));
        input Boolean FwdOp = false, RevOp = false, StopOp = false "The operator's forward, reverse, stop (pulses, in Operator)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";
        input Boolean SrcIntAut = false, SrcManAut = false "The PEA's logic asks for the source Internal, Manual (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean SafePos = SafeRunning "Its safe position: running (1) or stopped (0)";
        output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";
        output Boolean FwdEn = Forward, RevEn = Reverse "Its directions enabled";
        output Real RpmMin = Min, RpmMax = Max "Its set point's limits";
        output Real RpmSclMin = SclMin, RpmSclMax = SclMax "Its scale";
        output Integer RpmUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        input Real RpmMan = ManualStart "The POL's set point (Manual)";
        output Real RpmRbk(start = 0, fixed = true) "The set point read back: RpmInt or RpmMan, as the source says";
        output Boolean FwdFbkCalc = FwdFbkFromCtrl, RevFbkCalc = RevFbkFromCtrl, RpmFbkCalc = RpmFbkFromCtrl "Its feedbacks worked out (1) or sensed (0)";
        output Boolean FwdFbk(start = false, fixed = true), RevFbk(start = false, fixed = true) "Running forward, in reverse";
        output Real RpmFbk(start = 0, fixed = true) "Its speed";
        output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";
        output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";
        input Boolean ResetOp = false "The operator's reset (a pulse): Protect, once Prot is 1 again, and a monitored error";
        input Boolean MonEn = Monitor "Its feedback monitored (the POL may switch it)";
        output Boolean MonSafePos = MonitorSafePos "A monitored error puts it into its safe position";
        output Real MonStatTi = StaticTime, MonDynTi = DynamicTime "Its monitoring times, in s";
        output Boolean MonStatErr(start = false, fixed = true) "Static error: the feedback left what it was commanded to, unasked, for MonStatTi";
        output Boolean MonDynErr(start = false, fixed = true) "Dynamic error: the feedback did not follow a command within MonDynTi";
        output Real RpmErr(start = 0, fixed = true) "Rpm - RpmFbk";
        output Boolean RpmAHEn = HighAlarm, RpmALEn = LowAlarm "Its speed alarms enabled";
        input Real RpmAHLim = HighLimit, RpmALLim = LowLimit "Its speed alarms' limits (the POL may set them)";
        output Boolean RpmAHAct(start = false, fixed = true), RpmALAct(start = false, fixed = true) "Its speed above RpmAHLim; running, below RpmALLim";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";
        output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source";
        discrete Integer run(start = 0, fixed = true) "1 forward, -1 reverse, 0 stopped";
        discrete Boolean changed(start = false, fixed = true) "The command changed this cycle";
        discrete Integer since(start = 0, fixed = true) "Cycles since the command changed";
        discrete Boolean reached(start = true, fixed = true) "The feedback agreed with the command since it changed";
        discrete Integer away(start = 0, fixed = true) "Cycles the feedback has disagreed after it had agreed";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
          SrcIntAct = src == Types.Int;
          SrcManAct = src == Types.Man;
          Permit = not PermEn or Perm;
          Interlock = not IntlEn or Intl;
          Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
          SafePosAct = not Interlock or not Protect or (pre(MonStatErr) or pre(MonDynErr)) and MonSafePos;
          run = if SafePosAct then (if SafePos and not (pre(MonStatErr) or pre(MonDynErr)) then 1 else 0)
            elseif not Trip then 0
            elseif StateOffAct then pre(run)
            elseif StateOpAct and StopOp or StateAutAct and StopAut then 0
            elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn then pre(run)
            elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (Permit or pre(run) == 1) then 1
            elseif (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn and (Permit or pre(run) == -1) then -1
            else pre(run);
          FwdCtrl = run == 1;
          RevCtrl = run == -1;
          RpmRbk = if SrcIntAct then RpmInt else RpmMan;
          Rpm = min(RpmMax, max(RpmMin, RpmRbk));
          FwdFbk = if FwdFbkCalc then FwdCtrl else FwdSensor;
          RevFbk = if RevFbkCalc then RevCtrl else RevSensor;
          RpmFbk = if RpmFbkCalc then (if run <> 0 then Rpm else 0) else RpmSensor;
          changed = run <> pre(run);
          since = if changed then 0 else min(pre(since) + 1, 1000000000);
          reached = if changed then not (FwdFbk and not FwdCtrl or FwdCtrl and not FwdFbk or RevFbk and not RevCtrl or RevCtrl and not RevFbk) else pre(reached) or not (FwdFbk and not FwdCtrl or FwdCtrl and not FwdFbk or RevFbk and not RevCtrl or RevCtrl and not RevFbk);
          away = if reached and (FwdFbk and not FwdCtrl or FwdCtrl and not FwdFbk or RevFbk and not RevCtrl or RevCtrl and not RevFbk) then min(pre(away) + 1, 1000000000) else 0;
          MonDynErr = MonEn and (pre(MonDynErr) and not (ResetOp or ResetAut) or not reached and since >= integer(MonDynTi/Ts + 0.5));
          MonStatErr = MonEn and (pre(MonStatErr) and not (ResetOp or ResetAut) or away > 0 and away >= integer(MonStatTi/Ts + 0.5));
          RpmErr = Rpm - RpmFbk;
          RpmAHAct = RpmAHEn and RpmFbk > RpmAHLim;
          RpmALAct = RpmALEn and run <> 0 and RpmFbk < RpmALLim;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "MON ANA DRV", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if SafePosAct then "Safe" elseif not Trip then "Trip" elseif FwdFbk or RevFbk then String(RpmFbk, significantDigits = 3) + " %" else "Stop"), textColor = {71, 92, 167}), Text(extent = {{-94, -26}, {50, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"), textColor = {91, 33, 182}), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if SafePosAct or not Trip or MonStatErr or MonDynErr or RpmAHAct or RpmALAct then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end MonAnaDrv;

      model PIDCtrl "A PID controller's operating and control side (PIDCtrl, VDI/VDE/NAMUR 2658-3): MV to the plant (a valve's PosInt, a positioner's Value) from PV and its set point SP. In Automatic its algorithm runs with P, Ti and Td, which the POL may change: P the gain, % of MV per unit of PV; Ti the integral time (0: none); Td the derivative time (0: none), on PV, so that a step of SP does not kick. In Operator (manual) MV is MVMan, the POL's; Offline it holds. SP is SPInt from the PEA's logic or SPMan from the POL, as its source says (Internal, Manual), within SPMin..SPMax; MV within YMin..YMax, the integral part held there (no windup), taken over from manual without a bump. Run once a cycle Ts, as a PLC task runs it"
        parameter Real Kp = 1 "P at the start: the gain, % of MV per unit of PV (the POL may change it)";
        parameter Real Tn(unit = "s") = 10 "Ti at the start: the integral time (0: no integral part)";
        parameter Real Tv(unit = "s") = 0 "Td at the start: the derivative time (0: no derivative part)";
        parameter Boolean DirectActing = false "false, reverse acting: the output falls as PV rises above SP (heating, a tank's inlet valve); true, direct acting: it rises (cooling, a tank's outlet valve)";
        parameter Real YMin = 0 "The least MV (MVMin)";
        parameter Real YMax = 100 "The greatest MV (MVMax)";
        parameter Types.Unit YUnit = Types.Unit.percent "MV's unit (MVUnit)";
        parameter Real YStart = 0 "MVMan at the start, and the integral part's";
        parameter Real SPMin = 0 "The least set point taken (SPIntMin, SPManMin)";
        parameter Real SPMax = 100 "The greatest set point taken (SPIntMax, SPManMax)";
        parameter Real SPStart = 0 "SPMan at the start: the POL's set point";
        parameter Real ScaleMin = 0 "PV's and SP's scale's start (PVSclMin, SPSclMin)";
        parameter Real ScaleMax = 100 "Their scale's end (PVSclMax, SPSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "PV's and SP's unit (PVUnit, SPUnit)";
        parameter Integer ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA's logic): Types.Off (1), Operator (2), Automatic (3)";
        parameter Boolean ModeByLogic = false "The PEA's logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";
        parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA's logic; Types.Man (2), Manual, the POL's";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.RealInput PV "Process value" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
        Interfaces.RealInput SPInt "The PEA's logic's set point (source Internal), in PV's unit" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        Interfaces.RealOutput MV(start = YStart, fixed = true) "Manipulated value, YMin..YMax; to the plant" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Real SPMan = SPStart "The POL's set point (Manual)";
        input Real MVMan = YStart "The POL's MV (in Operator)";
        input Real P = Kp, Ti = Tn, Td = Tv "Its gain, integral and derivative time (the POL may change them)";
        input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";
        input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA's logic asks for Off, Operator, Automatic (with ModeByLogic)";
        input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";
        input Boolean SrcIntAut = false, SrcManAut = false "The PEA's logic asks for the source Internal, Manual (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Real PVSclMin = ScaleMin, PVSclMax = ScaleMax, SPSclMin = ScaleMin, SPSclMax = ScaleMax "PV's and SP's scale";
        output Integer PVUnit = Internal.unitCode(Unit), SPUnit = Internal.unitCode(Unit) "Their unit's MTP code";
        output Real SPIntMin = SPMin, SPIntMax = SPMax, SPManMin = SPMin, SPManMax = SPMax "The set points' limits";
        output Real SP(start = SPStart, fixed = true) "The set point in force: SPInt or SPMan, as the source says";
        output Real MVMin = YMin, MVMax = YMax, MVSclMin = YMin, MVSclMax = YMax "MV's limits and scale";
        output Integer MVUnit = Internal.unitCode(YUnit) "MV's unit's MTP code";
        output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";
        output Integer WQC = 255 "Worst quality code: good";
        output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";
        output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
      protected
        discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";
        discrete Integer src(start = SourceAtStart, fixed = true) "The source";
        discrete Real err(start = 0, fixed = true) "The control error, signed as it acts";
        discrete Real der_(start = 0, fixed = true) "The derivative part";
        discrete Real I(start = YStart, fixed = true) "The integral part (without one, MV's bias)";
        discrete Real pvLast(start = 0, fixed = true) "PV the cycle before";
        discrete Boolean first(start = true, fixed = true) "Its first cycle";
      equation
        when sample(0, Ts) then
          m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
          StateOffAct = m == Types.Off;
          StateOpAct = m == Types.Operator;
          StateAutAct = m == Types.Automatic;
          src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
          SrcIntAct = src == Types.Int;
          SrcManAct = src == Types.Man;
          SP = if SrcIntAct then min(SPIntMax, max(SPIntMin, SPInt)) else min(SPManMax, max(SPManMin, SPMan));
          err = (if DirectActing then PV - SP else SP - PV);
          // (the derivative on PV, none in its first cycle)
          der_ = if Td > 0 and not pre(first) then (if DirectActing then 1 else -1)*P*Td*(PV - pre(pvLast))/Ts else 0;
          pvLast = PV;
          first = false;
          // (automatic: the integral part on, within what leaves MV inside its limits; else it follows MV, for a
          // take-over without a bump)
          I = if StateAutAct then min(MVMax - P*err - der_, max(MVMin - P*err - der_, pre(I) + (if Ti > 0 then P*Ts/Ti*err else 0))) else (if StateOpAct then min(MVMax, max(MVMin, MVMan)) else pre(MV)) - P*err - der_;
          MV = if StateAutAct then min(MVMax, max(MVMin, P*err + I + der_)) else (if StateOpAct then min(MVMax, max(MVMin, MVMan)) else pre(MV));
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "PID CTRL", textColor = {63, 63, 70}), Text(extent = {{-94, 22}, {94, 2}}, textString = DynamicSelect("", String(PV, significantDigits = 3)), textColor = {71, 92, 167}), Text(extent = {{-94, -2}, {94, -22}}, textString = DynamicSelect("", String(SP, significantDigits = 3)), textColor = {14, 155, 170}), Text(extent = {{-94, -26}, {94, -54}}, textString = DynamicSelect("", if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Man"), textColor = {91, 33, 182}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end PIDCtrl;

      model LockView4 "A lock's display and logic (LockView4, VDI/VDE/NAMUR 2658-3): Out, the AND (Logic) or OR of its inputs used (In1En …), each inverted where In1Inv …, active low as an active element's locks: to its Perm, Intl or Prot, 0 locked. None used: Out 1. OutQC the worst quality code of the inputs used (16#FF, 255: none given)"
        parameter Boolean And = true "Logic: AND of its inputs used (true), else OR";
        parameter Boolean Use1 = false "In1En: input 1 used";
        parameter Boolean Invert1 = false "In1Inv: input 1 inverted";
        parameter Boolean Use2 = false "In2En: input 2 used";
        parameter Boolean Invert2 = false "In2Inv: input 2 inverted";
        parameter Boolean Use3 = false "In3En: input 3 used";
        parameter Boolean Invert3 = false "In3Inv: input 3 inverted";
        parameter Boolean Use4 = false "In4En: input 4 used";
        parameter Boolean Invert4 = false "In4Inv: input 4 inverted";
        parameter String Text1 = "" "In1Txt: input 1's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text2 = "" "In2Txt: input 2's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text3 = "" "In3Txt: input 3's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text4 = "" "In4Txt: input 4's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        Interfaces.BooleanInput In1(start = true) "Input 1 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 40}, {-100, 50}})));
        Interfaces.BooleanInput In2(start = true) "Input 2 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 10}, {-100, 20}})));
        Interfaces.BooleanInput In3(start = true) "Input 3 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -20}, {-100, -10}})));
        Interfaces.BooleanInput In4(start = true) "Input 4 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -40}})));
        Interfaces.BooleanOutput Out "1: not locked; to an active element's Perm, Intl or Prot" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Integer In1QC = 255 "Input 1's quality code (255: none)";
        input Integer In2QC = 255 "Input 2's quality code (255: none)";
        input Integer In3QC = 255 "Input 3's quality code (255: none)";
        input Integer In4QC = 255 "Input 4's quality code (255: none)";
        output Boolean Logic = And "Its logic: 1 AND, 0 OR";
        output Boolean In1En = Use1, In1Inv = Invert1 "Input 1 used, inverted";
        output Boolean In2En = Use2, In2Inv = Invert2 "Input 2 used, inverted";
        output Boolean In3En = Use3, In3Inv = Invert3 "Input 3 used, inverted";
        output Boolean In4En = Use4, In4Inv = Invert4 "Input 4 used, inverted";
        output Integer OutQC "Out's quality code: the worst of the inputs used";
        output Integer WQC = OutQC "Worst quality code";
      equation
        Out = if not (In1En or In2En or In3En or In4En) then true elseif Logic then (not In1En or (In1 and not In1Inv or In1Inv and not In1)) and (not In2En or (In2 and not In2Inv or In2Inv and not In2)) and (not In3En or (In3 and not In3Inv or In3Inv and not In3)) and (not In4En or (In4 and not In4Inv or In4Inv and not In4)) else In1En and (In1 and not In1Inv or In1Inv and not In1) or In2En and (In2 and not In2Inv or In2Inv and not In2) or In3En and (In3 and not In3Inv or In3Inv and not In3) or In4En and (In4 and not In4Inv or In4Inv and not In4);
        // ponytail: the worst taken as the least byte; the series' sheet on quality codes orders them
        OutQC = min({if In1En then In1QC else 255, if In2En then In2QC else 255, if In3En then In3QC else 255, if In4En then In4QC else 255});
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "LOCK 4", textColor = {63, 63, 70}), Text(extent = {{-60, 20}, {60, -20}}, textString = DynamicSelect("&", if Logic then "&" else "≥" + "1"), textColor = {63, 63, 70}, visible = DynamicSelect(true, true)), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if not Out then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LockView4;

      model LockView8 "A lock's display and logic (LockView8, VDI/VDE/NAMUR 2658-3): Out, the AND (Logic) or OR of its inputs used (In1En …), each inverted where In1Inv …, active low as an active element's locks: to its Perm, Intl or Prot, 0 locked. None used: Out 1. OutQC the worst quality code of the inputs used (16#FF, 255: none given)"
        parameter Boolean And = true "Logic: AND of its inputs used (true), else OR";
        parameter Boolean Use1 = false "In1En: input 1 used";
        parameter Boolean Invert1 = false "In1Inv: input 1 inverted";
        parameter Boolean Use2 = false "In2En: input 2 used";
        parameter Boolean Invert2 = false "In2Inv: input 2 inverted";
        parameter Boolean Use3 = false "In3En: input 3 used";
        parameter Boolean Invert3 = false "In3Inv: input 3 inverted";
        parameter Boolean Use4 = false "In4En: input 4 used";
        parameter Boolean Invert4 = false "In4Inv: input 4 inverted";
        parameter Boolean Use5 = false "In5En: input 5 used";
        parameter Boolean Invert5 = false "In5Inv: input 5 inverted";
        parameter Boolean Use6 = false "In6En: input 6 used";
        parameter Boolean Invert6 = false "In6Inv: input 6 inverted";
        parameter Boolean Use7 = false "In7En: input 7 used";
        parameter Boolean Invert7 = false "In7Inv: input 7 inverted";
        parameter Boolean Use8 = false "In8En: input 8 used";
        parameter Boolean Invert8 = false "In8Inv: input 8 inverted";
        parameter String Text1 = "" "In1Txt: input 1's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text2 = "" "In2Txt: input 2's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text3 = "" "In3Txt: input 3's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text4 = "" "In4Txt: input 4's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text5 = "" "In5Txt: input 5's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text6 = "" "In6Txt: input 6's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text7 = "" "In7Txt: input 7's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text8 = "" "In8Txt: input 8's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        Interfaces.BooleanInput In1(start = true) "Input 1 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 40}})));
        Interfaces.BooleanInput In2(start = true) "Input 2 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 20}, {-100, 30}})));
        Interfaces.BooleanInput In3(start = true) "Input 3 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 10}, {-100, 20}})));
        Interfaces.BooleanInput In4(start = true) "Input 4 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 0}, {-100, 10}})));
        Interfaces.BooleanInput In5(start = true) "Input 5 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 0}})));
        Interfaces.BooleanInput In6(start = true) "Input 6 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -20}, {-100, -10}})));
        Interfaces.BooleanInput In7(start = true) "Input 7 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -20}})));
        Interfaces.BooleanInput In8(start = true) "Input 8 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -40}, {-100, -30}})));
        Interfaces.BooleanOutput Out "1: not locked; to an active element's Perm, Intl or Prot" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Integer In1QC = 255 "Input 1's quality code (255: none)";
        input Integer In2QC = 255 "Input 2's quality code (255: none)";
        input Integer In3QC = 255 "Input 3's quality code (255: none)";
        input Integer In4QC = 255 "Input 4's quality code (255: none)";
        input Integer In5QC = 255 "Input 5's quality code (255: none)";
        input Integer In6QC = 255 "Input 6's quality code (255: none)";
        input Integer In7QC = 255 "Input 7's quality code (255: none)";
        input Integer In8QC = 255 "Input 8's quality code (255: none)";
        output Boolean Logic = And "Its logic: 1 AND, 0 OR";
        output Boolean In1En = Use1, In1Inv = Invert1 "Input 1 used, inverted";
        output Boolean In2En = Use2, In2Inv = Invert2 "Input 2 used, inverted";
        output Boolean In3En = Use3, In3Inv = Invert3 "Input 3 used, inverted";
        output Boolean In4En = Use4, In4Inv = Invert4 "Input 4 used, inverted";
        output Boolean In5En = Use5, In5Inv = Invert5 "Input 5 used, inverted";
        output Boolean In6En = Use6, In6Inv = Invert6 "Input 6 used, inverted";
        output Boolean In7En = Use7, In7Inv = Invert7 "Input 7 used, inverted";
        output Boolean In8En = Use8, In8Inv = Invert8 "Input 8 used, inverted";
        output Integer OutQC "Out's quality code: the worst of the inputs used";
        output Integer WQC = OutQC "Worst quality code";
      equation
        Out = if not (In1En or In2En or In3En or In4En or In5En or In6En or In7En or In8En) then true elseif Logic then (not In1En or (In1 and not In1Inv or In1Inv and not In1)) and (not In2En or (In2 and not In2Inv or In2Inv and not In2)) and (not In3En or (In3 and not In3Inv or In3Inv and not In3)) and (not In4En or (In4 and not In4Inv or In4Inv and not In4)) and (not In5En or (In5 and not In5Inv or In5Inv and not In5)) and (not In6En or (In6 and not In6Inv or In6Inv and not In6)) and (not In7En or (In7 and not In7Inv or In7Inv and not In7)) and (not In8En or (In8 and not In8Inv or In8Inv and not In8)) else In1En and (In1 and not In1Inv or In1Inv and not In1) or In2En and (In2 and not In2Inv or In2Inv and not In2) or In3En and (In3 and not In3Inv or In3Inv and not In3) or In4En and (In4 and not In4Inv or In4Inv and not In4) or In5En and (In5 and not In5Inv or In5Inv and not In5) or In6En and (In6 and not In6Inv or In6Inv and not In6) or In7En and (In7 and not In7Inv or In7Inv and not In7) or In8En and (In8 and not In8Inv or In8Inv and not In8);
        // ponytail: the worst taken as the least byte; the series' sheet on quality codes orders them
        OutQC = min({if In1En then In1QC else 255, if In2En then In2QC else 255, if In3En then In3QC else 255, if In4En then In4QC else 255, if In5En then In5QC else 255, if In6En then In6QC else 255, if In7En then In7QC else 255, if In8En then In8QC else 255});
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "LOCK 8", textColor = {63, 63, 70}), Text(extent = {{-60, 20}, {60, -20}}, textString = DynamicSelect("&", if Logic then "&" else "≥" + "1"), textColor = {63, 63, 70}, visible = DynamicSelect(true, true)), Rectangle(extent = {{64, -30}, {90, -52}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if not Out then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end LockView8;

      model LockView16 "A lock's display and logic (LockView16, VDI/VDE/NAMUR 2658-3): Out, the AND (Logic) or OR of its inputs used (In1En …), each inverted where In1Inv …, active low as an active element's locks: to its Perm, Intl or Prot, 0 locked. None used: Out 1. OutQC the worst quality code of the inputs used (16#FF, 255: none given)"
        parameter Boolean And = true "Logic: AND of its inputs used (true), else OR";
        parameter Boolean Use1 = false "In1En: input 1 used";
        parameter Boolean Invert1 = false "In1Inv: input 1 inverted";
        parameter Boolean Use2 = false "In2En: input 2 used";
        parameter Boolean Invert2 = false "In2Inv: input 2 inverted";
        parameter Boolean Use3 = false "In3En: input 3 used";
        parameter Boolean Invert3 = false "In3Inv: input 3 inverted";
        parameter Boolean Use4 = false "In4En: input 4 used";
        parameter Boolean Invert4 = false "In4Inv: input 4 inverted";
        parameter Boolean Use5 = false "In5En: input 5 used";
        parameter Boolean Invert5 = false "In5Inv: input 5 inverted";
        parameter Boolean Use6 = false "In6En: input 6 used";
        parameter Boolean Invert6 = false "In6Inv: input 6 inverted";
        parameter Boolean Use7 = false "In7En: input 7 used";
        parameter Boolean Invert7 = false "In7Inv: input 7 inverted";
        parameter Boolean Use8 = false "In8En: input 8 used";
        parameter Boolean Invert8 = false "In8Inv: input 8 inverted";
        parameter Boolean Use9 = false "In9En: input 9 used";
        parameter Boolean Invert9 = false "In9Inv: input 9 inverted";
        parameter Boolean Use10 = false "In10En: input 10 used";
        parameter Boolean Invert10 = false "In10Inv: input 10 inverted";
        parameter Boolean Use11 = false "In11En: input 11 used";
        parameter Boolean Invert11 = false "In11Inv: input 11 inverted";
        parameter Boolean Use12 = false "In12En: input 12 used";
        parameter Boolean Invert12 = false "In12Inv: input 12 inverted";
        parameter Boolean Use13 = false "In13En: input 13 used";
        parameter Boolean Invert13 = false "In13Inv: input 13 inverted";
        parameter Boolean Use14 = false "In14En: input 14 used";
        parameter Boolean Invert14 = false "In14Inv: input 14 inverted";
        parameter Boolean Use15 = false "In15En: input 15 used";
        parameter Boolean Invert15 = false "In15Inv: input 15 inverted";
        parameter Boolean Use16 = false "In16En: input 16 used";
        parameter Boolean Invert16 = false "In16Inv: input 16 inverted";
        parameter String Text1 = "" "In1Txt: input 1's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text2 = "" "In2Txt: input 2's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text3 = "" "In3Txt: input 3's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text4 = "" "In4Txt: input 4's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text5 = "" "In5Txt: input 5's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text6 = "" "In6Txt: input 6's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text7 = "" "In7Txt: input 7's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text8 = "" "In8Txt: input 8's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text9 = "" "In9Txt: input 9's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text10 = "" "In10Txt: input 10's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text11 = "" "In11Txt: input 11's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text12 = "" "In12Txt: input 12's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text13 = "" "In13Txt: input 13's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text14 = "" "In14Txt: input 14's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text15 = "" "In15Txt: input 15's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String Text16 = "" "In16Txt: input 16's text (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        Interfaces.BooleanInput In1(start = true) "Input 1 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 70}, {-100, 80}})));
        Interfaces.BooleanInput In2(start = true) "Input 2 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 60}, {-100, 70}})));
        Interfaces.BooleanInput In3(start = true) "Input 3 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 50}, {-100, 60}})));
        Interfaces.BooleanInput In4(start = true) "Input 4 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 40}, {-100, 50}})));
        Interfaces.BooleanInput In5(start = true) "Input 5 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 40}})));
        Interfaces.BooleanInput In6(start = true) "Input 6 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 20}, {-100, 30}})));
        Interfaces.BooleanInput In7(start = true) "Input 7 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 10}, {-100, 20}})));
        Interfaces.BooleanInput In8(start = true) "Input 8 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, 0}, {-100, 10}})));
        Interfaces.BooleanInput In9(start = true) "Input 9 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 0}})));
        Interfaces.BooleanInput In10(start = true) "Input 10 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -20}, {-100, -10}})));
        Interfaces.BooleanInput In11(start = true) "Input 11 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -20}})));
        Interfaces.BooleanInput In12(start = true) "Input 12 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -40}, {-100, -30}})));
        Interfaces.BooleanInput In13(start = true) "Input 13 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -40}})));
        Interfaces.BooleanInput In14(start = true) "Input 14 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -60}, {-100, -50}})));
        Interfaces.BooleanInput In15(start = true) "Input 15 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -70}, {-100, -60}})));
        Interfaces.BooleanInput In16(start = true) "Input 16 (1 lets it, unless inverted)" annotation(Placement(transformation(extent = {{-120, -80}, {-100, -70}})));
        Interfaces.BooleanOutput Out "1: not locked; to an active element's Perm, Intl or Prot" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Integer In1QC = 255 "Input 1's quality code (255: none)";
        input Integer In2QC = 255 "Input 2's quality code (255: none)";
        input Integer In3QC = 255 "Input 3's quality code (255: none)";
        input Integer In4QC = 255 "Input 4's quality code (255: none)";
        input Integer In5QC = 255 "Input 5's quality code (255: none)";
        input Integer In6QC = 255 "Input 6's quality code (255: none)";
        input Integer In7QC = 255 "Input 7's quality code (255: none)";
        input Integer In8QC = 255 "Input 8's quality code (255: none)";
        input Integer In9QC = 255 "Input 9's quality code (255: none)";
        input Integer In10QC = 255 "Input 10's quality code (255: none)";
        input Integer In11QC = 255 "Input 11's quality code (255: none)";
        input Integer In12QC = 255 "Input 12's quality code (255: none)";
        input Integer In13QC = 255 "Input 13's quality code (255: none)";
        input Integer In14QC = 255 "Input 14's quality code (255: none)";
        input Integer In15QC = 255 "Input 15's quality code (255: none)";
        input Integer In16QC = 255 "Input 16's quality code (255: none)";
        output Boolean Logic = And "Its logic: 1 AND, 0 OR";
        output Boolean In1En = Use1, In1Inv = Invert1 "Input 1 used, inverted";
        output Boolean In2En = Use2, In2Inv = Invert2 "Input 2 used, inverted";
        output Boolean In3En = Use3, In3Inv = Invert3 "Input 3 used, inverted";
        output Boolean In4En = Use4, In4Inv = Invert4 "Input 4 used, inverted";
        output Boolean In5En = Use5, In5Inv = Invert5 "Input 5 used, inverted";
        output Boolean In6En = Use6, In6Inv = Invert6 "Input 6 used, inverted";
        output Boolean In7En = Use7, In7Inv = Invert7 "Input 7 used, inverted";
        output Boolean In8En = Use8, In8Inv = Invert8 "Input 8 used, inverted";
        output Boolean In9En = Use9, In9Inv = Invert9 "Input 9 used, inverted";
        output Boolean In10En = Use10, In10Inv = Invert10 "Input 10 used, inverted";
        output Boolean In11En = Use11, In11Inv = Invert11 "Input 11 used, inverted";
        output Boolean In12En = Use12, In12Inv = Invert12 "Input 12 used, inverted";
        output Boolean In13En = Use13, In13Inv = Invert13 "Input 13 used, inverted";
        output Boolean In14En = Use14, In14Inv = Invert14 "Input 14 used, inverted";
        output Boolean In15En = Use15, In15Inv = Invert15 "Input 15 used, inverted";
        output Boolean In16En = Use16, In16Inv = Invert16 "Input 16 used, inverted";
        output Integer OutQC "Out's quality code: the worst of the inputs used";
        output Integer WQC = OutQC "Worst quality code";
      equation
        Out = if not (In1En or In2En or In3En or In4En or In5En or In6En or In7En or In8En or In9En or In10En or In11En or In12En or In13En or In14En or In15En or In16En) then true elseif Logic then (not In1En or (In1 and not In1Inv or In1Inv and not In1)) and (not In2En or (In2 and not In2Inv or In2Inv and not In2)) and (not In3En or (In3 and not In3Inv or In3Inv and not In3)) and (not In4En or (In4 and not In4Inv or In4Inv and not In4)) and (not In5En or (In5 and not In5Inv or In5Inv and not In5)) and (not In6En or (In6 and not In6Inv or In6Inv and not In6)) and (not In7En or (In7 and not In7Inv or In7Inv and not In7)) and (not In8En or (In8 and not In8Inv or In8Inv and not In8)) and (not In9En or (In9 and not In9Inv or In9Inv and not In9)) and (not In10En or (In10 and not In10Inv or In10Inv and not In10)) and (not In11En or (In11 and not In11Inv or In11Inv and not In11)) and (not In12En or (In12 and not In12Inv or In12Inv and not In12)) and (not In13En or (In13 and not In13Inv or In13Inv and not In13)) and (not In14En or (In14 and not In14Inv or In14Inv and not In14)) and (not In15En or (In15 and not In15Inv or In15Inv and not In15)) and (not In16En or (In16 and not In16Inv or In16Inv and not In16)) else In1En and (In1 and not In1Inv or In1Inv and not In1) or In2En and (In2 and not In2Inv or In2Inv and not In2) or In3En and (In3 and not In3Inv or In3Inv and not In3) or In4En and (In4 and not In4Inv or In4Inv and not In4) or In5En and (In5 and not In5Inv or In5Inv and not In5) or In6En and (In6 and not In6Inv or In6Inv and not In6) or In7En and (In7 and not In7Inv or In7Inv and not In7) or In8En and (In8 and not In8Inv or In8Inv and not In8) or In9En and (In9 and not In9Inv or In9Inv and not In9) or In10En and (In10 and not In10Inv or In10Inv and not In10) or In11En and (In11 and not In11Inv or In11Inv and not In11) or In12En and (In12 and not In12Inv or In12Inv and not In12) or In13En and (In13 and not In13Inv or In13Inv and not In13) or In14En and (In14 and not In14Inv or In14Inv and not In14) or In15En and (In15 and not In15Inv or In15Inv and not In15) or In16En and (In16 and not In16Inv or In16Inv and not In16);
        // ponytail: the worst taken as the least byte; the series' sheet on quality codes orders them
        OutQC = min({if In1En then In1QC else 255, if In2En then In2QC else 255, if In3En then In3QC else 255, if In4En then In4QC else 255, if In5En then In5QC else 255, if In6En then In6QC else 255, if In7En then In7QC else 255, if In8En then In8QC else 255, if In9En then In9QC else 255, if In10En then In10QC else 255, if In11En then In11QC else 255, if In12En then In12QC else 255, if In13En then In13QC else 255, if In14En then In14QC else 255, if In15En then In15QC else 255, if In16En then In16QC else 255});
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 100}, {100, -100}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 94}, {90, 66}}, textString = "LOCK 16", textColor = {63, 63, 70}), Text(extent = {{-60, 20}, {60, -20}}, textString = DynamicSelect("&", if Logic then "&" else "≥" + "1"), textColor = {63, 63, 70}, visible = DynamicSelect(true, true)), Rectangle(extent = {{64, -70}, {90, -92}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if not Out then {236, 134, 41} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 134}, {150, 104}}, textString = "%name")}));
      end LockView16;

      model AnaMan "An analog operation element (AnaMan, VDI/VDE/NAMUR 2658-3): Y, VOut, to the PEA's logic: VMan, the POL's value within VMin..VMax; VRbk the value as given. VFbk is the quantity it acts on, worked out (VOut) or measured (Fbk). Run once a cycle Ts, as a PLC task runs it"
        parameter Real ManualStart = 0 "VMan at the start: the POL's value";
        parameter Real Min = 0 "Least value taken (VMin)";
        parameter Real Max = 100 "Greatest value taken (VMax)";
        parameter Real SclMin = Min "Scale's start (VSclMin)";
        parameter Real SclMax = Max "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        parameter Boolean FbkFromOut = true "VFbk worked out, VOut; false, Fbk";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.RealOutput Y = VOut "VOut, to the PEA's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.RealInput Fbk "The quantity it acts on, as measured (without FbkFromOut)" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));
        input Real VMan = ManualStart "The POL's value (Manual)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Real VOut(start = min(Max, max(Min, ManualStart)), fixed = true) "The value in force";
        output Real VMin = Min, VMax = Max "Its limits";
        output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Real VRbk(start = ManualStart, fixed = true) "The value as given: VMan";
        output Real VFbk(start = min(Max, max(Min, ManualStart)), fixed = true) "The quantity it acts on";
      equation
        when sample(0, Ts) then
          VRbk = VMan;
          VOut = min(VMax, max(VMin, VRbk));
          VFbk = if FbkFromOut then VOut else Fbk;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "ANA MAN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(VOut)), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaMan;

      model AnaManInt "An analog operation element (AnaManInt, VDI/VDE/NAMUR 2658-3): Y, VOut, to the PEA's logic: VInt from the PEA's logic or VMan from the POL, as its source says (Internal, Manual) within VMin..VMax; VRbk the value as given. VFbk is the quantity it acts on, worked out (VOut) or measured (Fbk). Run once a cycle Ts, as a PLC task runs it"
        parameter Real ManualStart = 0 "VMan at the start: the POL's value";
        parameter Real Min = 0 "Least value taken (VMin)";
        parameter Real Max = 100 "Greatest value taken (VMax)";
        parameter Real SclMin = Min "Scale's start (VSclMin)";
        parameter Real SclMax = Max "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        parameter Boolean FbkFromOut = true "VFbk worked out, VOut; false, Fbk";
        parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA's logic; Types.Man (2), Manual, the POL's";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.RealOutput Y = VOut "VOut, to the PEA's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.RealInput VInt "The PEA's logic's value (source Internal)" annotation(Placement(transformation(extent = {{-120, 10}, {-100, 30}})));
        Interfaces.RealInput Fbk "The quantity it acts on, as measured (without FbkFromOut)" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));
        input Real VMan = ManualStart "The POL's value (Manual)";
        input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";
        input Boolean SrcIntAut = false, SrcManAut = false "The PEA's logic asks for the source Internal, Manual (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Real VOut(start = min(Max, max(Min, ManualStart)), fixed = true) "The value in force";
        output Real VMin = Min, VMax = Max "Its limits";
        output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Real VRbk(start = ManualStart, fixed = true) "The value as given: VInt or VMan, as the source says";
        output Real VFbk(start = min(Max, max(Min, ManualStart)), fixed = true) "The quantity it acts on";
        output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";
        output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Integer src(start = SourceAtStart, fixed = true) "The source";
      equation
        when sample(0, Ts) then
          src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
          SrcIntAct = src == Types.Int;
          SrcManAct = src == Types.Man;
          VRbk = if SrcIntAct then VInt else VMan;
          VOut = min(VMax, max(VMin, VRbk));
          VFbk = if FbkFromOut then VOut else Fbk;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "ANA MAN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(VOut)), textColor = {14, 155, 170}), Text(extent = {{-94, -26}, {94, -54}}, textString = DynamicSelect("Int / Man", if SrcIntAct then "Int" else "Man"), textColor = {91, 33, 182}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaManInt;

      model DIntMan "An integer operation element (DIntMan, VDI/VDE/NAMUR 2658-3): Y, VOut, to the PEA's logic: VMan, the POL's value within VMin..VMax; VRbk the value as given. VFbk is the quantity it acts on, worked out (VOut) or measured (Fbk). Run once a cycle Ts, as a PLC task runs it"
        parameter Integer ManualStart = 0 "VMan at the start: the POL's value";
        parameter Integer Min = 0 "Least value taken (VMin)";
        parameter Integer Max = 100 "Greatest value taken (VMax)";
        parameter Integer SclMin = Min "Scale's start (VSclMin)";
        parameter Integer SclMax = Max "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        parameter Boolean FbkFromOut = true "VFbk worked out, VOut; false, Fbk";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Modelica.Blocks.Interfaces.IntegerOutput Y = VOut "VOut, to the PEA's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Modelica.Blocks.Interfaces.IntegerInput Fbk "The quantity it acts on, as measured (without FbkFromOut)" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));
        input Integer VMan = ManualStart "The POL's value (Manual)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Integer VOut(start = min(Max, max(Min, ManualStart)), fixed = true) "The value in force";
        output Integer VMin = Min, VMax = Max "Its limits";
        output Integer VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Integer VRbk(start = ManualStart, fixed = true) "The value as given: VMan";
        output Integer VFbk(start = min(Max, max(Min, ManualStart)), fixed = true) "The quantity it acts on";
      equation
        when sample(0, Ts) then
          VRbk = VMan;
          VOut = min(VMax, max(VMin, VRbk));
          VFbk = if FbkFromOut then VOut else Fbk;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "DINT MAN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(VOut)), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end DIntMan;

      model DIntManInt "An integer operation element (DIntManInt, VDI/VDE/NAMUR 2658-3): Y, VOut, to the PEA's logic: VInt from the PEA's logic or VMan from the POL, as its source says (Internal, Manual) within VMin..VMax; VRbk the value as given. VFbk is the quantity it acts on, worked out (VOut) or measured (Fbk). Run once a cycle Ts, as a PLC task runs it"
        parameter Integer ManualStart = 0 "VMan at the start: the POL's value";
        parameter Integer Min = 0 "Least value taken (VMin)";
        parameter Integer Max = 100 "Greatest value taken (VMax)";
        parameter Integer SclMin = Min "Scale's start (VSclMin)";
        parameter Integer SclMax = Max "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        parameter Boolean FbkFromOut = true "VFbk worked out, VOut; false, Fbk";
        parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA's logic; Types.Man (2), Manual, the POL's";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Modelica.Blocks.Interfaces.IntegerOutput Y = VOut "VOut, to the PEA's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Modelica.Blocks.Interfaces.IntegerInput VInt "The PEA's logic's value (source Internal)" annotation(Placement(transformation(extent = {{-120, 10}, {-100, 30}})));
        Modelica.Blocks.Interfaces.IntegerInput Fbk "The quantity it acts on, as measured (without FbkFromOut)" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));
        input Integer VMan = ManualStart "The POL's value (Manual)";
        input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";
        input Boolean SrcIntAut = false, SrcManAut = false "The PEA's logic asks for the source Internal, Manual (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Integer VOut(start = min(Max, max(Min, ManualStart)), fixed = true) "The value in force";
        output Integer VMin = Min, VMax = Max "Its limits";
        output Integer VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Integer VRbk(start = ManualStart, fixed = true) "The value as given: VInt or VMan, as the source says";
        output Integer VFbk(start = min(Max, max(Min, ManualStart)), fixed = true) "The quantity it acts on";
        output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";
        output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Integer src(start = SourceAtStart, fixed = true) "The source";
      equation
        when sample(0, Ts) then
          src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
          SrcIntAct = src == Types.Int;
          SrcManAct = src == Types.Man;
          VRbk = if SrcIntAct then VInt else VMan;
          VOut = min(VMax, max(VMin, VRbk));
          VFbk = if FbkFromOut then VOut else Fbk;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "DINT MAN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(VOut)), textColor = {14, 155, 170}), Text(extent = {{-94, -26}, {94, -54}}, textString = DynamicSelect("Int / Man", if SrcIntAct then "Int" else "Man"), textColor = {91, 33, 182}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end DIntManInt;

      model BinMan "A binary operation element (BinMan, VDI/VDE/NAMUR 2658-3): Y, VOut, to the PEA's logic: VMan, the POL's value. VFbk is the quantity it acts on, worked out (VOut) or measured (Fbk). Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean ManualStart = false "VMan at the start: the POL's value";
        parameter String State0 = "Off" "VState0: its text for false (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String State1 = "On" "VState1: its text for true (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter Boolean FbkFromOut = true "VFbk worked out, VOut; false, Fbk";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanOutput Y = VOut "VOut, to the PEA's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanInput Fbk "The quantity it acts on, as measured (without FbkFromOut)" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));
        input Boolean VMan = ManualStart "The POL's value (Manual)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean VOut(start = ManualStart, fixed = true) "The value in force";
        output Boolean VFbk(start = ManualStart, fixed = true) "The quantity it acts on";
      equation
        when sample(0, Ts) then
          VOut = VMan;
          VFbk = if FbkFromOut then VOut else Fbk;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "BIN MAN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if VOut then "1" else "0"), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end BinMan;

      model BinManInt "A binary operation element (BinManInt, VDI/VDE/NAMUR 2658-3): Y, VOut, to the PEA's logic: VInt from the PEA's logic or VMan from the POL, as its source says (Internal, Manual). VFbk is the quantity it acts on, worked out (VOut) or measured (Fbk). Run once a cycle Ts, as a PLC task runs it"
        parameter Boolean ManualStart = false "VMan at the start: the POL's value";
        parameter String State0 = "Off" "VState0: its text for false (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String State1 = "On" "VState1: its text for true (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter Boolean FbkFromOut = true "VFbk worked out, VOut; false, Fbk";
        parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA's logic; Types.Man (2), Manual, the POL's";
        parameter Boolean SourceByLogic = false "The PEA's logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        Interfaces.BooleanOutput Y = VOut "VOut, to the PEA's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        Interfaces.BooleanInput VInt "The PEA's logic's value (source Internal)" annotation(Placement(transformation(extent = {{-120, 10}, {-100, 30}})));
        Interfaces.BooleanInput Fbk "The quantity it acts on, as measured (without FbkFromOut)" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));
        input Boolean VMan = ManualStart "The POL's value (Manual)";
        input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";
        input Boolean SrcIntAut = false, SrcManAut = false "The PEA's logic asks for the source Internal, Manual (with SourceByLogic)";
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        output Boolean VOut(start = ManualStart, fixed = true) "The value in force";
        output Boolean VFbk(start = ManualStart, fixed = true) "The quantity it acts on";
        output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";
        output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA's logic (*Aut)";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        discrete Integer src(start = SourceAtStart, fixed = true) "The source";
      equation
        when sample(0, Ts) then
          src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
          SrcIntAct = src == Types.Int;
          SrcManAct = src == Types.Man;
          VOut = if SrcIntAct then VInt else VMan;
          VFbk = if FbkFromOut then VOut else Fbk;
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "BIN MAN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if VOut then "1" else "0"), textColor = {14, 155, 170}), Text(extent = {{-94, -26}, {94, -54}}, textString = DynamicSelect("Int / Man", if SrcIntAct then "Int" else "Man"), textColor = {91, 33, 182}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end BinManInt;

      model AnaProcessValueOut "A process value a procedure reports (ProcessValueOut, an AnaView): V is U, for the POL to read; its Owner to the procedure's Parameters"
        parameter Real SclMin = 0 "Scale's start (VSclMin)";
        parameter Real SclMax = 100 "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        Interfaces.RealInput U "The value shown" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        ParameterSocket Owner "To its procedure's Parameters: whose value it is" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        output Real V = U "The value";
        output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Integer WQC = 255 "Worst quality code: good";
      equation
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "PV OUT", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(V)), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaProcessValueOut;

      model AnaReportValue "A value a procedure reports at its end (ReportValue, an AnaView): V is U, for the POL to read; frozen while its service's ReportValueFreeze is set and in Completed, Stopped and Aborted, which take it anew as they come. Its Owner to the procedure's Parameters"
        parameter Real SclMin = 0 "Scale's start (VSclMin)";
        parameter Real SclMax = 100 "Scale's end (VSclMax)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";
        Interfaces.RealInput U "The value shown" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
        ParameterSocket Owner "To its procedure's Parameters: whose value it is" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        output Real V "The value: U, or as it froze";
        output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";
        output Integer VUnit = Internal.unitCode(Unit) "Its unit's MTP code";
        output Integer WQC = 255 "Worst quality code: good";
      protected
        Boolean ended = Owner.State == Types.Completed or Owner.State == Types.Stopped or Owner.State == Types.Aborted "Its service in a final state";
        Boolean frozen = Owner.Freeze or ended "Its value frozen";
        discrete Real held(start = 0, fixed = true) "U as it froze";
      equation
        when {frozen, ended} then
          held = U;
        end when;
        V = if frozen then held else U;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "REPORT", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(V)), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaReportValue;

      model AnaProcessValueIn "A process value the POL gives a procedure (AnaProcessValueIn, VDI/VDE/NAMUR 2658-4): V, another PEA's value say, with its quality VQC; Y, V, to the procedure's logic. The POL may configure its unit and scale: UnitExt, SclMinExt, SclMaxExt, taken by Apply into UnitCur, SclMinCur, SclMaxCur. Its Owner to the procedure's Parameters"
        parameter Real Start = 0 "V at the start";
        parameter Real SclMin = 0 "Its scale's start at the start (SclMinCur)";
        parameter Real SclMax = 100 "Its scale's end at the start (SclMaxCur)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit at the start (UnitCur)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        ParameterSocket Owner "To its procedure's Parameters: whose value it is" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        input Real V = Start "The value, as the POL gives it";
        input Integer VQC = 255 "Its quality code, as the POL gives it";
        output Integer WQC = 255 "Worst quality code of its configuration: good";
        Interfaces.RealOutput Y = V "V, to the procedure's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        input Integer UnitExt = Internal.unitCode(Unit) "The unit the POL configures (its MTP code)";
        input Real SclMinExt = SclMin, SclMaxExt = SclMax "The scale the POL configures";
        input Boolean Apply = false "The POL's configuration taken (a pulse)";
        output Integer UnitCur(start = Internal.unitCode(Unit), fixed = true) "Its unit (its MTP code)";
        output Real SclMinCur(start = SclMin, fixed = true), SclMaxCur(start = SclMax, fixed = true) "Its scale";
        output Boolean ApplyEn = true "It takes a configuration";
      equation
        when sample(0, Ts) then
          UnitCur = if Apply then UnitExt else pre(UnitCur);
          SclMinCur = if Apply then SclMinExt else pre(SclMinCur);
          SclMaxCur = if Apply then SclMaxExt else pre(SclMaxCur);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "PV IN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(V)), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end AnaProcessValueIn;

      model DIntProcessValueIn "A process value the POL gives a procedure (DIntProcessValueIn, VDI/VDE/NAMUR 2658-4): V, another PEA's value say, with its quality VQC; Y, V, to the procedure's logic. The POL may configure its unit and scale: UnitExt, SclMinExt, SclMaxExt, taken by Apply into UnitCur, SclMinCur, SclMaxCur. Its Owner to the procedure's Parameters"
        parameter Integer Start = 0 "V at the start";
        parameter Integer SclMin = 0 "Its scale's start at the start (SclMinCur)";
        parameter Integer SclMax = 100 "Its scale's end at the start (SclMaxCur)";
        parameter Types.Unit Unit = Types.Unit.percent "Its unit at the start (UnitCur)";
        parameter Real Ts(unit = "s") = 0.1 "Cycle time: the period of the PLC task it runs in, its service's" annotation(Evaluate = true);
        ParameterSocket Owner "To its procedure's Parameters: whose value it is" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        input Integer V = Start "The value, as the POL gives it";
        input Integer VQC = 255 "Its quality code, as the POL gives it";
        output Integer WQC = 255 "Worst quality code of its configuration: good";
        Interfaces.IntegerOutput Y = V "V, to the procedure's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
        input Integer OSLevel = 0 "The operator station's level (the POL writes it)";
        input Integer UnitExt = Internal.unitCode(Unit) "The unit the POL configures (its MTP code)";
        input Integer SclMinExt = SclMin, SclMaxExt = SclMax "The scale the POL configures";
        input Boolean Apply = false "The POL's configuration taken (a pulse)";
        output Integer UnitCur(start = Internal.unitCode(Unit), fixed = true) "Its unit (its MTP code)";
        output Integer SclMinCur(start = SclMin, fixed = true), SclMaxCur(start = SclMax, fixed = true) "Its scale";
        output Boolean ApplyEn = true "It takes a configuration";
      equation
        when sample(0, Ts) then
          UnitCur = if Apply then UnitExt else pre(UnitCur);
          SclMinCur = if Apply then SclMinExt else pre(SclMinCur);
          SclMaxCur = if Apply then SclMaxExt else pre(SclMaxCur);
        end when;
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "PV IN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", String(V)), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end DIntProcessValueIn;

      model BinProcessValueIn "A process value the POL gives a procedure (BinProcessValueIn, VDI/VDE/NAMUR 2658-4): V, another PEA's value say, with its quality VQC; Y, V, to the procedure's logic. Its Owner to the procedure's Parameters"
        parameter Boolean Start = false "V at the start";
        parameter String State0 = "Off" "VState0: its text for false (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        parameter String State1 = "On" "VState1: its text for true (in the MTP and the PLC's frame)" annotation(Dialog(group = "Texts"));
        ParameterSocket Owner "To its procedure's Parameters: whose value it is" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));
        input Boolean V = Start "The value, as the POL gives it";
        input Integer VQC = 255 "Its quality code, as the POL gives it";
        output Integer WQC = 255 "Worst quality code of its configuration: good";
        Interfaces.BooleanOutput Y = V "V, to the procedure's logic" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      equation
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "PV IN", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = DynamicSelect("", if V then "1" else "0"), textColor = {14, 155, 170}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end BinProcessValueIn;

      model PeaInformationLabel "The PEA's identity (PeaInformationLabel, VDI/VDE/NAMUR 2658-1, table 31): its maker, type, revisions, serial number, as texts in the MTP and the PLC's frame (GALEC knows no strings); the operator's AssetId, ComponentName and DeviceClass, which the POL may set; DeviceHealth, the PEA's worst quality code. One in a PEA"
        parameter String AssetId = "" "Its asset's id, the operator's (the POL may set it)" annotation(Dialog(group = "Texts"));
        parameter String ComponentName = "" "Its name in the plant (the POL may set it)" annotation(Dialog(group = "Texts"));
        parameter String DeviceClass = "" "Its class (the POL may set it)" annotation(Dialog(group = "Texts"));
        parameter String DeviceManual = "" "Its manual, a URL" annotation(Dialog(group = "Texts"));
        parameter String DeviceRevision = "1.0.0" "Its revision" annotation(Dialog(group = "Texts"));
        parameter String HardwareRevision = "" "Its hardware's revision" annotation(Dialog(group = "Texts"));
        parameter String Manufacturer = "" "Its maker" annotation(Dialog(group = "Texts"));
        parameter String ManufacturerUri = "" "Its maker's URI" annotation(Dialog(group = "Texts"));
        parameter String Model = "" "Its type's name (empty: the diagram's, its MTP's)" annotation(Dialog(group = "Texts"));
        parameter String ProductCode = "" "Its type's code" annotation(Dialog(group = "Texts"));
        parameter String ProductInstanceUri = "" "Its URI" annotation(Dialog(group = "Texts"));
        parameter String SerialNumber = "" "Its serial number" annotation(Dialog(group = "Texts"));
        parameter String SoftwareRevision = "" "Its software's revision" annotation(Dialog(group = "Texts"));
        parameter Integer Revision = 0 "RevisionCounter: its parameters' revision";
        input Integer Health = 255 "Its worst quality code, as the PEA's logic aggregates it (255: good)";
        output Integer DeviceHealth = Health "The PEA's worst quality code";
        output Integer RevisionCounter = Revision "Its parameters' revision";
      equation
        annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-90, 54}, {90, 26}}, textString = "PEA INFO", textColor = {63, 63, 70}), Text(extent = {{-94, 20}, {94, -20}}, textString = "", textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
      end PeaInformationLabel;
    end MTP;
  end Automation;

  package Handling "A station's moving parts in 3D, as the PLC sees them: belt conveyor, pneumatic cylinder, swivel drive, parallel gripper, servo linear axis, rotary indexing table; for material flow a workpiece source, a sink, a light barrier, a processing station and a filler, a star wheel and a guide rail, a proximity sensor, an inspection camera and an RFID head, a gripper that carries workpieces and sets one on another (a cap on a bottle), a fixture of one's own shape (an STL file: a CAD part), a frame's aluminium slot profiles, workpiece classes (a bottle, a cap) (the workpieces rigid bodies, run beside the model; the machines' moving parts, a cylinder's rod, a table's plate, an axis's carriage, a swivel's arm, move them where the model has them). Kinematic, on Modelica.Mechanics.MultiBody: placed by their frames (world, FixedTranslation, FixedRotation; z up, a station's world n = {0, 0, -1}); their looks OpenSCAD files of the library (Resources/Handling), made with their parameters"
    model Conveyor "Belt conveyor: Run 1 moves its belt along frame_a's x at Speed (its motor's contactor). frame_a at the belt's start, on the floor, z up; its belt's top Height above it. Travel: how far its belt has moved, for what rides on it"
      parameter Real Length(unit = "mm") = 1000 "Length";
      parameter Real Width(unit = "mm") = 100 "Belt width";
      parameter Real Height(unit = "mm") = 300 "The belt's top above frame_a";
      parameter Real Speed(unit = "mm/s") = 100 "Belt speed";
      parameter Real RollerRadius(unit = "mm") = 20 "Its rollers' radius, at its start and its end (its look; with BeltClearance and BeltThickness its ends' radius to the workpieces: a workpiece comes onto the belt up a curve, goes off it down one)";
      parameter Real BeltThickness(unit = "mm") = 1 "Its belt's thickness round them (its look, and its ends' radius)";
      parameter Real BeltClearance(unit = "mm") = 0 "Between its rollers and its belt (its look, and its ends' radius; less than 0: the belt drawn into them)";
      parameter Real RollerDrop(unit = "mm") = 0 "A second roller at each end, so far below the first, the belt's lower run round it (its look; 0: one roller at each end)";
      parameter Real RollerSetback(unit = "mm") = 0 "That second roller so far in from the first, along x (its look)";
      parameter Integer Frame = 1 "Its frame (its look): 1 two side profiles on legs beside the belt, its motor at the start; 2 a slot profile 40 x 40 under the belt's upper run, its top 9.8 mm under the upper rollers' axes, at each end two side plates 3 mm thick, a block between them, a countersunk screw and two socket head screws M4 through each plate, drawn for rollers d 20, 21 mm apart, the lower 3 mm in";
      parameter Real DriveAt(unit = "mm") = 0 "Frame 2: its drive's middle along x, a gearbox under the profile on a plate at its side screwed to it by two M8, its motor beside it (its look; 0: none)";
      parameter Integer DriveSide = 1 "Frame 2: its motor on the side +y, towards the start (1), or turned half round (-1) (its look)";
      parameter Real MotorOffset[2](each unit = "mm") = {0, 0} "Frame 2: its motor and its flange moved so from their place, along x and up (its look)";
      parameter Boolean BracketStart = false "Frame 2: a holder of sheet over the belt's end at its start, an M3 through it into each plate (its look)";
      parameter Boolean BracketEnd = false "Frame 2: the same at its end (its look)";
      parameter Modelica.Mechanics.MultiBody.Types.Color BeltColor = {38, 38, 38} "Its belt's colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color ProfileColor = {192, 192, 192} "Its profiles' colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color PartColor = {105, 105, 105} "Its rollers', end plates', blocks' and screws' colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color DriveColor = {70, 130, 180} "Its drive's colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color BracketColor = {203, 203, 203} "Its end holders' colour";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
      Interfaces.BooleanInput Run "1: runs (its motor's contactor)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The belt's start, on the floor; z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real Travel(unit = "mm", start = 0) "How far its belt has moved";
      parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
    equation
      der(Travel) = if Run then Speed else 0;
      // (a look, as Visualizers.FixedShape: no force, no torque)
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-80, 20}, {-40, -20}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{40, 20}, {80, -20}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-60, 20}, {60, 20}}, color = {63, 63, 70}), Line(points = {{-60, -20}, {60, -20}}, color = {63, 63, 70}), Polygon(points = {{-30, 42}, {20, 42}, {20, 50}, {40, 36}, {20, 22}, {20, 30}, {-30, 30}, {-30, 42}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Run then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name"), Text(extent = {{-100, -65}, {100, -95}}, textString = DynamicSelect("", if ShowState then (if Run then "Run" else "Stop") else ""), textColor = {63, 63, 70})}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Conveyor.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Conveyor;

    type WiringDuctSize = enumeration(W40x40 "40 wide, 40 high with its lid", W40x60 "40 wide, 60 high with its lid") "A slotted wiring duct's size (mm)";

    type CylinderLook = enumeration(Standard "A housing Bore + 14 mm square, its rod", Slide "A rodless linear drive: a profile 45 x 45, its slide 105 long on top", Compact "A compact cylinder: its body Bore + 18 mm square with T-slots, Length long, its rod out 6 mm at Travel 0", RotaryLinear "Only the rod of a rotary-linear unit, d 12, 278 long, its end 20 mm out at Travel 0: its housing the Swivel's Look RotaryLinear") "How a Cylinder looks";

    type SwivelLook = enumeration(Standard "A column, its drive at the top, an arm", RotaryLinear "A rotary-linear unit's housing 69 x 69 x 193 up from frame_a, its fixing plate, its stroke's magnetic switches, its turn's inductive sensors and the flag they sense") "How a Swivel looks";

    type GripperLook = enumeration(Standard "A box for its body, a slide and a finger for each jaw", Parallel "A parallel gripper: its body behind frame_a, its centring sleeves, each jaw's slide and finger") "How a Gripper looks";

    type RfidLook = enumeration(Box "A box 24 x 40 x 40 behind its face", M18 "A cylindrical head M18 x 1, 63.5 long behind its face, two hex nuts on it, its plug M8 at its back") "How an Rfid head looks";

    type ProximityLook = enumeration(Cylinder "A cylinder 18 mm across, 60 long", LaserOnPost "A laser sensor 4 mm across, 17 long, through the top of a post 12 mm across", Reflex "A diffuse reflective sensor in a housing 20 x 31.3 x 11 mm, its window side at the face") "How a Proximity sensor looks";

    type ProfileSection = enumeration(S20x20 "20 x 20, slots 5", S40x20 "40 x 20, slots 8", S40x40 "40 x 40, slots 8", S50x50 "50 x 50, slots 10", S80x40 "80 x 40, slots 8", S160x16 "160 x 16, slots 8") "An aluminium slot profile's section (mm): its first number across, its second up";

    type Distribution = enumeration(Fixed "Always the mean", Exponential "Exponential with the mean (arrivals: a Poisson process)", Uniform "Uniform within the mean +- Spread") "How a time of the material flow is drawn: a WorkpieceSource's arrivals, a Station's processing (a run's seed, --seed, draws them)";

    type WorkpieceShape = enumeration(Box "A box: Length along x, Width across, Height up", Cylinder "A cylinder standing: Diameter, Height") "What a workpiece class is to the material flow's physics: its look may be any";

    type WorkpieceMaterial = enumeration(Plastic "Plastic: a cube, a class without a Material", Glass "Glass", Metal "Metal: what an inductive Proximity sensor sees") "What a workpiece is made of";

    type FixtureCollision = enumeration(Mesh "Its triangles as they are: exact, slow where a workpiece has many of them near it", Hulls "Each of its parts (triangles joined at their corners) its convex hull: fastest, a part hollow towards the workpieces filled; for what they do not come near", Convex "In convex pieces: each of its parts (triangles joined at their corners) its convex hull where it is convex, any other cut into prisms between the heights where its outline changes: fast, exact where its faces stand or lie, within 0.2 mm on a slope") "What a Fixture's file is to the material flow's physics";

    type SensingPrinciple = enumeration(Optical "A diffuse light sensor: anything within its range", Ultrasonic "An ultrasonic sensor: anything, its Distance as a level or a gap", Inductive "An inductive sensor: metal workpieces only", Capacitive "A capacitive sensor: anything") "How a Proximity sensor senses";

    model Bottle "Workpiece class for material flow, not placed: a WorkpieceSource lets bottles of it go (its Workpiece the name Fabelica.Handling.Bottle); a cylinder of Diameter and Height standing, its heel rounded by EdgeRadius, its Mass empty, holding Volume ml, sliding with its Friction (a class without one: 0.8, a cube's). A Filler fills it, a LightBarrier's Content tells what it holds; its look a glass with its content, shown as full as it is: a body up to BodyHeight, a shoulder ShoulderHeight high, a neck of NeckDiameter (to the physics as wide as the body, which only a cap set on it comes near). A class of one's own: a model with these parameters and a look (shape3d) of parts glass and content, its bottom's middle at the look's origin, z up"
      parameter WorkpieceShape Shape = WorkpieceShape.Cylinder "Its shape to the physics: a cylinder standing";
      parameter Real Diameter(unit = "mm") = 60 "Diameter";
      parameter Real Height(unit = "mm") = 150 "Height";
      parameter Real Mass(unit = "kg") = 0.15 "Its mass, empty";
      parameter Real Volume(unit = "ml") = 250 "What it holds";
      parameter WorkpieceMaterial Material = WorkpieceMaterial.Glass "What it is made of: an inductive Proximity sensor does not see glass";
      parameter Real Friction = 0.3 "Its friction (as glass on steel, on a plastic belt): on what it meets the lower of the two counts; a tall one on a belt of more than its radius over its centre of mass's height tips";
      parameter Real EdgeRadius(unit = "mm") = 4 "Its heel's rounding to the physics, as a glass bottle's: it rides up onto a belt 1 mm thick on the plate it stands on, as a real one does; a class without one: 1 mm, as a cube's";
      parameter Real BodyHeight(unit = "mm") = 102 "Its body, Diameter across, up to here (its look)";
      parameter Real ShoulderHeight(unit = "mm") = 30 "Its shoulder from there up to its neck (its look)";
      parameter Real NeckDiameter(unit = "mm") = 24 "Its neck's diameter, up to Height (its look)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-16, 40}, {16, -40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-16, 0}, {16, -40}}, lineColor = {63, 63, 70}, fillColor = {37, 99, 235}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-6, 52}, {6, 40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Bottle.scad", parts = {Part(name = "glass", frame = "", opacity = 0.35, visible = Show3D), Part(name = "content", frame = "", visible = Show3D)}, up = {0, 0, 1})));
    end Bottle;

    model Fab21Bottle "Workpiece class for material flow, not placed: the glass bottle of the Fab21 model factory's bottling station (B1), as its CAD data has it, 42.1 mm across, 76.6 mm high, holding 70 ml; a WorkpieceSource lets bottles of it go (its Workpiece the name Fabelica.Handling.Fab21Bottle); a cylinder of Diameter and Height standing, its heel rounded by EdgeRadius, its Mass empty, holding Volume ml, sliding with its Friction (a class without one: 0.8, a cube's). A Filler fills it, a LightBarrier's Content tells what it holds; its look a glass with its content, shown as full as it is: a body up to BodyHeight, a shoulder ShoulderHeight high, a neck of NeckDiameter (to the physics as wide as the body, which only a cap set on it comes near). A class of one's own: a model with these parameters and a look (shape3d) of parts glass and content, its bottom's middle at the look's origin, z up"
      parameter WorkpieceShape Shape = WorkpieceShape.Cylinder "Its shape to the physics: a cylinder standing";
      parameter Real Diameter(unit = "mm") = 42.1 "Diameter";
      parameter Real Height(unit = "mm") = 76.6 "Height";
      parameter Real Mass(unit = "kg") = 0.044 "Its mass, empty: 17.5 cm3 of glass";
      parameter Real Volume(unit = "ml") = 70 "What it holds";
      parameter WorkpieceMaterial Material = WorkpieceMaterial.Glass "What it is made of: an inductive Proximity sensor does not see glass";
      parameter Real Friction = 0.6 "Its friction (glass on a belt's rubber): on what it meets the lower of the two counts (a dead plate's, a guide's)";
      parameter Real EdgeRadius(unit = "mm") = 4 "Its heel's rounding to the physics, as a glass bottle's: it rides up onto a belt 1 mm thick on the plate it stands on, as a real one does; a class without one: 1 mm, as a cube's";
      parameter Real BodyHeight(unit = "mm") = 56 "Its body, Diameter across, up to here (its look)";
      parameter Real ShoulderHeight(unit = "mm") = 4 "Its shoulder from there up to its neck (its look)";
      parameter Real NeckDiameter(unit = "mm") = 35.2 "Its neck's diameter, up to Height (its look)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-16, 40}, {16, -40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-16, 0}, {16, -40}}, lineColor = {63, 63, 70}, fillColor = {37, 99, 235}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-6, 52}, {6, 40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Bottle.scad", parts = {Part(name = "glass", frame = "", opacity = 0.35, visible = Show3D), Part(name = "content", frame = "", visible = Show3D)}, up = {0, 0, 1})));
    end Fab21Bottle;

    model Cap "Workpiece class for material flow, not placed: a screw cap, a cylinder of Diameter and Height standing; a WorkpieceSource lets caps go (its Workpiece the name Fabelica.Handling.Cap), into a magazine. A Gripper carries one and sets it down on a bottle: let go on another workpiece's top, its middle over that one's axis, it joins it, the two ride as one and the lower one is closed (a Camera's Closed)"
      parameter WorkpieceShape Shape = WorkpieceShape.Cylinder "Its shape to the physics: a cylinder standing";
      parameter Real Diameter(unit = "mm") = 30 "Diameter";
      parameter Real Height(unit = "mm") = 15 "Height";
      parameter Real Mass(unit = "kg") = 0.01 "Its mass";
      parameter WorkpieceMaterial Material = WorkpieceMaterial.Plastic "What it is made of";
      parameter Real Friction = 0.4 "Its friction (plastic)";
      parameter Real EdgeRadius(unit = "mm") = 1 "Its edges' rounding to the physics";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-30, 20}, {30, -20}}, lineColor = {63, 63, 70}, fillColor = {220, 38, 38}, fillPattern = FillPattern.Solid), Line(points = {{-18, 20}, {-18, -20}}, color = {63, 63, 70}), Line(points = {{-6, 20}, {-6, -20}}, color = {63, 63, 70}), Line(points = {{6, 20}, {6, -20}}, color = {63, 63, 70}), Line(points = {{18, 20}, {18, -20}}, color = {63, 63, 70}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Cap.scad", parts = {Part(name = "cap", frame = "", visible = Show3D)}, up = {0, 0, 1})));
    end Cap;

    model WorkpieceSource "Workpiece source for material flow: lets go a cube of Size and Mass at frame_a, its bottom there, or a workpiece of the class Workpiece names (Fabelica.Handling.Bottle, or one of the folder's: its shape, size, mass and look), every Period s from the start (Period 0: at each rising edge of Release), or at random as Arrivals says (exponential with the mean Period, uniform within Period +- Spread; a run's seed, --seed, makes them), of kind 1 or 2 (Share2), as a magazine: one asked while the last still lies there waits until its place is free; Count: how many so far. The workpieces are rigid bodies (Rapier, run beside the model): Conveyors carry them, LightBarriers see them, Stations process them, a Cylinder's Plate pushes them, a WorkpieceSink takes them away (parts at the diagram's top level, as SPICE and MCU blocks). Release is read at each of the run's steps: a pulse shorter than the Interval may be missed. frame_a above a belt, z up"
      parameter Real Size(unit = "mm") = 50 "The cube's edge";
      parameter Real Mass(unit = "kg") = 0.2 "Its mass";
      parameter Real Period(unit = "s") = 2 "Every so many seconds from the start (the mean where Arrivals is random); 0: at Release only";
      parameter Distribution Arrivals = Distribution.Fixed "Fixed, or at random: exponential, uniform";
      parameter Real Spread(unit = "s") = 0.5 "Uniform arrivals: within Period +- Spread";
      parameter Real Share2 = 0 "The share of workpieces of kind 2, 0 to 1, drawn for each (the others kind 1): a LightBarrier's Kind says which, the 3D view shows them blue";
      parameter String Workpiece = "" "The class of the workpieces it lets go (Fabelica.Handling.Bottle, one of the folder's): its shape, size, mass and look; empty: a cube of Size and Mass";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
      Interfaces.BooleanInput Release "1: lets one go (its rising edge), where Period is 0" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealOutput Count "How many it let go" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Where it lets go: the workpiece's bottom, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real FlowCount = 0 "How many it let go (the run sets it)";
    equation
      Count = FlowCount;
      // (a look, as Visualizers.FixedShape: no force, no torque)
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-30, 40}, {30, -20}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-30, -20}, {30, -20}}, color = {63, 63, 70}), Text(extent = {{-80, -26}, {80, -50}}, textString = DynamicSelect("", String(Count, format = ".0f")), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/WorkpieceSource.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end WorkpieceSource;

    model WorkpieceSink "Workpiece sink for material flow: takes away each workpiece that comes into its box, as a bin at a belt's end: Length along frame_a's x, Width across, Height up from frame_a (frame_a at the middle of its bottom); Count: how many. See WorkpieceSource"
      parameter Real Length(unit = "mm") = 300 "Its box along x";
      parameter Real Width(unit = "mm") = 300 "Its box across";
      parameter Real Height(unit = "mm") = 200 "Its box up from frame_a";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
      Interfaces.RealOutput Count "How many it took away" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The middle of its bottom, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real FlowCount = 0 "How many it took away (the run sets it)";
    equation
      Count = FlowCount;
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-40, 30}, {-30, -20}}, color = {63, 63, 70}), Line(points = {{-30, -20}, {30, -20}}, color = {63, 63, 70}), Line(points = {{30, -20}, {40, 30}}, color = {63, 63, 70}), Text(extent = {{-80, -26}, {80, -50}}, textString = DynamicSelect("", String(Count, format = ".0f")), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/WorkpieceSink.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end WorkpieceSink;

    model LightBarrier "Light barrier for material flow, through-beam: its beam along frame_a's y, Width long, frame_a at its middle (above a belt, at a workpiece's height, z up); Blocked while a workpiece is in the beam, as its receiver's output; over a run's step where one was in it at any time of the step, a pass shorter than the Interval too; Kind: that workpiece's kind (a sensor that tells them apart: colour, RFID), Content: what it holds (a fill level sensor). See WorkpieceSource"
      parameter Real Width(unit = "mm") = 200 "The beam's length, from emitter to receiver";
      Interfaces.BooleanOutput Blocked "1: a workpiece in the beam" annotation(Placement(transformation(extent = {{100, 10}, {120, 30}})));
      Interfaces.IntegerOutput Kind "The kind of the workpiece in the beam, 1 or 2 (WorkpieceSource.Share2); 0: none" annotation(Placement(transformation(extent = {{100, -30}, {120, -10}})));
      Interfaces.RealOutput Content(unit = "ml") "What the workpiece in the beam holds (a Filler's), in ml; 0: none" annotation(Placement(transformation(extent = {{100, -60}, {120, -40}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The beam's middle; the beam along y, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real FlowBlocked = 0 "1 while a workpiece is in the beam (the run sets it)";
      Real FlowKind = 0 "The kind of the workpiece in the beam (the run sets it)";
      Real FlowContent = 0 "What the workpiece in the beam holds, ml (the run sets it)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      Blocked = FlowBlocked > 0.5;
      Kind = if FlowKind > 1.5 then 2 elseif FlowKind > 0.5 then 1 else 0;
      Content = FlowContent;
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, 30}, {-50, -30}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{50, 30}, {70, -30}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-50, 0}, {50, 0}}, color = {220, 38, 38}), Ellipse(extent = {{52, 8}, {68, -8}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Blocked then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/LightBarrier.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end LightBarrier;

    model Station "Processing station for material flow, on a belt: the workpiece whose middle reaches frame_a is held there (clamped: those behind it wait on the running belt, a queue) for its processing time, ProcessTime as Times draws it (fixed, exponential with that mean, uniform within ProcessTime +- Spread), then let go; one it let go is not taken again. Failures: after an operating time drawn exponential with the mean MTBF (0: none) it is down for one drawn with the mean MTTR, its processing paused. Busy while it processes, Down while it is down, Count: how many it finished. A run's statistics give its shares of the time busy, blocked (the workpiece it let go held up by those ahead), starved (nothing to do) and down. frame_a at the place's middle on the belt's top, x along the belt, z up. See WorkpieceSource"
      parameter Real ProcessTime(unit = "s") = 1 "Its processing time (the mean where Times is random)";
      parameter Distribution Times = Distribution.Fixed "Fixed, or at random: exponential, uniform";
      parameter Real Spread(unit = "s") = 0.2 "Uniform times: within ProcessTime +- Spread";
      parameter Real MTBF(unit = "s") = 0 "Mean operating time between failures; 0: it never fails";
      parameter Real MTTR(unit = "s") = 30 "Mean time to repair";
      parameter Real Length(unit = "mm") = 120 "Its place along the belt (its look)";
      parameter Real Width(unit = "mm") = 200 "Its frame across the belt (its look)";
      parameter Real Clearance(unit = "mm") = 200 "Free height under its tool, above the belt: a workpiece taller than it hits the tool";
      Interfaces.BooleanOutput Busy "1: processing" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
      Interfaces.BooleanOutput Down "1: failed, being repaired" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Interfaces.RealOutput Count "How many it finished" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The place's middle on the belt's top; x along the belt, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real FlowBusy = 0 "1 while it processes (the run sets it)";
      Real FlowDown = 0 "1 while it is down (the run sets it)";
      Real FlowCount = 0 "How many it finished (the run sets it)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      Busy = FlowBusy > 0.5;
      Down = FlowDown > 0.5;
      Count = FlowCount;
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, 40}, {60, -20}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Busy then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-80, -20}, {80, -20}}, color = {63, 63, 70}), Text(extent = {{-80, -26}, {80, -50}}, textString = DynamicSelect("", String(Count, format = ".0f")), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Station.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Station;

    model Filler "Filling station for material flow, on a belt: the workpiece whose middle reaches frame_a is held there (as a Station's: those behind it wait) while the model fills it, Fill ml/s flowing into it (a valve's, a dosing piston's flow, of the model's own process); a rising edge of Release lets it go. Holding while it holds one, Content: what that one holds (ml), Kind: its kind, Count: how many it let go. What is more than the workpiece's Volume spills (the run's statistics say how much); one of no Volume (a cube) holds all it gets. frame_a at the place's middle on the belt's top, x along the belt, z up. See WorkpieceSource"
      parameter Real Length(unit = "mm") = 120 "Its place along the belt (its look)";
      parameter Real Width(unit = "mm") = 200 "Its frame across the belt (its look)";
      parameter Boolean Hold = true "true: it holds the workpiece while it fills it (on a belt); false: it fills the one standing under it, which something else holds there (a star wheel's pocket, a stopper), and Release does nothing";
      Interfaces.RealInput Fill(unit = "ml/s") "What flows into the workpiece it holds, ml/s" annotation(Placement(transformation(extent = {{-120, 20}, {-100, 40}})));
      Interfaces.BooleanInput Release "1: lets the workpiece go (its rising edge)" annotation(Placement(transformation(extent = {{-120, -40}, {-100, -20}})));
      Interfaces.BooleanOutput Holding "1: it holds a workpiece" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Interfaces.RealOutput Content(unit = "ml") "What the workpiece it holds holds, ml" annotation(Placement(transformation(extent = {{100, 0}, {120, 20}})));
      Interfaces.IntegerOutput Kind "The kind of the workpiece it holds, 1 or 2; 0: none" annotation(Placement(transformation(extent = {{100, -30}, {120, -10}})));
      Interfaces.RealOutput Count "How many it let go" annotation(Placement(transformation(extent = {{100, -60}, {120, -40}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The place's middle on the belt's top; x along the belt, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real FlowHolding = 0 "1 while it holds one (the run sets it)";
      Real FlowContent = 0 "What that one holds, ml (the run sets it)";
      Real FlowKind = 0 "Its kind (the run sets it)";
      Real FlowCount = 0 "How many it let go (the run sets it)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      Holding = FlowHolding > 0.5;
      Content = FlowContent;
      Kind = if FlowKind > 1.5 then 2 elseif FlowKind > 0.5 then 1 else 0;
      Count = FlowCount;
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-20, 50}, {20, 10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Holding then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{0, 10}, {0, -10}}, color = {63, 63, 70}), Line(points = {{-80, -20}, {80, -20}}, color = {63, 63, 70}), Text(extent = {{-80, -26}, {-1.4, -50}}, textString = DynamicSelect("", String(Content, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.4, -26}, {80, -50}}, textString = DynamicSelect("", "ml"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Filler.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Filler;

    model Proximity "Proximity sensor for material flow, diffuse: it looks along frame_a's x from frame_a, its face, up to Range. Present while it sees something there, Distance how far it is (Range where nothing). Principle Optical, Ultrasonic or Capacitive: it sees anything solid, a workpiece, a belt, a machine part, so aim it where only the workpieces come within Range; Inductive: metal workpieces only (their class's Material). As a barrier's, Present over a run's step where it saw something at any time of the step, Distance the last it saw in the step (Range where it saw nothing). frame_a at its face, x its axis, on a frame that does not move: its beam stays where the run starts it; its face clear of other parts (inside one it sees that one, at 0)"
      parameter Real Range(unit = "mm") = 100 "How far it sees";
      parameter SensingPrinciple Principle = SensingPrinciple.Optical "Optical, Ultrasonic, Capacitive: anything; Inductive: metal workpieces only";
      parameter ProximityLook Look = ProximityLook.Cylinder "How it looks: a cylinder 18 mm across; a laser sensor 4 mm across through the top of a post, its axis 12.9 mm behind the face, the post down along -z; or a diffuse reflective sensor, its window side at the face, z its top";
      parameter Real PostLength(unit = "mm") = 40 "LaserOnPost: its post's length, its top 5 mm above the sensor's axis";
      parameter Boolean Clamp = false "LaserOnPost: the clamp that holds the post (a block 28 x 16 x 12 mm slit to its bore, a screw across the slit)";
      parameter Real ClampAt(unit = "mm") = 0 "LaserOnPost: the clamp's underside above the post's foot";
      parameter Real ClampTurn(unit = "deg") = 0 "LaserOnPost: the clamp turned so about the post (z) from where its slit points along -y";
      parameter Boolean ClampFlip = false "LaserOnPost: the clamp upside down";
      parameter Boolean Bracket = false "Reflex: the angle of sheet it sits on, its leg down";
      Interfaces.BooleanOutput Present "1: it sees something within Range" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
      Interfaces.RealOutput Distance(unit = "mm") "How far what it sees is; Range where nothing" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its face; x its axis" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real FlowPresent = 0 "1 while it sees something (the run sets it)";
      Real FlowDistance = 0 "How far, mm (the run sets it)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      Present = FlowPresent > 0.5;
      Distance = if FlowPresent > 0.5 then FlowDistance else Range;
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, 20}, {10, -20}}, lineColor = {63, 63, 70}, fillColor = {232, 232, 232}, fillPattern = FillPattern.Solid), Rectangle(extent = {{10, 14}, {24, -14}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Present then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{30, 0}, {80, 0}}, color = {220, 38, 38}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Proximity.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Proximity;

    model Camera "Inspection camera for material flow: it checks the workpiece in its field, a box Length along frame_a's x, Width across, Height up from frame_a (frame_a at the place's middle on the belt's top or a table's, as a Station's). Present while one is in it, Kind its kind (1, 2: WorkpieceSource.Share2, a bad one; 2 too where a part set on it is), Content what it holds (ml, a Filler's): its fill level, Closed whether a part, a cap, is set on it. As a barrier's, over a run's step where one was in it at any time of the step. Its look the camera above the field. frame_a on a frame that does not move: its field stays where the run starts it"
      parameter Real Length(unit = "mm") = 80 "Its field along x";
      parameter Real Width(unit = "mm") = 80 "Its field across";
      parameter Real Height(unit = "mm") = 200 "Its field up from frame_a";
      Interfaces.BooleanOutput Present "1: a workpiece in its field" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Interfaces.IntegerOutput Kind "The kind of the workpiece in its field, 1 or 2, 2 where a part set on it is of kind 2; 0: none" annotation(Placement(transformation(extent = {{100, 0}, {120, 20}})));
      Interfaces.RealOutput Content(unit = "ml") "What the workpiece in its field holds, ml" annotation(Placement(transformation(extent = {{100, -30}, {120, -10}})));
      Interfaces.BooleanOutput Closed "1: a part (a cap) is set on it" annotation(Placement(transformation(extent = {{100, -60}, {120, -40}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its field's middle at its bottom; x along the way, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real FlowPresent = 0 "1 while one is in its field (the run sets it)";
      Real FlowKind = 0 "Its kind (the run sets it)";
      Real FlowContent = 0 "What it holds, ml (the run sets it)";
      Real FlowClosed = 0 "1 where a part is set on it (the run sets it)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      Present = FlowPresent > 0.5;
      Kind = if FlowKind > 1.5 then 2 elseif FlowKind > 0.5 then 1 else 0;
      Content = FlowContent;
      Closed = FlowClosed > 0.5;
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-40, 40}, {30, 0}}, lineColor = {63, 63, 70}, fillColor = {232, 232, 232}, fillPattern = FillPattern.Solid), Rectangle(extent = {{30, 30}, {50, 10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Present then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{40, 0}, {10, -40}}, color = {220, 38, 38}), Line(points = {{40, 0}, {70, -40}}, color = {220, 38, 38}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Camera.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Camera;

    model Rfid "RFID read/write head for material flow: every workpiece carries a tag. It reads the one in its field, a box Range long along frame_a's x from frame_a, its face, Range across and up: Present while one is in it, Uid that workpiece's number (its own, from 1), Data what was last written to its tag (0: nothing yet). A rising edge of Write writes Value to the tag in its field. As a barrier's, over a run's step where one was in it at any time of the step; Write is read at each of the run's steps. frame_a at its face, x towards the workpieces, on a frame that does not move: its field stays where the run starts it"
      parameter Real Range(unit = "mm") = 40 "How far it reaches";
      parameter RfidLook Look = RfidLook.Box "How it looks: a box behind its face, or a cylindrical head M18 along -x from its face";
      Interfaces.BooleanInput Write "1: writes Value to the tag in its field (its rising edge)" annotation(Placement(transformation(extent = {{-120, 20}, {-100, 40}})));
      Interfaces.RealInput Value "What Write writes" annotation(Placement(transformation(extent = {{-120, -40}, {-100, -20}})));
      Interfaces.BooleanOutput Present "1: a tag in its field" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Interfaces.RealOutput Uid "The number of the workpiece in its field (from 1); 0: none" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Interfaces.RealOutput Data "What was last written to its tag; 0: nothing, or none in its field" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its face; x towards the workpieces" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real FlowPresent = 0 "1 while a tag is in its field (the run sets it)";
      Real FlowUid = 0 "Its number (the run sets it)";
      Real FlowData = 0 "Its data (the run sets it)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      Present = FlowPresent > 0.5;
      Uid = FlowUid;
      Data = FlowData;
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-50, 40}, {10, -40}}, lineColor = {63, 63, 70}, fillColor = {232, 232, 232}, fillPattern = FillPattern.Solid), Rectangle(extent = {{10, 30}, {20, -30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Present then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{30, 20}, {40, 0}, {30, -20}}, color = {63, 63, 70}), Line(points = {{45, 30}, {60, 0}, {45, -30}}, color = {63, 63, 70}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Rfid.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Rfid;

    model Cylinder "Pneumatic cylinder, double acting, on a 5/2 valve: Extend 1 runs its rod out by Stroke within TExtend, 0 back in within TRetract, each at a steady speed (as its exhaust throttles set it); its end switches. Its axis along frame_a's x: frame_a at its housing's back, frame_b at its rod's end (Look Slide: a rodless linear drive, frame_b on its slide's top, the slide SlideAt from frame_a at Travel 0; Look Compact: a compact cylinder Length long, frame_b at its rod's end). Kinematic: it gets where it is told, whatever its load (the force that takes is its drive's)"
      parameter Real Stroke(unit = "mm") = 100 "Stroke";
      parameter Real Bore(unit = "mm") = 32 "Bore: the piston's diameter";
      parameter Real RodDiameter(unit = "mm") = 12 "Rod diameter";
      parameter Real Plate(unit = "mm") = 0 "A square plate at the rod's end, its edge (0: none): in a material flow the rod's end, with its plate, pushes the workpieces (a pusher, a diverter)";
      parameter Real TExtend(unit = "s") = 0.5 "Time to run out";
      parameter Real TRetract(unit = "s") = 0.5 "Time to run in";
      parameter CylinderLook Look = CylinderLook.Standard "How it looks: a housing and its rod; or a rodless linear drive (Slide), its profile 45 x 45 along x, its slide on its +z side, the slide's leg along +y, frame_b on the slide's top, in its middle; or only a rotary-linear unit's rod (RotaryLinear), frame_b at its end";
      parameter Real Length(unit = "mm") = 400 "Look Slide: its profile's length with its two end caps, 25 each; Look Compact: its body's length";
      parameter Real SlideAt(unit = "mm") = 79.1 "Look Slide: the slide's middle at Travel 0, from frame_a along x (79.1: against its end cap)";
      parameter Real SwitchAt[:](each unit = "mm") = zeros(0) "Look Slide: its magnetic switches, in the slot of its -y face, each so far from frame_a along x (its plug's end towards frame_a)";
      Interfaces.BooleanInput Extend "1: out, 0: in (its valve's coil)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.BooleanOutput IsExtended "End switch: out" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
      Interfaces.BooleanOutput IsRetracted "End switch: in" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its housing's back; its axis along x" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_b frame_b "Its rod's end" annotation(Placement(transformation(extent = {{48, -72}, {72, -48}})));
      Real Travel(unit = "mm", start = 0) "The rod's travel: 0 in, Stroke out";
      Modelica.Mechanics.MultiBody.Parts.Body rod(m = 7850*Modelica.Constants.pi/4*(RodDiameter/1000)^2*(Housing + RodOut)/1000, r_CM = {(Housing + RodOut)/2000, 0, 0}) "Its rod and piston, moving: their mass (steel; the 3D view works it out of its look)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    protected
      parameter Real Housing(unit = "mm") = Stroke + 0.5*Bore + 44 "Housing length";
      parameter Real RodOut(unit = "mm") = 15 "Rod out of the housing, in";
      Modelica.Mechanics.MultiBody.Joints.Prismatic slide(useAxisFlange = true, n = {1, 0, 0}) "The rod's guide";
      Modelica.Mechanics.Translational.Sources.Position drive(exact = false, f_crit = 50) "Holds the rod at Travel";
      Modelica.Mechanics.MultiBody.Parts.FixedTranslation tip(r = if Look == CylinderLook.Slide then {SlideAt/1000, 0, 0.046} elseif Look == CylinderLook.Compact then {(Length + 6)/1000, 0, 0} elseif Look == CylinderLook.RotaryLinear then {0.02, 0, 0} else {(Housing + RodOut)/1000, 0, 0}, animation = false) "To the rod's end (Look Slide: the slide's top)";
    equation
      der(Travel) = if Extend and Travel < Stroke then Stroke/max(TExtend, 0.01) elseif not Extend and Travel > 0 then -Stroke/max(TRetract, 0.01) else 0;
      drive.s_ref = Travel/1000;
      IsExtended = Travel >= Stroke - 0.01;
      IsRetracted = Travel <= 0.01;
      connect(frame_a, slide.frame_a);
      connect(slide.frame_b, rod.frame_a);
      connect(slide.frame_b, tip.frame_a);
      connect(tip.frame_b, frame_b);
      connect(drive.flange, slide.axis);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-80, 30}, {20, -30}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = DynamicSelect({{-74, 30}, {-68, -30}}, {{-74 + 60*min(1, max(0, Travel/max(Stroke, 1e-9))), 30}, {-68 + 60*min(1, max(0, Travel/max(Stroke, 1e-9))), -30}}), lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = DynamicSelect({{-68, 5}, {30, -5}}, {{-68 + 60*min(1, max(0, Travel/max(Stroke, 1e-9))), 5}, {30 + 60*min(1, max(0, Travel/max(Stroke, 1e-9))), -5}}), lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-80, -34}, {-1.3, -56}}, textString = DynamicSelect("", String(Travel, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, -34}, {80, -56}}, textString = DynamicSelect("", "mm"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Cylinder.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D), Part(name = "rod.frame_a", frame = "rod.frame_a", density = 7850, visible = Show3D)}, up = {0, 0, 1})));
    end Cylinder;

    model Swivel "Pneumatic swivel drive on a column: Turn 1 turns its arm by Angle about frame_a's z within TTurn, 0 back; its end switches. frame_a at the column's foot, z up; the arm Height above it, Reach long; frame_b at its end, its x down: the tool's axis (a Cylinder hangs from it as it is). In a material flow the workpieces meet its arm. Kinematic: it gets where it is told, whatever its load (the force that takes is its drive's)"
      parameter Real Angle(unit = "deg") = 180 "Turned by, counterclockwise from above (below 0: clockwise)";
      parameter Real Reach(unit = "mm") = 200 "The arm's length: its axis to frame_b";
      parameter Real Height(unit = "mm") = 400 "The arm above frame_a";
      parameter Real TTurn(unit = "s") = 1 "Time to turn, either way";
      parameter SwivelLook Look = SwivelLook.Standard "How it looks: a column and its arm; or a rotary-linear unit (RotaryLinear) up from frame_a on its axis, with Height and Reach 0 frame_b where its rod (a Cylinder, Look RotaryLinear) comes out";
      Interfaces.BooleanInput Turn "1: turn by Angle, 0: back (its valve's coil)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.BooleanOutput IsTurned "End switch: turned by Angle" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
      Interfaces.BooleanOutput IsHome "End switch: back" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The column's foot; z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_b frame_b "The arm's end, turned with it; its x down" annotation(Placement(transformation(extent = {{48, -72}, {72, -48}})));
      Real Turned(unit = "deg", start = 0) "Its angle: 0 back, Angle turned";
      Modelica.Mechanics.MultiBody.Parts.Body arm(m = 2.4*Reach/1000, r_CM = {Reach/2000, 0, 0.01}) "Its arm: its mass (aluminium; the 3D view works it out of its look)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    protected
      Modelica.Mechanics.MultiBody.Parts.FixedTranslation column(r = {0, 0, Height/1000}, animation = false) "Up to its drive";
      Modelica.Mechanics.MultiBody.Joints.Revolute joint(useAxisFlange = true, n = {0, 0, 1}) "Its drive's shaft";
      Modelica.Mechanics.Rotational.Sources.Position drive(exact = false, f_crit = 50) "Holds the arm at Turned";
      Modelica.Mechanics.MultiBody.Parts.FixedRotation reach(r = {Reach/1000, 0, 0}, n = {0, 1, 0}, angle = 90, animation = false) "Out to the arm's end, turned so that its x points down";
    equation
      der(Turned) = if Turn and Turned*sign(Angle) < abs(Angle) then Angle/max(TTurn, 0.01) elseif not Turn and Turned*sign(Angle) > 0 then -Angle/max(TTurn, 0.01) else 0;
      drive.phi_ref = Turned*Modelica.Constants.pi/180;
      IsTurned = Turned*sign(Angle) >= abs(Angle) - 0.01;
      IsHome = Turned*sign(Angle) <= 0.01;
      connect(frame_a, column.frame_a);
      connect(column.frame_b, joint.frame_a);
      connect(joint.frame_b, arm.frame_a);
      connect(joint.frame_b, reach.frame_a);
      connect(reach.frame_b, frame_b);
      connect(drive.flange, joint.axis);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-50, 30}, {10, -30}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-20, 0}, {70, 0}}, color = {63, 63, 70}, thickness = 0.5), Ellipse(extent = {{62, 8}, {78, -8}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{-38, 36}, {-20, 44}, {0, 36}}, color = {63, 63, 70}), Polygon(points = {{4, 32}, {-8, 34}, {-2, 42}, {4, 32}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{20, 50}, {57.7, 28}}, textString = DynamicSelect("", String(Turned, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{60.3, 50}, {98, 28}}, textString = DynamicSelect("", "deg"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Swivel.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D), Part(name = "arm.frame_a", frame = "arm.frame_a", density = 2700, visible = Show3D)}, up = {0, 0, 1})));
    end Swivel;

    model Gripper "Pneumatic parallel gripper: Close 1 closes its two jaws to Gap within T, 0 opens them, each by Stroke; its end switches. frame_a at its flange, its axis along x: its jaws beyond it, closing along y. Kinematic: it gets where it is told, whatever its load (the force that takes is its drive's). In a material flow its jaws do not push: Close's rising edge takes the workpiece whose middle is between its fingers (40 to 100 mm beyond frame_a along x, within its open jaws across, up and down within half its height or width, 20 mm at least), which then goes where the gripper goes; Close falling lets it go. Let go on another workpiece's top, its middle over that one's axis, it joins it (a cap on a bottle): the two ride as one"
      parameter Real Stroke(unit = "mm") = 10 "Each jaw's travel";
      parameter Real Gap(unit = "mm") = 20 "The jaws' gap, closed";
      parameter Real T(unit = "s") = 0.2 "Time to close, and to open";
      parameter GripperLook Look = GripperLook.Standard "How it looks: a box and its jaws; or a parallel gripper (its body 80 x 48.5 x 42 behind frame_a, the front of its jaws' guides)";
      parameter Boolean Fingers = true "Look Parallel: its fingers, each with two round grooves for a bottle d 42";
      Interfaces.BooleanInput Close "1: close, 0: open (its valve's coil)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.BooleanOutput IsClosed "End switch: closed" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
      Interfaces.BooleanOutput IsOpen "End switch: open" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its flange; its axis along x" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Real Opening(unit = "mm", start = Stroke) "Each jaw's way from closed: 0 closed, Stroke open";
      Modelica.Mechanics.MultiBody.Parts.Body jaw1(m = 0.05, r_CM = {0.06, 0.005, 0}) "Its jaw along +y: its mass";
      Modelica.Mechanics.MultiBody.Parts.Body jaw2(m = 0.05, r_CM = {0.06, -0.005, 0}) "Its jaw along -y: its mass";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
      parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";
    protected
      Modelica.Mechanics.MultiBody.Joints.Prismatic slide1(useAxisFlange = true, n = {0, 1, 0}) "Jaw 1's guide";
      Modelica.Mechanics.MultiBody.Joints.Prismatic slide2(useAxisFlange = true, n = {0, -1, 0}) "Jaw 2's guide";
      Modelica.Mechanics.Translational.Sources.Position drive(exact = false, f_crit = 50) "Holds both jaws at Opening";
    equation
      der(Opening) = if Close and Opening > 0 then -Stroke/max(T, 0.01) elseif not Close and Opening < Stroke then Stroke/max(T, 0.01) else 0;
      drive.s_ref = (Gap/2 + Opening)/1000;
      IsClosed = Opening <= 0.01;
      IsOpen = Opening >= Stroke - 0.01;
      connect(frame_a, slide1.frame_a);
      connect(frame_a, slide2.frame_a);
      connect(slide1.frame_b, jaw1.frame_a);
      connect(slide2.frame_b, jaw2.frame_a);
      connect(drive.flange, slide1.axis);
      connect(drive.flange, slide2.axis);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, 50}, {-10, -50}}, lineColor = {63, 63, 70}, fillColor = {232, 232, 232}, fillPattern = FillPattern.Solid), Rectangle(extent = DynamicSelect({{-10, 45}, {60, 30}}, {{-10, 20 + 25*min(1, max(0, Opening/max(Stroke, 1e-9)))}, {60, 5 + 25*min(1, max(0, Opening/max(Stroke, 1e-9)))}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if IsClosed then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Rectangle(extent = DynamicSelect({{-10, -30}, {60, -45}}, {{-10, -5 - 25*min(1, max(0, Opening/max(Stroke, 1e-9)))}, {60, -20 - 25*min(1, max(0, Opening/max(Stroke, 1e-9)))}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if IsClosed then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name"), Text(extent = {{-100, -65}, {100, -95}}, textString = DynamicSelect("", if ShowState then (if IsClosed then "Closed" else "Open") else ""), textColor = {63, 63, 70})}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Gripper.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D), Part(name = "jaw1.frame_a", frame = "jaw1.frame_a", visible = Show3D), Part(name = "jaw2.frame_a", frame = "jaw2.frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Gripper;

    model LinearAxis "Servo linear axis: its carriage runs along frame_a's x to Target (0 to Stroke) at up to Speed, slowing over its last Speed*TSettle; InPosition once within 0.5 mm. frame_a at the rail's start, z up; frame_b on the carriage's top, Height above frame_a, moving with it: a tool, a Cylinder or another axis mounts there. In a material flow the workpieces meet its carriage and its rail. Kinematic: it gets where it is told, whatever its load (the force that takes is its drive's)"
      parameter Real Stroke(unit = "mm") = 500 "The carriage's travel";
      parameter Real Speed(unit = "mm/s") = 250 "Top speed";
      parameter Real TSettle(unit = "s") = 0.05 "Its approach: over its last Speed*TSettle it slows to its target";
      parameter Real Height(unit = "mm") = 60 "The carriage's top above frame_a";
      Interfaces.RealInput Target(unit = "mm") "Where the carriage goes, 0 to Stroke (its drive's setpoint)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.BooleanOutput InPosition "Within 0.5 mm of Target" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
      Interfaces.RealOutput Position(unit = "mm") "Where the carriage is" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The rail's start; its axis along x, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_b frame_b "The carriage's top, moving with it" annotation(Placement(transformation(extent = {{48, -72}, {72, -48}})));
      Real Travel(unit = "mm", start = 0) "The carriage's way from the rail's start";
      Modelica.Mechanics.MultiBody.Parts.Body carriage(m = 1, r_CM = {0.04, 0, (Height - 10)/1000}) "Its carriage: its mass (aluminium; the 3D view works it out of its look)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    protected
      Modelica.Mechanics.MultiBody.Joints.Prismatic slide(useAxisFlange = true, n = {1, 0, 0}) "Its carriage's guide";
      Modelica.Mechanics.Translational.Sources.Position drive(exact = false, f_crit = 50) "Holds the carriage at Travel";
      Modelica.Mechanics.MultiBody.Parts.FixedTranslation top(r = {0.04, 0, Height/1000}, animation = false) "Up to the carriage's top, its middle";
    equation
      der(Travel) = max(-Speed, min(Speed, (min(Stroke, max(0, Target)) - Travel)/max(TSettle, 0.001)));
      Position = Travel;
      drive.s_ref = Travel/1000;
      InPosition = abs(min(Stroke, max(0, Target)) - Travel) < 0.5;
      connect(frame_a, slide.frame_a);
      connect(slide.frame_b, carriage.frame_a);
      connect(slide.frame_b, top.frame_a);
      connect(top.frame_b, frame_b);
      connect(drive.flange, slide.axis);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-90, -10}, {90, -30}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = DynamicSelect({{-90, 30}, {-50, -10}}, {{-90 + 140*min(1, max(0, Travel/max(Stroke, 1e-9))), 30}, {-50 + 140*min(1, max(0, Travel/max(Stroke, 1e-9))), -10}}), lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if InPosition then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-80, 56}, {-1.3, 34}}, textString = DynamicSelect("", String(Travel, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, 56}, {80, 34}}, textString = DynamicSelect("", "mm"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/LinearAxis.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D), Part(name = "carriage.frame_a", frame = "carriage.frame_a", density = 2700, visible = Show3D)}, up = {0, 0, 1})));
    end LinearAxis;

    model RotaryTable "Servo rotary indexing table: its plate turns about frame_a's z to Target at up to Speed, slowing over its last Speed*TSettle; InPosition once within 0.1 deg. frame_a at its foot, z up; frame_b at the plate's top, Height above, turning with it: a fixture, a StarWheel or a station on the plate mounts there. In a material flow the workpieces ride on its plate. Kinematic: it gets where it is told, whatever its load (the force that takes is its drive's)"
      parameter Real Diameter(unit = "mm") = 300 "The plate's diameter";
      parameter Real Height(unit = "mm") = 120 "The plate's top above frame_a";
      parameter Real Speed(unit = "deg/s") = 90 "Top speed";
      parameter Real TSettle(unit = "s") = 0.05 "Its approach: over its last Speed*TSettle it slows to its target";
      Interfaces.RealInput Target(unit = "deg") "Where the plate turns to, counterclockwise from above (its drive's setpoint)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.BooleanOutput InPosition "Within 0.1 deg of Target" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
      Interfaces.RealOutput Angle(unit = "deg") "Where the plate is turned" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
      Interfaces.BooleanOutput Blocked "A workpiece holds its turn (material flow: a part on its plate, a star wheel, in a workpiece deeper than a tenth of the narrowest workpiece's width): it stands, as its drive at its torque limit, until the part is free" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its foot; z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      Modelica.Mechanics.MultiBody.Interfaces.Frame_b frame_b "The plate's top, turning with it" annotation(Placement(transformation(extent = {{48, -72}, {72, -48}})));
      Real Turned(unit = "deg", start = 0) "The plate's angle";
      Real FlowBlocked = 0 "1 while a part on its plate is held by a workpiece (the run sets it)";
      Modelica.Mechanics.MultiBody.Parts.Body plate(m = 1, r_CM = {0, 0, -0.01}) "Its plate: its mass (aluminium; the 3D view works it out of its look)";
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    protected
      Modelica.Mechanics.MultiBody.Parts.FixedTranslation column(r = {0, 0, Height/1000}, animation = false) "Up to the plate's top";
      Modelica.Mechanics.MultiBody.Joints.Revolute joint(useAxisFlange = true, n = {0, 0, 1}) "Its drive's shaft";
      Modelica.Mechanics.Rotational.Sources.Position drive(exact = false, f_crit = 50) "Holds the plate at Turned";
    equation
      Blocked = FlowBlocked > 0.5;
      der(Turned) = if Blocked then 0 else max(-Speed, min(Speed, (Target - Turned)/max(TSettle, 0.001)));
      Angle = Turned;
      drive.phi_ref = Turned*Modelica.Constants.pi/180;
      InPosition = abs(Target - Turned) < 0.1;
      connect(frame_a, column.frame_a);
      connect(column.frame_b, joint.frame_a);
      connect(joint.frame_b, plate.frame_a);
      connect(joint.frame_b, frame_b);
      connect(drive.flange, joint.axis);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, -20}, {60, -50}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-80, 20}, {80, -10}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if InPosition then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-80, 56}, {-1.3, 34}}, textString = DynamicSelect("", String(Turned, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, 56}, {80, 34}}, textString = DynamicSelect("", "deg"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/RotaryTable.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D), Part(name = "plate.frame_a", frame = "plate.frame_a", density = 2700, visible = Show3D)}, up = {0, 0, 1})));
    end RotaryTable;

    model StarWheel "Star wheel for material flow: Sheets sheets Thickness thick, SheetSpacing apart, up from frame_a, Pockets round them, each a circle of PocketDiameter (a bit more than the workpieces') whose middle lies on the pitch circle Diameter, the first on frame_a's x, its flanks parallel MouthWidth apart from there out to the rim (a U; 0: a round pocket), its mouth's edges rounded by EdgeRadius; its rim OuterDiameter (0: Diameter, the pockets' middles on it); hubs, collars and steps on its axis, each a cylinder of HubDiameters[i] from HubBottoms[i] to HubTops[i]; holes, for its look only: on each circle HoleRadii[i] HoleCounts[i] holes (0: as many as Pockets) of HoleDiameters[i], the first HoleAngles[i] from the first pocket's middle, through the sheet HoleSheets[i] (1 the lowest, 0 all). Its look and what the workpieces meet are one drawing (Resources/Handling/StarWheel.scad): the physics without the holes, its gaps narrower than a third of the narrowest workpiece's width closed. On a RotaryTable's frame_b it carries the workpieces round, a pocket at each 360/Pockets deg; a Guide outside it keeps them in their pockets. frame_a at its middle, at the lowest sheet's underside, z its axis. The workpieces meet it where the model has it; it has no mass"
      parameter Real Diameter(unit = "mm") = 300 "The pitch circle: where the pockets' middles, and the workpieces' in them, lie; its rim too where OuterDiameter is 0";
      parameter Integer Pockets = 12 "Pockets round its rim";
      parameter Real PocketDiameter(unit = "mm") = 64 "A pocket's diameter: a bit more than the workpieces'";
      parameter Real Thickness(unit = "mm") = 20 "Each sheet's thickness, the lowest one up from frame_a";
      parameter Real OuterDiameter(unit = "mm") = 0 "Its rim's diameter; 0: Diameter, the pockets' middles on its rim";
      parameter Real MouthWidth(unit = "mm") = 0 "A pocket's flanks, parallel, this far apart from its middle out to the rim (a U pocket: as PocketDiameter); 0: a round pocket";
      parameter Real EdgeRadius(unit = "mm") = 0 "Its pockets' mouths' edges rounded so: under half its teeth's narrowest width, a tooth narrower comes off at its neck (as OpenSCAD's offset rounds)";
      parameter Integer Sheets = 1 "Sheets one above the other, each Thickness thick";
      parameter Real SheetSpacing(unit = "mm") = 50 "From one sheet's underside to the next one's";
      parameter Real HubDiameters[:] = {0} "Hubs, collars and steps on its axis, each a cylinder of this diameter (mm; 0: none)";
      parameter Real HubBottoms[:] = {0} "Each one's bottom above frame_a (mm; below it less than 0)";
      parameter Real HubTops[:] = {0} "Each one's top above frame_a (mm)";
      parameter Real HoleRadii[:] = {0} "For its look only: a circle of holes at each of these radii (mm; 0: none)";
      parameter Real HoleAngles[:] = {0} "Where each circle's first hole lies, from the first pocket's middle (deg, counterclockwise)";
      parameter Real HoleDiameters[:] = {10} "Each circle's holes' diameter (mm)";
      parameter Integer HoleCounts[:] = {0} "Each circle's holes (0: as many as Pockets)";
      parameter Integer HoleSheets[:] = {0} "The sheet each circle's holes go through (1 the lowest; 0 all)";
      parameter Boolean Mark = true "A mark at its first pocket, to see it turn (its look)";
      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {105, 105, 105} "Its colour";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its middle, at its underside; z its axis" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-50, 50}, {50, -50}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Ellipse(extent = {{38, 12}, {62, -12}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23.4, 47.4}, {47.4, 23.4}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-12, 62}, {12, 38}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-47.4, 47.4}, {-23.4, 23.4}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-62, 12}, {-38, -12}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-47.4, -23.4}, {-23.4, -47.4}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-12, -38}, {12, -62}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{23.4, -23.4}, {47.4, -47.4}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 96}, {150, 66}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/StarWheel.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end StarWheel;

    model Fixture "A machine's part of one's own shape for material flow: an STL file, File (modelica://Package/Resources/x.stl, file:///…), in metres in frame_a's axes, or an OpenSCAD file (x.scad, in mm), is its look and what the workpieces meet, as it is: a star wheel from CAD with its pockets, a curved guide, a chute, a dead plate. Collision Convex: in convex pieces to the physics, which takes a run's time from the triangles a workpiece has near it (a CAD part of thousands, a profile's slots, screws and chamfers): each of its parts (its triangles joined at their corners) its convex hull where it is convex, any other cut into prisms between the heights where its outline changes (a channel, a curve, a star wheel's pockets), exact where its faces stand or lie, within 0.2 mm on a slope; a part whose sections do not close (a surface, no body) its hull. Hulls: each part its hull, fastest, what is hollow filled: for what the workpieces do not come near. An OpenSCAD file's shapes go to the physics as they are, its Collision not theirs: a cube a box, a cylinder a cylinder, an extruded outline prisms of its convex pieces, a difference cut in slabs in its own frame. Its colours a binary STL's own, by face, else Color. On frame_a, moving with it where the model moves its frame (on a RotaryTable's frame_b). It has no mass"
      parameter String File = "" "The STL file (in metres) or OpenSCAD file (in mm): modelica://Package/Resources/x.stl, file:///…";
      parameter Real Friction = 0.3 "Its friction: 0.3 steel, 0.1 a guide of smooth plastic; on what it meets the lower of the two counts";
      parameter FixtureCollision Collision = FixtureCollision.Mesh "What the workpieces meet: its triangles (Mesh), convex pieces of them (Convex, fast), or each part's hull (Hulls, fastest, hollows filled)";
      parameter Modelica.Units.SI.Length Detail = -1 "An OpenSCAD file's: the narrowest gap a workpiece goes into; holes, slots and grooves narrower are closed for the physics (a bolt hole, a profile's groove), its outer faces and wider pockets kept exact, its outlines within a fiftieth of it: far fewer pieces, a faster run. -1: a third of the narrowest workpiece's width; 0: all of it exact";
      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {170, 170, 175} "Its colour, where its file has none of its own (a binary STL may have one by face)";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its file's origin and axes" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
      Modelica.Mechanics.MultiBody.Visualizers.FixedShape look(shapeType = File, length = 0.1, width = 0.1, height = 0.1, color = Color, animation = Show3D) "Its look: its file, as it is";
    equation
      connect(frame_a, look.frame_a);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{-60, -30}, {-60, 30}, {-20, 40}, {0, 10}, {30, 40}, {60, 20}, {50, -30}, {-60, -30}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end Fixture;

    model Guide "Guide rail for material flow: workpieces slide along it. Straight (Radius 0): Length along frame_a's x from frame_a, Thickness across its middle; curved: Angle about frame_a's z from its x on (counterclockwise from above; below 0 clockwise), its inner side at Radius from frame_a, Thickness outside it (round a StarWheel: Radius its rim's plus half a workpiece and a little). From Bottom to Top above frame_a. The workpieces meet it where the model has it (it may move, on a table's frame_b); it has no mass"
      parameter Real Radius(unit = "mm") = 0 "0: straight; else its inner side's radius about frame_a";
      parameter Real Length(unit = "mm") = 300 "A straight one's length";
      parameter Real Angle(unit = "deg") = 90 "A curved one's angle, from frame_a's x";
      parameter Real Thickness(unit = "mm") = 8 "Its thickness";
      parameter Real Bottom(unit = "mm") = 20 "Its underside above frame_a";
      parameter Real Top(unit = "mm") = 60 "Its top above frame_a";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "A straight one's start; a curved one's middle; z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-70, -30}, {-40, 10}, {0, 30}, {40, 30}, {70, 20}}, color = {63, 63, 70}, thickness = 2), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Guide.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Guide;

    model LeadIn "Lead-in for material flow: a nose at a belt's side, standing into the workpieces' way: one the belt brings against it slides along its flank and round its tip, away from that side, into a gap beside it (a star wheel's pocket where the belt runs past the wheel). Its tip at frame_a, pointing along frame_a's x; its base Length long across y, Reach behind the tip, a block Back thick behind that; its sides straight from the block to Shoulder before the base, its flanks from there to the tip, arcs of FlankRadius hollow towards the workpieces (0: straight), the tip rounded by TipRadius, where a flank meets its side by BaseRadius. A nose at each of FingerBottoms[i] to FingerTops[i] above frame_a, the block from BlockBottom to BlockTop. Its look and what the workpieces meet are one drawing (Resources/Handling/LeadIn.scad); smooth, as printed plastic. The workpieces meet it where the model has it; it has no mass"
      parameter Real Length(unit = "mm") = 40 "Its base's length, across frame_a's x";
      parameter Real Reach(unit = "mm") = 25 "How far its tip stands out before its base";
      parameter Real Back(unit = "mm") = 6 "The block behind its base";
      parameter Real TipRadius(unit = "mm") = 2 "Its tip's rounding";
      parameter Real FlankRadius(unit = "mm") = 0 "Its flanks' radius, hollow towards the workpieces; 0: straight";
      parameter Real Shoulder(unit = "mm") = 0 "How far its sides run straight before the base";
      parameter Real BaseRadius(unit = "mm") = 0 "Where a flank meets its side, rounded so (arc flanks)";
      parameter Real FingerBottoms[:] = {10} "Each nose's underside above frame_a (mm)";
      parameter Real FingerTops[:] = {30} "Each nose's top above frame_a (mm)";
      parameter Real BlockBottom(unit = "mm") = 10 "The block's underside above frame_a";
      parameter Real BlockTop(unit = "mm") = 30 "The block's top above frame_a";
      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {48, 135, 227} "Its colour";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its tip; x where it points, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{-60, -35}, {-30, -35}, {40, 0}, {-30, 35}, {-60, 35}}, lineColor = {63, 63, 70}, fillColor = {48, 135, 227}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/LeadIn.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end LeadIn;

    model Channel "Channel for material flow: rails of a slot profile along a belt, ChannelWidth apart between their inner faces, a workpiece's width and a little more: the workpieces ride between them. The left one (+y) from LeftStart LeftLength long, the right one (-y) from RightStart RightLength (one ending sooner, where a wheel or a lead-in takes over); a rail on each side at each of ProfileBottoms above frame_a; each with a cap EndCap thick at its start and its end (CapStart, CapEnd), within its length, its edges rounded by EndCapRadius. The profile: ProfileWidth across, ProfileHeight high, its corners rounded by ProfileRadius; a slot on its outer face, SlotOpening wide between lips SlotLip thick, the hollow behind them SlotWidth high, its bottom SlotDepth in from the face rounded by SlotBottomRadius, its flanks at 45 deg, its corners by SlotRadii (the lips' outer and inner, the hollow's); a groove GrooveWidth wide and GrooveDepth deep along its top. Brackets on the rails' outer face at LeftHolders and RightHolders along it: a plate HolderThickness thick and HolderWidth wide, from the highest rail's top HolderLength down, slotted holes of HolderHole, HolderSlot long, at HolderSlots below its top; at its bottom a foot HolderFoot high reaching HolderReach in under the belt, a tongue TongueWidth by TongueHeight on it, a bore of HolderHole through them. Its look and what the workpieces meet are one drawing (Resources/Handling/Channel.scad): the physics its rails, as boxes, and their caps, not the slots, the grooves and the brackets, which are only seen. frame_a at the channel's start, on its middle line, at the belt's top; x along it, z up. It has no mass"
      parameter Real Length(unit = "mm") = 600 "Its length, the rails' where they are not given";
      parameter Real ChannelWidth(unit = "mm") = 64 "Between the rails' inner faces: a workpiece's width and 2 to 4 mm";
      parameter Real LeftStart(unit = "mm") = 0 "Where the left rail (+y) starts, along x from frame_a";
      parameter Real LeftLength(unit = "mm") = Length "The left rail's length, its caps in it";
      parameter Real RightStart(unit = "mm") = 0 "Where the right rail (-y) starts";
      parameter Real RightLength(unit = "mm") = Length "The right rail's length";
      parameter Real ProfileBottoms[:] = {10} "A rail on each side at each of these heights, its underside above frame_a (mm)";
      parameter Real ProfileWidth(unit = "mm") = 8.5 "The profile across";
      parameter Real ProfileHeight(unit = "mm") = 16 "The profile's height";
      parameter Real ProfileRadius(unit = "mm") = 1 "Its corners rounded so";
      parameter Real SlotOpening(unit = "mm") = 5 "Its slot's opening on its outer face; 0: none";
      parameter Real SlotLip(unit = "mm") = 1.8 "The lips' thickness";
      parameter Real SlotWidth(unit = "mm") = 11.5 "The hollow behind them, its height";
      parameter Real SlotDepth(unit = "mm") = 6.35 "Its bottom, in from the face";
      parameter Real SlotBottomRadius(unit = "mm") = 3 "Its bottom rounded so";
      parameter Real SlotRadii[3] = {0.8, 0.3, 0.832} "The lips' outer and inner corners, the hollow's, rounded so (mm)";
      parameter Real GrooveWidth(unit = "mm") = 6.2 "A groove along its top; 0: none";
      parameter Real GrooveDepth(unit = "mm") = 0.5 "Its depth";
      parameter Real EndCap(unit = "mm") = 4 "A cap at each rail's ends, within its length; 0: none";
      parameter Real EndCapRadius(unit = "mm") = 1.5 "Its edges away from the rail rounded so";
      parameter Boolean CapStart = true "Caps at the rails' starts";
      parameter Boolean CapEnd = true "Caps at their ends";
      parameter Real LeftHolders[:] = zeros(0) "Brackets on the left rails, where along x (mm)";
      parameter Real RightHolders[:] = zeros(0) "Brackets on the right rails (mm)";
      parameter Real HolderLength(unit = "mm") = 72 "A bracket's plate, from the highest rail's top down";
      parameter Real HolderThickness(unit = "mm") = 6 "Its thickness";
      parameter Real HolderWidth(unit = "mm") = 15 "Its width, along the rails";
      parameter Real HolderHole(unit = "mm") = 4.4 "Its holes' diameter";
      parameter Real HolderSlot(unit = "mm") = 5 "Its slotted holes' length";
      parameter Real HolderSlots[:] = {5.7, 36} "Its slotted holes, their middles below its top (mm)";
      parameter Real HolderFoot(unit = "mm") = 20 "Its foot's height, at its bottom";
      parameter Real HolderReach(unit = "mm") = 16 "How far it reaches in, under the belt";
      parameter Real TongueWidth(unit = "mm") = 8 "The tongue on its foot, its width";
      parameter Real TongueHeight(unit = "mm") = 5 "Its height";
      parameter Modelica.Mechanics.MultiBody.Types.Color ProfileColor = {192, 192, 192} "Its profiles' colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color CapColor = {38, 38, 38} "Its caps' colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color HolderColor = {128, 128, 128} "Its brackets' colour";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its start, on its middle line, at the belt's top; x along it, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, 30}, {70, 20}}, lineColor = {63, 63, 70}, fillColor = {200, 200, 205}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, -20}, {70, -30}}, lineColor = {63, 63, 70}, fillColor = {200, 200, 205}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, 30}, {-62, 20}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = {{62, 30}, {70, 20}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, -20}, {-62, -30}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Rectangle(extent = {{62, -20}, {70, -30}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Channel.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Channel;

    model GuideRing "Guide ring for material flow: a flat ring of sheet round a star wheel, which keeps the workpieces in its pockets as it turns them on: from InnerRadius, where they touch it, Width out, Thickness thick, its underside Bottom above frame_a; cut straight along frame_a's x at Cut from its axis towards -y (0: all round), open there towards a belt running past (its outer part kept out of the way of the workpieces waiting on it); the corners of its ends rounded, tangent to the cut and its edges, by InnerCornerRadii (its left end's, -x, and its right end's) and OuterCornerRadius. Its look and what the workpieces meet are one drawing (Resources/Handling/GuideRing.scad): the physics its sheet, not its slots (SlotWidth wide on SlotRadius, from SlotStarts[i] to SlotEnds[i]), its holes (HoleDiameter on HoleRadius at HoleAngles) and the pillars under them, which are only seen. frame_a at its middle, on the wheel's axis, at the plate's top; z up. It has no mass"
      parameter Real InnerRadius(unit = "mm") = 172.5 "Its inner edge's radius: the pockets' pitch radius, half a workpiece and 1 to 2 mm";
      parameter Real Width(unit = "mm") = 30 "From its inner edge out";
      parameter Real Thickness(unit = "mm") = 2 "The sheet's thickness";
      parameter Real Bottom(unit = "mm") = 20 "Its underside above frame_a";
      parameter Real Cut(unit = "mm") = 0 "Cut straight along frame_a's x this far from its axis towards -y, open there; 0: all round";
      parameter Real InnerCornerRadii[2] = {4, 4} "Its ends' corners at its inner edge rounded so, its left end's (-x) and its right end's (mm): the one where the workpieces come in larger, a lead-in";
      parameter Real OuterCornerRadius(unit = "mm") = 8 "Those at its outer edge";
      parameter Real SlotRadius(unit = "mm") = 0 "Its slots' middle radius, for its look; 0: none";
      parameter Real SlotWidth(unit = "mm") = 5 "Their width";
      parameter Real SlotStarts[:] = {0} "Where each slot starts (deg from frame_a's x, counterclockwise)";
      parameter Real SlotEnds[:] = {0} "Where each ends (deg)";
      parameter Real HoleRadius(unit = "mm") = 0 "Its holes' radius, for its look; 0: none";
      parameter Real HoleDiameter(unit = "mm") = 6 "Their diameter";
      parameter Real HoleAngles[:] = {0} "Where they are (deg from frame_a's x, counterclockwise)";
      parameter Boolean Pillars = true "A pillar under each hole, for its look";
      parameter Real PillarDiameter(unit = "mm") = 8 "Their diameter";
      parameter Real PillarHeight(unit = "mm") = 0 "Their height up to its underside; 0: from frame_a";
      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {192, 192, 192} "Its sheet's colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color PillarColor = {128, 128, 128} "Its pillars' colour";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its middle, on the wheel's axis, at the plate's top; z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-60, -20}, {-30, 20}, {10, 35}, {50, 30}}, color = {63, 63, 70}, thickness = 2), Line(points = {{-45, -25}, {-20, 8}, {12, 20}, {45, 16}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/GuideRing.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end GuideRing;

    model Plate "Dead plate for material flow: a flat plate the workpieces slide over, where no belt carries them, a star wheel pushes them over it: Length along frame_a's x and Width across, its top's middle at frame_a, Thickness down from there, its corners rounded by CornerRadius; its Friction. Its look and what the workpieces meet are one drawing (Resources/Handling/Plate.scad). It has no mass"
      parameter Real Length(unit = "mm") = 400 "Along frame_a's x";
      parameter Real Width(unit = "mm") = 400 "Across it";
      parameter Real Thickness(unit = "mm") = 10 "Down from its top";
      parameter Real CornerRadius(unit = "mm") = 0 "Its corners rounded so";
      parameter Real Friction = 0.15 "Its friction: 0.15 a smooth steel or plastic plate; on what it meets the lower of the two counts";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its top's middle; z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{-70, -10}, {40, -10}, {70, 15}, {-40, 15}}, lineColor = {63, 63, 70}, fillColor = {215, 215, 220}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Plate.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Plate;

    model Profile "Aluminium slot profile of a frame, its look: Length along frame_a's x from frame_a, its section's middle on that axis, its Section's first number across along y, its second along z; an end cap where CapStart, CapEnd, outside its length. With StartX given a whole frame of them at once: profile i from (StartX[i], StartY[i], StartZ[i]) to (EndX[i], EndY[i], EndZ[i]) in frame_a, of Sections[i], turned Turns[i] about its axis, Caps[i]; with CornerX its corner blocks (20, 40, 80), each at a frame's inner corner, its cap on it; with FastenerKinds its screws, nuts, washers and slot nuts (a frame made from a CAD's, a part for all its profiles: fewer of the run's variables). A machine's frame, a post, a crossbar drawn as they are; no workpiece meets it"
      parameter ProfileSection Section = ProfileSection.S40x40 "Its section (mm): its first number across along y, its second along z";
      parameter Real Length(unit = "mm") = 500 "Along frame_a's x";
      parameter Boolean CapStart = false "An end cap at its start, 4 mm thick: the section's box, its corners r 4 mm, its outer edges rounded r 2.5 mm";
      parameter Boolean CapEnd = false "The same at its end";
      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {217, 214, 219} "Its colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color CapColor = {58, 58, 58} "Its caps' colour";
      parameter Real StartX[:](each unit = "mm") = zeros(0) "A frame: its profiles' starts in frame_a, x (none: the one profile above)";
      parameter Real StartY[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their starts, y";
      parameter Real StartZ[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their starts, z";
      parameter Real EndX[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their ends, x";
      parameter Real EndY[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their ends, y";
      parameter Real EndZ[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their ends, z";
      parameter Integer Sections[size(StartX, 1)] = fill(3, size(StartX, 1)) "Their sections, ProfileSection's by number: 1 20 x 20, 2 40 x 20, 3 40 x 40, 4 50 x 50, 5 80 x 40, 6 160 x 16 (a look takes no array of an enumeration)";
      parameter Real Turns[size(StartX, 1)](each unit = "deg") = zeros(size(StartX, 1)) "Each turned so about its axis from where its section's first number lies level (across it and z; along y where it stands upright)";
      parameter Integer Caps[size(StartX, 1)] = zeros(size(StartX, 1)) "Their end caps: 1 at its start, 2 at its end, 3 both";
      parameter Real CornerX[:](each unit = "mm") = zeros(0) "Its corner blocks (an angle in a frame's inner corner, its legs along the two profiles' faces): where the two faces meet, x in frame_a";
      parameter Real CornerY[size(CornerX, 1)](each unit = "mm") = zeros(size(CornerX, 1)) "Their corners, y";
      parameter Real CornerZ[size(CornerX, 1)](each unit = "mm") = zeros(size(CornerX, 1)) "Their corners, z";
      parameter Real CornerUX[size(CornerX, 1)] = zeros(size(CornerX, 1)) "Their first legs' direction, x";
      parameter Real CornerUY[size(CornerX, 1)] = ones(size(CornerX, 1)) "Their first legs' direction, y";
      parameter Real CornerUZ[size(CornerX, 1)] = zeros(size(CornerX, 1)) "Their first legs' direction, z";
      parameter Real CornerVX[size(CornerX, 1)] = zeros(size(CornerX, 1)) "Their second legs' direction, x";
      parameter Real CornerVY[size(CornerX, 1)] = zeros(size(CornerX, 1)) "Their second legs' direction, y";
      parameter Real CornerVZ[size(CornerX, 1)] = ones(size(CornerX, 1)) "Their second legs' direction, z";
      parameter Integer CornerSizes[size(CornerX, 1)] = fill(40, size(CornerX, 1)) "Their sizes: 20, 40 or 80 (their legs' length, mm)";
      parameter Integer CornerCaps[size(CornerX, 1)] = ones(size(CornerX, 1)) "1: its cap on its diagonal face, in CapColor";
      parameter Integer FastenerKinds[:] = zeros(0) "Its fasteners (their looks): 1 slot nut 5 M4, 2 slot nut 8 M4, 3 slot nut 8 M8, 4 rhombic slot nut M4, 5 hex nut M4 2.2 mm thick, 6 hex nut 7 mm 2.5 thick, 7 hex nut M5, 8 hex nut 19 mm 5 thick, 9 thin hex nut M8 x 1, 10 socket head cap screw M5 x 10, 11 tooth lock washer M4, 12 set screw M5 x 5, 13 set screw M3 x 3, 14 set screw M5 x 50, 15 a ring d 22 x 12, 16 a levelling foot d 45, 50 high (its origin on the floor); each its axis along its z, its seat at its origin (a nut, a washer, a set screw from it along z, a screw's head below it)";
      parameter Real FastenerX[size(FastenerKinds, 1)](each unit = "mm") = zeros(size(FastenerKinds, 1)) "Where each is, x in frame_a";
      parameter Real FastenerY[size(FastenerKinds, 1)](each unit = "mm") = zeros(size(FastenerKinds, 1)) "Where each is, y";
      parameter Real FastenerZ[size(FastenerKinds, 1)](each unit = "mm") = zeros(size(FastenerKinds, 1)) "Where each is, z";
      parameter Real FastenerUX[size(FastenerKinds, 1)] = ones(size(FastenerKinds, 1)) "Its x, x";
      parameter Real FastenerUY[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its x, y";
      parameter Real FastenerUZ[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its x, z";
      parameter Real FastenerVX[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its y, x";
      parameter Real FastenerVY[size(FastenerKinds, 1)] = ones(size(FastenerKinds, 1)) "Its y, y";
      parameter Real FastenerVZ[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its y, z";
      parameter Integer FastenerR[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its colour: red, 0 to 255";
      parameter Integer FastenerG[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Green";
      parameter Integer FastenerB[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Blue";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its start, its section's middle; x along it" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, 12}, {70, -12}}, lineColor = {63, 63, 70}, fillColor = {217, 214, 219}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, 4}, {70, -4}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Profile.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Profile;

    model WiringDuct "Slotted wiring duct of a machine, its look: Length along frame_a's x from frame_a, its base's underside on frame_a's xy plane, its middle on the x axis, open upwards (z); its Size 40 wide and 40 or 60 high with its lid; its fingers every 12.5 mm, slots in its base every 25; its lid on it where Lid. With Kinds given many at once: piece i, Kinds[i] 1 a duct 40 x 40, 2 a duct 40 x 60, 3 a lid, from From[i] to To[i] along (UX[i], UY[i], UZ[i]) from (X[i], Y[i], Z[i]) in frame_a, its open side (a lid's top) towards (VX[i], VY[i], VZ[i]); its fingers where a whole one's are from that point, a duct cut to length (a machine's ducts made from a CAD's, a part for all of them: fewer of the run's variables). Drawn as it is; no workpiece meets it"
      parameter WiringDuctSize Size = WiringDuctSize.W40x40 "Its size (mm): 40 wide, 40 or 60 high with its lid";
      parameter Real Length(unit = "mm") = 500 "Along frame_a's x";
      parameter Boolean Lid = true "Its lid on it";
      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {191, 191, 191} "Its colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color LidColor = {191, 191, 191} "Its lid's colour";
      parameter Integer Kinds[:] = zeros(0) "Many at once: piece i's kind, 1 a duct 40 x 40, 2 a duct 40 x 60, 3 a lid (none: the one duct above)";
      parameter Real X[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "Where its pattern starts (a duct's base's underside, its middle; a lid's underside, its middle), x in frame_a";
      parameter Real Y[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "The same, y";
      parameter Real Z[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "The same, z";
      parameter Real UX[size(Kinds, 1)] = ones(size(Kinds, 1)) "Along it, x";
      parameter Real UY[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Along it, y";
      parameter Real UZ[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Along it, z";
      parameter Real VX[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Its open side (a lid's top), x";
      parameter Real VY[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Its open side, y";
      parameter Real VZ[size(Kinds, 1)] = ones(size(Kinds, 1)) "Its open side, z";
      parameter Real From[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "It from here along it";
      parameter Real To[size(Kinds, 1)](each unit = "mm") = fill(100, size(Kinds, 1)) "To here";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Its start, its base's underside, its middle; x along it, z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-70, 14}, {70, -14}}, lineColor = {63, 63, 70}, fillColor = {191, 191, 191}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-62, 8}, {62, -8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, 14}, {-54, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-46, 14}, {-40, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-32, 14}, {-26, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-18, 14}, {-12, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-4, 14}, {2, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{10, 14}, {16, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{24, 14}, {30, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{38, 14}, {44, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{52, 14}, {58, 8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/WiringDuct.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end WiringDuct;

    model Tank "Plastic tank of a machine, its look: hung by its flange, frame_a at the middle of the flange's top, z up, the tank below it. Its shape a 10 l tank's (its flange 240 x 240, 393 high to its outlet stub's end) scaled to Width x Depth x Height: walls 3 thick drawn in 2 deg, their corners r 25, a bottom sloping at 15 deg to an outlet stub d 40 with a plug in it. Where Lid its lid on half its opening, where Holder the sheet frame it hangs in (two tabs to fasten it by), water Level deep in it. With FittingKinds its fittings (bulkhead connectors, plugs, a screw-in connector, a float level switch), its holder's nuts and its lid's cable ties, each at (FittingX[i], ..) in frame_a, its axis along the cross product of (FittingUX[i], ..) and (FittingVX[i], ..). Drawn as it is, Opacity seen through; no workpiece meets it"
      parameter Real Width(unit = "mm") = 240 "Its flange along x";
      parameter Real Depth(unit = "mm") = 240 "Its flange along y";
      parameter Real Height(unit = "mm") = 393 "From its flange's top down to its outlet stub's end";
      parameter Boolean Lid = true "Its lid on half its opening (towards +x)";
      parameter Boolean Holder = true "The sheet frame it hangs in, under its flange, two tabs up along y";
      parameter Real Level(unit = "mm") = 0 "Water so deep in it (0: none)";
      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {255, 255, 255} "Its colour, its lid's, its plug's";
      parameter Real Opacity = 0.5 "Seen through so: 1 opaque, 0 not seen";
      parameter Modelica.Mechanics.MultiBody.Types.Color HolderColor = {191, 191, 191} "Its holder's colour";
      parameter Modelica.Mechanics.MultiBody.Types.Color WaterColor = {0, 0, 255} "The water's colour";
      parameter Integer FittingKinds[:] = zeros(0) "Its fittings (their looks): 1 bulkhead connector, 2 push-in plug, 3 blanking plug, 4 screw-in connector, 5 hex nut 8 across its flats, 4 thick, 6 cable tie's head, 7 float level switch; each from the end of its axis, along its z (a nut from its face, a tie's head round its middle, a level switch from its flange, its float along +z)";
      parameter Real FittingX[size(FittingKinds, 1)](each unit = "mm") = zeros(size(FittingKinds, 1)) "Where each is, x in frame_a";
      parameter Real FittingY[size(FittingKinds, 1)](each unit = "mm") = zeros(size(FittingKinds, 1)) "Where each is, y";
      parameter Real FittingZ[size(FittingKinds, 1)](each unit = "mm") = zeros(size(FittingKinds, 1)) "Where each is, z";
      parameter Real FittingUX[size(FittingKinds, 1)] = ones(size(FittingKinds, 1)) "Its x, x";
      parameter Real FittingUY[size(FittingKinds, 1)] = zeros(size(FittingKinds, 1)) "Its x, y";
      parameter Real FittingUZ[size(FittingKinds, 1)] = zeros(size(FittingKinds, 1)) "Its x, z";
      parameter Real FittingVX[size(FittingKinds, 1)] = zeros(size(FittingKinds, 1)) "Its y, x";
      parameter Real FittingVY[size(FittingKinds, 1)] = ones(size(FittingKinds, 1)) "Its y, y";
      parameter Real FittingVZ[size(FittingKinds, 1)] = zeros(size(FittingKinds, 1)) "Its y, z";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The middle of its flange's top; z up" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{-40, 50}, {40, 50}, {34, -40}, {-34, -40}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Polygon(points = {{-37, 10}, {37, 10}, {34, -40}, {-34, -40}}, lineColor = {63, 63, 70}, fillColor = {37, 99, 235}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-50, 54}, {50, 48}}, lineColor = {63, 63, 70}, fillColor = {191, 191, 191}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Tank.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Tank;

    model Fittings "Fittings, valves and tubes of a machine's pneumatics and its fluid lines, their look alone: fitting i of Kinds[i] at (X[i], Y[i], Z[i]) in frame_a, its x along (UX[i], ..), its y along (VX[i], ..), its z their cross product, each in its own frame: 1 a ball valve for tubes d 15, its run along z, its middle at the origin, its lever towards -y; 2 a push-in T for tubes d 15, its run along z, its middle at the origin, its branch along +x, a union nut on each port; 3 an elbow for tubes d 15, its arms along +y and -x from its corner at the origin; 4 a one-way flow control valve, banjo, M5 for a tube d 6, its screw along y (its thread at -y), its body along +z; 5 a smaller one, M5 for a tube d 4, its body along +z from (0, 13.5, 0); 6 a push-in elbow G1/8 for a tube d 8, its thread along -y, its port along +z; 7 a one-way flow control valve G1/4, its body along y, its port along +z from (0, 13.2, 0); 8 a tube d 15/11, Lengths[i] long along z from the origin; 9 a 2/2 solenoid valve for fluids, z up its axis from its body's bottom, its ports G1/4 along +-y, its plug towards +x; 10 a port's seal G1/4 and 11 a seal ring, from a port's face out along z; 12 a blanking cap, hex 24 across its flats, 7 thick; 13 a hose d 5.8, Lengths[i] long along z; 14 an inline connector for a tube d 15 along z from its bottom; 15 a push-in elbow for tubes d 15, its nut along -y from its corner, the other port down along -z; 16 a service unit (filter and regulator, its gauge) on its bracket, the bracket's plate at y 0 behind it, its bottom at z 0. A part for all a machine's: fewer of the run's variables. No workpiece meets them"
      parameter Integer Kinds[:] = zeros(0) "Each fitting's kind: 1 ball valve, 2 push-in T, 3 elbow, 4 flow control valve M5, 5 a smaller one, 6 push-in elbow G1/8, 7 flow control valve G1/4, 8 tube Lengths[i] long, 9 solenoid valve, 10 port seal, 11 seal ring, 12 blanking cap, 13 hose Lengths[i] long, 14 inline connector, 15 push-in elbow d 15, 16 service unit";
      parameter Real X[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "Where each is, x in frame_a";
      parameter Real Y[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "Where each is, y";
      parameter Real Z[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "Where each is, z";
      parameter Real UX[size(Kinds, 1)] = ones(size(Kinds, 1)) "Its x, x";
      parameter Real UY[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Its x, y";
      parameter Real UZ[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Its x, z";
      parameter Real VX[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Its y, x";
      parameter Real VY[size(Kinds, 1)] = ones(size(Kinds, 1)) "Its y, y";
      parameter Real VZ[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Its y, z";
      parameter Real Lengths[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "A tube's or a hose's length (kinds 8, 13)";
      Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Where the fittings' places are counted from" annotation(Placement(transformation(extent = {{-72, -72}, {-48, -48}})));
      parameter Boolean Show3D = true "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same";
    equation
      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-50, 8}, {50, -8}}, lineColor = {63, 63, 70}, fillColor = {191, 191, 191}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-14, 22}, {14, -22}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-10, 40}, {10, 20}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}), __fabelica(shape3d(file = "modelica://Fabelica/Resources/Handling/Fittings.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
    end Fittings;
  end Handling;

  package Electronics "What sits at a microcontroller's pins (an MCU block's, the emulated Raspberry Pi Pico 2): sensors in their circuits into an input pin (PT1000, NTC, potentiometer, push button, pressure sensor, a 4-20 mA loop's shunt) and what an output pin drives (LED, relay module, hobby servo, MOSFET power stage). Pin in V; an output pin's mean voltage over a model step taken as the duty of a 3.3 V push-pull source"
    type PullResistor = enumeration(None "None: the pin floats unless its circuit drives it", Up "Pin.PULL_UP: to VDD", Down "Pin.PULL_DOWN: to ground") "A GPIO's pull resistor, as its program sets it";

    model GPIOOutput "Output pin as its circuit sees it: the push-pull stage of an MCU block's output pin, its voltage Pin (GPn, in V) behind its output resistance R, between p and n (n the circuit's ground, the Pico's GND). A circuit of Modelica.Electrical.Analog's parts behind it; with a model step short against its time constants (Simulate, Interval 1 us) each edge of a PWM is there, with a long one the step's mean"
      parameter Real R(unit = "Ohm") = 50.0 "Output resistance: the RP2350's at its drive strength of 4 mA (MicroPython's default) about 50 Ohm, at 12 mA about 17 Ohm";
      Interfaces.RealInput Pin(unit = "V", start = 0) "The microcontroller's pin, in V: its mean voltage over a model step (an MCU block's GPn)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Modelica.Electrical.Analog.Interfaces.PositivePin p "The pin, to its circuit" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Modelica.Electrical.Analog.Interfaces.NegativePin n "Ground, the Pico's GND" annotation(Placement(transformation(extent = {{-10, -80}, {10, -60}})));
      Real V(unit = "V") = p.v - n.v "The pin's voltage, loaded";
      Real I(unit = "mA") = -1000*p.i "Current out of the pin, mA";
    protected
      Modelica.Electrical.Analog.Sources.SignalVoltage source;
      Modelica.Electrical.Analog.Basic.Resistor r(R = R);
    equation
      connect(Pin, source.v);
      connect(source.p, r.p);
      connect(r.n, p);
      connect(source.n, n);
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-40, 30}, {0, -30}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{0, 0}, {100, 0}}, color = {63, 63, 70}), Rectangle(extent = {{20, 8}, {60, -8}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-75, -10}, {-1.3, -32}}, textString = DynamicSelect("", String(V, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, -10}, {75, -32}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-75, -34}, {-1.3, -56}}, textString = DynamicSelect("", String(I, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, -34}, {75, -56}}, textString = DynamicSelect("", "mA"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end GPIOOutput;

    model GPIOPin "Pin of an MCU block as its circuit sees it, its pad as its program sets it: the voltage between p and n (n the circuit's ground) goes to Pin, an MCU block's input pin (GPn, in V; above VDD/2 the chip reads high); its pull resistor to VDD or ground (Pin.PULL_UP, Pin.PULL_DOWN); while the program drives it (Pin.OUT, an open drain's 0) its push-pull stage, behind the output resistance of its drive strength (2, 4, 8, 12 mA: 100, 50, 25, 17 Ohm); its clamp diodes; on an RP2350 A2 its leakage (erratum E9: once high, a pin with its pull-down stays at 2.2 V). At an MCU block's input pin the pad is the chip's, no wire needed; elsewhere Pull says the pull, and it drives nothing. A circuit of Modelica.Electrical.Analog's parts at it: a button, a LED without a resistor, a line two pins share"
      parameter PullResistor Pull = PullResistor.Up "Its pull resistor where no MCU block's program sets it: Up (Pin.PULL_UP), Down (Pin.PULL_DOWN) or None. At an MCU block's input pin the program's own counts (ChipPull)";
      parameter Real RPull(unit = "Ohm") = 50e3 "The pull resistor: the RP2350's about 50 kOhm";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      parameter Real CHum(unit = "F") = 1e-12 "Its coupling to the mains (a wire's, a hand's): a pin no pull resistor holds picks up the mains through it, and reads its frequency; 0: none";
      parameter Real FMains(unit = "Hz") = 50 "Frequency of the mains (230 V)";
      Real ChipPull = -1 "The pull resistor the chip's program sets on its pin: 0 none, 1 up, 2 down, 4 more where an RP2350 A2's erratum E9 is on it (a run gives it where Pin is an MCU block's input pin); -1 elsewhere";
      Real ChipHigh = 0 "Share of the model's step its chip drives the pin high (Pin.OUT and 1): 0 to 1 (a run gives it where Pin is an MCU block's input pin); 0 elsewhere";
      Real ChipLow = 0 "Share of the step its chip drives it low (Pin.OUT and 0, an open drain's 0): 0 to 1 (a run gives it); 0 elsewhere";
      Real ChipDrive = 1 "Its drive strength as its program sets it (drive = Pin.DRIVE_0 to Pin.DRIVE_3: 0 to 3, 2, 4, 8, 12 mA; a run gives it); 1 elsewhere, 4 mA, MicroPython's";
      Boolean Held = ChipPull > 3.5 "Its pin held at about 2.2 V by an RP2350 A2's leakage (erratum E9): once it was high, with the block's stepping A2";
      Real I(unit = "mA") = -1000*p.i "Current out of the pin into its circuit, mA";
      Modelica.Electrical.Analog.Interfaces.PositivePin p "The pin, to and from its circuit" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Modelica.Electrical.Analog.Interfaces.NegativePin n "Ground, the Pico's GND" annotation(Placement(transformation(extent = {{-10, -80}, {10, -60}})));
      Interfaces.RealOutput Pin(unit = "V") "Voltage into the microcontroller's pin, in V (an MCU block's GPn)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
    protected
      Real e9 = if ChipPull > 3.5 then 1 else 0;
      Real up = if ChipPull < -0.5 then (if Pull == PullResistor.Up then 1 else 0) else if abs(ChipPull - 4*e9 - 1) < 0.5 then 1 else 0;
      Real down = if ChipPull < -0.5 then (if Pull == PullResistor.Down then 1 else 0) else if ChipPull - 4*e9 > 1.5 then 1 else 0;
      Real Mains(unit = "V") = 230*sqrt(2)*sin(2*Modelica.Constants.pi*FMains*time);
      final parameter Real YHum(unit = "S") = 2*Modelica.Constants.pi*FMains*CHum;
      Real Leak(unit = "A") = noEvent(min(120e-6, max(0, 2.2 - Pin)/1e3)) "The A2 stepping's leakage (erratum E9)";
      Real ROut(unit = "Ohm") = 200/(if ChipDrive < 0.5 then 2 elseif ChipDrive < 1.5 then 4 elseif ChipDrive < 2.5 then 8 else 12) "Its output resistance at its drive strength";
    equation
      assert(RPull > 0 and CHum >= 0 and FMains > 0, "GPIOPin: RPull and FMains above 0, CHum 0 or more");
      Pin = p.v - n.v;
      // (its pull resistor as the program sets it, the leakage of a pin, the mains it picks up while
      // no pull and no output holds it, the clamp diodes to VDD and ground, and its output stage over
      // the share of the step the chip drives it, high or low, behind the output resistance of its
      // drive strength; one equation whatever the pad, so that none of it is a structural choice)
      p.i = up*(Pin - VDD)/RPull + down*Pin/RPull + Pin*1e-9 + (1 - up)*(1 - down)*(1 - min(1, ChipHigh + ChipLow))*(Pin - Mains)*YHum
        + noEvent(max(Pin - VDD - 0.3, 0) + min(Pin + 0.3, 0))/10 - e9*Leak + ((ChipHigh + ChipLow)*Pin - ChipHigh*VDD)/ROut;
      p.i + n.i = 0;
      annotation(Icon(graphics = {Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{0, 30}, {40, -30}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {0, 0}}, color = {63, 63, 70}), Text(extent = {{-75, -10}, {75, -32}}, textString = DynamicSelect("", if ChipHigh + ChipLow > 0.5 then (if ChipHigh > ChipLow then "drives 1" else "drives 0") elseif Pin > VDD/2 then "high" else "low"), textColor = {71, 92, 167}), Text(extent = {{-75, -34}, {-1.3, -56}}, textString = DynamicSelect("", String(Pin, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, -34}, {75, -56}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end GPIOPin;

    model GPIOInput "Input pin as its circuit sees it: a GPIOPin by its earlier name, the same pad (its pull as the program sets it, its output while the program drives it)"
      extends GPIOPin;
    equation
      annotation();
    end GPIOInput;

    model BouncingSwitch "Switch or push button whose contact bounces, as a mechanical one does: after each change of Closed it opens and closes again Bounces times within BounceTime, ever faster as the bounces die away, then holds; between p and n, Ron closed, Goff open. At a GPIOInput an interrupt on its edges counts each bounce (debouncing, exercises with Pin.irq)"
      parameter Integer Bounces = 3 "Bounces after each change (0: a clean contact)";
      parameter Real BounceTime(unit = "s") = 2e-3 "Time its bouncing lasts after a change, a push button's some 1 to 5 ms";
      parameter Real Ron(unit = "Ohm") = 0.05 "Its resistance closed";
      parameter Real Goff(unit = "S") = 1e-9 "Its conductance open";
      Interfaces.BooleanInput Closed "It is operated: closed (a push button pressed)" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));
      Modelica.Electrical.Analog.Interfaces.PositivePin p "One side of its contact" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));
      Modelica.Electrical.Analog.Interfaces.NegativePin n "The other side" annotation(Placement(transformation(extent = {{100, -30}, {120, -10}})));
      Boolean Contact "Its contact now: closed, or open in a bounce";
      Real v(unit = "V") "Voltage across it";
    protected
      discrete Real since(start = -1e9) "Its last change";
      discrete Real next(start = 1e60) "Its next edge";
      discrete Integer edges(start = 2*Bounces) "Its bouncing's edges since";
    equation
      assert(Bounces >= 0 and BounceTime > 0 and Ron > 0 and Goff >= 0, "BouncingSwitch: Bounces 0 or more, BounceTime and Ron above 0, Goff 0 or more");
      // (its edges after a change, each an event at its time: the k-th of the 2*Bounces at
      // BounceTime*(1 - (1 - k/(2*Bounces))^2) after it, ever closer as a contact's bounces die away)
      when {change(Closed), time >= pre(next)} then
        since = if change(Closed) then time else pre(since);
        edges = if change(Closed) then 0 else pre(edges) + 1;
        next = if edges < 2*Bounces then since + BounceTime*(1 - (1 - (edges + 1)/(2*Bounces))^2) else 1e60;
      end when;
      Contact = if edges - 2*div(edges, 2) == 0 then Closed else not Closed;
      v = p.v - n.v;
      p.i + n.i = 0;
      p.i = if Contact then v/Ron else v*Goff;
      annotation(Icon(graphics = {Line(points = {{-100, 40}, {-80, 40}}, color = {124, 58, 237}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, -20}, {-30, -20}}, color = {63, 63, 70}), Line(points = {{30, -20}, {100, -20}}, color = {63, 63, 70}), Line(points = {{-30, -20}, {30, 0}}, color = {63, 63, 70}, thickness = 0.5), Rectangle(extent = {{-30, 40}, {30, 25}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Contact then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-75, -34}, {75, -56}}, textString = DynamicSelect("", if Contact then "closed" else "open"), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end BouncingSwitch;

    type SensorOutput = enumeration(PNP "PNP: switches its output to Plus (+24 V), sourcing", NPN "NPN: switches its output to Minus (0 V), sinking") "A three-wire sensor's switching output";

    type InputType = enumeration(Type1 "Type 1: on from 15 V", Type3 "Type 3: on from 11 V, for two-wire sensors too") "A 24 V digital input's type after IEC 61131-2";

    model Sensor3Wire "Three-wire sensor with a switching output, as a light barrier or an inductive proximity switch at a conveyor: supplied between Plus (+24 V, brown) and Minus (0 V, blue), its output Out (black) switched while Detected (the object is there): PNP to Plus, NPN to Minus, through Ron; open, its leakage GOff. It draws RSupply's current itself"
      parameter SensorOutput Output = SensorOutput.PNP "PNP (to +24 V, the usual one) or NPN (to 0 V)";
      parameter Real Ron(unit = "Ohm") = 10.0 "Its output transistor on: a drop of a volt or two at its rated current";
      parameter Real RSupply(unit = "Ohm") = 2400.0 "Its own consumption: 10 mA at 24 V";
      parameter Real GOff(unit = "S") = 1e-7 "Its output's leakage open";
      Interfaces.BooleanInput Detected "The object is there: its output switched" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Modelica.Electrical.Analog.Interfaces.PositivePin Plus "+24 V (brown)" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Modelica.Electrical.Analog.Interfaces.PositivePin Out "Its switching output (black)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Modelica.Electrical.Analog.Interfaces.NegativePin Minus "0 V (blue)" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      Interfaces.BooleanOutput Switched "Its output switched" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Real vT(unit = "V") "Voltage across its output transistor";
      Real iT(unit = "A") "Current through it";
      Real sT(start = 0) "Its curve parameter: its current on, its voltage off";
    protected
      final parameter Real pnp = if Output == SensorOutput.PNP then 1 else 0;
      final parameter Real npn = 1 - pnp;
    equation
      assert(Ron > 0 and RSupply > 0 and GOff >= 0, "Sensor3Wire: Ron and RSupply above 0, GOff 0 or more");
      // (the output transistor's voltage and current: PNP from Plus to Out, NPN from Out to Minus)
      vT = pnp*(Plus.v - Out.v) + npn*(Out.v - Minus.v);
      // (as the MSL's ideal switches: a curve parameter s, its current on and its voltage off)
      vT = if Detected then sT*Ron else sT;
      iT = if Detected then sT else sT*GOff;
      Plus.i = (Plus.v - Minus.v)/RSupply + pnp*iT;
      Out.i = npn*iT - pnp*iT;
      Plus.i + Out.i + Minus.i = 0;
      Switched = Detected;
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {124, 58, 237}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{80, 40}, {100, 40}}, color = {63, 63, 70}), Line(points = {{80, 0}, {100, 0}}, color = {63, 63, 70}), Line(points = {{80, -40}, {100, -40}}, color = {63, 63, 70}), Ellipse(extent = {{-55, 25}, {-5, -25}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Detected then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{0, 50}, {78, 20}}, textString = "%Output"), Text(extent = {{0, -20}, {78, -45}}, textString = DynamicSelect("", if Detected then "on" else "off"), textColor = {71, 92, 167}), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end Sensor3Wire;

    model Input24V "Digital input for 24 V in front of a 3.3 V pin, as a PLC's after IEC 61131-2: its input resistance R between In and Minus; on from VOn (type 1: 15 V, type 3: 11 V), off at 5 V and below, between them as it was; Pin (to an MCU block's input pin) VDD while on, 0 while off, as an optocoupler's output gives it"
      parameter InputType Type = InputType.Type3 "Type 1 (on from 15 V) or type 3 (on from 11 V)";
      parameter Real R(unit = "Ohm") = 4700.0 "Input resistance: 5 mA at 24 V (IEC 61131-2: 2 mA at least, on)";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      Modelica.Electrical.Analog.Interfaces.PositivePin p "Its terminal In, the signal of 0 to 24 V" annotation(Placement(transformation(extent = {{-120, 10}, {-100, 30}})));
      Modelica.Electrical.Analog.Interfaces.NegativePin n "Its terminal Minus, 0 V" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));
      Interfaces.RealOutput Pin(unit = "V") "Voltage into the microcontroller's pin, in V (an MCU block's GPn)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Real V(unit = "V") "The input's voltage";
      Boolean On(start = false) "It reads on";
    protected
      final parameter Real VOn(unit = "V") = if Type == InputType.Type1 then 15 else 11 "On from it";
    equation
      assert(R > 0, "Input24V: R is to be above 0");
      V = p.v - n.v;
      p.i = V/R;
      p.i + n.i = 0;
      // (IEC 61131-2: on from VOn, off at 5 V and below, between them as it was; at the start as
      // its voltage is then, off between them)
      when initial() then
        On = V >= VOn;
      elsewhen V >= VOn then
        On = true;
      elsewhen V <= 5 then
        On = false;
      end when;
      Pin = if On then VDD else 0;
      annotation(Icon(graphics = {Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 20}, {-80, 20}}, color = {63, 63, 70}), Line(points = {{-100, -20}, {-80, -20}}, color = {63, 63, 70}), Text(extent = {{-75, 50}, {75, 22}}, textString = "24 V IN"), Rectangle(extent = {{-20, 15}, {20, -15}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if On then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-75, -25}, {-1.5, -50}}, textString = DynamicSelect("", String(V, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.5, -25}, {75, -50}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end Input24V;

    model HighSideSwitch "Digital output for 24 V, as a PLC's: a high-side switch that connects Out to Plus (+24 V) through Ron while Pin (an MCU block's output pin, in V) is above VDD/2. Off, its active clamp limits the voltage across it to VClamp, so that an inductive load's current dies out without a freewheeling diode, at Out L+ minus VClamp"
      parameter Real Ron(unit = "Ohm") = 0.2 "Its resistance on";
      parameter Real VClamp(unit = "V") = 48.0 "Its clamp off: the voltage across it at most (at Out L+ minus 48 V, -24 V)";
      parameter Real RClamp(unit = "Ohm") = 1.0 "Its clamp's resistance";
      parameter Real GOff(unit = "S") = 1e-8 "Its leakage off";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      Interfaces.RealInput Pin(unit = "V", start = 0) "The microcontroller's pin, in V: its mean voltage over a model step (an MCU block's GPn)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Modelica.Electrical.Analog.Interfaces.PositivePin Plus "+24 V (L+)" annotation(Placement(transformation(extent = {{100, 20}, {120, 40}})));
      Modelica.Electrical.Analog.Interfaces.PositivePin Out "Its output, to the load" annotation(Placement(transformation(extent = {{100, -40}, {120, -20}})));
      Boolean On "It is on";
      Real v(unit = "V") "Voltage across it";
      Real I(unit = "A") "Current out of Out";
      Real s(start = 0) "Its curve parameter: its current on, its voltage off";
    equation
      assert(Ron > 0 and VClamp > 0 and RClamp > 0 and GOff >= 0, "HighSideSwitch: Ron, VClamp, RClamp above 0, GOff 0 or more");
      On = Pin > VDD/2;
      v = Plus.v - Out.v;
      // (as the MSL's ideal switches: a curve parameter s, its current on and its voltage off, so
      // that a coil alone behind it starts and switches off well conditioned; off, its active clamp
      // conducts once the voltage across it reaches VClamp, so that an inductive load's current dies
      // out there, at Out L+ minus VClamp: by max, not a branch, which the solver cannot cross in s)
      v = if On then s*Ron else s;
      Plus.i = if On then s else s*GOff + max(s - VClamp, 0)/RClamp;
      Plus.i + Out.i = 0;
      I = Plus.i;
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{80, 30}, {100, 30}}, color = {63, 63, 70}), Line(points = {{80, -30}, {100, -30}}, color = {63, 63, 70}), Text(extent = {{-75, 50}, {75, 22}}, textString = "24 V OUT"), Rectangle(extent = {{-20, 15}, {20, -15}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if On then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Text(extent = {{-75, -25}, {-1.5, -50}}, textString = DynamicSelect("", String(1000*I, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.5, -25}, {75, -50}}, textString = DynamicSelect("", "mA"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end HighSideSwitch;

    model Solenoid "Solenoid valve's coil, an inductive load on 24 V: R and L in series between p and n, RLoss across them; its armature pulls in (Open) once the current reaches IPullIn and drops out below IDropOut. Switched off, the coil's current needs a way: a freewheeling diode across it (slow, a few L/R), or an output's clamp (fast, at a high voltage)"
      parameter Real R(unit = "Ohm") = 100.0 "Its resistance: 0.24 A and 5.8 W at 24 V";
      parameter Real L(unit = "H") = 0.2 "Its inductance";
      parameter Real RLoss(unit = "Ohm") = 1e4 "Across its coil: its eddy currents' losses";
      parameter Real IPullIn(unit = "A") = 0.15 "Current that pulls the armature in";
      parameter Real IDropOut(unit = "A") = 0.05 "Current below which it drops out";
      Modelica.Electrical.Analog.Interfaces.PositivePin p "One end of its coil" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Modelica.Electrical.Analog.Interfaces.NegativePin n "The other end" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Interfaces.BooleanOutput Open "Its valve open: the armature pulled in" annotation(Placement(transformation(origin = {0, -70}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Real I(unit = "A", start = 0, fixed = true) "Current through its coil";
    equation
      assert(R > 0 and L > 0 and RLoss > 0 and IPullIn > IDropOut and IDropOut >= 0, "Solenoid: R, L and RLoss above 0, IPullIn above IDropOut, IDropOut 0 or more");
      p.i + n.i = 0;
      // (RLoss across the coil: its eddy currents' losses, and a way for its current once nothing
      // outside it conducts, without which the run's solver cannot go on)
      p.i = I + (p.v - n.v)/RLoss;
      L*der(I) = p.v - n.v - R*I;
      when I >= IPullIn then
        Open = true;
      elsewhen I <= IDropOut then
        Open = false;
      end when;
      annotation(Icon(graphics = {Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-100, 0}, {-60, 0}}, color = {63, 63, 70}), Line(points = {{60, 0}, {100, 0}}, color = {63, 63, 70}), Rectangle(extent = {{-60, 18}, {60, -18}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Open then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-40, 18}, {-40, -18}}, color = {63, 63, 70}), Line(points = {{-20, 18}, {-20, -18}}, color = {63, 63, 70}), Line(points = {{0, 18}, {0, -18}}, color = {63, 63, 70}), Line(points = {{20, 18}, {20, -18}}, color = {63, 63, 70}), Line(points = {{40, 18}, {40, -18}}, color = {63, 63, 70}), Text(extent = {{-75, -25}, {-1.5, -50}}, textString = DynamicSelect("", String(1000*I, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.5, -25}, {75, -50}}, textString = DynamicSelect("", "mA"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end Solenoid;

    type LEDColour = enumeration(Red "Red, Vf about 2.0 V", Green "Green, about 2.1 V (a pure green 3 V)", Yellow "Yellow, about 2.1 V", Blue "Blue, about 3.0 V", White "White, about 3.0 V") "A LED's colour, for its symbol";

    model PT1000 "PT1000 temperature sensor in a voltage divider at an ADC pin: RRef from VDD to Pin, the PT1000 from Pin to ground; Pin = VDD*R/(R + RRef), R after IEC 60751 (Callendar-Van Dusen: R0*(1 + A*T + B*T^2), below 0 degC with C*(T - 100)*T^3 too). With RRef 1 kOhm: 1.65 V at 0 degC, 1.92 V at 100 degC, some 2.6 mV/K, 0.3 K a step of the Pico's 12-bit ADC; the program works T out of the voltage. Its self-heating left out (1.6 mA, 2.7 mW); the sensor follows its measuring point's temperature through a lag of T1"
      parameter Real R0(unit = "Ohm") = 1000.0 "Its resistance at 0 degC: 1000 (PT1000), 100 (PT100)";
      parameter Real RRef(unit = "Ohm") = 1000.0 "Resistor from VDD to the pin: about R0 for the most voltage per kelvin";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      parameter Real T1(unit = "s") = 2.0 "Time constant of the sensor's lag (in water some seconds, in air a minute), above 0";
      parameter Real TemperatureStart(unit = "degC") = 20.0 "Its temperature at the start: as the plant's";
      Interfaces.MeasureIn Measure "Measuring point the sensor is at (a tank's, a room's, a line's)" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput Pin(unit = "V") "Voltage into the microcontroller's pin, in V (an MCU block's GPn)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Real T(unit = "degC", start = TemperatureStart) "The sensor's temperature, lagged";
      Real R(unit = "Ohm") "Its resistance";
    equation
      assert(T1 > 0, "PT1000: T1 is to be above 0");
      T1*der(T) = Measure.T - T;
      R = R0*(1 + 3.9083e-3*T - 5.775e-7*T^2 + noEvent(if T < 0 then -4.183e-12*(T - 100)*T^3 else 0));
      Pin = VDD*R/(R + RRef);
      annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 60}}, color = {37, 99, 235}), Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, 12}, {0, -12}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-75, 0}, {-60, 0}}, color = {63, 63, 70}), Line(points = {{0, 0}, {80, 0}}, color = {63, 63, 70}), Line(points = {{-60, -12}, {0, 12}}, color = {63, 63, 70}), Text(extent = {{-70, 50}, {70, 22}}, textString = "PT1000"), Text(extent = {{-75, -20}, {-1.1, -38}}, textString = DynamicSelect("", String(T, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.1, -20}, {75, -38}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-75, -40}, {-1.1, -58}}, textString = DynamicSelect("", String(Pin, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.1, -40}, {75, -58}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -64}, {150, -94}}, textString = "%name")}));
    end PT1000;

    model NTC "NTC thermistor in a voltage divider at an ADC pin, as the common 10 kOhm modules: RRef from VDD to Pin, the NTC from Pin to ground; R = R25*exp(Beta*(1/T - 1/298.15 K)), Pin = VDD*R/(R + RRef): VDD/2 at 25 degC, falling as it warms, steeply nonlinear. The sensor follows its measuring point's temperature through a lag of T1"
      parameter Real R25(unit = "Ohm") = 10000.0 "Its resistance at 25 degC";
      parameter Real Beta(unit = "K") = 3950.0 "Its B value (B25/85)";
      parameter Real RRef(unit = "Ohm") = 10000.0 "Resistor from VDD to the pin";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      parameter Real T1(unit = "s") = 2.0 "Time constant of the sensor's lag (in water some seconds, in air a minute), above 0";
      parameter Real TemperatureStart(unit = "degC") = 20.0 "Its temperature at the start: as the plant's";
      Interfaces.MeasureIn Measure "Measuring point the sensor is at (a tank's, a room's, a line's)" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput Pin(unit = "V") "Voltage into the microcontroller's pin, in V (an MCU block's GPn)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Real T(unit = "degC", start = TemperatureStart) "The sensor's temperature, lagged";
      Real R(unit = "Ohm") "Its resistance";
    equation
      assert(T1 > 0, "NTC: T1 is to be above 0");
      T1*der(T) = Measure.T - T;
      R = R25*exp(Beta*(1/(T + 273.15) - 1/298.15));
      Pin = VDD*R/(R + RRef);
      annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 60}}, color = {37, 99, 235}), Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, 12}, {0, -12}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-75, 0}, {-60, 0}}, color = {63, 63, 70}), Line(points = {{0, 0}, {80, 0}}, color = {63, 63, 70}), Line(points = {{-68, -18}, {8, 18}, {18, 18}}, color = {63, 63, 70}), Text(extent = {{-70, 50}, {70, 22}}, textString = "NTC"), Text(extent = {{-75, -20}, {-1.1, -38}}, textString = DynamicSelect("", String(T, format = ".1f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.1, -20}, {75, -38}}, textString = DynamicSelect("", "°C"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-75, -40}, {-1.1, -58}}, textString = DynamicSelect("", String(Pin, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.1, -40}, {75, -58}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -64}, {150, -94}}, textString = "%name")}));
    end NTC;

    model Potentiometer "Potentiometer as a set point knob, between VDD and ground, its wiper at an ADC pin: Pin = VDD*Position/100 (linear). Position from a diagram's input: in Real time a slider"
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      Interfaces.RealInput Position(unit = "%", start = 50) "Position of the knob, 0 to 100 %" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealOutput Pin(unit = "V") "Voltage into the microcontroller's pin, in V (an MCU block's GPn)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
    equation
      Pin = VDD*noEvent(min(max(Position, 0), 100))/100;
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, 30}, {60, 10}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, 30}, DynamicSelect({-60, 10}, {-60 + 1.2*min(max(Position, 0), 100), 10})}, lineColor = {71, 92, 167}, fillColor = {71, 92, 167}, fillPattern = FillPattern.Solid), Text(extent = {{-75, 2}, {-1.6, -24}}, textString = DynamicSelect("", String(Position, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.6, 2}, {75, -24}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-75, -30}, {-1.6, -56}}, textString = DynamicSelect("", String(Pin, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.6, -30}, {75, -56}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end Potentiometer;

    model PushButton "Push button at a GPIO pin with its pull resistor: with PullUp (the RP2350's own, or a resistor to VDD) the button pulls the pin to ground, Pin VDD while released and 0 while pressed (active low, the usual way); without, a pull-down and the button to VDD (active high). At an MCU block's input pin the pull is the one its program sets (Pin.PULL_UP, Pin.PULL_DOWN): with none, the released button leaves the pin floating, and it picks up the mains. Pressed from a diagram's Boolean input: in Real time a switch"
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      parameter Boolean PullUp = true "true: the button to ground, pressed 0 V (active low), the pin pulled up; false: to VDD, pressed VDD, the pin pulled down. At an MCU block's input pin the program's pull counts (ChipPull)";
      parameter Real CHum(unit = "F") = 1e-12 "Its coupling to the mains (a wire's, a hand's): a pin no pull resistor holds picks up the mains through it, and reads its frequency; 0: none";
      parameter Real FMains(unit = "Hz") = 50 "Frequency of the mains (230 V)";
      Real ChipPull = -1 "The pull resistor the chip's program sets on its pin: 0 none, 1 up, 2 down, 4 more where an RP2350 A2's erratum E9 is on it (a run gives it where Pin is an MCU block's input pin); -1 elsewhere";
      Interfaces.BooleanInput Pressed "The button is pressed" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealOutput Pin(unit = "V") "Voltage into the microcontroller's pin, in V (an MCU block's GPn)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
    protected
      Real e9 = if ChipPull > 3.5 then 1 else 0;
      Real up = if ChipPull < -0.5 then (if PullUp then 1 else 0) else if abs(ChipPull - 4*e9 - 1) < 0.5 then 1 else 0;
      Real down = if ChipPull < -0.5 then (if PullUp then 0 else 1) else if ChipPull - 4*e9 > 1.5 then 1 else 0;
      Real Mains(unit = "V") = 230*sqrt(2)*sin(2*Modelica.Constants.pi*FMains*time);
      final parameter Real YHum(unit = "S") = 2*Modelica.Constants.pi*FMains*CHum;
    equation
      assert(CHum >= 0 and FMains > 0, "PushButton: FMains above 0, CHum 0 or more");
      // (released: the pin as its pull holds it; floating, the mains through CHum against its leakage,
      // 1 GOhm, within its clamp diodes)
      Pin = if Pressed then (if PullUp then 0 else VDD) else if up > 0.5 then VDD else if down > 0.5 then 0
        else noEvent(max(-0.3, min(VDD + 0.3, Mains*YHum/(1e-9 + YHum))));
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {124, 58, 237}), Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-30, 40}, {30, 20}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Pressed then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-50, 10}, {50, 10}}, color = {63, 63, 70}), Line(points = {{0, 20}, {0, 10}}, color = {63, 63, 70}), Text(extent = {{-75, -10}, {75, -32}}, textString = DynamicSelect("", if Pressed then "pressed" else "released"), textColor = {71, 92, 167}), Text(extent = {{-75, -34}, {-1.3, -56}}, textString = DynamicSelect("", String(Pin, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.3, -34}, {75, -56}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end PushButton;

    model PressureSensor "Pressure sensor with a ratiometric analog output at an ADC pin (as the XGZP and MPX types run at 3.3 V): Pin from 10 % of VDD at RangeLow to 90 % at RangeHigh, linear in the gauge pressure at its measuring point (over AmbientPressure, as a tank's), held within 5 and 95 %. At a tank's bottom it measures the level: 0.098 bar a metre of water"
      parameter Real RangeLow(unit = "bar") = 0.0 "Gauge pressure at 10 % of VDD";
      parameter Real RangeHigh(unit = "bar") = 0.1 "Gauge pressure at 90 % of VDD (0.1 bar: 1 m of water)";
      parameter Real AmbientPressure(unit = "bar") = 1.0 "Ambient pressure, which the gauge pressure is over: as the tank's AmbientPressure";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      Interfaces.MeasureIn Measure "Measuring point the sensor is at (a tank's, a room's, a line's)" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
      Interfaces.RealOutput Pin(unit = "V") "Voltage into the microcontroller's pin, in V (an MCU block's GPn)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Real Gauge(unit = "bar") = Measure.p - AmbientPressure "Gauge pressure at its measuring point";
    equation
      assert(RangeHigh > RangeLow, "PressureSensor: RangeHigh is to be above RangeLow");
      Pin = VDD*noEvent(min(max(0.1 + 0.8*(Gauge - RangeLow)/(RangeHigh - RangeLow), 0.05), 0.95));
      annotation(Icon(graphics = {Line(points = {{0, 90}, {0, 60}}, color = {37, 99, 235}), Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-30, 45}, {30, -15}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{0, 15}, {18, 33}}, color = {63, 63, 70}, thickness = 0.5), Text(extent = {{-75, -20}, {-1.1, -38}}, textString = DynamicSelect("", String(Gauge, format = ".3f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.1, -20}, {75, -38}}, textString = DynamicSelect("", "bar"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-75, -40}, {-1.1, -58}}, textString = DynamicSelect("", String(Pin, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.1, -40}, {75, -58}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, -64}, {150, -94}}, textString = "%name")}));
    end PressureSensor;

    model CurrentShunt "Shunt resistor at an ADC pin that turns a 4-20 mA loop's current (a Transmitter's Current) into a voltage: Pin = Current*R; with 150 Ohm 0.6 V at 4 mA, 3.0 V at 20 mA, a wire break's 0 mA 0 V. Held within 0 and VDD (the pin's clamp diodes)"
      parameter Real R(unit = "Ohm") = 150.0 "The shunt's resistance: 20 mA times it at most VDD";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      Interfaces.RealInput Current(unit = "mA", start = 4) "The loop's current in mA (a Transmitter's Current)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealOutput Pin(unit = "V") "Voltage into the microcontroller's pin, in V (an MCU block's GPn)" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
    equation
      Pin = noEvent(min(max(Current*R/1000, 0), VDD));
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-30, 40}, {30, 20}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, 0}, {-50, 0}, {-50, 30}, {-30, 30}}, color = {63, 63, 70}), Line(points = {{30, 30}, {50, 30}, {50, 0}, {80, 0}}, color = {63, 63, 70}), Text(extent = {{-75, 10}, {-1.4, -14}}, textString = DynamicSelect("", String(Current, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.4, 10}, {75, -14}}, textString = DynamicSelect("", "mA"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-75, -20}, {-1.4, -44}}, textString = DynamicSelect("", String(Pin, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.4, -20}, {75, -44}}, textString = DynamicSelect("", "V"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end CurrentShunt;

    model LED "LED with its series resistor R at an output pin, the pin a 3.3 V push-pull source with the source resistance ROut of its drive strength: its mean current = duty*(VDD - Vf)/(R + ROut), the duty its pin's mean voltage over VDD (a PWM dims it so); Brightness that current over NominalCurrent, in %. Without a resistor (R 0) only ROut holds the current: more than the pin should give (its drive strength, 4 mA by default, 12 mA at most)"
      parameter LEDColour Colour = LEDColour.Red "Its colour: its symbol's, and its forward voltage's";
      parameter Real Vf(unit = "V") = if Colour == LEDColour.Blue or Colour == LEDColour.White then 3.0 elseif Colour == LEDColour.Red then 2.0 else 2.1 "Forward voltage: by its colour (red 2.0, green and yellow 2.1, blue and white 3.0), or its datasheet's";
      parameter Real R(unit = "Ohm") = 330.0 "Series resistor";
      parameter Real ROut(unit = "Ohm") = 50.0 "Source resistance of the pin's driver (RP2350: some 50 Ohm at 4 mA's drive strength)";
      parameter Real NominalCurrent(unit = "mA") = 5.0 "Current at full brightness (100 %)";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      Interfaces.RealInput Pin(unit = "V", start = 0) "The microcontroller's pin, in V: its mean voltage over a model step (an MCU block's GPn)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealOutput Brightness(unit = "%") "Brightness: its mean current over NominalCurrent, in %" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
      Real Duty = noEvent(min(max(Pin/VDD, 0), 1)) "The pin's duty: its mean voltage over VDD";
      Real Current(unit = "mA") = Duty*noEvent(max(VDD - Vf, 0))/(R + ROut)*1000 "Its mean current";
    equation
      assert(VDD > 0 and R + ROut > 0 and NominalCurrent > 0, "LED: VDD, R + ROut and NominalCurrent are to be above 0");
      Brightness = 100*Current/NominalCurrent;
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Line(points = {{100, 0}, {80, 0}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-30, 40}, {30, -20}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Brightness > 50 then {239, 68, 68} elseif Brightness > 5 then {254, 202, 202} else {255, 255, 255}), fillPattern = FillPattern.Solid, visible = DynamicSelect(true, Colour == LEDColour.Red)), Ellipse(extent = {{-30, 40}, {30, -20}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Brightness > 50 then {34, 197, 94} elseif Brightness > 5 then {187, 247, 208} else {255, 255, 255}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, Colour == LEDColour.Green)), Ellipse(extent = {{-30, 40}, {30, -20}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Brightness > 50 then {234, 179, 8} elseif Brightness > 5 then {254, 240, 138} else {255, 255, 255}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, Colour == LEDColour.Yellow)), Ellipse(extent = {{-30, 40}, {30, -20}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Brightness > 50 then {59, 130, 246} elseif Brightness > 5 then {191, 219, 254} else {255, 255, 255}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, Colour == LEDColour.Blue)), Ellipse(extent = {{-30, 40}, {30, -20}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Brightness > 50 then {250, 250, 250} elseif Brightness > 5 then {244, 244, 245} else {255, 255, 255}), fillPattern = FillPattern.Solid, visible = DynamicSelect(false, Colour == LEDColour.White)), Polygon(points = {{-12, 18}, {12, 10}, {-12, 2}, {-12, 18}}, lineColor = {63, 63, 70}, fillColor = {63, 63, 70}, fillPattern = FillPattern.Solid), Line(points = {{12, 18}, {12, 2}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-80, 10}, {-12, 10}}, color = {63, 63, 70}), Line(points = {{12, 10}, {80, 10}}, color = {63, 63, 70}), Text(extent = {{-75, -26}, {-1.7, -54}}, textString = DynamicSelect("", String(Brightness, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.7, -26}, {75, -54}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end LED;

    model Relay "Relay module at an output pin (a relay with its driving transistor and flyback diode): its coil on while Pin is above Threshold (ActiveLow: below it, as the modules with a PNP or an inverting input); the contact closes PullInTime after the coil is on and opens ReleaseTime after it is off; a pulse shorter than PullInTime closes nothing. Closed the contact; P the load it switches, Load while closed (to a heater's Power)"
      parameter Real Threshold(unit = "V") = 1.65 "The input's switching threshold";
      parameter Boolean ActiveLow = false "true: the coil on while the pin is low";
      parameter Real PullInTime(unit = "s") = 0.01 "From the coil on to the contact closed, above 0";
      parameter Real ReleaseTime(unit = "s") = 0.005 "From the coil off to the contact open, above 0";
      parameter Real Load(unit = "kW") = 2.0 "The load the contact switches, in kW";
      Interfaces.RealInput Pin(unit = "V", start = 0) "The microcontroller's pin, in V: its mean voltage over a model step (an MCU block's GPn)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.BooleanOutput Closed "The contact is closed" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Interfaces.RealOutput P(unit = "kW") "The load it switches: Load while closed, else 0 (to a heater's Power)" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      Boolean Coil = if ActiveLow then Pin < Threshold else Pin > Threshold "The coil is on";
    protected
      Automation.Logic.OnDelay pullIn(T = PullInTime) "The contact's pull-in";
      Automation.Logic.OffDelay release(T = ReleaseTime) "Its release";
    equation
      pullIn.U = Coil;
      release.U = Coil;
      // (closed once pulled in; held while the coil is on or off for less than ReleaseTime)
      Closed = pullIn.Y or pre(Closed) and release.Y;
      P = if Closed then Load else 0;
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Line(points = {{100, 40}, {80, 40}}, color = {124, 58, 237}), Line(points = {{100, -40}, {80, -40}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, 30}, {-20, -30}}, lineColor = {63, 63, 70}, fillColor = DynamicSelect({255, 255, 255}, if Coil then {240, 240, 240} else {128, 128, 128}), fillPattern = FillPattern.Solid), Line(points = {{-60, -30}, {-20, 30}}, color = {63, 63, 70}), Line(points = {{10, -20}, {10, -10}}, color = {63, 63, 70}), Line(points = {{50, -20}, {50, -10}}, color = {63, 63, 70}), Line(points = {{10, -10}, {50, -10}}, color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(false, Closed)), Line(points = {{10, -10}, {46, 14}}, color = {63, 63, 70}, thickness = 0.5, visible = DynamicSelect(true, not Closed)), Text(extent = {{-10, 50}, {32.6, 26}}, textString = DynamicSelect("", String(P, format = ".2f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{35.4, 50}, {78, 26}}, textString = DynamicSelect("", "kW"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end Relay;

    model Servo "Hobby servo (pulses of 1 to 2 ms, some 50 a second) at a pin: each pulse's width, PulseMin to PulseMax for 0 to Range degrees; Angle goes there at most Speed degrees a second (a micro servo: 60 degrees in 0.1 s). At an MCU block's output pin it takes the width of each pulse the chip sends, to the nanosecond whatever the model's Interval and the pulses' period (a PWM's, pulses a program makes itself); without pulses for 30 ms it stays where it is. Elsewhere the width is the pin's mean voltage over the last Period, its PWM's period (a moving mean: right as long as the PWM's period is Period). Position: Angle in % of Range (to a valve's or a flap's Position)"
      parameter Real Period(unit = "s") = 0.02 "Period of its PWM (50 Hz: 20 ms)";
      parameter Real PulseMin(unit = "s") = 0.001 "Pulse width for 0 degrees";
      parameter Real PulseMax(unit = "s") = 0.002 "Pulse width for Range degrees";
      parameter Real Range(unit = "deg") = 180.0 "Its range of travel";
      parameter Real Speed(unit = "deg/s") = 600.0 "Its speed (60 degrees in 0.1 s: 600 deg/s)";
      parameter Real AngleStart(unit = "deg") = 0.0 "Its angle at the start";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      Interfaces.RealInput Pin(unit = "V", start = 0) "The microcontroller's pin, in V: its mean voltage over a model step (an MCU block's GPn)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealOutput Angle(unit = "deg", start = AngleStart) "Its angle in degrees" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Interfaces.RealOutput Position(unit = "%") "Its angle in % of Range (to a valve's or a flap's Position)" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      Real ChipPulse = -1 "Width of the last pulse its chip sent, in s, where it ended within 30 ms, else 0 (a run gives it where Pin is an MCU block's output pin); -1 elsewhere: the pin's mean";
      Real Pulse(unit = "s") "The pulse width: the chip's last, else from the pin's mean over the last Period";
      Real Target(unit = "deg") "The angle its pulses ask for";
    protected
      Real integral(start = 0) "The pin's voltage, integrated (V.s)";
      Modelica.Blocks.Nonlinear.FixedDelay past(delayTime = Period) "The integral a Period ago";
    equation
      assert(Period > 0 and PulseMax > PulseMin and Range > 0 and Speed > 0, "Servo: Period, Range, Speed above 0, PulseMax above PulseMin");
      der(integral) = Pin;
      past.u = integral;
      assert(VDD > 0, "Servo: VDD is to be above 0");
      // (the chip's last pulse, fabelica#27; else the pin's mean over the last Period times Period,
      // over VDD: before a first Period has passed, the mean is not yet one: it stays at AngleStart)
      Pulse = if ChipPulse > -0.5 then ChipPulse else noEvent(max(integral - past.y, 0))/VDD;
      Target = Range*noEvent(min(max((Pulse - PulseMin)/(PulseMax - PulseMin), 0), 1));
      der(Angle) = noEvent(if (ChipPulse < -0.5 and time < past.delayTime) or Pulse < 0.9*PulseMin then 0 else max(-Speed, min(Speed, (Target - Angle)/0.01)));
      Position = 100*Angle/Range;
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Line(points = {{100, 40}, {80, 40}}, color = {37, 99, 235}), Line(points = {{100, -40}, {80, -40}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-60, 20}, {20, -30}}, lineColor = {63, 63, 70}, fillColor = {232, 232, 232}, fillPattern = FillPattern.Solid), Ellipse(extent = {{-10, 10}, {10, -10}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{0, 0}, {40, 40}}, color = {63, 63, 70}, thickness = 0.8), Text(extent = {{-75, -34}, {-1.4, -58}}, textString = DynamicSelect("", String(Angle, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{1.4, -34}, {75, -58}}, textString = DynamicSelect("", "°"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end Servo;

    model PWMDriver "MOSFET power stage at a PWM pin (a logic-level MOSFET switching a load from its own supply, a flyback diode across a motor): the load gets the pin's duty, its mean voltage over VDD. P = duty*Load in kW, a heater's mean power (to a heater's Power); Speed, a DC motor's or a pump's in %, follows duty*100 through a lag of TMotor (to a pump's Speed)"
      parameter Real Load(unit = "kW") = 0.05 "Power of the load at full duty, in kW";
      parameter Real TMotor(unit = "s") = 0.5 "Time constant of a motor's speed, above 0";
      parameter Real VDD(unit = "V") = 3.3 "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)";
      Interfaces.RealInput Pin(unit = "V", start = 0) "The microcontroller's pin, in V: its mean voltage over a model step (an MCU block's GPn)" annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));
      Interfaces.RealOutput P(unit = "kW") "Mean power of the load in kW (a heater's)" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
      Interfaces.RealOutput Speed(unit = "%") "Speed of a motor or pump in % (to a pump's Speed)" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
      Real Duty = noEvent(min(max(Pin/VDD, 0), 1)) "The pin's duty: its mean voltage over VDD";
    equation
      assert(TMotor > 0 and VDD > 0, "PWMDriver: TMotor and VDD are to be above 0");
      P = Duty*Load;
      TMotor*der(Speed) = 100*Duty - Speed;
      annotation(Icon(graphics = {Line(points = {{-100, 0}, {-80, 0}}, color = {37, 99, 235}), Line(points = {{100, 40}, {80, 40}}, color = {37, 99, 235}), Line(points = {{100, -40}, {80, -40}}, color = {37, 99, 235}), Rectangle(extent = {{-80, 60}, {80, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Line(points = {{-80, 0}, {-40, 0}}, color = {63, 63, 70}), Line(points = {{-40, -25}, {-40, 25}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-30, -25}, {-30, 25}}, color = {63, 63, 70}, thickness = 0.5), Line(points = {{-30, 18}, {20, 18}, {20, 50}}, color = {63, 63, 70}), Line(points = {{-30, -18}, {20, -18}, {20, -50}}, color = {63, 63, 70}), Text(extent = {{0, 12}, {37.7, -10}}, textString = DynamicSelect("", String(100*Duty, format = ".0f")), textColor = {71, 92, 167}, horizontalAlignment = TextAlignment.Right), Text(extent = {{40.3, 12}, {78, -10}}, textString = DynamicSelect("", "%"), textColor = {145, 145, 145}, horizontalAlignment = TextAlignment.Left), Text(extent = {{-150, 94}, {150, 64}}, textString = "%name")}));
    end PWMDriver;
  end Electronics;

  package Previews "The component library's short experiments, one per part (Previews.<its class>): not parts to place"
    model Valve "Opening characteristic: Kv over the position at 1 bar, each characteristic"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 2e5, T = 293.15, nPorts = 3);
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 3);
      Modelica.Blocks.Sources.Ramp pos(height = 100, duration = 10) "Its position";
      Process.Valves.Valve lin(Characteristic = Process.Valves.ValveCharacteristic.Linear);
      Process.Valves.Valve quad(Characteristic = Process.Valves.ValveCharacteristic.Quadratic);
      Process.Valves.Valve eq(Characteristic = Process.Valves.ValveCharacteristic.EqualPercentage);
    equation
      connect(a.ports[1], lin.A);
      connect(lin.B, b.ports[1]);
      connect(pos.y, lin.Position);
      connect(a.ports[2], quad.A);
      connect(quad.B, b.ports[2]);
      connect(pos.y, quad.Position);
      connect(a.ports[3], eq.A);
      connect(eq.B, b.ports[3]);
      connect(pos.y, eq.Position);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Opening characteristic", x = "Position in %", y = "Kv in m³/h at Δp 1 bar", curves = {"Linear: pos.y, lin.m_flow*3.608", "Quadratic: pos.y, quad.m_flow*3.608", "Equal %: pos.y, eq.m_flow*3.608"})));
    end Valve;

    model ControlValve "Opening characteristic: Kv over the position at 1 bar, each characteristic"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 2e5, T = 293.15, nPorts = 3);
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 3);
      Modelica.Blocks.Sources.Ramp pos(height = 100, duration = 10) "Its position";
      Process.Valves.ControlValve lin(Characteristic = Process.Valves.ValveCharacteristic.Linear);
      Process.Valves.ControlValve quad(Characteristic = Process.Valves.ValveCharacteristic.Quadratic);
      Process.Valves.ControlValve eq(Characteristic = Process.Valves.ValveCharacteristic.EqualPercentage);
    equation
      connect(a.ports[1], lin.A);
      connect(lin.B, b.ports[1]);
      connect(pos.y, lin.Position);
      connect(a.ports[2], quad.A);
      connect(quad.B, b.ports[2]);
      connect(pos.y, quad.Position);
      connect(a.ports[3], eq.A);
      connect(eq.B, b.ports[3]);
      connect(pos.y, eq.Position);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Opening characteristic", x = "Position in %", y = "Kv in m³/h at Δp 1 bar", curves = {"Linear: pos.y, lin.m_flow*3.608", "Quadratic: pos.y, quad.m_flow*3.608", "Equal %: pos.y, eq.m_flow*3.608"})));
    end ControlValve;

    model AngleValve "Opening characteristic: Kv over the position at 1 bar, each characteristic"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 2e5, T = 293.15, nPorts = 3);
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 3);
      Modelica.Blocks.Sources.Ramp pos(height = 100, duration = 10) "Its position";
      Process.Valves.AngleValve lin(Characteristic = Process.Valves.ValveCharacteristic.Linear);
      Process.Valves.AngleValve quad(Characteristic = Process.Valves.ValveCharacteristic.Quadratic);
      Process.Valves.AngleValve eq(Characteristic = Process.Valves.ValveCharacteristic.EqualPercentage);
    equation
      connect(a.ports[1], lin.A);
      connect(lin.B, b.ports[1]);
      connect(pos.y, lin.Position);
      connect(a.ports[2], quad.A);
      connect(quad.B, b.ports[2]);
      connect(pos.y, quad.Position);
      connect(a.ports[3], eq.A);
      connect(eq.B, b.ports[3]);
      connect(pos.y, eq.Position);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Opening characteristic", x = "Position in %", y = "Kv in m³/h at Δp 1 bar", curves = {"Linear: pos.y, lin.m_flow*3.608", "Quadratic: pos.y, quad.m_flow*3.608", "Equal %: pos.y, eq.m_flow*3.608"})));
    end AngleValve;

    model Pump "Pump curve: pressure rise over mass flow at Speed 100, 75, 50 %"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 3);
      Modelica.Blocks.Sources.Ramp back(height = 600000, duration = 10, offset = 1e5) "Its outlet's pressure";
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_p_in = true, T = 293.15, nPorts = 3);
      Process.Pumps.Pump p100(Speed = 100);
      Process.Pumps.Pump p75(Speed = 75);
      Process.Pumps.Pump p50(Speed = 50);
    equation
      connect(back.y, b.p_in);
      connect(a.ports[1], p100.A);
      connect(p100.B, b.ports[1]);
      connect(a.ports[2], p75.A);
      connect(p75.B, b.ports[2]);
      connect(a.ports[3], p50.A);
      connect(p50.B, b.ports[3]);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Pump curve", x = "Mass flow in kg/s", y = "Pressure rise in bar", curves = {"100 %: p100.m_flow, (back.y - 1e5)/1e5", "75 %: p75.m_flow, (back.y - 1e5)/1e5", "50 %: p50.m_flow, (back.y - 1e5)/1e5"})));
    end Pump;

    model DisplacementPump "Mass flow over the pressure it works against, at Speed 100, 50 and -50 % (StallPressure 10 bar)"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 3);
      Modelica.Blocks.Sources.Ramp back(height = 600000, duration = 10, offset = 1e5) "Its outlet's pressure";
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_p_in = true, T = 293.15, nPorts = 3);
      Process.Pumps.DisplacementPump p100(Speed = 100);
      Process.Pumps.DisplacementPump p50(Speed = 50);
      Process.Pumps.DisplacementPump back50(Speed = -50);
    equation
      connect(back.y, b.p_in);
      connect(a.ports[1], p100.A);
      connect(p100.B, b.ports[1]);
      connect(a.ports[2], p50.A);
      connect(p50.B, b.ports[2]);
      connect(a.ports[3], back50.A);
      connect(back50.B, b.ports[3]);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Displacement pump", x = "Pressure rise in bar", y = "Mass flow in kg/s", curves = {"100 %: (back.y - 1e5)/1e5, p100.m_flow", "50 %: (back.y - 1e5)/1e5, p50.m_flow", "-50 %: (back.y - 1e5)/1e5, back50.m_flow"})));
    end DisplacementPump;

    model Compressor "Compressor curve: pressure rise over mass flow of air at Speed 100, 75, 50 %"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Air.DryAirNasa, p = 1e5, T = 293.15, nPorts = 3);
      Modelica.Blocks.Sources.Ramp back(height = 600000, duration = 10, offset = 1e5) "Its outlet's pressure";
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Air.DryAirNasa, use_p_in = true, T = 293.15, nPorts = 3);
      Process.Pumps.Compressor p100(Speed = 100, redeclare package Medium = Modelica.Media.Air.DryAirNasa);
      Process.Pumps.Compressor p75(Speed = 75, redeclare package Medium = Modelica.Media.Air.DryAirNasa);
      Process.Pumps.Compressor p50(Speed = 50, redeclare package Medium = Modelica.Media.Air.DryAirNasa);
    equation
      connect(back.y, b.p_in);
      connect(a.ports[1], p100.A);
      connect(p100.B, b.ports[1]);
      connect(a.ports[2], p75.A);
      connect(p75.B, b.ports[2]);
      connect(a.ports[3], p50.A);
      connect(p50.B, b.ports[3]);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Compressor curve", x = "Mass flow in kg/s", y = "Pressure rise in bar", curves = {"100 %: p100.m_flow, (back.y - 1e5)/1e5", "75 %: p75.m_flow, (back.y - 1e5)/1e5", "50 %: p50.m_flow, (back.y - 1e5)/1e5"})));
    end Compressor;

    model Orifice "Pressure drop over mass flow, for orifices of 40 and 60 mm in a 200 mm pipe"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 2);
      Modelica.Blocks.Sources.Ramp back(height = 100000, duration = 10, offset = 1e5) "Its outlet's pressure";
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_p_in = true, T = 293.15, nPorts = 2);
      Process.Fittings.Orifice o40(OrificeDiameter = 40);
      Process.Fittings.Orifice o60(OrificeDiameter = 60);
    equation
      connect(back.y, b.p_in);
      connect(a.ports[1], o40.A);
      connect(o40.B, b.ports[1]);
      connect(a.ports[2], o60.A);
      connect(o60.B, b.ports[2]);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Orifice", x = "Mass flow in kg/s", y = "Pressure drop in bar", curves = {"40 mm: -o40.A.m_flow, (back.y - 1e5)/1e5", "60 mm: -o60.A.m_flow, (back.y - 1e5)/1e5"})));
    end Orifice;

    model StorageTank "Draining: the level of a standing and of a lying tank of 1 m3, through a valve of Kvs 20"
      inner Modelica.Fluid.System system;
      Process.Vessels.StorageTank standing(Volume = 1, ShellLength = 1, LevelStart = 90, PortHeights = {0}, Q = 0);
      Process.Vessels.StorageTank lying(Volume = 1, ShellLength = 1.5, Position = Process.Vessels.TankPosition.Horizontally, LevelStart = 90, PortHeights = {0}, Q = 0);
      Process.Valves.Valve vs(Kvs = 20, Position = 100);
      Process.Valves.Valve vl(Kvs = 20, Position = 100);
      Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 2);
    equation
      connect(standing.N[1], vs.A);
      connect(vs.B, out.ports[1]);
      connect(lying.N[1], vl.A);
      connect(vl.B, out.ports[2]);
      annotation(experiment(StopTime = 900, Interval = 5), __fabelica(preview(title = "Draining", x = "Time in s", y = "Level in m", curves = {"standing: time, standing.level", "lying: time, lying.level"})));
    end StorageTank;

    model StirredTankReactor "A batch: A and B (half each) react to C at 50 degC"
      inner Modelica.Fluid.System system;
      Process.Reactors.StirredTankReactor r(LevelStart = 50, TemperatureStart = 50, xA_Start = 0.5, xB_Start = 0.5, xI_Start = 0, PortHeights = {0, 0}, Q = 0, CatalystActivity = 100);
    equation
      annotation(experiment(StopTime = 300, Interval = 1), __fabelica(preview(title = "Batch reaction", x = "Time in s", y = "Mass fraction", curves = {"A: time, r.xA", "B: time, r.xB", "C: time, r.xC"})));
    end StirredTankReactor;

    model PumpDrive "A pump drive: run at 1 s, low speed (40 %) at 7 s, stop at 12 s"
      inner Modelica.Fluid.System system;
      Automation.Drives.PumpDrive d(Run = time > 1 and time < 12, Speed = time < 7, LowSpeed = 40, Dir = false, TUp = 2, TDown = 2);
    equation
      annotation(experiment(StopTime = 16, Interval = 0.05), __fabelica(preview(title = "Speed", x = "Time in s", y = "Y in %", curves = {"Y: time, d.Y"})));
    end PumpDrive;

    model ValveDrive "A valve drive: open at 1 s, close at 12 s; 5 s to open, 8 s to close"
      inner Modelica.Fluid.System system;
      Automation.Drives.ValveDrive d(Open = time > 1 and time < 12, TOpen = 5, TClose = 8);
    equation
      annotation(experiment(StopTime = 22, Interval = 0.05), __fabelica(preview(title = "Position", x = "Time in s", y = "Y in %", curves = {"Y: time, d.Y"})));
    end ValveDrive;

    model PIDController "A set point step to 50 on a lag of 10 s: a P controller (Kp 2) settles a third below, a PI controller (Tn 10 s) reaches it"
      inner Modelica.Fluid.System system;
      Real sp = if time > 1 then 50 else 0 "Set point";
      Real pvP(start = 0, fixed = true) "The lag behind the P controller";
      Real pvPI(start = 0, fixed = true) "The lag behind the PI controller";
      Automation.Control.PIDController p(Kp = 2, Tn = 0, SP = sp, PV = pvP, FF = 0, Manual = false, YManual = 0, Hold = false);
      Automation.Control.PIDController pi(Kp = 2, Tn = 10, SP = sp, PV = pvPI, FF = 0, Manual = false, YManual = 0, Hold = false);
    equation
      10*der(pvP) = p.Y - pvP;
      10*der(pvPI) = pi.Y - pvPI;
      annotation(experiment(StopTime = 60, Interval = 0.1), __fabelica(preview(title = "Set point step", x = "Time in s", y = "PV", curves = {"SP: time, sp", "P: time, pvP", "PI: time, pvPI"})));
    end PIDController;

    model TwoPointController "PV rising through the band around SP = 5 (Hysteresis 2) and falling back: off above 6, on again below 4"
      inner Modelica.Fluid.System system;
      Real pv = 10 - abs(time - 10) "PV: up to 10, down again";
      Automation.Control.TwoPointController c(SP = 5, PV = pv, Hysteresis = 2);
    equation
      annotation(experiment(StopTime = 20, Interval = 0.02), __fabelica(preview(title = "Switching points", x = "PV", y = "Y in %", curves = {"Y: pv, c.Y"})));
    end TwoPointController;

    model SplitRange "Both outputs over the input, with a dead band of 20 %"
      inner Modelica.Fluid.System system;
      Automation.Control.SplitRange s(U = 10*time, DeadBand = 20);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Split range", x = "U in %", y = "Y1, Y2 in %", curves = {"Y1: s.U, s.Y1", "Y2: s.U, s.Y2"})));
    end SplitRange;

    model Selector "The smaller of a constant and a falling signal: the second takes over as it passes the first"
      inner Modelica.Fluid.System system;
      Automation.Control.Selector s(U1 = 50, U2 = 100 - 10*time);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Selector (Min)", x = "Time in s", y = "U1, U2, Y", curves = {"U1: time, s.U1", "U2: time, s.U2", "Y: time, s.Y"})));
    end Selector;

    model RatioStation "The output over the input for the ratios 0.5 and 2"
      inner Modelica.Fluid.System system;
      Automation.Control.RatioStation half(U = time, Ratio = 0.5);
      Automation.Control.RatioStation twice(U = time, Ratio = 2);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.1), __fabelica(preview(title = "Ratio", x = "U", y = "Y", curves = {"0.5: half.U, half.Y", "2: twice.U, twice.Y"})));
    end RatioStation;

    model LeadLag "A step through a lead (TLead 10 s, TLag 5 s: it jumps to twice the step) and through a lag (TLead 0)"
      inner Modelica.Fluid.System system;
      Real u = if time > 1 then 1 else 0 "The step";
      Automation.Control.LeadLag lead(U = u, TLead = 10, TLag = 5);
      Automation.Control.LeadLag lag(U = u, TLead = 0, TLag = 5);
    equation
      annotation(experiment(StopTime = 30, Interval = 0.05), __fabelica(preview(title = "Step response", x = "Time in s", y = "Y", curves = {"U: time, u", "lead: time, lead.Y", "lag: time, lag.Y"})));
    end LeadLag;

    model DeadTime "A step and a ramp, 3 s later"
      inner Modelica.Fluid.System system;
      Real u = if time > 1 then 1 + 0.2*(time - 1) else 0 "The input";
      Automation.Control.DeadTime d(U = u, T = 3);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.02), __fabelica(preview(title = "Dead time 3 s", x = "Time in s", y = "U, Y", curves = {"U: time, u", "Y: time, d.Y"})));
    end DeadTime;

    model SetpointRamp "A set point stepping up by 10 and back: followed at 2 a second up, 0.5 a second down"
      inner Modelica.Fluid.System system;
      Real u = if time > 1 and time < 11 then 10 else 0 "The set point";
      Automation.Control.SetpointRamp r(U = u, RateUp = 2, RateDown = 0.5);
    equation
      annotation(experiment(StopTime = 35, Interval = 0.05), __fabelica(preview(title = "Set point ramp", x = "Time in s", y = "U, Y", curves = {"U: time, u", "Y: time, r.Y"})));
    end SetpointRamp;

    model LookupTable1D "A table of four points, read linearly, in steps and by the nearer point; beyond its ends the linear one goes on, the others hold"
      inner Modelica.Fluid.System system;
      Real u = -20 + 14*time "The input: from before its first point to past its last";
      Automation.Control.LookupTable1D lin(U = u, X = {0, 30, 60, 100}, Table = {0, 60, 80, 100}, Interpolation = Automation.Control.TableInterpolation.Linear, Extrapolation = Automation.Control.TableExtrapolation.Linear);
      Automation.Control.LookupTable1D steps(U = u, X = {0, 30, 60, 100}, Table = {0, 60, 80, 100}, Interpolation = Automation.Control.TableInterpolation.Previous, Extrapolation = Automation.Control.TableExtrapolation.Hold);
      Automation.Control.LookupTable1D near(U = u, X = {0, 30, 60, 100}, Table = {0, 60, 80, 100}, Interpolation = Automation.Control.TableInterpolation.Nearest, Extrapolation = Automation.Control.TableExtrapolation.Hold);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.02), __fabelica(preview(title = "Characteristic curve", x = "U", y = "Y", curves = {"linear: u, lin.Y", "steps: u, steps.Y", "nearest: u, near.Y"})));
    end LookupTable1D;

    model LookupTable2D "A map of three by three points over its first input, for the second at 0, 50 and 100"
      inner Modelica.Fluid.System system;
      Real u = 10*time "The first input";
      Automation.Control.LookupTable2D m0(U1 = u, U2 = 0, X1 = {0, 50, 100}, X2 = {0, 50, 100}, Table = [0, 10, 40; 20, 50, 70; 30, 80, 100]);
      Automation.Control.LookupTable2D m50(U1 = u, U2 = 50, X1 = {0, 50, 100}, X2 = {0, 50, 100}, Table = [0, 10, 40; 20, 50, 70; 30, 80, 100]);
      Automation.Control.LookupTable2D m100(U1 = u, U2 = 100, X1 = {0, 50, 100}, X2 = {0, 50, 100}, Table = [0, 10, 40; 20, 50, 70; 30, 80, 100]);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Characteristic map", x = "U1", y = "Y", curves = {"U2 = 0: u, m0.Y", "U2 = 50: u, m50.Y", "U2 = 100: u, m100.Y"})));
    end LookupTable2D;

    model LimitSwitch "U up to 100 and back down: Above on above 80, off again below 75; Below off above 25, on again below 20 (Hysteresis 5)"
      inner Modelica.Fluid.System system;
      Real u = 100 - 10*abs(time - 10) "U: up and down";
      Automation.Logic.LimitSwitch s(U = u, UpperLimit = 80, LowerLimit = 20, Hysteresis = 5);
    equation
      annotation(experiment(StopTime = 20, Interval = 0.02), __fabelica(preview(title = "Switching points", x = "U", y = "Above, Below", curves = {"Above: u, s.Above", "Below: u, s.Below"})));
    end LimitSwitch;

    model Latch "Set and Reset, twice both at once: with ResetPriority Reset wins, without it Set"
      inner Modelica.Fluid.System system;
      Automation.Logic.Latch r(Set = time > 1 and time < 4 or time > 6 and time < 8, Reset = time > 3 and time < 5 or time > 7 and time < 9);
      Automation.Logic.Latch s(Set = time > 1 and time < 4 or time > 6 and time < 8, Reset = time > 3 and time < 5 or time > 7 and time < 9, ResetPriority = false);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.02), __fabelica(preview(title = "Latch", x = "Time in s", y = "Signals", curves = {"Set: time, 6 + r.Set", "Reset: time, 4 + r.Reset", "Q, Reset wins: time, 2 + r.Q", "Q, Set wins: time, s.Q"})));
    end Latch;

    model OnDelay "A pulse shorter than T (2 s) passes nothing; a longer one passes, its rise 2 s late"
      inner Modelica.Fluid.System system;
      Automation.Logic.OnDelay d(U = time > 1 and time < 2 or time > 4 and time < 9, T = 2);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.02), __fabelica(preview(title = "On delay 2 s", x = "Time in s", y = "U, Y", curves = {"U: time, 2 + d.U", "Y: time, d.Y"})));
    end OnDelay;

    model OffDelay "A gap shorter than T (2 s) passes nothing; the fall after it 2 s late"
      inner Modelica.Fluid.System system;
      Automation.Logic.OffDelay d(U = time > 1 and time < 4 or time > 5 and time < 6, T = 2);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.02), __fabelica(preview(title = "Off delay 2 s", x = "Time in s", y = "U, Y", curves = {"U: time, 2 + d.U", "Y: time, d.Y"})));
    end OffDelay;

    model Voter2oo3 "Three channels one after the other: Y from the second to the second last; Discrepancy while they disagree"
      inner Modelica.Fluid.System system;
      Automation.Logic.Voter2oo3 v(U1 = time > 1 and time < 9, U2 = time > 3 and time < 7, U3 = time > 5);
    equation
      annotation(experiment(StopTime = 12, Interval = 0.02), __fabelica(preview(title = "Two out of three", x = "Time in s", y = "Signals", curves = {"U1: time, 8 + v.U1", "U2: time, 6 + v.U2", "U3: time, 4 + v.U3", "Y: time, 2 + v.Y", "Discrepancy: time, v.Discrepancy"})));
    end Voter2oo3;

    model EdgeDetector "Pulses of 1 s at U's rise and at its fall"
      inner Modelica.Fluid.System system;
      Automation.Logic.EdgeDetector e(U = time > 2 and time < 6);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.02), __fabelica(preview(title = "Edges", x = "Time in s", y = "Signals", curves = {"U: time, 4 + e.U", "Rising: time, 2 + e.Rising", "Falling: time, e.Falling"})));
    end EdgeDetector;

    model StepChain "Three steps: started at 1 s, on at 3 s and 5 s, done at 8 s"
      inner Modelica.Fluid.System system;
      Automation.Logic.StepChain c(N = 3, Start = time > 1 and time < 1.5, Reset = false, Transition = {time > 3, time > 5, time > 8});
    equation
      annotation(experiment(StopTime = 10, Interval = 0.02), __fabelica(preview(title = "Step chain", x = "Time in s", y = "Step", curves = {"Step: time, c.Step", "Done: time, c.Done"})));
    end StepChain;

    model SensorLag "A step through one lag of 10 s, and through two of 10 s and 5 s (a sensor in a thermowell): the second starts slowly"
      inner Modelica.Fluid.System system;
      Real u = if time > 1 then 1 else 0 "The step";
      Automation.Instrumentation.SensorLag one(U = u, T1 = 10);
      Automation.Instrumentation.SensorLag two(U = u, Order = Automation.Instrumentation.LagOrder.Second, T1 = 10, T2 = 5);
    equation
      annotation(experiment(StopTime = 60, Interval = 0.1), __fabelica(preview(title = "Step response", x = "Time in s", y = "U, Y", curves = {"U: time, u", "first order: time, one.Y", "second order: time, two.Y"})));
    end SensorLag;

    model Transmitter "A measured value rising past both ends of its range 0..20, a wire break from 14 s to 17 s: the current held within 3.8 and 20.5 mA beyond the range, 0 mA in the break, Y holding its last good value"
      inner Modelica.Fluid.System system;
      Automation.Instrumentation.Transmitter t(U = time - 2, RangeLow = 0, RangeHigh = 20, WireBreak = time > 14 and time < 17, ShortCircuit = false);
    equation
      annotation(experiment(StopTime = 24, Interval = 0.02), __fabelica(preview(title = "4-20 mA, a wire break", x = "Time in s", y = "Current in mA, Y", curves = {"U: time, t.U", "Current: time, t.Current", "Y: time, t.Y"})));
    end Transmitter;

    model Noise "Noise of a standard deviation of 1 and a correlation time of 1 s, by two seeds"
      inner Modelica.Fluid.System system;
      Automation.Instrumentation.Noise a(U = 0, Seed = 1);
      Automation.Instrumentation.Noise b(U = 0, Seed = 2);
    equation
      annotation(experiment(StopTime = 30, Interval = 0.05), __fabelica(preview(title = "Noise", x = "Time in s", y = "Y", curves = {"Seed 1: time, a.Y", "Seed 2: time, b.Y"})));
    end Noise;

    model Quantizer "The input from 0 to 100 through 3 bits: 8 steps, 100/7 apart"
      inner Modelica.Fluid.System system;
      Automation.Instrumentation.Quantizer q(U = 10*time, Bits = 3);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.01), __fabelica(preview(title = "3 bits", x = "U", y = "Y", curves = {"U: q.U, q.U", "Y: q.U, q.Y"})));
    end Quantizer;

    model LongPipe "A step of 60 K at the inlet of 100 m of DN 100 at 2 kg/s: its 0.79 m3 of water take 391 s through it; the step arrives then, spread the less, the more cells it is in"
      inner Modelica.Fluid.System system;
      Modelica.Blocks.Sources.Step step(height = 60, offset = 293.15, startTime = 60) "The inlet temperature, 20 to 80 degC";
      Modelica.Fluid.Sources.MassFlowSource_T s10(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_T_in = true, m_flow = 2, nPorts = 1);
      Modelica.Fluid.Sources.MassFlowSource_T s50(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_T_in = true, m_flow = 2, nPorts = 1);
      Modelica.Fluid.Sources.MassFlowSource_T s100(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_T_in = true, m_flow = 2, nPorts = 1);
      Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 3);
      Process.Fittings.LongPipe c10(Cells = 10, TAmbient = 20);
      Process.Fittings.LongPipe c50(Cells = 50, TAmbient = 20);
      Process.Fittings.LongPipe c100(Cells = 100, TAmbient = 20);
    equation
      connect(step.y, s10.T_in);
      connect(s10.ports[1], c10.A);
      connect(c10.B, out.ports[1]);
      connect(step.y, s50.T_in);
      connect(s50.ports[1], c50.A);
      connect(c50.B, out.ports[2]);
      connect(step.y, s100.T_in);
      connect(s100.ports[1], c100.A);
      connect(c100.B, out.ports[3]);
      annotation(experiment(StopTime = 900, Interval = 2), __fabelica(preview(title = "A step through it", x = "Time in s", y = "Temperature in °C", curves = {"inlet: time, c50.TP[1]", "10 cells: time, c10.T", "50 cells: time, c50.T", "100 cells: time, c100.T"})));
    end LongPipe;

    model CheckValve "Flow over the pressure difference A to B, for the opening pressures 0.05 and 0.2 bar: closed against the flow and up to it, opening over its band of 0.05 bar, then by its Kvs"
      inner Modelica.Fluid.System system;
      Modelica.Blocks.Sources.Ramp pa(height = 0.8e5, duration = 10, offset = 0.8e5) "Its inlet's pressure: -0.2 to 0.6 bar over its outlet's";
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_p_in = true, T = 293.15, nPorts = 2);
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 2);
      Process.Valves.CheckValve c05;
      Process.Valves.CheckValve c20(OpeningPressure = 0.2);
    equation
      connect(pa.y, a.p_in);
      connect(a.ports[1], c05.A);
      connect(c05.B, b.ports[1]);
      connect(a.ports[2], c20.A);
      connect(c20.B, b.ports[2]);
      annotation(experiment(StopTime = 10, Interval = 0.01), __fabelica(preview(title = "Check valve", x = "Δp in bar", y = "Mass flow in kg/s", curves = {"0.05 bar: (pa.y - 1e5)/1e5, c05.m_flow", "0.2 bar: (pa.y - 1e5)/1e5, c20.m_flow"})));
    end CheckValve;

    model PressureReducer "Outlet pressure over the flow drawn, from 6 bar, SetPressure 3 bar, ProportionalBand 0.5 bar: within the band while it can, below it once fully open (its Kvs, 10, then limits the flow)"
      inner Modelica.Fluid.System system;
      Modelica.Blocks.Sources.Ramp draw(height = -6, duration = 10, offset = -0.1) "What is drawn behind it, 0.1 to 6.1 kg/s";
      Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 6e5, T = 293.15, nPorts = 1);
      Modelica.Fluid.Sources.MassFlowSource_T b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_m_flow_in = true, T = 293.15, nPorts = 1);
      Process.Valves.PressureReducer r(SetPressure = 3);
    equation
      connect(draw.y, b.m_flow_in);
      connect(a.ports[1], r.A);
      connect(r.B, b.ports[1]);
      annotation(experiment(StopTime = 10, Interval = 0.01), __fabelica(preview(title = "Pressure reducer", x = "Mass flow in kg/s", y = "Outlet pressure in bar", curves = {"outlet: r.m_flow, r.PressureOut", "SetPressure: r.m_flow, r.SetPressure"})));
    end PressureReducer;

    model Filter "2 kg/s of water through a filter of Kvs 20 clogging by 1 per m3: its pressure loss e^(2V) times the clean one after V m3; cleaned at 400 s"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.MassFlowSource_T a(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 2, T = 293.15, nPorts = 1);
      Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1);
      Process.Fittings.Filter f(CloggingRate = 1, Backwash = 0, Clean = time > 400);
    equation
      connect(a.ports[1], f.A);
      connect(f.B, b.ports[1]);
      annotation(experiment(StopTime = 600, Interval = 1), __fabelica(preview(title = "Clogging and cleaning", x = "Time in s", y = "dP in bar, Clogging", curves = {"dP: time, f.dP", "Clogging: time, f.Clogging"})));
    end Filter;

    model Shaft "A shaft of 10 kg.m2 at 3000 1/min driven by 100 kW: its load dropped from 100 to 50 kW at 2 s, it speeds up (w^2 grows by 2*50 kW/J each second: 118.5 % at 6 s); the load raised to 120 kW, it slows down (111.5 % at 10 s)"
      inner Modelica.Fluid.System system;
      Process.Pumps.Shaft s(Drive = 100, Driven = 0, Load = if time < 2 then 100 else if time < 6 then 50 else 120);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.02), __fabelica(preview(title = "Speed under a changing load", x = "Time in s", y = "Speed in %, Surplus in kW", curves = {"Speed: time, s.Speed", "Surplus: time, s.Surplus"})));
    end Shaft;

    model HeatLoss "Two tanks of 90 l at 80 degC cooling to 20 degC through UA 20 and 50 W/K: exponentially, the time constant m*cp/UA 5.2 h and 2.1 h"
      inner Modelica.Fluid.System system;
      Real hours = time/3600 "Time in h";
      Process.Vessels.StorageTank a(Volume = 0.1, ShellLength = 1, LevelStart = 90, TemperatureStart = 80, PortHeights = {0});
      Process.Vessels.StorageTank b(Volume = 0.1, ShellLength = 1, LevelStart = 90, TemperatureStart = 80, PortHeights = {0});
      Thermal.HeatLoss la(UA = 20, TAmbient = 20, Q_In = 0);
      Thermal.HeatLoss lb(UA = 50, TAmbient = 20, Q_In = 0);
    equation
      connect(a.M[1], la.M);
      connect(la.Q, a.Q);
      connect(b.M[1], lb.M);
      connect(lb.Q, b.Q);
      annotation(experiment(StopTime = 86400, Interval = 300), __fabelica(preview(title = "Cooling", x = "Time in h", y = "Temperature in °C", curves = {"UA 20 W/K: hours, a.T", "UA 50 W/K: hours, b.T"})));
    end HeatLoss;

    model WallCapacity "A jacket's 10 kW for 10 min into a wall of 200 kg of steel, through it into 100 kg of water: the wall warms first, the water later, and on after the heat is off"
      inner Modelica.Fluid.System system;
      Process.Vessels.StorageTank t(Volume = 0.2, ShellLength = 2, LevelStart = 50, TemperatureStart = 20, PortHeights = {0});
      Thermal.WallCapacity w(Mass = 200, cp = 0.5, UA_inner = 500, Q_In = if time > 60 and time < 660 then 10 else 0);
    equation
      connect(t.M[1], w.M);
      connect(w.Q, t.Q);
      annotation(experiment(StopTime = 1500, Interval = 2), __fabelica(preview(title = "Heating through a wall", x = "Time in s", y = "Temperature in °C", curves = {"wall: time, w.T", "contents: time, t.T"})));
    end WallCapacity;

    model Radiator "Heat output over the supply temperature at its nominal flow (Qn 2 kW at 75/65/20 degC), the room at 20 degC, for the exponents 1.3 and 1.0: Qn both at 75 degC"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.MassFlowSource_T s13(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_T_in = true, m_flow = 0.0478, nPorts = 1);
      Modelica.Fluid.Sources.MassFlowSource_T s10(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_T_in = true, m_flow = 0.0478, nPorts = 1);
      Modelica.Blocks.Sources.Ramp ts(height = 60, duration = 7200, offset = 303.15) "The supply temperature, 30 to 90 degC";
      Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 2);
      Thermal.Radiator r13(TRoom = 20, Volume = 0.005, TemperatureStart = 25);
      Thermal.Radiator r10(n = 1, TRoom = 20, Volume = 0.005, TemperatureStart = 25);
    equation
      connect(ts.y, s13.T_in);
      connect(ts.y, s10.T_in);
      connect(s13.ports[1], r13.A);
      connect(r13.B, out.ports[1]);
      connect(s10.ports[1], r10.A);
      connect(r10.B, out.ports[2]);
      annotation(experiment(StopTime = 7200, Interval = 20), __fabelica(preview(title = "Heat output", x = "Supply in °C", y = "Q in kW", curves = {"n 1.3: r13.TSupply, r13.Q", "n 1.0: r10.TSupply, r10.Q"})));
    end Radiator;

    model Room "A room heated by 2 kW for 12 h, then not: towards 20 K above the outside (UA 100 W/K) and back, with the time constant C/UA = 5.6 h"
      inner Modelica.Fluid.System system;
      Real hours = time/3600 "Time in h";
      Thermal.Room r(C = 2000, UA = 100, TemperatureStart = 0, Q = if time < 43200 then 2 else 0, QGains = 0, TOutside = 0);
    equation
      annotation(experiment(StopTime = 172800, Interval = 600), __fabelica(preview(title = "Heating and cooling", x = "Time in h", y = "Temperature in °C", curves = {"room: hours, r.T"})));
    end Room;

    model BufferTank "Charging 500 l at 40 degC from the top with water of 70 degC, 0.1 kg/s (12.5 kW): the warm layer grows downwards, the bottom stays cold until the front reaches it"
      inner Modelica.Fluid.System system;
      Real hours = time/3600 "Time in h";
      Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 0.1, T = 343.15, nPorts = 1);
      Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1);
      Thermal.BufferTank t(TemperatureStart = 40, Heater = 0, TAmbient = 20);
    equation
      connect(src.ports[1], t.B);
      connect(t.A, out.ports[1]);
      annotation(experiment(StopTime = 7200, Interval = 60), __fabelica(preview(title = "Charging from the top", x = "Time in h", y = "Temperature in °C", curves = {"top: hours, t.TTop", "middle: hours, t.T[5]", "bottom: hours, t.TBottom"})));
    end BufferTank;

    model CombinedHeatPower "A start with its return at 50 degC, 0.15 kg/s: the load rises over 10 min, the engine warms to its thermostat first, then its heat reaches the water; stopped after 1 h, the fuel is cut at once"
      inner Modelica.Fluid.System system;
      Real minutes = time/60 "Time in min";
      Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 0.15, T = 323.15, nPorts = 1);
      Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1);
      Thermal.CombinedHeatPower c(Run = time > 60 and time < 3660, Load = 100);
    equation
      connect(src.ports[1], c.A);
      connect(c.B, out.ports[1]);
      annotation(experiment(StopTime = 4800, Interval = 10), __fabelica(preview(title = "Start and stop", x = "Time in min", y = "Power in kW", curves = {"electric: minutes, c.P", "heat to the water: minutes, c.Q", "fuel: minutes, c.Fuel"})));
    end CombinedHeatPower;

    model WoodStove "Three hours of fire, its water jacket at 60 degC (0.2 kg/s): the body warms over an hour, the water gets its 6 kW and the room its 4 kW; then the embers"
      inner Modelica.Fluid.System system;
      Real hours = time/3600 "Time in h";
      Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 0.2, T = 333.15, nPorts = 1);
      Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1);
      Thermal.WoodStove s(Fire = time < 10800, Power = 100, TRoom = 20);
    equation
      connect(src.ports[1], s.A);
      connect(s.B, out.ports[1]);
      annotation(experiment(StopTime = 18000, Interval = 60), __fabelica(preview(title = "A fire and its embers", x = "Time in h", y = "Power in kW", curves = {"fire: hours, s.Firepower", "to the water: hours, s.QWater", "to the room: hours, s.QRoom"})));
    end WoodStove;

    model HeatPump "Its heat and power over the air's temperature, -10 to 15 degC, the heating water in at 30 degC, 0.54 kg/s (some 35 degC out): its map, the datasheet's 11.2 kW at 3.05 kW at A2/W35"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 0.54, T = 303.15, nPorts = 1);
      Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1);
      Thermal.HeatPump hp(Run = true, TAir = -10 + time/100);
    equation
      connect(src.ports[1], hp.A);
      connect(hp.B, out.ports[1]);
      annotation(experiment(StopTime = 2500, Interval = 5), __fabelica(preview(title = "Over the air's temperature", x = "Air temperature in °C", y = "Power in kW", curves = {"heat: hp.TAir, hp.Q", "electric: hp.TAir, hp.P"})));
    end HeatPump;

    model CombustionChamber "Air of 1 kg/s at 20 degC through it, the burner's heat rising to 1000 kW: its outlet temperature"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.MassFlowSource_T air(redeclare package Medium = Modelica.Media.Air.DryAirNasa, m_flow = 1, T = 293.15, nPorts = 1);
      Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Air.DryAirNasa, p = 1e5, T = 293.15, nPorts = 1);
      Thermal.CombustionChamber cc(Kvs = 1000, Q = 100*time);
    equation
      connect(air.ports[1], cc.A);
      connect(cc.B, out.ports[1]);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Outlet temperature", x = "Q in kW", y = "T in °C", curves = {"outlet: cc.Q, cc.T"})));
    end CombustionChamber;

    model PT1000 "A PT1000 at a room warmed from 0 to 100 degC: its voltage rises from 1.65 V by some 2.6 mV/K, nearly linear"
      inner Modelica.Fluid.System system;
      Thermal.Room r(C = 100, UA = 1000, TemperatureStart = 0, Q = 100, QGains = 0, TOutside = 0);
      Electronics.PT1000 s(T1 = 0.5, TemperatureStart = 0);
    equation
      connect(r.M, s.Measure);
      annotation(experiment(StopTime = 400, Interval = 1), __fabelica(preview(title = "Voltage over temperature", x = "Temperature in °C", y = "Pin in V", curves = {"PT1000: s.T, s.Pin"})));
    end PT1000;

    model NTC "A 10 kOhm NTC (B 3950) at a room warmed from 0 to 100 degC: its voltage falls from 2.5 V, VDD/2 at 25 degC, steeply nonlinear"
      inner Modelica.Fluid.System system;
      Thermal.Room r(C = 100, UA = 1000, TemperatureStart = 0, Q = 100, QGains = 0, TOutside = 0);
      Electronics.NTC s(T1 = 0.5, TemperatureStart = 0);
    equation
      connect(r.M, s.Measure);
      annotation(experiment(StopTime = 400, Interval = 1), __fabelica(preview(title = "Voltage over temperature", x = "Temperature in °C", y = "Pin in V", curves = {"NTC: s.T, s.Pin"})));
    end NTC;

    model Potentiometer "The knob turned from 0 to 100 % in 10 s: the wiper's voltage from 0 to VDD"
      inner Modelica.Fluid.System system;
      Electronics.Potentiometer p(Position = 10*time);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Wiper voltage", x = "Time in s", y = "Pin in V", curves = {"Pin: time, p.Pin"})));
    end Potentiometer;

    model PushButton "Pressed from 1 to 3 s: with a pull-up the pin goes low, with a pull-down high"
      inner Modelica.Fluid.System system;
      Electronics.PushButton up(Pressed = time > 1 and time < 3);
      Electronics.PushButton down(Pressed = time > 1 and time < 3, PullUp = false);
    equation
      annotation(experiment(StopTime = 4, Interval = 0.01), __fabelica(preview(title = "Pin while pressed", x = "Time in s", y = "Pin in V", curves = {"pull-up: time, up.Pin", "pull-down: time, down.Pin"})));
    end PushButton;

    model PressureSensor "A tank of 1 m filling with 1 kg/s: at its bottom 0 to 0.088 bar in 90 s (0.9 m), the pin from 0.33 V to 2.66 V"
      inner Modelica.Fluid.System system;
      Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 1, T = 293.15, nPorts = 1);
      Process.Vessels.StorageTank t(Volume = 0.1, ShellLength = 1, LevelStart = 0, TemperatureStart = 20, PortHeights = {0});
      Electronics.PressureSensor s;
    equation
      connect(src.ports[1], t.N[1]);
      connect(t.M[1], s.Measure);
      annotation(experiment(StopTime = 90, Interval = 0.5), __fabelica(preview(title = "Voltage over the level", x = "Gauge pressure in bar", y = "Pin in V", curves = {"pressure: s.Gauge, s.Pin"})));
    end PressureSensor;

    model CurrentShunt "A transmitter's 4 to 20 mA across 150 Ohm: 0.6 to 3.0 V at the pin"
      inner Modelica.Fluid.System system;
      Automation.Instrumentation.Transmitter t(U = 10*time, RangeLow = 0, RangeHigh = 100);
      Electronics.CurrentShunt s;
    equation
      connect(t.Current, s.Current);
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Voltage over the current", x = "Current in mA", y = "Pin in V", curves = {"shunt: s.Current, s.Pin"})));
    end CurrentShunt;

    model LED "A red LED with 330 Ohm, its pin's duty from 0 to 100 %: its mean current rises with the duty, linearly (a PWM's), to 3.4 mA"
      inner Modelica.Fluid.System system;
      Electronics.LED l(Pin = 0.33*time);
    equation
      annotation(experiment(StopTime = 10, Interval = 0.05), __fabelica(preview(title = "Current over the duty", x = "Duty in %", y = "Current in mA", curves = {"LED: 100*l.Duty, l.Current"})));
    end LED;

    model Relay "The coil on from 1 to 3 s with a gap of 3 ms at 2 s, and for 5 ms at 4 s: the contact closes 10 ms late and opens 5 ms late; the gap, shorter than its release, leaves it closed; the short pulse closes nothing"
      inner Modelica.Fluid.System system;
      Electronics.Relay r(Pin = if time > 1 and time < 2 or time > 2.003 and time < 3 or time > 4 and time < 4.005 then 3.3 else 0);
    equation
      annotation(experiment(StopTime = 5, Interval = 0.001), __fabelica(preview(title = "Contact", x = "Time in s", y = "Pin in V, P in kW", curves = {"Pin: time, r.Pin", "P: time, r.P"})));
    end Relay;

    model Servo "Its PWM's pulses (as the pin's mean over the period) of 1 ms, 2 ms from 0.5 s, 1.5 ms from 1 s, none from 1.5 s: 0, 180 and 90 degrees, each reached at 600 deg/s; without pulses it stays, a few degrees on"
      inner Modelica.Fluid.System system;
      Electronics.Servo s(Pin = 3.3*(if time < 0.5 then 0.001 elseif time < 1 then 0.002 elseif time < 1.5 then 0.0015 else 0)/0.02);
    equation
      annotation(experiment(StopTime = 2, Interval = 0.001), __fabelica(preview(title = "Angle", x = "Time in s", y = "Angle in degrees", curves = {"Angle: time, s.Angle"})));
    end Servo;

    model PWMDriver "Duty 50 % from 1 s, 100 % from 3 s, a 50 W load: its power at once, a motor's speed through its lag of 0.5 s"
      inner Modelica.Fluid.System system;
      Electronics.PWMDriver d(Pin = if time < 1 then 0 elseif time < 3 then 1.65 else 3.3);
    equation
      annotation(experiment(StopTime = 5, Interval = 0.01), __fabelica(preview(title = "Power and speed", x = "Time in s", y = "P in W, Speed in %", curves = {"P: time, 1000*d.P", "Speed: time, d.Speed"})));
    end PWMDriver;
  end Previews;
  annotation(version = "0.12.0", uses(Modelica(version = "4.1.0")));
end Fabelica;
