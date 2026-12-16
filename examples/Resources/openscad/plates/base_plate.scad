// B1 Totplatte unter dem Sternrad (Edelstahl, 2 mm gekantet), nach der STEP-Geometrie gemessen
// (tools/outline.py; tools/match.py gegen BasePlate). Gezeichnet in den Teilkoordinaten des CAD-Teils: x nach
// vorn (zum Ausgangsband), y nach unten (y = 0 die Oberseite, auf der die Flaschen stehen), z quer; die
// Sternradachse bei x = z = 0.
// Die Platte: Kreis R205 mit zwei Ohren, vorn gerade, hinten eine Lasche; zwei Fenster 30 x 40, zwei
// Loecher D50 ueber den RFID-Koepfen, vier Langloecher 10 x 5 in den Ohren. Hinten abgekantet ein Bein
// bis y = 122 (oben 132 breit, unten 40), vorn eine Lippe 5 mm und zwei Laschen bis y = 37. Die
// Oberkanten vorn und hinten R2. Wie die CAD es hat, auch wo es krumm ist: die Lippe innen um 0,46 Grad
// schraeg (x = 76,838 - 0,008 z), die linke Lasche 1 mm, die rechte 2 mm stark, Ohren und Loecher ein
// paar Zehntel ungleich.

use <corner_brackets.scad>

// Punkte des kuerzeren Kreisbogens um c von p nach q.
function b1_arc_to(c, p, q, n = 48) =
    let(a0 = atan2(p[1] - c[1], p[0] - c[0]), a1 = atan2(q[1] - c[1], q[0] - c[0]),
        d = (a1 - a0 + 540) % 360 - 180, r = norm(p - c))
    [for (i = [0 : n]) c + r * [cos(a0 + d * i / n), sin(a0 + d * i / n)]];

// Die Platte von oben, in (z, x).
function b1_base_plate_outline() = concat(
    [[94.507, -181.659], [66, -181.659], [66, -186.659], [-66, -186.659], [-66, -181.659], [-94.507, -181.659]],
    b1_arc_to([-94.507, -179.659], [-94.507, -181.659], [-95.438, -181.429], 12),
    b1_arc_to([0, 0], [-95.438, -181.429], [-202.582, -31.393], 240),
    b1_arc_to([-207.523, -32.159], [-202.582, -31.393], [-207.523, -27.159], 16),
    b1_arc_to([-228.193, -22.159], [-228.193, -27.159], [-233.193, -22.159], 16),
    b1_arc_to([-228.193, 12.841], [-233.193, 12.841], [-228.193, 17.841], 16),
    b1_arc_to([-208.754, 22.841], [-208.754, 17.841], [-203.784, 22.297], 16),
    b1_arc_to([0, 0], [-203.784, 22.297], [-197.767, 53.974], 48),
    b1_arc_to([-188.12, 51.341], [-197.767, 53.974], [-188.12, 61.341], 24),
    b1_arc_to([-176.367, 66.341], [-176.367, 61.341], [-171.792, 64.323], 16),
    [[-165.607, 78.341], [165.607, 78.341]],
    b1_arc_to([176.367, 66.341], [171.792, 64.323], [176.367, 61.341], 16),
    b1_arc_to([188.12, 51.341], [188.12, 61.341], [197.767, 53.974], 24),
    b1_arc_to([0, 0], [197.767, 53.974], [202.92, 29.13], 48),
    b1_arc_to([207.869, 29.841], [202.92, 29.13], [207.869, 24.841], 16),
    b1_arc_to([228.489, 19.841], [228.489, 24.841], [233.489, 19.841], 16),
    b1_arc_to([228.489, -15.159], [233.489, -15.159], [228.489, -20.159], 16),
    b1_arc_to([208.487, -25.159], [208.487, -20.159], [203.523, -24.56], 16),
    b1_arc_to([0, 0], [203.523, -24.56], [95.438, -181.429], 240),
    b1_arc_to([94.507, -179.659], [95.438, -181.429], [94.507, -181.659], 12));

module b1_base_plate_holes() {
    // (die Fenster, je vier Ecken)
    polygon([[107.607, -80.092], [82.184, -64.166], [103.419, -30.268], [128.842, -46.194]]);
    polygon([[162.401, -114.417], [136.978, -98.491], [158.212, -64.592], [183.636, -80.518]]);
    // (ueber den RFID-Koepfen)
    for (c = [[-155.607, -4.659], [153.107, 2.341]]) translate(c) circle(r = 25, $fn = 192);
    // (die Langloecher in den Ohren)
    for (s = [[[-215.693, -19.659], [-225.693, -19.659]], [[-225.693, 10.341], [-215.693, 10.341]],
              [[215.826, -12.648], [225.989, -12.659]], [[215.989, 17.362], [225.989, 17.362]]])
        hull() for (c = s) translate(c) circle(r = 2.5, $fn = 32);
}

// Das Bein hinten, in (y, z).
function b1_base_plate_leg() = concat(
    [[0, -66], [0, 66]],
    b1_arc_to([17, 61], [17, 66], [22, 61], 16),
    [[22, 20]],
    b1_arc_to([120, 18], [120, 20], [122, 18], 12),
    b1_arc_to([120, -18], [122, -18], [120, -20], 12),
    [[22, -20]],
    b1_arc_to([17, -61], [22, -61], [17, -66], 16));

// Lippe und Laschen vorn, in (y, z).
function b1_base_plate_front() = concat(
    [[0, -165.607], [0, 165.607]],
    b1_arc_to([35, 163.607], [35, 165.607], [37, 163.607], 12),
    b1_arc_to([35, 62.607], [37, 62.607], [35, 60.607], 12),
    b1_arc_to([9, 58.607], [9, 60.607], [7, 58.607], 12),
    b1_arc_to([9, -58.607], [7, -58.607], [9, -60.607], 12),
    b1_arc_to([35, -62.607], [35, -60.607], [37, -62.607], 12),
    b1_arc_to([35, -163.607], [37, -163.607], [35, -165.607], 12));

module b1_base_plate(t = 2, front = 76.341, back = -186.659, bend = 2) {
    // (in (X, Y) gezeichnet, Z die Dicke: zur Platte (z, x, y), zum Bein und zum Flansch (y, z, x))
    to_plate = [[0, 1, 0, 0], [0, 0, 1, 0], [1, 0, 0, 0], [0, 0, 0, 1]];
    to_side = [[0, 0, 1, 0], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 1]];
    intersection() {
        union() {
            multmatrix(to_plate)
                linear_extrude(height = t)
                    difference() {
                        polygon(b1_base_plate_outline());
                        b1_base_plate_holes();
                    }
            translate([back, 0, 0]) multmatrix(to_side) linear_extrude(height = t) polygon(b1_base_plate_leg());
            difference() {
                translate([front, 0, 0]) multmatrix(to_side) linear_extrude(height = t) polygon(b1_base_plate_front());
                // (die Innenflaeche unter der Platte: rechts x = 76,341, die Lippe schraeg, links 77,341)
                translate([0, t, 0]) multmatrix(to_plate) linear_extrude(height = 40)
                    polygon([[-170, 75], [-170, 77.341], [-59.607, 77.341], [-59.607, 76.838 + 0.008 * 59.607],
                             [59.607, 76.838 - 0.008 * 59.607], [59.607, 76.341], [170, 76.341], [170, 75]]);
            }
        }
        // (die Oberkanten vorn und hinten um R2 gebogen)
        translate([0, 0, -300]) linear_extrude(height = 600)
            polygon(concat(b1_arc_to([back + bend, bend], [back, bend], [back + bend, 0], 16),
                           b1_arc_to([front, bend], [front, 0], [front + bend, bend], 16),
                           [[front + bend, 130], [back, 130]]));
    }
}
