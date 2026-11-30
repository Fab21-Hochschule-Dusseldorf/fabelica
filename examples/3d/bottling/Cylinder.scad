// Pneumatic cylinder (mm): its housing at frame_a along x, its rod and push plate at rod.frame_a (which moves out)
stroke = 200; D = 40; d = 16; housing = 260; rodOut = 20; plate = 60; part = "frame_a";
if (part == "frame_a") color("lightsteelblue") union() {
  rotate([0, 90, 0]) cylinder(d = D + 8, h = housing, $fn = 48);
  for (x = [0, housing - 12]) translate([x, -(D + 12) / 2, -(D + 12) / 2]) cube([12, D + 12, D + 12]);
}
if (part == "rod.frame_a") {
  color("silver") translate([30, 0, 0]) rotate([0, 90, 0]) cylinder(d = d, h = housing + rodOut - 30, $fn = 32);
  color("orange") translate([housing + rodOut, -plate / 2, -plate / 2]) cube([10, plate, plate]);
}
