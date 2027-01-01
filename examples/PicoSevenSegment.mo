model PicoSevenSegment "A seven-segment digit at eight pins: a Raspberry Pi Pico 2 running MicroPython (sevenseg/main.py) counts down from 9 to 0 on a common-cathode digit, its segments a to g at GP0 to GP6; its decimal point a PWM at a quarter of its duty, a quarter as bright"
  SevenSegmentPico pico "The Pico 2: SevenSegmentPico.mcu.json, its program sevenseg/main.py" annotation(Placement(transformation(origin = {0, 50}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.SevenSegment digit "A common-cathode digit, a segment at each pin through its resistor" annotation(Placement(transformation(origin = {60, 50}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Interfaces.RealOutput Digit "The digit it shows: 0 to 9, -1 for none" annotation(Placement(transformation(origin = {100, 50}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(pico.GP0, digit.a) annotation(Line(points = {{22, 78}, {34, 78}, {34, 64}, {38, 64}}));
  connect(pico.GP1, digit.b) annotation(Line(points = {{22, 70}, {32, 70}, {32, 60}, {38, 60}}));
  connect(pico.GP2, digit.c) annotation(Line(points = {{22, 62}, {30, 62}, {30, 56}, {38, 56}}));
  connect(pico.GP3, digit.d) annotation(Line(points = {{22, 54}, {28, 54}, {28, 52}, {38, 52}}));
  connect(pico.GP4, digit.e) annotation(Line(points = {{22, 46}, {28, 46}, {28, 48}, {38, 48}}));
  connect(pico.GP5, digit.f) annotation(Line(points = {{22, 38}, {30, 38}, {30, 44}, {38, 44}}));
  connect(pico.GP6, digit.g) annotation(Line(points = {{22, 30}, {32, 30}, {32, 40}, {38, 40}}));
  connect(pico.GP7, digit.dp) annotation(Line(points = {{22, 22}, {34, 22}, {34, 36}, {38, 36}}));
  Digit = digit.Digit;
  annotation(experiment(StopTime = 12, Interval = 0.01));
end PicoSevenSegment;
