model IndexingStation "An indexing station in 3D, by a step chain: a servo linear axis carries a rotary table out to 300 mm, the table turns a quarter, the axis comes back, the table turns back, over and over; each step on once the axis or the table is in position. Open the 3D view to watch it; the parts' looks are made from their parameters"
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) "Gravity down along z: z up, as the Handling parts have it" annotation(Placement(transformation(origin = {-60, -40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.LinearAxis axis(Stroke = 400, Speed = 250, Height = 60) "The axis on the floor at its origin, along x" annotation(Placement(transformation(origin = {0, 0}, extent = {{-12, -12}, {12, 12}})));
  Fabelica.Handling.RotaryTable table(Diameter = 300, Height = 120, Speed = 90) "On the axis's carriage, turning with its frame_b" annotation(Placement(transformation(origin = {60, 0}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Blocks.Sources.RealExpression out(y = if chain.Active[1] or chain.Active[2] then 300 else 0) "The axis's target, mm: out in steps 1 and 2" annotation(Placement(transformation(origin = {-80, 20}, extent = {{-40, -8}, {40, 8}})));
  Modelica.Blocks.Sources.RealExpression quarter(y = if chain.Active[2] or chain.Active[3] then 90 else 0) "The table's target, deg: a quarter turn in steps 2 and 3" annotation(Placement(transformation(origin = {-80, 40}, extent = {{-40, -8}, {40, 8}})));
  Fabelica.Automation.Logic.StepChain chain(N = 4) "The sequence: 1 out, 2 turn, 3 back, 4 turn back" annotation(Placement(transformation(origin = {140, 10}, extent = {{-30, -30}, {30, 30}})));
  Modelica.Blocks.Sources.BooleanExpression start(y = time < 0.5 or chain.Done) "Starts at once, and again when done" annotation(Placement(transformation(origin = {70, 34}, extent = {{-30, -6}, {30, 6}})));
  Fabelica.Interfaces.IntegerOutput STEP "PLC: the step (0: idle)" annotation(Placement(transformation(origin = {185, 34}, extent = {{-2, -2}, {2, 2}})));
equation
  connect(world.frame_b, axis.frame_a) annotation(Line(points = {{-50, -40}, {-7.25, -40}, {-7.25, -7.25}}));
  connect(axis.frame_b, table.frame_a) annotation(Line(points = {{7.25, -7.25}, {7.25, -16}, {52.75, -16}, {52.75, -7.25}}));
  connect(out.y, axis.Target) annotation(Line(points = {{-36, 20}, {-24, 20}, {-24, 0}, {-13.25, 0}}));
  connect(quarter.y, table.Target) annotation(Line(points = {{-36, 40}, {36, 40}, {36, 0}, {46.75, 0}}));
  connect(start.y, chain.Start) annotation(Line(points = {{103, 34}, {107, 34}}));
  connect(axis.InPosition, chain.Transition[1]) annotation(Line(points = {{13.25, 3.625}, {30, 3.625}, {30, 23.5}, {107, 23.5}}));
  connect(table.InPosition, chain.Transition[2]) annotation(Line(points = {{73.25, 3.625}, {100, 3.625}, {100, 14.5}, {107, 14.5}}));
  connect(axis.InPosition, chain.Transition[3]) annotation(Line(points = {{13.25, 3.625}, {30, 3.625}, {30, 5.5}, {107, 5.5}}));
  connect(table.InPosition, chain.Transition[4]) annotation(Line(points = {{73.25, 3.625}, {100, 3.625}, {100, -3.5}, {107, -3.5}}));
  connect(chain.Step, STEP) annotation(Line(points = {{173, 34}, {185, 34}}));
  annotation(experiment(StopTime = 30, Interval = 0.02));
end IndexingStation;
