// B1.FillingUnit (mm): the filling unit's own parts about its linear drive (Fabelica.Handling.Cylinder, Look Slide):
// frame_a the drive's frame_a (x along the drive from its top down, z towards its slide), frame_b its frame_b (the
// slide's top, its middle), moving with it. Each part as B1's CAD has it: an outline extruded less its
// bores or a half section turned, placed as there.
part = "frame_a";
function arc_open(c, r, a0, a1) = let(n = max(2, ceil(abs(a1 - a0) / 6))) [for (k = [0 : n - 1]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
function wire(w) = [for (s = w) for (p = len(s) == 2 ? [s] : arc_open([s[0], s[1]], s[2], s[3], s[4])) p];
grey = [191, 191, 191] / 255;
drive = [176, 176, 176] / 255;

// (on the slide: the plate on its leg, the bracket on it, the dosing piston's rod from it)
module support_plate() difference() {
  translate([0, 0, -9.5])  linear_extrude(19) polygon(wire([[54.5, 63], [-54.5, 63], [-54.5, 45], [54.5, 45]]));
  translate([0, 0, -9.5])  translate([0, 0, -1]) linear_extrude(21) for (w = [[[-15, 57, 2.6, 0, -360]], [[0, 57, 4, 180, -180]], [[15, 57, 2.6, 0, -360]]]) polygon(wire(w));
  translate([-25, 52.99, 0]) rotate([0, 90, 90]) cylinder(r1 = 0, r2 = 2.067, h = 1.213, $fn = 24);
  translate([25, 52.99, 0]) rotate([0, 90, 90]) cylinder(r1 = 0, r2 = 2.067, h = 1.213, $fn = 24);
  translate([-25, 62.557, 0]) rotate([0, 90, 90]) cylinder(r1 = 2.067, r2 = 2.5, h = 0.453, $fn = 24);
  translate([25, 62.557, 0]) rotate([0, 90, 90]) cylinder(r1 = 2.067, r2 = 2.5, h = 0.453, $fn = 24);
  translate([-25, 54.183, 0]) rotate([0, 90, 90]) cylinder(r = 2.067, h = 8.394, $fn = 24);
  translate([25, 54.183, 0]) rotate([0, 90, 90]) cylinder(r = 2.067, h = 8.394, $fn = 24);
}
module piston_bracket() difference() {
  translate([0, 0, 0]) rotate([90, 0, 90]) linear_extrude(25) polygon(wire([[12, 0], [0, 0], [0, -30], [-98, -30], [-98, -40], [12, -40]]), convexity = 4);
  translate([12.5, -89, -29.99]) rotate([0, 180, 0]) cylinder(r = 2, h = 10.02, $fn = 24);
  translate([12.5, -49, -29.99]) rotate([0, 180, 0]) cylinder(r = 2, h = 10.02, $fn = 24);
  translate([15, -0.01, -8.5]) rotate([0, 90, 90]) cylinder(r = 4, h = 5.02, $fn = 24);
}
module piston_rod() rotate([-90, 0, 0]) rotate_extrude($fn = 48) polygon(wire([[0, 0], [0, 275], [3, 275], [4, 260], [4, 0]]));

// (standing: the base plate under the drive, the dosing piston's housing on it with its window, the dosing cylinder in it,
// the valves' holder and its fixing block, the shock absorber's bracket on the drive's top and the absorber)
module base_plate() difference() {
  translate([0, 0, 0]) rotate([-90, -90, 0]) linear_extrude(15) polygon(wire([[0, 0], [-116, 0], [-116, -50], [0, -50]]));
  translate([0, 0, 0]) rotate([-90, -90, 0]) translate([0, 0, -1]) linear_extrude(17) for (w = [[[-112, -46, 2, -90, -450]], [[-75, -46, 2, -90, -450]], [[-28.0709, -46, 2, -90, -450]], [[-4, -46, 2, -90, -450]], [[-112, -4, 2, -90, -450]], [[-75, -4, 2, -90, -450]], [[-28.0709, -4, 2, -90, -450]], [[-4, -4, 2, -90, -450]]]) polygon(wire(w));
}
module dosing_housing() difference() {
  translate([0, 0, 0]) rotate([90, 0, 90]) linear_extrude(32) polygon(wire([[0, -50], [110, -50], [110, -49.5], [110.2, -49.5], [110.2, -50], [140, -50], [140, 0], [110.2, 0], [110.2, -0.5], [110, -0.5], [110, 0], [0, 0]]));
  translate([0, 0, 0]) rotate([90, 0, 90]) translate([0, 0, -1]) linear_extrude(34) for (w = [[[90, -40], [20, -30, 10, -90, -180], [10, -30], [20, -20, 10, 180, 90], [20, -10], [90, -20, 10, 90, 0], [100, -20], [90, -30, 10, 0, -90]]]) polygon(wire(w));
  translate([4, -0.01, -46]) rotate([0, 90, 90]) cylinder(r = 2, h = 6.02, $fn = 24);
  translate([4, -0.01, -4]) rotate([0, 90, 90]) cylinder(r = 2, h = 6.02, $fn = 24);
  translate([28, -0.01, -46]) rotate([0, 90, 90]) cylinder(r = 2, h = 6.02, $fn = 24);
  translate([28, -0.01, -4]) rotate([0, 90, 90]) cylinder(r = 2, h = 6.02, $fn = 24);
  translate([16, 140.01, -25]) rotate([0, 90, -90]) cylinder(r = 10.75, h = 41.746, $fn = 24);
  translate([16, 11.736, -25]) rotate([0, 90, -90]) cylinder(r = 10.75, h = 11.746, $fn = 24);
}
module dosing_cylinder() intersection() {
  rotate([-90, 0, 0]) rotate_extrude($fn = 48) polygon(wire([[0, -11.5], [0, 0], [4.05, 0], [4.05, 218], [10.66, 218], [10.66, 0], [11, 0], [11, -1], [10.66, -1], [8.66, -9.5, 2, 0, -90], [8.66, -11.5]]));
  // (below its foot's rounded edge a tongue 5.34 wide, its end rounded r 2)
  union() {
    translate([-12, -9.5, -12]) cube([24, 230, 24]);
    translate([0, 0, -12]) linear_extrude(24) hull() { for (x = [-0.668, 0.668]) translate([x, -9.5]) circle(r = 2, $fn = 24); translate([-2.668, -9.5]) square([5.336, 1]); }
  }
}
module fixing_block() difference() {
  translate([-22.4, 0, 0]) rotate([90, 0, 90]) linear_extrude(22.4) polygon(wire([[22.4, 0], [0, 0], [0, -40], [22.4, -40]]), convexity = 4);
}
// (the valves' holder, sheet 2 thick: its web, bent r 5 to its top, which runs on to the tab with the valve's bore d 21.3,
// bent down again; its free corners rounded r 10)
module rounded(x0, x1, y0, y1, r) hull() for (x = [x0 + r, x1 - r], y = [y0 + r, y1 - r]) translate([x, y]) circle(r = r, $fn = 32);
module valve_holder() {
  // (the web and the top as far as x -28, z 0 to -112)
  intersection() {
    translate([0, 0, -112]) linear_extrude(112) polygon(concat([[-28, 2]], arc_open([-5, -3], 5, 90, 0), [[0, -3], [0, -43], [-2, -43], [-2, 0], [-28, 0]]));
    // (the web's corners at y -43, the top's at x -28)
    union() {
      translate([-2.5, 0, 0]) rotate([90, 0, 90]) linear_extrude(3) translate([0, 0]) rounded(-43, 20, -112, 0, 10);
      translate([0, -0.5, 0]) rotate([-90, -90, 0]) linear_extrude(3) rounded(-112, 0, -28, 20, 10);
    }
  }
  // (the tab, z -78.5 to -33.5: the top on to x -53, bent down to y -43, its bore)
  difference() {
    intersection() {
      translate([0, 0, -78.5]) linear_extrude(45) polygon(concat([[-58, -43], [-56, -43], [-56, -10]], arc_open([-46, -10], 10, 180, 90), [[-46, 0], [-27, 0], [-27, 2]], arc_open([-53, -3], 5, 90, 180), [[-58, -3]]));
      translate([-60, 0, 0]) rotate([90, 0, 90]) linear_extrude(60) rounded(-43, 20, -78.5, -33.5, 10);
    }
    translate([-60, -20.5, -56]) rotate([0, 90, 0]) cylinder(r = 10.66, h = 6, $fn = 48);
  }
  // (the top's corners where the tab leaves it, rounded r 10)
  for (z = [-88.5, -23.5]) translate([0, 2, 0]) rotate([90, 0, 0]) linear_extrude(2) difference() {
    translate([-38, z < -50 ? -88.5 : -33.5]) square([10.01, 10]);
    translate([-38, z]) circle(r = 10, $fn = 32);
  }
}
module absorber_bracket() difference() {
  translate([0, 0, 0])  linear_extrude(19) polygon(wire([[11, 26], [11, 16.5], [41, 15.5, 1, 90, 0], [42, 15.5], [50, 14.2873, 8, 180, 250], [47.2638, 6.7698], [51.5, 5.2279], [51.5, 3.3453], [50, 2.4793], [50, 1.5], [51.5, 0], [62.5, 0], [69.5, 7], [69.5, 22], [62.5, 29], [11, 29], [10.8, 28.8, 0.2, 0, 90], [10.8, 29], [4, 29], [0, 25], [0, 3], [3, 0], [5.5, 0], [7, 1.5], [7, 2.4793], [5.5, 3.3453], [5.5, 5.2279], [10, 6.8658], [10, 25.4226]]));
  translate([0, 0, 0])  translate([0, 0, -1]) linear_extrude(21) for (w = [[[28.5, 22.75, 2.067, -90, -450]], [[57.5, 17, 7.4585, -90, -450]]]) polygon(wire(w));
  // (a groove 12 wide in its underside's middle, 3.25 deep, its end round)
  hull() { translate([10.99, 16.4, 3.5]) cube([1, 3.35, 12]); translate([35.5, 16.4, 9.5]) rotate([-90, 0, 0]) cylinder(r = 6, h = 3.35, $fn = 24); }
}
module absorber() rotate([0, 90, 0]) rotate_extrude($fn = 48) polygon(wire([[0, -12, 12.5, -61.3146, -90], [0, -24.5], [0, 64], [6.7667, 64], [7.25, 63.5167], [7.25, 51], [7.3865, 51], [8, 50.3865], [8, 2.1135], [7.3865, 1.5], [7.35, 1.5], [7.35, 0], [2.5, 0], [2.5, -12.5], [6, -12.5]]));

if (part == "frame_a") {
  multmatrix([[0, 1, 0, 400], [-1, 0, 0, -22.5], [0, 0, 1, 93.5], [0, 0, 0, 1]]) color(grey) base_plate();
  multmatrix([[0, -1, 0, 400], [0, 0, 1, 27.5], [-1, 0, 0, 93.5], [0, 0, 0, 1]]) color(grey) dosing_housing();
  multmatrix([[0, -1, 0, 477.1], [-0.7624, 0, 0.6471, 2.5], [-0.6471, 0, -0.7624, 77.5], [0, 0, 0, 1]]) color(grey) dosing_cylinder();
  multmatrix([[-1, 0, 0, 488.6], [0, 0.8991, 0.4377, 0.2844], [0, 0.4377, -0.8991, 54.1777], [0, 0, 0, 1]]) color(grey) fixing_block();
  multmatrix([[1, 0, 0, 513], [0, 0.8991, -0.4377, -3.5785], [0, 0.4377, 0.8991, 136.8237], [0, 0, 0, 1]]) color(grey) valve_holder();
  multmatrix([[0, 0, 1, 35.5028], [1, 0, 0, -28.5], [0, 1, 0, 16.1434], [0, 0, 0, 1]]) color(drive) absorber_bracket();
  multmatrix([[1, 0, 0, 24.0028], [0, -0.5, -0.866, 29], [0, 0.866, -0.5, 33.1434], [0, 0, 0, 1]]) color(drive) absorber();
}
if (part == "frame_b") {
  multmatrix([[-1, 0, 0, 0], [0, 1, 0, -22.5], [0, 0, -1, -46], [0, 0, 0, 1]]) color([128, 128, 128] / 255) support_plate();
  multmatrix([[0, -1, 0, -69], [1, 0, 0, -12.5], [0, 0, 1, 40], [0, 0, 0, 1]]) color(grey) piston_bracket();
  multmatrix([[0, -1, 0, 201], [-1, 0, 0, 2.5], [0, 0, -1, 31.5], [0, 0, 0, 1]]) color(grey) piston_rod();
}
