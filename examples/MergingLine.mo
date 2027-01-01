model MergingLine "Two lines merged onto one belt by turns: a stopper on each before the junction, the model's logic lets one go at a time (material flow, MuS V8)"
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) "Gravity down along z: z up, as the Handling parts have it" annotation(Placement(transformation(origin = {-90, -90}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Conveyor belt(Length = 2000, Width = 150, Height = 300, Speed = 200) "The main belt, line A's start: 2 m at 200 mm/s" annotation(Placement(transformation(origin = {-50, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBelt(r = {0, 0, 0}, animation = false) "The main belt's start at the origin" annotation(Placement(transformation(origin = {-50, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.WorkpieceSource sourceA(Size = 50, Mass = 0.2, Period = 5, Arrivals = Fabelica.Handling.Distribution.Exponential) "Line A: a cube every 5 s on average" annotation(Placement(transformation(origin = {-80, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSourceA(r = {0.1, 0, 0.305}, animation = false) "Above the main belt, 100 mm from its start" annotation(Placement(transformation(origin = {-80, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Stopper stopA "Line A's stopper, 300 mm before the junction" annotation(Placement(transformation(origin = {-20, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toStopA(r = {0.55, 0, 0.3}, animation = false) "At 0.55 m on the main belt" annotation(Placement(transformation(origin = {-20, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Conveyor beltB(Length = 1120, Width = 150, Height = 300, Speed = 200) "Line B's belt, at a right angle to the main belt, its end at the main belt's side" annotation(Placement(transformation(origin = {10, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedRotation toBeltB(r = {0.85, -1.2, 0}, n = {0, 0, 1}, angle = 90, animation = false) "Its start 1.2 m beside the main belt, along y towards it" annotation(Placement(transformation(origin = {10, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.WorkpieceSource sourceB(Size = 50, Mass = 0.2, Period = 5, Arrivals = Fabelica.Handling.Distribution.Exponential) "Line B: a cube every 5 s on average" annotation(Placement(transformation(origin = {40, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSourceB(r = {0.85, -1.1, 0.305}, animation = false) "Above line B's belt, 100 mm from its start" annotation(Placement(transformation(origin = {40, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Stopper stopB "Line B's stopper, 220 mm before its belt's end" annotation(Placement(transformation(origin = {70, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedRotation toStopB(r = {0.85, -0.3, 0.3}, n = {0, 0, 1}, angle = 90, animation = false) "On line B's belt, x along it" annotation(Placement(transformation(origin = {70, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Guide guide(Length = 500, Thickness = 8, Bottom = 5, Top = 60) "A rail along the main belt's far side at the junction: what comes from line B stays on the belt" annotation(Placement(transformation(origin = {100, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toGuide(r = {0.65, 0.085, 0.3}, animation = false) "Beside the main belt's far edge, from 0.65 m on" annotation(Placement(transformation(origin = {100, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.WorkpieceSink bin(Length = 300, Width = 300, Height = 200) "The bin behind the main belt's end" annotation(Placement(transformation(origin = {130, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBin(r = {2.15, 0, 0}, animation = false) "Behind the main belt's end, on the floor" annotation(Placement(transformation(origin = {130, -60}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.BooleanConstant run(k = true) "Both belts run" annotation(Placement(transformation(origin = {-80, 30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Collected "How many the bin took" annotation(Placement(transformation(origin = {160, 30}, extent = {{-10, -10}, {10, 10}})));
  parameter Real Gap(unit = "s") = 2 "Between two releases: the one let go is past the junction";
  discrete Real released(start = -10, fixed = true) "When the last one was let go";
  discrete Integer last(start = 2, fixed = true) "The line let go last: 1 A, 2 B";
  discrete Boolean openA(start = false, fixed = true) "Line A's stopper open: from the decision until it holds none";
  discrete Boolean openB(start = false, fixed = true) "Line B's stopper open";
  Boolean free = time - pre(released) >= Gap "The junction free: the last one let go is past it";
equation
  connect(world.frame_b, toBelt.frame_a);
  connect(toBelt.frame_b, belt.frame_a);
  connect(world.frame_b, toSourceA.frame_a);
  connect(toSourceA.frame_b, sourceA.frame_a);
  connect(world.frame_b, toStopA.frame_a);
  connect(toStopA.frame_b, stopA.frame_a);
  connect(world.frame_b, toBeltB.frame_a);
  connect(toBeltB.frame_b, beltB.frame_a);
  connect(world.frame_b, toSourceB.frame_a);
  connect(toSourceB.frame_b, sourceB.frame_a);
  connect(world.frame_b, toStopB.frame_a);
  connect(toStopB.frame_b, stopB.frame_a);
  connect(world.frame_b, toGuide.frame_a);
  connect(toGuide.frame_b, guide.frame_a);
  connect(world.frame_b, toBin.frame_a);
  connect(toBin.frame_b, bin.frame_a);
  connect(run.y, belt.Run);
  connect(run.y, beltB.Run) annotation(Line(points = {{-69, 30}, {-5, 30}, {-5, -20}, {-3.25, -20}}));
  connect(bin.Count, Collected);
  // (where the junction is free and one waits: the one whose turn it is goes, or the only one
  // waiting; its stopper open until it holds none, the one it held let go)
  when free and (stopA.Holding or stopB.Holding) then
    released = time;
    last = if stopA.Holding and (not stopB.Holding or pre(last) == 2) then 1 else 2;
    openA = last == 1;
    openB = last == 2;
  elsewhen {not stopA.Holding, not stopB.Holding} then
    released = pre(released);
    last = pre(last);
    openA = pre(openA) and stopA.Holding;
    openB = pre(openB) and stopB.Holding;
  end when;
  stopA.Stop = not openA;
  stopB.Stop = not openB;
  annotation(experiment(StopTime = 300, Interval = 0.1));
end MergingLine;
