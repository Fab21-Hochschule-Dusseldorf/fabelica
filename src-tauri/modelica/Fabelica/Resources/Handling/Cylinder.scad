// Fabelica.Handling.Cylinder (mm): its housing along x from frame_a, its rod and piston at rod.frame_a (Travel along x)
Stroke = 100; Bore = 32; RodDiameter = 12; Plate = 0; Housing = 160; RodOut = 15; part = "frame_a";
w = Bore + 14;
if (part == "frame_a") {
  color("lightsteelblue") translate([12, -w / 2 + 2, -w / 2 + 2]) cube([Housing - 24, w - 4, w - 4]);
  // (its end caps, the ports' and the cushions')
  color("dimgray") for (x = [0, Housing - 12]) translate([x, -w / 2, -w / 2]) cube([12, w, w]);
  color("gold") for (x = [6, Housing - 6]) translate([x, 0, w / 2]) cylinder(d = 8, h = 6, $fn = 16);
}
if (part == "rod.frame_a") {
  color("silver") translate([12, 0, 0]) rotate([0, 90, 0]) cylinder(d = RodDiameter, h = Housing + RodOut - 12, $fn = 32);
  color("dimgray") translate([12, 0, 0]) rotate([0, 90, 0]) cylinder(d = Bore, h = 10, $fn = 32);
  // (a pusher plate at its end, Plate square, 10 thick: what pushes the workpieces in a material flow)
  if (Plate > 0) color("darkorange") translate([Housing + RodOut, -Plate / 2, -Plate / 2]) cube([10, Plate, Plate]);
}
