// Fabelica.Handling.LeadIn (mm): a nose at a belt's side, its tip at frame_a, pointing along x; its flanks
// straight from the tip, rounded by TipRadius, back to its base, Length long across y, Reach behind the tip,
// a block Back thick behind that; from Bottom to Top above frame_a. Its look and the physics both.
Length = 40; Reach = 25; Back = 6; TipRadius = 2; Bottom = 10; Top = 30; part = "frame_a";
tip = max(min(TipRadius, Length / 2 - 0.1, Reach - 0.1), 0.01);
if (part == "frame_a") color([0.19, 0.53, 0.89]) translate([0, 0, Bottom]) linear_extrude(height = max(Top - Bottom, 0.1))
  hull() {
    translate([-tip, 0]) circle(r = tip, $fn = 24);
    translate([-Reach - Back, -Length / 2]) square([Back, Length]);
  }
