model InvertedPendulum "An inverted pendulum on a cart, a MultiBody model: swung up from hanging by its energy, with a learned correction of at most 2 V (UseLearned), caught upright by a state feedback, then held there by a LinearMPC; the cart's drive is commanded in V, at most 10 V"
  model CartPendulum "A pendulum on a cart on a rail: the cart driven by a servo commanded in V, its friction viscous and dry, the pendulum's angle zero upright; masses and friction as identified on a laboratory cart pendulum (Chalupa and Bobal, 2008)"
    parameter Modelica.Units.SI.Mass CartMass = 4.0 "Cart mass";
    parameter Modelica.Units.SI.Mass PendulumMass = 0.36 "The pendulum's moving mass";
    parameter Modelica.Units.SI.Length CenterOfMass = 0.420 "Pivot to the pendulum's center of mass";
    parameter Modelica.Units.SI.Inertia PivotInertia = 0.08433 "The pendulum's inertia about its pivot";
    final parameter Modelica.Units.SI.Inertia CenterInertia = PivotInertia - PendulumMass*CenterOfMass^2;
    parameter Modelica.Units.SI.Inertia AxialInertia = 0.0001 "Inertia about the rod's axis, estimated: it has no part in the planar motion";
    parameter Modelica.Units.SI.TranslationalDampingConstant CartDamping = 6.5 "Viscous cart friction";
    parameter Modelica.Units.SI.Force CartCoulombFriction = 15 "Dry cart friction";
    parameter Modelica.Units.SI.Velocity FrictionSmoothingSpeed = 0.01 "Speed scale of the dry friction's smooth approximation, tanh(v/this): a numerical choice, not identified; no sticking";
    parameter Modelica.Units.SI.RotationalDampingConstant PivotDamping = 0.00652 "Viscous pivot friction";
    parameter Real AmplifierGain(unit = "N/V") = 7.5 "Servo amplifier: force per volt";
    parameter Modelica.Units.SI.Voltage VoltageLimit = 10 "Command voltage limit";
    parameter Modelica.Units.SI.Position InitialPosition = 0;
    parameter Modelica.Units.SI.Angle InitialAngle = 0 "Zero upright, pi hanging; positive tilts the pendulum toward positive cart travel";

    inner Modelica.Mechanics.MultiBody.World world(n = {0, -1, 0}, g = 9.81, enableAnimation = false)
      annotation(Placement(transformation(origin = {-80, 30}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Mechanics.MultiBody.Joints.Prismatic slide(
      n = {1, 0, 0}, useAxisFlange = true, animation = false,
      s(start = InitialPosition, fixed = true), v(start = 0, fixed = true)) "The cart's rail"
      annotation(Placement(transformation(origin = {-40, 30}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Mechanics.MultiBody.Parts.Body cart(
      m = CartMass, r_CM = {0, 0, 0}, animation = false)
      annotation(Placement(transformation(origin = {-5, 50}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Mechanics.MultiBody.Joints.Revolute pivot(
      n = {0, 0, -1}, useAxisFlange = true, animation = false,
      phi(start = InitialAngle, fixed = true), w(start = 0, fixed = true)) "The pendulum's pivot on the cart"
      annotation(Placement(transformation(origin = {10, 30}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Mechanics.MultiBody.Parts.Body pendulum(
      m = PendulumMass, r_CM = {0, CenterOfMass, 0},
      I_11 = CenterInertia, I_22 = AxialInertia, I_33 = CenterInertia,
      animation = false)
      annotation(Placement(transformation(origin = {50, 30}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Mechanics.Translational.Sources.Force drive "The servo's force on the cart"
      annotation(Placement(transformation(origin = {-70, -10}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Mechanics.Translational.Components.Damper cartFriction(d = CartDamping)
      annotation(Placement(transformation(origin = {-30, -10}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Mechanics.Translational.Sources.Force cartDryFriction
      annotation(Placement(transformation(origin = {-30, -40}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Mechanics.Rotational.Components.Damper pivotFriction(d = PivotDamping)
      annotation(Placement(transformation(origin = {20, -10}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Blocks.Nonlinear.Limiter commandLimit(uMax = VoltageLimit, uMin = -VoltageLimit)
      annotation(Placement(transformation(origin = {-78, -85}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Blocks.Math.Gain amplifier(k = AmplifierGain)
      annotation(Placement(transformation(origin = {-48, -85}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Blocks.Sources.RealExpression dryFrictionLaw(
      y = -CartCoulombFriction*Modelica.Math.tanh(slide.v/FrictionSmoothingSpeed))
      annotation(Placement(transformation(origin = {-70, -55}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Blocks.Sources.RealExpression positionMeasurement(y = slide.s)
      annotation(Placement(transformation(origin = {70, 50}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Blocks.Sources.RealExpression velocityMeasurement(y = slide.v)
      annotation(Placement(transformation(origin = {70, 30}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Blocks.Sources.RealExpression angleMeasurement(y = pivot.phi)
      annotation(Placement(transformation(origin = {70, 10}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Blocks.Sources.RealExpression angularVelocityMeasurement(y = pivot.w)
      annotation(Placement(transformation(origin = {70, -10}, extent = {{-10, -10}, {10, 10}})));

    Fabelica.Interfaces.RealInput Voltage(start = 0) "Servo command in V"
      annotation(Placement(transformation(origin = {-100, -85}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Position "Cart position in m"
      annotation(Placement(transformation(origin = {100, 50}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 60}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Velocity "Cart velocity in m/s"
      annotation(Placement(transformation(origin = {100, 30}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 30}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Angle "Pendulum angle in rad, zero upright"
      annotation(Placement(transformation(origin = {100, 10}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 0}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput AngularVelocity "Pendulum angular speed in rad/s"
      annotation(Placement(transformation(origin = {100, -10}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, -30}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput AppliedForce "The servo's force in N, after the voltage limit, before the cart's friction"
      annotation(Placement(transformation(origin = {100, -30}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, -60}, extent = {{-3, -3}, {3, 3}})));
  equation
    connect(world.frame_b, slide.frame_a)
      annotation(Line(points = {{-70, 30}, {-50, 30}}, color = {95, 95, 105}));
    connect(slide.frame_b, cart.frame_a)
      annotation(Line(points = {{-30, 30}, {-20, 30}, {-20, 50}, {-15, 50}}, color = {95, 95, 105}));
    connect(slide.frame_b, pivot.frame_a)
      annotation(Line(points = {{-30, 30}, {0, 30}}, color = {95, 95, 105}));
    connect(pivot.frame_b, pendulum.frame_a)
      annotation(Line(points = {{20, 30}, {40, 30}}, color = {95, 95, 105}));
    connect(drive.flange, slide.axis)
      annotation(Line(points = {{-60, -10}, {-32, -10}, {-32, 36}}, color = {0, 127, 0}));
    connect(cartFriction.flange_a, slide.axis)
      annotation(Line(points = {{-40, -10}, {-32, -10}, {-32, 36}}, color = {0, 127, 0}));
    connect(cartFriction.flange_b, slide.support)
      annotation(Line(points = {{-20, -10}, {-20, -25}, {-54, -25}, {-54, 36}, {-44, 36}}, color = {0, 127, 0}));
    connect(cartDryFriction.flange, slide.axis)
      annotation(Line(points = {{-20, -40}, {-32, -40}, {-32, 36}}, color = {0, 127, 0}));
    connect(pivotFriction.flange_a, pivot.axis)
      annotation(Line(points = {{10, -10}, {10, 40}}, color = {0, 127, 0}));
    connect(pivotFriction.flange_b, pivot.support)
      annotation(Line(points = {{30, -10}, {40, -10}, {40, -30}, {0, -30}, {0, 40}, {4, 40}}, color = {0, 127, 0}));
    connect(Voltage, commandLimit.u)
      annotation(Line(points = {{-100, -85}, {-88, -85}}, color = {37, 99, 235}));
    connect(commandLimit.y, amplifier.u)
      annotation(Line(points = {{-68, -85}, {-58, -85}}, color = {37, 99, 235}));
    connect(amplifier.y, drive.f)
      annotation(Line(points = {{-38, -85}, {-38, -96}, {-95, -96}, {-95, -10}, {-82, -10}}, color = {37, 99, 235}));
    connect(amplifier.y, AppliedForce)
      annotation(Line(points = {{-38, -85}, {90, -85}, {90, -30}, {100, -30}}, color = {37, 99, 235}));
    connect(dryFrictionLaw.y, cartDryFriction.f)
      annotation(Line(points = {{-60, -55}, {-50, -55}, {-50, -40}, {-42, -40}}, color = {37, 99, 235}));
    connect(positionMeasurement.y, Position)
      annotation(Line(points = {{80, 50}, {100, 50}}, color = {37, 99, 235}));
    connect(velocityMeasurement.y, Velocity)
      annotation(Line(points = {{80, 30}, {100, 30}}, color = {37, 99, 235}));
    connect(angleMeasurement.y, Angle)
      annotation(Line(points = {{80, 10}, {100, 10}}, color = {37, 99, 235}));
    connect(angularVelocityMeasurement.y, AngularVelocity)
      annotation(Line(points = {{80, -10}, {100, -10}}, color = {37, 99, 235}));
    annotation(Diagram(coordinateSystem(extent = {{-110, -105}, {110, 70}})), Icon(graphics = {
      Rectangle(extent = {{-90, -40}, {90, -30}}, lineColor = {80, 80, 90}),
      Rectangle(extent = {{-24, -30}, {24, -10}}, lineColor = {40, 80, 120}, fillColor = {120, 175, 210}, fillPattern = FillPattern.Solid),
      Line(points = {{0, -10}, {0, 70}}, color = {30, 80, 130}, thickness = 2),
      Ellipse(extent = {{-8, 62}, {8, 78}}, fillColor = {30, 80, 130}, fillPattern = FillPattern.Solid)}),
      __fabelica(shape3d(file = "InvertedPendulum.scad", frames = {"world.frame_b", "slide.frame_b", "pivot.frame_b"})));
  end CartPendulum;

  block EnergySwingUp "Swings the pendulum up by its energy, E = J w^2/2 + m g l (cos(angle) - 1), toward zero, upright; keeps the cart off the rail's ends; its command every Ts, held between"
    parameter Modelica.Units.SI.Mass PendulumMass = 0.36;
    parameter Modelica.Units.SI.Length CenterOfMass = 0.420;
    parameter Modelica.Units.SI.Inertia PivotInertia = 0.08433;
    parameter Real SwingGain = 12 "Voltage per energy times angular speed";
    parameter Real CartCenteringGain(unit = "V/m") = 4;
    parameter Real CartVelocityGain(unit = "V.s/m") = 2;
    parameter Modelica.Units.SI.Voltage SwingLimit = 10;
    parameter Modelica.Units.SI.Position SoftTravelLimit = 0.55 "Where the cart is sent back, its position looked ahead by 0.15 s";
    parameter Modelica.Units.SI.Time Ts = 0.02 "Its cycle: a command computed continuously would switch on the soft travel limit as often as the cart crosses it, a sliding mode no solver gets past";
    Fabelica.Interfaces.RealInput Position(start = 0)
      annotation(Placement(transformation(origin = {-100, 80}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 80}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Velocity(start = 0)
      annotation(Placement(transformation(origin = {-100, 40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Angle(start = 0)
      annotation(Placement(transformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput AngularVelocity(start = 0)
      annotation(Placement(transformation(origin = {-100, -40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput TargetPosition(start = 0)
      annotation(Placement(transformation(origin = {-100, -80}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -80}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Voltage
      annotation(Placement(transformation(origin = {100, 40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Energy "Energy relative to upright in J"
      annotation(Placement(transformation(origin = {100, -40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, -40}, extent = {{-3, -3}, {3, 3}})));
  equation
    Energy = 0.5*PivotInertia*AngularVelocity^2
           + PendulumMass*Modelica.Constants.g_n*CenterOfMass*(cos(Angle) - 1);
    when sample(0, Ts) then
      Voltage = if Position + 0.15*Velocity > SoftTravelLimit then -SwingLimit
                else if Position + 0.15*Velocity < -SoftTravelLimit then SwingLimit
                else max(-SwingLimit, min(SwingLimit,
                  SwingGain*Energy*AngularVelocity*cos(Angle)
                  - CartCenteringGain*(Position - TargetPosition)
                  - CartVelocityGain*Velocity));
    end when;
    annotation(Icon(graphics = {
      Rectangle(extent = {{-90, 90}, {90, -90}}, lineColor = {25, 135, 130}, fillColor = {235, 250, 247}, fillPattern = FillPattern.Solid),
      Text(extent = {{-75, 40}, {75, 5}}, textString = "ENERGY", textColor = {15, 105, 100}),
      Text(extent = {{-75, -5}, {75, -40}}, textString = "SWING", textColor = {15, 105, 100})}));
  end EnergySwingUp;

  block StateFeedbackCatch "Catches the pendulum near upright: a feedback of the four states (cart position and speed, angle and angular speed), the gains of a 30 ms state feedback for this cart, scaled"
    parameter Real FeedbackScale = 0.65 "Scale of the gains: tuned on this model";
    parameter Real AmplifierGain(unit = "N/V") = 7.5;
    Fabelica.Interfaces.RealInput Position(start = 0)
      annotation(Placement(transformation(origin = {-100, 80}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 80}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Velocity(start = 0)
      annotation(Placement(transformation(origin = {-100, 40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Angle(start = 0)
      annotation(Placement(transformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput AngularVelocity(start = 0)
      annotation(Placement(transformation(origin = {-100, -40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput TargetPosition(start = 0)
      annotation(Placement(transformation(origin = {-100, -80}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -80}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Voltage "Voltage command before the friction feedforward"
      annotation(Placement(transformation(origin = {100, 0}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 0}, extent = {{-3, -3}, {3, 3}})));
  equation
    Voltage = FeedbackScale*(61.83*(Position - TargetPosition) + 68.0*Velocity
      + 278.3*Modelica.Math.atan2(sin(Angle), cos(Angle))
      + 63.25*AngularVelocity)/AmplifierGain;
    annotation(Icon(graphics = {
      Rectangle(extent = {{-90, 90}, {90, -90}}, lineColor = {161, 98, 7}, fillColor = {255, 251, 235}, fillPattern = FillPattern.Solid),
      Text(extent = {{-75, 40}, {75, 5}}, textString = "4-STATE", textColor = {146, 64, 14}),
      Text(extent = {{-75, -5}, {75, -40}}, textString = "CATCH", textColor = {146, 64, 14})}));
  end StateFeedbackCatch;

  block BalanceSignal "The LinearMPC's one process value: the angle less an angle target that brings the cart back, -0.5 (position - target) - 0.3 velocity"
    Fabelica.Interfaces.RealInput Position(start = 0)
      annotation(Placement(transformation(origin = {-100, 70}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 70}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Velocity(start = 0)
      annotation(Placement(transformation(origin = {-100, 35}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 35}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Angle(start = 0)
      annotation(Placement(transformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput TargetPosition(start = 0)
      annotation(Placement(transformation(origin = {-100, -35}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -35}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.BooleanInput BalanceMode
      annotation(Placement(transformation(origin = {-100, -70}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -70}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput PV
      annotation(Placement(transformation(origin = {100, 40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput AngleTarget
      annotation(Placement(transformation(origin = {100, -40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, -40}, extent = {{-3, -3}, {3, 3}})));
  equation
    AngleTarget = -0.5*(Position - TargetPosition) - 0.3*Velocity;
    PV = if BalanceMode then Modelica.Math.atan2(sin(Angle), cos(Angle)) - AngleTarget else 0;
    annotation(Icon(graphics = {
      Rectangle(extent = {{-90, 90}, {90, -90}}, lineColor = {37, 99, 235}, fillColor = {239, 246, 255}, fillPattern = FillPattern.Solid),
      Text(extent = {{-75, 40}, {75, 5}}, textString = "CART +", textColor = {37, 99, 235}),
      Text(extent = {{-75, -5}, {75, -40}}, textString = "ANGLE", textColor = {37, 99, 235})}));
  end BalanceSignal;

  block FrictionFeedforward "Adds the voltage that cancels the cart's dry friction as the model has it, smooth: CartCoulombFriction/AmplifierGain tanh(v/FrictionSmoothingSpeed)"
    parameter Modelica.Units.SI.Force CartCoulombFriction = 15;
    parameter Real AmplifierGain(unit = "N/V") = 7.5;
    parameter Modelica.Units.SI.Velocity FrictionSmoothingSpeed = 0.01;
    parameter Modelica.Units.SI.Voltage VoltageLimit = 10;
    Fabelica.Interfaces.RealInput CommandVoltage(start = 0)
      annotation(Placement(transformation(origin = {-100, 50}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 50}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Velocity(start = 0)
      annotation(Placement(transformation(origin = {-100, -50}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -50}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Voltage
      annotation(Placement(transformation(origin = {100, 0}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 0}, extent = {{-3, -3}, {3, 3}})));
  equation
    Voltage = max(-VoltageLimit, min(VoltageLimit, CommandVoltage +
      CartCoulombFriction/AmplifierGain*Modelica.Math.tanh(Velocity/FrictionSmoothingSpeed)));
    annotation(Icon(graphics = {
      Rectangle(extent = {{-90, 70}, {90, -70}}, lineColor = {37, 99, 235}, fillColor = {239, 246, 255}, fillPattern = FillPattern.Solid),
      Text(extent = {{-78, 35}, {78, -25}}, textString = "+ FRICTION", textColor = {37, 99, 235})}));
  end FrictionFeedforward;

  model SwingUpAndBalance "The pendulum's controller, every 20 ms: the energy swing-up; near upright the state feedback catch; after 2 s of quiet the LinearMPC"
    parameter Modelica.Units.SI.Mass PendulumMass = 0.36;
    parameter Modelica.Units.SI.Length CenterOfMass = 0.420;
    parameter Modelica.Units.SI.Inertia PivotInertia = 0.08433;
    parameter Modelica.Units.SI.Force CartCoulombFriction = 15;
    parameter Real AmplifierGain(unit = "N/V") = 7.5;
    parameter Modelica.Units.SI.Velocity FrictionSmoothingSpeed = 0.01;
    parameter Real SwingGain = 12 "Voltage per energy times angular speed";
    parameter Real CartCenteringGain(unit = "V/m") = 4;
    parameter Real CartVelocityGain(unit = "V.s/m") = 2;
    parameter Modelica.Units.SI.Voltage SwingLimit = 10;
    parameter Modelica.Units.SI.Position SoftTravelLimit = 0.55;
    parameter Modelica.Units.SI.Position CaptureTravelLimit = 0.40 "The catch starts within this travel";
    parameter Modelica.Units.SI.Position ReleaseTravelLimit = 0.48 "and lets go beyond this one";
    parameter Modelica.Units.SI.Angle CaptureAngle = 0.45 "The catch starts within this angle of upright";
    parameter Modelica.Units.SI.Angle ReleaseAngle = 0.65 "and lets go beyond this one";
    parameter Modelica.Units.SI.AngularVelocity CaptureSpeed = 1.5;
    parameter Integer StableDwellSamples = 100 "Samples of quiet before the LinearMPC takes over: 2 s at 20 ms";
    parameter Modelica.Units.SI.Angle QuietAngle = 0.02;
    parameter Modelica.Units.SI.AngularVelocity QuietAngularVelocity = 0.06;
    parameter Modelica.Units.SI.Position QuietPosition = 0.05;
    parameter Modelica.Units.SI.Velocity QuietVelocity = 0.06;

    Fabelica.Interfaces.RealInput Position(start = 0) "Cart position in m"
      annotation(Placement(transformation(origin = {-100, 80}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 80}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Velocity(start = 0) "Cart speed in m/s"
      annotation(Placement(transformation(origin = {-100, 40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput Angle(start = 0) "Pendulum angle in rad, zero upright"
      annotation(Placement(transformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, 0}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput AngularVelocity(start = 0) "Pendulum speed in rad/s"
      annotation(Placement(transformation(origin = {-100, -40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput TargetPosition(start = 0) "Cart position to hold in m"
      annotation(Placement(transformation(origin = {-100, -80}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -80}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Voltage "Servo command in V"
      annotation(Placement(transformation(origin = {100, 80}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 80}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealInput SwingCommand(start = 0) "The swing-up's command as sent, in V: SwingVoltage, or a learned controller's correction of it"
      annotation(Placement(transformation(origin = {-100, -100}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {-100, -100}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput SwingVoltage "The swing-up's command in V"
      annotation(Placement(transformation(origin = {100, 50}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 50}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput BalanceVoltage "The catch's or the LinearMPC's command in V"
      annotation(Placement(transformation(origin = {100, 20}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, 20}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput Energy "Pendulum energy relative to upright in J"
      annotation(Placement(transformation(origin = {100, -10}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, -10}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput AngleTarget "The angle target that brings the cart back, in rad"
      annotation(Placement(transformation(origin = {100, -40}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, -40}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput BalanceActive "1 while the catch or the LinearMPC holds it"
      annotation(Placement(transformation(origin = {100, -80}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, -80}, extent = {{-3, -3}, {3, 3}})));
    Fabelica.Interfaces.RealOutput LMPCActive "1 while the LinearMPC holds it"
      annotation(Placement(transformation(origin = {100, -100}, extent = {{-3, -3}, {3, 3}}), iconTransformation(origin = {100, -100}, extent = {{-3, -3}, {3, 3}})));

    Fabelica.Automation.Predictive.LinearMPC lmpc(
      States = 4,
      A = [0, 1, 0, 0;
           0, -1.589667643, -0.650404395, 0.002858974;
           0, 0, 0, 1;
           0, 2.850204526, 18.755047368, -0.082441325],
      B = {0, 1.834231896, 0, -3.288697530},
      C = {0.5, 0.3, 1, 0}, D = 0,
      U0 = 0, Y0 = 0,
      Ts = 0.02, Horizon = 2, Moves = 10, StepsPerMove = 5,
      UMin = -10, UMax = 10, MoveWeight = 0.001,
      DisturbanceGain = 0.1)
      "Its model: the plant linearized upright without friction, states cart position, velocity, angle, angular velocity; its PV the angle and the cart's position and speed"
      annotation(Placement(transformation(origin = {35, -60}, extent = {{-16, -10}, {16, 10}})));
    EnergySwingUp swingUp(
      PendulumMass = PendulumMass, CenterOfMass = CenterOfMass,
      PivotInertia = PivotInertia, SwingGain = SwingGain,
      CartCenteringGain = CartCenteringGain,
      CartVelocityGain = CartVelocityGain,
      SwingLimit = SwingLimit, SoftTravelLimit = SoftTravelLimit)
      annotation(Placement(transformation(origin = {-30, 60}, extent = {{-20, -25}, {20, 25}})));
    BalanceSignal balanceSignal
      annotation(Placement(transformation(origin = {-30, -60}, extent = {{-20, -25}, {20, 25}})));
    StateFeedbackCatch catchController(AmplifierGain = AmplifierGain)
      annotation(Placement(transformation(origin = {-30, -145}, extent = {{-20, -20}, {20, 20}})));
    Modelica.Blocks.Logical.Switch captureSwitch
      annotation(Placement(transformation(origin = {70, -125}, extent = {{-10, -10}, {10, 10}})));
    Modelica.Blocks.Sources.BooleanExpression lmpcMode(y = useLMPC)
      annotation(Placement(transformation(origin = {10, -110}, extent = {{-8, -8}, {8, 8}})));
    FrictionFeedforward frictionFeedforward(
      CartCoulombFriction = CartCoulombFriction,
      AmplifierGain = AmplifierGain,
      FrictionSmoothingSpeed = FrictionSmoothingSpeed)
      annotation(Placement(transformation(origin = {75, -60}, extent = {{-12, -15}, {12, 15}})));
    Modelica.Blocks.Sources.Constant zeroSP(k = 0)
      annotation(Placement(transformation(origin = {-5, -20}, extent = {{-8, -8}, {8, 8}})));
    Modelica.Blocks.Sources.BooleanExpression modeSignal(y = balance)
      annotation(Placement(transformation(origin = {-30, -105}, extent = {{-8, -8}, {8, 8}})));
    Modelica.Blocks.Math.BooleanToReal modeAsReal
      annotation(Placement(transformation(origin = {70, -105}, extent = {{-8, -8}, {8, 8}})));
    Modelica.Blocks.Math.BooleanToReal lmpcAsReal
      annotation(Placement(transformation(origin = {70, -165}, extent = {{-8, -8}, {8, 8}})));
    Modelica.Blocks.Logical.Switch modeSwitch
      annotation(Placement(transformation(origin = {75, 60}, extent = {{-10, -10}, {10, 10}})));

  protected
    Real wrappedAngle "Angle in [-pi, pi]";
    discrete Boolean balance(start = false);
    discrete Boolean useLMPC(start = false);
    discrete Integer stableCount(start = 0);
  equation
    wrappedAngle = Modelica.Math.atan2(sin(Angle), cos(Angle));
    connect(Position, swingUp.Position)
      annotation(Line(points = {{-100, 80}, {-50, 80}}, color = {37, 99, 235}));
    connect(Velocity, swingUp.Velocity)
      annotation(Line(points = {{-100, 40}, {-75, 40}, {-75, 70}, {-50, 70}}, color = {37, 99, 235}));
    connect(Angle, swingUp.Angle)
      annotation(Line(points = {{-100, 0}, {-68, 0}, {-68, 60}, {-50, 60}}, color = {37, 99, 235}));
    connect(AngularVelocity, swingUp.AngularVelocity)
      annotation(Line(points = {{-100, -40}, {-62, -40}, {-62, 50}, {-50, 50}}, color = {37, 99, 235}));
    connect(TargetPosition, swingUp.TargetPosition)
      annotation(Line(points = {{-100, -80}, {-58, -80}, {-58, 40}, {-50, 40}}, color = {37, 99, 235}));
    connect(Position, balanceSignal.Position)
      annotation(Line(points = {{-100, 80}, {-85, 80}, {-85, -42.5}, {-50, -42.5}}, color = {37, 99, 235}));
    connect(Velocity, balanceSignal.Velocity)
      annotation(Line(points = {{-100, 40}, {-82, 40}, {-82, -51.25}, {-50, -51.25}}, color = {37, 99, 235}));
    connect(Angle, balanceSignal.Angle)
      annotation(Line(points = {{-100, 0}, {-79, 0}, {-79, -60}, {-50, -60}}, color = {37, 99, 235}));
    connect(TargetPosition, balanceSignal.TargetPosition)
      annotation(Line(points = {{-100, -80}, {-76, -80}, {-76, -68.75}, {-50, -68.75}}, color = {37, 99, 235}));
    connect(modeSignal.y, balanceSignal.BalanceMode)
      annotation(Line(points = {{-22, -105}, {-55, -105}, {-55, -77.5}, {-50, -77.5}}, color = {255, 0, 255}));
    connect(balanceSignal.PV, lmpc.PV)
      annotation(Line(points = {{-10, -50}, {5, -50}, {5, -64}, {17.4, -64}}, color = {37, 99, 235}));
    connect(balanceSignal.AngleTarget, AngleTarget)
      annotation(Line(points = {{-10, -70}, {0, -70}, {0, -35}, {95, -35}, {95, -40}, {100, -40}}, color = {37, 99, 235}));
    connect(zeroSP.y, lmpc.SP)
      annotation(Line(points = {{3, -20}, {12, -20}, {12, -56}, {17.4, -56}}, color = {37, 99, 235}));
    connect(Position, catchController.Position)
      annotation(Line(points = {{-100, 80}, {-96, 80}, {-96, -129}, {-50, -129}}, color = {37, 99, 235}));
    connect(Velocity, catchController.Velocity)
      annotation(Line(points = {{-100, 40}, {-94, 40}, {-94, -137}, {-50, -137}}, color = {37, 99, 235}));
    connect(Angle, catchController.Angle)
      annotation(Line(points = {{-100, 0}, {-92, 0}, {-92, -145}, {-50, -145}}, color = {37, 99, 235}));
    connect(AngularVelocity, catchController.AngularVelocity)
      annotation(Line(points = {{-100, -40}, {-90, -40}, {-90, -153}, {-50, -153}}, color = {37, 99, 235}));
    connect(TargetPosition, catchController.TargetPosition)
      annotation(Line(points = {{-100, -80}, {-88, -80}, {-88, -161}, {-50, -161}}, color = {37, 99, 235}));
    connect(lmpc.Y, captureSwitch.u1)
      annotation(Line(points = {{52.6, -60}, {55, -60}, {55, -117}, {58, -117}}, color = {37, 99, 235}));
    connect(catchController.Voltage, captureSwitch.u3)
      annotation(Line(points = {{-10, -145}, {45, -145}, {45, -133}, {58, -133}}, color = {37, 99, 235}));
    connect(lmpcMode.y, captureSwitch.u2)
      annotation(Line(points = {{18, -110}, {40, -110}, {40, -125}, {58, -125}}, color = {255, 0, 255}));
    connect(captureSwitch.y, frictionFeedforward.CommandVoltage)
      annotation(Line(points = {{81, -125}, {90, -125}, {90, -100}, {58, -100}, {58, -52.5}, {63, -52.5}}, color = {37, 99, 235}));
    connect(Velocity, frictionFeedforward.Velocity)
      annotation(Line(points = {{-100, 40}, {-88, 40}, {-88, -90}, {58, -90}, {58, -67.5}, {63, -67.5}}, color = {37, 99, 235}));
    connect(frictionFeedforward.Voltage, BalanceVoltage)
      annotation(Line(points = {{87, -60}, {95, -60}, {95, 20}, {100, 20}}, color = {37, 99, 235}));
    connect(frictionFeedforward.Voltage, modeSwitch.u1)
      annotation(Line(points = {{87, -60}, {90, -60}, {90, 35}, {55, 35}, {55, 68}, {63, 68}}, color = {37, 99, 235}));
    connect(swingUp.Voltage, SwingVoltage)
      annotation(Line(points = {{-10, 70}, {0, 70}, {0, 95}, {95, 95}, {95, 50}, {100, 50}}, color = {37, 99, 235}));
    connect(SwingCommand, modeSwitch.u3)
      annotation(Line(points = {{-100, -100}, {-104, -100}, {-104, -175}, {50, -175}, {50, 52}, {63, 52}}, color = {37, 99, 235}));
    connect(swingUp.Energy, Energy)
      annotation(Line(points = {{-10, 50}, {0, 50}, {0, 25}, {95, 25}, {95, -10}, {100, -10}}, color = {37, 99, 235}));
    connect(modeSignal.y, modeSwitch.u2)
      annotation(Line(points = {{-22, -105}, {55, -105}, {55, 60}, {63, 60}}, color = {255, 0, 255}));
    connect(modeSignal.y, modeAsReal.u)
      annotation(Line(points = {{-22, -105}, {62, -105}}, color = {255, 0, 255}));
    connect(modeAsReal.y, BalanceActive)
      annotation(Line(points = {{78, -105}, {95, -105}, {95, -80}, {100, -80}}, color = {37, 99, 235}));
    connect(lmpcMode.y, lmpcAsReal.u)
      annotation(Line(points = {{18, -110}, {30, -110}, {30, -165}, {62, -165}}, color = {255, 0, 255}));
    connect(lmpcAsReal.y, LMPCActive)
      annotation(Line(points = {{78, -165}, {95, -165}, {95, -100}, {100, -100}}, color = {37, 99, 235}));
    connect(modeSwitch.y, Voltage)
      annotation(Line(points = {{86, 60}, {92, 60}, {92, 80}, {100, 80}}, color = {37, 99, 235}));

    when sample(0, 0.02) then
      balance = if pre(balance) then
        abs(wrappedAngle) < ReleaseAngle and abs(Position) < ReleaseTravelLimit
      else
        abs(wrappedAngle) < CaptureAngle and
        abs(AngularVelocity) < CaptureSpeed and abs(Position) < CaptureTravelLimit;
      stableCount = if pre(balance) and abs(wrappedAngle) < QuietAngle and
        abs(AngularVelocity) < QuietAngularVelocity and abs(Position) < QuietPosition and
        abs(Velocity) < QuietVelocity then pre(stableCount) + 1 else 0;
      useLMPC = if pre(useLMPC) then
        pre(balance) and abs(wrappedAngle) < 0.15 and abs(Position) < 0.3
      else
        pre(balance) and pre(stableCount) >= StableDwellSamples and
        abs(wrappedAngle) < QuietAngle and abs(AngularVelocity) < QuietAngularVelocity and
        abs(Position) < QuietPosition and abs(Velocity) < QuietVelocity;
    end when;
    annotation(Diagram(coordinateSystem(extent = {{-110, -180}, {110, 110}})), Icon(graphics = {
      Rectangle(extent = {{-90, 90}, {90, -90}}, lineColor = {37, 99, 235}, fillColor = {239, 246, 255}, fillPattern = FillPattern.Solid),
      Text(extent = {{-70, 60}, {70, 25}}, textString = "SWING", textColor = {37, 99, 235}),
      Text(extent = {{-70, 15}, {70, -20}}, textString = "CATCH", textColor = {37, 99, 235}),
      Text(extent = {{-70, -30}, {70, -65}}, textString = "LMPC", textColor = {37, 99, 235})}));
  end SwingUpAndBalance;

  parameter Modelica.Units.SI.Angle InitialAngleOffset = 0.05 "The pendulum's start: this far from hanging, to set the swing-up going";
  parameter Modelica.Units.SI.Voltage ActuatorVoltageLimit = 10 "The servo command's limit in V: 75 N at 7.5 N/V";
  parameter Boolean UseLearned = true "The learned correction of the swing-up on; off: the swing-up as it is designed";
  CartPendulum plant(
    InitialAngle = Modelica.Constants.pi + InitialAngleOffset,
    VoltageLimit = ActuatorVoltageLimit) "The cart with its pendulum, hanging at the start"
    annotation(Placement(transformation(origin = {-55, 20}, extent = {{-22, -22}, {22, 22}})));
  SwingUpAndBalance control "Swing-up, catch, LinearMPC, every 20 ms"
    annotation(Placement(transformation(origin = {55, 20}, extent = {{-25, -25}, {25, 25}})));
  Fabelica.Automation.Learned.MLPController learned(NIn = 6, H1 = 8, H2 = 8, XScale = {0.5, 1, 1, 1, 5, 3}, ResidualMax = if UseLearned then 2 else 0, YMin = -10, YMax = 10, Ts = 0.02, W1 = {{-0.468068, -0.229871, 1.57145, -0.338273, 1.85061, -1.93933}, {-0.317226, -2.10993, 0.851713, -0.661324, 0.908726, -0.627993}, {2.12753, 0.629753, 0.421156, -2.80028, -2.08935, -0.0181801}, {0.752274, -0.296401, 0.417033, -1.34662, -0.045102, -0.0352575}, {-0.572491, 1.93738, 0.741146, 0.0708335, 0.615983, -1.29753}, {-0.129113, -0.0819528, 1.25868, -1.18869, 0.867286, -1.12532}, {-0.236853, 0.982456, 3.30402, 0.887442, 0.374997, 0.471637}, {-0.626999, -2.13596, -0.0755833, -0.968147, 0.276286, -0.771648}}, B1 = {1.81941, -0.258518, -1.21197, 1.23877, 0.147142, -0.485178, -0.633355, -1.36016}, W2 = {{0.447126, -0.218509, -0.571254, 0.379346, -1.46385, -1.30508, 1.33305, -2.03223}, {-0.643579, 0.143244, 1.76521, -1.90816, 0.989912, -0.142167, -0.767913, -1.96898}, {-0.422687, -0.785669, -1.48737, 1.69826, -2.28664, -0.534357, 0.348663, -2.72217}, {-0.069943, -0.492541, 3.10758, -0.325688, -0.68677, 0.00240517, 1.47011, 0.554613}, {-1.1694, 1.46197, -0.823211, -1.04402, -0.551318, 0.467174, -2.27215, -0.787288}, {-0.725196, 0.996673, -0.019331, 0.359461, 1.01878, -0.740534, 0.0549658, 0.170477}, {1.13436, -0.912077, 0.317519, -0.558961, -0.24879, 0.455128, -2.45658, -0.663425}, {0.450552, 0.897134, 0.143481, -0.52381, -0.329671, -0.840425, 0.192592, 0.682468}}, B2 = {0.65298, 0.494735, 1.5002, -1.38966, 2.14442, 0.699132, -0.300845, 0.035101}, W3 = {1.05838, 1.41049, 2.54128, -1.64385, 0.442581, 0.857888, -1.04928, -0.41385}, B3 = -0.948848) "A learned correction of the swing-up's command, at most 2 V either way: its weights trained by fabelica on this diagram (Learn); it sees the cart's position and speed, the angle's sine and cosine, its speed and the energy"
    annotation(Placement(transformation(origin = {20, -100}, extent = {{-20, -12}, {20, 12}})));
  Modelica.Blocks.Math.Sin sinAngle annotation(Placement(transformation(origin = {-30, -88}, extent = {{-6, -6}, {6, 6}})));
  Modelica.Blocks.Math.Cos cosAngle annotation(Placement(transformation(origin = {-30, -108}, extent = {{-6, -6}, {6, 6}})));
  Modelica.Blocks.Sources.Constant target(k = 0) "Cart position to hold in m"
    annotation(Placement(transformation(origin = {-110, -70}, extent = {{-8, -8}, {8, 8}})));
  Fabelica.Interfaces.RealOutput Position "Cart position in m"
    annotation(Placement(transformation(origin = {100, 80}, extent = {{-3, -3}, {3, 3}})));
  Fabelica.Interfaces.RealOutput Angle "Pendulum angle in rad, zero upright, pi hanging"
    annotation(Placement(transformation(origin = {100, 40}, extent = {{-3, -3}, {3, 3}})));
  Fabelica.Interfaces.RealOutput Voltage "Servo command in V"
    annotation(Placement(transformation(origin = {100, 0}, extent = {{-3, -3}, {3, 3}})));
  Fabelica.Interfaces.RealOutput Energy "Pendulum energy relative to upright in J"
    annotation(Placement(transformation(origin = {100, -40}, extent = {{-3, -3}, {3, 3}})));
  Fabelica.Interfaces.RealOutput BalanceActive "1 while the catch or the LinearMPC holds it"
    annotation(Placement(transformation(origin = {100, -80}, extent = {{-3, -3}, {3, 3}})));
  Fabelica.Interfaces.RealOutput LMPCActive "1 while the LinearMPC holds it"
    annotation(Placement(transformation(origin = {100, -100}, extent = {{-3, -3}, {3, 3}})));
equation
  connect(plant.Position, control.Position)
    annotation(Line(points = {{-33, 33.2}, {-15, 33.2}, {-15, 40}, {30, 40}}, color = {37, 99, 235}));
  connect(plant.Velocity, control.Velocity)
    annotation(Line(points = {{-33, 26.6}, {-5, 26.6}, {-5, 30}, {30, 30}}, color = {37, 99, 235}));
  connect(plant.Angle, control.Angle)
    annotation(Line(points = {{-33, 20}, {30, 20}}, color = {37, 99, 235}));
  connect(plant.AngularVelocity, control.AngularVelocity)
    annotation(Line(points = {{-33, 13.4}, {-5, 13.4}, {-5, 10}, {30, 10}}, color = {37, 99, 235}));
  connect(target.y, control.TargetPosition)
    annotation(Line(points = {{-101.25, -70}, {20, -70}, {20, 0}, {30, 0}}, color = {37, 99, 235}));
  connect(control.Voltage, plant.Voltage)
    annotation(Line(points = {{80, 40}, {90, 40}, {90, -30}, {-90, -30}, {-90, 20}, {-77, 20}}, color = {37, 99, 235}));
  connect(plant.Position, Position)
    annotation(Line(points = {{-33, 33.2}, {-20, 33.2}, {-20, 80}, {100, 80}}, color = {37, 99, 235}));
  connect(plant.Angle, Angle)
    annotation(Line(points = {{-33, 20}, {-25, 20}, {-25, 65}, {95, 65}, {95, 40}, {100, 40}}, color = {37, 99, 235}));
  connect(control.Voltage, Voltage)
    annotation(Line(points = {{80, 40}, {90, 40}, {90, 0}, {100, 0}}, color = {37, 99, 235}));
  connect(control.Energy, Energy)
    annotation(Line(points = {{80, 17.5}, {95, 17.5}, {95, -40}, {100, -40}}, color = {37, 99, 235}));
  connect(control.BalanceActive, BalanceActive)
    annotation(Line(points = {{80, 0}, {95, 0}, {95, -80}, {100, -80}}, color = {37, 99, 235}));
  connect(control.LMPCActive, LMPCActive)
    annotation(Line(points = {{80, -5}, {90, -5}, {90, -100}, {100, -100}}, color = {37, 99, 235}));
  connect(plant.Position, learned.X[1]) annotation(Line(points = {{-33, 33.25}, {-16, 33.25}, {-16, -94.625}, {-2, -94.625}}));
  connect(plant.Velocity, learned.X[2]) annotation(Line(points = {{-33, 26.625}, {-12, 26.625}, {-12, -95.75}, {-2, -95.75}}));
  connect(plant.Angle, sinAngle.u) annotation(Line(points = {{-33, 20}, {-31.5, 20}, {-31.5, -81}, {-40, -81}, {-40, -88}, {-37.25, -88}}));
  connect(plant.Angle, cosAngle.u) annotation(Line(points = {{-33, 20}, {-31.5, 20}, {-31.5, -81}, {-40, -81}, {-40, -108}, {-37.25, -108}}));
  connect(sinAngle.y, learned.X[3]) annotation(Line(points = {{-23.375, -88}, {-8, -88}, {-8, -97}, {-2, -97}}));
  connect(cosAngle.y, learned.X[4]) annotation(Line(points = {{-23.375, -108}, {-8, -108}, {-8, -98.25}, {-2, -98.25}}));
  connect(plant.AngularVelocity, learned.X[5]) annotation(Line(points = {{-33, 13.375}, {-4.5, 13.375}, {-4.5, -99.375}, {-2, -99.375}}));
  connect(control.Energy, learned.X[6]) annotation(Line(points = {{80, 17.5}, {81.625, 17.5}, {81.625, -108.25}, {-4.5, -108.25}, {-4.5, -100.625}, {-2, -100.625}}));
  connect(control.SwingVoltage, learned.Baseline) annotation(Line(points = {{80, 32.5}, {84, 32.5}, {84, -112}, {-12, -112}, {-12, -104.75}, {-2, -104.75}}));
  connect(learned.Y, control.SwingCommand) annotation(Line(points = {{42, -100}, {44.5, -100}, {44.5, -6.625}, {28, -6.625}, {28, -5}, {30, -5}}));
  annotation(Diagram(coordinateSystem(extent = {{-125, -125}, {125, 95}})),
    experiment(StopTime = 30, Interval = 0.02));
end InvertedPendulum;
