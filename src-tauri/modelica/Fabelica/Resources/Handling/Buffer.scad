// Fabelica.Handling.Buffer (mm): a stretch of a belt, Length along x from frame_a (its entry, on the belt's top), Width across; a gate at its entry where it has a Capacity
Length = 1000; Width = 200; Capacity = 0; s = 20;
// (its stretch marked beside the belt)
color("gold") for (y = [-Width/2 - 10, Width/2]) translate([0, y, -4]) cube([Length, 10, 8]);
// (its gate: a post beside the belt, a stopper over its edge)
if (Capacity > 0) color("slategray") {
  translate([-s/2, Width/2, -60]) cube([s, s, 120]);
  translate([-s/2, Width/2 - 30, 20]) cube([s, 30, 10]);
}
