model ApcTank "A tank for an APC beside it: its feed valve's position V201_POS (the APC's manipulated variable) and its outlet valve's V202_POS (a measured disturbance) come in, its level LT201_PV (the controlled variable) goes out; ApcTank.apc beside it is its APC file"
  inner Modelica.Fluid.System system "Gravity, ambient: for Modelica.Fluid" annotation(Placement(transformation(origin = {-130, 110}, extent = {{-4, -4}, {4, 4}})));
  Fabelica.Process.Net.NetMedium water(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The fluid net's medium: written into each of its components" annotation(Placement(transformation(origin = {110, 40}, extent = {{-6, -6}, {6, 6}})));
  Fabelica.Process.Net.PressureBoundary feed2(Pressure = 3, Temperature = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Feed at 3 bar" annotation(Placement(transformation(origin = {-110, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.ControlValve v201(Kvs = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Feed valve, positioned by the APC" annotation(Placement(transformation(origin = {-80, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Vessels.StorageTank t201(Volume = 2, ShellLength = 2, NumberOfPorts = 2, PortHeights = {1.5, 0}, LevelStart = 50, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The same tank" annotation(Placement(transformation(origin = {-30, -70}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Process.Measurements.LevelIndicator lt201 "Its level in m" annotation(Placement(transformation(origin = {20, -70}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.ControlValve v202(Kvs = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Outlet valve" annotation(Placement(transformation(origin = {40, -100}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Net.PressureBoundary sink2(Pressure = 1, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Outlet at the ambient 1 bar" annotation(Placement(transformation(origin = {80, -100}, extent = {{10, -10}, {-10, 10}})));
  Fabelica.Interfaces.RealInput V201_POS(start = 30, min = 0, max = 100) "Feed valve position in %: the APC's manipulated variable" annotation(Placement(transformation(origin = {-110, -30}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput V202_POS(start = 50, min = 0, max = 100) "Outlet valve position in %: a disturbance, measured" annotation(Placement(transformation(origin = {110, -80}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput LT201_PV "Tank T201's level in m: the APC's controlled variable" annotation(Placement(transformation(origin = {45, -66}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(water.A, sink2.A) annotation(Line(points = {{110, 34}, {110, -100}, {70, -100}}));
  connect(V201_POS, v201.Position) annotation(Line(points = {{-110, -30}, {-80, -30}, {-80, -52}}));
  connect(V202_POS, v202.Position) annotation(Line(points = {{110, -80}, {40, -80}, {40, -92}}));
  connect(feed2.A, v201.A) annotation(Line(points = {{-100, -60}, {-90, -60}}));
  connect(v201.B, t201.N[1]) annotation(Line(points = {{-70, -60}, {-52, -60}, {-52, -61}, {-48, -61}}));
  connect(t201.N[2], v202.A) annotation(Line(points = {{-48, -88}, {-50, -88}, {-50, -100}, {30, -100}}));
  connect(v202.B, sink2.A) annotation(Line(points = {{50, -100}, {70, -100}}));
  connect(t201.M[1], lt201.Measure) annotation(Line(points = {{-12, -88}, {20, -88}, {20, -80}}));
  connect(lt201.PV, LT201_PV) annotation(Line(points = {{31, -66}, {42.5, -66}, {42.5, -68.5}, {47.5, -68.5}, {47.5, -66}, {45, -66}}));
  annotation(experiment(StopTime = 2000, Interval = 1));
end ApcTank;
