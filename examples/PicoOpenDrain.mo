model PicoOpenDrain "Two outputs on one line, each an open drain: GP14 and GP15 of a Raspberry Pi Pico 2 (opendrain/main.py) on a line with a 4.7 kOhm pull-up. Either pin pulls the line to ground, neither drives it high: it is 1 only while both let go, a wired AND, as each line of I2C is. The pins' parts (GPIOPin) take their pads from the program: an open drain's 0 drives the line low through the pin's output resistance, its 1 not at all"
  OpenDrainPico pico "The Pico 2: OpenDrainPico.mcu.json, its program opendrain/main.py" annotation(Placement(transformation(origin = {40, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.GPIOPin gp14 "GP14 as the line sees it: an open drain, its pad as the program sets it" annotation(Placement(transformation(origin = {-10, 20}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.GPIOPin gp15 "GP15, the other open drain on the line" annotation(Placement(transformation(origin = {-10, -20}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Electrical.Analog.Basic.Resistor pullUp(R = 4.7e3) "The line's pull-up on the board, 4.7 kOhm to 3.3 V" annotation(Placement(transformation(origin = {-50, 40}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
  Modelica.Electrical.Analog.Sources.ConstantVoltage vdd(V = 3.3) "The Pico's 3V3" annotation(Placement(transformation(origin = {-90, 40}, extent = {{-10, -10}, {10, 10}}, rotation = 270)));
  Modelica.Electrical.Analog.Basic.Ground gnd "The Pico's GND" annotation(Placement(transformation(origin = {-50, -60}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Electrical.Analog.Basic.Ground gnd14 "The Pico's GND" annotation(Placement(transformation(origin = {-10, 3}, extent = {{-4, -4}, {4, 4}})));
  Fabelica.Interfaces.RealOutput Line "The line's voltage" annotation(Placement(transformation(origin = {-50, 70}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(vdd.p, pullUp.n) annotation(Line(points = {{-90, 50}, {-90, 60}, {-50, 60}, {-50, 50}}));
  connect(vdd.n, gnd.p) annotation(Line(points = {{-90, 30}, {-90, -50}, {-50, -50}}));
  connect(pullUp.p, gp14.p) annotation(Line(points = {{-50, 30}, {-50, 20}, {-21, 20}}));
  connect(pullUp.p, gp15.p) annotation(Line(points = {{-50, 30}, {-50, -20}, {-21, -20}}));
  connect(gp14.n, gnd14.p) annotation(Line(points = {{-10, 13}, {-10, 7}}));
  connect(gp15.n, gnd.p) annotation(Line(points = {{-10, -27}, {-10, -50}, {-50, -50}}));
  connect(gp14.Pin, pico.GP14) annotation(Line(points = {{1, 20}, {10, 20}, {10, 4}, {18, 4}}));
  connect(gp15.Pin, pico.GP15) annotation(Line(points = {{1, -20}, {10, -20}, {10, -4}, {18, -4}}));
  connect(gp14.Pin, Line) annotation(Line(points = {{1, 20}, {10, 20}, {10, 70}, {-50, 70}}));
  annotation(experiment(StopTime = 0.6, Interval = 1e-3));
end PicoOpenDrain;
