package B1 "The bottling station B1 of the Fab21 model factory of Hochschule Duesseldorf: its own parts, which no other station has"
  model InspectorCamera "B1's inspector camera: Fabelica's Camera, its field the pocket at the quality check, the camera drawn where the station's stands, 29 cm out to the side, looking across at it (Resources/camera.scad: the HSD logo where the real one carries its maker's name)"
    extends Fabelica.Handling.Camera;
    annotation(__fabelica(shape3d(file = "modelica://B1/Resources/camera.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
  end InspectorCamera;
  model StationParts "B1's own one-off parts that stand still, each where the station's CAD has it (looks/station_parts.scad): the camera's work table, the electrical enclosures, the base and shelf plates, the brackets and plates of its cylinders, sensors and conveyors, the table's base plate and its motor, the white background; each an outline in slabs less its bores, or a half section turned, from the CAD's faces. frame_a: B1's frame (the world's)"
    parameter Boolean Show3D = true "Draw it in the 3D view";
    Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "B1's frame";
  equation
    frame_a.f = zeros(3);
    frame_a.t = zeros(3);
    annotation(__fabelica(shape3d(file = "modelica://B1/Resources/station_parts.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D)}, up = {0, 0, 1})));
  end StationParts;
  model FillingUnit "B1's filling unit about its linear drive -MM4 (Fabelica's Cylinder, Look Slide), as the station's CAD has it: the base plate under the drive, the dosing piston's housing with its window, its cylinder, its rod and the rod's bracket on the slide, the valves' holder, the shock absorber at the drive's top (looks/filling.scad); frame_a at the drive's frame_a, frame_b at its frame_b, the slide: what is on the slide moves with it"
    parameter Boolean Show3D = true "Draw it in the 3D view";
    Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "The drive's frame_a";
    Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_b "The drive's frame_b, on its slide";
  equation
    frame_a.f = zeros(3);
    frame_a.t = zeros(3);
    frame_b.f = zeros(3);
    frame_b.t = zeros(3);
    annotation(__fabelica(shape3d(file = "modelica://B1/Resources/filling.scad", parts = {Part(name = "frame_a", frame = "frame_a", visible = Show3D), Part(name = "frame_b", frame = "frame_b", visible = Show3D)}, up = {0, 0, 1})));
  end FillingUnit;
end B1;
