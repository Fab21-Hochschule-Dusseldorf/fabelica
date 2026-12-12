// Fabelica.Handling.Camera (mm): its field from frame_a up Height; the camera above it, looking down
Length = 80; Width = 80; Height = 200; part = "frame_a";
if (part == "frame_a") {
  color("royalblue") translate([-30, -25, Height]) cube([60, 50, 45]);
  color("dimgray") translate([0, 0, Height - 15]) cylinder(d = 24, h = 15, $fn = 32);
}
