model LevelLoopPEA "A level control loop of a PEA: a PIDCtrl on an AnaVlv (VDI/VDE/NAMUR 2658-3), its set point and modes from the POL"
  inner Modelica.Fluid.System system "Gravity, ambient: for Modelica.Fluid" annotation(Placement(transformation(origin = {-100, 66}, extent = {{-4, -4}, {4, 4}})));
  Fabelica.Process.Net.NetMedium water(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The fluid net's medium: written into each of its components" annotation(Placement(transformation(origin = {95, 42}, extent = {{-6, -6}, {6, 6}})));
  Fabelica.Process.Net.PressureBoundary feed(Pressure = 3, Temperature = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Feed at 3 bar" annotation(Placement(transformation(origin = {-100, 30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.ControlValve v301(Kvs = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Feed valve" annotation(Placement(transformation(origin = {-70, 30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Drives.ValvePositioner v301_ACT "Its positioner" annotation(Placement(transformation(origin = {-70, 48}, extent = {{-7, -7}, {7, 7}})));
  Fabelica.Process.Vessels.StorageTank tank(Volume = 2, ShellLength = 2, NumberOfPorts = 2, PortHeights = {1.8, 0}, LevelStart = 25, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "2 m tank of 1 m2: fed at 1.8 m, drained at its bottom" annotation(Placement(transformation(origin = {-20, 20}, extent = {{-18, -18}, {18, 18}})));
  Fabelica.Process.Measurements.LevelIndicator lt301 "Level transmitter" annotation(Placement(transformation(origin = {12, 13}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.ControlValve v302(Kvs = 30, Position = 100, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Outlet, open: the tank drains by its level" annotation(Placement(transformation(origin = {40, -20}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Net.PressureBoundary sink(Pressure = 1, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Outlet at the ambient 1 bar" annotation(Placement(transformation(origin = {80, -20}, extent = {{10, -10}, {-10, 10}})));
  Fabelica.Automation.MTP.PIDCtrl LIC301(Ts = 0.5, Kp = 100, Tn = 500, YStart = 30, SourceAtStart = Fabelica.Automation.MTP.Types.Man, SPStart = 1, SPMin = 0.2, SPMax = 1.7, ScaleMax = 2, Unit = Fabelica.Automation.MTP.Types.Unit.m, SPMan = if time < 299.9 then 1 else 1.4, StateOpOp = time > 599.9 and time < 600.4, MVMan = 10, StateAutOp = time > 799.9 and time < 800.4, Ti = if time < 799.9 then 500 else 200) "The level controller: 100 % of the valve per m, Ti 500 s; the POL sets 1 m, 1.4 m from 300 s, runs it by hand at 10 % from 600 s and back in Automatic from 800 s, Ti 200 s then" annotation(Placement(transformation(origin = {-20, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.MTP.AnaVlv V301(Ts = 0.5, OpenAut = true) "The feed valve: open, on the controller's MV" annotation(Placement(transformation(origin = {20, -60}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(feed.A, v301.A) annotation(Line(points = {{-90, 30}, {-80, 30}}, color = {168, 123, 0}, thickness = 1));
  connect(v301.B, tank.N[1]) annotation(Line(points = {{-60, 30}, {-40, 30}, {-40, 33}, {-36.25, 33}}, color = {168, 123, 0}, thickness = 1));
  connect(tank.N[2], v302.A) annotation(Line(points = {{-36.25, 3.75}, {-38.125, 3.75}, {-38.125, -20}, {30, -20}}, color = {168, 123, 0}, thickness = 1));
  connect(v302.B, sink.A) annotation(Line(points = {{50, -20}, {70, -20}}, color = {168, 123, 0}, thickness = 1));
  connect(water.A, sink.A) annotation(Line(points = {{95, 36}, {95, -14}, {68, -14}, {68, -20}, {70, -20}}, color = {168, 123, 0}, thickness = 1));
  connect(tank.M[1], lt301.Measure) annotation(Line(points = {{-3.75, 3.75}, {5.5, 3.75}, {5.5, 1}, {12, 1}, {12, 3}}, color = {37, 99, 235}));
  connect(v301_ACT.Y, v301.Position) annotation(Line(points = {{-70, 43.125}, {-70, 38}}, color = {37, 99, 235}));
  connect(lt301.PV, LIC301.PV) annotation(Line(points = {{23, 17}, {24.75, 17}, {24.75, -53}, {-32.75, -53}, {-32.75, -56}, {-31, -56}}, color = {37, 99, 235}));
  connect(LIC301.MV, V301.PosInt) annotation(Line(points = {{-9, -60}, {5.5, -60}, {5.5, -61.5}, {9, -61.5}}, color = {37, 99, 235}));
  connect(V301.Pos, v301_ACT.Value) annotation(Line(points = {{31, -55.5}, {32.75, -55.5}, {32.75, -25}, {-82, -25}, {-82, 51.125}, {-77.75, 51.125}}, color = {37, 99, 235}));
  annotation(experiment(StopTime = 1600, Interval = 0.5));
end LevelLoopPEA;
