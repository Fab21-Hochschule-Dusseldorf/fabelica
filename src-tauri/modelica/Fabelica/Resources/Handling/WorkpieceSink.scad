// Fabelica.Handling.WorkpieceSink (mm): a bin, Length along x, Width across, Height up, frame_a at the middle of its bottom
Length = 300; Width = 300; Height = 200; w = 5;
color("dimgray") difference() {
  translate([-Length/2, -Width/2, 0]) cube([Length, Width, Height]);
  translate([-Length/2 + w, -Width/2 + w, w]) cube([Length - 2*w, Width - 2*w, Height]);
}
