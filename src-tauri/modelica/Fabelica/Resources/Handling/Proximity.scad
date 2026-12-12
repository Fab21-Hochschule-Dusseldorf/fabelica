// Fabelica.Handling.Proximity (mm): a cylindrical sensor, its face at frame_a, its axis along x: its body behind it
Range = 100; part = "frame_a";
if (part == "frame_a") {
  color("silver") rotate([0, -90, 0]) cylinder(d = 18, h = 60, $fn = 32);
  color("dimgray") rotate([0, -90, 0]) cylinder(d = 14, h = 1, $fn = 32);
  color("orange") translate([-60, 0, 0]) rotate([0, -90, 0]) cylinder(d = 12, h = 12, $fn = 24);
}
