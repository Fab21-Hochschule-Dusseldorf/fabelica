model ThirdOrderLoop "Control loop on a third-order plant: three first-order lags in series (8 s, 5 s, 3 s, gain 1, all in %), a PI controller with its output limited to 0..100 %, a load disturbance entering before the last lag. The operator gives the set point; the plant starts cold at 0 %"
  Fabelica.Interfaces.RealInput SP(start = 50, min = 0, max = 80) "Set point in % (operator, 0..80 %)" annotation(Placement(transformation(origin = {-120, 0}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput LOAD(start = 0, min = -10, max = 10) "Load disturbance in % (-10..10 %)" annotation(Placement(transformation(origin = {40, 40}, extent = {{-2, -2}, {2, 2}}, rotation = -90)));
  Fabelica.Automation.Control.PIDController tic(Kp = 1.5, Tn = 14, YMin = 0, YMax = 100) "PI controller" annotation(Placement(transformation(origin = {-70, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Continuous.FirstOrder lag1(k = 1, T = 8, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0) "First lag, 8 s" annotation(Placement(transformation(origin = {-30, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Continuous.FirstOrder lag2(k = 1, T = 5, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0) "Second lag, 5 s" annotation(Placement(transformation(origin = {0, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Add load "The load adds to the second lag's output" annotation(Placement(transformation(origin = {40, 0}, extent = {{-8, -8}, {8, 8}})));
  Modelica.Blocks.Continuous.FirstOrder lag3(k = 1, T = 3, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0) "Third lag, 3 s: the process value" annotation(Placement(transformation(origin = {75, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput PV "Process value in %" annotation(Placement(transformation(origin = {110, 0}, extent = {{-2, -2}, {2, 2}})));
  discrete Real spSeen(start = 0, fixed = true) "The set point as the last check saw it (the plant starts at 0 %)";
  Boolean spMoved(start = false, fixed = true) "The set point moved since the check before (every 0.5 s)";
  Fabelica.Automation.Requirements.InRange outputLimits(Min = 0, Max = 100) "The controller's output within 0..100 %" annotation(Placement(transformation(origin = {-70, -60}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.InRange pvRange(Min = -10, Max = 110) "The process value within -10..110 %" annotation(Placement(transformation(origin = {-20, -60}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.InRange overshoot(Max = 90) "The process value never above 90 % (set points up to 80 %)" annotation(Placement(transformation(origin = {30, -60}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.Settles settles(Time = 60, Tolerance = 1, Trigger = spMoved) "Within 1 % of the set point 60 s after it moved, until it moves again" annotation(Placement(transformation(origin = {80, -60}, extent = {{-20, -20}, {20, 20}})));
equation
  when sample(0, 0.5) then
    spMoved = abs(SP - pre(spSeen)) > 0.1;
    spSeen = SP;
  end when;
  connect(SP, tic.SP) annotation(Line(points = {{-120, 0}, {-100, 0}, {-100, 6}, {-81, 6}}, color = {0, 0, 127}));
  connect(lag3.y, tic.PV) annotation(Line(points = {{86, 0}, {95, 0}, {95, 25}, {-90, 25}, {-90, -6}, {-81, -6}}, color = {0, 0, 127}));
  connect(tic.Y, lag1.u) annotation(Line(points = {{-59, 0}, {-42, 0}}, color = {0, 0, 127}));
  connect(lag1.y, lag2.u) annotation(Line(points = {{-19, 0}, {-12, 0}}, color = {0, 0, 127}));
  connect(lag2.y, load.u1) annotation(Line(points = {{11, 0}, {20, 0}, {20, 5}, {30, 5}}, color = {0, 0, 127}));
  connect(LOAD, load.u2) annotation(Line(points = {{40, 40}, {40, 20}, {25, 20}, {25, -5}, {30, -5}}, color = {0, 0, 127}));
  connect(load.y, lag3.u) annotation(Line(points = {{49, 0}, {63, 0}}, color = {0, 0, 127}));
  connect(lag3.y, PV) annotation(Line(points = {{86, 0}, {110, 0}}, color = {0, 0, 127}));
  connect(tic.Y, outputLimits.U) annotation(Line(points = {{-59, 0}, {-50, 0}, {-50, -30}, {-100, -30}, {-100, -54}, {-92, -54}}, color = {0, 0, 127}));
  connect(lag3.y, pvRange.U) annotation(Line(points = {{86, 0}, {95, 0}, {95, -35}, {-45, -35}, {-45, -54}, {-42, -54}}, color = {0, 0, 127}));
  connect(lag3.y, overshoot.U) annotation(Line(points = {{86, 0}, {95, 0}, {95, -35}, {5, -35}, {5, -54}, {8, -54}}, color = {0, 0, 127}));
  connect(lag3.y, settles.U) annotation(Line(points = {{86, 0}, {95, 0}, {95, -35}, {55, -35}, {55, -68}, {58, -68}}, color = {0, 0, 127}));
  connect(SP, settles.Reference) annotation(Line(points = {{-120, 0}, {-110, 0}, {-110, -90}, {50, -90}, {50, -60}, {58, -60}}, color = {0, 0, 127}));
  annotation(experiment(StopTime = 400, Interval = 0.1));
end ThirdOrderLoop;
