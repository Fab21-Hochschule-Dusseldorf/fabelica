// Fabelica.Handling.Stopper (mm): a stopper at a belt's side, frame_a at its place on the belt's top (x along the belt, z up), its pin across the belt's edge
Width = 200; s = 20;
color("slategray") translate([-s/2, Width/2, -60]) cube([s, s, 120]);
color("orangered") translate([-s/2 + 4, Width/2 - 40, 20]) cube([s - 8, 40, 12]);
