model BuildingWaterSupply "Water supply of a building: from the mains at 6 bar, through the backflow preventer BV790 and the pressure reducer PCV790, which holds the building's pressure at 4 bar (absolute) by its own opening, without a drive or a signal: the more the consumers V791 and V792 draw, the further their pressure falls within its proportional band of 0.5 bar (3.82 bar with one tap open, 3.60 with both); with both shut it is closed, the pressure at 4.00 bar"
  inner Modelica.Fluid.System system "Gravity, ambient: for Modelica.Fluid" annotation(Placement(transformation(origin = {-150, 22}, extent = {{-4, -4}, {4, 4}})));
  Fabelica.Process.Net.PressureBoundary mains(Pressure = 6, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The mains: 6 bar" annotation(Placement(transformation(origin = {-150, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.StopValve bv790(Kvs = 10, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Backflow preventer: nothing from the building back into the mains" annotation(Placement(transformation(origin = {-120, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.PressureReducer pcv790(Kvs = 10, SetPressure = 4, ProportionalBand = 0.5, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Pressure reducer: holds the building's supply at 4 bar, absolute; closed at 4 bar, fully open at 3.5" annotation(Placement(transformation(origin = {-90, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Fittings.Joint j790(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The building's header" annotation(Placement(transformation(origin = {-60, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Valves.Valve v791(Kvs = 3, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Consumer 1" annotation(Placement(transformation(origin = {-30, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Net.PressureBoundary out791(Pressure = 1, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Its drain: 1 bar" annotation(Placement(transformation(origin = {0, 0}, extent = {{10, -10}, {-10, 10}})));
  Fabelica.Process.Valves.Valve v792(Kvs = 3, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Consumer 2" annotation(Placement(transformation(origin = {-30, -30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Net.PressureBoundary out792(Pressure = 1, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Its drain: 1 bar" annotation(Placement(transformation(origin = {0, -30}, extent = {{10, -10}, {-10, 10}})));
  Fabelica.Process.Net.NetMedium water(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The fluid net's medium: written into each of its components" annotation(Placement(transformation(origin = {-130, 18}, extent = {{-6, -6}, {6, 6}})));
  Fabelica.Interfaces.RealInput V791_Y(start = 100, min = 0, max = 100) "Consumer 1's valve position in %" annotation(Placement(transformation(origin = {-30, 18}, extent = {{-2, -2}, {2, 2}}, rotation = -90)));
  Fabelica.Interfaces.RealInput V792_Y(start = 0, min = 0, max = 100) "Consumer 2's valve position in %" annotation(Placement(transformation(origin = {-30, -12}, extent = {{-2, -2}, {2, 2}}, rotation = -90)));
  Fabelica.Interfaces.RealOutput PI790_PV "The building's supply pressure in bar, absolute: the reducer's gauge" annotation(Placement(transformation(origin = {-84, 18}, extent = {{-2, -2}, {2, 2}}, rotation = 90)));
equation
  connect(mains.A, bv790.A) annotation(Line(points = {{-140, 0}, {-130, 0}}, color = {168, 123, 0}, thickness = 1));
  connect(bv790.B, pcv790.A) annotation(Line(points = {{-110, 0}, {-100, 0}}, color = {168, 123, 0}, thickness = 1));
  connect(pcv790.B, j790.A) annotation(Line(points = {{-80, 0}, {-70, 0}}, color = {168, 123, 0}, thickness = 1));
  connect(j790.B, v791.A) annotation(Line(points = {{-50, 0}, {-40, 0}}, color = {168, 123, 0}, thickness = 1));
  connect(v791.B, out791.A) annotation(Line(points = {{-20, 0}, {-10, 0}}, color = {168, 123, 0}, thickness = 1));
  connect(j790.C, v792.A) annotation(Line(points = {{-60, -10}, {-60, -30}, {-40, -30}}, color = {168, 123, 0}, thickness = 1));
  connect(v792.B, out792.A) annotation(Line(points = {{-20, -30}, {-10, -30}}, color = {168, 123, 0}, thickness = 1));
  connect(water.A, bv790.A) annotation(Line(points = {{-130, 12}, {-130, 0}}, color = {168, 123, 0}, thickness = 1));
  connect(pcv790.PressureOut, PI790_PV) annotation(Line(points = {{-84, 8}, {-84, 18}}, color = {37, 99, 235}));
  connect(V791_Y, v791.Position) annotation(Line(points = {{-30, 18}, {-30, 8}}, color = {37, 99, 235}));
  connect(V792_Y, v792.Position) annotation(Line(points = {{-30, -12}, {-30, -22}}, color = {37, 99, 235}));
  annotation(experiment(StopTime = 60, Interval = 1));
end BuildingWaterSupply;
