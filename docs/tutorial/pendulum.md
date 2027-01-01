# Build an inverted pendulum

In this tutorial you build an inverted pendulum of the Modelica Standard Library's MultiBody parts and watch it in 3D: a cart on a slide, a pendulum on a pivot on the cart, and a force that drives the cart. Upright, the pendulum stands, but only just: one push and it falls. You linearize it upright, let fabelica make a state feedback that holds it, and push it again. Finally you give it a look of its own in OpenSCAD. It takes about twenty minutes. You should know [how to build a tank system](process-build.md): placing parts with the quick search and connecting them.

## Place the parts

![The quick search open where the diagram was double-clicked: "translational force" typed, Force of Modelica.Mechanics.Translational.Sources first; the world, the slide prismatic1, the pivot revolute1 and the bodies body1 and body2 placed already](../img/pendulum/01-quick.png)

Click **New Modelica diagram** on the start page. Double-click an empty spot on the left, type `world` and press ++enter++: the **World** of Modelica.Mechanics.MultiBody lands there. It is the frame every MultiBody part is placed in, and its gravity, 9.81 m/s² down along −y. Place the rest the same way:

- a **Prismatic** (`prismatic`, of MultiBody.Joints) to the right of the world: the slide, along x;
- a **Body** (`body`, of MultiBody.Parts) above and to the right of it: the cart;
- a **Revolute** (`revolute`, of MultiBody.Joints) under the cart, right of the prismatic: the pivot, about z;
- a second **Body** to the right of the revolute: the pendulum;
- a **Force** below the prismatic: type `translational force` and take the first, of Translational.Sources.

![The World selected: its properties on the right, named world; the diagram fitted, the parts in a row: world, prismatic1, revolute1, body2, with body1 above and force1 below](../img/pendulum/02-world.png)

Click the world. fabelica has named it `world`, not `world1`, and declared it `inner`, as its class asks: each MultiBody part finds the world under that name. The other parts are named after their classes: prismatic1, body1, revolute1, body2 and force1.

## Set what they need and connect them

Click each part and set in its properties, pressing ++enter++ after each value:

- prismatic1: **useAxisFlange** `true`. The slide gets a flange, **axis**, where a force can push it along. It is a connector its class has only on that condition.
- body1, the cart: **m** `1` (kg).
- body2, the pendulum: **m** `0.3` and **r_CM** `{0, 0.5, 0}`: its centre of mass 0.5 m up from its frame, upright.

Press ++w++ and connect world's **frame_b** to prismatic1's **frame_a**; prismatic1's **frame_b** to body1's frame_a and to revolute1's frame_a; revolute1's **frame_b** to body2's frame_a; and force1's **flange** to prismatic1's **axis**. MultiBody frames connect as black lines, a flange as a green one, a mechanical one.

## Add an input for a push {#a-push-by-hand}

![The pendulum built: in the diagram push, an input of the diagram's own, to force1's f; on the right the 3D view, the pendulum upright on the cart, as it is at its start](../img/pendulum/03-built.png)

Double-click to the left of the force, type `real input` and take the **RealInput** of Fabelica.Interfaces. Name it `push` in its properties and connect it to force1's **f**. It is an input of the diagram's own: in **Real time** you set it by hand, in newtons.

Click the cube in the toolbar. The **3D view** opens beside the diagram and shows the pendulum as it is at its start, before any run: MultiBody's own looks, a cylinder and a sphere for each Body, the cart's sphere at the bottom.

## Push it and watch it fall {#push-it}

![Real time, two and a half seconds in: the plot of revolute1.phi running away from 0 after the push, the 3D view with the pendulum fallen beside the cart, which the push and the fall have driven to the right; the Signals tab below with push](../img/pendulum/04-falls.png)

Switch to **Real time**, set **Pacing** to 1× and click **Run**. Nothing moves: upright and at rest, the pendulum is balanced, and nothing tips it. Add **revolute1.phi** to the plot with **Add trace**. Open the **Signals** tab, type `5` into the **Set** field of push and press ++enter++, and right after that type `0` and press ++enter++ again. The cart jerks to the right, the pendulum tips, and it falls: the angle runs away and the pendulum swings round its pivot. Click **Stop**.

## Linearize it upright

![The Linear analysis tab: the input push and the output revolute1.phi, the operating point "its start", Poles & zeros: two poles at 0 and two at −5.81 and +5.81; above it the state feedback's note: copied, to be added to push](../img/pendulum/05-linear.png)

Close the 3D view (the cube again) and switch to **Design**. Open the **Linear analysis** tab, add `push` as an input and `revolute1.phi` as an output, and click **its start**: fabelica linearizes the model upright and at rest, where it is at its start. Open **Poles & zeros**. The pole at +5.81 1/s is the fall: on the right of the axis, a mode that grows, by e in a sixth of a second. The two at 0 are the cart, free on its slide; the one at −5.81 a mode that dies away.

Click **State feedback**. fabelica works out a linear quadratic regulator for the push: the force from the four states that the linearization has, the cart's position and speed and the pendulum's angle and angular speed, each weighed 1 in its unit, the force 1. It copies it as a block to paste:

```
stateFeedback.y = 1*prismatic1.s + 2.31316*prismatic1.v - 34.0815*revolute1.phi - 7.12293*revolute1.w
```

Its note says how fast the loop it closes settles: its slowest mode decays at 0.73 1/s.

## Close the loop

![The diagram with the loop closed: stateFeedback, a RealExpression of the four states, and push into add1, its sum to force1's f](../img/pendulum/06-feedback.png)

The force is to be the feedback plus your push. Click the line from push to force1's f and press ++delete++. Place an **Add** (`add`, of Blocks.Math) where it was, then press ++cmd+v++ and click left of the Add to paste the feedback, **stateFeedback**. Connect stateFeedback's **y** to add1's **u1**, push to add1's **u2**, and add1's **y** to force1's **f**.

## Push it with the loop closed {#push-it-again}

![Real time with the loop closed, three seconds in: the plot of revolute1.phi and prismatic1.s, both back near 0 after the push; the 3D view with the pendulum upright on the cart again](../img/pendulum/07-catches.png)

Open the 3D view again, switch to **Real time** and click **Run**; add **prismatic1.s** to the plot too. Push it as before, `5` and then `0` in the **Set** field of push. The pendulum tips, the cart drives under it to catch it, and within some ten seconds both are back where they were: the angle within a milliradian of upright, the cart within 5 mm of its start. Push harder, or longer, and see where it can no longer catch itself.

## Give it a look of its own

![The 3D view alone (3D only): the pendulum drawn from its own OpenSCAD file, Pendulum.scad; below it the note that the file was made beside the model, its path, Copy path and Open](../img/pendulum/08-look.png)

Save the model with ++cmd+s++, in a folder of your own: its look will be a file beside it. Right-click an empty spot of the 3D view and choose **Make its look in OpenSCAD**. fabelica writes `Pendulum.scad` beside the model, of its bodies as MultiBody draws them now, each a `part` of the file at its Body's frame, and names it in the model's annotation:

```
annotation(__fabelica(shape3d(file = "Pendulum.scad", parts = {Part(name = "body1.frame_a", frame = "body1.frame_a"), Part(name = "body2.frame_a", frame = "body2.frame_a")})));
```

Run it again: the pendulum is drawn from its file. The note gives the file's path; **Open** opens it in OpenSCAD (else in your text editor). Change it there, a box for the cart, a thinner rod, and save: the 3D view draws it anew as it runs. The model's properties show the file too, under **3D look**.

## What you have done

- built a mechanism of MultiBody parts, its World named and declared as its parts need;
- switched on a connector that a class has on a condition (useAxisFlange);
- watched the model in 3D, at its start and as it ran;
- set an input of the diagram by hand while it ran;
- linearized it at an unstable point, read its poles, and made a state feedback (LQR) of it at a button;
- given the model a look of its own in OpenSCAD.

Next: the example [Stations in 3D](../examples/stations-in-3d.md) is a pick-and-place station of the Fabelica library's Handling parts, each drawn by its own OpenSCAD file from its parameters.
