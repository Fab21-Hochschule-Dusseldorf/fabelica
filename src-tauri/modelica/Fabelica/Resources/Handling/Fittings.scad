// Fabelica.Handling.Fittings (mm): fittings, valves and tubes of a machine's pneumatics and its fluid lines, their look
// alone: fitting i of Kinds[i] at (X[i], Y[i], Z[i]) in frame_a, its x along (UX[i], UY[i], UZ[i]), its y along (VX[i],
// VY[i], VZ[i]), its z their cross product; each in its colours, the B1 thesis's as measured, in its own frame:
//  1 a ball valve for tubes d 15, its run along z (96.6 long, its middle at the origin), its lever towards -y;
//  2 a push-in T for tubes d 15, its run along z (80.96, its middle at the origin), its branch along +x, a union nut on each;
//  3 an elbow for tubes d 15, its arms along +y and -x from its corner at the origin, their ends 41 out;
//  4 a one-way flow control valve, banjo, M5 for a tube d 6: its screw along y, its thread at -y, its body along +z;
//  5 one smaller (M5 for a tube d 4): its screw along y from -3 to 23.5, its body along +z from (0, 13.5, 0);
//  6 a push-in elbow G1/8 for a tube d 8: its thread along -y, its port along +z;
//  7 a one-way flow control valve G1/4: its body along y from -5.35 to 31.7, its port along +z from (0, 13.2, 0);
//  8 a tube d 15/11, Lengths[i] long along z from the origin.
//  9 a 2/2 solenoid valve for fluids: z up its axis from its body's bottom, its ports G 1/4 along +-y, its plug towards +x;
// 10 a port's seal G 1/4 (a ring d 18.2, 2.2 thick, two thin discs), 11 a seal ring d 17.9, 2 thick: from a port's face out along z;
// 12 a blanking cap, hex 24 across its flats, 7 thick, along z from its base; 13 a hose d 5.8, Lengths[i] long along z;
// 14 an inline connector for a tube d 15 along z from its bottom (its hex nut 26.75 across its flats, its crown);
// 15 a push-in elbow for tubes d 15: its nut along -y from its corner at the origin, the other port down along -z;
// 16 a service unit (filter and regulator, its gauge) on its bracket: the bracket's plate at y 0 behind it, its bottom at z 0.
// Each a stack of round pieces, or two of them (an elbow, a banjo) turned about their axes.
Kinds = []; X = []; Y = []; Z = []; UX = []; UY = []; UZ = []; VX = []; VY = []; VZ = []; Lengths = []; part = "frame_a";
function arc_open(c, r, a0, a1) = let(n = max(2, ceil(abs(a1 - a0) / 6))) [for (k = [0 : n - 1]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
function wire(w) = [for (s = w) for (p = len(s) == 2 ? [s] : arc_open([s[0], s[1]], s[2], s[3], s[4])) p];
white = [255, 255, 255] / 255;
grey = [176, 176, 176] / 255;

// (1, its pieces: the body, its two unions' nuts and ends, the ball's spindle and the lever)
module hand_valve() {
  color([255, 255, 255] / 255) translate([0, 0, -21.4996]) cylinder(r = 10.3, h = 43, $fn = 48);
  color([173, 173, 173] / 255) translate([0, 0, 46.3004]) cylinder(r = 11.65, h = 2, $fn = 48);
  color([173, 173, 173] / 255) translate([0, 0, -48.2996]) cylinder(r = 11.65, h = 2, $fn = 48);
  color([173, 173, 173] / 255) translate([0, 0, -48.2996]) cylinder(r = 8.7, h = 15, $fn = 48);
  color([173, 173, 173] / 255) translate([0, 0, 33.3004]) cylinder(r = 8.7, h = 15, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, -39.4996]) cylinder(r = 14.5, h = 10, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, -40.4996]) cylinder(r = 12.3, h = 1, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, -41.4996]) cylinder(r = 12.8, h = 1, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, -29.4996]) cylinder(r = 12.75, h = 8, $fn = 48);
  multmatrix([[-0.0175, 0.9999, 0, -0.0469], [0, 0, -1, 220.206], [-0.9999, -0.0175, 0, -5.545], [0, 0, 0, 1]]) color([255, 255, 255] / 255) translate([0, 0, 207.006]) cylinder(r = 10.8, h = 37.6, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, 29.0004]) cylinder(r = 14.5, h = 10.5, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, 21.5004]) cylinder(r = 12.75, h = 7.5, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, 39.5004]) cylinder(r = 12.3, h = 1, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, 40.5004]) cylinder(r = 12.8, h = 1, $fn = 48);
  multmatrix([[-0.0175, 0.9999, 0, -0.0472], [0, 0, -1, 220.206], [-0.9999, -0.0175, 0, -5.545], [0, 0, 0, 1]]) color([255, 255, 255] / 255) translate([0, 0, 238.606]) cylinder(r = 18.6997, h = 12.4, $fn = 48);
}

// (2: the run and the branch, each port's collet and release ring, its union nut)
module push_in_tee() {
  color([255, 255, 255] / 255) translate([0, 0, -37.4797]) cylinder(r = 11.4, h = 74.96, $fn = 48);
  multmatrix([[0, 0, 1, 198.1249], [0, 1, 0, 0], [-1, 0, 0, 0.0003], [0, 0, 0, 1]]) color([255, 255, 255] / 255) translate([0, 0, -198.1249]) cylinder(r = 11.4, h = 37.48, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, 38.9803]) cylinder(r = 11.25, h = 1.5, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, 37.4803]) cylinder(r = 9, h = 1.5, $fn = 48);
  multmatrix([[0, 0, 1, 198.1249], [0, 1, 0, 0], [-1, 0, 0, 0.0003], [0, 0, 0, 1]]) color([255, 255, 255] / 255) translate([0, 0, -160.6449]) cylinder(r = 9, h = 1.5, $fn = 48);
  multmatrix([[0, 0, 1, 198.1249], [0, 1, 0, 0], [-1, 0, 0, 0.0003], [0, 0, 0, 1]]) color([255, 255, 255] / 255) translate([0, 0, -159.1449]) cylinder(r = 11.25, h = 1.5, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, -38.9797]) cylinder(r = 9, h = 1.5, $fn = 48);
  color([255, 255, 255] / 255) translate([0, 0, -40.4797]) cylinder(r = 11.25, h = 1.5, $fn = 48);
  multmatrix([[-1, 0, 0.0004, -0.4126], [0, 1, 0.0003, -0.3293], [-0.0004, 0.0003, -1, 1086.6451], [0, 0, 0, 1]]) color([255, 255, 255] / 255) rotate_extrude($fn = 48) polygon(wire([[14.946, 1116.1468], [11.4037, 1122.1079], [11.3959, 1122.1207], [0, 1122.1249], [0, 1101.1249], [14.9868, 1101.1194], [14.9875, 1101.2204]]));
  multmatrix([[0.0003, -0.0001, -1, 197.7945], [0, 1, -0.0001, 0.0112], [1, 0, 0.0003, -0.0511], [0, 0, 0, 1]]) color([255, 255, 255] / 255) rotate_extrude($fn = 48) polygon(wire([[14.9912, 183.3032], [14.9909, 183.3195], [0, 183.3146], [0, 162.3146], [11.3982, 162.3183], [11.4001, 162.3214], [11.4131, 162.3429], [14.8191, 168.0734], [14.99, 183.1817]]));
  multmatrix([[-1, 0, 0.0004, -0.4629], [0, 1, -0.0001, 0.1492], [-0.0004, -0.0001, -1, 1086.7693], [0, 0, 0, 1]]) color([255, 255, 255] / 255) rotate_extrude($fn = 48) polygon(wire([[0, 1072.2891], [0, 1051.2891], [11.3988, 1051.284], [11.4097, 1051.3017], [14.7739, 1057.1393], [15.0075, 1072.2081], [15.0071, 1072.2825]]));
}

// (an elbow, its arms along +y and -x from its corner at the origin, each a push-in port for a tube d 15 with its nut,
// its grip 12 grooves; the arms each turned about its axis, met where they meet, at 45 deg)
ELBOW_ARM = [[0, -11], [0, 0, 6.5, -90, 0], [6.5, 0], [6.5, 12], [7.5, 12], [7.5, 39.5], [8.5, 41], [11.5, 41], [11.5, 39], [8.5, 39], [8.5, 38], [12, 38], [13, 35.4142, 1, 180, 225], [12.2929, 34.7071], [15, 30.5858, 1, 45, 0], [16, 30.5858], [16, 18.5], [15.5, 18], [13, 17.5, 2.5, 0, -90], [13, 15], [11, 15], [11, 12], [11.2, 12], [11.2, 11.8], [11, 11.8], [0, 0, 11, 0, -90]];
module elbow_arm() difference() {
  rotate_extrude($fn = 48) polygon(wire(ELBOW_ARM));
  for (a = [0 : 30 : 330]) rotate([0, 0, a]) hull() for (h = [20.586, 30.586]) translate([17.8, 0, h]) sphere(r = 2, $fn = 12);
}
module elbow() {
  intersection() { rotate([-90, 0, 0]) elbow_arm(); rotate([0, 0, -45]) translate([-100, 0, -100]) cube(200); }
  intersection() { rotate([0, -90, 0]) elbow_arm(); rotate([0, 0, -45]) translate([-100, -200, -100]) cube(200); }
}

// (a one-way flow control valve, banjo type, M5, for a tube d 6: its screw along y (its thread -y, its head +y), the
// body with its push-in port along +z from the ring round it, its sides flat at x +-5.9; each turned about its axis,
// met where they meet)
FCV_SCREW = [[1, 3], [1, -12.75], [1.1732, -13.05], [2.0095, -13.05], [2.5, -12.5595], [2.5, -9.7], [3.9, -9.7], [3.9, -9.45], [4.2, -9.45], [4.2, -8.75], [3.95, -8.45, 0.3, -90, -138.1897], [3.7264, -8.65], [4.45, -8.65], [4.45, 5.1], [3.75, 5.1], [3.75, 5.15], [4.45, 5.15], [4.45, 9.4959], [3.75, 9.9], [2.6, 9.9], [2.6, 10.9], [2.4, 11.1], [2.2865, 11.1], [2.1, 10.7], [2.1, 9.9], [1.95, 10.1], [0, 10.1], [0, 3]];
FCV_BODY = [[0, 0], [1.5, 0], [1.5, 5], [3, 5], [3.3, 21.7, 0.3, -180, -270], [3.3, 22], [5.7, 21.3737, 0.2, 80, 0], [5.9, 21.3737], [5.9, 20.5], [4.45, 20.1, 0.4, 90, 180], [4.05, 20.1], [4.05, 19.3], [4.55, 19.3], [4.75, 19.1], [4.75, 17.9], [5.85, 17.9], [5.85, 16.9], [6, 16.6402], [6, 7.15], [5.3, 5.0358, 1, 135, 180], [4.3, 5.0358], [4.3, 0]];
// (where the body's arm is, nearer it than the screw: z > |y|)
module fcv_wedge() intersection() { rotate([45, 0, 0]) translate([-20, -40, 0]) cube([40, 80, 40]); rotate([-45, 0, 0]) translate([-20, -40, 0]) cube([40, 80, 40]); }
module fcv() {
  difference() { rotate([-90, 0, 0]) rotate_extrude($fn = 32) polygon(wire(FCV_SCREW)); fcv_wedge(); }
  intersection() { rotate_extrude($fn = 32) polygon(wire(FCV_BODY)); translate([-5.9, -10, 0]) cube([11.8, 20, 30]); fcv_wedge(); }
}

// (a fitting of two arms: one turned about y, through, one turned about z from (0, yc, 0) up, the first's section
// taken on its -z side, the second's across y (where it meets the first, that one's own round section, turned: a
// ball within it))
module banjo(along_y, up_z, yc) {
  rotate([-90, 0, 0]) rotate_extrude($fn = 32) polygon(wire(along_y));
  translate([0, yc, 0]) rotate_extrude($fn = 32) polygon(wire(up_z));
}
FCVS_Y = [[4.7, 23.5], [0, 23.5], [0, -3], [2.0095, -3], [2.5, -2.5095], [2.5, -0.9405], [2.0095, -0.45], [2.2, -0.45], [2.2, 0], [3.5, 0], [3.5, 0.55], [4, 0.55], [4, 1.55], [4.5, 1.55], [4.8, 1.6304], [4.8, 7.7696], [4.5, 7.85], [4.5, 10.65], [4.3, 10.85], [4.4, 10.85], [4.4, 16.7613], [3.9, 17.05], [2.95, 17.05], [2.95, 18.15], [4.7, 18.15]];
FCVS_Z = [[0, -4.4], [0, 5.3], [3, 5.3], [3, 18.6], [4.85, 18.6], [4.85, 17.1], [3.395, 17.1], [3.395, 16.2], [5.2, 16.2], [5.2, 7.5], [3.95, 6.7783], [3.95, 4.0021], [3.6, 3.8], [0, 0, 4.4, 35.0968, -90]];
LFIT_Y = [[0, 8.6], [0, 0, 2.8, 90, 0], [2.8, 0], [2.8, -15.1], [4.283, -15.1], [4.864, -14.519], [4.864, -10], [6.5, -10], [6.5, -8.1], [6.7, -7.85, 0.25, -90, 0], [6.95, -7.85], [6.95, -7.63], [8.2, -7.63], [9.2, -6.63], [9.2, 4.6404], [8.9, 5.16], [7.7, 5.16], [7.7, 8.1959], [7, 8.6]];
LFIT_Z = [[0, -9.2], [0, 0, 2.8, -90, 0], [2.8, 0], [2.8, 10.3], [4, 10.3], [4.3, 28.1, 0.3, -180, -270], [4.3, 28.4], [6.7, 27.7737, 0.2, 80, 0], [6.9, 27.7737], [6.9, 26.4], [5.1, 26.2, 0.2, 90, 180], [4.9, 26.2], [4.9, 25.6], [6.6879, 25.6], [6.9, 25.3879], [6.9, 24.7], [6.8, 24.6], [6.9, 24.5], [6.9, 23.7], [7.0428, 23.7], [7.2, 20.7], [0, 0, 9.2, 38.5, -90]];
GRLA_Y = [[4.5, 31.1], [0, 31.1], [0, 15.1], [3, 15.1], [3, -5.15], [3.1155, -5.35], [5.7225, -5.35], [6.5785, -4.494], [6.5785, 0], [9, 0], [9, 2], [8.5, 2], [8.5, 2.3], [9.55, 2.4, 0.2, -30, 0], [9.75, 2.4], [9.95, 3.5, 0.2, 180, 90], [9.95, 3.7], [10, 3.7], [10, 23.9], [9.6, 23.9], [9.6, 29.3917], [8.2, 30.2], [5.6, 30.6, 0.4, -90, -180], [5.2, 30.6], [5.2, 31.5], [5, 31.7], [4.8184, 31.7], [4.6, 31.1], [4.6, 30.9268]];
GRLA_Z = [[0, -10], [0, 0, 3, -90, 50.7035], [1.9, 2.3216], [1.9, 10], [5.7225, 10], [5.7225, 25.144], [6.5785, 26], [9.1, 26], [9.5, 25.6], [9.5, 12.25], [8.25, 11], [8.25, 10], [8.4, 8.4, 1.6, 90, 0], [10, 8.4], [0, 0, 10, 0, -90]];

// (10: a port's seal, G 1/4: a ring d 18.2/14.4, 2.2 thick, from the port's face out along z, two thin discs d 15.5 in it;
// 11: a seal ring d 17.9/13.1, 2 thick, 0.4 out from the face; 12: a blanking cap, hex 24 across its flats, 7 thick,
// from its base along z; 13: a hose d 5.8, Lengths[i] long along z)
module ring(ro, ri, z0, h) translate([0, 0, z0]) difference() { cylinder(r = ro, h = h, $fn = 48); translate([0, 0, -1]) cylinder(r = ri, h = h + 2, $fn = 48); }
module port_seal() { color([243, 231, 231] / 255) ring(9.12, 7.22, 0, 2.2); color([0, 144, 148] / 255) { ring(7.77, 7.13, -0.2, 0.75); ring(7.74, 7.13, 1.65, 0.75); } }
module seal_ring() color([243, 231, 231] / 255) ring(8.96, 6.57, 0.4, 2);
module hex_cap() color([243, 231, 157] / 255) linear_extrude(7) circle(r = 12 / cos(30), $fn = 6);
module hose(l) color([5, 5, 5] / 255) cylinder(r = 2.91, h = l, $fn = 16);
// (14: an inline connector for a tube d 15, along z from its bottom: its hex nut 26.75 across its flats, a sleeve, its body
// and its crown of 18 teeth)
module inline_connector() color([231, 231, 231] / 255) difference() {
  union() {
    intersection() { cylinder(r = 15, h = 13.8, $fn = 48); rotate([0, 0, 30]) linear_extrude(13.8) circle(r = 13.375 / cos(30), $fn = 6); translate([0, 0, -1]) cylinder(r1 = 11.26 - 1.13, r2 = 30, h = 18.8, $fn = 48); }
    translate([0, 0, 13.8]) cylinder(r = 10.2, h = 12.3, $fn = 48);
    translate([0, 0, 26.1]) cylinder(r = 13.35, h = 12.5, $fn = 48);
    translate([0, 0, 38.6]) difference() { cylinder(r = 12.1, h = 4, $fn = 48); for (k = [0 : 17]) rotate([0, 0, 20 * k + 10]) translate([7.6, -1.2, -1]) cube([6, 2.4, 6]); }
    translate([0, 0, 42.6]) cylinder(r = 11.35, h = 3.4, $fn = 48);
  }
  translate([0, 0, -1]) cylinder(r = 8.94, h = 15.8, $fn = 48);
  translate([0, 0, 13]) cylinder(r = 9.33, h = 13.1, $fn = 48);
  translate([0, 0, 25]) cylinder(r = 7.1, h = 22, $fn = 48);
}
// (15: a push-in elbow for tubes d 15: its nut and body along y from its corner at the origin out to -51, the other port
// down along -z, a stub of tube in it, 40.5)
PELBOW = [[0, 0], [5.37, -1.73], [6.43, -2.53], [9.29, -5.55], [10.19, -9.59], [10.43, -11.73], [10.54, -24.9], [13.92, -24.9], [14.93, -25.9], [15.0, -27.9], [14.72, -27.92], [14.83, -40.23], [14.2, -41.23], [11.27, -45.96], [11.08, -50.98], [7.33, -50.98], [7.39, -21.89], [5.39, -21.89], [5.0, -5.84], [4.53, -5.84], [4.53, -5.38], [0, -5.38]];
module push_in_elbow() color([255, 255, 255] / 255) {
  rotate([90, 0, 0]) rotate_extrude($fn = 48) polygon([for (p = PELBOW) [p[0], -p[1]]]);
  translate([-1.8, -10.53, -40.45]) { difference() { cylinder(r = 7.5, h = 27, $fn = 32); translate([0, 0, -1]) cylinder(r = 5.5, h = 29, $fn = 32); } translate([0, 0, 25.5]) cylinder(r = 8.6, h = 15, $fn = 32); }
}

// (9: a 2/2 solenoid valve for fluids: its body with two ports G 1/4 along +-y on their pads, the nut holding its coil
// (15 ribs), the coil, its plug's box and socket towards +x; on a round plate d 38 under it; z up its axis from the
// body's bottom)
VALVE_NUT = [for (k = [0 : 14]) each [for (a = [0, 12, 13, 23]) let(r = a == 0 || a == 12 ? 20 : 19) [r * cos(24 * k + a), r * sin(24 * k + a)]]];
module solenoid_valve() {
  color([0, 144, 159] / 255) {
    difference() {
      union() {
        cylinder(r = 19, h = 21, $fn = 64);
        translate([0, 0, 10.5]) rotate([90, 0, 0]) cylinder(r = 9.67, h = 38, center = true, $fn = 48);
      }
      for (s = [-1, 1]) translate([0, s * 8, 10.5]) rotate([s > 0 ? -90 : 90, 0, 0]) { cylinder(r = 5.12, h = 11.1, $fn = 32); translate([0, 0, -9]) cylinder(r = 3, h = 10, $fn = 24); }
    }
    translate([0, 0, 21]) cylinder(r = 17.49, h = 2, $fn = 64);
    translate([0, 0, 23]) linear_extrude(15.15) polygon(VALVE_NUT);
    translate([0, 0, 38.15]) cylinder(r1 = 19.23, r2 = 17.99, h = 1.85, $fn = 64);
    translate([0, 0, 40]) cylinder(r = 15.49, h = 44.75, $fn = 64);
    translate([0, 0, 84.75]) cylinder(r1 = 15.49, r2 = 14.99, h = 0.25, $fn = 64);
    // (its plug's box, 26 wide, 46 out from the axis, and the socket under it, d 22, its bore d 12)
    translate([7.5, -13, 57.5]) cube([38.5, 26, 27]);
    translate([35, 0, 34.5]) difference() { cylinder(r = 11, h = 23, $fn = 48); translate([0, 0, -1]) cylinder(r = 6, h = 18, $fn = 32); }
  }
  color([191, 191, 191] / 255) translate([0, 0, -1.5]) cylinder(r = 19, h = 1.5, $fn = 64);
}

// (16: a service unit, filter and regulator, its gauge, on its bracket: the bracket's plate behind it at y 0, its bottom at z 0, x its middle)
// service_unit_231: extruded along x from 257.2437 to 333.2437, its section at 329.4437; volume 91200.0, section 1200.0 x 76.000 = 91200.0
module service_unit_231() difference() {
  translate([257.2437, 0, 0]) rotate([90, 0, 90]) linear_extrude(76) polygon(wire([[641.2, 912.5517], [681.2, 912.5517], [681.2, 942.5517], [641.2, 942.5517]]), convexity = 4);
}
// service_unit_233: extruded along x from 257 to 321, its section at 317.8; volume 20560.0, section 321.2 x 64.000 = 20560.0
module service_unit_233() difference() {
  translate([257, 0, 0]) rotate([90, 0, 90]) linear_extrude(64) polygon(wire([[681.1, 942.5], [681.1, 814], [683.6, 814], [683.6, 942.5]]), convexity = 4);
}
// service_unit_247: extruded along x from 252.5 to 255.5, its section at 255.35; volume 339.4, section 113.1 x 3.000 = 339.4
module service_unit_247() difference() {
  translate([252.5, 0, 0]) rotate([90, 0, 90]) linear_extrude(3) polygon(wire([[665.08, 929.5], [657, 929.5], [657, 915.5], [665.08, 915.5]]), convexity = 4);
}
// service_unit_248: extruded along x from 252.5 to 255.5, its section at 255.35; volume 339.4, section 113.1 x 3.000 = 339.4
module service_unit_248() difference() {
  translate([252.5, 0, 0]) rotate([90, 0, 90]) linear_extrude(3) polygon(wire([[669.1644, 922.5025], [665.1244, 929.5], [653, 922.5], [657.04, 915.5025]]), convexity = 4);
}
// service_unit_249: extruded along x from 252.5 to 255.5, its section at 255.35; volume 339.4, section 113.1 x 3.000 = 339.4
module service_unit_249() difference() {
  translate([252.5, 0, 0]) rotate([90, 0, 90]) linear_extrude(3) polygon(wire([[665.0844, 915.5025], [669.1244, 922.5], [657, 929.5], [652.96, 922.5025]]), convexity = 4);
}
// service_unit_250: extruded along z from 871.9628 to 899.9628, its section at 898.5628; volume 8092.0, section 289.0 x 28.000 = 8092.0
module service_unit_250() difference() {
  translate([0, 0, 871.9628])  linear_extrude(28) polygon(wire([[330.7063, 668.8381], [313.7063, 668.8381], [313.7063, 651.8381], [330.7063, 651.8381]]), convexity = 4);
}
// service_unit_253: extruded along x from 313.7063 to 330.7063, its section at 329.8563; volume 782.0, section 46.0 x 17.000 = 782.0
module service_unit_253() difference() {
  translate([313.7063, 0, 0]) rotate([90, 0, 90]) linear_extrude(17) polygon(wire([[649.8381, 897.6628], [649.8381, 874.6628], [651.8381, 874.6628], [651.8381, 897.6628]]), convexity = 4);
}
// service_unit_258: extruded along x from 319.7063 to 324.7063, its section at 324.4563; volume 750.0, section 150.0 x 5.000 = 750.0
module service_unit_258() difference() {
  translate([319.7063, 0, 0]) rotate([90, 0, 90]) linear_extrude(5) polygon(wire([[631.8381, 893.5], [631.8381, 878.5], [641.8381, 878.5], [641.8381, 893.5]]), convexity = 4);
}
// service_unit_229: extruded along y from 611.706 to 631.706, its section at 630.706; volume 26104.5, section 1305.2 x 20.000 = 26104.5
module service_unit_229() difference() {
  translate([0, 611.706, 0]) rotate([-90, -90, 0]) linear_extrude(20) polygon(wire([[941.3015, 283.6942], [942, 289], [941.3015, 294.3058], [939.2535, 299.25], [935.9957, 303.4957], [931.75, 306.7535], [926.8058, 308.8015], [921.5, 309.5], [916.1942, 308.8015], [911.25, 306.7535], [907.0043, 303.4957], [903.7465, 299.25], [901.6985, 294.3058], [901, 289], [901.6985, 283.6942], [903.7465, 278.75], [907.0043, 274.5043], [911.25, 271.2465], [916.1942, 269.1985], [921.5, 268.5], [926.8058, 269.1985], [931.75, 271.2465], [935.9957, 274.5043], [939.2535, 278.75]]), convexity = 4);
}

module service_unit() {
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([0, 0, 0] / 255) service_unit_231();
  multmatrix([[0, -1, 0, 0.2], [1, 0, 0, -22.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([222, 222, 222] / 255) translate([0, 0, 802]) cylinder(r = 18.5, h = 110.5, $fn = 48);
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([188, 188, 188] / 255) service_unit_233();
  multmatrix([[0, -1, 0, 0], [1, 0, 0, -22.5], [0, 0, 1, -814], [0, 0, 0, 1]]) color([24, 37, 248] / 255) translate([0, 0, 942.5]) cylinder(r = 15.5, h = 48.5, $fn = 48);
  multmatrix([[0, 0, 1, -289], [0, -1, 0, -22.6], [1, 0, 0, 108.5], [0, 0, 0, 1]]) color([188, 188, 188] / 255) translate([0, 0, 255.5]) cylinder(r = 6.5, h = 1.5, $fn = 48);
  multmatrix([[0, -1, 0, -24.74], [0, 0, 1, -683.6], [-1, 0, 0, 120.5], [0, 0, 0, 1]]) color([243, 199, 194] / 255) translate([0, 0, 641.17]) cylinder(r = 2.75, h = 50, $fn = 48);
  multmatrix([[0, -1, 0, 25.26], [0, 0, 1, -683.6], [-1, 0, 0, 120.5], [0, 0, 0, 1]]) color([243, 199, 194] / 255) translate([0, 0, 641.17]) cylinder(r = 2.75, h = 50, $fn = 48);
  multmatrix([[0, -1, 0, -24.74], [0, 0, 1, -683.6], [-1, 0, 0, 120.5], [0, 0, 0, 1]]) color([255, 255, 255] / 255) translate([0, 0, 637.17]) cylinder(r = 3.5, h = 4, $fn = 48);
  multmatrix([[0, -1, 0, 25.26], [0, 0, 1, -683.6], [-1, 0, 0, 120.5], [0, 0, 0, 1]]) color([255, 255, 255] / 255) translate([0, 0, 637.17]) cylinder(r = 3.5, h = 4, $fn = 48);
  multmatrix([[0, -1, 0, 33.31], [1, 0, 0, -22.36], [0, 0, 1, -814], [0, 0, 0, 1]]) color([188, 188, 188] / 255) translate([0, 0, 863.46]) cylinder(r = 5.75, h = 1.5, $fn = 48);
  multmatrix([[0, -1, 0, 33.31], [1, 0, 0, -22.36], [0, 0, 1, -814], [0, 0, 0, 1]]) color([0, 0, 243] / 255) translate([0, 0, 861.16]) cylinder(r = 5.7, h = 1.5, $fn = 48);
  multmatrix([[0, -1, 0, 33.31], [1, 0, 0, -22.36], [0, 0, 1, -814], [0, 0, 0, 1]]) color([0, 0, 243] / 255) translate([0, 0, 862.56]) cylinder(r = 4.5, h = 1.5, $fn = 48);
  multmatrix([[0, 0, 1, -289], [0, -1, 0, -22.6], [1, 0, 0, 108.5], [0, 0, 0, 1]]) color([255, 237, 0] / 255) translate([0, 0, 245.5]) cylinder(r = 4.25, h = 7, $fn = 48);
  multmatrix([[0, 0, 1, -289], [0, -1, 0, -22.6], [1, 0, 0, 108.5], [0, 0, 0, 1]]) color([255, 237, 0] / 255) translate([0, 0, 240.5]) cylinder(r = 4.25, h = 1, $fn = 48);
  multmatrix([[0, 0, 1, -289], [0, -1, 0, -22.6], [1, 0, 0, 108.5], [0, 0, 0, 1]]) color([255, 237, 0] / 255) translate([0, 0, 241.5]) cylinder(r = 3, h = 5, $fn = 48);
  multmatrix([[0, 0, 1, -289], [0, -1, 0, -22.6], [1, 0, 0, 108.5], [0, 0, 0, 1]]) color([255, 237, 0] / 255) translate([0, 0, 237.5]) cylinder(r = 4, h = 3, $fn = 48);
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([255, 237, 0] / 255) service_unit_247();
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([255, 237, 0] / 255) service_unit_248();
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([255, 237, 0] / 255) service_unit_249();
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([0, 0, 0] / 255) service_unit_250();
  multmatrix([[0, -1, 0, 33.1063], [1, 0, 0, -22.4619], [0, 0, 1, -814], [0, 0, 0, 1]]) color([0, 0, 0] / 255) translate([0, 0, 899.9628]) cylinder(r = 7, h = 7, $fn = 48);
  multmatrix([[0, -1, 0, 33.1063], [0, 0, -1, -683.6], [1, 0, 0, 72.0628], [0, 0, 0, 1]]) color([0, 0, 0] / 255) translate([0, 0, -671.8381]) cylinder(r = 5, h = 4, $fn = 48);
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([0, 0, 0] / 255) service_unit_253();
  multmatrix([[0, -1, 0, 33.1063], [1, 0, 0, -22.4619], [0, 0, 1, -814], [0, 0, 0, 1]]) color([0, 0, 0] / 255) translate([0, 0, 864.9628]) cylinder(r = 6, h = 7, $fn = 48);
  multmatrix([[0, -1, 0, 33.1063], [0, 0, -1, -683.6], [1, 0, 0, 72.0628], [0, 0, 0, 1]]) color([194, 194, 194] / 255) translate([0, 0, -649.8381]) cylinder(r = 8.5, h = 3, $fn = 48);
  multmatrix([[0, -1, 0, 33.1063], [1, 0, 0, -22.4619], [0, 0, 1, -814], [0, 0, 0, 1]]) color([194, 194, 194] / 255) translate([0, 0, 906.9628]) cylinder(r = 8, h = 5.6, $fn = 48);
  multmatrix([[0, -1, 0, 33.1063], [0, 0, -1, -683.6], [1, 0, 0, 72.0628], [0, 0, 0, 1]]) color([243, 0, 0] / 255) translate([0, 0, -646.8381]) cylinder(r = 8, h = 5, $fn = 48);
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([243, 0, 0] / 255) service_unit_258();
  multmatrix([[0, -1, 0, 33.5], [1, 0, 0, -22.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([255, 255, 241] / 255) translate([0, 0, 841.5]) cylinder(r = 4, h = 20, $fn = 48);
  multmatrix([[0, -1, 0, 0], [0, 0, -1, -683.6], [1, 0, 0, 107.5], [0, 0, 0, 1]]) color([255, 255, 0] / 255) translate([0, 0, -643]) cylinder(r = 8, h = 12, $fn = 48);
  multmatrix([[1, 0, 0, -289], [0, 1, 0, -683.6], [0, 0, 1, -814], [0, 0, 0, 1]]) color([225, 225, 225] / 255) service_unit_229();
  multmatrix([[0, -1, 0, 0], [0, 0, 1, -683.6], [-1, 0, 0, 107.5], [0, 0, 0, 1]]) color([225, 225, 225] / 255) translate([0, 0, 608.706]) difference() { cylinder(r = 20.5, h = 3.1, $fn = 48); translate([0, 0, -1]) cylinder(r = 19.5, h = 5.1, $fn = 48); };
  multmatrix([[0, 0, -1, -42], [0, -1, 0, 0], [-1, 0, 0, 0], [0, 0, 0, 1]]) color([178, 178, 178] / 255) service_unit_259();
}
// (its bracket, sheet 2.5: a plate 50 x 84, a flange at its top and its bottom, 20 out, its outer edge sloping)
module service_unit_259() {
  translate([0, 0, -84]) cube([50, 2.5, 84]);
  for (z = [-84, -2.5]) translate([0, 0, z]) linear_extrude(2.5) polygon([[0, 2.5], [50, 2.5], [50, 12.48], [10, 22.5], [0, 22.5]]);
}

module tube(l) color([191, 191, 191] / 255) difference() { cylinder(r = 7.5, h = l, $fn = 32); translate([0, 0, -1]) cylinder(r = 5.5, h = l + 2, $fn = 32); }
module fitting(k, l) {
  if (k == 1) hand_valve();
  if (k == 2) push_in_tee();
  if (k == 3) color(white) elbow();
  if (k == 4) color(grey) fcv();
  if (k == 5) color([175, 175, 175] / 255) banjo(FCVS_Y, FCVS_Z, 13.5);
  if (k == 6) color(grey) banjo(LFIT_Y, LFIT_Z, 0);
  if (k == 7) color(grey) banjo(GRLA_Y, GRLA_Z, 13.2);
  if (k == 8 && l > 0) tube(l);
  if (k == 9) solenoid_valve();
  if (k == 10) port_seal();
  if (k == 11) seal_ring();
  if (k == 12) hex_cap();
  if (k == 13 && l > 0) hose(l);
  if (k == 14) inline_connector();
  if (k == 15) push_in_elbow();
  if (k == 16) service_unit();
}
for (i = [0 : 1 : len(Kinds) - 1]) {
  u = [UX[i], UY[i], UZ[i]] / norm([UX[i], UY[i], UZ[i]]);
  v = [VX[i], VY[i], VZ[i]] / norm([VX[i], VY[i], VZ[i]]);
  w = cross(u, v);
  multmatrix([[u[0], v[0], w[0], X[i]], [u[1], v[1], w[1], Y[i]], [u[2], v[2], w[2], Z[i]], [0, 0, 0, 1]]) fitting(Kinds[i], i < len(Lengths) ? Lengths[i] : 0);
}
