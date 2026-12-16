// Eigene parametrische Montageplatte. Alle Masse und Bohrungen in mm.
// Die Standardwerte sind ein Beispiel und keinem konkreten B1-Blech zugeordnet.

module b1_mounting_plate(
    width = 80,
    height = 50,
    thickness = 3,
    corner_radius = 3,
    holes = [[-25, -15], [25, -15], [-25, 15], [25, 15]],
    hole_diameter = 5,
    facets = 64
) {
    assert(width > 2 * corner_radius && height > 2 * corner_radius);
    assert(thickness > 0 && hole_diameter > 0);

    difference() {
        linear_extrude(height = thickness)
            offset(r = corner_radius, $fn = facets)
                square([width - 2 * corner_radius,
                        height - 2 * corner_radius], center = true);

        for (hole = holes)
            translate([hole[0], hole[1], -1])
                cylinder(h = thickness + 2, d = hole_diameter,
                         $fn = facets);
    }
}
