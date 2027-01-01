//! modelica.rs's tests: its parser and writer, its symbols, its runs; and, the larger part, the
//! Fabelica library's blocks and the examples against what they are to do.
use super::*;

const TANK: &str = include_str!("../../../examples/TankWithPlc.mo");

#[test]
fn values() {
    let v = parse_value("Placement(transformation(origin = {-90, 30}, extent = {{-10, -10}, {10, 10}}, rotation = -90))");
    let tr = v.get("transformation").unwrap();
    assert_eq!(tr.get("origin").and_then(V::nums), Some(vec![-90.0, 30.0]));
    assert_eq!(tr.get("extent").and_then(V::pts), Some(vec![(-10.0, -10.0), (10.0, 10.0)]));
    assert_eq!(tr.get("rotation").and_then(V::num), Some(-90.0));
    assert_eq!(parse_value("2*x"), V::Other);
    assert!(parse_value("Line(points = {{0, 0}, {1, 2}}, pattern = LinePattern.Dash)").get("pattern").unwrap().is_ref("Dash"));
}

#[test]
fn placements_round_trip() {
    // every orientation and a size survive Modelica → canvas → Modelica
    for q in 0..4 {
        for fx in [1.0, -1.0] {
            let (w, h) = (20.0 * fx, 10.0);
            let text = format!("transformation(origin = {{6, -4}}, extent = {{{{{}, {}}}, {{{}, {}}}}}, rotation = {})", -w, -h, w, h, q * 90);
            let p = place_of(&parse_value(&text)).unwrap();
            assert_eq!(place_of(&parse_value(&transformation(&p))).unwrap(), p, "{text}");
        }
    }
    // an extent off the origin: the anchor is its centre
    let p = place_of(&parse_value("transformation(extent = {{40, 20}, {60, 40}})")).unwrap();
    assert_eq!((p.x, p.y, p.rot.as_str()), (400, -240, "R0"));
}

#[test]
fn diagram_items_and_unchanged_file() {
    let items = load(TANK);
    assert_eq!(write(&items).unwrap(), TANK, "nothing edited: the very same file");
    let syms: Vec<_> = items.iter().filter(|i| matches!(i, Item::Sym { .. })).collect();
    let conns = items.iter().filter(|i| matches!(i, Item::Conn { .. })).count();
    assert_eq!((syms.len(), conns), (18, 16));
    let by = |n: &str| syms.iter().find_map(|i| match i { Item::Sym { attrs, x, y, rot, .. } if attrs["InstName"] == n => Some((*x, *y, rot.clone(), attrs.clone())), _ => None }).unwrap();
    assert_eq!(by("feed").0, -800);
    assert_eq!(by("feed").3["Modifiers"], "Pressure = 3, Temperature = 60, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater");
    assert_eq!(by("sink").2, "M0", "a reversed extent mirrors");
    assert_eq!(by("tank").3["MoScale"], "2 2");
    assert_eq!(by("H101_Q").2, "R270", "rotation 90: a quarter turn counter-clockwise on screen");
}

/// A tool, not a check: the pins each connection of the diagram in $PINS_FILE names, in Modelica's
/// coordinates (`PIN a x y b x y`), to draw an example's lines by script (vectors' elements not).
#[test]
#[ignore]
fn pins_of_a_diagram() {
    let lib = MoLib::for_dir(None, &[]);
    let items = load(&std::fs::read_to_string(std::env::var("PINS_FILE").unwrap()).unwrap());
    let pin = |r: &str| -> Option<(f64, f64)> {
        let (inst, pin) = r.split_once('.')?;
        let Some(Item::Sym { sym, x, y, rot, attrs, .. }) = items.iter().find(|i| matches!(i, Item::Sym { attrs, .. } if attrs.get("InstName").is_some_and(|n| n == inst))) else { return None };
        let p = lib.symbol(sym)?.pins.into_iter().find(|p| p.name == pin)?;
        let k = sym_place(*x, *y, rot, attrs);
        let (dx, dy) = xform(rot, (p.x as f64 * k.kx).round() as i32, (p.y as f64 * k.ky).round() as i32);
        Some(((x + dx) as f64 / K, -((y + dy) as f64) / K))
    };
    for it in &items {
        if let Item::Conn { a, b, .. } = it {
            let f = |p: Option<(f64, f64)>| p.map_or("? ?".to_string(), |(x, y)| format!("{x} {y}"));
            println!("PIN {a} {} {b} {}", f(pin(a)), f(pin(b)));
        }
    }
}

/// Each connection's ends lie on the pins it names, in every example of the Fabelica library: placements,
/// orientations, sizes and the symbols' pins agree.
/// An unsaved diagram's own classes have their symbols: the pendulum example opened from the start
/// page, in no folder, its cart and controller written inside it; the MSL's are still found after them.
#[test]
fn a_diagram_s_own_classes_have_symbols() {
    let text = EXAMPLES.iter().find(|e| e.0 == "InvertedPendulum").unwrap().1;
    let raw: String = load(text).iter().filter_map(|it| if let Item::Raw { line } = it { Some(line.as_str()) } else { None }).collect();
    let lib = MoLib::for_dir(None, &[]);
    assert!(lib.symbol_in("InvertedPendulum", "CartPendulum").is_none());
    let lib = lib.with_text(&raw);
    for n in ["CartPendulum", "SwingUpAndBalance", "Modelica.Blocks.Sources.Constant", "Fabelica.Interfaces.RealOutput"] {
        assert!(lib.symbol_in("InvertedPendulum", n).is_some(), "{n}");
    }
    assert_eq!(lib.symbol_in("InvertedPendulum", "CartPendulum").unwrap().pins.len(), 6);
}

/// Where connection end `r` (`tank.N[1]`) is, in the diagram's internal coordinates, as the canvas
/// places it; and the pin's own place in its symbol.
fn pin_at(file: &str, items: &[Item], lib: &MoLib, r: &str) -> ((i32, i32), (f64, f64)) {
    // (a vector's element: at its height over the part's (a tank's ShellLength, a reactor's
    // Height), PortHeights or MeasuringPointHeights as it sets them, else its class's: a
    // drum's feed at its bottom, its steam at its top)
    let frac = |attrs: &BTreeMap<String, String>, sym: &str, v: &str, i: usize| -> f64 {
        let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
        let after = |k: &str| mods.split(&format!("{k} = ")).nth(1).map(str::to_string);
        let h = after("ShellLength").or_else(|| after("Height")).and_then(|r| r.split(|c| c == ',' || c == ')').next().and_then(|x| x.trim().parse::<f64>().ok())).unwrap_or(1.0);
        let list = after(if v == "N" { "PortHeights" } else { "MeasuringPointHeights" }).and_then(|r| r.strip_prefix('{').and_then(|r| r.split('}').next()).map(|l| l.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect::<Vec<_>>()));
        match list {
            Some(l) => l[i - 1] / h,
            None if sym.ends_with("SteamDrum") && v == "N" => [0.0, 1.0][i - 1],
            None => 0.0,
        }
    };
    let (inst, pin) = r.split_once('.').unwrap_or((r, ""));
    let Some(Item::Sym { sym, x, y, rot, attrs, .. }) = items.iter().find(|i| matches!(i, Item::Sym { attrs, .. } if attrs.get("InstName").is_some_and(|n| n == inst))) else { panic!("{inst}") };
    // (as the app looks it up: within the diagram's model, whose own classes the pendulum's parts are)
    let d = lib.symbol_in(file, sym).unwrap_or_else(|| panic!("symbol {sym}"));
    let (pin, el) = pin.split_once('[').map_or((pin, None), |(n, i)| (n, i.trim_end_matches(']').parse::<usize>().ok()));
    // (a connector its class has only on a condition, a Revolute's axis with useAxisFlange: where it is drawn then)
    let p = d.pins.iter().chain(&d.cond_pins).find(|p| p.name == pin).unwrap_or_else(|| panic!("{r}"));
    // (a vector without heights of its own, a step chain's Transition[i]: spread evenly over
    // its size, as the canvas places them)
    let size = || attrs.get("Modifiers").and_then(|m| m.split(", ").find_map(|m| m.strip_prefix(&format!("{} = ", p.dim))).and_then(|n| n.parse::<f64>().ok()))
        .or_else(|| d.params.iter().find(|q| q.0 == p.dim).and_then(|q| q.1.parse::<f64>().ok())).unwrap_or_else(|| panic!("{r}: its size"));
    let (px, py) = match el {
        Some(i) => { let f = if p.along.is_empty() { (i as f64 - 0.5) / size() } else { frac(attrs, sym, pin, i) }; (p.seg[0] + f * (p.seg[2] - p.seg[0]), p.seg[1] + f * (p.seg[3] - p.seg[1])) }
        None => (p.x as f64, p.y as f64),
    };
    let k = sym_place(*x, *y, rot, attrs);
    let (dx, dy) = xform(rot, (px * k.kx).round() as i32, (py * k.ky).round() as i32);
    ((x + dx, y + dy), (px, py))
}

#[test]
fn connections_end_on_their_pins() {
    // (the examples' folder: a SPICE block's schematic is one of it)
    let lib = MoLib::for_dir(Some(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples"))), &[]);
    for (file, text) in EXAMPLES {
    let items = load(text);
    assert_eq!(write(&items).unwrap(), text, "{file}: nothing edited: the very same file");
    let pin = |r: &str| pin_at(file, &items, &lib, r).0;
    for it in &items {
        // (a connect without a line: drawn from its pins, nothing to check)
        if let Item::Conn { a, b, p, .. } = it.clone() {
            if p.len() < 4 {
                continue;
            }
            let (a, b) = (&a, &b);
            assert_eq!(pin(a), (p[0], p[1]), "{file}: {a} – {b}: start");
            assert_eq!(pin(b), (p[p.len() - 2], p[p.len() - 1]), "{file}: {a} – {b}: end");
        }
    }
    }
}

/// A tool, not a test: an example's connections that have no line get the one the canvas draws for
/// them (geom.ts's squareLine: out of each pin along its way, across halfway on the grid), written
/// into its file (`FABELICA_ROUTE=FillingStationPEA cargo test --release -- --ignored
/// routes_an_example_s_lines`).
#[test]
#[ignore]
fn routes_an_example_s_lines() {
    let Ok(name) = std::env::var("FABELICA_ROUTE") else { return };
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples"));
    let path = dir.join(format!("{name}.mo"));
    let mut text = std::fs::read_to_string(&path).unwrap();
    let lib = MoLib::for_dir(Some(dir), &[]);
    let items = load(&text);
    const GRID: f64 = 16.0;
    // (its way out: along x from a left or right edge, along y from the top or bottom, as connPins says)
    let side = |q: (f64, f64)| if (q.0 + 100.0).abs().min((q.0 - 100.0).abs()) <= (q.1 + 100.0).abs().min((q.1 - 100.0).abs()) { 'h' } else { 'v' };
    let num = |v: i32| { let s = format!("{:.3}", v as f64 / 8.0); s.trim_end_matches('0').trim_end_matches('.').to_string() };
    for it in &items {
        let Item::Conn { a, b, p, .. } = it else { continue };
        if !p.is_empty() {
            continue;
        }
        let ((pa, la), (pb, lb)) = (pin_at(&name, &items, &lib, a), pin_at(&name, &items, &lib, b));
        let (sa, sb) = (side(la), side(lb));
        let snap = |v: f64| ((v / GRID).round() * GRID) as i32;
        let mut pts = if pa.0 == pb.0 || pa.1 == pb.1 {
            vec![pa, pb]
        } else if sa != sb {
            if sa == 'h' { vec![pa, (pb.0, pa.1), pb] } else { vec![pa, (pa.0, pb.1), pb] }
        } else if sa == 'h' {
            let m = snap((pa.0 + pb.0) as f64 / 2.0);
            vec![pa, (m, pa.1), (m, pb.1), pb]
        } else {
            let m = snap((pa.1 + pb.1) as f64 / 2.0);
            vec![pa, (pa.0, m), (pb.0, m), pb]
        };
        pts.dedup();
        let line = pts.iter().map(|(x, y)| format!("{{{}, {}}}", num(*x), num(-*y))).collect::<Vec<_>>().join(", ");
        let plain = format!("  connect({a}, {b});\n");
        assert!(text.contains(&plain), "{plain}");
        text = text.replace(&plain, &format!("  connect({a}, {b}) annotation(Line(points = {{{line}}}));\n"));
    }
    std::fs::write(&path, text).unwrap();
}

#[test]
fn icons_carry_their_dynamic_graphics() {
    let lib = MoLib::for_dir(None, &[]);
    let bare = |e: &str| e.split_whitespace().collect::<String>();
    // (the tank's level: a fill whose extent follows level/ShellLength, in symbol coordinates by m)
    let tank = lib.symbol("Fabelica.Process.Vessels.StorageTank").unwrap();
    let fill = tank.mo.iter().find(|s| s.dynamic.iter().any(|(a, _)| a == "extent")).expect("the level's fill");
    assert_eq!((fill.k, fill.p.len(), fill.m.map(|m| (m[0], m[3]))), ("rect", 4, Some((0.8, -0.8))));
    assert!(fill.dynamic.iter().any(|(_, e)| bare(e).contains("level/Height")), "{:?}", fill.dynamic);
    // (the valve's position: an empty text until a run says it; its halves green when open)
    let v = lib.symbol("Fabelica.Process.Valves.ControlValve").unwrap();
    assert!(v.mo.iter().any(|s| s.k == "text" && s.text.is_empty() && s.dynamic.iter().any(|(a, e)| a == "textString" && bare(e).contains("String(Position"))));
    assert!(v.mo.iter().filter(|s| s.dynamic.iter().any(|(a, _)| a == "fillColor")).count() == 2);
    // (its ports N and measuring points M: vectors as many as their sizes say, along its walls
    // from the bottom up, at their heights; the measuring points analog signals)
    let n = tank.pins.iter().find(|p| p.name == "N").unwrap();
    assert_eq!((n.dim.as_str(), n.along.as_str(), n.seg.clone(), n.medium.as_str()), ("NumberOfPorts", "if Position == TankPosition.Horizontally then 0.5 + (PortHeights/Height - 0.5)*110/180 else PortHeights/Height", vec![-72.0, 72.0, -72.0, -72.0], "Medium"));
    let m = tank.pins.iter().find(|p| p.name == "M").unwrap();
    assert_eq!((m.dim.as_str(), m.along.as_str(), m.seg.clone(), m.domain.as_str()), ("NumberOfMeasuringPoints", "if Position == TankPosition.Horizontally then 0.5 + (MeasuringPointHeights/Height - 0.5)*110/180 else MeasuringPointHeights/Height", vec![72.0, 72.0, 72.0, -72.0], "real"));
    // (its parameters as the properties show them: the protected ones not)
    let ps: Vec<_> = tank.params.iter().map(|p| (p.0.as_str(), p.1.as_str())).collect();
    assert!(ps.contains(&("NumberOfPorts", "1")) && ps.iter().any(|p| p.0 == "PortHeights") && !ps.iter().any(|p| p.0 == "heights"), "{ps:?}");
    let el: Vec<_> = tank.mo.iter().filter(|s| s.pin == "N").collect();
    assert!(!el.is_empty() && el.iter().all(|s| s.p.iter().all(|v| v.abs() <= 8.001)), "an element's look about the origin: {el:?}");
    // (a drive's run times: inputs with presets, the properties' placeholders)
    let d = lib.symbol("Fabelica.Automation.Drives.ValveDrive").unwrap();
    let start = |n: &str| d.pins.iter().find(|p| p.name == n).map(|p| (p.start.clone(), p.dir.clone())).unwrap();
    assert_eq!((start("TOpen"), start("Open"), start("Y")), (("10".to_string(), "in".to_string()), (String::new(), "in".to_string()), (String::new(), "out".to_string())));
}

#[test]
fn symbols_have_domains() {
    let lib = MoLib::for_dir(None, &[]);
    let v = lib.symbol("Fabelica.Process.Valves.ControlValve").unwrap();
    let dom = |n: &str| v.pins.iter().find(|p| p.name == n).map(|p| (p.x, p.y, p.domain.clone()));
    assert_eq!(dom("A"), Some((-80, 0, "fluid".into())));
    assert_eq!(dom("B"), Some((80, 0, "fluid".into())));
    assert_eq!(dom("Position"), Some((0, -64, "real".into())));
    assert!(v.mo.iter().any(|s| s.k == "poly") && v.mo.iter().any(|s| s.text == "%name"));
    let pump = lib.symbol("Fabelica.Process.Pumps.Pump").unwrap();
    assert_eq!(pump.pins.iter().find(|p| p.name == "Speed").map(|p| p.domain.as_str()), Some("real"));
    let input = lib.symbol("Fabelica.Interfaces.RealInput").unwrap();
    assert_eq!((input.pins.len(), input.pins[0].domain.as_str()), (1, "real"));
    assert!(!input.mo.is_empty(), "a connector draws its own icon");
    assert!(lib.symbol("Fabelica.Nothing").is_none());
    assert_eq!(v.params.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["Characteristic", "Kvs", "Kv0", "CharacteristicPoints", "ShowState"], "its parameters (ShowState: its state as a word, #24)");
    let classes = lib.classes();
    assert!(classes.iter().any(|c| c.0 == "Fabelica.Process.Pumps.Pump" && c.2 == "model") && classes.iter().any(|c| c.0 == "Fabelica.Interfaces.BooleanInput" && c.2 == "signal"));
    assert!(!classes.iter().any(|c| c.0 == "Fabelica.Interfaces.FluidPort" || c.0 == "Fabelica"));
}

#[test]
fn edits_touch_only_their_statement() {
    let mut items = load(TANK);
    for it in items.iter_mut() {
        match it {
            Item::Sym { attrs, x, .. } if attrs["InstName"] == "feed" => *x -= 16,
            Item::Sym { attrs, .. } if attrs["InstName"] == "v101" => _ = attrs.insert("Modifiers".into(), "Kvs = 4".into()),
            Item::Conn { a, p, .. } if a == "feed.A" => p[0] -= 16,
            _ => {}
        }
    }
    let out = write(&items).unwrap();
    let changed: Vec<(&str, &str)> = TANK.lines().zip(out.lines()).filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 3, "{changed:#?}");
    assert!(out.contains("Fabelica.Process.Net.PressureBoundary feed(Pressure = 3, Temperature = 60, redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) \"Feed at 3 bar, 60 degC\" annotation(Placement(transformation(origin = {-102, 30}, extent = {{-10, -10}, {10, 10}})));"), "{out}");
    assert!(out.contains("Fabelica.Process.Valves.ControlValve v101(Kvs = 4) annotation"));
    assert!(out.contains("connect(feed.A, v101.A) annotation(Line(points = {{-92, 30}, {-80, 30}}, color = {168, 123, 0}, thickness = 1));"));
    assert_eq!(write(&load(&out)).unwrap(), out);
}

#[test]
fn new_items_go_where_they_belong() {
    let mut items = load(TANK);
    items.push(Item::Sym { sym: "Fabelica.Process.Valves.ControlValve".into(), x: 0, y: 160, rot: "R0".into(), attrs: BTreeMap::from([("InstName".into(), "v103".into())]), extra: vec![] });
    items.push(Item::Conn { a: "v102.B".into(), b: "v103.A".into(), p: vec![480, 80, 480, 160], extra: vec![], ap: String::new() });
    let out = write(&items).unwrap();
    let v103 = out.find("Fabelica.Process.Valves.ControlValve v103 annotation(Placement(transformation(origin = {0, -20}, extent = {{-10, -10}, {10, 10}})));").expect("component written");
    let conn = out.find("connect(v102.B, v103.A) annotation(Line(points = {{60, -10}, {60, -20}}));").expect("connection written");
    assert!(v103 < out.find("equation").unwrap() && conn > out.rfind("connect(pump_ACT.IsRunning").unwrap() && conn < out.find("annotation(experiment").unwrap());
    let again = load(&out);
    assert_eq!(again.iter().filter(|i| matches!(i, Item::Sym { .. })).count(), 19);
    assert_eq!(write(&again).unwrap(), out);
    // a model without equations gets a section
    let bare = "model M\n  Fabelica.Process.Pumps.Pump p annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nend M;\n";
    let mut items = load(bare);
    items.push(Item::Conn { a: "p.A".into(), b: "p.B".into(), p: vec![], extra: vec![], ap: String::new() });
    assert_eq!(write(&items).unwrap(), "model M\n  Fabelica.Process.Pumps.Pump p annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(p.A, p.B);\nend M;\n");
}

#[test]
fn renames_and_duplicates() {
    let mut items = load(TANK);
    let k = items.iter().position(|i| matches!(i, Item::Sym { attrs, .. } if attrs["InstName"] == "V101_Y")).unwrap();
    let mut copy = items[k].clone();
    if let Item::Sym { attrs, .. } = &mut items[k] {
        attrs.insert("InstName".into(), "V101_SET".into());
    }
    if let Item::Sym { attrs, x, .. } = &mut copy {
        attrs.insert("InstName".into(), "U1".into());
        *x += 160;
    }
    items.push(copy); // (after the file's last text, as a duplicate is)
    let c = items.iter().find(|i| matches!(i, Item::Conn { .. })).unwrap().clone();
    items.push(c);
    let out = write(&items).unwrap();
    assert!(out.contains(r#"Fabelica.Interfaces.RealInput V101_SET(start = 100, min = 0, max = 100) "PLC: V101 position set point in %" annotation"#), "a rename keeps the modifiers and the description");
    // (and a connection renamed with it keeps its line as written)
    let mut items2 = load(TANK);
    for it in items2.iter_mut() {
        if let Item::Conn { b, .. } = it {
            if b == "v101_ACT.Value" {
                *b = "drive.Value".into();
            }
        }
    }
    assert!(write(&items2).unwrap().contains("connect(V101_Y, drive.Value) annotation(Line(points = {{-87.75, 51.125}, {-77.75, 51.125}}, color = {37, 99, 235}));"));
    let u1 = out.find("Fabelica.Interfaces.RealInput U1(start = 100, min = 0, max = 100) annotation(Placement(transformation(origin = {-67.75, 51.125}, extent = {{-2, -2}, {2, 2}})));").expect("the duplicate is declared");
    assert!(u1 < out.find("equation").unwrap());
    assert!(out.trim_end().ends_with("end TankWithPlc;") && out.matches("connect(water.A").count() == 1, "nothing after the end, no connection twice");
}

#[test]
fn refuses_what_it_cannot_write() {
    let mut items = load(TANK);
    items.push(Item::Wire { x1: 0, y1: 0, x2: 16, y2: 0 });
    assert!(write(&items).is_err());
    let mut items = load(FABELICA_LIB);
    items.push(Item::Conn { a: "a.p".into(), b: "b.p".into(), p: vec![], extra: vec![], ap: String::new() });
    assert!(write(&items).is_err(), "a package has no place for it");
}

/// Connections inside blocks are the blocks': nested ones, an `if` after `then` or `else`, and
/// an expression's `if` (no block) do not hide the diagram's connections after them.
#[test]
fn blocks_hide_no_connections() {
    // (a comparison's `=` is no equation's: `if n == 1 then if b then …`)
    let cmp = "model M\nequation\n  if n == 1 then if b then x = 1; end if; end if;\n  if x >= 1 then for i in 1:2 loop y[i] = 0; end for; end if;\n  connect(a1.p, b1.p);\nend M;\n";
    assert_eq!(load(cmp).into_iter().filter(|i| matches!(i, Item::Conn { .. })).count(), 1);
    let src = "model M\n  Real y, y2;\n  Boolean a, c;\nequation\n  when c then\n    if a then\n      y = 1;\n    else\n      y = 0;\n    end if;\n  end when;\n  for i in 1:2 loop\n    for j in 1:2 loop\n      connect(x[i].p, x[j].n);\n    end for;\n  end for;\n  y2 = if a then 1 else if c then 2 else 3;\n  connect(a1.p, b1.p);\nend M;\n";
    let conns: Vec<String> = load(src).into_iter().filter_map(|i| match i { Item::Conn { a, .. } => Some(a), _ => None }).collect();
    assert_eq!(conns, ["a1.p"]);
}

/// An input's start worked out: arithmetic yes, a parameter's name no (refused, not 0).
#[test]
fn input_starts_are_worked_out() {
    let sym = |m: &str| Item::Sym { sym: "Fabelica.Interfaces.RealInput".into(), x: 0, y: 0, rot: "R0".into(), attrs: BTreeMap::from([("InstName".into(), "T_set".into()), ("Modifiers".into(), m.into())]), extra: vec![] };
    assert_eq!(signals(&[sym("start = 273.15 + 60, min = 0")]).unwrap()[0].1, 333.15);
    assert!(signals(&[sym("start = T_nom")]).is_err_and(|e| e.contains("T_nom")));
}

#[test]
fn odd_files() {
    // a byte order mark; elements after the equations; an extent that is no round number
    let src = "\u{feff}model M\n  Fabelica.Process.Pumps.Pump p annotation(Placement(transformation(extent = {{-1.4, -1.4}, {1.4, 1.4}})));\nequation\n  connect(p.port_a, p.port_b);\nprotected\n  Real x;\nend M;\n";
    let mut items = load(src);
    assert_eq!(items.iter().filter(|i| matches!(i, Item::Sym { .. })).count(), 1);
    if let Item::Sym { x, .. } = items.iter_mut().find(|i| matches!(i, Item::Sym { .. })).unwrap() {
        *x += 16;
    }
    items.push(Item::Sym { sym: "Fabelica.Process.Pumps.Pump".into(), x: 0, y: 0, rot: "R0".into(), attrs: BTreeMap::from([("InstName".into(), "q".into())]), extra: vec![] });
    items.push(Item::Conn { a: "p.port_b".into(), b: "q.port_a".into(), p: vec![], extra: vec![], ap: String::new() });
    let out = write(&items).unwrap();
    assert!(out.contains("transformation(origin = {2, 0}, extent = {{-1.4, -1.4}, {1.4, 1.4}})"), "{out}");
    // (a new component among the public ones, not in the protected section at the end)
    assert!(out.contains("{1.4, 1.4}})));\n  Fabelica.Process.Pumps.Pump q annotation") && out.contains("  connect(p.port_a, p.port_b);\n  connect(p.port_b, q.port_a);\nprotected\n  Real x;\nend M;"), "{out}");
    assert_eq!(decode(b"model M \"Gr\xf6\xdfe\" end M;"), "model M \"Größe\" end M;");
}

/// TankWithPlc over its experiment: filling at 60 °C with the pump on and the heater at 20 kW.
/// Open class: a class that shares its file with others, as a diagram of its own (a copy,
/// `within` its package): its names looked up inside it (`Interfaces.FluidPort`), its
/// connectors, its icon; listed once; a library's example run as the library has it.
#[test]
fn opens_a_class_alone() {
    let f = class_file("Fabelica.Process.Vessels.StorageTank", None, &[], "").unwrap();
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.starts_with("within Fabelica.Process.Vessels;\nmodel StorageTank \"Storage tank") && text.ends_with("\nend StorageTank;\n") && text.contains("\n  parameter Real Volume(unit = \"m3\") = 1.0"), "{text}");
    assert_eq!(scope_of(&text), "Fabelica.Process.Vessels.StorageTank");
    let dir = f.parent();
    let parts: Vec<String> = load(&text).iter().filter_map(|it| if let Item::Sym { attrs, .. } = it { attrs.get("InstName").cloned() } else { None }).collect();
    // (its ports N and measuring points M, vector connectors: not parts to place, the text keeps them)
    assert_eq!(parts, ["Q"]);
    let lib = MoLib::for_dir(dir, &[]);
    assert!(lib.symbol_in(&scope_of(&text), "Interfaces.RealOutput").is_some_and(|s| s.pins.len() == 1) && lib.symbol("Interfaces.RealOutput").is_none());
    assert_eq!(icon(&text, dir, &[]).unwrap().ports.len(), 1);
    assert_eq!(lib.classes().iter().filter(|c| c.0 == "Fabelica.Process.Vessels.StorageTank").count(), 1);
    // (a name as the class has it: the class it means)
    let port = class_file("Interfaces.RealOutput", dir, &[], "Fabelica.Process.Vessels.StorageTank").unwrap();
    let t = std::fs::read_to_string(&port).unwrap();
    assert!(t.starts_with("within Fabelica.Interfaces;\nconnector RealOutput"), "{t}");
    // (a connector opened: its icon to see; Modelica.Fluid's, a whole class)
    let fluid = class_file("Modelica.Fluid.Interfaces.FluidPort_a", dir, &[], "Fabelica.Process.Vessels.StorageTank").unwrap();
    let ft = std::fs::read_to_string(&fluid).unwrap();
    assert!(icon(&ft, fluid.parent(), &[]).is_ok_and(|d| !d.bg.is_empty() || !d.shapes.is_empty()), "{ft}");
    // (opened again: the same file, not written anew)
    let when = std::fs::metadata(&f).unwrap().modified().unwrap();
    assert_eq!(class_file("Fabelica.Process.Vessels.StorageTank", None, &[], ""), Some(f.clone()));
    assert_eq!(std::fs::metadata(&f).unwrap().modified().unwrap(), when);
    // an MSL example: checked and run as the library has it
    let ex = class_file("Modelica.Blocks.Examples.PID_Controller", None, &[], "").unwrap();
    let text = std::fs::read_to_string(&ex).unwrap();
    let ok = check_model(&text, ex.parent(), &[]).unwrap_or_else(|e| panic!("{e:?}")).summary;
    assert!(ok.starts_with("Modelica.Blocks.Examples.PID_Controller: "), "{ok}");
    let (id, names, _) = simulate_in(&load(&text), ex.parent()).unwrap_or_else(|e| panic!("{e}"));
    assert!(names.iter().any(|n| n == "PI.y") && trace("PI.y", id, None).is_some_and(|r| r.is_ok_and(|r| r.0.len() > 10)), "{names:?}");
}

/// A class's copy saved back in place of the class in its file (its other classes as they
/// are there), indented as there; the Fabelica library copied into a library folder stands in for the
/// bundled one (its classes, its file to open, what runs).
#[test]
fn saves_a_class_back() {
    let pkg = "within;\npackage P \"p\"\n  model A\n    Real x;\n  equation\n    x = 1;\n  end A;\n\n  model B\n    Real y = 2;\n  end B;\nend P;\n";
    let copy = "within P;\nmodel A\n  Real x;\n  Real z = 3;\nequation\n  x = 1;\nend A;\n";
    let out = splice(copy, pkg, "P.A").unwrap();
    assert_eq!(out, "within;\npackage P \"p\"\n  model A\n    Real x;\n    Real z = 3;\n  equation\n    x = 1;\n  end A;\n\n  model B\n    Real y = 2;\n  end B;\nend P;\n");
    assert!(splice(copy, &pkg.replace("model A", "model C").replace("end A;", "end C;"), "P.A").is_err());
    // the Fabelica library in a library folder: it is the one
    let root = std::env::temp_dir().join(format!("fabelica-lib-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let f = copy_fabelica_lib(&root).unwrap();
    assert_eq!(fabelica_lib_in(&[root.clone()]), Some(f.clone()));
    std::fs::write(&f, FABELICA_LIB.replace("model StorageTank \"Storage tank", "model StorageTank \"Edited storage tank")).unwrap();
    let lib = MoLib::for_dir(None, &[root.clone()]);
    assert!(lib.classes().iter().any(|c| c.0 == "Fabelica.Process.Vessels.StorageTank" && c.1.starts_with("Edited storage tank")));
    assert_eq!(lib.classes().iter().filter(|c| c.0 == "Fabelica.Process.Vessels.StorageTank").count(), 1);
    // (Open class: a copy whose origin is that file; saved back into it)
    let c = class_file("Fabelica.Process.Vessels.StorageTank", Some(&root), &[root.clone()], "").unwrap();
    let o = origin_of(&c).unwrap();
    assert_eq!((o.file.as_deref(), o.class.as_str()), (Some(f.as_path()), "Fabelica.Process.Vessels.StorageTank"));
    let edited = std::fs::read_to_string(&c).unwrap().replace("parameter Real Volume(unit = \"m3\") = 1.0", "parameter Real Volume(unit = \"m3\") = 2.0");
    let back = splice(&edited, &std::fs::read_to_string(&f).unwrap(), &o.class).unwrap();
    assert!(back.contains("\n        parameter Real Volume(unit = \"m3\") = 2.0 \"Volume V\";") && back.len() == FABELICA_LIB.len() + "Edited s".len() - "S".len());
    // (a diagram of it runs with the library folder's copy of the Fabelica library, not the bundled one twice)
    let r = check_model(TANK, None, &[root.clone()]);
    assert!(r.is_ok(), "{r:?}");
    let _ = std::fs::remove_dir_all(&root);
    // (the bundled one: a copy that says so)
    let b = class_file("Fabelica.Process.Pumps.Pump", None, &[], "").unwrap();
    assert!(origin_of(&b).is_some_and(|o| o.file.is_none()));
}

/// What the Text view completes: the classes' names, a class's components (its bases' too).
#[test]
fn names_and_members() {
    let lib = MoLib::for_dir(None, &[]);
    let names = lib.names();
    assert!(names.iter().any(|n| n.0 == "Modelica.Blocks.Continuous.FirstOrder" && n.2 == "block"));
    assert!(names.iter().any(|n| n.0 == "Modelica.Units.SI.Time" && n.2 == "type"));
    assert!(names.iter().any(|n| n.0 == "Fabelica.Process.Pumps" && n.2 == "package"));
    let m = lib.members("", "Modelica.Blocks.Continuous.FirstOrder");
    assert!(m.iter().any(|m| m.0 == "k" && m.3 == "parameter"), "{m:?}");
    assert!(m.iter().any(|m| m.0 == "y" && m.1 == "Modelica.Blocks.Interfaces.RealOutput"), "{m:?}");
}

/// A tool, not a test: how long a check takes, in a new session and in the kept one
/// (`cargo test --release --bin fabelica -- --ignored times_checks --nocapture`).
#[test]
#[ignore]
fn times_checks() {
    let ex = |n: &str| EXAMPLES.iter().find(|e| e.0 == n).unwrap().1.to_string();
    let runs = [("LevelControl, new session", ex("LevelControl"), true), ("LevelControl, kept", ex("LevelControl"), false), ("edited, kept", ex("LevelControl").replace("Volume = 2", "Volume = 3"), false), ("TankWithPlc, kept", ex("TankWithPlc"), false), ("TankWithPlc, new session", ex("TankWithPlc"), true), ("LevelControl, kept", ex("LevelControl"), false)];
    for (what, text, fresh) in runs {
        if fresh {
            KEPT.lock().unwrap_or_else(|e| e.into_inner()).free.clear();
        }
        let t = std::time::Instant::now();
        let r = check_model(&text, None, &[]);
        eprintln!("{what}: {:.2} s, {}", t.elapsed().as_secs_f64(), r.map(|c| c.summary).unwrap_or_else(|e| format!("{e:?}")));
    }
    {
        let text = ex("LevelControl");
        let t = std::time::Instant::now();
        let _ = syntax(&text);
        let t1 = t.elapsed().as_secs_f64();
        let items = load(&text);
        let t2 = t.elapsed().as_secs_f64();
        let p = prepare(&items, None, &[], false).unwrap();
        let t3 = t.elapsed().as_secs_f64();
        let _ = p.compiled();
        eprintln!("parts: syntax {t1:.2} s, load {:.2} s, prepare {:.2} s, compiled {:.2} s", t2 - t1, t3 - t2, t.elapsed().as_secs_f64() - t3);
    }
    for (what, text) in [("quick, edited", ex("LevelControl").replace("Volume = 2", "Volume = 5")), ("quick, an error", ex("LevelControl").replace("Volume = 2", "Volume = undefinedThing"))] {
        let t = std::time::Instant::now();
        let q = quick_check(&text, None, &[]);
        eprintln!("{what}: {:.2} s, {q:?}", t.elapsed().as_secs_f64());
    }
    // (the editor's diagnostics instead, after an edit, in the kept session)
    for (what, text) in [("diagnostics, edited", ex("LevelControl").replace("Volume = 2", "Volume = 4")), ("diagnostics, an error", ex("LevelControl").replace("Volume = 2", "Volume = undefinedThing"))] {
        let p = prepare(&load(&text), None, &[], false).unwrap();
        let (all, model) = p.compiled();
        let mut kept = KEPT.lock().unwrap();
        let k = &mut kept.free[0];
        let t = std::time::Instant::now();
        k.session.update_document("diagram.mo", &all);
        let d = k.session.semantic_diagnostics_query(&model, rumoca::SemanticDiagnosticsMode::Standard);
        eprintln!("{what}: {:.2} s, {} diagnostics: {:?}", t.elapsed().as_secs_f64(), d.diagnostics.len(), d.diagnostics.iter().filter(|d| matches!(d.severity, rumoca_core::DiagnosticSeverity::Error)).map(|d| &d.message).collect::<Vec<_>>());
    }
}

/// The quick check: a name that resolves nowhere, where it is; nothing wrong in any example
/// (lenient as it is, it finds no error in what compiles).
#[test]
fn quick_checks() {
    let t = "model M\n  Real x(start = 1, fixed = true);\nequation\n  der(x) = -nowhere;\nend M;\n";
    let q = quick_check(t, None, &[]);
    assert!(q.iter().any(|p| p.severity == "error" && p.from.is_some_and(|f| t[f..].starts_with("nowhere"))), "{q:?}");
    // (a material flow's parts not bound in a quick check's text: its places after them stay right)
    let flow = EXAMPLES.iter().find(|e| e.0 == "WorkpieceLine").unwrap().1.replace("connect(bin.Count, Collected);", "connect(bin.Count, Collected);\n  assert(nowhere > 0, \"x\");");
    let q = quick_check(&flow, None, &[]);
    assert!(q.iter().any(|p| p.severity == "error" && p.from.is_some_and(|f| flow[f..].starts_with("nowhere"))), "{q:?}");
    for (name, src) in EXAMPLES {
        let q = quick_check(src, Some(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples"))), &[]);
        assert!(q.iter().all(|p| p.severity != "error"), "{name}: {q:?}");
    }
}

/// What rumoca warns of, compiling a model and building its simulation, is in the run's log.
#[test]
fn a_run_says_what_rumoca_warned_of() {
    let t = "model M\n  parameter Boolean useB = true;\n  Real x(start = 1, fixed = true);\n  Real b;\n  Real z;\nequation\n  der(x) = -x;\n  b = 2 * x;\n  z = if useB then x else b;\n  annotation(experiment(StopTime = 1));\nend M;\n";
    let (_, _, log) = simulate(&load(t)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(log.iter().filter(|l| l.starts_with("warning[WD001]: ") && l.contains("useB")).count(), 1, "{log:?}");
}

/// The Text view's Check: a diagram as a run compiles it; what is wrong where it is in the
/// text (past a `within` clause, a byte order mark, a non-ASCII comment), the size if nothing.
#[test]
fn checks_models() {
    let ok = check_model(TANK, None, &[]).unwrap().summary;
    assert!(ok.starts_with("TankWithPlc: ") && ok.contains("equations") && ok.contains("states"), "{ok}");
    let at = |t: &str, p: &Problem| (p.from.map(|f| t.encode_utf16().skip(f).take(p.to.unwrap() - f).collect::<Vec<u16>>()).map(|u| String::from_utf16(&u).unwrap()), p.message.clone());
    let t = "\u{feff}within P;\nmodel M \"größer\"\n  Real x;\nequation\n  der(x) = -y;\nend M;\n";
    let e = check_model(t, None, &[]).unwrap_err();
    assert_eq!(at(t, &e[0]).0.as_deref(), Some("y"), "{e:?}");
    // (a syntax error, as typed: where it is)
    let t = "model M \"ä\"\n  Real x\nend M;";
    let e = syntax(t);
    assert_eq!(e.len(), 1);
    assert_eq!(at(t, &e[0]).0.as_deref(), Some("x"), "{e:?}"); // (rumoca: the `x` without its `;`)
    assert_eq!(check_model(t, None, &[]).unwrap_err()[0].from, e[0].from);
    // (unbalanced: said of the model)
    let e = check_model("model M\n  Real x;\n  Real z;\nequation\n  der(x) = -x;\nend M;", None, &[]).unwrap_err();
    assert!(e[0].message.contains("unbalanced"), "{e:?}");
    // (a class of the library that is not: where it is named)
    let t = "model M\n  Modelica.Blocks.Continuous.FirstOrderX f;\nend M;";
    let e = check_model(t, None, &[]).unwrap_err();
    assert_eq!(at(t, &e[0]).0.as_deref(), Some("Modelica"), "{e:?}"); // (rumoca: its first part)
    assert_eq!((e[0].severity, e[0].inst.as_deref()), ("error", Some("f")), "{e:?}");
    // (a model that compiles with a warning: rumoca's code, where it is)
    let t = "model M\n  parameter Boolean useB = true;\n  Real x(start = 1, fixed = true);\n  Real b;\n  Real z;\nequation\n  der(x) = -x;\n  b = 2 * x;\n  z = if useB then x else b;\nend M;\n";
    let w = check_model(t, None, &[]).unwrap().problems;
    assert!(w.iter().any(|p| p.severity == "warning" && p.code.as_deref() == Some("WD001") && at(t, p).0.is_some_and(|s| s.contains("useB"))), "{w:?}");
    // (the component a place is at: its declaration's, a connect's first)
    let d = "model D \"a; b\"\n  Tank t(V = 2) \"the; tank\" annotation(Placement(x = 1));\n  Real[2] y;\nequation\n  connect(t.port, v.a) annotation(Line(points = {{1, 2}}));\n  y = {1, 2};\nend D;\n";
    let of = |s: &str| inst_at(d, d.find(s).unwrap());
    assert_eq!((of("V = 2").as_deref(), of("Placement").as_deref(), of("y;").as_deref(), of("v.a").as_deref(), of("{1, 2};").as_deref(), of("model D").as_deref()), (Some("t"), Some("t"), Some("y"), Some("t"), None, None));
    // (an equation names no component: `t.port.p = y` is not a declaration of `y`)
    let b = "model B\n  /* removed; see issue */ Tank t(V = 2) annotation(Placement(x = 1));\nend B;\n";
    assert_eq!(inst_at(b, b.find("V = 2").unwrap()).as_deref(), Some("t"));
    let n = "model N\n  Real n;\n  Real m;\nequation\n  n = m;\nend N;\n";
    assert_eq!(inst_at(n, n.find("n = m").unwrap() + 4), None);
    let e = "model E\n  Real y;\nequation\n  t.port.p = y;\n  y := 1;\nend E;\n";
    assert_eq!((inst_at(e, e.find("= y").unwrap()), inst_at(e, e.find("Real y").unwrap() + 6).as_deref()), (None, Some("y")));
    let p = "model P\nprotected FirstOrder p(k = bad);\nequation\n  y = 1;\nend P;\n";
    assert_eq!((inst_at(p, p.find("bad").unwrap()).as_deref(), inst_at(p, p.find("equation").unwrap())), (Some("p"), None));
    assert!(syntax(TANK).is_empty());
    // (formatted: still the model it was)
    let f = format("model M\nReal x;\nequation\nder(x) = -x;\nend M;\n").unwrap();
    assert!(f.contains("\n  Real x;") && syntax(&f).is_empty(), "{f}");
}

/// MSL media and solvers rumoca's upstream refuses, which fabelica's rumoca branch compiles (see
/// ARCHITECTURE.md): IF97 wet steam (a record result one branch leaves partly unset), Brent's
/// solver (`error()` and an unbounded `while`), loop binders shadowing locals of their name.
#[test]
fn a_tank_overflows() {
    // (the outlet closed, the pump off: full in about 200 s, at its 95 % (FreeboardPercent
    // 5), then it spills, the run goes on)
    let src = TANK.replace("V102_Y(start = 50", "V102_Y(start = 0").replace("P101_ON(start = true", "P101_ON(start = false").replace("StopTime = 600, Interval = 0.1", "StopTime = 1200, Interval = 0.5");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let (t, level) = trace("tank.level", id, None).unwrap().unwrap();
    let spilled = trace("tank.overflow", id, None).unwrap().unwrap().1;
    assert_eq!(*t.last().unwrap(), 1200.0);
    assert!(level.iter().all(|l| *l < 1.95) && *level.last().unwrap() > 1.89 && *spilled.last().unwrap() > 1.0, "{:?} {:?}", level.last(), spilled.last());
}

/// The Fabelica library's SteamDrum (MSL DrumBoiler's evaporator, IF97 water and steam): fed water by an
/// FlowBoundary, heated, its steam through a control valve to a header.
#[test]
fn drum_and_heat_exchanger_run() {
    let src = "model Plant
  inner Modelica.Fluid.System system;
  Fabelica.Process.Net.FlowBoundary feedwater(redeclare package Medium = Modelica.Media.Water.StandardWater, Enthalpy = 533);
  Fabelica.Process.Vessels.SteamDrum drum(redeclare package Medium = Modelica.Media.Water.StandardWater, Volume = 10, ShellLength = 2, LevelStart = 50, PressureStart = 10);
  Fabelica.Process.Valves.ControlValve steamvalve(redeclare package Medium = Modelica.Media.Water.StandardWater, Kvs = 30);
  Fabelica.Process.Net.PressureBoundary header(redeclare package Medium = Modelica.Media.Water.StandardWater, Pressure = 5, Temperature = 177);
  Fabelica.Interfaces.RealInput F(start = 1) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput Q(start = 2500) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput Y(start = 50) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));
equation
  connect(feedwater.A, drum.N[1]);
  connect(drum.N[2], steamvalve.A);
  connect(steamvalve.B, header.A);
  connect(F, feedwater.MassFlow);
  connect(Q, drum.Q);
  connect(Y, steamvalve.Position);
  annotation(experiment(StopTime = 600, Interval = 1));
end Plant;
";
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")).1.last().unwrap();
    // (boiling at the drum's pressure; fed 1 kg/s, less steam out: the water rises)
    let (p, tdrum, level, steam) = (last("drum.p"), last("drum.T"), last("drum.level"), last("steamvalve.m_flow"));
    eprintln!("drum: {p} bar, {tdrum} degC, level {level} m, steam {steam} kg/s");
    assert!(p > 7.0 && p < 15.0 && level > 1.0 && steam > 0.2 && steam < 1.5, "{p} {level} {steam}");
    let tsat = 1.0 / (1.0 / 453.04 - 8.314 / (0.018015 * 2.0e6) * (p / 10.0).ln()) - 273.15; // (Clausius-Clapeyron near 10 bar)
    assert!((tdrum - tsat).abs() < 2.0, "{tdrum} {tsat}");
}

#[test]
fn msl_media_and_solvers_compute() {
    let src = "model MslMedia
  package W = Modelica.Media.Water.StandardWater;
  function cube
    extends Modelica.Math.Nonlinear.Interfaces.partialScalarFunction;
    input Real c;
  algorithm
    y := u^3 - c;
  end cube;
  function nested
    input Real x;
    output Real y;
  protected
    Integer i;
    Integer j;
    Real r;
    constant Integer a[2] = {1, 2};
  algorithm
    y := 0;
    if x < 0 then
      y := -1;
    else
      for i in 1:2 loop
        r := 1;
        for j in 1:3 loop
          if j <> 1 then
            r := r*x;
          end if;
          y := y + i*r + sum(a[i] for i in 1:2);
        end for;
      end for;
    end if;
  end nested;
  Real p = 1e5 + 9e5*time;
  Real hl = W.bubbleEnthalpy(W.setSat_p(p));
  Real hv = W.dewEnthalpy(W.setSat_p(p));
  Real x = (2e6 - hl)/(hv - hl);
  Real d = W.density_ph(p, 2e6);
  Real Tsat = W.saturationTemperature(p);
  Real root = Modelica.Math.Nonlinear.solveOneNonlinearEquation(function cube(c = 2 + time), 0, 5);
  Real n = nested(1 + time);
  annotation(experiment(StopTime = 1, Interval = 0.5));
end MslMedia;
";
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap().1.last().unwrap();
    // (IF97 at 10 bar: 179.88 degC, h' 762.7 kJ/kg, h'' 2777.1 kJ/kg; 2000 kJ/kg is 61.4 % steam)
    let close = |n: &str, want: f64, tol: f64| assert!((last(n) - want).abs() < tol, "{n} = {}, want {want} ({log:?})", last(n));
    close("Tsat", 453.036, 0.01);
    close("hl", 762_683.0, 10.0);
    close("hv", 2_777_119.0, 10.0);
    close("x", 0.61422, 1e-4);
    close("d", 8.3467, 1e-3);
    close("root", 3f64.cbrt(), 1e-9);
    // (x = 2: i = 1 gives 1 + 2 + 4, i = 2 gives 2 * 7, each row adding 3 three times)
    close("n", 7.0 + 14.0 + 6.0 * 3.0, 1e-9);
}

#[test]
fn simulates_the_tank_with_plc() {
    assert_eq!(experiment(TANK), (600.0, 0.1));
    let t = set_experiment(TANK, 120.0, Some(0.05)).unwrap();
    assert!(t.contains("  annotation(experiment(StopTime = 120, Interval = 0.05));\nend TankWithPlc;") && experiment(&t) == (120.0, 0.05));
    assert!(experiment(&set_experiment(TANK, 1e-3, Some(1e-7)).unwrap()) == (1e-3, 1e-7));
    assert_eq!(set_experiment("model M\nend M;\n", 5.0, Some(0.5)).unwrap(), "model M\n  annotation(experiment(StopTime = 5, Interval = 0.5));\nend M;\n");
    assert_eq!(set_experiment("model M\n  annotation(Icon(graphics = {}));\nend M;\n", 5.0, Some(0.5)).unwrap(), "model M\n  annotation(experiment(StopTime = 5, Interval = 0.5), Icon(graphics = {}));\nend M;\n");
    assert_eq!(rename_model("within P;\nmodel T101 \"T101's tank\"\n  Real x;\nend T101;\n", "Tank2"), "within P;\nmodel Tank2 \"T101's tank\"\n  Real x;\nend Tank2;\n");
    assert_eq!(experiment3("model M\n  annotation(experiment(StartTime = 100, StopTime = 200));\nend M;\n"), (100.0, 200.0, 0.2));
    // (StopTime alone: the Interval as the model has it, or none)
    assert_eq!(experiment(&set_experiment(TANK, 900.0, None).unwrap()), (900.0, 0.1));
    assert_eq!(set_experiment("model M\nend M;\n", 5.0, None).unwrap(), "model M\n  annotation(experiment(StopTime = 5));\nend M;\n");
    // (its other settings stay)
    assert_eq!(set_experiment("model M\n  annotation(experiment(StartTime = 0, StopTime = 1, Tolerance = 1e-6));\nend M;\n", 5.0, Some(0.5)).unwrap(), "model M\n  annotation(experiment(StartTime = 0, StopTime = 5, Tolerance = 1e-6, Interval = 0.5));\nend M;\n");
    let mut lib = MoLib::new(&[("lib".into(), FABELICA_LIB.to_string()), ("d".into(), TANK.to_string())]);
    lib.defs.extend(msl().iter().cloned()); // (the Fabelica library's connectors are Modelica.Fluid's: their units the MSL's)
    let u = lib.units("TankWithPlc");
    let unit = |n: &str| u.get(n).map(String::as_str);
    assert_eq!((unit("tank.level"), unit("tank.T"), unit("lt101.PV"), unit("P101_ON"), unit("pump_ACT.IsRunning"), unit("V101_Y")), (Some("m"), Some("degC"), Some("m"), Some(BINARY), Some(BINARY), None));
    let st = start(&load(TANK), None, &[], 0.0, false, None, |_| {}).unwrap();
    stop_run(st.id);
    assert_eq!((st.units.get("LT101_PV").map(String::as_str), st.units.get("H101_Q").map(String::as_str)), (Some("m"), Some("kW")));
    let (id, names, log) = simulate(&load(TANK)).unwrap();
    assert!(names.iter().any(|n| n == "tank.level") && log.iter().any(|l| l == "input V101_Y = 100"), "{log:?}");
    let (t, level) = trace("tank.level", id, None).unwrap().unwrap();
    let (_, pv) = trace("LT101_PV", id, None).unwrap().unwrap();
    assert_eq!((t.len(), *t.last().unwrap()), (6001, 600.0));
    let (l, p) = (*level.last().unwrap(), *pv.last().unwrap());
    assert!(l > 0.6 && l < 2.5 && (p - l).abs() < 1e-6, "level {l}, PV {p}");
    // (no run of that id: not `id + 1`, another test's run beside this one may have it)
    assert!(trace("nothing", id, None).unwrap().is_err() && trace("tank.level", u64::MAX, None).is_none());
    let (_, c) = trace("(tank.T - 273.15) * 2 + -1", id, None).unwrap().unwrap();
    let (_, k) = trace("tank.T", id, None).unwrap().unwrap();
    assert!((c[100] - ((k[100] - 273.15) * 2.0 - 1.0)).abs() < 1e-9);
    let (_, r) = trace("LT101_PV / tank.level", id, None).unwrap().unwrap();
    assert!((r[5] - 1.0).abs() < 1e-9 && trace("tank.T +", id, None).unwrap().is_err() && trace("tank.T )", id, None).unwrap().is_err());
}

/// A paced, endless run: an input set on the way takes effect, pacing holds it to the clock,
/// a stop ends it.
#[test]
fn live_run_takes_inputs_and_stops() {
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(TANK), None, &[], 100.0, true, None, move |t| void(ticks.send(t))).unwrap();
    let k = st.signals.iter().position(|s| s.name == "P101_RUNNING").unwrap();
    assert!(st.signals.iter().any(|s| s.name == "P101_ON" && s.input && s.boolean));
    // (its first ticks may come before it has run up, on a slow machine)
    assert!(seen.iter().take(100).any(|t| t.values[k] == 1.0), "the pump runs from its start value (TUp 1 s)");
    set_input(st.id, "P101_ON", 0.0);
    let off = seen.iter().find(|t| t.values[k] == 0.0).expect("the pump stops");
    // (a model that does not compile leaves the run before going)
    let since = std::time::Instant::now();
    let broken = load(&TANK.replace("Fabelica.Process.Pumps.Pump pump", "Fabelica.Process.Pumps.NoSuchPump pump"));
    assert!(start(&broken, None, &[], 0.0, false, None, |_| {}).is_err() && is_live(st.id));
    std::thread::sleep(std::time::Duration::from_millis(300));
    stop_run(st.id);
    let last = seen.iter().find(|t| t.done).unwrap();
    // 100 s per second in steps of 0.1 s: about 100 s more per second since (the broken model's
    // compiling, then 300 ms), not thousands
    let paced = 100.0 * since.elapsed().as_secs_f64();
    assert!(last.t > off.t + 10.0 && last.t < off.t + paced + 30.0 && last.error.is_none(), "{} → {} ({paced} paced)", off.t, last.t);
    let (t, _) = trace("tank.level", st.id, None).unwrap().unwrap();
    assert!((t.last().unwrap() - last.t).abs() < 1e-9);
}

/// Manual mode: a signal forced by hand while the run goes (the PLC's level output
/// held, the pump's run command overridden, a Boolean), and released again; the switches are
/// no variables of the run's.
#[test]
fn signals_are_forced_by_hand() {
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(TANK), None, &[], 100.0, true, None, move |t| void(ticks.send(t))).unwrap();
    assert!(st.forces.contains(&("LT101_PV".to_string(), false)) && st.forces.contains(&("pump_ACT.Run".to_string(), true)), "{:?}", st.forces);
    assert!(!st.names.iter().any(|n| n.starts_with("force")));
    let at = |n: &str| st.signals.iter().position(|s| s.name == n).unwrap();
    let (pv, running) = (at("LT101_PV"), at("P101_RUNNING"));
    let first = seen.recv().unwrap();
    assert!(first.values[pv] > 0.0 && first.values[pv] != 42.0);
    assert!(seen.iter().take(100).any(|t| t.values[running] == 1.0), "the pump runs up (TUp 1 s)");
    let (f, v) = force_inputs("LT101_PV");
    set_inputs(st.id, &[(v.clone(), 42.0), (f.clone(), 1.0)]);
    assert!(seen.iter().take(100).any(|t| t.values[pv] == 42.0), "LT101_PV held at 42");
    let (pf, pv2) = force_inputs("pump_ACT.Run");
    set_inputs(st.id, &[(pv2, 0.0), (pf, 1.0)]);
    assert!(seen.iter().take(100).any(|t| t.values[running] == 0.0), "the pump stopped by hand");
    set_inputs(st.id, &[(f, 0.0)]);
    assert!(seen.iter().take(100).any(|t| t.values[pv] != 42.0), "released: the transmitter's level again");
    // a part's value its class binds (StorageTank's `level = vessel.level`): forced, what
    // reads it sees it (its measuring point, the indicator: 1.9 m), the tank under it goes on
    assert!(st.forces.contains(&("tank.level".to_string(), false)) && st.forces.contains(&("tank.T".to_string(), false)), "{:?}", st.forces);
    assert_eq!(st.units.get("tank.level").map(String::as_str), Some("m"), "the forced part's units: its class's");
    let (lf, lv) = force_inputs("tank.level");
    set_inputs(st.id, &[(lv, 1.9), (lf.clone(), 1.0)]);
    assert!(seen.iter().take(100).any(|t| (t.values[pv] - 1.9).abs() < 1e-9), "the indicator sees the forced level");
    set_inputs(st.id, &[(lf, 0.0)]);
    assert!(seen.iter().take(100).any(|t| (t.values[pv] - 1.9).abs() > 0.02), "released: the tank's own level again");
    stop_run(st.id);
    seen.iter().find(|t| t.done).unwrap();
    let tank = super::values(st.id, "tank", None);
    assert!(tank.iter().any(|(n, v)| n == "tank.level" && *v > 0.4 && *v < 2.0), "{tank:?}");
}

/// Every connector of a Fabelica part touches its icon's graphic: its centre within 10 (half a
/// connector's width and a little) of a line of it, a lead's or the body's; none hangs beside it
/// (scripts/library.py draws a lead to one placed outside it).
#[test]
fn every_connector_touches_its_icon() {
    let lib = MoLib::for_dir(None, &[]);
    let mut loose = vec![];
    for (q, _, _) in lib.classes().into_iter().filter(|c| c.0.starts_with("Fabelica.") && !c.0.starts_with("Fabelica.Interfaces.")) {
        let Some(def) = lib.symbol_in("", &q) else { continue };
        let mo = &def.mo;
        let body: Vec<&MoShape> = mo.iter().filter(|m| m.pin.is_empty() && m.k != "text").collect();
        if body.is_empty() || def.pins.is_empty() { continue; }
        let segs: Vec<((f64, f64), (f64, f64))> = body.iter().flat_map(|m| {
            let p = &m.p;
            let pts: Vec<(f64, f64)> = match m.k {
                "rect" => vec![(p[0], p[1]), (p[2], p[1]), (p[2], p[3]), (p[0], p[3]), (p[0], p[1])],
                "ellipse" => (0..=24).map(|k| { let a = k as f64 * std::f64::consts::TAU / 24.0; ((p[0] + p[2]) / 2.0 + (p[2] - p[0]).abs() / 2.0 * a.cos(), (p[1] + p[3]) / 2.0 + (p[3] - p[1]).abs() / 2.0 * a.sin()) }).collect(),
                "poly" => { let mut v: Vec<(f64, f64)> = p.chunks(2).map(|c| (c[0], c[1])).collect(); if let Some(&f) = v.first() { v.push(f); } v }
                _ => p.chunks(2).map(|c| (c[0], c[1])).collect(),
            };
            pts.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
        }).collect();
        let xs: Vec<f64> = segs.iter().flat_map(|s| [s.0 .0, s.1 .0]).collect();
        let ys: Vec<f64> = segs.iter().flat_map(|s| [s.0 .1, s.1 .1]).collect();
        let size = (xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min)).max(ys.iter().cloned().fold(f64::MIN, f64::max) - ys.iter().cloned().fold(f64::MAX, f64::min));
        let dist = |(px, py): (f64, f64)| segs.iter().map(|&((ax, ay), (bx, by))| {
            let (dx, dy) = (bx - ax, by - ay);
            let t = if dx * dx + dy * dy > 0.0 { (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0) } else { 0.0 };
            ((px - ax - t * dx).powi(2) + (py - ay - t * dy).powi(2)).sqrt()
        }).fold(f64::MAX, f64::min);
        for p in &def.pins {
            let d = dist((p.x as f64, p.y as f64));
            if d > 10.0 {
                loose.push(format!("{q}.{}: {d:.0} from its graphic (size {size:.0})", p.name));
            }
        }
    }
    assert!(loose.is_empty(), "{loose:#?}");
}

#[test]
fn unconnected_inputs_and_bound_values_are_forceable() {
    // (a value given `final`: given, not an open input to set 0 again)
    let mods = ["A = 1".to_string(), "final y = 0.5".into(), "y(start = 1)".into()];
    assert_eq!((own_mod(&mods, "y"), own_mod(&mods, "A"), own_mod(&mods, "start")), (Some(1), Some(0), None));
    // (a value bound beside its own modifiers: bound; its modifiers only: not)
    assert_eq!((mod_parts("level(start = 0) = 0.5"), mod_parts("level(start = 0)"), mod_parts("p = {1, 2}")), (("level", "level(start = 0)", Some("0.5")), ("level", "level(start = 0)", None), ("p", "p", Some("{1, 2}"))));
    assert_eq!(mod_parts("x(unit = \")\") = 1").2, Some("1"), "a bracket in a string is none");
    assert_eq!(own_start(&["Position(unit = \"%\", start = 20)".to_string()], "Position"), Some("20".to_string()));
    let lib = MoLib::for_dir(None, &[]);
    let vals = lib.bound_values("Fabelica.Process.Vessels.StorageTank");
    assert!(vals.iter().any(|(n, b, boolean)| n == "level" && b == "vessel.level" && !boolean), "{vals:?}");
    assert!(!vals.iter().any(|(n, ..)| n == "Volume" || n == "N" || n == "vessel"), "no parameters, connectors or protected parts: {vals:?}");
    // (a binding through its class's enclosing packages, `Internal.twice`: spelled from the root,
    // for the forceable copy at the top level knows no `Internal`; its own names as they are)
    // (a package's constant and one imported too: `k`, `pi`)
    let pkg = "package C\n  constant Real pi = 3.14;\nend C;\npackage P\n  constant Real k = 3;\n  package Internal\n    function twice\n      input Real x;\n      output Real y;\n    algorithm\n      y := 2*x;\n    end twice;\n  end Internal;\n  package Parts\n    model M\n      import C.pi;\n      Real x = time;\n      Real a = Internal.twice(x) + Internal.twice(Modelica.Constants.pi);\n      Real b = k*pi*x + Internal.twice(x = k) + sum(k*i for i in 1:3);\n    end M;\n  end Parts;\nend P;\n";
    let lib = MoLib::new(&[("P.mo".to_string(), pkg.replace("  end Parts;", "    model D\n      extends M(a(start = 0) = 2*x, final x);\n    end D;\n  end Parts;"))]);
    let vals = lib.bound_values("P.Parts.D");
    assert!(vals.iter().any(|v| v.0 == "a" && v.1.replace(' ', "") == "2*x") && !vals.iter().any(|v| v.0 == "x"), "a derived class's extends binds anew: {vals:?}");
    let vals = lib.bound_values("P.Parts.M");
    let at = |n: &str| vals.iter().find(|v| v.0 == n).map(|v| v.1.replace(' ', "")).unwrap_or_default();
    assert_eq!((at("a"), at("b")), ("P.Internal.twice(x)+P.Internal.twice(Modelica.Constants.pi)".into(), "P.k*C.pi*x+P.Internal.twice(x=P.k)+sum({P.k*iforiin1:3})".into()), "{vals:?}");
    // (a valve whose position is given, not connected: switched where it is given)
    let src = TANK.replace("connect(v101_ACT.Y, v101.Position)", "// none").replace("Fabelica.Process.Valves.ControlValve v101(", "Fabelica.Process.Valves.ControlValve v101(Position = 80, ");
    let p = prepare(&load(&src), None, &[], true).unwrap();
    assert!(p.forces.contains(&("v101.Position".to_string(), false)) && p.forces.contains(&("tank.level".to_string(), false)), "{:?}", p.forces);
    assert!(p.src.contains("Position = if force__v101__Position then forceval__v101__Position else (80)") && p.src.contains("fabelica_forced_Fabelica_Process_Vessels_StorageTank tank("), "{}", p.src);
    assert!(p.stubs.contains("extends Fabelica.Process.Vessels.StorageTank(level = if force__level then forceval__level else vessel.level"), "{}", p.stubs);
    // (a part that sets a bound value itself: its own, as given; the class's copy, one for every part of it,
    // still switches it, its switch off here)
    let p = prepare(&load(&TANK.replace("StorageTank tank(Volume = 2,", "StorageTank tank(level = 0.5, Volume = 2,")), None, &[], true).unwrap();
    assert!(p.src.contains("tank(level = 0.5, ") && p.src.contains("force__level = false, forceval__level = 0"), "{}", p.src);
    assert!(p.stubs.contains("StorageTank(level = if force__level then"), "{}", p.stubs);
    // (an open input with a modifier of its own, no value: switched in it, its start the value, once)
    let src = TANK.replace("connect(v101_ACT.Y, v101.Position)", "// none").replace("Fabelica.Process.Valves.ControlValve v101(", "Fabelica.Process.Valves.ControlValve v101(Position(start = 20), ");
    let p = prepare(&load(&src), None, &[], true).unwrap();
    assert!(p.src.contains("Position(start = 20) = if force__v101__Position then forceval__v101__Position else (20)") && p.src.matches("force__v101__Position then").count() == 1, "{}", p.src);
    // (none given: their class's preset, else 0 or false, by hand too; a run
    // needs no source for it: the drives' run times, 10 s)
    let src = TANK.replace("connect(v102_ACT.Y, v102.Position)", "// none").replace("connect(P101_ON, pump_ACT.Run)", "// none");
    let p = prepare(&load(&src), None, &[], true).unwrap();
    assert!(p.forces.contains(&("v102.Position".to_string(), false)) && p.forces.contains(&("pump_ACT.Run".to_string(), true)), "{:?}", p.forces);
    assert!(p.src.contains("TOpen = if force__v101_ACT__TOpen then forceval__v101_ACT__TOpen else (10)"), "{}", p.src);
    // (a conditional input as the part switches it: MSL's Boundary_pT has p_in only with
    // use_p_in, off by default; on, and open, it takes 0 too; off again, nothing)
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let with = |m: &str| format!("model C\n  inner Modelica.Fluid.System system;\n  Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, nPorts = 1{m}) {pl};\n  Modelica.Fluid.Sources.Boundary_pT c(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, nPorts = 1) {pl};\nequation\n  connect(b.ports[1], c.ports[1]);\nend C;\n");
    let lib = MoLib::for_dir(None, &[]);
    assert_eq!(open_inputs(&load(&with(", use_p_in = true")), &lib, ""), [("b".to_string(), "p_in".to_string(), "Real", "0".to_string())]);
    assert!(open_inputs(&load(&with("")), &lib, "").is_empty() && open_inputs(&load(&with(", use_p_in = false")), &lib, "").is_empty());
    // (a condition its class's defaults do not decide, `if b` with `b = a`: not taken to be there)
    let class = "model P\n  parameter Boolean a = true;\n  parameter Boolean b = a;\n  Modelica.Blocks.Interfaces.RealInput u if b annotation(Placement(transformation(extent = {{-110, -10}, {-90, 10}})));\n  Modelica.Blocks.Interfaces.RealInput v if a annotation(Placement(transformation(extent = {{-110, 20}, {-90, 40}})));\nend P;\n";
    let mut own = MoLib::for_dir(None, &[]);
    own.defs.extend(MoLib::new(&[("P.mo".to_string(), class.to_string())]).defs);
    assert_eq!(open_inputs(&load(&format!("model D\n  P x {pl};\nend D;\n")), &own, ""), [("x".to_string(), "v".to_string(), "Real", "0".to_string())]);
    // (an input the model's equations set is not open; one they only read is)
    let read = src.replace("equation\n", "  Real seen = if pump_ACT.Run then 1 else 0;\nequation\n");
    assert!(open_inputs(&load(&read), &lib, "").contains(&("pump_ACT".to_string(), "Run".to_string(), "Boolean", "false".to_string())));
    let set = src.replace("equation\n", "equation\n  pump_ACT.Run = time > 1;\n");
    assert!(!open_inputs(&load(&set), &lib, "").iter().any(|o| o.0 == "pump_ACT" && o.1 == "Run"));
    // (an Integer input open too: its preset, 0, in a run's text and a check's, not forceable by hand)
    let int = format!("model I\n  Fabelica.Automation.MTP.DIntMan n(ManualStart = 3) {pl};\n  annotation(experiment(StopTime = 1));\nend I;\n");
    assert!(open_inputs(&load(&int), &lib, "").contains(&("n".to_string(), "Fbk".to_string(), "Integer", "0".to_string())), "{:?}", open_inputs(&load(&int), &lib, ""));
    let forced = prepare(&load(&int), None, &[], true).unwrap();
    assert!(forced.src.contains("Fbk = 0") && !forced.forces.iter().any(|f| f.0 == "n.Fbk"), "{}", forced.src);
    assert!(prepare(&load(&int), None, &[], false).unwrap().src.contains("n.Fbk = 0;"), "a check's");
    // (one with a start of its own: that start, its modifier given the value, not a second one)
    let own_start = int.replace("ManualStart = 3", "ManualStart = 3, Fbk(start = 2)");
    let forced = prepare(&load(&own_start), None, &[], true).unwrap();
    assert!(forced.src.contains("Fbk(start = 2) = 2") && !forced.src.contains("Fbk = 2"), "{}", forced.src);
    // (a check takes them so too: what runs, checks)
    assert!(check_model(&src, None, &[]).is_ok_and(|m| m.summary.starts_with("TankWithPlc:")), "{:?}", check_model(&src, None, &[]));
    assert!(p.src.contains("Position = if force__v102__Position then forceval__v102__Position else (0)") && p.src.contains("Run = if force__pump_ACT__Run then forceval__pump_ACT__Run > 0.5 else (false)"), "{}", p.src);
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let level = trace("tank.level", id, None).unwrap().unwrap().1;
    assert!(*level.last().unwrap() > 1.0, "the outlet shut, the pump off: the tank fills: {:?} {log:?}", level.last());
}

/// A run from a snapshot goes on where the snapshot was taken: same time, level and inputs.
#[test]
fn a_run_starts_from_a_snapshot() {
    let (id, ..) = simulate(&load(TANK)).unwrap();
    let snap = snapshot(id).unwrap();
    let level = |id| trace("tank.level", id, None).unwrap().unwrap();
    let (_, l1) = level(id);
    let (_, temp1) = trace("tank.T", id, None).unwrap().unwrap();
    assert_eq!(snap.t, 600.0);
    // (a snapshot at the StopTime: nothing to run, said)
    assert!(start(&load(TANK), None, &[], 0.0, false, Some(snap.clone()), |_| {}).is_err_and(|e| e.contains("past the StopTime")));
    // (on to 700 s from there, the pump off in the snapshot)
    let mut snap2 = snap.clone();
    snap2.values.iter_mut().filter(|v| v.0 == "P101_ON").for_each(|v| v.1 = 0.0);
    let (end, ended) = std::sync::mpsc::channel();
    let items = load(&TANK.replace("StopTime = 600", "StopTime = 700"));
    let st = start(&items, None, &[], 0.0, false, Some(snap2), move |t| if t.done { void(end.send(t)) }).unwrap();
    let last = ended.recv().unwrap();
    let (t, l2) = level(st.id);
    assert_eq!((t[0], last.t), (600.0, 700.0), "{:?}", last.error);
    assert!((l2[0] - l1.last().unwrap()).abs() < 1e-6, "{} after {}", l2[0], l1.last().unwrap());
    let (_, temp2) = trace("tank.T", st.id, None).unwrap().unwrap();
    assert!((temp2[0] - temp1.last().unwrap()).abs() < 1e-6);
    let k = st.signals.iter().position(|s| s.name == "P101_RUNNING").unwrap();
    let (_, out) = trace("pump.m_flow", st.id, None).unwrap().unwrap();
    assert!(last.values[k] == 0.0 && out.last().unwrap() < &(out[0] - 0.5) && l2.last().unwrap() >= &(l2[0] - 1e-3), "the pump is off: less out ({} kg/s from {}), the tank no lower", out.last().unwrap(), out[0]);
}

/// The library's components, all compiled and run. A plant with measuring points and
/// a valve drive (PressureBoundary at 2 bar, 60 degC → MeasuringPoint → Pipe → Valve opened by ValveDrive in
/// 10 s → tank, its measuring points to a pressure and a temperature indicator → control valve
/// shut → PressureBoundary); and the rest: a Joint, Orifice, Nozzle, StopValve, ThreeWayValve on a
/// ValvePositioner, ElectricHeater, AngleValve on a ValveDriveOpenClose, SafetyValve, ValveDrivePulse, a pump on a
/// PumpDrivePulse, a NetMedium.
#[test]
fn the_library_s_components_run() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let decl = |d: &[&str]| d.iter().map(|d| format!("  {d} {pl};\n")).collect::<String>();
    let eqs = |c: &[&str]| c.iter().map(|c| format!("  connect({c});\n")).collect::<String>();
    let src = format!("model Plant\n  inner Modelica.Fluid.System system;\n{}equation\n{}  annotation(experiment(StopTime = 60, Interval = 0.1));\nend Plant;\n",
        decl(&["Fabelica.Process.Net.PressureBoundary source(Pressure = 2, Temperature = 60)", "Fabelica.Process.Measurements.MeasuringPoint pm", "Fabelica.Process.Measurements.FlowIndicator fi", "Fabelica.Process.Fittings.Pipe pipe(Diameter = 50, Length = 10, Elbows = 2)",
            "Fabelica.Process.Valves.Valve xv", "Fabelica.Automation.Drives.ValveDrive xv_ACT", "Fabelica.Process.Vessels.StorageTank tank(NumberOfPorts = 2, PortHeights = {0, 0.9}, NumberOfMeasuringPoints = 2, LevelStart = 50)",
            "Fabelica.Process.Measurements.PressureIndicator pi", "Fabelica.Process.Measurements.TemperatureIndicator ti", "Fabelica.Process.Valves.ControlValve cv", "Fabelica.Process.Net.PressureBoundary sink",
            "Fabelica.Interfaces.BooleanInput XV_OPEN(start = true)", "Fabelica.Interfaces.RealInput CV_Y(start = 0)",
            "Fabelica.Interfaces.RealOutput FT", "Fabelica.Interfaces.RealOutput PT", "Fabelica.Interfaces.RealOutput TT", "Fabelica.Interfaces.BooleanOutput ZSO", "Fabelica.Interfaces.BooleanOutput ZSC"]),
        eqs(&["source.A, pm.A", "pm.B, pipe.A", "pipe.B, xv.A", "xv.B, tank.N[1]", "tank.N[2], cv.A", "cv.B, sink.A", "pm.Measure, fi.Measure", "fi.PV, FT",
            "tank.M[1], pi.Measure", "pi.PV, PT", "tank.M[2], ti.Measure", "ti.PV, TT", "XV_OPEN, xv_ACT.Open", "xv_ACT.Y, xv.Position", "xv_ACT.IsOpen, ZSO", "xv_ACT.IsClosed, ZSC", "CV_Y, cv.Position"]));
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    // (the drive's run time, its preset 10 s; its limit switches)
    assert_eq!((at("ZSC", 0.0), at("ZSO", 0.0), at("ZSC", 5.0), at("ZSO", 5.0), at("ZSO", 12.0)), (1.0, 0.0, 0.0, 0.0, 1.0), "the valve travels 10 s");
    // (what the measuring point says flows in: the tank's mass, 1 m2 of 995.586 kg/m3, rises by it)
    let (f, rise) = (at("FT", 50.0), (at("tank.level", 55.0) - at("tank.level", 45.0)) / 10.0 * 995.586);
    assert!(f > 0.5 && (f - rise).abs() < 0.05 * f, "{f} kg/s in, the level rises by {rise} kg/s");
    // (the pressure at its bottom: its 1 bar outside and its level's; the temperature between the
    // tank's 20 degC and the feed's 60)
    assert!((at("PT", 60.0) - (1.0 + 995.586 * 9.80665 * at("tank.level", 60.0) / 1e5)).abs() < 1e-6, "{}", at("PT", 60.0));
    assert!(at("TT", 60.0) > 20.5 && at("TT", 60.0) < 60.0, "{}", at("TT", 60.0));
    let rest = format!("model Rest\n  inner Modelica.Fluid.System system;\n{}equation\n{}  annotation(experiment(StopTime = 60, Interval = 0.5));\nend Rest;\n",
        decl(&["Fabelica.Process.Net.NetMedium net", "Fabelica.Process.Net.PressureBoundary s(Pressure = 3)", "Fabelica.Process.Fittings.Joint j", "Fabelica.Process.Fittings.Orifice o(PipeDiameter = 50, OrificeDiameter = 20)",
            "Fabelica.Process.Fittings.Nozzle nz(Kvs = 50)", "Fabelica.Process.Valves.StopValve sv(Kvs = 50)", "Fabelica.Process.Valves.ThreeWayValve tw(Kvs = 20)", "Fabelica.Automation.Drives.ValvePositioner tw_ACT(Value = 30)",
            "Fabelica.Process.HeatExchangers.ElectricHeater eh(Power = 100)", "Fabelica.Process.Valves.AngleValve av", "Fabelica.Automation.Drives.ValveDriveOpenClose av_ACT(Open = time > 1, Close = false)",
            "Fabelica.Process.Net.PressureBoundary outA", "Fabelica.Process.Net.PressureBoundary outB", "Fabelica.Process.Valves.SafetyValve sfv(OpeningPressure = 1, OpeningTime = 2, Kvs = 5)", "Fabelica.Process.Net.PressureBoundary outC",
            "Fabelica.Automation.Drives.ValveDrivePulse v3(Open = time > 1, Close = time > 20, Stop = false)", "Fabelica.Automation.Drives.PumpDrivePulse p2(Start = time > 1, Stop = time > 30)",
            "Fabelica.Process.Pumps.Pump pump", "Fabelica.Process.Net.PressureBoundary pin", "Fabelica.Process.Net.PressureBoundary pout"]),
        eqs(&["net.A, s.A", "s.A, j.A", "j.B, o.A", "o.B, nz.A", "nz.B, sv.A", "sv.B, tw.AB", "tw.A, eh.A", "eh.B, av.A", "av.B, outA.A", "tw.B, outB.A", "j.C, sfv.A", "sfv.B, outC.A",
            "tw_ACT.Y, tw.Position", "av_ACT.Y, av.Position", "pin.A, pump.A", "pump.B, pout.A", "p2.Y, pump.Speed"]));
    let (id, _, log) = simulate(&load(&rest)).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    // (through the stop valve forward, split by the three-way valve at 30 %, heated by 100 kW)
    assert!(at("sv.m_flow", 60.0) > 0.5 && at("av.m_flow", 60.0) > 0.1 && at("tw.Position", 60.0) > 29.0 && at("tw.Position", 60.0) < 31.0, "{} {}", at("sv.m_flow", 60.0), at("av.m_flow", 60.0));
    assert!(at("eh.T", 60.0) > 25.0, "{}", at("eh.T", 60.0));
    // (the safety valve open at 2 bar over its 1; the pulse-driven valve open, then closed; the
    // pump run from 1 s, stopped at 30 s)
    assert!(at("sfv.Position", 60.0) > 99.0 && at("sfv.m_flow", 60.0) > 0.1, "{}", at("sfv.Position", 60.0));
    assert!(at("v3.Y", 15.0) > 99.0 && at("v3.Y", 60.0) < 1.0, "{} {}", at("v3.Y", 15.0), at("v3.Y", 60.0));
    assert!(at("pump.m_flow", 20.0) > 0.1 && at("pump.m_flow", 60.0).abs() < 0.01 && at("p2.IsRunning", 20.0) == 1.0, "{} {}", at("pump.m_flow", 20.0), at("pump.m_flow", 60.0));
}

/// The library's newer parts in a water plant: a lying closed tank (its gas cushion compressed
/// as it fills: p*V of the gas the same), a valve on a polygon, indicators in other units
/// (mbar, %, m3/h), a heating jacket on the tank, a separator, a burner; an agitator and an
/// electric jacket (shown only).
#[test]
fn the_library_s_newer_parts_run() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let decl = |d: &[&str]| d.iter().map(|d| format!("  {d} {pl};\n")).collect::<String>();
    let eqs = |c: &[&str]| c.iter().map(|c| format!("  connect({c});\n")).collect::<String>();
    let src = format!("model Newer\n  inner Modelica.Fluid.System system;\n{}equation\n{}  annotation(experiment(StopTime = 60, Interval = 0.5));\nend Newer;\n",
        decl(&["Fabelica.Process.Net.PressureBoundary feed(Pressure = 3)", "Fabelica.Process.Valves.ControlValve cv(Characteristic = Fabelica.Process.Valves.ValveCharacteristic.Polygon, CharacteristicPoints = [0, 0; 50, 10; 100, 100], Kvs = 10, Position = 50)",
            "Fabelica.Process.Vessels.StorageTank tank(Position = Fabelica.Process.Vessels.TankPosition.Horizontally, Closed = true, Volume = 2, ShellLength = 4, PortHeights = {0}, LevelStart = 30, PressureStart = 1)",
            "Fabelica.Process.Measurements.PressureIndicator pi(Unit = Fabelica.Process.Measurements.PressureUnit.mbar)", "Fabelica.Process.Measurements.LevelIndicator li(Unit = Fabelica.Process.Measurements.LevelUnit.percent)",
            "Fabelica.Process.Net.PressureBoundary hot(Pressure = 2, Temperature = 80)", "Fabelica.Process.Vessels.HeatingJacket jacket(Kvs = 5, Area = 5, k = 1)", "Fabelica.Process.Net.PressureBoundary back(Pressure = 1)",
            "Fabelica.Process.Net.PressureBoundary s(Pressure = 3)", "Fabelica.Process.Measurements.MeasuringPoint pm", "Fabelica.Process.Measurements.FlowIndicator fi(Unit = Fabelica.Process.Measurements.FlowUnit.m3_h)", "Fabelica.Process.Separators.Separator sep(Kvs = 10, RateA = 30)",
            "Fabelica.Process.Net.PressureBoundary outB", "Fabelica.Process.Net.PressureBoundary outC", "Fabelica.Process.Net.PressureBoundary fuel(Pressure = 2)", "Fabelica.Process.Combustion.Burner b(HeatingValue = 10, Kvs = 0.1, Ignition = time > 1)", "Fabelica.Process.Net.PressureBoundary flue",
            "Fabelica.Process.Vessels.Agitator ag(Speed = 50)", "Fabelica.Process.Vessels.ElectricJacket ej(Q_In = 5)"]),
        eqs(&["feed.A, cv.A", "cv.B, tank.N[1]", "tank.M[1], pi.Measure", "tank.M[1], li.Measure", "hot.A, jacket.A", "jacket.B, back.A", "tank.M[1], jacket.M", "jacket.Q, tank.Q",
            "s.A, pm.A", "pm.B, sep.A", "pm.Measure, fi.Measure", "sep.B, outB.A", "sep.C, outC.A", "fuel.A, b.A", "b.B, flue.A"]));
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    // (lying: 2 m3 over 4 m, its diameter 0.798 m; its liquid's volume from its level as a
    // horizontal cylinder's; the cushion's p*V as at the start, 1 bar over 70 % of it)
    let (r, len) = ((2.0 / (std::f64::consts::PI * 4.0)).sqrt(), 4.0);
    let vol = |l: f64| len * (r * r * (1.0 - l / r).acos() - (r - l) * (2.0 * r * l - l * l).sqrt());
    let (l0, l) = (0.3 * 2.0 * r, at("tank.level", 60.0));
    assert!(l > l0 + 0.005 && at("tank.p_gas", 60.0) > 1.01, "{l} {}", at("tank.p_gas", 60.0));
    assert!((at("tank.p_gas", 60.0) * (2.0 - vol(l)) - 1.0 * (2.0 - vol(l0))).abs() < 1e-3, "{} {}", at("tank.p_gas", 60.0) * (2.0 - vol(l)), 2.0 - vol(l0));
    // (indicators: the bottom's pressure in mbar, the level in % of the diameter)
    assert!((at("pi.PV", 60.0) - 1000.0 * (at("tank.p_gas", 60.0) + 995.586 * 9.80665 * l / 1e5)).abs() < 0.5, "{}", at("pi.PV", 60.0));
    assert!((at("li.PV", 60.0) - 100.0 * l / (2.0 * r)).abs() < 1e-6, "{}", at("li.PV", 60.0));
    // (the polygon's 10 % at 50 %: Kv 1 m3/h, at first 2 bar over the cushion's 1)
    assert!((at("cv.m_flow", 0.0) - 1.0 / 3600.0 * (995.586f64 / 100.0 * 2e5).sqrt()).abs() < 0.01, "{}", at("cv.m_flow", 0.0));
    // (the jacket's 80 degC water heats the tank's)
    assert!(at("jacket.Q", 60.0) > 1.0 && at("tank.T", 60.0) > 20.1, "{} {}", at("jacket.Q", 60.0), at("tank.T", 60.0));
    // (30 % of what enters the separator out of C; the flow in m3/h)
    assert!((at("sep.m_flow_C", 60.0) - 0.3 * at("sep.m_flow", 60.0)).abs() < 1e-6 && at("sep.m_flow", 60.0) > 0.5, "{} {}", at("sep.m_flow_C", 60.0), at("sep.m_flow", 60.0));
    assert!((at("fi.PV", 60.0) - at("sep.m_flow", 60.0) / 995.586 * 3600.0).abs() < 0.01, "{}", at("fi.PV", 60.0));
    // (the burner lit at 1 s: its heat the fuel's flow times 10 MJ/kg)
    assert!(at("b.Q", 0.5) == 0.0 && (at("b.Q", 60.0) - at("b.m_flow", 60.0) * 10.0 * 1000.0).abs() < 1e-6 && at("b.Q", 60.0) > 1.0, "{} {}", at("b.Q", 60.0), at("b.m_flow", 60.0));
    assert_eq!(at("ej.Q", 60.0), 5.0);
}

/// A compressor and a turbine on air: the compressor's rise of 2 bar at full speed (5 at no flow,
/// 4 at 1 Nm3/s: sqrt 3 Nm3/s), its air heated polytropic; the turbine at its operating point
/// gives its power.
#[test]
fn a_compressor_and_a_turbine_run_on_air() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let air = "redeclare package Medium = Modelica.Media.Air.DryAirNasa";
    // (each in a model of its own, then the two in one: our rumoca fork's a15c76c6 lets a
    // package's function through two owners be two)
    let run = |parts: &str, eqs: &str| {
        let src = format!("model Air\n  inner Modelica.Fluid.System system;\n{parts}equation\n{eqs}  annotation(experiment(StopTime = 5, Interval = 0.5));\nend Air;\n");
        let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
        move |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] }
    };
    let at = run(&format!("  Fabelica.Process.Net.PressureBoundary a(Pressure = 1, Temperature = 20, {air}) {pl};\n  Fabelica.Process.Pumps.Compressor c(Speed = 100) {pl};\n  Fabelica.Process.Net.PressureBoundary b(Pressure = 3, Temperature = 20, {air}) {pl};\n"), "  connect(a.A, c.A);\n  connect(c.B, b.A);\n");
    let d_n = 1.01325e5 / (287.05 * 273.15);
    assert!((at("c.m_flow", 5.0) - 3f64.sqrt() * d_n).abs() < 0.02, "{} {}", at("c.m_flow", 5.0), 3f64.sqrt() * d_n);
    assert!((at("c.T_out", 5.0) - (293.15 * 3f64.powf(0.4 / 1.4) - 273.15)).abs() < 0.5, "{}", at("c.T_out", 5.0));
    let at = run(&format!("  Fabelica.Process.Net.PressureBoundary hp(Pressure = 15, Temperature = 400, {air}) {pl};\n  Fabelica.Process.Pumps.Turbine t {pl};\n  Fabelica.Process.Net.PressureBoundary o(Pressure = 5, Temperature = 20, {air}) {pl};\n"), "  connect(hp.A, t.In);\n  connect(t.Out, o.A);\n");
    assert!((at("t.m_flow", 5.0) - 5000.0 / 3600.0).abs() < 1e-3 && (at("t.P", 5.0) - 200.0).abs() < 10.0 && at("t.T_out", 5.0) < 400.0, "{} {} {}", at("t.m_flow", 5.0), at("t.P", 5.0), at("t.T_out", 5.0));
    let at = run(&format!("  Fabelica.Process.Net.PressureBoundary a(Pressure = 1, Temperature = 20, {air}) {pl};\n  Fabelica.Process.Pumps.Compressor c(Speed = 100) {pl};\n  Fabelica.Process.Net.PressureBoundary b(Pressure = 3, Temperature = 20, {air}) {pl};\n  Fabelica.Process.Net.PressureBoundary hp(Pressure = 15, Temperature = 400, {air}) {pl};\n  Fabelica.Process.Pumps.Turbine t {pl};\n  Fabelica.Process.Net.PressureBoundary o(Pressure = 5, Temperature = 20, {air}) {pl};\n"), "  connect(a.A, c.A);\n  connect(c.B, b.A);\n  connect(hp.A, t.In);\n  connect(t.Out, o.A);\n");
    assert!((at("c.m_flow", 5.0) - 3f64.sqrt() * d_n).abs() < 0.02 && (at("t.P", 5.0) - 200.0).abs() < 10.0, "together: {} {}", at("c.m_flow", 5.0), at("t.P", 5.0));
}

/// fabelica's own findings before rumoca: a compressor (air) between water nodes, a reactor in a
/// net of water, an open port; TankWithPlc has none but its open ports' warnings, and runs.
#[test]
fn a_diagram_is_linted_in_its_own_words() {
    let lib = MoLib::for_dir(None, &[]);
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model L\n  inner Modelica.Fluid.System system {pl};\n  Fabelica.Process.Net.PressureBoundary a {pl};\n  Fabelica.Process.Pumps.Compressor c {pl};\n  Fabelica.Process.Net.PressureBoundary b {pl};\n  Fabelica.Process.Reactors.StirredTankReactor r(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) {pl};\n  Fabelica.Process.Net.PressureBoundary f {pl};\n  Fabelica.Process.Valves.Valve v {pl};\nequation\n  connect(a.A, c.A);\n  connect(c.B, b.A);\n  connect(f.A, r.N[1]);\nend L;\n");
    let items = load(&src);
    let found = lint(&items, &lib, "");
    let errors: Vec<_> = found.iter().filter(|f| f.error).map(|f| (f.inst.as_str(), f.message.as_str())).collect();
    assert!(errors.iter().any(|(i, m)| *i == "c" && m.contains("DryAirNasa") && m.contains("ConstantPropertyLiquidWater")), "{errors:?}");
    assert!(errors.iter().any(|(i, m)| *i == "r" && m.contains("needs a mixture")), "{errors:?}");
    assert!(found.iter().any(|f| !f.error && f.inst == "v" && f.pin == "A") && !errors.iter().any(|(i, _)| *i == "a" || *i == "v"), "{found:?}");
    // (a run stops at them, before rumoca)
    let err = prepare(&items, None, &[], false).err().unwrap_or_default();
    assert!(err.contains("one net, one medium"), "{err}");
    // (the reactor with its own mixture, the node feeding it too: fine)
    let ok = src.replace("StirredTankReactor r(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater)", "StirredTankReactor r").replace(&format!("Fabelica.Process.Net.PressureBoundary f {pl}"), &format!("Fabelica.Process.Net.PressureBoundary f(redeclare package Medium = Fabelica.Media.LiquidMixture) {pl}"));
    assert!(!lint(&load(&ok), &lib, "").iter().any(|f| f.error && (f.inst == "r" || f.inst == "f")), "{:?}", lint(&load(&ok), &lib, ""));
    for (name, text) in EXAMPLES {
        assert!(!lint(&load(text), &lib, "").iter().any(|f| f.error), "{name}: {:?}", lint(&load(text), &lib, ""));
    }
    // (an Integer into a Real: said by name, the block that converts named)
    let src = format!("model L\n  Fabelica.Automation.Logic.StepChain c {pl};\n  Fabelica.Interfaces.RealOutput y {pl};\n  Modelica.Blocks.Continuous.FirstOrder f {pl};\n  Modelica.Blocks.Math.IntegerToReal i {pl};\nequation\n  connect(c.Step, y);\n  connect(f.u, c.Step);\n  connect(c.Step, i.u);\nend L;\n");
    let found: Vec<_> = lint(&load(&src), &lib, "").into_iter().filter(|f| f.error).map(|f| (f.inst, f.pin, f.message)).collect();
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|(i, p, m)| i == "c" && p == "Step" && m.contains("c.Step is an Integer") && m.contains("a Real: put a Modelica.Blocks.Math.IntegerToReal between them")) && found.iter().any(|(_, _, m)| m.contains(", y a Real")) && found.iter().any(|(_, _, m)| m.contains(", f.u a Real")), "{found:?}");
}

/// Mixtures: a tank fed with A and B starts pure I (its start values kept), mixing and
/// warming; a reactor makes C of them, its composition summing to 1; a column splits a 0.4 feed
/// into a richer distillate and a poorer bottoms, its reflux running, its reboiler heating; each
/// component goes by its boiling point, one its condenser cannot condense leaves at I.
#[test]
fn mixtures_react_and_separate() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let m = "redeclare package Medium = Fabelica.Media.LiquidMixture";
    let run = |parts: String, eqs: &str, stop: f64| {
        let src = format!("model Mix\n  inner Modelica.Fluid.System system;\n{parts}equation\n{eqs}  annotation(experiment(StopTime = {stop}, Interval = 1));\nend Mix;\n");
        let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
        move |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] }
    };
    let feeds = format!("  Fabelica.Process.Net.PressureBoundary fa(Pressure = 3, Temperature = 30, X = {{1, 0, 0, 0, 0}}, {m}) {pl};\n  Fabelica.Process.Net.PressureBoundary fb(Pressure = 3, Temperature = 50, X = {{0, 1, 0, 0, 0}}, {m}) {pl};\n  Fabelica.Process.Valves.Valve va(Kvs = 2, Position = 100, {m}) {pl};\n  Fabelica.Process.Valves.Valve vb(Kvs = 2, Position = 100, {m}) {pl};\n");
    let at = run(format!("{feeds}  Fabelica.Process.Vessels.StorageTank tank(Volume = 4, ShellLength = 2, NumberOfPorts = 2, PortHeights = {{0, 0}}, LevelStart = 25, TemperatureStart = 20, XStart = {{0, 0, 0, 0, 1}}, {m}) {pl};\n"), "  connect(fa.A, va.A);\n  connect(fb.A, vb.A);\n  connect(va.B, tank.N[1]);\n  connect(vb.B, tank.N[2]);\n", 100.0);
    assert!(at("tank.X[5]", 0.0) > 0.999 && at("tank.T", 0.0) > 19.9 && at("tank.T", 0.0) < 20.1, "its start: {} {}", at("tank.X[5]", 0.0), at("tank.T", 0.0));
    assert!(at("tank.X[5]", 100.0) < 0.95 && at("tank.X[1]", 100.0) > 0.01 && at("tank.T", 100.0) > 20.5, "{} {} {}", at("tank.X[5]", 100.0), at("tank.X[1]", 100.0), at("tank.T", 100.0));
    let sum = |at: &dyn Fn(&str, f64) -> f64, p: &str, t: f64| (1..=5).map(|i| at(&format!("{p}[{i}]"), t)).sum::<f64>();
    assert!((sum(&at, "tank.X", 100.0) - 1.0).abs() < 1e-6);
    let at = run(format!("{feeds}  Fabelica.Process.Reactors.StirredTankReactor rx(Volume = 2, Height = 2, PortHeights = {{1.5, 1.5}}, LevelStart = 20, ReactionEnthalpy = -500, {m}) {pl};\n"), "  connect(fa.A, va.A);\n  connect(fb.A, vb.A);\n  connect(va.B, rx.N[1]);\n  connect(vb.B, rx.N[2]);\n", 100.0);
    assert!(at("rx.xC", 0.0).abs() < 1e-9 && at("rx.xC", 100.0) > 0.005 && at("rx.r", 100.0) > 0.0 && at("rx.Q_reaction", 100.0) > 0.0, "{} {} {}", at("rx.xC", 100.0), at("rx.r", 100.0), at("rx.Q_reaction", 100.0));
    assert!((at("rx.xA", 100.0) + at("rx.xB", 100.0) + at("rx.xC", 100.0) + at("rx.xD", 100.0) + at("rx.xI", 100.0) - 1.0).abs() < 1e-6);
    // (a column: A and B its keys, I lighter than both (40 degC): I goes up with A)
    let column = |x: &str, col: &str, st: &str, tst: f64, more: &str, eqs: &str| run(format!("  Fabelica.Process.Net.PressureBoundary feed(Pressure = 3, Temperature = 60, X = {{{x}}}, {m}) {pl};\n  Fabelica.Process.Valves.Valve vf(Kvs = 15, Position = 100, {m}) {pl};\n  Fabelica.Process.Separators.Column col(RefluxSpeed = 100, RefluxPosition = 100{col}) {pl};\n  Fabelica.Process.Valves.Valve vd(Kvs = 10, Position = 30, {m}) {pl};\n  Fabelica.Process.Net.PressureBoundary dist(Pressure = 0.5, {m}) {pl};\n  Fabelica.Process.Valves.Valve vb(Kvs = 10, Position = 40, {m}) {pl};\n  Fabelica.Process.Net.PressureBoundary bot(Pressure = 0.5, {m}) {pl};\n  Fabelica.Process.Net.PressureBoundary cwi(Pressure = 3, Temperature = 20) {pl};\n  Fabelica.Process.Net.PressureBoundary cwo(Pressure = 1) {pl};\n  Fabelica.Process.Net.PressureBoundary sti(Pressure = 3, Temperature = {tst}{st}) {pl};\n  Fabelica.Process.Net.PressureBoundary sto(Pressure = 1{st}) {pl};\n{more}"),
        &format!("{eqs}  connect(feed.A, vf.A);\n  connect(vf.B, col.F);\n  connect(col.D, vd.A);\n  connect(vd.B, dist.A);\n  connect(col.B, vb.A);\n  connect(vb.B, bot.A);\n  connect(cwi.A, col.CoolingIn);\n  connect(col.CoolingOut, cwo.A);\n  connect(sti.A, col.HeatingIn);\n  connect(col.HeatingOut, sto.A);\n"), 60.0);
    let at = column("0.4, 0.6, 0, 0, 0", "", "", 125.0, "", "");
    assert!(at("col.xD", 60.0) > 0.6 && at("col.xB", 60.0) < 0.35 && at("col.R", 60.0) > 0.1 && at("col.Q_Reb", 60.0) > 100.0, "{} {} {} {}", at("col.xD", 60.0), at("col.xB", 60.0), at("col.R", 60.0), at("col.Q_Reb", 60.0));
    let at = column("0.4, 0.5, 0, 0, 0.1", ", BoilingPointsOther = {100, 100, 40}", "", 125.0, "", "");
    let (d, b) = (|i: usize| at(&format!("col.X_D[{i}]"), 60.0), |i: usize| at(&format!("col.X_B[{i}]"), 60.0));
    assert!(d(1) > b(1) && d(5) > 0.1 && b(5) < 0.1 && d(5) > 2.0*b(5), "A {} {}, I {} {}", d(1), b(1), d(5), b(5));
    assert!(((1..=5).map(d).sum::<f64>() - 1.0).abs() < 1e-6 && ((1..=5).map(b).sum::<f64>() - 1.0).abs() < 1e-6);
    // (I boiling at -20 degC: its condenser (cooling water 20 degC) does not condense it; it leaves at I, open to 0.5 bar)
    let at = column("0.4, 0.5, 0, 0, 0.1", ", BoilingPointsOther = {100, 100, -20}", "", 125.0, &format!("  Fabelica.Process.Valves.Valve vi(Kvs = 10, Position = 100, {m}) {pl};\n  Fabelica.Process.Net.PressureBoundary vent(Pressure = 0.5, {m}) {pl};\n"), "  connect(col.I, vi.A);\n  connect(vi.B, vent.A);\n");
    assert!(at("col.m_flow_I", 60.0) > 0.05 && (at("col.m_flow_I", 60.0) - at("col.m_flow_gas", 60.0)).abs() < 1e-3 && at("col.X_D[5]", 60.0) < 0.01, "I {} gas {} X_D[5] {}", at("col.m_flow_I", 60.0), at("col.m_flow_gas", 60.0), at("col.X_D[5]", 60.0));
    // (its reboiler heated with IF97 steam, superheated at 3 bar, condensing at 1 bar: two-phase)
    let at = column("0.4, 0.6, 0, 0, 0", ", redeclare package Medium_ST = Modelica.Media.Water.StandardWater", ", redeclare package Medium = Modelica.Media.Water.StandardWater", 150.0, "", "");
    assert!(at("col.Q_Reb", 60.0) > 100.0 && at("col.xD", 60.0) > at("col.xB", 60.0), "{} {} {}", at("col.Q_Reb", 60.0), at("col.xD", 60.0), at("col.xB", 60.0));
}

/// The component library's previews: each of the Fabelica library's runs and draws what its part does (a
/// valve's Kvs fully open, a pump's head at zero flow, a draining tank's level falling, a batch
/// making C); an MSL block a step response, a source its output; a fluid part without one of
/// its own none; the previews are no parts to place.
#[test]
fn previews_run_and_show_what_a_part_does() {
    let lib = MoLib::for_dir(None, &[]);
    assert!(!lib.classes().iter().any(|c| c.0.contains(".Previews.")));
    let run = |q: &str| {
        let spec = lib.preview_spec(q).unwrap_or_else(|| panic!("{q}: no preview"));
        run_preview(&spec, None, &[]).unwrap_or_else(|e| panic!("{q}: {e}\n{}", spec.model))
    };
    let last = |p: &Preview, k: usize| (*p.curves[k].x.last().unwrap(), *p.curves[k].y.last().unwrap());
    let first = |p: &Preview, k: usize| (p.curves[k].x[0], p.curves[k].y[0]);
    for q in ["Valve", "ControlValve", "AngleValve"] {
        let p = run(&format!("Fabelica.Process.Valves.{q}"));
        assert_eq!(p.curves.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Linear", "Quadratic", "Equal %"]);
        // (fully open: Kvs 10 each; half open: linear 5, quadratic 2.5)
        assert!(p.curves.iter().all(|c| (c.y.last().unwrap() - 10.0).abs() < 0.2), "{q}: {:?}", p.curves.iter().map(|c| c.y.last()).collect::<Vec<_>>());
        let half = |k: usize| p.curves[k].y[p.curves[k].x.iter().position(|x| *x >= 50.0).unwrap()];
        assert!((half(0) - 5.0).abs() < 0.3 && (half(1) - 2.5).abs() < 0.3 && half(2) < half(1), "{q}: {} {} {}", half(0), half(1), half(2));
    }
    let p = run("Fabelica.Process.Pumps.Pump");
    // (full speed: 5 bar at no flow, sqrt(5) kg/s at none; 50 %: a quarter of the head)
    assert!((first(&p, 0).0 - 5f64.sqrt()).abs() < 0.05 && p.curves[0].x.iter().zip(&p.curves[0].y).any(|(m, dp)| m.abs() < 0.05 && (dp - 5.0).abs() < 0.15), "{:?}", first(&p, 0));
    assert!((first(&p, 2).0 - 1.25f64.sqrt()).abs() < 0.05, "{:?}", first(&p, 2));
    let p = run("Fabelica.Process.Pumps.Compressor");
    assert!(p.curves.len() == 3 && first(&p, 0).0 > first(&p, 2).0 && first(&p, 2).0 > 0.0, "{:?} {:?}", first(&p, 0), first(&p, 2));
    let p = run("Fabelica.Process.Fittings.Orifice");
    assert!(last(&p, 1).0 > last(&p, 0).0 && last(&p, 0).0 > 0.0, "{:?} {:?}", last(&p, 0), last(&p, 1));
    let p = run("Fabelica.Process.Vessels.StorageTank");
    assert!(first(&p, 0).1 > 0.85 && last(&p, 0).1 < first(&p, 0).1 - 0.2 && last(&p, 1).1 < first(&p, 1).1, "{:?} {:?} {:?}", first(&p, 0), last(&p, 0), last(&p, 1));
    let p = run("Fabelica.Process.Reactors.StirredTankReactor");
    assert!(last(&p, 2).1 > 0.1 && last(&p, 0).1 < 0.45 && first(&p, 2).1.abs() < 1e-9, "{:?} {:?}", last(&p, 0), last(&p, 2));
    // (a buffer charged from the top: its top warm within half an hour, its bottom still cold, at the end
    // warm too; a CHP's 5 kW and 9.5 kW at full load, its fuel cut once stopped; a stove's water
    // jacket 6 kW and its room 4 kW after three hours, the embers dying down)
    let at = |p: &Preview, k: usize, x: f64| p.curves[k].y[p.curves[k].x.iter().position(|v| *v >= x).unwrap()];
    let p = run("Fabelica.Thermal.BufferTank");
    assert!(at(&p, 0, 0.5) > 65.0 && at(&p, 2, 0.5) < 41.0 && last(&p, 2).1 > 65.0, "{} {} {:?}", at(&p, 0, 0.5), at(&p, 2, 0.5), last(&p, 2));
    let p = run("Fabelica.Thermal.CombinedHeatPower");
    assert!((at(&p, 0, 55.0) - 5.0).abs() < 0.01 && (at(&p, 1, 55.0) - 9.5).abs() < 0.1 && last(&p, 2).1.abs() < 1e-6, "{} {} {:?}", at(&p, 0, 55.0), at(&p, 1, 55.0), last(&p, 2));
    // (a heat pump's map: the datasheet's 11.2 kW at 3.05 kW at A2/W35)
    let p = run("Fabelica.Thermal.HeatPump");
    assert!((at(&p, 0, 2.0) - 11.2).abs() < 0.2 && (at(&p, 1, 2.0) - 3.05).abs() < 0.05 && at(&p, 0, 10.0) > at(&p, 0, -5.0), "{} {} {} {}", at(&p, 0, 2.0), at(&p, 1, 2.0), at(&p, 0, 10.0), at(&p, 0, -5.0));
    let p = run("Fabelica.Thermal.WoodStove");
    assert!((5.4..6.1).contains(&at(&p, 1, 2.95)) && (3.6..4.1).contains(&at(&p, 2, 2.95)) && last(&p, 0).1 < 0.5, "{} {} {:?}", at(&p, 1, 2.95), at(&p, 2, 2.95), last(&p, 0));
    let p = run("Fabelica.Automation.Drives.PumpDrive");
    let y = |t: f64| p.curves[0].y[p.curves[0].x.iter().position(|x| *x >= t).unwrap()];
    assert!(y(0.5).abs() < 1e-6 && (y(6.5) - 100.0).abs() < 0.5 && (y(11.5) - 40.0).abs() < 0.5 && y(15.9).abs() < 0.5, "{} {} {} {}", y(0.5), y(6.5), y(11.5), y(15.9));
    let p = run("Fabelica.Automation.Drives.ValveDrive");
    assert!((p.curves[0].y.iter().cloned().fold(0.0, f64::max) - 100.0).abs() < 0.5 && last(&p, 0).1 < 0.5);
    // (the controllers and their blocks, two packages deep: each its own preview by its name.
    // A lag of 10 s behind a P controller of gain 2 settles at 2/3 of the set point 50, behind a
    // PI controller on it)
    let c = |n: &str| run(&format!("Fabelica.Automation.Control.{n}"));
    let p = c("PIDController");
    assert!((last(&p, 1).1 - 100.0 / 3.0).abs() < 0.05 && (last(&p, 2).1 - 50.0).abs() < 0.05, "{:?} {:?}", last(&p, 1), last(&p, 2));
    // (off above 6 on the way up, on again below 4 on the way down: at 5 both)
    let p = c("TwoPointController");
    let ys: Vec<f64> = p.curves[0].x.iter().zip(&p.curves[0].y).filter(|(x, _)| (**x - 5.0).abs() < 0.05).map(|(_, y)| *y).collect();
    assert!(ys.contains(&100.0) && ys.contains(&0.0), "{ys:?}");
    // (a dead band of 20 %: at 50 % both closed, each fully open at its end)
    let p = c("SplitRange");
    let mid = p.curves[0].x.iter().position(|x| *x >= 50.0).unwrap();
    assert!(first(&p, 0).1 == 100.0 && p.curves[0].y[mid] == 0.0 && p.curves[1].y[mid] == 0.0 && (last(&p, 1).1 - 100.0).abs() < 1e-6);
    assert!((last(&c("Selector"), 2).1).abs() < 1e-6 && (first(&c("Selector"), 2).1 - 50.0).abs() < 1e-6);
    let p = c("RatioStation");
    assert!((last(&p, 0).1 - 5.0).abs() < 1e-6 && (last(&p, 1).1 - 20.0).abs() < 1e-6);
    // (the lead jumps to TLead/TLag = 2, both settle at 1)
    let p = c("LeadLag");
    assert!((p.curves[1].y.iter().cloned().fold(0.0, f64::max) - 2.0).abs() < 0.03 && (last(&p, 1).1 - 1.0).abs() < 0.01 && (last(&p, 2).1 - 1.0).abs() < 0.01, "{:?}", last(&p, 1));
    // (the input 3 s before: 1 + 0.2*(10 - 3 - 1))
    assert!((last(&c("DeadTime"), 1).1 - 2.2).abs() < 1e-3);
    assert!((c("SetpointRamp").curves[1].y.iter().cloned().fold(0.0, f64::max) - 10.0).abs() < 0.02);
    // (past its last point, 120: linear 100 + 0.5*20, the others hold 100)
    let p = c("LookupTable1D");
    assert!((last(&p, 0).1 - 110.0).abs() < 1e-6 && last(&p, 1).1 == 100.0 && last(&p, 2).1 == 100.0 && (first(&p, 0).1 + 40.0).abs() < 1e-6, "{:?}", last(&p, 0));
    let p = c("LookupTable2D");
    assert!((last(&p, 0).1 - 30.0).abs() < 1e-6 && (last(&p, 1).1 - 80.0).abs() < 1e-6 && (last(&p, 2).1 - 100.0).abs() < 1e-6, "{:?}", last(&p, 1));
    // (the logic blocks, their signals one above the other, 2 apart. The limit switch's Above on
    // above U 80 on the way up, off below 75 on the way down: at 78 both; Below likewise at 22)
    let l = |n: &str| run(&format!("Fabelica.Automation.Logic.{n}"));
    let y = |p: &Preview, k: usize, t: f64| p.curves[k].y[p.curves[k].x.iter().position(|x| *x >= t).unwrap()];
    let p = l("LimitSwitch");
    let at_u = |k: usize, u: f64| p.curves[k].x.iter().zip(&p.curves[k].y).filter(|(x, _)| (**x - u).abs() < 0.2).map(|(_, y)| *y).collect::<Vec<_>>();
    assert!(at_u(0, 78.0).contains(&1.0) && at_u(0, 78.0).contains(&0.0) && at_u(1, 22.0).contains(&1.0) && at_u(1, 22.0).contains(&0.0), "{:?} {:?}", at_u(0, 78.0), at_u(1, 22.0));
    // (Set and Reset both at 7 s: Reset wins, Q 0, drawn at 2; Set wins, 1)
    let p = l("Latch");
    assert!(y(&p, 2, 7.0) == 2.0 && y(&p, 3, 7.0) == 1.0 && y(&p, 2, 2.0) == 3.0);
    // (on delay 2 s: the pulse at 1 s passes nothing, the one from 4 s from 6 s; off delay: to 8 s)
    let p = l("OnDelay");
    assert!(y(&p, 1, 1.5) == 0.0 && y(&p, 1, 5.9) == 0.0 && y(&p, 1, 6.1) == 1.0 && y(&p, 1, 9.1) == 0.0);
    let p = l("OffDelay");
    assert!(y(&p, 1, 4.5) == 1.0 && y(&p, 1, 7.9) == 1.0 && y(&p, 1, 8.1) == 0.0);
    // (two of three from 3 s to 9 s; all three agree from 5 s to 7 s)
    let p = l("Voter2oo3");
    assert!(y(&p, 3, 2.5) == 2.0 && y(&p, 3, 4.0) == 3.0 && y(&p, 3, 9.5) == 2.0 && y(&p, 4, 6.0) == 0.0 && y(&p, 4, 8.0) == 1.0);
    let p = l("EdgeDetector");
    assert!(y(&p, 1, 2.5) == 3.0 && y(&p, 1, 3.5) == 2.0 && y(&p, 2, 6.5) == 1.0 && y(&p, 2, 7.5) == 0.0);
    let p = l("StepChain");
    assert!([2.0, 4.0, 6.0, 9.0].map(|t| y(&p, 0, t)) == [1.0, 2.0, 3.0, 0.0] && y(&p, 1, 9.0) == 1.0, "{:?}", [2.0, 4.0, 6.0, 9.0].map(|t| y(&p, 0, t)));
    // (the instrumentation: a step through one lag of 10 s, 63 % at 11 s, through two (10 and 5 s)
    // less; the transmitter's current held at 3.8 and 20.5 mA beyond its range, 0 mA in its break
    // at 15 s, its Y there U as the break came, 12; two seeds, two noises; 3 bits, 8 steps of 100/7)
    let i = |n: &str| run(&format!("Fabelica.Automation.Instrumentation.{n}"));
    let p = i("SensorLag");
    assert!((y(&p, 1, 11.0) - (1.0 - (-1f64).exp())).abs() < 0.01 && y(&p, 2, 11.0) < y(&p, 1, 11.0) - 0.1 && first(&p, 1).1 == 0.0, "{} {}", y(&p, 1, 11.0), y(&p, 2, 11.0));
    let p = i("Transmitter");
    assert!(first(&p, 1).1 == 3.8 && p.curves[1].y.iter().cloned().fold(0.0, f64::max) == 20.5 && y(&p, 1, 15.0) == 0.0 && (y(&p, 2, 15.0) - 12.0).abs() < 1e-6, "{:?} {} {}", first(&p, 1), y(&p, 1, 15.0), y(&p, 2, 15.0));
    let p = i("Noise");
    assert!(p.curves[0].y != p.curves[1].y && p.curves[0].y.iter().all(|v| v.abs() < 5.0) && p.curves[0].y.iter().any(|v| v.abs() > 0.5));
    let p = i("Quantizer");
    let mut steps: Vec<i64> = p.curves[1].y.iter().map(|v| (v * 0.07).round() as i64).collect();
    steps.dedup();
    assert!(steps == (0..8).collect::<Vec<i64>>() && p.curves[1].y.iter().all(|v| (v * 0.07 - (v * 0.07).round()).abs() < 1e-9), "{steps:?}");
    // (an MSL block: a step at its time constant, its output to 1 - e^-8 by the end)
    let p = run("Modelica.Blocks.Continuous.FirstOrder");
    assert_eq!(p.curves.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["u", "y"]);
    assert!((last(&p, 1).1 - 1.0).abs() < 1e-3 && first(&p, 1).1.abs() < 1e-9, "{:?}", last(&p, 1));
    let p = run("Modelica.Blocks.Sources.Sine");
    assert!(p.curves.len() == 1 && p.curves[0].y.iter().any(|v| *v > 0.9) && p.curves[0].y.iter().any(|v| *v < -0.9));
    // (the thermal parts: 90 l of water, 374.9 kJ/K, cooling from 80 degC through 20 W/K, 20 +
    // 60*e^(-24 h/18745 s) after a day; the wall warmed before the water, both alike at the end;
    // the radiators Qn at 75 degC (their water lagging a little behind the ramp), above it the
    // exponent 1.3 the higher; the room 20*(1 - e^(-43200/20000)) = 17.69 degC after 12 h; 1000
    // kW in 1 kg/s of air some 920 K, cp 1.09 kJ/(kg.K) on the average)
    let t = |n: &str| run(&format!("Fabelica.Thermal.{n}"));
    let p = t("HeatLoss");
    assert!((last(&p, 0).1 - (20.0 + 60.0 * (-86400f64 * 20.0 / (0.09 * 995.586 * 4184.0)).exp())).abs() < 0.01 && y(&p, 1, 3.0) < y(&p, 0, 3.0) - 10.0, "{:?}", last(&p, 0));
    let p = t("WallCapacity");
    assert!(y(&p, 0, 200.0) > y(&p, 1, 200.0) + 5.0 && (last(&p, 0).1 - last(&p, 1).1).abs() < 0.2 && first(&p, 1).1 == 20.0, "{} {}", y(&p, 0, 200.0), y(&p, 1, 200.0));
    let p = t("Radiator");
    assert!((y(&p, 0, 75.0) / 2.0 - 1.0).abs() < 0.02 && (y(&p, 1, 75.0) / 2.0 - 1.0).abs() < 0.02 && last(&p, 0).1 > last(&p, 1).1 && first(&p, 0).1 < first(&p, 1).1, "{} {} {:?} {:?}", y(&p, 0, 75.0), y(&p, 1, 75.0), last(&p, 0), last(&p, 1));
    let p = t("Room");
    assert!((y(&p, 0, 12.0) - 20.0 * (1.0 - (-43200f64 / 20000.0).exp())).abs() < 0.01 && first(&p, 0).1 == 0.0, "{}", y(&p, 0, 12.0));
    let p = t("CombustionChamber");
    assert!((900.0..960.0).contains(&last(&p, 0).1) && first(&p, 0).1 < 21.0, "{:?}", last(&p, 0));
    // (the fittings. The check valves closed against the flow (their leak) and below their
    // opening pressures, both fully open at 0.6 bar, 10/3600*sqrt(rho*600) = 2.1469 kg/s; at 0.15
    // bar the one of 0.05 bar fully open, 1.0735 kg/s, the one of 0.2 closed. The reducer drawn on
    // by 0.1 kg/s in its rounded corner: 0.0399 of its band, 2.98003 bar; by 6.1 kg/s fully
    // open, 6 - (6.1*360)^2*100/rho Pa = 1.1563 bar. The filter: 0.13017*e^(2*2*399/rho) = 0.6456
    // bar at 399 s, clean again after 400 s)
    let f = |n: &str| run(&format!("Fabelica.Process.{n}"));
    let p = f("Valves.CheckValve");
    let at_dp = |k: usize, d: f64| p.curves[k].y[p.curves[k].x.iter().position(|x| *x >= d - 1e-9).unwrap()];
    assert!((last(&p, 0).1 - 2.1469).abs() < 1e-3 && (last(&p, 1).1 - 2.1469).abs() < 1e-3 && (at_dp(0, 0.15) - 1.0735).abs() < 2e-3 && at_dp(1, 0.15).abs() < 1e-5 && first(&p, 0).1 < 0.0 && first(&p, 0).1 > -1e-6, "{:?} {:?} {}", last(&p, 0), first(&p, 0), at_dp(0, 0.15));
    let p = f("Valves.PressureReducer");
    assert!((first(&p, 0).0 - 0.1).abs() < 1e-9 && (first(&p, 0).1 - 2.98003).abs() < 1e-4 && (last(&p, 0).1 - 1.1563).abs() < 1e-3 && last(&p, 1).1 == 3.0, "{:?} {:?}", first(&p, 0), last(&p, 0));
    let p = f("Fittings.Filter");
    assert!((y(&p, 0, 399.0) - 0.13017 * (4.0f64 * 399.0 / 995.586).exp()).abs() < 1e-3 && y(&p, 0, 410.0) < 0.15 && y(&p, 1, 410.0) < 0.05 && first(&p, 1).1 == 0.0, "{} {}", y(&p, 0, 399.0), y(&p, 0, 410.0));
    assert!(lib.preview_spec("Modelica.Fluid.Vessels.OpenTank").is_none() && lib.preview_spec("Fabelica.Process.Measurements.LevelIndicator").is_none());
}

/// Gas volumes in our rumoca fork: the MSL's room with CO2 (moist air, a trace substance)
/// starts near 1000 ppm and is aired to about 320 ppm in an hour (100 m3, 5 changes of air an
/// hour at 1.2 kg/m3: a time constant of 1031 s).
#[test]
fn a_room_is_aired_of_its_co2() {
    let src = "model R\n  extends Modelica.Fluid.Examples.TraceSubstances.RoomCO2;\n  annotation(experiment(StopTime = 3600, Interval = 10));\nend R;\n";
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    let (x, y) = trace("traceVolume.C", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    let at = |t: f64| y[x.iter().position(|v| *v >= t - 1e-9).unwrap()];
    assert!(at(60.0) > 1.2e-3 && (at(3600.0) - 4.884e-4).abs() < 1e-5, "{} {}", at(60.0), at(3600.0));
    // (e-folding: the excess over the fresh air's 4.557e-4, a time constant later, down to 1/e)
    let excess = |t: f64| at(t) - 0.3 * 1.519e-3;
    assert!((excess(1631.0) / excess(600.0) - (-1f64).exp()).abs() < 0.03, "{}", excess(1631.0) / excess(600.0));
}

/// A part's parameters to estimate from data are kept in its annotation
/// (`__fabelica(estimate(…))`): set, changed and taken away again, the rest as written.
#[test]
fn estimate_marks_are_kept_in_the_annotation() {
    let pl = "annotation(Placement(transformation(origin = {0, 0}, extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model M\n  Modelica.Blocks.Continuous.FirstOrder p(k = 2, T = 5) \"a lag\" {pl};\n  Modelica.Blocks.Continuous.FirstOrder q(k = 1) annotation(__fabelica(along = \"x\"), Placement(transformation(origin = {{40, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\nend M;\n");
    let mark = |items: &mut Vec<Item>, inst: &str, est: &str| {
        for it in items.iter_mut() {
            if let Item::Sym { attrs, .. } = it {
                if attrs.get("InstName").map(String::as_str) == Some(inst) {
                    if est.is_empty() { attrs.remove("Estimate"); } else { attrs.insert("Estimate".into(), est.into()); }
                }
            }
        }
    };
    let est = |items: &[Item], inst: &str| items.iter().find_map(|it| match it { Item::Sym { attrs, .. } if attrs.get("InstName").map(String::as_str) == Some(inst) => Some(attrs.get("Estimate").cloned().unwrap_or_default()), _ => None }).unwrap();
    let mut items = load(&src);
    mark(&mut items, "p", "k(min = 0.5, max = 5), T(min = 1, max = 20)");
    mark(&mut items, "q", "k(min = 0, max = 3)");
    let w = write(&items).unwrap();
    assert!(w.contains("p(k = 2, T = 5) \"a lag\" annotation(Placement(transformation(origin = {0, 0}, extent = {{-10, -10}, {10, 10}})), __fabelica(estimate(k(min = 0.5, max = 5), T(min = 1, max = 20))));"), "{w}");
    assert!(w.contains("annotation(__fabelica(along = \"x\", estimate(k(min = 0, max = 3))), Placement("), "{w}");
    let mut back = load(&w);
    assert_eq!((est(&back, "p"), est(&back, "q")), ("k(min = 0.5, max = 5), T(min = 1, max = 20)".to_string(), "k(min = 0, max = 3)".to_string()));
    // (changed, moved; taken away: as it was)
    mark(&mut back, "p", "T(min = 2, max = 9)");
    if let Some(Item::Sym { x, .. }) = back.iter_mut().find(|it| matches!(it, Item::Sym { attrs, .. } if attrs.get("InstName").map(String::as_str) == Some("p"))) { *x = 10; }
    let w2 = write(&back).unwrap();
    assert!(w2.contains("origin = {1.25, 0}") && w2.contains("__fabelica(estimate(T(min = 2, max = 9)))"), "{w2}");
    let mut gone = load(&w2);
    mark(&mut gone, "p", "");
    mark(&mut gone, "q", "");
    let w3 = write(&gone).unwrap();
    assert!(!w3.contains("estimate") && w3.contains("annotation(__fabelica(along = \"x\"), Placement(") && w3.contains("p(k = 2, T = 5) \"a lag\" annotation(Placement(transformation(origin = {1.25, 0}, extent = {{-10, -10}, {10, 10}})));"), "{w3}");
}

/// A connection's linear analysis point is kept in its annotation (`__fabelica(analysis = …)`),
/// set, changed and taken away again, the rest of the statement as written; a new connection
/// carries its own.
#[test]
fn analysis_points_are_kept_in_their_connections() {
    let src = "model M\n  Modelica.Blocks.Continuous.PI pi;\n  Modelica.Blocks.Continuous.FirstOrder plant;\nequation\n  connect(pi.y, plant.u) annotation(Line(points = {{10, 0}, {20, 0}}, color = {0, 0, 127}));\n  connect(plant.y, pi.u);\nend M;\n";
    let with = |items: &[Item], k: usize, to: &str| items.iter().enumerate().map(|(j, it)| match it {
        Item::Conn { a, b, p, extra, .. } if j == k => Item::Conn { a: a.clone(), b: b.clone(), p: p.clone(), extra: extra.clone(), ap: to.into() },
        it => it.clone(),
    }).collect::<Vec<_>>();
    let items = load(src);
    let conns: Vec<usize> = items.iter().enumerate().filter(|(_, i)| matches!(i, Item::Conn { .. })).map(|(k, _)| k).collect();
    let marked = write(&with(&with(&items, conns[0], "loop"), conns[1], "out")).unwrap();
    assert!(marked.contains("connect(pi.y, plant.u) annotation(Line(points = {{10, 0}, {20, 0}}, color = {0, 0, 127}), __fabelica(analysis = \"loop\"));"), "{marked}");
    assert!(marked.contains("connect(plant.y, pi.u) annotation(__fabelica(analysis = \"out\"));"), "{marked}");
    let back = load(&marked);
    let aps: Vec<String> = back.iter().filter_map(|i| if let Item::Conn { ap, .. } = i { Some(ap.clone()) } else { None }).collect();
    assert_eq!(aps, ["loop", "out"]);
    let changed = write(&with(&back, conns[0], "in")).unwrap();
    assert!(changed.contains("__fabelica(analysis = \"in\")") && !changed.contains("\"loop\""));
    assert_eq!(write(&with(&with(&back, conns[0], ""), conns[1], "")).unwrap(), src);
    let mut items = load(src);
    items.push(Item::Conn { a: "pi.y".into(), b: "plant.k".into(), p: vec![], extra: vec![], ap: "in".into() });
    assert!(write(&items).unwrap().contains("connect(pi.y, plant.k) annotation(__fabelica(analysis = \"in\"));"));
}

/// A loop linearized at its analysis points: a P controller of gain 4 around
/// 1/(s + 1)³, the loop opened after the controller, L = 4/(s + 1)³: 6.02 dB of gain margin at
/// √3 rad/s, 27.1° of phase margin; the plant measured: its gain 1 open. Closed instead, an input
/// perturbation there: from it to the plant's output 1/5; its steady state searched first: the
/// plant's output at 4/5, the point steady.
#[test]
fn a_loop_is_linearized_at_its_analysis_points() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = |ap: &str| format!("model Loop\n  Modelica.Blocks.Sources.Constant r(k = 1) {pl};\n  Modelica.Blocks.Math.Feedback fb {pl};\n  Modelica.Blocks.Math.Gain k(k = 4) {pl};\n  Modelica.Blocks.Continuous.FirstOrder p1(k = 1, T = 1) {pl};\n  Modelica.Blocks.Continuous.FirstOrder p2(k = 1, T = 1) {pl};\n  Modelica.Blocks.Continuous.FirstOrder p3(k = 1, T = 1) {pl};\nequation\n  connect(r.y, fb.u1);\n  connect(fb.y, k.u);\n  connect(k.y, p1.u) annotation(__fabelica(analysis = \"{ap}\"));\n  connect(p1.y, p2.u);\n  connect(p2.y, p3.u);\n  connect(p3.y, fb.u2) annotation(__fabelica(analysis = \"out\"));\n  annotation(experiment(StopTime = 10));\nend Loop;\n");
    let near = |a: f64, b: f64, tol: f64| (a - b).abs() <= tol * b.abs().max(1.0);
    let out = linearization(&load(&src("loop")), None, &[], &LinAsk::default()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(out.lin.inputs, ["k.y → p1.u (L)"]);
    assert_eq!(out.lin.outputs, ["k.y (L)", "p3.y"]);
    assert_eq!(out.lin.states.len(), 3, "{:?}", out.lin.states);
    let l = out.analysis.channels.iter().find(|c| c.output == 0).unwrap();
    let m = l.margins.clone().expect("a loop's margins");
    assert!(near(m.gm_db.unwrap(), 6.0206, 3e-3) && near(m.w_gm.unwrap(), 3f64.sqrt(), 3e-3), "{m:?}");
    assert!(near(m.pm_deg.unwrap(), 27.1, 5e-3) && near(m.w_pm.unwrap(), 1.2328, 3e-3), "{m:?}");
    let plant = out.analysis.channels.iter().find(|c| c.output == 1).unwrap();
    assert!(near(plant.dc_gain.unwrap(), 1.0, 1e-9) && plant.margins.is_none(), "{:?}", plant.dc_gain);
    assert!(out.analysis.modes.iter().all(|md| near(md.re, -1.0, 1e-6)), "{:?}", out.analysis.modes);
    // (closed, a perturbation: its steady state first)
    let out = linearization(&load(&src("in")), None, &[], &LinAsk { trim: true, ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    let ch = &out.analysis.channels[0];
    assert!(near(ch.dc_gain.unwrap(), 0.2, 1e-9) && out.dx < 1e-9, "{:?} {}", ch.dc_gain, out.dx);
    assert!(out.label.starts_with("steady state"), "{}", out.label);
    // (no analysis point, nothing asked: said)
    assert!(linearization(&load(&src("out").replace("analysis = \"out\"", "analysis = \"\"")), None, &[], &LinAsk::default()).unwrap_err().contains("no input"));
}

/// The level control example: its PI controller holds the tank at its 1 m set point; linearized
/// at its steady state, the loop opened at the controller's output has a phase margin of more
/// than 45° and a gain margin of more than 6 dB or none, its plant a self-regulating tank.
#[test]
fn the_level_control_example_holds_and_is_robust() {
    let src = include_str!("../../../examples/LevelControl.mo");
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    let (x, y) = trace("tank.level", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    assert!((y.last().unwrap() - 1.0).abs() < 0.02, "level {} at {}", y.last().unwrap(), x.last().unwrap());
    let out = linearization(&load(src), None, &[], &LinAsk { trim: true, outputs: vec!["tank.level".into()], ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    let l = out.analysis.channels.iter().find(|c| c.margins.is_some()).expect("its loop");
    let m = l.margins.clone().unwrap();
    assert!(m.pm_deg.unwrap() > 45.0 && m.gm_db.map_or(true, |g| g > 6.0) && out.dx < 1e-6, "{m:?} {}", out.dx);
}

/// LevelMPC: on the set point's step to 1.7 m the PI controller's level passes the limit of
/// 1.75 m, the MPC's does not and is at its set point within 300 s; the outlet's disturbance it
/// has made up for within 150 s, where the PI controller is still 2 cm short; on the step down to
/// 1.2 m its level does not fall below it.
#[test]
fn the_mpc_keeps_its_level_below_its_limit_where_a_pi_controller_passes_it() {
    let (id, _, log) = simulate(&load(include_str!("../../../examples/LevelMPC.mo"))).unwrap_or_else(|e| panic!("{e}"));
    let get = |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}"));
    let ((t, pi), (_, mpc)) = (get("lt101.PV"), get("lt201.PV"));
    let at = |y: &[f64], s: f64| y[t.iter().position(|v| *v >= s - 1e-6).unwrap_or(t.len() - 1)];
    let span = |y: &[f64], a: f64, b: f64| t.iter().zip(y).filter(|(s, _)| **s >= a && **s <= b).map(|(_, v)| *v).collect::<Vec<f64>>();
    let max = |v: Vec<f64>| v.into_iter().fold(f64::MIN, f64::max);
    let min = |v: Vec<f64>| v.into_iter().fold(f64::MAX, f64::min);
    assert!(max(span(&pi, 100.0, 1300.0)) > 1.76, "the PI controller passes 1.75 m");
    assert!(max(span(&mpc, 0.0, 2000.0)) < 1.705 && (at(&mpc, 400.0) - 1.7).abs() < 0.005, "the MPC: below the limit, at 1.7 m by 400 s: {} max, {} at 400 s", max(span(&mpc, 0.0, 2000.0)), at(&mpc, 400.0));
    assert!((at(&mpc, 950.0) - 1.7).abs() < 0.003 && at(&pi, 950.0) < 1.68, "the disturbance: MPC {}, PI {}", at(&mpc, 950.0), at(&pi, 950.0));
    assert!(min(span(&mpc, 1300.0, 2000.0)) > 1.195 && min(span(&pi, 1300.0, 2000.0)) < 1.17, "the step down: MPC {}, PI {}", min(span(&mpc, 1300.0, 2000.0)), min(span(&pi, 1300.0, 2000.0)));
    assert!((at(&mpc, 2000.0) - 1.2).abs() < 0.002, "{}", at(&mpc, 2000.0));
    // (a model of a cost not unimodal: its least at u = 0.02, both first probes of a golden
    // section over 0 to 1 alike; the grid finds it)
    let bell = "model Bump\n  function Lin\n    extends Fabelica.Automation.Predictive.Derivative;\n  algorithm\n    dxi := u;\n  end Lin;\n  function Bell\n    extends Fabelica.Automation.Predictive.Output;\n  algorithm\n    y := 1 - exp(-1000*(x[1] - 0.02)^2);\n  end Bell;\n  Modelica.Blocks.Sources.Constant zero(k = 0);\n  Fabelica.Automation.Predictive.MPC mpc(redeclare function derivative = Lin, redeclare function controlled = Bell, ModelParameters = {0}, Moves = 1, StepsPerMove = 1, Horizon = 1, Ts = 1, UMin = 0, UMax = 1, MoveWeight = 0, StateGain = {0}, DisturbanceGain = 0);\nequation\n  connect(zero.y, mpc.SP);\n  connect(zero.y, mpc.PV);\n  annotation(experiment(StopTime = 2));\nend Bump;\n";
    let (id, _, log) = simulate(&load(bell)).unwrap_or_else(|e| panic!("{e}"));
    let (_, y) = trace("mpc.Y", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    assert!((y[y.len() / 4] - 0.02).abs() < 1e-3, "{}", y[y.len() / 4]);
}

/// LevelLinearMPC: the LinearMPC, its model the linear analysis's of the tank at 1.18 m, keeps
/// its level below the limit as the nonlinear MPC does and comes to 1.7 m as soon; it starts
/// where the measurement is (no drift at 1.0 m), and past the disturbance, its model slower
/// than the plant then, its observer's disturbance brings it back to its set point.
#[test]
fn the_linear_mpc_keeps_its_level_below_its_limit_as_the_nonlinear_one() {
    let (id, _, log) = simulate(&load(include_str!("../../../examples/LevelLinearMPC.mo"))).unwrap_or_else(|e| panic!("{e}"));
    let get = |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}"));
    let ((t, lin), (_, mpc)) = (get("lt101.PV"), get("lt201.PV"));
    let at = |y: &[f64], s: f64| y[t.iter().position(|v| *v >= s - 1e-6).unwrap_or(t.len() - 1)];
    let top = lin.iter().fold(f64::MIN, |a, b| a.max(*b));
    assert!(top < 1.705 && (at(&lin, 400.0) - 1.7).abs() < 0.005 && (at(&lin, 400.0) - at(&mpc, 400.0)).abs() < 0.005, "{top} max, {} at 400 s", at(&lin, 400.0));
    assert!((at(&lin, 50.0) - 1.0).abs() < 0.001 && (at(&lin, 1300.0) - 1.7).abs() < 0.002 && (at(&lin, 2000.0) - 1.2).abs() < 0.002, "{} at 50 s, {} at 1300 s, {} at 2000 s", at(&lin, 50.0), at(&lin, 1300.0), at(&lin, 2000.0));
    let d = get("lic101.Disturbance").1;
    assert!(at(&d, 700.0).abs() < 1.0 && (at(&d, 1300.0) + 11.3).abs() < 1.0, "the disturbance {} at 700 s, {} at 1300 s", at(&d, 700.0), at(&d, 1300.0));
}

/// The linear analysis's model as a LinearMPC's: two lags linearized between their analysis
/// points, the LinearMPC of that channel (its matrices, its point, its horizon and cycle), and
/// with it the lags held at a set point and freed of a disturbance at their output.
#[test]
fn a_linear_mpc_from_the_linear_analysis_holds_its_set_point() {
    let place = |x: i32| format!("annotation(Placement(transformation(origin = {{{x}, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})))");
    let plant = format!("model P\n  Modelica.Blocks.Sources.Constant u(k = 1) {};\n  Modelica.Blocks.Continuous.FirstOrder p1(k = 2, T = 20) {};\n  Modelica.Blocks.Continuous.FirstOrder p2(k = 1, T = 5) {};\n  Fabelica.Interfaces.RealOutput y {};\nequation\n  connect(u.y, p1.u) annotation(Line(points = {{{{-49, 0}}, {{-11, 0}}}}), __fabelica(analysis = \"in\"));\n  connect(p1.y, p2.u) annotation(Line(points = {{{{11, 0}}, {{29, 0}}}}));\n  connect(p2.y, y) annotation(Line(points = {{{{51, 0}}, {{80, 0}}}}), __fabelica(analysis = \"out\"));\nend P;\n", place(-60), place(0), place(40), place(80));
    let out = linearization(&load(&plant), None, &[], &LinAsk { trim: true, ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    let (mods, kept, notes) = crate::linear::linear_mpc(&out.lin, 0, 0, out.u0[0], out.y0[0]).unwrap();
    assert_eq!(mods, "States = 2, A = [-0.05, 0; 0.2, -0.2], B = {0.1, 0}, C = {0, 1}, D = 0, U0 = 1, Y0 = 2, Ts = 5, Horizon = 100", "{kept:?}");
    assert!(notes.is_empty(), "{notes:?}");
    let run = format!("model L\n  Modelica.Blocks.Sources.Step sp(height = 1, offset = 2, startTime = 20) {};\n  Fabelica.Automation.Predictive.LinearMPC mpc({mods}, UMax = 5) {};\n  Modelica.Blocks.Continuous.FirstOrder p1(k = 2, T = 20, initType = Modelica.Blocks.Types.Init.SteadyState) {};\n  Modelica.Blocks.Continuous.FirstOrder p2(k = 1, T = 5, initType = Modelica.Blocks.Types.Init.SteadyState) {};\n  Modelica.Blocks.Sources.Step dist(height = 0.5, startTime = 300) {};\n  Modelica.Blocks.Math.Add pv {};\nequation\n  connect(sp.y, mpc.SP);\n  connect(mpc.Y, p1.u);\n  connect(p1.y, p2.u);\n  connect(p2.y, pv.u1);\n  connect(dist.y, pv.u2);\n  connect(pv.y, mpc.PV);\n  annotation(experiment(StopTime = 600, Interval = 1));\nend L;\n", place(-60), place(-20), place(20), place(40), place(60), place(80));
    let (id, _, log) = simulate(&load(&run)).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("pv.y", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    let at = |s: f64| y[t.iter().position(|v| *v >= s - 1e-6).unwrap_or(t.len() - 1)];
    assert!((at(280.0) - 3.0).abs() < 0.01 && (at(600.0) - 3.0).abs() < 0.01, "{} {}", at(280.0), at(600.0));
}

/// A stiff model on the implicit solver it asks for (`__fabelica_solver = "bdf"`, set and taken
/// away again as the rest of the experiment stays): Modelica.Fluid's HeatingSystem, its valve
/// opened at 2000 s, carries 1.6 kW at 0.0133 kg/s, 70 degC forward, 40 degC back.
#[test]
fn a_stiff_model_runs_on_its_implicit_solver() {
    let src = "model H\n  extends Modelica.Fluid.Examples.HeatingSystem;\n  annotation(experiment(StopTime = 6000, Interval = 10));\nend H;\n";
    let bdf = set_solver(src, "bdf").unwrap();
    assert!(bdf.contains("experiment(StopTime = 6000, Interval = 10, __fabelica_solver = \"bdf\")") && solver_of(&bdf) == "bdf" && solver_of(src) == "rk", "{bdf}");
    assert_eq!(set_solver(&bdf, "rk").unwrap(), src);
    assert_eq!(experiment(&bdf), (6000.0, 10.0));
    let (id, _, log) = simulate(&load(&bdf)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")).1.last().unwrap();
    assert!((last("sensor_m_flow.m_flow") - 0.013256).abs() < 3e-4 && (last("T_forward") - 343.10).abs() < 0.5 && (last("T_return") - 313.60).abs() < 0.5, "{} {} {}", last("sensor_m_flow.m_flow"), last("T_forward"), last("T_return"));
}

/// Linearized where a run is: LevelControl run to its steady state at a 1.4 m set point, its snapshot
/// (every variable by name, rumoca's own state coordinates too, numbered as that run's compile
/// numbers them) taken as the point of the linearization's own compile: steady there, its loop's
/// margins as at the trimmed point.
#[test]
fn a_loop_is_linearized_where_its_run_is() {
    let src = include_str!("../../../examples/LevelControl.mo").replace("LIC101_SP(start = 1,", "LIC101_SP(start = 1.4,");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let snap = snapshot(id).unwrap_or_else(|| panic!("no snapshot: {log:?}"));
    let at = linearization(&load(&src), None, &[], &LinAsk { op: Some(snap), outputs: vec!["tank.level".into()], ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    let trimmed = linearization(&load(&src), None, &[], &LinAsk { trim: true, outputs: vec!["tank.level".into()], ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    let pm = |o: &LinOut| o.analysis.channels.iter().find_map(|c| c.margins.clone()).and_then(|m| m.pm_deg);
    assert!(at.dx < 1e-4 && at.unset.is_empty(), "|dx/dt| {} ({}), unset {:?}", at.dx, at.dx_state, at.unset);
    assert!(pm(&at).is_some_and(|p| (p - pm(&trimmed).unwrap()).abs() < 1.0), "{:?} {:?}", pm(&at), pm(&trimmed));
}

/// A tank fed from a boundary at the ambient pressure (a PressureBoundary's default, 1 bar) over a port
/// above its level: nothing drives the feed, the port stays shut (no event chattering on the
/// solver's noise at zero drive), the tank drains through its outlet.
#[test]
fn a_tank_fed_without_drive_starts_and_drains() {
    let src = "model Tanks\n  Fabelica.Process.Net.PressureBoundary feed annotation(Placement(transformation(origin = {-60, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Process.Valves.ControlValve v1(Position = 60) annotation(Placement(transformation(origin = {-30, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Process.Vessels.StorageTank tank(NumberOfPorts = 2) annotation(Placement(transformation(origin = {0, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Process.Valves.ControlValve v2(Position = 40) annotation(Placement(transformation(origin = {30, -20}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Process.Net.PressureBoundary sink annotation(Placement(transformation(origin = {60, -20}, extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(feed.A, v1.A);\n  connect(v1.B, tank.N[2]);\n  connect(tank.N[1], v2.A);\n  connect(v2.B, sink.A);\n  annotation(experiment(StopTime = 60, Interval = 1));\nend Tanks;\n";
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    let (_, l) = trace("tank.level", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    assert!(l[0] > 0.029 && l.last().unwrap() < &l[0] && l.last().unwrap() > &0.0, "{} → {}", l[0], l.last().unwrap());
}

/// TankWithPlc linearized where its run ended (the tank full, spilling): its PLC's set points act on
/// the level, the feed valve's too though its drive settled a rounding past 100 % (the Fabelica library's
/// lim: the slope from inside, not min/max's none); an unknown name is named without the list.
#[test]
fn the_tank_plant_is_linearized_where_its_run_ended() {
    let (id, _, _) = simulate(&load(TANK)).unwrap_or_else(|e| panic!("{e}"));
    let at = LinAsk { op: Some(snapshot(id).unwrap()), inputs: vec!["V101_Y".into(), "V102_Y".into()], outputs: vec!["LT101_PV".into()], ..Default::default() };
    let o = linearization(&load(TANK), None, &[], &at).unwrap_or_else(|e| panic!("{e}"));
    let dc = |input: usize| o.analysis.channels.iter().find(|c| c.input == input).and_then(|c| (!c.none).then_some(c.dc_gain).flatten());
    let (feed, outlet) = (dc(0).expect("V101_Y has no effect"), dc(1).expect("V102_Y has no effect"));
    assert!(feed > 1e-5 && outlet < -1e-5, "{feed} {outlet}");
    // (its steady state searched from its start: the drives still travelling, the tank filling
    // to its spill; our fork's pseudo-transient continuation where Newton stalls)
    let rest = linearization(&load(TANK), None, &[], &LinAsk { op: None, trim: true, ..at.clone() }).unwrap_or_else(|e| panic!("{e}"));
    assert!(rest.dx < 1e-6, "{} {} ({})", rest.label, rest.dx, rest.dx_state);
    assert!(rest.analysis.channels.iter().all(|c| !c.none), "{:?}", rest.analysis.channels.iter().map(|c| c.dc_gain).collect::<Vec<_>>());
    let e = linearization(&load(TANK), None, &[], &LinAsk { outputs: vec!["v101.position".into()], ..at.clone() }).unwrap_err();
    assert!(e.contains("v101.position") && !e.contains("valid names"), "{e}");
}

/// Our rumoca fork's messages in a check: an unbalanced model names what it leaves over.
#[test]
fn an_unbalanced_model_names_its_leftovers() {
    let err = check_model("model U\n  Real x;\n  Real y;\nequation\n  y = 1;\nend U;\n", None, &[]).unwrap_err();
    let all = err.iter().map(|p| p.message.as_str()).collect::<Vec<_>>().join("\n");
    assert!(all.contains("left without an equation") && all.contains("`x`"), "{all}");
}

/// The pump drive: full speed, then its low speed; Dir switched while it runs takes effect
/// only once it stands, then it runs backwards (Y negative), its feedbacks alike.
#[test]
fn a_pump_drive_turns_backwards_only_from_standstill() {
    let src = "model D\n  Fabelica.Automation.Drives.PumpDrive d(Run = time > 1 and time < 15 or time > 20, Speed = time < 8, LowSpeed = 40, Dir = time > 5, TUp = 1, TDown = 1);\n  annotation(experiment(StopTime = 30, Interval = 0.1));\nend D;\n";
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    let got = |t: f64| (at("d.Y", t), at("d.IsRunning", t), at("d.AtFullSpeed", t), at("d.IsReverse", t));
    let near = |(y, run, speed, dir): (f64, f64, f64, f64), (y2, run2, speed2, dir2): (f64, f64, f64, f64)| (y - y2).abs() < 0.1 && run == run2 && speed == speed2 && dir == dir2;
    // (full speed forwards; Dir 1 from 5 s, but it runs: still forwards at its low speed)
    assert!(near(got(4.0), (100.0, 1.0, 1.0, 0.0)), "{:?}", got(4.0));
    assert!(near(got(12.0), (40.0, 1.0, 0.0, 0.0)), "{:?}", got(12.0));
    // (stopped at 15 s, standing within 0.4 s: now backwards; run again from 20 s)
    assert!(near(got(18.0), (0.0, 0.0, 0.0, 1.0)), "{:?}", got(18.0));
    assert!(near(got(25.0), (-40.0, 1.0, 0.0, 1.0)), "{:?}", got(25.0));
}

/// A run of a model's text: its values by name at a time.
fn run_at(src: &str) -> impl Fn(&str, f64) -> f64 {
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    move |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap_or_else(|| panic!("{n} at {t}"))] }
}
const CTL: &str = "Fabelica.Automation.Control";

/// The PID controller, each case by hand. P: its bias 20 and 5 %/unit times a deviation of 2.
/// PI (Kp 10, Tn 10 s, deviation 1): 10 + t %, at its limit of 100 % from 90 s, where the
/// integral part comes to rest at the limit (led back within Tn); the deviation five times as
/// large for 10 s and back, it stays at the limit; the deviation turned at 300 s, it leaves the
/// limit at once, to 100 - 10 = 90 and on down by 1 %/s (the integral part wound up would hold
/// 100 % for another 190 s). P alone (Tn 0), driven to its limit for 4 s, has its bias after it. Manual: at YManual 40 %, and
/// from there on in automatic, without a jump. DirectActing: PV 2 above SP moves a feedforward
/// of 50 % up by 10, else down. The derivative part acts on PV: a ramp of 0.5/s in both SP
/// and PV, Kp 2, Tv 5 s, takes 2*5*0.5 = 5 % off.
#[test]
fn the_pid_controller_limits_tracks_and_reverses() {
    let c = |n: &str, mods: &str| format!("  {CTL}.PIDController {n}({mods});\n");
    let src = format!("model M\n{}{}{}{}{}{}{}  annotation(experiment(StopTime = 320, Interval = 0.1));\nend M;\n",
        c("p", "Kp = 5, Tn = 0, YStart = 20, SP = 10, PV = if time > 1 then 8 else 10, FF = 0, Manual = false, YManual = 0"),
        c("pi", "Kp = 10, Tn = 10, SP = if time < 200 then 1 elseif time < 210 then 5 elseif time < 300 then 1 else -1, PV = 0, FF = 0, Manual = false, YManual = 0"),
        c("bias", "Kp = 5, Tn = 0, YStart = 50, SP = 10, PV = if time > 100 and time < 104 then -10 else 10, FF = 0, Manual = false, YManual = 0"),
        c("man", "Kp = 10, Tn = 10, SP = 1, PV = 0, FF = 0, Manual = time < 50, YManual = 40"),
        c("direct", "Kp = 5, Tn = 0, DirectActing = true, SP = 10, PV = 12, FF = 50, Manual = false, YManual = 0"),
        c("reverse", "Kp = 5, Tn = 0, SP = 10, PV = 12, FF = 50, Manual = false, YManual = 0"),
        c("d", "Kp = 2, Tn = 0, Tv = 5, SP = 0.5*time, PV = 0.5*time, FF = 50, Manual = false, YManual = 0"));
    let at = run_at(&src);
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    near("p.Y", 0.5, 20.0, 1e-6);
    near("p.Y", 2.0, 30.0, 1e-6);
    near("pi.Y", 0.5, 10.5, 0.01);
    near("pi.Y", 50.0, 60.0, 0.01);
    near("pi.Y", 95.0, 100.0, 1e-9);
    near("pi.Y", 299.0, 100.0, 1e-9);
    near("pi.Y", 205.0, 100.0, 1e-9);
    near("pi.Y", 211.0, 100.0, 1e-9);
    near("pi.I", 299.0, 100.0, 0.2);
    near("pi.Y", 300.5, 89.5, 0.3);
    near("pi.Y", 310.0, 80.0, 0.3);
    near("bias.Y", 102.0, 100.0, 1e-9);
    near("bias.Y", 110.0, 50.0, 1e-6);
    near("man.Y", 49.0, 40.0, 1e-9);
    near("man.Y", 50.1, 40.1, 0.05);
    near("man.Y", 60.0, 50.0, 0.05);
    near("direct.Y", 5.0, 60.0, 1e-6);
    near("reverse.Y", 5.0, 40.0, 1e-6);
    near("d.Y", 10.0, 45.0, 0.01);
}

/// The PID controller's Hold (PI, Kp 10, Tn 10 s, SP 1, YStart 0: Y = 10 + t while PV is 0).
/// Held from 10.3 to 20.3 s: Y stays 20.3, the integral part 10.3, though PV goes to 0.5 at 15.3
/// s; released, Y goes on from 20.3 with the new PV, at Kp*0.5/Tn = 0.5 %/s (21.3 at 22.3 s; the
/// proportional part fell by 5, the integral part was set up by 5). Held from the start (until
/// 5.3 s), YStart 30: 30, not the 40 of automatic, then on from 30 at 1 %/s. Manual beats Hold:
/// held at 15.3 from 5.3 s, in manual (YManual 40) from 10.3 to 12.3 s, held again at 40 until
/// 15.3 s, then on from 40.
#[test]
fn the_pid_controller_holds_and_goes_on_without_a_bump() {
    let c = |n: &str, mods: &str| format!("  {CTL}.PIDController {n}(Kp = 10, Tn = 10, SP = 1, FF = 0, {mods});\n");
    let src = format!("model M\n{}{}{}  annotation(experiment(StopTime = 30, Interval = 0.1));\nend M;\n",
        c("h", "PV = if time < 15.3 then 0 else 0.5, Manual = false, YManual = 0, Hold = time > 10.3 and time < 20.3"),
        c("s", "YStart = 30, PV = 0, Manual = false, YManual = 0, Hold = time < 5.3"),
        c("m", "PV = 0, Manual = time > 10.3 and time < 12.3, YManual = 40, Hold = time > 5.3 and time < 15.3"));
    let at = run_at(&src);
    let near = |n: &str, t: f64, v: f64| assert!((at(n, t) - v).abs() < 0.01, "{n} at {t} s: {} (by hand {v})", at(n, t));
    for (t, y) in [(10.0, 20.0), (10.4, 20.3), (15.4, 20.3), (20.2, 20.3), (20.4, 20.35), (22.3, 21.3)] {
        near("h.Y", t, y);
    }
    near("h.I", 20.2, 10.3);
    near("h.I", 20.4, 15.35);
    for (t, y) in [(0.0, 30.0), (5.2, 30.0), (5.4, 30.1), (8.0, 32.7)] {
        near("s.Y", t, y);
    }
    for (t, y) in [(8.0, 15.3), (11.0, 40.0), (12.4, 40.0), (15.2, 40.0), (16.3, 41.0)] {
        near("m.Y", t, y);
    }
}

/// A lead-lag and a set point ramp behind a tank's temperature start at it and leave the tank at
/// its start, 50 degC (started at rest by der(y) = 0 they took it away: the tank started at 0
/// degC). The lead-lag of gain 2 gives 100; the ramp 50; a ramp from YStart 10 at 2 a second 14
/// at 2 s.
#[test]
fn a_lead_lag_and_a_ramp_behind_a_tank_leave_its_start() {
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Vessels.StorageTank tank(Volume = 0.2, ShellLength = 2, PortHeights = {{0}}, LevelStart = 50, TemperatureStart = 50, Q = 0);\n  Fabelica.Process.Measurements.TemperatureIndicator ti;\n  {CTL}.LeadLag ll(U = ti.PV, K = 2, TLead = 0, TLag = 10);\n  {CTL}.SetpointRamp r(U = ti.PV);\n  {CTL}.SetpointRamp y(U = ti.PV, RateUp = 2, StartAtInput = false, YStart = 10);\nequation\n  connect(tank.M[1], ti.Measure);\n  annotation(experiment(StopTime = 10, Interval = 1));\nend M;\n");
    let at = run_at(&src);
    assert!(at("tank.T", 0.0) == 50.0 && at("ll.Y", 0.0) == 100.0 && (at("ll.Y", 10.0) - 100.0).abs() < 1e-9, "{} degC, {}", at("tank.T", 0.0), at("ll.Y", 0.0));
    assert!(at("r.Y", 0.0) == 50.0 && (at("r.Y", 10.0) - 50.0).abs() < 1e-9 && at("y.Y", 0.0) == 10.0 && (at("y.Y", 2.0) - 14.0).abs() < 0.03, "{} {} {}", at("r.Y", 0.0), at("y.Y", 0.0), at("y.Y", 2.0));
}

/// The blocks of a control loop, each against what it must do. PV runs from 0 up to 10 (at
/// 10 s) and back: the two-point controller around 5 with a band of 2 is on until PV passes 6
/// (6 s) and again once it is below 4 (16 s), direct acting the other way round. The split
/// range over U = 5 %/s: Y1 = 100*(1 - U/50), with a dead band of 20 % down to 0 at 40 % and
/// Y2 from 60 %, with an overlap of 20 % (-20) the other way round. The selector between 50 and
/// 100 - 5 t: the second from 10 s (Min), until then (Max). The ratio station: 2.5 t + 1. The
/// lead-lag (K 3, TLead 10 s, TLag 5 s), a step of 2 at 1 s: at once 3*2*10/5 = 12, then 6 + 6
/// e^(-(t - 1)/5); at rest from the start with its input held. The dead time: time, 3 s late. The
/// ramp: a step of 10 at 1 s at 2/s (10 at 6 s), back at 11 s at 0.5/s.
#[test]
fn the_control_blocks_do_what_they_say() {
    let src = format!("model M\n  Real pv = 10 - abs(time - 10);\n{}  annotation(experiment(StopTime = 20, Interval = 0.05));\nend M;\n", [
        "TwoPointController heat(SP = 5, PV = pv, Hysteresis = 2)", "TwoPointController cool(SP = 5, PV = pv, Hysteresis = 2, DirectActing = true)",
        "SplitRange s(U = 5*time)", "SplitRange sd(U = 5*time, DeadBand = 20)", "SplitRange so(U = 5*time, DeadBand = -20)",
        "Selector lo(U1 = 50, U2 = 100 - 5*time)", "Selector hi(U1 = 50, U2 = 100 - 5*time, Select = Fabelica.Automation.Control.Selection.Max)",
        "RatioStation r(U = time, Ratio = 2.5, Bias = 1)",
        "LeadLag ll(U = if time > 1 then 2 else 0, K = 3, TLead = 10, TLag = 5)", "LeadLag rest(U = 2, K = 3, TLead = 10, TLag = 5)",
        "DeadTime dt(U = time, T = 3)", "SetpointRamp ramp(U = if time > 1 and time < 11 then 10 else 0, RateUp = 2, RateDown = 0.5)",
        "SetpointRamp from(U = 10, RateUp = 2, StartAtInput = false, YStart = 4)",
    ].iter().map(|c| format!("  {CTL}.{c};\n")).collect::<String>());
    let at = run_at(&src);
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    for (t, on) in [(0.0, 1.0), (5.9, 1.0), (6.1, 0.0), (15.9, 0.0), (16.1, 1.0)] {
        assert_eq!((at("heat.On", t), at("heat.Y", t), at("cool.On", t)), (on, 100.0 * on, 1.0 - on), "at {t} s");
    }
    for (n, t, y1, y2) in [("s", 0.0, 100.0, 0.0), ("s", 5.0, 50.0, 0.0), ("s", 10.0, 0.0, 0.0), ("s", 15.0, 0.0, 50.0), ("s", 20.0, 0.0, 100.0),
        ("sd", 4.0, 50.0, 0.0), ("sd", 8.0, 0.0, 0.0), ("sd", 10.0, 0.0, 0.0), ("sd", 12.0, 0.0, 0.0), ("sd", 16.0, 0.0, 50.0),
        ("so", 6.0, 50.0, 0.0), ("so", 10.0, 100.0 / 6.0, 100.0 / 6.0), ("so", 12.0, 0.0, 100.0 / 3.0), ("so", 14.0, 0.0, 50.0)] {
        near(&format!("{n}.Y1"), t, y1, 1e-6);
        near(&format!("{n}.Y2"), t, y2, 1e-6);
    }
    for (n, t, y, second) in [("lo", 9.0, 50.0, 0.0), ("lo", 11.0, 45.0, 1.0), ("hi", 9.0, 55.0, 1.0), ("hi", 11.0, 50.0, 0.0)] {
        near(&format!("{n}.Y"), t, y, 1e-6);
        assert_eq!(at(&format!("{n}.U2Selected"), t), second, "{n} at {t} s");
    }
    near("r.Y", 8.0, 21.0, 1e-9);
    near("ll.Y", 0.5, 0.0, 1e-9);
    near("ll.Y", 1.05, 6.0 + 6.0 * (-0.05f64 / 5.0).exp(), 0.05);
    near("ll.Y", 6.0, 6.0 + 6.0 * (-1f64).exp(), 0.02);
    near("ll.Y", 20.0, 6.0 + 6.0 * (-19f64 / 5.0).exp(), 0.02);
    near("rest.Y", 0.0, 6.0, 1e-6);
    near("rest.Y", 10.0, 6.0, 1e-6);
    near("dt.Y", 2.0, 0.0, 1e-9);
    near("dt.Y", 8.0, 5.0, 1e-3);
    near("ramp.Y", 3.0, 4.0, 0.03);
    near("ramp.Y", 8.0, 10.0, 0.03);
    near("ramp.Y", 15.0, 8.0, 0.03);
    near("from.Y", 0.0, 4.0, 1e-9);
    near("from.Y", 2.0, 8.0, 0.03);
    near("from.Y", 5.0, 10.0, 0.03);
}

/// The characteristic curve and map. The curve over the points 0, 30, 60, 100 with the values 0,
/// 60, 80, 100, U from -20 by 10 a second: its points themselves (U 30 at 5 s: 60, however
/// read); between them linear (15: 30; 50: 60 + 20*20/30), in steps the point before (15: 0;
/// 50: 60), the nearer point (22: 60; 50: 80); past its ends held (0 and 100), or its end
/// segments on (-20: 2*-20 = -40; 120: 100 + 0.5*20). The map: in a cell's middle the mean of its
/// four corners (0, 10, 20, 50: 20), on a point itself (50); past its edge held (U2 150: as at
/// 100) or its edge cell on. A valve's polygon is read by the same function: 25 % of its Kvs
/// at 10 %, 75 % at 60 %. And the icons: their curves are drawn from X and Table.
#[test]
fn the_lookup_tables_read_their_points() {
    let t1 = "X = {0, 30, 60, 100}, Table = {0, 60, 80, 100}";
    let t2 = "X1 = {0, 50, 100}, X2 = {0, 50, 100}, Table = [0, 10, 40; 20, 50, 70; 30, 80, 100]";
    let w = "redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater";
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n  Real u = -20 + 10*time;\n{}  Modelica.Fluid.Sources.Boundary_pT a({w}, p = 2e5, T = 293.15, nPorts = 1);\n  Modelica.Fluid.Sources.Boundary_pT b({w}, p = 1e5, T = 293.15, nPorts = 1);\n  Fabelica.Process.Valves.Valve v(Kvs = 10, Characteristic = Fabelica.Process.Valves.ValveCharacteristic.Polygon, CharacteristicPoints = [0, 0; 20, 50; 100, 100], Position = 10*time);\nequation\n  connect(a.ports[1], v.A);\n  connect(v.B, b.ports[1]);\n  annotation(experiment(StopTime = 14, Interval = 0.1));\nend M;\n", [
        format!("LookupTable1D lin(U = u, {t1})"), format!("LookupTable1D linx(U = u, {t1}, Extrapolation = {CTL}.TableExtrapolation.Linear)"),
        format!("LookupTable1D steps(U = u, {t1}, Interpolation = {CTL}.TableInterpolation.Previous)"), format!("LookupTable1D near(U = u, {t1}, Interpolation = {CTL}.TableInterpolation.Nearest)"),
        format!("LookupTable2D map(U1 = 10*time, U2 = 25, {t2})"), format!("LookupTable2D on(U1 = 50, U2 = 50, {t2})"),
        format!("LookupTable2D held(U1 = 10*time, U2 = 150, {t2})"), format!("LookupTable2D past(U1 = 10*time, U2 = 150, {t2}, Extrapolation = {CTL}.TableExtrapolation.Linear)"),
    ].iter().map(|c| format!("  {CTL}.{c};\n")).collect::<String>());
    let at = run_at(&src);
    // (U: -20 at 0 s, 0 at 2, 15 at 3.5, 22 at 4.2, 30 at 5, 50 at 7, 60 at 8, 100 at 12, 120 at 14)
    let near = |n: &str, t: f64, v: f64| assert!((at(n, t) - v).abs() < 1e-6, "{n} at {t} s: {} (by hand {v})", at(n, t));
    for n in ["lin", "linx", "steps", "near"] {
        for (t, y) in [(2.0, 0.0), (5.0, 60.0), (8.0, 80.0), (12.0, 100.0)] {
            near(&format!("{n}.Y"), t, y);
        }
    }
    for (n, ys) in [("lin", [0.0, 30.0, 44.0, 60.0 + 20.0 * 20.0 / 30.0, 100.0]), ("linx", [-40.0, 30.0, 44.0, 60.0 + 20.0 * 20.0 / 30.0, 110.0]), ("steps", [0.0, 0.0, 0.0, 60.0, 100.0]), ("near", [0.0, 60.0, 60.0, 80.0, 100.0])] {
        for (t, y) in [0.0, 3.5, 4.2, 7.0, 14.0].iter().zip(ys) {
            near(&format!("{n}.Y"), *t, y);
        }
    }
    // (the map at U2 = 25: between its columns for 0 and 50; U1 25, the cell's middle, at 2.5 s)
    near("map.Y", 2.5, (0.0 + 10.0 + 20.0 + 50.0) / 4.0);
    near("map.Y", 0.0, 5.0);
    near("map.Y", 10.0, 55.0);
    near("on.Y", 1.0, 50.0);
    near("held.Y", 0.0, 40.0);
    near("held.Y", 5.0, 70.0);
    near("past.Y", 0.0, 40.0 + 30.0);
    near("past.Y", 10.0, 100.0 + 20.0);
    // (the valve: Kv in m3/h is its flow at 1 bar, of water at 995.6 kg/m3, times 3.608)
    for (t, kv) in [(1.0, 2.5), (2.0, 5.0), (6.0, 7.5), (10.0, 10.0)] {
        assert!((at("v.m_flow", t) * 3.608 - kv).abs() < 0.01, "the polygon at {t} s: {}", at("v.m_flow", t) * 3.608);
    }
    // (two packages deep: found, their inputs and outputs on the icon, the tables as parameters)
    let lib = MoLib::for_dir(None, &[]);
    let d = lib.symbol(&format!("{CTL}.LookupTable2D")).unwrap();
    assert_eq!(d.pins.iter().map(|p| (p.name.as_str(), p.dir.as_str())).collect::<Vec<_>>(), [("U1", "in"), ("U2", "in"), ("Y", "out")]);
    assert_eq!(d.params.iter().map(|p| (p.0.as_str(), p.1.as_str())).take(3).collect::<Vec<_>>(), [("X1", "{0, 100}"), ("X2", "{0, 100}"), ("Table", "[[0, 50]; [50, 100]]")], "(a matrix as rumoca writes it: the symbols' expressions read it so)");
    assert_eq!(d.mo.iter().filter(|s| s.dynamic.iter().any(|(a, e)| a == "points" && e.split_whitespace().collect::<String>().contains("Table[i,"))).count(), 3, "its three curves: {:?}", d.mo.iter().map(|s| &s.dynamic).collect::<Vec<_>>());
    let d = lib.symbol(&format!("{CTL}.PIDController")).unwrap();
    assert_eq!(d.pins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["SP", "PV", "FF", "Manual", "YManual", "Hold", "Y"]);
    assert_eq!(preview_of(&format!("{CTL}.PIDController")), "Fabelica.Previews.PIDController");
}

/// LevelControlFeedforward as it is: the set point runs from 1 m to 1.2 m at 2 mm/s (1.1 m at 50 s) and the level
/// follows. At 1.2 m the outlet valve, half open (Kv 10), passes 10/3600*sqrt(9.956*995.6*9.807*
/// 1.2) = 0.949 kg/s (the tank's port takes a little of the head: 0.947); the feed valve passes
/// 20/3600*sqrt(9.956*2e5) = 7.84 kg/s at 3 bar fully open, so it stands at 0.947/7.84 = 12.1 %:
/// what the map says for that flow, the controller's integral part adds nothing. At a feed
/// pressure of 2 bar the valve passes 5.54 kg/s: 17.1 %, by the map's column for it, again
/// without the integral part.
#[test]
fn level_control_feedforward_follows_its_ramp_and_its_feedforward_carries_the_valve() {
    let at = run_at(EXAMPLES[7].1);
    assert!((at("ramp701.Y", 50.0) - 1.1).abs() < 1e-3 && (at("ramp701.Y", 200.0) - 1.2).abs() < 1e-3, "{} {}", at("ramp701.Y", 50.0), at("ramp701.Y", 200.0));
    let (l, y, i, f) = (at("LT701_PV", 1800.0), at("LIC701_Y", 1800.0), at("lic701.I", 1800.0), at("ft702.PV", 1800.0));
    assert!((l - 1.2).abs() < 1e-3 && (f - 0.949).abs() < 0.004 && (y - 12.1).abs() < 0.1 && i.abs() < 0.1, "{l} m, {f} kg/s, {y} %, its integral part {i} %");
    let at = run_at(&EXAMPLES[7].1.replace("feed(Pressure = 3", "feed(Pressure = 2"));
    let (l, y, i) = (at("LT701_PV", 1800.0), at("LIC701_Y", 1800.0), at("lic701.I", 1800.0));
    assert!((l - 1.2).abs() < 1e-3 && (y - 17.1).abs() < 0.15 && i.abs() < 0.15, "at 2 bar: {l} m, {y} %, its integral part {i} %");
}

/// SplitRangeTemperature as it is: the feed valve (Kvs 1, half open) passes m = 0.196 kg/s at 30 degC. For 40
/// degC hot water of 90 degC must add m*(40 - 30)/(90 - 40) = m/5: its valve, as large, at a
/// fifth of the feed valve's 50 %, 10 %; the split range gives that at 55 %, the cold water
/// valve closed. For 25 degC cold water of 10 degC must add m*(30 - 25)/(25 - 10) = m/3: its
/// valve at 16.7 %, the controller's output at 50*(1 - 0.167) = 41.7 %.
#[test]
fn split_range_temperature_heats_and_cools_in_split_range() {
    let at = run_at(EXAMPLES[8].1);
    let (t, u, c, h) = (at("TT702_PV", 3600.0), at("tic702.Y", 3600.0), at("v702c.Position", 3600.0), at("v702h.Position", 3600.0));
    assert!((t - 40.0).abs() < 0.02 && (u - 55.0).abs() < 0.05 && c == 0.0 && (h - 10.0).abs() < 0.1, "40 degC: {t} degC, {u} %, cold {c} %, hot {h} %");
    let at = run_at(&EXAMPLES[8].1.replace("TIC702_SP(start = 40", "TIC702_SP(start = 25"));
    let (t, u, c, h) = (at("TT702_PV", 3600.0), at("tic702.Y", 3600.0), at("v702c.Position", 3600.0), at("v702h.Position", 3600.0));
    assert!((t - 25.0).abs() < 0.02 && (u - 125.0 / 3.0).abs() < 0.05 && (c - 50.0 / 3.0).abs() < 0.1 && h == 0.0, "25 degC: {t} degC, {u} %, cold {c} %, hot {h} %");
}

/// FlowControlWithOverride as it is: the feed valve (Kvs 20 at 5 %: Kv 1) passes 1/3600*sqrt(9.956*2e5) = 0.392
/// kg/s, less than the flow controller's 0.6 kg/s: it holds them (the level falling, a hair
/// below) while the level override stands at 100 %; at the override's 0.5 m that one's output
/// has fallen below and has the valve: the level stays at 0.5 m, the outflow is the feed's
/// 0.392 kg/s, the flow controller waits at 100 %. The valve then: 0.392 kg/s under 0.5 m,
/// Kv = 0.392*3600/sqrt(9.956*995.6*9.807*0.5) = 6.4 of 20, 32 % (the tank's port takes 3 % of
/// that head: 32.5 %).
#[test]
fn flow_control_with_override_s_level_override_takes_the_valve() {
    let at = run_at(EXAMPLES[9].1);
    assert!((at("ft703.PV", 60.0) - 0.6).abs() < 0.01 && at("FIC703_THROUGH", 60.0) == 1.0 && at("lic703.Y", 60.0) == 100.0, "{} kg/s", at("ft703.PV", 60.0));
    let (l, f, v) = (at("lt703.PV", 1800.0), at("ft703.PV", 1800.0), at("v704.Position", 1800.0));
    assert!((l - 0.5).abs() < 2e-3 && (f - 0.392).abs() < 2e-3 && v > 32.0 && v < 33.0, "{l} m, {f} kg/s, the valve at {v} %");
    assert!(at("FIC703_THROUGH", 1800.0) == 0.0 && at("fic703.Y", 1800.0) == 100.0 && (at("sel703.Y", 1800.0) - at("lic703.Y", 1800.0)).abs() < 1e-9);
}

/// RatioControl as it is: stream A's valve (Kvs 20 at 40 %: Kv 8) passes 8/3600*sqrt(9.956*2e5) =
/// 3.136 kg/s; at the ratio 0.5 stream B is 1.568 kg/s, a fifth of what its valve passes fully
/// open (7.84 kg/s): the controller's output 20 %, and the equal-percentage valve at
/// 100*(1 + ln(0.2)/ln(50)) = 58.86 %, a point of the table. The mixture: (20 + 0.5*60)/1.5 =
/// 33.33 degC. At the ratio 1: 3.136 kg/s, 40 %, and 40 degC.
#[test]
fn ratio_control_holds_its_ratio() {
    let at = run_at(EXAMPLES[10].1);
    let (a, b, y, v, t) = (at("ft704a.PV", 300.0), at("ft704b.PV", 300.0), at("fic704.Y", 300.0), at("v704b.Position", 300.0), at("TT704_PV", 300.0));
    assert!((a - 3.136).abs() < 2e-3 && (b - a / 2.0).abs() < 1e-3 && (y - 20.0).abs() < 0.05 && (v - 58.86).abs() < 0.05 && (t - 100.0 / 3.0).abs() < 0.01, "{a} and {b} kg/s, {y} %, the valve at {v} %, {t} degC");
    let at = run_at(&EXAMPLES[10].1.replace("FFC704_R(start = 0.5", "FFC704_R(start = 1"));
    let (a, b, y, t) = (at("ft704a.PV", 300.0), at("ft704b.PV", 300.0), at("fic704.Y", 300.0), at("TT704_PV", 300.0));
    assert!((b - a).abs() < 2e-3 && (y - 40.0).abs() < 0.1 && (t - 40.0).abs() < 0.01, "the ratio 1: {a} and {b} kg/s, {y} %, {t} degC");
}

/// TwoPointTemperature as it is: the feed (Kvs 1 at 30 %) is 0.3/3600*sqrt(9.956*2e5) = 0.1176 kg/s of 20
/// degC, taking 0.1176*4.184 = 0.492 kW a K from the tank's 91.8 kg (0.2 m2, 0.461 m; 384
/// kJ/K): a time constant of 780 s. Heating with 20 kW it runs towards 20 + 20/0.492 = 60.65
/// degC, cooling towards 20. The controller switches off as 41 degC reach the measuring point,
/// 41.6 s after the tank had them: by then the tank is at 60.65 - 19.65*e^(-41.6/780) = 42.02
/// degC; and on at 39, the tank by then at 20 + 19*e^(-41.6/780) = 38.01 degC.
#[test]
fn two_point_temperature_swings_wider_than_its_band_by_the_dead_time() {
    let (id, _, log) = simulate(&load(EXAMPLES[11].1)).unwrap_or_else(|e| panic!("{e}"));
    let of = |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}"));
    let (x, t) = of("tank.T");
    let late = || x.iter().zip(&t).filter(|(x, _)| **x > 1200.0).map(|(_, t)| *t);
    let (hi, lo) = (late().fold(f64::MIN, f64::max), late().fold(f64::MAX, f64::min));
    assert!((hi - 42.02).abs() < 0.05 && (lo - 38.01).abs() < 0.05, "the tank between {lo} and {hi} degC");
    // (what the controller sees is the tank, 41.6 s before; it switches at 39 and 41 degC)
    let (seen, on) = (of("line705.Y").1, of("tc705.On").1);
    let k = x.iter().position(|v| *v >= 2000.0).unwrap();
    assert!((seen[k] - t[k - 83]).abs() < 0.02, "{} then, {} seen", t[k - 83], seen[k]);
    assert!(on.windows(2).zip(seen.windows(2)).skip(400).filter(|(o, _)| o[0] != o[1]).all(|(o, s)| if o[1] == 0.0 { (s[1] - 41.0).abs() < 0.05 } else { (s[1] - 39.0).abs() < 0.05 }));
}

/// A SPICE block in a diagram: an RC low-pass (0.1 s) run by ngspice between a model's input
/// and its output follows the input's step as the circuit does.
#[test]
fn a_spice_block_co_simulates() {
    let _s = crate::ngspice::TEST_SIM.lock();
    let dir = std::env::temp_dir().join(format!("fabelica-cosim-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let asc = crate::schematic::write_asc(&[
        // (`in`, LTspice's usual input label, is a word of Modelica's own: its connector is `in_`)
        Item::Flag { x: 0, y: 0, name: "in".into(), extra: vec!["IOPIN 0 0 In".into()] },
        Item::Flag { x: 0, y: 64, name: "y".into(), extra: vec!["IOPIN 0 64 Out".into()] },
        Item::Text { x: 0, y: 128, text: "R1 in y 1k\nC1 y 0 100u\n.tran 1m".into(), directive: true, align: String::new() },
    ]);
    std::fs::write(dir.join("Filt.asc"), asc).unwrap();
    let blocks = spice_blocks(Some(&dir));
    assert_eq!((blocks.len(), blocks[0].class.as_str(), &blocks[0].ins, &blocks[0].outs), (1, "Filt", &vec!["in".to_string()], &vec!["y".to_string()]));
    // (its class's file, which Open class opens: the schematic)
    assert_eq!(class_file("Filt", Some(&dir), &[], ""), Some(dir.join("Filt.asc")));
    // the block's symbol: a box with its two connectors
    let sym = MoLib::for_dir(Some(&dir), &[]).symbol("Filt").unwrap();
    assert_eq!(sym.pins.iter().map(|p| (p.name.as_str(), p.x, p.domain.as_str())).collect::<Vec<_>>(), [("in_", -88, "real"), ("y", 88, "real")]);
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    // (two blocks of one schematic: one subcircuit, two instances, each with its own input)
    let src = format!("model Co\n  Filt f {pl};\n  Filt g {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Fabelica.Interfaces.RealOutput Y2 {pl};\nequation\n  f.in_ = if time > 0.1 then 2 else 0;\n  g.in_ = if time > 0.2 then 1 else 0;\n  connect(f.y, Y);\n  connect(g.y, Y2);\n  annotation(experiment(StopTime = 0.5, Interval = 0.01));\nend Co;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("Y", id, None).unwrap().unwrap();
    let at = |x: f64| y[t.iter().position(|v| *v >= x - 1e-9).unwrap()];
    assert!((t.len(), *t.last().unwrap()) == (51, 0.5), "{log:?}");
    // 0 until the step at 0.1 s, then 2 V (1 - e^(-(t - 0.1 s)/0.1 s)), a step of the exchange late at most
    assert!(at(0.1).abs() < 1e-9 && (at(0.2) - 1.264).abs() < 0.13 && (at(0.5) - 1.963).abs() < 0.03, "{} {} {} {log:?}", at(0.1), at(0.2), at(0.5));
    let (t2, y2) = trace("Y2", id, None).unwrap().unwrap();
    let at2 = |x: f64| y2[t2.iter().position(|v| *v >= x - 1e-9).unwrap()];
    assert!(at2(0.2).abs() < 1e-9 && (at2(0.3) - 0.632).abs() < 0.07 && (at2(0.5) - 0.950).abs() < 0.02, "{} {} {}", at2(0.2), at2(0.3), at2(0.5));
    // (a preview, a millisecond for a look at the start, as an MCU block's: no side beside the
    // model, the blocks' outputs at their start values, not refused)
    let (pid, ..) = doc_preview(&load(&src), 7_000_001, Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let (_, yp) = trace("Y", pid, None).unwrap().unwrap();
    assert!(!yp.is_empty() && yp.iter().all(|v| v.abs() < 1e-12), "{yp:?}");
    end_preview(7_000_001);
    std::fs::remove_dir_all(dir).ok();
}

/// A firmware for another chip is said before the run, not run to do nothing: a Pico's (RP2040)
/// UF2, one for the RP2350's RISC-V cores, a file that is no UF2 or HEX.
#[test]
fn an_mcu_block_s_firmware_is_checked() {
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-fw-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // (UF2 blocks of 512 bytes: magics, flags (0x2000: a family named), the family last of the header)
    let uf2 = |families: &[(u32, u32)]| -> Vec<u8> {
        families.iter().flat_map(|&(flags, family)| {
            let mut b = vec![0u8; 512];
            for (k, w) in [0x0A32_4655u32, 0x9E5D_5157, flags, 0x1000_0000, 256, 0, 1, family].iter().enumerate() {
                b[4 * k..4 * k + 4].copy_from_slice(&w.to_le_bytes());
            }
            b[508..].copy_from_slice(&0x0AB1_6F30u32.to_le_bytes());
            b
        }).collect()
    };
    let fault = |name: &str, data: &[u8]| {
        let f = dir.join(name);
        std::fs::write(&f, data).unwrap();
        mcu_block::firmware_fault(&f).unwrap_or_default()
    };
    // (as MicroPython's and pico-sdk's: an "absolute" block first, then Arm blocks)
    assert_eq!(fault("pico2.uf2", &uf2(&[(0xa000, 0xe48b_ff57), (0x2000, 0xe48b_ff59), (0x2000, 0xe48b_ff59)])), "");
    assert_eq!(fault("nofamily.uf2", &uf2(&[(0, 0)])), "");
    assert!(fault("pico.uf2", &uf2(&[(0x2000, 0xe48b_ff56)])).contains("RP2040"));
    assert!(fault("riscv.uf2", &uf2(&[(0xa000, 0xe48b_ff57), (0x2000, 0xe48b_ff5a)])).contains("RISC-V"));
    assert_eq!(fault("text.uf2", b"hello"), "not a UF2 file");
    assert_eq!(fault("empty.uf2", b""), "not a UF2 file");
    assert_eq!(fault("ok.hex", b":020000041000EA\n"), "");
    assert_eq!(fault("bad.hex", b"hello"), "not an Intel HEX file");
    assert!(fault("fw.bin", b"x").contains(".uf2"));
    std::fs::remove_dir_all(dir).ok();
}

/// What MCU blocks download is installed only as published: a file whose SHA-256 is another is
/// refused and leaves nothing behind; of Node.js's archive its `bin/node` is taken, executable.
#[test]
fn an_mcu_block_s_downloads_are_checked() {
    use sha2::Digest;
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-dl-{}", std::process::id()));
    let sum = |b: &[u8]| sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let uf2 = b"UF2 bytes".to_vec();
    let to = dir.join("mp").join("fw.uf2");
    assert!(mcu_block::install(&uf2, "fw.uf2", &"0".repeat(64), &to).unwrap_err().contains("not the one published"));
    assert!(!to.exists() && std::fs::read_dir(dir.join("mp")).map_or(true, |mut d| d.next().is_none()), "nothing left behind");
    mcu_block::install(&uf2, "fw.uf2", &sum(&uf2), &to).unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), uf2);
    // (an archive as nodejs.org's: node-v…/bin/node among other files)
    let mut tgz = tar::Builder::new(flate2::write::GzEncoder::new(vec![], flate2::Compression::fast()));
    for (name, data, mode) in [("node-vX/README.md", &b"read me"[..], 0o644), ("node-vX/bin/node", &b"#!node"[..], 0o755)] {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(mode);
        h.set_cksum();
        tgz.append_data(&mut h, name, data).unwrap();
    }
    let tgz = tgz.into_inner().unwrap().finish().unwrap();
    let node = dir.join("node").join("node");
    mcu_block::install(&tgz, "node-vX-darwin-arm64.tar.gz", &sum(&tgz), &node).unwrap();
    assert_eq!(std::fs::read(&node).unwrap(), b"#!node");
    #[cfg(unix)]
    assert!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&node).unwrap().permissions()) & 0o111 != 0);
    std::fs::remove_dir_all(dir).ok();
}

/// The downloads MCU blocks fall back on are the ones published: this computer's Node.js build
/// (it runs, as its version) and both MicroPython builds (Pico 2, Pico 2 W), each against the
/// SHA-256 fabelica holds. Downloads some 60 MB from nodejs.org and micropython.org, so not in a
/// plain test run: `cargo test --release --bin fabelica mcu_downloads -- --ignored`.
#[test]
#[ignore = "network: downloads Node.js and MicroPython"]
fn mcu_downloads_are_the_published_ones() {
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-pub-{}", std::process::id()));
    let (_, _, file, sum) = mcu_block::NODE_BUILDS.iter().find(|b| b.0 == std::env::consts::OS && b.1 == std::env::consts::ARCH).unwrap();
    let node = dir.join(if cfg!(windows) { "node.exe" } else { "node" });
    mcu_block::fetched(&format!("https://nodejs.org/dist/{}/{file}", mcu_block::NODE_VERSION), sum, &node, &|| ()).unwrap_or_else(|e| panic!("{e}"));
    let v = std::process::Command::new(&node).arg("--version").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&v.stdout).trim(), mcu_block::NODE_VERSION);
    for (file, sum) in mcu_block::MICROPYTHON {
        let fw = dir.join(file);
        mcu_block::fetched(&format!("https://micropython.org/resources/firmware/{file}"), sum, &fw, &|| ()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(mcu_block::firmware_fault(&fw), None, "{file}");
    }
    // (the MicroPython debugger and its VS Code extension, from the fork's release)
    for (file, sum) in [mcu_block::DEBUGGER, mcu_block::DEBUGGER_VSIX] {
        let to = dir.join(file);
        mcu_block::fetched(&format!("{}/{file}", mcu_block::DEBUGGER_RELEASE), sum, &to, &|| ()).unwrap_or_else(|e| panic!("{e}"));
    }
    assert_eq!(mcu_block::firmware_fault(&dir.join(mcu_block::DEBUGGER.0)), None);
    std::fs::remove_dir_all(dir).ok();
}

/// "MicroPython debugger" (GHI's debugger build, downloaded): a firmware of its own, its USB serial
/// served also with a program (its debug channel the point of it), no WiFi; the Properties panel
/// shows it by name. Its VS Code settings: the two ports added, the folder's other settings kept,
/// a settings.json with comments not written over.
#[test]
fn the_micropython_debugger_is_a_firmware_of_its_own() {
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-debugger-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Dbg.mcu.json"), r#"{"firmware": "MicroPython debugger", "program": "main.py", "out": ["GP25"]}"#).unwrap();
    std::fs::write(dir.join("main.py"), "pass\n").unwrap();
    std::fs::write(dir.join("DbgW.mcu.json"), r#"{"board": "Pico 2 W", "firmware": "micropython Debugger", "network": "nat"}"#).unwrap();
    std::fs::write(dir.join("Prog.mcu.json"), r#"{"program": "main.py"}"#).unwrap();
    let blocks = spice_blocks(Some(&dir));
    let mcu = |c: &str| blocks.iter().find(|b| b.class == c).and_then(|b| b.mcu.clone()).unwrap_or_else(|| panic!("{c}"));
    let d = mcu("Dbg");
    assert!(d.debugger && d.firmware.is_none() && d.error.is_none() && d.serves(), "{d:?}");
    assert!(!mcu("Prog").serves() && !mcu("Prog").debugger);
    assert!(mcu("DbgW").error.as_deref().is_some_and(|e| e.contains("the MicroPython debugger has no WiFi")));
    assert_eq!(mcu_config(&dir.join("Dbg.mcu.json")).unwrap()["firmware"], "MicroPython debugger");
    let fresh: serde_json::Value = serde_json::from_str(&mcu_block::debugger_settings(None, 2217).unwrap()).unwrap();
    assert_eq!(fresh, serde_json::json!({"micropython-debugger.replPort": "rfc2217://localhost:2217", "micropython-debugger.debugPort": "rfc2217://localhost:2218"}));
    let micropico = r#"{"python.analysis.extraPaths": ["~/.micropico-stubs/included"], "micropico.openOnStart": true, "micropython-debugger.debugPort": "rfc2217://localhost:9"}"#;
    let kept: serde_json::Value = serde_json::from_str(&mcu_block::debugger_settings(Some(micropico), 3000).unwrap()).unwrap();
    assert_eq!((kept["micropico.openOnStart"].clone(), kept["micropython-debugger.debugPort"].clone(), kept["micropython-debugger.replPort"].clone()), (serde_json::json!(true), serde_json::json!("rfc2217://localhost:3001"), serde_json::json!("rfc2217://localhost:3000")));
    assert!(mcu_block::debugger_settings(Some("{\n  // mine\n  \"a\": 1\n}"), 2217).unwrap_err().contains("no plain JSON"));
    // (launch.json: the block's program, also into the extension's own file with its comment lines)
    let launch = |t: Option<&str>| serde_json::from_str::<serde_json::Value>(&mcu_block::debugger_launch(t, "${workspaceFolder}/dimmer/main.py").unwrap()).unwrap();
    assert_eq!(launch(None)["configurations"][0]["program"], "${workspaceFolder}/dimmer/main.py");
    let theirs = "{\n    // Use IntelliSense to learn about possible attributes.\n    \"version\": \"0.2.0\",\n    \"configurations\": [\n        {\"type\": \"python\", \"request\": \"launch\", \"name\": \"Py\"},\n        {\"type\": \"micropython\", \"request\": \"launch\", \"name\": \"MicroPython Deploy and Debug\", \"program\": \"${workspaceFolder}/main.py\", \"sync\": true}\n    ]\n}";
    let l = launch(Some(theirs));
    assert_eq!((l["configurations"].as_array().unwrap().len(), l["configurations"][1]["program"].clone(), l["configurations"][1]["sync"].clone()), (2, serde_json::json!("${workspaceFolder}/dimmer/main.py"), serde_json::json!(true)));
    assert_eq!(launch(Some(r#"{"version": "0.2.0", "configurations": []}"#))["configurations"][0]["type"], "micropython");
    assert!(mcu_block::debugger_launch(Some("{ /* mine */ }"), "x").unwrap_err().contains("no plain JSON"));
    std::fs::remove_dir_all(dir).ok();
}

/// Open class on an MCU block: its program, for an editor (a block without one: its .mcu.json).
#[test]
fn an_mcu_block_s_class_opens_its_program() {
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-class-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/main.py"), "print(1)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), r#"{"program": "src/main.py", "out": ["GP4"]}"#).unwrap();
    std::fs::write(dir.join("C.mcu.json"), r#"{"firmware": "c.uf2", "out": ["GP4"]}"#).unwrap();
    std::fs::write(dir.join("Old.mcu.json"), r#"{"main": "src/main.py", "out": ["GP4"]}"#).unwrap();
    // (a C block's file before the board and the firmware were written out: its <Class>.uf2)
    std::fs::write(dir.join("OldC.mcu.json"), r#"{"chip": "rp2350", "out": ["GP4"]}"#).unwrap();
    std::fs::write(dir.join("OldC.uf2"), "").unwrap();
    let old = read_mcu(&dir.join("OldC.mcu.json")).unwrap().mcu.unwrap();
    assert_eq!((old.firmware, old.error), (Some(dir.join("OldC.uf2")), None));
    std::fs::write(dir.join("OldW.mcu.json"), r#"{"network": "nat", "out": ["GP4"]}"#).unwrap();
    let old = read_mcu(&dir.join("OldW.mcu.json")).unwrap().mcu.unwrap();
    assert_eq!((old.board.as_str(), old.error), ("Pico 2 W", None));
    assert_eq!(class_file("Py", Some(&dir), &[], ""), Some(dir.join("src/main.py")));
    assert_eq!(class_file("C", Some(&dir), &[], ""), Some(dir.join("C.mcu.json")));
    assert_eq!(class_file("Old", Some(&dir), &[], ""), Some(dir.join("src/main.py")));
    assert_eq!(class_file("Gone", Some(&dir), &[], ""), None);
    std::fs::remove_dir_all(dir).ok();
}

/// What a chip says comes line by line as printed: \r\n, \n and a lone \r (a progress line) end
/// one; a very long one is cut where a character ends, not inside one.
#[test]
fn an_mcu_block_s_lines_are_read_as_printed() {
    let long = "€".repeat(1000); // (3000 bytes of 3: 2000 falls inside one, cut before it)
    let bytes = format!("eins\r\nzwei\ndrei\r\r\n{long}\nletzte ohne Ende");
    let to = Mutex::new(vec![]);
    mcu_block::read_lines(bytes.as_bytes(), &to);
    let lines = to.into_inner().unwrap();
    assert_eq!(&lines[..4], ["eins", "zwei", "drei", ""]);
    assert_eq!(lines[4..6].concat(), long);
    assert!(!lines[4].contains('\u{fffd}') && !lines[5].contains('\u{fffd}'));
    assert_eq!(lines[6], "letzte ohne Ende");
}

/// A `.mcu.json` that cannot be read as it should is a block all the same, its error said when a
/// run starts (not a class gone missing); pins are taken in any case; a pin listed twice, a key
/// it does not know, a value of the wrong kind are said.
#[test]
fn an_mcu_block_s_description_is_checked() {
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-json-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Ok.mcu.json"), r#"{"firmware": "x.uf2", "in": ["gp26"], "out": ["Gp4"]}"#).unwrap();
    std::fs::write(dir.join("Pins.mcu.json"), r#"{"firmware": "x.uf2", "in": ["ADC0", "GP30"], "out": ["GP4"]}"#).unwrap();
    std::fs::write(dir.join("Broken.mcu.json"), r#"{"in": ["GP26"],"#).unwrap();
    // (a schematic of the same name: neither is taken by the folder's order, the MCU block says so)
    std::fs::write(dir.join("Twin.asc"), crate::schematic::write_asc(&[Item::Flag { x: 0, y: 0, name: "u".into(), extra: vec!["IOPIN 0 0 In".into()] }])).unwrap();
    std::fs::write(dir.join("Twin.mcu.json"), r#"{"firmware": "x.uf2", "in": ["GP26"]}"#).unwrap();
    std::fs::write(dir.join("Slips.mcu.json"), r#"{"in": ["GP26"], "out": ["GP26"], "outs": ["GP4"], "network": true}"#).unwrap();
    let blocks = spice_blocks(Some(&dir));
    let get = |c: &str| blocks.iter().find(|b| b.class == c).unwrap_or_else(|| panic!("{c} missing"));
    assert_eq!((&get("Ok").ins, &get("Ok").outs, &get("Ok").mcu.as_ref().unwrap().error), (&vec!["GP26".to_string()], &vec!["GP4".to_string()], &None));
    let pins = get("Pins").mcu.as_ref().unwrap().error.clone().unwrap();
    assert!(pins.contains("\"ADC0\" is no pin") && pins.contains("\"GP30\" is no pin"), "{pins}");
    assert_eq!(blocks.iter().filter(|b| b.class == "Twin").count(), 1);
    assert!(get("Twin").mcu.as_ref().unwrap().error.as_deref().is_some_and(|e| e.contains("Twin.asc and Twin.mcu.json both make a block Twin")));
    let slips = get("Slips").mcu.as_ref().unwrap().error.clone().unwrap();
    assert!(slips.contains("GP26 is listed twice") && slips.contains("\"outs\" is no key") && slips.contains("\"network\" is to be a text"), "{slips}");
    let broken = get("Broken").mcu.as_ref().unwrap();
    assert!(broken.error.as_deref().is_some_and(|e| e.starts_with("Broken.mcu.json: ")), "{:?}", broken.error);
    // (said at the start, before the model is compiled)
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model P\n  Pins c {pl};\nend P;\n");
    let e = simulate_in(&load(&src), Some(&dir)).err().unwrap_or_default();
    assert!(e.starts_with("MCU block c: Pins.mcu.json: "), "{e}");
    // (the Properties panel's: every key written out; a change written in their order, what is
    // wrong with it said; a file that is no JSON object not shown, so not written over)
    let ok = dir.join("Ok.mcu.json");
    assert_eq!(mcu_config(&ok).unwrap(), serde_json::json!({"board": "Pico 2", "stepping": "A4", "firmware": "x.uf2", "program": "", "network": "none", "forward": [], "port": null, "vcd": false, "in": ["gp26"], "out": ["Gp4"], "error": null}));
    // (a USB port, fabelica#14: written, read, one that is none said)
    let e = set_mcu_config(&ok, &serde_json::json!({"board": "Pico 2", "firmware": "x.uf2", "program": "", "network": "none", "port": 2300, "in": ["GP26"], "out": ["GP4"], "error": null})).unwrap();
    assert_eq!((e, mcu_config(&ok).unwrap()["port"].clone()), (None, serde_json::json!(2300)));
    std::fs::write(dir.join("Port.mcu.json"), r#"{"firmware": "x.uf2", "port": 80}"#).unwrap();
    assert!(read_mcu(&dir.join("Port.mcu.json")).and_then(|b| b.mcu?.error).is_some_and(|e| e.contains("\"port\" is to be a TCP port, 1024 to 65535")));
    assert_eq!(mcu_config(&dir.join("Pins.mcu.json")).unwrap()["in"], serde_json::json!(["ADC0", "GP30"]));
    let e = set_mcu_config(&ok, &serde_json::json!({"board": "Pico 2", "firmware": "MicroPython", "program": " ", "network": "nat", "in": ["GP26"], "out": ["GP4"], "error": null})).unwrap();
    assert!(e.as_deref().is_some_and(|e| e.contains("a network needs the board Pico 2 W")), "{e:?}");
    assert_eq!(std::fs::read_to_string(&ok).unwrap(), "{\n  \"board\": \"Pico 2\",\n  \"firmware\": \"MicroPython\",\n  \"network\": \"nat\",\n  \"in\": [\"GP26\"],\n  \"out\": [\"GP4\"]\n}\n");
    assert_eq!(set_mcu_config(&ok, &serde_json::json!({"board": "pico 2 w", "network": "nat", "in": ["GP26"]})).unwrap(), None);
    assert_eq!(mcu_config(&ok).unwrap()["board"], "Pico 2 W");
    // (its RP2350's stepping, fabelica#28: A2 written, A4 the default not; one that is none said)
    assert_eq!(set_mcu_config(&ok, &serde_json::json!({"board": "Pico 2", "stepping": "A2", "in": ["GP26"]})).unwrap(), None);
    assert_eq!((mcu_config(&ok).unwrap()["stepping"].clone(), std::fs::read_to_string(&ok).unwrap().contains("\"stepping\": \"A2\"")), (serde_json::json!("A2"), true));
    assert_eq!(set_mcu_config(&ok, &serde_json::json!({"board": "Pico 2", "stepping": "A4", "in": ["GP26"]})).unwrap(), None);
    assert!(!std::fs::read_to_string(&ok).unwrap().contains("stepping"));
    // (the record of its pins, fabelica#25: written where asked for, not as false; one that is no
    // true or false said)
    assert_eq!(set_mcu_config(&ok, &serde_json::json!({"board": "Pico 2", "vcd": true, "in": ["GP26"]})).unwrap(), None);
    assert_eq!((mcu_config(&ok).unwrap()["vcd"].clone(), std::fs::read_to_string(&ok).unwrap().contains("\"vcd\": true")), (serde_json::json!(true), true));
    assert_eq!(set_mcu_config(&ok, &serde_json::json!({"board": "Pico 2", "vcd": false, "in": ["GP26"]})).unwrap(), None);
    assert!(!std::fs::read_to_string(&ok).unwrap().contains("vcd"));
    std::fs::write(dir.join("Vcd.mcu.json"), r#"{"firmware": "x.uf2", "vcd": "yes"}"#).unwrap();
    assert!(read_mcu(&dir.join("Vcd.mcu.json")).and_then(|b| b.mcu?.error).is_some_and(|e| e.contains("\"vcd\" is to be true or false")));
    std::fs::write(dir.join("Step.mcu.json"), r#"{"firmware": "x.uf2", "stepping": "B0"}"#).unwrap();
    assert!(read_mcu(&dir.join("Step.mcu.json")).and_then(|b| b.mcu?.error).is_some_and(|e| e.contains("stepping \"B0\" is none of the RP2350's (A4, A2)")));
    assert!(mcu_config(&dir.join("Broken.mcu.json")).is_err());
    std::fs::remove_dir_all(dir).ok();
}

/// An MCU block in a diagram: an RP2350 running a PI controller's firmware (fabelica-uC's
/// firmware/rp2350: ADC on GP26, PWM on GP4, setpoint 1 V, 2 V from 0.2 s) closes the loop over a
/// plant of the model's (an RC 0.5 ms, then 0.9/(20 ms s + 1)). Needs node and
/// FABELICA_MCU_FIRMWARE (that firmware's .uf2); without it it is skipped.
#[test]
fn an_mcu_block_co_simulates() {
    let Some(fw) = std::env::var_os("FABELICA_MCU_FIRMWARE") else {
        eprintln!("an_mcu_block_co_simulates: skipped (FABELICA_MCU_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Ctrl.mcu.json"), serde_json::json!({"board": "Pico 2", "firmware": fw.to_string_lossy(), "in": ["GP26"], "out": ["GP4", "GP5"]}).to_string()).unwrap();
    let blocks = spice_blocks(Some(&dir));
    assert_eq!((blocks.len(), blocks[0].class.as_str(), &blocks[0].ins, &blocks[0].outs), (1, "Ctrl", &vec!["GP26".to_string()], &vec!["GP4".to_string(), "GP5".to_string()]));
    let sym = MoLib::for_dir(Some(&dir), &[]).symbol("Ctrl").unwrap();
    assert_eq!(sym.pins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["GP26", "GP4", "GP5"]);
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model McuLoop\n  Ctrl c {pl};\n  Modelica.Blocks.Continuous.FirstOrder rc(T = 0.5e-3) {pl};\n  Modelica.Blocks.Continuous.FirstOrder plant(k = 0.9, T = 0.02) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, rc.u);\n  connect(rc.y, plant.u);\n  connect(plant.y, c.GP26);\n  connect(plant.y, Y);\n  annotation(experiment(StopTime = 0.4, Interval = 1e-4));\nend McuLoop;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("Y", id, None).unwrap().unwrap();
    let at = |x: f64| y[t.iter().position(|v| *v >= x - 1e-9).unwrap()];
    // the controller holds the plant at its setpoints, 1 V and then 2 V (the ADC's 12 bits: 1 mV)
    assert!((at(0.19) - 1.0).abs() < 0.01 && (at(0.39) - 2.0).abs() < 0.01, "{} {} {log:?}", at(0.19), at(0.39));
    // the marker pin is high 2.7 us of each 1 ms control cycle: its mean over a step is that or 0
    let (_, mark) = trace("c.GP5", id, None).unwrap().unwrap();
    let most = mark.iter().cloned().fold(0.0, f64::max);
    assert!((most - 3.3 * 2.68e-6 / 1e-4).abs() < 0.01, "{most}");
    std::fs::remove_dir_all(dir).ok();
}

/// An MCU block running MicroPython: the official firmware for the Pico 2 and a program of its
/// own (`main`), run over the USB REPL, closes the same loop as the C firmware above. Needs
/// FABELICA_MPY_FIRMWARE (RPI_PICO2-*.uf2); without it it is skipped.
#[test]
fn an_mcu_block_runs_a_micropython_program() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_mcu_block_runs_a_micropython_program: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // (a PI controller every 1 ms: ADC on GP26, PWM on GP4, setpoint 1 V, then 2 V)
    std::fs::write(dir.join("regler.py"), "from machine import ADC, PWM, Pin, Timer\nprint('Regler: 25 °C', 'OK')\nadc = ADC(26)\npwm = PWM(Pin(4), freq=20000, duty_u16=0)\ninteg = 0.0\nk = 0\ndef cycle(t):\n    global integ, k\n    y = adc.read_u16() * 3300 / 65535\n    e = (1000 if k < 200 else 2000) - y\n    k += 1\n    u = 0.0005 * e + integ\n    if (u < 1 or e < 0) and (u > 0 or e > 0):\n        integ += 0.025 * e * 0.001\n    pwm.duty_u16(int(min(max(u, 0.0), 1.0) * 65535 + 0.5))\nTimer(freq=1000, callback=cycle)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "regler.py", "in": ["GP26"], "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model PyLoop\n  Py c {pl};\n  Modelica.Blocks.Continuous.FirstOrder rc(T = 0.5e-3) {pl};\n  Modelica.Blocks.Continuous.FirstOrder plant(k = 0.9, T = 0.02) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, rc.u);\n  connect(rc.y, plant.u);\n  connect(plant.y, c.GP26);\n  connect(plant.y, Y);\n  annotation(experiment(StopTime = 0.4, Interval = 1e-4));\nend PyLoop;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("Y", id, None).unwrap().unwrap();
    let at = |x: f64| y[t.iter().position(|v| *v >= x - 1e-9).unwrap()];
    // (the program starts once MicroPython has booted, some 20 ms on: its setpoint steps later)
    assert!((at(0.2) - 1.0).abs() < 0.01 && (at(0.39) - 2.0).abs() < 0.01, "{} {} {log:?}", at(0.2), at(0.39));
    // (what it prints, in the log as printed: UTF-8, and a line that begins as the raw REPL's frame)
    assert!(log.iter().any(|l| l == "c: Regler: 25 °C OK"), "{log:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A pin interrupt on an input fires at its edges, not at each step of the model: GP14 held high
/// for 0.3 s raises no IRQ_RISING, then low for 0.1 s and high again one (fabelica#25, the bridge
/// told the chip the level at every step, which the emulator took for an edge). Needs
/// FABELICA_MPY_FIRMWARE.
#[test]
fn a_pin_interrupt_fires_at_an_edge_not_each_step() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_pin_interrupt_fires_at_an_edge_not_each_step: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-irq-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("count.py"), "from machine import Pin\nimport time\npin = Pin(14, Pin.IN, Pin.PULL_UP)\nn = 0\ndef count(p):\n    global n\n    n += 1\npin.irq(trigger=Pin.IRQ_RISING, handler=count)\ntime.sleep_ms(200)\nprint('held', n)\ntime.sleep_ms(400)\nprint('pulsed', n)\n").unwrap();
    std::fs::write(dir.join("Irq.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "count.py", "in": ["GP14"], "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model IrqCount\n  Irq c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  c.GP14 = if time > 0.3 and time < 0.4 then 0 else 3.3;\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 0.8, Interval = 1e-3));\nend IrqCount;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    for l in ["c: held 0", "c: pulsed 1"] {
        assert!(log.iter().any(|x| x == l), "{l:?} not in {log:?}");
    }
    std::fs::remove_dir_all(dir).ok();
}

/// A block without a program is a board (fabelica#14): its USB serial is served by RFC 2217 on the
/// port its `.mcu.json` names, answered as pyserial's client (mpremote's) asks, the REPL there;
/// what is written to its file system (a `main.py`) is kept in `<Class>.flash`, and the next run
/// boots it. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn a_board_s_usb_serial_is_served_and_its_flash_kept() {
    use std::io::{Read, Write};
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_board_s_usb_serial_is_served_and_its_flash_kept: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-board-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(dir.join("Board.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "port": port, "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model OnBoard\n  Board c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend OnBoard;\n");
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(&src), Some(&dir), &[], 1.0, true, None, move |t| void(ticks.send(t))).unwrap_or_else(|e| panic!("{e}"));
    let mut log: Vec<String> = vec![];
    let served = format!("c: USB serial on rfc2217://localhost:{port} (REPL: pyserial-miniterm --raw rfc2217://localhost:{port})");
    while !log.contains(&served) {
        let t = seen.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|e| panic!("not served: {e} {log:?}"));
        log.extend(t.log);
    }
    let mut sock = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    sock.set_read_timeout(Some(std::time::Duration::from_millis(200))).unwrap();
    let mut got: Vec<u8> = vec![];
    let mut until = |sock: &mut std::net::TcpStream, want: &[u8]| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !got.windows(want.len()).any(|w| w == want) {
            assert!(std::time::Instant::now() < end, "{:?} not in {:?}", String::from_utf8_lossy(want), String::from_utf8_lossy(&got));
            let mut b = [0u8; 512];
            if let Ok(n) = sock.read(&mut b) {
                got.extend(&b[..n]);
            }
        }
        got.clear();
    };
    // (as pyserial opens an rfc2217:// port: its options, then the baud rate, answered with code 101)
    sock.write_all(&[255, 251, 44, 255, 253, 44, 255, 251, 0, 255, 253, 0, 255, 251, 3, 255, 253, 3]).unwrap();
    sock.write_all(&[255, 250, 44, 1, 0, 1, 194, 0, 255, 240]).unwrap();
    until(&mut sock, &[255, 250, 44, 101, 0, 1, 194, 0, 255, 240]);
    sock.write_all(b"\x03\r\nprint(6*7)\r\n").unwrap();
    until(&mut sock, b"42\r\n");
    // (soft resets, as mpremote makes one before each command: MicroPython comes back each time; the
    // emulator's power-state machine had the RP2040's bits and did not restart core 1, so the first
    // hung, and with that fixed the second)
    for _ in 0..2 {
        sock.write_all(b"\x04").unwrap();
        until(&mut sock, b"MPY: soft reboot\r\n");
        until(&mut sock, b">>> ");
    }
    // (its print after a while: before the USB host has the port open, as on a board, nothing is heard)
    sock.write_all(b"f=open('main.py','w');f.write(\"import time\\ntime.sleep_ms(300)\\nprint('booted', 6*7)\\n\");f.close();print('wr' + 'itten')\r\n").unwrap();
    until(&mut sock, b"written\r\n");
    drop(sock);
    stop_run(st.id);
    while seen.recv_timeout(std::time::Duration::from_secs(60)).is_ok_and(|t| !t.done) {}
    // (its flash kept: the next run boots its main.py, its print in the log)
    let start_at = std::time::Instant::now();
    while !dir.join("Board.flash").is_file() && start_at.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(dir.join("Board.flash").is_file(), "no Board.flash in {}", dir.display());
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().any(|l| l == "c: booted 42"), "{log:?}");
    // (its flash kept aside while another firmware's was there: taken back, the other's kept aside)
    use sha2::Digest;
    let hash: String = sha2::Sha256::digest(std::fs::read(&fw).unwrap()).iter().map(|b| format!("{b:02x}")).collect();
    std::fs::rename(dir.join("Board.flash"), dir.join(format!("Board.flash.fw-{}", &hash[..8]))).unwrap();
    std::fs::write(dir.join("Board.flash"), format!("fabelica flash 1\n{}\n", "a".repeat(64))).unwrap();
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().any(|l| l == "c: booted 42") && dir.join("Board.flash.fw-aaaaaaaa").is_file(), "{log:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A board's USB serial is a terminal device of this computer too (macOS, Linux): the log names it
/// and its link `/tmp/fabelica-<Class>`; a program that opens it has the REPL, and what the chip sends
/// reaches an RFC 2217 client at the same time (beside it, not in its place). Needs
/// FABELICA_MPY_FIRMWARE.
#[cfg(unix)]
#[test]
fn a_board_s_usb_serial_is_a_terminal_device_too() {
    use std::io::{Read, Write};
    use std::os::fd::AsRawFd;
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_board_s_usb_serial_is_a_terminal_device_too: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-tty-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(dir.join("TtyBoard.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "port": port, "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model OnTty\n  TtyBoard c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend OnTty;\n");
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(&src), Some(&dir), &[], 1.0, true, None, move |t| void(ticks.send(t))).unwrap_or_else(|e| panic!("{e}"));
    let mut log: Vec<String> = vec![];
    let device = loop {
        if let Some(d) = log.iter().find_map(|l| l.strip_prefix("c: USB serial on /tmp/fabelica-TtyBoard too (")?.split(')').next().map(str::to_string)) {
            break d;
        }
        let t = seen.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|e| panic!("no terminal device: {e} {log:?}"));
        log.extend(t.log);
    };
    assert_eq!(std::fs::read_link("/tmp/fabelica-TtyBoard").unwrap().to_string_lossy(), device);
    // (an RFC 2217 client on at the same time, as pyserial opens it)
    let served = format!("c: USB serial on rfc2217://localhost:{port} (REPL: pyserial-miniterm --raw rfc2217://localhost:{port})");
    while !log.contains(&served) {
        log.extend(seen.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|e| panic!("not served: {e} {log:?}")).log);
    }
    let mut sock = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    sock.set_read_timeout(Some(std::time::Duration::from_millis(200))).unwrap();
    sock.write_all(&[255, 251, 44, 255, 253, 44, 255, 251, 0, 255, 253, 0, 255, 251, 3, 255, 253, 3]).unwrap();
    let mut tty = std::fs::OpenOptions::new().read(true).write(true).open(&device).unwrap();
    // (read as far as it has bytes: looked at by poll, a terminal's read would wait)
    let fd = tty.as_raw_fd();
    let mut got: Vec<u8> = vec![];
    let mut until = |tty: &mut std::fs::File, want: &[u8]| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !got.windows(want.len()).any(|w| w == want) {
            assert!(std::time::Instant::now() < end, "{:?} not in {:?}", String::from_utf8_lossy(want), String::from_utf8_lossy(&got));
            let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            // SAFETY: one pollfd of the open device
            if unsafe { libc::poll(&mut p, 1, 200) } == 1 {
                let mut b = [0u8; 512];
                if let Ok(n) = tty.read(&mut b) {
                    got.extend(&b[..n]);
                }
            }
        }
        got.clear();
    };
    tty.write_all(b"\x03\r\nprint(6*7)\r\n").unwrap();
    until(&mut tty, b"42\r\n");
    let mut heard: Vec<u8> = vec![];
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !heard.windows(4).any(|w| w == b"42\r\n") && std::time::Instant::now() < end {
        let mut b = [0u8; 512];
        if let Ok(n) = sock.read(&mut b) {
            heard.extend(&b[..n]);
        }
    }
    assert!(heard.windows(4).any(|w| w == b"42\r\n"), "the RFC 2217 client heard {:?}", String::from_utf8_lossy(&heard));
    drop((tty, sock));
    stop_run(st.id);
    while seen.recv_timeout(std::time::Duration::from_secs(60)).is_ok_and(|t| !t.done) {}
    // (its link gone with its run)
    let gone = std::time::Instant::now();
    while std::fs::symlink_metadata("/tmp/fabelica-TtyBoard").is_ok() && gone.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(std::fs::symlink_metadata("/tmp/fabelica-TtyBoard").is_err(), "the link stays after its run");
    std::fs::remove_dir_all(dir).ok();
}

/// A watchdog the program feeds holds, and one it stops feeding resets the chip after its timeout:
/// the RP2350's counts once a microsecond (the RP2040's twice, erratum E1, which the emulator had for
/// both), and the reset leaves the pins as the chip's reset does, an output's high gone (it stayed
/// high). Needs FABELICA_MPY_FIRMWARE.
#[test]
fn a_watchdog_resets_the_chip_and_its_pins() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_watchdog_resets_the_chip_and_its_pins: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-wdt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("wdt.py"), "from machine import Pin, WDT\nimport time\nled = Pin(4, Pin.OUT, value=1)\nw = WDT(timeout=500)\nt0 = time.ticks_ms()\nwhile time.ticks_diff(time.ticks_ms(), t0) < 1000:\n    w.feed()\n    time.sleep_ms(100)\nw.feed()\nprint('fed last at', time.ticks_ms())\nwhile True:\n    pass\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "wdt.py", "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Wdt\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 2.5, Interval = 1e-3));\nend Wdt;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let fed = log.iter().find_map(|l| l.strip_prefix("c: fed last at ")).and_then(|n| n.trim().parse::<f64>().ok()).unwrap_or_else(|| panic!("{log:?}")) / 1000.0;
    // (high from its start until the reset; the reset half a second after the last feed, not a quarter)
    let (t, v) = trace("Y", id, None).unwrap().unwrap();
    let fell = t.iter().zip(&v).skip_while(|(_, v)| **v < 3.0).find(|(_, v)| **v < 0.1).map(|(t, _)| *t).unwrap_or_else(|| panic!("never fell: {log:?}"));
    assert!((0.45..0.6).contains(&(fell - fed)), "fell at {fell}, fed last at {fed}: {log:?}");
    assert!(log.iter().any(|l| l.starts_with("c: MicroPython v1.29.0")), "no boot after the reset: {log:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A board's chip comes back after its watchdog's reset (machine.reset(), a debugger's reboot): its
/// cores' interrupt controller reset with them (an interrupt left enabled and pending threw its boot
/// into the unhandled-IRQ trap), the always-on timer's tick source said as chosen (its boot waited
/// for the crystal for ever), its USB enumerated anew; the REPL answers on the same port. Needs
/// FABELICA_MPY_FIRMWARE.
#[test]
fn a_board_comes_back_after_its_reset() {
    use std::io::{Read, Write};
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_board_comes_back_after_its_reset: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-reset-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(dir.join("ResetBoard.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "port": port, "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Resets\n  ResetBoard c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend Resets;\n");
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(&src), Some(&dir), &[], 1.0, true, None, move |t| void(ticks.send(t))).unwrap_or_else(|e| panic!("{e}"));
    let mut log: Vec<String> = vec![];
    let served = format!("c: USB serial on rfc2217://localhost:{port} (REPL: pyserial-miniterm --raw rfc2217://localhost:{port})");
    while !log.contains(&served) {
        log.extend(seen.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|e| panic!("not served: {e} {log:?}")).log);
    }
    let mut sock = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    sock.set_read_timeout(Some(std::time::Duration::from_millis(200))).unwrap();
    sock.write_all(&[255, 251, 44, 255, 253, 44, 255, 251, 0, 255, 253, 0, 255, 251, 3, 255, 253, 3]).unwrap();
    let mut got: Vec<u8> = vec![];
    let mut until = |sock: &mut std::net::TcpStream, want: &[u8], secs: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        while !got.windows(want.len()).any(|w| w == want) {
            assert!(std::time::Instant::now() < end, "{:?} not in {:?}", String::from_utf8_lossy(want), String::from_utf8_lossy(&got));
            let mut b = [0u8; 512];
            if let Ok(n) = sock.read(&mut b) {
                got.extend(&b[..n]);
            }
        }
        got.clear();
    };
    sock.write_all(b"\x03\r\nmarker = 7; print(6*7)\r\n").unwrap();
    until(&mut sock, b"42\r\n", 60);
    sock.write_all(b"import machine; machine.reset()\r\n").unwrap();
    // (booted anew: the REPL answers again, asked until it does (what it is sent while it boots is
    // lost, as on a board), its variables gone)
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut heard: Vec<u8> = vec![];
    while !heard.windows(10).any(|w| w == b"back False") {
        assert!(std::time::Instant::now() < end, "no REPL after the reset: {:?}", String::from_utf8_lossy(&heard));
        sock.write_all(b"\r\nprint('back', 'marker' in globals())\r\n").unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < until {
            let mut b = [0u8; 512];
            if let Ok(n) = sock.read(&mut b) {
                heard.extend(&b[..n]);
            }
        }
    }
    drop(sock);
    stop_run(st.id);
    while seen.recv_timeout(std::time::Duration::from_secs(60)).is_ok_and(|t| !t.done) {}
    std::fs::remove_dir_all(dir).ok();
}

/// A firmware of two USB serial ports (a debugger's build of MicroPython: the REPL on the first, the
/// debug channel on the second, GHI's) has both: the first at the block's port, the second at the
/// next, said in the log, an RFC 2217 client taken there. Needs FABELICA_MPY_DEBUG_FIRMWARE (the
/// debugger's RP2350 build).
#[test]
fn a_debuggers_second_usb_serial_is_served_on_the_next_port() {
    use std::io::{Read, Write};
    let Some(fw) = std::env::var_os("FABELICA_MPY_DEBUG_FIRMWARE") else {
        eprintln!("a_debuggers_second_usb_serial_is_served_on_the_next_port: skipped (FABELICA_MPY_DEBUG_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-debugger-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // (two free ports in a row)
    let port = (0..20).map(|_| std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port())
        .find(|p| *p < u16::MAX && std::net::TcpListener::bind(("127.0.0.1", p + 1)).is_ok()).unwrap();
    std::fs::write(dir.join("DebugBoard.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "port": port, "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Debugged\n  DebugBoard c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend Debugged;\n");
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(&src), Some(&dir), &[], 1.0, true, None, move |t| void(ticks.send(t))).unwrap_or_else(|e| panic!("{e}"));
    let mut log: Vec<String> = vec![];
    let debug = format!("c: debug channel (USB CDC 2) on rfc2217://localhost:{}", port + 1);
    // (a real-time run ticks on past its stop time: a deadline, not a hang, if the line never comes)
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !log.contains(&debug) {
        assert!(std::time::Instant::now() < end, "no debug channel: {log:?}");
        log.extend(seen.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|e| panic!("no debug channel: {e} {log:?}")).log);
    }
    // (an RFC 2217 client there: its baud rate answered with code 101, as on the REPL's port)
    let mut sock = std::net::TcpStream::connect(("127.0.0.1", port + 1)).unwrap();
    sock.set_read_timeout(Some(std::time::Duration::from_millis(200))).unwrap();
    sock.write_all(&[255, 251, 44, 255, 250, 44, 1, 0, 1, 194, 0, 255, 240]).unwrap();
    let mut got: Vec<u8> = vec![];
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let answer = [255, 250, 44, 101, 0, 1, 194, 0, 255, 240];
    while !got.windows(answer.len()).any(|w| w == answer) && std::time::Instant::now() < end {
        let mut b = [0u8; 512];
        if let Ok(n) = sock.read(&mut b) {
            got.extend(&b[..n]);
        }
    }
    assert!(got.windows(answer.len()).any(|w| w == answer), "{got:?}");
    drop(sock);
    stop_run(st.id);
    while seen.recv_timeout(std::time::Duration::from_secs(60)).is_ok_and(|t| !t.done) {}
    std::fs::remove_dir_all(dir).ok();
}

/// Two blocks of one board class: the first serves the port its `.mcu.json` names and keeps the
/// flash, the second neither (both had asked for the one, the second refused). Needs
/// FABELICA_MPY_FIRMWARE.
#[test]
fn two_blocks_of_one_board_class_share_no_port() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("two_blocks_of_one_board_class_share_no_port: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-two-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(dir.join("Board.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "port": port, "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Two\n  Board a {pl};\n  Board b {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Fabelica.Interfaces.RealOutput Z {pl};\nequation\n  connect(a.GP4, Y);\n  connect(b.GP4, Z);\n  annotation(experiment(StopTime = 0.3, Interval = 1e-3));\nend Two;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let served = |i: &str| log.iter().find_map(|l| l.strip_prefix(&format!("{i}: USB serial on rfc2217://localhost:"))?.split(' ').next()?.parse::<u16>().ok());
    assert!(served("a") == Some(port) && served("b").is_none() && !log.iter().any(|l| l.contains("not served")), "{log:?}");
    assert!(log.iter().any(|l| l.starts_with("b: another chip of its class holds its flash")), "{log:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A terminal on a running program's USB serial: its Ctrl-C ends the program, and what it types
/// next runs at MicroPython's REPL, out of the raw REPL the program ran in (with a terminal on,
/// its end was not seen, and the terminal stayed in the raw REPL). Needs FABELICA_MPY_FIRMWARE.
#[test]
fn a_terminal_s_ctrl_c_leaves_a_program_for_the_repl() {
    use std::io::{Read, Write};
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_terminal_s_ctrl_c_leaves_a_program_for_the_repl: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-ctrlc-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(dir.join("loop.py"), "import time\nprint('looping')\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "loop.py", "port": port, "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Loop\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend Loop;\n");
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(&src), Some(&dir), &[], 1.0, true, None, move |t| void(ticks.send(t))).unwrap_or_else(|e| panic!("{e}"));
    let mut log: Vec<String> = vec![];
    while !log.iter().any(|l| l == "c: looping") {
        let t = seen.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|e| panic!("not running: {e} {log:?}"));
        log.extend(t.log);
    }
    // (a web page's request to the port: closed, nothing of it to the chip)
    let mut web = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    web.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    web.write_all(b"POST / HTTP/1.1\r\n\r\nprint('from the web')\r\n").unwrap();
    assert!(matches!(web.read(&mut [0u8; 64]), Ok(0) | Err(_)), "a web page's request kept open");
    let mut sock = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    sock.set_read_timeout(Some(std::time::Duration::from_millis(200))).unwrap();
    let mut got: Vec<u8> = vec![];
    let mut until = |sock: &mut std::net::TcpStream, want: &[u8]| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !got.windows(want.len()).any(|w| w == want) {
            assert!(std::time::Instant::now() < end, "{:?} not in {:?}", String::from_utf8_lossy(want), String::from_utf8_lossy(&got));
            let mut b = [0u8; 512];
            if let Ok(n) = sock.read(&mut b) {
                got.extend(&b[..n]);
            }
        }
        got.clear();
    };
    // (as pyserial opens an rfc2217:// port: its options first)
    sock.write_all(&[255, 251, 44, 255, 253, 44, 255, 251, 0, 255, 253, 0, 255, 251, 3, 255, 253, 3]).unwrap();
    sock.write_all(b"\x03").unwrap();
    until(&mut sock, b"KeyboardInterrupt");
    sock.write_all(b"\r\nprint(6*7)\r\n").unwrap();
    until(&mut sock, b"42\r\n");
    drop(sock);
    stop_run(st.id);
    while seen.recv_timeout(std::time::Duration::from_secs(60)).is_ok_and(|t| !t.done) {}
    std::fs::remove_dir_all(dir).ok();
}

/// mpremote's run, cp and exec on a running program's USB serial: its Ctrl-C and Ctrl-A in one
/// write, sent before the program's end is seen, then its soft reset and its code in the raw REPL;
/// no Ctrl-B put before them (it threw mpremote out of the raw REPL). Needs FABELICA_MPY_FIRMWARE.
#[test]
fn mpremote_s_raw_repl_reaches_a_running_program() {
    use std::io::{Read, Write};
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("mpremote_s_raw_repl_reaches_a_running_program: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-rawrepl-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(dir.join("loop.py"), "import time\nprint('looping')\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "loop.py", "port": port, "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Loop\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend Loop;\n");
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(&src), Some(&dir), &[], 1.0, true, None, move |t| void(ticks.send(t))).unwrap_or_else(|e| panic!("{e}"));
    let mut log: Vec<String> = vec![];
    while !log.iter().any(|l| l == "c: looping") {
        let t = seen.recv_timeout(std::time::Duration::from_secs(60)).unwrap_or_else(|e| panic!("not running: {e} {log:?}"));
        log.extend(t.log);
    }
    let mut sock = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    sock.set_read_timeout(Some(std::time::Duration::from_millis(200))).unwrap();
    let mut got: Vec<u8> = vec![];
    let mut until = |sock: &mut std::net::TcpStream, want: &[u8]| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !got.windows(want.len()).any(|w| w == want) {
            assert!(std::time::Instant::now() < end, "{:?} not in {:?}", String::from_utf8_lossy(want), String::from_utf8_lossy(&got));
            let mut b = [0u8; 512];
            if let Ok(n) = sock.read(&mut b) {
                got.extend(&b[..n]);
            }
        }
        got.clear();
    };
    sock.write_all(&[255, 251, 44, 255, 253, 44, 255, 251, 0, 255, 253, 0, 255, 251, 3, 255, 253, 3]).unwrap();
    sock.write_all(b"\r\x03\r\x01").unwrap();
    until(&mut sock, b"raw REPL; CTRL-B to exit\r\n>");
    sock.write_all(b"\x04").unwrap();
    until(&mut sock, b"soft reboot");
    until(&mut sock, b"raw REPL; CTRL-B to exit\r\n>");
    sock.write_all(b"print(6*7)\x04").unwrap();
    until(&mut sock, b"OK42\r\n\x04\x04>");
    drop(sock);
    stop_run(st.id);
    while seen.recv_timeout(std::time::Duration::from_secs(60)).is_ok_and(|t| !t.done) {}
    std::fs::remove_dir_all(dir).ok();
}

/// A compiled module, `.mpy`, beside a program goes onto the chip as it is, byte for byte
/// (fabelica#25). Needs FABELICA_MPY_FIRMWARE.
#[test]
fn an_mpy_file_goes_onto_the_chip() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_mpy_file_goes_onto_the_chip: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-file-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let blob: Vec<u8> = (0..1500u32).map(|k| (k * 7 % 256) as u8).collect();
    std::fs::write(dir.join("blob.mpy"), &blob).unwrap();
    std::fs::write(dir.join("check.py"), "import os\nb = open('blob.mpy', 'rb').read()\nprint('mpy', len(b), sum(b))\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "check.py", "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model M\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 0.5, Interval = 1e-3));\nend M;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let want = format!("c: mpy {} {}", blob.len(), blob.iter().map(|b| u32::from(*b)).sum::<u32>());
    assert!(log.iter().any(|l| *l == want), "{want:?} not in {log:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A pin driven as an output reads its own level (Pin.value() of an output, as the board's pad
/// gives it): the emulator read the outside's level there, 0. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn an_output_pin_reads_its_own_level() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_output_pin_reads_its_own_level: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-out-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("out.py"), "from machine import Pin\nled = Pin(15, Pin.OUT, value=0)\na = led.value()\nled.toggle()\nprint('led', a, led.value())\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "out.py", "out": ["GP15"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Out\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP15, Y);\n  annotation(experiment(StopTime = 0.3, Interval = 1e-3));\nend Out;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().any(|l| l == "c: led 0 1"), "{log:?}");
    assert!((*trace("Y", id, None).unwrap().unwrap().1.last().unwrap() - 3.3).abs() < 1e-9);
    std::fs::remove_dir_all(dir).ok();
}

/// The electrical side of a GPIO (fabelica#25): an output pin's push-pull stage behind its 50 Ohm
/// into 1 kOhm, an input pin's pull resistor up and down; no chip needed.
#[test]
fn gpio_pins_as_circuits_see_them() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Pins\n  Fabelica.Electronics.GPIOOutput out1 {pl};\n  Modelica.Electrical.Analog.Basic.Resistor load(R = 1000) {pl};\n  Fabelica.Electronics.GPIOInput up(Pull = Fabelica.Electronics.PullResistor.Up) {pl};\n  Fabelica.Electronics.GPIOInput down(Pull = Fabelica.Electronics.PullResistor.Down) {pl};\n  Modelica.Electrical.Analog.Basic.Ground gnd {pl};\nequation\n  out1.Pin = 3.3;\n  connect(out1.p, load.p);\n  connect(load.n, gnd.p);\n  connect(out1.n, gnd.p);\n  connect(up.n, gnd.p);\n  connect(down.n, gnd.p);\n  connect(up.p, down.p);\n  annotation(experiment(StopTime = 1e-3, Interval = 1e-4));\nend Pins;\n");
    let (id, _, log) = simulate_in(&load(&src), None).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e} {log:?}")).1.last().unwrap();
    assert!((last("out1.V") - 3.3 * 1000.0 / 1050.0).abs() < 1e-6 && (last("out1.I") - 3.3 / 1050.0 * 1000.0).abs() < 1e-6, "{} {}", last("out1.V"), last("out1.I"));
    // (up and down together, one node: halfway)
    assert!((last("up.Pin") - 1.65).abs() < 1e-3, "{}", last("up.Pin"));
    assert!(!log.iter().any(|l| l.contains("WD001")), "{log:?}");
}

/// The 24-V parts (fabelica#25): a PNP sensor into a type-3 input gives its pin VDD; the input
/// switches on from 11 V and off at 5 V, and is on from the start on L+; a high-side switch's clamp takes a valve's coil to
/// L+ minus 48 V and lets it drop out in 1.0 ms, a freewheeling diode holds it at -0.5 V and
/// the valve 3.0 ms (L/R 2 ms; down to 0.05 A against 24 V or 0.5 V).
#[test]
fn a_24_v_output_s_valve_drops_out_faster_without_a_diode() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model V24\n  Modelica.Electrical.Analog.Sources.ConstantVoltage supply(V = 24) {pl};\n  Modelica.Electrical.Analog.Basic.Ground gnd {pl};\n  Fabelica.Electronics.Sensor3Wire sensor {pl};\n  Fabelica.Electronics.Input24V in1 {pl};\n  Modelica.Electrical.Analog.Sources.SignalVoltage ramp {pl};\n  Fabelica.Electronics.Input24V in2 {pl};\n  Fabelica.Electronics.HighSideSwitch hs1 {pl};\n  Fabelica.Electronics.Solenoid sol1 {pl};\n  Fabelica.Electronics.HighSideSwitch hs2 {pl};\n  Fabelica.Electronics.Solenoid sol2 {pl};\n  Modelica.Electrical.Analog.Semiconductors.Diode d {pl};\n  Fabelica.Electronics.Input24V in3 {pl};\nequation\n  connect(supply.n, gnd.p);\n  connect(in3.p, supply.p);\n  connect(in3.n, gnd.p);\n  sensor.Detected = time > 0.01;\n  connect(sensor.Plus, supply.p);\n  connect(sensor.Minus, gnd.p);\n  connect(sensor.Out, in1.p);\n  connect(in1.n, gnd.p);\n  ramp.v = if time < 0.024 then 1000*time else max(0, 24 - 1000*(time - 0.024));\n  connect(ramp.n, gnd.p);\n  connect(ramp.p, in2.p);\n  connect(in2.n, gnd.p);\n  hs1.Pin = if time > 0.005 and time < 0.045 then 3.3 else 0;\n  hs2.Pin = hs1.Pin;\n  connect(hs1.Plus, supply.p);\n  connect(hs2.Plus, supply.p);\n  connect(hs1.Out, sol1.p);\n  connect(sol1.n, gnd.p);\n  connect(hs2.Out, sol2.p);\n  connect(sol2.n, gnd.p);\n  connect(d.p, gnd.p);\n  connect(d.n, hs2.Out);\n  annotation(experiment(StopTime = 0.055, Interval = 1e-5));\nend V24;\n");
    let (id, _, log) = simulate_in(&load(&src), None).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str, t: f64| {
        let (ts, ys) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e} {log:?}"));
        ys[ts.iter().position(|&x| x >= t - 1e-9).unwrap()]
    };
    assert!(at("in1.Pin", 0.008) == 0.0 && at("in1.Pin", 0.012) == 3.3, "{} {}", at("in1.Pin", 0.008), at("in1.Pin", 0.012));
    // (an input on L+ from the start: on from the start)
    assert!(at("in3.Pin", 0.0) == 3.3 && at("in3.Pin", 0.03) == 3.3, "{}", at("in3.Pin", 0.0));
    // (the ramp: 10.5 V off, 12 V on, 8 V on the way down still on, 3 V off)
    assert!([at("in2.On", 0.0105), at("in2.On", 0.012), at("in2.On", 0.04), at("in2.On", 0.0449)] == [0.0, 1.0, 1.0, 0.0]);
    let lo = |n: &str| {
        let (ts, ys) = trace(n, id, None).unwrap().unwrap();
        ts.iter().zip(ys).filter(|(t, _)| **t > 0.045 && **t < 0.047).map(|(_, y)| y).fold(f64::MAX, f64::min)
    };
    assert!((lo("hs1.Out.v") + 24.2).abs() < 0.3 && (lo("hs2.Out.v") + 0.5).abs() < 0.2, "{} {}", lo("hs1.Out.v"), lo("hs2.Out.v"));
    assert!(at("sol1.Open", 0.0455) == 1.0 && at("sol1.Open", 0.0465) == 0.0, "the clamp's valve drops out at 1.0 ms");
    assert!(at("sol2.Open", 0.0475) == 1.0 && at("sol2.Open", 0.0485) == 0.0, "the diode's valve drops out at 3.0 ms");
}

/// A bouncing push button at an input pin, as electrical parts (fabelica#25): its contact's
/// bounces are edges at GP14 that a hard interrupt counts, 1 + 3 falling edges when pressed and 3
/// more when released, with a model step of 2 us. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn a_bouncing_button_s_edges_reach_an_interrupt() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_bouncing_button_s_edges_reach_an_interrupt: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-bounce-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bounce.py"), "from machine import Pin\nimport time\npin = Pin(14, Pin.IN, Pin.PULL_UP)\nn = 0\ndef edge(p):\n    global n\n    n += 1\npin.irq(trigger=Pin.IRQ_FALLING, handler=edge, hard=True)\ntime.sleep_ms(80)\nprint('pressed', n)\ntime.sleep_ms(100)\nprint('released', n)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "bounce.py", "in": ["GP14"], "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Bounce\n  Py c {pl};\n  Fabelica.Electronics.GPIOInput gp(Pull = Fabelica.Electronics.PullResistor.Up) {pl};\n  Fabelica.Electronics.BouncingSwitch sw(Bounces = 3) {pl};\n  Modelica.Electrical.Analog.Basic.Ground gnd {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  sw.Closed = time > 0.06 and time < 0.16;\n  connect(gp.p, sw.p);\n  connect(sw.n, gnd.p);\n  connect(gp.n, gnd.p);\n  connect(gp.Pin, c.GP14);\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 0.25, Interval = 2e-6));\nend Bounce;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    for l in ["c: pressed 4", "c: released 7"] {
        assert!(log.iter().any(|x| x == l), "{l:?} not in {log:?}");
    }
    std::fs::remove_dir_all(dir).ok();
}

/// The pull resistor a program sets on an input pin is the pin's (fabelica#28): a GPIOInput (its
/// Pull None in the diagram) and a PushButton at MCU input pins take the program's, a released
/// button's pin floats without one and picks up the mains, 50 Hz; a pin nothing in the model is at
/// reads its pull at once, and one with none floats, said in the log; a pin in the model reads its
/// new pull at once too, the next pin's set right after. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn an_input_pin_takes_the_pull_its_program_sets() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_input_pin_takes_the_pull_its_program_sets: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-pull-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("pull.py"), "from machine import Pin\nimport time\ndef reads(p):\n    seen = set()\n    for k in range(40):\n        seen.add(p.value())\n        time.sleep_ms(1)\n    return sorted(seen)\nprint('GP10 up', Pin(10, Pin.IN, Pin.PULL_UP).value())\nprint('GP11 down', Pin(11, Pin.IN, Pin.PULL_DOWN).value())\nprint('GP12 none', reads(Pin(12, Pin.IN)))\nfor pull, name in ((None, 'none'), (Pin.PULL_UP, 'up'), (Pin.PULL_DOWN, 'down')):\n    a = Pin(14, Pin.IN, pull)\n    b = Pin(15, Pin.IN, pull)\n    if pull is not None:\n        print('at once', name, a.value(), b.value())\n    time.sleep_ms(5)\n    print('switch', name, reads(a), 'button', name, reads(b))\nPin(14, Pin.IN)\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "pull.py", "in": ["GP14", "GP15"], "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    // (a switch to ground behind a GPIOInput whose diagram says no pull, open throughout; a button to
    // VDD, released)
    let src = format!("model Pulls\n  Py c {pl};\n  Fabelica.Electronics.GPIOInput gp(Pull = Fabelica.Electronics.PullResistor.None) {pl};\n  Fabelica.Electronics.BouncingSwitch sw(Bounces = 0) {pl};\n  Modelica.Electrical.Analog.Basic.Ground gnd {pl};\n  Fabelica.Electronics.PushButton button(PullUp = false) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  sw.Closed = false;\n  button.Pressed = false;\n  connect(gp.p, sw.p);\n  connect(sw.n, gnd.p);\n  connect(gp.n, gnd.p);\n  connect(gp.Pin, c.GP14);\n  connect(button.Pin, c.GP15);\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 0.6, Interval = 1e-3));\nend Pulls;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    for l in ["c: GP10 up 1", "c: GP11 down 0", "c: GP12 none [0, 1]", "c: switch none [0, 1] button none [0, 1]", "c: switch up [1] button up [1]", "c: switch down [0] button down [0]", "c: at once up 1 1", "c: at once down 0 0"] {
        assert!(log.iter().any(|x| x == l), "{l:?} not in {log:?}");
    }
    assert!(log.iter().any(|x| x.starts_with("c: GP12 floats: an input with no pull resistor")), "{log:?}");
    // (its pull taken off again at the end: floating, the pin swings with the mains between its clamp diodes)
    let (t, v) = trace("gp.Pin", id, None).unwrap().unwrap();
    let (lo, hi) = v.iter().zip(&t).filter(|(_, t)| **t > 0.45).fold((f64::MAX, f64::MIN), |(a, b), (v, _)| (a.min(*v), b.max(*v)));
    assert!((-0.31..-0.2).contains(&lo) && (3.5..3.61).contains(&hi), "{lo} {hi}");
    std::fs::remove_dir_all(dir).ok();
}

/// An RP2350 A2's erratum E9 (fabelica#28): with the block's stepping A2, an input pin with its
/// pull-down stays at about 2.2 V once its button to 3.3 V was pressed, and reads 1; an outside
/// pull-down of 8.2 kOhm takes it below the chip's threshold; a pin nothing is at stays high after its
/// pull-up. On an A4 none of it. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn an_a2_s_pin_is_held_by_its_leakage() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_a2_s_pin_is_held_by_its_leakage: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-e9-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("e9.py"), "from machine import Pin\nimport time\na = Pin(14, Pin.IN, Pin.PULL_DOWN)\nb = Pin(15, Pin.IN, Pin.PULL_DOWN)\nc = Pin(10, Pin.IN, Pin.PULL_UP)\ntime.sleep_ms(5)\nc.init(Pin.IN, Pin.PULL_DOWN)\nprint('GP10', c.value())\ntime.sleep_ms(300)\nprint('GP14', a.value(), 'GP15', b.value())\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    // (two buttons from 3.3 V, pressed from 0.1 to 0.15 s; GP15's with 8.2 kOhm to ground beside the pin's pull-down)
    let src = format!("model E9\n  Py c {pl};\n  Modelica.Electrical.Analog.Sources.ConstantVoltage vdd(V = 3.3) {pl};\n  Modelica.Electrical.Analog.Basic.Ground gnd {pl};\n  Fabelica.Electronics.BouncingSwitch sw14(Bounces = 0) {pl};\n  Fabelica.Electronics.BouncingSwitch sw15(Bounces = 0) {pl};\n  Fabelica.Electronics.GPIOInput gp14 {pl};\n  Fabelica.Electronics.GPIOInput gp15 {pl};\n  Modelica.Electrical.Analog.Basic.Resistor r(R = 8.2e3) {pl};\nequation\n  sw14.Closed = time > 0.1 and time < 0.15;\n  sw15.Closed = time > 0.1 and time < 0.15;\n  connect(vdd.n, gnd.p);\n  connect(vdd.p, sw14.p);\n  connect(vdd.p, sw15.p);\n  connect(sw14.n, gp14.p);\n  connect(sw15.n, gp15.p);\n  connect(gp14.n, gnd.p);\n  connect(gp15.n, gnd.p);\n  connect(r.p, gp15.p);\n  connect(r.n, gnd.p);\n  connect(gp14.Pin, c.GP14);\n  connect(gp15.Pin, c.GP15);\n  annotation(experiment(StopTime = 0.5, Interval = 1e-3));\nend E9;\n");
    for (stepping, lines, held) in [("A2", ["c: GP10 1", "c: GP14 1 GP15 0"], true), ("A4", ["c: GP10 0", "c: GP14 0 GP15 0"], false)] {
        std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "stepping": stepping, "program": "e9.py", "in": ["GP14", "GP15"]}).to_string()).unwrap();
        let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
        for l in lines {
            assert!(log.iter().any(|x| x == l), "{stepping}: {l:?} not in {log:?}");
        }
        // (held at 2.16 V against the pin's own 50 kOhm, as on a board; at 0.85 V with 8.2 kOhm beside it)
        let last = |n: &str| *trace(n, id, None).unwrap().unwrap().1.last().unwrap();
        let (v14, v15) = (last("gp14.Pin"), last("gp15.Pin"));
        assert!(if held { (2.1..2.2).contains(&v14) && (0.8..0.9).contains(&v15) } else { v14.abs() < 1e-3 && v15.abs() < 1e-3 }, "{stepping}: {v14} {v15}");
    }
    std::fs::remove_dir_all(dir).ok();
}

/// A pin the program drives drives its circuit through its GPIOPin (fabelica#28): low into 1 kOhm
/// to 3.3 V behind the output resistance of its drive strength (2 mA: 100 Ohm, 12 mA: 17 Ohm), an
/// open drain's 1 not at all, high into 1 kOhm to ground; as an input again, not. What the chip reads
/// there is the node's voltage at the model's next step (5 ms on). Needs FABELICA_MPY_FIRMWARE.
#[test]
fn a_pin_the_program_drives_drives_its_circuit() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_pin_the_program_drives_drives_its_circuit: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-drive-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // (each change at a time of the chip's, which is the model's; the drive strength in the pads
    // register, MicroPython for the RP2350 having no Pin.DRIVE_n)
    std::fs::write(dir.join("drive.py"), "from machine import Pin, mem32\nimport time\ndef at(ms):\n    while time.ticks_ms() < ms:\n        pass\ndef drive(n, d):\n    a = 0x40038004 + 4 * n\n    mem32[a] = (mem32[a] & ~0x30) | (d << 4)\na = Pin(14, Pin.IN)\nb = Pin(15, Pin.IN)\nat(100)\na.init(Pin.OUT, value=0)\nb.init(Pin.OUT, value=1)\ndrive(14, 0)\ndrive(15, 0)\nat(200)\ndrive(14, 3)\ndrive(15, 3)\nat(300)\na.init(Pin.OPEN_DRAIN, value=1)\nb.init(Pin.IN)\ntime.sleep_ms(5)\nprint('open drain reads', a.value())\nat(400)\na.value(0)\ntime.sleep_ms(5)\nprint('open drain 0 reads', a.value())\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "drive.py", "in": ["GP14", "GP15"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Drive\n  Py c {pl};\n  Modelica.Electrical.Analog.Sources.ConstantVoltage vdd(V = 3.3) {pl};\n  Modelica.Electrical.Analog.Basic.Ground gnd {pl};\n  Fabelica.Electronics.GPIOPin gp14 {pl};\n  Fabelica.Electronics.GPIOPin gp15 {pl};\n  Modelica.Electrical.Analog.Basic.Resistor up(R = 1e3) {pl};\n  Modelica.Electrical.Analog.Basic.Resistor load(R = 1e3) {pl};\nequation\n  connect(vdd.n, gnd.p);\n  connect(vdd.p, up.p);\n  connect(up.n, gp14.p);\n  connect(gp15.p, load.p);\n  connect(load.n, gnd.p);\n  connect(gp14.n, gnd.p);\n  connect(gp15.n, gnd.p);\n  connect(gp14.Pin, c.GP14);\n  connect(gp15.Pin, c.GP15);\n  annotation(experiment(StopTime = 0.5, Interval = 1e-3));\nend Drive;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    for l in ["c: open drain reads 1", "c: open drain 0 reads 0"] {
        assert!(log.iter().any(|x| x == l), "{l:?} not in {log:?}");
    }
    let at = |n: &str, x: f64| {
        let (t, v) = trace(n, id, None).unwrap().unwrap();
        v[t.iter().position(|t| *t >= x - 1e-9).unwrap()]
    };
    let near = |got: f64, want: f64| (got - want).abs() < 0.02;
    // (GP14: 3.3 V through the pull-up, then 3.3 V x 100/1100, x 16.7/1016.7, an open drain's 1, its 0)
    let gp14 = [0.05, 0.15, 0.25, 0.35, 0.45].map(|x| at("gp14.Pin", x));
    assert!(near(gp14[0], 3.3) && near(gp14[1], 0.3) && near(gp14[2], 0.0541) && near(gp14[3], 3.3) && gp14[4] < 0.3, "{gp14:?}");
    // (GP15: nothing, then 3.3 V x 1000/1100 and x 1000/1016.7 into the load, then an input again)
    let gp15 = [0.05, 0.15, 0.25, 0.35].map(|x| at("gp15.Pin", x));
    assert!(near(gp15[0], 0.0) && near(gp15[1], 3.0) && near(gp15[2], 3.246) && near(gp15[3], 0.0), "{gp15:?}");
    assert!((at("gp15.I", 0.15) - 3.0).abs() < 0.05, "{}", at("gp15.I", 0.15));
    std::fs::remove_dir_all(dir).ok();
}

/// A command line's inputs (`--mo-run … --set NAME=EXPR`, fabelica#25): an input of the diagram's
/// given by an expression of time, comparisons joined by and, or and not; a name that is no input
/// of it, and an expression that is none, said before the run.
#[test]
fn a_command_line_gives_an_input_by_an_expression_of_time() {
    let at = super::run::at_time;
    assert_eq!([at("time > 1 and time < 2", 1.5), at("time > 1 and time < 2", 2.5), at("not (time > 1) or false", 0.5), at("true", 0.0), at("20 + 40*time", 0.5)], [Ok(1.0), Ok(0.0), Ok(1.0), Ok(1.0), Ok(40.0)]);
    assert!(at("time >", 0.0).is_err() && at("time 2", 0.0).is_err());
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Given\n  Fabelica.Interfaces.BooleanInput On {pl};\n  Fabelica.Interfaces.RealInput U {pl};\n  Modelica.Blocks.Continuous.Integrator i {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  i.u = if On then U else 0;\n  connect(i.y, Y);\n  annotation(experiment(StopTime = 3, Interval = 1e-3));\nend Given;\n");
    let given = |g: &[(&str, &str)]| super::run::Given { inputs: g.iter().map(|(n, e)| (n.to_string(), e.to_string())).collect(), ..Default::default() };
    let (id, _, _, stopped) = run_to_end_given(&load(&src), None, &[], &given(&[("On", "time > 1 and time < 2"), ("U", "2")])).unwrap_or_else(|e| panic!("{e}"));
    let y = *trace("Y", id, None).unwrap().unwrap().1.last().unwrap();
    assert!(stopped.is_none() && (y - 2.0).abs() < 0.01, "{y} {stopped:?}");
    let e = run_to_end_given(&load(&src), None, &[], &given(&[("Off", "1")])).err().unwrap_or_default();
    assert_eq!(e, "--set Off: no input of the diagram's (its inputs: On, U)");
    let e = run_to_end_given(&load(&src), None, &[], &given(&[("On", "time >")])).err().unwrap_or_default();
    assert!(e.starts_with("--set On=time >: "), "{e}");
    // (an input the model's text declares without a placement, as a model written as text has it, fabelica#29)
    let text = "model Bare\n  Fabelica.Interfaces.RealInput W \"set point\";\n  input Real k;\n  Modelica.Blocks.Continuous.Integrator i;\n  Fabelica.Interfaces.RealOutput Y;\nequation\n  i.u = W * k;\n  connect(i.y, Y);\n  for j in 1:2 loop\n  end for;\n  annotation(experiment(StopTime = 2, Interval = 1e-3));\nend Bare;\n";
    let (id, _, _, stopped) = run_to_end_given(&load(text), None, &[], &given(&[("W", "3 * (time < 1)"), ("k", "2")])).unwrap_or_else(|e| panic!("{e}"));
    let y = *trace("Y", id, None).unwrap().unwrap().1.last().unwrap();
    assert!(stopped.is_none() && (y - 6.0).abs() < 0.01, "{y} {stopped:?}");
    assert_eq!(super::run::text_inputs(text), ["W", "k"]);
}

/// A run's solver counts (fabelica#29): on a stiff model the explicit solver takes many steps,
/// some thrown away, and no Jacobian; BDF few steps and Jacobians; said in the log, kept by the
/// run's id.
#[test]
fn a_run_says_what_its_solver_did() {
    let m = |solver: &str| format!("model Stiff2\n  Real x(start = 1, fixed = true);\n  Real y(start = 0, fixed = true);\nequation\n  der(x) = -1e4*(x - cos(time));\n  der(y) = x - y;\n  annotation(experiment(StopTime = 2, Interval = 0.01, __fabelica_solver = \"{solver}\"));\nend Stiff2;\n");
    let run = |solver: &str| {
        let (id, _, log, stopped) = run_to_end_given(&load(&m(solver)), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none() && log.iter().any(|l| l.starts_with("solver: ")), "{stopped:?} {log:?}");
        run_stats(id).unwrap()
    };
    let (rk, bdf) = (run("rk"), run("bdf"));
    assert!(rk.steps > 10 * bdf.steps && rk.rejected > 0 && rk.jacobians == 0 && bdf.jacobians > 0, "{rk:?} {bdf:?}");
    assert!(rk.min_step.is_some_and(|h| h > 0.0 && h < 1e-3), "{rk:?}");
}

/// Euler's methods with a fixed step (fabelica#29): on der(x) = -100 x, x(1 - 100 h)^n explicit,
/// growing past h = 0.02; x/(1 + 100 h)^n implicit; `__fabelica_step` a step apart from the Interval.
#[test]
fn euler_steps_by_its_fixed_step() {
    let m = |solver: &str, h: f64, step: &str| format!("model Stiff\n  Real x(start = 1, fixed = true);\nequation\n  der(x) = -100*x;\n  annotation(experiment(StopTime = 0.09, Interval = {h}, __fabelica_solver = \"{solver}\"{step}));\nend Stiff;\n");
    let end = |src: String| {
        let (id, _, _, stopped) = run_to_end_given(&load(&src), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        *trace("x", id, None).unwrap().unwrap().1.last().unwrap()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9 * b.abs().max(1.0);
    assert!(near(end(m("euler", 0.03, "")), -8.0));
    assert!(near(end(m("implicit-euler", 0.03, "")), 1.0 / 64.0));
    assert!(near(end(m("euler", 0.03, ", __fabelica_step = 0.005")), 0.5f64.powi(18)));
    assert_eq!(solver_of(&m("implicit-euler", 0.03, "")), "implicit-euler");
}

/// A command line's times and inputs between the steps (fabelica#31): `--set` is an equation of
/// the model's (its switch an event, a tick sees it whatever the Interval; functions of time), an
/// inherited input set by the run; the times asked are steps of the run's own.
#[test]
fn a_command_line_s_times_and_inputs_hold_between_steps() {
    use super::run::{Given, at_time, expr_to_modelica, given_in_text};
    assert_eq!(at_time("0.5*sin(time) + max(time, 2)", 1.0), Ok(0.5 * 1f64.sin() + 2.0));
    assert!(at_time("sin(time, 1)", 0.0).is_err());
    assert_eq!(expr_to_modelica("10*(time > 2.05)", false).unwrap(), "10 * (if (time > 2.05) then 1 else 0)");
    assert_eq!(expr_to_modelica("time > 1 and time < 2", true).unwrap(), "time > 1 and time < 2");
    assert_eq!(expr_to_modelica("1", true).unwrap(), "(1 <> 0)");
    assert!(expr_to_modelica("x + 1", false).is_err());
    assert_eq!(super::run::switch_times("10*(time > 2.05) + (1 <= time) * (time >= 3)"), [2.05, 1.0, 3.0]);
    // (a declaration as a connector and as `input`, the equations before the class's annotation,
    // not before a connect's)
    let text = "model M\n  Fabelica.Interfaces.RealInput W annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  input Boolean b;\n  Real y;\nequation\n  y = if b then W else 0;\n  annotation(experiment(StopTime = 1));\nend M;\n";
    let (out, written) = given_in_text(text, "M", &[("W".into(), "2*time".into()), ("b".into(), "time > 0.5".into()), ("nope".into(), "1".into())]).unwrap();
    assert_eq!(written, ["W", "b"]);
    assert!(out.contains("Modelica.Blocks.Interfaces.RealOutput W annotation") && out.contains("  Boolean b;") && out.contains("  W = 2 * time;\n  b = time > 0.5;\n  annotation(experiment"), "{out}");
    let conn = "model N\n  Fabelica.Interfaces.RealInput W;\n  Fabelica.Interfaces.RealOutput Y;\nequation\n  connect(W, Y) annotation(Line(points = {{0, 0}, {1, 1}}));\nend N;\n";
    let (out, _) = given_in_text(conn, "N", &[("W".into(), "1".into())]).unwrap();
    assert!(out.contains("annotation(Line(points = {{0, 0}, {1, 1}}));\nequation\n") && out.ends_with("  W = 1;\n  end N;\n"), "{out}");
    // (a sampled PI: the set point's step at 2.05 s seen first at the tick of 2.1 s, whatever the Interval)
    let pi = |iv: f64| format!("block P\n  Fabelica.Interfaces.RealInput W;\n  Fabelica.Interfaces.RealOutput U;\n  discrete Real I(start = 0, fixed = true);\n  discrete Real e(start = 0, fixed = true);\nequation\n  when sample(0, 0.1) then\n    e = W;\n    I = pre(I) + 0.005*e;\n  end when;\n  U = 0.1*e + I;\n  annotation(experiment(StopTime = 3, Interval = {iv}));\nend P;\n");
    let given = |times: Vec<f64>| Given { inputs: vec![("W".into(), "10*(time > 2.05)".into())], times, ..Default::default() };
    let at = |src: String, g: Given, t: f64| {
        let (id, _, _, stopped) = run_to_end_given(&load(&src), None, &[], &g).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        let (x, y) = trace("U", id, None).unwrap().unwrap();
        let k = x.iter().position(|s| (s - t).abs() < 1e-9).unwrap_or_else(|| panic!("no sample at {t}: {x:?}"));
        y[k]
    };
    for iv in [0.01, 0.1, 0.2] {
        assert!((at(pi(iv), given(vec![]), 2.2) - 1.1).abs() < 1e-9, "Interval {iv}");
    }
    // (a time asked between the steps: a step of its own, the solver's value there)
    let tank = |iv: f64| format!("model T\n  Real h(start = 1, fixed = true);\n  Fabelica.Interfaces.RealOutput H;\nequation\n  der(h) = -0.5*h;\n  H = h;\n  annotation(experiment(StopTime = 5, Interval = {iv}));\nend T;\n");
    let h = |src: String, times: Vec<f64>, t: f64| {
        let (id, _, _, _) = run_to_end_given(&load(&src), None, &[], &Given { times, ..Default::default() }).unwrap();
        let (x, y) = trace("H", id, None).unwrap().unwrap();
        y[x.iter().position(|s| (s - t).abs() < 1e-9).unwrap()]
    };
    assert!((h(tank(1.0), vec![2.4], 2.4) - (-1.2f64).exp()).abs() < 1e-5);
    // (an inherited input: set by the run, a function of time)
    let dir = std::env::temp_dir().join(format!("fabelica-inherited-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Base.mo"), "partial model Base\n  Fabelica.Interfaces.RealInput Q;\n  Real h(start = 0, fixed = true);\nequation\n  der(h) = Q;\nend Base;\n").unwrap();
    let child = "model Child\n  extends Base;\n  annotation(experiment(StopTime = 1, Interval = 0.001));\nend Child;\n";
    let (id, _, _, stopped) = run_to_end_given(&load(child), Some(&dir), &[], &Given { inputs: vec![("Q".into(), "2".into())], ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    let y = *trace("h", id, None).unwrap().unwrap().1.last().unwrap();
    assert!(stopped.is_none() && (y - 2.0).abs() < 1e-6, "{y}");
    std::fs::remove_dir_all(&dir).ok();
}

/// A coupled derivative block whatever the order of its states (fabelica#31, point 5; rumoca's
/// fork ddf30a1c2): an overhead crane after Lagrange, der(v) and der(w) in both equations of
/// motion, declared `x, v, phi, w` (refused before) and `x, phi, v, w`, alike.
#[test]
fn a_crane_runs_whatever_order_its_states_are_declared_in() {
    let crane = |order: &str| {
        let decl: String = order.split(' ').map(|n| format!("  Real {n}(start = {}, fixed = true);\n", if n == "phi" { "0.1" } else { "0" })).collect();
        let src = format!("model Kran\n  parameter Real mK = 1000, mL = 2000, l = 5, d = 500, g = 9.81;\n{decl}equation\n  der(x) = v;\n  der(phi) = w;\n  (mK + mL)*der(v) + mL*l*(cos(phi)*der(w) - sin(phi)*w^2) = -d*v;\n  l*der(w) + cos(phi)*der(v) + g*sin(phi) = 0;\n  annotation(experiment(StopTime = 1, Interval = 0.01));\nend Kran;\n");
        let (id, _, _, stopped) = run_to_end_given(&load(&src), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{order}: {e}"));
        assert!(stopped.is_none(), "{order}: {stopped:?}");
        *trace("phi", id, None).unwrap().unwrap().1.last().unwrap()
    };
    let (a, b) = (crane("x v phi w"), crane("x phi v w"));
    assert!((a + 0.05997).abs() < 1e-4 && (a - b).abs() < 1e-9, "{a} {b}");
}

/// Material flow (fabelica#29, Rapier beside the model): WorkpieceLine's source lets a cube go every
/// 2 s onto a belt at 200 mm/s; its barrier at 1 m blocks 4.41 s after each for 0.27 s (to the
/// output's 0.05 s), the bin takes the first at 7.26 s; 15 let go and 12 taken in 30 s. A preview
/// runs none: the counts stay 0.
#[test]
fn workpieces_ride_a_belt_past_a_barrier_into_a_bin() {
    let text = EXAMPLES.iter().find(|e| e.0 == "WorkpieceLine").unwrap().1;
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none() && log.iter().any(|l| l.starts_with("material flow: Rapier, 1 belt, 1 source")), "{stopped:?} {log:?}");
    let series = |n: &str| trace(n, id, None).unwrap().unwrap();
    let (t, blocked) = series("Blocked");
    let on: Vec<f64> = (1..t.len()).filter(|&k| blocked[k] > 0.5 && blocked[k - 1] < 0.5).map(|k| t[k]).collect();
    let off: Vec<f64> = (1..t.len()).filter(|&k| blocked[k] < 0.5 && blocked[k - 1] > 0.5).map(|k| t[k]).collect();
    assert!(on.len() == 13 && (on[0] - 4.43).abs() < 0.05 && (on[1] - on[0] - 2.0).abs() < 0.02 && (off[0] - on[0] - 0.27).abs() < 0.03, "{on:?} {off:?}");
    // (the 3D view's workpieces: at 1 s one cube on the belt, 0.2 m on from where it fell, on its top)
    let w = super::workpieces(id, Some(1.0));
    assert!(w.len() == 1 && (w[0].1[0] - 0.29).abs() < 0.02 && (w[0].1[2] - 0.325).abs() < 0.003 && (w[0].3 - 0.05).abs() < 1e-6, "{w:?}");
    assert!(super::workpieces(id, None).len() == 3 && super::workpieces(id + 1_000_000, None).is_empty());
    let (tc, collected) = series("Collected");
    let first = tc[collected.iter().position(|c| *c > 0.5).unwrap()];
    assert!((first - 7.3).abs() < 0.05 && *collected.last().unwrap() == 12.0 && *series("Released").1.last().unwrap() == 15.0, "{first} {:?}", collected.last());
    // (its statistics: 12 in the bin after 7.26 s each, 1440 an hour over 30 s, the barrier
    // covered 0.27 s of every 2 s from 4.4 s on)
    let f = super::flow_stats(id).unwrap();
    let near = |p: &str, want: f64, tol: f64| (f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN) - want).abs() < tol;
    assert!(near("/taken", 12.0, 0.1) && near("/let_go", 15.0, 0.1) && near("/lead_time/mean", 7.26, 0.02) && near("/throughput_per_hour", 1440.0, 1.0)
        && near("/work_in_progress", 3.3, 0.1) && near("/sources/source/blocked", 0.0, 1e-9) && near("/barriers/barrier/occupied", 0.12, 0.01), "{f}");
    // (a warm-up of 5 s: every count of the statistics from then on, the 12 let go from 6 s on, the
    // 12 the bin took from 7.3 s on, all of their lead times)
    let g = super::run::Given { warmup: 5.0, ..Default::default() };
    let (wid, ..) = run_to_end_given(&load(text), None, &[], &g).unwrap_or_else(|e| panic!("{e}"));
    let w5 = super::flow_stats(wid).unwrap();
    assert!(w5["let_go"] == 12 && w5["taken"] == 12 && w5["sinks"]["bin"]["taken"] == 12 && w5["fell_off"] == 0 && w5["from"] == 5.0, "{w5}");
    // (the belt stopped: the first cube stays under the source, which holds the next ones back)
    let stopped_belt = text.replace("BooleanConstant run(k = true)", "BooleanConstant run(k = false)");
    let (sid, _, _, stopped) = run_to_end_given(&load(&stopped_belt), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let released = trace("Released", sid, None).unwrap().unwrap().1;
    assert!(stopped.is_none() && *released.last().unwrap() == 1.0, "{:?}", released.last());
    // (Period 0 and Release true from the start: a rising edge at the start, as Modelica's edge())
    let held = text.replace("Period = 2)", "Period = 0, Release = true)");
    let (hid, ..) = run_to_end_given(&load(&held), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let released = trace("Released", hid, None).unwrap().unwrap().1;
    assert!(*released.last().unwrap() == 1.0, "{:?}", released.last());
    // (a barrier in an array: taken by its path, `barrier[1]`, nothing left out)
    let arr = text.replace("LightBarrier barrier(Width = 250)", "LightBarrier barrier[1](each Width = 250)").replace("barrier.", "barrier[1].").replace("StopTime = 30", "StopTime = 1");
    let (aid, _, alog, _) = run_to_end_given(&load(&arr), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(!alog.iter().any(|l| l.contains("left out")) && super::flow_stats(aid).unwrap()["barriers"].get("barrier[1]").is_some(), "{alog:?}");
    // (an Interval of 0.1 s: blocked over each step the cube was in the beam at all, the one it
    // leaves in too, 4.43 s to 4.70 s: the steps ending at 4.5, 4.6 and 4.7 s)
    let coarse = text.replace("StopTime = 30, Interval = 0.01", "StopTime = 6, Interval = 0.1");
    let (cid, ..) = run_to_end_given(&load(&coarse), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let (ct, cb) = trace("Blocked", cid, None).unwrap().unwrap();
    let steps: Vec<f64> = ct.iter().zip(&cb).filter(|(t, b)| **t > 4.0 && **t < 5.0 && **b > 0.5).map(|(t, _)| *t).collect();
    assert!(steps.len() == 3, "{steps:?}");
    // (a warm-up past the run's end: said, its statistics none)
    let g = super::run::Given { warmup: 10.0, ..Default::default() };
    let (_, _, wlog, _) = run_to_end_given(&load(&coarse), None, &[], &g).unwrap_or_else(|e| panic!("{e}"));
    assert!(wlog.iter().any(|l| l.starts_with("material flow: the run ended before its warm-up did")), "{wlog:?}");
    let (pid, ..) = doc_preview(&load(text), 7_000_002, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    assert!(trace("Released", pid, None).unwrap().unwrap().1.iter().all(|v| *v == 0.0));
    end_preview(7_000_002);
}

/// Random arrivals (fabelica#29, stage 3): the same seed the same run, another seed another; a
/// warm-up left out of the statistics; replications' summary with its confidence interval.
#[test]
fn random_arrivals_follow_their_seed() {
    let text = EXAMPLES.iter().find(|e| e.0 == "WorkpieceLine").unwrap().1.replace("Period = 2)", "Period = 2, Arrivals = Fabelica.Handling.Distribution.Exponential)");
    let run = |seed: u64, warmup: f64| {
        let g = super::run::Given { seed: Some(seed), warmup, ..Default::default() };
        let (id, _, _, stopped) = run_to_end_given(&load(&text), None, &[], &g).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        super::flow_stats(id).unwrap()
    };
    let (a, b, c) = (run(1, 0.0), run(1, 0.0), run(2, 5.0));
    assert!(a == b && a["let_go"] != c["let_go"] && c["from"] == 5.0 && (c["span"].as_f64().unwrap() - 25.0).abs() < 0.01, "{a} {c}");
    let sum = super::replications_summary(&[a.clone(), b, c.clone()]);
    let taken = [a["taken"].as_f64().unwrap(), c["taken"].as_f64().unwrap()];
    // (two equal and one other: mean, sd, t(2) = 4.303 times sd / sqrt 3)
    let mean = (2.0 * taken[0] + taken[1]) / 3.0;
    let sd = ((2.0 * (taken[0] - mean).powi(2) + (taken[1] - mean).powi(2)) / 2.0).sqrt();
    let t = &sum["taken"];
    assert!(t["n"] == 3 && (t["mean"].as_f64().unwrap() - mean).abs() < 1e-9 && (t["ci95"].as_f64().unwrap() - 4.303 * sd / 3f64.sqrt()).abs() < 1e-9, "{sum}");
    assert!(sum["sources.source.blocked"]["n"] == 3 && super::replications_summary(&[a])["taken"]["ci95"].is_null());
    // (a number the first run has not, a lead time of none that reached a sink: the others' summed up)
    let some = super::replications_summary(&[serde_json::json!({ "m": null }), serde_json::json!({ "m": 2.0 }), serde_json::json!({ "m": 4.0 })]);
    assert!(some["m"]["n"] == 2 && some["m"]["mean"] == 3.0, "{some}");
    // (32 runs: Student's t of 31 degrees of freedom, 2.0395, past the table; not the normal's 1.96)
    let many: Vec<serde_json::Value> = (0..32).map(|k| serde_json::json!({ "m": (k % 2) as f64 })).collect();
    let m = &super::replications_summary(&many)["m"];
    assert!((m["ci95"].as_f64().unwrap() / (m["sd"].as_f64().unwrap() / 32f64.sqrt()) - 2.0395).abs() < 1e-3, "{m}");
}

/// A line with a station and a pusher (fabelica#29, stage 4): the station holds each workpiece
/// for its time and lets it go, those behind it wait; the barrier tells the kinds apart and the
/// model's cylinder pushes kind 2 off the belt into the side bin; a slow station behind it holds
/// up what it lets go (blocked); failures take their share of the time (down).
#[test]
fn a_station_processes_and_a_cylinder_sorts() {
    let text = EXAMPLES.iter().find(|e| e.0 == "SortingLine").unwrap().1;
    // (its files beside it, its chute's STL, as the app writes them where it opens the example)
    let dir = std::env::temp_dir().join(format!("fabelica-sorting-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (_, file, body) in EXAMPLE_FILES.iter().filter(|(e, ..)| *e == "SortingLine") {
        std::fs::write(dir.join(file), body).unwrap();
    }
    let run = |text: &str, seed: u64| {
        let g = super::run::Given { seed: Some(seed), ..Default::default() };
        let (id, _, log, stopped) = run_to_end_given(&load(text), Some(&dir), &[], &g).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        (id, log, super::flow_stats(id).unwrap())
    };
    let n = |f: &serde_json::Value, p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    let (id, log, f) = run(text, 1);
    assert!(log.iter().any(|l| l.starts_with("material flow: Rapier, 1 belt, 1 source, 1 station, 1 cylinder, 1 machine part")) && log.iter().any(|l| l.starts_with("material flow, station station: ")), "{log:?}");
    // (every kind 2 sorted out, none of kind 1)
    assert!(n(&f, "/sinks/sideBin/taken") >= 3.0 && n(&f, "/sinks/sideBin/kind2") == n(&f, "/sinks/sideBin/taken") && n(&f, "/sinks/endBin/kind2") == 0.0 && n(&f, "/sinks/endBin/taken") >= 6.0, "{f}");
    // (busy 1.5 to 2.5 s for each it finished, never blocked, starved the rest)
    let (busy, done) = (n(&f, "/stations/station/busy") * 60.0, n(&f, "/stations/station/finished"));
    assert!(busy > 1.5 * done && busy < 2.5 * (done + 1.0) && n(&f, "/stations/station/blocked") == 0.0 && (n(&f, "/stations/station/busy") + n(&f, "/stations/station/starved") - 1.0).abs() < 1e-6, "{f}");
    let kinds = trace("barrier.Kind", id, None).unwrap().unwrap().1;
    assert!([0.0, 1.0, 2.0].iter().all(|k| kinds.contains(k)), "{:?}", kinds.iter().fold(0.0f64, |a, b| a.max(*b)));
    // (a slow station 150 mm behind it: what it lets go is held up)
    let jam = text.replace("  Fabelica.Handling.LightBarrier barrier", "  Fabelica.Handling.Station slow(ProcessTime = 8) annotation(Placement(transformation(origin = {-30, 0}, extent = {{-12, -12}, {12, 12}})));\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSlow(r = {0.75, 0, 0.3}, animation = false) annotation(Placement(transformation(origin = {-30, 10}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Handling.LightBarrier barrier")
        .replace("  connect(run.y, belt.Run);", "  connect(world.frame_b, toSlow.frame_a);\n  connect(toSlow.frame_b, slow.frame_a);\n  connect(run.y, belt.Run);");
    let (_, _, j) = run(&jam, 1);
    assert!(n(&j, "/stations/station/blocked") > 0.2 && n(&j, "/stations/slow/busy") > 0.6, "{j}");
    // (a barrier at the station's place: blocked while it holds its workpiece, kinematic there)
    let at = text.replace("toBarrier(r = {1.3, 0, 0.31}", "toBarrier(r = {0.6, 0, 0.325}");
    let (aid, ..) = run(&at, 1);
    let (busy, blocked) = (trace("station.Busy", aid, None).unwrap().unwrap().1, trace("barrier.Blocked", aid, None).unwrap().unwrap().1);
    assert!(busy.iter().zip(&blocked).all(|(b, x)| *b < 0.5 || *x > 0.5) && busy.iter().any(|b| *b > 0.5));
    // (the cylinder lowered into the belt: said at the start; its housing across the belt at the
    // cubes' height: they stop there, a fixed obstacle, none reaches a bin)
    let (_, low, _) = run(&text.replace("toPusher(r = {1.4, 0.37, 0.375}", "toPusher(r = {1.4, 0.2, 0.3}"), 1);
    assert!(low.iter().any(|l| l.starts_with("material flow: pusher's housing reaches into belt")), "{low:?}");
    let (_, log_in, f_in) = run(&text.replace("toPusher(r = {1.4, 0.37, 0.375}", "toPusher(r = {1.4, 0.2, 0.33}"), 1);
    assert!(n(&f_in, "/sinks/endBin/taken") == 0.0 && n(&f_in, "/sinks/sideBin/taken") == 0.0 && !log_in.iter().any(|l| l.contains("reaches into")), "{f_in}");
    // (the station's tool 30 mm above the belt: the 50 mm cubes hit it, none reaches a bin)
    let (_, _, low_tool) = run(&text.replace("Spread = 0.5, Width = 200)", "Spread = 0.5, Width = 200, Clearance = 30)"), 1);
    assert!(n(&low_tool, "/sinks/endBin/taken") == 0.0 && n(&low_tool, "/sinks/sideBin/taken") == 0.0 && n(&low_tool, "/stations/station/finished") == 0.0, "{low_tool}");
    // (failures every 5 s of operation on average, 3 s to repair: down about a quarter of the time)
    let fail = text.replace("Spread = 0.5, Width = 200)", "Spread = 0.5, Width = 200, MTBF = 5, MTTR = 3)").replace("StopTime = 60", "StopTime = 120");
    let (fid, _, d) = run(&fail, 3);
    assert!(n(&d, "/stations/station/down") > 0.1 && n(&d, "/stations/station/down") < 0.45, "{d}");
    assert!(trace("station.Down", fid, None).unwrap().unwrap().1.contains(&1.0));
    _ = std::fs::remove_dir_all(&dir);
}

/// A buffer, a stretch of the belt before a slow station (fabelica#29, MuS V8): its gate holds the
/// third while two are on it, its level never above its Capacity, full most of the time, each on it
/// at least its length's travel; one of no Capacity counts and changes nothing of the physics.
#[test]
fn a_buffer_holds_its_capacity() {
    let line = |capacity: &str| format!("model BufferLine\n  inner Modelica.Mechanics.MultiBody.World world(n = {{0, 0, -1}}) annotation(Placement(transformation(origin = {{-90, -90}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Fabelica.Handling.Conveyor belt(Length = 3000, Width = 150, Height = 300, Speed = 200) annotation(Placement(transformation(origin = {{-10, -20}}, extent = {{{{-12, -12}}, {{12, 12}}}})));\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBelt(r = {{0, 0, 0}}, animation = false) annotation(Placement(transformation(origin = {{-10, -60}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Fabelica.Handling.WorkpieceSource source(Size = 50, Mass = 0.2, Period = 1) annotation(Placement(transformation(origin = {{-50, -20}}, extent = {{{{-12, -12}}, {{12, 12}}}})));\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {{0.1, 0, 0.305}}, animation = false) annotation(Placement(transformation(origin = {{-50, -60}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\n{capacity}  Fabelica.Handling.Station station(ProcessTime = 5) annotation(Placement(transformation(origin = {{30, -20}}, extent = {{{{-12, -12}}, {{12, 12}}}})));\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toStation(r = {{2.0, 0, 0.3}}, animation = false) annotation(Placement(transformation(origin = {{30, -60}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBuffer(r = {{0.8, 0, 0.3}}, animation = false) annotation(Placement(transformation(origin = {{10, -60}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Modelica.Blocks.Sources.BooleanConstant run(k = true) annotation(Placement(transformation(origin = {{-50, 30}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\nequation\n  connect(world.frame_b, toBelt.frame_a);\n  connect(toBelt.frame_b, belt.frame_a);\n  connect(world.frame_b, toSource.frame_a);\n  connect(toSource.frame_b, source.frame_a);\n  connect(world.frame_b, toStation.frame_a);\n  connect(toStation.frame_b, station.frame_a);\n  connect(world.frame_b, toBuffer.frame_a);\n{}  connect(run.y, belt.Run);\n  annotation(experiment(StopTime = 30, Interval = 0.1));\nend BufferLine;\n", if capacity.is_empty() { "" } else { "  connect(toBuffer.frame_b, buffer.frame_a);\n" });
    let buffer = |c: u32| format!("  Fabelica.Handling.Buffer buffer(Length = 1000, Width = 200, Capacity = {c}) annotation(Placement(transformation(origin = {{10, 20}}, extent = {{{{-12, -12}}, {{12, 12}}}})));\n");
    let run = |text: &str| {
        let g = super::run::Given { seed: Some(1), ..Default::default() };
        let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &g).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        (id, log, super::flow_stats(id).unwrap())
    };
    let n = |f: &serde_json::Value, p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    let (id, log, f) = run(&line(&buffer(2)));
    assert!(log.iter().any(|l| l.starts_with("material flow: Rapier, 1 belt, 1 source, 1 station, 1 buffer")) && log.iter().any(|l| l.starts_with("material flow, buffer buffer: ")), "{log:?}");
    let level = trace("buffer.Level", id, None).unwrap().unwrap().1;
    assert!(level.iter().all(|x| *x <= 2.0) && level.contains(&2.0) && trace("buffer.Full", id, None).unwrap().unwrap().1.contains(&1.0), "{level:?}");
    assert!(n(&f, "/buffers/buffer/max_level") == 2.0 && n(&f, "/buffers/buffer/full") > 0.6 && n(&f, "/buffers/buffer/passed") >= 3.0 && n(&f, "/buffers/buffer/dwell_time/mean") >= 4.9, "{f}");
    // (no Capacity: no gate, more on it; the physics as without it)
    let (_, _, open) = run(&line(&buffer(0)));
    let (_, _, none) = run(&line(""));
    assert!(n(&open, "/buffers/buffer/max_level") > 2.0 && n(&open, "/buffers/buffer/full") == 0.0, "{open}");
    assert!(n(&open, "/let_go") == n(&none, "/let_go") && n(&open, "/stations/station/finished") == n(&none, "/stations/station/finished"), "{open} {none}");
}

/// A station's setup for another kind (fabelica#29, MuS V8): SortingLine's two kinds at random,
/// 2 s to set up at each change; its shares of the time still add up to 1; Setup and Busy together
/// only in the step where a setup ends and the processing begins (each true over a step where it
/// was at any of its substeps).
#[test]
fn a_station_sets_up_for_another_kind() {
    let text = EXAMPLES.iter().find(|e| e.0 == "SortingLine").unwrap().1.replace("Spread = 0.5, Width = 200)", "Spread = 0.5, Width = 200, SetupTime = 2)");
    let dir = std::env::temp_dir().join(format!("fabelica-setup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (_, file, body) in EXAMPLE_FILES.iter().filter(|(e, ..)| *e == "SortingLine") {
        std::fs::write(dir.join(file), body).unwrap();
    }
    let g = super::run::Given { seed: Some(1), ..Default::default() };
    let (id, _, log, stopped) = run_to_end_given(&load(&text), Some(&dir), &[], &g).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none(), "{stopped:?}");
    let f = super::flow_stats(id).unwrap();
    let n = |p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    let shares: f64 = ["busy", "setup", "blocked", "starved", "down"].iter().map(|k| n(&format!("/stations/station/{k}"))).sum();
    assert!(n("/stations/station/setup") > 0.1 && (shares - 1.0).abs() < 1e-6 && log.iter().any(|l| l.contains("setting up")), "{f} {log:?}");
    let (setup, busy) = (trace("station.Setup", id, None).unwrap().unwrap().1, trace("station.Busy", id, None).unwrap().unwrap().1);
    let both = setup.iter().zip(&busy).filter(|(s, b)| **s > 0.5 && **b > 0.5).count();
    let setups = setup.windows(2).filter(|w| w[0] < 0.5 && w[1] > 0.5).count();
    assert!(setups > 0 && both <= setups, "{setups} setups, {both} steps both");
    _ = std::fs::remove_dir_all(&dir);
}

/// Workers (fabelica#29, MuS V8): BufferLine's two stations each need a worker of pool 1. With two
/// workers neither waits and the line runs as without them; with one, both wait for it and it works
/// nearly all the time; a WorkerPool of no Workers is said and the station works without.
#[test]
fn stations_share_their_workers() {
    let text = EXAMPLES.iter().find(|e| e.0 == "BufferLine").unwrap().1;
    let run = |text: &str| {
        let g = super::run::Given { seed: Some(1), warmup: 30.0, ..Default::default() };
        let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &g).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        (log, super::flow_stats(id).unwrap())
    };
    let n = |f: &serde_json::Value, p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    let (log, two) = run(text);
    assert!(log.iter().any(|l| l.contains("2 workers")) && n(&two, "/stations/first/waiting") == 0.0 && n(&two, "/stations/second/waiting") == 0.0, "{two}");
    let (_, none) = run(&text.replace(", WorkerPool = 1)", ")"));
    assert!(n(&two, "/stations/second/finished") == n(&none, "/stations/second/finished") && n(&none, "/workers/workers/utilization") == 0.0, "{two} {none}");
    let (_, one) = run(&text.replace("Count = 2)", "Count = 1)"));
    assert!(n(&one, "/workers/workers/utilization") > 0.9 && n(&one, "/stations/first/waiting") > 0.3 && n(&one, "/stations/second/finished") < 0.8 * n(&two, "/stations/second/finished"), "{one}");
    let shares: f64 = ["busy", "setup", "waiting", "blocked", "starved", "down"].iter().map(|k| n(&one, &format!("/stations/first/{k}"))).sum();
    assert!((shares - 1.0).abs() < 1e-6, "{one}");
    let (log, _) = run(&text.replace("WorkerPool = 1)", "WorkerPool = 3)"));
    assert!(log.iter().any(|l| l.contains("first's WorkerPool 3 names no Workers")), "{log:?}");
    // (two Workers of one Pool, one worker each: one pool of two, as Count = 2, said)
    let (log, both) = run(&text.replace("Fabelica.Handling.Workers workers(Pool = 1, Count = 2)", "Fabelica.Handling.Workers more(Pool = 1, Count = 1);\n  Fabelica.Handling.Workers workers(Pool = 1, Count = 1)").replace("  connect(toWorkers.frame_b, workers.frame_a);", "  connect(toWorkers.frame_b, more.frame_a);\n  connect(toWorkers.frame_b, workers.frame_a);"));
    assert!(log.iter().any(|l| l.contains("are both Pool 1: one pool of 2 workers")) && n(&both, "/stations/first/waiting") == 0.0 && n(&both, "/stations/second/finished") == n(&two, "/stations/second/finished"), "{log:?} {both}");
}

/// Stoppers (fabelica#29, MuS V8): MergingLine's two lines onto one belt, one released at a time by
/// the model's logic; every cube reaches the bin, none falls off. A stopper held shut holds its line:
/// its queue grows back to its source, which waits.
#[test]
fn stoppers_merge_two_lines() {
    let text = EXAMPLES.iter().find(|e| e.0 == "MergingLine").unwrap().1;
    let run = |text: &str| {
        let g = super::run::Given { seed: Some(1), ..Default::default() };
        let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &g).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        (id, log, super::flow_stats(id).unwrap())
    };
    let n = |f: &serde_json::Value, p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    let (id, log, f) = run(text);
    assert!(log.iter().any(|l| l.contains("2 stoppers")) && n(&f, "/fell_off") == 0.0 && n(&f, "/taken") >= 100.0 && n(&f, "/taken") + n(&f, "/on_their_way") == n(&f, "/let_go"), "{f}");
    assert!(trace("stopA.Holding", id, None).unwrap().unwrap().1.contains(&1.0) && trace("stopB.Holding", id, None).unwrap().unwrap().1.contains(&1.0));
    let (_, _, shut) = run(&text.replace("stopA.Stop = not openA;", "stopA.Stop = true;"));
    assert!(n(&shut, "/sources/sourceA/blocked") > 0.5 && n(&shut, "/sources/sourceB/blocked") < 0.1, "{shut}");
}

/// A workpiece class's own parameters as attributes (fabelica#29, MuS V8): WorkpieceLine with cans
/// of a class of the folder, `Priority = 3`; its barrier's Value is it while a can is in the beam,
/// 0 while none is; an inherited parameter (Volume) too; one the class has not, and a cube, 0.
#[test]
fn a_barrier_tells_an_attribute() {
    let dir = std::env::temp_dir().join(format!("fabelica-attribute-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Can.mo"), "model Can\n  extends Fabelica.Handling.Bottle(Diameter = 66, Height = 115, Volume = 330);\n  parameter Real Priority = 3;\nend Can;\n").unwrap();
    let line = |workpiece: &str, attribute: &str| EXAMPLES.iter().find(|e| e.0 == "WorkpieceLine").unwrap().1
        .replace("source(Size = 50, Mass = 0.2, Period = 2)", &format!("source({workpiece}Period = 2)"))
        .replace("barrier(Width = 250)", &format!("barrier(Width = 250, Attribute = \"{attribute}\")"));
    let values = |text: &str| {
        let (id, _, _, stopped) = run_to_end_given(&load(text), Some(&dir), &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        let (v, b) = (trace("barrier.Value", id, None).unwrap().unwrap().1, trace("barrier.Blocked", id, None).unwrap().unwrap().1);
        let (mut on, mut off): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
        v.iter().zip(&b).for_each(|(v, b)| if *b > 0.5 { on.push(*v) } else { off.push(*v) });
        (on, off)
    };
    let (on, off) = values(&line("Workpiece = \"Can\", ", "Priority"));
    assert!(!on.is_empty() && on.iter().all(|v| *v == 3.0) && off.iter().all(|v| *v == 0.0), "{on:?} {off:?}");
    let (on, _) = values(&line("Workpiece = \"Can\", ", "Volume"));
    assert!(!on.is_empty() && on.iter().all(|v| *v == 330.0), "{on:?}");
    for (workpiece, attribute) in [("Workpiece = \"Can\", ", "Nope"), ("Size = 50, Mass = 0.2, ", "Priority")] {
        let (on, off) = values(&line(workpiece, attribute));
        assert!(!on.is_empty() && on.iter().chain(&off).all(|v| *v == 0.0), "{workpiece}{attribute}: {on:?}");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// A class of workpieces and a filler (fabelica#29): bottles of `Fabelica.Handling.Bottle`, a
/// cylinder standing, ride the belt without tipping; the filler holds each while the model's valve
/// fills it to its target (kind 2 half), a rising edge of Release lets it go; the barrier tells what
/// it holds; one held past its Volume spills; a class that is none is said.
#[test]
fn bottles_are_filled_by_a_filler() {
    let text = EXAMPLES.iter().find(|e| e.0 == "BottleFilling").unwrap().1;
    let run = |text: &str| {
        let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
        assert!(stopped.is_none(), "{stopped:?}");
        (id, log, super::flow_stats(id).unwrap())
    };
    let n = |f: &serde_json::Value, p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    let (id, log, f) = run(text);
    assert!(log.iter().any(|l| l.starts_with("material flow: Rapier, 1 belt, 1 source, 1 filler")), "{log:?}");
    assert!(n(&f, "/sinks/bin/taken") >= 8.0 && n(&f, "/fell_off") == 0.0 && n(&f, "/fillers/filler/spilled_ml") < 1e-6 && n(&f, "/fillers/filler/let_go") >= 10.0, "{f}");
    // (what the check saw: 250 ml, a kind 2's 125)
    let seen: std::collections::BTreeSet<i64> = trace("Checked", id, None).unwrap().unwrap().1.iter().filter(|x| **x > 0.0).map(|x| x.round() as i64).collect();
    assert!(seen.iter().all(|x| (*x - 250).abs() <= 1 || (*x - 125).abs() <= 1) && seen.len() >= 2, "{seen:?}");
    // (let go: Holding 0 in the step its count goes up, not a step more of nothing held)
    let (count, holding) = (trace("filler.Count", id, None).unwrap().unwrap().1, trace("filler.Holding", id, None).unwrap().unwrap().1);
    assert!((1..count.len()).filter(|&k| count[k] > count[k - 1]).all(|k| holding[k] < 0.5), "{holding:?}");
    // (each bottle drawn as its class, standing: its middle half its height above the belt, as full as it is)
    let w = super::workpieces(id, Some(8.0));
    assert!(!w.is_empty() && w.iter().all(|x| x.5 == 1 && (x.1[2] - 0.375).abs() < 0.01) && w.iter().any(|x| x.6 > 0.5 && x.6 < 1.0), "{w:?}");
    assert!(super::workpiece_looks(id).first().is_some_and(|c| c.name == "Fabelica.Handling.Bottle" && c.shape == 1 && (c.volume - 250.0).abs() < 1e-9 && c.look.is_some()));
    // (a warm-up of 30 s: the filler's counts of the time after it, as every count of the statistics)
    let g = super::run::Given { warmup: 30.0, ..Default::default() };
    let (wid, ..) = run_to_end_given(&load(text), None, &[], &g).unwrap_or_else(|e| panic!("{e}"));
    let w30 = super::flow_stats(wid).unwrap();
    assert!(n(&w30, "/fillers/filler/let_go") >= 1.0 && n(&w30, "/fillers/filler/let_go") < n(&f, "/fillers/filler/let_go") - 3.0, "{w30}");
    // (a valve that does not close, the first bottle held until 12 s, full at about 9 s: what is more
    // than its 250 ml spills, some 150 ml)
    let (_, _, sp) = run(&text.replace("filler.Holding and filler.Content < target.y then 50", "filler.Holding then 50").replace("filler.Content >= target.y - 0.5", "filler.Content >= target.y - 0.5 and time > 12"));
    assert!(n(&sp, "/fillers/filler/spilled_ml") > 100.0, "{sp}");
    let e = run_to_end_given(&load(&text.replace("Fabelica.Handling.Bottle", "Nope")), None, &[], &Default::default()).map(|r| r.3).unwrap_or_else(Some).unwrap_or_default();
    assert!(e.contains("source: its Workpiece, Nope: no such class"), "{e}");
    // (a source of the folder's whose class names the Workpiece, `extends WorkpieceSource(Workpiece = …)`: bottles too)
    let dir = std::env::temp_dir().join(format!("fabelica-bottle-source-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("BottleSource.mo"), "model BottleSource\n  extends Fabelica.Handling.WorkpieceSource(Workpiece = \"Fabelica.Handling.Bottle\");\nend BottleSource;\n").unwrap();
    let own = text.replace("Fabelica.Handling.WorkpieceSource source(Workpiece = \"Fabelica.Handling.Bottle\", ", "BottleSource source(").replace("StopTime = 60", "StopTime = 1");
    assert!(own.contains("BottleSource source(Period") && !own.contains("Workpiece ="));
    let (oid, ..) = run_to_end_given(&load(&own), Some(&dir), &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    _ = std::fs::remove_dir_all(&dir);
    assert!(super::workpiece_looks(oid).first().is_some_and(|c| c.name == "Fabelica.Handling.Bottle"), "{:?}", super::workpiece_looks(oid).iter().map(|c| &c.name).collect::<Vec<_>>());
}

/// A command line's parameters (`--mo-run … --param NAME=VALUE`, fabelica#29): the model's own and
/// a part's, those bound to them following; a structural one and a name that is none refused.
#[test]
fn a_command_line_sets_a_parameter() {
    let src = "model Params\n  parameter Real g = 2;\n  parameter Real h = 2*g;\n  parameter Integer n = 2;\n  Real x[n](each start = 0);\n  Modelica.Blocks.Continuous.Integrator i(k = 1);\n  Fabelica.Interfaces.RealOutput Y;\nequation\n  der(x) = fill(1, n);\n  i.u = h;\n  connect(i.y, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend Params;\n";
    let run = |p: &[(&str, f64)]| -> Result<f64, String> {
        let g = super::run::Given { params: p.iter().map(|(n, v)| (n.to_string(), *v)).collect(), ..Default::default() };
        let (id, _, _, stopped) = run_to_end_given(&load(src), None, &[], &g)?;
        assert!(stopped.is_none(), "{stopped:?}");
        Ok(*trace("Y", id, None).unwrap().unwrap().1.last().unwrap())
    };
    let near = |r: Result<f64, String>, want: f64| matches!(r, Ok(y) if (y - want).abs() < 1e-3);
    assert!(near(run(&[]), 4.0));
    assert!(near(run(&[("g", 3.0)]), 6.0), "{:?}", run(&[("g", 3.0)]));
    assert!(near(run(&[("g", 3.0), ("i.k", 0.5)]), 3.0), "{:?}", run(&[("g", 3.0), ("i.k", 0.5)]));
    let e = run(&[("n", 3.0)]).err().unwrap_or_default();
    assert!(e.contains("`n`") && e.contains("structural"), "{e}");
    let e = run(&[("nope", 1.0)]).err().unwrap_or_default();
    assert!(e.contains("`nope`") && e.contains("not a tunable parameter"), "{e}");
}

/// A test file's cases (`--mo-test`, fabelica#29): each a run with its inputs and parameters,
/// passed where its values are within their tolerances, with points; a wrong value, a model that
/// does not compile and a run past its time limit fail their own case only.
#[test]
fn a_test_file_s_cases_pass_or_fail_each() {
    let dir = std::env::temp_dir().join(format!("fabelica-mo-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // (Y integrates h = 2*g while On)
    std::fs::write(dir.join("Plant.mo"), "model Plant\n  parameter Real g = 1;\n  parameter Real h = 2*g;\n  Fabelica.Interfaces.BooleanInput On;\n  Modelica.Blocks.Continuous.Integrator i;\n  Fabelica.Interfaces.RealOutput Y;\nequation\n  i.u = if On then h else 0;\n  connect(i.y, Y);\n  annotation(experiment(StopTime = 3, Interval = 1e-3));\nend Plant;\n").unwrap();
    std::fs::write(dir.join("Broken.mo"), "model Broken\n  Real x;\n  Real y;\nequation\n  der(x) = 1;\nend Broken;\n").unwrap();
    std::fs::write(dir.join("Long.mo"), "model Long\n  Real x(start = 0);\nequation\n  der(x) = sin(1e4*time);\n  annotation(experiment(StopTime = 1000, Interval = 1e-2));\nend Long;\n").unwrap();
    let tests = serde_json::json!({ "abs": 1e-3, "tests": [
        { "name": "on for 1 s", "points": 2, "model": "Plant.mo", "set": { "On": "time > 1 and time < 2" }, "param": { "g": 3 },
          "expect": [ { "at": 0.5, "expr": "Y", "value": 0 }, { "expr": "Y", "value": 6 }, { "at": 1.5, "expr": "Y * 2", "value": 6, "rel": 0.01 } ] },
        { "name": "wrong", "model": "Plant.mo", "set": { "On": "true" }, "expect": [ { "expr": "Y", "value": 5 } ] },
        { "name": "unbalanced", "model": "Broken.mo", "expect": [ { "expr": "x", "value": 1 } ] },
        { "name": "too long", "model": "Long.mo", "timeout": 1, "expect": [ { "expr": "x", "value": 0 } ] },
    ] });
    std::fs::write(dir.join("tests.json"), tests.to_string()).unwrap();
    let r = super::run_tests(&dir.join("tests.json"), &[], None, false).unwrap_or_else(|e| panic!("{e}"));
    let case = |k: usize| &r["tests"][k];
    assert!(case(0)["passed"] == true && case(0)["points"] == 2.0, "{:#}", case(0));
    assert!(case(1)["passed"] == false && (case(1)["checks"][0]["actual"].as_f64().unwrap() - 6.0).abs() < 1e-3, "{:#}", case(1));
    assert!(case(2)["passed"] == false && case(2)["error"].as_str().is_some_and(|e| e.contains("unbalanced") || e.contains("equations")), "{:#}", case(2));
    assert!(case(3)["passed"] == false && case(3)["error"].as_str().is_some_and(|e| e.contains("time limit")), "{:#}", case(3));
    assert_eq!((r["points"].as_f64(), r["of"].as_f64(), r["passed"].as_u64(), r["failed"].as_u64()), (Some(2.0), Some(5.0), Some(1), Some(3)));
    // (a check without a run: its counts and problems; an unbalanced model has no counts, said)
    let checked = serde_json::json!({ "tests": [
        { "name": "two states", "model": "Plant.mo", "check": { "states": 1, "errors": 0, "absent": ["can come to a stop"] } },
        { "name": "balanced", "model": "Broken.mo", "check": { "states": 1 } },
    ] });
    std::fs::write(dir.join("check.json"), checked.to_string()).unwrap();
    let r = super::run_tests(&dir.join("check.json"), &[], None, false).unwrap_or_else(|e| panic!("{e}"));
    assert!(r["tests"][0]["passed"] == true && r["tests"][0]["checks"].as_array().map(Vec::len) == Some(3), "{r:#}");
    assert!(r["tests"][1]["passed"] == false && r["tests"][1]["checks"][0]["error"].as_str().is_some(), "{r:#}");
    let j = super::check_json(&std::fs::read_to_string(dir.join("Broken.mo")).unwrap(), Some(&dir), &[]);
    assert!(j["errors"].as_u64().unwrap_or(0) >= 1 && j["states"].is_null(), "{j:#}");
    // (no test file: said)
    std::fs::write(dir.join("none.json"), "{}").unwrap();
    assert!(super::run_tests(&dir.join("none.json"), &[], None, false).is_err());
    // (the window's text for its own file, saved or not: Plant with g = 4 at its start, curves for a plot)
    let edited = std::fs::read_to_string(dir.join("Plant.mo")).unwrap().replace("parameter Real g = 1;", "parameter Real g = 4;");
    let one = serde_json::json!({ "tests": [ { "model": "Plant.mo", "set": { "On": "true" }, "expect": [ { "expr": "Y", "value": 24, "abs": 1e-3 } ] } ] });
    std::fs::write(dir.join("one.json"), one.to_string()).unwrap();
    let r = super::run_tests(&dir.join("one.json"), &[], Some((&dir.join("Plant.mo"), &edited)), true).unwrap_or_else(|e| panic!("{e}"));
    let curve = &r["tests"][0]["checks"][0]["curve"];
    assert!(r["passed"] == 1 && curve["t"].as_array().is_some_and(|t| (2..=601).contains(&t.len())) && curve["y"].as_array().and_then(|y| y.last()?.as_f64()).is_some_and(|y| (y - 24.0).abs() < 1e-3), "{r:#}");
    std::fs::remove_dir_all(&dir).ok();
}

/// A pin interrupt and a logic analyzer's record (fabelica#25): an interrupt on a pin the program
/// drives sees its own edges, as the board's input buffer does; a hard routine makes GP15 follow a
/// signal at GP14 some microseconds on; with `"vcd": true` the block's pins go into `<instance>.vcd`
/// as the run ends, each change to 10 ns. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn a_block_records_its_pins_and_an_output_s_own_edges_interrupt() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_block_records_its_pins_and_an_output_s_own_edges_interrupt: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-vcd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("follow.py"), "from machine import Pin\nimport time\nn = 0\ndef count(p):\n    global n\n    n += 1\nown = Pin(22, Pin.OUT, value=0)\nown.irq(trigger=Pin.IRQ_RISING | Pin.IRQ_FALLING, handler=count)\nfor k in range(5):\n    own.value(1)\n    time.sleep_ms(1)\n    own.value(0)\n    time.sleep_ms(1)\nprint('own edges', n)\nout = Pin(15, Pin.OUT, value=0)\ndef follow(p):\n    out.value(p.value())\nPin(14, Pin.IN).irq(trigger=Pin.IRQ_RISING | Pin.IRQ_FALLING, handler=follow, hard=True)\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "follow.py", "vcd": true, "in": ["GP14"], "out": ["GP15"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Follow\n  Py c {pl};\n  Modelica.Blocks.Sources.Pulse signal(amplitude = 3.3, period = 2e-3, width = 50, startTime = 0.06) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(signal.y, c.GP14);\n  connect(c.GP15, Y);\n  annotation(experiment(StopTime = 0.08, Interval = 1e-5));\nend Follow;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().any(|x| x == "c: own edges 10"), "{log:?}");
    assert!(log.iter().any(|x| x.starts_with("c: its pins are recorded into c.vcd")), "{log:?}");
    // (the record: GP14, GP15 and GP22, which changed; each rise of GP14 followed by one of GP15)
    let vcd = std::fs::read_to_string(dir.join("c.vcd")).unwrap();
    assert!(vcd.starts_with("$timescale 10 ns $end") && ["GP14", "GP15", "GP22"].iter().all(|p| vcd.contains(&format!(" {} {p} $end", p.replace("GP", "g")))), "{vcd}");
    let (mut t, mut rises) = (0u64, [vec![], vec![]]);
    for l in vcd.lines() {
        match l.strip_prefix('#') {
            Some(x) => t = x.parse().unwrap(),
            None if l == "1g14" => rises[0].push(t),
            None if l == "1g15" => rises[1].push(t),
            None => {}
        }
    }
    let lat: Vec<u64> = rises[0].iter().filter_map(|a| rises[1].iter().find(|b| *b >= a).map(|b| (b - a) / 100)).collect();
    assert!(rises[0].len() >= 9 && lat.len() == rises[0].len() && lat.iter().all(|us| (5..40).contains(us)), "{rises:?} {lat:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A servo at an MCU block's output pin takes each pulse's width the chip sends, to the nanosecond
/// whatever the model's step (fabelica#27): a PWM of 100 Hz with 1.5 ms is 90 degrees (the mean
/// over 20 ms would say 3 ms), single pulses of 1 ms a program makes itself 0 degrees, and without
/// pulses it stays. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn a_servo_takes_each_pulse_the_chip_sends() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_servo_takes_each_pulse_the_chip_sends: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-servo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("servo.py"), "from machine import Pin, PWM\nimport time\npwm = PWM(Pin(16), freq=100, duty_ns=1500000)\nwhile time.ticks_ms() < 350:\n    time.sleep_ms(1)\npwm.deinit()\np = Pin(16, Pin.OUT, value=0)\nwhile time.ticks_ms() < 650:\n    p.value(1)\n    time.sleep_us(1000)\n    p.value(0)\n    time.sleep_ms(24)\nprint('pulses ended')\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "servo.py", "out": ["GP16"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model ServoPulses\n  Py c {pl};\n  Fabelica.Electronics.Servo servo(AngleStart = 45) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP16, servo.Pin);\n  connect(servo.Angle, Y);\n  annotation(experiment(StopTime = 0.95, Interval = 1e-3));\nend ServoPulses;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().any(|x| x == "c: pulses ended"), "{log:?}");
    let (t, y) = trace("Y", id, None).unwrap().unwrap();
    let at = |x: f64| y[t.iter().position(|v| *v >= x - 1e-9).unwrap()];
    let (a, b, c) = (at(0.34), at(0.64), at(0.94));
    assert!((a - 90.0).abs() < 2.0 && b.abs() < 3.0 && c.abs() < 3.0, "{a} {b} {c}");
    std::fs::remove_dir_all(dir).ok();
}

/// A stepper without a chip counts its Step's own rising edges (fabelica#27): at 500 steps a second
/// its rotor follows, at 3333 from standstill it loses nearly every step.
#[test]
fn a_stepper_follows_or_loses_its_steps() {
    let run = |period: &str| {
        let src = format!("model StepTest\n  Modelica.Blocks.Sources.Pulse clock(amplitude = 3.3, width = 50, period = {period}, nperiod = 200) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Modelica.Blocks.Sources.Constant forwards(k = 3.3) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Fabelica.Electronics.Stepper motor annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Modelica.Mechanics.Rotational.Components.Inertia load(J = 1e-5) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\nequation\n  connect(clock.y, motor.Step);\n  connect(forwards.y, motor.Dir);\n  connect(motor.flange, load.flange_a);\n  annotation(experiment(StopTime = 0.6, Interval = 5e-5));\nend StepTest;\n");
        let at = run_at(&src);
        (at("motor.Steps", 0.6), at("motor.Angle", 0.6) / 1.8)
    };
    let (steps, turned) = run("2e-3");
    assert!(steps == 199.0 && (turned - steps).abs() < 0.5, "500 a second: {steps} commanded, {turned} turned");
    let (steps, turned) = run("3e-4");
    assert!(steps == 199.0 && turned.abs() < 20.0, "3333 a second: {steps} commanded, {turned} turned");
}

/// A stepper at an MCU block's output pin takes every rising edge the chip sends (fabelica#27):
/// pulses of 5 µs, far shorter than the model's step of 1 ms, 150 forwards and 50 back, are 100
/// steps, the rotor 180 degrees on. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn a_stepper_takes_each_edge_the_chip_sends() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("a_stepper_takes_each_edge_the_chip_sends: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-stepper-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("steps.py"), "from machine import Pin\nimport time\ns = Pin(16, Pin.OUT, value=0)\nd = Pin(17, Pin.OUT, value=1)\ndef go(n):\n    for _ in range(n):\n        s.value(1)\n        time.sleep_us(5)\n        s.value(0)\n        time.sleep_us(2000)\ngo(150)\nd.value(0)\ntime.sleep_ms(5)\ngo(50)\nprint('steps sent')\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "steps.py", "out": ["GP16", "GP17"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model StepperPulses\n  Py c {pl};\n  Fabelica.Electronics.Stepper motor {pl};\nequation\n  connect(c.GP16, motor.Step);\n  connect(c.GP17, motor.Dir);\n  annotation(experiment(StopTime = 0.9, Interval = 1e-3));\nend StepperPulses;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().any(|x| x == "c: steps sent"), "{log:?}");
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap().1.last().unwrap();
    let (steps, angle) = (last("motor.Steps"), last("motor.Angle"));
    assert!(steps == 100.0 && (angle - 180.0).abs() < 2.0, "{steps} steps, {angle} degrees");
    std::fs::remove_dir_all(dir).ok();
}

/// An ultrasonic sensor without a chip answers its Trig's own pulses (fabelica#27): 0.45 ms after a
/// pulse its echo is high for the sound's way to 25 cm and back, 1.458 ms; beyond its range, 38 ms.
#[test]
fn an_ultrasonic_sensor_echoes_its_distance() {
    let run = |distance: f64| {
        let src = format!("model EchoTest\n  Modelica.Blocks.Sources.Pulse trig(amplitude = 3.3, width = 0.1, period = 0.01, nperiod = 1, startTime = 0.001) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Modelica.Blocks.Sources.Constant d(k = {distance}) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Fabelica.Electronics.UltrasonicSensor sensor annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\nequation\n  connect(trig.y, sensor.Trig);\n  connect(d.y, sensor.Distance);\n  annotation(experiment(StopTime = 0.05, Interval = 1e-6));\nend EchoTest;\n");
        let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
        assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
        let (t, e) = trace("sensor.Echo", id, None).unwrap().unwrap();
        let high: Vec<f64> = t.iter().zip(&e).filter(|(_, e)| **e > 1.65).map(|(t, _)| *t).collect();
        (high.first().copied().unwrap_or(f64::NAN), high.len() as f64 * 1e-6)
    };
    // (the pulse, 0.1 % of 10 ms, ends at 1.010 ms: its echo from 1.460 ms on)
    let (rise, width) = run(0.25);
    assert!((rise - 0.00146).abs() < 2e-6 && (width - 2.0 * 0.25 / 343.0).abs() < 3e-6, "{rise} {width}");
    let (_, width) = run(5.0);
    assert!((width - 0.038).abs() < 3e-6, "{width}");
}

/// An ultrasonic sensor at an MCU block's pins (fabelica#27): the program's pulse at Trig, the echo's
/// length measured with time_pulse_us at the model's 10-µs steps, 25 cm within 0.2 cm. Needs
/// FABELICA_MPY_FIRMWARE.
#[test]
fn an_ultrasonic_sensor_answers_its_chip() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_ultrasonic_sensor_answers_its_chip: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-ultrasonic-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("us.py"), "from machine import Pin, time_pulse_us\nimport time\nt = Pin(16, Pin.OUT, value=0)\ne = Pin(17, Pin.IN)\nfor _ in range(3):\n    t.value(1)\n    time.sleep_us(10)\n    t.value(0)\n    print('cm %.2f' % (time_pulse_us(e, 1, 30000) / 58))\n    time.sleep_ms(20)\nprint('measured')\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "us.py", "in": ["GP17"], "out": ["GP16"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model EchoPulses\n  Py c {pl};\n  Fabelica.Electronics.UltrasonicSensor sensor {pl};\n  Modelica.Blocks.Sources.Constant d(k = 0.25) {pl};\nequation\n  connect(c.GP16, sensor.Trig);\n  connect(d.y, sensor.Distance);\n  connect(sensor.Echo, c.GP17);\n  annotation(experiment(StopTime = 0.4, Interval = 1e-5));\nend EchoPulses;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let cm: Vec<f64> = log.iter().filter_map(|l| l.strip_prefix("c: cm ")?.parse().ok()).collect();
    assert!(log.iter().any(|x| x == "c: measured") && cm.len() == 3 && cm.iter().all(|c| (c - 25.0).abs() < 0.2), "{cm:?} {log:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// Parts on the chip's I2C and SPI (fabelica#16): a MicroPython program reads a BMP280 at I2C0 (GP4,
/// GP5) as from the real one, its id, its calibration and a reading in normal mode, worked out by
/// the datasheet's integer compensation: the room's temperature within 0.01 K, its pressure within
/// 1 Pa; and a MAX31865 at SPI0 (SCK GP18, TX GP19, CS GP17; its RX GP16 no pin of the block's) by a 1-shot conversion: the
/// PT1000's resistance at that temperature within a step of its 15 bits. A SoftI2C on the same pins
/// (bit by bit) finds and reads it too. SDA at an SCL's pin is refused, said. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn bus_parts_answer_the_chip() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("bus_parts_answer_the_chip: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-bus-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bus.py"), r#"from machine import I2C, SPI, Pin
import struct, time
i2c = I2C(0, sda=Pin(4), scl=Pin(5), freq=400000)
print('scan', i2c.scan(), i2c.readfrom_mem(0x76, 0xD0, 1)[0])
try:
    i2c.readfrom_mem(0x77, 0xD0, 1)
except OSError as e:
    print('absent', e.errno)
T1, T2, T3, P1, P2, P3, P4, P5, P6, P7, P8, P9 = struct.unpack('<HhhHhhhhhhhh', i2c.readfrom_mem(0x76, 0x88, 24))
i2c.writeto_mem(0x76, 0xF4, bytes([0x27]))
time.sleep_ms(10)
d = i2c.readfrom_mem(0x76, 0xF7, 6)
ap = (d[0] << 12) | (d[1] << 4) | (d[2] >> 4)
at = (d[3] << 12) | (d[4] << 4) | (d[5] >> 4)
v1 = (((at >> 3) - (T1 << 1)) * T2) >> 11
v2 = (((((at >> 4) - T1) * ((at >> 4) - T1)) >> 12) * T3) >> 14
tf = v1 + v2
v1 = tf - 128000
v2 = v1 * v1 * P6 + ((v1 * P5) << 17) + (P4 << 35)
v1 = ((((v1 * v1 * P3) >> 8) + ((v1 * P2) << 12) + (1 << 47)) * P1) >> 33
p = ((((1048576 - ap) << 31) - v2) * 3125) // v1
p = ((p + ((P9 * (p >> 13) * (p >> 13)) >> 25) + ((P8 * p) >> 19)) >> 8) + (P7 << 4)
print('bmp %.2f %.1f' % (((tf * 5 + 128) >> 8) / 100, p / 256))
spi = SPI(0, baudrate=1000000, polarity=0, phase=1, sck=Pin(18), mosi=Pin(19), miso=Pin(16))
cs = Pin(17, Pin.OUT, value=1)
def wr(r, v):
    cs(0); spi.write(bytes([0x80 | r, v])); cs(1)
def rd(r, n):
    cs(0); spi.write(bytes([r])); b = spi.read(n); cs(1); return b
wr(0, 0x80)
time.sleep_ms(10)
wr(0, 0xA0)
time.sleep_ms(65)
b = rd(0, 3)
print('rtd %d %.3f' % (b[0], (((b[1] << 8) | b[2]) >> 1) / 32768 * 4300))
from machine import SoftI2C
s = SoftI2C(sda=Pin(4), scl=Pin(5))
s.writeto_mem(0x76, 0xF5, bytes([0x10]))
print('soft', s.scan(), list(s.readfrom_mem(0x76, 0x88, 3)), s.readfrom_mem(0x76, 0xF5, 1)[0])
while True:
    time.sleep_ms(10)
"#).unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "bus.py", "out": ["GP4", "GP5", "GP17", "GP18", "GP19"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = |sda: &str, scl: &str| format!("model Bus\n  Py c {pl};\n  Fabelica.Thermal.Room room(TemperatureStart = 23.4) {pl};\n  Fabelica.Electronics.BMP280 baro(TemperatureStart = 23.4) {pl};\n  Fabelica.Electronics.MAX31865 rtd(TemperatureStart = 23.4) {pl};\nequation\n  connect(c.{sda}, baro.SDA);\n  connect(c.{scl}, baro.SCL);\n  connect(room.M, baro.Measure);\n  connect(room.M, rtd.Measure);\n  connect(c.GP18, rtd.SCK);\n  connect(c.GP19, rtd.SDI);\n  connect(c.GP17, rtd.CS);\n  annotation(experiment(StopTime = 0.6, Interval = 1e-3));\nend Bus;\n");
    let (_, _, log) = simulate_in(&load(&src("GP4", "GP5")), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let said = |k: &str| log.iter().find_map(|l| l.strip_prefix(&format!("c: {k} ")).map(str::to_string)).unwrap_or_else(|| panic!("no {k} in {log:?}"));
    assert_eq!(said("scan"), "[118] 88");
    // (an address no part has: not acknowledged, EIO, as on the board)
    assert_eq!(said("absent"), "5");
    let bmp: Vec<f64> = said("bmp").split(' ').map(|x| x.parse().unwrap()).collect();
    assert!((bmp[0] - 23.4).abs() < 0.015 && (bmp[1] - 101325.0).abs() < 1.0, "{bmp:?}");
    let rtd: Vec<f64> = said("rtd").split(' ').map(|x| x.parse().unwrap()).collect();
    let r = 1000.0 * (1.0 + 3.9083e-3 * 23.4 - 5.775e-7 * 23.4 * 23.4);
    assert!(rtd[0] == 128.0 && (rtd[1] - r).abs() < 4300.0 / 32768.0, "{rtd:?} {r}");
    // (a SoftI2C's, bit by bit on the pins: its address, a byte written, three read out)
    assert_eq!(said("soft"), "[118] [112, 107, 67] 16");
    let e = simulate_in(&load(&src("GP5", "GP4")), Some(&dir)).err().unwrap_or_default();
    assert!(e.contains("baro: SDA at GP5, SCL at GP4: no I2C's pair"), "{e}");
    std::fs::remove_dir_all(dir).ok();
}

/// An MPU6050 on I2C1 (GP2, GP3), mounted on the World (fabelica#16): WHO_AM_I 0x68, zeros while it
/// sleeps after its reset; woken, its scales set by one write of two registers in a row (+-2000
/// deg/s, +-4 g), it reads 1 g upwards along y (the World's g_n: 8192 at +-4 g), no rate, and its
/// 25 degC as (25 - 36.53)*340. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn an_mpu6050_feels_gravity() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_mpu6050_feels_gravity: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-imu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("imu.py"), "from machine import I2C, Pin\nimport struct, time\ni2c = I2C(1, sda=Pin(2), scl=Pin(3))\nprint('who', i2c.readfrom_mem(0x68, 0x75, 1)[0], struct.unpack('>hhh', i2c.readfrom_mem(0x68, 0x3B, 6)))\ni2c.writeto_mem(0x68, 0x6B, b'\\x00')\ni2c.writeto_mem(0x68, 0x1B, b'\\x18\\x08')\nprint('imu', list(struct.unpack('>hhhhhhh', i2c.readfrom_mem(0x68, 0x3B, 14))))\nwhile True:\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "imu.py", "out": ["GP2", "GP3"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Imu\n  inner Modelica.Mechanics.MultiBody.World world {pl};\n  Py c {pl};\n  Fabelica.Electronics.MPU6050 imu {pl};\nequation\n  connect(c.GP2, imu.SDA);\n  connect(c.GP3, imu.SCL);\n  connect(world.frame_b, imu.frame_a);\n  annotation(experiment(StopTime = 0.4, Interval = 1e-3));\nend Imu;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let said = |k: &str| log.iter().find_map(|l| l.strip_prefix(&format!("c: {k} ")).map(str::to_string)).unwrap_or_else(|| panic!("no {k} in {log:?}"));
    assert_eq!(said("who"), "104 (0, 0, 0)");
    assert_eq!(said("imu"), format!("[0, 8192, 0, {}, 0, 0, 0]", ((25.0 - 36.53) * 340.0_f64).round()));
    std::fs::remove_dir_all(dir).ok();
}

/// Displays on I2C (fabelica#16): a MicroPython program draws on an SSD1306 (0x3C) as its driver does,
/// framebuf's text and a pixel sent in horizontal addressing, and writes to an LCD1602 behind a
/// PCF8574 (0x27) in 4-bit mode, a line, a character of its own (CGRAM) and two more; the run keeps
/// what each shows: the OLED's pixels upright (segment remap and COM scan as the driver sets them),
/// the LCD's two lines, its flags (backlight, on) and its own character's rows. Needs
/// FABELICA_MPY_FIRMWARE.
#[test]
fn displays_show_what_the_chip_draws() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("displays_show_what_the_chip_draws: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-disp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("disp.py"), r#"from machine import I2C, Pin
import framebuf, time
i2c = I2C(0, sda=Pin(4), scl=Pin(5), freq=400000)
print('scan', i2c.scan())
for c in (0xAE, 0x20, 0x00, 0x40, 0xA1, 0xA8, 63, 0xC8, 0xD3, 0, 0xDA, 0x12, 0xD5, 0x80, 0xD9, 0xF1, 0xDB, 0x30, 0x81, 0xFF, 0xA4, 0xA6, 0x8D, 0x14, 0xAF):
    i2c.writeto(0x3C, bytes([0x80, c]))
buf = bytearray(1024)
fb = framebuf.FrameBuffer(buf, 128, 64, framebuf.MONO_VLSB)
fb.text('Hi', 0, 0, 1)
fb.pixel(127, 63, 1)
for c in (0x21, 0, 127, 0x22, 0, 7):
    i2c.writeto(0x3C, bytes([0x80, c]))
i2c.writevto(0x3C, (b'\x40', buf))
def nib(n, rs):
    b = (n << 4) | 8 | rs
    i2c.writeto(0x27, bytes([b | 4]))
    i2c.writeto(0x27, bytes([b]))
def cmd(c, rs=0):
    nib(c >> 4, rs)
    nib(c & 15, rs)
for n in (3, 3, 3, 2):
    nib(n, 0)
    time.sleep_ms(5)
for c in (0x28, 0x0C, 0x01, 0x06):
    cmd(c)
    time.sleep_ms(2)
cmd(0x40)
for r in (0, 10, 31, 31, 14, 4, 0, 0):
    cmd(r, 1)
cmd(0x80)
for ch in b'Hello':
    cmd(ch, 1)
cmd(0xC3)
for ch in b'\x0042':
    cmd(ch, 1)
print('drawn')
while True:
    time.sleep_ms(10)
"#).unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "disp.py", "out": ["GP4", "GP5"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Disp\n  Py c {pl};\n  Fabelica.Electronics.SSD1306 oled {pl};\n  Fabelica.Electronics.LCD1602 lcd {pl};\nequation\n  connect(c.GP4, oled.SDA);\n  connect(c.GP5, oled.SCL);\n  connect(c.GP4, lcd.SDA);\n  connect(c.GP5, lcd.SCL);\n  annotation(experiment(StopTime = 0.6, Interval = 1e-3));\nend Disp;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().any(|l| l == "c: scan [39, 60]") && log.iter().any(|l| l == "c: drawn"), "{log:?}");
    let got = shown(id, &["oled".into(), "lcd".into()], None);
    let (oled, lcd) = (got[0].clone().expect("the OLED's picture"), got[1].clone().expect("the LCD's picture"));
    // (the OLED: on; its pixels where the program set them, the corner's at the bottom right, Hi's in the top left 16 x 8)
    let px = |x: usize, y: usize| (oled[2 + y * 16 + x / 8] >> (7 - x % 8)) & 1 == 1;
    assert_eq!((oled[0], oled[1], oled.len()), (1, 1, 1026));
    assert!(px(127, 63) && (0..128).all(|x| (0..64).all(|y| !px(x, y) || (x, y) == (127, 63) || (x < 16 && y < 8))), "{oled:?}");
    // (framebuf's H and i, row by row: 0x66 with 0x7E across, and i's dot, a gap, its stem)
    assert_eq!((0..8).map(|y| [oled[2 + y * 16], oled[3 + y * 16]]).collect::<Vec<_>>(), [[102, 24], [102, 0], [102, 24], [126, 24], [102, 24], [102, 24], [102, 24], [0, 0]]);
    // (the LCD: backlight and on, its lines, its own character 0 at the second line's fourth place)
    assert_eq!(&lcd[..2], &[2, 3]);
    assert_eq!(String::from_utf8_lossy(&lcd[2..34]), "Hello              \u{0}42          ");
    assert_eq!(&lcd[34..42], &[0, 10, 31, 31, 14, 4, 0, 0]);
    std::fs::remove_dir_all(dir).ok();
}

/// A seven-segment digit at pins (fabelica#16): a, b and c high on a common cathode make a 7, each lit
/// fully, g at half its duty half as bright; on a common anode the pins low make the digit (a, b, d, e,
/// g low: a 2), none lit none (-1).
#[test]
fn a_seven_segment_shows_its_digit() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let pins = |v: [f64; 8]| ["a", "b", "c", "d", "e", "f", "g", "dp"].iter().zip(v).map(|(s, x)| format!("{s} = {x}")).collect::<Vec<_>>().join(", ");
    let src = format!("model Seg\n  Fabelica.Electronics.SevenSegment k({}) {pl};\n  Fabelica.Electronics.SevenSegment ca(CommonAnode = true, {}) {pl};\n  Fabelica.Electronics.SevenSegment off({}) {pl};\n  annotation(experiment(StopTime = 0.1, Interval = 0.05));\nend Seg;\n",
        pins([3.3, 3.3, 3.3, 0.0, 0.0, 0.0, 1.65, 0.0]), pins([0.0, 0.0, 3.3, 0.0, 0.0, 3.3, 0.0, 3.3]), pins([0.0; 8]));
    let (id, _, _) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let v: Vec<f64> = pick(id, &["k.Digit", "k.Lit[1]", "k.Lit[7]", "ca.Digit", "off.Digit"].map(String::from), None).into_iter().map(|x| x.expect("recorded")).collect();
    assert_eq!(v, [7.0, 1.0, 0.5, 2.0, -1.0]);
}

/// Parts of a line of their own (fabelica#16), read with MicroPython's own modules: two DS18B20s on
/// one pin (the second wired to the first's DQ), found by onewire's scan (SEARCH ROM), 85 degC before a conversion, their temperatures to
/// 1/16 K after one; a DHT22's temperature and humidity (dht); three WS2812s set by neopixel and
/// three by a PIO program, their colours the strips' pictures. Needs FABELICA_MPY_FIRMWARE.
#[test]
fn one_wire_parts_answer_the_chip() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("one_wire_parts_answer_the_chip: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-wire-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("wire.py"), r#"from machine import Pin
import onewire, ds18x20, dht, neopixel, time
ds = ds18x20.DS18X20(onewire.OneWire(Pin(16)))
roms = ds.scan()
print('roms', sorted(bytes(r).hex() for r in roms))
print('first', ds.read_temp(roms[0]))
ds.convert_temp()
busy = ds.ow.readbit()
time.sleep_ms(750)
print('polled', busy, ds.ow.readbit())
print('temps', sorted(ds.read_temp(r) for r in roms))
d = dht.DHT22(Pin(17))
d.measure()
print('dht', d.temperature(), d.humidity())
np = neopixel.NeoPixel(Pin(18), 3)
np[0] = (255, 0, 0)
np[1] = (0, 128, 0)
np[2] = (1, 2, 3)
np.write()
import rp2, array
@rp2.asm_pio(sideset_init=rp2.PIO.OUT_LOW, out_shiftdir=rp2.PIO.SHIFT_LEFT, autopull=True, pull_thresh=24)
def ws2812():
    wrap_target()
    label("bitloop")
    out(x, 1).side(0)[2]
    jmp(not_x, "do_zero").side(1)[1]
    jmp("bitloop").side(1)[4]
    label("do_zero")
    nop().side(0)[4]
    wrap()
sm = rp2.StateMachine(0, ws2812, freq=8_000_000, sideset_base=Pin(19))
sm.active(1)
sm.put(array.array("I", [0x00ff00 << 8, 0x800000 << 8, 0x020103 << 8]), 0)
time.sleep_ms(5)
print('np')
while True:
    time.sleep_ms(10)
"#).unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "wire.py", "out": ["GP16", "GP17", "GP18", "GP19"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Wire\n  Py c {pl};\n  Fabelica.Thermal.Room warm(TemperatureStart = 21.5) {pl};\n  Fabelica.Thermal.Room cold(TemperatureStart = -10.125) {pl};\n  Fabelica.Electronics.DS18B20 a(Serial = 1, TemperatureStart = 21.5) {pl};\n  Fabelica.Electronics.DS18B20 b(Serial = 2000000001, TemperatureStart = -10.125) {pl};\n  Fabelica.Electronics.DHT22 h(TemperatureStart = 21.5, RH = 45.6) {pl};\n  Fabelica.Electronics.WS2812 leds(Count = 3) {pl};\n  Fabelica.Electronics.WS2812 pio(Count = 3) {pl};\nequation\n  connect(c.GP16, a.DQ);\n  connect(a.DQ, b.DQ);\n  connect(c.GP17, h.Data);\n  connect(c.GP18, leds.DIN);\n  connect(c.GP19, pio.DIN);\n  connect(warm.M, a.Measure);\n  connect(cold.M, b.Measure);\n  connect(warm.M, h.Measure);\n  annotation(experiment(StopTime = 1.6, Interval = 1e-3));\nend Wire;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let said = |k: &str| log.iter().find_map(|l| l.strip_prefix(&format!("c: {k}")).map(str::to_string)).unwrap_or_else(|| panic!("no {k} in {log:?}"));
    // (ROM: 0x28, the serial's 4 bytes from the lowest, two of 0, the CRC)
    // (a serial of 32 bits whole, 2000000001 = 0x77359401, its lowest byte first)
    assert_eq!(said("roms"), format!(" ['28010000000000{:02x}', '28019435770000{:02x}']", crc8(&[0x28, 1, 0, 0, 0, 0, 0]), crc8(&[0x28, 0x01, 0x94, 0x35, 0x77, 0, 0])));
    assert_eq!(said("first"), " 85.0");
    // (a slot read while they convert: 0, done after 750 ms: 1)
    assert_eq!(said("polled"), " 0 1");
    assert_eq!(said("temps"), " [-10.125, 21.5]");
    // (MicroPython's floats are single: 456 * 0.1 prints 45.600004, as on the board)
    let dht: Vec<f64> = said("dht").split_whitespace().map(|x| x.parse().unwrap()).collect();
    assert!((dht[0] - 21.5).abs() < 1e-6 && (dht[1] - 45.6).abs() < 1e-4, "{dht:?}");
    assert_eq!(said("np"), "");
    // (the same colours by neopixel's bitstream and by a PIO program, MicroPython's rp2 example)
    for strip in shown(id, &["leds".into(), "pio".into()], None) {
        assert_eq!(strip.as_deref(), Some(&[3, 3, 255, 0, 0, 0, 128, 0, 1, 2, 3][..]));
    }
    std::fs::remove_dir_all(dir).ok();
}

/// Dallas/Maxim's CRC-8 of a 1-Wire ROM (x^8 + x^5 + x^4 + 1, its lowest bit first), as the test's.
fn crc8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |mut c, &b| {
        let mut b = b;
        for _ in 0..8 {
            c = if (c ^ b) & 1 == 1 { (c >> 1) ^ 0x8c } else { c >> 1 };
            b >>= 1;
        }
        c
    })
}

/// A Stepper whose chip starts anew during a run (its program saved: its count of rises from 0 again,
/// fabelica#27): the drop taken as a new base, the edges after it steps, as many as before it.
#[test]
fn a_stepper_goes_on_after_its_chip_starts_anew() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Drop\n  Fabelica.Electronics.Stepper m(ChipRises = if time < 1 then floor(time*50) else floor((time - 1)*50), Dir = 3.3, Step = 0) {pl};\n  annotation(experiment(StopTime = 1.99, Interval = 0.01));\nend Drop;\n");
    let (id, _, _) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let steps = pick(id, &["m.Steps".into()], None)[0].expect("recorded");
    assert_eq!(steps, 49.0 + 49.0, "{steps}");
}

/// A part of a line of its own wired to an MCU block's input pin (fabelica#16): refused before the
/// run, saying where it is to be; the model's voltage there would drive what the chip reads.
#[test]
fn a_line_part_at_an_input_pin_is_refused() {
    let dir = std::env::temp_dir().join(format!("fabelica-inpin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.py"), "pass\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"program": "p.py", "in": ["GP16"], "out": []}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model In\n  Py c {pl};\n  Fabelica.Thermal.Room room {pl};\n  Fabelica.Electronics.DS18B20 probe {pl};\nequation\n  connect(c.GP16, probe.DQ);\n  connect(room.M, probe.Measure);\n  annotation(experiment(StopTime = 0.1, Interval = 1e-3));\nend In;\n");
    let e = simulate_in(&load(&src), Some(&dir)).err().unwrap_or_default();
    assert!(e.contains("probe: its DQ at c's input pin GP16"), "{e}");
    std::fs::remove_dir_all(dir).ok();
}

/// A Stepper goes on from a snapshot (fabelica#18): its field where its rotor was (a run from a snapshot
/// restores only the states, the rotor's; its counters start anew), its steps on from there, as in one
/// run to the end, its rotor not jumping.
#[test]
fn a_stepper_goes_on_from_a_snapshot() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let model = |stop: &str| format!("model St\n  Fabelica.Electronics.Stepper m(Step = if mod(time, 0.02) < 0.01 then 3.3 else 0, Dir = 3.3) {pl};\n  annotation(experiment(StopTime = {stop}, Interval = 0.001));\nend St;\n");
    // (one run to the end, its values read before the next run on this thread takes its place)
    let at = run_at(&model("2"));
    let (steps, angle) = (at("m.Steps", 2.0), at("m.Angle", 2.0));
    let (id, _, log) = simulate(&load(&model("1"))).unwrap_or_else(|e| panic!("{e}"));
    let snap = snapshot(id).unwrap_or_else(|| panic!("no snapshot: {log:?}"));
    let (end, ended) = std::sync::mpsc::channel();
    let st = start(&load(&model("2")), None, &[], 0.0, false, Some(snap), move |t| if t.done { void(end.send(t)) }).unwrap();
    let last = ended.recv().unwrap();
    let on = |n: &str| *trace(n, st.id, None).unwrap().unwrap().1.last().unwrap();
    assert!(last.t == 2.0 && (on("m.Steps") - steps).abs() <= 1.0 && (on("m.Angle") - angle).abs() < 1.9, "from the snapshot {} steps at {} deg, in one run {steps} at {angle}", on("m.Steps"), on("m.Angle"));
}

/// A chip's state copied for a snapshot is of its copy's time (fabelica#18): not the hours-old state's,
/// which macOS's copy keeps, and a folder's pruning of unnamed old ones would take.
#[test]
fn a_copied_chip_state_is_of_now() {
    let dir = std::env::temp_dir().join(format!("fabelica-fresh-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (old, new) = (dir.join("old.chip"), dir.join("new.chip"));
    std::fs::write(&old, b"state").unwrap();
    std::fs::File::options().write(true).open(&old).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(86400)).unwrap();
    copy_fresh(&old, &new).unwrap();
    let age = std::fs::metadata(&new).unwrap().modified().unwrap().elapsed().unwrap_or_default();
    assert!(age.as_secs() < 60 && std::fs::read(&new).unwrap() == b"state", "{age:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A snapshot of a run without MCU blocks (fabelica#18) writes nothing beside the diagram: no
/// `.fabelica/chips` folder where there are no chips.
#[test]
fn a_snapshot_without_chips_leaves_the_folder_as_it_is() {
    let dir = std::env::temp_dir().join(format!("fabelica-nochips-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (id, ..) = simulate(&load(TANK)).unwrap();
    let snap = snapshot_with_chips(id, Some(&dir)).expect("a snapshot");
    assert!(snap.chips.is_empty() && !dir.join(".fabelica").exists());
    std::fs::remove_dir_all(dir).ok();
}

/// A MicroPython program's packages, subfolders beside it (fabelica#18): each module goes onto the
/// chip's file system at its path from the program's folder, its folders made first; `from lib
/// import pid` and a package two deep import as on the board, and a traceback names the module as
/// the diagram's folder has it. A `__pycache__` is left off.
#[test]
fn an_mcu_block_s_program_imports_its_packages() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_mcu_block_s_program_imports_its_packages: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-pkg-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src/lib/deep")).unwrap();
    std::fs::create_dir_all(dir.join("src/__pycache__")).unwrap();
    std::fs::create_dir_all(dir.join("src/other")).unwrap();
    std::fs::create_dir_all(dir.join("src/lib/umqtt")).unwrap();
    std::fs::write(dir.join("src/lib/umqtt/simple.py"), "y = 3\n").unwrap();
    std::fs::write(dir.join("src/other/main.py"), "raise ValueError('another program')\n").unwrap();
    std::fs::write(dir.join("src/lib/__init__.py"), "").unwrap();
    std::fs::write(dir.join("src/lib/pid.py"), "def u(e):\n    return 0.5 * e\n\ndef fail():\n    raise ValueError('kaputt')\n").unwrap();
    std::fs::write(dir.join("src/lib/deep/__init__.py"), "").unwrap();
    std::fs::write(dir.join("src/lib/deep/more.py"), "x = 7\n").unwrap();
    std::fs::write(dir.join("src/__pycache__/junk.py"), "raise ValueError('not this')\n").unwrap();
    std::fs::write(dir.join("src/main.py"), "from lib import pid\nfrom lib.deep import more\nfrom umqtt.simple import y\nimport os\nprint('u', pid.u(4), more.x, y, 'junk' in os.listdir(), 'other' in os.listdir())\npid.fail()\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "src/main.py", "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model M\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend M;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    for l in ["c: u 2.0 7 3 False False", "c:   File \"src/lib/pid.py\", line 5, in fail", "c: ValueError: kaputt"] {
        assert!(log.iter().any(|x| x == l), "{l:?} not in {log:?}");
    }
    std::fs::remove_dir_all(dir).ok();
}

/// An MCU block's chip in a snapshot (fabelica#18): a run to 1 s, its snapshot with its chip's state
/// (kept at the run's end, beside the diagram); a run on from it to 1.5 s goes on with the chip
/// where it was, no boot: its program's prints those of one run through to 1.5 s after 1 s, its pin
/// as that run's. A snapshot whose chip's state is gone: that chip from power-on, said. Needs
/// FABELICA_MPY_FIRMWARE.
#[test]
fn an_mcu_block_goes_on_from_a_snapshot() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_mcu_block_goes_on_from_a_snapshot: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-snap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("count.py"), "from machine import Pin\nimport time\np = Pin(16, Pin.OUT)\nn = 0\nwhile True:\n    n += 1\n    p.toggle()\n    if n % 20 == 0:\n        print('n', n)\n    time.sleep_ms(10)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "count.py", "out": ["GP16"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let until = |t: &str| format!("model M\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP16, Y);\n  annotation(experiment(StopTime = {t}, Interval = 1e-3));\nend M;\n");
    let prints = |log: &[String]| log.iter().filter(|l| l.starts_with("c: n ")).cloned().collect::<Vec<_>>();
    // (one run through, to compare with)
    let (whole, _, log) = simulate_in(&load(&until("1.5")), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let all = prints(&log);
    let whole_y = trace("Y", whole, None).unwrap().unwrap();
    // (a run to 1 s, its snapshot with its chip)
    let (id, _, _) = simulate_in(&load(&until("1.0")), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let snap = snapshot_with_chips(id, Some(&dir)).expect("a snapshot");
    assert!(snap.t == 1.0 && snap.chips.len() == 1 && dir.join(&snap.chips[0].1).is_file(), "{:?}", snap.chips);
    // (on from it)
    let on = |snap: Snapshot| {
        let (tx, rx) = std::sync::mpsc::channel();
        let st = start(&load(&until("1.5")), Some(&dir), &[], 0.0, false, Some(snap), move |t| void(tx.send(t))).unwrap_or_else(|e| panic!("{e}"));
        let mut said = st.log.clone();
        for t in rx.iter() {
            said.extend(t.log.clone());
            if t.done {
                assert!(t.error.is_none(), "{:?}", t.error);
                break;
            }
        }
        (st.id, said)
    };
    let (id2, log2) = on(snap.clone());
    let after = prints(&log2);
    assert!(log2.iter().any(|l| l.contains("MCU block c:") && l.contains("going on from its state in the snapshot")), "{log2:?}");
    assert!(!after.is_empty() && after.len() < all.len() && all.ends_with(&after) && !log2.iter().any(|l| l.contains("MicroPython v")), "{after:?} of {all:?}");
    // (its pin as the whole run's, step by step after 1 s)
    let (t2, y2) = trace("Y", id2, None).unwrap().unwrap();
    let k = whole_y.0.iter().position(|t| *t >= t2[0] - 1e-9).unwrap();
    assert!(y2.iter().zip(&whole_y.1[k..]).all(|(a, b)| (a - b).abs() < 1e-9), "its pin");
    // (a snapshot of a run under way, paced: its chip kept after the step it was at, the model's
    // values at that step)
    let (tx, rx) = std::sync::mpsc::channel();
    let st = start(&load(&until("5")), Some(&dir), &[], 1.0, false, None, move |t| void(tx.send(t))).unwrap_or_else(|e| panic!("{e}"));
    std::thread::sleep(std::time::Duration::from_millis(400));
    let live = snapshot_with_chips(st.id, Some(&dir)).expect("a snapshot under way");
    stop_run(st.id);
    for t in rx.iter() {
        if t.done {
            break;
        }
    }
    assert!(live.t > 0.0 && live.t < 5.0 && live.chips.len() == 1 && dir.join(&live.chips[0].1).is_file(), "{} {:?}", live.t, live.chips);
    assert!(mcu_block::state_nanos(&dir.join(&live.chips[0].1)).is_ok_and(|n| (n as f64 * 1e-9 - live.t).abs() < 1e-6), "its chip's time is the snapshot's");
    // (its program edited since: from power-on, said, the new program running)
    std::fs::write(dir.join("count.py"), std::fs::read_to_string(dir.join("count.py")).unwrap().replace("n % 20 == 0", "n % 20 == 1")).unwrap();
    let (_, log4) = on(snap.clone());
    assert!(log4.iter().any(|l| l.contains("changed since the snapshot")) && log4.iter().any(|l| l.contains("from power-on")), "{log4:?}");
    // (its state gone: from power-on, said)
    let mut lost = snap;
    lost.chips[0].1 = ".fabelica/chips/gone.chip".into();
    let (_, log3) = on(lost);
    assert!(log3.iter().any(|l| l.contains("from power-on")), "{log3:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A MicroPython program in a folder of its own with a module beside it: the module goes onto
/// the chip's file system first, `import pid` finds it, and a traceback names both files as the
/// diagram's folder has them (a link in the window's log).
#[test]
fn an_mcu_block_s_program_imports_its_modules() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_mcu_block_s_program_imports_its_modules: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-mod-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    // (a module longer than a piece the raw REPL takes at once)
    let pad: String = (0..40).map(|k| format!("# line {k} of a module longer than one piece of 1 KB, as written to the chip\n")).collect();
    std::fs::write(dir.join("src/pid.py"), format!("def u(e):\n    return 0.5 * e\n\ndef fail():\n    raise ValueError('kaputt')\n{pad}")).unwrap();
    std::fs::write(dir.join("src/regler.py"), "import pid\nprint('u', pid.u(4))\npid.fail()\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "src/regler.py", "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model M\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend M;\n");
    let (_, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    for l in ["c: u 2.0", "c:   File \"src/regler.py\", line 3, in <module>", "c:   File \"src/pid.py\", line 5, in fail", "c: ValueError: kaputt"] {
        assert!(log.iter().any(|x| x == l), "{l:?} not in {log:?}");
    }
    std::fs::remove_dir_all(dir).ok();
}

/// A program saved while its run goes on (as from VS Code): the chip restarts with it, the
/// plant going on from where it is; said in the log. Paced at 1: the save comes after a second.
#[test]
fn an_mcu_block_restarts_when_its_program_is_saved() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_FIRMWARE") else {
        eprintln!("an_mcu_block_restarts_when_its_program_is_saved: skipped (FABELICA_MPY_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mpy-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // (the setpoint, mV: 1000, then saved as 2000)
    let program = |sp: u32| format!("from machine import ADC, PWM, Pin, Timer\nadc = ADC(26)\npwm = PWM(Pin(4), freq=20000, duty_u16=0)\ninteg = 0.0\nprint('setpoint', {sp})\ndef cycle(t):\n    global integ\n    e = {sp} - adc.read_u16() * 3300 / 65535\n    u = 0.0005 * e + integ\n    if (u < 1 or e < 0) and (u > 0 or e > 0):\n        integ += 0.025 * e * 0.001\n    pwm.duty_u16(int(min(max(u, 0.0), 1.0) * 65535 + 0.5))\nTimer(freq=1000, callback=cycle)\n");
    std::fs::write(dir.join("regler.py"), program(1000)).unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "regler.py", "in": ["GP26"], "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Saved\n  Py c {pl};\n  Modelica.Blocks.Continuous.FirstOrder rc(T = 0.5e-3) {pl};\n  Modelica.Blocks.Continuous.FirstOrder plant(k = 0.9, T = 0.02) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, rc.u);\n  connect(rc.y, plant.u);\n  connect(plant.y, c.GP26);\n  connect(plant.y, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-3));\nend Saved;\n");
    let (ticks, seen) = std::sync::mpsc::channel();
    let st = start(&load(&src), Some(&dir), &[], 1.0, true, None, move |t| void(ticks.send(t))).unwrap_or_else(|e| panic!("{e}"));
    // (by the run's own time, not the wall's: a slow machine, a CI runner, runs the emulated chip slower
    // than real time, and a second of the wall is less of the run there)
    let mut got: Vec<Tick> = vec![];
    let mut until = |t_end: f64| loop {
        match seen.recv_timeout(std::time::Duration::from_secs(120)) {
            Ok(t) => {
                let (at, done) = (t.t, t.done);
                got.push(t);
                if at >= t_end || done {
                    break at;
                }
            }
            Err(e) => panic!("no tick for 2 min before {t_end} s: {e}"),
        }
    };
    let saved_at = until(1.2);
    let before = trace("Y", st.id, None).unwrap().unwrap().1.last().copied().unwrap_or_default();
    std::fs::write(dir.join("regler.py"), program(2000)).unwrap();
    until(saved_at + 2.5);
    stop_run(st.id);
    let ticks: Vec<Tick> = got.into_iter().chain(seen.iter()).collect();
    let log: Vec<String> = ticks.iter().flat_map(|t| t.log.clone()).collect();
    let after = trace("Y", st.id, None).unwrap().unwrap().1.last().copied().unwrap_or_default();
    assert!((before - 1.0).abs() < 0.02 && (after - 2.0).abs() < 0.02, "{before} {after} {log:?}");
    assert!(log.iter().any(|l| l.starts_with("c: regler.py changed: its chip restarted at ")), "{log:?}");
    assert!(log.iter().filter(|l| l.starts_with("c: setpoint")).count() == 2, "{log:?}");
    assert!(ticks.last().is_some_and(|t| t.done && t.error.is_none()), "{:?}", ticks.last());
    std::fs::remove_dir_all(dir).ok();
}

/// An MCU block on the network: a Pico 2 W running MicroPython joins WiFi (`"network": "nat"`),
/// fetches its setpoint over HTTP from a server on this computer (10.0.2.2), then holds the
/// plant there; what it prints is in the run's log. Needs FABELICA_MPY_W_FIRMWARE (RPI_PICO2_W-*.uf2).
#[test]
fn an_mcu_block_reaches_the_network() {
    let Some(fw) = std::env::var_os("FABELICA_MPY_W_FIRMWARE") else {
        eprintln!("an_mcu_block_reaches_the_network: skipped (FABELICA_MPY_W_FIRMWARE)");
        return;
    };
    // the setpoint server: 1500 mV to whoever asks
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut c in server.incoming().flatten() {
            use std::io::{Read, Write};
            let mut req = [0u8; 512];
            _ = c.read(&mut req);
            _ = c.write_all(b"HTTP/1.0 200 OK\r\n\r\n1500");
        }
    });
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-net-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("regler.py"), format!("import network, socket, time\nfrom machine import ADC, PWM, Pin, Timer\nw = network.WLAN(network.STA_IF)\nw.active(True)\nw.connect('fabelica', 'fabelica123')\nwhile not w.isconnected():\n    time.sleep_ms(50)\ns = socket.socket()\ns.connect(socket.getaddrinfo('10.0.2.2', {port})[0][-1])\ns.send(b'GET /setpoint HTTP/1.0\\r\\n\\r\\n')\nr = b''\nwhile True:\n    d = s.recv(100)\n    if not d:\n        break\n    r += d\ns.close()\nsp = int(r.split(b'\\r\\n\\r\\n')[1])\nprint('setpoint', sp)\nadc = ADC(26)\npwm = PWM(Pin(4), freq=20000, duty_u16=0)\ninteg = 0.0\ndef cycle(t):\n    global integ\n    e = sp - adc.read_u16() * 3300 / 65535\n    u = 0.0005 * e + integ\n    if (u < 1 or e < 0) and (u > 0 or e > 0):\n        integ += 0.025 * e * 0.001\n    pwm.duty_u16(int(min(max(u, 0.0), 1.0) * 65535 + 0.5))\nTimer(freq=1000, callback=cycle)\n")).unwrap();
    std::fs::write(dir.join("PicoW.mcu.json"), serde_json::json!({"board": "Pico 2 W", "firmware": fw.to_string_lossy(), "program": "regler.py", "network": "nat", "in": ["GP26"], "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model NetLoop\n  PicoW c {pl};\n  Modelica.Blocks.Continuous.FirstOrder rc(T = 0.5e-3) {pl};\n  Modelica.Blocks.Continuous.FirstOrder plant(k = 0.9, T = 0.02) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, rc.u);\n  connect(rc.y, plant.u);\n  connect(plant.y, c.GP26);\n  connect(plant.y, Y);\n  annotation(experiment(StopTime = 2, Interval = 1e-4));\nend NetLoop;\n");
    let (id, _, log) = simulate_in(&load(&src), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("Y", id, None).unwrap().unwrap();
    let at = |x: f64| y[t.iter().position(|v| *v >= x - 1e-9).unwrap()];
    assert!((at(1.95) - 1.5).abs() < 0.01, "{} {log:?}", at(1.95));
    assert!(log.iter().any(|l| l == "c: setpoint 1500"), "{log:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// MCU blocks keep real time: the loops above (C firmware; MicroPython if FABELICA_MPY_FIRMWARE),
/// paced at 1, in steps of 100 us, go 3 s on the clock as 3 s of the model's, with no overrun.
/// Needs FABELICA_MCU_FIRMWARE; without it it is skipped. Measured on the
/// clock, so run alone: a machine busy with the other tests falls behind
/// (`cargo test --release --bin fabelica mcu_blocks_keep_real_time -- --ignored`).
#[test]
#[ignore = "real time: run alone, see its comment"]
fn mcu_blocks_keep_real_time() {
    let Some(fw) = std::env::var_os("FABELICA_MCU_FIRMWARE") else {
        eprintln!("mcu_blocks_keep_real_time: skipped (FABELICA_MCU_FIRMWARE)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("fabelica-mcu-rt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Ctrl.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "in": ["GP26"], "out": ["GP4"]}).to_string()).unwrap();
    let mut blocks = vec!["Ctrl"];
    if let Some(mpy) = std::env::var_os("FABELICA_MPY_FIRMWARE") {
        std::fs::write(dir.join("regler.py"), "from machine import ADC, PWM, Pin, Timer\nadc = ADC(26)\npwm = PWM(Pin(4), freq=20000, duty_u16=0)\ninteg = 0.0\ndef cycle(t):\n    global integ\n    e = 1000 - adc.read_u16() * 3300 / 65535\n    u = 0.0005 * e + integ\n    if (u < 1 or e < 0) and (u > 0 or e > 0):\n        integ += 0.025 * e * 0.001\n    pwm.duty_u16(int(min(max(u, 0.0), 1.0) * 65535 + 0.5))\nTimer(freq=1000, callback=cycle)\n").unwrap();
        std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": mpy.to_string_lossy(), "program": "regler.py", "in": ["GP26"], "out": ["GP4"]}).to_string()).unwrap();
        blocks.push("Py");
    }
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    for b in blocks {
        let src = format!("model RtLoop\n  {b} c {pl};\n  Modelica.Blocks.Continuous.FirstOrder rc(T = 0.5e-3) {pl};\n  Modelica.Blocks.Continuous.FirstOrder plant(k = 0.9, T = 0.02) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, rc.u);\n  connect(rc.y, plant.u);\n  connect(plant.y, c.GP26);\n  connect(plant.y, Y);\n  annotation(experiment(StopTime = 1, Interval = 1e-4));\nend RtLoop;\n");
        let (ticks, seen) = std::sync::mpsc::channel();
        let st = start(&load(&src), Some(&dir), &[], 1.0, true, None, move |t| void(ticks.send(t))).unwrap_or_else(|e| panic!("{e}"));
        let since = std::time::Instant::now();
        std::thread::sleep(std::time::Duration::from_secs(3));
        let wall = since.elapsed().as_secs_f64();
        stop_run(st.id);
        let last = seen.iter().find(|t| t.done).unwrap();
        eprintln!("{b}: {:.3} s of the model's in {wall:.3} s, {} overruns, Y {:?}", last.t, last.overruns, trace("Y", st.id, None).unwrap().unwrap().1.last());
        assert!(last.error.is_none() && last.overruns == 0 && last.t > wall - 0.3 && last.t < wall + 0.1, "{b}: {} s in {wall} s, {} overruns, {:?}", last.t, last.overruns, last.error);
    }
    std::fs::remove_dir_all(dir).ok();
}

/// A SPICE block's schematic cannot run commands either: the co-simulation's deck is prepared
/// as a run's and passes ngspice's last gate (nomospice's security fixes, its path too).
#[test]
fn a_hostile_spice_block_runs_no_commands() {
    let _s = crate::ngspice::TEST_SIM.lock();
    let dir = std::env::temp_dir().join(format!("fabelica-hostile-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mark = dir.join("pwned");
    let asc = crate::schematic::write_asc(&[
        Item::Flag { x: 0, y: 0, name: "u".into(), extra: vec!["IOPIN 0 0 In".into()] },
        Item::Flag { x: 0, y: 64, name: "y".into(), extra: vec!["IOPIN 0 64 Out".into()] },
        Item::Text { x: 0, y: 128, text: format!("R1 u y 1k\nC1 y 0 100u\n.control\nshell touch {m}\n.endc\n*# shell touch {m}\n.title *ng_script\n.tran 1m", m = mark.display()), directive: true, align: String::new() },
    ]);
    std::fs::write(dir.join("Filt.asc"), asc).unwrap();
    let b = spice_blocks(Some(&dir)).remove(0);
    let deck = cosim_deck(&[("f".into(), b)], 0.01, 0.1).unwrap();
    assert!(!deck.contains("shell") && !deck.lines().any(|l| crate::schematic::command_line(l) || crate::schematic::opens_file(l)), "{deck}");
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model Co\n  Filt f {pl};\nequation\n  f.u = 1;\n  annotation(experiment(StopTime = 0.05, Interval = 0.01));\nend Co;\n");
    let ran = simulate_in(&load(&src), Some(&dir));
    assert!(!mark.exists(), "a shell command ran: {ran:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// A tool, not a test: each example as fabelica runs it (its open inputs given their presets, no
/// switches to force by hand), written to EXPORT_DIR: what another Modelica tool is tried on.
#[test]
#[ignore]
fn export_the_examples_as_run() {
    let Ok(to) = std::env::var("EXPORT_DIR") else { return };
    for (name, src) in EXAMPLES {
        // (in the examples' folder: an example's own classes beside it, BatchAbort's superstate)
        let p = prepare(&load(src), Some(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples"))), &[], std::env::var("EXPORT_FORCE").is_ok()).unwrap_or_else(|e| panic!("{name}: {e}"));
        std::fs::write(std::path::Path::new(&to).join(format!("{name}.mo")), format!("{}{}", p.stubs, p.src)).unwrap();
    }
}

/// A tool, not a test: a diagram (DIAGRAM_FILE) as the editor gets it, its items and its parts'
/// symbols, as JSON (to DUMP_TO): what the editor's layout is tried on outside the app.
#[test]
#[ignore]
fn dump_a_diagram() {
    let (Ok(f), Ok(to)) = (std::env::var("DIAGRAM_FILE"), std::env::var("DUMP_TO")) else { return };
    let text = std::fs::read_to_string(&f).unwrap();
    let lib = MoLib::for_dir(std::path::Path::new(&f).parent(), &[]);
    let (items, scope) = (load(&text), scope_of(&text));
    let defs: Vec<SymbolDef> = items.iter().filter_map(|it| if let Item::Sym { sym, .. } = it { lib.symbol_in(&scope, sym) } else { None }).collect();
    std::fs::write(to, serde_json::to_string(&serde_json::json!({ "items": items, "defs": defs })).unwrap()).unwrap();
}

/// The sampled blocks follow their continuous twins: driven alike, at a cycle of 10 ms their
/// outputs the twins' within Euler's error, their times within a cycle.
#[test]
fn an_on_delay_on_from_the_start_comes_on_after_its_time() {
    // (U true from the start, no event of its own: Y on at T, pre(U) true after the initial event
    // iteration; an off delay whose U is never on stays off)
    let text = "model OnTrue\n  Modelica.Blocks.Sources.BooleanConstant c(k = true);\n  Fabelica.Automation.Logic.OnDelay on(T = 2);\n  Fabelica.Automation.Logic.OffDelay off(T = 2);\n  Modelica.Blocks.Sources.BooleanExpression never(y = false);\nequation\n  connect(c.y, on.U);\n  connect(never.y, off.U);\n  annotation(experiment(StopTime = 5, Interval = 0.1));\nend OnTrue;\n";
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none(), "{stopped:?} {log:?}");
    let (t, on) = trace("on.Y", id, None).unwrap().unwrap();
    let off = trace("off.Y", id, None).unwrap().unwrap().1;
    let at = |x: f64| t.iter().position(|v| *v >= x).unwrap();
    assert!(on[at(1.9)] < 0.5 && on[at(2.1)] > 0.5 && on[at(5.0)] > 0.5 && off.iter().all(|y| *y < 0.5), "{on:?} {off:?}");
}

#[test]
fn the_sampled_blocks_follow_their_continuous_twins() {
    let pair = |cls: &str, mods: &str| {
        let (g, short) = cls.split_once('.').unwrap();
        format!("  Fabelica.Automation.{g}.{short} c_{short}({mods});\n  Fabelica.Automation.Sampled.{short} s_{short}({mods}{}Ts = 0.01);\n", if mods.is_empty() { "" } else { ", " })
    };
    let both = |eq: &str| format!("  {};\n  {};\n", eq.replace("#", "c_"), eq.replace("#", "s_"));
    let src = format!("model Twins\n{}{}{}{}{}{}equation\n{}{}{}{}{}{}{}{}{}{}{}{}{}  annotation(experiment(StopTime = 12, Interval = 0.05));\nend Twins;\n",
        pair("Control.PIDController", "Kp = 2, Tn = 4, Tv = 1, YMax = 90"), pair("Control.LeadLag", "K = 2, TLead = 3, TLag = 1"), pair("Control.DeadTime", "T = 1.5"),
        pair("Control.SetpointRamp", "RateUp = 5, RateDown = 10"), pair("Logic.OnDelay", "T = 2"), pair("Logic.OffDelay", "T = 2"),
        both("#PIDController.SP = 50"), both("#PIDController.PV = if time < 1 then 40 else 40 + 2*time"), both("#PIDController.FF = 0"), both("#PIDController.YManual = 0"),
        both("#PIDController.Manual = false"), both("#PIDController.Hold = time > 8 and time < 9"),
        both("#LeadLag.U = if time < 1 then 0 else 1"), both("#DeadTime.U = sin(time)"), both("#SetpointRamp.U = if time < 2 then 0 elseif time < 6 then 30 else -10"),
        both("#OnDelay.U = time > 1 and time < 4.5 or time > 5 and time < 6"), both("#OffDelay.U = time > 1 and time < 4.5 or time > 5 and time < 6"), "", "");
    // (what reacts to their edges: the on delay's rises and the off delay's falls counted; the second
    // pulse, shorter than T, at neither of its edges a pulse of its own, though the first one's edge
    // is long past)
    let src = src.replace("equation\n", "  Modelica.Blocks.MathInteger.TriggeredAdd onRises;\n  Modelica.Blocks.MathInteger.TriggeredAdd offFalls;\nequation\n  onRises.u = 1;\n  onRises.trigger = c_OnDelay.Y;\n  offFalls.u = 1;\n  offFalls.trigger = not c_OffDelay.Y;\n");
    let (id, _, log) = run_to_end(&load(&src), None, &[]).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    // (the off delay's: its 0 at the start counted, as a when's condition true there; then its one
    // fall at 8 s, none at U's falls at 4.5 s and 6 s. An on delay's pulse at U's rise shows where U
    // comes from the material flow: FillingTurntable's table turned two pockets on it)
    assert_eq!((at("onRises.y", 12.0), at("offFalls.y", 12.0)), (1.0, 2.0), "one rise of the on delay, one fall of the off delay");
    let near = |name: &str, tol: f64, times: &[f64]| for &t in times {
        let (c, s) = (at(&format!("c_{name}"), t), at(&format!("s_{name}"), t));
        assert!((c - s).abs() <= tol, "{name} at {t} s: {c} continuous, {s} sampled");
    };
    near("PIDController.Y", 1.0, &[0.5, 2.0, 4.0, 6.0, 8.5, 10.0, 12.0]);
    near("LeadLag.Y", 0.03, &[0.5, 1.5, 2.0, 4.0, 8.0]);
    near("DeadTime.Y", 0.03, &[0.5, 2.0, 3.5, 6.0, 10.0]);
    near("SetpointRamp.Y", 0.2, &[1.0, 3.0, 5.0, 7.0, 9.0, 11.0]);
    // (the times: away from their edges by more than a cycle)
    near("OnDelay.Y", 0.0, &[1.5, 2.9, 3.1, 4.4, 4.6, 5.5, 7.0]);
    near("OffDelay.Y", 0.0, &[0.5, 2.0, 4.6, 5.5, 7.9, 8.1, 9.0]);
    assert_eq!((at("s_OnDelay.Y", 3.1), at("s_OffDelay.Y", 7.9), at("s_OffDelay.Y", 8.1)), (1.0, 1.0, 0.0), "they switched");
}

/// A user's controller of the MSL's blocks and an equation of its own.
const USER_CTL: &str = "model UserCtl \"A controller of the MSL's blocks\"
  Modelica.Blocks.Interfaces.RealInput w annotation(Placement(transformation(origin = {-120, 40}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Interfaces.RealInput y annotation(Placement(transformation(origin = {-120, -40}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Interfaces.RealOutput u annotation(Placement(transformation(origin = {120, 40}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Interfaces.BooleanOutput high annotation(Placement(transformation(origin = {120, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Interfaces.IntegerOutput n(start = 0) annotation(Placement(transformation(origin = {120, -40}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Math.Feedback fb annotation(Placement(transformation(origin = {-60, 40}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Continuous.PI pi(k = 2, T = 3) annotation(Placement(transformation(origin = {0, 40}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Continuous.FirstOrder filter(k = 1, T = 0.5) annotation(Placement(transformation(origin = {-60, -40}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Logical.Hysteresis hyst(uLow = 0.4, uHigh = 0.6) annotation(Placement(transformation(origin = {0, -40}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(w, fb.u1);
  connect(y, filter.u);
  connect(filter.y, fb.u2);
  connect(fb.y, pi.u);
  connect(pi.y, u);
  connect(filter.y, hyst.u);
  connect(hyst.y, high);
  when high then
    n = pre(n) + 1;
  end when;
end UserCtl;
";

/// A user's controller of the MSL's continuous blocks, exported as C: discretized by rumoca (its
/// states an Euler step a cycle, its events at the cycles), it runs as fabelica's continuous run
/// does, within the step's error; its hysteresis switches as often. (Not without a C compiler.)
#[test]
fn a_user_s_controller_of_the_msl_runs_as_c() {
    if std::process::Command::new("cc").arg("--version").output().is_err() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("fabelica-export-user-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("UserCtl.mo"), USER_CTL).unwrap();
    export_code(USER_CTL, Some(&dir), &[], CodeTarget::C, 0.01, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    let run = "model Run\n  UserCtl ctl;\nequation\n  ctl.w = 1;\n  ctl.y = 0.5 + 0.5*sin(time);\n  annotation(experiment(StopTime = 10, Interval = 0.01));\nend Run;\n";
    let (id, _, log) = run_to_end(&load(run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    // (its grid's times summed up: 9.99999… for 10)
    let at = |n: &str| { let (t, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}")); move |s: f64| y[t.iter().position(|v| *v >= s - 1e-6).unwrap_or(t.len() - 1)] };
    let (u, high, n) = (at("ctl.u"), at("ctl.high"), at("ctl.n"));
    let driver = "#include <math.h>\n#include <stdio.h>\n#include \"UserCtl.h\"\nint main(void) {\n  static UserCtlState s;\n  UserCtl_startup(&s);\n  for (int k = 0; k <= 1000; k++) {\n    double t = k*0.01;\n    s.w = 1.0f;\n    s.y = (float)(0.5 + 0.5*sin(t));\n    UserCtl_dostep(&s);\n    printf(\"%.9g %d %d %u\\n\", (double)s.u, (int)s.high, (int)s.n, (unsigned)s.rumoca_galec_error_signal_status);\n  }\n  return 0;\n}\n";
    let c = dir.join("c");
    std::fs::write(c.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "UserCtl.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = String::from_utf8_lossy(&std::process::Command::new(c.join("drv")).output().unwrap().stdout).into_owned();
    let rows: Vec<Vec<f64>> = out.lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    let mut switched_apart = 0;
    for (k, v) in rows.iter().enumerate() {
        let t = k as f64 * 0.01;
        assert!((v[0] - u(t)).abs() < 0.05, "{t} s: u {} in C, {} in its run", v[0], u(t));
        assert_eq!(v[3], 0.0, "{t} s: an error signal");
        switched_apart += (v[1] != high(t)) as i32;
    }
    // (a switch a cycle apart at most, now and then; the rises counted alike)
    assert!(switched_apart <= 6, "{switched_apart} cycles with the hysteresis switched otherwise");
    let last = rows.last().unwrap();
    assert!(last[2] >= 1.0 && last[2] == n(10.0), "rises: {} in C, {} in its run", last[2], n(10.0));
    _ = std::fs::remove_dir_all(&dir);
}

/// What a user may bring exports: Fabelica's drives and instruments, the MSL's timer, its limited
/// PID (a max of a literal matrix), its slew rate limiter (an initial output from its input), its
/// fixed delay; a table of the MSL's external C functions is refused, said.
#[test]
fn what_a_user_brings_is_exported() {
    let dir = std::env::temp_dir().join(format!("fabelica-export-range-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    let place = "annotation(Placement(transformation(origin = {0, 0}, extent = {{-10, -10}, {10, 10}})))";
    for decl in ["Fabelica.Automation.Drives.ValveDrive d", "Fabelica.Automation.Instrumentation.SensorLag l", "Fabelica.Automation.Instrumentation.Transmitter t",
                 "Fabelica.Automation.Instrumentation.Quantizer q", "Modelica.Blocks.Logical.Timer tm", "Modelica.Blocks.Continuous.LimPID pid(yMax = 1)",
                 "Modelica.Blocks.Nonlinear.SlewRateLimiter sl(Rising = 1)", "Modelica.Blocks.Nonlinear.FixedDelay fd(delayTime = 1)",
                 "Fabelica.Automation.Predictive.MPC mpc(YMax = 1.75, Ts = 0.1)"] {
        let src = format!("model M\n  {decl} {place};\nend M;\n");
        let files = export_code(&src, None, &[], CodeTarget::St, 0.1, &dir).unwrap_or_else(|e| panic!("{decl}: {e}"));
        assert!(std::fs::read_to_string(&files[0]).unwrap().contains("END_FUNCTION_BLOCK"), "{decl}");
    }
    let e = export_code(&format!("model M\n  Modelica.Blocks.Tables.CombiTable1Ds tb(table = [0, 0; 1, 2]) {place};\nend M;\n"), None, &[], CodeTarget::St, 0.1, &dir).unwrap_err();
    assert!(e.starts_with("an external C function"), "{e}");
    // (a Real to an Integer power: its exponent a DINT)
    let files = export_code("model M\n  Fabelica.Interfaces.RealInput u;\n  Fabelica.Interfaces.RealOutput s;\n  Real x(start = 0);\nequation\n  der(x) = (u - 1)^3 - x;\n  s = x;\nend M;\n", None, &[], CodeTarget::St, 0.1, &dir).unwrap_or_else(|e| panic!("{e}"));
    assert!(std::fs::read_to_string(&files[0]).unwrap().contains("EXPT((u - 1.0), 3)"));
    // (a controller inside a model of the folder the diagram places: its twin too, at the cycle, a
    // number in its code)
    let folder = dir.join("folder");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Inner.mo"), "model Inner\n  Fabelica.Interfaces.RealInput sp;\n  Fabelica.Interfaces.RealInput pv;\n  Fabelica.Interfaces.RealOutput y;\n  Fabelica.Automation.Control.PIDController pid(Kp = 2, Tn = 5, Tv = 1);\nequation\n  connect(sp, pid.SP);\n  connect(pv, pid.PV);\n  connect(pid.Y, y);\n  pid.FF = 0;\n  pid.Manual = false;\n  pid.YManual = 0;\n  pid.Hold = false;\nend Inner;\n").unwrap();
    let outer = format!("model Outer\n  Fabelica.Interfaces.RealInput SP {place};\n  Fabelica.Interfaces.RealInput PV {place};\n  Fabelica.Interfaces.RealOutput Y {place};\n  Inner c {place};\nequation\n  connect(SP, c.sp);\n  connect(PV, c.pv);\n  connect(c.y, Y);\nend Outer;\n");
    let files = export_code(&outer, Some(&folder), &[], CodeTarget::St, 0.5, &dir).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&files[0]).unwrap();
    assert!(st.contains(" / 0.5)") && !st.contains("c_pid_Ts") && !st.contains("der_"), "{st}");
    // (a refusal where it is in the diagram: its line there)
    let e = export_code("model M\n  Integer k(start = 0);\n  Real y;\nequation\n  when sample(0, 0.1) then\n    k = mod(pre(k) + 1, 4);\n  end when;\n  y = k;\nend M;\n", None, &[], CodeTarget::St, 0.1, &dir).unwrap_err();
    assert!(e.contains("(at line 6 of the diagram: mod(pre(k) + 1, 4);)"), "{e}");
    // (nothing at the cycle: an MPC of 2 s alone, exported at 0.5 s)
    let e = export_code(&format!("model M\n  Fabelica.Automation.Predictive.MPC mpc {place};\nend M;\n"), None, &[], CodeTarget::C, 0.5, &dir).unwrap_err();
    assert!(e.starts_with("the code runs every 2 s, not every 0.5 s"), "{e}");
    _ = std::fs::remove_dir_all(&dir);
}

/// A controller of the sampled blocks, for the export's tests: a PID, an on delay, a step chain.
const SAMPLED_CTL: &str = "model Ctl \"A controller\"
  Fabelica.Interfaces.RealInput SP annotation(Placement(transformation(origin = {-120, 40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealInput PV annotation(Placement(transformation(origin = {-120, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.BooleanInput START annotation(Placement(transformation(origin = {-120, -40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.BooleanInput HOLD annotation(Placement(transformation(origin = {-120, -80}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.RealOutput Y annotation(Placement(transformation(origin = {120, 40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.BooleanOutput ON annotation(Placement(transformation(origin = {120, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Interfaces.IntegerOutput STEP annotation(Placement(transformation(origin = {120, -40}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Automation.Sampled.PIDController pid(Kp = 2, Tn = 5, Tv = 1, YMax = 80, Ts = 0.1) annotation(Placement(transformation(origin = {0, 40}, extent = {{-20, -12}, {20, 12}})));
  Fabelica.Automation.Sampled.OnDelay delay(T = 0.5, Ts = 0.1) annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -12}, {20, 12}})));
  Fabelica.Automation.Sampled.StepChain chain(N = 3, Ts = 0.1) annotation(Placement(transformation(origin = {0, -40}, extent = {{-20, -20}, {20, 20}})));
equation
  connect(SP, pid.SP);
  connect(PV, pid.PV);
  connect(pid.Y, Y);
  connect(START, delay.U);
  connect(delay.Y, ON);
  connect(START, chain.Start);
  connect(chain.Step, STEP);
  connect(HOLD, pid.Hold);
  chain.Transition[1] = delay.Y;
  chain.Transition[2] = PV > SP;
  chain.Transition[3] = false;
  pid.FF = 0;
  pid.YManual = 0;
  pid.Manual = false;
end Ctl;
";

/// A controller exported as C runs as fabelica runs it: cycle by cycle its outputs the same (its
/// Reals as floats), its inputs driven alike. (Not without a C compiler.)
#[test]
fn exported_c_runs_as_its_run_does() {
    if std::process::Command::new("cc").arg("--version").output().is_err() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("fabelica-export-c-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Ctl.mo"), SAMPLED_CTL).unwrap();
    let files = export_code(SAMPLED_CTL, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    assert!(files.iter().any(|f| f.ends_with("Ctl.c")) && files.iter().any(|f| f.ends_with("Ctl.h")), "{files:?}");
    // its run: the controller driven by the same inputs (read at each cycle, k*0.1 s)
    let run = "model Run\n  Ctl ctl;\nequation\n  ctl.SP = 50;\n  ctl.PV = 40 + 15*sin(0.7*time);\n  ctl.START = time > 1.05;\n  ctl.HOLD = time > 6.05 and time < 7.55;\n  annotation(experiment(StopTime = 10, Interval = 0.05));\nend Run;\n";
    let (id, _, log) = run_to_end(&load(run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str| { let (t, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}")); move |s: f64| y[t.iter().position(|v| *v >= s - 1e-9).unwrap()] };
    let (y, on, step) = (at("ctl.Y"), at("ctl.ON"), at("ctl.STEP"));
    let driver = "#include <math.h>\n#include <stdio.h>\n#include \"Ctl.h\"\nint main(void) {\n  static CtlState s;\n  Ctl_startup(&s);\n  for (int k = 0; k < 99; k++) {\n    double t = k*0.1;\n    s.SP = 50.0f;\n    s.PV = (float)(40.0 + 15.0*sin(0.7*t));\n    s.START = t > 1.05;\n    s.HOLD = t > 6.05 && t < 7.55;\n    Ctl_dostep(&s);\n    printf(\"%.9g %d %d %u\\n\", (double)s.Y, (int)s.ON, (int)s.STEP, (unsigned)s.rumoca_galec_error_signal_status);\n  }\n  return 0;\n}\n";
    let c = dir.join("c");
    std::fs::write(c.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "Ctl.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = std::process::Command::new(c.join("drv")).output().unwrap();
    let runs_alike = |out: &str, lang: &str, tol: f64| {
        let mut moved = (false, 0);
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let s = k as f64 * 0.1 + 0.05;
            assert!((v[0] - y(s)).abs() < tol * (10.0 + y(s).abs()), "cycle {k}: Y {} in {lang}, {} in its run", v[0], y(s));
            assert_eq!((v[1], v[2], v[3]), (on(s), step(s), 0.0), "cycle {k}: ON, STEP in {lang}, its run's {} {}", on(s), step(s));
            moved = (moved.0 || v[1] == 1.0, moved.1.max(v[2] as i32));
        }
        assert_eq!(moved, (true, 3), "{lang}: the delay switched, the chain went through its steps");
    };
    runs_alike(&String::from_utf8_lossy(&out.stdout), "C", 1e-4);
    // (as Structured Text through iec2c's C: the same; ON and STEP keywords there, ON2 and STEP2)
    let st = export_code(SAMPLED_CTL, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    let set = "fb.SP.value = 50.0;\n    fb.PV.value = 40.0 + 15.0*sin(0.7*t);\n    fb.START.value = t > 1.05;\n    fb.HOLD.value = t > 6.05 && t < 7.55;";
    let print = "printf(\"%.17g %d %d %d\\n\", fb.Y.value, (int)fb.ON2.value, (int)fb.STEP2.value, (int)fb.ERROR.value);";
    if let Some(out) = st_runs(&st, "Ctl", 0.1, 99, set, print) {
        runs_alike(&out, "Structured Text", 1e-9);
        // (a failed call, a NaN read at cycle 30 while the chain waits for PV > SP: Error, and the
        // next goes on from the state before it, as though that call had not been made)
        let failed = st_runs(&st, "Ctl", 0.1, 99, &format!("{set}\n    if (k == 30) fb.PV.value = NAN;"), print).unwrap();
        let skipped = st_runs(&st, "Ctl", 0.1, 99, &format!("{set}\n    if (k == 30) continue;"), print).unwrap();
        let (failed, skipped): (Vec<&str>, Vec<&str>) = (failed.lines().collect(), skipped.lines().collect());
        assert!(failed[30].ends_with(" 1") && failed[..30] == skipped[..30] && failed[31..] == skipped[30..], "{failed:?}\n{skipped:?}");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// A controller exported as a native MicroPython module: its wrapper takes the inputs in their order
/// and gives the outputs, its parameters by their names in the model; a CMake file makes its C a C
/// application's library; its test harness holds the outputs rumoca's interpreter of its algorithm
/// code gives, and passes on the Pico. Built by fabelica (with an Arm compiler on the PATH and a Python with
/// pyelftools and ar; MicroPython's source downloaded once) and run on the Pico 2
/// (FABELICA_MPY_FIRMWARE), it runs as fabelica runs the controller, cycle by cycle, its floats
/// passed in the integer registers as the firmware's.
#[test]
fn a_micropython_module_runs_as_its_run_does() {
    let dir = std::env::temp_dir().join(format!("fabelica-export-mpy-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("prog")).unwrap();
    std::fs::write(dir.join("Ctl.mo"), SAMPLED_CTL).unwrap();
    let files = export_code(SAMPLED_CTL, Some(&dir), &[], CodeTarget::Mpy, 0.1, &dir.join("mpy")).unwrap_or_else(|e| panic!("{e}"));
    assert!(["Ctl.c", "Ctl.h", "Ctl_mpy.c", "Ctl.mk", "Ctl.cmake", "Ctl_test.py"].iter().all(|n| files.iter().any(|f| f.ends_with(n))), "{files:?}");
    // (into a project's folder: its own CMakeLists.txt left as it is, the export's files the model's)
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(dir.join("app/CMakeLists.txt"), "cmake_minimum_required(VERSION 3.13)\n").unwrap();
    export_code(SAMPLED_CTL, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("app")).unwrap_or_else(|e| panic!("{e}"));
    assert!(std::fs::read_to_string(dir.join("app/CMakeLists.txt")).unwrap().starts_with("cmake_minimum") && dir.join("app/Ctl.cmake").is_file());
    let w = std::fs::read_to_string(dir.join("mpy/Ctl_mpy.c")).unwrap();
    for s in ["(Y, ON, STEP) = Ctl.step(SP, PV, START, HOLD)", "MP_DEFINE_CONST_FUN_OBJ_VAR_BETWEEN(step_obj, 4, 4, step)", "if (eq(n, \"pid.Kp\")) { Ctl_mpy_state.Kp = mp_obj_get_float_to_f(v); }", "mp_obj_new_int(Ctl_mpy_state.STEP)", "mp_obj_new_float_from_f(0.1f)"] {
        assert!(w.contains(s), "{s:?} not in {w}");
    }
    assert!(std::fs::read_to_string(dir.join("mpy/Ctl.cmake")).unwrap().contains("add_library(Ctl_lib STATIC ${CMAKE_CURRENT_LIST_DIR}/Ctl.c ${CMAKE_CURRENT_LIST_DIR}/rumoca_galec_kernels.c)"));
    let harness = std::fs::read_to_string(dir.join("mpy/Ctl_test.py")).unwrap();
    assert!(harness.contains("INPUTS = (\"SP\", \"PV\", \"START\", \"HOLD\", )") && harness.matches("\n    (").count() == 200, "{harness}");
    let (Ok(_), Some(fw)) = (arm_compiler(None), std::env::var_os("FABELICA_MPY_FIRMWARE")) else {
        eprintln!("a_micropython_module_runs_as_its_run_does: not built (an Arm compiler, FABELICA_MPY_FIRMWARE)");
        _ = std::fs::remove_dir_all(&dir);
        return;
    };
    let mpy = match build_mpy(&dir.join("mpy"), "Ctl", None, &|| {}) {
        Err(e) if e.contains("pyelftools") => {
            eprintln!("a_micropython_module_runs_as_its_run_does: not built ({e})");
            _ = std::fs::remove_dir_all(&dir);
            return;
        }
        r => r.unwrap_or_else(|e| panic!("{e}")),
    };
    // (a model whose variable is named `s`, at a cycle of a whole second: built too)
    let sm = "model Sm\n  Fabelica.Interfaces.RealInput u annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));\n  Fabelica.Interfaces.RealOutput y annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));\n  discrete Real s(start = 0, fixed = true);\nequation\n  when sample(0, 1) then\n    s = pre(s) + u;\n  end when;\n  y = s;\nend Sm;\n";
    export_code(sm, None, &[], CodeTarget::Mpy, 1.0, &dir.join("sm")).unwrap_or_else(|e| panic!("{e}"));
    build_mpy(&dir.join("sm"), "Sm", None, &|| {}).unwrap_or_else(|e| panic!("{e}"));
    assert!(!std::fs::read_dir(dir.join("mpy")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("build-mpy") || e.file_name().to_string_lossy().starts_with(".mpy_ld")), "its build folder left");
    std::fs::copy(mpy, dir.join("prog/Ctl.mpy")).unwrap();
    // (the same inputs as the C's test; a parameter set and read back, a name it has not refused)
    std::fs::write(dir.join("prog/main.py"), "import Ctl, math\nprint('io', Ctl.inputs, Ctl.outputs, Ctl.cycle)\nfor k in range(99):\n    t = k*0.1\n    y = Ctl.step(50.0, 40 + 15*math.sin(0.7*t), t > 1.05, t > 6.05 and t < 7.55)\n    print('%.9g %d %d %d' % (y[0], y[1], y[2], Ctl.status()))\nCtl.set('pid.Kp', 3)\nprint('Kp', Ctl.get('pid.Kp'))\ntry:\n    Ctl.set('pid.Nope', 1)\nexcept ValueError as e:\n    print('refused:', e)\n").unwrap();
    std::fs::write(dir.join("Py.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "prog/main.py", "out": ["GP4"]}).to_string()).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let (_, _, log) = simulate_in(&load(&format!("model M\n  Py c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 0.5, Interval = 1e-3));\nend M;\n")), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    for l in ["c: io ('SP', 'PV', 'START', 'HOLD') ('Y', 'ON', 'STEP') 0.1", "c: Kp 3.0", "c: refused: not a parameter of Ctl"] {
        assert!(log.iter().any(|x| x == l), "{l:?} not in {log:?}");
    }
    // (its harness, the program of a block of its own)
    std::fs::copy(dir.join("mpy/Ctl_test.py"), dir.join("prog/Ctl_test.py")).unwrap();
    std::fs::write(dir.join("Test.mcu.json"), serde_json::json!({"firmware": fw.to_string_lossy(), "program": "prog/Ctl_test.py", "out": ["GP4"]}).to_string()).unwrap();
    let (_, _, tlog) = simulate_in(&load(&format!("model T\n  Test c {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\nequation\n  connect(c.GP4, Y);\n  annotation(experiment(StopTime = 0.5, Interval = 1e-3));\nend T;\n")), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(tlog.iter().any(|l| l.starts_with("c: Ctl: passed, 100 cycles as fabelica computes them")) && tlog.iter().any(|l| l.starts_with("c: Ctl: a step takes at most ")), "{tlog:?}");
    let run = "model Run\n  Ctl ctl;\nequation\n  ctl.SP = 50;\n  ctl.PV = 40 + 15*sin(0.7*time);\n  ctl.START = time > 1.05;\n  ctl.HOLD = time > 6.05 and time < 7.55;\n  annotation(experiment(StopTime = 10, Interval = 0.05));\nend Run;\n";
    let (id, _, rlog) = run_to_end(&load(run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str| { let (t, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {rlog:?}")); move |s: f64| y[t.iter().position(|v| *v >= s - 1e-9).unwrap()] };
    let (y, on, step) = (at("ctl.Y"), at("ctl.ON"), at("ctl.STEP"));
    let cycles: Vec<Vec<f64>> = log.iter().filter_map(|l| l.strip_prefix("c: ")).map(|l| l.split_whitespace().map(|x| x.parse::<f64>()).collect::<Result<Vec<_>, _>>()).filter_map(Result::ok).filter(|v| v.len() == 4).collect();
    assert_eq!(cycles.len(), 99, "{log:?}");
    for (k, v) in cycles.iter().enumerate() {
        let s = k as f64 * 0.1 + 0.05;
        assert!((v[0] - y(s)).abs() < 1e-4 * (10.0 + y(s).abs()), "cycle {k}: Y {} on the Pico, {} in its run", v[0], y(s));
        assert_eq!((v[1], v[2], v[3]), (on(s), step(s), 0.0), "cycle {k}: ON, STEP on the Pico, its run's {} {}", on(s), step(s));
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// `time` in the exported code is the time since its first call, its cycles counted times the cycle: a
/// source that reads it in a modifier (a binding, `after(y = time > 1.05)`) and a step at a start time
/// switch in the cycle in which the run, at that cycle's instant, has switched too, one at a cycle's
/// own time (`time >= 1`, which a sum of ten 0.1 s misses) in that cycle; as C and as Structured Text.
/// (Not without a C compiler; the Structured Text not without FABELICA_IEC2C.)
#[test]
fn time_in_the_exported_code_counts_its_cycles() {
    if std::process::Command::new("cc").arg("--version").output().is_err() {
        return;
    }
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let tm = format!("model Tm\n  Fabelica.Interfaces.BooleanOutput late {pl};\n  Fabelica.Interfaces.RealOutput y {pl};\n  Fabelica.Interfaces.BooleanOutput one {pl};\n  Modelica.Blocks.Sources.BooleanExpression after(y = time > 1.05) {pl};\n  Modelica.Blocks.Sources.BooleanExpression exact(y = time >= 1) {pl};\n  Modelica.Blocks.Sources.Step step(startTime = 0.55, height = 2) {pl};\n  discrete Integer n(start = 0);\nequation\n  connect(after.y, late);\n  connect(exact.y, one);\n  when sample(0, 0.1) then\n    n = if after.y then pre(n) + 1 else pre(n);\n  end when;\n  y = step.y + n;\n  annotation(experiment(StopTime = 3, Interval = 0.05));\nend Tm;\n");
    let dir = std::env::temp_dir().join(format!("fabelica-export-time-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // its run, read at each cycle's instant after its events there (the code's cycle k is at k*0.1 s)
    let (id, _, log) = run_to_end(&load(&tm), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str| { let (t, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}")); move |s: f64| y[t.iter().rposition(|v| *v <= s + 1e-9).unwrap()] };
    let (late, y, one) = (at("late"), at("y"), at("one"));
    let runs_alike = |out: &str, lang: &str| {
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let s = k as f64 * 0.1;
            assert_eq!((v[0], v[1], v[2]), (late(s), y(s), one(s)), "cycle {k}: late, y, one in {lang}; its run's at {s} s");
            assert_eq!(v[2], f64::from(k >= 10), "cycle {k}: one in {lang}");
        }
        // (switched: the step at cycle 6, `late` at 11, counted from there)
        assert_eq!(out.lines().nth(29).unwrap().split_whitespace().take(2).collect::<Vec<_>>(), ["1", "21"], "{lang}:\n{out}");
    };
    let c = export_code(&tm, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    assert!(c.iter().any(|f| f.ends_with("Tm.c")), "{c:?}");
    let driver = "#include <stdio.h>\n#include \"Tm.h\"\nint main(void) {\n  static TmState s;\n  Tm_startup(&s);\n  for (int k = 0; k < 30; k++) {\n    Tm_dostep(&s);\n    printf(\"%d %.9g %d\\n\", (int)s.late, (double)s.y, (int)s.one);\n  }\n  return 0;\n}\n";
    let c = dir.join("c");
    std::fs::write(c.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "Tm.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    runs_alike(&String::from_utf8_lossy(&std::process::Command::new(c.join("drv")).output().unwrap().stdout), "C");
    let st = export_code(&tm, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    if let Some(out) = st_runs(&st, "Tm", 0.1, 30, "", "printf(\"%d %.17g %d\\n\", (int)fb.LATE.value, fb.Y.value, (int)fb.ONE.value);") {
        runs_alike(&out, "Structured Text");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// An MPC (its own tank model, its search for the best moves) exported as Structured Text runs as
/// fabelica runs it, cycle by cycle, through iec2c's C: its search starts from the MSL's inf, LREAL's
/// largest number. (Not without FABELICA_IEC2C.)
#[test]
fn an_mpc_exported_as_structured_text_runs_as_its_run_does() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let ctl = format!("model Tc\n  Fabelica.Interfaces.RealInput SP {pl};\n  Fabelica.Interfaces.RealInput PV {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Fabelica.Automation.Predictive.MPC mpc(YMax = 1.75) {pl};\nequation\n  connect(SP, mpc.SP);\n  connect(PV, mpc.PV);\n  connect(mpc.Y, Y);\nend Tc;\n");
    let dir = std::env::temp_dir().join(format!("fabelica-export-mpc-st-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Tc.mo"), &ctl).unwrap();
    let st = export_code(&ctl, Some(&dir), &[], CodeTarget::St, 2.0, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("(1.9999999999999998 * EXPT(LREAL#2.0, 1023))"), "inf as LREAL's largest");
    if let Some(out) = st_runs(&st, "Tc", 2.0, 40, "fb.SP.value = 1.5;\n    fb.PV.value = 1.2 + 0.3*sin(0.05*t);", "printf(\"%.17g %d\\n\", fb.Y.value, (int)fb.ERROR.value);") {
        let run = "model Run\n  Tc ctl;\nequation\n  ctl.SP = 1.5;\n  ctl.PV = 1.2 + 0.3*sin(0.05*time);\n  annotation(experiment(StopTime = 80, Interval = 1));\nend Run;\n";
        let (id, _, log) = run_to_end(&load(run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
        let (t, y) = trace("ctl.Y", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
        let (mut worst, mut span) = (0.0f64, (f64::MAX, f64::MIN));
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let want = y[t.iter().position(|x| *x >= k as f64 * 2.0 + 1.0 - 1e-9).unwrap()];
            assert_eq!(v[1], 0.0, "cycle {k}: an error");
            worst = worst.max((v[0] - want).abs());
            span = (span.0.min(want), span.1.max(want));
        }
        assert!(worst < 1e-6 * (span.1 - span.0) && span.1 > span.0, "Y {worst} off its run's, which moved over {span:?}\n{out}");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// A LinearMPC of two states exported: as C it runs as fabelica runs it, cycle by cycle (its
/// observer's covariance in floats too); as Structured Text and as PLCopen XML its functions
/// are there. (The C part not without a C compiler.)
#[test]
fn a_linear_mpc_exported_as_c_runs_as_its_run_does() {
    let ctl = "model Lc\n  Fabelica.Interfaces.RealInput SP annotation(Placement(transformation(origin = {-120, 40}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealInput PV annotation(Placement(transformation(origin = {-120, -40}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealOutput Y annotation(Placement(transformation(origin = {120, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Automation.Predictive.LinearMPC lmpc(States = 2, A = [-0.05, 0; 0.2, -0.2], B = {0.1, 0}, C = {0, 1}, D = 0, U0 = 1, Y0 = 2, Ts = 5, Horizon = 100, UMax = 5) annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -12}, {20, 12}})));\nequation\n  connect(SP, lmpc.SP);\n  connect(PV, lmpc.PV);\n  connect(lmpc.Y, Y);\nend Lc;\n";
    let dir = std::env::temp_dir().join(format!("fabelica-export-lmpc-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Lc.mo"), ctl).unwrap();
    let st = export_code(ctl, Some(&dir), &[], CodeTarget::St, 5.0, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("FUNCTION Lc_covarianceNext : BOOL\n") && st.contains("FUNCTION_BLOCK Lc\n"), "{st}");
    // (as PLCopen XML: the same units, an example program beside them, and its notes)
    let xml = export_code(ctl, Some(&dir), &[], CodeTarget::Plcopen, 5.0, &dir.join("xml")).unwrap_or_else(|e| panic!("{e}"));
    assert!(xml[0].ends_with("Lc.xml") && xml[1].ends_with("Lc_notes.txt"), "{xml:?}");
    let (xml, notes) = (std::fs::read_to_string(&xml[0]).unwrap(), std::fs::read_to_string(&xml[1]).unwrap());
    // (a function's array input by reference, VAR_IN_OUT, its inOutVars in the XML)
    assert!(st.contains("VAR_IN_OUT\n    A : Lc_ARRAY_LREAL_2x2;\n") && xml.contains("<inOutVars>\n            <variable name=\"A\">"), "{st}");
    assert!(xml.contains("<pou name=\"Lc_covarianceNext\" pouType=\"function\">") && xml.contains("<pou name=\"Lc_Example\" pouType=\"program\">") && xml.contains("ctl(SP := SP_lo + INT_TO_LREAL(SP_raw)") && notes.contains("Make a cyclic task of 5 s"), "{notes}");
    let c = export_code(ctl, Some(&dir), &[], CodeTarget::C, 5.0, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    // (every exported file says that it comes without warranty)
    assert!(st.contains("No warranty: ") && xml.contains("No warranty: ") && notes.contains("\nNo warranty\n   This code is generated"), "{notes}");
    // (and that fabelica's license leaves it free)
    assert!(st.contains("   Terms: fabelica's license") && xml.contains("Terms: fabelica's license") && notes.contains("\nTerms\n   Fabelica's license") && std::fs::read_to_string(&c[0]).unwrap().contains("code export exception"), "{notes}");
    for f in &c {
        let code = f.extension().is_some_and(|e| e == "c" || e == "h");
        assert_eq!(std::fs::read_to_string(f).unwrap().starts_with("/* No warranty: "), code, "{}", f.display());
    }
    assert!(c.iter().any(|f| f.ends_with(".clang-format")), "{c:?}");
    if std::process::Command::new("cc").arg("--version").output().is_err() {
        return;
    }
    let run = "model Run\n  Lc ctl;\nequation\n  ctl.SP = 3;\n  ctl.PV = 2.2 + 0.5*sin(0.02*time);\n  annotation(experiment(StopTime = 200, Interval = 2.5));\nend Run;\n";
    let (id, _, log) = run_to_end(&load(run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("ctl.Y", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    let driver = "#include <math.h>\n#include <stdio.h>\n#include \"Lc.h\"\nint main(void) {\n  static LcState s;\n  Lc_startup(&s);\n  for (int k = 0; k < 39; k++) {\n    s.SP = 3.0f;\n    s.PV = (float)(2.2 + 0.5*sin(0.02*k*5.0));\n    Lc_dostep(&s);\n    printf(\"%.9g %u\\n\", (double)s.Y, (unsigned)s.rumoca_galec_error_signal_status);\n  }\n  return 0;\n}\n";
    let c = dir.join("c");
    std::fs::write(c.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "Lc.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = std::process::Command::new(c.join("drv")).output().unwrap();
    let runs_alike = |out: &str, lang: &str, tol: f64| {
        let (mut worst, mut span) = (0.0f64, (f64::MAX, f64::MIN));
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let want = y[t.iter().position(|x| *x >= k as f64 * 5.0 + 2.5 - 1e-9).unwrap()];
            assert_eq!(v[1], 0.0, "cycle {k}: an error in {lang}");
            worst = worst.max((v[0] - want).abs());
            span = (span.0.min(want), span.1.max(want));
        }
        assert!(worst < tol && span.1 - span.0 > 1.0, "Y in {lang} {worst} off its run's, which moved over {span:?}");
    };
    runs_alike(&String::from_utf8_lossy(&out.stdout), "C", 0.01);
    // (as Structured Text through iec2c's C: the same, as it reckons in LREAL closer)
    if let Some(out) = st_runs(&st, "Lc", 5.0, 39, "fb.SP.value = 3.0;\n    fb.PV.value = 2.2 + 0.5*sin(0.02*t);", "printf(\"%.17g %d\\n\", fb.Y.value, (int)fb.ERROR.value);") {
        runs_alike(&out, "Structured Text", 1e-7);
    }
    // (a new model, its version changed while it runs: the observer starts anew with it, the
    // disturbance it had estimated by the old model gone, and estimated again from there)
    let driver = "#include <stdio.h>\n#include \"Lc.h\"\nint main(void) {\n  static LcState s;\n  Lc_startup(&s);\n  for (int k = 0; k < 30; k++) {\n    s.SP = 3.0f;\n    s.PV = 2.5f;\n    if (k == 20) {\n      s.ModelVersion = 1;\n      Lc_recalibrate(&s);\n    }\n    Lc_dostep(&s);\n    printf(\"%.9g\\n\", (double)s.lmpc_Disturbance);\n  }\n  return 0;\n}\n";
    std::fs::write(c.join("drv2.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv2.c", "Lc.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv2"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = std::process::Command::new(c.join("drv2")).output().unwrap();
    let d: Vec<f64> = String::from_utf8_lossy(&out.stdout).lines().map(|l| l.parse().unwrap()).collect();
    assert!(d.len() == 30 && d[19].abs() > 0.05 && d[20] == 0.0 && d[25].abs() > 0.01, "the disturbance before the new model {}, with it {}, five cycles on {}", d[19], d[20], d[25]);
    _ = std::fs::remove_dir_all(&dir);
}

const MTP: &str = "Fabelica.Automation.MTP";
/// A command for one cycle of 0.1 s, at k + 0.5 s.
fn mtp_pulse(k: u32, cmd: &str) -> String {
    format!("(if time > {k}.45 and time < {k}.55 then {MTP}.Types.{cmd} else 0)")
}

/// A service's state machine through each of its loops (VDI/VDE/NAMUR 2658-4, 6.2.2), a command at
/// k + 0.5 s for a cycle, Automatic and External from the start, a continuous procedure: Abort in Idle
/// refused, Start without a procedure refused; then Start, Pause, Resume, Hold, Unhold, Restart,
/// Complete, Reset, Start, Stop, Abort (in Stopped), Reset, and Reset in Idle refused. Each transient
/// state lasts a cycle. CommandEn each time by hand from the table: Idle with a procedure chosen 4
/// (Start), Starting 280 (Stop, Hold, Abort), Execute 1880 (and Pause, Restart, Complete), Pausing 1304,
/// Paused 1432, Holding 264, Held 296, Unholding 280, Completed 2, Stopping 256, Stopped 258, Aborted 2.
#[test]
fn an_mtp_service_runs_through_its_states() {
    let cmds = [(0, "Abort"), (1, "Start"), (3, "Start"), (5, "Pause"), (6, "Resume"), (7, "Hold"), (8, "Unhold"), (9, "Restart"), (10, "Complete"), (11, "Reset"), (12, "Start"), (13, "Stop"), (14, "Abort"), (15, "Reset"), (16, "Reset")];
    let cmd = cmds.iter().map(|(k, c)| mtp_pulse(*k, c)).collect::<Vec<_>>().join(" + ");
    let src = format!("model M\n  {MTP}.Service S(ModeAtStart = {MTP}.Types.Automatic, ProcedureExt = if time > 2 then 1 else 0, CommandExt = {cmd});\n  {MTP}.Procedure P(SelfCompleting = false);\nequation\n  connect(S.Procedures[1], P.Service);\n  P.Done = false;\n  S.Fault = false;\n  annotation(experiment(StopTime = 17.5, Interval = 0.05));\nend M;\n");
    let at = run_at(&src);
    // (time, StateCur, CommandEn: just after the tick at k.5, and after the next)
    for (t, state, en) in [(0.55, 16, 0), (1.55, 16, 0), (2.55, 16, 4), (3.55, 8, 280), (3.65, 64, 1880), (5.55, 8192, 1304), (5.65, 32, 1432),
        (6.55, 16384, 1304), (6.65, 64, 1880), (7.55, 1024, 264), (7.65, 2048, 296), (8.55, 4096, 280), (8.65, 64, 1880), (9.55, 8, 280), (9.65, 64, 1880),
        (10.55, 65536, 280), (10.65, 131072, 2), (11.55, 32768, 0), (11.65, 16, 4), (12.55, 8, 280), (12.65, 64, 1880), (13.55, 128, 256), (13.65, 4, 258),
        (14.55, 256, 0), (14.65, 512, 2), (15.55, 32768, 0), (15.65, 16, 4), (16.55, 16, 4), (17.45, 16, 4)] {
        assert_eq!((at("S.StateCur", t), at("S.CommandEn", t)), (state as f64, en as f64), "StateCur, CommandEn at {t} s");
    }
    // (the procedure: chosen as the service starts, let go in Idle; Execute while it runs)
    assert_eq!((at("S.ProcedureCur", 3.55), at("S.ProcedureCur", 10.65), at("S.ProcedureCur", 11.65)), (1.0, 1.0, 0.0));
    assert_eq!((at("P.Execute", 3.55), at("P.Starting", 3.55), at("P.Execute", 4.0), at("P.Execute", 5.65), at("P.Execute", 7.65)), (0.0, 1.0, 1.0, 0.0, 0.0));
}

/// Parameters (VDI/VDE/NAMUR 2658-4, 2022-10: 8.1.2, VReq the value an Apply will take; 6.2.4, an
/// Apply takes it where ApplyEn allows): a dosing service in Automatic, its procedure self-completing
/// when it has dosed Amount (a cycle a unit). Amount (a procedure parameter, 5 at the start, Max 50)
/// shows the POL's 30 in VReq before its Apply; applied at 1.3 s, VOut 30 at once, before the start
/// (1.5 s); 30 cycles dosed, done at 4.5 s, Completing at 4.6, Completed at 4.7. 60 asked from 6.5 s:
/// VReq 50, its Max, VOut 50 as it is applied at 6.8 s. A configuration parameter (Rate) takes its
/// Apply in Idle, at once; one at 7.0 s, the service Starting (transient), it does not take: its
/// ApplyEn, and the service's ConfigParamApplyEn, are 0 there.
#[test]
fn mtp_parameters_take_their_apply_at_once() {
    let src = format!("model M
  {MTP}.Service Dosing(ModeAtStart = {MTP}.Types.Automatic, ProcedureExt = 1, CommandExt = {} + {} + {});
  {MTP}.Procedure Dose;
  {MTP}.AnaServParam Amount(Max = 50, Start = 5, ModeAtStart = {MTP}.Types.Automatic, VExt = if time < 6.5 then 30 else 60, ApplyExt = time > 1.25 and time < 1.35 or time > 6.75 and time < 6.85);
  {MTP}.AnaServParam Rate(Start = 1, ModeAtStart = {MTP}.Types.Automatic, VExt = if time < 2 then 2 else 3, ApplyExt = time > 0.25 and time < 0.35 or time > 6.95 and time < 7.05);
  {MTP}.AnaView DosedView(U = dosed);
  discrete Real dosed(start = 0, fixed = true);
equation
  connect(Dosing.Procedures[1], Dose.Service);
  connect(Dose.Parameters, Amount.Owner);
  connect(Dosing.Configuration, Rate.Owner);
  when sample(0, 0.1) then
    dosed = if Dose.Execute then pre(dosed) + 1 elseif Dose.Starting then 0 else pre(dosed);
  end when;
  Dose.Done = dosed >= Amount.Y;
  Dosing.Fault = false;
  annotation(experiment(StopTime = 9, Interval = 0.05));
end M;
", mtp_pulse(1, "Start"), mtp_pulse(6, "Reset").replace("6.45", "5.95").replace("6.55", "6.05"), mtp_pulse(7, "Start").replace("7.45", "6.95").replace("7.55", "7.05"));
    let at = run_at(&src);
    assert_eq!((at("Amount.VReq", 1.25), at("Amount.VOut", 1.25), at("Amount.VOut", 1.35), at("Amount.Y", 1.45), at("Amount.ApplyEn", 1.25)), (30.0, 5.0, 30.0, 30.0, 1.0));
    assert_eq!((at("Dosing.StateCur", 4.55), at("Dosing.StateCur", 4.65), at("Dosing.StateCur", 4.75), at("DosedView.V", 4.75)), (64.0, 65536.0, 131072.0, 30.0));
    assert_eq!((at("Amount.VReq", 6.75), at("Amount.VOut", 6.75), at("Amount.VOut", 6.85)), (50.0, 30.0, 50.0));
    // (Rate: 2 in Idle at once; 3 applied at 7.0 s, as the service is Starting: not taken, its ApplyEn 0)
    assert_eq!((at("Rate.VOut", 0.35), at("Dosing.StateCur", 7.05), at("Rate.VReq", 7.05), at("Rate.VOut", 7.05), at("Rate.VOut", 7.15)), (2.0, 8.0, 3.0, 2.0, 2.0));
    assert_eq!((at("Rate.ApplyEn", 6.95), at("Rate.ApplyEn", 7.05), at("Dosing.ConfigParamApplyEn", 7.05), at("Rate.ApplyEn", 7.15)), (1.0, 0.0, 0.0, 1.0));
    assert_eq!((at("Amount.VUnit", 1.0), at("Amount.VMax", 1.0), at("DosedView.VUnit", 1.0)), (1342.0, 50.0, 1342.0));
}

/// The service level of sheet 4 (2022-10), each 0.1 s: Busy holds Starting (from 1.5 s) and Stopping
/// (from 6.5 s) until the logic is through (2.45 s, 7.45 s); ProcParamApplyExt (3.1 s) applies the synced
/// Amount, not the unsynced Rate (each shows its request in VReq before); ConfigParamApplyExt the synced Limit, at once; ReportValueFreeze (4.05
/// to 5.05 s) freezes the report value, Stopped freezes it as it comes; Operator (8.1 s) is the synced
/// Amount's too, not Rate's; a ProcessValueIn passes the POL's value on and takes its configuration on Apply.
#[test]
fn mtp_service_level_holds_applies_syncs_and_freezes() {
    let src = format!("model M
  {MTP}.Service S(ModeAtStart = {MTP}.Types.Automatic, ProcedureExt = if time < 2 then 1 else 2, CommandExt = {} + {}, ProcParamApplyExt = time > 3.05 and time < 3.15, ConfigParamApplyExt = time > 3.05 and time < 3.15, ReportValueFreeze = time > 4.05 and time < 5.05, StateOpOp = time > 8.05 and time < 8.15);
  {MTP}.Procedure P(SelfCompleting = false);
  {MTP}.AnaServParam Amount(Start = 5, ModeAtStart = {MTP}.Types.Automatic, Synced = true, VExt = 40);
  {MTP}.AnaServParam Rate(Start = 1, ModeAtStart = {MTP}.Types.Automatic, VExt = 3);
  {MTP}.AnaServParam Limit(Start = 10, ModeAtStart = {MTP}.Types.Automatic, Synced = true, VExt = 20);
  {MTP}.AnaReportValue R(U = time);
  {MTP}.AnaProcessValueIn F(V = if time < 1 then 2 else 4, UnitExt = 1010, SclMaxExt = 10, Apply = time > 1.05 and time < 1.15);
equation
  connect(S.Procedures[1], P.Service);
  connect(P.Parameters, Amount.Owner);
  connect(P.Parameters, Rate.Owner);
  connect(P.Parameters, R.Owner);
  connect(P.Parameters, F.Owner);
  connect(S.Configuration, Limit.Owner);
  P.Done = false;
  S.Fault = false;
  S.Busy = time > 1 and time < 2.45 or time > 6 and time < 7.45;
  annotation(experiment(StopTime = 9, Interval = 0.05));
end M;
", mtp_pulse(1, "Start"), mtp_pulse(6, "Stop"));
    let at = run_at(&src);
    // (Starting 8, Execute 64, Stopping 128, Stopped 4: held while busy)
    assert_eq!([1.45, 1.55, 2.35, 2.55, 6.45, 6.55, 7.35, 7.55].map(|t| at("S.StateCur", t)), [16.0, 8.0, 8.0, 64.0, 64.0, 128.0, 128.0, 4.0], "Starting and Stopping held while busy");
    // (the procedure as it entered Starting: one the POL chooses while Busy holds it there, 2 from 2 s, is for the next start)
    assert_eq!([1.55, 2.35, 3.5].map(|t| at("S.ProcedureCur", t)), [1.0, 1.0, 1.0], "ProcedureCur kept through a held Starting");
    assert_eq!((at("Amount.VReq", 3.05), at("Amount.VOut", 3.05), at("Amount.VOut", 3.15), at("Rate.VReq", 3.15), at("Rate.VOut", 3.15), at("Limit.VOut", 3.05), at("Limit.VOut", 3.15)), (40.0, 5.0, 40.0, 3.0, 1.0, 10.0, 20.0), "the service's applies: the synced ones");
    let frozen = [3.5, 4.55, 5.55, 8.55].map(|t| at("R.V", t));
    assert!(frozen.iter().zip([3.5, 4.05, 5.55, 7.5]).all(|(v, w)| (v - w).abs() < 1e-9), "frozen by the flag, then by Stopped as it came: {frozen:?}");
    assert_eq!((at("Amount.StateOpAct", 8.35), at("Rate.StateOpAct", 8.35), at("Amount.StateAutAct", 8.35)), (1.0, 0.0, 0.0), "the synced one in its service's Operator");
    assert_eq!((at("F.Y", 0.5), at("F.Y", 1.5), at("F.UnitCur", 1.0), at("F.UnitCur", 1.2), at("F.SclMaxCur", 1.2), at("F.SclMinCur", 1.2)), (2.0, 4.0, 1342.0, 1010.0, 10.0, 0.0));
    // (for a PLC: a block named as ST reserves it, S or R, refused, as its name is its nodes' in the MTP too)
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let pea = |svc: &str| format!("model Pea\n  {MTP}.Service {svc} {pl};\n  {MTP}.Procedure P {pl};\nequation\n  connect({svc}.Procedures[1], P.Service);\n  P.Done = false;\n  {svc}.Fault = false;\nend Pea;\n");
    let dir = std::env::temp_dir().join(format!("fabelica-export-reserved-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let refused = export_code(&pea("S"), Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).err().unwrap_or_default();
    assert!(refused.starts_with("S: a name Structured Text reserves"), "{refused}");
    assert!(export_code(&pea("Svc"), Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).is_ok());
    _ = std::fs::remove_dir_all(&dir);
}

/// The operation and source modes: in Operator (its start) CommandOp counts, CommandExt not; asked
/// for Automatic (1.3 s), CommandExt with the source External; asked for Internal (3.3 s), CommandInt;
/// Off is reached from Operator only: asked in Automatic (5.3 s) nothing, after Operator (5.8 s) Off
/// (6.3 s), where no command counts and CommandEn is 0.
#[test]
fn mtp_modes_and_sources_switch() {
    let src = format!("model M
  {MTP}.Service S(ProcedureOp = 1, ProcedureExt = 1, ProcedureInt = 1,
    CommandOp = {} + {} + {}, CommandExt = {} + {} + {}, CommandInt = {} + {},
    StateAutOp = time > 1.25 and time < 1.35, SrcIntOp = time > 3.25 and time < 3.35,
    StateOffOp = time > 5.25 and time < 5.35 or time > 6.25 and time < 6.35, StateOpOp = time > 5.75 and time < 5.85);
  {MTP}.Procedure P(SelfCompleting = false);
equation
  connect(S.Procedures[1], P.Service);
  P.Done = false;
  S.Fault = false;
  annotation(experiment(StopTime = 7.5, Interval = 0.05));
end M;
", mtp_pulse(0, "Start"), mtp_pulse(2, "Stop"), mtp_pulse(7, "Stop"), mtp_pulse(1, "Start"), mtp_pulse(2, "Abort"), mtp_pulse(4, "Abort"), mtp_pulse(3, "Abort"), mtp_pulse(4, "Reset"));
    let at = run_at(&src);
    let modes = |t: f64| (at("S.StateOpAct", t), at("S.StateAutAct", t), at("S.StateOffAct", t), at("S.SrcExtAct", t), at("S.SrcIntAct", t));
    assert_eq!(modes(0.05), (1.0, 0.0, 0.0, 1.0, 0.0));
    // (Operator: CommandOp's Start; CommandExt's Start at 1.5 s, in Automatic, finds it running)
    assert_eq!((at("S.StateCur", 0.65), at("S.StateCur", 1.65)), (64.0, 64.0));
    assert_eq!(modes(1.35), (0.0, 1.0, 0.0, 1.0, 0.0));
    // (Automatic, External: CommandOp's Stop at 2.5 s not taken, CommandExt's Abort is)
    assert_eq!(at("S.StateCur", 2.65), 512.0);
    // (Internal: CommandInt's Abort at 3.5 s is not taken in Aborted, its Reset at 4.5 s is; CommandExt's Abort at 4.5 s not)
    assert_eq!((modes(3.35), at("S.StateCur", 3.65), at("S.StateCur", 4.65)), ((0.0, 1.0, 0.0, 0.0, 1.0), 512.0, 16.0));
    // (Off from Automatic: no; from Operator: yes, nothing taken there)
    assert_eq!((modes(5.35).2, modes(5.85).0, modes(6.35).2, at("S.CommandEn", 6.65), at("S.StateCur", 7.45)), (0.0, 1.0, 1.0, 0.0, 16.0));
    // (the procedure's CommandInfo: its service's CommandEn while it is the one that runs; Offline 0)
    assert_eq!((at("P.CommandInfo", 0.65), at("P.CommandInfo", 6.65)), (at("S.CommandEn", 0.65), 0.0));
}

/// The PEA's logic switches the modes (ModeByLogic, SourceByLogic: StateChannel and SrcChannel 1, sheet 4
/// tables 2 and 3): its StateAutAut at 1 s makes it Automatic, its SrcIntAut at 2 s Internal; the operator's
/// requests count no more (StateOffOp at 3 s).
#[test]
fn the_pea_s_logic_switches_its_modes_by_its_channel() {
    let src = format!("model M
  {MTP}.Service S(ModeByLogic = true, SourceByLogic = true, StateAutAut = time > 1, SrcIntAut = time > 2, StateOffOp = time > 2.95 and time < 3.05);
  {MTP}.Procedure P;
equation
  connect(S.Procedures[1], P.Service);
  P.Done = false;
  S.Fault = false;
  annotation(experiment(StopTime = 4, Interval = 0.05));
end M;
");
    let at = run_at(&src);
    assert_eq!((at("S.StateChannel", 0.05), at("S.SrcChannel", 0.05), at("S.StateOpAct", 0.95), at("S.StateAutAct", 1.15)), (1.0, 1.0, 1.0, 1.0));
    assert_eq!((at("S.SrcExtAct", 1.95), at("S.SrcIntAct", 2.15), at("S.StateAutAct", 3.15), at("S.StateOffAct", 3.15)), (1.0, 1.0, 1.0, 0.0));
}

/// AnaMon: each limit enabled active while U is beyond it (alarm high 1.5, alarm low 0.5; warning high
/// not enabled). BinMon: U changes every 0.5 s until 4.7 s; more than 3 changes, each within 2 s of the
/// one before, are flutter (its fourth change seen at 2.0 s: U true at the start is none), cleared 2 s
/// after the last (4.5 s). With FlutCnt 0, a U that stays true is no flutter.
#[test]
fn an_ana_mon_and_a_bin_mon_watch_their_values() {
    let src = format!("model M
  {MTP}.AnaMon L(SclMax = 2, AHEn = true, AHLim = 1.5, ALEn = true, ALLim = 0.5, WHLim = 1);
  {MTP}.BinMon B(FlutTi = 2, FlutCnt = 3);
  {MTP}.BinMon Steady(FlutCnt = 0);
equation
  L.U = time/10;
  B.U = time < 4.7 and sin(6.283185307179586*time + 0.3) > 0;
  Steady.U = true;
  annotation(experiment(StopTime = 20, Interval = 0.05));
end M;
");
    let at = run_at(&src);
    assert_eq!((at("L.VALAct", 4.0), at("L.VALAct", 6.0), at("L.VAHAct", 14.0), at("L.VAHAct", 16.0), at("L.VWHAct", 16.0)), (1.0, 0.0, 0.0, 1.0, 0.0));
    assert_eq!((at("L.VAHEn", 1.0), at("L.VWHEn", 1.0), at("L.V", 10.0)), (1.0, 0.0, 1.0));
    assert_eq!((at("B.VFlutAct", 1.9), at("B.VFlutAct", 2.1), at("B.VFlutAct", 6.0), at("B.VFlutAct", 7.0), at("B.VFlutEn", 1.0), at("Steady.VFlutAct", 0.05)), (0.0, 1.0, 1.0, 0.0, 1.0, 0.0));
}

/// The table in `mtp.rs` is the library's: each block's attributes its class's inputs (what the POL
/// writes) and outputs (what it reads), a start a parameter of its class, Ts its own where it runs once
/// a cycle.
#[test]
fn the_mtp_table_is_the_library_s() {
    for b in mtp::BLOCKS {
        let class = FABELICA_LIB.split(&format!("    model {} \"", b.class)).nth(1).and_then(|c| c.split(&format!("    end {};", b.class)).next()).unwrap_or_else(|| panic!("{} in the library", b.class));
        // (a connector's too: an active element's OpenAut from the PEA's logic, its Ctrl to the plant)
        let declared = |side: &str, n: &str| {
            let connector = |l: &str| l.starts_with("Interfaces.") && l.split_whitespace().next().is_some_and(|t| t.ends_with(if side == "input " { "Input" } else { "Output" }));
            class.lines().map(str::trim_start).filter(|l| l.starts_with(side) || side != "parameter " && connector(l)).any(|l| l.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == n))
        };
        for a in b.attrs {
            // (a text: its block's String parameter, in the MTP and the PLC's frame alone; GALEC knows no strings)
            if a.ty == "STRING" {
                assert!(a.start.is_none_or(|p| class.contains(&format!("parameter String {p} = "))), "{}.{}: its text a String parameter in the library", b.class, a.name);
                continue;
            }
            // (what the POL reads an output, or an input the PEA's logic gives, CommandInt; what it writes an input)
            let ok = if a.kind == mtp::AttrKind::Read { declared("output ", a.name) || declared("input ", a.name) } else { declared("input ", a.name) };
            assert!(ok, "{}.{}: in the library as {}", b.class, a.name, if a.kind == mtp::AttrKind::Read { "output or input" } else { "input" });
            // (or a number, as its input's default has it: VQC's 255)
            if let Some(p) = a.start.filter(|p| p.parse::<f64>().is_err()) {
                assert!(declared("parameter ", p), "{}.{p}: a parameter in the library", b.class);
            }
        }
        assert_eq!(b.ts, class.contains("parameter Real Ts"), "{}: Ts", b.class);
    }
}

/// A PEA of MTP blocks exported, its attributes the FB's inputs and outputs as the lifting will make
/// them: as Structured Text and PLCopen XML its block and the state machine's functions are there; as
/// C it runs as fabelica runs it, cycle for cycle: a dosing service started, done by itself, reset,
/// its amount applied anew and started again; an AnaMon over the amount, a BinMon over a signal that
/// flickers until 2 s. (The C part not without a C compiler.)
#[test]
fn mtp_blocks_export_and_run_as_exported() {
    // (its recipe scripted in the diagram, as DosingPEA's: the export lifts what the POL writes over it)
    let pea = format!("model Pea
  {MTP}.Service Dosing(ModeAtStart = {MTP}.Types.Automatic, ProcedureExt = 1, CommandExt = if time > 1 then {MTP}.Types.Start else 0) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));
  {MTP}.Procedure Dose annotation(Placement(transformation(extent = {{{{30, -10}}, {{50, 10}}}})));
  {MTP}.AnaServParam Amount(Max = 50, Start = 5, ModeAtStart = {MTP}.Types.Automatic) annotation(Placement(transformation(extent = {{{{30, -50}}, {{50, -30}}}})));
  Modelica.Blocks.Interfaces.RealOutput Dosed = dosed annotation(Placement(transformation(extent = {{{{100, -30}}, {{120, -10}}}})));
  discrete Real dosed(start = 0, fixed = true);
  {MTP}.AnaMon Level(AHEn = true, AHLim = 10) annotation(Placement(transformation(extent = {{{{-50, -50}}, {{-30, -30}}}})));
  {MTP}.BinMon Flicker(FlutTi = 1, FlutCnt = 2) annotation(Placement(transformation(extent = {{{{-50, -90}}, {{-30, -70}}}})));
  discrete Boolean blink(start = false, fixed = true);
equation
  connect(Dosing.Procedures[1], Dose.Service);
  connect(Dose.Parameters, Amount.Owner);
  when sample(0, 0.1) then
    dosed = if Dose.Execute then pre(dosed) + 1 elseif Dose.Starting then 0 else pre(dosed);
    blink = if time < 2 then not pre(blink) else pre(blink);
  end when;
  Level.U = dosed;
  Flicker.U = blink;
  Dose.Done = dosed >= Amount.Y;
  Dosing.Fault = false;
end Pea;
");
    let (lifted, l) = mtp::lifted(&pea, None, &[]).unwrap();
    assert_eq!(l.iter().map(|x| x.inst.as_str()).collect::<Vec<_>>(), vec!["Dosing", "Dose", "Amount", "Level", "Flicker"]);
    // (a part of a lifted attribute's name that is not that connector: said)
    let clash = pea.replace("  discrete Real dosed", "  Modelica.Blocks.Interfaces.RealOutput Dosing_StateCur = 1 annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));\n  discrete Real dosed");
    assert!(mtp::lifted(&clash, None, &[]).unwrap_err().contains("Dosing_StateCur: a part of that name is there"));
    let made = pea.replace("  discrete Real dosed", "  Modelica.Blocks.Interfaces.IntegerOutput Dosing_StateCur = Dosing.StateCur + 1 annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));\n  discrete Real dosed");
    assert!(mtp::lifted(&made, None, &[]).unwrap_err().contains("Dosing_StateCur: a part of that name is there"));
    // (what the POL writes given by an equation: said, not defined twice; a Ts of no finite number neither)
    let by_eq = pea.replace("  Dosing.Fault = false;\n", "  Dosing.Fault = false;\n  Dosing.CommandExt = 0;\n");
    assert!(mtp::lifted(&by_eq, None, &[]).unwrap_err().contains("Dosing.CommandExt is given by an equation of the diagram"));
    assert!(mtp::block_ts("S", "Ts = inf").is_err() && mtp::block_ts("S", "Ts = 0.5") == Ok(0.5) && mtp::block_ts("S", "") == Ok(0.1));
    // (its declarations right after the model's head: public, whatever the sections after look like)
    assert!(lifted.starts_with("model Pea\n  Modelica.Blocks.Interfaces.IntegerInput Dosing_CommandOp "), "{lifted}");
    let (indented, _) = mtp::lifted(&pea.replace("\nequation\n", "\n  equation  \n"), None, &[]).unwrap();
    assert!(indented.find("Dosing_CommandOp").unwrap() < indented.find("  equation").unwrap(), "{indented}");
    // (a diagram lifted by hand, its own Dosing_CommandExt: that one, not a second)
    let by_hand = pea.replace("  discrete Real dosed", "  Modelica.Blocks.Interfaces.IntegerInput Dosing_CommandExt annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));\n  discrete Real dosed");
    let (twice, _) = mtp::lifted(&by_hand, None, &[]).unwrap();
    assert!(twice.matches("IntegerInput Dosing_CommandExt").count() == 1 && twice.contains("CommandExt = Dosing_CommandExt"), "{twice}");
    // (a limit's connector of the diagram's own: the limit's start still the frame's)
    let own_limit = pea.replace("  discrete Real dosed", "  Modelica.Blocks.Interfaces.RealInput Level_VAHLim annotation(Placement(transformation(extent = {{-120, -30}, {-100, -10}})));\n  discrete Real dosed");
    let (t2, l2) = mtp::lifted(&own_limit, None, &[]).unwrap();
    assert!(l2.iter().any(|x| x.inst == "Level" && x.starts.contains(&("VAHLim", "10".to_string()))) && t2.contains("RealInput Level_VAHLim(start = 10)"), "{l2:?}\n{t2}");
    // (one with a start of its own: that start, for the frame too)
    let (t3, l3) = mtp::lifted(&own_limit.replace("RealInput Level_VAHLim annotation", "RealInput Level_VAHLim(start = 12) annotation"), None, &[]).unwrap();
    assert!(l3.iter().any(|x| x.inst == "Level" && x.starts.contains(&("VAHLim", "12".to_string()))) && t3.contains("RealInput Level_VAHLim(start = 12)"), "{l3:?}\n{t3}");
    let named = own_limit.replace("RealInput Level_VAHLim annotation", "RealInput Level_VAHLim(start = K) annotation");
    assert!(mtp::lifted(&named, None, &[]).unwrap_err().contains("Level_VAHLim: its start `K`, a number, please"));
    assert!(lifted.contains("Modelica.Blocks.Interfaces.IntegerInput Dosing_CommandExt \"MTP: Dosing.CommandExt, written\" annotation(Placement(") && lifted.contains("Modelica.Blocks.Interfaces.IntegerOutput Dosing_StateCur = Dosing.StateCur") && lifted.contains("CommandExt = Dosing_CommandExt") && !lifted.contains("then Fabelica.Automation.MTP.Types.Start"), "{lifted}");
    let dir = std::env::temp_dir().join(format!("fabelica-export-mtp-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Pea.mo"), &pea).unwrap();
    let st = export_code(&pea, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("FUNCTION_BLOCK Pea\n") && st.contains("Dosing_CommandExt : DINT") && st.contains("Amount_VOut : LREAL") && st.contains("serviceNext"), "{st}");
    let xml = export_code(&pea, Some(&dir), &[], CodeTarget::Plcopen, 0.1, &dir.join("xml")).unwrap_or_else(|e| panic!("{e}"));
    let xml = std::fs::read_to_string(&xml[0]).unwrap();
    assert!(xml.contains("<pou name=\"Pea\" pouType=\"functionBlock\">") && xml.contains("serviceNext"), "{xml}");
    let files = export_code(&pea, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    assert!(files.iter().any(|f| f.ends_with("Pea.c")), "{files:?}");
    if std::process::Command::new("cc").arg("--version").output().is_err() {
        return;
    }
    // (the same inputs in its run, read at each cycle k*0.1 s: Start at 1.5 s, Reset at 6.0, Start at 7.0;
    // the amount 30 applied at 1.3 s, 15 at 6.8)
    let run = "model Run\n  Pea pea(Dosing(CommandExt = if time > 1.45 and time < 1.55 or time > 6.95 and time < 7.05 then 4 elseif time > 5.95 and time < 6.05 then 2 else 0, ProcedureExt = 1), Amount(VExt = if time < 6.5 then 30 else 15, ApplyExt = time > 1.25 and time < 1.35 or time > 6.75 and time < 6.85));\n  annotation(experiment(StopTime = 10, Interval = 0.05));\nend Run;\n";
    let (id, _, log) = run_to_end(&load(run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str| { let (t, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}")); move |s: f64| y[t.iter().position(|v| *v >= s - 1e-9).unwrap()] };
    let (state, en, vout, dosed) = (at("pea.Dosing.StateCur"), at("pea.Dosing.CommandEn"), at("pea.Amount.VOut"), at("pea.Dosed"));
    let (high, flutter) = (at("pea.Level.VAHAct"), at("pea.Flicker.VFlutAct"));
    let driver = "#include <stdio.h>\n#include \"Pea.h\"\nint main(void) {\n  static PeaState s;\n  Pea_startup(&s);\n  for (int k = 0; k < 99; k++) {\n    s.Dosing_CommandExt = (k == 15 || k == 70) ? 4 : k == 60 ? 2 : 0;\n    s.Dosing_ProcedureExt = 1;\n    s.Amount_VExt = k < 65 ? 30.0f : 15.0f;\n    s.Amount_ApplyExt = k == 13 || k == 68;\n    s.Level_VAHLim = 10.0f;\n    s.Flicker_VFlutTi = 1.0f;\n    s.Flicker_VFlutCnt = 2;\n    Pea_dostep(&s);\n    printf(\"%d %d %.9g %.9g %u %d %d\\n\", (int)s.Dosing_StateCur, (int)s.Dosing_CommandEn, (double)s.Amount_VOut, (double)s.Dosed, (unsigned)s.rumoca_galec_error_signal_status, (int)s.Level_VAHAct, (int)s.Flicker_VFlutAct);\n  }\n  return 0;\n}\n";
    let c = dir.join("c");
    std::fs::write(c.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "Pea.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = std::process::Command::new(c.join("drv")).output().unwrap();
    let runs_alike = |out: &str, lang: &str| {
        let (mut seen, mut monitors) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let t = k as f64 * 0.1 + 0.05;
            assert_eq!((v[0], v[1], v[2], v[3], v[4], v[5], v[6]), (state(t), en(t), vout(t), dosed(t), 0.0, high(t), flutter(t)), "cycle {k}: StateCur, CommandEn, VOut, dosed, error, VAHAct, VFlutAct in {lang}; its run's");
            seen.insert(v[0] as i64);
            monitors.insert((v[5] as i64, v[6] as i64));
        }
        // (it went through Starting, Execute, Completing, Completed, Resetting and back to Idle)
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![8, 16, 64, 32768, 65536, 131072], "{lang}");
        // (the amount above its limit and the flicker taken for flutter, each at some cycle; neither at others)
        assert!(monitors.contains(&(1, 0)) && monitors.contains(&(0, 1)) && monitors.contains(&(0, 0)), "{lang}: {monitors:?}");
    };
    runs_alike(&String::from_utf8_lossy(&out.stdout), "C");
    // (as Structured Text through iec2c's C: the same)
    let set = "fb.DOSING_COMMANDEXT.value = (k == 15 || k == 70) ? 4 : k == 60 ? 2 : 0;\n    fb.DOSING_PROCEDUREEXT.value = 1;\n    fb.AMOUNT_VEXT.value = k < 65 ? 30.0 : 15.0;\n    fb.AMOUNT_APPLYEXT.value = k == 13 || k == 68;\n    fb.LEVEL_VAHLIM.value = 10.0;\n    fb.FLICKER_VFLUTTI.value = 1.0;\n    fb.FLICKER_VFLUTCNT.value = 2;";
    let print = "printf(\"%d %d %.17g %.17g %d %d %d\\n\", (int)fb.DOSING_STATECUR.value, (int)fb.DOSING_COMMANDEN.value, fb.AMOUNT_VOUT.value, fb.DOSED.value, (int)fb.ERROR.value, (int)fb.LEVEL_VAHACT.value, (int)fb.FLICKER_VFLUTACT.value);";
    if let Some(out) = st_runs(&st, "Pea", 0.1, 99, set, print) {
        runs_alike(&out, "Structured Text");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// The active elements of sheet 3 (2020-09), cycle by cycle each 0.1 s: a monitored on/off valve, open
/// in Automatic, closed by its Interlock while it lasts and by Protect until a reset, its open switch
/// lost at 5 s: a static error after 0.5 s that closes it for good; a monitored drive forward, stopped by
/// its Trip, kept from starting in reverse without its Permit, in reverse without feedback: a dynamic
/// error after 1 s that stops it until a reset. In the run as said, and as C and Structured Text the
/// same, cycle for cycle. BinVlv in Operator by the operator's pulses, deaf in Off; BinDrv as MonBinDrv.
#[test]
fn mtp_active_elements_lock_monitor_and_run_as_exported() {
    let pea = format!("model Pea
  {MTP}.MonBinVlv V(Ts = 0.1, WithInterlock = true, WithProtect = true, OpenFbkFromCtrl = false, CloseFbkFromCtrl = false, DynamicTime = 1, StaticTime = 0.5) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));
  {MTP}.MonBinDrv P(Ts = 0.1, Reverse = true, WithPermit = true, FwdFbkFromCtrl = false, RevFbkFromCtrl = false, DynamicTime = 1) annotation(Placement(transformation(extent = {{{{30, -10}}, {{50, 10}}}})));
  discrete Integer travel(start = 0, fixed = true) \"The valve's travel: 3 cycles after its command (the cycle before's, as a plant answers)\";
  discrete Boolean openSw(start = false, fixed = true), closeSw(start = true, fixed = true) \"Its end switches, open lost from 5 to 7 s (each in the clock's clause: an expression between two clauses is read a cycle late in rumoca's run, not in the C)\";
equation
  when sample(0, 0.1) then
    travel = if pre(V.Ctrl) then min(pre(travel) + 1, 3) else max(pre(travel) - 1, 0);
    openSw = travel >= 3 and not (time > 5.05 and time < 7.05);
    closeSw = travel <= 0;
  end when;
  V.OpenAut = time > 1.05 and time < 8.05;
  V.CloseAut = not V.OpenAut;
  V.ResetAut = time > 4.05 and time < 4.25;
  V.Perm = true;
  V.Intl = not (time > 2.05 and time < 2.55);
  V.Prot = not (time > 3.05 and time < 3.25);
  V.OpenSensor = openSw;
  V.CloseSensor = closeSw;
  P.FwdAut = time > 1.05 and time < 3.05;
  P.RevAut = time > 4.05 and time < 7.55;
  P.StopAut = time > 3.05 and time < 4.05 or time > 7.55;
  P.ResetAut = time > 6.55 and time < 6.75;
  P.Perm = not (time > 3.55 and time < 4.55);
  P.Intl = true;
  P.Prot = true;
  P.Trip = not (time > 2.05 and time < 2.35);
  P.FwdSensor = P.FwdCtrl;
  P.RevSensor = false;
  annotation(experiment(StopTime = 8.5, Interval = 0.05));
end Pea;
");
    let at = run_at(&pea);
    // (read halfway through a cycle: after its tick)
    let v = |n: &str, t: f64| at(n, t);
    let valve = |t: f64| (v("V.Ctrl", t), v("V.OpenFbk", t), v("V.SafePosAct", t), v("V.Protect", t), v("V.MonStatErr", t));
    assert_eq!(valve(1.55), (1.0, 1.0, 0.0, 1.0, 0.0), "open");
    assert_eq!(valve(2.35), (0.0, 0.0, 1.0, 1.0, 0.0), "interlocked: closed");
    assert_eq!(valve(2.95), (1.0, 1.0, 0.0, 1.0, 0.0), "open again, the interlock gone");
    assert_eq!(valve(3.95), (0.0, 0.0, 1.0, 0.0, 0.0), "Protect latched after its trip");
    assert_eq!(valve(4.75), (1.0, 1.0, 0.0, 1.0, 0.0), "reset: open again");
    assert_eq!((valve(5.45).4, valve(5.55).4, valve(5.55).0, valve(5.65).0, valve(7.95).0, valve(7.95).4), (0.0, 1.0, 1.0, 0.0, 0.0, 1.0), "its open switch lost at 5.05: the error at 5.5, closed the cycle after, for good");
    let drive = |t: f64| (v("P.FwdCtrl", t), v("P.RevCtrl", t), v("P.MonDynErr", t), v("P.SafePosAct", t));
    assert_eq!([1.55, 2.25, 2.75, 3.45, 4.25, 4.85, 5.75, 7.05, 7.95].map(drive), [(1.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0), (1.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0)],
        "forward, tripped, forward, stopped, no permit, reverse, its error stopping it, reset: reverse, stopped");
    // (the run's values each cycle, for the exports below: taken now, a later run's results replace these)
    let names = ["V.Ctrl", "V.OpenFbk", "V.SafePosAct", "V.Protect", "V.MonStatErr", "V.MonDynErr", "P.FwdCtrl", "P.RevCtrl", "P.MonStatErr", "P.MonDynErr", "P.SafePosAct"];
    let want: Vec<Vec<f64>> = (0..85).map(|k| names.iter().map(|n| v(n, k as f64 * 0.1 + 0.05)).collect()).collect();
    // (BinVlv by the operator, BinDrv without monitoring: a pulse each, Off deaf to them)
    let op = format!("model Op
  {MTP}.BinVlv B(Ts = 0.1, ModeAtStart = {MTP}.Types.Operator, OpenOp = time > 1.05 and time < 1.15 or time > 3.55 and time < 3.65, CloseOp = time > 2.05 and time < 2.15, StateOffOp = time > 3.05 and time < 3.15);
  {MTP}.BinDrv D(Ts = 0.1, ModeAtStart = {MTP}.Types.Operator, FwdOp = time > 1.05 and time < 1.15, StopOp = time > 2.05 and time < 2.15, RevOp = time > 2.55 and time < 2.65);
equation
  B.OpenAut = false; B.CloseAut = false; B.ResetAut = false; B.Perm = true; B.Intl = true; B.Prot = true; B.OpenSensor = false; B.CloseSensor = false;
  D.FwdAut = false; D.RevAut = false; D.StopAut = false; D.ResetAut = false; D.Perm = true; D.Intl = true; D.Prot = true; D.Trip = true; D.FwdSensor = false; D.RevSensor = false;
  annotation(experiment(StopTime = 4, Interval = 0.05));
end Op;
");
    let at = run_at(&op);
    assert_eq!([0.55, 1.55, 2.55, 3.35, 3.95].map(|t| (at("B.Ctrl", t), at("B.StateOffAct", t))), [(0.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 1.0), (0.0, 1.0)], "opened, closed, Off, an open ignored");
    assert_eq!([1.55, 2.35, 2.95].map(|t| (at("D.FwdCtrl", t), at("D.RevCtrl", t))), [(1.0, 0.0), (0.0, 0.0), (0.0, 0.0)], "forward, stopped; reverse not enabled");
    // (exported: C and Structured Text, cycle for cycle as the run)
    let dir = std::env::temp_dir().join(format!("fabelica-export-act-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Pea.mo"), &pea).unwrap();
    let st = export_code(&pea, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("V_OpenOp : BOOL") && st.contains("P_FwdCtrl : BOOL"), "{st}");
    let runs_alike = |out: &str, lang: &str| {
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 85, "{lang}: {out}");
        for (k, l) in lines.iter().enumerate() {
            let got: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!(got, want[k], "cycle {k} in {lang}: {names:?}");
        }
    };
    let files = export_code(&pea, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    assert!(files.iter().any(|f| f.ends_with("Pea.c")), "{files:?}");
    if std::process::Command::new("cc").arg("--version").output().is_ok() {
        let fields: Vec<String> = names.iter().map(|n| format!("(int)s.{}", n.replace('.', "_"))).collect();
        let driver = format!("#include <stdio.h>\n#include \"Pea.h\"\nint main(void) {{\n  static PeaState s;\n  Pea_startup(&s);\n  for (int k = 0; k < 85; k++) {{\n    s.V_MonEn = 1;\n    s.P_MonEn = 1;\n    Pea_dostep(&s);\n    printf(\"{}\\n\", {});\n  }}\n  return 0;\n}}\n", vec!["%d"; names.len()].join(" "), fields.join(", "));
        let c = dir.join("c");
        std::fs::write(c.join("drv.c"), driver).unwrap();
        let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "Pea.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let out = std::process::Command::new(c.join("drv")).output().unwrap();
        runs_alike(&String::from_utf8_lossy(&out.stdout), "C");
    }
    let print = format!("printf(\"{}\\n\", {});", vec!["%d"; names.len()].join(" "), names.iter().map(|n| format!("(int)fb.{}.value", n.replace('.', "_").to_uppercase())).collect::<Vec<_>>().join(", "));
    if let Some(out) = st_runs(&st, "Pea", 0.1, 85, "fb.V_MONEN.value = 1;\n    fb.P_MONEN.value = 1;", &print) {
        runs_alike(&out, "Structured Text");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// The analog active elements (sheet 3, 2020-09), each 0.1 s: a monitored valve open from 1 s on its
/// internal set point (50 %, 80 % from 3 s), switched to Manual at 4 s (PosMan 20 %), at its minimum
/// while interlocked (5 to 5.5 s) and back on 20 % after it, its position stuck from 7 s and then asked
/// for 40 %: MonPosErr a second later. A monitored drive on its internal speed (60 %, 80 % from 3 s):
/// alarm low while it runs up below 10 %, alarm high above 70 %. In the run as said; as C and
/// Structured Text the same, cycle for cycle (reals within 1e-4: the C's floats).
#[test]
fn mtp_analog_elements_follow_their_set_points_and_run_as_exported() {
    let pea = format!("model AnaPea
  {MTP}.MonAnaVlv V(Ts = 0.1, WithInterlock = true, PosFbkFromCtrl = false, OpenFbkFromCtrl = false, CloseFbkFromCtrl = false, ManualStart = 20, Tolerance = 2, PositionTime = 1, DynamicTime = 2) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));
  {MTP}.MonAnaDrv P(Ts = 0.1, RpmFbkFromCtrl = false, HighAlarm = true, HighLimit = 70, LowAlarm = true, LowLimit = 10, DynamicTime = 1) annotation(Placement(transformation(extent = {{{{30, -10}}, {{50, 10}}}})));
  discrete Real pos(start = 0, fixed = true) \"The valve's position: a third of the way each cycle, stuck from 7 s\";
  discrete Real rpm(start = 0, fixed = true) \"The motor's speed: a fifth of the way each cycle\";
  discrete Boolean openSw(start = false, fixed = true), closeSw(start = true, fixed = true) \"Its end switches\";
equation
  when sample(0, 0.1) then
    pos = if time > 7.05 then pre(pos) else pre(pos) + (pre(V.Pos) - pre(pos))/3;
    openSw = pos >= 99;
    closeSw = pos <= 1;
    rpm = pre(rpm) + ((if pre(P.FwdCtrl) then pre(P.Rpm) else 0) - pre(rpm))/5;
  end when;
  V.OpenAut = time > 1.05;
  V.CloseAut = false;
  V.ResetAut = false;
  V.Perm = true;
  V.Prot = true;
  V.Intl = not (time > 5.05 and time < 5.55);
  V.PosInt = if time < 3.05 then 50 else 80;
  V.PosSensor = pos;
  V.OpenSensor = openSw;
  V.CloseSensor = closeSw;
  P.FwdAut = time > 1.05;
  P.RevAut = false;
  P.StopAut = false;
  P.ResetAut = false;
  P.Perm = true;
  P.Intl = true;
  P.Prot = true;
  P.Trip = true;
  P.RpmInt = if time < 3.05 then 60 else 80;
  P.FwdSensor = P.FwdCtrl;
  P.RevSensor = false;
  P.RpmSensor = rpm;
  annotation(experiment(StopTime = 9, Interval = 0.05));
end AnaPea;
");
    // (the POL's: Manual at 4 s, PosMan 20 % and 40 % from 7.5 s; in the run as the export's inputs below)
    let run = pea.replace("V(Ts = 0.1,", "V(SrcManOp = time > 4.05 and time < 4.15, PosMan = if time < 7.55 then 20 else 40, Ts = 0.1,");
    let at = run_at(&run);
    let valve = |t: f64| (at("V.OpenAct", t), at("V.Pos", t), at("V.SrcManAct", t), at("V.SafePosAct", t), at("V.MonPosErr", t));
    assert_eq!([0.55, 1.55, 3.95, 4.55, 5.35, 5.95, 7.95, 8.75].map(valve), [(0.0, 0.0, 0.0, 0.0, 0.0), (1.0, 50.0, 0.0, 0.0, 0.0), (1.0, 80.0, 0.0, 0.0, 0.0), (1.0, 20.0, 1.0, 0.0, 0.0), (1.0, 0.0, 1.0, 1.0, 0.0), (1.0, 20.0, 1.0, 0.0, 0.0), (1.0, 40.0, 1.0, 0.0, 0.0), (1.0, 40.0, 1.0, 0.0, 1.0)],
        "closed; open on PosInt; Manual on PosMan; interlocked at its minimum; back on PosMan; stuck: its position error");
    assert!((at("V.PosFbk", 8.75) - 19.9).abs() < 0.1 && at("V.PosReachedFbk", 6.95) == 1.0 && at("V.PosReachedFbk", 8.75) == 0.0);
    let drive = |t: f64| (at("P.FwdCtrl", t), at("P.Rpm", t), at("P.RpmAHAct", t), at("P.RpmALAct", t));
    assert_eq!([0.55, 1.15, 2.95, 4.55].map(drive), [(0.0, 60.0, 0.0, 0.0), (1.0, 60.0, 0.0, 1.0), (1.0, 60.0, 0.0, 0.0), (1.0, 80.0, 1.0, 0.0)], "stopped; running up, alarm low; at 60 %; above 70 %, alarm high");
    assert!((at("P.RpmErr", 4.55) - (80.0 - at("P.RpmFbk", 4.55))).abs() < 1e-9 && at("P.MonDynErr", 8.95) == 0.0);
    // (the run's values each cycle, for the exports: Booleans, then reals)
    let flags = ["V.OpenAct", "V.SrcManAct", "V.SafePosAct", "V.PosReachedFbk", "V.MonPosErr", "V.CloseFbk", "P.FwdCtrl", "P.RpmAHAct", "P.RpmALAct", "P.MonDynErr"];
    let reals = ["V.Pos", "V.PosFbk", "P.Rpm", "P.RpmFbk", "P.RpmErr"];
    let want: Vec<Vec<f64>> = (0..90).map(|k| flags.iter().chain(reals.iter()).map(|n| at(n, k as f64 * 0.1 + 0.05)).collect()).collect();
    let runs_alike = |out: &str, lang: &str| {
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 90, "{lang}: {out}");
        for (k, l) in lines.iter().enumerate() {
            let got: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let near = got.iter().zip(&want[k]).enumerate().all(|(i, (g, w))| if i < flags.len() { g == w } else { (g - w).abs() <= 1e-4 * w.abs().max(1.0) });
            assert!(near, "cycle {k} in {lang}: {got:?}, its run's {:?} ({flags:?}, {reals:?})", want[k]);
        }
    };
    let dir = std::env::temp_dir().join(format!("fabelica-export-ana-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("AnaPea.mo"), &pea).unwrap();
    let st = export_code(&pea, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("V_PosMan : LREAL") && st.contains("P_Rpm : LREAL"), "{st}");
    // (the POL's inputs cycle by cycle: k 41 is 4.1 s, Manual from there; PosMan 40 % from 7.6 s)
    let pol = |pre: &str, upper: bool| {
        let n = |x: &str| if upper { x.to_uppercase() } else { x.to_string() };
        format!("{pre}{} = k == 41;\n    {pre}{} = k < 76 ? 20 : 40;\n    {pre}{} = 1;\n    {pre}{} = 1;\n    {pre}{} = 70;\n    {pre}{} = 10;", n("V_SrcManOp"), n("V_PosMan"), n("V_MonEn"), n("P_MonEn"), n("P_RpmAHLim"), n("P_RpmALLim"))
    };
    let fmt = vec!["%d"; flags.len()].into_iter().chain(vec!["%.9g"; reals.len()]).collect::<Vec<_>>().join(" ");
    let files = export_code(&pea, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    assert!(files.iter().any(|f| f.ends_with("AnaPea.c")), "{files:?}");
    if std::process::Command::new("cc").arg("--version").output().is_ok() {
        let fields: Vec<String> = flags.iter().map(|n| format!("(int)s.{}", n.replace('.', "_"))).chain(reals.iter().map(|n| format!("(double)s.{}", n.replace('.', "_")))).collect();
        let set = pol("s.", false).replace(".V_PosMan = ", ".V_PosMan = (float)(").replace("k < 76 ? 20 : 40;", "k < 76 ? 20 : 40);");
        let driver = format!("#include <stdio.h>\n#include \"AnaPea.h\"\nint main(void) {{\n  static AnaPeaState s;\n  AnaPea_startup(&s);\n  for (int k = 0; k < 90; k++) {{\n    {set}\n    AnaPea_dostep(&s);\n    printf(\"{fmt}\\n\", {});\n  }}\n  return 0;\n}}\n", fields.join(", "));
        let c = dir.join("c");
        std::fs::write(c.join("drv.c"), driver).unwrap();
        let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "AnaPea.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let out = std::process::Command::new(c.join("drv")).output().unwrap();
        runs_alike(&String::from_utf8_lossy(&out.stdout), "C");
    }
    let print = format!("printf(\"{fmt}\\n\", {});", flags.iter().map(|n| format!("(int)fb.{}.value", n.replace('.', "_").to_uppercase())).chain(reals.iter().map(|n| format!("fb.{}.value", n.replace('.', "_").to_uppercase()))).collect::<Vec<_>>().join(", "));
    let set = pol("fb.", true).replace(" = k", ".value = k").replace(" = 1;", ".value = 1;").replace(" = 70;", ".value = 70;").replace(" = 10;", ".value = 10;");
    if let Some(out) = st_runs(&st, "AnaPea", 0.1, 90, &set, &print) {
        runs_alike(&out, "Structured Text");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// The operation elements and DIntMon (sheet 3, 2020-09, tables 27, 31 to 37), each 0.1 s: AnaManInt on
/// its VInt, 30 then 60 (from 2 s), to Manual at 3 s, its VMan 150 held at VMax 100; DIntManInt alike
/// (3, then 12 held at 10, Manual 7), a DIntMon on it (alarm low below 4, high above 8); BinManInt on
/// its VInt (true from 1 s), Manual at 3 s on VMan false; AnaMan, DIntMan, BinMan on their VMan, the
/// AnaMan's feedback measured (a lag). In the run as said; as C and Structured Text the same, cycle for
/// cycle (reals within 1e-4: the C's floats).
#[test]
fn mtp_operation_elements_take_their_values_and_run_as_exported() {
    let pea = format!("model ManPea
  {MTP}.AnaManInt A(Ts = 0.1, ManualStart = 150) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));
  {MTP}.DIntManInt D(Ts = 0.1, Max = 10, ManualStart = 7) annotation(Placement(transformation(extent = {{{{30, -10}}, {{50, 10}}}})));
  {MTP}.BinManInt B(Ts = 0.1) annotation(Placement(transformation(extent = {{{{70, -10}}, {{90, 10}}}})));
  {MTP}.AnaMan AM(Ts = 0.1, ManualStart = 40, FbkFromOut = false) annotation(Placement(transformation(extent = {{{{-10, -50}}, {{10, -30}}}})));
  {MTP}.DIntMan DM(Ts = 0.1, Min = -5, Max = 5, ManualStart = -3) annotation(Placement(transformation(extent = {{{{30, -50}}, {{50, -30}}}})));
  {MTP}.BinMan BM(Ts = 0.1, ManualStart = true) annotation(Placement(transformation(extent = {{{{70, -50}}, {{90, -30}}}})));
  {MTP}.DIntMon N(AHEn = true, AHLim = 8, ALEn = true, ALLim = 4) annotation(Placement(transformation(extent = {{{{30, -90}}, {{50, -70}}}})));
  discrete Real lag(start = 0, fixed = true) \"AM's quantity: half the way to its VOut each cycle\";
equation
  when sample(0, 0.1) then
    lag = pre(lag) + (pre(AM.VOut) - pre(lag))/2;
  end when;
  A.VInt = if time < 2.05 then 30 else 60;
  D.VInt = if time < 2.05 then 3 else 12;
  B.VInt = time > 1.05;
  AM.Fbk = lag;
  A.Fbk = 0;
  D.Fbk = 0;
  B.Fbk = false;
  DM.Fbk = 0;
  BM.Fbk = false;
  N.U = D.VOut;
  annotation(experiment(StopTime = 5, Interval = 0.05));
end ManPea;
");
    // (the POL's: Manual at 3 s; in the run as the export's inputs below)
    let man = "SrcManOp = time > 3.05 and time < 3.15, Ts = 0.1";
    let run = pea.replace("A(Ts = 0.1", &format!("A({man}")).replace("D(Ts = 0.1", &format!("D({man}")).replace("B(Ts = 0.1", &format!("B({man}"));
    let at = run_at(&run);
    let state = |t: f64| (at("A.VOut", t), at("A.SrcManAct", t), at("D.VOut", t), at("B.VOut", t), at("N.VALAct", t), at("N.VAHAct", t));
    assert_eq!([0.55, 1.55, 2.55, 3.55].map(state), [(30.0, 0.0, 3.0, 0.0, 1.0, 0.0), (30.0, 0.0, 3.0, 1.0, 1.0, 0.0), (60.0, 0.0, 10.0, 1.0, 0.0, 1.0), (100.0, 1.0, 7.0, 0.0, 0.0, 0.0)],
        "on VInt; B on; VInt raised, D held at its VMax; Manual: A's VMan held at VMax, D's 7, B's false");
    assert_eq!((at("A.VRbk", 3.55), at("D.VRbk", 2.55), at("AM.VOut", 0.55), at("DM.VOut", 0.55), at("DM.VRbk", 0.55), at("BM.VOut", 0.55)), (150.0, 12.0, 40.0, -3.0, -3.0, 1.0), "readback as given; the POL's values");
    assert!((at("AM.VFbk", 2.55) - 40.0).abs() < 0.01 && at("AM.VFbk", 0.05) < 30.0 && at("B.VFbk", 1.55) == 1.0, "{} {}", at("AM.VFbk", 0.05), at("AM.VFbk", 2.55));
    // (the run's values each cycle, for the exports: exact ones, then reals)
    let flags = ["A.SrcManAct", "D.SrcManAct", "B.SrcManAct", "B.VOut", "B.VFbk", "BM.VOut", "N.VAHAct", "N.VALAct", "D.VOut", "D.VRbk", "DM.VOut"];
    let reals = ["A.VOut", "A.VRbk", "AM.VOut", "AM.VFbk"];
    let want: Vec<Vec<f64>> = (0..50).map(|k| flags.iter().chain(reals.iter()).map(|n| at(n, k as f64 * 0.1 + 0.05)).collect()).collect();
    let runs_alike = |out: &str, lang: &str| {
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 50, "{lang}: {out}");
        for (k, l) in lines.iter().enumerate() {
            let got: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let near = got.iter().zip(&want[k]).enumerate().all(|(i, (g, w))| if i < flags.len() { g == w } else { (g - w).abs() <= 1e-4 * w.abs().max(1.0) });
            assert!(near, "cycle {k} in {lang}: {got:?}, its run's {:?} ({flags:?}, {reals:?})", want[k]);
        }
    };
    let dir = std::env::temp_dir().join(format!("fabelica-export-man-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ManPea.mo"), &pea).unwrap();
    let st = export_code(&pea, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("A_VMan : LREAL") && (st.contains("D_VMan : DINT") || st.contains("D_VMan : INT")), "{st}");
    // (the POL's inputs cycle by cycle: k 31 is 3.1 s; the values it gives, the limits it sets)
    let pol: [(&str, &str); 11] = [("A_SrcManOp", "k == 31"), ("D_SrcManOp", "k == 31"), ("B_SrcManOp", "k == 31"), ("A_VMan", "150"), ("D_VMan", "7"), ("B_VMan", "0"),
        ("AM_VMan", "40"), ("DM_VMan", "-3"), ("BM_VMan", "1"), ("N_VAHLim", "8"), ("N_VALLim", "4")];
    let fmt = vec!["%d"; flags.len()].into_iter().chain(vec!["%.9g"; reals.len()]).collect::<Vec<_>>().join(" ");
    let files = export_code(&pea, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    assert!(files.iter().any(|f| f.ends_with("ManPea.c")), "{files:?}");
    if std::process::Command::new("cc").arg("--version").output().is_ok() {
        let fields: Vec<String> = flags.iter().map(|n| format!("(int)s.{}", n.replace('.', "_"))).chain(reals.iter().map(|n| format!("(double)s.{}", n.replace('.', "_")))).collect();
        let set: String = pol.iter().map(|(n, v)| format!("s.{n} = {v};\n    ")).collect();
        let driver = format!("#include <stdio.h>\n#include \"ManPea.h\"\nint main(void) {{\n  static ManPeaState s;\n  ManPea_startup(&s);\n  for (int k = 0; k < 50; k++) {{\n    {set}ManPea_dostep(&s);\n    printf(\"{fmt}\\n\", {});\n  }}\n  return 0;\n}}\n", fields.join(", "));
        let c = dir.join("c");
        std::fs::write(c.join("drv.c"), driver).unwrap();
        let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "ManPea.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let out = std::process::Command::new(c.join("drv")).output().unwrap();
        runs_alike(&String::from_utf8_lossy(&out.stdout), "C");
    }
    let print = format!("printf(\"{fmt}\\n\", {});", flags.iter().map(|n| format!("(int)fb.{}.value", n.replace('.', "_").to_uppercase())).chain(reals.iter().map(|n| format!("fb.{}.value", n.replace('.', "_").to_uppercase()))).collect::<Vec<_>>().join(", "));
    let set: String = pol.iter().map(|(n, v)| format!("fb.{}.value = {v};\n    ", n.to_uppercase())).collect();
    if let Some(out) = st_runs(&st, "ManPea", 0.1, 50, &set, &print) {
        runs_alike(&out, "Structured Text");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// PIDCtrl (sheet 3, 2020-09), each 0.1 s, on a lag of 5 s worked out in its clock: SP the POL's,
/// 20 then 40 (from 20 s) then 90, held at SPMax 80 (from 70 s); in Operator from 40 s, MV its MVMan
/// 25; in Automatic again from 50 s, MV going on from 25 without a bump. In the run; as C and
/// Structured Text the same, cycle for cycle (within 1e-4: the C's floats).
#[test]
fn mtp_pid_ctrl_controls_and_runs_as_exported() {
    let pea = format!("model PidPea
  {MTP}.PIDCtrl C(Ts = 0.1, Kp = 2, Tn = 5, SourceAtStart = {MTP}.Types.Man, SPStart = 20, SPMax = 80) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));
  discrete Real pv(start = 0, fixed = true) \"A lag of 5 s, its gain 1, a cycle a step\";
equation
  when sample(0, 0.1) then
    pv = pre(pv) + (pre(C.MV) - pre(pv))*0.1/5;
  end when;
  C.PV = pv;
  C.SPInt = 0;
  annotation(experiment(StopTime = 100, Interval = 0.05));
end PidPea;
");
    let run = pea.replace("C(Ts = 0.1,", "C(SPMan = if time < 20.05 then 20 elseif time < 70.05 then 40 else 90, StateOpOp = time > 40.05 and time < 40.15, MVMan = 25, StateAutOp = time > 50.05 and time < 50.15, Ts = 0.1,");
    let at = run_at(&run);
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} not {v}", at(n, t));
    near("C.PV", 19.95, 20.0, 0.05);
    near("C.PV", 39.95, 40.0, 0.05);
    assert_eq!((at("C.StateOpAct", 40.15), at("C.MV", 40.15), at("C.MV", 49.95)), (1.0, 25.0, 25.0), "in Operator: MVMan");
    let (before, after) = (at("C.MV", 49.95), at("C.MV", 50.15));
    assert!(at("C.StateAutAct", 50.15) == 1.0 && (after - before).abs() < 1.0, "back in Automatic without a bump: {before} then {after}");
    assert_eq!((at("C.SP", 75.0), at("C.SPManMax", 75.0)), (80.0, 80.0), "SPMan 90 held at SPMax");
    near("C.PV", 99.95, 80.0, 0.5);
    let names = ["C.SP", "C.MV", "C.StateAutAct"];
    let want: Vec<Vec<f64>> = (0..1000).map(|k| names.iter().map(|n| at(n, k as f64 * 0.1 + 0.05)).collect()).collect();
    let runs_alike = |out: &str, lang: &str| {
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 1000, "{lang}: {out}");
        for (k, l) in lines.iter().enumerate() {
            let got: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert!(got.iter().zip(&want[k]).all(|(g, w)| (g - w).abs() <= 1e-4 * w.abs().max(1.0)), "cycle {k} in {lang}: {got:?}, its run's {:?}", want[k]);
        }
    };
    let dir = std::env::temp_dir().join(format!("fabelica-export-pid-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("PidPea.mo"), &pea).unwrap();
    // (the POL's inputs cycle by cycle, as the run's: SPMan, Operator at k 401 (40.1 s), MVMan, Automatic at k 501, P, Ti, Td)
    let pol = |pre: &str, v: &str, up: bool| {
        let n = |x: &str| format!("{pre}{}{v}", if up { x.to_uppercase() } else { x.to_string() });
        format!("{} = k < 201 ? 20 : k < 701 ? 40 : 90;\n    {} = k == 401;\n    {} = 25;\n    {} = k == 501;\n    {} = 2;\n    {} = 5;\n    {} = 0;", n("C_SPMan"), n("C_StateOpOp"), n("C_MVMan"), n("C_StateAutOp"), n("C_P"), n("C_Ti"), n("C_Td"))
    };
    let files = export_code(&pea, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    assert!(files.iter().any(|f| f.ends_with("PidPea.c")), "{files:?}");
    if std::process::Command::new("cc").arg("--version").output().is_ok() {
        let driver = format!("#include <stdio.h>\n#include \"PidPea.h\"\nint main(void) {{\n  static PidPeaState s;\n  PidPea_startup(&s);\n  for (int k = 0; k < 1000; k++) {{\n    {}\n    PidPea_dostep(&s);\n    printf(\"%.9g %.9g %d\\n\", (double)s.C_SP, (double)s.C_MV, (int)s.C_StateAutAct);\n  }}\n  return 0;\n}}\n", pol("s.", "", false));
        let c = dir.join("c");
        std::fs::write(c.join("drv.c"), driver).unwrap();
        let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "PidPea.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let out = std::process::Command::new(c.join("drv")).output().unwrap();
        runs_alike(&String::from_utf8_lossy(&out.stdout), "C");
    }
    let st = export_code(&pea, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    if let Some(out) = st_runs(&st, "PidPea", 0.1, 1000, &pol("fb.", ".value", true), "printf(\"%.17g %.17g %d\\n\", fb.C_SP.value, fb.C_MV.value, (int)fb.C_STATEAUTACT.value);") {
        runs_alike(&out, "Structured Text");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// LevelLoopPEA as its manual's entry says: the level up to 1 m, 1.4 m from 300 s (1.43 at most), down
/// to 1.02 m in Operator at 10 %, back without a bump from 800 s, 1.4 m near 1420 s.
#[test]
fn the_level_loop_pea_controls_as_the_pol_says() {
    let at = run_at(EXAMPLES.iter().find(|e| e.0 == "LevelLoopPEA").unwrap().1);
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} not {v}", at(n, t));
    near("lt301.PV", 300.0, 1.015, 0.01);
    near("lt301.PV", 600.0, 1.428, 0.01);
    near("lt301.PV", 800.0, 1.023, 0.01);
    near("lt301.PV", 1420.0, 1.4, 0.01);
    assert_eq!((at("LIC301.MV", 700.0), at("LIC301.StateOpAct", 700.0), at("LIC301.Ti", 900.0)), (10.0, 1.0, 200.0));
    assert!((at("LIC301.MV", 800.25) - 10.0).abs() < 0.5, "taken over at 10 %: {}", at("LIC301.MV", 800.25));
}

/// FillingStationPEA as its manual's entry says: batches from 20, 521, 1001 (product 2 at 40 %), 1669
/// and 2337 s, the fill level 1.2 m from 2100 s, NB402's warning on the fifth, which ends at 2629.5 s
/// at 1.2 m; the POL's drain closed from 2500 s holds it, 1.21 m at the end, no sixth.
#[test]
fn the_filling_station_pea_fills_its_batches_as_the_pol_says() {
    let at = run_at(EXAMPLES.iter().find(|e| e.0 == "FillingStationPEA").unwrap().1);
    let batches = [19.5, 20.5, 520.5, 521.5, 1000.5, 1001.5, 1668.5, 1669.5, 2336.5, 2337.5, 2999.5].map(|t| at("count.y", t));
    assert_eq!(batches, [0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 5.0, 5.0], "batches started");
    assert_eq!((at("HC401.VOut", 100.0), at("HC401.VOut", 1200.0), at("QC401.VOut", 999.5), at("QC401.VOut", 1000.5), at("QC401.SrcManAct", 1000.5)), (80.0, 40.0, 1.0, 2.0, 1.0), "product 2 from 1000 s");
    assert_eq!((at("fill.Q", 2056.5), at("fill.Q", 2057.5), at("LS401.VOut", 2099.5), at("LS401.VOut", 2100.5), at("NB402.VWHAct", 2336.5), at("NB402.VWHAct", 2337.5), at("NB402.VAHAct", 2999.5)), (1.0, 0.0, 1.5, 1.2, 0.0, 1.0, 0.0));
    assert_eq!((at("fill.Q", 2629.0), at("fill.Q", 2630.0)), (1.0, 0.0), "the fifth ends at 1.2 m");
    assert_eq!((at("XV402.SrcManAct", 2501.0), at("XV402.VOut", 2999.5)), (1.0, 0.0), "the POL's drain, closed");
    assert!((at("lt401.PV", 2999.5) - 1.21).abs() < 0.01 && (at("LS401.VFbk", 300.0) - at("lt401.PV", 300.0)).abs() < 0.01, "{} {}", at("lt401.PV", 2999.5), at("LS401.VFbk", 300.0));
}

/// TransferPEA as its manual's entry says: TargetLevel 0.3 m applied service-wide at 10 s, taken at
/// once; the pump stopped while the receiver is not ready; route 2 from 250 s; Discharge done at 266 s,
/// Completing held until both valves are closed (Completed at 276 s); MovedLevel frozen from 100 s and
/// at the end.
#[test]
fn the_transfer_pea_runs_its_service_level_as_the_pol_says() {
    let at = run_at(EXAMPLES.iter().find(|e| e.0 == "TransferPEA").unwrap().1);
    assert_eq!((at("TargetLevel.VReq", 9.5), at("TargetLevel.VOut", 9.5), at("TargetLevel.VOut", 10.5)), (0.3, 0.5, 0.3), "applied by the service, taken at once");
    assert_eq!((at("pump_ACT.IsRunning", 149.5), at("pump_ACT.IsRunning", 175.0), at("pump_ACT.IsRunning", 202.0)), (1.0, 0.0, 1.0), "the receiver not ready");
    assert_eq!((at("v502_ACT.IsClosed", 240.0), at("v503_ACT.IsOpen", 265.0), at("v502_ACT.IsClosed", 265.0)), (0.0, 1.0, 1.0), "route 2");
    assert_eq!([265.5, 266.5, 275.5, 276.5].map(|t| at("Transfer.StateCur", t)), [64.0, 65536.0, 65536.0, 131072.0], "Completing held while a valve closes");
    assert!((at("MovedLevel.V", 110.0) - at("MovedLevel.V", 100.5)).abs() < 1e-9 && (at("MovedLevel.V", 599.5) - at("lt501.PV", 276.0)).abs() < 1e-3 && (at("MovedLevel.V", 130.0) - at("lt501.PV", 130.0)).abs() < 1e-9,
        "frozen by the POL, then at the end: {} {}", at("MovedLevel.V", 110.0), at("MovedLevel.V", 599.5));
}

/// Where the app's Properties link into the manual: each example's entry on its theme's page (its
/// name's anchor), a library part's in the reference (its full name's, unique where two classes share a
/// short name, as the two PIDControllers do).
#[test]
fn the_manual_has_each_example_s_entry_and_each_part_s() {
    let docs = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs"));
    for (name, _) in EXAMPLES {
        let page = super::example_page(name).unwrap_or_else(|| panic!("{name}: in no theme"));
        let (html, anchor) = page.split_once('#').unwrap();
        let md = std::fs::read_to_string(docs.join(html.replace(".html", ".md"))).unwrap();
        assert!(md.contains(&format!("{{#{anchor}}}")), "{name}: {page}");
    }
    assert_eq!(super::example_page("NoSuchExample"), None);
    let lib = std::fs::read_to_string(docs.join("reference/library.md")).unwrap();
    for c in ["Fabelica.Process.Vessels.StorageTank", "Fabelica.Automation.Control.PIDController", "Fabelica.Automation.Sampled.PIDController", "Fabelica.Automation.MTP.AnaManInt"] {
        assert!(lib.contains(&format!("<a id=\"{}\"></a>", c.to_lowercase().replace('.', "-"))), "{c}");
    }
}

/// A service's texts in its MTP (sheet 4, 2022-10, 6.2.6 and 9.3): TransferPEA's position texts, its
/// PosTextID from the logic in the run; a question with its answers; a TextSet in the manifest naming
/// the texts' hierarchy, each text by its number, the service referring to its lists; every data
/// assembly with its TagName and TagDescription.
#[test]
fn an_mtp_carries_its_service_s_texts() {
    let text = EXAMPLES.iter().find(|e| e.0 == "TransferPEA").unwrap().1;
    let at = run_at(text);
    assert_eq!([10.0, 100.0, 175.0, 270.0, 300.0].map(|t| at("Transfer.PosTextID", t)), [0.0, 1.0, 2.0, 3.0, 0.0], "pumping, waiting, closing the valves");
    let asked = text.replace("PositionTexts = {", "Questions = {\"Take receiver B?|Yes|No\", \"Stop \\\"now\\\"?|Stop\"}, PositionTexts = {");
    let pea = mtp::pea_of(&asked, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    let s = &pea.services[0];
    assert_eq!(s.positions, ["Pumping", "Waiting for the receiver", "Closing the valves"]);
    assert_eq!(s.questions, [("Take receiver B?".to_string(), vec!["Yes".to_string(), "No".into()]), ("Stop \"now\"?".to_string(), vec!["Stop".to_string()])]);
    // (an empty one between kept, the numbers after it as the logic's PosTextID and answers count them)
    let gap = asked.replace("\"Waiting for the receiver\"", "\"\", \"Waiting for the receiver\"").replace("|Yes|No", "|Yes||No|");
    let s = &mtp::pea_of(&gap, None, &[]).unwrap_or_else(|e| panic!("{e}")).services[0];
    assert_eq!((s.positions[2].as_str(), s.questions[0].1.len(), s.questions[0].1[2].as_str()), ("Waiting for the receiver", 3, "No"));
    let aml = mtp::aml(&pea, &mtp::MtpTarget::default(), "2026-12-06T00:00:00Z");
    let texts = mtp::gid(&["TransferPEA", "#Texts"]);
    assert!(aml.contains(&format!("RefBaseSystemUnitPath=\"MTPServiceSUCLib/TextSet\">\n        <ExternalInterface Name=\"AspectSetReference\"")) && aml.contains(&format!("<Value>{texts}</Value>")), "the TextSet");
    assert!(aml.contains("RefBaseSystemUnitPath=\"MTPTextSUCLib/ServicePosition/PositionText\">\n        <Attribute Name=\"Text\" AttributeDataType=\"xs:string\">\n          <Value>Waiting for the receiver</Value>"));
    assert!(aml.contains("<Value>Stop &quot;now&quot;?</Value>") && aml.contains("RefBaseSystemUnitPath=\"MTPTextSUCLib/ServiceInteraction/Question/Answer\""), "the questions");
    assert!(aml.contains(&format!("<RoleRequirements RefBaseRoleClassPath=\"MTPTextRCLib/HasTextReference/HasServicePosition\">\n        <Attribute Name=\"TextRef\" AttributeDataType=\"xs:string\" RefAttributeType=\"MTPTextATLib/TextRefAttributeType\">\n          <Value>{}</Value>", mtp::gid(&["TransferPEA", "#Texts", "Transfer", "Position"]))));
    assert!(aml.contains("<RoleClassLib Name=\"MTPTextRCLib\">") && aml.contains("<Attribute Name=\"TagName\" AttributeDataType=\"xs:string\">\n              <Value>MovedLevel</Value>"), "its role classes; its tags");
    assert!(aml.contains("      <Attribute Name=\"DeviceRevision\" AttributeDataType=\"xs:string\">\n        <Value>1.2.0</Value>"), "the manifest's revision its PeaInformationLabel's");
    // (one identity: a second label said, not the first one's taken silently)
    let info = text.lines().find(|l| l.contains("PeaInformationLabel Info(")).unwrap();
    let twice = text.replace(info, &format!("{info}\n{}", info.replace(" Info(", " Info2(")));
    assert!(mtp::pea_of(&twice, None, &[]).unwrap_err().starts_with("Info2: a second PeaInformationLabel"));
    // (none: no TextSet)
    let plain = mtp::pea_of(&text.replace("PositionTexts = {\"Pumping\", \"Waiting for the receiver\", \"Closing the valves\"}, ", ""), None, &[]).unwrap();
    assert!(!mtp::aml(&plain, &mtp::MtpTarget::default(), "2026-12-06T00:00:00Z").contains("TextSet"));
}

/// The texts the PEA gives at run time (VState0/1, a lock's In1Txt, the PeaInformationLabel's), String
/// parameters of their blocks: in the MTP with their values, in the PLC's frame as STRING fields that
/// start at them (no signals of the function block: GALEC knows no strings; iec2c takes them), in its
/// PLCopen XML as strings, on a virtual PEA's server as String nodes (the POL's own writable).
#[test]
fn a_pea_s_texts_are_in_its_mtp_its_frame_and_on_its_server() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let pea = format!("model TxtPea
  {MTP}.Service Svc {pl};
  {MTP}.Procedure P {pl};
  {MTP}.BinServParam Open(State0 = \"closed\", State1 = \"it's open\") {pl};
  {MTP}.PeaInformationLabel Info(Manufacturer = \"Fab21, HSD\", AssetId = \"A-1\") {pl};
  {MTP}.LockView4 Lock(Use1 = true, Text1 = \"level high\") {pl};
  {MTP}.BinView Shown(U = true, State0 = \"down\\nand \\\"out\\\"\") {pl};
equation
  connect(Svc.Procedures[1], P.Service);
  connect(P.Parameters, Open.Owner);
  P.Done = false;
  Svc.Fault = false;
  Lock.In1 = true;
end TxtPea;
");
    let p = mtp::pea_of(&pea, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    let aml = mtp::aml(&p, &mtp::MtpTarget::default(), "2026-12-06T00:00:00Z");
    let default = |b: &str, a: &str| p.blocks.iter().find(|x| x.name == b).and_then(|x| x.statics.iter().find(|(n, _)| *n == a)).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("{b}.{a}"));
    assert_eq!([default("Open", "VState0"), default("Open", "VState1"), default("Shown", "VState1"), default("Lock", "In1Txt"), default("Info", "Model"), default("Info", "Manufacturer")],
        ["closed", "it's open", "On", "level high", "TxtPea", "Fab21, HSD"]);
    // (a text's Modelica escapes read once: `\n` a line break, `\"` a quote)
    assert_eq!(default("Shown", "VState0"), "down\nand \"out\"");
    assert!(aml.contains("<Attribute Name=\"VState1\" AttributeDataType=\"xs:IDREF\">\n              <DefaultValue>it's open</DefaultValue>") && aml.contains("RefBaseSystemUnitPath=\"MTPDataObjectSUCLib/DataAssembly/PeaElement/PeaInformationLabel\""), "the MTP");
    // (the PLC's frame: STRING fields starting at their texts, not the block's signals)
    let dir = std::env::temp_dir().join(format!("fabelica-export-texts-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let st = export_code(&pea, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    for want in ["    VState0 : STRING;\n", "    Open : MTP_BinServParam := (VState0 := 'closed', VState1 := 'it$'s open', Sync := FALSE);\n", "    In1Txt : STRING;\n",
        "    Info : MTP_PeaInformationLabel := (AssetId := 'A-1', DeviceRevision := '1.0.0', Manufacturer := 'Fab21, HSD', Model := 'TxtPea');\n",
        "    Shown : MTP_BinView := (VState0 := 'down$Nand \"out\"', VState1 := 'On');\n"] {
        assert!(st.contains(want), "{want:?} in\n{st}");
    }
    assert!(!st.contains("Open_VState0") && !st.contains("Info_AssetId") && st.contains("Info_DeviceHealth"), "texts no signals of the block:\n{st}");
    if let Some(out) = st_runs(&st, "TxtPea", 0.1, 1, "", "printf(\"ok\\n\");") {
        assert_eq!(out, "ok\n", "iec2c takes the frame's texts");
    }
    let xml = export_code(&pea, Some(&dir), &[], CodeTarget::Plcopen, 0.1, &dir.join("xml")).unwrap_or_else(|e| panic!("{e}"));
    let xml = std::fs::read_to_string(xml.iter().find(|f| f.extension().is_some_and(|e| e == "xml")).unwrap()).unwrap();
    assert!(xml.contains("<type><string/></type>") && xml.contains("<value member=\"Manufacturer\"><simpleValue value=\"'Fab21, HSD'\"/></value>"), "{xml}");
    // (its type plate in the PLC's information model, VDI/VDE/NAMUR 2658-5.1: a program of its own, in a file of
    // its own, that sets the instance's variables through their addresses from the frame's label)
    let st = export_code(&pea, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st2")).unwrap_or_else(|e| panic!("{e}"));
    assert!(st.len() == 2 && st[1].ends_with("TxtPea_PeaDevice.st"), "{st:?}");
    let dev = std::fs::read_to_string(&st[1]).unwrap();
    for want in ["PROGRAM TxtPea_PeaDevice\n", "    pText : POINTER TO OpcUa_LocalizedText;\n", "pText := ADR(OPC_UA_Symbols.TxtPea_Device.Manufacturer);\npText^.Text.strContent := ADR(TxtPea_PEA.Info.Manufacturer);\npText^.Text.uLength := INT_TO_UDINT(LEN(TxtPea_PEA.Info.Manufacturer));\n",
        "pString := ADR(OPC_UA_Symbols.TxtPea_Device.AssetId);\npString^ := TxtPea_PEA.Info.AssetId;\n", "pNumber^ := INT_TO_DINT(TxtPea_PEA.Info.RevisionCounter);\n", "IF TxtPea_PEA.Info.DeviceHealth = 16#FF THEN\n    pHealth^ := DeviceHealthEnumeration.NORMAL;\n"] {
        assert!(dev.contains(want), "{want:?} in\n{dev}");
    }
    assert!(!dev.contains("DeviceManual"), "the optional one left out: the PLC makes no member of it unasked\n{dev}");
    let files = export_code(&pea, Some(&dir), &[], CodeTarget::Plcopen, 0.1, &dir.join("xml2")).unwrap_or_else(|e| panic!("{e}"));
    assert!(files.len() == 3 && files[1].ends_with("TxtPea_notes.txt") && files[2].ends_with("TxtPea_PeaDevice.xml"), "{files:?}");
    let (notes, dev) = (std::fs::read_to_string(&files[1]).unwrap(), std::fs::read_to_string(&files[2]).unwrap());
    assert!(dev.contains("<pou name=\"TxtPea_PeaDevice\" pouType=\"program\">") && dev.contains("<variable name=\"pText\">\n              <type><pointer><baseType><derived name=\"OpcUa_LocalizedText\"/></baseType></pointer></type>"), "{dev}");
    assert!(notes.contains("make an instance of TxtPeaType named TxtPea_Device") && notes.find("2658-5.1), if wanted") < notes.find("Not in the file"), "{notes}");
    _ = std::fs::remove_dir_all(&dir);
    // (a virtual PEA's String nodes, the POL's own writable)
    let (_, lifted, _) = mtp::lift_for_run(&load(&pea), None, &[]).unwrap().unwrap();
    let texts = mtp::texts(&lifted);
    for want in [("Open.VState0", "closed", false), ("Info.AssetId", "A-1", true), ("Info.Model", "TxtPea", false), ("Svc.InteractAddInfo", "", false)] {
        assert!(texts.iter().any(|(n, v, w)| n == want.0 && v == want.1 && *w == want.2), "{want:?} in {texts:?}");
    }
}

/// The lock views (sheet 3, 2020-09, tables 49 to 51): AND of the inputs used, In1 inverted, In3 not
/// used; OR of two; none used: 1. OutQC the least quality code of the inputs used (255: none given).
#[test]
fn mtp_lock_views_and_or_their_inputs() {
    // (the other inputs given, as a diagram's run gives its open ones)
    let rest = |from: usize, to: usize| (from..=to).map(|i| format!(", In{i} = true")).collect::<String>();
    let at = run_at(&format!("model Locks
  {MTP}.LockView4 A(Use1 = true, Invert1 = true, Use2 = true, In3 = false, In1 = time > 2, In2 = time < 4, In2QC = if time > 5 then 16 else 255, In4 = true);
  {MTP}.LockView8 O(And = false, Use1 = true, Use8 = true, In1 = time > 2 and time < 3, In8 = time > 6{});
  {MTP}.LockView16 N(In1 = false{});
  annotation(experiment(StopTime = 8, Interval = 0.1));
end Locks;
", rest(2, 7), rest(2, 16)));
    // (A: not In1 and In2, In3 not counted; O: In1 or In8; N: none used)
    assert_eq!([1.0, 3.0, 4.5, 5.5].map(|t| at("A.Out", t)), [1.0, 0.0, 0.0, 0.0]);
    assert_eq!([1.0, 2.5, 4.0, 7.0].map(|t| at("O.Out", t)), [0.0, 1.0, 0.0, 1.0]);
    assert_eq!((at("N.Out", 1.0), at("A.OutQC", 4.0), at("A.OutQC", 6.0), at("A.WQC", 6.0), at("A.Logic", 1.0), at("O.Logic", 1.0)), (1.0, 255.0, 16.0, 16.0, 1.0, 0.0));
}

/// StirredTankPEA as its manual's entry says: XV201 open at 10.5 s (its switch at 20.5), M201 waiting
/// for its Permit until 28.5, XV201 interlocked closed at 134.5; P201 reset at 190.5, running from 200.5
/// with XV202, the interlock gone at 222 (XV201 kept closed); P201's Protect at 413.5 stops it and closes
/// XV202 while M201 runs on; XV201 too slow from 500.5: MonDynErr at 515.5, closed at 516; M201 off at 550.5.
#[test]
fn the_stirred_tank_pea_locks_and_monitors() {
    let at = run_at(EXAMPLES.iter().find(|e| e.0 == "StirredTankPEA").unwrap().1);
    // (the value recorded at t, on its grid of 0.5 s: after that instant's tick)
    let on = |n: &str, t: f64| at(n, t - 0.25);
    let edge = |n: &str, t: f64, to: f64| assert_eq!((on(n, t - 0.5), on(n, t)), (1.0 - to, to), "{n} to {to} at {t} s");
    edge("XV201.Ctrl", 10.5, 1.0);
    edge("XV201.OpenFbk", 20.5, 1.0);
    edge("M201.FwdCtrl", 28.5, 1.0);
    edge("XV201.Ctrl", 134.5, 0.0);
    edge("XV201.SafePosAct", 134.5, 1.0);
    edge("P201.Protect", 190.5, 1.0);
    edge("P201.FwdCtrl", 200.5, 1.0);
    edge("XV202.Ctrl", 200.5, 1.0);
    edge("XV201.SafePosAct", 222.0, 0.0);
    edge("P201.FwdCtrl", 413.5, 0.0);
    edge("P201.Protect", 413.5, 0.0);
    edge("XV202.Ctrl", 413.5, 0.0);
    edge("XV201.MonDynErr", 515.5, 1.0);
    edge("XV201.Ctrl", 516.0, 0.0);
    edge("M201.FwdCtrl", 550.5, 0.0);
    assert_eq!((on("XV201.Ctrl", 300.0), on("M201.FwdCtrl", 450.0), on("M201.Permit", 450.0), on("XV201.MonDynErr", 600.0)), (0.0, 1.0, 0.0, 1.0), "kept closed; the agitator on without its Permit; the error held");
    assert!((on("lt201.PV", 190.0) - 1.66).abs() < 0.01 && (on("lt201.PV", 600.0) - 0.35).abs() < 0.01, "{} m full, {} m at the end", on("lt201.PV", 190.0), on("lt201.PV", 600.0));
}

/// IOLinkTank as its manual's entry says: left alone (the valve shut), the sensor's distance from
/// 1100 mm to 1344 mm in 600 s at 15 °C; the valve at 80 % (its set point and enable given as a PLC
/// would), Full from 231 s at 499 mm, the level at rest 192 mm below the sensor, 28.9 °C at 600 s.
#[test]
fn the_io_link_tank_fills_and_drains() {
    let text = EXAMPLES.iter().find(|e| e.0 == "IOLinkTank").unwrap().1;
    let at = run_at(text);
    let near = |a: f64, b: f64, tol: f64| (a - b).abs() < tol;
    assert!(near(at("Distance", 0.0), 1100.0, 0.1) && near(at("Distance", 600.0), 1343.8, 0.5) && near(at("Temperature", 600.0), 15.0, 0.01), "{} mm", at("Distance", 600.0));
    let open = text.lines().filter(|l| !l.contains("connect(Setpoint, position.u1)") && !l.contains("connect(Enable, enabled.u)")).collect::<Vec<_>>().join("\n")
        .replace("Modelica.Blocks.Math.BooleanToReal enabled ", "Modelica.Blocks.Math.BooleanToReal enabled(u = true) ")
        .replace("Modelica.Blocks.Math.Product position ", "Modelica.Blocks.Math.Product position(u1 = 80) ");
    let at = run_at(&open);
    assert!((at("Full", 230.0), at("Full", 232.0)) == (0.0, 1.0) && near(at("Position", 100.0), 80.0, 1e-3), "{} %", at("Position", 100.0));
    assert!(near(at("Distance", 600.0), 192.4, 0.5) && near(at("Temperature", 600.0), 28.89, 0.05), "{} mm, {} °C", at("Distance", 600.0), at("Temperature", 600.0));
}

/// DosingPEA as its manual's entry says, by hand: its recipe fills to 1.2 m and drains to 0.2 m. The
/// feed is Kvs 20 on 2 bar, 20*sqrt(2) m3/h of water (995.586 kg/m3): 7.822 kg/s, within 1 % (the tank's
/// inlet a little below the feed). Filling Starting at 12 s, Execute at 12.5 (CommandEn 856, a
/// self-completing procedure: Stop, Hold, Pause, Restart, Abort); the level 1.2 m after 0.9 m at 7.9 l/s
/// and V101's travel, Completing at 132 s, Completed a cycle later, at rest at 1.24 m; reset, Idle at
/// 200.5 s. Draining from 220.5 s, its pump from 221.5 s, Completed at 385 s near 0.2 m. Batch 7 applied
/// at 10 s, taken at once, in the tank as Fill starts. LevelLimits: below its warning low, 0.25 m, from
/// 377 s, no other limit reached; the pump switched once, no flutter.
#[test]
fn the_dosing_pea_runs_its_recipe() {
    let text = EXAMPLES.iter().find(|e| e.0 == "DosingPEA").unwrap().1;
    let at = run_at(text);
    // (the value recorded at t, on its grid of 0.5 s: after that instant's tick)
    let on = |n: &str, t: f64| at(n, t - 0.25);
    let state = |s: &str, t: f64| on(&format!("{s}.StateCur"), t);
    assert_eq!((state("Filling", 11.5), state("Filling", 12.0), state("Filling", 12.5), on("Filling.CommandEn", 12.5)), (16.0, 8.0, 64.0, 856.0));
    let feed = 20.0 * 2f64.sqrt() / 3600.0 * 995.586;
    assert!((on("v101.m_flow", 60.0) - feed).abs() < 0.01 * feed, "feed {} kg/s, by hand {feed}", on("v101.m_flow", 60.0));
    assert_eq!((state("Filling", 131.5), state("Filling", 132.0), state("Filling", 132.5)), (64.0, 65536.0, 131072.0));
    assert!((on("lt101.PV", 132.0) - 1.2).abs() < 0.01 && (on("lt101.PV", 190.0) - 1.24).abs() < 0.005, "{} m at 132 s, {} m at rest", on("lt101.PV", 132.0), on("lt101.PV", 190.0));
    assert_eq!((state("Filling", 200.0), state("Filling", 200.5), state("Draining", 220.5), on("PumpRunning.V", 221.0), on("PumpRunning.V", 221.5)), (32768.0, 16.0, 64.0, 0.0, 1.0));
    assert_eq!((state("Draining", 384.5), state("Draining", 385.0)), (65536.0, 131072.0));
    assert!((on("lt101.PV", 450.0) - 0.19).abs() < 0.005 && on("Batch.VOut", 9.5) == 1.0 && on("Batch.VOut", 10.5) == 7.0 && on("BatchInTank.V", 12.0) == 7.0, "{} m drained", on("lt101.PV", 450.0));
    assert_eq!((on("LevelLimits.VWLAct", 376.5), on("LevelLimits.VWLAct", 377.0), on("LevelLimits.VALAct", 600.0), on("LevelLimits.VWHAct", 150.0), on("PumpSwitching.VFlutAct", 400.0)), (0.0, 1.0, 0.0, 0.0, 0.0));
}

/// A file `within a.b;` in a folder that is no package of that name (a copy of a course's models
/// elsewhere): no package around it, it runs as a model of its own. Its root was taken as the folder
/// as many levels up as the `within` has names, whatever they were: from deep enough, /Users.
#[test]
fn a_file_within_a_package_it_is_not_in_runs_as_its_own() {
    let dir = std::env::temp_dir().join(format!("fabelica-within-{}", std::process::id())).join("copy").join("models");
    _ = std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("package.mo"), "within lectures;\npackage Examples\nend Examples;\n").unwrap();
    let text = "within lectures.Examples;\nmodel M\n  Real x(start = 1, fixed = true);\nequation\n  der(x) = -x;\n  annotation(experiment(StopTime = 1));\nend M;\n";
    std::fs::write(dir.join("M.mo"), text).unwrap();
    let (id, _, log) = run_to_end(&load(text), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let (_, y) = trace("x", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    assert!((y.last().unwrap() - (-1f64).exp()).abs() < 1e-3, "{y:?}");
    _ = std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
}

/// A PEA's operator picture (sheet 2): DosingPEA's plant parts are its objects, its drives, controllers,
/// MTP blocks and medium not; each valve and the pump show their active element (through their drives),
/// the level indicator its monitor before its view; its lines pipes and a measurement line whose ends meet
/// their ports, linked at the picture. An indicator wired to two views asks which; its annotation says it.
/// TransferPEA's joint a junction of three nozzles.
#[test]
fn a_pea_s_picture_is_its_plant() {
    let text = EXAMPLES.iter().find(|e| e.0 == "DosingPEA").unwrap().1;
    let pea = mtp::pea_of(text, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    let pic = pea.picture.as_ref().unwrap();
    let objs: Vec<(&str, &str, Option<&str>)> = pic.objects.iter().map(|o| (o.part.as_str(), o.tag.as_str(), o.link.as_deref())).collect();
    assert_eq!(objs, [("feed", "feed", None), ("v101", "V101", Some("V101")), ("tank", "tank", None), ("lt101", "LevelLimits", Some("LevelLimits")), ("pump", "P101", Some("P101")), ("v102", "V102", Some("V102")), ("sink", "sink", None)]);
    for l in &pic.lines {
        let (a, b) = (&pic.objects[l.a.0].ports[l.a.1], &pic.objects[l.b.0].ports[l.b.1]);
        assert_eq!(((a.x, a.y), (b.x, b.y)), (l.path[0], *l.path.last().unwrap()), "{l:?}");
    }
    assert_eq!((pic.lines.iter().filter(|l| !l.measure).count(), pic.lines.iter().filter(|l| l.measure).count()), (5, 1));
    let ml = pic.lines.iter().find(|l| l.measure).unwrap();
    assert_eq!((pic.objects[ml.a.0].part.as_str(), pic.objects[ml.b.0].part.as_str()), ("tank", "lt101"), "from what is measured to the indicator");
    // (a connection written without its line still a pipe; an indicator's output wired to a part no measurement line)
    let odd = text.replace("connect(pump.B, v102.A) annotation(Line(points = {{30, -20}, {60, -20}}, color = {168, 123, 0}, thickness = 1));", "connect(pump.B, v102.A);")
        .replace("connect(v102_ACT.Y, v102.Position)", "connect(lt101.PV, v102.Position)");
    assert!(odd.contains("connect(pump.B, v102.A);") && odd.contains("connect(lt101.PV, v102.Position)"));
    let op = mtp::pea_of(&odd, None, &[]).unwrap_or_else(|e| panic!("{e}")).picture.unwrap();
    assert_eq!((op.lines.iter().filter(|l| !l.measure).count(), op.lines.iter().filter(|l| l.measure).count()), (5, 1));
    assert_eq!(pic.objects.iter().find(|o| o.part == "sink").map(|o| o.rot), Some(180.0), "the sink mirrored: its flow right to left");
    assert!(pic.width <= 1920 && pic.height <= 1080 && (pic.width == 1920 || pic.height == 1080));
    let aml = mtp::aml(&pea, &mtp::MtpTarget::default(), "2026-12-06T00:00:00Z");
    let hmi = mtp::gid(&["DosingPEA", "#HMI"]);
    assert!(aml.contains(&format!("<InstanceHierarchy Name=\"HMI\" ID=\"{hmi}\">")) && aml.contains(&format!("<Value>{hmi}</Value>")), "the HMISet names the picture's hierarchy");
    let at_hmi = &aml[aml.find("<InstanceHierarchy Name=\"HMI\"").unwrap()..];
    assert!(at_hmi.contains(&format!("<Value>{}</Value>", mtp::gid(&["DosingPEA", "V101"]))), "a symbol's RefID its data assembly's");
    let links: Vec<&str> = aml.split("RefPartnerSide").skip(1).map(|s| s.split('"').nth(1).unwrap().split(':').next().unwrap()).collect();
    assert_eq!(links.len(), 24);
    assert!(links.iter().all(|id| aml.contains(&format!(" ID=\"{id}\""))), "every link between ports of the picture");
    // (two views on the indicator's value: which one, its annotation says)
    let two = text.replace("Fabelica.Automation.MTP.AnaMon LevelLimits", "Fabelica.Automation.MTP.AnaView LevelLimits");
    let e = mtp::pea_of(&two, None, &[]).unwrap_err();
    assert!(e.starts_with("lt101: ") && e.contains("Level, LevelLimits") && e.contains("__fabelica(hmi = \"Level\")"), "{e}");
    let lt = "\"Level transmitter\" annotation(Placement(transformation(origin = {12, 13}, extent = {{-10, -10}, {10, 10}}))";
    assert!(two.contains(lt));
    let said = two.replace(lt, &format!("{lt}, __fabelica(hmi = \"LevelLimits\")"));
    let p = mtp::pea_of(&said, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.picture.unwrap().objects.iter().find(|o| o.part == "lt101").and_then(|o| o.link.clone()).as_deref(), Some("LevelLimits"));
    assert!(mtp::pea_of(&two.replace(lt, &format!("{lt}, __fabelica(hmi = \"tank\")")), None, &[]).unwrap_err().contains("names no MTP block"));
    // (in the diagram's problems once; there too where the PEA's check stops before the picture, a procedure of no service)
    assert_eq!(lint_items(&load(&two), None, &[]).iter().filter(|f| f.message.contains("lt101: its symbol")).count(), 1);
    let cut = two.replace("connect(Filling.Procedures[1], Fill.Service)", "//");
    let found = lint_items(&load(&cut), None, &[]);
    assert!(found.iter().any(|f| f.message.starts_with("No MTP to export: Fill: a procedure of no service")) && found.iter().any(|f| f.inst == "lt101" && f.message.starts_with("Operator picture: lt101: ")), "{found:?}");
    // (no example's picture unclear: none said in its problems)
    for (name, text) in EXAMPLES {
        assert!(!lint_items(&load(text), None, &[]).iter().any(|f| f.message.starts_with("Operator picture")), "{name}");
    }
    let transfer = mtp::pea_of(EXAMPLES.iter().find(|e| e.0 == "TransferPEA").unwrap().1, None, &[]).unwrap();
    let j = transfer.picture.as_ref().unwrap().objects.iter().find(|o| o.part == "j501").unwrap();
    assert_eq!((j.shape, j.ports.iter().map(|q| q.name.as_str()).collect::<Vec<_>>()), (hmi::Shape::Junction, vec!["Nozzle1", "Nozzle2", "Nozzle3"]));
    // (an agitator shows its motor's active element, through its drive, as a pump does)
    let stirred = mtp::pea_of(EXAMPLES.iter().find(|e| e.0 == "StirredTankPEA").unwrap().1, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(stirred.picture.unwrap().objects.iter().find(|o| o.part == "stirrer").and_then(|o| o.link.clone()).as_deref(), Some("M201"));
}

/// DosingPEA's MTP carries the classes it names: every RefBaseSystemUnitPath, RefBaseClassPath and
/// RefAttributeType a class of a library in the file, nested as its path has it (what an AutomationML tool
/// resolves); a data assembly's class with its attributes and below its parent.
#[test]
fn an_mtp_carries_the_classes_it_names() {
    let text = EXAMPLES.iter().find(|e| e.0 == "DosingPEA").unwrap().1;
    let pea = mtp::pea_of(text, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    let aml = mtp::aml(&pea, &mtp::MtpTarget::default(), "2026-12-01T00:00:00Z");
    // (the classes the libraries define, by their paths: the writer puts each tag on a line of its own)
    let (mut stack, mut defined): (Vec<String>, std::collections::BTreeSet<String>) = (vec![], Default::default());
    for line in aml.lines().map(str::trim) {
        let name = |l: &str| l.split("Name=\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
        if ["<InterfaceClassLib ", "<SystemUnitClassLib ", "<AttributeTypeLib ", "<InterfaceClass ", "<SystemUnitClass ", "<AttributeType "].iter().any(|t| line.starts_with(t)) {
            stack.push(name(line));
            defined.insert(stack.join("/"));
            if line.ends_with("/>") {
                stack.pop();
            }
        } else if ["</InterfaceClassLib>", "</SystemUnitClassLib>", "</AttributeTypeLib>", "</InterfaceClass>", "</SystemUnitClass>", "</AttributeType>"].contains(&line) {
            stack.pop();
        }
    }
    let named: Vec<String> = ["RefBaseSystemUnitPath", "RefBaseClassPath", "RefAttributeType"].iter().flat_map(|r| aml.split(&format!(" {r}=\"")).skip(1).map(|p| p.split('"').next().unwrap().to_string()).collect::<Vec<_>>()).collect();
    assert!(named.len() > 100 && named.iter().all(|p| defined.contains(p)), "unresolved: {:?}", named.iter().filter(|p| !defined.contains(*p)).collect::<Vec<_>>());
    assert!(aml.contains("<SystemUnitClass Name=\"AnaMon\" RefBaseClassPath=\"MTPDataObjectSUCLib/DataAssembly/IndicatorElement/AnaView\">\n") && aml.contains("<Attribute Name=\"VAHLim\" AttributeDataType=\"xs:IDREF\" />"), "{aml}");
}

/// DosingPEA's MTP: its two services, Filling's procedure Fill (ProcedureID 1, self-completing) with its
/// three parameters, its process value and its report value, Draining's Drain and its configuration
/// parameter; each block a data assembly with an OPC UA item per attribute, read (1) or written (3); the
/// limits as given or as the class sets them, the unit's code. Its ids UUIDs of version 5 of its path (as
/// Python's uuid5 of NAMESPACE_URL and "fabelica:DosingPEA:Fill"); exported twice, the same bytes.
#[test]
fn a_diagram_s_mtp_is_its_pea() {
    let text = EXAMPLES.iter().find(|e| e.0 == "DosingPEA").unwrap().1;
    let pea = mtp::pea_of(text, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    let svc: Vec<(&str, Vec<(&str, usize, bool)>, &Vec<String>)> = pea.services.iter().map(|s| (s.name.as_str(), s.procedures.iter().map(|p| (p.name.as_str(), p.id, p.self_completing)).collect(), &s.config)).collect();
    assert_eq!(svc, vec![("Filling", vec![("Fill", 1, true)], &vec![]), ("Draining", vec![("Drain", 1, true)], &vec!["DrainLevel".to_string()])]);
    let fill = &pea.services[0].procedures[0];
    assert_eq!((&fill.params, &fill.values, &fill.reports), (&vec!["TargetLevel".to_string(), "Slow".into(), "Batch".into()], &vec!["FillLevel".to_string()], &vec!["FilledLevel".to_string()]));
    let statics = |n: &str| pea.blocks.iter().find(|b| b.name == n).unwrap().statics.iter().map(|(a, v)| format!("{a}={v}")).collect::<Vec<_>>().join(" ");
    assert_eq!((statics("TargetLevel"), statics("Batch"), statics("Level")), ("VMin=0.2 VMax=1.8 VSclMin=0.2 VSclMax=1.8 VUnit=1010".into(), "VMin=1 VMax=9999 VSclMin=1 VSclMax=9999 VUnit=0".into(), "VSclMin=0 VSclMax=2 VUnit=1010".into()));
    assert_eq!((mtp::gid(&["DosingPEA", "Fill"]), mtp::gid(&["DosingPEA", "TargetLevel", "VExt"])), ("65d8db2d-bf7f-5467-b55e-d2e0369d48a9".into(), "1396b41e-886e-5f3a-943d-47ed595fad5f".into()));
    let to = mtp::MtpTarget { endpoint: "opc.tcp://plc:4840".into(), namespace: "urn:plc".into(), ids: "|var|PLC.Application.GVL_MTP.{instance}.{attribute}".into() };
    let aml = mtp::aml(&pea, &to, "2026-11-30T12:00:00");
    // (each block's TagName and TagDescription, static: its name and its description in the diagram)
    assert!(aml.contains("<Attribute Name=\"TagName\" AttributeDataType=\"xs:string\">\n              <Value>TargetLevel</Value>\n            </Attribute>\n            <Attribute Name=\"TagDescription\" AttributeDataType=\"xs:string\">\n              <Value>Fill's level to reach, in m</Value>"), "{aml}");
    let items = pea.blocks.iter().map(|b| b.block.attrs.len()).sum::<usize>();
    assert_eq!(aml.matches("RefBaseClassPath=\"MTPCommunicationICLib/DataItem/OPCUAItem\"").count(), items);
    assert!(aml.contains("<Value>|var|PLC.Application.GVL_MTP.Filling.CommandExt</Value>") && aml.contains("<Value>opc.tcp://plc:4840</Value>") && aml.contains("<Value>urn:plc</Value>"), "{aml}");
    // (the POL's command written, its state read)
    let access = |item: &str| { let k = aml.find(&format!("Name=\"{item}\" ID=")).unwrap(); let rest = &aml[k..]; let a = rest.find("Name=\"Access\"").unwrap(); rest[a..].split("<Value>").nth(1).unwrap().split('<').next().unwrap().to_string() };
    assert_eq!((access("Filling.CommandExt"), access("Filling.StateCur"), access("TargetLevel.VExt"), access("TargetLevel.VOut")), ("3".into(), "1".into(), "3".into(), "1".into()));
    assert!(aml.contains("<DefaultValue>1010</DefaultValue>") && aml.contains("<Value>65d8db2d-bf7f-5467-b55e-d2e0369d48a9</Value>"), "{aml}");
    let dir = std::env::temp_dir().join(format!("fabelica-mtp-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    let once = mtp::export_mtp(text, None, &[], &to, "2026-11-30T12:00:00", &dir.join("a")).unwrap();
    let twice = mtp::export_mtp(text, None, &[], &to, "2026-11-30T12:00:00", &dir.join("b")).unwrap();
    for (a, b) in once.iter().zip(&twice) {
        assert_eq!(std::fs::read(a).unwrap(), std::fs::read(b).unwrap(), "{}", a.display());
    }
    assert_eq!(std::fs::read_to_string(&once[1]).unwrap(), aml);
    // (the type plate's NodeSets beside it, VDI/VDE/NAMUR 2658-5.1: the sheet's abstract PeaDeviceType with
    // the DI name plates' variables, the PEA's own type derived from it in its namespace)
    let names: Vec<String> = once.iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names[2..], ["VDI2658-5-1.NodeSet2.xml".to_string(), "DosingPEA.NodeSet2.xml".into()]);
    let (vdi, own) = (std::fs::read_to_string(&once[2]).unwrap(), std::fs::read_to_string(&once[3]).unwrap());
    assert!(vdi.contains("BrowseName=\"1:PeaDeviceType\" IsAbstract=\"true\"") && vdi.matches("<UAVariable ").count() == 15 && vdi.contains("BrowseName=\"2:Manufacturer\" ParentNodeId=\"ns=1;i=1001\" DataType=\"LocalizedText\"")
        && vdi.contains("<Reference ReferenceType=\"HasInterface\">ns=2;i=15035</Reference>") && vdi.contains("BrowseName=\"1:CommunicationSet\""), "{vdi}");
    assert!(own.contains("<Uri>urn:fabelica:pea:DosingPEA</Uri>") && own.contains("BrowseName=\"1:DosingPEAType\"") && own.contains("<Reference ReferenceType=\"HasSubtype\" IsForward=\"false\">ns=2;i=1001</Reference>"), "{own}");
    assert_eq!(mtp::utc(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_796_123_045)), "2026-12-01T11:04:05");
    _ = std::fs::remove_dir_all(&dir);
}

/// A diagram that is no PEA is said so: a procedure of no service, two procedures on one ProcedureID, a
/// parameter whose Owner is open, a value at a service's Configuration, a service without a procedure.
#[test]
fn an_mtp_says_what_makes_no_pea() {
    let blk = |cls: &str, n: &str| format!("  {MTP}.{cls} {n} annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n");
    let pea = |decls: &[(&str, &str)], conns: &[(&str, &str)]| {
        let src = format!("model P\n{}equation\n{}end P;\n", decls.iter().map(|(c, n)| blk(c, n)).collect::<String>(), conns.iter().map(|(a, b)| format!("  connect({a}, {b});\n")).collect::<String>());
        mtp::pea_of(&src, None, &[]).err().unwrap_or_default()
    };
    assert!(pea(&[("Service", "S"), ("Procedure", "P"), ("Procedure", "Q")], &[("S.Procedures[1]", "P.Service")]).contains("Q: a procedure of no service"));
    assert!(pea(&[("Service", "S"), ("Procedure", "P"), ("Procedure", "Q")], &[("S.Procedures[1]", "P.Service"), ("S.Procedures[1]", "Q.Service")]).contains("two procedures on one ProcedureID"));
    assert!(pea(&[("Service", "S"), ("Procedure", "P"), ("AnaServParam", "A")], &[("S.Procedures[1]", "P.Service")]).contains("A: its Owner is open"));
    assert!(pea(&[("Service", "S"), ("Procedure", "P"), ("AnaView", "V"), ("AnaProcessValueOut", "O")], &[("S.Procedures[1]", "P.Service"), ("S.Configuration", "O.Owner")]).contains("O: a AnaProcessValueOut is a procedure's value"));
    assert!(pea(&[("Service", "S")], &[]).contains("S: a service without a procedure"));
    // (a block named as an element of the MTP's own, its id that element's too)
    assert!(pea(&[("Service", "S"), ("Procedure", "P"), ("AnaView", "Services")], &[("S.Procedures[1]", "P.Service")]).starts_with("Services: a name the MTP's own structure has"));
    assert!(pea(&[("Service", "S"), ("Procedure", "P")], &[("S.Procedures[0]", "P.Service")]).contains("S.Procedures[0]: its elements are Procedures[1] and on"));
    // (SelfCompleting as an expression: not known, said; as false: a continuous procedure)
    let with = |m: &str| mtp::pea_of(&format!("model P\n{}{}equation\n  connect(S.Procedures[1], P.Service);\nend P;\n", blk("Service", "S"), blk("Procedure", "P").replace(" P annotation", &format!(" P({m}) annotation"))), None, &[]);
    assert!(with("SelfCompleting = 1 > 0").err().unwrap_or_default().contains("P.SelfCompleting: true or false, please"));
    assert!(!with("SelfCompleting = false").unwrap().services[0].procedures[0].self_completing && with("Ts = 0.1").unwrap().services[0].procedures[0].self_completing);
    // (said in the problems, at its part; DosingPEA none)
    let src = format!("model P\n{}{}equation\nend P;\n", blk("Service", "S"), blk("Procedure", "P"));
    let found = lint_items(&load(&src), None, &[]);
    assert!(found.iter().any(|f| f.inst == "P" && !f.error && f.message.starts_with("No MTP to export: P: a procedure of no service")), "{found:?}");
    let dosing = EXAMPLES.iter().find(|e| e.0 == "DosingPEA").unwrap().1;
    assert!(!lint_items(&load(dosing), None, &[]).iter().any(|f| f.message.contains("MTP")));
}

/// The MTP's unit codes are the library's: its Types.Unit's literals and its unitCode's codes, in order.
#[test]
fn the_mtp_unit_codes_are_the_library_s() {
    let f = FABELICA_LIB.split("function unitCode").nth(1).unwrap().split("end unitCode;").next().unwrap();
    let codes: Vec<(String, i32)> = f.split("u == Types.Unit.").skip(1).map(|c| { let (n, rest) = c.split_once(" then ").unwrap(); (n.to_string(), rest.split_whitespace().next().unwrap().parse().unwrap()) }).collect();
    let last: i32 = f.rsplit(" else ").next().unwrap().trim().trim_end_matches(';').parse().unwrap();
    let ours: Vec<(String, i32)> = mtp::UNITS.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    assert_eq!(codes, ours[..ours.len() - 1].to_vec());
    assert_eq!(last, ours[ours.len() - 1].1);
    let lits = FABELICA_LIB.split("type Unit = enumeration(").nth(1).unwrap().split(')').next().unwrap();
    assert_eq!(lits.split(", ").map(|l| l.split(' ').next().unwrap()).collect::<Vec<_>>(), mtp::UNITS.iter().map(|u| u.0).collect::<Vec<_>>());
}

/// The MSL's StateGraph is not exported as code (its steps and transitions decide each other in one
/// instant, which a cycle's code cannot order): said at the part, the library's StepChain named, in place
/// of the discretization's message about its initial equations.
#[test]
fn a_state_graph_is_not_exported_and_the_step_chain_is_named() {
    let text = "model SG\n  inner Modelica.StateGraph.StateGraphRoot stateGraphRoot annotation(Placement(transformation(extent = {{-10, 30}, {10, 50}})));\n  Modelica.StateGraph.InitialStep s1(nIn = 1, nOut = 1) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Modelica.StateGraph.TransitionWithSignal t1 annotation(Placement(transformation(extent = {{20, -10}, {40, 10}})));\n  Modelica.Blocks.Interfaces.BooleanInput go annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));\nequation\n  connect(s1.outPort[1], t1.inPort);\n  connect(t1.outPort, s1.inPort[1]);\n  connect(go, t1.condition);\nend SG;\n";
    let dir = std::env::temp_dir().join(format!("fabelica-stategraph-{}", std::process::id()));
    let e = export_code(text, Some(&dir), &[], CodeTarget::St, 0.5, &dir.join("st")).unwrap_err();
    assert!(e.contains("Modelica.StateGraph.") && e.contains("is not exported as code") && e.contains("Fabelica.Automation.Sequence") && e.contains("StepChain"), "{e}");
    _ = std::fs::remove_dir_all(&dir);
}

/// A sequence of steps and transitions (the library's Sequence) with a first step none enters, a
/// transition into two steps (parallel branches), a step with two transitions out and a join of the
/// two branches, two end steps: its declarations and connections, the condition of t0 as `c0`.
fn seq_net(c0: &str, extra: &str) -> String {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let s = "Fabelica.Automation.Sequence";
    format!("model Seq\n  {s}.InitialStep s1(nIn = 0) {pl};\n  {s}.Transition tf(Condition = go, nOut = 2) {pl};\n  {s}.Step s2(nOut = 2) {pl};\n  {s}.Step s3 {pl};\n  {s}.TransitionWithSignal t0 {pl};\n  {s}.Transition tj(nIn = 2, WaitTime = 1) {pl};\n  {s}.Step s4(nOut = 0) {pl};\n  {s}.Step s5(nOut = 0) {pl};\n{extra}equation\n  t0.Condition = {c0};\n  connect(s1.outPort[1], tf.inPort[1]);\n  connect(tf.outPort[1], s2.inPort[1]);\n  connect(tf.outPort[2], s3.inPort[1]);\n  connect(s2.outPort[1], t0.inPort[1]);\n  connect(s2.outPort[2], tj.inPort[1]);\n  connect(s3.outPort[1], tj.inPort[2]);\n  connect(t0.outPort[1], s4.inPort[1]);\n  connect(tj.outPort[1], s5.inPort[1]);\n  annotation(experiment(StopTime = 4, Interval = 0.05));\nend Seq;\n")
}

/// A superstate (#22): a SuperStep's chain, one level deeper, entered at its first step and left
/// from its end step; or aborted by the transition at its abortPort, from whichever step is active
/// and before the transitions inside (one that wants to in the same cycle, at 1.1 s and at 2.1 s,
/// does not fire), all its steps left; entered again, it starts at its first step.
fn superstate_src(abort_at: f64) -> String {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let s = "Fabelica.Automation.Sequence";
    format!("model SuperRun\n  model Production\n    extends {s}.SuperStep;\n    {s}.Step fill(nOut = 2, Reset = Abort) {pl};\n    {s}.Step heat(Reset = Abort) {pl};\n    {s}.Step rest(nIn = 2, Reset = Abort) {pl};\n    {s}.Transition t1(Condition = time > 1.0) {pl};\n    {s}.Transition tq(Condition = false) {pl};\n    {s}.Transition t2(Condition = time > 2.0) {pl};\n  equation\n    connect(enter, fill.inPort[1]);\n    connect(fill.outPort[1], t1.inPort[1]);\n    connect(fill.outPort[2], tq.inPort[1]);\n    connect(tq.outPort[1], rest.inPort[2]);\n    connect(t1.outPort[1], heat.inPort[1]);\n    connect(heat.outPort[1], t2.inPort[1]);\n    connect(t2.outPort[1], rest.inPort[1]);\n    connect(rest.outPort[1], leave);\n  end Production;\n  {s}.InitialStep idle {pl};\n  {s}.Transition start(Condition = time > 0.5) {pl};\n  Production prod {pl};\n  {s}.Transition done(Condition = time > 3.0) {pl};\n  {s}.Transition abort(Condition = time > {abort_at:?}) {pl};\n  {s}.Step fault(nOut = 0) {pl};\n  Fabelica.Interfaces.IntegerOutput state {pl};\nequation\n  state = (if idle.Active then 1 else 0) + (if prod.Active then 2 else 0) + (if prod.fill.Active then 4 else 0) + (if prod.heat.Active then 8 else 0) + (if prod.rest.Active then 16 else 0) + (if fault.Active then 32 else 0);\n  connect(idle.outPort[1], start.inPort[1]);\n  connect(start.outPort[1], prod.inPort[1]);\n  connect(prod.outPort[1], done.inPort[1]);\n  connect(done.outPort[1], idle.inPort[1]);\n  connect(prod.abortPort[1], abort.inPort[1]);\n  connect(abort.outPort[1], fault.inPort[1]);\n  annotation(experiment(StopTime = 4, Interval = 0.05));\nend SuperRun;\n")
}
/// A superstate aborted into itself starts again at its first step, the cycle after, its
/// transitions' waits anew; one inside another (Reset = Abort) is aborted with it, its steps too.
#[test]
fn a_superstate_restarts_and_one_inside_is_aborted_with_it() {
    let again = superstate_src(1.05).replace("  Fabelica.Automation.Sequence.Step fault(nOut = 0) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n", "").replace("Production prod", "Production prod(nIn = 2)")
        .replace("connect(abort.outPort[1], fault.inPort[1]);", "connect(abort.outPort[1], prod.inPort[2]);").replace(" + (if fault.Active then 32 else 0)", "").replace("abort(Condition = time > 1.05)", "abort(Condition = time > 1.05 and time < 1.15)").replace("Transition t1(Condition = time > 1.0)", "Transition t1(Condition = time > 1.0, WaitTime = 0.3)");
    assert!(!again.contains(" fault"), "{again}");
    let at = run_at(&again);
    // (the cycle after the abort none of its steps; fill entered anew, t1's wait of 0.3 s from then on)
    assert_eq!([0.75, 1.25, 1.35, 1.65, 1.75].map(|t| at("state", t)), [6.0, 2.0, 6.0, 6.0, 10.0], "aborted at 1.1 s into itself: fill again from 1.3 s, its wait anew");
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let s = "Fabelica.Automation.Sequence";
    let nest = format!("model SuperNest\n  model Inner\n    extends {s}.SuperStep;\n    {s}.Step i1(Reset = Abort) {pl};\n    {s}.Transition ti(Condition = time > 1.5) {pl};\n    {s}.Step i2(Reset = Abort) {pl};\n  equation\n    connect(enter, i1.inPort[1]);\n    connect(i1.outPort[1], ti.inPort[1]);\n    connect(ti.outPort[1], i2.inPort[1]);\n    connect(i2.outPort[1], leave);\n  end Inner;\n  model Outer\n    extends {s}.SuperStep;\n    {s}.Step s1(Reset = Abort) {pl};\n    {s}.Transition ta(Condition = time > 1.0) {pl};\n    Inner sub(Reset = Abort, nAbort = 0) {pl};\n    {s}.Transition tb(Condition = false) {pl};\n    {s}.Step s2(Reset = Abort) {pl};\n  equation\n    connect(enter, s1.inPort[1]);\n    connect(s1.outPort[1], ta.inPort[1]);\n    connect(ta.outPort[1], sub.inPort[1]);\n    connect(sub.outPort[1], tb.inPort[1]);\n    connect(tb.outPort[1], s2.inPort[1]);\n    connect(s2.outPort[1], leave);\n  end Outer;\n  {s}.InitialStep idle {pl};\n  {s}.Transition start(Condition = time > 0.5) {pl};\n  Outer top {pl};\n  {s}.Transition done(Condition = false) {pl};\n  {s}.Transition abort(Condition = time > 2.0) {pl};\n  {s}.Step fault(nOut = 0) {pl};\n  Fabelica.Interfaces.IntegerOutput state {pl};\nequation\n  state = (if idle.Active then 1 else 0) + (if top.Active then 2 else 0) + (if top.s1.Active then 4 else 0) + (if top.sub.Active then 8 else 0) + (if top.sub.i1.Active then 16 else 0) + (if top.sub.i2.Active then 32 else 0) + (if fault.Active then 64 else 0);\n  connect(idle.outPort[1], start.inPort[1]);\n  connect(start.outPort[1], top.inPort[1]);\n  connect(top.outPort[1], done.inPort[1]);\n  connect(done.outPort[1], idle.inPort[1]);\n  connect(top.abortPort[1], abort.inPort[1]);\n  connect(abort.outPort[1], fault.inPort[1]);\n  annotation(experiment(StopTime = 3, Interval = 0.05));\nend SuperNest;\n");
    let at = run_at(&nest);
    assert_eq!([0.75, 1.25, 1.75, 2.25].map(|t| at("state", t)), [6.0, 26.0, 42.0, 64.0], "the outer one aborted at 2.1 s while the inner one is at i2");
    // (the inner one aborted into itself at 1.3 s, the outer one aborted the cycle after, as the inner
    // one would enter its first step anew: none of its steps after it)
    let again = nest.replace("Inner sub(Reset = Abort, nAbort = 0)", "Inner sub(Reset = Abort, nIn = 2)")
        .replace("    {s}.Step s2(Reset = Abort) {pl};\n".replace("{s}", "Fabelica.Automation.Sequence").replace("{pl}", pl).as_str(), &format!("    Fabelica.Automation.Sequence.Step s2(Reset = Abort) {pl};\n    Fabelica.Automation.Sequence.Transition ra(Condition = time > 1.25 and time < 1.35) {pl};\n"))
        .replace("    connect(s2.outPort[1], leave);\n", "    connect(s2.outPort[1], leave);\n    connect(sub.abortPort[1], ra.inPort[1]);\n    connect(ra.outPort[1], sub.inPort[2]);\n")
        .replace("abort(Condition = time > 2.0)", "abort(Condition = time > 1.35)");
    assert!(again.contains("connect(ra.outPort[1], sub.inPort[2])") && again.contains("Transition ra("), "{again}");
    let at = run_at(&again);
    assert_eq!([1.25, 1.55, 2.25].map(|t| at("state", t)), [26.0, 64.0, 64.0], "aborted with the outer one the cycle after it was aborted into itself");
    // (two aborts wanting at once: abortPort[1]'s, its fault; the other's never)
    let two = superstate_src(1.55).replace("Production prod", "Production prod(nAbort = 2)")
        .replace("  Fabelica.Interfaces.IntegerOutput state", "  {s}.Transition abort2(Condition = time > 1.55) {pl};\n  {s}.Step fault2(nOut = 0) {pl};\n  Fabelica.Interfaces.IntegerOutput state")
        .replace(" + (if fault.Active then 32 else 0)", " + (if fault.Active then 32 else 0) + (if fault2.Active then 64 else 0)")
        .replace("  connect(abort.outPort[1], fault.inPort[1]);\n", "  connect(abort.outPort[1], fault.inPort[1]);\n  connect(prod.abortPort[2], abort2.inPort[1]);\n  connect(abort2.outPort[1], fault2.inPort[1]);\n");
    let at = run_at(&two.replace("{s}", s).replace("{pl}", pl));
    assert_eq!([1.25, 1.75].map(|t| at("state", t)), [10.0, 32.0], "two aborts at 1.6 s: the first port's");
}

#[test]
fn a_superstate_is_left_or_aborted() {
    // (idle 1, the superstate 2, its fill 4, heat 8, rest 16, fault 32)
    for (abort_at, want) in [(10.0, [6.0, 10.0, 18.0, 1.0, 6.0]), (1.05, [6.0, 32.0, 32.0, 32.0, 32.0]), (2.05, [6.0, 10.0, 32.0, 32.0, 32.0])] {
        let at = run_at(&superstate_src(abort_at));
        let got: Vec<f64> = [0.75, 1.25, 2.25, 3.25, 3.35].iter().map(|t| at("state", *t)).collect();
        assert_eq!(got, want, "aborted at {abort_at} s: the states at 0.75, 1.25, 2.25, 3.25, 3.35 s");
    }
}

/// A superstate left by two transitions (nOut = 2), both of which want at once: the first, outPort[1];
/// one that a timeout aborts into itself (WaitTime 2 s): each time its first step anew, the timeout's
/// wait from 0, not firing on every cycle after the first. Both exported as C, which compiles.
#[test]
fn a_superstate_has_two_ways_out_and_a_timeout_restarts_it() {
    let s = "Fabelica.Automation.Sequence";
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let p = format!("model P\n  extends {s}.SuperStep;\n  {s}.Step s1(Reset = Abort, Ts = Ts) {pl};\n  {s}.Transition t(WaitTime = 0.5, Ts = Ts) {pl};\n  {s}.Step s2(Reset = Abort, Ts = Ts) {pl};\nequation\n  connect(enter, s1.inPort[1]);\n  connect(s1.outPort[1], t.inPort[1]);\n  connect(t.outPort[1], s2.inPort[1]);\n  connect(s2.outPort[1], leave);\nend P;\n");
    let dir = std::env::temp_dir().join(format!("fabelica-super-two-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("P.mo"), &p).unwrap();
    let two = format!("model Two\n  {s}.InitialStep idle(nIn = 0) {pl};\n  {s}.Transition t0 {pl};\n  P p(nOut = 2, nAbort = 0) {pl};\n  {s}.Transition ta(WaitTime = 0.3) {pl};\n  {s}.Transition tb(WaitTime = 0.3) {pl};\n  {s}.Step a(nOut = 0) {pl};\n  {s}.Step b(nOut = 0) {pl};\nequation\n  connect(idle.outPort[1], t0.inPort[1]);\n  connect(t0.outPort[1], p.inPort[1]);\n  connect(p.outPort[1], ta.inPort[1]);\n  connect(ta.outPort[1], a.inPort[1]);\n  connect(p.outPort[2], tb.inPort[1]);\n  connect(tb.outPort[1], b.inPort[1]);\n  annotation(experiment(StopTime = 2, Interval = 0.05));\nend Two;\n");
    let lp = format!("model Loop\n  {s}.InitialStep idle {pl};\n  {s}.Transition t0 {pl};\n  P p(nIn = 2) {pl};\n  {s}.Transition ta(WaitTime = 2) {pl};\n  {s}.Transition tout(Condition = false) {pl};\nequation\n  connect(idle.outPort[1], t0.inPort[1]);\n  connect(t0.outPort[1], p.inPort[1]);\n  connect(p.abortPort[1], ta.inPort[1]);\n  connect(ta.outPort[1], p.inPort[2]);\n  connect(p.outPort[1], tout.inPort[1]);\n  connect(tout.outPort[1], idle.inPort[1]);\n  annotation(experiment(StopTime = 7, Interval = 0.05));\nend Loop;\n");
    let run = |text: &str, names: &[&str]| {
        let (id, _, log) = run_to_end(&load(text), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
        names.iter().map(|n| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")).1).collect::<Vec<_>>()
    };
    let y = run(&two, &["a.Active", "b.Active"]);
    assert_eq!((*y[0].last().unwrap(), *y[1].last().unwrap()), (1.0, 0.0), "both want: outPort[1]'s");
    let y = run(&lp, &["p.s1.Active", "ta.Fire"]);
    let rises = |v: &[f64]| v.windows(2).filter(|w| w[0] == 0.0 && w[1] == 1.0).count() + (v[0] == 1.0) as usize;
    assert_eq!((rises(&y[0]), rises(&y[1])), (4, 3), "entered at 0.1 s, then anew after each of three timeouts");
    // (the batch repeated through a step between its way out and its way back in: its timeout counts
    // each pass, 0.8 s, and never reaches its 1.5 s)
    let again = format!("model Again\n  {s}.InitialStep idle(nIn = 0) {pl};\n  {s}.Transition t0 {pl};\n  P p(nIn = 2) {pl};\n  {s}.Transition ta(WaitTime = 1.5) {pl};\n  {s}.Step fault(nOut = 0) {pl};\n  {s}.Transition tagain {pl};\n  {s}.Step between {pl};\n  {s}.Transition tback {pl};\nequation\n  connect(idle.outPort[1], t0.inPort[1]);\n  connect(t0.outPort[1], p.inPort[1]);\n  connect(p.abortPort[1], ta.inPort[1]);\n  connect(ta.outPort[1], fault.inPort[1]);\n  connect(p.outPort[1], tagain.inPort[1]);\n  connect(tagain.outPort[1], between.inPort[1]);\n  connect(between.outPort[1], tback.inPort[1]);\n  connect(tback.outPort[1], p.inPort[2]);\n  annotation(experiment(StopTime = 5, Interval = 0.05));\nend Again;\n");
    let y = run(&again, &["fault.Active", "p.s1.Active"]);
    assert!(y[0].iter().all(|v| *v == 0.0) && rises(&y[1]) >= 5, "no timeout, a pass every 0.8 s: {} passes", rises(&y[1]));
    for (name, text) in [("Two", &two), ("Loop", &lp)] {
        let out = dir.join(format!("c_{name}"));
        export_code(text, Some(&dir), &[], CodeTarget::C, 0.1, &out).unwrap_or_else(|e| panic!("{name}: {e}"));
        if std::process::Command::new("cc").arg("--version").output().is_ok() {
            let built = std::process::Command::new("cc").current_dir(&out).args(["-std=c99", "-c", &format!("{name}.c")]).output().unwrap();
            assert!(built.status.success(), "{name}: {}", String::from_utf8_lossy(&built.stderr));
        }
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// SuperCtl (#22): a sequence whose superstate Production (fill, heat, rest) a transition aborts
/// into fault, from which it goes back to idle; its conditions inputs. (Production.mo, SuperCtl.mo)
fn super_ctl() -> (String, String) {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let s = "Fabelica.Automation.Sequence";
    let inp = |n: &str| format!("  Fabelica.Interfaces.BooleanInput {n} {pl};\n");
    let production = format!("model Production\n  extends {s}.SuperStep;\n{}  {s}.Step fill(Reset = Abort, Ts = Ts) {pl};\n  {s}.Step heat(Reset = Abort, Ts = Ts) {pl};\n  {s}.Step rest(Reset = Abort, Ts = Ts) {pl};\n  {s}.Transition t1(Condition = c1, Ts = Ts) {pl};\n  {s}.Transition t2(Condition = c2, Ts = Ts) {pl};\nequation\n  connect(enter, fill.inPort[1]);\n  connect(fill.outPort[1], t1.inPort[1]);\n  connect(t1.outPort[1], heat.inPort[1]);\n  connect(heat.outPort[1], t2.inPort[1]);\n  connect(t2.outPort[1], rest.inPort[1]);\n  connect(rest.outPort[1], leave);\nend Production;\n", inp("c1") + &inp("c2"));
    let ctl = format!("model SuperCtl\n{}  Fabelica.Interfaces.IntegerOutput state {pl};\n  {s}.InitialStep idle(nIn = 2) {pl};\n  {s}.Transition start(Condition = go) {pl};\n  Production prod {pl};\n  {s}.Transition done(Condition = dn) {pl};\n  {s}.Transition abort(Condition = ab) {pl};\n  {s}.Step fault {pl};\n  {s}.Transition back(Condition = dn) {pl};\nequation\n  state = (if idle.Active then 1 else 0) + (if prod.Active then 2 else 0) + (if prod.fill.Active then 4 else 0) + (if prod.heat.Active then 8 else 0) + (if prod.rest.Active then 16 else 0) + (if fault.Active then 32 else 0);\n  connect(c1, prod.c1);\n  connect(c2, prod.c2);\n  connect(idle.outPort[1], start.inPort[1]);\n  connect(start.outPort[1], prod.inPort[1]);\n  connect(prod.outPort[1], done.inPort[1]);\n  connect(done.outPort[1], idle.inPort[1]);\n  connect(prod.abortPort[1], abort.inPort[1]);\n  connect(abort.outPort[1], fault.inPort[1]);\n  connect(fault.outPort[1], back.inPort[1]);\n  connect(back.outPort[1], idle.inPort[2]);\nend SuperCtl;\n", ["go", "c1", "c2", "ab", "dn"].map(inp).concat());
    (production, ctl)
}

/// A NaN compared (#7): as C and as Structured Text the same, its comparison false, `<>` too, and
/// its NAN signal (the C's status 4, the ST's NanSignal), also of a comparison nothing reads.
/// (The C part not without a C compiler, the ST's not without iec2c.)
#[test]
fn a_nan_compared_is_signalled_as_the_c_does() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let ctl = format!("model Nc\n  Fabelica.Interfaces.RealInput X {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  discrete Boolean b(start = false) \"compared, read by none\";\n  discrete Real y(start = 0);\nequation\n  when sample(0, 0.1) then\n    b = X > 1;\n    y = if X <> 0 then 1 else 2;\n  end when;\n  Y = y;\nend Nc;\n");
    let dir = std::env::temp_dir().join(format!("fabelica-export-nan-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let st = std::fs::read_to_string(&export_code(&ctl, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"))[0]).unwrap();
    assert!(st.contains("b := (X > 1.0);") && st.contains("AND NOT ((X <> X))"), "{st}");
    // (X 3 but NaN at the third cycle: Y 1, there 2)
    let want = |k: usize| if k == 2 { (2.0, 1.0) } else { (1.0, 0.0) };
    if let Some(out) = st_runs(&st, "Nc", 0.1, 5, "fb.X.value = k == 2 ? NAN : 3.0;", "printf(\"%g %d %d\\n\", fb.Y.value, (int)fb.ERROR.value, (int)fb.NANSIGNAL.value);") {
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!((v[0], v[1], v[2]), (want(k).0, 0.0, want(k).1), "ST cycle {k}");
        }
    }
    export_code(&ctl, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    if std::process::Command::new("cc").arg("--version").output().is_ok() {
        let c = dir.join("c");
        std::fs::write(c.join("drv.c"), "#include <math.h>\n#include <stdio.h>\n#include \"Nc.h\"\nint main(void) {\n  static NcState s;\n  Nc_startup(&s);\n  for (int k = 0; k < 5; k++) {\n    s.X = k == 2 ? NAN : 3.0f;\n    Nc_dostep(&s);\n    printf(\"%g %u\\n\", (double)s.Y, (unsigned)s.rumoca_galec_error_signal_status);\n  }\n  return 0;\n}\n").unwrap();
        let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "Nc.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        for (k, l) in String::from_utf8_lossy(&std::process::Command::new(c.join("drv")).output().unwrap().stdout).lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!((v[0], v[1]), (want(k).0, 4.0 * want(k).1), "C cycle {k}");
        }
    }
    // (a conversion to an integer of a NaN: 0 and the NAN signal, in the ST as in the C, the call going on)
    let ni = format!("model Ni\n  Fabelica.Interfaces.RealInput X {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  discrete Integer n(start = 0);\nequation\n  when sample(0, 0.1) then\n    n = integer(X);\n  end when;\n  Y = n;\nend Ni;\n");
    let want = |k: usize| if k == 2 { (0.0, 1.0) } else { (3.0, 0.0) };
    let st = std::fs::read_to_string(&export_code(&ni, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st_i")).unwrap_or_else(|e| panic!("{e}"))[0]).unwrap();
    assert!(st.contains("NanSignal := TRUE;"), "{st}");
    if let Some(out) = st_runs(&st, "Ni", 0.1, 5, "fb.X.value = k == 2 ? NAN : 3.0;", "printf(\"%g %d %d\\n\", fb.Y.value, (int)fb.ERROR.value, (int)fb.NANSIGNAL.value);") {
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!((v[0], v[1], v[2]), (want(k).0, 0.0, want(k).1), "ST integer cycle {k}");
        }
    }
    export_code(&ni, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c_i")).unwrap_or_else(|e| panic!("{e}"));
    if std::process::Command::new("cc").arg("--version").output().is_ok() {
        let c = dir.join("c_i");
        std::fs::write(c.join("drv.c"), "#include <math.h>\n#include <stdio.h>\n#include \"Ni.h\"\nint main(void) {\n  static NiState s;\n  Ni_startup(&s);\n  for (int k = 0; k < 5; k++) {\n    s.X = k == 2 ? NAN : 3.0f;\n    Ni_dostep(&s);\n    printf(\"%g %u\\n\", (double)s.Y, (unsigned)s.rumoca_galec_error_signal_status);\n  }\n  return 0;\n}\n").unwrap();
        let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "Ni.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        for (k, l) in String::from_utf8_lossy(&std::process::Command::new(c.join("drv")).output().unwrap().stdout).lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!((v[0], v[1]), (want(k).0, 4.0 * want(k).1), "C integer cycle {k}");
        }
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// A superstate exported (#22): as C and as Structured Text it runs as its run does, cycle by cycle,
/// through an abort in the cycle a transition inside wants to fire, the way back and in again.
/// (The C part not without a C compiler, the ST's not without iec2c.)
#[test]
fn a_superstate_exported_runs_as_its_run_does() {
    let (production, ctl) = super_ctl();
    let dir = std::env::temp_dir().join(format!("fabelica-export-super-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Production.mo"), &production).unwrap();
    std::fs::write(dir.join("SuperCtl.mo"), &ctl).unwrap();
    // (the abort's pulse in the cycle t2 wants to fire; the way back and done from 3.05 to 3.65 s)
    let (go, c1, c2, ab, dn) = ("t > 0.55", "t > 1.05", "t > 2.05", "t > 2.05 && t < 2.15", "t > 3.05 && t < 3.65");
    let run = format!("model Run\n  SuperCtl ctl;\nequation\n  ctl.go = {};\n  ctl.c1 = {};\n  ctl.c2 = {};\n  ctl.ab = {};\n  ctl.dn = {};\n  annotation(experiment(StopTime = 5, Interval = 0.05));\nend Run;\n", go.replace('t', "time"), c1.replace('t', "time"), c2.replace('t', "time"), ab.replace('t', "time").replace("&&", "and"), dn.replace('t', "time").replace("&&", "and"));
    let (id, _, log) = run_to_end(&load(&run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("ctl.state", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    let state = |s: f64| y[t.iter().position(|v| *v >= s - 1e-9).unwrap()];
    let runs_alike = |out: &str, lang: &str| {
        let mut seen = vec![];
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!((v[0], v[1]), (state(k as f64 * 0.1 + 0.05), 0.0), "cycle {k}: the steps in {lang}, in its run");
            if seen.last() != Some(&(v[0] as i32)) {
                seen.push(v[0] as i32);
            }
        }
        // (idle; the superstate at fill, heat; aborted; back; in again at fill, heat, rest; out)
        assert_eq!(seen, [1, 6, 10, 32, 1, 6, 10, 18, 1, 6, 10, 18], "{lang}: the states one after the other");
    };
    let set = format!("s.go = {go};\n    s.c1 = {c1};\n    s.c2 = {c2};\n    s.ab = {ab};\n    s.dn = {dn};");
    export_code(&ctl, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    if std::process::Command::new("cc").arg("--version").output().is_ok() {
        let driver = format!("#include <stdio.h>\n#include \"SuperCtl.h\"\nint main(void) {{\n  static SuperCtlState s;\n  SuperCtl_startup(&s);\n  for (int k = 0; k < 49; k++) {{\n    double t = k*0.1;\n    {set}\n    SuperCtl_dostep(&s);\n    printf(\"%d %u\\n\", (int)s.state, (unsigned)s.rumoca_galec_error_signal_status);\n  }}\n  return 0;\n}}\n");
        let c = dir.join("c");
        std::fs::write(c.join("drv.c"), driver).unwrap();
        let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "SuperCtl.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        runs_alike(&String::from_utf8_lossy(&std::process::Command::new(c.join("drv")).output().unwrap().stdout), "C");
    }
    let st = export_code(&ctl, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    // (a superstate of a Ts of its own: at the export's cycle, its blocks with it, the code the same)
    let own = export_code(&ctl.replace("  Production prod ", "  Production prod(Ts = 0.5) "), Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st_ts")).unwrap_or_else(|e| panic!("{e}"));
    let body = |f: &std::path::PathBuf| { let t = std::fs::read_to_string(f).unwrap(); t[t.find("*)").unwrap()..].to_string() };
    assert_eq!(body(&own[0]), body(&st[0]), "a superstate's Ts at the export's cycle");
    // (a block inside at a cycle of its own: refused, it would miss the abort)
    std::fs::write(dir.join("Production.mo"), production.replace("Step heat(Reset = Abort, Ts = Ts)", "Step heat(Reset = Abort, Ts = 0.1)")).unwrap();
    let e = export_code(&ctl, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st_own")).unwrap_err();
    assert!(e.starts_with("prod: heat in its class Production runs at a cycle of its own"), "{e}");
    // (in a superstate inside one too)
    std::fs::write(dir.join("Wrap.mo"), "model Wrap\n  extends Fabelica.Automation.Sequence.SuperStep;\n  Production prod(Reset = Abort, nAbort = 0, Ts = Ts);\nequation\n  connect(enter, prod.inPort[1]);\n  connect(prod.outPort[1], leave);\nend Wrap;\n").unwrap();
    assert_eq!(super::export::own_cycle(&MoLib::for_dir(Some(&dir), &[]), "Wrap", 0), Some(("heat".to_string(), "Production".to_string())));
    std::fs::write(dir.join("More.mo"), "model More\n  extends Production;\nend More;\n").unwrap();
    assert_eq!(super::export::own_cycle(&MoLib::for_dir(Some(&dir), &[]), "More", 0), Some(("heat".to_string(), "Production".to_string())), "its blocks inherited");
    std::fs::remove_file(dir.join("More.mo")).unwrap();
    std::fs::remove_file(dir.join("Wrap.mo")).unwrap();
    std::fs::write(dir.join("Production.mo"), &production).unwrap();
    if let Some(out) = st_runs(&std::fs::read_to_string(&st[0]).unwrap(), "SuperCtl", 0.1, 49, &set.replace("s.", "fb.").replace(" = ", ".value = ").replace("fb.go", "fb.GO").replace("fb.c1", "fb.C1").replace("fb.c2", "fb.C2").replace("fb.ab", "fb.AB").replace("fb.dn", "fb.DN"), "printf(\"%d %d\\n\", (int)fb.STATE.value, (int)fb.ERROR.value);") {
        runs_alike(&out, "Structured Text");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// The Check of a superstate (#22): outside a step, whose abort's transition at abortPort goes
/// first (its fault step reached, nothing open); inside, a step its abort does not reset is said.
#[test]
fn a_superstate_is_checked() {
    let (production, ctl) = super_ctl();
    let dir = std::env::temp_dir().join(format!("fabelica-check-super-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Production.mo"), &production).unwrap();
    std::fs::write(dir.join("SuperCtl.mo"), &ctl).unwrap();
    let said = |text: &str| -> Vec<String> {
        let ps = match check_model(text, Some(&dir), &[]) { Ok(c) => c.problems, Err(e) => e };
        ps.into_iter().map(|p| format!("{}: {}", p.inst.unwrap_or_default(), p.message)).collect()
    };
    assert_eq!(said(&ctl), Vec::<String>::new());
    assert_eq!(said(&production), Vec::<String>::new());
    // (a class extending Production: its enter and leave connected there, nothing said of them; one
    // that names its extends of an icon first: said at the SuperStep clause)
    assert_eq!(said("model P2\n  extends Production;\nend P2;\n"), Vec::<String>::new());
    let iconed = production.replace("  extends Fabelica.Automation.Sequence.SuperStep;\n", "  extends Modelica.Icons.Example;\n  extends Fabelica.Automation.Sequence.SuperStep;\n").replace("  connect(rest.outPort[1], leave);\n", "");
    let c = check_model(&iconed, Some(&dir), &[]).map(|c| c.problems).unwrap_or_else(|e| e);
    let leave = c.iter().find(|p| p.message.starts_with("leave is not connected")).expect("leave said");
    assert!(iconed[..leave.from.unwrap()].ends_with("  extends Modelica.Icons.Example;\n  "), "at the SuperStep clause");
    let unreset = production.replace("Step heat(Reset = Abort, Ts = Ts)", "Step heat(Ts = Ts)");
    assert!(said(&unreset).iter().any(|p| p == "heat: heat is not left when the superstate is aborted: set its Reset = Abort"), "{:?}", said(&unreset));
    // (a parallel branch inside that does not come to its end step: left behind)
    let side = production.replace("Transition t1(Condition = c1, Ts = Ts)", "Transition t1(Condition = c1, nOut = 2, Ts = Ts)").replace("equation\n", "  Fabelica.Automation.Sequence.Step side(Reset = Abort, nOut = 0, Ts = Ts) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(t1.outPort[2], side.inPort[1]);\n");
    assert!(said(&side).iter().any(|p| p.starts_with("rest: the superstate can be left from rest while side is still active")), "{:?}", said(&side));
    // (a superstate inside one, without its Reset)
    let wrap = "model Wrap\n  extends Fabelica.Automation.Sequence.SuperStep;\n  Fabelica.Interfaces.BooleanInput c1 annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.BooleanInput c2 annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\n  Production prod(c1 = c1, c2 = c2) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(enter, prod.inPort[1]);\n  connect(prod.outPort[1], leave);\nend Wrap;\n";
    assert!(said(wrap).iter().any(|p| p == "prod: prod is not left when the superstate is aborted: set its Reset = Abort"), "{:?}", said(wrap));
    // (a second abort whose condition holds only where the first's does: never)
    let two = ctl.replace("Production prod ", "Production prod(nAbort = 2) ").replace("equation\n", "  Fabelica.Automation.Sequence.Transition abort2(Condition = ab and go) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(prod.abortPort[2], abort2.inPort[1]);\n  connect(abort2.outPort[1], fault.inPort[2]);\n").replace("Step fault ", "Step fault(nIn = 2) ");
    assert!(said(&two).iter().any(|p| p.starts_with("abort2: abort2 never fires: whenever its condition holds, that of abort does too")), "{:?}", said(&two));
    let first_open = two.replace("  connect(prod.abortPort[1], abort.inPort[1]);\n", "");
    assert!(said(&first_open).iter().any(|p| p == "prod: prod.abortPort[1] is open: no transition aborts it there (connect one, or move the later connections down and set nAbort = 1)"), "{:?}", said(&first_open));
    // (nOut = 0 on a superstate whose class leaves by leave; a class that leaves by none)
    let zero = ctl.replace("Production prod ", "Production prod(nOut = 0) ");
    assert!(said(&zero).iter().any(|p| p.contains("prod has nOut = 0, but its class leaves it by leave")), "{:?}", said(&zero));
    let unleft = production.replace("  connect(rest.outPort[1], leave);\n", "");
    assert!(said(&unleft).iter().any(|p| p.contains("leave is not connected: none of its steps leads out of the superstate")), "{:?}", said(&unleft));
    // (an InitialStep inside; a superstate whose class sets nOut = 0: no outPort to connect)
    let initial = production.replace("Step fill(Reset = Abort, Ts = Ts)", "InitialStep fill(Reset = Abort, Ts = Ts)");
    // (a block inside at a cycle of its own)
    let own = production.replace("Step heat(Reset = Abort, Ts = Ts)", "Step heat(Reset = Abort, Ts = 0.1)");
    assert!(said(&own).iter().any(|p| p == "heat: heat runs at a cycle of its own: inside a superstate its blocks run at the superstate's (Ts = Ts)"), "{:?}", said(&own));
    assert!(said(&initial).iter().any(|p| p.starts_with("fill: fill is an InitialStep inside a superstate")), "{:?}", said(&initial));
    // (said at the step's declaration, not at a word of the class's description: "the dwell in parallel")
    let ex = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples"));
    let bp = std::fs::read_to_string(ex.join("BatchProduction.mo")).unwrap().replace("Step dwell(Reset = Abort, Ts = Ts)", "Step dwell(Ts = Ts)");
    let ps = match check_model(&bp, Some(ex), &[]) { Ok(c) => c.problems, Err(e) => e };
    let p = ps.iter().find(|p| p.message.starts_with("dwell is not left")).expect("dwell said");
    assert_eq!(p.inst.as_deref(), Some("dwell"), "at its declaration");
    // (a size by an expression: its ports not checked, a step without its Reset said all the same)
    let sized = production.replace("Step heat(Reset = Abort, Ts = Ts)", "Step heat(Ts = Ts)").replace("Step fill(Reset = Abort, Ts = Ts)", "Step fill(Reset = Abort, nOut = n, Ts = Ts)").replacen("equation\n", "  parameter Integer n = 1;\nequation\n", 1);
    assert!(said(&sized).iter().any(|p| p == "heat: heat is not left when the superstate is aborted: set its Reset = Abort"), "{:?}", said(&sized));
    // (the names Create superstate keeps clear: SuperStep's members, each)
    let lib = MoLib::for_dir(None, &[]);
    let mut members: Vec<String> = lib.find("Fabelica.Automation.Sequence.SuperStep").unwrap().components.keys().cloned().collect();
    members.sort();
    let mut listed: Vec<String> = super::edit::SUPER_MEMBERS.iter().map(|m| m.to_string()).collect();
    listed.sort();
    assert_eq!(listed, members, "SUPER_MEMBERS as SuperStep has them");
    let bare = production.replace("Step fill(Reset = Abort, Ts = Ts)", "InitialStep fill(Ts = Ts)");
    assert!(said(&bare).iter().filter(|p| p.starts_with("fill: ")).count() == 1, "an InitialStep inside said once, as such: {:?}", said(&bare));
    std::fs::write(dir.join("End.mo"), "model End\n  extends Fabelica.Automation.Sequence.SuperStep(nOut = 0);\n  Fabelica.Automation.Sequence.Step e(Reset = Abort, nOut = 0, Ts = Ts) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(enter, e.inPort[1]);\nend End;\n").unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let s = "Fabelica.Automation.Sequence";
    let uses = format!("model UsesEnd\n  {s}.InitialStep idle(nIn = 0) {pl};\n  {s}.Transition t {pl};\n  End fin {pl};\n  {s}.Transition stop(Condition = false) {pl};\n  {s}.Step halted(nOut = 0) {pl};\nequation\n  connect(idle.outPort[1], t.inPort[1]);\n  connect(t.outPort[1], fin.inPort[1]);\n  connect(fin.abortPort[1], stop.inPort[1]);\n  connect(stop.outPort[1], halted.inPort[1]);\nend UsesEnd;\n");
    assert!(!said(&uses).iter().any(|p| p.contains("fin.outPort")), "{:?}", said(&uses));
    assert_eq!(said(&std::fs::read_to_string(dir.join("End.mo")).unwrap()), Vec::<String>::new(), "a superstate none leaves but its abort, its inside run through");
    // (a class of nOut = 0 that leads to leave; an instance that sets nOut on it)
    let leads = std::fs::read_to_string(dir.join("End.mo")).unwrap().replace("e(Reset = Abort, nOut = 0", "e(Reset = Abort").replace("  connect(enter, e.inPort[1]);\n", "  connect(enter, e.inPort[1]);\n  connect(e.outPort[1], leave);\n");
    assert!(said(&leads).iter().any(|p| p.contains("its class has nOut = 0, yet a step leads to leave")), "{:?}", said(&leads));
    let opened = uses.replace("End fin ", "End fin(nOut = 1) ");
    assert!(said(&opened).iter().any(|p| p.contains("fin sets nOut, but its class has nOut = 0")), "{:?}", said(&opened));
    let dead = std::fs::read_to_string(dir.join("End.mo")).unwrap().replace("equation\n", "  Fabelica.Automation.Sequence.Step d(Reset = Abort, nIn = 0, nOut = 0, Ts = Ts) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n");
    assert!(said(&dead).iter().any(|p| p == "d: d is never active: the superstate's enter does not lead to it"), "{:?}", said(&dead));
    _ = std::fs::remove_dir_all(&dir);
}

/// A sequence runs as a PLC's cycle runs it, every 0.1 s: a step is active from the cycle after its
/// transition fires (go from 1.1 s: s2 and s3 from 1.2 s); the join waits its WaitTime of 1 s in
/// cycles of its steps (it may fire at 2.2 s). Where t0's condition holds then too, the step's
/// first port's transition, t0, fires and the join does not: s3 stays active, its branch not lost.
/// Without it the join fires and both branches end in s5.
#[test]
fn a_sequence_runs_as_a_plc_cycle_does() {
    for (c0, (s3, s4, s5)) in [("time > 2.15", (1.0, 1.0, 0.0)), ("time > 100", (0.0, 0.0, 1.0))] {
        let text = seq_net(c0, "  Boolean go = time > 1;\n");
        let (id, _, log) = simulate(&load(&text)).unwrap_or_else(|e| panic!("{e}"));
        let at = |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
        let steps = |t: f64| ["s1", "s2", "s3", "s4", "s5"].map(|s| at(&format!("{s}.Active"), t));
        // (mid-cycle: what each cycle left)
        assert_eq!(steps(1.15), [1.0, 0.0, 0.0, 0.0, 0.0], "{c0}: s1 still, as tf fires at 1.1 s");
        assert_eq!((at("tf.Fire", 1.15), steps(1.25)), (1.0, [0.0, 1.0, 1.0, 0.0, 0.0]), "{c0}: both branches from 1.2 s");
        assert_eq!(steps(2.15), [0.0, 1.0, 1.0, 0.0, 0.0], "{c0}: the join still waits");
        assert_eq!(steps(2.35), [0.0, 0.0, s3, s4, s5], "{c0}");
        assert_eq!(steps(3.95), [0.0, 0.0, s3, s4, s5], "{c0}: at the end");
    }
}

/// A sequence reset from outside (fabelica#44): every step's Reset the same signal, the InitialStep's
/// the initial position. Through to s5 at 2.3 s; the reset from 2.6 s leaves s5 and enters s1 (active
/// from 2.7 s), holds it there while it lasts, go true all along; let go, s1's transition fires at once
/// in the cycle at 3.0 s, s2 and s3 from 3.1 s.
#[test]
fn a_sequence_is_reset_to_its_initial_position() {
    let text = seq_net("time > 100", "  Boolean go = time > 1;\n  Boolean rst = time > 2.55 and time < 2.95;\n");
    let text = ["s1(nIn = 0", "s2(nOut = 2", "s3", "s4(nOut = 0", "s5(nOut = 0"].iter().fold(text, |t, s| match s.contains('(') {
        true => t.replace(&format!("{s})"), &format!("{s}, Reset = rst)")),
        false => t.replace(&format!(".Step {s} "), &format!(".Step {s}(Reset = rst) ")),
    });
    assert_eq!(text.matches("Reset = rst").count(), 5, "{text}");
    // (the Check: no step left out of the reset; s3 stranded beside s4 by t0 said all the same, as without it)
    let said: Vec<String> = sequence::problems(&text, None, &[]).into_iter().map(|p| p.message).collect();
    assert!(said.iter().all(|m| !m.contains("reset")) && said.iter().any(|m| m.contains("stop with s3, s4")), "{said:?}");
    let (id, _, log) = simulate(&load(&text)).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str, t: f64| { let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}: {log:?}")); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    let steps = |t: f64| ["s1", "s2", "s3", "s4", "s5"].map(|s| at(&format!("{s}.Active"), t));
    assert_eq!(steps(2.45), [0.0, 0.0, 0.0, 0.0, 1.0], "through to s5");
    assert_eq!(steps(2.65), [0.0, 0.0, 0.0, 0.0, 1.0], "s5 as the cycle of the reset starts");
    assert_eq!(steps(2.75), [1.0, 0.0, 0.0, 0.0, 0.0], "reset: s1 alone");
    assert_eq!(steps(2.95), [1.0, 0.0, 0.0, 0.0, 0.0], "held there, go true all along");
    assert_eq!(steps(3.05), [1.0, 0.0, 0.0, 0.0, 0.0], "let go: tf fires in this cycle");
    assert_eq!(steps(3.15), [0.0, 1.0, 1.0, 0.0, 0.0], "both branches again");
}

/// A recipe reset to its initial position (fabelica#44): each of DosingRecipe's steps Reset = rst, from
/// 20 s to 25 s, while Fill runs: fillStep left, its service aborted (Aborted), reset to Idle once no
/// step calls it; Init held; once the reset falls, the recipe from its start again, through to its end.
#[test]
fn a_recipe_reset_aborts_the_service_its_step_calls() {
    let src = EXAMPLES.iter().find(|e| e.0 == "DosingRecipe").unwrap().1;
    let text = ["Init(", "fillStep(", "drainStep(", "End("].iter().fold(src.replacen("equation\n", "  Boolean rst = time > 20 and time < 25;\nequation\n", 1), |t, s| {
        assert_eq!(t.matches(&format!(" {s}")).count(), 1, "{s}");
        t.replace(&format!(" {s}"), &format!(" {s}Reset = rst, "))
    });
    let (id, _, log) = simulate(&load(&text)).unwrap_or_else(|e| panic!("{e}"));
    let tr = |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}"));
    let (t, filling) = tr("Filling.StateCur");
    let (init, fill, end, draining) = (tr("Init.Active").1, tr("fillStep.Active").1, tr("End.Active").1, tr("Draining.StateCur").1);
    let at = |y: &[f64], s: f64| y[t.iter().position(|v| *v >= s - 1e-9).unwrap()];
    assert_eq!(at(&filling, 19.9), 64.0, "Fill runs");
    let aborted: Vec<f64> = t.iter().zip(&filling).filter(|(s, v)| **s > 20.0 && **s < 23.0 && **v == 512.0).map(|(s, _)| *s).collect();
    assert!(!aborted.is_empty(), "aborted by the reset: {:?}", t.iter().zip(&filling).filter(|(s, _)| **s > 19.0 && **s < 24.0).collect::<Vec<_>>());
    assert_eq!((at(&filling, 24.9), at(&init, 24.9), at(&fill, 24.9)), (16.0, 1.0, 0.0), "Idle again, the recipe held at Init");
    assert_eq!((at(&filling, 30.0), at(&fill, 30.0)), (64.0, 1.0), "started again");
    let last = *t.last().unwrap();
    assert_eq!((at(&end, last), at(&filling, last), at(&draining, last)), (1.0, 16.0, 16.0), "through, both Idle");
}

/// The Structured Text fabelica exports is IEC 61131-3 as an independent compiler takes it: matiec's
/// iec2c (scripts/matiec.sh; FABELICA_IEC2C its folder, else the test says so and passes) compiles
/// what controllers (the MSL's too), logic, a model predictive controller, a sequence and a PEA with
/// its frame export to, and its C runs ten cycles without an error (that it runs as fabelica runs it: the tests of the
/// C export).
#[test]
fn exported_structured_text_compiles_in_iec2c() {
    if std::env::var_os("FABELICA_IEC2C").is_none() {
        eprintln!("FABELICA_IEC2C unset: the Structured Text not compiled by iec2c (scripts/matiec.sh builds it)");
        return;
    }
    let dir = std::env::temp_dir().join(format!("fabelica-iec2c-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let lib = MoLib::for_dir(None, &[]);
    let example = |n: &str| EXAMPLES.iter().find(|e| e.0 == n).unwrap().1;
    let mut models: Vec<(String, String, f64)> = vec![
        ("PidCtl".into(), format!("model PidCtl\n  Fabelica.Interfaces.RealInput SP {pl};\n  Fabelica.Interfaces.RealInput PV {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Fabelica.Automation.Control.PIDController pid(Kp = 2, Tn = 30, Tv = 5) {pl};\nequation\n  connect(SP, pid.SP);\n  connect(PV, pid.PV);\n  connect(pid.Y, Y);\nend PidCtl;\n"), 0.1),
        ("AlarmCtl".into(), format!("model AlarmCtl\n  Fabelica.Interfaces.RealInput level {pl};\n  Fabelica.Interfaces.BooleanInput reset {pl};\n  Fabelica.Interfaces.BooleanOutput alarm {pl};\n  Fabelica.Automation.Logic.LimitSwitch high(UpperLimit = 1.8, Hysteresis = 0.05, UseLowerLimit = false) {pl};\n  Fabelica.Automation.Logic.OnDelay late(T = 2) {pl};\n  Fabelica.Automation.Logic.Latch held {pl};\nequation\n  connect(level, high.U);\n  connect(high.Above, late.U);\n  connect(late.Y, held.Set);\n  connect(reset, held.Reset);\n  connect(held.Q, alarm);\nend AlarmCtl;\n"), 0.1),
        ("TankController".into(), format!("model TankController\n  Fabelica.Interfaces.RealInput SP {pl};\n  Fabelica.Interfaces.RealInput PV {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Fabelica.Automation.Predictive.MPC mpc(YMax = 1.75) {pl};\nequation\n  connect(SP, mpc.SP);\n  connect(PV, mpc.PV);\n  connect(mpc.Y, Y);\nend TankController;\n"), 2.0),
        // (the MSL's PI with limits: it checks its gain against the least normal LREAL, beyond REAL's range)
        ("LimPidCtl".into(), format!("model LimPidCtl\n  Fabelica.Interfaces.RealInput SP {pl};\n  Fabelica.Interfaces.RealInput PV {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Modelica.Blocks.Continuous.LimPID pid(controllerType = Modelica.Blocks.Types.SimpleController.PI, k = 0.05, Ti = 4, yMax = 100, yMin = 0) {pl};\nequation\n  connect(SP, pid.u_s);\n  connect(PV, pid.u_m);\n  connect(pid.y, Y);\nend LimPidCtl;\n"), 0.1),
    ];
    // (a part of a sequence with branches; a PEA's logic, which exports with its frame)
    let branches: Vec<String> = ["t2", "dwell", "heat", "t5", "t4", "dwelt", "hot", "t6"].map(String::from).into();
    models.push(("Branches".into(), subsystem(example("BatchBranches"), &branches, "Branches", &lib).unwrap_or_else(|e| panic!("{e}")).1, 0.1));
    let pea: Vec<String> = ["Filling", "Fill", "TargetLevel", "FilledLevel", "Slow", "Batch", "BatchInTank", "FillLevel", "fillDone", "lshh101", "IS101", "V101", "notFill", "slow101",
        "Draining", "Drain", "DrainLevel", "drainDone", "V102", "P101", "notDrain", "Level", "PumpRunning", "LevelLimits", "PumpSwitching"].map(String::from).into();
    models.push(("DosingCtl".into(), subsystem(example("DosingPEA"), &pea, "DosingCtl", &lib).unwrap_or_else(|e| panic!("{e}")).1, 0.5));
    for (name, text, cycle) in &models {
        std::fs::write(dir.join(format!("{name}.mo")), text).unwrap();
        let st = export_code(text, Some(&dir), &[], CodeTarget::St, *cycle, &dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let text = std::fs::read_to_string(&st[0]).unwrap();
        assert!(name != "LimPidCtl" || text.contains(">= (1.0 * EXPT(LREAL#2.0, -1022))"), "{name}: its literal beyond REAL's range not times EXPT");
        let out = st_runs(&text, name, *cycle, 10, "", "printf(\"%d\\n\", (int)fb.ERROR.value);").unwrap();
        assert_eq!(out, "0\n".repeat(10), "{name}: ten cycles without an error");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// What `st`, the Structured Text of the function block `fb`, prints as iec2c's C (FABELICA_IEC2C; None
/// without it) compiled by cc, called `cycles` times: before each call `set` (C: `k` the cycle, `t` its
/// time at `cycle` s, an input `fb.SP.value`, names in capitals), after it `print`.
fn st_runs(st: &str, fb: &str, cycle: f64, cycles: usize, set: &str, print: &str) -> Option<String> {
    let iec = std::path::PathBuf::from(std::env::var_os("FABELICA_IEC2C")?);
    // (a folder of each call's own: two tests' blocks of one name run at once)
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("fabelica-st-run-{fb}-{}-{}", std::process::id(), CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("fb.st"), st).unwrap();
    let r = std::process::Command::new(iec.join("iec2c")).arg("-I").arg(iec.join("lib")).arg("-T").arg(&dir).arg(dir.join("fb.st")).output().unwrap();
    assert!(r.status.success(), "{fb}: iec2c refuses it:\n{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
    // (what a PLC's runtime gives matiec's C: its time, its math)
    let f = fb.to_ascii_uppercase();
    let math: String = ["acos", "asin", "atan", "cos", "exp", "log", "log10", "sin", "sqrt", "tan"].map(|m| format!("double iec_lib_{m}(double x) {{ return {m}(x); }}\n")).concat()
        + "double iec_lib_fmod(double x, double y) { return fmod(x, y); }\ndouble iec_lib_pow(double x, double y) { return pow(x, y); }\n";
    let driver = format!("#include <math.h>\n#include <stdio.h>\n#include \"POUS.h\"\n#include \"POUS.c\"\nTIME __CURRENT_TIME;\n{math}int main(void) {{\n  static {f}_data__ fb;\n  {f}_init__(&fb, 0);\n  for (int k = 0; k < {cycles}; k++) {{\n    double t = k*{cycle:?};\n    {set}\n    {f}_body__(&fb);\n    {print}\n  }}\n  return 0;\n}}\n");
    std::fs::write(dir.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&dir).args(["-std=gnu99", "-w", "-O2", "-I."]).arg("-I").arg(iec.join("lib/C")).args(["drv.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{fb}: iec2c's C does not compile:\n{}", String::from_utf8_lossy(&built.stderr));
    let out = std::process::Command::new(dir.join("drv")).output().unwrap();
    assert!(out.status.success(), "{fb}: its run failed: {out:?}");
    _ = std::fs::remove_dir_all(&dir);
    Some(String::from_utf8_lossy(&out.stdout).into())
}

/// A sequence exported as C runs as fabelica runs it, cycle by cycle; as Structured Text and as
/// PLCopen XML at another cycle too: its blocks' Ts the export's cycle. (The C part not without a
/// C compiler.)
#[test]
fn a_sequence_exported_runs_as_its_run_does() {
    let io = "  Fabelica.Interfaces.BooleanInput go annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));\n  Fabelica.Interfaces.BooleanInput c0 annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));\n  Fabelica.Interfaces.IntegerOutput state annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));\n";
    let ctl = seq_net("c0", io).replace("model Seq", "model SeqCtl").replace("end Seq;", "end SeqCtl;").replace("equation\n", "equation\n  state = (if s1.Active then 1 else 0) + (if s2.Active then 2 else 0) + (if s3.Active then 4 else 0) + (if s4.Active then 8 else 0) + (if s5.Active then 16 else 0);\n");
    let dir = std::env::temp_dir().join(format!("fabelica-export-seq-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SeqCtl.mo"), &ctl).unwrap();
    // (at a cycle of 0.2 s: the blocks' Ts of 0.1 s set to it, else the code would run every 0.1 s)
    let st = export_code(&ctl, Some(&dir), &[], CodeTarget::St, 0.2, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    assert!(std::fs::read_to_string(&st[0]).unwrap().contains("FUNCTION_BLOCK SeqCtl\n"));
    let xml = export_code(&ctl, Some(&dir), &[], CodeTarget::Plcopen, 0.2, &dir.join("xml")).unwrap_or_else(|e| panic!("{e}"));
    assert!(xml[0].ends_with("SeqCtl.xml"), "{xml:?}");
    // (the Structured Text's named array types written into the XML's variables again, none left by name)
    let st_text = std::fs::read_to_string(&st[0]).unwrap();
    let xml_text = std::fs::read_to_string(&xml[0]).unwrap();
    assert!(st_text.contains("TYPE SeqCtl_ARRAY_BOOL_") && !xml_text.contains("_ARRAY_") && xml_text.contains("<array><dimension lower=\"1\""), "{st_text}");
    if std::process::Command::new("cc").arg("--version").output().is_err() {
        return;
    }
    export_code(&ctl, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    let run = "model Run\n  SeqCtl ctl;\nequation\n  ctl.go = time > 1.05;\n  ctl.c0 = time > 2.15;\n  annotation(experiment(StopTime = 4, Interval = 0.05));\nend Run;\n";
    let (id, _, log) = run_to_end(&load(run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("ctl.state", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    let state = |s: f64| y[t.iter().position(|v| *v >= s - 1e-9).unwrap()];
    let driver = "#include <stdio.h>\n#include \"SeqCtl.h\"\nint main(void) {\n  static SeqCtlState s;\n  SeqCtl_startup(&s);\n  for (int k = 0; k < 39; k++) {\n    double t = k*0.1;\n    s.go = t > 1.05;\n    s.c0 = t > 2.15;\n    SeqCtl_dostep(&s);\n    printf(\"%d %u\\n\", (int)s.state, (unsigned)s.rumoca_galec_error_signal_status);\n  }\n  return 0;\n}\n";
    let c = dir.join("c");
    std::fs::write(c.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "SeqCtl.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = std::process::Command::new(c.join("drv")).output().unwrap();
    let runs_alike = |out: &str, lang: &str| {
        let mut seen = std::collections::BTreeSet::new();
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!((v[0], v[1]), (state(k as f64 * 0.1 + 0.05), 0.0), "cycle {k}: the steps in {lang}, in its run");
            seen.insert(v[0] as i32);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [1, 6, 12], "{lang}: s1; s2 and s3; s3 and s4");
    };
    runs_alike(&String::from_utf8_lossy(&out.stdout), "C");
    // (as Structured Text through iec2c's C, at its run's cycle: the same)
    let st = export_code(&ctl, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st01")).unwrap_or_else(|e| panic!("{e}"));
    if let Some(out) = st_runs(&std::fs::read_to_string(&st[0]).unwrap(), "SeqCtl", 0.1, 39, "fb.GO.value = t > 1.05;\n    fb.C0.value = t > 2.15;", "printf(\"%d %d\\n\", (int)fb.STATE.value, (int)fb.ERROR.value);") {
        runs_alike(&out, "Structured Text");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// The Check says what is wrong with a sequence's net, its conditions left aside: a sequence without
/// an initial step; a join of two alternatives (never fires), the sequence stopping before it, and
/// the step after it never active; parallel branches that are not joined (a step entered while
/// active); a step of another cycle time. A right one, nothing; a port left open, with what to do.
#[test]
fn a_sequence_s_net_is_checked() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let s = "Fabelica.Automation.Sequence";
    let decl = |d: &[&str]| d.iter().map(|d| format!("  {s}.{d} {pl};\n")).collect::<String>();
    let eqs = |c: &[&str]| c.iter().map(|c| format!("  connect({c});\n")).collect::<String>();
    let model = |d: &[&str], c: &[&str]| format!("model Net\n{}equation\n{}end Net;\n", decl(d), eqs(c));
    let said = |text: &str| -> Vec<String> {
        match check_model(text, None, &[]) {
            Ok(c) => c.problems.into_iter().map(|p| format!("{}: {}", p.inst.unwrap_or_default(), p.message)).collect(),
            Err(e) => e.into_iter().map(|p| format!("{}: {}", p.inst.unwrap_or_default(), p.message)).collect(),
        }
    };
    // (a loop of two steps: right)
    let good = model(&["InitialStep a1", "Transition ta", "Step a2", "Transition tb"], &["a1.outPort[1], ta.inPort[1]", "ta.outPort[1], a2.inPort[1]", "a2.outPort[1], tb.inPort[1]", "tb.outPort[1], a1.inPort[1]"]);
    assert_eq!(said(&good), Vec::<String>::new());
    // (the same of another cycle time at one of its transitions; without an initial step)
    let ts = good.replace("Transition tb ", "Transition tb(Ts = 0.2) ");
    assert!(said(&ts).iter().any(|p| p.starts_with("tb: tb runs every 0.2 s, its sequence every 0.1 s")), "{:?}", said(&ts));
    let none = good.replace("InitialStep a1", "Step a1");
    assert!(said(&none).iter().any(|p| p.contains("has no InitialStep")), "{:?}", said(&none));
    // (two alternatives joined: the join never fires, the sequence stops in c1 or c2, c3 never active)
    let alt = model(&["InitialStep c0(nIn = 0, nOut = 2)", "Transition tc1(WaitTime = 1)", "Transition tc2", "Step c1", "Step c2", "Transition tj(nIn = 2)", "Step c3(nOut = 0)"],
        &["c0.outPort[1], tc1.inPort[1]", "c0.outPort[2], tc2.inPort[1]", "tc1.outPort[1], c1.inPort[1]", "tc2.outPort[1], c2.inPort[1]", "c1.outPort[1], tj.inPort[1]", "c2.outPort[1], tj.inPort[2]", "tj.outPort[1], c3.inPort[1]"]);
    let p = said(&alt);
    assert!(p.iter().any(|p| p.starts_with("tj: tj never fires: its steps c1, c2 are never active together")), "{p:?}");
    assert!(p.iter().any(|p| p.starts_with("c3: c3 is never active")), "{p:?}");
    assert!(p.iter().any(|p| p.contains("can come to a stop with c1 active") || p.contains("can come to a stop with c2 active")), "{p:?}");
    // (two parallel branches, each back to the first step: it is entered while active)
    let par = model(&["InitialStep d0(nIn = 2)", "Transition tf(nOut = 2)", "Step d1", "Step d2", "Transition td1", "Transition td2"],
        &["d0.outPort[1], tf.inPort[1]", "tf.outPort[1], d1.inPort[1]", "tf.outPort[2], d2.inPort[1]", "d1.outPort[1], td1.inPort[1]", "d2.outPort[1], td2.inPort[1]", "td1.outPort[1], d0.inPort[1]", "td2.outPort[1], d0.inPort[2]"]);
    assert!(said(&par).iter().any(|p| p.contains(": d0 can be entered by td") && p.contains("while it is still active")), "{:?}", said(&par));
    // (a port left open: what to connect, or the size to set)
    let open = good.replace("InitialStep a1 ", "InitialStep a1(nIn = 2) ");
    assert!(said(&open).iter().any(|p| p.starts_with("a1: a1.inPort[2] is open: no transition enters it there (connect one, or set nIn = 1)")), "{:?}", said(&open));
}

/// The Check reads a sequence's conditions too (z3): a condition that never holds; one that holds
/// only where that of a transition before it at its step does (which goes first), unless that one
/// waits longer; a signal's, through the logic before it; one that reads which steps are active;
/// a sequence that never gets back to its start. BatchBranches: nothing.
#[test]
fn a_sequence_s_conditions_are_checked() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let said = |text: &str| -> Vec<String> {
        match check_model(text, None, &[]) {
            Ok(c) => c.problems.into_iter().map(|p| format!("{}: {}", p.inst.unwrap_or_default(), p.message)).collect(),
            Err(e) => e.into_iter().map(|p| format!("{}: {}", p.inst.unwrap_or_default(), p.message)).collect(),
        }
    };
    // (a1 to a2 by ta or tb, back by tc; the level and the switch the diagram's inputs)
    let net = |ta: &str, tb: &str, tc: &str, more: &str, eqs: &str| format!(
        "model Net\n  Fabelica.Interfaces.RealInput level {pl};\n  Fabelica.Interfaces.BooleanInput go {pl};\n  {s}.InitialStep a1(nOut = 2) {pl};\n  {s}.Transition ta({ta}) {pl};\n  {s}.Transition tb({tb}) {pl};\n  {s}.Step a2(nIn = 2) {pl};\n  {s}.Transition tc({tc}) {pl};\n{more}equation\n  connect(a1.outPort[1], ta.inPort[1]);\n  connect(a1.outPort[2], tb.inPort[1]);\n  connect(ta.outPort[1], a2.inPort[1]);\n  connect(tb.outPort[1], a2.inPort[2]);\n  connect(a2.outPort[1], tc.inPort[1]);\n  connect(tc.outPort[1], a1.inPort[1]);\n{eqs}end Net;\n",
        s = "Fabelica.Automation.Sequence");
    // (right: two alternatives on the level, apart)
    let good = net("Condition = level > 2", "Condition = level < 1", "Condition = go", "", "");
    assert_eq!(said(&good), Vec::<String>::new());
    // (a condition that never holds)
    let dead = net("Condition = level > 2 and level < 1", "Condition = level < 1", "Condition = go", "", "");
    assert!(said(&dead).iter().any(|p| p.starts_with("ta: ta never fires: its condition (level > 2 and level < 1) can never hold")), "{:?}", said(&dead));
    // (tb's within ta's: ta goes first, tb never fires; ta waiting 10 s, tb may in the meantime)
    let shadowed = net("Condition = level > 1", "Condition = level > 2", "Condition = go", "", "");
    assert!(said(&shadowed).iter().any(|p| p.starts_with("tb: tb never fires: whenever its condition holds, that of ta does too, which goes first")), "{:?}", said(&shadowed));
    assert_eq!(said(&net("Condition = level > 1, WaitTime = 10", "Condition = level > 2", "Condition = go", "", "")), Vec::<String>::new());
    // (a signal: through an And of two thresholds on the level, which never hold together)
    let logic = format!("  Modelica.Blocks.Logical.GreaterThreshold high(threshold = 5) {pl};\n  Modelica.Blocks.Logical.LessThreshold low(threshold = 2) {pl};\n  Modelica.Blocks.Logical.And both {pl};\n  Fabelica.Automation.Sequence.TransitionWithSignal ts {pl};\n");
    let wires = "  connect(level, high.u);\n  connect(level, low.u);\n  connect(high.y, both.u1);\n  connect(low.y, both.u2);\n  connect(both.y, ts.Condition);\n";
    let signal = net("Condition = level > 2", "Condition = level < 1", "Condition = go", &logic, wires).replace("Transition tc(Condition = go)", "Transition tc0").replace("a2.outPort[1], tc.inPort[1]", "a2.outPort[1], ts.inPort[1]").replace("tc.outPort[1], a1.inPort[1]", "ts.outPort[1], a1.inPort[1]").replace("  Fabelica.Automation.Sequence.Transition tc0", "  //");
    assert!(said(&signal).iter().any(|p| p.starts_with("ts: ts never fires: the signal at its Condition can never be 1")), "{:?}", said(&signal));
    // (back from a2 only once a1 is active: never; the sequence then stops in a2)
    let active = net("Condition = level > 2", "Condition = level < 1", "Condition = a1.Active", "", "");
    let p = said(&active);
    assert!(p.iter().any(|p| p.starts_with("tc: tc never fires: where a2 is active, its condition cannot hold")), "{p:?}");
    // (a2 and a3 in a loop of their own: never back to a1)
    let more = format!("  Fabelica.Automation.Sequence.Step a3 {pl};\n  Fabelica.Automation.Sequence.Transition td {pl};\n");
    let lost = net("Condition = level > 2", "Condition = level < 1", "Condition = go", &more, "").replace("connect(tc.outPort[1], a1.inPort[1]);", "connect(tc.outPort[1], a3.inPort[1]);\n  connect(a3.outPort[1], td.inPort[1]);\n  connect(td.outPort[1], a2.inPort[3]);").replace("Step a2(nIn = 2)", "Step a2(nIn = 3)").replace("InitialStep a1(nOut = 2)", "InitialStep a1(nIn = 0, nOut = 2)");
    assert!(said(&lost).iter().any(|p| p.contains("the sequence never gets back to a1 nor to an end step")), "{:?}", said(&lost));
    let src = EXAMPLES.iter().find(|e| e.0 == "BatchBranches").unwrap().1;
    assert_eq!(said(src).into_iter().filter(|p| p.contains("never") || p.contains("stop")).collect::<Vec<_>>(), Vec::<String>::new());
}

/// A PEA's controller exported for a PLC: its MTP blocks' attributes the block's inputs and outputs, a
/// structure of each block (its attributes in their MTP types) and the frame program that holds them,
/// converts them into and out of the block, passes the plant's signals and acknowledges as the table
/// says; as Structured Text and as PLCopen XML (its data types, the frame in place of the example), the
/// notes saying what to give the POL. And the acknowledgement itself, in the exported C as a PLC's cycle
/// does it (the frame's rule from the same table): a Start the POL wrote once and left is taken once, the
/// procedure chosen back to 0 as the service starts; reset, the service stays Idle.
#[test]
fn a_pea_for_a_plc_has_its_frame() {
    let ctl = format!("model FillCtl
  {MTP}.Service Filling(ModeAtStart = {MTP}.Types.Automatic) annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));
  {MTP}.Procedure Fill annotation(Placement(transformation(extent = {{{{30, -10}}, {{50, 10}}}})));
  {MTP}.AnaServParam TargetLevel(Min = 0.2, Max = 1.8, Start = 1, ModeAtStart = {MTP}.Types.Automatic) annotation(Placement(transformation(extent = {{{{30, -50}}, {{50, -30}}}})));
  Fabelica.Interfaces.RealInput Level annotation(Placement(transformation(extent = {{{{-120, 30}}, {{-100, 50}}}})));
  Fabelica.Interfaces.BooleanOutput Valve annotation(Placement(transformation(extent = {{{{100, 30}}, {{120, 50}}}})));
  {MTP}.AnaView LevelView annotation(Placement(transformation(extent = {{{{-50, 30}}, {{-30, 50}}}})));
  {MTP}.AnaMon High(AHEn = true, AHLim = 1.9) annotation(Placement(transformation(extent = {{{{-50, 60}}, {{-30, 80}}}})));
equation
  connect(Filling.Procedures[1], Fill.Service);
  connect(Fill.Parameters, TargetLevel.Owner);
  connect(Fill.Execute, Valve);
  connect(Level, LevelView.U);
  connect(Level, High.U);
  Fill.Done = Level >= TargetLevel.Y;
  Filling.Fault = false;
end FillCtl;
");
    let dir = std::env::temp_dir().join(format!("fabelica-pea-plc-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("FillCtl.mo"), &ctl).unwrap();
    // (an MTP block slower than the cycle, or its Ts no number: refused, said)
    let slow = ctl.replace("Filling(ModeAtStart", "Filling(Ts = 0.5, ModeAtStart");
    assert!(export_code(&slow, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("slow")).unwrap_err().contains("Filling: its Ts is 0.5 s, the export's cycle 0.1 s"));
    let flutter = ctl.replace("equation\n", &format!("  {MTP}.BinMon Feed(Ts = 0.5) annotation(Placement(transformation(extent = {{{{-50, 90}}, {{-30, 110}}}})));\nequation\n  connect(Fill.Execute, Feed.U);\n"));
    assert!(export_code(&flutter, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("flutter")).unwrap_err().contains("Feed: its Ts is 0.5 s, the export's cycle 0.1 s"));
    // (a view, no Ts of its own, at any cycle)
    let all = ctl.replace("Filling(ModeAtStart", "Filling(Ts = 0.5, ModeAtStart").replace("Fill annotation", "Fill(Ts = 0.5) annotation").replace("Start = 1, ModeAtStart", "Start = 1, Ts = 0.5, ModeAtStart");
    export_code(&all, Some(&dir), &[], CodeTarget::St, 0.5, &dir.join("all")).unwrap_or_else(|e| panic!("{e}"));
    let named = ctl.replace("Filling(ModeAtStart", "Filling(Ts = 2*0.05, ModeAtStart");
    assert!(export_code(&named, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("named")).unwrap_err().contains("its Ts is `2*0.05`"));
    let st = export_code(&ctl, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    // (a structure's fields by their names: matiec finds an initial value's field by a binary search)
    for want in ["TYPE MTP_ServiceControl :\nSTRUCT\n", "    CommandExt : DWORD;\n    CommandInt : DWORD;\n    CommandOp : DWORD;\n", "    OSLevel : BYTE;\n", "TYPE MTP_AnaServParam :\nSTRUCT\n", "    VExt : REAL;\n", "    VUnit : INT;\n",
        "{attribute 'symbol' := 'readwrite'}\nPROGRAM FillCtl_PEA\nVAR\n    pea : FillCtl;\n    Filling : MTP_ServiceControl;\n    Fill : MTP_ProcedureHealthView;\n    TargetLevel : MTP_AnaServParam := (Sync := FALSE);\n    LevelView : MTP_AnaView;\n    High : MTP_AnaMon := (VAHLim := 1.9, VWHLim := 90.0, VTHLim := 85.0, VTLLim := 15.0, VWLLim := 10.0, VALLim := 5.0);\n    Level : LREAL;\n    Valve : BOOL;\nEND_VAR\n",
        "    Filling_CommandExt := DWORD_TO_DINT(Filling.CommandExt),\n", "    TargetLevel_VExt := REAL_TO_LREAL(TargetLevel.VExt),\n", "    Level := Level);\n",
        "    Filling.StateCur := DINT_TO_DWORD(pea.Filling_StateCur);\n", 
        "    High_VAHLim := REAL_TO_LREAL(High.VAHLim),\n", "    TargetLevel.VOut := LREAL_TO_REAL(pea.TargetLevel_VOut);\n", "    TargetLevel.VUnit := DINT_TO_INT(pea.TargetLevel_VUnit);\n", "    Valve := pea.Valve;\n",
        "IF NOT pea.Error THEN\n    Filling.CommandOp := 0;\n    Filling.CommandExt := 0;\n", "    TargetLevel.ApplyExt := FALSE;\n", "    IF pea.Filling_StateCur = 8 AND Filling.ProcedureExt = DINT_TO_DWORD(pea.Filling_ProcedureCur) THEN\n        Filling.ProcedureExt := 0;\n    END_IF;\n", "END_IF;\nEND_PROGRAM\n"] {
        assert!(st.contains(want), "{want:?} in\n{st}");
    }
    // (what the POL reads is not acknowledged; a procedure's CommandInfo read (sheet 4, table 15))
    assert!(!st.contains("Filling.StateCur := 0") && st.contains("    Fill.CommandInfo := DINT_TO_DWORD(pea.Fill_CommandInfo);\n"), "{st}");
    let xml = export_code(&ctl, Some(&dir), &[], CodeTarget::Plcopen, 0.1, &dir.join("xml")).unwrap_or_else(|e| panic!("{e}"));
    let (notes, xml) = (std::fs::read_to_string(&xml[1]).unwrap(), std::fs::read_to_string(&xml[0]).unwrap());
    for want in ["<dataType name=\"MTP_ServiceControl\">\n        <baseType>\n          <struct>\n            <variable name=\"", "<variable name=\"CommandOp\">\n              <type><DWORD/></type>", "<type><BYTE/></type>", "<pou name=\"FillCtl_PEA\" pouType=\"program\">", "<type><derived name=\"MTP_AnaServParam\"/></type>", "<initialValue><structValue><value member=\"VAHLim\"><simpleValue value=\"1.9\"/></value><value member=\"VWHLim\">",
        "          </localVars>\n          <addData>\n            <data name=\"http://www.3s-software.com/plcopenxml/attributes\" handleUnknown=\"implementation\">\n              <Attributes>\n                <Attribute Name=\"symbol\" Value=\"readwrite\" />\n              </Attributes>\n            </data>\n          </addData>\n        </interface>"] {
        assert!(xml.contains(want), "{want:?} in\n{xml}");
    }
    assert!(!xml.contains("FillCtl_Example") && notes.contains("the program FillCtl_PEA, the PEA's frame") && notes.contains("The MTP's nodes: give the POL the program's structures") && notes.contains("add a symbol configuration with OPC UA to the application") && notes.contains("     Level  LREAL  a plant's signal"), "{notes}");
    if std::process::Command::new("cc").arg("--version").output().is_err() {
        _ = std::fs::remove_dir_all(&dir);
        return;
    }
    // (the frame's acknowledgements, from the table as frame_st writes them, after each cycle's call)
    let (_, lifted) = mtp::lifted(&ctl, Some(&dir), &[]).unwrap();
    let mut acks = String::new();
    for l in &lifted {
        for a in l.block.attrs {
            match a.kind {
                mtp::AttrKind::Pulse => acks += &format!("    s.{} = 0;\n", l.signal(a)),
                mtp::AttrKind::AckAtStart => acks += &format!("    if (s.{0}_StateCur == 8 && s.{1} == s.{0}_ProcedureCur) s.{1} = 0;\n", l.inst, l.signal(a)),
                _ => {}
            }
        }
    }
    _ = export_code(&ctl, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    // (the POL: procedure 1 and the level 0.5 applied at cycle 5, Start written at 10 and left; Reset at 40)
    let driver = format!("#include <stdio.h>\n#include \"FillCtl.h\"\nint main(void) {{\n  static FillCtlState s;\n  FillCtl_startup(&s);\n  for (int k = 0; k < 60; k++) {{\n    if (k == 5) {{ s.Filling_ProcedureExt = 1; s.TargetLevel_VExt = 0.5f; s.TargetLevel_ApplyExt = 1; }}\n    if (k == 10) s.Filling_CommandExt = 4;\n    if (k == 40) s.Filling_CommandExt = 2;\n    s.Level = k < 25 ? 0.1f : 0.6f;\n    FillCtl_dostep(&s);\n    printf(\"%d %d %d %.3g %d\\n\", (int)s.Filling_StateCur, (int)s.Filling_ProcedureExt, (int)s.Filling_ProcedureReq, (double)s.TargetLevel_VOut, (int)s.Valve);\n{acks}  }}\n  return 0;\n}}\n");
    let c = dir.join("c");
    std::fs::write(c.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "FillCtl.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = String::from_utf8_lossy(&std::process::Command::new(c.join("drv")).output().unwrap().stdout).to_string();
    let rows: Vec<Vec<f64>> = out.lines().map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    let states: Vec<i64> = rows.iter().map(|r| r[0] as i64).collect();
    // (Starting once, at the cycle the Start is written; ProcedureExt taken back then, ProcedureReq kept)
    assert_eq!((states[9], states[10], states[11]), (16, 8, 64), "{out}");
    assert_eq!((rows[9][1], rows[10][1], rows[10][2], rows[11][1]), (1.0, 1.0, 1.0, 0.0), "{out}");
    assert!((rows[10][3] - 0.5).abs() < 1e-6 && rows[12][4] == 1.0, "{out}");
    // (done at the level, Completed; reset at 40, Idle, and Idle it stays: the Start was taken once)
    assert!(states.iter().filter(|s| **s == 8).count() == 1 && states[30] == 131072 && states[41] == 16 && states[59] == 16, "{states:?}");
    _ = std::fs::remove_dir_all(&dir);
}

/// A virtual PEA's acknowledgements, as the guideline has them: a command the POL wrote (a pulse) is set
/// back to 0 once the block's next sample instant after the write has passed, and only if it is still the
/// value written; a procedure chosen (AckAtStart) once its service has started with it. With a cycle of 0.1 s and
/// ticks of 0.04 s: written before the tick at 0.04, due at 0.1, acknowledged at the tick of 0.12; a block
/// of its own cycle, 0.5 s, by its own.
#[test]
fn a_virtual_pea_acknowledges_as_the_guideline_says() {
    let sig = |name: &str, node: &str, kind: mtp::AttrKind| Signal { name: name.into(), input: kind != mtp::AttrKind::Read, integer: true, mtp: Some(mtp::MtpNode { node: node.into(), ty: "DWORD", kind, inst: "S".into(), ts: 0.1 }), ..Default::default() };
    let signals = [sig("S_CommandExt", "S.CommandExt", mtp::AttrKind::Pulse), sig("S_ProcedureExt", "S.ProcedureExt", mtp::AttrKind::AckAtStart), sig("S_StateCur", "S.StateCur", mtp::AttrKind::Read), sig("S_ProcedureCur", "S.ProcedureCur", mtp::AttrKind::Read)];
    // (the POL's writes: Start, and procedure 1)
    let mut pending = vec![mtp::Pending { sig: 0, value: 4.0, due: None, idle_seen: false }, mtp::Pending { sig: 1, value: 1.0, due: None, idle_seen: false }];
    // (values: CommandExt, ProcedureExt, StateCur, ProcedureCur)
    assert_eq!(mtp::acknowledged(&signals, &mut pending, 0.04, &[4.0, 1.0, 16.0, 0.0]), Vec::<usize>::new());
    assert_eq!((pending[0].due, pending[1].idle_seen), (Some(0.1), true));
    assert_eq!(mtp::acknowledged(&signals, &mut pending, 0.08, &[4.0, 1.0, 16.0, 0.0]), Vec::<usize>::new());
    // (taken at 0.1, the service Starting: the command and the procedure chosen back to 0)
    assert_eq!(mtp::acknowledged(&signals, &mut pending, 0.12, &[4.0, 1.0, 8.0, 1.0]), vec![0, 1]);
    assert!(pending.is_empty());
    // (a newer command written meanwhile, Stop where Start was: not acknowledged for the Start)
    let mut pending = vec![mtp::Pending { sig: 0, value: 4.0, due: Some(0.1), idle_seen: false }];
    assert_eq!(mtp::acknowledged(&signals, &mut pending, 0.12, &[8.0, 0.0, 64.0, 1.0]), Vec::<usize>::new());
    assert!(pending.is_empty());
    // (a slower block's, Ts 0.5 s beside the others' 0.1: not before its own sample instant, 0.5)
    let mut slow = signals.clone();
    slow[0].mtp.as_mut().unwrap().ts = 0.5;
    let mut pending = vec![mtp::Pending { sig: 0, value: 4.0, due: None, idle_seen: false }];
    assert!(mtp::acknowledged(&slow, &mut pending, 0.12, &[4.0, 0.0, 16.0, 0.0]).is_empty() && pending[0].due == Some(0.5));
    assert!(mtp::acknowledged(&slow, &mut pending, 0.3, &[4.0, 0.0, 16.0, 0.0]).is_empty());
    assert_eq!(mtp::acknowledged(&slow, &mut pending, 0.52, &[4.0, 0.0, 8.0, 1.0]), vec![0]);
    // (a service-wide apply, held for the slowest block's cycle, 0.5 s: a whole one from the tick at 0.45, not
    // till 0.5, as a synced parameter of Ts 0.2 s takes it at 0.6)
    let mut apply = slow.clone();
    apply[0].mtp.as_mut().unwrap().node = "S.ProcParamApplyExt".into();
    let mut pending = vec![mtp::Pending { sig: 0, value: 1.0, due: None, idle_seen: false }];
    assert!(mtp::acknowledged(&apply, &mut pending, 0.45, &[1.0, 0.0, 64.0, 1.0]).is_empty() && pending[0].due.is_some_and(|d| (d - 0.95).abs() < 1e-9));
    assert!(mtp::acknowledged(&apply, &mut pending, 0.62, &[1.0, 0.0, 64.0, 1.0]).is_empty());
    assert_eq!(mtp::acknowledged(&apply, &mut pending, 0.96, &[1.0, 0.0, 64.0, 1.0]), vec![0]);
    // (a procedure chosen anew, 2, after the tick that saw the service Starting with 1: kept for its next start)
    let mut pending = vec![mtp::Pending { sig: 1, value: 2.0, due: None, idle_seen: false }];
    assert!(mtp::acknowledged(&signals, &mut pending, 0.12, &[0.0, 1.0, 8.0, 1.0]).is_empty() && pending.len() == 1);
    // (and written while the service is still Starting, the tick showing it: not the one it started with)
    let mut pending = vec![];
    assert!(mtp::acknowledged(&signals, &mut pending, 0.15, &[0.0, 2.0, 8.0, 1.0]).is_empty());
    // (written in Idle, Starting passed between two reports, a fast pace: the service in Execute with it,
    // back to 0 all the same)
    let mut pending = vec![mtp::Pending { sig: 1, value: 1.0, due: None, idle_seen: false }];
    assert!(mtp::acknowledged(&signals, &mut pending, 0.2, &[0.0, 1.0, 16.0, 0.0]).is_empty() && pending[0].idle_seen);
    assert_eq!(mtp::acknowledged(&signals, &mut pending, 0.4, &[0.0, 1.0, 64.0, 1.0]), vec![1]);
    // (written while it runs the same procedure: for its next start, kept until that one)
    let mut pending = vec![mtp::Pending { sig: 1, value: 1.0, due: None, idle_seen: false }];
    assert!(mtp::acknowledged(&signals, &mut pending, 0.4, &[0.0, 1.0, 64.0, 1.0]).is_empty() && pending.len() == 1);
    // (the one it started with, written so: back to 0)
    let mut pending = vec![mtp::Pending { sig: 1, value: 1.0, due: None, idle_seen: false }];
    assert!(mtp::acknowledged(&signals, &mut pending, 0.12, &[0.0, 1.0, 8.0, 1.0]) == vec![1] && pending.is_empty());
}

/// A part whose class binds a BooleanOutput (`Y = VOut`) and an IntegerOutput, placed: forceable as a
/// Boolean, the Integer not at all (a run forces Reals and Booleans), and it runs.
#[test]
fn a_part_binding_a_boolean_or_integer_output_runs_placed() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model M\n  {MTP}.Service S {pl};\n  {MTP}.Procedure P {pl};\n  {MTP}.BinServParam B {pl};\n  {MTP}.DIntServParam D {pl};\nequation\n  connect(S.Procedures[1], P.Service);\n  connect(P.Parameters, B.Owner);\n  connect(P.Parameters, D.Owner);\n  P.Done = false;\n  S.Fault = false;\n  annotation(experiment(StopTime = 1, Interval = 0.1));\nend M;\n");
    let p = prepare(&load(&src), None, &[], true).unwrap_or_else(|e| panic!("{e}"));
    assert!(p.stubs.contains("Y = if force__Y then forceval__Y > 0.5 else VOut") && !p.stubs.contains("DIntServParam(Y = if"), "{}", p.stubs);
    let at = run_at(&src);
    assert_eq!((at("B.VOut", 0.5), at("D.VOut", 0.5)), (0.0, 0.0));
}

/// A learned controller's network, worked out by hand: one observation of 0.5, one neuron in each
/// layer, every weight 1: Residual = 2 tanh(tanh(tanh(0.5))), Y = Baseline + it; with its weights
/// at 0 it passes its baseline as it is.
#[test]
fn a_learned_controller_computes_its_network() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model T\n  Fabelica.Automation.Learned.MLPController mlp(NIn = 1, H1 = 1, H2 = 1, W1 = {{{{1}}}}, B1 = {{0}}, W2 = {{{{1}}}}, B2 = {{0}}, W3 = {{1}}, B3 = 0, ResidualMax = 2) {pl};\n  Fabelica.Automation.Learned.MLPController zero {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Fabelica.Interfaces.RealOutput Y0 {pl};\nequation\n  mlp.X[1] = 0.5;\n  mlp.Baseline = 1;\n  zero.X[1] = 3;\n  zero.Baseline = sin(time);\n  connect(mlp.Y, Y);\n  connect(zero.Y, Y0);\n  annotation(experiment(StopTime = 1, Interval = 0.1));\nend T;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("Y", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    let want = 1.0 + 2.0 * 0.5f64.tanh().tanh().tanh();
    assert!(y.iter().all(|v| (v - want).abs() < 1e-9), "{y:?}, {want} by hand");
    let (_, y0) = trace("Y0", id, None).unwrap().unwrap();
    assert!(t.iter().zip(&y0).all(|(t, v)| (v - t.sin()).abs() < 1e-9), "{y0:?}");
}

/// A learned controller exported: as C it runs as fabelica runs it, cycle by cycle; as Structured
/// Text and PLCopen XML its network's functions are there. An observation NaN or infinite in a
/// cycle: Fault, Y the baseline then, and the cycles after as the run's; as C and as Structured
/// Text, the NaN's comparison raising the NAN signal (the ST's NanSignal), no Error. (The C part not without a C compiler, the ST's not without iec2c.)
#[test]
fn a_learned_controller_exported_as_c_runs_as_its_run_does() {
    let ctl = "model Lc\n  Fabelica.Interfaces.RealInput X1 annotation(Placement(transformation(origin = {-120, 40}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealInput X2 annotation(Placement(transformation(origin = {-120, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealInput U annotation(Placement(transformation(origin = {-120, -40}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealOutput Y annotation(Placement(transformation(origin = {120, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.BooleanOutput F annotation(Placement(transformation(origin = {120, -40}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Automation.Learned.MLPController mlp(NIn = 2, H1 = 3, H2 = 2, W1 = {{0.8, -1.2}, {0.3, 0.5}, {-2.0, 0.1}}, B1 = {0.1, -0.2, 0.3}, W2 = {{1.5, -0.7, 0.4}, {-0.3, 0.9, 1.1}}, B2 = {0.05, -0.1}, W3 = {1.3, -0.8}, B3 = 0.2, XMean = {1, 0}, XScale = {2, 0.5}, ResidualMax = 3, YMin = -2, YMax = 6, Ts = 0.1) annotation(Placement(transformation(origin = {0, 0}, extent = {{-20, -12}, {20, 12}})));\nequation\n  connect(X1, mlp.X[1]);\n  connect(X2, mlp.X[2]);\n  connect(U, mlp.Baseline);\n  connect(mlp.Y, Y);\n  connect(mlp.Fault, F);\nend Lc;\n";
    let dir = std::env::temp_dir().join(format!("fabelica-export-mlp-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Lc.mo"), ctl).unwrap();
    let st_file = export_code(ctl, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}")).remove(0);
    let st = std::fs::read_to_string(&st_file).unwrap();
    assert!(st.contains("FUNCTION Lc_forward : ") && st.contains("FUNCTION_BLOCK Lc\n") && !st.to_lowercase().contains("tanh"), "{st}");
    let xml = export_code(ctl, Some(&dir), &[], CodeTarget::Plcopen, 0.1, &dir.join("xml")).unwrap_or_else(|e| panic!("{e}"));
    let xml_text = std::fs::read_to_string(&xml[0]).unwrap();
    assert!(xml_text.contains("<pou name=\"Lc_forward\" pouType=\"function\">") && !xml_text.contains("ctl.NanSignal") && std::fs::read_to_string(&xml[1]).unwrap().contains("NanSignal instead"), "the example program maps no NanSignal; the notes say it");
    export_code(ctl, Some(&dir), &[], CodeTarget::C, 0.1, &dir.join("c")).unwrap_or_else(|e| panic!("{e}"));
    if std::process::Command::new("cc").arg("--version").output().is_err() {
        return;
    }
    let run = "model Run\n  Lc ctl;\nequation\n  ctl.X1 = 1 + 3*sin(0.9*time);\n  ctl.X2 = 0.8*cos(1.7*time);\n  ctl.U = 4*sin(0.9*time);\n  annotation(experiment(StopTime = 10, Interval = 0.05));\nend Run;\n";
    let (id, _, log) = run_to_end(&load(run), Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let (t, y) = trace("ctl.Y", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    let driver = "#include <math.h>\n#include <stdio.h>\n#include \"Lc.h\"\nint main(void) {\n  static LcState s;\n  Lc_startup(&s);\n  for (int k = 0; k < 99; k++) {\n    double t = k*0.1;\n    s.X1 = (float)(1.0 + 3.0*sin(0.9*t));\n    s.X2 = (float)(0.8*cos(1.7*t));\n    s.U = (float)(4.0*sin(0.9*t));\n    if (k == 40) s.X1 = NAN;\n    if (k == 60) s.X2 = -INFINITY;\n    Lc_dostep(&s);\n    printf(\"%.9g %u %u\\n\", (double)s.Y, (unsigned)s.rumoca_galec_error_signal_status, (unsigned)s.F);\n  }\n  return 0;\n}\n";
    // (a cycle given a NaN or an infinity: Fault, Y the baseline within YMin..YMax; any other, no Fault)
    let fault = |k: usize, y: f64, f: f64| {
        let bad = k == 40 || k == 60;
        let base = (4.0 * (0.9 * k as f64 * 0.1).sin()).clamp(-2.0, 6.0);
        assert!(f == f64::from(u8::from(bad)) && (!bad || (y - base).abs() < 1e-6), "cycle {k}: Y {y}, Fault {f}; the baseline {base}");
        bad
    };
    let c = dir.join("c");
    std::fs::write(c.join("drv.c"), driver).unwrap();
    let built = std::process::Command::new("cc").current_dir(&c).args(["-std=c99", "-O2", "drv.c", "Lc.c", "rumoca_galec_kernels.c", "-lm", "-o", "drv"]).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let out = std::process::Command::new(c.join("drv")).output().unwrap();
    let (mut worst, mut span, mut capped) = (0.0f64, (f64::MAX, f64::MIN), false);
    for (k, l) in String::from_utf8_lossy(&out.stdout).lines().enumerate() {
        let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
        // (the output in the middle of the cycle: the sample's residual, the baseline then)
        let at = t.iter().position(|x| *x >= k as f64 * 0.1 - 1e-9).unwrap();
        // (the NaN compared: eFMI's NAN signal, 4, and on; no fault)
        assert_eq!(v[1], if k == 40 { 4.0 } else { 0.0 }, "cycle {k}: its error status");
        if fault(k, v[0], v[2]) {
            continue;
        }
        worst = worst.max((v[0] - y[at]).abs());
        span = (span.0.min(y[at]), span.1.max(y[at]));
        capped |= y[at] == -2.0 || y[at] == 6.0;
    }
    assert!(worst < 1e-4 && span.1 - span.0 > 2.0, "Y in C {worst} off its run's, which moved over {span:?}");
    assert!(capped, "Y never at YMin or YMax: {span:?}");
    // (the Structured Text the same, without an error: a NaN it only compares is none; its
    // NanSignal where the C raises its NAN signal)
    let set = "fb.X1.value = 1.0 + 3.0*sin(0.9*t);\n    fb.X2.value = 0.8*cos(1.7*t);\n    fb.U.value = 4.0*sin(0.9*t);\n    if (k == 40) fb.X1.value = NAN;\n    if (k == 60) fb.X2.value = -INFINITY;";
    if let Some(out) = st_runs(&std::fs::read_to_string(&st_file).unwrap(), "Lc", 0.1, 99, set, "printf(\"%.17g %d %d %d\\n\", fb.Y.value, (int)fb.ERROR.value, (int)fb.F.value, (int)fb.NANSIGNAL.value);") {
        let mut worst = 0.0f64;
        for (k, l) in out.lines().enumerate() {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!((v[1], v[3]), (0.0, f64::from(u8::from(k == 40))), "ST cycle {k}: its Error and NanSignal");
            if !fault(k, v[0], v[2]) {
                worst = worst.max((v[0] - y[t.iter().position(|x| *x >= k as f64 * 0.1 - 1e-9).unwrap()]).abs());
            }
        }
        assert!(worst < 1e-6, "Y in ST {worst} off its run's");
    }
    _ = std::fs::remove_dir_all(&dir);
}

/// A diagram's continuous controller exported: its blocks the sampled ones at the cycle given;
/// as Structured Text a function block with its inputs, outputs and parameters. A plant's part
/// is refused, said.
#[test]
fn a_diagram_s_controller_is_exported_as_structured_text() {
    let ctl = SAMPLED_CTL.replace("Fabelica.Automation.Sampled.PIDController pid(Kp = 2, Tn = 5, Tv = 1, YMax = 80, Ts = 0.1)", "Fabelica.Automation.Control.PIDController pid(Kp = 2, Tn = 5, Tv = 1, YMax = 80)")
        .replace("Fabelica.Automation.Sampled.OnDelay delay(T = 0.5, Ts = 0.1)", "Fabelica.Automation.Logic.OnDelay delay(T = 0.5)");
    let dir = std::env::temp_dir().join(format!("fabelica-export-st-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    let files = export_code(&ctl, None, &[], CodeTarget::St, 0.05, &dir).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&files[0]).unwrap();
    assert!(files[0].ends_with("Ctl.st"), "{files:?}");
    for want in ["FUNCTION_BLOCK Ctl\n", "    SP : LREAL := 0.0;\n", "    START : BOOL := FALSE;\n", "    Y : LREAL := 0.0;\n", "    STEP2 : DINT", "Named otherwise here (a keyword of ST's, or a name taken): ON is ON2, STEP is STEP2.", "    Error : BOOL;\n",
                 "    pid_Kp : LREAL := 2.0;\n", "FUNCTION Ctl_stepAfter : BOOL\n", "END_FUNCTION_BLOCK\n"] {
        assert!(st.contains(want), "{want:?} in\n{st}");
    }
    // (a block's Ts fixed in the code, its cycle: a number there, no input, no variable)
    assert!(!st.contains("pid_Ts") && st.contains(" / 0.05)"), "{st}");
    // (no conditional expression, no GALEC name left, each IF closed)
    let code = &st[st.find("*)").unwrap()..];
    // (a failed call taken back at the next, in what a call reads before it writes it: the PI's
    // state of the cycle before, not the one each cycle sets first; a NaN in its Reals a failure)
    assert!(code.contains("IF Error THEN\n") && code.contains("\n    previous_pid_x := before_previous_pid_x;\n") && code.contains("before_previous_pid_x := previous_pid_x;") && !code.contains("before_pid_x") && code.contains("(previous_pid_I <> previous_pid_I)") && code.contains("(Y <> Y)"), "{st}");
    assert!(!code.contains('\'') && !code.contains("__") && !code.contains("IF TRUE THEN") && !code.contains("DINT_TO_LREAL(0)"), "{st}");
    assert_eq!(st.matches("IF ").count() - st.matches("ELSIF ").count() - st.matches("END_IF").count(), 0, "{st}");
    // (no branch without a statement: a PLC's IDE asks for one)
    let lines: Vec<&str> = code.lines().map(str::trim).collect();
    assert!(!lines.windows(2).any(|w| (w[0].ends_with("THEN") || w[0] == "ELSE") && (w[1].starts_with("END_IF") || w[1] == "ELSE" || w[1].starts_with("ELSIF"))), "{st}");
    let plant = ctl.replace("equation\n", "  Fabelica.Process.Valves.Valve v1 annotation(Placement(transformation(origin = {60, 0}, extent = {{-10, -10}, {10, 10}})));\nequation\n");
    let e = export_code(&plant, None, &[], CodeTarget::St, 0.05, &dir).unwrap_err();
    assert!(e.contains("v1: Fabelica.Process.Valves.Valve is a part of the plant"), "{e}");
    assert!(export_code(&ctl, None, &[], CodeTarget::St, 0.0, &dir).is_err(), "a cycle of 0 s");
    _ = std::fs::remove_dir_all(&dir);
}

/// A tool: every library class's symbol as JSON, to look at them all at once
/// (`ICONS_TO=<file> cargo test dump_the_library_icons -- --ignored`).
#[test]
#[ignore]
fn dump_the_library_icons() {
    let Ok(to) = std::env::var("ICONS_TO") else { return };
    let lib = MoLib::for_dir(None, &[]);
    let all: Vec<_> = lib.classes().into_iter().filter(|c| c.0.starts_with("Fabelica.")).filter_map(|(q, _, kind)| lib.symbol_in("", &q).map(|d| serde_json::json!({ "q": q, "kind": kind, "def": d }))).collect();
    std::fs::write(to, serde_json::to_string(&all).unwrap()).unwrap();
}

#[test]
fn icons_are_read_and_written() {
    // TankWithPlc has an experiment annotation and no icon: one is added beside it
    let doc = icon(TANK, None, &[]).unwrap();
    let port = |doc: &IconDoc, n: &str| doc.ports.iter().find_map(|p| match p { Item::Sym { x, y, rot, attrs, .. } if attrs["InstName"] == n => Some((*x, *y, rot.clone(), attrs["MoScale"].clone())), _ => None });
    assert!(doc.shapes.is_empty() && port(&doc, "LT101_PV") == Some((124, -68, "R0".into(), "0.1 0.1".into())), "{:?}", doc.ports);
    // (a connector moved and turned in the Icon view: its iconTransformation, added; its place in the diagram as it was)
    let moved: Vec<Item> = doc.ports.iter().map(|p| match p {
        Item::Sym { attrs, .. } if attrs["InstName"] == "LT101_PV" => Item::Sym { sym: "x".into(), x: 0, y: -400, rot: "R90".into(), attrs: attrs.clone(), extra: vec![] },
        p => p.clone(),
    }).collect();
    let t = set_icon_ports(TANK, &moved).unwrap();
    let st = t.lines().find(|l| l.contains(" LT101_PV")).unwrap();
    assert!(st.contains("iconTransformation(origin = {0, 100}, extent = {{-2, -2}, {2, 2}}, rotation = 270)") && st.contains("transformation(origin"), "{st}");
    assert_eq!(t.lines().filter(|l| l.contains("iconTransformation")).count(), 1, "only the one moved");
    let again = icon(&t, None, &[]).unwrap();
    assert_eq!(port(&again, "LT101_PV"), Some((0, -400, "R90".into(), "0.1 0.1".into())));
    assert_eq!(set_icon_ports(&t, &again.ports).unwrap(), t, "none moved: as it was");
    // (one moved in the diagram instead, the icon's place its diagram's so far: the icon keeps it)
    let moved: Vec<Item> = load(TANK).into_iter().map(|it| match it {
        Item::Sym { sym, x, y, rot, mut attrs, extra } if attrs["InstName"] == "LT101_PV" => {
            attrs.insert("MoIconStays".into(), "1".into());
            Item::Sym { sym, x: x + 80, y, rot, attrs, extra }
        }
        it => it,
    }).collect();
    let t = write(&moved).unwrap();
    let st = t.lines().find(|l| l.contains(" LT101_PV")).unwrap();
    assert!(st.contains("transformation(origin = {41, 17}, extent = {{-2, -2}, {2, 2}}), iconTransformation(origin = {31, 17}, extent = {{-2, -2}, {2, 2}})"), "{st}");
    assert_eq!(port(&icon(&t, None, &[]).unwrap(), "LT101_PV"), port(&doc, "LT101_PV"), "its icon's place as before");
    let line = icon_graphic(&Item::Draw { kind: "LINE".into(), width: "Normal".into(), p: vec![-400, 0, 400, -200], style: None }, None).unwrap();
    let t = set_icon(TANK, &[line.clone()]).unwrap();
    assert!(t.contains("annotation(Icon(graphics = {Line(points = {{-100, 0}, {100, 50}}, color = {63, 63, 70})}), experiment(StopTime = 600, Interval = 0.1));"), "{t}");
    assert_eq!(write(&load(&t)).unwrap(), t);
    // read back: every graphic editable as drawn (a polygon, a filled rectangle, a text, a
    // line's origin and rotation folded into its points); a rotated text kept as written
    let t2 = set_icon(&t, &[line.clone(), "Polygon(points = {{0, 0}, {10, 0}, {0, 10}})".into(), "Rectangle(extent = {{-50, 50}, {50, -50}}, fillPattern = FillPattern.Solid)".into(), "Ellipse(extent = {{-10, 10}, {10, -10}})".into(), "Text(extent = {{-20, 10}, {20, -10}}, textString = \"%name\")".into(), "Line(origin = {10, 0}, rotation = 90, points = {{0, 0}, {10, 0}, {10, 10}})".into(), "Text(rotation = 90, extent = {{-20, 10}, {20, -10}}, textString = \"T\")".into()]).unwrap();
    let doc = icon(&t2, None, &[]).unwrap();
    let kinds: Vec<_> = doc.shapes.iter().map(|s| s.1.as_ref().map(|i| match i { Item::Draw { kind, p, .. } => (kind.clone(), p.clone()), _ => unreachable!() })).collect();
    assert_eq!(kinds, [Some(("LINE".into(), vec![-400, 0, 400, -200])), Some(("POLYGON".into(), vec![0, 0, 40, 0, 0, -40])), Some(("RECTANGLE".into(), vec![-200, -200, 200, 200])), Some(("CIRCLE".into(), vec![-40, -40, 40, 40])), Some(("TEXT".into(), vec![-80, -40, 80, 40])), Some(("LINE".into(), vec![40, 0, 40, -40, 0, -40])), None]);
    assert_eq!((doc.shapes[0].0.as_str(), doc.bg.len()), (line.as_str(), 1));
    assert!(doc.shapes[2].2.as_ref().is_some_and(|s| s.fill == Some([0, 0, 0])) && doc.shapes[4].2.as_ref().is_some_and(|s| s.text == "%name"));
    // (a line with an origin and a rotation moved: its points as drawn, the two gone)
    let Some(Item::Draw { p, .. }) = doc.shapes[5].1.clone() else { unreachable!() };
    let moved = Item::Draw { kind: "LINE".into(), width: "Normal".into(), p: p.iter().map(|v| v + 40).collect(), style: None };
    assert_eq!(icon_graphic(&moved, Some(&doc.shapes[5].0)).unwrap(), "Line(points = {{20, -10}, {20, 0}, {10, 0}})");
    // (a property changed: the graphic written so, drawn so)
    let (g, look) = graphic_set("Rectangle(extent = {{-50, 50}, {50, -50}}, lineColor = {1, 2, 3})", Some("fillColor"), Some("{255, 0, 0}")).unwrap();
    let (g, look2) = graphic_set(&g, Some("fillPattern"), Some("FillPattern.Solid")).map(|(g, l)| (g, (look, l))).unwrap();
    assert_eq!(g, "Rectangle(extent = {{-50, 50}, {50, -50}}, lineColor = {1, 2, 3}, fillColor = {255, 0, 0}, fillPattern = FillPattern.Solid)");
    assert!(look2.0.fill.is_none() && look2.1.fill == Some([255, 0, 0]) && look2.1.stroke == Some([1, 2, 3]));
    assert_eq!(graphic_set(&g, Some("fillPattern"), None).unwrap().0, "Rectangle(extent = {{-50, 50}, {50, -50}}, lineColor = {1, 2, 3}, fillColor = {255, 0, 0})");
    // (a new polygon and text: what the editor writes for them)
    let poly = Item::Draw { kind: "POLYGON".into(), width: "Normal".into(), p: vec![0, 0, 40, 0, 0, -40], style: None };
    assert_eq!(icon_graphic(&poly, None).unwrap(), "Polygon(points = {{0, 0}, {10, 0}, {0, 10}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)");
    // no annotation at all; an Icon without graphics
    let bare = "model M\n  Real x;\nend M;\n";
    assert_eq!(set_icon(bare, &["Ellipse(extent = {{-1, 1}, {1, -1}})".into()]).unwrap(), "model M\n  Real x;\n  annotation(Icon(graphics = {Ellipse(extent = {{-1, 1}, {1, -1}})}));\nend M;\n");
    let empty = "model M\n  annotation(Icon(coordinateSystem(extent = {{-100, -100}, {100, 100}})));\nend M;\n";
    assert!(set_icon(empty, &["Line(points = {{0, 0}, {1, 1}})".into()]).unwrap().contains("Icon(graphics = {Line(points = {{0, 0}, {1, 1}})}, coordinateSystem("));
    assert!(icon(FABELICA_LIB, None, &[]).is_err());
    // moved: written as it was, at its new place
    let moved = Item::Draw { kind: "RECTANGLE".into(), width: "Normal".into(), p: vec![0, 0, 40, 40], style: None };
    assert_eq!(icon_graphic(&moved, Some("Rectangle(extent = {{-50, 50}, {50, -50}}, lineColor = {1, 2, 3}, pattern = LinePattern.Dash)")).unwrap(), "Rectangle(extent = {{0, 0}, {10, -10}}, lineColor = {1, 2, 3}, pattern = LinePattern.Dash)");
    assert_eq!(icon_graphic(&moved, Some("Ellipse(extent = {{0, 0}, {1, 1}})")).unwrap(), "Rectangle(extent = {{0, 0}, {10, -10}}, lineColor = {63, 63, 70})");
}

/// A model of the folder as a component of another diagram: found, drawn by its icon, compiled.
#[test]
fn a_folder_s_model_is_a_component() {
    let dir = std::env::temp_dir().join(format!("fabelica-folder-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pl = |x: i32| format!("annotation(Placement(transformation(extent = {{{{{}, -10}}, {{{}, 10}}}})))", x - 10, x + 10);
    std::fs::write(dir.join("Gain.mo"), format!("model Gain \"Twice its input\"\n  Fabelica.Interfaces.RealInput u {};\n  Fabelica.Interfaces.RealOutput y {};\nequation\n  y = Twice(u);\n  annotation(Icon(graphics = {{Rectangle(extent = {{{{-100, 100}}, {{100, -100}}}})}}));\nend Gain;\n", pl(-110), pl(110))).unwrap();
    // (a function of the folder, which the folder's model uses: compiled with it)
    // (`within;` of no package, as some tools write it; a byte order mark)
    std::fs::write(dir.join("Twice.mo"), "\u{feff}within ;\nfunction Twice\n  input Real x;\n  output Real y;\nalgorithm\n  y := 2*x;\nend Twice;\n").unwrap();
    let lib = MoLib::for_dir(Some(&dir), &[]);
    assert!(lib.classes().iter().any(|c| c.0 == "Gain" && c.1 == "Twice its input"));
    assert_eq!(lib.symbol("Gain").unwrap().pins.iter().map(|p| (p.name.as_str(), p.x)).collect::<Vec<_>>(), [("u", -88), ("y", 88)]);
    let top = format!("model Top\n  Gain g {};\n  Fabelica.Interfaces.RealInput U(start = 1.5) {};\n  Fabelica.Interfaces.RealOutput Y {};\nequation\n  connect(U, g.u);\n  connect(g.y, Y);\nend Top;\n", pl(0), pl(-40), pl(40));
    std::fs::write(dir.join("Top.mo"), &top).unwrap(); // (the diagram's own file is there too: not taken twice)
    // (a diagram has no icon: placed elsewhere, a box with its name and connectors)
    let sym = MoLib::for_dir(Some(&dir), &[]).symbol("Top").unwrap();
    assert!(sym.mo.first().is_some_and(|s| s.k == "rect") && sym.mo.iter().any(|s| s.text == "%name") && sym.pins.len() == 2, "{sym:?}");
    std::fs::write(dir.join("Broken.mo"), "model Broken\n  Real x\nend Broken;\n").unwrap(); // (not used: stops nothing)
    let (id, ..) = simulate_in(&load(&top), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(trace("Y", id, None).unwrap().unwrap().1.last(), Some(&3.0));
    // (a component's latest values, the model's own; the file of a folder's model)
    assert!(super::values(id, "g", None).iter().any(|(n, v)| n == "g.y" && *v == 3.0) && super::values(id, "", None).iter().any(|(n, _)| n == "Y"));
    assert_eq!(class_file("Gain", Some(&dir), &[], ""), Some(dir.join("Gain.mo")));
    // (fetched on from a sample: only what follows it)
    let all = trace("Y * 2", id, None).unwrap().unwrap();
    let part = trace("Y * 2", id, Some(all.0[2])).unwrap().unwrap(); // (after the third sample's time)
    assert!(part.0 == all.0[3..] && part.1 == all.1[3..] && trace("1", id, Some(f64::MAX)).unwrap().unwrap().0.is_empty());
    assert!(snapshot(id).is_some() && snapshot(u64::MAX).is_none() && !is_live(id));
    std::fs::remove_dir_all(dir).ok();
}

/// A diagram of a package (`within P;`) runs, its package's classes found by their full names.
#[test]
fn a_package_s_diagram_runs() {
    let root = std::env::temp_dir().join(format!("fabelica-within-{}", std::process::id()));
    let dir = root.join("P");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("package.mo"), "package P\nend P;\n").unwrap();
    std::fs::write(dir.join("Gain.mo"), "within P;\nmodel Gain\n  Real y = 2;\nend Gain;\n").unwrap();
    let d = "within P;\nmodel D\n  P.Gain g;\n  Real x(start = 0);\nequation\n  der(x) = g.y;\n  annotation(experiment(StopTime = 1, Interval = 0.1));\nend D;\n";
    std::fs::write(dir.join("D.mo"), d).unwrap();
    let (id, _, log) = simulate_in(&load(d), Some(&dir)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    assert!((trace("x", id, None).unwrap().unwrap().1.last().unwrap() - 2.0).abs() < 1e-6);
    std::fs::remove_dir_all(root).ok();
}

/// A library folder: a package in files (`within`), its class a component with a symbol,
/// compiled through rumoca's source roots.
#[test]
fn a_library_folder_is_used() {
    let dir = std::env::temp_dir().join(format!("fabelica-lib-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("MyLib")).unwrap();
    std::fs::write(dir.join("MyLib/package.mo"), "package MyLib \"A library of ours\"\nend MyLib;\n").unwrap();
    let pl = |x: i32| format!("annotation(Placement(transformation(extent = {{{{{}, -10}}, {{{}, 10}}}})))", x - 10, x + 10);
    std::fs::write(dir.join("MyLib/Triple.mo"), format!("within MyLib;\nmodel Triple \"Three times its input\"\n  Fabelica.Interfaces.RealInput u {};\n  Fabelica.Interfaces.RealOutput y(unit = \"V\") {};\nequation\n  y = 3*u;\nend Triple;\n", pl(-110), pl(110))).unwrap();
    let libs = vec![dir.clone()];
    let lib = MoLib::for_dir(None, &libs);
    assert!(lib.classes().iter().any(|c| c.0 == "MyLib.Triple" && c.1 == "Three times its input"));
    assert_eq!(lib.symbol("MyLib.Triple").unwrap().pins.len(), 2);
    let top = format!("model Top\n  MyLib.Triple g {};\n  Fabelica.Interfaces.RealInput U(start = 1.5) {};\n  Fabelica.Interfaces.RealOutput Y {};\nequation\n  connect(U, g.u);\n  connect(g.y, Y);\nend Top;\n", pl(0), pl(-40), pl(40));
    let st = start(&load(&top), None, &libs, 0.0, false, None, |_| {}).unwrap_or_else(|e| panic!("{e}"));
    stop_run(st.id);
    assert_eq!(trace("Y", st.id, None).unwrap().unwrap().1.last(), Some(&4.5));
    assert_eq!(st.units.get("Y").map(String::as_str), Some("V"));
    std::fs::remove_dir_all(dir).ok();
}

/// The MSL's classes are looked up by an index of their names: each found as a search through
/// all its files finds it, and what is no class there as little.
#[test]
fn the_msl_s_classes_are_found_by_index_as_by_search() {
    let lib = MoLib::for_dir(None, &[]);
    let names = lib.names();
    assert!(names.len() > 5000, "{}", names.len());
    for q in names.iter().step_by(13).map(|n| n.0.as_str()).chain(["Modelica", "Modelica.Blocks", "Modelica.Blocks.Continuous.PI.k", "Modelica.No.Such", "Fabelica.Process.Vessels.StorageTank", "Complex", "ModelicaServices.Machine", ""]) {
        let by_search = lib.defs.iter().find_map(|d| class_in(d, q));
        assert_eq!(lib.find(q).map(|c| c as *const _), by_search.map(|c| c as *const _), "{q}");
    }
}

/// The MSL: parsed, its classes listed and drawn with their connectors, a diagram of its
/// blocks and electrical parts compiled and run.
#[test]
fn the_msl_is_there() {
    let t = std::time::Instant::now();
    assert!(msl().len() > 2500, "{}", msl().len());
    eprintln!("MSL parsed in {:?}", t.elapsed());
    let lib = MoLib::for_dir(None, &[]);
    let classes = lib.classes();
    assert!(classes.iter().any(|c| c.0 == "Modelica.Electrical.Analog.Basic.Resistor") && classes.iter().any(|c| c.0 == "Modelica.Blocks.Continuous.FirstOrder"));
    assert!(!classes.iter().any(|c| c.0.contains(".Examples.")));
    let r = lib.symbol("Modelica.Electrical.Analog.Basic.Resistor").unwrap();
    assert_eq!(r.pins.iter().map(|p| (p.name.as_str(), p.x, p.domain.as_str())).collect::<Vec<_>>(), [("p", -80, "elec"), ("n", 80, "elec")]);
    assert!(r.mo.len() > 2 && r.params.iter().any(|p| p.0 == "R"));
    assert!(!r.mo.iter().any(|m| m.dash), "the heat port's dotted line is drawn only with useHeatPort");
    // (units by declared SI types, inherited ones too: a resistor's v, i from OnePort, its pins')
    let u = lib.units("Modelica.Electrical.Analog.Basic.Resistor");
    assert_eq!((u.get("v").map(String::as_str), u.get("i").map(String::as_str), u.get("p.v").map(String::as_str)), (Some("V"), Some("A"), Some("V")), "{u:?}");
    // (connectors' causality: a pump drive's run command in, its feedback out; a pump's ports none)
    let drive = lib.symbol("Fabelica.Automation.Drives.PumpDrive").unwrap();
    let dir = |n: &str| drive.pins.iter().find(|p| p.name == n).map(|p| p.dir.clone()).unwrap();
    let pump = lib.symbol("Fabelica.Process.Pumps.Pump").unwrap();
    assert_eq!((dir("Run").as_str(), dir("IsRunning").as_str(), pump.pins.iter().find(|p| p.name == "A").map(|p| p.dir.as_str())), ("in", "out", Some("")));
    // (a class of a package's file opened: a copy of it alone, the MSL's, the Fabelica library's)
    let f = class_file("Modelica.Blocks.Continuous.FirstOrder", None, &[], "").unwrap();
    assert!(std::fs::read_to_string(&f).is_ok_and(|t| t.starts_with("within Modelica.Blocks.Continuous;\nblock FirstOrder")), "{f:?}");
    assert!(class_file("Fabelica.Process.Pumps.Pump", None, &[], "").is_some_and(|f| std::fs::read_to_string(f).is_ok_and(|t| t.starts_with("within Fabelica.Process.Pumps;\nmodel Pump"))));
    // (a rotational Support extends a Flange: mechanical, as the flanges it connects to)
    let g = lib.symbol("Modelica.Mechanics.Rotational.Interfaces.Support").unwrap();
    assert_eq!(g.pins.iter().map(|p| p.domain.as_str()).collect::<Vec<_>>(), ["mech"]);
    let f = lib.symbol("Modelica.Blocks.Continuous.FirstOrder").unwrap();
    assert_eq!(f.pins.iter().map(|p| (p.name.as_str(), p.domain.as_str())).collect::<Vec<_>>(), [("u", "real"), ("y", "real")]);
    // a first-order lag of a step, and an RC charged through its resistor
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model M\n  Modelica.Blocks.Sources.Step step(startTime = 0.1) {pl};\n  Modelica.Blocks.Continuous.FirstOrder lag(T = 0.1) {pl};\n  Fabelica.Interfaces.RealOutput Y {pl};\n  Modelica.Electrical.Analog.Sources.ConstantVoltage V(V = 10) {pl};\n  Modelica.Electrical.Analog.Basic.Resistor R(R = 1000) {pl};\n  Modelica.Electrical.Analog.Basic.Capacitor C(C = 1e-4) {pl};\n  Modelica.Electrical.Analog.Basic.Ground G {pl};\nequation\n  connect(step.y, lag.u);\n  connect(lag.y, Y);\n  connect(V.p, R.p);\n  connect(R.n, C.p);\n  connect(C.n, G.p);\n  connect(V.n, G.p);\n  annotation(experiment(StopTime = 0.5, Interval = 0.01));\nend M;\n");
    let t = std::time::Instant::now();
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    eprintln!("compiled and run in {:?}: {log:?}", t.elapsed());
    let at = |n: &str, x: f64| { let (t, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}")); y[t.iter().position(|v| *v >= x - 1e-9).unwrap()] };
    assert!((at("Y", 0.2) - (1.0 - (-1.0f64).exp())).abs() < 0.02, "{}", at("Y", 0.2));
    assert!((at("C.v", 0.1) - 10.0 * (1.0 - (-1.0f64).exp())).abs() < 0.1, "{}", at("C.v", 0.1));
}

/// The heat exchanger between a hot product and a cold service stream of 1 kg/s each (FlowBoundaries
/// at 80 and 20 degC): its outlets settle where both sides' balances meet (K Area = 5000 W/K: a
/// difference of 60 K / (1 + 2 K Area / (m cp))).
#[test]
fn a_heat_exchanger_exchanges() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    // (Modelica.Media's constant-property water: h = cp (T - 0 degC), cp 4184 J/(kg K))
    let src = format!("model X\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary hot(Enthalpy = 334.72) {pl};\n  Fabelica.Process.Net.FlowBoundary cold(Enthalpy = 83.68) {pl};\n  Fabelica.Process.HeatExchangers.HeatExchanger hx {pl};\n  Fabelica.Process.Net.PressureBoundary out1 {pl};\n  Fabelica.Process.Net.PressureBoundary out2 {pl};\n  Fabelica.Interfaces.RealInput F(start = 1) {pl};\nequation\n  connect(F, hot.MassFlow);\n  connect(F, cold.MassFlow);\n  connect(hot.A, hx.P1);\n  connect(hx.P2, out1.A);\n  connect(cold.A, hx.S1);\n  connect(hx.S2, out2.A);\n  annotation(experiment(StopTime = 300, Interval = 0.5));\nend X;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    let d = 60.0 / (1.0 + 2.0 * 5000.0 / 4184.0);
    assert!((last("hx.TP") - (80.0 - 5000.0 * d / 4184.0)).abs() < 0.05 && (last("hx.TS") - (20.0 + 5000.0 * d / 4184.0)).abs() < 0.05, "{} {}", last("hx.TP"), last("hx.TS"));
    assert!((last("hx.Q") + 5.0 * d).abs() < 0.3, "{} kW from the service side", last("hx.Q"));
}

/// The plate heat exchanger in the same plant, its 20 cells along the plate: the outlets the
/// analytic solution has (effectiveness, NTU = K Area / (m cp) = 5000/4184): counter flow
/// NTU/(1 + NTU), parallel flow (1 - exp(-2 NTU))/2; its profile's ends the inlets.
#[test]
fn a_plate_heat_exchanger_meets_the_analytic_solution() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let ntu: f64 = 5000.0 / 4184.0;
    for (arrangement, e) in [("CounterFlow", ntu / (1.0 + ntu)), ("ParallelFlow", (1.0 - (-2.0 * ntu).exp()) / 2.0)] {
        let src = format!("model X\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary hot(Enthalpy = 334.72) {pl};\n  Fabelica.Process.Net.FlowBoundary cold(Enthalpy = 83.68) {pl};\n  Fabelica.Process.HeatExchangers.PlateHeatExchanger hx(Arrangement = Fabelica.Process.HeatExchangers.FlowArrangement.{arrangement}) {pl};\n  Fabelica.Process.Net.PressureBoundary out1 {pl};\n  Fabelica.Process.Net.PressureBoundary out2 {pl};\n  Fabelica.Interfaces.RealInput F(start = 1) {pl};\nequation\n  connect(F, hot.MassFlow);\n  connect(F, cold.MassFlow);\n  connect(hot.A, hx.P1);\n  connect(hx.P2, out1.A);\n  connect(cold.A, hx.S1);\n  connect(hx.S2, out2.A);\n  annotation(experiment(StopTime = 300, Interval = 0.5));\nend X;\n");
        let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
        let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
        // (the service side's outlet and inlet: at the plate's start in counter flow, at its end in parallel flow)
        let (s_out, s_in) = if arrangement == "CounterFlow" { ("hx.TS[1]", "hx.TS[21]") } else { ("hx.TS[21]", "hx.TS[1]") };
        let (hot_out, cold_out) = (last("hx.TP[21]"), last(s_out));
        assert!((hot_out - (80.0 - 60.0 * e)).abs() < 0.02 && (cold_out - (20.0 + 60.0 * e)).abs() < 0.02, "{arrangement}: {hot_out} {cold_out}");
        assert!((last("hx.TP[1]") - 80.0).abs() < 1e-6 && (last(s_in) - 20.0).abs() < 1e-6, "{arrangement}: its inlets");
        assert!((last("hx.Q") + 60.0 * e * 4.184).abs() < 0.1, "{arrangement}: {} kW from the service side", last("hx.Q"));
    }
}

/// The heat pump HeatPump (Fabelica.Process.Refrigeration, Media.R134a) at its expansion valve's 38.4 %: the
/// lecture's operating point (0 and 45 degC: 2.93 and 11.6 bar; 10 K superheat, 15 K subcooling,
/// a COP of 5.4), and what the condenser gives is what the evaporator takes plus the compressor's work.
#[test]
fn the_heat_pump_settles_at_its_operating_point_and_closes_its_energy_balance() {
    let (id, _, log) = simulate(&load(include_str!("../../../examples/HeatPump.mo"))).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    for (name, value, within) in [("PI101_PV", 2.93, 0.03), ("PI102_PV", 11.6, 0.1), ("TDI101_PV", 10.0, 0.5), ("TDI103_PV", 15.0, 0.5), ("COP", 5.38, 0.05)] {
        assert!((last(name) - value).abs() < within, "{name} = {}, not {value}", last(name));
    }
    let (given, taken, work) = (last("e103.Q"), last("e101.Q"), last("v102.P"));
    assert!((given - taken - work).abs() < 0.02 && work > 1.0, "{given} kW given, {taken} kW taken, {work} kW of work");
}

/// Create subsystem: HybridHeating's return boost (its valve, measuring point and indicator, thermostat,
/// wax element, pump and the pump's controller) made a model of its own, its connectors where its
/// connections left it (fluid ports with its own Medium, the stove's temperature in): the plant with one
/// part of it in their place runs as before, the stove burning. One named in an equation: refused.
#[test]
fn a_subsystem_is_made_of_parts() {
    let src = include_str!("../../../examples/HybridHeating.mo").replace("FIRE(start = false)", "FIRE(start = true)").replace("StopTime = 86400", "StopTime = 21600");
    let lib = MoLib::for_dir(None, &[]);
    let insts: Vec<String> = ["boost", "mboost", "tiboost", "thermostat", "element", "pstove", "stoveCtl"].map(String::from).into();
    let (outer, model) = subsystem(&src, &insts, "ReturnBoost", &lib).unwrap();
    assert!(model.starts_with("model ReturnBoost \"Subsystem: boost, mboost") && model.contains("replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby") && model.contains("Fabelica.Process.Valves.ThreeWayValve boost(Kvs = 4, redeclare package Medium = Medium)"), "{model}");
    assert!(outer.contains("ReturnBoost returnBoost(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater) \"Subsystem:") && !outer.contains(" pstove(") && outer.contains("returnBoost."), "{outer}");
    let dir = std::env::temp_dir().join(format!("fabelica-subsystem-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ReturnBoost.mo"), &model).unwrap();
    let ends = |text: &str, dir: Option<&std::path::Path>| {
        let (id, _, log) = simulate_in(&load(text), dir).unwrap_or_else(|e| panic!("{e}"));
        ["T_ROOM", "T_STOVE", "T_BUFFER_TOP", "Q_STOVE"].map(|n| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap())
    };
    let (before, after) = (ends(&src, None), ends(&outer, Some(&dir)));
    std::fs::remove_dir_all(&dir).ok();
    assert!(before.iter().zip(&after).all(|(a, b)| (a - b).abs() < 1e-3), "{before:?} {after:?}");
    let named = src.replacen("  inner Modelica.Fluid.System", "  Real s = pstove.Speed;\n  inner Modelica.Fluid.System", 1);
    assert!(subsystem(&named, &insts, "ReturnBoost", &lib).unwrap_err().contains("Real s = pstove.Speed"));
}

/// Create subsystem on BatchBranches' sequence: the switches its transitions' conditions name
/// (`Condition = lsh730.Above`) stay in the plant, and are inputs of the subsystem, connected to them
/// outside; the start, connected, an input as well. The plant with the subsystem runs as before, and
/// the subsystem exports for a PLC, the switches and the start its inputs.
#[test]
fn a_sequence_s_conditions_are_inputs_of_its_subsystem() {
    let src = EXAMPLES.iter().find(|e| e.0 == "BatchBranches").unwrap().1;
    let lib = MoLib::for_dir(None, &[]);
    let insts: Vec<String> = ["idle", "t1", "fill", "t2", "t3", "fault", "dwell", "heat", "t5", "t4", "dwelt", "hot", "t6", "drain", "t7"].map(String::from).into();
    let (outer, model) = subsystem(src, &insts, "BatchCtl", &lib).unwrap_or_else(|e| panic!("{e}"));
    assert!(model.contains("Fabelica.Interfaces.BooleanInput lsh730_Above ") && model.contains("t2(Condition = lsh730_Above, nOut = 2)") && model.contains("t7(Condition = lsl730_Below)") && !model.contains("lsh730.Above"), "{model}");
    assert!(outer.contains("  connect(lsh730.Above, batchCtl.lsh730_Above);\n") && outer.contains("  connect(ti730.Above, batchCtl.ti730_Above);\n") && outer.contains("batchCtl.t1_Condition"), "{outer}");
    let dir = std::env::temp_dir().join(format!("fabelica-batch-ctl-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("BatchCtl.mo"), &model).unwrap();
    let steps = |text: &str, dir: Option<&std::path::Path>, at: &str| {
        let (id, _, log) = simulate_in(&load(text), dir).unwrap_or_else(|e| panic!("{e}"));
        let (t, y) = trace(&format!("{at}drain.Active"), id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}"));
        let (_, l) = trace("t730.level", id, None).unwrap().unwrap();
        (t[y.iter().position(|v| *v == 1.0).unwrap()], *l.last().unwrap())
    };
    let (before, after) = (steps(src, None, ""), steps(&outer, Some(&dir), "batchCtl."));
    assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-6, "{before:?} {after:?}");
    let st = export_code(&model, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("FUNCTION_BLOCK BatchCtl\n") && st.contains("    lsh730_Above : BOOL := FALSE;\n") && st.contains("    drain_Active : BOOL := FALSE;\n"), "{st}");
    // (the start, by the simulation's time, moved in too: exported, its time the code's, counted by
    // its cycles from its first call)
    let (_, timed) = subsystem(src, &[insts.clone(), vec!["start730".into()]].concat(), "BatchCtl", &lib).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(dir.join("BatchCtl.mo"), &timed).unwrap();
    let st = export_code(&timed, Some(&dir), &[], CodeTarget::St, 0.1, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("time_ticks"), "{st}");
    _ = std::fs::remove_dir_all(&dir);
}

/// Create subsystem on parts of BatchBranches' sequence: its parallel part (t2 to the join t6), a step
/// with its transitions (fill, t3, fault), a branch (heat, t4, hot), its end (drain, t7), its start
/// (idle, t1, fill). The sequence runs through the subsystem's connectors as before, the Check says
/// nothing of it in either diagram (each a part of one sequence), and the part exports for a PLC.
#[test]
fn a_part_of_a_sequence_is_a_subsystem() {
    let src = EXAMPLES.iter().find(|e| e.0 == "BatchBranches").unwrap().1;
    let lib = MoLib::for_dir(None, &[]);
    let steps = |text: &str, dir: Option<&std::path::Path>| {
        let (id, _, log) = simulate_in(&load(text), dir).unwrap_or_else(|e| panic!("{e}"));
        let (t, y) = trace("drain.Active", id, None).unwrap().or_else(|_| trace("branches.drain.Active", id, None).unwrap()).unwrap_or_else(|e| panic!("{e} {log:?}"));
        let (_, l) = trace("t730.level", id, None).unwrap().unwrap();
        (t[y.iter().position(|v| *v == 1.0).unwrap()], *l.last().unwrap())
    };
    let before = steps(src, None);
    for part in [&["t2", "dwell", "heat", "t5", "t4", "dwelt", "hot", "t6"][..], &["fill", "t3", "fault"], &["heat", "t4", "hot"], &["drain", "t7"], &["idle", "t1", "fill"]] {
        let insts: Vec<String> = part.iter().map(|s| s.to_string()).collect();
        let (outer, model) = subsystem(src, &insts, "Branches", &lib).unwrap_or_else(|e| panic!("{part:?}: {e}"));
        let dir = std::env::temp_dir().join(format!("fabelica-branches-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Branches.mo"), &model).unwrap();
        let said = |text: &str| match check_model(text, Some(&dir), &[]) {
            Ok(c) => c.problems,
            Err(e) => e,
        }.into_iter().filter(|p| p.severity == "error" || p.code.is_none()).map(|p| format!("{}: {}", p.inst.unwrap_or_default(), p.message)).collect::<Vec<_>>();
        assert_eq!(said(&model), Vec::<String>::new(), "{part:?}: the subsystem");
        assert_eq!(said(&outer), Vec::<String>::new(), "{part:?}: the diagram");
        let after = steps(&outer, Some(&dir));
        assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-6, "{part:?}: {before:?} {after:?}");
        for t in [CodeTarget::St, CodeTarget::C, CodeTarget::Plcopen] {
            export_code(&model, Some(&dir), &[], t, 0.1, &dir.join("code")).unwrap_or_else(|e| panic!("{part:?}: {e}"));
        }
        _ = std::fs::remove_dir_all(&dir);
    }
}

/// Create superstate (#22) on BatchBranches: fill to drain (the fill's timeout and its fault inside)
/// made the superstate Production, which extends SuperStep, entered at fill and left from drain,
/// each step reset by its abort. Without an abort's transition the batch runs as before; the Check
/// says nothing of either; its code exports. Two ways in, or an InitialStep inside: refused, so said.
#[test]
fn a_part_of_a_sequence_is_a_superstate() {
    let src = EXAMPLES.iter().find(|e| e.0 == "BatchBranches").unwrap().1;
    let lib = MoLib::for_dir(None, &[]);
    let insts: Vec<String> = ["fill", "t2", "t3", "fault", "dwell", "heat", "t5", "t4", "dwelt", "hot", "t6", "drain"].map(String::from).into();
    let (outer, model) = superstate(src, &insts, "Production", &lib).unwrap_or_else(|e| panic!("{e}"));
    assert!(model.contains("  extends Fabelica.Automation.Sequence.SuperStep;\n") && model.contains("connect(enter, fill.inPort[1])") && model.contains("connect(leave, drain.outPort[1])") && !model.contains("annotation(Icon("), "{model}");
    assert!(["fill", "fault", "dwell", "heat", "dwelt", "hot", "drain"].iter().all(|s| model.contains(&format!(" {s}(")) && model.lines().any(|l| l.contains(&format!(" {s}(")) && l.contains("Reset = Abort"))), "{model}");
    assert!(outer.contains("production.inPort[1]") && outer.contains("production.outPort[1]"), "{outer}");
    let dir = std::env::temp_dir().join(format!("fabelica-superstate-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Production.mo"), &model).unwrap();
    let said = |text: &str| match check_model(text, Some(&dir), &[]) {
        Ok(c) => c.problems,
        Err(e) => e,
    }.into_iter().filter(|p| p.severity == "error" || p.code.is_none()).map(|p| format!("{}: {}", p.inst.unwrap_or_default(), p.message)).collect::<Vec<_>>();
    assert_eq!(said(&model), Vec::<String>::new(), "the superstate");
    // (none aborts it yet: said, the rest of the diagram right)
    assert_eq!(said(&outer), ["production: production.abortPort[1] is open: no transition aborts it there (connect one, or set nAbort = 0: aborted only with a superstate it is in; a part of a sequence that none aborts is a subsystem)"], "the diagram");
    assert!(model.lines().filter(|l| l.contains("Fabelica.Automation.Sequence.")).filter(|l| !l.contains("extends")).all(|l| l.contains("Ts = Ts")), "{model}");
    let steps = |text: &str, dir: Option<&std::path::Path>| {
        let (id, _, log) = simulate_in(&load(text), dir).unwrap_or_else(|e| panic!("{e}"));
        let (t, y) = trace("drain.Active", id, None).unwrap().or_else(|_| trace("production.drain.Active", id, None).unwrap()).unwrap_or_else(|e| panic!("{e} {log:?}"));
        let (_, l) = trace("t730.level", id, None).unwrap().unwrap();
        (t[y.iter().position(|v| *v == 1.0).unwrap()], *l.last().unwrap())
    };
    let (before, after) = (steps(src, None), steps(&outer, Some(&dir)));
    assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-6, "{before:?} {after:?}");
    for t in [CodeTarget::St, CodeTarget::C, CodeTarget::Plcopen] {
        export_code(&model, Some(&dir), &[], t, 0.1, &dir.join("code")).unwrap_or_else(|e| panic!("{e}"));
    }
    _ = std::fs::remove_dir_all(&dir);
    let two: Vec<String> = ["dwell", "heat", "t5", "t4", "dwelt", "hot", "t6", "drain"].map(String::from).into();
    assert!(superstate(src, &two, "P", &lib).unwrap_err().contains("a superstate has one way in, one transition into its first step, and at most one way out, one transition out of its end step (none: only its abort leaves it): here 2 in"));
    let first: Vec<String> = ["idle", "t1", "fill"].map(String::from).into();
    assert!(superstate(src, &first, "P", &lib).unwrap_err().starts_with("idle is an InitialStep"));
    // (a part of SuperStep's own name; a step with a Reset of its own)
    let named: Vec<String> = insts.iter().map(|i| if i == "drain" { "leave".to_string() } else { i.clone() }).collect();
    assert!(superstate(&src.replace("drain", "leave"), &named, "P", &lib).unwrap_err().starts_with("leave: a superstate has a member of that name already"));
    assert!(superstate(&src.replace("Step heat \"", "Step heat(Reset = false) \""), &insts, "P", &lib).unwrap_err().starts_with("heat has a Reset of its own"));
    // (in a superstate already, BatchAbort's BatchProduction: a superstate of its dwell, reset with it;
    // a subsystem refused, its steps take that one's Abort)
    let ex = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples"));
    let prod = std::fs::read_to_string(ex.join("BatchProduction.mo")).unwrap();
    let lib = MoLib::for_dir(Some(ex), &[]);
    let part: Vec<String> = ["dwell", "t5", "dwelt"].map(String::from).into();
    assert!(subsystem(&prod, &part, "Rest", &lib).unwrap_err().starts_with("dwell takes Abort from the superstate it is in"));
    let (outer, rest) = superstate(&prod, &part, "Rest", &lib).unwrap_or_else(|e| panic!("{e}"));
    // (one that reads what the superstate it is in has, its Active: refused, it would read the new one's)
    let reads = prod.replace("Transition t5(WaitTime = 300, Ts = Ts)", "Transition t5(WaitTime = 300, Condition = Active, Ts = Ts)");
    assert!(superstate(&reads, &part, "Rest", &lib).unwrap_err().starts_with("t5 reads Active, the superstate's it is in"));
    assert!(outer.contains("Rest rest(Reset = Abort, nAbort = 0, Ts = Ts)") && rest.contains(" dwell(Reset = Abort, Ts = Ts)") && rest.matches("Reset = Abort").count() == 2, "{outer}\n{rest}");
    // (a subsystem of some of its steps among them; blocks of other cycles; a Ts as Modelica may write it)
    let lib = MoLib::for_dir(None, &[]);
    let (with_sub, heating) = subsystem(src, &["heat", "t4", "hot"].map(String::from), "Heating", &lib).unwrap_or_else(|e| panic!("{e}"));
    let hdir = std::env::temp_dir().join(format!("fabelica-superstate-sub-{}", std::process::id()));
    std::fs::create_dir_all(&hdir).unwrap();
    std::fs::write(hdir.join("Heating.mo"), &heating).unwrap();
    let held: Vec<String> = ["fill", "t2", "t3", "fault", "dwell", "heating", "t5", "dwelt", "t6", "drain"].map(String::from).into();
    assert!(superstate(&with_sub, &held, "P", &MoLib::for_dir(Some(&hdir), &[])).unwrap_err().starts_with("heating holds a part of the sequence"));
    _ = std::fs::remove_dir_all(&hdir);
    assert!(superstate(&src.replace("Transition t5(WaitTime = 300)", "Transition t5(WaitTime = 300, Ts = 0.5)"), &insts, "P", &lib).unwrap_err().starts_with("its blocks run at other cycles"));
    assert!(superstate(&src.replace("Transition t5(WaitTime = 300)", "Transition t5(WaitTime = 300, Ts = 0.10)"), &insts, "P", &lib).is_ok(), "0.10 is the steps' 0.1");
    // (a recipe's step: read from the diagram's top level, not in a superstate)
    assert!(superstate(&src.replace("Sequence.Step fill(", "Sequence.ServiceStep fill("), &insts, "P", &lib).unwrap_err().starts_with("fill is a recipe's step"));
    let (_, model) = superstate(&src.replace("Step fill(nOut = 2)", "Step fill(final Ts = 0.1, nOut = 2)"), &insts, "P", &lib).unwrap_or_else(|e| panic!("{e}"));
    assert!(model.contains(" fill(Reset = Abort, nOut = 2, Ts = Ts)"), "{model}");
    // (an end of a connection not found in a longer name: v1.u, not in pv1.u)
    let pass = "Modelica.Blocks.Routing.RealPassThrough";
    let t = format!("model T\n  {pass} pv1 annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n  {pass} v1 annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\nequation\n  connect(pv1.u, v1.u);\nend T;\n");
    let (outer, _) = subsystem(&t, &["v1".to_string()], "S", &lib).unwrap_or_else(|e| panic!("{e}"));
    assert!(outer.contains("connect(pv1.u, s.v1_u);"), "{outer}");
    // (inside one, a superstate named as one of SuperStep's members: its part's name another)
    let (outer, _) = superstate(&prod, &part, "Leave", &lib).unwrap_or_else(|e| panic!("{e}"));
    assert!(outer.contains("Leave leave1(") && !outer.contains("Leave leave("), "{outer}");
    // (none out, the fill's fault step alone: one its abort alone leaves, nOut = 0)
    let (outer, halt) = superstate(src, &["fault".to_string()], "Halt", &MoLib::for_dir(None, &[])).unwrap_or_else(|e| panic!("{e}"));
    assert!(halt.contains("  extends Fabelica.Automation.Sequence.SuperStep(nOut = 0);\n") && !halt.contains("leave") && outer.contains("halt.inPort[1]") && !outer.contains("halt.outPort"), "{halt}\n{outer}");
    // (a modifier of a member's name, `Active(start = false)`: no read of the superstate's Active)
    let modifies = prod.replace("Transition t5(WaitTime = 300, Ts = Ts)", "Transition t5(WaitTime = 300, Active(start = false), Ts = Ts)");
    assert!(superstate(&modifies, &part, "Rest", &MoLib::for_dir(Some(ex), &[])).is_ok());
    // (one reading the superstate's Active by ==: a read, refused)
    let compares = prod.replace("Transition t5(WaitTime = 300, Ts = Ts)", "Transition t5(WaitTime = 300, Condition = Active == true, Ts = Ts)");
    assert!(superstate(&compares, &part, "Rest", &MoLib::for_dir(Some(ex), &[])).unwrap_err().starts_with("t5 reads Active"));
    // (a keyword as the class's name: refused)
    assert!(superstate(src, &["fault".to_string()], "when", &MoLib::for_dir(None, &[])).unwrap_err().contains("a word of Modelica's own"));
    assert!(superstate(src, &["fault".to_string()], "Fabelica", &MoLib::for_dir(None, &[])).unwrap_err().contains("a class of that name is there already"));
    // (named as a keyword, End: its part end1, not end)
    let (outer, _) = superstate(src, &["fault".to_string()], "End", &MoLib::for_dir(None, &[])).unwrap_or_else(|e| panic!("{e}"));
    assert!(outer.contains("End end1(") || outer.contains("End end1 "), "{outer}");
    // (one naming a parameter of the diagram's that is not drawn: refused, its class would not have it)
    let w = src.replacen("equation\n", "  parameter Real W = 300;\nequation\n", 1).replace("Transition t5(WaitTime = 300)", "Transition t5(WaitTime = W)");
    for e in [superstate(&w, &insts, "P", &MoLib::for_dir(None, &[])), subsystem(&w, &insts, "P", &MoLib::for_dir(None, &[]))] {
        assert!(e.as_ref().unwrap_err().starts_with("t5: names W, declared in this class but not drawn"), "{e:?}");
    }
    // (what a declaration declares: an equation, an assignment none)
    assert_eq!(decl_name("parameter Real W = 300, V = f(1, 2) \"w\";"), ["W", "V"]);
    assert_eq!(decl_name("Real[3] v;"), ["v"]);
    assert!(decl_name("y = sensor.y;").is_empty() && decl_name("x[1] := 2;").is_empty() && decl_name("when c then").is_empty());
    // (a class named as a part the diagram keeps, as a member of the superstate it is in: refused)
    assert!(subsystem(src, &insts, "t730", &MoLib::for_dir(None, &[])).unwrap_err().contains("a name of the diagram's already"));
    assert!(superstate(&prod, &part, "Abort", &MoLib::for_dir(Some(ex), &[])).unwrap_err().contains("a member of the superstate's"));
    // (the second name of a declaration; one compared by ==)
    let v = src.replacen("equation\n", "  parameter Real W = 300, V = 5;\nequation\n", 1).replace("Transition t5(WaitTime = 300)", "Transition t5(WaitTime = V)");
    assert!(subsystem(&v, &insts, "P", &MoLib::for_dir(None, &[])).unwrap_err().starts_with("t5: names V"));
    let n = src.replacen("equation\n", "  parameter Integer N = 2;\nequation\n", 1).replace("Transition t5(WaitTime = 300)", "Transition t5(WaitTime = 300, Condition = N == 2)");
    assert!(subsystem(&n, &insts, "P", &MoLib::for_dir(None, &[])).unwrap_err().starts_with("t5: names N"));
    // (the diagram's Ts read where the blocks run at another cycle: refused; where they run at it, Ts = Ts: the instance's too)
    let ts = src.replacen("equation\n", "  parameter Real Ts = 0.5;\nequation\n", 1).replace("Transition t5(WaitTime = 300)", "Transition t5(WaitTime = 10*Ts)");
    assert!(superstate(&ts, &insts, "P", &MoLib::for_dir(None, &[])).unwrap_err().starts_with("t5: names Ts"));
    let all = insts.iter().fold(ts.clone(), |t, i| t.replacen(&format!(" {i}("), &format!(" {i}(Ts = Ts, "), 1).replacen(&format!(" {i} \""), &format!(" {i}(Ts = Ts) \""), 1));
    let (outer, _) = superstate(&all, &insts, "P", &MoLib::for_dir(None, &[])).unwrap_or_else(|e| panic!("{e}"));
    assert!(outer.contains("P p(Ts = Ts)"), "{outer}");
    // (blocks on a cycle of their class's, a superstate's `extends SuperStep(Ts = 0.5)`: the new one's instance at it)
    let hdir = std::env::temp_dir().join(format!("fabelica-superstate-ts-{}", std::process::id()));
    std::fs::create_dir_all(&hdir).unwrap();
    std::fs::write(hdir.join("Slow.mo"), "model Slow\n  extends Fabelica.Automation.Sequence.SuperStep(Ts = 0.5);\n  Fabelica.Automation.Sequence.Step s(Reset = Abort, Ts = Ts) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(enter, s.inPort[1]);\n  connect(s.outPort[1], leave);\nend Slow;\n").unwrap();
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let slow = format!("model T\n  Fabelica.Automation.Sequence.InitialStep i {pl};\n  Fabelica.Automation.Sequence.Transition a(Ts = 0.5) {pl};\n  Slow s1 {pl};\n  Fabelica.Automation.Sequence.Transition b(Ts = 0.5) {pl};\n  Fabelica.Automation.Sequence.Step e(nOut = 0, Ts = 0.5) {pl};\nequation\n  connect(i.outPort[1], a.inPort[1]);\n  connect(a.outPort[1], s1.inPort[1]);\n  connect(s1.outPort[1], b.inPort[1]);\n  connect(b.outPort[1], e.inPort[1]);\nend T;\n");
    let (outer, _) = superstate(&slow, &["s1".to_string()], "Outer", &MoLib::for_dir(Some(&hdir), &[])).unwrap_or_else(|e| panic!("{e}"));
    assert!(outer.contains("Outer outer1(Ts = 0.5)"), "{outer}");
    _ = std::fs::remove_dir_all(&hdir);
    // (a part named as its type's last word: its modifiers, not its type's)
    assert_eq!(mod_of("Fabelica.Automation.Sequence.Step Step(nOut = 2) \"Step\"", "Step", "nOut").as_deref(), Some("2"));
    assert_eq!(mod_of("Fabelica.Automation.Sequence.Step s[2](nOut = 2)", "s", "nOut").as_deref(), Some("2"));
}

/// Create subsystem on DosingPEA: its services, procedures, parameters, views, monitors and logic (the
/// comparisons that end Fill and Drain parts of the diagram, not equations of its text) made the
/// model DosingCtl, the level its input, the valves' set points and the pump its outputs. The plant
/// with DosingCtl in their place fills and drains as before; DosingCtl exports for a PLC with its
/// PEA's frame and is a PEA of its own, its two services.
#[test]
fn the_dosing_pea_s_logic_is_a_subsystem_for_a_plc() {
    let src = EXAMPLES.iter().find(|e| e.0 == "DosingPEA").unwrap().1;
    let lib = MoLib::for_dir(None, &[]);
    let insts: Vec<String> = ["Filling", "Fill", "TargetLevel", "FilledLevel", "Slow", "Batch", "BatchInTank", "FillLevel", "fillDone", "lshh101", "IS101", "V101", "notFill", "slow101",
        "Draining", "Drain", "DrainLevel", "drainDone", "V102", "P101", "notDrain", "Level", "PumpRunning", "LevelLimits", "PumpSwitching"].map(String::from).into();
    let (outer, model) = subsystem(src, &insts, "DosingCtl", &lib).unwrap_or_else(|e| panic!("{e}"));
    // (the level, which feeds seven of its blocks: one input, named after it; connected once outside)
    assert!(model.contains("  Fabelica.Interfaces.RealInput lt101_PV ") && !model.contains("fillDone_u1") && outer.matches("connect(lt101.PV, dosingCtl.").count() == 1, "{model}\n{outer}");
    let dir = std::env::temp_dir().join(format!("fabelica-dosing-ctl-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("DosingCtl.mo"), &model).unwrap();
    let level = |text: &str, dir: Option<&std::path::Path>| {
        let (id, _, log) = simulate_in(&load(text), dir).unwrap_or_else(|e| panic!("{e}"));
        let (t, y) = trace("lt101.PV", id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}"));
        [190.0, 450.0].map(|s| y[t.iter().position(|v| *v >= s).unwrap()])
    };
    let (before, after) = (level(src, None), level(&outer, Some(&dir)));
    assert!(before.iter().zip(&after).all(|(a, b)| (a - b).abs() < 1e-6), "{before:?} {after:?}");
    let st = export_code(&model, Some(&dir), &[], CodeTarget::St, 0.5, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("FUNCTION_BLOCK DosingCtl\n") && st.contains("PROGRAM DosingCtl_PEA") && st.contains("    Filling : MTP_ServiceControl;"), "{st}");
    let pea = mtp::pea_of(&model, Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(pea.services.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Filling", "Draining"]);
    _ = std::fs::remove_dir_all(&dir);
}

/// A recipe in DosingPEA's diagram (DosingRecipe): its ServiceSteps call Fill, its values TargetLevel
/// 1.2 m and batch 7 given as the POL gives them, and then Drain, in the POL's place; each service back
/// to Idle once its step is left. Its BatchML as Recipol reads it, the procedures and parameters by
/// their IDs in the PEA's MTP. A value of no parameter of the step's procedure, a recipe's transition
/// that waits: refused. Its logic with the recipe a subsystem exported for a PLC: the recipe left out,
/// said so. The Check: nothing.
#[test]
fn a_recipe_calls_its_procedures_in_the_pol_s_place() {
    let src = EXAMPLES.iter().find(|e| e.0 == "DosingRecipe").unwrap().1;
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    let tr = |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}"));
    let (t, filling) = tr("Filling.StateCur");
    let at = |y: &[f64], s: f64| y[t.iter().position(|v| *v >= s - 0.25).unwrap()];
    let (level, batch, end, draining) = (tr("lt101.PV").1, tr("BatchInTank.V").1, tr("End.Active").1, tr("Draining.StateCur").1);
    let k = filling.iter().position(|s| *s == 131072.0).expect("Filling completes");
    assert!((level[k] - 1.2).abs() < 0.02 && batch[k] == 7.0, "completed at {} m, batch {}", level[k], batch[k]);
    let last = *t.last().unwrap();
    assert!(at(&end, last) == 1.0 && at(&filling, last) == 16.0 && at(&draining, last) == 16.0 && at(&level, last) < 0.25, "the recipe through, both Idle, the tank drained");
    let problems = match check_model(src, None, &[]) { Ok(c) => c.problems, Err(e) => e };
    assert_eq!(problems.into_iter().filter(|p| p.code.is_none() || p.severity == "error").map(|p| p.message).collect::<Vec<_>>(), Vec::<String>::new());
    let dir = std::env::temp_dir().join(format!("fabelica-recipe-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    let x = std::fs::read_to_string(&export_batchml(src, None, &[], &dir).unwrap_or_else(|e| panic!("{e}"))[0]).unwrap();
    let fill = format!("001:{}", mtp::gid(&["DosingRecipe", "Fill"]));
    assert!(x.contains(&format!("<b2mml:RecipeElementID>{fill}</b2mml:RecipeElementID>")) && x.contains(&format!("<b2mml:Condition>Step {fill} == Completed</b2mml:Condition>")), "{x}");
    assert!(x.contains(&format!("<b2mml:ID>{}</b2mml:ID>", mtp::gid(&["DosingRecipe", "TargetLevel"]))) && x.contains("<b2mml:ValueString>1.2</b2mml:ValueString>") && x.contains("<b2mml:DataType>integer</b2mml:DataType>"), "{x}");
    assert!(x.matches("<b2mml:Link>").count() == 6 && x.contains("<b2mml:RecipeElementType>Begin</b2mml:RecipeElementType>") && x.contains("<b2mml:RecipeElementType>End</b2mml:RecipeElementType>"), "{x}");
    // (the IDs the PEA's MTP gives them)
    let aml = mtp::export_mtp(src, None, &[], &mtp::MtpTarget::default(), "2026-12-02T00:00:00Z", &dir).unwrap_or_else(|e| panic!("{e}"));
    let aml = std::fs::read_to_string(aml.iter().find(|f| f.extension().is_some_and(|e| e == "aml")).unwrap()).unwrap();
    assert!(aml.contains(&format!("ID=\"{}\"", &fill[4..])), "Fill's ID in the MTP");
    let waits = src.replace("Transition t1(Condition = fillStep.Done, Ts = 0.5)", "Transition t1(Condition = fillStep.Done, WaitTime = 5, Ts = 0.5)");
    assert!(export_batchml(&waits, None, &[], &dir).unwrap_err().starts_with("t1: it waits"));
    // (a block of another sequence that reads a recipe step's signal: kept, its input named as cut off)
    let reads = src.replacen("equation\n", "  Modelica.Blocks.Routing.BooleanPassThrough pass annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(fillStep.Active, pass.u);\n", 1);
    let note = recipe_note(&reads, None, &[]).unwrap();
    assert!(note.contains("Cut off from it and open in the code: pass.u;"), "{note}");
    assert!(!recipe_note(src, None, &[]).unwrap().contains("Cut off"));
    // (an output that only fed it, a signal into a recipe's transition: not named)
    let fed = src.replace("Fabelica.Automation.Sequence.Transition t1(Condition = fillStep.Done, Ts = 0.5)", "Fabelica.Automation.Sequence.TransitionWithSignal t1(Ts = 0.5)").replacen("equation\n", "  Modelica.Blocks.Sources.BooleanExpression done(y = fillStep.Done) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(done.y, t1.Condition);\n", 1);
    assert!(!recipe_note(&fed, None, &[]).unwrap().contains("Cut off"), "{}", recipe_note(&fed, None, &[]).unwrap());
    // (a superstate in it: refused, a recipe's steps ServiceSteps)
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Hold.mo"), "model Hold\n  extends Fabelica.Automation.Sequence.SuperStep;\n  Fabelica.Automation.Sequence.Step s(Reset = Abort, Ts = Ts) annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(enter, s.inPort[1]);\n  connect(s.outPort[1], leave);\nend Hold;\n").unwrap();
    let held = src.replace("Fabelica.Automation.Sequence.ServiceStep drainStep(Ts = 0.5)", "Hold drainStep(Ts = 0.5)");
    let e = export_batchml(&held, Some(&dir), &[], &dir).unwrap_err();
    assert!(e.starts_with("drainStep: a superstate in the recipe"), "{e}");
    std::fs::remove_file(dir.join("Hold.mo")).unwrap();
    let wrong = src.replace("Values = \"TargetLevel = 1.2, Batch = 7\"", "Values = \"Level = 1.2\"");
    let e = simulate(&load(&wrong)).map(|_| ()).unwrap_err();
    assert!(e.contains("fillStep: its Values name Level, which is no parameter of its procedure Fill (its parameters: "), "{e}");
    // (a service's configuration parameter is no recipe's, VDI/VDE/NAMUR 2658-4, 6.2.4: refused in the run and the BatchML)
    let config = src.replace("ServiceStep drainStep(Ts = 0.5)", "ServiceStep drainStep(Values = \"DrainLevel = 0.3\", Ts = 0.5)");
    let said = "drainStep: its Values name DrainLevel, a configuration parameter of Draining: a recipe gives its procedures' parameters alone";
    let e = simulate(&load(&config)).map(|_| ()).unwrap_err();
    assert!(e.contains(said), "{e}");
    let e = export_batchml(&config, None, &[], &dir).unwrap_err();
    assert!(e.contains(said), "{e}");
    // (exported for a PLC: its logic and the recipe a subsystem; the recipe left out)
    let lib = MoLib::for_dir(None, &[]);
    let insts: Vec<String> = ["Filling", "Fill", "TargetLevel", "FilledLevel", "Slow", "Batch", "BatchInTank", "FillLevel", "fillDone", "lshh101", "IS101", "V101", "notFill", "slow101",
        "Draining", "Drain", "DrainLevel", "drainDone", "V102", "P101", "notDrain", "Level", "PumpRunning", "LevelLimits", "PumpSwitching", "Init", "t0", "fillStep", "t1", "drainStep", "t2", "End"].map(String::from).into();
    let (_, model) = subsystem(src, &insts, "RecipeCtl", &lib).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(dir.join("RecipeCtl.mo"), &model).unwrap();
    let st = export_code(&model, Some(&dir), &[], CodeTarget::St, 0.5, &dir.join("st")).unwrap_or_else(|e| panic!("{e}"));
    let st = std::fs::read_to_string(&st[0]).unwrap();
    assert!(st.contains("PROGRAM RecipeCtl_PEA") && !st.contains("fillStep"), "{st}");
    assert!(recipe_note(&model, Some(&dir), &[]).is_some_and(|n| n.contains("fillStep") && n.contains("left out")));
    assert!(recipe_served_note(&load(src), None, &[]).is_some_and(|n| n.contains("fillStep") && n.contains("served to a POL")));
    _ = std::fs::remove_dir_all(&dir);
}

/// The hybrid heating HybridHeating a day at 0 degC outside: the supply held at the heating curve's 50 degC,
/// the house at 21 degC (its gains 0.5 kW), the CHP unit running throughout, the heat pump now and then; what
/// the two give, the house takes (the buffers' losses and what they hold within some kWh).
#[test]
fn the_hybrid_heating_keeps_the_house_warm() {
    let (id, _, log) = simulate(&load(include_str!("../../../examples/HybridHeating.mo"))).unwrap_or_else(|e| panic!("{e}"));
    let tr = |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}"));
    let last = |n: &str| *tr(n).1.last().unwrap();
    let kwh = |n: &str| {
        let (t, v) = tr(n);
        t.windows(2).zip(v.windows(2)).map(|(t, v)| (t[1] - t[0]) * (v[0] + v[1]) / 2.0).sum::<f64>() / 3600.0
    };
    assert!((last("T_SUPPLY") - 50.0).abs() < 0.5 && (20.5..21.5).contains(&last("T_ROOM")), "supply {} degC, room {} degC", last("T_SUPPLY"), last("T_ROOM"));
    let (chp, hp, house) = (kwh("Q_CHP"), kwh("Q_HP"), kwh("house.Q"));
    assert!(chp > 200.0 && hp > 50.0 && (chp + hp - house).abs() < 15.0, "CHP unit {chp} kWh, heat pump {hp} kWh, the house {house} kWh");
}

/// The air-to-water heat pump AirSourceHeatPump (Media.R410A) at A2/W35 meets the nameplate it was laid out
/// after: 11.2 kW of heat at 3.05 kW (a COP of 3.67), the heating water at 35 degC, its superheat held at
/// 5 K by TDC101; what the condenser gives is what the evaporator takes plus the compressor's work. And
/// R410A's medium where CoolProp has it: 8.007 bar at 0 degC, 60.5 degC and 73.5 kg/m3 at 22 bar and 460 kJ/kg.
#[test]
fn the_air_source_heat_pump_meets_its_nameplate() {
    let (id, _, log) = simulate(&load(include_str!("../../../examples/AirSourceHeatPump.mo"))).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    for (name, value, within) in [("e103.Q", 11.2, 0.15), ("v102.P", 3.05, 0.05), ("COP", 3.67, 0.05), ("TI106_PV", 35.0, 0.3), ("TDI101_PV", 5.0, 0.1)] {
        assert!((last(name) - value).abs() < within, "{name} = {}, not {value}", last(name));
    }
    let (given, taken, work) = (last("e103.Q"), last("e101.Q"), last("v102.P"));
    assert!((given - taken - work).abs() < 0.03, "{given} kW given, {taken} kW taken, {work} kW of work");

    let src = "model X\n  Real p0 = Fabelica.Media.R410A.saturationPressure(273.15)/1e5;\n  Real T = Fabelica.Media.R410A.T_ph(22e5, 460e3) - 273.15;\n  Real d = Fabelica.Media.R410A.d_ph(22e5, 460e3);\n  annotation(experiment(StopTime = 1, Interval = 0.5));\nend X;\n";
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    assert!((last("p0") - 8.007).abs() < 0.04 && (last("T") - 60.5).abs() < 0.3 && (last("d") / 73.5 - 1.0).abs() < 0.01, "{} bar, {} degC, {} kg/m3", last("p0"), last("T"), last("d"));
}

/// A net of R134a between a FlowBoundary and a PressureBoundary (Modelica.Fluid's sources ask the medium for its
/// BaseProperties): superheated vapour of 420 kJ/kg through a valve to 3 bar, its temperature
/// before the valve the reference equation's; its liquid in a pipe; and the oil's heat in a plate heat exchanger is
/// its mass flow times its 2200 J/(kg.K) times what it warms by.
#[test]
fn a_refrigerant_net_ends_in_boundaries_and_the_thermal_oil_has_its_heat_capacity() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let r = "redeclare package Medium = Fabelica.Media.R134a";
    let src = format!("model X\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary src({r}, Enthalpy = 420) {pl};\n  Fabelica.Process.Valves.ControlValve v({r}, Kvs = 1) {pl};\n  Fabelica.Process.Net.PressureBoundary snk({r}, Pressure = 3) {pl};\n  Fabelica.Interfaces.RealInput F(start = 0.03) {pl};\n  Fabelica.Interfaces.RealInput Y(start = 50) {pl};\n  Real T = src.node.medium.T - 273.15;\nequation\n  connect(F, src.MassFlow);\n  connect(Y, v.Position);\n  connect(src.A, v.A);\n  connect(v.B, snk.A);\n  annotation(experiment(StopTime = 5, Interval = 0.5));\nend X;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    // (CoolProp: 29.1 degC at 5.04 bar and 420 kJ/kg)
    assert!((last("v.A.m_flow") - 0.03).abs() < 1e-9 && (last("T") - 29.1).abs() < 0.5, "{} kg/s at {} degC", last("v.A.m_flow"), last("T"));

    // (in a pipe, which asks for its viscosity: liquid of 240 kJ/kg through 10 m of 10 mm; the
    // reference correlation has 0.187 mPa.s there, and Colebrook some 0.02 bar at Re 20000)
    let src = format!("model X\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary src({r}, Enthalpy = 240) {pl};\n  Fabelica.Process.Fittings.Pipe pipe({r}, Length = 10, Diameter = 10) {pl};\n  Fabelica.Process.Net.PressureBoundary snk({r}, Pressure = 11) {pl};\n  Fabelica.Interfaces.RealInput F(start = 0.03) {pl};\n  Real drop = (src.A.p - snk.A.p)/1e5;\n  Real eta = pipe.pipe.flowModel.mus[1];\nequation\n  connect(F, src.MassFlow);\n  connect(src.A, pipe.A);\n  connect(pipe.B, snk.A);\n  annotation(experiment(StopTime = 5, Interval = 0.5));\nend X;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    assert!((last("eta") / 1.874e-4 - 1.0).abs() < 0.02 && (0.015..0.03).contains(&last("drop")), "{} Pa.s, {} bar", last("eta"), last("drop"));

    let oil = "redeclare package Medium = Fabelica.Media.ThermalOil";
    let src = format!("model X\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary cold({oil}, Enthalpy = 44) {pl};\n  Fabelica.Process.Net.FlowBoundary hot(Enthalpy = 334.72) {pl};\n  Fabelica.Process.HeatExchangers.PlateHeatExchanger hx(redeclare package Medium_1 = Fabelica.Media.ThermalOil, Area = 4, K = 600) {pl};\n  Fabelica.Process.Net.PressureBoundary out1({oil}) {pl};\n  Fabelica.Process.Net.PressureBoundary out2 {pl};\n  Fabelica.Interfaces.RealInput F(start = 1) {pl};\nequation\n  connect(F, cold.MassFlow);\n  connect(F, hot.MassFlow);\n  connect(cold.A, hx.P1);\n  connect(hx.P2, out1.A);\n  connect(hot.A, hx.S1);\n  connect(hx.S2, out2.A);\n  annotation(experiment(StopTime = 300, Interval = 0.5));\nend X;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    let (t_in, t_out, q) = (last("hx.TP[1]"), last("hx.TP[21]"), last("hx.Q"));
    assert!((t_in - 20.0).abs() < 1e-6 && t_out > 30.0 && (q - 2.2 * (t_out - t_in)).abs() < 0.05, "oil from {t_in} to {t_out} degC with {q} kW");
}

/// A plate heat exchanger whose product side stands, hot water before its inlet: none of it comes
/// in, so its cells stay at the service side's 20 degC and no heat passes (a cell's mean
/// temperature once counted what stood before it: -37, 74, -31 … degC along the plate). And a
/// refrigerant compressor before a lower pressure passes its gas on without work: no turbine.
#[test]
fn a_standing_side_exchanges_no_heat_and_a_compressor_gives_no_work_back() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model X\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary hot(Enthalpy = 334.72) {pl};\n  Fabelica.Process.Net.FlowBoundary cold(Enthalpy = 83.68) {pl};\n  Fabelica.Process.HeatExchangers.PlateHeatExchanger hx {pl};\n  Fabelica.Process.Net.PressureBoundary out1 {pl};\n  Fabelica.Process.Net.PressureBoundary out2 {pl};\n  Fabelica.Interfaces.RealInput F1(start = 0) {pl};\n  Fabelica.Interfaces.RealInput F2(start = 1) {pl};\nequation\n  connect(F1, hot.MassFlow);\n  connect(F2, cold.MassFlow);\n  connect(hot.A, hx.P1);\n  connect(hx.P2, out1.A);\n  connect(cold.A, hx.S1);\n  connect(hx.S2, out2.A);\n  annotation(experiment(StopTime = 300, Interval = 0.5));\nend X;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    for k in 2..=21 {
        assert!((last(&format!("hx.TP[{k}]")) - 20.0).abs() < 0.01, "hx.TP[{k}] = {} degC", last(&format!("hx.TP[{k}]")));
    }
    assert!(last("hx.Q").abs() < 0.01, "{} kW", last("hx.Q"));

    // (and at a low flow, its heat capacity flow below a cell's conductance: 0.02 kg/s of 80 degC
    // against 20 degC cools along the plate to 20 degC, never below; with the plain mean of what
    // flows in and out its first cell was at 8 degC)
    let (id, _, log) = simulate(&load(&src.replace("F1(start = 0)", "F1(start = 0.02)").replace("StopTime = 300", "StopTime = 3000"))).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    let tp: Vec<f64> = (1..=21).map(|k| last(&format!("hx.TP[{k}]"))).collect();
    assert!(tp.windows(2).all(|w| w[1] <= w[0] + 1e-6) && tp[20] > 20.0 - 1e-6 && tp[20] < 20.5 && (tp[0] - 80.0).abs() < 1e-6, "{tp:?}");
    // (in parallel flow, both sides at 0.03 kg/s: they near each other and never cross)
    let both = src.replace("F1(start = 0)", "F1(start = 0.03)").replace("F2(start = 1)", "F2(start = 0.03)").replace("PlateHeatExchanger hx ", "PlateHeatExchanger hx(Arrangement = Fabelica.Process.HeatExchangers.FlowArrangement.ParallelFlow) ").replace("StopTime = 300", "StopTime = 3000"); // (each side's 10 l flushed nine times)
    let (id, _, log) = simulate(&load(&both)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    let (tp, ts): (Vec<f64>, Vec<f64>) = (1..=21).map(|k| (last(&format!("hx.TP[{k}]")), last(&format!("hx.TS[{k}]")))).unzip();
    // (to a millikelvin: the solver's tolerance shows along the plate as some 0.05 mK, which does not grow)
    assert!(tp.windows(2).all(|w| w[1] <= w[0] + 1e-3) && ts.windows(2).all(|w| w[1] >= w[0] - 1e-3) && tp.iter().zip(&ts).all(|(p, s)| p >= &(s - 1e-3)) && (tp[20] - 50.0).abs() < 1e-3, "{tp:?} {ts:?}");

    let r = "redeclare package Medium = Fabelica.Media.R134a";
    let src = format!("model X\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.PressureBoundary a({r}, Pressure = 5, Temperature = 40) {pl};\n  Fabelica.Process.Refrigeration.Compressor v({r}) {pl};\n  Fabelica.Process.Net.PressureBoundary b({r}, Pressure = 3, Temperature = 40) {pl};\n  Fabelica.Interfaces.RealInput S(start = 100) {pl};\nequation\n  connect(S, v.Speed);\n  connect(a.A, v.A);\n  connect(v.B, b.A);\n  annotation(experiment(StopTime = 5, Interval = 0.5));\nend X;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let last = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e} {log:?}")).1.last().unwrap();
    assert!(last("v.m_flow") > 0.01 && last("v.P").abs() < 1e-9 && (last("v.h_out") - last("v.h_in")).abs() < 1e-9, "{} kg/s, {} kW", last("v.m_flow"), last("v.P"));
}

/// An evaporator in a net of water: said before it runs (rumoca would miss the medium's saturation
/// functions); in a net of R134a it is fine. And a symbol names its enumeration parameters.
#[test]
fn a_refrigeration_part_needs_a_two_phase_medium() {
    let lib = MoLib::for_dir(None, &[]);
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = |medium: &str| format!("model X\n  Fabelica.Process.Net.PressureBoundary a(redeclare package Medium = {medium}) {pl};\n  Fabelica.Process.Refrigeration.Compressor v(redeclare package Medium = {medium}) {pl};\n  Fabelica.Process.Net.PressureBoundary b(redeclare package Medium = {medium}) {pl};\nequation\n  connect(a.A, v.A);\n  connect(v.B, b.A);\nend X;\n");
    let found = lint(&load(&src("Modelica.Media.Water.ConstantPropertyLiquidWater")), &lib, "");
    assert!(found.iter().any(|f| f.error && f.inst == "v" && f.message.contains("boils and condenses")), "{found:?}");
    assert!(!found.iter().any(|f| f.inst == "a" || f.inst == "b"), "{found:?}");
    assert!(!lint(&load(&src("Fabelica.Media.R134a")), &lib, "").iter().any(|f| f.error), "{:?}", lint(&load(&src("Fabelica.Media.R134a")), &lib, ""));
    let pid = lib.symbol_in("", "Modelica.Blocks.Continuous.LimPID").unwrap();
    assert!(pid.enums.contains(&"controllerType".to_string()) && !pid.enums.contains(&"k".to_string()), "{:?}", pid.enums);
    // (its Integers: dragged in whole steps, its Reals not, a whole number written or not)
    let spring = lib.symbol_in("", "Modelica.Mechanics.MultiBody.Forces.Spring").unwrap();
    assert!(spring.ints.contains(&"numberOfWindings".to_string()) && !spring.ints.contains(&"c".to_string()), "{:?}", spring.ints);
}

/// Two classes of one name: each its own preview. Pumps.Compressor has Fabelica.Previews.Compressor,
/// Refrigeration.Compressor, which that preview does not show, has none.
#[test]
fn a_preview_shows_the_class_it_holds_not_another_of_its_name() {
    let lib = MoLib::for_dir(None, &[]);
    assert!(lib.preview_spec("Fabelica.Process.Pumps.Compressor").is_some_and(|p| p.model.contains("Fabelica.Previews.Compressor")));
    assert!(lib.preview_spec("Fabelica.Process.Refrigeration.Compressor").is_none());
    assert!(lib.preview_spec("Fabelica.Process.Valves.ControlValve").is_some());
}

/// TankWithPlc with its inlet closed: the pump draws the tank down to empty, and no further; the run
/// goes on (a PLC's dry-run test). Its last step ends at StopTime, though Interval does not divide it.
#[test]
fn a_tank_runs_dry() {
    // (the heater off: 20 kW on the last 50 kg of water heat it past 130 °C in 15 minutes, where
    // Modelica.Media's constant-property water ends, and says so)
    let src = TANK.replace("V101_Y(start = 100", "V101_Y(start = 0").replace("H101_Q(start = 20", "H101_Q(start = 0").replace("StopTime = 600, Interval = 0.1", "StopTime = 1000, Interval = 0.3");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let (t, level) = trace("tank.level", id, None).unwrap().unwrap();
    let temp = trace("tank.T", id, None).unwrap().unwrap().1;
    assert_eq!(*t.last().unwrap(), 1000.0);
    // (empty: below its 0.5 % of 2 m that stays, HeelPercent; 1 cm)
    assert!(level.iter().all(|l| *l > 0.0) && *level.last().unwrap() < 0.03 && temp.iter().all(|x| x.is_finite()), "{:?} {:?}", level.last(), temp.last());
}

/// A tank's port above its level lets nothing out: TankWithPlc's outlet moved up to
/// 0.8 m, the level at 0.5 m, the feed closed, the pump on: the level stays; then fed, it
/// rises past the outlet, and the pump draws it back down to it.
#[test]
fn a_port_above_the_level_lets_nothing_out() {
    let src = TANK.replace("PortHeights = {1.5, 0}", "PortHeights = {1.5, 0.8}").replace("V101_Y(start = 100", "V101_Y(start = 0").replace("H101_Q(start = 20", "H101_Q(start = 0").replace("StopTime = 600, Interval = 0.1", "StopTime = 200, Interval = 0.5");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let (t, level) = trace("tank.level", id, None).unwrap().unwrap();
    assert_eq!(*t.last().unwrap(), 200.0);
    assert!(level.iter().all(|l| (l - 0.5).abs() < 1e-3), "{:?}", level.last());
    // (fed: up past 0.8 m; the outlet takes from there)
    let fed = TANK.replace("PortHeights = {1.5, 0}", "PortHeights = {1.5, 0.8}").replace("H101_Q(start = 20", "H101_Q(start = 0").replace("V102_Y(start = 50", "V102_Y(start = 100").replace("StopTime = 600, Interval = 0.1", "StopTime = 600, Interval = 0.5");
    let (id, _, _) = simulate(&load(&fed)).unwrap_or_else(|e| panic!("{e}"));
    let level = trace("tank.level", id, None).unwrap().unwrap().1;
    assert!(level.iter().any(|l| *l > 0.81) && *level.last().unwrap() > 0.78, "{:?}", level.iter().cloned().fold(0.0, f64::max));
}

/// A tank filled while a line from a port above its level ends at a shut valve, behind which a
/// second tank's feed is above its level too (two tanks in a row, the first's line to the second
/// at 0.6 m): the first fills past that port, the second stays as it is, the run goes to its end.
/// (Both ports let nothing through, the line between had no pressure, and the run stood still.)
#[test]
fn a_tank_fills_with_a_shut_line_above_its_level() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let tank = |n: &str, ports: &str, heights: &str| format!("  Fabelica.Process.Vessels.StorageTank {n}(Volume = 0.05, ShellLength = 1, NumberOfPorts = {ports}, PortHeights = {heights}, LevelStart = 1) {pl};\n");
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.PressureBoundary source(Pressure = 1.3) {pl};\n  Fabelica.Process.Valves.Valve feed(Kvs = 2) {pl};\n  Fabelica.Automation.Drives.ValveDrive feed_ACT(Open = true) {pl};\n{}  Fabelica.Process.Valves.Valve line(Kvs = 8) {pl};\n  Fabelica.Automation.Drives.ValveDrive line_ACT(Open = false) {pl};\n{}equation\n  connect(source.A, feed.A);\n  connect(feed.B, a.N[1]);\n  connect(feed_ACT.Y, feed.Position);\n  connect(a.N[2], line.A);\n  connect(line.B, b.N[1]);\n  connect(line_ACT.Y, line.Position);\n  annotation(experiment(StopTime = 120, Interval = 0.2));\nend M;\n", tank("a", "2", "{0.95, 0.6}"), tank("b", "1", "{0.95}"));
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let (t, a) = trace("a.level", id, None).unwrap().unwrap();
    let b = trace("b.level", id, None).unwrap().unwrap().1;
    assert_eq!(*t.last().unwrap(), 120.0);
    assert!(*a.last().unwrap() > 0.65 && (b.last().unwrap() - 0.01).abs() < 1e-4, "{:?} {:?}", a.last(), b.last());
}

/// A plant: a PressureBoundary at 3 bar through a valve, opened by its drive, into a
/// tank; a pump, run by its drive, from the tank to a PressureBoundary at the ambient 1 bar, the tank's.
#[test]
fn a_source_as_placed_fills_a_tank() {
    let pl = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.PressureBoundary source(Pressure = 3) {pl};\n  Fabelica.Process.Valves.Valve valve {pl};\n  Fabelica.Automation.Drives.ValveDrive valve_ACT(Open = true) {pl};\n  Fabelica.Process.Vessels.StorageTank tank(NumberOfPorts = 2, LevelStart = 50) {pl};\n  Fabelica.Process.Pumps.Pump pump {pl};\n  Fabelica.Automation.Drives.PumpDrive pump_ACT(Run = true) {pl};\n  Fabelica.Process.Net.PressureBoundary sink {pl};\nequation\n  connect(source.A, valve.A);\n  connect(valve.B, tank.N[2]);\n  connect(valve_ACT.Y, valve.Position);\n  connect(tank.N[1], pump.A);\n  connect(pump.B, sink.A);\n  connect(pump_ACT.Y, pump.Speed);\n  annotation(experiment(StopTime = 60, Interval = 0.5));\nend M;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    let at = |n: &str| *trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}")).1.last().unwrap();
    assert!(at("valve.m_flow") > 1.0 && at("pump.m_flow") > 1.0 && at("valve.Position") > 99.0, "{} {} {log:?}", at("valve.m_flow"), at("pump.m_flow"));
}

/// The tutorial's tank, TankWithPlc, operated by hand: its outlet valve opened to 90 % at 40 s,
/// its feed valve throttled to 50 % at 100 s. The pump on its curve, 3 bar less 0.04 bar per
/// (kg/s)^2, with the tank's 0.5 m (0.049 bar), against V102 at 90 % (Kv 18: 100*(3600/18)^2/995.6
/// Pa = 0.0402 bar per (kg/s)^2): m^2 = 3.049/0.0802, 6.17 kg/s. The feed valve wide open (Kv 20
/// at 2 bar: 20/3600*sqrt(995.6*2e5/100)) lets in 7.84 kg/s, more: the level still rises, by
/// (7.84 - 6.17)/995.6 m2 = 1.7 mm a second; at 50 % 3.92 kg/s, less: it falls by 2.25 mm a second.
#[test]
fn the_tutorials_tank_falls_once_its_feed_is_throttled() {
    let src = TANK.replace("Fabelica.Interfaces.RealInput V102_Y(start = 50, min = 0, max = 100)", "Fabelica.Interfaces.RealOutput V102_Y = if time < 40 then 50 else 90")
        .replace("Fabelica.Interfaces.RealInput V101_Y(start = 100, min = 0, max = 100)", "Fabelica.Interfaces.RealOutput V101_Y = if time < 100 then 100 else 50")
        .replace("StopTime = 600, Interval = 0.1", "StopTime = 200, Interval = 0.5");
    let at = run_at(&src);
    let rate = |a: f64, b: f64| (at("tank.level", b) - at("tank.level", a)) / (b - a) * 1000.0;
    let (rising, falling) = (rate(60.0, 100.0), rate(120.0, 200.0));
    assert!((rising - 1.7).abs() < 0.1 && (falling + 2.25).abs() < 0.1, "{rising} mm/s with V102 at 90 %, {falling} mm/s with V101 at 50 % as well");
}

/// ProductCooler, its two sides ideally mixed: Q = (80 - 15)/(1/UA + 1/Cp + 1/Cw), UA = 2
/// kW/(m2.K)*20 m2 = 40 kW/K. The product through the half open hand valve (Kv 5 at 2 bar), 1.96
/// kg/s: Cp = 8.19 kW/K; the cooling water from A to B through TV201 at 50 %, as much: Q = 65/(0.025
/// + 0.122 + 0.122) = 241 kW, the product out at 80 - 241/8.19 = 50.5 degC. At 100 % (3.90 kg/s,
/// 16.3 kW/K) 312 kW, 41.9 degC; at 10 % (0.39 kg/s, 1.64 kW/K) 86 kW, 69.5 degC: the valve sets
/// the temperature.
#[test]
fn the_product_cooler_cools_as_its_valve_says() {
    for (y, by_hand) in [(50, 50.5), (100, 41.9), (10, 69.5)] {
        let at = run_at(&EXAMPLES[1].1.replace("TV201_Y(start = 50", &format!("TV201_Y(start = {y}")));
        let (t, product, water) = (at("TI201_PV", 600.0), at("FI201_PV", 600.0), at("tv201.m_flow", 600.0));
        let (cp, cw) = (4.184 * product, 4.184 * water);
        let q = 65.0 / (1.0 / 40.0 + 1.0 / cp + 1.0 / cw);
        assert!(water > 0.0 && (product - 1.96).abs() < 0.01 && (t - (80.0 - q / cp)).abs() < 0.05 && (t - by_hand).abs() < 0.1 && (at("hx201.Q", 600.0) + q).abs() < 0.5, "TV201 at {y} %: {water} kg/s of water from A to B, the product's {product} kg/s out at {t} degC (by hand {by_hand})");
    }
}

/// TankTransfer, a batch: T301 (2 m2) full at 1.8 m, its feed closed, the pump transferring it into
/// T302 (3 m2). The pump, 3 bar less 0.0625 bar per (kg/s)^2, with T301's head (0.098 bar a m),
/// through the open check valve (Kvs 30: 0.0145 bar per (kg/s)^2) into T302's inlet above its
/// level: m^2 = (3 + 0.098*h)/0.077, 6.42 kg/s at 1.8 m, 6.26 at 0.2 m. LSH301 goes off as the
/// level passes 1.7 m, 0.1 m*2 m2*995.6 kg/m3 = 199 kg at 6.42 kg/s: after 31 s; LSL301 comes on
/// at 0.2 m, 3186 kg further at 6.36 kg/s on average: after 502 s. T301 then runs empty, to its
/// heel (0.01 m), and T302 ends at 0.2 + 1.79*2/3 = 1.393 m, not spilling. The pump stopped,
/// nothing moves: the check valve (0.3 bar) holds T301's head (0.18 bar). Refilled from 0.1 m, the
/// pump stopped: the feed (Kv 15 at 2 bar: 5.88 kg/s, 2.95 mm a second, its valve open within 10
/// s, 5 s lost) takes LSL301 off at 0.2 m after 34 + 5 s and puts LSH301 on at 1.7 m after 542 + 5
/// s, while T302 stays.
#[test]
fn tank_transfer_switches_at_its_levels() {
    let run = |text: &str| {
        let (id, _, log) = simulate(&load(text)).unwrap_or_else(|e| panic!("{e}"));
        assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
        move |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}"))
    };
    // (each switch shows what its level says, but at the very instant it switches; and when it
    // first shows v)
    let says = |s: &[f64], l: &[f64], at: f64, above: bool| s.iter().zip(l).all(|(s, l)| (l - at).abs() < 1e-4 || (*s == 1.0) == ((*l > at) == above));
    let when = |(t, s): &(Vec<f64>, Vec<f64>), v: f64| t[s.iter().position(|x| *x == v).unwrap_or_else(|| panic!("never {v}"))];
    let tr = run(EXAMPLES[2].1);
    let (l1, l2, high, low) = (tr("LI301_PV").1, tr("LI302_PV").1, tr("LSH301"), tr("LSL301"));
    assert!(says(&high.1, &l1, 1.7, true) && says(&low.1, &l1, 0.2, false) && high.1[0] == 1.0 && low.1[0] == 0.0, "TankTransfer: its switches at 1.7 and 0.2 m");
    let (off, on) = (when(&high, 0.0), when(&low, 1.0));
    assert!((off - 31.0).abs() < 1.5 && (on - 502.0).abs() < 3.0, "TankTransfer: LSH301 off at {off} s, LSL301 on at {on} s");
    assert!(l2.iter().all(|l| *l < 1.9) && tr("t302.overflow").1.iter().all(|m| m.abs() < 1e-6) && (l2.last().unwrap() - 1.393).abs() < 0.005 && *l1.last().unwrap() < 0.011, "TankTransfer: T302 at {:?}", l2.last());
    let tr = run(&EXAMPLES[2].1.replace("P301_ON(start = true", "P301_ON(start = false"));
    assert!(tr("LI301_PV").1.iter().all(|l| (l - 1.8).abs() < 1e-3) && tr("LI302_PV").1.iter().all(|l| (l - 0.2).abs() < 1e-6) && tr("cv301.m_flow").1.iter().all(|m| m.abs() < 1e-6), "TankTransfer, its pump stopped");
    let tr = run(&EXAMPLES[2].1.replace("P301_ON(start = true", "P301_ON(start = false").replace("XV301_OPEN(start = false", "XV301_OPEN(start = true").replace("LevelStart = 90", "LevelStart = 5"));
    let (l1, high, low) = (tr("LI301_PV").1, tr("LSH301"), tr("LSL301"));
    let (off, on) = (when(&low, 0.0), when(&high, 1.0));
    assert!(says(&high.1, &l1, 1.7, true) && says(&low.1, &l1, 0.2, false) && (off - 39.0).abs() < 1.5 && (on - 547.0).abs() < 3.0, "TankTransfer refilled: LSL301 off at {off} s, LSH301 on at {on} s");
    assert!(tr("LI302_PV").1.iter().all(|l| (l - 0.2).abs() < 1e-6) && tr("cv301.m_flow").1.iter().all(|m| m.abs() < 1e-6) && tr("t301.overflow").1.iter().all(|m| m.abs() < 1e-6), "TankTransfer refilled: T302 stays");
}

/// PressureReducingStation's safety valve opens once its control valve is opened wide, and not before.
#[test]
fn the_examples_run() {
    let run = |text: &str| {
        let (id, _, log) = simulate(&load(text)).unwrap_or_else(|e| panic!("{e}"));
        assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
        move |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}")).1
    };
    let last = |v: Vec<f64>| *v.last().unwrap();
    let p = run(EXAMPLES[3].1);
    assert!(last(p("PI501_PV")) < 6.0 && last(p("PSH501")) == 0.0 && last(p("psv501.Position")) < 1.0, "PressureReducingStation at 30 %: {} bar", last(p("PI501_PV")));
    let p = run(&EXAMPLES[3].1.replace("PCV501_Y(start = 30", "PCV501_Y(start = 100"));
    assert!(last(p("PSH501")) == 1.0 && last(p("psv501.Position")) > 99.0 && last(p("psv501.m_flow")) > 0.1, "PressureReducingStation at 100 %: {} bar, its safety valve at {} %", last(p("PI501_PV")), last(p("psv501.Position")));
}

/// SteamBoiler in balance: the burner's 2425 kW evaporate feed water at 120 degC (505 kJ/kg at 20
/// bar) into steam at 10 bar (2777 kJ/kg): 2425/2272 = 1.067 kg/s. The steam valve at 80 % (Kv 24)
/// passes 24/3600*sqrt(5.145*5e5/100) = 1.069 kg/s of steam at 10 bar (5.145 kg/m3) to the 5 bar
/// header, the feed valve at 25 % (Kv 1.25) lets in 1.25/3600*sqrt(943.5*1e6/100) = 1.067 kg/s:
/// the pressure holds at 10 bar, the level at 1 m (but for the first seconds, while the
/// positioners open the valves: 10.09 bar). Upset, 3000 kW make 3000/2272 = 1.32 kg/s of steam,
/// which the steam valve passes only at some 11.6 bar (5.93 kg/m3: 24/3600*sqrt(5.93*6.6e5/100)),
/// where the feed valve lets in only 1.067*sqrt(8.4/10) = 0.98 kg/s: the pressure rises, the level
/// falls.
#[test]
fn the_steam_boiler_holds_its_balance_and_can_be_upset() {
    let (id, _, log) = simulate(&load(EXAMPLES[4].1)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let tr = |n: &str| trace(n, id, None).unwrap().unwrap().1;
    let (p, l) = (tr("PI401_PV"), tr("LI401_PV"));
    let (feed, steam) = (*tr("fv401.m_flow").last().unwrap(), *tr("pv401.m_flow").last().unwrap());
    let range = |v: &[f64]| (v.iter().cloned().fold(f64::MAX, f64::min), v.iter().cloned().fold(f64::MIN, f64::max));
    assert!(p.iter().all(|p| (p - 10.0).abs() < 0.1) && (p.last().unwrap() - 10.0).abs() < 0.02 && l.iter().all(|l| (l - 1.0).abs() < 0.003), "SteamBoiler: {:?} bar, {:?} m", range(&p), range(&l));
    assert!((feed - 1.067).abs() < 0.005 && (steam - 1.067).abs() < 0.005 && (steam * 2272.0 - 2425.0).abs() < 15.0, "SteamBoiler: {feed} kg/s in, {steam} kg/s out");
    let at = run_at(&EXAMPLES[4].1.replace("B401_Q(start = 2425", "B401_Q(start = 3000"));
    let (p, l, steam, feed) = (at("PI401_PV", 600.0), at("LI401_PV", 600.0), at("pv401.m_flow", 600.0), at("fv401.m_flow", 600.0));
    assert!(p > 11.5 && l < 0.98 && (steam - 1.32).abs() < 0.02 && (feed - 0.98).abs() < 0.02, "SteamBoiler at 3000 kW: {p} bar, {l} m, {steam} kg/s out, {feed} kg/s in");
}

/// A table's point written twice is a step: its value before it, its next value from it on, and
/// beyond it, extended as a line, the end's value (the segment has no width to extend). Points
/// that fall are refused by name. A dead time of 0 passes its input on.
#[test]
fn a_table_steps_at_a_doubled_point_and_a_dead_time_of_zero_passes() {
    let t = |n: &str, u: f64| format!("  {CTL}.LookupTable1D {n}(X = {{0, 50, 50}}, Table = {{0, 0, 100}}, Extrapolation = {CTL}.TableExtrapolation.Linear, U = {u});\n");
    let src = format!("model M\n{}{}{}{}  {CTL}.DeadTime d(T = 0, U = time);\n  annotation(experiment(StopTime = 5, Interval = 0.5));\nend M;\n", t("a", 25.0), t("b", 49.9), t("c", 50.0), t("e", 60.0));
    let at = run_at(&src);
    for (n, v) in [("a.Y", 0.0), ("b.Y", 0.0), ("c.Y", 100.0), ("e.Y", 100.0)] {
        assert!((at(n, 1.0) - v).abs() < 1e-9, "{n}: {} (by hand {v})", at(n, 1.0));
    }
    assert!((at("d.Y", 3.0) - 3.0).abs() < 1e-3, "{}", at("d.Y", 3.0));
    let falling = format!("model M\n  {CTL}.LookupTable1D f(X = {{100, 50, 0}}, Table = {{0, 50, 100}}, U = 20);\n  annotation(experiment(StopTime = 1, Interval = 0.5));\nend M;\n");
    let said = match simulate(&load(&falling)) { Err(e) => e, Ok((_, _, log)) => log.join("\n") };
    assert!(said.contains("must rise"), "{said}");
}

const LOG: &str = "Fabelica.Automation.Logic";

/// The interlock blocks, each against what it must do. U runs from 0 up to 100 (at 100 s) and
/// back down: the limit switch at 80 and 20 with a hysteresis of 5 is Above from 80 s until U
/// is below 75 again (125 s), Below until U is above 25 (25 s) and again from 180 s, below 20;
/// without its upper limit never Above; at 77 from the start, within its band, neither. The
/// latch, Set from 10 to 30 s, Reset from 20 to 40 s: set at 10 s; both at once from 20 s,
/// Reset wins (0), or with Set's priority Set, until Set is gone at 30 s; started 1
/// (InitialState), it stays until its Reset at 50 s. The on delay (5 s): a pulse of 2 s from 10
/// s passes nothing (4 s left at 11 s), U from 20 to 30 s passes from 25 s (3 s left at 22 s),
/// U from 40 s from 45 s. The off delay (5 s): 1 from 10 s, through the gap from 20 to 22 s (4 s
/// left at 21 s), until 5 s after U's fall at 30 s (3 s left at 32 s). The voter's channels count
/// up in binary every 10 s (U1 the lowest bit): its truth table and its discrepancy (all but
/// none and all three). The edge detector: pulses of 2 s from 10 and 30 s; a U of 1 from the
/// start counts as a rise there, as in a PLC's first cycle.
#[test]
fn the_logic_blocks_do_what_they_say() {
    let src = format!("model M\n  Real u = if time < 100 then time else 200 - time;\n{}  annotation(experiment(StopTime = 200, Interval = 0.1));\nend M;\n", [
        "LimitSwitch ls(U = u, UpperLimit = 80, LowerLimit = 20, Hysteresis = 5)", "LimitSwitch lo(U = u, UpperLimit = 80, LowerLimit = 20, Hysteresis = 5, UseUpperLimit = false)",
        "LimitSwitch band(U = 77, UpperLimit = 80, LowerLimit = 20, Hysteresis = 5)",
        "Latch rp(Set = time > 10 and time < 30, Reset = time > 20 and time < 40)", "Latch sp(Set = time > 10 and time < 30, Reset = time > 20 and time < 40, ResetPriority = false)",
        "Latch init(Set = false, Reset = time > 50, InitialState = true)",
        "OnDelay on(U = time > 10 and time < 12 or time > 20 and time < 30 or time > 40, T = 5)", "OffDelay off(U = time > 10 and time < 20 or time > 22 and time < 30, T = 5)",
        "Voter2oo3 v(U1 = mod(floor(time/10), 2) >= 1, U2 = mod(floor(time/20), 2) >= 1, U3 = mod(floor(time/40), 2) >= 1)",
        "EdgeDetector ed(U = time > 10 and time < 30, Width = 2)", "EdgeDetector ed0(U = time < 30)",
    ].iter().map(|c| format!("  {LOG}.{c};\n")).collect::<String>());
    let at = run_at(&src);
    let is = |n: &str, ts: &[f64], v: f64| for t in ts { assert_eq!(at(n, *t), v, "{n} at {t} s") };
    is("ls.Above", &[0.0, 79.9, 125.1, 199.0], 0.0);
    is("ls.Above", &[80.1, 100.0, 124.9], 1.0);
    is("ls.Below", &[0.0, 24.9, 180.1], 1.0);
    is("ls.Below", &[25.1, 100.0, 179.9], 0.0);
    is("lo.Above", &[90.0, 100.0], 0.0);
    is("lo.Below", &[24.9, 180.1], 1.0);
    is("band.Above", &[0.0, 100.0], 0.0);
    is("band.Below", &[0.0, 100.0], 0.0);
    is("rp.Q", &[9.9, 21.0, 35.0, 45.0], 0.0);
    is("rp.Q", &[11.0, 19.9], 1.0);
    is("sp.Q", &[11.0, 21.0, 29.9], 1.0);
    is("sp.Q", &[30.1, 45.0], 0.0);
    is("init.Q", &[0.0, 49.9], 1.0);
    is("init.Q", &[50.1], 0.0);
    is("on.Y", &[11.0, 13.0, 24.9, 30.1, 44.9], 0.0);
    is("on.Y", &[25.1, 29.9, 45.1, 100.0], 1.0);
    is("off.Y", &[0.0, 9.9, 35.1, 50.0], 0.0);
    is("off.Y", &[10.1, 21.0, 34.9], 1.0);
    for (n, t, v) in [("on.Remaining", 11.0, 4.0), ("on.Remaining", 22.0, 3.0), ("on.Remaining", 27.0, 0.0), ("off.Remaining", 21.0, 4.0), ("off.Remaining", 32.0, 3.0), ("off.Remaining", 15.0, 0.0)] {
        assert!((at(n, t) - v).abs() < 1e-6, "{n} at {t} s: {} (by hand {v})", at(n, t));
    }
    for (k, (y, d)) in [(0.0, 0.0), (0.0, 1.0), (0.0, 1.0), (1.0, 1.0), (0.0, 1.0), (1.0, 1.0), (1.0, 1.0), (1.0, 0.0)].into_iter().enumerate() {
        let t = 5.0 + 10.0 * k as f64;
        assert_eq!((at("v.Y", t), at("v.Discrepancy", t)), (y, d), "the voter at {k:03b} ({t} s)");
    }
    is("ed.Rising", &[9.9, 12.1, 30.5], 0.0);
    is("ed.Rising", &[10.1, 11.9], 1.0);
    is("ed.Falling", &[29.9, 32.1], 0.0);
    is("ed.Falling", &[30.1, 31.9], 1.0);
    is("ed0.Rising", &[0.0, 0.9], 1.0);
    is("ed0.Rising", &[1.1, 30.5], 0.0);
    is("ed0.Falling", &[30.5], 1.0);
}

/// The step chain. Four steps, started at 10 s, on at 20 s; the third step's transition holds
/// from 25 s, so as it is entered at 30 s it is passed in the same instant: the chain goes on
/// at once, the third step never shows, Step is 4 from 30 s. Its last transition at 40 s: done,
/// back at 0. A second chain of three is reset in its second step at 35 s and stays idle while
/// Reset holds, a start then is not taken; started again at 60 s it waits in step 1 until its
/// transition holds again at 70 s, and runs through to the end at 90 s. The third step of the
/// first, passed at once, is 1 within that instant's event iteration alone: an edge detector on
/// it gives a rise and a fall at 30 s (pulses of 1 s both), a latch on it is set.
#[test]
fn the_step_chain_runs_through_its_steps() {
    let src = format!("model M\n  {LOG}.StepChain c(N = 4, Start = time > 10 and time < 11, Reset = false, Transition = {{time > 20, time > 30, time > 25, time > 40}});\n  {LOG}.EdgeDetector e3(U = c.Active[3]);\n  {LOG}.Latch l3(Set = c.Active[3], Reset = false);\n  {LOG}.StepChain r(N = 3, Start = time > 10 and time < 11 or time > 35.5 and time < 36.5 or time > 60 and time < 61, Reset = time > 35 and time < 37, Transition = {{time > 20 and time < 50 or time > 70, time > 80, time > 90}});\n  annotation(experiment(StopTime = 100, Interval = 0.1));\nend M;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let all = |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}"));
    let at = |n: &str, t: f64| { let (x, y) = all(n); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    let steps = |n: &str, ts: &[f64]| ts.iter().map(|t| at(&format!("{n}.Step"), *t)).collect::<Vec<_>>();
    assert_eq!(steps("c", &[0.0, 9.9, 10.1, 19.9, 20.1, 29.9, 30.1, 39.9, 40.1]), [0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 4.0, 4.0, 0.0]);
    // (at no point the run recorded, its events' too)
    let (_, third) = all("c.Active[3]");
    assert!(third.len() > 1000 && third.iter().all(|v| *v == 0.0), "the third step shows");
    assert_eq!([at("e3.Rising", 29.9), at("e3.Rising", 30.1), at("e3.Falling", 30.1), at("e3.Rising", 31.1), at("e3.Falling", 31.1)], [0.0, 1.0, 1.0, 0.0, 0.0], "an edge detector on the passed step");
    assert_eq!([at("l3.Q", 29.9), at("l3.Q", 30.1), at("l3.Q", 99.0)], [0.0, 1.0, 1.0], "a latch on the passed step");
    assert_eq!([at("c.Active[1]", 15.0), at("c.Active[2]", 25.0), at("c.Active[4]", 35.0), at("c.Active[4]", 45.0)], [1.0, 1.0, 1.0, 0.0]);
    assert_eq!([at("c.Done", 39.9), at("c.Done", 40.1), at("c.Done", 99.0)], [0.0, 1.0, 1.0]);
    assert_eq!(steps("r", &[15.0, 25.0, 35.2, 36.0, 45.0, 59.9, 60.5, 69.9, 70.1, 80.1, 89.9, 90.1]), [1.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 3.0, 3.0, 0.0]);
    assert_eq!([at("r.Done", 45.0), at("r.Done", 89.9), at("r.Done", 90.1)], [0.0, 0.0, 1.0]);
}

/// A 1 at the start is a rise there, whether it comes from an expression (pre false) or from an
/// input of the diagram started at 1 (pre true): the edge detector pulses from 0 s to its width,
/// the step chain is in step 1 from the start and goes on at 5 s.
#[test]
fn a_one_at_the_start_is_a_rise() {
    let src = format!("model M\n  Fabelica.Interfaces.BooleanInput go(start = true) annotation(Placement(transformation(extent = {{{{-2, -2}}, {{2, 2}}}})));\n  {LOG}.EdgeDetector e(U = go);\n  {LOG}.EdgeDetector f(U = time < 30);\n  {LOG}.StepChain c(N = 2, Start = go, Reset = false, Transition = {{time > 5, time > 10}});\n  {LOG}.StepChain d(N = 2, Start = time < 1, Reset = false, Transition = {{time > 5, time > 10}});\n  annotation(experiment(StopTime = 40, Interval = 0.1));\nend M;\n");
    let at = run_at(&src);
    for n in ["e", "f"] {
        assert_eq!([at(&format!("{n}.Rising"), 0.0), at(&format!("{n}.Rising"), 0.9), at(&format!("{n}.Rising"), 1.1), at(&format!("{n}.Falling"), 0.0)], [1.0, 1.0, 0.0, 0.0], "{n}");
    }
    assert_eq!([at("f.Falling", 30.5), at("e.Falling", 30.5)], [1.0, 0.0]);
    for n in ["c", "d"] {
        assert_eq!([at(&format!("{n}.Step"), 0.0), at(&format!("{n}.Step"), 4.9), at(&format!("{n}.Step"), 5.1), at(&format!("{n}.Done"), 10.1)], [1.0, 1.0, 2.0, 1.0], "{n}");
    }
}

/// A limit switch without hysteresis is refused by name.
#[test]
fn a_limit_switch_needs_its_hysteresis() {
    let src = format!("model M\n  {LOG}.LimitSwitch s(U = time, Hysteresis = 0);\n  annotation(experiment(StopTime = 1, Interval = 0.5));\nend M;\n");
    let said = match simulate(&load(&src)) { Err(e) => e, Ok((_, _, log)) => log.join("\n") };
    assert!(said.contains("Hysteresis must be above 0"), "{said}");
}

/// The separator's outlet C carries what enters: in a net of the liquid mixture, 40 % A and 60
/// % B from the feed, half of it out at C into a tank of inert. The main stream, the half that
/// stays, takes 1 bar through Kv 10: 10/3600*sqrt(997.337*1e5/100) = 2.774 kg/s, so as much
/// goes into the tank of 1 m2 and fills it from 0.1 m by 2.774/997.337 m a second: 0.378 m at
/// 100 s, 0.278 m of it 40 % A, so 0.4*0.278/0.378 of A in the tank. What C would carry sums
/// to 1 and is never below 0, as the source checks it, also with nothing taken (RateA 0): of a
/// medium of a fixed composition (the mixture fixed at 40/60) its reference composition, of a
/// feed with A at -1e-12 (within the medium's own tolerance) A at 0.
#[test]
fn the_separator_passes_on_the_composition_it_takes() {
    let m = "redeclare package Medium = Fabelica.Media.LiquidMixture";
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.PressureBoundary feed({m}, Pressure = 2, X = {{0.4, 0.6, 0, 0, 0}});\n  Fabelica.Process.Separators.Separator s({m}, RateA = 50, RateB = 0);\n  Fabelica.Process.Net.PressureBoundary sink({m}, Pressure = 1);\n  Fabelica.Process.Vessels.StorageTank tank({m}, Volume = 1, ShellLength = 1, NumberOfPorts = 1, PortHeights = {{0}}, LevelStart = 10, Q = 0);\nequation\n  connect(feed.A, s.A);\n  connect(s.B, sink.A);\n  connect(s.C, tank.N[1]);\n  annotation(experiment(StopTime = 100, Interval = 1));\nend M;\n");
    let at = run_at(&src);
    let (c, a, b) = (at("s.m_flow_C", 100.0), at("s.C.Xi_outflow[1]", 100.0), at("s.C.Xi_outflow[2]", 100.0));
    assert!((c - 2.774).abs() < 0.001 && (at("s.m_flow", 100.0) - 2.0 * c).abs() < 1e-6 && (a - 0.4).abs() < 1e-9 && (b - 0.6).abs() < 1e-9, "{c} kg/s out at C: {a} A, {b} B");
    let level = 0.1 + 100.0 * 2.77408 / 997.337;
    assert!((at("tank.level", 100.0) - level).abs() < 1e-3 && (at("tank.X[1]", 100.0) - 0.4 * (level - 0.1) / level).abs() < 1e-3, "the tank: {} m, {} A", at("tank.level", 100.0), at("tank.X[1]", 100.0));
    let x = |at: &dyn Fn(&str, f64) -> f64| (1..=5).map(|k| at(&format!("s.X_C[{k}]"), 10.0)).collect::<Vec<_>>();
    let at = run_at(&src.replace("X = {0.4, 0.6, 0, 0, 0}", "X = {-1e-12, 0.6, 0.4 + 1e-12, 0, 0}").replace("RateA = 50", "RateA = 0"));
    let got = x(&at);
    assert!(got[0] == 0.0 && (got.iter().sum::<f64>() - 1.0).abs() < 1e-12 && at("s.m_flow_C", 10.0).abs() < 1e-9, "{got:?}");
    // (the library's mixture of a fixed composition: rumoca takes no modifier of a medium's
    // constants, so its text with them set; its states then of the reference composition)
    let a = FABELICA_LIB.find("    package LiquidMixture ").unwrap();
    let b = FABELICA_LIB.find("    end LiquidMixture;").unwrap() + "    end LiquidMixture;".len();
    let fixed = FABELICA_LIB[a..b].replace("package LiquidMixture ", "package Fixed ").replace("end LiquidMixture;", "end Fixed;").replace("fixedX = false", "fixedX = true").replace("reference_X = {0, 0, 0, 0, 1}", "reference_X = {0.4, 0.6, 0, 0, 0}")
        .replace("state := ThermodynamicState(p = p, T = T, X = X);", "state := if size(X, 1) == 0 then ThermodynamicState(p = p, T = T, X = reference_X) else ThermodynamicState(p = p, T = T, X = X);")
        .replace("state := ThermodynamicState(p = p, T = T0 + h/CpLiquid, X = X);", "state := if size(X, 1) == 0 then ThermodynamicState(p = p, T = T0 + h/CpLiquid, X = reference_X) else ThermodynamicState(p = p, T = T0 + h/CpLiquid, X = X);")
        .replace("state := ThermodynamicState(p = p, T = T0*exp(s/CpLiquid), X = X);", "state := if size(X, 1) == 0 then ThermodynamicState(p = p, T = T0*exp(s/CpLiquid), X = reference_X) else ThermodynamicState(p = p, T = T0*exp(s/CpLiquid), X = X);")
        .replace("state := ThermodynamicState(p = 1e5, T = T, X = X);", "state := if size(X, 1) == 0 then ThermodynamicState(p = 1e5, T = T, X = reference_X) else ThermodynamicState(p = 1e5, T = T, X = X);");
    assert_eq!(fixed.matches("size(X, 1) == 0").count(), 4);
    let f = "redeclare package Medium = Fixed";
    let src = format!("model M\n{fixed}\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.PressureBoundary feed({f}, Pressure = 2);\n  Fabelica.Process.Separators.Separator s({f}, RateA = 0, RateB = 0);\n  Fabelica.Process.Net.PressureBoundary sink({f}, Pressure = 1);\n  Fabelica.Process.Net.PressureBoundary c({f}, Pressure = 1);\nequation\n  connect(feed.A, s.A);\n  connect(s.B, sink.A);\n  connect(s.C, c.A);\n  annotation(experiment(StopTime = 10, Interval = 1));\nend M;\n");
    let at = run_at(&src);
    assert!(x(&at) == [0.4, 0.6, 0.0, 0.0, 0.0] && (at("s.m_flow", 10.0) - 2.77408).abs() < 1e-4 && at("s.m_flow_C", 10.0).abs() < 1e-9, "{:?}", x(&at));
}

/// TemperedWaterStation: at 50 % the three-way valve's two ways are equal (Kv 5
/// each), so hot (80 degC) and cold (15 degC) mix to 47.5 degC; the trim heater's 40 kW add
/// 40/(F*4.184) K. The flow: the valve's ways together Kv 10 and the hand valve's Kv 5 in
/// series are 4.47 m3/h, at 2 bar 4.47/3600*sqrt(995.6*2e5/100) = 1.75 kg/s, less with the
/// line's 0.17 bar: 1.68 kg/s, and so 5.7 K. Fully to the hot way and unheated: 80 degC.
#[test]
fn the_mixing_station_blends_and_trims() {
    let at = run_at(EXAMPLES[12].1);
    let (f, t) = (at("FI801_PV", 300.0), at("TI801_PV", 300.0));
    assert!((1.6..1.76).contains(&f) && (t - (47.5 + 40.0 / (f * 4.184))).abs() < 0.05 && (t - 53.2).abs() < 0.3, "{f} kg/s at {t} degC");
    let at = run_at(&EXAMPLES[12].1.replace("TV801_Y(start = 50", "TV801_Y(start = 100").replace("E801_P(start = 40", "E801_P(start = 0"));
    assert!((at("TI801_PV", 300.0) - 80.0).abs() < 0.05, "the hot way alone: {} degC", at("TI801_PV", 300.0));
}

/// FlowMeasuringRun at 2 kg/s: in the 50 mm pipe (1.9635e-3 m2) the water runs at
/// 2/(995.586*1.9635e-3) = 1.023 m/s; the orifice of 25 mm has zeta = (1/(0.61*0.25) - 1)^2 =
/// 30.88, so it drops 30.88*995.586*1.023^2/2 = 16090 Pa = 160.9 mbar; the inlet run of 10 m
/// some 25 mbar (Re 51000, lambda 0.0245: 0.0245*200*521 Pa); the nozzle of Kvs 20
/// (2*3600/20)^2*100/995.586 = 13017 Pa; and the tank of 1 m2 rises by 2/995.586 m/s: from
/// 0.1 m to 1.305 m in 600 s.
#[test]
fn the_measuring_run_drops_what_its_orifice_must() {
    let at = run_at(EXAMPLES[13].1);
    assert!((at("PDI802_PV", 600.0) - 160.9).abs() < 0.5, "its orifice: {} mbar", at("PDI802_PV", 600.0));
    let run = (at("pipe.A.p", 600.0) - at("pm802a.A.p", 600.0)) / 100.0;
    let nozzle = at("n802.A.p", 600.0) - at("n802.B.p", 600.0);
    assert!((22.0..28.0).contains(&run) && (nozzle / 13017.0 - 1.0).abs() < 0.01, "its inlet run {run} mbar, its nozzle {nozzle} Pa");
    assert!((at("LI802_PV", 0.0) - 0.1).abs() < 1e-6 && (at("LI802_PV", 600.0) - 1.3053).abs() < 0.002, "its tank: {} m", at("LI802_PV", 600.0));
}

/// SemiBatchReactor. Before the pump starts, the electric jacket's 30 kW warm the
/// feed tank's 0.8 m3 (0.8*997.337*4.18 = 3335 kJ/K) by 30*119/3335 = 1.07 K in 119 s. The
/// pump runs from its start pulse (120 s) to its stop pulse (420 s) and stands before and
/// after; what it doses, M kg (the feed tank's level fallen, times its 1 m2 and 997.337
/// kg/m3), thins the reactor's inert, 0.5 of 0.6 m3 (598.4 kg), to 299.2/(598.4 + M). The
/// jacket gives 0.5 kW/(m2.K)*4 m2 = 2 kW per K it is warmer than the reactor. The drain
/// valve opens from its pulse at 900 s by 10 %/s, stops at 905 s at 50 %, and is closed 5 s
/// after its close pulse at 1100 s; A and B have reacted to C, the fractions summing to 1.
#[test]
fn the_reactor_is_dosed_heated_and_drained_by_pulses() {
    let at = run_at(EXAMPLES[14].1);
    assert!((at("t803.T", 119.0) - 21.0704).abs() < 0.01, "the feed tank at 119 s: {} degC", at("t803.T", 119.0));
    let running: Vec<f64> = [119.0, 125.0, 419.0, 425.0].iter().map(|t| at("P803_RUNNING", *t)).collect();
    assert!(running == [0.0, 1.0, 1.0, 0.0] && at("p803.m_flow", 119.0).abs() < 1e-3 && at("p803.m_flow", 300.0) > 0.9 && at("p803.m_flow", 600.0).abs() < 1e-3, "{running:?}, {} kg/s", at("p803.m_flow", 300.0));
    let dosed = (0.8 - at("t803.level", 600.0)) * 997.337;
    assert!((250.0..350.0).contains(&dosed) && (at("r803.xI", 600.0) - 299.2 / (598.4 + dosed)).abs() < 1e-3, "{dosed} kg dosed, the inert at {}", at("r803.xI", 600.0));
    assert!((at("j803.Q", 300.0) - 2.0 * (at("j803.T", 300.0) - at("TI803_PV", 300.0))).abs() < 0.01 && at("j803.Q", 300.0) > 10.0 && at("TI803_PV", 1200.0) > 40.0, "its jacket: {} kW", at("j803.Q", 300.0));
    let y: Vec<f64> = [899.0, 903.0, 906.0, 1099.0, 1106.0].iter().map(|t| at("v803_ACT.Y", *t)).collect();
    assert!(y.iter().zip([0.0, 30.0, 50.0, 50.0, 0.0]).all(|(y, w)| (y - w).abs() < 0.5), "its drain valve: {y:?}");
    assert!(at("V803_ZSC", 899.0) == 1.0 && at("V803_ZSC", 1000.0) == 0.0 && at("V803_ZSO", 1000.0) == 0.0 && at("V803_ZSC", 1106.0) == 1.0);
    assert!(at("LI803_PV", 1200.0) < at("LI803_PV", 899.0) - 0.1 && at("v803.m_flow", 1000.0) > 0.5 && at("v803.m_flow", 1200.0).abs() < 1e-3, "drained from {} m to {} m", at("LI803_PV", 899.0), at("LI803_PV", 1200.0));
    let sum: f64 = ["xA", "xB", "xC", "xD", "xI"].iter().map(|x| at(&format!("r803.{x}"), 1200.0)).sum();
    assert!(at("r803.xC", 0.0) == 0.0 && at("r803.xC", 1200.0) > 0.5 && (sum - 1.0).abs() < 1e-6, "C at {}, the sum {sum}", at("r803.xC", 1200.0));
}

/// GasTurbine, the gas turbine set: compressor, turbine and generator on one shaft, its governor
/// holding 100 % speed at a load of 100 kW. The compressor delivers some 1 kg/s at
/// p2 = 4.46 bar; polytropic with 1.5 the air leaves it at 288.15*(p2/1)^(1/3) K = 201 degC
/// and takes 1.007*1.013*(201 - 15) = 190 kW (its P). The turbine gives that and the load:
/// some 290 kW, a sixth of the fuel's heat at the shaft, which needs some 747 degC before
/// the turbine, below the limiter's 800 degC. The burner's heat is its fuel flow times
/// 50 MJ/kg and warms the air: m*1.085 kJ/(kg.K)*(T - t2). The chamber starts at 4 bar
/// (PressureStart): the delivery at 4.4 bar from the start. The load dropped to 20 kW at
/// 30 s: the surplus speeds the shaft up (5 kg.m2: 80 kW give 80e3/(5*314)/314 = 16 %/s at
/// first) until the governor has taken the fuel back, a few % above its speed, and back to
/// 100 % with 20 kW at the shaft. Raised to 140 kW, more than the set gives at its limit:
/// the limiter takes the fuel, the shaft slows down and comes to rest, not turning back.
#[test]
fn the_gas_turbine_set_drives_its_compressor_and_its_load() {
    let at = run_at(EXAMPLES[15].1);
    let last = |n: &str| at(n, 120.0);
    let (m, p2, t2, q, tit) = (last("k804.m_flow"), last("PI804_PV"), last("k804.T_out"), last("b804.Q"), last("TI804_PV"));
    assert!(at("PI804_PV", 0.0) > 4.3, "the delivery at the start: {} bar", at("PI804_PV", 0.0));
    assert!((last("SI804_PV") - 100.0).abs() < 0.05 && (m - 1.0).abs() < 0.05 && (p2 - 4.46).abs() < 0.1, "{} %, {m} kg/s, {p2} bar", last("SI804_PV"));
    assert!((t2 - (288.15 * p2.powf(1.0 / 3.0) - 273.15)).abs() < 0.5, "the compressor's outlet: {t2} degC");
    let (compressor, turbine, net) = (last("JI804K_PV"), last("JI804T_PV"), last("JI804_PV"));
    assert!((compressor / (m * 1.007 * 1.013 * (t2 - 15.0)) - 1.0).abs() < 0.03 && (turbine - compressor - net).abs() < 1e-6 && (net - 100.0).abs() < 0.5, "the compressor {compressor} kW, the turbine {turbine} kW, at the shaft {net} kW");
    assert!(last("b804.burning") == 1.0 && (q - 50000.0 * last("fuel.MassFlow")).abs() < 0.01 && (q / (m * 1.085 * (tit - t2)) - 1.0).abs() < 0.03 && (0.15..0.19).contains(&(net / q)), "the burner: {q} kW at {tit} degC");
    assert!(tit < 800.0 && last("sel804.U2Selected") == 0.0, "the governor has the fuel: {tit} degC");
    let load = |kw: u32| EXAMPLES[15].1.replace("Fabelica.Interfaces.RealInput G804_LOAD(start = 100, min = 0, max = 150)", &format!("Fabelica.Interfaces.RealOutput G804_LOAD = if time < 30 then 100 else {kw}"));
    let at = run_at(&load(20));
    let peak = (300..400).map(|k| at("SI804_PV", k as f64 / 10.0)).fold(0.0, f64::max);
    assert!((101.0..106.0).contains(&peak) && (at("SI804_PV", 60.0) - 100.0).abs() < 0.1 && (at("JI804_PV", 60.0) - 20.0).abs() < 0.5, "load dropped: a peak of {peak} %, then {} % and {} kW", at("SI804_PV", 60.0), at("JI804_PV", 60.0));
    let at = run_at(&load(140));
    assert!(at("sel804.U2Selected", 32.0) == 1.0 && at("SI804_PV", 34.0) < 90.0 && at("SI804_PV", 60.0).abs() < 1e-6 && at("SI804_PV", 120.0).abs() < 1e-6, "overloaded: {} % at 34 s, {} % at 120 s", at("SI804_PV", 34.0), at("SI804_PV", 120.0));
}

/// The shaft's power balance by hand: 10 kg.m2 at 3000 1/min (314.16 rad/s), driven by
/// 100 kW. Its load dropped to 50 kW at 2 s, w^2 grows by 2*50e3/10 = 1e4 each second:
/// sqrt(98696 + 4e4) = 372.4 rad/s, 118.5 %, at 6 s; raised to 120 kW, w^2 falls by 4e3 a
/// second: 350.3 rad/s, 111.5 %, at 10 s. Undriven under a load of 50 kW, it comes to rest at
/// 98696/1e4 = 9.9 s and stays there.
#[test]
fn a_shaft_speeds_up_slows_down_and_comes_to_rest() {
    let src = "model M\n  Fabelica.Process.Pumps.Shaft s(Drive = 100, Driven = 0, Load = if time < 2 then 100 else if time < 6 then 50 else 120);\n  Fabelica.Process.Pumps.Shaft r(Drive = 0, Driven = 0, Load = 50);\n  annotation(experiment(StopTime = 20, Interval = 0.01));\nend M;\n";
    let at = run_at(src);
    assert!((at("s.Speed", 2.0) - 100.0).abs() < 1e-6 && (at("s.Speed", 6.0) - 118.55).abs() < 0.05 && (at("s.Speed", 10.0) - 111.50).abs() < 0.05, "{} % at 6 s, {} % at 10 s", at("s.Speed", 6.0), at("s.Speed", 10.0));
    assert!(at("r.Speed", 9.0) > 0.0 && at("r.Speed", 10.5).abs() < 1e-6 && at("r.Speed", 20.0).abs() < 1e-6 && (at("r.n", 5.0) - 3000.0 * (1.0 - 5e4 / 98696.04f64).sqrt()).abs() < 5.0, "{} % at 9 s, {} % at 20 s, {} 1/min at 5 s", at("r.Speed", 9.0), at("r.Speed", 20.0), at("r.n", 5.0));
}

/// OilCooler. The oil: the hand valve's Kv 5 at 3 bar and 870 kg/m3 passes
/// 5/3600*sqrt(870*3e5/100) = 2.24 kg/s, 4.93 kW/K at 2.2 kJ/(kg.K). The river pump, 6 bar at no
/// flow and 2 bar at 2 kg/s (6 - m^2 bar), feeds the separator, which sends 5 % of what enters it
/// out at C and the rest on through TV805 (Kv 5: 0.52 bar per (kg/s)^2) and the cooler, R = 0.554
/// bar per (kg/s)^2 in all: 6 = (0.554 + 1/0.95^2)*m^2, 1.9 kg/s on (7.95 kW/K), the pump at 2.0
/// kg/s and 2.0 bar. In counter flow with K*A = 0.8*5 = 4 kW/K: NTU = 4/4.93 = 0.81, C =
/// 4.93/7.95 = 0.62, effectiveness (1 - exp(-NTU*(1 - C)))/(1 - C*exp(-NTU*(1 - C))) = 0.487: the
/// oil cools by 0.487*(90 - 12) = 38 K to 52 degC, giving 4.93*38 = 187 kW. With 20 % sent out:
/// 6 = (0.554 + 1/0.8^2)*m^2, 1.68 kg/s on, the pump at 2.10 kg/s and 1.57 bar: of the 0.32 kg/s
/// the separator takes more, the pump makes up 0.10, the cooler misses 0.22; effectiveness 0.479,
/// the oil 0.7 K warmer.
#[test]
fn the_oil_cooler_cools_as_its_ntu_says_and_its_separator_takes_its_part() {
    // (the oil's temperature out of the cooler by its NTU, and the effectiveness)
    let cooled = |oil: f64, water: f64| {
        let (c_oil, c_water) = (2.2 * oil, 4.184 * water);
        let x = (-4.0 / c_oil * (1.0 - c_oil / c_water)).exp();
        let e = (1.0 - x) / (1.0 - c_oil / c_water * x);
        (90.0 - e * 78.0, e)
    };
    let at = run_at(EXAMPLES[16].1);
    let last = |n: &str| at(n, 600.0);
    let (oil, water, entering, taken, head) = (last("hv805.m_flow"), last("tv805.m_flow"), last("s805.m_flow"), last("s805.m_flow_C"), last("p805.dP"));
    assert!((oil - 2.24).abs() < 0.01 && (taken - 0.05 * entering).abs() < 1e-6 && (entering - taken - water).abs() < 1e-6 && (water - 1.9).abs() < 0.01 && (head - (6.0 - entering * entering)).abs() < 0.01 && (entering - 2.0).abs() < 0.01, "{oil} kg/s of oil; {entering} kg/s of water at {head} bar, {taken} kg/s of it out at C, {water} kg/s on");
    let (t5, e) = (last("TI805_PV"), cooled(oil, water).1);
    assert!((e - 0.487).abs() < 0.005 && (t5 - cooled(oil, water).0).abs() < 0.1 && (last("hx805.Q") + 2.2 * oil * (90.0 - t5)).abs() < 0.1, "effectiveness {e}: {t5} degC, {} kW", last("hx805.Q"));
    // (the system behind the pump, from the run: its head over the cooler's flow squared)
    let r = head / (water * water);
    let at = run_at(&EXAMPLES[16].1.replace("S805_Y(start = 5", "S805_Y(start = 20"));
    let (water20, entering20, t20) = (at("tv805.m_flow", 600.0), at("s805.m_flow", 600.0), at("TI805_PV", 600.0));
    let by_hand = (6.0 / (r + 1.0 / 0.64)).sqrt();
    assert!((r - 0.554).abs() < 0.002 && (water20 - by_hand).abs() < 0.005 && (water20 - 1.68).abs() < 0.01 && (entering20 - 2.10).abs() < 0.01 && (t20 - cooled(oil, water20).0).abs() < 0.1 && (t20 - t5 - 0.7).abs() < 0.1, "20 % out at C: {entering20} kg/s in, {water20} kg/s on (by hand {by_hand}), the oil at {t20} degC");
}

/// DistillationColumn at its operating point: 0.5 kg/s of feed with 40 % A, split into a
/// distillate of 90 % and bottoms of 10 % A, so D/F = (0.4 - 0.1)/(0.9 - 0.1) = 0.375: 0.1875
/// kg/s of distillate, 0.3125 kg/s of bottoms; with the reflux of 0.375 kg/s the boil-up is
/// 0.5625 kg/s, which takes 1175 kW at the reboiler (120 kW/K times the 9.8 K its hot water
/// is warmer than the sump); and A in is A out: 0.5*0.4 = 0.1875*0.9 + 0.3125*0.1.
#[test]
fn the_column_runs_at_its_operating_point() {
    let at = run_at(EXAMPLES[17].1);
    let last = |n: &str| at(n, 1800.0);
    let (f, d, b, xd, xb) = (last("c806.m_flow_F"), last("hv806.m_flow"), last("hv807.m_flow"), last("c806.xD"), last("c806.xB"));
    assert!((f - 0.5).abs() < 0.005 && (xd - 0.9).abs() < 0.01 && (xb - 0.1).abs() < 0.01 && (d / f - 0.375).abs() < 0.01, "{f} kg/s: {d} kg/s of {xd}, {b} kg/s of {xb}");
    assert!((f * 0.4 - d * xd - b * xb).abs() < 0.002 && (f - d - b).abs() < 0.005, "A in {}, out {}", f * 0.4, d * xd + b * xb);
    assert!((last("c806.R") - 0.375).abs() < 0.005 && (last("c806.V") - d - last("c806.R")).abs() < 0.005 && (last("c806.Q_Reb") - 1175.0).abs() < 15.0, "reflux {}, boil-up {}, {} kW", last("c806.R"), last("c806.V"), last("c806.Q_Reb"));
    assert!((last("LI806_PV") - at("LI806_PV", 900.0)).abs() < 0.01 && (last("LI807_PV") - at("LI807_PV", 900.0)).abs() < 0.01 && (last("TI806_PV") - 68.5).abs() < 0.5, "its levels hold: {} m, {} m; its top at {} degC", last("LI806_PV"), last("LI807_PV"), last("TI806_PV"));
}

/// PumpDryRunProtection. The feed, Kv 5 at 1 bar into the tank above its level:
/// 5/3600*sqrt(995.586*1e5/100) = 1.386 kg/s; the pump draws some 3 kg/s, so the level falls
/// from 1 m. Below 0.3 m the low level switch, 5 s later (the on delay) the trip: the permissive
/// and the pump go off, and the level rises by the feed alone, 1.386/995.586 = 1.392 mm a
/// second; above 0.4 m the switch is off again, but without an acknowledgement the pump stays
/// off. With the acknowledgement held from the start the trip still wins while the level is
/// low, and the pump runs again as the level passes 0.4 m.
#[test]
fn pump_dry_run_protection_trips_its_pump_on_a_low_level_and_holds_the_trip() {
    let ts: Vec<f64> = (0..1800).map(|k| k as f64 * 0.5).collect();
    let at = run_at(EXAMPLES[18].1);
    let low = *ts.iter().find(|t| at("LSL710", **t) == 1.0).unwrap();
    // (when the level passed 0.3 m: the on delay's time left says)
    let switched = low - 5.0 + at("dly710.Remaining", low);
    assert!(at("LI710_PV", low - 0.5) >= 0.3 && (at("LI710_PV", low) - 0.3).abs() < 0.002, "the switch at {low} s: {} m", at("LI710_PV", low));
    assert!(at("P710_OK", switched + 4.5) == 1.0 && at("P710_RUNNING", switched + 4.5) == 1.0 && at("P710_OK", switched + 5.5) == 0.0 && at("P710_RUNNING", switched + 6.5) == 0.0, "the trip 5 s after {switched} s");
    let rate = (at("LI710_PV", switched + 80.0) - at("LI710_PV", switched + 20.0)) / 60.0;
    assert!((rate / (1.38582 / 995.586) - 1.0).abs() < 0.01 && (at("v710.m_flow", 100.0) - 1.38582).abs() < 0.001, "the level rises at {rate} m/s");
    let back = *ts.iter().find(|t| **t > low && at("LSL710", **t) == 0.0).unwrap();
    assert!(at("LI710_PV", back) > 0.4 && at("LI710_PV", back - 0.5) <= 0.4 && at("P710_OK", 899.0) == 0.0 && at("P710_RUNNING", 899.0) == 0.0, "the switch off at {back} s, the pump still off");
    let at = run_at(&EXAMPLES[18].1.replace("P710_ACK(start = false", "P710_ACK(start = true"));
    assert!(at("P710_OK", switched + 5.5) == 0.0 && at("P710_RUNNING", switched + 6.5) == 0.0, "acknowledged, the trip still holds while the level is low");
    assert!(at("P710_OK", back) == 1.0 && at("P710_RUNNING", back + 2.0) == 1.0 && at("P710_OK", back - 0.5) == 0.0, "and the pump runs again from {back} s");
}

/// HeaterTrip2oo3, the heater's 2-out-of-3 trip. 1 m of water in 0.2 m2, 0.2*995.586 = 199.1 kg,
/// 833.1 kJ/K, heated by 50 kW and losing 0.1 kW/K over 20 degC: it would settle at 20 + 50/0.1 =
/// 520 degC with a time constant of 833.1/0.1 = 8331 s, so from 70 degC T = 520 -
/// 450*exp(-t/8331). 79 degC after 8331*ln(450/441) = 168.3 s: the first switch alone, a
/// discrepancy, no trip; 80 degC after 8331*ln(450/440) = 187.2 s: the second, the trip, the
/// heater off. Then the tank cools, T = 20 + 60*exp(-(t - 187.2)/8331): below 80 degC at once, so
/// the voter lets go; below 79 degC 8331*ln(60/59) = 140 s later, at 327.2 s, and the discrepancy
/// is gone. The trip holds to the end all the same. Acknowledged at 400 s (78.49 degC), and the
/// acknowledgement held: the heater on again, 80 degC 8331*ln(441.5/440) = 28.6 s later, the trip
/// again, which the held acknowledgement does not clear (only its rise does). A switch failed high
/// (set at 20 degC) reports a discrepancy from the start, and the trip comes with the first sound
/// one at 79 degC.
#[test]
fn heater_trip_2oo3_trips_its_heater_two_out_of_three() {
    let tau = 0.2 * 995.586 * 4.184 / 0.1;
    let heated = |from: f64, to: f64| tau * ((520.0 - from) / (520.0 - to)).ln();
    let (a, b) = (heated(70.0, 79.0), heated(70.0, 80.0));
    let c = b + tau * (60.0f64 / 59.0).ln();
    let at = run_at(EXAMPLES[19].1);
    assert!((at("TI715_PV", 100.0) - (520.0 - 450.0 * (-100.0 / tau).exp())).abs() < 0.01, "{} degC at 100 s", at("TI715_PV", 100.0));
    assert!(at("H715_DISC", a - 0.5) == 0.0 && at("H715_DISC", a + 0.5) == 1.0 && at("H715_OK", a + 0.5) == 1.0 && at("e715.Q", b - 0.5) == 50.0, "the first switch at {a} s");
    assert!(at("H715_OK", b + 0.5) == 0.0 && at("e715.Q", b + 0.5) == 0.0 && at("tz715.Y", b + 1.0) == 0.0 && at("tsh715c.Above", 599.0) == 0.0, "the trip at {b} s");
    assert!(at("H715_DISC", c - 1.0) == 1.0 && at("H715_DISC", c + 1.0) == 0.0 && at("tsh715a.Above", c + 1.0) == 0.0 && at("H715_OK", 599.0) == 0.0 && at("e715.Q", 599.0) == 0.0, "the switches back at {c} s, the trip held");
    let at = run_at(&EXAMPLES[19].1.replace("Fabelica.Interfaces.BooleanInput H715_ACK(start = false)", "Fabelica.Interfaces.BooleanOutput H715_ACK = time > 400"));
    let warm = 20.0 + 60.0 * (-(400.0 - b) / tau).exp();
    let d = 400.0 + heated(warm, 80.0);
    assert!(at("H715_OK", 399.0) == 0.0 && at("H715_OK", 400.5) == 1.0 && at("e715.Q", 400.5) == 50.0 && at("H715_OK", d - 1.0) == 1.0 && at("H715_OK", d + 1.0) == 0.0 && at("H715_OK", 599.0) == 0.0, "acknowledged at 400 s, {warm} degC: the trip again at {d} s");
    let at = run_at(&EXAMPLES[19].1.replace("tsh715c(UseUpperLimit = true, UpperLimit = 81", "tsh715c(UseUpperLimit = true, UpperLimit = 20"));
    assert!(at("H715_DISC", 0.0) == 1.0 && at("H715_OK", a - 0.5) == 1.0 && at("H715_OK", a + 0.5) == 0.0 && at("e715.Q", a + 0.5) == 0.0, "one switch failed: the trip at {a} s");
}

/// BatchSequence, the batch. Started at 10 s, the fill valve opens within 10 s (losing 5 s of its full
/// flow) and passes Kv 10 at 1 bar less the head into the tank's bottom: at half the fill, 0.275 m,
/// 10/3600*sqrt(995.586*97315/100) = 2.734 kg/s, so 0.45 m more take 163.9 s: full (0.5 m) at some
/// 179 s. Heating: every
/// drop at 15 degC, so 150 kW warm the M kg in the tank by 45 K in M*4.184*45/150 s. Held 120 s,
/// then drained by the pump (10 s up to speed, a check valve behind it) to 0.1 m and done. The stirrer from heating on, and 60 s after the
/// drain; the pulse drives open and close, start and stop at their steps' edges. In step 3 the
/// heater goes on to 60.5 degC (0.5 K more, some 7 s). With a heat loss of 1 kW a K over 20 degC
/// (40 kW at 60 degC, a K in some 50 s) the heater keeps the temperature within 59.5 and 60.5
/// degC through the hold, which still takes its 2 min once, and the chain gets done. Its step
/// is an Integer signal for the PLC.
#[test]
fn batch_sequence_runs_its_batch_through_its_steps() {
    let ts: Vec<f64> = (0..2400).map(|k| k as f64 * 0.5).collect();
    let at = run_at(EXAMPLES[20].1);
    let from = |k: f64| *ts.iter().find(|t| at("sc720.Step", **t) == k).unwrap_or_else(|| panic!("step {k}"));
    let (t1, t2, t3) = (from(2.0), from(3.0), from(4.0));
    let t4 = *ts.iter().find(|t| **t > t3 && at("sc720.Done", **t) == 1.0).unwrap();
    // (filled at its bottom: the valve's flow at 2 bar against the head of half the fill, 0.275 m)
    let q = 10.0 / 3600.0 * (995.586 * (1e5 - 995.586 * 9.80665 * 0.275) / 100.0f64).sqrt();
    assert!(at("sc720.Step", 9.5) == 0.0 && at("sc720.Step", 11.0) == 1.0 && at("B720_STEP", 11.0) == 1.0 && (t1 - (10.0 + 5.0 + 0.45 / (q / 995.586))).abs() < 1.0, "full at {t1} s");
    assert!((at("lsh720.PV", t1) - 0.5).abs() < 0.002 && (at("v721_ACT.Y", 100.0) - 100.0).abs() < 1e-3 && at("v721_ACT.Y", t1 + 11.0).abs() < 1e-6, "the fill valve open, closed after {t1} s");
    let m = at("lsh720.PV", t2) * 995.586;
    assert!(((t2 - t1) / (m * 4.184 * 45.0 / 150.0) - 1.0).abs() < 0.005 && (at("ti720.PV", t2) - 60.0).abs() < 0.05 && at("e720.Q", t2 + 1.0) == 150.0 && at("e720.Q", t2 + 10.0) == 0.0 && (at("ti720.PV", t2 + 20.0) - 60.5).abs() < 0.01, "{m} kg heated from {t1} s to {t2} s");
    // (its pump 10 s up to full speed, the check valve behind it shut against the header's 2 bar until about halfway)
    assert!((t3 - t2 - 120.0).abs() <= 0.5 && at("p722_ACT.IsRunning", t3 - 1.0) == 0.0 && at("p722_ACT.IsRunning", t3 + 12.0) == 1.0 && at("c722.m_flow", t3 + 3.0) == 0.0 && at("p722.m_flow", t3 + 12.0) > 3.0, "held from {t2} s to {t3} s");
    assert!((at("lsh720.PV", t4) - 0.1).abs() < 0.03 && at("sc720.Step", t4) == 0.0 && at("p722_ACT.IsRunning", t4 + 2.0) == 0.0 && at("p722.m_flow", t4 + 10.0).abs() < 1e-3, "drained at {t4} s: {} m", at("lsh720.PV", t4));
    for (t, n) in [(t1 - 1.0, 0.0), (t1 + 1.0, 60.0), (t4 + 59.0, 60.0), (t4 + 61.0, 0.0)] {
        assert_eq!(at("a720.Speed", t), n, "the stirrer at {t} s");
    }
    let lossy = EXAMPLES[20].1.replace("  connect(e720.Q, t720.Q)", "  t720.Q = e720.Q - 1.0*(ti720.PV - 20); // connect(e720.Q, t720.Q)");
    assert!(lossy.contains("1.0*(ti720.PV - 20)"));
    let at = run_at(&lossy);
    let from = |k: f64| *ts.iter().find(|t| at("sc720.Step", **t) == k).unwrap_or_else(|| panic!("with the loss: step {k}"));
    let (t2, t3) = (from(3.0), from(4.0));
    let held: Vec<f64> = ts.iter().filter(|t| **t > t2 + 10.0 && **t < t3).map(|t| at("ti720.PV", *t)).collect();
    assert!((t3 - t2 - 120.0).abs() <= 0.5 && held.iter().all(|v| (59.45..60.55).contains(v)) && held.iter().any(|v| *v < 59.6), "held from {t2} s to {t3} s: {:?}", held.iter().step_by(20).collect::<Vec<_>>());
    assert!(ts.iter().any(|t| *t > t2 + 10.0 && *t < t3 && at("e720.Q", *t) == 150.0) && at("sc720.Done", 1199.0) == 1.0, "reheated in the hold, done");
    let sig = signals(&load(EXAMPLES[20].1)).unwrap();
    assert!(sig.iter().any(|(g, _)| g.name == "B720_STEP" && g.integer && !g.boolean && !g.input), "{sig:?}");
}

/// BatchBranches, the batch as a sequence with branches. Started at 10 s, Fill from the cycle after (its
/// valve open 10 s later); full at 0.5 m (LSH730) after some 177 s, the fill's timeout to Fault not
/// taken. Then Heat and Dwell in parallel: Dwell done 300 s on, waiting in Dwelt; the heater on in
/// Heat alone, until 60 degC; the join then, Drain by the pump to 0.1 m, back to Idle. Its net as the
/// Check sees it: nothing to say.
#[test]
fn batch_branches_runs_its_batch_through_its_branches() {
    let text = EXAMPLES.iter().find(|e| e.0 == "BatchBranches").unwrap().1;
    let ts: Vec<f64> = (0..2400).map(|k| k as f64 * 0.5).collect();
    let at = run_at(text);
    let from = |s: &str| *ts.iter().find(|t| at(&format!("{s}.Active"), **t) == 1.0).unwrap_or_else(|| panic!("{s} never active"));
    let (fill, heat, dwelt, drain) = (from("fill"), from("heat"), from("dwelt"), from("drain"));
    assert!(fill == 10.5 && at("idle.Active", 9.5) == 1.0 && (at("v731_ACT.Y", 30.0) - 100.0).abs() < 1e-3, "fill from {fill} s");
    assert!((heat - 177.0).abs() < 2.0 && (at("lsh730.PV", heat) - 0.5).abs() < 0.01 && at("dwell.Active", heat) == 1.0 && at("e730.Q", heat + 1.0) == 150.0, "full at {heat} s");
    assert!((dwelt - heat - 300.0).abs() <= 0.5 && at("heat.Active", dwelt) == 1.0, "dwelt at {dwelt} s, heated from {heat} s");
    let m = at("lsh730.PV", heat) * 995.586;
    assert!(at("ti730.PV", drain) >= 60.0 && drain - heat > m * 4.184 * 45.0 / 150.0 && at("e730.Q", drain + 1.0) == 0.0 && at("p732_ACT.IsRunning", drain + 3.0) == 1.0, "drained from {drain} s, {m} kg");
    assert!(at("idle.Active", 1199.0) == 1.0 && (at("lsl730.PV", 1199.0) - 0.1).abs() < 0.01 && ts.iter().all(|t| at("fault.Active", *t) == 0.0), "back in Idle, never in Fault");
    let checked = check_model(text, None, &[]).unwrap_or_else(|e| panic!("{e:?}"));
    let steps = ["idle", "t1", "fill", "t2", "t3", "fault", "dwell", "heat", "t5", "t4", "dwelt", "hot", "t6", "drain", "t7"];
    assert!(!checked.problems.iter().any(|p| p.inst.as_deref().is_some_and(|i| steps.contains(&i))), "{:?}", checked.problems);
}

/// FiltrationStation. As it starts, it rinses its half clogged filter (Clogging 0.5): SM2 opens in 2 s
/// while AF3 closes in 1 s, and the chain goes on once SG8/BG9 reports both there; PL2 pushes VE2's
/// water back through the filter for 3 s, the air blows at 500 mbar for 10 s and at the recipe's
/// 600 mbar for 30 s; then the air and PL2 go off, the valves 1 s later (KF4's off delay: PL2 stands
/// first), and the chain is done once SG6/BG7 reports them back, 3 s after its last step began. The
/// controller (Kp 0.025 %/mbar, Tn 2 s) on VC1, which holds its set point, ends at 600 of 2000 mbar,
/// 30 %, without overshoot. The cake is knocked off at 10 per kg/s of air: the filter's dirt,
/// -ln(1 - Clogging), falls by e^-(the integral of Backwash), its Backwash 10 times the air's flow.
/// PL2 stops as VE2 falls below BG5's 0.5 l, before it runs dry. Filtering (VA1 at 6 l, VE2 at 0.3 l, a
/// clean filter): PL1 and the stirrer run until VE2 is full at BG4's 6 l; the filter's Clogging is
/// then 1 - e^(-40*V) on the V m3 it passed. With BG4 moved to 95 %, SG11 trips at 90 %: KF10
/// drops out and PL1 stands though the chain still filters, and VE2 does not spill. With the
/// downstream station ready, PL2 pumps the filtered water on while VE2 has any (BG5): VE2 stays
/// near its 0.5 l, some 5.5 l go on, and the filter ends with VA1 empty.
#[test]
fn the_filtration_station_rinses_filters_and_holds_its_overflow() {
    let ex = EXAMPLES[36].1;
    let run = |text: &str| {
        let (id, _, log) = simulate(&load(text)).unwrap_or_else(|e| panic!("{e}"));
        assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
        series_of(id)
    };
    let first = |s: &(Vec<f64>, Vec<f64>), v: f64| s.0[s.1.iter().position(|x| *x == v).unwrap_or_else(|| panic!("never {v}"))];
    let at = |s: &(Vec<f64>, Vec<f64>), t: f64| s.1[s.0.iter().position(|x| *x >= t - 1e-9).unwrap()];
    let integral = |s: &(Vec<f64>, Vec<f64>)| s.0.windows(2).zip(s.1.windows(2)).map(|(t, v)| (v[0] + v[1]) / 2.0 * (t[1] - t[0])).sum::<f64>();
    let s = run(ex);
    let step = s("rinse.Step");
    let (t2, t3, t4, t5, done) = (first(&step, 2.0), first(&step, 3.0), first(&step, 4.0), first(&step, 5.0), first(&s("rinse.Done"), 1.0));
    assert!((t2 - 2.0).abs() < 0.2 && (t3 - t2 - 3.0).abs() < 0.15 && (t4 - t3 - 10.0).abs() < 0.15 && (t5 - t4 - 30.0).abs() < 0.15 && (done - t5 - 3.0).abs() < 0.2, "steps at {t2}, {t3}, {t4}, {t5} s, done at {done} s");
    let p = s("PI_BP1");
    assert!((at(&p, t5 - 0.1) - 600.0).abs() < 6.0 && p.1.iter().all(|x| *x < 605.0) && (at(&s("pic_bp1.Y"), t5 - 0.1) - 30.0).abs() < 1.0, "{} mbar at {} %", at(&p, t5 - 0.1), at(&s("pic_bp1.Y"), t5 - 0.1));
    let (b, air) = (s("fl1.Backwash"), s("vh12.m_flow"));
    let clog = *s("fl1.Clogging").1.last().unwrap();
    let dirt = |c: f64| -(1.0 - c).ln();
    assert!(b.1.iter().zip(&air.1).all(|(b, a)| (b - 10.0 * a).abs() < 1e-9) && ((dirt(0.5) / dirt(clog)).ln() / integral(&b) - 1.0).abs() < 0.01 && clog < 0.2, "Clogging {clog}, {} knocked off", integral(&b));
    let pl2 = s("pl2.m_flow");
    let dry = first(&s("bg5.Above"), 0.0);
    assert!(at(&pl2, t3) > 0.1 && dry < t5 && at(&pl2, dry + 1.5).abs() < 1e-3 && at(&pl2, t5 + 0.9).abs() < 1e-3 && at(&s("sm2_ACT.Y"), t5 + 0.9) > 99.9 && at(&s("ve2.level"), done) > 0.0045, "PL2 at {} kg/s, off at {dry} s, before SM2 moves", at(&pl2, t3));
    let filtering = ex.replace("MODE_RINSE(start = true", "MODE_RINSE(start = false").replace("LevelStart = 3, redeclare", "LevelStart = 60, redeclare").replace("LevelStart = 58, redeclare", "LevelStart = 3, redeclare").replace("CloggingStart = 0.5,", "CloggingStart = 0,").replace("StopTime = 120", "StopTime = 60");
    let s = run(&filtering);
    let end = first(&s("filter.Done"), 1.0);
    let passed = integral(&s("pl1.m_flow")) / 995.586;
    assert!(at(&s("bg4.Above"), end) == 1.0 && at(&s("bg3.Below"), end) == 0.0 && (at(&s("pl1.m_flow"), 2.0) - 0.177).abs() < 0.01 && at(&s("pl1.m_flow"), end + 2.0).abs() < 1e-3, "full at {end} s");
    assert!((at(&s("fl1.Clogging"), 59.0) - (1.0 - (-40.0 * passed).exp())).abs() < 2e-3 && at(&s("ag4.Speed"), end - 1.0) == 60.0 && at(&s("ag4.Speed"), end + 1.0) == 0.0, "{passed} m3 through the filter");
    let s = run(&filtering.replace("DOWNSTREAM_READY(start = false", "DOWNSTREAM_READY(start = true"));
    let (on, level) = (s("vv7.m_flow"), s("ve2.level"));
    let litres = integral(&on) / 0.995586;
    assert!((5.0..6.0).contains(&litres) && at(&s("bg3.Below"), first(&s("filter.Done"), 1.0)) == 1.0 && level.0.iter().zip(&level.1).all(|(t, l)| *t < 6.0 || *l < 0.02) && on.1.iter().all(|m| *m < 0.25), "{litres} l on to the downstream station");
    let s = run(&filtering.replace("LevelStart = 3, redeclare", "LevelStart = 50, redeclare").replace("UseUpperLimit = true, UpperLimit = 60) \"BG4", "UseUpperLimit = true, UpperLimit = 95) \"BG4"));
    let trip = first(&s("sg11.Above"), 1.0);
    assert!(at(&s("kf10.y"), trip) == 0.0 && at(&s("pl1.m_flow"), trip + 2.0).abs() < 1e-3 && at(&s("filter.Step"), 59.0) == 1.0 && s("ve2.overflow").1.iter().all(|m| m.abs() < 1e-9) && (at(&s("ve2.level"), 59.0) / 0.3 - 0.9).abs() < 0.01, "SG11 at {trip} s");
}

const INS: &str = "Fabelica.Automation.Instrumentation";

/// The mean and the standard deviation of a run's expression from a time on, each sample
/// weighted by the time to the next (events add samples at their instants: so they weigh none).
fn time_stats(expr: &str, id: u64, from: f64) -> (f64, f64) {
    let (x, y) = trace(expr, id, None).unwrap().unwrap_or_else(|e| panic!("{expr}: {e}"));
    let w: Vec<(f64, f64)> = x.windows(2).zip(&y).filter(|(t, _)| t[0] >= from).map(|(t, v)| (t[1] - t[0], *v)).collect();
    let span: f64 = w.iter().map(|(d, _)| d).sum();
    let mean = w.iter().map(|(d, v)| d * v).sum::<f64>() / span;
    (mean, (w.iter().map(|(d, v)| d * (v - mean).powi(2)).sum::<f64>() / span).sqrt())
}

/// The instrumentation's blocks, each against what it must do. A step of 1 at 1 s through one
/// lag of 10 s: 1 - e^-1 = 0.632 at 11 s; through two of 10 s, 1 - (1 + x) e^-x with x = t/10:
/// half at x = 1.67835 (17.78 s), 90 % at x = 3.88972 (39.90 s). A ramp 5 + t through lags of 10
/// and 5 s: at rest at the start (5 at 0 s, no jump), T1 + T2 = 15 behind once they have settled
/// (90 at 100 s). The transmitter over 0..20, U = t - 2: 4 + 16*9/20 = 11.2 mA at 11 s, 20 mA at
/// 22 s; below the range 4 + 16*(-1.5)/20 = 2.8 mA (0.5 s) held at 3.8 mA, Y 0; above it 21.2 mA
/// (23.5 s) held at 20.5 mA, Y 20; no fault there. Three more on U = 5 + t/2, each faulted by a
/// wire break from 10 to 12 s (0 mA) and a short circuit from 20 to 21 s (22 mA): their Y the
/// value as the fault came (10, then 15), RangeLow or RangeHigh, by FaultValue; between and after
/// the faults U again (11.05 at 12.1 s). A wire break from the start has no last good value: Y is
/// RangeLow (1), Fault 1; after it U (6 at 2 s).
/// The quantizer, 3 bits over 0..100 (steps of 100/7), read every 0.1 s, U = 10 t - 10: 0 below
/// the range, 100 above it; 20 at 3 s is 1.4 steps: 100/7; U passes 1.5 steps (21.43) at 3.143 s,
/// Y holds 100/7 until the reading at 3.2 s, then 200/7. A sensor lag behind a tank's
/// temperature starts at it and leaves the tank at its start (50 degC).
#[test]
fn the_instrumentation_blocks_do_what_they_say() {
    let src = format!("model M\n  Real step = if time > 1 then 1 else 0;\n{}  annotation(experiment(StopTime = 100, Interval = 0.01));\nend M;\n", [
        "SensorLag one(U = step, T1 = 10)", &format!("SensorLag two(U = step, Order = {INS}.LagOrder.Second, T1 = 10, T2 = 10)"),
        &format!("SensorLag ramp(U = 5 + time, Order = {INS}.LagOrder.Second, T1 = 10, T2 = 5)"),
        "Transmitter t(U = time - 2, RangeLow = 0, RangeHigh = 20, WireBreak = false, ShortCircuit = false)",
        "Transmitter hold(U = 5 + time/2, RangeLow = 0, RangeHigh = 20, WireBreak = time > 10 and time < 12, ShortCircuit = time > 20 and time < 21)",
        &format!("Transmitter low(U = 5 + time/2, RangeLow = 0, RangeHigh = 20, FaultValue = {INS}.ValueOnFault.Low, WireBreak = time > 10 and time < 12, ShortCircuit = time > 20 and time < 21)"),
        &format!("Transmitter high(U = 5 + time/2, RangeLow = 0, RangeHigh = 20, FaultValue = {INS}.ValueOnFault.High, WireBreak = time > 10 and time < 12, ShortCircuit = time > 20 and time < 21)"),
        "Transmitter early(U = 5 + time/2, RangeLow = 1, RangeHigh = 21, WireBreak = time < 1, ShortCircuit = false)",
        "Transmitter same(U = if time > 10.3 then 15 else 5, RangeLow = 0, RangeHigh = 20, WireBreak = time > 10.3, ShortCircuit = false)",
    ].iter().map(|c| format!("  {INS}.{c};\n")).collect::<String>());
    let at = run_at(&src);
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    near("one.Y", 0.5, 0.0, 1e-9);
    near("one.Y", 11.0, 1.0 - (-1f64).exp(), 1e-3);
    near("two.Y", 1.0 + 16.7835, 0.5, 1e-3);
    near("two.Y", 1.0 + 38.8972, 0.9, 1e-3);
    near("ramp.Y", 0.0, 5.0, 1e-6);
    near("ramp.Y", 100.0, 90.0, 0.01);
    for (time, ma, y) in [(0.5, 3.8, 0.0), (11.0, 11.2, 9.0), (22.0, 20.0, 20.0), (23.5, 20.5, 20.0)] {
        near("t.Current", time, ma, 1e-6);
        near("t.Y", time, y, 1e-6);
        assert_eq!(at("t.Fault", time), 0.0, "at {time} s");
    }
    for (n, broken, shorted) in [("hold", 10.0, 15.0), ("low", 0.0, 0.0), ("high", 20.0, 20.0)] {
        assert_eq!([at(&format!("{n}.Fault"), 9.9), at(&format!("{n}.Fault"), 10.1), at(&format!("{n}.Fault"), 12.1), at(&format!("{n}.Fault"), 20.5), at(&format!("{n}.Fault"), 21.1)], [0.0, 1.0, 0.0, 1.0, 0.0], "{n}");
        near(&format!("{n}.Current"), 11.0, 0.0, 1e-9);
        near(&format!("{n}.Current"), 20.5, 22.0, 1e-9);
        near(&format!("{n}.Y"), 11.9, broken, 1e-6);
        near(&format!("{n}.Y"), 20.9, shorted, 1e-6);
        near(&format!("{n}.Y"), 12.1, 11.05, 1e-6);
        near(&format!("{n}.Y"), 21.1, 15.55, 1e-6);
    }
    near("early.Y", 0.5, 1.0, 1e-9);
    near("early.Y", 2.0, 6.0, 1e-6);
    // (U jumping at the fault's own instant: the 15 was never read, the 5 before it holds)
    near("same.Y", 11.0, 5.0, 1e-9);
    assert_eq!([at("early.Fault", 0.0), at("early.Fault", 0.5), at("early.Fault", 1.5)], [1.0, 1.0, 0.0]);
    // (the quantizer apart: rumoca misses a relation of time that crosses at another event's
    // instant, as the faults' at 10 s would at a reading)
    let at = run_at(&format!("model M\n  {INS}.Quantizer q(U = 10*time - 10, Bits = 3);\n  annotation(experiment(StopTime = 12, Interval = 0.01));\nend M;\n"));
    for (time, y) in [(0.5, 0.0), (3.0, 100.0 / 7.0), (3.17, 100.0 / 7.0), (3.21, 200.0 / 7.0), (11.5, 100.0)] {
        assert!((at("q.Y", time) - y).abs() < 1e-9, "q.Y at {time} s: {} (by hand {y})", at("q.Y", time));
    }
    // (behind a tank's temperature the lags start at it, and leave the tank at its start: 50 degC)
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Vessels.StorageTank tank(Volume = 0.2, ShellLength = 2, PortHeights = {{0}}, LevelStart = 50, TemperatureStart = 50, Q = 0);\n  Fabelica.Process.Measurements.TemperatureIndicator ti;\n  {INS}.SensorLag well(U = ti.PV, Order = {INS}.LagOrder.Second, T1 = 30, T2 = 5);\nequation\n  connect(tank.M[1], ti.Measure);\n  annotation(experiment(StopTime = 10, Interval = 1));\nend M;\n");
    let at = run_at(&src);
    assert!(at("tank.T", 0.0) == 50.0 && at("well.Y", 0.0) == 50.0 && (at("well.Y", 10.0) - 50.0).abs() < 1e-9, "{} {}", at("tank.T", 0.0), at("well.Y", 0.0));
}

/// The noise, Sigma 1 and Tc 1 s, an hour, drawn every Tc (as it comes) and every Tc/5: its
/// standard deviation 1 within 5 % either way (its white noise scaled by sqrt(1 - (Tc/Ts)*(1 -
/// e^(-Ts/Tc)))), its mean 0 within 0.1 (an hour's mean scatters by sqrt(2*Tc/3600) = 0.024).
/// Drawn every Tc/5 it is close to a first-order noise: its values Tc apart correlated by e^-1 =
/// 0.37, through a lag of 10 s sqrt(Tc/(Tc + 10)) = 0.30 of it left (drawn every Tc it holds more
/// of its slow part: 0.53 and 0.33). The same seed, the same noise to the last digit; another
/// seed, another noise, correlated with the first by less than 0.1. Sigma 0.5 and Tc 0.2 s: 0.5.
/// It starts at 0: Y at U.
#[test]
fn the_noise_has_its_sigma_and_repeats_by_its_seed() {
    let src = format!("model M\n  {INS}.Noise a(U = 0, Seed = 1);\n  {INS}.Noise b(U = 0, Seed = 1);\n  {INS}.Noise c(U = 0, Seed = 2);\n  {INS}.Noise d(U = 3, Sigma = 0.5, Tc = 0.2, Seed = 4);\n  {INS}.Noise e(U = 0, Seed = 1, Ts = 0.2);\n  {INS}.SensorLag f(U = e.Y, T1 = 10);\n  annotation(experiment(StopTime = 3600, Interval = 0.05));\nend M;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let (mean, sd) = time_stats("a.Y", id, 0.0);
    assert!((sd - 1.0).abs() < 0.05 && mean.abs() < 0.1, "a: mean {mean}, sd {sd}");
    for n in ["c.Y", "e.Y"] {
        let (mean, sd) = time_stats(n, id, 0.0);
        assert!((sd - 1.0).abs() < 0.05 && mean.abs() < 0.1, "{n}: mean {mean}, sd {sd}");
    }
    let (mean_d, sd_d) = time_stats("d.Y", id, 0.0);
    assert!((sd_d - 0.5).abs() < 0.025 && (mean_d - 3.0).abs() < 0.05, "d: mean {mean_d}, sd {sd_d}");
    let (_, sd_f) = time_stats("f.Y", id, 100.0);
    assert!((sd_f - (1f64 / 11.0).sqrt()).abs() < 0.03, "behind the lag: sd {sd_f}");
    // (every 0.05 s, the value then: the run records its events' instants too)
    let even = |n: &str| {
        let (x, y) = trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}"));
        let mut k = 0;
        (0..72000).map(|i| { while k + 1 < x.len() && x[k + 1] <= i as f64 * 0.05 + 1e-9 { k += 1; } y[k] }).collect::<Vec<f64>>()
    };
    let (a, b, c, d, e) = (even("a.Y"), even("b.Y"), even("c.Y"), even("d.Y"), even("e.Y"));
    assert!(a == b && a != c, "the same seed, the same noise");
    assert!(a[0] == 0.0 && d[0] == 3.0, "it starts at 0: {} {}", a[0], d[0]);
    let corr = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f64>() / (x.iter().map(|p| p * p).sum::<f64>() * y.iter().map(|q| q * q).sum::<f64>()).sqrt();
    assert!(corr(&a, &c).abs() < 0.1, "seeds 1 and 2 correlated by {}", corr(&a, &c));
    // (Tc = 1 s: 20 samples of 0.05 s)
    let lagged = corr(&e[..e.len() - 20], &e[20..]);
    assert!((lagged - (-1f64).exp()).abs() < 0.05, "correlated by {lagged} over Tc");
}

/// TemperatureTransmitter, a temperature loop through a thermowell and a transmitter. The feed valve at 25.5 % of
/// Kvs 1 passes 0.255/3600*sqrt(995.586*2e5/100) = 0.09995 kg/s into the tank's top at 1 bar;
/// warmed from 20 to 50 degC it takes 0.09995*4.184*30 = 12.546 kW, the heater's 0.3 kW a % at
/// the controller's 41.82 %: the tank stays at 50 degC. The transmitter sends 4 + 16*50/150 =
/// 9.333 mA, the PLC reads 50 (the code 1365 of 4095), the thermowell starts at the tank's 50. A
/// wire break from 600.5 to 660.5 s: 0 mA, Fault, the controller's output held from then until 2
/// s past it (662.5 s, the analog input has read the sound value): the heater stays at 12.546 kW,
/// the tank at 50 degC; after it the current is back. The same break with Y going to RangeLow:
/// held, and released with the PV of then, the controller goes on from 41.82 %, no jump. Not
/// held: it sees 0 degC from the reading at 601 s and heats with all 30 kW, and the tank (M =
/// level*0.1*995.586 kg) warms by (30 - 12.546)/0.4182*(1 - exp(-0.4182*t/(4.184*M))) in t = 59 s,
/// 1.81 K; it then swings below its set point, as the integral part has run up. A wire break from
/// the start: the transmitter has no good value, the PLC reads RangeLow (0), the controller holds
/// YStart, and released at 302.5 s goes on from there. A set point of 52 degC from the start:
/// through the thermowell (30 and 5 s) the tank overshoots it by 0.86 K, through a sensor of 1 s
/// by 0.32 K (the runs').
#[test]
fn temperature_transmitter_holds_its_heater_on_a_wire_break_and_overshoots_through_its_thermowell() {
    let breaking = |when: &str| EXAMPLES[21].1.lines().map(|l| if l.starts_with("  connect(TT730_BREAK, tt730.WireBreak)") { format!("  tt730.WireBreak = {when};") } else { l.to_string() }).collect::<Vec<_>>().join("\n");
    let broken = breaking("time > 600.5 and time < 660.5");
    assert!(broken.contains("tt730.WireBreak = time"));
    let at = run_at(&broken);
    let q0 = 0.255 / 3600.0 * (995.586f64 * 2e5 / 100.0).sqrt() * 4.184 * 30.0;
    assert!((at("v730.m_flow", 10.0) - 0.0999519).abs() < 1e-5 && (at("e730.Q", 0.0) - q0).abs() < 1e-3, "{} kg/s, {} kW (by hand {q0})", at("v730.m_flow", 10.0), at("e730.Q", 0.0));
    assert!((at("TT730_MA", 0.0) - (4.0 + 16.0 / 3.0)).abs() < 1e-6 && at("TT730_PV", 0.0) == 50.0 && at("te730.Y", 0.0) == 50.0, "{} mA, {} degC", at("TT730_MA", 0.0), at("TT730_PV", 0.0));
    for t in [600.0, 601.0, 630.0, 660.0, 661.0, 1799.0] {
        assert!((at("e730.Q", t) - q0).abs() < 1e-3 && (at("ti730.PV", t) - 50.0).abs() < 0.01, "at {t} s: {} kW, {} degC", at("e730.Q", t), at("ti730.PV", t));
    }
    assert_eq!([at("TT730_FAULT", 600.0), at("TT730_FAULT", 601.0), at("tic730.Hold", 630.0), at("TT730_MA", 630.0), at("TT730_FAULT", 660.0), at("TT730_FAULT", 661.0), at("tic730.Hold", 662.0), at("tic730.Hold", 663.0)], [0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0]);
    assert!((at("TT730_MA", 661.0) - (4.0 + 16.0 / 3.0)).abs() < 1e-3);
    let low = broken.replace("tt730(RangeLow = 0, RangeHigh = 150)", &format!("tt730(RangeLow = 0, RangeHigh = 150, FaultValue = {INS}.ValueOnFault.Low)"));
    assert!(low.contains("ValueOnFault.Low"));
    let at = run_at(&low);
    for t in [601.0, 630.0, 661.0, 662.5, 663.0, 700.0, 1799.0] {
        assert!((at("TIC730_Y", t) - 41.82).abs() < 0.01 && (at("ti730.PV", t) - 50.0).abs() < 0.01, "held through Low, released at 662.5 s: at {t} s {} %, {} degC", at("TIC730_Y", t), at("ti730.PV", t));
    }
    assert_eq!([at("TT730_PV", 630.0), at("TT730_PV", 661.0)], [0.0, 50.0]);
    let unheld = low.lines().filter(|l| !l.starts_with("  connect(hd730.Y, tic730.Hold)")).collect::<Vec<_>>().join("\n");
    assert!(unheld.len() < low.len());
    let at = run_at(&unheld);
    let mcp = at("t730.level", 601.0) * 0.1 * 995.586 * 4.184;
    let ua = 0.0999519 * 4.184;
    let rise = (30.0 - q0) / ua * (1.0 - (-ua * 59.0 / mcp).exp());
    assert!(at("e730.Q", 630.0) == 30.0 && ((at("ti730.PV", 660.0) - at("ti730.PV", 601.0)) - rise).abs() < 0.005, "{} K up in the break (by hand {rise})", at("ti730.PV", 660.0) - at("ti730.PV", 601.0));
    assert!((661..1200).any(|t| at("ti730.PV", t as f64) < 49.7), "it swings below after");
    let at = run_at(&breaking("time < 300.5"));
    assert_eq!([at("TT730_FAULT", 0.0), at("TT730_PV", 0.0), at("TT730_PV", 300.0), at("tic730.Hold", 302.0), at("tic730.Hold", 303.0), at("TT730_PV", 301.0)], [1.0, 0.0, 0.0, 1.0, 0.0, 50.0]);
    for t in [0.0, 300.0, 302.5, 303.0, 400.0, 1799.0] {
        assert!((at("TIC730_Y", t) - 41.82).abs() < 0.01 && (at("ti730.PV", t) - 50.0).abs() < 0.01, "a fault from the start: at {t} s {} %, {} degC", at("TIC730_Y", t), at("ti730.PV", t));
    }
    let peak = |src: &str| {
        let (id, _, _) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
        trace("ti730.PV", id, None).unwrap().unwrap().1.into_iter().fold(0.0, f64::max) - 52.0
    };
    let step = EXAMPLES[21].1.replace("TIC730_SP(start = 50", "TIC730_SP(start = 52");
    let well = peak(&step);
    let fast = peak(&step.replace(&format!("Order = {INS}.LagOrder.Second, T1 = 30, T2 = 5"), "T1 = 1"));
    assert!(well > 0.7 && fast < 0.4 && well > 2.0 * fast, "overshoot through the thermowell {well} K, through a fast sensor {fast} K");
}

/// The how-to's measurement chain (docs/how-to/measurement-chains.md) runs as it says: from 600.3
/// to 660.3 s the wire is broken (0 mA, Fault), the controller holds 41.82 % and the tank stays at
/// 50 degC; after it 4 + 16*50/150 = 9.333 mA again.
#[test]
fn the_measurement_chain_how_to_runs() {
    let doc = include_str!("../../../docs/how-to/measurement-chains.md");
    let src = doc.split("```modelica\n").nth(1).and_then(|r| r.split("```").next()).unwrap();
    assert!(src.contains("connect(tt.Fault, tic.Hold)") && src.contains("time > 600.3"));
    let at = run_at(src);
    assert_eq!([at("tt.Fault", 600.0), at("tt.Fault", 600.5), at("tic.Hold", 630.0), at("tt.Current", 630.0), at("tt.Fault", 661.0)], [0.0, 1.0, 1.0, 0.0, 0.0]);
    for t in [0.0, 600.0, 630.0, 661.0, 1799.0] {
        assert!((at("tic.Y", t) - 41.82).abs() < 0.01 && (at("tank.T", t) - 50.0).abs() < 0.01, "at {t} s: {} %, {} degC", at("tic.Y", t), at("tank.T", t));
    }
    assert!((at("tt.Current", 661.0) - (4.0 + 16.0 / 3.0)).abs() < 1e-3);
}

/// LevelControlNoisy, a level loop on noise. What the transmitter passes on less the level itself is the
/// noise, 10 mm (within 8 %: half an hour's scatters by some 3 %). The controller's output moves
/// with it by Kp = 200 % a m: without the filter 200*0.010 = 2.0 %; with it, its fast part at
/// least 200*0.010*sqrt(1/11) = 0.6 % (the filter's share of a first-order noise; drawn every Tc,
/// as here, it holds a little more of its slow part), and the loop's slow following of the
/// noise the same in both, so less than 0.4 of it all. The level stays at 1 m.
#[test]
fn level_control_noisy_filters_its_noisy_level() {
    let run = |src: &str| {
        let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
        assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
        (time_stats("LT735_PV - t735.level", id, 300.0).1, time_stats("LIC735_Y", id, 300.0).1, time_stats("t735.level", id, 300.0).0)
    };
    let (noise, filtered, level) = run(EXAMPLES[22].1);
    assert!((noise / 0.01 - 1.0).abs() < 0.08 && (level - 1.0).abs() < 0.002, "noise {noise} m, level {level} m");
    let bare = EXAMPLES[22].1.lines().map(|l| if l.starts_with("  connect(f735.Y, lic735.PV)") { "  connect(lt735.Y, lic735.PV);" } else { l }).collect::<Vec<_>>().join("\n");
    assert!(bare.contains("connect(lt735.Y, lic735.PV);"));
    let (_, unfiltered, _) = run(&bare);
    assert!((unfiltered / (200.0 * noise) - 1.0).abs() < 0.1 && filtered < 0.4 * unfiltered && filtered > 200.0 * noise * (1f64 / 11.0).sqrt(), "the valve moves by {filtered} % filtered, {unfiltered} % without");
}

const TH: &str = "Fabelica.Thermal";
const FI: &str = "Fabelica.Process.Fittings";

/// The heat loss, the wall and the room, each against a hand reckoning. Water of 0.1 m3 (99.56
/// kg, 416.55 kJ/K at 4.184 kJ/(kg.K)) at 50 degC losing UA = 100 W/K to 20 degC: Q = -UA*30 =
/// -3 kW at the start, and it cools exponentially with m*cp/UA = 4165.5 s, 20 + 30/e = 31.04
/// degC after it. The surroundings at 40 degC instead, and 2 kW passed on through Q_In: towards
/// 40 + 2/0.1 = 60 degC, Q 2 - 1 = 1 kW at the start. The wall, 100 kg of steel
/// (Cw = 50 kJ/K) between 2 kW and the same water, G = 500 W/K to it: its own time constant Cw/G
/// = 100 s, the water's Cc/G = 833 s; their difference settles with 1/(1/100 + 1/833) = 89.3 s
/// to P*Cc/(G*(Cw + Cc)) = 3.571 K, and both rise by P/(Cw + Cc) = 4.29 mK/s: the water at T0 +
/// P t/(Cw + Cc) - Cw/(Cw + Cc)*d(t), the wall d(t) above it. So the water lags: after 10 s the
/// wall is 0.38 K up, the water 2 mK (the heat off at 2500 s, before the water boils). The room,
/// C = 2000 kJ/K, UA = 100 W/K, from 10 degC: 2 kW at 0 degC outside hold it at 2/0.1 = 20 degC,
/// 0.5 kW of gains more at 25; it gets there with C/UA = 20000 s, 20 - 10/e = 16.32 and 25 -
/// 15/e = 19.48 degC after it. Behind a tank at 50 degC, the loss, the wall (its TemperatureStart
/// as the tank's) and a room on its temperature leave it at its start.
#[test]
fn the_heat_loss_the_wall_and_the_room_follow_their_time_constants() {
    let tank = |n: &str| format!("  Fabelica.Process.Vessels.StorageTank {n}(Volume = 0.2, ShellLength = 2, PortHeights = {{0}}, LevelStart = 50, TemperatureStart = 50);\n");
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n{}{}{}{}  {TH}.HeatLoss loss(UA = 100, TAmbient = 20, Q_In = 0);\n  {TH}.HeatLoss given(UA = 100, TAmbient = 40, Q_In = 2);\n  {TH}.WallCapacity wall(Mass = 100, cp = 0.5, UA_inner = 500, TemperatureStart = 50, Q_In = if time < 2500 then 2 else 0);\n  {TH}.Room room(C = 2000, UA = 100, TemperatureStart = 10, Q = 2, QGains = 0, TOutside = 0);\n  {TH}.Room gains(C = 2000, UA = 100, TemperatureStart = 10, Q = 2, QGains = 0.5, TOutside = 0);\n  Fabelica.Process.Measurements.TemperatureIndicator ti;\n  {TH}.Room behind(TOutside = ti.PV, Q = 0, QGains = 0);\nequation\n  connect(t1.M[1], loss.M);\n  connect(loss.Q, t1.Q);\n  connect(t2.M[1], given.M);\n  connect(given.Q, t2.Q);\n  connect(t3.M[1], wall.M);\n  connect(wall.Q, t3.Q);\n  connect(t4.M[1], ti.Measure);\n  annotation(experiment(StopTime = 20000, Interval = 10));\nend M;\n",
        tank("t1"), tank("t2"), tank("t3"), tank("t4").replace(");", ", Q = 0);"));
    let at = run_at(&src);
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    let cc = 0.1 * 995.586 * 4.184;
    let tau = cc / 0.1;
    near("loss.Q", 0.0, -3.0, 1e-9);
    near("given.Q", 0.0, 1.0, 1e-9);
    for t in [10.0, 600.0, 4170.0, 10000.0] {
        near("t1.T", t, 20.0 + 30.0 * (-t / tau).exp(), 1e-3);
        near("t2.T", t, 60.0 - 10.0 * (-t / tau).exp(), 1e-3);
    }
    let (cw, g, p) = (50.0, 0.5, 2.0);
    let (d, t2) = (p * cc / (g * (cw + cc)), cw * cc / (g * (cw + cc)));
    assert!((d - 3.571).abs() < 1e-3 && (t2 - 89.28).abs() < 0.01, "{d} K, {t2} s");
    for t in [10.0, 100.0, 600.0, 2000.0] {
        let dd = d * (1.0 - (-t / t2).exp());
        let water = 50.0 + p * t / (cw + cc) - cw / (cw + cc) * dd;
        near("t3.T", t, water, 1e-3);
        near("wall.T", t, water + dd, 1e-3);
    }
    assert!(at("wall.T", 10.0) - 50.0 > 0.37 && at("t3.T", 10.0) - 50.0 < 0.003, "the water lags the wall");
    for (n, rest) in [("room", 20.0), ("gains", 25.0)] {
        near(&format!("{n}.T"), 20000.0, rest - (rest - 10.0) / std::f64::consts::E, 1e-3);
    }
    assert!(at("t4.T", 0.0) == 50.0 && at("t3.T", 0.0) == 50.0 && at("wall.T", 0.0) == 50.0 && at("t1.T", 0.0) == 50.0 && (at("t4.T", 20000.0) - 50.0).abs() < 1e-9, "the tanks start at 50 degC: {} {} {}", at("t4.T", 0.0), at("t3.T", 0.0), at("wall.T", 0.0));
}

/// The radiator, Qn 2 kW at 75/65/20 degC, its 10 l in 4 cells, each giving Qn/4*(x/dTr)^1.3 on
/// its own excess x over the room: dTr = 48.570 K, so that at its nominal flow, 2/(4.184*10) =
/// 0.0478 kg/s of water at 75 degC, the cells settle at 72.251, 69.677, 67.264 and 65 degC: Qn,
/// the return at 65 (cell by cell, m*cp*(T[i-1] - T[i]) = its heat, by bisection). At half the
/// flow the chain ends at 57.638 degC: 1.7362 kW. Full of 45 degC water with 18 degC flowing in
/// at the nominal flow, its heat follows its water: Qn*(25/dTr)^1.3 = 0.8435 kW at first, and
/// once the cold water is through (its cells at 18.04 to 18.15 degC) it takes 0.0297 kW from the
/// room. Without flow, its water at x0 = dTr/2 gives Qn*0.5^1.3 = 0.8123 kW, EN 442's law at half
/// the excess, and cools by C*dx/dt = -Qn*(x/dTr)^n (C = 41.66 kJ/K): x = (x0^(1 - n) + (n -
/// 1)*Qn*t/(C*dTr^n))^(1/(1 - n)), 3.963 K and 0.0769 kW after 3000 s. The flow reversed, B to A:
/// Qn again, the return at A at 65 degC. Behind a tank at 50 degC as its room, the tank keeps
/// its start.
#[test]
fn the_radiator_gives_its_heat_after_en_442() {
    let flow = |n: &str, h: f64, m: f64, t: f64| format!("  Fabelica.Process.Net.FlowBoundary s{n}(Enthalpy = {h}, MassFlow = {m});\n  {TH}.Radiator {n}(TRoom = 20, TemperatureStart = {t});\n  Fabelica.Process.Net.PressureBoundary o{n}(Pressure = 1.0);\n");
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n{}{}{}{}{}{}  Fabelica.Process.Vessels.StorageTank tank(Volume = 0.2, ShellLength = 2, PortHeights = {{0}}, LevelStart = 50, TemperatureStart = 50, Q = 0);\n  Fabelica.Process.Measurements.TemperatureIndicator ti;\nequation\n{}  connect(srev.A, rev.B);\n  connect(rev.A, orev.A);\n  connect(tank.M[1], ti.Measure);\n  annotation(experiment(StopTime = 3000, Interval = 1));\nend M;\n",
        flow("full", 313.8, 0.0478011, 65.0), flow("half", 313.8, 0.0239006, 65.0), flow("cold", 4.184 * 18.0, 0.0478011, 45.0), flow("none", 313.8, 0.0, 48.57042280104578 / 2.0 + 20.0),
        flow("rev", 313.8, 0.0478011, 65.0), flow("room", 313.8, 0.0478011, 65.0).replace("TRoom = 20", "TRoom = ti.PV"),
        ["full", "half", "cold", "none", "room"].iter().map(|n| format!("  connect(s{n}.A, {n}.A);\n  connect({n}.B, o{n}.A);\n")).collect::<String>());
    let at = run_at(&src);
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    near("full.TSupply", 3000.0, 75.0, 1e-6);
    near("full.Q", 3000.0, 2.0, 1e-4);
    for (k, t) in [72.251, 69.677, 67.264, 65.0].iter().enumerate() {
        near(&format!("full.TCells[{}]", k + 1), 3000.0, *t, 2e-3);
    }
    near("full.T", 3000.0, 65.0, 1e-3);
    near("half.T", 3000.0, 57.638, 2e-3);
    near("half.Q", 3000.0, 1.7362, 1e-4);
    near("cold.Q", 0.0, 2.0 * (25.0 / 48.57042280104578f64).powf(1.3), 1e-4);
    near("cold.Q", 3000.0, -0.0297, 1e-4);
    near("cold.T", 3000.0, 18.149, 2e-3);
    near("none.Q", 0.0, 2.0 * 0.5f64.powf(1.3), 1e-4);
    let (c, dtr, x0): (f64, f64, f64) = (0.01 * 995.586 * 4.184, 48.57042280104578, 48.57042280104578 / 2.0);
    let x = (x0.powf(-0.3) + 0.3 * 2.0 * 3000.0 / (c * dtr.powf(1.3))).powf(-1.0 / 0.3);
    near("none.T", 3000.0, 20.0 + x, 2e-3);
    near("none.Q", 3000.0, 2.0 * (x / dtr).powf(1.3), 1e-4);
    assert!((x - 3.963).abs() < 1e-3, "{x} K");
    near("rev.Q", 3000.0, 2.0, 1e-4);
    near("rev.T", 3000.0, 65.0, 1e-3);
    near("rev.TCells[1]", 3000.0, 65.0, 1e-3);
    assert!(at("rev.m_flow", 3000.0) < -0.047, "B to A");
    assert!(at("tank.T", 0.0) == 50.0 && (at("tank.T", 3000.0) - 50.0).abs() < 1e-9 && at("room.Q", 0.0) > 0.0, "{}", at("tank.T", 0.0));
}

/// The combustion chamber: 1 kg/s of air at 20 degC takes 10 kW, so it leaves 10/(1*1.005) =
/// 9.95 K warmer (Q = m_flow*cp*dT, air's cp 1.005 kJ/(kg.K) near 25 degC). Its Kvs 300 passes
/// 1 kg/s at dp = 100*(3600/300)^2/rho, rho = (1 bar + dp)/(287.05*293.15) at its inlet: 0.109 bar.
#[test]
fn the_combustion_chamber_heats_its_gas_by_q() {
    let air = "redeclare package Medium = Modelica.Media.Air.DryAirNasa";
    let at = run_at(&format!("model M\n  inner Modelica.Fluid.System system;\n  Modelica.Fluid.Sources.MassFlowSource_T air({air}, m_flow = 1, T = 293.15, nPorts = 1);\n  {TH}.CombustionChamber cc(Kvs = 300, Q = 10);\n  Modelica.Fluid.Sources.Boundary_pT out({air}, p = 1e5, T = 293.15, nPorts = 1);\nequation\n  connect(air.ports[1], cc.A);\n  connect(cc.B, out.ports[1]);\n  annotation(experiment(StopTime = 5, Interval = 0.01));\nend M;\n"));
    assert!((at("cc.T", 5.0) - (20.0 + 10.0 / 1.005)).abs() < 0.01 && at("cc.m_flow", 5.0) == 1.0, "{} degC", at("cc.T", 5.0));
    let dp = at("cc.dP", 5.0) * 1e5;
    assert!((dp / (100.0 * 12f64.powi(2) * 287.05 * 293.15 / (1e5 + dp)) - 1.0).abs() < 1e-3 && (dp - 10925.0).abs() < 15.0, "{dp} Pa");
}

/// HotWaterStorage overnight: 475 l of water (472.9 kg, Cc = 1978.6 kJ/K) and the wall's 60 kJ/K at 60 degC
/// lose 3 W/K to 15 degC, through the wall (G = 1.2 kW/K to the water): UA*G/(UA + G) = 2.9925
/// W/K from the water. After 12 h: 15 + 45*e^(-43200*2.9925/2038630) = 57.235 degC, 2.8 K lost;
/// 0.135 kW at the start. Both cooling alike, the wall stays Loss*Cc/(G*(Cc + Cw)) = 0.10 K below
/// the water; with the heating band at 6 kW (an hour) it runs ahead by (P - Loss)*Cc/(G*(Cc + Cw))
/// = 4.71 K.
#[test]
fn hot_water_storage_cools_overnight_through_its_wall() {
    let at = run_at(EXAMPLES[23].1);
    let (cc, cw, ua, g): (f64, f64, f64, f64) = (0.475 * 995.586 * 4.184, 60.0, 0.003, 1.2);
    let night = 15.0 + 45.0 * (-43200.0 * ua * g / (ua + g) / (cc + cw)).exp();
    assert!((at("TI750_PV", 43200.0) - night).abs() < 5e-3 && (night - 57.235).abs() < 1e-3, "{} degC (by hand {night})", at("TI750_PV", 43200.0));
    assert!((at("l750.Loss", 0.0) - 0.135).abs() < 1e-9 && (at("TI750_PV", 43200.0) - at("w750.T", 43200.0) - at("l750.Loss", 43200.0) * cc / (g * (cc + cw))).abs() < 1e-3, "the wall {} K below", at("TI750_PV", 43200.0) - at("w750.T", 43200.0));
    let at = run_at(&EXAMPLES[23].1.replace("E750_Q(start = 0", "E750_Q(start = 6").replace("StopTime = 43200", "StopTime = 3600"));
    let ahead = (6.0 - at("l750.Loss", 3600.0)) * cc / (g * (cc + cw));
    assert!((at("w750.T", 3600.0) - at("TI750_PV", 3600.0) - ahead).abs() < 2e-3 && (ahead - 4.71).abs() < 0.01, "the wall {} K ahead (by hand {ahead})", at("w750.T", 3600.0) - at("TI750_PV", 3600.0));
}

/// HotWaterStorage heated by its band, run to 1800 s, its snapshot taken there, and run on from it to 3600 s,
/// ends where a run of 3600 s in one goes: the wall's temperature a state, restored with the
/// water's (a wall whose start was taken at initial() lost its 4.7 K over the water, 280 kJ).
#[test]
fn hot_water_storage_goes_on_from_a_snapshot_as_without_one() {
    let heated = EXAMPLES[23].1.replace("E750_Q(start = 0", "E750_Q(start = 6");
    let until = |t: &str| heated.replace("StopTime = 43200", &format!("StopTime = {t}"));
    let at = run_at(&until("3600"));
    let (wall, water) = (at("w750.T", 3600.0), at("TI750_PV", 3600.0));
    let (id, _, log) = simulate(&load(&until("1800"))).unwrap_or_else(|e| panic!("{e}"));
    let snap = snapshot(id).unwrap_or_else(|| panic!("no snapshot: {log:?}"));
    assert!(snap.t == 1800.0 && snap.values.iter().any(|v| v.0 == "w750.T" && v.1 - 60.0 > 5.0), "{:?}", snap.values.iter().find(|v| v.0 == "w750.T"));
    let (end, ended) = std::sync::mpsc::channel();
    let st = start(&load(&until("3600")), None, &[], 0.0, false, Some(snap), move |t| if t.done { void(end.send(t)) }).unwrap();
    let last = ended.recv().unwrap();
    let on = |n: &str| { let (t, v) = trace(n, st.id, None).unwrap().unwrap(); (t[0], *v.last().unwrap()) };
    assert!(last.t == 3600.0 && on("w750.T").0 == 1800.0, "{:?}", last.error);
    assert!((on("w750.T").1 - wall).abs() < 2e-3 && (on("TI750_PV").1 - water).abs() < 2e-3 && wall - water > 4.0, "on from the snapshot: the wall {} and the water {} degC, in one run {wall} and {water}", on("w750.T").1, on("TI750_PV").1);
}

/// RoomHeating: the heating curve asks for 50.4 degC at 0 degC outside, 67 + (50.4 - 67)*5/15 = 61.47
/// at -10 degC, 30.3 at 15 and, in mild weather, 22.9 degC at 19 (the radiator then 2 to 3 K
/// above the room, where its cells' slope runs out to 0), and the controller holds the flow
/// there. After a day (C/UA = 3.7 h) the room is at rest: UA*(T - TOutside) = Q, the radiator's
/// heat; the radiator's balance m*cp*(flow - return) = Q, and so is the boiler's, its water in
/// less what goes back: the valve's flow times (75 degC - the return). The curve was laid out
/// for 20 degC in the room (the loop's 0.24 kg/s through the radiator's 6 kW in 4 cells): it is
/// within 0.1 K of it at each.
#[test]
fn room_heating_heats_its_room_by_the_heating_curve() {
    for (outside, flow) in [(0.0, 50.4), (-10.0, 67.0 - 16.6 / 3.0), (15.0, 30.3), (19.0, 22.9)] {
        let at = run_at(&EXAMPLES[24].1.replace("TO755(start = 0", &format!("TO755(start = {outside}")));
        let end = |n: &str| at(n, 86400.0);
        let (q, back) = (end("r755.Q"), end("r755.T"));
        assert!((end("TT755_PV") - flow).abs() < 0.01 && (end("fy755.Y") - flow).abs() < 1e-6, "{outside} degC: the flow at {}", end("TT755_PV"));
        assert!((0.15 * (end("rm755.T") - outside) / q - 1.0).abs() < 2e-3 && (end("rm755.T") - 20.0).abs() < 0.1, "{outside} degC: the room at {} degC, {q} kW", end("rm755.T"));
        assert!((end("r755.m_flow") * 4.184 * (flow - back) / q - 1.0).abs() < 2e-3 && (end("v755.m_flow") * 4.184 * (75.0 - back) / q - 1.0).abs() < 1e-2, "{outside} degC: {q} kW, the return at {back} degC, the boiler's {} kW", end("v755.m_flow") * 4.184 * (75.0 - back));
    }
}

/// The long pipe, by hand. A step of 60 K into 100 m of DN 100 at 2 kg/s, without a loss: its
/// 0.7854 m3 (781.9 kg) take tau = 390.97 s through it, and its 50 cells are 50 mixed tanks in a
/// row, so its outlet follows Erlang's distribution, 1 - e^-x*sum(x^k/k!, k < 50), x = 50*t/tau:
/// 51.128 degC at tau, the step's 50 % point at 0.9933 tau, within 1 % of tau. 1000 m of DN 50 at
/// 1 kg/s, 2 W/(m.K) to 0 degC, from 80 degC: at rest T(x) = 80*e^(-2*x/4184), 62.993 degC
/// halfway and 49.601 at its end, and it loses 4.184*(80 - 49.601) = 127.19 kW; the flow
/// reversed, the same from B (TP mirrored). Its pressure loss a Pipe's (its cells' own below 1
/// Pa). A slow flow, 0.005 kg/s through 30 m of DN 25 at 0.5 W/(m.K): the same law, 80*e^(-15/20.92)
/// = 39.057 degC (what stands behind its outlet, at 20 degC, does not come in: a cell's mean blends
/// the two sides only below a tenth of G/cp, 3.6e-6 kg/s). Without flow, 100 m of DN 100 at 80 degC
/// through 1 W/(m.K) to 20 degC: 20 + 60*e^(-t*UA*L/(m*cp)) (32716 s), 69.946 degC after 6000 s,
/// TP[1] its first cell's water and TransportTime its cap, a day. A tank at 50 degC draining
/// through 50 m of DN 50 whose TAmbient is the tank's temperature: once the line's 20 degC water is
/// through, it gives 50 degC and loses nothing. A gas in it stops the run, naming it.
#[test]
fn the_long_pipe_delays_and_loses_heat_as_by_hand() {
    let w = "redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater";
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n  Modelica.Blocks.Sources.Step step(height = 60, offset = 293.15, startTime = 10);\n  Modelica.Fluid.Sources.MassFlowSource_T s({w}, use_T_in = true, m_flow = 2, nPorts = 1);\n  {FI}.LongPipe p(UAPerMetre = 0, TAmbient = 20);\n  Fabelica.Process.Net.PressureBoundary op;\n{}{}  Modelica.Fluid.Sources.MassFlowSource_T sref({w}, m_flow = 1, T = 353.15, nPorts = 1);\n  {FI}.Pipe ref(Length = 1000, Diameter = 50);\n  Fabelica.Process.Net.PressureBoundary oref;\n  Modelica.Fluid.Sources.MassFlowSource_T slow({w}, m_flow = 0.005, T = 353.15, nPorts = 1);\n  {FI}.LongPipe low(Length = 30, Diameter = 25, UAPerMetre = 0.5, TAmbient = 0, TemperatureStart = 80);\n  Fabelica.Process.Net.PressureBoundary olow;\n  Fabelica.Process.Net.PressureBoundary a;\n  {FI}.LongPipe still(UAPerMetre = 1, TAmbient = 20, TemperatureStart = 80);\n  Fabelica.Process.Net.PressureBoundary b;\n  Fabelica.Process.Vessels.StorageTank tank(Volume = 2, ShellLength = 2, PortHeights = {{0}}, LevelStart = 50, TemperatureStart = 50, Q = 0);\n  Fabelica.Process.Measurements.TemperatureIndicator ti;\n  {FI}.LongPipe drain(Length = 50, Diameter = 50, TAmbient = ti.PV);\n  Fabelica.Process.Net.PressureBoundary od;\nequation\n  connect(step.y, s.T_in);\n  connect(s.ports[1], p.A);\n  connect(p.B, op.A);\n  connect(sf.ports[1], f.A);\n  connect(f.B, of.A);\n  connect(sr.ports[1], r.B);\n  connect(r.A, orev.A);\n  connect(sref.ports[1], ref.A);\n  connect(ref.B, oref.A);\n  connect(slow.ports[1], low.A);\n  connect(low.B, olow.A);\n  connect(a.A, still.A);\n  connect(still.B, b.A);\n  connect(tank.M[1], ti.Measure);\n  connect(tank.N[1], drain.A);\n  connect(drain.B, od.A);\n  annotation(experiment(StopTime = 8000, Interval = 1));\nend M;\n",
        ["f", "r"].iter().map(|n| format!("  Modelica.Fluid.Sources.MassFlowSource_T s{n}({w}, m_flow = 1, T = 353.15, nPorts = 1);\n  {FI}.LongPipe {n}(Length = 1000, Diameter = 50, UAPerMetre = 2, TAmbient = 0, TemperatureStart = 80);\n")).collect::<String>(),
        "  Fabelica.Process.Net.PressureBoundary of;\n  Fabelica.Process.Net.PressureBoundary orev;\n");
    let (id, _, log) = simulate(&load(&src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let series = |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}"));
    let at = |n: &str, t: f64| { let (x, y) = series(n); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    // (the step: Erlang's distribution of 50 cells)
    let tau = std::f64::consts::PI / 4.0 * 0.01 * 100.0 * 995.586 / 2.0;
    let erlang = |x: f64| { let (mut s, mut t) = (0.0, 1.0); for k in 0..50 { s += t; t *= x / (k + 1) as f64; } 1.0 - (-x).exp() * s };
    assert!((at("p.TransportTime", 0.0) / tau - 1.0).abs() < 1e-9 && (tau - 390.97).abs() < 0.01, "{} s", at("p.TransportTime", 0.0));
    for t in [300.0, 401.0, 500.0] {
        near("p.T", t, 20.0 + 60.0 * erlang(50.0 * (t - 10.0) / tau), 2e-3);
    }
    assert!((20.0 + 60.0 * erlang(50.0) - 51.128).abs() < 1e-3);
    let (x, y) = series("p.T");
    let k = y.iter().position(|v| *v >= 50.0).unwrap();
    let half = x[k - 1] + (50.0 - y[k - 1]) / (y[k] - y[k - 1]) * (x[k] - x[k - 1]) - 10.0;
    assert!((half / tau - 0.9933).abs() < 1e-3 && (half / tau - 1.0).abs() < 0.01, "the step's 50 % point {half} s after it, tau {tau} s");
    // (the loss along it: the exponential at rest, either way, and for a slow flow)
    for k in [1usize, 11, 26, 51] {
        let x = (k - 1) as f64 * 20.0;
        near(&format!("f.TP[{k}]"), 8000.0, 80.0 * (-2.0 * x / 4184.0).exp(), 1e-3);
        near(&format!("r.TP[{}]", 52 - k), 8000.0, at(&format!("f.TP[{k}]"), 8000.0), 1e-6);
    }
    near("f.T", 8000.0, 49.601, 1e-3);
    near("r.T", 8000.0, at("f.T", 8000.0), 1e-6);
    near("f.Loss", 8000.0, 4.184 * (80.0 - at("f.T", 8000.0)), 1e-4);
    assert!(at("f.m_flow", 8000.0) == 1.0 && at("r.m_flow", 8000.0) == -1.0 && (at("r.Loss", 8000.0) - at("f.Loss", 8000.0)).abs() < 1e-6, "{}", at("r.m_flow", 8000.0));
    assert!((at("f.dP", 0.0) * 1e5 - (at("ref.A.p", 0.0) - 1e5)).abs() < 1.0 && at("f.dP", 0.0) > 0.5, "{} bar, a Pipe's {} bar", at("f.dP", 0.0), (at("ref.A.p", 0.0) - 1e5) / 1e5);
    let slow = 80.0 * (-15.0f64 / (0.005 * 4184.0)).exp();
    assert!((slow - 39.057).abs() < 1e-3);
    near("low.T", 8000.0, slow, 1e-3);
    near("low.Loss", 8000.0, 0.005 * 4.184 * (80.0 - at("low.T", 8000.0)), 1e-5);
    // (without flow: each cell cools by itself)
    let tc = std::f64::consts::PI / 4.0 * 0.01 * 100.0 * 995.586 * 4184.0 / 100.0;
    assert!(at("still.m_flow", 6000.0).abs() < 1e-12 && (tc - 32716.0).abs() < 1.0, "{} kg/s", at("still.m_flow", 6000.0));
    for t in [1000.0, 6000.0] {
        near("still.T", t, 20.0 + 60.0 * (-t / tc).exp(), 1e-6);
        near("still.TP[1]", t, at("still.T", t), 1e-9);
    }
    near("still.T", 6000.0, 69.946, 1e-3);
    near("still.TransportTime", 6000.0, 86400.0, 1e-6);
    // (behind a tank: what the tank gives, once the line's own water is through, and no loss)
    assert!(at("tank.T", 0.0) == 50.0 && at("drain.T", 0.0) == 20.0 && at("drain.m_flow", 0.0) > 1.0, "{} kg/s", at("drain.m_flow", 0.0));
    for t in [600.0, 8000.0] {
        near("drain.T", t, 50.0, 1e-3);
        near("drain.Loss", t, 0.0, 1e-5);
    }
    let gas = "model G\n  inner Modelica.Fluid.System system;\n  Modelica.Fluid.Sources.MassFlowSource_T s(redeclare package Medium = Modelica.Media.Air.DryAirNasa, m_flow = 0.1, T = 353.15, nPorts = 1);\n  Fabelica.Process.Fittings.LongPipe duct(redeclare package Medium = Modelica.Media.Air.DryAirNasa, TAmbient = 20);\n  Modelica.Fluid.Sources.Boundary_pT o(redeclare package Medium = Modelica.Media.Air.DryAirNasa, p = 1e5, T = 293.15, nPorts = 1);\nequation\n  connect(s.ports[1], duct.A);\n  connect(duct.B, o.ports[1]);\n  annotation(experiment(StopTime = 1, Interval = 0.1));\nend G;\n";
    let said = match simulate(&load(gas)) { Err(e) => e, Ok((_, _, log)) => log.join("\n") };
    assert!(said.contains("G.duct: a LongPipe holds a liquid"), "{said}");
}

/// DistrictHeatingLine at the consumer's design flow, 0.483 kg/s: 300 m of DN 50, 586.4 kg of water, take
/// TD770 = 1214 s. Started cold (40 degC, the ground at 10 degC), for half of that the consumer
/// sees nothing of the plant: its water cools as a line standing would, 10 +
/// 30*e^(-t*UA*L/(m*cp)) (69 W/K: 35561 s), 39.581 degC at 500 s. TIC772, at the consumer,
/// winds up through the dead time (past 75 degC) and after 8 h holds 70 degC there, the plant at
/// 10 + (T772 - 10)*e^(UA*L/(m_flow*cp)), 72.08 degC: the line's loss made up. At the least flow
/// (25 %: 0.244 kg/s, 40 min) its oscillation dies away, hour by hour, within 0.05 K in the
/// eighth. TIC771, at the plant, holds 70 degC there within minutes, and the consumer gets 10 +
/// 60*e^(-UA*L/(m_flow*cp)) = 67.986. Switched from TIC772 to TIC771 after 3 h and back after 4 h,
/// the boiler's power goes on without a jump, the plant within 0.05 K of 70 degC 5 min later.
#[test]
fn district_heating_line_holds_its_far_end_through_the_line_s_dead_time() {
    let (m, ua) = (300.0 * std::f64::consts::PI / 4.0 * 0.0025 * 995.586, 0.23 * 300.0);
    let run = |src: &str| {
        let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
        assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
        let series = move |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}"));
        // (the largest deviation of the consumer's temperature from 70 degC, each hour)
        let (t, y) = series("TT772_PV");
        let hours: Vec<f64> = (0..8).map(|h| t.iter().zip(&y).filter(|(t, _)| **t >= h as f64 * 3600.0 && **t <= (h + 1) as f64 * 3600.0).map(|(_, y)| (y - 70.0).abs()).fold(0.0, f64::max)).collect();
        (move |n: &str, t: f64| { let (x, y) = series(n); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] }, hours)
    };
    let ex = EXAMPLES[25].1;
    let (at, hours) = run(ex);
    let flow = at("line.m_flow", 28800.0);
    assert!((at("TD770", 28800.0) - m / flow).abs() < 1e-6 && (m / flow - 1214.2).abs() < 0.1, "{} s", at("TD770", 28800.0));
    let cold = 10.0 + 30.0 * (-500.0 * ua / (m * 4184.0)).exp();
    assert!((at("TT772_PV", 500.0) - cold).abs() < 1e-3 && (cold - 39.581).abs() < 1e-3 && at("TT771_PV", 500.0) > 70.0, "at 500 s: {} degC at the consumer, {} at the plant", at("TT772_PV", 500.0), at("TT771_PV", 500.0));
    let e = (ua / (flow * 4184.0)).exp();
    let (plant, far) = (at("TT771_PV", 28800.0), at("TT772_PV", 28800.0));
    assert!((far - 70.0).abs() < 0.05 && (plant - (10.0 + (far - 10.0) * e)).abs() < 0.02 && (10.0 + 60.0 * e - 72.084).abs() < 1e-3 && at("TT772_PV", 2310.0) > 75.0 && hours[7] < 0.05, "the consumer at {far}, the plant at {plant} degC; {hours:?}");
    let (_, hours) = run(&ex.replace("V772_Y(start = 50", "V772_Y(start = 25"));
    assert!(hours[7] < 0.05 && hours[7] < hours[6] / 2.0 && hours[6] < hours[5] && hours[5] < hours[4], "at the least flow, each hour: {hours:?}");
    let (at, _) = run(&ex.replace("TIC770_FAR(start = true", "TIC770_FAR(start = false"));
    let (plant, far) = (at("TT771_PV", 28800.0), at("TT772_PV", 28800.0));
    assert!((at("TT771_PV", 600.0) - 70.0).abs() < 0.02 && (plant - 70.0).abs() < 1e-3 && (far - (10.0 + (plant - 10.0) / e)).abs() < 1e-3 && (10.0 + 60.0 / e - 67.986).abs() < 1e-3, "the plant at {plant} ({} at 600 s), the consumer at {far} degC", at("TT771_PV", 600.0));
    assert!((at("line.Loss", 28800.0) / (flow * 4.184 * (plant - far)) - 1.0).abs() < 1e-4, "{} kW", at("line.Loss", 28800.0));
    // (switched: TIC770_FAR given by the time, its value every half second)
    let (at, _) = run(&ex.replace("Fabelica.Interfaces.BooleanInput TIC770_FAR(start = true)", "Fabelica.Interfaces.BooleanOutput TIC770_FAR = time < 10800 or time > 14400").replace("Interval = 10,", "Interval = 0.5,"));
    for t in [10800.0, 14400.0] {
        let (before, after) = (at("sw770.y", t - 0.5), at("sw770.y", t + 0.5));
        assert!((after - before).abs() < 0.1 && at("tic771.Y", t - 0.5) == before && at("tic772.Y", t - 0.5) == before, "at {t} s: {before} % before, {after} % after");
    }
    assert!((at("TT771_PV", 11100.0) - 70.0).abs() < 0.05 && at("TT771_PV", 10799.0) > 72.0, "the plant at {} degC 5 min after the switch", at("TT771_PV", 11100.0));
}

/// A run's series of n, for a test that reads more than single values.
fn series_of(id: u64) -> impl Fn(&str) -> (Vec<f64>, Vec<f64>) {
    move |n: &str| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}"))
}

/// The check valve, by hand (Kvs 10, OpeningPressure 0.05 bar, OpeningBand 0.05 bar; water at
/// 995.586 kg/m3). 0.5 bar forwards, fully open: Kvs/3600*sqrt(rho*dp/100) = 1.95985 kg/s;
/// 0.5 bar backwards, its leak Kv0 (1e-6): 1.96e-7 kg/s against it, and so for one opening at 0
/// bar. Its inlet ramped from 1.0 to 1.2 bar in 1000 s over an outlet at 1 bar: shut up to 0.05
/// bar (250 s) and at it, half open at 0.075 bar (375 s: Kv 5, 0.37952 kg/s), fully open from
/// 0.1 bar (1.23952 kg/s at 0.2); IsOpen on once, at 5 % ((x - 0.02)/0.96 = 0.05: x = 0.068 of
/// the band, 267 s), and never off again: it does not chatter, and the run ends. A stopped pump
/// between a tank 1.5 m full at 50 degC (its head 14645 Pa) and a tank whose inlet lies above its
/// level: a check valve opening at 0.2 bar holds it (its leak, 1.0607e-7 kg/s; the tank's level
/// stays), where a StopValve, a check valve without a spring, lets the head through (0.36 kg/s).
/// The tank keeps its start.
#[test]
fn the_check_valve_opens_at_its_spring_and_holds_a_stopped_pump() {
    let src = r#"model M
  inner Modelica.Fluid.System system;
  Fabelica.Process.Net.PressureBoundary hi1(Pressure = 1.5);
  Fabelica.Process.Valves.CheckValve fwd;
  Fabelica.Process.Net.PressureBoundary lo1(Pressure = 1.0);
  Fabelica.Process.Net.PressureBoundary lo2(Pressure = 1.0);
  Fabelica.Process.Valves.CheckValve back;
  Fabelica.Process.Net.PressureBoundary hi2(Pressure = 1.5);
  Fabelica.Process.Net.PressureBoundary lo4(Pressure = 1.0);
  Fabelica.Process.Valves.CheckValve zero(OpeningPressure = 0);
  Fabelica.Process.Net.PressureBoundary hi4(Pressure = 1.5);
  Modelica.Blocks.Sources.Ramp pr(height = 0.2e5, duration = 1000, offset = 1e5);
  Modelica.Fluid.Sources.Boundary_pT src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, use_p_in = true, T = 293.15, nPorts = 1);
  Fabelica.Process.Valves.CheckValve ramp;
  Fabelica.Process.Net.PressureBoundary lo3(Pressure = 1.0);
  Fabelica.Process.Vessels.StorageTank t1(Volume = 2, ShellLength = 2, PortHeights = {0}, LevelStart = 75, TemperatureStart = 50, Q = 0);
  Fabelica.Process.Pumps.Pump p1(Speed = 0);
  Fabelica.Process.Valves.CheckValve held(OpeningPressure = 0.2);
  Fabelica.Process.Vessels.StorageTank t2(Volume = 2, ShellLength = 2, PortHeights = {1.9}, LevelStart = 10, Q = 0);
  Fabelica.Process.Vessels.StorageTank t3(Volume = 2, ShellLength = 2, PortHeights = {0}, LevelStart = 75, Q = 0);
  Fabelica.Process.Pumps.Pump p3(Speed = 0);
  Fabelica.Process.Valves.StopValve plain;
  Fabelica.Process.Vessels.StorageTank t4(Volume = 2, ShellLength = 2, PortHeights = {1.9}, LevelStart = 10, Q = 0);
equation
  connect(hi1.A, fwd.A);
  connect(fwd.B, lo1.A);
  connect(lo2.A, back.A);
  connect(back.B, hi2.A);
  connect(lo4.A, zero.A);
  connect(zero.B, hi4.A);
  connect(pr.y, src.p_in);
  connect(src.ports[1], ramp.A);
  connect(ramp.B, lo3.A);
  connect(t1.N[1], p1.A);
  connect(p1.B, held.A);
  connect(held.B, t2.N[1]);
  connect(t3.N[1], p3.A);
  connect(p3.B, plain.A);
  connect(plain.B, t4.N[1]);
  annotation(experiment(StopTime = 1000, Interval = 0.5));
end M;
"#;
    let (id, _, log) = simulate(&load(src)).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let series = series_of(id);
    let at = |n: &str, t: f64| { let (x, y) = series(n); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    let flow = |kv: f64, dp: f64| kv / 3600.0 * (995.586 * dp / 100.0).sqrt();
    near("fwd.m_flow", 1000.0, flow(10.0, 0.5e5), 1e-4);
    near("back.m_flow", 1000.0, -flow(1e-6, 0.5e5), 1e-10);
    near("zero.m_flow", 1000.0, -flow(1e-6, 0.5e5), 1e-10);
    assert!((flow(10.0, 0.5e5) - 1.95985).abs() < 1e-5);
    near("ramp.Opening", 200.0, 0.0, 1e-12);
    near("ramp.Opening", 250.0, 0.0, 1e-12);
    near("ramp.Opening", 375.0, 50.0, 1e-6);
    near("ramp.m_flow", 375.0, flow(5.0, 0.075e5), 1e-4);
    near("ramp.Opening", 500.0, 100.0, 1e-9);
    near("ramp.m_flow", 1000.0, flow(10.0, 0.2e5), 1e-4);
    let (t, open) = series("ramp.IsOpen");
    let switched: Vec<f64> = (1..t.len()).filter(|&k| open[k] != open[k - 1]).map(|k| t[k]).collect();
    assert!(switched.len() == 1 && (switched[0] - 267.0).abs() <= 0.5 && *t.last().unwrap() == 1000.0, "IsOpen switched at {switched:?}");
    near("held.m_flow", 1000.0, flow(1e-6, 995.586 * 9.80665 * 1.5), 1e-10);
    near("t2.level", 1000.0, 0.2, 1e-6);
    assert!(at("t1.T", 0.0) == 50.0 && (at("t1.T", 1000.0) - 50.0).abs() < 1e-9 && (at("t1.level", 1000.0) - 1.5).abs() < 1e-6, "{} degC", at("t1.T", 0.0));
    assert!(at("plain.m_flow", 0.0) > 0.3 && at("t4.level", 1000.0) > 0.5, "a StopValve passes {} kg/s", at("plain.m_flow", 0.0));
}

/// The pressure reducer from 6 bar, SetPressure 3 bar, ProportionalBand 0.5 bar, Kvs 10, by
/// hand: its outlet at p, x = (3 - p)/0.5 of the band, it is (x - 0.02)/0.96 open (its rounded
/// corners inside the band) and passes 10*that/3600*sqrt(rho*(6 - p)*1000): drawn on by 0.91500
/// kg/s its outlet is at 2.9 bar (18.75 % open), by 2.49832 at 2.75 (half), by 4.15241 at 2.6
/// (81.25 %). Drawing 6 kg/s it is fully open (below 2.5 bar): 6 - (6*3600/10)^2*100/rho Pa =
/// 1.31371 bar. Its SetPressure a signal, 3 then 3.5 bar: at 2.49832 kg/s 2.75, then 3.23003 bar
/// (by the same law about 3.5). At its set pressure it is shut: its leak Kv0 (1e-8) alone, 4.6e-9
/// kg/s on 3 bar. Behind a tank at 50 degC (whose 1.15 bar it cannot hold up: fully open) the
/// tank keeps its start.
#[test]
fn the_pressure_reducer_holds_its_outlet_within_its_band() {
    let reducer = |n: usize, draw: f64, set: &str| format!("  Fabelica.Process.Net.PressureBoundary a{n}(Pressure = 6);\n  Fabelica.Process.Valves.PressureReducer r{n}(SetPressure = {set});\n  Fabelica.Process.Net.FlowBoundary d{n}(MassFlow = -{draw});\n");
    let draw = |p: f64| 10.0 * ((3.0 - p) / 0.5 - 0.02) / 0.96 / 3600.0 * (995.586 * (6.0 - p) * 1000.0).sqrt();
    let src = format!("model M\n  inner Modelica.Fluid.System system;\n{}{}{}{}{}  Fabelica.Process.Net.PressureBoundary a7(Pressure = 6);\n  Fabelica.Process.Valves.PressureReducer r7(SetPressure = 3);\n  Fabelica.Process.Net.PressureBoundary b7(Pressure = 3);\n  Fabelica.Process.Vessels.StorageTank tank(Volume = 2, ShellLength = 2, PortHeights = {{0}}, LevelStart = 75, TemperatureStart = 50, Q = 0);\n  Fabelica.Process.Valves.PressureReducer rt(SetPressure = 3);\n  Fabelica.Process.Valves.Valve vt(Kvs = 1, Position = 100);\n  Fabelica.Process.Net.PressureBoundary ot(Pressure = 1);\nequation\n{}  connect(a7.A, r7.A);\n  connect(r7.B, b7.A);\n  connect(tank.N[1], rt.A);\n  connect(rt.B, vt.A);\n  connect(vt.B, ot.A);\n  annotation(experiment(StopTime = 10, Interval = 0.5));\nend M;\n",
        reducer(1, draw(2.9), "3"), reducer(2, draw(2.75), "3"), reducer(3, draw(2.6), "3"), reducer(4, 6.0, "3"), reducer(6, draw(2.75), "if time < 5 then 3 else 3.5"),
        [1, 2, 3, 4, 6].iter().map(|n| format!("  connect(a{n}.A, r{n}.A);\n  connect(r{n}.B, d{n}.A);\n")).collect::<String>());
    assert!((draw(2.9) - 0.91500).abs() < 1e-5 && (draw(2.75) - 2.49832).abs() < 1e-5 && (draw(2.6) - 4.15241).abs() < 1e-5);
    let at = run_at(&src);
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    for (n, out, open) in [(1, 2.9, 18.75), (2, 2.75, 50.0), (3, 2.6, 81.25)] {
        near(&format!("r{n}.PressureOut"), 10.0, out, 1e-6);
        near(&format!("r{n}.Opening"), 10.0, open, 1e-4);
    }
    near("r4.PressureOut", 10.0, 6.0 - (6.0f64 * 360.0).powi(2) * 100.0 / 995.586 / 1e5, 1e-6);
    near("r4.Opening", 10.0, 100.0, 1e-9);
    assert!((at("r4.PressureOut", 10.0) - 1.31371).abs() < 1e-5);
    near("r6.PressureOut", 4.5, 2.75, 1e-6);
    near("r6.PressureOut", 10.0, 3.23003, 1e-5);
    near("r7.Opening", 10.0, 0.0, 1e-12);
    near("r7.m_flow", 10.0, 1e-8 / 3600.0 * (995.586f64 * 3000.0).sqrt(), 1e-13);
    assert!(at("tank.T", 0.0) == 50.0 && (at("tank.T", 10.0) - 50.0).abs() < 1e-9 && at("rt.Opening", 10.0) == 100.0, "{} degC", at("tank.T", 0.0));
}

/// The filter (Kvs 20, Kv0 1e-6) passing 2 kg/s: clean, 100*(2*3600/20)^2/rho Pa = 0.13017
/// bar. Clogging by 0.5 per m3, after V = 2*t/rho m3 it is 1 - e^(-0.5*V) clogged, its Kv Kv0 +
/// (Kvs - Kv0)*(1 - Clogging) and its pressure loss about e^(2*0.5*V) times the clean one: 0.26017
/// and 0.23783 bar at 300 s, 0.45265 and 0.43450 bar at 600 s. Clean rises at 600.5 s: within the
/// second after it its dirt falls to e^-20 of itself, and from 601.5 s it clogs anew, 0.32986 and
/// 0.28987 bar at 1000 s. The flow backwards, B to A, brings no dirt: clean all along, its dP the
/// clean one's negative. One dirty to start with (0.5, no more dirt): four times the clean loss,
/// 0.52070 bar. Behind a tank at 50 degC, the tank keeps its start. At a fixed 2 kg/s through a
/// filter clogging by 1 per m3, a long run (28 h, 200 m3) runs to its end: fully clogged, it
/// passes 2 kg/s on its Kv0, 100*(2*3600/1e-6)^2/rho Pa = 5.2070e13 bar.
#[test]
fn the_filter_clogs_by_its_law_and_is_cleaned() {
    let at = run_at(&format!("model M\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary s(Enthalpy = 83.68, MassFlow = 2);\n  {FI}.Filter f(Backwash = 0, CloggingRate = 0.5, Clean = time > 600.5);\n  Fabelica.Process.Net.PressureBoundary o(Pressure = 1);\n  Fabelica.Process.Net.FlowBoundary sb(Enthalpy = 83.68, MassFlow = 2);\n  {FI}.Filter back(Backwash = 0, CloggingRate = 0.5, Clean = false);\n  Fabelica.Process.Net.PressureBoundary ob(Pressure = 1);\n  Fabelica.Process.Net.FlowBoundary s2(Enthalpy = 83.68, MassFlow = 2);\n  {FI}.Filter dirty(Backwash = 0, CloggingStart = 0.5, CloggingRate = 0, Clean = false);\n  Fabelica.Process.Net.PressureBoundary o2(Pressure = 1);\n  Fabelica.Process.Vessels.StorageTank t(Volume = 20, ShellLength = 2, PortHeights = {{0}}, LevelStart = 75, TemperatureStart = 50, Q = 0);\n  {FI}.Filter g(Backwash = 0, CloggingRate = 0.01, Clean = false);\n  Fabelica.Process.Net.PressureBoundary og(Pressure = 1);\nequation\n  connect(s.A, f.A);\n  connect(f.B, o.A);\n  connect(sb.A, back.B);\n  connect(back.A, ob.A);\n  connect(s2.A, dirty.A);\n  connect(dirty.B, o2.A);\n  connect(t.N[1], g.A);\n  connect(g.B, og.A);\n  annotation(experiment(StopTime = 1000, Interval = 0.5));\nend M;\n"));
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    let dp = |c: f64| 100.0 * (2.0 * 3600.0 / (1e-6 + (20.0 - 1e-6) * (1.0 - c))).powi(2) / 995.586 / 1e5;
    assert!((dp(0.0) - 0.13017).abs() < 1e-5);
    for (t, from) in [(0.0, 0.0), (300.0, 0.0), (600.0, 0.0), (1000.0, 601.5)] {
        let c = 1.0 - (-0.5 * 2.0 * (t - from) / 995.586f64).exp();
        near("f.Clogging", t, c, 1e-6);
        near("f.dP", t, dp(c), 1e-5);
    }
    let dirt: f64 = 0.5 * 2.0 * 600.5 / 995.586;
    near("f.Clogging", 601.0, 1.0 - (-dirt * (-10.0f64).exp()).exp(), 1e-7);
    assert!((at("f.dP", 600.0) - 0.43450).abs() < 1e-4 && (at("f.dP", 1000.0) - 0.28987).abs() < 1e-4 && (at("f.Clogging", 1000.0) - 0.32986).abs() < 1e-5, "{} bar at 1000 s", at("f.dP", 1000.0));
    near("back.Clogging", 1000.0, 0.0, 1e-12);
    near("back.dP", 1000.0, -dp(0.0), 1e-5);
    near("dirty.dP", 1000.0, dp(0.5), 1e-5);
    assert!((dp(0.5) / dp(0.0) - 4.0).abs() < 1e-6);
    // (the tank to its own integration as it drains 2 m3: some 1e-8 K)
    assert!(at("t.T", 0.0) == 50.0 && (at("t.T", 1000.0) - 50.0).abs() < 1e-6 && at("g.Clogging", 1000.0) > 0.01, "{} and {} degC, Clogging {}", at("t.T", 0.0), at("t.T", 1000.0), at("g.Clogging", 1000.0));
    let at = run_at(&format!("model L\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary s(Enthalpy = 83.68, MassFlow = 2);\n  {FI}.Filter f(Backwash = 0, CloggingRate = 1, Clean = false);\n  Fabelica.Process.Net.PressureBoundary o(Pressure = 1);\nequation\n  connect(s.A, f.A);\n  connect(f.B, o.A);\n  annotation(experiment(StopTime = 100000, Interval = 100));\nend L;\n"));
    let full = 100.0 * (2.0f64 * 3600.0 / 1e-6).powi(2) / 995.586 / 1e5;
    assert!((at("f.dP", 100000.0) / full - 1.0).abs() < 1e-6 && (full / 5.2070e13 - 1.0).abs() < 1e-4 && at("f.m_flow", 100000.0) == 2.0, "{} bar", at("f.dP", 100000.0));
}

/// A run from a snapshot goes on as without one where its parts keep their state in states: a
/// filter (its dirt), cleaned at 300.5 s, and a long pipe cooling without flow (its cells'
/// enthalpies), run to 600 s, their snapshot taken there and run on to 1000 s, end where a run
/// of 1000 s in one goes. (A discrete value, a latch's state, a controller's held output, is not
/// restored: rumoca takes start values for continuous states only.)
#[test]
fn fittings_go_on_from_a_snapshot_as_without_one() {
    let until = |t: &str| format!("model M\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.FlowBoundary s(Enthalpy = 83.68, MassFlow = 2);\n  {FI}.Filter f(Backwash = 0, CloggingRate = 0.5, Clean = time > 300.5);\n  Fabelica.Process.Net.PressureBoundary o(Pressure = 1);\n  Fabelica.Process.Net.PressureBoundary la(Pressure = 1);\n  {FI}.LongPipe lp(Cells = 5, UAPerMetre = 10, TAmbient = 20, TemperatureStart = 80);\n  Fabelica.Process.Net.PressureBoundary lb(Pressure = 1);\nequation\n  connect(s.A, f.A);\n  connect(f.B, o.A);\n  connect(la.A, lp.A);\n  connect(lp.B, lb.A);\n  annotation(experiment(StopTime = {t}, Interval = 1));\nend M;\n");
    let at = run_at(&until("1000"));
    let (c, dp, line) = (at("f.Clogging", 1000.0), at("f.dP", 1000.0), at("lp.T", 1000.0));
    let (id, _, log) = simulate(&load(&until("600"))).unwrap_or_else(|e| panic!("{e}"));
    let snap = snapshot(id).unwrap_or_else(|| panic!("no snapshot: {log:?}"));
    assert!(snap.t == 600.0 && snap.values.iter().any(|v| v.0 == "f.dirt" && v.1 > 0.1), "{:?}", snap.values.iter().find(|v| v.0 == "f.dirt"));
    let (end, ended) = std::sync::mpsc::channel();
    let st = start(&load(&until("1000")), None, &[], 0.0, false, Some(snap), move |t| if t.done { void(end.send(t)) }).unwrap();
    let last = ended.recv().unwrap();
    let on = |n: &str| { let (t, v) = trace(n, st.id, None).unwrap().unwrap(); (t[0], *v.last().unwrap()) };
    assert!(last.t == 1000.0 && on("f.Clogging").0 == 600.0, "{:?}", last.error);
    assert!((on("f.Clogging").1 - c).abs() < 1e-6 && (on("f.dP").1 - dp).abs() < 1e-6 && c > 0.2, "on from the snapshot: {} and {} bar, in one run {c} and {dp}", on("f.Clogging").1, on("f.dP").1);
    assert!((on("lp.T").1 - line).abs() < 1e-4 && line < 79.0, "the long pipe on from the snapshot: {} degC, in one run {line}", on("lp.T").1);
}

/// A function called in an equation for its effect alone is evaluated, in a for-equation and an
/// initial equation too (rumoca left such an equation out without a word before its #753): its
/// assertion stops the run.
#[test]
fn a_call_for_its_effect_alone_is_evaluated() {
    let text = "model M\n  function check\n    input Real x;\n  algorithm\n    assert(x < 0.5, \"x is big\");\n  end check;\n  Real x[2] = {time, time};\nequation\n  check(x[1]);\n  for i in 1:2 loop\n    check(x[i]);\n  end for;\n  annotation(experiment(StopTime = 1, Interval = 0.1));\nend M;\n";
    for body in [text.to_string(), text.replace("  check(x[1]);\n", "")] {
        let (_, _, log) = simulate(&load(&body)).unwrap_or_else(|e| panic!("{e}"));
        assert!(log.iter().any(|l| l.contains("stopped at 0.5 s") && l.contains("x is big")), "{log:?}");
    }
    // (in an initial equation too: the run does not start)
    let init = "model M\n  function check\n    input Real x;\n  algorithm\n    assert(x < 0.5, \"x0 is big\");\n  end check;\n  parameter Real x0 = 0.7;\n  Real x(start = x0, fixed = true);\ninitial equation\n  check(x0);\nequation\n  der(x) = -x;\n  annotation(experiment(StopTime = 1, Interval = 0.1));\nend M;\n";
    let said = match simulate(&load(init)) {
        Err(e) => e,
        Ok((_, _, log)) => log.join("\n"),
    };
    assert!(said.contains("x0 is big"), "{said}");
}

/// A pressure boundary checks its mass fractions itself, in its own words (the Standard Library's
/// source checks them too, strictly, and gets them cleaned of roundings): fractions that sum to 0.7
/// do not start, said; right ones run.
#[test]
fn a_boundary_s_mass_fractions_are_checked() {
    let m = "redeclare package Medium = Modelica.Media.Air.MoistAir";
    let model = |x: &str| format!("model PB\n  inner Modelica.Fluid.System system;\n  Fabelica.Process.Net.NetMedium air({m});\n  Fabelica.Process.Net.PressureBoundary feed(Pressure = 2, X = {x}, {m});\n  Fabelica.Process.Valves.ControlValve v(Kvs = 5, {m});\n  Fabelica.Process.Net.PressureBoundary sink(Pressure = 1, {m});\nequation\n  connect(feed.A, v.A);\n  connect(v.B, sink.A);\n  connect(air.A, sink.A);\n  v.Position = 50;\n  annotation(experiment(StopTime = 1, Interval = 0.5));\nend PB;\n");
    let e = simulate(&load(&model("{0.5, 0.2}"))).err().expect("fractions that sum to 0.7 do not start");
    assert!(e.contains("PressureBoundary: its mass fractions X must not be negative and must sum to 1") && e.contains("their sum 0.7"), "{e}");
    let (_, _, log) = simulate(&load(&model("{0.01, 0.99}"))).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
}

/// A diagram is linearized through a dead time: the laboratory rig from its pump's voltage to
/// its flow sensor's, a dead time of 0.16 s and a lag of 0.2 s between them. The step's answer
/// begins 0.16 s late and settles at the curve's slope at 6 V times the sensor's 0.5 V per ml/s;
/// the phase is the lag's less ω·T, far below what a Padé approximant gives; the rational model
/// has three Padé states for it. (A dead time's output answers nothing at once: before, the
/// channel showed no effect at all.)
#[test]
fn a_diagram_is_linearized_through_its_dead_time() {
    let rig = EXAMPLES.iter().find(|e| e.0 == "LevelFlowRig").unwrap().1;
    // (at 8 s of its run: the pump running at 6 V, the measuring tank half full)
    let (id, _, log) = simulate(&load(&rig.replace("StopTime = 40", "StopTime = 8"))).unwrap_or_else(|e| panic!("{e}"));
    let ask = || LinAsk { op: Some(snapshot(id).unwrap_or_else(|| panic!("no snapshot: {log:?}"))), inputs: vec!["VIN".into()], outputs: vec!["XFLOW".into()], ..Default::default() };
    assert!((ask().op.unwrap().t - 8.0).abs() < 1e-9);
    let out = linearization(&load(rig), None, &[], &ask()).unwrap_or_else(|e| panic!("{e}"));
    let ch = &out.analysis.channels[0];
    // (the point is the run's: what leaves the dead time there is what the run had, nothing but the tanks' levels moves)
    assert!(!ch.none && out.dx < 1e-4 && out.lin.inputs == ["VIN"] && out.lin.outputs == ["XFLOW"], "{} {} {:?} {:?}", out.dx, out.dx_state, out.lin.inputs, out.lin.outputs);
    assert_eq!(out.lin.states.iter().filter(|s| s.starts_with("dead (Padé ")).count(), 3, "{:?}", out.lin.states);
    assert!(out.analysis.notes.iter().any(|n| n.starts_with("Dead time dead (0.16 s)")), "{:?}", out.analysis.notes);
    let gain = 0.5 * (7.77 - 6.36);
    for (t, y) in ch.t.iter().zip(&ch.step).take_while(|(t, _)| **t < 3.0) {
        let want = if *t < 0.16 { 0.0 } else { gain * (1.0 - (-(t - 0.16) / 0.2).exp()) };
        assert!((y - want).abs() < 0.01, "at {t} s: {y}, not {want}");
    }
    assert!(ch.t[1] < 0.16 && ch.step[1] == 0.0 && ch.t.iter().any(|t| *t > 0.16 && *t < 3.0), "{:?}", &ch.t[..3]);
    let k = ch.w.iter().position(|w| *w >= 30.0).unwrap();
    let want = -(0.2 * ch.w[k]).atan().to_degrees() - (0.16 * ch.w[k]).to_degrees();
    assert!((ch.phase_deg[k] - want).abs() < 1.0 && ch.phase_deg[k] < -330.0, "{} at {} rad/s, not {want}", ch.phase_deg[k], ch.w[k]);
    // (without the block the same channel, less the dead time)
    let plain = rig.replace("Fabelica.Automation.Control.DeadTime dead(T = 0.16)", "Fabelica.Automation.Control.DeadTime dead(T = 0)");
    assert!(plain != rig);
    let out0 = linearization(&load(&plain), None, &[], &ask()).unwrap_or_else(|e| panic!("{e}"));
    assert!(out0.lin.states.iter().all(|s| !s.contains("Padé")) && out0.analysis.notes.is_empty() && !out0.analysis.channels[0].none, "{:?} {:?}", out0.lin.states, out0.analysis.notes);
}

/// A dead time is found wherever it stands: in a part of the folder (Drive) and in a part of a
/// part (Station's Drive), each behind a lag of 1 s. The step's answer begins after both dead
/// times, 1 s, and is two lags' from there; the note names them by their paths.
#[test]
fn a_dead_time_inside_a_part_is_linearized_through_too() {
    let dir = std::env::temp_dir().join(format!("fabelica-deadparts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let io = "  Fabelica.Interfaces.RealInput u annotation(Placement(transformation(extent = {{-120, -10}, {-100, 10}})));\n  Fabelica.Interfaces.RealOutput y annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));\n";
    let icon = "  annotation(Icon(graphics = {Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));\n";
    std::fs::write(dir.join("Drive.mo"), format!("model Drive\n{io}  Fabelica.Automation.Control.DeadTime dead(T = 0.5) annotation(Placement(transformation(origin = {{-40, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\n  Modelica.Blocks.Continuous.FirstOrder lag(T = 1) annotation(Placement(transformation(origin = {{20, 0}}, extent = {{{{-6, -6}}, {{6, 6}}}})));\nequation\n  connect(u, dead.U);\n  connect(dead.Y, lag.u);\n  connect(lag.y, y);\n{icon}end Drive;\n")).unwrap();
    std::fs::write(dir.join("Station.mo"), format!("model Station\n{io}  Drive drive annotation(Placement(transformation(origin = {{0, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));\nequation\n  connect(u, drive.u);\n  connect(drive.y, y);\n{icon}end Station;\n")).unwrap();
    let top = "model Top\n  Fabelica.Interfaces.RealInput U(start = 1, min = 0, max = 10) annotation(Placement(transformation(origin = {-80, 0}, extent = {{-2, -2}, {2, 2}})));\n  Drive drive annotation(Placement(transformation(origin = {-40, 0}, extent = {{-10, -10}, {10, 10}})));\n  Station station annotation(Placement(transformation(origin = {0, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealOutput Y annotation(Placement(transformation(origin = {40, 0}, extent = {{-2, -2}, {2, 2}})));\nequation\n  connect(U, drive.u);\n  connect(drive.y, station.u);\n  connect(station.y, Y);\n  annotation(experiment(StopTime = 12, Interval = 0.05));\nend Top;\n";
    let out = linearization(&load(top), Some(&dir), &[], &LinAsk { inputs: vec!["U".into()], outputs: vec!["Y".into()], ..Default::default() });
    _ = std::fs::remove_dir_all(&dir);
    let out = out.unwrap_or_else(|e| panic!("{e}"));
    assert!(out.analysis.notes.iter().any(|n| n.starts_with("Dead time drive.dead (0.5 s), station.drive.dead (0.5 s)")), "{:?}", out.analysis.notes);
    assert_eq!(out.lin.states.len(), 2 + 6, "{:?}", out.lin.states);
    let ch = &out.analysis.channels[0];
    assert!(!ch.none && (ch.dc_gain.unwrap() - 1.0).abs() < 1e-6);
    for (t, y) in ch.t.iter().zip(&ch.step) {
        let tau = t - 1.0;
        let want = if tau < 0.0 { 0.0 } else { 1.0 - (1.0 + tau) * (-tau).exp() };
        assert!((y - want).abs() < 2e-3, "at {t} s: {y}, not {want}");
    }
    assert!(ch.t.iter().any(|t| *t > 1.5) && ch.t[10] < 1.0 && ch.step[10] == 0.0);
}

/// A run compiled in the session a check left (the same diagram run again finds its compile
/// there) gives what a run compiled by itself gives, value for value.
#[test]
fn a_run_in_the_check_s_session_gives_the_same() {
    let text = EXAMPLES.iter().find(|e| e.0 == "LevelControl").unwrap().1;
    let run = || {
        let (id, names, _) = simulate(&load(text)).unwrap_or_else(|e| panic!("{e}"));
        names.iter().take(4).map(|n| trace(n, id, None).unwrap().unwrap_or_else(|e| panic!("{n}: {e}")).1).collect::<Vec<_>>()
    };
    let alone = run();
    assert!(check_model(text, None, &[]).is_ok());
    let (after, again) = (run(), run());
    assert!(!alone.is_empty() && alone.iter().all(|v| v.len() > 100) && alone == after && alone == again);
}

/// The check compiles what a run compiles and keeps it: a run of a diagram the check has compiled
/// takes that compile, and so does a run started again.
#[test]
fn a_run_of_a_checked_diagram_compiles_nothing() {
    let text = EXAMPLES.iter().find(|e| e.0 == "TwoPointTemperature").unwrap().1;
    let p = prepare(&load(text), None, &[], true).unwrap();
    let (all, model) = p.compiled();
    let roots = roots_with_library(&p.root, &[]);
    let compiled = || check::compile_kept(&roots, p.root.iter(), None, &model, &all, &p.source(), false).unwrap_or_else(|e| panic!("{e:#}"));
    // (the last two compiles are kept, and other tests compile beside this one: tried again
    // where theirs came between)
    let taken = (0..6).any(|_| {
        assert!(check_model(text, None, &[]).is_ok());
        let at = std::time::Instant::now();
        let (a, b) = (compiled(), compiled());
        std::sync::Arc::ptr_eq(&a, &b) && at.elapsed().as_secs_f64() < 0.3
    });
    assert!(taken, "the run's compile after a check: the check's own, in no time");
}

/// A tool, not a test: what a check and the starts after it cost in one process, the libraries
/// parsed once in the session they share (`cargo test --release -- --ignored times_a_check_and_its_runs --nocapture`).
#[test]
#[ignore]
fn times_a_check_and_its_runs() {
    let text = EXAMPLES.iter().find(|e| e.0 == "LevelControl").unwrap().1;
    let timed = |what: &str, f: &dyn Fn()| { let t = std::time::Instant::now(); f(); eprintln!("{what}: {:.1} s", t.elapsed().as_secs_f64()); };
    timed("the check", &|| _ = check_model(text, None, &[]));
    timed("the check again", &|| _ = check_model(text, None, &[]));
    timed("a run", &|| _ = simulate(&load(text)).unwrap_or_else(|e| panic!("{e}")));
    timed("a run again", &|| _ = simulate(&load(text)).unwrap_or_else(|e| panic!("{e}")));
    timed("another model's run", &|| _ = simulate(&load(EXAMPLES.iter().find(|e| e.0 == "LevelFlowRig").unwrap().1)).unwrap_or_else(|e| panic!("{e}")));
}

/// Every example's Real input declares its range, `min` and `max`: the slider beside it in a run
/// goes over that range (without one over 0 … 1, which opens a valve of 0 … 100 % by a hundredth
/// and gives a pump of -10 … 10 V nothing to start on).
#[test]
fn the_examples_inputs_declare_their_range() {
    for (name, text) in EXAMPLES {
        // (the diagram's own, at the top: a class inside it, the pendulum's controller, has inputs its connections feed)
        for line in text.lines().filter(|l| l.starts_with("  Fabelica.Interfaces.RealInput ")) {
            let decl = line.split(" annotation(").next().unwrap_or(line);
            assert!(decl.contains("min = ") && decl.contains("max = "), "{name}: {decl}");
        }
    }
}

/// A displacement pump runs backwards with a negative speed, and where its inlet runs dry it
/// brings nothing and the run goes on: the laboratory rig at -6 V empties its half-full
/// measuring tank by 5.8 ml/s (XFLOW -2.9 V) and then stands at an empty one.
#[test]
fn a_displacement_pump_runs_backwards_and_dry() {
    let rig = EXAMPLES.iter().find(|e| e.0 == "LevelFlowRig").unwrap().1;
    assert!(rig.contains("VIN(start = 6") && rig.contains("LevelStart = 1, "));
    let (id, _, log) = simulate(&load(&rig.replace("VIN(start = 6", "VIN(start = -6").replace("LevelStart = 1, ", "LevelStart = 50, "))).unwrap_or_else(|e| panic!("{e}"));
    let at = |expr: &str, time: f64| {
        let (t, v) = trace(expr, id, None).unwrap().unwrap_or_else(|e| panic!("{expr}: {e}"));
        v[t.iter().position(|x| *x >= time - 1e-9).unwrap_or(t.len() - 1)]
    };
    assert!((at("XFLOW", 5.0) + 2.92).abs() < 0.05 && (at("li.PV", 5.0) - 50.0).abs() < 8.0, "at 5 s: XFLOW {} V, level {} mm {log:?}", at("XFLOW", 5.0), at("li.PV", 5.0));
    assert!(at("XFLOW", 40.0).abs() < 0.05 && (-0.01..1.5).contains(&at("li.PV", 40.0)) && at("p1.A.p", 40.0).is_finite(), "at 40 s: XFLOW {} V, level {} mm", at("XFLOW", 40.0), at("li.PV", 40.0));
}

/// A model that ends its own run, a `terminate(..)` in a branch of an if-equation, says so with
/// its message and records nothing after it: where the branch comes to hold, in an if-equation
/// nested in another, in a for-equation, and from the start (no run then, refused by that).
#[test]
fn a_model_s_terminate_ends_the_run_and_is_said() {
    let model = |body: &str| format!("model Ends\n  Real x(start = 0, fixed = true);\nequation\n  der(x) = 1;\n{body}\n  annotation(experiment(StopTime = 1, Interval = 0.1));\nend Ends;\n");
    let run = |body: &str| run_to_end_said(&load(&model(body)), None, &[]).map(|(id, _, _, end)| (trace("x", id, None).and_then(|r| r.ok()).map(|(_, x)| x).unwrap_or_default(), end));
    for (body, at) in [
        ("  if x > 0.55 then\n    terminate(\"x passed 0.55\");\n  end if;", 0.55),
        ("  if x > 0.25 then\n    if x > 0.75 then\n      terminate(\"x passed 0.75\");\n    end if;\n  end if;", 0.75),
        ("  for i in 1:2 loop\n    if x > 0.35 then\n      terminate(\"x passed 0.35\");\n    end if;\n  end for;", 0.35),
    ] {
        let (x, end) = run(body).unwrap_or_else(|e| panic!("{body}: {e}"));
        let end = end.unwrap_or_else(|| panic!("{body}: ran to its stop time"));
        assert!(end.starts_with(&format!("ended by the model at {at} s: x passed {at}")), "{end}");
        assert!(x.iter().all(|v| v.is_finite()) && x.last().is_some_and(|v| (*v - at).abs() < 0.1 && *v <= at + 1e-9), "{body}: {x:?}");
    }
    let refused = run("  if x > -1 then\n    terminate(\"from the start\");\n  end if;").err().expect("no run");
    assert!(refused.contains("terminate") && refused.contains("from the start"), "{refused}");
}

/// What the compiler got wrong without a word, each found by the corpus or met in a model, and
/// kept right here across its updates. Two gases of one base package in one model each read their
/// own data (they shared one, which one changing from run to run): air 28.97 g/mol beside methane
/// 16.04 g/mol. And a relation of time that crosses at a sample's instant switches there, not at
/// the next event: `time > 6` beside `sample(0, 2)` gives 4 s of `late` by 10 s (it gave 2).
#[test]
fn the_compiler_s_silent_errors_stay_fixed() {
    let gases = "model TwoGases\n  model Gas\n    replaceable package Medium = Modelica.Media.Interfaces.PartialMedium;\n    Medium.BaseProperties m;\n  equation\n    m.p = 1e5;\n    m.T = 300;\n  end Gas;\n  Gas a(redeclare package Medium = Modelica.Media.Air.DryAirNasa);\n  Gas b(redeclare package Medium = Modelica.Media.IdealGases.SingleGases.CH4);\n  Real MMa = a.m.MM;\n  Real MMb = b.m.MM;\n  annotation(experiment(StopTime = 1, Interval = 0.5));\nend TwoGases;\n";
    for round in 0..4 {
        let at = run_at(gases);
        assert!((at("MMa", 1.0) - 0.0289651).abs() < 1e-6 && (at("MMb", 1.0) - 0.0160425).abs() < 1e-6, "round {round}: air {}, methane {}", at("MMa", 1.0), at("MMb", 1.0));
    }
    let late = "model Late\n  Real late(start = 0, fixed = true);\n  discrete Real k(start = 0, fixed = true);\n  Boolean b;\nequation\n  b = time > 6;\n  der(late) = if b then 1 else 0;\n  when sample(0, 2) then\n    k = pre(k) + 1;\n  end when;\n  annotation(experiment(StopTime = 10, Interval = 0.5));\nend Late;\n";
    let at = run_at(late);
    assert!((at("late", 10.0) - 4.0).abs() < 1e-6 && (at("late", 6.5) - 0.5).abs() < 1e-6 && at("k", 10.0) == 6.0, "late {} at 10 s, {} at 6.5 s, {} ticks", at("late", 10.0), at("late", 6.5), at("k", 10.0));
}

/// A start whose model's compiling does not come back in its time gives up, said, and is no run
/// when the compiler returns after all; the next start is as ever.
#[test]
fn a_compile_that_does_not_come_back_is_given_up() {
    COMPILING_HERE.with(|c| c.set(Some(0.01)));
    let e = start(&load(TANK), None, &[], 0.0, true, None, |_| {}).err().expect("its compiling takes longer than 10 ms");
    assert!(e.contains("has not come back after 0.01 s and is given up"), "{e}");
    COMPILING_HERE.with(|c| c.set(None));
    // (the compiler returns after all: no run of this thread's comes of it; it would run without end)
    std::thread::sleep(std::time::Duration::from_secs(20));
    assert!(lives().iter().all(|(owner, _)| *owner != this_thread()));
    let (id, _, log) = simulate(&load(TANK)).unwrap_or_else(|e| panic!("{e}"));
    assert!(trace("tank.level", id, None).unwrap().is_ok(), "{log:?}");
}

/// A run whose last report fails (its callback panics on it) is over all the same: the next
/// start, which stops it and waits for that, comes back.
#[test]
fn a_run_whose_last_report_fails_is_over() {
    let st = start(&load(TANK), None, &[], 0.0, false, None, |t| if t.done { panic!("the report failed") }).unwrap();
    let (told, next) = std::sync::mpsc::channel();
    std::thread::spawn(move || void(told.send(simulate(&load(TANK)).map(|r| r.0))));
    let after = next.recv_timeout(std::time::Duration::from_secs(120)).expect("the next start waits for a run that never counts as over").unwrap();
    assert!(after != st.id && !is_live(st.id));
}

/// A step that does not come back ends the run, said, after STALL seconds (and not much later:
/// within five minutes, the model's compiling included, which a loaded machine slows): a function that, once its
/// argument, the time, passes 0.5 s, goes round three nested loops (each bounded, as rumoca wants its
/// while loops: some 10^12 rounds in all; a solver's search that does not converge sticks a step the
/// same way). Its bound out of reach, the same runs in a second.
#[test]
fn a_run_that_sticks_is_stopped_and_said() {
    let began = std::time::Instant::now();
    let (_, _, log) = simulate(&load(STUCK)).unwrap_or_else(|e| panic!("{e}"));
    let waited = began.elapsed().as_secs_f64();
    assert!(log.iter().any(|l| l.starts_with("stopped at ") && l.contains("its step from there has not come back after 30 s")) && waited > STALL && waited < STALL + 300.0, "after {waited} s: {log:?}");
    // (its loops short here: the compiler reserves memory by a loop's bound, which Windows, unlike
    // macOS, must be able to commit; beside the run given up above, still in its loops, it cannot)
    let (_, _, log) = simulate(&load(&STUCK.replace("if x > 0.5 then", "if x > 1e9 then").replace("9000", "9"))).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
}
/// A model whose step sticks from 0.5 s on (see a_run_that_sticks_is_stopped_and_said).
const STUCK: &str = r#"model Stuck "A function that does not come back for a very long time once the time passes 0.5 s"
  function hang "x itself, from 0.5 on after some 10^12 rounds of its loops"
    input Real x;
    output Real y;
  protected
    Integer i;
    Integer j;
    Integer k;
  algorithm
    y := x;
    if x > 0.5 then
      i := 0;
      while i < 9000 loop
        j := 0;
        while j < 9000 loop
          k := 0;
          while k < 9000 loop
            y := y + 1e-12;
            k := k + 1;
          end while;
          j := j + 1;
        end while;
        i := i + 1;
      end while;
    end if;
  end hang;
  Real y = hang(time);
  annotation(experiment(StopTime = 2, Interval = 0.1));
end Stuck;
"#;

/// BuildingWaterSupply, by hand: the consumers draw on their Kv, 3/3600*sqrt(rho*(p - 1 bar)/100), the
/// reducer passes it from 6 bar less the backflow preventer's loss (Kvs 10) on its Kv, 10*(x -
/// 0.02)/0.96 with x = (4 - p)/0.5: with one tap open 3.81608 bar and 1.39534 kg/s, with both
/// 3.60495 bar and 1.34202 kg/s each, within its band; both shut, the taps' leaks (Kv0 1e-6 each,
/// 2.449e-6 on 3 bar against the reducer's 2 bar) hold it in its rounded corner, 2.4394e-7 open,
/// x^2/0.0768: 4 - 0.5*sqrt(0.0768*2.4394e-7) = 3.99993 bar.
#[test]
fn building_water_supply_holds_the_building_s_pressure_within_its_band() {
    let at = run_at(&EXAMPLES[26].1.replace("Fabelica.Interfaces.RealInput V791_Y(start = 100, min = 0, max = 100)", "Fabelica.Interfaces.RealOutput V791_Y = if time < 40 then 100 else 0")
        .replace("Fabelica.Interfaces.RealInput V792_Y(start = 0, min = 0, max = 100)", "Fabelica.Interfaces.RealOutput V792_Y = if time > 20 and time < 45 then 100 else 0"));
    let near = |n: &str, t: f64, v: f64, tol: f64| assert!((at(n, t) - v).abs() < tol, "{n} at {t} s: {} (by hand {v})", at(n, t));
    near("PI790_PV", 10.0, 3.81608, 1e-5);
    near("v791.m_flow", 10.0, 1.39534, 1e-5);
    near("PI790_PV", 30.0, 3.60495, 1e-5);
    near("v792.m_flow", 30.0, 1.34202, 1e-5);
    near("PI790_PV", 42.0, 3.81608, 1e-5);
    near("PI790_PV", 50.0, 4.0 - 0.5 * (0.0768f64 * 2.4394e-7).sqrt(), 1e-6);
    assert!(at("v791.m_flow", 50.0).abs() < 1e-6 && (at("PI790_PV", 50.0) - 3.99993).abs() < 1e-5, "{} kg/s", at("v791.m_flow", 50.0));
}

/// CoolingWaterLoop. After run-up, clean and with T795 2 m full, by hand: the pump's 3 bar - 3125*m^2 and
/// T795's 0.195 bar against the check valve, in its band (64.3 % open: 0.332 bar), the filter's
/// and the coolers' Kvs 40 and 10, and the tanks' own ports (each 0.1 kg/(s.Pa) and its velocity
/// head): 4.10865 kg/s, the filter's dP 100*(3600*m/40)^2/rho Pa = 0.13734 bar. The dirt, 0.15 per
/// m3: its Clogging 1 - e^(-0.15*V) on the volume the flow has passed, its dP at the flow over
/// (1 - Clogging)^2; PDSH795 trips where dP passes 0.4 bar (near 987 s); a backwash at 1200.5 s
/// makes it clean within a second (its dP at the flow's clean one) and the alarm goes off. The pump stopped: the
/// check valve (0.3 bar) holds T795's 0.195 bar, its leak 1.2248e-7 kg/s, T796's level stays;
/// with an opening pressure of 0.05 bar the head goes through the stopped pump (some 0.87 kg/s).
#[test]
fn cooling_water_loop_trips_its_filter_alarm_cleans_it_and_holds_while_its_pump_stands() {
    let ex = EXAMPLES[27].1;
    let rho = 995.586;
    let at = run_at(&ex.replace("F795_DIRT(start = 0.15", "F795_DIRT(start = 0").replace("StopTime = 1800", "StopTime = 10"));
    assert!((at("FI795_PV", 3.0) - 4.10865).abs() < 1e-4 && (at("PDI795_PV", 3.0) - 0.13734).abs() < 1e-4 && at("CV795_ZSO", 3.0) == 1.0 && (at("cv795.Opening", 3.0) - 64.33).abs() < 0.01, "{} kg/s, {} bar", at("FI795_PV", 3.0), at("PDI795_PV", 3.0));
    let (id, _, log) = simulate(&load(&ex.replace("Fabelica.Interfaces.BooleanInput F795_CLEAN(start = false)", "Fabelica.Interfaces.BooleanOutput F795_CLEAN = time > 1200.5"))).unwrap_or_else(|e| panic!("{e}"));
    assert!(log.iter().all(|l| !l.contains("stopped")), "{log:?}");
    let series = series_of(id);
    let (t, m) = series("FI795_PV");
    let (c, dp, alarm) = (series("f795.Clogging").1, series("PDI795_PV").1, series("PDSH795").1);
    let mut v = 0.0;
    for k in 1..t.len() {
        if t[k] > 1200.0 { break; }
        v += (m[k] + m[k - 1]) / 2.0 * (t[k] - t[k - 1]) / rho;
        assert!((c[k] - (1.0 - (-0.15 * v).exp())).abs() < 1e-4 && (dp[k] / (100.0 * (3600.0 * m[k] / 40.0 / (1.0 - c[k])).powi(2) / rho / 1e5) - 1.0).abs() < 1e-3, "at {} s: Clogging {} on {v} m3, {} bar", t[k], c[k], dp[k]);
    }
    let trip = alarm.iter().position(|a| *a == 1.0).unwrap();
    assert!(dp[trip] >= 0.4 && dp[trip - 1] < 0.4 && (t[trip] - 987.0).abs() <= 2.0, "PDSH795 at {} s, {} bar", t[trip], dp[trip]);
    let k = t.iter().position(|x| *x >= 1201.0).unwrap();
    assert!((dp[k] / (100.0 * (3600.0 * m[k] / 40.0).powi(2) / rho / 1e5) - 1.0).abs() < 1e-3 && c[k] < 1e-3 && alarm[k] == 0.0 && alarm[k - 2] == 1.0, "cleaned: {} bar, Clogging {}", dp[k], c[k]);
    let stopped = ex.replace("P795_ON(start = true", "P795_ON(start = false").replace("StopTime = 1800", "StopTime = 600");
    let at = run_at(&stopped);
    let leak = 1e-6 / 3600.0 * (rho * rho * 9.80665 * 2.0 / 100.0).sqrt();
    assert!((at("FI795_PV", 600.0) - leak).abs() < 1e-10 && (at("LI796_PV", 600.0) - 0.48).abs() < 1e-6 && at("CV795_ZSO", 600.0) == 0.0, "the pump stopped: {} kg/s, T796 at {} m", at("FI795_PV", 600.0), at("LI796_PV", 600.0));
    let at = run_at(&stopped.replace("OpeningPressure = 0.3,", "OpeningPressure = 0.05,"));
    assert!(at("FI795_PV", 600.0) > 0.8 && at("LI796_PV", 600.0) > 0.53, "a weaker spring: {} kg/s, T796 at {} m", at("FI795_PV", 600.0), at("LI796_PV", 600.0));
}

/// Every part of the Fabelica library (the models and blocks of its packages: not its connectors, media,
/// internals and previews) is in one of the examples, by its full name.
#[test]
fn every_part_is_in_an_example() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples");
    let examples: String = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mo")).map(|p| std::fs::read_to_string(p).unwrap()).collect();
    let parts: Vec<String> = MoLib::for_dir(None, &[]).classes().into_iter().filter(|c| (c.2 == "model" || c.2 == "block") && c.0.starts_with("Fabelica.") && c.0.matches('.').count() >= 2 && !c.0.starts_with("Fabelica.Interfaces.")).map(|c| c.0).collect();
    assert!(parts.len() >= 54 && parts.iter().any(|p| p == "Fabelica.Process.Separators.Column") && parts.iter().any(|p| p == "Fabelica.Automation.Control.PIDController") && !parts.iter().any(|p| p.contains(".Previews.") || p.contains(".Internal.") || p.contains(".Media.")), "{parts:?}");
    // (its declaration: the name and a blank, so Valve is not found in ValveDrive's; a workpiece class
    // by its name in quotes, a source's `Workpiece = "Fabelica.Handling.Bottle"`; a sampled twin
    // not: its continuous twin is, and the_sampled_blocks_follow_their_continuous_twins drives them)
    let missing: Vec<&String> = parts.iter().filter(|p| !p.contains(".Sampled.") && !examples.contains(&format!("{p} ")) && !examples.contains(&format!("\"{p}\""))).collect();
    assert!(missing.is_empty(), "in no example: {missing:?}");
}

/// Every example is in examples/index.json (the app's list by theme and the manual's order) and
/// on its theme's page of the manual, docs/examples/<page>: its heading `## <title> {#<name>}`
/// (lower case) in the index's order, the picture of its diagram (docs/img/examples/<name>.png,
/// which docs/scenes/examples.js takes) and its download (<name>.mo, served by
/// scripts/docs_hooks.py). The overview links each in that order, and the nav lists each page.
#[test]
fn every_example_is_indexed_and_in_the_manual() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let read = |p: &str| std::fs::read_to_string(format!("{root}/{p}")).unwrap_or_else(|e| panic!("{p}: {e}"));
    let index = example_index();
    let sorted = |mut v: Vec<String>| { v.sort(); v };
    // (an example's own class beside it, BatchAbort's superstate, is no example)
    let files = std::fs::read_dir(format!("{root}/examples")).unwrap().filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".mo").map(String::from)).filter(|f| !EXAMPLE_FILES.iter().any(|(_, x, _)| *x == format!("{f}.mo"))).collect();
    assert_eq!(sorted(index.iter().map(|e| e.1.clone()).collect()), sorted(EXAMPLES.iter().map(|e| e.0.to_string()).collect()), "examples/index.json against EXAMPLES");
    assert_eq!(sorted(EXAMPLES.iter().map(|e| e.0.to_string()).collect()), sorted(files), "EXAMPLES against examples/*.mo");
    let themes: Vec<serde_json::Value> = serde_json::from_str(&read("examples/index.json")).unwrap();
    let (nav, overview) = (read("mkdocs.yml"), read("docs/examples/index.md"));
    let (mut seen, mut listed) = (0, 0);
    for theme in &themes {
        let page = theme["page"].as_str().unwrap();
        let text = read(&format!("docs/examples/{page}"));
        assert!(nav.contains(&format!(": examples/{page}\n")), "mkdocs.yml's nav lacks examples/{page}");
        let mut at = 0;
        for (_, id, title) in index.iter().filter(|e| Some(e.0.as_str()) == theme["theme"].as_str()) {
            let head = format!("\n## {title} {{#{}}}\n", id.to_lowercase());
            let k = text.find(&head).unwrap_or_else(|| panic!("{page}: no `{}`", head.trim()));
            assert!(k > at, "{page}: {id} not in the index's order");
            at = k;
            let entry = &text[k..text[k + 1..].find("\n## ").map_or(text.len(), |j| k + 1 + j)];
            assert!(entry.contains(&format!("](../img/examples/{id}.png)")) && entry.contains(&format!("]({id}.mo)")), "{page}: {id} without its picture or its download");
            let o = overview.find(&format!("]({page}#{})", id.to_lowercase())).unwrap_or_else(|| panic!("docs/examples/index.md does not link {id}"));
            assert!(o > listed, "docs/examples/index.md: {id} not in the index's order");
            listed = o;
            seen += 1;
        }
    }
    assert_eq!(seen, EXAMPLES.len(), "a theme of examples/index.json twice, or an example under no theme");
}

/// Traces of array elements, as rumoca names them (`z[1]`), in arithmetic too.
#[test]
fn traces_take_subscripts() {
    let rec = Record { id: 0, time: vec![0.0, 1.0], names: vec!["z[1]".into(), "p.T[2,3]".into()], cols: vec![vec![1.0, 2.0], vec![3.0, 4.0]], inputs: vec![], shown: vec![] };
    let calc = |e: &str| { let mut c = Calc { src: e, t: lex(e), i: 0, rec: &rec, from: 0 }; c.sum().map(|v| match v { Val::Series(s) => s, Val::Num(x) => vec![x] }) };
    assert_eq!(calc("z[1] * 2 + p.T[2, 3]"), Ok(vec![5.0, 8.0]));
    assert!(calc("z[2]").is_err() && calc("z[1").is_err());
    // (a comparison: 1 where it holds, fabelica#25)
    let cmp = |e: &str| { let mut c = Calc { src: e, t: lex(e), i: 0, rec: &rec, from: 0 }; c.compare().map(|v| match v { Val::Series(s) => s, Val::Num(x) => vec![x] }) };
    assert_eq!(cmp("(z[1] > 1) * 1"), Ok(vec![0.0, 1.0]));
    assert_eq!(cmp("z[1] <> 2"), Ok(vec![1.0, 0.0]));
    assert_eq!(cmp("(p.T[2, 3] >= 3) + (z[1] < 2)"), Ok(vec![2.0, 1.0]));
}

#[test]
fn not_a_diagram_stays_text() {
    let items = load(FABELICA_LIB);
    assert_eq!(items.len(), 1);
    assert_eq!(write(&items).unwrap(), FABELICA_LIB);
}

/// A tool (scripts/profile.sh): one of the compiler's ways in a loop, to be sampled. PROF = fresh (a
/// compile in a session of its own), check (a check after an edit, in the kept session) or run;
/// PROF_N times; PROF_MODEL an example's name.
#[test]
#[ignore]
fn loops_a_way_of_the_compiler_to_be_sampled() {
    let name = std::env::var("PROF_MODEL").unwrap_or("LevelControl".into());
    let text = EXAMPLES.iter().find(|e| e.0 == name).unwrap().1;
    let n: usize = std::env::var("PROF_N").ok().and_then(|n| n.parse().ok()).unwrap_or(5);
    let how = std::env::var("PROF").unwrap_or("fresh".into());
    let t = |what: &str, at: std::time::Instant| eprintln!("  {what}: {:.2} s", at.elapsed().as_secs_f64());
    // (once, before the loop: the libraries' classes and the kept session's first compile)
    let at = std::time::Instant::now();
    _ = MoLib::for_dir(None, &[]);
    t("MoLib::for_dir, first", at);
    if how != "fresh" {
        let at = std::time::Instant::now();
        _ = check_model(text, None, &[]);
        t("first check", at);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    eprintln!("LOOP");
    for i in 0..n {
        let at = std::time::Instant::now();
        match how.as_str() {
            "fresh" => {
                let p = prepare(&load(text), None, &[], true).unwrap();
                let (all, model) = p.compiled();
                let roots = roots_with_library(&p.root, &[]);
                t("prepare", at);
                let at = std::time::Instant::now();
                rumoca::Compiler::new().model(&model).source_roots(&roots).compile_str(&all, "diagram.mo").unwrap_or_else(|e| panic!("{e:#}"));
                t("compile_str", at);
            }
            // (an edit: the text changes, as a moved part's does)
            // (an edit: a parameter's value)
            "check" => _ = check_model(&text.replacen("Ti = 200", &format!("Ti = {}", 201 + i), 1), None, &[]).map_err(|e| panic!("{e:?}")),
            _ => _ = simulate(&load(text)).unwrap_or_else(|e| panic!("{e}")),
        }
        t(&how, at);
    }
}

/// A library of GitHub's as typed (owner/repo, its page's address, a tag's page) and as listed.
#[test]
fn a_library_of_github_s_is_named_as_typed_and_as_listed() {
    let some = |o: &str, r: &str, v: Option<&str>| Ok((o.to_string(), r.to_string(), v.map(str::to_string)));
    assert_eq!(github_source("modelica/PlanarMechanics"), some("modelica", "PlanarMechanics", None));
    assert_eq!(github_source(" https://github.com/modelica/PlanarMechanics/ "), some("modelica", "PlanarMechanics", None));
    assert_eq!(github_source("https://github.com/modelica/PlanarMechanics.git"), some("modelica", "PlanarMechanics", None));
    assert_eq!(github_source("github.com/a/b/tree/v1.6.0"), some("a", "b", Some("v1.6.0")));
    assert_eq!(github_source("https://github.com/a/b/releases/tag/v1.6.0"), some("a", "b", Some("v1.6.0")));
    assert_eq!(github_source("https://github.com/a/b/commit/0123abc"), some("a", "b", Some("0123abc")));
    assert_eq!(github_source("a/b@release/1.x"), some("a", "b", Some("release/1.x")));
    assert_eq!(github_source("github:a/b@v1"), some("a", "b", Some("v1")));
    assert_eq!(github_source("https://github.com/a/b?tab=readme-ov-file#readme"), some("a", "b", None));
    assert!(github_source("just-a-name").is_err() && github_source("a/b@../../x").is_err() && github_source("a/..").is_err() && github_source("").is_err());
    let g = github_entry("github:a/b@v1.6.0").unwrap();
    assert_eq!((g.owner.as_str(), g.repo.as_str(), g.reference.as_str(), g.entry().as_str()), ("a", "b", "v1.6.0", "github:a/b@v1.6.0"));
    // (two refs, two folders: a branch `feature/x` is not `feature_x`'s)
    let at = |e: &str| github_folder(e).unwrap();
    assert_ne!(at("github:a/b@feature/x"), at("github:a/b@feature_x"));
    assert_eq!(at("github:a/b@feature/x").parent(), at("github:a/b@feature_x").parent());
    // (a folder's path, a way out of the store: none)
    assert!(github_entry("/some/folder").is_none() && github_entry("github:a/b").is_none());
    assert!(github_entry("github:../b@v1").is_none() && github_entry("github:a/b@../../etc").is_none() && github_entry("github:a/b@/abs").is_none());
    // (the command line's: one meant as GitHub's without its version is said, not taken for a folder)
    assert!(github_installed("github:a/b").is_err() && github_installed("/some/folder") == Ok(None));
    // (a folder's page: the version is the one offered that its path begins with; a branch with a slash stays)
    let offers = ["v1".to_string(), "main".to_string()];
    assert_eq!(offered("github.com/a/b/tree/main/src", "main/src", &offers), Some("main".to_string()));
    assert!(offered("github.com/a/b/tree/main", "main", &offers).is_none() && offered("github.com/a/b/tree/release/1.x", "release/1.x", &offers).is_none() && offered("a/b@main/src", "main/src", &offers).is_none());
}

/// A library folder's packages with their versions (the folder's name, else the package's own
/// annotation); of two versions side by side the highest is the one read and compiled.
#[test]
fn a_library_folder_s_packages_have_versions_and_the_highest_is_loaded() {
    let root = std::env::temp_dir().join(format!("fabelica-libs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let put = |rel: &str, text: &str| {
        let f = root.join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    };
    put("Lib 1.0.0/package.mo", "within;\npackage Lib\n  model Old\n    Real x = 1;\n  end Old;\n  model A\n    Real x = 1;\n  end A;\n  annotation(version = \"1.0.0\");\nend Lib;\n");
    put("Lib 2.0.0/package.mo", "within;\npackage Lib\n  model A\n    Real x = 2;\n  end A;\n  annotation(version = \"2.0.0\", conversion(noneFromVersion = \"1.5.0\", noneFromVersion = \"1.6.0\"));\nend Lib;\n");
    put("Other/package.mo", "within;\npackage Other\n  model B\n    Real y = 3;\n  end B;\n  annotation(version = \"0.3\");\nend Other;\n");
    put("Single.mo", "within;\npackage Single\n  model C\n    Real z = 4;\n  end C;\nend Single;\n");
    put(".git/Hidden/package.mo", "within;\npackage Hidden\nend Hidden;\n");
    let found: Vec<(String, String)> = packages_in(&root).into_iter().map(|p| (p.name, p.version)).collect();
    let s = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(found, [s("Lib", "2.0.0"), s("Lib", "1.0.0"), s("Other", "0.3"), s("Single", "")]);
    assert_eq!(loaded_roots(&[root.clone()]), [root.join("Lib 2.0.0"), root.join("Other"), root.join("Single.mo")]);
    // (a file of two top-level classes claims both, as the compiler takes it: a later folder's package of the second's name is not loaded beside it)
    let two = root.with_extension("two");
    std::fs::create_dir_all(two.join("b").join("Second")).unwrap();
    std::fs::create_dir_all(two.join("a")).unwrap();
    std::fs::write(two.join("a").join("Two.mo"), "within;\npackage First\nend First;\npackage Second\n  model Y\n    Real y = 1;\n  end Y;\nend Second;\n").unwrap();
    std::fs::write(two.join("b").join("Second").join("package.mo"), "within;\npackage Second\n  model Z\n    Real z = 1;\n  end Z;\nend Second;\n").unwrap();
    assert_eq!(loaded_roots(&[two.join("a"), two.join("b")]), [two.join("a").join("Two.mo")]);
    assert!(MoLib::for_dir(None, &[two.join("a"), two.join("b")]).find("Second.Z").is_none() && check_model("model M\n  Second.Y u;\nend M;\n", None, &[two.join("a"), two.join("b")]).is_ok());
    let _ = std::fs::remove_dir_all(&two);
    // (a folder that is a package itself; a repository with its packages one level down)
    assert_eq!(packages_in(&root.join("Other")).len(), 1);
    put("wrapped/src/Deep/package.mo", "within;\npackage Deep\n  model D\n    Real x = 1;\n  end D;\n  annotation(version = \"7\");\nend Deep;\n");
    assert_eq!(packages_in(&root.join("wrapped")).into_iter().map(|p| (p.name, p.version)).collect::<Vec<_>>(), [s("Deep", "7")]);
    // (Open class takes a class from the package that is loaded: the one a level down, the higher version)
    let from = |q: &str, libs: &[std::path::PathBuf]| class_file(q, None, libs, "").and_then(|f| origin_of(&f)).and_then(|o| o.file);
    assert_eq!(from("Deep.D", &[root.join("wrapped")]), Some(root.join("wrapped/src/Deep/package.mo")));
    assert_eq!(from("Lib.A", &[root.clone()]), Some(root.join("Lib 2.0.0/package.mo")));
    // (a loose model at its top beside it: both, the library a level down is not left out for it)
    put("wrapped/Demo.mo", "within;\nmodel Demo\n  Real x = 1;\nend Demo;\n");
    assert_eq!(packages_in(&root.join("wrapped")).into_iter().map(|p| p.name).collect::<Vec<_>>(), ["Deep", "Demo"]);
    std::fs::remove_dir_all(root.join("wrapped")).unwrap();
    let lib = MoLib::for_dir(None, &[root.clone()]);
    assert!(lib.find("Lib.A").is_some() && lib.find("Lib.Old").is_none() && lib.find("Other.B").is_some() && lib.find("Single.C").is_some());
    let model = "model M\n  Lib.A a;\n  Other.B b;\n  annotation(uses(Lib(version = \"2.0.0\"), Other(version = \"0.3\"), Modelica(version = \"4.1.0\")));\nend M;\n";
    let r = check_model(model, None, &[root.clone()]);
    assert!(r.is_ok(), "{r:?}");
    assert!(check_model(&model.replace("Lib.A a", "Lib.Old a"), None, &[root.clone()]).is_err());
    // its `uses` against what is loaded
    assert_eq!(uses_of(model), [s("Lib", "2.0.0"), s("Other", "0.3"), s("Modelica", "4.1.0")]);
    assert!(version_findings(model, &[root.clone()], &|_| false).is_empty());
    let said = |m: &str| version_findings(m, &[root.clone()], &|_| false).into_iter().map(|f| (f.error, f.message)).collect::<Vec<_>>();
    // (another version: said; one the loaded library stands in for: not)
    assert_eq!(said(&model.replace("\"2.0.0\"", "\"1.0.0\"")), [(false, "this model is made for Lib 1.0.0; loaded is Lib 2.0.0 (Modelica Libraries…)".to_string())]);
    assert!(said(&model.replace("\"2.0.0\"", "\"1.6.0\"")).is_empty());
    assert_eq!(said(&model.replace("Other(version", "Missing(version")), [(false, "this model uses the library Missing 0.3, which is not among the libraries (Modelica Libraries…)".to_string())]);
    assert_eq!(said(&model.replace("\"4.1.0\"", "\"3.2.3\"")), [(false, "this model is made for Modelica 3.2.3; this fabelica has Modelica 4.1.0".to_string())]);
    // (the Fabelica library as built in: a model of an older one reads as it is, of a newer one not)
    let ours = env!("CARGO_PKG_VERSION");
    assert!(said(&format!("model N\n  annotation(uses(Fabelica(version = \"{ours}\")));\nend N;\n")).is_empty());
    assert!(said("model N\n  annotation(uses(Fabelica(version = \"0.0.1\")));\nend N;\n").is_empty());
    assert_eq!(said("model N\n  annotation(uses(Fabelica(version = \"99.0.0\")));\nend N;\n").len(), 1);
    // (a library without a version: nothing to hold against)
    assert!(said("model N\n  Single.C c;\n  annotation(uses(Single(version = \"1\")));\nend N;\n").is_empty());
    // (a model without an annotation: what a class after it in the file says is not its)
    let two = "model M\n  Lib.A a;\nend M;\nmodel Later\n  annotation(uses(Lib(version = \"1.0.0\")), experiment(StopTime = 7));\nend Later;\n";
    assert!(uses_of(two).is_empty() && version_findings(two, &[root.clone()], &|_| false).is_empty());
    // (a library that says it is made for another Standard Library: said in a sentence, at a
    // failed compile and among the diagram's findings; one made for ours: nothing)
    let old = root.with_extension("msl3");
    std::fs::create_dir_all(old.join("OldLib")).unwrap();
    std::fs::write(old.join("OldLib/package.mo"), "within;\npackage OldLib\n  model A\n    Modelica.SIunits.Length x = 1;\n  end A;\n  annotation(version = \"2.0\", uses(Modelica(version = \"3.2.3\")));\nend OldLib;\n").unwrap();
    let said = library_misfits(&[old.clone(), root.clone()]);
    assert!(said.len() == 1 && said[0].starts_with("the library OldLib 2.0 is made for the Modelica Standard Library 3.2.3; fabelica brings 4.1.0"), "{said:?}");
    let failed = check_model("model M\n  OldLib.A a;\nend M;\n", None, &[old.clone()]).unwrap_err();
    assert!(failed.iter().any(|p| p.message.contains("is made for the Modelica Standard Library 3.2.3")), "{failed:?}");
    assert!(library_problems(&old).iter().any(|p| p.contains("made for the Modelica Standard Library 3.2.3")));
    // (a library with a file that does not parse: said when it is read, with the file's name)
    std::fs::create_dir_all(old.join("Broken")).unwrap();
    std::fs::write(old.join("Broken/package.mo"), "within;\npackage Broken\nend Broken;\n").unwrap();
    std::fs::write(old.join("Broken/Bad.mo"), "within Broken;\nmodel Bad\n  Real x = ;\nend Bad;\n").unwrap();
    let problems = library_problems(&old);
    assert!(problems.iter().any(|p| p.contains("Bad.mo")), "{problems:?}");
    assert!(library_problems(&root.join("Other")).is_empty());
    let _ = std::fs::remove_dir_all(&old);
    // the versions a model's text names, written as its `uses` and read back
    let plain = "model M\n  Lib.A a;\n  Fabelica.Automation.Control.PIDController c;\n  Modelica.Blocks.Sources.Constant k(k = 1);\nend M;\n";
    let uses = uses_for(plain, &[root.clone()]);
    assert_eq!(uses, [s("Lib", "2.0.0"), s("Fabelica", ours), s("Modelica", "4.1.0")]);
    let with = set_uses(plain, &uses).unwrap();
    assert!(with.contains(&format!("  annotation(uses(Lib(version = \"2.0.0\"), Fabelica(version = \"{ours}\"), Modelica(version = \"4.1.0\")));\nend M;")), "{with}");
    assert_eq!(uses_of(&with), uses);
    // (beside an experiment; set again: replaced, one that is no longer named gone; none: taken out)
    let exp = plain.replace("end M;", "  annotation(experiment(StopTime = 10));\nend M;");
    let both = set_uses(&exp, &uses[..1]).unwrap();
    assert!(both.contains("annotation(uses(Lib(version = \"2.0.0\")), experiment(StopTime = 10));"), "{both}");
    let again = set_uses(&both, &[s("Other", "0.3")]).unwrap();
    assert!(again.contains("annotation(uses(Other(version = \"0.3\")), experiment(StopTime = 10));"), "{again}");
    assert_eq!(set_uses(&again, &[]).unwrap(), exp);
    // (as another tool spaced it: no empty `uses()` left)
    assert_eq!(set_uses("model M\n  annotation (\n    uses(Lib(version=\"1\")),\n    experiment(StopTime=1));\nend M;\n", &[]).unwrap(), "model M\n  annotation (\n    experiment(StopTime=1));\nend M;\n");
    assert_eq!(set_uses("model M\n  annotation (experiment(StopTime=1),uses(Lib(version=\"1\")));\nend M;\n", &[]).unwrap(), "model M\n  annotation (experiment(StopTime=1));\nend M;\n");
    assert_eq!(set_uses("model M\n  annotation (uses(Lib(version=\"1\")));\nend M;\n", &[]).unwrap(), "model M\nend M;\n");
    // (the same letters in a class after the model: the model's own goes, those stay)
    assert_eq!(set_uses("model M\n  annotation(uses(Lib(version=\"1\")));\nend M;\nmodel N \"uses() of none\"\nend N;\n", &[]).unwrap(), "model M\nend M;\nmodel N \"uses() of none\"\nend N;\n");
    // (a library its `uses` names and its text no longer: not recorded again)
    assert_eq!(uses_for(&set_uses(plain, &[s("Other", "0.3")]).unwrap(), &[root.clone()]), uses);
    // (one its text still names and none is loaded for, not installed here: kept as it says it)
    let away = set_uses(&plain.replace("  Lib.A a;\n", "  Lib.A a;\n  Away.B b;\n"), &[s("Away", "3.1")]).unwrap();
    assert_eq!(uses_for(&away, &[root.clone()]), [uses.clone(), vec![s("Away", "3.1")]].concat());
    // (a package two library folders have: the first folder's alone, as the compiler takes it)
    let second = root.with_extension("second");
    std::fs::create_dir_all(second.join("Lib")).unwrap();
    std::fs::write(second.join("Lib/package.mo"), "within;\npackage Lib\n  model Only\n    Real x = 1;\n  end Only;\nend Lib;\n").unwrap();
    // (and the folder's other packages are loaded: not the folder skipped whole for the one)
    std::fs::create_dir_all(second.join("Extra")).unwrap();
    std::fs::write(second.join("Extra/package.mo"), "within;\npackage Extra\n  model X\n    Real x = 1;\n  end X;\nend Extra;\n").unwrap();
    let two = MoLib::for_dir(None, &[root.clone(), second.clone()]);
    assert!(two.find("Lib.A").is_some() && two.find("Lib.Only").is_none() && two.find("Extra.X").is_some());
    assert!(check_model("model M\n  Lib.Only a;\nend M;\n", None, &[root.clone(), second.clone()]).is_err());
    let r = check_model("model M\n  Lib.A a;\n  Extra.X x;\n  Single.C c;\nend M;\n", None, &[root.clone(), second.clone()]);
    assert!(r.is_ok(), "{r:?}");
    // (the loaded Lib says no version: the one of the Lib it hides is not recorded for it)
    assert_eq!(uses_for(plain, &[second.clone(), root.clone()]), uses[1..].to_vec());
    let _ = std::fs::remove_dir_all(&second);
    // (a Fabelica library in a versioned folder stands in for the bundled one, as the compiler takes it)
    std::fs::create_dir_all(second.join("Fabelica 99.0.0")).unwrap();
    std::fs::write(second.join("Fabelica 99.0.0/package.mo"), "within;\npackage Fabelica\n  model Mine\n    Real x = 1;\n  end Mine;\nend Fabelica;\n").unwrap();
    assert_eq!(fabelica_lib_in(&[root.clone(), second.clone()]), Some(second.join("Fabelica 99.0.0").join("package.mo")));
    let ours_too = MoLib::for_dir(None, &[second.clone()]);
    assert!(ours_too.find("Fabelica.Mine").is_some() && ours_too.find("Fabelica.Automation.Control.PIDController").is_none());
    let _ = std::fs::remove_dir_all(&second);
    // (a class of a library names its own library not; a version is written as a string, whatever is in it)
    assert!(uses_for("within Lib.Sub;\nmodel M\n  Lib.A a;\nend M;\n", &[root.clone()]).is_empty());
    assert_eq!(uses_of(&set_uses(plain, &[s("Lib", "2\"), X(y = \"")]).unwrap()), [s("Lib", "2\"), X(y = \"")]);
    assert_eq!(set_uses(&with, &[]).unwrap(), plain);
    assert!(syntax(&with).is_empty() && syntax(&both).is_empty());
    // (a diagram read and written keeps it)
    assert_eq!(uses_of(&write(&load(&with)).unwrap()), uses);
    let _ = std::fs::remove_dir_all(&root);
}

/// The Fabelica library says its version, fabelica's own: scripts/library.py writes it (run it
/// when the version changes).
#[test]
fn the_fabelica_library_says_fabelica_s_version() {
    assert!(FABELICA_LIB.contains(&format!("  annotation(version = \"{}\", uses(Modelica(version = \"4.1.0\")));\nend Fabelica;", env!("CARGO_PKG_VERSION"))));
    let all = libraries_in(&std::env::temp_dir().join("fabelica-no-store"), &[]);
    let builtin: Vec<(String, String)> = all.iter().filter(|l| l.scope == "builtin").flat_map(|l| l.packages.iter().map(|p| (p.name.clone(), p.version.clone()))).collect();
    // (this computer's own library folder with a copy of the Fabelica library: that one is listed, not the built-in)
    let copied = fabelica_lib_in(&user_libraries().into_iter().collect::<Vec<_>>()).is_some();
    assert!(copied || builtin.contains(&("Fabelica".to_string(), env!("CARGO_PKG_VERSION").to_string())), "{builtin:?}");
    assert!(builtin.contains(&("Modelica".to_string(), "4.1.0".to_string())), "{builtin:?}");
}

/// A repository's archive installed as a library: its packages in the store, listed with the
/// project that names it; no link followed, no file outside its folder, none without a package.
#[test]
fn a_repository_s_archive_is_installed_as_a_library() {
    fn archive(files: &[(&str, &str)], raw: Option<&str>) -> Vec<u8> {
        let mut b = tar::Builder::new(flate2::write::GzEncoder::new(vec![], flate2::Compression::fast()));
        for (path, text) in files {
            let mut h = tar::Header::new_gnu();
            h.set_size(text.len() as u64);
            h.set_mode(0o644);
            b.append_data(&mut h, path, text.as_bytes()).unwrap();
        }
        // (a link, and a path that leaves the folder: written as they are)
        let mut l = tar::Header::new_gnu();
        l.set_entry_type(tar::EntryType::Symlink);
        l.set_size(0);
        b.append_link(&mut l, "repo-v1/Lib/link.mo", "/etc/passwd").unwrap();
        if let Some(path) = raw {
            let mut h = tar::Header::new_gnu();
            h.as_gnu_mut().unwrap().name[..path.len()].copy_from_slice(path.as_bytes());
            h.set_size(1);
            h.set_mode(0o644);
            h.set_cksum();
            b.append(&h, &b"x"[..]).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap()
    }
    let store = std::env::temp_dir().join(format!("fabelica-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    let g = github_entry("github:someone/repo@v1").unwrap();
    let lib = "within;\npackage Lib\n  model A\n    Real x = 1;\n  end A;\n  annotation(version = \"1.0.0\");\nend Lib;\n";
    let dir = install_archive(&store, &g, &archive(&[("repo-v1/README.md", "hello"), ("repo-v1/Lib/package.mo", lib), ("repo-v1/Lib/Resources/data.txt", "1 2 3"),
        ("repo-v1/docs/guide.txt", "…"), ("repo-v1/tests/unit/TestLib/package.mo", "within;\npackage TestLib\nend TestLib;\n"), ("repo-v1/tools/Loose.mo.txt", "x")], None)).unwrap();
    assert_eq!(dir, store.join("github").join("someone").join("repo").join("v1"));
    assert!(dir.join("Lib/Resources/data.txt").is_file() && dir.join("README.md").is_file() && !dir.join("Lib/link.mo").exists());
    // (the library's packages and what says whose it is: not the repository's tests, documents and tools)
    assert!(!dir.join("docs").exists() && !dir.join("tests").exists() && !dir.join("tools").exists());
    assert_eq!(std::fs::read_dir(dir.parent().unwrap()).unwrap().count(), 1);
    let entry = g.entry();
    assert_eq!(library_folders_in(&store, &[entry.clone()])[0], dir);
    let listed = libraries_in(&store, &[entry.clone(), "/no/such/folder".into()]);
    let first = &listed[0];
    assert_eq!((first.scope, first.source.as_deref(), first.reference.as_deref(), first.missing), ("project", Some("someone/repo"), Some("v1"), false));
    assert_eq!(first.packages.iter().map(|p| (p.name.as_str(), p.version.as_str())).collect::<Vec<_>>(), [("Lib", "1.0.0")]);
    assert!(listed[1].missing && listed[1].packages.is_empty());
    assert!(check_model("model M\n  Lib.A a;\nend M;\n", None, &library_folders_in(&store, &[entry.clone()])).is_ok());
    // (listed for every project: after the project's own; the same package there: hidden)
    let other = github_entry("github:someone/repo@v2").unwrap();
    install_archive(&store, &other, &archive(&[("repo-v2/Lib/package.mo", &lib.replace("1.0.0", "2.0.0"))], None)).unwrap();
    // (a list is changed by what is to change, in the list as it is kept then: another window's
    // entry added meanwhile stays)
    let c = |add: Option<&str>, remove: Option<&str>, replace: Option<(&str, &str)>| ListChange { add: add.map(str::to_string), remove: remove.map(str::to_string), replace: replace.map(|(a, b)| (a.to_string(), b.to_string())) };
    let l = |e: &[&str]| e.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let ch = |list: &[&str], c: &ListChange| changed_list(l(list), c);
    assert_eq!(ch(&["a", "b"], &c(Some("c"), None, None)), Ok(l(&["a", "b", "c"])));
    assert_eq!(ch(&["a", "b"], &c(Some("a"), None, None)), Ok(l(&["a", "b"])));
    assert_eq!(ch(&["a", "b", "c"], &c(None, Some("b"), None)), Ok(l(&["a", "c"])));
    assert_eq!(ch(&["a", "b", "c"], &c(None, None, Some(("b", "x")))), Ok(l(&["a", "x", "c"])));
    // (put in the place of one beside itself: once)
    assert_eq!(ch(&["x", "b"], &c(None, None, Some(("b", "x")))), Ok(l(&["x"])));
    // (in the place of one that is gone meanwhile, another window took it out or chose another
    // version: refused, not put in the place of another version of that repository listed on purpose)
    assert!(ch(&["github:o/r@v2"], &c(None, None, Some(("github:o/r@v1", "github:o/r@v3")))).unwrap_err().contains("o/r@v1 is no longer in the list"));
    assert!(change_user_entries_in(&store, &c(None, None, Some(("/gone", "/new")))).is_err() && user_entries_in(&store).is_empty());
    assert_eq!(change_user_entries_in(&store, &c(Some("/one"), None, None)).unwrap(), l(&["/one"]));
    assert_eq!(change_user_entries_in(&store, &c(Some("/two"), None, None)).unwrap(), l(&["/one", "/two"]));
    assert_eq!(change_user_entries_in(&store, &c(None, Some("/one"), None)).unwrap(), l(&["/two"]));
    assert_eq!(user_entries_in(&store), l(&["/two"]));
    set_user_entries_in(&store, &[other.entry()]).unwrap();
    let both = libraries_in(&store, &[entry.clone()]);
    assert_eq!(both.iter().map(|l| (l.scope, l.hidden.len())).take(2).collect::<Vec<_>>(), [("project", 0), ("user", 1)]);
    assert_eq!(library_folders_in(&store, &[]).first(), Some(&store.join("github").join("someone").join("repo").join("v2")));
    // (a model that asks for the other version: said)
    let asks = "model M\n  Lib.A a;\n  annotation(uses(Lib(version = \"2.0.0\")));\nend M;\n";
    assert_eq!(version_findings(asks, &library_folders_in(&store, &[entry.clone()]), &|_| false).len(), 1);
    assert!(version_findings(asks, &library_folders_in(&store, &[]), &|_| false).is_empty());
    // installed again: replaced; refused ones leave what is there
    install_archive(&store, &g, &archive(&[("repo-v1/Lib/package.mo", &lib.replace("1.0.0", "1.0.1"))], None)).unwrap();
    assert_eq!(packages_in(&dir)[0].version, "1.0.1");
    assert!(!dir.join("README.md").exists());
    assert!(install_archive(&store, &g, &archive(&[("repo-v1/README.md", "no package here")], None)).unwrap_err().contains("holds no Modelica package"));
    assert!(install_archive(&store, &g, &archive(&[("repo-v1/Lib/package.mo", lib)], Some("repo-v1/../../../evil.mo"))).unwrap_err().contains("outside its folder"));
    assert_eq!(packages_in(&dir)[0].version, "1.0.1");
    assert!(!store.join("github").join("evil.mo").exists() && !store.join("evil.mo").exists());
    // (a repository that is a package itself: named by its class, not by its tag's folder)
    let whole = github_entry("github:someone/whole@v3.0").unwrap();
    let at = install_archive(&store, &whole, &archive(&[("whole-v3.0/package.mo", lib), ("whole-v3.0/README.md", "hello")], None)).unwrap();
    assert_eq!(packages_in(&at).iter().map(|p| (p.name.as_str(), p.version.as_str())).collect::<Vec<_>>(), [("Lib", "1.0.0")]);
    assert!(at.join("Lib").join("README.md").is_file());
    let r = check_model("model M\n  Lib.A a;\nend M;\n", None, &library_folders_in(&store, &[whole.entry()]));
    assert!(r.is_ok(), "{r:?}");
    // (one whose package has a quoted name with a path in it: refused, its folder is the name's)
    let sly = github_entry("github:someone/sly@v1").unwrap();
    let said = install_archive(&store, &sly, &archive(&[("sly-v1/package.mo", "within;\npackage 'a/../../../b'\nend 'a/../../../b';\n")], None)).unwrap_err();
    assert!(said.contains("no folder's name"), "{said}");
    // (one whose package.mo does not parse: in a folder of the repository's name, not the unpacking folder's)
    let odd = github_entry("github:someone/odd@v1").unwrap();
    let at = install_archive(&store, &odd, &archive(&[("odd-v1/package.mo", "this is no Modelica")], None)).unwrap();
    assert!(at.join("odd").join("package.mo").is_file());
    // (a listed library that is not installed is said, a listed folder that is not found too;
    // neither is a folder a compile is given)
    let said = not_installed(&["github:someone/not-installed-here@v0".into(), "/no/such/folder".into()]);
    // (this computer's own list for every project may name more)
    assert!(said.iter().filter(|f| !f.error && f.message.contains("someone/not-installed-here@v0 is listed and not installed")).count() == 1, "{said:?}");
    assert!(said.iter().filter(|f| !f.error && f.message.contains("/no/such/folder is listed and not found")).count() == 1, "{said:?}");
    assert!(library_folders_in(&store, &["/no/such/folder".into(), "github:someone/not-installed-here@v0".into()]).iter().all(|f| f.is_dir()));
    // (a package of the diagram's own folder is no library of the lists: its `uses` is not held against them)
    assert!(version_findings("model N\n  annotation(uses(Mine(version = \"1\")));\nend N;\n", &[], &|n| n == "Mine").is_empty());
    assert_eq!(version_findings("model N\n  annotation(uses(Mine(version = \"1\")));\nend N;\n", &[], &|_| false).len(), 1);
    uninstall(&store, &g).unwrap();
    assert!(!dir.exists() && store.join("github").join("someone").join("repo").join("v2").is_dir());
    assert!(libraries_in(&store, &[entry])[0].missing);
    let _ = std::fs::remove_dir_all(&store);
}

/// A start tells what it is doing, in order, before its run is there: the page's progress line.
#[test]
fn a_start_tells_its_phases() {
    let said = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let to = said.clone();
    let st = start_telling(&load(TANK), None, &[], 0.0, false, None, |_| {}, Arc::new(move |p| to.lock().unwrap().push(p))).unwrap();
    // (all told by the time the start answers: none comes late into the next start's line)
    assert_eq!(*said.lock().unwrap(), ["read", "compile", "build"]);
    stop_run(st.id);
    // (a model that does not compile: told as far as it came)
    said.lock().unwrap().clear();
    let to = said.clone();
    let broken = load(&TANK.replace("Fabelica.Process.Pumps.Pump pump", "Fabelica.Process.Pumps.NoSuchPump pump"));
    assert!(start_telling(&broken, None, &[], 0.0, false, None, |_| {}, Arc::new(move |p| to.lock().unwrap().push(p))).is_err());
    assert!(said.lock().unwrap().first() == Some(&"read") && !said.lock().unwrap().contains(&"build"), "{:?}", said.lock().unwrap());
}

/// A class's `defaultComponentName` and `defaultComponentPrefixes` (MLS 18.2) reach the editor,
/// and a new component is written with its prefixes: the Fluid System is placed as
/// `inner Modelica.Fluid.System system`, the one the fluid parts' `outer … system` find (issue #1).
#[test]
fn a_class_is_placed_as_its_default_component() {
    let d = MoLib::for_dir(None, &[]).symbol("Modelica.Fluid.System").unwrap();
    assert_eq!((d.default_name.as_str(), d.default_prefixes.as_str()), ("system", "inner"));
    assert_eq!(MoLib::for_dir(None, &[]).symbol("Fabelica.Process.Vessels.StorageTank").unwrap().default_name, "");
    // (an analog input of the diagram is placed for 0–100 %, as most are: issue #3)
    assert_eq!(MoLib::for_dir(None, &[]).symbol("Fabelica.Interfaces.RealInput").unwrap().default_modifiers, "start = 0, min = 0, max = 100");
    let mut items = load("model M\nend M;\n");
    let attrs: std::collections::BTreeMap<String, String> = [("InstName", "system"), ("Prefixes", "inner")].into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    items.push(Item::Sym { extra: vec![], sym: "Modelica.Fluid.System".into(), x: 0, y: 0, rot: "R0".into(), attrs: attrs.into_iter().collect() });
    let text = write(&items).unwrap();
    assert!(text.contains("  inner Modelica.Fluid.System system annotation(Placement("), "{text}");
    // (read back and written again: the prefix stays)
    assert!(write(&load(&text)).unwrap().contains("inner Modelica.Fluid.System system"));
    // (a prefix that is none is not written)
    let mut odd = load("model M\nend M;\n");
    odd.push(Item::Sym { extra: vec![], sym: "Modelica.Fluid.System".into(), x: 0, y: 0, rot: "R0".into(), attrs: [("InstName".to_string(), "s".to_string()), ("Prefixes".to_string(), "inner; x".to_string())].into_iter().collect() });
    assert!(write(&odd).unwrap().contains("  inner Modelica.Fluid.System s annotation("));
}

/// A class's look in 3D: its OpenSCAD file beside its own file or in its package's folder
/// (`modelica://`), a base's for a class extending it, its frames, its parameters' units.
#[test]
fn a_class_s_shape3d() {
    let root = std::env::temp_dir().join(format!("fabelica-shape3d-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (dir, libs) = (root.join("project"), root.join("libs"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(libs.join("P/Resources")).unwrap();
    std::fs::write(dir.join("Cyl.mo"), "model Cyl\n  parameter Modelica.Units.SI.Length stroke = 0.2;\n  parameter Modelica.Units.SI.Angle tilt = 0;\n  parameter Real k(unit = \"mm\") = 3;\n  parameter Integer n = 2;\n  annotation(__fabelica(shape3d(file = \"Cyl.scad\", frames = {\"frame_a\", \"rod.frame_a\"})));\nend Cyl;\n").unwrap();
    std::fs::write(dir.join("Cyl.scad"), "stroke = 200;\ncube(stroke);\n").unwrap();
    std::fs::write(dir.join("Long.mo"), "model Long\n  extends Cyl(stroke = 0.5);\nend Long;\n").unwrap();
    std::fs::write(dir.join("Lost.mo"), "model Lost\n  annotation(__fabelica(shape3d(file = \"none.scad\")));\nend Lost;\n").unwrap();
    std::fs::write(libs.join("P/package.mo"), "package P\n  model A\n    annotation(__fabelica(shape3d(file = \"modelica://P/Resources/a.scad\")));\n  end A;\n  package Sub\n    model B\n      annotation(__fabelica(shape3d(file = \"modelica://P.Sub/b.scad\")));\n    end B;\n  end Sub;\nend P;\n").unwrap();
    std::fs::write(libs.join("P/Resources/a.scad"), "sphere(1);\n").unwrap();
    std::fs::create_dir_all(libs.join("P/Sub")).unwrap();
    std::fs::write(libs.join("P/Sub/b.scad"), "cube(2);\n").unwrap();
    let lib = MoLib::for_dir(Some(&dir), &[libs.clone()]);
    let s = lib.symbol("Cyl").and_then(|d| d.shape3d).unwrap();
    let frames = |s: &Shape3d| s.parts.iter().map(|p| (p.name.clone(), p.frame.clone())).collect::<Vec<_>>();
    assert_eq!((s.scad.as_str(), frames(&s), s.error.as_str()), ("stroke = 200;\ncube(stroke);\n", ["frame_a", "rod.frame_a"].map(|f| (f.to_string(), f.to_string())).to_vec(), ""));
    assert_eq!(s.units, [("stroke", "m"), ("tilt", "rad"), ("k", "mm")].map(|(a, b)| (a.to_string(), b.to_string())));
    // (a class extending it: its look, from beside the base's file)
    assert_eq!(lib.symbol("Long").and_then(|d| d.shape3d).map(|s| s.scad), Some(s.scad.clone()));
    // (in a library package's folder, by modelica://; no frames named: frame_a)
    let a = lib.symbol("P.A").and_then(|d| d.shape3d).unwrap();
    assert_eq!((a.scad.as_str(), frames(&a)), ("sphere(1);\n", vec![("frame_a".to_string(), "frame_a".to_string())]));
    // (modelica://P.Sub/x: P's folder's Sub/x, Sub written inside P's own file, MLS 13.5)
    assert_eq!(lib.symbol("P.Sub.B").and_then(|d| d.shape3d).map(|s| (s.scad, s.error)), Some(("cube(2);\n".to_string(), String::new())));
    // (an STL file's look: its path, no text; its triangle as the look, mm, a binary one's colour by face)
    let mut stl = b"COLOR=".to_vec();
    stl.extend([200u8, 200, 200, 255]);
    stl.resize(80, b' ');
    stl.extend(1u32.to_le_bytes());
    for x in [0f32, 0.0, 1.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0] {
        stl.extend(x.to_le_bytes());
    }
    stl.extend(31u16.to_le_bytes());
    std::fs::write(dir.join("Plate.stl"), &stl).unwrap();
    std::fs::write(dir.join("Plate.mo"), "model Plate\n  annotation(__fabelica(shape3d(file = \"Plate.stl\")));\nend Plate;\n").unwrap();
    let p = MoLib::for_dir(Some(&dir), &[]).symbol("Plate").and_then(|d| d.shape3d).unwrap();
    // (its "text" its size and time of change, a comment: written again, the 3D view draws it anew)
    assert_eq!((p.scad.starts_with("// STL, 134 bytes, changed "), p.error.as_str(), p.path.ends_with("Plate.stl")), (true, "", true), "{}", p.scad);
    assert_eq!(super::stl_stamp(std::path::Path::new(&p.path)).as_deref(), Some(p.scad.as_str()));
    let look = super::flow::scad_look("", Some(std::path::Path::new(&p.path)), &[], true).unwrap();
    let f = |at: usize| f32::from_le_bytes(look[at..at + 4].try_into().unwrap());
    assert_eq!((u32::from_le_bytes(look[..4].try_into().unwrap()), look[4], f(8 + 12), f(8 + 36), f(8 + 40)), (1, 1, 10.0, 1.0, 0.0), "one triangle, coloured, its corner at x 10 mm, red");
    // (parts of their own: a name, a frame, what changes as the run goes, a DynamicSelect's dynamic expression)
    std::fs::write(dir.join("Bottle.mo"), "model Bottle\n  Real level;\n  annotation(__fabelica(shape3d(file = \"Cyl.scad\", parts = {Part(name = \"glass\", frame = \"pose\", opacity = 0.35, visible = DynamicSelect(true, active > 0.5)), Part(name = \"liquid\", frame = \"pose\", scale = {1, 1, DynamicSelect(1, level)})})));\nend Bottle;\n").unwrap();
    let b = MoLib::for_dir(Some(&dir), &[]).symbol("Bottle").and_then(|d| d.shape3d).unwrap();
    assert_eq!(b.parts, vec![
        Part3d { name: "glass".into(), frame: "pose".into(), opacity: "0.35".into(), visible: "active > 0.5".into(), ..Default::default() },
        Part3d { name: "liquid".into(), frame: "pose".into(), scale: "{1, 1, level}".into(), ..Default::default() },
    ]);
    // (an expression as written, not only in a DynamicSelect: one of an operator too; its protected
    // parameters with what binds them, their units)
    std::fs::write(dir.join("Cap.mo"), "model Cap\n  parameter Modelica.Units.SI.Length stroke = 0.2;\n  Real k;\n  Boolean hidden;\nprotected\n  parameter Modelica.Units.SI.Length housing = stroke + 0.06;\n  annotation(__fabelica(shape3d(file = \"Cyl.scad\", parts = {Part(name = \"cap\", frame = \"pose\", opacity = 1 - k, visible = not hidden)})));\nend Cap;\n").unwrap();
    let c = MoLib::for_dir(Some(&dir), &[]).symbol("Cap").and_then(|d| d.shape3d).unwrap();
    assert_eq!((c.parts[0].opacity.replace(' ', ""), c.parts[0].visible.as_str()), ("1-k".to_string(), "not hidden"));
    // (what it is made of, for its mass properties: a density or a mass of the class's parameters, its
    // Body: the one at whose frame_a it is drawn, a MultiBody Body; one it names elsewhere none, its
    // mesh's centre and inertia not in that Body's frame_a)
    std::fs::write(dir.join("Rod.mo"), "model Rod\n  parameter Real rho = 7850;\n  Modelica.Mechanics.MultiBody.Parts.Body rod;\n  Modelica.Mechanics.MultiBody.Parts.Body capBody;\n  annotation(__fabelica(shape3d(file = \"Cyl.scad\", parts = {Part(name = \"rod\", frame = \"rod.frame_a\", density = rho), Part(name = \"cap\", frame = \"frame_a\", mass = 0.5, body = \"capBody\"), Part(name = \"cap2\", frame = \"capBody.frame_a\", mass = 0.5, body = \"capBody\"), Part(name = \"oil\", frame = \"frame_a\", into = \"V\")})));\nend Rod;\n").unwrap();
    let r = MoLib::for_dir(Some(&dir), &[]).symbol("Rod").and_then(|d| d.shape3d).unwrap();
    assert_eq!(r.parts.iter().map(|p| (p.density.as_str(), p.mass.as_str(), p.body.as_str(), p.into.as_str())).collect::<Vec<_>>(), [("rho", "", "rod", ""), ("", "0.5", "", ""), ("", "0.5", "capBody", ""), ("", "", "", "V")]);
    assert_eq!(c.hidden, vec![("housing".to_string(), "stroke + 0.06".to_string())]);
    assert!(c.units.contains(&("housing".to_string(), "m".to_string())), "{:?}", c.units);
    // (a protected one its extends sets: so)
    std::fs::write(dir.join("BigCap.mo"), "model BigCap\n  extends Cap(housing = 0.4);\nend BigCap;\n").unwrap();
    assert_eq!(MoLib::for_dir(Some(&dir), &[]).symbol("BigCap").and_then(|d| d.shape3d).map(|s| s.hidden), Some(vec![("housing".to_string(), "0.4".to_string())]));
    // (a `Part(` in its file's name, a call of another name among its parts: each part its own arguments)
    std::fs::write(dir.join("Odd.mo"), "model Odd\n  Real k;\n  annotation(__fabelica(shape3d(file = \"BodyPart(2).scad\", parts = {Part(name = \"cap\", opacity = 1 - k), Other(name = \"x\", opacity = 0.5)})));\nend Odd;\n").unwrap();
    let o = MoLib::for_dir(Some(&dir), &[]).symbol("Odd").and_then(|d| d.shape3d).unwrap();
    assert_eq!(o.parts.iter().map(|p| p.opacity.replace(' ', "")).collect::<Vec<_>>(), ["1-k", "0.5"]);
    // (its documentation before it naming shape3d, a name with a quote in it, an array of an
    // expression and a DynamicSelect: each part its own arguments all the same; a constant too)
    std::fs::write(dir.join("Doc.mo"), "model Doc\n  Real k;\n  constant Real n = 3;\n  annotation(Documentation(info = \"its look: shape3d\"), __fabelica(shape3d(file = \"Cyl.scad\", parts = {Part(name = \"5\\\" (b)\", opacity = 1 - k, scale = {2*k, 1, DynamicSelect(1, k)})})));\nend Doc;\n").unwrap();
    let d = MoLib::for_dir(Some(&dir), &[]).symbol("Doc").and_then(|d| d.shape3d).unwrap();
    assert_eq!((d.parts[0].name.as_str(), d.parts[0].opacity.replace(' ', ""), d.parts[0].scale.replace(' ', "")), ("5\" (b)", "1-k".to_string(), "{2*k,1,(k)}".to_string()), "{d:?}");
    assert_eq!(d.hidden, vec![("n".to_string(), "3".to_string())]);
    // (a modelica:// path's escapes decoded, a `%` of no escape as written)
    assert_eq!(unescape("my%20part%2Escad%zz%"), "my part.scad%zz%");
    // (a file not there: said, no text)
    let lost = lib.symbol("Lost").and_then(|d| d.shape3d).unwrap();
    assert!(lost.scad.is_empty() && lost.error.contains("none.scad"), "{lost:?}");
    // (a class without one: none)
    assert!(lib.symbol("Modelica.Blocks.Math.Gain").is_some_and(|d| d.shape3d.is_none()));
    let _ = std::fs::remove_dir_all(&root);
}

/// A class placed as its annotation asks: MultiBody's World as `inner ... World world` (what its parts'
/// `outer world` finds; placed as `world1` it would be another, the World a run makes up instead).
#[test]
fn a_world_is_placed_as_its_class_asks() {
    let w = MoLib::for_dir(None, &[]).symbol("Modelica.Mechanics.MultiBody.World").unwrap();
    assert_eq!((w.default_name.as_str(), w.default_prefixes.as_str()), ("world", "inner"));
    let attrs = BTreeMap::from([("InstName".to_string(), "world".to_string()), ("Prefixes".to_string(), "inner".to_string())]);
    let text = write(&[Item::Raw { line: "model M\n".into() }, Item::Sym { sym: "Modelica.Mechanics.MultiBody.World".into(), x: 0, y: 0, rot: "R0".into(), attrs, extra: vec![] }, Item::Raw { line: "end M;\n".into() }]).unwrap();
    assert!(text.contains("  inner Modelica.Mechanics.MultiBody.World world annotation("), "{text}");
    // (its dialog: the start values it shows, a Revolute's angle; the parameters of its other tabs)
    let r = MoLib::for_dir(None, &[]).symbol("Modelica.Mechanics.MultiBody.Joints.Revolute").unwrap();
    assert!(r.starts.iter().any(|s| s.0 == "phi") && r.starts.iter().any(|s| s.0 == "w") && !r.starts.iter().any(|s| s.0 == "a"), "{:?}", r.starts);
    assert!(r.tabs.iter().any(|t| t.0 == "cylinderLength" && t.1 == "Animation") && !r.tabs.iter().any(|t| t.0 == "n"), "{:?}", r.tabs);
    assert!(w.tabs.iter().any(|t| t.0 == "axisLength" && t.1 == "Animation") && !w.tabs.iter().any(|t| t.0 == "n" || t.0 == "g"), "{:?}", w.tabs);
    // (a parameter bound to nothing: its start value, a Body's mass)
    let b = MoLib::for_dir(None, &[]).symbol("Modelica.Mechanics.MultiBody.Parts.Body").unwrap();
    assert!(b.params.iter().any(|p| p.0 == "m" && p.1 == "1"), "{:?}", b.params);
    // (its conditional connectors its defaults leave out, with their condition and their look: a Prismatic's axis)
    let p = MoLib::for_dir(None, &[]).symbol("Modelica.Mechanics.MultiBody.Joints.Prismatic").unwrap();
    assert!(!p.pins.iter().any(|x| x.name == "axis") && p.cond_pins.iter().any(|x| x.name == "axis" && x.cond == "useAxisFlange" && !x.mo.is_empty()), "{:?}", p.cond_pins.iter().map(|x| (&x.name, &x.cond)).collect::<Vec<_>>());
}

/// An inverted pendulum on a cart, built by hand of MSL's MultiBody parts (the tutorial's): linearized
/// upright at its start, the force on the cart its input; its state feedback (LQR, the linear
/// analysis's button) put in as a block on that force; from 0.1 rad off upright it stands again.
#[test]
fn a_pendulum_stands_on_its_state_feedback() {
    const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    // (each placed, as the diagram has them: a part's open input, the force's f, is the run's to set)
    let model = |phi0: &str, extra: &str, conn: &str| format!(
        "model Pendulum\n  inner Modelica.Mechanics.MultiBody.World world{PL};\n  Modelica.Mechanics.MultiBody.Joints.Prismatic slide(useAxisFlange = true){PL};\n  Modelica.Mechanics.MultiBody.Parts.Body cart(m = 1){PL};\n  Modelica.Mechanics.MultiBody.Joints.Revolute pivot(phi(start = {phi0}, fixed = true)){PL};\n  Modelica.Mechanics.MultiBody.Parts.Body pendulum(m = 0.3, r_CM = {{0, 0.5, 0}}){PL};\n  Modelica.Mechanics.Translational.Sources.Force force{PL};\n{extra}equation\n  connect(world.frame_b, slide.frame_a);\n  connect(slide.frame_b, cart.frame_a);\n  connect(slide.frame_b, pivot.frame_a);\n  connect(pivot.frame_b, pendulum.frame_a);\n  connect(force.flange, slide.axis);\n{conn}  annotation(experiment(StopTime = 8, Interval = 0.01));\nend Pendulum;\n");
    let out = linearization(&load(&model("0", "", "")), None, &[], &LinAsk { inputs: vec!["force.f".into()], outputs: vec!["pivot.phi".into()], ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
    let i = out.lin.inputs.iter().position(|n| n == "force.f").unwrap_or_else(|| panic!("{:?}", out.lin.inputs));
    let (expr, notes) = crate::linear::state_feedback(&out.lin, i, &out.x0, out.u0[i]).unwrap_or_else(|e| panic!("{e}"));
    assert!(["slide.s", "slide.v", "pivot.phi", "pivot.w"].iter().all(|s| expr.contains(s)) && notes[0].starts_with("closed loop"), "{expr} {notes:?} {:?}", out.lin.states);
    let text = model("0.1", &format!("  Modelica.Blocks.Sources.RealExpression stateFeedback(y = {expr}){PL};\n"), "  connect(stateFeedback.y, force.f);\n");
    let (id, _, log) = simulate(&load(&text)).unwrap_or_else(|e| panic!("{e}"));
    let (t, phi) = trace("pivot.phi", id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {log:?}"));
    let (_, s) = trace("slide.s", id, None).unwrap().unwrap();
    let late = |v: &[f64]| v.iter().zip(&t).filter(|(_, t)| **t > 6.0).map(|(x, _)| x.abs()).fold(0.0, f64::max);
    assert!(phi.iter().all(|p| p.abs() < 0.5) && late(&phi) < 0.01 && late(&s) < 0.05, "upright again: |phi| late {}, |s| late {} ({expr})", late(&phi), late(&s));
}

/// A look of the model's own (the tutorial's pendulum made its own): its file beside the model saved,
/// its parts at its components' frames; the run reads it, and where from; `set_shape3d` writes it in.
#[test]
fn a_model_has_a_look_of_its_own() {
    let dir = std::env::temp_dir().join(format!("fabelica-own-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
    let plain = format!("model Pendulum\n  parameter Real len = 0.5;\n  inner Modelica.Mechanics.MultiBody.World world{PL};\n  Modelica.Mechanics.MultiBody.Joints.Revolute pivot(phi(start = 0.3, fixed = true)){PL};\n  Modelica.Mechanics.MultiBody.Parts.Body pendulum(m = 0.3, r_CM = {{0, len, 0}}){PL};\nequation\n  connect(world.frame_b, pivot.frame_a);\n  connect(pivot.frame_b, pendulum.frame_a);\n  annotation(experiment(StopTime = 0.1, Interval = 0.05));\nend Pendulum;\n");
    let text = set_shape3d(&plain, "shape3d(file = \"Pendulum.scad\", parts = {Part(name = \"pendulum.frame_a\", frame = \"pendulum.frame_a\")})").unwrap();
    assert!(text.contains("__fabelica(shape3d(file = \"Pendulum.scad\", parts = {Part(name = \"pendulum.frame_a\"") && text.contains("experiment(StopTime = 0.1, Interval = 0.05)"), "{text}");
    std::fs::write(dir.join("Pendulum.mo"), &text).unwrap();
    std::fs::write(dir.join("Pendulum.scad"), "len = 500; part = \"pendulum.frame_a\";\ncube([10, len, 10]);\n").unwrap();
    let st = start_telling(&load(&text), Some(&dir), &[], 0.0, false, None, |_| {}, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    let own = st.shapes.iter().find(|s| s.inst.is_empty()).unwrap_or_else(|| panic!("{:?}", st.shapes.iter().map(|s| &s.inst).collect::<Vec<_>>()));
    assert!(own.shape.error.is_empty() && own.shape.scad.contains("cube") && own.shape.path.ends_with("Pendulum.scad"), "{:?} {}", own.shape.error, own.shape.path);
    assert!(own.values.contains(&("len".to_string(), 0.5.into())), "{:?} {:?}", own.values, st.log);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A class's look alone, at its start, no model to run it in (the inspector's, the class's window's,
/// the library's preview): a cylinder of the library mounted on a World, z up as its look says, its
/// rod where its start puts it; its own parameters, or its defaults where those name the model's.
#[test]
fn a_class_s_look_is_seen_alone() {
    let (id, names, shapes, up, note) = look_preview("Fabelica.Handling.Cylinder", "", "", 7, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((shapes.iter().map(|s| s.inst.as_str()).collect::<Vec<_>>(), up, note.as_str()), (vec!["it"], Some([0.0, 0.0, -1.0]), ""));
    assert!(names.iter().any(|n| n == "it.rod.frame_a.r_0[1]") && id > 0, "{names:?}");
    let (_, _, shapes, _, _) = look_preview("Fabelica.Handling.Cylinder", "", "Stroke = 150", 7, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    assert!(shapes[0].values.contains(&("Stroke".to_string(), 150.0.into())), "{:?}", shapes[0].values);
    let (_, _, shapes, _, note) = look_preview("Fabelica.Handling.Cylinder", "", "Stroke = 2*len", 7, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    assert!(shapes[0].values.contains(&("Stroke".to_string(), 100.0.into())) && note.contains("defaults"), "{note}");
    // (a document's own: itself run for no time, its parts' open inputs set as a run sets them, a
    // step chain's Reset among them; as a part of a model of it alone it would not be balanced)
    let station = EXAMPLES.iter().find(|e| e.0 == "PickAndPlace").unwrap().1;
    let (_, names, shapes, up, _) = doc_preview(&load(station), 7, None, &[]).unwrap_or_else(|e| panic!("{e}"));
    assert!(shapes.iter().any(|s| s.inst == "lift") && names.iter().any(|n| n == "lift.rod.frame_a.r_0[1]") && up == Some([0.0, 0.0, -1.0]), "{:?}", shapes.iter().map(|s| &s.inst).collect::<Vec<_>>());
    // (a part's protected parameter, the cylinder's Housing, asked by its binding as the part sees it:
    // Modelica reads no protected name from outside, OpenModelica refuses `lift.Housing`)
    let lift = shapes.iter().find(|s| s.inst == "lift").unwrap();
    let v = |n: &str| lift.values.iter().find(|(k, _)| k == n).and_then(|(_, v)| v.as_f64()).unwrap_or_else(|| panic!("{n}: {:?}", lift.values));
    assert!((v("Housing") - (v("Stroke") + 0.5 * v("Bore") + 44.0)).abs() < 1e-9, "{:?}", lift.values);
    let asks = MoLib::for_dir(None, &[]).shape_asks(station, "PickAndPlace", None);
    assert!(asks.decls.iter().any(|d| d.ends_with("= (lift.Stroke + 0.5 * lift.Bore + 44);")) && !asks.decls.iter().any(|d| d.contains("lift.Housing")), "{:?}", asks.decls);
    // (an array type's own dimensions, `Types.Axis n` a Real[3]: asked as an array, not refused)
    let lib = MoLib::for_dir(None, &[]);
    assert_eq!(lib.param_type("Modelica.Mechanics.MultiBody.Joints.Revolute", "n", 0).map(|t| t.1), Some(1));
}

/// What a run makes of a part of a look keeps its look: a part whose class binds a value (run as its
/// forceable copy, a class of the folder too); an array of none (`none[0]`: nothing asked) or of a
/// size its parameter makes 0 (the compile refuses the asks: run without them, said); a diagram of
/// a package of files (`within P;`), as written, not as saved; its class's look alone, in its package.
#[test]
fn a_look_survives_what_a_run_makes_of_its_part() {
    let root = std::env::temp_dir().join(format!("fabelica-look-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (dir, pkg) = (root.join("flat"), root.join("P"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&pkg).unwrap();
    let boxed = |within: &str| format!("{within}model Box\n  parameter Real L = 1;\n  Real h = L/2;\n  Real x(start = 0);\nequation\n  der(x) = 1;\n  annotation(__fabelica(shape3d(file = \"Box.scad\")));\nend Box;\n");
    for (d, w) in [(&dir, ""), (&pkg, "within P;\n")] {
        std::fs::write(d.join("Box.mo"), boxed(w)).unwrap();
        std::fs::write(d.join("Box.scad"), "L = 1; cube([L, 1, 1]);\n").unwrap();
    }
    let cell = |extra: &str| format!("model Cell\n  parameter Integer n = 0;\n  Box b(L = 2);\n  Box none[0];\n{extra}  annotation(experiment(StopTime = 0.1, Interval = 0.05));\nend Cell;\n");
    let insts = |st: &Started| st.shapes.iter().map(|s| s.inst.clone()).collect::<Vec<_>>();
    let st = start_telling(&load(&cell("")), Some(&dir), &[], 0.0, false, None, |_| {}, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(insts(&st), ["b"], "{:?}", st.log);
    assert!(st.shapes[0].values.contains(&("L".to_string(), 2.0.into())), "{:?}", st.shapes[0].values);
    let sized = cell("  Box some[n];\n  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});\n");
    let st = start_telling(&load(&sized), Some(&dir), &[], 0.0, false, None, |_| {}, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    assert!(insts(&st) == ["b", "some[]"] && st.shapes.iter().all(|s| s.values.is_empty()) && st.log.iter().any(|l| l.contains("3D view")), "{:?} {:?}", insts(&st), st.log);
    // (its World's up kept: the view upright all the same)
    assert_eq!(st.up, Some([0.0, 0.0, -1.0]), "{:?}", st.log);
    check_model(&sized, Some(&dir), &[]).unwrap_or_else(|e| panic!("{e:?}"));
    // (its Worlds: the model's own before a part's, none of an array of parts, `cells[n]` of none; one
    // a class inherits its own)
    std::fs::write(dir.join("St.mo"), "model St\n  inner Modelica.Mechanics.MultiBody.World world;\nend St;\n").unwrap();
    let line = "model Line\n  parameter Integer n = 0;\n  St st;\n  St cells[n];\n  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});\n  Box b;\n  annotation(experiment(StopTime = 0.1, Interval = 0.05));\nend Line;\n";
    let st = start_telling(&load(line), Some(&dir), &[], 0.0, false, None, |_| {}, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((insts(&st), st.up), (vec!["b".to_string()], Some([0.0, 0.0, -1.0])), "{:?}", st.log);
    std::fs::write(dir.join("Station.mo"), "model Station\n  extends St;\nend Station;\n").unwrap();
    assert!(MoLib::for_dir(Some(&dir), &[]).has_world("Station"));
    // (a part's mass into the Body at whose frame_a it is: a MultiBody Body, not a BodyBox; a class of
    // its own World seen alone, its up that World's)
    std::fs::write(dir.join("Arm.mo"), "model Arm\n  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});\n  Modelica.Mechanics.MultiBody.Parts.Body rod(m = 1);\n  Modelica.Mechanics.MultiBody.Parts.BodyBox box(r = {0.1, 0, 0});\nequation\n  connect(world.frame_b, rod.frame_a);\n  connect(world.frame_b, box.frame_a);\n  annotation(__fabelica(shape3d(file = \"Box.scad\", parts = {Part(name = \"rod.frame_a\", frame = \"rod.frame_a\", density = 1), Part(name = \"box.frame_a\", frame = \"box.frame_a\", density = 1)})));\nend Arm;\n").unwrap();
    let arm = MoLib::for_dir(Some(&dir), &[]).symbol("Arm").and_then(|d| d.shape3d).unwrap();
    assert_eq!(arm.parts.iter().map(|p| p.body.as_str()).collect::<Vec<_>>(), ["rod", ""]);
    let (_, _, _, up, _) = look_preview("Arm", "", "", 11, Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(up, Some([0.0, 0.0, -1.0]));
    // (a package's diagram: its part as the text has it, renamed since it was saved)
    std::fs::write(pkg.join("package.mo"), "package P\nend P;\n").unwrap();
    let saved = |inst: &str, l: &str| format!("within P;\nmodel M\n  P.Box {inst}(L = {l});\n  annotation(experiment(StopTime = 0.1, Interval = 0.05));\nend M;\n");
    std::fs::write(pkg.join("M.mo"), saved("b", "3")).unwrap();
    let st = start_telling(&load(&saved("c", "4")), Some(&pkg), &[], 0.0, false, None, |_| {}, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(insts(&st), ["c"], "{:?}", st.log);
    assert!(st.shapes[0].values.contains(&("L".to_string(), 4.0.into())), "{:?}", st.shapes[0].values);
    let (_, _, shapes, _, _) = look_preview("Box", "P.M", "L = 5", 11, Some(&pkg), &[]).unwrap_or_else(|e| panic!("{e}"));
    assert!(shapes.len() == 1 && shapes[0].values.contains(&("L".to_string(), 5.0.into())), "{shapes:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A station of the library's Handling parts (examples/PickAndPlace): each moves as its valve
/// tells it, in its time, and its end switches step the chain round; the frames put each part
/// where its look is drawn; their looks are the library's own files, given their parameters.
/// The inverted pendulum's look: its plant's MultiBody parts draw nothing (animation = false), its own
/// OpenSCAD file does, beside it as the start page writes the example's files (`EXAMPLE_FILES`): the
/// rail, the cart, the pendulum at their frames, the weight at its CenterOfMass; its World's up.
#[test]
fn the_inverted_pendulum_has_its_look() {
    let dir = std::env::temp_dir().join(format!("fabelica-pendulum-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (_, file, text) in EXAMPLE_FILES.iter().filter(|(e, f, _)| *e == "InvertedPendulum" && f.ends_with(".scad")) {
        std::fs::write(dir.join(file), text).unwrap();
    }
    let text = EXAMPLES.iter().find(|e| e.0 == "InvertedPendulum").unwrap().1;
    let (_, _, shapes, up, note) = doc_preview(&load(text), 6, Some(&dir), &[]).unwrap_or_else(|e| panic!("{e}"));
    let plant = shapes.iter().find(|s| s.inst == "plant").unwrap_or_else(|| panic!("{:?} {note}", shapes.iter().map(|s| &s.inst).collect::<Vec<_>>()));
    assert!(plant.shape.error.is_empty() && plant.shape.scad.contains("part == \"pivot.frame_b\"") && plant.shape.path.ends_with("InvertedPendulum.scad"), "{:?}", plant.shape.error);
    assert_eq!(plant.shape.parts.iter().map(|p| p.frame.as_str()).collect::<Vec<_>>(), ["world.frame_b", "slide.frame_b", "pivot.frame_b"]);
    assert!(plant.values.contains(&("CenterOfMass".to_string(), 0.42.into())), "{:?}", plant.values);
    assert_eq!(up, Some([0.0, -1.0, 0.0]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_station_of_handling_parts_runs() {
    let text = EXAMPLES.iter().find(|e| e.0 == "PickAndPlace").unwrap().1;
    let (end, ended) = std::sync::mpsc::channel();
    let st = start_telling(&load(text), None, &[], 0.0, false, None, move |t| if t.done { void(end.send(t.error)) }, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(st.shapes.iter().map(|s| s.inst.as_str()).collect::<Vec<_>>(), ["swivel", "lift", "gripper", "infeed", "outfeed"]);
    for s in &st.shapes {
        assert!(s.shape.error.is_empty() && s.shape.scad.starts_with("// Fabelica.Handling."), "{}: {}", s.inst, s.shape.error);
        // (the bundled library's: no file to edit, none to read again)
        assert!(s.shape.path.is_empty(), "{}", s.shape.path);
    }
    // (its protected Housing too: Stroke + Bore/2 + 44 mm)
    let lift = &st.shapes[1].values;
    assert!(lift.contains(&("Stroke".into(), 100.0.into())) && lift.contains(&("Housing".into(), 160.0.into())), "{lift:?}");
    assert_eq!(st.up, Some([0.0, 0.0, -1.0]));
    assert_eq!(ended.recv().unwrap(), None, "{:?}", st.log);
    let at = |n: &str, t: f64| { let (x, y) = trace(n, st.id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {:?}", st.log)); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    // (lower 0.5 s, grip 0.2 s, raise 0.5 s, turn 1 s, lower, release, raise, turn back: 4.4 s a round;
    // each at its steady speed: 200 mm/s, 50 mm/s each jaw, 180 deg/s)
    let steps: Vec<f64> = [0.25, 0.6, 1.0, 1.7, 2.5, 2.8, 3.2, 3.9, 4.6].iter().map(|&t| at("STEP", t)).collect();
    assert_eq!(steps, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 1.0]);
    let mid = (at("lift.Travel", 0.26), at("gripper.Opening", 0.6), at("swivel.Turned", 1.7));
    assert!((mid.0 - 52.0).abs() < 1.0 && (mid.1 - 5.0).abs() < 1.0 && (mid.2 - 90.0).abs() < 2.0, "{mid:?}");
    // (the gripper's flange: below the arm's end at home, 450 mm up less the cylinder's 175 mm, its
    // stroke lower out, across turned; jaw 1 Gap/2 + Opening off its axis, along y)
    let near = |n: &str, t: f64, v: f64| assert!((at(n, t) - v).abs() < 2e-3, "{n} at {t} s: {} (not {v})", at(n, t));
    near("gripper.frame_a.r_0[1]", 0.0, 0.25);
    near("gripper.frame_a.r_0[3]", 0.0, 0.275);
    near("gripper.frame_a.r_0[3]", 0.55, 0.175);
    near("gripper.frame_a.r_0[1]", 2.25, -0.25);
    near("gripper.jaw1.frame_a.r_0[2]", 0.0, 0.02);
    near("gripper.jaw1.frame_a.r_0[2]", 0.75, 0.01);
}

/// The servo assemblies: a rotary table on a linear axis's carriage, each to its target at its speed,
/// in position then; the table where the carriage took it, on its top; their looks the library's.
#[test]
fn a_linear_axis_carries_a_rotary_table() {
    let text = "model Axes\n  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});\n  Fabelica.Handling.LinearAxis axis(Stroke = 400, Speed = 250, Target = 300);\n  Fabelica.Handling.RotaryTable table(Speed = 90, Target = 90);\nequation\n  connect(world.frame_b, axis.frame_a);\n  connect(axis.frame_b, table.frame_a);\n  annotation(experiment(StopTime = 2, Interval = 0.01));\nend Axes;\n";
    let (end, ended) = std::sync::mpsc::channel();
    let st = start_telling(&load(text), None, &[], 0.0, false, None, move |t| if t.done { void(end.send(t.error)) }, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(st.shapes.iter().map(|s| s.inst.as_str()).collect::<Vec<_>>(), ["axis", "table"]);
    for s in &st.shapes {
        assert!(s.shape.error.is_empty() && s.shape.scad.starts_with("// Fabelica.Handling."), "{}: {}", s.inst, s.shape.error);
    }
    assert_eq!(ended.recv().unwrap(), None, "{:?}", st.log);
    let at = |n: &str, t: f64| { let (x, y) = trace(n, st.id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {:?}", st.log)); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    // (300 mm at 250 mm/s: 1.2 s and its approach; 90 deg at 90 deg/s: 1 s and its approach)
    assert!((at("axis.Travel", 0.6) - 150.0).abs() < 2.0 && (at("axis.Travel", 2.0) - 300.0).abs() < 0.5, "{}", at("axis.Travel", 2.0));
    assert!((at("table.Turned", 0.5) - 45.0).abs() < 1.0 && (at("table.Turned", 2.0) - 90.0).abs() < 0.1);
    assert_eq!((at("axis.InPosition", 0.6), at("axis.InPosition", 2.0), at("table.InPosition", 2.0)), (0.0, 1.0, 1.0));
    // (the plate's top: on the carriage's top, 40 mm along it, 60 + 120 mm up; its x turned to the world's y)
    let near = |n: &str, t: f64, v: f64| assert!((at(n, t) - v).abs() < 2e-3, "{n} at {t} s: {} (not {v})", at(n, t));
    near("table.frame_b.r_0[1]", 2.0, 0.34);
    near("table.frame_b.r_0[3]", 2.0, 0.18);
    near("table.frame_b.R.T[1,2]", 2.0, 1.0);
}

/// The indexing station example: its step chain moves the axis out, turns the table, brings the axis
/// back, turns the table back, each step on once the one it moved is in position, and starts over.
#[test]
fn an_indexing_station_runs() {
    let text = EXAMPLES.iter().find(|e| e.0 == "IndexingStation").unwrap().1;
    let (end, ended) = std::sync::mpsc::channel();
    let st = start_telling(&load(text), None, &[], 0.0, false, None, move |t| if t.done { void(end.send(t.error)) }, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(st.shapes.iter().map(|s| s.inst.as_str()).collect::<Vec<_>>(), ["axis", "table"]);
    assert_eq!(ended.recv().unwrap(), None, "{:?}", st.log);
    let (x, step) = trace("STEP", st.id, None).unwrap().unwrap();
    // (each step's first time: 1, 2, 3, 4 and 1 again)
    let changes: Vec<(f64, f64)> = x.iter().zip(&step).enumerate().filter(|(k, (_, s))| *k == 0 || step[k - 1] != **s).map(|(_, (t, s))| (*t, *s)).collect();
    assert_eq!(changes.iter().take(6).map(|c| c.1).collect::<Vec<_>>(), [1.0, 2.0, 3.0, 4.0, 1.0, 2.0], "{changes:?}");
    let at = |n: &str, t: f64| { let (x, y) = trace(n, st.id, None).unwrap().unwrap_or_else(|e| panic!("{e}: {:?}", st.log)); y[x.iter().position(|v| *v >= t - 1e-9).unwrap()] };
    // (out when it turns, turned when it comes back)
    let (t2, t3) = (changes[1].0, changes[2].0);
    assert!((at("axis.Position", t2) - 300.0).abs() < 0.5 && (at("table.Angle", t3) - 90.0).abs() < 0.1, "{} mm, {} deg", at("axis.Position", t2), at("table.Angle", t3));
    // (a round: out 1.32 s, a quarter turn 1.14 s, back 1.32 s, turn back 1.14 s)
    assert!((changes[4].0 - 4.92).abs() < 0.05, "a round: {} s", changes[4].0);
}

/// A run's parts of a 3D look, wherever they are in its model (a part of a part, an array's), their
/// parameters as the compiled model has them (worked out from the model's own, protected ones, a
/// Boolean as a number); not a part a condition leaves out; its World's gravity.
#[test]
fn a_run_reads_its_parts_parameters() {
    let dir = std::env::temp_dir().join(format!("fabelica-shape-values-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = |n: &str, t: &str| std::fs::write(dir.join(n), t).unwrap();
    file("Conveyor.mo", "model Conveyor\n  parameter Modelica.Units.SI.Length L = 1;\n  parameter Modelica.Units.SI.Length B = 0.3;\n  parameter Real P[:] = {1, 2};\n  annotation(__fabelica(shape3d(file = \"Conveyor.scad\")));\nend Conveyor;\n");
    file("Conveyor.scad", "L = 1000; B = 300;\ncube([L, B, 10]);\n");
    file("Station.mo", "model Station\n  parameter Real len = 1;\n  Conveyor conv(L = 2*len);\nend Station;\n");
    file("Cylinder.mo", "model Cylinder\n  parameter Modelica.Units.SI.Length stroke = 0.2;\n  parameter Boolean plate = true;\nprotected\n  parameter Modelica.Units.SI.Length housing = stroke + 0.06;\n  annotation(__fabelica(shape3d(file = \"Conveyor.scad\")));\nend Cylinder;\n");
    file("Bottle.mo", "model Bottle\n  type Kind = enumeration(Round, Square);\n  parameter Modelica.Units.SI.Diameter D = 0.07;\n  parameter Kind kind = Kind.Square;\n  parameter String label = \"x\";\n  annotation(__fabelica(shape3d(file = \"Conveyor.scad\")));\nend Bottle;\n");
    let text = "model Cell\n  parameter Real len = 0.8;\n  parameter Boolean spare = false;\n  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});\n  Station station(len = len);\n  Cylinder cyl(stroke = 0.25);\n  Bottle bottle[3](each D = 0.06);\n  Conveyor extra(L = 9) if spare;\n  Conveyor given(P = {3, 4.5, -6e-1});\n  Conveyor worked(P = {len, 2*len});\n  Real x(start = 0);\nequation\n  der(x) = 1;\n  annotation(experiment(StopTime = 0.1, Interval = 0.05));\nend Cell;\n";
    file("Cell.mo", text);
    let st = start_telling(&load(text), Some(&dir), &[], 0.0, false, None, |_| {}, Arc::new(|_| {})).unwrap_or_else(|e| panic!("{e}"));
    let got: Vec<(String, Vec<(String, serde_json::Value)>)> = st.shapes.iter().map(|s| (s.inst.clone(), s.values.clone())).collect();
    let v = |pairs: &[(&str, serde_json::Value)]| pairs.iter().map(|(n, x)| (n.to_string(), x.clone())).collect::<Vec<_>>();
    assert_eq!(got, vec![
        ("station.conv".to_string(), v(&[("L", 1.6.into()), ("B", 0.3.into()), ("P", vec![1.0, 2.0].into())])),
        ("cyl".to_string(), v(&[("stroke", 0.25.into()), ("plate", 1.0.into()), ("housing", 0.31.into())])),
        ("bottle[]".to_string(), v(&[("D", 0.06.into()), ("kind", "Square".into())])),
        // (an array given in numbers, by the part or its class: those, not read of the run; one worked out: read)
        ("given".to_string(), v(&[("L", 1.0.into()), ("B", 0.3.into()), ("P", vec![3.0, 4.5, -0.6].into())])),
        ("worked".to_string(), v(&[("L", 1.0.into()), ("B", 0.3.into()), ("P", vec![0.8, 1.6].into())])),
    ], "{:?}", st.log);
    // (a String: none, said)
    assert_eq!(st.shapes[2].skipped, vec!["label".to_string()]);
    assert_eq!(st.up, Some([0.0, 0.0, -1.0]));
    // (what reads them: not among the run's variables to plot)
    assert!(!st.names.iter().any(|n| n.starts_with("shape3d__")), "{:?}", st.names);
    // (a model without such a part: nothing asked, nothing said)
    let plain = start_telling(&load(EXAMPLES.iter().find(|e| e.0 == "TwoPointTemperature").unwrap().1), None, &[], 0.0, false, None, |_| {}, Arc::new(|_| {})).unwrap();
    assert!(plain.shapes.is_empty() && plain.up.is_none());
    // (a World alone, no part of a look: which way is up all the same)
    let world = "model W\n  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});\n  Real x(start = 0);\nequation\n  der(x) = 1;\n  annotation(experiment(StopTime = 0.1, Interval = 0.05));\nend W;\n";
    assert_eq!(start_telling(&load(world), None, &[], 0.0, false, None, |_| {}, Arc::new(|_| {})).unwrap().up, Some([0.0, 0.0, -1.0]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The start page's examples of the libraries: the MSL's models in its packages Examples that have
/// an experiment, in their own files and in a package's file; not their utilities, not the parts.
#[test]
fn the_libraries_examples_are_the_models_with_an_experiment() {
    let ex = MoLib::for_dir(None, &[]).examples();
    let has = |n: &str| ex.iter().any(|(q, _)| q == n);
    assert!(has("Modelica.Electrical.Analog.Examples.ChuaCircuit"), "{} examples", ex.len());
    assert!(has("Modelica.Blocks.Examples.PID_Controller")); // (Blocks/Examples.mo: one file for all)
    assert!(has("Modelica.Mechanics.MultiBody.Examples.Elementary.Pendulum"));
    assert!(!has("Modelica.Electrical.Analog.Examples.Utilities.Nand")); // (a part of examples: no experiment)
    assert!(ex.iter().all(|(q, _)| q.contains(".Examples.")));
    assert!(ex.len() > 300, "{} examples", ex.len());
    assert!(ex.iter().find(|(q, _)| q.ends_with(".ChuaCircuit")).is_some_and(|(_, d)| !d.is_empty()));
}

/// A library's circuits among its examples: the `.asc` files in the folders `Examples` of the packages
/// it loads, named from the package on (a repository that is one: by its class's name, not its tag's
/// folder; of two versions the one loaded), or by the folder's own name where it has none; not
/// elsewhere, not through a link.
#[test]
fn a_library_s_circuits_are_examples() {
    let root = std::env::temp_dir().join(format!("fabelica-asc-examples-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let lib = root.join("repo");
    let pkg = lib.join("modelica/lectures/HSD/Examples");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(lib.join("modelica/lectures/package.mo"), "package lectures\nend lectures;\n").unwrap();
    std::fs::write(pkg.join("RC.asc"), "Version 4\n").unwrap();
    std::fs::write(pkg.join("notes.txt"), "").unwrap();
    std::fs::create_dir_all(lib.join("docs")).unwrap();
    std::fs::write(lib.join("docs/Other.asc"), "Version 4\n").unwrap(); // (not in a package's Examples)
    #[cfg(unix)]
    std::os::unix::fs::symlink(lib.join("modelica"), lib.join("docs/models")).unwrap();
    // (a repository that is a package itself, in its tag's folder)
    let tagged = root.join("v1.2");
    std::fs::create_dir_all(tagged.join("Examples")).unwrap();
    std::fs::write(tagged.join("package.mo"), "package Circuits2\nend Circuits2;\n").unwrap();
    std::fs::write(tagged.join("Examples/Buck.asc"), "Version 4\n").unwrap();
    // (two versions in a folder: the higher one's)
    let both = root.join("libs");
    for v in ["Lib 1.0", "Lib 2.0"] {
        std::fs::create_dir_all(both.join(v).join("Examples")).unwrap();
        std::fs::write(both.join(v).join("package.mo"), "package Lib\nend Lib;\n").unwrap();
        std::fs::write(both.join(v).join("Examples/Amp.asc"), "Version 4\n").unwrap();
    }
    // (a folder of no package)
    let plain = root.join("circuits");
    std::fs::create_dir_all(plain.join("Examples")).unwrap();
    std::fs::write(plain.join("Examples/Filter.asc"), "Version 4\n").unwrap();
    // (a repository with its package in src/ and circuits of no package beside it)
    let mixed = root.join("my.course");
    std::fs::create_dir_all(mixed.join("src/MyLib")).unwrap();
    std::fs::write(mixed.join("src/MyLib/package.mo"), "package MyLib\nend MyLib;\n").unwrap();
    std::fs::create_dir_all(mixed.join("circuits/Examples")).unwrap();
    std::fs::write(mixed.join("circuits/Examples/Diode.asc"), "Version 4\n").unwrap();
    let got = asc_examples(&[lib.clone(), tagged.clone(), both.clone(), plain.clone(), mixed.clone()]);
    assert_eq!(
        got,
        vec![
            ("lectures.HSD.Examples.RC.asc".to_string(), pkg.join("RC.asc")),
            ("Circuits2.Examples.Buck.asc".to_string(), tagged.join("Examples/Buck.asc")),
            ("Lib.Examples.Amp.asc".to_string(), both.join("Lib 2.0/Examples/Amp.asc")),
            ("circuits.Examples.Filter.asc".to_string(), plain.join("Examples/Filter.asc")),
            ("my_course.circuits.Examples.Diode.asc".to_string(), mixed.join("circuits/Examples/Diode.asc")),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// A class of a package opened in its own file there (Open class of an MSL class, and on from it; a
/// project's package's): checked and run as that file, P.Q.Name, its package's classes by their
/// short names and its imports found; the editor's text in the file's place.
#[test]
fn a_class_of_a_package_in_its_own_file_checks() {
    let file = msl_dir().join("Modelica 4.1.0/Electrical/Analog/Interfaces/OnePort.mo");
    let text = std::fs::read_to_string(&file).unwrap();
    let dir = file.parent().unwrap();
    assert!(quick_check(&text, Some(dir), &[]).iter().all(|p| p.severity != "error"), "{:?}", quick_check(&text, Some(dir), &[]));
    assert!(check_model(&text, Some(dir), &[]).is_ok_and(|c| c.summary.starts_with("Modelica.Electrical.Analog.Interfaces.OnePort:")));
    // (a project's package: B by its short name, its edited text the one compiled)
    let root = std::env::temp_dir().join(format!("fabelica-package-file-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let pkg = root.join("P");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(pkg.join("package.mo"), "package P\nend P;\n").unwrap();
    std::fs::write(pkg.join("B.mo"), "within P;\nmodel B\n  Real x(start = 1, fixed = true);\nequation\n  der(x) = -x;\nend B;\n").unwrap();
    let a = "within P;\nmodel A\n  B b;\n  Real y = 2*b.x;\nend A;\n";
    std::fs::write(pkg.join("A.mo"), a).unwrap();
    let edited = a.replace("2*b.x", "3*b.x");
    let c = check_model(&edited, Some(&pkg), &[]).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(c.summary.starts_with("P.A: 2 equations, 2 unknowns, 1 of them states"), "{}", c.summary);
    let _ = std::fs::remove_dir_all(&root);
}

/// A package's class in its own file that places the Fabelica library's blocks (a library's
/// example opened from the start page): linearized through its dead time as the same diagram on
/// its own is, and exported. (Its `within` comes first: the library's text, its dead times cut
/// open, is a source root of its own there, not text before the class's.)
#[test]
fn a_class_of_a_package_in_its_own_file_is_linearized_and_exported() {
    let root = std::env::temp_dir().join(format!("fabelica-package-lin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let pkg = root.join("L");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(pkg.join("package.mo"), "package L\nend L;\n").unwrap();
    let m = "model M\n  Fabelica.Interfaces.RealInput U(start = 1) annotation(Placement(transformation(origin = {-60, 0}, extent = {{-2, -2}, {2, 2}})));\n  Fabelica.Automation.Control.DeadTime dead(T = 0.5) annotation(Placement(transformation(origin = {-20, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Automation.Control.LeadLag lag(K = 2, TLead = 0, TLag = 1) annotation(Placement(transformation(origin = {20, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Interfaces.RealOutput Y annotation(Placement(transformation(origin = {60, 0}, extent = {{-2, -2}, {2, 2}})));\nequation\n  connect(U, dead.U);\n  connect(dead.Y, lag.U);\n  connect(lag.Y, Y);\n  annotation(experiment(StopTime = 10, Interval = 0.05));\nend M;\n";
    let text = format!("within L;\n{m}");
    std::fs::write(pkg.join("M.mo"), &text).unwrap();
    let ask = LinAsk { inputs: vec!["U".into()], outputs: vec!["Y".into()], ..Default::default() };
    let alone = linearization(&load(m), None, &[], &ask).unwrap_or_else(|e| panic!("{e}"));
    let out = linearization(&load(&text), Some(&pkg), &[], &ask);
    let code = export_code(&text, Some(&pkg), &[], CodeTarget::St, 0.1, &root.join("st"));
    let _ = std::fs::remove_dir_all(&root);
    let out = out.unwrap_or_else(|e| panic!("{e}"));
    assert!(out.analysis.notes.iter().any(|n| n.starts_with("Dead time dead (0.5 s)")), "{:?}", out.analysis.notes);
    assert_eq!(out.lin.states, alone.lin.states);
    let (a, b) = (&alone.analysis.channels[0], &out.analysis.channels[0]);
    assert!(a.step.len() == b.step.len() && a.step.iter().zip(&b.step).all(|(x, y)| (x - y).abs() < 1e-9), "{:?} {:?}", &a.step[..5], &b.step[..5]);
    assert!(code.is_ok_and(|f| !f.is_empty()));
}


/// A text of the days fabelica was named nomosim, by the names now: its library as a word, its
/// annotations; a name that only holds it, as it is.
#[test]
fn a_text_of_nomosim_s_days_is_read_by_fabelica_s_names() {
    let old = "within Nomosim.Process;\nmodel M \"Nomosim's\"\n  Nomosim.Process.Pumps.Pump p annotation(__nomosim(shape3d(file = \"M.scad\")));\n  MyNomosim.X x;\n  NomosimRun r;\n  annotation(experiment(__nomosim_solver = \"bdf\"));\nend M;\n";
    let new = renamed(old.to_string());
    assert_eq!(new, "within Fabelica.Process;\nmodel M \"Fabelica's\"\n  Fabelica.Process.Pumps.Pump p annotation(__fabelica(shape3d(file = \"M.scad\")));\n  MyNomosim.X x;\n  NomosimRun r;\n  annotation(experiment(__fabelica_solver = \"bdf\"));\nend M;\n");
    assert_eq!(renamed("model N\nend N;\n".into()), "model N\nend N;\n");
    assert_eq!(decode("model A\n  Nomosim.Interfaces.RealInput u;\nend A;\n".as_bytes()), "model A\n  Fabelica.Interfaces.RealInput u;\nend A;\n");
}

/// A project of nomosim's days converted on disk: its diagram, its package's files, its local library
/// folder's, its nomosim.json as fabelica.json; each original kept once; nothing more the second time.
#[test]
fn a_project_of_nomosim_s_days_is_converted() {
    let root = std::env::temp_dir().join(format!("fabelica-convert-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (dir, lib) = (root.join("project"), root.join("mylib"));
    std::fs::create_dir_all(dir.join("Pkg")).unwrap();
    std::fs::create_dir_all(lib.join("L")).unwrap();
    std::fs::write(dir.join("Plant.mo"), "model Plant\n  Nomosim.Process.Pumps.Pump p;\nend Plant;\n").unwrap();
    std::fs::write(dir.join("Pkg/package.mo"), "package Pkg\nend Pkg;\n").unwrap();
    std::fs::write(dir.join("Pkg/Unit.mo"), "within Pkg;\nmodel Unit\n  Nomosim.Interfaces.RealInput u;\nend Unit;\n").unwrap();
    std::fs::write(dir.join("Clean.mo"), "model Clean\nend Clean;\n").unwrap();
    std::fs::write(lib.join("L/package.mo"), "package L\n  model V annotation(__nomosim(shape3d(file = \"V.scad\")));\n  end V;\nend L;\n").unwrap();
    std::fs::write(dir.join("nomosim.json"), "{\"libraries\": [\"../mylib\", \"github:a/b@v1\"]}\n").unwrap();
    assert_eq!(project_file(&dir), dir.join("nomosim.json"));
    let canon = |v: Vec<std::path::PathBuf>| { let mut v: Vec<_> = v.into_iter().map(|p| std::fs::canonicalize(p).unwrap()).collect(); v.sort(); v };
    let changed = canon(convert_nomosim_project(&dir));
    let want = canon(vec![dir.join("fabelica.json"), dir.join("Plant.mo"), dir.join("Pkg/Unit.mo"), lib.join("L/package.mo")]);
    assert_eq!(changed, want);
    assert!(std::fs::read_to_string(dir.join("Plant.mo")).unwrap().contains("Fabelica.Process.Pumps.Pump p;"));
    assert!(std::fs::read_to_string(lib.join("L/package.mo")).unwrap().contains("__fabelica(shape3d"));
    assert!(std::fs::read_to_string(dir.join(".nomosim-backup/Plant.mo")).unwrap().contains("Nomosim.Process"));
    assert!(dir.join(".nomosim-backup/nomosim.json").is_file() && !dir.join("nomosim.json").exists() && project_file(&dir) == dir.join("fabelica.json"));
    assert!(!dir.join(".nomosim-backup/Clean.mo").exists());
    assert!(convert_nomosim_project(&dir).is_empty(), "a second time: nothing");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_node_where_a_drain_meets_two_tank_ports_above_their_bottoms_is_said() {
    // (fabelica#30: LevelFlowRig's drain through V2 and T2's overflow at one node with T1's return:
    // above their levels both ports take in, the drain went in part back up into T2)
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../examples"));
    let rig = EXAMPLES.iter().find(|e| e.0 == "LevelFlowRig").unwrap().1;
    assert!(super::check::shared_upper_ports(rig, Some(dir), &[]).is_empty());
    let old = rig.replace("NumberOfPorts = 3, PortHeights = {0, 0.066, 0.066}", "NumberOfPorts = 2, PortHeights = {0, 0.066}").replace("connect(t2.N[2], t1.N[3])", "connect(t2.N[2], t1.N[2])");
    let said = super::check::shared_upper_ports(&old, Some(dir), &[]);
    assert!(said.len() == 1 && said[0].message.contains("`t1.N[2]`") && said[0].message.contains("`t2.N[2]`"), "{said:?}");
    // (by the default heights too: N[1] at the bottom, the others above)
    let bare = old.replace(", PortHeights = {0, 0.066}", "");
    assert_eq!(super::check::shared_upper_ports(&bare, Some(dir), &[]).len(), 1);
    // (no example has such a node)
    for (name, text) in EXAMPLES {
        let said = super::check::shared_upper_ports(text, Some(dir), &[]);
        assert!(said.is_empty(), "{name}: {said:?}");
    }
}

#[test]
fn a_star_wheel_carries_bottles_from_belt_to_belt() {
    let text = EXAMPLES.iter().find(|e| e.0 == "StarWheelTransfer").unwrap().1;
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none() && log.iter().any(|l| l.starts_with("material flow: Rapier, 2 belts, 1 source, 5 machine parts")), "{stopped:?} {log:?}");
    // (each bottle into a pocket, round on the plate, out onto the outfeed and into the bin: none
    // falls; the table turned on past 180 deg, its quaternion's sign flipping, nothing thrown)
    let f = super::flow_stats(id).unwrap();
    let n = |p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    assert!(n("/fell_off") == 0.0 && n("/sinks/bin/taken") >= 12.0, "{f}");
    assert!(*trace("table.Turned", id, None).unwrap().unwrap().1.last().unwrap() > 680.0);
    // (all standing, on the belts or the plate, in their pockets at the pitch circle's 150 mm)
    for t in [12.0, 25.0, 38.0] {
        let w = super::workpieces(id, Some(t));
        assert!(w.len() >= 8 && w.iter().all(|x| (x.1[2] - 0.375).abs() < 0.008 && 1.0 - 2.0 * (x.2[1] * x.2[1] + x.2[2] * x.2[2]) > 0.99), "{t}: {w:?}");
        assert!(w.iter().filter(|x| ((x.1[0] * x.1[0] + x.1[1] * x.1[1]).sqrt() - 0.15).abs() < 0.01 && x.1[1] < -0.01).count() >= 4, "{t}: {w:?}");
    }
}

/// A star wheel of its parameters (fabelica#36): two sheets 2 mm thick, ten U pockets (parallel flanks,
/// rounded mouths) out to a rim beyond the pitch circle, a hub, holes for its look; the physics of the
/// same OpenSCAD drawing as its look, without the holes: StarWheelTransfer's bottles go round in it as
/// in the disc, none deeper than 1 mm into it.
#[test]
fn a_star_wheel_of_sheets_and_u_pockets_carries_bottles_as_its_look_has_it() {
    let text = EXAMPLES.iter().find(|e| e.0 == "StarWheelTransfer").unwrap().1
        .replace("StarWheel wheel(Diameter = 300, Pockets = 12, PocketDiameter = 64, Thickness = 50)", "StarWheel wheel(Diameter = 300, OuterDiameter = 350, Pockets = 10, PocketDiameter = 64, MouthWidth = 64, EdgeRadius = 8, Thickness = 2, Sheets = 2, SheetSpacing = 30, HubDiameters = {100}, HubBottoms = {0}, HubTops = {32}, HoleRadii = {105, 125}, HoleAngles = {0, 18}, HoleDiameters = {15, 15})")
        .replace("IntegerConstant pocket(k = 30)", "IntegerConstant pocket(k = 36)");
    assert!(text.contains("MouthWidth") && text.contains("k = 36"));
    let (id, _, log, stopped) = run_to_end_given(&load(&text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none() && !log.iter().any(|l| l.contains("into parts deeper") || l.contains("held by")), "{stopped:?} {log:?}");
    let f = super::flow_stats(id).unwrap();
    let n = |p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    assert!(n("/fell_off") == 0.0 && n("/sinks/bin/taken") >= 12.0 && f.pointer("/into_parts/wheel/deepest_mm").and_then(|v| v.as_f64()).unwrap_or(0.0) < 1.0, "{f}");
    // (standing in their pockets, between the U's bottom and the rim guide: 148 to 153 mm out)
    let w = super::workpieces(id, Some(25.0));
    assert!(w.iter().filter(|x| ((x.1[0] * x.1[0] + x.1[1] * x.1[1]).sqrt() - 0.15).abs() < 0.006 && x.1[1] < -0.01).count() >= 3, "{w:?}");
}

#[test]
fn a_filling_turntable_fills_checks_tags_and_rejects() {
    let text = EXAMPLES.iter().find(|e| e.0 == "FillingTurntable").unwrap().1;
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none(), "{stopped:?} {log:?}");
    // (the bad ones, kind 2, pushed off into `rejected`, none of them at the end; none falls, none spills)
    let f = super::flow_stats(id).unwrap();
    let n = |p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    assert!(n("/fell_off") == 0.0 && n("/sinks/good/taken") >= 8.0 && n("/sinks/good/kind2") == 0.0 && n("/sinks/rejected/taken") >= 2.0 && n("/sinks/rejected/kind2") == n("/sinks/rejected/taken") && n("/fillers/filler/spilled_ml") == 0.0, "{f}");
    let series = |v: &str| trace(v, id, None).unwrap().unwrap().1;
    // (the proximity sensor 250 mm over the plate sees a bottle's top, 150 mm up, at 100 mm, but for its
    // edge as it comes and goes; nothing: its Range)
    let (present, distance) = (series("seated.Present"), series("seated.Distance"));
    let on: Vec<f64> = present.iter().zip(&distance).filter(|(p, _)| **p > 0.5).map(|(_, d)| *d).collect();
    assert!(on.len() > 1000 && on.iter().filter(|d| (**d - 100.0).abs() < 1.0).count() as f64 > 0.95 * on.len() as f64, "{on:?}");
    assert!(present.iter().zip(&distance).all(|(p, d)| *p > 0.5 || *d == 150.0));
    // (each bottle the camera saw at the stopped table full; the tags written 1 or 2, read back on the outfeed)
    let (content, still, seen) = (series("inspect.Content"), series("table.InPosition"), series("inspect.Present"));
    assert!((0..content.len()).filter(|&k| seen[k] > 0.5 && still[k] > 0.5).all(|k| (content[k] - 250.0).abs() < 1.0), "{content:?}");
    let read = series("reader.Data");
    assert!(read.iter().any(|d| *d == 1.0) && read.iter().any(|d| *d == 2.0) && read.iter().all(|d| [0.0, 1.0, 2.0].contains(d)), "{read:?}");
    assert!(series("reader.Uid").iter().any(|u| *u > 0.0));
    // (an inductive sensor instead: it sees no glass, the table never turns)
    let ind = text.replace("Proximity seated(Range = 150)", "Proximity seated(Range = 150, Principle = Fabelica.Handling.SensingPrinciple.Inductive)").replace("StopTime = 60", "StopTime = 8");
    assert!(ind.contains("Inductive"));
    let (iid, ..) = run_to_end_given(&load(&ind), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(trace("seated.Present", iid, None).unwrap().unwrap().1.iter().all(|p| *p < 0.5) && trace("table.Turned", iid, None).unwrap().unwrap().1.iter().all(|t| *t < 1e-6));
}

#[test]
fn a_gripper_sets_caps_on_the_bottles() {
    // (a second camera, its field the good sink's box: each bottle seen in the step the sink takes it)
    let text = &EXAMPLES.iter().find(|e| e.0 == "CappingTurntable").unwrap().1
        .replace("  Fabelica.Handling.WorkpieceSink good(", "  Fabelica.Handling.Camera atGood(Length = 300, Width = 300, Height = 200) annotation(Placement(transformation(origin = {300, -20}, extent = {{-12, -12}, {12, 12}})));\n  Fabelica.Handling.WorkpieceSink good(")
        .replace("  connect(toGood.frame_b, good.frame_a);", "  connect(toGood.frame_b, good.frame_a);\n  connect(toGood.frame_b, atGood.frame_a);");
    assert!(text.contains("atGood.frame_a"));
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none(), "{stopped:?} {log:?}");
    // (each bottle capped: the good ones at the end, the bad ones pushed off, none falls; a bottle
    // and its cap taken as one, a cap no lead time of its own)
    let f = super::flow_stats(id).unwrap();
    let n = |p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    assert!(n("/fell_off") == 0.0 && n("/sinks/good/taken") >= 8.0 && n("/sinks/good/kind2") == 0.0 && n("/sinks/rejected/taken") >= 1.0 && n("/sinks/rejected/kind2") == n("/sinks/rejected/taken"), "{f}");
    assert!(n("/taken") == n("/sinks/good/taken") + n("/sinks/rejected/taken"), "{f}");
    // (a cap set on its bottle one with it from then on: all let go are taken, set on others or on their way)
    assert!(n("/set_on") >= n("/taken") && n("/let_go") == n("/taken") + n("/set_on") + n("/fell_off") + n("/on_their_way"), "{f}");
    // (the caps have no Volume, but no filler fills one: nothing said of it)
    assert!(!log.iter().any(|l| l.contains("no Volume")), "{log:?}");
    let series = |v: &str| trace(v, id, None).unwrap().unwrap().1;
    // (the camera sees each bottle at the standing table filled and closed, not its cap)
    let (closed, content, seen, still) = (series("inspect.Closed"), series("inspect.Content"), series("inspect.Present"), series("table.InPosition"));
    let at: Vec<usize> = (0..seen.len()).filter(|&k| seen[k] > 0.5 && still[k] > 0.5).collect();
    assert!(at.len() > 100 && at.iter().all(|&k| closed[k] > 0.5 && (content[k] - 250.0).abs() < 1.0), "{:?}", at.iter().map(|&k| (closed[k], content[k])).collect::<Vec<_>>());
    // (the one at the good sink: each bottle closed and full as the sink takes it, the assembly kept
    // till the step's outputs)
    let (closed, content, seen) = (series("atGood.Closed"), series("atGood.Content"), series("atGood.Present"));
    let at: Vec<usize> = (0..seen.len()).filter(|&k| seen[k] > 0.5).collect();
    assert!(at.len() >= 8 && at.iter().all(|&k| closed[k] > 0.5 && (content[k] - 250.0).abs() < 1.0), "{:?}", at.iter().map(|&k| (closed[k], content[k])).collect::<Vec<_>>());
    // (a cap on its bottle: straight on top, its middle 82.5 mm over the bottle's, half each one's height)
    let w = super::workpieces(id, Some(40.0));
    // (the caps, class 2, set down: but the one in the magazine at (0.47, -0.075), the one in the gripper)
    let caps: Vec<_> = w.iter().filter(|x| x.5 == 2 && ((x.1[0] - 0.47).powi(2) + (x.1[1] + 0.075).powi(2)).sqrt() > 0.05 && (x.1[2] - 0.4575).abs() < 0.003).collect();
    assert!(caps.len() >= 2 && caps.iter().all(|c| w.iter().any(|b| (b.1[2] - 0.375).abs() < 0.003 && ((b.1[0] - c.1[0]).powi(2) + (b.1[1] - c.1[1]).powi(2)).sqrt() < 0.002)), "{w:?}");
    // (the reader reads the bottle's tag, not its cap's: steady while one is under it)
    let (present, data) = (series("reader.Present"), series("reader.Data"));
    assert!((1..data.len()).filter(|&k| present[k] > 0.5 && present[k - 1] > 0.5).all(|k| data[k] == data[k - 1]), "{data:?}");
}

#[test]
fn a_fixture_of_an_stl_file_carries_a_cube() {
    // (a plate 400 mm square, 20 mm thick, an STL file of its own, on a rotary table's plate turning a
    // quarter from 1 s on: a cube let go on it 150 mm off the axis rides round with it)
    let dir = std::env::temp_dir().join(format!("fabelica-fixture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (lo, hi) = ([-0.2f32, -0.2, 0.0], [0.2f32, 0.2, 0.02]);
    let corner = |i: usize| [if i & 1 != 0 { hi[0] } else { lo[0] }, if i & 2 != 0 { hi[1] } else { lo[1] }, if i & 4 != 0 { hi[2] } else { lo[2] }];
    // (binary, its header beginning with "solid" as some exporters write it: binary by its size)
    let mut stl = b"solid plate".to_vec();
    stl.resize(80, 0);
    stl.extend(12u32.to_le_bytes());
    for q in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
        for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            stl.extend([0u8; 12]);
            t.iter().flat_map(|v| corner(*v)).for_each(|x| stl.extend(x.to_le_bytes()));
            stl.extend([0u8; 2]);
        }
    }
    std::fs::write(dir.join("plate.stl"), &stl).unwrap();
    // (the same, its faces wound inward: turned, as its volume says)
    let mut inward = stl.clone();
    for k in 0..12 {
        let at = 84 + 50 * k + 12;
        let (a, b) = (inward[at + 12..at + 24].to_vec(), inward[at + 24..at + 36].to_vec());
        inward[at + 12..at + 24].copy_from_slice(&b);
        inward[at + 24..at + 36].copy_from_slice(&a);
    }
    std::fs::write(dir.join("inward.stl"), &inward).unwrap();
    let place = |k: i32| format!("annotation(Placement(transformation(origin = {{{}, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})))", 30 * k);
    let text = |file: &str| format!("model OnFixture\n  inner Modelica.Mechanics.MultiBody.World world(n = {{0, 0, -1}}) {};\n  Fabelica.Handling.WorkpieceSource source(Period = 100) {};\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {{0.15, 0, 0.162}}, animation = false) {};\n  Fabelica.Handling.RotaryTable table(Diameter = 100, Height = 120, Speed = 45) {};\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation lift(r = {{0, 0, 0.02}}, animation = false) {};\n  Fabelica.Handling.Fixture plate(File = \"{file}\") {};\n  Modelica.Blocks.Sources.RealExpression target(y = if time > 1 then 90 else 0) {};\nequation\n  connect(world.frame_b, toSource.frame_a);\n  connect(toSource.frame_b, source.frame_a);\n  connect(world.frame_b, table.frame_a);\n  connect(table.frame_b, lift.frame_a);\n  connect(lift.frame_b, plate.frame_a);\n  connect(target.y, table.Target);\n  annotation(experiment(StopTime = 4, Interval = 0.01));\nend OnFixture;\n", place(0), place(1), place(2), place(3), place(4), place(5), place(6));
    let (id, _, log, stopped) = run_to_end_given(&load(&text(&format!("file://{}", dir.join("plate.stl").display()))), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none() && log.iter().any(|l| l.starts_with("material flow: Rapier, 0 belts, 1 source, 2 machine parts")), "{stopped:?} {log:?}");
    // (on the plate's top, 160 mm up: the cube's middle 185 mm; where it was let go, then a quarter round)
    let w = super::workpieces(id, Some(0.9));
    assert!(w.len() == 1 && (w[0].1[0] - 0.15).abs() < 0.003 && w[0].1[1].abs() < 0.003 && (w[0].1[2] - 0.185).abs() < 0.003, "{w:?}");
    let w = super::workpieces(id, None);
    let (r, a) = ((w[0].1[0].powi(2) + w[0].1[1].powi(2)).sqrt(), w[0].1[1].atan2(w[0].1[0]).to_degrees());
    assert!(w.len() == 1 && (r - 0.15).abs() < 0.01 && (a - 90.0).abs() < 5.0 && (w[0].1[2] - 0.185).abs() < 0.003, "{w:?}");
    // (the same plate as an OpenSCAD file (fabelica#35), in mm, a hole through it off the cube's way:
    // read by fabelica itself, the same ride; its pieces as an STL for the 3D view)
    std::fs::write(dir.join("plate.scad"), "difference() {\n    translate([-200, -200, 0]) cube([400, 400, 20]);\n    translate([-100, 0, -1]) cylinder(h = 22, r = 20);\n}\n").unwrap();
    let scad = format!("file://{}", dir.join("plate.scad").display());
    let (cid, _, clog, cstopped) = run_to_end_given(&load(&text(&scad)), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(cstopped.is_none() && clog.iter().any(|l| l.starts_with("material flow: plate: its OpenSCAD file as ")), "{cstopped:?} {clog:?}");
    let w = super::workpieces(cid, None);
    let (r, a) = ((w[0].1[0].powi(2) + w[0].1[1].powi(2)).sqrt(), w[0].1[1].atan2(w[0].1[0]).to_degrees());
    assert!(w.len() == 1 && (r - 0.15).abs() < 0.01 && (a - 90.0).abs() < 5.0 && (w[0].1[2] - 0.185).abs() < 0.003, "{w:?}");
    let look = super::class_file::shape_file(&scad, None, &[]).unwrap();
    assert!(u32::from_le_bytes(look[..4].try_into().unwrap()) > 12, "the view's look of it");
    // (a plate of no friction: the cube stays where it was let go as the plate turns under it)
    let slick = text(&format!("file://{}", dir.join("plate.stl").display())).replace("Fixture plate(File", "Fixture plate(Friction = 0, File");
    let (sid, ..) = run_to_end_given(&load(&slick), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let w = super::workpieces(sid, None);
    assert!(w.len() == 1 && w[0].1[1].atan2(w[0].1[0]).to_degrees().abs() < 10.0, "{w:?}");
    // (Collision Convex: the plate, one part, convex, its hull: the cube carried the same; the log says it)
    let hull = text(&format!("file://{}", dir.join("plate.stl").display())).replace("Fixture plate(File", "Fixture plate(Collision = Fabelica.Handling.FixtureCollision.Convex, File");
    let (hid, _, hlog, _) = run_to_end_given(&load(&hull), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let w = super::workpieces(hid, None);
    let (r, a) = ((w[0].1[0].powi(2) + w[0].1[1].powi(2)).sqrt(), w[0].1[1].atan2(w[0].1[0]).to_degrees());
    assert!(w.len() == 1 && (r - 0.15).abs() < 0.01 && (a - 90.0).abs() < 5.0 && (w[0].1[2] - 0.185).abs() < 0.003, "{w:?}");
    assert!(hlog.iter().any(|l| l == "material flow: plate: its 12 triangles as 1 convex pieces (1 parts convex, 0 cut into prisms)"), "{hlog:?}");
    // (two parts, one flat: a hull each, the flat one's flat)
    let v = |x: f32, y: f32, z: f32| rapier3d::prelude::Vector::new(x, y, z);
    let c = [v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(1.0, 1.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0), v(1.0, 0.0, 1.0), v(1.0, 1.0, 1.0), v(0.0, 1.0, 1.0)];
    let mut two: Vec<[rapier3d::prelude::Vector; 3]> = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]].iter().map(|t| t.map(|i| c[i])).collect();
    two.push([v(3.0, 0.0, 0.0), v(4.0, 0.0, 0.0), v(4.0, 1.0, 0.0)]);
    // (and one of no area, its corners on a line, as CAD files have: left out, not a mesh in the
    // Fixture's compound, which Parry refuses)
    two.push([v(6.0, 0.0, 0.0), v(7.0, 0.0, 0.0), v(8.0, 0.0, 0.0)]);
    let (pieces, made) = super::convex::pieces(&two, true);
    // (the flat one open, no section to cut: its hull, flat, counted as not closed)
    assert!(pieces.len() == 2 && made == super::convex::Made { convex: 1, open: 1, none: 1, ..Default::default() }, "{} {made:?}", pieces.len());
    // (a path of its own, no scheme, the diagram not saved: as it is)
    let (iid, ..) = run_to_end_given(&load(&text(&dir.join("inward.stl").display().to_string())), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let w = super::workpieces(iid, Some(0.9));
    assert!(w.len() == 1 && (w[0].1[2] - 0.185).abs() < 0.003, "{w:?}");
    // (a Friction it cannot read, an expression: said, 0.3 taken; a sensor in an array: taken, by its
    // path, not said to be left out)
    let odd = text(&format!("file://{}", dir.join("plate.stl").display())).replace("Fixture plate(File", "Fixture plate(Friction = 0.1*1, File").replace("equation\n", "  Fabelica.Handling.Proximity near[1];\n  Fabelica.Handling.LightBarrier gate(Width = 500) annotation(Placement(transformation(origin = {300, 0}, extent = {{-10, -10}, {10, 10}})));\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toGate(r = {-0.15, 0, 0.15}, animation = false) annotation(Placement(transformation(origin = {330, 0}, extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(world.frame_b, near[1].frame_a);\n  connect(world.frame_b, toGate.frame_a);\n  connect(toGate.frame_b, gate.frame_a);\n");
    let (oid, _, olog, _) = run_to_end_given(&load(&odd), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(olog.iter().any(|l| l.starts_with("material flow: plate's Friction 0.1 * 1 is no number")) && !olog.iter().any(|l| l.contains("left out")), "{olog:?}");
    // (a light barrier whose beam passes through the plate, a machine part: not blocked by it)
    assert!(trace("gate.Blocked", oid, None).unwrap().unwrap().1.iter().all(|b| *b < 0.5));
    // (a text STL as three's loader takes it: a byte order mark, a tab after `vertex`)
    let text_stl = "\u{feff}solid t\n facet normal 0 0 1\n  outer loop\n   vertex\t0 0 0\n   vertex 1 0 0\n   vertex 0 1 0\n  endloop\n endfacet\nendsolid t\n";
    assert_eq!(super::flow::stl_triangles(text_stl.as_bytes()).map(|t| t.len()), Ok(1));
    // (a corner of nan: said, not NaN bodies in a Fixture's physics)
    assert_eq!(super::flow::stl_triangles(text_stl.replace("vertex 1 0 0", "vertex nan 0 0").as_bytes()).map(|t| t.len()), Err("a corner not a finite number (nan, inf)".into()));
    // (a binary one whose header begins with "solid", two bytes after its triangle: binary)
    let mut bin = b"solid part".to_vec();
    bin.resize(80, b' ');
    bin.extend(1u32.to_le_bytes());
    bin.extend([0u8; 12]);
    for x in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
        bin.extend(x.to_le_bytes());
    }
    bin.extend([0u8; 4]);
    assert_eq!(super::flow::stl_triangles(&bin).map(|t| t.len()), Ok(1));
    // (a body, wound outward or inward, its faces one-sided; a sheet, a surface, two-sided)
    let v = |x: f32, y: f32, z: f32| rapier3d::prelude::Vector::new(x, y, z);
    let c = [v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(1.0, 1.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0), v(1.0, 0.0, 1.0), v(1.0, 1.0, 1.0), v(0.0, 1.0, 1.0)];
    let cube: Vec<[rapier3d::prelude::Vector; 3]> = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]].iter().map(|t| t.map(|i| c[i])).collect();
    let inward: Vec<_> = cube.iter().map(|t| [t[0], t[2], t[1]]).collect();
    let (out, vo) = super::flow::body(&cube);
    let (inn, vi) = super::flow::body(&inward);
    assert!(out && vo > 0.0 && inn && vi < 0.0, "{vo} {vi}");
    assert!(!super::flow::body(&cube[..2]).0 && !super::flow::body(&cube[4..10]).0);
    // (no file, a file that is none: said)
    let e = run_to_end_given(&load(&text("")), None, &[], &Default::default()).map(|r| r.3).unwrap_or_else(Some).unwrap_or_default();
    assert!(e.contains("plate: its File is to name an STL or OpenSCAD file"), "{e}");
    let e = run_to_end_given(&load(&text(&format!("file://{}", dir.join("none.stl").display()))), None, &[], &Default::default()).map(|r| r.3).unwrap_or_else(Some).unwrap_or_default();
    assert!(e.contains("plate: its File, ") && e.contains("none.stl"), "{e}");
    // (a parameter's name for File: said, not looked up as a file of that name)
    let named = text("x").replace("Fixture plate(File = \"x\")", "Fixture plate(File = plateFile)").replace("equation\n", "  parameter String plateFile = \"plate.stl\";\nequation\n");
    let e = run_to_end_given(&load(&named), Some(&dir), &[], &Default::default()).map(|r| r.3).unwrap_or_else(Some).unwrap_or_default();
    assert!(e.contains("a String in quotes") && e.contains("plateFile"), "{e}");
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cube_rides_a_linear_axis_and_a_swivel_turns_in_the_flow() {
    // (a cube let go onto the carriage, which runs 300 mm along x: the cube with it, on its top; a
    // swivel's arm turning beside it, a machine part too)
    let text = "model AxisRide\n  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) annotation(Placement(transformation(origin = {30, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Handling.WorkpieceSource source(Period = 100) annotation(Placement(transformation(origin = {60, 0}, extent = {{-10, -10}, {10, 10}})));\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {0.04, 0, 0.065}, animation = false) annotation(Placement(transformation(origin = {90, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Handling.LinearAxis axis(Stroke = 400, Speed = 200, Height = 60) annotation(Placement(transformation(origin = {120, 0}, extent = {{-10, -10}, {10, 10}})));\n  Fabelica.Handling.Swivel swivel(Reach = 200, Height = 400, Angle = 90) annotation(Placement(transformation(origin = {150, 0}, extent = {{-10, -10}, {10, 10}})));\n  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSwivel(r = {0, 0.5, 0}, animation = false) annotation(Placement(transformation(origin = {180, 0}, extent = {{-10, -10}, {10, 10}})));\n  Modelica.Blocks.Sources.RealExpression target(y = if time > 1 then 300 else 0) annotation(Placement(transformation(origin = {210, 0}, extent = {{-10, -10}, {10, 10}})));\n  Modelica.Blocks.Sources.BooleanExpression turn(y = time > 1) annotation(Placement(transformation(origin = {240, 0}, extent = {{-10, -10}, {10, 10}})));\nequation\n  connect(world.frame_b, toSource.frame_a);\n  connect(toSource.frame_b, source.frame_a);\n  connect(world.frame_b, axis.frame_a);\n  connect(world.frame_b, toSwivel.frame_a);\n  connect(toSwivel.frame_b, swivel.frame_a);\n  connect(target.y, axis.Target);\n  connect(turn.y, swivel.Turn);\n  annotation(experiment(StopTime = 4, Interval = 0.01));\nend AxisRide;\n";
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none() && log.iter().any(|l| l.starts_with("material flow: Rapier, 0 belts, 1 source, 2 machine parts")), "{stopped:?} {log:?}");
    let w = super::workpieces(id, Some(0.9));
    assert!(w.len() == 1 && (w[0].1[0] - 0.04).abs() < 0.005 && (w[0].1[2] - 0.085).abs() < 0.003, "{w:?}");
    let w = super::workpieces(id, None);
    assert!(w.len() == 1 && (w[0].1[0] - 0.34).abs() < 0.03 && (w[0].1[2] - 0.085).abs() < 0.003, "{w:?}");
}

#[test]
fn an_openscad_file_deep_odd_or_degenerate_drawn_read_and_exported_without_bringing_the_app_down() {
    let dir = std::env::temp_dir().join(format!("fabelica-scad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // (a module 2500 calls deep: its look walked on a small thread's stack as on the evaluator's)
    let deep = "module c(n) { if (n > 0) translate([0, 0, 1]) c(n - 1); else cube(1); } c(2500);".to_string();
    let look = std::thread::Builder::new().stack_size(2 << 20).spawn(move || super::flow::scad_look(&deep, None, &[], false)).unwrap().join().unwrap().unwrap();
    assert_eq!(u32::from_le_bytes(look[..4].try_into().unwrap()), 12);
    // (a file in Windows-1252, its comment's "ö" a byte of its own: read as the 3D view reads a look)
    let latin = dir.join("latin.scad");
    std::fs::write(&latin, b"// H\xf6he\ncube(2);\n").unwrap();
    assert!(super::class_file::shape_file(&latin.display().to_string(), None, &[]).is_ok());
    // (a "#" in an absolute path's folder: its name, not a fragment; a relative name's fragment off)
    // (absolute on each system: `/Users/…` is none on Windows)
    let hashed = dir.join("C#").join("Robot.scad").display().to_string();
    assert_eq!(super::class_file::file_part(&hashed), hashed);
    assert_eq!(super::class_file::file_part("piston.stl#v2"), "piston.stl");
    assert!(super::flow::is_scad(&hashed));
    // (an offset shrunk to nothing, a square of no area, a turn by no angle: exported all the same,
    // the cube beside them in it)
    let odd = dir.join("odd.scad");
    std::fs::write(&odd, "linear_extrude(5) offset(delta = -6) square(10);\ntranslate([20, 0, 0]) linear_extrude(5) square([10, 0]);\nrotate_extrude(angle = 0) translate([5, 0]) square(1);\ntranslate([40, 0, 0]) cube(2);\n").unwrap();
    let step = dir.join("odd.step");
    super::shape_export(&odd, &[], &step).unwrap();
    assert!(std::fs::metadata(&step).is_ok_and(|m| m.len() > 1000));
    std::fs::remove_dir_all(&dir).ok();
}

/// The Fab21 model factory's bottle (fabelica#36): a class of its own, 42.1 mm across and 76.6 mm high, its
/// heel rounded by 4 mm: a queue of them on a belt, in a channel, against a stop stands upright, their middles
/// at half their height, none deeper than 1 mm into the stop.
#[test]
fn the_fab21_bottle_queues_upright_at_its_own_size() {
    let text = r#"model Fab21Queue "Fab21 bottles on a belt against a stop"
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) annotation(Placement(transformation(origin = {40, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Conveyor belt(Length = 600, Width = 60, Height = 300, Speed = 100) annotation(Placement(transformation(origin = {80, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.BooleanConstant run(k = true) annotation(Placement(transformation(origin = {120, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.WorkpieceSource source(Workpiece = "Fabelica.Handling.Fab21Bottle", Period = 0.8) annotation(Placement(transformation(origin = {160, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {0.04, 0, 0.3}, animation = false) annotation(Placement(transformation(origin = {200, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Guide stop(Length = 120, Thickness = 10, Bottom = 5, Top = 60) annotation(Placement(transformation(origin = {240, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedRotation toStop(r = {0.505, -0.06, 0.3}, n = {0, 0, 1}, angle = 90, animation = false) annotation(Placement(transformation(origin = {280, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Channel channel(Length = 500, ChannelWidth = 44.1, ProfileWidth = 8.5, ProfileHeight = 16) "Its rails: a queue pressed on a stop does not buckle out sideways" annotation(Placement(transformation(origin = {320, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toChannel(r = {0, 0, 0.3}, animation = false) annotation(Placement(transformation(origin = {360, 0}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(world.frame_b, toChannel.frame_a);
  connect(toChannel.frame_b, channel.frame_a);
  connect(world.frame_b, belt.frame_a);
  connect(run.y, belt.Run);
  connect(world.frame_b, toSource.frame_a);
  connect(toSource.frame_b, source.frame_a);
  connect(world.frame_b, toStop.frame_a);
  connect(toStop.frame_b, stop.frame_a);
  annotation(experiment(StopTime = 10, Interval = 0.01));
end Fab21Queue;"#;
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let f = super::flow_stats(id).unwrap();
    assert!(stopped.is_none() && f["fell_off"] == 0 && f.pointer("/into_parts/stop/deepest_mm").and_then(|v| v.as_f64()).unwrap_or(0.0) < 1.0 && !log.iter().any(|l| l.contains("into parts deeper")), "{stopped:?} {f} {log:?}");
    let w = super::workpieces(id, Some(10.0));
    assert!(w.len() >= 8 && w.iter().all(|x| (x.1[2] - 0.3383).abs() < 0.002 && 1.0 - 2.0 * (x.2[1] * x.2[1] + x.2[2] * x.2[2]) > 0.99), "{w:?}");
}

/// A lead-in at an offset belt's entry into a star wheel, a channel, a guide ring and a dead plate (fabelica#36
/// steps 5 and 6), StarWheelEntry: Fab21 bottles on a belt 100 mm off the wheel's axis, between the rails of a
/// channel; the lead-in, 4 mm in their way, pushes each over, the belt brings it into the pocket waiting, the
/// wheel turns four pockets on over the dead plate, carrying them in their pockets inside the ring: none deeper
/// than 2 mm into a part for more than a moment (a step's depth where a bottle runs up, about 1 mm, at most 2,
/// is a contact's give or measured across the seam of two of the wheel's pieces), the lead-in touched.
#[test]
fn a_lead_in_at_an_offset_belt_brings_the_bottles_into_the_star_wheel() {
    let entry = EXAMPLES.iter().find(|e| e.0 == "StarWheelEntry").unwrap().1;
    let (id, _, log, stopped) = run_to_end_given(&load(entry), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let f = super::flow_stats(id).unwrap();
    let deep = |part: &str| f.pointer(&format!("/into_parts/{part}/deepest_mm")).and_then(|v| v.as_f64()).unwrap_or(0.0);
    assert!(stopped.is_none() && f["fell_off"] == 0 && !log.iter().any(|l| l.contains("held by") || l.contains("into parts deeper")), "{stopped:?} {f} {log:?}");
    let lasting = |part: &str| f.pointer(&format!("/into_parts/{part}/steps")).and_then(|v| v.as_u64()).unwrap_or(0);
    assert!(deep("leadIn") > 0.2 && ["leadIn", "wheel", "ring", "channel", "plate"].iter().all(|p| lasting(p) < 3), "{f}");
    assert!((*trace("table.Angle", id, None).unwrap().unwrap().1.last().unwrap() + 120.0).abs() < 0.5);
    // (in their pockets at the end: the one at the entry, 217 deg, and three carried round to 187, 157, 127)
    let w = super::workpieces(id, Some(14.0));
    let home = |a: f32| w.iter().any(|x| { let (px, py) = (x.1[0], x.1[1]); ((px * px + py * py).sqrt() - 0.15).abs() < 0.003 && ((py.atan2(px).to_degrees() - a + 540.0).rem_euclid(360.0) - 180.0).abs() < 2.0 });
    assert!([217.0, 187.0, 157.0, 127.0].iter().all(|a| home(*a)), "{w:?}");
}

/// Workpieces in parts (fabelica#36): a queue of bottles a belt presses against a stop goes no deeper into
/// it than a contact gives (under 1 mm), the run's statistics saying how deep; a star wheel turning against
/// a bottle a pocket holds in a corner of walls stops, its table Blocked, a part it carries a tenth of the
/// bottle's width (6 mm) in it, not turning through it.
#[test]
fn a_queue_and_a_held_bottle_go_no_deeper_into_parts_than_a_contact_gives() {
    const QUEUE: &str = r#"model Queue "A belt carrying bottles against a stop across its end: how deep the queue presses them into it"
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) annotation(Placement(transformation(origin = {40, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Conveyor belt(Length = 1000, Width = 100, Height = 300, Speed = 100) annotation(Placement(transformation(origin = {80, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.BooleanConstant run(k = true) annotation(Placement(transformation(origin = {120, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.WorkpieceSource source(Workpiece = "Fabelica.Handling.Bottle", Period = 1) annotation(Placement(transformation(origin = {160, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {0.05, 0, 0.3}, animation = false) annotation(Placement(transformation(origin = {200, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Guide stop(Length = 200, Thickness = 10, Bottom = 5, Top = 100) annotation(Placement(transformation(origin = {240, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedRotation toStop(r = {0.905, -0.1, 0.3}, n = {0, 0, 1}, angle = 90, animation = false) annotation(Placement(transformation(origin = {280, 0}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(world.frame_b, belt.frame_a);
  connect(run.y, belt.Run);
  connect(world.frame_b, toSource.frame_a);
  connect(toSource.frame_b, source.frame_a);
  connect(world.frame_b, toStop.frame_a);
  connect(toStop.frame_b, stop.frame_a);
  annotation(experiment(StopTime = 16, Interval = 0.01));
end Queue;"#;
    const HELD: &str = r#"model Held "A star wheel turning against a bottle half in a pocket's mouth that a wall keeps from giving way: its table is to stand, not to turn through it"
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1}) annotation(Placement(transformation(origin = {40, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.RotaryTable table(Diameter = 10, Height = 100, Speed = 45) annotation(Placement(transformation(origin = {80, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.StarWheel wheel(Diameter = 300, Pockets = 6, PocketDiameter = 64, Thickness = 20) annotation(Placement(transformation(origin = {120, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.RealExpression target(y = if time > 1 then 60 else 0) annotation(Placement(transformation(origin = {160, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Conveyor floor(Length = 400, Width = 300, Height = 100, Speed = 100) annotation(Placement(transformation(origin = {200, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Blocks.Sources.BooleanConstant off(k = false) annotation(Placement(transformation(origin = {240, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.WorkpieceSource source(Workpiece = "Fabelica.Handling.Bottle", Period = 100) annotation(Placement(transformation(origin = {280, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {0.15, 0, 0.1}, animation = false) annotation(Placement(transformation(origin = {320, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Guide wall(Length = 200, Thickness = 10, Bottom = 5, Top = 100) annotation(Placement(transformation(origin = {360, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toWall(r = {0.12, 0.036, 0.1}, animation = false) annotation(Placement(transformation(origin = {400, 0}, extent = {{-10, -10}, {10, 10}})));
  Fabelica.Handling.Guide outside(Length = 200, Thickness = 10, Bottom = 5, Top = 100) annotation(Placement(transformation(origin = {500, 0}, extent = {{-10, -10}, {10, 10}})));
  Modelica.Mechanics.MultiBody.Parts.FixedRotation toOutside(r = {0.186, -0.1, 0.1}, n = {0, 0, 1}, angle = 90, animation = false) annotation(Placement(transformation(origin = {540, 0}, extent = {{-10, -10}, {10, 10}})));
equation
  connect(world.frame_b, toOutside.frame_a);
  connect(toOutside.frame_b, outside.frame_a);
  connect(world.frame_b, table.frame_a);
  connect(table.frame_b, wheel.frame_a);
  connect(target.y, table.Target);
  connect(world.frame_b, floor.frame_a);
  connect(off.y, floor.Run);
  connect(world.frame_b, toSource.frame_a);
  connect(toSource.frame_b, source.frame_a);
  connect(world.frame_b, toWall.frame_a);
  connect(toWall.frame_b, wall.frame_a);
  annotation(experiment(StopTime = 4, Interval = 0.01));
end Held;"#;
    let (id, _, log, stopped) = run_to_end_given(&load(QUEUE), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let f = super::flow_stats(id).unwrap();
    let deep = |f: &serde_json::Value, part: &str| f.pointer(&format!("/into_parts/{part}/deepest_mm")).and_then(|v| v.as_f64()).unwrap_or(0.0);
    assert!(stopped.is_none() && f["let_go"].as_u64() >= Some(14) && f.pointer("/sources/source/blocked").and_then(|v| v.as_f64()) > Some(0.0) && deep(&f, "stop") < 1.0 && !log.iter().any(|l| l.contains("into parts deeper")), "{stopped:?} {f} {log:?}");
    let (id, _, log, stopped) = run_to_end_given(&load(HELD), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let f = super::flow_stats(id).unwrap();
    let angle = *trace("table.Angle", id, None).unwrap().unwrap().1.last().unwrap();
    assert!(stopped.is_none() && angle < 10.0 && deep(&f, "wheel") > 6.0 && deep(&f, "wheel") < 8.0 && log.iter().any(|l| l.starts_with("material flow: table held by a workpiece 1 time")), "{angle} {f} {log:?}");
}

/// A model that `extends` another shows that one's parts and connections in its diagram, as Modelica
/// tools draw them: the base's components and connections from its own text, in a package's file
/// among other classes, their classes by their full names as the base sees them; a base's base too.
#[test]
fn a_derived_model_draws_what_it_inherits() {
    let dir = std::env::temp_dir().join(format!("fabelica-inherited-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Plant.mo"), r#"package Plant "A plant"
  model Pump "A pump"
    Modelica.Blocks.Interfaces.RealInput u annotation(Placement(transformation(origin = {-100, 0}, extent = {{-10, -10}, {10, 10}})));
  end Pump;
  model Core "Its source"
    Modelica.Blocks.Sources.Constant c(k = 1) annotation(Placement(transformation(origin = {-60, 0}, extent = {{-10, -10}, {10, 10}})));
  end Core;
  model Base "The plant"
    extends Core;
    Pump pump annotation(Placement(transformation(origin = {20, 0}, extent = {{-10, -10}, {10, 10}})));
    Pump spare(u = 2);
    Pump row[2](u = {1, 2});
    parameter Real k = 1;
    model Inner "a class defined inside"
    end Inner;
  equation
    connect(c.y, pump.u) annotation(Line(points = {{-49, 0}, {10, 0}}));
  end Base;
end Plant;
"#).unwrap();
    let station = "model Station \"The station\"\n  extends Plant.Base;\nend Station;\n";
    let got = MoLib::for_dir(Some(&dir), &[]).with_text(station).inherited_items("Station");
    let _ = std::fs::remove_dir_all(&dir);
    let names: Vec<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Plant.Core", "Plant.Base"], "{got:?}");
    let syms = |k: usize| got[k].1.iter().filter_map(|it| match it { Item::Sym { sym, attrs, .. } => Some((attrs["InstName"].as_str(), sym.as_str())), _ => None }).collect::<Vec<_>>();
    assert_eq!((syms(0), syms(1)), (vec![("c", "Modelica.Blocks.Sources.Constant")], vec![("pump", "Plant.Pump"), ("spare", "Plant.Pump"), ("row", "Plant.Pump")]));
    // (a part of no placement, a tool's model with no diagram: there, marked to be laid out; a parameter not)
    assert!(got[1].1.iter().any(|it| matches!(it, Item::Sym { attrs, .. } if attrs["InstName"] == "spare" && attrs.get("Unplaced").is_some() && attrs["Modifiers"] == "u = 2")), "{:?}", got[1].1);
    assert!(got[1].1.iter().any(|it| matches!(it, Item::Conn { a, b, .. } if a == "c.y" && b == "pump.u")), "{:?}", got[1].1);
    // (a model that extends nothing: nothing)
    assert!(MoLib::for_dir(None, &[]).with_text("model M\nend M;\n").inherited_items("M").is_empty());
}

/// A factory of stations is one material flow: its parts at any depth of the model (inside a station,
/// inherited by one, in an array of stations, an array of bins), each by its path, all in one Rapier
/// world. Station a's source lets a cube go every 2 s onto its belt, b's belt takes it on from a's end
/// into the bin behind it; the two stations of the array `line` each feed their own bin of `bins`.
/// Each part's outputs reach the model: b's barrier, line[2]'s, the sources' and bins' counts.
#[test]
fn a_factory_of_stations_is_one_material_flow() {
    let text = r#"model Factory "Stations in a hierarchy, one material flow"
  model Station "A belt 1 m long and a light barrier at 0.8 m, standing on its frame_a"
    Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a "Where it stands";
    Fabelica.Handling.Conveyor belt(Length = 1000, Width = 150, Height = 300, Speed = 200);
    Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBarrier(r = {0.8, 0, 0.325}, animation = false);
    Fabelica.Handling.LightBarrier barrier(Width = 250);
    Modelica.Blocks.Sources.BooleanConstant run(k = true);
  equation
    connect(frame_a, belt.frame_a);
    connect(frame_a, toBarrier.frame_a);
    connect(toBarrier.frame_b, barrier.frame_a);
    connect(run.y, belt.Run);
  end Station;
  model Feeder "A station with a source over its belt's start"
    extends Station;
    Fabelica.Handling.WorkpieceSource source(Size = 50, Mass = 0.2, Period = 2);
    Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {0.1, 0, 0.305}, animation = false);
  equation
    connect(frame_a, toSource.frame_a);
    connect(toSource.frame_b, source.frame_a);
  end Feeder;
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});
  Feeder a "The first station, its source";
  Station b "The second, its belt on from the first's end";
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toB(r = {1.0, 0, 0}, animation = false);
  Fabelica.Handling.WorkpieceSink bin(Length = 300, Width = 300, Height = 200);
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBin(r = {2.15, 0, 0}, animation = false);
  Feeder line[2] "Two more, side by side, 1 m apart across";
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toLine[2](r = {{0, 1, 0}, {0, 2, 0}}, each animation = false);
  Fabelica.Handling.WorkpieceSink bins[2](each Length = 300, each Width = 300, each Height = 200);
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toBins[2](r = {{1.15, 1, 0}, {1.15, 2, 0}}, each animation = false);
equation
  connect(world.frame_b, a.frame_a);
  connect(world.frame_b, toB.frame_a);
  connect(toB.frame_b, b.frame_a);
  connect(world.frame_b, toBin.frame_a);
  connect(toBin.frame_b, bin.frame_a);
  for i in 1:2 loop
    connect(world.frame_b, toLine[i].frame_a);
    connect(toLine[i].frame_b, line[i].frame_a);
    connect(world.frame_b, toBins[i].frame_a);
    connect(toBins[i].frame_b, bins[i].frame_a);
  end for;
  annotation(experiment(StopTime = 20, Interval = 0.01));
end Factory;
"#;
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none() && log.iter().any(|l| l.starts_with("material flow: Rapier, 4 belts, 3 sources")) && !log.iter().any(|l| l.contains("left out")), "{stopped:?} {log:?}");
    let f = super::flow_stats(id).unwrap();
    let n = |p: &str| f.pointer(p).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    assert!(n("/let_go") == 30.0 && n("/fell_off") == 0.0 && n("/sinks/bin/taken") >= 5.0 && n("/sinks/bins[1]/taken") >= 7.0 && n("/sinks/bins[2]/taken") >= 7.0, "{f}");
    assert!(["a.barrier", "b.barrier", "line[1].barrier", "line[2].barrier"].iter().all(|b| f["barriers"].get(b).is_some()), "{f}");
    // (the model sees them: a barrier inside a station, one inside an array's element, the counts)
    let ons = |name: &str| {
        let v = trace(name, id, None).unwrap().unwrap().1;
        (1..v.len()).filter(|&k| v[k] > 0.5 && v[k - 1] < 0.5).count()
    };
    assert!(ons("b.barrier.Blocked") >= 5 && ons("line[2].barrier.Blocked") >= 7, "{} {}", ons("b.barrier.Blocked"), ons("line[2].barrier.Blocked"));
    let last = |name: &str| *trace(name, id, None).unwrap().unwrap().1.last().unwrap();
    assert!(last("a.source.Count") == 10.0 && last("line[1].source.Count") == 10.0 && last("bins[2].Count") >= 7.0, "{} {} {}", last("a.source.Count"), last("line[1].source.Count"), last("bins[2].Count"));
    // (its parameters given from outside, as the compile takes them: station a's source its Workpiece by
    // a's modifier, the line's by the extends clause of their class; the line's size a parameter)
    let varied = text.replace("  Feeder a \"", "  Feeder a(source(Workpiece = \"Fabelica.Handling.Bottle\")) \"")
        .replace("  end Feeder;\n", "  end Feeder;\n  model CapFeeder \"A feeder of caps\"\n    extends Feeder(source(Workpiece = \"Fabelica.Handling.Cap\"));\n  end CapFeeder;\n")
        .replace("  Feeder line[2]", "  parameter Integer nLine = 2;\n  CapFeeder line[nLine]").replace("toLine[2]", "toLine[nLine]").replace("bins[2](", "bins[nLine](").replace("toBins[2]", "toBins[nLine]").replace("1:2 loop", "1:nLine loop");
    let (vid, _, vlog, vstopped) = run_to_end_given(&load(&varied), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    let looks: Vec<String> = super::flow::workpiece_looks(vid).into_iter().map(|c| c.name).collect();
    let g = super::flow_stats(vid).unwrap();
    assert!(vstopped.is_none() && looks.iter().any(|n| n == "Fabelica.Handling.Bottle") && looks.iter().any(|n| n == "Fabelica.Handling.Cap") && g["sinks"].get("bins[2]").is_some() && g["sources"].get("line[2].source").is_some(), "{looks:?} {g} {vlog:?}");
}

/// A mobile robot with a belt on top (MobileRobotTransfer): docked at belt A's end its belt takes a cube
/// on, it drives 1.5 m across with it, its belt carrying it along, and gives it off onto belt B, which
/// carries it into the bin; it drives back for the next one. Its Present while one is on it.
#[test]
fn a_mobile_robot_carries_workpieces_between_belts() {
    let text = EXAMPLES.iter().find(|e| e.0 == "MobileRobotTransfer").unwrap().1;
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none() && log.iter().any(|l| l.starts_with("material flow: Rapier, 2 belts, 1 source, 1 machine part")), "{stopped:?} {log:?}");
    let f = super::flow_stats(id).unwrap();
    assert!(f["let_go"] == 5 && f["fell_off"] == 0 && f["sinks"]["bin"]["taken"] == 2, "{f}");
    let series = |n: &str| trace(n, id, None).unwrap().unwrap();
    let (t, y) = series("robot.PosY");
    let present = series("robot.Present").1;
    // (at belt B, 1.5 m across, with a cube on its belt; back at belt A by the end of each round)
    let at_b: Vec<f64> = (1..t.len()).filter(|&k| y[k] > 1499.5 && y[k - 1] <= 1499.5).map(|k| t[k]).collect();
    assert!(at_b.len() >= 2 && (at_b[0] - 10.3).abs() < 0.5 && present[t.iter().position(|x| *x >= at_b[0]).unwrap()] > 0.5, "{at_b:?}");
    assert!(*series("Collected").1.last().unwrap() == 2.0);
}

/// A MultiBody shape inside a part of the model's own class is drawn as its modifiers say, as one the
/// diagram places is: the run tells the 3D view each one's path, class and the modifiers its look goes by
/// (`shapeType`, `extra`), its declaration's and those from outside, the outermost first; those the diagram
/// places itself not (it knows them), nor a station's other parts.
#[test]
fn shapes_inside_a_part_tell_what_they_are() {
    let text = r#"model Hall "A station of a box and a cone, a sphere of the hall's own"
  model Station
    Modelica.Mechanics.MultiBody.Interfaces.Frame_a frame_a;
    Modelica.Mechanics.MultiBody.Visualizers.FixedShape panel(shapeType = "box", length = 0.2, width = 0.1, height = 0.05);
    Modelica.Mechanics.MultiBody.Visualizers.FixedShape funnel(shapeType = "cone", extra = 0.4, length = 0.1, width = 0.1, height = 0.1);
    Modelica.Blocks.Sources.Constant k(k = 1);
  equation
    connect(frame_a, panel.frame_a);
    connect(frame_a, funnel.frame_a);
  end Station;
  inner Modelica.Mechanics.MultiBody.World world;
  Station st(funnel(extra = 0.3));
  Modelica.Mechanics.MultiBody.Visualizers.FixedShape own(shapeType = "sphere");
equation
  connect(world.frame_b, st.frame_a);
  connect(world.frame_b, own.frame_a);
end Hall;"#;
    let got = MoLib::for_dir(None, &[]).msl_shapes(text, "Hall");
    assert!(got.iter().any(|(p, c, m)| p == "st.panel" && c == "Modelica.Mechanics.MultiBody.Visualizers.FixedShape" && m == r#"shapeType = "box""#), "{got:?}");
    assert!(got.iter().any(|(p, _, m)| p == "st.funnel" && m.starts_with(r#"extra = 0.3, shapeType = "cone""#)), "the outermost extra first: {got:?}");
    assert_eq!(got.len(), 2, "not the diagram's own, nor the station's block: {got:?}");
}

/// A fluid net's heights close round each loop (fabelica#37): a pump up into a tank above, back down
/// by a hand valve into the tank below; its pipes' Rise and its tanks' PortHeights, by hand 85 mm off,
/// said at the port where the loop does not close; given by the model's parameters so that it closes,
/// or not given at all (a net that leaves heights out), nothing said.
#[test]
fn a_loops_heights_close() {
    let net = |up: &str, back: &str| {
        format!(
            r#"model Loop "Up into a tank above, back down by a hand valve"
  parameter Real Z1 = 0.872 "The low tank's bottom";
  parameter Real Z2 = 1.23 "The high tank's bottom";
  Fabelica.Process.Net.NetMedium water annotation(Placement(transformation(origin = {{0, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));
  Fabelica.Process.Vessels.StorageTank low(Volume = 0.01, ShellLength = 0.277, NumberOfPorts = 2, PortHeights = {{0, 0.15}}) annotation(Placement(transformation(origin = {{30, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));
  Fabelica.Process.Pumps.Pump pump annotation(Placement(transformation(origin = {{45, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));
  Fabelica.Process.Fittings.Pipe up(Diameter = 12, Length = 1.5, Rise = {up}) annotation(Placement(transformation(origin = {{60, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));
  Fabelica.Process.Vessels.StorageTank high(Volume = 0.003, ShellLength = 0.235, NumberOfPorts = 2, PortHeights = {{0, 0.235}}) annotation(Placement(transformation(origin = {{90, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));
  Fabelica.Process.Fittings.Pipe back(Diameter = 12, Length = 0.6, Rise = {back}) annotation(Placement(transformation(origin = {{120, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));
  Fabelica.Process.Valves.Valve hand(Kvs = 2) annotation(Placement(transformation(origin = {{150, 0}}, extent = {{{{-10, -10}}, {{10, 10}}}})));
equation
  connect(low.N[1], pump.A);
  connect(pump.B, up.A);
  connect(up.B, high.N[2]);
  connect(high.N[1], back.A);
  connect(back.B, hand.A);
  connect(hand.B, low.N[2]);
  connect(water.A, pump.A);
end Loop;"#
        )
    };
    let said = |t: &str| lint_items(&load(t), None, &[]).into_iter().filter(|f| f.message.contains("do not close")).collect::<Vec<_>>();
    let off = said(&net("0.73", "-0.26"));
    assert!(off.len() == 1 && off[0].message.contains("by 0.085 m") && !off[0].error, "{off:?}");
    assert!(said(&net("(Z2 + 0.235 - Z1)", "Z1 + 0.15 - Z2")).is_empty(), "closing by its parameters");
    assert!(said(&net("0", "0")).is_empty(), "a net that gives no heights is not said to");
}

/// A source's release rising at a sample instant of the model lets go one workpiece (fabelica#38): the
/// material flow writes its counts at that instant, an input event the model's `when` reads, which
/// re-read `time > 0.5` at 0.5 itself before rumoca a6c12d933: the release fell back to false until the
/// next sample made a second rising edge, a second workpiece.
#[test]
fn a_release_at_a_sample_instant_lets_go_one() {
    let text = r#"model RelTwice "A source's Release rising at a sample instant of the model"
  inner Modelica.Mechanics.MultiBody.World world(n = {0, 0, -1});
  Fabelica.Handling.WorkpieceSource source(Period = 0, Release = time > 0.5);
  Fabelica.Handling.Conveyor belt(Length = 1000, Width = 100, Height = 300, Speed = 100, Run = true, Reverse = false);
  Modelica.Mechanics.MultiBody.Parts.FixedTranslation toSource(r = {0.1, 0, 0.301}, animation = false);
  discrete Integer k(start = 0, fixed = true);
equation
  when sample(0, 0.1) then
    k = pre(k) + 1;
  end when;
  connect(world.frame_b, belt.frame_a);
  connect(world.frame_b, toSource.frame_a);
  connect(toSource.frame_b, source.frame_a);
  annotation(experiment(StopTime = 1.5, Interval = 0.02));
end RelTwice;
"#;
    let (id, _, log, stopped) = run_to_end_given(&load(text), None, &[], &Default::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(stopped.is_none(), "{stopped:?} {log:?}");
    let f = super::flow_stats(id).unwrap();
    assert_eq!(f["let_go"].as_f64(), Some(1.0), "{f}");
    let (t, v) = trace("source.Release", id, None).unwrap().unwrap();
    assert!(t.iter().zip(&v).all(|(t, v)| (*v > 0.5) == (*t >= 0.5 - 1e-9)), "{:?}", t.iter().zip(&v).filter(|(t, _)| **t > 0.4 && **t < 0.7).collect::<Vec<_>>());
}

/// Logic.And and Logic.Or with fewer than four inputs: a negation set for an input they do not have changes
/// nothing (an absent input is its gate's neutral value, true for &, false for >=1).
#[test]
fn a_gate_s_absent_input_is_not_negated() {
    let at = run_at("model Gates\n  Fabelica.Automation.Logic.And a(U1 = true, U2 = true, NotU3 = true, NotU4 = true);\n  Fabelica.Automation.Logic.Or o(U1 = false, U2 = false, NotU3 = true);\n  Fabelica.Automation.Logic.And a3(N = 3, U1 = true, U2 = true, U3 = false, NotU3 = true);\n  annotation(experiment(StopTime = 1, Interval = 0.5));\nend Gates;\n");
    assert!(at("a.Y", 0.5) == 1.0 && at("o.Y", 0.5) == 0.0 && at("a3.Y", 0.5) == 1.0, "and {} or {} and3 {}", at("a.Y", 0.5), at("o.Y", 0.5), at("a3.Y", 0.5));
}
