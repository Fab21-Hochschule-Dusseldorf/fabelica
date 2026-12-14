// Fabelica.Handling.Plate (mm): a dead plate the workpieces slide over, Length along x and Width across its
// top's middle at frame_a, Thickness down from there; its corners rounded by CornerRadius. Its look and the
// physics both.
Length = 400; Width = 400; Thickness = 10; CornerRadius = 0; part = "frame_a";
c = max(min(CornerRadius, Length / 2 - 0.1, Width / 2 - 0.1), 0);
if (part == "frame_a") color("lightgray") translate([0, 0, -Thickness]) linear_extrude(height = max(Thickness, 0.1))
  if (c > 0) offset(r = c, $fn = 32) square([Length - 2 * c, Width - 2 * c], center = true); else square([Length, Width], center = true);
