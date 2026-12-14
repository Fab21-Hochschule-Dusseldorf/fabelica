// Fabelica.Handling.StarWheel (mm): Sheets sheets Thickness thick, SheetSpacing apart (underside to
// underside), up from frame_a (the lowest one's underside, z its axis); Pockets round them, each a
// circle of PocketDiameter whose middle lies on the pitch circle Diameter, the first on x, its flanks
// parallel MouthWidth apart from there out to the rim (0: a round pocket), its mouth's edges rounded
// by EdgeRadius; the rim OuterDiameter (0: Diameter); hubs, collars and steps on its axis, each a
// cylinder of HubDiameters[i] from HubBottoms[i] to HubTops[i] (above frame_a, below it where less than 0).
// Its look and the physics both (Physics: the run's, without what is only seen: the holes, on the circles
// HoleRadii[i], HoleCounts[i] of HoleDiameters[i] each (0: as many as Pockets), the first HoleAngles[i] from
// a pocket's middle, through the sheet HoleSheets[i] (1 the lowest; 0 all); the bore in its middle where
// it has no hub; the Mark at its first pocket).
Diameter = 300; Pockets = 12; PocketDiameter = 64; Thickness = 20; OuterDiameter = 0; MouthWidth = 0; EdgeRadius = 0; Sheets = 1; SheetSpacing = 50; HubDiameters = [0]; HubBottoms = [0]; HubTops = [0]; HoleRadii = [0]; HoleAngles = [0]; HoleDiameters = [10]; HoleCounts = [0]; HoleSheets = [0]; Mark = true; Color = [105, 105, 105]; Physics = false; part = "frame_a";
R = OuterDiameter > 0 ? OuterDiameter / 2 : Diameter / 2;
n = max(Sheets, 1);
function get(v, i, or) = i < len(v) ? v[i] : or;
hubs = [for (i = [0 : len(HubDiameters) - 1]) if (HubDiameters[i] > 0 && get(HubTops, i, 0) > get(HubBottoms, i, 0)) i];
module pockets() {
  for (k = [0 : Pockets - 1]) rotate([0, 0, k * 360 / Pockets]) translate([Diameter / 2, 0]) {
    circle(d = PocketDiameter, $fn = 128);
    if (MouthWidth > 0) translate([0, -MouthWidth / 2]) square([max(R - Diameter / 2, 0) + 1, MouthWidth]);
  }
}
// (sheet s, 1 the lowest: its outline, the holes through it cut out for its look)
module sheet(s) {
  difference() {
    if (EdgeRadius > 0) offset(r = EdgeRadius, $fn = 48) offset(delta = -EdgeRadius) difference() { circle(r = R, $fn = 360); pockets(); }
    else difference() { circle(r = R, $fn = 360); pockets(); }
    if (!Physics) {
      for (i = [0 : len(HoleRadii) - 1]) if (HoleRadii[i] > 0 && get(HoleDiameters, i, 0) > 0 && (get(HoleSheets, i, 0) == 0 || get(HoleSheets, i, 0) == s))
        let(c = get(HoleCounts, i, 0) > 0 ? get(HoleCounts, i, 0) : Pockets)
          for (k = [0 : c - 1]) rotate([0, 0, get(HoleAngles, i, 0) + k * 360 / c]) translate([HoleRadii[i], 0]) circle(d = get(HoleDiameters, i, 0), $fn = 48);
      if (len(hubs) == 0) circle(d = 20, $fn = 24);
    }
  }
}
if (part == "frame_a") {
  color(Color / 255) {
    for (s = [1 : n]) translate([0, 0, (s - 1) * SheetSpacing]) linear_extrude(height = Thickness) sheet(s);
    for (i = hubs) translate([0, 0, get(HubBottoms, i, 0)]) cylinder(d = HubDiameters[i], h = get(HubTops, i, 0) - get(HubBottoms, i, 0), $fn = 128);
  }
  // (a mark at its first pocket, to see it turn)
  if (!Physics && Mark) color("orange") rotate([0, 0, 180 / Pockets]) translate([R - 24, -4, (n - 1) * SheetSpacing + Thickness]) cube([12, 8, 1]);
}
