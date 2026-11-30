record Pose "Where a part is drawn: its origin and its orientation, as a MultiBody frame has them"
  Real r_0[3] "Its origin (world)";
  Modelica.Mechanics.MultiBody.Frames.Orientation R "Its orientation (world into it)";
end Pose;
