// Fabelica.Handling.MobileRobot (mm): its body round platform.frame_a on the floor, z up, on three
// omnidirectional wheels; its belt along x on top, DeckLength long, DeckWidth wide, its top DeckHeight
// above the floor
DeckLength = 400; DeckWidth = 300; DeckHeight = 400; part = "platform.frame_a";
R = max(DeckLength, DeckWidth) / 2 + 40;
clear = 30;
top = DeckHeight - 60;
if (part == "platform.frame_a") {
  // (its body, a disc from its clearance up to under its belt, a bumper round its foot)
  color([200, 205, 210] / 255) translate([0, 0, clear]) cylinder(r = R, h = top - clear, $fn = 64);
  color([60, 60, 60] / 255) translate([0, 0, clear]) difference() {
    cylinder(r = R + 6, h = 30, $fn = 64);
    translate([0, 0, -1]) cylinder(r = R - 1, h = 32, $fn = 64);
  }
  // (its three wheels, 120 deg apart, each turning about a radius)
  color([50, 50, 55] / 255) for (a = [30, 150, 270]) rotate([0, 0, a]) translate([R - 35, 0, 45]) rotate([0, 90, 0]) cylinder(r = 45, h = 30, center = true, $fn = 32);
  // (a light ring under its belt)
  color([37, 99, 235] / 255) translate([0, 0, top - 12]) difference() {
    cylinder(r = R + 1, h = 8, $fn = 64);
    translate([0, 0, -1]) cylinder(r = R - 4, h = 10, $fn = 64);
  }
  // (its belt conveyor: its side frames, the belt round its two rollers, its top at DeckHeight)
  color([170, 175, 180] / 255) for (s = [-1, 1]) translate([-DeckLength / 2, s * (DeckWidth / 2 + 5) - 5, top]) cube([DeckLength, 10, 57]);
  color([47, 47, 47] / 255) hull() for (x = [-DeckLength / 2 + 22, DeckLength / 2 - 22]) translate([x, 0, DeckHeight - 22]) rotate([90, 0, 0]) cylinder(r = 22, h = DeckWidth - 4, center = true, $fn = 32);
}
