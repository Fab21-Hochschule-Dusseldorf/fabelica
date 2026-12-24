model PicoStepper "A stepper motor at a Raspberry Pi Pico 2's STEP and DIR pins (stepper/main.py), each pulse counted, not the pin's mean: a turn at 400 steps a second, a turn back at 2000 at once (it loses steps), a turn with a ramp to 2000 (it follows)"
  StepperPico pico "The Pico 2: StepperPico.mcu.json, its program stepper/main.py" annotation(Placement(transformation(origin = {-40, 0}, extent = {{-20, -20}, {20, 20}})));
  Fabelica.Electronics.Stepper motor "A NEMA 17 and its driver, 200 steps a turn" annotation(Placement(transformation(origin = {20, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.Rotational.Components.Inertia pulley(J = 2e-5) "Its load: a pulley, three and a half times the rotor's inertia" annotation(Placement(transformation(origin = {60, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Commanded "The steps the chip sent, forwards less backwards" annotation(Placement(transformation(origin = {100, 40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Turned "The rotor's angle in steps" annotation(Placement(transformation(origin = {100, 10}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput StepMean "GP2's mean voltage over a step: what a model of the pins' means sees of the pulses" annotation(Placement(transformation(origin = {100, -20}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(pico.GP2, motor.Step);
  connect(pico.GP3, motor.Dir);
  connect(motor.flange, pulley.flange_a);
  Commanded = motor.Steps;
  Turned = motor.Angle / 1.8;
  StepMean = pico.GP2;
  annotation(experiment(StopTime = 2, Interval = 1e-4));
end PicoStepper;
