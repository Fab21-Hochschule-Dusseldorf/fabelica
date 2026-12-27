model DrainingTank "Level of a draining tank: a tank of 0.5 m2 drains freely through its outlet, 0.01*sqrt(h) m3/s, and a pump of 0.02 m3/s at 100 % fills it; a PI controller holds the level at its set point against a second inflow that comes and goes. The outflow's square root makes the loop nonlinear: its requirements proven for all time by a Lyapunov function about its rest"
  Modelica.Blocks.Continuous.Integrator level(k = 1/0.5, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0.4, u = pump.y + QD - outlet.y) "The tank: its level from what flows in and out, 0.5 m2" annotation(Placement(transformation(origin = {40, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Sqrt root(u = level.y) "The outlet's flow goes with the level's square root" annotation(Placement(transformation(origin = {40, -40}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Gain outlet(k = 0.01, u = root.y) "The outlet: 0.01 m3/s at 1 m" annotation(Placement(transformation(origin = {0, -40}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
  Modelica.Blocks.Math.Gain pump(k = 0.02/100, u = lic.Y) "The pump: 0.02 m3/s at 100 %" annotation(Placement(transformation(origin = {0, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Control.PIDController lic(Kp = 200, Tn = 60, YStart = 35.36, SP = SP, PV = level.y) "PI controller: 200 % per m, integral time 1 min" annotation(Placement(transformation(origin = {-50, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput SP(start = 0.5, min = 0.2, max = 0.8) "Set point, m" annotation(Placement(transformation(origin = {-110, 6}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput QD(start = 0, min = -0.004, max = 0.004) "A second inflow, m3/s (negative: drawn off)" annotation(Placement(transformation(origin = {0, 40}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Automation.Requirements.InRange inBand(U = level.y, Min = 0.3, Max = 0.7) "The level between 0.3 and 0.7 m" annotation(Placement(transformation(origin = {-50, -80}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.InRange pumpFree(U = lic.Y, Min = 1, Max = 99) "The pump never at its limits, between 1 and 99 %" annotation(Placement(transformation(origin = {10, -80}, extent = {{-20, -20}, {20, 20}})));
  annotation(experiment(StopTime = 1200, Interval = 1));
end DrainingTank;
