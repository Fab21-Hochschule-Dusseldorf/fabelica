// B1 Fuehrungsring (das obere aeussere Fuehrungsblech um den Rundschalttisch): 2 mm Blech, R175 bis
// R205, zum Ein- und Auslauf hin offen; nach der STEP-Geometrie gemessen (tools/outline.py;
// tools/match.py gegen BottleGuide). Gezeichnet in der Ebene, z die Dicke, die Oeffnung nach +y; in
// Teilkoordinaten des CAD-Teils: multmatrix([[0, 1, 0, 0], [0, 0, 1, 0], [1, 0, 0, 0]]) (Dicke y).
// Die Enden gerade bei y = 69,687 abgeschnitten, ihre Innenecke R4, ihre Aussenecke R8 (an der echten
// Station die Innenecke am Auslauf, rechts, eher R10: outlet_r). Gebogene Langloecher 5 mm breit auf
// R197,5 und Bohrungen D6 auf R182,74 zum Befestigen und Einstellen, ihre Winkel wie gemessen (die
// Skizze dahinter ist kein glattes Raster).

use <../plates/corner_brackets.scad>

// (je Langloch: die Winkel seiner Endenmitten, Grad, im Gegenuhrzeigersinn um z von +x)
B1_GUIDE_SLOTS = [[172.02, 177.82], [-177.82, -172.02], [-158.2, -152.39], [-148.04, -142.23],
                  [-128.33, -122.53], [-118.18, -110.92], [-97.98, -92.18], [-87.82, -82.02],
                  [-67.63, -61.82], [-57.47, -51.66], [-37.77, -31.96], [-27.61, -21.8], [-7.99, -2.18],
                  [2.18, 8.0]];

// Die Kontur: der Kreisring, an beiden Enden gerade abgeschnitten, die Ecken gerundet.
module b1_bottle_guide_2d(inner_r = 175, outer_r = 205, cut_y = 69.687, inner_corner = 4, outer_corner = 8,
                          outlet_r = 4) {
    // (an end at side s, +1 the right, -1 the left: a fillet's centre, tangent to the cut and to a circle
    // of radius R about the origin (R = the circle's radius -+ the fillet's))
    function centre(s, r, R) = [s * sqrt(R * R - (cut_y - r) * (cut_y - r)), cut_y - r];
    function ang(p) = atan2(p[1], p[0]);
    ro = outer_corner;
    cro = centre(1, ro, outer_r - ro); clo = centre(-1, ro, outer_r - ro);
    cri = centre(1, outlet_r, inner_r + outlet_r); cli = centre(-1, inner_corner, inner_r + inner_corner);
    // (counter-clockwise: the outer circle from the left end round through -y to the right end, the
    // right end's outer fillet, the cut, its inner fillet, the inner circle back, the left end's)
    polygon(concat(
        b1_arc([0, 0], outer_r, ang(clo), 360 + ang(cro), 720),
        b1_arc(cro, ro, ang(cro), 90, 24),
        b1_arc(cri, outlet_r, 90, 180 + ang(cri), 32),
        b1_arc([0, 0], inner_r, 360 + ang(cri), ang(cli), 720),
        b1_arc(cli, inner_corner, ang(cli) - 180, 90, 24),
        b1_arc(clo, ro, 90, ang(clo), 24)));
}

// Ein gebogenes Langloch um den Ursprung: Radius r, Breite w, seine Endenmitten bei a0 und a1 Grad.
module b1_arc_slot(r, w, a0, a1) {
    polygon(concat(b1_arc([0, 0], r + w / 2, a0, a1, 64), b1_arc([0, 0], r - w / 2, a1, a0, 64)));
    for (a = [a0, a1])
        rotate(a) translate([r, 0]) circle(d = w, $fn = 48);
}

module b1_bottle_guide(thickness = 2, outlet_r = 4, slot_r = 197.5, slot_w = 5, slots = B1_GUIDE_SLOTS,
                       hole_r = 182.74, hole_d = 6, holes = [for (k = [0 : 7]) 16.571 - k * 213 / 7]) {
    linear_extrude(height = thickness)
        difference() {
            b1_bottle_guide_2d(outlet_r = outlet_r);
            for (s = slots)
                b1_arc_slot(slot_r, slot_w, s[0], s[1]);
            for (a = holes)
                rotate(a) translate([hole_r, 0]) circle(d = hole_d, $fn = 48);
        }
}

// Die Stuetzsaeule (SupportPillar, acht am Tisch): D8, 51 hoch, oben ein Sackloch D6, 5 tief; die Achse y.
module b1_support_pillar(h = 51, d = 8, hole_d = 6, hole_h = 5) {
    rotate([-90, 0, 0])
        difference() {
            cylinder(d = d, h = h, $fn = 96);
            translate([0, 0, h - hole_h]) cylinder(d = hole_d, h = hole_h + 1, $fn = 96);
        }
}
