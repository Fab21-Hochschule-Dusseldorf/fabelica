// Fabelica.Handling.Conveyor (mm): its belt, BeltThickness thick, round rollers of RollerRadius at x = 0 and Length, the belt's top at
// Height above frame_a, frame_a on the floor
Length = 1000; Width = 100; Height = 300; RollerRadius = 20; BeltThickness = 1;
r = RollerRadius; t = BeltThickness;
module profile2d() difference() { square([30, 50], center = true); translate([11, 0]) square([6, 6], center = true); }
module side(y) translate([0, y, Height - t - r]) rotate([90, 0, 90]) linear_extrude(Length) profile2d();
module leg(x, y) translate([x - 15, y - 15, 0]) cube([30, 30, Height - t - r - 25]);
color("silver") { side(-Width/2 - 15); side(Width/2 + 15); for (x = [15, Length - 15], y = [-Width/2 - 15, Width/2 + 15]) leg(x, y); }
color("dimgray") for (x = [0, Length]) translate([x, Width/2, Height - t - r]) rotate([90, 0, 0]) cylinder(r = r, h = Width, $fn = 40);
color([0.15, 0.15, 0.15]) translate([0, Width/2, Height - t - r]) rotate([90, 0, 0]) linear_extrude(Width) difference() {
  hull() for (x = [0, Length]) translate([x, 0]) circle(r = r + t, $fn = 96);
  hull() for (x = [0, Length]) translate([x, 0]) circle(r = r, $fn = 96);
}
// (its motor at the start, beside the belt)
color("steelblue") translate([0, -Width/2 - 30, Height - t - r]) rotate([90, 0, 0]) cylinder(d = 50, h = 90, $fn = 32);
