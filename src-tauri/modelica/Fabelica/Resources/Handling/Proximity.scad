// Fabelica.Handling.Proximity (mm): its face at frame_a, its axis along x, its body behind it. Look 1 (Cylinder) a
// cylindrical sensor 18 across; 2 (LaserOnPost) a laser sensor 4 across, 17 long, through the top of a post 12 across
// PostLength long, its axis 5 below the post's top and 12.9 behind the face, the post down along -z; where Clamp, the
// clamp that holds the post, ClampAt above the post's foot (a block 28 x 16 x 12 slit to its bore, an M4 screw across
// the slit), its slit towards -y, turned ClampTurn deg about the post from there, upside down where ClampFlip. The B1
// thesis's laser diffuse sensor set as measured (within 0.6 mm, its sensor's back and the clamp's chamfers left out).
Range = 100; part = "frame_a"; Look = 1; PostLength = 40; Clamp = false; ClampAt = 0; ClampTurn = 0; ClampFlip = false;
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
// (Look as the 3D view gives it, its literal's name, or its number)
L = is_num(Look) ? Look : Look == "LaserOnPost" ? 2 : 1;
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
  } else {
    color("silver") rotate([0, -90, 0]) cylinder(d = 18, h = 60, $fn = 32);
    color("dimgray") rotate([0, -90, 0]) cylinder(d = 14, h = 1, $fn = 32);
    color("orange") translate([-60, 0, 0]) rotate([0, -90, 0]) cylinder(d = 12, h = 12, $fn = 24);
  }
}
