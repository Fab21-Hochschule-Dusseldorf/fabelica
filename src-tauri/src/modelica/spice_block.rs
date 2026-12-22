//! SPICE blocks: a schematic of the diagram's folder as a block in a Modelica diagram, its port labels
//! the block's inputs and outputs; its stub for the compiler and its deck for ngspice's co-simulation.
//! The folder's MCU blocks (mcu_block.rs) and FMU blocks (fmu_block.rs) are blocks of this kind too.

use super::*;

/// A SPICE schematic of the project's folder as a component of a diagram: its port labels are
/// signal connectors (In: a voltage the model sets on that net; Out: that net's voltage), and
/// ngspice runs it beside the model, step by step (a co-simulation).
#[derive(Clone, Debug)]
pub struct SpiceBlock {
    pub class: String,
    pub path: std::path::PathBuf,
    pub ins: Vec<String>,
    pub outs: Vec<String>,
    /// an MCU block (mcu_block.rs: `<Class>.mcu.json`), stepped by its chip's emulator, not ngspice
    pub mcu: Option<McuSpec>,
    /// an FMU block (fmu_block.rs: `<Class>.fmu`), stepped by its FMU's own code, not ngspice
    pub fmu: Option<FmuSpec>,
}


/// The run's variable of block `inst`'s port `p` (a SPICE block's, an MCU block's pin):
/// `spice__<inst>__<p>`, an input of the run where the block gives it, an output where it takes it.
pub(super) fn signal(inst: &str, p: &str) -> String {
    format!("spice__{inst}__{p}")
}

/// A port label as a connector's name: a word of Modelica's own (`in`, LTspice's usual input)
/// with a `_` (`in_`).
pub(super) fn port_name(p: &str) -> String {
    if KEYWORDS.contains(&p) { format!("{p}_") } else { p.to_string() }
}

impl SpiceBlock {
    /// What it is and what runs it, as messages name them.
    pub(super) fn kind(&self) -> (&'static str, &'static str) {
        match (&self.mcu, &self.fmu) {
            (Some(_), _) => ("MCU block", "its chip's emulation"),
            (_, Some(_)) => ("FMU block", "its FMU's own code"),
            _ => ("SPICE block", "ngspice"),
        }
    }

    /// What the run reads as its input `p`'s value (`spice__<inst>__<p>`): a Boolean one as 1 or 0.
    pub(super) fn read(&self, inst: &str, p: &str) -> String {
        match self.fmu.as_ref().and_then(|f| f.var(p)).is_some_and(|v| v.ty == super::fmu_block::Ty::Bool) {
            true => format!("if {inst}.{p} then 1 else 0"),
            false => format!("{inst}.{}", port_name(p)),
        }
    }

    /// The Modelica class that stands for it: its connectors, and for each output an input the
    /// co-simulation feeds (`<out>_spice`).
    pub(super) fn stub(&self) -> String {
        if let Some(f) = &self.fmu {
            return super::fmu_block::stub(self, f);
        }
        let y = |k: usize, n: usize| 20 * (n as i32 - 1) - 40 * k as i32;
        let kind = self.mcu.as_ref().map_or("SPICE".to_string(), |m| m.board.clone());
        let mut s = format!("model {} \"{kind} block {}\"\n", self.class, self.path.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned()));
        let mut texts = String::new();
        for (k, p) in self.ins.iter().enumerate() {
            let y = y(k, self.ins.len());
            s += &format!("  Fabelica.Interfaces.RealInput {} annotation(Placement(transformation(extent = {{{{-120, {}}}, {{-100, {}}}}})));\n", port_name(p), y - 10, y + 10);
            texts += &format!(", Text(extent = {{{{-95, {}}}, {{-5, {}}}}}, textString = \"{p}\", horizontalAlignment = TextAlignment.Left)", y + 12, y - 12);
        }
        for (k, p) in self.outs.iter().enumerate() {
            let y = y(k, self.outs.len());
            s += &format!("  Fabelica.Interfaces.RealOutput {} annotation(Placement(transformation(extent = {{{{100, {}}}, {{120, {}}}}})));\n  Fabelica.Interfaces.RealInput {p}_spice \"from ngspice\";\n", port_name(p), y - 10, y + 10);
            texts += &format!(", Text(extent = {{{{5, {}}}, {{95, {}}}}}, textString = \"{p}\", horizontalAlignment = TextAlignment.Right)", y + 12, y - 12);
        }
        s += "equation\n";
        for p in &self.outs {
            s += &format!("  {} = {p}_spice;\n", port_name(p));
        }
        s + &format!("  annotation(Icon(graphics = {{Rectangle(extent = {{{{-100, 100}}, {{100, -100}}}}, lineColor = {{138, 90, 43}}, fillColor = {{251, 246, 239}}, fillPattern = FillPattern.Solid, lineThickness = 0.5), Text(extent = {{{{-150, 150}}, {{150, 110}}}}, textString = \"%name\"), Text(extent = {{{{-90, -60}}, {{90, -95}}}}, textString = \"{kind}\", textColor = {{138, 90, 43}}){texts}}}));\nend {};\n", self.class)
    }

    /// The deck ngspice steps: the schematic's netlist with a source per input and a transient
    /// to `horizon` (its own `.tran`'s step, else `dt`/50).
    /// The schematic as a subcircuit of its ports (`blk_<class>`), and the step its own `.tran`
    /// asks for. What is no circuit (analyses, measurements, options, control blocks) is left out.
    fn subckt(&self) -> Result<(String, Option<f64>), String> {
        let dir = self.path.parent();
        let bytes = std::fs::read(&self.path).map_err(|e| format!("{}: {e}", self.path.display()))?;
        let items = crate::schematic::load(&self.path.to_string_lossy(), &bytes).0;
        let mut lib = crate::schematic::Library::builtin();
        lib.set_dir(dir, true);
        let nl = crate::schematic::netlist(&items, &mut lib);
        let text = nl.prepared(dir, &mut vec![]).text().to_string();
        let first = |l: &str| l.trim().to_lowercase().split_whitespace().next().unwrap_or("").to_string();
        // (the step the schematic's own `.tran` gives, as written: `.tran Tstep Tstop [Tstart [dTmax]]`,
        // the largest step if given; LTspice's `.tran Tstop` gives none, not the netlister's Tstop/1000)
        let tran = items.iter().find_map(|it| match it {
            Item::Text { text, directive: true, .. } => text.lines().find(|l| first(l) == ".tran").map(|l| l.split_whitespace().skip(1).filter_map(crate::schematic::spice_num).collect::<Vec<f64>>()),
            _ => None,
        });
        let own = tran.and_then(|a| if a.len() >= 4 { Some(a[3]) } else if a.len() >= 2 { Some(a[0]) } else { None }).filter(|s| *s > 0.0);
        const NOT: [&str; 22] = [".tran", ".ac", ".dc", ".op", ".noise", ".tf", ".pz", ".sens", ".disto", ".pss", ".end", ".meas", ".measure", ".save", ".options", ".option", ".opt", ".ic", ".nodeset", ".temp", ".step", ".four"];
        let (mut body, mut control) = (vec![], false);
        for l in text.lines().skip(1) {
            match first(l).as_str() {
                ".control" => control = true,
                ".endc" => control = false,
                f if control || NOT.contains(&f) || f == ".print" || f == ".plot" => {}
                _ => body.push(l.to_string()),
            }
        }
        let ports: Vec<String> = self.ins.iter().chain(&self.outs).map(|p| crate::schematic::net_name(p)).collect();
        Ok((format!(".subckt blk_{} {}\n{}\n.ends blk_{}", self.class.to_lowercase(), ports.join(" "), body.join("\n"), self.class.to_lowercase()), own))
    }
}

/// The deck ngspice steps for a diagram's SPICE blocks: each block's schematic as a subcircuit
/// (once per class), an instance of it per block with its ports on nets `<inst>__<port>`, a
/// source on each input net, a transient to `horizon` (the finest of the blocks' own `.tran`
/// steps, else `dt`/50).
pub(super) fn cosim_deck(placed: &[(String, SpiceBlock)], dt: f64, horizon: f64) -> Result<String, String> {
    let (mut deck, mut done, mut step) = (vec!["* fabelica co-simulation".to_string()], vec![], dt / 50.0);
    for (_, b) in placed {
        if !done.contains(&b.class) {
            let (sub, own) = b.subckt()?;
            deck.push(sub);
            step = own.filter(|s| *s > 0.0 && *s <= dt).map_or(step, |s| step.min(s));
            done.push(b.class.clone());
        }
    }
    for (inst, b) in placed {
        let nets: Vec<String> = b.ins.iter().chain(&b.outs).map(|p| format!("{inst}__{p}")).collect();
        deck.push(format!("Xcosim_{inst} {} blk_{}", nets.join(" "), b.class.to_lowercase()));
        deck.extend(b.ins.iter().map(|p| format!("Vcosim_{inst}__{p} {inst}__{p} 0 dc 0")));
    }
    // (ngspice refuses a transient of more than about 1e9 steps)
    let horizon = horizon.min(step * 5e8);
    deck.push(format!(".tran {step:e} {horizon:e} 0 {step:e}"));
    deck.push(".end".into());
    Ok(deck.join("\n"))
}

/// The SPICE blocks a diagram in `dir` can place: its schematics that have port labels and a
/// name a Modelica class can have.
pub fn spice_blocks(dir: Option<&std::path::Path>) -> Vec<SpiceBlock> {
    let Some(rd) = dir.and_then(|d| std::fs::read_dir(d).ok()) else { return vec![] };
    let ext = |p: &std::path::Path, x: &str| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(x));
    let paths: Vec<std::path::PathBuf> = rd.flatten().map(|e| e.path()).collect();
    // (an FMU of a diagram's model name beside it, Plant.fmu by Plant.mo or by plant_v2.mo holding model
    // Plant, as Export FMU writes it there: that diagram's export, not a block; the diagram stays the
    // class its name is; the files' models read only for an FMU no file is named as)
    let names = std::cell::OnceCell::new();
    let model = |class: &str| {
        paths.iter().any(|p| ext(p, "mo") && p.file_stem().is_some_and(|s| s == class))
            || names.get_or_init(|| paths.iter().filter(|p| ext(p, "mo")).filter_map(|p| std::fs::read(p).ok()).filter_map(|b| super::diagram::model_name(&decode(&b))).collect::<Vec<String>>()).iter().any(|n| n == class)
    };
    let mut out: Vec<SpiceBlock> = paths.iter().filter_map(|p| if ext(p, "asc") { spice_block(p) } else if ext(p, "fmu") { super::fmu_block::read_fmu(p).filter(|b| !model(&b.class)) } else { read_mcu(p) }).collect();
    out.sort_by(|a, b| a.class.cmp(&b.class));
    // (a schematic, a .mcu.json and an .fmu of one name: none taken by the folder's order, the
    // block's start says so; one block of the name, the MCU or FMU block)
    let twins: Vec<String> = out.windows(2).filter(|w| w[0].class == w[1].class).map(|w| w[0].class.clone()).collect();
    let files = |class: &str, out: &[SpiceBlock]| {
        let mut f: Vec<String> = out.iter().filter(|b| b.class == class).filter_map(|b| Some(b.path.file_name()?.to_string_lossy().into_owned())).collect();
        f.sort();
        f.join(" and ")
    };
    let said: Vec<(String, String)> = twins.iter().map(|c| (c.clone(), format!("{} both make a block {c}: rename one of them", files(c, &out)))).collect();
    out.retain(|b| b.mcu.is_some() || b.fmu.is_some() || !twins.contains(&b.class));
    out.dedup_by(|a, b| a.class == b.class);
    for b in out.iter_mut().filter(|b| twins.contains(&b.class)) {
        let said = said.iter().find(|s| s.0 == b.class).map(|s| s.1.clone()).unwrap_or_default();
        if let Some(m) = b.mcu.as_mut() {
            m.error = Some(said);
        } else if let Some(f) = b.fmu.as_mut() {
            f.error = Some(said);
        }
    }
    out
}

/// Whether a schematic is a SPICE block (has port labels In/Out), as diagrams of its folder place it.
pub fn is_spice_block(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|x| x.eq_ignore_ascii_case("asc")) && spice_block(path).is_some()
}

/// A schematic as a SPICE block, if it is one; kept while its modification time stays (a folder
/// of many schematics is not read again at every request).
// ponytail: every block ever asked for stays in memory, as parsed() keeps its files
fn spice_block(path: &std::path::Path) -> Option<SpiceBlock> {
    type Blocks = std::collections::HashMap<std::path::PathBuf, (std::time::SystemTime, Option<SpiceBlock>)>;
    static BLOCKS: std::sync::OnceLock<Mutex<Blocks>> = std::sync::OnceLock::new();
    let cache = BLOCKS.get_or_init(Default::default);
    let when = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    if let Some((t, b)) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
        if *t == when {
            return b.clone();
        }
    }
    let b = read_block(path);
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_path_buf(), (when, b.clone()));
    b
}

fn read_block(path: &std::path::Path) -> Option<SpiceBlock> {
    let class = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if !class.chars().next().is_some_and(|c| c.is_alphabetic()) || !class.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let items = crate::schematic::load(&path.to_string_lossy(), &bytes).0;
    let port = |want: &str| items.iter().filter_map(|it| match it {
        Item::Flag { name, extra, .. } if extra.iter().any(|l| l.split_whitespace().nth(3).is_some_and(|k| k.eq_ignore_ascii_case(want)) && l.starts_with("IOPIN")) => Some(name.trim().to_string()),
        _ => None,
    }).filter(|n| n.chars().next().is_some_and(|c| c.is_alphabetic()) && n.chars().all(|c| c.is_alphanumeric() || c == '_')).collect::<Vec<_>>();
    let (mut ins, mut outs) = (port("In"), port("Out"));
    // (a port label placed twice is one port)
    let mut seen = std::collections::HashSet::new();
    ins.retain(|p| seen.insert(p.clone()));
    outs.retain(|p| seen.insert(p.clone()));
    (!ins.is_empty() || !outs.is_empty()).then(|| SpiceBlock { class, path: path.to_path_buf(), ins, outs, mcu: None, fmu: None })
}
