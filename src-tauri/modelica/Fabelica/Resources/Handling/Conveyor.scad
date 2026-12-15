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
// (the screws: BOLTS's hexagon socket screws ISO 4762 and ISO 10642, d 32 round)

// ---- BOLTS's part ----
/*
 * BOLTS - Open Library of Technical Specifications
 * Copyright (C) 2013 Johannes Reinhardt <jreinhardt@ist-dein-freund.de>
 *
 * This library is free software; you can redistribute it and/or
 * modify it under the terms of the GNU Lesser General Public
 * License as published by the Free Software Foundation; either
 * version 2.1 of the License, or any later version.
 *
 * This library is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * Lesser General Public License for more details.
 *
 * You should have received a copy of the GNU Lesser General Public
 * License along with this library; if not, write to the Free Software
 * Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301  USA
 */
// BOLTS' hexagon socket screws for the Conveyor's look, from https://github.com/boltsparts/BOLTS
// (its archive, boltsparts/BOLTS_archive): hex_socket1 and hex_socket2 of openscad/hex_socket/hex_socket.scad, the
// modules they use of backends/openscad/common.scad, BOLTS_THREAD_COLOR of backends/openscad/conf.scad, the tables of
// the classes hexsocketcountersunk and hexsocketheadcap of data/hex_socket.blt (None as "None", as BOLTS's OpenSCAD
// backend writes it). Changed for Fabelica (2026-12-15): in hex_socket2 the debug modifier # off its threaded shaft,
// and its check of h, a variable it does not have, left out; iso4762 and iso10642 added, which call them by a
// table's key as BOLTS's own parts do. A screw's thread along +z. (Until the end of BOLTS's part: LGPL 2.1+, the rest of the file fabelica's.)

BOLTS_THREAD_COLOR = [0,1,0];

module BOLTS_error(msg){
	echo(str("BOLTS Error: ",msg));
}

module BOLTS_check_dimension_defined(dim, descr){
	if(dim == "None"){
		BOLTS_error(str("Dimension unspecified",descr));
	}
}

module BOLTS_check_dimension_positive(dim, message){
	if(dim < 0){
		BOLTS_error(message);
	}
}

module BOLTS_thread_external(d1,l){
	color(BOLTS_THREAD_COLOR)
		cylinder(r=0.5*d1,h= l);
}

module BOLTS_hex_socket_neg(t,s){
	a = s/tan(60);
	//The fudging here is to avoid coincident faces when subtracting from a
	//body (see e.g. hex_socket)
	translate([0,0,t/2-0.01]) union(){
		rotate([0,0, 30]) cube([a,s,t+0.01],true);
		rotate([0,0,150]) cube([a,s,t+0.01],true);
		rotate([0,0,270]) cube([a,s,t+0.01],true);
	}
}

module hex_socket1(d1,d2,b1,b2,b3,k_max,s,t,L,h_max,l){
	b = (l <= L) ? l - k_max - h_max :
		l < 125 ? b1 :
		l < 200 ? b2 :
		b3;
	h = l - k_max - b;

	//TODO: These checks are not very careful
	BOLTS_check_dimension_defined(b,"threaded shaft length b");
	BOLTS_check_dimension_defined(t,"socket depth t");
	BOLTS_check_dimension_defined(h_max,"unthreaded shaft length h_max");

	difference(){
		union(){
			//Head
			cylinder(r1=d2/2,r2=d1/2,h = k_max);
			//unthreaded shaft
			cylinder(r=d1/2,h=k_max+h);
			//threaded shaft
			translate([0,0,k_max+h]) BOLTS_thread_external(d1,b);
		}
		BOLTS_hex_socket_neg(t,s);
	}
}

module hex_socket2(d1,d2,b,k,s,t_min,L,l){
	h_unthreaded = (l<= L) ? 0 : l - b;
	h_threaded = (l<= L) ? l : b;

	difference(){
		union(){
			//Head
			translate([0,0,-k]) cylinder(r=d2/2,h = k);
			//unthreaded shaft
			cylinder(r=d1/2,h=h_unthreaded);
			//threaded shaft
			translate([0,0,h_unthreaded]) BOLTS_thread_external(d1,h_threaded);
		}
		translate([0,0,-k]) BOLTS_hex_socket_neg(t_min,s);
	}
}

// hexsocketcountersunk (ISO 10642, DIN 7991): [d1, d2, b1, b2, b3, k_max, s, t, alpha, L, h_max]
HEXSOCKETCOUNTERSUNK = [
	["M2",   [2,    4,   "None", "None", "None", 1.2,  1.25, "None", 90,     12,     "None"]],
	["M2.5", [2.5,  5,   "None", "None", "None", 1.5,  1.5,  "None", 90,     16,     "None"]],
	["M3",   [3,    6,   12,     "None", "None", 1.7,  2,    1.2,    90,     30,     3.2]],
	["M4",   [4,    8,   14,     "None", "None", 2.3,  2.5,  1.8,    90,     30,     4.4]],
	["M5",   [5,    10,  16,     "None", "None", 2.8,  3,    2.3,    90,     35,     5.2]],
	["M6",   [6,    12,  18,     24,     "None", 3.3,  4,    2.5,    90,     40,     6.3]],
	["M8",   [8,    16,  22,     28,     "None", 4.4,  5,    3.5,    90,     45,     8.2]],
	["M10",  [10,   20,  26,     32,     45,     5.5,  6,    4.4,    90,     55,     10]],
	["M12",  [12,   24,  30,     36,     49,     6.5,  8,    4.6,    90,     60,     11.8]],
	["M14",  [14,   27,  34,     40,     "None", 7,    10,   4.8,    90,     65,     13]],
	["M16",  [16,   30,  38,     44,     57,     7.5,  10,   5.3,    90,     70,     13.5]],
	["M18",  [18,   33,  43,     "None", "None", 8,    12,   "None", 90,     60,     "None"]],
	["M20",  [20,   36,  46,     52,     65,     8.5,  12,   5.9,    90,     90,     16]],
	["M22",  [22,   36,  "None", "None", "None", 13.1, 14,   "None", "None", "None", "None"]],
	["M24",  [24,   39,  54,     60,     "None", 14,   14,   10.3,   60,     90,     23]]];

// hexsocketheadcap (ISO 4762, DIN 912): [d1, d2, b, k, s, t_min, L]
HEXSOCKETHEADCAP = [
	["M1.4", [1.4, 2.6, "None", 1.4, 1.25, "None", 12]],
	["M1.6", [1.6, 3,   15,     1.6, 1.5,  0.7,    16]],
	["M1.8", [1.8, 3.4, "None", 1.8, 1.5,  "None", 16]],
	["M2",   [2,   3.8, 16,     2,   1.5,  1,      20]],
	["M2.5", [2.5, 4.5, 17,     2.5, 2,    1.1,    25]],
	["M3",   [3,   5.5, 18,     3,   2.5,  1.3,    20]],
	["M4",   [4,   7,   20,     4,   3,    2,      25]],
	["M5",   [5,   8.5, 22,     5,   4,    2.5,    25]],
	["M6",   [6,   10,  24,     6,   5,    3,      30]],
	["M8",   [8,   13,  28,     8,   6,    4,      35]],
	["M10",  [10,  16,  32,     10,  8,    5,      40]],
	["M12",  [12,  18,  36,     12,  10,   6,      50]],
	["M14",  [14,  21,  40,     14,  12,   7,      55]],
	["M16",  [16,  24,  44,     16,  14,   8,      60]],
	["M18",  [18,  27,  48,     18,  14,   9,      65]],
	["M20",  [20,  30,  52,     20,  17,   10,     70]],
	["M22",  [22,  33,  56,     22,  17,   11,     75]],
	["M24",  [24,  36,  60,     24,  19,   12,     80]],
	["M27",  [27,  40,  66,     27,  19,   13.5,   90]],
	["M30",  [30,  45,  72,     30,  22,   15.5,   100]],
	["M33",  [33,  50,  78,     33,  24,   18,     100]],
	["M36",  [36,  54,  84,     36,  27,   19,     110]],
	["M42",  [42,  63,  96,     42,  32,   24,     130]]];

function bolts_row(table, key) = [for (r = table) if (r[0] == key) r[1]][0];

// A hexagon socket head cap screw ISO 4762 `key` (as "M4"), `l` long: its head on -z, its thread from 0 along +z.
module iso4762(key, l) {
	r = bolts_row(HEXSOCKETHEADCAP, key);
	hex_socket2(r[0], r[1], r[2], r[3], r[4], r[5], r[6], l);
}

// A hexagon socket countersunk head screw ISO 10642 `key`, `l` long: its head's top at 0, its thread along +z.
module iso10642(key, l) {
	r = bolts_row(HEXSOCKETCOUNTERSUNK, key);
	hex_socket1(r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[9], r[10], l);
}
// ---- end of BOLTS's part ----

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
    for (s = [-1, 1]) translate([-21, s * (Width / 2 + 5), -6]) rotate([s > 0 ? 90 : -90, 0, 0]) iso10642("M3", 16, $fn = 32);
    // (M4 x 10 through the plates' holes d 4 into the block; M3 x 5 through the holder's slot into the plate's hole d 3)
    for (s = [-1, 1], h = [[-20.5, 2], [-21, -21]]) translate([h[0], s * (Width / 2 + 5), h[1]]) rotate([s > 0 ? 90 : -90, 0, 0]) iso4762("M4", 10, $fn = 32);
    if (bracket) for (s = [-1, 1]) translate([-8, s * (Width / 2 + 6), -10]) rotate([s > 0 ? 90 : -90, 0, 0]) iso4762("M3", 5, $fn = 32);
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
    color(PartColor / 255) for (l = [-18.69, 2.1]) translate([l, 25, -10.7]) rotate([90, 0, 0]) iso4762("M8", 12, $fn = 32);
  }
}
