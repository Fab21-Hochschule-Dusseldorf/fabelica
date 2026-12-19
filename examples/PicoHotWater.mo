model PicoHotWater "Hot water heater: a Raspberry Pi Pico 2 running MicroPython (hotwater/main.py) holds a 10 l tank at 60 degC by two-point control: a PT1000 in a voltage divider at GP26, a relay module at GP16 switching the 2 kW heater, a LED at GP15 lit while it heats. The tank loses 5 W/K to its surroundings at 20 degC"
  inner Modelica.Fluid.System system "Gravity, ambient: for Modelica.Fluid" annotation(Placement(transformation(origin = {-90, 70}, extent = {{-4, -4}, {4, 4}})));
  HotWaterPico pico "The Pico 2: HotWaterPico.mcu.json, its program hotwater/main.py" annotation(Placement(transformation(origin = {0, 40}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.PT1000 pt1000(T1 = 5) "PT1000 in the tank, 1 kOhm from 3V3 to GP26, the PT1000 from GP26 to GND" annotation(Placement(transformation(origin = {-50, 40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.Relay relay(Load = 2) "Relay module at GP16, switching the 2 kW heater" annotation(Placement(transformation(origin = {50, 50}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.LED lamp(R = 220) "Red LED with 220 Ohm at GP15: heating" annotation(Placement(transformation(origin = {50, 20}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Vessels.StorageTank tank(Volume = 0.01, ShellLength = 0.3, LevelStart = 90, TemperatureStart = 20, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "Tank of 10 l, its heater the relay's load" annotation(Placement(transformation(origin = {-20, -40}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Thermal.HeatLoss loss(UA = 5) "Its loss to the surroundings: 5 W/K" annotation(Placement(transformation(origin = {50, -40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Process.Net.NetMedium water(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) "The tank's medium" annotation(Placement(transformation(origin = {-70, -50}, extent = {{-6, -6}, {6, 6}})));
  Fabelica.Process.Measurements.TemperatureIndicator ti "The water's temperature in degC" annotation(Placement(transformation(origin = {20, -10}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput T "The water's temperature in degC" annotation(Placement(transformation(origin = {50, -10}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(tank.M[1], pt1000.Measure) annotation(Line(points = {{-2, -58}, {0, -58}, {0, 19}, {-37.25, 19}, {-37.25, 52}, {-50, 52}, {-50, 50}}));
  connect(pt1000.Pin, pico.GP26) annotation(Line(points = {{-39, 40}, {-22, 40}}));
  connect(pico.GP16, relay.Pin) annotation(Line(points = {{22, 44}, {36, 44}, {36, 50}, {39, 50}}));
  connect(pico.GP15, lamp.Pin) annotation(Line(points = {{22, 36}, {37.25, 36}, {37.25, 20}, {39, 20}}));
  connect(relay.P, loss.Q_In) annotation(Line(points = {{61, 46}, {62.75, 46}, {62.75, -22}, {36, -22}, {36, -40}, {39, -40}}));
  connect(tank.M[1], loss.M) annotation(Line(points = {{-2, -58}, {37.25, -58}, {37.25, -28}, {46, -28}, {46, -30}}));
  connect(loss.Q, tank.Q) annotation(Line(points = {{54, -30}, {54, -24}, {22, -24}, {22, -64.5}, {-20, -64.5}, {-20, -62}}));
  connect(water.A, tank.N[1]) annotation(Line(points = {{-70, -56}, {-70, -58}, {-38, -58}}));
  connect(tank.M[1], ti.Measure) annotation(Line(points = {{-2, -58}, {20, -58}, {20, -20}}));
  connect(ti.PV, T) annotation(Line(points = {{31, -6}, {52.5, -6}, {52.5, -10}, {50, -10}}));
  annotation(experiment(StopTime = 1800, Interval = 0.1));
end PicoHotWater;
