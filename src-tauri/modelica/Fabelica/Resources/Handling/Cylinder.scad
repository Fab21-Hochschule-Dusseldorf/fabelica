// Fabelica.Handling.Cylinder (mm): its housing along x from frame_a, its rod and piston at rod.frame_a (Travel along x);
// Look Compact: a compact cylinder Length long, its body Bore + 18 square with T-slots, its rod out 6 at Travel 0;
// Look Slide: a rodless linear drive Length long, its profile 45 x 45 centred on x, its slide on its +z side at SlideAt
// (its leg along +y)
Stroke = 100; Bore = 32; RodDiameter = 12; Plate = 0; Housing = 160; RodOut = 15; Look = 1; Length = 400; SlideAt = 79.1;
SwitchAt = []; part = "frame_a";
L = is_num(Look) ? Look : Look == "Slide" ? 2 : Look == "Compact" ? 3 : 1;
w = Bore + 14;
function arc_open(c, r, a0, a1) = let(n = max(2, ceil(abs(a1 - a0) / 6))) [for (k = [0 : n - 1]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
function wire(w) = [for (s = w) for (p = len(s) == 2 ? [s] : arc_open([s[0], s[1]], s[2], s[3], s[4])) p];
// (Look Slide, the B1 thesis's as measured: the profile's section (y from its -y face, z), its slot side at +z under the
// slide; its end caps' (the side the slide's leg runs along, +y, 7.8 higher); the slide's (y as the profile's, z))
SLIDE_BODY = [[38.9, 22.5], [40.2, 21.2], [40.949, 21.2], [41.427, 22.027], [42, 19.5, 3, 91.9486, -1.9486], [44.998, 19.398], [44.527, 18.927], [43.7, 18.449], [43.7, 17.7], [45, 16.4], [45, -16.4], [43.7, -17.7], [43.7, -18.449], [44.527, -18.927], [42, -19.5, 3, 1.9486, -91.9486], [41.898, -22.498], [41.427, -22.027], [40.949, -21.2], [40.2, -21.2], [38.9, -22.5], [27.5, -22.5], [25.3, -21.909, 0.2, -100.0743, -180], [25.1, -21.909], [25.3, -21.2, 0.2, 180, 90], [25.3, -21], [25.7, -21], [28.052, -18.8, 1, -65.0247, 90], [28.052, -17.8], [16.948, -18.8, 1, 90, 245.0247], [16.526, -19.706], [19.3, -21], [19.7, -21.2, 0.2, 90, 0], [19.9, -21.2], [19.7, -21.909, 0.2, 0, -79.9257], [19.735, -22.106], [17.5, -22.5], [6.1, -22.5], [4.8, -21.2], [4.051, -21.2], [3.573, -22.027], [3, -19.5, 3, -88.0514, -181.9486], [0.002, -19.398], [0.473, -18.927], [1.3, -18.449], [1.3, -17.7], [0, -16.4], [0, -5], [0.591, -2.8, 0.2, 169.9257, 90], [0.591, -2.6], [1.3, -2.8, 0.2, 90, 0], [1.5, -2.8], [1.5, -3.2], [3.7, -5.552, 1, -155.0247, 0], [4.7, -5.552], [3.7, 5.552, 1, 0, 155.0247], [2.794, 5.974], [1.5, 3.2], [1.3, 2.8, 0.2, 0, -90], [1.3, 2.6], [0.591, 2.8, 0.2, -90, -169.9257], [0.394, 2.765], [0, 5], [0, 16.4], [1.3, 17.7], [1.3, 18.449], [0.473, 18.927], [3, 19.5, 3, -178.0514, -271.9486], [3.102, 22.498], [3.573, 22.027], [4.051, 21.2], [4.8, 21.2], [6.1, 22.5], [17.5, 22.5], [19.7, 21.909, 0.2, 79.9257, 0], [19.9, 21.909], [19.7, 21.2, 0.2, 0, -90], [19.7, 21], [19.3, 21], [16.948, 18.8, 1, 114.9753, 270], [16.948, 17.8], [28.052, 18.8, 1, -90, 65.0247], [28.474, 19.706], [25.7, 21], [25.3, 21.2, 0.2, -90, -180], [25.1, 21.2], [25.3, 21.909, 0.2, 180, 100.0743], [25.265, 22.106], [27.5, 22.5]];
SLIDE_CAP = [[51.5, 33.1, 13.5, -128.2621, -87.1001], [52.183, 19.617], [52.8, 19], [52.8, -19], [51.5, -33.1, 13.5, 87.1001, 128.2621], [43.14, -22.5], [0, -22.5], [0, 22.5]];
SLIDE_CAR = [[4, 45.25], [3, 44.7, 1, 0, -90], [3, 43.7], [1.814, 42.7, 1, 90, 225], [1.107, 41.993], [4.414, 40.1, 1, -135, -90], [4.414, 39.1], [8.586, 40.1, 1, -90, -45], [9.293, 39.393], [11.186, 42.7, 1, -45, 90], [11.186, 43.7], [10, 44.7, 1, -90, -180], [9, 44.7], [9.75, 45.25, 0.75, 180, 90], [9.75, 46], [35.25, 45.25, 0.75, 90, 0], [36, 45.25], [35, 44.7, 1, 0, -90], [35, 43.7], [33.814, 42.7, 1, 90, 225], [33.107, 41.993], [36.414, 40.1, 1, -135, -90], [36.414, 39.1], [40.586, 40.1, 1, -90, -45], [41.293, 39.393], [43.186, 42.7, 1, -45, 90], [43.186, 43.7], [42, 44.7, 1, -90, -180], [41, 44.7], [41.75, 45.25, 0.75, 180, 90], [41.75, 46], [47, 46], [63, 30], [63, 9.5], [47, 9.5], [47, 22.5], [36.6, 22.5], [36.6, 32.5], [8.4, 32.5], [8.4, 22.5], [1, 22.5], [-4, 27.5], [-4, 43], [-1, 46], [3.25, 45.25, 0.75, 90, 0]];
module yz(x0, l) translate([x0, -22.5, 0]) rotate([90, 0, 90]) linear_extrude(l) children();
module drive_body() color([176, 176, 176] / 255) {
  yz(25, Length - 50) polygon(wire(SLIDE_BODY));
  // (its band's cover under the slide, 23.2 wide, 10 high)
  translate([25, -11.6, 22.5]) cube([Length - 50, 23.2, 10]);
  for (x = [0, Length - 25]) difference() {
    yz(x, 25) polygon(wire(SLIDE_CAP));
    // (its tie rods' bores, d 3.24, 16.6 deep, drilled; six bores d 3.3, 2 deep, in its end face)
    for (u = [6.25, 38.75], v = [-16.25, 16.25]) translate([x == 0 ? 0 : Length, u - 22.5, v]) rotate([0, x == 0 ? 90 : -90, 0]) {
      translate([0, 0, -1]) cylinder(r = 1.621, h = 17.6, $fn = 16); translate([0, 0, 16.595]) cylinder(r1 = 1.621, r2 = 0, h = 0.738, $fn = 16);
    }
    for (p = [[2.9, 9], [13.5, 19.55], [31.5, 19.55]], s = [-1, 1]) translate([x == 0 ? -1 : Length - 2, p[0] - 22.5, s * p[1]]) rotate([0, 90, 0]) cylinder(r = 1.65, h = 3, $fn = 16);
    // (the ports at frame_a, G 1/8, 9.7 deep: two in its end face, one each side)
    if (x == 0) {
      for (u = [10, 26.5]) translate([-1, u - 22.5, 0]) rotate([0, 90, 0]) cylinder(r = 4.283, h = 10.73, $fn = 24);
      for (p = [[18, 29], [8, 16]], s = [-1, 1]) translate([p[0], p[1] - 22.5, s * 23.5]) rotate([s > 0 ? 180 : 0, 0, 0]) cylinder(r = 4.283, h = 10.73, $fn = 24);
    }
  }
}
// (a magnetic switch in a T-slot, its plug M8 at its end, the B1 thesis's as measured: in its own frame its body along z
// from 0, its slot side at y 0, its plug down along -z)
module mag_switch() color([51, 51, 51] / 255) {
  translate([-3.8, 0, 0]) cube([7.6, 16.9, 11.6]);
  hull() { translate([-3.8, 0, 11.6]) cube([7.6, 14.9, 0.01]); translate([-3.2, 0, 13.7]) cube([6.4, 11.2, 0.01]); }
  translate([-3.15, 0, 13.7]) cube([6.3, 10.2, 16.25]);
  translate([0, 13.1, -6.7]) { cylinder(r = 3.25, h = 6.8, $fn = 24); translate([0, 0, 2]) cylinder(r = 3.75, h = 4.7, $fn = 24); }
  translate([0, 10.2, 27.2]) rotate([-90, 0, 0]) cylinder(r = 1.5, h = 0.8, $fn = 16);
}
module drive_slide() color([176, 176, 176] / 255) {
  difference() {
    yz(SlideAt - 52.5, 105) polygon(wire(SLIDE_CAR));
    // (two bores M5 40 apart through its top, counterbored d 9, 2.1 deep, and a centring pocket d 14, 3 deep, between them)
    for (x = [-20, 20]) translate([SlideAt + x, 0, 32]) { cylinder(r = 2.458, h = 15, $fn = 16); translate([0, 0, 11.9]) cylinder(r = 4.5, h = 3, $fn = 24); }
    translate([SlideAt, 0, 43]) cylinder(r = 7, h = 4, $fn = 32);
  }
  // (its wipers at its ends)
  for (s = [-1, 1]) translate([SlideAt + s * 52.5, 0, 39]) rotate([0, s * 90, 0]) cylinder(r = 4.5, h = 1.6, $fn = 24);
}
// (Look Compact, the B1 thesis's bore 32 as measured, scaled by Bore / 32 across: its body's section, centred, its tie rods'
// bores at the corners, counterbored at both ends, two ports G1/8 on its -z face 8 from its ends; its piston d 32, 4 thick,
// 16 from its back at Travel 0, its rod d 12 out of its front by 6, flats 10 across and a thread M5 at its end)
COMPACT = [[-10.307, -25], [-16, -16, 9, -90, -180], [-25, -16], [-24.6, -7.6, 0.4, 180, 90], [-24.6, -7.2], [-23.6, -7.5, 0.3, 90, 0], [-22.9, -7.5, 0.4, 180, 270], [-22.9, -7.9], [-20.3, -7.5, 0.4, -90, 0], [-19.9, -7.5], [-20.3, -1.5, 0.4, 0, 90], [-20.3, -1.1], [-22.9, -1.5, 0.4, 90, 180], [-23.6, -1.5, 0.3, 0, -90], [-23.6, -1.8], [-24.6, -1.4, 0.4, -90, -180], [-25, -1.4], [-24.6, 1.4, 0.4, 180, 90], [-24.6, 1.8], [-23.6, 1.5, 0.3, 90, 0], [-22.9, 1.5, 0.4, 180, 270], [-22.9, 1.1], [-20.3, 1.5, 0.4, -90, 0], [-19.9, 1.5], [-20.3, 7.5, 0.4, 0, 90], [-20.3, 7.9], [-22.9, 7.5, 0.4, 90, 180], [-23.6, 7.5, 0.3, 0, -90], [-23.6, 7.2], [-24.6, 7.6, 0.4, -90, -180], [-25, 7.6], [-16, 16, 9, 180, 90], [-16, 25], [-7.6, 24.6, 0.4, 90, 0], [-7.2, 24.6], [-7.5, 23.6, 0.3, 0, -90], [-7.5, 22.9, 0.4, 90, 180], [-7.9, 22.9], [-7.5, 20.3, 0.4, 180, 270], [-7.5, 19.9], [-1.5, 20.3, 0.4, -90, 0], [-1.1, 20.3], [-1.5, 22.9, 0.4, 0, 90], [-1.5, 23.6, 0.3, -90, -180], [-1.8, 23.6], [-1.4, 24.6, 0.4, 180, 90], [-1.4, 25], [1.4, 24.6, 0.4, 90, 0], [1.8, 24.6], [1.5, 23.6, 0.3, 0, -90], [1.5, 22.9, 0.4, 90, 180], [1.1, 22.9], [1.5, 20.3, 0.4, 180, 270], [1.5, 19.9], [7.5, 20.3, 0.4, -90, 0], [7.9, 20.3], [7.5, 22.9, 0.4, 0, 90], [7.5, 23.6, 0.3, -90, -180], [7.2, 23.6], [7.6, 24.6, 0.4, 180, 90], [7.6, 25], [16, 16, 9, 90, 0], [25, 16], [24.6, 7.6, 0.4, 0, -90], [24.6, 7.2], [23.6, 7.5, 0.3, -90, -180], [22.9, 7.5, 0.4, 0, 90], [22.9, 7.9], [20.3, 7.5, 0.4, 90, 180], [19.9, 7.5], [20.3, 1.5, 0.4, 180, 270], [20.3, 1.1], [22.9, 1.5, 0.4, -90, 0], [23.6, 1.5, 0.3, 180, 90], [23.6, 1.8], [24.6, 1.4, 0.4, 90, 0], [25, 1.4], [24.6, -1.4, 0.4, 0, -90], [24.6, -1.8], [23.6, -1.5, 0.3, -90, -180], [22.9, -1.5, 0.4, 0, 90], [22.9, -1.1], [20.3, -1.5, 0.4, 90, 180], [19.9, -1.5], [20.3, -7.5, 0.4, 180, 270], [20.3, -7.9], [22.9, -7.5, 0.4, -90, 0], [23.6, -7.5, 0.3, 180, 90], [23.6, -7.2], [24.6, -7.6, 0.4, 90, 0], [25, -7.6], [16, -16, 9, 0, -90], [16, -25], [10.307, -25.4, 0.4, 90, 164.9209], [9.921, -25.296], [9.157, -26.6, 0.4, -15.0419, -90], [9.157, -27], [-9.157, -26.6, 0.4, -90, -164.9581], [-9.544, -26.704], [-10.307, -25.4, 0.4, 15.0791, 90]];
module compact_body() let(k = Bore / 32) color([176, 176, 176] / 255) difference() {
  rotate([90, 0, 90]) linear_extrude(Length) scale(k) polygon(wire(COMPACT));
  for (y = [-16, 16], z = [-16, 16]) translate([0, y * k, z * k]) {
    for (x = [-1, Length - 5]) translate([x, 0, 0]) rotate([0, 90, 0]) cylinder(r = 5.05 * k, h = 6, $fn = 24);
    translate([-1, 0, 0]) rotate([0, 90, 0]) cylinder(r = 2.458 * k, h = Length + 2, $fn = 16);
  }
  translate([Length - 25, 0, 0]) rotate([0, 90, 0]) cylinder(r = 6 * k, h = 26, $fn = 32);
  for (x = [8, Length - 8]) translate([x, 0, -25 * k - 1]) cylinder(r = 4.283, h = 10, $fn = 24);
}
module compact_rod() let(k = Bore / 32) color([210, 210, 215] / 255) {
  translate([16, 0, 0]) rotate([0, 90, 0]) cylinder(r = 16 * k, h = 4, $fn = 48);
  difference() {
    translate([20, 0, 0]) rotate([0, 90, 0]) cylinder(r = 6 * k, h = Length - 14, $fn = 32);
    for (s = [-1, 1]) translate([Length + 1.3, s > 0 ? 5 * k : -7 * k - 5, -10]) cube([10, 5 + 2 * k, 20]);
    translate([Length + 6 - 10, 0, 0]) rotate([0, 90, 0]) cylinder(r = 2.458 * k, h = 11, $fn = 16);
  }
}
if (L == 3) {
  if (part == "frame_a") compact_body();
  if (part == "rod.frame_a") compact_rod();
} else if (L == 2) {
  if (part == "frame_a") {
    drive_body();
    // (its magnetic switches in the slot of its -y face, each SwitchAt[i] from frame_a, its plug towards frame_a)
    for (x = SwitchAt) multmatrix([[0, 0, 1, x], [0, -1, 0, -17.8], [1, 0, 0, 0], [0, 0, 0, 1]]) mag_switch();
  }
  if (part == "rod.frame_a") drive_slide();
} else {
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
    if (Plate > 0) color("dimgray") translate([Housing + RodOut, -Plate / 2, -Plate / 2]) cube([10, Plate, Plate]);
  }
}
