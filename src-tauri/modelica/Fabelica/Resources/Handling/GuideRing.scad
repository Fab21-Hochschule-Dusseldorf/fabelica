// Fabelica.Handling.GuideRing (mm): a flat ring of sheet round a star wheel, from InnerRadius, where the
// workpieces touch it, Width out, Thickness thick, its underside Bottom above frame_a (its middle, on the
// wheel's axis; z up); cut straight along frame_a's x at Cut from its axis towards -y (0: all round), open
// there towards a belt running past, the corners of its ends rounded, tangent to the cut and to its edges,
// by InnerCornerRadii (its left end's (-x), its right end's) and OuterCornerRadius. Its look and the physics both (Physics: without what is only
// seen: the slots, SlotWidth wide on SlotRadius from SlotStarts[i] to SlotEnds[i] deg; the holes of
// HoleDiameter on HoleRadius at HoleAngles; the pillars of PillarDiameter under them, PillarHeight high (0: from
// frame_a), each a blind hole of HoleDiameter, 5 deep, at its top).
InnerRadius = 172.5; Width = 30; Thickness = 2; Bottom = 20; Cut = 0; InnerCornerRadii = [4, 4]; OuterCornerRadius = 8; SlotRadius = 0; SlotWidth = 5; SlotStarts = [0]; SlotEnds = [0]; HoleRadius = 0; HoleDiameter = 6; HoleAngles = [0]; Pillars = true; PillarDiameter = 8; PillarHeight = 0; Color = [192, 192, 192]; PillarColor = [128, 128, 128]; Physics = false; part = "frame_a";
R1 = InnerRadius; R2 = InnerRadius + max(Width, 0.2);
ril = max(min(InnerCornerRadii[0], Width / 2 - 0.05), 0.01); rir = max(min(InnerCornerRadii[1], Width / 2 - 0.05), 0.01); ro = max(min(OuterCornerRadius, Width / 2 - 0.05), 0.01);
function arc(c, r, a0, a1, n) = [for (k = [0 : n]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
function ang(p) = atan2(p[1], p[0]);
// (open towards +y, cut at y = Cut, mirrored below: a fillet's middle on the line Cut - r, its distance from
// the axis the edge's radius -+ r; side s +1 the right end, -1 the left)
function mid(s, r, R) = [s * sqrt(max(R * R - (Cut - r) * (Cut - r), 0)), Cut - r];
module open_up() {
  co = [mid(1, ro, R2 - ro), mid(-1, ro, R2 - ro)]; ci = [mid(1, rir, R1 + rir), mid(-1, ril, R1 + ril)];
  polygon(concat(arc([0, 0], R2, ang(co[1]), 360 + ang(co[0]), 720), arc(co[0], ro, ang(co[0]), 90, 24),
                 arc(ci[0], rir, 90, 180 + ang(ci[0]), 24), arc([0, 0], R1, 360 + ang(ci[0]), ang(ci[1]), 720),
                 arc(ci[1], ril, ang(ci[1]) - 180, 90, 24), arc(co[1], ro, 90, ang(co[1]), 24)));
}
module outline() {
  if (Cut > 0 && Cut < R1) mirror([0, 1, 0]) open_up();
  else difference() { circle(r = R2, $fn = 720); circle(r = R1, $fn = 720); }
}
module slot(a0, a1) {
  polygon(concat(arc([0, 0], SlotRadius + SlotWidth / 2, a0, a1, 64), arc([0, 0], SlotRadius - SlotWidth / 2, a1, a0, 64)));
  for (a = [a0, a1]) rotate([0, 0, a]) translate([SlotRadius, 0]) circle(d = SlotWidth, $fn = 48);
}
if (part == "frame_a") {
  color(Color / 255) translate([0, 0, Bottom]) linear_extrude(height = max(Thickness, 0.1)) difference() {
    outline();
    if (!Physics) {
      if (SlotRadius > 0) for (i = [0 : len(SlotStarts) - 1]) if (i < len(SlotEnds) && SlotEnds[i] != SlotStarts[i]) slot(min(SlotStarts[i], SlotEnds[i]), max(SlotStarts[i], SlotEnds[i]));
      if (HoleRadius > 0) for (a = HoleAngles) rotate([0, 0, a]) translate([HoleRadius, 0]) circle(d = HoleDiameter, $fn = 48);
    }
  }
  if (!Physics && Pillars && HoleRadius > 0) color(PillarColor / 255) for (a = HoleAngles) let(h = PillarHeight > 0 ? PillarHeight : Bottom) if (h > 0)
    rotate([0, 0, a]) translate([HoleRadius, 0, Bottom - h]) difference() {
      cylinder(d = PillarDiameter, h = h, $fn = 96);
      translate([0, 0, h - min(5, h / 2)]) cylinder(d = HoleDiameter, h = 6, $fn = 96);
    }
}
