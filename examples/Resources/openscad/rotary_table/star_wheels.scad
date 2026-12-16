// B1 Rundschalttisch: die zwei Sternraeder, nach der STEP-Geometrie der CAD-Baugruppe gemessen
// (tools/faces.py, tools/section.py; tools/match.py gegen die Teile LowerStarWheel, UpperStarWheel).
// Beide: 2 mm Blech, D350, 12 U-Mulden D45 auf Teilkreis D305 mit parallelen Flanken (45 mm Oeffnung),
// die Muendungskanten R10, je 12 Bohrungen D15 auf R109,5 und auf R120,75. Oben eine Nabe D100 x 22,3
// nach unten (der Abstand zum unteren Rad), zwei Absaetze D50 x 1 und D20 x 1 nach oben, sechs
// Sackloecher D6 x 2 auf R30; unten eine Nabe D50 x 16,29 nach unten.
// z nach oben, die Blechunterseite bei z = 0. In den Teilkoordinaten des CAD-Teils (Achse y):
// rotate([-90, 0, 0]); deren Drehsinn ist dem hier entgegen (die Bohrungen auf R120,75 dort bei 15,18 Grad).

// Die Kontur eines Sternrads: Kreis, Mulden, gerundete Muendungskanten, Bohrungen.
module b1_star_wheel_2d(
    outer_d = 350,
    station_count = 12,
    bottle_pitch_d = 305,
    pocket_d = 45,
    pocket_opening_width = 45,
    mouth_r = 10,
    // je Bohrungskreis: Radius, Durchmesser, Winkel der ersten (Grad); je station_count Bohrungen
    holes = [[109.5, 15, 0], [120.75, 15, 14.82]]
) {
    assert(bottle_pitch_d + pocket_d >= outer_d);
    assert(pocket_opening_width > 0 && pocket_opening_width <= pocket_d);
    difference() {
        // (die konvexen Ecken der Kontur, die Muendungskanten, mit mouth_r gerundet)
        offset(r = mouth_r) offset(delta = -mouth_r)
            difference() {
                circle(d = outer_d, $fn = 720);
                for (i = [0 : station_count - 1])
                    rotate(i * 360 / station_count)
                        translate([bottle_pitch_d / 2, 0]) {
                            circle(d = pocket_d, $fn = 192);
                            translate([0, -pocket_opening_width / 2])
                                square([outer_d / 2 - bottle_pitch_d / 2 + 1, pocket_opening_width]);
                        }
            }
        for (h = holes, i = [0 : station_count - 1])
            rotate(h[2] + i * 360 / station_count)
                translate([h[0], 0])
                    circle(d = h[1], $fn = 96);
    }
}

// Das obere Rad: Blech, Nabe nach unten, Absaetze nach oben, Sackloecher.
module b1_upper_star_wheel(thickness = 2, hub_d = 100, hub_h = 22.3, step1 = [50, 1], step2 = [20, 1],
                           blind_r = 30, blind_d = 6, blind_count = 6) {
    difference() {
        union() {
            linear_extrude(height = thickness)
                b1_star_wheel_2d();
            translate([0, 0, -hub_h])
                cylinder(d = hub_d, h = hub_h, $fn = 360);
            translate([0, 0, thickness])
                cylinder(d = step1[0], h = step1[1], $fn = 192);
            translate([0, 0, thickness + step1[1]])
                cylinder(d = step2[0], h = step2[1], $fn = 128);
        }
        for (i = [0 : blind_count - 1])
            rotate(i * 360 / blind_count)
                translate([blind_r, 0, 0])
                    cylinder(d = blind_d, h = thickness + 0.01, $fn = 64);
    }
}

// Das untere Rad: Blech, Nabe nach unten.
module b1_lower_star_wheel(thickness = 2, hub_d = 50, hub_h = 16.29) {
    linear_extrude(height = thickness)
        b1_star_wheel_2d();
    translate([0, 0, -hub_h])
        cylinder(d = hub_d, h = hub_h, $fn = 192);
}

// Beide Raeder, wie die Baugruppe sie hat: das obere mit seiner Nabe auf dem unteren Blech.
module b1_rotary_table(thickness = 2, upper_hub_h = 22.3) {
    b1_lower_star_wheel(thickness = thickness);
    translate([0, 0, thickness + upper_hub_h])
        b1_upper_star_wheel(thickness = thickness, hub_h = upper_hub_h);
}
