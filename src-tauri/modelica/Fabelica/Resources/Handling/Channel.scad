// Fabelica.Handling.Channel (mm): two rails of a profile along a belt, from frame_a (the channel's start, on
// its middle line, at the belt's top; x along it, z up), ChannelWidth apart between their inner faces: the
// left one (+y) LeftLength long, the right one RightLength; each ProfileWidth thick across, ProfileHeight high
// from Bottom up, with a cap EndCap thick at each of its ends, within its length. Its look and the physics both
// (Physics: the run's, without what is only seen: the profiles' grooves, the brackets every HolderSpacing that
// hold them, down beside the belt).
Length = 600; ChannelWidth = 64; LeftLength = 600; RightLength = 600; ProfileWidth = 10; ProfileHeight = 20; Bottom = 10; EndCap = 4; HolderSpacing = 300; Physics = false; part = "frame_a";
module rail(l, side) if (l > 0) {
  c = max(min(EndCap, l / 2 - 0.5), 0);
  y0 = side > 0 ? ChannelWidth / 2 : -ChannelWidth / 2 - ProfileWidth;
  yo = side > 0 ? y0 + ProfileWidth : y0 - 4;
  color("silver") difference() {
    translate([c, y0, Bottom]) cube([l - 2 * c, ProfileWidth, ProfileHeight]);
    // (its groove, on its outer face)
    if (!Physics) translate([c - 1, side > 0 ? y0 + ProfileWidth - 2 : y0 - 1, Bottom + ProfileHeight / 2 - 1.5]) cube([l - 2 * c + 2, 3, 3]);
  }
  if (c > 0) color([0.15, 0.15, 0.15]) for (x = [0, l - c]) translate([x, y0, Bottom]) cube([c, ProfileWidth, ProfileHeight]);
  // (its brackets: an angle outside it, down beside the belt, its foot outwards)
  if (!Physics && HolderSpacing > 0 && l > 60) color("gray") for (k = [0 : floor((l - 60) / HolderSpacing)]) translate([30 + k * HolderSpacing - 7.5, 0, 0]) {
    translate([0, yo, -20]) cube([15, 4, Bottom + ProfileHeight * 0.75 + 20]);
    translate([0, side > 0 ? yo : yo - 16, -24]) cube([15, 20, 4]);
  }
}
if (part == "frame_a") { rail(LeftLength, 1); rail(RightLength, -1); }
