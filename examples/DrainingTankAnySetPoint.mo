model DrainingTankAnySetPoint "Level of a draining tank at any set point: the draining tank of DrainingTank, its PI controller holding the level at a set point anywhere from 0.3 to 0.7 m. A Lyapunov function about the rest that set point sets, given as a block, is kept at its level by every step; the level stays between 0.05 and 0.95 m for all time"
  Modelica.Blocks.Continuous.Integrator level(k = 1/0.5, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0.5) "The tank: its level from what flows in and out, 0.5 m2" annotation(Placement(transformation(origin = {50, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Sqrt root "The outlet's flow goes with the level's square root" annotation(Placement(transformation(origin = {75, -30}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Gain outlet(k = 0.01) "The outlet: 0.01 m3/s at 1 m" annotation(Placement(transformation(origin = {40, -50}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
  Modelica.Blocks.Math.Gain pump(k = 0.02/100) "The pump: 0.02 m3/s at 100 %" annotation(Placement(transformation(origin = {-20, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Add3 inflow(k3 = -1) "What flows in: the pump's and the second inflow, less the outlet's, m3/s" annotation(Placement(transformation(origin = {15, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Control.PIDController lic(Kp = 200, Tn = 60, YStart = 35.36) "PI controller: 200 % per m, integral time 1 min" annotation(Placement(transformation(origin = {-60, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput SP(start = 0.5, min = 0.2, max = 0.8) "Set point, m" annotation(Placement(transformation(origin = {-100, 4}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput QD(start = 0, min = -0.004, max = 0.004) "A second inflow, m3/s (negative: drawn off)" annotation(Placement(transformation(origin = {-10, 25}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Automation.Requirements.InRange inBand(Min = 0.05, Max = 0.95) "The level between 0.05 and 0.95 m" annotation(Placement(transformation(origin = {115, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.LyapunovFunction lyap(V = 641.76*(level.y - SP)^2 - 6.25*(level.y - SP)*(lic.integral - 50*sqrt(SP)) + 0.16527*(lic.integral - 50*sqrt(SP))^2, Level = 30) "About the rest the set point sets: the level's error and the integral part's, 50*sqrt(SP) % at rest" annotation(Placement(transformation(origin = {115, -50}, extent = {{-20, -20}, {20, 20}})));
equation
  connect(SP, lic.SP) annotation(Line(points = {{-100, 4}, {-71, 4}}));
  connect(level.y, lic.PV) annotation(Line(points = {{61, 0}, {63, 0}, {63, -11}, {-72.75, -11}, {-72.75, 0}, {-71, 0}}));
  connect(lic.Y, pump.u) annotation(Line(points = {{-49, 0}, {-32, 0}}));
  connect(pump.y, inflow.u2) annotation(Line(points = {{-9, 0}, {3, 0}}));
  connect(QD, inflow.u1) annotation(Line(points = {{-10, 25}, {-4, 25}, {-4, 8}, {3, 8}}));
  connect(outlet.y, inflow.u3) annotation(Line(points = {{29, -50}, {0, -50}, {0, -8}, {3, -8}}));
  connect(inflow.y, level.u) annotation(Line(points = {{26, 0}, {38, 0}}));
  connect(level.y, root.u) annotation(Line(points = {{61, 0}, {63, 0}, {63, -19}, {60, -19}, {60, -30}, {63, -30}}));
  connect(root.y, outlet.u) annotation(Line(points = {{86, -30}, {88, -30}, {88, -50}, {52, -50}}));
  connect(level.y, inBand.U) annotation(Line(points = {{61, 0}, {90.5, 0}, {90.5, 6}, {93, 6}}));
  annotation(experiment(StopTime = 1200, Interval = 1));
end DrainingTankAnySetPoint;
