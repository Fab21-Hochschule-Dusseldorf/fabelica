// Fabelica.Handling.Bottle (mm): a bottle standing, its bottom's middle at the origin, z up: its glass and its content, the 3D view scaling the content up to as full as the bottle is
Diameter = 60; Height = 150; Volume = 250; part = "glass";
neck = Diameter * 0.4; body = Height * 0.68; shoulder = Height * 0.2;
if (part == "glass") color("lightcyan") union() {
  cylinder(d = Diameter, h = body, $fn = 48);
  translate([0, 0, body]) cylinder(d1 = Diameter, d2 = neck, h = shoulder, $fn = 48);
  translate([0, 0, body + shoulder]) cylinder(d = neck, h = Height - body - shoulder, $fn = 32);
}
// (full: up to the shoulder, a little inside the glass)
if (part == "content") color("deepskyblue") cylinder(d = Diameter - 4, h = body, $fn = 48);
