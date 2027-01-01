model PicoLedDimmerC "The LED dimmer of PicoLedDimmer with a C firmware: a Raspberry Pi Pico 2 running a pico-sdk build (dimmer_c/main.c, built into dimmer_c/dimmer_c.uf2) dims a red LED on GP15 by PWM, as a potentiometer on GP26 sets it, and switches it on and off by a push button on GP14; in Real time the knob is a slider, the button a switch"
  DimmerCPico pico "The Pico 2: DimmerCPico.mcu.json, its firmware dimmer_c/dimmer_c.uf2" annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.Potentiometer knob "Potentiometer between 3V3 and GND, its wiper at GP26" annotation(Placement(transformation(origin = {-60, 20}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.PushButton button "Push button from GP14 to GND (the pin pulled up)" annotation(Placement(transformation(origin = {-60, -20}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.LED led(R = 220) "Red LED with 220 Ohm at GP15" annotation(Placement(transformation(origin = {60, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput Knob(start = 50, min = 0, max = 100) "The knob's position in %" annotation(Placement(transformation(origin = {-90, 20}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanInput Button "The button, pressed" annotation(Placement(transformation(origin = {-90, -20}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput Brightness "The LED's brightness in %" annotation(Placement(transformation(origin = {90, 0}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(Knob, knob.Position) annotation(Line(points = {{-90, 20}, {-71, 20}}));
  connect(Button, button.Pressed) annotation(Line(points = {{-90, -20}, {-71, -20}}));
  connect(knob.Pin, pico.GP26) annotation(Line(points = {{-49, 20}, {-28, 20}, {-28, 4}, {-22, 4}}));
  connect(button.Pin, pico.GP14) annotation(Line(points = {{-49, -20}, {-24.5, -20}, {-24.5, -4}, {-22, -4}}));
  connect(pico.GP15, led.Pin) annotation(Line(points = {{22, 0}, {49, 0}}));
  connect(led.Brightness, Brightness) annotation(Line(points = {{71, 0}, {87.5, 0}, {87.5, -2.5}, {92.5, -2.5}, {92.5, 0}, {90, 0}}));
  annotation(experiment(StopTime = 2, Interval = 0.001));
end PicoLedDimmerC;
