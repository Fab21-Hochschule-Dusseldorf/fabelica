model PicoPwmRc "PWM into an RC low pass, as electrical parts: GP15 of a Raspberry Pi Pico 2 (pwm/main.py) behind its output resistance drives 1 kOhm and 1 uF (a time constant of about 1 ms), the capacitor's voltage read back at GP26 (ADC0). The program runs the PWM at 1 kHz, then at 10 kHz, at 50 %: the ripple shrinks as the frequency rises against the time constant, the mean stays 1.65 V. Run in Simulate with a model step of 1 us: each edge of the PWM is in the plot"
  PwmPico pico "The Pico 2: PwmPico.mcu.json, its program pwm/main.py" annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.GPIOOutput gp15 "GP15 as the circuit sees it: its push-pull stage behind its output resistance" annotation(Placement(transformation(origin = {50, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Electrical.Analog.Basic.Resistor r(R = 1000) "1 kOhm" annotation(Placement(transformation(origin = {90, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Electrical.Analog.Basic.Capacitor c(C = 1e-6, v(start = 0, fixed = true)) "1 uF" annotation(Placement(transformation(origin = {120, -20}, extent = {{-10, -10}, {10, 10}}, rotation = 270)));
  Fabelica.Electronics.GPIOInput gp26(Pull = Fabelica.Electronics.PullResistor.None) "GP26 (ADC0) as the circuit sees it: no pull resistor" annotation(Placement(transformation(origin = {-50, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Electrical.Analog.Basic.Ground gnd "The Pico's GND" annotation(Placement(transformation(origin = {50, -50}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput V15 "GP15's voltage: the PWM" annotation(Placement(transformation(origin = {70, 30}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput VC "The capacitor's voltage: the PWM's mean and its ripple" annotation(Placement(transformation(origin = {140, 30}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(pico.GP15, gp15.Pin) annotation(Line(points = {{22, 0}, {39, 0}}));
  connect(gp15.p, r.p) annotation(Line(points = {{61, 0}, {80, 0}}));
  connect(r.n, c.p) annotation(Line(points = {{100, 0}, {120, 0}, {120, -10}}));
  connect(c.n, gnd.p) annotation(Line(points = {{120, -30}, {120, -40}, {50, -40}}));
  connect(gp15.n, gnd.p) annotation(Line(points = {{50, -7}, {50, -40}}));
  connect(r.n, gp26.p) annotation(Line(points = {{100, 0}, {120, 0}, {120, 50}, {-80, 50}, {-80, 0}, {-61, 0}}));
  connect(gp26.n, gnd.p) annotation(Line(points = {{-50, -7}, {-50, -40}, {50, -40}}));
  connect(gp26.Pin, pico.GP26) annotation(Line(points = {{-39, 0}, {-22, 0}}));
  V15 = gp15.V;
  VC = c.v;
  annotation(experiment(StopTime = 0.6, Interval = 1e-6));
end PicoPwmRc;
