// PipeCell (mm): a piece of glass tube along x, its middle at its frame; "water" the water in it
Length = 100; Diameter = 60; part = "tube"; wall = 3;
if (part == "tube") color([0.8, 0.9, 0.95]) rotate([0, 90, 0]) difference() {
  cylinder(d = Diameter + 2 * wall, h = Length, center = true, $fn = 36);
  cylinder(d = Diameter, h = Length + 1, center = true, $fn = 36);
}
if (part == "water") color([0.3, 0.5, 0.9]) rotate([0, 90, 0]) cylinder(d = Diameter - 1, h = Length - 0.5, center = true, $fn = 36);
