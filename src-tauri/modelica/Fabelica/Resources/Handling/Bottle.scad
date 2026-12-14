// Fabelica.Handling.Bottle, Fab21Bottle (mm): a bottle standing, its bottom's middle at the origin, z up:
// its glass, a body of Diameter up to BodyHeight, its heel rounded by EdgeRadius, a shoulder ShoulderHeight
// high to its neck of NeckDiameter, up to Height; its content, the 3D view scaling it up to as full as the
// bottle is
Diameter = 60; Height = 150; Volume = 250; BodyHeight = 102; ShoulderHeight = 30; NeckDiameter = 24; EdgeRadius = 4; part = "glass";
r = Diameter / 2; heel = max(min(EdgeRadius, r - 0.1, BodyHeight - 0.1), 0);
top = min(BodyHeight + ShoulderHeight, Height);
if (part == "glass") color("lightcyan") rotate_extrude($fn = 48)
  polygon(concat([[0, 0]], [for (a = [0 : 15 : 90]) [r - heel + heel * sin(a), heel - heel * cos(a)]],
                 [[r, BodyHeight], [NeckDiameter / 2, top], [NeckDiameter / 2, Height], [0, Height]]));
// (full: up to the shoulder, a little inside the glass)
if (part == "content") color("deepskyblue") translate([0, 0, 2]) cylinder(d = Diameter - 4, h = max(BodyHeight - 2, 0.1), $fn = 48);
