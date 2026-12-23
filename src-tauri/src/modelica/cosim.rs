//! The simulators a run steps beside rumoca (co-simulation): SPICE blocks on ngspice, MCU blocks
//! on rp2350js, each a [`Side`] (and FMU blocks, fmu_block.rs's FmuSide). Made once the session is, stepped before rumoca each step: from
//! the model's values at the step's start on to its end, their outputs the model's inputs over it.
//! What each needs before (a deck, a firmware) and its own clock stay its own: ngspice steps its
//! deck relative to the run's start, a chip counts nanoseconds since its power-on.

use super::*;

/// The lines of what the MCU blocks say a run's log takes: a program printing every millisecond
/// would else fill it, and the window, in seconds.
pub(super) const MCU_LINES: usize = 5000;

/// A simulator stepped beside the model at the run's Interval.
pub(super) trait Side {
    /// One step: from the model's values at its start (read from `s`) on to model time `to`, its
    /// outputs set as the model's inputs for it; the watchdog told while it computes. Err: what
    /// ends the run.
    fn step(&mut self, s: &mut rumoca_sim::SimulationSession, to: f64, live: &Live) -> Result<(), String>;
    /// After a step, the model at `t`: what it does between steps (an MCU block's chip restarted
    /// from a program saved meanwhile). Err: what ends the run.
    fn between(&mut self, _t: f64, _live: &Live) -> Result<(), String> {
        Ok(())
    }
    /// Lines for the run's log since the last call.
    fn said(&mut self) -> Vec<String> {
        vec![]
    }
    /// The run's start log's lines of it.
    fn started(&self, _from_snapshot: bool) -> Vec<String> {
        vec![]
    }
    /// The run's end: its last lines, and what it holds let go.
    fn finish(&mut self) -> Vec<String> {
        self.said()
    }
    /// Its states kept at model time `t` of run `run` (an MCU block's chip's, fabelica#18): each
    /// one's name and file, and what is said of it (one not kept, why).
    fn keep(&mut self, _t: f64, _run: u64) -> (Vec<(String, std::path::PathBuf)>, Vec<String>) {
        (vec![], vec![])
    }
}

/// The SPICE blocks of a run: ngspice's co-simulation of their deck (all blocks in one).
pub(super) struct SpiceSide {
    pub(super) stepper: crate::ngspice::Stepper,
    pub(super) placed: Vec<(String, SpiceBlock)>,
    /// the run's start: ngspice's time 0
    pub(super) t0: f64,
}

impl Side for SpiceSide {
    fn step(&mut self, s: &mut rumoca_sim::SimulationSession, to: f64, live: &Live) -> Result<(), String> {
        // (the model's values at the step's start into the deck's sources; its results the
        // model's inputs for the step)
        let set: Vec<(String, f64)> = self.placed.iter().flat_map(|(inst, b)| b.ins.iter().map(move |p| (inst, p)))
            .map(|(inst, p)| (format!("vcosim_{inst}__{p}").to_lowercase(), s.get(&signal(inst, p)).ok().flatten().unwrap_or(0.0))).collect();
        // (ngspice's part of the step under way: the model's values above were rumoca's)
        live.tag(Some(Busy::Spice(self.stepper.id())));
        let stepped = self.stepper.step(to - self.t0, &set);
        // (ngspice's part of the step done: the model's under way)
        live.tag(None);
        stepped.map_err(|e| format!("SPICE blocks stopped at {} s: {e}", num(s.time())))?;
        let mut error = None;
        for (inst, b) in &self.placed {
            for p in &b.outs {
                // (not there, another circuit loaded meanwhile: said, not taken as 0)
                match self.stepper.get(&format!("v({inst}__{p})").to_lowercase()) {
                    Some(v) => {
                        if let Err(e) = s.set_input(&signal(inst, p), v) {
                            error = Some(format!("SPICE block {inst}.{p}: {e}"));
                        }
                    }
                    None => error = Some(format!("SPICE block {inst}.{p}: no value from ngspice (it ran something else meanwhile?)")),
                }
            }
        }
        error.map_or(Ok(()), Err)
    }
}

/// The MCU blocks of a run: each block's chip in its emulator's process (rp2350js on Node.js).
pub(super) struct McuSide {
    /// each block's chip; dropped before `held`: a chip ended before its class's port and flash are free
    pub(super) chips: Vec<(String, SpiceBlock, McuStepper)>,
    /// the classes' ports and flashes the run holds (dropped at its end)
    pub(super) held: Vec<mcu_block::Kept>,
    pub(super) node: std::path::PathBuf,
    /// the run's id: its chips' owner
    pub(super) id: u64,
    /// the ports the blocks name: one that names none takes none of them
    pub(super) named: Vec<u16>,
    /// what each chip runs, as last seen: its files' times and sizes, looked at twice a second
    pub(super) stamps: Vec<Vec<(std::path::PathBuf, Option<(std::time::SystemTime, u64)>)>>,
    pub(super) looked: std::time::Instant,
    /// what the chips said since the last call, and how many lines in all (the first MCU_LINES of
    /// the run: a program printing every millisecond would else fill the log, and the window)
    pub(super) heard: Vec<String>,
    pub(super) heard_n: usize,
    /// the blocks whose chips went on from a snapshot's state (fabelica#18), not from power-on
    pub(super) restored: Vec<String>,
}

/// A chip's files as last seen: their times and sizes.
fn stamp(files: Vec<std::path::PathBuf>) -> Vec<(std::path::PathBuf, Option<(std::time::SystemTime, u64)>)> {
    files.into_iter().map(|f| { let m = std::fs::metadata(&f).ok().and_then(|m| Some((m.modified().ok()?, m.len()))); (f, m) }).collect()
}

impl McuSide {
    /// The blocks' chips from power-on at model time `t0`, each in its emulator's process; what
    /// they need fetched before (Node.js, a firmware). Watched as a loading: an emulator that does
    /// not answer is given up, and ended. A class's port and flash its first chip's, held till the
    /// run ends, not a preview's.
    /// `states`: a snapshot's chips (fabelica#18), each block's state's file: that chip goes on from
    /// it, its clock its own (its power-on that long before `t0`); one whose state is not taken
    /// starts from power-on, said why.
    pub(super) fn start(mcus: &[(String, SpiceBlock, std::path::PathBuf)], node: &std::path::Path, id: u64, t0: f64, preview: bool, live: &Live, states: &[(String, std::path::PathBuf)]) -> Result<McuSide, String> {
        let named: Vec<u16> = mcus.iter().filter_map(|(_, b, _)| b.mcu.as_ref()?.port).collect();
        let mut side = McuSide { chips: vec![], held: vec![], node: node.to_path_buf(), id, named, stamps: vec![], looked: std::time::Instant::now(), heard: vec![], heard_n: 0, restored: vec![] };
        live.mcu.store(!mcus.is_empty() && !preview, std::sync::atomic::Ordering::SeqCst);
        live.loading(true);
        live.watch(t0, None);
        let started = mcus.iter().try_for_each(|(inst, b, fw)| {
            live.watch(t0, Some(Busy::Chip(inst.clone())));
            let m = b.mcu.as_ref().ok_or("no MCU block")?;
            let keep = !preview && mcu_block::Kept::take(&m.flash, id).map(|k| side.held.push(k)).is_some();
            // (from its snapshot's state, where it has one that is taken; else from power-on)
            let state = states.iter().find(|s| s.0 == *inst).map(|s| s.1.clone());
            let chip = match state.map(|f| mcu_block::state_nanos(&f).map(|n| (f, n))) {
                Some(Ok((f, nanos))) => match McuStepper::start_from(inst, m, fw, node, id, t0 - nanos as f64 * 1e-9, keep, &side.named, Some(&f)) {
                    Ok(c) => {
                        side.restored.push(inst.clone());
                        c
                    }
                    Err(e) => {
                        let c = McuStepper::start(inst, m, fw, node, id, t0, keep, &side.named)?;
                        c.tell(format!("its chip's state in the snapshot not taken ({e}): from power-on"));
                        c
                    }
                },
                Some(Err(e)) => {
                    let c = McuStepper::start(inst, m, fw, node, id, t0, keep, &side.named)?;
                    c.tell(format!("its chip's state in the snapshot not read ({e}): from power-on"));
                    c
                }
                None => McuStepper::start(inst, m, fw, node, id, t0, keep, &side.named)?,
            };
            // (a board's or a port's chip without them: said, another of its class holds them)
            if !preview && !keep && m.script.is_none() {
                chip.tell("another chip of its class holds its flash and its USB port: this one starts with an empty file system and serves none".into());
            } else if !preview && !keep && m.port.is_some() {
                chip.tell("another chip of its class serves its USB port: this one serves none".into());
            }
            side.chips.push((inst.clone(), b.clone(), chip));
            Ok::<(), String>(())
        });
        live.unwatch();
        live.loading(false);
        // (its chips ended, their classes' ports and flashes free, before it counts as over)
        started?;
        side.stamps = side.chips.iter().map(|(_, b, _)| stamp(b.mcu.as_ref().map(mcu_block::watched).unwrap_or_default())).collect();
        Ok(side)
    }

    fn hear(&mut self, inst: &str, lines: Vec<String>) {
        for l in lines {
            self.heard_n += 1;
            if self.heard_n <= MCU_LINES {
                self.heard.push(format!("{inst}: {l}"));
            } else if self.heard_n == MCU_LINES + 1 {
                self.heard.push(format!("(what the MCU blocks say after {MCU_LINES} lines is not shown)"));
            }
        }
    }
}

impl Side for McuSide {
    fn step(&mut self, s: &mut rumoca_sim::SimulationSession, to: f64, live: &Live) -> Result<(), String> {
        // (as the SPICE blocks: their pins' inputs the model's values at the step's start, their
        // outputs (mean pin voltages, pads, pulses) the model's inputs for it; each chip's step and
        // the solver's timed apart)
        let mut error = None;
        for k in 0..self.chips.len() {
            let (inst, b, chip) = &mut self.chips[k];
            live.watch(s.time(), Some(Busy::Chip(inst.clone())));
            // (then the values of the parts at its I2C and SPI pins, fabelica#16)
            let ins: Vec<f64> = b.ins.iter().map(|p| signal(inst, p)).chain(b.mcu.iter().flat_map(|m| &m.devices).flat_map(|d| d.values(inst)).map(|v| v.0)).map(|n| s.get(&n).ok().flatten().unwrap_or(0.0)).collect();
            match chip.step(((to - chip.born) * 1e9).round() as u64, &ins) {
                Ok(outs) => {
                    // (its displays' pictures where they changed, as of the step's end, fabelica#16)
                    for (k, bytes) in chip.shown.drain(..) {
                        if let Some(d) = b.mcu.as_ref().and_then(|m| m.devices.get(k)) {
                            super::run::show(self.id, &d.inst, to, bytes);
                        }
                    }
                    // (its out pins' voltages, then each in pin's pad, then each out pin's pulse, McuStepper::step)
                    let at = signal(inst, "");
                    for (n, v) in mcu_block::reply_signals(inst, b).into_iter().zip(outs) {
                        if let Err(e) = s.set_input(&n, v) {
                            error = Some(format!("MCU block {inst}.{}: {e}", n.trim_start_matches(&at)));
                        }
                    }
                }
                Err(e) => error = Some(format!("MCU block {inst} stopped at {} s: {e}", num(s.time()))),
            }
            let (inst, said) = (inst.clone(), chip.said());
            self.hear(&inst, said);
        }
        live.tag(None);
        error.map_or(Ok(()), Err)?;
        // (the solver's part: timed from now)
        live.watch(s.time(), None);
        Ok(())
    }

    // (a block's program, a module beside it or its firmware saved meanwhile, from an editor: its
    // chip restarted from power-on with them, the model going on; one still being written, next
    // time; one that does not start, said, the chip before going on)
    fn between(&mut self, t: f64, live: &Live) -> Result<(), String> {
        if self.looked.elapsed().as_millis() < 500 {
            return Ok(());
        }
        self.looked = std::time::Instant::now();
        for k in 0..self.chips.len() {
            let Some(m) = self.chips[k].1.mcu.clone() else { continue };
            let inst = self.chips[k].0.clone();
            let now = stamp(mcu_block::watched(&m));
            let fresh = now.iter().filter_map(|(_, t)| t.as_ref()).any(|(t, _)| t.elapsed().is_ok_and(|a| a.as_millis() < 300));
            if now == self.stamps[k] || fresh {
                continue;
            }
            let what: Vec<String> = now.iter().filter(|f| !self.stamps[k].contains(f)).map(|(f, _)| f.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())).collect();
            self.stamps[k] = now;
            live.watch(t, Some(Busy::Chip(inst.clone())));
            // (a program's new chip started while the one before runs: one that does not start
            // leaves it going; the new one's port, still the old one's a moment, the bridge
            // waits for. A board's chip ends first, its flash saved, which the new one takes
            // (a firmware of the same bytes keeps its file system); one that then does not
            // start ends the run)
            let board = m.script.is_none();
            let mut ended_old = false; // (the board's chip ended: its checks passed)
            let keep = self.chips[k].2.keep;
            let restarted = match mcu_block::check(&inst, &m).and_then(|()| mcu_block::firmware(&inst, &m, &|| ())) {
                Ok(fw) => {
                    if board {
                        let last = self.chips[k].2.finish();
                        self.hear(&inst, last);
                        ended_old = true;
                    }
                    McuStepper::start(&inst, &m, &fw, &self.node, self.id, t, keep, &self.named)
                }
                Err(e) => Err(e),
            };
            live.unwatch();
            match restarted {
                Ok(new) => {
                    let mut old = std::mem::replace(&mut self.chips[k].2, new);
                    if !board {
                        let last = old.finish();
                        self.hear(&inst, last);
                    }
                    self.heard.push(format!("{inst}: {} changed: its chip restarted at {} s", what.join(", "), num(t)));
                }
                // (a board's chip, ended before: the run ends, said why)
                Err(e) if ended_old => return Err(format!("MCU block {inst}: {} changed, its chip not restarted: {e}", what.join(", "))),
                Err(e) => self.heard.push(format!("{inst}: {} changed, its chip not restarted: {e}", what.join(", "))),
            }
        }
        Ok(())
    }

    fn said(&mut self) -> Vec<String> {
        std::mem::take(&mut self.heard)
    }

    fn started(&self, from_snapshot: bool) -> Vec<String> {
        self.chips.iter().map(|(inst, _, chip)| format!("MCU block {inst}: {} on rp2350js{}", chip.firmware.display(), match (from_snapshot, self.restored.contains(inst)) {
            (true, true) => ", going on from its state in the snapshot",
            (true, false) => ", from power-on at the snapshot's time",
            _ => "",
        })).collect()
    }

    // (each chip's state into fabelica's data folder, one file of each block for this window's runs:
    // the next one's replaces it; a snapshot copies it, `snapshot_with_chips`)
    fn keep(&mut self, _t: f64, run: u64) -> (Vec<(String, std::path::PathBuf)>, Vec<String>) {
        let dir = app_data().join("chip-states");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return (vec![], vec![format!("the MCU blocks' chips not kept: {}: {e}", dir.display())]);
        }
        let (mut files, mut said) = (vec![], vec![]);
        // (not a chip on the network: its connections are this computer's, it starts from power-on)
        for (inst, _, chip) in self.chips.iter_mut().filter(|(_, b, _)| b.mcu.as_ref().is_none_or(|m| m.network.as_deref() != Some("nat"))) {
            // (each keep's own file: a snapshot copying the one before is not given this one's)
            static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let file = dir.join(format!("{}-{run}-{}-{}.chip", std::process::id(), inst.replace(['[', ']', ',', '.'], "_"), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
            match chip.save(&file) {
                Ok(()) => files.push((inst.clone(), file)),
                Err(e) => said.push(format!("{inst}: its chip's state not kept: {e}")),
            }
        }
        (files, said)
    }

    // (its chips' last lines, all they said; then their classes' ports and flashes free before the
    // run counts as over: a run started at once, waiting for that, takes them)
    fn finish(&mut self) -> Vec<String> {
        for k in 0..self.chips.len() {
            let (inst, last) = (self.chips[k].0.clone(), self.chips[k].2.finish());
            self.hear(&inst, last);
        }
        self.chips.clear();
        self.held.clear();
        std::mem::take(&mut self.heard)
    }
}
