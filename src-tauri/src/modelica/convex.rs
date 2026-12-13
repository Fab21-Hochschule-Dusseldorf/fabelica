// A Fixture's file in convex pieces for the material flow (its Collision Convex, fabelica#34): a
// workpiece meets convex shapes fast and a mesh of thousands of triangles slowly, too slowly for real
// time. Each part of the file, triangles joined at their corners, is its convex hull where it is
// convex; any other is cut into slabs between the heights where its outline changes, each slab's
// section split into convex polygons (a constrained Delaunay triangulation, Hertel-Mehlhorn), each
// polygon a prism. Exact where a part's faces stand or lie (a rail, a plate, a star wheel's pockets),
// within TOL on a slope.

use rapier3d::prelude::{Pose, SharedShape, Vector};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
use std::collections::{HashMap, VecDeque};

/// The largest distance of a prism's side from a sloping face it stands for (m): a slab is cut
/// thinner till it is within it.
pub(super) const TOL: f32 = 2e-4;

/// What [pieces] made of a file: parts as their hull, parts cut into prisms, parts whose sections do
/// not close (a surface, no body: their hull), triangles of parts of no area (left out).
#[derive(Debug, Default, PartialEq)]
pub(super) struct Made {
    pub convex: usize,
    pub cut: usize,
    pub open: usize,
    pub none: usize,
}

/// Triangles `tris` in convex pieces, each part its own (see the module's head); `cut` false: each
/// part its hull, a hollow one filled (Collision Hulls, for what the workpieces do not come near).
pub(super) fn pieces(tris: &[[Vector; 3]], cut: bool) -> (Vec<(Pose, SharedShape)>, Made) {
    let key = |v: Vector| [(v.x + 0.0).to_bits(), (v.y + 0.0).to_bits(), (v.z + 0.0).to_bits()];
    let mut parent: Vec<usize> = (0..tris.len()).collect();
    fn find(p: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while p[r] != r {
            r = p[r];
        }
        let mut j = i;
        while p[j] != r {
            (p[j], j) = (r, p[j]);
        }
        r
    }
    let mut first: HashMap<[u32; 3], usize> = Default::default();
    for (k, t) in tris.iter().enumerate() {
        for v in t {
            let o = *first.entry(key(*v)).or_insert(k);
            let (a, b) = (find(&mut parent, o), find(&mut parent, k));
            parent[a] = b;
        }
    }
    let mut parts: std::collections::BTreeMap<usize, Vec<[Vector; 3]>> = Default::default();
    for (k, t) in tris.iter().enumerate() {
        let r = find(&mut parent, k);
        parts.entry(r).or_default().push(*t);
    }
    let (mut out, mut made) = (vec![], Made::default());
    for part in parts.values() {
        let pts: Vec<Vector> = part.iter().flatten().copied().collect();
        let Some(hull) = SharedShape::convex_hull(&pts) else {
            made.none += part.len();
            continue;
        };
        if !cut || convex(part, &hull) {
            out.push((Pose::IDENTITY, hull));
            made.convex += 1;
            continue;
        }
        // (cut across the axis that gives the fewest pieces: a cylinder lying along x in slices of x, one
        // piece, not in hundreds of slices of z; the part turned so that axis is z, its pieces back)
        let turned = |axis: usize, v: Vector| match axis {
            0 => Vector::new(v.y, v.z, v.x),
            1 => Vector::new(v.z, v.x, v.y),
            _ => v,
        };
        let back = |axis: usize, v: Vector| match axis {
            0 => Vector::new(v.z, v.x, v.y),
            1 => Vector::new(v.y, v.z, v.x),
            _ => v,
        };
        let heights = |axis: usize| {
            let mut zs: Vec<f32> = part.iter().flatten().map(|v| turned(axis, *v).z).collect();
            zs.sort_by(f32::total_cmp);
            zs.dedup_by(|a, b| *a - *b < LEVEL);
            zs.len()
        };
        // (of the axes with at most four times the fewest heights, the one of the fewest pieces: a flat
        // part of fine arcs, a star wheel, has thousands of heights across, not tried)
        let n = [heights(0), heights(1), heights(2)];
        let few = *n.iter().min().unwrap_or(&0);
        let best = (0..3).filter(|a| n[*a] <= 4 * few).filter_map(|axis| prisms(&part.iter().map(|t| t.map(|v| turned(axis, v))).collect::<Vec<_>>()).filter(|p| !p.is_empty()).map(|p| (axis, p))).min_by_key(|(_, p)| p.len());
        match best {
            Some((axis, p)) => {
                out.extend(p.into_iter().filter_map(|pts| SharedShape::convex_hull(&pts.into_iter().map(|v| back(axis, v)).collect::<Vec<_>>())).map(|s| (Pose::IDENTITY, s)));
                made.cut += 1;
            }
            _ => {
                out.push((Pose::IDENTITY, hull));
                made.open += 1;
            }
        }
    }
    (out, made)
}

/// Whether a part is convex: closed, wound one way, and no edge of it folds in (the far corner of the
/// triangle on one side of an edge not above the other's plane, by more than 0.01 mm); or its volume
/// within 0.1 % its hull's (a CAD mesh's corners in the middle of its neighbours' edges leave edges of
/// one triangle). Not by the hull's faces alone: Parry's hull of many points nearly in a plane (a flat
/// part's rim) is not reliably convex itself. A part neither counts as not convex: cut, as exact as it
/// can be.
fn convex(tris: &[[Vector; 3]], hull: &SharedShape) -> bool {
    let volume = tris.iter().map(|t| t[0].dot(t[1].cross(t[2]))).sum::<f32>().abs() / 6.0;
    let whole = hull.mass_properties(1.0).mass();
    if whole > 0.0 && volume >= 0.999 * whole && volume <= 1.001 * whole {
        return true;
    }
    let key = |v: Vector| [(v.x + 0.0).to_bits(), (v.y + 0.0).to_bits(), (v.z + 0.0).to_bits()];
    let mut edges: HashMap<([u32; 3], [u32; 3]), Vec<(usize, usize)>> = Default::default();
    for (k, t) in tris.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = (key(t[i]), key(t[(i + 1) % 3]));
            edges.entry(if a <= b { (a, b) } else { (b, a) }).or_default().push((k, (i + 2) % 3));
        }
    }
    let normal = |t: &[Vector; 3]| (t[1] - t[0]).cross(t[2] - t[0]).try_normalize();
    edges.values().all(|e| match e[..] {
        [(k1, o1), (k2, o2)] => [(k1, k2, o2), (k2, k1, o1)].iter().all(|(a, b, o)| normal(&tris[*a]).is_none_or(|n| n.dot(tris[*b][*o] - tris[*a][0]) <= 1e-5)),
        _ => false,
    })
}

/// Heights within this of each other one (m): a CAD part levelled by a fraction of a degree has its
/// flat faces' corners some micrometres apart.
pub(super) const LEVEL: f32 = 5e-5;

/// A part cut into prisms: its slabs between the heights of its corners (LEVEL apart at least; a
/// slab under 0.1 mm left out), each cut thinner where a sloping face would be further than TOL from
/// its prisms' sides; slabs of the same section one; a slab whose section does not close left out.
/// None where none closes (no body). Each prism its corners.
fn prisms(tris: &[[Vector; 3]]) -> Option<Vec<Vec<Vector>>> {
    let mut zs: Vec<f32> = tris.iter().flatten().map(|v| v.z).collect();
    zs.sort_by(f32::total_cmp);
    zs.dedup_by(|a, b| *a - *b < LEVEL);
    let span = |t: &[Vector; 3]| (t.iter().map(|v| v.z).fold(f32::MAX, f32::min), t.iter().map(|v| v.z).fold(f32::MIN, f32::max));
    let mut closed = false;
    // (runs of slabs of the same section: its segments, from, to)
    let mut runs: Vec<(Vec<[[u64; 2]; 2]>, Vec<[[f64; 2]; 2]>, f32, f32)> = vec![];
    for w in zs.windows(2) {
        let (z0, z1) = (w[0], w[1]);
        if z1 - z0 < 1e-4 {
            continue;
        }
        // (a sloping face across the slab: its distance from a prism's side at the slab's ends is half
        // the slab's height times its normal's z; a flat one within LEVEL none)
        let steep = tris.iter().filter(|t| {
            let (lo, hi) = span(t);
            lo < z1 && hi > z0 && hi - lo > LEVEL
        })
            .filter_map(|t| (t[1] - t[0]).cross(t[2] - t[0]).try_normalize()).map(|n| n.z.abs()).fold(0.0, f32::max);
        let k = (((z1 - z0) / 2.0 * steep / TOL).ceil() as usize).clamp(1, 32);
        for i in 0..k {
            // (its ends the slab's own at its ends: a run goes on across them)
            let (a, b) = (if i == 0 { z0 } else { z0 + (z1 - z0) * i as f32 / k as f32 }, if i + 1 == k { z1 } else { z0 + (z1 - z0) * (i + 1) as f32 / k as f32 });
            let Some(segs) = section(tris, (a + b) / 2.0) else {
                continue;
            };
            closed = true;
            let mut key: Vec<[[u64; 2]; 2]> = segs.iter().map(|s| {
                let (p, q) = (s[0].map(f64::to_bits), s[1].map(f64::to_bits));
                if p <= q { [p, q] } else { [q, p] }
            }).collect();
            key.sort_unstable();
            match runs.last_mut() {
                Some(r) if r.0 == key && r.3 == a => r.3 = b,
                _ => runs.push((key, segs, a, b)),
            }
        }
    }
    let mut out = vec![];
    for (_, segs, z0, z1) in runs {
        for poly in convex_polygons(&segs) {
            out.push(poly.iter().flat_map(|p| [Vector::new(p[0] as f32, p[1] as f32, z0), Vector::new(p[0] as f32, p[1] as f32, z1)]).collect());
        }
    }
    closed.then_some(out)
}

/// The section of a part at height `z`: its segments in x, y; None where it does not close (a
/// corner of it in one segment, or three).
fn section(tris: &[[Vector; 3]], z: f32) -> Option<Vec<[[f64; 2]; 2]>> {
    // (an edge's point at z, the same from both its triangles: from its lower corner by bits)
    let at = |a: Vector, b: Vector| {
        let (a, b) = if (a.x.to_bits(), a.y.to_bits(), a.z.to_bits()) <= (b.x.to_bits(), b.y.to_bits(), b.z.to_bits()) { (a, b) } else { (b, a) };
        let t = (z as f64 - a.z as f64) / (b.z as f64 - a.z as f64);
        [a.x as f64 + (b.x as f64 - a.x as f64) * t, a.y as f64 + (b.y as f64 - a.y as f64) * t]
    };
    let mut segs = vec![];
    for t in tris {
        let hits: Vec<[f64; 2]> = [(0, 1), (1, 2), (2, 0)].iter().filter(|(i, j)| (t[*i].z < z) != (t[*j].z < z)).map(|(i, j)| at(t[*i], t[*j])).collect();
        if let [p, q] = hits[..] {
            if p != q {
                segs.push([p, q]);
            }
        }
    }
    // (a face two bodies of a part share, its segment twice: none, as even-odd has it)
    let mut count: HashMap<[[u64; 2]; 2], usize> = Default::default();
    let canon = |s: &[[f64; 2]; 2]| {
        let (p, q) = (s[0].map(f64::to_bits), s[1].map(f64::to_bits));
        if p <= q { [p, q] } else { [q, p] }
    };
    for s in &segs {
        *count.entry(canon(s)).or_default() += 1;
    }
    segs.retain(|s| count.get(&canon(s)).is_some_and(|n| n % 2 == 1));
    segs.sort_by_key(canon);
    segs.dedup_by_key(|s| canon(s));
    let mut ends: HashMap<[u64; 2], usize> = Default::default();
    for s in &segs {
        for p in s {
            *ends.entry(p.map(f64::to_bits)).or_default() += 1;
        }
    }
    ends.values().all(|n| n % 2 == 0).then_some(segs)
}

/// A section's inside (even-odd: inside where a ray from it crosses its segments an odd number of
/// times) as convex polygons, counter-clockwise.
pub(super) fn convex_polygons(segs: &[[[f64; 2]; 2]]) -> Vec<Vec<[f64; 2]>> {
    let (pos, tris) = inside_triangles(segs);
    merge_convex(&pos, tris).into_iter().map(|p| p.into_iter().map(|i| pos[i]).collect()).collect()
}

/// A section's inside (even-odd) as triangles, counter-clockwise: their corners, their indices (a
/// constrained Delaunay triangulation of its segments).
pub(super) fn inside_triangles(segs: &[[[f64; 2]; 2]]) -> (Vec<[f64; 2]>, Vec<[usize; 3]>) {
    let mut cdt = ConstrainedDelaunayTriangulation::<Point2<f64>>::new();
    let mut at: HashMap<[u64; 2], spade::handles::FixedVertexHandle> = Default::default();
    for s in segs {
        let h: Vec<_> = s.iter().filter_map(|p| match at.get(&p.map(f64::to_bits)) {
            Some(h) => Some(*h),
            None => cdt.insert(Point2::new(p[0], p[1])).ok().inspect(|h| _ = at.insert(p.map(f64::to_bits), *h)),
        }).collect();
        // (one that crosses another, where a file's parts pass through each other: left out)
        if let [a, b] = h[..] {
            if a != b {
                cdt.try_add_constraint(a, b);
            }
        }
    }
    // (inside or out by the constraints crossed from the outer face)
    let mut inside: Vec<Option<bool>> = vec![None; cdt.num_all_faces()];
    let mut queue: VecDeque<usize> = Default::default();
    for f in cdt.inner_faces() {
        for e in f.adjacent_edges() {
            if e.rev().face().is_outer() {
                let i = f.fix().index();
                if inside[i].is_none() {
                    inside[i] = Some(cdt.is_constraint_edge(e.as_undirected().fix()));
                    queue.push_back(i);
                }
            }
        }
    }
    let faces: Vec<_> = cdt.inner_faces().collect();
    let of: HashMap<usize, usize> = faces.iter().enumerate().map(|(k, f)| (f.fix().index(), k)).collect();
    while let Some(i) = queue.pop_front() {
        let f = faces[of[&i]];
        for e in f.adjacent_edges() {
            if let Some(g) = e.rev().face().as_inner() {
                let j = g.fix().index();
                if inside[j].is_none() {
                    inside[j] = Some(inside[i].unwrap_or(false) ^ cdt.is_constraint_edge(e.as_undirected().fix()));
                    queue.push_back(j);
                }
            }
        }
    }
    let pos: Vec<[f64; 2]> = cdt.vertices().map(|v| [v.position().x, v.position().y]).collect();
    let tris: Vec<[usize; 3]> = faces.iter().filter(|f| inside[f.fix().index()] == Some(true)).map(|f| f.vertices().map(|v| v.fix().index())).collect();
    (pos, tris)
}

/// Hertel-Mehlhorn: counter-clockwise triangles merged across their shared edges while the polygon
/// stays convex; at most four times as many pieces as the fewest possible.
fn merge_convex(pos: &[[f64; 2]], tris: Vec<[usize; 3]>) -> Vec<Vec<usize>> {
    let mut polys: Vec<Vec<usize>> = tris.into_iter().map(|t| t.to_vec()).collect();
    let mut owner: HashMap<(usize, usize), usize> = Default::default();
    for (k, p) in polys.iter().enumerate() {
        for i in 0..p.len() {
            owner.insert((p[i], p[(i + 1) % p.len()]), k);
        }
    }
    let turn = |u: [f64; 2], v: [f64; 2], w: [f64; 2]| (v[0] - u[0]) * (w[1] - v[1]) - (v[1] - u[1]) * (w[0] - v[0]);
    // (convex where no corner lies more than 1 um inside the line of its neighbours: a facet's corners
    // from f32 lie off its line by a little; its prism is the hull of its corners, within 1 um of it)
    let len = |u: [f64; 2], v: [f64; 2]| ((v[0] - u[0]).powi(2) + (v[1] - u[1]).powi(2)).sqrt();
    let convex = |p: &[usize]| (0..p.len()).all(|i| {
        let (u, v, w) = (pos[p[(i + p.len() - 1) % p.len()]], pos[p[i]], pos[p[(i + 1) % p.len()]]);
        turn(u, v, w) >= -1e-6 * len(u, w)
    });
    let mut changed = true;
    while changed {
        changed = false;
        for k in 0..polys.len() {
            let mut i = 0;
            while i < polys[k].len() {
                let (a, b) = (polys[k][i], polys[k][(i + 1) % polys[k].len()]);
                let Some(&q) = owner.get(&(b, a)).filter(|q| **q != k && !polys[**q].is_empty()) else {
                    i += 1;
                    continue;
                };
                // (k from b round to a, then q from a round to b, the edge between them gone)
                let p = &polys[k];
                let from_b = |c: &Vec<usize>, s: usize, e: usize| -> Vec<usize> {
                    let start = c.iter().position(|x| *x == s).unwrap_or(0);
                    let mut v = vec![];
                    for j in 0..c.len() {
                        let x = c[(start + j) % c.len()];
                        v.push(x);
                        if x == e {
                            break;
                        }
                    }
                    v
                };
                let mut merged = from_b(p, b, a);
                let tail = from_b(&polys[q], a, b);
                merged.extend(tail.get(1..tail.len().saturating_sub(1)).unwrap_or_default());
                // (one round, each corner once: two pieces that share more than this edge are not merged)
                let mut once = merged.clone();
                once.sort_unstable();
                if once.windows(2).all(|w| w[0] != w[1]) && convex(&merged) {
                    owner.remove(&(a, b));
                    owner.remove(&(b, a));
                    for j in 0..merged.len() {
                        owner.insert((merged[j], merged[(j + 1) % merged.len()]), k);
                    }
                    polys[k] = merged;
                    polys[q].clear();
                    changed = true;
                    i = 0;
                } else {
                    i += 1;
                }
            }
        }
    }
    polys.into_iter().filter(|p| p.len() >= 3).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box's triangles, `lo` to `hi`.
    fn cuboid(lo: [f32; 3], hi: [f32; 3]) -> Vec<[Vector; 3]> {
        let c = |i: usize| Vector::new(if i & 1 != 0 { hi[0] } else { lo[0] }, if i & 2 != 0 { hi[1] } else { lo[1] }, if i & 4 != 0 { hi[2] } else { lo[2] });
        [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]].iter().flat_map(|q| [[c(q[0]), c(q[1]), c(q[2])], [c(q[0]), c(q[2]), c(q[3])]]).collect()
    }

    #[test]
    fn a_box_is_its_hull_a_u_channel_prisms_exact_to_its_inside() {
        // (a box: one part, convex, its hull)
        let (p, made) = pieces(&cuboid([0.0; 3], [1.0, 1.0, 1.0]), true);
        assert_eq!((p.len(), made), (1, Made { convex: 1, ..Default::default() }));
        // (a U-channel 100 mm wide inside, walls 10 mm, 50 mm high, its floor 10 mm, closed: the outline
        // of its front, extruded 200 mm along y)
        let u = [[0.0, 0.0], [0.12, 0.0], [0.12, 0.05], [0.11, 0.05], [0.11, 0.01], [0.01, 0.01], [0.01, 0.05], [0.0, 0.05]];
        let mut tris = vec![];
        let v = |p: [f32; 2], y: f32| Vector::new(p[0], y, p[1]);
        for i in 0..u.len() {
            let (a, b) = (u[i], u[(i + 1) % u.len()]);
            tris.push([v(a, 0.0), v(b, 0.0), v(b, 0.2)]);
            tris.push([v(a, 0.0), v(b, 0.2), v(a, 0.2)]);
        }
        // (its ends: the U as three rectangles, its floor and its walls' ends)
        for (y, flip) in [(0.0, false), (0.2, true)] {
            for q in [[[0.0, 0.0], [0.12, 0.0], [0.12, 0.01], [0.0, 0.01]], [[0.0, 0.01], [0.01, 0.01], [0.01, 0.05], [0.0, 0.05]], [[0.11, 0.01], [0.12, 0.01], [0.12, 0.05], [0.11, 0.05]]] {
                let (a, b, c, d) = (v(q[0], y), v(q[1], y), v(q[2], y), v(q[3], y));
                tris.extend(if flip { [[a, c, b], [a, d, c]] } else { [[a, b, c], [a, c, d]] });
            }
        }
        let (p, made) = pieces(&tris, true);
        assert_eq!((made.cut, made.convex, made.open), (1, 0, 0), "{made:?}");
        // (its floor and two walls, each a box: a point in the channel in none, one in a wall in one)
        let inside = |x: f32, z: f32| p.iter().filter(|(_, s)| s.as_convex_polyhedron().is_some_and(|c| rapier3d::parry::query::PointQuery::contains_point(c, &Pose::IDENTITY, Vector::new(x, 0.1, z)))).count();
        assert_eq!((inside(0.06, 0.03), inside(0.005, 0.03), inside(0.115, 0.04), inside(0.06, 0.005)), (0, 1, 1, 1), "{} pieces", p.len());
        assert!(p.len() <= 4, "{} pieces", p.len());
        // (a plate 100 mm square, 10 mm thick, a square hole of 40 mm in it: the hole in none of its
        // pieces, the plate round it in one; its top 20 um higher at one corner, as a CAD part levelled
        // by a fraction of a degree has it: still one slab)
        let mut plate = vec![];
        let sq = |c: f32, h: f32| [[c - h, c - h], [c + h, c - h], [c + h, c + h], [c - h, c + h]];
        let (outer, hole) = (sq(0.05, 0.05), sq(0.05, 0.02));
        let at = |p: [f32; 2], top: bool| Vector::new(p[0], p[1], if top { 0.01 + if p == [0.1, 0.1] { 2e-5 } else { 0.0 } } else { 0.0 });
        for (ring, out) in [(outer, true), (hole, false)] {
            for i in 0..4 {
                let (a, b) = (ring[i], ring[(i + 1) % 4]);
                let (a, b) = if out { (a, b) } else { (b, a) };
                plate.push([at(a, false), at(b, false), at(b, true)]);
                plate.push([at(a, false), at(b, true), at(a, true)]);
            }
        }
        // (its top and bottom: the frame between the squares, four quads each)
        for i in 0..4 {
            let (a, b, c, d) = (outer[i], outer[(i + 1) % 4], hole[(i + 1) % 4], hole[i]);
            plate.extend([[at(a, true), at(b, true), at(c, true)], [at(a, true), at(c, true), at(d, true)]]);
            plate.extend([[at(a, false), at(c, false), at(b, false)], [at(a, false), at(d, false), at(c, false)]]);
        }
        let (p, made) = pieces(&plate, true);
        assert_eq!((made.cut, made.open), (1, 0), "{made:?}");
        let inside = |x: f32, y: f32| p.iter().filter(|(_, s)| s.as_convex_polyhedron().is_some_and(|c| rapier3d::parry::query::PointQuery::contains_point(c, &Pose::IDENTITY, Vector::new(x, y, 0.005)))).count();
        assert_eq!((inside(0.05, 0.05), inside(0.01, 0.05), inside(0.09, 0.08)), (0, 1, 1), "{} pieces", p.len());
    }

    /// A flat part's outline `ring` (star-shaped about the origin) extruded `h` up: its faces wound outward.
    fn extruded(ring: &[[f32; 2]], h: f32) -> Vec<[Vector; 3]> {
        let (o, top) = (Vector::new(0.0, 0.0, 0.0), Vector::new(0.0, 0.0, h));
        let v = |p: [f32; 2], z: f32| Vector::new(p[0], p[1], z);
        (0..ring.len()).flat_map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            [[o, v(b, 0.0), v(a, 0.0)], [top, v(a, h), v(b, h)], [v(a, 0.0), v(b, 0.0), v(b, h)], [v(a, 0.0), v(b, h), v(a, h)]]
        }).collect()
    }

    #[test]
    fn a_star_wheel_of_fine_arcs_is_cut_a_box_of_a_corner_mid_edge_its_hull() {
        // (a disc 350 mm, 2 mm thick, twelve round pockets 45 mm on 305: its rim in 720 steps, so many
        // points nearly in a plane that Parry's hull of them is not reliably convex: cut, not one hull)
        let ring: Vec<[f32; 2]> = (0..720).map(|k| {
            let a = (k as f32 / 2.0).to_radians();
            let pocket = ((k as f32 / 2.0 + 15.0) % 30.0 - 15.0).abs() < 8.5;
            let r = if pocket { 0.1525 - (0.0225f32.powi(2) - (0.1525 * ((k as f32 / 2.0 + 15.0) % 30.0 - 15.0).to_radians().sin()).powi(2)).max(0.0).sqrt() } else { 0.175 };
            [r * a.cos(), r * a.sin()]
        }).collect();
        let (p, made) = pieces(&extruded(&ring, 0.002), true);
        assert_eq!((made.convex, made.cut), (0, 1), "{made:?}");
        let inside = |x: f32, y: f32| p.iter().filter(|(_, s)| s.as_convex_polyhedron().is_some_and(|c| rapier3d::parry::query::PointQuery::contains_point(c, &Pose::IDENTITY, Vector::new(x, y, 0.001)))).count();
        assert_eq!((inside(0.1525, 0.0), inside(0.1, 0.0)), (0, 1), "a pocket's middle in none, the disc in one");
        // (a box whose bottom has a corner in the middle of an edge: no edge of two triangles there, its
        // volume its hull's: convex, its hull)
        let mut b = cuboid([0.0; 3], [1.0, 1.0, 1.0]);
        let (m, c0, c1) = (Vector::new(0.5, 0.0, 0.0), Vector::new(0.0, 0.0, 0.0), Vector::new(1.0, 0.0, 0.0));
        let k = b.iter().position(|t| t.contains(&c0) && t.contains(&c1) && t.iter().all(|v| v.z == 0.0)).unwrap();
        let other = *b[k].iter().find(|v| **v != c0 && **v != c1).unwrap();
        // (the triangle (c0, other, c1) in two, its edge c1 to c0 through m, wound as it was)
        b[k] = [other, m, c0];
        b.push([other, c1, m]);
        let (p, made) = pieces(&b, true);
        assert_eq!((p.len(), made.convex), (1, 1), "{made:?}");
    }
}



