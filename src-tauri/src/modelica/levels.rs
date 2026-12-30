//! Design levels (fabelica#43), the first slice: a loop plan generated from the diagram's 4-20 mA output
//! links (Fabelica.Automation.Instrumentation.OutputLoop) and a small project standard (fabelica.json's
//! `standard`): for each loop its output card and channel, its terminals, its cable, and whether the
//! card's voltage carries the signal's whole range through the cable and the positioner. Read only: a
//! proposal, each entry with the rule it comes from; where the diagram's own link says otherwise (the
//! cross-section it simulates), a finding, never an edit. What the rules do not check is said with it.
// ponytail: four rules written out, one link class; a rule engine, other loop types (AI, fieldbus) and
// edits kept against a new derivation (three-way) when this one has shown its worth

use super::*;

/// The link class a loop is planned for.
pub(super) const LINK: &str = "Fabelica.Automation.Instrumentation.OutputLoop";

/// Copper's resistivity, Ohm mm2/m, at 20 °C.
const COPPER: f64 = 0.0175;

/// What a generated loop plan takes from the project: the output card, the terminal strip, the cables
/// by length, the cores' colours, the cabinet.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Standard {
    pub card: String,
    pub channels: usize,
    pub strip: String,
    pub first_terminal: usize,
    /// (up to this length in m, its type, a core's cross-section in mm2), shortest first
    pub cables: Vec<(f64, String, f64)>,
    pub cores: [String; 2],
    pub cabinet: String,
}

impl Default for Standard {
    fn default() -> Self {
        Standard {
            card: "AO 8 × 4-20 mA".into(),
            channels: 8,
            strip: "X1".into(),
            first_terminal: 1,
            cables: vec![(300.0, "2 × 0.75 mm², shielded".into(), 0.75), (1000.0, "2 × 1.5 mm², shielded".into(), 1.5)],
            cores: ["white".into(), "brown".into()],
            cabinet: "CAB1".into(),
        }
    }
}

/// The standard as the project gives it (`standard` in fabelica.json), the default where it gives none;
/// and the keys taken from the default.
pub(super) fn standard(v: &serde_json::Value) -> (Standard, Vec<&'static str>) {
    let d = Standard::default();
    let mut defaulted = vec![];
    let mut s = d.clone();
    let text = |k: &'static str, def: &str, out: &mut Vec<&'static str>| v[k].as_str().map(String::from).unwrap_or_else(|| (out.push(k), def.to_string()).1);
    s.card = text("card", &d.card, &mut defaulted);
    s.strip = text("strip", &d.strip, &mut defaulted);
    s.cabinet = text("cabinet", &d.cabinet, &mut defaulted);
    match v["channels"].as_u64().filter(|n| *n > 0) {
        Some(n) => s.channels = n as usize,
        None => defaulted.push("channels"),
    }
    match v["first_terminal"].as_u64() {
        Some(n) => s.first_terminal = n as usize,
        None => defaulted.push("first_terminal"),
    }
    let cables: Option<Vec<(f64, String, f64)>> = v["cables"].as_array().map(|a| a.iter().filter_map(|c| Some((c["up_to_m"].as_f64()?, c["type"].as_str()?.to_string(), c["cross_section"].as_f64()?))).collect()).filter(|c: &Vec<_>| !c.is_empty());
    match cables {
        Some(mut c) => {
            c.sort_by(|a, b| a.0.total_cmp(&b.0));
            s.cables = c;
        }
        None => defaulted.push("cables"),
    }
    match v["cores"].as_array().filter(|a| a.len() == 2).and_then(|a| Some([a[0].as_str()?.to_string(), a[1].as_str()?.to_string()])) {
        Some(c) => s.cores = c,
        None => defaulted.push("cores"),
    }
    (s, defaulted)
}

/// A number of a link's: its modifier's, else its class's default (`None`: one written that is no number).
fn number(mods: &[(String, String)], name: &str, default: f64) -> Option<f64> {
    match mods.iter().find(|(k, _)| k == name) {
        Some((_, v)) => v.trim().parse().ok(),
        None => Some(default),
    }
}

/// The loop plan of a diagram's output links, after `standard` (see the module's words).
pub fn loop_plan(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], project: &serde_json::Value) -> serde_json::Value {
    let (std, defaulted) = standard(&project["standard"]);
    let text = write(items).unwrap_or_default();
    let scope = scope_of(text.trim_start_matches('\u{feff}'));
    let lib = MoLib::for_dir(dir, libs);
    // (the links, in the order of their names: a loop's place on the card follows its name, not where it was drawn)
    let mut links: Vec<(String, Vec<(String, String)>)> = items
        .iter()
        .filter_map(|it| match it {
            Item::Sym { sym, attrs, .. } if lib.resolve(&scope, sym).as_deref() == Some(LINK) => Some((attrs.get("InstName")?.clone(), super::linearize::modifier_values(attrs.get("Modifiers").map(String::as_str).unwrap_or("")))),
            _ => None,
        })
        .collect();
    links.sort_by(|a, b| a.0.cmp(&b.0));
    let end = |inst: &str, port: &str| -> Option<String> {
        let me = format!("{inst}.{port}");
        items.iter().find_map(|it| match it {
            Item::Conn { a, b, .. } if *a == me => Some(b.clone()),
            Item::Conn { a, b, .. } if *b == me => Some(a.clone()),
            _ => None,
        })
    };
    let mut unresolved = vec![];
    let mut loops = vec![];
    for (i, (inst, mods)) in links.iter().enumerate() {
        let level = mods.iter().find(|(k, _)| k == "Level").map_or("Signal".to_string(), |(_, v)| v.rsplit('.').next().unwrap_or(v).to_string());
        let (from, to) = (end(inst, "U"), end(inst, "Y"));
        if from.is_none() {
            unresolved.push(format!("{inst}: its U is not connected, no controller to plan it from"));
        }
        if to.is_none() {
            unresolved.push(format!("{inst}: its Y is not connected, no positioner to plan it to"));
        }
        let num = |name: &str, def: f64| number(mods, name, def);
        let (Some(length), Some(section), Some(burden), Some(card_v)) = (num("CableLength", 100.0), num("CrossSection", 0.75), num("Burden", 500.0), num("CardVoltage", 21.0)) else {
            unresolved.push(format!("{inst}: CableLength, CrossSection, Burden or CardVoltage not a number: not planned"));
            continue;
        };
        let (card, channel) = (i / std.channels + 1, i % std.channels + 1);
        let t0 = std.first_terminal + 2 * i;
        let mut findings = vec![];
        // R3: the shortest cable type that reaches; none does, the longest, said
        let cable = std.cables.iter().find(|c| length <= c.0).cloned().unwrap_or_else(|| {
            let last = std.cables.last().cloned().unwrap_or((0.0, "?".into(), section));
            findings.push(format!("{} m is longer than any cable of the standard reaches ({} m): the longest type taken", fmt_num(length), fmt_num(last.0)));
            last
        });
        // R4: the voltage the loop needs at the signal's top (20.5 mA, NE 43), against the card's
        let check = |sec: f64| {
            let r = 2.0 * length * COPPER / sec.max(1e-6) + burden;
            let needed = 0.0205 * r;
            let max_ma = (1000.0 * card_v / r).min(20.5);
            let max_pos = ((max_ma - 4.0) / 16.0 * 100.0).clamp(0.0, 100.0);
            (r, needed, max_ma, max_pos)
        };
        let (r, needed, max_ma, max_pos) = check(cable.2);
        let ok = needed <= card_v;
        let says = if ok {
            format!("carries 20.5 mA: {} V needed of the card's {} V", fmt_num(needed), fmt_num(card_v))
        } else if max_ma >= 20.0 {
            format!("caps the current at {} mA: the valve still opens fully, the headroom up to 20.5 mA lost ({} V needed of {} V)", fmt_num(max_ma), fmt_num(needed), fmt_num(card_v))
        } else {
            format!("caps the current at {} mA: the valve opens to {} % at most ({} V needed of {} V)", fmt_num(max_ma), fmt_num(max_pos), fmt_num(needed), fmt_num(card_v))
        };
        if (section - cable.2).abs() > 1e-9 {
            let (_, _, own_ma, own_pos) = check(section);
            findings.push(format!(
                "the link simulates {} mm² cores, the standard's cable for {} m has {} mm²: the plan takes the standard's; with the link's {} the loop carries {} mA, {} % at most. Set its CrossSection to {} to simulate the cable planned",
                fmt_num(section), fmt_num(length), fmt_num(cable.2), fmt_num(section), fmt_num(own_ma), fmt_num(own_pos), fmt_num(cable.2)
            ));
        }
        let actuator = to.as_deref().and_then(|t| t.split('.').next()).unwrap_or(inst).to_string();
        loops.push(serde_json::json!({
            "id": inst,
            "level": level,
            "from": from,
            "to": to,
            "designation": { "function": format!("={actuator}"), "product": format!("-AO{card}.{channel}"), "location": format!("+{}", std.cabinet) },
            "card": card,
            "channel": channel,
            "terminals": [format!("{}:{t0}", std.strip), format!("{}:{}", std.strip, t0 + 1)],
            "cable": { "type": cable.1, "length": length, "cross_section": cable.2, "cores": [format!("{} (+)", std.cores[0]), format!("{} (−)", std.cores[1])] },
            "check": { "resistance": r, "needed": needed, "card_voltage": card_v, "burden": burden, "ok": ok, "max_current": max_ma, "max_position": max_pos, "says": says },
            "provenance": {
                "card": format!("R1: the loops in the order of their names fill the cards, {} channels each ({})", std.channels, std.card),
                "terminals": format!("R2: two terminals a loop on {}, from {} on", std.strip, std.first_terminal),
                "cable": "R3: the shortest cable type of the standard that reaches its CableLength",
                "check": "R4: the card's voltage against 20.5 mA through the cable's two copper cores and the positioner's Burden",
            },
            "findings": findings,
        }));
    }
    serde_json::json!({
        "standard": {
            "card": std.card, "channels": std.channels, "strip": std.strip, "first_terminal": std.first_terminal, "cabinet": std.cabinet,
            "cables": std.cables.iter().map(|c| serde_json::json!({ "up_to_m": c.0, "type": c.1, "cross_section": c.2 })).collect::<Vec<_>>(),
            "cores": std.cores, "defaulted": defaulted,
        },
        "loops": loops,
        "unresolved": unresolved,
        "not_checked": ["the polarity at the card and the positioner", "isolation and an Ex barrier's resistance", "the cable's voltage rating and its shield's earthing", "the positioner's own minimum current and its HART load", "the card's channel derating with temperature"],
    })
}

fn fmt_num(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;

    /// A controller's value to two valves, each through an output link: the first planned on the
    /// standard's thicker cable for its 450 m (and the link's own 0.75 mm² said apart), the second past
    /// the longest cable with a burden that the card's 21 V cannot drive 20.5 mA through.
    #[test]
    fn a_loop_plan_from_two_output_links() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model Loops\n  Modelica.Blocks.Sources.Constant c(k = 50){PL};\n  {LINK} fv2(Level = Fabelica.Automation.Instrumentation.LinkLevel.Loop, Burden = 1000, CableLength = 2000, CrossSection = 0.5){PL};\n  {LINK} fv1(CableLength = 450){PL};\n  Fabelica.Automation.Drives.ValvePositioner v1{PL};\n  Fabelica.Automation.Drives.ValvePositioner v2{PL};\nequation\n  connect(c.y, fv1.U);\n  connect(fv1.Y, v1.Value);\n  connect(c.y, fv2.U);\n  connect(fv2.Y, v2.Value);\nend Loops;\n");
        let plan = loop_plan(&load(&text), None, &[], &serde_json::json!({ "standard": { "strip": "X3", "first_terminal": 11 } }));
        let loops = plan["loops"].as_array().unwrap();
        assert_eq!(loops.iter().map(|l| l["id"].as_str().unwrap()).collect::<Vec<_>>(), ["fv1", "fv2"], "{plan:#}");
        assert_eq!((loops[0]["card"].clone(), loops[0]["channel"].clone(), loops[1]["channel"].clone()), (1.into(), 1.into(), 2.into()));
        assert_eq!(loops[0]["terminals"], serde_json::json!(["X3:11", "X3:12"]));
        assert_eq!(loops[1]["terminals"], serde_json::json!(["X3:13", "X3:14"]));
        assert_eq!(loops[0]["to"], "v1.Value");
        assert_eq!(loops[0]["designation"]["function"], "=v1");
        assert_eq!(loops[0]["cable"]["cross_section"], 1.5);
        assert!(loops[0]["check"]["ok"] == true && loops[1]["check"]["ok"] == false, "{plan:#}");
        let f0 = loops[0]["findings"].as_array().unwrap();
        assert!(f0.len() == 1 && f0[0].as_str().unwrap().starts_with("the link simulates 0.75 mm² cores, the standard's cable for 450 m has 1.5 mm²"), "{f0:?}");
        // (fv2: past the longest cable; on its 1.5 mm² the card caps it just above 20 mA, on the link's own 0.5 mm² at 18.42 mA, 90.13 %)
        let f1: Vec<&str> = loops[1]["findings"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
        assert!(f1[0].starts_with("2000 m is longer than any cable"), "{f1:?}");
        assert!(f1[1].contains("carries 18.42 mA, 90.13 % at most"), "{f1:?}");
        assert!(loops[1]["check"]["says"].as_str().unwrap().starts_with("caps the current at 20.06 mA: the valve still opens fully"), "{plan:#}");
        assert_eq!(loops[1]["level"], "Loop");
        assert_eq!(plan["standard"]["defaulted"], serde_json::json!(["card", "cabinet", "channels", "cables", "cores"]));
        assert_eq!(plan["unresolved"], serde_json::json!([]));
    }
}
