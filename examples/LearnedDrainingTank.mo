model LearnedDrainingTank "Level of a draining tank, as DrainingTank, with a learned correction of its PI controller's output, at most 3 %, trained in the Learn tab (its task comes along). Its requirements are proven for all time with the weights it has: the proof takes the correction anywhere within the bound its network's own arithmetic gives it, a disturbance like the second inflow, not a value it would have to follow through the network. Train it again, prove it again; with a limit of 4 % the proof no longer closes. What depends on what the network computes, not on its bound, is not proven this way: the pump's command kept off its limits, a Settles"
  Modelica.Blocks.Continuous.Integrator level(k = 1/0.5, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0.4) "The tank: its level from what flows in and out, 0.5 m2" annotation(Placement(transformation(origin = {50, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Sqrt root "The outlet's flow goes with the level's square root" annotation(Placement(transformation(origin = {75, -30}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Gain outlet(k = 0.01) "The outlet: 0.01 m3/s at 1 m" annotation(Placement(transformation(origin = {40, -50}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
  Modelica.Blocks.Math.Gain pump(k = 0.02/100) "The pump: 0.02 m3/s at 100 %" annotation(Placement(transformation(origin = {-20, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Add3 inflow(k3 = -1) "What flows in: the pump's and the second inflow, less the outlet's, m3/s" annotation(Placement(transformation(origin = {15, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Control.PIDController lic(Kp = 200, Tn = 60, YStart = 35.36) "PI controller: 200 % per m, integral time 1 min" annotation(Placement(transformation(origin = {-115, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Learned.MLPController learned(NIn = 2, H1 = 4, H2 = 4, Ts = 1, ResidualMax = 3, YMin = 0, YMax = 100, X = {level.y - SP, lic.Y}, XMean = {0, 35}, XScale = {0.1, 20}, W1 = {{-3.50667, 2.155}, {1.22367, 1.6385}, {2.24396, -4.09149}, {-0.639751, -1.8956}}, B1 = {0.443264, 0.110006, 0.537105, 1.53407}, W2 = {{3.077, 0.698435, -1.2684, -2.61075}, {1.82488, -0.266541, -0.863212, 3.21837}, {-0.66412, -3.73127, 1.85831, 2.48879}, {1.2062, -2.87747, -0.4558, 1.40592}}, B2 = {-0.661954, -0.368895, -0.643574, -1.74331}, W3 = {5.09191, 1.51379, -0.614224, -0.498217}, B3 = 0.069676) "A learned correction of the PI's output, at most 3 %: it sees the level's distance from its set point and the PI's output" annotation(Placement(transformation(origin = {-65, 20}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput SP(start = 0.5, min = 0.2, max = 0.8) "Set point, m" annotation(Placement(transformation(origin = {-150, 4}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput QD(start = 0, min = -0.004, max = 0.004) "A second inflow, m3/s (negative: drawn off)" annotation(Placement(transformation(origin = {-10, 25}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Automation.Requirements.InRange inBand(Min = 0.3, Max = 0.7) "The level between 0.3 and 0.7 m" annotation(Placement(transformation(origin = {115, 0}, extent = {{-20, -20}, {20, 20}})));
equation
  connect(SP, lic.SP) annotation(Line(points = {{-150, 4}, {-126, 4}}));
  connect(level.y, lic.PV) annotation(Line(points = {{61, 0}, {63, 0}, {63, -11}, {-127.75, -11}, {-127.75, 0}, {-126, 0}}));
  connect(lic.Y, learned.Baseline) annotation(Line(points = {{-104, 0}, {-77.75, 0}, {-77.75, 16}, {-76, 16}}));
  connect(learned.Y, pump.u) annotation(Line(points = {{-54, 20}, {-36, 20}, {-36, 0}, {-32, 0}}));
  connect(pump.y, inflow.u2) annotation(Line(points = {{-9, 0}, {3, 0}}));
  connect(QD, inflow.u1) annotation(Line(points = {{-10, 25}, {-4, 25}, {-4, 8}, {3, 8}}));
  connect(outlet.y, inflow.u3) annotation(Line(points = {{29, -50}, {0, -50}, {0, -8}, {3, -8}}));
  connect(inflow.y, level.u) annotation(Line(points = {{26, 0}, {38, 0}}));
  connect(level.y, root.u) annotation(Line(points = {{61, 0}, {63, 0}, {63, -19}, {60, -19}, {60, -30}, {63, -30}}));
  connect(root.y, outlet.u) annotation(Line(points = {{86, -30}, {88, -30}, {88, -50}, {52, -50}}));
  connect(level.y, inBand.U) annotation(Line(points = {{61, 0}, {90.5, 0}, {90.5, 6}, {93, 6}}));
  annotation(experiment(StopTime = 1200, Interval = 1));
end LearnedDrainingTank;
