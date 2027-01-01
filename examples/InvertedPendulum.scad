// The look of InvertedPendulum's plant, CartPendulum, in mm: each part drawn at the MultiBody frame its
// name is, moved as the run moves that frame (the rail at the world's, the cart at the slide's, the
// pendulum at the pivot's). Its masses and dimensions that matter to the run are the model's.
part = "world.frame_b";
// (the pendulum's centre of mass from its pivot: the class's parameter, in mm, given by the run)
CenterOfMass = 420;
RodLength = 500;

if (part == "world.frame_b") {
    // the rail and its guide, the two end blocks
    color([0.30, 0.34, 0.39]) {
        translate([-940, -54, -16]) cube([1880, 24, 32]);
        translate([-750, -30, -8]) cube([1500, 12, 16]);
    }
    color([0.80, 0.83, 0.86]) {
        translate([-930, -70, -80]) cube([35, 90, 160]);
        translate([895, -70, -80]) cube([35, 90, 160]);
    }
}

if (part == "slide.frame_b") {
    // the cart, and the pivot's bearing on it
    color([0.12, 0.48, 0.70]) translate([-75, -28, -62]) cube([150, 28, 124]);
    color([0.78, 0.82, 0.85]) cylinder(h = 32, r = 17, center = true, $fn = 24);
}

if (part == "pivot.frame_b") {
    // the rod up from the pivot, its weight where the pendulum's centre of mass is
    color([0.78, 0.82, 0.85]) rotate([-90, 0, 0]) cylinder(h = RodLength, r = 5, $fn = 24);
    color([0.70, 0.44, 0.20]) translate([0, CenterOfMass, 0]) rotate([0, 90, 0]) cylinder(h = 40, r = 25, center = true, $fn = 32);
    color([0.22, 0.25, 0.29]) sphere(r = 15, $fn = 24);
}
