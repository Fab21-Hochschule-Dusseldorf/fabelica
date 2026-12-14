// Fabelica.Handling.StarWheel (mm): Sheets sheets Thickness thick, SheetSpacing apart (underside to
// underside), up from frame_a (the lowest one's underside, z its axis); Pockets round them, each a
// circle of PocketDiameter whose middle lies on the pitch circle Diameter, the first on x, its flanks
// parallel MouthWidth apart from there out to the rim (0: a round pocket), its mouth's edges rounded
// by EdgeRadius; the rim OuterDiameter (0: Diameter); a hub of HubDiameter through the sheets (0: none).
// Its look and the physics both (Physics: the run's, without what is only seen: the holes of
// HoleDiameter on the circles HoleRadii, Pockets each, the first HoleAngles from a pocket's middle;
// the bore in its middle; the mark at its first pocket).
Diameter = 300; Pockets = 12; PocketDiameter = 64; Thickness = 20; OuterDiameter = 0; MouthWidth = 0; EdgeRadius = 0; Sheets = 1; SheetSpacing = 50; HubDiameter = 0; HoleRadii = [0]; HoleAngles = [0]; HoleDiameter = 10; Physics = false; part = "frame_a";
R = OuterDiameter > 0 ? OuterDiameter / 2 : Diameter / 2;
module pockets() {
  for (k = [0 : Pockets - 1]) rotate([0, 0, k * 360 / Pockets]) translate([Diameter / 2, 0]) {
    circle(d = PocketDiameter, $fn = 64);
    if (MouthWidth > 0) translate([0, -MouthWidth / 2]) square([max(R - Diameter / 2, 0) + 1, MouthWidth]);
  }
}
module sheet() {
  difference() {
    if (EdgeRadius > 0) offset(r = EdgeRadius, $fn = 32) offset(delta = -EdgeRadius) difference() { circle(r = R, $fn = 180); pockets(); }
    else difference() { circle(r = R, $fn = 180); pockets(); }
    if (!Physics) {
      for (i = [0 : len(HoleRadii) - 1]) if (HoleRadii[i] > 0 && HoleDiameter > 0)
        for (k = [0 : Pockets - 1]) rotate([0, 0, (i < len(HoleAngles) ? HoleAngles[i] : 0) + k * 360 / Pockets]) translate([HoleRadii[i], 0]) circle(d = HoleDiameter, $fn = 32);
      if (HubDiameter <= 0) circle(d = 20, $fn = 24);
    }
  }
}
if (part == "frame_a") {
  color("dimgray") {
    for (i = [0 : max(Sheets, 1) - 1]) translate([0, 0, i * SheetSpacing]) linear_extrude(height = Thickness) sheet();
    if (HubDiameter > 0) cylinder(d = HubDiameter, h = (max(Sheets, 1) - 1) * SheetSpacing + Thickness, $fn = 64);
  }
  // (a mark at its first pocket, to see it turn)
  if (!Physics) color("orange") rotate([0, 0, 180 / Pockets]) translate([R - 24, -4, (max(Sheets, 1) - 1) * SheetSpacing + Thickness]) cube([12, 8, 1]);
}
