// Fabelica.Handling.Station (mm): a processing station over a belt, frame_a at its place's middle on the belt's top (x along the belt, z up): a portal across the belt, Width wide, its tool above the place, Length long, Clearance above the belt
Length = 120; Width = 200; Clearance = 200; s = 20; h = Clearance + 80;
color("slategray") for (y = [-Width/2 - s, Width/2]) translate([-s/2, y, -60]) cube([s, s, h + 60]);
color("slategray") translate([-s/2, -Width/2 - s, h]) cube([s, Width + 2*s, s]);
color("silver") translate([-Length/2, -Width/4, Clearance]) cube([Length, Width/2, h - Clearance]);
// (its clamps beside the place)
color("dimgray") for (y = [-Width/2 + 5, Width/2 - 15]) translate([-Length/4, y, 0]) cube([Length/2, 10, 30]);
