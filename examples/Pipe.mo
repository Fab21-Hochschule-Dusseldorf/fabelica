model Pipe "Water through a pipe of n cells, each mixed, each cooling towards the room; drawn in 3D, each cell's water in its temperature's colour"
  model Cell "A cell of the pipe as the 3D view draws it: a piece of glass tube, the water in it in its temperature's colour"
    parameter Real x(unit = "m") = 0 "Its middle along the pipe";
    parameter Real Length(unit = "mm") = 100 "Its length (its look)";
    parameter Real Diameter(unit = "mm") = 60 "The tube's inside (its look)";
    input Real T(unit = "degC") "Its water's temperature";
    outer Modelica.Mechanics.MultiBody.World world;
    Modelica.Mechanics.MultiBody.Parts.Fixed at(r = {x, 0, 0.6}, animation = false) "Where it is: its middle, the pipe along x";
    annotation(__fabelica(shape3d(file = "PipeCell.scad", up = {0, 0, 1}, parts = {
      Part(name = "tube", frame = "at.frame_b", opacity = 0.25),
      Part(name = "water", frame = "at.frame_b", color = DynamicSelect(20, T), colorRange = {20, 80})})));
  end Cell;
  constant Integer n = 20 "Cells";
  parameter Real L(unit = "m") = 2 "Its length";
  parameter Real v(unit = "m/s") = 0.1 "The water's speed";
  parameter Real tau(unit = "s") = 120 "How fast a cell's water cools towards the room: its time constant";
  parameter Real Troom(unit = "degC") = 20 "The room";
  Modelica.Blocks.Interfaces.RealInput Tin(unit = "degC") "At the inlet" annotation(Placement(transformation(extent = {{-140, -20}, {-100, 20}})));
  Modelica.Blocks.Interfaces.RealOutput Tout(unit = "degC") "At the outlet" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
  Real T[n](each unit = "degC", each start = 20, each fixed = true) "Each cell's water";
  Cell cell[n](x = {(i - 0.5) * L / n for i in 1:n}, each Length = 1000 * L / n, T = T) "The cells, drawn";
equation
  // (each cell mixed, the water carried from one into the next at v; each cooling towards the room)
  der(T[1]) = v * n / L * (Tin - T[1]) - (T[1] - Troom) / tau;
  for i in 2:n loop
    der(T[i]) = v * n / L * (T[i - 1] - T[i]) - (T[i] - Troom) / tau;
  end for;
  Tout = T[n];
  annotation(Icon(graphics = {Rectangle(extent = {{-100, 30}, {100, -30}}, lineColor = {63, 63, 70}, fillColor = {191, 219, 254}, fillPattern = FillPattern.Solid), Line(points = {{-60, 0}, {60, 0}}, color = {37, 99, 235}, arrow = {Arrow.None, Arrow.Filled}), Text(extent = {{-150, 80}, {150, 40}}, textString = "%name")}));
end Pipe;
