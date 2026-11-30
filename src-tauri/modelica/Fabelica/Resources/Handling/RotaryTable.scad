// Fabelica.Handling.RotaryTable (mm): its housing up from frame_a, its plate at plate.frame_a (turning, its top there)
Diameter = 300; Height = 120; part = "frame_a";
if (part == "frame_a") {
  color("lightsteelblue") cylinder(d = Diameter * 0.8, h = Height - 20, $fn = 64);
  color("dimgray") translate([Diameter * 0.4 - 10, -40, 0]) cube([70, 80, Height - 40]);
}
if (part == "plate.frame_a") {
  // its plate, its top at frame_b; a mark at its x, to see it turn
  color("silver") translate([0, 0, -20]) cylinder(d = Diameter, h = 20, $fn = 96);
  color("orange") translate([Diameter / 2 - 30, -6, -1]) cube([24, 12, 2]);
  color("dimgray") for (a = [0 : 90 : 270]) rotate([0, 0, a + 45]) translate([Diameter / 3, 0, -1]) cylinder(d = 14, h = 2, $fn = 24);
}
