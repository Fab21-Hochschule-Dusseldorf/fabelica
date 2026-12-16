// Fabelica.Handling.Fab21Cap (mm): B1's screw cap, its middle on the origin's axis, z up; its bottom to the physics (the
// bottle's top) at 0, its skirt 7.7 mm below that round the bottle's neck, 25 mm in all
Diameter = 41.9; part = "cap";
if (part == "cap") color("white") difference() {
  translate([0, 0, -7.7]) cylinder(d = Diameter, h = 25, $fn = 64);
  translate([0, 0, -8]) cylinder(d = 36, h = 8, $fn = 48);
}
