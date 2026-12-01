// Belt conveyor (mm): along x from its frame, the belt's top at height H
L = 1000; B = 300; H = 800; r = 25; t = 3;
module profile2d() difference() { square([40, 60], center = true); translate([16, 0]) square([8, 8], center = true); }
module side(y) translate([0, y, H - t - r]) rotate([90, 0, 90]) linear_extrude(L) profile2d();
module leg(x, y) translate([x - 20, y - 20, 0]) cube([40, 40, H - t - r - 30]);
color("silver") { side(-B/2 - 20); side(B/2 + 20); for (x = [20, L - 20], y = [-B/2 - 20, B/2 + 20]) leg(x, y); }
color("dimgray") for (x = [0, L]) translate([x, B/2, H - t - r]) rotate([90, 0, 0]) cylinder(r = r, h = B, $fn = 48);
color([0.15, 0.15, 0.15]) translate([0, B/2, H - t - r]) rotate([90, 0, 0]) linear_extrude(B) difference() {
  hull() for (x = [0, L]) translate([x, 0]) circle(r = r + t, $fn = 48);
  hull() for (x = [0, L]) translate([x, 0]) circle(r = r, $fn = 48);
}
