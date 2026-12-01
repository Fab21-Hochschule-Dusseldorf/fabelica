model Conveyor "A belt conveyor standing at frame_a, its belt along x from there, its belt's top at height H"
  parameter Modelica.Units.SI.Length L = 1 "Length";
  parameter Modelica.Units.SI.Length B = 0.3 "Belt width";
  parameter Modelica.Units.SI.Length H = 0.8 "Height of the belt's top";
  Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a annotation(Placement(transformation(extent = {{-116, -16}, {-84, 16}})));
equation
  // (a look only, as Visualizers.FixedShape: no force, no torque)
  frame_a.f = zeros(3);
  frame_a.t = zeros(3);
  annotation(__fabelica(shape3d(file = "Conveyor.scad", up = {0, 0, 1})), Icon(graphics = {Rectangle(extent = {{-100, 20}, {100, -20}}, lineColor = {0, 0, 0}, fillColor = {200, 200, 200}, fillPattern = FillPattern.Solid), Text(extent = {{-100, 70}, {100, 30}}, textString = "%name")}));
end Conveyor;
