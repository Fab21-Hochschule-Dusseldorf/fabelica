// Fabelica.Handling.LeadIn (mm): a nose at a belt's side, its tip at frame_a, pointing along x: its base Length
// long across y, Reach behind the tip, a block Back thick behind that; its sides straight from the block to
// Shoulder before the base, from there its flanks to the tip, arcs of FlankRadius hollow towards the work-
// pieces (0: straight), the tip rounded by TipRadius, where a flank meets its side by BaseRadius. A nose at each
// FingerBottoms[i] to FingerTops[i] above frame_a, the block from BlockBottom to BlockTop. Its look and the physics
// both.
Length = 40; Reach = 25; Back = 6; TipRadius = 2; FlankRadius = 0; Shoulder = 0; BaseRadius = 0; FingerBottoms = [10]; FingerTops = [30]; BlockBottom = 10; BlockTop = 30; Color = [48, 135, 227]; part = "frame_a";
h = Length / 2; rt = max(min(TipRadius, h - 0.1, Reach - 0.1), 0.01);
ct = [-rt, 0];
// (a flank's corner on its side, where its fillet starts from: Shoulder before the base)
p = [-Reach + min(max(Shoulder, 0), Reach - rt), -h];
function len2(v) = sqrt(v[0] * v[0] + v[1] * v[1]);
function arc(c, r, a0, a1, n) = [for (k = [0 : n]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
function ang(v) = atan2(v[1], v[0]);
// (the lower flank's circle: through p, tangent to the tip's from outside; of two such, the one below-ahead)
function flank_centre(R) = let(d = len2(ct - p), a = (R * R - (R + rt) * (R + rt) + d * d) / (2 * d), hh = sqrt(max(R * R - a * a, 0)),
  u = (ct - p) / d, m = p + a * u) m + hh * [u[1], -u[0]];
module half_outline() {
  // (lower half, from the block's back corner round to the tip's foremost point)
  if (FlankRadius > 0) {
    cf = flank_centre(FlankRadius);
    rb = max(BaseRadius, 0.01);
    cb = [cf[0] - sqrt(max((FlankRadius + rb) * (FlankRadius + rb) - (-h + rb - cf[1]) * (-h + rb - cf[1]), 0)), -h + rb];
    polygon(concat([[-Reach - Back, 0], [-Reach - Back, -h], [cb[0], -h]], arc(cb, rb, -90, ang(cf - cb), 16),
                   arc(cf, FlankRadius, ang(cb - cf), ang(ct - cf), 48), arc(ct, rt, ang(cf - ct), 0, 16)));
  }
}
// (straight flanks: the nose convex, one piece to the physics, no seam at its tip where the workpieces slide)
module nose() {
  if (FlankRadius > 0) { half_outline(); mirror([0, 1, 0]) half_outline(); }
  else hull() { translate(ct) circle(r = rt, $fn = 48); translate([-Reach - Back, -h]) square([Back + min(max(Shoulder, 0), Reach - rt), Length]); }
}
if (part == "frame_a") color(Color / 255) {
  for (i = [0 : min(len(FingerBottoms), len(FingerTops)) - 1]) if (FingerTops[i] > FingerBottoms[i])
    translate([0, 0, FingerBottoms[i]]) linear_extrude(height = FingerTops[i] - FingerBottoms[i]) nose();
  if (BlockTop > BlockBottom) translate([-Reach - Back, -h, BlockBottom]) cube([Back, Length, BlockTop - BlockBottom]);
}
