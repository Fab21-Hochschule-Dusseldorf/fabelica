model PicoBusSensors "Two temperature sensors on two buses: a Raspberry Pi Pico 2 running MicroPython (bus/main.py) reads a BMP280 on I2C0 (GP4, GP5) and a PT1000 through a MAX31865 on SPI1 (GP10, GP11, GP13), both in one room, with drivers of its own beside its program; a PI controller holds the room at 21 degC by an electric heater's PWM on GP16, on the BMP280's temperature; where the two disagree by more than 1 K, the heater goes off. The room 200 kJ/K, 50 W/K to the outside at 5 degC, the heater 1.5 kW"
  BusPico pico "The Pico 2: BusPico.mcu.json, its program bus/main.py" annotation(Placement(transformation(origin = {0, 50}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.BMP280 air(T1 = 60, TemperatureStart = 15) "BMP280 breakout in the room, on I2C0 at 0x76" annotation(Placement(transformation(origin = {50, 85}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.MAX31865 rtd(T1 = 30, TemperatureStart = 15) "PT1000 in the room through a MAX31865 breakout (4300 Ohm reference) on SPI1, CS at GP13" annotation(Placement(transformation(origin = {50, 55}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.PWMDriver heater(Load = 1.5) "Electric heater of 1.5 kW behind a MOSFET stage at GP16" annotation(Placement(transformation(origin = {50, 25}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Thermal.Room room(C = 200, UA = 50, TemperatureStart = 15) "The room: 200 kJ/K, 50 W/K to the outside" annotation(Placement(transformation(origin = {90, 20}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput TOutside(start = 5, min = -20, max = 30) "Outside temperature in degC" annotation(Placement(transformation(origin = {90, 40}, extent = {{-2, -2}, {2, 2}}, rotation = -90)));
  Fabelica.Interfaces.RealInput QGains(start = 0, min = 0, max = 1) "Internal gains in kW: people, devices, the sun" annotation(Placement(transformation(origin = {70, 10}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput TRoom "The room's temperature in degC" annotation(Placement(transformation(origin = {115, 24}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(pico.GP4, air.SDA) annotation(Line(points = {{22, 70}, {28, 70}, {28, 87}, {39, 87}}));
  connect(pico.GP5, air.SCL) annotation(Line(points = {{22, 62}, {31, 62}, {31, 83}, {39, 83}}));
  connect(pico.GP10, rtd.SCK) annotation(Line(points = {{22, 54}, {28, 54}, {28, 59}, {39, 59}}));
  connect(pico.GP11, rtd.SDI) annotation(Line(points = {{22, 46}, {31, 46}, {31, 55}, {39, 55}}));
  connect(pico.GP13, rtd.CS) annotation(Line(points = {{22, 38}, {34, 38}, {34, 51}, {39, 51}}));
  connect(pico.GP16, heater.Pin) annotation(Line(points = {{22, 30}, {30, 30}, {30, 25}, {39, 25}}));
  connect(heater.P, room.Q) annotation(Line(points = {{61, 29}, {70, 29}, {70, 24}, {79, 24}}));
  connect(QGains, room.QGains) annotation(Line(points = {{70, 10}, {75, 10}, {75, 16}, {79, 16}}));
  connect(TOutside, room.TOutside) annotation(Line(points = {{90, 40}, {90, 31}}));
  connect(room.T, TRoom) annotation(Line(points = {{101, 24}, {115, 24}}));
  connect(room.M, air.Measure) annotation(Line(points = {{101, 16}, {103, 16}, {103, 5}, {120, 5}, {120, 100}, {50, 100}, {50, 95}}));
  connect(room.M, rtd.Measure) annotation(Line(points = {{101, 16}, {103, 16}, {103, 5}, {120, 5}, {120, 72}, {50, 72}, {50, 65}}));
  annotation(experiment(StopTime = 7200, Interval = 1));
end PicoBusSensors;
