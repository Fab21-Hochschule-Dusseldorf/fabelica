model DrainingTank "Level of a draining tank: a tank of 0.5 m2 drains freely through its outlet, 0.01*sqrt(h) m3/s, and a pump of 0.02 m3/s at 100 % fills it; a PI controller holds the level at its set point against a second inflow that comes and goes. The outflow's square root makes the loop nonlinear: its requirements proven for all time by a Lyapunov function about its rest"
  Modelica.Blocks.Continuous.Integrator level(k = 1/0.5, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0.4) "The tank: its level from what flows in and out, 0.5 m2" annotation(Placement(transformation(origin = {50, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Sqrt root "The outlet's flow goes with the level's square root" annotation(Placement(transformation(origin = {75, -30}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Gain outlet(k = 0.01) "The outlet: 0.01 m3/s at 1 m" annotation(Placement(transformation(origin = {40, -50}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
  Modelica.Blocks.Math.Gain pump(k = 0.02/100) "The pump: 0.02 m3/s at 100 %" annotation(Placement(transformation(origin = {-20, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Add3 inflow(k3 = -1) "What flows in: the pump's and the second inflow, less the outlet's, m3/s" annotation(Placement(transformation(origin = {15, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Control.PIDController lic(Kp = 200, Tn = 60, YStart = 35.36) "PI controller: 200 % per m, integral time 1 min" annotation(Placement(transformation(origin = {-60, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput SP(start = 0.5, min = 0.2, max = 0.8) "Set point, m" annotation(Placement(transformation(origin = {-100, 4}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput QD(start = 0, min = -0.004, max = 0.004) "A second inflow, m3/s (negative: drawn off)" annotation(Placement(transformation(origin = {-10, 25}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Automation.Requirements.InRange inBand(Min = 0.3, Max = 0.7) "The level between 0.3 and 0.7 m" annotation(Placement(transformation(origin = {115, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.InRange pumpFree(Min = 1, Max = 99) "The pump never at its limits, between 1 and 99 %" annotation(Placement(transformation(origin = {-20, -50}, extent = {{-20, -20}, {20, 20}})));
equation
  connect(SP, lic.SP) annotation(Line(points = {{-100, 4}, {-71, 4}}));
  connect(level.y, lic.PV) annotation(Line(points = {{61, 0}, {63, 0}, {63, -12}, {-72.75, -12}, {-72.75, 0}, {-71, 0}}));
  connect(lic.Y, pump.u) annotation(Line(points = {{-49, 0}, {-32, 0}}));
  connect(pump.y, inflow.u2) annotation(Line(points = {{-9, 0}, {3, 0}}));
  connect(QD, inflow.u1) annotation(Line(points = {{-10, 25}, {0, 25}, {0, 8}, {3, 8}}));
  connect(outlet.y, inflow.u3) annotation(Line(points = {{29, -50}, {1, -50}, {1, -11}, {0, -11}, {0, -8}, {3, -8}}));
  connect(inflow.y, level.u) annotation(Line(points = {{26, 0}, {38, 0}}));
  connect(level.y, root.u) annotation(Line(points = {{61, 0}, {63, 0}, {63, -19}, {60, -19}, {60, -30}, {63, -30}}));
  connect(root.y, outlet.u) annotation(Line(points = {{86, -30}, {88, -30}, {88, -50}, {52, -50}}));
  connect(level.y, inBand.U) annotation(Line(points = {{61, 0}, {90.5, 0}, {90.5, 6}, {93, 6}}));
  connect(lic.Y, pumpFree.U) annotation(Line(points = {{-49, 0}, {-47.25, 0}, {-47.25, -44}, {-42, -44}}));
  annotation(experiment(StopTime = 1200, Interval = 1));
end DrainingTank;
