model PedestrianCrossing "Pedestrian crossing on demand: the cars have green until a pedestrian presses the request button; after at least 20 s of green they get yellow (3 s), then all red (2 s), the pedestrians green (8 s), their clearance with all red (5 s) and red-yellow for the cars (1 s), back to green. The request lamp shows a request waiting. Event-driven: one phase number and the time it was entered, the request latched until the pedestrians get green"
  parameter Real TGreenMin = 20 "Cars' minimum green in s";
  parameter Real TYellow = 3 "Cars' yellow in s";
  parameter Real TAllRed = 2 "All red before the pedestrians' green in s";
  parameter Real TPedGreen = 8 "Pedestrians' green in s";
  parameter Real TClear = 5 "Pedestrians' clearance, all red, in s";
  parameter Real TRedYellow = 1 "Cars' red-yellow in s";
  Fabelica.Interfaces.BooleanInput REQ(start = true) "Request button at the crossing (held from the start: a pedestrian waits)" annotation(Placement(transformation(origin = {-100, 40}, extent = {{-2, -2}, {2, 2}})));
  Integer phase(start = 1, fixed = true) "1 cars green, 2 cars yellow, 3 all red, 4 pedestrians green, 5 clearance, 6 cars red-yellow";
  discrete Real entered(start = 0, fixed = true) "When the phase was entered, in s";
  Boolean req(start = false, fixed = true) "A request waits (the lamp)";
  Real duration "The phase's time in s";
  Boolean go "The phase's time is up (cars green: and a request waits)";
  Fabelica.Interfaces.BooleanOutput CAR_RED "Cars: red lamp" annotation(Placement(transformation(origin = {100, 50}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanOutput CAR_YELLOW "Cars: yellow lamp" annotation(Placement(transformation(origin = {100, 40}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanOutput CAR_GREEN "Cars: green lamp" annotation(Placement(transformation(origin = {100, 30}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanOutput PED_RED "Pedestrians: red lamp" annotation(Placement(transformation(origin = {100, 10}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanOutput PED_GREEN "Pedestrians: green lamp" annotation(Placement(transformation(origin = {100, 0}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanOutput WAIT "Request lamp: \"signal coming\"" annotation(Placement(transformation(origin = {100, -10}, extent = {{-2, -2}, {2, 2}})));
  discrete Real greenFrom(start = 0, fixed = true) "Observer: when the cars' green last came on";
  Fabelica.Automation.Requirements.Always noConflict(Condition = not PED_GREEN or CAR_RED and not CAR_GREEN and not CAR_YELLOW) "Pedestrians green only while the cars have red alone" annotation(Placement(transformation(origin = {-40, -50}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.Within served(Time = 30) "Pedestrians get green within 30 s of pressing the button" annotation(Placement(transformation(origin = {10, -50}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.Always minGreen(Condition = not (CAR_YELLOW and not CAR_RED) or time - greenFrom >= 15) "The cars keep green at least 15 s before their yellow" annotation(Placement(transformation(origin = {60, -50}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.Always aspect(Condition = not (CAR_GREEN and (CAR_RED or CAR_YELLOW)) and (CAR_RED or CAR_YELLOW or CAR_GREEN) and (PED_RED <> PED_GREEN)) "Each signal head shows a valid aspect: green alone, one of the cars' lamps lit, pedestrians red or green" annotation(Placement(transformation(origin = {110, -50}, extent = {{-20, -20}, {20, 20}})));
equation
  duration = if pre(phase) == 1 then TGreenMin elseif pre(phase) == 2 then TYellow elseif pre(phase) == 3 then TAllRed elseif pre(phase) == 4 then TPedGreen elseif pre(phase) == 5 then TClear else TRedYellow;
  go = time >= pre(entered) + duration and (pre(phase) <> 1 or pre(req));
  when go then
    phase = if pre(phase) == 6 then 1 else pre(phase) + 1;
    entered = time;
  end when;
  when {initial(), REQ and phase <> 4, phase == 4} then
    req = REQ and phase <> 4;
  end when;
  CAR_GREEN = phase == 1;
  CAR_YELLOW = phase == 2 or phase == 6;
  CAR_RED = phase >= 3;
  PED_GREEN = phase == 4;
  PED_RED = not PED_GREEN;
  WAIT = req;
  when CAR_GREEN then
    greenFrom = time;
  end when;
  connect(REQ, served.Trigger) annotation(Line(points = {{-100, 40}, {-20, 40}, {-20, -42}, {-12, -42}}, color = {255, 0, 255}));
  connect(PED_GREEN, served.Response) annotation(Line(points = {{100, 0}, {80, 0}, {80, -20}, {-16, -20}, {-16, -56}, {-12, -56}}, color = {255, 0, 255}));
  annotation(experiment(StopTime = 300, Interval = 0.1));
end PedestrianCrossing;
