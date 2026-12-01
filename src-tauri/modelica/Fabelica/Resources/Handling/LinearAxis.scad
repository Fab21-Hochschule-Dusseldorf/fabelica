// Fabelica.Handling.LinearAxis (mm): its rail along x from frame_a, its carriage at carriage.frame_a (Travel along x)
Stroke = 500; Height = 60; part = "frame_a";
w = 80; // (the rail's width, the carriage's length)
if (part == "frame_a") {
  // its rail: Stroke and a carriage long, its end blocks with the motor at its start
  color("lightsteelblue") translate([0, -w / 2, 0]) cube([Stroke + w, w, Height - 25]);
  color("silver") for (y = [-w / 4, w / 4]) translate([0, y - 4, Height - 25]) cube([Stroke + w, 8, 5]);
  color("dimgray") for (x = [-12, Stroke + w]) translate([x, -w / 2 - 4, 0]) cube([12, w + 8, Height - 15]);
  color("dimgray") translate([-12, 0, (Height - 25) / 2]) rotate([0, -90, 0]) cylinder(d = 50, h = 70, $fn = 32);
}
if (part == "carriage.frame_a") {
  // its carriage, on the rail's guides up to frame_b at its top
  color("steelblue") translate([0, -w / 2 + 4, Height - 20]) cube([w, w - 8, 20]);
  color("gold") translate([w / 2 - 8, -w / 2 + 4, Height - 14]) cube([16, 2, 8]);
}
