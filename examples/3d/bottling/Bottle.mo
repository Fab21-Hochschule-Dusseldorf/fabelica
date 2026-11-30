model Bottle "A bottle as the 3D view draws it: where it stands, how full it is, whether it is on a belt"
  parameter Modelica.Units.SI.Diameter D = 0.07 "Diameter";
  parameter Modelica.Units.SI.Height H = 0.24 "Height";
  parameter Modelica.Units.SI.Mass mEmpty = 0.35 "Empty: its glass (the 3D view works it out of its look)";
  parameter Modelica.Units.SI.Volume V = 0.0007 "Its content, full (the 3D view works it out of its look)";
  input Real r[3] "Where it stands: the middle of its bottom (world)";
  input Real level "How full, 0..1";
  input Real active "On a belt: 1, else 0";
  Pose pose(r_0 = r, R = Modelica.Mechanics.MultiBody.Frames.nullRotation());
  annotation(__fabelica(shape3d(file = "Bottle.scad", up = {0, 0, 1}, parts = {
    Part(name = "glass", frame = "pose", density = 2500, into = "mEmpty", opacity = 0.35, visible = DynamicSelect(true, active > 0.5)),
    Part(name = "liquid", frame = "pose", into = "V", scale = {1, 1, DynamicSelect(1, level)}, visible = DynamicSelect(true, active > 0.5 and level > 0.005))})),
    Icon(graphics = {Rectangle(extent = {{-30, 60}, {30, -100}}, lineColor = {0, 0, 0}, fillColor = {170, 210, 180}, fillPattern = FillPattern.Solid), Rectangle(extent = {{-12, 100}, {12, 60}}, lineColor = {0, 0, 0}, fillColor = {170, 210, 180}, fillPattern = FillPattern.Solid)}));
end Bottle;
