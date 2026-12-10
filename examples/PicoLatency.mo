model PicoLatency "Latency and jitter of a pin interrupt on a Raspberry Pi Pico 2 (latency/main.py): a pulse every 2 ms at GP14 and GP13; a hard interrupt routine makes GP15 follow GP14, a soft one GP16 follow GP13, while the program's main loop makes garbage for the collector. Run in Simulate with a model step of 1 us: the pins' voltages show each edge, and the block records its pins as a logic analyzer does, pico.vcd beside the diagram, to open in PulseView or GTKWave"
  LatencyPico pico "The Pico 2: LatencyPico.mcu.json, its program latency/main.py" annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -20}, {20, 20}})));
  Modelica.Blocks.Sources.Pulse signal(amplitude = 3.3, period = 2e-3, width = 50, startTime = 0.05) "3.3 V for 1 ms every 2 ms from 0.05 s, once MicroPython has started the program" annotation(Placement(transformation(origin = {-50, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput GP14 "The signal at GP13 and GP14" annotation(Placement(transformation(origin = {-30, 20}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput Hard "GP15, from the hard interrupt routine" annotation(Placement(transformation(origin = {50, 10}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealOutput Soft "GP16, from the soft one" annotation(Placement(transformation(origin = {50, -10}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(signal.y, pico.GP13) annotation(Line(points = {{-39, 0}, {-30, 0}, {-30, 4}, {-22, 4}}));
  connect(signal.y, pico.GP14) annotation(Line(points = {{-39, 0}, {-30, 0}, {-30, -4}, {-22, -4}}));
  connect(signal.y, GP14) annotation(Line(points = {{-39, 0}, {-30, 0}, {-30, 20}}));
  connect(pico.GP15, Hard) annotation(Line(points = {{22, 4}, {36, 4}, {36, 10}, {50, 10}}));
  connect(pico.GP16, Soft) annotation(Line(points = {{22, -4}, {36, -4}, {36, -10}, {50, -10}}));
  annotation(experiment(StopTime = 0.08, Interval = 1e-6));
end PicoLatency;
