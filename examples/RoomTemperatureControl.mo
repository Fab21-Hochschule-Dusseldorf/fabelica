model RoomTemperatureControl "Room temperature control: a room of 2 MJ/K losing 150 W/K to the outside, heated by a radiator (its body and its water 134 kJ/K, 120 W/K to the room) from a heater of 10 kW. A thermostat on the wall measures the room with a lag of 2 min, and a PI controller (8 % per K, integral time 40 min) holds the set point. In the morning the room is at 19 degC: the controller heats it to its set point of 21 degC, overshoots and swings in. Its requirements: the room between 18 and 25 degC, the heater never at its limits, the radiator never above 85 degC, the room within 1 K of its set point from 6 h on; proven for all time for any set point between 20 and 22 degC and any outside temperature between -10 and -3 degC, the internal gains changing at every step between 0 and 0.5 kW"
  Fabelica.Thermal.Room room(C = 2000, UA = 150, TemperatureStart = 19) "The room: 2 MJ/K, 150 W/K to the outside; 19 degC in the morning" annotation(Placement(transformation(origin = {45, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Thermal.WallCapacity radiator(Mass = 134, cp = 1, UA_inner = 120, TemperatureStart = 45) "The radiator: its body and its water 134 kJ/K, 120 W/K to the room" annotation(Placement(transformation(origin = {-5, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Instrumentation.SensorLag thermostat(T1 = 120) "The thermostat on the wall: a lag of 2 min" annotation(Placement(transformation(origin = {5, 45}, extent = {{-10, -10}, {10, 10}}, rotation = 180)));
  Fabelica.Automation.Control.PIDController tic(Kp = 8, Tn = 2400, YStart = 36.5) "PI controller: 8 % per K, integral time 40 min" annotation(Placement(transformation(origin = {-75, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Gain power(k = 10/100) "The heater: 10 kW at 100 %" annotation(Placement(transformation(origin = {-40, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput SP(start = 21, min = 15, max = 25) "Set point, degC" annotation(Placement(transformation(origin = {-110, 4}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput TOUT(start = -5, min = -20, max = 15) "Outside temperature, degC" annotation(Placement(transformation(origin = {10, 25}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Interfaces.RealInput GAINS(start = 0.25, min = 0, max = 2) "Internal gains, kW: people, devices, the sun" annotation(Placement(transformation(origin = {10, -25}, extent = {{-2, -2}, {2, 2}})));
  Fabelica.Automation.Requirements.InRange comfort(Min = 18, Max = 25) "The room between 18 and 25 degC" annotation(Placement(transformation(origin = {110, 20}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.InRange heater(Min = 1, Max = 99) "The heater never at its limits, between 1 and 99 %: the loop stays linear" annotation(Placement(transformation(origin = {-40, -55}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.InRange radiatorSafe(U = radiator.T, Max = 85) "The radiator never above 85 degC" annotation(Placement(transformation(origin = {-5, -40}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Automation.Requirements.Settles settled(Tolerance = 1, Time = 21600) "The room within 1 K of its set point from 6 h after the start on" annotation(Placement(transformation(origin = {110, -30}, extent = {{-20, -20}, {20, 20}})));
equation
  connect(room.M, radiator.M) annotation(Line(points = {{67, -8}, {72, -8}, {72, 27.5}, {-9, 27.5}, {-9, 10}}));
  connect(SP, tic.SP) annotation(Line(points = {{-110, 4}, {-86, 4}}));
  connect(thermostat.Y, tic.PV) annotation(Line(points = {{-6, 45}, {-87.75, 45}, {-87.75, 0}, {-86, 0}}));
  connect(tic.Y, power.u) annotation(Line(points = {{-64, 0}, {-52, 0}}));
  connect(power.y, radiator.Q_In) annotation(Line(points = {{-29, 0}, {-14, 0}, {-14, -12}, {-1, -12}, {-1, -10}}));
  connect(radiator.Q, room.Q) annotation(Line(points = {{-1, 10}, {-1, 12}, {20, 12}, {20, 8}, {23, 8}}));
  connect(TOUT, room.TOutside) annotation(Line(points = {{10, 25}, {45, 25}, {45, 22}}));
  connect(GAINS, room.QGains) annotation(Line(points = {{10, -25}, {20, -25}, {20, -8}, {23, -8}}));
  connect(room.T, thermostat.U) annotation(Line(points = {{67, 8}, {70, 8}, {70, 45}, {16, 45}}));
  connect(room.T, comfort.U) annotation(Line(points = {{67, 8}, {85.5, 8}, {85.5, 26}, {88, 26}}));
  connect(tic.Y, heater.U) annotation(Line(points = {{-64, 0}, {-62.25, 0}, {-62.25, -42}, {-64.5, -42}, {-64.5, -49}, {-62, -49}}));
  connect(room.T, settled.U) annotation(Line(points = {{67, 8}, {84, 8}, {84, -38}, {88, -38}}));
  connect(SP, settled.Reference) annotation(Line(points = {{-110, 4}, {-88, 4}, {-88, -30}, {88, -30}}));
  annotation(experiment(StopTime = 43200, Interval = 60));
end RoomTemperatureControl;
