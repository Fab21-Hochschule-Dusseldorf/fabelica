model PicoUltrasonic "An ultrasonic distance sensor at a Raspberry Pi Pico 2 (ultrasonic/main.py): a pulse at Trig, the echo's length measured to the microsecond, the distance shown on a servo as a gauge; the object moves from 10 to 60 cm and back"
  UltrasonicPico pico "The Pico 2: UltrasonicPico.mcu.json, its program ultrasonic/main.py" annotation(Placement(transformation(origin = {-40, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.UltrasonicSensor sensor "The sensor: its Trig at GP16, its Echo at GP17" annotation(Placement(transformation(origin = {40, 20}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.Sine object(amplitude = 0.25, f = 0.5, offset = 0.35) "The object's distance: 10 to 60 cm, a swing in 2 s" annotation(Placement(transformation(origin = {0, 50}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Electronics.Servo gauge "The gauge at GP18: 0 to 180 degrees for 0 to 100 cm" annotation(Placement(transformation(origin = {40, -30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Actual "The object's distance, cm" annotation(Placement(transformation(origin = {100, 20}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Shown "The distance the gauge shows, cm" annotation(Placement(transformation(origin = {100, -30}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(pico.GP16, sensor.Trig);
  connect(object.y, sensor.Distance) annotation(Line(points = {{11, 50}, {20, 50}, {20, 17}, {29, 17}}));
  connect(sensor.Echo, pico.GP17) annotation(Line(points = {{51, 20}, {60, 20}, {60, -50}, {-70, -50}, {-70, 0}, {-62, 0}}));
  connect(pico.GP18, gauge.Pin);
  Actual = 100*object.y;
  Shown = gauge.Angle/1.8;
  annotation(experiment(StopTime = 2, Interval = 1e-5));
end PicoUltrasonic;
