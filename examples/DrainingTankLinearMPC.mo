model DrainingTankLinearMPC "Level of a draining tank, as DrainingTank, held by a linear model predictive controller instead of its PI controller: its model the tank's linearization at a level of 0.5 m, its state the level's distance from it (dh/dt = -0.0141 h + 0.0004 (u - 35.36), the outlet's square root made a straight line there), a cycle of 1 s, a minute ahead in three moves. Its observer estimates the second inflow as a disturbance beside the pump. The proof follows the controller's plan through its sweeps, step by step: both requirements proven over the first 10 s; for all time, the second inflow anywhere within +-0.002 m3/s at every step, z3 does not decide its guesses in its time"
  Modelica.Blocks.Continuous.Integrator level(k = 1/0.5, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0.4) "The tank: its level from what flows in and out, 0.5 m2" annotation(Placement(transformation(origin = {50, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Sqrt root "The outlet's flow goes with the level's square root" annotation(Placement(transformation(origin = {75, -30}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Gain outlet(k = 0.01) "The outlet: 0.01 m3/s at 1 m" annotation(Placement(transformation(origin = {40, -50}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
  Modelica.Blocks.Math.Gain pump(k = 0.02/100) "The pump: 0.02 m3/s at 100 %" annotation(Placement(transformation(origin = {-20, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Add3 inflow(k3 = -1) "What flows in: the pump's and the second inflow, less the outlet's, m3/s" annotation(Placement(transformation(origin = {15, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Predictive.LinearMPC lic(States = 1, A = [-0.0141421], B = {0.0004}, C = {1}, D = 0, U0 = 35.36, Y0 = 0.5, Ts = 1, Horizon = 60) "Linear model predictive level controller: its model the tank's linearization at 0.5 m, a cycle of 1 s, a minute ahead" annotation(Placement(transformation(origin = {-62, 0}, extent = {{-16, -10}, {16, 10}})));
  Fabelica.Interfaces.RealInput SP(start = 0.5, min = 0.2, max = 0.8) "Set point, m" annotation(Placement(transformation(origin = {-100, 4}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput QD(start = 0, min = -0.004, max = 0.004) "A second inflow, m3/s (negative: drawn off)" annotation(Placement(transformation(origin = {-10, 25}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Automation.Requirements.InRange inBand(Min = 0.3, Max = 0.7) "The level between 0.3 and 0.7 m" annotation(Placement(transformation(origin = {115, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.InRange pumpFree(Min = 1, Max = 99) "The pump never at its limits, between 1 and 99 %" annotation(Placement(transformation(origin = {-20, -50}, extent = {{-20, -20}, {20, 20}})));
equation
  connect(SP, lic.SP) annotation(Line(points = {{-100, 4}, {-79.625, 4}}));
  connect(level.y, lic.PV) annotation(Line(points = {{61, 0}, {63, 0}, {63, -12}, {-84, -12}, {-84, -4}, {-79.625, -4}}));
  connect(lic.Y, pump.u) annotation(Line(points = {{-44.375, 0}, {-32, 0}}));
  connect(pump.y, inflow.u2) annotation(Line(points = {{-9, 0}, {3, 0}}));
  connect(QD, inflow.u1) annotation(Line(points = {{-10, 25}, {0, 25}, {0, 8}, {3, 8}}));
  connect(outlet.y, inflow.u3) annotation(Line(points = {{29, -50}, {1, -50}, {1, -11}, {0, -11}, {0, -8}, {3, -8}}));
  connect(inflow.y, level.u) annotation(Line(points = {{26, 0}, {38, 0}}));
  connect(level.y, root.u) annotation(Line(points = {{61, 0}, {63, 0}, {63, -19}, {60, -19}, {60, -30}, {63, -30}}));
  connect(root.y, outlet.u) annotation(Line(points = {{86, -30}, {88, -30}, {88, -50}, {52, -50}}));
  connect(level.y, inBand.U) annotation(Line(points = {{61, 0}, {90.5, 0}, {90.5, 6}, {93, 6}}));
  connect(lic.Y, pumpFree.U) annotation(Line(points = {{-44.375, 0}, {-43, 0}, {-43, -44}, {-42, -44}}));
  annotation(experiment(StopTime = 1200, Interval = 1));
end DrainingTankLinearMPC;
