// Fabelica.Handling.Cap (mm): a screw cap standing, its bottom's middle at the origin, z up, ribbed round its side
Diameter = 30; Height = 15; part = "cap";
if (part == "cap") color("crimson") {
  cylinder(d = Diameter - 2, h = Height, $fn = 40);
  for (a = [0 : 15 : 345]) rotate([0, 0, a]) translate([Diameter / 2 - 1.5, -0.8, 0]) cube([1.5, 1.6, Height - 1]);
}
