// Fabelica.Handling.Guide (mm): straight (Radius 0) along x from frame_a, Thickness across its middle; curved Angle about z from x, its inner side at Radius; from Bottom to Top above frame_a
Radius = 0; Length = 300; Angle = 90; Thickness = 8; Bottom = 20; Top = 60; part = "frame_a";
if (part == "frame_a") color("silver") {
  if (Radius <= 0) translate([0, -Thickness / 2, Bottom]) cube([Length, Thickness, Top - Bottom]);
  else translate([0, 0, Bottom]) rotate_extrude(angle = Angle, $fn = 120) translate([Radius, 0]) square([Thickness, Top - Bottom]);
}
