model Cylinder "A pneumatic cylinder at frame_a, along x: its rod out by its stroke while extend; its end switches"
  parameter Modelica.Units.SI.Length stroke = 0.2 "Stroke";
  parameter Modelica.Units.SI.Diameter D = 0.04 "Bore";
  parameter Modelica.Units.SI.Diameter d = 0.016 "Rod diameter";
  parameter Modelica.Units.SI.Length housing = stroke + 0.06 "Housing length";
  parameter Modelica.Units.SI.Length rodOut = 0.02 "Rod out of the housing, retracted";
  parameter Modelica.Units.SI.Length plate = 0.06 "Push plate's width (square), 10 mm thick";
  parameter Modelica.Units.SI.Time T = 0.4 "Time to most of its stroke";
  Modelica.Blocks.Interfaces.BooleanInput extend annotation(Placement(transformation(extent = {{-140, -20}, {-100, 20}})));
  Modelica.Blocks.Interfaces.BooleanOutput extended "End switch: out" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));
  Modelica.Blocks.Interfaces.BooleanOutput retracted "End switch: in" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
  Modelica.Blocks.Interfaces.RealOutput tip(unit = "m") "Push plate's face, along x from frame_a" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
  Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a annotation(Placement(transformation(origin = {0, -100}, extent = {{-16, -16}, {16, 16}}, rotation = 90)));
  Modelica.Mechanics.MultiBody.Joints.Prismatic slide(useAxisFlange = true, n = {1, 0, 0});
  Modelica.Mechanics.MultiBody.Parts.Body rod(m = 0.2, r_CM = {0, 0, 0});
  Modelica.Mechanics.Translational.Sources.Position drive(exact = false, f_crit = 1/T);
  Modelica.Blocks.Math.BooleanToReal command(realTrue = stroke, realFalse = 0);
equation
  connect(frame_a, slide.frame_a);
  connect(slide.frame_b, rod.frame_a);
  connect(extend, command.u);
  connect(command.y, drive.s_ref);
  connect(drive.flange, slide.axis);
  tip = housing + rodOut + 0.01 + slide.s;
  extended = slide.s > stroke - 0.002;
  retracted = slide.s < 0.002;
  annotation(__fabelica(shape3d(file = "Cylinder.scad", up = {0, 0, 1}, parts = {Part(name = "frame_a", frame = "frame_a"), Part(name = "rod.frame_a", frame = "rod.frame_a", density = 7850)})), Icon(graphics = {Rectangle(extent = {{-100, 30}, {60, -30}}, lineColor = {0, 0, 0}, fillColor = {176, 196, 222}, fillPattern = FillPattern.Solid), Rectangle(extent = {{60, 6}, {100, -6}}, lineColor = {0, 0, 0}, fillColor = {192, 192, 192}, fillPattern = FillPattern.Solid), Text(extent = {{-100, 80}, {100, 40}}, textString = "%name")}));
end Cylinder;
