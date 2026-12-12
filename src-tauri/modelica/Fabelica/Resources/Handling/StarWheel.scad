// Fabelica.Handling.StarWheel (mm): a disc up from frame_a (its underside, z its axis), Pockets round its rim, each a circle of PocketDiameter whose middle lies on the rim, the first on x
Diameter = 300; Pockets = 12; PocketDiameter = 64; Thickness = 20; part = "frame_a";
if (part == "frame_a") {
  color("dimgray") difference() {
    cylinder(d = Diameter, h = Thickness, $fn = 120);
    for (k = [0 : Pockets - 1]) rotate([0, 0, k * 360 / Pockets]) translate([Diameter / 2, 0, -1]) cylinder(d = PocketDiameter, h = Thickness + 2, $fn = 48);
    translate([0, 0, -1]) cylinder(d = 20, h = Thickness + 2, $fn = 24);
  }
  // (a mark at its first pocket, to see it turn)
  color("orange") rotate([0, 0, 180 / Pockets]) translate([Diameter / 2 - 24, -4, Thickness]) cube([12, 8, 1]);
}
