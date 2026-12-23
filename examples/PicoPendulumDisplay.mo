model PicoPendulumDisplay "A pendulum's angle on an OLED: a Raspberry Pi Pico 2 running MicroPython (pendulum/main.py) reads an MPU6050 at the tip of a swinging pendulum on I2C1 (GP6, GP7) and draws the angle on an SSD1306 OLED on I2C0 (GP4, GP5), the accelerometer's alone beside a complementary filter's of accelerometer and gyroscope; the pendulum a steel bar of 30 cm, damped, given a swing at the start"
  inner Modelica.Mechanics.MultiBody.World world annotation(Placement(transformation(origin = {-40, -30}, extent = {{-10, -10}, {10, 10}})));
  PendulumPico pico "The Pico 2: PendulumPico.mcu.json, its program pendulum/main.py" annotation(Placement(transformation(origin = {0, 50}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.SSD1306 oled "SSD1306 OLED, 128 x 64, on I2C0 at 0x3C" annotation(Placement(transformation(origin = {70, 80}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.MPU6050 imu "MPU6050 at the pendulum's tip, on I2C1 at 0x68" annotation(Placement(transformation(origin = {60, 30}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Joints.Revolute rev(useAxisFlange = true, n = {0, 0, 1}, phi(start = -Modelica.Constants.pi/2, fixed = true), w(start = 4, fixed = true)) "Its pivot, the angle from the x axis: hanging at -90 degrees, given 4 rad/s" annotation(Placement(transformation(origin = {0, -30}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.Rotational.Components.Damper damper(d = 0.003) "Friction in its pivot" annotation(Placement(transformation(origin = {-3, -8}, extent = {{-5, -5}, {5, 5}})));
  Modelica.Mechanics.MultiBody.Parts.BodyBox arm(r = {0.3, 0, 0}) "A steel bar of 30 cm" annotation(Placement(transformation(origin = {35, -30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Angle(unit = "deg") "The pendulum's angle from the vertical, as it is" annotation(Placement(transformation(origin = {80, -30}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(pico.GP4, oled.SDA) annotation(Line(points = {{22, 62}, {28, 62}, {28, 84}, {48, 84}}));
  connect(pico.GP5, oled.SCL) annotation(Line(points = {{22, 54}, {31, 54}, {31, 76}, {48, 76}}));
  connect(pico.GP6, imu.SDA) annotation(Line(points = {{22, 46}, {36, 46}, {36, 32}, {49, 32}}));
  connect(pico.GP7, imu.SCL) annotation(Line(points = {{22, 38}, {33, 38}, {33, 28}, {49, 28}}));
  connect(world.frame_b, rev.frame_a) annotation(Line(points = {{-30, -30}, {-10, -30}}));
  connect(rev.frame_b, arm.frame_a) annotation(Line(points = {{10, -30}, {25, -30}}));
  connect(arm.frame_b, imu.frame_a) annotation(Line(points = {{45, -30}, {60, -30}, {60, 24}}));
  connect(rev.support, damper.flange_a) annotation(Line(points = {{-6, -20}, {-6, -15}, {-8, -15}, {-8, -8}}));
  connect(rev.axis, damper.flange_b) annotation(Line(points = {{0, -20}, {0, -14}, {2, -14}, {2, -8}}));
  Angle = (rev.phi + Modelica.Constants.pi/2)*180/Modelica.Constants.pi;
  annotation(experiment(StopTime = 20, Interval = 0.002));
end PicoPendulumDisplay;
