// Fabelica.Handling.GuideRing (mm): a flat ring of sheet round a star wheel, from InnerRadius, where the
// workpieces touch it, Width out, Thickness thick, its underside Bottom above frame_a (its middle, on the
// wheel's axis; z up); Angle about z from frame_a's x (below 0 clockwise; 360 all round); cut straight along
// frame_a's x at Cut from the axis towards -y (0: not cut), open there towards a belt running past; the corners
// of its ends rounded by CornerRadius. Its look and the physics both (Physics: without what is only seen: the
// Pillars of PillarDiameter it stands on, down to frame_a).
InnerRadius = 172.5; Width = 30; Thickness = 2; Bottom = 20; Angle = 360; Cut = 0; CornerRadius = 4; Pillars = 4; PillarDiameter = 8; Physics = false; part = "frame_a";
R1 = InnerRadius; R2 = InnerRadius + max(Width, 0.2); A = max(min(abs(Angle), 360), 1); a0 = Angle < 0 ? -A : 0;
c = max(min(CornerRadius, Width / 2 - 0.1), 0);
module band() intersection() {
  difference() { circle(r = R2, $fn = 180); circle(r = R1, $fn = 180); }
  if (A < 360) polygon(concat([[0, 0]], [for (k = [0 : 90]) [(R2 + 1) * cos(a0 + A * k / 90), (R2 + 1) * sin(a0 + A * k / 90)]]));
  else square(2 * R2 + 2, center = true);
  if (Cut > 0) translate([-R2 - 1, -Cut]) square([2 * R2 + 2, 2 * R2 + 2]);
  else square(2 * R2 + 2, center = true);
}
// (a pillar under the ring's middle every so far round it, where it is)
function on(a) = let(p = [(R1 + R2) / 2 * cos(a), (R1 + R2) / 2 * sin(a)]) Cut <= 0 || p[1] > -Cut + PillarDiameter;
if (part == "frame_a") {
  color("silver") translate([0, 0, Bottom]) linear_extrude(height = max(Thickness, 0.1))
    if (c > 0) offset(r = c, $fn = 24) offset(delta = -c) band(); else band();
  if (!Physics && Pillars > 0) color("gray") for (k = [0 : Pillars - 1]) let(a = a0 + A * (k + 0.5) / Pillars) if (on(a))
    rotate([0, 0, a]) translate([(R1 + R2) / 2, 0, 0]) cylinder(d = PillarDiameter, h = max(Bottom, 0.1), $fn = 16);
}
