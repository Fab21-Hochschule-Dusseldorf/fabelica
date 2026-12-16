// Fabelica.Handling.Rfid (mm): a read/write head, its face at frame_a, x towards the workpieces. Look Box: a box 24 x 40 x
// 40 behind its face; Look M18: a cylindrical head M18 x 1, 63.5 long behind its face (its face d 16.3, its thread d 18,
// two hex nuts 24 across their flats on it, its plug M8 at its back), the B1 thesis's as measured.
Range = 40; Look = 1; part = "frame_a";
L = is_num(Look) ? Look : Look == "M18" ? 2 : 1;
function arc_open(c, r, a0, a1) = let(n = max(2, ceil(abs(a1 - a0) / 6))) [for (k = [0 : n - 1]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
function wire(w) = [for (s = w) for (p = len(s) == 2 ? [s] : arc_open([s[0], s[1]], s[2], s[3], s[4])) p];
// (its half section, radius and depth behind its face)
M18 = [[0, 0.025], [8.15, 0.025], [8.15, 0.125, 0.1, -90, 0], [8.25, 10.025], [8.4804, 10.025], [9, 10.325], [9, 41.725],
       [8.4804, 42.025], [8.2, 42.025], [8.2, 50.025], [8.1, 50.025], [8.1, 50.125], [7.7, 50.525], [6.275, 50.525],
       [6.275, 51.525, 1, 270, 180], [5.275, 55.525], [5.4804, 55.525], [6, 55.825], [6, 63.225], [5.4804, 63.525], [0, 63.525]];
if (part == "frame_a") {
  if (L == 2) color([176, 176, 176] / 255) {
    difference() {
      rotate([0, -90, 0]) rotate_extrude($fn = 48) polygon(wire(M18));
      // (its plug's socket, d 8.5, 8 deep)
      translate([-63.6, 0, 0]) rotate([0, 90, 0]) cylinder(r = 4.25, h = 8.01, $fn = 32);
    }
    // (its plug's four pins)
    for (y = [-1.77, 1.77], z = [-1.77, 1.77]) translate([-63.525, y, z]) rotate([0, 90, 0]) cylinder(r = 0.5, h = 8, $fn = 8);
    for (x = [15.025, 25.025]) translate([-x - 4, 0, 0]) rotate([0, 90, 0]) linear_extrude(4) rotate([0, 0, 30]) circle(r = 12 / cos(30), $fn = 6);
  } else {
    color("dimgray") translate([-25, -20, -20]) cube([24, 40, 40]);
    color("orange") translate([-1, -16, -16]) cube([1, 32, 32]);
  }
}
