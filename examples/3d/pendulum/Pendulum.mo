model Pendulum "An inverted pendulum on a cart of MSL's MultiBody parts, as the tutorial Build an inverted pendulum builds it: held upright by a state feedback (LQR) made in the linear analysis, push a force by hand in Real time"
  inner Modelica.Mechanics.MultiBody.World world annotation(Placement(transformation(origin = {-50, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Joints.Prismatic prismatic1(useAxisFlange = true) annotation(Placement(transformation(origin = {-24, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.Body body1(m = 1) annotation(Placement(transformation(origin = {0, 26}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Joints.Revolute revolute1 annotation(Placement(transformation(origin = {0, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.Body body2(r_CM = {0, 0.5, 0}, m = 0.3) annotation(Placement(transformation(origin = {26, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.Translational.Sources.Force force1 annotation(Placement(transformation(origin = {-24, -30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput push annotation(Placement(transformation(origin = {-70, -36}, extent = {{-3, -3}, {3, 3}})));
  Modelica.Blocks.Math.Add add1 annotation(Placement(transformation(origin = {-46, -30}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.RealExpression stateFeedback(y = 1*prismatic1.s + 2.31316*prismatic1.v - 34.0815*revolute1.phi - 7.12293*revolute1.w) annotation(Placement(transformation(origin = {-96, -24}, extent = {{-35, -10}, {35, 10}})));
equation
  connect(world.frame_b, prismatic1.frame_a) annotation(Line(points = {{-40, 0}, {-34, 0}}));
  connect(prismatic1.frame_b, body1.frame_a) annotation(Line(points = {{-14, 0}, {-12, 0}, {-12, 26}, {-10, 26}}));
  connect(prismatic1.frame_b, revolute1.frame_a) annotation(Line(points = {{-14, 0}, {-10, 0}}));
  connect(revolute1.frame_b, body2.frame_a) annotation(Line(points = {{10, 0}, {16, 0}}));
  connect(force1.flange, prismatic1.axis) annotation(Line(points = {{-14, -30}, {-16, -30}, {-16, 6}}));
  connect(stateFeedback.y, add1.u1) annotation(Line(points = {{-57.5, -24}, {-58, -24}}));
  connect(push, add1.u2) annotation(Line(points = {{-70, -36}, {-58, -36}}));
  connect(add1.y, force1.f) annotation(Line(points = {{-35, -30}, {-36, -30}}));
end Pendulum;
