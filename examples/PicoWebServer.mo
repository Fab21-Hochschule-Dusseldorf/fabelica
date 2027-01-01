model PicoWebServer "A web page on a Raspberry Pi Pico 2 W running MicroPython (web/main.py): it dims a red LED on GP15 by PWM as a potentiometer on GP26 sets it, and serves a page with the knob's value and links that switch the LED on and off; the block forwards this computer's port 8080 to the chip's port 80, so a browser on this computer reaches it at http://localhost:8080 while the diagram runs in Real time"
  WebPico pico "The Pico 2 W: WebPico.mcu.json, its program web/main.py, its port 80 at this computer's 8080" annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.Potentiometer knob "Potentiometer between 3V3 and GND, its wiper at GP26" annotation(Placement(transformation(origin = {-60, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.LED led(R = 220) "Red LED with 220 Ohm at GP15" annotation(Placement(transformation(origin = {60, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput Knob(start = 50, min = 0, max = 100) "The knob's position in %" annotation(Placement(transformation(origin = {-90, 0}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput Brightness "The LED's brightness in %" annotation(Placement(transformation(origin = {90, 0}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(Knob, knob.Position) annotation(Line(points = {{-90, 0}, {-71, 0}}));
  connect(knob.Pin, pico.GP26) annotation(Line(points = {{-49, 0}, {-22, 0}}));
  connect(pico.GP15, led.Pin) annotation(Line(points = {{22, 0}, {49, 0}}));
  connect(led.Brightness, Brightness) annotation(Line(points = {{71, 0}, {90, 0}}));
  annotation(experiment(StopTime = 600, Interval = 0.01));
end PicoWebServer;
