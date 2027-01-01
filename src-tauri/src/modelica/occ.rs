// A shape of fabelica's own (shape.rs) as an exact solid of OpenCascade's (fabelica#35): a cube a box,
// a cylinder a cylinder (a cone where its radii differ), a sphere a sphere, an outline extruded or
// turned its face swept, unions, differences and intersections OpenCascade's own booleans. Written as
// STEP (its faces exact: a hole a cylinder) or meshed as STL (a union's faces inside gone).
// An outline as written (shape.rs's Outline): a circle a circle, a hull of circles of one radius
// its tangents and arcs, an offset OpenCascade's; what cannot be exact its polygons (planes in STEP).

use super::shape::{mul, Node, Outline, Region, IDENTITY, M4};
use glam::DVec3;
use opencascade::angle::Angle;
use opencascade::primitives::{Edge, Face, JoinType, Shape, Solid, Wire};

/// Lengths under this (mm) none: OpenCascade throws at a box, a cylinder, an edge shorter than its
/// precision (1e-7), which aborts the app (`cube([10, 10, 0.1 + 0.2 - 0.3])`, float noise).
const MIN: f64 = 1e-6;

/// A node as a solid (mm, the file's frame); none of an empty one.
pub(super) fn solid(node: &Node) -> Result<Option<Shape>, String> {
    rec(node, &IDENTITY)
}

fn rec(node: &Node, m: &M4) -> Result<Option<Shape>, String> {
    let all = |cs: &[Node]| cs.iter().map(|c| rec(c, m)).collect::<Result<Vec<_>, _>>();
    Ok(match node {
        Node::Transform(t, c) => rec(c, &mul(m, t))?,
        Node::Color(_, c) => rec(c, m)?,
        Node::Union(cs) => all(cs)?.into_iter().flatten().reduce(|a, b| a.union(&b).into()),
        Node::Difference(cs) => {
            let mut it = all(cs)?.into_iter();
            match it.next().flatten() {
                Some(first) => Some(it.flatten().fold(first, |a, b| a.subtract(&b).into())),
                None => None,
            }
        }
        Node::Intersection(cs) => {
            let parts = all(cs)?;
            if parts.iter().any(Option::is_none) {
                None
            } else {
                parts.into_iter().flatten().reduce(|a, b| a.intersect(&b).into())
            }
        }
        Node::Hull(cs) => Some(placed(coaxial_hull(cs, m)?.ok_or("hull() to STEP or STL of other than cylinders along one axis, of one radius and one length: not yet (fabelica#35)")?.0, &IDENTITY)?),
        Node::Minkowski(_) => return Err("minkowski() to STEP or STL: not yet (fabelica#35)".into()),
        Node::Polyhedron { .. } => return Err("a polyhedron or an imported STL to STEP or STL: not yet (fabelica#35)".into()),
        leaf => leaf_solid(leaf)?.map(|s| placed(s, m)).transpose()?,
    })
}

/// A leaf in its own frame.
fn leaf_solid(node: &Node) -> Result<Option<Shape>, String> {
    let v = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
    Ok(match node {
        Node::Cube(s) if s.iter().all(|x| *x > MIN) => Some(Shape::box_from_corners(v(0.0, 0.0, 0.0), v(s[0], s[1], s[2]))),
        // (a radius under MIN a tip; a negative one none, OpenCascade throws there)
        // (one of fewer than ROUND corners its polygons': a prism, a frustum lofted; to a point not yet)
        Node::Cylinder { h, r1, r2, n } if *n < super::shape::ROUND && *h > MIN && r1.min(*r2) >= 0.0 && r1.max(*r2) > MIN => {
            let ring = |r: f64, z: f64| (0..*n).map(|i| { let t = (360.0 * i as f64 / *n as f64).to_radians(); v(r * t.cos(), r * t.sin(), z) }).collect::<Vec<_>>();
            if (r1 - r2).abs() <= MIN {
                let poly: Region = vec![vec![ring(*r1, 0.0).iter().map(|p| [p.x, p.y]).collect()]];
                outline_solid(&Outline::Polygons(poly), Sweep::Up(*h))
            } else if r1.min(*r2) > MIN {
                let (a, b) = (Wire::from_ordered_points(ring(*r1, 0.0)).ok(), Wire::from_ordered_points(ring(*r2, *h)).ok());
                a.zip(b).map(|(a, b)| Solid::loft([&a, &b]).into())
            } else {
                return Err("a cylinder of fewer than 7 corners to a point (a pyramid) to STEP or STL: not yet (fabelica#35)".into());
            }
        }
        Node::Cylinder { h, r1, r2, .. } if *h > MIN && r1.min(*r2) >= 0.0 && r1.max(*r2) > MIN => {
            let (r1, r2) = (if *r1 > MIN { *r1 } else { 0.0 }, if *r2 > MIN { *r2 } else { 0.0 });
            // (radii under MIN apart a cylinder: OpenCascade throws at a cone of no angle (under its
            // 1e-7), which aborts the app)
            Some(if (r1 - r2).abs() <= MIN {
                Shape::cylinder(v(0.0, 0.0, 0.0), r1.max(r2), v(0.0, 0.0, 1.0), *h)
            } else {
                Shape::cone().bottom_radius(r1).top_radius(r2).height(*h).build()
            })
        }
        // (one of fewer than ROUND corners a ring its polyhedron, as OpenSCAD draws it and the physics
        // has it: the bands between its rings lofted, joined)
        Node::Sphere { r, n } if *n < super::shape::ROUND && *r > MIN => {
            let rings = n.div_ceil(2);
            let ring = |i: usize| {
                let phi = (180.0 * (i as f64 + 0.5) / rings as f64).to_radians();
                Wire::from_ordered_points((0..*n).map(|k| { let t = (360.0 * k as f64 / *n as f64).to_radians(); v(r * phi.sin() * t.cos(), r * phi.sin() * t.sin(), r * phi.cos()) })).ok()
            };
            (0..rings).map(ring).collect::<Option<Vec<_>>>().and_then(|w| w.windows(2).map(|p| Shape::from(Solid::loft([&p[0], &p[1]]))).reduce(|a, b| a.union(&b).into()))
        }
        Node::Sphere { r, .. } if *r > MIN => Some(Shape::sphere(*r).build()),
        Node::Extrude { outline, h, .. } if *h > MIN => outline_solid(outline, Sweep::Up(*h)),
        // (OpenSCAD's: its outline's x the radius, its y up, turned about z from x; by none: nothing,
        // OpenCascade throws there, which aborts the app)
        Node::Revolve { outline, angle, .. } if angle.abs() > 1e-9 => outline_solid(outline, Sweep::Turn((angle.abs() < 360.0).then_some(*angle))),
        _ => None,
    })
}

/// How an outline becomes a solid: along z by a height (its x and y in the plane z = 0), or turned
/// about z by an angle (degrees; all round: none), its x the radius and its y up (in the plane y = 0).
#[derive(Clone, Copy)]
enum Sweep {
    Up(f64),
    Turn(Option<f64>),
}

impl Sweep {
    fn at(self, p: [f64; 2]) -> DVec3 {
        match self {
            Sweep::Up(_) => DVec3::new(p[0], p[1], 0.0),
            Sweep::Turn(_) => DVec3::new(p[0], 0.0, p[1]),
        }
    }

    fn normal(self) -> DVec3 {
        match self {
            Sweep::Up(_) => DVec3::Z,
            Sweep::Turn(_) => DVec3::NEG_Y,
        }
    }

    fn sweep(self, f: &Face) -> Shape {
        match self {
            Sweep::Up(h) => f.extrude(DVec3::new(0.0, 0.0, h)).into(),
            Sweep::Turn(a) => f.revolve(DVec3::ZERO, DVec3::Z, a.map(Angle::Degrees)).into(),
        }
    }
}

/// An outline swept: each circle and polygon of it swept on its own, its unions, differences and
/// intersections those of the solids (a sweep's of a boolean the boolean's of the sweeps); none of
/// an empty one.
fn outline_solid(o: &Outline, how: Sweep) -> Option<Shape> {
    let all = |os: &[Outline]| os.iter().map(|x| outline_solid(x, how)).collect::<Vec<_>>();
    let polygons = |r: &Region| faces(r, |p| how.at(p)).iter().map(|f| how.sweep(f)).reduce(|a, b| a.union(&b).into());
    match o {
        Outline::Circle(c, r) => (*r > MIN).then(|| how.sweep(&Face::from_wire(&Wire::from_edges([&Edge::circle(how.at(*c), how.normal(), *r)])))),
        Outline::Polygons(r) => polygons(r),
        Outline::Union(os) => all(os).into_iter().flatten().reduce(|a, b| a.union(&b).into()),
        Outline::Difference(os) => {
            let mut it = all(os).into_iter();
            let first = it.next().flatten()?;
            Some(it.flatten().fold(first, |a, b| a.subtract(&b).into()))
        }
        Outline::Intersection(os) => {
            let parts = all(os);
            if parts.iter().any(Option::is_none) {
                return None;
            }
            parts.into_iter().flatten().reduce(|a, b| a.intersect(&b).into())
        }
        Outline::Offset(x, d, round, of, own) => {
            // (OpenCascade's offset of one face of one wire, its top face of a slab of it 1 thin;
            // one of holes or more faces, or one whose offset is none or more than one wire (shrunk to
            // nothing, split, a gap closed): its polygons. OpenCascade throws there, which aborts the app)
            if !matches!(&of[..], [s] if s.len() == 1) || !matches!(&own[..], [s] if s.len() == 1) {
                return polygons(own);
            }
            if d.abs() <= MIN {
                return outline_solid(x, how);
            }
            // (its top one face: a union's coplanar faces OpenCascade's fuse leaves apart merged; still
            // more than one: its polygons, not one of them grown)
            let slab = outline_solid(x, Sweep::Up(1.0))?.clean();
            let mut tops = slab.faces().filter(|f| {
                let c = f.center_of_mass();
                (c.z - 1.0).abs() < 1e-6 && f.normal_at(c).z > 0.99
            });
            let (Some(top), None) = (tops.next(), tops.next()) else { return polygons(own) };
            let grown = top.offset(*d, if *round { JoinType::Arc } else { JoinType::Intersection });
            // (back into the sweep's plane: down by its own height, turned into y = 0 for a turn; not by
            // 1: a circle's grown face OpenCascade puts at 2, the top face's place taken twice)
            let z = grown.center_of_mass().z;
            let placed = Shape::from(grown).translated(DVec3::new(0.0, 0.0, -z));
            let placed = if matches!(how, Sweep::Turn(_)) { placed.rotated(DVec3::X, std::f64::consts::FRAC_PI_2) } else { placed };
            let face = placed.faces().next()?;
            Some(how.sweep(&face))
        }
        Outline::Hull(os, own) => {
            // (circles of one radius: their hull exact, its sides tangent to them; polygons only: their
            // hull's polygon itself; else its polygons)
            // (a `for`'s circles, its union, each one: `hull() for (x = …) translate([x, 0]) circle(r)`)
            fn circles(o: &Outline, out: &mut Vec<([f64; 2], f64)>) -> bool {
                match o {
                    Outline::Circle(c, r) => (out.push((*c, *r)), true).1,
                    Outline::Union(os) => os.iter().all(|x| circles(x, out)),
                    _ => false,
                }
            }
            let mut found = vec![];
            match os.iter().all(|x| circles(x, &mut found)).then_some(found) {
                Some(cs) if !cs.is_empty() && cs.iter().all(|c| (c.1 - cs[0].1).abs() < 1e-12) => match circles_hull(&cs.iter().map(|c| c.0).collect::<Vec<_>>(), cs[0].1, |p| how.at(p), how.normal()) {
                    Some(f) => Some(how.sweep(&f)),
                    None => polygons(own),
                },
                _ => polygons(own),
            }
        }
    }
}

/// The hull of circles of radius `r` about `centres` as a face: a circle, or its centres' hull grown
/// by `r`, a tangent along each side, an arc at each corner. None where a radius or an arc is under
/// MIN (OpenCascade throws at an edge of no length, which aborts the app).
fn circles_hull(centres: &[[f64; 2]], r: f64, at: impl Fn([f64; 2]) -> DVec3, normal: DVec3) -> Option<Face> {
    // (centres within MIN of each other one: float noise, `translate([0.1 + 0.2 - 0.3, 0])`)
    let mut cs: Vec<[f64; 2]> = vec![];
    for c in centres {
        if cs.iter().all(|d| (d[0] - c[0]).hypot(d[1] - c[1]) > MIN) {
            cs.push(*c);
        }
    }
    if r <= MIN || cs.is_empty() {
        return None;
    }
    let h = super::shape::hull_points(cs);
    if h.len() < 2 {
        return Some(Face::from_wire(&Wire::from_edges([&Edge::circle(at(h[0]), normal, r)])));
    }
    let n = h.len();
    // (each side's outward normal: right of a counter-clockwise side)
    let out: Vec<[f64; 2]> = (0..n).map(|i| {
        let (a, b) = (h[i], h[(i + 1) % n]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        [(b[1] - a[1]) / l, -(b[0] - a[0]) / l]
    }).collect();
    let off = |p: [f64; 2], d: [f64; 2]| at([p[0] + r * d[0], p[1] + r * d[1]]);
    let mut edges = vec![];
    for i in 0..n {
        let (a, b, j) = (h[i], h[(i + 1) % n], (i + 1) % n);
        edges.push(Edge::segment(off(a, out[i]), off(b, out[i])));
        // (the arc at b from this side's to the next's, through its middle: two centres, half a turn)
        let (u, w) = (out[i], out[j]);
        // (a corner all but straight: an arc of no length)
        if r * (u[0] - w[0]).hypot(u[1] - w[1]) <= MIN {
            return None;
        }
        let mid = [u[0] + w[0], u[1] + w[1]];
        let l = mid[0].hypot(mid[1]);
        let m = if l > 1e-9 { [mid[0] / l, mid[1] / l] } else { let d = [b[0] - a[0], b[1] - a[1]]; let k = d[0].hypot(d[1]); [d[0] / k, d[1] / k] };
        edges.push(Edge::arc(off(b, u), off(b, m), off(b, w)));
    }
    Some(Face::from_wire(&Wire::from_edges(edges.iter())))
}

/// The hull of cylinders along one axis (parallel, a slot's), of one radius and one length, by `m`
/// (their bases in one plane across it): their circles' hull swept along it, exact, and that axis's frame; none of
/// other shapes.
fn coaxial_hull(cs: &[Node], m: &M4) -> Result<Option<(Shape, M4)>, String> {
    // (each a cylinder under transforms and colours: its base's centre, its axis, its radius, its
    // base's corners as OpenSCAD draws them)
    fn cylinder(n: &Node, m: &M4) -> Option<(DVec3, DVec3, f64, Vec<DVec3>)> {
        match n {
            Node::Transform(t, c) => cylinder(c, &mul(m, t)),
            Node::Color(_, c) => cylinder(c, m),
            Node::Cylinder { h, r1, r2, n } if (r1 - r2).abs() < 1e-12 && *h > 0.0 => {
                let p = |x: f64, y: f64, z: f64| DVec3::new(m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3], m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3], m[2][0] * x + m[2][1] * y + m[2][2] * z + m[2][3]);
                let (base, top, rim) = (p(0.0, 0.0, 0.0), p(0.0, 0.0, *h), p(*r1, 0.0, 0.0));
                let axis = top - base;
                // (round: x and y of its frame the same length, at right angles to its axis)
                let (ex, ey) = (p(1.0, 0.0, 0.0) - base, p(0.0, 1.0, 0.0) - base);
                // (as near as a turn, super::shape::SIMILAR: a placement written with six decimals)
                let k = super::shape::SIMILAR;
                let corners = (0..*n).map(|i| { let t = (360.0 * i as f64 / *n as f64).to_radians(); p(r1 * t.cos(), r1 * t.sin(), 0.0) }).collect();
                ((ex.length() - ey.length()).abs() < k * ex.length() && ex.dot(ey).abs() < k * ex.length_squared() && ex.dot(axis).abs() < k * ex.length() * axis.length()).then_some((base, axis, (rim - base).length(), corners))
            }
            _ => None,
        }
    }
    // (a hull's children's unions, a `for`'s, its parts each; through any transforms around them,
    // `translate(…) rotate(…) for (…) cylinder(…)`)
    fn flat<'n>(n: &'n Node, m: &M4, out: &mut Vec<(&'n Node, M4)>) {
        match n {
            Node::Union(cs) => cs.iter().for_each(|c| flat(c, m, out)),
            Node::Transform(t, c) => flat(c, &mul(m, t), out),
            Node::Color(_, c) => flat(c, m, out),
            n => out.push((n, *m)),
        }
    }
    let mut parts = vec![];
    cs.iter().for_each(|c| flat(c, m, &mut parts));
    let Some(cyl) = parts.iter().map(|(c, m)| cylinder(c, m)).collect::<Option<Vec<_>>>() else { return Ok(None) };
    let Some(&(b0, axis, r, _)) = cyl.first() else { return Ok(None) };
    if axis.length() <= MIN {
        return Ok(None);
    }
    let a = axis.normalize();
    let k = super::shape::SIMILAR;
    if !cyl.iter().all(|(b, x, q, _)| (*x - axis).length() < k * axis.length() && (q - r).abs() < k * r && (*b - b0).dot(a).abs() < k * (axis.length() + (*b - b0).length())) {
        return Ok(None);
    }
    let u = a.any_orthonormal_vector();
    let v = a.cross(u);
    let plane = |q: DVec3| [(q - b0).dot(u), (q - b0).dot(v)];
    // (one of fewer than ROUND corners among them: the hull of their polygons, as OpenSCAD draws it,
    // not round)
    let face = if cyl.iter().any(|c| c.3.len() < super::shape::ROUND) {
        let hull = super::shape::hull_points(cyl.iter().flat_map(|c| c.3.iter().map(|q| plane(*q))).collect());
        faces(&vec![vec![hull]], |p| DVec3::new(p[0], p[1], 0.0)).into_iter().next()
    } else {
        circles_hull(&cyl.iter().map(|c| plane(c.0)).collect::<Vec<_>>(), r, |p| DVec3::new(p[0], p[1], 0.0), DVec3::Z)
    };
    let Some(face) = face else { return Ok(None) };
    let s: Shape = face.extrude(DVec3::new(0.0, 0.0, axis.length())).into();
    let frame: M4 = [[u.x, v.x, a.x, b0.x], [u.y, v.y, a.y, b0.y], [u.z, v.z, a.z, b0.z], [0.0, 0.0, 0.0, 1.0]];
    Ok(Some((placed(s, &frame)?, frame)))
}

/// A region's polygons as faces, each its outer contour and its holes, its points by `at`.
fn faces(region: &Region, at: impl Fn([f64; 2]) -> DVec3) -> Vec<Face> {
    // (a contour's corners on each other left out, one of no area none: OpenCascade throws at an edge
    // of no length or a face of no plane (`square([10, 0])`, a 2D shape turned on edge), which aborts
    // the app)
    let wire = |c: &Vec<[f64; 2]>| {
        let mut p: Vec<[f64; 2]> = vec![];
        for q in c {
            if p.last().is_none_or(|l| (l[0] - q[0]).hypot(l[1] - q[1]) > 1e-6) {
                p.push(*q);
            }
        }
        while p.len() > 1 && (p[0][0] - p[p.len() - 1][0]).hypot(p[0][1] - p[p.len() - 1][1]) <= 1e-6 {
            p.pop();
        }
        let area = (0..p.len()).map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1]).sum::<f64>() / 2.0;
        (p.len() >= 3 && area.abs() > 1e-9).then(|| Wire::from_ordered_points(p.iter().map(|q| at(*q))).ok()).flatten()
    };
    region.iter().filter_map(|s| {
        let outer = wire(s.first()?)?;
        let holes: Vec<Wire> = s[1..].iter().filter_map(wire).collect();
        Some(Face::from_wire_with_holes(&outer, &holes))
    }).collect()
}

/// A solid by a transform: a turn, a scale the same along each axis (negative where it mirrors),
/// a shift; one that scales its axes apart or shears: said.
fn placed(s: Shape, m: &M4) -> Result<Shape, String> {
    let l = [0, 1, 2].map(|i| [m[i][0], m[i][1], m[i][2]]);
    let det = l[0][0] * (l[1][1] * l[2][2] - l[1][2] * l[2][1]) - l[0][1] * (l[1][0] * l[2][2] - l[1][2] * l[2][0]) + l[0][2] * (l[1][0] * l[2][1] - l[1][1] * l[2][0]);
    if det.abs() < 1e-300 {
        return Err("a transform that flattens a shape: no solid".into());
    }
    let k = det.signum() * det.abs().cbrt();
    let r = l.map(|row| row.map(|x| x / k));
    // (a turn: its columns at right angles, of length 1)
    let off = (0..3).flat_map(|i| (0..3).map(move |j| (i, j))).map(|(i, j)| ((0..3).map(|n| r[n][i] * r[n][j]).sum::<f64>() - if i == j { 1.0 } else { 0.0 }).abs()).fold(0.0, f64::max);
    if off > super::shape::SIMILAR {
        return Err("a scale not the same along each axis, or a shear, to STEP or STL: not yet (fabelica#35)".into());
    }
    let mut out = if (k - 1.0).abs() > 1e-12 { s.scaled(DVec3::ZERO, k) } else { s };
    // (its turn as an axis and an angle, by a quaternion: a half turn written with six decimals,
    // its trace a little above -1, is no turn of an axis of nothing (NaN, OpenCascade's mesher
    // spinning without end))
    let (axis, angle) = glam::DQuat::from_mat3(&glam::DMat3::from_cols_array_2d(&[0, 1, 2].map(|j| [r[0][j], r[1][j], r[2][j]]))).normalize().to_axis_angle();
    if angle > 1e-12 {
        out = out.rotated(axis, angle);
    }
    let t = DVec3::new(m[0][3], m[1][3], m[2][3]);
    Ok(if t.length() > 0.0 { out.translated(t) } else { out })
}

/// The solid's faces meshed (mm): its triangles, outward, within `deflection` of its surfaces.
pub(super) fn mesh(s: &Shape, deflection: f64) -> Result<Vec<[[f64; 3]; 3]>, String> {
    let m = s.mesh_with_tolerance(deflection).map_err(|e| e.to_string())?;
    Ok(m.indices.chunks_exact(3).map(|t| t.iter().map(|i| m.vertices[*i].to_array()).collect::<Vec<_>>().try_into().unwrap_or([[0.0; 3]; 3])).collect())
}

/// An OpenSCAD file (its `defines`) written as STEP or STL, by `out`'s extension (mm, OpenSCAD's); a
/// STEP file (fabelica#35) as STL, meshed, or as STEP again.
pub fn export(path: &std::path::Path, defines: &[String], out: &std::path::Path) -> Result<String, String> {
    if is_step(path) {
        let s = Shape::read_step(path).map_err(|e| format!("{}: no STEP file OpenCascade reads ({e:?})", path.display()))?;
        write_shape(&s, out)?;
        return Ok(String::new());
    }
    export_text(path, &super::scad::text_of(path)?, defines, out)
}

/// Whether a file is a STEP file, by its name (.step, .stp).
pub fn is_step(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("step") || e.eq_ignore_ascii_case("stp"))
}

/// A STEP file as a binary STL (mm, its unit as OpenCascade converts it; its bodies meshed to 0.1 mm,
/// as a CAD program's STL export), kept in fabelica's data folder by the file's path, size and time:
/// meshed once (fabelica#35). Meshed in a process of its own, this program's `--shape-export`, as an
/// export is: an exception OpenCascade throws, or a mesher that never ends (stopped after 10 minutes),
/// ends that process, not this one.
pub fn step_stl(path: &std::path::Path) -> Result<Vec<u8>, String> {
    use std::hash::{Hash, Hasher};
    let m = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // (as an STL look's 64 MB: its mesh, and a file of more than 256 MB not meshed at all)
    if m.len() > 256 << 20 {
        return Err(format!("{}: {} MB, more than the 256 MB a STEP look may have", path.display(), m.len() >> 20));
    }
    let fits = |b: Vec<u8>| if b.len() > 64 << 20 { Err(format!("{}: its mesh {} MB, more than the 64 MB a look may have", path.display(), b.len() >> 20)) } else { Ok(b) };
    // (named by its file, `<path>-<as it is>`: its size and time, and this fabelica's version, whose reader may
    // take what an older one refused; a new one's keeping removes the file's older ones)
    let hash = |x: &dyn Fn(&mut std::collections::hash_map::DefaultHasher)| { let mut h = std::collections::hash_map::DefaultHasher::new(); x(&mut h); h.finish() };
    let file = format!("{:016x}-", hash(&|h| path.hash(h)));
    let stem = format!("{file}{:016x}", hash(&|h| (m.len(), m.modified().ok(), env!("CARGO_PKG_VERSION")).hash(h)));
    let dir = super::app_data().join("step-meshes");
    let kept = dir.join(format!("{stem}.stl"));
    let older = || for f in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()) {
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.starts_with(&file) && !name.starts_with(&stem) && (name.ends_with(".stl") || name.ends_with(".failed")) {
            let _ = std::fs::remove_file(&f);
        }
    };
    if let Ok(b) = std::fs::read(&kept) {
        return fits(b);
    }
    // (one that did not mesh, as it is now: said again, not meshed again at each run's start)
    let failed = kept.with_extension("failed");
    if let Ok(e) = std::fs::read_to_string(&failed) {
        return Err(e);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // (names of this meshing's own: two of one file at once, a Fixture's and the 3D view's, do not share them)
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let own = format!("{stem}.{}.{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
    let (tmp, said) = (dir.join(format!("{own}.stl")), dir.join(format!("{own}.said")));
    // (a test's binary has no --shape-export: meshed here)
    // (what the meshing itself said, OpenCascade's reading or meshing refused: kept, as the file's answer;
    // not a meshing that did not start, timed out or ended without a word, which may go another time)
    let mut said_so = cfg!(test);
    let done = if cfg!(test) {
        export(path, &[], &tmp).map(|_| ())
    } else {
        (|| {
            let mut child = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?).arg("--shape-export").arg(path).arg("--to").arg(&tmp)
                .env("FABELICA_SAID", &said).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())?;
            let start = std::time::Instant::now();
            let status = loop {
                if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
                    break s;
                }
                if start.elapsed() > std::time::Duration::from_secs(600) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{}: not meshed after 10 minutes, stopped", path.display()));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            };
            let said = std::fs::read_to_string(&said).unwrap_or_default().trim().to_string();
            match (status.success(), said.is_empty()) {
                (true, _) => Ok(()),
                (false, true) => Err(format!("{}: its meshing ended without an error message ({status})", path.display())),
                (false, false) => {
                    said_so = true;
                    Err(said)
                }
            }
        })()
    };
    let _ = std::fs::remove_file(&said);
    if let (Err(e), true) = (&done, said_so) {
        let _ = std::fs::write(&failed, e);
        older();
    }
    // (kept as it was meshed, the other's or this one's: either's mesh the same)
    let kept_now = done.and_then(|()| std::fs::rename(&tmp, &kept).or_else(|e| if kept.is_file() { Ok(()) } else { Err(e) }).map_err(|e| format!("{}: {e}", kept.display())));
    let _ = std::fs::remove_file(&tmp);
    kept_now?;
    older();
    std::fs::read(&kept).map_err(|e| format!("{}: {e}", kept.display())).and_then(fits)
}

/// An OpenSCAD text, a file at `path` (what it includes beside it), written as [export] writes a
/// file: a library part's look, the app's copy of whose file is named to none.
pub fn export_text(path: &std::path::Path, text: &str, defines: &[String], out: &std::path::Path) -> Result<String, String> {
    let (node, notes) = super::scad::evaluate_source(path, text, defines)?;
    // (its tree walked, and let go, on a stack as deep as the one it was made on; the solid made and
    // written there)
    super::scad::deep(move || write(&node, path, out))?;
    Ok(notes.join("\n"))
}

fn write(node: &Node, path: &std::path::Path, out: &std::path::Path) -> Result<(), String> {
    let s = solid(node)?.ok_or_else(|| format!("{}: no 3D shape", path.display()))?;
    write_shape_at(&s, out, 0.01)
}

/// A shape read from a STEP file written by `out`'s extension: STL meshed to 0.1 mm, or STEP.
fn write_shape(s: &Shape, out: &std::path::Path) -> Result<(), String> {
    write_shape_at(s, out, 0.1)
}

/// A shape written as STEP or as STL meshed to `deflection` (mm), by `out`'s extension.
fn write_shape_at(s: &Shape, out: &std::path::Path, deflection: f64) -> Result<(), String> {
    match out.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("step" | "stp") => s.write_step(out).map_err(|e| format!("{}: {e}", out.display()))?,
        Some("stl") => {
            let tris = mesh(s, deflection)?;
            let mut b = vec![0u8; 80];
            b.extend((tris.len() as u32).to_le_bytes());
            for t in &tris {
                for x in super::shape::normal(t).into_iter().chain(t.iter().flatten().copied()) {
                    b.extend((x as f32).to_le_bytes());
                }
                b.extend([0u8; 2]);
            }
            std::fs::write(out, b).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        _ => return Err(format!("{}: to .step, .stp or .stl", out.display())),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::shape::{rotation_xyz, translation, mirroring, mul};

    /// A solid's volume by its mesh (mm3).
    fn volume(s: &Shape) -> f64 {
        mesh(s, 0.001).unwrap().iter().map(|t| {
            let [a, b, c] = t.map(DVec3::from_array);
            a.dot(b.cross(c))
        }).sum::<f64>() / 6.0
    }

    /// A STEP file read (fabelica#35): a plate with a hole written as STEP, read back as an STL's
    /// triangles (mm), kept by its path, size and time; its volume and its extent as the OpenSCAD's,
    /// within the 0.1 mm the mesh is made to; a file of no STEP said.
    #[test]
    fn a_step_file_is_read_as_its_mesh() {
        let dir = std::env::temp_dir().join(format!("fabelica-step-in-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let step = dir.join("plate.step");
        write_shape(&of("difference() { cube([40, 30, 5]); translate([20, 15, -1]) cylinder(d = 10, h = 7, $fn = 64); }"), &step).unwrap();
        assert!(is_step(&step) && is_step(std::path::Path::new("x.STP")) && !is_step(std::path::Path::new("x.stl")));
        let tris = super::super::flow::stl_triangles(&step_stl(&step).unwrap()).unwrap();
        let v: f64 = tris.iter().map(|t| { let [a, b, c] = t.map(|p| DVec3::new(p.x as f64, p.y as f64, p.z as f64)); a.dot(b.cross(c)) }).sum::<f64>() / 6.0;
        let exact = 40.0 * 30.0 * 5.0 - std::f64::consts::PI * 25.0 * 5.0;
        assert!((v - exact).abs() / exact < 0.01, "{v} against {exact}");
        let hi = tris.iter().flatten().fold([f32::MIN; 3], |m, p| [m[0].max(p.x), m[1].max(p.y), m[2].max(p.z)]);
        assert!((hi[0] - 40.0).abs() < 0.01 && (hi[1] - 30.0).abs() < 0.01 && (hi[2] - 5.0).abs() < 0.01, "{hi:?}");
        // (read once: the second time the kept mesh, the same bytes)
        assert_eq!(step_stl(&step).unwrap(), step_stl(&step).unwrap());
        // (a Fixture's File: its triangles in m)
        match super::super::flow::fixture_file("plate.step", 0.0, Some(&dir), &[]).unwrap() {
            super::super::flow::FixtureFile::Triangles(t) => assert!((t.iter().flatten().map(|p| p.x).fold(f32::MIN, f32::max) - 0.04).abs() < 1e-5),
            other => panic!("{other:?}"),
        }
        let bad = dir.join("bad.step");
        std::fs::write(&bad, "ISO-10303-21; not one\n").unwrap();
        assert!(step_stl(&bad).is_err());
        // (the file written anew, another plate: its mesh anew, the old one's gone from the cache)
        let meshes = || std::fs::read_dir(super::super::app_data().join("step-meshes")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "stl")).count();
        let before = meshes();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_shape(&of("cube([50, 30, 5]);"), &step).unwrap();
        let hi = super::super::flow::stl_triangles(&step_stl(&step).unwrap()).unwrap().iter().flatten().fold(f32::MIN, |m, p| m.max(p.x));
        assert!((hi - 50.0).abs() < 0.01 && meshes() == before, "{hi} {} meshes, {before} before", meshes());
        std::fs::remove_dir_all(dir).ok();
    }

    /// An OpenSCAD text's solid.
    fn of(text: &str) -> Shape {
        let path = std::env::temp_dir().join("occ-test.scad");
        let (node, _) = super::super::scad::evaluate_source(&path, text, &[]).unwrap();
        solid(&node).unwrap().unwrap()
    }

    #[test]
    fn an_offset_circle_stays_in_its_plane() {
        // (a circle grown by 1: from z 0 to 5, r 6, not lifted by 1; turned about z, its ring's middle
        // at r 10, not off the plane y = 0 and wider)
        let s = of("linear_extrude(5) offset(delta = 1) circle(5, $fn = 32);");
        let z = mesh(&s, 0.01).unwrap().iter().flatten().map(|p| p[2]).fold((f64::MAX, f64::MIN), |(l, h), z| (l.min(z), h.max(z)));
        assert!(z.0.abs() < 1e-6 && (z.1 - 5.0).abs() < 1e-6, "{z:?}");
        let v = volume(&s);
        assert!((v - std::f64::consts::PI * 36.0 * 5.0).abs() < 1e-3 * v, "{v}");
        let r = mesh(&of("rotate_extrude($fn = 32) translate([10, 0]) offset(r = 1, $fn = 32) circle(2, $fn = 32);"), 0.01).unwrap().iter().flatten().map(|p| p[0].hypot(p[1])).fold(0.0, f64::max);
        assert!((r - 13.0).abs() < 0.01, "{r}");
    }

    #[test]
    fn circles_hulls_offsets_and_slots_are_exact_not_their_fn_corners() {
        let pi = std::f64::consts::PI;
        // (a slot: the hull of two circles r 3, 20 apart, 5 high; $fn 8 a polygon to OpenSCAD, exact here)
        let v = volume(&of("linear_extrude(5) hull() { circle(3, $fn = 8); translate([20, 0]) circle(3, $fn = 8); }"));
        assert!((v - (20.0 * 6.0 + pi * 9.0) * 5.0).abs() < 1e-3 * v, "{v}");
        // (a square 20 grown by r 4: its corners quarter circles)
        let v = volume(&of("linear_extrude(2) offset(r = 4, $fn = 6) square(20, center = true);"));
        assert!((v - (28.0 * 28.0 - (4.0 - pi) * 16.0) * 2.0).abs() < 1e-3 * v, "{v}");
        // (a bracket's slot: the hull of two cylinders along y, as b1-cad writes it, through a plate)
        let v = volume(&of("difference() { cube([40, 6, 20]); hull() for (x = [10, 30]) translate([x, -1, 10]) rotate([-90, 0, 0]) cylinder(d = 4, h = 8, $fn = 12); }"));
        assert!((v - (40.0 * 6.0 * 20.0 - (20.0 * 4.0 + pi * 4.0) * 6.0)).abs() < 1e-3 * v, "{v}");
        // (the same where the bracket is placed by a turn written with six decimals, as b1-cad's are)
        let v = volume(&of("multmatrix([[0.781086, 0.017120, -0.624189, -1692.935157], [0.603948, -0.274600, 0.748226, 977.523548], [-0.158593, -0.961406, -0.224826, 1495.322049], [0, 0, 0, 1]]) difference() { cube([40, 6, 20]); hull() for (x = [10, 30]) translate([x, -1, 10]) rotate([-90, 0, 0]) cylinder(d = 4, h = 8, $fn = 12); }"));
        assert!((v - (40.0 * 6.0 * 20.0 - (20.0 * 4.0 + pi * 4.0) * 6.0)).abs() < 1e-3 * v, "{v}");
        // (a ring turned from a circle: a torus, exact)
        let v = volume(&of("rotate_extrude($fn = 6) translate([10, 0]) circle(2, $fn = 8);"));
        assert!((v - 2.0 * pi * 10.0 * pi * 4.0).abs() < 1e-3 * v, "{v}");
    }

    #[test]
    fn circles_and_cylinders_of_few_corners_are_their_polygons_as_openscad_draws_them() {
        // (a hexagon r 10, 5 high, as a cylinder and as a circle drawn up; a frustum of hexagons 10 to 5)
        let hex = |r: f64| 1.5 * 3f64.sqrt() * r * r;
        let v = volume(&of("cylinder(r = 10, h = 5, $fn = 6);"));
        assert!((v - hex(10.0) * 5.0).abs() < 1e-3 * v, "{v}");
        let v = volume(&of("linear_extrude(5) circle(10, $fn = 6);"));
        assert!((v - hex(10.0) * 5.0).abs() < 1e-3 * v, "{v}");
        let v = volume(&of("cylinder(r1 = 10, r2 = 5, h = 6, $fn = 6);"));
        let (a, b) = (hex(10.0), hex(5.0));
        assert!((v - 2.0 * (a + b + (a * b).sqrt())).abs() < 1e-3 * v, "{v}");
        // (a sphere of 4 corners a ring: OpenSCAD's polyhedron, two rings of 4 at 45 and 135 degrees
        // joined, their square frustums and caps: 1414.2, not a ball's 4189)
        let v = volume(&of("sphere(10, $fn = 4);"));
        assert!((v - 1414.2).abs() < 0.1, "{v}");
    }

    #[test]
    fn an_offset_union_a_rounded_half_turn_and_a_hull_of_hexagons_as_openscad_has_them() {
        let pi = std::f64::consts::PI;
        // (an L of two squares grown by r 1: its whole outline, not one of its top's faces)
        let v = volume(&of("linear_extrude(2) offset(r = 1) union() { square([20, 5]); square([5, 20]); }"));
        let want = (175.0 + 80.0 + 5.0 * pi / 4.0 - 1.0) * 2.0;
        assert!((v - want).abs() < 1e-3 * want, "{v} {want}");
        // (a half-turn about (1, 1, 1) written with six decimals: the cube where it turns to)
        let s = of("multmatrix([[-0.333333, 0.666667, 0.666667, 0], [0.666667, -0.333333, 0.666667, 0], [0.666667, 0.666667, -0.333333, 0], [0, 0, 0, 1]]) cube([10, 20, 30]);");
        let (mut v, mut c) = (0.0, DVec3::ZERO);
        for t in mesh(&s, 0.001).unwrap() {
            let [a, b, d] = t.map(DVec3::from_array);
            let det = a.dot(b.cross(d));
            v += det / 6.0;
            c += (a + b + d) * det / 24.0;
        }
        let n = DVec3::ONE.normalize();
        let want = 2.0 * n * n.dot(DVec3::new(5.0, 10.0, 15.0)) - DVec3::new(5.0, 10.0, 15.0);
        assert!((v - 6000.0).abs() < 0.1 && (c / v - want).length() < 0.01, "{v} {:?} {want:?}", c / v);
        // (the hull of two hexagonal cylinders: a hexagon's hull, not a round slot)
        let v = volume(&of("hull() for (x = [0, 20]) translate([x, 0, 0]) cylinder(r = 5, h = 2, $fn = 6);"));
        let want = (1.5 * 3f64.sqrt() * 25.0 + 20.0 * 5.0 * 3f64.sqrt()) * 2.0;
        assert!((v - want).abs() < 1e-3 * want, "{v} {want}");
    }

    #[test]
    fn lengths_of_float_noise_are_none_not_an_abort() {
        // (a box of noise's height, a cone's tip of noise, circles of a hull on each other: none of
        // them OpenCascade's to throw at, which aborts the app; the cone and a cylinder of r 3 left)
        // (and a cone of radii 1e-9 apart, a cylinder: OpenCascade's cone of no angle throws)
        let v = volume(&of("cube([10, 10, 0.1 + 0.2 - 0.3]);\ntranslate([40, 0, 0]) cylinder(h = 5, r1 = 2, r2 = 1e-9);\nlinear_extrude(5) hull() { circle(3); translate([1e-12, 0]) circle(3); }\ntranslate([80, 0, 0]) cylinder(h = 5, r1 = 3, r2 = 3 + 1e-9);\n"));
        let pi = std::f64::consts::PI;
        assert!((v - (pi * 4.0 * 5.0 / 3.0 + 2.0 * pi * 9.0 * 5.0)).abs() < 1e-3 * v, "{v}");
    }

    #[test]
    fn a_plate_with_holes_turned_and_mirrored_is_an_exact_solid_and_its_step() {
        // (the plate 80 x 40 x 5 less two holes D6, turned and mirrored: its volume exact (its holes
        // cylinders, not polygons), wherever it is placed)
        let plate = Node::Difference(vec![
            Node::Cube([80.0, 40.0, 5.0]),
            Node::Transform(translation([15.0, 20.0, -1.0]), Box::new(Node::Cylinder { h: 7.0, r1: 3.0, r2: 3.0, n: 8 })),
            Node::Transform(translation([65.0, 20.0, -1.0]), Box::new(Node::Cylinder { h: 7.0, r1: 3.0, r2: 3.0, n: 8 })),
        ]);
        let want = 80.0 * 40.0 * 5.0 - 2.0 * std::f64::consts::PI * 9.0 * 5.0;
        // (a turn as a multmatrix written with six decimals, as b1-cad's assembly writes them)
        let mut six = rotation_xyz([12.0, -70.0, 33.0]);
        six.iter_mut().flatten().for_each(|x| *x = (*x * 1e6).round() / 1e6);
        for m in [super::super::shape::IDENTITY, mul(&translation([10.0, -5.0, 3.0]), &rotation_xyz([30.0, 45.0, 60.0])), mul(&rotation_xyz([0.0, 0.0, 90.0]), &mirroring([1.0, 0.0, 0.0])), six] {
            let s = solid(&Node::Transform(m, Box::new(plate.clone()))).unwrap().unwrap();
            let v = volume(&s);
            assert!((v - want).abs() < 0.01 * want / 100.0, "{v} {want}");
        }
        // (its STEP: two cylinders among its faces)
        let dir = std::env::temp_dir().join(format!("fabelica-occ-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = solid(&plate).unwrap().unwrap();
        s.write_step(dir.join("plate.step")).unwrap();
        let text = std::fs::read_to_string(dir.join("plate.step")).unwrap();
        assert_eq!(text.matches("CYLINDRICAL_SURFACE").count(), 2, "its holes exact");
        std::fs::remove_dir_all(&dir).ok();
    }
}
