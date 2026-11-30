model BottleFlow "Bottles on a line, kinematically: released on the main belt one after another, filled as they pass the filler, those too empty pushed onto the cross belt, the others off the main belt's end"
  import SI = Modelica.Units.SI;
  parameter Integer N = 10 "Bottles";
  parameter SI.Time every = 2 "A bottle released every";
  parameter Real fill[N] = {0.9, 0.9, 0.55, 0.9, 0.9, 0.9, 0.6, 0.9, 0.9, 0.9} "How full the filler makes each";
  parameter Real minLevel = 0.8 "Below: pushed off";
  parameter SI.Length L = 2 "Main belt's length (along x from the world's origin)";
  parameter SI.Length B = 0.3 "Main belt's width";
  parameter SI.Length H = 0.8 "Main belt's top";
  parameter SI.Velocity v = 0.25 "Main belt's speed";
  parameter SI.Length xFill = 0.3 "Filler's start along the main belt";
  parameter SI.Length lFill = 0.4 "Filler's length";
  parameter SI.Length xPush = 1.4 "Pusher's axis along the main belt";
  parameter SI.Length yPusher = -0.55 "Pusher's frame across the main belt (it pushes along +y)";
  parameter SI.Length Hc = 0.78 "Cross belt's top";
  parameter SI.Length Lc = 0.8 "Cross belt's length (along +y beyond the main belt)";
  parameter SI.Velocity vc = 0.2 "Cross belt's speed";
  parameter SI.Diameter D = 0.07 "Bottles' diameter";
  // what the bottles weigh on the main belt: the drive's load once the belt is kinetic
  parameter SI.Mass mEmpty = 0.35 "An empty bottle";
  parameter SI.Volume V = 0.0007 "A bottle's content, full";
  parameter SI.Density rho = 1000 "The content's density";
  parameter Real mu = 0.03 "The belt's resistance per weight carried";
  Modelica.Blocks.Interfaces.RealInput tip(unit = "m") "The pusher's plate face along its axis" annotation(Placement(transformation(extent = {{-140, -20}, {-100, 20}})));
  Modelica.Blocks.Interfaces.BooleanOutput push "The pusher out" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));
  output Real r[N, 3] "The bottles' places: the middle of their bottom (world)";
  output Real level[N] "How full";
  output Real active[N] "On a belt: 1, else 0";
  Real x[N] "Along the main belt";
  Real y[N](each start = 0, each fixed = true) "Across the main belt; along the cross belt beyond its edge";
  SI.Mass m[N] "Each bottle's mass";
  SI.Force load "The bottles' weight on the main belt";
  SI.Force pull "The force the main belt's drive needs for them";
protected
  parameter SI.Time t0[N] = {(i - 1)*every for i in 1:N};
  parameter Boolean reject[N] = {fill[i] < minLevel for i in 1:N} "Too empty: pushed off";
  Real face "The plate's face across the main belt (world y)";
equation
  face = yPusher + tip;
  // (kinematic, at fixed steps: its switches need no events, noEvent; rumoca has none in array equations yet)
  for i in 1:N loop
    // one too empty stops at the pusher's axis (the plate holds it), the others go on with the belt
    x[i] = noEvent(if reject[i] then min(max(v*(time - t0[i]), 0), xPush) else max(v*(time - t0[i]), 0));
    level[i] = fill[i]*noEvent(min(max((x[i] - xFill)/lFill, 0), 1));
    // the plate pushes, it never pulls; beyond the main belt's edge the cross belt takes it on
    der(y[i]) = noEvent(if y[i] > B/2 then vc else if reject[i] and x[i] >= xPush - 1e-6 and face + D/2 > y[i] then (face + D/2 - y[i])/0.02 else 0);
    r[i, :] = {x[i], y[i], noEvent(if y[i] > B/2 + D/2 then Hc else H)};
    active[i] = noEvent(if time >= t0[i] and x[i] <= L and y[i] < B/2 + 0.05 + Lc then 1 else 0);
    m[i] = mEmpty + rho*V*level[i];
  end for;
  push = noEvent(sum(if reject[i] and x[i] >= xPush - 1e-6 and y[i] <= B/2 then 1 else 0 for i in 1:N)) > 0.5;
  load = noEvent(sum(if active[i] > 0.5 and y[i] <= B/2 then m[i]*Modelica.Constants.g_n else 0 for i in 1:N));
  pull = mu*load;
  annotation(Icon(graphics = {Rectangle(extent = {{-100, 40}, {100, -40}}, lineColor = {0, 0, 0}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid), Text(extent = {{-100, 30}, {100, -30}}, textString = "%name")}));
end BottleFlow;
