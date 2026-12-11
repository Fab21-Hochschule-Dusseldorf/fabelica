// Fabelica.Handling.Filler (mm): a filling station over a belt, frame_a at its place's middle on the belt's top (x along the belt, z up): its column beside the belt, an arm over the place, the filling head with its nozzle 160 mm above the belt; clamps beside the place
Length = 120; Width = 200; s = 30; h = 260;
color("slategray") translate([-s/2, Width/2, -60]) cube([s, s, h + 60]);
color("slategray") translate([-s/2, -20, h - s]) cube([s, Width/2 + 20 + s, s]);
color("silver") translate([0, 0, 170]) cylinder(d = 40, h = h - s - 170, $fn = 32);
color("dimgray") translate([0, 0, 160]) cylinder(d = 10, h = 10, $fn = 16);
color("dimgray") for (y = [-Width/2 + 5, Width/2 - 15]) translate([-Length/4, y, 0]) cube([Length/2, 10, 30]);
