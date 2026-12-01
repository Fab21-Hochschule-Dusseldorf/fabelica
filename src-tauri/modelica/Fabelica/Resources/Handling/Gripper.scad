// Fabelica.Handling.Gripper (mm): its body along x from frame_a (its flange), its jaws at jaw1.frame_a and jaw2.frame_a (out along +y and -y), their fingers beyond the body
Stroke = 10; Gap = 20; part = "frame_a";
o = Gap / 2 + Stroke + 10;
module jaw() {
  color("silver") translate([30, 0, -12]) cube([15, 12, 24]);
  color("dimgray") translate([45, 0, -10]) cube([45, 8, 20]);
}
if (part == "frame_a") {
  color("steelblue") translate([0, -o, -15]) cube([30, 2 * o, 30]);
  color("lightsteelblue") translate([30, -o, -15]) cube([15, 2 * o, 3]);
}
if (part == "jaw1.frame_a") jaw();
if (part == "jaw2.frame_a") mirror([0, 1, 0]) jaw();
