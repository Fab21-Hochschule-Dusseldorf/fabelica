//! Design levels (fabelica#43): a loop plan generated from the diagram's 4-20 mA output links
//! (Fabelica.Automation.Instrumentation.OutputLoop) and a small project standard (fabelica.json's
//! `standard`): for each loop its output card and channel, its terminals, its cable, and whether the
//! card's voltage carries the signal's whole range through the cable and the positioner. A proposal, each
//! entry with the rule it comes from; where the diagram's own link says otherwise (the cross-section it
//! simulates), a finding, never an edit. What the rules do not check is said with it.
//!
//! A loop's channel, first terminal and cable can be set by hand (fabelica.json's `loop_plan`, under the
//! diagram's file name): each hand value is kept with the rule's value it was set over (its base). A new
//! derivation that gives something else than both is a conflict, shown until it is resolved: the hand
//! value kept over the new one, or the rule's taken. Two loops on one channel or terminal are findings.
// ponytail: four rules written out, one link class; the rules ignore the hand values (a hand channel
// another loop's rule also gives is a finding, not skipped); a rule engine and other loop types (AI,
// fieldbus) when this one has shown its worth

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
        // R1, R2, R3: the rules' values
        let (rule_card, rule_channel) = (i / std.channels + 1, i % std.channels + 1);
        let rule_t0 = std.first_terminal + 2 * i;
        // (R3: the shortest cable type that reaches; none does, the longest)
        let reaches = std.cables.iter().find(|c| length <= c.0).cloned();
        let rule_cable = reaches.clone().unwrap_or_else(|| std.cables.last().cloned().unwrap_or((0.0, "?".into(), section)));
        let derived = serde_json::json!({ "channel": format!("{rule_card}.{rule_channel}"), "terminal": rule_t0, "cable": rule_cable.1 });
        // (the hand values, each against the rule's value it was set over: a conflict where the rule now gives
        // something else than both)
        let mut hand = serde_json::Map::new();
        for k in ["channel", "terminal", "cable"] {
            let h = &project["hand"][inst.as_str()][k];
            if !h["value"].is_null() {
                let conflict = h["base"] != derived[k] && h["value"] != derived[k];
                hand.insert(k.to_string(), serde_json::json!({ "value": h["value"], "base": h["base"], "conflict": conflict }));
            }
        }
        let held = |k: &str| hand.get(k).map(|h| h["value"].clone());
        let mut findings = vec![];
        let (card, channel) = match held("channel") {
            None => (rule_card, rule_channel),
            Some(v) => match v.as_str().and_then(|s| s.split_once('.')).and_then(|(c, k)| Some((c.trim().parse::<usize>().ok()?, k.trim().parse::<usize>().ok()?))).filter(|&(c, k)| c >= 1 && (1..=std.channels).contains(&k)) {
                Some(ck) => ck,
                None => {
                    findings.push(format!("the channel set by hand, {v}, is no card.channel of a card with {} channels: the rule's taken", std.channels));
                    (rule_card, rule_channel)
                }
            },
        };
        let t0 = match held("terminal") {
            None => rule_t0,
            Some(v) => v.as_u64().map(|n| n as usize).unwrap_or_else(|| {
                findings.push(format!("the first terminal set by hand, {v}, is no terminal number: the rule's taken"));
                rule_t0
            }),
        };
        let cable = match held("cable") {
            None => {
                if reaches.is_none() {
                    findings.push(format!("{} m is longer than any cable of the standard reaches ({} m): the longest type taken", fmt_num(length), fmt_num(rule_cable.0)));
                }
                rule_cable.clone()
            }
            Some(v) => match std.cables.iter().find(|c| v.as_str() == Some(c.1.as_str())) {
                Some(c) => {
                    if length > c.0 {
                        findings.push(format!("the cable set by hand reaches {} m, the link's CableLength is {} m", fmt_num(c.0), fmt_num(length)));
                    }
                    c.clone()
                }
                None => {
                    findings.push(format!("the cable set by hand, {v}, is no cable type of the standard: the rule's taken"));
                    rule_cable.clone()
                }
            },
        };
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
            "terminal": t0,
            "cable": { "type": cable.1, "length": length, "cross_section": cable.2, "cores": [format!("{} (+)", std.cores[0]), format!("{} (−)", std.cores[1])] },
            "check": { "resistance": r, "needed": needed, "card_voltage": card_v, "burden": burden, "ok": ok, "max_current": max_ma, "max_position": max_pos, "says": says },
            "provenance": {
                "card": if hand.contains_key("channel") { format!("by hand (R1 gives {rule_card}.{rule_channel})") } else { format!("R1: the loops in the order of their names fill the cards, {} channels each ({})", std.channels, std.card) },
                "terminals": if hand.contains_key("terminal") { format!("by hand (R2 gives {}:{rule_t0})", std.strip) } else { format!("R2: two terminals a loop on {}, from {} on", std.strip, std.first_terminal) },
                "cable": if hand.contains_key("cable") { format!("by hand (R3 gives {})", rule_cable.1) } else { "R3: the shortest cable type of the standard that reaches its CableLength".to_string() },
                "check": "R4: the card's voltage against 20.5 mA through the cable's two copper cores and the positioner's Burden".to_string(),
            },
            "derived": derived,
            "hand": hand,
            "findings": findings,
        }));
    }
    // (two loops on one channel, or on one terminal)
    for a in 0..loops.len() {
        for b in 0..loops.len() {
            if a == b {
                continue;
            }
            let (la, lb) = (&loops[a], &loops[b]);
            let mut said = vec![];
            if la["card"] == lb["card"] && la["channel"] == lb["channel"] {
                said.push(format!("its channel {}.{} is {}'s too", la["card"], la["channel"], lb["id"].as_str().unwrap_or("")));
            }
            let (ta, tb) = (la["terminal"].as_u64().unwrap_or(0), lb["terminal"].as_u64().unwrap_or(0));
            if ta.abs_diff(tb) < 2 {
                said.push(format!("its terminals {} share one with {}'s", la["terminals"].as_array().map(|t| t.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default(), lb["id"].as_str().unwrap_or("")));
            }
            if let Some(f) = loops[a]["findings"].as_array_mut() {
                f.extend(said.into_iter().map(serde_json::Value::from));
            }
        }
    }
    // (hand values of a loop the diagram no longer has: kept, said)
    if let Some(h) = project["hand"].as_object() {
        for id in h.keys().filter(|id| !links.iter().any(|(inst, _)| inst == *id)) {
            unresolved.push(format!("hand values kept for {id}, which is no output link of the diagram's any more"));
        }
    }
    serde_json::json!({
        "standard": {
            "card": std.card, "channels": std.channels, "strip": std.strip, "first_terminal": std.first_terminal, "cabinet": std.cabinet,
            "cables": std.cables.iter().map(|c| serde_json::json!({ "up_to_m": c.0, "type": c.1, "cross_section": c.2 })).collect::<Vec<_>>(),
            "cores": std.cores, "defaulted": defaulted,
        },
        "loops": loops,
        "kept": project["hand"],
        "unresolved": unresolved,
        "not_checked": ["the polarity at the card and the positioner", "isolation and an Ex barrier's resistance", "the cable's voltage rating and its shield's earthing", "the positioner's own minimum current and its HART load", "the card's channel derating with temperature"],
    })
}

/// The loop plan's conflicts and findings as fabelica's look at the diagram has them (the Problems panel,
/// the link marked): warnings at the link; nothing planned in a diagram without an output link.
pub fn plan_findings(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], project: &serde_json::Value) -> Vec<Finding> {
    // ponytail: by the class's short name, as the tab's own test (isLink); a link imported under another
    // name is planned by the tab's command but not looked at here
    if !items.iter().any(|it| matches!(it, Item::Sym { sym, .. } if sym.rsplit('.').next() == Some("OutputLoop"))) {
        return vec![];
    }
    let plan = loop_plan(items, dir, libs, project);
    let names = [("channel", "card.channel"), ("terminal", "first terminal"), ("cable", "cable")];
    let mut out = vec![];
    for l in plan["loops"].as_array().into_iter().flatten() {
        let inst = l["id"].as_str().unwrap_or("").to_string();
        let show = |v: &serde_json::Value| v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
        for (k, name) in names {
            let h = &l["hand"][k];
            if h["conflict"] == true {
                let message = format!("Loop plan: {name} {} set by hand when the rule gave {}; it gives {} now (keep or take it in the Loop plan tab)", show(&h["value"]), show(&h["base"]), show(&l["derived"][k]));
                out.push(Finding { inst: inst.clone(), pin: String::new(), error: false, message });
            }
        }
        out.extend(l["findings"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(|f| Finding { inst: inst.clone(), pin: String::new(), error: false, message: format!("Loop plan: {f}") }));
    }
    out
}

/// The loop plan as AutomationML (CAEX 3.0), an export for engineering tools: an instance hierarchy of the
/// model's loops, each with its IEC 81346 designations, card and channel, its cable and its two terminals
/// as interfaces, and where each value comes from (a rule or a hand) as the attribute's description. Its
/// ids are stable: the same loop the same id in each export (`written`: the document's time).
pub fn plan_aml(plan: &serde_json::Value, model: &str, written: &str) -> String {
    use super::mtp::gid;
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let text = |v: &serde_json::Value| v.as_str().map(String::from).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() });
    let attr = |name: &str, ty: &str, value: &str, unit: Option<&str>, why: Option<&str>, ind: &str| {
        let unit = unit.map_or(String::new(), |u| format!(" Unit=\"{u}\""));
        let why = why.map_or(String::new(), |w| format!("{ind}  <Description>{}</Description>\n", esc(w)));
        format!("{ind}<Attribute Name=\"{name}\" AttributeDataType=\"{ty}\"{unit}>\n{why}{ind}  <Value>{}</Value>\n{ind}</Attribute>\n", esc(value))
    };
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    x += &format!("<CAEXFile xmlns=\"http://www.dke.de/CAEX\" SchemaVersion=\"3.0\" FileName=\"{}-loops.aml\">\n", esc(model));
    x += "  <SuperiorStandardVersion>AutomationML 2.10</SuperiorStandardVersion>\n";
    x += &format!("  <SourceDocumentInformation OriginName=\"fabelica\" OriginID=\"fabelica\" OriginVersion=\"{v}\" LastWritingDateTime=\"{w}\" OriginRelease=\"{v}\" OriginVendor=\"Fab21, Hochschule Düsseldorf\" OriginVendorURL=\"https://github.com/Fab21-Hochschule-Dusseldorf/fabelica\" OriginProjectTitle=\"{m}\" OriginProjectID=\"{m}\" />\n",
        v = env!("CARGO_PKG_VERSION"), w = esc(written), m = esc(model));
    x += &format!("  <InstanceHierarchy Name=\"{}\" ID=\"{}\">\n", esc(&format!("{model} loop plan")), gid(&[model, "loops"]));
    let st = &plan["standard"];
    for l in plan["loops"].as_array().into_iter().flatten() {
        let id = text(&l["id"]);
        let why = |k: &str| l["provenance"][k].as_str().map(String::from);
        x += &format!("    <InternalElement Name=\"{}\" ID=\"{}\">\n", esc(&id), gid(&[model, "loops", &id]));
        for (n, k) in [("FunctionDesignation", "function"), ("ProductDesignation", "product"), ("LocationDesignation", "location")] {
            x += &attr(n, "xs:string", &text(&l["designation"][k]), None, None, "      ");
        }
        x += &attr("SimulatedAs", "xs:string", &text(&l["level"]), None, None, "      ");
        x += &attr("From", "xs:string", &text(&l["from"]), None, None, "      ");
        x += &attr("To", "xs:string", &text(&l["to"]), None, None, "      ");
        x += &attr("Card", "xs:string", &format!("{} {}", text(&st["card"]), text(&l["card"])), None, why("card").as_deref(), "      ");
        x += &attr("Channel", "xs:unsignedInt", &text(&l["channel"]), None, why("card").as_deref(), "      ");
        x += &attr("CardDrivesSignal", "xs:boolean", &text(&l["check"]["ok"]), None, l["check"]["says"].as_str(), "      ");
        x += &attr("LoopResistance", "xs:double", &text(&l["check"]["resistance"]), Some("Ohm"), why("check").as_deref(), "      ");
        for (k, f) in l["findings"].as_array().into_iter().flatten().enumerate() {
            x += &attr(&format!("Finding{}", k + 1), "xs:string", &text(f), None, None, "      ");
        }
        // (CAEX 3.0's order: attributes, interfaces, inner elements, then the role: the two terminals, each the
        // core on it; the cable, its type and cores)
        for (k, pole) in ["Plus", "Minus"].iter().enumerate() {
            x += &format!("      <ExternalInterface Name=\"{pole}\" ID=\"{}\" RefBaseClassPath=\"AutomationMLInterfaceClassLib/AutomationMLBaseInterface/Communication/SignalInterface\">\n", gid(&[model, "loops", &id, pole]));
            x += &attr("Terminal", "xs:string", &text(&l["terminals"][k]), None, why("terminals").as_deref(), "        ");
            x += &attr("Core", "xs:string", &text(&l["cable"]["cores"][k]), None, None, "        ");
            x += "      </ExternalInterface>\n";
        }
        x += &format!("      <InternalElement Name=\"Cable\" ID=\"{}\">\n", gid(&[model, "loops", &id, "cable"]));
        x += &attr("Type", "xs:string", &text(&l["cable"]["type"]), None, why("cable").as_deref(), "        ");
        x += &attr("Length", "xs:double", &text(&l["cable"]["length"]), Some("m"), None, "        ");
        x += &attr("CrossSection", "xs:double", &text(&l["cable"]["cross_section"]), Some("mm2"), None, "        ");
        x += "        <RoleRequirements RefBaseRoleClassPath=\"AutomationMLBaseRoleClassLib/AutomationMLBaseRole/Resource\" />\n      </InternalElement>\n";
        x += "      <RoleRequirements RefBaseRoleClassPath=\"AutomationMLBaseRoleClassLib/AutomationMLBaseRole/Structure\" />\n";
        x += "    </InternalElement>\n";
    }
    x + "  </InstanceHierarchy>\n</CAEXFile>\n"
}

fn fmt_num(x: f64) -> String {
    let r = (x * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
}

#[cfg(test)]
mod tests {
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

    /// Hand values against the rules (three-way): fv1's channel set to 1.2 over the rule's 1.1, kept, and
    /// fv2's rule giving 1.2 too, a finding on both; fv1's first terminal set over a rule's value that has
    /// moved since (the standard's first terminal now 11), a conflict; fv2's cable set to the thinner type,
    /// too short for its 2000 m, said; a loop no longer in the diagram, said.
    #[test]
    fn hand_values_are_kept_against_the_rules() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model Loops\n  Modelica.Blocks.Sources.Constant c(k = 50){PL};\n  {LINK} fv1{PL};\n  {LINK} fv2(CableLength = 2000){PL};\n  Fabelica.Automation.Drives.ValvePositioner v1{PL};\n  Fabelica.Automation.Drives.ValvePositioner v2{PL};\nequation\n  connect(c.y, fv1.U);\n  connect(fv1.Y, v1.Value);\n  connect(c.y, fv2.U);\n  connect(fv2.Y, v2.Value);\nend Loops;\n");
        let hand = serde_json::json!({
            "fv1": { "channel": { "value": "1.2", "base": "1.1" }, "terminal": { "value": 21, "base": 1 } },
            "fv2": { "cable": { "value": "2 × 0.75 mm², shielded", "base": "2 × 1.5 mm², shielded" } },
            "fv9": { "channel": { "value": "1.8", "base": "1.3" } },
        });
        let plan = loop_plan(&load(&text), None, &[], &serde_json::json!({ "standard": { "first_terminal": 11 }, "hand": hand }));
        let loops = plan["loops"].as_array().unwrap();
        let (fv1, fv2) = (&loops[0], &loops[1]);
        assert_eq!((fv1["card"].clone(), fv1["channel"].clone(), fv1["designation"]["product"].clone()), (1.into(), 2.into(), "-AO1.2".into()), "{plan:#}");
        assert_eq!(fv1["hand"]["channel"]["conflict"], false);
        assert_eq!(fv1["derived"]["channel"], "1.1");
        assert!(fv1["provenance"]["card"].as_str().unwrap().starts_with("by hand (R1 gives 1.1)"), "{plan:#}");
        assert_eq!(fv1["terminals"], serde_json::json!(["X1:21", "X1:22"]));
        assert_eq!(fv1["hand"]["terminal"]["conflict"], true);
        let said = |l: &serde_json::Value| l["findings"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert!(said(fv1).iter().any(|f| f == "its channel 1.2 is fv2's too") && said(fv2).iter().any(|f| f == "its channel 1.2 is fv1's too"), "{plan:#}");
        assert!(!said(fv1).iter().any(|f| f.contains("terminals")), "{plan:#}");
        assert_eq!((fv2["cable"]["cross_section"].clone(), fv2["hand"]["cable"]["conflict"].clone()), (0.75.into(), false.into()));
        assert!(said(fv2).iter().any(|f| f == "the cable set by hand reaches 300 m, the link's CableLength is 2000 m"), "{plan:#}");
        assert_eq!(plan["unresolved"], serde_json::json!(["hand values kept for fv9, which is no output link of the diagram's any more"]));
        // (as fabelica's look at the diagram: warnings at the links, the conflict first)
        let found = plan_findings(&load(&text), None, &[], &serde_json::json!({ "standard": { "first_terminal": 11 }, "hand": hand }));
        let at = |inst: &str| found.iter().filter(|f| f.inst == inst && !f.error).map(|f| f.message.as_str()).collect::<Vec<_>>();
        assert_eq!(at("fv1")[0], "Loop plan: first terminal 21 set by hand when the rule gave 1; it gives 11 now (keep or take it in the Loop plan tab)");
        assert!(at("fv2").contains(&"Loop plan: its channel 1.2 is fv1's too"), "{found:?}");
        assert!(plan_findings(&load("model Empty\nend Empty;\n"), None, &[], &serde_json::json!({})).is_empty());
        // (a terminal set onto another loop's: a finding on both)
        let clash = serde_json::json!({ "fv1": { "terminal": { "value": 12, "base": 11 } } });
        let plan = loop_plan(&load(&text), None, &[], &serde_json::json!({ "standard": { "first_terminal": 11 }, "hand": clash }));
        let f2 = plan["loops"][1]["findings"].as_array().unwrap();
        assert!(f2.iter().any(|f| f == "its terminals X1:13, X1:14 share one with fv1's"), "{plan:#}");
    }

    /// The plan as AutomationML: each loop an element of stable id with its designations, its cable and its
    /// terminals; a hand value's origin in its attribute's description; text escaped.
    #[test]
    fn a_loop_plan_as_automationml() {
        const PL: &str = " annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let text = format!("model Loops\n  Modelica.Blocks.Sources.Constant c(k = 50){PL};\n  {LINK} fv1{PL};\n  Fabelica.Automation.Drives.ValvePositioner v1{PL};\nequation\n  connect(c.y, fv1.U);\n  connect(fv1.Y, v1.Value);\nend Loops;\n");
        let hand = serde_json::json!({ "fv1": { "channel": { "value": "1.4", "base": "1.1" } } });
        let plan = loop_plan(&load(&text), None, &[], &serde_json::json!({ "standard": { "card": "AO <8>" }, "hand": hand }));
        let a = plan_aml(&plan, "Loops", "2026-12-31T04:00:00");
        let b = plan_aml(&plan, "Loops", "2026-12-31T05:00:00");
        assert_eq!(a.lines().filter(|l| l.contains(" ID=")).collect::<Vec<_>>(), b.lines().filter(|l| l.contains(" ID=")).collect::<Vec<_>>());
        assert!(a.contains("<InternalElement Name=\"fv1\" ID=\""), "{a}");
        assert!(a.contains("<Value>-AO1.4</Value>") && a.contains("<Description>by hand (R1 gives 1.1)</Description>"), "{a}");
        assert!(a.contains("<Value>AO &lt;8&gt; 1</Value>"), "{a}");
        assert!(a.contains("<Attribute Name=\"Terminal\" AttributeDataType=\"xs:string\">") && a.contains("<Value>X1:1</Value>"), "{a}");
        assert!(a.contains("Unit=\"mm2\""), "{a}");
        assert_eq!(a.matches("<InternalElement ").count(), a.matches("</InternalElement>").count());
        // (CAEX 3.0's order within an element: its attributes, interfaces, inner elements, its role last)
        let (ei, ie, rr) = (a.find("<ExternalInterface").unwrap(), a.find("<InternalElement Name=\"Cable\"").unwrap(), a.rfind("Structure\" />").unwrap());
        assert!(a.find("<Attribute Name=\"LoopResistance\"").unwrap() < ei && ei < ie && ie < rr, "{a}");
    }
}
