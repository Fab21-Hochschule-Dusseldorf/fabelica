// Fabelica.Handling.Channel (mm): rails of a slot profile along a belt, from frame_a (the channel's start, on
// its middle line, at the belt's top; x along it, z up), ChannelWidth apart between their inner faces: the left
// one (+y) from LeftStart LeftLength long, the right one (-y) from RightStart RightLength; at each of
// ProfileBottoms[i] above frame_a a rail on each side, its profile ProfileWidth across, ProfileHeight high, a
// cap EndCap thick at its start and its end where CapStart, CapEnd, within its length, its edges rounded by
// EndCapRadius. The profile: its corners rounded by ProfileRadius; a slot on its outer face, SlotOpening wide
// between lips SlotLip thick, the hollow behind them SlotWidth high, its bottom SlotDepth in from the face,
// rounded by SlotBottomRadius, its flanks at 45 deg, its corners by SlotRadii (the lips' outer and inner, the
// hollow's); a groove GrooveWidth wide, GrooveDepth deep along its top. Brackets on the rails' outer face at
// LeftHolders and RightHolders along x: a plate HolderThickness thick, HolderWidth wide along the rails, from the
// highest rail's top HolderLength down, with slotted holes of HolderHole, HolderSlot long, at HolderSlots below its
// top; at its bottom a foot HolderFoot high reaching HolderReach in under the belt, a tongue TongueWidth by
// TongueHeight on it, a bore of HolderHole through them. Its look and the physics both (Physics: its rails as
// boxes and their caps, without the profiles' slots and grooves and the brackets, which are only seen). Its
// colours ProfileColor, CapColor, HolderColor (0 to 255).
Length = 600; ChannelWidth = 64; LeftStart = 0; LeftLength = 600; RightStart = 0; RightLength = 600; ProfileBottoms = [10]; ProfileWidth = 8.5; ProfileHeight = 16; ProfileRadius = 1;
SlotOpening = 5; SlotLip = 1.8; SlotWidth = 11.5; SlotDepth = 6.35; SlotBottomRadius = 3; SlotRadii = [0.8, 0.3, 0.832]; GrooveWidth = 6.2; GrooveDepth = 0.5;
EndCap = 4; EndCapRadius = 1.5; CapStart = true; CapEnd = true;
LeftHolders = []; RightHolders = []; HolderLength = 72; HolderThickness = 6; HolderWidth = 15; HolderHole = 4.4; HolderSlot = 5; HolderSlots = [5.7, 36]; HolderFoot = 20; HolderReach = 16; TongueWidth = 8; TongueHeight = 5;
ProfileColor = [192, 192, 192]; CapColor = [38, 38, 38]; HolderColor = [128, 128, 128]; Physics = false; part = "frame_a";
W = ProfileWidth; H = ProfileHeight;
function arc(c, r, a0, a1, n) = [for (k = [0 : n]) [c[0] + r * cos(a0 + (a1 - a0) * k / n), c[1] + r * sin(a0 + (a1 - a0) * k / n)]];
function r_(i, or) = i < len(SlotRadii) ? max(SlotRadii[i], 0.01) : or;
// (the slot's hollow, its upper half, in the section's u (out, the slot's face at W/2) and v (up))
module slot_half() {
  ro = r_(0, 0.01); ri = r_(1, 0.01); rc = r_(2, 0.01);
  f = W / 2; lip = f - SlotLip; ub = f - SlotDepth; C = SlotWidth / 2;
  ct = [lip - rc, C - rc]; p1 = ct + rc * [cos(135), sin(135)];
  cb = [ub + SlotBottomRadius, ub + SlotBottomRadius - p1[0] + p1[1] - SlotBottomRadius * sqrt(2)];
  polygon(concat([[f + 1, 0], [f + 1, SlotOpening / 2 + ro]], arc([f - ro, SlotOpening / 2 + ro], ro, 0, -90, 8),
                 arc([lip + ri, SlotOpening / 2 + ri], ri, -90, -180, 8), arc(ct, rc, 0, 135, 12),
                 arc(cb, SlotBottomRadius, 135, 180, 12), [[ub, 0]]));
}
module section() difference() {
  offset(r = ProfileRadius, $fn = 24) square([W - 2 * ProfileRadius, H - 2 * ProfileRadius], center = true);
  if (!Physics) {
    if (SlotOpening > 0 && SlotDepth > 0) { slot_half(); mirror([0, 1, 0]) slot_half(); }
    if (GrooveWidth > 0 && GrooveDepth > 0) translate([-GrooveWidth / 2, H / 2 - GrooveDepth]) square([GrooveWidth, GrooveDepth + 1]);
  }
}
// (a cap at a rail's end, its edges away from the rail rounded: its outward face at x = 0, the rail behind it towards +x)
module cap() let(r = max(min(EndCapRadius, W / 2 - 0.01, H / 2 - 0.01, EndCap - 0.01), 0.01))
  hull() for (y = [-W / 2 + r, W / 2 - r], z = [-H / 2 + r, H / 2 - r]) {
    translate([r, y, z]) sphere(r = r, $fn = 24);
    translate([r, y, z]) rotate([0, 90, 0]) cylinder(r = r, h = EndCap - r, $fn = 24);
  }
// (a rail on side s (+1 left, -1 right), its middle at y = s (ChannelWidth + W) / 2: the section's u outwards)
module rail(x0, l, s, b) if (l > 0) {
  c0 = CapStart ? min(EndCap, l / 2) : 0; c1 = CapEnd ? min(EndCap, l / 2) : 0;
  translate([x0, s * (ChannelWidth + W) / 2, b + H / 2]) {
    color(ProfileColor / 255) translate([c0, 0, 0]) rotate([90, 0, 90]) linear_extrude(height = max(l - c0 - c1, 0.01)) if (s > 0) section(); else mirror([1, 0, 0]) section();
    color(CapColor / 255) {
      if (c0 > 0) if (Physics) translate([0, -W / 2, -H / 2]) cube([c0, W, H]); else cap();
      if (c1 > 0) if (Physics) translate([l - c1, -W / 2, -H / 2]) cube([c1, W, H]); else translate([l, 0, 0]) mirror([1, 0, 0]) cap();
    }
  }
}
module holder() let(t = HolderThickness, L = HolderLength, F = HolderFoot, Rr = HolderReach)
  difference() {
    // (in its own (x down from its top, y in towards the belt), its width along z)
    translate([0, 0, -HolderWidth / 2]) linear_extrude(height = HolderWidth) polygon([[0, 0], [L, 0], [L, Rr], [L - F / 2 + TongueWidth / 2, Rr], [L - F / 2 + TongueWidth / 2, Rr + TongueHeight],
      [L - F / 2 - TongueWidth / 2, Rr + TongueHeight], [L - F / 2 - TongueWidth / 2, Rr], [L - F, Rr], [L - F, t], [0, t]]);
    for (d = HolderSlots) hull() for (x = [d - HolderSlot / 2, d + HolderSlot / 2]) translate([x, -1, 0]) rotate([-90, 0, 0]) cylinder(d = HolderHole, h = t + 2, $fn = 96);
    translate([L - F / 2, -1, 0]) rotate([-90, 0, 0]) cylinder(d = HolderHole, h = Rr + TongueHeight + 2, $fn = 96);
  }
top = max([for (b = ProfileBottoms) b]) + H;
if (part == "frame_a") {
  for (b = ProfileBottoms) { rail(LeftStart, LeftLength, 1, b); rail(RightStart, RightLength, -1, b); }
  if (!Physics) color(HolderColor / 255) for (side = [[LeftHolders, 1], [RightHolders, -1]]) for (x = side[0])
    // (its plate on the rails' outer face, its foot in under the belt: its x down, its y in)
    translate([x, side[1] * (ChannelWidth / 2 + W + HolderThickness), top]) multmatrix([[0, 0, -side[1], 0], [0, -side[1], 0, 0], [-1, 0, 0, 0], [0, 0, 0, 1]]) holder();
}
