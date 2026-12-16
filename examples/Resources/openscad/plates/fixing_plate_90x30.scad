// B1-Foerderband: selbst konstruiertes Befestigungsblech.
// Messreferenz: 90x30x2 mm, R3 und zwei Durchgangsbohrungen
// mit ca. 5,5 mm Durchmesser bei x = +/-33 mm.

use <mounting_plate.scad>

module b1_fixing_plate_90x30(
    length = 90, width = 30, thickness = 2,
    corner_radius = 3, hole_pitch = 66, hole_diameter = 5.5
) {
    assert(length > hole_pitch + hole_diameter);
    b1_mounting_plate(
        width = length, height = width, thickness = thickness,
        corner_radius = corner_radius,
        holes = [[-hole_pitch / 2, 0], [hole_pitch / 2, 0]],
        hole_diameter = hole_diameter
    );
}
