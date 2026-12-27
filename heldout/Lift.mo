model Lift "Lift for three floors (3 m apart): the cabin runs at 0.5 m/s, its doors take 2 s to open or close and stay open 4 s. One call button per floor. The PLC program (cycle 50 ms) registers a call on the button's rise, keeps its direction while calls lie ahead (collective control), stops at a floor with a call, opens the doors there and clears that call; a call for the floor whose doors are opening or open is answered already. Started at floor 1, doors closed, a call for floor 3 waiting"
  parameter Real H = 3 "Floor height in m";
  parameter Real VCabin = 0.5 "Cabin speed in m/s";
  parameter Real TDoor = 2 "Doors' opening or closing time in s";
  parameter Real TDwell = 4 "Doors held open in s";
  parameter Real Ts = 0.05 "PLC cycle in s";
  Fabelica.Interfaces.BooleanInput CALL1(start = false) "Call button at floor 1" annotation(Placement(transformation(origin = {-120, 40}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanInput CALL2(start = false) "Call button at floor 2" annotation(Placement(transformation(origin = {-120, 30}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanInput CALL3(start = true) "Call button at floor 3 (pressed from the start)" annotation(Placement(transformation(origin = {-120, 20}, extent = {{-2, -2}, {2, 2}})));
  // The plant
  Real z(start = 0, fixed = true) "Cabin height in m, floor 1 at 0";
  Real door(start = 0, fixed = true) "Doors: 0 closed, 1 open";
  Boolean AT1 = abs(z) < 0.02 "Floor switch at floor 1";
  Boolean AT2 = abs(z - H) < 0.02 "Floor switch at floor 2";
  Boolean AT3 = abs(z - 2*H) < 0.02 "Floor switch at floor 3";
  Boolean DOOR_OPEN = door > 0.99 "Doors fully open";
  Boolean DOOR_CLOSED = door < 0.01 "Doors closed";
  // The PLC's outputs
  Fabelica.Interfaces.BooleanOutput UP "Motor up" annotation(Placement(transformation(origin = {120, 40}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanOutput DOWN "Motor down" annotation(Placement(transformation(origin = {120, 30}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanOutput OPEN "Door drive: open" annotation(Placement(transformation(origin = {120, 20}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.BooleanOutput CLOSE "Door drive: close" annotation(Placement(transformation(origin = {120, 10}, extent = {{-2, -2}, {2, 2}})));
  // The PLC's memory
  Integer mode(start = 0, fixed = true) "0 standing, doors closed; 1 doors opening; 2 doors open; 3 doors closing; 4 up; 5 down";
  Integer floor(start = 1, fixed = true) "The floor last passed or stood at";
  Boolean dirUp(start = true, fixed = true) "Direction kept: up";
  Boolean req1(start = false, fixed = true) "Call for floor 1 registered";
  Boolean req2(start = false, fixed = true) "Call for floor 2 registered";
  Boolean req3(start = false, fixed = true) "Call for floor 3 registered";
  Boolean last1(start = false, fixed = true) "CALL1 in the cycle before";
  Boolean last2(start = false, fixed = true) "CALL2 in the cycle before";
  Boolean last3(start = false, fixed = true) "CALL3 in the cycle before";
  Real dwell(start = 0, fixed = true) "Time the doors have been open in s";
  Integer atNow "The floor whose switch is on, 0 none";
  Boolean serving "The doors opening or open at a floor";
  Boolean call1 "Call for floor 1, with a new one";
  Boolean call2 "Call for floor 2, with a new one";
  Boolean call3 "Call for floor 3, with a new one";
  Boolean opened "The doors just came open";
  Boolean arrived "A new floor reached";
  Boolean reqHere "A call for the floor it is at";
  Boolean reqAbove "A call above";
  Boolean reqBelow "A call below";
  Fabelica.Automation.Requirements.Always closedWhileMoving(Condition = not (UP or DOWN) or DOOR_CLOSED) "The cabin never moves with its doors open" annotation(Placement(transformation(origin = {-60, -60}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.Always openAtFloor(Condition = DOOR_CLOSED or abs(z) < 0.05 or abs(z - H) < 0.05 or abs(z - 2*H) < 0.05) "The doors open only with the cabin at a floor (within 5 cm)" annotation(Placement(transformation(origin = {-10, -60}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.Within served3(Time = 60, Response = AT3 and DOOR_OPEN) "A call at floor 3 is answered within 60 s: the cabin there, its doors open" annotation(Placement(transformation(origin = {40, -60}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.InRange inShaft(U = z, Min = -0.05, Max = 2*H + 0.05) "The cabin never beyond the end floors" annotation(Placement(transformation(origin = {90, -60}, extent = {{-20, -20}, {20, 20}})));
equation
  der(z) = if UP then VCabin elseif DOWN then -VCabin else 0;
  der(door) = if OPEN and door < 1 then 1/TDoor elseif CLOSE and door > 0 then -1/TDoor else 0;
  connect(CALL3, served3.Trigger) annotation(Line(points = {{-120, 20}, {10, 20}, {10, -52}, {18, -52}}, color = {255, 0, 255}));
algorithm
  // The PLC program: each cycle the next state from the one before (pre)
  when sample(0, Ts) then
    // where the cabin is
    atNow := if AT1 then 1 elseif AT2 then 2 elseif AT3 then 3 else 0;
    arrived := atNow <> 0 and atNow <> pre(floor);
    floor := if atNow <> 0 then atNow else pre(floor);
    // calls, on the button's rise; the floor whose doors are opening or open takes none
    serving := pre(mode) == 1 or pre(mode) == 2;
    call1 := pre(req1) or CALL1 and not pre(last1) and not (atNow == 1 and serving);
    call2 := pre(req2) or CALL2 and not pre(last2) and not (atNow == 2 and serving);
    call3 := pre(req3) or CALL3 and not pre(last3) and not (atNow == 3 and serving);
    last1 := CALL1;
    last2 := CALL2;
    last3 := CALL3;
    reqHere := floor == 1 and call1 or floor == 2 and call2 or floor == 3 and call3;
    reqAbove := floor < 2 and call2 or floor < 3 and call3;
    reqBelow := floor > 1 and call1 or floor > 2 and call2;
    // the sequence
    dirUp := pre(dirUp);
    if pre(mode) == 0 then
      if pre(dirUp) and reqAbove or not pre(dirUp) and not reqBelow and reqAbove then
        mode := 4;
        dirUp := true;
      elseif reqBelow then
        mode := 5;
        dirUp := false;
      elseif reqHere then
        mode := 1;
      else
        mode := 0;
      end if;
    elseif pre(mode) == 1 then
      mode := if DOOR_OPEN then 2 else 1;
    elseif pre(mode) == 2 then
      mode := if pre(dwell) + Ts >= TDwell then 3 else 2;
    elseif pre(mode) == 3 then
      mode := if DOOR_CLOSED then 0 else 3;
    elseif pre(mode) == 4 then
      mode := if arrived and reqHere then 1 elseif arrived and floor == 3 then 0 else 4;
    else
      mode := if arrived and reqHere then 1 elseif arrived and floor == 1 then 0 else 5;
    end if;
    dwell := if pre(mode) == 2 and mode == 2 then pre(dwell) + Ts else 0;
    // the doors just opened: that floor's call is answered
    opened := pre(mode) == 1 and mode == 2;
    req1 := call1 and not (opened and floor == 1);
    req2 := call2 and not (opened and floor == 2);
    req3 := call3 and not (opened and floor == 3);
    UP := mode == 4;
    DOWN := mode == 5;
    OPEN := mode == 1;
    CLOSE := mode == 3;
  end when;
  annotation(experiment(StopTime = 120, Interval = 0.05));
end Lift;
