// Aluminiumprofile der B1-Baugruppe nach ihren gemessenen Querschnitten (measured_sections.scad, aus der
// STEP-Geometrie geschnitten): ein Querschnitt entlang seiner Achse extrudiert, von from bis to (ohne die
// Ausdehnung des gemessenen Exemplars), in den Teilkoordinaten des CAD-Teils dieses Exemplars.
// Die STEP-Teile AluminumProfile_16x8_L* sind das Profil 16 x 8,5: b1_profile(b1_profile_16x8_5(), -150, 150)
// fuer L300 (gegen das STEP-Teil max 0,00 mm).

include <measured_sections.scad>

module b1_profile(section, from = undef, to = undef) {
    lo = is_undef(from) ? section[3] : from;
    hi = is_undef(to) ? section[4] : to;
    // (der Querschnitt in (u, v), die Achse w: um y (z, x, y), um x (y, z, x), um z (x, y, z))
    m = section[2] == "y" ? [[0, 1, 0, 0], [0, 0, 1, 0], [1, 0, 0, 0], [0, 0, 0, 1]]
      : section[2] == "x" ? [[0, 0, 1, 0], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 1]]
      : [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]];
    multmatrix(m)
        translate([0, 0, lo])
            linear_extrude(height = hi - lo)
                polygon(section[0], section[1]);
}

// Das Profil 20 x 10 am Stopper -MM7 (der Hebel vom Zylinder unter dem Tisch hinauf): zwei Querbohrungen D5.
module b1_stopper_lever() {
    difference() {
        b1_profile(b1_profile_20x10());
        for (y = [-60, -100])
            translate([0, y, 0])
                cylinder(d = 5, h = 30, center = true, $fn = 64);
    }
}

// Das Ausschussprofil (die Rinne der schlechten Flaschen): zwei Profile 16 x 8,5, 130 und 200 lang,
// gerade Enden, in der Baugruppe so gelegt (die Lage im CAD, Gier-Nick-Roll in Grad).
module b1_reject_profile() {
    translate([-3.43053, 21.9695, -8.71814]) rotate([-0.0814152, -6.84512, 1.02406])
        b1_profile(b1_profile_16x8_5());
    translate([-10.7733, 174.743, 29.695]) rotate([23.0364, -6.84512, 1.02406])
        b1_profile(b1_profile_16x8_5(), -100, 100);
}
