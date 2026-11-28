# Mechanics

Bodies moved by a drive: the Modelica Standard Library's MultiBody models under control.

## Inverted pendulum on a cart {#invertedpendulum}

![The InvertedPendulum diagram: the cart with its pendulum on the left, its position, velocity, angle and angular velocity to the controller on the right, the controller's voltage back to the cart's drive; a constant cart position to hold; the position, angle, voltage, energy and the controller's modes as the diagram's signals](../img/examples/InvertedPendulum.png)

**The plant.** A cart on a rail carries a pendulum on a pivot (CartPendulum, a MultiBody model: a prismatic joint, a revolute joint, two bodies). A servo drives the cart: its command in V, limited to ±10 V, gives 7.5 N per volt. The cart has 4.0 kg, viscous friction of 6.5 kg/s and dry friction of 15 N; the pendulum 0.36 kg, its center of mass 0.420 m from the pivot, 0.08433 kg·m² about it. These are the parameters identified on a laboratory cart pendulum by Chalupa and Bobal, [*Modelling and Predictive Control of Inverted Pendulum*](https://www.scs-europe.net/conf/ecms2008/ecms2008%20CD/ecms2008%20pdf/mct-ECMS2008_0124.pdf) (ECMS 2008). The angle is zero upright and π hanging; the pendulum starts hanging, 0.05 rad off (InitialAngleOffset), so that it has something to swing from.

The controller (SwingUpAndBalance) decides every 20 ms which of three takes the cart:

- **EnergySwingUp** pumps energy into the swing, E = J ω²/2 + m g l (cos φ − 1), until it is zero, the energy of the pendulum at rest upright; it keeps the cart off the rail's ends (0.55 m, looked ahead by 0.15 s).
- **StateFeedbackCatch** takes over within 0.45 rad of upright, the pendulum slower than 1.5 rad/s and the cart within 0.40 m: a feedback of the four states, cart position and speed, angle and angular speed.
- A **LinearMPC** (`Nomosim.Automation.Predictive.LinearMPC`) takes over after 2 s of quiet (angle within 0.02 rad, cart within 0.05 m, both nearly at rest). Its model is the plant linearized upright without friction, four states; its one process value (BalanceSignal) is the angle less an angle target that brings the cart back to TargetPosition. FrictionFeedforward adds the voltage that cancels the dry friction as the plant model has it.

**What it shows.** A mechanical plant from the Standard Library's MultiBody models beside the Nomosim library's controllers, a controller that switches between strategies by the state it sees, and a LinearMPC on a plant that is unstable where it holds it. The diagram is one file: the plant and the controller's blocks are classes inside it, in the Text view.

**Try it.** Plot Angle, Voltage, BalanceActive and LMPCActive. Set InitialAngleOffset to −0.05: the pendulum swings up the other way. At 0.15 it is never caught. Set ActuatorVoltageLimit to 2.67 V, 20 N, and StopTime to 60 s: the swing-up brings the pendulum no nearer than 0.51 rad to upright, short of the 0.45 rad where the catch takes it, and in a minute it is never caught.

**What you should see.** The energy starts at −2.964 J (0.36 × 9.807 × 0.420 × (cos(π + 0.05) − 1)). The catch takes the pendulum at 2.98 s and the LinearMPC at 7.42 s, and keeps it to the end; the angle ends at 2π, upright after half a turn, within 10⁻⁵ rad. On its way the cart travels from −0.455 to +0.433 m; at 30 s it is at +1.45 mm, and over the last 5 s within 0.8 mm of 0 (RMS). Started at −0.05 rad, the run is the mirror image: the same instants, the cart from −0.433 to +0.455 m.

!!! note "A model, not a rig"
    The parameters were identified on one laboratory pendulum and are not those of another. The drive's ±10 V give ±75 N, beyond the 20 N such a drive gives in its linear range, and the run uses all of it; the dry friction is smoothed (tanh(v / 0.01 m/s)) and never sticks; the rail has no end stops and no end switches. A controller tuned on this model is not one for a real pendulum: that needs the drive's force, the friction and the travel measured on the rig, and a stop that does not depend on the controller.

[Download InvertedPendulum.mo](InvertedPendulum.mo){ download="InvertedPendulum.mo" }
