// B1 Eckbleche an der Einlaufecke (vom Eingangs- auf das Ausgangsband): je zwei uebereinander, 5 mm
// Blech, nach der STEP-Geometrie gemessen (tools/outline.py; tools/match.py gegen AngleBracket,
// AngleBracket_Inner). Gezeichnet in der Ebene, z die Dicke; in den Teilkoordinaten des CAD-Teils:
//   b1_corner_bracket:       multmatrix([[0, 1, 0, 0], [0, 0, 1, 0], [1, 0, 0, 0]])  (Dicke y)
//   b1_corner_bracket_inner: multmatrix([[0, 0, 1, 0], [1, 0, 0, 0], [0, 1, 0, 0]])  (Dicke x)

// Punkte eines Kreisbogens um c mit Radius r von a0 bis a1 Grad.
function b1_arc(c, r, a0, a1, n = 96) = [for (i = [0 : n]) c + r * [cos(a0 + (a1 - a0) * i / n), sin(a0 + (a1 - a0) * i / n)]];

// Das aeussere Blech: ein Winkel aus zwei 18 mm breiten, 130 mm langen Schenkeln, die Innenecke mit
// einem Bogen R71,506 gefuellt (die Flaschen laufen an ihm um die Ecke), die Aussenecke von (0, 0)
// nach (20, 18) abgeschraegt.
module b1_corner_bracket(thickness = 5, leg = 130, width = 18, arc_c = [89.344, -71.043], arc_r = 71.506,
                         chamfer = [20, 18]) {
    // (wo der Bogen die Kante b = 0 und die Kante a = width schneidet)
    a_end = arc_c[0] - sqrt(arc_r * arc_r - arc_c[1] * arc_c[1]);
    b_end = arc_c[1] + sqrt(arc_r * arc_r - (width - arc_c[0]) * (width - arc_c[0]));
    a0 = atan2(b_end - arc_c[1], width - arc_c[0]);
    a1 = atan2(0 - arc_c[1], a_end - arc_c[0]);
    linear_extrude(height = thickness)
        polygon(concat(
            [[0, -leg], [width, -leg]],
            b1_arc(arc_c, arc_r, a0, a1),
            [[leg, 0], [leg, width], chamfer, [0, 0]]));
}

// Das innere Blech: ein Rechteck 75 x 75, die untere linke Ecke R30, die zwei anderen R2, die obere
// rechte von (0, 0) unter 45 Grad abgeschnitten.
module b1_corner_bracket_inner(thickness = 5, y0 = -23.75, y1 = 51.25, z0 = -75, round = 30, fillet = 2) {
    linear_extrude(height = thickness)
        polygon(concat(
            b1_arc([y0 + round, z0 + round], round, 180, 270),
            b1_arc([y1 - fillet, z0 + fillet], fillet, 270, 360, 24),
            [[y1, -y1], [0, 0]],
            b1_arc([y0 + fillet, -fillet], fillet, 90, 180, 24)));
}

// Das Distanzstueck zwischen den Eckblechen (AngleBracketComponent, vier an der Einlaufecke): 5 x 17,5 x 25.
module b1_corner_spacer() {
    translate([0, -17.5, -25]) cube([5, 17.5, 25]);
}
