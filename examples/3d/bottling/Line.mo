model Line "A bottling line: bottles filled on the main belt, those too empty pushed onto the cross belt"
  parameter Modelica.Units.SI.Length L = 2 "Main belt's length";
  parameter Modelica.Units.SI.Length B = 0.3 "Main belt's width";
  parameter Modelica.Units.SI.Length H = 0.8 "Main belt's top";
  parameter Modelica.Units.SI.Length xPush = 1.4 "The pusher's axis along the main belt";
  parameter Integer N = 10 "Bottles";
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) annotation(Placement(transformation(origin = {-90, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toMain(r = {0, 0, 0}) annotation(Placement(transformation(origin = {-50, 60}, extent = {{-10, -10}, {10, 10}})));
  Conveyor main(L = L, B = B, H = H) annotation(Placement(transformation(origin = {10, 60}, extent = {{-30, -10}, {30, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedRotation toCross(r = {xPush, B/2 + 0.045, 0}, n = {0, 0, 1}, angle = 90) annotation(Placement(transformation(origin = {-50, 20}, extent = {{-10, -10}, {10, 10}})));
  Conveyor cross(L = 0.8, B = 0.2, H = H - 0.02) annotation(Placement(transformation(origin = {10, 20}, extent = {{-20, -10}, {20, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedRotation toPusher(r = {xPush, -0.55, H + 0.04}, n = {0, 0, 1}, angle = 90) annotation(Placement(transformation(origin = {-50, -30}, extent = {{-10, -10}, {10, 10}})));
  Cylinder pusher(stroke = 0.3, D = 0.032, d = 0.012) annotation(Placement(transformation(origin = {10, -30}, extent = {{-20, -10}, {20, 10}})));
  BottleFlow feed(N = N, L = L, B = B, H = H, xPush = xPush, yPusher = -0.55, Hc = H - 0.02, Lc = 0.8, mEmpty = bottle[1].mEmpty, V = bottle[1].V) annotation(Placement(transformation(origin = {10, -80}, extent = {{-20, -10}, {20, 10}})));
  Bottle bottle[N](r = feed.r, level = feed.level, active = feed.active) annotation(Placement(transformation(origin = {70, -80}, extent = {{-6, -10}, {6, 10}})));
equation
  connect(world.frame_b, toMain.frame_a) annotation(Line(points = {{-80, 0}, {-70, 0}, {-70, 60}, {-60, 60}}));
  connect(toMain.frame_b, main.frame_a) annotation(Line(points = {{-40, 60}, {-23, 60}}));
  connect(world.frame_b, toCross.frame_a) annotation(Line(points = {{-80, 0}, {-70, 0}, {-70, 20}, {-60, 20}}));
  connect(toCross.frame_b, cross.frame_a) annotation(Line(points = {{-40, 20}, {-12, 20}}));
  connect(world.frame_b, toPusher.frame_a) annotation(Line(points = {{-80, 0}, {-70, 0}, {-70, -30}, {-60, -30}}));
  connect(toPusher.frame_b, pusher.frame_a) annotation(Line(points = {{-40, -30}, {-30, -30}, {-30, -50}, {10, -50}, {10, -40}}));
  connect(feed.push, pusher.extend) annotation(Line(points = {{32, -80}, {40, -80}, {40, -56}, {-20, -56}, {-20, -30}, {-14, -30}}));
  connect(pusher.tip, feed.tip) annotation(Line(points = {{32, -30}, {44, -30}, {44, -96}, {-20, -96}, {-20, -80}, {-14, -80}}));
  annotation(experiment(StopTime = 30, Interval = 0.02));
end Line;
