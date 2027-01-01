model PicoGreenhouse "A greenhouse monitor: a Raspberry Pi Pico 2 running MicroPython (greenhouse/main.py) reads a DHT22 in the greenhouse's air (GP17) and a DS18B20 probe in its soil (1-Wire, GP16), shows both on an LCD1602 (I2C1: GP26, GP27) and the air's temperature as a bar of eight WS2812 LEDs (GP18); the greenhouse 300 kJ/K, 150 W/K to the outside, the outside and the sun a day of an hour"
  GreenhousePico pico "The Pico 2: GreenhousePico.mcu.json, its program greenhouse/main.py" annotation(Placement(transformation(origin = {0, 50}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.DS18B20 soil(T1 = 600, TemperatureStart = 12) "DS18B20 probe in the soil: it follows the air in ten minutes" annotation(Placement(transformation(origin = {55, 66}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.DHT22 air(T1 = 30, TemperatureStart = 12) "DHT22 in the air" annotation(Placement(transformation(origin = {55, 40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.WS2812 bar "Eight WS2812 LEDs: the air's temperature, a LED each 5 degC" annotation(Placement(transformation(origin = {70, 15}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.LCD1602 lcd "LCD1602 with its I2C backpack at 0x27, on I2C1" annotation(Placement(transformation(origin = {70, -20}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Thermal.Room greenhouse(C = 300, UA = 150, TemperatureStart = 12) "The greenhouse: 300 kJ/K, 150 W/K to the outside" annotation(Placement(transformation(origin = {120, -50}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.Sine outside(amplitude = 5, f = 1/3600, phase = -Modelica.Constants.pi/2, offset = 10) "The outside: 5 to 15 degC in a day of an hour" annotation(Placement(transformation(origin = {100, -25}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.Sine sun(amplitude = 0.75, f = 1/3600, phase = -Modelica.Constants.pi/2, offset = 0.75) "The sun through its glass: 0 to 1.5 kW" annotation(Placement(transformation(origin = {85, -54}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput RH(start = 65, min = 0, max = 100) "The air's relative humidity in %" annotation(Placement(transformation(origin = {38, 30}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(pico.GP16, soil.DQ) annotation(Line(points = {{22, 66}, {44, 66}}));
  connect(pico.GP17, air.Data) annotation(Line(points = {{22, 58}, {36, 58}, {36, 42}, {44, 42}}));
  connect(pico.GP18, bar.DIN) annotation(Line(points = {{22, 50}, {30, 50}, {30, 15}, {48, 15}}));
  connect(pico.GP26, lcd.SDA) annotation(Line(points = {{22, 42}, {27, 42}, {27, -16}, {48, -16}}));
  connect(pico.GP27, lcd.SCL) annotation(Line(points = {{22, 34}, {24, 34}, {24, -24}, {48, -24}}));
  connect(RH, air.RH) annotation(Line(points = {{38, 30}, {40, 30}, {40, 38}, {44, 38}}));
  connect(greenhouse.M, soil.Measure) annotation(Line(points = {{131, -54}, {140, -54}, {140, 80}, {55, 80}, {55, 76}}));
  connect(greenhouse.M, air.Measure) annotation(Line(points = {{131, -54}, {140, -54}, {140, 54}, {55, 54}, {55, 50}}));
  connect(outside.y, greenhouse.TOutside) annotation(Line(points = {{111, -25}, {120, -25}, {120, -39}}));
  connect(sun.y, greenhouse.QGains) annotation(Line(points = {{96, -54}, {109, -54}}));
  annotation(experiment(StopTime = 3600, Interval = 0.5));
end PicoGreenhouse;
