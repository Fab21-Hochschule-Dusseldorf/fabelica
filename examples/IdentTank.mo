model IdentTank "A tank whose valves and measurement are not known well: their Kvs and the measurement's dead time marked to estimate (≈), fitted to IdentTankTwin's run in the Identification tab"
  inner Modelica.Fluid.System system "Gravity, ambient: for Modelica.Fluid" annotation(Placement(transformation(origin = {-130, 110}, extent = {{-4, -4}, {4, 4}})));
  Fabelica.Process.Net.NetMedium water(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The fluid net's medium: written into each of its components" annotation(Placement(transformation(origin = {110, 40}, extent = {{-6, -6}, {6, 6}})));
  Fabelica.Process.Net.PressureBoundary feed2(Pressure = 3, Temperature = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Feed at 3 bar" annotation(Placement(transformation(origin = {-110, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.ControlValve v201(Kvs = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Feed valve" annotation(Placement(transformation(origin = {-80, -60}, extent = {{-10, -10}, {10, 10}})), __fabelica(estimate(Kvs(min = 5, max = 80))));
  Fabelica.Process.Vessels.StorageTank t201(Volume = 2, ShellLength = 2, NumberOfPorts = 2, PortHeights = {1.5, 0}, LevelStart = 50, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The same tank" annotation(Placement(transformation(origin = {-30, -70}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Process.Measurements.LevelIndicator lt201 "Its level in m" annotation(Placement(transformation(origin = {20, -70}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.ControlValve v202(Kvs = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Outlet valve" annotation(Placement(transformation(origin = {40, -100}, extent = {{-10, -10}, {10, 10}})), __fabelica(estimate(Kvs(min = 5, max = 80))));
  Fabelica.Process.Net.PressureBoundary sink2(Pressure = 1, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Outlet at the ambient 1 bar" annotation(Placement(transformation(origin = {80, -100}, extent = {{10, -10}, {-10, 10}})));
  Fabelica.Interfaces.RealInput V201_POS(start = 15, min = 0, max = 100) "Feed valve position in %: the test's" annotation(Placement(transformation(origin = {-110, -30}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput V202_POS(start = 50, min = 0, max = 100) "Outlet valve position in %: a disturbance, measured" annotation(Placement(transformation(origin = {110, -80}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Automation.Control.DeadTime d201(T = 2) "The measurement's transport, its dead time not known" annotation(Placement(transformation(origin = {60, -66}, extent = {{-10, -10}, {10, 10}})), __fabelica(estimate(T(min = 0, max = 30))));
  Fabelica.Interfaces.RealOutput LT201_PV "Tank T201's level in m, as measured" annotation(Placement(transformation(origin = {95, -66}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(water.A, sink2.A) annotation(Line(points = {{110, 34}, {110, -100}, {70, -100}}));
  connect(V201_POS, v201.Position) annotation(Line(points = {{-110, -30}, {-80, -30}, {-80, -52}}));
  connect(V202_POS, v202.Position) annotation(Line(points = {{110, -80}, {40, -80}, {40, -92}}));
  connect(feed2.A, v201.A) annotation(Line(points = {{-100, -60}, {-90, -60}}));
  connect(v201.B, t201.N[1]) annotation(Line(points = {{-70, -60}, {-52, -60}, {-52, -61}, {-48, -61}}));
  connect(t201.N[2], v202.A) annotation(Line(points = {{-48, -88}, {-50, -88}, {-50, -100}, {30, -100}}));
  connect(v202.B, sink2.A) annotation(Line(points = {{50, -100}, {70, -100}}));
  connect(t201.M[1], lt201.Measure) annotation(Line(points = {{-12, -88}, {20, -88}, {20, -80}}));
  connect(lt201.PV, d201.U);
  connect(d201.Y, LT201_PV);
  annotation(experiment(StopTime = 6600, Interval = 5));
end IdentTank;
