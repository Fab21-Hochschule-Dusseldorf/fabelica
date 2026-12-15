// Fabelica.Handling.Proximity (mm): its face at frame_a, its axis along x, its body behind it. Look 1 (Cylinder) a
// cylindrical sensor 18 across; 2 (LaserOnPost) a laser sensor 4 across, 17 long, through the top of a post 12 across
// PostLength long, its axis 5 below the post's top and 12.9 behind the face, the post down along -z; where Clamp, the
// clamp that holds the post, ClampAt above the post's foot (a block 28 x 16 x 12 slit to its bore, an M4 screw across
// the slit), its slit towards -y, turned ClampTurn deg about the post from there, upside down where ClampFlip. The B1
// thesis's laser diffuse sensor set as measured (within 0.6 mm, its sensor's back and the clamp's chamfers left out).
// 3 (Reflex) a diffuse reflective sensor in a housing 20 x 31.3 x 11, its window side at the face, an M12 plug at its
// back; where Bracket, the angle of sheet it sits on, its leg down: the B1 thesis's as measured.
Range = 100; part = "frame_a"; Look = 1; PostLength = 40; Clamp = false; ClampAt = 0; ClampTurn = 0; ClampFlip = false; Bracket = false;
// (the post's axis, behind the face; the sensor's axis 5 below its top)
PX = -12.872;
// (the post in its own frame: its axis along y from its foot, the sensor's bore 5 below its top along z, its top
// 10 a half towards +z, its edges there rounded r 1)
module post(L) difference() {
  rotate([-90, 0, 0]) cylinder(r = 6, h = L, $fn = 48);
  // (the head's back half off, from 10 below the top)
  translate([-7, L - 10, -7]) cube([14, 11, 7]);
  // (the bore for the sensor, d 4, across at 5 below the top)
  translate([0, L - 5, -1]) cylinder(d = 4, h = 8, $fn = 24);
}
// (the clamp in its own frame: x -10 to 18, y 0 to 16, z -6 to 6, the post's bore at x 10, y 8)
module clamp() difference() {
  hull() for (x = [-9, 17], z = [-5, 5]) translate([x, 0, z]) rotate([-90, 0, 0]) cylinder(r = 1, h = 16, $fn = 16);
  translate([10, 8, -7]) cylinder(r = 6, h = 14, $fn = 48);
  translate([-8.5, 7.25, -7]) cube([18.5, 1.5, 14]);
  // (the screw across the slit: its bore d 4.3, its head's d 8.3 deep 3, the nut's hex pocket 3 deep)
  translate([0, -1, 0]) rotate([-90, 0, 0]) cylinder(d = 4.3, h = 18, $fn = 24);
  translate([0, 13, 0]) rotate([-90, 0, 0]) cylinder(d = 8.314, h = 4, $fn = 32);
  translate([0, -1, 0]) rotate([-90, 0, 0]) cylinder(r = 5, h = 4, $fn = 6);
}
// (the reflex sensor in its own frame: its housing 20 x 31.3 x 11 from x 20, y 51.3, z 0, its edges chamfered,
// its outlines at its faces and its middle; its window side x 20, its plug's axis along -y at x 35, z 5.5)
REFLEX_EDGE = [[33.11, 51.48], [21.59, 51.48], [21.29, 51.55], [21.02, 51.72], [20.38, 52.36], [20.2, 52.68], [20.13, 53.04], [20.14, 80.69], [20.2, 81], [20.38, 81.32], [21.02, 81.96], [21.34, 82.14], [21.7, 82.21], [38.85, 82.2], [39.16, 82.14], [39.43, 82], [39.66, 81.77], [39.8, 81.5], [39.87, 81.14], [39.85, 58.13], [39.74, 57.83], [39.55, 57.58], [33.76, 51.79], [33.46, 51.58]];
REFLEX_BODY = [[30.5, 51.34], [21.52, 51.35], [21.18, 51.45], [20.89, 51.65], [20.27, 52.28], [20.07, 52.63], [20, 53.04], [20.02, 80.88], [20.12, 81.16], [20.27, 81.4], [20.89, 82.03], [21.13, 82.2], [21.64, 82.34], [23.2, 82.34], [23.36, 82.56], [23.52, 82.64], [27.9, 82.64], [27.9, 82.84], [28.55, 82.84], [28.55, 82.64], [28.75, 82.44], [28.75, 83.34], [29.3, 83.34], [29.3, 82.64], [31.9, 82.64], [31.9, 83.34], [32.45, 83.34], [32.45, 82.44], [32.65, 82.64], [32.65, 82.84], [32.95, 82.84], [32.95, 82.64], [33.15, 82.44], [33.15, 83.34], [33.7, 83.34], [33.7, 82.64], [36.3, 82.64], [36.3, 83.34], [36.85, 83.34], [36.85, 82.44], [37.05, 82.64], [37.05, 82.84], [37.25, 82.84], [37.25, 83.04], [37.6, 83.04], [37.6, 82.84], [37.7, 82.84], [37.7, 82.64], [38.07, 82.61], [38.3, 82.34], [39.03, 82.32], [39.51, 82.1], [39.83, 81.76], [39.99, 81.26], [40, 58.34], [39.47, 51], [30.52, 51]];
module reflex() {
  color([30, 30, 30] / 255) difference() {
    hull() {
      linear_extrude(0.01) polygon(REFLEX_EDGE);
      translate([0, 0, 1]) linear_extrude(9) polygon(REFLEX_BODY);
      translate([0, 0, 10.99]) linear_extrude(0.01) polygon(REFLEX_EDGE);
    }
    for (y = [54.14, 79.54]) translate([23, y, -1]) { cylinder(d = 2.5, h = 13, $fn = 20); cylinder(d = 3.05, h = 1.5, $fn = 20); translate([0, 0, 11.5]) cylinder(d = 3.05, h = 1.5, $fn = 20); }
  }
  // (its plug, M12, along -y: its thread, its knurl, a groove, its cone into the housing)
  color([150, 150, 150] / 255) translate([35, 51.4, 5.5]) rotate([90, 0, 0]) rotate_extrude($fn = 32) polygon([[0, 0], [4.45, 0], [4.1, 4.9], [2.9, 4.9], [2.9, 5.9], [4, 5.9], [4, 8.4], [3.4, 8.4], [3.4, 10.41], [0, 10.41]]);
  // (its two windows at its front, the emitter's and the receiver's)
  color([60, 120, 200] / 255) for (z = [2.88, 6.48]) translate([25.78, 82.5, z]) cube([1.64, 1.2, 1.64]);
}
// (its bracket, sheet 1.4: a plate 25 x 35.64 under the sensor, a leg 21.4 down beside its window side)
module bracket() color([191, 191, 191] / 255) multmatrix([[1, 0, 0, 18.01], [0, 0, -1, 49.34], [0, 1, 0, 10.99], [0, 0, 0, 1]]) {
  translate([0, 0, -35.64]) cube([25, 1.4, 35.64]);
  translate([0, 0, -35.64]) cube([1.4, 21.4, 35.64]);
}
// (Look as the 3D view gives it, its literal's name, or its number)
L = is_num(Look) ? Look : Look == "LaserOnPost" ? 2 : Look == "Reflex" ? 3 : 1;
if (part == "frame_a") {
  if (L == 2) {
    // (the sensor: its body white, its window at the face)
    color("white") translate([-20, 0, 0]) rotate([0, 90, 0]) cylinder(d = 4, h = 17, $fn = 24);
    color([176, 176, 176] / 255) translate([-3, 0, 0]) rotate([0, 90, 0]) cylinder(d = 2.6, h = 3, $fn = 24);
    // (the post: its y up, its z towards the face)
    color([191, 191, 191] / 255) multmatrix([[0, 0, 1, PX], [1, 0, 0, 0], [0, 1, 0, 5 - PostLength], [0, 0, 0, 1]]) post(PostLength);
    // (the clamp: its x across (+y), its y towards the face, its z down; its bore round the post)
    // (turned ClampTurn about the post from there, upside down where ClampFlip)
    if (Clamp) color([47, 47, 47] / 255) translate([PX, 0, 5 - PostLength + ClampAt + 6]) rotate([0, 0, ClampTurn]) multmatrix([[0, 1, 0, 0], [1, 0, 0, 0], [0, 0, -1, 0], [0, 0, 0, 1]]) rotate([ClampFlip ? 180 : 0, 0, 0]) translate([-10, -8, 0]) clamp();
  } else if (L == 3) {
    // (its window side's middle at the face, its axis out of that side, its top up)
    multmatrix([[-1, 0, 0, 20], [0, 1, 0, -66.95], [0, 0, -1, 5.5], [0, 0, 0, 1]]) { reflex(); if (Bracket) bracket(); }
  } else {
    color("silver") rotate([0, -90, 0]) cylinder(d = 18, h = 60, $fn = 32);
    color("dimgray") rotate([0, -90, 0]) cylinder(d = 14, h = 1, $fn = 32);
    color("orange") translate([-60, 0, 0]) rotate([0, -90, 0]) cylinder(d = 12, h = 12, $fn = 24);
  }
}
