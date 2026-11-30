// Fabelica.Handling.Swivel (mm): its column on frame_a, z up, its drive at the top; its arm at arm.frame_a (Height up, turned about z), Reach out along x; frame_b at the arm's end, at its underside
Height = 400; Reach = 200; part = "frame_a";
if (part == "frame_a") {
  color("gainsboro") translate([-80, -80, 0]) cube([160, 160, 10]);
  color("silver") translate([-30, -30, 10]) cube([60, 60, Height - 80]);
  color("steelblue") translate([-50, -40, Height - 70]) cube([100, 80, 60]);
  color("dimgray") translate([0, 0, Height - 10]) cylinder(d = 40, h = 10, $fn = 32);
}
if (part == "arm.frame_a") {
  color("orange") hull() { cylinder(d = 50, h = 20, $fn = 40); translate([Reach, 0, 0]) cylinder(d = 40, h = 20, $fn = 40); }
}
