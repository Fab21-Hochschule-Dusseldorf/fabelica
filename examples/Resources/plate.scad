// B1's dead plate to the physics (mm, B1's frame): its top flat, 5 mm thick, flush with the belts at
// 948.5 mm; the holes over the RFID heads closed (a bottle's foot sinks into them and it tips). What it
// looks like is the measured plate's (openscad/plates/base_plate.scad) in the station's look.
translate([-192.29, -143.66, 943.52]) cube([466.70, 261.91, 5]);
