// Fabelica.Handling.Rfid (mm): a read/write head, its face at frame_a, x towards the workpieces
Range = 40; part = "frame_a";
if (part == "frame_a") {
  color("dimgray") translate([-25, -20, -20]) cube([24, 40, 40]);
  color("orange") translate([-1, -16, -16]) cube([1, 32, 32]);
}
