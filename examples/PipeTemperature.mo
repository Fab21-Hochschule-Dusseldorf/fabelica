model PipeTemperature "Warm and cold water through a pipe of 20 cells, each drawn in its temperature's colour: the slugs move along, smear out and cool (3D view, colour by a variable)"
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) "z up, for the 3D view" annotation(Placement(transformation(origin = {-80, -60}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.Pulse inlet(amplitude = 60, offset = 20, width = 25, period = 20) "At the inlet: 80 degC for 5 s every 20 s, else 20" annotation(Placement(transformation(origin = {-60, 0}, extent = {{-10, -10}, {10, 10}})));
  Pipe pipe "2 m of 20 cells, the water at 0.1 m/s" annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -10}, {20, 10}})));
  Modelica.Blocks.Interfaces.RealOutput Tout(unit = "degC") "At the outlet" annotation(Placement(transformation(origin = {60, 0}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(inlet.y, pipe.Tin);
  connect(pipe.Tout, Tout);
  annotation(experiment(StopTime = 60, Interval = 0.1));
end PipeTemperature;
