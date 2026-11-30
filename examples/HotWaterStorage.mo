model HotWaterStorage "Hot water storage overnight: 475 l at 60 degC in a steel tank (120 kg) under 50 mm of mineral wool (3 W/K), in a cellar at 15 degC. The loss leaves through the wall, which the heating band E750 on it warms too (off at night): the contents follow the wall, through 1.2 kW/K"
  inner Modelica.Fluid.System system "Gravity, ambient: for Modelica.Fluid" annotation(Placement(transformation(origin = {-40, 60}, extent = {{-4, -4}, {4, 4}})));
  Fabelica.Process.Vessels.StorageTank t750(Volume = 0.5, ShellLength = 1.5, PortHeights = {0}, LevelStart = 95, TemperatureStart = 60, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Storage tank of 500 l, 1.5 m high, 95 % full" annotation(Placement(transformation(origin = {0, 30}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Thermal.WallCapacity w750(Mass = 120, cp = 0.5, UA_inner = 1200, TemperatureStart = 60) "Its steel wall: 120 kg, 1.2 kW/K to the water (3.7 m2 at some 300 W/(m2.K))" annotation(Placement(transformation(origin = {22, -10}, extent = {{10, -10}, {-10, 10}})));
  Fabelica.Thermal.HeatLoss l750(UA = 3) "Its insulation: 50 mm of mineral wool (0.04 W/(m.K)) on 3.7 m2, 3 W/K" annotation(Placement(transformation(origin = {22, -40}, extent = {{10, -10}, {-10, 10}})));
  Fabelica.Process.Vessels.ElectricJacket e750 "Heating band on the wall, under the insulation" annotation(Placement(transformation(origin = {29, -62}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Measurements.TemperatureIndicator ti750 "The water's temperature in degC" annotation(Placement(transformation(origin = {40, 22}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput TA750(start = 15, min = -10, max = 40) "Temperature around the tank in degC" annotation(Placement(transformation(origin = {2, -40}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput E750_Q(start = 0, min = 0, max = 6) "Heating band's power in kW (off at night)" annotation(Placement(transformation(origin = {8, -62}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput TI750_PV "The water's temperature in degC" annotation(Placement(transformation(origin = {60, 26}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(w750.Q, t750.Q) annotation(Line(points = {{18, 0}, {18, 4}, {0, 4}, {0, 8}}, color = {37, 99, 235}));
  connect(t750.M[1], w750.M) annotation(Line(points = {{18, 12}, {26, 12}, {26, 0}}, color = {37, 99, 235}));
  connect(t750.M[1], ti750.Measure) annotation(Line(points = {{18, 12}, {40, 12}}, color = {37, 99, 235}));
  connect(ti750.PV, TI750_PV) annotation(Line(points = {{51, 26}, {60, 26}}, color = {37, 99, 235}));
  connect(w750.MW, l750.M) annotation(Line(points = {{26, -20}, {26, -30}}, color = {37, 99, 235}));
  connect(l750.Q, w750.Q_In) annotation(Line(points = {{18, -30}, {18, -20}}, color = {37, 99, 235}));
  connect(e750.Q, l750.Q_In) annotation(Line(points = {{33, -52}, {33, -40}}, color = {37, 99, 235}));
  connect(E750_Q, e750.Q_In) annotation(Line(points = {{8, -62}, {18, -62}}, color = {37, 99, 235}));
  connect(TA750, l750.TAmbient) annotation(Line(points = {{2, -40}, {11, -40}}, color = {37, 99, 235}));
  annotation(experiment(StopTime = 43200, Interval = 60));
end HotWaterStorage;
