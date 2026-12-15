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
}
for (i = [0 : 1 : len(Kinds) - 1]) {
  u = [UX[i], UY[i], UZ[i]] / norm([UX[i], UY[i], UZ[i]]);
  v = [VX[i], VY[i], VZ[i]] / norm([VX[i], VY[i], VZ[i]]);
  w = cross(u, v);
  multmatrix([[u[0], v[0], w[0], X[i]], [u[1], v[1], w[1], Y[i]], [u[2], v[2], w[2], Z[i]], [0, 0, 0, 1]]) fitting(Kinds[i], i < len(Lengths) ? Lengths[i] : 0);
}
