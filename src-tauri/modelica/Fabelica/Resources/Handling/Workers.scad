// Fabelica.Handling.Workers (mm): Count figures beside one another along y, 600 mm apart, frame_a at the first one's feet, z up
Count = 1; gap = 600;
for (k = [0 : max(Count, 1) - 1]) translate([0, k * gap, 0]) {
  color("steelblue") {
    // (legs, body, arms)
    for (y = [-90, 30]) translate([-40, y, 0]) cube([80, 60, 850]);
    translate([-60, -110, 850]) cube([120, 220, 600]);
    for (y = [-170, 110]) translate([-35, y, 900]) cube([70, 60, 520]);
  }
  color("burlywood") translate([0, 0, 1580]) sphere(r = 110, $fn = 24);
}
