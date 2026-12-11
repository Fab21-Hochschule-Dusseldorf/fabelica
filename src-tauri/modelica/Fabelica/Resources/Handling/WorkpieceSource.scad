// Fabelica.Handling.WorkpieceSource (mm): a magazine whose workpieces drop out at frame_a, its bottom there
Size = 50; Mass = 0.2; Period = 2; w = 4;
// (four walls around the cube's place, open below, from a cube's height above frame_a)
color("darkorange") translate([0, 0, 1.2*Size]) difference() {
  translate([-Size/2 - w, -Size/2 - w, 0]) cube([Size + 2*w, Size + 2*w, 3*Size]);
  translate([-Size/2 - 1, -Size/2 - 1, -1]) cube([Size + 2, Size + 2, 3*Size + 2]);
}
