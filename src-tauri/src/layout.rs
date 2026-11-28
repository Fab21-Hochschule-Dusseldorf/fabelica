//! What is drawn over the diagram, placed without overlaps (z3): faceplates near the components
//! they belong to, apart from each other and from those already there, inside the canvas, the
//! diagram's other components left uncovered where there is room.
use serde::Deserialize;
use z3::ast::{Bool, Int};
use z3::{Optimize, Params, SatResult};

/// A box `[x0, y0, x1, y1]` in screen pixels.
pub type Rect = [i64; 4];

#[derive(Deserialize, Debug)]
pub struct Layout {
    /// the canvas: width, height
    pub area: [i64; 2],
    /// what to place: each its size and the box it belongs to (its component)
    pub boxes: Vec<([i64; 2], Rect)>,
    /// what is there already and stays (faceplates placed before, moved by hand)
    pub fixed: Vec<Rect>,
    /// what is better not covered (the diagram's components)
    pub avoid: Vec<Rect>,
    /// the space kept between boxes
    pub gap: i64,
}

/// Each box's top-left corner; None: no room for them all apart (a canvas too small for them).
// ponytail: integer boxes, an optimum within 2 s (else the best one found by then)
pub fn place(l: &Layout) -> Option<Vec<[i64; 2]>> {
    let opt = Optimize::new();
    let mut params = Params::new();
    params.set_u32("timeout", 2000);
    opt.set_params(&params);
    let n = Int::from_i64;
    let g = l.gap;
    let plus = |a: &Int, v: i64| Int::add(&[a.clone(), n(v)]);
    let abs = |a: Int| a.ge(&n(0)).ite(&a, &a.unary_minus());
    // (apart: left of it, right of it, above or below it, `g` between)
    let apart = |x: &Int, y: &Int, w: i64, h: i64, r: Rect| Bool::or(&[plus(x, w + g).le(&n(r[0])), x.ge(&n(r[2] + g)), plus(y, h + g).le(&n(r[1])), y.ge(&n(r[3] + g))]);
    let at: Vec<(Int, Int)> = (0..l.boxes.len()).map(|k| (Int::new_const(format!("x{k}")), Int::new_const(format!("y{k}")))).collect();
    let mut cost = vec![];
    for (k, (&([w, h], anchor), (x, y))) in l.boxes.iter().zip(&at).enumerate() {
        // inside the canvas; its own component in sight; apart from what is there
        opt.assert(&x.ge(&n(0)));
        opt.assert(&y.ge(&n(0)));
        opt.assert(&plus(x, w).le(&n(l.area[0])));
        opt.assert(&plus(y, h).le(&n(l.area[1])));
        opt.assert(&apart(x, y, w, h, anchor));
        for r in &l.fixed {
            opt.assert(&apart(x, y, w, h, *r));
        }
        // apart from the others placed with it
        for (&([w2, h2], _), (x2, y2)) in l.boxes.iter().zip(&at).take(k) {
            opt.assert(&Bool::or(&[plus(x, w + g).le(x2), plus(x2, w2 + g).le(x), plus(y, h + g).le(y2), plus(y2, h2 + g).le(y)]));
        }
        // (the diagram's components left uncovered: first, each one weighed alike)
        for r in &l.avoid {
            opt.assert_soft(&apart(x, y, w, h, *r), 1u32, None);
        }
        // near its component: its middle to the component's, as the crow flies along the axes
        let (cx, cy) = ((anchor[0] + anchor[2]) / 2, (anchor[1] + anchor[3]) / 2);
        cost.push(abs(Int::sub(&[plus(x, w / 2), n(cx)])));
        cost.push(abs(Int::sub(&[plus(y, h / 2), n(cy)])));
    }
    if !cost.is_empty() {
        opt.minimize(&Int::add(&cost));
    }
    match opt.check(&[]) {
        SatResult::Unsat => return None,
        SatResult::Sat | SatResult::Unknown => {}
    }
    let m = opt.get_model()?;
    at.iter().map(|(x, y)| Some([m.eval(x, true)?.as_i64()?, m.eval(y, true)?.as_i64()?])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: Rect, b: Rect) -> bool {
        a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
    }

    /// Three faceplates for three components side by side: each near its own, none over another,
    /// nor over a component, all on the canvas.
    #[test]
    fn faceplates_go_apart() {
        let parts: [Rect; 3] = [[100, 300, 140, 340], [200, 300, 240, 340], [300, 300, 340, 340]];
        let l = Layout { area: [800, 600], boxes: parts.iter().map(|p| ([200, 120], *p)).collect(), fixed: vec![[0, 0, 210, 90]], avoid: parts.to_vec(), gap: 8 };
        let at = place(&l).expect("room for them");
        let rects: Vec<Rect> = at.iter().map(|&[x, y]| [x, y, x + 200, y + 120]).collect();
        for (k, r) in rects.iter().enumerate() {
            assert!(r[0] >= 0 && r[1] >= 0 && r[2] <= 800 && r[3] <= 600, "{r:?}");
            assert!(!overlap(*r, l.fixed[0]) && parts.iter().all(|p| !overlap(*r, *p)), "{r:?} covers something");
            assert!(rects[..k].iter().all(|o| !overlap(*r, *o)), "{rects:?}");
            // (near its own: its middle within a faceplate's reach of the component's)
            let (cx, cy) = ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
            assert!((cx - (parts[k][0] + parts[k][2]) / 2).abs() + (cy - (parts[k][1] + parts[k][3]) / 2).abs() < 450, "{k}: {r:?}");
        }
        // (no room: said, not overlapped)
        assert!(place(&Layout { area: [250, 150], boxes: vec![([200, 120], [10, 10, 20, 20]), ([200, 120], [30, 10, 40, 20])], fixed: vec![], avoid: vec![], gap: 8 }).is_none());
    }
}
