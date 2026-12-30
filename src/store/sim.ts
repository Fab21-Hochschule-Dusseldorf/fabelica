import { message } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { emitTo } from "@tauri-apps/api/event";
import type { Item, Netlist, Sim, Trace, TraceData } from "../types";
import { defOf, funcsIn, funcsLeft, isNet, partCurrent, POWER_ANY, POWER_CALL, powerExpr, powersIn, prefixOf, TWO_PORT_CALL, twoPortIn, vexpr } from "../geom";
import { ANALYSIS, ANY_ANALYSIS, analysisLineIndex, analysisOptions, continuation, parseAnalysis, stripAnalyses, type Analysis } from "../spice";
import { commit, currentNets, dirOf, isModelicaDoc, isSymbolDoc, loadSymbols, setView } from "./doc";
import { moCatchUp, setMoMode, startPhase, useStart } from "./mo";
import { plotKind, type PlotView } from "./plot";
import { NO_PLOT, track, useS, type State } from "./state";

const set = useS.setState;
const get = useS.getState;

/** A run's results: the shown tab's, the other tabs' put away, the traces plotted. */
export interface SimSlice {
  /** Last simulation; `sim.netlist` is aligned with the items it ran on. */
  sim: Sim | null;
  running: boolean;
  /** Items changed since `sim` was computed. */
  stale: boolean;
  traces: Trace[];
  live: boolean;
  /** The result tab the user chose (an analysis kind); null: the schematic's active analysis. */
  tab: Analysis | null;
  /** The other tabs' results, kept while another tab is shown. */
  tabs: Partial<Record<Analysis, TabState>>;
  /** The tab `sim`, `traces`, `plot` belong to (what was last run or brought back). */
  shown: Analysis | null;
}


/** A result tab in the background: what `sim`, `traces`, `plot`, `stale` hold for the shown one;
 *  `at`: the items when it was put away (edited since: stale). */
interface TabState { sim: Sim | null; traces: Trace[]; plot: PlotView; stale: boolean; at: Item[] }

// ---------------------------------------------------------------- simulation

const SLOTS = 8;
function freeSlot(traces: Trace[]) {
  const used = new Set(traces.map((t) => t.slot));
  for (let i = 0; i < SLOTS; i++) if (!used.has(i)) return i;
  return traces.length % SLOTS; // ponytail: >8 traces reuse colours; LTspice users rarely plot that many
}

export async function fetchTrace(t: Trace): Promise<Trace> {
  const run = get().sim?.run;
  if (!run) return { ...t, data: undefined, error: "no simulation results: run the simulation" };
  const nl = get().sim!.netlist; // (the one the results were computed with)
  const fs = funcsIn(t.expr, nl.text), pre = twoPortIn(fs, nl), expr = powersIn(pre, nl); // (withDefs, its .func step kept)
  const left = funcsLeft(pre, nl.text); // (a parameter .step varies: in a .func, called by the user or another .func, or in the trace)
  if (left) return { ...t, data: undefined, error: left };
  const unknown = POWER_ANY.test(expr); // (P() of whatever: exprUnit's watts, so ours to explain)
  if ((t.power || expr !== pre || unknown) && !powerMode(get().sim)) return { ...t, data: undefined, error: "power: only in .tran and .dc results" };
  // (a .func of the user's named zin is no two-port quantity: asked after the .funcs are written out)
  if (TWO_PORT_CALL.test(expr) || (TWO_PORT_CALL.test(fs) && !run.plot.startsWith("ac")))
    return { ...t, data: undefined, error: "S11(V1), S21(V1), Zin(V1): an .ac result with .net I(R1) V1 (or .net V1: Zin and S11), the circuit terminated as measured: V1 the only AC source, of an amplitude not 0, with an Rser for S11 and S21, R1 the load (S12, S22, Rin=, Rout= are not computed)" };
  if (unknown) {
    const left = POWER_CALL.exec(expr)?.[1];
    return { ...t, data: undefined, error: `${left ? `P(${left}): no such two-pin part. ` : ""}P() is the power of a part with two pins, by its name: P(R1) (its menu's Plot power)` };
  }
  try {
    return { ...t, data: { ...(await invoke<TraceData>("trace", { expr, scale: run.scale, run: run.id })), run: run.id }, error: undefined };
  } catch (e) {
    return { ...t, data: undefined, error: String(e) };
  }
}

/** Clicking the schematic plots (LTspice probing): results with node voltages / device currents.
 *  Noise plots hold spectra only (traces are added by name). */
export const probeMode = (sim: Sim | null) => !!sim?.run && !isOp(sim) && !/^(noise|sens)/.test(sim.run.plot);
/** Power V·I is real power only in time and DC sweeps (in .ac it would be a complex product). */
export const powerMode = (sim: Sim | null) => /^(tran|dc)/.test(sim?.run?.plot ?? "");

/** Results without a scale (.op, .tf, .noise totals, .sens): a value table, nothing to plot or probe. */
export const isOp = (sim: Sim | null) => !!sim?.run && !sim.run.scale;
/** How a result is shown: curves, the s-plane (.pz has no scale but a view of its own), or a table only. */
export const viewOf = (sim: Sim | null): "none" | "plot" | "pz" | "table" => (!sim?.run ? "none" : sim.run.plot.startsWith("pz") ? "pz" : isOp(sim) ? "table" : "plot");
/** Counts simulation starts: a trace fetched while a run started may belong to either circuit. */
let runSeq = 0;

// ---------------------------------------------------------------- result tabs

/** The analyses of the schematic, one per kind: the result tabs (see `analysisOptions`); parsed
 *  once per items array (the tab bar, the store and the dialogs all ask). */
const analysesCache = new WeakMap<Item[], ReturnType<typeof analysisOptions>>();
export const analysesOf = (items: Item[]) => {
  let o = analysesCache.get(items);
  if (!o) analysesCache.set(items, (o = analysisOptions(items.flatMap((it) => (it.t === "text" ? [it] : [])))));
  return o;
};

/** The tab shown: the chosen one while the schematic still has it, else its active analysis. */
export function currentTab(s: { tab: Analysis | null; items: Item[] }, o = analysesOf(s.items)): Analysis | null {
  if (s.tab && o.some((x) => x.kind === s.tab)) return s.tab;
  // only commented alternatives (LTspice's `;.tran …`): the first of them, so Run has one to run —
  // unless ngspice has an analysis of its own (.pss alone): that runs, under no tab's name
  return (o.find((x) => x.active) ?? (activeLines(s.items, ANY_ANALYSIS) ? undefined : o[0]))?.kind ?? null;
}

/** How many active analysis lines (of `re`) the schematic's directives hold. */
const activeLines = (items: Item[], re: RegExp) =>
  items.reduce((n, it) => n + (it.t === "text" && it.directive ? it.text.split("\n").filter((l) => re.test(l.trim())).length : 0), 0);

/** Index of the text item holding the analysis of `kind` (the active one first). */
export function analysisItem(items: Item[], kind: Analysis | null) {
  const holds = (it: Item) => it.t === "text" && analysisOptions([it]).some((o) => o.kind === kind);
  const active = items.findIndex((it) => it.t === "text" && it.directive && holds(it));
  return active >= 0 ? active : items.findIndex(holds);
}

/** What a run for tab `tab` gets: a chosen tab runs its analysis instead of the schematic's. The
 *  items keep their indices (the netlist's arrays are aligned with them), the analyses are taken
 *  out, the tab's line goes last. Simulation and root locus use it. */
export function simDeck(items: Item[], tab: Analysis | null, opts = analysesOf(items)) {
  // several active analyses (ngspice would run them all and show the last): the shown tab's alone;
  // the schematic's only active analysis runs as it is (the live netlist stays the schematic's)
  // (the form's kinds: an extra .pss beside one .op runs along as written, as before)
  // (none of ngspice's at all: only commented alternatives run the shown one; an active .pss alone
  // runs as written, and is not replaced by an alternative)
  const actives = activeLines(items, ANALYSIS), any = activeLines(items, ANY_ANALYSIS);
  // (a chosen tab whose analysis is gone: the shown one, as currentTab says)
  const kind = tab && opts.some((o) => o.kind === tab) ? tab : actives > 1 || !any ? currentTab({ tab, items }, opts) : null;
  const pick = kind ? opts.find((o) => o.kind === kind) : undefined;
  if (!pick || (pick.active && actives === 1)) return items;
  return [...items.map((it) => (it.t === "text" && it.directive ? { ...it, text: stripAnalyses(it.text) } : it)), { t: "text", x: 0, y: 0, text: pick.line, directive: true } as Item];
}

/** Show another result tab: the shown one is put away, the other's results come back (a tab
 *  that never ran runs now). Not while a simulation runs: its result belongs to the shown tab. */
export async function selectTab(kind: Analysis) {
  await idle(); // a run in progress belongs to the shown tab ("+" during a live run)
  const s = get();
  if (!analysesOf(s.items).some((o) => o.kind === kind)) return; // no such tab: the shown results stay
  if (s.shown === kind) {
    if (s.tab !== kind) set({ tab: kind });
    if (!s.sim) void simulate(); // shown already (an edit made it so) but never run: it runs now
    return;
  }
  set({ tab: kind, ...swapTo(s, kind) });
  if (!get().sim) void simulate();
}

/** `items` without the analysis of `kind` (the active one, or the commented alternative), and the
 *  index of the text it stood in; a text left empty goes. null: none such. */
function withoutAnalysis(items: Item[], kind: Analysis, active: boolean): [Item[], number] | null {
  const k = items.findIndex((it) => it.t === "text" && !!it.directive === active && analysisOptions([it]).some((o) => o.kind === kind));
  const it = items[k];
  if (it?.t !== "text") return null;
  const lines = it.text.split("\n"), li = analysisLineIndex(lines, kind, active);
  const drop = new Set([li, ...continuation(lines, li)]);
  const rest = lines.filter((_, j) => !drop.has(j));
  return [rest.some((l) => l.trim()) ? items.map((x, j) => (j === k ? { ...it, text: rest.join("\n") } : x)) : items.filter((_, j) => j !== k), k];
}

/** "×" on a result tab: its analysis leaves the schematic, the active line and commented ones of
 *  its kind alike (⌘Z brings them back, with the results). The schematic's own analysis closed:
 *  the first alternative left takes its place, so the file still has one to run (also in other
 *  simulators). The last tab stays. */
export function closeTab(kind: Analysis) {
  const { items, running } = get();
  const opts = analysesOf(items), o = opts.find((x) => x.kind === kind);
  if (running || !o || opts.length < 2) return;
  let next = items, at: Extract<Item, { t: "text" }> | null = null, kept = 0;
  for (let cut; (cut = withoutAnalysis(next, kind, true) ?? withoutAnalysis(next, kind, false)); next = cut[0]) {
    const was = next[cut[1]] as Extract<Item, { t: "text" }>;
    if (was.directive && !at) {
      // where the active one stood (below what stays of its text)
      at = was;
      kept = cut[0].length === next.length ? (cut[0][cut[1]] as Extract<Item, { t: "text" }>).text.split("\n").length : 0;
    }
  }
  // the first alternative as written in the file (by line, also within one comment)
  const first = next.flatMap((it) => {
    if (it.t !== "text" || it.directive || !analysisOptions([it]).length) return [];
    const lines = it.text.split("\n"), li = analysisLineIndex(lines, null, false), kind = parseAnalysis(lines[li].trim()).kind;
    return analysisOptions([it]).filter((o) => o.kind === kind);
  })[0];
  // (an active analysis left, also ngspice's own .pss: it runs as it is, none is added beside it)
  if (at && first && !activeLines(next, ANY_ANALYSIS)) {
    const moved = withoutAnalysis(next, first.kind, false);
    if (moved) next = [...moved[0], { t: "text", x: at.x, y: at.y + 32 * kept, text: first.line, directive: true }];
  }
  commit(next, []); // (a text may have gone: indices shift)
}

/** The shown results put away under their tab (if the schematic still has it), `kind`'s back. */
function swapTo(s: State, kind: Analysis | null): Partial<State> {
  const tabs = { ...s.tabs };
  // kept also when its analysis is gone: an undo brings the analysis back, and with it these
  if (s.shown) tabs[s.shown] = { sim: s.sim, traces: s.traces, plot: s.plot, stale: s.stale, at: s.items };
  const next = kind ? tabs[kind] : undefined;
  if (kind) delete tabs[kind];
  const sim = next?.sim ?? null, view = viewOf(sim);
  return {
    tabs, shown: kind, sim, traces: next?.traces ?? [], plot: next?.plot ?? NO_PLOT,
    stale: !sim || next!.stale || next!.at !== s.items, // no results yet: a run is due (live mode runs it)
    panel: view === "table" ? "op" : s.panel === "op" ? null : s.panel,
  };
}

// An edit deleted the shown results' analysis or made it another kind: the tab now shown gets
// its own results (none yet: Run), never the other analysis' under its name.
useS.subscribe((s, prev) => {
  // after an edit, or when a run ends (an edit during it was skipped: its results are filed meanwhile)
  if ((s.items === prev.items && !(prev.running && !s.running)) || s.running) return;
  const opts = analysesOf(s.items), cur = currentTab(s, opts);
  if (cur === s.shown || (!s.shown && !(cur && s.tabs[cur]))) return; // (nothing shown, nothing to bring back)
  const keep = !!s.tab && opts.some((o) => o.kind === s.tab);
  set({ tab: keep ? s.tab : null, ...swapTo(s, cur) });
});

/** Run the simulation; once more if another window's run took its results before they were read
 *  (all windows share the one ngspice, which holds the latest run's results only). */
export async function simulate() {
  if (await runOnce()) await runOnce();
}
/** [simulate] with what the run is given beside the diagram (a counterexample's run). */
export async function simulateWith(given: Given) {
  if (await runOnce(given)) await runOnce(given);
}

/** What a run is given beside the diagram (a counterexample's run, the Requirements tab): inputs by
 *  expressions of time, parameters' values, the end it runs to in its StopTime's place. */
export type Given = { inputs: [string, string][]; params: [string, number][]; stop: number | null };

/** One run; true: its results were gone before its traces were read. */
async function runOnce(given?: Given): Promise<boolean> {
  if (get().running || isSymbolDoc(get().path)) return false;
  const mo = isModelicaDoc(get().path); // (rumoca runs it: a time plot of its variables)
  if (mo && get().mo && !get().mo!.done) return false; // (under way: stopped first; its mode as it is)
  if (mo && get().view !== "diagram") await setView("diagram"); // (what was typed or drawn runs; a schematic's netlist view stays)
  // (Run while drawing: a run to look into, at the pace chosen while drawing)
  if (mo && get().moMode === "design") ((pace) => (setMoMode("simulate"), set({ pace })))(get().pace);
  const { items, path, tab } = get();
  const opts = analysesOf(items), deck = simDeck(items, tab, opts), shown = currentTab(get(), opts); // the tab these results are for
  const gen = track.docGen;
  runSeq++;
  set({ running: true });
  let gone = false;
  track.moStarting = mo ? gen : -1;
  track.moHalted = false;
  if (mo) useStart.setState({ phase: "wait", since: Date.now(), started: Date.now(), took: {}, path });
  let started = false;
  // (the couplings are Real time's, where they are set; each on or off, side by side; a counterexample's
  // run none: its inputs are its own, not a PLC's)
  const c = get().coupling, rt = get().moMode === "realtime" && !given, on = { server: rt && c.server, client: rt && c.client, profinet: rt && c.profinet, mqtt: rt && !!c.mqtt };
  try {
    const sim = mo ? await invoke<Sim>("simulate_mo", { items, dir: dirOf(path), libraries: get().libraries, pace: get().pace, endless: get().endless && !(given && get().moMode !== "realtime"), opcua: on.server ? c.port : null, client: on.client ? [c.url, c.template] : null, profinet: on.profinet ? c.pn?.trim() ?? "" : null, nodes: c.nodes ?? null, channels: c.channels ?? null, login: c.user ? [c.user, c.password ?? ""] : null, secure: !!c.secure, serverLogin: c.serverUser ? [c.serverUser, c.serverPassword ?? ""] : null, serverSecure: !!c.serverSecure, from: given ? null : get().snapshots[get().from ?? -1]?.snap ?? null, host: get().coupling.host?.trim() || null, mqtt: on.mqtt ? { url: c.broker ?? "", user: c.mqttUser ?? "", password: c.mqttPassword ?? "", client_id: c.clientId ?? "", status: c.statusTopic ?? "" } : null, given: given ?? null }) : await invoke<Sim>("simulate", { items: deck, dir: dirOf(path) });
    started = mo && !!sim.run;
    if (gen !== track.docGen) {
      if (mo && sim.run) void invoke("mo_stop", { run: sim.run.id }).catch(() => {}); // (its document is gone: its run too)
      return false; // another document was opened meanwhile
    }
    if (mo && sim.run && track.moHalted) await invoke("mo_stop", { run: sim.run.id }).catch(() => {}); // (halted while it compiled: stopped as it starts)
    // (its ticks may have come before this answer: kept if they are this run's, an error they told too)
    const early = mo && sim.run && get().mo?.id === sim.run.id ? get().mo!.error : null;
    if (mo && sim.run && track.moEarlyLog.id === sim.run.id) sim.log = [...sim.log, ...track.moEarlyLog.lines];
    track.moEarlyLog = { id: -1, lines: [] };
    if (early) sim.log = [...sim.log, early];
    if (mo && (early || sim.log.some((l) => l.startsWith("error:")))) set({ panel: "log" }); // (the OPC UA port taken, say)
    if (mo && sim.notice) void message(sim.notice, { title: "Recipe left out" }); // (the run goes on meanwhile)
    else if (mo && sim.signals?.length && (get().pace > 0 || get().endless)) set({ panel: "signals" });
    // (a run to look into: its variables are in the model tree on the left, the bottom panel stays as it is)
    if (mo && sim.run && get().mo?.id !== sim.run.id) set({ mo: { id: sim.run.id, t: 0, values: [], done: false, paused: false, overruns: 0 }, forced: {} });
    // edited next to the schematic: reloaded for the folder current when the request runs (a
    // document loaded meanwhile must not get the old folder back)
    if (sim.symbols) void loadSymbols(get().items, undefined, { force: true }).catch(() => {});
    const changed = get().items !== items; // edited while ngspice ran: results are already stale
    const op = isOp(sim);
    const newKind = !!sim.run && plotKind(sim) !== get().plot.kind;
    set({
      // the live netlist only from a run of the schematic as it is (a tab's run swaps its analysis)
      sim, shown, stale: changed, ...(!changed && deck === items && !mo && { nets: sim.netlist, netsItems: items }),
      // another analysis: fresh zoom/cursors, and old-kind data never drawn on the new axes
      ...(newKind && { plot: { ...NO_PLOT, kind: plotKind(sim) }, traces: get().traces.map((t) => ({ ...t, data: undefined })) }),
      panel: !sim.run || sim.run.aborted ? "log" : op ? "op" : get().panel === "op" && !sim.run.op.length ? null : get().panel,
    });
    if (sim.run && !op) {
      // merge by expr: traces added/removed while refetching must survive
      const fresh = await Promise.all(get().traces.map(fetchTrace));
      // (only the data: a trace's other settings, e.g. its axis, may have changed meanwhile)
      if (gen === track.docGen) set({ traces: get().traces.map((t) => { const f = fresh.find((x) => x.expr === t.expr); return f ? { ...t, data: f.data, error: f.error } : t; }) }), moCatchUp();
    }
    // first plottable run of a document: plot the labelled nets so there is something to look at
    // (.sens plots hold no nodes: they do not use up this one-time auto-plot)
    if (sim.run && !op && !sim.run.plot.startsWith("sens") && !track.autoPlotted.has(plotKind(sim)) && gen === track.docGen) {
      track.autoPlotted.add(plotKind(sim));
      const nets = new Set(items.flatMap((it, i) => (it.t === "flag" ? [sim.netlist.nets[i]?.[0]] : [])));
      if (get().traces.length) { /* the user already plotted something */ }
      else if (mo) for (const s of (sim.signals ?? []).filter((s) => !s.input && !s.node).slice(0, 6)) await addTraceNow(s.name, s.name, sim.units?.[s.name] ?? ""); // what the plant reports (a PEA's MTP attributes not)
      else if (sim.run.plot.startsWith("noise")) await addTraceNow("onoise", "onoise_spectrum", "V/√Hz"); // .noise v(...): volts
      else {
        // (a .step run: fewer, each is a family of curves)
        for (const n of [...nets].filter((n) => n && n !== "0").slice(0, sim.run.steps?.length ? 3 : 6)) await addTraceNow(`V(${n})`, vexpr(n), "V");
        // DC rails (vcc ...) would squash the signals on a shared axis: drop flat ones if any trace varies
        // (a loop: spreading 70k samples of a stepped trace into Math.min overflows the stack; gaps skipped)
        const flat = (t: Trace) => {
          if (!t.data) return false; // (failed: kept, so the check below sees it)
          let lo = Infinity, hi = -Infinity;
          for (const y of t.data?.re ?? []) if (y != null) (lo = Math.min(lo, y)), (hi = Math.max(hi, y));
          return hi - lo <= 1e-6 * Math.max(Math.abs(hi), Math.abs(lo), 1e-9);
        };
        const ts = get().traces;
        if (ts.some((t) => !flat(t))) set({ traces: ts.filter((t) => !flat(t)).slice(0, 4) });
      }
    }
    // (its traces, the auto-plotted too, failed for another window's run since: run once more)
    if (sim.run && !op && gen === track.docGen && !mo) gone = get().traces.some((t) => t.error) && (await invoke<number>("run_id")) !== sim.run.id;
  } catch (e) {
    // stale cleared so live mode does not retry a hard failure every 350 ms
    if (gen === track.docGen) set({ shown, sim: { netlist: get().nets ?? { text: "", nets: [], insts: [], probes: [], pin_currents: [], sheets: [], warnings: [] }, simulated: "", run: null, log: [`error: ${e}`], sweepable: [] }, panel: "log", stale: false });
  } finally {
    // (another start of this window's meanwhile: its own phases go on; another document meanwhile:
    // its phases were told to no one from then on, the times are none to keep)
    if (mo && track.moStarting === gen) startPhase(null, started && gen === track.docGen);
    track.moStarting = -1;
    set({ running: false });
  }
  return gone && gen === track.docGen;
}

export const idle = () =>
  new Promise<void>((resolve) => {
    if (!get().running) return resolve();
    const off = useS.subscribe((s) => !s.running && (off(), resolve()));
  });

/** Add a trace once no simulation is in flight (so it is evaluated against the final plot). */
export async function addTrace(label: string, expr: string, unit: string) {
  await idle();
  await addTraceNow(label, expr, unit);
}

async function addTraceNow(label: string, expr: string, unit: string, power = false) {
  const { traces, sim } = get();
  // (ngspice reads names in any case: P(R1) and p(r1) are one trace; Modelica's tank.T and tank.t are two)
  const same = (a: string, b: string) => (isModelicaDoc(get().path) ? a === b : a.toLowerCase() === b.toLowerCase());
  if (!sim?.run || isOp(sim) || traces.some((t) => same(t.expr, expr))) return;
  const gen = track.docGen;
  // a result tab brought back may hold a run ngspice no longer has (another tab or a root locus ran
  // since): run it again first (not from inside a run, e.g. simulate's auto-plot)
  if (!get().running && get().sim?.run && !isModelicaDoc(get().path) && get().sim!.run!.id !== (await invoke<number>("run_id"))) await simulate();
  let seq: number, t: Trace;
  do {
    seq = runSeq;
    t = await fetchTrace({ label, expr, unit, slot: 0, power: power || undefined });
    if (seq !== runSeq) await idle(); // a run started meanwhile: evaluate again on its result
  } while (seq !== runSeq);
  if (gen !== track.docGen || !get().sim?.run || isOp(get().sim)) return;
  const rest = get().traces.filter((x) => !same(x.expr, expr));
  set({ traces: [...rest, { ...t, slot: freeSlot(rest) }] }); // slot picked at insert time: concurrent adds differ
  moCatchUp();
}

export const removeTrace = (expr: string) => set({ traces: get().traces.filter((t) => t.expr !== expr) });
/** A trace onto its pane's right axis (own scale) or back to the left one. */
export const setTraceRight = (expr: string, right: boolean) => set({ traces: get().traces.map((t) => (t.expr === expr ? { ...t, right: right || undefined } : t)) });
/** Draw the trace in the pane of `unit` (on its right axis, its own unit there); undefined: its own pane. */
export const setTracePane = (expr: string, unit: string | undefined) => set({ traces: get().traces.map((t) => (t.expr === expr ? { ...t, pane: unit } : t)) });

/** Whether clicking `target` while probing can plot something (also picks the probe cursor). */
/** Whether `target` is something a probe can plot (structure only; see `probeMode` for the results). */
export function canProbe(target: Item | undefined, pin?: number) {
  const s = get();
  if (!target) return false;
  const nets = currentNets(s), i = s.items.indexOf(target);
  const net = nets?.nets[i]?.[0];
  const ground = net === "0" || (target.t === "flag" && /^(0|gnd)$/i.test(target.name));
  // parts: the backend says which have a current probe; without a fresh netlist, any known symbol
  // (without one: a subcircuit of more than two pins has currents per pin only)
  const def = target.t === "sym" ? defOf(s.lib, target) : undefined;
  const part = target.t === "sym" && (nets ? !!partCurrent(nets, i, pin) : !!def && (pin != null || !(prefixOf(target, def) === "X" && def.pins.length > 2)));
  return (isNet(target) && !ground) || part;
}

/** `expr` with the netlist's `.func`s and its `.net` (S11(V1) …) written out (geom's funcsIn, twoPortIn). */
const withDefs = (expr: string, nl: Netlist) => twoPortIn(funcsIn(expr, nl.text), nl);
/** `expr` as ngspice reads it, by the netlist the results were computed with (see powersIn too). */
export const ngspiceExpr = (expr: string, nl = get().sim?.netlist) => (nl ? powersIn(withDefs(expr, nl), nl) : expr);

/** A two-pin part's power by the name of its current: I(D1) -> P(D1). */
export const powerName = (current: string) => current.replace(/^I/, "P");


/** LTspice probe: wire/label -> V(net), part -> current. Re-runs first if the results are stale,
 *  so net names always come from the netlist the results were computed with. `ref`: the black
 *  probe of a differential one (another wire/label), V(net,ref); on ground or the same net: V(net). */
export async function probe(target: Item, power = false, pin?: number, ref?: Item) {
  // only things that can be plotted are worth a re-simulation (ground: as a differential probe's
  // red end, its black one elsewhere; nets not known yet after an edit: the re-run tells)
  if (!canProbe(target, pin) && !(ref && ref !== target && canProbe(ref))) return;
  await idle();
  if (get().stale) await simulate();
  const { sim, items, stale } = get();
  const i = items.indexOf(target); // edits during the await may have shifted indices
  if (!sim?.run || !probeMode(sim) || stale || i < 0) return; // e.g. the re-run turned out to be .noise
  if (target.t === "sym" && power) {
    if (!powerMode(sim)) return;
    // LTspice's power probe, as P(R1) where that names it back (rewired, it follows the part; the
    // same P(R1) typed is the same trace), else as the product (Px(U1:A) is no expression)
    const name = powerName(partCurrent(sim.netlist, i)), p = powerExpr(sim.netlist, i);
    if (p) await addTraceNow(name, POWER_CALL.exec(name)?.[0] === name ? name : p, "W", true);
  } else if (target.t === "sym") {
    const cur = partCurrent(sim.netlist, i, pin); // (also the expression: the backend reads the name)
    if (cur) await addTraceNow(cur, cur, "A");
  } else {
    const net = sim.netlist.nets[i]?.[0], j = ref ? items.indexOf(ref) : -1;
    const to = j >= 0 ? sim.netlist.nets[j]?.[0] : undefined;
    if (!net || (ref && j < 0)) return;
    if (to && to !== "0" && to !== net) await addTraceNow(`V(${net},${to})`, `${vexpr(net)}-${vexpr(to)}`, "V"); // (from ground: V(0,b))
    else if (net !== "0") await addTraceNow(`V(${net})`, vexpr(net), "V");
  }
}

/** The traces' values fetched anew for the run on show (a plot window's, given its traces). */
export async function refetchTraces() {
  const traces = await Promise.all(get().traces.map((t) => fetchTrace(t)));
  set({ traces });
}
/** What a document's plot window shows: its run and traces (their values it fetches itself). */
export type PlotState = { sim: State["sim"]; mo: State["mo"]; traces: Trace[] };
/** This document's plot is in a window of its own: sent what it shows (and again on each change). */
export function sendPlotState(to: string) {
  const s = get();
  void emitTo(to, "plot:state", { sim: s.sim, mo: s.mo, traces: s.traces.map((t) => ({ ...t, data: undefined })) } satisfies PlotState);
}
