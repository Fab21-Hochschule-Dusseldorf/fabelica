model PicoBounce "A push button that bounces, as electrical parts: its contact on GP14 of a Raspberry Pi Pico 2 (bounce/main.py), the pin pulled up; each press and release bounces three times within 2 ms. An interrupt on the falling edge toggles the LED on GP15 at each edge, and the program counts a press once its level has held 20 ms. Run in Simulate with a model step of 5 us, short against the bounces: the pin's voltage shows each of them"
  BouncePico pico "The Pico 2: BouncePico.mcu.json, its program bounce/main.py" annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.GPIOInput gp14(Pull = Fabelica.Electronics.PullResistor.Up) "GP14 as the circuit sees it: its pull-up, as the program sets it (Pin.PULL_UP)" annotation(Placement(transformation(origin = {-50, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.BouncingSwitch button(Bounces = 3, BounceTime = 2e-3) "The push button from GP14 to GND, its contact bouncing" annotation(Placement(transformation(origin = {-90, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Electrical.Analog.Basic.Ground gnd "The Pico's GND" annotation(Placement(transformation(origin = {-70, -30}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.BooleanPulse press(width = 50, period = 0.6, startTime = 0.2) "Pressed from 0.2 to 0.5 s and from 0.8 to 1.1 s" annotation(Placement(transformation(origin = {-150, 40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.LED led(R = 220) "Red LED with 220 Ohm at GP15" annotation(Placement(transformation(origin = {50, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput GP14 "The pin's voltage, each bounce in it" annotation(Placement(transformation(origin = {-20, 22}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput Brightness "The LED's brightness in %" annotation(Placement(transformation(origin = {90, 0}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(press.y, button.Closed) annotation(Line(points = {{-139, 40}, {-112, 40}, {-112, 4}, {-101, 4}}));
  connect(button.n, gp14.p) annotation(Line(points = {{-79, -2}, {-70, -2}, {-70, 0}, {-61, 0}}));
  connect(button.p, gnd.p) annotation(Line(points = {{-101, -2}, {-106, -2}, {-106, -20}, {-70, -20}}));
  connect(gp14.n, gnd.p) annotation(Line(points = {{-50, -7}, {-50, -20}, {-70, -20}}));
  connect(gp14.Pin, pico.GP14) annotation(Line(points = {{-39, 0}, {-22, 0}}));
  connect(gp14.Pin, GP14) annotation(Line(points = {{-39, 0}, {-32, 0}, {-32, 22}, {-20, 22}}));
  connect(pico.GP15, led.Pin) annotation(Line(points = {{22, 0}, {39, 0}}));
  connect(led.Brightness, Brightness) annotation(Line(points = {{61, 0}, {90, 0}}));
  annotation(experiment(StopTime = 1.2, Interval = 5e-6));
end PicoBounce;
