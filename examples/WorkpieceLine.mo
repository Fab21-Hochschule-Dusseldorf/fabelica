model WorkpieceLine "A belt with a workpiece source, a light barrier and a bin: workpieces as rigid bodies (Rapier, run beside the model)"
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) "Gravity down along z: z up, as the Handling parts have it" annotation(Placement(transformation(origin = {-90, -90}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Conveyor belt(Length = 1500, Width = 150, Height = 300, Speed = 200) "The belt: 1.5 m at 200 mm/s" annotation(Placement(transformation(origin = {-10, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBelt(r = {0, 0, 0}, animation = false) "The belt's start at the origin" annotation(Placement(transformation(origin = {-10, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.WorkpieceSource source(Size = 50, Mass = 0.2, Period = 2) "A cube every 2 s" annotation(Placement(transformation(origin = {-50, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {0.1, 0, 0.305}, animation = false) "Above the belt, 100 mm from its start" annotation(Placement(transformation(origin = {-50, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.LightBarrier barrier(Width = 250) "At 1 m along the belt" annotation(Placement(transformation(origin = {30, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBarrier(r = {1.0, 0, 0.325}, animation = false) "Across the belt at 1 m, half a cube above it" annotation(Placement(transformation(origin = {30, -60}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.WorkpieceSink bin(Length = 300, Width = 300, Height = 200) "The bin behind the belt's end" annotation(Placement(transformation(origin = {70, -20}, extent = {{-12, -12}, {12, 12}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBin(r = {1.65, 0, 0}, animation = false) "Behind the belt's end, on the floor" annotation(Placement(transformation(origin = {70, -60}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.BooleanConstant run(k = true) "The belt runs" annotation(Placement(transformation(origin = {-50, 30}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.BooleanOutput Blocked "The barrier's output" annotation(Placement(transformation(origin = {100, 10}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Released "How many the source let go" annotation(Placement(transformation(origin = {100, 40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Collected "How many the bin took" annotation(Placement(transformation(origin = {100, -20}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(world.frame_b, toBelt.frame_a);
  connect(toBelt.frame_b, belt.frame_a);
  connect(world.frame_b, toSource.frame_a);
  connect(toSource.frame_b, source.frame_a);
  connect(world.frame_b, toBarrier.frame_a);
  connect(toBarrier.frame_b, barrier.frame_a);
  connect(world.frame_b, toBin.frame_a);
  connect(toBin.frame_b, bin.frame_a);
  connect(run.y, belt.Run);
  connect(barrier.Blocked, Blocked);
  connect(source.Count, Released);
  connect(bin.Count, Collected);
  annotation(experiment(StopTime = 30, Interval = 0.01));
end WorkpieceLine;
