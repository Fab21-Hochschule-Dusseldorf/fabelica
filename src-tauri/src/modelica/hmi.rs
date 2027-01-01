//! A PEA's operator picture (VDI/VDE/NAMUR 2658-2, its classes as the draft of 2018-01 has them): the
//! diagram is the P&ID. Its process parts are the picture's objects at their places, the net's boundaries
//! its terminations, a joint a junction; a connection of two fluid ports a pipe, an indicator's to what it
//! measures a measurement line. A controller (PIDCtrl) is an object at its place, with a function line to
//! the indicator it takes its value from and to the actuator it drives. The rest (drives, the other MTP
//! blocks, the net's medium) is not in the picture. A valve, a pump or an agitator shows the active element that drives it (through its drive),
//! an indicator the view or monitor its value goes to; `__fabelica(hmi = "LevelLimits")` on a part says
//! which, where there are more. Coordinates in pixels, from the top left, y down; an object's X, Y the top left of its
//! symbol unturned, turned about its centre by Rotation (counter-clockwise, 0: its flow left to right).
use super::*;

/// What a part is in the picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum Shape {
    /// a symbol: a vessel, a valve, a pump, an indicator … (VisualObject)
    Visual,
    /// a branch of three pipes (Junction)
    Junction,
    /// where the picture's net ends (Termination)
    Termination,
}

/// A port of an object: its connector's name, a measuring point (else a nozzle), a logical port (a
/// function line's), where it is.
#[derive(Debug, Serialize)]
pub struct Port {
    pub name: String,
    pub measure: bool,
    pub function: bool,
    pub x: f64,
    pub y: f64,
}

/// An object of the picture: its part, its name there (its data assembly's tag, else the part's), its
/// shape, its box and turn, the data assembly it shows (none: a static symbol), its ports.
#[derive(Debug, Serialize)]
pub struct Obj {
    pub part: String,
    pub tag: String,
    pub shape: Shape,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub rot: f64,
    pub link: Option<String>,
    pub ports: Vec<Port>,
}

/// A line: a pipe, a measurement line or a function line, from (object, port) to (object, port), its
/// corners (ends included), the connection it is (its ends as written; none, a function line through the
/// data assembly a symbol shows). A measurement line from what is measured to the indicator, a function
/// line as the signal goes, to the controller or from it.
#[derive(Debug, Serialize)]
pub struct Line {
    pub measure: bool,
    pub function: bool,
    pub ends: (String, String),
    pub a: (usize, usize),
    pub b: (usize, usize),
    pub path: Vec<(f64, f64)>,
}

#[derive(Debug, Serialize)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub objects: Vec<Obj>,
    pub lines: Vec<Line>,
}

/// The active elements a valve's, a pump's or an agitator's symbol shows; the indicators an indicator's, monitors first.
const ACTIVE: [&str; 8] = ["BinVlv", "MonBinVlv", "AnaVlv", "MonAnaVlv", "BinDrv", "MonBinDrv", "AnaDrv", "MonAnaDrv"];
const VIEWS: [&str; 6] = ["AnaMon", "DIntMon", "BinMon", "AnaView", "DIntView", "BinView"];

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Static,
    Actuator,
    Indicator,
    Junction,
    Termination,
}

/// A part's role in the picture, by its class; none: not in it.
fn role(class: &str) -> Option<Role> {
    let c = class.strip_prefix("Fabelica.Process.")?;
    Some(match c {
        "Net.NetMedium" => return None,
        "Net.PressureBoundary" | "Net.FlowBoundary" => Role::Termination,
        "Fittings.Joint" => Role::Junction,
        _ if c.starts_with("Valves.") || c.starts_with("Pumps.") || c == "Vessels.Agitator" => Role::Actuator,
        // (a refrigeration cycle's superheat and subcooling indicators too)
        _ if c.ends_with("Indicator") => Role::Indicator,
        _ => Role::Static,
    })
}

/// The picture of a diagram's plant, its MTP blocks `mtp` (instance, class): none if it has no process
/// part. Err: a part whose data assembly is not clear.
pub fn picture(items: &[Item], lib: &MoLib, scope: &str, mtp: &[(&str, &str)]) -> Result<Option<Picture>, String> {
    struct Part<'a> {
        inst: String,
        class: String,
        x: f64,
        y: f64,
        rot: &'a str,
        kx: f64,
        ky: f64,
        decl: &'a str,
        mods: &'a str,
    }
    let parts: Vec<Part> = items.iter().filter_map(|it| {
        let Item::Sym { sym, x, y, rot, attrs, extra } = it else { return None };
        let k: Vec<f64> = attrs.get("MoScale").map_or(vec![1.0, 1.0], |s| s.split_whitespace().filter_map(|v| v.parse().ok()).collect());
        Some(Part {
            inst: attrs.get("InstName")?.clone(),
            class: lib.resolve(scope, sym)?,
            x: *x as f64 / K,
            y: *y as f64 / K,
            rot,
            kx: k.first().copied().unwrap_or(1.0),
            ky: k.get(1).copied().unwrap_or(1.0),
            decl: extra.first().map_or("", |s| s),
            mods: attrs.get("Modifiers").map_or("", |s| s),
        })
    }).collect();
    let shown: Vec<(&Part, Role)> = parts.iter().filter_map(|p| Some((p, role(&p.class)?))).collect();
    if shown.is_empty() {
        return Ok(None);
    }
    let class_of = |n: &str| parts.iter().find(|p| p.inst == n).map(|p| p.class.as_str());
    let mtp_class = |n: &str| mtp.iter().find(|(i, _)| *i == n).map(|(_, c)| *c);
    // (who is wired to whom: connections, and a modifier that names another part, `Open = V102.Ctrl`)
    let mut next: Vec<(String, String)> = vec![];
    for it in items {
        if let Item::Conn { a, b, .. } = it {
            if let (Some((x, _)), Some((y, _))) = (a.split_once('.'), b.split_once('.')) {
                next.push((x.to_string(), y.to_string()));
            }
        }
    }
    for p in &parts {
        let t = lex(p.mods);
        for w in t.windows(2) {
            let id = &p.mods[w[0].s..w[0].e];
            if w[0].k == Kind::Ident && &p.mods[w[1].s..w[1].e] == "." && id != p.inst && class_of(id).is_some() {
                next.push((p.inst.clone(), id.to_string()));
            }
        }
    }
    let near = |n: &str| -> Vec<&str> { next.iter().filter_map(|(a, b)| if a == n { Some(b.as_str()) } else if b == n { Some(a.as_str()) } else { None }).collect() };
    // (the data assembly a part shows: its annotation's, else the nearest of `wanted` through blocks of
    // `through`, the first kind of `wanted` found among them; none found, none)
    let link = |p: &Part, wanted: &[&str], through: &str| -> Result<Option<String>, String> {
        if let Some(n) = hmi_of(p.decl) {
            return match mtp_class(&n) {
                Some(c) if wanted.contains(&c) => Ok(Some(n)),
                Some(c) => Err(format!("{}: `__fabelica(hmi = \"{n}\")` names a {c}; its symbol shows one of {}", p.inst, wanted.join(", "))),
                None => Err(format!("{}: `__fabelica(hmi = \"{n}\")` names no MTP block of the diagram", p.inst)),
            };
        }
        let (mut seen, mut ring, mut found) = (vec![p.inst.as_str()], vec![p.inst.as_str()], vec![]);
        while found.is_empty() && !ring.is_empty() {
            let mut out = vec![];
            for n in ring {
                for m in near(n) {
                    if seen.contains(&m) {
                        continue;
                    }
                    seen.push(m);
                    match mtp_class(m) {
                        Some(c) if wanted.contains(&c) => found.push((wanted.iter().position(|w| *w == c).unwrap(), m)),
                        Some(_) => {}
                        None if class_of(m).is_some_and(|c| c.starts_with(through)) => out.push(m),
                        None => {}
                    }
                }
            }
            ring = out;
        }
        // (an indicator's: a monitor before a view; the same kind twice, the user says which)
        let rank = |k: usize| if wanted == VIEWS { usize::from(k > 2) } else { 0 };
        let best = found.iter().map(|(k, _)| rank(*k)).min();
        let mut top: Vec<&str> = found.iter().filter(|(k, _)| Some(rank(*k)) == best).map(|(_, m)| *m).collect();
        top.sort();
        top.dedup();
        match top.as_slice() {
            [] => Ok(None),
            [one] => Ok(Some(one.to_string())),
            more => Err(format!("{}: its symbol in the operator picture shows one of {}: say which by `__fabelica(hmi = \"{}\")` in its annotation", p.inst, more.join(", "), more[0])),
        }
    };
    let mut objects = vec![];
    for (p, r) in &shown {
        let linked = match r {
            Role::Actuator => link(p, &ACTIVE, "Fabelica.Automation.Drives.")?,
            Role::Indicator => link(p, &VIEWS, "Fabelica.Automation.Instrumentation.")?,
            _ => hmi_of(p.decl).map(|n| Err(format!("{}: `__fabelica(hmi = \"{n}\")`: a {} shows no data assembly", p.inst, p.class))).transpose()?,
        };
        let (a, b) = xform(p.rot, 1, 0);
        // (+ 0.0: not -0)
        let rot = (-(b as f64)).atan2(a as f64).to_degrees().rem_euclid(360.0).round() + 0.0;
        let shape = match r {
            Role::Junction => Shape::Junction,
            Role::Termination => Shape::Termination,
            _ => Shape::Visual,
        };
        let (w, h) = (20.0 * p.kx, 20.0 * p.ky);
        objects.push(Obj { part: p.inst.clone(), tag: linked.clone().unwrap_or_else(|| p.inst.clone()), shape, x: p.x - w / 2.0, y: p.y - h / 2.0, w, h, rot, link: linked, ports: vec![] });
    }
    // (the lines: two fluid ports a pipe; an indicator's port and the other end's a measurement line, from it)
    let names: Vec<String> = objects.iter().map(|o: &Obj| o.part.clone()).collect();
    let at = |o: &str| names.iter().position(|x| x == o);
    // (each shown part's connectors, their domains and directions, in its class's order: read once)
    let pins: Vec<Vec<(String, String, String)>> = shown.iter().map(|(p, _)| lib.symbol_in("", &p.class).map_or(vec![], |s| s.pins.iter().map(|q| (q.name.clone(), q.domain.clone(), q.dir.clone())).collect())).collect();
    let pin_of = |o: usize, conn: &str| {
        let pin = conn.split('[').next().unwrap_or(conn);
        pins[o].iter().find(|(n, ..)| n == pin)
    };
    let domain = |o: usize, conn: &str| pin_of(o, conn).map_or("", |(_, d, _)| d.as_str());
    // (an indicator's end of a measurement line: what it measures with, its Measure, not an output, PV …)
    let measuring = |o: usize, conn: &str| shown[o].1 == Role::Indicator && !pin_of(o, conn).is_some_and(|(.., dir)| dir == "out");
    let mut lines = vec![];
    for it in items {
        let Item::Conn { a: a_end, b: b_end, p, .. } = it else { continue };
        let (Some((ia, ca)), Some((ib, cb))) = (a_end.split_once('.'), b_end.split_once('.')) else { continue };
        let (Some(oa), Some(ob)) = (at(ia), at(ib)) else { continue };
        let indicator = |o: usize| shown[o].1 == Role::Indicator;
        let fluid = domain(oa, ca) == "fluid" && domain(ob, cb) == "fluid";
        let mut path: Vec<(f64, f64)> = p.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0] as f64 / K, c[1] as f64 / K)).collect();
        // (a connection written without its line, as another tool may: from centre to centre, not left out)
        if path.len() < 2 {
            let centre = |o: usize| (objects[o].x + objects[o].w / 2.0, objects[o].y + objects[o].h / 2.0);
            path = vec![centre(oa), centre(ob)];
        }
        let (from, to) = if fluid {
            ((oa, ca), (ob, cb))
        } else if measuring(ob, cb) && !indicator(oa) {
            ((oa, ca), (ob, cb))
        } else if measuring(oa, ca) && !indicator(ob) {
            path.reverse();
            ((ob, cb), (oa, ca))
        } else {
            continue;
        };
        let (Some(&start), Some(&end)) = (path.first(), path.last()) else { continue };
        let mut port = |(o, c): (usize, &str), (x, y): (f64, f64)| -> usize {
            let name = match objects[o].shape {
                Shape::Termination => "Nozzle".to_string(),
                // (its ports in its class's order: Nozzle1 … 3)
                Shape::Junction => format!("Nozzle{}", pins[o].iter().position(|(n, ..)| n == c).map_or(1, |k| k + 1)),
                Shape::Visual => c.to_string(),
            };
            let ports = &mut objects[o].ports;
            ports.iter().position(|q| q.name == name).unwrap_or_else(|| {
                ports.push(Port { name, measure: !fluid, function: false, x, y });
                ports.len() - 1
            })
        };
        let a = (from.0, port(from, start));
        let b = (to.0, port(to, end));
        // (a connection written twice: one line, its id and name one in the MTP)
        if lines.iter().any(|l: &Line| (l.a, l.b) == (a, b) || (l.a, l.b) == (b, a)) {
            continue;
        }
        lines.push(Line { measure: !fluid, function: false, ends: (a_end.clone(), b_end.clone()), a, b, path });
    }
    // (a controller: an object at its place, and a function line to each symbol it is wired to, the part
    // itself or the one that shows the data assembly at the other end; from an indicator to it, from it to
    // an actuator, as its pin is an input or an output: sheet 2, table 3, rules 20 and 24)
    for p in parts.iter().filter(|p| mtp_class(&p.inst) == Some("PIDCtrl")) {
        let c = objects.len();
        let (w, h) = (20.0 * p.kx, 20.0 * p.ky);
        objects.push(Obj { part: p.inst.clone(), tag: p.inst.clone(), shape: Shape::Visual, x: p.x - w / 2.0, y: p.y - h / 2.0, w, h, rot: 0.0, link: Some(p.inst.clone()), ports: vec![] });
        let outs: Vec<String> = lib.symbol_in("", &p.class).map_or(vec![], |s| s.pins.into_iter().filter(|q| q.dir == "out").map(|q| q.name).collect());
        let centre = |o: &Obj| (o.x + o.w / 2.0, o.y + o.h / 2.0);
        for it in items {
            let Item::Conn { a: a_end, b: b_end, p: drawn, .. } = it else { continue };
            for (mine, other, forward) in [(a_end, b_end, true), (b_end, a_end, false)] {
                let (Some((ic, pc)), Some((io, po))) = (mine.split_once('.'), other.split_once('.')) else { continue };
                let Some(o) = objects[..c].iter().position(|o| o.shape == Shape::Visual && (o.part == io || o.link.as_deref() == Some(io))).filter(|_| ic == p.inst) else { continue };
                let direct = objects[o].part == io;
                // (its line as drawn where it joins the two, from the controller; else from centre to centre)
                let mut path: Vec<(f64, f64)> = drawn.chunks(2).filter(|k| k.len() == 2).map(|k| (k[0] as f64 / K, k[1] as f64 / K)).collect();
                if !forward {
                    path.reverse();
                }
                if !direct || path.len() < 2 {
                    path = vec![centre(&objects[c]), centre(&objects[o])];
                }
                let out = outs.iter().any(|n| n == pc.split('[').next().unwrap_or(pc));
                let (from, to) = if out { ((c, pc), (o, po)) } else {
                    path.reverse();
                    ((o, po), (c, pc))
                };
                let mut port = |(o, name): (usize, &str), (x, y): (f64, f64)| {
                    let ports = &mut objects[o].ports;
                    ports.iter().position(|q| q.function && q.name == name).unwrap_or_else(|| {
                        ports.push(Port { name: name.to_string(), measure: false, function: true, x, y });
                        ports.len() - 1
                    })
                };
                let (start, end) = (path[0], path[path.len() - 1]);
                let (a, b) = ((from.0, port(from, start)), (to.0, port(to, end)));
                if !lines.iter().any(|l: &Line| (l.a, l.b) == (a, b) || (l.a, l.b) == (b, a)) {
                    let ends = if direct { (a_end.clone(), b_end.clone()) } else { (String::new(), String::new()) };
                    lines.push(Line { measure: false, function: true, ends, a, b, path });
                }
            }
        }
    }
    // (a junction's three nozzles and a termination's one, whether connected or not: their classes have them)
    for o in objects.iter_mut() {
        let names: &[&str] = match o.shape {
            Shape::Junction => &["Nozzle1", "Nozzle2", "Nozzle3"],
            Shape::Termination => &["Nozzle"],
            Shape::Visual => &[],
        };
        for n in names {
            if !o.ports.iter().any(|q| q.name == *n) {
                let (x, y) = (o.x + o.w / 2.0, o.y + o.h / 2.0);
                o.ports.push(Port { name: n.to_string(), measure: false, function: false, x, y });
            }
        }
    }
    Ok(Some(fit(objects, lines)))
}

/// A diagram's picture from its parts, as the editor shows it: its MTP blocks found by their classes,
/// whether the diagram is a PEA yet or not.
pub fn of_items(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<Option<Picture>, String> {
    let text = diagram::write(items)?;
    of_lib(items, &MoLib::for_dir(dir, libs), &scope_of(&text))
}

/// As [of_items], with the library and scope at hand (the diagram's problems).
pub fn of_lib(items: &[Item], lib: &MoLib, scope: &str) -> Result<Option<Picture>, String> {
    let mtp: Vec<(String, &str)> = items.iter().filter_map(|it| {
        let Item::Sym { sym, attrs, .. } = it else { return None };
        let class = lib.resolve(scope, sym)?;
        let block = mtp::BLOCKS.iter().find(|b| class.strip_prefix("Fabelica.Automation.MTP.") == Some(b.class))?;
        Some((attrs.get("InstName")?.clone(), block.class))
    }).collect();
    let refs: Vec<(&str, &str)> = mtp.iter().map(|(i, c)| (i.as_str(), *c)).collect();
    picture(items, lib, scope, &refs)
}

/// The picture in pixels: the plant's box with a margin, scaled into 1920 by 1080 (sheet 2's picture).
fn fit(mut objects: Vec<Obj>, mut lines: Vec<Line>) -> Picture {
    let mut xs: Vec<f64> = vec![];
    let mut ys: Vec<f64> = vec![];
    for o in &objects {
        // (turned a quarter, its box across)
        let (w, h) = if (o.rot / 90.0) as i64 % 2 == 1 { (o.h, o.w) } else { (o.w, o.h) };
        let (cx, cy) = (o.x + o.w / 2.0, o.y + o.h / 2.0);
        xs.extend([cx - w / 2.0, cx + w / 2.0]);
        ys.extend([cy - h / 2.0, cy + h / 2.0]);
    }
    for l in &lines {
        xs.extend(l.path.iter().map(|p| p.0));
        ys.extend(l.path.iter().map(|p| p.1));
    }
    let m = 10.0;
    let (x0, y0) = (xs.iter().cloned().fold(f64::INFINITY, f64::min) - m, ys.iter().cloned().fold(f64::INFINITY, f64::min) - m);
    let (x1, y1) = (xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + m, ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + m);
    let s = (1920.0 / (x1 - x0)).min(1080.0 / (y1 - y0));
    let px = |v: f64, o: f64| ((v - o) * s * 10.0).round() / 10.0;
    for o in objects.iter_mut() {
        (o.x, o.y, o.w, o.h) = (px(o.x, x0), px(o.y, y0), px(o.w, 0.0), px(o.h, 0.0));
        for q in o.ports.iter_mut() {
            (q.x, q.y) = (px(q.x, x0), px(q.y, y0));
        }
    }
    for l in lines.iter_mut() {
        for p in l.path.iter_mut() {
            *p = (px(p.0, x0), px(p.1, y0));
        }
    }
    Picture { width: ((x1 - x0) * s).round() as u32, height: ((y1 - y0) * s).round() as u32, objects, lines }
}

/// A part's `__fabelica(hmi = "…")`: the data assembly its symbol shows.
fn hmi_of(decl: &str) -> Option<String> {
    let t = lex(decl);
    let tx = |k: usize| t.get(k).map_or("", |x| &decl[x.s..x.e]);
    let from = (0..t.len()).find(|&k| tx(k) == "__fabelica")?;
    (from..t.len()).find(|&k| tx(k) == "hmi" && tx(k + 1) == "=" && t.get(k + 2).is_some_and(|x| x.k == Kind::Str)).map(|k| tx(k + 2).trim_matches('"').to_string())
}

#[cfg(test)]
mod tests {
    use crate::modelica::{mtp, EXAMPLES};

    /// LevelLoopPEA's controller in its picture (sheet 2, table 3, rules 20 and 24): LIC301 an object that
    /// shows its PIDCtrl, a function line from the level indicator to it and one from it to the feed valve
    /// (through the AnaVlv the valve's symbol shows); in the MTP FunctionLines between logical ports, each
    /// end linked to its object's port.
    #[test]
    fn a_controller_is_in_the_picture_with_its_function_lines() {
        let text = EXAMPLES.iter().find(|e| e.0 == "LevelLoopPEA").unwrap().1;
        let pea = mtp::pea_of(text, None, &[]).unwrap_or_else(|e| panic!("{e}"));
        let pic = pea.picture.as_ref().unwrap();
        assert_eq!(pic.objects.iter().find(|o| o.part == "LIC301").and_then(|o| o.link.as_deref()), Some("LIC301"));
        let f: Vec<(&str, &str, &str)> = pic.lines.iter().filter(|l| l.function).map(|l| (pic.objects[l.a.0].part.as_str(), pic.objects[l.b.0].part.as_str(), l.ends.0.as_str())).collect();
        assert_eq!(f, [("lt301", "LIC301", "lt301.PV"), ("LIC301", "v301", "")], "as the signal goes; the one through V301 no connection of the diagram");
        for l in &pic.lines {
            let (a, b) = (&pic.objects[l.a.0].ports[l.a.1], &pic.objects[l.b.0].ports[l.b.1]);
            assert_eq!(((a.x, a.y), (b.x, b.y)), (l.path[0], *l.path.last().unwrap()), "{l:?}");
        }
        let aml = mtp::aml(&pea, &mtp::MtpTarget::default(), "2027-01-01T00:00:00Z");
        assert_eq!(aml.matches("RefBaseSystemUnitPath=\"MTPHMISUCLib/Connection/FunctionLine\"").count(), 2);
        assert_eq!(aml.matches("RefBaseSystemUnitPath=\"MTPHMISUCLib/PortObject/LogicalPort\"").count(), 8, "two on each line, one at each end's object");
        let links: Vec<&str> = aml.split("RefPartnerSide").skip(1).map(|s| s.split('"').nth(1).unwrap().split(':').next().unwrap()).collect();
        assert!(links.iter().all(|id| aml.contains(&format!(" ID=\"{id}\""))), "every link between ports of the picture");
    }
}
