// Fabelica.Handling.Conveyor (mm): its belt, BeltThickness thick, round rollers of RollerRadius at x = 0 and Length, the belt's top at
// Height above frame_a, frame_a on the floor; BeltClearance between the rollers and the belt (less than 0: the belt drawn into them). With a
// RollerDrop each end has a second roller that far below the first, RollerSetback in from it, the belt's lower run round them.
// Frame 1: two side profiles on legs beside the belt, its motor at the start. Frame 2: a slot profile 40 x 40 under the belt's upper run,
// its top 9.8 under the upper rollers' axes, at each end a unit drawn for rollers d 20 21 apart, the lower 3 in (two side plates 3 thick,
// a block between them at the profile's end, a countersunk screw through each plate into it and two socket head screws M4); a holder
// over the belt's end at its start where BracketStart, at its end where BracketEnd, an M3 through it into each plate; its drive at DriveAt along x (a gearbox under the profile on a plate at its side, its motor beside it,
// on the side +y and towards the start for DriveSide 1, turned half round for -1; its motor and flange MotorOffset from their place, along x
// and up). Colours (0 to 255): BeltColor, ProfileColor (the
// profiles), PartColor (rollers, plates, blocks, screws), DriveColor, BracketColor.
Length = 1000; Width = 100; Height = 300; RollerRadius = 20; BeltThickness = 1; BeltClearance = 0; RollerDrop = 0; RollerSetback = 0;
Frame = 1; DriveAt = 0; DriveSide = 1; MotorOffset = [0, 0]; BracketStart = false; BracketEnd = false;
BeltColor = [38, 38, 38]; ProfileColor = [192, 192, 192]; PartColor = [105, 105, 105]; DriveColor = [70, 130, 180]; BracketColor = [203, 203, 203];
r = RollerRadius; t = BeltThickness; c = BeltClearance; zr = Height - t - c - r;
rollers = RollerDrop > 0 ? [[0, zr], [Length, zr], [RollerSetback, zr - RollerDrop], [Length - RollerSetback, zr - RollerDrop]] : [[0, zr], [Length, zr]];
function arc(c, r, a0, a1, n = 12) = [for (k = [0 : n]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
// (the belt round the rollers: in x and z, Width across y)
module belt() color(BeltColor / 255) translate([0, Width / 2, 0]) rotate([90, 0, 0]) linear_extrude(Width) difference() {
  hull() for (p = rollers) translate(p) circle(r = r + c + t, $fn = 96);
  hull() for (p = rollers) translate(p) circle(r = max(r + c, 0.01), $fn = 96);
}
belt();

// Frame 1's parts
module profile2d() difference() { square([30, 50], center = true); translate([11, 0]) square([6, 6], center = true); }
module side(y) translate([0, y, zr]) rotate([90, 0, 90]) linear_extrude(Length) profile2d();
module leg(x, y) translate([x - 15, y - 15, 0]) cube([30, 30, zr - 25]);
if (Frame == 1) {
  color(ProfileColor / 255) { side(-Width/2 - 15); side(Width/2 + 15); for (x = [15, Length - 15], y = [-Width/2 - 15, Width/2 + 15]) leg(x, y); }
  color(PartColor / 255) for (p = rollers) translate([p[0], Width/2, p[1]]) rotate([90, 0, 0]) cylinder(r = r, h = Width, $fn = 40);
  // (its motor at the start, beside the belt)
  color(DriveColor / 255) translate([0, -Width/2 - 30, zr]) rotate([90, 0, 0]) cylinder(d = 50, h = 90, $fn = 32);
}


// Frame 2's parts
// The slot profile 40 x 40 (slots 8): a quarter's outline from (7.75, 0) to (0, 7.75), turned four times; a bore d 6.8.
quarter = concat([[7.75, 0]], arc([11.75, 2.193], 4, 180, 143.36, 6), arc([28.6, -10.34], 25, 143.36, 126.37, 8),
  arc([14.416, 8.916], 1.084, 126.37, 0, 6), arc([16.5, 5], 1, 180, 270, 4), arc([18.5, 5.5], 1.5, 270, 360, 4),
  arc([16, 16], 4, 0, 90, 8), arc([5.5, 18.5], 1.5, 90, 180, 4), arc([5, 16.5], 1, 180, 270, 4),
  arc([8.916, 14.416], 1.084, 90, -36.37, 6), arc([-10.34, 28.6], 25, -36.37, -53.36, 8), arc([2.193, 11.75], 4, -53.36, -90, 6));
module profile40() difference() {
  polygon([for (k = [0 : 3]) for (p = quarter) [p[0] * cos(90 * k) - p[1] * sin(90 * k), p[0] * sin(90 * k) + p[1] * cos(90 * k)]]);
  circle(r = 3.4, $fn = 48);
}
// An end unit in its own frame: e out from the conveyor along x, w up from the upper roller's axis, across y.
module plate2d() difference() {
  polygon(concat([[-28, -33]], arc([2, -23], 10, -90, 0, 8), [[12, -15]], arc([2, -13], 2, 270, 180, 4), arc([2, -9], 2, 180, 90, 4),
    [[12, -7], [12, 7], [-28, 7]]));
  for (h = [[0, 0, 4], [-3, -21, 4], [-20.5, 2, 2], [-21, -21, 2], [-8, -10, 1.5], [-21, -6, 2.5]]) translate([h[0], h[1]]) circle(r = h[2], $fn = 32);
}
// (a countersunk M3 x 16, its head d 6 in the plate's outer face, a hexagon socket of 2)
module screw() difference() {
  union() { cylinder(d = 3, h = 16, $fn = 24); cylinder(d1 = 6, d2 = 3, h = 1.5, $fn = 32); }
  translate([0, 0, -0.01]) cylinder(d = 2 / cos(30), h = 1.5, $fn = 6);
}
// (a hexagon socket head cap screw ISO 4762 of thread M`m`, `l` long: its head on -z, its shank along +z from 0; d, the
// head's d and height, the socket's width and depth: the standard's, as BOLTS has them (its data LGPL 2.1+))
ISO4762 = [[3, 5.5, 3, 2.5, 1.3], [4, 7, 4, 3, 2], [5, 8.5, 5, 4, 2.5], [6, 10, 6, 5, 3], [8, 13, 8, 6, 4]];
module socket_screw(m, l) {
  q = [for (r = ISO4762) if (r[0] == m) r][0];
  difference() {
    union() { translate([0, 0, -q[2]]) cylinder(d = q[1], h = q[2], $fn = 32); cylinder(d = q[0], h = l, $fn = 24); }
    translate([0, 0, -q[2] - 0.01]) cylinder(d = q[3] / cos(30), h = q[4] + 0.01, $fn = 6);
  }
}
// (the holder over the belt's end: two legs 1 thick outside the plates, a bridge 1 thick over them, bent r 1 inside)
module leg2d() difference() {
  polygon(concat(arc([2, 2], 2, 270, 180, 4), arc([2, 23.8], 2, 180, 90, 4), [[16, 25.8]], arc([16, 27.8], 2, 270, 360, 4), [[18, 28.6], [25, 28.6]],
    arc([23, 10.828], 2, 0, -45, 4), arc([14.172, 2], 2, -45, -90, 4)));
  hull() for (z = [8.26, 11.0]) translate([5.91, z]) circle(r = 2.25, $fn = 24);
}
module bracket() {
  b = Width / 2 + 5;
  translate([-13, 0, -18.8]) {
    for (s = [-1, 1]) translate([0, s * (b + 0.5) + 0.5, 0]) rotate([90, 0, 0]) linear_extrude(1) leg2d();
    translate([18, 0, 0]) rotate([90, 0, 90]) linear_extrude(7) union() {
      translate([-(b - 1), 29.6]) square([2 * (b - 1), 1]);
      for (s = [-1, 1]) translate([s * (b - 1), 28.6]) intersection() {
        difference() { circle(r = 2, $fn = 32); circle(r = 1, $fn = 32); }
        translate([s > 0 ? 0 : -2, 0]) square(2);
      }
    }
  }
}
module end_unit(bracket) {
  color(PartColor / 255) {
    for (s = [-1, 1]) translate([0, s * (Width / 2 + 3.5), 0]) rotate([90, 0, 0]) linear_extrude(3, center = true) plate2d();
    translate([-28, -(Width / 2 + 2), -30.2]) cube([15, Width + 4, 40]);
    for (s = [-1, 1]) translate([-21, s * (Width / 2 + 5), -6]) rotate([s > 0 ? 90 : -90, 0, 0]) screw();
    // (M4 x 10 through the plates' holes d 4 into the block; M3 x 5 through the holder's slot into the plate's hole d 3)
    for (s = [-1, 1], h = [[-20.5, 2], [-21, -21]]) translate([h[0], s * (Width / 2 + 5), h[1]]) rotate([s > 0 ? 90 : -90, 0, 0]) socket_screw(4, 10);
    if (bracket) for (s = [-1, 1]) translate([-8, s * (Width / 2 + 6), -10]) rotate([s > 0 ? 90 : -90, 0, 0]) socket_screw(3, 5);
  }
  if (bracket) color(BracketColor / 255) bracket();
}
// The drive in its own frame: l along x from DriveAt, s across, w up from the upper rollers' axes.
module cyl_s(l, w, s0, s1, d) translate([l, s0, w]) rotate([-90, 0, 0]) cylinder(d = d, h = s1 - s0, $fn = 48);
module cyl_l(s, w, l0, l1, d) translate([l0, s, w]) rotate([0, 90, 0]) cylinder(d = d, h = l1 - l0, $fn = 48);
module drive() {
  translate([-45, -19.8, -83.2]) cube([90, 44.8, 53]);
  difference() {
    translate([-29, 20, -31.2]) cube([41.5, 5, 35]);
    for (l = [-18.69, 2.1]) cyl_s(l, -10.7, 19, 26, 8);
  }
  cyl_s(-0.21, -54.96, -32.88, -2.88, 5);
  translate([MotorOffset[0], 0, MotorOffset[1]]) {
    cyl_s(-0.97, -58.37, 20, 41, 19);
    cyl_s(-0.97, -58.37, 40, 57, 53);
    for (p = [[-10.51, -39.84], [19.99, -59.48], [-12.41, -75.79]]) cyl_s(p[0], p[1], 26, 41, 11);
    cyl_l(47, -80.95, -110.5, -24.5, 43);
    cyl_l(47, -81.3, -24.5, 11.5, 18);
    cyl_l(47, -81.44, 10.5, 23.5, 12);
  }
}
if (Frame == 2) {
  pz = zr + 9.8 - 20;
  color(ProfileColor / 255) translate([28, 0, pz]) rotate([90, 0, 90]) linear_extrude(max(Length - 56, 0.01)) profile40();
  // (the rollers: d 2 r, Width + 1 long, on stubs d 7 into the plates)
  color(PartColor / 255) for (p = rollers) translate([p[0], 0, p[1]]) rotate([90, 0, 0]) {
    cylinder(r = r, h = Width + 1, center = true, $fn = 64);
    cylinder(d = 7, h = Width + 10, center = true, $fn = 32);
  }
  translate([0, 0, zr]) mirror([1, 0, 0]) end_unit(BracketStart);
  translate([Length, 0, zr]) end_unit(BracketEnd);
  if (DriveAt > 0) translate([DriveAt, 0, zr]) rotate([0, 0, DriveSide < 0 ? 180 : 0]) {
    color(DriveColor / 255) drive();
    // (M8 x 12 through its plate's holes d 8 into the profile's slot)
    color(PartColor / 255) for (l = [-18.69, 2.1]) translate([l, 25, -10.7]) rotate([90, 0, 0]) socket_screw(8, 12);
  }
}
