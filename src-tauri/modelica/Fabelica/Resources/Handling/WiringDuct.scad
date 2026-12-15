// Fabelica.Handling.WiringDuct (mm): a slotted wiring duct, its look alone: Length along frame_a's x from frame_a, its
// base's underside on frame_a's xy plane, its middle on the x axis, open upwards (z). Size 1 or 2,
// Fabelica.Handling.WiringDuctSize's 40 x 40 and 40 x 60: 40 wide, 36.2 and 56 high, 40 and 60 with its lid; its
// fingers 6.5 to 7.5 wide every 12.5 mm, their heads 10.5 long (each 100 mm alike), slots in its base every 25 mm; its lid on it where Lid.
// No workpiece meets it. Colours Color, LidColor (0 to 255).
// Many at once (Kinds given): piece i, Kinds[i] 1 a 40 x 40, 2 a 40 x 60, 3 a lid, from From[i] to To[i] along
// (UX[i], UY[i], UZ[i]) from (X[i], Y[i], Z[i]) in frame_a, its open side (a lid's top) towards (VX[i], VY[i], VZ[i]);
// a duct's fingers and slots where a whole one's are from that point (a duct cut to length keeps them).
// Measured from the B1 thesis's ducts and lids: within 0.02 mm, but at the 40 x 40's heads' feet (a fillet r 0.5 left out: 0.2).
Size = 1; Length = 500; Lid = true; Color = [191, 191, 191]; LidColor = [191, 191, 191];
Kinds = []; X = []; Y = []; Z = []; UX = []; UY = []; UZ = []; VX = []; VY = []; VZ = []; From = []; To = [];
// (sections in a duct's own frame: x across, y up from its base's underside, z along; a line's start [x, y], an arc's
// [cx, cy, r, from, to] (deg))
function arc_open(c, r, a0, a1) = let(n = max(2, ceil(abs(a1 - a0) / 20))) [for (k = [0 : n - 1]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
function wire(w) = [for (s = w) for (p = len(s) == 2 ? [s] : arc_open([s[0], s[1]], s[2], s[3], s[4])) p];
SECTIONS = [
  [[-18, 2], [18, 2], [18.423, 23.566], [11.2, 25.502], [11.2, 30.764], [14.838, 31.405], [9.493, 35.415, 0.8, -119.9936, -299.9936], [9.893, 36.108], [17.691, 30.902, 0.609, 60.0685, -80.0738], [17.796, 30.302], [12.8, 29.421], [12.8, 26.729], [20, 24.8], [20, 0], [-20, 0], [-20, 24.8], [-12.8, 26.729], [-12.8, 29.421], [-17.691, 30.902, 0.609, -99.9262, -240.0685], [-17.995, 31.43], [-9.493, 35.415, 0.8, 119.9936, -60.0064], [-9.093, 34.722], [-14.838, 31.405], [-11.2, 30.764], [-11.2, 25.502], [-18.423, 23.566]],
  [[20, 0], [-20, 0], [-20, 44.8], [-12.8, 46.729], [-12.8, 49.421], [-17.302, 51.228, 0.998, -99.9814, -245.0004], [-17.724, 52.133], [-9.296, 55.07, 0.9, 114.9707, -65.0293], [-8.916, 54.254], [-14.659, 51.576], [-11, 50.931], [-11, 45.348], [-18.317, 43.387], [-17.6, 2.4], [17.6, 2.4], [18.317, 43.387], [11, 45.348], [11, 50.931], [14.659, 51.576], [9.296, 55.07, 0.9, -114.9707, -294.9707], [9.676, 55.886], [17.302, 51.228, 0.998, 65.0004, -80.0186], [17.475, 50.245], [12.8, 49.421], [12.8, 46.729], [20, 44.8]]
];
// (the lid: its underside at y 0, its top at 1.5; on a 40 x 40 at 38.5, on a 40 x 60 at 58.5)
LID = [[19.8, -9.407], [16.5, -10.293, 0.3, 99.9969, 244.9716], [16.373, -10.565], [19.2, -12.545, 0.6, 64.9311, -115.0284], [18.946, -13.089], [16.5, -10.293, 1.5, -114.9938, -260.0164], [16.24, -8.816], [18.6, -8.4], [18.6, 0], [-18.6, 0], [-18.6, -8.4], [-16.5, -10.293, 1.5, 80.0164, -65.0062], [-15.866, -11.653], [-19.2, -12.545, 0.6, -64.9716, -244.9311], [-19.454, -12.002], [-16.5, -10.293, 0.3, -64.9716, 80.0031], [-16.448, -9.998], [-19.8, -9.407], [-19.8, 1.5], [19.8, 1.5]];
LID_AT = [38.5, 58.5];
BASE = [2, 2.4];
// (its fingers in each 100 mm up to SPLIT: the 40 x 40's as measured, the 40 x 60's every 12.5, 6.5 wide; above it
// their heads with the lips, 10.5 long every 12.5; its base's slots in each 50 mm: their middles, half their straight
// length, their radius)
FINGERS = [[[3, 10.5], [15.5, 23], [28, 35.5], [40.5, 47], [52, 59.5], [65.5, 73], [78, 84.5], [90.5, 97]],
           [for (k = [0 : 7]) [3 + 12.5 * k, 9.5 + 12.5 * k]]];
HEADS = [for (k = [0 : 7]) [1 + 12.5 * k, 11.5 + 12.5 * k]];
SPLIT = [28.5, 48.4];
SLOTS = [[12.5, 1.75, 2.25], [37.5, 3.75, 3.25]];
module duct(s, a, b) {
  t = BASE[s - 1];
  translate([0, t, 0]) rotate([90, 0, 0]) linear_extrude(t) difference() {
    translate([-20, a]) square([40, b - a]);
    for (k = [floor(a / 50) : ceil(b / 50)], q = SLOTS) hull() for (d = [-q[1], q[1]]) translate([0, 50 * k + q[0] + d]) circle(r = q[2], $fn = 24);
  }
  for (k = [floor(a / 100) : ceil(b / 100)], j = [0, 1], f = j == 0 ? FINGERS[s - 1] : HEADS) {
    lo = max(a, 100 * k + f[0]);
    hi = min(b, 100 * k + f[1]);
    if (hi > lo) translate([0, 0, lo]) linear_extrude(hi - lo) intersection() {
      polygon(wire(SECTIONS[s - 1]));
      translate([-25, j == 0 ? t : SPLIT[s - 1]]) square([50, j == 0 ? SPLIT[s - 1] - t : 30]);
    }
  }
}
module lid(a, b) translate([0, 0, a]) linear_extrude(b - a) polygon(wire(LID));
if (len(Kinds) == 0) multmatrix([[0, 0, 1, 0], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 1]]) {
  // (Size as the 3D view gives it, its literal's name, or its number)
  s = Size == 2 || Size == "W40x60" ? 2 : 1;
  color(Color / 255) duct(s, 0, Length);
  if (Lid) color(LidColor / 255) translate([0, LID_AT[s - 1], 0]) lid(0, Length);
}
for (i = [0 : 1 : len(Kinds) - 1]) {
  u = [UX[i], UY[i], UZ[i]] / norm([UX[i], UY[i], UZ[i]]);
  v = [VX[i], VY[i], VZ[i]] / norm([VX[i], VY[i], VZ[i]]);
  w = cross(v, u);
  multmatrix([[w[0], v[0], u[0], X[i]], [w[1], v[1], u[1], Y[i]], [w[2], v[2], u[2], Z[i]], [0, 0, 0, 1]])
    if (Kinds[i] == 3) color(LidColor / 255) lid(From[i], To[i]);
    else color(Color / 255) duct(Kinds[i] == 2 ? 2 : 1, From[i], To[i]);
}
