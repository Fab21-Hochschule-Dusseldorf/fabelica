// Bottle (mm): the middle of its bottom at its frame; "glass" its body, "liquid" its content when full
// (the 3D view scales it to the bottle's level)
D = 70; H = 240; part = "glass";
neck = 26; wall = 2.5; full = H * 0.6;
// (a shell, its mouth open: what its mass is of)
if (part == "glass") color([0.55, 0.78, 0.62]) rotate_extrude($fn = 48) difference() {
  polygon([[0, 0], [D / 2, 0], [D / 2, H * 0.62], [neck / 2, H * 0.85], [neck / 2, H], [0, H]]);
  polygon([[0, wall], [D / 2 - wall, wall], [D / 2 - wall, H * 0.62 - wall / 2], [neck / 2 - wall, H * 0.85 + wall / 2], [neck / 2 - wall, H + 1], [0, H + 1]]);
}
if (part == "liquid") color([0.85, 0.55, 0.12]) translate([0, 0, wall]) cylinder(d = D - 2 * wall - 1, h = full - wall, $fn = 48);
