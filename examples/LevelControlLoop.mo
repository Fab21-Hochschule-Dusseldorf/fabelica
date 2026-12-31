model LevelControlLoop "Level control through a 4-20 mA loop: LevelControl with its controller's output to the feed valve through an analog output link (fabelica#43), simulated as a current loop: 2000 m of 0.5 mm2 cable and a positioner of 1000 Ohm cap the current at 18.4 mA, the valve at 90 %"
  inner Modelica.Fluid.System system "Gravity, ambient: for Modelica.Fluid" annotation(Placement(transformation(origin = {-100, 66}, extent = {{-4, -4}, {4, 4}})));
  Fabelica.Process.Net.PressureBoundary feed(Pressure = 3, Temperature = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Feed at 3 bar" annotation(Placement(transformation(origin = {-100, 30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.ControlValve v101(Kvs = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Feed valve, positioned by the controller" annotation(Placement(transformation(origin = {-70, 30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Vessels.StorageTank tank(Volume = 2, ShellLength = 2, NumberOfPorts = 2, PortHeights = {1.5, 0}, LevelStart = 50, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "2 m tank: the feed at 1.5 m, the outlet at its bottom" annotation(Placement(transformation(origin = {-20, 21}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Process.Measurements.LevelIndicator lt101 "Its level in m" annotation(Placement(transformation(origin = {12, 13}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Continuous.LimPID lic101(controllerType = Modelica.Blocks.Types.SimpleController.PI, k = 200, Ti = 200, yMax = 100, yMin = 0) "Level controller: PI, its output the feed valve's position in %" annotation(Placement(transformation(origin = {-40, 70}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
  Fabelica.Process.Valves.ControlValve v102(Kvs = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Outlet valve: its position the disturbance" annotation(Placement(transformation(origin = {35, -30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Net.PressureBoundary sink(Pressure = 1, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Outlet at the ambient 1 bar" annotation(Placement(transformation(origin = {85, -30}, extent = {{10, -10}, {-10, 10}})));
  Fabelica.Process.Net.NetMedium water(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The fluid net's medium: written into each of its components" annotation(Placement(transformation(origin = {65, -18}, extent = {{-6, -6}, {6, 6}})));
  Fabelica.Interfaces.RealInput LIC101_SP(start = 1, min = 0, max = 1.9) "Level set point in m" annotation(Placement(transformation(origin = {-5, 70}, extent = {{-2, -2}, {2, 2}}, rotation = 180)));
  Fabelica.Interfaces.RealInput V102_Y(start = 50, min = 0, max = 100) "Outlet valve position in %: the disturbance" annotation(Placement(transformation(origin = {35, -10}, extent = {{-2, -2}, {2, 2}}, rotation = -90)));
  Fabelica.Interfaces.RealOutput LT101_PV "Level in m" annotation(Placement(transformation(origin = {31, 17}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Automation.Instrumentation.OutputLoop fv101(Level = Fabelica.Automation.Instrumentation.LinkLevel.Loop, CableLength = 2000, CrossSection = 0.5, Burden = 1000) "FV101: the controller's output to the feed valve's positioner, 4-20 mA from the PLC's output card, as a current loop" annotation(Placement(transformation(origin = {-78, 70}, extent = {{10, -10}, {-10, 10}})));
equation
  connect(feed.A, v101.A) annotation(Line(points = {{-90, 30}, {-80, 30}}, color = {168, 123, 0}, thickness = 1));
  connect(v101.B, tank.N[1]) annotation(Line(points = {{-60, 30}, {-38, 30}}, color = {168, 123, 0}, thickness = 1));
  connect(tank.N[2], v102.A) annotation(Line(points = {{-38, 3}, {-38, -30}, {25, -30}}, color = {168, 123, 0}, thickness = 1));
  connect(v102.B, sink.A) annotation(Line(points = {{45, -30}, {75, -30}}, color = {168, 123, 0}, thickness = 1));
  connect(water.A, sink.A) annotation(Line(points = {{65, -24}, {65, -30}, {75, -30}}, color = {168, 123, 0}, thickness = 1));
  connect(tank.M[1], lt101.Measure) annotation(Line(points = {{-2, 3}, {12, 3}}, color = {37, 99, 235}));
  connect(lt101.PV, LT101_PV) annotation(Line(points = {{23, 17}, {31, 17}}, color = {37, 99, 235}));
  connect(LIC101_SP, lic101.u_s) annotation(Line(points = {{-5, 70}, {-28, 70}}, color = {0, 0, 127}));
  connect(lt101.PV, lic101.u_m) annotation(Line(points = {{23, 17}, {26, 17}, {26, 90}, {-40, 90}, {-40, 82}}, color = {0, 0, 127}));
  connect(lic101.y, fv101.U) annotation(Line(points = {{-51, 70}, {-68, 70}}, color = {0, 0, 127}), __fabelica(analysis = "loop"));
  connect(fv101.Y, v101.Position) annotation(Line(points = {{-88, 70}, {-92, 70}, {-92, 50}, {-70, 50}, {-70, 38}}, color = {0, 0, 127}));
  connect(V102_Y, v102.Position) annotation(Line(points = {{35, -10}, {35, -22}}, color = {37, 99, 235}));
  annotation(experiment(StopTime = 1800, Interval = 0.5));
end LevelControlLoop;
