// Fabelica's own model of shapes (fabelica#35): a tree of what a shape is (a cube, a cylinder, an
// outline extruded, a difference of them), not its triangles. Read from an OpenSCAD file (scad.rs);
// to the physics (Rapier) as the native shapes it has: a cube a cuboid, a cylinder a cylinder, a
// sphere a ball, a hull one convex shape, an extruded outline its convex pieces as prisms, exact.
// A difference or an intersection is cut in slabs across the axis of the fewest heights where its
// sections change, each slab's section worked out in 2D (polygons with holes, i_overlay) and split
// into convex polygons, each a prism (convex.rs's way, from the shapes instead of triangles): exact
// where faces stand or lie along that axis (a plate's holes, a rail's slots), within TOL on a slope.
// 2D shapes are worked out where they are made: polygons with holes, outer ones counter-clockwise.

use super::convex::{convex_polygons, TOL};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::simplify::SimplifyShape;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error as ManifoldError, MeshGL64, OpType};
use rapier3d::prelude::{Pose, Rotation, SharedShape, Vector};

/// A transform: a 4 x 4 matrix, rows, of OpenSCAD's `multmatrix`.
pub(super) type M4 = [[f64; 4]; 4];
pub(super) const IDENTITY: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// A 2D shape: polygons, each its outer contour (counter-clockwise) and its holes (clockwise).
pub(super) type Region = Vec<Vec<Vec<[f64; 2]>>>;

/// A 2D shape as it is written, for an exact solid (fabelica#35; occ.rs): a circle a circle, not its
/// `$fn` corners; its transforms in its leaves. Where it cannot be exact (a scale that is not the
/// same along x and y, a chamfer), its polygons.
#[derive(Clone, Debug)]
pub(super) enum Outline {
    Circle([f64; 2], f64),
    Polygons(Region),
    Union(Vec<Outline>),
    Difference(Vec<Outline>),
    Intersection(Vec<Outline>),
    /// grown by this (round: `r`, else `delta`), the polygons it is of and its own beside (a hole in
    /// what it grows: not exact, its own polygons)
    Offset(Box<Outline>, f64, bool, Region, Region),
    /// its polygons beside (circles of another radius among them: not exact)
    Hull(Vec<Outline>, Region),
}

/// How near a transform's axes are to right angles and one length, to be taken for a turn (and a
/// scale): a multmatrix written with six decimals (b1-cad's assembly.py) is so only to about 1e-6
pub(super) const SIMILAR: f64 = 1e-5;

impl Outline {
    /// By a transform's part in the plane: a turn, a mirror, a scale the same along x and y, a shift;
    /// none where it scales x and y apart or shears.
    pub(super) fn transformed(&self, m: &M4) -> Option<Outline> {
        let (a, b, c, d) = (m[0][0], m[0][1], m[1][0], m[1][1]);
        let s = (a * d - b * c).abs().sqrt();
        if s == 0.0 || (a * a + c * c - s * s).abs() > SIMILAR * s * s || (b * b + d * d - s * s).abs() > SIMILAR * s * s || (a * b + c * d).abs() > SIMILAR * s * s {
            return None;
        }
        let at = |p: [f64; 2]| [a * p[0] + b * p[1] + m[0][3], c * p[0] + d * p[1] + m[1][3]];
        let all = |os: &[Outline]| os.iter().map(|o| o.transformed(m)).collect::<Option<Vec<_>>>();
        Some(match self {
            Outline::Circle(p, r) => Outline::Circle(at(*p), r * s),
            Outline::Polygons(r) => Outline::Polygons(transform2(r, m)),
            Outline::Union(os) => Outline::Union(all(os)?),
            Outline::Difference(os) => Outline::Difference(all(os)?),
            Outline::Intersection(os) => Outline::Intersection(all(os)?),
            Outline::Offset(o, d, round, r, q) => Outline::Offset(Box::new(o.transformed(m)?), d * s, *round, transform2(r, m), transform2(q, m)),
            Outline::Hull(os, r) => Outline::Hull(all(os)?, transform2(r, m)),
        })
    }
}

/// A 3D shape, in its own frame, as OpenSCAD makes it.
#[derive(Clone, Debug)]
pub(super) enum Node {
    /// from the origin to `size`
    Cube([f64; 3]),
    /// along z from 0 to `h`, its radius `r1` there and `r2` here; `n` corners as OpenSCAD draws it
    Cylinder { h: f64, r1: f64, r2: f64, n: usize },
    Sphere { r: f64, n: usize },
    /// its faces as point indices, outward counter-clockwise
    Polyhedron { points: Vec<[f64; 3]>, faces: Vec<Vec<usize>> },
    /// an outline along z from 0 to `h` (its polygons; as written)
    Extrude { region: Region, h: f64, outline: Outline },
    /// an outline in x (the radius) and y (up), turned about the y axis's image, z, by `angle` degrees
    /// from x, in `n` steps
    Revolve { region: Region, angle: f64, n: usize, outline: Outline },
    Transform(M4, Box<Node>),
    Union(Vec<Node>),
    Difference(Vec<Node>),
    Intersection(Vec<Node>),
    Hull(Vec<Node>),
    Minkowski(Vec<Node>),
    /// its faces' colour (sRGB, 0 to 1); one inside another's the outer one's, as OpenSCAD draws it
    Color([f32; 4], Box<Node>),
}

pub(super) fn translation(v: [f64; 3]) -> M4 {
    let mut m = IDENTITY;
    (m[0][3], m[1][3], m[2][3]) = (v[0], v[1], v[2]);
    m
}

pub(super) fn scaling(v: [f64; 3]) -> M4 {
    let mut m = IDENTITY;
    (m[0][0], m[1][1], m[2][2]) = (v[0], v[1], v[2]);
    m
}

/// OpenSCAD's `rotate([x, y, z])`: about x, then y, then z (degrees).
pub(super) fn rotation_xyz(a: [f64; 3]) -> M4 {
    let r = |axis: usize, t: f64| {
        let (s, c) = t.to_radians().sin_cos();
        // (exact at multiples of 90 degrees: a cube turned stays a cuboid, not off by 1e-16)
        let (s, c) = if (t % 90.0).abs() < 1e-12 { (s.round(), c.round()) } else { (s, c) };
        let mut m = IDENTITY;
        let (i, j) = [(1, 2), (2, 0), (0, 1)][axis];
        (m[i][i], m[i][j], m[j][i], m[j][j]) = (c, -s, s, c);
        m
    };
    mul(&r(2, a[2]), &mul(&r(1, a[1]), &r(0, a[0])))
}

/// `rotate(a, v)`: by `angle` degrees about the axis `v`.
pub(super) fn rotation_about(v: [f64; 3], angle: f64) -> M4 {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if n == 0.0 {
        return IDENTITY;
    }
    let (x, y, z) = (v[0] / n, v[1] / n, v[2] / n);
    let (s, c) = angle.to_radians().sin_cos();
    let t = 1.0 - c;
    [[t * x * x + c, t * x * y - s * z, t * x * z + s * y, 0.0], [t * x * y + s * z, t * y * y + c, t * y * z - s * x, 0.0], [t * x * z - s * y, t * y * z + s * x, t * z * z + c, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// `mirror(v)`: across the plane through the origin of normal `v`.
pub(super) fn mirroring(v: [f64; 3]) -> M4 {
    let n2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if n2 == 0.0 {
        return IDENTITY;
    }
    let mut m = IDENTITY;
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] -= 2.0 * v[i] * v[j] / n2;
        }
    }
    m
}

pub(super) fn mul(a: &M4, b: &M4) -> M4 {
    let mut m = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            m[i][j] = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

fn apply(m: &M4, p: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}

fn det3(m: &M4) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

// ---- 2D ----

/// Contours as one shape, inside where a ray from a point crosses them an odd number of times (a
/// polygon's paths, as OpenSCAD fills them).
pub(super) fn even_odd(contours: Vec<Vec<[f64; 2]>>) -> Region {
    contours.simplify_shape(FillRule::EvenOdd)
}

/// Shapes as one, each counter-clockwise outside (as they are made).
pub(super) fn union2(rs: Vec<Region>) -> Region {
    let all: Vec<Vec<[f64; 2]>> = rs.into_iter().flatten().flatten().collect();
    all.simplify_shape(FillRule::NonZero)
}

/// The first shape less the others.
pub(super) fn difference2(mut rs: Vec<Region>) -> Region {
    if rs.is_empty() {
        return vec![];
    }
    let first = rs.remove(0);
    if rs.is_empty() {
        return first;
    }
    let rest = union2(rs);
    first.overlay(&rest, OverlayRule::Difference, FillRule::NonZero)
}

/// Where all shapes are.
pub(super) fn intersection2(rs: Vec<Region>) -> Region {
    let mut it = rs.into_iter();
    let Some(mut acc) = it.next() else { return vec![] };
    for r in it {
        acc = acc.overlay(&r, OverlayRule::Intersect, FillRule::NonZero);
    }
    acc
}

/// A shape by a transform's part in the plane (a mirrored one turned the right way round again).
pub(super) fn transform2(r: &Region, m: &M4) -> Region {
    let t: Region = r.iter().map(|s| s.iter().map(|c| c.iter().map(|p| [m[0][0] * p[0] + m[0][1] * p[1] + m[0][3], m[1][0] * p[0] + m[1][1] * p[1] + m[1][3]]).collect()).collect()).collect();
    if m[0][0] * m[1][1] - m[0][1] * m[1][0] < 0.0 { union2(vec![t]) } else { t }
}

/// The convex hull of points, counter-clockwise (Andrew's monotone chain), none in a line.
pub(super) fn hull_points(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut h: Vec<[f64; 2]> = vec![];
    for pass in 0..2 {
        let start = h.len();
        let it: Box<dyn Iterator<Item = &[f64; 2]>> = if pass == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) };
        for &q in it {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
    }
    h
}

pub(super) fn hull2(rs: &[Region]) -> Region {
    let h = hull_points(rs.iter().flatten().flatten().flatten().copied().collect());
    if h.len() < 3 { vec![] } else { vec![vec![h]] }
}

/// A Minkowski sum's corners' sums at most: more an error, not allocated (aborting the app), as a
/// sphere's corners are bounded (scad.rs).
pub(super) const SUMS: usize = 20_000_000;

/// The Minkowski sum of convex shapes (each one contour, convex): the hull of their corners' sums;
/// an error where one is not, or where their sums are more than SUMS.
pub(super) fn minkowski2(rs: &[Region]) -> Result<Region, String> {
    let not = || "minkowski of 2D shapes not both convex: not yet (fabelica#35)".to_string();
    let mut acc: Vec<[f64; 2]> = vec![[0.0, 0.0]];
    for r in rs {
        let [s] = &r[..] else { return Err(not()) };
        let [c] = &s[..] else { return Err(not()) };
        if hull_points(c.clone()).len() != c.len() {
            return Err(not());
        }
        if acc.len().saturating_mul(c.len()) > SUMS {
            return Err(format!("minkowski: {} corners times {}, more than {SUMS} sums ($fn, $fa, $fs)", acc.len(), c.len()));
        }
        acc = hull_points(acc.iter().flat_map(|a| c.iter().map(move |b| [a[0] + b[0], a[1] + b[1]])).collect());
    }
    if acc.len() >= 3 { Ok(vec![vec![acc]]) } else { Err(not()) }
}

/// How `offset` joins its sides at a corner.
pub(super) enum Join {
    /// `r`: round, in this many steps a full turn
    Round(usize),
    /// `delta`: sharp
    Miter,
    /// `delta` with `chamfer`: cut
    Chamfer,
}

/// A shape grown by `d` (shrunk where negative).
pub(super) fn offset2(r: &Region, d: f64, join: Join) -> Region {
    if d == 0.0 {
        return r.clone();
    }
    let join = match join {
        Join::Round(n) => LineJoin::Round(std::f64::consts::TAU / n.max(3) as f64),
        Join::Miter => LineJoin::Miter(0.01 * std::f64::consts::PI),
        Join::Chamfer => LineJoin::Bevel,
    };
    let style = OutlineStyle::new(d).line_join(join);
    union2(r.iter().map(|s| s.outline(&style)).collect())
}

// ---- 3D: the physics ----

/// What [pieces] made of a shape: native shapes (cuboids, cylinders, cones, balls), convex hulls,
/// prisms of extruded outlines, prisms of slabs of differences and intersections, pieces of meshes
/// (polyhedra, imported STL, convex.rs).
#[derive(Debug, Default, PartialEq)]
pub(super) struct Made {
    pub native: usize,
    pub hulls: usize,
    pub prisms: usize,
    pub slabs: usize,
    pub mesh: usize,
}

impl Made {
    pub(super) fn say(&self) -> String {
        [(self.native, "native (cuboids, cylinders, cones, balls)"), (self.hulls, "convex hulls"), (self.prisms, "prisms of outlines"), (self.slabs, "prisms of differences and intersections"), (self.mesh, "pieces of polyhedra")].iter().filter(|x| x.0 > 0).map(|(n, w)| format!("{n} {w}")).collect::<Vec<_>>().join(", ")
    }
}

/// A shape's leaves, each with its transform (the tree's frame to the shape's), m.
#[derive(Clone)]
enum Tree {
    Leaf(Leaf),
    Union(Vec<Tree>),
    Diff(Vec<Tree>),
    Inter(Vec<Tree>),
    /// a difference or an intersection in the frame it is written in (its parts along its axes, as a
    /// file draws them, not across a frame turned by a fraction of a degree: cut there in few slabs),
    /// its pieces by this transform where they go
    Frame(M4, Box<Tree>),
}

#[derive(Clone)]
enum Leaf {
    Cube([f64; 3], M4),
    Cylinder { h: f64, r1: f64, r2: f64, n: usize, m: M4 },
    Sphere { r: f64, n: usize, m: M4 },
    Prism(Region, f64, M4),
    Revolve(Region, f64, usize, M4),
    /// a convex hull of these points (the frame's)
    Hull(Vec<[f64; 3]>),
    /// triangles (the frame's)
    Mesh(Vec<[[f64; 3]; 3]>),
}

/// The tree of `node`, each leaf by `m`; a difference's or an intersection's (not one inside another)
/// in its own frame, in `unit`s (m per the file's unit).
fn tree(node: &Node, m: &M4, unit: f64, inside: bool) -> Result<Tree, String> {
    let sub = |c: &Node, m: &M4| tree(c, m, unit, inside);
    Ok(match node {
        Node::Cube(s) => Tree::Leaf(Leaf::Cube(*s, *m)),
        Node::Cylinder { h, r1, r2, n } => Tree::Leaf(Leaf::Cylinder { h: *h, r1: *r1, r2: *r2, n: *n, m: *m }),
        Node::Sphere { r, n } => Tree::Leaf(Leaf::Sphere { r: *r, n: *n, m: *m }),
        Node::Polyhedron { points, faces } => {
            let p: Vec<[f64; 3]> = points.iter().map(|q| apply(m, *q)).collect();
            // (a face a fan from its first corner; turned the other way where m mirrors)
            let flip = det3(m) < 0.0;
            Tree::Leaf(Leaf::Mesh(faces.iter().flat_map(|f| (1..f.len().saturating_sub(1)).map(move |i| (f[0], f[i], f[i + 1]))).map(|(a, b, c)| if flip { [p[a], p[c], p[b]] } else { [p[a], p[b], p[c]] }).collect()))
        }
        Node::Extrude { region, h, .. } => Tree::Leaf(Leaf::Prism(region.clone(), *h, *m)),
        Node::Revolve { region, angle, n, .. } => Tree::Leaf(Leaf::Revolve(region.clone(), *angle, *n, *m)),
        Node::Transform(t, c) => sub(c, &mul(m, t))?,
        Node::Color(_, c) => sub(c, m)?,
        Node::Union(cs) => Tree::Union(cs.iter().map(|c| sub(c, m)).collect::<Result<_, _>>()?),
        Node::Difference(cs) | Node::Intersection(cs) => {
            let (local, to) = if inside { (*m, IDENTITY) } else { (scaling([unit; 3]), mul(m, &scaling([1.0 / unit; 3]))) };
            let parts = cs.iter().map(|c| tree(c, &local, unit, true)).collect::<Result<_, _>>()?;
            let t = if matches!(node, Node::Difference(_)) { Tree::Diff(parts) } else { Tree::Inter(parts) };
            if inside { t } else { Tree::Frame(to, Box::new(t)) }
        }
        Node::Hull(cs) => {
            let mut pts = vec![];
            for c in cs {
                points(&sub(c, m)?, &mut pts).map_err(|e| format!("hull of {e}"))?;
            }
            Tree::Leaf(Leaf::Hull(pts))
        }
        Node::Minkowski(cs) => {
            // (convex shapes: the hull of their corners' sums; a hull's own corners, so that a
            // cube's sum with a sphere is not a million points)
            let mut acc: Vec<[f64; 3]> = vec![apply(m, [0.0; 3])];
            let origin = apply(m, [0.0; 3]);
            for c in cs {
                let mut pts = vec![];
                points(&sub(c, m)?, &mut pts).map_err(|e| format!("minkowski of {e}"))?;
                if !is_convex(c) {
                    return Err("minkowski of shapes not convex: not yet (fabelica#35)".into());
                }
                let corners = hull_corners(&pts);
                // (their sums bounded: two fine spheres' not allocated, which would abort the app)
                if acc.len().saturating_mul(corners.len()) > SUMS {
                    return Err(format!("minkowski: {} corners times {}, more than {SUMS} sums ($fn, $fa, $fs)", acc.len(), corners.len()));
                }
                acc = hull_corners(&acc.iter().flat_map(|a| corners.iter().map(move |b| [a[0] + b[0] - origin[0], a[1] + b[1] - origin[1], a[2] + b[2] - origin[2]])).collect::<Vec<_>>());
            }
            Tree::Leaf(Leaf::Hull(acc))
        }
    })
}

/// Whether a node is convex as it is made: a cube, a cylinder, a sphere, a hull, a convex outline
/// extruded, a Minkowski sum of convex ones, one of those transformed.
fn is_convex(n: &Node) -> bool {
    match n {
        Node::Cube(_) | Node::Cylinder { .. } | Node::Sphere { .. } | Node::Hull(_) => true,
        Node::Transform(_, c) | Node::Color(_, c) => is_convex(c),
        Node::Union(cs) => matches!(&cs[..], [c] if is_convex(c)),
        Node::Minkowski(cs) => cs.iter().all(is_convex),
        Node::Extrude { region, .. } => matches!(&region[..], [s] if s.len() == 1 && hull_points(s[0].clone()).len() == s[0].len()),
        _ => false,
    }
}

/// The hull of points: its corners and its triangles (Parry's), found with the points' box made a
/// cube (Parry takes a slab half a millimetre thin and half a metre long for flat and makes none: a
/// rod's slabs lost; a hull's are the same of any box).
fn hull_of(pts: &[[f64; 3]]) -> Option<(Vec<[f64; 3]>, Vec<[u32; 3]>)> {
    let (lo, hi) = pts.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(l, h), q| ([0, 1, 2].map(|i| l[i].min(q[i])), [0, 1, 2].map(|i| h[i].max(q[i]))));
    let (mid, half) = ([0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0), [0, 1, 2].map(|i| ((hi[i] - lo[i]) / 2.0).max(1e-300)));
    let v: Vec<Vector> = pts.iter().map(|p| Vector::new(((p[0] - mid[0]) / half[0]) as f32, ((p[1] - mid[1]) / half[1]) as f32, ((p[2] - mid[2]) / half[2]) as f32)).collect();
    let (h, t) = rapier3d::parry::transformation::try_convex_hull(&v).ok()?;
    Some((h.iter().map(|q| [q.x as f64 * half[0] + mid[0], q.y as f64 * half[1] + mid[1], q.z as f64 * half[2] + mid[2]]).collect(), t))
}

/// The corners of the hull of points.
fn hull_corners(pts: &[[f64; 3]]) -> Vec<[f64; 3]> {
    hull_of(pts).map(|h| h.0).unwrap_or_else(|| pts.to_vec())
}

/// The points of a tree with no difference or intersection in it (a hull's).
fn points(t: &Tree, out: &mut Vec<[f64; 3]>) -> Result<(), String> {
    match t {
        Tree::Union(cs) => cs.iter().try_for_each(|c| points(c, out)),
        Tree::Diff(_) | Tree::Inter(_) | Tree::Frame(..) => Err("a difference or an intersection: not yet (fabelica#35)".into()),
        Tree::Leaf(l) => {
            for c in convex_parts(l, 0.0) {
                out.extend(c.pts);
            }
            if let Leaf::Mesh(t) = l {
                out.extend(t.iter().flatten());
            }
            Ok(())
        }
    }
}

/// A convex piece: its corners and its edges (corner indices), the frame's.
struct Convex {
    pts: Vec<[f64; 3]>,
    edges: Vec<[usize; 2]>,
}

/// The circle OpenSCAD draws: `n` corners from angle 0.
fn ring(r: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|i| {
        let t = (360.0 * i as f64 / n as f64).to_radians();
        [r * t.cos(), r * t.sin()]
    }).collect()
}

/// A convex polygon from `z0` to `z1`, by `m`: its corners and edges.
fn prism(poly: &[[f64; 2]], z0: f64, z1: f64, m: &M4) -> Convex {
    let n = poly.len();
    let pts = poly.iter().map(|p| apply(m, [p[0], p[1], z0])).chain(poly.iter().map(|p| apply(m, [p[0], p[1], z1]))).collect();
    let edges = (0..n).flat_map(|i| [[i, (i + 1) % n], [n + i, n + (i + 1) % n], [i, n + i]]).collect();
    Convex { pts, edges }
}

/// A convex point set's hull with its edges.
fn convex_of(pts: &[[f64; 3]]) -> Option<Convex> {
    let (h, tris) = hull_of(pts)?;
    let mut edges: Vec<[usize; 2]> = tris.iter().flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]).map(|[a, b]| [a.min(b) as usize, a.max(b) as usize]).collect();
    edges.sort_unstable();
    edges.dedup();
    Some(Convex { pts: h, edges })
}

/// A leaf as convex pieces (a mesh none: it is not convex); its outlines within `tol` (m) of their
/// own, for the physics ([OUTLINE]), exact for a look (0).
fn convex_parts(l: &Leaf, tol: f64) -> Vec<Convex> {
    match l {
        Leaf::Cube(s, m) => vec![prism(&[[0.0, 0.0], [s[0], 0.0], [s[0], s[1]], [0.0, s[1]]], 0.0, s[2], m)],
        Leaf::Cylinder { h, r1, r2, n, m } => {
            let (a, b) = (if *r1 > 0.0 { ring(*r1, *n) } else { vec![[0.0, 0.0]] }, if *r2 > 0.0 { ring(*r2, *n) } else { vec![[0.0, 0.0]] });
            let pts: Vec<[f64; 3]> = a.iter().map(|p| apply(m, [p[0], p[1], 0.0])).chain(b.iter().map(|p| apply(m, [p[0], p[1], *h]))).collect();
            let (na, nb) = (a.len(), b.len());
            let mut edges: Vec<[usize; 2]> = vec![];
            for i in 0..(*n) {
                if na > 1 {
                    edges.push([i, (i + 1) % na]);
                }
                if nb > 1 {
                    edges.push([na + i, na + (i + 1) % nb]);
                }
                edges.push([i.min(na - 1), na + i.min(nb - 1)]);
            }
            vec![Convex { pts, edges }]
        }
        Leaf::Sphere { r, n, m } => {
            // (OpenSCAD's: (n + 1) / 2 rings, each n corners, at the middles of equal arcs from pole to pole)
            let rings = n.div_ceil(2).max(1);
            let mut pts = vec![];
            for i in 0..rings {
                let phi = (180.0 * (i as f64 + 0.5) / rings as f64).to_radians();
                for p in ring(r * phi.sin(), *n) {
                    pts.push(apply(m, [p[0], p[1], r * phi.cos()]));
                }
            }
            let mut edges = vec![];
            for i in 0..rings {
                for j in 0..*n {
                    edges.push([i * n + j, i * n + (j + 1) % n]);
                    if i + 1 < rings {
                        edges.push([i * n + j, (i + 1) * n + j]);
                    }
                }
            }
            vec![Convex { pts, edges }]
        }
        Leaf::Prism(region, h, m) => convex_pieces(&segments(region, tol / scale(m))).iter().map(|p| prism(p, 0.0, *h, m)).collect(),
        Leaf::Revolve(region, angle, n, m) => {
            let at = |p: [f64; 2], k: usize| {
                let t = (angle * k as f64 / *n as f64).to_radians();
                apply(m, [p[0] * t.cos(), p[0] * t.sin(), p[1]])
            };
            convex_pieces(&segments(region, tol / scale(m))).iter().flat_map(|poly| (0..*n).filter_map(|k| convex_of(&poly.iter().map(|p| at(*p, k)).chain(poly.iter().map(|p| at(*p, k + 1))).collect::<Vec<_>>())).collect::<Vec<_>>()).collect()
        }
        Leaf::Hull(pts) => convex_of(pts).into_iter().collect(),
        Leaf::Mesh(_) => vec![],
    }
}

/// How far an outline's corners may be left out for the physics (m): a hole of $fn = 96 a polygon
/// of some 15 corners, a pocket's arc within this of OpenSCAD's own (its convex pieces fewer).
const OUTLINE: f64 = 5e-5;

/// A transform's largest scale (the length of the longest of its columns).
fn scale(m: &M4) -> f64 {
    columns(m).1.into_iter().fold(0.0, f64::max).max(1e-300)
}

/// A closed polygon's corners within `tol` of the outline left out (Ramer-Douglas-Peucker, from its
/// two corners furthest apart).
fn simplify(p: Vec<[f64; 2]>, tol: f64) -> Vec<[f64; 2]> {
    if p.len() <= 4 || tol <= 0.0 {
        return p;
    }
    fn rdp(p: &[[f64; 2]], tol: f64, out: &mut Vec<[f64; 2]>) {
        let (a, b) = (p[0], p[p.len() - 1]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let far = (1..p.len() - 1).map(|i| {
            let d = if len == 0.0 { (p[i][0] - a[0]).hypot(p[i][1] - a[1]) } else { ((b[0] - a[0]) * (a[1] - p[i][1]) - (a[0] - p[i][0]) * (b[1] - a[1])).abs() / len };
            (d, i)
        }).fold((0.0, 0), |x, y| if y.0 > x.0 { y } else { x });
        if far.0 > tol {
            rdp(&p[..=far.1], tol, out);
            rdp(&p[far.1..], tol, out);
        } else {
            out.push(a);
        }
    }
    let far = (1..p.len()).max_by(|i, j| (p[*i][0] - p[0][0]).hypot(p[*i][1] - p[0][1]).total_cmp(&(p[*j][0] - p[0][0]).hypot(p[*j][1] - p[0][1]))).unwrap_or(1);
    let mut out = vec![];
    rdp(&p[..=far], tol, &mut out);
    let mut back = p[far..].to_vec();
    back.push(p[0]);
    rdp(&back, tol, &mut out);
    if out.len() >= 3 { out } else { p }
}

/// A region's contours as segments, each within `tol` of its outline (fewer corners: [simplify]):
/// corners within 1e-7 of its size of the one before left out, and corners on the line of their
/// neighbours (2D booleans' and offsets' arcs end in corners some 0.1 um apart: slivers of no area
/// in its convex pieces else).
fn segments(r: &Region, tol: f64) -> Vec<[[f64; 2]; 2]> {
    let (lo, hi) = r.iter().flatten().flatten().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    let eps = 1e-7 * (hi[0] - lo[0]).max(hi[1] - lo[1]).max(0.0);
    let mut out = vec![];
    for c in r.iter().flatten() {
        let mut p: Vec<[f64; 2]> = vec![];
        for q in c {
            if p.last().is_none_or(|l| (l[0] - q[0]).hypot(l[1] - q[1]) > eps) {
                p.push(*q);
            }
        }
        while p.len() > 1 && (p[0][0] - p[p.len() - 1][0]).hypot(p[0][1] - p[p.len() - 1][1]) <= eps {
            p.pop();
        }
        // (a corner off the line of its neighbours by no more than eps: left out, until none is; in one
        // pass, not anew from the first after each, which a circle of $fn = 1e5 takes hours for)
        let on = |a: [f64; 2], b: [f64; 2], d: [f64; 2]| ((b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0])).abs() <= eps * (d[0] - a[0]).hypot(d[1] - a[1]).max(eps);
        let mut q: Vec<[f64; 2]> = Vec::with_capacity(p.len());
        for x in p {
            while q.len() >= 2 && on(q[q.len() - 2], q[q.len() - 1], x) {
                q.pop();
            }
            q.push(x);
        }
        // (and across the seam: the last corner, the first)
        while q.len() >= 3 {
            let n = q.len();
            if on(q[n - 2], q[n - 1], q[0]) {
                q.pop();
            } else if on(q[n - 1], q[0], q[1]) {
                q.remove(0);
            } else {
                break;
            }
        }
        let p = q;
        let p = simplify(p, tol);
        if p.len() >= 3 {
            out.extend((0..p.len()).map(|i| [p[i], p[(i + 1) % p.len()]]));
        }
    }
    out
}

/// A shape as workpieces no narrower than `gap` (the file's units) meet it, for the physics (a
/// Fixture's Detail): its extruded outlines closed by half of it (a groove, a slot, a hole narrower
/// filled; its outer edges and wider pockets as they are), a cutter narrower than it across two of
/// its own axes (a bolt hole, a cross bore) left out, its outlines within a fiftieth of it: far
/// fewer convex pieces. `gap` 0: as it is.
pub(super) fn closed(node: &Node, gap: f64) -> Node {
    if gap <= 0.0 || !gap.is_finite() {
        return node.clone();
    }
    match node {
        // (closed, its arcs within a fiftieth of the gap: a pocket's 96 corners a dozen, each a piece less)
        Node::Extrude { region, h, outline } => {
            let region = offset2(&offset2(region, gap / 2.0, Join::Miter), -gap / 2.0, Join::Miter);
            let region = region.into_iter().map(|s| s.into_iter().map(|p| simplify(p, gap / 50.0)).collect()).collect();
            Node::Extrude { region, h: *h, outline: outline.clone() }
        }
        // (in the child's own units: a scale's largest stretch, not closing more than the gap; under a
        // shear, whose stretch its columns do not tell, not closed at all)
        Node::Transform(t, _) if sheared(t) => node.clone(),
        Node::Transform(t, c) => Node::Transform(*t, Box::new(closed(c, gap / columns(t).1.into_iter().fold(f64::MIN_POSITIVE, f64::max)))),
        Node::Color(k, c) => Node::Color(*k, Box::new(closed(c, gap))),
        Node::Union(cs) => Node::Union(cs.iter().map(|c| closed(c, gap)).collect()),
        Node::Intersection(cs) => Node::Intersection(cs.iter().map(|c| closed(c, gap)).collect()),
        Node::Difference(cs) if !cs.is_empty() => {
            let cut: Vec<Node> = cs[1..].iter().filter_map(|c| wide(c, &IDENTITY, gap)).collect();
            let first = closed(&cs[0], gap);
            if cut.is_empty() { first } else { Node::Difference(std::iter::once(first).chain(cut).collect()) }
        }
        _ => node.clone(),
    }
}

/// A cutter without its parts narrower than `gap` across two of their own axes (drawn by `m`): a
/// bolt hole's cylinder, a slot's narrow box; a step's wide, thin box kept. None where all of it is.
fn wide(node: &Node, m: &M4, gap: f64) -> Option<Node> {
    // (under a shear its widths are not its axes' times their columns': kept)
    if sheared(m) {
        return Some(node.clone());
    }
    let keep = |d: [f64; 3]| {
        let len = columns(m).1;
        let mut s = [0, 1, 2].map(|i| d[i].abs() * len[i]);
        s.sort_by(f64::total_cmp);
        (s[1] >= gap).then(|| node.clone())
    };
    match node {
        Node::Cube(s) => keep(*s),
        Node::Cylinder { h, r1, r2, .. } => keep([2.0 * r1.max(*r2), 2.0 * r1.max(*r2), *h]),
        Node::Sphere { r, .. } => keep([2.0 * r; 3]),
        Node::Extrude { region, h, .. } => {
            let (lo, hi) = region.iter().flatten().flatten().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
            keep([(hi[0] - lo[0]).max(0.0), (hi[1] - lo[1]).max(0.0), *h])
        }
        Node::Transform(t, c) => wide(c, &mul(m, t), gap).map(|c| Node::Transform(*t, Box::new(c))),
        Node::Color(k, c) => wide(c, m, gap).map(|c| Node::Color(*k, Box::new(c))),
        Node::Union(cs) => {
            let kept: Vec<Node> = cs.iter().filter_map(|c| wide(c, m, gap)).collect();
            (!kept.is_empty()).then_some(Node::Union(kept))
        }
        // (any other, a slot's hull of two cylinders: by its box in its own frame)
        _ => match node_bounds(node) {
            Some((lo, hi)) => keep([0, 1, 2].map(|i| hi[i] - lo[i])),
            None => Some(node.clone()),
        },
    }
}

/// Whether a transform's axes are not square to one another (a shear), as near as a turn written with
/// six decimals is.
fn sheared(m: &M4) -> bool {
    let (c, len) = columns(m);
    [(0, 1), (0, 2), (1, 2)].iter().any(|&(i, j)| dot(c[i], c[j]).abs() > SIMILAR * len[i] * len[j])
}

/// A shape's box in its own frame (a difference's its first part's, a hull's its parts' together, a
/// Minkowski sum's their sum); none of nothing.
fn node_bounds(node: &Node) -> Option<([f64; 3], [f64; 3])> {
    let of = |pts: &mut dyn Iterator<Item = [f64; 3]>| pts.fold(None, |b: Option<([f64; 3], [f64; 3])>, p| {
        let (l, h) = b.unwrap_or((p, p));
        Some(([0, 1, 2].map(|i| l[i].min(p[i])), [0, 1, 2].map(|i| h[i].max(p[i]))))
    });
    let join = |cs: &[Node]| cs.iter().filter_map(node_bounds).fold(None, |b: Option<([f64; 3], [f64; 3])>, (l2, h2)| {
        let (l, h) = b.unwrap_or((l2, h2));
        Some(([0, 1, 2].map(|i| l[i].min(l2[i])), [0, 1, 2].map(|i| h[i].max(h2[i]))))
    });
    match node {
        Node::Cube(s) => Some(([0, 1, 2].map(|i| s[i].min(0.0)), [0, 1, 2].map(|i| s[i].max(0.0)))),
        Node::Cylinder { h, r1, r2, .. } => {
            let r = r1.max(*r2);
            Some(([-r, -r, 0.0f64.min(*h)], [r, r, 0.0f64.max(*h)]))
        }
        Node::Sphere { r, .. } => Some(([-r; 3], [*r; 3])),
        Node::Polyhedron { points, .. } => of(&mut points.iter().copied()),
        Node::Extrude { region, h, .. } => of(&mut region.iter().flatten().flatten().flat_map(|p| [[p[0], p[1], 0.0], [p[0], p[1], *h]])),
        Node::Revolve { region, .. } => {
            let r = region.iter().flatten().flatten().fold(0.0f64, |r, p| r.max(p[0].abs()));
            of(&mut region.iter().flatten().flatten().flat_map(|p| [[-r, -r, p[1]], [r, r, p[1]]]))
        }
        Node::Transform(t, c) => {
            let (l, h) = node_bounds(c)?;
            of(&mut (0..8).map(|k| apply(t, [if k & 1 == 0 { l[0] } else { h[0] }, if k & 2 == 0 { l[1] } else { h[1] }, if k & 4 == 0 { l[2] } else { h[2] }])))
        }
        Node::Color(_, c) => node_bounds(c),
        Node::Difference(cs) => cs.first().and_then(node_bounds),
        Node::Union(cs) | Node::Intersection(cs) | Node::Hull(cs) => join(cs),
        Node::Minkowski(cs) => cs.iter().map(node_bounds).try_fold(([0.0; 3], [0.0; 3]), |(l, h), b| b.map(|(l2, h2)| ([0, 1, 2].map(|i| l[i] + l2[i]), [0, 1, 2].map(|i| h[i] + h2[i])))),
    }
}

/// A shape to the physics, in m (`unit`: m per the file's unit, OpenSCAD's mm 0.001): its convex
/// pieces, native where they are.
pub(super) fn pieces(node: &Node, unit: f64) -> Result<(Vec<(Pose, SharedShape)>, Made), String> {
    let t = tree(node, &scaling([unit; 3]), unit, false)?;
    let (mut out, mut made) = (vec![], Made::default());
    direct(&t, &mut out, &mut made, &IDENTITY)?;
    Ok((out, made))
}

fn v32(p: [f64; 3]) -> Vector {
    Vector::new(p[0] as f32, p[1] as f32, p[2] as f32)
}

/// A convex piece of these corners; none of no volume (under 1e-15 m3, a sliver: its hull's own,
/// from its faces; Parry's mass of a flat one is not reliably none).
fn hull_shape(pts: &[[f64; 3]]) -> Option<(Pose, SharedShape)> {
    let (h, tris) = hull_of(pts)?;
    let volume = tris.iter().map(|t| dot(h[t[0] as usize], cross(h[t[1] as usize], h[t[2] as usize]))).sum::<f64>().abs() / 6.0;
    (volume > 1e-15).then(|| SharedShape::convex_mesh(h.iter().map(|p| v32(*p)).collect(), &tris)).flatten().map(|s| (Pose::IDENTITY, s))
}

/// A region's convex pieces, none of fewer than three corners or a sliver (no wider than 1e-6 of the
/// region's size: twice its area over its longest side).
fn convex_pieces(segs: &[[[f64; 2]; 2]]) -> Vec<Vec<[f64; 2]>> {
    let area = |p: &Vec<[f64; 2]>| (0..p.len()).map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1]).sum::<f64>().abs() / 2.0;
    let side = |p: &Vec<[f64; 2]>| (0..p.len()).map(|i| (p[i][0] - p[(i + 1) % p.len()][0]).hypot(p[i][1] - p[(i + 1) % p.len()][1])).fold(0.0, f64::max);
    let (lo, hi) = segs.iter().flatten().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    let size = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(0.0);
    convex_polygons(segs).into_iter().filter(|p| p.len() >= 3 && 2.0 * area(p) > 1e-6 * size * side(p)).collect()
}

/// A transform's columns (its frame's x, y, z), their lengths.
fn columns(m: &M4) -> ([[f64; 3]; 3], [f64; 3]) {
    let c = [0, 1, 2].map(|j| [m[0][j], m[1][j], m[2][j]]);
    let len = c.map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
    (c, len)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A pose of the axes `x`, `y` (unit, at right angles), `z` their cross product, at `at`.
fn pose(at: [f64; 3], x: [f64; 3], y: [f64; 3]) -> Pose {
    let z = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
    let m = rapier3d::parry::math::Matrix::from_cols(v32(x), v32(y), v32(z));
    Pose::from_parts(v32(at), Rotation::from_mat3(&m).normalize())
}

fn unit(v: [f64; 3], l: f64) -> [f64; 3] {
    [v[0] / l, v[1] / l, v[2] / l]
}

/// A tree to the physics, by `to`: a union its parts each, a leaf its native shape or convex pieces,
/// a difference or an intersection cut in slabs.
fn direct(t: &Tree, out: &mut Vec<(Pose, SharedShape)>, made: &mut Made, to: &M4) -> Result<(), String> {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1e-12);
    let hull = |p: &[[f64; 3]]| hull_shape(&p.iter().map(|q| apply(to, *q)).collect::<Vec<_>>());
    match t {
        Tree::Frame(f, inner) => direct(inner, out, made, &mul(to, f)),
        Tree::Union(cs) => cs.iter().try_for_each(|c| direct(c, out, made, to)),
        Tree::Diff(cs) => {
            for (p, cut) in diff_sets(t, cs, OUTLINE)? {
                if let Some(x) = hull(&p) {
                    out.push(x);
                    if cut { made.slabs += 1 } else { made.prisms += 1 }
                }
            }
            Ok(())
        }
        Tree::Inter(cs) => {
            for p in inter_sets(t, cs, OUTLINE)? {
                if let Some(x) = hull(&p) {
                    out.push(x);
                    made.slabs += 1;
                }
            }
            Ok(())
        }
        // (a leaf in a frame of its own: its convex pieces there; natives where it is in the tree's)
        Tree::Leaf(l) if *to != IDENTITY => {
            for c in convex_parts(l, OUTLINE) {
                if let Some(x) = hull(&c.pts) {
                    out.push(x);
                    made.hulls += 1;
                }
            }
            Ok(())
        }
        Tree::Leaf(l) => {
            match l {
                Leaf::Cube(s, m) => {
                    let (c, len) = columns(m);
                    let square = len.iter().all(|l| *l > 0.0) && [(0, 1), (0, 2), (1, 2)].iter().all(|(i, j)| dot(c[*i], c[*j]).abs() <= 1e-9 * len[*i] * len[*j]);
                    if square && s.iter().all(|x| *x > 0.0) {
                        let at = apply(m, [s[0] / 2.0, s[1] / 2.0, s[2] / 2.0]);
                        let half = [0, 1, 2].map(|i| (s[i] * len[i] / 2.0) as f32);
                        out.push((pose(at, unit(c[0], len[0]), unit(c[1], len[1])), SharedShape::cuboid(half[0], half[1], half[2])));
                        made.native += 1;
                        return Ok(());
                    }
                }
                Leaf::Cylinder { h, r1, r2, m, n } => {
                    let (c, len) = columns(m);
                    // (one of fewer than ROUND corners its prism, a hexagon post one, not round)
                    let round = *n >= ROUND && len.iter().all(|l| *l > 0.0) && near(len[0], len[1]) && [(0, 1), (0, 2), (1, 2)].iter().all(|(i, j)| dot(c[*i], c[*j]).abs() <= 1e-9 * len[*i] * len[*j]);
                    if round && *h > 0.0 && (near(*r1, *r2) || *r1 == 0.0 || *r2 == 0.0) {
                        let (x, axis) = (unit(c[0], len[0]), unit(c[2], len[2]));
                        let hh = (h * len[2] / 2.0) as f32;
                        let at = apply(m, [0.0, 0.0, h / 2.0]);
                        // (Rapier's along its y: the cylinder's axis; a cone's tip at its +y)
                        let (shape, y) = if near(*r1, *r2) {
                            (SharedShape::cylinder(hh, (r1 * len[0]) as f32), axis)
                        } else if *r2 == 0.0 {
                            (SharedShape::cone(hh, (r1 * len[0]) as f32), axis)
                        } else {
                            (SharedShape::cone(hh, (r2 * len[0]) as f32), axis.map(|v| -v))
                        };
                        if r1.max(*r2) > 0.0 {
                            out.push((pose(at, x, y), shape));
                            made.native += 1;
                        }
                        return Ok(());
                    }
                }
                Leaf::Sphere { r, m, n } => {
                    let (c, len) = columns(m);
                    // (one of fewer than ROUND corners a ring its polyhedron's hull, as OpenSCAD draws it, as a cylinder's)
                    if *n >= ROUND && near(len[0], len[1]) && near(len[1], len[2]) && [(0, 1), (0, 2), (1, 2)].iter().all(|(i, j)| dot(c[*i], c[*j]).abs() <= 1e-9 * len[*i] * len[*j]) && *r > 0.0 {
                        out.push((Pose::from_translation(v32(apply(m, [0.0; 3]))), SharedShape::ball((r * len[0]) as f32)));
                        made.native += 1;
                        return Ok(());
                    }
                }
                Leaf::Prism(..) | Leaf::Revolve(..) => {
                    for c in convex_parts(l, OUTLINE) {
                        if let Some(x) = hull_shape(&c.pts) {
                            out.push(x);
                            made.prisms += 1;
                        }
                    }
                    return Ok(());
                }
                Leaf::Mesh(tris) => {
                    let t: Vec<[Vector; 3]> = tris.iter().map(|t| t.map(v32)).collect();
                    let (p, _) = super::convex::pieces(&t, true);
                    made.mesh += p.len();
                    out.extend(p);
                    return Ok(());
                }
                Leaf::Hull(_) => {}
            }
            // (a shape no native one is: its hull, convex as it is)
            for c in convex_parts(l, OUTLINE) {
                if let Some(x) = hull_shape(&c.pts) {
                    out.push(x);
                    made.hulls += 1;
                }
            }
            Ok(())
        }
    }
}

/// A tree's convex pieces' corners (outlines within `tol`): its leaves' (a mesh's not: not convex),
/// a difference's and an intersection's prisms.
fn convex_sets(t: &Tree, tol: f64) -> Result<Vec<Vec<[f64; 3]>>, String> {
    match t {
        Tree::Union(cs) => Ok(cs.iter().map(|c| convex_sets(c, tol)).collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect()),
        Tree::Diff(cs) => Ok(diff_sets(t, cs, tol)?.into_iter().map(|x| x.0).collect()),
        Tree::Inter(cs) => inter_sets(t, cs, tol),
        Tree::Frame(f, inner) => Ok(convex_sets(inner, tol)?.into_iter().map(|p| p.iter().map(|q| apply(f, *q)).collect()).collect()),
        Tree::Leaf(Leaf::Mesh(_)) => Err("a polyhedron or an imported STL in a difference or an intersection: not yet (fabelica#35)".into()),
        Tree::Leaf(l) => Ok(convex_parts(l, tol).into_iter().map(|c| c.pts).collect()),
    }
}

/// A difference `t` of `cs` in convex pieces (their corners; whether cut): cut whole, or each of the
/// first's convex pieces apart, as it is where none of the others reaches its box (a profile's holes
/// cut where they are, not all its length): whichever makes fewer pieces (a convex piece's own cuts
/// slope across the slabs, at times).
fn diff_sets(t: &Tree, cs: &[Tree], tol: f64) -> Result<Vec<(Vec<[f64; 3]>, bool)>, String> {
    if cs.is_empty() {
        return Ok(vec![]);
    }
    let whole = slabs(t, tol)?;
    let rest: Vec<(([f64; 3], [f64; 3]), &Tree)> = cs[1..].iter().filter_map(|c| bounds(c).map(|b| (b, c))).collect();
    let mut apart: Vec<(Vec<[f64; 3]>, bool)> = vec![];
    for p in convex_sets(&cs[0], tol)? {
        if apart.len() > whole.len() {
            break;
        }
        let (lo, hi) = p.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(l, h), q| ([0, 1, 2].map(|i| l[i].min(q[i])), [0, 1, 2].map(|i| h[i].max(q[i]))));
        let near: Vec<Tree> = rest.iter().filter(|((a, b), _)| (0..3).all(|i| a[i] < hi[i] && b[i] > lo[i])).map(|(_, t)| (*t).clone()).collect();
        if near.is_empty() {
            apart.push((p, false));
        } else {
            apart.extend(slabs(&Tree::Diff(std::iter::once(Tree::Leaf(Leaf::Hull(p))).chain(near).collect()), tol)?.into_iter().map(|q| (q, true)));
        }
    }
    Ok(if apart.len() < whole.len() { apart } else { whole.into_iter().map(|q| (q, true)).collect() })
}

/// An intersection `t` of `cs` in convex pieces (their corners): cut whole, or each of the first's
/// convex pieces with the others apart (none of one that one of them does not reach: nothing of it
/// in all of them), whichever makes fewer pieces (a sheet bent and rounded at its edges: its pieces
/// away from the edges one each, not cut where the rounding is).
fn inter_sets(t: &Tree, cs: &[Tree], tol: f64) -> Result<Vec<Vec<[f64; 3]>>, String> {
    let whole = slabs(t, tol)?;
    if cs.len() < 2 {
        return Ok(whole);
    }
    let rest: Vec<Option<([f64; 3], [f64; 3])>> = cs[1..].iter().map(bounds).collect();
    let mut apart = vec![];
    for p in convex_sets(&cs[0], tol)? {
        if apart.len() > whole.len() {
            break;
        }
        let (lo, hi) = p.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(l, h), q| ([0, 1, 2].map(|i| l[i].min(q[i])), [0, 1, 2].map(|i| h[i].max(q[i]))));
        if rest.iter().all(|b| b.is_some_and(|(a, b)| (0..3).all(|i| a[i] < hi[i] && b[i] > lo[i]))) {
            apart.extend(slabs(&Tree::Inter(std::iter::once(Tree::Leaf(Leaf::Hull(p))).chain(cs[1..].iter().cloned()).collect()), tol)?);
        }
    }
    Ok(if apart.len() < whole.len() { apart } else { whole })
}

/// A tree's box (a difference's its first's, an intersection's its first's: no larger); none of
/// an empty one.
fn bounds(t: &Tree) -> Option<([f64; 3], [f64; 3])> {
    let join = |a: Option<([f64; 3], [f64; 3])>, b: Option<([f64; 3], [f64; 3])>| match (a, b) {
        (Some((l, h)), Some((m, n))) => Some(([0, 1, 2].map(|i| l[i].min(m[i])), [0, 1, 2].map(|i| h[i].max(n[i])))),
        (a, b) => a.or(b),
    };
    match t {
        Tree::Union(cs) => cs.iter().map(bounds).fold(None, join),
        Tree::Diff(cs) | Tree::Inter(cs) => cs.first().and_then(bounds),
        Tree::Frame(f, inner) => bounds(inner).map(|(l, h)| {
            let c: Vec<[f64; 3]> = (0..8).map(|i| apply(f, [if i & 1 == 0 { l[0] } else { h[0] }, if i & 2 == 0 { l[1] } else { h[1] }, if i & 4 == 0 { l[2] } else { h[2] }])).collect();
            c.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(a, b), q| ([0, 1, 2].map(|i| a[i].min(q[i])), [0, 1, 2].map(|i| b[i].max(q[i]))))
        }),
        Tree::Leaf(l) => {
            let pts: Vec<[f64; 3]> = match l {
                Leaf::Prism(r, h, m) => r.iter().flatten().flatten().flat_map(|p| [apply(m, [p[0], p[1], 0.0]), apply(m, [p[0], p[1], *h])]).collect(),
                Leaf::Mesh(t) => t.iter().flatten().copied().collect(),
                Leaf::Hull(p) => p.clone(),
                l => convex_parts(l, 0.0).into_iter().flat_map(|c| c.pts).collect(),
            };
            pts.iter().fold(None, |acc, q| join(acc, Some((*q, *q))))
        }
    }
}

/// The plane's axes across axis `k` (right-handed about it: across z x and y, across x y and z,
/// across y z and x), `k` last.
const AXES: [[usize; 3]; 3] = [[1, 2, 0], [2, 0, 1], [0, 1, 2]];

/// A difference or an intersection in convex prisms (their corners, the frame's): cut in slabs
/// across the axis of the fewest heights where its leaves have corners, each slab's section worked
/// out in 2D and split into convex polygons.
fn slabs(t: &Tree, tol: f64) -> Result<Vec<Vec<[f64; 3]>>, String> {
    let mut leaves = vec![];
    fn collect<'t>(t: &'t Tree, out: &mut Vec<&'t Leaf>) {
        match t {
            Tree::Leaf(l) => out.push(l),
            Tree::Union(c) | Tree::Diff(c) | Tree::Inter(c) => c.iter().for_each(|c| collect(c, out)),
            Tree::Frame(_, c) => collect(c, out),
        }
    }
    collect(t, &mut leaves);
    if leaves.iter().any(|l| matches!(l, Leaf::Mesh(_))) {
        return Err("a polyhedron or an imported STL in a difference or an intersection: not yet (fabelica#35)".into());
    }
    // (each leaf's convex pieces, once; an extrusion along the axis its outline instead)
    let parts: Vec<Vec<Convex>> = leaves.iter().map(|l| convex_parts(l, tol)).collect();
    // (what is beside the result's box across an axis: no matter where it is cut, when choosing one)
    // (touching it beside it too: a rounding's arcs up to a sheet's edge)
    let rb = bounds(t);
    let eps = rb.map_or(0.0, |(a, b)| 1e-6 * (0..3).map(|i| b[i] - a[i]).fold(0.0, f64::max));
    // (a face touching it beside it; a corner on it not)
    let beside = |k: usize, lo: [f64; 3], hi: [f64; 3]| {
        let [u, v, _] = AXES[k];
        let point = lo == hi;
        rb.is_some_and(|(a, b)| [u, v].iter().any(|&i| if point { hi[i] < a[i] - eps || lo[i] > b[i] + eps } else { hi[i] <= a[i] + eps || lo[i] >= b[i] - eps }))
    };
    let heights_of = |k: usize, all: bool| {
        let mut zs: Vec<f64> = leaves.iter().zip(&parts).flat_map(|(l, p)| match aligned(l, k) {
            Some((z0, z1, _)) => vec![z0, z1],
            None => p.iter().flat_map(|c| c.pts.iter().filter(|q| all || !beside(k, **q, **q)).map(|q| q[k])).collect(),
        }).collect();
        // (heights within 0.1 mm one: no slab thinner, none left out, its material not lost)
        zs.sort_by(f64::total_cmp);
        zs.dedup_by(|a, b| *a - *b < 1e-4);
        zs
    };
    let heights = |k: usize| heights_of(k, true);
    // (each convex piece's faces, once)
    let hulls: Vec<(Vec<[f64; 3]>, Vec<[u32; 3]>)> = parts.iter().flatten().map(|c| hull_of(&c.pts).unwrap_or_default()).collect();
    // (across axis k: each face's span along it, its lateral speed along it)
    let slopes_of = |k: usize, all: bool| -> Vec<(f64, f64, f64)> {
        let w = AXES[k][2];
        hulls.iter().flat_map(|(h, tris)| tris.iter().filter_map(move |t| {
            let tri = t.map(|i| h[i as usize]);
            let (lo, hi) = tri.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(l, g), q| ([0, 1, 2].map(|i| l[i].min(q[i])), [0, 1, 2].map(|i| g[i].max(q[i]))));
            if !all && beside(k, lo, hi) {
                return None;
            }
            let n = normal(&tri);
            let nw = n[w].abs();
            let ws = tri.map(|q| q[w]);
            (n != [0.0; 3] && nw < 1.0 - 1e-9).then(|| (ws.iter().copied().fold(f64::MAX, f64::min), ws.iter().copied().fold(f64::MIN, f64::max), nw / (1.0 - nw * nw).sqrt()))
        })).collect()
    };
    let slopes = |k: usize| slopes_of(k, true);
    // (a slab between two heights in as many as its sloping faces need, each within TOL of them)
    let thin = |z0: f64, z1: f64, slopes: &[(f64, f64, f64)]| {
        let speed = slopes.iter().filter(|(lo, hi, _)| *lo < z1 && *hi > z0).map(|x| x.2).fold(0.0, f64::max);
        (((z1 - z0) / 2.0 * speed / TOL as f64).ceil() as usize).clamp(1, 32)
    };
    // (the axis of the fewest heights, or that of the fewest slabs, those its sloping faces need
    // counted, where that halves them: a sheet with round holes across another's axis cut along its
    // own, not at each hole's corner across it)
    // (those beside the result's box not counted: a rounding's arcs beside a sheet's piece)
    let est = [0, 1, 2].map(|k| {
        let (zs, sl) = (heights_of(k, false), slopes_of(k, false));
        (zs.windows(2).map(|w| thin(w[0], w[1], &sl)).sum::<usize>(), heights(k).len())
    });
    let fewest = [2, 0, 1].into_iter().min_by_key(|k| est[*k].1).unwrap_or(2);
    let least = [2, 0, 1].into_iter().min_by_key(|k| est[*k]).unwrap_or(2);
    let k = if 2 * est[least].0 <= est[fewest].0 { least } else { fewest };
    let zs = heights(k);
    let [u, v, w] = AXES[k];
    let slopes = slopes(k);
    let with: Vec<(&Leaf, &Vec<Convex>)> = leaves.iter().copied().zip(&parts).collect();
    let section = |c: f64| -> Region { cut(t, k, c, &with, &mut 0) };
    let mut runs: Vec<(Vec<[[i64; 2]; 2]>, Vec<[[f64; 2]; 2]>, f64, f64)> = vec![];
    for win in zs.windows(2) {
        let (z0, z1) = (win[0], win[1]);
        // (a sloping face across the slab: how far a prism's side at the slab's ends is from it, its
        // lateral speed along the axis; faces along the axis none, whatever their triangles' diagonals)
        let n = thin(z0, z1, &slopes);
        for i in 0..n {
            let (a, b) = (z0 + (z1 - z0) * i as f64 / n as f64, z0 + (z1 - z0) * (i + 1) as f64 / n as f64);
            let segs = segments(&section((a + b) / 2.0), tol);
            if segs.is_empty() {
                continue;
            }
            // (its segments to 0.1 um: a section the same as the last one's but for the 2D booleans'
            // rounding to their inputs' box, one slab with it)
            let mut key: Vec<[[i64; 2]; 2]> = segs.iter().map(|s| {
                let (p, q) = (s[0].map(|x| (x / 1e-7).round() as i64), s[1].map(|x| (x / 1e-7).round() as i64));
                if p <= q { [p, q] } else { [q, p] }
            }).collect();
            key.sort_unstable();
            match runs.last_mut() {
                Some(r) if r.0 == key && r.3 == a => r.3 = b,
                _ => runs.push((key, segs, a, b)),
            }
        }
    }
    let back = |p: [f64; 2], z: f64| {
        let mut q = [0.0; 3];
        (q[u], q[v], q[w]) = (p[0], p[1], z);
        q
    };
    Ok(runs.into_iter().flat_map(|(_, segs, z0, z1)| convex_pieces(&segs).into_iter().map(move |poly| poly.iter().flat_map(|p| [back(*p, z0), back(*p, z1)]).collect())).collect())
}

/// An extrusion whose axis is `k`'s (its outline in the plane across it): its ends along `k` and
/// its outline's map into that plane.
fn aligned(l: &Leaf, k: usize) -> Option<(f64, f64, [[f64; 3]; 2])> {
    let Leaf::Prism(_, h, m) = l else { return None };
    let [u, v, w] = AXES[k];
    let tiny = |x: f64| x.abs() <= 1e-12 * (1.0 + m[w][2].abs());
    if !(tiny(m[u][2]) && tiny(m[v][2]) && tiny(m[w][0]) && tiny(m[w][1]) && m[w][2] != 0.0) {
        return None;
    }
    let (a, b) = (m[w][3], m[w][2] * h + m[w][3]);
    Some((a.min(b), a.max(b), [[m[u][0], m[u][1], m[u][3]], [m[v][0], m[v][1], m[v][3]]]))
}

/// A tree's section across axis `k` at `c`: its leaves' (`leaves[*next..]`, in the tree's order,
/// each with its convex pieces) worked out in 2D.
fn cut(t: &Tree, k: usize, c: f64, leaves: &[(&Leaf, &Vec<Convex>)], next: &mut usize) -> Region {
    match t {
        Tree::Union(cs) => union2(cs.iter().map(|x| cut(x, k, c, leaves, next)).collect()),
        Tree::Diff(cs) => difference2(cs.iter().map(|x| cut(x, k, c, leaves, next)).collect()),
        Tree::Inter(cs) => intersection2(cs.iter().map(|x| cut(x, k, c, leaves, next)).collect()),
        // (none in a frame's own tree: a frame only at its top)
        Tree::Frame(_, x) => cut(x, k, c, leaves, next),
        Tree::Leaf(_) => {
            let Some(&(l, parts)) = leaves.get(*next) else { return vec![] };
            *next += 1;
            if let (Some((z0, z1, map)), Leaf::Prism(region, ..)) = (aligned(l, k), l) {
                if c <= z0 || c >= z1 {
                    return vec![];
                }
                let t: Region = region.iter().map(|s| s.iter().map(|cn| cn.iter().map(|p| [map[0][0] * p[0] + map[0][1] * p[1] + map[0][2], map[1][0] * p[0] + map[1][1] * p[1] + map[1][2]]).collect()).collect()).collect();
                return if map[0][0] * map[1][1] - map[0][1] * map[1][0] < 0.0 { union2(vec![t]) } else { t };
            }
            let [u, v, w] = AXES[k];
            union2(parts.iter().filter_map(|cv| {
                // (its corners on the plane, its edges' points across it: their hull)
                let mut p: Vec<[f64; 2]> = cv.pts.iter().filter(|q| (q[w] - c).abs() < 1e-12).map(|q| [q[u], q[v]]).collect();
                for e in &cv.edges {
                    let (a, b) = (cv.pts[e[0]], cv.pts[e[1]]);
                    if (a[w] - c) * (b[w] - c) < 0.0 {
                        let f = (c - a[w]) / (b[w] - a[w]);
                        p.push([a[u] + (b[u] - a[u]) * f, a[v] + (b[v] - a[v]) * f]);
                    }
                }
                let h = hull_points(p);
                (h.len() >= 3).then(|| vec![vec![h]])
            }).collect())
        }
    }
}

// ---- 3D: the look ----

/// Corners from which a circle, a cylinder is taken as round (to the physics a cylinder, to STEP an
/// exact one); one of fewer (a triangle, a square, a hexagon: `cylinder(r = 10, $fn = 6)`) meant as its
/// polygon, and taken so.
pub(super) const ROUND: usize = 7;

/// A triangle (mm, the file's frame), its colour where a `color()` gave one (sRGB and alpha, 0 to 1).
pub(super) type Face = ([[f64; 3]; 3], Option<[f32; 4]>);

/// A shape's look: its faces as triangles, outward, counter-clockwise, as OpenSCAD draws them (a
/// circle of its `$fn` corners, a sphere of its rings); a difference, an intersection as OpenSCAD
/// renders it (manifold), else (a part that does not close) and a hull, a Minkowski sum its convex
/// pieces as the physics cuts them, their outlines exact (fabelica#35).
pub(super) fn look(node: &Node) -> Result<Vec<Face>, String> {
    let mut out = vec![];
    look_at(node, &IDENTITY, None, &mut out)?;
    // (parts seen through not joined into one: as OpenSCAD's preview shows them, what is inside
    // them seen, the water in a tank drawn solid; its render would drop it)
    Ok(out)
}

fn look_at(node: &Node, m: &M4, color: Option<[f32; 4]>, out: &mut Vec<Face>) -> Result<(), String> {
    match node {
        // (the outermost colour a face is in, as OpenSCAD's: `color("red") color("blue") cube(1)` red)
        Node::Color(c, x) => look_at(x, m, color.or(Some(*c)), out),
        Node::Transform(t, x) => look_at(x, &mul(m, t), color, out),
        Node::Union(cs) => cs.iter().try_for_each(|c| look_at(c, m, color, out)),
        // (a difference, an intersection: as OpenSCAD renders it, each face in its part's colour)
        Node::Difference(cs) | Node::Intersection(cs) if cs.len() > 1 => {
            let mut each: Vec<Vec<Face>> = Vec::with_capacity(cs.len());
            for c in cs {
                let mut f = vec![];
                look_at(c, m, color, &mut f)?;
                each.push(f);
            }
            let op = if matches!(node, Node::Difference(_)) { OpType::Subtract } else { OpType::Intersect };
            if let Some(faces) = joined(&each, op) {
                out.extend(faces);
                return Ok(());
            }
            convex_look(node, m, color, out)
        }
        Node::Cube(s) => Ok(put(cube_tris(*s), m, color, out)),
        Node::Cylinder { h, r1, r2, n } => Ok(put(cylinder_tris(*h, *r1, *r2, *n), m, color, out)),
        Node::Sphere { r, n } => Ok(put(sphere_tris(*r, *n), m, color, out)),
        Node::Polyhedron { points, faces } => Ok(put(faces.iter().flat_map(|f| (1..f.len().saturating_sub(1)).map(move |i| [points[f[0]], points[f[i]], points[f[i + 1]]])).collect(), m, color, out)),
        Node::Extrude { region, h, .. } => Ok(put(extrude_tris(region, *h), m, color, out)),
        Node::Revolve { region, angle, n, .. } => Ok(put(revolve_tris(region, *angle, *n), m, color, out)),
        Node::Difference(_) | Node::Intersection(_) | Node::Hull(_) | Node::Minkowski(_) => convex_look(node, m, color, out),
    }
}

/// A difference, an intersection, a hull, a Minkowski sum drawn in its convex pieces as the physics
/// cuts them, their outlines exact (where `joined` could not make it).
fn convex_look(node: &Node, m: &M4, color: Option<[f32; 4]>, out: &mut Vec<Face>) -> Result<(), String> {
    // (in m there, as the physics' tolerances are)
    let t = tree(node, &mul(&scaling([0.001; 3]), m), 0.001, false)?;
    for p in convex_sets(&t, 0.0)? {
        let mm: Vec<[f64; 3]> = p.iter().map(|q| q.map(|x| x * 1000.0)).collect();
        out.extend(hull_tris(&mm).into_iter().map(|t| (t, color)));
    }
    Ok(())
}

/// Solids' faces (each a closed surface, its corners met where they meet) joined by `op` (the first
/// less, or met with, the others): the result's triangles, each in the colour of the face it lies on
/// (a hole's walls the cutting part's, a union's parts each their own, as OpenSCAD renders them: its
/// face ID that face's index among all the solids' faces, which Manifold keeps); none where one does
/// not close.
fn joined(each: &[Vec<Face>], op: OpType) -> Option<Vec<Face>> {
    let colours: Vec<Option<[f32; 4]>> = each.iter().flatten().map(|f| f.1).collect();
    // (all of one colour, as most are: no face IDs, Manifold's coplanar faces merged, fewer triangles)
    let one = colours.first().copied().filter(|c| colours.iter().all(|x| x == c));
    let solid = |f: &[Face], first: usize| -> Option<Manifold> {
        let face_id = if one.is_some() { vec![] } else { (first..first + f.len()).map(|i| i as u64).collect() };
        let mut g = MeshGL64 { num_prop: 3, face_id, ..Default::default() };
        let mut at: std::collections::HashMap<[u64; 3], u64> = std::collections::HashMap::new();
        for (t, _) in f {
            for p in t {
                let k = p.map(|x| (x + 0.0).to_bits());
                let n = at.len() as u64;
                let i = *at.entry(k).or_insert_with(|| {
                    g.vert_properties.extend(p);
                    n
                });
                g.tri_verts.push(i);
            }
        }
        let s = Manifold::from_mesh_gl64(&g);
        // (its shells as one first, a union's parts, a `for`'s cutters that overlap: the boolean counts
        // a face inside two shells twice, a cutter's walls left standing in another's hole)
        let s = if s.status() == ManifoldError::NoError {
            let parts = s.decompose();
            if parts.len() > 1 { Manifold::batch_boolean(&parts, OpType::Add) } else { s }
        } else {
            Manifold::from_mesh_gl64_robust(&g)
        };
        (s.status() == ManifoldError::NoError).then_some(s)
    };
    // (a difference of nothing first, an intersection with nothing: nothing, not the others' result)
    if each.first().is_none_or(Vec::is_empty) || (matches!(op, OpType::Intersect) && each.iter().any(Vec::is_empty)) {
        return Some(vec![]);
    }
    let (mut solids, mut first) = (vec![], 0);
    for f in each {
        if !f.is_empty() {
            solids.push(solid(f, first)?);
        }
        first += f.len();
    }
    if solids.is_empty() {
        return None;
    }
    let r = Manifold::batch_boolean(&solids, op);
    if r.status() != ManifoldError::NoError {
        return None;
    }
    let g = r.get_mesh_gl64(-1);
    let n = g.num_prop as usize;
    let v = |i: u64| [g.vert_properties[n * i as usize], g.vert_properties[n * i as usize + 1], g.vert_properties[n * i as usize + 2]];
    Some(g.tri_verts.chunks(3).enumerate().map(|(k, t)| ([v(t[0]), v(t[1]), v(t[2])], one.unwrap_or_else(|| g.face_id.get(k).and_then(|i| colours.get(*i as usize)).copied().flatten()))).collect())
}

/// A leaf's triangles by `m`, all turned where they wind inward (a polyhedron's faces are clockwise
/// in OpenSCAD, a mirror turns them).
fn put(tris: Vec<[[f64; 3]; 3]>, m: &M4, color: Option<[f32; 4]>, out: &mut Vec<Face>) {
    let t: Vec<[[f64; 3]; 3]> = tris.iter().map(|t| t.map(|p| apply(m, p))).collect();
    let v: f64 = t.iter().map(|t| dot(t[0], cross(t[1], t[2]))).sum();
    out.extend(t.into_iter().map(|t| (if v < 0.0 { [t[0], t[2], t[1]] } else { t }, color)));
}

/// A triangle's unit normal (none: 0).
pub(super) fn normal(t: &[[f64; 3]; 3]) -> [f64; 3] {
    let n = cross([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
    let l = dot(n, n).sqrt();
    if l > 0.0 { n.map(|x| x / l) } else { [0.0; 3] }
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn quad(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> [[[f64; 3]; 3]; 2] {
    [[a, b, c], [a, c, d]]
}

fn cube_tris(s: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
    let c = |i: usize| [if i & 1 != 0 { s[0] } else { 0.0 }, if i & 2 != 0 { s[1] } else { 0.0 }, if i & 4 != 0 { s[2] } else { 0.0 }];
    [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]].iter().flat_map(|q| quad(c(q[0]), c(q[1]), c(q[2]), c(q[3]))).collect()
}

/// OpenSCAD's cylinder: a ring of `n` corners at z 0 (radius `r1`) and at `h` (`r2`), a tip where one is 0.
fn cylinder_tris(h: f64, r1: f64, r2: f64, n: usize) -> Vec<[[f64; 3]; 3]> {
    let at = |r: f64, z: f64| ring(r, n).into_iter().map(move |p| [p[0], p[1], z]).collect::<Vec<_>>();
    let (a, b) = (at(r1, 0.0), at(r2, h));
    let mut out = vec![];
    for i in 0..n {
        let j = (i + 1) % n;
        match (r1 > 0.0, r2 > 0.0) {
            (true, true) => out.extend(quad(a[i], a[j], b[j], b[i])),
            (false, true) => out.push([[0.0, 0.0, 0.0], b[j], b[i]]),
            (true, false) => out.push([a[i], a[j], [0.0, 0.0, h]]),
            _ => {}
        }
    }
    for i in 1..n.saturating_sub(1) {
        if r1 > 0.0 {
            out.push([a[0], a[i + 1], a[i]]);
        }
        if r2 > 0.0 {
            out.push([b[0], b[i], b[i + 1]]);
        }
    }
    out
}

/// OpenSCAD's sphere: (n + 1) / 2 rings of `n` corners, at the middles of equal arcs from pole to pole.
fn sphere_tris(r: f64, n: usize) -> Vec<[[f64; 3]; 3]> {
    let rings = n.div_ceil(2).max(1);
    let rs: Vec<Vec<[f64; 3]>> = (0..rings).map(|i| {
        let phi = (180.0 * (i as f64 + 0.5) / rings as f64).to_radians();
        ring(r * phi.sin(), n).into_iter().map(|p| [p[0], p[1], r * phi.cos()]).collect()
    }).collect();
    let mut out = vec![];
    for w in rs.windows(2) {
        for j in 0..n {
            let k = (j + 1) % n;
            out.extend(quad(w[0][j], w[1][j], w[1][k], w[0][k]));
        }
    }
    let (top, bottom) = (&rs[0], &rs[rings - 1]);
    for i in 1..n.saturating_sub(1) {
        out.push([top[0], top[i], top[i + 1]]);
        out.push([bottom[0], bottom[i + 1], bottom[i]]);
    }
    out
}

/// An outline from z 0 to `h`: its inside's triangles at both ends, a quad on each side.
fn extrude_tris(region: &Region, h: f64) -> Vec<[[f64; 3]; 3]> {
    let segs = segments(region, 0.0);
    let (pos, tris) = super::convex::inside_triangles(&segs);
    let p = |i: usize, z: f64| [pos[i][0], pos[i][1], z];
    let mut out: Vec<[[f64; 3]; 3]> = tris.iter().flat_map(|t| [[p(t[0], h), p(t[1], h), p(t[2], h)], [p(t[0], 0.0), p(t[2], 0.0), p(t[1], 0.0)]]).collect();
    for [a, b] in &segs {
        out.extend(quad([a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], h], [a[0], a[1], h]));
    }
    out
}

/// An outline (x the radius, y up) turned about z by `angle` degrees in `n` steps: a quad of each
/// side at each step, its inside's triangles at both ends where it does not go round.
fn revolve_tris(region: &Region, angle: f64, n: usize) -> Vec<[[f64; 3]; 3]> {
    let segs = segments(region, 0.0);
    let full = angle.abs() >= 360.0;
    let at = |p: [f64; 2], k: usize| {
        // (a full turn's last step at its first's corners, not at 360 degrees', whose sine is not 0:
        // its seam closed, a difference with it Manifold's)
        let k = if full { k % n } else { k };
        let t = (angle * k as f64 / n as f64).to_radians();
        [p[0] * t.cos(), p[0] * t.sin(), p[1]]
    };
    let mut out = vec![];
    for [a, b] in &segs {
        for k in 0..n {
            out.extend(quad(at(*a, k), at(*a, k + 1), at(*b, k + 1), at(*b, k)));
        }
    }
    if !full {
        let (pos, tris) = super::convex::inside_triangles(&segs);
        for t in tris {
            out.push([at(pos[t[0]], 0), at(pos[t[1]], 0), at(pos[t[2]], 0)]);
            out.push([at(pos[t[0]], n), at(pos[t[2]], n), at(pos[t[1]], n)]);
        }
    }
    out
}

/// A convex point set's hull as triangles, outward.
fn hull_tris(pts: &[[f64; 3]]) -> Vec<[[f64; 3]; 3]> {
    let Some((h, t)) = hull_of(pts) else { return vec![] };
    let tris: Vec<[[f64; 3]; 3]> = t.iter().map(|t| [h[t[0] as usize], h[t[1] as usize], h[t[2] as usize]]).collect();
    let vol: f64 = tris.iter().map(|t| dot(t[0], cross(t[1], t[2]))).sum();
    tris.into_iter().map(|t| if vol < 0.0 { [t[0], t[2], t[1]] } else { t }).collect()
}

/// Mass properties as the 3D view's massOf (frames.ts) has them: the volume (m3), its centre (m),
/// the inertia about it per unit density (m5); of the shape's convex pieces, cut in slabs as a
/// whole, a union's overlaps counted once (triangles of its look would count them twice); its
/// outlines exact (the physics' within OUTLINE: a rod's 24 corners 12, 3 % of its volume less).
pub(super) fn mass(node: &Node) -> Result<(f64, [f64; 3], [[f64; 3]; 3]), String> {
    let t = tree(node, &scaling([0.001; 3]), 0.001, true)?;
    let (mut v, mut c, mut cc) = (0.0, [0.0; 3], [[0.0; 3]; 3]);
    for p in slabs(&t, 0.0)? {
        for [a, b, d] in hull_tris(&p) {
            let det = dot(a, cross(b, d));
            let s = [a[0] + b[0] + d[0], a[1] + b[1] + d[1], a[2] + b[2] + d[2]];
            v += det / 6.0;
            for j in 0..3 {
                c[j] += det * s[j] / 24.0;
                for k in 0..3 {
                    cc[j][k] += det / 120.0 * (a[j] * a[k] + b[j] * b[k] + d[j] * d[k] + s[j] * s[k]);
                }
            }
        }
    }
    let cm = c.map(|x| if v > 0.0 { x / v } else { 0.0 });
    let mut mm = [[0.0; 3]; 3];
    for j in 0..3 {
        for k in 0..3 {
            mm[j][k] = cc[j][k] - v * cm[j] * cm[k];
        }
    }
    let tr = mm[0][0] + mm[1][1] + mm[2][2];
    Ok((v, cm, [0, 1, 2].map(|j| [0, 1, 2].map(|k| if j == k { tr - mm[j][k] } else { -mm[j][k] }))))
}

/// How many pieces hold a point: a convex polyhedron by its hull's planes (Parry's own test, by GJK,
/// takes points some mm outside a piece of some cm, in m, for inside), a native shape by its own.
#[cfg(test)]
pub(super) fn holding(p: &[(Pose, SharedShape)], q: Vector) -> usize {
    p.iter().filter(|(pose, s)| match s.as_convex_polyhedron() {
        Some(c) => {
            let local = pose.inverse_transform_point(q);
            let (v, t) = rapier3d::parry::transformation::try_convex_hull(c.points()).unwrap();
            let mid = v.iter().copied().sum::<Vector>() / v.len() as f32;
            // (a flat one holds nothing: its two sides' planes would hold all its plane)
            let volume = t.iter().map(|f| (v[f[0] as usize] - mid).dot((v[f[1] as usize] - mid).cross(v[f[2] as usize] - mid))).sum::<f32>().abs() / 6.0;
            volume > 1e-15 && t.iter().all(|f| {
                let (a, b, d) = (v[f[0] as usize], v[f[1] as usize], v[f[2] as usize]);
                let n = (b - a).cross(d - a);
                // (each face's plane, its outside away from the middle)
                let n = if n.dot(mid - a) > 0.0 { -n } else { n };
                n.dot(local - a) <= 0.0
            })
        }
        None => s.contains_point(pose, q),
    }).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(p: &[(Pose, SharedShape)], x: f32, y: f32, z: f32) -> usize {
        holding(p, Vector::new(x, y, z))
    }

    #[test]
    fn a_cube_a_cylinder_a_sphere_turned_are_native_shapes_where_they_stand() {
        // (a cube 10 x 20 x 30 turned 90 degrees about z and moved; a cylinder lying along x; a
        // cone's tip up; a ball: each one native shape, in mm to m)
        let n = Node::Union(vec![
            Node::Transform(mul(&translation([100.0, 0.0, 0.0]), &rotation_xyz([0.0, 0.0, 90.0])), Box::new(Node::Cube([10.0, 20.0, 30.0]))),
            Node::Transform(rotation_xyz([0.0, 90.0, 0.0]), Box::new(Node::Cylinder { h: 50.0, r1: 5.0, r2: 5.0, n: 32 })),
            Node::Transform(translation([0.0, 100.0, 0.0]), Box::new(Node::Cylinder { h: 40.0, r1: 10.0, r2: 0.0, n: 32 })),
            Node::Transform(translation([0.0, -100.0, 0.0]), Box::new(Node::Sphere { r: 8.0, n: 30 })),
        ]);
        let (p, made) = pieces(&n, 0.001).unwrap();
        assert_eq!(made, Made { native: 4, ..Default::default() });
        // (a cylinder of six corners a hexagonal prism, as OpenSCAD draws it: no native round one)
        let (_, six) = pieces(&Node::Cylinder { h: 5.0, r1: 10.0, r2: 10.0, n: 6 }, 0.001).unwrap();
        assert_eq!(six.native, 0, "{six:?}");
        // (the cube: x from 80 to 100, y 0 to 10)
        assert_eq!((inside(&p, 0.09, 0.005, 0.015), inside(&p, 0.101, 0.005, 0.015), inside(&p, 0.09, 0.012, 0.015)), (1, 0, 0));
        // (the cylinder along x from 0 to 50: a point at x 45 in it, at z 45 not)
        assert_eq!((inside(&p, 0.045, 0.0, 0.0), inside(&p, 0.0, 0.0, 0.045), inside(&p, 0.051, 0.0, 0.0)), (1, 0, 0));
        // (the cone: wide at its foot, its tip at z 40)
        assert_eq!((inside(&p, 0.009, 0.1, 0.001), inside(&p, 0.009, 0.1, 0.035), inside(&p, 0.0, 0.1, 0.039)), (1, 0, 1));
        assert_eq!((inside(&p, 0.0, -0.1, 0.0079), inside(&p, 0.0, -0.1, 0.0081)), (1, 0));
    }

    #[test]
    fn a_plate_with_two_holes_is_one_slab_of_prisms_its_holes_empty() {
        // (the plate 80 x 40 x 5 with two holes D6 through it, at x 15 and 65)
        let plate = Node::Difference(vec![
            Node::Cube([80.0, 40.0, 5.0]),
            Node::Transform(translation([15.0, 20.0, -1.0]), Box::new(Node::Cylinder { h: 7.0, r1: 3.0, r2: 3.0, n: 64 })),
            Node::Transform(translation([65.0, 20.0, -1.0]), Box::new(Node::Cylinder { h: 7.0, r1: 3.0, r2: 3.0, n: 64 })),
        ]);
        let (p, made) = pieces(&plate, 0.001).unwrap();
        // (one slab, the plate's 5 mm: its holes' 128 corners all inward, some one piece each)
        assert!(made.slabs > 0 && made.slabs < 150 && made.native == 0, "{made:?}");
        assert_eq!((inside(&p, 0.015, 0.0201, 0.0025), inside(&p, 0.0175, 0.0201, 0.0025), inside(&p, 0.0185, 0.0201, 0.0025), inside(&p, 0.04, 0.0201, 0.0025)), (0, 0, 1, 1));
        assert_eq!(inside(&p, 0.04, 0.02, 0.0051), 0, "not above the plate");
        // (its volume the plate's less its holes': the pieces do not overlap)
        let vol: f32 = p.iter().map(|(_, s)| s.mass_properties(1.0).mass()).sum();
        let want = (80.0 * 40.0 * 5.0 - 2.0 * 64.0 / 2.0 * 9.0 * (std::f64::consts::TAU / 64.0).sin() * 5.0) * 1e-9;
        assert!((vol as f64 - want).abs() < 1e-3 * want, "{vol} {want}");
    }

    #[test]
    fn a_bracket_with_holes_across_it_is_cut_along_them() {
        // (an L of 6 mm sheet, 40 wide along x, its legs 30 along y and z, 10 deep along x; a hole
        // D4 through its foot along z, one through its leg along y)
        let l = Node::Difference(vec![
            Node::Union(vec![Node::Cube([40.0, 30.0, 6.0]), Node::Cube([40.0, 6.0, 30.0])]),
            Node::Transform(translation([20.0, 20.0, -1.0]), Box::new(Node::Cylinder { h: 8.0, r1: 2.0, r2: 2.0, n: 32 })),
            Node::Transform(mul(&translation([20.0, -1.0, 20.0]), &rotation_xyz([-90.0, 0.0, 0.0])), Box::new(Node::Cylinder { h: 8.0, r1: 2.0, r2: 2.0, n: 32 })),
        ]);
        let (p, _) = pieces(&l, 0.001).unwrap();
        assert_eq!((inside(&p, 0.02, 0.02, 0.003), inside(&p, 0.02, 0.003, 0.02), inside(&p, 0.005, 0.02, 0.003), inside(&p, 0.005, 0.003, 0.02)), (0, 0, 1, 1));
        assert_eq!(inside(&p, 0.02, 0.02, 0.02), 0, "the L's inner corner empty");
    }

    #[test]
    fn a_difference_turned_by_a_fraction_of_a_degree_is_cut_in_its_own_frame() {
        // (the bracket as a CAD assembly places it, off its frame's axes by 0.01 degrees: as many
        // pieces as straight, not a slab at each of its corners' heights)
        let l = Node::Difference(vec![
            Node::Union(vec![Node::Cube([40.0, 30.0, 6.0]), Node::Cube([40.0, 6.0, 30.0])]),
            Node::Transform(translation([20.0, 20.0, -1.0]), Box::new(Node::Cylinder { h: 8.0, r1: 2.0, r2: 2.0, n: 32 })),
            Node::Transform(mul(&translation([20.0, -1.0, 20.0]), &rotation_xyz([-90.0, 0.0, 0.0])), Box::new(Node::Cylinder { h: 8.0, r1: 2.0, r2: 2.0, n: 32 })),
        ]);
        let (straight, _) = pieces(&l, 0.001).unwrap();
        let (turned, _) = pieces(&Node::Transform(mul(&translation([500.0, 0.0, 0.0]), &rotation_xyz([0.01, 0.007, 0.013])), Box::new(l)), 0.001).unwrap();
        assert_eq!(straight.len(), turned.len());
        assert_eq!((inside(&turned, 0.52, 0.02, 0.003), inside(&turned, 0.505, 0.02, 0.003)), (0, 1));
    }

    #[test]
    fn a_look_as_openscad_draws_it_and_the_mass_of_a_union_counted_once() {
        // (a rod 500 mm long through a ball, as the pendulum's: OpenSCAD's union 51442.8 mm3, its centre 188.513 mm up; the
        // rod's slabs across it half a millimetre thin and half a metre long, none lost)
        let rod = Node::Transform(rotation_xyz([-90.0, 0.0, 0.0]), Box::new(Node::Cylinder { h: 500.0, r1: 5.0, r2: 5.0, n: 24 }));
        let both = Node::Union(vec![rod, Node::Color([0.5, 0.25, 0.0, 1.0], Box::new(Node::Sphere { r: 15.0, n: 24 }))]);
        let (v, cm, _) = mass(&both).unwrap();
        assert!((v * 1e9 - 51442.8).abs() < 0.5 && cm[0].abs() < 1e-9 && (cm[1] * 1e3 - 188.513).abs() < 0.01, "{v} {cm:?}");
        // (its look: the rod's 24 corners round, 4 x 24 - 4 triangles; the ball's 12 rings of 24, its colour its own)
        let faces = look(&both).unwrap();
        let (rod_faces, ball_faces): (Vec<&Face>, Vec<&Face>) = faces.iter().partition(|f| f.1.is_none());
        assert_eq!((rod_faces.len(), ball_faces.len()), (4 * 24 - 4, 2 * 11 * 24 + 2 * 22));
        assert!(ball_faces.iter().all(|f| f.1 == Some([0.5, 0.25, 0.0, 1.0])));
        // (outward: the volume of its faces each's)
        let vol: f64 = rod_faces.iter().map(|(t, _)| dot(t[0], cross(t[1], t[2]))).sum::<f64>() / 6.0;
        assert!((vol - 24.0 / 2.0 * 25.0 * (std::f64::consts::TAU / 24.0).sin() * 500.0).abs() < 1e-6, "{vol}");
    }

    #[test]
    fn an_extruded_outline_with_a_hole_is_prisms_of_its_convex_pieces() {
        let region = difference2(vec![vec![vec![(0..64).map(|i| { let t = i as f64 / 64.0 * std::f64::consts::TAU; [20.0 * t.cos(), 20.0 * t.sin()] }).collect()]], vec![vec![(0..64).map(|i| { let t = i as f64 / 64.0 * std::f64::consts::TAU; [10.0 * t.cos(), 10.0 * t.sin()] }).collect()]]]);
        let ring = Node::Extrude { outline: Outline::Polygons(region.clone()), region, h: 5.0 };
        let (p, made) = pieces(&ring, 0.001).unwrap();
        assert!(made.prisms > 3 && made.slabs == 0, "{made:?}");
        assert_eq!((inside(&p, 0.0, 0.0, 0.002), inside(&p, 0.015, 0.001, 0.002), inside(&p, 0.001, -0.015, 0.002)), (0, 1, 1));
    }

    #[test]
    fn a_bent_sheet_with_holes_in_an_intersection_is_cut_along_each_of_its_sheets() {
        // (a dead plate's make: a sheet 2 mm thick along y with 18 holes D10, a leg across it along x,
        // their edges rounded by an intersection with a profile along z: as few pieces as the sheet's
        // convex pieces and the rounding's, not a slab at each hole's corner across the sheet)
        let text = "intersection() {
            union() {
                multmatrix([[0, 1, 0, 0], [0, 0, 1, 0], [1, 0, 0, 0]]) linear_extrude(2) difference() {
                    square([100, 200]);
                    for (i = [0:5], j = [0:2]) translate([20 + j * 30, 15 + i * 33]) circle(5, $fn = 32);
                }
                translate([-2, 0, 0]) multmatrix([[0, 0, 1, 0], [1, 0, 0, 0], [0, 1, 0, 0]]) linear_extrude(2) square([30, 100]);
            }
            translate([0, 0, -300]) linear_extrude(600) offset(r = 2, $fn = 32) offset(delta = -2) translate([-2, 0]) square([204, 50]);
        }";
        let (node, _) = super::super::scad::evaluate_source(std::path::Path::new("plate.scad"), text, &[]).unwrap();
        let (p, made) = pieces(&node, 0.001).unwrap();
        assert!(p.len() < 400, "{} pieces: {made:?}", p.len());
        // (the sheet between two holes, a hole, the leg, the rounded corner's outside empty)
        assert_eq!((inside(&p, 0.100, 0.001, 0.035), inside(&p, 0.015, 0.001, 0.020), inside(&p, -0.001, 0.015, 0.050), inside(&p, -0.0019, 0.0001, 0.050)), (1, 0, 1, 0));
        // (its volume the sheet's less its holes and the leg's, less what the rounding takes off)
        let vol: f32 = p.iter().map(|(_, s)| s.mass_properties(1.0).mass()).sum();
        let hole = 32.0 / 2.0 * 25.0 * (std::f64::consts::TAU / 32.0).sin();
        let want = ((100.0 * 200.0 - 18.0 * hole) * 2.0 + 30.0 * 100.0 * 2.0) * 1e-9;
        assert!((vol as f64 - want).abs() < 0.01 * want, "{vol} {want}");
    }
}
