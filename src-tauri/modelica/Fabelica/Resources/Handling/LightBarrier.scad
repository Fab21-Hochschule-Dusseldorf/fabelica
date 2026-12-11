// Fabelica.Handling.LightBarrier (mm): emitter and receiver on posts, the beam along y, Width long, frame_a at its middle
Width = 200; s = 20;
color("slategray") for (y = [-Width/2 - s, Width/2]) translate([-s/2, y, -s]) cube([s, s, 2*s]);
color("red") rotate([-90, 0, 0]) translate([0, 0, -Width/2]) cylinder(d = 2, h = Width, $fn = 12);
